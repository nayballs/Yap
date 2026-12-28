//! **Test mode: a voice played into a call** (debug builds only; Yap Lab's
//! `call say` and `call play`, `docs/lab.md`).
//!
//! A test run's made-up mic is a steady tone, so the call hears silence there
//! and its turns are staged as words (`e2e_call_said`): nothing of the
//! listening path runs. Here a voice file (a WAV of Windows' own voice with
//! pauses in it, or a recording's sound) is decoded to 16 kHz mono and fed
//! to the call's thread at the pace it was spoken, 30 ms at a time, exactly
//! where the mic's audio goes — so the echo canceller, the ear (Silero and
//! Smart Turn, when their models are in the data folder), the turn detector,
//! the live words and the speech engine (an `engines` build) all run as on a
//! real call. The made-up mic is left out meanwhile ([`playing`]), or its
//! silence would land between the voice's blocks.
//!
//! The file's audio is never kept or logged: only its length.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::AppHandle;

/// One block: the call's own frame size (30 ms at 16 kHz).
const BLOCK: usize = super::turn::FRAME;
const RATE: f32 = 16_000.0;

/// A voice is being played into the call: the made-up mic is left out.
static PLAYING: AtomicBool = AtomicBool::new(false);
/// Bumped by each play and each stop: an older play's thread stops.
static PLAY_GEN: AtomicU64 = AtomicU64::new(0);

/// A voice is being played into the call ([`super::audio`] drops the mic's meanwhile).
pub fn playing() -> bool {
    PLAYING.load(Ordering::SeqCst)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Played {
    pub call_id: u64,
    /// The file's length, in seconds.
    pub seconds: f32,
    /// When the first block went in (ms since the epoch): the lab's clock for the voice.
    pub started_ms: u64,
}

/// The blocks of `samples`, 30 ms each (the last padded with silence). Pure.
pub fn blocks(samples: &[f32]) -> Vec<Vec<f32>> {
    samples
        .chunks(BLOCK)
        .map(|c| {
            let mut b = c.to_vec();
            b.resize(BLOCK, 0.0);
            b
        })
        .collect()
}

/// Feed one block to call `id`'s thread. `false`: that call is over.
fn feed(id: u64, block: Vec<f32>) -> bool {
    let g = super::lock();
    let Some(l) = g.as_ref().filter(|l| l.id == id) else { return false };
    if !l.muted.load(Ordering::Relaxed) {
        if let Err(std::sync::mpsc::TrySendError::Full(_)) = l.tx.try_send(block) {
            tracing::debug!("Call replay: the listening thread fell behind; a block dropped");
        }
    }
    true
}

/// **Play `path` into the call on now**: decoded, the speech model warmed as
/// a real call's start does, then fed at the pace it was spoken (`speed`
/// 1.0, up to 4× for a long recording). Returns once it has started; the
/// voice goes on in its own thread until it ends, the call ends, or
/// [`e2e_call_play_stop`].
#[tauri::command]
pub async fn e2e_call_play(app: AppHandle, path: String, speed: Option<f32>) -> Result<Played, String> {
    if !crate::shell::e2e::active() {
        return Err("Only in test mode".into());
    }
    let id = super::lock().as_ref().map(|l| l.id).ok_or("No call")?;
    let file = std::path::PathBuf::from(&path);
    let samples = tokio::task::spawn_blocking(move || crate::dictation::media::decode_to_16k_mono(&file))
        .await
        .map_err(|e| format!("The decoding crashed: {e}"))??;
    if samples.is_empty() {
        return Err("The file has no sound".into());
    }
    let seconds = samples.len() as f32 / RATE;
    // A real call warms the speech model at its start (its first transcription is the slow one);
    // a test run's start skips it, so it's done here.
    if let Some(ear) = super::ear_of(&app) {
        let _ = ear.question(vec![0.0; 16_000], false, &[]).await;
    }
    let speed = speed.unwrap_or(1.0).clamp(0.25, 4.0);
    let gen = PLAY_GEN.fetch_add(1, Ordering::SeqCst) + 1;
    PLAYING.store(true, Ordering::SeqCst);
    let started_ms = super::now_ms();
    tracing::info!(id, seconds, speed, "Call replay: a voice played into the call");
    let spawned = std::thread::Builder::new().name("yap-call-replay".into()).spawn(move || {
        let began = Instant::now();
        let every = Duration::from_secs_f32(BLOCK as f32 / RATE / speed);
        for (n, block) in blocks(&samples).into_iter().enumerate() {
            if PLAY_GEN.load(Ordering::SeqCst) != gen || !feed(id, block) {
                break;
            }
            // Paced from the start, so the sleeps' own lateness never adds up.
            let due = every * (n as u32 + 1);
            if let Some(wait) = due.checked_sub(began.elapsed()) {
                std::thread::sleep(wait);
            }
        }
        if PLAY_GEN.load(Ordering::SeqCst) == gen {
            PLAYING.store(false, Ordering::SeqCst);
        }
        tracing::info!(id, ms = began.elapsed().as_millis() as u64, "Call replay: the voice ended");
    });
    if let Err(e) = spawned {
        PLAYING.store(false, Ordering::SeqCst);
        return Err(format!("The voice couldn't start: {e}"));
    }
    Ok(Played { call_id: id, seconds, started_ms })
}

/// Stop the voice being played (the call goes on, hearing the made-up mic's silence again).
#[tauri::command]
pub fn e2e_call_play_stop() {
    PLAY_GEN.fetch_add(1, Ordering::SeqCst);
    PLAYING.store(false, Ordering::SeqCst);
}

/// Whether a voice is still being played (the lab waits for its end).
#[tauri::command]
pub fn e2e_call_playing() -> bool {
    playing()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_voice_goes_in_whole_frames_the_last_padded_with_silence() {
        let b = blocks(&vec![0.5; BLOCK * 2 + 10]);
        assert_eq!(b.len(), 3);
        assert!(b.iter().all(|x| x.len() == BLOCK));
        assert_eq!(b[2][9], 0.5);
        assert_eq!(b[2][10], 0.0);
        assert!(blocks(&[]).is_empty());
    }
}
