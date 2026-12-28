//! **A Code chat's Context tab** (28 Dec 2026, after the Claude app's project Context tab, beside Threads): what the
//! workspace's chats and threads work from, as the person sees it.
//!
//! - **Instructions**: the workspace's own `CLAUDE.md`, which the person's Claude Code reads in every chat and thread
//!   there ("Tell Claude how to work in this project"). Read here; saved only while unchanged on disk since it was read
//!   (the person's editor may have it open), never created as anything but `CLAUDE.md` at the workspace's top.
//! - **All files**: the workspace itself first (its linked folder on this PC), then its top-level folders and files,
//!   newest edited first (hidden ones, `.git` and the like, left out), each with when it was edited.
//! - **Storage**: the room left on the workspace's drive.
//!
//! Nothing here is sent anywhere; nothing of the files' content is logged.

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::Serialize;

/// The most top-level entries listed (a huge folder stays quick).
const MAX_ENTRIES: usize = 400;
/// The most of `CLAUDE.md` read into the tab.
const MAX_INSTRUCTIONS: u64 = 256 * 1024;

/// One top-level entry of the workspace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub name: String,
    /// "folder" or "file".
    pub kind: String,
    /// Unix seconds it was last changed (0: unknown).
    pub modified: u64,
}

/// What the Context tab shows.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Context {
    pub workspace: String,
    pub name: String,
    /// The workspace's `CLAUDE.md`, or "" when it has none.
    pub instructions: String,
    /// When `CLAUDE.md` was last changed (unix ms; 0: there's none) — given back with a save.
    pub instructions_at: u64,
    pub entries: Vec<Entry>,
    /// Bytes left on the workspace's drive (unknown: none).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub free_bytes: Option<u64>,
}

fn modified_ms(p: &Path) -> u64 {
    std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// The workspace's top-level entries, newest edited first (hidden ones left out). Pure but for the disk.
pub fn entries_in(dir: &Path) -> Vec<Entry> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<Entry> = rd
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || name.eq_ignore_ascii_case("desktop.ini") || name.eq_ignore_ascii_case("thumbs.db") {
                return None;
            }
            let meta = e.metadata().ok()?;
            let modified = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
            Some(Entry { name, kind: if meta.is_dir() { "folder".into() } else { "file".into() }, modified })
        })
        .collect();
    out.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    out.truncate(MAX_ENTRIES);
    out
}

fn instructions_path(dir: &Path) -> PathBuf {
    dir.join("CLAUDE.md")
}

/// The workspace's `CLAUDE.md` and when it was changed ("" and 0: none).
pub fn instructions_in(dir: &Path) -> (String, u64) {
    let p = instructions_path(dir);
    let Ok(meta) = std::fs::metadata(&p) else { return (String::new(), 0) };
    if !meta.is_file() {
        return (String::new(), 0);
    }
    use std::io::Read;
    let mut text = String::new();
    let read = std::fs::File::open(&p).and_then(|f| f.take(MAX_INSTRUCTIONS).read_to_string(&mut text));
    if read.is_err() {
        return (String::new(), modified_ms(&p));
    }
    (text, modified_ms(&p))
}

/// **Save the instructions**: written only while `CLAUDE.md` is as it was when read (`at`: its time then, 0: there was
/// none). The new time, or why not.
pub fn save_in(dir: &Path, text: &str, at: u64) -> Result<u64, String> {
    let p = instructions_path(dir);
    let now = if p.exists() { modified_ms(&p) } else { 0 };
    if now != at {
        return Err("CLAUDE.md changed on disk since it was opened here. Open the Context tab again to see it.".into());
    }
    let tmp = dir.join(".CLAUDE.md.yap-saving");
    std::fs::write(&tmp, text.as_bytes()).map_err(|e| format!("Couldn't save CLAUDE.md: {e}"))?;
    std::fs::rename(&tmp, &p).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("Couldn't save CLAUDE.md: {e}")
    })?;
    Ok(modified_ms(&p))
}

