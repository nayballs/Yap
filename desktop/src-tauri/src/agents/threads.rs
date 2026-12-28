//! **Threads** (28 Dec 2026, the Threads panel: Claude Desktop's Projects as
//! the model). A Code chat's side chats (`linked.rs`: the chats its Claude
//! started) are its **threads**: listed in the panel beside it, grouped by
//! where each stands, never in the conversation list. Each row: its title,
//! its state, who works it (Claude or ChatGPT, its model), its checklist
//! ("5/8", its latest turn's to-dos) and when it last changed.
//!
//! - **The states**, from its agent and the person's marks, never stored but
//!   for Done: `waiting` (it asks the person: a card to allow, or its last
//!   words a question), `working` (its turn runs or waits for a slot),
//!   `idle` (its turn is over: ready to read, `failed` when it went wrong)
//!   and `done` (the person marked it so, and nothing was said since).
//! - **The workspace chat coordinates** (phase 3, `agents_coordinate`, on by
//!   default): a Code chat that isn't itself a thread never edits code. Its
//!   own Claude's turns are read only ([`coordinates`]: `direct.rs` marks
//!   them, the runner and the harness switch the editing tools off) and its
//!   session is told it coordinates ([`COORDINATOR_PROMPT`]): it reads, plans
//!   and answers, and starts a thread (`start_chat`) for any change, which
//!   reports back by itself. Its threads edit, as any Code chat did.
//! - **Done** is the person's mark (`linked::set_resolved`): any message after
//!   it (theirs, the workspace chat's, its own turn) opens the thread again.

use serde::Serialize;

use super::linked;
use super::steps::Todo;
use super::store::{self, Agent, Status};

/// Where a thread stands.
pub const WAITING: &str = "waiting";
pub const WORKING: &str = "working";
pub const IDLE: &str = "idle";
pub const DONE: &str = "done";

/// **What a coordinating chat's session is told** (its system prompt, after
/// Yap's own): it doesn't edit, its threads do.
pub const COORDINATOR_PROMPT: &str = "You are this workspace's coordinator in Yap, as the project chat is in the Claude app's Projects. You never edit code or files yourself: your file-editing tools are switched off, and you run only commands that look (ls, git log, git status, grep, tests that change nothing). You read, search, plan, answer questions and keep the user up to date. For any change to the code or files, start a thread with start_chat: a clear brief with the goal, what you already know and what done looks like (propose: false when the user asked for the work; propose: true when it's only your idea). Each thread is its own Claude working in the workspace (in a Git workspace on a branch and worktree of its own), shown in the Threads panel beside this chat, and it reports back to you by itself when it finishes a turn: never wait for it or poll it. Start several threads for work that can run apart. When a report comes, the user already sees it as a line under the thread's title with the full report a click away, so never repeat or summarise it at length: say in one or two sentences what it means for them and what's next, and answer the thread with message_chat if it needs more. Merging a thread's branch is the user's call: ask them first.";

/// **Does Code chat `conversation`'s own Claude coordinate** (read only, its
/// threads doing the work)? Yap Code on, "The workspace chat coordinates" on,
/// and the chat isn't itself a thread (another chat started it).
pub fn coordinates(cfg: &crate::config::YapConfig, conversation: u64) -> bool {
    cfg.agents_enabled && cfg.agents_coordinate && linked::parent_of(conversation).is_none()
}

/// **One thread's row** in the panel.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Thread {
    pub id: u64,
    pub title: String,
    /// [`WAITING`], [`WORKING`], [`IDLE`] or [`DONE`].
    pub state: &'static str,
    /// Its turn went wrong (failed, or Yap quit while it ran).
    pub failed: bool,
    /// "Claude" or "ChatGPT".
    pub engine: &'static str,
    /// Its model id and effort, when known.
    pub model: String,
    pub effort: String,
    /// Its latest turn's checklist: done, and in all (0: none).
    pub done: u32,
    pub total: u32,
    /// The checklist itself (the open thread's card).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub todos: Vec<Todo>,
    /// Its row's second line: the step it's on while it works, else its
    /// last words' first line.
    pub line: String,
    pub updated_ts: u64,
    /// Its own branch, in its own worktree.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
}

/// **Where a thread stands**, from its newest agent (`None`: none ran yet),
/// when it was marked done and when it last changed. Pure.
pub fn state_of(agent: Option<&Agent>, resolved: Option<u64>, updated: u64) -> (&'static str, bool) {
    let failed = agent.is_some_and(|a| matches!(a.status, Status::Failed | Status::Interrupted));
    match agent {
        Some(a) if a.status == Status::Asking => (WAITING, false),
        Some(a) if a.status.live() => (WORKING, false),
        _ if resolved.is_some_and(|r| r >= updated) => (DONE, failed),
        Some(a) if a.asks && !failed => (WAITING, false),
        // (Started, nothing run yet: on its way.)
        None => (WORKING, false),
        _ => (IDLE, failed),
    }
}

