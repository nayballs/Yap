//! **The harness's commands** (19 Dec 2026, phase 3): `exec_command` runs a
//! command line in the workspace as the person, in PowerShell on Windows
//! (as Codex does there; Git Bash or the Command Prompt when asked), each a
//! [`Session`]: its output gathered as it comes, its stdin kept open so the
//! model can type into it. One still running when its wait ends goes on in
//! the background (`read_output`, `write_stdin`, `kill_command`), as
//! OpenCode's and Codex's do. Every process ends with Yap (`procs`), and its
//! whole tree is killed on Stop, on `kill_command` and when the turn ends
//! ([`kill_all`]). No OS sandbox (the design's v1): the Mode and the rules
//! (`rules.rs`) say what runs. A bash line goes in a script file (no quoting
//! to get wrong); PowerShell's as `-EncodedCommand` (`run_block::encoded`).

use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use crate::agents::run_block::{self, ShellKind};

/// The most of a session's output kept (its end).
pub const OUTPUT_KEEP: usize = 400_000;
/// A foreground command's wait unless asked otherwise, and the longest.
pub const WAIT_DEFAULT: Duration = Duration::from_secs(120);
pub const WAIT_MAX: Duration = Duration::from_secs(600);
/// A background command's first look at its output.
pub const BACKGROUND_FIRST: Duration = Duration::from_millis(1_500);

static NEXT: AtomicU32 = AtomicU32::new(1);
static SESSIONS: Mutex<Vec<Arc<Session>>> = Mutex::new(Vec::new());

/// What a session has said, and how far the model has read it.
#[derive(Default)]
struct Out {
    text: String,
    /// Characters dropped from its start (past [`OUTPUT_KEEP`]).
    dropped: usize,
    /// Where the model's last look ended (in `text`).
    read_to: usize,
}

/// **One command running, or run**, in agent `agent`'s turn.
pub struct Session {
    pub id: u32,
    pub agent: String,
    /// The call that started it (its row in the thread).
    pub call: String,
    /// The shell it ran in ("PowerShell 7", "Git Bash"…).
    pub shell: &'static str,
    pid: Option<u32>,
    since: u64,
    out: Arc<Mutex<Out>>,
    stdin: tokio::sync::Mutex<Option<tokio::process::ChildStdin>>,
    /// Its exit: `Some(code)` once it's over (`None` inside: no code, killed).
    exit: Arc<Mutex<Option<Option<i32>>>>,
    pub started: Instant,
    pub started_at: SystemTime,
    ended_at: Arc<Mutex<Option<SystemTime>>>,
    killed: std::sync::atomic::AtomicBool,
}

impl Session {
    pub fn over(&self) -> bool {
        self.exit.lock().unwrap_or_else(|p| p.into_inner()).is_some()
    }

    /// Its exit code (`None`: running, or ended with none).
    pub fn code(&self) -> Option<i32> {
        self.exit.lock().unwrap_or_else(|p| p.into_inner()).flatten()
    }

    /// When it ran, for what changed in the workspace meanwhile (`changes.rs`): its end, or `now` while it runs.
    pub fn window(&self, now: SystemTime) -> (SystemTime, SystemTime) {
        (self.started_at, self.ended_at.lock().unwrap_or_else(|p| p.into_inner()).unwrap_or(now))
    }

    /// Everything it has said (kept), terminal codes taken out.
    pub fn whole(&self) -> String {
        crate::agents::output::plain(&self.out.lock().unwrap_or_else(|p| p.into_inner()).text)
    }

    /// What it has said since the model last looked (and that it's read now).
    fn unread(&self) -> (String, bool) {
        let mut o = self.out.lock().unwrap_or_else(|p| p.into_inner());
        let from = o.read_to.min(o.text.len());
        let cut = o.dropped > 0 && from == 0;
        let s = o.text[from..].to_string();
        o.read_to = o.text.len();
        (crate::agents::output::plain(&s), cut)
    }

