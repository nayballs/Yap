//! **A chat sized to its model** (2026-10-25): how much of the model's
//! context a chat may use, counted in tokens, and which earlier messages go
//! to the model — the Chat view, the Voice Assistant and a meeting's Ask
//! threads. Before, Chat sent the last 19 messages whatever the model:
//! too many for an 8K model on this PC, a waste of a 64K or a 1M one.
//!
//! - **The context** of the model a call goes to ([`context_window`], also
//!   the ring's, `usage/context.rs`): the on-device model's real `n_ctx`
//!   (what the sidecar serves, else what it starts with), a self-hosted
//!   server's word (Ollama, LM Studio, llama.cpp's `/props`), a cloud
//!   model's from its provider's list, else the provider's usual
//!   ([`default_context`], approximate).
//! - **The budget** ([`budget`]): the history and the question get about
//!   70% of the context (the Voice Assistant 35%, at most 6K tokens: every
//!   tool step sends them again), and never more than what's left after
//!   the parts measured for the turn — the system prompt, the tools'
//!   schemas, the question's context block — and room for tool results and
//!   the answer. A cloud plan that counts tokens a minute (Groq's free plan,
//!   8,000; the provider's `x-ratelimit-limit-tokens` once it said) caps the
//!   whole request ([`rate_cap`]).
//! - **Counting** ([`Counter`]): about four characters a token with a
//!   margin ([`estimate`]: ASCII at 3.6, any other character one), or, for
//!   a long text sent to a llama.cpp server on this PC, the server's own
//!   tokenizer (`/tokenize`, cached). The ring counts the same way.
//! - **The window** ([`plan`]): every message when they fit; else the
//!   conversation's summary (`compact.rs`) and the messages after it; else
//!   the latest messages that fit. The start moves a few messages at a time
//!   (`step`), so a long chat's prompt keeps its start from turn to turn (a
//!   hybrid local model re-reads only from the first change).

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

use crate::chat::chats::ChatMessage;

/// Who asks: each has its own share of the model's context.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The Chat view (and a question dictated into it).
    Chat,
    /// The Voice Assistant: a smaller history (every tool step sends it
    /// again, and a spoken follow-up rarely needs the whole chat).
    Assistant,
    /// A note's Ask thread (the Notes view's bar, the notepad's sheet): the
    /// note itself is the big part of its prompt.
    Note,
}

impl Kind {
    /// The kind a `chat_turn` scope means.
    pub fn of_scope(scope: Option<&str>) -> Kind {
        if scope == Some("assistant") {
            Kind::Assistant
        } else {
            Kind::Chat
        }
    }

    /// The share of the context the history and the question may take.
    fn share(self) -> u64 {
        match self {
            Kind::Chat | Kind::Note => 70,
            Kind::Assistant => 35,
        }
    }

    /// At most this many tokens of history, whatever the model.
    fn most(self) -> u64 {
        match self {
            Kind::Assistant => ASSISTANT_MOST,
            Kind::Chat | Kind::Note => u64::MAX,
        }
    }

    /// The window's start moves this many messages at a time.
    pub fn step(self) -> usize {
        match self {
            Kind::Assistant => 4,
            Kind::Chat | Kind::Note => 6,
        }
    }

    /// **The kind whose room the question itself has** (6 Dec 2026): Chat's,
    /// whoever asks. The Voice Assistant's smaller share and its
    /// [`ASSISTANT_MOST`] are for its *earlier* history (every tool step sends
    /// it again, and a spoken follow-up rarely needs the whole chat), never
    /// the question's own: three screenshots asked about out loud (~8,300
    /// tokens at Claude) were "too long for Claude (200K context)" while the
    /// same question typed went, and two cost the turn every tool it could
    /// go without.
    pub fn of_question(self) -> Kind {
        match self {
            Kind::Assistant => Kind::Chat,
            k => k,
        }
    }
}

/// The Voice Assistant's history: at most this many tokens.
pub const ASSISTANT_MOST: u64 = 6_000;
/// Each message's own tokens besides its text (its role, the chat
/// template's marks).
pub const MESSAGE_OVERHEAD: u64 = 6;
/// A picture of unknown size (an older Yap kept no width and height).
pub const IMAGE_TOKENS: u64 = 1_000;

/// The pixels over 750 once the picture is brought within `edge` pixels on
/// its long side and `pixels` in all, at least 85 (a small tile's cost at
/// OpenAI): Anthropic's published rule. Pure.
fn per_750(w: f64, h: f64, edge: f64, pixels: f64) -> u64 {
    let edge = (edge / w.max(h)).min(1.0);
    let area = (pixels / (w * h * edge * edge)).sqrt().min(1.0);
    let scale = edge * area;
    ((w * scale * h * scale / 750.0).ceil() as u64).max(85)
}

/// Squares of `side` pixels a picture takes (a vision model's patches). Pure.
fn squares(w: f64, h: f64, side: f64) -> u64 {
    ((w / side).ceil() * (h / side).ceil()) as u64
}

/// OpenAI at high detail: brought within 2,048 pixels, then 768 on its short
/// side, 85 and 170 a 512-pixel tile. Pure.
fn openai_tiles(w: f64, h: f64) -> u64 {
    let s = (2_048.0 / w.max(h)).min(1.0);
    let (w, h) = (w * s, h * s);
    let s = (768.0 / w.min(h)).min(1.0);
    85 + 170 * squares(w * s, h * s, 512.0)
}

/// Gemini 2's: a picture within 384 pixels both ways 258; a bigger one in
/// tiles of two-thirds of its short side (256 to 768 pixels), 258 each. Pure.
fn gemini_tiles(w: f64, h: f64) -> u64 {
    if w <= 384.0 && h <= 384.0 {
        return 258;
    }
    let unit = (w.min(h) / 1.5).floor().clamp(256.0, 768.0);
    258 * squares(w, h, unit)
}

/// **What a picture costs where it goes** (2026-11-01), by the size of the
/// copy `provider` gets (`snip::images::long_edge`: 1,024 pixels for a model
/// on this PC — `here` —, Claude 2,576, Gemini 3,072, 2,048 elsewhere) and
/// what that provider counts, never under it, so a long chat with pictures
/// never overflows the model's context. From 31 Oct 2026 every picture
/// counted by Claude's older rule (within 1,568 pixels and 1.15 megapixels:
/// a full-HD screenshot ≈ 1,530, a 400 × 200 snip ≈ 110), and until then
/// 1,000, so three small snips didn't fit beside Chat's own prompt on Groq's
/// free plan (8,000 tokens a minute).
///
/// - **Claude**: its high-resolution models (Opus 4.7 and later, Sonnet 5
///   and later) take up to 2,576 pixels and 3.75 megapixels, the pixels over
///   750 (up to ~5,000; Anthropic says ~4,784): a full-HD screenshot ≈ 2,770.
/// - **OpenAI**: its tiles at high detail or its 32-pixel patches (at most
///   1,536), whichever is more.
/// - **Gemini**: Gemini 2's tiles, at least 1,120 (Gemini 3's for a picture).
/// - **Groq**: its vision models are Qwen's, a token a 32-pixel square (+2).
/// - **A model on this PC**: the pixels over 750 of its 1,024-pixel copy
///   (Qwen's 28- and 32-pixel squares come to fewer).
/// - **Anything else** (OpenRouter, a server elsewhere): Claude's
///   high-resolution rule, the most a model behind it is known to count.
///
/// An unknown size counts as a full-HD screenshot there, at least
/// [`IMAGE_TOKENS`]. Pure.
pub fn image_tokens_at(provider: &str, here: bool, w: u32, h: u32) -> u64 {
    if w == 0 || h == 0 {
        return image_tokens_at(provider, here, 1_920, 1_080).max(IMAGE_TOKENS);
    }
    let (w, h) = crate::snip::images::fit(w, h, crate::snip::images::long_edge(provider, here));
    let (w, h) = (f64::from(w), f64::from(h));
    if here {
        return per_750(w, h, f64::INFINITY, f64::INFINITY);
    }
    match crate::ai::claude_plan::as_api(provider) {
        "openai" => openai_tiles(w, h).max(squares(w, h, 32.0).min(1_536)),
        "gemini" => gemini_tiles(w, h).max(1_120),
        "groq" => (squares(w, h, 32.0) + 2).max(85),
        _ => per_750(w, h, 2_576.0, 3_750_000.0),
    }
}

/// A content part's picture size, read from its data URL's PNG header (the
/// copies Yap sends are PNGs, `snip::images::fit_png`). Pure.
fn part_size(part: &Value) -> Option<(u32, u32)> {
    use base64::Engine;
    let url = part["image_url"]["url"].as_str()?;
    let (head, data) = url.split_once(',')?;
    if !head.starts_with("data:image/png") || !head.ends_with(";base64") {
        return None;
    }
    // 44 characters are 33 bytes: the signature and the IHDR chunk's size.
    let bytes = base64::engine::general_purpose::STANDARD.decode(data.get(..44)?).ok()?;
    crate::snip::images::png_size(&bytes)
}

