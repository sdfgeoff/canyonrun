use crate::sim::{Blast, Race, CLOCK, STEP};
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    FromSample, SampleFormat, SizedSample,
};
use std::{
    sync::mpsc::{sync_channel, Receiver, SyncSender},
    time::{Duration, Instant},
};

#[derive(Clone, Copy)]
enum Cue {
    Gun,
    Motor(f32, f32),
    Explosion(Blast),
}
impl Cue {
    fn settings(self) -> (usize, f64, f32) {
        match self {
            Self::Motor(..) => unreachable!(),
            Self::Gun => (0, 1., 1.),
            Self::Explosion(Blast::Missile) => (1, 0.96, 1.15),
            Self::Explosion(Blast::Aircraft) => (1, 0.88, 1.4),
            Self::Explosion(Blast::Wreck(..)) => (2, 0.94, 1.3),
        }
    }
}
struct Voice {
    pos: f64,
    cue: Cue,
}
pub struct Audio {
    _stream: cpal::Stream,
    tx: SyncSender<(Instant, Cue)>,
}

impl Audio {
    pub fn open() -> Result<Self, Box<dyn std::error::Error>> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or("No audio output")?;
        let cfg = device.default_output_config()?;
        let (tx, rx) = sync_channel(256);
        let stream = match cfg.sample_format() {
            SampleFormat::F32 => output::<f32>(&device, cfg.into(), rx)?,
            SampleFormat::I16 => output::<i16>(&device, cfg.into(), rx)?,
            SampleFormat::U16 => output::<u16>(&device, cfg.into(), rx)?,
            _ => return Err("Unsupported audio format".into()),
        };
        stream.play()?;
        Ok(Self {
            _stream: stream,
            tx,
        })
    }

    pub fn idle(&self) {
        let _ = self.tx.try_send((Instant::now(), Cue::Motor(0., 0.)));
    }
    pub fn submit(&self, r: &Race, players: usize, now: Instant, remainder: f32) {
        // The speakers are shared. Average local thrust, leaving headroom for the guns.
        let mut throttle = 0.;
        let mut boost = 0.;
        for pilot in r.pilots.iter().take(players).filter(|p| p.wreck.is_none()) {
            let gain = if pilot.end > 0. {
                (-2.5 * (r.time - pilot.end)).exp()
            } else {
                1.
            };
            throttle += gain
                * (0.36
                    + 0.64 * (pilot.speed / crate::sim::FLIGHT[pilot.ship].burner).clamp(0., 1.));
            if pilot.burn {
                boost += gain;
            }
        }
        let _ = self.tx.try_send((
            now,
            Cue::Motor(throttle / players as f32, boost / players as f32),
        ));
        // A short scheduling buffer preserves the attack across typical render jitter.
        let end = now + Duration::from_millis(35) - Duration::from_secs_f32(remainder);
        for &born in &r.gun_events {
            let age = (r.tick * STEP - born) as f64 / CLOCK as f64;
            let _ = self
                .tx
                .try_send((end - Duration::from_secs_f64(age), Cue::Gun));
        }
        for b in &r.bursts {
            if b.tick > r.frame_start {
                let _ = self.tx.try_send((
                    end - Duration::from_secs_f32(b.age(r.tick)),
                    Cue::Explosion(b.kind),
                ));
            }
        }
    }
}

fn offset(now: Instant, due: Instant) -> f64 {
    if now >= due {
        (now - due).as_secs_f64() * CLOCK as f64
    } else {
        -(due - now).as_secs_f64() * CLOCK as f64
    }
}

