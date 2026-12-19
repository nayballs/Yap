//! **Yap's own agent harness** (19 Dec 2026, phase 1): a Code chat on a model
//! other than the person's Claude plan, worked by Yap itself — the chat's
//! model calling Yap's workspace tools in a loop, as Claude Code works a Code
//! chat on the plan. The maintainer: "make Yap Code work the same way but I
//! can select a model, speak into it like I can now and I get a voice back."
//! Never another vendor's CLI (a Codex engine filled the person's Codex app
//! with chats and was reverted, #282). The design: the private repo's
//! `docs/yap-code-agent-harness.md`.
//!
//! - **Where**: a Code chat that works directly (`direct.rs`) on the
//!   person's ChatGPT plan, with "Yap's own harness for other models
//!   (preview)" on (Settings → Yap Code, `agents_harness`, off by default).
//!   Its agent's `engine` is [`ENGINE`]; the runner hands its turns here
//!   (`runner::turn`), so the queue, a message while it works (queued by
//!   the page, its next turn), Stop, the report
//!   that posts its final words as the chat's answer and reads them aloud
//!   (`chat/turn/report.rs`) are the ones every Code chat has.
//! - **Phase 1 reads**: `harness/tools.rs` — read, list, find, search the
//!   workspace, keep a plan. No edits or commands yet: the instructions say
//!   so, and it says what it would change.
//! - **Its conversation is Yap's** (`harness/session.rs`): carried on from
//!   turn to turn, the model's reasoning sent back whole.
//! - **No caps**: the loop ends when the model answers with no call, the
//!   person stops it, a call fails, or it's stuck repeating the same call
//!   ([`STUCK`] times).
//! - **What the thread shows**: the same rows as Claude Code's (its steps'
//!   lines from `steps::of_tool`), its words between steps, its plan as the
//!   to-do card, its thinking (the reasoning summary) in the Thinking view,
//!   its tokens and the model's window.
//!
//! The log has ids, counts and outcomes, never the words.

pub mod session;
pub mod tools;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::agents::runner::{self, AgentEvent};
use crate::agents::steps;
use crate::agents::store::{self, Agent, Status};

/// The engine name an agent worked by Yap's own harness carries
/// (`Agent::engine`).
pub const ENGINE: &str = "yap";
/// The same call (name and arguments) this many times in a row: stuck.
pub const STUCK: usize = 4;
/// How often the words being written are sent to the page.
const SAYING_EVERY: Duration = Duration::from_millis(70);
/// How often a model call checks for Stop.
const STOP_CHECK: Duration = Duration::from_millis(200);

/// **Does the harness take a Code chat on `provider`?** The ChatGPT plan,
/// with the preview on. Pure.
pub fn takes(cfg: &crate::config::YapConfig, provider: &str) -> bool {
    cfg.agents_harness && provider == crate::ai::chatgpt::PROVIDER
}

/// **The engine a Code chat's turn goes to now**: [`ENGINE`] when Chat's
/// model is one the harness takes, else "" (the person's Claude Code), with
/// that model's provider and id.
pub fn engine_for(cfg: &crate::config::YapConfig) -> (&'static str, String, String) {
    match crate::chat::turn::resolve_chat_endpoint(cfg) {
        Ok(e) if takes(cfg, &e.3) => (ENGINE, e.3, e.2),
        _ => ("", String::new(), String::new()),
    }
}

/// **Can agent `agent`'s session carry on** (its file there, not swept)?
pub fn resumable(agent: &Agent) -> bool {
    agent.engine == ENGINE && !agent.swept && session::exists(&agent.id)
}

/// **Who works it, as the Yap bar says** ("ChatGPT is working"): the
/// provider's name for a harness agent, "Claude" for Claude Code. Pure.
pub fn who(agent: &Agent) -> &'static str {
    if agent.engine != ENGINE {
        return "Claude";
    }
    match agent.provider.as_str() {
        crate::ai::chatgpt::PROVIDER | "openai" => "ChatGPT",
        "gemini" => "Gemini",
        "groq" => "Groq",
        "openrouter" => "OpenRouter",
        "anthropic" => "Claude",
        _ => "Your model",
    }
}

