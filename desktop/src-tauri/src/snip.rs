//! **Snip to Chat**: drag a box over any screen, and the image goes into
//! Chat for the selected AI model (docs/architecture/snip.md).
//!
//! **How it starts**: the snip shortcut (Win+Alt+S by default, Settings →
//! Shortcuts; `input_hook.rs`), ✂ on the Yap bar, the tray's "Snip to
//! Chat", Chat's + menu, or saying "snip" ("snip it", "take a snip",
//! "screenshot", "take a screenshot") as a whole dictation or Voice
//! Assistant question ([`is_snip_phrase`], `pipeline.rs`; "Say 'snip' to
//! take a screenshot", on by default). Pressing the shortcut again while
//! the overlay is up cancels it. Not during a dictation (the bar says
//! "Finish the dictation first").
//!
//! **What happens** ([`start`], on its own thread): Yap's windows leave the
//! capture (`capture::for_snip`: WDA_EXCLUDEFROMCAPTURE for the moment of
//! the capture, so no Yap window is in the shot), every monitor is captured
//! at once (`snip/capture.rs`: Windows.Graphics.Capture, FP16 converted
//! with the SDR white level on an HDR monitor, GDI as the fallback), and the
//! native overlay comes up over the frozen pictures (`snip/overlay.rs`), one
//! window per monitor at native pixels. **Release = done**: the box is cut
//! out of its monitor's frame (`snip/geom.rs`), saved as a PNG in
//! `<data>/chat-images/` (`snip/images.rs`), and the main window comes up
//! on Chat with it in the message box (`yap-snip`): in the conversation
//! Chat was showing, if the main window was on screen on one; else a new
//! chat. Nothing is ever sent by itself. Esc, right-click or the shortcut
//! again cancel, and the focus goes back to the app you were in.
//!
//! **Then** (2026-10-25): the snip waits in Chat's box, kept in Rust
//! ([`waiting`]) so a question asked out loud takes it too; it's on the
//! clipboard as well ("Copy every snip to the clipboard", `snip_copy`), off
//! the overlay's and Chat's way; and after a spoken "snip" Yap listens for
//! the question by itself ([`listens_after`], "Then listen for my
//! question", `snip_listen`).
//!
//! **To the model**: a copy fitted to the provider's size limit is made in
//! the background as the image lands ([`images::prepare`]), so Send is
//! instant; the turn carries it as an `image_url` part ([`turn`]). Which
//! models read images, and the one-click switch to one that can: [`vision`].
//!
//! **Timings on the maintainer's PC** (`yap.exe snip-dump`, an optimised
//! build, two 2560×1440 monitors, one HDR at 240 nits): every monitor
//! captured in ~26 ms (the FP16 conversion 1.5 ms of it), the overlay up
//! ~23 ms after: **~50–60 ms from the shortcut to the overlay**; the
//! Direct3D device (~120 ms) is made in the background at launch.
//!
//! Logs say counts, sizes and timings only — never a window, an app, a
//! pixel or a path.

pub mod attach;
pub mod capture;
pub mod copy_save;
#[cfg(debug_assertions)]
pub mod dump;
pub mod geom;
pub mod hdr;
pub mod images;
pub mod ocr;
pub mod overlay;
pub mod pick;
pub mod thumbs;
pub mod tray;
pub mod turn;
pub mod vision;
pub mod waiting;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use capture::{Frame, Method};
use geom::Rect;

/// The page event: a snip landed (`{ image, conversationId }`).
pub const EVENT: &str = "yap-snip";

/// Where a snip was asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    Shortcut,
    Bar,
    Tray,
    Voice,
    Chat,
}

impl Origin {
    pub fn parse(s: Option<&str>) -> Origin {
        match s {
            Some("bar") => Origin::Bar,
            Some("tray") => Origin::Tray,
            Some("voice") => Origin::Voice,
            Some("chat") => Origin::Chat,
            _ => Origin::Shortcut,
        }
    }
}

/// A snip under way: its frozen pictures until it ends.
struct Snip {
    generation: u64,
    frames: Vec<Frame>,
    /// The conversation it goes to (`None`: a new chat).
    conversation: Option<u64>,
    /// The window to give the focus back to on a cancel.
    foreground: isize,
    started: Instant,
    origin: Origin,
    /// Choosing what to record (`recording.rs`), not a snip.
    record: bool,
}

static BUSY: AtomicBool = AtomicBool::new(false);
static GENERATION: AtomicU64 = AtomicU64::new(0);
static CURRENT: Mutex<Option<Snip>> = Mutex::new(None);

