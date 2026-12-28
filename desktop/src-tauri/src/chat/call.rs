//! **A Call in Chat** (28 Dec 2026, after the Claude app's voice mode and
//! Claude Code's Talk to Claude): press the five-bar button beside Chat's
//! mic and talk; Yap answers out loud, listens again, and you can talk over
//! it. No separate screen: the call lives in the message box (its words say
//! "Listening…" or "Yap is speaking…", an End call pill), and what you say
//! and the answers land in the chat as they always do.
//!
//! It's the Voice Assistant made hands-free (Claude's own voice mode is
//! turn-based the same way: listen, transcribe, the normal model, speak):
//!
//! - **The mic** is the dictation's (`dictation/mic.rs`), held open for the
//!   call ([`Mic::call`](crate::dictation::mic::Mic::call)); its 16 kHz audio
//!   comes here from the pipeline's sink ([`audio`]) and goes to the call's
//!   own thread.
//! - **Echo cancellation** ([`echo`]): Yap's own voice is taken out of the
//!   mic, so a call works on speakers.
//! - **When you've finished** ([`turn`], [`ear`]): Silero VAD and Smart
//!   Turn, so a pause to think isn't the end.
//! - **Your words** go through the warm speech engine and the dictionary
//!   (the phone's way in, `PhoneEar`), then to the Voice Assistant's own
//!   answer (`assistant::heard`) in the call's chat ([`conversation`]):
//!   streamed, spoken from its first sentence, a newer question replacing an
//!   older one.
//! - **Talking over Yap** stops its voice (a barge-in) and starts your turn.
//! - **In a Code chat** ([`code`]): Claude's Haiku does the talking and
//!   passes your requests to the chat's Claude Code session; approvals stay
//!   on screen.
//!
//! A soft sound as it starts and ends (`sound::Cue::CallStart`, Settings →
//! Sounds), taken out of the mic like Yap's voice.
//!
//! Never during a meeting or a detected call (as the Voice Assistant);
//! a dictation meanwhile pauses its listening; muted, nothing is heard.
//! Audio is never kept: only the words, in the chat.

pub mod code;
pub mod ear;
pub mod echo;
pub mod mel;
pub mod models;
#[cfg(debug_assertions)]
pub mod replay;
pub mod turn;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

/// `yap-call`: the call's state, for Chat's message box and the bar.
pub const EVENT: &str = "yap-call";

/// What the call is doing, as the box says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// No call.
    Off,
    /// Listening (nobody talking).
    Listening,
    /// You're talking.
    Hearing,
    /// Your words are being transcribed and answered.
    Thinking,
    /// Yap (or Claude) is speaking.
    Speaking,
    /// Muted: nothing is heard.
    Muted,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CallEvent {
    pub phase: Phase,
    pub call_id: u64,
    pub conversation_id: Option<u64>,
    /// A Code chat's call (Claude talks).
    pub code: bool,
    pub muted: bool,
    /// Why it ended, when it did ("meeting", "mic", "error").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended: Option<&'static str>,
}

struct Live {
    id: u64,
    tx: SyncSender<Vec<f32>>,
    conversation: Option<u64>,
    code: bool,
    muted: Arc<AtomicBool>,
    /// The thread stops when this goes false.
    running: Arc<AtomicBool>,
    phase: Phase,
}

