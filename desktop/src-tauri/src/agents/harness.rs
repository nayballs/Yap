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
//!   workspace, keep a plan.
//! - **Phase 2 edits** ([`edit`]): `apply_patch` for GPT models
//!   (`harness/patch.rs`, the format they're trained on), `write_file`;
//!   worked out whole first, asked on a card in a Manual turn, then written
//!   (`harness/write.rs`), each file kept first (`harness/snap.rs`: Rewind
//!   puts it back). Each change is the thread's step with its diff, the
//!   turn's "Edited N files". Plan mode and a read-only turn have no edit
//!   tools.
//! - **Phase 4, Yap's own tools** ([`yap_tool`]): the ones a Claude Code
//!   chat's own session gets over Yap's MCP endpoint — the browser beside
//!   the chat, the screen look, visuals, the dev servers, Yap's reads, the
//!   other Code chats, a question, the next-step box, chapters — listed and
//!   called in-process by the same run spec (`claude_live::RunHandle::
//!   harness_tools` / `call_tool`: the same checks, cards and turn), what
//!   they show forwarded to the chat as Claude Code's is (`runner::
//!   shown_beside`), kept for the answer. After outside content (a page,
//!   the screen, another chat's words) a command asks in every Mode but
//!   Bypass. Computer use stays Claude's.
//! - **Phase 4c, compaction and carry-on** (`harness/compact.rs`,
//!   `carry_on.rs`): past 80% of the model's window a turn first summarises
//!   the conversation before it and starts again from the summary; `/compact`
//!   and compaction while away do the same. At the ChatGPT plan's usage limit
//!   (its error gives no reset time) it's tried again every 30 minutes, up to
//!   8 hours ([`limit_gone`] checks with a tiny call first, so a try still
//!   over the limit leaves nothing in the chat).
//! - **Phase 4b, helpers** (`harness/helpers.rs`): `spawn_helper` hands part
//!   of the work to another loop of the same model with a fresh context,
//!   read only (reads and commands that look), its report the call's result;
//!   the helpers a step asks for work at once; shown as Claude Code's
//!   helpers are (the crew: its steps `under` its call, "back" with its
//!   report).
//! - **Phase 3 commands** ([`command`]): `exec_command` and its background
//!   sessions (`harness/exec.rs`), each line sorted and decided by the Mode
//!   (`harness/rules.rs`: runs, asks on the card, or refused), shown as
//!   Claude Code's command rows with their output; what they changed in the
//!   workspace found as Claude Code's are (`changes.rs`) and listed "By a
//!   command". Every session still running is killed on Stop and at the
//!   turn's end.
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

pub mod compact;
pub mod exec;
pub mod helpers;
pub mod patch;
pub mod rules;
pub mod session;
pub mod snap;
pub mod tools;
pub mod write;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::agents::modes::Mode;
use crate::agents::runner::{self, AgentEvent};
use crate::agents::steps;
use crate::agents::store::{self, Agent, Status};
use crate::integrations::claude_live;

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