/// How the last snip went (the e2e suite and the robot tests read it).
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Last {
    /// "snipped" | "cancelled" | "failed" | "refused".
    pub outcome: String,
    pub reason: String,
    pub monitors: usize,
    pub hdr_monitors: usize,
    /// The monitors snipped over (where, how big, HDR): the robot tests
    /// put their swatches on each.
    pub screens: Vec<capture::Monitor>,
    /// How each monitor was captured.
    pub methods: Vec<Method>,
    pub capture_ms: f64,
    /// From the request to the overlay on screen.
    pub overlay_ms: f64,
    /// From the release to the image saved.
    pub save_ms: f64,
    pub focused: bool,
    /// The (last) picture kept for Chat, or put on the bar's tray.
    pub image: Option<crate::chat::chats::ChatImage>,
    /// **Every picture that went to Chat, in order**: the shots that waited on
    /// the bar (Shift held as you let go: `tray.rs`), then this one; `image`
    /// is the last. A shot put on the tray: just it.
    pub images: Vec<crate::chat::chats::ChatImage>,
    pub conversation_id: Option<u64>,
    /// What was taken: "box" | "monitor" | "window".
    pub kind: Option<overlay::Kind>,
    /// What it was for: "chat" | "copy" | "save" | "keep" (the bar's tray).
    pub action: Option<overlay::Action>,
    /// What was taken, in virtual-desktop pixels.
    pub rect: Option<Rect>,
    /// The picture's size (a copy or a save: there's no `image` then).
    pub size: Option<(u32, u32)>,
    /// The windows a click could pick (how many).
    pub windows: usize,
    /// A snip to Chat that's on the clipboard too ("Copy every snip to the
    /// clipboard").
    pub copied: bool,
    /// After a spoken "snip": a Voice Assistant question started by itself
    /// ("Then listen for my question", [`listens_after`]).
    pub listened: bool,
}

static LAST: Mutex<Option<Last>> = Mutex::new(None);

fn set_last(last: Last) {
    *LAST.lock().unwrap_or_else(|p| p.into_inner()) = Some(last);
}

/// Change the last snip's record (what happened after it landed).
fn update_last(f: impl FnOnce(&mut Last)) {
    if let Some(last) = LAST.lock().unwrap_or_else(|p| p.into_inner()).as_mut() {
        f(last);
    }
}

/// The page event: a snip that went to Chat is on the clipboard too
/// (`{id}`): the box says "Copied · Ctrl+V to paste it anywhere".
pub const COPIED_EVENT: &str = "yap-snip-copied";

/// **After a spoken "snip"**, does Yap listen for the question by itself
/// ("Then listen for my question")? Only for a snip started by voice that
/// landed in Chat (not cancelled, copied or saved), with the setting on,
/// and never while the Voice Assistant is off (a meeting records or a call
/// is on: the snip just waits in the box then). Pure.
pub fn listens_after(origin: Origin, landed: bool, setting: bool, assistant_off: bool) -> bool {
    origin == Origin::Voice && landed && setting && !assistant_off
}

pub fn last() -> Option<Last> {
    LAST.lock().unwrap_or_else(|p| p.into_inner()).clone()
}

/// What a test run captures instead of the screen (`e2e.rs`): fake
/// monitors' frames. Never read in a real run.
static FAKE: Mutex<Option<Vec<Frame>>> = Mutex::new(None);

/// …and the windows a click can pick on them (virtual-desktop pixels,
/// topmost first).
static FAKE_WINDOWS: Mutex<Vec<Rect>> = Mutex::new(Vec::new());

/// Debug builds, test mode: the next snip "captures" these frames, with
/// these windows on them.
#[cfg(debug_assertions)]
pub fn set_fake_frames(frames: Vec<Frame>, windows: Vec<Rect>) {
    *FAKE.lock().unwrap_or_else(|p| p.into_inner()) = Some(frames);
    *FAKE_WINDOWS.lock().unwrap_or_else(|p| p.into_inner()) = windows;
}

/// Whether this run snips fake monitors (test mode, not the robot tests,
/// which capture the real screen).
pub(crate) fn faking() -> bool {
    crate::shell::e2e::active() && !crate::shell::realtest::on()
}

/// A test run's fake monitors and windows (`e2e_snip`), taken: what the
/// Voice Assistant's look at the window in front captures in a test run
/// (`chat/assistant/screen.rs`). `None` outside one, or none set.
pub(crate) fn take_fake() -> Option<(Vec<Frame>, Vec<Rect>)> {
    if !faking() {
        return None;
    }
    let frames = FAKE.lock().unwrap_or_else(|p| p.into_inner()).take()?;
    let windows = std::mem::take(&mut *FAKE_WINDOWS.lock().unwrap_or_else(|p| p.into_inner()));
    Some((frames, windows))
}

// ---- saying "snip" ------------------------------------------------------------------------

/// Whether a whole dictation (or Voice Assistant question) asks for a snip:
/// "snip", "snip it", "snip this", "take a snip", "screenshot", "take a
/// screenshot", "screen shot", with "please" or the punctuation a
/// transcript adds allowed around it. Only the whole utterance counts: "snip
/// the ends off" or "take a screenshot of the error and send it" are
/// dictated as they are. Pure.
pub fn is_snip_phrase(text: &str) -> bool {
    let words: Vec<String> = text
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .filter(|w| !w.is_empty())
        .map(|w| w.to_lowercase())
        .collect();
    let mut w: Vec<&str> = words.iter().map(String::as_str).collect();
    // Politeness either side.
    if w.first() == Some(&"please") {
        w.remove(0);
    }
    if w.last() == Some(&"please") {
        w.pop();
    }
    matches!(
        w.as_slice(),
        ["snip"]
            | ["snip", "it"]
            | ["snip", "this"]
            | ["take", "a", "snip"]
            | ["screenshot"]
            | ["take", "a", "screenshot"]
            | ["screen", "shot"]
            | ["take", "a", "screen", "shot"]
    )
}

// ---- starting -------------------------------------------------------------------------------

/// The window in front now (a cancel gives the focus back to it).
#[cfg(windows)]
fn foreground() -> isize {
    unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow().0 as isize }
}
#[cfg(not(windows))]
fn foreground() -> isize {
    0
}