/// What one picture part of a request costs at `provider` (its size from
/// the picture itself; one that can't be read as a full-HD screenshot).
/// Pure.
pub fn part_tokens(part: &Value, provider: &str, here: bool) -> u64 {
    let (w, h) = part_size(part).unwrap_or((0, 0));
    image_tokens_at(provider, here, w, h)
}

/// What the pictures in one OpenAI message cost at `provider`: a question's
/// screenshots, earlier ones sent again, the pictures the model looked at
/// (`chat/pictures.rs`). Pure.
pub fn images_in(m: &Value, provider: &str, here: bool) -> u64 {
    m["content"].as_array().into_iter().flatten().filter(|p| p["type"] == "image_url").map(|p| part_tokens(p, provider, here)).sum()
}
/// How many earlier screenshots go again whole.
const IMAGES_AGAIN: usize = 3;
/// Groq's free plan: tokens a minute, until Groq's own header says.
const GROQ_FREE_TPM: u64 = 8_000;

/// How a turn's history is chosen: always [`Mode::Summary`] in the app; a
/// model evaluation compares (`YAP_EVAL_HISTORY` = messages | window |
/// summary).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// The last 19 messages, as until 25 Oct 2026 (`chats::CHAT_HISTORY`).
    Messages,
    /// The token window alone, no summary.
    Window,
    /// The token window and the summary of what's older.
    Summary,
}

/// This run's [`Mode`].
pub fn mode() -> Mode {
    if crate::ai::eval::active() {
        match std::env::var("YAP_EVAL_HISTORY").as_deref() {
            Ok("messages") => return Mode::Messages,
            Ok("window") => return Mode::Window,
            _ => {}
        }
    }
    Mode::Summary
}

// ---- counting -------------------------------------------------------------------------------

/// About four characters a token, with a margin: ASCII at 3.6 characters a
/// token (English prose is ~4 on the models Yap uses; code and JSON less),
/// every other character one (accents, other alphabets, CJK). Pure.
pub fn estimate(text: &str) -> u64 {
    let (mut ascii, mut other) = (0u64, 0u64);
    for c in text.chars() {
        if c.is_ascii() {
            ascii += 1;
        } else {
            other += 1;
        }
    }
    (ascii * 10).div_ceil(36) + other
}

/// Texts this long or longer are counted by a llama.cpp server's own
/// tokenizer when the call goes to one on this PC; shorter ones (most
/// messages) are estimated: the margin covers them.
const TOKENIZE_FROM: usize = 1_500;
const TOKENIZE_TIMEOUT: Duration = Duration::from_secs(3);

/// The servers that answered no `/tokenize` (an Ollama, an LM Studio): not
/// asked again this session.
static NO_TOKENIZE: Mutex<Option<HashSet<String>>> = Mutex::new(None);
/// Counts a server gave, by its address and the text's hash.
static COUNTED: Mutex<Option<HashMap<(String, u64), u64>>> = Mutex::new(None);
/// The cache's size before it starts again.
const COUNTED_MAX: usize = 4_096;

/// Servers on this PC that weren't there when looked for, and when.
static DOWN: Mutex<Option<HashMap<String, std::time::Instant>>> = Mutex::new(None);
/// How long a server found not there is left alone by the probes.
const DOWN_FOR: Duration = Duration::from_secs(15);
/// What a server on this PC gets to take a connection, per address.
const LOCAL_CONNECT: Duration = Duration::from_millis(300);

fn is_down(root: &str) -> bool {
    DOWN.lock().ok().is_some_and(|g| g.as_ref().and_then(|m| m.get(root)).is_some_and(|at| at.elapsed() < DOWN_FOR))
}

/// Whether a server on this PC is there at all: its port takes a
/// connection within [`LOCAL_CONNECT`] (a connection only, nothing sent;
/// it never leaves this PC). Windows retries a refused local connection
/// for ~2 s, and each probe before a question — the server's model list,
/// `/props`, `/tokenize` — paid it: a server that's off took ~8 s to say
/// so (2026-10-26). One that isn't there is remembered for [`DOWN_FOR`].
async fn there(root: &str) -> bool {
    if is_down(root) {
        return false;
    }
    let Some((host, port)) = reqwest::Url::parse(root).ok().and_then(|u| Some((u.host_str()?.trim_matches(['[', ']']).to_string(), u.port_or_known_default()?))) else {
        return true;
    };
    // Only this PC's own addresses are probed (no receipt for them): a name
    // that resolves anywhere else is left to the request itself, which goes
    // through the network receipts.
    let addrs: Vec<std::net::SocketAddr> = match tokio::net::lookup_host((host.as_str(), port)).await {
        Ok(a) => a.filter(|a| a.ip().is_loopback()).collect(),
        Err(_) => return true,
    };
    if addrs.is_empty() {
        return true;
    }
    for addr in addrs {
        if matches!(tokio::time::timeout(LOCAL_CONNECT, tokio::net::TcpStream::connect(addr)).await, Ok(Ok(_))) {
            return true;
        }
    }
    if let Ok(mut g) = DOWN.lock() {
        g.get_or_insert_with(HashMap::new).insert(root.to_string(), std::time::Instant::now());
    }
    false
}

/// What counts a call's tokens: [`estimate`], or the server's tokenizer
/// for a long text sent to a llama.cpp server on this PC.
#[derive(Debug, Clone, Default)]
pub struct Counter {
    /// The server's root (`http://127.0.0.1:8080`), when it may be asked.
    root: Option<String>,
    provider: String,
    /// The model runs on this PC: its pictures are 1,024-pixel copies, and
    /// earlier screenshots don't go again (`snip::turn::history_budget`).
    here: bool,
}

impl Counter {
    /// Estimates only.
    #[cfg(test)]
    pub fn estimate_only() -> Counter {
        Counter::default()
    }

    /// Estimates only, for a call to `provider` (`here`: on this PC).
    #[cfg(test)]
    pub fn estimate_for(provider: &str, here: bool) -> Counter {
        Counter { root: None, provider: provider.to_string(), here }
    }

    /// The counter for a call to `provider` at `base_url`: the on-device
    /// model, or a self-hosted server on this PC, counts long texts itself
    /// (once it's loaded); anything else is estimated.
    pub fn for_call(provider: &str, base_url: &str) -> Counter {
        let here = crate::ai::ai_model::runs_here(provider, base_url);
        let asks = matches!(provider, crate::ai::local_llm::PROVIDER_ONDEVICE | "local" | "custom")
            && here
            && !crate::ai::local_llm::on_demand::is_standby(base_url);
        let root = asks.then(|| server_root(base_url).to_string()).filter(|r| !r.is_empty() && !refused(r));
        Counter { root, provider: provider.to_string(), here }
    }

    /// A picture of `w` × `h` as this call sends it ([`image_tokens_at`]).
    pub fn picture(&self, w: u32, h: u32) -> u64 {
        image_tokens_at(&self.provider, self.here, w, h)
    }

    /// `text`'s tokens.
    pub async fn count(&self, text: &str) -> u64 {
        let Some(root) = self.root.as_deref().filter(|r| text.len() >= TOKENIZE_FROM && !is_down(r)) else {
            return estimate(text);
        };
        let key = (root.to_string(), hash(text));
        if let Some(n) = COUNTED.lock().ok().and_then(|g| g.as_ref().and_then(|m| m.get(&key).copied())) {
            return n;
        }
        match tokenize(root, &self.provider, text).await {
            Some(n) => {
                if let Ok(mut g) = COUNTED.lock() {
                    let m = g.get_or_insert_with(HashMap::new);
                    if m.len() >= COUNTED_MAX {
                        m.clear();
                    }
                    m.insert(key, n);
                }
                n
            }
            None => {
                if let Ok(mut g) = NO_TOKENIZE.lock() {
                    g.get_or_insert_with(HashSet::new).insert(root.to_string());
                }
                estimate(text)
            }
        }
    }

    /// The tokens of messages as a request carries them (OpenAI messages:
    /// their text, a tool call's arguments, their pictures, and each
    /// message's overhead).
    pub async fn count_messages(&self, messages: &[Value]) -> u64 {
        let mut n = 0;
        for m in messages {
            n += self.count(&message_text(m)).await + images_in(m, &self.provider, self.here) + MESSAGE_OVERHEAD;
        }
        n
    }
}

fn refused(root: &str) -> bool {
    NO_TOKENIZE.lock().ok().is_some_and(|g| g.as_ref().is_some_and(|s| s.contains(root)))
}

