//! **A side chat's own worktree** (10 Dec 2026), as the Claude app gives
//! each session it starts one (the maintainer, asking for it: "Side-chat
//! worktrees"). A side chat ([`super::linked`]) started in a git workspace
//! works in a git worktree of its own, on a branch of its own, so it runs
//! beside the chat that started it instead of waiting for that chat's turn
//! to end (one Claude works in a folder at a time: the runner's rule).
//!
//! - **Made** ([`make`]) from the starting chat's own folder's commit
//!   (`HEAD`; its uncommitted changes stay there), at
//!   `<repository>/.claude/worktrees/<name>` on branch `claude/<name>`, the
//!   name from the side chat's title and a few random letters. The folder is
//!   kept out of Git (`.git/info/exclude`, never the project's own
//!   `.gitignore`) unless it's ignored already. A workspace that's part of a
//!   repository: the same part of the worktree. No Git, no commit yet, or Git
//!   refusing: no worktree, and the side chat shares the folder as before.
//! - **Where the chat works** ([`inside`]): [`super::code_chat::folder_of`]
//!   gives the worktree, the workspace's name and cap kept, so its session,
//!   file links, Environment, pull requests and dev servers are the
//!   worktree's. The chat stays listed under its workspace
//!   ([`super::code_chat::listing`] is the workspace's).
//! - **Its cap** ([`cap_at`]): a worktree's agents run under its workspace's.
//! - **Gone when unchanged** ([`chat_gone`]): a side chat deleted or archived
//!   takes its worktree and branch with it only when nothing in it changed
//!   (no file changed or new, no commit that isn't in the branch it was cut
//!   from) and no Claude works there; otherwise both stay on the PC, as the
//!   Claude app keeps a worktree with changes.
//!
//! Kept in `code_worktrees.json`, a file of its own: an older Yap that knows
//! `code_links.json` would drop a field it doesn't know when it saves.
//! The log has ids and counts, never a path or a branch.

#[cfg(not(test))]
use std::sync::Mutex;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::modes::Mode;
use super::workspaces::{self, Folder};
use crate::ai::claude_code::cli::Program;

/// Where worktrees go, under the repository's own folder (the Claude app's place), as Git writes it.
pub const DIR: &str = ".claude/worktrees";

/// That folder in repository `repo`, joined a folder at a time (never a `/` in a Windows path). Pure.
pub fn dir_in(repo: &Path) -> PathBuf {
    DIR.split('/').fold(repo.to_path_buf(), |p, part| p.join(part))
}
/// A side chat's branch: this, then its worktree's name.
pub const BRANCH_PREFIX: &str = "claude/";
/// `git worktree add` checks every file out: a big repository takes a while.
const ADD_WITHIN: Duration = Duration::from_secs(120);
const GIT_WITHIN: Duration = Duration::from_secs(15);

/// A side chat's worktree.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Kept {
    pub chat: u64,
    /// Where the chat works: the worktree, or the workspace's part of it.
    pub path: String,
    /// The worktree's own top folder.
    pub root: String,
    pub branch: String,
    /// What it was cut from: a branch's name, or a commit's short id.
    pub base: String,
    /// The commit it was cut from.
    pub base_commit: String,
    /// The workspace it belongs to (its path in `workspaces.json`).
    pub workspace: String,
    pub ts: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Store {
    worktrees: Vec<Kept>,
}

#[cfg(not(test))]
static STATE: Mutex<Option<Store>> = Mutex::new(None);

/// code_worktrees.json's saves.
pub static SAVER: crate::shell::saving::Saver = crate::shell::saving::Saver::quiet("code_worktrees", "your side chats' worktrees", save_now);

fn save_now() -> Result<(), crate::shell::saving::SaveError> {
    with_store(|s| save(s));
    SAVER.check()
}

#[cfg(not(test))]
fn path() -> PathBuf {
    super::store::data().join("code_worktrees.json")
}

#[cfg(not(test))]
fn save(s: &Store) {
    if crate::ai::eval::active() {
        return;
    }
    let _ = SAVER.write_json(&path(), s, false);
}

#[cfg(not(test))]
fn with_store<R>(f: impl FnOnce(&mut Store) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|p| p.into_inner());
    let store = guard.get_or_insert_with(|| SAVER.load(&path()));
    if SAVER.any_unread() && SAVER.refresh(&path(), store) {
        save(store);
    }
    f(store)
}

#[cfg(test)]
thread_local! {
    static TEST_STORE: std::cell::RefCell<Store> = std::cell::RefCell::new(Store::default());
}

#[cfg(test)]
fn save(_: &Store) {}

