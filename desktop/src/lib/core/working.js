// **What's at work, in a few words** (the Yap bar's line, bar/Overlay.svelte,
// and core/agents.js `runningLine`): agents sent out, and Code chats at work
// on the person's own words (agents/direct.rs) — the chat's own Claude, as
// Claude Code's own app has its session, never "an agent" (14 Nov 2026).
// Its own small module: the bar's chunk stays small. Pure.

/** The providers Yap's own harness works on, by name (agents/harness.rs `who`). */
const WORKERS = { chatgpt: 'ChatGPT', openai: 'ChatGPT', gemini: 'Gemini', groq: 'Groq', openrouter: 'OpenRouter', anthropic: 'Claude' };

/**
 * **Who works a Code chat's agent** (19 Dec 2026), as the bar names it: "Claude" for Claude Code, the provider's
 * name for Yap's own harness (`engine: "yap"`: "ChatGPT").
 */
export function workerName(agent) {
  if (agent?.engine !== 'yap') return 'Claude';
  return WORKERS[agent?.provider] ?? 'Your model';
}

/**
 * "1 agent working", "3 agents working", "Claude is working", "Claude and 1 agent working"; '' for nothing.
 * `who`: who works each chat at work (agents/store.rs `live_workers`, 19 Dec 2026) — "Claude", or the model of
 * Yap's own harness: "ChatGPT is working", "Claude and ChatGPT are working". None said: Claude.
 */
export function workingLine(agents = 0, chats = 0, who = []) {
  const n = Math.max(0, Number(agents) || 0);
  const c = Math.max(0, Number(chats) || 0);
  const sent = n === 1 ? '1 agent' : `${n} agents`;
  if (!c) return n ? `${sent} working` : '';
  const names = [...new Set((Array.isArray(who) ? who : []).filter((w) => typeof w === 'string' && w.trim()))];
  const named = names.length ? names : ['Claude'];
  const them = named.length === 1 ? named[0] : `${named.slice(0, -1).join(', ')} and ${named.at(-1)}`;
  if (n) return `${them} and ${sent} working`;
  if (named.length > 1) return `${them} are working`;
  return c === 1 ? `${them} is working` : `${them} is working in ${c} chats`;
}