static CALL: Mutex<Option<Live>> = Mutex::new(None);
static NEXT_ID: AtomicU64 = AtomicU64::new(1);
/// A finished turn is being transcribed or answered (set at its end,
/// cleared once Yap speaks or the answer is over).
static THINKING: AtomicBool = AtomicBool::new(false);
/// When the last turn ended and when its words were heard (ms since the
/// epoch; 0: none waiting): the log's timings to Yap's first word.
static TURN_ENDED: AtomicU64 = AtomicU64::new(0);
/// Bumped each time you start talking: a turn asked under an older number
/// was carried on (you weren't done), so its words wait for the rest.
static TURN_GEN: AtomicU64 = AtomicU64::new(0);
/// Words heard that weren't asked yet (you carried on, or they stopped
/// mid-sentence): the next turn's words go after them.
static HELD: Mutex<Option<String>> = Mutex::new(None);
/// The words of a turn that ended, asked and not answered yet: kept in the box until Claude
/// answers (28 Dec 2026: the box cleared on every pause, then the words jumped back).
static PENDING: Mutex<Option<String>> = Mutex::new(None);
/// You're in a turn now (since its start, until it ends or is dropped as a cough).
static IN_TURN: AtomicBool = AtomicBool::new(false);
/// A live-words transcription running (one at a time).
static PARTIAL_BUSY: AtomicBool = AtomicBool::new(false);
/// Your words as you say them, over the box (`{callId, text}`; "" clears).
pub const PARTIAL: &str = "yap-call-partial";
/// The least time from a turn's end to its answer being said or kept: a pause for breath
/// that Smart Turn was sure about (p 0.95+, a Yap Lab run, 28 Dec 2026) still lets you
/// carry on, and the rest joins the message. Haiku's answer usually takes about this long
/// anyway, so it costs a finished sentence little.
const REPLY_AFTER: u64 = 1200;
/// How long words that stop mid-sentence wait for the rest.
const HOLD_UNFINISHED: Duration = Duration::from_millis(1000);
/// The words heard so far shown again after this much more of a turn.
const PARTIAL_EVERY: usize = 6_400;
static TURN_HEARD: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn lock() -> std::sync::MutexGuard<'static, Option<Live>> {
    CALL.lock().unwrap_or_else(|p| p.into_inner())
}

/// A call is on.
pub fn on() -> bool {
    lock().is_some()
}

/// A call is on in this chat (`None`, either side: the new chat on screen),
/// so a screen recording there leaves its voice to the call
/// (`recording::voice::start`): what's said goes in once, as the call's message.
pub fn on_in(conversation: Option<u64>) -> bool {
    lock().as_ref().is_some_and(|l| same_chat(l.conversation, conversation))
}

/// Whether a call's chat and another are the same one (`None`: the new chat on screen). Pure.
pub fn same_chat(call: Option<u64>, other: Option<u64>) -> bool {
    call.is_none() || other.is_none() || call == other
}

/// The chat the call is in (`None`: none yet, or no call). The Voice
/// Assistant asks here first (`assistant::answer`).
pub fn conversation() -> Option<u64> {
    lock().as_ref().and_then(|l| l.conversation)
}

/// A call started on a new chat: its first question made this one.
pub fn adopt(conversation: u64) {
    if let Some(l) = lock().as_mut() {
        if l.conversation.is_none() {
            l.conversation = Some(conversation);
        }
    }
}

/// The state now, as `yap-call` says it.
pub fn state() -> CallEvent {
    match lock().as_ref() {
        Some(l) => CallEvent { phase: l.phase, call_id: l.id, conversation_id: l.conversation, code: l.code, muted: l.muted.load(Ordering::SeqCst), ended: None },
        None => CallEvent { phase: Phase::Off, call_id: 0, conversation_id: None, code: false, muted: false, ended: None },
    }
}

/// The mic's audio (16 kHz mono), from the pipeline's sink on the audio
/// thread: to the call's thread, never blocking (a full queue drops it).
pub fn audio(samples: &[f32]) {
    let g = lock();
    let Some(l) = g.as_ref() else { return };
    if l.muted.load(Ordering::Relaxed) {
        return;
    }
    // Yap Lab plays a voice into the call instead ([`replay`]): the made-up mic is left out.
    #[cfg(debug_assertions)]
    if replay::playing() {
        return;
    }
    // A test run's made-up mic is a steady tone, never speech: the call
    // hears silence there (turns are staged with `e2e_call_said`, or a voice
    // played in with `replay`), or the
    // tone would start a turn and talk over every answer.
    let heard = if crate::shell::e2e::active() { vec![0.0; samples.len()] } else { samples.to_vec() };
    if let Err(TrySendError::Full(_)) = l.tx.try_send(heard) {
        tracing::debug!("Call: the listening thread fell behind; audio dropped");
    }
}

