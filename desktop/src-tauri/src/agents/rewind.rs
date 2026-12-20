//! **Rewind and Fork from here** on the person's message in a Code chat that
//! works directly (14 Nov 2026; the maintainer, from the Claude Code app's
//! message actions: Copy, Rewind — unavailable while Claude works —, Fork
//! from here). Built from Anthropic's public docs (the Agent SDK's
//! `resumeSessionAt` and `forkSession`, the CLI's `--fork-session`) and the
//! app's behaviour as seen, never from the app's files.
//!
//! - **Rewind** to before a message that started one of Claude's turns: the
//!   chat goes back to before it (the message and everything after go; its
//!   words go back in the message box, the page's part), that turn and the
//!   ones after are marked rewound (kept for their log, never shown), the
//!   files they changed are put back as they were when the person asks, and
//!   Claude never sees those turns again: the next turn starts Claude
//!   Code's own fork of the session up to the end of the turn before
//!   (`--resume <id> --fork-session --resume-session-at <its last message>`,
//!   [`store::Branch`]), or a new session when it was the first (in a
//!   forked chat, the original's at the fork's point). Not while
//!   Claude works (the chat's session, `runner::queue_state`).
//! - **Fork from here** on such a message: a new Code chat in the same
//!   workspace holding the conversation up to and including that message's
//!   turn — its answer too —, its own session Claude Code's fork of the
//!   original at that turn's end (taken by its first turn: [`store::Fork`]).
//!   The original chat and its session are untouched; the files are the
//!   workspace's, shared (a fork branches the conversation, not the folder).
//!
//! **When Claude Code can't make the branch**: `--resume-session-at` is the
//! Agent SDK's documented `resumeSessionAt`, but the CLI reference doesn't
//! list the flag, so Yap asks the installed Claude Code once whether it
//! takes it (`cli::resumes_at`). Where it doesn't, where the session is no
//! longer on this PC, or where a branched run never starts (it refused the
//! point: `fall_back`), the next turn starts a new session whose first
//! message is the conversation kept so far as text ([`seed_of`], Anthropic's
//! own advice for a session that can't be resumed), then the person's words.
//! Never Claude Code's transcript files: their format is internal to it.
//!
//! **The files go back through Claude Code's own checkpoints** (16 Nov 2026,
//! as the Claude app's Rewind; [`files_back`]): every run has them on
//! (`runner::CHECKPOINT_ENV`), each turn keeps where they can take its files
//! back to (`TurnNote::checkpoint`: its session and its first message), and
//! `claude -p --resume <session> --rewind-files <message> --no-session-persistence`
//! does it — documented for the Agent SDK's file checkpointing, checked on
//! 2.1.296: no model call, the files Claude Code's Write, Edit and
//! NotebookEdit changed put back and the files they made deleted, and the
//! session's transcript left as it was. One call a session, the newest
//! first, each to the earliest rewound turn in it that edited a file. As in
//! the Claude app, what a command changed stays as it is (said: ask Claude to
//! undo it), and so does a turn from before the checkpoints (said too). Yap
//! keeps no copies of its own.
//!
//! A message Claude read while it worked (a note, joined to the turn it
//! came in) has neither: rewinding to it would cut a turn in two. A turn
//! from before Yap kept where turns end (`TurnNote::end_uuid`) can't be a
//! branch point: Rewind and Fork say so rather than guess.

use std::time::Duration;

use serde::Serialize;

use super::code_chat;
use super::runner;
use super::store::{self, Agent, Branch, Fork, TurnNote};
use crate::ai::claude_code::cli::{self, Place, Program};
use crate::ai::claude_code::session::{self, Conversation, Pay, RunFiles, Spec};

/// What a Rewind did.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Rewound {
    /// The message's own words, for the box.
    pub text: String,
    /// How many turns went.
    pub turns: usize,
    /// Claude Code put the files its tools changed back as they were.
    pub files_back: bool,
    /// What stays as it is, in words (a command's changes, a turn from before
    /// the checkpoints, Claude Code couldn't).
    pub problems: Vec<String>,
}

