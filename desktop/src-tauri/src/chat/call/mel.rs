#![cfg_attr(not(feature = "engines"), allow(dead_code))]
//! **Whisper's log-mel features** for Smart Turn (`smart_turn.rs`): the last
//! 8 s of a turn as 80 mel bands × 800 frames, exactly as Hugging Face's
//! `WhisperFeatureExtractor(chunk_length=8)` makes them with
//! `do_normalize=True` — the input Smart Turn v3 was trained on
//! (pipecat-ai/smart-turn's `inference.py`).
//!
//! The steps: keep the last 8 s (zeros in front of a shorter turn), zero
//! mean and unit variance over all of it, a 400-sample periodic Hann window
//! every 160 samples (reflect-padded by 200 at each end), the power
//! spectrum, Slaney's mel filters (0–8 kHz), `log10` (floor 1e-10), the last
//! frame dropped, everything at least the loudest band − 8, then `(x+4)/4`.
//!
//! The 400-point DFT is done directly with tables (no FFT crate): ~128 M
//! multiply-adds at worst, and a frame that's all one value (the zeros in
//! front of a short turn) is worked out once. Pure; checked against the
//! Python extractor's numbers in the tests.

pub const RATE: usize = 16_000;
pub const SECONDS: usize = 8;
pub const SAMPLES: usize = RATE * SECONDS;
pub const N_FFT: usize = 400;
pub const HOP: usize = 160;
pub const BINS: usize = N_FFT / 2 + 1;
pub const MELS: usize = 80;
pub const FRAMES: usize = SAMPLES / HOP;

/// The tables, made once ([`Mel::new`]).
pub struct Mel {
    window: Vec<f32>,
    cos: Vec<f32>,
    sin: Vec<f32>,
    /// `MELS × BINS`, row by row.
    filters: Vec<f32>,
    /// The window's own power spectrum (a constant frame's, times c²).
    window_power: Vec<f32>,
}

fn hz_to_mel(hz: f64) -> f64 {
    let f_sp = 200.0 / 3.0;
    let min_log_hz = 1000.0;
    let min_log_mel = min_log_hz / f_sp;
    let logstep = 6.4f64.ln() / 27.0;
    if hz >= min_log_hz {
        min_log_mel + (hz / min_log_hz).ln() / logstep
    } else {
        hz / f_sp
    }
}

fn mel_to_hz(mel: f64) -> f64 {
    let f_sp = 200.0 / 3.0;
    let min_log_hz = 1000.0;
    let min_log_mel = min_log_hz / f_sp;
    let logstep = 6.4f64.ln() / 27.0;
    if mel >= min_log_mel {
        min_log_hz * (logstep * (mel - min_log_mel)).exp()
    } else {
        mel * f_sp
    }
}

/// Slaney-style mel filters with Slaney normalisation, as `MELS × BINS`.
fn filters() -> Vec<f32> {
    let (lo, hi) = (hz_to_mel(0.0), hz_to_mel(8000.0));
    let points: Vec<f64> = (0..MELS + 2).map(|i| mel_to_hz(lo + (hi - lo) * i as f64 / (MELS + 1) as f64)).collect();
    let fft: Vec<f64> = (0..BINS).map(|k| (RATE / 2) as f64 * k as f64 / (BINS - 1) as f64).collect();
    let mut out = vec![0.0f32; MELS * BINS];
    for m in 0..MELS {
        let (left, centre, right) = (points[m], points[m + 1], points[m + 2]);
        let enorm = 2.0 / (right - left);
        for (k, &f) in fft.iter().enumerate() {
            let down = (f - left) / (centre - left);
            let up = (right - f) / (right - centre);
            let v = down.min(up).max(0.0);
            out[m * BINS + k] = (v * enorm) as f32;
        }
    }
    out
}

impl Default for Mel {
    fn default() -> Self {
        Mel::new()
    }
}

impl Mel {
    pub fn new() -> Mel {
        let window: Vec<f32> = (0..N_FFT).map(|n| (0.5 - 0.5 * (2.0 * std::f64::consts::PI * n as f64 / N_FFT as f64).cos()) as f32).collect();
        let mut cos = vec![0.0f32; BINS * N_FFT];
        let mut sin = vec![0.0f32; BINS * N_FFT];
        for k in 0..BINS {
            for n in 0..N_FFT {
                let a = 2.0 * std::f64::consts::PI * ((k * n) % N_FFT) as f64 / N_FFT as f64;
                cos[k * N_FFT + n] = a.cos() as f32;
                sin[k * N_FFT + n] = a.sin() as f32;
            }
        }
        let mut mel = Mel { window: window.clone(), cos, sin, filters: filters(), window_power: vec![0.0; BINS] };
        mel.window_power = mel.power(&window);
        mel
    }

    /// The power spectrum of one windowed frame.
    fn power(&self, frame: &[f32]) -> Vec<f32> {
        let mut out = vec![0.0f32; BINS];
        for (k, o) in out.iter_mut().enumerate() {
            let c = &self.cos[k * N_FFT..(k + 1) * N_FFT];
            let s = &self.sin[k * N_FFT..(k + 1) * N_FFT];
            let (mut re, mut im) = (0.0f32, 0.0f32);
            for n in 0..N_FFT {
                re += frame[n] * c[n];
                im += frame[n] * s[n];
            }
            *o = re * re + im * im;
        }
        out
    }

