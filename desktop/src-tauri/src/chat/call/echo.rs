//! **Not hearing itself**: echo cancellation for a call on speakers.
//!
//! Yap knows exactly what it plays, so that's the reference: while a call is
//! on, every sample of Yap's voice the output takes (`voice/tts/playback.rs`
//! wraps it in a [`Tap`]) is turned into 16 kHz mono and queued here; the
//! call's mic audio goes through WebRTC's echo canceller (AEC3, in pure Rust:
//! the `sonora` crate) with that queue as the far end, 10 ms at a time
//! ([`Canceller`]), with its noise suppression and high-pass filter. AEC3
//! finds the delay between the two itself (the output's buffer, the room,
//! the mic's), so the reference only has to arrive at the speakers' pace,
//! which it does: it's taken as the output takes it.
//!
//! With headphones there's nothing to cancel and it costs a little CPU.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use sonora::config::{EchoCanceller, HighPassFilter, NoiseSuppression, NoiseSuppressionLevel};
use sonora::{AudioProcessing, Config, StreamConfig};

/// 10 ms at 16 kHz: the canceller's frame.
pub const CHUNK: usize = 160;
const RATE: u32 = 16_000;
/// The most reference kept: older is dropped (a call thread that fell behind).
const MAX_QUEUED: usize = RATE as usize / 2;

/// A call is on: the output taps Yap's voice.
static TAPPING: AtomicBool = AtomicBool::new(false);
/// Yap's voice as the speakers took it, 16 kHz mono, oldest first.
static REFERENCE: Mutex<VecDeque<f32>> = Mutex::new(VecDeque::new());

pub fn set_tapping(on: bool) {
    TAPPING.store(on, Ordering::SeqCst);
    REFERENCE.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

pub fn tapping() -> bool {
    TAPPING.load(Ordering::Relaxed)
}

fn queue(samples: &[f32]) {
    let mut q = REFERENCE.lock().unwrap_or_else(|p| p.into_inner());
    q.extend(samples.iter().copied());
    let over = q.len().saturating_sub(MAX_QUEUED);
    q.drain(..over);
}

/// The next `n` samples of reference, zeros where there's none (Yap quiet).
fn take(n: usize) -> Vec<f32> {
    let mut q = REFERENCE.lock().unwrap_or_else(|p| p.into_inner());
    let have = q.len().min(n);
    let mut out: Vec<f32> = q.drain(..have).collect();
    out.resize(n, 0.0);
    out
}

/// Downmix to mono and resample to 16 kHz (linear), as samples come. Pure.
#[derive(Debug)]
pub struct ToSixteen {
    channels: usize,
    step: f64,
    t: f64,
    prev: f32,
    sum: f32,
    seen: usize,
}

impl ToSixteen {
    pub fn new(rate: u32, channels: u16) -> ToSixteen {
        ToSixteen { channels: usize::from(channels.max(1)), step: f64::from(rate.max(1)) / f64::from(RATE), t: 0.0, prev: 0.0, sum: 0.0, seen: 0 }
    }

    /// One interleaved sample in; 16 kHz mono samples out into `out`.
    pub fn push(&mut self, sample: f32, out: &mut Vec<f32>) {
        self.sum += sample;
        self.seen += 1;
        if self.seen < self.channels {
            return;
        }
        let cur = self.sum / self.channels as f32;
        self.sum = 0.0;
        self.seen = 0;
        while self.t <= 1.0 {
            out.push(self.prev + (cur - self.prev) * self.t as f32);
            self.t += self.step;
        }
        self.t -= 1.0;
        self.prev = cur;
    }
}

/// Yap's voice on its way to the speakers, copied into the reference as the
/// output takes it (at the voice's volume) while a call is on.
pub struct Tap<S> {
    inner: S,
    conv: ToSixteen,
    gain: f32,
    buf: Vec<f32>,
}

impl<S: rodio::Source> Tap<S> {
    pub fn new(inner: S, gain: f32) -> Tap<S> {
        let conv = ToSixteen::new(inner.sample_rate().get(), inner.channels().get());
        Tap { inner, conv, gain, buf: Vec::with_capacity(CHUNK * 2) }
    }
}

impl<S: Iterator<Item = f32>> Iterator for Tap<S> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let Some(s) = self.inner.next() else {
            if !self.buf.is_empty() {
                queue(&self.buf);
                self.buf.clear();
            }
            return None;
        };
        if tapping() {
            self.conv.push(s * self.gain, &mut self.buf);
            if self.buf.len() >= CHUNK {
                queue(&self.buf);
                self.buf.clear();
            }
        }
        Some(s)
    }
}

