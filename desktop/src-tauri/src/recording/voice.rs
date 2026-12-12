//! **What you say while recording** (12 Dec 2026, the maintainer: "record
//! my own voice … when I'm recording a video, and then that gets sent"):
//! the microphone heard while the screen records, each stretch of speech
//! transcribed on this PC as it ends, on the frames' clock — "0:03.2 the bag
//! isn't coming in nicely" — so Claude knows which moment you meant.
//!
//! - **The microphone**: the first in your order that opens, as meeting
//!   notes' "You" (`mics::candidates`), its own stream for the recording
//!   (cpal shares it with a dictation's). "Transcribe what I say while
//!   recording" (`recording_voice`, on) turns it off; the Yap bar shows 🎙
//!   while it listens.
//! - **Your voice in the video** (12 Dec 2026, the maintainer: "I'd like to
//!   hear my own voice … in the recording"): the same stream, at the
//!   microphone's own rate made 48 kHz ([`Feed`], in its callback, so a slow
//!   transcription never holds the sound up), goes into the video
//!   (`encode.rs`), kept to the recording's clock: kept as long as the
//!   recording is. The words go to the model; the sound only into the file.
//! - **Stretches of speech** ([`Segmenter`], pure): 30 ms frames against a
//!   noise floor that follows the room; a stretch ends after 700 ms of quiet
//!   (or at 15 s), with a little of the quiet before it so the first word
//!   isn't clipped.
//! - **Transcribed** by the warm speech engine, lent in turns
//!   (`lease_engine`, as meeting notes' chunks are), with the dictionary's
//!   corrections; each line at its first word's moment when the engine
//!   gives word times, else the stretch's start.
//! - **Not twice**: while a dictation or a Voice Assistant question records
//!   (the words are going somewhere else), the narration hears silence.
//!
//! A test run hears nothing real: it takes the lines a test staged
//! (`e2e_recording_said`). Logs: counts and lengths only.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::encode::{lead_in, to_i16, SoundIn, SOUND_RATE};

/// The rate everything here is at.
const RATE: usize = 16_000;
/// One frame of the speech detector.
const FRAME: usize = RATE * 30 / 1000;
/// Quiet that ends a stretch.
const END_SILENCE_MS: usize = 700;
/// A stretch is cut here even if you don't pause.
const MAX_STRETCH_MS: usize = 15_000;
/// Speech shorter than this (a cough, a click) is no stretch.
const MIN_SPEECH_MS: usize = 250;
/// Quiet kept before a stretch, so its first word isn't clipped.
const PRE_ROLL_MS: usize = 200;

/// One thing said, on the recording's clock.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Said {
    pub t_ms: u64,
    pub text: String,
}

/// A stretch of speech, in samples from the start of what was heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stretch {
    pub start: usize,
    pub end: usize,
}

/// **Finds stretches of speech** in audio fed to it a piece at a time.
/// Pure.
#[derive(Debug, Default)]
pub struct Segmenter {
    /// Samples seen so far (whole frames only; the rest waits in `carry`).
    at: usize,
    carry: Vec<f32>,
    /// The room's level: the quiet frames' energy, followed slowly.
    floor: f32,
    /// The stretch under way: where it started, where speech was last heard.
    open: Option<(usize, usize)>,
    /// Speech heard in the stretch under way (samples).
    voiced: usize,
}

impl Segmenter {
    fn threshold(&self) -> f32 {
        (self.floor * 3.0).max(0.012)
    }

    /// Feed `samples`; the stretches that ended in them.
    pub fn push(&mut self, samples: &[f32]) -> Vec<Stretch> {
        let mut out = Vec::new();
        self.carry.extend_from_slice(samples);
        let whole = self.carry.len() / FRAME * FRAME;
        let frames: Vec<f32> = self.carry.drain(..whole).collect();
        for f in frames.as_chunks::<FRAME>().0 {
            let rms = (f.iter().map(|s| s * s).sum::<f32>() / FRAME as f32).sqrt();
            let start = self.at;
            self.at += FRAME;
            let speech = rms > self.threshold();
            if !speech {
                // The floor follows quiet frames (quickly down, slowly up).
                self.floor = if self.floor == 0.0 || rms < self.floor { rms } else { self.floor * 0.98 + rms * 0.02 };
            }
            match (&mut self.open, speech) {
                (None, true) => {
                    self.open = Some((start.saturating_sub(PRE_ROLL_MS * RATE / 1000), self.at));
                    self.voiced = FRAME;
                }
                (Some((_, last)), true) => {
                    *last = self.at;
                    self.voiced += FRAME;
                }
                _ => {}
            }
            if let Some((s, last)) = self.open {
                let quiet = self.at - last;
                let long = self.at - s >= MAX_STRETCH_MS * RATE / 1000;
                if quiet >= END_SILENCE_MS * RATE / 1000 || long {
                    if self.voiced >= MIN_SPEECH_MS * RATE / 1000 {
                        out.push(Stretch { start: s, end: if long { self.at } else { last } });
                    }
                    self.open = None;
                    self.voiced = 0;
                }
            }
        }
        out
    }

