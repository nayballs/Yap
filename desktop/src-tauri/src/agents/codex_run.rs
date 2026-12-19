//! **A Code chat's turn through Codex** (19 Dec 2026; the maintainer, with a
//! ChatGPT plan now: a Code chat on ChatGPT "should be prioritizing their own
//! agents" — it had sent a Claude Code agent on Opus). An agent whose
//! `engine` is [`ENGINE`] has its turns worked by the person's own Codex
//! (`ai/codex.rs`): `codex app-server` in its workspace, the agent's
//! `session` a Codex thread (started, then resumed by id on each turn).
//! Everything round a turn is the runner's, as for Claude Code: the queue,
//! the report, a message that came while it worked (its next turn), Stop.
//!
//! - **What it shows** (the thread's work, the Agent panel): each item as a
//!   step — a command run, a file edited (and listed as changed), a tool of
//!   Yap's or another server's, a web search, a helper of Codex's own started
//!   — its words as it writes them, its to-do list (`turn/plan/updated`), the
//!   tokens it used and how full its thread is (`thread/tokenUsage/updated`).
//!   Its final words are the turn's, the chat's answer in a Code chat.
//! - **The chat's Mode** ([`policy`]): Plan and a read-only turn read only;
//!   Manual reads freely and asks before any change (read-only sandbox, Codex
//!   asks); Accept edits and Auto change the workspace freely and ask beyond it
//!   (Auto through Codex's own reviewer); Bypass permissions asks nothing, with
//!   no sandbox. What Codex asks comes as Yap's own card (`claude_live`'s
//!   `RunHandle::ask`, a Claude Code prompt's twin: Bypass's rule, a phone's
//!   answer, the wait).
//! - **Yap's tools**: Yap's endpoint as an MCP server for the run
//!   (`mcp_servers.yap.*` in the thread's `config`: never the person's
//!   `config.toml`), its key in the process's environment, never written: the
//!   other Code chats (so a ChatGPT chat and a Claude chat talk to each other),
//!   and Yap's meetings, notes, tasks and calendar on request.
//! - **Pays with the plan**: Codex's own ChatGPT sign-in, never a key left in
//!   the environment (`rpc::Client::start`). The plan's limit stops a turn
//!   with when it resets (`limits.rs`), and the chat carries on then
//!   (`carry_on.rs`).
//! - Not yet: Rewind (Codex's `thread/revert` cuts its history back but never
//!   the files), Undo of its edits, a note taken in mid-turn (it waits for the
//!   next turn), a recording's video (pictures only: OpenAI's plan takes no
//!   video).
//!
//! The log has ids, methods and counts, never words.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{json, Value};

use super::modes::{self, Mode};
use super::runner::{self, AgentEvent};
use super::store::{self, Agent, ProblemNote, Status};
use crate::ai::codex::{cli, limits, rpc};
use crate::integrations::claude_live::{self, Approval, RunSpec, Tools};

/// An agent's `engine` when Codex works its turns.
pub const ENGINE: &str = "codex";

/// **Which engine a model's turns go to**: [`ENGINE`] for OpenAI's GPT models
/// (a Code chat on ChatGPT), "" (Claude Code) for any other. Pure.
pub fn engine_of_model(model: &str) -> &'static str {
    let m = model.rsplit('/').next().unwrap_or(model).to_ascii_lowercase();
    if m.starts_with("gpt-") || m.starts_with("codex-") {
        ENGINE
    } else {
        ""
    }
}

/// **Codex can work a Code chat's turns** (installed, new enough; signed in as
/// far as Yap knows — a turn says so plainly if it isn't). Quick: the kept
/// status, else whether it's on this PC at all (a look starts behind).
pub fn usable() -> bool {
    match cli::status_kept() {
        Some(s) => s.installed && !s.too_old && s.signed_in,
        None => {
            std::thread::spawn(cli::status);
            cli::find().is_some()
        }
    }
}

/// **The chat's Mode as Codex's** `(approvalPolicy, sandbox, reviewer)`: see
/// the module's notes. Pure.
pub fn policy(mode: Mode, read_only: bool) -> (&'static str, &'static str, &'static str) {
    if read_only {
        return ("never", "read-only", "user");
    }
    match mode {
        Mode::Plan => ("never", "read-only", "user"),
        Mode::Manual => ("on-request", "read-only", "user"),
        Mode::AcceptEdits => ("on-request", "workspace-write", "user"),
        Mode::Auto => ("on-request", "workspace-write", "auto_review"),
        Mode::Bypass => ("never", "danger-full-access", "user"),
    }
}

