//! **A chat followed on the phone** (7 Dec 2026): a phone with a chat open
//! sees it change as the PC does, whoever asked there, not only its own
//! questions' answers. The maintainer typed in a Code chat at the PC, went
//! to another room and opened it on the phone: his message was there, but
//! Claude's work and answer never came (he heard the answer said on the
//! PC's speakers) until he closed the page and opened it again.
//!
//! Two messages:
//! - **`chat_changed {chat}`**: conversation `chat`'s messages changed on
//!   the PC (a question saved, an answer, a report, a Rewind, a chat
//!   deleted): a phone showing it asks for its thread again (`open_chat`),
//!   at once or once nothing of its own is under way there. Every save of
//!   chats.json passes by here ([`saved`]): each conversation's [`Mark`]
//!   (how many messages, its last one's time and size), and those whose
//!   mark moved are told [`NOTICE_AFTER`] after the first change (one
//!   notice for a burst of saves). Any phone with the chat open hears it:
//!   the thread is the one `open_chat` sends anyway.
//! - **`live {chat, text, step, agent?, end}`**: the answer being written
//!   there now, whole so far, and what the turn is doing, every
//!   [`LIVE_GAP`] at most — a Chat turn's stream (`chat/turn.rs` tees its
//!   watcher: [`Tee`]), or a Code chat's own Claude at work: the words it
//!   wrote and is writing, and its step ([`agent_event`], [`agent_saying`]).
//!   `end`: it's over; its answer, if one was saved, comes with the next
//!   thread. A phone opening a chat mid-answer gets where it is now
//!   ([`replay`]). The phone that asked a Chat turn has its own `answer`
//!   already, so never this. A Code chat's live work goes only to phones
//!   with Remote Control for its workspace, as its agent's steps do.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::chat::chats::Conversation;
use crate::link::voice::{say, Tx};
use crate::link::wire::{ChatRef, Out};
use crate::link::Hub;

/// How often a chat's `live` goes out at most.
pub const LIVE_GAP: Duration = Duration::from_millis(250);
/// A `chat_changed` waits this long after a chat's first change (a turn's
/// end saves its answer, then what it showed, in a few writes).
pub const NOTICE_AFTER: Duration = Duration::from_millis(200);
/// The most characters of an answer a `live` carries (as a thread's
/// message: `chats::MAX_CHARS`); a Code chat's work keeps its latest.
pub const LIVE_CHARS: usize = crate::link::chats::MAX_CHARS;

fn locked<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

// ---- chat_changed ---------------------------------------------------------------------------

/// **What a phone's thread follows of a conversation**: how many messages
/// it has, and its last one's time, words and what it shows. A message
/// added, removed or finished moves it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mark {
    count: usize,
    ts: u64,
    words: usize,
    shown: usize,
}

/// Conversation `c`'s [`Mark`]. Pure.
pub fn mark(c: &Conversation) -> Mark {
    let last = c.messages.last();
    Mark {
        count: c.messages.len(),
        ts: last.map_or(0, |m| m.ts),
        words: last.map_or(0, |m| m.text.len()),
        shown: last.map_or(0, |m| m.files.len() + m.pictures.len() + m.images.len() + m.pages.len()),
    }
}

/// **The conversations whose mark moved** since `marks` (kept for the
/// next time), and those gone. A new one is noted, never told: no phone
/// has it open yet (a phone's own new chat hears `chat {id}`). Pure.
pub fn moved(marks: &mut HashMap<u64, Mark>, all: &[Conversation]) -> Vec<u64> {
    let mut out = Vec::new();
    let mut here = HashSet::with_capacity(all.len());
    for c in all {
        here.insert(c.id);
        let m = mark(c);
        if marks.insert(c.id, m).is_some_and(|old| old != m) {
            out.push(c.id);
        }
    }
    marks.retain(|id, _| {
        let kept = here.contains(id);
        if !kept {
            out.push(*id);
        }
        kept
    });
    out
}

/// Every conversation's mark while Yap Link runs (`None`: off). Only ever
/// taken last: inside chats.json's lock, never around anything else.
static MARKS: Mutex<Option<HashMap<u64, Mark>>> = Mutex::new(None);

/// Yap Link started: the marks from now ([`saved`] tells what moves).
pub fn begin() {
    let fresh = crate::chat::chats::with_all(|all| {
        let mut marks = HashMap::with_capacity(all.len());
        moved(&mut marks, all);
        marks
    });
    *locked(&MARKS) = Some(fresh);
}

