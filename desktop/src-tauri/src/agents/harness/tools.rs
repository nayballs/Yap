//! **The harness's workspace tools** (19 Dec 2026, phase 1: read only).
//! Plain function tools, as the ChatGPT plan's flow takes them (in Yap's one
//! namespace, `responses.rs`), named and shaped after the real commands, as
//! OpenAI's agentic-coding guidance asks:
//!
//! - `read_file` — a file's lines, numbered, a page at a time (`offset`,
//!   `limit`); a cut read says how to read on.
//! - `list_dir` — a folder's entries, folders first (`depth` 1–3), build
//!   output and `.git` left out.
//! - `glob` — the workspace's files matching a pattern, newest first.
//! - `grep` — the lines matching a regular expression, `path:line:text`.
//! - `update_plan` — the turn's to-do list (Codex's own shape: one step in
//!   progress).
//! - **Edits** (phase 2, [`Edits`]): `apply_patch` (the format GPT models
//!   are trained on) or `edit_file` (find and replace, for other models),
//!   and `write_file` — run by `harness.rs` through `write.rs`, never here:
//!   they ask in a Manual turn and show diffs.
//! - **Commands** (phase 3, [`COMMAND_TOOLS`]): `exec_command`, then
//!   `read_output`, `write_stdin`, `kill_command` for one still running —
//!   run by `harness.rs` through `exec.rs`, by the Mode's rules (`rules.rs`).
//!
//! **Only the workspace**: every path goes through `files::resolve` (a
//! file) or [`resolve_dir`] (a folder) — canonicalized, inside the chat's
//! workspace, never above it. The files a search looks at are the ones the @
//! picker knows (`mention::list`: Git's list, `.gitignore` kept, else a walk
//! leaving out build output). A result is cut to [`OUTPUT_MAX`] characters,
//! half from its start, half from its end. Pure but for the file system.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

/// The most a tool's result says (about 10k tokens, OpenAI's guidance).
pub const OUTPUT_MAX: usize = 40_000;
/// Lines `read_file` gives unless asked for fewer.
pub const READ_LINES: usize = 2_000;
/// A line longer than this is cut in a read.
const LINE_MAX: usize = 2_000;
/// The most `glob` lists, and `grep` finds.
const LIST_MOST: usize = 200;
/// A file `grep` reads at most this much of.
const GREP_FILE_MAX: u64 = 1_000_000;
/// `list_dir`'s entries at most.
const DIR_MOST: usize = 400;

/// Which edit tools a turn has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edits {
    /// None (Plan mode, a read-only turn).
    None,
    /// `apply_patch` and `write_file` (GPT models).
    Patch,
    /// `edit_file` and `write_file` (other models).
    Replace,
}

impl Edits {
    /// The edit tools for a model on `provider`.
    pub fn for_provider(provider: &str) -> Edits {
        match provider {
            crate::ai::chatgpt::PROVIDER | "openai" => Edits::Patch,
            _ => Edits::Replace,
        }
    }
}

/// The edit tools' names.
pub const EDIT_TOOLS: &[&str] = &["apply_patch", "edit_file", "write_file"];
/// The command tools' names.
pub const COMMAND_TOOLS: &[&str] = &["exec_command", "read_output", "write_stdin", "kill_command"];

/// **The tools' definitions** (OpenAI function tools): the reads, and the
/// edit tools `edits` gives.
pub fn definitions(edits: Edits) -> Value {
    let mut all = reads();
    if let Value::Array(list) = &mut all {
        match edits {
            Edits::None => {}
            Edits::Patch => list.push(apply_patch_tool()),
            Edits::Replace => list.push(edit_file_tool()),
        }
        if edits != Edits::None {
            list.push(write_file_tool());
        }
        list.extend(command_tools());
    }
    all
}

