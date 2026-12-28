//! **Keeping the person's Claude Code up to date** (28 Dec 2026).
//!
//! The plan's newest models come from Claude Code itself
//! (`claude_plan::newest`), so an old Claude Code keeps Yap on old models:
//! the maintainer's had stopped at 2.1.296 for weeks (its own `autoUpdates`
//! off), and Opus 5.6 never showed. Yap now runs Claude Code's own updater,
//! `claude update`, once a day while Yap runs (the first a little after it
//! starts), for someone on the Claude plan or with Yap Code on, unless
//! "Keep Claude Code up to date" (Settings → Yap Code,
//! `claude_code_auto_update`) is off. No window, Yap's cleaned environment,
//! killed after five minutes; what it changed is logged by version only.
//! Then Claude Code's status is read again (a new version is what the
//! newest-models check waits for).

use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::cli;

/// How long `claude update` may take (a download of the new build).
const UPDATE_TIMEOUT: Duration = Duration::from_secs(5 * 60);

/// Run again after this long.
const EVERY: Duration = Duration::from_secs(24 * 60 * 60);

/// When this Yap last ran it.
static LAST: Mutex<Option<Instant>> = Mutex::new(None);

/// Should this Yap update Claude Code now: switched on, the person uses it
/// (on the plan, or Yap Code on), and not run in the last day. Pure.
pub fn wanted(on: bool, uses_it: bool, last: Option<Instant>, now: Instant) -> bool {
    on && uses_it && last.is_none_or(|t| now.saturating_duration_since(t) >= EVERY)
}

/// What `claude update` said, in a word for the log (never its text).
pub fn outcome(code: Option<i32>, before: Option<&str>, after: Option<&str>) -> &'static str {
    match (code, before, after) {
        (Some(0), Some(b), Some(a)) if a != b => "updated",
        (Some(0), _, _) => "up to date",
        _ => "failed",
    }
}

/// Update Claude Code if it's due (blocking: up to a few minutes). `true`
/// when its version changed.
pub fn run_if_due(cfg: &crate::config::YapConfig) -> bool {
    let uses_it = crate::ai::claude_plan::uses_plan(cfg) || cfg.agents_enabled;
    {
        let mut last = LAST.lock().unwrap_or_else(|p| p.into_inner());
        if !wanted(cfg.claude_code_auto_update, uses_it, *last, Instant::now()) {
            return false;
        }
        *last = Some(Instant::now());
    }
    let before = cli::status();
    let Some(program) = before.installed.then(cli::find).flatten() else { return false };
    let result = cli::run_captured(&program, &["update"], UPDATE_TIMEOUT);
    let after = cli::refresh();
    let (b, a) = (before.version.as_deref(), after.version.as_deref());
    match &result {
        Ok(out) => tracing::info!(before = b.unwrap_or("?"), after = a.unwrap_or("?"), code = ?out.code, "Claude Code: {}", outcome(out.code, b, a)),
        Err(e) => tracing::warn!(before = b.unwrap_or("?"), "Claude Code: couldn't run its update: {e}"),
    }
    a.is_some() && a != b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn once_a_day_for_someone_who_uses_it_while_switched_on() {
        let now = Instant::now();
        assert!(wanted(true, true, None, now), "the first after Yap starts");
        assert!(!wanted(false, true, None, now), "switched off");
        assert!(!wanted(true, false, None, now), "nobody's Claude Code updated who doesn't use it through Yap");
        let hour_ago = now.checked_sub(Duration::from_secs(3600)).unwrap_or(now);
        assert!(!wanted(true, true, Some(hour_ago), now));
        if let Some(day_ago) = now.checked_sub(EVERY) {
            assert!(wanted(true, true, Some(day_ago), now));
        }
    }

    #[test]
    fn the_log_says_what_happened_in_a_word() {
        assert_eq!(outcome(Some(0), Some("2.1.296"), Some("2.1.358")), "updated");
        assert_eq!(outcome(Some(0), Some("2.1.358"), Some("2.1.358")), "up to date");
        assert_eq!(outcome(Some(1), Some("2.1.296"), Some("2.1.296")), "failed");
        assert_eq!(outcome(None, None, None), "failed");
    }
}
