//! **The harness's session** (19 Dec 2026): a Code chat's conversation with
//! its model, kept by Yap — `agents/<id>/session.json`, the messages as Chat
//! Completions has them (the person's, the model's with its calls, the
//! tools' results). The model's own output items ride along with its
//! messages (`yap_responses`: the ChatGPT plan's reasoning, encrypted, and
//! its calls), so each step and each later turn sends them back whole, as
//! OpenAI's stateless reasoning asks (`ai/llm/responses.rs`).
//!
//! - **Never another app's data**: only Yap's own folder for the agent
//!   (`store::dir`), swept with it after 7 days (`store::sweep`): its next
//!   message then starts a new session.
//! - **Pictures only in the turn they came with**: the saved user message
//!   keeps their words and the files they were saved as (`shots.rs`), never
//!   their bytes.
//! - **Too long for the model** ([`fit`]): its oldest turns left out of what
//!   is sent (kept in the file) until it's within [`ROOM`] of the window.
//!   (Compaction is a later phase.)
//! - **Its instructions** ([`instructions`]): Yap's, then the workspace's own
//!   `AGENTS.md` and `CLAUDE.md`, as the person wrote them for their tools.
//! - **Where each turn starts** (`turns`, phase 2): a Rewind to a message
//!   cuts the session there ([`cut_before`]); and what the model has seen of
//!   each file (`seen`, the stale-edit guard: `write.rs`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// The file, in the agent's own folder.
pub const FILE: &str = "session.json";
/// The share of the model's window a session may fill before its oldest
/// turns are left out of what's sent.
pub const ROOM: f64 = 0.7;
/// The most of an `AGENTS.md` or `CLAUDE.md` that goes in the instructions.
const PROJECT_NOTES_MAX: usize = 40_000;

/// Saves of the session file (a failed one is only logged: the turn goes on
/// from memory, and the next save tries again).
pub static SAVER: crate::shell::saving::Saver = crate::shell::saving::Saver::quiet("harnessSession", "a Code chat's session", nothing_waits);

fn nothing_waits() -> Result<(), crate::shell::saving::SaveError> {
    Ok(())
}

/// `agents/<id>/session.json`.
pub fn path(id: &str) -> Option<PathBuf> {
    crate::agents::store::dir(id).map(|d| d.join(FILE))
}

/// Where turn `n`'s messages start (its first, the person's).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnAt {
    pub n: u32,
    pub at: usize,
}

/// **A session as its file keeps it.**
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Saved {
    #[serde(default)]
    pub messages: Vec<Value>,
    #[serde(default)]
    pub turns: Vec<TurnAt>,
    /// Each file as the model last read or wrote it (`write::Seen`).
    #[serde(default)]
    pub seen: super::write::Seen,
}

impl Saved {
    /// Turn `n` starts now: where its messages begin (a turn of that number from before goes).
    pub fn begin(&mut self, n: u32) {
        self.turns.retain(|t| t.n < n);
        self.turns.push(TurnAt { n, at: self.messages.len() });
    }
}

/// **The session so far** (empty: a new session).
pub fn load(id: &str) -> Saved {
    let Some(p) = path(id) else { return Saved::default() };
    let Ok(text) = std::fs::read_to_string(&p) else { return Saved::default() };
    serde_json::from_str::<Saved>(&text).unwrap_or_else(|_| {
        tracing::info!(id, "Harness: its session file couldn't be read; a new session");
        Saved::default()
    })
}

/// **Save the session** (pictures left out: [`saved`]).
pub fn save(id: &str, s: &Saved) {
    let Some(p) = path(id) else { return };
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let kept = Saved { messages: s.messages.iter().map(saved).collect(), turns: s.turns.clone(), seen: s.seen.clone() };
    if let Err(e) = SAVER.write_json(&p, &kept, false) {
        tracing::info!(id, "Harness: its session couldn't be saved ({})", e.reason.words());
        SAVER.nothing_to_save();
    }
}

/// **The session cut before turn `n`** (a Rewind to its message): its
/// messages and the later turns' gone, what the model saw forgotten (the
/// files are put back). False when Yap doesn't know where it starts.
pub fn cut_before(id: &str, n: u32) -> bool {
    let mut s = load(id);
    let Some(at) = s.turns.iter().find(|t| t.n == n).map(|t| t.at) else { return false };
    s.messages.truncate(at);
    s.turns.retain(|t| t.n < n);
    s.seen.clear();
    save(id, &s);
    true
}

/// Is there a session to carry on (its file there)?
pub fn exists(id: &str) -> bool {
    path(id).is_some_and(|p| p.is_file())
}

