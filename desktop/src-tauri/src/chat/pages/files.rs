//! **A page from a file on this PC, in a Code chat** (12 Dec 2026; the
//! maintainer, after a Code chat's Claude was told "Yap never opens a file
//! from this PC beside the chat" about a preview it had just written, and
//! spent four minutes rendering it with a headless Edge instead: "This is a
//! design flaw … that absolutely should be a thing").
//!
//! A Code chat's own session opens an HTML file (`.html`, `.htm`, `.xhtml`,
//! `.svg`) with `browser_navigate` / `browser_tabs` by its full path or its
//! `file:` address ([`open`]). Yap then serves **that file's folder** to the
//! browser beside the chat, at an address of its own:
//! `https://<token>.files.yap.invalid/<path in the folder>` —
//!
//! - **never a network listener**: the address is answered by the page
//!   webview's own `WebResourceRequested` hook ([`serve`], `view.rs`), so no
//!   other app, browser or page on this PC or its network can reach it, and
//!   `.invalid` (RFC 2606) never resolves anywhere; the token is random per
//!   folder and per launch, so a page from the web beside it can't guess one;
//! - **only that folder**: its files and those below it (a path that leaves
//!   it, `..` or a link out, after the file system resolves it: a 404), never
//!   a hidden one (a part starting with `.`: `.git`, `.env`, as a dev server
//!   leaves them out), at most [`MAX_BYTES`] each, no listing;
//! - **only a folder the chat may use** ([`place`]): its workspace or a
//!   folder it added (the + menu's Add folder); in Bypass permissions any of
//!   the person's folders, never Windows' own, Yap's data, a whole drive, the
//!   folder of every account, nor the person's home folder itself (put the page
//!   in a folder of its own) — as `save_to` writes (`dev.rs`);
//! - **a plain chat never**: it has no workspace; its model is told to show a
//!   picture instead (`pictures/local.rs` `not_a_page`).
//!
//! What it serves is what a dev server for that folder would (`preview_start`
//! serves a whole project): the page's scripts may read the folder's other
//! files, as a page from a dev server reads its project's. What a read, a
//! find or a shot of it brings in counts as web content, as any page's.
//!
//! **Kept across restarts** (12 Dec 2026: the maintainer restarted Yap - Dev
//! and the page's tab said the preview had ended, where an artifact in the
//! Claude app stays put): each folder's token is kept in
//! `page_folders.json` ([`Kept`]), so a tab still on its address after a
//! restart loads again. A folder unused for [`KEEP_DAYS`] days goes, the
//! [`KEEP_MOST`] most recently opened stay; an address whose folder isn't
//! kept gets [`ENDED`]: open the file again. Reset (agents) empties it.
//!
//! **Privacy**: the log has counts and statuses, never a path or a name.

use std::path::{Path, PathBuf};
#[cfg(not(test))]
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

/// The addresses' host ends with this: `<token>.files.yap.invalid`.
pub const HOST_END: &str = ".files.yap.invalid";

/// A file served at most (bytes): read whole, on the webview's own thread.
pub const MAX_BYTES: u64 = 32 * 1024 * 1024;

/// The files that open as a page.
const PAGE_ENDINGS: &[&str] = &["html", "htm", "xhtml", "svg"];

/// Folders kept at most, the most recently opened.
pub const KEEP_MOST: usize = 100;
/// A folder unopened for this long goes (days).
pub const KEEP_DAYS: u64 = 30;

/// A folder served, and its token.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Kept {
    pub token: String,
    /// The folder, as the file system resolved it when it was opened.
    pub folder: String,
    /// When a page in it was last opened (Unix seconds).
    pub opened: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Store {
    folders: Vec<Kept>,
}

/// page_folders.json's saves.
pub static SAVER: crate::shell::saving::Saver = crate::shell::saving::Saver::quiet("page_folders", "the folders of pages opened beside Code chats", save_now);

fn save_now() -> Result<(), crate::shell::saving::SaveError> {
    with_store(|s| save(s));
    SAVER.check()
}

#[cfg(not(test))]
static STATE: Mutex<Option<Store>> = Mutex::new(None);

