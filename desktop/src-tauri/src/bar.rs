//! The **Yap bar** — Yap's always-there pill, after Wispr Flow's Flow Bar
//! (traced 2026-10-05; `references/wispr-flow/README.md`, beside this repo). It's
//! the `overlay` window (`overlay.rs` holds its Win32 side and the maths):
//!
//! - **Idle** it's a tiny dark pill above the taskbar (Wispr's measured
//!   40 × 8, 14 px up; `flowbar-spec.md`). Hovering it expands it into
//!   🎤 Dictate, ◉ Meeting notes and a ^ menu (Open Yap, New meeting note,
//!   Settings, Hide the bar for 1 hour, Turn off the bar). While a dictation
//!   records or transcribes it's the dictation overlay (waveform, live text);
//!   while a meeting records, a 69 × 30 recording pill (bars, stop; the timer
//!   when hovered).
//! - **Clickable only where it draws something.** The window is click-through
//!   (`WS_EX_TRANSPARENT`). The page reports its interactive rects (the pill's
//!   hover zone, cards, the menu; `bar_regions`), and a poller here watches the
//!   cursor: on a rect, the window takes clicks; off them, clicks go through
//!   again — Electron's `setIgnoreMouseEvents(true, { forward: true })`, done
//!   natively (Wispr's bar does exactly this: WS_EX_TRANSPARENT cleared only
//!   while the pointer rests on the pill). It never takes focus: `focusable:
//!   false` (WS_EX_NOACTIVATE), shown without activating
//!   (`shell::window::show_quietly`), a click answers `WM_MOUSEACTIVATE` with
//!   MA_NOACTIVATE, and should Windows activate it anyway the focus goes
//!   straight back to the app you were in — so 🎤 dictates into that app.
//! - **Follows you.** It sits bottom-centre on the work area of the monitor
//!   with the mouse cursor (not the foreground window), moving there once the
//!   cursor has stayed on another monitor for 200 ms (Wispr: ~340 ms). It
//!   jumps; there's no slide. While a dictation records or transcribes it
//!   stays where the dictation started. The poll is cheap: `GetCursorPos`
//!   every 250 ms, every 30 ms only while the cursor is near the bar, once a
//!   second while it's hidden over a fullscreen app.
//! - **Out of the way in fullscreen.** Over a fullscreen app on its monitor
//!   (a game, a video, a slideshow) the idle pill hides
//!   (`overlay::fullscreen_on`); it always shows while recording. A card
//!   still shows over a borderless fullscreen app (Wispr's call card appears
//!   over a game), but waits out an exclusive-fullscreen one, unseen, until
//!   you alt-tab out.
//! - **Cards.** [`show_card`] / [`update_card`] / [`dismiss_card`] put cards
//!   above the pill — Yap's notices while its main window isn't focused (the
//!   call prompts of `meeting_detect.rs`, as Wispr's "Meeting detected" card;
//!   the calendar's "Design review · In 1 min" reminders from `calendar.rs`;
//!   "update ready" from `updates.rs`), instead of a Windows notification.
//!   They return `false` when the bar is off or hidden for an hour, and
//!   callers fall back to the notification. **One card at a time**, picked
//!   by Yap's notice policy (`notices/policy.rs`: a question before an alert before
//!   a notice before a tip; tips and notices wait out a dictation; stale
//!   ones and repeats within a cooldown dropped); the rest wait their turn.
//!
//! Settings → General → Yap bar: `bar_enabled` (on), `bar_hide_fullscreen`
//! (on), `bar_dictation_buttons` (the dictation capsule's ✕ / ✓: "off" by
//! default, "hover" — only while the pointer is on the capsule, which is a
//! region then so this poller sees it — or "always"; never while the
//! push-to-talk key is held); `overlay_position` puts it at the top instead. With the bar off Yap
//! behaves as before: the overlay only while dictating, notices as Windows
//! notifications.
//!
//! Test mode (`e2e::active`) never reads the real cursor or the window in
//! front: the debug-only [`bar_simulate`] moves a pretend cursor onto a
//! region (exercising the same hit-test and click-through code) and fakes a
//! fullscreen app, and [`bar_debug`] reports the window's real ex-styles.

pub mod menu;
pub mod overlay;
pub mod pointer;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{LazyLock, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Listener, Manager};

use overlay::{Edge, Fullscreen, Rect, Region, Screen};

/// Snapshot for the bar page and Settings (`bar_status` + this event).
const EVENT: &str = "yap-bar";
/// The region under the pointer, `{ region }` (`null` once it left).
const EVENT_POINTER: &str = "yap-bar-pointer";
/// It just moved to another monitor (the page plays its pop-in).
const EVENT_MOVED: &str = "yap-bar-moved";
/// The bar changed a setting itself ("Turn off the bar"): `{ enabled }`,
/// for Settings' copy of the config.
const EVENT_CHANGED: &str = "yap-bar-changed";

/// Monitor follow, fullscreen and visibility checks.
const SLOW_TICK: Duration = Duration::from_millis(250);
/// Hover checks while the cursor is near the bar (or on it).
const FAST_TICK: Duration = Duration::from_millis(30);
/// Hidden over a fullscreen app (a game): a lighter watch until it's over.
const HIDDEN_TICK: Duration = Duration::from_secs(1);
/// Nothing to watch (the bar is off and no dictation shows it).
const IDLE_TICK: Duration = Duration::from_secs(60);
/// The cursor stays on another monitor this long before the bar follows, so
/// a flick across an edge doesn't drag it along (Wispr: ~340 ms).
const FOLLOW_AFTER_MS: u64 = 200;
/// "Near" the bar: within this many px of its window, the poll speeds up.
const NEAR_PX: i32 = 64;
/// CSS px of slack around a region once the pointer is on it (no flicker
/// between clickable and click-through at its edge).
const SLACK: f64 = 6.0;
/// "Hide the bar for 1 hour".
const HIDE_FOR_MS: u64 = 60 * 60_000;
/// How often the auto-hidden-taskbar check (a message to the shell) reruns.
const AUTOHIDE_EVERY_MS: u64 = 10_000;

// ---- cards -------------------------------------------------------------------------

/// A card above the pill. Showing a card with the `id` of one already up
/// replaces it.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    /// Stable key: "call", "update", …
    pub id: String,
    /// "" — a notice: the glyph, title, body, then its buttons; or "call" —
    /// Wispr's "Meeting detected" card: one row with the call app's mark,
    /// the title over a `status` line, and a light split button (`primary`,
    /// with `secondary` and `link` in its ^ menu); the ✕ sits on its corner;
    /// or "answer" — the Voice Assistant's (`assistant.rs`): the question
    /// as a quiet line, the answer's markdown in a scrolling body, a
    /// `status` note under it.
    pub style: &'static str,
    /// The glyph by the title: "call" | "update" | "notes" | "timer" |
    /// "screen" | "error" | "tip" | "dictionary" | "mic" | "clipboard" |
    /// "assistant" | "agent" (Yap Code: an agent done, a step to allow) | "".
    /// On a call card, "calendar" stands in for a missing app mark (a
    /// calendar meeting with no call app).
    pub icon: &'static str,
    /// The call app (`meeting_detect::APPS` id), for its mark.
    pub app: Option<&'static str>,
    pub title: String,
    pub body: String,
    /// The body is markdown — a model's words (an agent's reply, a
    /// routine's answer) — rendered as Chat renders it, its maths, diagrams
    /// and pictures drawn (`BarCard.svelte`). Otherwise it's text, as
    /// written. (An "answer" card's body is always markdown.)
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub markdown: bool,
    /// The line under a call card's title ("Now")…
    pub status: Option<String>,
    /// …after a dot: "live" (green: happening now), "recording" (red),
    /// "soon" (amber: a calendar meeting about to start), "".
    pub dot: &'static str,
    /// The light button on the right.
    pub primary: Option<CardAction>,
    /// The quiet button beside it.
    pub secondary: Option<CardAction>,
    /// A small link on its own line under the buttons (a rarer third answer,
    /// "Don't ask for Teams").
    pub link: Option<CardAction>,
    /// Fades after this long (paused while the pointer is on it), reporting
    /// `expire_action`. `None`: it stays until answered.
    pub timeout_ms: Option<u64>,
    pub expire_action: Option<String>,
    /// What its ✕ reports (`None`: it just closes).
    pub close_action: Option<String>,
    /// What Esc reports while the card is up. The bar never has the keyboard
    /// focus, so Yap watches the key only for as long as such a card shows.
    pub escape_action: Option<String>,
    /// A live countdown on the card ("Starting notes in 7…").
    pub countdown: Option<Countdown>,
    /// A hotkey spec ("kb:120") whose name the page writes in place of
    /// `{key}` in the title and body (`lib/core/hotkeys.js`, as the tooltips'):
    /// the push-to-talk coaching hints.
    pub hotkey: Option<String>,
    /// A calendar reminder's pre-meeting brief (`calendar/brief.rs`), which
    /// the call card unfolds under its row ("Brief").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brief: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CardAction {
    /// Reported to the card's handler when clicked.
    pub id: String,
    pub label: String,
}

impl CardAction {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self { id: id.into(), label: label.into() }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Countdown {
    /// When it reaches zero (unix ms). Whoever showed the card acts then.
    pub until: u64,
    /// "Starting notes in" → "Starting notes in 7…".
    pub label: String,
    /// What it says at zero ("Ending notes…"); the page's default otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub done: Option<String>,
    /// The countdown is the card's headline, big enough to read at a glance
    /// ("Ending notes in 28 s…" with the seconds in a ring), and the title a
    /// line under it: the quiet-meeting countdown.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub headline: bool,
}

impl Countdown {
    /// A countdown line under the card's title.
    pub fn new(until: u64, label: impl Into<String>) -> Self {
        Countdown { until, label: label.into(), done: None, headline: false }
    }
}

/// A card's answers: called (off the main thread) with the clicked action's
/// id, or its expire / close / escape action.
pub type OnAction = Box<dyn Fn(&AppHandle, &str) + Send + Sync + 'static>;

// ---- state -------------------------------------------------------------------------

/// What a dictation is doing (from `yap-state`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
enum Dictation {
    #[default]
    Idle,
    Recording,
    Processing,
    Error,
    /// Just cancelled: "Dictation cancelled · Undo" while its audio is kept.
    Cancelled,
    /// Just pasted, cleaned up by AI: "Cleaned up · Use what I said" for a
    /// few seconds (`as_said.rs`) — or a saved transform's "Polish ✓ ·
    /// Undo" (`transforms.rs`).
    Cleaned,
}

impl Dictation {
    fn from_state(state: &str) -> Self {
        match state {
            "recording" => Self::Recording,
            "processing" | "processing-slow" => Self::Processing,
            "error" => Self::Error,
            "cancelled" => Self::Cancelled,
            "cleaned" => Self::Cleaned,
            _ => Self::Idle,
        }
    }
}

/// The inputs of "is the bar on screen?".
#[derive(Debug, Clone, Copy, Default)]
struct Visibility {
    /// `bar_enabled`.
    enabled: bool,
    dictation: Dictation,
    /// A question to the Voice Assistant is being asked, answered or read
    /// aloud (`assistant.rs`): its capsule shows, as a dictation's does.
    assistant: bool,
    /// Text is being read aloud, or the reading card has a note
    /// (`read_aloud.rs`): the card shows, bar on or off.
    reading: bool,
    /// Snips wait on the bar's tray (`snip/tray.rs`): it shows, bar on or
    /// off, hidden for an hour or over a fullscreen app — they're the
    /// person's own work under way.
    snips: bool,
    /// The screen is being recorded (`recording.rs`): "● Recording 0:12 ■"
    /// shows, bar on or off, hidden for an hour or over a fullscreen app,
    /// and ■ takes a click.
    recording: bool,
    /// Computer use is driving the PC (`computer/indicator.rs`): "Yap is
    /// using your PC · Esc to stop" shows, bar on or off, and the bar never
    /// takes a click (the model's pointer would hit it).
    computer: bool,
    /// A meeting is recording.
    meeting: bool,
    /// "Hide the bar for 1 hour" is running.
    hidden: bool,
    /// What's fullscreen on its monitor (`None` with `bar_hide_fullscreen`
    /// off).
    fullscreen: Fullscreen,
    /// A card is up.
    cards: bool,
}

/// Whether the window is on screen: always while a dictation records,
/// transcribes or just failed (it's the hot-mic indicator, with the bar off
/// too, as the overlay always was) and while the Voice Assistant is asked or
/// answers (its ■ stops the voice); with the bar on, also while a meeting
/// records, and otherwise unless hidden for an hour or over a fullscreen app
/// — though a card still shows over a borderless one (Wispr's call card
/// appears over a game), just not the idle pill.
fn shows(v: Visibility) -> bool {
    if v.dictation != Dictation::Idle || v.assistant || v.reading || v.snips || v.recording || v.computer {
        return true;
    }
    if !v.enabled {
        return false;
    }
    if v.meeting {
        return true;
    }
    if v.hidden {
        return false;
    }
    match v.fullscreen {
        Fullscreen::None => true,
        Fullscreen::Borderless => v.cards,
        Fullscreen::Exclusive => false,
    }
}

/// Whether the bar takes cards: it's on and not hidden for an hour. Over an
/// exclusive-fullscreen app they wait, unseen, until it's over (a call
/// prompt is still there when you alt-tab out; its call ending withdraws
/// it), rather than going to the notification center.
fn takes_cards(v: Visibility) -> bool {
    v.enabled && !v.hidden
}

/// Whether a card would be on screen now (not waiting out an exclusive
/// fullscreen app): what a countdown on it needs.
fn seen_now(v: Visibility) -> bool {
    takes_cards(v) && v.fullscreen != Fullscreen::Exclusive
}

/// Whether the window should take clicks: only while it shows, and only
/// while the cursor is on a region the page reported — with the bar on, or
/// while a dictation or the assistant shows (its ✕ / ✓, Undo and ■ work
/// with the bar off too).
fn clickable(v: Visibility, shown: bool, on_region: bool) -> bool {
    !v.computer && (v.enabled || v.dictation != Dictation::Idle || v.assistant || v.reading || v.snips || v.recording) && shown && on_region
}

/// A monitor change waiting out [`FOLLOW_AFTER_MS`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Pending {
    id: isize,
    since: u64,
}