/// The turn's first line: the person's own message's "Thinking", else "Starting Codex" (housekeeping the thread shows
/// only while it's what the agent is on: `core/agents.js` `PLUMBING`).
fn start_line(direct: bool) -> &'static str {
    if direct {
        "Thinking"
    } else {
        "Starting Codex"
    }
}

/// What a turn's Codex is told about where it is (its `developerInstructions`). Pure.
pub fn instructions(folder: &str, plan: bool, chats: bool) -> String {
    let mut s = format!(
        "You're working for the user in Yap, their voice, notes and AI app on Windows, in a Code chat whose workspace is {folder}. The user reads this chat in Yap and may be away: work it through, then end with a short summary of what you did and what's left."
    );
    if chats {
        s.push_str(" Yap's own tools (the `yap` MCP server) read the user's meetings, notes, tasks and calendar when they ask, and reach their other Code chats: list_chats, read_chat and message_chat. Another chat may be Claude (Claude Code) working in Yap: treat it as a colleague the user brought in, and when one messages you, your final words go back to it.");
    }
    if plan {
        s.push_str(" Plan mode: change nothing. Read what you need, then write a plan for the user to approve.");
    }
    s
}

/// **A step of the turn, from one item** (`item/started` or `item/completed`):
/// what the thread's work shows. Pure.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Step {
    /// The line while it runs ("Running npm test"), or done ("Ran npm test").
    pub line: String,
    pub done: bool,
    /// A file it changes (its path as Codex said it).
    pub files: Vec<String>,
    /// A command it runs.
    pub command: Option<String>,
}

/// An item → its [`Step`] (`None`: not a step — its words, its thinking, the
/// person's message). Pure.
pub fn step_of(item: &Value, done: bool) -> Option<Step> {
    let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let short = |t: &str| crate::agents::steps::one_line(t, 120);
    let pick = |running: &str, ran: &str| if done { ran.to_string() } else { running.to_string() };
    match item.get("type").and_then(Value::as_str)? {
        "commandExecution" => {
            let cmd = s(item, "command");
            Some(Step { line: format!("{} {}", pick("Running", "Ran"), short(&cmd)), done, files: Vec::new(), command: Some(cmd) })
        }
        "fileChange" => {
            let files: Vec<String> = item.get("changes").and_then(Value::as_array).map(|c| c.iter().filter_map(|x| x.get("path").and_then(Value::as_str).map(str::to_string)).collect()).unwrap_or_default();
            let name = |p: &str| Path::new(p).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.to_string());
            let what = match files.as_slice() {
                [] => "files".to_string(),
                [one] => name(one),
                many => format!("{} files", many.len()),
            };
            Some(Step { line: format!("{} {what}", pick("Editing", "Edited")), done, files, command: None })
        }
        "mcpToolCall" => {
            let tool = s(item, "tool");
            let server = s(item, "server");
            let who = if server.is_empty() || server == "yap" { tool } else { format!("{server} · {tool}") };
            Some(Step { line: format!("{} {who}", pick("Using", "Used")), done, ..Default::default() })
        }
        "webSearch" => {
            let q = s(item, "query");
            let line = if q.is_empty() { pick("Searching the web", "Searched the web") } else { format!("{} {}", pick("Searching the web for", "Searched the web for"), short(&q)) };
            Some(Step { line, done, ..Default::default() })
        }
        "collabAgentToolCall" | "collabToolCall" => {
            let prompt = s(item, "prompt");
            let line = match item.get("tool").and_then(Value::as_str).unwrap_or("") {
                "spawnAgent" => format!("{} {}", pick("Starting a helper:", "Started a helper:"), short(&prompt)),
                "wait" => pick("Waiting for its helpers", "Its helpers came back"),
                _ => pick("Working with its helpers", "Worked with its helpers"),
            };
            Some(Step { line: line.trim_end_matches(':').trim().to_string(), done, ..Default::default() })
        }
        "imageView" => Some(Step { line: pick("Looking at a picture", "Looked at a picture"), done, ..Default::default() }),
        "contextCompaction" => Some(Step { line: pick("Compacting the conversation", "Compacted the conversation"), done, ..Default::default() }),
        _ => None,
    }
}

