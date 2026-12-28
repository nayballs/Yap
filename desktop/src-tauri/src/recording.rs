//! **Record the screen into Chat** (docs/architecture/recording.md): a
//! box, a window or a whole screen recorded as a video that plays in Chat,
//! with the frames a model sees of it.
//!
//! **How it starts**: the record shortcut (Win+Alt+V by default, "V for
//! video": Win+Alt+R is the Xbox Game Bar's; Settings → Shortcuts), Chat's +
//! menu ("Record the screen") or the tray. Snip's own overlay comes up to
//! choose what (`snip::start_for(…, record)`: drag a box, click for the
//! whole screen, Space for a window), and letting go starts the recording
//! ([`begin`]) — the app you were in back in front, a red border round what's
//! recorded (kept out of the video), "● Recording 0:12 ■" on the Yap bar.
//! The shortcut again, ■ on the bar or the tray's "Stop recording" stops it
//! ([`stop`]); so do [`LIMIT`], or the capture ending by itself.
//!
//! **What's kept**: the video (`<data>/chat-videos/<id>.mp4`, H.264 by
//! Windows' own encoder, `recording/encode.rs`), and the frames a model sees
//! (`recording/frames.rs`): a still each time the picture changed, looked at
//! every half second, each kept as an ordinary chat screenshot
//! (`chat-images/`, source "recording") that names its recording
//! (`ChatImage::video`) and its moment (`ChatImage::at_ms`). So everything a
//! screenshot does, a recording's frames do — the message box, the send, a
//! plain chat's model, a Code chat's Claude Code session (pictures and
//! files), the sweep, a conversation's delete — and the page draws them as
//! the one video ([`Meta`], `video/<id>` on the `yapsnip` scheme,
//! [`serve_video`]). An older Yap reading the chats sees the frames as
//! screenshots.
//!
//! A test run records nothing real: made-up pages and a fixture video
//! (`capture::start_fake`). Logs: sizes, counts and timings only.

pub mod capture;
pub mod clicks;
#[cfg(debug_assertions)]
pub mod dump;
#[cfg(debug_assertions)]
pub mod replay;
pub mod encode;
pub mod frames;
pub mod voice;

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use crate::chat::chats::ChatImage;
use crate::snip::geom::Rect;
use crate::snip::overlay::Kind;

/// The recordings' folder in Yap's data.
pub const FOLDER: &str = "chat-videos";
/// The longest recording: it stops by itself then and goes into Chat.
pub const LIMIT: Duration = Duration::from_secs(15 * 60);
/// The most recording frames a plain chat's model gets with one question,
/// shared between its recordings (each spread over its own:
/// `frames::pick_for_model`). 12 Dec 2026: two recordings at 24 each made
/// 48 full-size pictures, a minute to make ready and too much to send.
pub const MODEL_FRAMES: usize = 16;
/// The most recording frames a Code chat's Claude Code gets as pictures
/// with one message, shared between its recordings; every frame is a file
/// it can read as well.
pub const CODE_PICTURES: usize = 12;
/// The pages' event: where a recording is (`{ phase, since }`).
pub const EVENT: &str = "yap-recording";
/// The made-up video a test run's recording keeps (pages turning, nothing
/// of anyone's screen).
#[cfg(debug_assertions)]
const FIXTURE: &[u8] = include_bytes!("recording/fixtures/pages.mp4");

/// A recording's id: `rec_` + 16 lowercase hex digits.
pub fn is_id(id: &str) -> bool {
    id.len() == 20 && id.starts_with("rec_") && id[4..].bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn new_id() -> String {
    format!("rec_{}", &crate::snip::images::new_id()[4..])
}

/// Yap's own recordings folder: every recording's details (`<id>.json`),
/// and its video unless "Where recordings go" names another folder.
pub fn dir() -> PathBuf {
    crate::config::data_dir().join(FOLDER)
}

/// Where a new recording's video goes: the folder Settings names (made if
/// it isn't there), else Yap's own ([`dir`]).
pub fn video_dir() -> PathBuf {
    let chosen = crate::config::load().recording_dir;
    let chosen = chosen.trim();
    if !chosen.is_empty() {
        let p = PathBuf::from(chosen);
        if p.is_absolute() && std::fs::create_dir_all(&p).is_ok() {
            return p;
        }
    }
    dir()
}

/// Recording `id`'s video (`None`: not an id): where its details say it was
/// made (a folder Settings named then), else in Yap's own folder.
pub fn video_path(id: &str) -> Option<PathBuf> {
    if !is_id(id) {
        return None;
    }
    let named = meta(id).and_then(|m| m.video).map(PathBuf::from).filter(|p| own_video(p, id));
    Some(named.unwrap_or_else(|| dir().join(format!("{id}.mp4"))))
}

/// Is `p` recording `id`'s own video file (`<id>.mp4`)? Never another file,
/// whatever a details file says. Pure.
pub fn own_video(p: &std::path::Path, id: &str) -> bool {
    p.is_absolute() && p.file_name().and_then(|n| n.to_str()) == Some(&format!("{id}.mp4"))
}

fn meta_path(id: &str) -> Option<PathBuf> {
    is_id(id).then(|| dir().join(format!("{id}.json")))
}

/// One of a recording's frames: its chat screenshot and its moment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameRef {
    pub image: String,
    pub t_ms: u64,
    /// "burst" | "click" | "" ([`frames::Kept::mark`]).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mark: String,
    /// Its look, as hex ([`frames::look`]): which frames differ most.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub look: String,
}

/// A contact sheet of the recording: its chat screenshot and the moments
/// of its first and last tile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SheetRef {
    pub image: String,
    pub from_ms: u64,
    pub to_ms: u64,
}

/// A click while recording, in the frames' pixels, on their clock.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Click {
    pub t_ms: u64,
    pub button: String,
    pub x: u32,
    pub y: u32,
    /// "claude": Claude's own (computer use); empty: the person's.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub by: String,
}

/// What was recorded and at what scale, so a frame's pixels map back to the
/// screen: the box (physical pixels) on its screen, and the frames' size.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Captured {
    pub box_w: u32,
    pub box_h: u32,
    pub box_x: i32,
    pub box_y: i32,
    pub screen_w: u32,
    pub screen_h: u32,
    pub scale: f32,
    pub frame_w: u32,
    pub frame_h: u32,
}

/// The line saying what was recorded, for a model. Pure.
pub fn captured_line(c: &Captured) -> String {
    let scaling = if (c.scale - 1.0).abs() > 0.01 { format!(", Windows scaling {}%", (c.scale * 100.0).round()) } else { String::new() };
    let frames = if (c.frame_w, c.frame_h) == (c.box_w, c.box_h) {
        "frames at full size".to_string()
    } else {
        format!("frames and video at {} × {}", c.frame_w, c.frame_h)
    };
    // A box smaller than its screen (12 Dec 2026: a popup above the box came
    // in as a strip at its edge, and Claude didn't know why): said.
    let part = if c.box_w < c.screen_w || c.box_h < c.screen_h {
        " Only that box is in the recording: what showed elsewhere on the screen (a popup above it, say) isn't."
    } else {
        ""
    };
    format!(
        "Recorded a {} × {} box at ({}, {}) of a {} × {} screen{scaling}; {frames}; positions are frame pixels.{part}",
        c.box_w, c.box_h, c.box_x, c.box_y, c.screen_w, c.screen_h
    )
}

/// A recording, beside its video (`<id>.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Meta {
    pub id: String,
    pub duration_ms: u64,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub bytes: u64,
    /// "box" | "monitor" | "window": what was chosen.
    #[serde(default)]
    pub kind: String,
    pub frames: Vec<FrameRef>,
    #[serde(default)]
    pub created_ms: u64,
    /// The video's own file, when it went to a folder Settings named.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video: Option<String>,
    /// What the person said while recording, on the frames' clock.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub said: Vec<voice::Said>,
    /// Contact sheets of every frame kept (16 a sheet).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sheets: Vec<SheetRef>,
    /// The person's clicks while recording.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clicks: Vec<Click>,
    /// What was recorded, at what scale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub captured: Option<Captured>,
}