/// A checklist's count: done and in all, and the line in progress. Pure.
pub fn checklist(todos: &[Todo]) -> (u32, u32, String) {
    let done = todos.iter().filter(|t| t.status == "completed").count() as u32;
    let now = todos.iter().find(|t| t.status == "in_progress").map(|t| if t.active_form.is_empty() { t.content.clone() } else { t.active_form.clone() }).unwrap_or_default();
    (done, todos.len() as u32, now)
}

/// Words' first line that says something, at most 140 characters, without
/// Markdown's marks at its start. Pure.
pub fn first_line(text: &str) -> String {
    let line = text.lines().map(|l| l.trim().trim_start_matches(['#', '>', '-', '*', ' '])).find(|l| !l.is_empty()).unwrap_or("");
    let line = line.replace("**", "");
    if line.chars().count() > 140 {
        format!("{}…", line.chars().take(139).collect::<String>().trim_end())
    } else {
        line
    }
}

/// **Chat `parent`'s threads**, the newest first.
pub fn of(parent: u64) -> Vec<Thread> {
    let (started_by, _) = linked::listing();
    let cfg = crate::config::load();
    let global = crate::chat::turn::resolve_chat_endpoint(&cfg).map_or(linked::CLAUDE, |e| linked::family(&e.3));
    let mut out: Vec<Thread> = Vec::new();
    for (&id, _) in started_by.iter().filter(|(_, &by)| by == parent) {
        let Some(c) = crate::chat::chats::get(id).filter(|c| c.archived_ts == 0) else { continue };
        let agent = store::of_conversation(id).into_iter().max_by_key(|a| a.created_ts);
        let (state, failed) = state_of(agent.as_ref(), linked::resolved_at(id), c.updated_ts);
        let own = linked::engine_of(id);
        let family = own.as_ref().map_or(global, |e| e.family());
        let effort = agent.as_ref().map(|a| a.effort.clone()).filter(|e| !e.is_empty()).or_else(|| own.as_ref().map(|e| e.effort.clone())).unwrap_or_default();
        let model = agent.as_ref().map(|a| a.model.clone()).filter(|m| !m.is_empty()).or_else(|| own.as_ref().map(|e| e.model.clone())).unwrap_or_default();
        let todos = agent.as_ref().and_then(|a| a.turn_list.last()).map(|t| t.todos.clone()).unwrap_or_default();
        let (done, total, now) = checklist(&todos);
        out.push(Thread {
            id,
            title: c.title,
            state,
            failed,
            engine: if family == linked::CHATGPT { "ChatGPT" } else { "Claude" },
            model,
            effort,
            done,
            total,
            todos,
            line: if state == WORKING && !now.is_empty() { now } else { agent.as_ref().map(|a| first_line(&a.text)).unwrap_or_default() },
            updated_ts: c.updated_ts.max(agent.as_ref().map_or(0, |a| a.updated_ts)),
            branch: super::worktrees::of(id).map(|k| k.branch),
        });
    }
    out.sort_by_key(|t| std::cmp::Reverse(t.updated_ts));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(status: Status, asks: bool) -> Agent {
        Agent { status, asks, ..Default::default() }
    }

    #[test]
    fn a_threads_state_comes_from_its_agent_and_the_persons_mark() {
        assert_eq!(state_of(Some(&agent(Status::Asking, false)), None, 10), (WAITING, false));
        assert_eq!(state_of(Some(&agent(Status::Running, false)), Some(20), 10), (WORKING, false));
        assert_eq!(state_of(Some(&agent(Status::Queued, false)), None, 10), (WORKING, false));
        assert_eq!(state_of(None, None, 10), (WORKING, false));
        assert_eq!(state_of(Some(&agent(Status::Done, false)), None, 10), (IDLE, false));
        assert_eq!(state_of(Some(&agent(Status::Done, true)), None, 10), (WAITING, false));
        assert_eq!(state_of(Some(&agent(Status::Failed, false)), None, 10), (IDLE, true));
        // Marked done: done, until something's said after.
        assert_eq!(state_of(Some(&agent(Status::Done, true)), Some(10), 10), (DONE, false));
        assert_eq!(state_of(Some(&agent(Status::Done, false)), Some(10), 11), (IDLE, false));
    }

    #[test]
    fn a_checklist_counts_whats_done_and_names_the_line_in_progress() {
        let t = |content: &str, status: &str, active: &str| Todo { content: content.into(), status: status.into(), active_form: active.into() };
        let list = vec![t("Read it", "completed", ""), t("Fix it", "in_progress", "Fixing it"), t("Test it", "pending", "")];
        assert_eq!(checklist(&list), (1, 3, "Fixing it".to_string()));
        assert_eq!(checklist(&[]), (0, 0, String::new()));
    }

    #[test]
    fn a_rows_line_is_the_first_thing_its_words_say() {
        assert_eq!(first_line("\n## **Done**: PR 303 merged\nMore"), "Done: PR 303 merged");
        assert_eq!(first_line(""), "");
        assert_eq!(first_line(&"a".repeat(200)).chars().count(), 140);
    }
}
