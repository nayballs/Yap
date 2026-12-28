//! `yap.exe fake-claude <script.jsonl> [Claude Code's arguments…]` (debug
//! builds): a stand-in for Claude Code that replays a script, for tests.
//! Point `YAP_CLAUDE_EXE` at `yap.exe` and set `YAP_CLAUDE_ARGS_PREFIX` to
//! `["fake-claude","<script.jsonl>"]`, and Yap drives it as it would the
//! real one (`cli.rs`).
//!
//! **The script**, one JSON object a line (blank lines and `//` comments
//! skipped). A line is printed as it is, with `{{session_id}}` (from
//! `--session-id` / `--resume`, else a new one — a new one with
//! `--fork-session`, as Claude Code), `{{user_text}}` (the words
//! of the user message the turn started with), `{{notes}}` (those of the
//! messages taken in while it worked, joined with "; "), `{{user_pictures}}`
//! (how many pictures the turn's messages came with: its first and each
//! one taken in since), `{{cwd}}` and `{{mcp_id}}` (the `data.id` of the
//! last `_mcp` call's answer in the tool loop's shape — a document's note
//! id, for the next call to name; also filled in an `_mcp` line's own
//! arguments) filled in, JSON-escaped. A line whose
//! first key starts with `_` is an instruction:
//!
//! - `{"_wait_user":true}`: wait for the next user message on stdin (one
//!   sent earlier counts). stdin closed: the fake exits 0, as Claude Code
//!   does. `{"_wait_user":{"local":true}}`: the message is a command Claude
//!   Code runs itself (`/cost`, `/clear`…: its result says `local_command`),
//!   taken in with no echo, as 2.1.296 takes one.
//! - `{"_sleep_ms":N}`: wait N ms (an interrupt still answered).
//! - `{"_hook":{"event":"PreToolUse","input":{…}}}`: POST `input` (with
//!   `session_id`, `hook_event_name` and `cwd` added when missing) to every
//!   http hook for that event in the `--settings` it was given whose matcher
//!   fits `input.tool_name`, with the hook's headers (`$VAR` / `${VAR}` for
//!   the variables in its `allowedEnvVars`). Prints a `system/hook_response`
//!   per hook, `output` the reply's body.
//! - `{"_mcp":{"tool":"approve","arguments":{…},"server":"yap"}}`: call a
//!   tool of the http MCP server named in `--mcp-config` (`server`, else the
//!   first): `initialize`, `notifications/initialized`, `tools/call`, with
//!   its headers (`${VAR}` / `${VAR:-default}` from the environment, as
//!   Claude Code does). Prints `{"type":"system","subtype":"fake_mcp",
//!   "server":…,"tool":…,"response":<the JSON-RPC response>|null,"error":…}`.
//!   With `"result_for":"<tool_use id>"`, then also the call's answer as
//!   Claude Code hands it to the model: a `user` message with that id's
//!   `tool_result` (the answer's text blocks, its image content as image
//!   blocks, its `isError`). With `"dump":"<file>"`, a line appended to that
//!   file with what the call gave (its content's blocks: text whole, an
//!   image's type and size, never its data), for an e2e spec. With
//!   `"list":true` in place of a tool, `tools/list` instead: the dump has
//!   each tool's name and `readOnlyHint` (what a session was offered).
//! - `{"_for":"chat"}` (or `"agent"`, `"helper"`, `"ask"`, `"all"`): the
//!   lines up to the next `_for` play only in a process of that kind —
//!   `agent` started with `--permission-prompt-tool` (an agent's run), `chat`
//!   with an `--mcp-config` but no prompt tool (a plan chat's session),
//!   `helper` with neither and the web's tools (a research's helper), `ask`
//!   with no tools (one question) — so one script plays a plan chat, the
//!   agent it starts and the report's question. `all` (as from the top):
//!   every kind.
//! - `{"_if_text":"words"}`: the lines up to the next `_if_text` play only
//!   in a turn whose user message has those words (`{"_if_text":""}`: every
//!   turn again) — so one script plays a Code chat and the side chat it
//!   starts (`agents/linked.rs`), each its own part, by what it was sent.
//!   Keep `_wait_user` outside them: the message is read there.
//! - `{"_dump_args":true}`: prints `{"type":"system","subtype":"fake_args",
//!   "args":[…],"cwd":…,"pid":…,"user_text":…,"user_pictures":[…]}` (its
//!   process id, and the last user message's words: after a `_wait_user`,
//!   which process served which call; the pictures the turn's messages came
//!   with, each its type and size, never its data).
//!   `{"_dump_args":"<file>"}`: and appends that
//!   line to the file (an e2e spec reads a plan chat's launch there, or an
//!   agent's turns' arguments: `--session-id`, then `--resume`).
//! - `{"_dump_env":["ANTHROPIC_API_KEY",…]}`: prints `{"type":"system",
//!   "subtype":"fake_env","present":{"ANTHROPIC_API_KEY":false,…}}` (never a
//!   value).
//! - `{"_exit_if_arg":{"arg":"--resume-session-at","stderr":"…","code":1}}`
//!   (anywhere in the script): a process started with that argument prints
//!   `stderr` and exits with `code` at once, before anything else — a
//!   Claude Code that doesn't take a flag ("error: unknown option '…'"), or
//!   one that refuses it (a Rewind's branch point it can't find).
//! - `{"_context":{"usage":{…},"markdown":"…","turns":0,"cost":0,"dump":"<file>"}}`
//!   (anywhere in the script): a process started with `/context` as its
//!   prompt (a Code chat's summary: `agents/context.rs`) answers as Claude
//!   Code does, itself, before anything else — its `system/init`, an
//!   assistant message with `usage` as its `context_usage` (left out when
//!   missing) and `markdown` as its text, and a result (`markdown`, at
//!   `turns` and `cost`: 0, a local command's) — then exits. `dump`: a line
//!   appended there with its arguments, folder and whether it would have
//!   kept a transcript (`persist`). Without `_context`: an empty answer.
//! - `{"_stderr":"text"}`: a line on stderr.
//! - `{"_write_file":{"path":"notes.md","text":"…"}}`: write a file inside
//!   the working folder — an agent's edit, which Claude Code's file
//!   checkpoints keep (below); with `"command":true`, what one of its
//!   commands wrote, which they don't.
//! - `{"_exit":N}`: exit with code N.
//! - `{"_usage":{…}}`: from now on, a `get_usage` control request is
//!   answered with this body (`control_response` / `success` / `response`:
//!   it, as 2.1.296 answers; `claude_code/usage.rs`). `{"_usage":null}`:
//!   refused again, as before any `_usage` (an older Claude Code).
//! - `{"_offers":{"commands":[…],"mcpServers":[…],"dump":"<file>"}}`
//!   (anywhere in the script): **a look** (a Code chat's + menu,
//!   `agents/menu.rs`: started with `YAP_CLAUDE_PROBE=1`) plays nothing of
//!   the script and answers the `initialize` control request with
//!   `{"commands": …}` and `mcp_status` with `{"mcpServers": …}`, as 2.1.296
//!   answers them, until stdin closes; `dump`: a line appended there with its
//!   arguments and folder. Without `_offers`, both are refused.
//! - `{"_compact":{"before":N,"after":N,"fail":"…","dump":"<file>","sleep_ms":N}}`
//!   (anywhere in the script): **`-p "/compact …" --resume <session>`** (a
//!   Code chat's `/compact`, `agents/slash.rs`) prints what 2.1.296 prints
//!   for a compaction — `status` compacting, `compact_result`, an init, a
//!   `compact_boundary` with `pre_tokens` / `post_tokens`, the summary and an
//!   empty result — or, with `fail`, `compact_result: "failed"` and its
//!   `compact_error`; `dump`: its arguments, folder and whether it would keep
//!   the session (`persist`). No turn.
//! - `{"_plugins":{"list":[…],"state":"<file>","dump":"<file>"}}` (anywhere
//!   in the script): **`plugin list --json`** prints `list` (or, once a switch
//!   wrote it, `state`'s), as `claude plugin list --json` does; **`plugin
//!   enable|disable <id> [--scope s]`** flips that plugin's `enabled` in
//!   `state` and appends its arguments to `dump`. Without `_plugins`: an
//!   empty list.
//!
//! **stdin** is read the whole time: user messages queue for `_wait_user`.
//! **One that comes while a turn works is taken into that turn at its next
//! tool call's end**, as 2.1.296 does (checked on the real one, 11 Nov
//! 2026: one `result` for both): after a script line that hands a
//! `tool_result` back, each message waiting joins the turn (`{{notes}}`).
//! With no tool call left it waits for the next `_wait_user`, a turn of its
//! own in the same process — Claude Code's too. Started with
//! `--replay-user-messages`, every user message is echoed back
//! (`"isReplay": true`) as it's taken in: the turn's first at its
//! `_wait_user`, a note at that tool call's end.
//! An interrupt control request is answered at once
//! (`control_response` / `success` / `{"still_queued":[]}`, as 2.1.296
//! does) and, mid-turn, ends the turn with the fake's own aborted result
//! (`subtype: "error_during_execution"`, `terminal_reason:
//! "aborted_streaming"`), the script skipping on to the next `_wait_user`.
//! `get_usage` is answered with the script's `_usage`, if it set one. Any
//! other control request gets an error response.
//!
//! **Its file checkpoints**, as Claude Code's (`CLAUDE_CODE_ENABLE_SDK_FILE_CHECKPOINTING`
//! set, the Agent SDK's file checkpointing): each user message echoed back
//! carries a `uuid`, a checkpoint; before an edit's `_write_file` changes a
//! file, it's kept (in `YAP_FAKE_CLAUDE_HISTORY`, else the temp folder's
//! `yap-fake-claude-history/<session>.jsonl`; never Claude Code's own), and
//! **`--resume <session> --rewind-files <uuid>`** puts every file an edit
//! changed since that message back (a file one made: deleted), prints
//! `Files rewound to state at message <uuid>` and exits — before anything
//! else, no turn. Without the variable: "File rewinding is not enabled",
//! exit 1; a message it has no checkpoint for: "No file checkpoint found for
//! this message", exit 1.
//!
//! **Its transcript**, as Claude Code saves a session: with
//! `YAP_FAKE_CLAUDE_TRANSCRIPTS=1` and a `CLAUDE_CONFIG_DIR` (a test's own
//! folder: never without both, so never the person's own `~/.claude`), each
//! user message is appended to
//! `<CLAUDE_CONFIG_DIR>/projects/<cwd, encoded>/<session>.jsonl`
//! (`transcripts::project_dir_name`), unless it was started with
//! `--no-session-persistence`.
//!
//! **Start-up**: `YAP_FAKE_CLAUDE_START_MS` waits that long before reading
//! or printing anything, as Claude Code's own start does (a plan scope's
//! warm spares are measured against it).
//!
//! **`--version`** prints `2.1.296 (Claude Code)` (`YAP_FAKE_CLAUDE_VERSION`
//! for another); **`auth status`** prints a signed-in status
//! (`YAP_FAKE_CLAUDE_LOGGED_IN=0`: signed out, exit 1;
//! `YAP_FAKE_CLAUDE_SIGNED_IN_FILE=<path>`: signed in while that file is
//! there, so a test signs out and in again); **`auth login`**
//! says it signed in. Example scripts: `fixtures/fake/`; every recording in
//! `fixtures/<version>/` replays too.

