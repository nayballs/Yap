//! **The harness's edits on disk** (19 Dec 2026, phase 2): `apply_patch`,
//! `write_file` and `edit_file` worked out first ([`Planned`]: nothing
//! touched — a Manual turn asks with them, and a patch that doesn't apply
//! changes nothing anywhere), then written ([`commit`]), each file kept
//! before its first change in the turn (`snap.rs`, for Rewind).
//!
//! - **Only the workspace** ([`resolve_write`]): never above it, never in
//!   `.git`; a new file's folders made as needed.
//! - **The stale-edit guard** (the session's `seen`: each file's SHA-256 as
//!   the model last read or wrote it): writing a whole file that's already
//!   there needs it read first, and unchanged since; a patch is checked by
//!   its own lines, and says when the file had changed since it was read.
//! - **The file's own shape kept** (`patch::Text`): line endings, a BOM,
//!   its last newline.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use sha2::{Digest, Sha256};

use super::patch::{self, Op, Text};

/// What the session knows of each file: its SHA-256 (hex) as last read or
/// written.
pub type Seen = BTreeMap<String, String>;

/// A file's bytes as the guard compares them.
pub fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// What a change does to a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Edit,
    New,
    Rewrite,
    Delete,
}

impl Kind {
    /// Its diff's kind (`diff::FileDiff::kind`).
    pub fn diff_kind(self) -> &'static str {
        match self {
            Kind::New => "new",
            Kind::Rewrite => "rewrite",
            Kind::Edit | Kind::Delete => "edit",
        }
    }

    /// Its step's line ("Editing src/app.ts").
    pub fn line(self, rel: &str) -> String {
        match self {
            Kind::Edit => format!("Editing {rel}"),
            Kind::New | Kind::Rewrite => format!("Writing {rel}"),
            Kind::Delete => format!("Deleting {rel}"),
        }
    }
}

/// **One file's change, worked out** (nothing written yet).
#[derive(Debug, Clone)]
pub struct Planned {
    pub rel: String,
    pub abs: PathBuf,
    pub kind: Kind,
    /// As it is (none: a new file).
    pub before: Option<Text>,
    /// As it'll be (none: deleted).
    pub after: Option<Text>,
}

impl Planned {
    /// Its text before and after, `\n` between lines (its diff).
    pub fn texts(&self) -> (String, String) {
        (self.before.as_ref().map(Text::joined).unwrap_or_default(), self.after.as_ref().map(Text::joined).unwrap_or_default())
    }
}

/// **A file the harness may write**: `raw` inside the workspace at `root`
/// (relative, or a full path in it), never above it, never in `.git`, not a
/// folder. `(where on disk, as the workspace names it)`.
pub fn resolve_write(root: &Path, raw: &str) -> Result<(PathBuf, String), String> {
    let raw = raw.trim().trim_matches('"').trim();
    if raw.is_empty() {
        return Err("No path given.".into());
    }
    let real_root = std::fs::canonicalize(root).map_err(|_| "The workspace isn't there any more.".to_string())?;
    let given = Path::new(raw);
    // A full path: the part under the workspace (as given, or as the workspace is really named).
    let rest: PathBuf = if given.is_absolute() {
        given.strip_prefix(root).or_else(|_| given.strip_prefix(&real_root)).map(Path::to_path_buf).map_err(|_| format!("{raw} isn't in this chat's workspace: the harness changes files in the workspace only."))?
    } else {
        given.to_path_buf()
    };
    let mut parts: Vec<String> = Vec::new();
    for c in rest.components() {
        match c {
            Component::Normal(p) => parts.push(p.to_string_lossy().into_owned()),
            Component::CurDir => {}
            Component::ParentDir => {
                if parts.pop().is_none() {
                    return Err(format!("{raw} isn't in this chat's workspace: the harness changes files in the workspace only."));
                }
            }
            Component::RootDir | Component::Prefix(_) => return Err(format!("{raw} isn't in this chat's workspace.")),
        }
    }
    if parts.is_empty() {
        return Err("That's the workspace itself, not a file.".into());
    }
    if parts.iter().any(|p| p.eq_ignore_ascii_case(".git")) {
        return Err("Files in .git are Git's own: change them with git, not by editing.".into());
    }
    let abs = parts.iter().fold(real_root.clone(), |p, part| p.join(part));
    // The nearest folder that's there, as the file system has it (a link or junction out of the workspace refused).
    let mut probe = abs.parent().map(Path::to_path_buf);
    while let Some(p) = probe.clone() {
        if p.exists() {
            let real = std::fs::canonicalize(&p).map_err(|_| format!("{raw} couldn't be checked."))?;
            if !real.starts_with(&real_root) {
                return Err(format!("{raw} isn't in this chat's workspace (a link leads out of it)."));
            }
            break;
        }
        probe = p.parent().map(Path::to_path_buf);
    }
    if abs.is_dir() {
        return Err(format!("{raw} is a folder, not a file."));
    }
    if abs.exists() {
        let real = std::fs::canonicalize(&abs).map_err(|_| format!("{raw} couldn't be checked."))?;
        if !real.starts_with(&real_root) {
            return Err(format!("{raw} isn't in this chat's workspace (a link leads out of it)."));
        }
    }
    Ok((abs, parts.join("/")))
}