/// Where the bar should go now (`None`: stay put). `placed` is the screen it
/// was last put on, `current` that monitor read again now (`None` if it was
/// unplugged, or before the first placement), `cursor` the cursor's monitor.
/// - Never placed, or its monitor gone: the cursor's monitor, at once.
/// - The cursor on another monitor: there, once it has stayed
///   [`FOLLOW_AFTER_MS`] — unless `frozen` (a dictation is recording or
///   transcribing: the bar stays where it started).
/// - Its own monitor changed (work area, scale): re-placed there.
fn follow(
    placed: Option<&Screen>,
    current: Option<Screen>,
    cursor: Option<Screen>,
    pending: &mut Option<Pending>,
    frozen: bool,
    now: u64,
) -> Option<Screen> {
    let Some(current) = current else {
        *pending = None;
        return cursor;
    };
    match cursor {
        Some(c) if c.id != current.id && !frozen => match *pending {
            Some(p) if p.id == c.id => {
                if now.saturating_sub(p.since) >= FOLLOW_AFTER_MS {
                    *pending = None;
                    return Some(c);
                }
            }
            _ => *pending = Some(Pending { id: c.id, since: now }),
        },
        _ => *pending = None,
    }
    (placed != Some(&current)).then_some(current)
}

struct State {
    enabled: bool,
    hide_fullscreen: bool,
    /// "app" | "light" | "dark" (`bar_theme`): which `--bar-*` colours the
    /// page uses ("app": the same as Yap's windows, resolved by the page).
    theme: &'static str,
    /// "hover" | "always" | "off" (`bar_dictation_buttons`): the dictation
    /// capsule's ✕ / ✓.
    dictation_buttons: &'static str,
    edge: Edge,
    /// The dictation hotkey and meeting-notes shortcut specs, for tooltips.
    hotkey: String,
    meeting_hotkey: Option<String>,
    /// The Read aloud shortcut, for 🔊's tooltip.
    read_hotkey: Option<String>,
    /// The Snip to Chat shortcut, for ✂'s tooltip.
    snip_hotkey: Option<String>,
    /// The quick-note button (`bar_quick_note`, off by default) and its
    /// shortcut, for its tooltip.
    quick_note: bool,
    quick_note_hotkey: Option<String>,
    /// "Hide the bar for 1 hour" until (unix ms), 0 = not hidden.
    hidden_until: u64,
    dictation: Dictation,
    /// Where a question to the Voice Assistant is (`yap-assistant`).
    assistant: crate::chat::assistant::Phase,
    /// The reading card is up (`read_aloud.rs`).
    reading: bool,
    /// How many snips wait on the bar's tray (`snip/tray.rs`).
    snips: usize,
    /// The screen is being recorded (`recording.rs`).
    recording: Option<RecordingLine>,
    /// Computer use is driving the PC: the latest action's summary
    /// (`computer/indicator.rs`).
    computer: Option<String>,
    meeting: bool,
    /// What's fullscreen on the bar's monitor (whatever the setting).
    fullscreen: Fullscreen,
    /// One of Yap's own windows is in front under "1 agent working"'s place
    /// (`overlay::yap_under_chip`): the chip steps aside.
    over_yap: bool,
    /// What the window was last told to be.
    shown: bool,
    /// The page's interactive rects.
    regions: Vec<Region>,
    /// The window takes clicks (`WS_EX_TRANSPARENT` cleared).
    interactive: bool,
    /// The region under the cursor while interactive.
    pointer: Option<String>,
    /// The cursor is near the window (the poll speeds up).
    near: bool,
    /// The window is its compact size (`overlay::COMPACT_WIDTH`): only the
    /// idle pill shows ([`wants_compact`]).
    compact: bool,
    /// The page drew something besides the idle pill (`bar_regions`' `busy`):
    /// a card, a line, a pointer, the opened pill. Busy until it says.
    page_busy: bool,
    /// When the window last grew for something new (unix ms): it stays full a
    /// moment, so the page can draw it and say so before a shrink is weighed.
    grown_at: u64,
    /// The screen the bar was last placed on, and the rect it was put at.
    placed: Option<Screen>,
    rect: Option<Rect>,
    /// Place again even if the screen didn't change (the edge setting did).
    replace: bool,
    pending: Option<Pending>,
    /// When the auto-hidden-taskbar check last ran (unix ms).
    autohide_at: u64,
    /// Every card asked for, on screen or waiting its turn (`notices/policy.rs`
    /// decides which one shows: one at a time).
    cards: Vec<Card>,
    handlers: HashMap<String, OnAction>,
    /// When each card was asked for, and whether it has been on screen.
    queued: HashMap<String, (u64, bool)>,
    /// The card on screen, if any.
    front: Option<String>,
    /// The last foreground window that wasn't Yap's: where the focus goes
    /// back to if a click activates the bar after all.
    prev_front: isize,
    /// Test mode's pretend cursor (`bar_simulate`).
    sim_cursor: Option<(i32, i32)>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            enabled: true,
            hide_fullscreen: true,
            theme: "app",
            dictation_buttons: "off",
            edge: Edge::Bottom,
            hotkey: String::new(),
            meeting_hotkey: None,
            read_hotkey: None,
            snip_hotkey: None,
            quick_note: false,
            quick_note_hotkey: None,
            hidden_until: 0,
            dictation: Dictation::Idle,
            assistant: crate::chat::assistant::Phase::Idle,
            reading: false,
            snips: 0,
            recording: None,
            computer: None,
            meeting: false,
            fullscreen: Fullscreen::None,
            over_yap: false,
            shown: false,
            regions: Vec::new(),
            interactive: false,
            pointer: None,
            near: false,
            compact: false,
            page_busy: true,
            grown_at: 0,
            placed: None,
            rect: None,
            replace: false,
            pending: None,
            autohide_at: 0,
            cards: Vec::new(),
            handlers: HashMap::new(),
            queued: HashMap::new(),
            front: None,
            prev_front: 0,
            sim_cursor: None,
        }
    }
}

impl State {
    /// What's fullscreen, as far as the bar cares (`bar_hide_fullscreen`).
    fn fullscreen(&self) -> Fullscreen {
        if self.hide_fullscreen {
            self.fullscreen
        } else {
            Fullscreen::None
        }
    }

    /// A dictation or a question to the assistant has the capsule.
    fn busy(&self) -> bool {
        self.dictation != Dictation::Idle || self.assistant != crate::chat::assistant::Phase::Idle
    }

    /// Something to watch the cursor for: the bar is on, or something shows
    /// with it off (a dictation, the assistant, the reading card).
    fn watching(&self) -> bool {
        self.enabled || self.busy() || self.reading || self.snips > 0 || self.recording.is_some() || self.computer.is_some()
    }

    fn visibility(&self, now: u64) -> Visibility {
        Visibility {
            enabled: self.enabled,
            dictation: self.dictation,
            assistant: self.assistant != crate::chat::assistant::Phase::Idle,
            reading: self.reading,
            snips: self.snips > 0,
            recording: self.recording.is_some(),
            computer: self.computer.is_some(),
            meeting: self.meeting,
            hidden: self.hidden_until > now,
            fullscreen: self.fullscreen(),
            cards: self.front.is_some(),
        }
    }

    /// The card on screen.
    fn front_card(&self) -> Option<&Card> {
        let id = self.front.as_deref()?;
        self.cards.iter().find(|c| c.id == id)
    }

    /// Take card `id` out (answered, withdrawn, or dropped as stale): its
    /// handler, if it was there.
    fn remove_card(&mut self, id: &str) -> Option<Option<OnAction>> {
        let before = self.cards.len();
        self.cards.retain(|c| c.id != id);
        self.queued.remove(id);
        if self.front.as_deref() == Some(id) {
            self.front = None;
        }
        let handler = self.handlers.remove(id);
        (self.cards.len() != before).then_some(handler)
    }
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(|| Mutex::new(State::default()));
/// The bar takes cards right now ([`takes_cards`]), readable without the
/// lock (`meeting_detect` asks while holding its own)…
static CARDS: AtomicBool = AtomicBool::new(false);
/// …and they'd be on screen ([`seen_now`]).
static CARDS_SEEN: AtomicBool = AtomicBool::new(false);
/// Wakes the poller (a state change, new regions, a card, Esc).
static WAKE: Mutex<Option<mpsc::Sender<()>>> = Mutex::new(None);
/// Windows activated the bar after all (`WM_ACTIVATE`): give the focus back.
static ACTIVATED: AtomicBool = AtomicBool::new(false);
/// Esc was pressed while a card with an `escape_action` was up.
static ESCAPED: AtomicBool = AtomicBool::new(false);
static APP: OnceLock<AppHandle> = OnceLock::new();

/// Never held while touching windows, emitting, or taking another module's
/// lock: `run_on_main_thread` runs at once when called on the main thread,
/// and window calls wait on it.
fn lock() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|p| p.into_inner())
}

/// How long the window stays full after growing for something new, before
/// a shrink back to compact is weighed (the page draws it and says so first).
const GROWN_HOLD_MS: u64 = 1_500;