#[cfg(windows)]
fn give_focus_back(hwnd: isize) {
    // (A test run moves no focus; the robot tests' snips do, to the test's
    // own window it came from.)
    if hwnd == 0 || faking() {
        return;
    }
    use windows::Win32::Foundation::HWND;
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(HWND(hwnd as *mut _));
    }
}
#[cfg(not(windows))]
fn give_focus_back(_hwnd: isize) {}

/// Which conversation a snip goes to: the one Chat shows, when the main
/// window is on screen on one; else a new chat (`None`). Window getters:
/// never under a lock.
fn chat_target(app: &AppHandle) -> Option<u64> {
    let (visible, _) = crate::notices::policy::window_view(app);
    match crate::chat::assistant::chat_viewing() {
        crate::chat::assistant::Viewing::Conversation(id) if visible => Some(id),
        _ => None,
    }
}

/// Start a snip (or, with one up, cancel it: the shortcut again). Returns
/// at once; the work runs on its own thread.
pub fn start(app: &AppHandle, origin: Origin) {
    start_for(app, origin, false);
}

/// [`start`], or (`record`) the same overlay to choose what to record:
/// letting go hands the box, the monitor or the window to `recording.rs`
/// instead of cutting a picture.
pub fn start_for(app: &AppHandle, origin: Origin, record: bool) {
    if overlay::is_open() {
        cancel("the shortcut again");
        return;
    }
    if BUSY.swap(true, Ordering::SeqCst) {
        return; // already capturing
    }
    let app = app.clone();
    let spawned = std::thread::Builder::new().name("snip".into()).spawn(move || {
        if let Err(e) = run(&app, origin, record) {
            tracing::warn!("snip: couldn't take it ({e})");
            set_last(Last { outcome: "failed".into(), reason: e.clone(), ..Default::default() });
            crate::notices::alert::snip_failed(&app, &e);
            BUSY.store(false, Ordering::SeqCst);
        }
    });
    if spawned.is_err() {
        BUSY.store(false, Ordering::SeqCst);
    }
}

/// The overlay up is choosing what to record (`recording.rs`), not a snip.
pub fn choosing_to_record() -> bool {
    CURRENT.lock().unwrap_or_else(|p| p.into_inner()).as_ref().is_some_and(|s| s.record)
}

/// Cancel the snip under way (the shortcut again, Esc through the hook).
pub fn cancel(why: &'static str) {
    if overlay::is_open() {
        overlay::close_because(why);
    }
}

fn run(app: &AppHandle, origin: Origin, record: bool) -> Result<(), String> {
    let started = Instant::now();
    // Not over a dictation: one thing at a time. (A spoken "snip" ends its
    // own dictation first.)
    if origin != Origin::Voice && crate::dictation::pipeline::dictation_state().1 {
        tracing::info!("snip: not during a dictation");
        set_last(Last { outcome: "refused".into(), reason: "dictating".into(), ..Default::default() });
        crate::notices::alert::snip_dictating(app);
        BUSY.store(false, Ordering::SeqCst);
        return Ok(());
    }
    // The tray's menu fades out first (it'd be in the shot).
    if origin == Origin::Tray && !faking() {
        std::thread::sleep(std::time::Duration::from_millis(220));
    }
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let foreground = foreground();
    let conversation = chat_target(app);

    // The frozen pictures: fake monitors in a test run, else every real one
    // with Yap's own windows left out for the moment of the capture.
    let (frames, capture_ms) = if faking() {
        let frames = FAKE.lock().unwrap_or_else(|p| p.into_inner()).take().ok_or("no fake monitors set (e2e_snip)")?;
        (frames, 0.0)
    } else {
        let monitors = capture::monitors();
        if monitors.is_empty() {
            return Err("No monitors found".into());
        }
        crate::calls::capture::for_snip(app, true);
        let (results, timings) = capture::capture(&monitors, capture::Force::Auto);
        crate::calls::capture::for_snip(app, false);
        let frames: Vec<Frame> = results.into_iter().filter_map(Result::ok).collect();
        if frames.is_empty() {
            return Err("Windows didn't let Yap capture the screen".into());
        }
        (frames, timings.total_ms)
    };
    let hdr_monitors = frames.iter().filter(|f| f.monitor.hdr).count();
    let methods: Vec<Method> = frames.iter().map(|f| f.method).collect();
    // An HDR monitor only GDI could read: its colours may be washed out.
    if frames.iter().any(|f| f.monitor.hdr && f.method == Method::Gdi) {
        tracing::info!("snip: an HDR monitor was captured with GDI (colours may be washed out)");
    }

    // The overlay: the monitor under the cursor takes the focus.
    let rects: Vec<Rect> = frames.iter().map(|f| Rect::new(f.monitor.x, f.monitor.y, f.monitor.width as i32, f.monitor.height as i32)).collect();
    let focus = overlay::cursor().and_then(|(x, y)| geom::monitor_at(&rects, x, y)).unwrap_or(0);
    // The windows a click can pick: as they were at the capture (rects only).
    let windows = if faking() {
        FAKE_WINDOWS.lock().unwrap_or_else(|p| p.into_inner()).clone()
    } else {
        pick::windows_on_screen(&geom::desktop(&rects))
    };
    let window_count = windows.len();
    let screens: Vec<overlay::Screen> = frames
        .iter()
        .map(|f| overlay::Screen { monitor: f.monitor.clone(), width: f.width, height: f.height, bgra: Arc::new(f.bgra.clone()) })
        .collect();
    let monitors = frames.len();
    *CURRENT.lock().unwrap_or_else(|p| p.into_inner()) =
        Some(Snip { generation, frames, conversation, foreground, started, origin, record });
    let done_app = app.clone();
    // (The shots waiting on the bar, Shift held as you let go before: the hint and label say how many.)
    let opts = overlay::Options { focus, interactive: !faking(), hidden: faking(), windows, waiting: if record { 0 } else { tray::count() }, record };
    let shown = overlay::open(
        screens,
        opts,
        Box::new(move |outcome| {
            let app = done_app.clone();
            // Off the overlay's thread: saving and showing Chat take a moment.
            std::thread::spawn(move || finish(&app, generation, outcome));
        }),
    );
    let shown = match shown {
        Ok(s) => s,
        Err(e) => {
            CURRENT.lock().unwrap_or_else(|p| p.into_inner()).take();
            return Err(e);
        }
    };
    // Esc cancels through Yap's keyboard hook too (if Windows kept the
    // focus from the overlay).
    crate::dictation::input_hook::snip_escape(overlay::is_open());
    let overlay_ms = started.elapsed().as_secs_f64() * 1000.0;
    tracing::info!(
        monitors,
        hdr = hdr_monitors,
        capture_ms = capture_ms.round() as u64,
        overlay_ms = overlay_ms.round() as u64,
        focused = shown.focused,
        origin = ?origin,
        "snip: the overlay is up"
    );
    let screens_seen: Vec<capture::Monitor> = CURRENT
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .as_ref()
        .map(|s| s.frames.iter().map(|f| f.monitor.clone()).collect())
        .unwrap_or_default();
    set_last(Last {
        outcome: "selecting".into(),
        monitors,
        hdr_monitors,
        screens: screens_seen,
        methods,
        capture_ms,
        overlay_ms,
        focused: shown.focused,
        conversation_id: conversation,
        windows: window_count,
        ..Default::default()
    });
    Ok(())
}