/// Yap Link stopped: no marks kept.
pub fn end_all() {
    *locked(&MARKS) = None;
}

/// **chats.json was saved** (`chats::save_to_disk`, inside its lock):
/// the conversations whose mark moved are told to the phones showing them,
/// off this thread. Nothing while Yap Link is off.
pub fn saved(all: &[Conversation]) {
    let ids = {
        let mut marks = locked(&MARKS);
        let Some(marks) = marks.as_mut() else { return };
        moved(marks, all)
    };
    if ids.is_empty() {
        return;
    }
    tauri::async_runtime::spawn(async move {
        if let Some(h) = crate::link::hub() {
            changed(&h, ids);
        }
    });
}

/// Conversations `ids` changed: each phone showing one hears it once,
/// [`NOTICE_AFTER`] after the first change.
fn changed(hub: &Arc<Hub>, ids: Vec<u64>) {
    for id in ids {
        if !locked(&hub.follow.waiting).insert(id) {
            continue;
        }
        let h = Arc::clone(hub);
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(NOTICE_AFTER).await;
            locked(&h.follow.waiting).remove(&id);
            to_showing(&h, id, None, None, Out::ChatChanged { chat: id });
        });
    }
}

// ---- live -----------------------------------------------------------------------------------

/// What the hub keeps for following chats.
#[derive(Default)]
pub struct Follow {
    /// The chats a `chat_changed` waits to go for.
    waiting: Mutex<HashSet<u64>>,
    /// The answers being written now, by chat.
    now: Mutex<HashMap<u64, Now>>,
    /// The Code chats' own Claudes at work, by agent id: their words.
    agents: Mutex<HashMap<String, Words>>,
}

/// **A chat's answer being written now**, as its phones see it.
#[derive(Debug, Clone, Default)]
struct Now {
    text: String,
    step: String,
    /// A Code chat's own Claude at work: its agent (the phone's Open).
    agent: Option<String>,
    /// A Code chat's workspace: Remote Control's phones only.
    code: Option<String>,
    /// The phone that asked (its own `answer` shows it).
    skip: Option<String>,
    sent: Option<Instant>,
    pending: bool,
}

impl Now {
    fn out(&self, chat: u64) -> Out {
        Out::Live { chat, text: self.text.clone(), step: self.step.clone(), agent: self.agent.clone(), end: false, kept: false }
    }
}

/// The phones showing chat `chat` now (`code`: a Code chat's workspace,
/// Remote Control's phones only; `skip`: not that phone) hear `out`.
fn to_showing(hub: &Hub, chat: u64, code: Option<&str>, skip: Option<&str>, out: Out) {
    let live: Vec<(Tx, String, Arc<Mutex<ChatRef>>)> = locked(&hub.live).values().map(|l| (l.tx.clone(), l.device.clone(), Arc::clone(&l.chat))).collect();
    for (tx, device, open) in live {
        if *locked(&open) != ChatRef::Id(chat) || skip == Some(device.as_str()) {
            continue;
        }
        if code.is_some_and(|ws| !(crate::link::code::on_for(&device) && crate::link::code::allowed(ws))) {
            continue;
        }
        say(&tx, out.clone());
    }
}

/// **Chat `chat`'s answer moved on** (`change` sets what's new): out now,
/// or once [`LIVE_GAP`] has passed since the last.
fn update(hub: &Arc<Hub>, chat: u64, change: impl FnOnce(&mut Now)) {
    let wait = {
        let mut now = locked(&hub.follow.now);
        let n = now.entry(chat).or_default();
        change(n);
        match n.sent.map(|t| t.elapsed()).filter(|e| *e < LIVE_GAP) {
            Some(_) if n.pending => return,
            Some(e) => {
                n.pending = true;
                Some(LIVE_GAP - e)
            }
            None => None,
        }
    };
    match wait {
        Some(wait) => {
            let h = Arc::clone(hub);
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(wait).await;
                push(&h, chat);
            });
        }
        None => push(hub, chat),
    }
}

/// Chat `chat`'s answer as it is now, to its phones.
fn push(hub: &Hub, chat: u64) {
    let sent = {
        let mut now = locked(&hub.follow.now);
        let Some(n) = now.get_mut(&chat) else { return };
        n.sent = Some(Instant::now());
        n.pending = false;
        n.clone()
    };
    to_showing(hub, chat, sent.code.as_deref(), sent.skip.as_deref(), sent.out(chat));
}