/// **Only the idle pill shows** — no card, line, pointer, menu, dictation,
/// meeting or reading, the pointer nowhere near, the page saying so — so the
/// window may be its compact size (`overlay::size_on`). Pure.
fn wants_compact(s: &State, now: u64) -> bool {
    let idle_pill = s.regions.iter().all(|r| r.id == "pill" && r.w <= 90.0 && r.h <= 32.0);
    s.shown
        && !s.near
        && !s.interactive
        && s.pointer.is_none()
        && !s.page_busy
        && idle_pill
        && s.front.is_none()
        && s.computer.is_none()
        && !s.reading
        && s.snips == 0
        && s.recording.is_none()
        && !s.meeting
        && s.dictation == Dictation::Idle
        && s.assistant == crate::chat::assistant::Phase::Idle
        && now.saturating_sub(s.grown_at) >= GROWN_HOLD_MS
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn wake() {
    if let Some(tx) = WAKE.lock().unwrap_or_else(|p| p.into_inner()).as_ref() {
        let _ = tx.send(());
    }
}

/// From the window procedure (`WM_ACTIVATE`): quick, never blocks.
fn on_activated() {
    ACTIVATED.store(true, Ordering::Relaxed);
    wake();
}

/// From the Esc watch's keyboard hook: quick, never blocks.
#[cfg(windows)]
fn on_escape_key() {
    ESCAPED.store(true, Ordering::Relaxed);
    wake();
}

// ---- snapshot ------------------------------------------------------------------------

/// What the bar page (and Settings) render.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    enabled: bool,
    hide_fullscreen: bool,
    /// "app" | "light" | "dark": the page sets `data-bar-theme` from it
    /// ("app" = the theme of Yap's windows, `config.theme`, as the page
    /// resolves it: desktop/src/lib/core/appearance.js).
    theme: &'static str,
    /// The dictation capsule's ✕ / ✓ while it records: "off" (the default) |
    /// "hover" (only while the pointer is on it) | "always". None while the
    /// push-to-talk key is held, whatever this says (the page follows the
    /// gesture).
    dictation_buttons: &'static str,
    /// On screen right now.
    shown: bool,
    /// "bottom" | "top" (`overlay_position`).
    edge: &'static str,
    /// "Hide the bar for 1 hour": until when (unix ms).
    hidden_until: Option<u64>,
    /// "none" | "borderless" (the idle pill hides; cards still show) |
    /// "exclusive" (everything waits), with `bar_hide_fullscreen` on.
    fullscreen: &'static str,
    /// The dictation hotkey spec ("kb:120"), for the 🎤 tooltip.
    hotkey: String,
    /// The meeting-notes shortcut spec, if one is set, for the ◉ tooltip.
    meeting_hotkey: Option<String>,
    /// The Read aloud shortcut spec, if one is set, for the 🔊 tooltip.
    read_hotkey: Option<String>,
    /// The Snip to Chat shortcut spec, if one is set, for the ✂ tooltip.
    snip_hotkey: Option<String>,
    /// The quick-note button is on the open bar (`bar_quick_note`)…
    quick_note: bool,
    /// …and its shortcut spec, if one is set, for its tooltip.
    quick_note_hotkey: Option<String>,
    /// `meetings::recorder::state()`: `{ recording, noteId, elapsedSecs }`.
    meeting: serde_json::Value,
    /// A live call ◉ would record ("Record this Teams call").
    call: Option<String>,
    /// Where a question to the Voice Assistant is: "idle" | "listening" |
    /// "thinking" | "speaking" (the capsule's assistant variant).
    assistant: crate::chat::assistant::Phase,
    /// The reading card is up (its content: `yap-read`, `read_aloud.rs`).
    reading: bool,
    /// The snips waiting on the bar's tray, in order (`snip/tray.rs`: Shift
    /// held as you let go): its thumbnails, Send to Chat and ✕.
    snips: Vec<crate::snip::tray::Shot>,
    /// The screen is being recorded (`recording.rs`): "● Recording 0:12 ■".
    recording: Option<RecordingLine>,
    /// Computer use is driving the PC: its latest action's summary
    /// (`computer/indicator.rs`), "Yap is using your PC · Esc to stop".
    computer: Option<String>,
    /// The card on screen (none or one: `notices/policy.rs` shows them one at a
    /// time)…
    cards: Vec<Card>,
    /// …and the ids of those waiting their turn.
    waiting: Vec<String>,
    /// The first-use pointers still due (`bar/pointer.rs`), for someone
    /// who has never dictated.
    first_use: Option<pointer::Due>,
    /// Agents sent out not over yet (`agents/`: queued, running or asking):
    /// the bar says "1 agent working" while it's idle, and a click opens the
    /// newest (`bar_action "agents"`)…
    agents: usize,
    /// …and the Code chats at work on the person's own words (14 Nov 2026,
    /// `agents/direct.rs`): "Claude is working", never "an agent" — the
    /// chat's own session, as Claude Code's own app has it.
    chats: usize,
    /// **Who works each of those chats** (19 Dec 2026), newest first:
    /// "Claude", or the model of Yap's own harness ("ChatGPT is working":
    /// `agents/harness.rs` `who`). The maintainer: "the pill … switches to
    /// ChatGPT or whatever model is working".
    who: Vec<String>,
    /// A phone connected with Remote Control on (its name): the bar's small
    /// phone mark beside "1 agent working" (`link.rs` `remote_phone`).
    phone: Option<String>,
    /// One of Yap's own windows is in front under "1 agent working"'s place (16 Nov
    /// 2026: the main window maximised, the chip clipped its message box's edge): the
    /// chip steps aside — Chat says what's at work itself.
    over_yap: bool,
}

pub fn status() -> Status {
    // Other modules' state first: never with this module's lock held.
    let meeting = crate::meetings::recorder::state();
    let call = crate::calls::meeting_detect::tray_item().map(|(_, label)| label);
    let first_use = pointer::status();
    let (agents, chats) = crate::agents::store::live_counts();
    let who = crate::agents::store::live_workers();
    let phone = crate::link::remote_phone();
    let snips = crate::snip::tray::shown();
    let now = now_ms();
    let s = lock();
    Status {
        enabled: s.enabled,
        hide_fullscreen: s.hide_fullscreen,
        theme: s.theme,
        dictation_buttons: s.dictation_buttons,
        shown: s.shown,
        edge: s.edge.as_str(),
        hidden_until: (s.hidden_until > now).then_some(s.hidden_until),
        fullscreen: s.fullscreen().as_str(),
        hotkey: s.hotkey.clone(),
        meeting_hotkey: s.meeting_hotkey.clone(),
        read_hotkey: s.read_hotkey.clone(),
        snip_hotkey: s.snip_hotkey.clone(),
        quick_note: s.quick_note,
        quick_note_hotkey: s.quick_note_hotkey.clone(),
        meeting,
        call,
        assistant: s.assistant,
        reading: s.reading,
        snips,
        recording: s.recording.clone(),
        computer: s.computer.clone(),
        cards: s.front_card().cloned().into_iter().collect(),
        waiting: s
            .cards
            .iter()
            .filter(|c| s.front.as_deref() != Some(c.id.as_str()))
            .map(|c| c.id.clone())
            .collect(),
        first_use,
        agents,
        chats,
        who,
        phone,
        over_yap: s.over_yap,
    }
}

fn emit(app: &AppHandle) {
    // Whatever the status brings, the page has the whole window to draw it in.
    grow(app);
    let _ = app.emit(EVENT, status());
}

/// **The window full size again** (from compact), held a moment
/// ([`GROWN_HOLD_MS`]) while the page draws what's new.
fn grow(app: &AppHandle) {
    let placed = {
        let mut s = lock();
        s.grown_at = now_ms();
        if !s.compact {
            return;
        }
        s.compact = false;
        (s.placed, s.edge)
    };
    #[cfg(windows)]
    if let (Some(screen), edge) = placed {
        place(app, screen, edge, false);
    }
    #[cfg(not(windows))]
    let _ = (app, placed);
}

/// **The window at the size the bar's state wants**: compact while only the
/// idle pill shows ([`wants_compact`]), full otherwise. Called each poll.
fn refit(app: &AppHandle) {
    let placed = {
        let mut s = lock();
        let want = wants_compact(&s, now_ms());
        if want == s.compact || s.placed.is_none() {
            return;
        }
        s.compact = want;
        (s.placed, s.edge)
    };
    #[cfg(windows)]
    if let (Some(screen), edge) = placed {
        place(app, screen, edge, false);
    }
    #[cfg(not(windows))]
    let _ = (app, placed);
}

/// Send the page the bar's status again (the first-use pointers changed:
/// the first-run setup came or went).
pub(crate) fn refresh(app: &AppHandle) {
    emit(app);
}

// ---- the window ----------------------------------------------------------------------

fn window(app: &AppHandle) -> Option<tauri::WebviewWindow> {
    app.get_webview_window(overlay::LABEL)
}

/// Run `f` on the main thread (where the window lives). At once when
/// already there — so never call this with the state lock held.
fn on_main(app: &AppHandle, f: impl FnOnce(&AppHandle) + Send + 'static) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || f(&handle));
}

/// Show or hide the window. Showing never activates it
/// (`shell::window::show_quietly`: `focusable: false` alone doesn't stop
/// tao's show from activating it) and puts it on top of the always-on-top
/// band.
fn set_shown(app: &AppHandle, shown: bool) {
    on_main(app, move |app| {
        let Some(w) = window(app) else { return };
        if shown {
            // Minimised from outside while it was hidden: back first, so it
            // never shows as Windows' 160 × 28 strip (`place`).
            #[cfg(windows)]
            if let Ok(hwnd) = w.hwnd() {
                if overlay::win::is_iconic(hwnd.0) {
                    tracing::info!("bar: minimised from outside while hidden; back at its own size");
                    overlay::win::restore_quietly(hwnd.0);
                }
            }
            crate::shell::window::show_quietly(&w);
            overlay::force_topmost(&w);
        } else {
            let _ = w.hide();
        }
    });
}

fn set_click_through(app: &AppHandle, on: bool) {
    on_main(app, move |app| {
        #[cfg(windows)]
        if let Some(Ok(hwnd)) = window(app).map(|w| w.hwnd()) {
            overlay::win::set_click_through(hwnd.0, on);
        }
        #[cfg(not(windows))]
        if let Some(w) = window(app) {
            let _ = w.set_ignore_cursor_events(on);
        }
    });
}

/// Put the window on `screen` at its one size there ([`overlay::size_on`]).
/// A move to a monitor with another scale makes Windows resize it
/// (`WM_DPICHANGED`, which tao answers keeping its logical size: the same
/// size), so it's checked again after.
///
/// Never from the size Windows reports (19 Nov 2026): minimised from outside
/// (Win+M, Show desktop, a shake of another window), the bar's rect is
/// Windows' 160 × 28 strip for a minimised window. Placing it at that size
/// moved the strip to the bottom of the screen, and once Windows restored
/// it, it stayed that size: the page clipped inside, a recording showing
/// nothing, a hover a small square. Minimised, it's put back first, shown
/// without activating; hidden (over a fullscreen app), it waits until it's
/// shown ([`set_shown`]).
#[cfg(windows)]
fn place(app: &AppHandle, screen: Screen, edge: Edge, moved_monitor: bool) {
    on_main(app, move |app| {
        let Some(Ok(hwnd)) = window(app).map(|w| w.hwnd()) else { return };
        let hwnd = hwnd.0;
        if overlay::win::is_iconic(hwnd) {
            if !lock().shown {
                return;
            }
            tracing::info!("bar: minimised from outside; back at its own size");
            overlay::win::restore_quietly(hwnd);
        }
        let compact = lock().compact;
        let target = overlay::place(&screen, overlay::size_on(&screen, compact), edge);
        let mut rect = overlay::win::window_rect(hwnd);
        for _ in 0..3 {
            if rect.is_none_or(|now| now == target) {
                break;
            }
            overlay::win::set_rect(hwnd, target);
            rect = overlay::win::window_rect(hwnd);
        }
        {
            let mut s = lock();
            s.placed = Some(screen);
            s.rect = rect;
        }
        if moved_monitor {
            let _ = app.emit(EVENT_MOVED, ());
        }
    });
}

// ---- the poller ----------------------------------------------------------------------

/// The cursor: the real one, or test mode's pretend one.
fn cursor() -> Option<(i32, i32)> {
    if crate::shell::e2e::active() && !crate::shell::e2e::real_cursor() {
        return lock().sim_cursor;
    }
    #[cfg(windows)]
    {
        overlay::win::cursor()
    }
    #[cfg(not(windows))]
    None
}