    /// The end of what's heard: the stretch under way, if it was speech.
    pub fn flush(&mut self) -> Option<Stretch> {
        let open = self.open.take()?;
        let enough = self.voiced >= MIN_SPEECH_MS * RATE / 1000;
        self.voiced = 0;
        enough.then_some(Stretch { start: open.0, end: open.1 })
    }
}

/// **The video's sound**, fed from the microphone's own callback, at its own
/// rate made [`SOUND_RATE`], kept to the recording's clock (`t0`).
struct Feed {
    input: SoundIn,
    t0: Instant,
}

impl Feed {
    fn take(&mut self, mono: &[f32], rate: u32) {
        let at = if rate != SOUND_RATE { crate::dictation::pipeline::resample_linear(mono, rate, SOUND_RATE) } else { mono.to_vec() };
        let elapsed = (self.t0.elapsed().as_micros() as u64 * u64::from(SOUND_RATE) / 1_000_000) as usize;
        let quiet = lead_in(self.input.sent(), at.len(), elapsed);
        let mut piece = vec![0i16; quiet];
        piece.extend(to_i16(&at));
        self.input.send(piece);
    }
}

/// The video's sound while the microphone is heard (`None` once it's over).
type Sound = Arc<Mutex<Option<Feed>>>;

/// The narration under way: [`finish`](Narration::finish) ends it.
pub struct Narration {
    stop: Arc<AtomicBool>,
    done: Option<std::thread::JoinHandle<Vec<Said>>>,
    /// The microphone is open (the bar's 🎙).
    pub listening: bool,
}

impl Narration {
    /// Stop listening (the video's sound ends with it at once); the last
    /// stretch is transcribed while the video is finished.
    pub fn wind_down(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }

    /// Stop listening, transcribe the last stretch, and give every line.
    pub fn finish(mut self) -> Vec<Said> {
        self.stop.store(true, Ordering::SeqCst);
        self.done.take().and_then(|d| d.join().ok()).unwrap_or_default()
    }
}

impl Drop for Narration {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

/// A test run's lines for the next recording (`e2e_recording_said`).
#[cfg(debug_assertions)]
static STAGED: Mutex<Option<Vec<Said>>> = Mutex::new(None);

/// Test mode: what the next recording "heard".
#[cfg(debug_assertions)]
pub fn stage(lines: Vec<Said>) {
    *STAGED.lock().unwrap_or_else(|p| p.into_inner()) = Some(lines);
}

/// **Start listening** for a recording that started at `t0` (the frames'
/// clock), the sound going into its video by `sound`. `None`: off, or no
/// microphone (the recording goes on without; `sound`, dropped, ends).
pub fn start(app: &tauri::AppHandle, t0: Instant, sound: Option<SoundIn>) -> Option<Narration> {
    if !crate::config::load().recording_voice {
        return None;
    }
    let stop = Arc::new(AtomicBool::new(false));
    #[cfg(debug_assertions)]
    if crate::snip::faking() {
        let staged = STAGED.lock().unwrap_or_else(|p| p.into_inner()).take().unwrap_or_default();
        let flag = Arc::clone(&stop);
        let done = std::thread::spawn(move || {
            while !flag.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(50));
            }
            staged
        });
        return Some(Narration { stop, done: Some(done), listening: true });
    }
    let slot = engine_slot(app)?;
    let sound: Sound = Arc::new(Mutex::new(sound.map(|input| Feed { input, t0 })));
    let heard: Arc<Mutex<Vec<f32>>> = Arc::new(Mutex::new(Vec::new()));
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<bool>();
    let flag = Arc::clone(&stop);
    let feed = Arc::clone(&heard);
    let done = std::thread::Builder::new()
        .name("record-voice".into())
        .spawn(move || listen(feed, flag, ready_tx, slot, t0, sound))
        .ok()?;
    let listening = ready_rx.recv_timeout(Duration::from_secs(5)).unwrap_or(false);
    if !listening {
        stop.store(true, Ordering::SeqCst);
        let _ = done.join();
        return None;
    }
    Some(Narration { stop, done: Some(done), listening })
}