/// **The phase, worked out** (pure): muted; Yap's voice playing; you
/// talking; a turn being answered; else listening.
pub fn phase_of(muted: bool, speaking: bool, hearing: bool, thinking: bool) -> Phase {
    if muted {
        Phase::Muted
    } else if hearing {
        Phase::Hearing
    } else if speaking {
        Phase::Speaking
    } else if thinking {
        Phase::Thinking
    } else {
        Phase::Listening
    }
}

fn set_phase(app: &AppHandle, id: u64, phase: Phase) {
    let ev = {
        let mut g = lock();
        let Some(l) = g.as_mut().filter(|l| l.id == id) else { return };
        if l.phase == phase {
            return;
        }
        l.phase = phase;
        CallEvent { phase, call_id: l.id, conversation_id: l.conversation, code: l.code, muted: l.muted.load(Ordering::SeqCst), ended: None }
    };
    let _ = app.emit(EVENT, ev);
}

fn mic(app: &AppHandle, on: bool) -> bool {
    let state = app.state::<crate::AppState>();
    let guard = state.pipeline.lock().unwrap_or_else(|p| p.into_inner());
    match guard.as_ref() {
        Some(p) => {
            p.set_call(on);
            true
        }
        None => false,
    }
}

/// **Start a call** in `conversation` (`None`: the new chat on screen;
/// `code`: a Code chat's). Ends any call already on.
pub fn start(app: &AppHandle, conversation: Option<u64>, code: bool) -> Result<CallEvent, String> {
    if crate::voice::tts::meeting_quiet().is_some() {
        return Err("Calls are off during meetings. Try again once it's over.".into());
    }
    end(app, None);
    if !mic(app, true) {
        return Err("The microphone isn't ready yet. Try again in a moment.".into());
    }
    let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    // Room for a minute of audio: Smart Turn takes 200 to 700 ms a time on
    // the listening thread, and the mic's audio waits here meanwhile (28 Dec
    // 2026: at 400 blocks a long turn fell behind and dropped some).
    let (tx, rx) = sync_channel::<Vec<f32>>(6000);
    let muted = Arc::new(AtomicBool::new(false));
    let running = Arc::new(AtomicBool::new(true));
    *lock() = Some(Live { id, tx, conversation, code, muted: Arc::clone(&muted), running: Arc::clone(&running), phase: Phase::Listening });
    THINKING.store(false, Ordering::SeqCst);
    echo::set_tapping(true);
    let worker = app.clone();
    let spawned = std::thread::Builder::new().name("yap-call".into()).spawn(move || listen(worker, id, rx, muted, running));
    if let Err(e) = spawned {
        end(app, Some("error"));
        return Err(format!("The call couldn't start: {e}"));
    }
    // The listening models, the first time (the call works without them meanwhile).
    // Never in a test run: the ear works on loudness there.
    if !crate::shell::e2e::active() {
        tauri::async_runtime::spawn(models::ensure());
        // The speech model's first transcription is the slow one (600 ms
        // against 160): done now on a second of silence, not on your first turn.
        if let Some(ear) = ear_of(app) {
            tauri::async_runtime::spawn(async move {
                let _ = ear.question(vec![0.0; 16_000], false, &[]).await;
            });
        }
    }
    if code {
        code::begin(app, id, conversation);
    }
    // A soft sound: you're on (through the echo canceller, never heard as you).
    crate::dictation::sound::cue(crate::dictation::sound::Cue::CallStart);
    tracing::info!(id, code, new_chat = conversation.is_none(), "Call: started");
    let ev = state();
    let _ = app.emit(EVENT, ev.clone());
    Ok(ev)
}

