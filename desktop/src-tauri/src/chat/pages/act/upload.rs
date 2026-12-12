//! **`browser_upload {ref, paths}`** (12 Dec 2026, a Code chat's Claude
//! setting up a Discord server for the maintainer: the server's icon needed a
//! file picker, and no browser tool could give a page a file): files from
//! this PC given to a page's file field, as a person picks them in the file
//! picker — the page hears its `input` and `change` as it would then.
//!
//! - **Which field** ([`script::file_input`]): the ref itself when it's an
//!   `<input type=file>`, its label's, the one inside it, or the one beside it
//!   (the nearest of its three nearest ancestors holding exactly one — a
//!   page's own "Upload" button over a hidden field). None there: Yap clicks
//!   the ref with **the file picker held** (DevTools'
//!   `Page.setInterceptFileChooserDialog`, on only for that click, so the
//!   person's own clicks open Windows' picker as ever) and gives the files to
//!   the field the page opened it for (`Page.fileChooserOpened`, heard in
//!   `view.rs` and kept here: [`chooser_opened`]) — a field a page makes on
//!   the fly as it's clicked.
//! - **Which files** ([`checked`]): a full path (or a `file:` address) to a
//!   file that's there; from a Code chat's workspace or a folder it added, a
//!   file the person named in their words this turn (its name or its path),
//!   or — in Bypass permissions — any of theirs. **Never**, whatever is said
//!   ([`Never`]): Windows' own folders, Yap's data, AppData (where apps keep
//!   their data and sign-ins: a browser's saved passwords, its cookies; its
//!   Temp folder aside, where an agent leaves what it made), anything hidden (a
//!   part of its path starting with a dot below where it may come from:
//!   `.ssh`, `.env`, `.git`), or a file named as a key or a password store
//!   (`.pem`, `.key`, `.pfx`, `.kdbx`, `id_rsa`, "credentials", "secret",
//!   "password", "token").
//! - **Asked first** outside Bypass permissions, every time: an upload sends
//!   the person's files to the site (`confirm.rs`, act "upload": "Yap wants
//!   to upload ‘icon.png’ from E:\Art to discord.com").
//!
//! **Privacy**: the log has counts and outcomes, never a path, a name or a page.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use serde_json::{json, Value};

use super::super::{backend, failed, files, on_search_page, ref_of, tab_for};
use super::{acting, after_on, before, confirm, element, not_done, real_click, refusal, rules, to_front, unreachable, Mods, NOTE};

/// How long a click's file picker is waited for.
const CHOOSER_WAIT: Duration = Duration::from_secs(3);
/// The file name parts that say a file holds a key, a password or a token.
const SECRET_WORDS: &[&str] = &["credential", "credentials", "secret", "secrets", "password", "passwords", "passwd", "token", "apikey", "privatekey"];
/// The endings of keys, certificates with their keys and password stores.
const SECRET_ENDINGS: &[&str] = &["pem", "key", "pfx", "p12", "ppk", "kdbx", "kdb", "keystore", "jks", "agilekeychain", "opvault"];
/// SSH keys' names.
const SSH_KEYS: &[&str] = &["id_rsa", "id_dsa", "id_ecdsa", "id_ed25519"];

/// File pickers a page opened while Yap held them, by page: the field's
/// node (DevTools' backend node id).
static CHOOSERS: Mutex<Vec<(String, u64)>> = Mutex::new(Vec::new());

/// **DevTools says page `key` opened a file picker Yap held** (its event's
/// parameters as JSON; `view.rs` `watch_devtools`, on the window's thread):
/// kept for [`run`], the latest per page.
pub fn chooser_opened(key: &str, params: &str) {
    let Some(node) = serde_json::from_str::<Value>(params).ok().and_then(|v| v["backendNodeId"].as_u64()) else { return };
    let mut c = CHOOSERS.lock().unwrap_or_else(|e| e.into_inner());
    c.retain(|(k, _)| k != key);
    c.push((key.to_string(), node));
}

/// The file picker page `key` opened, taken (none: `None`).
fn take_chooser(key: &str) -> Option<u64> {
    let mut c = CHOOSERS.lock().unwrap_or_else(|e| e.into_inner());
    let at = c.iter().position(|(k, _)| k == key)?;
    Some(c.remove(at).1)
}

