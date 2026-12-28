//! **The plan's newest models, as Claude Code knows them** (28 Dec 2026).
//!
//! The plan's list was Yap's own (`MODELS`), so a Claude that came out after
//! a build (Opus 5.6) wasn't offered until Yap was updated, though the
//! person's own Claude Code, which updates itself, already ran it. Claude
//! Code lists no models, but it does know each family's newest: its aliases
//! `opus`, `fable`, `sonnet` and `haiku` are always the newest of each, and
//! a run's first line (`system`/`init`) names the full id the alias became.
//!
//! So Yap asks it, **offline**: one short run per family with a stand-in key
//! (`yap-offline`, never the person's sign-in) and the API pointed at a
//! closed port on this PC, so nothing leaves the PC and nothing is spent on
//! the plan; no retries (`CLAUDE_CODE_MAX_RETRIES=0`), no settings, hooks,
//! plugins, MCP servers or tools of the person's (`--setting-sources ""`,
//! `--strict-mcp-config`, `--tools ""`), nothing kept on disk
//! (`--no-session-persistence`), and the run ended as soon as that first
//! line is read. A family's answer is taken only when it reads as one of
//! that family's full ids (`claude-opus-5-6`), newer than any Yap has for
//! it: an alias Claude Code doesn't know comes back as it was typed.
//!
//! Asked only for someone on the plan (Yap starts nobody else's Claude
//! Code), at most once a day and whenever Claude Code's version changes (an
//! update is what brings a new model). What it found is kept in
//! `claude_plan_models.json` (a cache: asked again if lost) and added to the
//! plan's list ([`super::catalog`]); the pickers' list follows at once
//! (`model_catalog::keep_own_lists`).

use std::io::{BufRead, BufReader};
use std::process::Stdio;
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ai::claude_code::cli;

/// The families asked about, as Claude Code's aliases.
pub const FAMILIES: [&str; 4] = ["opus", "fable", "sonnet", "haiku"];

/// How long one family's run may take to say its model (it says it in a
/// fraction of a second).
const ASK_TIMEOUT: Duration = Duration::from_secs(20);

/// Asked again after a day, or at once when Claude Code's version changed.
const ASK_EVERY_SECS: u64 = 24 * 60 * 60;

/// What a run is pointed at instead of Anthropic: a closed port on this PC
/// (the discard port), so the run's one request goes nowhere.
const NOWHERE: &str = "http://127.0.0.1:9";

/// What Yap found, as kept in `claude_plan_models.json`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Learned {
    /// The Claude Code version last asked.
    pub version: String,
    /// When it was last asked (unix secs).
    pub asked_at: u64,
    /// Each family's newest, by full id.
    pub models: Vec<String>,
}

/// A full id of `family`'s, and its version: `claude-opus-5-6` → (5, 6),
/// `claude-opus-6` → (6, 0). Never an alias, a dated snapshot or another
/// family's. Pure.
pub fn family_version(id: &str, family: &str) -> Option<(u32, u32)> {
    let rest = id.strip_prefix("claude-")?.strip_prefix(family)?.strip_prefix('-')?;
    let mut parts = rest.split('-');
    let small = |p: &str| (1..=3).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit());
    let major = parts.next().filter(|p| small(p))?.parse().ok()?;
    let minor = match parts.next() {
        None => 0,
        Some(p) if small(p) && p.len() <= 2 => p.parse().ok()?,
        Some(_) => return None,
    };
    parts.next().is_none().then_some((major, minor))
}

/// The family of a Claude id Yap knows the families of, and its version. Pure.
pub fn family_of(id: &str) -> Option<(&'static str, (u32, u32))> {
    FAMILIES.iter().find_map(|f| family_version(id, f).map(|v| (*f, v)))
}