/// **End the call** (End call, Esc, the chat closed, a meeting). `why`:
/// what ended it, when it wasn't the person.
pub fn end(app: &AppHandle, why: Option<&'static str>) {
    let Some(l) = lock().take() else { return };
    l.running.store(false, Ordering::SeqCst);
    echo::set_tapping(false);
    THINKING.store(false, Ordering::SeqCst);
    mic(app, false);
    code::end(l.id);
    *held() = None;
    *pending() = None;
    IN_TURN.store(false, Ordering::SeqCst);
    show_partial(app, l.id, "");
    // What's still being said stops with the call.
    if crate::voice::tts::speaking() {
        crate::voice::tts::stop();
    }
    // Its end's sound, unless a meeting ended it (no sound plays into one).
    crate::dictation::sound::cue(crate::dictation::sound::Cue::CallEnd);
    tracing::info!(id = l.id, why = why.unwrap_or("hung up"), "Call: ended");
    let _ = app.emit(EVENT, CallEvent { phase: Phase::Off, call_id: l.id, conversation_id: l.conversation, code: l.code, muted: false, ended: why });
}

/// Mute or unmute: muted, nothing is heard (a turn under way is dropped).
pub fn mute(app: &AppHandle, on: bool) -> CallEvent {
    let id = {
        let g = lock();
        let Some(l) = g.as_ref() else { return state() };
        l.muted.store(on, Ordering::SeqCst);
        l.id
    };
    set_phase(app, id, if on { Phase::Muted } else { Phase::Listening });
    state()
}

/// **The call's thread**: the mic's audio through the echo canceller, the
/// ear and the turn detector, 30 ms at a time; a finished turn is asked.
fn listen(app: AppHandle, id: u64, rx: Receiver<Vec<f32>>, muted: Arc<AtomicBool>, running: Arc<AtomicBool>) {
    let mut canceller = echo::Canceller::new();
    let mut ear = ear::Ear::open();
    let mut detector = turn::Detector::new();
    let mut clean = Vec::with_capacity(4096);
    let mut frames: Vec<f32> = Vec::with_capacity(turn::FRAME * 4);
    let mut reopened = Instant::now();
    let mut last_check = Instant::now();
    // Smart Turn's last word on this turn (-1: not asked), for the log.
    let mut last_judge: f32 = -1.0;
    // The turn's length when its words were last shown.
    let mut partial_at: usize = 0;
    while running.load(Ordering::SeqCst) {
        let samples = match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(s) => Some(s),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        };
        // A meeting or a detected call starting ends this one.
        if last_check.elapsed() >= Duration::from_millis(500) {
            last_check = Instant::now();
            if crate::voice::tts::meeting_quiet().is_some() {
                let app2 = app.clone();
                let _ = app.run_on_main_thread(move || end(&app2, Some("meeting")));
                break;
            }
            // The listening models came while the call was on: use them.
            if reopened.elapsed() >= Duration::from_secs(5) && !detector.in_turn() {
                reopened = Instant::now();
                if models::ALL.iter().all(|m| models::installed(m)) && !ear_has_models(&ear) {
                    ear = ear::Ear::open();
                }
            }
        }
        let is_muted = muted.load(Ordering::Relaxed);
        let dictating = crate::dictation::pipeline::dictation_state().1;
        if is_muted || dictating {
            detector.reset();
            frames.clear();
        } else if let Some(samples) = samples {
            canceller.process(&samples, &mut clean);
            frames.append(&mut clean);
            let (chunks, _) = frames.as_chunks::<{ turn::FRAME }>();
            let whole = chunks.len() * turn::FRAME;
            for frame in chunks {
                let frame = frame.as_slice();
                let prob = ear.prob(frame);
                let speaking = crate::voice::tts::speaking();
                match detector.frame(frame, prob, speaking, &mut |a| {
                    let p = ear.judge(a);
                    last_judge = p.unwrap_or(-1.0);
                    p
                }) {
                    Some(turn::Event::BargeIn) => {
                        TURN_GEN.fetch_add(1, Ordering::SeqCst);
                        IN_TURN.store(true, Ordering::SeqCst);
                        tracing::info!(id, "Call: talked over");
                        let app2 = app.clone();
                        let _ = app.run_on_main_thread(move || barge_in(&app2));
                    }
                    Some(turn::Event::End(audio)) => {
                        IN_TURN.store(false, Ordering::SeqCst);
                        tracing::info!(id, speech_secs = audio.len() as f32 / 16_000.0, smart_turn = last_judge, "Call: turn ended");
                        THINKING.store(true, Ordering::SeqCst);
                        TURN_ENDED.store(now_ms(), Ordering::SeqCst);
                        TURN_HEARD.store(0, Ordering::SeqCst);
                        ear.reset();
                        let app2 = app.clone();
                        let gen = TURN_GEN.load(Ordering::SeqCst);
                        tauri::async_runtime::spawn(async move { ask(app2, id, audio, gen).await });
                    }
                    Some(turn::Event::Onset) => {
                        TURN_GEN.fetch_add(1, Ordering::SeqCst);
                        IN_TURN.store(true, Ordering::SeqCst);
                    }
                    // A cough or a click, not the rest of what you were
                    // saying: words waiting for it are asked as they are.
                    Some(turn::Event::Dropped) if {
                        IN_TURN.store(false, Ordering::SeqCst);
                        held().is_some()
                    } =>
                    {
                        let app2 = app.clone();
                        tauri::async_runtime::spawn(async move { release_held(app2, id).await });
                    }
                    Some(turn::Event::Dropped) => {}
                    None => {}
                }
            }
            frames.drain(..whole);
            // Your words so far, over the box, about once a second while you
            // talk (not in a pause: that may be the end, and the turn's own
            // transcription goes first).
            match detector.so_far() {
                Some((audio, quiet)) if quiet < 3 && audio.len() >= partial_at + PARTIAL_EVERY => {
                    if !PARTIAL_BUSY.swap(true, Ordering::SeqCst) {
                        partial_at = audio.len();
                        let tail = audio[audio.len().saturating_sub(30 * 16_000)..].to_vec();
                        let gen = TURN_GEN.load(Ordering::SeqCst);
                        let app2 = app.clone();
                        tauri::async_runtime::spawn(async move { partial(app2, id, tail, gen).await });
                    }
                }
                Some(_) => {}
                None => partial_at = 0,
            }
        }
        let speaking = crate::voice::tts::speaking();
        if speaking {
            THINKING.store(false, Ordering::SeqCst);
            // Timings, once a turn: the end of your words to Yap's first.
            // (Only once its words were heard: a voice already playing as a
            // turn ends is an earlier answer's.)
            let heard = TURN_HEARD.load(Ordering::SeqCst);
            let ended = TURN_ENDED.load(Ordering::SeqCst);
            if ended > 0 && heard >= ended {
                TURN_ENDED.store(0, Ordering::SeqCst);
                TURN_HEARD.store(0, Ordering::SeqCst);
                let now = now_ms();
                let heard_ms = heard.saturating_sub(ended);
                let answer_ms = if heard >= ended { now.saturating_sub(heard) } else { 0 };
                tracing::info!(id, total_ms = now.saturating_sub(ended), heard_ms, answer_ms, "Call: first word");
            }
        }
        set_phase(&app, id, phase_of(is_muted, speaking, detector.in_turn(), THINKING.load(Ordering::SeqCst)));
    }
    tracing::debug!(id, "Call: the listening thread ended");
}