/// Recording `id`'s details, if it's kept.
pub fn meta(id: &str) -> Option<Meta> {
    let text = std::fs::read_to_string(meta_path(id)?).ok()?;
    serde_json::from_str(&text).ok()
}

fn unix_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

// ---- where a recording is --------------------------------------------------------------

/// A recording under way.
struct Active {
    id: String,
    generation: u64,
    running: capture::Running,
    collector: std::thread::JoinHandle<Vec<KeptFrame>>,
    since: u64,
    conversation: Option<u64>,
    origin: crate::snip::Origin,
    kind: Kind,
    /// Claude's, for this chat (`computer/record.rs`).
    claude: Option<Option<u64>>,
    /// What you say while recording (`recording/voice.rs`), the person's only.
    voice: Option<voice::Narration>,
    /// What's recorded (clicks are mapped into its frames), and since when.
    target: capture::Target,
    t0: std::time::Instant,
    captured: Option<Captured>,
}

enum Phase {
    Idle,
    Recording(Box<Active>),
    /// Stopped, the video being finished and handed to Chat.
    Saving,
}

static PHASE: Mutex<Phase> = Mutex::new(Phase::Idle);
static GENERATION: AtomicU64 = AtomicU64::new(0);

fn phase() -> std::sync::MutexGuard<'static, Phase> {
    PHASE.lock().unwrap_or_else(|p| p.into_inner())
}

/// Is the screen being recorded (the tray's item, the shortcut)?
pub fn recording() -> bool {
    matches!(*phase(), Phase::Recording(_))
}

/// Where a recording is, for the pages and the tests: `{ phase: "idle" |
/// "choosing" | "recording" | "saving", since }`.
pub fn state() -> serde_json::Value {
    let (name, since, id) = match &*phase() {
        Phase::Idle if crate::snip::overlay::is_open() && crate::snip::choosing_to_record() => ("choosing", None, None),
        Phase::Idle => ("idle", None, None),
        Phase::Recording(a) => ("recording", Some(a.since), Some(a.id.clone())),
        Phase::Saving => ("saving", None, None),
    };
    serde_json::json!({ "phase": name, "since": since, "id": id })
}

fn tell(app: &AppHandle) {
    let _ = app.emit(EVENT, state());
    crate::shell::tray::refresh(app);
}

/// **The record shortcut, Chat's +, the tray**: choose what to record —
/// or, recording, stop; choosing, cancel. Returns at once.
pub fn start(app: &AppHandle, origin: crate::snip::Origin) {
    if recording() {
        // Off the hook's thread: finishing the video takes a moment.
        let app = app.clone();
        std::thread::spawn(move || stop(&app));
        return;
    }
    if matches!(*phase(), Phase::Saving) {
        return;
    }
    if crate::dictation::pipeline::dictation_state().1 {
        crate::notices::alert::recording_failed(app, "Finish the dictation first");
        return;
    }
    // (The overlay up already: Snip's own toggle cancels it.)
    crate::snip::start_for(app, origin, true);
}

/// The assistant's press that stopped a recording: its release is ours too.
static ASK_PRESS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// **The Voice Assistant's shortcut while you record** (the hook's, or a
/// Yap window's in-page one): its press stops the recording and, once it's
/// in Chat's box, a question about it is listened for straight away
/// (`pipeline::listen_after_snip`: the next press of the key sends it) — the
/// recording and the question as one message. `true`: taken here (its
/// release too), so the assistant doesn't start a question of its own.
/// Claude's recording never takes it.
pub fn assistant_key(app: &AppHandle, pressed: bool) -> bool {
    if !pressed {
        return ASK_PRESS.swap(false, Ordering::SeqCst);
    }
    let yours = matches!(&*phase(), Phase::Recording(a) if a.claude.is_none());
    if !yours {
        return false;
    }
    ASK_PRESS.store(true, Ordering::SeqCst);
    let app = app.clone();
    std::thread::spawn(move || {
        stop(&app);
        let listening = crate::dictation::pipeline::listen_after_snip(&app);
        tracing::info!(listening, "recording: stopped by the assistant's shortcut; its question listened for");
    });
    true
}

/// The video's box on its monitor: the monitor holding the middle of `rect`
/// and `rect` cut to it, in that monitor's own pixels. Pure.
pub fn on_monitor(rect: &Rect, monitors: &[crate::snip::capture::Monitor]) -> Option<(usize, u32, u32, u32, u32)> {
    let (cx, cy) = (rect.x + rect.w / 2, rect.y + rect.h / 2);
    let i = monitors.iter().position(|m| cx >= m.x && cy >= m.y && cx < m.x + m.width as i32 && cy < m.y + m.height as i32).or_else(|| {
        // The middle off every monitor (a box across a gap): the one holding most of it.
        let area = |m: &crate::snip::capture::Monitor| {
            let r = rect.intersect(&Rect::new(m.x, m.y, m.width as i32, m.height as i32));
            if r.is_empty() {
                0i64
            } else {
                i64::from(r.w) * i64::from(r.h)
            }
        };
        (0..monitors.len()).max_by_key(|&i| area(&monitors[i])).filter(|&i| area(&monitors[i]) > 0)
    })?;
    let m = &monitors[i];
    let cut = rect.intersect(&Rect::new(m.x, m.y, m.width as i32, m.height as i32));
    if cut.w < 2 || cut.h < 2 {
        return None;
    }
    Some((i, (cut.x - m.x) as u32, (cut.y - m.y) as u32, cut.w as u32, cut.h as u32))
}

/// **What to record was chosen** (`snip.rs`, letting go on the overlay):
/// the recording starts.
pub fn begin(app: &AppHandle, rect: Rect, kind: Kind, monitors: Vec<crate::snip::capture::Monitor>, conversation: Option<u64>, origin: crate::snip::Origin) {
    let Some((i, x, y, width, height)) = on_monitor(&rect, &monitors) else {
        crate::notices::alert::recording_failed(app, "That isn't on a screen Yap can record");
        return;
    };
    let m = &monitors[i];
    let target = capture::Target::Monitor { handle: m.handle, origin_x: m.x, origin_y: m.y, x, y, width, height, hdr: m.hdr, white_nits: m.white_nits };
    let screen_rect = Rect::new(m.x + x as i32, m.y + y as i32, width as i32, height as i32);
    let (frame_w, frame_h) = capture::video_size(width, height);
    let captured = Captured { box_w: width, box_h: height, box_x: x as i32, box_y: y as i32, screen_w: m.width, screen_h: m.height, scale: m.scale, frame_w, frame_h };
    let how = How { conversation, origin, kind, claude: None, border: Some(screen_rect), captured: Some(captured) };
    if let Err(e) = run_recording(app, target, how) {
        crate::notices::alert::recording_failed(app, &e);
    }
}

/// **Claude records an allowed app's window** (`computer/record.rs`,
/// `start_recording`): the window by its handle, wherever it goes, for chat
/// `conversation`; stopped by `stop_recording` (or the person's ■, or the
/// limit), its frames for Claude ([`stop_for_claude`]), never into the box.
pub fn begin_for_claude(app: &AppHandle, hwnd: isize, hdr: bool, white_nits: f32, conversation: Option<u64>) -> Result<String, String> {
    let how = How { conversation, origin: crate::snip::Origin::Chat, kind: Kind::Window, claude: Some(conversation), border: None, captured: None };
    run_recording(app, capture::Target::Window { hwnd, hdr, white_nits }, how)
}

