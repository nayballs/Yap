//! **Your Claude plan signed out, said wherever you are** (5 Dec 2026; the
//! maintainer, after Claude Code's sign-in ran out overnight and the plan
//! went quiet: "We need to have a way for yap to tell people that you need
//! to re-sign … I had no way to tell this was the case from inside yap").
//!
//! Claude Code's own sign-in lasts a while, then ends; nothing told the
//! person: the key store's marker went off ([`super::sync`]), a Chat turn
//! said so in Chat, Settings' card said so — but a question asked out loud
//! from another app, a dictation's cleanup (quietly the words as said, or a
//! key that was refused) and a Yap left in the background said nothing.
//!
//! - **Noticed at once**: any Claude Code run that says it isn't signed in
//!   (a Chat turn, an agent, a one-shot call: `claude_code::session`) asks
//!   Claude Code again now ([`signed_out_seen`]); the marker follows.
//! - **Said wherever the person is**: the plan going off because Claude
//!   Code is signed out (found and new enough, never "not installed")
//!   raises "Your Claude plan is signed out" with **Sign in again**
//!   (`notices/alert.rs`: a toast in the main window, a card on the Yap
//!   bar, or a Windows notification).
//! - **One click**: Sign in again (or Settings' card's Sign in) opens Claude
//!   Code's own sign-in, `claude auth login`, in a terminal the person owns
//!   (`cli::open_sign_in`: their browser approves it — Yap never signs in
//!   for them and never reads Claude credentials), and watches for up to
//!   [`WATCH_FOR`]: once Claude Code says it's signed in, the plan is back
//!   on and "Your Claude plan is back" says so — no need to come back to
//!   Yap's window first.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::AppHandle;

use crate::ai::claude_code::cli;
use crate::notices::alert::{self, Action, Alert};

/// **Sign in again**: the alert's button (`alert::act`).
pub const SIGN_IN: &str = "planSignIn";

/// How long a sign-in is watched for after it's opened.
pub const WATCH_FOR: Duration = Duration::from_secs(10 * 60);

/// The notice said the plan is signed out: the next sign-in says it's back.
static SAID_OUT: AtomicBool = AtomicBool::new(false);
/// A sign-in is being watched.
static WATCHING: AtomicBool = AtomicBool::new(false);
/// When a run last said it isn't signed in (several at once ask once).
static SEEN_AT: Mutex<Option<Instant>> = Mutex::new(None);

/// Several runs saying it at once (a chat's turn and its warm spare) ask
/// Claude Code once in this long.
const SEEN_EVERY: Duration = Duration::from_secs(10);

/// **A Claude Code run said it isn't signed in** (`claude_code::session`,
/// any run): Claude Code asked again now, off this thread, and the key
/// store's marker follows — which says so ([`changed`]).
pub fn signed_out_seen() {
    {
        let mut at = SEEN_AT.lock().unwrap_or_else(|p| p.into_inner());
        if at.is_some_and(|t| t.elapsed() < SEEN_EVERY) {
            return;
        }
        *at = Some(Instant::now());
    }
    let spawned = std::thread::Builder::new().name("plan-signed-out".into()).spawn(|| {
        cli::forget();
        // Signed out: no spare waits on a plan that can't answer.
        super::spare::end_all("signed out");
        super::sync(&cli::refresh());
    });
    if let Err(e) = spawned {
        tracing::warn!("Claude plan: couldn't check the sign-in ({e})");
    }
}

/// What the marker's change says ([`super::sync`], after it changed): off
/// because Claude Code is signed out → the notice with Sign in again; on
/// again after that notice → "Your Claude plan is back".
pub fn changed(app: &AppHandle, on: bool, s: &cli::Status) {
    match says(on, s, SAID_OUT.load(Ordering::SeqCst)) {
        Say::SignedOut => {
            SAID_OUT.store(true, Ordering::SeqCst);
            tracing::info!("Claude plan: signed out, said so");
            alert::show_soon(app, signed_out_alert());
        }
        Say::Back => {
            SAID_OUT.store(false, Ordering::SeqCst);
            tracing::info!("Claude plan: signed in again, said so");
            // "Signed out" is stale now: the bar's card goes (the window's toast is replaced by "back": alerts.js).
            crate::bar::dismiss_card(app, "planSignedOut");
            let app = app.clone();
            let _ = std::thread::Builder::new().name("plan-back".into()).spawn(move || {
                alert::confirm(&app, back_alert());
            });
        }
        Say::Nothing => {}
    }
}