#[cfg(feature = "engines")]
fn ear_has_models(ear: &ear::Ear) -> bool {
    ear.has_models()
}

#[cfg(not(feature = "engines"))]
fn ear_has_models(_ear: &ear::Ear) -> bool {
    true
}

/// You talked over Yap: its voice stops (and an answer still being written
/// for a plain chat stops there, as ■ would); your turn has begun.
fn barge_in(app: &AppHandle) {
    crate::chat::assistant::stop(app);
    crate::voice::tts::stop();
    code::talked_over();
}

/// The phone ear and the words a call favours.
fn ear_of(app: &AppHandle) -> Option<crate::dictation::pipeline::PhoneEar> {
    let state = app.state::<crate::AppState>();
    let guard = state.pipeline.lock().unwrap_or_else(|p| p.into_inner());
    guard.as_ref().map(|p| p.phone_ear())
}

fn names(code: bool) -> &'static [&'static str] {
    if code {
        &["Claude", "Yap"]
    } else {
        &["Yap"]
    }
}

fn held() -> std::sync::MutexGuard<'static, Option<String>> {
    HELD.lock().unwrap_or_else(|p| p.into_inner())
}

fn pending() -> std::sync::MutexGuard<'static, Option<String>> {
    PENDING.lock().unwrap_or_else(|p| p.into_inner())
}

