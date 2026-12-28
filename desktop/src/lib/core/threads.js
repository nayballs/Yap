// **A Code chat's threads** (agents/threads.rs, views/chat/ThreadsTab.svelte;
// the Claude app's Projects as the model): its side chats, in the panel beside
// it, grouped by where each stands. Pure.
import { linkedBlocks } from './codeChats.js';
import { modelLabel } from './agents.js';

/** The groups, in the panel's order, and their headers (the Claude app's words). */
export const THREAD_GROUPS = [
  { state: 'waiting', label: 'Waiting on you' },
  { state: 'working', label: 'Working' },
  { state: 'idle', label: 'Idle' },
  { state: 'done', label: 'Resolved' },
];

/**
 * **The threads in groups** (`code_threads_list`'s rows): only the groups
 * that have any, each newest first; `query` keeps those whose title or line
 * has every word of it.
 */
export function threadGroups(threads, query = '') {
  const words = String(query || '').toLowerCase().split(/\s+/).filter(Boolean);
  const hit = (t) => {
    const hay = `${t.title || ''} ${t.line || ''} ${t.branch || ''}`.toLowerCase();
    return words.every((w) => hay.includes(w));
  };
  const list = (threads ?? []).filter(hit);
  return THREAD_GROUPS.map((g) => ({ ...g, items: list.filter((t) => t.state === g.state).sort((a, b) => (b.updatedTs || 0) - (a.updatedTs || 0)) })).filter((g) => g.items.length);
}

/** How many threads wait on the person. */
export const waitingCount = (threads) => (threads ?? []).filter((t) => t.state === 'waiting').length;

/** A row's age, as the Claude app's: "now", "5m", "3h", "2d". */
export function shortAge(secs, now = Date.now() / 1000) {
  const d = Math.max(0, now - (secs || 0));
  if (d < 60) return 'now';
  if (d < 3600) return `${Math.floor(d / 60)}m`;
  if (d < 86400) return `${Math.floor(d / 3600)}h`;
  return `${Math.floor(d / 86400)}d`;
}

/** A thread's checklist count ("5/8"), or '' with none. */
export const checklistCount = (t) => (t?.total ? `${t.done}/${t.total}` : '');

/** A thread's model as its chip names it: "Opus 5.5", "gpt-5.5", else its engine. */
export function threadModel(t) {
  const id = String(t?.model || '');
  if (!id) return t?.engine || '';
  return modelLabel(id).replace(/^Claude /, '');
}

/**
 * **A thread's conversation as the panel shows it** (`chat_get`'s
 * messages): the person's words and the workspace chat's (a brief, its
 * messages) as bubbles on the right, its Claude's answers as text. Each:
 * `{ i, who: 'me' | 'chat' | 'claude', text, from? }` (`from`: the chat that
 * sent it, by its title). An agent's report marker, an empty answer and
 * Yap's own notes to the model are left out.
 */
export function threadMessages(messages) {
  const out = [];
  (messages ?? []).forEach((m, i) => {
    if (!m) return;
    if (m.role === 'assistant') {
      const text = String(m.text || '').trim();
      if (text) out.push({ i, who: 'claude', text });
      return;
    }
    if (m.role !== 'user' || m.kind === 'agentReport') return;
    const blocks = linkedBlocks(m);
    if (blocks) {
      for (const b of blocks) {
        if (b.text) out.push({ i, who: b.github ? 'github' : 'chat', text: b.text, from: b.title || '', fromId: b.from ?? null, kind: b.kind });
      }
      return;
    }
    const text = String(m.text || '').trim();
    if (text) out.push({ i, who: 'me', text });
  });
  return out;
}

/**
 * **A thread's artifacts strip** (the Claude app's chips above a thread's reply box), from its outputs
 * (views/chat/outputs.js `outputItems` rows): its pages and documents, then the pictures it shared. One of a kind
 * is named on its chip; several are one chip with their count ("3 documents", "3 images"). Pure.
 */
export function artifactsOf(outputs) {
  const list = Array.isArray(outputs) ? outputs : [];
  const docs = list.filter((it) => it?.kind === 'page' || it?.kind === 'doc');
  const pics = list.filter((it) => it?.kind === 'shared' && it.picture);
  const out = [];
  if (docs.length) out.push({ kind: 'doc', items: docs, words: docs.length === 1 ? docs[0].name : `${docs.length} documents` });
  if (pics.length) out.push({ kind: 'image', items: pics, words: pics.length === 1 ? '1 image' : `${pics.length} images` });
  return out;
}