/// A message as the file keeps it: a user message's pictures gone, its
/// words kept. Pure.
pub fn saved(m: &Value) -> Value {
    if m["role"] != "user" || !m["content"].is_array() {
        return m.clone();
    }
    let parts = m["content"].as_array().map(Vec::as_slice).unwrap_or_default();
    let words: Vec<&str> = parts.iter().filter(|p| p["type"] == "text").filter_map(|p| p["text"].as_str()).collect();
    let pictures = parts.iter().filter(|p| p["type"] == "image_url").count();
    let mut text = words.join("\n\n");
    if pictures > 0 {
        text.push_str(&format!("\n\n({pictures} picture{} came with this message.)", if pictures == 1 { "" } else { "s" }));
    }
    json!({ "role": "user", "content": text })
}

/// **A user message**: `text`, and the pictures (`image/png`… base64) with
/// it. Pure.
pub fn user(text: &str, pictures: &[crate::ai::claude_code::session::Image]) -> Value {
    if pictures.is_empty() {
        return json!({ "role": "user", "content": text });
    }
    let mut parts = vec![json!({ "type": "text", "text": text })];
    parts.extend(pictures.iter().map(|p| json!({ "type": "image_url", "image_url": { "url": format!("data:{};base64,{}", p.media_type, p.base64) } })));
    json!({ "role": "user", "content": parts })
}

/// **How many tokens `messages` come to**, roughly (4 characters a token, a
/// picture ~750). Pure.
pub fn tokens(messages: &[Value]) -> u64 {
    (messages.iter().map(size).sum::<usize>() / 4) as u64
}

/// A message's size in characters, roughly as the model reads it (a
/// picture counted as ~3,000 characters). Pure.
fn size(m: &Value) -> usize {
    let content = match &m["content"] {
        Value::String(s) => s.len(),
        Value::Array(parts) => parts.iter().map(|p| if p["type"] == "image_url" { 3_000 } else { p["text"].as_str().map_or(0, str::len) }).sum(),
        _ => 0,
    };
    let calls = m["tool_calls"].as_array().map_or(0, |c| c.iter().map(|c| c["function"]["arguments"].as_str().map_or(0, str::len) + 40).sum());
    // (The ChatGPT plan's reasoning goes back too, encrypted: about as long as it reads.)
    let own = m["yap_responses"].as_array().map_or(0, |o| o.iter().filter(|i| i["type"] == "reasoning").map(|i| i["encrypted_content"].as_str().map_or(0, str::len) / 2).sum());
    content + calls + own
}

/// **What's sent of the session** for a model whose window is `window`
/// tokens (0: not known — all of it): its oldest turns (each from a user
/// message to the next) left out until it's within [`ROOM`] of the window,
/// at 4 characters a token; the newest turn always stays. Pure.
pub fn fit(messages: &[Value], window: u64) -> &[Value] {
    if window == 0 {
        return messages;
    }
    let room = (window as f64 * ROOM * 4.0) as usize;
    let mut total: usize = messages.iter().map(size).sum();
    let starts: Vec<usize> = messages.iter().enumerate().filter(|(_, m)| m["role"] == "user").map(|(i, _)| i).collect();
    let mut from = 0;
    for &next in starts.iter().skip(1) {
        if total <= room {
            break;
        }
        total -= messages[from..next].iter().map(size).sum::<usize>();
        from = next;
    }
    &messages[from..]
}

/// What a turn may do, as its instructions say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum May {
    /// Read and change files.
    Edit,
    /// Plan mode: read, then a plan to approve.
    Plan,
    /// A read-only turn ("have a look").
    Read,
    /// A coordinating Code chat's own turn (`threads.rs`): read only, its threads doing the work.
    Coordinate,
}

