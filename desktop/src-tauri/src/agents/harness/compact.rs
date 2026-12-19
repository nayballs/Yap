//! **Compacting a harness session** (19 Dec 2026, phase 4c): a long
//! conversation summarised by its own model into a handoff for itself ("a
//! summary for another model taking over", the design's words), and the
//! session started again from that summary. Three ways in, as a Claude Code
//! chat's: by itself at a turn's start once the session is past [`AT`] of the
//! model's window (`harness.rs`), the person's `/compact [instructions]`, and
//! while they're away (`slash::compact_chat_as` — `away.rs` — which hands a
//! harness chat here instead of to Claude Code).
//!
//! - **The conversation as text** ([`transcript`]): what each side said,
//!   each call and the start of its result — never the model's encrypted
//!   reasoning or its call items, which a call with no tools could refuse.
//! - **What it goes on from**: the summary as the first message, the model's
//!   "carry on" after it; where turns started and what it had seen of each
//!   file are forgotten (it reads a file again before writing it whole).

use std::time::Instant;

use serde_json::{json, Value};

use super::session::{self, Saved};
use crate::agents::slash::Compaction;
use crate::agents::store::Agent;

/// The share of the model's window past which a turn compacts first.
pub const AT: f64 = 0.8;
/// The most of one message, or a call's result, the transcript keeps.
const EACH_MAX: usize = 4_000;
/// The summary's opening, as the session's first message.
pub const OPENING: &str = "This chat was compacted. Here is the summary of the conversation so far, which you wrote for yourself to carry on from:";

const ASK: &str = "Write a handoff summary of this coding session for yourself, to carry on from with nothing else: the user's task and what they asked for along the way, the decisions made and why, the files changed or created (with paths), the current state (what works, what doesn't, what was tested), anything still running or waiting, and the next steps. Keep the user's own words where they matter. Be complete but concise: plain text or short lists, no preamble.";

/// **The session as text** for its summary: each message's words, each call
/// and the start of its result, the latest last; at most `room` characters
/// (its oldest parts left out). Pure.
pub fn transcript(messages: &[Value], room: usize) -> String {
    let clip = |s: &str| crate::agents::steps::clip(s.trim(), EACH_MAX);
    let text = |c: &Value| match c {
        Value::String(s) => s.clone(),
        Value::Array(parts) => parts.iter().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    };
    let mut lines: Vec<String> = Vec::new();
    for m in messages {
        match m["role"].as_str().unwrap_or("") {
            "user" => lines.push(format!("User: {}", clip(&text(&m["content"])))),
            "assistant" => {
                let said = text(&m["content"]);
                if !said.trim().is_empty() {
                    lines.push(format!("You: {}", clip(&said)));
                }
                for c in m["tool_calls"].as_array().into_iter().flatten() {
                    lines.push(format!("You called {}({})", c["function"]["name"].as_str().unwrap_or("?"), clip(c["function"]["arguments"].as_str().unwrap_or(""))));
                }
            }
            "tool" => lines.push(format!("Result: {}", clip(&text(&m["content"])))),
            _ => {}
        }
    }
    // The newest first into the room, then back in order.
    let mut kept: Vec<String> = Vec::new();
    let mut used = 0usize;
    for l in lines.into_iter().rev() {
        if used + l.len() > room && !kept.is_empty() {
            kept.push("(Earlier parts of the conversation left out.)".into());
            break;
        }
        used += l.len() + 1;
        kept.push(l);
    }
    kept.reverse();
    kept.join("\n")
}

/// The session a summary starts: its first message and the model's "carry on". Pure.
pub fn from_summary(summary: &str) -> Saved {
    Saved {
        messages: vec![json!({ "role": "user", "content": format!("{OPENING}\n\n{}", summary.trim()) }), json!({ "role": "assistant", "content": "Understood: I'll carry on from that summary." })],
        turns: Vec::new(),
        seen: Default::default(),
    }
}

