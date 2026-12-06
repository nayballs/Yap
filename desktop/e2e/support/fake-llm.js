// A stand-in for an OpenAI-compatible chat server (Groq, OpenAI, a local
// llamafile…): deterministic replies, and a record of every request so a
// spec can check what Yap sent. Point a test instance's Note Formatting
// scope at `base` (see meetings.spec.js).
//
// It knows Yap's meeting calls by their system prompts (desktop/src-tauri/src/ai/llm.rs):
// a rolling DIGEST of one part of a meeting, the final ACTION PLAN, and the
// meeting notepad's helpers: the meeting TITLE, "What did I miss?" (CATCH UP),
// a follow-up question (MEETING ASK), who a voice is (SPEAKER NAME), and the one-tap chips (QUESTIONS to ask,
// the FOLLOW-UP email — in markdown, with a preamble, for Yap to clean up —
// and BLIND SPOTS, "Gaps and risks"). Replies are built from the trigger
// phrases the specs put in their synthetic meetings — and, to prove Yap's
// checks (meetings/summary.rs), the digests slip in a task for someone nobody
// mentioned ("Zed", due "Tuesday"), and the action plan invents an owner
// ("Mallory") and drops one real task. A spec can make the next calls of a
// kind fail (`failNext`) or answer slowly (`delay`), to see Yap's progress
// and error states. For the AI Chat's tool loop (desktop/src-tauri/src/chat/tools.rs) a
// spec scripts the model call by call (`scriptChat`): each chat call that
// offers tools takes the next step, a tool call or an answer, and the
// request record keeps the messages (the tool results Yap sent back). A
// step with a `gate` (a promise) waits for it before it answers: the spec
// acts mid-turn (chat-documents.spec.js edits a document Chat is writing).
//
// It also answers the providers' own web searches (desktop/src-tauri/src/web/
// native.rs), the sub-call Yap makes for a `web_search` with "The AI's own
// search" on: Groq's chat completions with `tools: [{type:
// "browser_search"}]` (kind "groqSearch": gpt-oss's answer with its
// `executed_tools` and a 【1†L4-L5】 citation) and Gemini's native
// `…/models/<model>:generateContent` with `google_search` (kind
// "geminiSearch": grounding chunks with Google's redirect links). Both find
// Gale in Baldur's Gate 3. `failNext("groqSearch", 1, 429)` answers the
// next one with an HTTP error, to see Yap fall back to its own search.
//
// **Streaming** (desktop/src-tauri/src/chat/stream.rs): a request with `stream: true`
// gets server-sent events, as llama.cpp and the cloud providers send them —
// the content in pieces of a few words, each tool call as a header (index,
// id, name) then its arguments in fragments, a finish reason, the usage and
// "[DONE]". A scripted step's `stream` (or `streamPace(kind, …)` for a kind)
// paces it: `gapMs` between chunks, `chunks` (the content's own pieces),
// `failAfter: n` (an error event after n chunks, then the end: a provider
// failing mid-stream), `hangAfter: n` (nothing more after n chunks until
// Yap closes the connection: a stop), `dropAfter: n` (the connection
// dropped after n chunks: a stream cut off). The request record keeps
// `stream`, `streamOptions`, `aborted` when Yap hung up mid-stream and
// `dropped`.
// `setStreaming(false)` answers whole even when asked to stream (a server
// that ignores `stream`).
//
// **Token counts** (the AI usage tracker, desktop/src-tauri/src/ai/usage.rs):
// `usage(kind, { usage, timings })` makes a kind's answers carry OpenAI's
// `usage` and llama.cpp's `timings`, whole (in the body) or streamed (the
// timings on the finish chunk, the usage chunk after it); a scripted step's
// `counts` wins. Without it: `usage: {total_tokens: 0}` whole, 10 + 10
// streamed, as before.
//
// It also lists models (desktop/src-tauri/src/ai/model_catalog.rs): `GET <base>/models`
// as a self-hosted OpenAI-compatible server (`serverModels`), and — through
// `modelsStandin`, the debug-only YAP_MODELS_STANDIN — each cloud provider's
// own list in that provider's shape (`listModels(provider, models)`: Groq's,
// OpenAI's, OpenRouter's `{data}`, Anthropic's paged `{data, has_more}`,
// Gemini's `{models}`). `failModels(provider, n)` answers the next `n` lists
// with HTTP 500; `modelRequests` keeps `{ provider, host, path, url,
// headers }` for every list asked for. `serveOllama({ loaded, show })` makes
// the server answer Ollama's own `GET /api/ps` (`loaded`: model → the
// context it's loaded with) and `POST /api/show` (`show`: model → `{ max,
// numCtx }`), which Yap reads for the context a self-hosted model runs
// with; `serveOllama(null)` stops.
import crypto from 'node:crypto';
import http from 'node:http';

export const GALE_URL = 'https://bg3.wiki/wiki/Gale';
export const GUIDE_URL = 'https://guides.example/bg3-gale';
export const GROUNDING_REDIRECT = 'https://vertexaisearch.cloud.google.com/grounding-api-redirect/';

/** Groq's gpt-oss answer with browser_search (the shape the eval spike recorded). */
function groqSearchReply(query) {
  const found = /gale|baldur|bg3/i.test(query);
  return {
    role: 'assistant',
    content: found
      ? 'Gale is stuck in a rune circle on the beach west of the Nautiloid crash site.【1†L4-L5】'
      : 'I found nothing about that.',
    reasoning: 'Search, open the wiki, answer.',
    executed_tools: found
      ? [
          {
            index: 0,
            name: 'browser.search',
            type: 'browser_search',
            arguments: JSON.stringify({ query, topn: 5 }),
            output: `L0: \nL1: URL: https://exa.ai/search?q=${encodeURIComponent(query)}\nL2: # Search Results\nL4: * 【0†Gale - bg3.wiki†bg3.wiki】\nL5: * 【1†Where to find Gale in BG3†guides.example】`,
            search_results: {
              results: [
                { title: 'Gale - bg3.wiki', url: GALE_URL, content: '', score: 0 },
                { title: 'Where to find Gale in BG3', url: GUIDE_URL, content: '', score: 0 },
              ],
            },
          },
          {
            index: 1,
            name: 'browser.open',
            type: 'browser_search',
            arguments: '{"cursor": 0, "id": 0}',
            output: '',
            search_results: {
              results: [
                {
                  title: 'bg3.wiki - viewing lines [0 - 6] of 6',
                  url: GALE_URL,
                  content: `L0: \nL1: URL: ${GALE_URL}\nL2: Gale - bg3.wiki\nL3: \nL4: Gale is found on the beach west of the Nautiloid crash site,\nL5: stuck in a rune circle. Pull him out to recruit him.\nL6: Gale can be romanced.`,
                  score: 0,
                },
              ],
            },
          },
        ]
      : [],
  };
}

/** Gemini's generateContent answer grounded with Google Search. */
function geminiSearchReply(query) {
  if (!/gale|baldur|bg3/i.test(query)) {
    return { candidates: [{ content: { role: 'model', parts: [{ text: 'Nothing found.' }] }, finishReason: 'STOP' }] };
  }
  const text = 'Gale is stuck in a rune circle on the beach west of the Nautiloid crash site. Pull him out to recruit him.';
  const first = 'Gale is stuck in a rune circle on the beach west of the Nautiloid crash site.';
  return {
    candidates: [
      {
        content: { role: 'model', parts: [{ text }] },
        finishReason: 'STOP',
        groundingMetadata: {
          webSearchQueries: [query],
          searchEntryPoint: { renderedContent: '<div class="container">Google</div>' },
          groundingChunks: [
            { web: { uri: `${GROUNDING_REDIRECT}gale-1`, title: 'bg3.wiki' } },
            { web: { uri: `${GROUNDING_REDIRECT}gale-2`, title: 'guides.example' } },
          ],
          groundingSupports: [
            { segment: { startIndex: 0, endIndex: Buffer.byteLength(first), text: first }, groundingChunkIndices: [0] },
            {
              segment: { startIndex: Buffer.byteLength(first) + 1, endIndex: Buffer.byteLength(text), text: 'Pull him out to recruit him.' },
              groundingChunkIndices: [0, 1],
            },
          ],
        },
      },
    ],
    usageMetadata: { promptTokenCount: 30, candidatesTokenCount: 25, totalTokenCount: 55 },
  };
}