#[cfg(not(test))]
fn path() -> PathBuf {
    crate::config::data_dir().join("page_folders.json")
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

/// Reset (`privacy/reset.rs`, with the agents): every folder goes.
pub fn reset() {
    with_store(|s| {
        *s = Store::default();
        save(s);
    });
}

/// **Which folders stay** at `now` (Unix seconds): none unopened for
/// [`KEEP_DAYS`], at most [`KEEP_MOST`], the most recently opened first. Pure.
pub fn pruned(mut folders: Vec<Kept>, now: u64) -> Vec<Kept> {
    folders.retain(|k| now.saturating_sub(k.opened) <= KEEP_DAYS * 86_400);
    folders.sort_by_key(|k| std::cmp::Reverse(k.opened));
    folders.truncate(KEEP_MOST);
    folders
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// The page an address whose folder Yap no longer serves gets.
pub const ENDED: &str = "<!doctype html><meta charset=utf-8><title>Preview ended</title><body style=\"font:15px system-ui;margin:3em;color:#555\"><p>Yap no longer serves this preview's folder (it wasn't opened for a month, or Yap's data was reset). Ask Claude to open the file again.</p>";

/// **What was asked names an HTML file on this PC**: a `file:` address, or a
/// full path, ending in a page's ending. Pure.
pub fn names_a_page(given: &str) -> bool {
    path_of(given).is_some_and(|p| PAGE_ENDINGS.contains(&ending(&p).as_str()))
}

/// **An address Yap answers itself** (any token: an ended one gets [`ENDED`]).
/// Pure.
pub fn is_ours(uri: &str) -> bool {
    host_token(uri).is_some()
}

/// **Opens `given`** (a full path or a `file:` address of an HTML file) for a
/// Code chat in `workspace` with the folders it `added`, `bypass` its Mode:
/// the page's address, or why not (for the model). Pure but for the file
/// system and the folders served.
pub fn open(given: &str, workspace: &Path, added: &[PathBuf], bypass: bool) -> Result<String, String> {
    let Some(path) = path_of(given) else {
        return Err("Give the file's full path (C:\\…) or its file: address.".into());
    };
    if !PAGE_ENDINGS.contains(&ending(&path).as_str()) {
        return Err("Only an HTML file (.html, .htm, .xhtml) or an SVG opens beside the chat; a picture shows with show_picture.".into());
    }
    let meta = std::fs::metadata(&path).map_err(|_| format!("{} isn't there.", path.display()))?;
    if !meta.is_file() {
        return Err(format!("{} is a folder: give the page's file in it.", path.display()));
    }
    if meta.len() > MAX_BYTES {
        return Err("That file is too big to open beside the chat (32 MB at most).".into());
    }
    let real = std::fs::canonicalize(&path).map_err(|_| format!("{} can't be read.", path.display()))?;
    let Some(folder) = real.parent().map(Path::to_path_buf) else {
        return Err("That file has no folder.".into());
    };
    place(&folder, workspace, added, bypass)?;
    let rel = real.strip_prefix(&folder).map_err(|_| "That file can't be served.".to_string())?;
    let token = token_for(&folder);
    tracing::info!("Chat: a Code chat opened a page from this PC beside the chat");
    Ok(address(&token, rel))
}

/// **May `folder` be served** to a Code chat in `workspace` (`added` its
/// added folders, `bypass` its Mode), and why not. Pure but for the file
/// system.
pub fn place(folder: &Path, workspace: &Path, added: &[PathBuf], bypass: bool) -> Result<(), String> {
    use crate::agents::workspaces::norm;
    let at = norm(&resolved(folder));
    if within(&at, &norm(&resolved(workspace))) || added.iter().any(|a| within(&at, &norm(&resolved(a)))) {
        return Ok(());
    }
    if !bypass {
        return Err("Only a page in this chat's workspace or a folder it added (the + menu's Add folder) opens beside the chat; in Bypass permissions, one in any of your folders. Move or copy it there first.".into());
    }
    if let Some(why) = crate::agents::menu::refused(&resolved(folder), &crate::agents::menu::guard_for("")) {
        return Err(format!("Not opened: {why}"));
    }
    let home = std::env::var_os("USERPROFILE").map(|h| norm(&resolved(Path::new(&h)))).unwrap_or_default();
    if !home.is_empty() && at == home {
        return Err("That's your home folder itself: put the page in a folder of its own first.".into());
    }
    Ok(())
}

/// **What Yap answers for `uri`**: `None` when it isn't one of its
/// addresses; else the status, its type and the bytes. Pure but for the file
/// system and the folders served.
pub fn serve(uri: &str) -> Option<Served> {
    let token = host_token(uri)?;
    let Some(folder) = with_store(|s| s.folders.iter().find(|k| k.token == token).map(|k| PathBuf::from(&k.folder))) else {
        return Some(Served::page(404, ENDED));
    };
    let Ok(u) = reqwest::Url::parse(uri.trim()) else { return Some(Served::not_found()) };
    let mut parts: Vec<String> = Vec::new();
    for seg in u.path_segments().into_iter().flatten() {
        let seg = percent_encoding::percent_decode_str(seg).decode_utf8_lossy().to_string();
        if seg.is_empty() {
            continue;
        }
        // Hidden files and folders, and anything that tries to leave the folder.
        if seg.starts_with('.') || seg.contains(['\\', '/', ':']) {
            return Some(Served::not_found());
        }
        parts.push(seg);
    }
    let mut path = folder.clone();
    for p in &parts {
        path.push(p);
    }
    if path.is_dir() {
        path.push("index.html");
    }
    // As the file system resolves it: still inside the folder (a link out isn't).
    let Ok(real) = std::fs::canonicalize(&path) else { return Some(Served::not_found()) };
    if !real.starts_with(&folder) {
        return Some(Served::not_found());
    }
    let Ok(meta) = std::fs::metadata(&real) else { return Some(Served::not_found()) };
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return Some(Served::not_found());
    }
    match std::fs::read(&real) {
        Ok(bytes) => Some(Served { status: 200, mime: mime_of(&real), body: bytes }),
        Err(_) => Some(Served::not_found()),
    }
}

/// **The name an address of Yap's shows** (its file's: a folder's, its
/// index), for a chip — never the token. Pure.
pub fn shown_name(uri: &str) -> Option<String> {
    host_token(uri)?;
    let u = reqwest::Url::parse(uri.trim()).ok()?;
    let last = u.path_segments().and_then(|mut s| s.rfind(|p| !p.is_empty()).map(str::to_string));
    Some(last.map_or_else(|| "index.html".to_string(), |l| percent_encoding::percent_decode_str(&l).decode_utf8_lossy().to_string()))
}

/// What Yap answers for one of its addresses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Served {
    pub status: u16,
    pub mime: &'static str,
    pub body: Vec<u8>,
}