/// How a recording was started, and what it's for.
struct How {
    conversation: Option<u64>,
    origin: crate::snip::Origin,
    kind: Kind,
    /// Claude's (`computer/record.rs`), for its chat: its frames go back to
    /// Claude, never into the box.
    claude: Option<Option<u64>>,
    /// The border round what's recorded (the person's box).
    border: Option<Rect>,
    /// What's recorded, at what scale (the person's box).
    captured: Option<Captured>,
}

fn run_recording(app: &AppHandle, target: capture::Target, how: How) -> Result<String, String> {
    if !matches!(*phase(), Phase::Idle) {
        return Err("A recording is under way already".into());
    }
    let id = new_id();
    std::fs::create_dir_all(dir()).map_err(|e| format!("Yap couldn't make its recordings folder ({e})"))?;
    let video = video_dir().join(format!("{id}.mp4"));
    let (tx, rx) = mpsc::channel::<capture::Sample>();
    let frames_for = id.clone();
    let pace = std::sync::Arc::new(capture::Pace::default());
    let keeper_pace = std::sync::Arc::clone(&pace);
    let collector = std::thread::Builder::new().name("record-frames".into()).spawn(move || collect(&frames_for, rx, &keeper_pace)).map_err(|e| e.to_string())?;
    clicks::begin();
    // Your voice in the video while what you say is heard (never Claude's recording, never a test's).
    let (sound_in, sound_out) = match how.claude.is_none() && crate::config::load().recording_voice && !crate::snip::faking() {
        true => {
            let (i, o) = encode::sound();
            (Some(i), Some(o))
        }
        false => (None, None),
    };
    #[cfg(debug_assertions)]
    let started = if crate::snip::faking() {
        Ok(capture::start_fake(video.clone(), FIXTURE, 1_000, tx))
    } else {
        capture::start(target.clone(), video.clone(), LIMIT, tx, pace, sound_out)
    };
    #[cfg(not(debug_assertions))]
    let started = capture::start(target.clone(), video.clone(), LIMIT, tx, pace, sound_out);
    let running = match started {
        Ok(r) => r,
        Err(e) => {
            tracing::warn!("recording: couldn't start ({e})");
            let _ = collector.join().map(|frames| crate::snip::images::delete(&frames.iter().map(|f| f.image.id.clone()).collect::<Vec<_>>()));
            let _ = std::fs::remove_file(&video);
            clicks::end();
            return Err(e);
        }
    };
    let since = unix_ms();
    let t0 = std::time::Instant::now();
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let kind = how.kind;
    // What the person says while recording, on the frames' clock (never Claude's recording, and
    // never during a call in that chat: the call sends what's said already, and it'd show twice).
    let narration = if how.claude.is_none() && !crate::chat::call::on_in(how.conversation) { voice::start(app, t0, sound_in) } else { None };
    let listening = narration.as_ref().is_some_and(|n| n.listening);
    *phase() = Phase::Recording(Box::new(Active {
        id: id.clone(),
        generation,
        running,
        collector,
        since,
        conversation: how.conversation,
        origin: how.origin,
        kind,
        claude: how.claude,
        voice: narration,
        target,
        t0,
        captured: how.captured,
    }));
    // The border round what's recorded, just outside it (it's never in the video).
    if let Some(r) = how.border.filter(|_| !crate::snip::faking()) {
        let w = crate::computer::indicator::border::WIDTH;
        crate::computer::indicator::border::show(Rect::new(r.x - w, r.y - w, r.w + 2 * w, r.h + 2 * w));
    }
    let hotkey = crate::config::load().record_hotkey;
    // The bar's line is never in the video (Yap's other windows are, as you see them).
    crate::calls::capture::for_recording(app, true);
    crate::bar::set_recording(app, Some(crate::bar::RecordingLine { since, hotkey, voice: listening }));
    tell(app);
    tracing::info!(kind = ?kind, claude = how.claude.is_some(), voice = listening, "recording: recording");
    // Ended by itself (the limit, the capture failing): stopped as if asked.
    let watch = app.clone();
    let _ = std::thread::Builder::new().name("record-watch".into()).spawn(move || loop {
        std::thread::sleep(Duration::from_millis(300));
        let ended = match &*phase() {
            Phase::Recording(a) if a.generation == generation => a.running.ended(),
            _ => return,
        };
        if ended {
            stop(&watch);
            return;
        }
    });
    Ok(id)
}

/// A recording Claude started, finished: its details and frames, waiting
/// for its `stop_recording` (it may have been stopped by the person's ■ or
/// the limit first).
#[derive(Debug, Clone)]
pub struct Done {
    pub meta: Meta,
    pub frames: Vec<ChatImage>,
    pub conversation: Option<u64>,
}

static PARKED: Mutex<Option<Done>> = Mutex::new(None);

/// **Claude's `stop_recording`**: its recording stopped (if it's still
/// going) and handed back — or why there's none.
pub fn stop_for_claude(app: &AppHandle, conversation: Option<u64>) -> Result<Done, String> {
    let running = matches!(&*phase(), Phase::Recording(a) if a.claude == Some(conversation));
    if running {
        stop(app);
    }
    let mut parked = PARKED.lock().unwrap_or_else(|p| p.into_inner());
    match parked.take() {
        Some(d) if d.conversation == conversation => Ok(d),
        Some(other) => {
            *parked = Some(other);
            Err("No recording of yours is under way in this chat: call start_recording first".into())
        }
        None => Err("No recording is under way: call start_recording first".into()),
    }
}

/// One frame kept while recording: its chat screenshot, its mark, and its
/// contact sheet tile (RGBA, its width and height).
struct KeptFrame {
    image: ChatImage,
    mark: &'static str,
    tile: (Vec<u8>, u32, u32),
    look: Vec<u8>,
}

/// The frames a model sees: each picture that changed kept as a chat
/// screenshot naming the recording and its moment (the pointer alone moving
/// never counts; one just after a click is kept, ringed); a change starts a
/// burst of quicker looks ([`capture::Pace`]); past [`frames::MAX_FRAMES`],
/// the one most like its neighbours goes (`frames::Collector`) — never a
/// gap in time, which lost whole screens (12 Dec 2026).
fn collect(id: &str, rx: mpsc::Receiver<capture::Sample>, pace: &capture::Pace) -> Vec<KeptFrame> {
    let mut collector = frames::Collector::default();
    let mut kept: Vec<KeptFrame> = Vec::new();
    while let Ok(s) = rx.recv() {
        let click = s.click.is_some();
        let taken = collector.offer(&s.bgra, s.width as usize, s.height as usize, s.t_ms, s.cursor, click);
        if taken.changed {
            pace.burst_until_ms.fetch_max(s.t_ms + frames::BURST_FOR_MS, Ordering::Relaxed);
        }
        if !taken.keep {
            continue;
        }
        if let Some(i) = taken.drop {
            let gone = kept.remove(i);
            crate::snip::images::delete(std::slice::from_ref(&gone.image.id));
        }
        let (kw, kh) = frames::kept_size(s.width, s.height);
        let mut rgba = frames::to_rgba(frames::shrink(&s.bgra, s.width, s.height, kw, kh));
        if let Some((cx, cy)) = s.click {
            let (x, y) = ((u64::from(cx) * u64::from(kw) / u64::from(s.width.max(1))) as u32, (u64::from(cy) * u64::from(kh) / u64::from(s.height.max(1))) as u32);
            frames::ring(&mut rgba, kw, kh, x, y);
        }
        let mark = if click && !taken.changed { "click" } else if s.burst { "burst" } else if click { "click" } else { "" };
        let look = collector.kept.last().map(|r| r.look.clone()).unwrap_or_default();
        match crate::snip::keep_as(&rgba, kw, kh, "recording") {
            Ok((mut image, _png)) => {
                image.video = Some(id.to_string());
                image.at_ms = Some(s.t_ms);
                remember(&image.id, id, s.t_ms, mark, &look);
                kept.push(KeptFrame { tile: frames::tile(&rgba, kw, kh), image, mark, look });
            }
            Err(e) => {
                // (Not kept after all: the collector forgets it too.)
                collector.kept.pop();
                tracing::info!("recording: a frame wasn't kept ({e})");
            }
        }
    }
    kept
}