fn engine_slot(app: &tauri::AppHandle) -> Option<crate::dictation::pipeline::EngineSlot> {
    use tauri::Manager;
    let state = app.state::<crate::AppState>();
    let guard = state.pipeline.lock().ok()?;
    guard.as_ref().map(|p| p.engine_slot())
}

/// The listening thread: the stream open (cpal's are `!Send`), stretches
/// found as they end and transcribed one after another.
fn listen(
    heard: Arc<Mutex<Vec<f32>>>,
    stop: Arc<AtomicBool>,
    ready: std::sync::mpsc::Sender<bool>,
    slot: crate::dictation::pipeline::EngineSlot,
    t0: Instant,
    sound: Sound,
) -> Vec<Said> {
    let opened = open_mic(Arc::clone(&heard), Arc::clone(&sound));
    let Some(_stream) = opened else {
        let _ = ready.send(false);
        return Vec::new();
    };
    // Where the heard audio starts on the frames' clock.
    let offset_ms = t0.elapsed().as_millis() as u64;
    let _ = ready.send(true);
    let mut seg = Segmenter::default();
    // Everything heard (16 kHz), for cutting the stretches out of.
    let mut all: Vec<f32> = Vec::new();
    let mut said = Vec::new();
    let mut stretches = 0usize;
    loop {
        let ended = stop.load(Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(100));
        let mut new: Vec<f32> = std::mem::take(&mut *heard.lock().unwrap_or_else(|p| p.into_inner()));
        // A dictation or a Voice Assistant question records: its words go
        // somewhere else, so the narration hears silence meanwhile.
        if crate::dictation::pipeline::dictation_state().1 {
            new.iter_mut().for_each(|s| *s = 0.0);
        }
        all.extend_from_slice(&new);
        let mut found = seg.push(&new);
        if ended {
            found.extend(seg.flush());
            // The video's sound ends now, before the last transcription.
            drop(sound.lock().unwrap_or_else(|p| p.into_inner()).take());
        }
        for s in found {
            stretches += 1;
            let end = s.end.min(all.len());
            if let Some(line) = transcribe(&slot, &all[s.start.min(end)..end], offset_ms + (s.start * 1000 / RATE) as u64) {
                said.push(line);
            }
        }
        if ended {
            break;
        }
    }
    tracing::info!(stretches, lines = said.len(), secs = all.len() / RATE, "recording: what was said, transcribed");
    said
}

/// One stretch transcribed (`None`: nothing in it, or no engine).
fn transcribe(slot: &crate::dictation::pipeline::EngineSlot, samples: &[f32], at_ms: u64) -> Option<Said> {
    let samples = samples.to_vec();
    let slot = Arc::clone(slot);
    let cfg = crate::config::load();
    let language = (cfg.selected_language != "auto").then(|| cfg.selected_language.clone());
    let timed = tauri::async_runtime::block_on(async move {
        let lease = crate::dictation::pipeline::lease_engine(&slot, Duration::from_secs(30)).await.ok()?;
        tokio::task::spawn_blocking(move || lease.engine().map(|e| e.transcribe_timed(&samples, language.as_deref(), false, None)))
            .await
            .ok()
            .flatten()
            .and_then(Result::ok)
    })?;
    let text = crate::dictation::pipeline::apply_corrections(timed.text.trim(), &cfg).trim().to_string();
    if text.is_empty() {
        return None;
    }
    // (Word times are seconds from the stretch's start.)
    let first = timed.words.first().map(|w| (w.start.max(0.0) * 1000.0).round() as u64).unwrap_or(0);
    Some(Said { t_ms: at_ms + first, text })
}