mod http;

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, Write};
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError};
use std::time::{Duration, Instant};

use serde_json::{json, Map, Value};

/// `yap.exe fake-claude …`'s entry: `args` are what follows `fake-claude`.
pub fn main(args: Vec<String>) -> i32 {
    let Some((script_path, claude_args)) = args.split_first() else {
        eprintln!("usage: yap.exe fake-claude <script.jsonl> [Claude Code's arguments…]");
        return 2;
    };
    if claude_args.iter().any(|a| a == "--version" || a == "-v") {
        let version = std::env::var("YAP_FAKE_CLAUDE_VERSION").unwrap_or_else(|_| "2.1.296".into());
        println!("{version} (Claude Code)");
        return 0;
    }
    if claude_args.first().is_some_and(|a| a == "auth") {
        return match claude_args.get(1).map(String::as_str) {
            Some("status") => {
                // (`YAP_FAKE_CLAUDE_SIGNED_IN_FILE`: signed in while that file is there — a test signs
                // out and in again partway through.)
                let signed_in = match std::env::var("YAP_FAKE_CLAUDE_SIGNED_IN_FILE") {
                    Ok(f) if !f.trim().is_empty() => std::path::Path::new(f.trim()).exists(),
                    _ => std::env::var("YAP_FAKE_CLAUDE_LOGGED_IN").map_or(true, |v| v.trim() != "0"),
                };
                let method = if signed_in { "claude.ai" } else { "none" };
                println!("{}", json!({"loggedIn": signed_in, "authMethod": method, "apiProvider": "firstParty"}));
                if signed_in {
                    0
                } else {
                    1
                }
            }
            Some("login") => {
                println!("fake-claude: signed in");
                0
            }
            _ => {
                eprintln!("fake-claude: unknown auth command");
                2
            }
        };
    }
    let script = match std::fs::read_to_string(script_path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("fake-claude: can't read the script: {e}");
            return 2;
        }
    };
    // `/context`: Claude Code's own answer, no turn (`_context`).
    if claude_args.iter().any(|a| a == "/context") {
        return context_answer(&script, claude_args);
    }
    // `-p "/compact …" --resume <session>`: Claude Code's own compaction, no turn (`_compact`).
    if claude_args.iter().any(|a| a == "/compact" || a.starts_with("/compact ")) {
        return compact_answer(&script, claude_args);
    }
    // `plugin list --json`, `plugin enable|disable <id>` (`_plugins`).
    if claude_args.first().is_some_and(|a| a == "plugin" || a == "plugins") {
        return plugin_command(&script, &claude_args[1..]);
    }
    // A Code chat's + menu looking at what's offered (`_offers`): no turn.
    if std::env::var(crate::agents::menu::PROBE_VAR).is_ok_and(|v| v.trim() == "1") {
        return offers_answer(&script, claude_args);
    }
    // `--rewind-files <uuid>`: the session's files back to before that message, no turn.
    if let Some(at) = claude_args.iter().position(|a| a == "--rewind-files").and_then(|i| claude_args.get(i + 1)) {
        return rewind_files(claude_args, at);
    }
    // A Claude Code that doesn't take an argument, or refuses it: said and over at once (`_exit_if_arg`).
    for line in script.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line.trim()) else { continue };
        let Some(rule) = v.get("_exit_if_arg") else { continue };
        let arg = rule.get("arg").and_then(Value::as_str).unwrap_or_default();
        if !arg.is_empty() && claude_args.iter().any(|a| a == arg) {
            eprintln!("{}", rule.get("stderr").and_then(Value::as_str).unwrap_or_default());
            return rule.get("code").and_then(Value::as_i64).unwrap_or(1) as i32;
        }
    }
    let ctx = match Ctx::from_args(claude_args) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("fake-claude: {e}");
            return 2;
        }
    };
    // Claude Code's own start-up, simulated (`YAP_FAKE_CLAUDE_START_MS`):
    // nothing is read or printed until it's over (claude_plan/spare.rs'
    // measurements).
    if let Some(ms) = std::env::var("YAP_FAKE_CLAUDE_START_MS").ok().and_then(|v| v.trim().parse::<u64>().ok()).filter(|ms| *ms > 0) {
        std::thread::sleep(Duration::from_millis(ms.min(60_000)));
    }
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let stdin = std::io::stdin();
        for line in stdin.lock().lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    match play(&script, &ctx, rx, &mut out) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("fake-claude: {e}");
            1
        }
    }
}

/// **`/context`, answered** from the script's `_context` (see the module's
/// notes), as Claude Code answers a local command: no model, no cost.
fn context_answer(script: &str, args: &[String]) -> i32 {
    let rule = script.lines().filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok()).find_map(|v| v.get("_context").cloned()).unwrap_or(Value::Null);
    let ctx = Ctx::from_args(args).unwrap_or_default();
    if let Some(file) = rule.get("dump").and_then(Value::as_str) {
        let line = json!({"args": args, "cwd": ctx.cwd, "persist": ctx.persist});
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
            let _ = f.write_all(format!("{line}\n").as_bytes());
        }
    }
    let md = rule.get("markdown").and_then(Value::as_str).unwrap_or_default();
    let session = ctx.session_id.as_str();
    let mut said = json!({
        "type": "assistant",
        "message": {"id": super::session::new_session_id(), "model": "<synthetic>", "role": "assistant", "type": "message", "stop_reason": "end_turn", "usage": {"input_tokens": 0, "output_tokens": 0}, "content": [{"type": "text", "text": md}]},
        "parent_tool_use_id": null,
        "session_id": session,
        "local_command_run": {"command": "context", "args": ""},
    });
    if let Some(usage) = rule.get("usage").filter(|u| !u.is_null()) {
        said["context_usage"] = usage.clone();
    }
    let lines = [
        json!({"type": "system", "subtype": "init", "cwd": ctx.cwd, "session_id": session, "tools": [], "mcp_servers": [], "model": "<synthetic>", "slash_commands": ["context"], "apiKeySource": "none", "claude_code_version": "2.1.296"}),
        said,
        json!({"type": "result", "subtype": "success", "is_error": false, "num_turns": rule.get("turns").and_then(Value::as_u64).unwrap_or(0), "result": md, "session_id": session, "total_cost_usd": rule.get("cost").and_then(Value::as_f64).unwrap_or(0.0), "local_command": "context"}),
    ];
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    for l in lines {
        let _ = writeln!(out, "{l}");
    }
    let _ = out.flush();
    0
}

/// The script's first `key` instruction, anywhere in it.
fn rule_of(script: &str, key: &str) -> Value {
    script.lines().filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok()).find_map(|v| v.get(key).cloned()).unwrap_or(Value::Null)
}

/// A line appended to `file` (a spec's dump).
fn dump_line(file: Option<&str>, line: &Value) {
    let Some(file) = file.filter(|f| !f.is_empty()) else { return };
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
        let _ = f.write_all(format!("{line}\n").as_bytes());
    }
}

