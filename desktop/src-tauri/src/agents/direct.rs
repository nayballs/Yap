//! **A Code chat that works directly** (11 Nov 2026), as Claude Code's own
//! app does: what the person types in a Code chat goes straight to the
//! chat's Claude Code session in its workspace, which does the work itself
//! and uses its own subagents when it judges it needs them. No model of
//! Chat's in between: before, Chat couldn't touch files, so every request
//! was worded into a brief for an agent ("On it: I've sent an agent…") and
//! what came of it was told second-hand.
//!
//! - **The session is what an agent always was** (`agents/runner.rs`): the
//!   person's own Claude Code with its own tools and setup, at the chat's
//!   Mode, its permission prompts Yap's cards, each file backed up before
//!   it's changed (Undo), a note while it works taken in at its next step.
//!   One a Code chat and workspace, each message its next turn on
//!   `--resume`. Nothing of that is new: only who talks to it.
//! - **The person's words, as they typed them**: the first message is its
//!   brief, each later one its next turn ([`send`]). So the rule that asks
//!   first after outside content has nothing to guard here — that rule is
//!   about a model wording a brief from what it read. What the session may
//!   do is the chat's Mode's business, with its cards below Bypass
//!   permissions (where nothing asks).
//! - **On the chat's own model**: the plan model and effort its chip shows,
//!   kept as the person's choice (`model_asked`), so it's the same from
//!   turn to turn (a session read afresh on another model costs its whole
//!   context again).
//! - **Its answer is its own**: when it stops, its final words are the
//!   chat's answer (`chat/turn/report.rs`), never a paraphrase.
//! - **When** ([`applies`]): Yap Code on with "Work directly in Code chats"
//!   (`agents_direct`, on by default), a Code chat whose model is on the
//!   person's Claude plan, a message typed (or dictated) in the Chat view
//!   with no selection or Skill. Everything else is handed over
//!   as before, by Chat's model with `start_agent`: a chat on an API key or
//!   an on-device model, the Voice Assistant's question asked from another
//!   app (its model may look at the window in front, and answers there).
//! - **Asked out loud, or from a phone** (12 Nov 2026): the Voice
//!   Assistant's question asked with Chat in view, and a paired phone's
//!   question in a Code chat, go straight to the session too. Nothing is
//!   said first (a phone reads [`SENT_SHOWN`] where its answer will be):
//!   the session's own final words are read aloud when it's done, as much
//!   of them as a spoken answer is (`chat/turn/report.rs`). (For half a
//!   day Yap said "On it." first — to a "just testing", too.)
//!   A phone's turn runs at most at Auto, as ever ([`send`]'s `phone`).
//!   One asked out loud while its Claude works goes through Chat's queue,
//!   as a typed one does (15 Nov 2026, `assistant::to_chat_queue`).
//!   Before, both were handed over by Chat's model so that the spoken
//!   answer stayed short.
//! - **With its screenshots** (12 Nov 2026): the ones the person put in the
//!   box (snipped, pasted, dropped) go with their words, as Claude Code's
//!   own app sends a pasted picture — the turn keeps their ids
//!   (`TurnNote::shots`) and the runner writes the pictures with its
//!   message (`runner::shots_of`). Before, a message with a screenshot was
//!   Chat's own business: Chat's model read it and worded a brief for an
//!   agent, so a chat worked directly until a screenshot came, then didn't.
//!
//! The log has ids and outcomes, never the words.

use crate::agents::modes;
use crate::agents::runner;
use crate::agents::store::{self, Agent, AgentRef, Status};
use crate::agents::workspaces::Folder;
use crate::ai::claude_code::session::{self, Effort};
use crate::integrations::claude_live::Origin;

/// What a phone reads where its answer will be, when its question went
/// straight to a Code chat's session (the session's own words follow as the
/// chat's next message, and are said there). Yap's own words, no model's.
pub const SENT_SHOWN: &str = "Sent to this chat's Claude Code. Its reply comes here.";

/// **Chat's model works a Code chat directly** (`provider`): on the person's
/// Claude plan through their Claude Code; on their ChatGPT plan, since 19 Dec
/// 2026, through Yap's own harness while its preview is on (`harness.rs`).
pub fn works_directly_on(cfg: &crate::config::YapConfig, provider: &str) -> bool {
    provider == crate::ai::claude_plan::PROVIDER || super::harness::takes(cfg, provider)
}

