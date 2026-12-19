//! **The harness's helpers** (19 Dec 2026, phase 4b): `spawn_helper` hands
//! part of a turn's work to another loop of the same model with a fresh
//! context of its own — Claude Code's subagents, Codex's `spawn_agent` —
//! which reads, lists and searches the workspace and runs commands that only
//! look, then reports back; its report is the call's result. Several in one
//! step work at once (`harness.rs` runs them together). **Read only**: a
//! helper changes nothing, so two at once never step on each other's files.
//!
//! - **Shown as Claude Code's helpers are** (the crew, `core/agents.js`
//!   `helpersOf`): the call's step "Handing part of it to a helper ·
//!   <description>", the helper's own steps `under` it (its row's), and its
//!   end — "back" or "failed" with its report — on the call.
//! - **No caps**, as the turn's own loop: it ends when the helper answers
//!   with no call, the turn is stopped, a call fails, or it's stuck on the
//!   same call ([`super::STUCK`] times).
//! - Its words never stream to the chat (only the turn's own do); its
//!   tokens count in the turn's.

use std::path::Path;

use serde_json::{json, Value};

use super::{exec, rules, tools, Called};
use crate::agents::runner::{self, AgentEvent};
use crate::agents::steps;
use crate::agents::store::{self, Agent};

/// The tool's name.
pub const NAME: &str = "spawn_helper";
/// The most of a helper's report the turn's model gets.
pub const REPORT_MAX: usize = 20_000;
/// The most of it the panel keeps (`runner`'s own for a Claude Code helper).
const PANEL_REPORT: usize = 3_999;
/// The tools a helper has: the reads, and commands (looks only).
const HELPER_TOOLS: &[&str] = &["read_file", "list_dir", "glob", "grep", "exec_command"];

/// The tool's definition.
pub fn definition() -> Value {
    json!({
        "type": "function",
        "function": {
            "name": NAME,
            "description": "Hand part of the task to a helper: another instance of you with a fresh context of its own, which reads, lists and searches the workspace and runs commands that only look, then reports back. Use it for a broad search, or for reading many files, without filling your own context; several spawn_helper calls in one step work at the same time. A helper can't change anything. Give it a brief that stands on its own: what to find out, where to look, and what to report.",
            "parameters": {
                "type": "object",
                "properties": {
                    "description": { "type": "string", "description": "A few words for the user: what it looks into (\"Find the watering code\")." },
                    "brief": { "type": "string", "description": "Everything the helper needs: it sees nothing of this conversation." }
                },
                "required": ["description", "brief"],
                "additionalProperties": false
            }
        }
    })
}

/// Where a turn's helpers work: its agent, turn, workspace and model.
pub struct Ctx<'a> {
    pub agent: &'a Agent,
    pub n: u32,
    pub folder: &'a Path,
    pub base_url: &'a str,
    pub api_key: &'a str,
    pub window: u64,
}

fn emit_at(id: &str, n: u32, with: impl FnOnce(AgentEvent) -> AgentEvent) {
    if let Some(agent) = store::get(id) {
        runner::emit(&with(AgentEvent::at(&agent, n)));
    }
}

/// What a helper is told.
fn instructions(folder: &Path, model: &str) -> String {
    format!(
        "You're a helper in a Code chat in Yap, a desktop app: the model {model}, working for another instance of you on part of its task, in the project folder {}. You see only the brief below, never the conversation.\n\
- Look at the actual files: list, find, search and read them; run only commands that look (list, read, search, git status, git log). You can't change anything.\n\
- Paths are relative to the project folder; name places in the code as path:line.\n\
- Finish with your report: what you found, plainly and concisely (well under 1,500 words), with the paths and lines that matter, and anything you couldn't find. Your report is all the other instance gets.\n",
        folder.display()
    )
}