/// The words before this turn's that the box still shows: held for the rest, or asked and
/// waiting for Claude's answer.
fn before_now() -> Option<String> {
    held().clone().or_else(|| pending().clone())
}

/// Words as finally heard, kept in the box whole (`settled`: no word held back).
fn show_settled(app: &AppHandle, id: u64, text: &str) {
    let _ = app.emit(PARTIAL, serde_json::json!({ "callId": id, "text": text, "settled": true }));
}

/// Turn `gen`'s words are asked: they stay in the box until the answer.
fn asking(app: &AppHandle, id: u64, question: &str) {
    *pending() = Some(question.to_string());
    show_settled(app, id, question);
}

/// **Claude answered** the words in the box (they're in the thread now, or being said):
/// the box is let go.
pub(crate) fn answered(app: &AppHandle, id: u64) {
    if pending().take().is_some() && held().is_none() {
        show_partial(app, id, "");
    }
}

/// `held` then `more`, as one message. Pure.
/// The full stop the transcriber put at the breath goes ("…that keeps. Flickering" was
/// "…that keeps flickering"), and the next word's capital with it (never "I", "I'm").
pub fn joined(held: Option<&str>, more: &str) -> String {
    let more = more.trim();
    match held.map(str::trim).filter(|h| !h.is_empty()) {
        Some(h) if h.ends_with('.') && !h.ends_with("..") && !more.is_empty() => {
            let first = more.split(char::is_whitespace).next().unwrap_or("");
            let keep_capital = first == "I" || first.starts_with("I'") || first.starts_with("I’");
            let more = if keep_capital { more.to_string() } else { lower_first(more) };
            format!("{} {more}", h.trim_end_matches('.'))
        }
        Some(h) => format!("{h} {more}"),
        None => more.to_string(),
    }
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_lowercase().chain(c).collect(),
        None => String::new(),
    }
}

fn show_partial(app: &AppHandle, id: u64, text: &str) {
    let _ = app.emit(PARTIAL, serde_json::json!({ "callId": id, "text": text }));
}

/// **You carried on** after turn `gen` was sent: its words are held for
/// the rest (and nothing is said or sent for them). `true`: held.
pub(crate) fn carried_on(app: &AppHandle, id: u64, gen: u64, question: &str) -> bool {
    // A cough since (dropped, no turn now) isn't carrying on: the answer goes ahead.
    if TURN_GEN.load(Ordering::SeqCst) == gen || !IN_TURN.load(Ordering::SeqCst) {
        return false;
    }
    *pending() = None;
    *held() = Some(question.to_string());
    tracing::info!(id, "Call: you carried on; the words wait for the rest");
    // Nothing shown now: the box has these words and the new ones after them already (a fourth
    // Yap Lab run: showing these alone took the new words back, then typed them again).
    let _ = app;
    true
}

/// **Waits until `REPLY_AFTER` has passed since the turn ended**, so a pause for breath
/// can still be carried on from (then `carried_on` holds the words). Returns at once once it has.
pub(crate) async fn let_them_finish() {
    let ended = TURN_ENDED.load(Ordering::SeqCst);
    if let Some(left) = left_to_wait(ended, now_ms()) {
        tokio::time::sleep(Duration::from_millis(left)).await;
    }
}

/// How long is left of `REPLY_AFTER` since a turn ended at `ended` (`0`: unknown). Pure.
pub fn left_to_wait(ended: u64, now: u64) -> Option<u64> {
    (ended > 0).then(|| REPLY_AFTER.saturating_sub(now.saturating_sub(ended))).filter(|l| *l > 0)
}

/// Words held for the rest, asked as they are (what followed wasn't speech).
async fn release_held(app: AppHandle, id: u64) {
    let Some((conversation, code)) = lock().as_ref().filter(|l| l.id == id).map(|l| (l.conversation, l.code)) else { return };
    let Some(q) = held().take() else { return };
    THINKING.store(true, Ordering::SeqCst);
    asking(&app, id, &q);
    said(&app, id, conversation, code, q, TURN_GEN.load(Ordering::SeqCst)).await;
}