/// **The engine Code chat `conversation`'s turn goes to now**: its own
/// ([`super::linked::engine_of`], a side chat started on the other engine
/// than Chat's model), else [`engine_for`]'s. Its own on ChatGPT with the
/// harness off or signed out: why it can't go.
pub fn engine_for_chat(cfg: &crate::config::YapConfig, conversation: u64) -> Result<(&'static str, String, String), String> {
    let Some(own) = super::linked::engine_of(conversation) else { return Ok(engine_for(cfg)) };
    if own.family() == super::linked::CHATGPT {
        if !takes(cfg, &own.provider) {
            return Err("This chat works on ChatGPT, which needs \"Yap's own harness for other models (preview)\" on in Settings → Yap Code. Pick a model in its chip to give it to Chat's model instead.".into());
        }
        return Ok((ENGINE, own.provider, own.model));
    }
    Ok(("", String::new(), String::new()))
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

/// **What Claude Code does that the harness doesn't yet** (Fork from
/// here, `/compact`; Rewind since phase 2): refused for a chat on it, saying so (`what`: its name).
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
/// (`say`: its words stream to the chat as the turn's answer is written — never a helper's.)
async fn call(id: &str, n: u32, req: &crate::ai::llm::ChatRequest, say: bool) -> Called {
    let id_owned = id.to_string();
    let mut written = String::new();
    let mut last_sent = Instant::now() - SAYING_EVERY;
    let mut on = move |d: crate::ai::llm::Delta<'_>| match d {
        crate::ai::llm::Delta::Content(t) => {
            written.push_str(t);
            if say && last_sent.elapsed() >= SAYING_EVERY {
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
        return finish(id, n, End { status: Status::Stopped, text: String::new(), error: None }, None, false);
    }
    // **What it may do**: the chat's Mode (a phone's turn at most Auto), and a read-only turn's reads only.
    let mode = crate::agents::modes::or_auto(&agent.mode);
    let mode = if phone.is_some() && mode > super::remote::PHONE_MAX { super::remote::phone_mode(mode) } else { mode };
    let read_only = agent.turn_list.iter().find(|t| t.n == n).is_some_and(|t| t.read_only);
    let direct = agent.turn_list.iter().find(|t| t.n == n).is_some_and(|t| t.direct);
    let may = if read_only && direct {
        session::May::Coordinate
    } else if read_only {
        session::May::Read
    } else if mode == Mode::Plan {
        session::May::Plan
    } else {
        session::May::Edit
    };
    let edits = if may == session::May::Edit { tools::Edits::for_provider(&agent.provider) } else { tools::Edits::None };
    // Its session so far (a new one for its first turn, or one Yap no longer has).
    let resuming = message.is_some() && resumable(&agent);
    let mut saved = if resuming { session::load(id) } else { session::Saved::default() };
    saved.begin(n);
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
    saved.messages.push(session::user(&first, &pictures));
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
        j.mode = mode.as_str().to_string();
        let (model, effort) = (j.model.clone(), j.effort.clone());
        if let Some(t) = j.turn_mut(n) {
            t.status = Status::Running;
            if t.started_ts == 0 {
                t.started_ts = now;
            }
            t.mode = mode.as_str().to_string();
            t.model = model;
            t.effort = effort;
            t.error = None;
            t.told_at = None;
        }
    }) else {
        return (Status::Failed, n);
    };
    tracing::info!(id, turn = n, resuming, earlier = saved.messages.len() - 1, provider = %agent.provider, mode = mode.as_str(), read_only, "Harness: started");
    runner::emit(&AgentEvent { step: Some(runner::start_line(true).into()), ..AgentEvent::at(&agent, n) });

    let instructions = {
        let f = folder.clone();
        let model = agent.model.clone();
        tauri::async_runtime::spawn_blocking(move || session::instructions(&f, &model, may)).await.unwrap_or_default()
    };
    let window = crate::chat::budget::context_window(&cfg, &agent.provider, &agent.model, &base_url).await.0;
    // **Compacted first** (phase 4c): past `compact::AT` of the model's window, the conversation before this turn
    // summarised by its own model and started again from the summary (this turn's message after it).
    if resuming && window > 0 {
        let at = saved.turns.iter().find(|t| t.n == n).map_or(saved.messages.len(), |t| t.at).min(saved.messages.len());
        if session::tokens(&saved.messages[..at]) as f64 > window as f64 * compact::AT {
            let line = "Compacting the conversation".to_string();
            if let Some(a) = store::touch(id, |j| j.step = line.clone()) {
                runner::emit(&AgentEvent { step: Some(line), ..AgentEvent::at(&a, n) });
            }
            let earlier = session::Saved { messages: saved.messages[..at].to_vec(), ..Default::default() };
            match compact::summarised(&agent, &base_url, &api_key, window, &earlier, "").await {
                Ok((mut fresh, done)) => {
                    let current = saved.messages[at..].to_vec();
                    fresh.begin(n);
                    fresh.messages.extend(current);
                    saved = fresh;
                    session::save(id, &saved);
                    tracing::info!(id, turn = n, before = done.before, after = done.after, "Harness: compacted before its turn");
                }
                Err(why) => tracing::info!(id, turn = n, "Harness: couldn't compact ({why}); its oldest turns are left out of what's sent instead"),
            }
        }
    }
    let mut defs = tools::definitions(edits);
    // Helpers (phase 4b), read only: in every turn.
    if let Value::Array(list) = &mut defs {
        list.push(helpers::definition());
    }
    // **Yap's own tools** (phase 4): the run a Claude Code chat's own session has, by the same spec — its tools,
    // its cards, its browser turn.
    let run = match claude_live::register_run(run_spec(&cfg, &agent, &folder, mode, phone.is_some())) {
        Ok(r) => Some(Arc::new(r)),
        Err(why) => {
            tracing::info!(id, turn = n, "Harness: Yap's own tools aren't there this turn ({why})");
            None
        }
    };
    let mut beside = run.as_ref().map(|r| {
        let spec = run_spec(&cfg, &agent, &folder, mode, phone.is_some());
        let visuals = phone.is_none() && agent.conversation.is_some();
        let ctx = claude_live::turn::Context { cards: spec.cards, ..runner::beside_context(&agent, n, spec.eyes, crate::agents::modes::unattended(mode), visuals) };
        let web = runner::beside_web_for(&cfg, &agent.provider, &base_url, &agent, &ctx);
        r.begin_turn(ctx, web)
    });
    // What its calls show (a page beside the chat, a card in the thread), to the chat as they come.
    let (done_tx, done_rx) = tokio::sync::oneshot::channel::<()>();
    let forwarder = beside.as_mut().map(|t| {
        let events = std::mem::replace(&mut t.events, tokio::sync::mpsc::unbounded_channel().1);
        tauri::async_runtime::spawn(forward_shown(agent.clone(), n, events, done_rx))
    });
    let (yap_defs, yap_told) = run.as_ref().map(|r| r.harness_tools()).unwrap_or_default();
    let yap_names: Vec<String> = yap_defs.iter().filter_map(|t| t["name"].as_str().map(str::to_string)).filter(|n| !tool_taken(n)).collect();
    if let Value::Array(list) = &mut defs {
        list.extend(yap_defs.iter().filter(|t| t["name"].as_str().is_some_and(|n| yap_names.iter().any(|y| y == n))).map(function_of));
    }
    let instructions = if yap_told.is_empty() { instructions } else { format!("{instructions}\n{yap_told}\n") };
    let mut editing = Editing { id, n, folder: &folder, agent: &agent, mode, edits, read_only, asker: run.clone(), diff_used: 0, edited: false, edited_files: Vec::new(), before: None, scanned: false, ran: 0, outside: false };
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
        sent.extend(session::fit(&saved.messages, window).iter().cloned());
        let req = crate::ai::llm::ChatRequest::chat(&base_url, &api_key, &agent.model, &agent.provider, 0.2, Value::Array(sent), Some(&defs), None);
        let answer = match call(id, n, &req, true).await {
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
        saved.messages.push(kept);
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
        let mut step_pictures: Vec<(String, Vec<crate::ai::claude_code::session::Image>)> = Vec::new();
        // **The helpers this step asks for work at once** (read only: nothing they do can clash), before its other
        // calls; each one's report is its call's result.
        let asked_helpers: Vec<(String, Value)> = calls
            .iter()
            .filter(|c| c["function"]["name"] == helpers::NAME)
            .filter_map(|c| Some((c["id"].as_str().unwrap_or("").to_string(), serde_json::from_str::<Value>(c["function"]["arguments"].as_str().unwrap_or("{}")).ok().filter(Value::is_object)?)))
            .collect();
        let mut helped: std::collections::HashMap<String, tools::Out> = std::collections::HashMap::new();
        if !asked_helpers.is_empty() {
            let hctx = helpers::Ctx { agent: &agent, n, folder: &folder, base_url: &base_url, api_key: &api_key, window };
            let s = |a: &Value, k: &str| a.get(k).and_then(Value::as_str).unwrap_or("").to_string();
            let outs = futures_util::future::join_all(asked_helpers.iter().map(|(cid, a)| {
                let (desc, brief) = (s(a, "description"), s(a, "brief"));
                let hctx = &hctx;
                async move { helpers::run(hctx, cid, &desc, &brief).await }
            }))
            .await;
            for ((cid, _), out) in asked_helpers.iter().zip(outs) {
                helped.insert(cid.clone(), out);
            }
        }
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
                // A helper: it worked above, with the step's others; its report.
                Ok(args) if args.is_object() && name == helpers::NAME => helped.remove(&call_id).unwrap_or_else(|| refused("That helper didn't run.")),
                // An edit: worked out, asked (a Manual turn), written, shown.
                Ok(args) if args.is_object() && tools::EDIT_TOOLS.contains(&name.as_str()) => edit(&mut editing, &mut saved.seen, &name, &args, &call_id).await,
                // A command: decided by the Mode, run (or asked, or refused), shown with its output.
                Ok(args) if args.is_object() && tools::COMMAND_TOOLS.contains(&name.as_str()) => command(&mut editing, &name, &args, &call_id).await,
                // One of Yap's own tools: called as a Claude Code session's call is, its row Claude Code's.
                Ok(args) if args.is_object() && yap_names.contains(&name) => match &run {
                    Some(r) => yap_tool(&mut editing, r, &name, &args, &call_id).await,
                    None => refused("Yap's own tools aren't there this turn."),
                },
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
            // (A file read: what the model saw of it, for the stale-edit guard.)
            if let Some((rel, h)) = &result.seen {
                saved.seen.insert(rel.clone(), h.clone());
            }
            saved.messages.push(json!({ "role": "tool", "tool_call_id": call_id, "content": result.text }));
            if !result.pictures.is_empty() {
                step_pictures.push((name.clone(), result.pictures));
            }
        }
        // Pictures the step's tools came back with (a page, the screen): after all its results, as the person's
        // message the model sees them in (the file keeps their words only).
        if !step_pictures.is_empty() {
            let names: Vec<String> = step_pictures.iter().map(|(n, _)| n.clone()).collect();
            let all: Vec<crate::ai::claude_code::session::Image> = step_pictures.into_iter().flat_map(|(_, p)| p).collect();
            saved.messages.push(session::user(&format!("(The pictures {} came back with.)", names.join(", ")), &all));
        }
        if let Some(line) = steps::doing_now(&todos) {
            if let Some(agent) = store::touch(id, |j| j.step = line.clone()) {
                runner::emit(&AgentEvent { now: Some(line), ..AgentEvent::at(&agent, n) });
            }
        }
        // Saved as it goes: a crash or a quit mid-turn keeps what was done.
        session::save(id, &saved);
        if stuck {
            tracing::info!(id, turn = n, steps = steps_taken, "Harness: the same call again and again; stopped as stuck");
            break End { status: Status::Failed, text: said.join("\n\n"), error: Some("It kept making the same call without getting anywhere, so Yap stopped it.".into()) };
        }
    };
    session::save(id, &saved);
    // **Its commands' end**: those still running stopped; what they changed in the workspace found and listed.
    commands_end(&mut editing).await;
    // **What its calls showed**: the rest passed on, then kept for its answer (as a Claude Code turn's), its browser side over.
    let _ = done_tx.send(());
    if let Some(f) = forwarder {
        let carded = f.await.unwrap_or_default();
        if let Some(t) = beside.take() {
            runner::keep_beside(id, n, t.shown(), carded);
        }
        runner::shown_ended(&agent, n);
    }
    tracing::info!(id, turn = n, steps = steps_taken, status = end.status.word(), edited = editing.edited, commands = editing.ran, outside = editing.outside, "Harness: ended");
    // A Plan turn done: its plan waits for the person's go-ahead (as a Claude Code chat's), unless it changed files.
    let plan = mode == Mode::Plan && end.status == Status::Done && !read_only && !editing.edited;
    // (Its run unregistered: a card still waiting lapses.)
    drop(editing);
    drop(run);
    // **At the plan's usage limit** (phase 4c): tried again every `carry_on::RETRY_SECS` while it lasts (the
    // ChatGPT plan's error says no reset time); over with no limit, the tries start again from nothing.
    let limited = end.status == Status::Failed && end.error.as_deref().is_some_and(plan_limit);
    let why = end.error.clone().unwrap_or_default();
    let ended = finish(id, n, end, Some(usage), plan);
    if limited {
        let at = i64::try_from(store::now_secs()).unwrap_or(i64::MAX) + super::carry_on::RETRY_SECS;
        store::touch(id, |j| j.problem = Some(store::ProblemNote { kind: "rateLimited".into(), message: why.clone(), resets_at: Some(at) }));
        super::carry_on::on_limit(id, at);
    } else if ended.0 == Status::Done {
        super::carry_on::went_on(id);
    }
    ended
}