/// **One helper**, from its brief to its report (the call `call`'s result).
pub async fn run(c: &Ctx<'_>, call: &str, description: &str, brief: &str) -> tools::Out {
    let id = c.agent.id.as_str();
    let line = steps::of_tool("Task", &json!({ "description": description, "prompt": brief }), c.folder).step;
    if let Some(agent) = store::touch(id, |j| j.step = line.clone()) {
        runner::emit(&AgentEvent { step: Some(line), call: Some(call.to_string()), ..AgentEvent::at(&agent, c.n) });
    }
    if brief.trim().is_empty() {
        return back(c, call, Err("The helper needs a brief: what to find out, where to look, what to report.".into()));
    }
    tracing::info!(id, turn = c.n, "Harness: a helper starts");
    let defs: Vec<Value> = tools::definitions(tools::Edits::None).as_array().into_iter().flatten().filter(|t| t["function"]["name"].as_str().is_some_and(|n| HELPER_TOOLS.contains(&n))).cloned().collect();
    let defs = Value::Array(defs);
    let mut messages = vec![json!({ "role": "system", "content": instructions(c.folder, &c.agent.model) }), json!({ "role": "user", "content": brief })];
    let mut last: Option<(String, String)> = None;
    let mut repeats = 0usize;
    let report: Result<String, String> = loop {
        if runner::is_stopping(id) {
            break Err("Stopped by the user.".into());
        }
        let sent: Vec<Value> = std::iter::once(messages[0].clone()).chain(super::session::fit(&messages[1..], c.window).iter().cloned()).collect();
        let req = crate::ai::llm::ChatRequest::chat(c.base_url, c.api_key, &c.agent.model, &c.agent.provider, 0.2, Value::Array(sent), Some(&defs), None);
        let answer = match super::call(id, c.n, &req, false).await {
            Called::Answer(m) => m,
            Called::Stopped => break Err("Stopped by the user.".into()),
            Called::Failed(why) => break Err(why),
        };
        let text = answer["content"].as_str().unwrap_or("").trim().to_string();
        let calls: Vec<Value> = answer["tool_calls"].as_array().cloned().unwrap_or_default();
        let mut kept = answer.clone();
        if let Some(o) = kept.as_object_mut() {
            o.remove("reasoning_content");
        }
        messages.push(kept);
        if calls.is_empty() {
            break if text.is_empty() { Err("The helper came back with nothing to say.".into()) } else { Ok(text) };
        }
        let mut stuck = false;
        for tc in &calls {
            let cid = tc["id"].as_str().unwrap_or("").to_string();
            let name = tc["function"]["name"].as_str().unwrap_or("").to_string();
            let raw = tc["function"]["arguments"].as_str().unwrap_or("{}").to_string();
            let this = (name.clone(), raw.clone());
            repeats = if last.as_ref() == Some(&this) { repeats + 1 } else { 1 };
            last = Some(this);
            stuck |= repeats >= super::STUCK;
            // (Its steps' calls named under the helper's own: a model's ids may repeat across loops.)
            let shown = format!("{call}/{cid}");
            let result = match serde_json::from_str::<Value>(&raw) {
                Ok(args) if args.is_object() && name == "exec_command" => look(c, call, &shown, &args).await,
                Ok(args) if args.is_object() && HELPER_TOOLS.contains(&name.as_str()) => {
                    let seen = tools::seen(&name, &args, c.folder);
                    emit_at(id, c.n, |e| AgentEvent { step: Some(seen.step.clone()), range: seen.range.clone(), call: Some(shown.clone()), under: Some(call.to_string()), ..e });
                    let (root, n2, a) = (c.folder.to_path_buf(), name.clone(), args.clone());
                    tauri::async_runtime::spawn_blocking(move || tools::run(&root, &n2, &a)).await.unwrap_or_else(|_| tools::Out { text: "That tool stopped unexpectedly.".into(), failed: true, ..Default::default() })
                }
                Ok(_) => tools::Out { text: format!("A helper has only {}.", HELPER_TOOLS.join(", ")), failed: true, ..Default::default() },
                Err(_) => tools::Out { text: "Those arguments weren't a JSON object: call the tool again with valid JSON.".into(), failed: true, ..Default::default() },
            };
            messages.push(json!({ "role": "tool", "tool_call_id": cid, "content": result.text }));
        }
        if stuck {
            break Err("It kept making the same call without getting anywhere, so Yap stopped it.".into());
        }
    };
    back(c, call, report)
}