// Sources are stereo PCM16 at 48 kHz. Trim lead-ins and fade the tails.
fn samples() -> [Vec<f32>; 3] {
    fn decode(wav: &[u8], skip: usize, len: usize) -> Vec<f32> {
        wav[44..]
            .chunks_exact(4)
            .skip(skip)
            .take(len)
            .enumerate()
            .map(|(i, b)| {
                let l = i16::from_le_bytes([b[0], b[1]]) as f32;
                let r = i16::from_le_bytes([b[2], b[3]]) as f32;
                (l + r) / 65536. * ((len - i) as f32 / 2400.).min(1.)
            })
            .collect()
    }
    [
        decode(include_bytes!("../art/audio/cannon.wav"), 1200, 14400),
        decode(include_bytes!("../art/audio/burst.wav"), 2100, 64000),
        decode(include_bytes!("../art/audio/wreck.wav"), 1990, 110000),
    ]
}
struct Motor {
    loops: [Vec<f32>; 2],
    target: [f32; 2],
    level: [f32; 2],
    phase: [f64; 2],
}
impl Motor {
    fn new() -> Self {
        let pcm = |wav: &[u8]| {
            wav[44..]
                .chunks_exact(2)
                .map(|p| i16::from_le_bytes([p[0], p[1]]) as f32 / 32768.)
                .collect()
        };
        Self {
            loops: [
                pcm(include_bytes!("../art/audio/engine.wav")),
                pcm(include_bytes!("../art/audio/burner.wav")),
            ],
            target: [0.; 2],
            level: [0.; 2],
            phase: [0.; 2],
        }
    }
    fn sample(&mut self, step: f64) -> f32 {
        let mut sum = 0.;
        for i in 0..2 {
            self.level[i] += (self.target[i] - self.level[i]) * (step as f32 / 3200.).min(1.);
            let wave = &self.loops[i];
            let k = self.phase[i] as usize;
            let a = wave[k];
            let b = wave[(k + 1) % wave.len()];
            sum += self.level[i] * (a + (b - a) * self.phase[i].fract() as f32) * [0.8, 0.45][i];
            self.phase[i] = (self.phase[i]
                + step * ([0.59, 0.91][i] + [0.66, 0.13][i] * self.level[0] as f64))
                % wave.len() as f64;
        }
        sum
    }
}
fn output<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    cfg: cpal::StreamConfig,
    rx: Receiver<(Instant, Cue)>,
) -> Result<cpal::Stream, cpal::Error> {
    let samples = samples();
    let channels = cfg.channels as usize;
    let step = CLOCK as f64 / cfg.sample_rate as f64;
    let mut voices = Vec::with_capacity(96);
    let mut motor = Motor::new();
    let mut cursor = None;
    device.build_output_stream(
        cfg,
        move |data: &mut [T], _| {
            let now = Instant::now();
            let start = cursor
                .filter(|&t| offset(now, t).abs() < 2400.)
                .unwrap_or(now);
            cursor = Some(
                start
                    + Duration::from_secs_f64((data.len() / channels) as f64 * step / CLOCK as f64),
            );
            for (due, cue) in rx.try_iter() {
                if let Cue::Motor(speed, burn) = cue {
                    motor.target = [speed, burn];
                    continue;
                }
                if voices.len() < 96 {
                    voices.push(Voice {
                        pos: offset(start, due),
                        cue,
                    })
                }
            }
            mix(data, channels, step, &samples, &mut voices, &mut motor);
        },
        |e| eprintln!("Audio stream: {e}"),
        None,
    )
}

fn mix<T: SizedSample + FromSample<f32>>(
    data: &mut [T],
    channels: usize,
    step: f64,
    samples: &[Vec<f32>; 3],
    voices: &mut Vec<Voice>,
    motor: &mut Motor,
) {
    for frame in data.chunks_exact_mut(channels) {
        let mut sum = motor.sample(step);
        voices.retain_mut(|voice| {
            let (idx, rate, gain) = voice.cue.settings();
            let sample = &samples[idx];
            let pos = &mut voice.pos;
            if *pos >= 0. {
                let point = *pos * rate;
                let i = point as usize;
                if i + 1 >= sample.len() {
                    return false;
                }
                sum += gain * (sample[i] + (sample[i + 1] - sample[i]) * point.fract() as f32);
            }
            *pos += step;
            true
        });
        frame.fill(T::from_sample((sum * 0.7).tanh()));
    }
}
#[test]
fn late_and_queued_shots() {
    let t = Instant::now();
    let next = t + Duration::from_millis(20);
    assert_eq!(offset(next, t), 960.);
    assert_eq!(offset(t, next), -960.);
    // Compare late playback to the corresponding portion of an on-time buffer.
    let mut full = [0f32; 1920];
    let mut late = [0f32; 960];
    let samples = samples();
    for cue in [
        Cue::Gun,
        Cue::Explosion(Blast::Aircraft),
        Cue::Explosion(Blast::Missile),
        Cue::Explosion(Blast::Wreck(0, glam::Quat::IDENTITY)),
    ] {
        let mut silent = Motor::new();
        let voice = |pos| Voice { pos, cue };
        mix(
            &mut full,
            1,
            1.,
            &samples,
            &mut vec![voice(0.), voice(offset(t, next))],
            &mut silent,
        );
        mix(
            &mut late,
            1,
            1.,
            &samples,
            &mut vec![voice(offset(next, t)), voice(0.)],
            &mut silent,
        );
        assert_eq!(full[960..], late);
        assert!(late.iter().any(|x| x.abs() > 0.001));
    }
}

#[test]
fn motor_wraps_and_fades_when_paused() {
    let mut motor = Motor::new();
    motor.target = [1., 1.];
    let mut power = 0.;
    for _ in 0..CLOCK * 7 {
        let v = motor.sample(1.);
        assert!(v.is_finite() && v.abs() < 1.);
        power += v * v;
    }
    assert!(power > 100.);
    motor.target = [0., 0.];
    for _ in 0..CLOCK {
        motor.sample(1.);
    }
    assert!(motor.sample(1.).abs() < 1e-5);
}
