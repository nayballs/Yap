//! **A call in a Code chat** (Claude Code's own Talk to Claude: "Claude
//! answers out loud and passes your requests to the session. Answer
//! permission prompts and plan approvals on screen."): **Claude's Haiku does
//! the talking** in front of the chat's Claude Code session.
//!
//! - **Each thing you say** goes to Haiku with what the session is doing
//!   (working or not, its last answer, a step waiting for your OK) and the
//!   call so far. Haiku answers in one or two spoken sentences and decides
//!   whether it's **a request for the session** ([`Reply::send`]): then your
//!   words go to the session as a spoken question always has
//!   (`assistant::heard`: straight to it, or queued behind its work, and its
//!   answer read aloud when it's done, `chat/turn/report.rs`), and Haiku's
//!   line is only the "On it". A question about the work ("what's it doing?",
//!   "did the tests pass?") or a chat ("thanks") is answered by Haiku alone,
//!   and the session isn't disturbed.
//! - **A step waiting for your OK** (Claude Code's permission prompt, a plan
//!   to approve: `claude_live::pending`) is said once: "Claude needs your OK
//!   on screen to …". It's answered on screen, never by voice.
//! - **Which Haiku**: Claude Haiku 5.5 on your Anthropic key when one is
//!   saved, else on your Claude plan (through Claude Code, as every plan
//!   call); neither, or Haiku failing, and the words go straight to the
//!   session as above, its answer read aloud ([`heard`] says `false`).
//! - What Haiku said shows over the message box for a few seconds
//!   (`yap-call-said`); nothing new is saved in the chat. The log has
//!   lengths and ids, never words.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::Duration;

use serde::Deserialize;
use tauri::{AppHandle, Emitter};

/// `yap-call-said`: Claude's line on a Code chat's call, shown over the box.
pub const SAID: &str = "yap-call-said";
/// Haiku, the newest.
pub const MODEL: &str = "claude-haiku-5-5";
/// The call lines Haiku reads back (yours and its own).
const HISTORY: usize = 12;
/// Haiku's longest wait before the words just go to the session.
const TIMEOUT: Duration = Duration::from_secs(8);
/// How much of the session's last answer Haiku reads.
const ANSWER_CHARS: usize = 1500;
/// About how much of the chat Haiku reads (`chat_so_far`).
const SO_FAR_CHARS: usize = 5000;

struct Talk {
    call: u64,
    conversation: Option<u64>,
    lines: VecDeque<(bool, String)>,
    /// The permission prompts already said.
    said_prompts: Vec<u64>,
}

static TALK: Mutex<Option<Talk>> = Mutex::new(None);

fn lock() -> std::sync::MutexGuard<'static, Option<Talk>> {
    TALK.lock().unwrap_or_else(|p| p.into_inner())
}

/// Haiku's answer.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Reply {
    #[serde(default)]
    pub say: String,
    #[serde(default)]
    pub send: bool,
}

/// The call started: the watcher for steps waiting for your OK.
pub fn begin(app: &AppHandle, call: u64, conversation: Option<u64>) {
    *lock() = Some(Talk { call, conversation, lines: VecDeque::new(), said_prompts: Vec::new() });
    // On the Claude plan, Haiku's Claude Code started now and waiting, so the
    // first turn doesn't wait for it to start.
    let cfg = crate::config::load();
    if endpoint(&cfg).is_some_and(|(_, _, p)| p == crate::ai::claude_plan::PROVIDER) {
        let workspace = crate::agents::code_chat::folder_of(conversation.or_else(super::conversation)).map(|f| f.name).unwrap_or_else(|| "this folder".into());
        crate::ai::claude_plan::spare::pin(crate::ai::claude_plan::Scope::Commands, Some((MODEL, &system_prompt(&workspace))));
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move { watch(app, call).await });
}