/// The overlay closed: save the box and hand it to Chat, or give the focus
/// back.
fn finish(app: &AppHandle, generation: u64, outcome: overlay::Outcome) {
    crate::dictation::input_hook::snip_escape(false);
    let snip = {
        let mut current = CURRENT.lock().unwrap_or_else(|p| p.into_inner());
        match current.take() {
            Some(s) if s.generation == generation => Some(s),
            other => {
                *current = other;
                None
            }
        }
    };
    BUSY.store(false, Ordering::SeqCst);
    let Some(snip) = snip else { return };
    let mut last = last().unwrap_or_default();
    // Choosing what to record: the recording starts on what was lit, the
    // app you were in back in front first.
    if snip.record {
        match outcome {
            overlay::Outcome::Cancelled(why) => {
                tracing::info!(why, "recording: choosing cancelled");
                give_focus_back(snip.foreground);
                last.outcome = "cancelled".into();
                last.reason = why.into();
                set_last(last);
            }
            overlay::Outcome::Snipped { rect, kind, .. } => {
                give_focus_back(snip.foreground);
                last.outcome = "recording".into();
                last.kind = Some(kind);
                last.rect = Some(rect);
                set_last(last);
                let monitors: Vec<capture::Monitor> = snip.frames.iter().map(|f| f.monitor.clone()).collect();
                crate::recording::begin(app, rect, kind, monitors, snip.conversation, snip.origin);
            }
        }
        return;
    }
    match outcome {
        overlay::Outcome::Cancelled(why) => {
            tracing::info!(why, "snip: cancelled");
            give_focus_back(snip.foreground);
            last.outcome = "cancelled".into();
            last.reason = why.into();
            set_last(last);
        }
        overlay::Outcome::Snipped { rect, kind, action } => {
            let t = Instant::now();
            last.kind = Some(kind);
            last.action = Some(action);
            last.rect = Some(rect);
            // A snip for Chat goes on the clipboard too, once Chat is up (its last picture).
            let mut to_copy: Option<Picture> = None;
            // Where it goes: this snip's chat — or, with shots waiting on the bar, theirs (`tray.rs`).
            let mut conversation = snip.conversation;
            let mut origin = snip.origin;
            let result = cut(&snip, &rect).and_then(|(rgba, w, h)| {
                last.size = Some((w, h));
                match action {
                    // Shift held as you let go: onto the bar's tray, the screen live again for the next.
                    overlay::Action::Keep => Ok(vec![keep(&rgba, w, h)?.0]),
                    overlay::Action::Chat => {
                        let (image, png) = keep(&rgba, w, h)?;
                        // The shots waiting on the bar (Shift held as you let go before), in order, then it.
                        let (mut images, waited_in, waited_from) = tray::take(app);
                        if !images.is_empty() {
                            conversation = waited_in;
                            origin = waited_from.unwrap_or(origin);
                        }
                        to_copy = Some(Picture { rgba, w, h, png });
                        images.push(image);
                        Ok(images)
                    }
                    overlay::Action::Copy => {
                        let png = images::encode_png(&rgba, w, h, true)?;
                        copy_save::copy(&rgba, w, h, &png)?;
                        crate::notices::alert::snip_copied(app, w, h);
                        Ok(Vec::new())
                    }
                    overlay::Action::Save => {
                        let png = images::encode_png(&rgba, w, h, false)?;
                        // The dialog comes up now: the overlay is gone.
                        if let Some(path) = copy_save::save(app, &png, None)? {
                            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                            crate::notices::alert::snip_saved(app, &name);
                        }
                        Ok(Vec::new())
                    }
                }
            });
            match result {
                Ok(images) => {
                    last.save_ms = t.elapsed().as_secs_f64() * 1000.0;
                    let (w, h) = last.size.unwrap_or_default();
                    tracing::info!(
                        w,
                        h,
                        kind = ?kind,
                        action = ?action,
                        shots = images.len().max(1),
                        ms = last.save_ms.round() as u64,
                        total_ms = snip.started.elapsed().as_millis() as u64,
                        "snip: taken"
                    );
                    last.outcome = "snipped".into();
                    last.image = images.last().cloned();
                    last.images = images.clone();
                    last.conversation_id = conversation;
                    set_last(last);
                    if action == overlay::Action::Keep {
                        // On the bar's tray: back to the app you were in, for the next.
                        if let Some(image) = images.into_iter().next() {
                            tray::add(app, image, snip.conversation, snip.origin);
                        }
                        give_focus_back(snip.foreground);
                    } else if images.is_empty() {
                        // Copied or saved: back to the app you were in.
                        give_focus_back(snip.foreground);
                    } else {
                        hand_to_chat(app, images, conversation, origin, to_copy);
                    }
                }
                Err(e) => {
                    tracing::warn!("snip: couldn't keep it ({e})");
                    last.outcome = "failed".into();
                    last.reason = e.clone();
                    set_last(last);
                    crate::notices::alert::snip_failed(app, &e);
                    give_focus_back(snip.foreground);
                }
            }
        }
    }
}

