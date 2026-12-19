//! **The harness's edit engine** (19 Dec 2026, phase 2): the `apply_patch`
//! format GPT models are trained on (OpenAI's guidance: "use our exact
//! apply_patch format"), and the plain find-and-replace `edit_file` other
//! models use. Pure: text in, text out — the files are `write.rs`'s.
//!
//! The patch format, as Codex documents it:
//!
//! ```text
//! *** Begin Patch
//! *** Add File: notes/new.md
//! +a line of the new file
//! *** Update File: src/beds.js
//! *** Move to: src/garden.js        (optional)
//! @@ export function water(bed) {   (optional: a line to find first)
//!  a line kept
//! -a line taken out
//! +a line put in
//! *** End of File                   (optional: this part is the file's end)
//! *** Delete File: old.txt
//! *** End Patch
//! ```
//!
//! - **Finding a part**: its kept and taken-out lines, in order, from where
//!   the part before it ended — exactly first, then ignoring spaces at the
//!   ends of lines, then at both ends, then with typographic dashes and
//!   quotes read as plain ones (Codex's own tolerance). Not found: an error
//!   naming the line it looked for, and nothing anywhere is changed.
//! - **The file's own shape kept** ([`Text`]): its line endings (CRLF stays
//!   CRLF), a byte-order mark, whether it ends with a newline. A file that
//!   isn't UTF-8 is refused.

/// One file's change in a patch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    /// A new file: its lines.
    Add { path: String, lines: Vec<String> },
    Delete { path: String },
    Update { path: String, move_to: Option<String>, chunks: Vec<Chunk> },
}

impl Op {
    pub fn path(&self) -> &str {
        match self {
            Op::Add { path, .. } | Op::Delete { path } | Op::Update { path, .. } => path,
        }
    }
}

/// One part of an update: where it is and what changes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Chunk {
    /// The `@@` line's text: a line to find first (a function's start).
    pub header: Option<String>,
    /// The lines as they are (kept and taken out), in order.
    pub old: Vec<String>,
    /// The lines as they'll be (kept and put in), in order.
    pub new: Vec<String>,
    /// This part is the file's end (`*** End of File`).
    pub eof: bool,
}

const BEGIN: &str = "*** Begin Patch";
const END: &str = "*** End Patch";
const ADD: &str = "*** Add File: ";
const DELETE: &str = "*** Delete File: ";
const UPDATE: &str = "*** Update File: ";
const MOVE: &str = "*** Move to: ";
const EOF_MARK: &str = "*** End of File";

