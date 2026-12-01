//! **The apps the person allowed** (`request_access`), per conversation,
//! and how far each may be used ([`Tier`]): in memory only — never saved,
//! gone when Yap quits, and after an hour with no computer use in that
//! chat ([`IDLE`]).
//!
//! An app is a Start-menu entry (`apps.rs`' index); its windows are told
//! apart by what the entry says it runs ([`Granted::owns`]): its exe (the
//! shortcut's target, or the `--processStart` app a Squirrel launcher
//! starts), its AppUserModelID or a packaged app's family, for File
//! Explorer the desktop and the taskbar too, and any exe in the app's own
//! install folder ([`install_folder`]) that isn't another app's — a game
//! whose shortcut runs its launcher (`Game Launcher.exe`) draws its window
//! from another exe in a folder of that one (`_retail_\Game.exe`).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::frame::Frame;
use super::windows::{Win, SHELL_CLASSES};
use crate::apps::index::App;

/// How long a chat's allowed apps last without any computer use.
pub const IDLE: Duration = Duration::from_secs(60 * 60);

/// **How far an app may be used** (the desktop contract's tiers, fixed when
/// it's allowed): a browser is seen but never clicked or typed in (web
/// pages go through Yap's own browser beside the chat); a terminal or an
/// IDE takes a left click and a scroll, never typing; anything else, all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
    Read,
    Click,
    #[default]
    Full,
}

impl Tier {
    pub fn as_str(self) -> &'static str {
        match self {
            Tier::Read => "read",
            Tier::Click => "click",
            Tier::Full => "full",
        }
    }
}

/// IDEs by exe name (lower case, no ".exe"): the VS Code family, Visual
/// Studio, JetBrains', and the editors built for code.
const IDE_EXES: &[&str] = &[
    "code", "code - insiders", "code - oss", "vscodium", "codium", "cursor", "windsurf", "positron", "kiro", "trae", "zed", "devenv", "idea64", "idea", "pycharm64", "pycharm", "webstorm64", "clion64",
    "rider64", "goland64", "rustrover64", "phpstorm64", "rubymine64", "datagrip64", "dataspell64", "fleet", "studio64", "eclipse", "netbeans64", "sublime_text", "android studio",
];

/// Terminals and shells by exe name (lower case, no ".exe").
const TERMINAL_EXES: &[&str] = &[
    "windowsterminal", "wt", "openconsole", "conhost", "cmd", "powershell", "pwsh", "wezterm-gui", "wezterm", "alacritty", "mintty", "git-bash", "tabby", "hyper", "conemu", "conemu64", "cmder", "putty", "kitty",
    "mobaxterm", "warp", "rio", "ghostty", "wsl", "bash",
];

/// Words in a Start-menu name that say what an entry without a known exe is.
const TERMINAL_NAMES: &[&str] = &["terminal", "command prompt", "powershell", "git bash", "git cmd", "developer command prompt", "developer powershell", "wsl", "ubuntu"];
const IDE_NAMES: &[&str] = &["visual studio", "intellij", "pycharm", "webstorm", "clion", "rider", "goland", "rustrover", "phpstorm", "android studio", "cursor", "windsurf"];
const BROWSER_NAMES: &[&str] = &["chrome", "edge", "firefox", "brave", "opera", "vivaldi", "librewolf", "waterfox", "floorp", "chromium", "thorium", "nightly private browsing", "zen browser"];

/// **An app's tier** from its exe names (`stems`, lower case) and its
/// Start-menu name's words ("Microsoft Edge" is a browser, "Knowledge Base"
/// isn't). Pure.
pub fn tier_of(stems: &[String], name: &str) -> Tier {
    let words: Vec<String> = name.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect();
    let n = format!(" {} ", words.join(" "));
    let has = |list: &[&str]| list.iter().any(|w| n.contains(&format!(" {w} ")));
    if stems.iter().any(|s| crate::pasting::app_kind::is_browser(s)) || has(BROWSER_NAMES) {
        Tier::Read
    } else if stems.iter().any(|s| TERMINAL_EXES.contains(&s.as_str()) || IDE_EXES.contains(&s.as_str())) || has(TERMINAL_NAMES) || has(IDE_NAMES) {
        Tier::Click
    } else {
        Tier::Full
    }
}

/// **One app allowed**, and how its windows are told apart.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Granted {
    /// As the Start menu names it.
    pub name: String,
    /// Its id in Yap's app index (an AppUserModelID, or a path).
    pub id: String,
    pub tier: Tier,
    #[serde(skip)]
    exes: Vec<String>,
    #[serde(skip)]
    stems: Vec<String>,
    /// Its AppUserModelID, lower case ("" when it has none).
    #[serde(skip)]
    aumid: String,
    /// File Explorer: the desktop and the taskbar are its too.
    #[serde(skip)]
    explorer: bool,
    /// Its own install folders ([`install_folder`]: lower case, each ending
    /// in `\`), only as [`Granted::among`] reads them: its shortcut target's,
    /// and the one Windows' installed apps give under its name.
    #[serde(skip)]
    folders: Vec<String>,
    /// What other Start-menu apps have in those folders, never this one's:
    /// their exes, their own folders deeper in, their AppUserModelIDs.
    #[serde(skip)]
    theirs: Theirs,
}

