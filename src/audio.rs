use crate::sim::{Race, CLOCK, STEP};
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    FromSample, SampleFormat, SizedSample,
};
use std::{
    sync::mpsc::{sync_channel, Receiver, SyncSender},
    time::{Duration, Instant},
};

pub struct Audio {
    _stream: cpal::Stream,
    tx: SyncSender<Instant>,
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
            let _ = self.tx.try_send(end - Duration::from_secs_f64(age));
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

fn output<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    cfg: cpal::StreamConfig,
    rx: Receiver<Instant>,
) -> Result<cpal::Stream, cpal::Error> {
    // Fixed source format: stereo PCM16 at 48 kHz. Trim the quiet lead-in and fade the tail.
    let sample: Vec<f32> = include_bytes!("../art/audio/cannon.wav")[44..]
        .chunks_exact(4)
        .skip(1200)
        .take(14400)
        .enumerate()
        .map(|(i, b)| {
            let l = i16::from_le_bytes([b[0], b[1]]) as f32;
            let r = i16::from_le_bytes([b[2], b[3]]) as f32;
            (l + r) / 65536. * ((14400 - i) as f32 / 2400.).min(1.)
        })
        .collect();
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
            for due in rx.try_iter() {
                if voices.len() < 96 {
                    voices.push(offset(start, due))
                }
            }
            mix(data, channels, step, &sample, &mut voices);
        },
        |e| eprintln!("Audio stream: {e}"),
        None,
    )
}

fn mix<T: SizedSample + FromSample<f32>>(
    data: &mut [T],
    channels: usize,
    step: f64,
    sample: &[f32],
    voices: &mut Vec<f64>,
) {
    for frame in data.chunks_exact_mut(channels) {
        let mut sum = 0.;
        voices.retain_mut(|pos| {
            if *pos >= 0. {
                let i = *pos as usize;
                if i + 1 >= sample.len() {
                    return false;
                }
                sum += sample[i] + (sample[i + 1] - sample[i]) * pos.fract() as f32;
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
    let sample: Vec<_> = (0..2000).map(|i| i as f32 / 2000.).collect();
    mix(&mut full, 1, 1., &sample, &mut vec![0., offset(t, next)]);
    mix(&mut late, 1, 1., &sample, &mut vec![offset(next, t), 0.]);
    assert_eq!(full[960..], late);
    assert!(late[0] > 0.);
}