/// **`/compact`** from the script's `_compact` (`{before, after, fail?, dump?, sleep_ms?}`), as 2.1.296 answers it: the
/// status lines, its init, the boundary with its sizes, the summary and an empty result — or, with `fail`, a failed
/// one; `sleep_ms` first, a compaction that takes its time.
fn compact_answer(script: &str, args: &[String]) -> i32 {
    let rule = rule_of(script, "_compact");
    let ctx = Ctx::from_args(args).unwrap_or_default();
    dump_line(rule.get("dump").and_then(Value::as_str), &json!({"args": args, "cwd": ctx.cwd, "persist": ctx.persist}));
    if let Some(ms) = rule.get("sleep_ms").and_then(Value::as_u64) {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
    let session = ctx.session_id.as_str();
    let mut lines = vec![json!({"type": "system", "subtype": "status", "status": "compacting", "session_id": session})];
    if let Some(why) = rule.get("fail").and_then(Value::as_str) {
        lines.push(json!({"type": "system", "subtype": "status", "status": null, "compact_result": "failed", "compact_error": why, "session_id": session}));
    } else {
        let n = |k: &str, d: u64| rule.get(k).and_then(Value::as_u64).unwrap_or(d);
        lines.push(json!({"type": "system", "subtype": "status", "status": null, "compact_result": "success", "session_id": session}));
        lines.push(json!({"type": "system", "subtype": "init", "cwd": ctx.cwd, "session_id": session, "tools": [], "mcp_servers": [], "model": "<synthetic>", "apiKeySource": "none", "claude_code_version": "2.1.296"}));
        lines.push(json!({"type": "system", "subtype": "compact_boundary", "session_id": session, "compact_metadata": {"trigger": "manual", "pre_tokens": n("before", 50_000), "post_tokens": n("after", 3_000), "duration_ms": 1200}}));
        lines.push(json!({"type": "user", "message": {"role": "user", "content": "This session is being continued from a previous conversation…"}, "isSynthetic": true, "session_id": session}));
    }
    lines.push(json!({"type": "result", "subtype": "success", "is_error": false, "num_turns": 0, "result": "", "session_id": session, "total_cost_usd": 0}));
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    for l in lines {
        let _ = writeln!(out, "{l}");
    }
    let _ = out.flush();
    0
}

/// **A look** (`YAP_CLAUDE_PROBE=1`, a Code chat's + menu): `initialize`
/// and `mcp_status` answered from the script's `_offers`, nothing played,
/// until stdin closes.
fn offers_answer(script: &str, args: &[String]) -> i32 {
    let rule = rule_of(script, "_offers");
    let ctx = Ctx::from_args(args).unwrap_or_default();
    dump_line(rule.get("dump").and_then(Value::as_str), &json!({"args": args, "cwd": ctx.cwd}));
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    let stdin = std::io::stdin();
    for line in stdin.lock().lines().map_while(Result::ok) {
        let Ok(v) = serde_json::from_str::<Value>(line.trim()) else { continue };
        if v["type"] != "control_request" {
            continue;
        }
        let id = v["request_id"].clone();
        let body = match (v["request"]["subtype"].as_str(), rule.is_null()) {
            (Some("initialize"), false) => Some(json!({"commands": rule.get("commands").cloned().unwrap_or(json!([])), "output_style": "default"})),
            (Some("mcp_status"), false) => Some(json!({"mcpServers": rule.get("mcpServers").cloned().unwrap_or(json!([]))})),
            _ => None,
        };
        let answer = match body {
            Some(b) => json!({"type":"control_response","response":{"subtype":"success","request_id":id,"response":b}}),
            None => json!({"type":"control_response","response":{"subtype":"error","request_id":id,"error":"fake-claude doesn't do this control request"}}),
        };
        if writeln!(out, "{answer}").and_then(|_| out.flush()).is_err() {
            break;
        }
    }
    0
}

/// **`plugin …`** from the script's `_plugins`: `list --json` prints the
/// list; `enable|disable <id>` flips it in `state` and dumps its arguments.
fn plugin_command(script: &str, args: &[String]) -> i32 {
    let rule = rule_of(script, "_plugins");
    let state = rule.get("state").and_then(Value::as_str).filter(|s| !s.is_empty()).map(std::path::PathBuf::from);
    let list = || -> Vec<Value> {
        state
            .as_ref()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .and_then(|t| serde_json::from_str::<Vec<Value>>(&t).ok())
            .unwrap_or_else(|| rule.get("list").and_then(Value::as_array).cloned().unwrap_or_default())
    };
    match args.first().map(String::as_str) {
        Some("list") => {
            println!("{}", serde_json::to_string_pretty(&Value::Array(list())).unwrap_or_else(|_| "[]".into()));
            0
        }
        Some(how @ ("enable" | "disable")) => {
            dump_line(rule.get("dump").and_then(Value::as_str), &json!({"args": args}));
            let Some(id) = args.get(1) else {
                eprintln!("error: missing required argument 'plugin'");
                return 1;
            };
            let mut all = list();
            let Some(p) = all.iter_mut().find(|p| p["id"].as_str() == Some(id.as_str())) else {
                eprintln!("Plugin \"{id}\" not found");
                return 1;
            };
            p["enabled"] = json!(how == "enable");
            if let Some(f) = &state {
                let _ = std::fs::write(f, serde_json::to_string(&all).unwrap_or_default());
            }
            println!("{}", json!({"ok": true, "plugin": id, "enabled": how == "enable"}));
            0
        }
        _ => {
            eprintln!("fake-claude: unknown plugin command");
            2
        }
    }
}

/// What the fake was started with.
#[derive(Clone, Debug, Default)]
pub struct Ctx {
    pub session_id: String,
    pub cwd: String,
    /// Claude Code's arguments, as given.
    pub args: Vec<String>,
    /// `--settings` (a file, or JSON).
    pub settings: Option<Value>,
    /// `--mcp-config`'s servers, merged (`{name: config}`).
    pub mcp_servers: Map<String, Value>,
    /// Variables to read instead of the environment (tests).
    pub vars: Option<HashMap<String, String>>,
    /// Started without `--no-session-persistence`: a transcript is kept
    /// (when the test asks for one: [`Ctx::transcript`]).
    pub persist: bool,
    /// Started with `--replay-user-messages`: each user message echoed
    /// back as it's taken in.
    pub replay: bool,
}

impl Ctx {
    pub fn from_args(args: &[String]) -> Result<Ctx, String> {
        let mut ctx = Ctx {
            args: args.to_vec(),
            cwd: std::env::current_dir().map(|d| d.display().to_string()).unwrap_or_default(),
            persist: !args.iter().any(|a| a == "--no-session-persistence"),
            replay: args.iter().any(|a| a == "--replay-user-messages"),
            ..Default::default()
        };
        let mut i = 0;
        while i < args.len() {
            let flag = args[i].as_str();
            let value = args.get(i + 1);
            match (flag, value) {
                ("--session-id" | "--resume" | "-r", Some(v)) => {
                    ctx.session_id = v.clone();
                    i += 1;
                }
                ("--settings", Some(v)) => {
                    ctx.settings = Some(json_or_file(v)?);
                    i += 1;
                }
                ("--mcp-config", _) => {
                    // Variadic: every value up to the next flag.
                    while let Some(v) = args.get(i + 1).filter(|v| !v.starts_with('-')) {
                        let config = json_or_file(v)?;
                        if let Some(servers) = config.get("mcpServers").and_then(Value::as_object) {
                            ctx.mcp_servers.extend(servers.clone());
                        }
                        i += 1;
                    }
                }
                _ => {}
            }
            i += 1;
        }
        // `--fork-session` (a Rewind, a Fork from here): a new session of its own, as Claude Code's.
        if ctx.session_id.is_empty() || args.iter().any(|a| a == "--fork-session") {
            ctx.session_id = super::session::new_session_id();
        }
        Ok(ctx)
    }

    fn var(&self, name: &str) -> Option<String> {
        match &self.vars {
            Some(vars) => vars.get(name).cloned(),
            None => std::env::var(name).ok(),
        }
    }

    /// Where this session's transcript goes, as Claude Code files it: only
    /// with `YAP_FAKE_CLAUDE_TRANSCRIPTS=1` and a `CLAUDE_CONFIG_DIR`, and
    /// never under `--no-session-persistence`.
    pub fn transcript(&self) -> Option<std::path::PathBuf> {
        if !self.persist || self.var("YAP_FAKE_CLAUDE_TRANSCRIPTS").is_none_or(|v| v.trim() != "1") {
            return None;
        }
        let config = self.var("CLAUDE_CONFIG_DIR").filter(|v| !v.trim().is_empty())?;
        Some(std::path::Path::new(&config).join("projects").join(super::transcripts::project_dir_name(&self.cwd)).join(format!("{}.jsonl", self.session_id)))
    }

    /// What kind of run this is, for `_for`: "agent" (a permission prompt
    /// tool), "chat" (an MCP server, no prompt tool), "helper" (neither, the
    /// web's tools: a research's helper, chat/research/helpers.rs) or "ask"
    /// (no tools).
    pub fn kind(&self) -> &'static str {
        if self.args.iter().any(|a| a == "--permission-prompt-tool") {
            "agent"
        } else if self.args.iter().any(|a| a == "--mcp-config") {
            "chat"
        } else if self.args.windows(2).any(|w| w[0] == "--tools" && w[1].contains("WebSearch")) {
            "helper"
        } else {
            "ask"
        }
    }
}

fn json_or_file(v: &str) -> Result<Value, String> {
    let text = if v.trim_start().starts_with('{') {
        v.to_string()
    } else {
        std::fs::read_to_string(v).map_err(|e| format!("can't read {v}: {e}"))?
    };
    serde_json::from_str(&text).map_err(|e| format!("not JSON ({v}): {e}"))
}

/// Play `script`: `input` is stdin's lines (closed: stdin closed). The exit
/// code.
pub fn play(script: &str, ctx: &Ctx, input: Receiver<String>, out: &mut dyn Write) -> Result<i32, String> {
    let mut p = Player { ctx, input, out, queue: VecDeque::new(), user_text: String::new(), notes: Vec::new(), pictures: Vec::new(), in_turn: false, skipping: false, closed: false, hooks: 0, usage: None, checkpoint: None, kept: std::collections::HashSet::new(), mcp_id: None };
    // `_for`: the kind of run the lines play in (`None`: every kind).
    let kind = ctx.kind();
    let mut part: Option<String> = None;
    // `_if_text`: the words the turn's user message must have for the lines to play (`None`: every turn).
    let mut when: Option<String> = None;
    for raw in script.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        p.drain()?;
        let v: Value = serde_json::from_str(line).map_err(|e| format!("a script line isn't JSON: {e}"))?;
        let control = v.as_object().and_then(|o| o.iter().next()).filter(|(k, _)| k.starts_with('_'));
        if let Some(("_for", arg)) = control.map(|(k, a)| (k.as_str(), a)) {
            part = arg.as_str().filter(|s| *s != "all").map(str::to_string);
            continue;
        }
        if part.as_deref().is_some_and(|p| p != kind) {
            continue;
        }
        if let Some(("_if_text", arg)) = control.map(|(k, a)| (k.as_str(), a)) {
            when = arg.as_str().filter(|s| !s.is_empty()).map(str::to_string);
            continue;
        }
        if when.as_deref().is_some_and(|w| !p.user_text.contains(w)) {
            continue;
        }
        if p.skipping && control.is_none_or(|(k, _)| k != "_wait_user") {
            continue;
        }
        match control {
            Some((key, arg)) => {
                // An `_mcp` call may name an earlier one's answer (`{{mcp_id}}`).
                let filled = (key == "_mcp").then(|| serde_json::from_str::<Value>(&p.fill(line)).ok()).flatten();
                let arg = filled.as_ref().map_or(arg, |f| &f["_mcp"]);
                if let Some(code) = p.instruction(key, arg)? {
                    return Ok(code);
                }
            }
            None => {
                let text = p.fill(line);
                p.print(&text)?;
                if v["type"] == "result" {
                    p.in_turn = false;
                } else if hands_a_tool_result_back(&v) {
                    p.tool_call_ended()?;
                }
            }
        }
    }
    Ok(0)
}

struct Player<'a> {
    ctx: &'a Ctx,
    input: Receiver<String>,
    out: &'a mut dyn Write,
    /// User messages not yet waited for: their words, and their pictures
    /// (each its type and size).
    queue: VecDeque<(String, Vec<Value>)>,
    /// The user message the turn started with.
    user_text: String,
    /// The ones taken in while it worked.
    notes: Vec<String>,
    /// The pictures the turn's messages came with (its first, then each
    /// note's): `{"type","bytes"}`.
    pictures: Vec<Value>,
    in_turn: bool,
    /// Interrupted: skip to the next `_wait_user`.
    skipping: bool,
    closed: bool,
    hooks: u32,
    /// What `get_usage` answers (`_usage`); none: refused.
    usage: Option<Value>,
    /// The latest checkpoint (a message echoed back with file checkpoints
    /// on), and the files an edit has kept since it.
    checkpoint: Option<String>,
    kept: std::collections::HashSet<String>,
    /// The `data.id` of the last `_mcp` call's answer (`{{mcp_id}}`).
    mcp_id: Option<u64>,
}