/// The live words of the turn so far, shown over the box.
async fn partial(app: AppHandle, id: u64, audio: Vec<f32>, gen: u64) {
    let code = lock().as_ref().filter(|l| l.id == id).map(|l| l.code);
    let heard = match (code, ear_of(&app)) {
        (Some(code), Some(ear)) => ear.question(audio, false, names(code)).await.ok(),
        _ => None,
    };
    PARTIAL_BUSY.store(false, Ordering::SeqCst);
    let Some(text) = heard.filter(|t| !t.trim().is_empty()) else { return };
    // Only while that turn's still the one being said.
    if TURN_GEN.load(Ordering::SeqCst) != gen || !lock().as_ref().is_some_and(|l| l.id == id) {
        return;
    }
    let shown = joined(before_now().as_deref(), &text);
    show_partial(&app, id, &shown);
}

/// **A finished turn**: transcribed, then asked, unless it stopped
/// mid-sentence or you carried on (then it waits for the rest).
async fn ask(app: AppHandle, id: u64, audio: Vec<f32>, gen: u64) {
    let (conversation, code) = match lock().as_ref().filter(|l| l.id == id) {
        Some(l) => (l.conversation, l.code),
        None => return,
    };
    let ear = ear_of(&app);
    // Never cleaned up: a call answers the words as heard (Haiku and the
    // session read speech fine), and a cleanup pass is seconds a turn.
    let began = std::time::Instant::now();
    let secs = audio.len() as f32 / 16_000.0;
    let heard = match ear {
        Some(ear) => ear.question(audio, false, names(code)).await,
        None => Err("No speech model is ready yet".into()),
    };
    let still = lock().as_ref().is_some_and(|l| l.id == id);
    match heard {
        Ok(q) if still && !q.trim().is_empty() => {
            tracing::info!(id, len = q.len(), speech_secs = secs, transcribe_ms = began.elapsed().as_millis() as u64, "Call: heard");
            TURN_HEARD.store(now_ms(), Ordering::SeqCst);
            let q = joined(held().take().as_deref(), &q);
            // You started again while it was transcribed: wait for the rest.
            if carried_on(&app, id, gen, &q) {
                THINKING.store(false, Ordering::SeqCst);
                return;
            }
            // It stops mid-sentence ("…and also"): wait a little for the
            // rest; nothing more, and it's asked as it is.
            if turn::sounds_unfinished(&q) {
                tracing::info!(id, "Call: the words stop mid-sentence; waiting for the rest");
                *held() = Some(q.clone());
                show_settled(&app, id, &q);
                THINKING.store(false, Ordering::SeqCst);
                tokio::time::sleep(HOLD_UNFINISHED).await;
                let still_ours = TURN_GEN.load(Ordering::SeqCst) == gen && lock().as_ref().is_some_and(|l| l.id == id);
                let mut h = held();
                if !still_ours || h.as_deref() != Some(q.as_str()) {
                    return;
                }
                *h = None;
                drop(h);
                THINKING.store(true, Ordering::SeqCst);
            }
            asking(&app, id, &q);
            said(&app, id, conversation, code, q, gen).await;
        }
        Ok(_) => THINKING.store(false, Ordering::SeqCst),
        Err(e) => {
            THINKING.store(false, Ordering::SeqCst);
            tracing::warn!(id, error = %e, "Call: couldn't transcribe a turn");
        }
    }
}

