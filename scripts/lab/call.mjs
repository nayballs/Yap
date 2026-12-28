// Yap Lab's calls (docs/lab.md, `call`): a voice of Windows' own made from
// words with pauses in them, played into a test Yap's call through the real
// listening path (chat/call/replay.rs), and what happened read back as a
// timeline — the live words over the message box as they showed, the
// partials as they came, the call's phases, the messages it sent, the chat
// on screen — then checked: cut off in a pause, words wiped or retyped, a
// stall, a jump, a word lost, the view moving away from the call.
//
// The words, the WAV and the checks are pure (lab.test.mjs); the daemon
// plays and watches.
import fs from 'node:fs';

export const RATE = 16_000;

// ---------------------------------------------------------------- what's said

/**
 * **What to say**, with its pauses: "Can you get a task in the thread to do a long [1.4s] piece of work"
 * → `[{ say: 'Can you … a long' }, { pause: 1.4 }, { say: 'piece of work' }]`. A pause is `[1.4s]`, `[1.4]` or
 * `[1400ms]`, from 0.05 to 30 seconds. Pure.
 */
export function parseSpoken(text) {
  const parts = [];
  const re = /\[\s*(\d+(?:\.\d+)?)\s*(ms|s)?\s*\]/gi;
  let at = 0;
  let m;
  const words = (s) => s.replace(/\s+/g, ' ').trim();
  while ((m = re.exec(text))) {
    const said = words(text.slice(at, m.index));
    if (said) parts.push({ say: said });
    const secs = (m[2] ?? 's').toLowerCase() === 'ms' ? Number(m[1]) / 1000 : Number(m[1]);
    if (!(secs >= 0.05 && secs <= 30)) throw new Error(`A pause is 0.05 to 30 seconds, not ${m[0]}`);
    parts.push({ pause: secs });
    at = re.lastIndex;
  }
  const rest = words(text.slice(at));
  if (rest) parts.push({ say: rest });
  if (!parts.some((p) => p.say)) throw new Error('Say some words: call say "Can you look at the tests [1.2s] and fix the failing one"');
  return parts;
}