impl Player<'_> {
    fn print(&mut self, line: &str) -> Result<(), String> {
        writeln!(self.out, "{line}").and_then(|_| self.out.flush()).map_err(|e| format!("stdout closed: {e}"))
    }

    fn fill(&self, line: &str) -> String {
        line.replace("{{session_id}}", &self.ctx.session_id)
            .replace("{{user_text}}", &json_inner(&self.user_text))
            .replace("{{notes}}", &json_inner(&self.notes.join("; ")))
            .replace("{{user_pictures}}", &self.pictures.len().to_string())
            .replace("{{cwd}}", &json_inner(&self.ctx.cwd))
            .replace("{{mcp_id}}", &self.mcp_id.map(|n| n.to_string()).unwrap_or_default())
    }

    /// A user message echoed back as it's taken in (`--replay-user-messages`).
    fn replay(&mut self, text: &str) -> Result<(), String> {
        if !self.ctx.replay {
            return Ok(());
        }
        let uuid = super::session::new_session_id();
        if checkpoints_on() {
            history_add(&self.ctx.session_id, &json!({ "checkpoint": uuid }));
            self.checkpoint = Some(uuid.clone());
        }
        let line = json!({"type":"user","message":{"role":"user","content":[{"type":"text","text":text}]},"parent_tool_use_id":null,"session_id":self.ctx.session_id,"isReplay":true,"uuid":uuid});
        self.print(&line.to_string())
    }

    /// **A tool call's end**: the user messages that came while the turn
    /// worked join it now, as 2.1.296 takes them — never a turn of their own.
    /// A command ("/cost", "/clear …") never joins: Claude Code runs it as a
    /// turn of its own after (2.1.296, 18 Nov 2026), it and what came after it.
    fn tool_call_ended(&mut self) -> Result<(), String> {
        self.drain()?;
        while self.in_turn {
            if self.queue.front().is_some_and(|(text, _)| text.trim_start().starts_with('/')) {
                break;
            }
            let Some((text, pictures)) = self.queue.pop_front() else { break };
            self.record(&text);
            self.replay(&text)?;
            self.notes.push(text);
            self.pictures.extend(pictures);
        }
        Ok(())
    }

    /// Answer whatever stdin has sent, without waiting.
    fn drain(&mut self) -> Result<(), String> {
        loop {
            match self.input.try_recv() {
                Ok(line) => self.take(&line)?,
                Err(TryRecvError::Empty) => return Ok(()),
                Err(TryRecvError::Disconnected) => {
                    self.closed = true;
                    return Ok(());
                }
            }
        }
    }

    /// One stdin line: a user message queued, a control request answered.
    fn take(&mut self, line: &str) -> Result<(), String> {
        let Ok(v) = serde_json::from_str::<Value>(line) else { return Ok(()) };
        match v["type"].as_str() {
            Some("user") => self.queue.push_back((user_words(&v), user_pictures(&v))),
            Some("control_request") => {
                let id = v["request_id"].clone();
                if v["request"]["subtype"] == "interrupt" {
                    let receipt = json!({"type":"control_response","response":{"subtype":"success","request_id":id,"response":{"still_queued":[]}}});
                    self.print(&receipt.to_string())?;
                    if self.in_turn {
                        self.in_turn = false;
                        self.skipping = true;
                        let aborted = json!({
                            "type": "result", "subtype": "error_during_execution", "is_error": true,
                            "terminal_reason": "aborted_streaming", "result": "", "errors": [],
                            "session_id": self.ctx.session_id, "total_cost_usd": 0, "num_turns": 1, "duration_ms": 0,
                            "usage": {"input_tokens": 0, "output_tokens": 0, "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0},
                            "permission_denials": []
                        });
                        self.print(&aborted.to_string())?;
                    }
                } else if let (Some("get_usage"), Some(body)) = (v["request"]["subtype"].as_str(), self.usage.as_ref()) {
                    let answer = json!({"type":"control_response","response":{"subtype":"success","request_id":id,"response":body}});
                    self.print(&answer.to_string())?;
                } else {
                    let refused = json!({"type":"control_response","response":{"subtype":"error","request_id":id,"error":"fake-claude doesn't do this control request"}});
                    self.print(&refused.to_string())?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Run an instruction; `Some(code)` to exit.
    fn instruction(&mut self, key: &str, arg: &Value) -> Result<Option<i32>, String> {
        match key {
            "_wait_user" => {
                self.skipping = false;
                // (A command Claude Code runs itself is never echoed.)
                let local = arg.get("local").and_then(Value::as_bool) == Some(true);
                loop {
                    if let Some((text, pictures)) = self.queue.pop_front() {
                        self.record(&text);
                        if !local {
                            self.replay(&text)?;
                        }
                        self.user_text = text;
                        self.pictures = pictures;
                        self.notes.clear();
                        self.in_turn = true;
                        return Ok(None);
                    }
                    if self.closed {
                        return Ok(Some(0));
                    }
                    match self.input.recv() {
                        Ok(line) => self.take(&line)?,
                        Err(_) => self.closed = true,
                    }
                }
            }
            "_sleep_ms" => {
                let until = Instant::now() + Duration::from_millis(arg.as_u64().unwrap_or(0));
                while !self.skipping {
                    let left = until.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        break;
                    }
                    if self.closed {
                        std::thread::sleep(left);
                        break;
                    }
                    match self.input.recv_timeout(left) {
                        Ok(line) => self.take(&line)?,
                        Err(RecvTimeoutError::Timeout) => break,
                        Err(RecvTimeoutError::Disconnected) => self.closed = true,
                    }
                }
            }
            "_hook" => {
                let event = arg["event"].as_str().unwrap_or("").to_string();
                for line in self.hooks(&event, &arg["input"]) {
                    self.print(&line)?;
                }
            }
            "_mcp" => {
                let mut handed_back = false;
                for line in self.mcp(arg) {
                    if let Some(id) = answered_id(&line) {
                        self.mcp_id = Some(id);
                    }
                    self.print(&line)?;
                    handed_back |= serde_json::from_str::<Value>(&line).is_ok_and(|v| hands_a_tool_result_back(&v));
                }
                if handed_back {
                    self.tool_call_ended()?;
                }
            }
            "_dump_args" => {
                // Its process id too: which process served which call (a
                // plan scope's spares, one call each).
                let line = json!({"type":"system","subtype":"fake_args","args":self.ctx.args,"cwd":self.ctx.cwd,"session_id":self.ctx.session_id,"pid":std::process::id(),"user_text":self.user_text,"user_pictures":self.pictures});
                // A path: the line appended to that file too, for a test
                // that can't read the run's stdout (an e2e spec). One write a
                // line: processes running at once (Research's helpers) never
                // interleave theirs, as `writeln!`'s several writes could.
                if let Some(file) = arg.as_str().filter(|f| !f.trim().is_empty()) {
                    let written = std::fs::OpenOptions::new().create(true).append(true).open(file).and_then(|mut f| f.write_all(format!("{line}\n").as_bytes()));
                    if let Err(e) = written {
                        eprintln!("fake-claude: couldn't write the arguments: {e}");
                    }
                }
                self.print(&line.to_string())?;
            }
            "_dump_env" => {
                let present: Map<String, Value> = arg
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(|name| (name.to_string(), Value::Bool(self.ctx.var(name).is_some_and(|v| !v.is_empty()))))
                    .collect();
                let line = json!({"type":"system","subtype":"fake_env","present":present,"session_id":self.ctx.session_id});
                self.print(&line.to_string())?;
            }
            "_stderr" => eprintln!("{}", arg.as_str().unwrap_or("")),
            "_write_file" => {
                // An agent's edit, as Claude Code's Edit tool makes it: `path`
                // relative to the working folder (never outside it).
                let rel = arg["path"].as_str().unwrap_or("");
                let safe = !rel.is_empty() && std::path::Path::new(rel).components().all(|c| matches!(c, std::path::Component::Normal(_)));
                if safe {
                    let path = std::path::Path::new(&self.ctx.cwd).join(rel);
                    // An edit's file kept first (once a checkpoint), as Claude Code's checkpoints do; never a command's.
                    let command = arg.get("command").and_then(Value::as_bool) == Some(true);
                    if let (false, Some(at)) = (command, self.checkpoint.clone()) {
                        let key = format!("{at}|{}", path.display());
                        if self.kept.insert(key) {
                            let before = std::fs::read_to_string(&path).ok();
                            history_add(&self.ctx.session_id, &json!({ "at": at, "path": path.display().to_string(), "before": before }));
                        }
                    }
                    if let Err(e) = std::fs::write(&path, arg["text"].as_str().unwrap_or("")) {
                        eprintln!("fake-claude: couldn't write {rel}: {e}");
                    }
                } else {
                    eprintln!("fake-claude: _write_file takes a path inside the working folder");
                }
            }
            "_exit" => return Ok(Some(arg.as_i64().unwrap_or(0) as i32)),
            "_usage" => self.usage = Some(arg.clone()).filter(|a| !a.is_null()),
            // (Read before anything plays: a look's answers, `plugin …`'s list.)
            "_offers" | "_plugins" | "_compact" | "_context" | "_exit_if_arg" => {}
            other => eprintln!("fake-claude: unknown instruction {other}"),
        }
        Ok(None)
    }

    /// A user message into the session's transcript, as Claude Code keeps
    /// one ([`Ctx::transcript`]).
    fn record(&self, text: &str) {
        let Some(path) = self.ctx.transcript() else { return };
        let line = json!({"type":"user","sessionId":self.ctx.session_id,"cwd":self.ctx.cwd,"message":{"role":"user","content":text}}).to_string();
        let wrote = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| {
            let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&path)?;
            f.write_all(format!("{line}\n").as_bytes())
        });
        if let Err(e) = wrote {
            eprintln!("fake-claude: couldn't keep the transcript: {e}");
        }
    }

    /// POST to the matching http hooks; a `hook_response` line each.
    fn hooks(&mut self, event: &str, input: &Value) -> Vec<String> {
        let ctx = self.ctx;
        let mut body = input.as_object().cloned().unwrap_or_default();
        body.entry("session_id").or_insert_with(|| json!(self.ctx.session_id));
        body.entry("hook_event_name").or_insert_with(|| json!(event));
        body.entry("cwd").or_insert_with(|| json!(self.ctx.cwd));
        let body = Value::Object(body).to_string();
        let tool = input["tool_name"].as_str().unwrap_or("");
        let groups = self.ctx.settings.as_ref().and_then(|s| s["hooks"][event].as_array().cloned()).unwrap_or_default();
        let mut lines = Vec::new();
        for group in groups.iter().filter(|g| matcher_fits(g["matcher"].as_str().unwrap_or(""), tool)) {
            for hook in group["hooks"].as_array().into_iter().flatten().filter(|h| h["type"] == "http") {
                self.hooks += 1;
                let allowed: Vec<String> =
                    hook["allowedEnvVars"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
                let headers = header_list(&hook["headers"], |s| expand(s, |name| allowed.iter().any(|a| a == name).then(|| ctx.var(name)).flatten(), false));
                let url = hook["url"].as_str().unwrap_or("");
                let (outcome, output, status) = match http::post(url, &headers, body.as_bytes(), |_| false) {
                    Ok(r) => (if (200..300).contains(&r.status) { "success" } else { "error" }, String::from_utf8_lossy(&r.body).into_owned(), r.status),
                    Err(e) => ("error", e, 0),
                };
                lines.push(
                    json!({
                        "type": "system", "subtype": "hook_response", "hook_id": format!("fake-hook-{}", self.hooks),
                        "hook_name": event, "hook_event": event, "output": output, "stdout": "", "stderr": "",
                        "exit_code": 0, "outcome": outcome, "http_status": status, "session_id": self.ctx.session_id
                    })
                    .to_string(),
                );
            }
        }
        lines
    }

    /// A tool call on the run's MCP server: the `fake_mcp` line, and with
    /// `result_for` the `tool_result` the model would get. With `dump`, a
    /// line appended to that file: the result's content blocks (an image's
    /// type and size, never its data; [`dumped`]).
    fn mcp(&self, arg: &Value) -> Vec<String> {
        let line = self.mcp_call(arg);
        let v: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
        if let Some(file) = arg["dump"].as_str().filter(|f| !f.trim().is_empty()) {
            let written = std::fs::OpenOptions::new().create(true).append(true).open(file).and_then(|mut f| f.write_all(format!("{}\n", dumped(&v)).as_bytes()));
            if let Err(e) = written {
                eprintln!("fake-claude: couldn't write the MCP call: {e}");
            }
        }
        let Some(id) = arg["result_for"].as_str() else { return vec![line] };
        let content = match (&v["response"]["result"], &v["response"]["error"], &v["error"]) {
            (r, _, _) if r.is_object() => Ok((tool_result_content(&r["content"]), r["isError"].as_bool().unwrap_or(false))),
            (_, e, _) if e.is_object() => Err(format!("MCP error {}: {}", e["code"], e["message"].as_str().unwrap_or(""))),
            (_, _, e) => Err(e.as_str().unwrap_or("The MCP call failed.").to_string()),
        };
        let (content, is_error) = content.unwrap_or_else(|text| (vec![json!({ "type": "text", "text": text })], true));
        let result = json!({
            "type": "user",
            "message": { "role": "user", "content": [{ "type": "tool_result", "tool_use_id": id, "content": content, "is_error": is_error }] },
            "parent_tool_use_id": null,
            "session_id": self.ctx.session_id,
        });
        vec![line, result.to_string()]
    }

    /// The call itself; the `fake_mcp` line.
    fn mcp_call(&self, arg: &Value) -> String {
        let list = arg["list"].as_bool() == Some(true);
        let tool = if list { "tools/list" } else { arg["tool"].as_str().unwrap_or("") };
        let named = arg["server"].as_str();
        let server = match named {
            Some(n) => self.ctx.mcp_servers.get(n).map(|s| (n.to_string(), s.clone())),
            None => self.ctx.mcp_servers.iter().next().map(|(n, s)| (n.clone(), s.clone())),
        };
        let (name, result) = match server {
            Some((name, config)) => {
                let r = if list {
                    mcp_request(&config, "tools/list", json!({}), |v| self.ctx.var(v))
                } else {
                    mcp_call(&config, tool, arg.get("arguments").cloned().unwrap_or(json!({})), |v| self.ctx.var(v))
                };
                (name, r)
            }
            None => (String::new(), Err("no such MCP server in --mcp-config".to_string())),
        };
        let (response, error) = match result {
            Ok(r) => (r, Value::Null),
            Err(e) => (Value::Null, Value::String(e)),
        };
        json!({"type":"system","subtype":"fake_mcp","server":name,"tool":tool,"response":response,"error":error,"session_id":self.ctx.session_id}).to_string()
    }
}

/// **The `data.id` an `_mcp` call's answer gave** (its `fake_mcp` line: the
/// result's first text block, in the tool loop's shape `{"success", "data":
/// {"id"…}}`), for `{{mcp_id}}`. Pure.
fn answered_id(line: &str) -> Option<u64> {
    let v: Value = serde_json::from_str(line).ok()?;
    if v["subtype"] != "fake_mcp" {
        return None;
    }
    let text = v["response"]["result"]["content"][0]["text"].as_str()?;
    serde_json::from_str::<Value>(text).ok()?["data"]["id"].as_u64()
}

/// **An MCP result's content as Claude Code hands it to the model** (2.1.296,
/// its MCP client): the text blocks' words joined into one text block, and
/// each image content (`{"type":"image","data","mimeType"}`) as an image
/// block (`{"type":"image","source":{"type":"base64","media_type","data"}}`)
/// in its place. Pure.
fn tool_result_content(content: &Value) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let mut words = String::new();
    for b in content.as_array().into_iter().flatten() {
        match b["type"].as_str() {
            Some("text") => words.push_str(b["text"].as_str().unwrap_or("")),
            Some("image") => {
                if !words.is_empty() {
                    out.push(json!({ "type": "text", "text": std::mem::take(&mut words) }));
                }
                out.push(json!({ "type": "image", "source": { "type": "base64", "media_type": b["mimeType"], "data": b["data"] } }));
            }
            _ => {}
        }
    }
    if !words.is_empty() || out.is_empty() {
        out.push(json!({ "type": "text", "text": words }));
    }
    out
}

/// **What an MCP call gave, for a test to read** (`_mcp`'s `dump`): the
/// tool, whether it failed, and its content — text whole, an image's type
/// and size in bytes (never its data). Pure.
fn dumped(v: &Value) -> Value {
    let result = &v["response"]["result"];
    // A `tools/list`: each tool's name and whether it only reads.
    if let Some(tools) = result["tools"].as_array() {
        let tools: Vec<Value> = tools.iter().map(|t| json!({ "name": t["name"], "readOnlyHint": t["annotations"]["readOnlyHint"] })).collect();
        return json!({ "tool": v["tool"], "isError": false, "tools": tools, "error": v["error"] });
    }
    let content: Vec<Value> = result["content"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|b| match b["type"].as_str() {
            Some("image") => {
                let data = b["data"].as_str().unwrap_or("");
                let bytes = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, data).map_or(0, |d| d.len());
                json!({ "type": "image", "mimeType": b["mimeType"], "bytes": bytes })
            }
            _ => json!({ "type": b["type"], "text": b["text"] }),
        })
        .collect();
    json!({ "tool": v["tool"], "isError": result["isError"].as_bool().unwrap_or(v["error"].is_string()), "content": content, "error": v["error"] })
}