/// The command tools (every turn: the Mode's rules say which commands run).
fn command_tools() -> Vec<Value> {
    let shell = if cfg!(windows) { "PowerShell (this PC is Windows)" } else { "bash" };
    vec![
        json!({
            "type": "function",
            "function": {
                "name": "exec_command",
                "description": format!("Run a command line in the workspace folder, as the user, in {shell}; pass shell \"bash\" for Git Bash or \"cmd\" for the Command Prompt. You get its exit code and output (long output is cut in the middle: filter it if you need a part). A command still running when the wait ends (timeout_ms, 120000 unless set, 600000 at most) goes on in the background as a session; background: true starts one at once (a dev server, a watcher). Every session still running is stopped when your turn ends. Some commands ask the user first, depending on the chat's Mode."),
                "parameters": {
                    "type": "object",
                    "properties": {
                        "cmd": { "type": "string", "description": "The command line." },
                        "description": { "type": "string", "description": "A few words saying what it does, for the user (\"Run the tests\")." },
                        "workdir": { "type": "string", "description": "A folder in the workspace to run it in (the workspace itself unless set)." },
                        "shell": { "type": "string", "enum": ["powershell", "bash", "cmd"] },
                        "timeout_ms": { "type": "integer" },
                        "background": { "type": "boolean" }
                    },
                    "required": ["cmd"],
                    "additionalProperties": false
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "read_output",
                "description": "Wait for more output from a command session still running (up to wait_ms, 10000 unless set, 600000 at most), or its end.",
                "parameters": {
                    "type": "object",
                    "properties": { "session_id": { "type": "integer" }, "wait_ms": { "type": "integer" } },
                    "required": ["session_id"],
                    "additionalProperties": false
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "write_stdin",
                "description": "Type into a command session still running (include \\n to press Enter), then see what it says.",
                "parameters": {
                    "type": "object",
                    "properties": { "session_id": { "type": "integer" }, "chars": { "type": "string" } },
                    "required": ["session_id", "chars"],
                    "additionalProperties": false
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "kill_command",
                "description": "Stop a command session still running, and everything it started.",
                "parameters": {
                    "type": "object",
                    "properties": { "session_id": { "type": "integer" } },
                    "required": ["session_id"],
                    "additionalProperties": false
                }
            }
        }),
    ]
}

fn apply_patch_tool() -> Value {
    json!({
        "type": "function",
        "function": {
            "name": "apply_patch",
            "description": "Change files in the workspace with a patch: add, update, move or delete files, all at once (if any part doesn't apply, nothing changes). Read a file before you change it, and make each part from its lines exactly as they are. The format:\n*** Begin Patch\n*** Add File: path/new.txt\n+every line of the new file, each starting with +\n*** Update File: path/file.py\n*** Move to: path/renamed.py   (only to move it)\n@@ def some_function():   (optional: a line to find first, when the lines around a change aren't unique)\n a line kept, starting with a space\n-a line taken out\n+a line put in\n*** Delete File: path/old.txt\n*** End Patch\nGive about 3 lines kept above and below each change. Paths are relative to the workspace.",
            "parameters": {
                "type": "object",
                "properties": { "input": { "type": "string", "description": "The whole patch, from *** Begin Patch to *** End Patch." } },
                "required": ["input"],
                "additionalProperties": false
            }
        }
    })
}

fn edit_file_tool() -> Value {
    json!({
        "type": "function",
        "function": {
            "name": "edit_file",
            "description": "Change a file in the workspace: replace old with new. old must be the file's text exactly (read it first), and there once, unless replace_all.",
            "parameters": {
                "type": "object",
                "properties": {
                    "path": { "type": "string" },
                    "old": { "type": "string" },
                    "new": { "type": "string" },
                    "replace_all": { "type": "boolean" }
                },
                "required": ["path", "old", "new"],
                "additionalProperties": false
            }
        }
    })
}

fn write_file_tool() -> Value {
    json!({
        "type": "function",
        "function": {
            "name": "write_file",
            "description": "Write a whole file in the workspace: a new file, or all of one you've read (its line endings are kept). For a change to part of a file, patch it instead.",
            "parameters": {
                "type": "object",
                "properties": { "path": { "type": "string" }, "content": { "type": "string" } },
                "required": ["path", "content"],
                "additionalProperties": false
            }
        }
    })
}

/// The read tools.
fn reads() -> Value {
    json!([
        {
            "type": "function",
            "function": {
                "name": "read_file",
                "description": "Read a file in the workspace: its lines, numbered (`    12\\tthe line`). Paths are relative to the workspace, or full paths inside it. Long files come a page at a time: pass offset (the first line, from 1) and limit (how many lines) to read on.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "offset": { "type": "integer", "description": "The first line to read (from 1)." },
                        "limit": { "type": "integer", "description": "How many lines (2000 unless less is asked)." }
                    },
                    "required": ["path"],
                    "additionalProperties": false
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "list_dir",
                "description": "List a folder in the workspace, like ls: folders first (ending in /), then files. depth 1 (the default) to 3 goes into sub-folders. Build output and .git are left out.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "The folder, relative to the workspace (\".\" or empty: the workspace itself)." },
                        "depth": { "type": "integer" }
                    },
                    "additionalProperties": false
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "glob",
                "description": "Find the workspace's files whose paths match a glob pattern (src/**/*.ts, *.md, **/test_*.py), newest first. Git-ignored files are left out.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "pattern": { "type": "string" },
                        "path": { "type": "string", "description": "Only under this folder (relative to the workspace)." }
                    },
                    "required": ["pattern"],
                    "additionalProperties": false
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "grep",
                "description": "Search the workspace's files for a regular expression, like ripgrep: each match as path:line:text. Narrow it with path (a folder or a file) and glob (*.rs). context gives that many lines around each match (0 to 3).",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "pattern": { "type": "string" },
                        "path": { "type": "string" },
                        "glob": { "type": "string" },
                        "ignore_case": { "type": "boolean" },
                        "context": { "type": "integer" }
                    },
                    "required": ["pattern"],
                    "additionalProperties": false
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "update_plan",
                "description": "Keep a short to-do list for this task, which the user sees as you work: the whole list each time, each step pending, in_progress or completed, at most one in progress.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "explanation": { "type": "string" },
                        "plan": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "step": { "type": "string" },
                                    "status": { "type": "string", "enum": ["pending", "in_progress", "completed"] }
                                },
                                "required": ["step", "status"],
                                "additionalProperties": false
                            }
                        }
                    },
                    "required": ["plan"],
                    "additionalProperties": false
                }
            }
        }
    ])
}

