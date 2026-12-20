// **Models together** (agents/together.rs, 20 Dec 2026, experimental): the models in the Code chat shown — who's in
// it, their roles, who the next message goes to, who can be added — from Rust's `together_get`, read again when the
// chat changes, when its models change (`yap-together`), when an answer comes (who spoke last moves the next chip)
// and when Settings are saved (the switch). One store for the window: the box's row (TogetherRow) and the answers'
// labels (ChatThread) read the same.
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

/** A member's mark (ProviderMark's icon): Claude's own, and OpenAI's for ChatGPT. */
export const markOf = (key) => (key === 'chatgpt' ? 'openai' : 'claude');

/** The member an answer by `provider` is (Claude on a key counts as Claude). Pure. */
export function memberOfProvider(provider) {
  if (provider === 'claude-plan' || provider === 'anthropic') return 'claude';
  if (provider === 'chatgpt') return 'chatgpt';
  return null;
}

/** A member's name by its key. Pure. */
export const nameOf = (key) => (key === 'chatgpt' ? 'ChatGPT' : 'Claude');

/**
 * **The check answer `i` is** (agents/together.rs `together_check`): Yap's line "Claude is checking ChatGPT's last
 * turn" before it (past its report marker), its line `{at, kind: 'check', by, of}` when `by` is `key`, else null. Pure.
 */
export function checkLineFor(state, messages, i, key) {
  for (let j = i - 1; j >= 0; j--) {
    const m = messages[j];
    if (m?.kind === 'agentReport') continue;
    if (m?.kind !== 'together') return null;
    const line = (state?.lines || []).find((l) => l.at === j);
    return line?.kind === 'check' && line.by === key ? line : null;
  }
  return null;
}

/**
 * The label above an answer in a chat with models together: `{key, name, role, checked}` (`checked`: the name of the
 * model whose turn it checked), else null. Pure.
 */
export function speakerOf(state, message, messages = null, i = -1) {
  if (!state?.active || message?.role !== 'assistant' || message?.kind) return null;
  const key = memberOfProvider(message?.model?.provider);
  const m = key ? state.members.find((x) => x.key === key) : null;
  if (!m) return null;
  const check = messages ? checkLineFor(state, messages, i, m.key) : null;
  return { key: m.key, name: m.name, role: m.role || '', checked: check ? nameOf(check.of) : '' };
}

const AGREED = /<agreed>([\s\S]*?)(?:<\/agreed>|$)/i;

/** **The agreed plan** at the end of a talk's message (`<agreed>…</agreed>`, together.rs `agreed_plan`): its points, else null. Pure. */
export function agreedPlan(text) {
  const hit = AGREED.exec(String(text || ''));
  if (!hit) return null;
  return hit[1]
    .split('\n')
    .map((l) => l.trim().replace(/^([-*•]|\d+[.)])\s*/, '').trim())
    .filter(Boolean);
}

/** The message's words without its agreed plan's block (the plan is drawn as a card under them). Pure. */
export const withoutAgreed = (text) => String(text || '').replace(AGREED, '').trim();

/** The model that builds an agreed plan first: one whose role says it builds, else the one that wrote the plan. Pure. */
export function builders(members, writer) {
  const builds = (m) => /build|code|implement|develop|program/i.test(m.role || '');
  return [...(members || [])].sort((a, b) => Number(builds(b)) - Number(builds(a)) || Number(b.key === writer) - Number(a.key === writer));
}

function createTogether() {
  let conversation = $state(null);
  let state = $state(null);
  let busy = $state(false);
  let error = $state('');
  let started = false;
  let asked = 0;

  async function load(id = conversation) {
    const n = ++asked;
    if (id == null) {
      state = null;
      return;
    }
    try {
      const s = await invoke('together_get', { conversation: id });
      if (n === asked && id === conversation) state = s;
    } catch {
      if (n === asked) state = null;
    }
  }

  function start() {
    if (started) return;
    started = true;
    const reload = () => load();
    listen('yap-together', (e) => {
      if (e.payload?.conversation === conversation) load();
    });
    listen('yap-config-saved', reload);
    window.addEventListener('yap-config-patched', reload);
    // (Who spoke last moves the "next" chip: an answer in this chat.)
    listen('yap-agent-report', (e) => {
      if (e.payload?.conversation === conversation) load();
    });
  }

  /** Follow Code chat `id` (null: none). */
  function follow(id) {
    start();
    if (id === conversation) return;
    conversation = id;
    state = null;
    error = '';
    load(id);
  }

  async function call(command, args) {
    if (conversation == null) return;
    busy = true;
    error = '';
    try {
      state = await invoke(command, { conversation, ...args });
    } catch (e) {
      error = String(e?.message || e);
    } finally {
      busy = false;
    }
  }

  return {
    get state() {
      return state;
    },
    get conversation() {
      return conversation;
    },
    get busy() {
      return busy;
    },
    get error() {
      return error;
    },
    follow,
    load,
    add: (key) => call('together_add', { key }),
    remove: (key) => call('together_remove', { key }),
    setRole: (key, role) => call('together_role', { key, role }),
    pick: (key) => call('together_pick', { key }),
    check: (key) => call('together_check', { key }),
    stop: () => call('together_stop', {}),
  };
}

export const together = createTogether();
