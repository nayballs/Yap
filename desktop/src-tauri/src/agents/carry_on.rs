//! **Carrying on when the plan's limit resets** (15 Dec 2026, the
//! maintainer, back to a Code chat that had stopped at the Claude plan's
//! limit hours before: "if a plan hits limits and I'm away I'd like for it to
//! keep continuing when it resets"). A Code chat that works directly and is
//! stopped by the limit is told to carry on once the limit resets, as the
//! person would type "carry on" then: its Claude gets [`MESSAGE`], a message
//! of Yap's own in the thread (`kind: "carryOn"`, drawn as a line, never the
//! person's bubble), through `direct::send` — the next turn of a session that
//! has ended, or handed to one still waiting for its background work (a
//! limit leaves it waiting on helpers that all failed).
//!
//! - **When**: the limit's reset ([`when`]): Claude Code's `rate_limit_event`
//!   says it, else the result's own words ("resets 11:10am (Europe/London)":
//!   `events::resets_in_words`), plus [`MARGIN_SECS`]. No time known: nothing
//!   is set, and the chat says "It resets in a few hours" as before. Kept on
//!   the agent (`carry_on_at`), so it outlives a restart; a reset missed while
//!   Yap was closed is carried on when it starts, at most [`STALE_SECS`] late.
//! - **Never over the person**: any message the chat sends its Claude clears
//!   it (`runner::follow_up`, a turn's start), as does Don't carry on under
//!   the thread (`code_carry_on_cancel`). Its line above the box says when.
//! - **Not for ever**: a limit still there [`MOST`] times in a row (a weekly
//!   limit past the session's reset, a clock that's wrong) and Yap stops
//!   carrying it on; a turn that ends with no limit starts the count again.
//!   Never for a plan out of usage credits (`credits_required`): that waits
//!   for the person.
//! - "Carry on when your plan's limit resets" on (Settings → Yap Code,
//!   `agents_carry_on`, on by default), Yap Code on, the chat working
//!   directly (`chat/turn.rs` `goes_to_session`).
//!
//! Looked at every [`EVERY`] by this PC's clock (a PC asleep at the reset
//! carries on when it wakes); never in a test run, where
//! `e2e_code_carry_on` runs one pass. The log has ids and times, never words.

use std::time::Duration;

use super::store::{self, Agent};

/// How often the chats waiting are looked at.
pub const EVERY: Duration = Duration::from_secs(20);
/// After the limit's reset: a minute's margin (this PC's clock and the API's).
pub const MARGIN_SECS: i64 = 60;
/// A reset said to be already past (the limit still there): tried again this
/// long from now.
pub const AGAIN_SECS: i64 = 5 * 60;
/// Carried on at most this many times in a row with the limit still there.
pub const MOST: u32 = 3;
/// A reset missed while Yap was closed is carried on at most this late.
pub const STALE_SECS: i64 = 12 * 3600;

/// **What its Claude is told** (Yap's words, not the person's; the thread
/// shows a line, not these).
pub const MESSAGE: &str = "Your Claude plan's usage limit has reset, so you can carry on. This message is from Yap, not the user: the user asked Yap to carry on by itself whenever a plan limit stops your work, so they may well be away. Pick up where the limit stopped you: anything that ended because of it (a helper or subagent that failed with a rate-limit error, a step cut short) needs doing again. If you were waiting for background work, check what's still running before starting anything again.";

/// **When a chat stopped at the limit carries on**: [`MARGIN_SECS`] after its
/// reset (`resets_at`), or [`AGAIN_SECS`] from `now` for a reset already past.
/// Unix seconds. Pure.
pub fn when(resets_at: i64, now: i64) -> i64 {
    if resets_at + MARGIN_SECS > now {
        resets_at + MARGIN_SECS
    } else {
        now + AGAIN_SECS
    }
}

/// What a pass does with one chat's `carry_on_at`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Due {
    /// Not yet.
    Wait,
    /// Carry it on now.
    Now,
    /// Missed by more than [`STALE_SECS`] (Yap was closed): let go.
    Stale,
}

/// **Is it time?** (`at` its `carry_on_at`). Pure.
pub fn due(at: i64, now: i64) -> Due {
    if now < at {
        Due::Wait
    } else if now - at > STALE_SECS {
        Due::Stale
    } else {
        Due::Now
    }
}

/// **Yap's own harness** (a ChatGPT plan, `harness.rs`): its limit says no reset time, so it's tried again every
/// [`RETRY_SECS`], [`RETRIES`] times at most (8 hours; the maintainer's pick, 19 Dec 2026).
pub const RETRY_SECS: i64 = 30 * 60;
pub const RETRIES: u32 = 16;

