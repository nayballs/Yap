//! **The environment a program Yap starts gets**: Yap's own, minus what a
//! dev run's launch chain set up for Yap itself.
//!
//! Yap - Dev runs as `scripts/dev.bat` → npm → the Tauri CLI → `cargo run`,
//! and each adds to the environment Yap inherits: dev.bat its
//! `CARGO_TARGET_DIR`, `WEBVIEW2_*` (a web view folder of its own, a
//! debugging port) and `YAP_DEV_*`; npm its `npm_*`, `INIT_CWD`, `NODE`,
//! `COLOR`, `EDITOR` and a `node_modules\.bin` folder for every folder up to
//! the drive's root; the Tauri CLI its `TAURI_*`; cargo and rustup `CARGO_*`,
//! `RUSTUP_TOOLCHAIN`, `RUST_RECURSION_COUNT`, `LD_LIBRARY_PATH` and, on
//! `PATH`, the target folder, the toolchain's and every native library
//! folder a build script names (whisper-rs-sys alone: about 200). Handed on,
//! they broke the person's own work (13 Dec 2026, a Code chat in another
//! project):
//! - `PATH` at 26,805 characters: cmd.exe reads the first 8,191, so `node`
//!   fell off the end and every `npm run` failed;
//! - `CARGO_TARGET_DIR`: their cargo builds went into Yap - Dev's own folder;
//! - `WEBVIEW2_*`: another WebView2 app started from a chat opened Yap's web
//!   view folder with other arguments and hung, with no window and no error.
//!
//! [`vars`] is Yap's environment with those taken off ([`clean`]). One the
//! person's own Windows environment sets (the registry's, as Explorer gives
//! it) keeps that value instead. `PATH` loses the chain's folders (one
//! that's on the person's own `PATH` stays) and its repeats. npm's and
//! cargo's go only when npm or cargo is in the chain (their own variables
//! say so), so a Yap started from Explorer passes on all it has, but for
//! `WEBVIEW2_*`: those are Yap's own web views', whoever set them.
//!
//! Every program Yap starts for the person goes through it: Claude Code
//! (`ai/claude_code/cli.rs` [`clean_env`](crate::ai::claude_code::cli::clean_env)'s
//! callers), dev servers, ▶ Run, connectors' programs, Git, gh, editors,
//! browsers, File Explorer. Not Yap's own exe (`yap.exe diarize`…) or its
//! sidecars (llama.cpp, the voices), which may need what cargo set up. A file
//! or app opened through Windows' shell (the opener plugin,
//! `ShellExecuteExW`) still gets Yap's own environment.

use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

/// Yap's environment, as a program it starts gets it ([module docs](self)).
pub fn vars() -> Vec<(OsString, OsString)> {
    clean(std::env::vars_os(), &own, std::env::current_exe().ok().as_deref())
}

/// `cmd` given [`vars`] as its whole environment. Call it first: it clears
/// what was set on `cmd` before it; what's set after it counts.
pub fn apply(cmd: &mut std::process::Command) -> &mut std::process::Command {
    cmd.env_clear().envs(vars())
}

/// [`apply`] for a tokio command.
pub fn apply_tokio(cmd: &mut tokio::process::Command) -> &mut tokio::process::Command {
    cmd.env_clear().envs(vars())
}

/// Which launchers Yap ran under, by what each leaves behind.
#[derive(Clone, Copy, Debug, Default)]
struct Chain {
    /// npm ran a script (`npm_lifecycle_event`, `npm_execpath`).
    npm: bool,
    /// `cargo run` (`CARGO_MANIFEST_DIR`) or a rustup proxy
    /// (`RUST_RECURSION_COUNT`) started it.
    cargo: bool,
}

