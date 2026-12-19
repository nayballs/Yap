//! **What a harness turn's edits change, kept to put back** (19 Dec 2026,
//! phase 2): before a file's first change in a turn, its bytes — or that it
//! wasn't there — go in `agents/<id>/snapshots/<turn>/` (Yap's own folder
//! for the agent, swept with it after 7 days). Rewind to a message puts the
//! files its turn and the later ones changed back as they were
//! ([`restore`]), as Claude Code's own checkpoints do for a Claude Code
//! chat. A command's changes aren't kept here (there are no commands yet).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// One file a turn changed: where, and how it was before.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// As the workspace names it.
    pub path: String,
    /// Where it is on disk.
    pub abs: String,
    /// It was there before the turn changed it.
    pub existed: bool,
    /// Its copy's file name in the turn's folder (when it existed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Index {
    files: Vec<Entry>,
}

/// `agents/<id>/snapshots/<n>/`.
fn dir(id: &str, n: u32) -> Option<PathBuf> {
    crate::agents::store::dir(id).map(|d| d.join("snapshots").join(n.to_string()))
}

fn read_index(d: &Path) -> Index {
    std::fs::read_to_string(d.join("index.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// **Keep file `rel` (at `abs`) as it is now**, for turn `n` — once a turn:
/// a later change in the same turn keeps the first copy. Blocking.
pub fn keep(id: &str, n: u32, rel: &str, abs: &Path) -> Result<(), String> {
    let d = dir(id, n).ok_or("The agent's folder isn't valid.")?;
    let mut index = read_index(&d);
    if index.files.iter().any(|e| e.path == rel) {
        return Ok(());
    }
    std::fs::create_dir_all(&d).map_err(|e| format!("Yap couldn't keep a copy before changing {rel} ({e}), so it wasn't changed."))?;
    let existed = abs.is_file();
    let copy = if existed {
        let name = format!("{}.bak", index.files.len());
        std::fs::copy(abs, d.join(&name)).map_err(|e| format!("Yap couldn't keep a copy before changing {rel} ({e}), so it wasn't changed."))?;
        Some(name)
    } else {
        None
    };
    index.files.push(Entry { path: rel.to_string(), abs: abs.display().to_string(), existed, copy });
    let json = serde_json::to_string(&index).unwrap_or_default();
    std::fs::write(d.join("index.json"), json).map_err(|e| format!("Yap couldn't keep a copy before changing {rel} ({e}), so it wasn't changed."))
}

/// **The files turns `turns` changed, put back as they were before the
/// earliest of them**: newest turn first, so a file changed in several ends
/// as the earliest turn found it; one a turn made is deleted. How many files
/// went back, and what couldn't (in words). Their copies go. Blocking.
pub fn restore(id: &str, turns: &[u32]) -> (usize, Vec<String>) {
    let mut order: Vec<u32> = turns.to_vec();
    order.sort_unstable_by(|a, b| b.cmp(a));
    let mut back: Vec<String> = Vec::new();
    let mut problems = Vec::new();
    for n in order {
        let Some(d) = dir(id, n) else { continue };
        for e in read_index(&d).files {
            let abs = PathBuf::from(&e.abs);
            let done = match (&e.copy, e.existed) {
                (Some(copy), true) => abs.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::copy(d.join(copy), &abs).map(|_| ())),
                _ if abs.exists() => std::fs::remove_file(&abs),
                _ => Ok(()),
            };
            match done {
                Ok(()) if !back.contains(&e.path) => back.push(e.path),
                Ok(()) => {}
                Err(why) => problems.push(format!("{} couldn't be put back ({why}).", e.path)),
            }
        }
        let _ = std::fs::remove_dir_all(&d);
    }
    (back.len(), problems)
}

/// Did turn `n` keep anything (a Rewind past a swept turn can't put its
/// files back)?
pub fn kept(id: &str, n: u32) -> bool {
    dir(id, n).is_some_and(|d| d.join("index.json").is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turns_files_go_back_as_the_earliest_turn_found_them() {
        let id = format!("snaptest{}", std::process::id());
        let ws = std::env::temp_dir().join(format!("yap-snap-ws-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ws);
        std::fs::create_dir_all(&ws).unwrap();
        let notes = ws.join("notes.md");
        let made = ws.join("made.md");
        std::fs::write(&notes, "v1\n").unwrap();
        // Turn 1 changes notes.md; turn 2 changes it again and makes made.md.
        keep(&id, 1, "notes.md", &notes).unwrap();
        std::fs::write(&notes, "v2\n").unwrap();
        keep(&id, 1, "notes.md", &notes).unwrap(); // (the first copy stays)
        keep(&id, 2, "notes.md", &notes).unwrap();
        keep(&id, 2, "made.md", &made).unwrap();
        std::fs::write(&notes, "v3\n").unwrap();
        std::fs::write(&made, "new\n").unwrap();
        assert!(kept(&id, 1) && kept(&id, 2) && !kept(&id, 3));
        // Back to before turn 2: notes.md as turn 2 found it, made.md gone.
        let (n, problems) = restore(&id, &[2]);
        assert_eq!((n, problems.len()), (2, 0));
        assert_eq!(std::fs::read_to_string(&notes).unwrap(), "v2\n");
        assert!(!made.exists());
        assert!(!kept(&id, 2));
        // Back to before turn 1: as it was at first.
        restore(&id, &[1]);
        assert_eq!(std::fs::read_to_string(&notes).unwrap(), "v1\n");
        let _ = std::fs::remove_dir_all(&ws);
        if let Some(d) = crate::agents::store::dir(&id) {
            let _ = std::fs::remove_dir_all(d);
        }
    }
}
