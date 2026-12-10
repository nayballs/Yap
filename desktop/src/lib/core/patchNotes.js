// Patch notes: What's new after an update (10 Dec 2026; the maintainer: "a game type changelog screen …
// every update gets this screen on the nightly … when you boot up the app it
// shows What's new"): the entries bundled with this build, as the screen
// (views/help/WhatsNew.svelte) and the "after an update" choice
// (stores/updates.svelte.js) read them. Pure: Node tests import it
// (whats-new.spec.js); the files themselves are gathered by
// lib/whatsNew/index.js.
//
// An entry is a Markdown file in lib/whatsNew/entries/, one per change people
// would notice (a PR may have several), its front matter:
//   pr       the pull request's number (what "since you last looked" counts by)
//   date     YYYY-MM-DD, the day it merged
//   kind     new | improved | fixed
//   title    a line, in plain words
//   image    optional: a file in src/assets/whats-new/
//   caption  optional: what the picture shows
// and its body a short paragraph (Markdown).

export const KINDS = [
  { id: 'new', label: 'New' },
  { id: 'improved', label: 'Improved' },
  { id: 'fixed', label: 'Fixed' },
];

/** **One entry file**: its front matter and body, or `null` when it lacks a title or a known kind. */
export function parseEntry(id, text) {
  const m = /^---\r?\n([\s\S]*?)\r?\n---\r?\n?([\s\S]*)$/.exec(String(text ?? ''));
  if (!m) return null;
  const meta = {};
  for (const line of m[1].split(/\r?\n/)) {
    const at = line.indexOf(':');
    if (at > 0) meta[line.slice(0, at).trim()] = line.slice(at + 1).trim();
  }
  const kind = String(meta.kind || '').toLowerCase();
  if (!meta.title || !KINDS.some((k) => k.id === kind)) return null;
  const pr = Number.parseInt(meta.pr, 10);
  return {
    id,
    pr: Number.isFinite(pr) ? pr : 0,
    date: /^\d{4}-\d{2}-\d{2}$/.test(meta.date || '') ? meta.date : '',
    kind,
    title: meta.title,
    image: meta.image || '',
    caption: meta.caption || '',
    body: m[2].trim(),
  };
}

/** Newest first: by day, then pull request, then name. */
export function sortEntries(entries) {
  return [...entries].sort((a, b) => b.date.localeCompare(a.date) || b.pr - a.pr || a.id.localeCompare(b.id));
}

/** The entries since pull request `seen` (`null`: all of them). */
export function since(entries, seen) {
  return seen == null ? entries : entries.filter((e) => e.pr > seen);
}

/** The newest pull request among `entries` (0: none). */
export function newestPr(entries) {
  return entries.reduce((n, e) => Math.max(n, e.pr), 0);
}

/** **Grouped by day**, newest first: `[{ date, entries }]`. */
export function byDay(entries) {
  const out = [];
  for (const e of sortEntries(entries)) {
    const last = out.at(-1);
    if (last && last.date === e.date) last.entries.push(e);
    else out.push({ date: e.date, entries: [e] });
  }
  return out;
}

/** How many of each kind: `{ new, improved, fixed }`. */
export function counts(entries) {
  const c = { new: 0, improved: 0, fixed: 0 };
  for (const e of entries) c[e.kind] += 1;
  return c;
}

/** **The version, as the hero says it**: "0.2.1-nightly.193" → `{ number: '0.2.1', build: 'Nightly build 193' }`. */
export function versionParts(version) {
  const v = String(version || '').trim();
  const m = /^(\d+(?:\.\d+)*)(?:-nightly\.(\d+))?/.exec(v);
  if (!m) return { number: v, build: '' };
  return { number: m[1], build: m[2] ? `Nightly build ${m[2]}` : 'Stable release' };
}

/** A day as people read it ("10 December 2026"), in this PC's language. */
export function dayLabel(date, locale) {
  if (!date) return '';
  const d = new Date(`${date}T12:00:00`);
  if (Number.isNaN(d.getTime())) return date;
  return d.toLocaleDateString(locale, { day: 'numeric', month: 'long', year: 'numeric' });
}

/**
 * **The release's own waveform**: `n` bar heights (0.12–1) drawn from the
 * version string, so each release has a shape of its own, as the Yap bar
 * draws a voice. The same version gives the same bars.
 */
export function waveBars(version, n = 56) {
  // FNV-1a, then mulberry32: a small, steady random from the version.
  let h = 0x811c9dc5;
  for (const ch of String(version || 'yap')) {
    h ^= ch.codePointAt(0);
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  let s = h;
  const rand = () => {
    s = (s + 0x6d2b79f5) >>> 0;
    let t = s;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  const out = [];
  let prev = 0.5;
  for (let i = 0; i < n; i++) {
    // Louder in the middle of a phrase, softer at its ends; each bar near the last, as speech moves.
    const phrase = Math.sin((Math.PI * (i + 0.5)) / n) ** 0.6;
    const next = prev * 0.45 + rand() * 0.55;
    prev = next;
    out.push(Math.round(Math.max(0.12, Math.min(1, next * phrase * 1.15)) * 1000) / 1000);
  }
  return out;
}