/// A line that hands a tool's result back to the model: a tool call's end.
fn hands_a_tool_result_back(v: &Value) -> bool {
    v["type"] == "user" && v["message"]["content"].as_array().is_some_and(|blocks| blocks.iter().any(|b| b["type"] == "tool_result"))
}

/// A user message's words (its text blocks, joined).
fn user_words(v: &Value) -> String {
    match &v["message"]["content"] {
        Value::String(s) => s.clone(),
        Value::Array(blocks) => blocks.iter().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join(""),
        _ => String::new(),
    }
}

/// The pictures a user message came with (its image blocks): each its type
/// and how many bytes it is, never its data.
fn user_pictures(v: &Value) -> Vec<Value> {
    use base64::Engine as _;
    let Value::Array(blocks) = &v["message"]["content"] else { return Vec::new() };
    blocks
        .iter()
        .filter(|b| b["type"] == "image")
        .map(|b| {
            let bytes = base64::engine::general_purpose::STANDARD.decode(b["source"]["data"].as_str().unwrap_or("")).map(|d| d.len()).unwrap_or(0);
            json!({ "type": b["source"]["media_type"], "bytes": bytes })
        })
        .collect()
}

/// `s` escaped for the inside of a JSON string.
fn json_inner(s: &str) -> String {
    let quoted = Value::String(s.to_string()).to_string();
    quoted[1..quoted.len() - 1].to_string()
}

/// A hook group's matcher against a tool name: none, `""` or `*` fits
/// everything; otherwise a regex (`Edit|Write`) matched whole.
fn matcher_fits(matcher: &str, tool: &str) -> bool {
    let m = matcher.trim();
    if m.is_empty() || m == "*" {
        return true;
    }
    regex::Regex::new(&format!("^(?:{m})$")).is_ok_and(|re| re.is_match(tool))
}

fn header_list(headers: &Value, fill: impl Fn(&str) -> String) -> Vec<(String, String)> {
    headers
        .as_object()
        .map(|h| h.iter().filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), fill(v)))).collect())
        .unwrap_or_default()
}

/// `$VAR`, `${VAR}` (and with `defaults`, `${VAR:-default}`) filled in by
/// `lookup` (a variable it doesn't give: empty, or the default).
fn expand(s: &str, lookup: impl Fn(&str) -> Option<String>, defaults: bool) -> String {
    let re = regex::Regex::new(r"\$\{([A-Za-z_][A-Za-z0-9_]*)(?::-([^}]*))?\}|\$([A-Za-z_][A-Za-z0-9_]*)").expect("a fixed pattern");
    re.replace_all(s, |c: &regex::Captures| {
        let name = c.get(1).or_else(|| c.get(3)).map_or("", |m| m.as_str());
        let default = if defaults { c.get(2).map(|m| m.as_str().to_string()) } else { None };
        lookup(name).filter(|v| !v.is_empty()).or(default).unwrap_or_default()
    })
    .into_owned()
}

/// `initialize`, `notifications/initialized`, then `tools/call` on an http
/// MCP server: the call's JSON-RPC response.
fn mcp_call(config: &Value, tool: &str, arguments: Value, var: impl Fn(&str) -> Option<String>) -> Result<Value, String> {
    mcp_request(config, "tools/call", json!({"name":tool,"arguments":arguments}), var)
}

/// `initialize`, `notifications/initialized`, then `method` with `params` on
/// an http MCP server: its JSON-RPC response.
fn mcp_request(config: &Value, method: &str, params: Value, var: impl Fn(&str) -> Option<String>) -> Result<Value, String> {
    let url = config["url"].as_str().ok_or("the MCP server has no url")?;
    let mut headers = header_list(&config["headers"], |s| expand(s, &var, true));
    let init = json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
        "protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"fake-claude","version":"0.0.0"}}});
    let (reply, session) = rpc(url, &headers, &init, 1)?;
    if let Some(error) = reply.get("error") {
        return Err(format!("initialize failed: {error}"));
    }
    if let Some(s) = session {
        headers.push(("Mcp-Session-Id".into(), s));
    }
    let version = reply["result"]["protocolVersion"].as_str().unwrap_or("2025-11-25").to_string();
    headers.push(("MCP-Protocol-Version".into(), version));
    let note = json!({"jsonrpc":"2.0","method":"notifications/initialized"}).to_string();
    let r = http::post(url, &headers, note.as_bytes(), |_| false)?;
    if !(200..300).contains(&r.status) {
        return Err(format!("notifications/initialized: HTTP {}", r.status));
    }
    let call = json!({"jsonrpc":"2.0","id":2,"method":method,"params":params});
    Ok(rpc(url, &headers, &call, 2)?.0)
}

