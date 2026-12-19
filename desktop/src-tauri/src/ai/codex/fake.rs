//! **Codex's stand-in for the tests** (debug builds, 19 Dec 2026):
//! `yap.exe fake-codex <script.jsonl> [Codex's arguments…]`.
//!
//! - `--version` prints `codex-cli 0.172.0` (`YAP_FAKE_CODEX_VERSION` for
//!   another); `login status` exits 0 (`YAP_FAKE_CODEX_LOGGED_IN=0`: 1).
//! - `app-server`: JSON-RPC on stdin/stdout as Codex's. It answers
//!   `initialize`, `thread/start` (a new thread id), `thread/resume` (the
//!   same id), `model/list`, `account/rateLimits/read`
//!   (`YAP_FAKE_CODEX_LIMITS`, else a weekly window 35 % used) and
//!   `turn/interrupt` (then ends the turn as interrupted) whenever they come,
//!   and plays its script once a `turn/start` comes:
//!   - a line `{"method": …, "params": …}` is printed as a notification, with
//!     `{{thread_id}}`, `{{turn_id}}`, `{{user_text}}` and `{{cwd}}` filled in;
//!   - `{"_sleep_ms": N}` waits (a Stop may come meanwhile);
//!   - `{"_ask": {"method": …, "params": …}, "_record": "<file>"}` asks Yap
//!     (an approval), waits for its answer and appends it to the file;
//!   - `{"_dump": "<file>"}` appends what it was started with and asked: its
//!     arguments, the thread's and the turn's params, and which variables it
//!     has (`YAP_RUN_KEY`, `OPENAI_API_KEY`: whether set, never a value);
//!   - `{"_end": "completed" | "failed" | "interrupted", "error": {…}}` ends
//!     the turn (`turn/completed`). The script's end without one: completed.
//!
//! Nothing here reaches OpenAI.

use std::io::{BufRead, Write};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::Duration;

use serde_json::{json, Value};

/// `yap.exe fake-codex …`'s entry: `args` are what follows `fake-codex`.
pub fn main(args: Vec<String>) -> i32 {
    let Some((script_path, codex_args)) = args.split_first() else {
        eprintln!("usage: yap.exe fake-codex <script.jsonl> [Codex's arguments…]");
        return 2;
    };
    match codex_args.first().map(String::as_str) {
        Some("--version") => {
            println!("codex-cli {}", std::env::var("YAP_FAKE_CODEX_VERSION").unwrap_or_else(|_| "0.172.0".into()));
            0
        }
        Some("login") => i32::from(std::env::var("YAP_FAKE_CODEX_LOGGED_IN").is_ok_and(|v| v.trim() == "0")),
        Some("app-server") => {
            let script: Vec<Value> = std::fs::read_to_string(script_path).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l.trim()).ok()).collect();
            Server::new(codex_args.to_vec()).serve(&script);
            0
        }
        _ => 2,
    }
}

struct Server {
    args: Vec<String>,
    rx: Receiver<Value>,
    thread_id: String,
    thread_params: Value,
    turn_id: String,
    turn_params: Value,
    turns: u32,
}

fn print(v: &Value) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{v}");
    let _ = out.flush();
}

fn fill(v: &Value, pairs: &[(&str, &str)]) -> Value {
    match v {
        Value::String(s) => {
            let mut t = s.clone();
            for (k, val) in pairs {
                t = t.replace(&format!("{{{{{k}}}}}"), val);
            }
            Value::String(t)
        }
        Value::Array(a) => Value::Array(a.iter().map(|x| fill(x, pairs)).collect()),
        Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), fill(x, pairs))).collect()),
        other => other.clone(),
    }
}

fn append(path: &str, v: &Value) {
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{v}");
    }
}

/// What a step of the script came to.
enum Played {
    On,
    /// A Stop came: the turn ended as interrupted.
    Interrupted,
    /// Its input ended: nothing more to do.
    Gone,
}