impl Served {
    fn page(status: u16, html: &str) -> Served {
        Served { status, mime: "text/html; charset=utf-8", body: html.as_bytes().to_vec() }
    }

    fn not_found() -> Served {
        Served { status: 404, mime: "text/plain; charset=utf-8", body: b"Not found".to_vec() }
    }

    /// Its status line's words.
    pub fn reason(&self) -> &'static str {
        if self.status == 200 { "OK" } else { "Not Found" }
    }

    /// Its headers, as WebView2 takes them (`\r\n` between).
    pub fn headers(&self) -> String {
        format!("Content-Type: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff", self.mime)
    }
}

// ---- the parts (pure) -----------------------------------------------------------------------

/// The token of `uri`'s host, when it's one of Yap's. Pure.
fn host_token(uri: &str) -> Option<String> {
    let u = reqwest::Url::parse(uri.trim()).ok()?;
    if u.scheme() != "https" || u.port().is_some() {
        return None;
    }
    let host = u.host_str()?.to_ascii_lowercase();
    let token = host.strip_suffix(HOST_END)?;
    (!token.is_empty() && token.chars().all(|c| c.is_ascii_hexdigit())).then(|| token.to_string())
}

/// The address of `rel` in the folder served under `token`. Pure.
fn address(token: &str, rel: &Path) -> String {
    let path: Vec<String> = rel
        .components()
        .filter_map(|c| match c {
            std::path::Component::Normal(s) => Some(percent_encoding::utf8_percent_encode(&s.to_string_lossy(), SEGMENT).to_string()),
            _ => None,
        })
        .collect();
    format!("https://{token}{HOST_END}/{}", path.join("/"))
}

/// What a path segment's characters are written as in an address.
const SEGMENT: &percent_encoding::AsciiSet = &percent_encoding::CONTROLS.add(b' ').add(b'"').add(b'#').add(b'%').add(b'<').add(b'>').add(b'?').add(b'`').add(b'{').add(b'}').add(b'/').add(b'\\');

/// The token `folder` is served under (kept: a new one the first time), now
/// opened again.
fn token_for(folder: &Path) -> String {
    let shown = folder.to_string_lossy().into_owned();
    let now = now_secs();
    with_store(|s| {
        let token = match s.folders.iter_mut().find(|k| k.folder == shown) {
            Some(k) => {
                k.opened = now;
                k.token.clone()
            }
            None => {
                let mut bytes = [0u8; 16];
                if getrandom::fill(&mut bytes).is_err() {
                    // Never a guessable one: the time and the folders' count at worst.
                    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0) ^ s.folders.len() as u128;
                    bytes.copy_from_slice(&n.to_le_bytes());
                }
                let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
                s.folders.push(Kept { token: token.clone(), folder: shown, opened: now });
                token
            }
        };
        s.folders = pruned(std::mem::take(&mut s.folders), now);
        save(s);
        token
    })
}

