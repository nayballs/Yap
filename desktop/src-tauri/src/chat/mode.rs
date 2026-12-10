//! **Chat's Mode** (8 Dec 2026, the maintainer: the cards Chat shows before
//! acting on a page are "annoying" — Bypass permissions in the chat window
//! instead): the chip under a plain chat's box, **Ask permissions** or
//! **Bypass permissions**, one for every plain chat (`YapConfig::chat_bypass`).
//! A Code chat keeps its own Mode (`agents/modes.rs`); in Bypass its Chat turns
//! ask nothing either.
//!
//! - **Bypass permissions: nothing asks** ([`unasked`]), as in a Code chat's
//!   (`agents::modes::unattended`): the turn's stream says so
//!   (`stream::Unasked`, `Sink::unattended`) — a page action that asks first
//!   goes ahead (`pages/act/confirm.rs`), an app's access is given
//!   (`computer/access.rs`), a connector's call goes (`tools/connectors.rs`),
//!   and no outline or other card waits on the person — but a question about
//!   the work (`ask_user`, Claude Code's `AskUserQuestion`) still comes: the
//!   choice is theirs (10 Dec 2026, the maintainer: "Yes, show questions";
//!   the Claude app's Bypass skips permissions, never questions). What Yap
//!   never does (a password, card details, a payment field) stays refused:
//!   that asks no one.
//! - **Only where the person is**: typed in Chat, or asked out loud with
//!   Chat in view — never a paired phone's question, one asked from another
//!   app, across the meetings, nor a routine's run.
//! - **Its warning once** (`chat_bypass_confirmed`), as Yap Code's.

use crate::agents::commands::ModeView;
use crate::agents::modes::{self, Mode};
use crate::config::YapConfig;

/// The chip's two modes, as stored and sent.
pub const ASK: &str = "ask";
pub const BYPASS: &str = "bypassPermissions";

/// Where a turn was asked ([`unasked`]).
#[derive(Debug, Clone, Copy, Default)]
pub struct Where {
    /// Typed in Chat, or asked out loud with Chat in view.
    pub chat_in_view: bool,
    /// A paired phone's question.
    pub phone: bool,
    /// Asked across the meetings (the Meetings view's Ask bar, a Skill).
    pub meetings: bool,
    /// A routine's run (`chat/routines.rs`).
    pub routine: bool,
}

/// **Nobody is asked in this turn**: the chat is in Bypass permissions
/// (`bypass`, [`bypass_for`]) and the person is at Chat. Pure.
pub fn unasked(bypass: bool, at: Where) -> bool {
    bypass && at.chat_in_view && !at.phone && !at.meetings && !at.routine
}

/// **Is chat `conversation` in Bypass permissions**: a Code chat (`code`)
/// by its own Mode (its chip, else Settings → Yap Code's default), a plain
/// chat by Chat's. Reads the agents' store for a Code chat.
pub fn bypass_for(cfg: &YapConfig, conversation: u64, code: bool) -> bool {
    if code {
        modes::unattended(modes::or_auto(&crate::agents::store::mode_of(Some(conversation), &cfg.agents_mode)))
    } else {
        cfg.chat_bypass
    }
}

/// The chip's mode from a stored or sent word: Bypass permissions, or Ask
/// permissions (Claude Code's "manual" and the plain "ask" too). Anything
/// else (Plan, Auto…) isn't one of Chat's. Pure.
pub fn parse(mode: &str) -> Option<bool> {
    match Mode::parse(mode)? {
        Mode::Bypass => Some(true),
        Mode::Manual => Some(false),
        _ => None,
    }
}