/// **The plan's usage limit** in a call's error (the ChatGPT plan's own words, `responses::usage_limit`). Pure.
pub fn plan_limit(why: &str) -> bool {
    why.contains(&crate::ai::llm::responses::usage_limit()) || why.contains("plan's usage limit")
}

/// **Has agent `agent`'s plan limit gone?** (`carry_on.rs`, before carrying a harness chat on): a tiny call on its
/// model — over the limit still (or failing), `false`, and nothing reaches the chat. Blocking.
pub fn limit_gone(agent: &Agent) -> bool {
    let cfg = crate::config::load();
    let Ok((base_url, key)) = endpoint(&cfg, &agent.provider) else { return false };
    let req = crate::ai::llm::ChatRequest::chat(&base_url, &key, &agent.model, &agent.provider, 0.2, json!([{ "role": "user", "content": "Reply with the word OK." }]), None, None);
    match tauri::async_runtime::block_on(crate::privacy::net::within(crate::privacy::net::Feature::Chat, crate::ai::llm::post_whole(&req))) {
        Ok(_) => true,
        Err(why) => {
            tracing::info!(id = %agent.id, limited = plan_limit(&why), "Harness: the plan's limit checked; not gone yet");
            false
        }
    }
}

/// **A turn's edits**: where, at what Mode, the card that asks (a Manual
/// turn's, made at its first edit), and what it changed so far.
struct Editing<'a> {
    id: &'a str,
    n: u32,
    folder: &'a Path,
    agent: &'a Agent,
    mode: Mode,
    edits: tools::Edits,
    asker: Option<Arc<claude_live::RunHandle>>,
    /// Diff lines shown this turn (`diff::TURN_MAX`).
    diff_used: usize,
    /// A file was changed.
    edited: bool,
    /// The files its edit tools changed (never a command's, `changes::settle`).
    edited_files: Vec<String>,
    /// A read-only turn: commands that look only.
    read_only: bool,
    /// The workspace as its first command found it (`changes.rs`), read once.
    before: Option<crate::agents::changes::Before>,
    scanned: bool,
    /// Commands it ran.
    ran: usize,
    /// Outside content came in this turn (a page, the screen, another chat's words): a command asks in every Mode but
    /// Bypass.
    outside: bool,
}