/// Other apps' exes, folders and AppUserModelIDs inside an app's folders.
#[derive(Debug, Clone, Default, PartialEq)]
struct Theirs {
    exes: Vec<String>,
    folders: Vec<String>,
    aumids: Vec<String>,
}

/// Folders that hold many apps by what they are, never one app's own (the
/// last folder in a path).
const SHARED_FOLDERS: &[&str] = &[
    "program files", "program files (x86)", "program files (arm)", "programdata", "programs", "users", "appdata", "local", "locallow", "roaming", "desktop", "downloads", "documents", "public",
];

/// Folders whose every folder is shared, wherever they are in a path:
/// packaged apps' (matched by their AppUserModelID instead), vendors'
/// shared parts, and the temporary ones.
const SHARED_ANYWHERE: &[&str] = &["windowsapps", "common files", "temp", "tmp"];

/// **One app's own install folder**, from a folder's path: lower case,
/// ending in `\`; `None` for a folder many apps share — a drive's root or a
/// folder right in it (`C:\Tools`, `D:\Games`), anything in the Windows
/// folder (System32 too), `WindowsApps`, `Common Files` or a temporary
/// folder, a folder that holds programs by what it is (`Program Files`
/// itself, `AppData\Local\Programs`, `Downloads`…), a person's profile
/// folder and the folders right in it. Pure.
pub fn install_folder(dir: &str) -> Option<String> {
    let p = dir.trim().trim_matches('"').replace('/', "\\").to_lowercase();
    let p = p.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(p);
    let p = p.strip_prefix(r"unc\").map(|rest| format!(r"\\{rest}")).unwrap_or(p);
    // The root: a drive ("c:") or a share ("\\server\share").
    let (root, rest) = if let Some(unc) = p.strip_prefix(r"\\") {
        let mut it = unc.splitn(3, '\\');
        let (server, share) = (it.next().unwrap_or(""), it.next().unwrap_or(""));
        if server.is_empty() || share.is_empty() {
            return None;
        }
        (format!(r"\\{server}\{share}"), it.next().unwrap_or("").to_string())
    } else {
        let b = p.as_bytes();
        if b.len() < 3 || !b[0].is_ascii_alphabetic() || b[1] != b':' || b[2] != b'\\' {
            return None;
        }
        (p[..2].to_string(), p[2..].to_string())
    };
    let parts: Vec<&str> = rest.split('\\').filter(|s| !s.is_empty()).collect();
    let last = *parts.last()?;
    if parts.len() < 2 || parts.iter().any(|s| s.trim_matches('.').is_empty()) {
        return None;
    }
    if matches!(parts[0], "windows" | "winnt") || parts.iter().any(|s| SHARED_ANYWHERE.contains(s)) || SHARED_FOLDERS.contains(&last) {
        return None;
    }
    if parts[0] == "users" && parts.len() < 4 {
        return None;
    }
    Some(format!(r"{root}\{}\", parts.join("\\")))
}

/// The install folder of the folder an exe is in ([`install_folder`]). Pure.
fn folder_of(exe: &str) -> Option<String> {
    let p = exe.trim().trim_matches('"').replace('/', "\\");
    install_folder(p.rsplit_once('\\')?.0)
}

/// **Install folders by app name**, from Windows' installed apps (each
/// one's name and the folder it went in): where a Start-menu entry that's
/// only a store's link (`steam://rungameid/…`) put its game. A name given
/// two different folders isn't kept: never a guess. Pure once read.
#[derive(Debug, Clone, Default)]
pub struct Installs(HashMap<String, String>);

/// A name as installs are looked up by: lower case, spaces as one.
fn name_key(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

impl Installs {
    /// From `(name, folder)` pairs; a folder many apps share is left out.
    pub fn of<N: AsRef<str>, F: AsRef<str>>(list: impl IntoIterator<Item = (N, F)>) -> Installs {
        let mut by: HashMap<String, Option<String>> = HashMap::new();
        for (name, dir) in list {
            let (key, Some(folder)) = (name_key(name.as_ref()), install_folder(dir.as_ref())) else { continue };
            if key.is_empty() {
                continue;
            }
            by.entry(key).and_modify(|f| if f.as_deref() != Some(folder.as_str()) { *f = None }).or_insert(Some(folder));
        }
        Installs(by.into_iter().filter_map(|(k, f)| Some((k, f?))).collect())
    }

    fn folder(&self, name: &str) -> Option<&str> {
        self.0.get(&name_key(name)).map(String::as_str)
    }

    /// **This PC's** (the Uninstall keys, read only: tens of milliseconds;
    /// blocking). None in a test run on the stand-in desktop.
    pub fn on_this_pc() -> Installs {
        #[cfg(test)]
        {
            Installs::default()
        }
        #[cfg(not(test))]
        {
            if crate::shell::e2e::active() && !crate::shell::realtest::lab_screen() {
                return Installs::default();
            }
            Installs::of(crate::agents::editors::installs().into_iter().filter_map(|i| Some((i.name, i.location?.to_string_lossy().into_owned()))))
        }
    }
}

/// The exe a Squirrel launcher starts (`Update.exe --processStart
/// "Discord.exe"`), lower case without ".exe". Pure.
fn process_start(args: &str) -> Option<String> {
    let mut it = args.split_whitespace();
    while let Some(a) = it.next() {
        if a.eq_ignore_ascii_case("--processStart") {
            let exe = it.next()?.trim_matches('"');
            return Some(crate::pasting::app_kind::exe_stem(exe)).filter(|s| !s.is_empty());
        }
    }
    None
}

impl Granted {
    /// **What an app index entry runs**, for telling its windows apart. Pure.
    pub fn of(app: &App) -> Granted {
        let mut exes = Vec::new();
        let mut stems = Vec::new();
        let mut add = |path: &str| {
            let lower = path.trim().trim_matches('"').to_lowercase();
            if lower.ends_with(".exe") {
                let stem = crate::pasting::app_kind::exe_stem(&lower);
                // ("{GUID}\cmd.exe": a known folder's file; its name is what's known.)
                if !lower.starts_with('{') && lower.contains('\\') {
                    exes.push(lower.clone());
                }
                if !stem.is_empty() && !stems.contains(&stem) {
                    stems.push(stem);
                }
            }
        };
        add(&app.target);
        add(&app.id);
        if let Some(s) = process_start(&app.args) {
            if !stems.contains(&s) {
                stems.push(s);
            }
        }
        // A launcher's own exe (Update.exe) says nothing about the app's windows.
        if process_start(&app.args).is_some() {
            stems.retain(|s| s != "update");
            exes.retain(|e| !e.ends_with("\\update.exe"));
        }
        let id = app.id.to_lowercase();
        let explorer = id == "microsoft.windows.explorer" || stems.iter().any(|s| s == "explorer");
        if explorer && !stems.iter().any(|s| s == "explorer") {
            stems.push("explorer".into());
        }
        // An AppUserModelID (no folder in it): a packaged app's, or one a desktop app registered ("Chrome").
        let aumid = if !id.contains('\\') && !id.contains('/') && !id.ends_with(".exe") && !id.contains("://") { id } else { String::new() };
        let tier = tier_of(&stems, &app.name);
        Granted { name: app.name.clone(), id: app.id.clone(), tier, exes, stems, aumid, explorer, ..Default::default() }
    }

    /// **An app as `request_access` allows it**: [`Granted::of`], with its
    /// own install folders (its exes' — Update.exe's too, a Squirrel app's
    /// own folder — and the one `installs` gives under its name) and what
    /// the other Start-menu entries (`all`) and Yap (`own_exe`) have in
    /// them, which is never this app's. Pure.
    pub fn among(app: &App, all: &[App], installs: &Installs, own_exe: &str) -> Granted {
        let mut g = Granted::of(app);
        g.folders = folders_of(app, installs);
        if g.folders.is_empty() {
            return g;
        }
        let inside = |p: &str, folders: &[String]| folders.iter().any(|f| p.starts_with(f.as_str()));
        let mut theirs = Theirs::default();
        for other in all.iter().filter(|o| o.id != app.id) {
            let o = Granted::of(other);
            let mut here = false;
            for e in o.exes.iter().filter(|e| inside(e, &g.folders) && !g.exes.contains(e)) {
                theirs.exes.push(e.clone());
                here = true;
            }
            // (One the same as this app's is this app's too: two shortcuts to one launcher.)
            for f in folders_of(other, installs).into_iter().filter(|f| inside(f, &g.folders) && !g.folders.contains(f)) {
                theirs.folders.push(f);
                here = true;
            }
            if here && !o.aumid.is_empty() && o.aumid != g.aumid {
                theirs.aumids.push(o.aumid.clone());
            }
        }
        let own = own_exe.trim().to_lowercase();
        if !own.is_empty() && inside(&own, &g.folders) {
            theirs.exes.push(own);
        }
        for v in [&mut theirs.exes, &mut theirs.folders, &mut theirs.aumids] {
            v.sort();
            v.dedup();
        }
        g.theirs = theirs;
        g
    }

    /// An app that's just an exe (robot tests: the test pad's), its name
    /// its file's.
    #[cfg(debug_assertions)]
    pub fn of_exe(path: &str) -> Granted {
        let lower = path.to_lowercase();
        let stem = crate::pasting::app_kind::exe_stem(&lower);
        Granted { name: stem.clone(), id: path.to_string(), tier: tier_of(std::slice::from_ref(&stem), ""), exes: vec![lower], stems: vec![stem], ..Default::default() }
    }

    /// **A stand-in window's exe and AppUserModelID** that this app owns
    /// (the stand-in desktop's `open_application`).
    #[cfg(any(test, debug_assertions))]
    pub fn stand_in(&self) -> (String, String) {
        let stem = self.stems.first().cloned().unwrap_or_else(|| self.name.to_lowercase().replace(' ', ""));
        let folder = self.folders.first().cloned().unwrap_or_else(|| "c:\\stand-in\\".into());
        let exe = self.exes.first().cloned().unwrap_or_else(|| format!("{folder}{stem}.exe"));
        (exe, self.aumid.clone())
    }

    /// Whether Yap can tell this app's windows at all.
    pub fn knows_its_windows(&self) -> bool {
        !self.exes.is_empty() || !self.stems.is_empty() || !self.aumid.is_empty() || self.explorer || !self.folders.is_empty()
    }

    /// **Whether `w` is one of this app's windows.** Pure.
    pub fn owns(&self, w: &Win) -> bool {
        if w.own {
            return false;
        }
        if self.explorer && SHELL_CLASSES.contains(&w.class.as_str()) {
            return true;
        }
        if !w.exe.is_empty() && self.exes.contains(&w.exe) {
            return true;
        }
        let stem = w.stem();
        if !stem.is_empty() && self.stems.contains(&stem) {
            return true;
        }
        if !self.aumid.is_empty() && !w.aumid.is_empty() && aumid_is(&self.aumid, &w.aumid) {
            return true;
        }
        self.in_its_folder(w)
    }

    /// **A window from this app's own install folder**: its exe in one of
    /// them, and neither another app's exe, folder or AppUserModelID there
    /// nor a password manager's. Pure.
    fn in_its_folder(&self, w: &Win) -> bool {
        let exe = w.exe.as_str();
        let inside = |folders: &[String]| folders.iter().any(|f| exe.starts_with(f.as_str()));
        if exe.is_empty() || !inside(&self.folders) {
            return false;
        }
        if self.theirs.exes.iter().any(|e| e == exe) || inside(&self.theirs.folders) {
            return false;
        }
        if !w.aumid.is_empty() && self.theirs.aumids.iter().any(|a| aumid_is(a, &w.aumid)) {
            return false;
        }
        !crate::dictionary::screen_terms::password_manager(&w.stem())
    }
}

/// Whether a window's AppUserModelID (`window`) is the app's (`app`, both
/// lower case): the same, a packaged app's family (the part before the
/// "!"), or one of its own (`chrome.profile1` for `chrome`). Pure.
fn aumid_is(app: &str, window: &str) -> bool {
    let family = app.split('!').next().unwrap_or("");
    window == app || window == family || window.starts_with(&format!("{app}."))
}

/// **An entry's own install folders**: those of the exes its shortcut and
/// its id name (a Squirrel app's `Update.exe` too: its folder is the
/// app's), and the one `installs` gives under its name. Pure.
fn folders_of(app: &App, installs: &Installs) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let exes = [&app.target, &app.id].into_iter().map(|p| p.trim().trim_matches('"').to_lowercase()).filter(|p| p.ends_with(".exe"));
    for f in exes.filter_map(|p| folder_of(&p)).chain(installs.folder(&app.name).map(str::to_string)) {
        if !out.contains(&f) {
            out.push(f);
        }
    }
    out
}

/// **Why an app is never allowed**: Yap itself (it neither looks at nor
/// drives its own windows), or a password manager (never looked at, as
/// Yap never reads one's window: `dictionary/screen_terms.rs`). Pure.
pub fn refused(app: &App, own_exe: &str) -> Option<&'static str> {
    let g = Granted::of(app);
    let name = app.name.to_lowercase();
    let own_stem = crate::pasting::app_kind::exe_stem(own_exe);
    if name == "yap" || name.starts_with("yap ") || (!own_exe.is_empty() && g.exes.iter().any(|e| e.eq_ignore_ascii_case(own_exe))) || (!own_stem.is_empty() && g.stems.contains(&own_stem)) {
        return Some("Yap doesn't use its own windows.");
    }
    if crate::dictionary::screen_terms::password_manager(&name) || g.stems.iter().any(|s| crate::dictionary::screen_terms::password_manager(s)) {
        return Some("Yap never looks at a password manager.");
    }
    None
}

/// The last full screenshot of a session's display, masked: what `zoom`
/// crops and the frame its coordinates are in.
pub struct Last {
    pub frame: Frame,
    /// The display's own pixels (its whole capture, masked), RGBA.
    pub rgba: Vec<u8>,
    pub display: String,
}

/// **One chat's computer use**: what's allowed, the display it looks at,
/// the last screenshot.
#[derive(Default)]
pub struct Session {
    pub apps: Vec<Granted>,
    pub clipboard_read: bool,
    pub clipboard_write: bool,
    pub system_keys: bool,
    /// The display `switch_display` chose (its name); `None`: automatic.
    pub display: Option<String>,
    pub last: Option<Arc<Last>>,
    /// The elements the last `read_window` listed, by ref (`elements.rs`).
    pub elements: Vec<super::elements::Kept>,
    used: Option<Instant>,
}

impl Session {
    /// What's allowed, without the screenshot (for a call's result).
    pub fn allowed(&self) -> Session {
        Session { apps: self.apps.clone(), clipboard_read: self.clipboard_read, clipboard_write: self.clipboard_write, system_keys: self.system_keys, ..Default::default() }
    }

    /// Adds `apps` (not twice) and the grants given.
    pub fn grant(&mut self, apps: Vec<Granted>, clipboard_read: bool, clipboard_write: bool, system_keys: bool) {
        for a in apps {
            if !self.apps.iter().any(|g| g.id == a.id) {
                self.apps.push(a);
            }
        }
        self.clipboard_read |= clipboard_read;
        self.clipboard_write |= clipboard_write;
        self.system_keys |= system_keys;
    }
}

static SESSIONS: Mutex<Option<HashMap<u64, Session>>> = Mutex::new(None);

/// **A chat's session** (`conversation`; `None`: a chat not saved yet),
/// for `f`: made when there's none, and every session unused for [`IDLE`]
/// forgotten first.
pub fn with<R>(conversation: Option<u64>, f: impl FnOnce(&mut Session) -> R) -> R {
    let mut all = SESSIONS.lock().unwrap_or_else(|p| p.into_inner());
    let map = all.get_or_insert_with(HashMap::new);
    let now = Instant::now();
    map.retain(|_, s| s.used.is_none_or(|t| now.duration_since(t) < IDLE));
    let s = map.entry(conversation.unwrap_or(0)).or_default();
    s.used = Some(now);
    f(s)
}

/// Forgets every chat's session (tests, and a test run's new stand-in desktop).
#[cfg(any(test, debug_assertions))]
pub fn forget_all() {
    *SESSIONS.lock().unwrap_or_else(|p| p.into_inner()) = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, name: &str, target: &str, args: &str) -> App {
        App::linked(id, name, target, args)
    }

    fn win(exe: &str, aumid: &str, class: &str) -> Win {
        Win { exe: exe.to_lowercase(), aumid: aumid.into(), class: class.into(), ..Default::default() }
    }

    #[test]
    fn an_apps_windows_are_told_by_what_it_runs() {
        let notepad_classic = Granted::of(&app(r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\notepad.exe", "Notepad", "", ""));
        assert!(notepad_classic.owns(&win(r"C:\Windows\System32\notepad.exe", "", "Notepad")));
        assert!(!notepad_classic.owns(&win(r"C:\Windows\System32\mspaint.exe", "", "MSPaintApp")));
        // A packaged app: its AppUserModelID, the window's own or its package's family.
        let notepad = Granted::of(&app("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Notepad", "", ""));
        assert!(notepad.owns(&win(r"C:\Program Files\WindowsApps\Microsoft.WindowsNotepad_11.2410.21.0_x64__8wekyb3d8bbwe\Notepad\Notepad.exe", "microsoft.windowsnotepad_8wekyb3d8bbwe", "Notepad")));
        assert!(notepad.owns(&win("", "microsoft.windowsnotepad_8wekyb3d8bbwe!app", "ApplicationFrameWindow")));
        assert!(!notepad.owns(&win("", "microsoft.windowscalculator_8wekyb3d8bbwe", "ApplicationFrameWindow")));
        // A desktop app by its shortcut's target, and its own AppUserModelID's profiles.
        let chrome = Granted::of(&app("Chrome", "Google Chrome", r"C:\Program Files\Google\Chrome\Application\chrome.exe", ""));
        assert!(chrome.owns(&win(r"C:\Program Files\Google\Chrome\Application\chrome.exe", "", "Chrome_WidgetWin_1")));
        assert!(chrome.owns(&win(r"D:\elsewhere\chrome.exe", "chrome.profile1", "Chrome_WidgetWin_1")));
        assert_eq!(chrome.tier, Tier::Read);
        // A Squirrel launcher: the app it starts, never Update.exe.
        let chat = Granted::of(&app(r"C:\Users\Sam\AppData\Local\ChatApp\Update.exe", "Chat App", r"C:\Users\Sam\AppData\Local\ChatApp\Update.exe", "--processStart \"ChatApp.exe\""));
        assert!(chat.owns(&win(r"C:\Users\Sam\AppData\Local\ChatApp\app-1.0\ChatApp.exe", "", "Chrome_WidgetWin_1")));
        assert!(!chat.owns(&win(r"C:\Users\Sam\AppData\Local\Other\Update.exe", "", "x")));
        // File Explorer: its windows, the desktop and the taskbar.
        let explorer = Granted::of(&app("Microsoft.Windows.Explorer", "File Explorer", "", ""));
        for class in ["Progman", "WorkerW", "Shell_TrayWnd", "CabinetWClass"] {
            assert!(explorer.owns(&win(r"C:\Windows\explorer.exe", "", class)), "{class}");
        }
        assert!(!notepad_classic.owns(&win(r"C:\Windows\explorer.exe", "", "Progman")));
        // Never one of Yap's own windows.
        assert!(!notepad_classic.owns(&Win { own: true, ..win(r"C:\Windows\System32\notepad.exe", "", "Notepad") }));
        // An entry that names nothing Yap can match.
        assert!(!Granted::of(&app("steam://rungameid/1", "A Game", "steam://rungameid/1", "")).knows_its_windows());
    }

    #[test]
    fn an_install_folder_is_never_one_many_apps_share() {
        assert_eq!(install_folder(r"D:\Games\Starfall Saga").as_deref(), Some(r"d:\games\starfall saga\"));
        assert_eq!(install_folder(r#""C:/Program Files/Example App/""#).as_deref(), Some(r"c:\program files\example app\"));
        assert_eq!(install_folder(r"\\?\C:\Games\Example").as_deref(), Some(r"c:\games\example\"));
        assert_eq!(install_folder(r"\\server\share\Apps\Example").as_deref(), Some(r"\\server\share\apps\example\"));
        assert_eq!(install_folder(r"\\?\UNC\server\share\Apps\Example").as_deref(), Some(r"\\server\share\apps\example\"));
        assert_eq!(install_folder(r"C:\Users\Sam\AppData\Local\ChatApp").as_deref(), Some(r"c:\users\sam\appdata\local\chatapp\"));
        for shared in [
            "",
            r"relative\folder",
            r"C:\",
            r"C:\Tools",
            r"D:\Games",
            r"C:\Windows",
            r"C:\Windows\System32",
            r"C:\Windows\SysWOW64\wbem",
            r"C:\Program Files",
            r"D:\Program Files (x86)",
            r"C:\Program Files\WindowsApps\Example.App_1.0.0.0_x64__abcdefghjkmnp",
            r"C:\Program Files\Common Files\Example Shared",
            r"C:\Users\Sam",
            r"C:\Users\Sam\Downloads",
            r"C:\Users\Sam\AppData",
            r"C:\Users\Sam\AppData\Local",
            r"C:\Users\Sam\AppData\Local\Programs",
            r"C:\Users\Sam\AppData\Local\Microsoft\WindowsApps",
            r"C:\Users\Sam\AppData\Local\Temp\setup-1",
            r"C:\ProgramData",
            r"C:\Games\..\Windows",
            r"\\server\share",
            r"\\server\share\Apps",
        ] {
            assert_eq!(install_folder(shared), None, "{shared}");
        }
    }

    /// The bug of 1 Dec 2026: a game's shortcut runs its launcher; the game
    /// draws its window from another exe in a folder of the launcher's.
    #[test]
    fn a_game_its_launcher_starts_is_the_launchers_app() {
        let target = r"D:\Games\Starfall Saga\Starfall Saga Launcher.exe";
        let launcher = app(target, "Starfall Saga", target, "--productcode=sfs");
        let game = win(r"D:\Games\Starfall Saga\_live_\StarfallSaga.exe", "", "GameWindowClass");
        assert!(!Granted::of(&launcher).owns(&game), "by its exe alone, as before: masked");
        let g = Granted::among(&launcher, std::slice::from_ref(&launcher), &Installs::default(), "");
        assert!(g.owns(&game));
        assert!(g.owns(&win(r"D:\Games\Starfall Saga\Crash Reporter.exe", "", "x")), "beside the launcher");
        assert!(!g.owns(&win(r"D:\Games\Another Game\Another.exe", "", "x")));
        assert!(!g.owns(&win(r"D:\Games\Starfall Saga Extras\Extras.exe", "", "x")), "a folder whose name only starts the same");
        assert!(!g.owns(&Win { own: true, ..game.clone() }), "never one of Yap's own");
        // A second shortcut to the same launcher (another edition) is the same app's, not another's.
        let classic = app(r"C:\Start Menu\Starfall Saga Classic.lnk", "Starfall Saga Classic", target, "--productcode=sfs_classic");
        assert!(Granted::among(&launcher, &[launcher.clone(), classic.clone()], &Installs::default(), "").owns(&game));
        assert!(Granted::among(&classic, &[launcher, classic.clone()], &Installs::default(), "").owns(&win(r"D:\Games\Starfall Saga\_classic_\StarfallSaga.exe", "", "x")));
    }

    #[test]
    fn a_shared_folder_gives_no_other_windows() {
        let none = Installs::default();
        // Windows' own folder: every other system app stays masked.
        let paint = app(r"C:\Windows\System32\mspaint.exe", "Paint", r"C:\Windows\System32\mspaint.exe", "");
        let g = Granted::among(&paint, std::slice::from_ref(&paint), &none, "");
        assert!(g.owns(&win(r"C:\Windows\System32\mspaint.exe", "", "MSPaintApp")));
        assert!(!g.owns(&win(r"C:\Windows\System32\mmc.exe", "", "MMCMainFrame")));
        // A folder right in a drive's root holds whatever was put there.
        let tool = app(r"C:\Tools\viewer.exe", "Viewer", r"C:\Tools\viewer.exe", "");
        assert!(!Granted::among(&tool, std::slice::from_ref(&tool), &none, "").owns(&win(r"C:\Tools\Other\other.exe", "", "x")));
        // Program Files itself, Downloads.
        let odd = app(r"C:\Program Files\odd.exe", "Odd", r"C:\Program Files\odd.exe", "");
        assert!(!Granted::among(&odd, std::slice::from_ref(&odd), &none, "").owns(&win(r"C:\Program Files\Example Mail\mail.exe", "", "x")));
        let dl = app(r"C:\Users\Sam\Downloads\tool.exe", "Tool", r"C:\Users\Sam\Downloads\tool.exe", "");
        assert!(!Granted::among(&dl, std::slice::from_ref(&dl), &none, "").owns(&win(r"C:\Users\Sam\Downloads\other.exe", "", "x")));
        // A Squirrel app's own folder is Update.exe's: its helpers there are its.
        let chat = app(r"C:\Users\Sam\AppData\Local\ChatApp\Update.exe", "Chat App", r"C:\Users\Sam\AppData\Local\ChatApp\Update.exe", "--processStart \"ChatApp.exe\"");
        let g = Granted::among(&chat, std::slice::from_ref(&chat), &none, "");
        assert!(g.owns(&win(r"C:\Users\Sam\AppData\Local\ChatApp\app-1.0\ChatHelper.exe", "", "x")));
        assert!(!g.owns(&win(r"C:\Users\Sam\AppData\Local\OtherApp\app-2.0\OtherApp.exe", "", "x")));
    }

    #[test]
    fn another_apps_window_in_the_folder_stays_its_own() {
        let none = Installs::default();
        // A suite: each app its own exe in one folder, each with its own Start-menu entry.
        let dir = r"C:\Program Files\Example Office\root\Office";
        let writer = app("Example.Office.WRITER.EXE.1", "Writer", &format!(r"{dir}\WRITER.EXE"), "");
        let mail = app("Example.Office.MAIL.EXE.1", "Mail", &format!(r"{dir}\MAIL.EXE"), "");
        let all = vec![writer.clone(), mail.clone()];
        let g = Granted::among(&writer, &all, &none, "");
        assert!(g.owns(&win(&format!(r"{dir}\WRITER.EXE"), "example.office.writer.exe.1", "x")));
        assert!(!g.owns(&win(&format!(r"{dir}\MAIL.EXE"), "", "x")), "the mail app's window: never shown by allowing the writer");
        assert!(g.owns(&win(&format!(r"{dir}\SPELLCHECK.EXE"), "", "x")), "a helper with no entry of its own");
        // One process for every app of a suite, told apart by AppUserModelID.
        let dir = r"C:\Program Files\Example Suite\program";
        let words = app("Example.Suite.Words", "Example Words", &format!(r"{dir}\words.exe"), "");
        let sums = app("Example.Suite.Sums", "Example Sums", &format!(r"{dir}\sums.exe"), "");
        let g = Granted::among(&words, &[words.clone(), sums], &none, "");
        let host = format!(r"{dir}\suite.exe");
        assert!(g.owns(&win(&host, "example.suite.words", "x")));
        assert!(!g.owns(&win(&host, "example.suite.sums", "x")));
        assert!(g.owns(&win(&host, "", "x")), "no id: the folder's app");
        // A password manager and Yap kept in the folder: never.
        let dir = r"D:\Apps\Example Kit";
        let kit = app(&format!(r"{dir}\kit.exe"), "Example Kit", &format!(r"{dir}\kit.exe"), "");
        let own = format!(r"{dir}\Yap\yap.exe").to_lowercase();
        let g = Granted::among(&kit, std::slice::from_ref(&kit), &none, &own);
        assert!(!g.owns(&win(&format!(r"{dir}\KeePass\KeePass.exe"), "", "x")));
        assert!(!g.owns(&win(&own, "", "x")), "another Yap's window");
    }

    #[test]
    fn a_stores_link_is_told_by_the_folder_it_installed_in() {
        let game = app("steam://rungameid/1234", "Starfall Online", "steam://rungameid/1234", "");
        let store = app(r"C:\Program Files (x86)\Example Store\store.exe", "Example Store", r"C:\Program Files (x86)\Example Store\store.exe", "");
        let all = vec![game.clone(), store.clone()];
        let library = r"C:\Program Files (x86)\Example Store\library\common\Starfall Online";
        let installs = Installs::of([("Starfall  Online", library), ("Example Store", r"C:\Program Files (x86)\Example Store")]);
        assert!(!Granted::among(&game, &all, &Installs::default(), "").knows_its_windows(), "nothing to tell it by: refused, as before");
        let g = Granted::among(&game, &all, &installs, "");
        assert!(g.knows_its_windows());
        assert!(g.owns(&win(r"C:\Program Files (x86)\Example Store\library\common\Starfall Online\bin\Starfall.exe", "", "x")));
        assert!(!g.owns(&win(r"C:\Program Files (x86)\Example Store\store.exe", "", "x")), "the store itself isn't the game");
        // The store allowed: its own helpers, never a game it put in a folder of its own.
        let s = Granted::among(&store, &all, &installs, "");
        assert!(s.owns(&win(r"C:\Program Files (x86)\Example Store\bin\webhelper.exe", "", "x")));
        assert!(!s.owns(&win(r"C:\Program Files (x86)\Example Store\library\common\Starfall Online\bin\Starfall.exe", "", "x")));
        // A name installed in two places, or only in a shared one: no guess.
        assert!(!Granted::among(&game, &all, &Installs::of([("Starfall Online", library), ("Starfall Online", r"E:\Library\common\Starfall Online")]), "").knows_its_windows());
        assert!(!Granted::among(&game, &all, &Installs::of([("Starfall Online", r"C:\Program Files")]), "").knows_its_windows());
        // The same folder twice is one.
        let again = format!(r"{library}\");
        assert!(Granted::among(&game, &all, &Installs::of([("Starfall Online", library), ("starfall online", again.as_str())]), "").knows_its_windows());
    }

    #[test]
    fn browsers_are_read_only_and_terminals_and_ides_take_clicks() {
        let tier = |id: &str, name: &str, target: &str| Granted::of(&app(id, name, target, "")).tier;
        assert_eq!(tier("MSEdge", "Microsoft Edge", r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"), Tier::Read);
        assert_eq!(tier("Firefox-308046B0AF4A39CB", "Firefox", ""), Tier::Read);
        assert_eq!(tier("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "Terminal", ""), Tier::Click);
        assert_eq!(tier(r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\cmd.exe", "Command Prompt", ""), Tier::Click);
        assert_eq!(tier("Microsoft.VisualStudioCode", "Visual Studio Code", r"C:\Users\Sam\AppData\Local\Programs\Microsoft VS Code\Code.exe"), Tier::Click);
        assert_eq!(tier("JetBrains.IntelliJ", "IntelliJ IDEA", r"C:\Program Files\JetBrains\IntelliJ IDEA\bin\idea64.exe"), Tier::Click);
        assert_eq!(tier("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Notepad", ""), Tier::Full);
        assert_eq!(tier("Microsoft.Office.WINWORD.EXE.15", "Word", r"C:\Program Files\Microsoft Office\root\Office16\WINWORD.EXE"), Tier::Full);
        // Whole words only: a knowledge base isn't a browser, nor a search app.
        assert_eq!(tier("x", "Knowledge Base", ""), Tier::Full);
        assert_eq!(tier("x", "Research Notes", ""), Tier::Full);
        assert_eq!(tier("x", "Developer PowerShell for VS 2022", ""), Tier::Click);
    }

    #[test]
    fn yap_and_password_managers_are_never_allowed() {
        let own = r"c:\program files\yap\yap.exe";
        assert!(refused(&app(own, "Yap", own, ""), own).is_some());
        assert!(refused(&app("x", "Yap - Dev", "", ""), own).is_some());
        assert!(refused(&app(r"C:\Program Files\Bitwarden\Bitwarden.exe", "Bitwarden", r"C:\Program Files\Bitwarden\Bitwarden.exe", ""), own).is_some());
        assert!(refused(&app("x", "KeePassXC", "", ""), own).is_some());
        assert!(refused(&app("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Notepad", "", ""), own).is_none());
    }

    #[test]
    fn a_chats_grants_add_up_and_are_forgotten_when_unused() {
        // (The sessions are shared: one test at a time with them.)
        let _one = crate::computer::tests::LOCK.lock().unwrap_or_else(|p| p.into_inner());
        forget_all();
        let notepad = Granted::of(&app("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Notepad", "", ""));
        with(Some(7), |s| s.grant(vec![notepad.clone()], false, true, false));
        with(Some(7), |s| s.grant(vec![notepad.clone()], true, false, false));
        with(Some(7), |s| {
            assert_eq!(s.apps.len(), 1);
            assert!(s.clipboard_read && s.clipboard_write && !s.system_keys);
        });
        // Another chat has its own.
        assert!(with(Some(8), |s| s.apps.is_empty()));
        // Unused for an hour: gone.
        with(Some(7), |s| s.used = Some(Instant::now() - IDLE - Duration::from_secs(1)));
        assert!(with(Some(9), |_| true));
        assert!(with(Some(7), |s| s.apps.is_empty()));
        forget_all();
    }
}