/// What was taken, as RGBA: a box on one monitor cut from that monitor's
/// frame (at the frame's own resolution); one across monitors put
/// together from each (`geom::compose_rgba`).
fn cut(snip: &Snip, rect: &Rect) -> Result<(Vec<u8>, u32, u32), String> {
    cut_frames(&snip.frames, rect)
}

/// [`cut`] from any monitors' frames (the Voice Assistant's window in
/// front, `chat/assistant/screen.rs`, too).
pub(crate) fn cut_frames(frames: &[Frame], rect: &Rect) -> Result<(Vec<u8>, u32, u32), String> {
    let places: Vec<Rect> =
        frames.iter().map(|f| Rect::new(f.monitor.x, f.monitor.y, f.monitor.width as i32, f.monitor.height as i32)).collect();
    if let Some(i) = geom::on_one_monitor(rect, &places) {
        let frame = &frames[i];
        let local = Rect::new(rect.x - frame.monitor.x, rect.y - frame.monitor.y, rect.w, rect.h);
        let r = geom::to_frame(&local, (frame.monitor.width, frame.monitor.height), (frame.width, frame.height));
        if !geom::big_enough(&r) {
            return Err("the box was too small".into());
        }
        return Ok((geom::crop_rgba(&frame.bgra, frame.width, &r), r.w as u32, r.h as u32));
    }
    if !geom::big_enough(rect) || geom::pieces(rect, &places).is_empty() {
        return Err("the box was too small".into());
    }
    let sources: Vec<geom::Source> =
        frames.iter().zip(&places).map(|(f, p)| geom::Source { bgra: &f.bgra, width: f.width, height: f.height, place: *p }).collect();
    Ok((geom::compose_rgba(rect, &sources), rect.w as u32, rect.h as u32))
}

/// A snip's picture: its RGBA and the PNG kept for Chat (what the clipboard
/// gets too).
pub(crate) struct Picture {
    rgba: Vec<u8>,
    w: u32,
    h: u32,
    png: Vec<u8>,
}

/// A picture kept for Chat: a PNG in `chat-images/` (and the PNG).
fn keep(rgba: &[u8], w: u32, h: u32) -> Result<(crate::chat::chats::ChatImage, Vec<u8>), String> {
    keep_as(rgba, w, h, "snip")
}

/// [`keep`], saying where it came from (`source`: "snip", or "window" for
/// the Voice Assistant's look at the window in front).
pub(crate) fn keep_as(rgba: &[u8], w: u32, h: u32, source: &str) -> Result<(crate::chat::chats::ChatImage, Vec<u8>), String> {
    let png = images::encode_png(rgba, w, h, true)?;
    let saved = images::save(&png, w, h)?;
    let image =
        crate::chat::chats::ChatImage { id: saved.id, w: saved.w, h: saved.h, bytes: saved.bytes, source: source.into(), ..Default::default() };
    Ok((image, png))
}