fn hash(text: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

/// A server's own address under its OpenAI-compatible `/v1`. Pure.
fn server_root(base_url: &str) -> &str {
    let b = base_url.trim().trim_end_matches('/');
    b.strip_suffix("/v1").unwrap_or(b)
}

/// llama.cpp's `POST /tokenize {content}` → how many tokens (`None`: the
/// server can't say).
async fn tokenize(root: &str, provider: &str, text: &str) -> Option<u64> {
    use crate::privacy::net::Recorded;
    let client = reqwest::Client::builder().timeout(TOKENIZE_TIMEOUT).build().ok()?;
    // The on-device model's key when it's Yap's own server (`local_llm::key`).
    let req = client.post(format!("{root}/tokenize")).json(&serde_json::json!({ "content": text }));
    let resp = crate::ai::local_llm::key::authorize(req, root)
        .send_for(crate::privacy::net::Purpose::Ai(provider.to_string()))
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let v: Value = resp.json().await.ok()?;
    v["tokens"].as_array().map(|t| t.len() as u64)
}

/// The text of one OpenAI message, as counted: its content (a question
/// with screenshots: its text parts), and its tool calls' names and
/// arguments. Pure.
pub fn message_text(m: &Value) -> String {
    let mut text = crate::snip::turn::text_of(&m["content"]).unwrap_or_default();
    for call in m["tool_calls"].as_array().into_iter().flatten() {
        text.push(' ');
        text.push_str(call["function"]["name"].as_str().unwrap_or(""));
        text.push(' ');
        match &call["function"]["arguments"] {
            Value::String(s) => text.push_str(s),
            other => text.push_str(&other.to_string()),
        }
    }
    text
}

/// What each message of a conversation costs as a turn sends it: its
/// text, an earlier web answer's replayed search (`replay`,
/// `chats::history_messages`), and the screenshots sent again (the newest
/// three whole, each by its size where it goes — none to a model on this
/// PC —, the rest a line).
pub async fn message_costs(counter: &Counter, messages: &[ChatMessage], replay: bool) -> Vec<u64> {
    let mut costs = Vec::with_capacity(messages.len());
    for i in 0..messages.len() {
        let sent = if replay {
            crate::chat::chats::history_message(messages, i)
        } else {
            vec![serde_json::json!({ "role": messages[i].role, "content": messages[i].text })]
        };
        // (A question's attached files: their text, sent again with it; counted
        // by their tokens where the text alone was.)
        let files = if replay { 0 } else { crate::chat::attachments::tokens_of(&messages[i].attachments) };
        costs.push(counter.count_messages(&sent).await + files);
    }
    // Screenshots: the newest few sent again whole.
    let mut whole = if counter.here { 0 } else { IMAGES_AGAIN };
    for (i, m) in messages.iter().enumerate().rev() {
        for img in &m.images {
            if whole > 0 {
                costs[i] += counter.picture(img.w, img.h);
                whole -= 1;
            } else {
                costs[i] += 20;
            }
        }
    }
    costs
}

// ---- the context ------------------------------------------------------------------------------

/// A provider's context when nothing says (its list didn't have the model,
/// a server didn't say): the pages call it approximate. Pure.
pub fn default_context(provider: &str) -> u64 {
    match crate::ai::claude_plan::as_api(provider) {
        "groq" => 131_072,
        "anthropic" => 200_000,
        "gemini" => 1_048_576,
        "openai" | "openrouter" => 128_000,
        // Ollama's and LM Studio's own defaults are smaller still.
        _ => 8_192,
    }
}

/// The context of the model a call to `provider`'s `model` at `base_url`
/// goes to, and whether the model or its server said so (else
/// [`default_context`]): the on-device model's own (what the sidecar
/// serves, its log's `n_ctx`, else what it starts with), a self-hosted
/// server's word, a cloud model's from its provider's list.
pub async fn context_window(cfg: &crate::config::YapConfig, provider: &str, model: &str, base_url: &str) -> (u64, bool) {
    #[cfg(debug_assertions)]
    if let Some(n) = eval_context() {
        return (n, true);
    }
    if provider == crate::ai::local_llm::PROVIDER_ONDEVICE {
        return (u64::from(crate::ai::local_llm::context::context_now(cfg)), true);
    }
    if matches!(provider, "local" | "custom") {
        let here = crate::ai::ai_model::runs_here(provider, base_url);
        // A server on this PC that's off: no probes (the question goes,
        // and says it couldn't reach it, at once).
        if here && !there(server_root(base_url)).await {
            return (default_context(provider), false);
        }
        if let Some(n) = crate::ai::model_catalog::server_context_here(cfg, provider, base_url, model).await {
            return (n, true);
        }
        // A llama.cpp server on this PC that lists its model by another
        // name: the one context it serves.
        if here {
            if let Some(n) = served_context(base_url).await {
                return (n, true);
            }
        }
        return (default_context(provider), false);
    }
    match crate::ai::model_catalog::listed_model(provider, model).and_then(|m| m.context) {
        Some(n) if n > 0 => (n, true),
        _ => (default_context(provider), false),
    }
}

/// What a llama.cpp server on this PC says it serves (`GET /props`), asked
/// at most once a minute per server (`None`: it doesn't say).
async fn served_context(base_url: &str) -> Option<u64> {
    use crate::privacy::net::Recorded;
    /// When each server was asked, and what it said.
    type Seen = HashMap<String, (std::time::Instant, Option<u64>)>;
    static SEEN: Mutex<Option<Seen>> = Mutex::new(None);
    let root = server_root(base_url).to_string();
    if let Some((at, n)) = SEEN.lock().ok().and_then(|g| g.as_ref().and_then(|m| m.get(&root).copied())) {
        if at.elapsed() < Duration::from_secs(60) {
            return n;
        }
    }
    let asked = async {
        let client = reqwest::Client::builder().timeout(TOKENIZE_TIMEOUT).build().ok()?;
        let resp = client.get(format!("{root}/props")).send_for(crate::privacy::net::Purpose::ModelList("your server".into())).await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let v: Value = resp.json().await.ok()?;
        crate::ai::model_catalog::parse_llamacpp_props(&v)
    };
    let n = asked.await;
    if let Ok(mut g) = SEEN.lock() {
        g.get_or_insert_with(HashMap::new).insert(root, (std::time::Instant::now(), n));
    }
    n
}

/// A model evaluation's stand-in context (`YAP_EVAL_CONTEXT`, tokens): a
/// cloud model made to fill up as fast as a small one, to compare the
/// window with the summary on a few thousand tokens.
#[cfg(debug_assertions)]
fn eval_context() -> Option<u64> {
    if !crate::ai::eval::active() {
        return None;
    }
    std::env::var("YAP_EVAL_CONTEXT").ok().and_then(|v| v.trim().parse::<u64>().ok()).filter(|n| *n >= 1_024)
}

/// "8K", "64K", "128K", "200K", "1M" (`localContext.js fmtTokens`). Pure.
pub fn context_label(n: u64) -> String {
    if n >= 1_048_576 && n.is_multiple_of(1_048_576) {
        return format!("{}M", n / 1_048_576);
    }
    if n >= 1_000_000 {
        let m = (n as f64 / 100_000.0).round() / 10.0;
        return format!("{m}M").replace(".0M", "M");
    }
    if n.is_multiple_of(1_000) && n >= 1_000 {
        return format!("{}K", n / 1_000);
    }
    if n.is_multiple_of(1_024) && n >= 1_024 {
        return format!("{}K", n / 1_024);
    }
    if n >= 1_000 {
        return format!("{}K", (n as f64 / 1_000.0).round() as u64);
    }
    n.to_string()
}

/// A model as a sentence names it: the on-device model's own name
/// ("Qwen3.5 4B"), else a readable one from its id ("GPT-OSS 20B").
pub fn model_label(provider: &str, model: &str, on_device_name: &str) -> String {
    if provider == crate::ai::local_llm::PROVIDER_ONDEVICE && !on_device_name.trim().is_empty() {
        return on_device_name.trim().to_string();
    }
    let named = crate::ai::model_catalog::derive_name(model);
    if named.trim().is_empty() {
        "the model".to_string()
    } else {
        named
    }
}

/// **The plain sentence for "too long"**: "That's too long for Qwen3.5 4B
/// (64K context)." Pure.
pub fn too_long(label: &str, context: u64) -> String {
    format!("That's too long for {label} ({} context).", context_label(context))
}

/// The start [`too_long`]'s sentences share (the pages know them by it).
pub const TOO_LONG: &str = "That's too long for ";

/// An AI call's error as the person reads it: a provider's "too long for
/// the context" (`llm::says_too_long`) as [`too_long`]'s sentence; more
/// than the plan sends in a minute as "That's too long for GPT-OSS 20B on
/// your Groq plan (8,000 tokens a minute)."; a chat format that refused
/// the conversation even taking turns (`llm::format_refused`) in a
/// sentence; anything else as it was. Pure.
pub fn plain_error(err: String, label: &str, context: u64, provider: &str) -> String {
    if err.contains(crate::ai::llm::CONTEXT_EXCEEDED) {
        return too_long(label, context);
    }
    if crate::ai::llm::format_refused(&err) {
        return format!("{label} couldn't read this conversation: its chat format is strict. Start a new chat, or pick another model.");
    }
    if let Some(at) = err.find(crate::ai::llm::TOO_MUCH_A_MINUTE) {
        let limit: u64 = err[at + crate::ai::llm::TOO_MUCH_A_MINUTE.len()..].trim().parse().unwrap_or(0);
        return too_much_a_minute(label, provider, limit);
    }
    // An answer's body that stopped coming, however a path put it (the HTTP
    // library says "error decoding response body" for every such failure).
    if err.to_ascii_lowercase().contains("error decoding response body") {
        return crate::ai::llm::CUT_OFF.to_string();
    }
    err
}

/// "That's too long for GPT-OSS 20B on your Groq plan (8,000 tokens a
/// minute)." — the plan's limit, not the model's context, is what's short.
/// Pure.
pub fn too_much_a_minute(label: &str, provider: &str, tokens_per_minute: u64) -> String {
    let who = crate::privacy::net::provider_name(provider);
    format!("{TOO_LONG}{label} on your {who} plan ({} tokens a minute).", thousands(tokens_per_minute))
}

/// "8,000". Pure.
fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

// ---- a plan's tokens a minute ------------------------------------------------------------------

static RATES: Mutex<Option<HashMap<String, u64>>> = Mutex::new(None);

/// A cloud provider said how many tokens a minute this key may send
/// (`x-ratelimit-limit-tokens`, or Groq's "Limit 8000" when it refused a
/// request): a request is kept under it.
pub fn heard_rate_limit(provider: &str, tokens_per_minute: u64) {
    if tokens_per_minute == 0 || crate::ai::local_llm::PROVIDER_ONDEVICE == provider {
        return;
    }
    if let Ok(mut g) = RATES.lock() {
        g.get_or_insert_with(HashMap::new).insert(provider.to_string(), tokens_per_minute);
    }
}

/// The most one request to `provider` should carry for the key's plan:
/// 90% of its tokens a minute (Groq's free plan, 8,000, until Groq says).
/// `None`: no such limit known.
pub fn rate_cap(provider: &str) -> Option<u64> {
    rate_limit(provider).map(|t| t * 9 / 10)
}

/// The key's plan's tokens a minute itself (what the person is told).
pub fn rate_limit(provider: &str) -> Option<u64> {
    let known = RATES.lock().ok().and_then(|g| g.as_ref().and_then(|m| m.get(provider).copied()));
    known.or((provider == "groq").then_some(GROQ_FREE_TPM))
}

/// The most a request to `model` may carry so it stays at the model's
/// cheaper rate (`usage::prices::price_line`: Claude Haiku 5.5's prompts
/// over 100K tokens cost five times as much, 2026-10-27): 80% of the line,
/// since Yap estimates tokens (`estimate`) and a newer tokenizer (Claude's)
/// counts up to ~30% more. `None`: one price at any length.
pub fn price_cap(provider: &str, model: &str) -> Option<u64> {
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    crate::ai::usage::prices::price_line(provider, model, &today).map(|line| line * 4 / 5)
}

/// What one request to `model` may carry: within the plan's tokens a
/// minute ([`rate_cap`]) and the model's cheaper rate ([`price_cap`]). The
/// history is sized to it, so a long chat's summary takes over before a
/// request would cost more; a question longer than that still goes (it's
/// the person's own paste: the "too long" check uses [`rate_cap`] alone).
pub fn request_cap(provider: &str, model: &str) -> Option<u64> {
    match (rate_cap(provider), price_cap(provider, model)) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

// ---- the budget --------------------------------------------------------------------------------

/// What a turn may send.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Budget {
    /// The model's context, in tokens.
    pub context: u64,
    /// The model or its server said so (else a provider's usual).
    pub known: bool,
    /// The whole first request: the context less the answer's room, within
    /// a plan's tokens a minute.
    pub request: u64,
    /// The parts measured for the turn: the system prompt, the tools'
    /// schemas, the question's context block.
    pub fixed: u64,
    /// The history and the question.
    pub history: u64,
}

/// The budget for a turn on a model of `context` tokens whose fixed parts
/// take `fixed` (`tools`: it gets tool results too; `cap`: [`rate_cap`]).
/// Pure.
pub fn budget(context: u64, known: bool, fixed: u64, kind: Kind, tools: bool, cap: Option<u64>) -> Budget {
    // The answer's room: an eighth of the context, 512 to 8K tokens.
    let reply = (context / 8).clamp(512, 8_192).min(context / 2);
    let request = context.saturating_sub(reply).min(cap.unwrap_or(u64::MAX));
    // Tool results' room (a note, a page read): an eighth of the request.
    let tool_room = if tools { (request / 8).clamp(512, 16_384).min(request / 4) } else { 0 };
    let share = context.saturating_mul(kind.share()) / 100;
    let history = share.min(request.saturating_sub(fixed + tool_room)).min(kind.most());
    Budget { context, known, request, fixed, history }
}

/// **The earlier history's room beside a question** of `question` tokens:
/// what the question leaves of its own room ([`Kind::of_question`]), within
/// the kind's history budget. Chat and a note: their budget less the
/// question, as ever. The Voice Assistant: its own budget (6K at most) for
/// the history, less only what a big question (screenshots) leaves of the
/// rest. Pure.
pub fn history_room(context: u64, known: bool, fixed: u64, kind: Kind, tools: bool, cap: Option<u64>, question: u64) -> u64 {
    let left = budget(context, known, fixed, kind.of_question(), tools, cap).history.saturating_sub(question);
    budget(context, known, fixed, kind, tools, cap).history.min(left)
}

// ---- the window ---------------------------------------------------------------------------------

/// Which earlier messages a turn sends.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Plan {
    /// The first message sent whole.
    pub start: usize,
    /// The conversation's summary goes before them (`compact.rs`).
    pub summary: bool,
    /// Older messages left out with nothing in their place (no summary yet,
    /// or too little room even with it).
    pub left_out: usize,
    /// The history's tokens as sent, the summary's included.
    pub tokens: u64,
}