/// **The files a call names**: `paths` (a list, or one path in a string), or
/// `path`, as models write them; empty ones left out. Pure.
pub fn paths_of(args: &Value) -> Vec<String> {
    let one = |v: &Value| v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    match &args["paths"] {
        Value::Array(a) => a.iter().filter_map(one).collect(),
        v @ Value::String(_) => one(v).into_iter().collect(),
        _ => one(&args["path"]).or_else(|| one(&args["file"])).into_iter().collect(),
    }
}

/// A file's name as the person reads it. Pure.
fn name_of(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string())
}

/// **A file named as a key, a certificate's key or a password store**
/// (`name`: its file name). Pure.
pub fn secret_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    let ending = Path::new(&lower).extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
    if SECRET_ENDINGS.contains(&ending.as_str()) {
        return true;
    }
    if SSH_KEYS.iter().any(|k| lower == *k || lower.starts_with(&format!("{k}."))) {
        return true;
    }
    let stem = Path::new(&lower).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    stem.split(|c: char| !c.is_alphanumeric()).any(|w| SECRET_WORDS.contains(&w)) || stem.starts_with("client_secret")
}

/// **Did the person name this file** in their words (`said`): its path, or
/// its name (three characters or more). Pure.
pub fn named(said: &str, real: &Path) -> bool {
    let said = said.to_lowercase().replace('/', "\\");
    let name = name_of(real).to_lowercase();
    let path = real.display().to_string().to_lowercase();
    (name.chars().count() >= 3 && said.contains(&name)) || said.contains(&path)
}

/// **Where a file never comes from** (normalised paths): Windows' own
/// folders, Yap's data, AppData — but its Temp folder.
pub struct Never {
    pub system: Vec<String>,
    pub data: String,
    pub app_data: String,
    pub temp: String,
}

impl Never {
    /// This PC's.
    pub fn here() -> Never {
        use crate::agents::workspaces::norm;
        let guard = crate::agents::menu::guard_for("");
        let app_data = std::env::var_os("USERPROFILE").map(|h| norm(&files::resolved(&Path::new(&h).join("AppData")))).unwrap_or_default();
        Never { system: guard.system, data: guard.data, app_data, temp: norm(&files::resolved(&std::env::temp_dir())) }
    }
}

/// **May `given` go to a page**, and its real path (links followed) — or why
/// not, for the model. `workspace` and `added`: a Code chat's own (where its
/// files may come from), `bypass` its Mode, `said` the person's words this
/// turn. Pure but for the file system.
pub fn checked(given: &str, workspace: Option<&Path>, added: &[PathBuf], bypass: bool, said: &str) -> Result<PathBuf, String> {
    checked_with(given, workspace, added, bypass, said, &Never::here())
}

/// [`checked`] with `never` where files never come from.
pub fn checked_with(given: &str, workspace: Option<&Path>, added: &[PathBuf], bypass: bool, said: &str, never: &Never) -> Result<PathBuf, String> {
    use crate::agents::workspaces::norm;
    let Some(path) = files::path_of(given) else {
        return Err(format!("‘{}’ isn't a full path: give each file's full path (C:\\…).", rules::clip(given, 80)));
    };
    let meta = std::fs::metadata(&path).map_err(|_| format!("{} isn't there.", path.display()))?;
    if meta.is_dir() {
        return Err(format!("{} is a folder: give the files in it.", path.display()));
    }
    let real = PathBuf::from(files::resolved(&path));
    let name = name_of(&real);
    let at = norm(&real.display().to_string());
    if never.system.iter().any(|s| files::within(&at, s)) {
        return Err(format!("{name} is in one of Windows' own folders: Yap never uploads from there."));
    }
    if files::within(&at, &never.data) {
        return Err(format!("{name} is in Yap's own data: Yap never uploads from there."));
    }
    if files::within(&at, &never.app_data) && !files::within(&at, &never.temp) {
        return Err(format!("{name} is in AppData, where apps keep their data and sign-ins: Yap never uploads from there. A file you made yourself: copy it into the workspace first."));
    }
    // Where it may come from: the chat's workspace, a folder it added.
    let roots: Vec<String> = workspace.into_iter().map(Path::to_path_buf).chain(added.iter().cloned()).map(|r| files::resolved(&r)).collect();
    let root = roots.iter().find(|r| files::within(&at, &norm(r)));
    // Hidden: a part of its path starting with a dot below that (the whole path when it's from elsewhere).
    let skip = root.map(|r| Path::new(r).components().count()).unwrap_or(0);
    if real.components().skip(skip).any(|c| c.as_os_str().to_string_lossy().starts_with('.')) {
        return Err(format!("{name} is hidden (in a folder or with a name starting with a dot): Yap never uploads hidden files."));
    }
    if secret_name(&name) {
        return Err(format!("{name} looks like a key, a token or a password store: Yap never uploads those. The user can upload it themselves in the panel beside the chat."));
    }
    if root.is_some() || named(said, &real) || bypass {
        return Ok(real);
    }
    Err(match workspace {
        Some(_) => format!("{name} isn't in this chat's workspace or a folder it added, and the user didn't name it: only those go to a page (in Bypass permissions, any of their files). Ask them, or copy it into the workspace first."),
        None => format!("The user didn't name {name}: only a file they named (its name or path in their words) goes to a page, or in Bypass permissions any of theirs."),
    })
}