/// The contact sheets of `kept` (16 a sheet), each saved as a chat
/// screenshot naming recording `id`.
fn sheets_of(id: &str, kept: &[KeptFrame]) -> Vec<(ChatImage, SheetRef)> {
    kept.chunks(frames::PER_SHEET)
        .filter(|c| c.len() > 1)
        .filter_map(|chunk| {
            let tiles: Vec<(Vec<u8>, u32, u32, u64, &str)> =
                chunk.iter().map(|k| (k.tile.0.clone(), k.tile.1, k.tile.2, k.image.at_ms.unwrap_or(0), k.mark)).collect();
            let (rgba, w, h) = frames::sheet(&tiles);
            let (mut image, _) = crate::snip::keep_as(&rgba, w, h, "recording-sheet").ok()?;
            image.video = Some(id.to_string());
            remember_sheet(&image.id, id);
            let r = SheetRef { image: image.id.clone(), from_ms: tiles[0].3, to_ms: tiles[tiles.len() - 1].3 };
            Some((image, r))
        })
        .collect()
}

/// Wait (a moment at most) until the record shortcut's keys — and the
/// assistant's, when its press stopped the recording — are up.
fn wait_for_release() {
    let deadline = std::time::Instant::now() + Duration::from_millis(1_500);
    let down = || crate::dictation::input_hook::record_key_down() || crate::dictation::input_hook::assistant_key_down();
    while down() && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(15));
    }
}

// ---- a recording's frames, to a model ---------------------------------------------------

/// What a screenshot is to a recording: one of its frames (when, its
/// mark) or one of its contact sheets.
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Frame { rec: String, t_ms: u64, mark: String, look: Vec<u8> },
    Sheet { rec: String },
}

/// Every recording's frames and sheets by screenshot: filled as they're
/// kept, and from the recordings' files for older ones.
static PARTS: Mutex<Option<std::collections::HashMap<String, Part>>> = Mutex::new(None);

fn remember(image: &str, recording: &str, t_ms: u64, mark: &str, look: &[u8]) {
    PARTS
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get_or_insert_with(Default::default)
        .insert(image.to_string(), Part::Frame { rec: recording.to_string(), t_ms, mark: mark.to_string(), look: look.to_vec() });
}

fn remember_sheet(image: &str, recording: &str) {
    PARTS.lock().unwrap_or_else(|p| p.into_inner()).get_or_insert_with(Default::default).insert(image.to_string(), Part::Sheet { rec: recording.to_string() });
}

/// Screenshot `image`'s part in a recording, if it has one.
pub fn part_of(image: &str) -> Option<Part> {
    if let Some(hit) = PARTS.lock().unwrap_or_else(|p| p.into_inner()).as_ref().and_then(|m| m.get(image).cloned()) {
        return Some(hit);
    }
    // Not seen yet (Yap started since): every recording's read once.
    let mut map = std::collections::HashMap::new();
    for m in all() {
        for f in m.frames {
            map.insert(f.image, Part::Frame { rec: m.id.clone(), t_ms: f.t_ms, mark: f.mark, look: frames::look_from_hex(&f.look) });
        }
        for sh in m.sheets {
            map.insert(sh.image, Part::Sheet { rec: m.id.clone() });
        }
    }
    let hit = map.get(image).cloned();
    PARTS.lock().unwrap_or_else(|p| p.into_inner()).get_or_insert_with(Default::default).extend(map);
    hit
}

/// One recording's part of a question: its frames (by their moment, marked)
/// and its contact sheets.
#[derive(Debug, Clone, Default)]
pub struct Rec {
    pub id: String,
    pub frames: Vec<frames::Kept>,
    pub sheets: Vec<String>,
}

/// A question's screenshots split: the plain ones, in order, and each
/// recording's part, recordings in the order they came.
pub fn split(ids: &[String]) -> (Vec<String>, Vec<Rec>) {
    let mut plain = Vec::new();
    let mut recs: Vec<Rec> = Vec::new();
    fn of(recs: &mut Vec<Rec>, rec: &str) -> usize {
        if let Some(i) = recs.iter().position(|r| r.id == rec) {
            return i;
        }
        recs.push(Rec { id: rec.to_string(), ..Default::default() });
        recs.len() - 1
    }
    for id in ids {
        match part_of(id) {
            Some(Part::Frame { rec, t_ms, mark, look }) => {
                let i = of(&mut recs, &rec);
                recs[i].frames.push(frames::Kept { t_ms, file: id.clone(), mark, look, ..Default::default() });
            }
            Some(Part::Sheet { rec }) => {
                let i = of(&mut recs, &rec);
                recs[i].sheets.push(id.clone());
            }
            None => plain.push(id.clone()),
        }
    }
    for r in &mut recs {
        r.frames.sort_by_key(|k| k.t_ms);
    }
    (plain, recs)
}

/// Of a recording's part, what goes as pictures within `budget`: a few of
/// its contact sheets (every frame at a glance) and the frames that differ most,
/// the first and the last. Pure.
pub fn pictures_for(rec: &Rec, budget: usize) -> (Vec<String>, Vec<frames::Kept>) {
    let budget = budget.max(1);
    let sheets_n = if rec.sheets.is_empty() || rec.frames.len() <= budget { 0 } else { rec.sheets.len().min((budget / 3).max(1)) };
    let frames = frames::pick_for_model(&rec.frames, budget - sheets_n);
    (rec.sheets.iter().take(sheets_n).cloned().collect(), frames)
}

/// What a model is told of a recording's frames that came with the
/// question: how long it is, that these are stills of it in order, when.
/// Pure.
pub fn model_note(duration_ms: u64, picked: &[frames::Kept], kept: usize) -> String {
    let times: Vec<String> = picked.iter().map(|k| frames::stamp(k.t_ms)).collect();
    let of = if picked.len() < kept { format!(" ({} of the {kept} it kept, the ones that differ most)", picked.len()) } else { String::new() };
    format!(
        "A screen recording came with this question, {} long. The {} pictures from it{of} are its frames in order, each a still from when the picture changed, at {}.",
        frames::stamp(duration_ms),
        picked.len(),
        times.join(", ")
    )
}

/// What a model is told of a recording's contact sheets. Pure.
pub fn sheets_note(sent: usize, kept: usize) -> String {
    if sent == 0 {
        return String::new();
    }
    format!(
        "{} {} of its frames ({kept} kept in all) came first, 16 to a sheet in order, each tile labelled with its moment (orange: looked at in a burst, while it was changing fast).",
        sent,
        if sent == 1 { "contact sheet" } else { "contact sheets" }
    )
}

/// A click as a model reads it: "0:04.1 left click at (812, 633)", Claude's
/// own "… left click by Claude at …". Pure.
fn click_text(c: &Click) -> String {
    let by = if c.by == "claude" { " by Claude" } else { "" };
    format!("{} {} click{by} at ({}, {})", frames::stamp(c.t_ms), c.button, c.x, c.y)
}

/// Who clicked, for the line before the clicks. Pure.
fn clicks_head(clicks: &[Click]) -> &'static str {
    if clicks.iter().any(|c| c.by == "claude") {
        "The clicks while recording"
    } else {
        "The user's clicks"
    }
}

/// What a model is told of the clicks while recording. Pure.
pub fn clicks_note(clicks: &[Click]) -> String {
    let lines: Vec<String> = clicks.iter().map(click_text).collect();
    let who = if clicks.iter().any(|c| c.by == "claude") { "The clicks while recording" } else { "The user clicked" };
    format!("{who} (frame pixels; the frame just after each is ringed): {}.", lines.join("; "))
}