/// The window: every message when they fit in `room` tokens (with a
/// summary written, only while they take half the room or less: a much
/// bigger model since, say — else the summary stays, and the prompt keeps
/// its start); else the summary (`(upto, its tokens)`: it covers `..upto`)
/// and the messages after it; else the latest that fit — with the summary
/// when it fits beside them. A start that has to move goes `step` messages
/// at a time, so it stays put for a few turns. Pure.
pub fn plan(costs: &[u64], summary: Option<(usize, u64)>, room: u64, step: usize) -> Plan {
    let len = costs.len();
    let total: u64 = costs.iter().sum();
    let summarised = summary.is_some_and(|(upto, _)| upto > 0 && upto <= len);
    if total <= room && (!summarised || total <= room / 2) {
        return Plan { start: 0, summary: false, left_out: 0, tokens: total };
    }
    let step = step.max(1);
    let from_end = |from: usize| -> u64 { costs[from.min(len)..].iter().sum() };
    // The fewest messages dropped for `room`, from `base`, `step` at a time —
    // and once a step would reach the end, the latest that fit two at a time
    // (a question and its answer), so the newest are never dropped while
    // they fit (18 Nov 2026: three answers of 300 tokens in a room of 1,000
    // sent no history at all, the step past the end taken as "nothing fits").
    let first_fitting = |base: usize, room: u64| -> usize {
        let (mut s, mut last) = (base, base);
        while s < len {
            if from_end(s) <= room {
                return s;
            }
            last = s;
            s += step;
        }
        let mut s = last + 2;
        while s < len {
            if from_end(s) <= room {
                return s;
            }
            s += 2;
        }
        len
    };
    if let Some((upto, cost)) = summary.filter(|(upto, _)| *upto > 0 && *upto <= len) {
        if cost < room {
            // (Nothing after it fits beside it: the latest that fit, below.)
            let s = first_fitting(upto, room - cost);
            if s < len || upto == len {
                return Plan { start: s, summary: true, left_out: s - upto, tokens: cost + from_end(s) };
            }
        }
    }
    if total <= room {
        return Plan { start: 0, summary: false, left_out: 0, tokens: total };
    }
    let s = first_fitting(0, room);
    Plan { start: s, summary: false, left_out: s, tokens: from_end(s) }
}

