// Your ChatGPT plan's limits in this window (ai/codex/limits.rs, 19 Dec 2026):
// as the person's own Codex reports them (`codex_plan_limits`: each window's
// used percent and when it resets, the plan's kind), for Chat's usage ring
// beside the model chip on ChatGPT (views/chat/PlanUsageRing.svelte). Yap has
// no other way to read them: without Codex on this PC, there are none (and
// no ring). Asked while something shows them — when it mounts, when the
// window gets the focus back (at most once a minute), after a Codex turn —
// never on a timer.
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { fromCodexLimits } from '../core/planUsage.js';

export const chatgptLimits = $state({
  /** As PlanUsageRows takes them ({ limits }); null: no ring. */
  usage: null,
  loaded: false,
});

let watchers = 0;
let hooked = false;
const EVERY_MS = 60_000;
let askedAt = 0;

/** The limits (`fresh`: Codex asked again, when it's due). */
export async function loadChatgptLimits(fresh = false) {
  hook();
  if (fresh && Date.now() - askedAt < EVERY_MS) fresh = false;
  if (fresh) askedAt = Date.now();
  try {
    chatgptLimits.usage = fromCodexLimits(await invoke('codex_plan_limits', { fresh }));
    chatgptLimits.loaded = true;
  } catch {
    /* not in Tauri */
  }
}

function hook() {
  if (hooked || typeof window === 'undefined') return;
  hooked = true;
  window.addEventListener('focus', () => {
    if (watchers > 0) loadChatgptLimits(true);
  });
  // A Codex turn over: its numbers moved (Rust kept what the turn heard).
  listen('yap-agent', (e) => {
    if (watchers > 0 && /^(done|failed|stopped)$/.test(e.payload?.status ?? '')) loadChatgptLimits(false);
  }).catch(() => {});
}

/** Something that shows them mounted: asked now, and on each focus while it's up. Its undo. */
export function watchChatgptLimits() {
  watchers += 1;
  loadChatgptLimits(true);
  let done = false;
  return () => {
    if (!done) watchers -= 1;
    done = true;
  };
}