/// What a model is told the person said while recording. Pure.
pub fn said_note(said: &[voice::Said]) -> String {
    let lines: Vec<String> = said.iter().map(|s| format!("{} \u{201c}{}\u{201d}", frames::stamp(s.t_ms), s.text)).collect();
    format!("While recording, the user said (on the frames' clock): {}.", lines.join("; "))
}

/// **A question's screenshots for a plain chat's model**: a question's
/// recordings share [`MODEL_FRAMES`] pictures (and what's left of `room`,
/// the provider's pictures a request) — each a few contact sheets and frames
/// spread over it — with lines telling it what they are, what was recorded,
/// the clicks and what was said.
pub fn for_model(ids: &[String], room: usize) -> (Vec<String>, Option<String>) {
    let (plain, recs) = split(ids);
    if recs.is_empty() {
        return (ids.to_vec(), None);
    }
    let left = room.saturating_sub(plain.len()).min(MODEL_FRAMES);
    let each = (left / recs.len()).max(1);
    let mut out = plain;
    let mut notes = Vec::new();
    for rec in &recs {
        let (sheets, picked) = pictures_for(rec, each);
        let m = meta(&rec.id);
        let duration = m.as_ref().map(|m| m.duration_ms).unwrap_or_else(|| rec.frames.last().map(|k| k.t_ms).unwrap_or(0));
        notes.push(model_note(duration, &picked, rec.frames.len()));
        notes.push(sheets_note(sheets.len(), rec.frames.len()));
        if let Some(m) = &m {
            if let Some(c) = &m.captured {
                notes.push(captured_line(c));
            }
            if !m.clicks.is_empty() {
                notes.push(clicks_note(&m.clicks));
            }
            if !m.said.is_empty() {
                notes.push(said_note(&m.said));
            }
        }
        out.extend(sheets);
        out.extend(picked.into_iter().map(|k| k.file));
    }
    notes.retain(|n| !n.is_empty());
    (out, Some(notes.join(" ")))
}

/// A recording as a Code chat's Claude Code is told of it ([`code_line`]).
pub struct CodeView<'a> {
    pub duration_ms: u64,
    pub video: Option<&'a std::path::Path>,
    /// Its frames as files, in order (each `file` a path), with their marks.
    pub frames: &'a [frames::Kept],
    /// Its contact sheets as files.
    pub sheets: &'a [std::path::PathBuf],
    /// Which of the message's pictures each sheet came as (from 1), beside
    /// `sheets`; empty when the pictures say so themselves.
    pub sheet_pictures: &'a [Option<usize>],
    /// How many pictures came with the message.
    pub pictured: usize,
    pub said: &'a [voice::Said],
    pub clicks: &'a [Click],
    pub captured: Option<&'a Captured>,
}

/// **What a Code chat's Claude Code is told of a recording**: what was
/// recorded, the video's own file, an index of the frames (which came as
/// pictures too), its contact sheets, the clicks and what was said. Pure.
pub fn code_line(v: &CodeView) -> String {
    let video = v.video.map(|p| p.display().to_string()).unwrap_or_else(|| "(not on this PC any more)".into());
    let mut out = frames::index_text(v.frames, v.duration_ms, &video);
    if let Some(c) = v.captured {
        out.push_str(&captured_line(c));
        out.push('\n');
    }
    if !v.sheets.is_empty() {
        out.push_str("Contact sheets of every frame (16 to a sheet, each tile labelled with its moment; orange: a burst): ");
        out.push_str(
            &v.sheets
                .iter()
                .enumerate()
                .map(|(i, p)| match v.sheet_pictures.get(i).copied().flatten() {
                    Some(n) => format!("{} [picture {n}]", p.display()),
                    None => p.display().to_string(),
                })
                .collect::<Vec<_>>()
                .join(", "),
        );
        out.push('\n');
    }
    if v.pictured > 0 {
        let numbered = v.frames.iter().any(|k| k.picture.is_some()) || v.sheet_pictures.iter().any(Option::is_some);
        out.push_str(&format!(
            "{} of these came with this message as pictures (contact sheets first, then the frames that differ most){}; read any other by its file, or the video with a tool such as ffmpeg.\n",
            v.pictured,
            if numbered { ", each marked [picture N] above by its place among the message's pictures" } else { "" }
        ));
    }
    if !v.clicks.is_empty() {
        out.push_str(&format!("{} (frame pixels; the frame just after each is ringed):\n", clicks_head(v.clicks)));
        for c in v.clicks {
            out.push_str(&format!("{}\n", click_text(c).replacen(' ', "  ", 1)));
        }
    }
    if !v.said.is_empty() {
        out.push_str("What the user said while recording, on the same clock:\n");
        out.push_str(&voice::lines_text(v.said));
    }
    format!("({})", out.trim_end())
}

/// **Stop recording** (the shortcut again, ■ on the bar, the tray, the
/// limit): the video is finished and goes into Chat's message box with its
/// frames, as a screenshot does — never sent by itself.
pub fn stop(app: &AppHandle) {
    let active = {
        let mut p = phase();
        match std::mem::replace(&mut *p, Phase::Saving) {
            Phase::Recording(a) => *a,
            other => {
                *p = other;
                return;
            }
        }
    };
    crate::computer::indicator::border::hide();
    crate::bar::set_recording(app, None);
    tell(app);
    // The microphone stops first, so the video's sound ends with the video.
    if let Some(v) = &active.voice {
        v.wind_down();
    }
    let finished = active.running.stop();
    crate::calls::capture::for_recording(app, false);
    // What was said: the last stretch transcribed now.
    let said = active.voice.map(voice::Narration::finish).unwrap_or_default();
    let heard_clicks = clicks::end();
    let kept = active.collector.join().unwrap_or_default();
    // Contact sheets of every frame (16 a sheet), the person's recordings and Claude's alike.
    let sheets = sheets_of(&active.id, &kept);
    let frame_refs: Vec<FrameRef> = kept
        .iter()
        .map(|k| FrameRef { image: k.image.id.clone(), t_ms: k.image.at_ms.unwrap_or(0), mark: k.mark.to_string(), look: frames::look_hex(&k.look) })
        .collect();
    let mut images: Vec<ChatImage> = kept.into_iter().map(|k| k.image).collect();
    let mut ids: Vec<String> = images.iter().map(|i| i.id.clone()).collect();
    ids.extend(sheets.iter().map(|(i, _)| i.id.clone()));
    // The clicks in the frames' pixels, on their clock (those in what was
    // recorded: a box, or a window where it is now), the person's and Claude's.
    let frame_size = active.captured.as_ref().map(|c| (c.frame_w, c.frame_h)).or_else(|| finished.as_ref().ok().map(|f| (f.width, f.height)));
    let place = capture::window_place(&active.target);
    let click_list: Vec<Click> = heard_clicks
        .iter()
        .filter_map(|c| {
            let (fw, fh) = frame_size?;
            let (fx, fy) = capture::to_frame(&active.target, (c.x, c.y), fw, fh, place)?;
            let t_ms = c.at.checked_duration_since(active.t0).map(|d| d.as_millis() as u64).unwrap_or(0);
            Some(Click { t_ms, button: c.button.to_string(), x: fx, y: fy, by: if c.claude { "claude".into() } else { String::new() } })
        })
        .collect();
    tracing::info!(heard = heard_clicks.len(), listed = click_list.len(), window_found = place.is_some(), frame = ?frame_size, "recording: clicks");
    let result = finished.and_then(|f| {
        if images.is_empty() {
            return Err("Nothing was recorded".to_string());
        }
        let bytes = std::fs::metadata(&f.video).map(|m| m.len()).unwrap_or(0);
        tracing::info!(seen = f.frames_seen, written = f.frames_written, "recording: frames from Windows, frames in the video");
        let meta = Meta {
            id: active.id.clone(),
            duration_ms: f.duration_ms,
            width: f.width,
            height: f.height,
            bytes,
            kind: match active.kind {
                Kind::Box => "box",
                Kind::Monitor => "monitor",
                Kind::Window => "window",
            }
            .into(),
            frames: frame_refs,
            created_ms: unix_ms(),
            video: (f.video.parent() != Some(dir().as_path())).then(|| f.video.display().to_string()),
            said,
            sheets: sheets.iter().map(|(_, r)| r.clone()).collect(),
            clicks: click_list,
            captured: active.captured.clone(),
        };
        let path = meta_path(&active.id).ok_or("no id")?;
        let text = serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?;
        // Written whole or not at all (a temp file, renamed).
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, text.as_bytes()).and_then(|_| std::fs::rename(&tmp, &path)).map_err(|e| e.to_string())?;
        Ok(meta)
    });
    *phase() = Phase::Idle;
    tell(app);
    match result {
        Ok(meta) if active.claude.is_some() => {
            // Claude's: back to it with its stop_recording, never into the box.
            tracing::info!(ms = meta.duration_ms, frames = meta.frames.len(), bytes = meta.bytes, "recording: Claude's, kept for it");
            images.extend(sheets.into_iter().map(|(i, _)| i));
            *PARKED.lock().unwrap_or_else(|p| p.into_inner()) = Some(Done { meta, frames: images, conversation: active.claude.flatten() });
        }
        Ok(meta) => {
            tracing::info!(ms = meta.duration_ms, frames = meta.frames.len(), bytes = meta.bytes, "recording: into Chat");
            // The record shortcut let go first: Chat taking the focus while
            // it's down, the hook never hears its release, and the key stays
            // held for the next shortcut (the assistant's tap went unheard).
            wait_for_release();
            // (Its contact sheets wait with its frames: they go, and are kept, with the question.)
            images.extend(sheets.into_iter().map(|(i, _)| i));
            crate::snip::hand_to_chat(app, images, active.conversation, active.origin, None);
        }
        Err(e) => {
            tracing::warn!("recording: couldn't keep it ({e})");
            crate::snip::images::delete(&ids);
            if let Some(v) = video_path(&active.id) {
                let _ = std::fs::remove_file(v);
            }
            crate::notices::alert::recording_failed(app, &e);
        }
    }
}

