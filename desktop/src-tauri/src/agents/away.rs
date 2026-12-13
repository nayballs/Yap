//! **Compacting while you're away** (13 Dec 2026, the Claude app's
//! "Compacted session while you were away · from 422.5K tokens", which the
//! maintainer noticed): a Code chat that works directly, grown long and left
//! alone, is compacted in the background by Claude Code's own `/compact`
//! (`slash::compact_chat_as`), so the person's next message starts on the
//! summary. Without it Claude Code compacts by itself only near the model's
//! context limit, in the middle of a turn, while the person waits; and every
//! turn of a long chat reads its whole context again. Its line in the thread
//! ("Compacted while you were away · from 422k tokens ›", the summary under
//! it on a click) is kept with the chat's choices (`menu::Compacted`).
//!
//! When, all of these ([`due`], pure):
//! - "Compact long chats while you're away" on (Settings → Yap Code,
//!   `agents_compact_away`, on by default), Yap Code on, the chat works
//!   directly (`chat/turn.rs` `goes_to_session`);
//! - its context at least [`threshold`]: 60 % of the model's window, at
//!   most [`MOST`] tokens ([`WINDOW_UNKNOWN`] where the window isn't known),
//!   so a chat is compacted well before Claude Code's own compaction near the
//!   limit;
//! - left alone: nothing of it working or queued, no Rewind waiting
//!   (`slash::compact_ready`), its latest turn over [`LEFT_SECS`] ago;
//! - the person away from it: nobody has touched this PC for [`AWAY_SECS`]
//!   (Windows' last input), or Chat doesn't show this chat;
//! - not tried after this turn already: each turn is tried once, whatever
//!   came of it (a compaction that failed waits for the chat's next turn).
//!
//! One chat at a time, looked at every minute while Yap runs; never in a
//! test run, where `e2e_code_compact_away` runs one pass. A message sent
//! while it runs waits for it (`runner::turn`, `slash::until_compacted`).
//! Paid as the chat is (its plan or key). The log has ids and counts only.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use super::store::Agent;

/// How often the chats are looked at.
pub const EVERY: Duration = Duration::from_secs(60);
/// A chat left alone this long since its latest turn ended (seconds).
pub const LEFT_SECS: u64 = 15 * 60;
/// Nobody has touched this PC this long (seconds): the person is away.
pub const AWAY_SECS: u64 = 10 * 60;
/// A chat is compacted at most this full (tokens), whatever its window.
pub const MOST: u64 = 200_000;
/// How full a chat whose model's window isn't known is compacted at.
pub const WINDOW_UNKNOWN: u64 = 150_000;

/// **How full a chat is compacted at**: 60 % of its model's `window`, at
/// most [`MOST`] (200k of a 1M window, 120k of 200k); [`WINDOW_UNKNOWN`]
/// where it isn't known (0). Pure.
pub fn threshold(window: u64) -> u64 {
    if window == 0 {
        WINDOW_UNKNOWN
    } else {
        (window / 10 * 6).min(MOST)
    }
}

/// What [`due`] weighs, for one chat.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Facts {
    /// Its context now, and its model's window (0: not known), in tokens.
    pub context: u64,
    pub window: u64,
    /// Seconds since its latest turn ended.
    pub left_secs: u64,
    /// Seconds since anyone touched this PC (`None`: Windows can't say).
    pub away_secs: Option<u64>,
    /// Chat shows this chat now.
    pub shown: bool,
    /// Tried after its latest turn already.
    pub tried: bool,
}

/// **Is a chat due to be compacted while the person is away?** (the
/// module's notes), at `at_least` tokens ([`threshold`] but in a test run).
/// Pure.
pub fn due(f: &Facts, at_least: u64) -> bool {
    let away = !f.shown || f.away_secs.is_some_and(|s| s >= AWAY_SECS);
    !f.tried && f.context > 0 && f.context >= at_least && f.left_secs >= LEFT_SECS && away
}

/// The turn each chat was last tried after (`conversation → (agent, turn)`).
static TRIED: Mutex<Option<HashMap<u64, (String, u32)>>> = Mutex::new(None);

fn tried(conversation: u64, agent: &str, turn: u32) -> bool {
    TRIED.lock().unwrap_or_else(|p| p.into_inner()).as_ref().and_then(|m| m.get(&conversation)).is_some_and(|(a, n)| a == agent && *n == turn)
}

fn mark_tried(conversation: u64, agent: &str, turn: u32) {
    TRIED.lock().unwrap_or_else(|p| p.into_inner()).get_or_insert_with(HashMap::new).insert(conversation, (agent.to_string(), turn));
}

/// **The Code chats that could be compacted now**, each once with its own
/// agent: working directly, nothing of it working or queued
/// (`slash::compact_ready`).
fn candidates(cfg: &crate::config::YapConfig) -> Vec<(u64, Agent)> {
    let mut out: Vec<(u64, Agent)> = Vec::new();
    for a in super::store::list() {
        let Some(c) = a.conversation else { continue };
        if out.iter().any(|(seen, _)| *seen == c) || !a.turn_list.last().is_some_and(|t| t.direct) {
            continue;
        }
        if !crate::chat::turn::goes_to_session(cfg, Some(c), false, false) || super::runner::queue_state(c) != "idle" {
            continue;
        }
        if let Ok(agent) = super::slash::compact_ready(c) {
            out.push((c, agent));
        }
    }
    out
}