/// **Chat `chat`'s answer is over**: its phones hear `end`; `kept`: an
/// answer is being saved, so a phone keeps what it shows until its thread
/// has it (else it lets it go now).
fn end(hub: &Hub, chat: u64, kept: bool) {
    let Some(n) = locked(&hub.follow.now).remove(&chat) else { return };
    to_showing(hub, chat, n.code.as_deref(), n.skip.as_deref(), Out::Live { chat, text: String::new(), step: String::new(), agent: n.agent, end: true, kept });
}

/// **Phone `device` opened chat `chat`** (its thread sent): where an answer
/// being written there is now, when it may see it.
pub fn replay(hub: &Hub, tx: &Tx, device: &str, chat: u64) {
    let Some(n) = locked(&hub.follow.now).get(&chat).cloned() else { return };
    if n.skip.as_deref() == Some(device) || n.code.as_deref().is_some_and(|ws| !(crate::link::code::on_for(device) && crate::link::code::allowed(ws))) {
        return;
    }
    say(tx, n.out(chat));
}

/// A Code chat's workspace name (Remote Control's phones only), or `None`.
fn code_of(chat: u64) -> Option<String> {
    crate::agents::code_chat::folder_of(Some(chat)).map(|f| f.name)
}

/// `text`, its first [`LIVE_CHARS`] (then "…"). Pure.
fn capped(text: &str) -> String {
    match text.char_indices().nth(LIVE_CHARS) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.to_string(),
    }
}

/// `text`, its last [`LIVE_CHARS`] ("…" before): a long piece of work
/// shows where it's got to. Pure.
fn latest(text: &str) -> String {
    let n = text.chars().count();
    if n <= LIVE_CHARS {
        return text.to_string();
    }
    let at = text.char_indices().nth(n - LIVE_CHARS).map_or(0, |(i, _)| i);
    format!("…{}", &text[at..])
}

// ---- a Chat turn's stream -------------------------------------------------------------------

/// **A Chat turn's stream, teed to the phones** showing its chat (`chat/
/// turn.rs`): the answer so far and its step as they pass, `end` when the
/// turn's over (dropped), whatever ended it.
pub struct Tee<'a> {
    inner: &'a dyn crate::chat::stream::Sink,
    chat: u64,
    hub: Option<Arc<Hub>>,
    code: Option<String>,
    skip: Option<String>,
    kept: std::sync::atomic::AtomicBool,
}

impl<'a> Tee<'a> {
    /// Conversation `chat`'s turn, its question message `question`
    /// (`chat:<conversation>:<index>`: a phone's question isn't teed back to it).
    pub fn new(inner: &'a dyn crate::chat::stream::Sink, chat: u64, question: &str) -> Tee<'a> {
        let hub = crate::link::hub();
        let (code, skip) = if hub.is_some() { (code_of(chat), crate::agents::remote::phone_of_message(question)) } else { (None, None) };
        Tee { inner, chat, hub, code, skip, kept: std::sync::atomic::AtomicBool::new(false) }
    }

    /// The turn's answer was saved: the phones keep what they show until
    /// their thread has it.
    pub fn kept(&self) {
        self.kept.store(true, std::sync::atomic::Ordering::Relaxed);
    }

    fn told(&self, change: impl FnOnce(&mut Now)) {
        let Some(h) = &self.hub else { return };
        let (code, skip) = (self.code.clone(), self.skip.clone());
        update(h, self.chat, |n| {
            n.code = code;
            n.skip = skip;
            change(n);
        });
    }
}

impl crate::chat::stream::Sink for Tee<'_> {
    fn send(&self, ev: crate::chat::stream::Event) {
        match &ev {
            crate::chat::stream::Event::Text { text } => {
                let text = capped(text);
                self.told(|n| n.text = text);
            }
            crate::chat::stream::Event::Step { step } => {
                let line = step.line.clone();
                self.told(|n| n.step = line);
            }
            _ => {}
        }
        self.inner.send(ev);
    }

    fn unattended(&self) -> bool {
        self.inner.unattended()
    }
}

impl Drop for Tee<'_> {
    fn drop(&mut self) {
        if let Some(h) = &self.hub {
            end(h, self.chat, self.kept.load(std::sync::atomic::Ordering::Relaxed));
        }
    }
}

// ---- a Code chat's own Claude at work -------------------------------------------------------