/// The chip as the page shows it, in the Mode chip's shape. Pure.
pub fn view(bypass: bool, confirmed: bool) -> ModeView {
    let (mode, label) = if bypass { (BYPASS, "Bypass permissions") } else { (ASK, "Ask permissions") };
    ModeView {
        mode: mode.to_string(),
        label: label.to_string(),
        bypass_confirmed: confirmed,
        modes: vec![
            serde_json::json!({ "mode": ASK, "label": "Ask permissions", "says": "Always ask before acting for you" }),
            serde_json::json!({ "mode": BYPASS, "label": "Bypass permissions", "says": "Accepts all permissions" }),
        ],
    }
}

/// Chat's Mode now.
#[tauri::command]
pub async fn chat_mode_get() -> ModeView {
    let cfg = crate::config::load();
    view(cfg.chat_bypass, cfg.chat_bypass_confirmed)
}

/// Set Chat's Mode: the person's own pick on the chip (Bypass only once its
/// warning was confirmed). Every window's chip follows (`yap-config-saved`).
#[tauri::command]
pub async fn chat_mode_set(mode: String) -> Result<ModeView, String> {
    let bypass = parse(&mode).ok_or("That isn't one of Chat's modes.")?;
    let cfg = crate::config::update(|c| {
        if !bypass || c.chat_bypass_confirmed {
            c.chat_bypass = bypass;
        }
    })?;
    if bypass && !cfg.chat_bypass_confirmed {
        return Err("Confirm Bypass permissions first.".into());
    }
    tracing::info!(bypass, "Chat: its Mode set");
    Ok(view(cfg.chat_bypass, cfg.chat_bypass_confirmed))
}

/// The person confirmed Chat's Bypass permissions warning, once.
#[tauri::command]
pub async fn chat_bypass_confirmed() -> Result<(), String> {
    crate::config::update(|c| c.chat_bypass_confirmed = true)?;
    tracing::info!("Chat: Bypass permissions confirmed");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bypass_asks_nobody_only_where_the_person_is_at_chat() {
        let chat = Where { chat_in_view: true, ..Default::default() };
        assert!(unasked(true, chat));
        // Ask permissions: everything asks as before.
        assert!(!unasked(false, chat));
        // Never a phone's question, one from another app, across the meetings or a routine's.
        assert!(!unasked(true, Where { phone: true, ..chat }));
        assert!(!unasked(true, Where { chat_in_view: false, ..chat }));
        assert!(!unasked(true, Where { meetings: true, ..chat }));
        assert!(!unasked(true, Where { routine: true, ..chat }));
    }

    #[test]
    fn the_chip_has_two_modes_ask_and_bypass() {
        assert_eq!(parse("bypassPermissions"), Some(true));
        assert_eq!(parse("bypass"), Some(true));
        assert_eq!(parse("ask"), Some(false));
        assert_eq!(parse("manual"), Some(false));
        // Claude Code's others aren't Chat's.
        assert_eq!(parse("auto"), None);
        assert_eq!(parse("plan"), None);
        assert_eq!(parse("nonsense"), None);
        let v = view(false, false);
        assert_eq!((v.mode.as_str(), v.label.as_str(), v.bypass_confirmed), (ASK, "Ask permissions", false));
        let modes: Vec<&str> = v.modes.iter().filter_map(|m| m["mode"].as_str()).collect();
        assert_eq!(modes, [ASK, BYPASS]);
        let v = view(true, true);
        assert_eq!((v.mode.as_str(), v.label.as_str()), (BYPASS, "Bypass permissions"));
    }

    #[test]
    fn a_code_chat_follows_its_own_mode_a_plain_chat_chats() {
        let mut cfg = YapConfig { chat_bypass: true, agents_mode: "auto".into(), ..Default::default() };
        assert!(bypass_for(&cfg, 9_901, false), "a plain chat: Chat's Mode");
        assert!(!bypass_for(&cfg, 9_901, true), "a Code chat: its own, Auto");
        crate::agents::store::set_mode(9_901, "bypassPermissions");
        cfg.chat_bypass = false;
        assert!(bypass_for(&cfg, 9_901, true), "a Code chat in Bypass");
        assert!(!bypass_for(&cfg, 9_901, false));
    }
}