/// **What Claude Code does that the harness doesn't yet** (Rewind, Fork from
/// here, `/compact`): refused for a chat on it, saying so (`what`: its name).
pub fn not_yet(agent: &Agent, what: &str) -> Result<(), String> {
    if agent.engine == ENGINE {
        return Err(format!("{what} isn't in Yap's own harness yet (it's a preview): it works in Code chats on your Claude plan."));
    }
    Ok(())
}

/// The endpoint a harness agent's calls go to: `(base_url, key)` for its
/// provider, or why there's none.
fn endpoint(cfg: &crate::config::YapConfig, provider: &str) -> Result<(String, String), String> {
    let key = cfg.provider_api_key(provider, "");
    if key.trim().is_empty() {
        return Err(if provider == crate::ai::chatgpt::PROVIDER { "Yap isn't signed in to ChatGPT: sign in in Settings → Language Models → ChatGPT.".into() } else { "There's no key for this chat's model: add one in Settings → Language Models.".into() });
    }
    let base = crate::ai::ai_model::standard_base_url(provider).unwrap_or_default().to_string();
    Ok((base, key))
}

/// What one model call came back as.
enum Called {
    Answer(Value),
    Stopped,
    Failed(String),
}

/// **One model call**, its words streamed to the page as they come; Stop
/// ends it at once.
async fn call(id: &str, n: u32, req: &crate::ai::llm::ChatRequest) -> Called {
    let id_owned = id.to_string();
    let mut written = String::new();
    let mut last_sent = Instant::now() - SAYING_EVERY;
    let mut on = move |d: crate::ai::llm::Delta<'_>| match d {
        crate::ai::llm::Delta::Content(t) => {
            written.push_str(t);
            if last_sent.elapsed() >= SAYING_EVERY {
                last_sent = Instant::now();
                runner::emit_saying(&id_owned, n, &written);
            }
        }
        crate::ai::llm::Delta::Restart => written.clear(),
        _ => {}
    };
    let fut = crate::privacy::net::within(crate::privacy::net::Feature::Chat, crate::ai::llm::post_chat_streamed(req, &mut on));
    tokio::pin!(fut);
    let mut tick = tokio::time::interval(STOP_CHECK);
    loop {
        tokio::select! {
            r = &mut fut => return match r {
                Ok(m) => Called::Answer(m),
                Err(e) => Called::Failed(e),
            },
            _ = tick.tick() => if runner::is_stopping(id) {
                return Called::Stopped;
            },
        }
    }
}

/// What the turn came to.
struct End {
    status: Status,
    /// Its final words (or the words before it stopped).
    text: String,
    error: Option<String>,
}

/// **Agent `id`'s turn `n`** on Yap's own harness (`agent`: as the runner
/// read it; `message`: the person's words, `None` for its first turn's
/// brief).
pub async fn turn(id: &str, n: u32, message: Option<String>, agent: Agent) -> (Status, u32) {
    crate::ai::usage::tallied(turn_in(id, n, message, agent)).await
}