/** A stand-in address's host → the provider it stands in for. */
const LIST_HOSTS = {
  'api.groq.com': 'groq',
  'api.openai.com': 'openai',
  'api.anthropic.com': 'anthropic',
  'generativelanguage.googleapis.com': 'gemini',
  'openrouter.ai': 'openrouter',
};

/** A provider's list, in its own shape. */
function listBody(provider, models) {
  if (provider === 'gemini') return { models };
  if (provider === 'anthropic') return { data: models, has_more: false, first_id: models[0]?.id ?? null, last_id: models.at(-1)?.id ?? null };
  if (provider === 'openrouter') return { data: models, links: { next: null } };
  return { object: 'list', data: models };
}

/** Yap's own token estimate (meetings::summary::estimate_tokens). */
/**
 * Anthropic's Messages API request (desktop/src-tauri/src/ai/llm/anthropic.rs, a
 * strong Claude's Chat steps) as the OpenAI-shaped messages the rest of
 * the fake reads: the system prompt, user text, tool results as `tool`
 * messages, Claude's tool calls as `tool_calls`.
 */
function fromMessagesApi(body) {
  const system = Array.isArray(body.system) ? body.system.map((b) => b.text ?? '').join('\n\n') : body.system ?? '';
  const out = [{ role: 'system', content: system }];
  for (const m of body.messages ?? []) {
    const blocks = typeof m.content === 'string' ? [{ type: 'text', text: m.content }] : m.content ?? [];
    if (m.role === 'user') {
      const texts = [];
      for (const b of blocks) {
        if (b.type === 'tool_result') {
          const content = typeof b.content === 'string' ? b.content : (b.content ?? []).map((c) => c.text ?? '').join('');
          out.push({ role: 'tool', tool_call_id: b.tool_use_id, content });
        } else if (b.type === 'text') texts.push(b.text);
      }
      if (texts.length) out.push({ role: 'user', content: texts.join('\n') });
    } else {
      const text = blocks.filter((b) => b.type === 'text').map((b) => b.text).join('');
      const calls = blocks
        .filter((b) => b.type === 'tool_use')
        .map((b) => ({ id: b.id, type: 'function', function: { name: b.name, arguments: JSON.stringify(b.input ?? {}) } }));
      out.push({ role: 'assistant', content: text || null, ...(calls.length ? { tool_calls: calls } : {}) });
    }
  }
  return out;
}

const isThinking = (b) => b?.type === 'thinking' || b?.type === 'redacted_thinking';

/**
 * **What one of Claude's thinking blocks is tied to** (Anthropic's
 * "preserved thinking", which Claude Fable 5.2 checks on every account):
 * the system prompt, the tools as a set sorted by name, every message
 * before the block (`before`) and the blocks before it in its own answer
 * (`ahead`) — the earlier thinking blocks and the cache markers left out,
 * as the API leaves them. A short hash of those. Each block also records
 * the thinking block before it ([`linkOf`]): the oldest ones may be left
 * out later, in a row from the first, but never one from the middle, nor
 * one put back in front.
 */
function thinkingKey(body, before, ahead) {
  const system = Array.isArray(body.system) ? body.system.map((b) => b.text ?? '').join('\n\n') : body.system ?? '';
  const tools = [...(body.tools ?? [])].sort((a, b) => String(a.name).localeCompare(String(b.name)));
  const said = (m) => ({ role: m.role, content: Array.isArray(m.content) ? m.content.filter((b) => !isThinking(b)) : m.content });
  const prefix = { system, tools, messages: [...before.map(said), { role: 'assistant', content: ahead.filter((b) => !isThinking(b)) }] };
  const plain = JSON.stringify(prefix, (k, v) => (k === 'cache_control' ? undefined : v));
  return crypto.createHash('sha256').update(plain).digest('hex').slice(0, 16);
}

const SIGNED = 'fake-signature:';
/** A thinking block as the next one records it ("0": none before). */
const linkOf = (block) => (block ? crypto.createHash('sha256').update(String(block.signature ?? '')).digest('hex').slice(0, 8) : '0');

/** The last thinking block before block `j` of message `i` (null: none). */
function thinkingBefore(messages, i, j) {
  let last = null;
  for (const [mi, m] of messages.entries()) {
    if (mi > i) break;
    if (m.role !== 'assistant' || !Array.isArray(m.content)) continue;
    for (const [bi, b] of m.content.entries()) {
      if (mi === i && bi >= j) break;
      if (isThinking(b)) last = b;
    }
  }
  return last;
}

/** A thinking block's signature for the request `body` it answers. */
function signThinking(body) {
  const messages = body.messages ?? [];
  return `${SIGNED}${thinkingKey(body, messages, [])}:${linkOf(thinkingBefore(messages, messages.length, 0))}`;
}

/**
 * The first thinking block in `body`'s messages that no longer fits where
 * it's sent back ("messages.3.content.0"), or null: the system prompt, the
 * tools or an earlier message changed since Claude thought it, or the
 * thinking block before it isn't the one it followed.
 */
function unboundThinking(body) {
  const messages = body.messages ?? [];
  for (const [i, m] of messages.entries()) {
    if (m.role !== 'assistant' || !Array.isArray(m.content)) continue;
    for (const [j, b] of m.content.entries()) {
      if (b.type !== 'thinking' || !String(b.signature ?? '').startsWith(SIGNED)) continue;
      const [key, link] = b.signature.slice(SIGNED.length).split(':');
      const before = thinkingBefore(messages, i, j);
      const fits = key === thinkingKey(body, messages.slice(0, i), m.content.slice(0, j)) && (!before || linkOf(before) === link);
      if (!fits) return `messages.${i}.content.${j}`;
    }
  }
  return null;
}

/**
 * A scripted step as Claude's content blocks: its thinking (`reasoning`),
 * its own searches and page reads (`server`: `{ search, results: [{url,
 * title}] }`, `{ fetch, title }`, `{ fetch, error }`, or a search's
 * `error`), its answer (`content`, citing `cite: [{url, title}]`) and its
 * tool calls (`tools`) — in the shapes Anthropic's docs give. Its thinking
 * is signed for the request it answers (`record.body`: [`thinkingKey`]).
 */
function messagesBlocks(step, record) {
  const blocks = [];
  let n = 0;
  if (step.reasoning) {
    const signature = record?.body ? signThinking(record.body) : 'fake-signature';
    blocks.push({ type: 'thinking', thinking: step.reasoning, signature });
  }
  if (step.before) blocks.push({ type: 'text', text: step.before });
  for (const s of step.server ?? []) {
    const id = `srvtoolu_fake_${++n}`;
    if (s.search != null) {
      blocks.push({ type: 'server_tool_use', id, name: 'web_search', input: { query: s.search } });
      blocks.push({
        type: 'web_search_tool_result',
        tool_use_id: id,
        content: s.error
          ? { type: 'web_search_tool_result_error', error_code: s.error }
          : (s.results ?? []).map((r) => ({ type: 'web_search_result', url: r.url, title: r.title, encrypted_content: 'ZmFrZQ==', page_age: null })),
      });
    } else if (s.fetch) {
      blocks.push({ type: 'server_tool_use', id, name: 'web_fetch', input: { url: s.fetch } });
      blocks.push({
        type: 'web_fetch_tool_result',
        tool_use_id: id,
        content: s.error
          ? { type: 'web_fetch_tool_result_error', error_code: s.error }
          : {
              type: 'web_fetch_result',
              url: s.fetch,
              content: { type: 'document', title: s.title ?? '', source: { type: 'text', media_type: 'text/plain', data: s.text ?? '' } },
              retrieved_at: '2026-10-31T10:00:00Z',
            },
      });
    }
  }
  if (step.content != null) {
    const block = { type: 'text', text: step.content };
    if (step.cite) block.citations = step.cite.map((c) => ({ type: 'web_search_result_location', url: c.url, title: c.title, cited_text: c.text ?? '' }));
    blocks.push(block);
  }
  for (const { name, args, toolset } of step.tools ?? []) {
    // (`toolset`: a member of the API's computer toolset, called by its name with `toolset_name`.)
    blocks.push({ type: 'tool_use', id: `toolu_fake_${++callSeq}`, name, input: typeof args === 'function' ? args(record) : args, ...(toolset ? { toolset_name: 'computer' } : {}) });
  }
  return blocks;
}
let callSeq = 0;