/// **Run `browser_upload`** in this turn: the files checked, the person's
/// OK (outside Bypass), the field found or the page's own picker held, the
/// files given, and the page after.
pub async fn run(turn: &mut crate::web::Turn, args: &Value, ctx: &super::super::Ctx<'_>) -> Value {
    let live = ctx.live;
    let given = paths_of(args);
    if given.is_empty() {
        return failed("paths is required: each file's full path on this PC.".into(), "Couldn't upload: no file given".into());
    }
    let mut t = match tab_for(turn, args, "upload").await {
        Ok(t) => t,
        Err(e) => return e,
    };
    if let Some(r) = on_search_page(&t, "upload") {
        return r;
    }
    let bypass = live.is_some_and(|l| l.sink.unattended());
    let added = ctx.conversation.map(crate::agents::menu::folders_for_run).unwrap_or_default();
    let mut real = Vec::new();
    for g in &given {
        match checked(g, ctx.workspace, &added, bypass, turn.said()) {
            Ok(p) => real.push(p),
            Err(e) => {
                tracing::info!(files = given.len(), "Chat: an upload to a page refused (a file it may not send)");
                return failed(e, "Didn't upload: a file Yap may not send".into());
            }
        }
    }
    if let Err(e) = to_front(&mut t, live).await {
        return e;
    }
    let (_, el) = match element(&t, ref_of(&args["ref"]), "upload to").await {
        Ok(x) => x,
        Err(e) => return e,
    };
    let label = rules::name_of(&el);
    let shown_label = if label.trim().is_empty() { "the file field".to_string() } else { format!("‘{label}’") };
    // (A page from this PC, `files.rs`: by its file's name, never its address's token.)
    let site = match files::is_ours(&t.url).then(|| files::shown_name(&t.url)).flatten() {
        Some(page) => format!("{page}, a page on this PC"),
        None => crate::web::site_of(&t.url),
    };
    if let Some(r) = unreachable(&el, &super::label_of(&el), "upload to") {
        return r;
    }
    // The file field, before anything is asked (one that can't take them: said, no card).
    let field = match backend::act(&t.key, "fileInput", &json!({ "ref": el.r, "role": el.role, "name": el.name })).await {
        Ok(v) => v,
        Err(e) => return failed(e.clone(), format!("Couldn't upload to {shown_label}: {}", crate::web::short(&e))),
    };
    if let Some(r) = not_done(&field, &label, "upload to") {
        return r;
    }
    let input = field["input"].as_u64().unwrap_or(0) as u32;
    if input > 0 && field["disabled"] == true {
        return failed(format!("{shown_label}'s file field is disabled on the page."), format!("Couldn't upload to {shown_label}: it's disabled"));
    }
    if input > 0 && real.len() > 1 && field["multiple"] != true {
        return failed(format!("{shown_label} takes one file: give one."), format!("Couldn't upload to {shown_label}: it takes one file"));
    }
    let names = real.iter().map(|p| name_of(p)).collect::<Vec<_>>().join(", ");
    let folder = real.first().and_then(|p| p.parent()).map(|p| p.display().to_string()).unwrap_or_default();
    acting(live, &t.key);
    // Asked first, every time (in Bypass permissions nothing asks).
    let answer = confirm::ask(live, confirm::Ask { act: "upload", label: &names, site: &site, does: "upload", text: &folder, key: &t.key, agent: None }).await;
    if let Some(r) = refusal(answer, &format!("uploading {names} to {site}"), &format!("upload {names}")) {
        return r;
    }
    let busy = backend::busy(&t.key).await;
    let was = before(&t).await;
    let files: Vec<String> = real.iter().map(|p| p.display().to_string()).collect();
    let done = if input > 0 {
        backend::set_files(&t.key, input, &files).await
    } else {
        by_picker(&t, &el, &files).await
    };
    drop(busy);
    if let Err(e) = done {
        tracing::info!(files = files.len(), picker = input == 0, "Chat: an upload to a page didn't happen");
        return failed(format!("{shown_label}: {e}"), format!("Couldn't upload to {shown_label}: {}", crate::web::short(&e)));
    }
    tracing::info!(files = files.len(), picker = input == 0, asked = !bypass, "Chat: files uploaded to a page beside the chat");
    let mut data = after_on(turn, &t, &was, el.r).await;
    data["uploaded"] = json!(real.iter().map(|p| name_of(p)).collect::<Vec<_>>());
    if let Some(a) = field["accept"].as_str().filter(|a| !a.is_empty()) {
        data["accepts"] = json!(a);
    }
    if !bypass {
        data["asked"] = json!(true);
        data["allowed"] = json!(true);
    }
    json!({ "success": true, "data": data, "note": NOTE, "displayText": format!("Uploaded {names} to {shown_label} on {site}") })
}