pub fn end(call: u64) {
    let mut g = lock();
    if g.as_ref().is_some_and(|t| t.call == call) {
        *g = None;
        crate::ai::claude_plan::spare::pin(crate::ai::claude_plan::Scope::Commands, None);
    }
}

/// You talked over Claude: nothing to undo here (its voice has stopped).
pub fn talked_over() {}

fn conversation_now(call: u64) -> Option<u64> {
    let fixed = lock().as_ref().filter(|t| t.call == call).and_then(|t| t.conversation);
    fixed.or_else(super::conversation)
}

/// **Haiku's endpoint**: (base URL, key, provider). Your Anthropic key,
/// else your Claude plan; `None`: neither.
fn endpoint(cfg: &crate::config::YapConfig) -> Option<(String, String, String)> {
    let key = cfg.provider_api_key("anthropic", "");
    if !key.trim().is_empty() {
        return Some((crate::ai::claude_plan::anthropic_url(), key, "anthropic".into()));
    }
    let plan = cfg.provider_api_key(crate::ai::claude_plan::PROVIDER, "");
    if !plan.trim().is_empty() {
        let url = crate::ai::claude_plan::scope_url(crate::ai::claude_plan::Scope::Commands);
        return Some((url, plan, crate::ai::claude_plan::PROVIDER.into()));
    }
    None
}

/// The system prompt: who Claude is on this call and how to answer.
pub fn system_prompt(workspace: &str) -> String {
    format!(
        "You are Claude, on a live voice call with the person. Their own Claude Code session is working in the \
         workspace \"{workspace}\" in this chat; you talk with them and pass their requests to it. Everything you \
         say is spoken aloud.\n\n\
         Reply with JSON only: {{\"say\": \"...\", \"send\": true|false}}.\n\
         - send true when they ask for work in the workspace: a change, a fix, running something, a question \
         about the code that needs looking at it, or anything else for the session. Then say is a short \
         acknowledgement in your own words (\"On it, I'll get it to add that test.\"), never the answer.\n\
         - send false when you can answer from what you know below: what the session is doing or did, \
         a recap, or small talk. Then say is the answer.\n\
         - say is one or two short spoken sentences, under 35 words, plain speech: no markdown, lists, \
         code or file paths read out character by character.\n\
         - Answer what they just said. A greeting or \"can you hear me?\" gets a short, friendly reply and \
         nothing more. Give the session's status only when they ask for it, or when it changed since you last \
         told them (the call so far is above): never repeat a status or an offer you already made.\n\
         - The session sees everything in the chat: screenshots, screen recordings, files, and its own          answers (the chat so far is below). Never say you or it can't see their screen or a video: if they          point at one, say what the session found if it's below, else send it on.\n\
         - Never claim the session did something the status doesn't show. Steps that need their OK are \
         approved on screen, never by voice: if they say yes to one, tell them to click it."
    )
}

/// What Haiku reads about the session now. Pure.
pub fn status_text(state: &str, last_answer: Option<&str>, waiting: Option<&str>) -> String {
    let doing = match state {
        "writing" => "The session is working on a turn now.",
        "taking" => "The session is working: it has answered and is waiting for background work.",
        _ => "The session is idle.",
    };
    let mut s = doing.to_string();
    if let Some(w) = waiting {
        s.push_str(&format!(" It's waiting for the person's OK on screen to: {w}."));
    }
    if let Some(a) = last_answer.filter(|a| !a.trim().is_empty()) {
        let tail: String = a.chars().rev().take(ANSWER_CHARS).collect::<Vec<_>>().into_iter().rev().collect();
        s.push_str(&format!("\n\nIts latest answer (the end of it):\n{tail}"));
    }
    s
}