/// The longest a `--rewind-files` may take.
const REWIND_TIMEOUT: Duration = Duration::from_secs(60);

/// The most of the conversation a seeded session gets as text (the latest
/// kept, each message cut to [`SEED_EACH`]).
const SEED_MAX: usize = 24_000;
const SEED_EACH: usize = 4_000;

/// **The conversation kept so far, as text** — a new session's first words
/// when Claude Code can't branch the old one: conversation `conversation`'s
/// messages before `upto` (the person's and the answers; Yap's own report
/// lines left out), the latest that fit. None when there are none.
pub(crate) fn seed_of(conversation: u64, upto: usize) -> Option<String> {
    let conv = crate::chat::chats::get(conversation)?;
    let lines: Vec<String> = conv.messages[..upto.min(conv.messages.len())]
        .iter()
        .filter(|m| m.kind.is_empty() && !m.text.trim().is_empty())
        .map(|m| {
            let text: String = m.text.trim().chars().take(SEED_EACH).collect();
            format!("{}: {text}", if m.role == "user" { "Me" } else { "You" })
        })
        .collect();
    seed_text(&lines)
}

/// The seed's words around its lines, the latest that fit [`SEED_MAX`]. Pure.
pub(crate) fn seed_text(lines: &[String]) -> Option<String> {
    let mut kept: Vec<&String> = Vec::new();
    let mut size = 0;
    for l in lines.iter().rev() {
        if size + l.len() > SEED_MAX && !kept.is_empty() {
            break;
        }
        size += l.len();
        kept.push(l);
    }
    if kept.is_empty() {
        return None;
    }
    kept.reverse();
    let body = kept.iter().map(|l| l.as_str()).collect::<Vec<_>>().join("\n\n");
    Some(format!("(Our conversation so far, as text: this chat was rewound or forked, and its session couldn't be resumed at that point.)\n\n{body}\n\n(My next message:)"))
}

/// **Can Claude Code branch `agent`'s session** at a message (the session
/// on this PC, and the flag taken: `cli::resumes_at`)?
fn can_branch(agent: &Agent) -> bool {
    !agent.session.is_empty() && crate::chat::tools::agents::cant_resume(agent).is_none() && crate::ai::claude_code::cli::find().is_some_and(|p| crate::ai::claude_code::cli::resumes_at(&p))
}

/// **A branched run Claude Code never started** (agent `id`'s turn `n`:
/// it refused the point): its next turn starts afresh, the conversation
/// before that turn's message as text, and the turn says so.
pub(crate) fn fall_back(id: &str, n: u32) {
    let Some(agent) = store::get(id) else { return };
    let Some(conversation) = agent.conversation else { return };
    let upto = agent.turn_list.iter().find(|t| t.n == n).and_then(|t| t.message_id.as_deref()).and_then(|m| index_of(m, conversation));
    let seed = upto.and_then(|i| seed_of(conversation, i));
    let why = "Claude Code couldn't pick the conversation up at that point. Send your message again: Claude starts afresh, with the conversation so far given to it as text.";
    if let Some(agent) = store::update(id, |j| {
        j.branch = Some(Branch { seed: seed.clone(), ..Default::default() });
        j.error = Some(why.into());
        if let Some(t) = j.turn_mut(n) {
            t.error = Some(why.into());
        }
    }) {
        tracing::info!(id, turn = n, seeded = seed.is_some(), "Code chat: a branch Claude Code didn't make; the next turn starts afresh");
        runner::told_changed(&agent, "branchFailed");
    }
}

/// The message id of conversation `conversation`'s message `index`.
fn message_id(conversation: u64, index: usize) -> String {
    format!("chat:{conversation}:{index}")
}

/// A message's index in its conversation ("chat:<conversation>:<index>").
fn index_of(id: &str, conversation: u64) -> Option<usize> {
    id.strip_prefix(&format!("chat:{conversation}:"))?.parse().ok()
}