impl Server {
    fn new(args: Vec<String>) -> Server {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                if let Ok(v) = serde_json::from_str::<Value>(line.trim()) {
                    if tx.send(v).is_err() {
                        return;
                    }
                }
            }
        });
        Server { args, rx, thread_id: String::new(), thread_params: Value::Null, turn_id: String::new(), turn_params: Value::Null, turns: 0 }
    }

    fn user_text(&self) -> String {
        self.turn_params["input"].as_array().map(|i| i.iter().filter_map(|x| x.get("text").and_then(Value::as_str)).collect::<Vec<_>>().join("\n")).unwrap_or_default()
    }

    fn pairs(&self) -> Vec<(&'static str, String)> {
        vec![("thread_id", self.thread_id.clone()), ("turn_id", self.turn_id.clone()), ("user_text", self.user_text()), ("cwd", std::env::current_dir().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default())]
    }

    /// Answer one request of Yap's. `Some(true)`: a turn started; `Some(false)`: a Stop.
    fn answer(&mut self, m: &Value) -> Option<bool> {
        let method = m.get("method").and_then(Value::as_str)?;
        let id = m.get("id").cloned();
        let params = m.get("params").cloned().unwrap_or(Value::Null);
        let reply = |result: Value| {
            if let Some(id) = &id {
                print(&json!({ "id": id, "result": result }));
            }
        };
        match method {
            "initialize" => reply(json!({ "userAgent": "fake-codex/0.172.0" })),
            "thread/start" => {
                self.thread_params = params;
                self.thread_id = format!("thread-{}", std::process::id());
                reply(json!({ "thread": { "id": self.thread_id }, "model": self.thread_params.get("model").cloned().unwrap_or(json!("gpt-6.3-astra")) }));
            }
            "thread/resume" => {
                self.thread_params = params.clone();
                self.thread_id = params.get("threadId").and_then(Value::as_str).unwrap_or("thread-resumed").to_string();
                reply(json!({ "thread": { "id": self.thread_id } }));
            }
            "model/list" => reply(json!({ "data": [{ "id": "gpt-6.3-astra", "isDefault": true }, { "id": "gpt-6-luna", "isDefault": false }] })),
            "account/rateLimits/read" => {
                let limits = std::env::var("YAP_FAKE_CODEX_LIMITS").ok().and_then(|v| serde_json::from_str::<Value>(&v).ok()).unwrap_or_else(|| json!({ "rateLimits": { "limitId": "codex", "primary": { "usedPercent": 35, "windowDurationMins": 10080, "resetsAt": 1_798_300_800 }, "secondary": null, "planType": "plus", "rateLimitReachedType": null } }));
                reply(limits);
            }
            "turn/start" => {
                self.turns += 1;
                self.turn_params = params;
                self.turn_id = format!("turn-{}", self.turns);
                reply(json!({ "turn": { "id": self.turn_id, "status": "inProgress" } }));
                print(&json!({ "method": "turn/started", "params": { "threadId": self.thread_id, "turn": { "id": self.turn_id } } }));
                return Some(true);
            }
            "turn/interrupt" => {
                reply(json!({}));
                return Some(false);
            }
            _ => {
                if let Some(id) = &id {
                    print(&json!({ "id": id, "error": { "code": -32601, "message": format!("fake-codex doesn't take {method}") } }));
                }
            }
        }
        None
    }

    fn end_turn(&self, status: &str, error: Option<&Value>) {
        print(&json!({ "method": "turn/completed", "params": { "threadId": self.thread_id, "turn": { "id": self.turn_id, "status": status, "error": error.cloned().unwrap_or(Value::Null), "items": [] } } }));
    }

    /// Wait up to `wait` for Yap; answer what comes. A Stop ends the turn.
    fn pump(&mut self, wait: Duration) -> Played {
        match self.rx.recv_timeout(wait) {
            Ok(m) => {
                // An answer to one of our own asks is the caller's to read.
                if m.get("method").is_none() {
                    return Played::On;
                }
                if self.answer(&m) == Some(false) {
                    self.end_turn("interrupted", None);
                    return Played::Interrupted;
                }
                Played::On
            }
            Err(RecvTimeoutError::Timeout) => Played::On,
            Err(RecvTimeoutError::Disconnected) => Played::Gone,
        }
    }

    fn serve(&mut self, script: &[Value]) {
        // Until a turn starts.
        loop {
            match self.rx.recv() {
                Ok(m) => {
                    if self.answer(&m) == Some(true) {
                        break;
                    }
                }
                Err(_) => return,
            }
        }
        let mut ended = false;
        for line in script {
            let first = line.as_object().and_then(|o| o.keys().next().cloned()).unwrap_or_default();
            // Anything Yap sent meanwhile (a Stop).
            while let Ok(m) = self.rx.try_recv() {
                if m.get("method").is_some() && self.answer(&m) == Some(false) {
                    self.end_turn("interrupted", None);
                    return self.linger();
                }
            }
            if let Some(ms) = line.get("_sleep_ms").and_then(Value::as_u64) {
                let until = std::time::Instant::now() + Duration::from_millis(ms);
                while std::time::Instant::now() < until {
                    match self.pump(until.saturating_duration_since(std::time::Instant::now())) {
                        Played::On => {}
                        Played::Interrupted => return self.linger(),
                        Played::Gone => return,
                    }
                }
            } else if let Some(ask) = line.get("_ask") {
                let pairs = self.pairs();
                let refs: Vec<(&str, &str)> = pairs.iter().map(|(k, v)| (*k, v.as_str())).collect();
                let ask = fill(ask, &refs);
                let id = format!("ask-{}", self.turns);
                print(&json!({ "id": id, "method": ask["method"], "params": ask["params"] }));
                // Its answer (Stops and the rest answered meanwhile).
                loop {
                    match self.rx.recv() {
                        Ok(m) if m.get("method").is_none() && m.get("id").and_then(Value::as_str) == Some(id.as_str()) => {
                            if let Some(file) = line.get("_record").and_then(Value::as_str) {
                                append(file, &m.get("result").cloned().unwrap_or(Value::Null));
                            }
                            break;
                        }
                        Ok(m) => {
                            if self.answer(&m) == Some(false) {
                                self.end_turn("interrupted", None);
                                return self.linger();
                            }
                        }
                        Err(_) => return,
                    }
                }
            } else if let Some(file) = line.get("_dump").and_then(Value::as_str) {
                let has = |k: &str| std::env::var_os(k).is_some_and(|v| !v.is_empty());
                append(file, &json!({ "args": self.args, "thread": self.thread_params, "turn": self.turn_params, "userText": self.user_text(), "env": { "YAP_RUN_KEY": has("YAP_RUN_KEY"), "OPENAI_API_KEY": has("OPENAI_API_KEY") } }));
            } else if let Some(status) = line.get("_end").and_then(Value::as_str) {
                self.end_turn(status, line.get("error"));
                ended = true;
                break;
            } else if !first.starts_with('_') {
                let pairs = self.pairs();
                let refs: Vec<(&str, &str)> = pairs.iter().map(|(k, v)| (*k, v.as_str())).collect();
                print(&fill(line, &refs));
            }
        }
        if !ended {
            self.end_turn("completed", None);
        }
        self.linger();
    }

    /// After the turn: answer what still comes until Yap closes it.
    fn linger(&mut self) {
        while let Ok(m) = self.rx.recv() {
            if m.get("method").is_some() {
                let _ = self.answer(&m);
            }
        }
    }
}