/// One JSON-RPC request: its response (a JSON body, or the SSE event that
/// carries it) and the server's session id.
fn rpc(url: &str, headers: &[(String, String)], request: &Value, id: u64) -> Result<(Value, Option<String>), String> {
    let body = request.to_string();
    let found = |bytes: &[u8]| sse_response(bytes, id).is_some();
    let r = http::post(url, headers, body.as_bytes(), found)?;
    if !(200..300).contains(&r.status) {
        return Err(format!("HTTP {}", r.status));
    }
    let session = r.header("mcp-session-id").map(str::to_string);
    let reply = if r.header("content-type").is_some_and(|t| t.contains("text/event-stream")) {
        sse_response(&r.body, id).ok_or("no response in the event stream")?
    } else {
        serde_json::from_slice(&r.body).map_err(|e| format!("the response isn't JSON: {e}"))?
    };
    Ok((reply, session))
}

/// The JSON-RPC response with `id` in an SSE body, once it's all there.
fn sse_response(body: &[u8], id: u64) -> Option<Value> {
    let text = String::from_utf8_lossy(body);
    for event in text.replace("\r\n", "\n").split("\n\n") {
        let data: Vec<&str> = event.lines().filter_map(|l| l.strip_prefix("data:")).map(|d| d.strip_prefix(' ').unwrap_or(d)).collect();
        if data.is_empty() {
            continue;
        }
        if let Ok(v) = serde_json::from_str::<Value>(&data.join("\n")) {
            if v["id"] == json!(id) && (v.get("result").is_some() || v.get("error").is_some()) {
                return Some(v);
            }
        }
    }
    None
}

// ---- file checkpoints ----

/// Claude Code's file checkpoints are on for this run.
fn checkpoints_on() -> bool {
    std::env::var("CLAUDE_CODE_ENABLE_SDK_FILE_CHECKPOINTING").is_ok_and(|v| matches!(v.trim(), "1" | "true"))
}

/// Where session `session`'s checkpoints go: `YAP_FAKE_CLAUDE_HISTORY`, else
/// the temp folder's (never Claude Code's own).
fn history_file(session: &str) -> std::path::PathBuf {
    let dir = std::env::var_os("YAP_FAKE_CLAUDE_HISTORY").filter(|v| !v.is_empty()).map(std::path::PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("yap-fake-claude-history"));
    let safe: String = session.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    dir.join(format!("{safe}.jsonl"))
}

fn history_add(session: &str, line: &Value) {
    let file = history_file(session);
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&file) {
        let _ = f.write_all(format!("{line}\n").as_bytes());
    }
}

