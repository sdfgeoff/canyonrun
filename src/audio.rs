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
    Explosion(Blast),
}
impl Cue {
    fn settings(self) -> (usize, f64, f32) {
        match self {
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

    pub fn submit(&self, r: &Race, now: Instant, remainder: f32) {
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
fn output<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    cfg: cpal::StreamConfig,
    rx: Receiver<(Instant, Cue)>,
) -> Result<cpal::Stream, cpal::Error> {
    let samples = samples();
    let channels = cfg.channels as usize;
    let step = CLOCK as f64 / cfg.sample_rate as f64;
    let mut voices = Vec::with_capacity(96);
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
                if voices.len() < 96 {
                    voices.push(Voice {
                        pos: offset(start, due),
                        cue,
                    })
                }
            }
            mix(data, channels, step, &samples, &mut voices);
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
) {
    for frame in data.chunks_exact_mut(channels) {
        let mut sum = 0.;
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
        let voice = |pos| Voice { pos, cue };
        mix(
            &mut full,
            1,
            1.,
            &samples,
            &mut vec![voice(0.), voice(offset(t, next))],
        );
        mix(
            &mut late,
            1,
            1.,
            &samples,
            &mut vec![voice(offset(next, t)), voice(0.)],
        );
        assert_eq!(full[960..], late);
        assert!(late.iter().any(|x| x.abs() > 0.001));
    }
}
