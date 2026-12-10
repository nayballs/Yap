use std::path::{Path, PathBuf};
use std::process::Stdio;

use super::*;

fn scratch(what: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("yap-worktrees-{what}-{}", crate::chat::attachments::new_id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(dir: &Path, rel: &str, text: &str) {
    let p = dir.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn git_here(git: &Program, dir: &Path, args: &[&str]) -> String {
    let mut all = vec!["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false"];
    all.extend_from_slice(args);
    let out = std::process::Command::new(git.path()).args(&all).current_dir(dir).stderr(Stdio::null()).output().unwrap();
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A repository with one commit on `main`, its workspace the `garden` folder inside it.
fn repo(git: &Program, what: &str) -> (PathBuf, PathBuf) {
    let repo = scratch(what);
    git_here(git, &repo, &["init", "-q", "-b", "main"]);
    git_here(git, &repo, &["config", "core.autocrlf", "false"]);
    write(&repo, "garden/beds.md", "Bed 4: broad beans\n");
    write(&repo, "README.md", "Garden planner\n");
    git_here(git, &repo, &["add", "-A"]);
    git_here(git, &repo, &["commit", "-q", "-m", "start"]);
    (repo.clone(), repo.join("garden"))
}

fn same(a: &str, b: &Path) -> bool {
    workspaces::norm(a) == workspaces::norm(&plain(&std::fs::canonicalize(b).unwrap()).to_string_lossy())
}

#[test]
fn a_worktree_is_named_after_its_title() {
    assert_eq!(name_for("Run the tests", "a1b2c3"), "run-the-tests-a1b2c3");
    assert_eq!(name_for("Fix: the bar's waveform (again!)", "0f"), "fix-the-bar-s-waveform-again-0f");
    assert_eq!(name_for("Écrire — 日本", "0f"), "crire-0f");
    assert_eq!(name_for("—", "0f"), "side-chat-0f");
    let long = name_for("Move every settings page into its own module and fix the imports after", "0f");
    assert!(long.len() <= 40 + 3, "{long}");
    assert!(long.starts_with("move-every-settings-page-into-its-own"), "{long}");
}

#[test]
fn a_side_chat_gets_its_own_worktree_and_branch_cut_from_the_starters_commit() {
    let Some(git) = crate::agents::changes::find_git() else {
        eprintln!("(no Git on this PC: skipped)");
        return;
    };
    let (repo, ws) = repo(&git, "made");
    let start = git_here(&git, &repo, &["rev-parse", "HEAD"]);
    // The starter's own uncommitted work stays with it.
    write(&ws, "beds.md", "Bed 4: broad beans\nBed 5: my own change\n");
    let made = make("Run the tests", &ws).unwrap().expect("a worktree");
    assert!(made.branch.starts_with("claude/run-the-tests-"), "{}", made.branch);
    assert_eq!(made.base, "main");
    assert_eq!(made.base_commit, start);
    // Under the repository's .claude/worktrees, the workspace's part of it the chat's folder.
    let root = PathBuf::from(&made.root);
    #[cfg(windows)]
    assert!(!made.path.contains('/') && !made.root.contains('/'), "written as Windows writes it: {}", made.path);
    assert!(same(&made.root, &dir_in(&repo).join(made.branch.trim_start_matches(BRANCH_PREFIX))), "{}", made.root);
    assert!(same(&made.path, &root.join("garden")), "{}", made.path);
    assert_eq!(std::fs::read_to_string(Path::new(&made.path).join("beds.md")).unwrap(), "Bed 4: broad beans\n", "the commit, not the starter's changes");
    assert_eq!(git_here(&git, &root, &["symbolic-ref", "--short", "HEAD"]), made.branch);
    // Kept out of Git on this PC only: the starter's checkout sees no new folder.
    let exclude = std::fs::read_to_string(repo.join(".git").join("info").join("exclude")).unwrap();
    assert!(exclude.lines().any(|l| l == "/.claude/worktrees/"), "{exclude}");
    assert_eq!(git_here(&git, &repo, &["status", "--porcelain"]), "M garden/beds.md", "only the person's own change");
    // A second side chat: another name, another branch.
    let other = make("Run the tests", &ws).unwrap().unwrap();
    assert_ne!(other.branch, made.branch);
    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn no_worktree_outside_git_or_before_the_first_commit() {
    let Some(git) = crate::agents::changes::find_git() else {
        eprintln!("(no Git on this PC: skipped)");
        return;
    };
    let plain_dir = scratch("plain");
    assert_eq!(make("Tidy up", &plain_dir).unwrap(), None);
    let empty = scratch("empty");
    git_here(&git, &empty, &["init", "-q"]);
    assert_eq!(make("Tidy up", &empty).unwrap(), None, "no commit to cut from");
    // A workspace inside a repository that ignores it (Yap's own test folders), or one not committed yet.
    let (repo, _) = repo(&git, "ignored");
    write(&repo, ".gitignore", "scratch/\n");
    git_here(&git, &repo, &["add", "-A"]);
    git_here(&git, &repo, &["commit", "-q", "-m", "ignore scratch"]);
    write(&repo, "scratch/garden/notes.md", "Draft\n");
    assert_eq!(make("Tidy up", &repo.join("scratch").join("garden")).unwrap(), None, "ignored");
    write(&repo, "new-bed/notes.md", "Draft\n");
    assert_eq!(make("Tidy up", &repo.join("new-bed")).unwrap(), None, "not in the commit");
    assert!(!dir_in(&repo).exists(), "no worktree made");
    let _ = std::fs::remove_dir_all(&repo);
    let _ = std::fs::remove_dir_all(&plain_dir);
    let _ = std::fs::remove_dir_all(&empty);
}

#[test]
fn the_chat_works_in_its_worktree_under_its_workspaces_name_and_cap() {
    let Some(git) = crate::agents::changes::find_git() else {
        eprintln!("(no Git on this PC: skipped)");
        return;
    };
    let (repo, ws) = repo(&git, "inside");
    let folder = workspaces::add(&ws.to_string_lossy(), Some("garden"), Some("manual")).unwrap();
    let made = make("Write the docs", &ws).unwrap().unwrap();
    keep(41, &folder.path, &made);
    let at = inside(41, folder.clone());
    assert_eq!(at.path, made.path);
    assert_eq!((at.name.as_str(), at.cap.as_deref()), ("garden", Some("manual")));
    // Another chat in the workspace works in the workspace.
    assert_eq!(inside(42, folder.clone()).path, folder.path);
    // Its agents run under the workspace's cap.
    assert_eq!(cap_at(&made.path), Some(Mode::Manual));
    assert_eq!(cap_at(&made.root), Some(Mode::Manual));
    assert_eq!(workspace_of(&made.path).map(|f| f.name), Some("garden".into()));
    assert!(brief_line(&of(41).unwrap()).contains(&made.branch));
    // Its folder gone from the PC: the workspace again.
    std::fs::remove_dir_all(&made.root).unwrap();
    assert_eq!(inside(41, folder.clone()).path, folder.path);
    workspaces::remove("garden");
    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn an_unchanged_worktree_goes_with_its_chat_and_a_changed_one_stays() {
    let Some(git) = crate::agents::changes::find_git() else {
        eprintln!("(no Git on this PC: skipped)");
        return;
    };
    let (repo, ws) = repo(&git, "gone");
    let ws_path = ws.to_string_lossy().into_owned();
    // Nothing done in it: the worktree and its branch go.
    let idle = make("Look around", &ws).unwrap().unwrap();
    keep(51, &ws_path, &idle);
    chat_gone(51, false);
    assert!(!Path::new(&idle.root).exists());
    assert_eq!(git_here(&git, &repo, &["branch", "--list", &idle.branch]), "");
    assert_eq!(of(51), None);
    // A file changed: kept, on archive and on delete (the record goes with a deleted chat).
    let edited = make("Edit a bed", &ws).unwrap().unwrap();
    keep(52, &ws_path, &edited);
    write(Path::new(&edited.path), "beds.md", "Bed 4: peas\n");
    chat_gone(52, false);
    assert!(Path::new(&edited.root).is_dir());
    assert!(of(52).is_some(), "archived: still its worktree");
    chat_gone(52, true);
    assert!(Path::new(&edited.root).is_dir(), "the person's files stay");
    assert_eq!(of(52), None);
    // A commit not in main: kept; once merged into main, it goes.
    let committed = make("Commit a bed", &ws).unwrap().unwrap();
    keep(53, &ws_path, &committed);
    let root = PathBuf::from(&committed.root);
    write(&root, "garden/paths.md", "Gravel\n");
    git_here(&git, &root, &["add", "-A"]);
    git_here(&git, &root, &["commit", "-q", "-m", "paths"]);
    chat_gone(53, false);
    assert!(root.is_dir(), "a commit only its branch has");
    git_here(&git, &repo, &["merge", "-q", "--ff-only", &committed.branch]);
    chat_gone(53, false);
    assert!(!root.exists(), "merged: nothing lost");
    let _ = std::fs::remove_dir_all(&repo);
}