/// **The run of Yap's own tools a harness turn has**: a Code chat's own
/// session's (`runner::turn`'s spec for it), its eyes its own model's
/// (`runner::eyes_for`), never computer use (Claude's only); a question,
/// the next-step box and chapters in its chat (not a phone's).
fn run_spec(cfg: &crate::config::YapConfig, agent: &Agent, folder: &Path, mode: Mode, phone: bool) -> claude_live::RunSpec {
    let mut eyes = runner::eyes_for(cfg, &agent.provider, &agent.model, phone);
    eyes.computer = false;
    let cards = if agent.conversation.is_some() { crate::chat::cards::Cards { ask: !phone, next_step: !phone, chapters: true, outline: false } } else { Default::default() };
    claude_live::RunSpec {
        label: agent.folder.clone(),
        tools: claude_live::Tools::Agent,
        folder: Some(folder.to_path_buf()),
        approval: Some(claude_live::Approval { run: agent.id.clone(), conversation: agent.conversation, origin: agent.origin, unattended: crate::agents::modes::unattended(mode) }),
        agents: false,
        memory: false,
        eyes,
        computer_off: false,
        connectors: None,
        reads: true,
        chats: agent.conversation.is_some() && !phone,
        cards,
        projects: false,
        documents: false,
    }
}

/// A name the harness's own tools have (one of Yap's of that name is left out).
fn tool_taken(name: &str) -> bool {
    tools::COMMAND_TOOLS.contains(&name) || tools::EDIT_TOOLS.contains(&name) || ["read_file", "list_dir", "glob", "grep", "update_plan", helpers::NAME].contains(&name)
}