/** Claude's answer streamed as the Messages API's server-sent events. */
async function streamMessages(res, model, blocks, stopReason, gapMs = 0, stopDetails = null) {
  res.writeHead(200, { 'content-type': 'text/event-stream' });
  const send = (type, data) => res.write(`event: ${type}\ndata: ${JSON.stringify({ type, ...data })}\n\n`);
  const pause = () => (gapMs > 0 ? new Promise((r) => setTimeout(r, gapMs)) : Promise.resolve());
  send('message_start', { message: { id: 'msg_fake', type: 'message', role: 'assistant', model, content: [], usage: { input_tokens: 1000, output_tokens: 1 } } });
  for (const [index, b] of blocks.entries()) {
    if (b.type === 'text') {
      send('content_block_start', { index, content_block: { type: 'text', text: '' } });
      for (const p of pieces(b.text)) {
        send('content_block_delta', { index, delta: { type: 'text_delta', text: p } });
        await pause();
      }
      for (const c of b.citations ?? []) send('content_block_delta', { index, delta: { type: 'citations_delta', citation: c } });
    } else if (b.type === 'thinking') {
      send('content_block_start', { index, content_block: { type: 'thinking', thinking: '' } });
      send('content_block_delta', { index, delta: { type: 'thinking_delta', thinking: b.thinking } });
      send('content_block_delta', { index, delta: { type: 'signature_delta', signature: b.signature } });
    } else if (b.type === 'tool_use' || b.type === 'server_tool_use') {
      send('content_block_start', { index, content_block: { ...b, input: {} } });
      send('content_block_delta', { index, delta: { type: 'input_json_delta', partial_json: JSON.stringify(b.input) } });
    } else {
      send('content_block_start', { index, content_block: b });
    }
    send('content_block_stop', { index });
    await pause();
  }
  send('message_delta', { delta: { stop_reason: stopReason, ...(stopDetails ? { stop_details: stopDetails } : {}) }, usage: { output_tokens: 120 } });
  send('message_stop', {});
  res.end();
}