impl<S: rodio::Source> rodio::Source for Tap<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.inner.current_span_len()
    }
    fn channels(&self) -> rodio::ChannelCount {
        self.inner.channels()
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        self.inner.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }
}

/// The mic's audio with Yap's voice taken out, 10 ms at a time.
pub struct Canceller {
    apm: AudioProcessing,
    pending: Vec<f32>,
}

impl Default for Canceller {
    fn default() -> Self {
        Canceller::new()
    }
}

impl Canceller {
    pub fn new() -> Canceller {
        let stream = StreamConfig::new(RATE, 1);
        let config = Config {
            echo_canceller: Some(EchoCanceller::default()),
            noise_suppression: Some(NoiseSuppression { level: NoiseSuppressionLevel::Moderate, ..Default::default() }),
            high_pass_filter: Some(HighPassFilter::default()),
            ..Default::default()
        };
        let apm = AudioProcessing::builder().config(config).capture_config(stream).render_config(stream).build();
        Canceller { apm, pending: Vec::with_capacity(CHUNK * 4) }
    }

    /// Mic audio in (16 kHz mono, any length); cleaned audio out, in whole
    /// 10 ms chunks (the rest waits for the next call).
    pub fn process(&mut self, mic: &[f32], out: &mut Vec<f32>) {
        self.pending.extend_from_slice(mic);
        let (chunks, _) = self.pending.as_chunks::<CHUNK>();
        let whole = chunks.len() * CHUNK;
        for chunk in chunks {
            let chunk = chunk.as_slice();
            let far = take(CHUNK);
            let mut far_out = [0.0f32; CHUNK];
            let _ = self.apm.process_render_f32(&[&far], &mut [&mut far_out]);
            let mut clean = [0.0f32; CHUNK];
            match self.apm.process_capture_f32(&[chunk], &mut [&mut clean]) {
                Ok(()) => out.extend_from_slice(&clean),
                Err(_) => out.extend_from_slice(chunk),
            }
        }
        self.pending.drain(..whole);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_24_khz_voice_becomes_16_khz_mono() {
        let mut c = ToSixteen::new(24_000, 1);
        let mut out = Vec::new();
        for i in 0..24_000 {
            c.push((i as f32 / 24_000.0 * 100.0 * std::f32::consts::TAU).sin(), &mut out);
        }
        assert!((out.len() as i64 - 16_000).abs() <= 1, "{}", out.len());
        let mut s = ToSixteen::new(48_000, 2);
        let mut o2 = Vec::new();
        for _ in 0..48_000 {
            s.push(0.5, &mut o2);
            s.push(0.1, &mut o2);
        }
        assert!((o2.len() as i64 - 16_000).abs() <= 1);
        assert!(o2[100..].iter().all(|v| (v - 0.3).abs() < 1e-6));
    }

    /// The canceller takes a speaker's echo of the reference out of the mic.
    #[test]
    fn the_echo_of_yaps_voice_is_taken_out_of_the_mic() {
        set_tapping(true);
        let mut c = Canceller::new();
        let voice = |i: usize| {
            let t = i as f32 / RATE as f32;
            0.3 * (t * 220.0 * std::f32::consts::TAU).sin() * (0.5 + 0.5 * (t * 3.0 * std::f32::consts::TAU).sin())
                + 0.1 * (t * 1330.0 * std::f32::consts::TAU).sin()
        };
        let delay = 480; // 30 ms in the room
        let (mut mic_energy, mut out_energy) = (0.0f64, 0.0f64);
        for block in 0..600 {
            let start = block * CHUNK;
            let far: Vec<f32> = (start..start + CHUNK).map(voice).collect();
            queue(&far);
            let mic: Vec<f32> = (start..start + CHUNK).map(|i| if i >= delay { 0.5 * voice(i - delay) } else { 0.0 }).collect();
            let mut out = Vec::new();
            c.process(&mic, &mut out);
            if block >= 400 {
                mic_energy += mic.iter().map(|v| f64::from(v * v)).sum::<f64>();
                out_energy += out.iter().map(|v| f64::from(v * v)).sum::<f64>();
            }
        }
        set_tapping(false);
        // At least 15 dB down once it has converged.
        assert!(out_energy < mic_energy / 30.0, "{out_energy} vs {mic_energy}");
    }
}
