//! **One `codex app-server`** (19 Dec 2026): JSON-RPC over the process's
//! stdin and stdout, one message a line, no `"jsonrpc"` field (Codex's own
//! dialect). Yap's requests ([`Client::request`]) wait for their answer by
//! id, while what else comes meanwhile — notifications (an item started, a
//! word written, the turn over) and Codex's own requests of Yap (an approval,
//! a question) — is kept in order for [`Client::next`].
//!
//! Spawned as Yap spawns Claude Code: no window, piped stdio, in Yap's
//! kill-on-close job (`procs::end_with_yap`), Yap's environment without a dev
//! run's own variables (`child_env`) and without `OPENAI_API_KEY` /
//! `CODEX_API_KEY`, so the person's ChatGPT sign-in pays, never a key left
//! in the environment. A run's own secrets come in `env` (Yap's endpoint
//! key), never on the command line. stderr goes to the log at debug; the log
//! at info has methods and counts, never words.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::cli::Program;

/// How long Yap waits for an answer to its own request.
pub const ANSWER_WAIT: Duration = Duration::from_secs(60);

/// What came from Codex.
#[derive(Debug, Clone, PartialEq)]
pub enum Incoming {
    /// An answer to one of Yap's requests.
    Answer { id: i64, result: Result<Value, RpcError> },
    /// Something happened (`item/started`, `turn/completed`…).
    Note { method: String, params: Value },
    /// Codex asks Yap something (an approval): answer with [`Client::respond`].
    Ask { id: Value, method: String, params: Value },
    /// Its output ended: the process is gone.
    Gone,
}

/// A request Codex refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
}

/// **One line → what it is.** Pure.
pub fn classify(line: &str) -> Option<Incoming> {
    let v: Value = serde_json::from_str(line.trim()).ok()?;
    let method = v.get("method").and_then(Value::as_str).map(str::to_string);
    let id = v.get("id").filter(|i| !i.is_null()).cloned();
    match (method, id) {
        (Some(method), Some(id)) => Some(Incoming::Ask { id, method, params: v.get("params").cloned().unwrap_or(Value::Null) }),
        (Some(method), None) => Some(Incoming::Note { method, params: v.get("params").cloned().unwrap_or(Value::Null) }),
        (None, Some(id)) => {
            let id = id.as_i64()?;
            let result = match v.get("error").filter(|e| !e.is_null()) {
                Some(e) => Err(RpcError { code: e.get("code").and_then(Value::as_i64).unwrap_or(0), message: e.get("message").and_then(Value::as_str).unwrap_or("").to_string() }),
                None => Ok(v.get("result").cloned().unwrap_or(Value::Null)),
            };
            Some(Incoming::Answer { id, result })
        }
        (None, None) => None,
    }
}

/// **A running app-server.** Dropped: the process is ended.
pub struct Client {
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<Incoming>,
    next_id: i64,
    /// What came while Yap waited for an answer, in order.
    kept: VecDeque<Incoming>,
    gone: bool,
}

impl Drop for Client {
    fn drop(&mut self) {
        self.kill();
    }
}