/// A command a helper runs: only one that looks (`rules.rs`), its row under the helper's.
async fn look(c: &Ctx<'_>, helper: &str, shown: &str, args: &Value) -> tools::Out {
    let id = c.agent.id.as_str();
    let cmd = args.get("cmd").or_else(|| args.get("command")).and_then(Value::as_str).unwrap_or("").trim().to_string();
    if cmd.is_empty() {
        return tools::Out { text: "Give the command line in cmd.".into(), failed: true, ..Default::default() };
    }
    if rules::classify(&cmd) != rules::Class::Look {
        return tools::Out { text: "A helper runs only commands that look (list, read, search, git status, git log): it changes nothing.".into(), failed: true, ..Default::default() };
    }
    let about = args.get("description").and_then(Value::as_str).unwrap_or("").to_string();
    let seen = steps::of_tool("Bash", &json!({ "command": cmd, "description": about }), c.folder);
    emit_at(id, c.n, |e| AgentEvent { step: Some(seen.step.clone()), command: seen.command.clone(), about: seen.about.clone(), done: seen.done.clone(), call: Some(shown.to_string()), under: Some(helper.to_string()), ..e });
    let session = match exec::start(id, shown, c.folder, &cmd, exec::shell_of(args.get("shell").and_then(Value::as_str))).await {
        Ok(s) => s,
        Err(why) => return tools::Out { text: why, failed: true, ..Default::default() },
    };
    let owner = id.to_string();
    let waited = exec::wait(&session, exec::WAIT_DEFAULT, move || runner::is_stopping(&owner)).await;
    if let Some(out) = crate::agents::output::of(&session.whole(), session.over() && session.code().is_some_and(|code| code != 0)) {
        emit_at(id, c.n, |e| AgentEvent { output: Some(out), call: Some(shown.to_string()), ..e });
    }
    tools::Out { text: exec::report(&session, &waited), ..Default::default() }
}

/// **A helper's end**: its call says it's back (or failed) with its report,
/// so its row stops working; the report goes to the turn's model.
fn back(c: &Ctx<'_>, call: &str, report: Result<String, String>) -> tools::Out {
    let (failed, words) = match &report {
        Ok(r) => (false, r.clone()),
        Err(why) => (true, why.clone()),
    };
    tracing::info!(id = %c.agent.id, turn = c.n, ok = !failed, chars = words.chars().count(), "Harness: a helper is back");
    let panel = steps::clip(&words, PANEL_REPORT);
    emit_at(&c.agent.id, c.n, |e| AgentEvent { call: Some(call.to_string()), helper: Some(if failed { "failed" } else { "back" }.to_string()), report: Some(panel).filter(|r| !r.is_empty()), ..e });
    let text = if failed { format!("The helper didn't finish: {words}") } else { format!("The helper's report:\n{}", steps::clip(&words, REPORT_MAX)) };
    tools::Out { text, failed, ..Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_helper_reads_and_looks_only() {
        let d = definition();
        assert_eq!(d["function"]["name"], NAME);
        assert_eq!(d["function"]["parameters"]["required"], json!(["description", "brief"]));
        assert!(!HELPER_TOOLS.iter().any(|t| tools::EDIT_TOOLS.contains(t)), "no edit tools");
        let told = instructions(Path::new("garden"), "gpt-6.1-sol");
        assert!(told.contains("You can't change anything") && told.contains("never the conversation"));
    }
}