/// Where the older messages a summary should cover end, after an answer
/// (`compact.rs`): `Some(from..to)` when the history fills 75% of its
/// `room` (or the model's context is 75% used — `ring` — and the history
/// fills half the room: a big prompt alone isn't the history's), keeping the latest
/// ~40% of the room whole (at least the last turn), starting on a question
/// (`users`), and only when there's enough to be worth a summary. `summary`
/// = the one there is (`(upto, its tokens)`). Pure.
pub fn due(costs: &[u64], users: &[bool], summary: Option<(usize, u64)>, room: u64, ring: Option<f64>) -> Option<std::ops::Range<usize>> {
    let len = costs.len();
    if len < 4 || room == 0 {
        return None;
    }
    let (from, have) = summary.filter(|(upto, _)| *upto <= len).unwrap_or((0, 0));
    let now: u64 = have + costs[from..].iter().sum::<u64>();
    let fill = now as f64 / room as f64;
    let full = fill >= 0.75 || (fill >= 0.5 && ring.is_some_and(|r| r >= 0.75));
    if !full {
        return None;
    }
    // Keep the latest ~40% of the room whole.
    let keep = room * 2 / 5;
    let mut to = len;
    let mut kept = 0;
    while to > from && kept + costs[to - 1] <= keep {
        to -= 1;
        kept += costs[to];
    }
    // At least the last turn whole; the part kept starts on a question.
    to = to.min(len.saturating_sub(2));
    while to < len.saturating_sub(2) && !users.get(to).copied().unwrap_or(true) {
        to += 1;
    }
    while to > from && !users.get(to).copied().unwrap_or(true) {
        to -= 1;
    }
    let older: u64 = costs[from..to.max(from)].iter().sum();
    let worth = older >= (room / 10).max(300);
    (to >= from + 2 && worth).then_some(from..to)
}

// ---- a turn's tool results ---------------------------------------------------------------------

/// What a tool result says when there's no room left in the request for it.
pub const NO_ROOM: &str = "There's no room left in the model's context for more results this turn. Answer with what you have, and say what you couldn't read.";
/// The note on a result that was shortened.
pub const CUT_NOTE: &str = "Shortened to fit the model's context. Ask for less at a time (a page's next part, a note's next lines) if you need more.";
const CUT_MARK: &str = "… [cut to fit the model's context]";

/// A tool's result within `tokens` (what the request has left, `agent.rs`):
/// as it is when it fits; else its longest texts shortened, each marked,
/// then its longest lists halved, until it does — with [`CUT_NOTE`] for the
/// model; with too little room for that, [`NO_ROOM`]. So one turn's page
/// reads and notes can never overflow the model's context. Pure.
pub fn fit_result(result: &Value, tokens: u64) -> String {
    let whole = result.to_string();
    if estimate(&whole) <= tokens {
        return whole;
    }
    let refusal = || serde_json::json!({ "success": false, "error": NO_ROOM }).to_string();
    if tokens < 150 {
        return refusal();
    }
    let mut v = result.clone();
    if let Some(o) = v.as_object_mut() {
        o.insert("note".into(), Value::String(CUT_NOTE.into()));
    }
    // The longest texts first, a little more than what's over each time.
    for _ in 0..64 {
        let s = v.to_string();
        let over = estimate(&s).saturating_sub(tokens);
        if over == 0 {
            return s;
        }
        let mut best = (0, Vec::new());
        longest(&v, &mut Vec::new(), &mut best, false);
        let Some(Value::String(leaf)) = at(&mut v, &best.1) else { break };
        let n = leaf.chars().count();
        if n <= 120 {
            break;
        }
        let cut = ((over as usize) * 36 / 10 + 40).min(n - 80);
        let keep: String = leaf.chars().take(n - cut).collect();
        *leaf = format!("{}{CUT_MARK}", keep.trim_end());
    }
    // Many short pieces: the longest lists, halved.
    for _ in 0..32 {
        let s = v.to_string();
        if estimate(&s) <= tokens {
            return s;
        }
        let mut best = (0, Vec::new());
        longest(&v, &mut Vec::new(), &mut best, true);
        let Some(Value::Array(list)) = at(&mut v, &best.1) else { break };
        if list.len() <= 1 {
            break;
        }
        list.truncate(list.len() / 2);
    }
    let s = v.to_string();
    if estimate(&s) <= tokens {
        s
    } else {
        refusal()
    }
}

/// A step into a JSON value.
#[derive(Debug, Clone)]
enum Seg {
    Key(String),
    Index(usize),
}

/// The path to `v`'s longest text (`lists`: its longest list, by its
/// serialised length), Yap's own note left alone.
fn longest(v: &Value, path: &mut Vec<Seg>, best: &mut (usize, Vec<Seg>), lists: bool) {
    match v {
        Value::String(s) if !lists => {
            let n = s.chars().count();
            if n > best.0 {
                *best = (n, path.clone());
            }
        }
        Value::Array(a) => {
            if lists && a.len() > 1 {
                let n = v.to_string().len();
                if n > best.0 {
                    *best = (n, path.clone());
                }
            }
            for (i, x) in a.iter().enumerate() {
                path.push(Seg::Index(i));
                longest(x, path, best, lists);
                path.pop();
            }
        }
        Value::Object(o) => {
            for (k, x) in o {
                if path.is_empty() && k == "note" {
                    continue;
                }
                path.push(Seg::Key(k.clone()));
                longest(x, path, best, lists);
                path.pop();
            }
        }
        _ => {}
    }
}

fn at<'a>(v: &'a mut Value, path: &[Seg]) -> Option<&'a mut Value> {
    let mut cur = v;
    for seg in path {
        cur = match seg {
            Seg::Key(k) => cur.get_mut(k.as_str())?,
            Seg::Index(i) => cur.get_mut(*i)?,
        };
    }
    Some(cur)
}

/// The tokens `messages` (OpenAI messages) and the offered `tools` take,
/// estimated: what a tool step sends to `provider` (`here`: on this PC) —
/// the pictures it carries too, each by its size there ([`images_in`]: a
/// question's screenshots, earlier ones sent again, the pictures the model
/// looked at; until 1 Nov 2026 none counted, so a tool's result could be
/// fitted into room a picture already took). Pure.
pub fn request_tokens(messages: &[Value], tools: &Value, provider: &str, here: bool) -> u64 {
    messages.iter().map(|m| estimate(&message_text(m)) + images_in(m, provider, here) + MESSAGE_OVERHEAD).sum::<u64>()
        + if tools.is_null() { 0 } else { estimate(&loaded_tools(tools).to_string()) }
}

/// The tools a request loads into the model's context: all but the ones
/// deferred behind Claude's tool search (`defer_loading`: connectors' tools
/// past their budget, `chat/tools/connectors.rs`), which cost nothing until
/// found. Pure.
pub fn loaded_tools(tools: &Value) -> Value {
    match tools.as_array() {
        Some(all) if all.iter().any(|t| t["defer_loading"] == true) => Value::Array(all.iter().filter(|t| t["defer_loading"] != true).cloned().collect()),
        _ => tools.clone(),
    }
}

/// A PNG's data URL that's only its header (a picture's size, nothing
/// drawn): what [`part_size`] reads. Tests only.
#[cfg(test)]
pub fn png_url_for_test(w: u32, h: u32) -> String {
    use base64::Engine;
    let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    b.extend(w.to_be_bytes());
    b.extend(h.to_be_bytes());
    // Depth, colour type, compression, filter, interlace; the chunk's CRC.
    b.extend([8, 6, 0, 0, 0, 0, 0, 0, 0]);
    b.extend([0; 12]);
    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(&b))
}