fn read_text(abs: &Path, rel: &str) -> Result<(Text, String), String> {
    let bytes = std::fs::read(abs).map_err(|_| format!("{rel} couldn't be read."))?;
    let h = hash(&bytes);
    Ok((Text::read(&bytes).map_err(|e| format!("{rel}: {e}"))?, h))
}

/// The note when a file changed since the model read it (its patch still applied).
fn changed_note(seen: &Seen, rel: &str, now: &str) -> Option<String> {
    seen.get(rel).filter(|h| h.as_str() != now).map(|_| format!("{rel} had changed on disk since you read it (the patch still matched): read it again before changing it more."))
}

/// **A patch, worked out** (`input`: the whole patch): every file's change,
/// and notes for the model. Any part that doesn't apply: an error, and
/// nothing changes. Blocking (reads the files).
pub fn plan_patch(root: &Path, input: &str, seen: &Seen) -> Result<(Vec<Planned>, Vec<String>), String> {
    let ops = patch::parse(input)?;
    let mut out: Vec<Planned> = Vec::new();
    let mut notes = Vec::new();
    for op in &ops {
        let (abs, rel) = resolve_write(root, op.path())?;
        if out.iter().any(|p| p.rel == rel) {
            return Err(format!("The patch changes {rel} twice: put all its parts under one \"*** Update File\"."));
        }
        match op {
            Op::Add { lines, .. } => {
                if abs.exists() {
                    return Err(format!("{rel} is already there: change it with \"*** Update File: {rel}\" (read it first)."));
                }
                out.push(Planned { rel, abs, kind: Kind::New, before: None, after: Some(Text::new_file(lines.clone())) });
            }
            Op::Delete { .. } => {
                if !abs.is_file() {
                    return Err(format!("{rel} isn't there to delete."));
                }
                let (before, h) = read_text(&abs, &rel)?;
                notes.extend(changed_note(seen, &rel, &h));
                out.push(Planned { rel, abs, kind: Kind::Delete, before: Some(before), after: None });
            }
            Op::Update { move_to, chunks, .. } => {
                if !abs.is_file() {
                    return Err(format!("{rel} isn't there to update: \"*** Add File: {rel}\" makes a new file."));
                }
                let (before, h) = read_text(&abs, &rel)?;
                notes.extend(changed_note(seen, &rel, &h));
                let lines = patch::apply(&before.lines, chunks, &rel)?;
                let after = Text { lines, ..before.clone() };
                match move_to {
                    // Moved: the old file goes, the new one is made.
                    Some(to) => {
                        let (to_abs, to_rel) = resolve_write(root, to)?;
                        if to_abs.exists() {
                            return Err(format!("{to_rel} is already there: the patch can't move {rel} onto it."));
                        }
                        if out.iter().any(|p| p.rel == to_rel) {
                            return Err(format!("The patch changes {to_rel} twice."));
                        }
                        out.push(Planned { rel: rel.clone(), abs, kind: Kind::Delete, before: Some(before), after: None });
                        out.push(Planned { rel: to_rel, abs: to_abs, kind: Kind::New, before: None, after: Some(after) });
                    }
                    None => {
                        if after.lines == before.lines {
                            notes.push(format!("The patch left {rel} as it was."));
                            continue;
                        }
                        out.push(Planned { rel, abs, kind: Kind::Edit, before: Some(before), after: Some(after) });
                    }
                }
            }
        }
    }
    if out.is_empty() {
        return Err("The patch would change nothing.".into());
    }
    Ok((out, notes))
}