fn workspace_dir(conversation: u64) -> Result<(PathBuf, String), String> {
    let ws = crate::agents::code_chat::workspace_of(conversation).ok_or_else(|| "That isn't a Code chat any more.".to_string())?;
    let dir = PathBuf::from(&ws.path);
    if !dir.is_dir() {
        return Err(format!("{} isn't on this PC any more.", ws.name));
    }
    Ok((dir, ws.name))
}

/// **The Context tab**: the workspace's instructions, its top-level files and the room left on its drive.
#[tauri::command]
pub async fn code_context(conversation: u64) -> Result<Context, String> {
    let (dir, name) = workspace_dir(conversation)?;
    tauri::async_runtime::spawn_blocking(move || {
        let (instructions, instructions_at) = instructions_in(&dir);
        let entries = entries_in(&dir);
        tracing::info!(conversation, entries = entries.len(), instructions = instructions.len(), "code_context");
        Context { workspace: dir.to_string_lossy().to_string(), name, instructions, instructions_at, entries, free_bytes: crate::ai::local_llm::runtime::free_bytes(&dir) }
    })
    .await
    .map_err(|e| e.to_string())
}

/// **The person's edit of the instructions** (`CLAUDE.md`), only while it's unchanged on disk.
#[tauri::command]
pub async fn code_instructions_save(conversation: u64, text: String, at: u64) -> Result<u64, String> {
    let (dir, _) = workspace_dir(conversation)?;
    tauri::async_runtime::spawn_blocking(move || save_in(&dir, &text, at)).await.map_err(|e| e.to_string())?
}

/// Open the workspace (`name` "") or one of its top-level folders and files (`name`, as listed) in Windows: a folder
/// in Explorer, a file in its own app.
#[tauri::command]
pub async fn code_context_open(conversation: u64, name: String) -> Result<(), String> {
    let (dir, _) = workspace_dir(conversation)?;
    if name.contains(['/', '\\']) || name == ".." || name == "." {
        return Err("That isn't one of the workspace's files.".into());
    }
    let target = if name.is_empty() { dir } else { dir.join(&name) };
    if !target.exists() {
        return Err(format!("{name} isn't there any more."));
    }
    if crate::shell::e2e::active() {
        crate::shell::commands::e2e_kept(&format!("context-open:{name}"));
        return Ok(());
    }
    tauri_plugin_opener::open_path(&target, None::<&str>).map_err(|e| format!("Couldn't open it: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("yap-project-files-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn lists_top_level_entries_without_hidden_ones() {
        let d = temp("list");
        std::fs::create_dir_all(d.join("src")).unwrap();
        std::fs::create_dir_all(d.join(".git")).unwrap();
        std::fs::write(d.join("README.md"), "Garden planner").unwrap();
        std::fs::write(d.join(".env"), "x").unwrap();
        let got = entries_in(&d);
        let mut names: Vec<_> = got.iter().map(|e| (e.name.as_str(), e.kind.as_str())).collect();
        names.sort();
        assert_eq!(names, vec![("README.md", "file"), ("src", "folder")]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn instructions_save_only_while_unchanged() {
        let d = temp("save");
        assert_eq!(instructions_in(&d), (String::new(), 0));
        // None yet: saved as CLAUDE.md.
        let at = save_in(&d, "# Garden planner\nRun npm test.\n", 0).unwrap();
        assert!(at > 0);
        let (text, read_at) = instructions_in(&d);
        assert_eq!(text, "# Garden planner\nRun npm test.\n");
        assert_eq!(read_at, at);
        // Changed on disk since: refused, the disk's words kept.
        assert!(save_in(&d, "Mine", 0).is_err());
        assert_eq!(instructions_in(&d).0, "# Garden planner\nRun npm test.\n");
        assert!(save_in(&d, "# Garden planner\nRun npm test, never in parallel.\n", read_at).is_ok());
        assert!(!d.join(".CLAUDE.md.yap-saving").exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}