/// **Code chats work on `provider`**: Yap Code on, and Claude Code on this PC
/// (`agents::offered`) — or, Yap's own harness taking it, nothing more (it
/// needs no Claude Code).
pub fn offered_on(cfg: &crate::config::YapConfig, provider: &str) -> bool {
    crate::agents::offered(cfg) || (cfg.agents_enabled && super::harness::takes(cfg, provider))
}

/// What a turn is, as far as going directly is concerned.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Message {
    /// "Work directly in Code chats" (`agents_direct`).
    pub setting: bool,
    /// Yap Code is on and Claude Code is on this PC (`agents::offered`).
    pub offered: bool,
    /// The conversation is a Code chat with a workspace.
    pub code_chat: bool,
    /// Chat's model is on the person's Claude plan.
    pub on_plan: bool,
    /// The Voice Assistant's question asked from another app (its shortcut,
    /// with Chat not in view): its model may look at the window in front
    /// and answers there, so Chat's model takes it. Asked with Chat in
    /// view, or from a phone, it goes straight to the session.
    pub away: bool,
    /// It carries a selection, a page's passage, a Skill, or a picture Yap
    /// took of the screen by itself: Chat's own business. (The person's own
    /// screenshots go with their words.)
    pub with_more: bool,
}

/// **Does this message go straight to the Code chat's session?** Pure.
pub fn applies(m: Message) -> bool {
    m.setting && m.offered && m.code_chat && m.on_plan && !m.away && !m.with_more
}

/// A message sent directly: its session.
#[derive(Debug, Clone)]
pub struct Sent {
    pub agent: Agent,
}

impl Sent {
    /// The agent as the page's tab opens it.
    pub fn reference(&self) -> AgentRef {
        self.agent.reference()
    }
}

/// The words a message of pictures alone goes with: what came. Pure.
pub fn alone_words(screenshots: usize, recordings: usize) -> String {
    match (recordings, screenshots) {
        (1, 0) => "Here's a screen recording.".into(),
        (r, 0) if r > 1 => format!("Here are {r} screen recordings."),
        (0, 1) => "Here's a screenshot.".into(),
        (0, n) => format!("Here are {n} screenshots."),
        (r, n) => format!("Here {} with {}.", if r == 1 { "is a screen recording".to_string() } else { format!("are {r} screen recordings") }, if n == 1 { "a screenshot".to_string() } else { format!("{n} screenshots") }),
    }
}

/// **`text`, the person's message `message_id` in Code chat `conversation`,
/// sent to its session in `folder`**: its next turn (handed over at once
/// while it works: `runner::follow_up`), or — the chat's first there, or a
/// session Claude Code no longer has — a new one with it as its brief. On
/// `model` and `effort`, the chat's own; `shots` the screenshots it came
/// with (their ids in `chat-images/`), written to the session with it.
/// `phone`: the paired phone that asked (Yap Link) — its turn runs at most
/// at Auto, never Bypass, whatever the chat's Mode on the PC, and is
/// reported on that phone (`agents/remote.rs`; the runner checks again as
/// the turn starts). `cap`: the Mode the turn may run at, at most — a
/// turn another Code chat's words begin runs no higher than that chat's
/// (`agents/linked.rs`).
#[allow(clippy::too_many_arguments)]
pub fn send(conversation: u64, folder: &Folder, text: &str, shots: &[String], message_id: String, by_voice: bool, phone: Option<String>, model: &str, effort: Option<&str>, cap: Option<modes::Mode>) -> Result<Sent, String> {
    send_to(conversation, folder, text, shots, message_id, by_voice, phone, model, effort, cap, None, false)
}