/// **`write_file`, worked out**: a new file, or a whole rewrite of one read
/// in this session and unchanged since (its line endings and BOM kept).
pub fn plan_write(root: &Path, path: &str, content: &str, seen: &Seen) -> Result<Planned, String> {
    let (abs, rel) = resolve_write(root, path)?;
    if content.contains('\0') {
        return Err("That content isn't text (it has a NUL character), so it wasn't written.".into());
    }
    let lines = |c: &str| {
        let t = Text::read(c.as_bytes()).unwrap_or_else(|_| Text::new_file(Vec::new()));
        t.lines
    };
    if !abs.exists() {
        let mut t = Text::new_file(lines(content));
        t.final_newline = content.is_empty() || content.ends_with('\n');
        return Ok(Planned { rel, abs, kind: Kind::New, before: None, after: Some(t) });
    }
    let (before, h) = read_text(&abs, &rel)?;
    match seen.get(&rel) {
        None => return Err(format!("{rel} is already there: read it first, then patch it (or write it whole).")),
        Some(was) if *was != h => return Err(format!("{rel} changed on disk since you read it: read it again first, so nothing in it is lost.")),
        _ => {}
    }
    let after = Text { lines: lines(content), final_newline: content.ends_with('\n') || content.is_empty(), ..before.clone() };
    Ok(Planned { rel, abs, kind: Kind::Rewrite, before: Some(before), after: Some(after) })
}

/// **`edit_file`, worked out**: `old` replaced by `new` (found once, or
/// every one with `all`).
pub fn plan_edit(root: &Path, path: &str, old: &str, new: &str, all: bool, seen: &Seen) -> Result<(Planned, Vec<String>), String> {
    let (abs, rel) = resolve_write(root, path)?;
    if !abs.is_file() {
        return Err(format!("{rel} isn't there: write_file makes a new file."));
    }
    let (before, h) = read_text(&abs, &rel)?;
    let notes: Vec<String> = changed_note(seen, &rel, &h).into_iter().collect();
    let text = patch::replace(&before.joined(), old, new, all, &rel)?;
    let t = Text::read(text.as_bytes()).map_err(|e| format!("{rel}: {e}"))?;
    let after = Text { lines: t.lines, final_newline: t.final_newline, ..before.clone() };
    Ok((Planned { rel, abs, kind: Kind::Edit, before: Some(before), after: Some(after) }, notes))
}

