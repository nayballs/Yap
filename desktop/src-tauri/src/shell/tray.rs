//! System-tray icon + right-click menu, modelled on Handy's tray.
//!
//! - A **state-aware icon** (the "pac" mark: amber idle, red recording, amber
//!   processing, grey needs-model) generated at runtime — no image assets.
//! - A **right-click menu** that changes with state: when idle it offers a
//!   **model submenu** (switch the active model, checkmark on the current one);
//!   while recording/processing it offers **Cancel**. Always: Settings + Quit.
//! - **Updates** (updates.rs): a ready update adds "Restart to update to X"
//!   under the version line, a small green dot on the icon and a note in the
//!   tooltip — Windows Update's own "restart required" idiom.
//! - **Calls** (meeting_detect.rs): while a detected call is live and nothing
//!   records, "Record this Teams call" sits at the top of the idle menu.
//! - **The next meeting** (calendar.rs): "Next: Weekly sync in 12 min" at
//!   the top of the idle menu and in the tooltip; a click opens its note, or
//!   takes notes once it's on. Its countdown changes the item's text in place
//!   (no rebuild); the calendar's scheduler refreshes it on its own turns.
//! - **Copy last dictation** (last.rs): the latest dictation on the
//!   clipboard, for a paste that went astray. (Paste last transcript and its
//!   "as said" twin left the tray on 2026-10-25: three ways to reuse one
//!   dictation read as jargon; Paste last keeps its optional shortcut.)
//! - **Read selected text aloud** (read_aloud.rs): the text selected in the
//!   app you were in, read aloud with the reading card; "Stop reading aloud"
//!   while it reads.
//! - **Transforms** (transforms.rs): a submenu of the saved transforms, run
//!   on the selection (or the last dictation) in the app you were in.
//! - **New quick note** (notes/quick_note.rs): the quick-note window on a
//!   new note.
//! - **Restart Yap** (webview_gone.rs): WebView2's browser process exited
//!   and every window with it — a red dot on the icon, a line in the
//!   tooltip and "Restart Yap" at the top of every menu, which restarts now
//!   (Yap also restarts by itself once nothing would be lost).
//! - **Left-click** opens Settings.
//!
//! The tray is rebuilt on every `yap-state` change via [`update_tray`], and on
//! update-status and call-detection changes via [`refresh`].

use std::sync::Mutex;

use crate::config;
use crate::dictation::stt;
use crate::AppState;
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

/// Stable tray id — the app-registry key used by `tray_by_id`/`remove_tray_by_id`.
const TRAY_ID: &str = "yap-tray";
/// The menu item that restarts Yap after WebView2 stopped (webview_gone.rs).
const RESTART_ID: &str = "restart_yap";
/// Its words.
const RESTART_LABEL: &str = "Restart Yap: its windows stopped";
/// The tooltip's line meanwhile.
const RESTART_NOTE: &str = "Yap's windows stopped. Restart Yap brings them back.";

/// Long-lived tray menus, swapped on state change instead of rebuilt.
/// Rebuilding native menus on EVERY `yap-state` event (the old behaviour)
/// churned thousands of Win32 menu/icon handles over a long session, which is
/// exactly what makes the Windows notification area glitch or drop the icon.
struct MenuCache {
    /// Idle menu (model submenu). Rebuilt only when `idle_key` changes.
    idle: Menu<Wry>,
    /// Recording/processing menu (Cancel).
    recording: Menu<Wry>,
    /// What the idle menu was built from: active model + installed set.
    idle_key: String,
    /// Which of the two menus is currently installed on the tray.
    showing_recording: bool,
}

static MENUS: Mutex<Option<MenuCache>> = Mutex::new(None);
/// What the icon was last drawn for (`state|badge`), so repeats are no-ops.
static LAST_ICON_STATE: Mutex<String> = Mutex::new(String::new());
/// The last pipeline state seen, so [`refresh`] can redraw for it.
static LAST_STATE: Mutex<String> = Mutex::new(String::new());

fn version_label() -> String {
    format!("Yap v{}", env!("CARGO_PKG_VERSION"))
}