#[cfg(test)]
fn with_store<R>(f: impl FnOnce(&mut Store) -> R) -> R {
    TEST_STORE.with(|s| f(&mut s.borrow_mut()))
}

pub fn saved() -> Result<(), crate::shell::saving::SaveError> {
    SAVER.check()
}

/// Reset (`privacy/reset.rs`): the records go; the worktrees themselves are
/// the person's files and stay.
pub fn reset() {
    with_store(|s| {
        *s = Store::default();
        save(s);
    });
}

/// Download your data (`privacy/export.rs`): the file as it is, when there's anything in it.
pub fn snapshot() -> Option<serde_json::Value> {
    with_store(|s| (!s.worktrees.is_empty()).then(|| serde_json::to_value(&*s).ok()).flatten())
}

// ---- where a chat works -----------------------------------------------------------------------

/// Side chat `chat`'s worktree, while Yap keeps one for it.
pub fn of(chat: u64) -> Option<Kept> {
    with_store(|s| s.worktrees.iter().find(|k| k.chat == chat).cloned())
}

/// **Where Code chat `chat` works** in `workspace`: its worktree while it's
/// there (the workspace's name and cap kept), else the workspace.
pub fn inside(chat: u64, workspace: Folder) -> Folder {
    match of(chat) {
        Some(k) if workspaces::norm(&k.workspace) == workspaces::norm(&workspace.path) && Path::new(&k.path).is_dir() => Folder { path: k.path, ..workspace },
        _ => workspace,
    }
}

/// The workspace whose worktree `path` is (a side chat's, as kept).
pub fn workspace_of(path: &str) -> Option<Folder> {
    let at = workspaces::norm(path);
    let ws = with_store(|s| s.worktrees.iter().find(|k| workspaces::norm(&k.path) == at || workspaces::norm(&k.root) == at).map(|k| k.workspace.clone()))?;
    super::code_chat::folder_at(&ws)
}

/// **The cap on agents in the folder at `path`**: its workspace's, a side
/// chat's worktree its workspace's.
pub fn cap_at(path: &str) -> Option<Mode> {
    let at = workspaces::norm(path);
    workspaces::list().into_iter().find(|f| workspaces::norm(&f.path) == at).or_else(|| workspace_of(path)).and_then(|f| f.cap_mode())
}

// ---- made ---------------------------------------------------------------------------------------

/// A new worktree, before it's kept for a chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    pub path: String,
    pub root: String,
    pub branch: String,
    pub base: String,
    pub base_commit: String,
}

/// **The name a side chat's worktree gets**: its title's words, lower case,
/// joined by dashes (at most 40 letters), then `tag`. Pure.
pub fn name_for(title: &str, tag: &str) -> String {
    let mut out = String::new();
    for w in title.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()) {
        let w = w.to_ascii_lowercase();
        if !out.is_empty() && out.len() + 1 + w.len() > 40 {
            break;
        }
        if !out.is_empty() {
            out.push('-');
        }
        out.push_str(&w[..w.len().min(40)]);
    }
    if out.is_empty() {
        out.push_str("side-chat");
    }
    format!("{out}-{tag}")
}

/// A few random letters for a worktree's name.
fn tag() -> String {
    let mut raw = [0u8; 3];
    let _ = getrandom::fill(&mut raw);
    raw.iter().map(|b| format!("{b:02x}")).collect()
}

/// A path as Git prints it, as this PC writes it. Pure.
fn native(p: &str) -> String {
    let p = p.trim();
    if cfg!(windows) {
        p.replace('/', "\\")
    } else {
        p.to_string()
    }
}

/// `path` without Windows' `\\?\` (what `canonicalize` adds). Pure.
fn plain(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\UNC\") {
        Some(rest) => PathBuf::from(format!(r"\\{rest}")),
        None => PathBuf::from(s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()),
    }
}

/// **`git <args>` in `dir`**: what it printed, or why not (Git's own words,
/// for the model; never logged). `within`: then it's ended.
fn git(program: &Program, dir: &Path, args: &[&str], within: Duration) -> Result<String, String> {
    let mut cmd = super::changes::git_command(program, dir, args).ok_or("Couldn't run Git.")?;
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|_| "Couldn't run Git.".to_string())?;
    crate::shell::procs::end_with_yap(&child);
    let mut stdout = child.stdout.take().ok_or("Couldn't run Git.")?;
    let mut stderr = child.stderr.take().ok_or("Couldn't run Git.")?;
    let out = std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = (&mut stdout).take(1 << 20).read_to_end(&mut b);
        b
    });
    let err = std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = (&mut stderr).take(16 << 10).read_to_end(&mut b);
        b
    });
    let code = super::changes::wait_until(&mut child, Instant::now() + within);
    let out = String::from_utf8_lossy(&out.join().unwrap_or_default()).into_owned();
    let err = String::from_utf8_lossy(&err.join().unwrap_or_default()).trim().to_string();
    match code {
        Some(Some(0)) => Ok(out),
        None => Err("Git took too long.".into()),
        _ => Err(if err.is_empty() { "Git refused.".into() } else { err }),
    }
}