impl Chain {
    /// Whether the variable `name` is one the chain set for Yap.
    fn set(&self, name: &str) -> bool {
        let up = name.to_ascii_uppercase();
        if up.starts_with("WEBVIEW2_") || up.starts_with("TAURI_") || up.starts_with("YAP_DEV_") {
            return true;
        }
        if self.npm && (up.starts_with("NPM_") || ["INIT_CWD", "NODE", "COLOR", "EDITOR"].contains(&up.as_str())) {
            return true;
        }
        let cargo_own = (up == "CARGO" || up.starts_with("CARGO_")) && up != "CARGO_HOME";
        let rustup_own = ["RUSTUP_TOOLCHAIN", "RUSTUP_TOOLCHAIN_SOURCE", "RUST_RECURSION_COUNT", "LD_LIBRARY_PATH"].contains(&up.as_str());
        self.cargo && (cargo_own || rustup_own)
    }
}

/// **`vars` without what the launch chain set up for Yap** ([module
/// docs](self)): each such variable taken off, or set to the person's own
/// value where `own` has one; `PATH` without the chain's folders (one on
/// `own("PATH")` stays) and without repeats. `own(name)`: the person's own
/// Windows environment's value (`"PATH"`: the system's and theirs, joined);
/// `exe`: Yap's (`cargo run`'s folders are inside its folder). Order kept. Pure.
pub fn clean(
    vars: impl IntoIterator<Item = (OsString, OsString)>,
    own: &dyn Fn(&str) -> Option<OsString>,
    exe: Option<&Path>,
) -> Vec<(OsString, OsString)> {
    let vars: Vec<(OsString, OsString)> = vars.into_iter().collect();
    let value = |name: &str| vars.iter().find(|(k, _)| k.to_string_lossy().eq_ignore_ascii_case(name)).map(|(_, v)| v.clone());
    let chain = Chain {
        npm: value("npm_lifecycle_event").is_some() || value("npm_execpath").is_some(),
        cargo: value("CARGO_MANIFEST_DIR").is_some() || value("RUST_RECURSION_COUNT").is_some(),
    };
    let mut folders: Vec<PathBuf> = Vec::new();
    if chain.cargo {
        folders.extend(value("CARGO_TARGET_DIR").map(PathBuf::from));
        if value("CARGO_MANIFEST_DIR").is_some() {
            // The profile's folder (`target\debug`): a test's exe is in its `deps`.
            let folder = exe.and_then(Path::parent);
            let folder = folder.filter(|f| f.file_name().is_some_and(|n| n.eq_ignore_ascii_case("deps"))).and_then(Path::parent).or(folder);
            folders.extend(folder.map(Path::to_path_buf));
        }
        let rustup = value("RUSTUP_HOME").map(PathBuf::from).or_else(|| value("USERPROFILE").map(|h| PathBuf::from(h).join(".rustup")));
        folders.extend(rustup.map(|r| r.join("toolchains")));
    }
    let dirs: Vec<String> = folders.iter().map(|d| norm(d.as_os_str())).filter(|d| !d.is_empty()).collect();
    let mut out = Vec::with_capacity(vars.len());
    for (k, v) in &vars {
        let name = k.to_string_lossy();
        if name.eq_ignore_ascii_case("PATH") {
            out.push((k.clone(), clean_path(v, chain, &dirs, own)));
        } else if chain.set(&name) {
            if let Some(mine) = own(&name) {
                out.push((k.clone(), mine));
            }
        } else {
            out.push((k.clone(), v.clone()));
        }
    }
    out
}

/// `path` without the chain's folders (under one of `dirs`; npm's
/// `node_modules\.bin` and `node-gyp-bin`) unless the person's own `PATH`
/// has it, and without empty entries and repeats (the first kept).
fn clean_path(path: &OsStr, chain: Chain, dirs: &[String], own: &dyn Fn(&str) -> Option<OsString>) -> OsString {
    let mut mine: Option<HashSet<String>> = None;
    let mut seen: HashSet<String> = HashSet::new();
    let mut kept: Vec<PathBuf> = Vec::new();
    for entry in std::env::split_paths(path) {
        let n = norm(entry.as_os_str());
        if n.is_empty() || !seen.insert(n.clone()) {
            continue;
        }
        let chains = dirs.iter().any(|d| n == *d || n.starts_with(&format!("{d}{SEP}"))) || (chain.npm && is_npm_bin(&n));
        if chains {
            let mine = mine.get_or_insert_with(|| own("PATH").map(|p| std::env::split_paths(&p).map(|e| norm(e.as_os_str())).collect()).unwrap_or_default());
            if !mine.contains(&n) {
                continue;
            }
        }
        kept.push(entry);
    }
    std::env::join_paths(kept).unwrap_or_else(|_| path.to_os_string())
}