/// The main window up on Chat with the images in its message box, in
/// order (waiting there, `snip/waiting.rs`: one snip's, or the shots that
/// waited on the bar's tray with it), and the copies for the selected model
/// made meanwhile. Then,
/// off this thread: the last picture on the clipboard too ("Copy every snip
/// to the clipboard"), and — a spoken "snip" — the question listened for
/// ([`listens_after`]).
pub(crate) fn hand_to_chat(app: &AppHandle, images: Vec<crate::chat::chats::ChatImage>, conversation: Option<u64>, origin: Origin, picture: Option<Picture>) {
    let Some(image) = images.last().cloned() else { return };
    let cfg = crate::config::load();
    if let Ok((base_url, _key, _model, provider, _p, _t)) = crate::chat::turn::resolve_chat_endpoint(&cfg) {
        let here = crate::ai::ai_model::runs_here(&provider, &base_url);
        // (A screen recording's frames: only a few go, at the send's own size: `recording::for_model`.)
        images::prepare(images.iter().filter(|i| i.video.is_none()).map(|i| i.id.clone()).collect(), images::fit_for(&provider, here));
    }
    let id = image.id.clone();
    waiting::landed(app, conversation, images.clone());
    // (`image`: the last, as a page from before several had it; `images`: all of them.)
    let payload = serde_json::json!({ "image": image, "images": images, "conversationId": conversation, "origin": origin });
    if let Some(main) = app.get_webview_window("settings") {
        let _ = main.emit(EVENT, payload);
    }
    if let Err(e) = crate::shell::window::show_settings(app) {
        tracing::warn!("snip: couldn't bring the main window up ({e})");
    }
    // On the clipboard too, as Windows' Snipping Tool does: the copy's own
    // formats and privacy (out of Win+V history), after Chat is up.
    if let Some(p) = picture.filter(|_| cfg.snip_copy) {
        let app = app.clone();
        let _ = std::thread::Builder::new().name("snip-copy".into()).spawn(move || match copy_save::copy(&p.rgba, p.w, p.h, &p.png) {
            Ok(()) => {
                update_last(|l| l.copied = true);
                let _ = app.emit(COPIED_EVENT, serde_json::json!({ "id": id }));
            }
            Err(e) => tracing::info!("snip: not on the clipboard ({e})"),
        });
    }
    // Said "snip": the question is listened for now, and takes it.
    if listens_after(origin, true, cfg.snip_listen, crate::chat::assistant::is_off()) {
        let started = crate::dictation::pipeline::listen_after_snip(app);
        tracing::info!(started, "snip: listening for the question about it");
        update_last(|l| l.listened = started);
    }
}

// ---- the page's way in ----------------------------------------------------------------------

/// Chat's + menu ("Take a screenshot") and the main window's in-page
/// shortcut fallback (`origin`: "chat" | "shortcut" | "bar" | "tray").
#[tauri::command]
pub fn snip_start(app: AppHandle, origin: Option<String>) {
    start(&app, Origin::parse(origin.as_deref()));
}

/// The copies of these screenshots for the Chat model now (the page asks
/// after a model switch, so Send stays instant).
#[tauri::command]
pub fn chat_images_prepare(ids: Vec<String>) {
    let cfg = crate::config::load();
    if let Ok((base_url, _key, _model, provider, _p, _t)) = crate::chat::turn::resolve_chat_endpoint(&cfg) {
        let here = crate::ai::ai_model::runs_here(&provider, &base_url);
        images::prepare(ids.into_iter().filter(|i| images::is_id(i)).collect(), images::fit_for(&provider, here));
    }
}

/// **A stored picture's PNG by its id**: a chat screenshot's
/// (`chat-images/<id>.png`), or one an agent's step was handed
/// (`agent/<agent id>/<img id>`: `agents/pictures.rs`) — ids only, never a
/// path. `None`: neither, or it's gone.
pub fn stored_png(id: &str) -> Option<Vec<u8>> {
    if images::is_id(id) {
        images::read(id)
    } else {
        crate::agents::pictures::read(id)
    }
}

/// A chat screenshot's "Copy image" (its right-click menu): onto the
/// clipboard, out of Win+V history.
#[tauri::command]
pub async fn chat_image_copy(id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || copy_save::copy_png(&stored_png(&id).ok_or("That screenshot isn't there any more")?)).await.map_err(|e| e.to_string())?
}

/// A chat screenshot's "Save image as…": Windows' Save dialog, in the
/// folder used last. `true` when it was saved (not cancelled).
#[tauri::command]
pub async fn chat_image_save(app: AppHandle, id: String) -> Result<bool, String> {
    let png = stored_png(&id).ok_or("That screenshot isn't there any more")?;
    let parent = app.get_webview_window("settings");
    let saved = tauri::async_runtime::spawn_blocking(move || copy_save::save(&app, &png, parent.as_ref())).await.map_err(|e| e.to_string())??;
    Ok(saved.is_some())
}

/// A model to ask about (`chat_models_read_images`).
#[derive(Debug, Clone, Deserialize)]
pub struct ModelRef {
    pub provider: String,
    pub model: String,
}

/// Which of these models read images (`true`), don't (`false`) or nobody
/// says (`null`): the Chat model picker's and Settings' "Reads images" tag,
/// by the same rules Chat sends by (`vision::reads_images`).
#[tauri::command]
pub fn chat_models_read_images(models: Vec<ModelRef>) -> Vec<Option<bool>> {
    models.iter().take(2000).map(|m| vision::reads_images(&m.provider, &m.model)).collect()
}

/// The chat screenshots folder: where it is, its count and size (Settings
/// → Privacy & data). Yap's own data folder, never Pictures: a snip only
/// lands where the person picks when they save it (Shift, Save image).
#[tauri::command]
pub fn chat_images_usage() -> serde_json::Value {
    let (count, bytes) = images::usage();
    serde_json::json!({ "count": count, "bytes": bytes, "folder": images::dir().to_string_lossy() })
}

/// Settings' **Open folder**: the chat screenshots folder in Explorer (made
/// first if it isn't there yet). Never in a test run.
#[tauri::command]
pub fn chat_images_open_folder(app: AppHandle) -> Result<(), String> {
    let dir = images::dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    if crate::shell::e2e::active() {
        tracing::info!("e2e: not opening the chat screenshots folder");
        return Ok(());
    }
    use tauri_plugin_opener::OpenerExt;
    app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}