fn poller(app: AppHandle, rx: mpsc::Receiver<()>) {
    let mut last_slow = 0u64;
    loop {
        let timeout = {
            let s = lock();
            let watching = s.watching();
            if !watching {
                IDLE_TICK
            } else if s.interactive || s.near {
                FAST_TICK
            } else if !s.shown && s.fullscreen() != Fullscreen::None {
                HIDDEN_TICK
            } else {
                SLOW_TICK
            }
        };
        match rx.recv_timeout(timeout) {
            Ok(()) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        while rx.try_recv().is_ok() {} // one pass covers a burst of wake-ups
        if ACTIVATED.swap(false, Ordering::Relaxed) {
            give_focus_back();
        }
        if ESCAPED.swap(false, Ordering::Relaxed) {
            escape(&app);
        }
        let now = now_ms();
        let cursor = cursor();
        if now.saturating_sub(last_slow) >= SLOW_TICK.as_millis() as u64 {
            last_slow = now;
            #[cfg(windows)]
            {
                follow_cursor(&app, cursor, now);
                check_fullscreen(&app);
            }
            // A held card's dictation over, a pinned one let go, a wait gone
            // stale: maybe another card's turn.
            repick(&app);
            apply(&app);
        }
        hover(&app, cursor);
        refit(&app);
    }
}

/// Follow the cursor's monitor (see [`follow`]).
#[cfg(windows)]
fn follow_cursor(app: &AppHandle, cursor: Option<(i32, i32)>, now: u64) {
    use overlay::win;
    let (placed, put_at, shown, frozen, edge, replace, autohide_due) = {
        let s = lock();
        let watching = s.watching();
        if !watching {
            return;
        }
        (
            s.placed,
            s.rect,
            s.shown,
            // A dictation, or a question to the assistant until its answer
            // has been said: the bar stays where it started.
            s.dictation == Dictation::Recording
                || s.dictation == Dictation::Processing
                || s.assistant != crate::chat::assistant::Phase::Idle
                // Computer use: the model's pointer moves, the bar stays put.
                || s.computer.is_some(),
            s.edge,
            s.replace,
            now.saturating_sub(s.autohide_at) >= AUTOHIDE_EVERY_MS,
        )
    };
    // No cursor (the lock screen or a UAC prompt has the input): stay put.
    // Test mode without a pretend cursor: the primary monitor.
    let point = match cursor {
        Some(p) => p,
        None if crate::shell::e2e::active() => (0, 0),
        None => return,
    };
    // The cursor's monitor (its auto-hidden taskbars are read only if the bar
    // goes there, below).
    let cursor_screen = win::screen_at(point, false);
    // The bar's own monitor again: its auto-hidden taskbars are re-checked
    // only now and then (a message to the shell), else carried over.
    let current = placed.and_then(|p| {
        win::screen(p.id, autohide_due).map(|mut s| {
            if !autohide_due {
                s.autohide_bottom = p.autohide_bottom;
                s.autohide_top = p.autohide_top;
            }
            s
        })
    });
    // Shown, but not where the bar put it: minimised from outside (Win+M,
    // Show desktop) or sized by something else (its monitor's scale
    // changed). Placed again, which puts it back whole (`place`).
    let astray = shown
        && put_at.is_some()
        && win::bar_hwnd().is_some_and(|h| win::is_iconic(h) || win::window_rect(h) != put_at);
    let target = {
        let mut s = lock();
        if autohide_due {
            s.autohide_at = now;
        }
        s.replace = false;
        let mut pending = s.pending;
        let target = follow(placed.as_ref(), current, cursor_screen, &mut pending, frozen, now);
        s.pending = pending;
        target.or(if replace || astray { current.or(cursor_screen) } else { None })
    };
    if let Some(screen) = target {
        let moved = placed.is_some_and(|p| p.id != screen.id);
        // Going to another monitor: read its auto-hidden taskbars now.
        let screen = if moved || placed.is_none() { win::screen(screen.id, true).unwrap_or(screen) } else { screen };
        place(app, screen, edge, moved);
    }
}

/// What's fullscreen on the bar's monitor? (Not read in test mode, where
/// `bar_simulate` stands in.)
#[cfg(windows)]
fn check_fullscreen(app: &AppHandle) {
    if crate::shell::e2e::active() {
        return;
    }
    let (wanted, enabled, screen, edge, before, over_before) = {
        let s = lock();
        (s.hide_fullscreen && s.enabled, s.enabled, s.placed, s.edge, s.fullscreen, s.over_yap)
    };
    let foreign = overlay::win::foreign_foreground();
    // The window in front, read once (only while the bar is on and placed).
    let front = if enabled && screen.is_some() { overlay::win::front() } else { None };
    let fullscreen = match (wanted, screen) {
        (true, Some(screen)) => {
            // Exclusive mode or a slideshow is asked about only when the
            // window in front covers the bar's monitor (cheaper, and a game
            // on another monitor leaves this one's bar alone).
            let covers = front.as_ref().is_some_and(|f| f.rect.covers(&screen.monitor));
            let quns = if covers { overlay::win::notification_state() } else { 0 };
            overlay::fullscreen_on(front.as_ref(), quns, &screen)
        }
        _ => Fullscreen::None,
    };
    // "1 agent working" steps aside over Yap's own window (never over the bar itself, activated after all).
    let over_yap = screen.is_some_and(|screen| !overlay::win::bar_in_front() && overlay::yap_under_chip(front.as_ref(), &screen, edge));
    {
        let mut s = lock();
        s.fullscreen = fullscreen;
        s.over_yap = over_yap;
        if foreign != 0 {
            s.prev_front = foreign;
        }
    }
    if fullscreen != before {
        tracing::info!(fullscreen = fullscreen.as_str(), "bar: fullscreen");
    }
    if fullscreen != before || over_yap != over_before {
        emit(app);
    }
}

/// Show or hide the window as [`shows`] says, and keep [`CARDS`] current.
fn apply(app: &AppHandle) {
    let now = now_ms();
    let (change, takes, seen) = {
        let mut s = lock();
        let v = s.visibility(now);
        let want = shows(v);
        let change = (want != s.shown).then(|| {
            s.shown = want;
            if !want {
                s.interactive = false;
                s.pointer = None;
            }
            want
        });
        (change, takes_cards(v), seen_now(v))
    };
    let has_window = window(app).is_some();
    CARDS.store(takes && has_window, Ordering::Relaxed);
    CARDS_SEEN.store(seen && has_window, Ordering::Relaxed);
    sync_escape();
    if let Some(shown) = change {
        tracing::info!(shown, "bar: {}", if shown { "shown" } else { "hidden" });
        if !shown {
            set_click_through(app, true);
        }
        set_shown(app, shown);
        emit(app);
    }
}

/// Clickable while the cursor is on a region, click-through otherwise.
fn hover(app: &AppHandle, cursor: Option<(i32, i32)>) {
    #[cfg(windows)]
    let geometry = window(app)
        .and_then(|w| w.hwnd().ok())
        .and_then(|h| overlay::win::window_rect(h.0).map(|r| (r, overlay::win::window_scale(h.0))));
    #[cfg(not(windows))]
    let geometry: Option<(Rect, f64)> = None;
    let Some((rect, scale)) = geometry else {
        tracing::debug!("bar: hover: no window geometry");
        return;
    };
    let (toggle, pointer, became_interactive) = {
        let mut s = lock();
        s.near = cursor.is_some_and(|(x, y)| rect.inflate(NEAR_PX).contains(x, y));
        let slack = if s.interactive { SLACK } else { 0.0 };
        let hit = cursor
            .and_then(|c| overlay::region_at(&s.regions, c, (rect.left, rect.top), scale, slack))
            .map(|r| r.id.clone());
        let want = clickable(s.visibility(now_ms()), s.shown, hit.is_some());
        if hit.is_some() != s.pointer.is_some() || want != s.interactive {
            tracing::debug!(?cursor, ?rect, scale, ?hit, want, shown = s.shown, regions = s.regions.len(), "bar: hover");
        }
        let toggle = (want != s.interactive).then_some(want);
        s.interactive = want;
        let region = if want { hit } else { None };
        let pointer = (region != s.pointer).then(|| region.clone());
        s.pointer = region;
        (toggle, pointer, toggle == Some(true))
    };
    if became_interactive {
        // Where the focus goes back to, should a click activate the bar.
        #[cfg(windows)]
        if !crate::shell::e2e::active() {
            let fg = overlay::win::foreign_foreground();
            if fg != 0 {
                lock().prev_front = fg;
            }
        }
    }
    if let Some(interactive) = toggle {
        set_click_through(app, !interactive);
    }
    if let Some(region) = pointer {
        let _ = app.emit(EVENT_POINTER, serde_json::json!({ "region": region }));
    }
}

/// The bar got activated after all (a WebView2 quirk): the app you were in
/// gets the focus back, so typing and pasting carry on there — unless the
/// click opened one of Yap's windows (a card's Open in Chat): that one keeps
/// it, rather than going behind the app (a game in borderless full screen).
fn give_focus_back() {
    #[cfg(windows)]
    {
        if crate::shell::e2e::active() || !overlay::win::bar_in_front() {
            return;
        }
        if crate::shell::window::brought_forward_within(2_000) {
            tracing::info!("bar: a click opened a Yap window; the focus stays with it");
            return;
        }
        let prev = lock().prev_front;
        tracing::info!("bar: activated by a click; giving the focus back");
        overlay::win::give_back_focus(prev);
    }
}

/// Esc while the card on screen has an `escape_action` — or while the
/// reading card is up: it stops reading.
fn escape(app: &AppHandle) {
    let (reading, target) = {
        let s = lock();
        (s.reading, s.front_card().and_then(|c| c.escape_action.clone().map(|a| (c.id.clone(), a))))
    };
    if reading {
        tracing::info!("bar: Esc stops reading aloud");
        crate::voice::read_aloud::stop(app);
        return;
    }
    if let Some((id, action)) = target {
        tracing::info!(card = %id, "bar: Esc");
        card_action(app, &id, &action);
    }
}

// ---- public API ---------------------------------------------------------------------

/// Start the bar (app setup, main thread): make the overlay window the bar
/// window, then the poller.
pub fn init(app: &AppHandle) {
    let _ = APP.set(app.clone());
    let cfg = crate::config::load();
    {
        let mut s = lock();
        read_config(&mut s, &cfg);
        s.meeting = crate::meetings::recorder::is_recording();
    }
    if let Some(w) = window(app) {
        #[cfg(windows)]
        if let Ok(hwnd) = w.hwnd() {
            overlay::win::install(hwnd.0, on_activated);
        }
        // As before the bar: click-through and on top (tao's flags; the
        // ex-style itself is kept by `overlay::win`). Its one size, in
        // logical px — it never resizes with what it shows.
        let _ = w.set_ignore_cursor_events(true);
        let _ = w.set_always_on_top(true);
        let _ = w.set_size(tauri::LogicalSize::new(overlay::WIDTH, overlay::HEIGHT));
    }
    let (tx, rx) = mpsc::channel();
    let _ = tx.send(());
    *WAKE.lock().unwrap_or_else(|p| p.into_inner()) = Some(tx);
    let handle = app.clone();
    if let Err(e) = std::thread::Builder::new()
        .name("yap-bar".into())
        .spawn(move || poller(handle, rx))
    {
        tracing::warn!("bar: couldn't start ({e})");
    }
    // A meeting starting or stopping (the recording pill), a call coming or
    // going (◉'s tooltip).
    let h = app.clone();
    app.listen("yap-meeting-state", move |event| {
        let recording = serde_json::from_str::<serde_json::Value>(event.payload())
            .ok()
            .and_then(|v| v["recording"].as_bool())
            .unwrap_or(false);
        lock().meeting = recording;
        crate::notices::policy::on_meeting(recording);
        if !repick(&h) {
            emit(&h);
        }
        wake();
    });
    let h = app.clone();
    app.listen("yap-meeting-detect", move |_| emit(&h));
    // A question to the Voice Assistant (assistant.rs): the capsule shows
    // while it's asked, answered and read aloud.
    let h = app.clone();
    app.listen("yap-assistant", move |event| {
        let phase = serde_json::from_str::<serde_json::Value>(event.payload())
            .ok()
            .and_then(|v| serde_json::from_value::<crate::chat::assistant::Phase>(v["phase"].clone()).ok())
            .unwrap_or_default();
        lock().assistant = phase;
        repick(&h);
        apply(&h);
        emit(&h);
        wake();
    });
    tracing::info!(enabled = cfg.bar_enabled, "bar: started");
}

/// `bar_theme` as the page wants it: "light" or "dark" as written, anything
/// else "app" (the default: Yap's own theme), so an unknown value from a
/// newer or older Yap stays readable.
fn theme_from_config(value: &str) -> &'static str {
    if value.eq_ignore_ascii_case("dark") {
        "dark"
    } else if value.eq_ignore_ascii_case("light") {
        "light"
    } else {
        "app"
    }
}

/// `bar_dictation_buttons` as the page wants it: "hover" or "always" as
/// written, anything else the default, "off".
fn dictation_buttons_from_config(value: &str) -> &'static str {
    if value.eq_ignore_ascii_case("hover") {
        "hover"
    } else if value.eq_ignore_ascii_case("always") {
        "always"
    } else {
        "off"
    }
}