/// What a tool call came to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Out {
    /// What goes back to the model.
    pub text: String,
    /// The turn's to-do list (`update_plan`).
    pub todos: Option<Vec<crate::agents::steps::Todo>>,
    /// It failed (a missing file, a bad pattern).
    pub failed: bool,
    /// A file read whole or in part: its name and SHA-256, for the stale-edit
    /// guard (`write.rs`).
    pub seen: Option<(String, String)>,
    /// Pictures it came back with (one of Yap's tools: a page's, the
    /// screen's), sent to the model after the step's results.
    pub pictures: Vec<crate::ai::claude_code::session::Image>,
}

fn failed(text: impl Into<String>) -> Out {
    Out { text: text.into(), failed: true, ..Default::default() }
}

fn ok(text: impl Into<String>) -> Out {
    Out { text: text.into(), ..Default::default() }
}

fn arg<'a>(args: &'a Value, key: &str) -> &'a str {
    args.get(key).and_then(Value::as_str).unwrap_or("").trim()
}

/// **A call as the thread shows it**: the same line, file and range as
/// Claude Code's own tool of that kind (`steps::of_tool`: "Reading
/// src/beds.js", "Searching the files · water", "Looking for files ·
/// *.md"), so a Code chat reads alike on either engine; a plan's list as its
/// to-dos. Pure.
pub fn seen(name: &str, args: &Value, folder: &Path) -> crate::agents::steps::Seen {
    use crate::agents::steps::of_tool;
    let path = arg(args, "path");
    match name {
        "read_file" => of_tool("Read", &json!({ "file_path": path, "offset": args.get("offset"), "limit": args.get("limit") }), folder),
        "list_dir" => of_tool("LS", &json!({ "path": path }), folder),
        "glob" => of_tool("Glob", &json!({ "pattern": arg(args, "pattern"), "path": path }), folder),
        "grep" => of_tool("Grep", &json!({ "pattern": arg(args, "pattern"), "path": path }), folder),
        "update_plan" => crate::agents::steps::Seen { step: "Updating the plan".into(), todos: plan_of(args), ..Default::default() },
        other => crate::agents::steps::Seen { step: format!("Using {other}"), ..Default::default() },
    }
}

/// **Run tool `name`** with `args` in the workspace at `root`. Blocking.
pub fn run(root: &Path, name: &str, args: &Value) -> Out {
    let out = match name {
        "read_file" => read_file(root, args),
        "list_dir" => list_dir(root, args),
        "glob" => glob(root, args),
        "grep" => grep(root, args),
        "update_plan" => update_plan(args),
        _ => failed(format!("There's no tool called {name} here.")),
    };
    Out { text: cut(&out.text), ..out }
}