/// The microphone's stream, feeding `heard` at 16 kHz mono and the video's
/// `sound` at its own rate: the first in the person's order that opens.
fn open_mic(heard: Arc<Mutex<Vec<f32>>>, sound: Sound) -> Option<cpal::Stream> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use crate::dictation::mics::Target;
    let order = crate::config::load().mic_order;
    let present = crate::dictation::mics::present();
    let host = cpal::default_host();
    for target in crate::dictation::mics::candidates(&order, present.as_deref(), &[]) {
        let device = match &target {
            Target::Mic(ep) => crate::dictation::mics::input_device(&host, ep).ok().flatten(),
            Target::Default => host.default_input_device(),
        };
        let Some(device) = device else { continue };
        let Ok(config) = device.default_input_config() else { continue };
        let rate = config.sample_rate();
        let channels = config.channels();
        let stream_config = cpal::StreamConfig { channels, sample_rate: rate, buffer_size: cpal::BufferSize::Default };
        let feed = Arc::clone(&heard);
        let video = Arc::clone(&sound);
        let built = device.build_input_stream(
            &stream_config,
            move |data: &[f32], _: &cpal::InputCallbackInfo| {
                let ch = channels as usize;
                let mono: Vec<f32> = if ch > 1 { data.chunks_exact(ch).map(|f| f.iter().sum::<f32>() / ch as f32).collect() } else { data.to_vec() };
                if let Some(f) = video.lock().unwrap_or_else(|p| p.into_inner()).as_mut() {
                    f.take(&mono, rate);
                }
                let at16 = if rate != crate::dictation::pipeline::TARGET_SAMPLE_RATE {
                    crate::dictation::pipeline::resample_linear(&mono, rate, crate::dictation::pipeline::TARGET_SAMPLE_RATE)
                } else {
                    mono
                };
                feed.lock().unwrap_or_else(|p| p.into_inner()).extend_from_slice(&at16);
            },
            |err| tracing::info!("recording: the microphone's stream stopped ({err})"),
            None,
        );
        if let Ok(stream) = built {
            if stream.play().is_ok() {
                tracing::info!(native_rate = rate, channels, "recording: listening to the microphone");
                return Some(stream);
            }
        }
    }
    tracing::info!("recording: no microphone opened; recording without what's said");
    None
}

/// What a model is told of what was said. Pure.
pub fn lines_text(said: &[Said]) -> String {
    said.iter().map(|s| format!("{}  {}", super::frames::stamp(s.t_ms), s.text)).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(ms: usize, level: f32) -> Vec<f32> {
        (0..ms * RATE / 1000).map(|i| level * ((i as f32) * 0.3).sin()).collect()
    }

    #[test]
    fn speech_between_pauses_is_one_stretch_each() {
        let mut seg = Segmenter::default();
        let mut audio = tone(500, 0.001);
        audio.extend(tone(800, 0.3)); // speech 0.5–1.3 s
        audio.extend(tone(900, 0.001));
        audio.extend(tone(600, 0.3)); // speech 2.2–2.8 s
        audio.extend(tone(1_000, 0.001));
        let mut found = Vec::new();
        for piece in audio.chunks(1_600) {
            found.extend(seg.push(piece));
        }
        assert_eq!(found.len(), 2);
        let ms = |s: usize| s * 1000 / RATE;
        assert!((280..=330).contains(&ms(found[0].start)), "{:?}", found[0]);
        assert!((1_280..=1_340).contains(&ms(found[0].end)), "{:?}", found[0]);
        assert!((1_980..=2_030).contains(&ms(found[1].start)), "{:?}", found[1]);
    }

    #[test]
    fn a_click_is_no_stretch_and_a_long_talk_is_cut() {
        let mut seg = Segmenter::default();
        let mut audio = tone(500, 0.001);
        audio.extend(tone(90, 0.4)); // a click
        audio.extend(tone(1_000, 0.001));
        assert!(seg.push(&audio).is_empty());
        let long = tone(16_000, 0.3);
        let found = seg.push(&long);
        assert_eq!(found.len(), 1, "cut at 15 s");
        // Still talking at the stop: flushed.
        assert!(seg.flush().is_some());
    }

    #[test]
    fn the_lines_read_with_their_moments() {
        let said = vec![Said { t_ms: 3_200, text: "the bag isn't coming in nicely".into() }, Said { t_ms: 7_900, text: "now it spins".into() }];
        assert_eq!(lines_text(&said), "0:03.2  the bag isn't coming in nicely\n0:07.9  now it spins");
    }
}