/// The most carry-ons in a row for agent `agent`.
fn most_for(agent: &Agent) -> u32 {
    if agent.engine == super::harness::ENGINE {
        RETRIES
    } else {
        MOST
    }
}

/// What Yap tells agent `agent`'s model when it carries it on ([`MESSAGE`], its own plan named). Pure.
pub fn message_for(agent: &Agent) -> String {
    MESSAGE.replacen("Your Claude plan's", &format!("Your {} plan's", super::harness::who(agent)), 1)
}

/// **A harness chat's try that found the limit still there** (`harness::limit_gone`): another in [`RETRY_SECS`],
/// unless that was its last; nothing in the chat either way.
fn retry_later(agent: &Agent, now: i64) {
    let tries = agent.carry_ons + 1;
    if tries >= most_for(agent) {
        tracing::info!(id = %agent.id, tries, "Code chat: its plan's limit still there after every try; not tried again");
        store::touch(&agent.id, |j| j.carry_ons = tries);
        return;
    }
    if let Some(a) = store::update(&agent.id, |j| {
        j.carry_ons = tries;
        j.carry_on_at = Some(now + RETRY_SECS);
    }) {
        tracing::info!(id = %agent.id, tries, "Code chat: its plan's limit is still there; tried again later");
        super::runner::told_changed(&a, "carryOn");
    }
}

fn now() -> i64 {
    i64::try_from(store::now_secs()).unwrap_or(i64::MAX)
}

fn on() -> bool {
    let cfg = crate::config::load();
    cfg.agents_enabled && cfg.agents_carry_on
}

/// **A Code chat's Claude stopped at the plan's limit** (`runner`'s
/// `Event::Problem`, its `on_result`), agent `id`, the limit resetting at
/// `resets_at`: set to carry on then, unless it was carried on [`MOST`] times
/// in a row already. Its pages read it again.
pub fn on_limit(id: &str, resets_at: i64) {
    if !on() {
        return;
    }
    let Some(agent) = store::get(id).filter(|a| a.conversation.is_some()) else { return };
    if agent.carry_ons >= most_for(&agent) {
        tracing::info!(id, times = agent.carry_ons, "Code chat: at the plan's limit again after carrying on; not carried on again");
        return;
    }
    let at = when(resets_at, now());
    if agent.carry_on_at == Some(at) {
        return;
    }
    if let Some(agent) = store::update(id, |j| j.carry_on_at = Some(at)) {
        tracing::info!(id, in_secs = at - now(), "Code chat: at the plan's limit; carries on when it resets");
        super::runner::told_changed(&agent, "carryOn");
    }
}

/// **Anything sent to agent `id`'s Claude** (`runner::follow_up`, a turn's
/// start): whatever was set to carry it on is cleared — the person (or
/// another chat) spoke first. Its pages read it again.
pub fn sent(id: &str) {
    if store::get(id).is_some_and(|a| a.carry_on_at.is_some()) {
        if let Some(agent) = store::update(id, |j| j.carry_on_at = None) {
            super::runner::told_changed(&agent, "carryOn");
        }
    }
}

/// **A turn ended with no limit** (`runner`'s finish): the count of carry-ons
/// in a row starts again.
pub fn went_on(id: &str) {
    if store::get(id).is_some_and(|a| a.carry_ons > 0) {
        store::touch(id, |j| j.carry_ons = 0);
    }
}

/// **Don't carry on** (under a Code chat's thread): nothing carries chat
/// `conversation` on. `true` when something was set.
#[tauri::command]
pub fn code_carry_on_cancel(conversation: u64) -> bool {
    let mut any = false;
    for a in store::list().into_iter().filter(|a| a.conversation == Some(conversation) && a.carry_on_at.is_some()) {
        if let Some(agent) = store::update(&a.id, |j| j.carry_on_at = None) {
            tracing::info!(id = %agent.id, conversation, "Code chat: the person said not to carry it on");
            super::runner::told_changed(&agent, "carryOn");
            any = true;
        }
    }
    any
}

/// **Carry agent `agent`'s chat on now**: [`MESSAGE`] in its thread as Yap's
/// own, then to its Claude. `Err` with why it didn't.
fn carry_on(agent: &Agent) -> Result<(), String> {
    let conversation = agent.conversation.ok_or("not a chat's")?;
    let cfg = crate::config::load();
    if !crate::chat::turn::goes_to_session(&cfg, Some(conversation), false, false) {
        return Err("the chat isn't working directly in Claude Code now".into());
    }
    let folder = super::code_chat::folder_of(Some(conversation)).ok_or("the chat has no workspace now")?;
    let message = message_for(agent);
    let index = crate::chat::chats::append_whole(conversation, crate::chat::chats::ChatMessage { role: "user".into(), text: message.clone(), kind: "carryOn".into(), ..Default::default() })?;
    let _ = crate::chat::chats::saved();
    store::touch(&agent.id, |j| j.carry_ons += 1);
    let effort = Some(agent.effort.as_str()).filter(|e| !e.is_empty());
    // (Models together: back to the model the limit stopped, whoever the chat would pick next: agents/together.rs.)
    let sent = super::direct::send_to(conversation, &folder, &message, &[], format!("chat:{conversation}:{index}"), false, None, &agent.model, effort, None, super::together::key_of_agent(agent), false);
    if let Some(app) = super::runner::app() {
        use tauri::Emitter;
        let _ = app.emit(super::linked::CHANGED, serde_json::json!({ "conversation": conversation, "chat": null }));
    }
    sent.map(|_| ())
}