/// `text` cut to [`OUTPUT_MAX`] characters: half from the start, half from
/// the end, saying how much was left out. Pure.
pub fn cut(text: &str) -> String {
    let n = text.chars().count();
    if n <= OUTPUT_MAX {
        return text.to_string();
    }
    let half = OUTPUT_MAX / 2;
    let head: String = text.chars().take(half).collect();
    let tail: String = text.chars().skip(n - half).collect();
    format!("{head}\n… {} characters left out …\n{tail}", n - OUTPUT_MAX)
}

fn read_file(root: &Path, args: &Value) -> Out {
    let file = match crate::agents::files::resolve(root, arg(args, "path")) {
        Ok(f) => f,
        Err(e) => return failed(e.words()),
    };
    let Ok(bytes) = std::fs::read(&file.abs) else { return failed("That file couldn't be read.") };
    if is_picture(&file.rel) {
        return failed("That's a picture, which this tool can't open yet: ask the user what it shows if you need it.");
    }
    if bytes.iter().take(8_000).any(|b| *b == 0) {
        return failed("That isn't a text file.");
    }
    let text = String::from_utf8_lossy(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes)).into_owned();
    let offset = args.get("offset").and_then(Value::as_u64).unwrap_or(1).max(1) as usize;
    let limit = args.get("limit").and_then(Value::as_u64).map_or(READ_LINES, |l| (l as usize).clamp(1, READ_LINES));
    let (numbered, total) = numbered(&text, offset, limit);
    let last = (offset + limit - 1).min(total);
    let more = if total == 0 {
        "(The file is empty.)".to_string()
    } else if offset > total {
        format!("(The file has {total} lines: nothing from line {offset}.)")
    } else if last < total {
        format!("\n(Lines {offset}–{last} of {total}. Read on with offset {}.)", last + 1)
    } else {
        String::new()
    };
    Out { text: format!("{numbered}{more}"), seen: Some((file.rel.clone(), super::write::hash(&bytes))), ..Default::default() }
}

/// `text`'s lines `offset`.. (from 1), at most `limit`, each numbered and cut
/// at [`LINE_MAX`]; and how many lines it has. Pure.
pub fn numbered(text: &str, offset: usize, limit: usize) -> (String, usize) {
    let lines: Vec<&str> = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
    // (A file that ends in a newline has no line after it.)
    let total = if text.is_empty() { 0 } else if text.ends_with('\n') { lines.len() - 1 } else { lines.len() };
    let out: Vec<String> = lines
        .iter()
        .take(total)
        .enumerate()
        .skip(offset.saturating_sub(1))
        .take(limit)
        .map(|(i, l)| {
            let l = if l.chars().count() > LINE_MAX { format!("{}…", l.chars().take(LINE_MAX).collect::<String>()) } else { (*l).to_string() };
            format!("{:>6}\t{l}", i + 1)
        })
        .collect();
    (out.join("\n"), total)
}

fn is_picture(rel: &str) -> bool {
    let lower = rel.to_ascii_lowercase();
    [".png", ".jpg", ".jpeg", ".gif", ".webp", ".bmp", ".ico"].iter().any(|e| lower.ends_with(e))
}

/// **A folder `raw` names in the workspace at `root`** (`""` or `"."`: the
/// workspace): canonicalized, never outside it.
pub fn resolve_dir(root: &Path, raw: &str) -> Result<PathBuf, &'static str> {
    let real_root = std::fs::canonicalize(root).map_err(|_| "The workspace isn't there any more.")?;
    let raw = raw.trim().trim_matches('"');
    if raw.is_empty() || raw == "." || raw == "./" {
        return Ok(real_root);
    }
    let joined = if Path::new(raw).is_absolute() { PathBuf::from(raw) } else { real_root.join(raw) };
    let real = std::fs::canonicalize(&joined).map_err(|_| "There's no such folder in the workspace.")?;
    if !real.starts_with(&real_root) {
        return Err("That folder isn't in this chat's workspace.");
    }
    if !real.is_dir() {
        return Err("That's a file, not a folder: read_file reads it.");
    }
    Ok(real)
}