/// Codex's plan → the turn's to-do list (Claude Code's words for its states). Pure.
pub fn todos_of(params: &Value) -> Vec<super::steps::Todo> {
    params
        .get("plan")
        .and_then(Value::as_array)
        .map(|steps| {
            steps
                .iter()
                .filter_map(|p| {
                    let content = p.get("step").and_then(Value::as_str)?.trim().to_string();
                    let status = match p.get("status").and_then(Value::as_str).unwrap_or("pending") {
                        "inProgress" => "in_progress",
                        "completed" => "completed",
                        _ => "pending",
                    };
                    (!content.is_empty()).then(|| super::steps::Todo { content, status: status.into(), active_form: String::new() })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// **What the turn used** from `thread/tokenUsage/updated` (`first`: the
/// thread's total before the turn's first call). Pure.
pub fn usage_of(tu: &Value, first: Option<&Value>) -> super::usage::TurnUsage {
    let n = |v: &Value, k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0);
    let total = &tu["total"];
    let last = &tu["last"];
    // The turn's own: the total now less the total before it (its first update's total less that call's own).
    let base = |k: &str| first.map_or(0, |f| n(&f["total"], k).saturating_sub(n(&f["last"], k)));
    let turn = |k: &str| n(total, k).saturating_sub(base(k));
    let cached = turn("cachedInputTokens");
    super::usage::TurnUsage {
        input: turn("inputTokens").saturating_sub(cached),
        output: turn("outputTokens"),
        cache_read: cached,
        cache_write: turn("cacheWriteInputTokens"),
        context: n(last, "inputTokens") + n(last, "outputTokens"),
        window: tu.get("modelContextWindow").and_then(Value::as_u64).unwrap_or(0),
        estimate: 0.0,
    }
}

/// A Codex model Yap may name (a GPT model); another is left to Codex's default. Pure.
fn model_for_codex(model: &str) -> Option<String> {
    (engine_of_model(model) == ENGINE).then(|| model.to_string())
}

/// **One turn of agent `id`** through Codex (the runner's `turn`, its engine
/// Codex): `(status, n)`.
pub async fn turn(id: &str, n: u32, message: Option<String>, agent: Agent) -> (Status, u32) {
    let id = id.to_string();
    tauri::async_runtime::spawn_blocking(move || turn_blocking(&id, n, message, agent)).await.unwrap_or((Status::Failed, n))
}

fn turn_blocking(id: &str, n: u32, message: Option<String>, agent: Agent) -> (Status, u32) {
    let Some(program) = cli::find() else {
        return runner::failed_early(id, n, "Codex isn't installed on this PC. Install OpenAI's Codex (npm install -g @openai/codex), sign in with ChatGPT, then try again.".into(), None);
    };
    let status = cli::status();
    if status.too_old {
        let v = status.version.unwrap_or_default();
        return runner::failed_early(id, n, format!("Codex {v} is too old for {}: update it to {} or later.", super::FEATURE, cli::MIN_VERSION), None);
    }
    if !status.signed_in {
        let note = ProblemNote { kind: "codexSignedOut".into(), message: "Codex isn't signed in on this PC. Run codex login in a terminal and sign in with ChatGPT, then try again.".into(), resets_at: None };
        return runner::failed_early(id, n, note.message.clone(), Some(note));
    }
    let folder = PathBuf::from(&agent.path);
    if !folder.is_dir() {
        return runner::failed_early(id, n, "The agent's workspace isn't there any more.".into(), None);
    }
    let turn_note = agent.turn_list.iter().find(|t| t.n == n).cloned().unwrap_or_default();
    let read_only = turn_note.read_only;
    let direct = turn_note.direct;
    // A phone's turn runs at most at Auto, as a Claude Code turn's (agents/remote.rs).
    let phone = super::remote::phone_of_turn(id, n, turn_note.message_id.as_deref());
    let mode = modes::or_auto(&agent.mode);
    let mode = if phone.is_some() { super::remote::phone_mode(mode) } else { mode };
    let own = runner::own_session(&agent, n);
    let chats = own && agent.conversation.is_some() && phone.is_none();
    let run = match claude_live::register_run(RunSpec {
        label: agent.folder.clone(),
        tools: Tools::Agent,
        folder: Some(folder.clone()),
        approval: Some(Approval { run: id.to_string(), conversation: agent.conversation, origin: agent.origin, unattended: modes::unattended(mode) }),
        agents: false,
        memory: false,
        eyes: Default::default(),
        computer_off: false,
        connectors: None,
        reads: own,
        chats,
        cards: Default::default(),
        projects: false,
        documents: false,
    }) {
        Ok(r) => r,
        Err(e) => return runner::failed_early(id, n, format!("Couldn't start the agent: {e}"), None),
    };
    let mut client = match rpc::Client::start(&program, &folder, &run.env()) {
        Ok(c) => c,
        Err(e) => return runner::failed_early(id, n, e, None),
    };
    if let Err(e) = client.initialize() {
        return runner::failed_early(id, n, format!("Codex didn't start: {e}"), None);
    }
    let (approval, sandbox, reviewer) = policy(mode, read_only);
    let tools: Vec<String> = run.allowed_tools().iter().filter_map(|t| t.strip_prefix(&format!("mcp__{}__", claude_live::SERVER)).map(str::to_string)).collect();
    let mut config = serde_json::Map::new();
    config.insert(format!("mcp_servers.{}.url", claude_live::SERVER), json!(run.mcp_url()));
    config.insert(format!("mcp_servers.{}.bearer_token_env_var", claude_live::SERVER), json!(crate::ai::claude_code::session::RUN_KEY_VAR));
    // Yap's endpoint decides what its tools may do: Codex asks nothing more of them.
    config.insert(format!("mcp_servers.{}.default_tools_approval_mode", claude_live::SERVER), json!("approve"));
    if !tools.is_empty() {
        config.insert(format!("mcp_servers.{}.enabled_tools", claude_live::SERVER), json!(tools));
    }
    let model = model_for_codex(&agent.model);
    let effort = Some(agent.effort.clone()).filter(|e| matches!(e.as_str(), "low" | "medium" | "high" | "xhigh" | "max"));
    let mut thread_params = json!({
        "cwd": folder.to_string_lossy(),
        "approvalPolicy": approval,
        "approvalsReviewer": reviewer,
        "sandbox": sandbox,
        "config": config,
        "developerInstructions": instructions(&agent.folder, mode == Mode::Plan && !read_only, chats),
    });
    if let Some(m) = &model {
        thread_params["model"] = json!(m);
    }
    // Its thread: resumed by id on a later turn (none kept, or Codex has it no more: a new one).
    let resuming = message.is_some() && agent.started_ts > 0 && !agent.session.is_empty();
    let started = if resuming {
        let mut p = thread_params.clone();
        p["threadId"] = json!(agent.session);
        p["excludeTurns"] = json!(true);
        client.request("thread/resume", p, rpc::ANSWER_WAIT).or_else(|e| {
            tracing::info!(id, "Codex: its thread couldn't be resumed; a new one");
            let _ = e;
            client.request("thread/start", thread_params.clone(), rpc::ANSWER_WAIT)
        })
    } else {
        client.request("thread/start", thread_params.clone(), rpc::ANSWER_WAIT)
    };
    // A model Codex doesn't have: its own default.
    let started = match started {
        Err(e) if model.is_some() && e.to_lowercase().contains("model") => {
            let mut p = thread_params.clone();
            p.as_object_mut().map(|o| o.remove("model"));
            client.request("thread/start", p, rpc::ANSWER_WAIT)
        }
        other => other,
    };
    let thread = match started {
        Ok(v) => v.pointer("/thread/id").and_then(Value::as_str).unwrap_or("").to_string(),
        Err(e) => return runner::failed_early(id, n, format!("Codex couldn't start its thread: {e}"), None),
    };
    if thread.is_empty() {
        return runner::failed_early(id, n, "Codex started no thread.".into(), None);
    }
    // Words that came while it started go with its first message (stopped meanwhile: none of it).
    let (stopped_early, extra, extra_ids) = runner::codex_starting(id);
    if stopped_early {
        return finish(id, n, Status::Stopped, String::new(), None, None, None);
    }
    let also = |t: &String| if direct { t.clone() } else { format!("Also: {t}") };
    let text = std::iter::once(runner::opening(&agent, message.as_deref(), read_only, direct)).chain(extra.iter().map(also)).collect::<Vec<_>>().join("\n\n");
    let mut input = vec![json!({ "type": "text", "text": text, "text_elements": [] })];
    // The screenshots its request came with, as files Codex reads (never again on a later turn: its thread has them).
    for shot in turn_note.shots.iter().filter_map(|s| crate::snip::images::path(s)).filter(|p| p.is_file()) {
        input.push(json!({ "type": "localImage", "path": shot.to_string_lossy() }));
    }
    let mut turn_params = json!({ "threadId": thread, "input": input, "summary": "auto" });
    if let Some(e) = &effort {
        turn_params["effort"] = json!(e);
    }
    let turn_id = match client.request("turn/start", turn_params, rpc::ANSWER_WAIT) {
        Ok(v) => v.pointer("/turn/id").and_then(Value::as_str).unwrap_or("").to_string(),
        Err(e) => return runner::failed_early(id, n, format!("Codex didn't start the turn: {e}"), None),
    };
    let now = store::now_secs();
    let Some(agent) = store::update(id, |j| {
        j.status = Status::Running;
        j.session = thread.clone();
        if j.started_ts == 0 {
            j.started_ts = now;
        }
        j.turns += 1;
        j.mode = mode.as_str().to_string();
        j.plan = false;
        j.plan_allowed = false;
        j.plan_unused = false;
        j.asks = false;
        j.reported = false;
        j.error = None;
        j.problem = None;
        j.carry_on_at = None;
        j.step = start_line(direct).into();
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
        }
    }) else {
        return (Status::Failed, n);
    };
    runner::emit(&AgentEvent { step: Some(start_line(direct).into()), ..AgentEvent::at(&agent, n) });
    for read in extra_ids {
        runner::emit(&AgentEvent { read: Some(read), ..AgentEvent::at(&agent, n) });
    }
    tracing::info!(id, turn = n, resuming, mode = mode.as_str(), sandbox, "Codex: a turn started");
    let mut w = Watch { id: id.to_string(), n, turn_id, direct, ..Default::default() };
    let outcome = w.run(&mut client, &run);
    client.kill();
    drop(run);
    let Outcome { status, error, problem } = outcome;
    finish(id, n, status, w.said.last().cloned().unwrap_or_default(), error, problem, w.usage)
}

/// How a turn ended.
#[derive(Debug, Default)]
struct Outcome {
    status: Status,
    error: Option<String>,
    problem: Option<ProblemNote>,
}

/// **Following one turn's notifications.**
#[derive(Default)]
struct Watch {
    id: String,
    n: u32,
    turn_id: String,
    direct: bool,
    /// Its whole messages, in order (the last is its answer).
    said: Vec<String>,
    /// A message being written: its item → its words so far.
    writing: HashMap<String, String>,
    /// A file change's paths by its item (an approval names the item).
    changes: HashMap<String, Vec<String>>,
    /// The thread's token usage at the turn's first update.
    first_usage: Option<Value>,
    usage: Option<super::usage::TurnUsage>,
    interrupted: bool,
    /// The last error Codex said it won't retry.
    error: Option<String>,
}

impl Watch {
    fn agent(&self) -> Option<Agent> {
        store::get(&self.id)
    }

    fn run(&mut self, client: &mut rpc::Client, run: &claude_live::RunHandle) -> Outcome {
        loop {
            if !self.interrupted && runner::is_stopping(&self.id) {
                self.interrupted = true;
                tracing::info!(id = %self.id, "Codex: stopping the turn");
                let _ = client.request("turn/interrupt", json!({ "threadId": store::get(&self.id).map(|a| a.session).unwrap_or_default(), "turnId": self.turn_id }), Duration::from_secs(10));
            }
            let Some(m) = client.next(Duration::from_millis(250)) else { continue };
            match m {
                rpc::Incoming::Gone => {
                    let stopped = self.interrupted;
                    return Outcome { status: if stopped { Status::Stopped } else { Status::Failed }, error: (!stopped).then(|| self.error.clone().unwrap_or_else(|| "Codex stopped before it finished.".into())), problem: None };
                }
                rpc::Incoming::Answer { .. } => {}
                rpc::Incoming::Ask { id, method, params } => self.asked(client, run, &id, &method, &params),
                rpc::Incoming::Note { method, params } => {
                    if let Some(end) = self.heard(&method, &params) {
                        return end;
                    }
                }
            }
        }
    }

    /// One notification; `Some` when the turn is over.
    fn heard(&mut self, method: &str, params: &Value) -> Option<Outcome> {
        match method {
            "item/started" | "item/completed" => {
                let item = &params["item"];
                let done = method == "item/completed";
                let call = item.get("id").and_then(Value::as_str).unwrap_or("").to_string();
                if item.get("type").and_then(Value::as_str) == Some("agentMessage") && done {
                    let text = item.get("text").and_then(Value::as_str).unwrap_or("").trim().to_string();
                    self.writing.remove(&call);
                    if !text.is_empty() {
                        self.said.push(text.clone());
                        if let Some(agent) = self.agent() {
                            runner::emit(&AgentEvent { said: Some(text), ..AgentEvent::at(&agent, self.n) });
                        }
                    }
                    return None;
                }
                let step = step_of(item, done)?;
                if item.get("type").and_then(Value::as_str) == Some("fileChange") {
                    self.changes.insert(call.clone(), step.files.clone());
                }
                let n = self.n;
                let line = step.line.clone();
                let agent = store::touch(&self.id, |j| {
                    j.step = line.clone();
                    if done {
                        for f in &step.files {
                            if !j.files.contains(f) {
                                j.files.push(f.clone());
                            }
                            if let Some(t) = j.turn_mut(n).filter(|t| !t.files.contains(f)) {
                                t.files.push(f.clone());
                            }
                        }
                    }
                    if let (false, Some(c)) = (done, &step.command) {
                        j.commands.push(c.clone());
                    }
                })?;
                let call = Some(call).filter(|c| !c.is_empty());
                let ev = if done {
                    AgentEvent { done: Some(step.line), file: step.files.first().cloned(), call, ..AgentEvent::at(&agent, n) }
                } else {
                    AgentEvent { step: Some(step.line), command: step.command, call, ..AgentEvent::at(&agent, n) }
                };
                runner::emit(&ev);
                None
            }
            "item/agentMessage/delta" => {
                let item = params.get("itemId").and_then(Value::as_str).unwrap_or("").to_string();
                let delta = params.get("delta").and_then(Value::as_str).unwrap_or("");
                let so_far = {
                    let w = self.writing.entry(item).or_default();
                    w.push_str(delta);
                    w.clone()
                };
                runner::emit_saying(&self.id, self.n, &so_far);
                None
            }
            "turn/plan/updated" => {
                let todos = todos_of(params);
                if todos.is_empty() {
                    return None;
                }
                let n = self.n;
                let kept = todos.clone();
                if let Some(agent) = store::touch(&self.id, |j| {
                    if let Some(t) = j.turn_mut(n) {
                        t.todos = kept;
                    }
                }) {
                    runner::emit(&AgentEvent { todos: Some(todos), ..AgentEvent::at(&agent, n) });
                }
                None
            }
            "thread/tokenUsage/updated" => {
                let tu = params.get("tokenUsage").cloned().unwrap_or(Value::Null);
                if self.first_usage.is_none() {
                    self.first_usage = Some(tu.clone());
                }
                let u = usage_of(&tu, self.first_usage.as_ref());
                if self.direct {
                    if let (Some(c), true) = (self.agent().and_then(|a| a.conversation), u.window > 0 && u.context > 0) {
                        crate::ai::claude_plan::usage::note_context_now(c, crate::ai::claude_plan::usage::Fill { used: u.context, window: u.window, known: true });
                    }
                }
                let n = self.n;
                let kept = u.clone();
                if let Some(agent) = store::touch(&self.id, |j| {
                    if let Some(t) = j.turn_mut(n) {
                        t.usage = Some(kept);
                    }
                }) {
                    runner::emit(&AgentEvent { usage: Some(u.clone()), ..AgentEvent::at(&agent, n) });
                }
                self.usage = Some(u);
                None
            }
            "account/rateLimits/updated" => {
                limits::heard(params);
                None
            }
            "error" => {
                if !params.get("willRetry").and_then(Value::as_bool).unwrap_or(false) {
                    self.error = params.pointer("/error/message").and_then(Value::as_str).map(str::to_string);
                }
                None
            }
            "turn/completed" => {
                let t = &params["turn"];
                if !self.turn_id.is_empty() && t.get("id").and_then(Value::as_str).is_some_and(|i| i != self.turn_id) {
                    return None;
                }
                Some(self.ended(t))
            }
            _ => None,
        }
    }

    /// The turn's end, from its `turn`.
    fn ended(&self, t: &Value) -> Outcome {
        let message = t.pointer("/error/message").and_then(Value::as_str).map(str::to_string).or_else(|| self.error.clone());
        let info = t.pointer("/error/codexErrorInfo");
        let info_word = info.and_then(|i| i.as_str().map(str::to_string).or_else(|| i.as_object().and_then(|o| o.keys().next().cloned()))).unwrap_or_default();
        match t.get("status").and_then(Value::as_str).unwrap_or("") {
            "completed" => Outcome { status: Status::Done, error: None, problem: None },
            "interrupted" if self.interrupted => Outcome { status: Status::Stopped, error: None, problem: None },
            _ if info_word.to_lowercase().contains("usagelimit") => {
                // The plan's limit: when it resets, and the chat carries on then.
                let resets = limits::read(true).and_then(|l| l.resets_at());
                let words = resets.map_or_else(|| "You've reached your ChatGPT plan's usage limit.".to_string(), |at| format!("You've reached your ChatGPT plan's usage limit (resets at {}).", crate::ai::claude_code::events::resets_words(at, &chrono::Local::now())));
                if let (true, Some(at)) = (self.direct, resets) {
                    super::carry_on::on_limit(&self.id, at);
                }
                Outcome { status: Status::Failed, error: Some(words.clone()), problem: Some(ProblemNote { kind: "rateLimited".into(), message: words, resets_at: resets }) }
            }
            _ if info_word.to_lowercase().contains("unauthorized") => {
                let words = "Codex's sign-in has ended. Run codex login in a terminal and sign in with ChatGPT, then try again.".to_string();
                cli::forget();
                Outcome { status: Status::Failed, error: Some(words.clone()), problem: Some(ProblemNote { kind: "codexSignedOut".into(), message: words, resets_at: None }) }
            }
            _ => Outcome { status: Status::Failed, error: Some(message.unwrap_or_else(|| "Codex couldn't finish the task.".into())), problem: None },
        }
    }

    /// **Codex asks Yap something**: an approval as Yap's card, a question
    /// left to the chat (said so), anything else refused.
    fn asked(&mut self, client: &mut rpc::Client, run: &claude_live::RunHandle, rid: &Value, method: &str, params: &Value) {
        let reason = params.get("reason").and_then(Value::as_str).unwrap_or("").to_string();
        let (tool, input) = match method {
            "item/commandExecution/requestApproval" => ("Bash", json!({ "command": params.get("command").and_then(Value::as_str).unwrap_or(""), "description": reason })),
            "item/fileChange/requestApproval" => {
                let item = params.get("itemId").and_then(Value::as_str).unwrap_or("");
                let file = self.changes.get(item).and_then(|f| f.first().cloned()).unwrap_or_default();
                ("Edit", json!({ "file_path": file, "description": reason }))
            }
            "item/permissions/requestApproval" => ("Bash", json!({ "command": "", "description": if reason.is_empty() { "More access than the chat's Mode gives".to_string() } else { reason } })),
            "item/tool/requestUserInput" | "mcpServer/elicitation/request" => {
                tracing::info!(id = %self.id, method, "Codex: a question for the user; left to the chat");
                let answer = if method == "mcpServer/elicitation/request" { json!({ "action": "decline" }) } else { json!({ "answers": {} }) };
                let _ = client.respond(rid, answer);
                return;
            }
            _ => {
                tracing::info!(id = %self.id, method, "Codex: a request Yap doesn't take");
                let _ = client.refuse(rid, "Yap doesn't take this request.");
                return;
            }
        };
        if let Some(agent) = self.agent() {
            runner::emit(&AgentEvent { step: Some("Waiting for you to allow a step".into()), ..AgentEvent::at(&agent, self.n) });
        }
        let allowed = run.ask(tool, input);
        tracing::info!(id = %self.id, method, allowed, "Codex: an approval answered");
        let _ = client.respond(rid, json!({ "decision": if allowed { "accept" } else { "decline" } }));
    }
}

/// **The turn's end**, saved and said (the runner's `finish`'s twin).
fn finish(id: &str, n: u32, status: Status, text: String, error: Option<String>, problem: Option<ProblemNote>, usage: Option<super::usage::TurnUsage>) -> (Status, u32) {
    let now = store::now_secs();
    let kept = (!text.is_empty()).then(|| super::words::keep(id, n, &text));
    let mut stopped_todos = None;
    let agent = store::update(id, |j| {
        j.status = status;
        j.ended_ts = now;
        if let Some(k) = &kept {
            j.text = k.text.clone();
        }
        j.error = error.clone();
        if problem.is_some() {
            j.problem = problem.clone();
        }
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
                let left: Vec<super::steps::Todo> = t.todos.iter().map(|x| if x.status == "in_progress" { super::steps::Todo { status: super::steps::TODO_STOPPED.to_string(), ..x.clone() } } else { x.clone() }).collect();
                t.todos = left.clone();
                stopped_todos = Some(left);
            }
        }
    });
    // Its tokens, counted with the day's AI use as the ChatGPT plan's (no price: it's the plan).
    if let (Some(u), Some(a)) = (usage.as_ref(), agent.as_ref()) {
        let shaped = json!({ "usage": { "input_tokens": u.input + u.cache_read, "input_tokens_details": { "cached_tokens": u.cache_read }, "output_tokens": u.output } });
        crate::ai::usage::record_response(&crate::ai::usage::Call { provider: crate::ai::chatgpt::PROVIDER, model: &a.model, base_url: "codex://plan", turn: true, feature: None }, &shaped, None, None);
    }
    if !problem.as_ref().is_some_and(|p| p.kind == "rateLimited") {
        super::carry_on::went_on(id);
    }
    tracing::info!(id, turn = n, status = status.word(), "Codex: a turn ended");
    if let Some(agent) = agent {
        let said = agent.turn_list.iter().find(|t| t.n == n).map(|t| t.text.clone()).unwrap_or_default();
        runner::emit(&AgentEvent { text: Some(said).filter(|t| !t.is_empty()).or(error), cost: Some(agent.cost), problem: agent.problem.clone(), usage, todos: stopped_todos, ..AgentEvent::at(&agent, n) });
    }
    (status, n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpt_models_go_to_codex_and_every_other_to_claude_code() {
        assert_eq!(engine_of_model("gpt-6.3-astra"), ENGINE);
        assert_eq!(engine_of_model("openai/gpt-6-luna"), ENGINE);
        assert_eq!(engine_of_model("claude-opus-5-5"), "");
        assert_eq!(engine_of_model(""), "");
    }

    #[test]
    fn the_chats_mode_as_codexs_sandbox_and_approvals() {
        assert_eq!(policy(Mode::Bypass, false), ("never", "danger-full-access", "user"));
        assert_eq!(policy(Mode::Auto, false), ("on-request", "workspace-write", "auto_review"));
        assert_eq!(policy(Mode::AcceptEdits, false), ("on-request", "workspace-write", "user"));
        assert_eq!(policy(Mode::Manual, false), ("on-request", "read-only", "user"));
        assert_eq!(policy(Mode::Plan, false), ("never", "read-only", "user"));
        // A read-only turn reads only, whatever the Mode.
        assert_eq!(policy(Mode::Bypass, true), ("never", "read-only", "user"));
    }

    #[test]
    fn each_item_is_a_step_in_the_threads_words() {
        let cmd = json!({ "type": "commandExecution", "id": "i1", "command": "npm test" });
        assert_eq!(step_of(&cmd, false), Some(Step { line: "Running npm test".into(), done: false, files: vec![], command: Some("npm test".into()) }));
        assert_eq!(step_of(&cmd, true).unwrap().line, "Ran npm test");
        let edit = json!({ "type": "fileChange", "id": "i2", "changes": [{ "path": "src/beds.js", "kind": { "type": "update" }, "diff": "" }] });
        assert_eq!(step_of(&edit, true), Some(Step { line: "Edited beds.js".into(), done: true, files: vec!["src/beds.js".into()], command: None }));
        let two = json!({ "type": "fileChange", "changes": [{ "path": "a.md" }, { "path": "b.md" }] });
        assert_eq!(step_of(&two, false).unwrap().line, "Editing 2 files");
        assert_eq!(step_of(&json!({ "type": "mcpToolCall", "server": "yap", "tool": "message_chat" }), false).unwrap().line, "Using message_chat");
        assert_eq!(step_of(&json!({ "type": "webSearch", "query": "frost dates" }), true).unwrap().line, "Searched the web for frost dates");
        assert_eq!(step_of(&json!({ "type": "collabAgentToolCall", "tool": "spawnAgent", "prompt": "Check the tests" }), false).unwrap().line, "Starting a helper: Check the tests");
        // Its words and its thinking aren't steps.
        assert_eq!(step_of(&json!({ "type": "agentMessage", "text": "Done." }), true), None);
        assert_eq!(step_of(&json!({ "type": "reasoning" }), false), None);
    }

    #[test]
    fn its_plan_is_the_turns_to_do_list() {
        let todos = todos_of(&json!({ "plan": [{ "step": "Read the beds", "status": "completed" }, { "step": "Write the plan", "status": "inProgress" }, { "step": "Test", "status": "pending" }, { "step": " ", "status": "pending" }] }));
        assert_eq!(todos.iter().map(|t| (t.content.as_str(), t.status.as_str())).collect::<Vec<_>>(), [("Read the beds", "completed"), ("Write the plan", "in_progress"), ("Test", "pending")]);
    }

    #[test]
    fn what_a_turn_used_is_its_own_not_the_threads() {
        // The thread had 1,000 in and 100 out before; this turn's two calls add 600 in (400 cached) and 50 out.
        let first = json!({ "total": { "inputTokens": 1300, "cachedInputTokens": 200, "outputTokens": 120, "cacheWriteInputTokens": 0 }, "last": { "inputTokens": 300, "cachedInputTokens": 200, "outputTokens": 20 }, "modelContextWindow": 1050000 });
        let now = json!({ "total": { "inputTokens": 1600, "cachedInputTokens": 400, "outputTokens": 150, "cacheWriteInputTokens": 0 }, "last": { "inputTokens": 300, "cachedInputTokens": 200, "outputTokens": 30 }, "modelContextWindow": 1050000 });
        let u = usage_of(&now, Some(&first));
        assert_eq!((u.input, u.cache_read, u.output, u.context, u.window), (200, 400, 50, 330, 1_050_000));
    }

    #[test]
    fn it_is_told_where_it_is_and_who_it_may_talk_to() {
        let s = instructions("garden-planner", false, true);
        assert!(s.contains("garden-planner") && s.contains("message_chat") && s.contains("Claude"));
        assert!(!instructions("garden-planner", false, false).contains("message_chat"));
        assert!(instructions("garden-planner", true, false).contains("Plan mode"));
    }
}