// ---- the video, served ------------------------------------------------------------------

/// The most of a video one answer carries (a player asks again for the rest).
const CHUNK: u64 = 4 * 1024 * 1024;

/// `bytes=a-b` / `bytes=a-` of a `len`-byte file → the range to send
/// (`a..=b`, at most [`CHUNK`]). Pure.
pub fn range_of(header: Option<&str>, len: u64) -> Option<(u64, u64)> {
    if len == 0 {
        return None;
    }
    let Some(spec) = header.and_then(|h| h.trim().strip_prefix("bytes=")) else {
        return Some((0, (CHUNK - 1).min(len - 1)));
    };
    let (a, b) = spec.split(',').next()?.split_once('-')?;
    let (a, b) = (a.trim(), b.trim());
    let (start, end) = if a.is_empty() {
        // The last `b` bytes.
        let n: u64 = b.parse().ok()?;
        (len.saturating_sub(n), len - 1)
    } else {
        let start: u64 = a.parse().ok()?;
        let end = if b.is_empty() { len - 1 } else { b.parse::<u64>().ok()?.min(len - 1) };
        (start, end)
    };
    if start > end || start >= len {
        return None;
    }
    Some((start, end.min(start + CHUNK - 1)))
}

/// **A recording's video for the page** (`yapsnip` scheme, `video/<id>`):
/// the part a player asks for (`Range`), 206, so it plays and seeks.
pub fn serve_video(id: &str, range: Option<&str>) -> tauri::http::Response<Vec<u8>> {
    use std::io::{Read, Seek, SeekFrom};
    let builder = tauri::http::Response::builder()
        .header("Access-Control-Allow-Origin", "*")
        // (The page is another origin: its player reads these.)
        .header("Access-Control-Expose-Headers", "Content-Range, Accept-Ranges, Content-Length")
        .header("Cache-Control", "no-store");
    let not_found = || {
        tauri::http::Response::builder()
            .status(404)
            .header("Content-Type", "text/plain")
            .body(b"not found".to_vec())
            .unwrap_or_else(|_| tauri::http::Response::new(Vec::new()))
    };
    let Some(path) = video_path(id) else { return not_found() };
    let Ok(mut file) = std::fs::File::open(&path) else { return not_found() };
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let Some((start, end)) = range_of(range, len) else {
        return builder
            .status(416)
            .header("Content-Range", format!("bytes */{len}"))
            .body(Vec::new())
            .unwrap_or_else(|_| tauri::http::Response::new(Vec::new()));
    };
    let mut body = vec![0u8; (end - start + 1) as usize];
    if file.seek(SeekFrom::Start(start)).is_err() || file.read_exact(&mut body).is_err() {
        return not_found();
    }
    builder
        .status(206)
        .header("Content-Type", "video/mp4")
        .header("Accept-Ranges", "bytes")
        .header("Content-Range", format!("bytes {start}-{end}/{len}"))
        .header("Content-Length", body.len().to_string())
        .body(body)
        .unwrap_or_else(|_| tauri::http::Response::new(Vec::new()))
}

// ---- keeping ----------------------------------------------------------------------------

/// **Keep recordings** (`recording_days`): a recording — its video, its
/// details and its frames — goes once it's that old, or a day after none of
/// its frames is in a chat or the box any more (never sent, its chat
/// deleted). `referenced`: every screenshot a chat or the box has. Returns
/// the frames of the recordings kept: the screenshots' sweep leaves them be.
pub fn sweep(referenced: &std::collections::HashSet<String>) -> std::collections::HashSet<String> {
    let days = crate::snip::images::keep_days(crate::config::load().recording_days);
    let now = unix_ms();
    let mut kept = std::collections::HashSet::new();
    let mut gone = 0;
    for m in all() {
        let age_ms = now.saturating_sub(if m.created_ms > 0 { m.created_ms } else { now });
        let verdict = goes(age_ms, days, m.frames.iter().any(|f| referenced.contains(&f.image)));
        if verdict && delete(&m) {
            gone += 1;
        } else if !verdict {
            kept.extend(m.frames.iter().map(|f| f.image.clone()).chain(m.sheets.iter().map(|s| s.image.clone())));
        }
    }
    // A video with no details (a recording cut short): a day, then gone.
    if let Ok(entries) = std::fs::read_dir(dir()) {
        for e in entries.flatten() {
            let path = e.path();
            let Some(id) = path.file_stem().and_then(|x| x.to_str()) else { continue };
            if is_id(id) && path.extension().and_then(|x| x.to_str()) == Some("mp4") && meta(id).is_none() {
                let old = e.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).is_some_and(|d| d > Duration::from_secs(DAY_MS / 1000));
                if old && std::fs::remove_file(&path).is_ok() {
                    gone += 1;
                }
            }
        }
    }
    if gone > 0 {
        tracing::info!(gone, days, "recording: old recordings swept");
    }
    kept
}

const DAY_MS: u64 = 24 * 3600 * 1000;

/// Does a recording `age_ms` old go, kept `days` (0 = forever), with a
/// frame in a chat or the box (`shown`)? Pure.
pub fn goes(age_ms: u64, days: u32, shown: bool) -> bool {
    (days > 0 && age_ms > u64::from(days) * DAY_MS) || (!shown && age_ms > DAY_MS)
}

/// Every recording's details, from Yap's own folder.
fn all() -> Vec<Meta> {
    let Ok(entries) = std::fs::read_dir(dir()) else { return Vec::new() };
    entries
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            let id = path.file_stem()?.to_str()?.to_string();
            (path.extension().and_then(|x| x.to_str()) == Some("json") && is_id(&id)).then(|| meta(&id)).flatten()
        })
        .collect()
}