/// **One look at the chats waiting** (at `now`; `only`: just that chat): each
/// one due carried on. The chats carried on.
pub fn pass(now: i64, only: Option<u64>) -> Vec<u64> {
    let mut done = Vec::new();
    for agent in store::list() {
        let (Some(at), Some(conversation)) = (agent.carry_on_at, agent.conversation) else { continue };
        if only.is_some_and(|o| o != conversation) {
            continue;
        }
        let due = due(at, now);
        if due == Due::Wait {
            continue;
        }
        // (Cleared first: whatever comes of it, once.)
        store::update(&agent.id, |j| j.carry_on_at = None);
        if due == Due::Stale || !on() {
            tracing::info!(id = %agent.id, late_secs = now - at, stale = due == Due::Stale, "Code chat: not carried on after the plan's limit");
            continue;
        }
        // A harness chat (no reset time known): a tiny call first; still over the limit, it's tried again later and
        // nothing reaches the chat.
        if agent.engine == super::harness::ENGINE && !super::harness::limit_gone(&agent) {
            retry_later(&agent, now);
            continue;
        }
        match carry_on(&agent) {
            Ok(()) => {
                tracing::info!(id = %agent.id, conversation, "Code chat: the plan's limit reset; carried on");
                done.push(conversation);
            }
            Err(why) => tracing::info!(id = %agent.id, conversation, why, "Code chat: the plan's limit reset, but it couldn't carry on"),
        }
        if let Some(agent) = store::get(&agent.id) {
            super::runner::told_changed(&agent, "carryOn");
        }
    }
    done
}

/// **Started with Yap** (lib.rs setup): a look every [`EVERY`] (a test run:
/// only when it asks, `e2e_code_carry_on`).
pub fn start() {
    tauri::async_runtime::spawn(async {
        loop {
            tokio::time::sleep(EVERY).await;
            if crate::shell::e2e::active() {
                continue;
            }
            let _ = tauri::async_runtime::spawn_blocking(|| pass(now(), None)).await;
        }
    });
}

/// Test mode only: chat `conversation` carried on now if anything is set
/// (its time waived). The chats carried on.
#[cfg(debug_assertions)]
#[tauri::command]
pub async fn e2e_code_carry_on(conversation: u64) -> Result<Vec<u64>, String> {
    if !crate::shell::e2e::active() {
        return Err("Only in e2e test mode".to_string());
    }
    Ok(tauri::async_runtime::spawn_blocking(move || {
        for a in store::list().into_iter().filter(|a| a.conversation == Some(conversation) && a.carry_on_at.is_some()) {
            store::update(&a.id, |j| j.carry_on_at = Some(now()));
        }
        pass(now(), Some(conversation))
    })
    .await
    .unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_carries_on_a_minute_after_the_reset_or_soon_when_the_reset_is_past() {
        let now = 1_797_320_289; // 07:38:09
        let reset = 1_797_333_000; // 11:10
        assert_eq!(when(reset, now), reset + MARGIN_SECS);
        // Said to be past, or this minute: a few minutes from now, never at once in a loop.
        assert_eq!(when(now - 600, now), now + AGAIN_SECS);
        assert_eq!(when(now - MARGIN_SECS, now), now + AGAIN_SECS);
    }

    #[test]
    fn due_waits_then_carries_on_and_lets_a_long_missed_one_go() {
        let at = 1_797_333_060;
        assert_eq!(due(at, at - 1), Due::Wait);
        assert_eq!(due(at, at), Due::Now);
        // Yap closed over the reset, opened that afternoon: carried on.
        assert_eq!(due(at, at + 5 * 3600), Due::Now);
        // Opened the next day: let go.
        assert_eq!(due(at, at + STALE_SECS + 1), Due::Stale);
    }

    #[test]
    fn its_words_say_they_are_yaps_and_what_to_pick_up() {
        assert!(MESSAGE.contains("from Yap, not the user"));
        assert!(MESSAGE.contains("rate-limit error"));
        assert!(!MESSAGE.contains('<'), "no tag a thread would draw");
    }
}