    /// Kill it and everything it started (if it still runs).
    pub fn kill(&self) {
        if self.over() {
            return;
        }
        self.killed.store(true, Ordering::Relaxed);
        if let Some(pid) = self.pid {
            crate::agents::servers::kill_tree(pid, self.since);
        }
    }

    pub fn was_killed(&self) -> bool {
        self.killed.load(Ordering::Relaxed)
    }
}

fn add(out: &Mutex<Out>, s: &str) {
    let mut o = out.lock().unwrap_or_else(|p| p.into_inner());
    o.text.push_str(s);
    if o.text.len() > OUTPUT_KEEP {
        let mut cut = o.text.len() - OUTPUT_KEEP;
        while !o.text.is_char_boundary(cut) {
            cut += 1;
        }
        o.text.drain(..cut);
        o.dropped += cut;
        o.read_to = o.read_to.saturating_sub(cut);
    }
}

/// The shell a call asks for (`None`: this PC's own: PowerShell on Windows, bash elsewhere).
pub fn shell_of(asked: Option<&str>) -> ShellKind {
    match asked.map(|s| s.trim().to_lowercase()).as_deref() {
        Some("bash" | "sh" | "git bash" | "gitbash") => ShellKind::Bash,
        Some("cmd" | "cmd.exe" | "command prompt") => ShellKind::Cmd,
        Some("powershell" | "pwsh" | "ps") => ShellKind::PowerShell,
        _ if cfg!(windows) => ShellKind::PowerShell,
        _ => ShellKind::Bash,
    }
}

/// **Start `command`** in `dir` for agent `agent` (its call `call`), in
/// `shell`. Its output is gathered from now on.
pub async fn start(agent: &str, call: &str, dir: &Path, command: &str, shell: ShellKind) -> Result<Arc<Session>, String> {
    let (exe, ran_as, name, _note) = run_block::program(shell)?;
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let mut cmd = tokio::process::Command::new(&exe);
    crate::shell::child_env::apply_tokio(&mut cmd);
    cmd.current_dir(dir)
        .env("NO_COLOR", "1")
        .env("FORCE_COLOR", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_PAGER", "cat")
        .env("PAGER", "cat")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(false);
    match ran_as {
        ShellKind::Bash => {
            // (The line in a script file: no quoting between Windows and bash to get wrong.)
            let folder = crate::agents::store::dir(agent).ok_or("The agent's folder isn't valid.")?.join("commands");
            std::fs::create_dir_all(&folder).map_err(|e| format!("Yap couldn't write the command's script ({e})."))?;
            let script = folder.join(format!("{id}.sh"));
            std::fs::write(&script, format!("{command}\n")).map_err(|e| format!("Yap couldn't write the command's script ({e})."))?;
            cmd.args(["--noprofile", "--norc"]).arg(script.display().to_string().replace('\\', "/"));
        }
        ShellKind::PowerShell => {
            cmd.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-EncodedCommand", &run_block::encoded(command)]);
        }
        ShellKind::Cmd => {
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt as _;
                cmd.as_std_mut().raw_arg(format!("/d /s /c \"chcp 65001>nul & {command}\""));
            }
        }
    }
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    #[cfg(windows)]
    let since = crate::shell::procs::now_filetime();
    #[cfg(not(windows))]
    let since = 0u64;
    let mut child = cmd.spawn().map_err(|e| format!("Yap couldn't start {name} ({e})."))?;
    crate::shell::procs::end_with_yap_tokio(&child);
    let out = Arc::new(Mutex::new(Out::default()));
    let exit = Arc::new(Mutex::new(None));
    let ended_at = Arc::new(Mutex::new(None));
    let session = Arc::new(Session {
        id,
        agent: agent.to_string(),
        call: call.to_string(),
        shell: name,
        pid: child.id(),
        since,
        out: Arc::clone(&out),
        stdin: tokio::sync::Mutex::new(child.stdin.take()),
        exit: Arc::clone(&exit),
        started: Instant::now(),
        started_at: SystemTime::now(),
        ended_at: Arc::clone(&ended_at),
        killed: std::sync::atomic::AtomicBool::new(false),
    });
    let mut readers = Vec::new();
    for pipe in [child.stdout.take().map(|p| Box::new(p) as Box<dyn tokio::io::AsyncRead + Unpin + Send>), child.stderr.take().map(|p| Box::new(p) as Box<dyn tokio::io::AsyncRead + Unpin + Send>)] {
        let Some(mut pipe) = pipe else { continue };
        let out = Arc::clone(&out);
        readers.push(tokio::spawn(async move {
            use tokio::io::AsyncReadExt;
            let mut buf = vec![0u8; 8192];
            let mut carry: Vec<u8> = Vec::new();
            loop {
                match pipe.read(&mut buf).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        carry.extend_from_slice(&buf[..n]);
                        // (Whole UTF-8 characters only: a piece cut mid-character waits for the rest.)
                        let good = match std::str::from_utf8(&carry) {
                            Ok(_) => carry.len(),
                            Err(e) if e.error_len().is_none() => e.valid_up_to(),
                            Err(_) => carry.len(),
                        };
                        let piece: Vec<u8> = carry.drain(..good).collect();
                        add(&out, &String::from_utf8_lossy(&piece));
                    }
                }
            }
            if !carry.is_empty() {
                add(&out, &String::from_utf8_lossy(&carry));
            }
        }));
    }
    tokio::spawn(async move {
        let status = child.wait().await;
        for r in readers {
            let _ = tokio::time::timeout(Duration::from_secs(2), r).await;
        }
        *ended_at.lock().unwrap_or_else(|p| p.into_inner()) = Some(SystemTime::now());
        *exit.lock().unwrap_or_else(|p| p.into_inner()) = Some(status.ok().and_then(|s| s.code()));
    });
    SESSIONS.lock().unwrap_or_else(|p| p.into_inner()).push(Arc::clone(&session));
    tracing::info!(id, shell = name, chars = command.chars().count(), "Harness: a command started");
    Ok(session)
}