/// One recording gone: its video, its details, its frames.
fn delete(m: &Meta) -> bool {
    if let Some(v) = video_path(&m.id) {
        let _ = std::fs::remove_file(v);
    }
    let images: Vec<String> = m.frames.iter().map(|f| f.image.clone()).chain(m.sheets.iter().map(|s| s.image.clone())).collect();
    crate::snip::images::delete(&images);
    let gone = meta_path(&m.id).is_some_and(|p| std::fs::remove_file(p).is_ok());
    if let Some(map) = PARTS.lock().unwrap_or_else(|p| p.into_inner()).as_mut() {
        map.retain(|_, part| match part {
            Part::Frame { rec, .. } | Part::Sheet { rec } => *rec != m.id,
        });
    }
    gone
}

/// Every recording deleted (Settings: Delete all recordings, or every chat
/// screenshot): how many.
pub fn delete_all() -> usize {
    let n = all().iter().filter(|m| delete(m)).count();
    // Any video left with no details.
    if let Ok(entries) = std::fs::read_dir(dir()) {
        for e in entries.flatten() {
            let path = e.path();
            if path.file_stem().and_then(|x| x.to_str()).is_some_and(is_id) && path.extension().and_then(|x| x.to_str()) == Some("mp4") {
                let _ = std::fs::remove_file(&path);
            }
        }
    }
    n
}

/// How many recordings there are, and their videos' size.
pub fn usage() -> (usize, u64) {
    let all = all();
    let bytes = all.iter().filter_map(|m| video_path(&m.id)).filter_map(|p| std::fs::metadata(p).ok()).map(|m| m.len()).sum();
    (all.len(), bytes)
}

// ---- the page's way in ------------------------------------------------------------------

/// Chat's + menu ("Record the screen"), the in-page shortcut fallback, the
/// tray (`origin`: "chat" | "shortcut" | "tray" | "bar").
#[tauri::command]
pub fn record_start(app: AppHandle, origin: Option<String>) {
    start(&app, crate::snip::Origin::parse(origin.as_deref()));
}

/// Stop the recording under way (■).
#[tauri::command]
pub fn record_stop(app: AppHandle) {
    std::thread::spawn(move || stop(&app));
}

/// Where a recording is (`{ phase, since, id }`).
#[tauri::command]
pub fn record_state() -> serde_json::Value {
    state()
}

/// A recording's details for its player (`None`: gone).
#[tauri::command]
pub fn recording_meta(id: String) -> Option<Meta> {
    meta(&id)
}

/// Test mode only: what the next recording "hears" said (`voice.rs`).
#[cfg(debug_assertions)]
#[tauri::command]
pub fn e2e_recording_said(lines: Vec<voice::Said>) -> Result<(), String> {
    if !crate::shell::e2e::active() {
        return Err("test mode only".into());
    }
    voice::stage(lines);
    Ok(())
}

/// Test mode only: a click "heard" now at `(x, y)` on the virtual desktop,
/// while a recording runs (`clicks.rs`).
#[cfg(debug_assertions)]
#[tauri::command]
pub fn e2e_recording_click(x: i32, y: i32) -> Result<(), String> {
    if !crate::shell::e2e::active() {
        return Err("test mode only".into());
    }
    clicks::stage(x, y);
    Ok(())
}

/// Settings' "Screen recordings": where new ones go (and whether it's a
/// folder of the person's own), how many there are, their size.
#[tauri::command]
pub fn recordings_usage() -> serde_json::Value {
    let (count, bytes) = usage();
    let custom = !crate::config::load().recording_dir.trim().is_empty();
    serde_json::json!({ "folder": video_dir().display().to_string(), "custom": custom, "count": count, "bytes": bytes })
}