/// A full id as people say it: `claude-opus-5-6` → "Claude Opus 5.6",
/// `claude-opus-6` → "Claude Opus 6". Pure.
pub fn name_of(id: &str) -> String {
    let Some(rest) = id.strip_prefix("claude-") else { return id.to_string() };
    let mut parts = rest.split('-');
    let family = parts.next().unwrap_or_default();
    let mut word = family.chars();
    let family = word.next().map(|c| c.to_ascii_uppercase().to_string() + word.as_str()).unwrap_or_default();
    let version: Vec<&str> = parts.collect();
    format!("Claude {family} {}", version.join(".")).trim_end().to_string()
}

/// The model `line` names, when it's a run's `system`/`init` line and the
/// model is a full id of `family`'s. Pure.
pub fn model_of_init(line: &str, family: &str) -> Option<String> {
    let v: Value = serde_json::from_str(line.trim()).ok()?;
    if v["type"] != "system" || v["subtype"] != "init" {
        return None;
    }
    let model = v["model"].as_str()?.trim().to_ascii_lowercase();
    family_version(&model, family).map(|_| model)
}

/// `known` with `found` taken in: each family's newest kept, a newer one in
/// its place. Pure.
pub fn merge(known: &[String], found: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in known.iter().chain(found) {
        let Some((family, version)) = family_of(id) else { continue };
        match out.iter().position(|x| family_of(x).is_some_and(|(f, _)| f == family)) {
            Some(at) => {
                if family_of(&out[at]).is_some_and(|(_, v)| version > v) {
                    out[at] = id.clone();
                }
            }
            None => out.push(id.clone()),
        }
    }
    out
}

/// Is it time to ask: never asked, Claude Code's version changed, or a day
/// gone by (a clock that went back counts as due). Pure.
pub fn due(learned: &Learned, version: &str, now: u64) -> bool {
    learned.asked_at == 0 || learned.version != version || now < learned.asked_at || now - learned.asked_at >= ASK_EVERY_SECS
}

/// What Claude Code's aliases are now, as far as Yap has asked.
pub fn known() -> Vec<String> {
    with_store(|l| l.models.clone()).unwrap_or_default()
}