/// What Haiku reads of the chat (newest last, about `SO_FAR_CHARS`): what they typed or said and
/// what they attached, the session's answers (their ends), this call's own lines, so the voice
/// knows what the session has seen and found (28 Dec 2026: it said it couldn't see a recording
/// the session had just gone through). Pure.
pub fn chat_so_far(messages: &[crate::chat::chats::ChatMessage]) -> String {
    let tail = |t: &str, n: usize| -> String {
        let t = t.trim();
        if t.chars().count() <= n {
            return t.to_string();
        }
        let s: String = t.chars().rev().take(n).collect::<Vec<_>>().into_iter().rev().collect();
        format!("…{s}")
    };
    let mut lines: Vec<String> = Vec::new();
    let mut used = 0;
    for m in messages.iter().rev().filter(|m| m.role == "user" || m.role == "assistant") {
        let line = match (m.role.as_str(), m.voice) {
            ("user", _) => {
                let mut l = format!("Them: {}", tail(&m.text, 400));
                if !m.images.is_empty() {
                    l.push_str(&format!(" [attached {} picture(s) or recording frame(s): the session sees them]", m.images.len()));
                }
                l
            }
            (_, true) => format!("You (on this call): {}", tail(&m.text, 300)),
            _ => format!("The session: {}", tail(&m.text, 1200)),
        };
        used += line.len();
        if used > SO_FAR_CHARS && !lines.is_empty() {
            break;
        }
        lines.push(line);
    }
    lines.reverse();
    lines.join("\n")
}

/// Haiku's reply out of its words (JSON, maybe in a fence or with words
/// around it); `None` when there's no usable line. Pure.
pub fn parse(text: &str) -> Option<Reply> {
    let start = text.find('{')?;
    let end = text.rfind('}')?;
    let r: Reply = serde_json::from_str(text.get(start..=end)?).ok()?;
    let say = r.say.trim().to_string();
    (!say.is_empty() || r.send).then_some(Reply { say, send: r.send })
}

fn pending_for(conversation: Option<u64>) -> Option<crate::integrations::claude_live::Pending> {
    let conversation = conversation?;
    crate::integrations::claude_live::pending().into_iter().find(|p| p.conversation == Some(conversation))
}