fn read_config(s: &mut State, cfg: &crate::config::YapConfig) -> bool {
    pointer::sync(cfg);
    let edge = Edge::from_config(&cfg.overlay_position);
    // Read loosely: the meeting-notes shortcut may not exist in this build.
    let meeting_hotkey = serde_json::to_value(cfg)
        .ok()
        .and_then(|v| v.get("meetingHotkey").and_then(|h| h.as_str()).map(str::to_string))
        .filter(|h| !h.is_empty());
    let read_hotkey = Some(cfg.read_hotkey.clone()).filter(|h| !h.trim().is_empty());
    let snip_hotkey = Some(cfg.snip_hotkey.clone()).filter(|h| !h.trim().is_empty());
    let quick_note_hotkey = Some(cfg.quick_note_hotkey.clone()).filter(|h| !h.trim().is_empty());
    let theme = theme_from_config(&cfg.bar_theme);
    let dictation_buttons = dictation_buttons_from_config(&cfg.bar_dictation_buttons);
    let changed = s.enabled != cfg.bar_enabled
        || s.hide_fullscreen != cfg.bar_hide_fullscreen
        || s.theme != theme
        || s.dictation_buttons != dictation_buttons
        || s.edge != edge
        || s.hotkey != cfg.hotkey
        || s.meeting_hotkey != meeting_hotkey
        || s.read_hotkey != read_hotkey
        || s.snip_hotkey != snip_hotkey
        || s.quick_note != cfg.bar_quick_note
        || s.quick_note_hotkey != quick_note_hotkey;
    s.replace |= s.edge != edge;
    s.enabled = cfg.bar_enabled;
    s.hide_fullscreen = cfg.bar_hide_fullscreen;
    s.theme = theme;
    s.dictation_buttons = dictation_buttons;
    s.edge = edge;
    s.hotkey = cfg.hotkey.clone();
    s.meeting_hotkey = meeting_hotkey;
    s.read_hotkey = read_hotkey;
    s.snip_hotkey = snip_hotkey;
    s.quick_note = cfg.bar_quick_note;
    s.quick_note_hotkey = quick_note_hotkey;
    changed
}

/// Settings were saved (`save_config`): apply the bar settings at once.
pub fn sync(app: &AppHandle, cfg: &crate::config::YapConfig) {
    let changed = read_config(&mut lock(), cfg);
    if changed {
        tracing::info!(enabled = cfg.bar_enabled, fullscreen = cfg.bar_hide_fullscreen, "bar: settings changed");
        apply(app);
        emit(app);
        wake();
    }
}

/// A dictation changed state (`yap-state`). Starting one puts the bar on
/// the cursor's monitor at once, where it stays until the dictation is over.
/// Called from the `yap-state` listener: it never locks the pipeline.
pub fn on_pipeline_state(app: &AppHandle, state: &str) {
    let d = Dictation::from_state(state);
    if d != Dictation::Idle {
        grow(app);
    }
    let starting = {
        let mut s = lock();
        let starting = d == Dictation::Recording && s.dictation != Dictation::Recording;
        s.dictation = d;
        if starting {
            s.pending = None;
        }
        starting
    };
    #[cfg(windows)]
    if starting {
        let (placed, edge) = {
            let s = lock();
            (s.placed, s.edge)
        };
        if let Some(screen) = cursor().and_then(|c| overlay::win::screen_at(c, false)) {
            if placed.map(|p| p.id) != Some(screen.id) {
                let screen = overlay::win::screen(screen.id, true).unwrap_or(screen);
                place(app, screen, edge, placed.is_some());
            }
        }
    }
    #[cfg(not(windows))]
    let _ = starting;
    // Tips and notices wait out a dictation (`notices/policy.rs`): one on screen
    // steps back now; after it, the poller brings them back.
    repick(app);
    apply(app);
    wake();
}

/// The reading card came up or went (`read_aloud.rs`): the window shows
/// while it's up, bar on or off, and Esc stops the reading.
pub fn set_reading(app: &AppHandle, on: bool) {
    let changed = {
        let mut s = lock();
        let changed = s.reading != on;
        s.reading = on;
        changed
    };
    if changed {
        apply(app);
        emit(app);
        wake();
    }
}

/// **Snips wait on the bar's tray** (`snip/tray.rs`, `n` of them): the
/// window shows while any do, bar on or off, and takes clicks on the tray.
pub fn set_snips(app: &AppHandle, n: usize) {
    {
        let mut s = lock();
        s.snips = n;
    }
    // (Every change: a shot added or dropped changes the thumbnails.)
    apply(app);
    emit(app);
    wake();
}

/// "● Recording 0:12 ■" on the bar: since when (unix ms), and the
/// shortcut that stops it ("" unbound), for its words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingLine {
    pub since: u64,
    pub hotkey: String,
    /// What's said is being transcribed too (🎙).
    pub voice: bool,
}

/// **The screen is being recorded** (`Some`) or not (`recording.rs`):
/// "● Recording 0:12 ■" shows, bar on or off, and ■
/// (`bar_action "record-stop"`) stops it.
pub fn set_recording(app: &AppHandle, line: Option<RecordingLine>) {
    let changed = {
        let mut s = lock();
        let changed = s.recording != line;
        s.recording = line;
        changed
    };
    if changed {
        apply(app);
        emit(app);
        wake();
    }
}

/// **Computer use is driving the PC** (`Some`: its latest action's
/// summary) or not (`None`): the window shows while it is, bar on or off,
/// never follows the pointer and never takes a click.
pub fn set_computer(app: &AppHandle, doing: Option<String>) {
    let changed = {
        let mut s = lock();
        let changed = s.computer != doing;
        s.computer = doing;
        if s.computer.is_some() {
            s.interactive = false;
            s.pointer = None;
        }
        changed
    };
    if changed {
        apply(app);
        emit(app);
        wake();
    }
}

/// The bar takes cards right now (it's on and not hidden for an hour; over
/// an exclusive-fullscreen app they wait to be seen). Lock-free, so callers
/// may hold their own locks.
pub fn cards_available() -> bool {
    CARDS.load(Ordering::Relaxed)
}

/// A card shown now would be seen now (not waiting out an exclusive
/// fullscreen app): what a countdown needs. Lock-free.
pub fn cards_seen() -> bool {
    CARDS_SEEN.load(Ordering::Relaxed)
}

/// Whether the card `id` is up and on screen (not waiting its turn).
pub fn card_on_screen(id: &str) -> bool {
    let s = lock();
    s.shown && s.front.as_deref() == Some(id) && cards_seen()
}

/// Show `card` above the pill, replacing one with the same id (which keeps
/// its place); its answers go to `on_action`. One card shows at a time:
/// `notices/policy.rs` picks which — a call before a tip; tips and notices wait
/// while a dictation runs — and the rest wait their turn. The same notice
/// again within its cooldown is dropped (`true`: it was said). `false` when
/// the bar is off or hidden: the caller falls back to a Windows
/// notification.
///
/// A card of a kind with a daily cap (`notices/kinds.rs`: a tip, a
/// suggestion, a milestone) only ever comes through `notices::policy::place_tip`,
/// which counted it: one that never shows — dropped for its cooldown,
/// replaced while it still waited, or dropped unseen ([`repick`]) — gives
/// its count back (`kinds::give_back`).
pub fn show_card(app: &AppHandle, card: Card, on_action: OnAction) -> bool {
    if !cards_available() {
        return false;
    }
    if !crate::notices::policy::admit(&card.id, &card.title, &card.body) {
        crate::notices::kinds::give_back(&card.id);
        return true;
    }
    tracing::info!(card = %card.id, seen = cards_seen(), "bar: card");
    let replaced_unseen = {
        let mut s = lock();
        let now = now_ms();
        let id = card.id.clone();
        let replaced_unseen = match s.cards.iter_mut().find(|c| c.id == id) {
            Some(c) => {
                *c = card;
                // The one it replaces never showed.
                s.queued.get(&id).is_some_and(|q| !q.1)
            }
            None => {
                s.cards.push(card);
                s.queued.insert(id.clone(), (now, false));
                false
            }
        };
        s.handlers.insert(id.clone(), on_action);
        replaced_unseen.then_some(id)
    };
    if let Some(id) = replaced_unseen {
        crate::notices::kinds::give_back(&id);
    }
    if !repick(app) {
        // The card on screen changed in place (or a waiting one did).
        after_cards_changed(app);
    }
    on_main(app, |app| {
        if let Some(w) = window(app) {
            overlay::force_topmost(&w);
        }
    });
    true
}

/// Which card shows now (`notices::policy::pick`); `true` if that changed (the page
/// has been told then). Cards that waited too long unseen are dropped, their
/// handlers told as if they had faded (`expire_action`), and a capped kind's
/// count given back (`kinds::give_back`).
fn repick(app: &AppHandle) -> bool {
    let moment = crate::notices::policy::moment();
    let (changed, stale, unseen, first_seen) = {
        let mut s = lock();
        let m = crate::notices::policy::Moment {
            meeting: s.meeting || moment.meeting,
            dictating: moment.dictating
                || matches!(s.dictation, Dictation::Recording | Dictation::Processing),
            ..moment
        };
        let ids: Vec<String> = s.cards.iter().map(|c| c.id.clone()).collect();
        let current = s.front.as_ref().and_then(|f| ids.iter().position(|id| id == f));
        let pinned = current.is_some_and(|i| s.pointer.as_deref() == Some(format!("card:{}", ids[i]).as_str()));
        let list: Vec<crate::notices::policy::Waiting> = ids
            .iter()
            .map(|id| {
                let (since, seen) = s.queued.get(id).copied().unwrap_or((m.now, false));
                crate::notices::policy::Waiting { kind: id, since, seen }
            })
            .collect();
        let pick = crate::notices::policy::pick(&list, current, pinned, &m);
        let front = pick.front.map(|i| ids[i].clone());
        let mut stale = Vec::new();
        let mut unseen = Vec::new();
        for i in pick.stale {
            let id = &ids[i];
            let expire = s.cards.iter().find(|c| &c.id == id).and_then(|c| c.expire_action.clone());
            if let Some(handler) = s.remove_card(id) {
                tracing::info!(card = %id, "bar: waited too long unseen; dropped");
                stale.push((handler, expire));
                unseen.push(id.clone());
            }
        }
        let changed = front != s.front || !stale.is_empty();
        // A card seen for the first time: its sound (the Voice Assistant's
        // answer, which Yap speaks, has none).
        let mut first_seen = false;
        if let Some(id) = &front {
            if s.front.as_ref() != Some(id) {
                tracing::info!(card = %id, waiting = s.cards.len().saturating_sub(1), "bar: card on screen");
            }
            // Seen once it's really on screen (not waiting out a game in
            // exclusive fullscreen): from then on it never goes stale.
            if cards_seen() {
                let answer = s.cards.iter().any(|c| &c.id == id && c.style == "answer");
                if let Some(q) = s.queued.get_mut(id) {
                    first_seen = !q.1 && !answer;
                    q.1 = true;
                }
            }
        }
        s.front = front;
        (changed, stale, unseen, first_seen)
    };
    if changed {
        after_cards_changed(app);
    }
    if first_seen {
        crate::dictation::sound::cue(crate::dictation::sound::Cue::Notice);
    }
    for id in unseen {
        crate::notices::kinds::give_back(&id);
    }
    for (handler, expire) in stale {
        if let (Some(handler), Some(action)) = (handler, expire) {
            handler(app, &action);
        }
    }
    changed
}

/// Change a card that's up. `false` if it isn't.
pub fn update_card(app: &AppHandle, id: &str, f: impl FnOnce(&mut Card)) -> bool {
    let found = {
        let mut s = lock();
        match s.cards.iter_mut().find(|c| c.id == id) {
            Some(card) => {
                f(card);
                true
            }
            None => false,
        }
    };
    if found {
        after_cards_changed(app);
    }
    found
}

/// Take the card `id` down, on screen or waiting (no answer is reported).
pub fn dismiss_card(app: &AppHandle, id: &str) {
    let removed = lock().remove_card(id).is_some();
    if removed && !repick(app) {
        after_cards_changed(app);
    }
}

fn after_cards_changed(app: &AppHandle) {
    // A card can bring the window up (over a borderless fullscreen app) or
    // its going take it down again.
    apply(app);
    emit(app);
    wake();
}