/// Settings' Open folder: where new recordings go, in File Explorer.
#[tauri::command]
pub fn recordings_open_folder(app: AppHandle) -> Result<(), String> {
    let folder = video_dir();
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    if crate::shell::e2e::active() {
        tracing::info!("e2e: not opening the recordings folder");
        return Ok(());
    }
    use tauri_plugin_opener::OpenerExt;
    app.opener().open_path(folder.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}

/// Settings' Change…: a folder of the person's own for new recordings
/// (`None`: the dialog cancelled). It must take a file (one written and
/// removed to be sure); never Windows' own or a system folder.
#[tauri::command]
pub async fn recordings_choose_folder(app: AppHandle, window: tauri::WebviewWindow) -> Result<Option<String>, String> {
    let Some(folder) = crate::agents::commands::pick_folder(&app, window, "Where should screen recordings go?").await? else { return Ok(None) };
    let folder = folder_ok(&folder)?;
    let shown = folder.display().to_string();
    let saved = shown.clone();
    crate::config::update(move |c| c.recording_dir = saved).map_err(|e| e.to_string())?;
    tracing::info!("recording: a folder of the person's own for new recordings");
    Ok(Some(shown))
}

/// Settings' Use Yap's folder: new recordings back in Yap's own.
#[tauri::command]
pub fn recordings_default_folder() -> Result<String, String> {
    crate::config::update(|c| c.recording_dir = String::new()).map_err(|e| e.to_string())?;
    Ok(dir().display().to_string())
}

/// Settings' Delete all recordings: every recording, its frames with it
/// (gone from the box too).
#[tauri::command]
pub fn recordings_delete_all(app: AppHandle) -> usize {
    let n = delete_all();
    let waiting: Vec<String> = crate::snip::waiting::now().images.into_iter().filter(|i| i.video.is_some()).map(|i| i.id).collect();
    for id in waiting {
        crate::snip::waiting::chat_waiting_remove(app.clone(), id);
    }
    tracing::info!(recordings = n, "recording: every recording deleted (Settings)");
    n
}

/// A folder recordings may go to: a real folder that takes a file, never
/// one of Windows' own. Pure apart from the test write.
fn folder_ok(folder: &std::path::Path) -> Result<PathBuf, String> {
    if !folder.is_absolute() || !folder.is_dir() {
        return Err("That isn't a folder Yap can use".into());
    }
    let lower = folder.display().to_string().to_lowercase().replace('/', "\\");
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()).to_lowercase();
    if lower.starts_with(&windows) || lower.contains("\\program files") || lower.ends_with(":\\") {
        return Err("Pick a folder of your own, not a drive's top or one of Windows' own".into());
    }
    let probe = folder.join(".yap-recordings-check");
    std::fs::write(&probe, b"ok").map_err(|_| "Yap can't save files in that folder".to_string())?;
    let _ = std::fs::remove_file(probe);
    Ok(folder.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snip::capture::Monitor;

    fn monitor(x: i32, y: i32, w: u32, h: u32) -> Monitor {
        Monitor { handle: 1, device: String::new(), x, y, width: w, height: h, scale: 1.0, primary: false, hdr: false, white_nits: 80.0 }
    }

    #[test]
    fn ids_are_rec_and_sixteen_hex() {
        let id = new_id();
        assert!(is_id(&id), "{id}");
        for bad in ["", "rec_", "img_0123456789abcdef", "rec_0123456789ABCDEF", "rec_0123456789abcdef/../x", "../config.json"] {
            assert!(!is_id(bad), "{bad}");
        }
        assert!(video_path("rec_0123456789abcdef").unwrap().ends_with("rec_0123456789abcdef.mp4"));
        assert!(video_path("../x").is_none());
    }

    #[test]
    fn a_box_records_on_the_monitor_holding_its_middle_cut_to_it() {
        let monitors = [monitor(0, 0, 2560, 1440), monitor(2560, 0, 1920, 1080)];
        // On the second monitor.
        assert_eq!(on_monitor(&Rect::new(2660, 100, 800, 600), &monitors), Some((1, 100, 100, 800, 600)));
        // Across both, its middle on the first: cut to the first.
        assert_eq!(on_monitor(&Rect::new(2000, 100, 1000, 400), &monitors), Some((0, 2000, 100, 560, 400)));
        // A whole monitor.
        assert_eq!(on_monitor(&Rect::new(0, 0, 2560, 1440), &monitors), Some((0, 0, 0, 2560, 1440)));
        // Off every screen.
        assert_eq!(on_monitor(&Rect::new(9000, 9000, 50, 50), &monitors), None);
    }

    #[test]
    fn a_recording_goes_after_its_days_or_a_day_unsent() {
        let day = DAY_MS;
        // Sent, kept 30 days: stays until then, forever with 0.
        assert!(!goes(29 * day, 30, true));
        assert!(goes(31 * day, 30, true));
        assert!(!goes(400 * day, 0, true));
        // Never sent (no frame in a chat or the box): a day, whatever the setting.
        assert!(!goes(day / 2, 0, false));
        assert!(goes(day + 1, 0, false));
    }

    #[test]
    fn a_video_is_only_ever_its_own_file() {
        let id = "rec_0123456789abcdef";
        assert!(own_video(std::path::Path::new("D:\\Videos\\rec_0123456789abcdef.mp4"), id));
        assert!(!own_video(std::path::Path::new("D:\\Videos\\notes.txt"), id));
        assert!(!own_video(std::path::Path::new("rec_0123456789abcdef.mp4"), id));
        assert!(!own_video(std::path::Path::new("D:\\Videos\\rec_0123456789abcdee.mp4"), id));
    }

    #[test]
    fn a_model_is_told_what_the_frames_are_and_when() {
        let picked = vec![
            frames::Kept { t_ms: 0, file: "a".into(), ..Default::default() },
            frames::Kept { t_ms: 3_500, file: "b".into(), ..Default::default() },
        ];
        assert_eq!(
            model_note(42_000, &picked, 2),
            "A screen recording came with this question, 0:42.0 long. The 2 pictures from it are its frames in order, each a still from when the picture changed, at 0:00.0, 0:03.5."
        );
        assert!(model_note(42_000, &picked, 30).contains("(2 of the 30 it kept, the ones that differ most)"));
        let files = vec![
            frames::Kept { t_ms: 0, file: "C:/x/shot-1.png".into(), ..Default::default() },
            frames::Kept { t_ms: 3_500, file: "C:/x/shot-2.png".into(), mark: "click".into(), picture: Some(2), ..Default::default() },
        ];
        let sheets = vec![std::path::PathBuf::from("C:/x/shot-3.png")];
        let captured = Captured { box_w: 1506, box_h: 1078, box_x: 120, box_y: 80, screen_w: 2560, screen_h: 1440, scale: 1.25, frame_w: 1506, frame_h: 1078 };
        let clicks = vec![Click { t_ms: 3_400, button: "left".into(), x: 812, y: 633, by: String::new() }];
        let said = vec![voice::Said { t_ms: 3_200, text: "the bag isn't coming in nicely".into() }];
        let line = code_line(&CodeView {
            duration_ms: 42_000,
            video: Some(std::path::Path::new("C:/v/rec.mp4")),
            frames: &files,
            sheets: &sheets,
            sheet_pictures: &[Some(1)],
            pictured: 2,
            said: &said,
            clicks: &clicks,
            captured: Some(&captured),
        });
        assert!(line.starts_with("(Screen recording, 0:42.0 long: 2 frames kept"));
        assert!(line.contains("0:00.0  C:/x/shot-1.png\n"));
        assert!(line.contains("0:03.5  C:/x/shot-2.png  (just after a click, ringed)  [picture 2]"));
        assert!(line.contains("orange: a burst): C:/x/shot-3.png [picture 1]"));
        assert!(line.contains("each marked [picture N] above by its place among the message's pictures"));
        assert!(line.contains("Only that box is in the recording: what showed elsewhere on the screen (a popup above it, say) isn't."));
        assert!(line.contains("Video (MP4): C:/v/rec.mp4"));
        assert!(line.contains("Recorded a 1506 × 1078 box at (120, 80) of a 2560 × 1440 screen, Windows scaling 125%; frames at full size; positions are frame pixels."));
        assert!(line.contains("Contact sheets of every frame (16 to a sheet, each tile labelled with its moment; orange: a burst): C:/x/shot-3.png"));
        // The whole screen: nothing said of elsewhere.
        let whole = Captured { box_w: 2560, box_h: 1440, box_x: 0, box_y: 0, ..captured.clone() };
        assert!(!captured_line(&whole).contains("Only that box"));
        assert!(line.contains("0:03.4  left click at (812, 633)"));
        assert!(line.ends_with("What the user said while recording, on the same clock:\n0:03.2  the bag isn't coming in nicely)"), "{line}");
        assert_eq!(said_note(&said), "While recording, the user said (on the frames' clock): 0:03.2 \u{201c}the bag isn't coming in nicely\u{201d}.");
        assert_eq!(clicks_note(&clicks), "The user clicked (frame pixels; the frame just after each is ringed): 0:03.4 left click at (812, 633).");
        // Claude's own clicks (computer use) say so.
        let both = vec![clicks[0].clone(), Click { t_ms: 5_000, button: "left".into(), x: 100, y: 90, by: "claude".into() }];
        assert_eq!(clicks_note(&both), "The clicks while recording (frame pixels; the frame just after each is ringed): 0:03.4 left click at (812, 633); 0:05.0 left click by Claude at (100, 90).");
        let line = code_line(&CodeView { duration_ms: 6_000, video: None, frames: &[], sheets: &[], sheet_pictures: &[], pictured: 0, said: &[], clicks: &both, captured: None });
        assert!(line.contains("The clicks while recording (frame pixels; the frame just after each is ringed):\n0:03.4  left click at (812, 633)\n0:05.0  left click by Claude at (100, 90)"), "{line}");
        assert_eq!(sheets_note(0, 9), "");
        assert!(sheets_note(2, 30).starts_with("2 contact sheets of its frames (30 kept in all)"));
    }

    #[test]
    fn a_recording_sends_a_few_sheets_and_frames_spread_within_its_budget() {
        let rec = Rec {
            id: "rec_0123456789abcdef".into(),
            frames: (0..40).map(|i| frames::Kept { t_ms: i * 500, file: format!("f{i}"), ..Default::default() }).collect(),
            sheets: vec!["s1".into(), "s2".into(), "s3".into()],
        };
        let (sheets, frames) = pictures_for(&rec, 12);
        assert_eq!(sheets, vec!["s1".to_string(), "s2".to_string(), "s3".to_string()]);
        assert_eq!(frames.len(), 9);
        assert_eq!((frames[0].t_ms, frames[8].t_ms), (0, 19_500), "the first and the last");
        // Few enough frames to send them all: no sheet.
        let small = Rec { frames: rec.frames[..5].to_vec(), ..rec.clone() };
        let (sheets, frames) = pictures_for(&small, 12);
        assert!(sheets.is_empty());
        assert_eq!(frames.len(), 5);
    }

    #[test]
    fn a_player_gets_the_part_it_asks_for_in_chunks() {
        assert_eq!(range_of(Some("bytes=0-"), 100), Some((0, 99)));
        assert_eq!(range_of(Some("bytes=10-19"), 100), Some((10, 19)));
        assert_eq!(range_of(Some("bytes=-10"), 100), Some((90, 99)));
        assert_eq!(range_of(Some("bytes=90-500"), 100), Some((90, 99)));
        assert_eq!(range_of(Some("bytes=100-"), 100), None);
        assert_eq!(range_of(None, 100), Some((0, 99)));
        let big = 10 * CHUNK;
        assert_eq!(range_of(Some("bytes=0-"), big), Some((0, CHUNK - 1)));
        assert_eq!(range_of(Some("bytes=5-"), big), Some((5, CHUNK + 4)));
        assert_eq!(range_of(Some("bytes=0-"), 0), None);
    }
}