/// **The turn message `index` of `conversation` started**: the chat's own
/// direct turn whose message it is, not rewound.
fn turn_at(conversation: u64, index: usize) -> Result<(Agent, TurnNote), String> {
    let want = message_id(conversation, index);
    store::of_conversation(conversation)
        .into_iter()
        .find_map(|a| {
            let t = a.turn_list.iter().find(|t| t.direct && !t.rewound && t.message_id.as_deref() == Some(want.as_str())).cloned()?;
            Some((a, t))
        })
        .ok_or_else(|| "Rewind and Fork work on a message that started one of Claude's turns in a Code chat.".to_string())
}

/// Where a session branched before turn `n` starts: the end of the latest
/// turn kept before it (`Some(None)`: none — a new session), or `None` when
/// that turn's end isn't known (from before Yap kept it). A turn that never
/// reached Claude Code (it failed before it started — signed out, the folder
/// gone — or was stopped while it waited) put nothing in the session: never
/// the point (18 Nov 2026: one made every later message unrewindable, "from
/// before Yap kept where each turn ends"). Pure.
pub(crate) fn point_before(turns: &[TurnNote], n: u32) -> Option<Option<String>> {
    match turns.iter().filter(|t| t.n < n && !t.rewound && t.ran()).max_by_key(|t| t.n) {
        None => Some(None),
        Some(t) => t.end_uuid.clone().filter(|u| !u.is_empty()).map(Some),
    }
}

/// The turns a Rewind to turn `n` takes back: `n` and every later one kept,
/// newest first. Pure.
pub(crate) fn rewound_from(turns: &[TurnNote], n: u32) -> Vec<u32> {
    let mut gone: Vec<u32> = turns.iter().filter(|t| t.n >= n && !t.rewound).map(|t| t.n).collect();
    gone.sort_unstable_by(|a, b| b.cmp(a));
    gone
}

/// A turn edited a file with Claude Code's own tools (one of its `files` not
/// a command's). Pure.
fn edited(t: &TurnNote) -> bool {
    t.files.iter().any(|f| !t.by_command.iter().any(|c| &c.file == f))
}

/// **What a Rewind of turns `gone` asks Claude Code for**: each session's
/// `(session, message)` to rewind its files to — the earliest of the gone
/// turns in it that edited a file — the newest session first; and the gone
/// turns that edited files with no checkpoint (from before them). Pure.
pub(crate) fn rewinds_for(turns: &[TurnNote], gone: &[u32]) -> (Vec<(String, String)>, Vec<u32>) {
    let mut with: Vec<&TurnNote> = turns.iter().filter(|t| gone.contains(&t.n) && edited(t)).collect();
    with.sort_by_key(|t| t.n);
    let unchecked: Vec<u32> = with.iter().filter(|t| t.checkpoint.as_ref().is_none_or(|c| c.session.is_empty() || c.at.is_empty())).map(|t| t.n).collect();
    // Each session: its earliest such turn's checkpoint, and its latest turn (the order).
    let mut sessions: Vec<(String, String, u32)> = Vec::new();
    for t in with.iter().filter(|t| !unchecked.contains(&t.n)) {
        let Some(c) = &t.checkpoint else { continue };
        match sessions.iter_mut().find(|(s, _, _)| *s == c.session) {
            Some(entry) => entry.2 = entry.2.max(t.n),
            None => sessions.push((c.session.clone(), c.at.clone(), t.n)),
        }
    }
    sessions.sort_by_key(|s| std::cmp::Reverse(s.2));
    (sessions.into_iter().map(|(s, at, _)| (s, at)).collect(), unchecked)
}