/// **`--resume <session> --rewind-files <at>`**: every file an edit changed
/// since message `at` put back (one it made: deleted), the earliest copy of
/// each; as Claude Code says it.
fn rewind_files(args: &[String], at: &str) -> i32 {
    if !checkpoints_on() {
        eprintln!("Error: File rewinding is not enabled for this session.");
        return 1;
    }
    let session = args.iter().position(|a| a == "--resume" || a == "-r").and_then(|i| args.get(i + 1)).cloned().unwrap_or_default();
    let lines: Vec<Value> = std::fs::read_to_string(history_file(&session)).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    let Some(from) = lines.iter().position(|l| l["checkpoint"] == at) else {
        eprintln!("Error: No file checkpoint found for this message.");
        return 1;
    };
    let mut done = std::collections::HashSet::new();
    for l in &lines[from..] {
        let Some(path) = l["path"].as_str() else { continue };
        if !done.insert(path.to_string()) {
            continue;
        }
        let _ = match l["before"].as_str() {
            Some(text) => std::fs::write(path, text),
            None => std::fs::remove_file(path),
        };
    }
    println!("Files rewound to state at message {at}");
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    fn ctx(args: &[&str]) -> Ctx {
        let mut c = Ctx::from_args(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>()).unwrap();
        c.cwd = r"C:\Users\imogen\Projects\example".into();
        c
    }

    /// Play `script` with `input` lines on stdin (then stdin closed when
    /// `close`): the exit code and the output lines.
    fn run(script: &str, c: &Ctx, input: &[&str], close: bool) -> (i32, Vec<Value>) {
        let (tx, rx) = std::sync::mpsc::channel();
        for line in input {
            tx.send(line.to_string()).unwrap();
        }
        let keep = (!close).then_some(tx);
        let mut out = Vec::new();
        let code = play(script, c, rx, &mut out).unwrap();
        drop(keep);
        (code, lines(&out))
    }

    /// Play `script` while stdin's lines arrive, each after its delay (ms);
    /// stdin closes after the last.
    fn run_timed(script: &str, c: &Ctx, input: Vec<(u64, &str)>) -> (i32, Vec<Value>) {
        let (tx, rx) = std::sync::mpsc::channel();
        let input: Vec<(u64, String)> = input.into_iter().map(|(ms, l)| (ms, l.to_string())).collect();
        std::thread::spawn(move || {
            for (ms, line) in input {
                std::thread::sleep(Duration::from_millis(ms));
                let _ = tx.send(line);
            }
        });
        let mut out = Vec::new();
        let code = play(script, c, rx, &mut out).unwrap();
        (code, lines(&out))
    }

    fn lines(out: &[u8]) -> Vec<Value> {
        String::from_utf8_lossy(out).lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }

    const USER: &str = r#"{"type":"user","message":{"role":"user","content":[{"type":"text","text":"Is \"Priya\" in?"}]}}"#;

    #[test]
    fn it_fills_in_the_session_and_what_was_said() {
        let c = ctx(&["-p", "--session-id", "5c6d7e8f-9a0b-4c1d-8e2f-3a4b5c6d7e8f"]);
        let script = "// a comment\n\n{\"_wait_user\":true}\n{\"type\":\"result\",\"result\":\"{{user_text}} in {{cwd}}\",\"session_id\":\"{{session_id}}\"}\n{\"_wait_user\":true}\n{\"type\":\"never\"}\n";
        let (code, out) = run(script, &c, &[USER], true);
        assert_eq!(code, 0, "stdin closed at the second wait: exits 0");
        assert_eq!(out.len(), 1);
        assert_eq!(out[0]["result"], r#"Is "Priya" in? in C:\Users\imogen\Projects\example"#);
        assert_eq!(out[0]["session_id"], "5c6d7e8f-9a0b-4c1d-8e2f-3a4b5c6d7e8f");
        assert_eq!(ctx(&["--resume", "abc"]).session_id, "abc");
        assert_eq!(ctx(&["-p"]).session_id.len(), 36, "a new id when given none");
    }

    #[test]
    fn an_interrupt_is_answered_and_ends_the_turn() {
        let c = ctx(&["--session-id", "s1"]);
        let script = "{\"_wait_user\":true}\n{\"type\":\"system\",\"subtype\":\"init\"}\n{\"_sleep_ms\":30000}\n{\"type\":\"result\",\"result\":\"never\"}\n{\"_wait_user\":true}\n{\"type\":\"result\",\"result\":\"second: {{user_text}}\"}\n";
        let interrupt = r#"{"type":"control_request","request_id":"req_9","request":{"subtype":"interrupt"}}"#;
        let other = r#"{"type":"control_request","request_id":"req_10","request":{"subtype":"set_model","model":"x"}}"#;
        let second = r#"{"type":"user","message":{"role":"user","content":[{"type":"text","text":"again"}]}}"#;
        let started = Instant::now();
        let (code, out) = run_timed(script, &c, vec![(0, USER), (300, interrupt), (0, other), (0, second)]);
        assert!(started.elapsed() < Duration::from_secs(10), "the sleep was cut short");
        assert_eq!(code, 0);
        let types: Vec<&str> = out.iter().map(|v| v["type"].as_str().unwrap()).collect();
        assert_eq!(types, ["system", "control_response", "result", "control_response", "result"]);
        assert_eq!(out[1]["response"], json!({"subtype":"success","request_id":"req_9","response":{"still_queued":[]}}));
        assert_eq!(out[2]["terminal_reason"], "aborted_streaming");
        assert_eq!(out[2]["session_id"], "s1");
        assert_eq!(out[3]["response"]["subtype"], "error");
        assert_eq!(out[4]["result"], "second: again");
    }

    #[test]
    fn a_message_while_a_turn_works_joins_it_at_its_next_tool_calls_end() {
        // As 2.1.296 (checked on the real one): written while the first tool
        // call runs, taken in when it ends, one result for both.
        let c = ctx(&["--session-id", "s1", "--replay-user-messages"]);
        assert!(c.replay);
        let script = [
            r#"{"_wait_user":true}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"Read","input":{}}]}}"#,
            r#"{"_sleep_ms":600}"#,
            r#"{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t1","content":"Draft notes"}]}}"#,
            r#"{"type":"result","result":"Asked: {{user_text}} Noted: {{notes}}"}"#,
            r#"{"_wait_user":true}"#,
            r#"{"type":"result","result":"never"}"#,
        ]
        .join("\n");
        let note = r#"{"type":"user","message":{"role":"user","content":[{"type":"text","text":"Keep the headings."}]}}"#;
        let kinds = |out: &[Value]| out.iter().map(|v| (v["type"].as_str().unwrap().to_string(), v["isReplay"] == true)).collect::<Vec<_>>();
        let (user, assistant, result) = (|replay: bool| ("user".to_string(), replay), ("assistant".to_string(), false), ("result".to_string(), false));
        let (code, out) = run_timed(&script, &c, vec![(0, USER), (200, note)]);
        assert_eq!(code, 0, "stdin closed at the second wait: nothing waits for a turn of its own");
        assert_eq!(kinds(&out), [user(true), assistant.clone(), user(false), user(true), result.clone()]);
        assert_eq!(out[3]["message"]["content"][0]["text"], "Keep the headings.");
        assert_eq!(out[4]["result"], r#"Asked: Is "Priya" in? Noted: Keep the headings."#);
        // Without the flag nothing is echoed; the note still joins the turn.
        let (_, out) = run_timed(&script, &ctx(&["--session-id", "s1"]), vec![(0, USER), (200, note)]);
        assert_eq!(kinds(&out), [assistant, user(false), result.clone()]);
        assert!(out[2]["result"].as_str().unwrap().ends_with("Noted: Keep the headings."));
        // No tool call left when it comes: a turn of its own, right after.
        let late = [
            r#"{"_wait_user":true}"#,
            r#"{"_sleep_ms":600}"#,
            r#"{"type":"result","result":"first: {{user_text}} [{{notes}}]"}"#,
            r#"{"_wait_user":true}"#,
            r#"{"type":"result","result":"second: {{user_text}}"}"#,
            r#"{"_wait_user":true}"#,
        ]
        .join("\n");
        let (_, out) = run_timed(&late, &c, vec![(0, USER), (200, note)]);
        assert_eq!(kinds(&out), [user(true), result.clone(), user(true), result]);
        assert_eq!((out[1]["result"].as_str(), out[3]["result"].as_str()), (Some(r#"first: Is "Priya" in? []"#), Some("second: Keep the headings.")));
    }

    #[test]
    fn get_usage_is_answered_with_the_scripts_usage_else_refused() {
        let c = ctx(&["-p", "--tools", ""]);
        let ask = |id: &str| format!(r#"{{"type":"control_request","request_id":"{id}","request":{{"subtype":"get_usage","skip_behaviors":true}}}}"#);
        let (a, b, d) = (ask("u1"), ask("u2"), ask("u3"));
        // Refused until the script sets an answer; that answer after; refused again after null.
        let script = "{\"_wait_user\":true}\n{\"_usage\":{\"rate_limits_available\":true,\"rate_limits\":{\"five_hour\":{\"utilization\":12}}}}\n{\"_wait_user\":true}\n{\"_usage\":null}\n{\"_wait_user\":true}\n";
        let (code, out) = run_timed(script, &c, vec![(0, a.as_str()), (0, USER), (200, b.as_str()), (0, USER), (200, d.as_str())]);
        assert_eq!(code, 0);
        let answers: Vec<(&str, &str)> = out.iter().map(|v| (v["response"]["request_id"].as_str().unwrap(), v["response"]["subtype"].as_str().unwrap())).collect();
        assert_eq!(answers, [("u1", "error"), ("u2", "success"), ("u3", "error")]);
        assert_eq!(out[1]["response"]["response"]["rate_limits"]["five_hour"]["utilization"], 12);
        let Some(crate::ai::claude_code::events::Event::ControlResponse(r)) = crate::ai::claude_code::events::parse_line(&out[1].to_string()) else { panic!() };
        let crate::ai::claude_code::usage::Asked::Answered(Some(u)) = crate::ai::claude_code::usage::from_response(&r) else { panic!() };
        assert_eq!(u.limits[0].title, "Current session");
    }

    #[test]
    fn one_script_plays_each_turn_the_part_its_message_asks_for() {
        let script = "{\"_wait_user\":true}
{\"_if_text\":\"chat-brief\"}
{\"type\":\"result\",\"result\":\"side\"}
{\"_if_text\":\"Start one\"}
{\"type\":\"result\",\"result\":\"parent\"}
{\"_if_text\":\"\"}
{\"type\":\"result\",\"result\":\"every turn\"}
";
        let played = |text: &str| -> Vec<String> {
            let line = json!({"type":"user","message":{"role":"user","content":[{"type":"text","text":text}]}}).to_string();
            run(script, &ctx(&["-p"]), &[&line], true).1.iter().filter_map(|v| v["result"].as_str().map(str::to_string)).collect()
        };
        assert_eq!(played("Start one for the tests."), vec!["parent", "every turn"]);
        assert_eq!(played("<chat-brief from=\"3\">Run them.</chat-brief>"), vec!["side", "every turn"]);
        assert_eq!(played("Hello."), vec!["every turn"]);
    }

    #[test]
    fn one_script_plays_a_chat_its_agent_and_a_question_each_its_own_part() {
        let script = "{\"type\":\"result\",\"result\":\"every kind\"}\n{\"_for\":\"chat\"}\n{\"type\":\"result\",\"result\":\"chat\"}\n{\"_for\":\"agent\"}\n{\"type\":\"result\",\"result\":\"agent\"}\n{\"_for\":\"ask\"}\n{\"type\":\"result\",\"result\":\"ask\"}\n{\"_for\":\"all\"}\n{\"type\":\"result\",\"result\":\"all again\"}\n";
        let said = |args: &[&str]| -> Vec<String> {
            let c = ctx(args);
            run(script, &c, &[], true).1.iter().map(|v| v["result"].as_str().unwrap().to_string()).collect()
        };
        assert_eq!(said(&["-p", "--mcp-config", "{\"mcpServers\":{}}", "--strict-mcp-config"]), ["every kind", "chat", "all again"]);
        assert_eq!(said(&["-p", "--mcp-config", "{\"mcpServers\":{}}", "--permission-prompt-tool", "mcp__yap__approve"]), ["every kind", "agent", "all again"]);
        assert_eq!(said(&["-p", "--tools", "", "--strict-mcp-config"]), ["every kind", "ask", "all again"]);
    }

    #[test]
    fn it_says_which_pictures_a_turns_messages_came_with_never_their_data() {
        // A message with a picture, then a note with another while it works.
        let c = ctx(&["--session-id", "s1"]);
        let script = [
            r#"{"_wait_user":true}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"Read","input":{}}]}}"#,
            r#"{"_sleep_ms":600}"#,
            r#"{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t1","content":"Draft notes"}]}}"#,
            r#"{"_dump_args":true}"#,
            r#"{"type":"result","result":"Saw {{user_pictures}}: {{user_text}}"}"#,
            r#"{"_wait_user":true}"#,
        ]
        .join("\n");
        let first = r#"{"type":"user","message":{"role":"user","content":[{"type":"image","source":{"type":"base64","media_type":"image/png","data":"iVBORw0KGgo="}},{"type":"text","text":"What is this?"}]}}"#;
        let note = r#"{"type":"user","message":{"role":"user","content":[{"type":"image","source":{"type":"base64","media_type":"image/jpeg","data":"/9j/4AAQ"}},{"type":"text","text":"And this."}]}}"#;
        let (code, out) = run_timed(&script, &c, vec![(0, first), (200, note)]);
        assert_eq!(code, 0);
        let dump = out.iter().find(|v| v["subtype"] == "fake_args").unwrap();
        assert_eq!(dump["user_pictures"], json!([{ "type": "image/png", "bytes": 8 }, { "type": "image/jpeg", "bytes": 6 }]));
        assert_eq!(out.last().unwrap()["result"], "Saw 2: What is this?");
        // A message of words alone: none.
        let (_, out) = run("{\"_wait_user\":true}\n{\"type\":\"result\",\"result\":\"Saw {{user_pictures}}\"}\n{\"_wait_user\":true}\n", &c, &[USER], true);
        assert_eq!(out.last().unwrap()["result"], "Saw 0");
    }

    #[test]
    fn it_reports_args_env_and_exit_codes() {
        let mut c = ctx(&["-p", "--model", "claude-haiku-5-5"]);
        c.vars = Some(HashMap::from([("YAP_RUN_KEY".to_string(), "k".to_string()), ("EMPTY".to_string(), String::new())]));
        let script = "{\"_dump_args\":true}\n{\"_dump_env\":[\"YAP_RUN_KEY\",\"ANTHROPIC_API_KEY\",\"EMPTY\"]}\n{\"_exit\":3}\n{\"type\":\"never\"}\n";
        let (code, out) = run(script, &c, &[], false);
        assert_eq!(code, 3);
        assert_eq!(out[0]["args"], json!(["-p", "--model", "claude-haiku-5-5"]));
        assert_eq!(out[1]["present"], json!({"YAP_RUN_KEY":true,"ANTHROPIC_API_KEY":false,"EMPTY":false}));
        assert_eq!(out.len(), 2);
    }

    #[test]
    fn it_keeps_a_transcript_as_claude_code_does_only_when_asked() {
        let config = std::env::temp_dir().join(format!("yap-cc-fake-transcript-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&config);
        let vars = HashMap::from([("YAP_FAKE_CLAUDE_TRANSCRIPTS".to_string(), "1".to_string()), ("CLAUDE_CONFIG_DIR".to_string(), config.display().to_string())]);
        let script = "{\"_wait_user\":true}\n{\"type\":\"result\",\"result\":\"ok\"}\n{\"_wait_user\":true}\n";
        let mut c = ctx(&["-p", "--session-id", "4d7c1d2e-8a51-4c3b-9f0e-2b6a7e1c5d90"]);
        c.vars = Some(vars.clone());
        let path = c.transcript().unwrap();
        assert_eq!(path, config.join("projects").join("C--Users-imogen-Projects-example").join("4d7c1d2e-8a51-4c3b-9f0e-2b6a7e1c5d90.jsonl"));
        run(script, &c, &[USER, USER], true);
        let kept: Vec<Value> = std::fs::read_to_string(&path).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!(kept.len(), 2, "each user message");
        assert_eq!(kept[0]["message"]["content"], "Is \"Priya\" in?");
        assert_eq!(kept[0]["sessionId"], "4d7c1d2e-8a51-4c3b-9f0e-2b6a7e1c5d90");
        // Not with --no-session-persistence, nor without both variables.
        let mut once = ctx(&["-p", "--no-session-persistence"]);
        once.vars = Some(vars);
        assert_eq!(once.transcript(), None);
        let mut unasked = ctx(&["-p"]);
        unasked.vars = Some(HashMap::from([("CLAUDE_CONFIG_DIR".to_string(), config.display().to_string())]));
        assert_eq!(unasked.transcript(), None);
        unasked.vars = Some(HashMap::from([("YAP_FAKE_CLAUDE_TRANSCRIPTS".to_string(), "1".to_string())]));
        assert_eq!(unasked.transcript(), None, "never the person's own ~/.claude");
        let _ = std::fs::remove_dir_all(&config);
    }

    #[test]
    fn variables_expand_as_claude_code_does() {
        let vars = HashMap::from([("KEY".to_string(), "abc".to_string())]);
        let get = |n: &str| vars.get(n).cloned();
        assert_eq!(expand("Bearer ${KEY}", get, true), "Bearer abc");
        assert_eq!(expand("Bearer $KEY!", get, false), "Bearer abc!");
        assert_eq!(expand("${MISSING:-fallback}", get, true), "fallback");
        assert_eq!(expand("${MISSING:-fallback}", get, false), "");
        assert_eq!(expand("no vars", get, true), "no vars");
        assert!(matcher_fits("Edit|Write", "Write"));
        assert!(!matcher_fits("Edit|Write", "WriteMore"));
        assert!(matcher_fits("", "Bash") && matcher_fits("*", "Bash"));
        assert!(!matcher_fits("Edit", "Bash"));
        assert!(!matcher_fits("(", "Bash"), "a bad pattern fits nothing");
        let sse = b"event: message\ndata: {\"jsonrpc\":\"2.0\",\"method\":\"notifications/progress\"}\n\nevent: message\ndata: {\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"ok\":true}}\n\n";
        assert_eq!(sse_response(sse, 2).unwrap()["result"]["ok"], true);
        assert_eq!(sse_response(sse, 1), None);
        assert_eq!(sse_response(b"data: {\"id\":2", 2), None, "not all there yet");
    }

    /// A stand-in for Yap's run endpoint: an http hook and an MCP server
    /// (JSON for initialize, SSE for the tool call), keyed.
    /// What the endpoint was sent: (path, Authorization, Mcp-Session-Id, body).
    type Seen = Arc<Mutex<Vec<(String, String, String, String)>>>;

    fn endpoint() -> (String, Seen) {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let port = server.server_addr().to_ip().unwrap().port();
        let seen: Seen = Arc::default();
        let log = seen.clone();
        std::thread::spawn(move || {
            for mut req in server.incoming_requests() {
                let mut body = String::new();
                let _ = req.as_reader().read_to_string(&mut body);
                let header = |name: &str| {
                    req.headers().iter().find(|h| h.field.to_string().eq_ignore_ascii_case(name)).map(|h| h.value.to_string()).unwrap_or_default()
                };
                let auth = header("Authorization");
                let session = header("Mcp-Session-Id");
                log.lock().unwrap().push((req.url().to_string(), auth.clone(), session.clone(), body.clone()));
                let ok = auth == "Bearer run-key-1";
                let msg: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
                let (status, ctype, text, sid) = if !ok {
                    (401, "application/json", "{}".to_string(), None)
                } else if req.url().starts_with("/hook") {
                    (200, "application/json", r#"{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"allow"}}"#.to_string(), None)
                } else if msg["method"] == "initialize" {
                    let r = json!({"jsonrpc":"2.0","id":msg["id"],"result":{"protocolVersion":"2025-06-18","capabilities":{"tools":{}},"serverInfo":{"name":"yap","version":"1"}}});
                    (200, "application/json", r.to_string(), Some("mcp-session-7"))
                } else if msg.get("id").is_none() {
                    (202, "application/json", String::new(), None)
                } else {
                    let r = json!({"jsonrpc":"2.0","id":msg["id"],"result":{"content":[{"type":"text","text":"{\"behavior\":\"allow\"}"}]}});
                    (200, "text/event-stream", format!("event: message\ndata: {r}\n\n"), None)
                };
                // `from_data`: no Content-Type of its own beside ours.
                let mut resp = tiny_http::Response::from_data(text.into_bytes())
                    .with_status_code(status)
                    .with_header(tiny_http::Header::from_bytes("Content-Type", ctype).unwrap());
                if let Some(sid) = sid {
                    resp = resp.with_header(tiny_http::Header::from_bytes("Mcp-Session-Id", sid).unwrap());
                }
                let _ = req.respond(resp);
            }
        });
        (format!("http://127.0.0.1:{port}"), seen)
    }

    #[test]
    fn hooks_and_the_approve_tool_reach_the_run_endpoint() {
        let (base, seen) = endpoint();
        let settings = json!({"hooks":{"PreToolUse":[
            {"matcher":"Edit|Write","hooks":[{"type":"http","url":format!("{base}/hook/backup"),"headers":{"Authorization":"Bearer $YAP_RUN_KEY"},"allowedEnvVars":["YAP_RUN_KEY"]}]},
            {"matcher":"Bash","hooks":[{"type":"http","url":format!("{base}/hook/never")}]}
        ]}});
        let mcp = json!({"mcpServers":{"yap":{"type":"http","url":format!("{base}/mcp/run1"),"headers":{"Authorization":"Bearer ${YAP_RUN_KEY}"}}}});
        let dir = std::env::temp_dir().join(format!("yap-cc-fake-{}", &super::super::session::new_session_id()[..8]));
        std::fs::create_dir_all(&dir).unwrap();
        let mcp_file = dir.join("mcp.json");
        std::fs::write(&mcp_file, mcp.to_string()).unwrap();
        let args = vec!["-p".to_string(), "--settings".into(), settings.to_string(), "--mcp-config".into(), mcp_file.display().to_string(), "--strict-mcp-config".into(), "--session-id".into(), "s-42".into()];
        let mut c = Ctx::from_args(&args).unwrap();
        assert_eq!(c.mcp_servers.len(), 1);
        c.vars = Some(HashMap::from([("YAP_RUN_KEY".to_string(), "run-key-1".to_string())]));
        let script = r#"{"_hook":{"event":"PreToolUse","input":{"tool_name":"Edit","tool_input":{"file_path":"C:\\Users\\imogen\\notes.md"}}}}
{"_hook":{"event":"PostToolUse","input":{"tool_name":"Edit"}}}
{"_mcp":{"tool":"approve","arguments":{"tool_name":"Bash","input":{"command":"ls"}}}}
{"_mcp":{"tool":"approve","server":"missing"}}
{"_mcp":{"tool":"approve","server":"missing","result_for":"toolu_9"}}
"#;
        let (code, out) = run(script, &c, &[], false);
        assert_eq!(code, 0);
        assert_eq!(out.len(), 5, "one hook fitted; three MCP lines, the last with its tool result");
        assert_eq!(out[0]["subtype"], "hook_response");
        assert_eq!(out[0]["outcome"], "success");
        assert!(out[0]["output"].as_str().unwrap().contains("permissionDecision"));
        assert_eq!(out[1]["subtype"], "fake_mcp");
        assert_eq!(out[1]["server"], "yap");
        assert_eq!(out[1]["response"]["result"]["content"][0]["text"], "{\"behavior\":\"allow\"}");
        assert_eq!(out[2]["error"], "no such MCP server in --mcp-config");
        // A failed call's tool result, as the model would get it.
        assert_eq!(out[4]["type"], "user");
        let block = &out[4]["message"]["content"][0];
        assert_eq!((block["tool_use_id"].as_str(), block["is_error"].as_bool()), (Some("toolu_9"), Some(true)));
        assert_eq!(block["content"][0]["text"], "no such MCP server in --mcp-config");
        let seen = seen.lock().unwrap().clone();
        let urls: Vec<&str> = seen.iter().map(|s| s.0.as_str()).collect();
        assert_eq!(urls, ["/hook/backup", "/mcp/run1", "/mcp/run1", "/mcp/run1"]);
        assert!(seen.iter().all(|s| s.1 == "Bearer run-key-1"), "the key from the environment, never the config");
        let hook: Value = serde_json::from_str(&seen[0].3).unwrap();
        assert_eq!((hook["session_id"].as_str(), hook["hook_event_name"].as_str()), (Some("s-42"), Some("PreToolUse")));
        assert_eq!(hook["tool_input"]["file_path"], r"C:\Users\imogen\notes.md");
        assert_eq!(seen[1].2, "", "initialize has no session yet");
        assert_eq!((seen[2].2.as_str(), seen[3].2.as_str()), ("mcp-session-7", "mcp-session-7"));
        let call: Value = serde_json::from_str(&seen[3].3).unwrap();
        assert_eq!(call["method"], "tools/call");
        assert_eq!(call["params"]["arguments"]["input"]["command"], "ls");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_mcp_answers_id_is_kept_for_the_next_call_to_name() {
        let made = json!({ "type": "system", "subtype": "fake_mcp", "response": { "result": { "content": [{ "type": "text", "text": "{\"success\":true,\"data\":{\"id\":12}}" }] } } });
        assert_eq!(answered_id(&made.to_string()), Some(12));
        // Not one: a tool result, an answer without an id, a failed call.
        assert_eq!(answered_id(r#"{"type":"user"}"#), None);
        let read = json!({ "type": "system", "subtype": "fake_mcp", "response": { "result": { "content": [{ "type": "text", "text": "3 meetings in Yap" }] } } });
        assert_eq!(answered_id(&read.to_string()), None);
        assert_eq!(answered_id(&json!({ "type": "system", "subtype": "fake_mcp", "response": null, "error": "no" }).to_string()), None);
    }

    #[test]
    fn an_mcp_results_pictures_reach_the_model_as_image_blocks_and_a_dump_never_has_their_data() {
        let content = json!([
            { "type": "text", "text": "{\"success\":true}" },
            { "type": "text", "text": "Monitor 1." },
            { "type": "image", "data": "iVBORw0KGgo=", "mimeType": "image/png" },
        ]);
        assert_eq!(
            tool_result_content(&content),
            [json!({ "type": "text", "text": "{\"success\":true}Monitor 1." }), json!({ "type": "image", "source": { "type": "base64", "media_type": "image/png", "data": "iVBORw0KGgo=" } })]
        );
        // Text only: one block, as before.
        assert_eq!(tool_result_content(&json!([{ "type": "text", "text": "a" }, { "type": "text", "text": "b" }])), [json!({ "type": "text", "text": "ab" })]);
        // A tools/list: its names and hints.
        let listed = dumped(&json!({ "tool": "tools/list", "response": { "result": { "tools": [{ "name": "homelights__list_lights", "annotations": { "readOnlyHint": true } }] } }, "error": null }));
        assert_eq!(listed["tools"], json!([{ "name": "homelights__list_lights", "readOnlyHint": true }]));
        let dump = dumped(&json!({ "tool": "look_at_screen", "response": { "result": { "content": content, "isError": false } }, "error": null }));
        assert_eq!(dump["tool"], "look_at_screen");
        assert_eq!(dump["content"][2], json!({ "type": "image", "mimeType": "image/png", "bytes": 8 }));
        assert!(!dump.to_string().contains("iVBOR"));
    }

    #[test]
    fn every_recording_replays() {
        for (version, name, _) in super::super::events::tests::fixtures() {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ai/claude_code/fixtures").join(&version).join(&name);
            let script = std::fs::read_to_string(&path).unwrap();
            let c = ctx(&["--session-id", "s-replay"]);
            let (code, out) = run(&script, &c, &[USER, USER, USER], true);
            assert_eq!(code, 0, "{name}");
            assert!(out.iter().any(|v| v["type"] == "result"), "{name}");
            assert!(out.iter().filter(|v| v.get("session_id").is_some()).all(|v| v["session_id"] == "s-replay"), "{name}");
        }
        for entry in std::fs::read_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ai/claude_code/fixtures/fake")).unwrap().flatten() {
            let script = std::fs::read_to_string(entry.path()).unwrap();
            for line in script.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("//")) {
                serde_json::from_str::<Value>(line).unwrap_or_else(|e| panic!("{}: {e}", entry.path().display()));
            }
        }
    }
}