/// **A worktree for a side chat titled `title`**, cut from the commit the
/// folder `from` is at (the starting chat's: its uncommitted changes stay
/// there). `Ok(None)`: no worktree for it (not a Git repository, no commit
/// yet, no Git on this PC); `Err`: Git refused, in its words.
pub fn make(title: &str, from: &Path) -> Result<Option<Made>, String> {
    let Some(program) = super::changes::find_git() else { return Ok(None) };
    if !from.is_dir() {
        return Ok(None);
    }
    let Ok(top) = git(&program, from, &["rev-parse", "--show-toplevel"], GIT_WITHIN) else { return Ok(None) };
    let top = PathBuf::from(native(&top));
    let Ok(commit) = git(&program, from, &["rev-parse", "-q", "--verify", "HEAD^{commit}"], GIT_WITHIN) else { return Ok(None) };
    let commit = commit.trim().to_string();
    if commit.is_empty() || !commit.chars().all(|c| c.is_ascii_hexdigit()) {
        return Ok(None);
    }
    let branch_now = git(&program, from, &["symbolic-ref", "--short", "-q", "HEAD"], GIT_WITHIN).map(|b| b.trim().to_string()).unwrap_or_default();
    let base = if branch_now.is_empty() { commit[..commit.len().min(8)].to_string() } else { branch_now };
    // The repository's own folder (a worktree's starter's too): where its .git is.
    let common = git(&program, from, &["rev-parse", "--path-format=absolute", "--git-common-dir"], GIT_WITHIN).map(|c| PathBuf::from(native(&c))).ok();
    let repo = common.as_deref().filter(|c| c.file_name().is_some_and(|n| n.eq_ignore_ascii_case(".git"))).and_then(Path::parent).map(Path::to_path_buf).unwrap_or_else(|| top.clone());
    // The workspace's part of the repository (a workspace may be a folder inside it).
    let rel = match (std::fs::canonicalize(from), std::fs::canonicalize(&top)) {
        (Ok(f), Ok(t)) => f.strip_prefix(&t).map(Path::to_path_buf).unwrap_or_default(),
        _ => PathBuf::new(),
    };
    // A folder the commit doesn't have (one the repository ignores, or not
    // added yet) wouldn't be in the worktree: none for it.
    if !rel.as_os_str().is_empty() {
        let tree = format!("HEAD:{}", rel.to_string_lossy().replace('\\', "/"));
        if git(&program, &top, &["rev-parse", "-q", "--verify", &tree], GIT_WITHIN).is_err() {
            return Ok(None);
        }
    }
    // A name no folder or branch has yet.
    let (name, dir, branch) = {
        let mut found = None;
        for _ in 0..5 {
            let name = name_for(title, &tag());
            let dir = dir_in(&repo).join(&name);
            let branch = format!("{BRANCH_PREFIX}{name}");
            let taken = git(&program, from, &["show-ref", "--verify", "--quiet", &format!("refs/heads/{branch}")], GIT_WITHIN).is_ok();
            if !dir.exists() && !taken {
                found = Some((name, dir, branch));
                break;
            }
        }
        found.ok_or("Couldn't find a free name for the worktree.")?
    };
    keep_out_of_git(&program, &repo, common.as_deref(), &name);
    let dir_s = dir.to_string_lossy().into_owned();
    git(&program, from, &["worktree", "add", "-b", &branch, &dir_s, &commit], ADD_WITHIN)?;
    let path = if rel.as_os_str().is_empty() { dir.clone() } else { dir.join(&rel) };
    let path = plain(&path);
    tracing::info!("Code chats: a side chat's worktree made");
    Ok(Some(Made { path: path.to_string_lossy().into_owned(), root: plain(&dir).to_string_lossy().into_owned(), branch, base, base_commit: commit }))
}