/// [`send`] to member `to` of a chat with models together (`together.rs`):
/// `None`, whoever [`together::route`](super::together::route) picks — its
/// name in the words, the chip clicked, whoever spoke last. A chat without
/// models together: as ever, on Chat's model. `read_only`: a turn that only
/// looks (a check, a talk's turn handed on); a message that begins a talk is
/// read only too.
#[allow(clippy::too_many_arguments)]
pub fn send_to(conversation: u64, folder: &Folder, text: &str, shots: &[String], message_id: String, by_voice: bool, phone: Option<String>, model: &str, effort: Option<&str>, cap: Option<modes::Mode>, to: Option<&str>, read_only: bool) -> Result<Sent, String> {
    use crate::chat::tools::agents as tools;
    // Pictures sent with no words (a screenshot alone, a screen recording —
    // what was said during it is in its index): words that say what came, so
    // its session has a message (12 Dec 2026: a recording sent by itself was
    // refused, "Say what to tell the agent").
    let stand_in = (text.trim().is_empty() && !shots.is_empty()).then(|| {
        let (plain, recordings) = crate::recording::split(shots);
        alone_words(plain.len(), recordings.len())
    });
    let text = stand_in.as_deref().unwrap_or(text);
    let cfg = crate::config::load();
    let effort = effort.map(str::to_string).filter(|e| Effort::parse(e).is_some());
    // **Models together** (20 Dec 2026, `together.rs`): the member this goes to, on its own engine and model — Chat's
    // when its chip is on that member's provider — carrying on its own session, whichever spoke last.
    let routed = if to.is_some() { None } else { super::together::route(conversation, text, &message_id) };
    let member = to.and_then(|k| super::together::KEYS.iter().copied().find(|key| *key == k)).filter(|_| super::together::of(conversation).is_some()).or(routed.map(|r| r.key));
    // (A message that begins a talk: its first turn only looks, and is told how the talk goes.)
    let talk = routed.and_then(|r| r.chain).filter(|c| *c == super::together::TALK).and_then(|_| {
        let me = routed?.key;
        let other = super::together::of(conversation)?.members.into_iter().find(|m| m.key != me)?.key;
        Some(super::together::talk_note(me, &other))
    });
    let read_only = read_only || talk.is_some();
    let scope = crate::chat::turn::resolve_chat_endpoint(&cfg).map(|e| (e.3, e.2)).unwrap_or_default();
    let runs = member.map(|k| super::together::runs_on(&cfg, conversation, k, &scope.0, &scope.1, effort.as_deref()));
    // **Its engine** (19 Dec 2026): a Claude model's turns go to the person's Claude Code, any other's to Yap's own
    // harness. The chat's agent carries on only on the same engine: switched to the other, a new session (the old one
    // stays in the thread). Resumable by its own rule: Claude Code's transcript, or Yap's (`harness::resumable`).
    let (engine, provider, harness_model) = match &runs {
        Some(r) => (r.engine, r.provider.clone(), r.model.clone()),
        None => super::harness::engine_for(&cfg),
    };
    let effort = match &runs {
        Some(r) => r.effort.clone().filter(|e| Effort::parse(e).is_some()),
        None => effort,
    };
    // (The harness works on the chat's own model, whatever an older caller passed: a Claude model's name is Claude
    // Code's. A member of a chat with models together: its own.)
    let model = if runs.is_some() { harness_model.as_str() } else if engine.is_empty() { model } else { harness_model.as_str() };
    // (Models together: each member's own session, the latest of its engine — not just the chat's latest agent.)
    let prev = if member.is_some() { tools::chats_agent_on(Some(conversation), folder, engine) } else { tools::chats_agent_in(Some(conversation), folder) };
    let prev = prev.filter(|j| j.engine == engine && if engine.is_empty() { tools::cant_resume(j).is_none() } else { super::harness::resumable(j) });
    // What it missed since it last spoke, after the person's words (`together::with_catch_up`).
    let caught_up = member.map(|k| super::together::with_catch_up(conversation, k, text, &message_id, prev.is_some(), model));
    let caught_up = match (caught_up, &talk) {
        (Some(c), Some(note)) => Some(format!("{c}\n\n{note}")),
        (c, _) => c,
    };
    let said = text;
    let text = caught_up.as_deref().unwrap_or(text);
    if let Some(prev) = prev {
        // A plain go-ahead to a plan waiting carries it out, as it always did (the person's words: never the catch-up).
        let go = crate::agents::consent::go_ahead(said) || (prev.plan && crate::apps::is_affirmative(said));
        let ask = runner::Ask {
            text: text.to_string(),
            message_id: Some(message_id),
            go,
            model: Some(model.to_string()).filter(|m| !m.trim().is_empty()),
            model_asked: !model.trim().is_empty(),
            effort_asked: effort.is_some(),
            effort,
            direct: true,
            read_only,
            shots: shots.to_vec(),
            // A phone's words: a turn at most at Auto, the phone's. Another chat's: at most its sender's.
            mode: match (phone.as_ref().map(|_| crate::agents::remote::phone_mode(crate::agents::remote::PHONE_MAX)), cap) {
                (Some(p), Some(c)) => Some(p.min(c)),
                (p, c) => p.or(c),
            },
            phone,
            ..Default::default()
        };
        let (agent, how) = runner::follow_up(&prev.id, ask)?;
        tracing::info!(id = %agent.id, how = ?how, "Code chat: its message went straight to its session");
        return Ok(Sent { agent });
    }
    let chip = modes::or_auto(&store::mode_of(Some(conversation), &cfg.agents_mode));
    let mode = modes::effective(chip, None, folder.cap_mode(), store::bypass_confirmed()).map_err(|r| r.for_model())?;
    // A phone's question: at most Auto, never Bypass.
    let mode = if phone.is_some() { crate::agents::remote::phone_mode(mode) } else { mode };
    // Another chat's words (a side chat's brief): at most its sender's Mode.
    let mode = cap.map_or(mode, |c| mode.min(c));
    let model = if model.trim().is_empty() { cfg.agents_model.clone() } else { model.to_string() };
    let effort = effort.and_then(|e| Effort::parse(&e)).or_else(|| Effort::parse(&cfg.agents_effort)).unwrap_or(Effort::Medium);
    let now = store::now_secs();
    // A chat forked from another (Fork from here): its first turn is Claude Code's own fork of that session (the
    // harness: none yet).
    let fork = if engine.is_empty() { store::take_fork(conversation) } else { None };
    let agent = Agent {
        id: store::new_id(),
        conversation: Some(conversation),
        message_id: Some(message_id.clone()),
        origin: if by_voice { Origin::Voice } else { Origin::Typed },
        folder: folder.name.clone(),
        path: folder.path.clone(),
        brief: text.to_string(),
        model: model.clone(),
        effort: effort.as_str().to_string(),
        // The chat's own model and effort: the person's choice, kept.
        model_asked: true,
        effort_asked: true,
        mode: mode.as_str().to_string(),
        pay: if cfg.agents_pay == "key" { "key".into() } else { "plan".into() },
        session: fork.as_ref().filter(|f| f.seed.is_none() && !f.session.is_empty()).map_or_else(session::new_session_id, |f| f.session.clone()),
        branch: fork.as_ref().map(|f| match &f.seed {
            Some(seed) => store::Branch { seed: Some(seed.clone()), ..Default::default() },
            None => store::Branch { at: Some(f.at.clone()), ..Default::default() },
        }),
        forked: fork,
        engine: engine.to_string(),
        provider,
        status: Status::Queued,
        created_ts: now,
        updated_ts: now,
        turn_list: vec![store::TurnNote {
            n: 1,
            title: store::title_of(text),
            request: text.to_string(),
            message_id: Some(message_id),
            status: Status::Queued,
            mode: mode.as_str().to_string(),
            model,
            effort: effort.as_str().to_string(),
            direct: true,
            read_only,
            shots: shots.to_vec(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let agent = tools::begin(agent, false)?;
    tracing::info!(id = %agent.id, mode = mode.as_str(), "Code chat: its first message started its session");
    Ok(Sent { agent })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_alone_say_what_came() {
        assert_eq!(alone_words(0, 1), "Here's a screen recording.");
        assert_eq!(alone_words(0, 2), "Here are 2 screen recordings.");
        assert_eq!(alone_words(1, 0), "Here's a screenshot.");
        assert_eq!(alone_words(3, 0), "Here are 3 screenshots.");
        assert_eq!(alone_words(1, 1), "Here is a screen recording with a screenshot.");
        assert_eq!(alone_words(2, 2), "Here are 2 screen recordings with 2 screenshots.");
    }

    #[test]
    fn a_typed_message_in_a_code_chat_on_the_plan_goes_straight_to_its_session() {
        let typed = Message { setting: true, offered: true, code_chat: true, on_plan: true, away: false, with_more: false };
        assert!(applies(typed));
        // The switch off, Yap Code off (or no Claude Code here): handed over as before.
        assert!(!applies(Message { setting: false, ..typed }));
        assert!(!applies(Message { offered: false, ..typed }));
        // A plain chat, or a Code chat on a key or an on-device model: Chat's own model answers.
        assert!(!applies(Message { code_chat: false, ..typed }));
        assert!(!applies(Message { on_plan: false, ..typed }));
        // Asked out loud from another app: Chat's model takes it (it may look at the window in front).
        // (Asked with Chat in view, or from a phone, it's `typed`: straight to the session.)
        assert!(!applies(Message { away: true, ..typed }));
        // With a selection, a Skill or a picture Yap took by itself: Chat's own business.
        assert!(!applies(Message { with_more: true, ..typed }));
        assert!(!applies(Message::default()));
    }
}