#[cfg(windows)]
const SEP: char = '\\';
#[cfg(not(windows))]
const SEP: char = '/';

/// A folder npm puts on a script's `PATH`: a `node_modules\.bin`, or its
/// run-script's `node-gyp-bin`. `n` is [`norm`]ed.
fn is_npm_bin(n: &str) -> bool {
    let bin = format!("{SEP}node_modules{SEP}.bin");
    n.ends_with(&bin) || n.contains(&format!("{bin}{SEP}")) || (n.contains(&format!("{SEP}node_modules{SEP}")) && n.ends_with(&format!("{SEP}node-gyp-bin")))
}

/// A `PATH` entry as Windows compares them: no quotes or spaces around it,
/// backslashes, no trailing one, case ignored. (Elsewhere: as it is, without
/// a trailing slash.)
fn norm(p: &OsStr) -> String {
    let s = p.to_string_lossy();
    let s = s.trim().trim_matches('"').trim();
    if cfg!(windows) {
        s.replace('/', "\\").trim_end_matches('\\').to_ascii_lowercase()
    } else {
        s.trim_end_matches('/').to_string()
    }
}

/// The person's own Windows environment's `name`, as Explorer would give it:
/// theirs (`HKCU\Environment`) over the system's, environment strings
/// expanded; `PATH` the system's and theirs joined.
#[cfg(windows)]
fn own(name: &str) -> Option<OsString> {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    const SYSTEM: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment";
    const USER: &str = "Environment";
    let system = registry_string(HKEY_LOCAL_MACHINE, SYSTEM, name);
    let user = registry_string(HKEY_CURRENT_USER, USER, name);
    if !name.eq_ignore_ascii_case("PATH") {
        return user.or(system);
    }
    match (system, user) {
        (Some(mut both), Some(user)) => {
            both.push(";");
            both.push(user);
            Some(both)
        }
        (one, other) => one.or(other),
    }
}

#[cfg(not(windows))]
fn own(_name: &str) -> Option<OsString> {
    None
}

/// A string value of `root\sub`, environment strings expanded; `None` when
/// it isn't there or is empty. Any length.
#[cfg(windows)]
fn registry_string(root: windows::Win32::System::Registry::HKEY, sub: &str, name: &str) -> Option<OsString> {
    use std::os::windows::ffi::OsStringExt;
    use windows::core::HSTRING;
    use windows::Win32::Foundation::{ERROR_MORE_DATA, ERROR_SUCCESS};
    use windows::Win32::System::Registry::{RegGetValueW, RRF_RT_REG_SZ};
    let (sub, name) = (HSTRING::from(sub), HSTRING::from(name));
    let mut len = 4_096usize;
    for _ in 0..4 {
        let mut buf = vec![0u16; len];
        let mut size = (buf.len() * 2) as u32;
        // SAFETY: reads only, into a buffer of the size given.
        let r = unsafe { RegGetValueW(root, &sub, &name, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut size)) };
        if r == ERROR_SUCCESS {
            let mut s = &buf[..(size as usize / 2).min(buf.len())];
            while let [rest @ .., 0] = s {
                s = rest;
            }
            return (!s.is_empty()).then(|| OsString::from_wide(s));
        }
        if r != ERROR_MORE_DATA {
            return None;
        }
        len = (size as usize / 2 + 1).max(len * 2);
    }
    None
}

#[cfg(test)]
mod tests;