/// **The harness's instructions** for a Code chat in `folder` on `model`:
/// what it is and how it works (Yap's words), then the workspace's own
/// notes for its tools. Blocking (reads the notes).
pub fn instructions(folder: &Path, model: &str, may: May) -> String {
    let place = folder.display();
    let mut out = format!(
        "You are the coding agent in a Code chat in Yap, a desktop app on the user's Windows PC: their own model ({model}) working in their project folder, {place}. \
The user talks to you in the chat, by typing or by voice, and may hear your final answer read aloud.\n\n\
How to work:\n\
- Look at the actual files before you answer: list the folder, find files, search and read them. Never guess what a file says.\n\
- Paths are relative to the project folder. When you name a place in the code, write it as path:line (src/app.ts:42) so the user can open it.\n\
- For a task of several steps, keep a short plan with update_plan as you go.\n\
- For a broad search, or reading many files, hand parts to helpers with spawn_helper (several in one step work at once): each reports back, and none can change anything.\n\
- Between steps, say in a sentence what you're doing when it helps the user follow; finish with your answer, plainly.\n"
    );
    match may {
        May::Edit => out.push_str("- Change files with your edit tools, keeping to the project's own style. Make focused changes: only what the task needs.\n- Run commands with exec_command (tests, builds, git, installs) and check their results; after a change, run the project's tests or build when it has them. Some commands ask the user first: if one is refused, carry on without it and say so.\n- A long-running command (a dev server, a watcher) goes on in the background as a session, and is stopped when you finish: tell the user how to start it themselves if they need it running.\n"),
        May::Plan => out.push_str("- This is Plan mode: don't change any files, and run only commands that look (list, read, search, git status). Look at what's needed, then finish with a plan for the user to approve: the steps, and the files each one changes. They'll say when to go ahead.\n"),
        May::Read => out.push_str("- This turn is read only: don't change any files, and run only commands that look. Finish with a short summary of what you found.\n"),
        May::Coordinate => {
            out.push_str("- ");
            out.push_str(crate::agents::threads::COORDINATOR_PROMPT);
            out.push('\n');
        }
    }
    for name in ["AGENTS.md", "CLAUDE.md"] {
        let Ok(text) = std::fs::read_to_string(folder.join(name)) else { continue };
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        let cut = crate::agents::steps::clip(text, PROJECT_NOTES_MAX);
        out.push_str(&format!("\nThe project's own notes for its coding tools ({name}), as the user wrote them:\n<{name}>\n{cut}\n</{name}>\n"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_keeps_a_pictures_words_never_its_bytes() {
        let pic = crate::ai::claude_code::session::Image { media_type: "image/png".into(), base64: "iVBORw0KGgo".into() };
        let m = user("What's wrong here?", &[pic]);
        assert_eq!(m["content"][1]["image_url"]["url"], "data:image/png;base64,iVBORw0KGgo");
        let kept = saved(&m);
        assert_eq!(kept["content"], "What's wrong here?\n\n(1 picture came with this message.)");
        // Everything else as it is.
        let answer = json!({ "role": "assistant", "content": null, "tool_calls": [{ "id": "c1" }], "yap_responses": [{ "type": "reasoning", "encrypted_content": "gAAAA" }] });
        assert_eq!(saved(&answer), answer);
        assert_eq!(user("Hi", &[]), json!({ "role": "user", "content": "Hi" }));
    }

    #[test]
    fn a_rewind_cuts_the_session_where_its_turn_began() {
        let id = format!("sesstest{}", std::process::id());
        let mut s = Saved::default();
        s.begin(1);
        s.messages.push(json!({ "role": "user", "content": "one" }));
        s.messages.push(json!({ "role": "assistant", "content": "1" }));
        s.begin(2);
        s.messages.push(json!({ "role": "user", "content": "two" }));
        s.seen.insert("a.md".into(), "h".into());
        save(&id, &s);
        assert!(exists(&id));
        assert!(cut_before(&id, 2));
        let back = load(&id);
        assert_eq!(back.messages.len(), 2);
        assert_eq!(back.turns, vec![TurnAt { n: 1, at: 0 }]);
        assert!(back.seen.is_empty());
        // A turn it never kept: not cut.
        assert!(!cut_before(&id, 5));
        // A turn begun again (after a Rewind) replaces the old record of it.
        let mut again = load(&id);
        again.begin(2);
        again.begin(2);
        assert_eq!(again.turns.len(), 2);
        if let Some(d) = crate::agents::store::dir(&id) {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    #[test]
    fn a_long_session_sends_its_newest_turns() {
        let long = "x".repeat(4_000);
        let msgs: Vec<Value> = (0..6).flat_map(|i| [json!({ "role": "user", "content": format!("turn {i} {long}") }), json!({ "role": "assistant", "content": long.clone() })]).collect();
        // Room for everything: all of it.
        assert_eq!(fit(&msgs, 1_000_000).len(), 12);
        assert_eq!(fit(&msgs, 0).len(), 12);
        // Room for about two turns (8,000 characters each): the newest ones, from a user message.
        let sent = fit(&msgs, 7_000);
        assert!(sent.len() < 12 && sent[0]["role"] == "user");
        assert!(sent.last().unwrap()["content"] == long);
        // Never less than the newest turn.
        assert_eq!(fit(&msgs, 1).len(), 2);
    }

    #[test]
    fn the_instructions_carry_the_projects_own_notes() {
        let dir = std::env::temp_dir().join(format!("yap-harness-notes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("AGENTS.md"), "Run the tests with npm test.\n").unwrap();
        let text = instructions(&dir, "gpt-6.3-astra", May::Edit);
        assert!(text.contains("their own model (gpt-6.3-astra)"));
        assert!(text.contains("<AGENTS.md>\nRun the tests with npm test.\n</AGENTS.md>"));
        assert!(!text.contains("CLAUDE.md>"));
        assert!(text.contains("Run commands with exec_command"));
        assert!(instructions(&dir, "m", May::Plan).contains("This is Plan mode: don't change any files"));
        assert!(instructions(&dir, "m", May::Read).contains("read only"));
        assert!(instructions(&dir, "m", May::Coordinate).contains("start a thread with start_chat"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
