//! **Finding the person's Codex** (19 Dec 2026): `codex.exe` itself, its
//! version and whether it's signed in.
//!
//! - **Where**: the standalone install (`%LOCALAPPDATA%\Programs\OpenAI\Codex\bin`),
//!   then npm's own copy of the native program (`%APPDATA%\npm\node_modules\
//!   @openai\codex\…\vendor\x86_64-pc-windows-msvc\bin\codex.exe`: the
//!   `codex.cmd` shim only starts node, which starts it), then `codex.exe` on
//!   `PATH`. Never the shim: nothing then goes through `cmd`, and nothing Yap
//!   sends is on a command line anyway (it all goes over stdin).
//! - **Version**: `codex --version` ("codex-cli 0.172.0"); older than
//!   [`MIN_VERSION`] (the protocol Yap was built against) is "too old".
//! - **Signed in**: `codex login status`, its exit code only — what it prints
//!   (an account) is never read past its first word.
//! - Cached [`STATUS_FOR`]; a test run finds none unless it sets its stand-in
//!   (`YAP_CODEX_EXE` + `YAP_CODEX_ARGS_PREFIX`, or [`set_test_program`]), so the
//!   e2e suite never reaches the person's own.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The oldest Codex Yap drives: the app-server protocol it was built against.
pub const MIN_VERSION: &str = "0.172.0";
/// How long a [`status`] is kept.
const STATUS_FOR: Duration = Duration::from_secs(30);

/// A Codex program: its path, and arguments before Codex's own (a test's
/// stand-in: `["fake-codex", "<script>"]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub path: PathBuf,
    pub prefix: Vec<String>,
}

impl Program {
    /// A command running it with `args`: no console window; stdio and the
    /// environment are the caller's.
    pub fn command(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new(&self.path);
        cmd.args(&self.prefix).args(args);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        cmd
    }
}

/// **Codex on this PC**, else `None`.
pub fn find() -> Option<Program> {
    #[cfg(debug_assertions)]
    if let Some(p) = debug_override() {
        return Some(p);
    }
    if crate::shell::e2e::active() && !crate::shell::lab::live() {
        return None;
    }
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let roaming = std::env::var_os("APPDATA").map(PathBuf::from);
    find_in(local.as_deref(), roaming.as_deref(), std::env::var_os("PATH").as_deref())
}

/// [`find`] in given folders. Pure but for the file system.
pub fn find_in(local: Option<&Path>, roaming: Option<&Path>, path: Option<&std::ffi::OsStr>) -> Option<Program> {
    let program = |p: PathBuf| Program { path: p, prefix: Vec::new() };
    let standalone = local.map(|l| l.join("Programs").join("OpenAI").join("Codex").join("bin").join("codex.exe"));
    let npm = roaming.map(|r| r.join("npm").join("node_modules").join("@openai").join("codex").join("node_modules").join("@openai").join("codex-win32-x64").join("vendor").join("x86_64-pc-windows-msvc").join("bin").join("codex.exe"));
    for c in [standalone, npm].into_iter().flatten() {
        if c.is_file() {
            return Some(program(c));
        }
    }
    let path = path?;
    std::env::split_paths(path).map(|d| d.join("codex.exe")).find(|c| c.is_file()).map(program)
}

#[cfg(debug_assertions)]
static TEST_PROGRAM: Mutex<Option<Program>> = Mutex::new(None);

/// **A test run's stand-in from now on** (debug builds, `e2e_codex_script`):
/// `program`, or back to `YAP_CODEX_EXE` / nothing. The next [`status`]
/// probes it afresh.
#[cfg(debug_assertions)]
pub fn set_test_program(program: Option<Program>) {
    *TEST_PROGRAM.lock().unwrap_or_else(|p| p.into_inner()) = program;
    forget();
}

#[cfg(debug_assertions)]
fn debug_override() -> Option<Program> {
    if let Some(p) = TEST_PROGRAM.lock().unwrap_or_else(|p| p.into_inner()).clone() {
        return Some(p);
    }
    let exe = std::env::var_os("YAP_CODEX_EXE").filter(|v| !v.is_empty())?;
    let prefix = std::env::var("YAP_CODEX_ARGS_PREFIX").ok().and_then(|v| serde_json::from_str::<Vec<String>>(&v).ok()).unwrap_or_default();
    Some(Program { path: PathBuf::from(exe), prefix })
}

/// What Yap knows of Codex on this PC.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub installed: bool,
    /// "0.172.0".
    pub version: Option<String>,
    pub too_old: bool,
    pub signed_in: bool,
}