/// An MCP tool (`{name, description, inputSchema}`) as a function tool.
fn function_of(t: &Value) -> Value {
    let params = if t["inputSchema"].is_object() { t["inputSchema"].clone() } else { json!({ "type": "object", "properties": {} }) };
    json!({ "type": "function", "function": { "name": t["name"], "description": t["description"].as_str().unwrap_or(""), "parameters": params } })
}

/// What a turn's calls show, passed to the chat as they come (`runner::shown_beside`) until the turn is over; the
/// box and chapter it put in the chat, for its answer.
async fn forward_shown(agent: Agent, n: u32, mut events: tokio::sync::mpsc::UnboundedReceiver<crate::chat::stream::Event>, mut done: tokio::sync::oneshot::Receiver<()>) -> runner::Carded {
    let mut carded = runner::Carded::default();
    loop {
        tokio::select! {
            ev = events.recv() => match ev {
                Some(ev) => {
                    carded.see(&ev);
                    runner::shown_beside(&agent, n, ev);
                }
                None => break,
            },
            _ = &mut done => {
                while let Ok(ev) = events.try_recv() {
                    carded.see(&ev);
                    runner::shown_beside(&agent, n, ev);
                }
                break;
            }
        }
    }
    carded
}

/// **One of Yap's own tools** (`browser_open`, `look_at_screen`,
/// `suggest_next_step`…): its row as a Claude Code session's call of it
/// (`mcp__yap__…`: `steps::of_tool`), called in-process (blocking: a card
/// waits for its answer, a page loads), its text for the model and its
/// pictures after the step. Outside content (a page, the screen, another
/// chat) locks commands for the rest of the turn.
async fn yap_tool(e: &mut Editing<'_>, run: &Arc<claude_live::RunHandle>, name: &str, args: &Value, call: &str) -> tools::Out {
    let seen = steps::of_tool(&format!("mcp__{}__{name}", claude_live::SERVER), args, e.folder);
    if let Some(agent) = store::touch(e.id, |j| j.step = seen.step.clone()) {
        runner::emit(&AgentEvent { step: Some(seen.step.clone()), call: Some(call.to_string()), ..AgentEvent::at(&agent, e.n) });
    }
    if claude_live::eyes::is_one(name) || crate::agents::linked::NAMES.contains(&name) {
        if !e.outside {
            tracing::info!(id = e.id, turn = e.n, "Harness: outside content this turn; commands ask from here");
        }
        e.outside = true;
    }
    let (r, n, a) = (Arc::clone(run), name.to_string(), args.clone());
    let result = tauri::async_runtime::spawn_blocking(move || r.call_tool(&n, &a)).await.unwrap_or_else(|_| json!({ "content": [{ "type": "text", "text": "That tool stopped unexpectedly." }], "isError": true }));
    let mut text: Vec<String> = Vec::new();
    let mut pictures = Vec::new();
    for c in result["content"].as_array().into_iter().flatten() {
        match c["type"].as_str() {
            Some("text") => text.extend(c["text"].as_str().map(str::to_string)),
            Some("image") => {
                if let (Some(data), Some(mime)) = (c["data"].as_str(), c["mimeType"].as_str()) {
                    pictures.push(crate::ai::claude_code::session::Image { media_type: mime.to_string(), base64: data.to_string() });
                }
            }
            _ => {}
        }
    }
    let failed = result["isError"].as_bool().unwrap_or(false);
    tracing::info!(id = e.id, turn = e.n, tool = name, ok = !failed, pictures = pictures.len(), "Harness: one of Yap's tools answered");
    let words = if text.is_empty() { if pictures.is_empty() { "Done.".to_string() } else { format!("{} picture(s): they follow.", pictures.len()) } } else { text.join("\n\n") };
    tools::Out { text: tools::cut(&words), failed, pictures, ..Default::default() }
}

fn refused(text: impl Into<String>) -> tools::Out {
    tools::Out { text: text.into(), failed: true, ..Default::default() }
}