fn list_dir(root: &Path, args: &Value) -> Out {
    let dir = match resolve_dir(root, arg(args, "path")) {
        Ok(d) => d,
        Err(e) => return failed(e),
    };
    let depth = args.get("depth").and_then(Value::as_u64).unwrap_or(1).clamp(1, 3) as usize;
    let mut lines = Vec::new();
    let mut more = false;
    walk_dir(&dir, depth, 0, &mut lines, &mut more);
    let mut text = if lines.is_empty() { "(Empty.)".to_string() } else { lines.join("\n") };
    if more {
        text.push_str(&format!("\n(More than {DIR_MOST} entries: list a sub-folder, or use glob.)"));
    }
    ok(text)
}

fn walk_dir(dir: &Path, depth: usize, level: usize, lines: &mut Vec<String>, more: &mut bool) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut items: Vec<(bool, String, PathBuf)> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let is_dir = e.file_type().ok()?.is_dir();
            (!(is_dir && crate::agents::mention::SKIPPED.contains(&name.as_str())) && name != ".git").then(|| (is_dir, name, e.path()))
        })
        .collect();
    items.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase())));
    for (is_dir, name, path) in items {
        if lines.len() >= DIR_MOST {
            *more = true;
            return;
        }
        let indent = "  ".repeat(level);
        lines.push(if is_dir { format!("{indent}{name}/") } else { format!("{indent}{name}") });
        if is_dir && level + 1 < depth {
            walk_dir(&path, depth, level + 1, lines, more);
        }
    }
}

/// **A glob pattern as a regular expression** over `/`-separated paths:
/// `**` any folders (or none), `*` any characters but `/`, `?` one, `{a,b}`
/// either, case left as it is. A pattern without a `/` matches a file's
/// name anywhere (`*.rs`). Pure.
pub fn glob_regex(pattern: &str) -> Option<regex::Regex> {
    let p = pattern.trim().trim_start_matches("./").replace('\\', "/");
    if p.is_empty() {
        return None;
    }
    let anywhere = !p.contains('/');
    let mut re = String::from(if anywhere { "(?i)^(?:.*/)?" } else { "(?i)^" });
    let chars: Vec<char> = p.chars().collect();
    let mut i = 0;
    let mut in_set = false;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '*' if chars.get(i + 1) == Some(&'*') => {
                // `**/` any folders or none; `**` at the end anything.
                if chars.get(i + 2) == Some(&'/') {
                    re.push_str("(?:.*/)?");
                    i += 3;
                } else {
                    re.push_str(".*");
                    i += 2;
                }
                continue;
            }
            '*' => re.push_str("[^/]*"),
            '?' => re.push_str("[^/]"),
            '{' => {
                in_set = true;
                re.push_str("(?:");
            }
            '}' if in_set => {
                in_set = false;
                re.push(')');
            }
            ',' if in_set => re.push('|'),
            c => re.push_str(&regex::escape(&c.to_string())),
        }
        i += 1;
    }
    re.push('$');
    regex::Regex::new(&re).ok()
}

/// The workspace's files under `under` (relative, `/`-separated), Git's list
/// or a walk (`mention::list`).
fn files_under(root: &Path, under: &str) -> Result<Vec<String>, &'static str> {
    let all = crate::agents::mention::list(root);
    let prefix = if under.is_empty() || under == "." {
        String::new()
    } else {
        let dir = resolve_dir(root, under)?;
        let real_root = std::fs::canonicalize(root).map_err(|_| "The workspace isn't there any more.")?;
        let rel = dir.strip_prefix(&real_root).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_default();
        if rel.is_empty() {
            String::new()
        } else {
            format!("{rel}/")
        }
    };
    Ok(all.iter().filter(|f| prefix.is_empty() || f.starts_with(&prefix)).cloned().collect())
}

fn glob(root: &Path, args: &Value) -> Out {
    let Some(re) = glob_regex(arg(args, "pattern")) else { return failed("That isn't a glob pattern.") };
    let files = match files_under(root, arg(args, "path")) {
        Ok(f) => f,
        Err(e) => return failed(e),
    };
    let mut hits: Vec<(std::time::SystemTime, String)> = files
        .into_iter()
        .filter(|f| re.is_match(f))
        .map(|f| (std::fs::metadata(root.join(&f)).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH), f))
        .collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let total = hits.len();
    let mut text: String = hits.iter().take(LIST_MOST).map(|(_, f)| f.as_str()).collect::<Vec<_>>().join("\n");
    if total == 0 {
        text = "(No files match.)".into();
    } else if total > LIST_MOST {
        text.push_str(&format!("\n({} more: narrow the pattern or the path.)", total - LIST_MOST));
    }
    ok(text)
}