/// Settings' **Delete all…**: every chat screenshot gone from this PC, the
/// ones waiting in Chat's box too. The chats stay; their pictures read
/// "Screenshot removed" (`chat_get` marks them gone). Returns how many went.
#[tauri::command]
pub fn chat_images_delete_all(app: AppHandle) -> usize {
    let ids: Vec<String> = std::fs::read_dir(images::dir())
        .map(|entries| {
            entries
                .flatten()
                .filter_map(|e| e.file_name().to_str().and_then(|n| n.strip_suffix(".png")).map(str::to_string))
                .filter(|id| images::is_id(id))
                .collect()
        })
        .unwrap_or_default();
    let gone = images::delete(&ids);
    thumbs::sweep_in(&images::dir());
    // (Every Code chat's copies as files too, and anything in their folders: agents/shots.rs.)
    crate::agents::shots::reset();
    // (Every screen recording's video with its frames: recording.rs.)
    crate::recording::delete_all();
    waiting::chat_waiting_clear(app.clone());
    let _ = app.emit("yap-chat-images-deleted", serde_json::json!({ "count": gone }));
    tracing::info!(images = gone, "snip: every chat screenshot deleted (Settings)");
    gone
}

/// `yapsnip://localhost/<id>` (`http://yapsnip.localhost/<id>` in WebView2;
/// `/img/<id>` too): a chat screenshot's PNG, by id only — anything else
/// is a 404. `?w=<px>&h=<px>`: its thumbnail at that size ([`thumbs`]: made
/// the first time, then kept), or the PNG itself when that isn't one of its
/// sizes; with `&fit=cover`, a tile of that size filled with the picture's
/// middle (`thumbs::get_cover`: a grid of pictures shared into a chat,
/// `chat/shares.rs`), else the PNG. `agent/<agent id>/<img id>`: a
/// picture an agent's step was handed (`agents/pictures.rs`), the same way.
/// Answered off the main thread (`lib.rs`): a thumbnail can take a moment
/// to make.
pub fn serve(request: &tauri::http::Request<Vec<u8>>) -> tauri::http::Response<Vec<u8>> {
    let path = served_id(request.uri().path());
    let id = path.as_str();
    // A screen recording's video (`recording.rs`): the part its player asks for.
    if let Some(rec) = id.strip_prefix("video/") {
        let range = request.headers().get("range").and_then(|v| v.to_str().ok());
        return crate::recording::serve_video(rec, range);
    }
    let size = request.uri().query().and_then(thumb_size);
    let cover = request.uri().query().is_some_and(fills);
    let found = if crate::agents::pictures::parse(id).is_some() {
        size.and_then(|(w, h)| crate::agents::pictures::thumb(id, w, h, cover)).or_else(|| crate::agents::pictures::read(id))
    } else {
        let make = |w, h| if cover { thumbs::get_cover(id, w, h) } else { thumbs::get(id, w, h) };
        let thumb = images::is_id(id).then(|| size.and_then(|(w, h)| make(w, h).ok())).flatten();
        thumb.or_else(|| images::is_id(id).then(|| images::read(id)).flatten())
    };
    let builder = tauri::http::Response::builder().header("Access-Control-Allow-Origin", "*").header("Cache-Control", "no-store");
    match found {
        Some(png) => builder.status(200).header("Content-Type", "image/png").body(png),
        None => builder.status(404).header("Content-Type", "text/plain").body(b"not found".to_vec()),
    }
    .unwrap_or_else(|_| tauri::http::Response::new(Vec::new()))
}

/// The id a request's path names: its `/`s as the page wrote them
/// (`convertFileSrc` sends `agent%2F…`), a leading `img/` gone. Pure.
fn served_id(path: &str) -> String {
    let plain = path.trim_start_matches('/').replace("%2F", "/").replace("%2f", "/");
    plain.strip_prefix("img/").map(str::to_string).unwrap_or(plain)
}

/// `…&fit=cover`: a tile filled with the picture, not the picture contained. Pure.
fn fills(query: &str) -> bool {
    query.split('&').any(|kv| kv == "fit=cover")
}

/// `w=180&h=101` → the thumbnail size asked for. Pure.
fn thumb_size(query: &str) -> Option<(u32, u32)> {
    let mut w = None;
    let mut h = None;
    for (k, v) in query.split('&').filter_map(|kv| kv.split_once('=')) {
        match k {
            "w" => w = v.parse::<u32>().ok(),
            "h" => h = v.parse::<u32>().ok(),
            _ => {}
        }
    }
    Some((w?, h?))
}