/// What one pass may waive (a test run's).
#[derive(Debug, Clone, Copy, Default)]
pub struct Pass {
    /// The time rules met (left alone, the person away).
    pub waive_time: bool,
    /// Compacted at this many tokens instead of [`threshold`].
    pub at_least: Option<u64>,
    /// Only this chat looked at.
    pub only: Option<u64>,
}

/// **One look at the chats**: the first one due compacted (one a pass). The
/// chats compacted.
pub async fn pass(opts: Pass) -> Vec<u64> {
    let cfg = crate::config::load();
    if !cfg.agents_enabled || !cfg.agents_compact_away {
        return Vec::new();
    }
    let away_secs = crate::dictation::input_hook::idle_ms().map(|ms| ms / 1000);
    let shown = crate::chat::assistant::shown_conversation();
    let now = super::store::now_secs();
    for (c, agent) in candidates(&cfg) {
        if opts.only.is_some_and(|o| o != c) {
            continue;
        }
        let Some(last) = agent.turn_list.last() else { continue };
        let usage = agent.turn_list.iter().rev().find_map(|t| t.usage.as_ref());
        let mut facts = Facts {
            context: usage.map_or(0, |u| u.context),
            window: usage.map_or(0, |u| u.window),
            left_secs: if last.ended_ts == 0 { 0 } else { now.saturating_sub(last.ended_ts) },
            away_secs,
            shown: shown == Some(c),
            tried: tried(c, &agent.id, last.n),
        };
        if opts.waive_time {
            facts.left_secs = u64::MAX;
            facts.away_secs = Some(u64::MAX);
        }
        if !due(&facts, opts.at_least.unwrap_or_else(|| threshold(facts.window))) {
            continue;
        }
        mark_tried(c, &agent.id, last.n);
        tracing::info!(conversation = c, context = facts.context, window = facts.window, "Code chat: compacting while the person is away");
        return match super::slash::compact_chat_as(c, None, true).await {
            Ok(_) => vec![c],
            Err(_) => Vec::new(),
        };
    }
    Vec::new()
}

/// **Started with Yap** (lib.rs setup): a look every minute (a test run:
/// only when it asks, `e2e_code_compact_away`).
pub fn start() {
    tauri::async_runtime::spawn(async {
        loop {
            tokio::time::sleep(EVERY).await;
            if crate::shell::e2e::active() {
                continue;
            }
            pass(Pass::default()).await;
        }
    });
}

/// Test mode only: one pass now, its time rules met (`waive_time`, on by
/// default), at `at_least` tokens (a stand-in's turns are small), only chat
/// `conversation` looked at (a test Yap keeps earlier tests' chats). The
/// chats compacted.
#[cfg(debug_assertions)]
#[tauri::command]
pub async fn e2e_code_compact_away(conversation: Option<u64>, at_least: Option<u64>, waive_time: Option<bool>) -> Result<Vec<u64>, String> {
    if !crate::shell::e2e::active() {
        return Err("Only in e2e test mode".to_string());
    }
    Ok(pass(Pass { waive_time: waive_time.unwrap_or(true), at_least, only: conversation }).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn long() -> Facts {
        Facts { context: 150_000, window: 200_000, left_secs: LEFT_SECS, away_secs: Some(AWAY_SECS), shown: true, tried: false }
    }

    #[test]
    fn a_chat_is_compacted_at_sixty_percent_of_its_window_and_never_past_200k() {
        assert_eq!(threshold(200_000), 120_000);
        assert_eq!(threshold(1_000_000), MOST);
        assert_eq!(threshold(0), WINDOW_UNKNOWN);
        assert!(due(&long(), threshold(200_000)));
        assert!(!due(&Facts { context: 119_999, ..long() }, threshold(200_000)));
        // The Claude app's 422.5K of a 1M window: due.
        assert!(due(&Facts { context: 422_500, window: 1_000_000, ..long() }, threshold(1_000_000)));
        // Nothing known of its context: never.
        assert!(!due(&Facts { context: 0, ..long() }, 0));
    }

    #[test]
    fn only_once_left_alone_and_the_person_away_and_once_a_turn() {
        assert!(!due(&Facts { left_secs: LEFT_SECS - 1, ..long() }, 1));
        // On screen and the PC in use: they're there, not away.
        assert!(!due(&Facts { away_secs: Some(AWAY_SECS - 1), ..long() }, 1));
        assert!(!due(&Facts { away_secs: None, ..long() }, 1));
        // Not on screen: away from it, whatever the PC.
        assert!(due(&Facts { away_secs: Some(0), shown: false, ..long() }, 1));
        assert!(due(&Facts { away_secs: None, shown: false, ..long() }, 1));
        // Tried after this turn already.
        assert!(!due(&Facts { tried: true, ..long() }, 1));
    }

    #[test]
    fn each_turn_is_tried_once() {
        assert!(!tried(9_001, "a1", 3));
        mark_tried(9_001, "a1", 3);
        assert!(tried(9_001, "a1", 3));
        assert!(!tried(9_001, "a1", 4), "its next turn is tried again");
        assert!(!tried(9_001, "a2", 3));
    }
}