async fn turn_in(id: &str, n: u32, message: Option<String>, agent: Agent) -> (Status, u32) {
    let cfg = crate::config::load();
    let folder = PathBuf::from(&agent.path);
    if !folder.is_dir() {
        return runner::failed_early(id, n, "The chat's workspace isn't there any more.".into(), None);
    }
    let (base_url, api_key) = match endpoint(&cfg, &agent.provider) {
        Ok(e) => e,
        Err(why) => return runner::failed_early(id, n, why, None),
    };
    let phone = super::remote::phone_of_turn(id, n, agent.turn_list.iter().find(|t| t.n == n).and_then(|t| t.message_id.as_deref()));
    // A spoken message waits a moment for more words, as a Claude Code turn's does.
    let spoken = phone.is_none() && crate::chat::turn::asked_by_voice(&agent, n, false, |c, i| crate::chat::chats::get(c).and_then(|c| c.messages.get(i).map(|m| m.voice)));
    if spoken {
        runner::hold_for_more(id).await;
    }
    let starting = runner::harness_starting(id);
    if starting.stopped {
        return finish(id, n, End { status: Status::Stopped, text: String::new(), error: None }, None);
    }
    // Its session so far (a new one for its first turn, or one Yap no longer has).
    let resuming = message.is_some() && resumable(&agent);
    let mut messages = if resuming { session::load(id) } else { Vec::new() };
    let mut first = std::iter::once(runner::opening(&agent, message.as_deref(), false, true)).chain(starting.extra.iter().cloned()).collect::<Vec<_>>().join("\n\n");
    let mut shots = agent.turn_list.iter().find(|t| t.n == n).map(|t| t.shots.clone()).unwrap_or_default();
    for s in starting.extra_shots {
        if !shots.contains(&s) {
            shots.push(s);
        }
    }
    let pictures = if shots.is_empty() {
        Vec::new()
    } else {
        let chat = agent.conversation;
        let sent = tauri::async_runtime::spawn_blocking(move || runner::shots_for(chat, &shots)).await.unwrap_or_default();
        first = sent.after(&first);
        sent.pictures
    };
    messages.push(session::user(&first, &pictures));
    for read in starting.extra_ids {
        emit_at(id, n, |e| AgentEvent { read: Some(read.clone()), ..e });
    }
    let now = store::now_secs();
    let Some(agent) = store::update(id, |j| {
        j.status = Status::Running;
        if j.started_ts == 0 {
            j.started_ts = now;
        }
        j.turns += 1;
        j.plan = false;
        j.plan_allowed = false;
        j.plan_unused = false;
        j.asks = false;
        j.reported = false;
        j.error = None;
        j.problem = None;
        j.step = runner::start_line(true).into();
        let (model, effort) = (j.model.clone(), j.effort.clone());
        let mode = j.mode.clone();
        if let Some(t) = j.turn_mut(n) {
            t.status = Status::Running;
            if t.started_ts == 0 {
                t.started_ts = now;
            }
            t.mode = mode;
            t.model = model;
            t.effort = effort;
            t.error = None;
            t.told_at = None;
        }
    }) else {
        return (Status::Failed, n);
    };
    tracing::info!(id, turn = n, resuming, earlier = messages.len() - 1, provider = %agent.provider, "Harness: started");
    runner::emit(&AgentEvent { step: Some(runner::start_line(true).into()), ..AgentEvent::at(&agent, n) });

    let instructions = {
        let f = folder.clone();
        let model = agent.model.clone();
        tauri::async_runtime::spawn_blocking(move || session::instructions(&f, &model, true)).await.unwrap_or_default()
    };
    let window = crate::chat::budget::context_window(&cfg, &agent.provider, &agent.model, &base_url).await.0;
    let defs = tools::definitions();
    let mut usage = super::usage::TurnUsage { window, ..Default::default() };
    let mut todos: Vec<steps::Todo> = Vec::new();
    let mut said: Vec<String> = Vec::new();
    let mut last_call: Option<(String, String)> = None;
    let mut repeats = 0usize;
    let mut steps_taken = 0usize;
    let end = loop {
        if runner::is_stopping(id) {
            break End { status: Status::Stopped, text: said.join("\n\n"), error: None };
        }
        let mut sent = vec![json!({ "role": "system", "content": instructions })];
        sent.extend(session::fit(&messages, window).iter().cloned());
        let req = crate::ai::llm::ChatRequest::chat(&base_url, &api_key, &agent.model, &agent.provider, 0.2, Value::Array(sent), Some(&defs), None);
        let answer = match call(id, n, &req).await {
            Called::Answer(m) => m,
            Called::Stopped => break End { status: Status::Stopped, text: said.join("\n\n"), error: None },
            Called::Failed(why) => {
                tracing::info!(id, turn = n, steps = steps_taken, "Harness: a model call failed");
                break End { status: Status::Failed, text: said.join("\n\n"), error: Some(why) };
            }
        };
        steps_taken += 1;
        // Its tokens: the last call's prompt is the conversation's fill now.
        if let Some(last) = crate::ai::usage::last_call() {
            let (p, a) = (last.prompt.unwrap_or(0), last.answer.unwrap_or(0));
            usage.input += p;
            usage.output += a;
            usage.context = p + a;
            usage.estimate = last.cost_micros.map_or(0.0, |c| c as f64 / 1_000_000.0);
            emit_live_at(id, n, |e| AgentEvent { usage: Some(usage.clone()), ..e });
        }
        let text = answer["content"].as_str().unwrap_or("").trim().to_string();
        let calls: Vec<Value> = answer["tool_calls"].as_array().cloned().unwrap_or_default();
        if let Some(thought) = answer["reasoning_content"].as_str().map(str::trim).filter(|t| !t.is_empty()) {
            emit_at(id, n, |e| AgentEvent { thought: Some(steps::clip(thought, 12_000)), ..e });
        }
        let mut kept = answer.clone();
        if let Some(o) = kept.as_object_mut() {
            o.remove("reasoning_content");
        }
        messages.push(kept);
        if calls.is_empty() {
            if !text.is_empty() {
                said.push(text);
            }
            break End { status: Status::Done, text: said.last().cloned().unwrap_or_default(), error: None };
        }
        // Words before its calls: a line of its work, as it goes.
        runner::emit_saying(id, n, "");
        if !text.is_empty() {
            emit_at(id, n, |e| AgentEvent { said: Some(text.clone()), ..e });
            said.push(text);
        }
        let mut stuck = false;
        for c in &calls {
            let call_id = c["id"].as_str().unwrap_or("").to_string();
            let name = c["function"]["name"].as_str().unwrap_or("").to_string();
            let raw = c["function"]["arguments"].as_str().unwrap_or("{}").to_string();
            let this = (name.clone(), raw.clone());
            repeats = if last_call.as_ref() == Some(&this) { repeats + 1 } else { 1 };
            last_call = Some(this);
            if repeats >= STUCK {
                stuck = true;
            }
            let result = match serde_json::from_str::<Value>(&raw) {
                Ok(args) if args.is_object() => {
                    let seen = tools::seen(&name, &args, &folder);
                    if let Some(list) = seen.todos.clone() {
                        todos = list.clone();
                        let line = steps::doing_now(&todos).unwrap_or_default();
                        if let Some(agent) = store::touch(id, |j| {
                            if !line.is_empty() {
                                j.step = line.clone();
                            }
                            if let Some(t) = j.turn_mut(n) {
                                t.todos = list.clone();
                            }
                        }) {
                            runner::emit(&AgentEvent { todos: Some(list), now: Some(line).filter(|l| !l.is_empty()), ..AgentEvent::at(&agent, n) });
                        }
                    } else if let Some(agent) = store::touch(id, |j| j.step = seen.step.clone()) {
                        runner::emit(&AgentEvent { step: Some(seen.step.clone()), range: seen.range.clone(), call: Some(call_id.clone()).filter(|c| !c.is_empty()), ..AgentEvent::at(&agent, n) });
                    }
                    let root = folder.clone();
                    let (name, args) = (name.clone(), args.clone());
                    tauri::async_runtime::spawn_blocking(move || tools::run(&root, &name, &args)).await.unwrap_or_else(|_| tools::Out { text: "That tool stopped unexpectedly.".into(), failed: true, ..Default::default() })
                }
                _ => tools::Out { text: "Those arguments weren't a JSON object: call the tool again with valid JSON.".into(), failed: true, ..Default::default() },
            };
            if result.failed {
                tracing::debug!(id, turn = n, tool = %name, "Harness: a tool call came back failed");
            }
            messages.push(json!({ "role": "tool", "tool_call_id": call_id, "content": result.text }));
        }
        if let Some(line) = steps::doing_now(&todos) {
            if let Some(agent) = store::touch(id, |j| j.step = line.clone()) {
                runner::emit(&AgentEvent { now: Some(line), ..AgentEvent::at(&agent, n) });
            }
        }
        // Saved as it goes: a crash or a quit mid-turn keeps what was done.
        session::save(id, &messages);
        if stuck {
            tracing::info!(id, turn = n, steps = steps_taken, "Harness: the same call again and again; stopped as stuck");
            break End { status: Status::Failed, text: said.join("\n\n"), error: Some("It kept making the same call without getting anywhere, so Yap stopped it.".into()) };
        }
    };
    session::save(id, &messages);
    tracing::info!(id, turn = n, steps = steps_taken, status = end.status.word(), "Harness: ended");
    finish(id, n, end, Some(usage))
}

