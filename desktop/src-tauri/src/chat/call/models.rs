//! **The call's two small listening models**, downloaded the first time a
//! call starts (in the background: the call works without them, on loudness
//! and a longer pause, until they're there):
//!
//! - **Silero VAD v4** (MIT, ~1.8 MB): speech or not, every 30 ms. The
//!   vendored transcribe-rs's `SileroVad` runs it (its inputs `input`, `sr`,
//!   `h`, `c` are v4's).
//! - **Smart Turn v3.2** (pipecat-ai, BSD-2, ~8.7 MB, int8 for the CPU):
//!   whether a pause sounds like the end of a turn (`smart_turn.rs`).
//!
//! Both pinned to a commit and checked by SHA-256, into
//! `<data>/models/call/`. Nothing else is ever fetched for a call.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

pub struct Model {
    pub file: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub size: u64,
}

pub const SILERO: Model = Model {
    file: "silero_vad_v4.onnx",
    url: "https://huggingface.co/freddyaboulton/silero-vad/resolve/f342a2697e1047b05938eac8fef1ad3b8183fb37/silero_vad.onnx",
    sha256: "591f853590d11ddde2f2a54f9e7ccecb2533a8af7716330e8adfa6f3849787a9",
    size: 1_807_524,
};

pub const SMART_TURN: Model = Model {
    file: "smart-turn-v3.2-cpu.onnx",
    url: "https://huggingface.co/pipecat-ai/smart-turn-v3/resolve/f766f81d3cfdf7737ac64aad813d91bbfd56bf93/smart-turn-v3.2-cpu.onnx",
    sha256: "2bb026316b14a660486a75b1733cd3fbab8c2fd0314dc9af7be49f8cca967e4f",
    size: 8_679_182,
};

pub const ALL: [&Model; 2] = [&SILERO, &SMART_TURN];

pub fn dir() -> PathBuf {
    crate::config::data_dir().join("models").join("call")
}

pub fn path(m: &Model) -> PathBuf {
    dir().join(m.file)
}

/// Downloaded (and whole: its size; the hash was checked when it came).
pub fn installed(m: &Model) -> bool {
    std::fs::metadata(path(m)).is_ok_and(|md| md.len() == m.size)
}

static FETCHING: AtomicBool = AtomicBool::new(false);

/// Fetch whichever isn't here yet, once at a time; quietly (a call doesn't
/// wait for it, and a failure is tried again at the next call).
pub async fn ensure() {
    if ALL.iter().all(|m| installed(m)) || FETCHING.swap(true, Ordering::SeqCst) {
        return;
    }
    for m in ALL {
        if installed(m) {
            continue;
        }
        match fetch(m).await {
            Ok(()) => tracing::info!(file = m.file, "Call: listening model downloaded"),
            Err(e) => tracing::warn!(file = m.file, error = %e, "Call: listening model didn't download"),
        }
    }
    FETCHING.store(false, Ordering::SeqCst);
}

async fn fetch(m: &Model) -> Result<(), String> {
    let dest = path(m);
    tokio::fs::create_dir_all(dir()).await.map_err(|e| e.to_string())?;
    let partial = dest.with_extension("onnx.partial");
    let ticket = crate::shell::download::Ticket::unlisted();
    crate::shell::download::fetch(
        crate::shell::download::Fetch { url: m.url, partial: &partial, size: Some(m.size), what: crate::privacy::net::Download::SpeechModel, ticket: &ticket },
        &|_| {},
    )
    .await?;
    let (check, sha) = (partial.clone(), m.sha256);
    let ok = tokio::task::spawn_blocking(move || crate::speakers::diarize::registry::sha256(&check).is_ok_and(|s| s.eq_ignore_ascii_case(sha)))
        .await
        .unwrap_or(false);
    if !ok {
        let _ = tokio::fs::remove_file(&partial).await;
        return Err("the download didn't match its checksum".into());
    }
    tokio::fs::rename(&partial, &dest).await.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_model_is_pinned_to_a_commit_and_a_hash() {
        for m in ALL {
            assert!(m.url.starts_with("https://huggingface.co/"), "{}", m.url);
            assert!(m.url.contains("/resolve/") && !m.url.contains("/resolve/main/"), "{}", m.url);
            assert_eq!(m.sha256.len(), 64);
            assert!(m.sha256.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
            assert!(m.size > 1_000_000);
        }
    }
}