/// **`--rewind-files`'s arguments**: session `session`'s files back to before
/// message `at`, nothing written into the session (`settings`: the file with
/// the person's hooks off). Pure.
pub fn rewind_args(session: &str, at: &str, settings: Option<&std::path::Path>) -> Vec<String> {
    let mut a: Vec<String> = ["-p", "--resume", session, "--rewind-files", at, "--no-session-persistence"].iter().map(|s| s.to_string()).collect();
    if let Some(f) = settings {
        a.push("--settings".into());
        a.push(f.display().to_string());
    }
    a
}

/// One `--rewind-files` with `program` in `agent`'s workspace. No model is
/// called, so no way of paying is passed; the person's hooks are off (nothing
/// of theirs runs because they rewound).
fn rewind_session(program: &Program, agent: &Agent, session_id: &str, at: &str) -> Result<(), String> {
    let mut spec = Spec::new(&agent.path, Pay::Plan);
    spec.settings = Some(serde_json::json!({ "disableAllHooks": true }));
    spec.conversation = Conversation::Resume(session_id.to_string());
    let files = RunFiles::write(&spec)?;
    let extra = vec![(runner::CHECKPOINT_ENV.0.to_string(), runner::CHECKPOINT_ENV.1.to_string())];
    let env = session::environment(crate::shell::child_env::vars(), &Pay::Plan, &extra)?;
    let a = rewind_args(session_id, at, files.files().settings.as_deref());
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    let out = cli::run_captured_at(program, &a, Place { dir: agent.path.clone().into(), env, what: "Claude Code" }, REWIND_TIMEOUT)?;
    drop(files);
    if out.code == Some(0) && out.stdout.contains("Files rewound") {
        return Ok(());
    }
    let why = format!("{}\n{}", out.stderr, out.stdout).lines().map(str::trim).find(|l| !l.is_empty()).map(|l| l.chars().take(200).collect::<String>()).unwrap_or_else(|| format!("exit {:?}", out.code));
    Err(why)
}

/// **The files of turns `gone` back as they were** (the module's notes):
/// whether Claude Code put them back, and what stays as it is.
fn files_back(agent: &Agent, gone: &[u32]) -> (bool, Vec<String>) {
    let (rewinds, unchecked) = rewinds_for(&agent.turn_list, gone);
    let mut problems = Vec::new();
    // What its commands changed: as in the Claude app, Rewind leaves it.
    let commands: Vec<String> = agent.turn_list.iter().filter(|t| gone.contains(&t.n)).flat_map(|t| t.by_command.iter().map(|c| c.file.clone())).collect();
    if !commands.is_empty() {
        let shown: Vec<&str> = commands.iter().take(3).map(String::as_str).collect();
        let more = commands.len().saturating_sub(shown.len());
        let more = if more > 0 { format!(" and {more} more") } else { String::new() };
        problems.push(format!("What its commands changed stays as it is ({}{more}): ask Claude to undo it.", shown.join(", ")));
    }
    if !unchecked.is_empty() {
        problems.push("Files from before Yap used Claude Code's checkpoints stay as they are.".into());
    }
    if rewinds.is_empty() {
        return (false, problems);
    }
    let Some(program) = cli::find() else {
        problems.push("Claude Code isn't on this PC, so the files stay as they are.".into());
        return (false, problems);
    };
    let mut back = true;
    for (session_id, at) in &rewinds {
        if let Err(why) = rewind_session(&program, agent, session_id, at) {
            tracing::info!(id = %agent.id, "Code chat: Claude Code couldn't rewind a session's files");
            tracing::debug!(why = %why, "Code chat: --rewind-files said");
            problems.push(format!("Claude Code couldn't put the files back: {why}"));
            back = false;
        }
    }
    (back, problems)
}

/// **Rewind** conversation `conversation` to before its message `index`
/// (the module's doc); `files`: the files the turns changed go back too.
pub fn rewind(conversation: u64, index: usize, files: bool) -> Result<Rewound, String> {
    rewind_as(conversation, index, files, false).map(|(r, _)| r)
}