/// **One edit call** (`apply_patch`, `write_file`, `edit_file`): worked out
/// whole (nothing written: a part that doesn't apply changes nothing), asked
/// on a card in a Manual turn, written (each file kept first for Rewind),
/// then each file's step, its place in the turn's files and its diff.
async fn edit(e: &mut Editing<'_>, seen: &mut write::Seen, name: &str, args: &Value, call: &str) -> tools::Out {
    let s = |k: &str| args.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    match (e.edits, name) {
        (tools::Edits::None, _) => return refused(if e.mode == Mode::Plan { "This is Plan mode: no files change. Finish with the plan instead." } else { "This turn is read only: no files change." }),
        (tools::Edits::Patch, "edit_file") => return refused("Use apply_patch to change a file."),
        (tools::Edits::Replace, "apply_patch") => return refused("Use edit_file to change a file."),
        _ => {}
    }
    // Worked out (blocking: it reads the files).
    let (root, known, name_s, a) = (e.folder.to_path_buf(), seen.clone(), name.to_string(), args.clone());
    let worked = tauri::async_runtime::spawn_blocking(move || {
        let s = |k: &str| a.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        match name_s.as_str() {
            "apply_patch" => write::plan_patch(&root, &s("input"), &known),
            "write_file" => write::plan_write(&root, &s("path"), &s("content"), &known).map(|p| (vec![p], Vec::new())),
            _ => write::plan_edit(&root, &s("path"), &s("old"), &s("new"), a.get("replace_all").and_then(Value::as_bool).unwrap_or(false), &known).map(|(p, n)| (vec![p], n)),
        }
    })
    .await
    .unwrap_or_else(|_| Err("The edit stopped unexpectedly.".into()));
    let (planned, notes) = match worked {
        Ok(w) => w,
        Err(why) => return refused(why),
    };
    // **A Manual turn asks first**, on the same card a Claude Code chat's edit asks on.
    if e.mode == Mode::Manual {
        let rels: Vec<String> = planned.iter().map(|p| p.rel.clone()).collect();
        let (tool, input) = match name {
            "apply_patch" => ("apply_patch", json!({ "files": rels, "patch": s("input") })),
            "write_file" => ("Write", json!({ "file_path": rels[0], "content": s("content") })),
            _ => ("Edit", json!({ "file_path": rels[0], "old_string": s("old"), "new_string": s("new") })),
        };
        if let Err(no) = ask(e, tool, input).await {
            return tools::Out { text: no, ..Default::default() };
        }
    }
    // Written (each file kept first for Rewind).
    let (id, n, list) = (e.id.to_string(), e.n, planned.clone());
    let mut after = seen.clone();
    let written = tauri::async_runtime::spawn_blocking(move || write::commit(&id, n, &list, &mut after).map(|_| after)).await.unwrap_or_else(|_| Err("The edit stopped unexpectedly.".into()));
    match written {
        Ok(now) => *seen = now,
        Err(why) => return refused(why),
    }
    e.edited = true;
    for p in &planned {
        if !e.edited_files.contains(&p.rel) {
            e.edited_files.push(p.rel.clone());
        }
    }
    // Shown: each file a step of its own, in the turn's files, with its diff.
    for (i, p) in planned.iter().enumerate() {
        let cid = if planned.len() == 1 { call.to_string() } else { format!("{call}:{i}") };
        let (before, after) = p.texts();
        let new = p.kind == write::Kind::New;
        let Some(agent) = store::touch(e.id, |j| {
            j.step = p.kind.line(&p.rel);
            if !j.files.contains(&p.rel) {
                j.files.push(p.rel.clone());
            }
            if let Some(t) = j.turn_mut(e.n) {
                if !t.files.contains(&p.rel) {
                    t.files.push(p.rel.clone());
                }
                if new && !t.created.contains(&p.rel) {
                    t.created.push(p.rel.clone());
                }
            }
        }) else {
            continue;
        };
        runner::emit(&AgentEvent { step: Some(p.kind.line(&p.rel)), file: Some(p.rel.clone()), call: Some(cid.clone()), ..AgentEvent::at(&agent, e.n) });
        let d = if new { Some(crate::agents::diff::of_write(&p.rel, &after, "new")) } else { crate::agents::diff::of_change(&p.rel, p.kind.diff_kind(), &before, &after) };
        if let Some(d) = d {
            let (d, kept) = crate::agents::diff::capped(d, crate::agents::diff::TURN_MAX.saturating_sub(e.diff_used));
            e.diff_used += kept;
            let used = e.diff_used as u32;
            if let Some(agent) = store::touch(e.id, |j| {
                j.diff_lines = j.diff_lines.saturating_add(kept as u32);
                if let Some(t) = j.turn_mut(e.n) {
                    t.diff_lines = used;
                }
            }) {
                runner::emit(&AgentEvent { diff: Some(d), call: Some(cid), ..AgentEvent::at(&agent, e.n) });
            }
        }
    }
    tracing::info!(id = e.id, turn = e.n, files = planned.len(), tool = name, "Harness: an edit written");
    let said: Vec<String> = planned
        .iter()
        .map(|p| match p.kind {
            write::Kind::Edit => format!("updated {}", p.rel),
            write::Kind::New => format!("created {}", p.rel),
            write::Kind::Rewrite => format!("wrote {}", p.rel),
            write::Kind::Delete => format!("deleted {}", p.rel),
        })
        .collect();
    let mut text = format!("Done: {}.", said.join(", "));
    for note in notes {
        text.push_str(&format!("\n{note}"));
    }
    tools::Out { text, ..Default::default() }
}