fn grep(root: &Path, args: &Value) -> Out {
    let pattern = arg(args, "pattern");
    let ignore_case = args.get("ignore_case").and_then(Value::as_bool).unwrap_or(false);
    let re = match regex::RegexBuilder::new(pattern).case_insensitive(ignore_case).build() {
        Ok(r) => r,
        Err(_) => return failed("That isn't a regular expression this search understands (Rust's regex syntax)."),
    };
    let context = args.get("context").and_then(Value::as_u64).unwrap_or(0).min(3) as usize;
    let path = arg(args, "path");
    // A file named in `path`: that file alone.
    let files = match crate::agents::files::resolve(root, path).ok().filter(|_| !path.is_empty()) {
        Some(f) => vec![f.rel],
        None => match files_under(root, path) {
            Ok(f) => f,
            Err(e) => return failed(e),
        },
    };
    let only = glob_regex(arg(args, "glob"));
    let mut out = Vec::new();
    let mut found = 0usize;
    let mut capped = false;
    'files: for f in files.iter().filter(|f| only.as_ref().is_none_or(|g| g.is_match(f))) {
        let abs = root.join(f);
        if std::fs::metadata(&abs).map(|m| m.len()).unwrap_or(u64::MAX) > GREP_FILE_MAX {
            continue;
        }
        let Ok(bytes) = std::fs::read(&abs) else { continue };
        if bytes.iter().take(8_000).any(|b| *b == 0) {
            continue;
        }
        let text = String::from_utf8_lossy(&bytes);
        let lines: Vec<&str> = text.lines().collect();
        let mut shown_to = 0usize;
        for (i, line) in lines.iter().enumerate() {
            if !re.is_match(line) {
                continue;
            }
            if found >= LIST_MOST {
                capped = true;
                break 'files;
            }
            found += 1;
            let from = i.saturating_sub(context).max(shown_to);
            for (j, l) in lines.iter().enumerate().take(i).skip(from) {
                out.push(format!("{f}-{}-{}", j + 1, line_of(l)));
            }
            out.push(format!("{f}:{}:{}", i + 1, line_of(line)));
            let to = (i + 1 + context).min(lines.len());
            for (j, l) in lines.iter().enumerate().take(to).skip(i + 1) {
                out.push(format!("{f}-{}-{}", j + 1, line_of(l)));
            }
            shown_to = to;
        }
    }
    let mut text = if out.is_empty() { "(No matches.)".to_string() } else { out.join("\n") };
    if capped {
        text.push_str(&format!("\n(Stopped at {LIST_MOST} matches: narrow the pattern, the path or the glob.)"));
    }
    ok(text)
}

/// A grep line as it's shown: its indent kept, cut at 300 characters.
fn line_of(l: &str) -> String {
    crate::agents::steps::clip(l.trim_end(), 300)
}

/// An `update_plan`'s list as the turn's to-dos (`None`: none in it).
fn plan_of(args: &Value) -> Option<Vec<crate::agents::steps::Todo>> {
    let todos: Vec<crate::agents::steps::Todo> = args
        .get("plan")
        .and_then(Value::as_array)
        .map(|steps| {
            steps
                .iter()
                .filter_map(|p| {
                    let content = p.get("step").and_then(Value::as_str)?.trim().to_string();
                    let status = match p.get("status").and_then(Value::as_str).unwrap_or("pending") {
                        "in_progress" | "inProgress" => "in_progress",
                        "completed" => "completed",
                        _ => "pending",
                    };
                    (!content.is_empty()).then(|| crate::agents::steps::Todo { content, status: status.into(), active_form: String::new() })
                })
                .collect()
        })
        .unwrap_or_default();
    (!todos.is_empty()).then_some(todos)
}