fn tooltip() -> String {
    let mut tip = match crate::updates::tray_note() {
        Some(note) => format!("{} · {}", version_label(), note),
        None => version_label(),
    };
    // WebView2 stopped (webview_gone.rs): first, on a line of its own.
    if crate::shell::webview_gone::is_gone() {
        tip = format!("{RESTART_NOTE}\n{tip}");
    }
    // "Next: Weekly sync in 12 min" (calendar.rs), on a line of its own.
    if let Some(next) = crate::calendar::tray_tooltip() {
        tip = format!("{tip}\n{next}");
    }
    // Windows shows a notification-area tooltip's first 127 characters.
    if tip.chars().count() > 127 {
        tip = tip.chars().take(126).collect::<String>() + "\u{2026}";
    }
    tip
}

/// Build the Yap "pac" tray icon (open-mouth circle + sound waves on a
/// transparent background) for the given state. The body colour signals state:
/// brand amber idle (matches `desktop/src/assets/yap-logo.svg`), red recording, bright
/// amber processing, grey needs-model. `badge` adds a dot top-right: green
/// (an update is ready) or red (Yap's windows stopped). Drawn at 128px so
/// Windows can scale it down crisply.
fn state_icon(state: &str, badge: Badge) -> Image<'static> {
    let dot = match badge {
        Badge::None => None,
        Badge::Update => Some((34.0f32, 197.0f32, 94.0f32)), // #22c55e
        Badge::Trouble => Some((239.0f32, 68.0f32, 68.0f32)), // #ef4444
    };
    let (br, bg, bb) = match state {
        "recording" => (239.0f32, 68.0, 68.0), // red
        "processing" | "processing-slow" => (245.0f32, 158.0, 11.0), // amber
        "needs-model" => (156.0f32, 163.0, 175.0), // grey
        _ => (240.0f32, 176.0, 74.0),           // brand amber (idle, logo #f0b04a)
    };
    let size: i32 = 128;
    let mut rgba = vec![0u8; (size * size * 4) as usize];

    let (cx, cy, r) = (52.0f32, 64.0f32, 44.0f32);
    let mouth = 0.62f32; // half-angle of the mouth opening (radians), facing +x
    let (eye_x, eye_y, eye_r) = (50.0f32, 42.0f32, 7.0f32);
    let waves = [54.0f32, 66.0f32];
    let wave_hw = 4.0f32;
    let wave_ang = mouth * 0.8;
    let clamp01 = |v: f32| v.clamp(0.0, 1.0);

    for y in 0..size {
        for x in 0..size {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let dx = px - cx;
            let dy = py - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            let ang = dy.atan2(dx).abs();

            let (mut cr, mut cg, mut cb, mut ca) = (0.0f32, 0.0, 0.0, 0.0);
            if dist <= r + 1.0 {
                // Pac body = circle minus the mouth wedge.
                let circ = clamp01(r - dist + 0.5);
                let mouth_mask = clamp01((ang - mouth) / 0.10 + 0.5);
                ca = circ * mouth_mask;
                cr = br;
                cg = bg;
                cb = bb;
                // Eye, composited over the body only (warm ink, logo #1f1c16).
                let ed = ((px - eye_x).powi(2) + (py - eye_y).powi(2)).sqrt();
                let eye_a = clamp01(eye_r - ed + 0.5) * ca;
                cr = cr * (1.0 - eye_a) + 31.0 * eye_a;
                cg = cg * (1.0 - eye_a) + 28.0 * eye_a;
                cb = cb * (1.0 - eye_a) + 22.0 * eye_a;
            } else {
                // Sound-wave arcs radiating from the mouth.
                let mut wa = 0.0f32;
                for &wr in waves.iter() {
                    let d = (dist - wr).abs();
                    let radial = clamp01(wave_hw - d + 0.5);
                    let angular = clamp01((wave_ang - ang) / 0.12 + 0.5);
                    wa = wa.max(radial * angular);
                }
                if wa > 0.0 {
                    cr = 255.0;
                    cg = 255.0;
                    cb = 255.0;
                    ca = wa;
                }
            }

            // The badge: a dot in a warm-ink ring, composited on top (the
            // ring keeps it legible on light and dark taskbars alike).
            if let Some((gr, gg, gb)) = dot {
                let bd = ((px - 106.0).powi(2) + (py - 22.0).powi(2)).sqrt();
                let ring = clamp01(21.0 - bd + 0.5);
                let dot = clamp01(15.0 - bd + 0.5);
                if ring > 0.0 {
                    // Ink ring (logo #1f1c16) → the dot's colour.
                    let mix = |ink: f32, colour: f32| ink * (1.0 - dot) + colour * dot;
                    let (dr, dg, db) = (mix(31.0, gr), mix(28.0, gg), mix(22.0, gb));
                    cr = cr * (1.0 - ring) + dr * ring;
                    cg = cg * (1.0 - ring) + dg * ring;
                    cb = cb * (1.0 - ring) + db * ring;
                    ca = ca.max(ring);
                }
            }

            let i = ((y * size + x) * 4) as usize;
            rgba[i] = cr as u8;
            rgba[i + 1] = cg as u8;
            rgba[i + 2] = cb as u8;
            rgba[i + 3] = (ca * 255.0) as u8;
        }
    }
    Image::new_owned(rgba, size as u32, size as u32)
}