/// **Words said on a Code chat's call**: Haiku answers and passes requests
/// on. `false`: no Haiku (or it failed): the caller asks as a plain spoken
/// question does, straight to the session.
pub async fn heard(app: &AppHandle, call: u64, conversation: Option<u64>, question: &str, gen: u64) -> bool {
    let cfg = crate::config::load();
    let Some((base, key, provider)) = endpoint(&cfg) else { return false };
    let conversation = conversation.or_else(|| conversation_now(call));
    let workspace = crate::agents::code_chat::folder_of(conversation).map(|f| f.name).unwrap_or_else(|| "this folder".into());
    let state = conversation.map(crate::agents::runner::queue_state).unwrap_or("idle");
    let chat = conversation.and_then(crate::chat::chats::get);
    // The session's own latest answer: never a line of this call's (kept in the chat too, `voice`).
    let last = chat.as_ref().and_then(|c| c.messages.iter().rev().find(|m| m.role == "assistant" && !m.voice).map(|m| m.text.clone()));
    let so_far = chat.as_ref().map(|c| chat_so_far(&c.messages)).unwrap_or_default();
    let waiting = pending_for(conversation).map(|p| p.summary);
    let history: Vec<(bool, String)> = lock().as_ref().filter(|t| t.call == call).map(|t| t.lines.iter().cloned().collect()).unwrap_or_default();
    let mut messages = vec![serde_json::json!({"role": "system", "content": system_prompt(&workspace)})];
    let mut transcript = String::new();
    for (me, line) in &history {
        transcript.push_str(if *me { "Them: " } else { "You: " });
        transcript.push_str(line);
        transcript.push('\n');
    }
    messages.push(serde_json::json!({
        "role": "user",
        "content": format!(
            "The chat so far (newest last):\n{}\n\nStatus:\n{}\n\nThe call so far:\n{}\nThey just said: {}",
            if so_far.is_empty() { "(nothing yet)".to_string() } else { so_far },
            status_text(state, last.as_deref(), waiting.as_deref()),
            if transcript.is_empty() { "(nothing yet)\n".to_string() } else { transcript },
            question
        ),
    }));
    let opts = crate::ai::llm::ChatOptions { temperature: 0.3, max_tokens: None, timeout: TIMEOUT, disable_thinking: true };
    let started = std::time::Instant::now();
    let answer = tokio::time::timeout(TIMEOUT, crate::ai::llm::chat(&base, &key, MODEL, &provider, serde_json::Value::Array(messages), &opts)).await;
    let reply = match answer {
        Ok(Ok(text)) => parse(&text),
        Ok(Err(e)) => {
            tracing::warn!(error = %e, "Call: Haiku didn't answer; the words go to the session");
            None
        }
        Err(_) => {
            tracing::warn!("Call: Haiku took too long; the words go to the session");
            None
        }
    };
    let Some(reply) = reply else { return false };
    // A breath before it's said: carrying on now still joins the message.
    super::let_them_finish().await;
    // You carried on while Haiku answered: this reply's for half a sentence.
    if super::carried_on(app, call, gen, question) {
        return true;
    }
    super::answered(app, call);
    tracing::info!(ms = started.elapsed().as_millis() as u64, send = reply.send, len = reply.say.len(), "Call: Claude answered");
    if let Some(t) = lock().as_mut().filter(|t| t.call == call) {
        t.lines.push_back((true, question.to_string()));
        if !reply.say.is_empty() {
            t.lines.push_back((false, reply.say.clone()));
        }
        while t.lines.len() > HISTORY {
            t.lines.pop_front();
        }
    }
    // Kept in the thread, as the Claude app keeps a call's words: what you
    // said as your message, Claude's line as an answer marked spoken. (A
    // request passed on goes in as a spoken question does, below; its short
    // "on it" stays over the box.)
    let kept = !reply.send && !reply.say.is_empty() && keep(conversation, question, &reply.say);
    if !reply.say.is_empty() {
        say(app, call, &reply.say, kept.then_some(conversation).flatten());
    }
    if reply.send {
        // Your own words, to the session, as a spoken question goes.
        crate::chat::assistant::heard(app, question.to_string());
    }
    true
}

/// Claude's line: said, and shown over the box.
fn say(app: &AppHandle, call: u64, line: &str, kept_in: Option<u64>) {
    let _ = app.emit(SAID, serde_json::json!({ "callId": call, "text": line, "keptIn": kept_in }));
    if let Err(e) = crate::voice::tts::speak(line, None) {
        tracing::warn!(error = %e, "Call: couldn't say Claude's line");
    }
}

/// Your words and Claude's spoken line, into the chat (`voice` on both).
fn keep(conversation: Option<u64>, question: &str, line: &str) -> bool {
    let Some(id) = conversation else { return false };
    let saved = crate::chat::chats::append(id, "user", question, &[], None, true)
        .and_then(|_| crate::chat::chats::append(id, "assistant", line, &[], None, true));
    if let Err(e) = &saved {
        tracing::warn!(error = %e, "Call: the call's words weren't kept in the chat");
    }
    saved.is_ok()
}

/// **The watcher**: a step in this chat waiting for your OK is said once.
async fn watch(app: AppHandle, call: u64) {
    loop {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let Some(conversation) = ({
            let g = lock();
            match g.as_ref() {
                Some(t) if t.call == call => Some(t.conversation),
                _ => None,
            }
        }) else {
            return;
        };
        let conversation = conversation.or_else(super::conversation);
        let Some(p) = pending_for(conversation) else { continue };
        let fresh = {
            let mut g = lock();
            match g.as_mut() {
                Some(t) if t.call == call && !t.said_prompts.contains(&p.id) => {
                    t.said_prompts.push(p.id);
                    true
                }
                _ => false,
            }
        };
        if fresh {
            tracing::info!(prompt = p.id, "Call: a step waits for the person's OK");
            say(&app, call, &waiting_line(&p.summary), None);
        }
    }
}