/// **The worktrees' folder kept out of Git** in `repo`: unless the project
/// ignores it already, a line in `.git/info/exclude` (this PC's own, never
/// committed). Best effort.
fn keep_out_of_git(program: &Program, repo: &Path, common: Option<&Path>, name: &str) {
    let probe = format!("{DIR}/{name}/");
    // (Yap's Git runs with literal pathspecs: check-ignore needs them off.)
    if git(program, repo, &["--no-literal-pathspecs", "check-ignore", "-q", &probe], GIT_WITHIN).is_ok() {
        return;
    }
    let Some(common) = common else { return };
    let info = common.join("info");
    let exclude = info.join("exclude");
    let had = std::fs::read_to_string(&exclude).unwrap_or_default();
    let line = format!("/{DIR}/");
    if had.lines().any(|l| l.trim() == line) {
        return;
    }
    let _ = std::fs::create_dir_all(&info);
    let sep = if had.is_empty() || had.ends_with('\n') { "" } else { "\n" };
    let _ = std::fs::write(&exclude, format!("{had}{sep}{line}\n"));
}

/// **Kept for side chat `chat`** in the workspace at `workspace`.
pub fn keep(chat: u64, workspace: &str, made: &Made) {
    let k = Kept {
        chat,
        path: made.path.clone(),
        root: made.root.clone(),
        branch: made.branch.clone(),
        base: made.base.clone(),
        base_commit: made.base_commit.clone(),
        workspace: workspace.to_string(),
        ts: super::store::now_secs(),
    };
    with_store(|s| {
        s.worktrees.retain(|w| w.chat != chat);
        s.worktrees.push(k);
        save(s);
    });
}

/// **What side chat `chat`'s brief adds** about where it works. Pure.
pub fn brief_line(k: &Kept) -> String {
    format!(
        "You work in a git worktree of your own at {}, on branch {} (cut from {} at {}), beside the chat that started you, which works in its own folder. Commit your work on this branch when it's done; your report says which branch it's on, so it can be merged.",
        k.path,
        k.branch,
        k.base,
        &k.base_commit[..k.base_commit.len().min(8)]
    )
}

// ---- gone ---------------------------------------------------------------------------------------

/// Is anything in worktree `root` the person or Claude would lose: a file
/// changed, new or untracked, a commit not in `base` (the branch it was cut
/// from) — or Git couldn't tell?
fn changed(program: &Program, root: &Path, base: &str, base_commit: &str) -> bool {
    let Ok(status) = git(program, root, &["status", "--porcelain", "--untracked-files=all"], GIT_WITHIN) else { return true };
    if !status.trim().is_empty() {
        return true;
    }
    let Ok(head) = git(program, root, &["rev-parse", "-q", "--verify", "HEAD^{commit}"], GIT_WITHIN) else { return true };
    let head = head.trim();
    if head == base_commit {
        return false;
    }
    // Commits since, already in the branch it was cut from (merged).
    let in_base = !base.is_empty() && git(program, root, &["merge-base", "--is-ancestor", head, &format!("refs/heads/{base}")], GIT_WITHIN).is_ok();
    !in_base
}

/// **Side chat `chat` deleted or archived** (`deleted`: its record goes
/// too): its worktree and branch go when nothing in them changed and no
/// Claude works there; otherwise they stay on the PC. Blocking: Git runs.
pub fn chat_gone(chat: u64, deleted: bool) {
    let Some(k) = of(chat) else { return };
    let at = workspaces::norm(&k.path);
    let working = super::store::list().into_iter().any(|a| a.status.live() && workspaces::norm(&a.path) == at);
    let root = PathBuf::from(&k.root);
    let mut removed = false;
    if !working && root.is_dir() {
        if let Some(program) = super::changes::find_git() {
            if !changed(&program, &root, &k.base, &k.base_commit) {
                let parent = root.parent().map(Path::to_path_buf).unwrap_or_else(|| root.clone());
                if git(&program, &parent, &["worktree", "remove", &k.root], GIT_WITHIN).is_ok() {
                    let _ = git(&program, &parent, &["branch", "-D", &k.branch], GIT_WITHIN);
                    removed = true;
                }
            }
        }
    }
    if removed || deleted || !root.is_dir() {
        with_store(|s| {
            s.worktrees.retain(|w| w.chat != chat);
            save(s);
        });
    }
    tracing::info!(chat, removed, kept = !removed && root.is_dir(), "Code chats: a side chat's worktree looked at as the chat went");
}

/// **Chats archived** (`chats::set_archived`): each side chat's worktree as
/// [`chat_gone`] says, off the caller's thread.
pub fn archived(chats: &[u64]) {
    let mine: Vec<u64> = with_store(|s| chats.iter().copied().filter(|c| s.worktrees.iter().any(|w| w.chat == *c)).collect());
    if mine.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        for c in mine {
            chat_gone(c, false);
        }
    });
}

#[cfg(test)]
mod tests;
