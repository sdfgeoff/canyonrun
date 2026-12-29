use crate::{
    game::Game,
    sim::{Blast, CLOCK, STEP},
};
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    FromSample, SampleFormat, SizedSample,
};
use glam::{vec2, Vec2, Vec3};
use std::{
    sync::mpsc::{sync_channel, Receiver, SyncSender},
    time::{Duration, Instant},
};

#[derive(Clone, Copy)]
enum Cue {
    Gun(Vec2),
    Motor(Vec2, Vec2),
    Explosion(Blast, Vec2),
}
impl Cue {
    fn settings(self) -> (usize, f64, Vec2) {
        match self {
            Self::Motor(..) => unreachable!(),
            Self::Gun(g) => (0, 1., g),
            Self::Explosion(Blast::Missile, g) => (1, 0.96, g * 1.15),
            Self::Explosion(Blast::Aircraft, g) => (1, 0.88, g * 1.4),
            Self::Explosion(Blast::Wreck(..), g) => (2, 0.94, g * 1.3),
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

// Equal-power stereo. Split-screen listeners share one speaker pair.
// Bias each half towards its speaker, leaving room to pan within the view.
fn spatial(delta: Vec3, right: Vec3, bias: f32, range: f32) -> Vec2 {
    let pan = bias + (1. - bias.abs()) * 0.95 * delta.normalize_or_zero().dot(right).clamp(-1., 1.);
    let gain = (1. + delta.length_squared() / (range * range))
        .recip()
        .sqrt();
    vec2((1. - pan).sqrt(), (1. + pan).sqrt()) * gain
}
fn listeners(game: &Game, range: f32, source: impl Fn(usize) -> (Vec3, f32)) -> Vec2 {
    let mut sum = Vec2::ZERO;
    for i in 0..game.n {
        let (id, right) = game.listener(i);
        let bias = match (game.n, i) {
            (1, _) | (3, 2) => 0.,
            (_, 0 | 2) => -0.65,
            _ => 0.65,
        };
        let (delta, level) = source(id);
        sum += spatial(delta, right, bias, range) * level;
    }
    sum / game.n as f32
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
        let _ = self
            .tx
            .try_send((Instant::now(), Cue::Motor(Vec2::ZERO, Vec2::ZERO)));
    }
    pub fn submit(&self, game: &Game, now: Instant) {
        let r = &game.race;
        let mut throttle = Vec2::ZERO;
        let mut boost = Vec2::ZERO;
        for (j, pilot) in r
            .pilots
            .iter()
            .enumerate()
            .filter(|(_, p)| p.wreck.is_none())
        {
            let mut gain = listeners(game, 25., |i| {
                (pilot.p - r.pilots[i].p, if i == j { 1. } else { 0.18 })
            });
            if pilot.end > 0. {
                gain *= (-2.5 * (r.time - pilot.end)).exp();
            }
            throttle += gain
                * (0.36
                    + 0.64
                        * (pilot.speed / crate::sim::FLEET[pilot.ship].stats.burner).clamp(0., 1.));
            if pilot.burn {
                boost += gain;
            }
        }
        let _ = self.tx.try_send((now, Cue::Motor(throttle, boost)));
        // A short scheduling buffer preserves the attack across typical render jitter.
        let end = now + Duration::from_millis(35) - Duration::from_secs_f32(game.acc);
        for shot in &r.gun_events {
            let gain = listeners(game, 32., |i| {
                (
                    if i == shot.owner {
                        Vec3::ZERO
                    } else {
                        shot.offsets[i]
                    },
                    1.,
                )
            });
            let age = (r.tick * STEP - shot.born) as f64 / CLOCK as f64;
            let _ = self
                .tx
                .try_send((end - Duration::from_secs_f64(age), Cue::Gun(gain)));
        }
        for b in &r.bursts {
            if b.tick > r.frame_start {
                let _ = self.tx.try_send((
                    end - Duration::from_secs_f32(b.age(r.tick)),
                    Cue::Explosion(b.kind, listeners(game, 85., |i| (b.p - r.pilots[i].p, 1.))),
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
    target: [Vec2; 2],
    level: [Vec2; 2],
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
            target: [Vec2::ZERO; 2],
            level: [Vec2::ZERO; 2],
            phase: [0.; 2],
        }
    }
    fn sample(&mut self, step: f64) -> Vec2 {
        let mut sum = Vec2::ZERO;
        for i in 0..2 {
            self.level[i] += (self.target[i] - self.level[i]) * (step as f32 / 3200.).min(1.);
            let wave = &self.loops[i];
            let k = self.phase[i] as usize;
            let a = wave[k];
            let b = wave[(k + 1) % wave.len()];
            sum += self.level[i] * (a + (b - a) * self.phase[i].fract() as f32) * [0.8, 0.45][i];
            self.phase[i] = (self.phase[i]
                + step
                    * ([0.59, 0.91][i]
                        + [0.66, 0.13][i] * (self.level[0].element_sum() * 0.5).min(1.) as f64))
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
        if channels == 1 {
            frame[0] = T::from_sample((sum.element_sum() * 0.35).tanh());
        } else {
            frame[0] = T::from_sample((sum.x * 0.7).tanh());
            frame[1] = T::from_sample((sum.y * 0.7).tanh());
            frame[2..].fill(T::from_sample(0.));
        }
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
        Cue::Gun(Vec2::ONE),
        Cue::Explosion(Blast::Aircraft, Vec2::ONE),
        Cue::Explosion(Blast::Missile, Vec2::ONE),
        Cue::Explosion(Blast::Wreck(0, glam::Quat::IDENTITY), Vec2::ONE),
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
    motor.target = [Vec2::ONE; 2];
    let mut power = 0.;
    for _ in 0..CLOCK * 7 {
        let v = motor.sample(1.);
        assert!(v.is_finite() && v.abs().max_element() < 1.);
        power += v.length_squared();
    }
    assert!(power > 100.);
    motor.target = [Vec2::ZERO; 2];
    for _ in 0..CLOCK {
        motor.sample(1.);
    }
    assert!(motor.sample(1.).abs().max_element() < 1e-5);
}

#[test]
fn stereo_distance_and_pan() {
    let samples = samples();
    let render = |delta| {
        let mut buf = [0f32; 9600];
        let cue = Cue::Gun(spatial(delta, Vec3::X, 0., 32.));
        mix(
            &mut buf,
            2,
            1.,
            &samples,
            &mut vec![Voice { pos: 0., cue }],
            &mut Motor::new(),
        );
        buf.chunks_exact(2)
            .map(|v| vec2(v[0] * v[0], v[1] * v[1]))
            .sum::<Vec2>()
    };
    let near = render(Vec3::Z * 10.);
    let far = render(Vec3::Z * 300.);
    let right = render(Vec3::X * 15.);
    let left = render(Vec3::NEG_X * 15.);
    assert!(near.x > far.x * 50. && near.x == near.y);
    assert!(right.y > right.x * 20. && right.x == left.y && right.y == left.x);
}