/// What's said for a step waiting for your OK. Pure.
pub fn waiting_line(summary: &str) -> String {
    let what: String = summary.trim().trim_end_matches('.').chars().take(120).collect();
    if what.is_empty() {
        "Claude needs your OK on screen to carry on.".to_string()
    } else {
        format!("Claude needs your OK on screen to {}.", lower_first(&what))
    }
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        // Keep "I", acronyms and names as they are.
        Some(f) if f.is_uppercase() && c.clone().next().is_some_and(|n| n.is_lowercase()) => f.to_lowercase().chain(c).collect(),
        Some(f) => std::iter::once(f).chain(c).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_voice_reads_what_the_session_saw_and_said_not_only_its_own_lines() {
        let msg = |role: &str, text: &str, voice: bool, images: usize| crate::chat::chats::ChatMessage {
            role: role.into(),
            text: text.into(),
            voice,
            images: (0..images).map(|i| crate::chat::chats::ChatImage { id: format!("img{i}"), ..Default::default() }).collect(),
            ..Default::default()
        };
        let chat = vec![
            msg("user", "Here's a recording of the box jumping.", false, 2),
            msg("assistant", "The box clears on every pause, then retypes.", false, 0),
            msg("user", "Can you see it?", true, 0),
            msg("assistant", "Yes, the session went through it.", true, 0),
        ];
        let s = chat_so_far(&chat);
        assert!(s.contains("[attached 2 picture(s)"), "{s}");
        assert!(s.contains("The session: The box clears on every pause"), "{s}");
        assert!(s.contains("You (on this call): Yes"), "{s}");
        assert!(s.find("recording").unwrap() < s.find("Can you see it").unwrap(), "newest last: {s}");
        // A long chat keeps its newest messages.
        let long: Vec<_> = (0..40).map(|i| msg("assistant", &format!("answer {i} {}", "x".repeat(800)), false, 0)).collect();
        let s = chat_so_far(&long);
        assert!(s.contains("answer 39") && !s.contains("answer 0 "), "newest kept");
        assert!(s.len() < SO_FAR_CHARS + 1300);
    }

    #[test]
    fn haikus_json_is_read_with_or_without_a_fence() {
        assert_eq!(parse(r#"{"say": "On it.", "send": true}"#), Some(Reply { say: "On it.".into(), send: true }));
        assert_eq!(parse("```json\n{\"say\":\"It's running the tests.\",\"send\":false}\n```"), Some(Reply { say: "It's running the tests.".into(), send: false }));
        assert_eq!(parse("{\"send\": true}"), Some(Reply { say: String::new(), send: true }));
        assert_eq!(parse("{\"say\": \"  \", \"send\": false}"), None);
        assert_eq!(parse("Sure!"), None);
    }

    #[test]
    fn the_status_says_what_the_session_is_doing_and_the_end_of_its_answer() {
        let s = status_text("writing", Some("Done. All 12 tests pass."), Some("Run npm test"));
        assert!(s.starts_with("The session is working on a turn now."));
        assert!(s.contains("OK on screen to: Run npm test"));
        assert!(s.ends_with("Done. All 12 tests pass."));
        let long = "x".repeat(5000);
        assert!(status_text("idle", Some(&long), None).len() < ANSWER_CHARS + 200);
    }

    #[test]
    fn a_waiting_step_is_said_in_plain_words() {
        assert_eq!(waiting_line("Run npm test."), "Claude needs your OK on screen to run npm test.");
        assert_eq!(waiting_line("NPM install"), "Claude needs your OK on screen to NPM install.");
        assert_eq!(waiting_line(""), "Claude needs your OK on screen to carry on.");
    }

    #[test]
    fn the_prompt_keeps_approvals_on_screen() {
        let p = system_prompt("garden-planner");
        assert!(p.contains("\"garden-planner\""));
        assert!(p.contains("approved on screen, never by voice"));
    }
}