/// Watch Esc only while a card that offers it is on screen (never while it
/// waits out a game in exclusive fullscreen, where Esc is the game's).
fn sync_escape() {
    let wanted = {
        let s = lock();
        s.shown && (s.reading || cards_seen() && s.front_card().is_some_and(|c| c.escape_action.is_some()))
    };
    #[cfg(windows)]
    if wanted && !crate::shell::e2e::active() {
        escape_watch::start(on_escape_key);
    } else {
        escape_watch::stop();
    }
    #[cfg(not(windows))]
    let _ = wanted;
}

/// A card's button (or its timeout, ✕ or Esc): the card goes, then its
/// handler gets `action` (none for an empty one). Blocking handlers are
/// fine: this runs off the main thread.
fn card_action(app: &AppHandle, id: &str, action: &str) {
    // Every answer a card gets (a button, its ✕, Esc, its timer running
    // out): when a card "won't close", the log shows whether the click
    // ever reached Yap.
    tracing::info!(card = %id, action = if action.is_empty() { "(none)" } else { action }, "bar: card answered");
    let handler = lock().remove_card(id).flatten();
    if !repick(app) {
        after_cards_changed(app);
    }
    if let (Some(handler), false) = (handler, action.is_empty()) {
        handler(app, action);
    }
}

// ---- actions -----------------------------------------------------------------------

/// "New meeting note" (the menu): a meeting note to prepare, not recording
/// yet, opened in the main window's Notes view.
fn new_meeting_note(app: &AppHandle) -> Result<(), String> {
    crate::notes::folder_create("Meetings");
    let title = crate::calls::meeting_detect::meeting_note_title();
    let note = crate::notes::create(&title, "", "meeting", "Meetings");
    crate::notes::mark_meeting(note.id)?;
    let _ = app.emit("yap-notes-changed", ());
    crate::shell::window::show_settings(app)?;
    let _ = app.emit("yap-meeting-open-note", serde_json::json!({ "noteId": note.id, "stop": false }));
    Ok(())
}

/// What the bar's buttons and menu do (`bar_action`).
fn act(app: &AppHandle, action: &str) -> Result<(), String> {
    match action {
        // 🎤: the focus first goes back to the app you're in (should the
        // click have activated the bar), so the dictation pastes there.
        "dictate" => {
            give_focus_back();
            // Off the slot's lock (`pipeline::running`), as every key is.
            crate::dictation::pipeline::running(app).ok_or("pipeline not started")?.toggle();
        }
        // ◉: what the meeting shortcut does — take notes on the call Yap
        // noticed, else in a new meeting note; while one records, stop it
        // and write the action plan.
        "meeting" => {
            give_focus_back();
            crate::calls::meeting_guard::start_or_stop(app);
        }
        // The dictation capsule's ✓: stop and paste, as the hotkey's second
        // press does — into the app the dictation started in (the paste
        // goes back to that window whatever has the focus now).
        "dictation-stop" => {
            give_focus_back();
            crate::dictation::pipeline::running(app).ok_or("pipeline not started")?.stop();
        }
        // Its ✕: cancel, the audio kept a moment for Undo.
        "dictation-cancel" => {
            give_focus_back();
            crate::dictation::pipeline::running(app).ok_or("pipeline not started")?.cancel();
        }
        // "Dictation cancelled · Undo": transcribe and paste it after all,
        // into the window it was for.
        "dictation-undo" => {
            give_focus_back();
            crate::dictation::pipeline::running(app).ok_or("pipeline not started")?.undo()?;
        }
        // "Taking longer than usual… · Skip cleanup" (dictation/slow.rs): the
        // AI cleanup gives way, the words as transcribed are pasted now.
        "skip-cleanup" => {
            give_focus_back();
            crate::dictation::pipeline::running(app).ok_or("pipeline not started")?.skip_cleanup();
        }
        // "Cleaned up · Use what I said": swap the paste for the words as
        // said (as_said.rs), in the window the dictation went into.
        "as-said" => {
            give_focus_back();
            crate::pasting::as_said::swap_soon(app);
        }
        // "Polish ✓ · Undo" after a saved transform (transforms.rs): the
        // text it replaced put back, in the window it went into.
        "transform-undo" => {
            give_focus_back();
            crate::pasting::as_said::undo_transform_soon(app);
        }
        // ■ on the assistant's capsule: stop the answer (its voice, or one
        // still coming; it's in Chat either way).
        "assistant-stop" => crate::chat::assistant::stop(app),
        // 🔊: read the selection in the app you're in aloud (the bar never
        // takes the focus, so it's still selected there); while reading, ■.
        "read-aloud" => {
            give_focus_back();
            crate::voice::read_aloud::read_selection(app, crate::voice::read_aloud::Origin::Bar);
        }
        "read-stop" => crate::voice::read_aloud::stop(app),
        // ■ on "● Recording": the recording stops and goes into Chat
        // (recording.rs). The focus stays where it was.
        "record-stop" => crate::recording::stop(app),
        // ✂: Snip to Chat (snip.rs). The bar never took the focus, so the
        // app you're in is the one a cancel goes back to.
        "snip" => crate::snip::start(app, crate::snip::Origin::Bar),
        // The snips waiting on the bar's tray (`snip/tray.rs`): Send to Chat,
        // ✕ (all dropped), a shot's own ✕. The focus stays where it was (Send
        // brings Chat up itself).
        "snip-send" => {
            crate::snip::tray::send(app);
        }
        "snip-clear" => {
            give_focus_back();
            crate::snip::tray::clear(app);
        }
        a if a.starts_with("snip-remove:") => {
            give_focus_back();
            crate::snip::tray::remove(app, &a["snip-remove:".len()..]);
        }
        // The quick-note button (`bar_quick_note`): the quick note up, or
        // away while it's in front, as a tap of its shortcut. The bar never
        // took the focus, so the app you're in is the one Send goes to.
        "quick-note" => {
            give_focus_back();
            crate::notes::quick_note::toggle_soon(app);
        }
        // "1 agent working" (`agents/`): the main window on the newest agent's
        // chat and its tab ("Claude is working": the chat alone).
        "agents" => {
            if let Some(id) = crate::agents::store::live_ids().into_iter().next() {
                crate::chat::turn::open_agent(app, &id);
            }
        }
        // The ^ menu's Paste last transcript (`bar/menu.rs`): into the app
        // you're in, as its shortcut does.
        "paste-last" => {
            give_focus_back();
            crate::pasting::last::paste_soon(app);
        }
        // The ^ menu's languages: a dictation in one, as its shortcut starts.
        other if other.starts_with("dictate-in:") => {
            give_focus_back();
            menu::dictate_in(app, &other["dictate-in:".len()..])?;
        }
        // ■ on the recording pill: end the meeting, which writes the action
        // plan in Rust (or asks "Started by mistake?").
        "stop-meeting" => crate::meetings::end::end(app, Some(overlay::LABEL))?,
        // The recording pill: its notes, in the meeting notepad.
        "open-note" => match crate::meetings::recorder::recording_note() {
            Some(note_id) => crate::meetings::notepad::open(app, note_id),
            None => crate::shell::window::show_settings(app)?,
        },
        "new-note" => new_meeting_note(app)?,
        "open" => crate::shell::window::show_settings(app)?,
        "settings" => {
            crate::shell::window::show_settings(app)?;
            let _ = app.emit("yap-open-settings", "general#bar");
        }
        "hide" => {
            lock().hidden_until = now_ms() + HIDE_FOR_MS;
            tracing::info!("bar: hidden for an hour");
            apply(app);
            emit(app);
        }
        "show" => {
            lock().hidden_until = 0;
            apply(app);
            emit(app);
        }
        "off" => {
            let cfg = crate::config::update(|c| c.bar_enabled = false)?;
            sync(app, &cfg);
            let _ = app.emit(EVENT_CHANGED, serde_json::json!({ "enabled": false }));
            tracing::info!("bar: turned off from its menu");
        }
        other => return Err(format!("Unknown bar action: {other}")),
    }
    wake();
    Ok(())
}

// ---- commands -----------------------------------------------------------------------

/// The bar's snapshot (see [`Status`]).
#[tauri::command]
pub fn bar_status() -> Status {
    status()
}

/// The page's interactive rects (CSS px from the window's top-left): the
/// pill's hover zone, cards, the menu. Sent on every layout change.
#[tauri::command]
pub fn bar_regions(regions: Vec<Region>, busy: Option<bool>) {
    let mut s = lock();
    // (Without `busy`, an older page: never compact.)
    let busy = busy.unwrap_or(true);
    if s.regions != regions || s.page_busy != busy {
        s.regions = regions;
        s.page_busy = busy;
        drop(s);
        wake();
    }
}

/// The page saw the pointer leave every region while the window was
/// clickable (it was over a transparent part): click-through again now,
/// rather than at the next poll.
#[tauri::command]
pub fn bar_pointer_left(app: AppHandle) {
    let was = {
        let mut s = lock();
        let was = s.interactive;
        s.interactive = false;
        s.pointer = None;
        was
    };
    if was {
        set_click_through(&app, true);
        let _ = app.emit(EVENT_POINTER, serde_json::json!({ "region": null }));
    }
}

/// A bar button or menu item: "dictate" | "dictation-stop" |
/// "dictation-cancel" | "dictation-undo" | "as-said" | "transform-undo" | "meeting" |
/// "stop-meeting" | "read-aloud" | "read-stop" | "snip" | "snip-send" |
/// "snip-clear" | "snip-remove:<image id>" | "quick-note" |
/// "paste-last" | "dictate-in:<language shortcut id>" | "open-note" |
/// "new-note" | "open" | "settings" | "hide" | "show" | "off".
#[tauri::command]
pub async fn bar_action(app: AppHandle, action: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || act(&app, &action))
        .await
        .map_err(|e| e.to_string())?
}

/// A card's button, ✕, timeout or countdown: `action` ("" for none).
#[tauri::command]
pub async fn bar_card_action(app: AppHandle, id: String, action: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        card_action(&app, &id, &action);
        give_focus_back();
    })
    .await
    .map_err(|e| e.to_string())
}

/// Debug builds only (the e2e suite): pretend the cursor is on a region
/// (`pointer`: a region id, or "away"), that an app is fullscreen
/// (`fullscreen`: "none" | "borderless" | "exclusive"), that one of Yap's
/// own windows is in front under "1 agent working" (`overYap`), that Esc was
/// pressed, or put up a demo card (`card`: "call" | "update" | "info" |
/// "answer" — the Voice Assistant's, with maths, a diagram and a picture —
/// | "markdown" — a notice whose body is a model's words, with maths).
/// Registered in debug builds only (lib.rs).
#[cfg_attr(not(debug_assertions), allow(dead_code))]
#[tauri::command]
pub async fn bar_simulate(
    app: AppHandle,
    pointer: Option<String>,
    fullscreen: Option<String>,
    over_yap: Option<bool>,
    escape: Option<bool>,
    card: Option<String>,
) -> Result<(), String> {
    if !cfg!(debug_assertions) || !crate::shell::e2e::active() {
        return Err("Only in e2e test mode".to_string());
    }
    if let Some(target) = pointer {
        let point = simulated_point(&app, &target)?;
        lock().sim_cursor = point;
    }
    if let Some(kind) = fullscreen {
        lock().fullscreen = Fullscreen::from_name(&kind);
        apply(&app);
        emit(&app);
    }
    if let Some(on) = over_yap {
        lock().over_yap = on;
        emit(&app);
    }
    if escape == Some(true) {
        ESCAPED.store(true, Ordering::Relaxed);
    }
    if let Some(kind) = card {
        let shown = show_card(&app, demo_card(&kind), Box::new(|app, action| {
            tracing::info!(action, "bar: demo card answered");
            let _ = app.emit("yap-bar-demo-answer", action);
        }));
        if !shown {
            return Err("The bar can't take cards right now".to_string());
        }
    }
    wake();
    Ok(())
}

/// A screen point on region `target` (its centre), or well away from the
/// bar for "away".
fn simulated_point(app: &AppHandle, target: &str) -> Result<Option<(i32, i32)>, String> {
    #[cfg(windows)]
    {
        let hwnd = window(app).and_then(|w| w.hwnd().ok()).ok_or("no bar window")?.0;
        let rect = overlay::win::window_rect(hwnd).ok_or("no bar rect")?;
        if target == "away" {
            return Ok(Some((rect.left - 400, rect.top - 400)));
        }
        let scale = overlay::win::window_scale(hwnd);
        let s = lock();
        let r = s.regions.iter().find(|r| r.id == target).ok_or_else(|| format!("no region {target}"))?;
        let x = rect.left + ((r.x + r.w / 2.0) * scale) as i32;
        let y = rect.top + ((r.y + r.h / 2.0) * scale) as i32;
        Ok(Some((x, y)))
    }
    #[cfg(not(windows))]
    {
        let _ = (app, target);
        Err("Windows only".to_string())
    }
}