/// **A Code chat's own Claude at work** (an agent that works directly):
/// its chat and workspace, the turn, the messages it wrote whole and the
/// one it's writing.
#[derive(Debug, Clone, Default)]
struct Words {
    /// Its chat (`None`: not a Code chat's own: an agent Chat sent out).
    chat: Option<u64>,
    code: Option<String>,
    turn: u32,
    said: Vec<String>,
    saying: String,
}

impl Words {
    /// Agent `id`'s, for turn `turn` (its record read once a turn,
    /// outside the hub's locks).
    fn of(id: &str, turn: u32) -> Words {
        let chat = direct_chat(id);
        Words { chat, code: chat.and_then(code_of), turn, ..Default::default() }
    }

    /// What the phone shows: what it wrote this turn, then what it's
    /// writing, its latest [`LIVE_CHARS`]. Pure.
    fn text(&self) -> String {
        let mut parts: Vec<&str> = self.said.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
        let saying = self.saying.trim();
        if !saying.is_empty() && parts.last() != Some(&saying) {
            parts.push(saying);
        }
        latest(&parts.join("\n\n"))
    }
}

/// **Agent `id`'s chat, when it works directly in one** (`agents.json`'s
/// record). `None`: an agent Chat sent out, whose work is its Agent
/// panel's, never the thread's.
fn direct_chat(id: &str) -> Option<u64> {
    let a = crate::agents::store::get(id)?;
    a.works_directly().then_some(a.conversation).flatten()
}

/// Agent `id`'s words for turn `turn` (0: the one it's on), read when it's
/// new to the hub; `change` then has them. `None`: not known, and
/// `start` says not to begin (an event of a turn that's over).
fn words_of(hub: &Hub, id: &str, turn: u32, start: bool, change: impl FnOnce(&mut Words)) -> Option<Words> {
    let known = locked(&hub.follow.agents).get(id).is_some_and(|w| turn == 0 || w.turn == turn);
    if !known {
        if !start {
            return None;
        }
        let fresh = Words::of(id, turn);
        locked(&hub.follow.agents).insert(id.to_string(), fresh);
    }
    let mut agents = locked(&hub.follow.agents);
    let w = agents.get_mut(id)?;
    change(w);
    Some(w.clone())
}

/// Chat `chat`'s own Claude (agent `id`) at work: what it wrote, its step.
fn working(hub: &Arc<Hub>, id: &str, words: &Words, step: Option<String>) {
    let Some(chat) = words.chat else { return };
    let (text, agent, code) = (words.text(), id.to_string(), words.code.clone());
    update(hub, chat, |n| {
        n.agent = Some(agent);
        n.code = code;
        n.skip = None;
        n.text = text;
        if let Some(step) = step {
            n.step = step;
        }
    });
}

/// **An agent's event** (`runner::emit`): a Code chat's own Claude's step
/// and the words it wrote go to the phones showing that chat; its turn
/// over, `end` (its report brings the answer: kept, unless Yap stopped
/// before it could tell it).
pub fn agent_event(hub: &Arc<Hub>, id: &str, event: &serde_json::Value) {
    if locked(&hub.live).is_empty() {
        return;
    }
    let turn = event.get("turn").and_then(serde_json::Value::as_u64).unwrap_or(0) as u32;
    let status = event.get("status").and_then(serde_json::Value::as_str).unwrap_or("");
    let at_work = matches!(status, "queued" | "running" | "asking");
    let said = event.get("said").and_then(serde_json::Value::as_str).map(str::to_string);
    let Some(words) = words_of(hub, id, turn, at_work, |w| {
        if let Some(said) = said {
            w.said.push(said);
            w.saying.clear();
        }
    }) else {
        return;
    };
    if !at_work {
        locked(&hub.follow.agents).remove(id);
        if let Some(chat) = words.chat {
            end(hub, chat, status != "interrupted");
        }
        return;
    }
    let step = ["step", "now"].iter().find_map(|k| event.get(*k).and_then(serde_json::Value::as_str)).map(str::to_string);
    working(hub, id, &words, step);
}

