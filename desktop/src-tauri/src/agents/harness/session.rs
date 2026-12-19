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

use std::path::{Path, PathBuf};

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

/// **The session's messages so far** (none: a new session).
pub fn load(id: &str) -> Vec<Value> {
    let Some(p) = path(id) else { return Vec::new() };
    let Ok(text) = std::fs::read_to_string(&p) else { return Vec::new() };
    match serde_json::from_str::<Value>(&text) {
        Ok(Value::Object(o)) => o.get("messages").and_then(Value::as_array).cloned().unwrap_or_default(),
        _ => {
            tracing::info!(id, "Harness: its session file couldn't be read; a new session");
            Vec::new()
        }
    }
}

/// **Save the session's messages** (pictures left out: [`saved`]).
pub fn save(id: &str, messages: &[Value]) {
    let Some(p) = path(id) else { return };
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let kept: Vec<Value> = messages.iter().map(saved).collect();
    if let Err(e) = SAVER.write_json(&p, &json!({ "version": 1, "messages": kept }), false) {
        tracing::info!(id, "Harness: its session couldn't be saved ({})", e.reason.words());
        SAVER.nothing_to_save();
    }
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

/// **The harness's instructions** for a Code chat in `folder` on `model`:
/// what it is and how it works (Yap's words), then the workspace's own
/// notes for its tools. Blocking (reads the notes).
pub fn instructions(folder: &Path, model: &str, read_only: bool) -> String {
    let place = folder.display();
    let mut out = format!(
        "You are the coding agent in a Code chat in Yap, a desktop app on the user's Windows PC: their own model ({model}) working in their project folder, {place}. \
The user talks to you in the chat, by typing or by voice, and may hear your final answer read aloud.\n\n\
How to work:\n\
- Look at the actual files before you answer: list the folder, find files, search and read them. Never guess what a file says.\n\
- Paths are relative to the project folder. When you name a place in the code, write it as path:line (src/app.ts:42) so the user can open it.\n\
- For a task of several steps, keep a short plan with update_plan as you go.\n\
- Between steps, say in a sentence what you're doing when it helps the user follow; finish with your answer, plainly.\n"
    );
    if read_only {
        out.push_str("- This is a preview of Yap's own harness: you can read, list and search the project's files and keep a plan, but you can't change files or run commands yet. If the task needs a change, say exactly what you'd change (the file and the edit) and that this preview can't make it yet.\n");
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
        let text = instructions(&dir, "gpt-6.3-astra", true);
        assert!(text.contains("their own model (gpt-6.3-astra)"));
        assert!(text.contains("<AGENTS.md>\nRun the tests with npm test.\n</AGENTS.md>"));
        assert!(!text.contains("CLAUDE.md>"));
        assert!(text.contains("can't change files or run commands yet"));
        assert!(!instructions(&dir, "m", false).contains("can't change files"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