fn demo_card(kind: &str) -> Card {
    match kind {
        "call" => Card {
            id: "demo".into(),
            style: "call",
            icon: "call",
            app: Some("discord"),
            title: "Discord call detected".into(),
            status: Some("Now".into()),
            dot: "live",
            primary: Some(CardAction::new("record", "Record notes")),
            secondary: Some(CardAction::new("dismiss", "Not now")),
            link: Some(CardAction::new("never", "Don't ask for Discord")),
            close_action: Some("dismiss".into()),
            ..Card::default()
        },
        "update" => Card {
            id: "demo".into(),
            icon: "update",
            title: "Yap 0.2.0 is ready".into(),
            body: "Restart Yap to finish updating. It only takes a few seconds.".into(),
            primary: Some(CardAction::new("install", "Restart to update")),
            secondary: Some(CardAction::new("", "Later")),
            ..Card::default()
        },
        "answer" => Card {
            id: "demo".into(),
            style: "answer",
            icon: "assistant",
            title: "What's the area of a circle, and how does a dictation flow?".into(),
            body: [
                "The area is $A = \\pi r^2$, so a circle of radius $r = 2$ has an area of about 12.6 (a $5 ruler is plenty to measure it).",
                "",
                "$$",
                "A = \\int_0^{2\\pi}\\!\\int_0^r \\rho\\,d\\rho\\,d\\theta",
                "$$",
                "",
                "```mermaid",
                "flowchart LR",
                "  A[Hotkey] --> B[Record] --> C[Paste]",
                "```",
                "",
                // (The e2e suite's stand-in web has this picture: desktop/e2e/support/fake-web.js.)
                "![Fort Joy map](https://wiki.example.com/images/fort_joy_map.png)",
            ]
            .join("\n"),
            primary: Some(CardAction::new("open", "Open in Chat")),
            close_action: Some("close".into()),
            ..Card::default()
        },
        "markdown" => Card {
            id: "demo".into(),
            icon: "agent",
            title: "Claude replied: maths-notes".into(),
            body: "Done. The formula is now $E = mc^2$ in **notes.md**, and the sum $\\sum_{k=1}^{n} k = \\frac{n(n+1)}{2}$ checks out."
                .into(),
            markdown: true,
            primary: Some(CardAction::new("open", "Open")),
            ..Card::default()
        },
        _ => Card {
            id: "demo".into(),
            icon: "notes",
            title: "Taking notes on your Teams call".into(),
            body: "Let people know you're taking notes. Yap offers to stop and summarise when it ends.".into(),
            primary: Some(CardAction::new("open", "Open note")),
            timeout_ms: Some(8_000),
            ..Card::default()
        },
    }
}

/// Debug builds only: the bar window as Windows sees it — its real
/// ex-styles, where it is, and what a click on the pill would reach.
/// Registered in debug builds only (lib.rs).
#[cfg_attr(not(debug_assertions), allow(dead_code))]
#[tauri::command]
pub fn bar_debug(app: AppHandle) -> Result<serde_json::Value, String> {
    if !cfg!(debug_assertions) {
        return Err("Only in debug builds".to_string());
    }
    #[cfg(windows)]
    {
        use overlay::*;
        let hwnd = window(&app).and_then(|w| w.hwnd().ok()).ok_or("no bar window")?.0;
        let style = win::ex_style(hwnd);
        let rect = win::window_rect(hwnd).ok_or("no bar rect")?;
        let scale = win::window_scale(hwnd);
        let s = lock();
        let pill = s.regions.iter().find(|r| r.id == "pill").map(|r| {
            (
                rect.left + ((r.x + r.w / 2.0) * scale) as i32,
                rect.top + ((r.y + r.h / 2.0) * scale) as i32,
            )
        });
        // (Another test Yap's bar on the same spot left out: test runs side
        // by side.)
        let reaches_bar = pill.map(|p| win::window_at_besides_other_yaps(p) == hwnd as isize);
        drop(s);
        // Windows' own activation record (tao follows WM_ACTIVATE): the bar
        // must never be the active window; the main window only when it
        // was really activated.
        let bar_active = window(&app).is_some_and(|w| w.is_focused().unwrap_or(false));
        let main_active = app
            .get_webview_window("settings")
            .is_some_and(|w| w.is_focused().unwrap_or(false));
        let thread_active = win::thread_active(hwnd);
        let s = lock();
        Ok(serde_json::json!({
            "barActive": bar_active,
            "mainActive": main_active,
            // The active window of Yap's UI thread (foreground or not).
            "threadActiveIsBar": thread_active == hwnd as isize,
            "threadActive": thread_active,
            "hwnd": hwnd as isize,
            "pid": std::process::id(),
            "shown": s.shown,
            "interactive": s.interactive,
            "compact": s.compact,
            "pointer": s.pointer,
            "exStyle": {
                "transparent": style & WS_EX_TRANSPARENT != 0,
                "noActivate": style & WS_EX_NOACTIVATE != 0,
                "toolWindow": style & WS_EX_TOOLWINDOW != 0,
                "layered": style & WS_EX_LAYERED != 0,
                "topmost": style & WS_EX_TOPMOST != 0,
                "appWindow": style & WS_EX_APPWINDOW != 0,
            },
            "rect": rect,
            "scale": scale,
            "screen": s.placed.map(|p| serde_json::json!({ "monitor": p.monitor, "work": p.work })),
            "regions": s.regions,
            "pillPoint": pill,
            "clickOnPillReachesBar": reaches_bar,
            "barInFront": win::bar_in_front(),
        }))
    }
    #[cfg(not(windows))]
    {
        let _ = app;
        Err("Windows only".to_string())
    }
}

// ---- Esc -------------------------------------------------------------------------------

/// Esc for a card that offers it (a countdown's "cancel"): the bar never has
/// the keyboard focus, so while such a card is up Yap watches the key with a
/// low-level keyboard hook of its own. It only looks (Esc still reaches the
/// app you're in), and it's gone as soon as the card is.
#[cfg(windows)]
mod escape_watch {
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use std::sync::OnceLock;