/** The words of `text`, lower case, without punctuation (for comparing what was said and heard). Pure. */
export function wordsOf(text) {
  return String(text ?? '')
    .toLowerCase()
    .replace(/[’']/g, '')
    .replace(/[^\p{L}\p{N}]+/gu, ' ')
    .trim()
    .split(' ')
    .filter(Boolean);
}

/** The words said, in order. Pure. */
export const saidWords = (parts) => wordsOf(parts.filter((p) => p.say).map((p) => p.say).join(' '));

// ---------------------------------------------------------------- the WAV

/** A 16 kHz mono 16-bit WAV's samples (Int16Array), or an error for any other kind. */
export function readWav(buf) {
  if (buf.toString('ascii', 0, 4) !== 'RIFF' || buf.toString('ascii', 8, 12) !== 'WAVE') throw new Error('Not a WAV file');
  let off = 12;
  let fmt = null;
  while (off + 8 <= buf.length) {
    const id = buf.toString('ascii', off, off + 4);
    const size = buf.readUInt32LE(off + 4);
    const body = off + 8;
    if (id === 'fmt ') fmt = { format: buf.readUInt16LE(body), channels: buf.readUInt16LE(body + 2), rate: buf.readUInt32LE(body + 4), bits: buf.readUInt16LE(body + 14) };
    if (id === 'data') {
      if (!fmt || fmt.format !== 1 || fmt.channels !== 1 || fmt.rate !== RATE || fmt.bits !== 16) throw new Error(`The voice must be a 16 kHz mono 16-bit WAV (it was ${JSON.stringify(fmt)})`);
      const n = Math.floor(Math.min(size, buf.length - body) / 2);
      const out = new Int16Array(n);
      for (let i = 0; i < n; i++) out[i] = buf.readInt16LE(body + i * 2);
      return out;
    }
    off = body + size + (size % 2);
  }
  throw new Error('The WAV has no data');
}

/** `samples` (Int16Array) as a 16 kHz mono 16-bit WAV. Pure. */
export function wavOf(samples) {
  const buf = Buffer.alloc(44 + samples.length * 2);
  buf.write('RIFF', 0);
  buf.writeUInt32LE(36 + samples.length * 2, 4);
  buf.write('WAVE', 8);
  buf.write('fmt ', 12);
  buf.writeUInt32LE(16, 16);
  buf.writeUInt16LE(1, 20);
  buf.writeUInt16LE(1, 22);
  buf.writeUInt32LE(RATE, 24);
  buf.writeUInt32LE(RATE * 2, 28);
  buf.writeUInt16LE(2, 32);
  buf.writeUInt16LE(16, 34);
  buf.write('data', 36);
  buf.writeUInt32LE(samples.length * 2, 40);
  for (let i = 0; i < samples.length; i++) buf.writeInt16LE(samples[i], 44 + i * 2);
  return buf;
}

/** Where the sound is in `samples`: its first and last sample above `floor`. Pure. */
export function soundSpan(samples, floor = 300) {
  let a = 0;
  let b = samples.length - 1;
  while (a < samples.length && Math.abs(samples[a]) < floor) a++;
  while (b > a && Math.abs(samples[b]) < floor) b--;
  return a >= samples.length ? null : [a, b + 1];
}

/**
 * **The voice, joined**: each part's speech (`speech(words)` → its WAV's Int16Array, Windows' own voice in the
 * daemon) trimmed to its sound, the pauses as quiet room noise (a mic's, never digital silence), half a second of
 * it either side. `{ samples, speech: [{ from, to, words }] }`, times in seconds from the voice's start. `noise`:
 * the room's level in 16-bit units (0: silence). Pure but for `speech`.
 */
export function joinVoice(parts, speech, { lead = 0.5, tail = 0.5, noise = 40, seed = 7 } = {}) {
  let s = seed >>> 0;
  const rnd = () => ((s = (s * 1664525 + 1013904223) >>> 0) / 2 ** 32) * 2 - 1;
  const room = (secs) => Int16Array.from({ length: Math.round(secs * RATE) }, () => Math.round(rnd() * noise));
  const chunks = [room(lead)];
  const spans = [];
  let at = chunks[0].length;
  for (const p of parts) {
    let piece;
    if (p.pause !== undefined) piece = room(p.pause);
    else {
      const raw = speech(p.say);
      const span = soundSpan(raw);
      piece = span ? raw.subarray(span[0], span[1]) : raw;
      spans.push({ from: at / RATE, to: (at + piece.length) / RATE, words: p.say });
    }
    chunks.push(piece);
    at += piece.length;
  }
  chunks.push(room(tail));
  const samples = new Int16Array(chunks.reduce((n, c) => n + c.length, 0));
  let o = 0;
  for (const c of chunks) {
    samples.set(c, o);
    o += c.length;
  }
  return { samples, speech: spans, seconds: samples.length / RATE };
}

/** A voice file's spans of sound (a recording's: no words known), from its loudness, 30 ms frames. Pure. */
export function spansOfSound(samples, { floor = 500, gap = 0.6 } = {}) {
  const frame = 480;
  const out = [];
  let open = null;
  let lastLoud = -1;
  for (let i = 0; i + frame <= samples.length; i += frame) {
    let peak = 0;
    for (let j = i; j < i + frame; j++) peak = Math.max(peak, Math.abs(samples[j]));
    const t = i / RATE;
    if (peak >= floor) {
      if (open === null || t - lastLoud > gap) {
        if (open !== null) out.push({ from: open, to: lastLoud + frame / RATE });
        open = t;
      }
      lastLoud = t;
    }
  }
  if (open !== null) out.push({ from: open, to: lastLoud + frame / RATE });
  return out;
}

export function writeVoice(file, samples) {
  fs.writeFileSync(file, wavOf(samples));
  return file;
}

// ---------------------------------------------------------------- the timeline, read

/** How many words at the start two word lists share. Pure. */
function sharedStart(a, b) {
  let n = 0;
  while (n < a.length && n < b.length && a[n] === b[n]) n++;
  return n;
}

/** The longest common subsequence's length of two word lists (what was said, found in order in what was heard). Pure. */
function lcs(a, b) {
  const row = new Array(b.length + 1).fill(0);
  for (let i = 1; i <= a.length; i++) {
    let prev = 0;
    for (let j = 1; j <= b.length; j++) {
      const keep = row[j];
      row[j] = a[i - 1] === b[j - 1] ? prev + 1 : Math.max(row[j], row[j - 1]);
      prev = keep;
    }
  }
  return row[b.length];
}

/**
 * Text shown over time `[{ t, text }]` (t in seconds) → its changes: each a rewrite when more than its last word
 * changed (a word already shown taken back), a wipe when it emptied before `until`; and how fast words came.
 * Pure.
 */
export function readWords(shown, { until = Infinity, sentAt = [] } = {}) {
  const rewrites = [];
  const wipes = [];
  const changes = [];
  let biggestJump = 0;
  let prev = [];
  let prevText = '';
  for (const s of shown) {
    const text = String(s.text ?? '');
    if (text === prevText) continue;
    const now = wordsOf(text);
    changes.push(s.t);
    if (!now.length) {
      // Emptied while still being said (not as a message went: that's its end).
      if (prev.length && s.t < until && !sentAt.some((t) => Math.abs(t - s.t) <= 0.8)) wipes.push({ t: round(s.t), was: prevText });
    } else if (prev.length) {
      const kept = sharedStart(prev, now);
      if (kept < prev.length - 1) rewrites.push({ t: round(s.t), from: prevText, to: text, takenBack: prev.length - kept });
      biggestJump = Math.max(biggestJump, now.length - Math.max(kept, prev.length));
    } else biggestJump = Math.max(biggestJump, now.length);
    prev = now;
    prevText = text;
  }
  return { rewrites, wipes, changes, biggestJump };
}

const round = (x, d = 2) => Math.round(x * 10 ** d) / 10 ** d;

/** Seconds of [a, b] inside the spans. Pure. */
function overlap(a, b, spans) {
  return spans.reduce((n, s) => n + Math.max(0, Math.min(b, s.to) - Math.max(a, s.from)), 0);
}

/**
 * **What the call did with the voice**, from the daemon's timeline:
 * - `samples`: the page every ~50 ms — `{ t, hearing, phase, conv, onCall, users }` (t in seconds from the
 *   voice's start; `phase` the box's `data-callphase`, `onCall` whether the box on screen is the call's);
 * - `partials`: `yap-call-partial`'s texts `{ t, text }`; `phases`: `yap-call`'s `{ t, phase, conversationId }`;
 * - `sent`: the messages the call put in the chat `{ t, text }`;
 * - `speech`: where the voice speaks `[{ from, to, words? }]`; `said`: its words (null for a recording).
 * Pure.
 */
export function readCall({ samples = [], partials = [], phases = [], sent = [], speech = [], said = null }) {
  const speechStart = speech.length ? speech[0].from : 0;
  const speechEnd = speech.length ? speech[speech.length - 1].to : 0;
  const sentAt = sent.map((m) => m.t);
  const lastSent = sentAt.length ? Math.max(...sentAt) : Infinity;
  const shown = samples.map((s) => ({ t: s.t, text: s.hearing ?? '' }));
  const words = readWords(shown, { until: Math.min(lastSent, speechEnd + 1.5), sentAt });
  const raw = readWords(partials, { until: Math.min(lastSent, speechEnd + 1.5), sentAt });
  // The longest wait for words while the voice speaks: from the first words shown to the voice's end.
  const first = shown.find((s) => wordsOf(s.text).length)?.t ?? null;
  let stall = 0;
  let stallAt = null;
  if (first !== null) {
    const marks = [...words.changes.filter((t) => t >= first), Math.min(speechEnd, lastSent)].sort((a, b) => a - b);
    for (let i = 1; i < marks.length; i++) {
      const o = overlap(marks[i - 1], marks[i], speech);
      if (o > stall) [stall, stallAt] = [o, marks[i - 1]];
    }
  }
  const gaps = partials.map((p) => p.t).filter((t) => t >= speechStart && t <= speechEnd + 0.5);
  const partialGaps = gaps.slice(1).map((t, i) => t - gaps[i]);
  // Sent before the voice was done: cut off mid-turn (a message going while words were still to come).
  // (Only with speech still to start after it: a message landing as the last words end isn't cut off.)
  const cutOff = sent.filter((m) => speech.some((sp) => sp.from > m.t + 0.05)).map((m) => ({ t: round(m.t), text: m.text, wordsStillToCome: speech.filter((s) => s.from > m.t).map((s) => s.words ?? '').join(' ').trim() || null }));
  // The chat on screen: the call's chat left (the box isn't the call's while the call's on).
  const callConv = [...phases].reverse().find((p) => p.conversationId != null)?.conversationId ?? null;
  const phaseAt = (t) => [...phases].reverse().find((p) => p.t <= t)?.phase ?? 'off';
  const offScreen = samples.filter((s) => phaseAt(s.t) !== 'off' && s.onCall === false);
  const convs = [...new Set(samples.map((s) => s.conv).filter((c) => c != null))];
  const out = {
    turns: sent.length,
    sent: sent.map((m) => ({ t: round(m.t), text: m.text })),
    speech: { start: round(speechStart), end: round(speechEnd) },
    cutOff,
    liveWords: {
      firstAfter: first === null ? null : round(first - speechStart),
      longestStall: round(stall),
      stallAt: stallAt === null ? null : round(stallAt),
      biggestJump: words.biggestJump,
      rewrites: words.rewrites,
      wipes: words.wipes,
      changes: words.changes.length,
    },
    partials: {
      count: partials.length,
      medianGap: partialGaps.length ? round([...partialGaps].sort((a, b) => a - b)[Math.floor(partialGaps.length / 2)]) : null,
      longestGap: partialGaps.length ? round(Math.max(...partialGaps)) : null,
      rewrites: raw.rewrites.length,
      wipes: raw.wipes.length,
    },
    screen: {
      callConversation: callConv,
      conversationsShown: convs,
      offScreenSamples: offScreen.length,
      offScreenFrom: offScreen.length ? round(offScreen[0].t) : null,
    },
  };
  if (said) {
    const heard = wordsOf(sent.map((m) => m.text).join(' '));
    const found = lcs(said, heard);
    const lastShown = [...shown].reverse().find((s) => wordsOf(s.text).length && s.t <= (sentAt[0] ?? Infinity));
    out.words = {
      said: said.length,
      heard: heard.length,
      recall: said.length ? round(found / said.length) : 1,
      lastWordSent: heard.includes(said[said.length - 1]),
      lastWordShown: lastShown ? wordsOf(lastShown.text).includes(said[said.length - 1]) : false,
    };
  }
  return out;
}

// ---------------------------------------------------------------- the checks

/** The checks a `call say` makes unless told otherwise (`expect.call` overrides each). */
export const CALL_DEFAULTS = {
  turns: 1,
  cutOff: false,
  recall: 0.8,
  lastWordSent: true,
  wipes: 0,
  rewrites: 1,
  longestStall: 1.2,
  biggestJump: 4,
  firstWordsWithin: 2.5,
  staysOnScreen: true,
};

/**
 * **A call's checks**: `want` (`expect.call`, laid over {@link CALL_DEFAULTS}; `null` turns one off) against
 * {@link readCall}'s answer. A recording (`words` unknown) skips the word checks. `[{ check, pass, detail? }]`.
 * Pure.
 */
export function checkCall(want, got) {
  const w = { ...CALL_DEFAULTS, ...(want ?? {}) };
  const out = [];
  const add = (check, pass, detail) => out.push({ check, pass: !!pass, ...(pass ? {} : { detail }) });
  if (!got) return [{ check: 'a call to check', pass: false, detail: 'no call yet: call say first' }];
  const lw = got.liveWords ?? {};
  if (w.turns !== null && w.turns !== undefined) {
    const ok = typeof w.turns === 'number' ? got.turns === w.turns : (w.turns.min === undefined || got.turns >= w.turns.min) && (w.turns.max === undefined || got.turns <= w.turns.max);
    add(`the call sent ${typeof w.turns === 'number' ? w.turns : JSON.stringify(w.turns)} message(s)`, ok, `it sent ${got.turns}: ${got.sent.map((m) => `${m.t}s "${m.text}"`).join(' | ') || 'nothing'}`);
  }
  if (w.cutOff === false) add('not cut off in a pause', !got.cutOff.length, got.cutOff.map((c) => `sent at ${c.t}s ("${c.text}") with "${c.wordsStillToCome}" still to say`).join(' | '));
  if (got.words) {
    if (w.recall !== null) add(`the message has ≥ ${Math.round(w.recall * 100)}% of the words said`, got.words.recall >= w.recall, `${Math.round(got.words.recall * 100)}% (${got.words.heard} heard of ${got.words.said} said)`);
    if (w.lastWordSent) add('the last word said is in the message', got.words.lastWordSent, `the message: ${got.sent.map((m) => m.text).join(' | ') || 'none'}`);
    if (w.lastWordShown) add('the last word said showed in the box', got.words.lastWordShown, 'it never showed before the message went');
  }
  if (w.wipes !== null) add(`live words never wiped mid-turn (≤ ${w.wipes})`, lw.wipes.length <= w.wipes, lw.wipes.map((x) => `${x.t}s: "${x.was}" gone`).join(' | '));
  if (w.rewrites !== null) add(`live words never taken back (≤ ${w.rewrites} rewrite)`, lw.rewrites.length <= w.rewrites, lw.rewrites.slice(0, 5).map((x) => `${x.t}s: "${x.from}" → "${x.to}"`).join(' | '));
  if (w.longestStall !== null) add(`live words never stood still over ${w.longestStall} s of speech`, lw.firstAfter !== null && lw.longestStall <= w.longestStall, lw.firstAfter === null ? 'no words ever showed' : `${lw.longestStall} s from ${lw.stallAt} s`);
  if (w.biggestJump !== null) add(`never more than ${w.biggestJump} words in at once`, lw.biggestJump <= w.biggestJump, `${lw.biggestJump} at once`);
  if (w.firstWordsWithin !== null) add(`the first words showed within ${w.firstWordsWithin} s`, lw.firstAfter !== null && lw.firstAfter <= w.firstWordsWithin, lw.firstAfter === null ? 'never' : `after ${lw.firstAfter} s`);
  if (w.staysOnScreen) {
    const sc = got.screen ?? {};
    add('the call’s chat stayed on screen', !sc.offScreenSamples && (sc.conversationsShown ?? []).length <= 1, `${sc.offScreenSamples ? `another chat showed from ${sc.offScreenFrom} s` : ''}${(sc.conversationsShown ?? []).length > 1 ? ` chats shown: ${sc.conversationsShown.join(', ')}` : ''}`.trim());
  }
  for (const p of [].concat(w.saidContains ?? [])) {
    const said = (got.voice ?? []).join(' ');
    add(`the voice said ${p}`, said.toLowerCase().includes(String(p).toLowerCase()), `it said: ${said.slice(0, 300) || 'nothing'}`);
  }
  return out;
}