/// Words said on call `id`: a Code chat's go to Claude's talking layer
/// ([`code`]); a plain chat's to the Voice Assistant's answer.
async fn said(app: &AppHandle, id: u64, conversation: Option<u64>, code: bool, question: String, gen: u64) {
    if code && code::heard(app, id, conversation, &question, gen).await {
        THINKING.store(false, Ordering::SeqCst);
        return;
    }
    let_them_finish().await;
    if carried_on(app, id, gen, &question) {
        THINKING.store(false, Ordering::SeqCst);
        return;
    }
    answered(app, id);
    crate::chat::assistant::heard(app, question);
    // The answer's over without a voice (an error, nothing to say, a Code
    // chat's session taking it): not thinking any more.
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(800)).await;
        for _ in 0..600 {
            let phase = crate::chat::assistant::assistant_phase().phase;
            if crate::voice::tts::speaking() || phase == crate::chat::assistant::Phase::Idle {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        if !crate::voice::tts::speaking() {
            THINKING.store(false, Ordering::SeqCst);
        }
        let _ = app;
    });
}

// ---- commands --------------------------------------------------------------------------

#[tauri::command]
pub fn call_start(app: AppHandle, conversation_id: Option<u64>, code: Option<bool>) -> Result<CallEvent, String> {
    if !crate::config::load().call_button {
        return Err("Calls are off in Settings → Voice Assistant.".into());
    }
    start(&app, conversation_id, code.unwrap_or(false))
}

#[tauri::command]
pub fn call_end(app: AppHandle) {
    end(&app, None);
}

#[tauri::command]
pub fn call_mute(app: AppHandle, on: bool) -> CallEvent {
    mute(&app, on)
}

#[tauri::command]
pub fn call_state() -> CallEvent {
    state()
}

/// Test mode: a finished turn on the call, as if `text` had been heard
/// (no audio, no speech model).
#[cfg(debug_assertions)]
#[tauri::command]
pub async fn e2e_call_said(app: AppHandle, text: String) -> Result<(), String> {
    let (id, conversation, code) = lock().as_ref().map(|l| (l.id, l.conversation, l.code)).ok_or("No call")?;
    THINKING.store(true, Ordering::SeqCst);
    said(&app, id, conversation, code, text, TURN_GEN.load(Ordering::SeqCst)).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_box_says_muted_then_you_then_yap_then_thinking() {
        assert_eq!(phase_of(true, true, true, true), Phase::Muted);
        assert_eq!(phase_of(false, true, true, false), Phase::Hearing);
        assert_eq!(phase_of(false, true, false, true), Phase::Speaking);
        assert_eq!(phase_of(false, false, false, true), Phase::Thinking);
        assert_eq!(phase_of(false, false, false, false), Phase::Listening);
    }

    #[test]
    fn a_recording_leaves_its_voice_to_a_call_in_the_same_chat_only() {
        assert!(same_chat(Some(3), Some(3)));
        assert!(same_chat(None, Some(3)));
        assert!(same_chat(Some(3), None));
        assert!(!same_chat(Some(3), Some(4)));
    }

    #[test]
    fn an_answer_waits_a_breath_after_the_turn_ends_and_no_more() {
        assert_eq!(left_to_wait(10_000, 10_300), Some(REPLY_AFTER - 300));
        // Haiku took longer than that: no wait at all.
        assert_eq!(left_to_wait(10_000, 10_000 + REPLY_AFTER + 1), None);
        assert_eq!(left_to_wait(0, 5_000), None);
    }

    #[test]
    fn words_held_for_the_rest_go_first() {
        assert_eq!(joined(Some("Can you get a task in the thread to do a long"), " piece of work"), "Can you get a task in the thread to do a long piece of work");
        assert_eq!(joined(None, " hello "), "hello");
        assert_eq!(joined(Some("the box that keeps."), "Flickering"), "the box that keeps flickering");
        assert_eq!(joined(Some("and then."), "I think so"), "and then I think so");
        assert_eq!(joined(Some("Is it?"), "Yes"), "Is it? Yes");
        assert_eq!(joined(Some("  "), "hello"), "hello");
    }

    #[test]
    fn the_event_says_its_phase_in_lowercase() {
        let ev = CallEvent { phase: Phase::Speaking, call_id: 3, conversation_id: Some(7), code: true, muted: false, ended: None };
        let v = serde_json::to_value(ev).unwrap();
        assert_eq!(v["phase"], "speaking");
        assert_eq!(v["conversationId"], 7);
        assert!(v.get("ended").is_none());
    }
}