impl Client {
    /// **Start `codex app-server`** in `cwd`, with `env` set on top of the
    /// clean environment.
    pub fn start(program: &Program, cwd: &std::path::Path, env: &[(String, String)]) -> Result<Client, String> {
        let mut cmd = program.command(&["app-server"]);
        crate::shell::child_env::apply(&mut cmd);
        for k in ["OPENAI_API_KEY", "CODEX_API_KEY", "OPENAI_BASE_URL"] {
            cmd.env_remove(k);
        }
        cmd.envs(env.iter().map(|(k, v)| (k.as_str(), v.as_str())));
        cmd.current_dir(cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = cmd.spawn().map_err(|e| format!("Couldn't start Codex: {e}"))?;
        crate::shell::procs::end_with_yap(&child);
        let stdin = child.stdin.take().ok_or("Codex has no input")?;
        let stdout = child.stdout.take().ok_or("Codex has no output")?;
        let stderr = child.stderr.take();
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("yap-codex-out".into())
            .spawn(move || {
                for line in BufReader::new(stdout).lines() {
                    let Ok(line) = line else { break };
                    if let Some(m) = classify(&line) {
                        if tx.send(m).is_err() {
                            return;
                        }
                    }
                }
                let _ = tx.send(Incoming::Gone);
            })
            .map_err(|e| format!("Couldn't read Codex: {e}"))?;
        if let Some(err) = stderr {
            let _ = std::thread::Builder::new().name("yap-codex-err".into()).spawn(move || {
                for line in BufReader::new(err).lines().map_while(Result::ok) {
                    tracing::debug!(chars = line.chars().count(), "Codex: a line on stderr");
                }
            });
        }
        Ok(Client { child, stdin, rx, next_id: 0, kept: VecDeque::new(), gone: false })
    }

    fn write(&mut self, v: &Value) -> Result<(), String> {
        let mut line = v.to_string();
        line.push('\n');
        self.stdin.write_all(line.as_bytes()).and_then(|()| self.stdin.flush()).map_err(|e| format!("Couldn't write to Codex: {e}"))
    }

    /// **The handshake**: `initialize` as Yap, then `initialized`.
    pub fn initialize(&mut self) -> Result<Value, String> {
        let version = env!("CARGO_PKG_VERSION");
        let r = self.request("initialize", json!({ "clientInfo": { "name": "yap", "title": "Yap", "version": version }, "capabilities": { "experimentalApi": false } }), ANSWER_WAIT)?;
        self.notify("initialized", json!({}))?;
        Ok(r)
    }

    /// **Ask Codex** and wait (at most `wait`) for its answer; what comes
    /// meanwhile is kept for [`Client::next`].
    pub fn request(&mut self, method: &str, params: Value, wait: Duration) -> Result<Value, String> {
        let id = self.next_id;
        self.next_id += 1;
        self.write(&json!({ "method": method, "id": id, "params": params }))?;
        let until = Instant::now() + wait;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(format!("Codex didn't answer {method} in time"));
            }
            match self.rx.recv_timeout(left) {
                Ok(Incoming::Answer { id: got, result }) if got == id => {
                    return result.map_err(|e| {
                        tracing::info!(method, code = e.code, "Codex: a request refused");
                        e.message
                    })
                }
                Ok(Incoming::Gone) => {
                    self.gone = true;
                    return Err("Codex stopped".into());
                }
                Ok(other) => self.kept.push_back(other),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    self.gone = true;
                    return Err("Codex stopped".into());
                }
            }
        }
    }

    /// Tell Codex something, wanting no answer.
    pub fn notify(&mut self, method: &str, params: Value) -> Result<(), String> {
        self.write(&json!({ "method": method, "params": params }))
    }

    /// **Answer one of Codex's own requests** (an approval's decision).
    pub fn respond(&mut self, id: &Value, result: Value) -> Result<(), String> {
        self.write(&json!({ "id": id, "result": result }))
    }

    /// Refuse one of Codex's requests (one Yap doesn't take).
    pub fn refuse(&mut self, id: &Value, message: &str) -> Result<(), String> {
        self.write(&json!({ "id": id, "error": { "code": -32601, "message": message } }))
    }

    /// **The next thing from Codex**, waiting at most `wait`: `None` when
    /// nothing came.
    pub fn next(&mut self, wait: Duration) -> Option<Incoming> {
        if let Some(m) = self.kept.pop_front() {
            return Some(m);
        }
        if self.gone {
            return Some(Incoming::Gone);
        }
        match self.rx.recv_timeout(wait) {
            Ok(Incoming::Gone) | Err(RecvTimeoutError::Disconnected) => {
                self.gone = true;
                Some(Incoming::Gone)
            }
            Ok(m) => Some(m),
            Err(RecvTimeoutError::Timeout) => None,
        }
    }

    /// End the process (and what it started: Yap's job ends the tree with Yap; here, the process).
    pub fn kill(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_an_answer_a_note_or_codexs_own_request() {
        assert_eq!(classify(r#"{"id":3,"result":{"thread":{"id":"t1"}}}"#), Some(Incoming::Answer { id: 3, result: Ok(json!({"thread":{"id":"t1"}})) }));
        assert_eq!(classify(r#"{"id":4,"error":{"code":-32600,"message":"no such thread"}}"#), Some(Incoming::Answer { id: 4, result: Err(RpcError { code: -32600, message: "no such thread".into() }) }));
        assert_eq!(classify(r#"{"method":"turn/started","params":{"threadId":"t1"}}"#), Some(Incoming::Note { method: "turn/started".into(), params: json!({"threadId":"t1"}) }));
        assert_eq!(classify(r#"{"id":7,"method":"item/commandExecution/requestApproval","params":{"command":"npm test"}}"#), Some(Incoming::Ask { id: json!(7), method: "item/commandExecution/requestApproval".into(), params: json!({"command":"npm test"}) }));
        // A string id is Codex's own request's too.
        assert!(matches!(classify(r#"{"id":"a1","method":"x"}"#), Some(Incoming::Ask { .. })));
        assert_eq!(classify("not json"), None);
        assert_eq!(classify("{}"), None);
    }
}