/// **One command call**: `exec_command` (sorted and decided by the Mode —
/// run, asked on the card, or refused — then its step, its output when it
/// ends or its wait does), or `read_output` / `write_stdin` / `kill_command`
/// on a session still running.
async fn command(e: &mut Editing<'_>, name: &str, args: &Value, call: &str) -> tools::Out {
    let s = |k: &str| args.get(k).and_then(Value::as_str).unwrap_or("").trim().to_string();
    let n = |k: &str| args.get(k).and_then(Value::as_u64);
    let (id, turn) = (e.id.to_string(), e.n);
    let stopping = move || runner::is_stopping(&id);
    if name != "exec_command" {
        let Some(sid) = n("session_id").and_then(|v| u32::try_from(v).ok()) else { return refused("Give the session_id exec_command said.") };
        let Some(session) = exec::find(e.id, sid) else { return refused(format!("There's no session {sid} running in this turn.")) };
        let waited = match name {
            "kill_command" => {
                session.kill();
                exec::wait(&session, Duration::from_secs(10), &stopping).await
            }
            "write_stdin" => {
                if let Err(why) = exec::write(&session, &s("chars")).await {
                    return refused(why);
                }
                exec::wait(&session, Duration::from_millis(1_500), &stopping).await
            }
            _ => exec::wait(&session, n("wait_ms").map_or(Duration::from_secs(10), |ms| Duration::from_millis(ms).min(exec::WAIT_MAX)), &stopping).await,
        };
        shown_output(e, &session);
        return tools::Out { text: exec::report(&session, &waited), ..Default::default() };
    }
    let cmd = if s("cmd").is_empty() { s("command") } else { s("cmd") };
    if cmd.is_empty() {
        return refused("Give the command line in cmd.");
    }
    let about = s("description");
    // **What the Mode says** (rules.rs): run, ask first, or not in this turn.
    let class = rules::classify(&cmd);
    match rules::decide(e.mode, e.read_only, class) {
        rules::Decision::Refuse(why) => return refused(why),
        rules::Decision::Ask => {
            if let Err(no) = ask(e, "Bash", json!({ "command": cmd, "description": about })).await {
                return tools::Out { text: no, ..Default::default() };
            }
        }
        // After outside content (a page, the screen, another chat's words), anything but a look asks first — but in Bypass.
        rules::Decision::Run if e.outside && e.mode != Mode::Bypass && class != rules::Class::Look => {
            if let Err(no) = ask(e, "Bash", json!({ "command": cmd, "description": about })).await {
                return tools::Out { text: no, ..Default::default() };
            }
        }
        rules::Decision::Run => {}
    }
    // Where it runs: the workspace, or a folder in it.
    let dir = match s("workdir").as_str() {
        "" => e.folder.to_path_buf(),
        w => match tools::resolve_dir(e.folder, w) {
            Ok(d) => d,
            Err(why) => return refused(why),
        },
    };
    // The workspace as its first command finds it (what its commands change is found against it at the end).
    if !e.scanned {
        e.scanned = true;
        let f = e.folder.to_path_buf();
        e.before = tauri::async_runtime::spawn_blocking(move || crate::agents::changes::before(&f).ok()).await.ok().flatten();
    }
    // Its row: Claude Code's own for a command (its line from its description, else the command tidied).
    let seen = steps::of_tool("Bash", &json!({ "command": cmd, "description": about }), e.folder);
    if let Some(agent) = store::touch(e.id, |j| {
        j.step = seen.step.clone();
        if let Some(c) = &seen.command {
            j.commands.push(c.clone());
        }
    }) {
        runner::emit(&AgentEvent { step: Some(seen.step.clone()), command: seen.command.clone(), about: seen.about.clone(), done: seen.done.clone(), call: Some(call.to_string()), ..AgentEvent::at(&agent, turn) });
    }
    let shell = exec::shell_of(args.get("shell").and_then(Value::as_str));
    let session = match exec::start(e.id, call, &dir, &cmd, shell).await {
        Ok(s) => s,
        Err(why) => return refused(why),
    };
    e.ran += 1;
    tracing::info!(id = e.id, turn, session = session.id, class = ?class, "Harness: a command runs");
    let background = args.get("background").and_then(Value::as_bool).unwrap_or(false);
    let until = if background { exec::BACKGROUND_FIRST } else { n("timeout_ms").map_or(exec::WAIT_DEFAULT, |ms| Duration::from_millis(ms.max(1_000)).min(exec::WAIT_MAX)) };
    let waited = exec::wait(&session, until, &stopping).await;
    shown_output(e, &session);
    tools::Out { text: exec::report(&session, &waited), failed: session.over() && session.code().is_some_and(|c| c != 0), ..Default::default() }
}

/// What session `s` has said so far, on its row in the thread (`output.rs`).
fn shown_output(e: &Editing<'_>, s: &exec::Session) {
    let failed = s.over() && (s.was_killed() || s.code().is_some_and(|c| c != 0));
    // (One that failed saying nothing: its exit, so its row still shows it failed.)
    let mut text = s.whole();
    if failed && text.trim().is_empty() {
        text = match s.code() {
            Some(c) if !s.was_killed() => format!("Exit code {c}"),
            _ => "Stopped".to_string(),
        };
    }
    let Some(out) = crate::agents::output::of(&text, failed) else { return };
    if let Some(agent) = store::get(e.id) {
        runner::emit(&AgentEvent { output: Some(out), call: Some(s.call.clone()), ..AgentEvent::at(&agent, e.n) });
    }
}