/// **The files through the page's own file picker**: `el` clicked as a
/// person clicks it, with the picker held for Yap (Windows' never opens);
/// the field the page opened it for given the files, or why not.
async fn by_picker(t: &crate::chat::pages::view::OpenTab, el: &rules::Element, files: &[String]) -> Result<(), String> {
    const NONE: &str = "it isn't a file field and opened no file picker when clicked. Find the page's file field (browser_find \"file\") or the button that opens one, and give that ref";
    if !backend::real_input() {
        return Err(NONE.into());
    }
    backend::hold_choosers(&t.key, true).await?;
    take_chooser(&t.key);
    let clicked = real_click(t, el, None, 1, Mods::default()).await;
    let mut node = None;
    if clicked.as_ref().is_some_and(|c| c["r"] == "ok") {
        let until = std::time::Instant::now() + CHOOSER_WAIT;
        while node.is_none() && std::time::Instant::now() < until {
            backend::pause(Duration::from_millis(100)).await;
            node = take_chooser(&t.key);
        }
    }
    let _ = backend::hold_choosers(&t.key, false).await;
    match (clicked, node) {
        (_, Some(n)) => backend::set_chooser_files(&t.key, n, files).await,
        (Some(c), None) if c["r"] != "ok" => Err("the page changed: read it again".into()),
        _ => Err(NONE.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::agents::workspaces::norm;

    /// A fresh folder under the system's temp folder.
    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("yap-upload-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_paths_come_as_models_write_them() {
        assert_eq!(paths_of(&json!({ "paths": ["C:\\a.png", " ", "D:\\b.jpg"] })), ["C:\\a.png", "D:\\b.jpg"]);
        assert_eq!(paths_of(&json!({ "paths": "C:\\a.png" })), ["C:\\a.png"]);
        assert_eq!(paths_of(&json!({ "path": "C:\\a.png" })), ["C:\\a.png"]);
        assert!(paths_of(&json!({})).is_empty());
    }

    #[test]
    fn keys_tokens_and_password_stores_are_known_by_their_names() {
        for n in ["server.pem", "site.KEY", "me.pfx", "vault.kdbx", "id_rsa", "id_ed25519.pub", "credentials.json", "client_secret_123.json", "discord-token.txt", "passwords.csv", "my_secret.txt"] {
            assert!(secret_name(n), "{n}");
        }
        for n in ["icon.png", "design-tokens.json", "keyboard.jpg", "monkey.gif", "Loot Jingle banner.png", "report.pdf"] {
            assert!(!secret_name(n), "{n}");
        }
    }

    /// Where files never come from in a test: this PC's Windows folders, the rest made up under `root`.
    fn never_under(root: &Path) -> Never {
        let n = |p: PathBuf| norm(&files::resolved(&p));
        Never { system: Never::here().system, data: n(root.join("yap-data")), app_data: n(root.join("AppData")), temp: n(root.join("AppData").join("Local").join("Temp")) }
    }

    #[test]
    fn a_file_comes_from_the_workspace_an_added_folder_the_persons_words_or_anywhere_in_bypass() {
        let ws = folder("ws");
        let added = folder("added");
        let elsewhere = folder("elsewhere");
        for d in [&ws, &added, &elsewhere] {
            std::fs::write(d.join("icon.png"), b"png").unwrap();
        }
        let p = |d: &Path| d.join("icon.png").display().to_string();
        let never = never_under(&folder("nowhere"));
        let checked = |g: &str, w: Option<&Path>, a: &[PathBuf], b: bool, s: &str| checked_with(g, w, a, b, s, &never);
        assert!(checked(&p(&ws), Some(&ws), &[], false, "").is_ok());
        assert!(checked(&p(&added), Some(&ws), std::slice::from_ref(&added), false, "").is_ok());
        let e = checked(&p(&elsewhere), Some(&ws), &[], false, "set the server icon").unwrap_err();
        assert!(e.contains("isn't in this chat's workspace"), "{e}");
        // Named by the person (its name, or its path), or Bypass permissions.
        assert!(checked(&p(&elsewhere), Some(&ws), &[], false, "use ICON.png as the server icon").is_ok());
        assert!(checked(&p(&elsewhere), Some(&ws), &[], true, "").is_ok());
        // A plain chat: named, or Bypass.
        let e = checked(&p(&elsewhere), None, &[], false, "upload my icon").unwrap_err();
        assert!(e.contains("didn't name"), "{e}");
        assert!(checked(&format!("file:///{}", p(&elsewhere).replace('\\', "/")), None, &[], false, &format!("upload {}", p(&elsewhere))).is_ok());
        // Not a full path, not there, a folder.
        assert!(checked("icon.png", Some(&ws), &[], true, "").unwrap_err().contains("full path"));
        assert!(checked(&ws.join("gone.png").display().to_string(), Some(&ws), &[], true, "").unwrap_err().contains("isn't there"));
        assert!(checked(&ws.display().to_string(), Some(&ws), &[], true, "").unwrap_err().contains("is a folder"));
        for d in [&ws, &added, &elsewhere] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    #[test]
    fn never_hidden_files_keys_apps_data_yaps_or_windows_own_even_in_bypass() {
        let ws = folder("never");
        std::fs::create_dir_all(ws.join(".ssh")).unwrap();
        std::fs::write(ws.join(".ssh").join("notes.txt"), b"x").unwrap();
        std::fs::write(ws.join(".env"), b"x").unwrap();
        std::fs::write(ws.join("bot-token.txt"), b"x").unwrap();
        let never = never_under(&ws);
        let checked = |g: &str, w: Option<&Path>, a: &[PathBuf], b: bool, s: &str| checked_with(g, w, a, b, s, &never);
        for f in [ws.join(".ssh").join("notes.txt"), ws.join(".env")] {
            let e = checked(&f.display().to_string(), Some(&ws), &[], true, "upload it").unwrap_err();
            assert!(e.contains("hidden"), "{e}");
        }
        let e = checked(&ws.join("bot-token.txt").display().to_string(), Some(&ws), &[], true, "upload bot-token.txt").unwrap_err();
        assert!(e.contains("never uploads those"), "{e}");
        // Windows' own folders, Yap's data and AppData (but its Temp), whatever the Mode or the words.
        if let Some(win) = std::env::var_os("SystemRoot") {
            let f = Path::new(&win).join("win.ini");
            if f.is_file() {
                assert!(checked(&f.display().to_string(), None, &[], true, "upload win.ini").unwrap_err().contains("Windows' own"));
            }
        }
        for (d, why) in [(ws.join("yap-data").join("chat-files"), Some("Yap's own data")), (ws.join("AppData").join("Roaming").join("Browser"), Some("AppData")), (ws.join("AppData").join("Local").join("Temp").join("made"), None)] {
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("picture.png"), b"x").unwrap();
            let r = checked(&d.join("picture.png").display().to_string(), None, &[], true, "upload picture.png");
            match why {
                Some(w) => assert!(r.as_ref().unwrap_err().contains(w), "{r:?}"),
                None => assert!(r.is_ok(), "{r:?}"),
            }
        }
        // A workspace in a dotted folder (a worktree under .claude) still gives its files.
        let dotted = ws.join(".claude").join("worktrees").join("w1");
        std::fs::create_dir_all(&dotted).unwrap();
        std::fs::write(dotted.join("icon.png"), b"x").unwrap();
        assert!(checked(&dotted.join("icon.png").display().to_string(), Some(&dotted), &[], false, "").is_ok());
        let _ = std::fs::remove_dir_all(&ws);
    }
}
