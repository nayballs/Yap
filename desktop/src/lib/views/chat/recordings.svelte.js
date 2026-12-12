// Screen recordings in Chat (recording.rs): a recording's frames are chat
// screenshots that name it (`video`) and their moment (`atMs`), so the box,
// the send and the models treat them as screenshots — and the page draws them
// as the one video, played from the `yapsnip` scheme (`video/<id>`, ranges).
import { convertFileSrc, invoke } from '@tauri-apps/api/core';

/** A recording's video, as its player loads it. */
export const videoSrc = (id) => convertFileSrc(`video/${id}`, 'yapsnip');

/**
 * Screenshots in the order they came, a recording's frames as one item:
 * `{ kind: 'shot', id, img }` or `{ kind: 'recording', id, frames, sheets, poster }`
 * (its frames by their moment, the first its poster; its contact sheets apart). Pure.
 */
export function groupShots(list) {
  const out = [];
  const byRec = new Map();
  for (const img of list ?? []) {
    if (img?.video) {
      let g = byRec.get(img.video);
      if (!g) {
        g = { kind: 'recording', id: img.video, frames: [], sheets: [], poster: null };
        byRec.set(img.video, g);
        out.push(g);
      }
      if (img.source === 'recording-sheet') g.sheets.push(img);
      else g.frames.push(img);
    } else if (img) {
      out.push({ kind: 'shot', id: img.id, img });
    }
  }
  for (const g of byRec.values()) {
    g.frames.sort((a, b) => (a.atMs ?? 0) - (b.atMs ?? 0));
    g.poster = g.frames[0] ?? g.sheets[0];
  }
  return out;
}

/** "0:42", "12:05": a recording's length. Pure. */
export function clock(ms) {
  const s = Math.max(0, Math.round((ms ?? 0) / 1000));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
}

// Each recording's details (its length), read once.
const metas = $state({});
const asked = new Set();

/** What was said while recording `id` (`[{ tMs, text }]`), once its details are read. */
export function saidOf(id) {
  if (id && !asked.has(id)) lengthOf(id, []);
  return metas[id]?.said ?? [];
}

/** Recording `id`'s length in ms: its file's, else its last frame's moment. */
export function lengthOf(id, frames) {
  if (id && !asked.has(id)) {
    asked.add(id);
    invoke('recording_meta', { id })
      .then((m) => {
        if (m) metas[id] = m;
      })
      .catch(() => {});
  }
  return metas[id]?.durationMs ?? Math.max(0, ...(frames ?? []).map((f) => f.atMs ?? 0));
}