/// Agent `agent`'s session `id`.
pub fn find(agent: &str, id: u32) -> Option<Arc<Session>> {
    SESSIONS.lock().unwrap_or_else(|p| p.into_inner()).iter().find(|s| s.agent == agent && s.id == id).cloned()
}

/// How a wait ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Waited {
    Over,
    StillRunning,
    Stopped,
}

/// **Wait for session `s`**: until it's over, `until` has passed, or
/// `stopping` says the person stopped the turn (then it's killed).
pub async fn wait(s: &Session, until: Duration, stopping: impl Fn() -> bool) -> Waited {
    let began = Instant::now();
    loop {
        if s.over() {
            return Waited::Over;
        }
        if stopping() {
            s.kill();
            // (A moment for its end to be heard.)
            for _ in 0..20 {
                if s.over() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            return Waited::Stopped;
        }
        if began.elapsed() >= until {
            return Waited::StillRunning;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// **What the model hears of session `s`** after a wait: its state, then
/// what it said since it last looked (cut to the harness's most, its start
/// and end).
pub fn report(s: &Session, waited: &Waited) -> String {
    let secs = s.started.elapsed().as_secs_f64();
    let head = match (waited, s.over()) {
        (Waited::Stopped, _) => format!("Stopped by the user after {secs:.1} s."),
        (_, true) if s.was_killed() => format!("Session {} was stopped after {secs:.1} s.", s.id),
        (_, true) => match s.code() {
            Some(code) => format!("Exit code: {code} · {secs:.1} s · {}", s.shell),
            None => format!("Ended with no exit code after {secs:.1} s."),
        },
        (_, false) => format!(
            "Still running after {secs:.0} s, as session {} in the background: read_output waits for more of its output, write_stdin types into it, kill_command stops it. It's stopped when your turn ends.",
            s.id
        ),
    };
    let (text, cut) = s.unread();
    let text = text.trim_end();
    let body = if text.is_empty() { "(No output.)".to_string() } else { super::tools::cut(text) };
    let lead = if cut { "(Its earliest output was too long to keep.)\n" } else { "" };
    format!("{head}\nOutput:\n{lead}{body}")
}

/// **Type `chars` into session `s`** (a newline only where `chars` has one).
pub async fn write(s: &Session, chars: &str) -> Result<(), String> {
    use tokio::io::AsyncWriteExt;
    if s.over() {
        return Err(format!("Session {} has ended.", s.id));
    }
    let mut guard = s.stdin.lock().await;
    let Some(input) = guard.as_mut() else { return Err(format!("Session {} takes no input.", s.id)) };
    input.write_all(chars.as_bytes()).await.map_err(|e| format!("Couldn't type into session {} ({e}).", s.id))?;
    input.flush().await.map_err(|e| format!("Couldn't type into session {} ({e}).", s.id))
}

/// **Every session of agent `agent` ended** (the turn is over): those still
/// running killed, all forgotten. How many were running.
pub fn kill_all(agent: &str) -> Vec<Arc<Session>> {
    let mine: Vec<Arc<Session>> = {
        let mut all = SESSIONS.lock().unwrap_or_else(|p| p.into_inner());
        let (mine, rest): (Vec<_>, Vec<_>) = all.drain(..).partition(|s| s.agent == agent);
        *all = rest;
        mine
    };
    let running: Vec<Arc<Session>> = mine.iter().filter(|s| !s.over()).cloned().collect();
    for s in &running {
        s.kill();
    }
    if !running.is_empty() {
        tracing::info!(agent, killed = running.len(), "Harness: commands still running when the turn ended were stopped");
    }
    mine
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shell_is_picked_as_asked_else_this_pcs_own() {
        assert_eq!(shell_of(Some("bash")), ShellKind::Bash);
        assert_eq!(shell_of(Some("CMD")), ShellKind::Cmd);
        assert_eq!(shell_of(Some("pwsh")), ShellKind::PowerShell);
        assert_eq!(shell_of(None), if cfg!(windows) { ShellKind::PowerShell } else { ShellKind::Bash });
    }

    #[test]
    fn output_keeps_its_end_and_what_was_read() {
        let out = Mutex::new(Out::default());
        add(&out, "hello ");
        out.lock().unwrap().read_to = 6;
        add(&out, &"x".repeat(OUTPUT_KEEP));
        let o = out.lock().unwrap();
        assert_eq!(o.text.len(), OUTPUT_KEEP);
        assert_eq!(o.dropped, 6);
        assert_eq!(o.read_to, 0);
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn a_command_runs_and_says_its_exit_code() {
        let dir = std::env::temp_dir();
        let s = start("exectest", "c1", &dir, "Write-Output 'beds ok'; exit 3", ShellKind::PowerShell).await.unwrap();
        assert_eq!(wait(&s, Duration::from_secs(60), || false).await, Waited::Over);
        let said = report(&s, &Waited::Over);
        assert!(said.starts_with("Exit code: 3"), "{said}");
        assert!(said.contains("beds ok"), "{said}");
        // A long one goes on in the background, and is killed with the turn.
        let slow = start("exectest", "c2", &dir, "Write-Output start; Start-Sleep -Seconds 30", ShellKind::PowerShell).await.unwrap();
        assert_eq!(wait(&slow, Duration::from_millis(1500), || false).await, Waited::StillRunning);
        assert!(report(&slow, &Waited::StillRunning).contains(&format!("as session {}", slow.id)));
        assert!(find("exectest", slow.id).is_some());
        let ended = kill_all("exectest");
        assert_eq!(ended.len(), 2);
        assert!(wait(&slow, Duration::from_secs(10), || false).await == Waited::Over);
        assert!(slow.was_killed());
        assert!(find("exectest", slow.id).is_none());
    }
}