/// **A patch, read** (`input`, the tool's whole argument). Lenient where it
/// costs nothing: a shell heredoc around it (`apply_patch <<'EOF' … EOF`),
/// spaces around the markers, a first part with no `@@`.
pub fn parse(input: &str) -> Result<Vec<Op>, String> {
    let mut lines: Vec<&str> = input.lines().collect();
    // (A heredoc around it, as Codex's shell form writes it.)
    while lines.first().is_some_and(|l| l.trim().is_empty() || (!l.trim().starts_with("***") && l.contains("<<"))) {
        lines.remove(0);
    }
    while lines.last().is_some_and(|l| l.trim().is_empty() || matches!(l.trim(), "EOF" | "'EOF'" | "\"EOF\"")) {
        lines.pop();
    }
    if lines.first().map(|l| l.trim()) != Some(BEGIN) {
        return Err(format!("A patch starts with the line \"{BEGIN}\"."));
    }
    if lines.last().map(|l| l.trim()) != Some(END) {
        return Err(format!("A patch ends with the line \"{END}\"."));
    }
    let body = &lines[1..lines.len() - 1];
    let mut ops = Vec::new();
    let mut i = 0;
    while i < body.len() {
        let line = body[i].trim_end();
        let head = line.trim_start();
        if head.is_empty() {
            i += 1;
            continue;
        }
        if let Some(path) = head.strip_prefix(ADD) {
            let path = path_of(path)?;
            i += 1;
            let mut added = Vec::new();
            while i < body.len() && !is_header(body[i]) {
                match body[i].strip_prefix('+') {
                    Some(rest) => added.push(rest.to_string()),
                    None if body[i].trim().is_empty() => added.push(String::new()),
                    None => return Err(format!("In \"{ADD}{path}\", every line starts with +: \"{}\" doesn't.", body[i])),
                }
                i += 1;
            }
            ops.push(Op::Add { path, lines: added });
        } else if let Some(path) = head.strip_prefix(DELETE) {
            ops.push(Op::Delete { path: path_of(path)? });
            i += 1;
        } else if let Some(path) = head.strip_prefix(UPDATE) {
            let path = path_of(path)?;
            i += 1;
            let mut move_to = None;
            if let Some(to) = body.get(i).and_then(|l| l.trim().strip_prefix(MOVE)) {
                move_to = Some(path_of(to)?);
                i += 1;
            }
            let mut chunks: Vec<Chunk> = Vec::new();
            while i < body.len() && !is_header(body[i]) {
                let l = body[i];
                if l.trim_start().starts_with("@@") {
                    let header = l.trim_start().trim_start_matches("@@").trim();
                    chunks.push(Chunk { header: (!header.is_empty()).then(|| header.to_string()), ..Default::default() });
                } else if l.trim() == EOF_MARK {
                    match chunks.last_mut() {
                        Some(c) => c.eof = true,
                        None => return Err(format!("\"{EOF_MARK}\" comes after a part of \"{UPDATE}{path}\".")),
                    }
                } else {
                    // (A first part may start without its @@.)
                    if chunks.is_empty() {
                        chunks.push(Chunk::default());
                    }
                    let c = chunks.last_mut().expect("a part");
                    match l.chars().next() {
                        Some(' ') => {
                            c.old.push(l[1..].to_string());
                            c.new.push(l[1..].to_string());
                        }
                        Some('-') => c.old.push(l[1..].to_string()),
                        Some('+') => c.new.push(l[1..].to_string()),
                        // (An empty line in a part: an empty line kept.)
                        None => {
                            c.old.push(String::new());
                            c.new.push(String::new());
                        }
                        _ => return Err(format!("In \"{UPDATE}{path}\", a line of a part starts with a space, - or +: \"{l}\" doesn't.")),
                    }
                }
                i += 1;
            }
            chunks.retain(|c| !(c.old.is_empty() && c.new.is_empty() && c.header.is_none()));
            if chunks.is_empty() && move_to.is_none() {
                return Err(format!("\"{UPDATE}{path}\" has no change in it."));
            }
            ops.push(Op::Update { path, move_to, chunks });
        } else {
            return Err(format!("A patch's files start with \"{ADD}\", \"{UPDATE}\" or \"{DELETE}\": \"{line}\" doesn't."));
        }
    }
    if ops.is_empty() {
        return Err("The patch changes nothing.".into());
    }
    Ok(ops)
}

fn is_header(line: &str) -> bool {
    let l = line.trim_start();
    l.starts_with(ADD) || l.starts_with(DELETE) || l.starts_with(UPDATE)
}

fn path_of(raw: &str) -> Result<String, String> {
    let p = raw.trim().trim_matches('"').trim_matches('`').trim();
    if p.is_empty() {
        return Err("A file in the patch has no path.".into());
    }
    Ok(p.replace('\\', "/"))
}

// ---- a file's text ----

/// **A text file's shape and lines**: what's kept as it was when it's
/// written back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    pub lines: Vec<String>,
    /// Its lines end in CRLF (most of them did).
    pub crlf: bool,
    /// It started with a UTF-8 byte-order mark.
    pub bom: bool,
    /// Its last line ended with a newline.
    pub final_newline: bool,
}

impl Text {
    /// `bytes` as text; `Err` when it isn't UTF-8 (or has a NUL: not text).
    pub fn read(bytes: &[u8]) -> Result<Text, String> {
        let (bom, rest) = match bytes.strip_prefix(b"\xEF\xBB\xBF") {
            Some(r) => (true, r),
            None => (false, bytes),
        };
        if rest.contains(&0) {
            return Err("That isn't a text file, so it can't be edited.".into());
        }
        let s = std::str::from_utf8(rest).map_err(|_| "That file isn't UTF-8 text, so the harness can't edit it safely.".to_string())?;
        let crlf_count = s.matches("\r\n").count();
        let lf_count = s.matches('\n').count();
        let crlf = crlf_count > 0 && crlf_count * 2 >= lf_count;
        let flat = s.replace("\r\n", "\n");
        // (An empty file counts as ending in one: lines put in it end with a newline.)
        let final_newline = flat.ends_with('\n') || flat.is_empty();
        let mut lines: Vec<String> = flat.split('\n').map(str::to_string).collect();
        if final_newline || flat.is_empty() {
            lines.pop();
        }
        Ok(Text { lines, crlf, bom, final_newline })
    }