/// At launch: the capture device made in the background (the first snip
/// then skips ~120 ms), and old screenshots swept now and once a day.
pub fn init(app: &AppHandle) {
    let cfg = crate::config::load();
    if !crate::shell::e2e::active() && !cfg.snip_hotkey.trim().is_empty() {
        std::thread::Builder::new()
            .name("snip-warm".into())
            .spawn(|| {
                std::thread::sleep(std::time::Duration::from_secs(8));
                capture::warm_up();
            })
            .ok();
    }
    let _ = app;
    std::thread::Builder::new()
        .name("snip-sweep".into())
        .spawn(|| loop {
            std::thread::sleep(std::time::Duration::from_secs(30));
            images::sweep(crate::config::load().chat_image_days);
            // Chat's attached files too (chat/attachments.rs), by "Keep chat files".
            crate::chat::attachments::sweep(crate::config::load().chat_file_days);
            std::thread::sleep(std::time::Duration::from_secs(24 * 60 * 60));
        })
        .ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scheme_serves_a_steps_picture_by_its_two_ids() {
        use base64::Engine as _;
        // The id, however the page's address wrote its slashes.
        assert_eq!(served_id("/img_0123456789abcdef"), "img_0123456789abcdef");
        assert_eq!(served_id("/img/img_0123456789abcdef"), "img_0123456789abcdef");
        assert_eq!(served_id("/img%2Fimg_0123456789abcdef"), "img_0123456789abcdef");
        assert_eq!(served_id("/agent%2Fab12%2Fimg_0123456789abcdef"), "agent/ab12/img_0123456789abcdef");
        // A picture an agent's step was handed: itself, its thumbnail, a tile; nothing else.
        let agent = crate::agents::store::new_id();
        let rgba: Vec<u8> = (0..64u32 * 40).flat_map(|i| [(i % 200) as u8, 80, 120, 255]).collect();
        let handed = crate::ai::claude_code::events::Picture { media_type: "image/png".into(), data: base64::engine::general_purpose::STANDARD.encode(images::encode_png(&rgba, 64, 40, true).unwrap()) };
        let kept = crate::agents::pictures::keep(&agent, &handed).unwrap();
        let get = |tail: &str| serve(&tauri::http::Request::builder().uri(format!("http://yapsnip.localhost/agent%2F{agent}%2F{}{tail}", kept.id)).body(Vec::new()).unwrap());
        let whole = get("");
        assert_eq!((whole.status().as_u16(), images::png_size(whole.body())), (200, Some((64, 40))));
        assert_eq!(whole.headers()["Content-Type"], "image/png");
        assert_eq!(images::png_size(get("?w=32&h=20").body()), Some((32, 20)));
        assert_eq!(images::png_size(get("?w=30&h=20&fit=cover").body()), Some((30, 20)));
        assert_eq!(images::png_size(get("?w=999&h=999").body()), Some((64, 40)), "not one of its sizes: the picture itself");
        assert_eq!(stored_png(&crate::agents::pictures::address(&agent, &kept.id)).as_deref(), Some(whole.body().as_slice()));
        let missing = serve(&tauri::http::Request::builder().uri(format!("http://yapsnip.localhost/agent%2F{agent}%2Fimg_0123456789abcdef")).body(Vec::new()).unwrap());
        assert_eq!(missing.status().as_u16(), 404);
        let path = serve(&tauri::http::Request::builder().uri(format!("http://yapsnip.localhost/agent%2F{agent}%2F..%2Flog.jsonl")).body(Vec::new()).unwrap());
        assert_eq!(path.status().as_u16(), 404);
        assert_eq!(stored_png("agent/../config.json"), None);
    }

    #[test]
    fn saying_snip_takes_one() {
        for yes in [
            "snip",
            "Snip.",
            "Snip!",
            "snip it",
            "Snip it.",
            "Snip this",
            "Take a snip.",
            "take a snip",
            "Screenshot.",
            "screenshot",
            "Take a screenshot.",
            "Take a screen shot",
            "Screen shot.",
            "Please snip it.",
            "Take a screenshot, please.",
            "  SNIP  ",
        ] {
            assert!(is_snip_phrase(yes), "{yes:?}");
        }
    }

    #[test]
    fn snip_inside_a_sentence_is_dictated() {
        for no in [
            "",
            "snip the ends off",
            "Snip the ends off the beans.",
            "take a screenshot of the error and send it to Sam",
            "screenshots",
            "a snippet",
            "snippet",
            "snipe",
            "I took a screenshot",
            "can you take a screenshot",
            "snip snip",
            "screenshot it please now",
            "please",
        ] {
            assert!(!is_snip_phrase(no), "{no:?}");
        }
    }

    #[test]
    fn a_spoken_snip_that_landed_listens_for_its_question() {
        // Said "snip", landed in Chat, the setting on, no meeting: listens.
        assert!(listens_after(Origin::Voice, true, true, false));
        // During a meeting or a call the Voice Assistant is off: it waits in the box.
        assert!(!listens_after(Origin::Voice, true, true, true));
        // Cancelled (Esc), copied or saved: it never landed.
        assert!(!listens_after(Origin::Voice, false, true, false));
        // "Then listen for my question" off.
        assert!(!listens_after(Origin::Voice, true, false, false));
        // Not said: the shortcut, the bar, the tray, Chat's +.
        for origin in [Origin::Shortcut, Origin::Bar, Origin::Tray, Origin::Chat] {
            assert!(!listens_after(origin, true, true, false), "{origin:?}");
        }
    }

    #[test]
    fn a_thumbnail_is_asked_for_by_its_size() {
        assert_eq!(thumb_size("w=180&h=101"), Some((180, 101)));
        assert_eq!(thumb_size("h=101&w=180&v=2"), Some((180, 101)));
        assert_eq!(thumb_size("w=180"), None);
        assert_eq!(thumb_size("w=200&h=150&fit=cover"), Some((200, 150)));
        assert!(fills("w=200&h=150&fit=cover") && !fills("w=200&h=150") && !fills("fit=covers"));
        assert_eq!(thumb_size("w=-1&h=2"), None);
        assert_eq!(thumb_size(""), None);
    }

    #[test]
    fn origins_read_from_the_page() {
        assert_eq!(Origin::parse(Some("chat")), Origin::Chat);
        assert_eq!(Origin::parse(Some("bar")), Origin::Bar);
        assert_eq!(Origin::parse(None), Origin::Shortcut);
        assert_eq!(Origin::parse(Some("anything")), Origin::Shortcut);
    }
}