    #[repr(C)]
    struct KbdLlHook {
        vk_code: u32,
        scan_code: u32,
        flags: u32,
        time: u32,
        extra: usize,
    }

    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }

    /// Laid out as `input_hook`'s MSG (one `GetMessageW` declaration).
    #[repr(C)]
    struct Msg {
        hwnd: isize,
        message: u32,
        wparam: usize,
        lparam: isize,
        time: u32,
        pt: Point,
    }

    type HookProc = unsafe extern "system" fn(i32, usize, isize) -> isize;

    #[link(name = "user32")]
    extern "system" {
        fn SetWindowsHookExW(id: i32, proc_: HookProc, module: isize, thread: u32) -> isize;
        fn CallNextHookEx(hook: isize, code: i32, wparam: usize, lparam: isize) -> isize;
        fn UnhookWindowsHookEx(hook: isize) -> i32;
        fn GetMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32) -> i32;
        fn PostThreadMessageW(thread: u32, msg: u32, wparam: usize, lparam: isize) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentThreadId() -> u32;
        fn GetModuleHandleW(name: *const u16) -> isize;
    }

    const WH_KEYBOARD_LL: i32 = 13;
    const WM_KEYDOWN: usize = 0x0100;
    const WM_SYSKEYDOWN: usize = 0x0104;
    const WM_QUIT: u32 = 0x0012;
    const VK_ESCAPE: u32 = 0x1B;

    static WANTED: AtomicBool = AtomicBool::new(false);
    static RUNNING: AtomicBool = AtomicBool::new(false);
    static THREAD: AtomicU32 = AtomicU32::new(0);
    static ON_ESC: OnceLock<fn()> = OnceLock::new();

    unsafe extern "system" fn hook(code: i32, wparam: usize, lparam: isize) -> isize {
        if code >= 0 && (wparam == WM_KEYDOWN || wparam == WM_SYSKEYDOWN) {
            let info = &*(lparam as *const KbdLlHook);
            // The person's own Esc only (LLKHF_INJECTED clear): computer use's
            // model pressing Esc in an app never stops the bar's reading or card.
            if info.vk_code == VK_ESCAPE && info.flags & 0x10 == 0 {
                if let Some(f) = ON_ESC.get() {
                    f();
                }
            }
        }
        CallNextHookEx(0, code, wparam, lparam)
    }

    pub fn start(on_esc: fn()) {
        let _ = ON_ESC.set(on_esc);
        WANTED.store(true, Ordering::SeqCst);
        if RUNNING.swap(true, Ordering::SeqCst) {
            return;
        }
        let spawned = std::thread::Builder::new().name("yap-bar-esc".into()).spawn(|| {
            unsafe {
                THREAD.store(GetCurrentThreadId(), Ordering::SeqCst);
                let handle = if WANTED.load(Ordering::SeqCst) {
                    SetWindowsHookExW(WH_KEYBOARD_LL, hook, GetModuleHandleW(std::ptr::null()), 0)
                } else {
                    0
                };
                if handle != 0 {
                    tracing::info!("bar: watching Esc");
                    // The hook runs inside this thread's message wait; a
                    // WM_QUIT from `stop` ends it.
                    let mut msg: Msg = std::mem::zeroed();
                    loop {
                        if !WANTED.load(Ordering::SeqCst) || GetMessageW(&mut msg, 0, 0, 0) <= 0 {
                            break;
                        }
                    }
                    UnhookWindowsHookEx(handle);
                }
                THREAD.store(0, Ordering::SeqCst);
            }
            RUNNING.store(false, Ordering::SeqCst);
            // Wanted again while this one was winding down.
            if WANTED.load(Ordering::SeqCst) {
                if let Some(f) = ON_ESC.get() {
                    start(*f);
                }
            }
        });
        if spawned.is_err() {
            RUNNING.store(false, Ordering::SeqCst);
        }
    }

    pub fn stop() {
        if !WANTED.swap(false, Ordering::SeqCst) {
            return;
        }
        let thread = THREAD.load(Ordering::SeqCst);
        if thread != 0 {
            unsafe {
                PostThreadMessageW(thread, WM_QUIT, 0, 0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Compact only while nothing but the idle pill shows (the pointer away,
    /// the page quiet, no card or dictation), and not right after growing.
    #[test]
    fn the_window_is_compact_only_while_only_the_idle_pill_shows() {
        let pill = |w: f64, h: f64| Region { id: "pill".into(), x: 30.0, y: 16.0, w, h };
        let idle = || State { shown: true, page_busy: false, regions: vec![pill(60.0, 20.0)], ..Default::default() };
        let later = GROWN_HOLD_MS + 10;
        assert!(wants_compact(&idle(), later));
        // Right after growing for something new: held full a moment.
        assert!(!wants_compact(&State { grown_at: later - 100, ..idle() }, later));
        // Anything more, and it's full size.
        for (why, s) in [
            ("hidden", State { shown: false, ..idle() }),
            ("the pointer near", State { near: true, ..idle() }),
            ("clickable", State { interactive: true, ..idle() }),
            ("the page drew more", State { page_busy: true, ..idle() }),
            ("the opened pill", State { regions: vec![pill(216.0, 50.0)], ..idle() }),
            ("a card", State { regions: vec![pill(60.0, 20.0), Region { id: "card:a".into(), x: 0.0, y: 0.0, w: 300.0, h: 80.0 }], ..idle() }),
            ("a card in front", State { front: Some("a".into()), ..idle() }),
            ("computer use", State { computer: Some("Clicks Save".into()), ..idle() }),
            ("reading aloud", State { reading: true, ..idle() }),
            ("snips waiting", State { snips: 2, ..idle() }),
            ("a meeting", State { meeting: true, ..idle() }),
            ("a dictation", State { dictation: Dictation::Recording, ..idle() }),
            ("the Voice Assistant", State { assistant: crate::chat::assistant::Phase::Listening, ..idle() }),
        ] {
            assert!(!wants_compact(&s, later), "{why}");
        }
    }

    fn screen(id: isize, left: i32) -> Screen {
        Screen {
            id,
            monitor: Rect::new(left, 0, left + 2560, 1440),
            work: Rect::new(left, 0, left + 2560, 1392),
            scale: 1.0,
            autohide_bottom: 0,
            autohide_top: 0,
        }
    }

    #[test]
    fn the_bar_theme_reads_loosely_and_matches_the_app_by_default() {
        assert_eq!(theme_from_config("dark"), "dark");
        assert_eq!(theme_from_config("Dark"), "dark");
        assert_eq!(theme_from_config("light"), "light");
        assert_eq!(theme_from_config("app"), "app");
        assert_eq!(theme_from_config(""), "app");
        assert_eq!(theme_from_config("sepia"), "app");
        assert_eq!(crate::config::YapConfig::default().bar_theme, "app");
        let old: crate::config::YapConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(old.bar_theme, "app"); // a config saved before the setting
    }

    #[test]
    fn the_capsule_buttons_read_loosely_and_default_to_off() {
        assert_eq!(dictation_buttons_from_config("always"), "always");
        assert_eq!(dictation_buttons_from_config("Always"), "always");
        assert_eq!(dictation_buttons_from_config("hover"), "hover");
        assert_eq!(dictation_buttons_from_config("off"), "off");
        assert_eq!(dictation_buttons_from_config(""), "off");
        assert_eq!(dictation_buttons_from_config("sometimes"), "off");
        assert_eq!(crate::config::YapConfig::default().bar_dictation_buttons, "off");
        let old: crate::config::YapConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(old.bar_dictation_buttons, "off"); // saved before the setting
        assert_eq!(State::default().dictation_buttons, "off");
        // Settings' save reaches the page's snapshot.
        let mut s = State::default();
        let cfg = crate::config::YapConfig { bar_dictation_buttons: "hover".into(), ..Default::default() };
        read_config(&mut s, &cfg);
        assert_eq!(s.dictation_buttons, "hover");
        assert!(read_config(&mut s, &crate::config::YapConfig::default()));
        assert_eq!(s.dictation_buttons, "off");
    }

    #[test]
    fn goes_to_the_cursor_first() {
        let mut pending = None;
        // Never placed: straight to the cursor's monitor.
        assert_eq!(follow(None, None, Some(screen(2, 2560)), &mut pending, false, 0), Some(screen(2, 2560)));
        // Placed, cursor on the same monitor (anywhere on it): stays put.
        let a = screen(1, 0);
        assert_eq!(follow(Some(&a), Some(a), Some(a), &mut pending, false, 10), None);
        assert_eq!(pending, None);
    }

    #[test]
    fn follows_the_cursor_to_another_monitor_after_a_moment() {
        let (a, b) = (screen(1, 0), screen(2, 2560));
        let mut pending = None;
        assert_eq!(follow(Some(&a), Some(a), Some(b), &mut pending, false, 1_000), None);
        assert_eq!(pending, Some(Pending { id: 2, since: 1_000 }));
        assert_eq!(follow(Some(&a), Some(a), Some(b), &mut pending, false, 1_100), None);
        assert_eq!(follow(Some(&a), Some(a), Some(b), &mut pending, false, 1_200), Some(b));
        assert_eq!(pending, None);
    }

    #[test]
    fn a_flick_across_the_edge_doesnt_drag_it_along() {
        let (a, b) = (screen(1, 0), screen(2, 2560));
        let mut pending = None;
        assert_eq!(follow(Some(&a), Some(a), Some(b), &mut pending, false, 0), None);
        // Back on its own monitor before 200 ms: the pending move is dropped…
        assert_eq!(follow(Some(&a), Some(a), Some(a), &mut pending, false, 150), None);
        assert_eq!(pending, None);
        // …so crossing again starts a fresh wait.
        assert_eq!(follow(Some(&a), Some(a), Some(b), &mut pending, false, 300), None);
        assert_eq!(follow(Some(&a), Some(a), Some(b), &mut pending, false, 450), None);
        assert_eq!(follow(Some(&a), Some(a), Some(b), &mut pending, false, 500), Some(b));
    }

    #[test]
    fn stays_where_a_dictation_started() {
        let (a, b) = (screen(1, 0), screen(2, 2560));
        let mut pending = None;
        for t in [0, 300, 5_000] {
            assert_eq!(follow(Some(&a), Some(a), Some(b), &mut pending, true, t), None);
        }
        assert_eq!(pending, None);
        // Once it's over, it follows again (after the usual moment).
        assert_eq!(follow(Some(&a), Some(a), Some(b), &mut pending, false, 6_000), None);
        assert_eq!(follow(Some(&a), Some(a), Some(b), &mut pending, false, 6_250), Some(b));
    }

    #[test]
    fn its_monitor_going_away_moves_it_at_once() {
        let b = screen(2, 2560);
        let mut pending = Some(Pending { id: 3, since: 0 });
        // Unplugged (even mid-dictation): to the cursor's monitor now.
        assert_eq!(follow(Some(&screen(1, 0)), None, Some(b), &mut pending, true, 10), Some(b));
        assert_eq!(pending, None);
    }

    #[test]
    fn its_own_monitor_changing_re_places_it() {
        let a = screen(1, 0);
        let mut moved_taskbar = a;
        moved_taskbar.work = Rect::new(0, 0, 2560, 1380);
        let mut pending = None;
        assert_eq!(follow(Some(&a), Some(moved_taskbar), Some(moved_taskbar), &mut pending, false, 0), Some(moved_taskbar));
        // Its scale changing (display settings) too, even mid-dictation.
        let mut scaled = a;
        scaled.scale = 1.25;
        assert_eq!(follow(Some(&a), Some(scaled), Some(screen(2, 2560)), &mut pending, true, 0), Some(scaled));
    }

    fn vis() -> Visibility {
        Visibility { enabled: true, ..Visibility::default() }
    }

    #[test]
    fn shows_when_it_should() {
        // On and idle: shown, and takes cards, seen at once.
        assert!(shows(vis()));
        assert!(takes_cards(vis()) && seen_now(vis()));
        // Hidden for an hour: hidden, no cards (they go to Windows)…
        let hidden = Visibility { hidden: true, ..vis() };
        assert!(!shows(hidden));
        assert!(!takes_cards(hidden));
        assert!(!shows(Visibility { cards: true, ..hidden }));
        // …over any fullscreen app the idle pill hides…
        for fullscreen in [Fullscreen::Borderless, Fullscreen::Exclusive] {
            let v = Visibility { fullscreen, ..vis() };
            assert!(!shows(v), "{fullscreen:?}");
            // …but always while recording: a dictation or a meeting.
            for v in [Visibility { hidden: true, ..v }, v] {
                assert!(shows(Visibility { dictation: Dictation::Recording, ..v }));
                assert!(shows(Visibility { meeting: true, ..v }));
            }
        }
        // Off: only while a dictation shows (today's overlay), never cards,
        // not for a meeting.
        let off = Visibility { enabled: false, ..vis() };
        assert!(!shows(off));
        assert!(!takes_cards(off));
        assert!(!shows(Visibility { meeting: true, ..off }));
        assert!(!shows(Visibility { cards: true, ..off }));
        for d in [Dictation::Recording, Dictation::Processing, Dictation::Error, Dictation::Cancelled] {
            assert!(shows(Visibility { dictation: d, ..off }));
        }
    }

    #[test]
    fn cards_over_fullscreen_apps() {
        // Over a borderless game or video: a card shows (the window comes up
        // for it, without the idle pill), and goes with it.
        let borderless = Visibility { fullscreen: Fullscreen::Borderless, ..vis() };
        assert!(takes_cards(borderless) && seen_now(borderless));
        assert!(shows(Visibility { cards: true, ..borderless }));
        assert!(!shows(borderless));
        // Over exclusive fullscreen (or a slideshow): taken, but it waits,
        // unseen, until that's over (no countdown can run meanwhile).
        let exclusive = Visibility { fullscreen: Fullscreen::Exclusive, cards: true, ..vis() };
        assert!(takes_cards(exclusive));
        assert!(!seen_now(exclusive));
        assert!(!shows(exclusive));
        assert!(shows(Visibility { fullscreen: Fullscreen::None, ..exclusive }));
    }

    #[test]
    fn takes_clicks_only_on_a_region_of_a_bar_that_is_on() {
        assert!(clickable(vis(), true, true));
        assert!(!clickable(vis(), true, false), "off the regions: click-through");
        assert!(!clickable(vis(), false, true), "hidden");
        // The bar off and no dictation: never.
        let off = Visibility { enabled: false, ..vis() };
        assert!(!clickable(off, true, true));
        // The bar off, a dictation showing: its ✕ / ✓ and Undo take clicks,
        // and only on them.
        for d in [Dictation::Recording, Dictation::Cancelled] {
            assert!(clickable(Visibility { dictation: d, ..off }, true, true));
            assert!(!clickable(Visibility { dictation: d, ..off }, true, false));
        }
        // …and so does the assistant's ■ while it thinks or speaks.
        assert!(clickable(Visibility { assistant: true, ..off }, true, true));
        assert!(!clickable(Visibility { assistant: true, ..off }, true, false));
    }

    #[test]
    fn the_assistants_capsule_shows_wherever_a_dictations_would() {
        // Thinking or speaking (no dictation any more): on screen, bar on or
        // off, hidden for an hour or over a fullscreen app.
        let off = Visibility { enabled: false, ..vis() };
        for v in [
            vis(),
            off,
            Visibility { hidden: true, ..vis() },
            Visibility { fullscreen: Fullscreen::Exclusive, ..vis() },
        ] {
            assert!(shows(Visibility { assistant: true, ..v }));
        }
        // Its phases from the page's event.
        let phase: crate::chat::assistant::Phase = serde_json::from_value(serde_json::json!("speaking")).unwrap();
        assert_eq!(phase, crate::chat::assistant::Phase::Speaking);
    }

    #[test]
    fn the_reading_card_shows_and_takes_clicks_bar_on_or_off() {
        let off = Visibility { enabled: false, ..vis() };
        for v in [
            vis(),
            off,
            Visibility { hidden: true, ..vis() },
            Visibility { fullscreen: Fullscreen::Exclusive, ..vis() },
        ] {
            assert!(shows(Visibility { reading: true, ..v }));
        }
        // Its buttons work with the bar off, and only on the card.
        assert!(clickable(Visibility { reading: true, ..off }, true, true));
        assert!(!clickable(Visibility { reading: true, ..off }, true, false));
        assert!(!shows(off));
    }

    #[test]
    fn snips_waiting_on_the_tray_show_and_take_clicks_bar_on_or_off() {
        let off = Visibility { enabled: false, ..vis() };
        for v in [
            vis(),
            off,
            Visibility { hidden: true, ..vis() },
            Visibility { fullscreen: Fullscreen::Exclusive, ..vis() },
        ] {
            assert!(shows(Visibility { snips: true, ..v }));
        }
        assert!(clickable(Visibility { snips: true, ..off }, true, true));
        assert!(!clickable(Visibility { snips: true, ..off }, true, false));
        // Never while computer use drives the PC (its pointer would hit them).
        assert!(!clickable(Visibility { snips: true, computer: true, ..vis() }, true, true));
    }

    #[test]
    fn dictation_states() {
        assert_eq!(Dictation::from_state("recording"), Dictation::Recording);
        assert_eq!(Dictation::from_state("processing-slow"), Dictation::Processing);
        assert_eq!(Dictation::from_state("error"), Dictation::Error);
        assert_eq!(Dictation::from_state("cancelled"), Dictation::Cancelled);
        assert_eq!(Dictation::from_state("cleaned"), Dictation::Cleaned);
        assert_eq!(Dictation::from_state("needs-model"), Dictation::Idle);
        assert_eq!(Dictation::from_state("idle"), Dictation::Idle);
    }

    #[test]
    fn card_shape_for_the_page() {
        let card = Card {
            id: "call".into(),
            icon: "call",
            title: "Teams call detected".into(),
            primary: Some(CardAction::new("meeting:record:3", "Record notes")),
            countdown: Some(Countdown::new(99, "Starting notes in")),
            timeout_ms: Some(30_000),
            ..Card::default()
        };
        let v = serde_json::to_value(&card).unwrap();
        assert_eq!(v["primary"]["id"], "meeting:record:3");
        assert_eq!(v["timeoutMs"], 30_000);
        assert_eq!(v["countdown"]["until"], 99);
        assert!(v["secondary"].is_null());
    }
}