impl Status {
    /// Ready for a turn: there, new enough, signed in.
    pub fn usable(&self) -> bool {
        self.installed && !self.too_old && self.signed_in
    }
}

static STATUS: Mutex<Option<(Instant, Status)>> = Mutex::new(None);

/// Forget the kept [`status`] (a sign-in, a test's stand-in changed).
pub fn forget() {
    *STATUS.lock().unwrap_or_else(|p| p.into_inner()) = None;
}

/// **Codex's status** (kept [`STATUS_FOR`]). Runs programs: off the async
/// runtime.
pub fn status() -> Status {
    if let Some((at, s)) = STATUS.lock().unwrap_or_else(|p| p.into_inner()).clone() {
        if at.elapsed() < STATUS_FOR {
            return s;
        }
    }
    let s = probe();
    *STATUS.lock().unwrap_or_else(|p| p.into_inner()) = Some((Instant::now(), s.clone()));
    s
}

/// **Codex on this PC, for the page** (Settings → Yap Code, the model chip):
/// probed afresh when `fresh`.
#[tauri::command]
pub async fn codex_status(fresh: Option<bool>) -> Status {
    if fresh.unwrap_or(false) {
        forget();
    }
    tauri::async_runtime::spawn_blocking(status).await.unwrap_or_default()
}

/// The kept status, without probing (a page's quick look); `None` before one.
pub fn status_kept() -> Option<Status> {
    STATUS.lock().unwrap_or_else(|p| p.into_inner()).clone().map(|(_, s)| s)
}

fn probe() -> Status {
    let Some(program) = find() else { return Status::default() };
    let run = |args: &[&str]| -> Option<std::process::Output> {
        let mut cmd = program.command(args);
        crate::shell::child_env::apply(&mut cmd);
        cmd.stdin(std::process::Stdio::null()).output().ok()
    };
    let version = run(&["--version"]).filter(|o| o.status.success()).and_then(|o| version_of(&String::from_utf8_lossy(&o.stdout)));
    let too_old = version.as_deref().is_some_and(|v| older(v, MIN_VERSION));
    let signed_in = run(&["login", "status"]).is_some_and(|o| o.status.success());
    tracing::info!(version = version.as_deref().unwrap_or("?"), too_old, signed_in, "Codex: looked at");
    Status { installed: true, version, too_old, signed_in }
}

/// "codex-cli 0.172.0" → "0.172.0". Pure.
pub fn version_of(printed: &str) -> Option<String> {
    printed.split_whitespace().find(|w| w.split('.').count() >= 2 && w.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))).map(str::to_string)
}

/// `a` older than `b` (dotted numbers). Pure.
pub fn older(a: &str, b: &str) -> bool {
    let parts = |v: &str| v.split('.').map(|p| p.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    parts(a) < parts(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_version_and_how_old() {
        assert_eq!(version_of("codex-cli 0.172.0\n").as_deref(), Some("0.172.0"));
        assert_eq!(version_of("codex-cli 1.2.3-beta").as_deref(), None);
        assert_eq!(version_of("nothing here"), None);
        assert!(older("0.171.9", MIN_VERSION) && !older("0.172.0", MIN_VERSION) && !older("0.179.0", MIN_VERSION) && !older("1.0.0", MIN_VERSION));
    }

    #[test]
    fn found_in_the_standalone_install_then_npms_native_copy_then_path() {
        let dir = std::env::temp_dir().join(format!("yap-codex-find-{}", std::process::id()));
        let npm = dir.join("roaming").join("npm").join("node_modules").join("@openai").join("codex").join("node_modules").join("@openai").join("codex-win32-x64").join("vendor").join("x86_64-pc-windows-msvc").join("bin");
        std::fs::create_dir_all(&npm).unwrap();
        std::fs::write(npm.join("codex.exe"), b"").unwrap();
        let found = find_in(Some(&dir.join("local")), Some(&dir.join("roaming")), None).unwrap();
        assert_eq!(found.path, npm.join("codex.exe"));
        let standalone = dir.join("local").join("Programs").join("OpenAI").join("Codex").join("bin");
        std::fs::create_dir_all(&standalone).unwrap();
        std::fs::write(standalone.join("codex.exe"), b"").unwrap();
        assert_eq!(find_in(Some(&dir.join("local")), Some(&dir.join("roaming")), None).unwrap().path, standalone.join("codex.exe"));
        assert_eq!(find_in(Some(&dir.join("x")), Some(&dir.join("y")), None), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