/// **`saved` summarised and started again** on agent `agent`'s model (at
/// `base_url` with `key`, its window `window`), with the person's own
/// `instructions` for the summary.
pub async fn summarised(agent: &Agent, base_url: &str, key: &str, window: u64, saved: &Saved, instructions: &str) -> Result<(Saved, Compaction), String> {
    if saved.messages.len() < 2 {
        return Err("There's nothing to compact yet.".into());
    }
    let started = Instant::now();
    let before = session::tokens(&saved.messages);
    // (Room for the transcript: most of the window, as characters.)
    let room = if window == 0 { 400_000 } else { ((window as f64) * 0.6 * 4.0) as usize };
    let mut ask = ASK.to_string();
    if !instructions.trim().is_empty() {
        ask.push_str(&format!(" The user asked the summary to: {}", instructions.trim()));
    }
    let messages = json!([
        { "role": "system", "content": "You summarise a coding session for the assistant that will carry it on." },
        { "role": "user", "content": format!("{}\n\n<conversation>\n{}\n</conversation>", ask, transcript(&saved.messages, room)) },
    ]);
    let req = crate::ai::llm::ChatRequest::chat(base_url, key, &agent.model, &agent.provider, 0.2, messages, None, None);
    let answer = crate::privacy::net::within(crate::privacy::net::Feature::Chat, crate::ai::llm::post_whole(&req)).await?;
    let summary = answer["content"].as_str().unwrap_or("").trim().to_string();
    if summary.is_empty() {
        return Err("The model wrote no summary.".into());
    }
    let fresh = from_summary(&summary);
    let after = session::tokens(&fresh.messages);
    Ok((fresh, Compaction { ok: true, before, after, ms: started.elapsed().as_millis() as u64, said: String::new(), summary: summary.chars().take(crate::agents::menu::SUMMARY_MAX).collect() }))
}

/// **Agent `agent`'s session compacted** (`/compact`, or while the person
/// was away): summarised, started again from the summary, saved.
pub async fn compact(agent: &Agent, instructions: &str) -> Result<Compaction, String> {
    let cfg = crate::config::load();
    let (base_url, key) = super::endpoint(&cfg, &agent.provider)?;
    let window = crate::chat::budget::context_window(&cfg, &agent.provider, &agent.model, &base_url).await.0;
    let saved = session::load(&agent.id);
    let (fresh, done) = summarised(agent, &base_url, &key, window, &saved, instructions).await?;
    session::save(&agent.id, &fresh);
    tracing::info!(id = %agent.id, before = done.before, after = done.after, "Harness: its session compacted");
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_session_goes_to_its_summary_as_text() {
        let msgs = vec![
            json!({ "role": "user", "content": "Plant leeks." }),
            json!({ "role": "assistant", "content": "Adding them.", "tool_calls": [{ "id": "c1", "function": { "name": "apply_patch", "arguments": "{\"input\":\"…\"}" } }], "yap_responses": [{ "type": "reasoning", "encrypted_content": "gAAAA-secret" }] }),
            json!({ "role": "tool", "tool_call_id": "c1", "content": "Done: updated notes.md." }),
            json!({ "role": "assistant", "content": "Leeks are in." }),
        ];
        let t = transcript(&msgs, 10_000);
        assert_eq!(t, "User: Plant leeks.\nYou: Adding them.\nYou called apply_patch({\"input\":\"…\"})\nResult: Done: updated notes.md.\nYou: Leeks are in.");
        assert!(!t.contains("gAAAA"), "never the encrypted reasoning");
        // Too long: its newest parts, saying the rest was left out.
        let short = transcript(&msgs, 40);
        assert!(short.starts_with("(Earlier parts") && short.ends_with("You: Leeks are in."), "{short}");
        // What it goes on from.
        let s = from_summary("The leeks are planted.");
        assert_eq!(s.messages.len(), 2);
        assert!(s.messages[0]["content"].as_str().unwrap().starts_with(OPENING));
        assert!(s.turns.is_empty() && s.seen.is_empty());
    }
}