fn update_plan(args: &Value) -> Out {
    match plan_of(args) {
        Some(todos) => Out { text: "Plan updated.".into(), todos: Some(todos), ..Default::default() },
        None => failed("The plan needs at least one step."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn workspace(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("yap-harness-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::create_dir_all(dir.join("node_modules").join("dep")).unwrap();
        std::fs::write(dir.join("notes.md"), "# Beds\nNorth bed: carrots\r\nSouth bed: beans\n").unwrap();
        std::fs::write(dir.join("src").join("beds.js"), "export const beds = 3;\nexport function water() {}\n").unwrap();
        std::fs::write(dir.join("node_modules").join("dep").join("x.js"), "beds").unwrap();
        dir
    }

    #[test]
    fn a_read_is_numbered_and_paged_and_says_how_to_read_on() {
        let (text, total) = numbered("a\nb\r\nc\n", 1, 10);
        assert_eq!((text.as_str(), total), ("     1\ta\n     2\tb\n     3\tc", 3));
        let (text, _) = numbered("a\nb\nc", 2, 1);
        assert_eq!(text, "     2\tb");
        let dir = workspace("read");
        let out = run(&dir, "read_file", &json!({ "path": "notes.md", "limit": 2 }));
        assert!(out.text.starts_with("     1\t# Beds\n     2\tNorth bed: carrots"), "{}", out.text);
        assert!(out.text.contains("(Lines 1–2 of 3. Read on with offset 3.)"));
        assert!(!out.failed);
        assert_eq!(seen("read_file", &json!({ "path": "notes.md", "offset": 40, "limit": 20 }), &dir).step, "Reading notes.md");
        // Never outside the workspace.
        let outside = run(&dir, "read_file", &json!({ "path": "../../Windows/win.ini" }));
        assert!(outside.failed);
        assert!(run(&dir, "read_file", &json!({ "path": "nothing.txt" })).failed);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_glob_is_a_path_pattern() {
        let m = |p: &str, path: &str| glob_regex(p).unwrap().is_match(path);
        assert!(m("*.md", "notes.md") && m("*.md", "docs/a.md"));
        assert!(m("src/**/*.js", "src/beds.js") && m("src/**/*.js", "src/a/b/c.js"));
        assert!(!m("src/*.js", "src/a/b.js"));
        assert!(m("**/test_?.py", "a/test_1.py"));
        assert!(m("*.{ts,js}", "x.ts") && m("*.{ts,js}", "y.js") && !m("*.{ts,js}", "z.rs"));
        assert!(glob_regex("  ").is_none());
    }

    #[test]
    fn list_grep_and_glob_stay_in_the_workspace_and_leave_out_build_output() {
        let dir = workspace("search");
        let listed = run(&dir, "list_dir", &json!({}));
        assert_eq!(listed.text, "src/\nnotes.md");
        assert_eq!(run(&dir, "list_dir", &json!({ "depth": 2 })).text, "src/\n  beds.js\nnotes.md");
        assert!(run(&dir, "list_dir", &json!({ "path": ".." })).failed);
        let found = run(&dir, "glob", &json!({ "pattern": "*.js" }));
        assert_eq!(found.text, "src/beds.js", "node_modules is left out");
        let hits = run(&dir, "grep", &json!({ "pattern": "beds?", "ignore_case": true }));
        assert!(hits.text.contains("notes.md:1:# Beds") && hits.text.contains("src/beds.js:1:export const beds = 3;"), "{}", hits.text);
        assert!(!hits.text.contains("node_modules"));
        let narrow = run(&dir, "grep", &json!({ "pattern": "water", "path": "src", "context": 1 }));
        assert_eq!(narrow.text, "src/beds.js-1-export const beds = 3;\nsrc/beds.js:2:export function water() {}");
        assert!(run(&dir, "grep", &json!({ "pattern": "(" })).failed);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_plan_is_the_turns_to_do_list_and_long_results_are_cut() {
        let out = run(Path::new("."), "update_plan", &json!({ "plan": [{ "step": "Read the beds", "status": "completed" }, { "step": "Explain", "status": "in_progress" }] }));
        assert_eq!(out.todos.unwrap().iter().map(|t| t.status.as_str()).collect::<Vec<_>>(), ["completed", "in_progress"]);
        assert!(run(Path::new("."), "update_plan", &json!({ "plan": [] })).failed);
        let long = "x".repeat(OUTPUT_MAX + 10);
        let c = cut(&long);
        assert!(c.contains("… 10 characters left out …") && c.chars().count() < OUTPUT_MAX + 40);
        assert_eq!(seen("grep", &json!({ "pattern": "water" }), Path::new(".")).step, "Searching the files · water");
        assert_eq!(seen("glob", &json!({ "pattern": "*.md" }), Path::new(".")).step, "Looking for files · *.md");
    }
}