/// **Edit in a Code chat** (15 Nov 2026, `chat_send`'s `edit`): [`rewind`] to
/// before message `index`, its screenshots kept to go again with the new
/// words, then sent as any message is. The message as it was.
pub fn rewind_for_edit(conversation: u64, index: usize, files: bool) -> Result<crate::chat::chats::ChatMessage, String> {
    rewind_as(conversation, index, files, true).map(|(_, m)| m)
}

/// [`rewind`]; `keep_shots`: the message's own screenshots stay. What it did, and the message.
fn rewind_as(conversation: u64, index: usize, files: bool, keep_shots: bool) -> Result<(Rewound, crate::chat::chats::ChatMessage), String> {
    let (agent, turn) = turn_at(conversation, index)?;
    // (Above a /clear: Claude started afresh after it, and that session isn't the chat's any more.)
    if super::menu::cleared(conversation, &agent.id) {
        return Err("Rewind isn't available above a /clear: Claude started afresh after it. Fork from here still works.".into());
    }
    if agent.status.live() || runner::queue_state(conversation) != "idle" {
        return Err("Claude is working: rewind once it's done, or stop it first.".into());
    }
    // (Models together: two sessions, each with its own way back — not in yet.)
    if super::together::mixed(conversation) {
        return Err(super::together::NO_REWIND.into());
    }
    // Yap's own harness: its own session cut, its files back from its own snapshots.
    if agent.engine == super::harness::ENGINE {
        return rewind_harness(conversation, index, files, keep_shots, &agent, &turn);
    }
    let at = point_before(&agent.turn_list, turn.n).ok_or("Yap can't rewind to here: the turn before it is from before Yap kept where each turn ends. Rewind works from the messages sent since.")?;
    // Before its first turn: a new session — or, in a chat forked from another, the original's at the fork.
    // Where Claude Code can't branch it: a new session with the conversation kept so far as text.
    let branch = match (&at, &agent.forked) {
        (None, None) => Branch::default(),
        (None, Some(f)) if f.seed.is_none() && !f.session.is_empty() && can_branch(&Agent { session: f.session.clone(), ..agent.clone() }) => Branch { at: Some(f.at.clone()), from: Some(f.session.clone()), seed: None },
        (Some(at), _) if can_branch(&agent) => Branch { at: Some(at.clone()), ..Default::default() },
        _ => Branch { seed: seed_of(conversation, index), ..Default::default() },
    };
    // (The message is still there to cut at.)
    crate::chat::chats::get(conversation).and_then(|c| c.messages.get(index).filter(|m| m.role == "user" && m.kind.is_empty()).cloned()).ok_or("That message isn't there any more.")?;
    let gone = rewound_from(&agent.turn_list, turn.n);
    let mut out = Rewound { turns: gone.len(), ..Default::default() };
    // The files first, through Claude Code's own checkpoints.
    if files {
        let (back, problems) = files_back(&agent, &gone);
        out.files_back = back;
        out.problems = problems;
    }
    let message = crate::chat::chats::rewind(conversation, index, keep_shots)?;
    out.text = message.text.clone();
    let Some(agent) = store::update(&agent.id, |j| {
        for t in j.turn_list.iter_mut() {
            if gone.contains(&t.n) {
                t.rewound = true;
            }
        }
        j.branch = Some(branch.clone());
        // Nothing of those turns waits on anyone now.
        j.plan = false;
        j.plan_allowed = false;
        j.asks = false;
        if j.report_message_id.as_deref().and_then(|m| index_of(m, conversation)).is_some_and(|i| i >= index) {
            j.report_message_id = None;
        }
    }) else {
        return Err("The chat's agent isn't there any more.".into());
    };
    store::saved().map_err(|e| e.to_string())?;
    tracing::info!(id = %agent.id, conversation, turn = turn.n, turns = out.turns, files, files_back = out.files_back, problems = out.problems.len(), fresh = branch.at.is_none(), seeded = branch.seed.is_some(), "Code chat: rewound");
    runner::told_changed(&agent, "rewound");
    Ok((out, message))
}