    /// A new file's: LF, no mark, a newline at its end.
    pub fn new_file(lines: Vec<String>) -> Text {
        Text { lines, crlf: false, bom: false, final_newline: true }
    }

    /// Back to bytes, in its own shape.
    pub fn bytes(&self) -> Vec<u8> {
        let eol = if self.crlf { "\r\n" } else { "\n" };
        let mut s = self.lines.join(eol);
        if !self.lines.is_empty() && self.final_newline {
            s.push_str(eol);
        }
        let mut out = Vec::with_capacity(s.len() + 3);
        if self.bom {
            out.extend_from_slice(b"\xEF\xBB\xBF");
        }
        out.extend_from_slice(s.as_bytes());
        out
    }

    /// Its lines with `\n` between them (diffs, the model's view).
    pub fn joined(&self) -> String {
        let mut s = self.lines.join("\n");
        if !self.lines.is_empty() && self.final_newline {
            s.push('\n');
        }
        s
    }
}

// ---- applying an update ----

/// The ways two lines may match, strictest first (Codex's own).
fn same(a: &str, b: &str, how: usize) -> bool {
    match how {
        0 => a == b,
        1 => a.trim_end() == b.trim_end(),
        2 => a.trim() == b.trim(),
        _ => plain(a.trim()) == plain(b.trim()),
    }
}

/// Typographic dashes, quotes and spaces as plain ones.
fn plain(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '\u{2010}'..='\u{2015}' | '\u{2212}' => '-',
            '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}' => '\'',
            '\u{201C}' | '\u{201D}' | '\u{201E}' | '\u{201F}' => '"',
            '\u{00A0}' | '\u{2002}'..='\u{200A}' | '\u{202F}' | '\u{205F}' | '\u{3000}' => ' ',
            c => c,
        })
        .collect()
}

/// Where `pattern` is in `lines` from `start` (an `eof` part tried at the
/// end first), at the strictest match that finds it.
fn seek(lines: &[String], pattern: &[String], start: usize, eof: bool) -> Option<usize> {
    if pattern.is_empty() {
        return Some(start.min(lines.len()));
    }
    if pattern.len() > lines.len() {
        return None;
    }
    let last = lines.len() - pattern.len();
    for how in 0..4 {
        let at = |i: usize| pattern.iter().enumerate().all(|(k, p)| same(&lines[i + k], p, how));
        if eof && last >= start && at(last) {
            return Some(last);
        }
        if let Some(i) = (start..=last).find(|&i| at(i)) {
            return Some(i);
        }
    }
    None
}

/// **An update's parts applied to `lines`** (the file `path`'s, for its
/// error): the new lines, or which line couldn't be found.
pub fn apply(lines: &[String], chunks: &[Chunk], path: &str) -> Result<Vec<String>, String> {
    let mut at = 0usize;
    let mut changes: Vec<(usize, usize, Vec<String>)> = Vec::new();
    for c in chunks {
        if let Some(h) = &c.header {
            match seek(lines, std::slice::from_ref(h), at, false) {
                Some(i) => at = i + 1,
                None => return Err(format!("Couldn't find the line \"{h}\" (the @@ line) in {path}. Read the file again and make the patch from its lines as they are now.")),
            }
        }
        if c.old.is_empty() {
            // Lines put in with nothing around them: at the part's place, or the file's end.
            let i = if c.header.is_some() && !c.eof { at } else { lines.len() };
            changes.push((i, 0, c.new.clone()));
            continue;
        }
        let mut old: &[String] = &c.old;
        let mut new: &[String] = &c.new;
        let mut found = seek(lines, old, at, c.eof);
        // (A part ending in an empty line the file doesn't have at its end: tried without it.)
        if found.is_none() && old.last().is_some_and(String::is_empty) {
            old = &old[..old.len() - 1];
            if new.last().is_some_and(String::is_empty) {
                new = &new[..new.len() - 1];
            }
            found = seek(lines, old, at, c.eof);
        }
        let Some(i) = found else {
            let first = c.old.iter().find(|l| !l.trim().is_empty()).cloned().unwrap_or_default();
            return Err(format!("Couldn't find these lines in {path} (the first: \"{first}\"). Read the file again and make the patch from its lines as they are now."));
        };
        changes.push((i, old.len(), new.to_vec()));
        at = i + old.len();
    }
    let mut out = lines.to_vec();
    for (i, n, new) in changes.into_iter().rev() {
        out.splice(i..i + n, new);
    }
    Ok(out)
}