/// **What agent `id` is writing now** (`runner`'s words as they're written,
/// turn `n`): to the phones showing its chat, when it's a Code chat's own.
pub fn agent_saying(hub: &Arc<Hub>, id: &str, n: u32, text: &str) {
    if locked(&hub.live).is_empty() {
        return;
    }
    let text = text.to_string();
    let Some(words) = words_of(hub, id, n, true, |w| w.saying = text) else { return };
    working(hub, id, &words, None);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::chats::ChatMessage;

    fn conv(id: u64, messages: Vec<ChatMessage>) -> Conversation {
        Conversation {
            id,
            title: String::new(),
            created_ts: 1,
            updated_ts: 1,
            messages,
            scope: String::new(),
            note: None,
            archived_ts: 0,
            summary: None,
            closed_tabs: Vec::new(),
            branches: Vec::new(),
            forks: Vec::new(),
            incognito: false,
        }
    }

    fn said(role: &str, text: &str, ts: u64) -> ChatMessage {
        ChatMessage { role: role.into(), text: text.into(), ts, ..Default::default() }
    }

    #[test]
    fn a_question_or_an_answer_added_moves_its_chat_and_no_other() {
        let mut marks = HashMap::new();
        let a = conv(1, vec![said("user", "Plan the herbs bed", 10)]);
        let b = conv(2, vec![said("user", "Hello", 5), said("assistant", "Hi", 6)]);
        // (The first look notes them: nothing to tell.)
        assert!(moved(&mut marks, &[a.clone(), b.clone()]).is_empty());
        assert!(moved(&mut marks, &[a.clone(), b.clone()]).is_empty());
        // The PC's answer in chat 1.
        let a2 = conv(1, vec![said("user", "Plan the herbs bed", 10), said("assistant", "Basil by the door.", 12)]);
        assert_eq!(moved(&mut marks, &[a2.clone(), b.clone()]), vec![1]);
        // A new chat: noted, never told (no phone has it open).
        let c = conv(3, vec![said("user", "New", 20)]);
        assert!(moved(&mut marks, &[a2.clone(), b.clone(), c.clone()]).is_empty());
        // Chat 2 deleted: told (a phone showing it hears it's gone).
        assert_eq!(moved(&mut marks, &[a2.clone(), c.clone()]), vec![2]);
    }

    #[test]
    fn a_rewind_an_edit_in_place_and_what_an_answer_shows_move_it_too() {
        let mut marks = HashMap::new();
        let full = conv(4, vec![said("user", "Fix the build", 10), said("assistant", "Done.", 11)]);
        moved(&mut marks, std::slice::from_ref(&full));
        // Rewound to before the question.
        assert_eq!(moved(&mut marks, &[conv(4, vec![])]), vec![4]);
        moved(&mut marks, std::slice::from_ref(&full));
        // The same count, other words (a version switched).
        let other = conv(4, vec![said("user", "Fix the build", 10), said("assistant", "Done, and the tests pass.", 11)]);
        assert_eq!(moved(&mut marks, std::slice::from_ref(&other)), vec![4]);
        // A file it shared, added to the answer after it was saved.
        let mut shared = other.clone();
        shared.messages[1].images.push(crate::chat::chats::ChatImage::default());
        assert_eq!(moved(&mut marks, std::slice::from_ref(&shared)), vec![4]);
    }

    #[test]
    fn a_code_chats_work_shows_what_it_wrote_then_what_its_writing() {
        let mut w = Words { chat: Some(7), turn: 1, ..Default::default() };
        assert_eq!(w.text(), "");
        w.saying = "Looking at the".into();
        assert_eq!(w.text(), "Looking at the");
        // Its message whole: said once, never twice while the stream still holds it.
        w.said.push("Looking at the build script.".into());
        w.saying = "Looking at the build script.".into();
        assert_eq!(w.text(), "Looking at the build script.");
        w.saying = "Found it: a".into();
        assert_eq!(w.text(), "Looking at the build script.\n\nFound it: a");
    }

    #[test]
    fn a_long_answer_is_cut_at_its_start_and_long_work_keeps_its_latest() {
        let long: String = "a".repeat(LIVE_CHARS) + "bcd";
        let c = capped(&long);
        assert!(c.ends_with('…') && c.chars().count() == LIVE_CHARS + 1 && !c.contains('b'));
        let l = latest(&long);
        assert!(l.starts_with('…') && l.ends_with("bcd") && l.chars().count() == LIVE_CHARS + 1);
        assert_eq!(capped("short"), "short");
        assert_eq!(latest("short"), "short");
        // (Cut at a character's edge.)
        let wide: String = "é".repeat(LIVE_CHARS + 2);
        assert_eq!(latest(&wide).chars().count(), LIVE_CHARS + 1);
    }
}