/// **A Rewind in a chat on Yap's own harness** (19 Dec 2026, phase 2): the
/// files its turns from `turn` on changed put back from its snapshots
/// (`harness/snap.rs`; `files`), its session cut where `turn` began
/// (`harness/session.rs`), the chat's messages from `index` on gone, those
/// turns marked rewound. Its next message goes on from there.
fn rewind_harness(conversation: u64, index: usize, files: bool, keep_shots: bool, agent: &Agent, turn: &TurnNote) -> Result<(Rewound, crate::chat::chats::ChatMessage), String> {
    crate::chat::chats::get(conversation).and_then(|c| c.messages.get(index).filter(|m| m.role == "user" && m.kind.is_empty()).cloned()).ok_or("That message isn't there any more.")?;
    let gone = rewound_from(&agent.turn_list, turn.n);
    let mut out = Rewound { turns: gone.len(), ..Default::default() };
    if files {
        let lost = gone.iter().filter(|n| agent.turn_list.iter().any(|t| t.n == **n && !t.files.is_empty()) && !super::harness::snap::kept(&agent.id, **n)).count();
        let (back, problems) = super::harness::snap::restore(&agent.id, &gone);
        out.files_back = back > 0 || problems.is_empty();
        out.problems = problems;
        // What its commands changed: as in a Claude Code chat, Rewind leaves it.
        let commands: Vec<String> = agent.turn_list.iter().filter(|t| gone.contains(&t.n)).flat_map(|t| t.by_command.iter().map(|c| c.file.clone())).collect();
        if !commands.is_empty() {
            let shown: Vec<&str> = commands.iter().take(3).map(String::as_str).collect();
            let more = commands.len().saturating_sub(shown.len());
            let more = if more > 0 { format!(" and {more} more") } else { String::new() };
            out.problems.push(format!("What its commands changed stays as it is ({}{more}): ask {} to undo it.", shown.join(", "), super::harness::who(agent)));
        }
        if lost > 0 {
            out.problems.push("Files changed more than 7 days ago stay as they are.".into());
        }
    }
    if !super::harness::session::cut_before(&agent.id, turn.n) {
        // (Where it began isn't known: its next message starts afresh.)
        tracing::info!(id = %agent.id, turn = turn.n, "Code chat: its harness session had no record of that turn; the next message starts afresh");
        if let Some(p) = super::harness::session::path(&agent.id) {
            let _ = std::fs::remove_file(p);
        }
    }
    let message = crate::chat::chats::rewind(conversation, index, keep_shots)?;
    out.text = message.text.clone();
    let Some(agent) = store::update(&agent.id, |j| {
        for t in j.turn_list.iter_mut() {
            if gone.contains(&t.n) {
                t.rewound = true;
            }
        }
        j.plan = false;
        j.plan_allowed = false;
        j.asks = false;
        if j.report_message_id.as_deref().and_then(|m| index_of(m, conversation)).is_some_and(|i| i >= index) {
            j.report_message_id = None;
        }
    }) else {
        return Err("The chat's agent isn't there any more.".into());
    };
    store::saved().map_err(|e| e.to_string())?;
    tracing::info!(id = %agent.id, conversation, turn = turn.n, turns = out.turns, files, files_back = out.files_back, problems = out.problems.len(), "Code chat: rewound (Yap's own harness)");
    runner::told_changed(&agent, "rewound");
    Ok((out, message))
}