/// The arguments of one family's run.
pub fn args(family: &str) -> Vec<String> {
    [
        "-p",
        "--model",
        family,
        "--output-format",
        "stream-json",
        "--verbose",
        "--setting-sources",
        "",
        "--strict-mcp-config",
        "--tools",
        "",
        "--no-session-persistence",
        ".",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

/// The environment of a run: Yap's cleaned one, with the stand-in key and
/// the API pointed nowhere ([module docs](self)).
pub fn env() -> Vec<(std::ffi::OsString, std::ffi::OsString)> {
    let mut env = cli::clean_env(crate::shell::child_env::vars());
    for (k, v) in [
        ("ANTHROPIC_API_KEY", "yap-offline"),
        ("ANTHROPIC_BASE_URL", NOWHERE),
        ("CLAUDE_CODE_MAX_RETRIES", "0"),
        ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1"),
        ("DISABLE_AUTOUPDATER", "1"),
    ] {
        env.push((k.into(), v.into()));
    }
    env
}

/// Ask Claude Code which model `family`'s alias is now. `None`: it didn't
/// say (an older Claude Code that refused a flag, a family it doesn't have).
fn ask(program: &cli::Program, family: &str) -> Option<String> {
    let mut cmd = program.command(&args(family)).ok()?;
    cmd.env_clear().envs(env());
    cmd.current_dir(std::env::temp_dir()).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = cmd.spawn().ok()?;
    crate::shell::procs::end_with_yap(&child);
    let stdout = child.stdout.take()?;
    let (tx, rx) = std::sync::mpsc::channel();
    let fam = family.to_string();
    std::thread::spawn(move || {
        // The first lines only: init comes first, before any request.
        for line in BufReader::new(stdout).lines().take(50) {
            let Ok(line) = line else { break };
            if line.contains("\"init\"") {
                let _ = tx.send(model_of_init(&line, &fam));
                return;
            }
        }
        let _ = tx.send(None);
    });
    let found = rx.recv_timeout(ASK_TIMEOUT).ok().flatten();
    let _ = child.kill();
    let _ = child.wait();
    found
}

/// One check at a time.
static ASKING: Mutex<()> = Mutex::new(());

/// Ask Claude Code about every family when it's due (blocking: a few
/// process starts). `true` when the plan's list changed.
pub fn check() -> bool {
    let Ok(_one) = ASKING.try_lock() else { return false };
    let status = cli::status();
    if !status.installed || status.too_old {
        return false;
    }
    let version = status.version.clone().unwrap_or_default();
    let now = now_secs();
    if !with_store(|l| due(l, &version, now)).unwrap_or(false) {
        return false;
    }
    let Some(program) = cli::find() else { return false };
    let found: Vec<String> = FAMILIES.iter().filter_map(|f| ask(&program, f)).collect();
    tracing::info!(families = FAMILIES.len(), answered = found.len(), "Claude plan: asked Claude Code for its newest models");
    with_store(|l| {
        let models = merge(&l.models, &found);
        let changed = models != l.models;
        if changed {
            tracing::info!(models = ?models, "Claude plan: Claude Code's newest models");
        }
        *l = Learned { version, asked_at: now, models };
        save(l);
        changed
    })
    .unwrap_or(false)
}

/// Check now if due, off the caller's thread, after Claude Code's own
/// update when that's due; the pickers are told when the list changed.
pub fn check_soon() {
    if crate::shell::e2e::active() {
        return; // a test run's lists are its own
    }
    std::thread::spawn(|| {
        // Claude Code itself kept current first (once a day: `updater`), so
        // what it's asked is its newest.
        crate::ai::claude_code::updater::run_if_due(&crate::config::load());
        if check() {
            super::list_changed();
        }
    });
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

// ---------------------------------------------------------------- the store

#[cfg(not(test))]
static STORE: Mutex<Option<Learned>> = Mutex::new(None);

#[cfg(not(test))]
fn path() -> std::path::PathBuf {
    crate::config::data_dir().join("claude_plan_models.json")
}

#[cfg(not(test))]
fn with_store<R>(f: impl FnOnce(&mut Learned) -> R) -> Option<R> {
    let mut guard = STORE.lock().ok()?;
    let store = SAVER.loaded(&mut guard, &path(), true);
    Some(f(store))
}

#[cfg(test)]
thread_local! {
    static TEST_STORE: std::cell::RefCell<Learned> = std::cell::RefCell::new(Learned::default());
}

#[cfg(test)]
fn with_store<R>(f: impl FnOnce(&mut Learned) -> R) -> Option<R> {
    TEST_STORE.with(|s| Some(f(&mut s.borrow_mut())))
}

/// A test's own: what Claude Code's aliases are.
#[cfg(test)]
pub fn set_known_for_test(models: &[&str]) {
    with_store(|l| l.models = models.iter().map(|s| s.to_string()).collect());
}

/// claude_plan_models.json's saves: a cache (asked again if lost), so a
/// failed save is only logged.
#[cfg_attr(test, allow(dead_code))]
pub static SAVER: crate::shell::saving::Saver = crate::shell::saving::Saver::quiet("claudePlanModels", "your Claude plan's newest models", save_now);

#[cfg_attr(test, allow(dead_code))]
fn save_now() -> Result<(), crate::shell::saving::SaveError> {
    with_store(|l| save(l));
    SAVER.check()
}

#[cfg(not(test))]
fn save(l: &Learned) {
    let _ = SAVER.write_json(&path(), l, true);
}

#[cfg(test)]
fn save(_: &Learned) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_familys_full_ids_are_taken() {
        assert_eq!(family_version("claude-opus-5-6", "opus"), Some((5, 6)));
        assert_eq!(family_version("claude-opus-6", "opus"), Some((6, 0)));
        assert_eq!(family_version("claude-opus-5-6", "sonnet"), None);
        assert_eq!(family_version("opus", "opus"), None, "an alias Claude Code didn't know comes back as typed");
        assert_eq!(family_version("claude-opus-4-5-20251101", "opus"), None, "a dated snapshot");
        assert_eq!(family_version("claude-opus-latest", "opus"), None);
        assert_eq!(family_version("claude-opus-5-6[1m]", "opus"), None);
        assert_eq!(family_of("claude-fable-5-2"), Some(("fable", (5, 2))));
        assert_eq!(name_of("claude-opus-5-6"), "Claude Opus 5.6");
        assert_eq!(name_of("claude-sonnet-6"), "Claude Sonnet 6");
    }

    #[test]
    fn the_init_line_names_the_model() {
        // As Claude Code 2.1.358 prints it, signed out and offline.
        let line = r#"{"type":"system","subtype":"init","cwd":"/tmp","session_id":"s","tools":[],"model":"claude-opus-5-6","permissionMode":"default","apiKeySource":"ANTHROPIC_API_KEY"}"#;
        assert_eq!(model_of_init(line, "opus").as_deref(), Some("claude-opus-5-6"));
        assert_eq!(model_of_init(line, "sonnet"), None, "another family's");
        let unknown = r#"{"type":"system","subtype":"init","model":"mythos"}"#;
        assert_eq!(model_of_init(unknown, "mythos"), None);
        assert_eq!(model_of_init(r#"{"type":"system","subtype":"api_retry","model":"claude-opus-5-6"}"#, "opus"), None);
        assert_eq!(model_of_init("not json", "opus"), None);
    }

    #[test]
    fn a_newer_model_takes_its_familys_place_never_an_older_one() {
        let known = vec!["claude-opus-5-5".to_string(), "claude-haiku-5-5".to_string()];
        let found = vec!["claude-opus-5-6".to_string(), "claude-haiku-5-4".to_string(), "claude-sonnet-5-6".to_string()];
        assert_eq!(merge(&known, &found), ["claude-opus-5-6", "claude-haiku-5-5", "claude-sonnet-5-6"]);
        assert_eq!(merge(&known, &[]), known, "nothing found: nothing forgotten");
    }

    #[test]
    fn asked_once_a_day_and_after_an_update() {
        let l = Learned { version: "2.1.358".into(), asked_at: 1_000_000, models: vec![] };
        assert!(!due(&l, "2.1.358", 1_000_000 + 3600));
        assert!(due(&l, "2.1.358", 1_000_000 + ASK_EVERY_SECS));
        assert!(due(&l, "2.1.359", 1_000_000 + 60), "Claude Code updated");
        assert!(due(&l, "2.1.358", 999_000), "the clock went back");
        assert!(due(&Learned::default(), "2.1.358", 1_000_000), "never asked");
    }

    #[test]
    fn a_run_is_offline_and_leaves_nothing_behind() {
        let a = args("opus");
        let after = |flag: &str| a.iter().position(|x| x == flag).and_then(|i| a.get(i + 1)).map(String::as_str);
        assert_eq!(after("--model"), Some("opus"));
        assert_eq!(after("--setting-sources"), Some(""), "none of the person's settings, hooks or plugins");
        assert_eq!(after("--tools"), Some(""));
        assert!(a.iter().any(|x| x == "--no-session-persistence") && a.iter().any(|x| x == "--strict-mcp-config"));
        let env = env();
        let get = |k: &str| env.iter().rev().find(|(n, _)| n == k).map(|(_, v)| v.to_string_lossy().into_owned());
        assert_eq!(get("ANTHROPIC_BASE_URL").as_deref(), Some(NOWHERE));
        assert_eq!(get("ANTHROPIC_API_KEY").as_deref(), Some("yap-offline"), "never the person's sign-in");
        assert_eq!(get("CLAUDE_CODE_MAX_RETRIES").as_deref(), Some("0"));
    }

    /// The Claude Code on this PC, really asked (offline): `cargo test --lib
    /// -- --ignored asks_the_real_claude_code`.
    #[test]
    #[ignore]
    fn asks_the_real_claude_code() {
        let program = cli::find().expect("Claude Code on this PC");
        for f in FAMILIES {
            let model = ask(&program, f);
            eprintln!("{f} → {model:?}");
            assert!(model.is_some_and(|m| family_version(&m, f).is_some()), "{f}");
        }
    }
}
