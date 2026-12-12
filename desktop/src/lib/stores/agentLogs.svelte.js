// **Agents' logs for the thread** (views/chat/AgentWork.svelte): each watched
// agent's `yap-agent` events, oldest first — read once (`agent_get`, as its
// tab reads them) and kept in step with the app-wide event from then on. The
// agents store (agents.svelte.js) keeps each agent's record and the line it's
// on, never its log; the Agent tab keeps the open agent's for itself. A Code
// chat's thread shows what its agents said and did as they work (11 Nov
// 2026), so their logs are kept here, for as long as the window lives.
//
// **Its words as they're written** (12 Nov 2026, `saying`): the message an
// agent is writing now, so far (`yap-agent-saying`, agents/runner.rs: many
// times a second, to the page only, never a line of its log). Let go once
// the message is whole (its `said` line, its final words), it moves on to a
// step, or it's over (core/agentNow.js `sayingOver`) — in the same change that
// puts that line in its log (`gather`), never before it: let go at once, the
// words were gone for the 60 ms the line waited to join, and the reply blinked
// out for two frames, the thread jumping 180 px (12 Dec 2026, the
// maintainer's recording). An agent whose log isn't kept here lets go at once.
//
// **A long chat stays quick** (6 Dec 2026; the maintainer's Code chat of 778
// messages and ~37 MB of logs lagged, and the working line never showed until
// the answer did):
// - **The logs aren't reactive proxies** (`$state.raw`): a log of tens of
//   thousands of events is read whole by `turnsOf`, and every event read
//   through a proxy was a trap or two; a log is an ordinary array, replaced as
//   it grows (`agentLogs.by` itself is replaced, so what reads it follows).
// - **Events gathered a moment** (`GATHER_MS`): an agent at work sends many a
//   second; they join its log together, a few times a second, so the thread
//   is worked out a few times a second, never once per event.
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { sayingOver } from '../core/agentNow.js';

/** Agent id → its events (never proxied). Absent until read. */
let logs = $state.raw({});
/** Agent id → `{turn, text}`: the message it's writing now, so far. */
const saying = $state({});

export const agentLogs = {
  /** Agent id → its events. Absent until read. */
  get by() {
    return logs;
  },
  /** Agent id → `{turn, text}`: the message it's writing now, so far. */
  get saying() {
    return saying;
  },
};

/** How long events wait to join their logs together (ms). */
export const GATHER_MS = 60;

let hearingWords = false;
/** Follow what agents write as they write it (once per window: asking again does nothing). */
export function watchSaying() {
  if (hearingWords) return;
  hearingWords = true;
  listen('yap-agent-saying', (e) => {
    const p = e.payload;
    if (p?.id && typeof p.text === 'string') saying[p.id] = { turn: Number(p.turn) || 0, text: p.text };
  }).catch(() => {});
  listen('yap-agent', (e) => {
    const ev = e.payload;
    // (A watched agent's: when that line joins its log, `gather`.)
    const w = ev?.id ? watched.get(ev.id) : null;
    if (ev?.id && saying[ev.id] && sayingOver(ev) && (!w || w.loading)) delete saying[ev.id];
  }).catch(() => {});
}

/** id → `{loading, heard}`: events heard while its log is being read wait in `heard`. */
const watched = new Map();
let listening = false;

/** What a turn has used so far (agents/usage.rs) is its note's, never a line of the log. */
const usageOnly = (ev) => !!ev.usage && !ev.step && !ev.now && !ev.text && !ev.todos && !ev.said && typeof ev.cost !== 'number';

/** Events heard since the last gathering (agent id → events, in order). */
const pending = new Map();
let gatherTimer = null;

/**
 * **Every event heard so far in its log, now** (not `GATHER_MS` later): for what must place itself by the latest
 * of a log — a card asking before acting goes with the part of the turn it asked in (chatState's `agentConfirms`).
 */
export function gatherNow() {
  if (gatherTimer) clearTimeout(gatherTimer);
  gather();
}

/** Every event waiting joins its log, all logs in one change. */
function gather() {
  gatherTimer = null;
  if (!pending.size) return;
  const next = { ...logs };
  const over = [];
  for (const [id, evs] of pending) {
    next[id] = [...(next[id] || []), ...evs];
    if (saying[id] && evs.some(sayingOver)) over.push(id);
  }
  pending.clear();
  logs = next;
  // Its words as they were written go with the line that has them whole, in this one change.
  for (const id of over) delete saying[id];
}

function onAgent(ev) {
  const w = ev?.id ? watched.get(ev.id) : null;
  if (!w || usageOnly(ev)) return;
  if (w.loading) {
    w.heard.push(ev);
    return;
  }
  const list = pending.get(ev.id);
  if (list) list.push(ev);
  else pending.set(ev.id, [ev]);
  gatherTimer ??= setTimeout(gather, GATHER_MS);
}

/** Keep agent `id`'s log from now on (once: asking again does nothing). */
export function watchAgentLog(id) {
  if (!id || watched.has(id)) return;
  const w = { loading: true, heard: [] };
  watched.set(id, w);
  if (!listening) {
    listening = true;
    listen('yap-agent', (e) => onAgent(e.payload)).catch(() => {});
  }
  invoke('agent_get', { id })
    .then((r) => {
      // (An event heard while it was read may be in what was read too.)
      const saved = r?.log || [];
      const tail = new Set(saved.slice(-50).map((e) => JSON.stringify(e)));
      logs = { ...logs, [id]: [...saved, ...w.heard.filter((e) => !tail.has(JSON.stringify(e)))] };
    })
    .catch(() => {
      logs = { ...logs, [id]: [...w.heard] };
    })
    .finally(() => {
      w.loading = false;
      w.heard = [];
    });
}