/// The icon's dot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Badge {
    None,
    /// An update is ready (green).
    Update,
    /// Yap's windows stopped: WebView2 exited (red; it wins).
    Trouble,
}

/// The dot the icon carries now.
fn badge() -> Badge {
    if crate::shell::webview_gone::is_gone() {
        Badge::Trouble
    } else if crate::updates::tray_badge() {
        Badge::Update
    } else {
        Badge::None
    }
}

/// Build the context menu for the given state.
fn build_menu(app: &AppHandle, state: &str) -> tauri::Result<Menu<Wry>> {
    #[cfg(target_os = "macos")]
    let (settings_accel, quit_accel) = (Some("Cmd+,"), Some("Cmd+Q"));
    #[cfg(not(target_os = "macos"))]
    let (settings_accel, quit_accel) = (Some("Ctrl+,"), Some("Ctrl+Q"));

    let version = MenuItem::with_id(app, "version", version_label(), false, None::<&str>)?;
    // Opens the main window (the control panel — Home feed + surfaces; the
    // Settings modal lives inside it).
    let settings = MenuItem::with_id(app, "settings", "Open Yap", true, settings_accel)?;
    let check_updates =
        MenuItem::with_id(app, "check_updates", "Check for updates…", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Yap", true, quit_accel)?;
    let sep = || PredefinedMenuItem::separator(app);

    let recording = matches!(state, "recording" | "processing" | "processing-slow");
    // WebView2 stopped (webview_gone.rs): Restart Yap first, in every menu.
    let restart = crate::shell::webview_gone::is_gone()
        .then(|| MenuItem::with_id(app, RESTART_ID, RESTART_LABEL, true, None::<&str>))
        .transpose()?;

    if recording {
        let cancel = MenuItem::with_id(app, "cancel", "Cancel", true, None::<&str>)?;
        let (sep_a, sep_b, sep_c) = (sep()?, sep()?, sep()?);
        let mut items: Vec<&dyn IsMenuItem<Wry>> = vec![&version, &sep_a];
        if let Some(restart) = &restart {
            items.push(restart);
        }
        items.push(&cancel);
        items.push(&sep_b);
        items.push(&settings);
        items.push(&sep_c);
        items.push(&quit);
        return Menu::with_items(app, &items);
    }

    // Idle: a model submenu listing the installed models (checkmark = active).
    let data_dir = config::data_dir();
    let current = config::load().model_size;
    let installed: Vec<String> = stt::all_model_ids()
        .into_iter()
        .filter(|id| stt::is_model_installed(&data_dir, id))
        .map(|s| s.to_string())
        .collect();

    let models: Box<dyn IsMenuItem<Wry>> = if installed.is_empty() {
        // No models yet — offer a way into the model picker.
        Box::new(MenuItem::with_id(app, "open_models", "Download a model…", true, None::<&str>)?)
    } else {
        let label = if installed.contains(&current) {
            format!("Speech model: {}", stt::model_name(&current))
        } else {
            "Speech model".to_string()
        };
        let submenu = Submenu::with_id(app, "model_submenu", label, true)?;
        for id in &installed {
            let item = CheckMenuItem::with_id(
                app,
                format!("model:{}", id),
                stt::model_name(id),
                true,
                *id == current,
                None::<&str>,
            )?;
            submenu.append(&item)?;
        }
        Box::new(submenu)
    };

    // A call to record ("Record this Teams call") and an update the user can
    // act on ("Restart to update to 0.1.2") go right under the version line;
    // "Check for updates…" steps aside then.
    let call = crate::calls::meeting_detect::tray_item()
        .map(|(id, label)| MenuItem::with_id(app, id, label, true, None::<&str>))
        .transpose()?;
    // The next meeting on the calendar ("Next: Weekly sync in 12 min").
    let next = crate::calendar::tray_item()
        .map(|(id, label)| MenuItem::with_id(app, id, label, true, None::<&str>))
        .transpose()?;
    let update = crate::updates::tray_item()
        .map(|(id, label, enabled)| MenuItem::with_id(app, id, label, enabled, None::<&str>))
        .transpose()?;
    // The latest dictation on the clipboard, kept out of its history, for a
    // paste that went astray (pasting/last.rs; greyed out until there's one).
    let copy_last = MenuItem::with_id(
        app,
        "copy_last",
        "Copy last dictation",
        crate::pasting::text_injector::has_last_transcript(),
        None::<&str>,
    )?;
    // The selection in the app you're in, read aloud (read_aloud.rs); while
    // Yap reads, its Stop.
    let read = if crate::voice::read_aloud::active() {
        MenuItem::with_id(app, "read_stop", "Stop reading aloud", true, None::<&str>)?
    } else {
        MenuItem::with_id(app, "read_selection", "Read selected text aloud", true, None::<&str>)?
    };
    // Snip to Chat (snip.rs): drag a box over any screen, into Chat.
    let snip = MenuItem::with_id(app, "snip", "Snip to Chat", true, None::<&str>)?;
    // Record the screen into Chat (recording.rs); while recording, its Stop.
    let record = if crate::recording::recording() {
        MenuItem::with_id(app, "record_stop", "Stop recording", true, None::<&str>)?
    } else {
        MenuItem::with_id(app, "record", "Record the screen", true, None::<&str>)?
    };
    // The quick-note window on a new note (notes/quick_note.rs).
    let quick_note = MenuItem::with_id(app, "quick_note", "New quick note", true, None::<&str>)?;
    // Saved transforms (transforms.rs): the selection in the app you were
    // in — or your last dictation there — polished, translated…
    let transforms = Submenu::with_id(app, "transforms_submenu", "Transforms", true)?;
    for t in crate::dictation::transforms::list(&config::load()) {
        transforms.append(&MenuItem::with_id(app, format!("transform:{}", t.id), t.name(), true, None::<&str>)?)?;
    }
    let (sep_update, sep_models, sep_quit) = (sep()?, sep()?, sep()?);
    let mut items: Vec<&dyn IsMenuItem<Wry>> = vec![&version, &sep_update];
    let sep_restart = sep()?;
    if let Some(restart) = &restart {
        items.push(restart);
        items.push(&sep_restart);
    }
    if let Some(call) = &call {
        items.push(call);
    }
    if let Some(next) = &next {
        items.push(next);
    }
    if let Some(update) = &update {
        items.push(update);
    }
    if call.is_some() || next.is_some() || update.is_some() {
        items.push(&sep_models);
    }
    let sep_paste = sep()?;
    items.push(&copy_last);
    items.push(&read);
    if !transforms.items()?.is_empty() {
        items.push(&transforms);
    }
    items.push(&snip);
    items.push(&record);
    items.push(&quick_note);
    items.push(&sep_paste);
    items.push(models.as_ref());
    let sep_settings = sep()?;
    items.push(&sep_settings);
    items.push(&settings);
    if update.is_none() {
        items.push(&check_updates);
    }
    items.push(&sep_quit);
    items.push(&quit);
    Menu::with_items(app, &items)
}

/// Switch the active model from the tray (installed models only). Runs the
/// (blocking) model load on a worker thread so the menu callback returns fast.
fn activate_model(app: &AppHandle, model_id: &str) {
    let app = app.clone();
    let model_id = model_id.to_string();
    std::thread::spawn(move || {
        let data_dir = config::data_dir();
        if !stt::is_model_installed(&data_dir, &model_id) {
            return;
        }
        let use_gpu = config::load().use_gpu;
        match stt::create_stt_engine(&data_dir, &model_id, use_gpu) {
            Ok(engine) => {
                // (Settings' copy adopts it from `yap-config-saved`.)
                let cfg = config::update(|c| c.model_size = model_id.clone()).unwrap_or_else(|e| {
                    tracing::warn!("Tray model switch: the choice couldn't be saved ({e})");
                    config::YapConfig { model_size: model_id.clone(), ..config::load() }
                });
                if let Some(st) = app.try_state::<AppState>() {
                    if let Ok(guard) = st.pipeline.lock() {
                        if let Some(p) = guard.as_ref() {
                            p.set_engine(engine);
                            p.update_config(cfg);
                        }
                    }
                }
                tracing::info!(model = %model_id, "Active model switched from tray");
                update_tray(&app, "idle"); // refresh the checkmark + label
            }
            Err(e) => tracing::warn!("Tray model switch failed: {}", e),
        }
    });
}

fn on_menu_event(app: &AppHandle, id: &str) {
    match id {
        "settings" => {
            let _ = crate::shell::window::show_settings(app);
        }
        "check_updates" => crate::updates::on_tray_check(app),
        "update_install" | "update_get" => {
            // Off the main thread: installing takes the pipeline lock (to
            // check for a dictation) and may open a window.
            let app = app.clone();
            let id = id.to_string();
            std::thread::spawn(move || crate::updates::on_tray_menu(&app, &id));
        }
        "open_models" => {
            let _ = crate::shell::window::show_onboarding(app);
        }
        "copy_last" => crate::pasting::last::copy_soon(app),
        // Off the main thread (UI Automation can take a moment).
        "read_selection" => crate::voice::read_aloud::read_selection(app, crate::voice::read_aloud::Origin::Tray),
        "read_stop" => crate::voice::read_aloud::stop(app),
        // Its own thread (snip.rs), after the menu has faded out.
        "snip" => crate::snip::start(app, crate::snip::Origin::Tray),
        "record" => crate::recording::start(app, crate::snip::Origin::Tray),
        "record_stop" => {
            let app = app.clone();
            std::thread::spawn(move || crate::recording::stop(&app));
        }
        // The quick note on a new note (the menu runs on the main thread).
        "quick_note" => crate::notes::quick_note::open(app, true),
        // A saved transform (transforms.rs), on its own thread: the app
        // you were in is brought back first.
        other if other.starts_with("transform:") => {
            if let Some(id) = other.strip_prefix("transform:") {
                crate::dictation::transforms::run_soon(app, id, crate::dictation::transforms::Origin::Tray);
            }
        }
        // The next meeting's note, or notes on it (calendar.rs), off the
        // main thread: starting the recorder blocks for a moment.
        crate::calendar::TRAY_ID => {
            let app = app.clone();
            std::thread::spawn(move || crate::calendar::on_tray_next(&app));
        }
        other if other.starts_with("meeting_record:") => {
            // Off the main thread: starting the recorder blocks for a moment
            // and looks at the main window.
            if let Some(call_id) = other.strip_prefix("meeting_record:").and_then(|n| n.parse().ok()) {
                let app = app.clone();
                std::thread::spawn(move || crate::calls::meeting_detect::on_tray_record(&app, call_id));
            }
        }
        "quit" => app.exit(0),
        // WebView2 stopped: restart now (webview_gone.rs).
        RESTART_ID => crate::shell::webview_gone::restart(app, crate::shell::webview_gone::By::Tray),
        "cancel" => {
            if let Some(st) = app.try_state::<AppState>() {
                if let Ok(guard) = st.pipeline.lock() {
                    if let Some(p) = guard.as_ref() {
                        p.cancel();
                    }
                }
            }
        }
        other if other.starts_with("model:") => {
            if let Some(model) = other.strip_prefix("model:") {
                activate_model(app, model);
            }
        }
        _ => {}
    }
}

/// Test mode only: the idle menu's items as it's built now (id, text; the
/// submenus and separators left out), and last `("tooltip", the tooltip)` —
/// with `click`, that item chosen instead, as a click on it does (a test
/// run's tray is never clicked).
#[cfg(debug_assertions)]
#[tauri::command]
pub fn e2e_tray(app: AppHandle, click: Option<String>) -> Result<Vec<(String, String)>, String> {
    if !crate::shell::e2e::active() {
        return Err("Only in e2e test mode".to_string());
    }
    if let Some(id) = click {
        on_menu_event(&app, &id);
        return Ok(Vec::new());
    }
    let menu = build_menu(&app, "idle").map_err(|e| e.to_string())?;
    let items = menu.items().map_err(|e| e.to_string())?;
    let mut out: Vec<(String, String)> = items
        .iter()
        .filter_map(|item| match item {
            tauri::menu::MenuItemKind::MenuItem(m) => Some((m.id().as_ref().to_string(), m.text().ok()?)),
            _ => None,
        })
        .collect();
    out.push(("tooltip".to_string(), tooltip()));
    Ok(out)
}

/// The active model + installed set + update and call items + whether
/// there's a transcript to paste: what the idle menu depends on. When this
/// changes (model switched/downloaded/deleted, an update got ready, a call to
/// record came or went, the first dictation) the idle menu is stale.
fn idle_menu_key() -> String {
    let data_dir = config::data_dir();
    let installed: Vec<&str> = stt::all_model_ids()
        .into_iter()
        .filter(|id| stt::is_model_installed(&data_dir, id))
        .collect();
    let update = crate::updates::tray_item()
        .map(|(id, label, _)| format!("{id}:{label}"))
        .unwrap_or_default();
    let call = crate::calls::meeting_detect::tray_item()
        .map(|(id, label)| format!("{id}:{label}"))
        .unwrap_or_default();
    // Whether there's a next meeting: its countdown changes the item's text
    // in place (`apply`), never the menu.
    let next = crate::calendar::tray_item().is_some();
    let cfg = config::load();
    let transforms: Vec<String> = crate::dictation::transforms::list(&cfg).iter().map(|t| format!("{}={}", t.id, t.name())).collect();
    format!(
        "{}|{}|{}|{}|{}|{}|{}|{}|{}",
        crate::shell::webview_gone::is_gone(),
        cfg.model_size,
        installed.join(","),
        update,
        call,
        next,
        crate::pasting::text_injector::has_last_transcript(),
        crate::voice::read_aloud::active(),
        transforms.join(",")
    )
}

/// Build the tray icon and install it. The app keeps the tray in its registry
/// (`tray_by_id(TRAY_ID)`); we deliberately do NOT also stash it in managed
/// state, so `ensure_tray` can remove and rebuild it at runtime.
pub fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let menu = build_menu(app, "idle")?;
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(state_icon("idle", badge()))
        .tooltip(tooltip())
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| on_menu_event(app, event.id.as_ref()))
        .on_tray_icon_event(|tray, event| {
            // Left-click opens Settings.
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let _ = crate::shell::window::show_settings(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// Build the tray if it isn't there. Since the pill was retired (2026-07-09)
/// the tray is Yap's only persistent surface, so it is always built — without
/// it Settings would be unreachable — and no setting gates it (`_cfg`).
/// Called at startup AND from save_config.
pub fn ensure_tray(app: &AppHandle, _cfg: &config::YapConfig) {
    if app.tray_by_id(TRAY_ID).is_some() {
        return;
    }
    // Fresh tray → the cached menus/icon-state belong to the old one.
    *MENUS.lock().unwrap_or_else(|p| p.into_inner()) = None;
    LAST_ICON_STATE
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .clear();
    if let Err(e) = build_tray(app) {
        tracing::warn!("Failed to build tray: {}", e);
    }
}

/// Update the tray icon + menu for a new state. No-op if the tray isn't built.
/// Cheap by design: the icon is only re-rendered when the state actually
/// changed, and the two menus are cached and swapped — a full native-menu
/// rebuild happens only when the model list/selection or update item changes.
///
/// All tray work is posted to the main thread and runs there in order: tray
/// and menu calls made from other threads block until the main thread runs
/// them, so a worker holding the menu lock while the main thread waited on
/// that same lock (a sync command's `yap-state`, an update refresh) would
/// deadlock.
pub fn update_tray(app: &AppHandle, state: &str) {
    let handle = app.clone();
    let state = state.to_string();
    let _ = app.run_on_main_thread(move || {
        *LAST_STATE.lock().unwrap_or_else(|p| p.into_inner()) = state.clone();
        let mut guard = MENUS.lock().unwrap_or_else(|p| p.into_inner());
        apply(&handle, &mut guard, &state);
    });
}

/// **WebView2 stopped** (webview_gone.rs): both menus built again with
/// Restart Yap, the red dot, the tooltip's line. Main thread, like
/// [`update_tray`].
pub fn windows_gone(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        *MENUS.lock().unwrap_or_else(|p| p.into_inner()) = None;
        LAST_ICON_STATE.lock().unwrap_or_else(|p| p.into_inner()).clear();
        if let Some(tray) = handle.tray_by_id(TRAY_ID) {
            let _ = tray.set_tooltip(Some(tooltip()));
        }
        let state = LAST_STATE.lock().unwrap_or_else(|p| p.into_inner()).clone();
        let mut guard = MENUS.lock().unwrap_or_else(|p| p.into_inner());
        apply(&handle, &mut guard, if state.is_empty() { "idle" } else { &state });
        tracing::info!("tray: Yap's windows stopped: Restart Yap offered");
    });
}

/// Re-apply the update and call items, icon dot and tooltip after an
/// update-status change (updates.rs) or a call-detection change
/// (meeting_detect.rs), for the current pipeline state. Main thread, like
/// [`update_tray`].
pub fn refresh(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(tray) = handle.tray_by_id(TRAY_ID) {
            let _ = tray.set_tooltip(Some(tooltip()));
        }
        let state = LAST_STATE.lock().unwrap_or_else(|p| p.into_inner()).clone();
        let mut guard = MENUS.lock().unwrap_or_else(|p| p.into_inner());
        apply(&handle, &mut guard, if state.is_empty() { "idle" } else { &state });
    });
}