/// What a tool says when the picture it would look at doesn't fit in what
/// the request has left (`agent.rs`: a picture is never cut).
pub const NO_ROOM_TO_LOOK: &str = "There's no room left in the model's context for another picture this turn. Show one by what it's about, or answer with what you have and say you couldn't look.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_result_is_trimmed_to_the_room_left() {
        let small = serde_json::json!({ "success": true, "data": { "text": "Short." } });
        assert_eq!(fit_result(&small, 1_000), small.to_string());
        // A long page: its text shortened and marked, the rest kept, a note
        // for the model.
        let page = serde_json::json!({ "success": true, "data": { "title": "Lisbon guide", "url": "https://travel.example/lisbon", "text": "Tram 28 runs through Alfama. ".repeat(800) } });
        let fitted = fit_result(&page, 1_000);
        assert!(estimate(&fitted) <= 1_000, "{}", estimate(&fitted));
        let v: Value = serde_json::from_str(&fitted).unwrap();
        assert_eq!(v["success"], true);
        assert_eq!(v["data"]["title"], "Lisbon guide");
        assert!(v["data"]["text"].as_str().unwrap().ends_with(CUT_MARK));
        assert_eq!(v["note"], CUT_NOTE);
        // Many short results: the list halved until it fits.
        let many = serde_json::json!({ "success": true, "data": (0..600).map(|i| serde_json::json!({ "id": i, "title": format!("Note {i}") })).collect::<Vec<_>>() });
        let fitted = fit_result(&many, 400);
        assert!(estimate(&fitted) <= 400);
        let v: Value = serde_json::from_str(&fitted).unwrap();
        assert!(!v["data"].as_array().unwrap().is_empty());
        // No room at all: the model is told so.
        let none: Value = serde_json::from_str(&fit_result(&page, 100)).unwrap();
        assert_eq!(none["success"], false);
        assert_eq!(none["error"], NO_ROOM);
    }

    #[test]
    fn about_four_characters_a_token_with_a_margin() {
        assert_eq!(estimate(""), 0);
        assert_eq!(estimate("a"), 1);
        // 3.6 characters a token: 3,600 ASCII characters are 1,000 tokens,
        // 10% over the plain four characters a token.
        assert_eq!(estimate(&"a".repeat(3_600)), 1_000);
        assert_eq!(estimate(&"a".repeat(4_000)), 1_112);
        // Every other character is one: accents, other alphabets, CJK.
        assert_eq!(estimate("café"), 2);
        assert_eq!(estimate("会議の予算"), 5);
    }

    #[test]
    fn the_budget_is_sized_to_the_model() {
        // An 8K model on this PC with Chat's tools (~3K of instructions and
        // schemas): what's left after the answer's and the tools' room.
        let small = budget(8_192, true, 3_000, Kind::Chat, true, None);
        assert_eq!(small.request, 8_192 - 1_024);
        assert_eq!(small.history, 8_192 - 1_024 - 3_000 - 896);
        // The same model without tools: 70% of the context at most.
        let plain = budget(8_192, true, 600, Kind::Chat, false, None);
        assert_eq!(plain.history, 8_192 * 70 / 100);
        // Qwen3.5-4B at 64K: about 45K for the history.
        let big = budget(65_536, true, 3_500, Kind::Chat, true, None);
        assert_eq!(big.history, 65_536 * 70 / 100);
        assert!(big.history > 40_000);
        // A 1M Claude: 70% of it.
        let claude = budget(1_000_000, true, 4_000, Kind::Chat, true, None);
        assert_eq!(claude.history, 700_000);
        // The Voice Assistant: half Chat's share, and 6K at most.
        assert_eq!(budget(8_192, true, 600, Kind::Assistant, false, None).history, 8_192 * 35 / 100);
        assert_eq!(budget(131_072, true, 3_000, Kind::Assistant, true, None).history, ASSISTANT_MOST);
        // …for its history: the question itself has Chat's room (`of_question`).
        assert_eq!(Kind::Assistant.of_question(), Kind::Chat);
        assert_eq!(Kind::Chat.of_question(), Kind::Chat);
        assert_eq!(Kind::Note.of_question(), Kind::Note);
        // Groq's free plan (8,000 tokens a minute): the whole request under
        // 7,200, whatever the 128K context.
        let groq = budget(131_072, true, 3_000, Kind::Chat, true, Some(7_200));
        assert_eq!(groq.request, 7_200);
        assert_eq!(groq.history, 7_200 - 3_000 - 900);
        // A prompt bigger than the room: nothing for the history (the
        // question alone is refused before it's sent).
        assert_eq!(budget(4_096, true, 5_000, Kind::Chat, true, None).history, 0);
    }

    #[test]
    fn three_screenshots_asked_out_loud_fit_claude_and_the_history_keeps_its_room() {
        // 6 Dec 2026: three full-HD screenshots asked about out loud were "too
        // long for Claude (200K context)": they were held to the Voice
        // Assistant's 6K, which is its history's.
        let shot = image_tokens_at("anthropic", false, 1_920, 1_080);
        let question = 3 * shot + 20;
        assert!(question > ASSISTANT_MOST, "{question}");
        let fixed = 12_000;
        // The question's room is Chat's, whoever asks: plenty at 200K.
        let asked = budget(200_000, true, fixed, Kind::Assistant.of_question(), true, None).history;
        assert!(question <= asked, "{question} of {asked}");
        assert_eq!(asked, budget(200_000, true, fixed, Kind::Chat, true, None).history);
        // The history beside it still gets the Voice Assistant's 6K…
        assert_eq!(history_room(200_000, true, fixed, Kind::Assistant, true, None, question), ASSISTANT_MOST);
        // …and so does a short question's (before, 6K less the question).
        assert_eq!(history_room(200_000, true, fixed, Kind::Assistant, true, None, 20), ASSISTANT_MOST);
        // Chat's and a note's: their budget less the question, as before.
        for kind in [Kind::Chat, Kind::Note] {
            let b = budget(200_000, true, fixed, kind, true, None).history;
            assert_eq!(history_room(200_000, true, fixed, kind, true, None, question), b - question);
        }
        // A small model: a big question leaves the history only what's left of the room.
        let small = budget(8_192, true, 3_000, Kind::Chat, true, None).history;
        assert_eq!(history_room(8_192, true, 3_000, Kind::Assistant, true, None, small - 100), 100);
        assert_eq!(history_room(8_192, true, 3_000, Kind::Assistant, true, None, small + 100), 0);
    }

    #[test]
    fn a_plans_tokens_a_minute_cap_the_request() {
        assert_eq!(rate_cap("groq"), Some(7_200), "the free plan until Groq says");
        assert_eq!(rate_cap("anthropic"), None);
        heard_rate_limit("openai", 200_000);
        assert_eq!(rate_cap("openai"), Some(180_000));
        heard_rate_limit("ondevice", 10);
        assert_eq!(rate_cap("ondevice"), None);
    }

    #[test]
    fn a_long_chat_stays_at_the_models_cheaper_rate() {
        // Claude Haiku 5.5: 1M of context, but a prompt over 100K tokens costs
        // five times as much. Its requests stay under 80K of Yap's estimate.
        assert_eq!(price_cap("anthropic", "claude-haiku-5-5"), Some(80_000));
        assert_eq!(request_cap("anthropic", "claude-haiku-5-5"), Some(80_000));
        let haiku = budget(1_000_000, true, 5_000, Kind::Chat, true, request_cap("anthropic", "claude-haiku-5-5"));
        assert_eq!(haiku.request, 80_000);
        assert_eq!(haiku.history, 80_000 - 5_000 - 10_000);
        // One price at any length: as before. Groq's plan still caps its own.
        assert_eq!(request_cap("anthropic", "claude-haiku-4-5"), None);
        assert_eq!(request_cap("groq", "openai/gpt-oss-20b"), Some(7_200));
        // Gemini 2.5 Pro: 200K → 160K.
        assert_eq!(price_cap("gemini", "gemini-2.5-pro"), Some(160_000));
    }

    #[test]
    fn every_message_goes_when_they_fit() {
        let costs = [100, 200, 300];
        assert_eq!(plan(&costs, None, 600, 6), Plan { start: 0, summary: false, left_out: 0, tokens: 600 });
        // A summary isn't used while everything fits in half the room (a
        // much bigger model now)…
        assert!(!plan(&costs, Some((2, 50)), 1_200, 6).summary);
        // …but once written it stays while the chat is that long: the
        // prompt keeps its start, and the ring its drop.
        assert_eq!(plan(&costs, Some((2, 50)), 600, 6), Plan { start: 2, summary: true, left_out: 0, tokens: 350 });
    }

    #[test]
    fn the_window_keeps_the_latest_that_fit_moving_in_steps() {
        // 20 messages of 100 tokens, room for 1,000: the last 10 would fit,
        // but the start moves 6 at a time: from 12.
        let costs = vec![100; 20];
        let p = plan(&costs, None, 1_000, 6);
        assert_eq!((p.start, p.summary, p.left_out, p.tokens), (12, false, 12, 800));
        // Two more messages: still from 12 (the prompt keeps its start).
        let costs = vec![100; 22];
        assert_eq!(plan(&costs, None, 1_000, 6).start, 12);
        // Two more: 24 messages, 1,200 from 12 — now from 18.
        let costs = vec![100; 24];
        assert_eq!(plan(&costs, None, 1_000, 6).start, 18);
        // One message bigger than the room: nothing fits.
        assert_eq!(plan(&[5_000], None, 1_000, 6), Plan { start: 1, summary: false, left_out: 1, tokens: 0 });
    }

    #[test]
    fn the_newest_messages_go_whenever_they_fit() {
        // 18 Nov 2026: three questions and answers of 300 tokens each, room
        // for 1,000 — the step of 6 landed on the end, and no history went
        // at all, though the last question and answer fit.
        let p = plan(&[300; 6], None, 1_000, 6);
        assert_eq!((p.start, p.left_out, p.tokens), (4, 4, 600));
        // …and past the end (10 messages: the last 4 don't fit, the last 2 do).
        let p = plan(&[300; 10], None, 1_000, 6);
        assert_eq!((p.start, p.tokens), (8, 600));
        // The Voice Assistant's step of 4, as a spoken follow-up asks.
        assert_eq!(plan(&[300; 8], None, 1_000, 4).start, 6);
        // Still on a question: two at a time from the last step tried (the
        // last question, one a newer question replaced, alone).
        assert_eq!(plan(&[100, 100, 100, 100, 100, 100, 100, 600, 350], None, 1_000, 6).start, 8);
        // Beside a summary: what fits after it…
        let p = plan(&[300; 10], Some((4, 200)), 1_000, 6);
        assert_eq!((p.start, p.summary, p.tokens), (8, true, 800));
        // …and with nothing after it fitting beside it, the latest that fit
        // without it (the follow-up's own question and answer).
        let p = plan(&[100, 100, 100, 100, 450, 450], Some((4, 200)), 1_000, 6);
        assert_eq!((p.start, p.summary, p.tokens), (4, false, 900));
    }

    #[test]
    fn the_summary_and_what_came_after_it() {
        let costs = vec![100; 20];
        // A summary of the first 12 (150 tokens), and the 8 after it.
        let p = plan(&costs, Some((12, 150)), 1_000, 6);
        assert_eq!((p.start, p.summary, p.left_out, p.tokens), (12, true, 0, 950));
        // More messages than the room after it: the summary, and the
        // latest that fit beside it (a step at a time from the summary).
        let costs = vec![100; 26];
        let p = plan(&costs, Some((12, 150)), 1_000, 6);
        assert_eq!((p.start, p.summary, p.left_out, p.tokens), (18, true, 6, 950));
        // A summary bigger than the room: the plain window.
        let p = plan(&costs, Some((12, 2_000)), 1_000, 6);
        assert!(!p.summary);
        // One that covers more messages than there are (an older Yap's
        // chats.json): not used.
        assert!(!plan(&[100; 10], Some((30, 10)), 500, 6).summary);
    }

    #[test]
    fn a_summary_is_due_once_the_history_fills_three_quarters_of_its_room() {
        let users: Vec<bool> = (0..30).map(|i| i % 2 == 0).collect();
        // 20 messages of 100 tokens in a room of 4,000: half full.
        assert_eq!(due(&[100; 20], &users, None, 4_000, None), None);
        // In a room of 2,500: 80% full — the older part, keeping ~40% of the
        // room (1,000 tokens: the last 10 messages) whole, from a question.
        assert_eq!(due(&[100; 20], &users, None, 2_500, None), Some(0..10));
        // With a summary of the first 10 (200 tokens) and 16 more messages.
        let costs = vec![100; 26];
        assert_eq!(due(&costs, &users, Some((10, 200)), 2_000, None), Some(10..18));
        // The model's context 75% used (a big system prompt): due, but only
        // when there's enough history to be worth it (tiny messages: no).
        assert_eq!(due(&[5; 8], &users, None, 2_000, Some(0.9)), None);
        assert_eq!(due(&[400; 8], &users, None, 5_000, None), None, "64% full: not yet");
        assert_eq!(due(&[400; 8], &users, None, 5_000, Some(0.9)), Some(0..4));
        // A history that already fits in the 40% kept whole: nothing to do.
        assert_eq!(due(&[400; 8], &users, None, 10_000, Some(0.9)), None);
        // The last turn always stays whole.
        let r = due(&[1_000; 4], &users, None, 1_000, None).unwrap();
        assert_eq!(r, 0..2);
        // Too short a chat: never.
        assert_eq!(due(&[5_000; 3], &users, None, 100, None), None);
    }

    #[test]
    fn every_providers_too_long_is_said_plainly() {
        use crate::ai::llm::{says_too_long, tokens_a_minute_refusal};
        // Each provider's real refusal (their documented shapes).
        let said = [
            // llama.cpp (the on-device model).
            (400, r#"{"error":{"code":400,"message":"the request exceeds the available context size, try increasing it","type":"exceed_context_size_error","n_prompt_tokens":9312,"n_ctx":8192}}"#),
            // OpenAI.
            (400, r#"{"error":{"message":"This model's maximum context length is 128000 tokens. However, your messages resulted in 131205 tokens. Please reduce the length of the messages.","type":"invalid_request_error","param":"messages","code":"context_length_exceeded"}}"#),
            // Anthropic.
            (400, r#"{"type":"error","error":{"type":"invalid_request_error","message":"prompt is too long: 210345 tokens > 200000 maximum"}}"#),
            (400, r#"{"type":"error","error":{"type":"invalid_request_error","message":"input length and `max_tokens` exceed context limit: 199000 + 8192 > 200000"}}"#),
            // Groq.
            (400, r#"{"error":{"message":"Please reduce the length of the messages or completion.","type":"invalid_request_error","param":"messages","code":"context_length_exceeded"}}"#),
            // Gemini (OpenAI-compatible endpoint).
            (400, r#"[{"error":{"code":400,"message":"The input token count (1150234) exceeds the maximum number of tokens allowed (1048576).","status":"INVALID_ARGUMENT"}}]"#),
            // OpenRouter.
            (400, r#"{"error":{"message":"This endpoint's maximum context length is 131072 tokens. However, you requested about 140210 tokens (139210 of text input, 1000 in the output). Please reduce the length of either one, or use the \"middle-out\" transform to compress your prompt automatically.","code":400}}"#),
            // LM Studio.
            (400, r#"{"error":"Trying to keep the first 9000 tokens when context the overflows. However, the model is loaded with context length of only 8192 tokens, which is not enough."}"#),
        ];
        for (status, body) in said {
            assert!(says_too_long(status, body), "{body}");
        }
        // Not about the context.
        assert!(!says_too_long(400, r#"{"error":{"message":"Invalid API key"}}"#));
        assert!(!says_too_long(200, "maximum context length"));
        assert!(!says_too_long(429, r#"{"error":{"message":"Rate limit reached for model in organization on tokens per minute (TPM): Limit 8000, Used 7000. Please try again in 9.5s."}}"#));
        // Groq: more than the plan sends in a minute, in one request.
        let tpm = r#"{"error":{"message":"Request too large for model `openai/gpt-oss-20b` in organization `org_example` service tier `on_demand` on tokens per minute (TPM): Limit 8000, Requested 9817, please reduce your message size and try again.","type":"tokens","code":"rate_limit_exceeded"}}"#;
        assert_eq!(tokens_a_minute_refusal(413, tpm), Some(8_000));
        assert_eq!(tokens_a_minute_refusal(400, r#"{"error":"bad"}"#), None);
        // Said plainly: never the raw JSON.
        let err = format!("{} (HTTP 400)", crate::ai::llm::CONTEXT_EXCEEDED);
        assert_eq!(plain_error(err, "Qwen3.5 4B", 65_536, "ondevice"), "That's too long for Qwen3.5 4B (64K context).");
        let err = format!("{}8000", crate::ai::llm::TOO_MUCH_A_MINUTE);
        assert_eq!(plain_error(err, "GPT-OSS 20B", 131_072, "groq"), "That's too long for GPT-OSS 20B on your Groq plan (8,000 tokens a minute).");
        assert_eq!(plain_error("HTTP 401: nope".into(), "x", 1, "groq"), "HTTP 401: nope");
        // A body that stopped coming, said plainly (31 Oct's Voice Assistant
        // answer showed the HTTP library's words).
        assert_eq!(
            plain_error("request failed: error decoding response body".into(), "Claude Haiku 5.5", 200_000, "anthropic"),
            crate::ai::llm::CUT_OFF
        );
        // A chat format that refused the conversation (Gemma 2, llama.cpp).
        let refused = r#"HTTP 400: {"error":{"code":400,"message":"Unable to generate parser for this template. Automatic parser generation failed: \n------------\nWhile executing CallExpression at line 1, column 226 in source:\n...op.index0 % 2 == 0) %}{{ raise_exception('Conversation roles must alternate user/assistant/user/assistant/...') }}"}}"#;
        assert_eq!(
            plain_error(refused.into(), "Gemma 2 9B IT", 8_192, "ondevice"),
            "Gemma 2 9B IT couldn't read this conversation: its chat format is strict. Start a new chat, or pick another model."
        );
        assert_eq!(thousands(1_234_567), "1,234,567");
        assert_eq!(thousands(800), "800");
    }

    #[test]
    fn contexts_and_models_are_named_as_the_pages_name_them() {
        assert_eq!(context_label(8_192), "8K");
        assert_eq!(context_label(65_536), "64K");
        assert_eq!(context_label(131_072), "128K");
        assert_eq!(context_label(128_000), "128K");
        assert_eq!(context_label(200_000), "200K");
        assert_eq!(context_label(1_048_576), "1M");
        assert_eq!(context_label(1_000_000), "1M");
        assert_eq!(too_long("Qwen3.5 4B", 65_536), "That's too long for Qwen3.5 4B (64K context).");
        assert!(too_long("x", 1).starts_with(TOO_LONG));
        assert_eq!(model_label("groq", "openai/gpt-oss-20b", ""), "GPT-OSS 20B");
        assert_eq!(model_label("ondevice", "Qwen_Qwen3.5-4B-Q4_K_M", "Qwen3.5 4B"), "Qwen3.5 4B");
        assert_eq!(default_context("groq"), 131_072);
        assert_eq!(default_context("custom"), 8_192);
    }

    #[test]
    fn a_message_is_counted_as_sent() {
        let call = serde_json::json!({ "role": "assistant", "content": null, "tool_calls": [{ "function": { "name": "web_search", "arguments": "{\"query\":\"lisbon\"}" } }] });
        assert_eq!(message_text(&call), " web_search {\"query\":\"lisbon\"}");
        let parts = serde_json::json!({ "role": "user", "content": [{ "type": "text", "text": "What's this?" }, { "type": "image_url" }] });
        assert_eq!(message_text(&parts), "What's this?");
    }

    #[tokio::test]
    async fn a_server_on_this_pc_that_is_off_is_found_out_fast_and_left_alone() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let root = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        assert!(there(&root).await, "a server listening is there");
        drop(listener);
        // Off: found out in a connection's short wait, not Windows' ~2 s
        // retries of a refused one, and left alone after.
        let started = std::time::Instant::now();
        assert!(!there(&root).await);
        assert!(started.elapsed() < Duration::from_millis(1_500), "{:?}", started.elapsed());
        assert!(is_down(&root));
        let again = std::time::Instant::now();
        assert!(!there(&root).await);
        assert!(again.elapsed() < Duration::from_millis(50));
        // Only this PC is probed: an address elsewhere (TEST-NET-1) is never
        // connected to here, unrecorded; the request itself goes with a receipt.
        let elsewhere = "http://192.0.2.1:9";
        assert!(there(elsewhere).await);
        assert!(!is_down(elsewhere));
    }

    #[tokio::test]
    async fn screenshots_cost_the_newest_three_whole() {
        let img = || crate::chat::chats::ChatImage { id: "img_0".into(), w: 10, h: 10, ..Default::default() };
        let m = |images: usize| ChatMessage { role: "user".into(), text: "hi".into(), images: (0..images).map(|_| img()).collect(), ..Default::default() };
        let costs = message_costs(&Counter::estimate_only(), &[m(2), m(0), m(2)], false).await;
        let base = estimate("hi") + MESSAGE_OVERHEAD;
        assert_eq!(costs, vec![base + 85 + 20, base, base + 2 * 85]);
    }

    #[test]
    fn a_picture_costs_by_its_size() {
        // Anthropic's rule within Claude's older limits (1,568 pixels, 1.15
        // MP): a tiny snip the least; a snip of an error message; a full-HD
        // screenshot brought within the long edge and the megapixels; a 4K
        // one costs no more than that.
        let older = |w: u32, h: u32| per_750(f64::from(w), f64::from(h), 1_568.0, 1_150_000.0);
        assert_eq!(older(64, 48), 85);
        assert_eq!(older(400, 200), 107);
        let hd = older(1_920, 1_080);
        assert!((1_500..=1_540).contains(&hd), "{hd}");
        assert_eq!(older(3_840, 2_160), hd);
        assert!(older(1_080, 1_920) <= 1_540);
    }

    #[test]
    fn a_picture_costs_what_its_provider_counts() {
        // Claude's high-resolution models: a full-HD screenshot whole (the
        // older rule brought it down to 1.15 MP, ~1,530), a 4K one within
        // its 2,576-pixel copy and 3.75 MP.
        assert_eq!(image_tokens_at("anthropic", false, 1_920, 1_080), 2_765);
        assert!(per_750(1_920.0, 1_080.0, 1_568.0, 1_150_000.0) < 1_540);
        let uhd = image_tokens_at("anthropic", false, 3_840, 2_160);
        assert!((4_700..=5_000).contains(&uhd), "{uhd}");
        // OpenAI: its tiles or its patches, whichever is more.
        assert_eq!(image_tokens_at("openai", false, 1_920, 1_080), 1_536);
        assert_eq!(image_tokens_at("openai", false, 400, 200), 255);
        // Gemini: Gemini 2's tiles, at least Gemini 3's 1,120; its 3,072-pixel
        // copy of a 4K screenshot in 12 tiles.
        assert_eq!(image_tokens_at("gemini", false, 1_920, 1_080), 1_548);
        assert_eq!(image_tokens_at("gemini", false, 400, 200), 1_120);
        assert_eq!(image_tokens_at("gemini", false, 3_840, 2_160), 12 * 258);
        // Groq's Qwen: a token a 32-pixel square.
        assert_eq!(image_tokens_at("groq", false, 1_920, 1_080), 60 * 34 + 2);
        assert_eq!(image_tokens_at("groq", false, 400, 200), 13 * 7 + 2);
        // A model on this PC: its 1,024-pixel copy.
        assert_eq!(image_tokens_at("ondevice", true, 1_920, 1_080), 787);
        assert_eq!(image_tokens_at("custom", true, 400, 200), 107);
        // OpenRouter, a server elsewhere: Claude's rule, on a 2,048 copy.
        assert_eq!(image_tokens_at("openrouter", false, 1_920, 1_080), 2_765);
        assert_eq!(image_tokens_at("custom", false, 4_096, 2_304), image_tokens_at("anthropic", false, 2_048, 1_152));
        // A tiny snip anywhere: the least.
        assert_eq!(image_tokens_at("anthropic", false, 64, 48), 85);
        // No size known: as a full-HD screenshot there, at least 1,000.
        assert_eq!(image_tokens_at("anthropic", false, 0, 0), 2_765);
        assert_eq!(image_tokens_at("ondevice", true, 0, 0), IMAGE_TOKENS);
    }

    #[test]
    fn a_requests_pictures_count_by_their_size_where_they_go() {
        let text = |t: &str| serde_json::json!({ "type": "text", "text": t });
        let question = serde_json::json!({ "role": "user", "content": [
            crate::snip::turn::part(&png_url_for_test(1_920, 1_080), "anthropic"),
            text("What's wrong here?"),
        ] });
        let plain = serde_json::json!({ "role": "user", "content": "What's wrong here?" });
        let picture = request_tokens(std::slice::from_ref(&question), &Value::Null, "anthropic", false)
            - request_tokens(std::slice::from_ref(&plain), &Value::Null, "anthropic", false);
        assert_eq!(picture, 2_765);
        // The same copy to Groq's Qwen, and on this PC (a 1,024 copy).
        assert_eq!(images_in(&question, "groq", false), 60 * 34 + 2);
        assert_eq!(images_in(&question, "ondevice", true), 787);
        // A picture Yap made, read from its own header.
        let rgba = vec![200u8; 64 * 48 * 4];
        let png = crate::snip::images::encode_png(&rgba, 64, 48, true).unwrap();
        use base64::Engine;
        let url = format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(&png));
        assert_eq!(part_size(&crate::snip::turn::part(&url, "openai")), Some((64, 48)));
        // One whose size can't be read: a full-HD screenshot there.
        let elsewhere = crate::snip::turn::part("https://pictures.example.com/map.jpg", "anthropic");
        assert_eq!(part_tokens(&elsewhere, "anthropic", false), 2_765);
        // A message without pictures: nothing.
        assert_eq!(images_in(&plain, "anthropic", false), 0);
    }

    #[tokio::test]
    async fn earlier_screenshots_cost_their_size_where_they_go() {
        let hd = || crate::chat::chats::ChatImage { id: "img_0".into(), w: 1_920, h: 1_080, ..Default::default() };
        let m = |images: usize| ChatMessage { role: "user".into(), text: "hi".into(), images: (0..images).map(|_| hd()).collect(), ..Default::default() };
        let base = estimate("hi") + MESSAGE_OVERHEAD;
        // To Claude: the newest three whole, by Claude's count.
        let costs = message_costs(&Counter::estimate_for("anthropic", false), &[m(2), m(2)], false).await;
        assert_eq!(costs, vec![base + 2_765 + 20, base + 2 * 2_765]);
        // To a model on this PC none goes again (`snip::turn::history_budget`):
        // each a line.
        let costs = message_costs(&Counter::estimate_for("ondevice", true), &[m(2), m(2)], false).await;
        assert_eq!(costs, vec![base + 40, base + 40]);
        assert_eq!(Counter::estimate_for("groq", false).picture(1_920, 1_080), 60 * 34 + 2);
    }

    #[test]
    fn too_much_for_a_plan_says_the_plan() {
        assert_eq!(
            too_much_a_minute("Qwen3.8 27B", "groq", 8_000),
            "That's too long for Qwen3.8 27B on your Groq plan (8,000 tokens a minute)."
        );
        assert_eq!(
            plain_error(format!("{}8000", crate::ai::llm::TOO_MUCH_A_MINUTE), "GPT-OSS 20B", 131_072, "groq"),
            "That's too long for GPT-OSS 20B on your Groq plan (8,000 tokens a minute)."
        );
        assert_eq!(rate_limit("groq"), Some(GROQ_FREE_TPM));
        assert_eq!(rate_cap("groq"), Some(GROQ_FREE_TPM * 9 / 10));
    }
}