/// **The turn's commands end**: those still running killed; what they made
/// or changed in the workspace (`changes::settle`, against the scan before
/// the first) in the turn's files and `by_command`, new ones in `created` —
/// as a Claude Code turn's are (`runner::Follow::note_command_files`).
async fn commands_end(e: &mut Editing<'_>) {
    let sessions = exec::kill_all(e.id);
    let Some(before) = e.before.take() else { return };
    if sessions.is_empty() {
        return;
    }
    let now = std::time::SystemTime::now();
    let windows: Vec<crate::agents::changes::Window> = sessions.iter().map(|s| s.window(now)).collect();
    let (folder, edited) = (e.folder.to_path_buf(), e.edited_files.clone());
    let made = tauri::async_runtime::spawn_blocking(move || crate::agents::changes::settle(Some(&before), &windows, &folder, &edited)).await.unwrap_or_default();
    if made.is_empty() {
        return;
    }
    tracing::info!(id = e.id, turn = e.n, files = made.len(), new = made.iter().filter(|c| c.new).count(), "Harness: files its commands made or changed");
    store::update(e.id, |j| {
        for c in &made {
            if !j.files.contains(&c.file) {
                j.files.push(c.file.clone());
            }
        }
        if let Some(t) = j.turn_mut(e.n) {
            for c in &made {
                if !t.files.contains(&c.file) {
                    t.files.push(c.file.clone());
                }
                match t.by_command.iter_mut().find(|k| k.file == c.file) {
                    Some(k) => k.new |= c.new,
                    None => t.by_command.push(c.clone()),
                }
                if c.new && !t.created.contains(&c.file) {
                    t.created.push(c.file.clone());
                }
            }
        }
    });
}

/// **The person asked on a card** (a Manual turn's edit), the turn marked
/// asking meanwhile; Stop ends the card at once.
async fn ask(e: &mut Editing<'_>, tool: &'static str, input: Value) -> Result<(), String> {
    if e.asker.is_none() {
        let spec = claude_live::RunSpec {
            label: e.agent.folder.clone(),
            tools: claude_live::Tools::Agent,
            folder: Some(e.folder.to_path_buf()),
            approval: Some(claude_live::Approval { run: e.id.to_string(), conversation: e.agent.conversation, origin: e.agent.origin, unattended: false }),
            agents: false,
            memory: false,
            eyes: Default::default(),
            computer_off: false,
            connectors: None,
            reads: false,
            chats: false,
            cards: Default::default(),
            projects: false,
            documents: false,
        };
        match claude_live::register_run(spec) {
            Ok(h) => e.asker = Some(Arc::new(h)),
            Err(why) => {
                tracing::info!(id = e.id, "Harness: no card to ask on ({why})");
                return Err("Yap couldn't ask the user just now, so nothing was changed: say what you'd change instead.".into());
            }
        }
    }
    let handle = Arc::clone(e.asker.as_ref().expect("made above"));
    set_asking(e.id, e.n, true, "");
    let asked = Arc::clone(&handle);
    let mut waiting = tauri::async_runtime::spawn_blocking(move || asked.ask(tool, input));
    let mut tick = tokio::time::interval(STOP_CHECK);
    let answer = loop {
        tokio::select! {
            r = &mut waiting => break r.unwrap_or_else(|_| Err("Yap couldn't ask the user just now.".into())),
            _ = tick.tick() => if runner::is_stopping(e.id) {
                handle.end_asks();
            },
        }
    };
    let line = store::get(e.id).map(|j| j.step).unwrap_or_default();
    set_asking(e.id, e.n, false, &line);
    answer
}

/// The turn waits for the person (`asking`: its step says so) or goes on.
fn set_asking(id: &str, n: u32, asking: bool, line: &str) {
    let status = if asking { Status::Asking } else { Status::Running };
    if let Some(agent) = store::update(id, |j| {
        if j.status.live() {
            j.status = status;
        }
        if let Some(t) = j.turn_mut(n).filter(|t| t.status.live()) {
            t.status = status;
        }
    }) {
        let step = asking.then(|| "Waiting for you to allow a step".to_string());
        let now = (!asking).then(|| line.to_string()).filter(|l| !l.is_empty());
        runner::emit(&AgentEvent { step, now, ..AgentEvent::at(&agent, n) });
    }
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
fn finish(id: &str, n: u32, end: End, usage: Option<super::usage::TurnUsage>, plan: bool) -> (Status, u32) {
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
        j.plan = plan;
        j.plan_allowed = false;
        j.asks = false;
        j.step.clear();
        if let Some(t) = j.turn_mut(n) {
            t.status = status;
            t.ended_ts = now;
            t.plan = plan;
            // Where it ended in its session (a Rewind's point: `rewind.rs`, `session::cut_before`).
            if t.started_ts > 0 {
                t.end_uuid = Some(format!("yap-{n}"));
            }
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
    fn yaps_tools_go_to_the_model_as_function_tools() {
        let t = json!({ "name": "browser_open", "description": "Open a page", "inputSchema": { "type": "object", "properties": { "url": { "type": "string" } } } });
        let f = function_of(&t);
        assert_eq!((f["type"].as_str(), f["function"]["name"].as_str()), (Some("function"), Some("browser_open")));
        assert_eq!(f["function"]["parameters"]["properties"]["url"]["type"], "string");
        assert_eq!(function_of(&json!({ "name": "x" }))["function"]["parameters"]["type"], "object");
        // The harness's own names win.
        assert!(tool_taken("read_file") && tool_taken("exec_command") && tool_taken("apply_patch") && !tool_taken("browser_open"));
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