/// The body of [`update_tray`] / [`refresh`]: main thread, under the menu lock.
fn apply(app: &AppHandle, guard: &mut Option<MenuCache>, state: &str) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };

    // Icon: `yap-state` repeats states; only touch the tray when it changed.
    {
        let badge = badge();
        let key = format!("{state}|{badge:?}");
        let mut last = LAST_ICON_STATE.lock().unwrap_or_else(|p| p.into_inner());
        if *last != key {
            let _ = tray.set_icon(Some(state_icon(state, badge)));
            tracing::debug!(icon = %key, "tray: icon updated");
            *last = key;
        }
    }

    let recording = matches!(state, "recording" | "processing" | "processing-slow");

    if guard.is_none() {
        match (build_menu(app, "idle"), build_menu(app, "recording")) {
            (Ok(idle), Ok(rec)) => {
                *guard = Some(MenuCache {
                    idle,
                    recording: rec,
                    idle_key: idle_menu_key(),
                    // Force the install below by claiming the opposite menu.
                    showing_recording: !recording,
                });
            }
            _ => return,
        }
    }
    let cache = guard.as_mut().expect("just initialised");

    // Stale idle menu (model switched/downloaded/deleted, update item
    // changed) → rebuild it once.
    if !recording {
        let key = idle_menu_key();
        if cache.idle_key != key {
            if let Ok(menu) = build_menu(app, "idle") {
                tracing::debug!(menu = %key, "tray: idle menu rebuilt");
                cache.idle = menu;
                cache.idle_key = key;
                cache.showing_recording = true; // force reinstall below
            }
        }
    }

    // The next meeting's countdown ("in 12 min" → "in 11 min"): the item's
    // text, in place.
    if let Some((id, label)) = crate::calendar::tray_item() {
        if let Some(item) = cache.idle.get(&id).and_then(|k| k.as_menuitem().cloned()) {
            if item.text().ok().as_deref() != Some(label.as_str()) {
                let _ = item.set_text(label);
            }
        }
    }

    if cache.showing_recording != recording {
        let menu = if recording {
            cache.recording.clone()
        } else {
            cache.idle.clone()
        };
        let _ = tray.set_menu(Some(menu));
        cache.showing_recording = recording;
    }
}