/// **The changes written**, each file kept first for turn `n` of agent
/// `id` (`snap.rs`); `seen` learns what's on disk now. One that fails
/// stops the rest, saying which went through. Blocking.
pub fn commit(id: &str, n: u32, planned: &[Planned], seen: &mut Seen) -> Result<(), String> {
    for (i, p) in planned.iter().enumerate() {
        let done = || planned[..i].iter().map(|p| p.rel.as_str()).collect::<Vec<_>>().join(", ");
        let failed = |why: String| if i == 0 { why } else { format!("{why} (Already changed: {}.)", done()) };
        super::snap::keep(id, n, &p.rel, &p.abs).map_err(failed)?;
        match &p.after {
            Some(t) => {
                if let Some(dir) = p.abs.parent() {
                    std::fs::create_dir_all(dir).map_err(|e| failed(format!("{}'s folder couldn't be made ({e}).", p.rel)))?;
                }
                let bytes = t.bytes();
                std::fs::write(&p.abs, &bytes).map_err(|e| failed(format!("{} couldn't be written ({e}).", p.rel)))?;
                seen.insert(p.rel.clone(), hash(&bytes));
            }
            None => {
                std::fs::remove_file(&p.abs).map_err(|e| failed(format!("{} couldn't be deleted ({e}).", p.rel)))?;
                seen.remove(&p.rel);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn workspace(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("yap-harness-write-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::create_dir_all(dir.join(".git")).unwrap();
        std::fs::write(dir.join("notes.md"), "# Beds\r\nNorth bed: carrots\r\n").unwrap();
        std::fs::write(dir.join("src").join("beds.js"), "export const beds = 3;\n").unwrap();
        dir
    }

    #[test]
    fn writes_stay_in_the_workspace_and_out_of_git() {
        let ws = workspace("paths");
        assert_eq!(resolve_write(&ws, "src/new.js").unwrap().1, "src/new.js");
        assert_eq!(resolve_write(&ws, "./a/b/../c.txt").unwrap().1, "a/c.txt");
        assert_eq!(resolve_write(&ws, &ws.join("notes.md").display().to_string()).unwrap().1, "notes.md");
        for bad in ["../outside.txt", "src/../../x", ".git/config", "src/.GIT/x", "", "src"] {
            assert!(resolve_write(&ws, bad).is_err(), "{bad}");
        }
        #[cfg(windows)]
        assert!(resolve_write(&ws, r"C:\Windows\win.ini").is_err());
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn a_patch_is_worked_out_whole_then_written_keeping_each_files_shape() {
        let ws = workspace("patch");
        let id = format!("writetest{}", std::process::id());
        let mut seen = Seen::new();
        let input = "*** Begin Patch\n*** Update File: notes.md\n # Beds\n-North bed: carrots\n+North bed: carrots and leeks\n*** Add File: src/water.js\n+export const days = 2;\n*** End Patch";
        let (planned, notes) = plan_patch(&ws, input, &seen).unwrap();
        assert!(notes.is_empty());
        assert_eq!(planned.iter().map(|p| (p.rel.as_str(), p.kind)).collect::<Vec<_>>(), [("notes.md", Kind::Edit), ("src/water.js", Kind::New)]);
        // Nothing written yet.
        assert!(!ws.join("src/water.js").exists());
        commit(&id, 1, &planned, &mut seen).unwrap();
        // CRLF kept; the new file LF.
        assert_eq!(std::fs::read(ws.join("notes.md")).unwrap(), b"# Beds\r\nNorth bed: carrots and leeks\r\n");
        assert_eq!(std::fs::read_to_string(ws.join("src/water.js")).unwrap(), "export const days = 2;\n");
        assert_eq!(seen.len(), 2);
        // A part that doesn't apply: an error, and nothing anywhere changes.
        let bad = "*** Begin Patch\n*** Add File: src/more.js\n+x\n*** Update File: notes.md\n-South bed: beans\n+South bed: peas\n*** End Patch";
        let e = plan_patch(&ws, bad, &seen).unwrap_err();
        assert!(e.contains("South bed: beans"), "{e}");
        assert!(!ws.join("src/more.js").exists());
        // Changed on disk since it was read: the patch still applies, and says so.
        std::fs::write(ws.join("notes.md"), "# Beds\r\nNorth bed: carrots and leeks\r\nSouth bed: beans\r\n").unwrap();
        let (_, notes) = plan_patch(&ws, bad.replace("*** Add File: src/more.js\n+x\n", "").as_str(), &seen).unwrap();
        assert!(notes[0].contains("had changed on disk"));
        // Moves and deletes.
        let mv = "*** Begin Patch\n*** Update File: src/beds.js\n*** Move to: src/garden.js\n-export const beds = 3;\n+export const beds = 4;\n*** Delete File: src/water.js\n*** End Patch";
        let (planned, _) = plan_patch(&ws, mv, &seen).unwrap();
        commit(&id, 2, &planned, &mut seen).unwrap();
        assert!(!ws.join("src/beds.js").exists() && !ws.join("src/water.js").exists());
        assert_eq!(std::fs::read_to_string(ws.join("src/garden.js")).unwrap(), "export const beds = 4;\n");
        // Rewind puts turn 2 back.
        super::super::snap::restore(&id, &[2]);
        assert_eq!(std::fs::read_to_string(ws.join("src/beds.js")).unwrap(), "export const beds = 3;\n");
        assert!(ws.join("src/water.js").exists() && !ws.join("src/garden.js").exists());
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn a_whole_file_is_written_over_only_once_read_and_unchanged() {
        let ws = workspace("whole");
        let mut seen = Seen::new();
        assert!(plan_write(&ws, "notes.md", "new\n", &seen).unwrap_err().contains("read it first"));
        let bytes = std::fs::read(ws.join("notes.md")).unwrap();
        seen.insert("notes.md".into(), hash(&bytes));
        let p = plan_write(&ws, "notes.md", "# Beds\nAll leeks\n", &seen).unwrap();
        assert_eq!(p.kind, Kind::Rewrite);
        // Its CRLF kept.
        assert_eq!(p.after.unwrap().bytes(), b"# Beds\r\nAll leeks\r\n");
        // Changed since: refused.
        std::fs::write(ws.join("notes.md"), "someone else's edit\n").unwrap();
        assert!(plan_write(&ws, "notes.md", "x\n", &seen).unwrap_err().contains("changed on disk"));
        // A new file needs no read; one that isn't text is refused.
        assert_eq!(plan_write(&ws, "src/new.md", "hi", &seen).unwrap().kind, Kind::New);
        assert!(plan_write(&ws, "src/bin.dat", "a\0b", &seen).is_err());
        // edit_file.
        let (p, _) = plan_edit(&ws, "src/beds.js", "= 3", "= 5", false, &seen).unwrap();
        assert_eq!(p.after.unwrap().bytes(), b"export const beds = 5;\n");
        let _ = std::fs::remove_dir_all(&ws);
    }
}