/// **`edit_file`'s change**: `old` replaced by `new` in `text` (every one
/// when `all`, else it must be there exactly once). Line ends as `\n` on
/// both sides. Pure.
pub fn replace(text: &str, old: &str, new: &str, all: bool, path: &str) -> Result<String, String> {
    let old = old.replace("\r\n", "\n");
    let new = new.replace("\r\n", "\n");
    if old.is_empty() {
        return Err("old is empty: say which text to replace (write_file makes a new file).".into());
    }
    if old == new {
        return Err("old and new are the same: nothing would change.".into());
    }
    match text.matches(&old).count() {
        0 => Err(format!("That text isn't in {path}. Read the file again and copy the text exactly, spaces included.")),
        1 => Ok(text.replacen(&old, &new, 1)),
        _ if all => Ok(text.replace(&old, &new)),
        n => Err(format!("That text is in {path} {n} times: give more of the lines around it so it's there once, or set replace_all.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(s: &[&str]) -> Vec<String> {
        s.iter().map(|l| l.to_string()).collect()
    }

    #[test]
    fn a_patch_is_read_file_by_file() {
        let p = "*** Begin Patch\n*** Add File: notes/new.md\n+# New\n+\n+text\n*** Update File: src/beds.js\n*** Move to: src/garden.js\n@@ export function water(bed) {\n-  return bed.dry;\n+  return bed.dry && !bed.raining;\n*** Delete File: old.txt\n*** End Patch\n";
        let ops = parse(p).unwrap();
        assert_eq!(ops[0], Op::Add { path: "notes/new.md".into(), lines: lines(&["# New", "", "text"]) });
        match &ops[1] {
            Op::Update { path, move_to, chunks } => {
                assert_eq!((path.as_str(), move_to.as_deref()), ("src/beds.js", Some("src/garden.js")));
                assert_eq!(chunks[0].header.as_deref(), Some("export function water(bed) {"));
                assert_eq!(chunks[0].old, lines(&["  return bed.dry;"]));
                assert_eq!(chunks[0].new, lines(&["  return bed.dry && !bed.raining;"]));
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(ops[2], Op::Delete { path: "old.txt".into() });
        // A heredoc around it, as the shell form writes it; a first part with no @@.
        let shell = "apply_patch <<'EOF'\n*** Begin Patch\n*** Update File: a.txt\n one\n-two\n+2\n*** End Patch\nEOF";
        assert!(matches!(&parse(shell).unwrap()[0], Op::Update { chunks, .. } if chunks[0].old == lines(&["one", "two"])));
        // Said plainly when it isn't one.
        assert!(parse("--- a/x\n+++ b/x").unwrap_err().contains("*** Begin Patch"));
        assert!(parse("*** Begin Patch\n*** Update File: a\n*** End Patch").unwrap_err().contains("no change"));
        assert!(parse("*** Begin Patch\n*** Add File: a\nno plus\n*** End Patch").unwrap_err().contains("starts with +"));
    }

    #[test]
    fn a_part_is_found_strictly_first_then_more_loosely() {
        let file = lines(&["fn a() {", "    one();", "}", "", "fn b() {", "    one();", "}"]);
        // The @@ line says which one().
        let c = Chunk { header: Some("fn b() {".into()), old: lines(&["    one();"]), new: lines(&["    two();"]), eof: false };
        assert_eq!(apply(&file, &[c], "x.rs").unwrap()[5], "    two();");
        // Without it, the first.
        let c = Chunk { old: lines(&["    one();"]), new: lines(&["    two();"]), ..Default::default() };
        assert_eq!(apply(&file, &[c], "x.rs").unwrap()[1], "    two();");
        // Spaces at the ends of lines and typographic quotes forgiven.
        let quoted = lines(&["say(\u{201C}hi\u{201D});   "]);
        let c = Chunk { old: lines(&["say(\"hi\");"]), new: lines(&["say(\"hello\");"]), ..Default::default() };
        assert_eq!(apply(&quoted, &[c], "q.js").unwrap(), lines(&["say(\"hello\");"]));
        // Not there: the line it looked for, and nothing applied.
        let c = Chunk { old: lines(&["    three();"]), new: lines(&["x"]), ..Default::default() };
        let e = apply(&file, &[c], "x.rs").unwrap_err();
        assert!(e.contains("x.rs") && e.contains("three();"), "{e}");
        // Lines put in at the end; an End of File part matched at the end.
        let c = Chunk { new: lines(&["// end"]), eof: true, ..Default::default() };
        assert_eq!(apply(&file, &[c], "x.rs").unwrap().last().unwrap(), "// end");
        let c = Chunk { old: lines(&["}"]), new: lines(&["} // b"]), eof: true, ..Default::default() };
        let out = apply(&file, &[c], "x.rs").unwrap();
        assert_eq!((out[2].as_str(), out[6].as_str()), ("}", "} // b"));
        // Parts in order, each after the one before.
        let c1 = Chunk { old: lines(&["    one();"]), new: lines(&["    first();"]), ..Default::default() };
        let c2 = Chunk { old: lines(&["    one();"]), new: lines(&["    second();"]), ..Default::default() };
        let out = apply(&file, &[c1, c2], "x.rs").unwrap();
        assert_eq!((out[1].as_str(), out[5].as_str()), ("    first();", "    second();"));
    }

    #[test]
    fn a_files_own_shape_is_kept() {
        let crlf = Text::read(b"\xEF\xBB\xBFone\r\ntwo\r\n").unwrap();
        assert!(crlf.crlf && crlf.bom && crlf.final_newline);
        assert_eq!(crlf.lines, lines(&["one", "two"]));
        let edited = Text { lines: lines(&["one", "2", "three"]), ..crlf.clone() };
        assert_eq!(edited.bytes(), b"\xEF\xBB\xBFone\r\n2\r\nthree\r\n");
        // No newline at its end stays so; unicode stays whole.
        let t = Text::read("caf\u{e9}\nna\u{ef}ve".as_bytes()).unwrap();
        assert!(!t.final_newline && !t.crlf);
        assert_eq!(Text { lines: lines(&["caf\u{e9}", "na\u{ef}ve!"]), ..t }.bytes(), "caf\u{e9}\nna\u{ef}ve!".as_bytes());
        // Empty, then with a line: it ends with a newline.
        let empty = Text::read(b"").unwrap();
        assert!(empty.lines.is_empty());
        assert_eq!(Text { lines: lines(&["x"]), ..empty }.bytes(), b"x\n");
        // Not UTF-8, or not text: refused.
        assert!(Text::read(&[0xff, 0xfe, 0x41]).unwrap_err().contains("UTF-8"));
        assert!(Text::read(b"a\0b").unwrap_err().contains("isn't a text file"));
        assert_eq!(Text::new_file(lines(&["a"])).bytes(), b"a\n");
    }

    #[test]
    fn edit_file_replaces_text_found_once() {
        let t = "a = 1\nb = 1\n";
        assert_eq!(replace(t, "b = 1", "b = 2", false, "c.py").unwrap(), "a = 1\nb = 2\n");
        assert!(replace(t, "= 1", "= 2", false, "c.py").unwrap_err().contains("2 times"));
        assert_eq!(replace(t, "= 1", "= 2", true, "c.py").unwrap(), "a = 2\nb = 2\n");
        assert!(replace(t, "c = 1", "c = 2", false, "c.py").unwrap_err().contains("isn't in c.py"));
        assert!(replace(t, "", "x", false, "c.py").is_err());
        // CRLF in the model's text matches the file's lines.
        assert_eq!(replace("x\ny\n", "x\r\ny", "x\r\nz", false, "d").unwrap(), "x\nz\n");
    }
}