/// **Fork from here**: a new Code chat holding conversation
/// `conversation` up to and including its message `index`'s turn (the
/// module's doc). Its id.
pub fn fork(conversation: u64, index: usize) -> Result<u64, String> {
    let (agent, turn) = turn_at(conversation, index)?;
    super::harness::not_yet(&agent, "Fork from here")?;
    if turn.status.live() {
        return Err("Claude is still on that message: fork from here once it's done.".into());
    }
    let at = turn.end_uuid.clone().filter(|u| !u.is_empty()).ok_or("Yap can't fork from here: that message is from before Yap kept where each turn ends. Fork works from the messages sent since.")?;
    // Claude Code's own fork when it can make one; else the fork's first turn starts afresh with the conversation as text.
    let precise = can_branch(&agent);
    let conv = crate::chat::chats::get(conversation).ok_or("That chat isn't there any more.")?;
    // Up to the next turn's message (this turn's answer included), else the whole chat.
    let next = store::of_conversation(conversation)
        .iter()
        .flat_map(|a| a.turn_list.iter())
        .filter(|t| t.direct && !t.rewound)
        .filter_map(|t| t.message_id.as_deref().and_then(|m| index_of(m, conversation)))
        .filter(|i| *i > index)
        .min();
    let upto = next.unwrap_or(conv.messages.len());
    let title = format!("{} (fork)", if conv.title.trim().is_empty() { "Untitled" } else { conv.title.trim() });
    let new = crate::chat::chats::fork(conversation, upto, &title)?;
    // The same workspace and Mode; its first turn branches the session.
    let folder = code_chat::folder_of(Some(conversation)).or_else(|| code_chat::folder_at(&agent.path));
    code_chat::set(new.id, folder.as_ref());
    // Its + menu's folders and servers off too (menu.rs).
    super::menu::forked(conversation, new.id);
    if let Some(mode) = store::modes_of(conversation) {
        store::set_mode(new.id, &mode);
    }
    let seed = if precise { None } else { seed_of(new.id, usize::MAX) };
    store::set_fork(new.id, Fork { session: if precise { agent.session.clone() } else { String::new() }, at, from: conversation, seed });
    store::saved().map_err(|e| e.to_string())?;
    tracing::info!(id = %agent.id, conversation, fork = new.id, turn = turn.n, messages = upto, precise, "Code chat: forked from here");
    Ok(new.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(n: u32, end: Option<&str>) -> TurnNote {
        TurnNote { n, end_uuid: end.map(str::to_string), direct: true, started_ts: 100 + u64::from(n), ..Default::default() }
    }

    /// **A turn that never reached Claude Code** (18 Nov 2026): one that
    /// failed before it started (signed out, the folder gone) or was stopped
    /// while it waited put nothing in the session, so it's never the branch
    /// point — before, every message after it was "from before Yap kept where
    /// each turn ends", and couldn't be rewound to.
    #[test]
    fn a_turn_that_never_ran_is_no_branch_point() {
        let never = TurnNote { status: store::Status::Failed, started_ts: 0, ..turn(2, None) };
        let turns = vec![turn(1, Some("u1")), never, turn(3, Some("u3"))];
        assert_eq!(point_before(&turns, 3), Some(Some("u1".into())));
        // Rewound to the failed message itself: the turn before it, as ever.
        assert_eq!(point_before(&turns, 2), Some(Some("u1".into())));
        // The chat's first message failed before it started: before the next, a new session.
        let first_failed = vec![TurnNote { started_ts: 0, ..turn(1, None) }, turn(2, Some("u2"))];
        assert_eq!(point_before(&first_failed, 2), Some(None));
    }

    #[test]
    fn a_rewind_branches_at_the_end_of_the_turn_before_or_starts_afresh() {
        let turns = vec![turn(1, Some("u1")), turn(2, Some("u2")), turn(3, Some("u3"))];
        // To before turn 3: the session as it stood at turn 2's end.
        assert_eq!(point_before(&turns, 3), Some(Some("u2".into())));
        // To before the first: a new session.
        assert_eq!(point_before(&turns, 1), Some(None));
        // A turn rewound before is no branch point: the one kept before it is.
        let mut skipped = turns.clone();
        skipped[1].rewound = true;
        assert_eq!(point_before(&skipped, 3), Some(Some("u1".into())));
        // The turn before is from before Yap kept where turns end: no guess.
        let old = vec![turn(1, None), turn(2, Some("u2"))];
        assert_eq!(point_before(&old, 2), None);
    }

    #[test]
    fn a_rewind_takes_back_its_turn_and_every_later_one_kept_newest_first() {
        let mut turns = vec![turn(1, Some("u1")), turn(2, Some("u2")), turn(3, Some("u3")), turn(4, Some("u4"))];
        turns[2].rewound = true;
        assert_eq!(rewound_from(&turns, 2), [4, 2]);
        assert_eq!(rewound_from(&turns, 5), Vec::<u32>::new());
    }

    #[test]
    fn a_rewinds_files_go_back_through_each_sessions_earliest_checkpoint_newest_session_first() {
        use store::{Checkpoint, CommandFile};
        let at = |s: &str, a: &str| Some(Checkpoint { session: s.into(), at: a.into() });
        let t = |n: u32, files: &[&str], cp: Option<Checkpoint>| TurnNote { n, files: files.iter().map(|f| f.to_string()).collect(), checkpoint: cp, direct: true, ..Default::default() };
        let turns = vec![
            t(1, &["notes.md"], at("s1", "m1")),
            t(2, &[], at("s1", "m2")),
            t(3, &["beds.js"], at("s1", "m3")),
            // A Rewind before turn 4 started a new session: its own checkpoints.
            t(4, &["map.js"], at("s2", "m4")),
            t(5, &["notes.md"], at("s2", "m5")),
        ];
        // Back to before turn 2: session 2 to before turn 4, then session 1 to before turn 3 (turn 2 edited nothing).
        assert_eq!(rewinds_for(&turns, &[5, 4, 3, 2]), (vec![("s2".into(), "m4".into()), ("s1".into(), "m3".into())], vec![]));
        assert_eq!(rewinds_for(&turns, &[5]), (vec![("s2".into(), "m5".into())], vec![]));
        // A turn whose only files were a command's: nothing for Claude Code to rewind.
        let by_command = vec![TurnNote { by_command: vec![CommandFile { file: "costs.xlsx".into(), new: true }], ..t(6, &["costs.xlsx"], at("s2", "m6")) }];
        assert_eq!(rewinds_for(&by_command, &[6]), (vec![], vec![]));
        // A turn from before the checkpoints: said, never guessed.
        let old = vec![t(1, &["notes.md"], None), t(2, &["beds.js"], at("s1", "m2"))];
        assert_eq!(rewinds_for(&old, &[2, 1]), (vec![("s1".into(), "m2".into())], vec![1]));
        // The call: nothing written into the session, the person's hooks off.
        let a = rewind_args("s1", "m3", Some(std::path::Path::new("settings.json")));
        assert_eq!(a, ["-p", "--resume", "s1", "--rewind-files", "m3", "--no-session-persistence", "--settings", "settings.json"]);
    }

    #[test]
    fn a_seeded_session_gets_the_latest_of_the_conversation_as_text() {
        let lines: Vec<String> = vec!["Me: the code word is PELICAN".into(), "You: OK".into()];
        let seed = seed_text(&lines).unwrap();
        assert!(seed.contains("Me: the code word is PELICAN\n\nYou: OK"));
        assert!(seed.ends_with("(My next message:)"));
        assert_eq!(seed_text(&[]), None);
        // Too long: the latest that fit, never cut mid-message.
        let long: Vec<String> = (0..20).map(|i| format!("Me: {i} {}", "x".repeat(3_000))).collect();
        let seed = seed_text(&long).unwrap();
        assert!(seed.contains("Me: 19 ") && !seed.contains("Me: 0 "));
        assert!(seed.len() < SEED_MAX + 1_000);
    }

    #[test]
    fn a_message_id_is_its_index_in_its_own_chat() {
        assert_eq!(index_of(&message_id(7, 12), 7), Some(12));
        assert_eq!(index_of("chat:70:12", 7), None);
        assert_eq!(index_of("chat:7:x", 7), None);
    }
}