/// What to say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Say {
    SignedOut,
    Back,
    Nothing,
}

/// [`changed`]'s choice: off with Claude Code found, new enough and signed
/// out → signed out (not "not installed" or "too old": Settings says
/// those, and nothing ran out); on, after it was said → back. Pure.
fn says(on: bool, s: &cli::Status, said_out: bool) -> Say {
    if !on && s.installed && !s.too_old && !s.logged_in {
        Say::SignedOut
    } else if on && said_out {
        Say::Back
    } else {
        Say::Nothing
    }
}

/// "Your Claude plan is signed out", with Sign in again.
fn signed_out_alert() -> Alert {
    Alert {
        kind: "planSignedOut",
        icon: "plan",
        title: "Your Claude plan is signed out".into(),
        body: "Claude Code's sign-in on this PC has ended, so Chat, the Voice Assistant and AI cleanup can't use your Claude plan. Sign in again: it opens in your browser.".into(),
        action: Some(Action { id: SIGN_IN, label: "Sign in again" }),
        timeout_ms: 60_000,
    }
}

/// "Your Claude plan is back".
fn back_alert() -> Alert {
    Alert {
        kind: "planSignedIn",
        icon: "plan",
        title: "Your Claude plan is back".into(),
        body: "Claude Code is signed in again on this PC: Chat, the Voice Assistant and AI cleanup use your plan.".into(),
        action: None,
        timeout_ms: 6_000,
    }
}

/// **Sign in again** (the notice's button, Settings' card's Sign in):
/// Claude Code's own sign-in in a terminal the person owns, then watched
/// until it's done ([`watch`]).
pub fn start() -> Result<(), String> {
    cli::open_sign_in()?;
    tracing::info!("Claude plan: sign-in opened, watching for it");
    watch();
    Ok(())
}

/// [`start`] from a notice's button: a sign-in that won't open is said too.
pub fn start_from_notice(app: &AppHandle) {
    if let Err(e) = start() {
        alert::show_soon(
            app,
            Alert {
                kind: "planSignInFailed",
                icon: "plan",
                title: "Couldn't open the sign-in".into(),
                body: e,
                action: None,
                timeout_ms: 10_000,
            },
        );
    }
}

/// Watch for Claude Code signed in, every few seconds for [`WATCH_FOR`]:
/// then the marker back on ([`super::sync`], which says so). One watch at a
/// time.
fn watch() {
    if WATCHING.swap(true, Ordering::SeqCst) {
        return;
    }
    let every = if crate::shell::e2e::active() { Duration::from_millis(500) } else { Duration::from_secs(3) };
    let spawned = std::thread::Builder::new().name("plan-sign-in".into()).spawn(move || {
        let until = Instant::now() + WATCH_FOR;
        while Instant::now() < until {
            std::thread::sleep(every);
            let s = cli::refresh();
            if super::ready(&s) {
                tracing::info!("Claude plan: signed in again");
                super::sync(&s);
                break;
            }
        }
        WATCHING.store(false, Ordering::SeqCst);
    });
    if spawned.is_err() {
        WATCHING.store(false, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(installed: bool, too_old: bool, logged_in: bool) -> cli::Status {
        cli::Status { installed, too_old, logged_in, ..Default::default() }
    }

    #[test]
    fn signed_out_is_said_once_and_back_only_after_it() {
        // Off because Claude Code is signed out: said.
        assert_eq!(says(false, &status(true, false, false), false), Say::SignedOut);
        // Off for another reason (not on this PC, too old): Settings says those.
        assert_eq!(says(false, &status(false, false, false), false), Say::Nothing);
        assert_eq!(says(false, &status(true, true, false), false), Say::Nothing);
        // On again after it was said: back; on with nothing said before (a first sign-in): nothing.
        assert_eq!(says(true, &status(true, false, true), true), Say::Back);
        assert_eq!(says(true, &status(true, false, true), false), Say::Nothing);
    }

    #[test]
    fn the_notice_names_what_stopped_and_offers_the_sign_in() {
        let a = signed_out_alert();
        assert_eq!(a.kind, "planSignedOut");
        assert!(a.body.contains("Chat, the Voice Assistant and AI cleanup"));
        assert_eq!(a.action.map(|x| (x.id, x.label)), Some((SIGN_IN, "Sign in again")));
        assert_eq!(back_alert().action, None);
    }
}