/// A `file:` address's path, or a full path as given. Pure.
pub(crate) fn path_of(given: &str) -> Option<PathBuf> {
    let g = given.trim().trim_matches(['"', '\'']);
    if g.get(..5).is_some_and(|s| s.eq_ignore_ascii_case("file:")) {
        return reqwest::Url::parse(g).ok().filter(|u| u.scheme() == "file").and_then(|u| u.to_file_path().ok());
    }
    crate::agents::workspaces::is_absolute(g).then(|| PathBuf::from(g))
}

/// A path's ending, lower case. Pure.
fn ending(path: &Path) -> String {
    path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}

/// A path as Windows resolves it (links followed), `\\?\` off; else as given.
pub(crate) fn resolved(path: &Path) -> String {
    let real = std::fs::canonicalize(path).map(|p| p.display().to_string()).unwrap_or_else(|_| path.display().to_string());
    match real.strip_prefix(r"\\?\UNC\") {
        Some(rest) => format!(r"\\{rest}"),
        None => real.strip_prefix(r"\\?\").unwrap_or(&real).to_string(),
    }
}

/// `inner` is `outer` or inside it (both normalised). Pure.
pub(crate) fn within(inner: &str, outer: &str) -> bool {
    !outer.is_empty() && (inner == outer || inner.strip_prefix(outer).is_some_and(|rest| rest.starts_with('\\') || rest.starts_with('/')))
}

/// A file's type, by its ending. Pure.
fn mime_of(path: &Path) -> &'static str {
    match ending(path).as_str() {
        "html" | "htm" => "text/html",
        "xhtml" => "application/xhtml+xml",
        "css" => "text/css",
        "js" | "mjs" | "cjs" => "text/javascript",
        "json" | "map" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "bmp" => "image/bmp",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" => "audio/ogg",
        "txt" | "md" | "csv" => "text/plain",
        "xml" => "application/xml",
        "wasm" => "application/wasm",
        "pdf" => "application/pdf",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh folder of this test's own under the temp folder.
    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("yap-page-files-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_code_chats_page_opens_with_its_folder_and_nothing_outside_it() {
        let ws = folder("ws");
        std::fs::create_dir_all(ws.join("preview").join("img")).unwrap();
        std::fs::write(ws.join("preview").join("index.html"), "<h1>Garden</h1>").unwrap();
        std::fs::write(ws.join("preview").join("img").join("bed one.png"), [0x89, b'P', b'N', b'G']).unwrap();
        std::fs::write(ws.join("secret.txt"), "not for pages").unwrap();
        std::fs::create_dir_all(ws.join("preview").join(".git")).unwrap();
        std::fs::write(ws.join("preview").join(".git").join("config"), "[core]").unwrap();
        std::fs::write(ws.join("preview").join(".env"), "KEY=x").unwrap();

        let page = ws.join("preview").join("index.html");
        let url = open(&page.to_string_lossy(), &ws, &[], false).unwrap();
        assert!(url.starts_with("https://") && url.ends_with(".files.yap.invalid/index.html"), "{url}");
        assert!(is_ours(&url));
        assert_eq!(shown_name(&url).as_deref(), Some("index.html"));
        assert_eq!(crate::web::short_url(&url), "index.html");
        // Its file: address opens the same folder (the same token).
        let again = open(reqwest::Url::from_file_path(&page).unwrap().as_str(), &ws, &[], false).unwrap();
        assert_eq!(again, url);

        let base = url.trim_end_matches("index.html");
        let got = serve(&url).unwrap();
        assert_eq!((got.status, got.mime, got.body.as_slice()), (200, "text/html", b"<h1>Garden</h1>".as_slice()));
        // Its pictures, a name with a space as an address writes it.
        let pic = serve(&format!("{base}img/bed%20one.png")).unwrap();
        assert_eq!((pic.status, pic.mime), (200, "image/png"));
        // The folder's own address: its index.
        assert_eq!(serve(base).unwrap().status, 200);
        // Never above the folder, never a hidden file, never a missing one.
        for bad in ["../secret.txt", "%2e%2e/secret.txt", "..%2Fsecret.txt", ".git/config", ".env", "img/%2e%2e/%2e%2e/secret.txt", "nothing.html"] {
            assert_eq!(serve(&format!("{base}{bad}")).unwrap().status, 404, "{bad}");
        }
        // Another token: a preview from before Yap restarted.
        let ended = serve("https://0123456789abcdef0123456789abcdef.files.yap.invalid/index.html").unwrap();
        assert_eq!((ended.status, ended.body.as_slice()), (404, ENDED.as_bytes()));
        // Not Yap's: the web as it is.
        for other in ["https://example.com/index.html", "http://abc.files.yap.invalid/", "https://abc.files.yap.invalid:8443/", "https://xyz!.files.yap.invalid/"] {
            assert!(serve(other).is_none(), "{other}");
        }
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn only_a_folder_the_chat_may_use_and_only_a_page() {
        let ws = folder("ws2");
        let added = folder("added2");
        let elsewhere = folder("elsewhere2");
        for d in [&ws, &added, &elsewhere] {
            std::fs::write(d.join("page.html"), "<p>x</p>").unwrap();
        }
        std::fs::write(ws.join("notes.txt"), "x").unwrap();
        let at = |d: &Path| d.join("page.html").to_string_lossy().into_owned();
        assert!(open(&at(&ws), &ws, &[], false).is_ok());
        assert!(open(&at(&added), &ws, std::slice::from_ref(&added), false).is_ok());
        let e = open(&at(&elsewhere), &ws, &[], false).unwrap_err();
        assert!(e.contains("workspace or a folder it added"), "{e}");
        // Bypass permissions: any of the person's folders.
        assert!(open(&at(&elsewhere), &ws, &[], true).is_ok());
        // Never a file that isn't a page, a missing one or a relative path.
        assert!(open(&ws.join("notes.txt").to_string_lossy(), &ws, &[], true).unwrap_err().contains("Only an HTML file"));
        assert!(open(&ws.join("gone.html").to_string_lossy(), &ws, &[], true).unwrap_err().contains("isn't there"));
        assert!(open("page.html", &ws, &[], true).unwrap_err().contains("full path"));
        assert!(names_a_page(&at(&ws)) && names_a_page("file:///C:/x/y.HTM") && !names_a_page("https://example.com/a.html") && !names_a_page("C:\\x\\y.png"));
        for d in [&ws, &added, &elsewhere] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    #[test]
    fn never_windows_own_folders_yaps_data_or_a_whole_drive_even_in_bypass() {
        let ws = folder("ws3");
        let windows = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        let e = place(Path::new(&windows), &ws, &[], true).unwrap_err();
        assert!(e.contains("Windows' own folders"), "{e}");
        let drive = format!("{}\\", &windows[..2]);
        assert!(place(Path::new(&drive), &ws, &[], true).unwrap_err().contains("whole drive"));
        // The home folder itself (here it also holds Yap's data, which says so first).
        if let Some(home) = std::env::var_os("USERPROFILE") {
            let e = place(Path::new(&home), &ws, &[], true).unwrap_err();
            assert!(e.contains("home folder itself") || e.contains("Yap's own data"), "{e}");
        }
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn folders_are_kept_a_month_the_hundred_most_recent() {
        let day = 86_400;
        let now = 100 * day;
        let k = |t: &str, opened: u64| Kept { token: t.into(), folder: format!("C:\\p\\{t}"), opened };
        // A month unopened goes; the rest, newest first.
        let kept = pruned(vec![k("a", now - 31 * day), k("b", now - day), k("c", now)], now);
        assert_eq!(kept.iter().map(|x| x.token.as_str()).collect::<Vec<_>>(), ["c", "b"]);
        // At most a hundred.
        let many: Vec<Kept> = (0..150).map(|i| k(&format!("t{i}"), now - i)).collect();
        let kept = pruned(many, now);
        assert_eq!(kept.len(), KEEP_MOST);
        assert_eq!(kept[0].token, "t0");
        // A folder opened again keeps its token (its address still works).
        let ws = folder("ws4");
        std::fs::write(ws.join("p.html"), "x").unwrap();
        let first = open(&ws.join("p.html").to_string_lossy(), &ws, &[], false).unwrap();
        let again = open(&ws.join("p.html").to_string_lossy(), &ws, &[], false).unwrap();
        assert_eq!(first, again);
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn types_by_ending() {
        for (name, mime) in [("a.css", "text/css"), ("a.MJS", "text/javascript"), ("a.svg", "image/svg+xml"), ("a.woff2", "font/woff2"), ("a.bin", "application/octet-stream")] {
            assert_eq!(mime_of(Path::new(name)), mime, "{name}");
        }
        let s = Served { status: 200, mime: "text/css", body: vec![] };
        assert_eq!(s.headers(), "Content-Type: text/css\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff");
    }
}