    /// The features of `audio` (16 kHz mono; its last 8 s), `MELS × FRAMES`
    /// row by row — the model's `input_features` for one turn.
    pub fn features(&self, audio: &[f32]) -> Vec<f32> {
        // The last 8 s, zeros in front.
        let mut x = vec![0.0f32; SAMPLES];
        let take = audio.len().min(SAMPLES);
        x[SAMPLES - take..].copy_from_slice(&audio[audio.len() - take..]);
        // Zero mean, unit variance (over all 8 s, the zeros too).
        let mean = x.iter().map(|&v| f64::from(v)).sum::<f64>() / SAMPLES as f64;
        let var = x.iter().map(|&v| (f64::from(v) - mean).powi(2)).sum::<f64>() / SAMPLES as f64;
        let scale = 1.0 / (var + 1e-7).sqrt();
        for v in x.iter_mut() {
            *v = ((f64::from(*v) - mean) * scale) as f32;
        }
        // Reflect padding, as numpy's "reflect" (the edge sample not repeated).
        let pad = N_FFT / 2;
        let mut p = Vec::with_capacity(SAMPLES + 2 * pad);
        p.extend((1..=pad).rev().map(|i| x[i]));
        p.extend_from_slice(&x);
        p.extend((1..=pad).map(|i| x[SAMPLES - 1 - i]));
        // Mel energies per frame (the 801st frame is dropped, so never made).
        let mut logs = vec![0.0f32; MELS * FRAMES];
        let mut frame = vec![0.0f32; N_FFT];
        for t in 0..FRAMES {
            let raw = &p[t * HOP..t * HOP + N_FFT];
            let first = raw[0];
            let power = if raw.iter().all(|&v| v == first) {
                let c2 = first * first;
                self.window_power.iter().map(|&w| w * c2).collect()
            } else {
                for n in 0..N_FFT {
                    frame[n] = raw[n] * self.window[n];
                }
                self.power(&frame)
            };
            for m in 0..MELS {
                let f = &self.filters[m * BINS..(m + 1) * BINS];
                let e: f32 = f.iter().zip(&power).map(|(a, b)| a * b).sum();
                logs[m * FRAMES + t] = e.max(1e-10).log10();
            }
        }
        let top = logs.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        for v in logs.iter_mut() {
            *v = (v.max(top - 8.0) + 4.0) / 4.0;
        }
        logs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slaney_mel_scale_turns_at_1_khz_and_comes_back() {
        assert!((hz_to_mel(1000.0) - 15.0).abs() < 1e-9);
        for hz in [0.0, 300.0, 999.0, 1000.0, 4000.0, 8000.0] {
            assert!((mel_to_hz(hz_to_mel(hz)) - hz).abs() < 1e-6, "{hz}");
        }
    }

    #[test]
    fn eight_seconds_make_80_bands_of_800_frames_in_whispers_range() {
        let mel = Mel::new();
        let tone: Vec<f32> = (0..RATE * 2).map(|i| (i as f32 * 440.0 * std::f32::consts::TAU / RATE as f32).sin() * 0.3).collect();
        let f = mel.features(&tone);
        assert_eq!(f.len(), MELS * FRAMES);
        let top = f.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let low = f.iter().copied().fold(f32::INFINITY, f32::min);
        assert!(f.iter().all(|v| v.is_finite()));
        // At most 8 below the top in log10, so a range of 2 after (x+4)/4.
        assert!(top - low <= 2.0 + 1e-5, "{top} {low}");
        // The 440 Hz tone's band is loud in the last frames, not the padding.
        let band = (0..MELS).max_by(|&a, &b| f[a * FRAMES + 700].total_cmp(&f[b * FRAMES + 700])).unwrap();
        assert!((5..=12).contains(&band), "{band}");
        assert!(f[band * FRAMES + 700] > f[band * FRAMES + 100] + 0.5);
    }

    /// Numbers from Hugging Face's `WhisperFeatureExtractor(chunk_length=8)`
    /// (`do_normalize=True`) for the same input: a 1 s ramp of two tones.
    #[test]
    fn the_features_match_the_python_extractor() {
        let audio: Vec<f32> = (0..RATE)
            .map(|i| {
                let t = i as f32 / RATE as f32;
                0.25 * (t * 300.0 * std::f32::consts::TAU).sin() + 0.1 * t * (t * 2500.0 * std::f32::consts::TAU).sin()
            })
            .collect();
        let f = Mel::new().features(&audio);
        for &(m, t, want) in REFERENCE {
            let got = f[m * FRAMES + t];
            assert!((got - want).abs() < 2e-3, "band {m} frame {t}: {got} vs {want}");
        }
    }

    // (band, frame, value) — filled from the Python extractor.
    const REFERENCE: &[(usize, usize, f32)] = &[
        (0, 0, -0.14131),
        (5, 700, 1.61576),
        (8, 750, 1.81272),
        (20, 799, 0.60201),
        (40, 650, -0.14131),
        (79, 799, 0.02025),
        (10, 100, -0.14131),
    ];
}