fn emit_at(id: &str, n: u32, with: impl FnOnce(AgentEvent) -> AgentEvent) {
    if let Some(agent) = store::get(id) {
        runner::emit(&with(AgentEvent::at(&agent, n)));
    }
}

fn emit_live_at(id: &str, n: u32, with: impl FnOnce(AgentEvent) -> AgentEvent) {
    if let Some(agent) = store::get(id) {
        runner::emit_live(&with(AgentEvent::at(&agent, n)));
    }
}

/// **The turn's end**, saved and said as a Claude Code turn's is
/// (`runner::Follow::finish`): its words whole (`words.rs`), a to-do still
/// in progress stopped, its tokens.
fn finish(id: &str, n: u32, end: End, usage: Option<super::usage::TurnUsage>) -> (Status, u32) {
    let End { status, text, error } = end;
    let now = store::now_secs();
    let kept = (!text.is_empty()).then(|| super::words::keep(id, n, &text));
    let mut stopped_todos = None;
    runner::emit_saying(id, n, "");
    let agent = store::update(id, |j| {
        j.status = status;
        j.ended_ts = now;
        if let Some(k) = &kept {
            j.text = k.text.clone();
        }
        j.error = error.clone();
        j.plan = false;
        j.plan_allowed = false;
        j.asks = false;
        j.step.clear();
        if let Some(t) = j.turn_mut(n) {
            t.status = status;
            t.ended_ts = now;
            if let Some(k) = &kept {
                t.text = k.text.clone();
                t.words = k.chars;
                t.words_cut = k.cut;
            }
            t.error = error.clone();
            if usage.is_some() {
                t.usage.clone_from(&usage);
            }
            if t.todos.iter().any(|x| x.status == "in_progress") {
                let left: Vec<steps::Todo> = t.todos.iter().map(|x| if x.status == "in_progress" { steps::Todo { status: steps::TODO_STOPPED.to_string(), ..x.clone() } } else { x.clone() }).collect();
                t.todos = left.clone();
                stopped_todos = Some(left);
            }
        }
    });
    if let Some(agent) = agent {
        let note = agent.turn_list.iter().find(|t| t.n == n);
        let said = note.map(|t| t.text.clone()).unwrap_or_default();
        runner::emit(&AgentEvent { text: Some(said).filter(|t| !t.is_empty()).or(error), usage, todos: stopped_todos, ..AgentEvent::at(&agent, n) });
    }
    (status, n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_harness_takes_the_chatgpt_plan_only_with_its_preview_on() {
        let mut cfg = crate::config::YapConfig::default();
        assert!(!takes(&cfg, "chatgpt"), "off by default");
        cfg.agents_harness = true;
        assert!(takes(&cfg, "chatgpt"));
        assert!(!takes(&cfg, crate::ai::claude_plan::PROVIDER), "the Claude plan stays on Claude Code");
        assert!(!takes(&cfg, "openai"), "API keys: a later phase");
    }

    #[test]
    fn the_bar_names_who_works_a_chat() {
        let claude = Agent::default();
        assert_eq!(who(&claude), "Claude");
        let gpt = Agent { engine: ENGINE.into(), provider: "chatgpt".into(), ..Default::default() };
        assert_eq!(who(&gpt), "ChatGPT");
        // A harness agent from before its provider was kept: its model's name, never "Claude".
        assert_eq!(who(&Agent { engine: ENGINE.into(), ..Default::default() }), "Your model");
    }
}