export function estimateTokens(text) {
  let ascii = 0;
  let other = 0;
  for (const ch of text) {
    if (ch.charCodeAt(0) < 128) ascii += 1;
    else other += 1;
  }
  return Math.ceil((ascii * 2) / 7) + other;
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** Text in pieces of a couple of words, spaces kept (as a model streams). */
export function pieces(text) {
  const words = String(text ?? '').match(/\S+\s*|\s+/g) ?? [];
  const out = [];
  for (let i = 0; i < words.length; i += 2) out.push(words.slice(i, i + 2).join(''));
  return out;
}

/**
 * `message` as server-sent events (OpenAI's chat.completion.chunk, as
 * llama.cpp streams it), paced by `pace` ({ gapMs, chunks, failAfter,
 * hangAfter }); `record.aborted` when the client hangs up mid-stream.
 */
async function streamOut(res, record, model, message, finish, pace = {}, counts = null) {
  res.writeHead(200, { 'content-type': 'text/event-stream', 'cache-control': 'no-cache' });
  let gone = false;
  res.on('close', () => {
    if (!res.writableEnded) {
      gone = true;
      record.aborted = true;
    }
  });
  const chunk = (delta, finishReason = null) =>
    `data: ${JSON.stringify({ id: 'fake-stream', object: 'chat.completion.chunk', model, choices: [{ index: 0, delta, finish_reason: finishReason }] })}\n\n`;
  const out = [chunk({ role: 'assistant', content: '' })];
  // Its thinking first, apart from the answer (llama.cpp's `reasoning_content`).
  for (const part of pieces(message.reasoning_content ?? '')) out.push(chunk({ reasoning_content: part }));
  for (const part of pace.chunks ?? pieces(message.content ?? '')) out.push(chunk({ content: part }));
  (message.tool_calls ?? []).forEach((call, index) => {
    out.push(chunk({ tool_calls: [{ index, id: call.id, type: 'function', function: { name: call.function.name, arguments: '' } }] }));
    const args = call.function.arguments ?? '';
    const third = Math.max(1, Math.ceil(args.length / 3));
    for (let i = 0; i < args.length; i += third) out.push(chunk({ tool_calls: [{ index, function: { arguments: args.slice(i, i + third) } }] }));
  });
  // The finish chunk carries llama.cpp's `timings` when a spec gave some
  // (`usage(kind, { timings })`), then the usage chunk.
  out.push(
    counts?.timings
      ? `data: ${JSON.stringify({ id: 'fake-stream', object: 'chat.completion.chunk', model, choices: [{ index: 0, delta: {}, finish_reason: finish }], timings: counts.timings })}\n\n`
      : chunk({}, finish)
  );
  out.push(`data: ${JSON.stringify({ choices: [], usage: counts?.usage ?? { prompt_tokens: 10, completion_tokens: 10, total_tokens: 20 } })}\n\n`);
  out.push('data: [DONE]\n\n');
  for (let i = 0; i < out.length; i++) {
    if (gone) return;
    if (pace.failAfter != null && i === pace.failAfter) {
      res.write(`data: ${JSON.stringify({ error: { code: 502, message: 'fake provider error mid-stream' } })}\n\n`);
      res.end();
      return;
    }
    if (pace.hangAfter != null && i === pace.hangAfter) {
      record.hung = true;
      return; // open until the client goes
    }
    if (pace.dropAfter != null && i === pace.dropAfter) {
      record.dropped = true;
      // What was written goes out first; then the connection is gone
      // mid-body, and Yap's read of it fails.
      await sleep(100);
      res.destroy();
      return;
    }
    res.write(out[i]);
    if (pace.gapMs) await sleep(pace.gapMs);
  }
  res.end();
  record.ended = true;
}

const DIGEST = 'You are a meeting note-taker';
const ACTION_PLAN = 'You are a meeting assistant';
const TITLE = 'You name meetings';
const CATCH_UP = 'You help someone catch up on a meeting';
const MEETING_ASK = 'You answer questions about a meeting';
const QUESTIONS = 'You suggest questions for someone';
const FOLLOW_UP = 'You write the follow-up email';
const BLIND_SPOTS = 'You review a meeting for what it left open';
// A dictation's AI cleanup (ai/llm.rs BASE_PROMPT).
const CLEANUP = 'You are a dictation cleanup engine';
// The rewrite shortcut and Commands (ai/llm.rs EDIT_BASE_PROMPT): the text to
// change, if any, in the system prompt, the spoken instruction as the user's
// turn. "OK" unless a spec scripts it (`reply('rewrite', fn)`; `rewriteText`
// gives the text it was asked to change).
const REWRITE = 'You are a writing assistant';
// A saved transform (ai/llm.rs TRANSFORM_BASE_PROMPT, dictation/transforms.rs): the
// instruction and the text (between <text> tags) as the user's turn. "OK"
// unless a spec scripts it (`reply('transform', fn)`; `transformText` and
// `transformInstruction` read the request).
const TRANSFORM = 'You transform text';
// Memory's passes (memory/prompt.rs): learning from a chat or a meeting,
// "Tell Yap what to change", an import. Answered `{"changes": []}` unless a
// spec says otherwise (`reply('memory', fn)`).
const MEMORY = "You keep Yap's memory of the user";
// Who a meeting's voice is (speakers/naming.rs ASK_PROMPT), when a meeting
// ends: "unknown" unless a spec says otherwise (`reply('speakerName', fn)`).
const SPEAKER_NAME = 'You identify one voice in a meeting transcript';
// A pre-meeting brief's "In short" (ai/llm.rs MEETING_BRIEF_PROMPT,
// calendar/brief.rs). "Nothing to add." unless a spec scripts it
// (`reply('brief', fn)`; brief.spec.js).
const BRIEF = 'You write a short brief for someone about to go into a meeting';
// A long chat's older messages, summarised (desktop/src-tauri/src/chat/compact.rs):
// "- " lines from the messages it's given (each "User: …" line's first
// words) unless a spec scripts it (`reply('chatSummary', fn)`).
const CHAT_SUMMARY = 'You keep the notes of a long chat';
// The notepad's newer chips and Skills (meetings/assist.rs, ai/llm.rs):
// "Make me sound smart" (SMART), a Skill run on one meeting (SKILL, its
// name in the system prompt) and "Make notes longer" (LONGER). The first
// two cite the numbered passages they're given — and one made-up number,
// which Yap must take out; LONGER writes the notes out again with more
// detail and leaves out one task, which Yap must put back.
const SMART = 'You help someone say something sharp in a meeting';
const SKILL = 'You carry out a Skill';
const LONGER = "You rewrite a meeting's notes in more detail";
// Is a spoken question about the screen? The Voice Assistant's old yes/no
// request for a lone "this" (chat/assistant/screen.rs's ASK_PROMPT until
// 8 Nov 2026): Yap never sends it now — the answering model looks itself —
// and the kind stays so specs can check that ("no" if one ever came). Never
// takes a scripted chat step.
const SCREEN_QUESTION = 'You decide whether a question someone asked a voice assistant';
// The rewrite shortcut's words about a selection, when Yap's rule can't
// tell an edit from a question (desktop/src-tauri/src/dictation/ask_or_edit.rs
// PROMPT): `{"action": "answer"}` unless a spec says otherwise
// (`reply('askOrEdit', fn)`). Never takes a scripted chat step.
const ASK_OR_EDIT = 'You decide what someone wants done with text they selected';
// Does a Command need the window in front? (desktop/src-tauri/src/dictation/
// command_screen.rs ASK_PROMPT, for a pronoun with nothing saying what:
// "tell her Thursday works"): "no" unless a spec says otherwise
// (`reply('commandScreen', fn)`). Never takes a scripted chat step. (A
// Command's draft from the window is a 'rewrite': its system prompt starts
// as the rewrite's, with "This instruction is about the window in front"
// after it, and the window between <window> tags in the user's turn.)
const COMMAND_SCREEN = 'You decide whether an instruction someone gave a writing assistant';
// A style written from a description or a writing sample (chat/styles.rs `WRITE_PROMPT`):
// "OK" unless a spec says otherwise (`reply('styleWrite', fn)`).
const STYLE_WRITE = "You write a style for an AI assistant's answers";
// A research's plan, before any search (chat/research.rs `PLAN_PROMPT`): a JSON plan of three parts from
// the user's message, unless a spec says otherwise (`reply('researchPlan', fn)`, or a `plain` step).
const RESEARCH_PLAN = "You plan web research for Yap's Research mode";
// A research's helper (chat/research/helpers.rs `system`), a part of the plan each, all at once: never the
// chat's script (they'd take each other's steps). By default each searches its part, reads the page of its
// number among the results (part 1 the first…), and hands back a note citing it; `reply('researchHelper', fn)`
// answers with `fn(record)`'s step (`{ tools }` or `{ content }`, a `gate` to hold it) instead.
const RESEARCH_HELPER = "You're a research helper in Yap's Research mode";

/** A research helper's part, from its brief ("Your part: 2. Why it stayed — …"): its number and heading. */
export function helperPart(user) {
  const m = /Your part: (\d+)\. ([^—.\n]+)/.exec(String(user));
  return m ? { n: Number(m[1]), key: m[2].trim() } : { n: 1, key: '' };
}

/** A research helper's default step: search, read the page of its number (`avoid`'s left out), then its note. */
export function researchHelperStep(record, { avoid = [] } = {}) {
  const part = helperPart(record.user);
  const results = record.messages.filter((m) => m.role === 'tool').map((m) => {
    try {
      return JSON.parse(m.content);
    } catch {
      return null;
    }
  });
  const found = results.find((r) => Array.isArray(r?.data?.results))?.data?.results ?? [];
  const read = results.find((r) => r?.data?.url && r?.data?.n && !Array.isArray(r?.data?.results));
  if (!found.length) return { tools: [{ name: 'web_search', args: { query: `QWERTY keyboard ${part.key}` } }] };
  if (!read) {
    // (`avoid`: pages it never reads.)
    const pages = found.filter((f) => !avoid.includes(f.url));
    const page = pages[(part.n - 1) % pages.length];
    return { tools: [{ name: 'read_page', args: { url: page.url } }] };
  }
  return { content: `Part ${part.n} (${part.key}): what the page says [${read.data.n}].` };
}

/** The research plan's default: its title from the message, three parts. */
function researchPlanReply(user) {
  const asked = (/The user's message: (.*)$/m.exec(user)?.[1] ?? '').trim();
  const topic = asked.replace(/^(?:please\s+|can you\s+)*research\s+/i, '').replace(/[.?!]+$/, '') || 'The topic';
  const title = topic.charAt(0).toUpperCase() + topic.slice(1);
  return JSON.stringify({
    research: true,
    title,
    summary: `What the sources say about ${topic}.`,
    sections: [
      { key: 'Origins', intent: 'where it came from' },
      { key: 'Why it stayed', intent: 'what kept it going' },
      { key: 'Rivals', intent: 'what tried to replace it' },
    ],
  });
}

/** A side question's own line (chat/side.rs INSTRUCTIONS): kind "side", "A side answer to: …" unless a spec says otherwise. */
export const SIDE_QUESTION = 'This is a side question.';

const KINDS = [
  [DIGEST, 'digest'],
  [ACTION_PLAN, 'actionPlan'],
  [TITLE, 'title'],
  [CATCH_UP, 'catchUp'],
  [MEETING_ASK, 'meetingAsk'],
  [QUESTIONS, 'questions'],
  [FOLLOW_UP, 'followUpEmail'],
  [BLIND_SPOTS, 'blindSpots'],
  [CLEANUP, 'cleanup'],
  [REWRITE, 'rewrite'],
  [TRANSFORM, 'transform'],
  [MEMORY, 'memory'],
  [SPEAKER_NAME, 'speakerName'],
  [BRIEF, 'brief'],
  [CHAT_SUMMARY, 'chatSummary'],
  [SMART, 'smart'],
  [SKILL, 'skill'],
  [LONGER, 'longer'],
  [SCREEN_QUESTION, 'screenQuestion'],
  [ASK_OR_EDIT, 'askOrEdit'],
  [COMMAND_SCREEN, 'commandScreen'],
  [STYLE_WRITE, 'styleWrite'],
  [RESEARCH_PLAN, 'researchPlan'],
  [RESEARCH_HELPER, 'researchHelper'],
];

/** The numbers of the `<passage n="…">` blocks a request gives (search/ask.rs's layout). */
export function passageNumbers(user) {
  return [...String(user).matchAll(/<passage n="(\d+)"/g)].map((m) => Number(m[1]));
}

/** "Make me sound smart": two things to say, citing the latest passage (and a number that's none). */
function smartReply(user) {
  const n = passageNumbers(user);
  if (!n.length) return 'Not enough has been said yet.';
  const out = [`- Ask whether finance needs the revised budget before Friday [${n.at(-1)}].`];
  if (/catering/i.test(user)) out.push('- Offer to own catering for the offsite, so it has an owner [99].');
  return out.join('\n');
}

/** A Skill on one meeting: its name (after the meeting), then a point citing the first and the last passage. */
function skillReply(user) {
  const name = /The Skill to carry out on this meeting: (.+?) \(\//.exec(user)?.[1] ?? 'Skill';
  const n = passageNumbers(user);
  const words = /^The user's own words with it: (.*)$/m.exec(user)?.[1];
  const out = [`### ${name}`, `- The deposit landed this quarter, which made the budget look worse [${n[0] ?? 1}].`];
  if (n.length > 1) out.push(`- Alice sends the revised budget by Friday [${n.at(-1)}].`);
  if (words) out.push(`- You asked about: ${words}.`);
  return out.join('\n');
}

/** "Make notes longer": the notes again, a detail under each bullet, one task left out. */
function longerReply(user) {
  const notes = (/<notes>\n([\s\S]*?)\n<\/notes>/.exec(user)?.[1] ?? '').trim();
  const out = [];
  let dropped = false;
  for (const [i, line] of notes.split('\n').entries()) {
    if (!dropped && /^- \[ \] /.test(line) && /badges/i.test(line)) {
      dropped = true; // Yap must put it back
      continue;
    }
    out.push(line);
    // The recap (its heading, or the notes' opening line) gets a sentence.
    if (/^## Recap/i.test(line) || (i === 0 && !line.startsWith('#'))) {
      out.push('Travel is up twelve percent, mostly flights for the offsite, and the venue deposit landed early.');
    } else if (/^- (?!\[)/.test(line)) out.push('  - More detail: said while going through the Q3 budget line by line.');
  }
  return `Here are the longer notes:\n\n${out.join('\n')}`;
}

/** A long chat's summary: the notes so far, and a line for each question it's given. */
function chatSummaryReply(user) {
  const before = (/Notes so far:\n([\s\S]*?)\n\nNext messages:/.exec(user)?.[1] ?? '').trim();
  const kept = before && before !== '(none yet)' ? before.split('\n') : [];
  const asked = [...user.matchAll(/^User: (.*)$/gm)].map((m) => `- The user said: ${m[1].split(' ').slice(0, 12).join(' ')}`);
  return [...kept, ...asked].join('\n') || '- Nothing yet.';
}

/**
 * A transcript line as Yap's meeting prompts write it: "You: …", "Them: …",
 * or the speaker's name once the note's speaker map has one ("Priya Shah: …",
 * "Speaker 2: …"; meetings::summary::transcript_lines). Not the headers.
 */
const SPOKEN = /^(?!(?:Attendees|Speakers besides You|Question|Meeting|Subject|Notes|Latest)\b)[A-Z][\w.' -]{0,40}: /;
const isSpoken = (l) => SPOKEN.test(l);
const unlabel = (l) => l.replace(SPOKEN, '');

/** The transcript a cleanup call frames between triple quotes (ai/llm.rs). */
export function cleanupTranscript(user) {
  return /"""\n([\s\S]*?)\n"""/.exec(user)?.[1] ?? user;
}

/** The text a rewrite call (a request's `system`) was asked to change; '' to write new text. */
export function rewriteText(system) {
  return /"""\n([\s\S]*?)\n"""/.exec(system)?.[1] ?? '';
}

/** The text a transform call (a request's `user`) was asked to change. */
export function transformText(user) {
  return /<text>\n([\s\S]*?)\n<\/text>/.exec(user)?.[1] ?? '';
}

/** A transform call's instruction (a request's `user`). */
export function transformInstruction(user) {
  return /^INSTRUCTION: (.*)$/m.exec(user)?.[1] ?? '';
}

/** The window's text a Command's draft was given (a request's `user`); '' for none. */
export function rewriteWindow(user) {
  return /<window>\n([\s\S]*?)\n<\/window>/.exec(user)?.[1] ?? '';
}

/** A rewrite call's spoken instruction (a request's `user`). */
export function rewriteInstruction(user) {
  return /^User's instruction: (.*)$/m.exec(user)?.[1] ?? user;
}

/** "Questions to ask": from the latest talk. */
function questionsReply(user) {
  const latest = user.split('The latest talk')[1] ?? '';
  const lines = latest.split('\n').filter(isSpoken);
  const out = [`- What should we do next about the ${lines.length} points just raised?`];
  if (/catering/i.test(latest)) out.push('- Who will own catering for the offsite, and by when?');
  if (/budget/i.test(latest)) out.push('- Does finance need anything else with the revised budget?');
  return out.join('\n');
}

/**
 * "Follow-up email": markdown and a preamble a small model might add, which
 * Yap must take out (meetings::summary::clean_email).
 */
function followUpReply(user) {
  const planned = /Yap's notes on the meeting/.test(user);
  return [
    "Sure! Here's a follow-up email you can send:",
    '',
    '**Subject:** Q3 budget follow-up',
    'Hi all,',
    '',
    `Thanks for going through the Q3 budget${planned ? ' and the action plan' : ''}.`,
    '',
    '**Next steps:**',
    '* Alice: send the revised budget (by Friday)',
    '* Unassigned: catering for the offsite',
    '',
    'Thanks,',
    '[Your name]',
  ].join('\n');
}

/** "Gaps and risks": headings over what was left open. */
function blindSpotsReply(user) {
  const out = ['### Missing owners or dates', '- Catering for the offsite has no owner.'];
  if (/Yap's notes on the meeting/.test(user)) out.push('### Risks and open questions', '- The plan mentions Lisbon, but nobody checked the dates.');
  return out.join('\n');
}

/** The meeting's title, from what was said. */
function titleReply(user) {
  const said = user.split('Transcript (start):')[1] ?? user;
  return /budget/i.test(said) ? 'Q3 Budget Review with Alice' : 'Team Sync';
}

/** "What did I miss?": from the lines said since the person last looked. */
function catchUpReply(user) {
  const since = user.split('Since they last looked')[1] ?? '';
  const lines = since.split('\n').filter(isSpoken);
  const first = unlabel(lines[0] ?? '').split(' ').slice(0, 5).join(' ');
  const out = [`- ${lines.length} new ${lines.length === 1 ? 'line' : 'lines'} since you looked, opening with "${first}".`];
  if (lines.some((l) => /send the slides/i.test(l))) out.push('- Them asked You to send the slides by Friday.');
  return out.join('\n');
}

/** A follow-up question about the meeting. */
function meetingAskReply(user) {
  const q = /Question: (.*)$/m.exec(user)?.[1] ?? '';
  return /budget/i.test(q) ? 'Alice owns the budget: she said she would send it by Friday.' : 'That isn\'t in the meeting so far.';
}

// Phrase in the transcript → the digest's action item for it.
const TRIGGERS = [
  [/send the revised budget/i, 'Alice: send the revised budget (due: Friday)'],
  [/book the venue/i, 'Bob: book the venue (due: Monday)'],
  [/update the wiki/i, 'Unassigned: update the wiki'],
  [/draft the agenda/i, 'You: draft the agenda'],
];

function digestReply(user) {
  const part = /Transcript, part (\d+)/.exec(user)?.[1] ?? '?';
  const body = user.split(/Transcript, part \d+ \([^)]*\):\n/)[1] ?? '';
  const lines = body.split('\n').filter(isSpoken);
  const first = (lines[0] ?? '')
    .replace(SPOKEN, '')
    .replace(/^SEG-\d+ /, '')
    .split(' ')
    .slice(0, 6)
    .join(' ');
  const actions = TRIGGERS.filter(([re]) => re.test(body)).map(([, item]) => `- [ ] ${item}`);
  if (part === '2') actions.push('- [ ] Zed: order pizza (due: Tuesday)');
  const decisions = lines
    .filter((l) => /we decided/i.test(l))
    .map((l) => `- ${l.replace(/^.*we decided (to )?/i, '').replace(/\.$/, '')}`);
  return [
    '### Key points',
    `- Part ${part} covered ${lines.length} lines, opening with "${first}".`,
    '### Decisions',
    ...(decisions.length ? decisions : ['- None']),
    '### Action items',
    ...(actions.length ? actions : ['- None']),
    '### Open questions',
    lines.some((l) => /catering\?/i.test(l)) ? '- Who handles catering?' : '- None',
  ].join('\n');
}

function actionPlanReply(user) {
  // Every task the input gives (digest items, and any in the raw tail).
  const items = [...user.matchAll(/^- \[ \] ([^:\n]+): (.+)$/gm)].map((m) => ({
    owner: m[1].trim(),
    task: m[2].trim(),
  }));
  for (const [re, item] of TRIGGERS) {
    const [owner, task] = item.split(': ');
    const inTail = (user.split('## Transcript of the last part')[1] ?? '').match(re);
    if (inTail && !items.some((i) => i.task === task)) items.push({ owner, task });
  }
  const byOwner = new Map();
  for (const { owner, task } of items) {
    if (owner === 'Bob') continue; // dropped: Yap must put it back
    const list = byOwner.get(owner) ?? [];
    if (!list.includes(task)) list.push(task);
    byOwner.set(owner, list);
  }
  const unassigned = byOwner.get('Unassigned') ?? [];
  byOwner.delete('Unassigned');
  const out = ['The team planned the Q3 offsite: budget, venue and agenda.', '', '## Action plan'];
  for (const [owner, tasks] of byOwner) {
    out.push('', `### ${owner}`, ...tasks.map((t) => `- [ ] ${t}`));
  }
  out.push('', '### Mallory', '- [ ] Print the badges (due: Thursday)'); // invented
  out.push('', '## Decisions', '- Hold the offsite in Lisbon');
  out.push('', '## Open questions', '- Who handles catering?');
  if (unassigned.length) out.push('', '## Unassigned', ...unassigned.map((t) => `- [ ] ${t}`));
  return out.join('\n');
}

/**
 * Start the server. `requests` collects `{ kind, model, maxTokens, tokens,
 * system, user, tools, messages }` per chat call (`kind`: "digest" |
 * "actionPlan" | "title" | "catchUp" | "meetingAsk" | "questions" |
 * "followUpEmail" | "blindSpots" | "cleanup" | "other"; `tools`: the
 * names of the tools offered; "cleanup" is a dictation's AI cleanup, answered
 * with the transcript as it is unless `reply("cleanup", fn)` says otherwise).
 * `reply(kind, fn)` answers that kind with `fn(user)` from then on.
 * `failNext(kind, n, status = 500)` answers the next `n`
 * calls of a kind with that HTTP error ("groqSearch" / "geminiSearch": a
 * provider's own web search, recorded with `url`, `headers`, `query`,
 * `toolTypes`, `toolChoice` and the `body`); `delay(kind, ms)` holds that kind's answers
 * back (0 = no delay). `scriptChat(steps)` queues the replies to the next
 * calls that offer tools: `{ tools: [{ name, args }] }` calls those tools,
 * `{ content }` answers; with the queue empty they answer "OK".
 *
 * As Anthropic's Messages API, two things more (10 Nov 2026): a step's
 * thinking (`reasoning`) is signed for the request it answers, and a later
 * request that sends it back after the system prompt, the tools or an
 * earlier message changed is refused with HTTP 400 in Anthropic's own words
 * (`unboundThinking`: what Claude Fable 5.2 checks on every account; the
 * request's record says where, `unboundThinking`); and `{ declined: 'cyber' }`
 * answers HTTP 200 with `stop_reason: "refusal"`.
 */
export async function startFakeLlm() {
  const requests = [];
  const failures = new Map();
  const delays = new Map();
  const chatScript = [];
  const replies = new Map();
  const paces = new Map();
  const usages = new Map();
  let streaming = true;
  const lists = new Map();
  const listFailures = new Map();
  const modelRequests = [];
  let serverModels = [{ id: 'fake-chat' }, { id: 'llama3.1:8b' }, { id: 'qwen2.5-7b-instruct' }, { id: 'nomic-embed-text' }];
  let callIds = 0;
  let ollama = null;
  let rejectingImages = false;
  let templateCaps = null;
  let strict = false;
  const server = http.createServer((req, res) => {
    let raw = '';
    req.on('data', (c) => (raw += c));
    req.on('end', async () => {
      const url = new URL(req.url, 'http://fake');
      // A cloud provider's model list, through the stand-in.
      if (req.method === 'GET' && url.pathname.startsWith('/models-standin/')) {
        const [host, ...rest] = url.pathname.slice('/models-standin/'.length).split('/');
        const provider = LIST_HOSTS[host];
        modelRequests.push({ provider, host, path: `/${rest.join('/')}`, url: req.url, headers: req.headers });
        const failing = listFailures.get(provider) ?? 0;
        if (failing > 0) {
          listFailures.set(provider, failing - 1);
          res.writeHead(500, { 'content-type': 'text/plain' }).end('fake failure: no list today');
          return;
        }
        if (!provider || !lists.has(provider)) {
          res.writeHead(404).end();
          return;
        }
        res.writeHead(200, { 'content-type': 'application/json' });
        res.end(JSON.stringify(listBody(provider, lists.get(provider))));
        return;
      }
      // A self-hosted Ollama's own API, when a test turned it on.
      if (ollama && req.method === 'GET' && url.pathname === '/api/ps') {
        const models = Object.entries(ollama.loaded || {}).map(([name, ctx]) => ({ name, model: name, context_length: ctx }));
        res.writeHead(200, { 'content-type': 'application/json' }).end(JSON.stringify({ models }));
        return;
      }
      if (ollama && req.method === 'POST' && url.pathname === '/api/show') {
        let model = '';
        try {
          model = JSON.parse(raw || '{}').model || '';
        } catch {
          /* not JSON */
        }
        const m = ollama.show?.[model];
        if (!m) {
          res.writeHead(404, { 'content-type': 'application/json' }).end(JSON.stringify({ error: `model '${model}' not found` }));
          return;
        }
        res.writeHead(200, { 'content-type': 'application/json' }).end(
          JSON.stringify({
            parameters: m.numCtx ? `stop "<|eot_id|>"\nnum_ctx ${m.numCtx}` : 'stop "<|eot_id|>"',
            model_info: { 'general.architecture': 'llama', 'llama.context_length': m.max },
          })
        );
        return;
      }
      // llama.cpp's `/props`: what the model's chat format takes, when a
      // test said (`templateCaps`).
      if (req.method === 'GET' && url.pathname === '/props') {
        if (!templateCaps) {
          res.writeHead(404).end();
          return;
        }
        res.writeHead(200, { 'content-type': 'application/json' }).end(JSON.stringify({ chat_template_caps: templateCaps, total_slots: 4 }));
        return;
      }
      // A self-hosted server's own list.
      if (req.method === 'GET' && url.pathname.endsWith('/models')) {
        modelRequests.push({ provider: 'server', host: 'fake', path: url.pathname, url: req.url, headers: req.headers });
        res.writeHead(200, { 'content-type': 'application/json' });
        res.end(JSON.stringify({ object: 'list', data: serverModels.map((m) => ({ object: 'model', owned_by: 'fake', ...m })) }));
        return;
      }
      // Anthropic's Messages API: a strong Claude's Chat steps (its server
      // tools beside Yap's function tools, desktop/src-tauri/src/ai/llm/anthropic.rs),
      // or Yap's search sub-call to Claude (web/native.rs).
      if (req.method === 'POST' && url.pathname.endsWith('/messages')) {
        let body;
        try {
          body = JSON.parse(raw);
        } catch {
          res.writeHead(400).end();
          return;
        }
        const reply = (status, value) => res.writeHead(status, { 'content-type': 'application/json' }).end(JSON.stringify(value));
        const serverTools = (body.tools ?? []).filter((t) => t.type);
        const functions = (body.tools ?? []).filter((t) => !t.type);
        const messages = fromMessagesApi(body);
        const system = messages[0].content;
        const text = (c) => (Array.isArray(c) ? c.map((p) => p.text ?? '').join('\n') : c ?? '');
        const user = text(messages.filter((m) => m.role === 'user').at(-1)?.content ?? '');
        if (!functions.length && system.startsWith('You look things up on the web')) {
          requests.push({ kind: 'anthropicSearch', model: body.model, url: req.url, headers: req.headers, system, user, tools: [], toolTypes: serverTools.map((t) => t.type), body });
          reply(200, {
            id: 'msg_fake_search',
            type: 'message',
            role: 'assistant',
            model: body.model,
            content: messagesBlocks({ server: [{ search: /Search the web for: (.*)/.exec(user)?.[1] ?? user, results: [{ url: GALE_URL, title: 'Gale - bg3.wiki' }] }], content: 'Gale is on the beach.' }, null),
            stop_reason: 'end_turn',
            usage: { input_tokens: 3000, output_tokens: 90 },
          });
          return;
        }
        const kind = KINDS.find(([prefix]) => system.startsWith(prefix))?.[1] ?? 'other';
        const offered = functions.map((t) => t.name);
        requests.push({
          kind,
          api: 'messages',
          url: req.url,
          headers: req.headers,
          model: body.model,
          maxTokens: body.max_tokens ?? null,
          tokens: messages.reduce((n, m) => n + estimateTokens(String(text(m.content))), 0),
          system,
          user,
          // The pictures the person's messages carry (a question's screenshots, earlier ones sent again), as
          // data URLs like the OpenAI side's: Anthropic's own `image` blocks, never a tool result's.
          images: (body.messages ?? [])
            .filter((m) => m.role === 'user' && Array.isArray(m.content))
            .flatMap((m) => m.content.filter((b) => b.type === 'image' && b.source?.type === 'base64'))
            .map((b) => `data:${b.source.media_type};base64,${b.source.data}`),
          tools: offered,
          serverTools: serverTools.map((t) => ({ type: t.type, name: t.name, maxUses: t.max_uses ?? null })),
          toolChoice: body.tool_choice ?? null,
          messages,
          stream: !!body.stream,
          cacheControl: body.cache_control ?? null,
          systemCache: Array.isArray(body.system) ? body.system.at(-1)?.cache_control ?? null : null,
          think: { thinking: body.thinking ?? null, outputConfig: body.output_config ?? null, reasoningEffort: null },
          body,
        });
        const record = requests.at(-1);
        const failing = failures.get(kind);
        if (failing?.n > 0) {
          failing.n -= 1;
          reply(failing.status, failing.body ?? { type: 'error', error: { type: 'api_error', message: 'fake failure: the model is down' } });
          return;
        }
        // Claude's thinking sent back after the system prompt, the tools or an
        // earlier message changed: refused in Anthropic's words, as Claude
        // Fable 5.2 refuses it on every account (`record.unboundThinking`:
        // the block's place).
        const unbound = unboundThinking(body);
        if (unbound) {
          record.unboundThinking = unbound;
          reply(400, {
            type: 'error',
            error: {
              type: 'invalid_request_error',
              message: `${unbound}: Invalid \`signature\` in \`thinking\` block. The block is bound to a different conversation. Remove the block, or set \`thinking.block_binding.prefix_mismatch_behavior\` to "drop_block". That setting requires the \`thinking-binding-controls-2026-08-01\` value in the \`anthropic-beta\` header.`,
            },
          });
          return;
        }
        // (A long chat's summary in the background never takes a scripted step.)
        const step = kind !== 'chatSummary' && (offered.length > 0 || chatScript[0]?.plain) ? chatScript.shift() : undefined;
        if (step?.gate) {
          record.gated = true;
          await step.gate;
        }
        const blocks = step ? messagesBlocks(step, record) : [{ type: 'text', text: (replies.get(kind) ?? (() => 'OK'))(user, system) }];
        // A step Claude declines (`declined`: its category): HTTP 200 with
        // `stop_reason: "refusal"`, whatever it wrote first.
        const refusal = step?.declined ? { type: 'refusal', category: step.declined, explanation: 'This request was declined by a safety classifier.' } : null;
        const stop = refusal ? 'refusal' : blocks.some((b) => b.type === 'tool_use') ? 'tool_use' : 'end_turn';
        if (body.stream && streaming) {
          await streamMessages(res, body.model, blocks, stop, step?.stream?.gapMs ?? 0, refusal);
          return;
        }
        reply(200, { id: 'msg_fake', type: 'message', role: 'assistant', model: body.model, content: blocks, stop_reason: stop, ...(refusal ? { stop_details: refusal } : {}), usage: { input_tokens: 1000, output_tokens: 120 } });
        return;
      }
      const gemini = req.url.endsWith(':generateContent');
      if (req.method !== 'POST' || !(req.url.endsWith('/chat/completions') || gemini)) {
        res.writeHead(404).end();
        return;
      }
      let body;
      try {
        body = JSON.parse(raw);
      } catch {
        res.writeHead(400).end();
        return;
      }
      const json = (status, value) => {
        res.writeHead(status, { 'content-type': 'application/json' });
        res.end(JSON.stringify(value));
      };
      // A provider's own web search (web/native.rs): Groq's browser_search
      // or Gemini's google_search, the sub-call's only tool.
      const toolTypes = (body.tools ?? []).map((t) => t.type ?? Object.keys(t)[0]);
      const search = gemini ? 'geminiSearch' : toolTypes.includes('browser_search') ? 'groqSearch' : null;
      if (search) {
        const messages = body.messages ?? [];
        const user = gemini
          ? (body.contents ?? []).at(-1)?.parts?.map((p) => p.text).join('') ?? ''
          : messages.filter((m) => m.role === 'user').at(-1)?.content ?? '';
        const system = gemini ? body.systemInstruction?.parts?.[0]?.text ?? '' : messages.find((m) => m.role === 'system')?.content ?? '';
        const query = /Search the web for: (.*)/.exec(user)?.[1] ?? user;
        requests.push({
          kind: search,
          model: gemini ? decodeURIComponent(/models\/([^/:]+):generateContent/.exec(req.url)?.[1] ?? '') : body.model,
          url: req.url,
          headers: req.headers,
          system,
          user,
          query,
          tools: [],
          toolTypes,
          toolChoice: body.tool_choice ?? null,
          body,
        });
        const failing = failures.get(search);
        if (failing?.n > 0) {
          failing.n -= 1;
          json(failing.status, { error: { message: `fake ${search} error ${failing.status}: Rate limit reached. Please try again in 9.5s.` } });
          return;
        }
        if (gemini) {
          json(200, geminiSearchReply(query));
        } else {
          json(200, {
            id: `fake-${requests.length}`,
            object: 'chat.completion',
            model: body.model,
            choices: [{ index: 0, message: groqSearchReply(query), finish_reason: 'stop' }],
            usage: { prompt_tokens: 3400, completion_tokens: 190, total_tokens: 3590 },
          });
        }
        return;
      }
      const messages = body.messages ?? [];
      const system = messages.find((m) => m.role === 'system')?.content ?? '';
      // A question with screenshots (Snip to Chat) has parts: its text, and
      // the images' data URLs, recorded apart.
      const textOf = (c) => (Array.isArray(c) ? c.filter((p) => p.type === 'text').map((p) => p.text).join('\n') : c);
      const user = textOf(messages.filter((m) => m.role === 'user').at(-1)?.content ?? '');
      const images = messages.flatMap((m) =>
        Array.isArray(m.content) ? m.content.filter((p) => p.type === 'image_url').map((p) => p.image_url?.url ?? '') : []
      );
      // A side question (desktop/src-tauri/src/chat/side.rs) starts with the chat's persona: known by its line.
      const kind = system.includes(SIDE_QUESTION) ? 'side' : (KINDS.find(([prefix]) => system.startsWith(prefix))?.[1] ?? 'other');
      const offered = (body.tools ?? []).map((t) => t.function?.name);
      // A strict chat format (`strictTurns`), as llama.cpp says Gemma 2's
      // refused a conversation: the person and the model must take turns,
      // starting with the person (after any system message).
      const turns = messages.filter((m) => m.role !== 'system').map((m) => m.role);
      if (strict && turns.some((r, i) => r !== (i % 2 ? 'assistant' : 'user'))) {
        requests.push({ kind: 'formatRefused', model: body.model, user, roles: turns, messages });
        json(400, {
          error: {
            code: 400,
            message:
              "Unable to generate parser for this template. Automatic parser generation failed: \n------------\nWhile executing CallExpression at line 1, column 226 in source:\n...op.index0 % 2 == 0) %}{{ raise_exception('Conversation roles must alternate user/assistant/user/assistant/...') }}",
            type: 'invalid_request_error',
          },
        });
        return;
      }
      // A model that can't read images, as a server says it (`rejectImages`).
      if (rejectingImages && images.length) {
        requests.push({ kind: 'imageRefused', model: body.model, user, images, messages });
        res.writeHead(400, { 'content-type': 'application/json' }).end(JSON.stringify({ error: { message: 'image input is not supported for this model' } }));
        return;
      }
      requests.push({
        kind,
        model: body.model,
        // The key it came with (a plan's fallback to the key: claude-plan-scopes-signed-out.spec.js).
        authorization: req.headers.authorization ?? null,
        maxTokens: body.max_tokens ?? null,
        tokens: messages.reduce((n, m) => n + estimateTokens(String(textOf(m.content) ?? '')), 0),
        system,
        user,
        images,
        tools: offered,
        toolChoice: body.tool_choice ?? null,
        responseFormat: body.response_format ?? null,
        messages,
        stream: !!body.stream,
        streamOptions: body.stream_options ?? null,
        // Asked to think it through (desktop/src-tauri/src/chat/think.rs): each
        // provider's own fields, as sent.
        think: {
          reasoningEffort: body.reasoning_effort ?? null,
          chatTemplateKwargs: body.chat_template_kwargs ?? null,
          thinkingBudget: body.thinking_budget_tokens ?? null,
          budgetMessage: body.reasoning_budget_message ?? null,
          reasoning: body.reasoning ?? null,
          thinking: body.thinking ?? null,
          outputConfig: body.output_config ?? null,
        },
      });
      const record = requests.at(-1);
      const wait = delays.get(kind) ?? 0;
      if (wait > 0) await new Promise((r) => setTimeout(r, wait));
      const failing = failures.get(kind);
      if (failing?.n > 0) {
        failing.n -= 1;
        // A provider's own refusal (`failNext(kind, n, status, body)`: its
        // JSON, e.g. llama.cpp's "exceeds the available context size").
        if (failing.body != null) {
          res.writeHead(failing.status, { 'content-type': 'application/json' }).end(typeof failing.body === 'string' ? failing.body : JSON.stringify(failing.body));
          return;
        }
        res.writeHead(failing.status, { 'content-type': 'text/plain' }).end('fake failure: the model is down');
        return;
      }
      // The answer, whole or (asked for, and on) streamed, with the token
      // counts a spec set for the kind (`usage`) or the step.
      const answerWith = (message, finish, pace = {}, counts = usages.get(kind) ?? null) => {
        if (body.stream && streaming) return streamOut(res, record, body.model, message, finish, pace, counts);
        res.writeHead(200, { 'content-type': 'application/json' });
        res.end(
          JSON.stringify({
            id: `fake-${requests.length}`,
            object: 'chat.completion',
            model: body.model,
            choices: [{ index: 0, message, finish_reason: finish }],
            usage: counts?.usage ?? { total_tokens: 0 },
            ...(counts?.timings ? { timings: counts.timings } : {}),
          })
        );
      };
      // The chat's tool loop, scripted: the next step's tool calls or answer.
      // A step without tools offered takes one too when it says `plain`
      // (a model's answer without tools, the loop's last call) — never a long
      // chat's summary in the background (chat/compact.rs), which would take
      // an agent report's scripted words: it has its own reply.
      // (A research's helpers: their own steps, never the chat's script.)
      const step =
        kind === 'researchHelper'
          ? (replies.get('researchHelper') ?? researchHelperStep)(record)
          : kind !== 'screenQuestion' && kind !== 'askOrEdit' && kind !== 'commandScreen' && kind !== 'chatSummary' && (offered.length > 0 || chatScript[0]?.plain)
            ? chatScript.shift()
            : undefined;
      if (step) {
        const message = step.tools
          ? {
              role: 'assistant',
              content: step.preamble ?? null,
              // `args` may be a function of the request (an id a tool gave
              // earlier in the turn: a document's, say).
              tool_calls: step.tools.map(({ name, args }) => ({
                id: `call_${++callIds}`,
                type: 'function',
                function: { name, arguments: JSON.stringify(typeof args === 'function' ? args(record) : args) },
              })),
            }
          : { role: 'assistant', content: typeof step.content === 'function' ? step.content(record) : step.content };
        // A step that thinks first (`reasoning`), as llama.cpp sends it apart.
        if (step.reasoning) message.reasoning_content = step.reasoning;
        // A step held until the spec lets it go (`gate`: a promise), so the
        // spec can act while the model is mid-turn (a person editing a
        // document Chat is writing).
        if (step.gate) {
          record.gated = true;
          await step.gate;
        }
        await answerWith(message, step.tools ? 'tool_calls' : 'stop', step.stream ?? paces.get(kind) ?? {}, step.counts ?? usages.get(kind) ?? null);
        return;
      }
      const answer = {
        cleanup: cleanupTranscript,
        digest: digestReply,
        actionPlan: actionPlanReply,
        title: titleReply,
        catchUp: catchUpReply,
        meetingAsk: meetingAskReply,
        questions: questionsReply,
        followUpEmail: followUpReply,
        blindSpots: blindSpotsReply,
        memory: () => '{"changes": []}',
        speakerName: () => '{"quote": "", "name": "unknown"}',
        brief: () => 'Nothing to add.',
        chatSummary: chatSummaryReply,
        smart: smartReply,
        skill: skillReply,
        longer: longerReply,
        screenQuestion: () => 'no',
        askOrEdit: () => '{"action": "answer"}',
        commandScreen: () => 'no',
        side: (user) => `A side answer to: ${user}`,
        researchPlan: researchPlanReply,
      };
      // (The system prompt too: a Skill's name is in it.)
      const content = (replies.get(kind) ?? answer[kind] ?? (() => 'OK'))(user, system);
      await answerWith({ role: 'assistant', content }, 'stop', paces.get(kind) ?? {});
    });
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  const origin = `http://127.0.0.1:${server.address().port}`;
  return {
    base: `${origin}/v1`,
    /** YAP_MODELS_STANDIN: every provider's model list through this server. */
    modelsStandin: `${origin}/models-standin`,
    modelRequests,
    listModels: (provider, models) => lists.set(provider, models),
    failModels: (provider, n = 1) => listFailures.set(provider, n),
    setServerModels: (models) => (serverModels = models),
    serveOllama: (o) => (ollama = o),
    requests,
    failNext: (kind, n = 1, status = 500, body = null) => failures.set(kind, { n, status, body }),
    delay: (kind, ms) => delays.set(kind, ms),
    scriptChat: (steps) => chatScript.push(...steps),
    reply: (kind, fn) => replies.set(kind, fn),
    /** Pace a kind's streamed answers: `{ gapMs, chunks, failAfter, hangAfter, dropAfter }` (null: as they come). */
    streamPace: (kind, pace) => (pace ? paces.set(kind, pace) : paces.delete(kind)),
    /** Answer whole even when asked to stream (`false`), or stream again. */
    setStreaming: (on) => (streaming = on),
    /**
     * The token counts a kind's answers carry, whole or streamed: `{ usage,
     * timings }` (OpenAI's `usage`, llama.cpp's `timings`); null: the
     * defaults again. A scripted step's own `counts` wins.
     */
    usage: (kind, counts) => (counts ? usages.set(kind, counts) : usages.delete(kind)),
    /** Turn a request carrying images down with HTTP 400, as a text-only server does (`true`). */
    rejectImages: (on) => (rejectingImages = on),
    /** What `/props` says the chat format takes (`{ supports_tools, … }`; null: no `/props`). */
    setTemplateCaps: (caps) => (templateCaps = caps),
    /** Refuse a conversation that doesn't take turns with HTTP 400, as llama.cpp does for Gemma 2 (`true`). */
    strictTurns: (on) => (strict = on),
    close: () => {
      // A connection held open mid-stream (`hangAfter`) mustn't keep it up.
      server.closeAllConnections?.();
      return new Promise((resolve) => server.close(resolve));
    },
  };
}
