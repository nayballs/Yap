// **Code chats** (desktop/src-tauri/src/agents/code_chat.rs): Chat has two
// sides, flipped by the switch at the top of its list — **Chat** (plain
// conversations, as ever) and **Code** (conversations attached to one of the
// person's workspaces, where Chat hands tasks to their own Claude Code).
// The words they share and the list's grouping, pure.

/**
 * **The feature's name**, in one place (Rust's is `agents::FEATURE`): "Jobs"
 * until 7 Nov 2026, and the app's own name will change too. Never "Claude
 * Code" nor "Anthropic" anything (Anthropic's rule). Each run of the
 * person's own Claude Code is **an agent**.
 */
export const FEATURE_NAME = 'Yap Code';
/** What the UI calls a conversation attached to a workspace, and its side of Chat. */
export const CODE_NAME = 'Code';
/** What the UI calls the workspaces. */
export const WORKSPACES = 'Workspaces';

/**
 * **The Yap bar's "Claude replied" / "Agent done" card's switch** (config
 * `notifyAgents`, chat/turn/report.rs `tells`; 14 Nov 2026): its row in
 * Settings → General → Notifications and on Yap Code's page says the same,
 * in the card's own words so a search for them finds it.
 */
export const AGENT_NOTICES_LABEL = "Claude's replies and finished agents";
export const AGENT_NOTICES_DESC = `The "Claude replied" and "Agent done" cards on the Yap bar, when a ${CODE_NAME} chat's Claude replies or an agent finishes and that chat isn't in view. Questions and plans waiting for you always show.`;

/** The label on a Code chat's message box: "Code · garden-planner". */
export function codeLabel(name) {
  return name ? `${CODE_NAME} · ${name}` : CODE_NAME;
}

/** Are two paths the same folder (`\` or `/`, a trailing one, case)? */
export function samePath(a, b) {
  const norm = (p) => String(p ?? '').trim().replace(/\//g, '\\').replace(/\\+$/, '').toLowerCase();
  return !!a && !!b && norm(a) === norm(b);
}

/** Which side a conversation lives on: `chats` maps a Code chat's id to its workspace. */
export function sideOf(id, chats) {
  return id != null && chats?.[id] ? 'code' : 'chat';
}

/**
 * **The Code side's list**: Code chats grouped by workspace, each group the
 * workspace's name (its path on hover) and its chats newest first; the
 * groups by their newest chat. `collapsed` (path → true) folds a group: its
 * header stays, with how many it holds (`count`) and which (`ids`: its
 * status dot, the strongest of theirs). Only workspaces with chats.
 * `startedBy` (side chat → the chat that started it, agents/linked.rs): a side
 * chat whose starter is in the same group is one of its **threads** (28 Dec
 * 2026, the Claude app's Projects): in the Threads panel beside it, never in
 * the list ([`withoutThreads`]) — but for `open`, the conversation shown,
 * under the chat that started it ([`nestSideChats`]) while it's open as a chat.
 */
export function groupByWorkspace(conversations, chats, collapsed = {}, startedBy = {}, open = null) {
  // Newest first: by when it was last changed, then (the same second) the
  // later conversation (ids only grow).
  const newer = (a, b) => (b.updatedTs || 0) - (a.updatedTs || 0) || (b.id || 0) - (a.id || 0);
  const groups = new Map();
  for (const c of conversations ?? []) {
    const ws = chats?.[c.id];
    if (!ws?.path) continue;
    const key = ws.path.toLowerCase();
    if (!groups.has(key)) groups.set(key, { key: `ws:${ws.path}`, label: ws.name, path: ws.path, workspace: ws, items: [] });
    groups.get(key).items.push(c);
  }
  return [...groups.values()]
    .map((g) => {
      const items = nestSideChats(withoutThreads([...g.items].sort(newer), startedBy, open), startedBy);
      const folded = !!collapsed?.[g.path];
      return { key: g.key, label: g.label, path: g.path, workspace: g.workspace, collapsible: true, collapsed: folded, count: items.length, ids: items.map((c) => c.id), top: items[0], items: folded ? [] : items };
    })
    .sort((a, b) => newer(a.top, b.top) || a.label.localeCompare(b.label));
}

/**
 * **A list without its threads** (agents/threads.rs): `items` in their order,
 * less each side chat whose starter — or its starter's, and so on — is among
 * them (its thread shows in the starter's Threads panel). One whose starter
 * isn't there stays, and so does `keep` (the one shown). Pure.
 */
export function withoutThreads(items, startedBy = {}, keep = null) {
  const list = items ?? [];
  if (!startedBy || !Object.keys(startedBy).length) return list;
  const ids = new Set(list.map((c) => c.id));
  return list.filter((c) => {
    const by = startedBy[c.id];
    return c.id === keep || by == null || by === c.id || !ids.has(by);
  });
}

/**
 * **Side chats under the chat that started them** (agents/linked.rs, 7 Dec
 * 2026; the Claude app's sidebar nests a session's side sessions under it):
 * `items` in their order (newest first), each side chat moved to just after
 * its starter when that's among them, newest first there, marked `sideDepth`
 * (1, 2…, at most 3) and `startedBy`. One whose starter isn't in the list
 * stays where it was, unmarked. Pure.
 */
export function nestSideChats(items, startedBy = {}) {
  const list = items ?? [];
  if (!startedBy || !Object.keys(startedBy).length) return list;
  const ids = new Set(list.map((c) => c.id));
  const kids = new Map();
  const top = [];
  for (const c of list) {
    const by = startedBy[c.id];
    if (by != null && by !== c.id && ids.has(by)) {
      if (!kids.has(by)) kids.set(by, []);
      kids.get(by).push(c);
    } else top.push(c);
  }
  const out = [];
  const seen = new Set();
  const walk = (c, depth) => {
    if (seen.has(c.id)) return;
    seen.add(c.id);
    out.push(depth ? { ...c, sideDepth: Math.min(depth, 3), startedBy: startedBy[c.id] } : c);
    for (const k of kids.get(c.id) || []) walk(k, depth + 1);
  };
  for (const c of top) walk(c, 0);
  // (Two that started each other — never by Yap, but a hand-edited file — still show.)
  for (const c of list) walk(c, 0);
  return out;
}

/** Each kind of message from outside the person, and its blocks' tag. */
const LINKED_TAGS = { chatBrief: 'chat-brief', chatEvent: 'chat-event', prEvent: 'pr-event' };

/**
 * **A message from other Code chats, in parts** (agents/linked.rs): a side
 * chat's brief (`kind: "chatBrief"`) or what other chats sent as a turn
 * (`"chatEvent"`): each block's sender (`from`, its `title` as it was),
 * `kind` ("brief", "report", "message"), a report's `status` and its words,
 * without Yap's note to the model after them. GitHub's news about the chat's
 * pull request (`"prEvent"`, Auto-fix: agents/prs/watch.rs): `github: true`,
 * `from` null, its pull request as `title`, its `url`, `kind` "checks",
 * "conflict" or "comments". `null` for any other message. Pure.
 */
export function linkedBlocks(m) {
  const tag = LINKED_TAGS[m?.kind];
  if (!tag) return null;
  const re = new RegExp(`<${tag} ([^>]*)>\\n?([\\s\\S]*?)\\n?</${tag}>`, 'g');
  const attr = (head, k) => {
    const v = new RegExp(`${k}="([^"]*)"`).exec(head)?.[1] ?? '';
    return v.replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '"').replace(/&amp;/g, '&');
  };
  const words = (body) => body.replace(/<\\\/(chat|pr)-/g, '</$1-').trim();
  const out = [];
  for (const [, head, body] of String(m.text || '').matchAll(re)) {
    if (m.kind === 'prEvent') {
      out.push({ from: null, github: true, title: attr(head, 'pr'), url: attr(head, 'url'), kind: attr(head, 'kind') || 'comments', status: '', text: words(body) });
      continue;
    }
    const from = Number(attr(head, 'from'));
    out.push({
      from: Number.isFinite(from) ? from : null,
      title: attr(head, 'title'),
      kind: m.kind === 'chatBrief' ? 'brief' : attr(head, 'kind') || 'message',
      status: attr(head, 'status'),
      text: words(body),
    });
  }
  return out;
}

/**
 * **Where each proposed side chat's card goes** (agents/linked.rs): after
 * the turn that proposed it — the last message before the next one that
 * starts a turn (the person's, a brief or other chats' words; never an
 * agent's report marker) after the message it names (`asked`,
 * "chat:<conversation>:<index>"), else the thread's last. A Map from that
 * index to its proposals, oldest first. Pure.
 */
export function proposalsAt(messages, proposals, conversation) {
  const out = new Map();
  const list = messages ?? [];
  if (!list.length || conversation == null) return out;
  const starts = (m) => m?.role === 'user' && m.kind !== 'agentReport';
  for (const p of proposals ?? []) {
    if (p?.by !== conversation) continue;
    const at = /^chat:(\d+):(\d+)$/.exec(p.asked || '');
    let i = list.length - 1;
    if (at && Number(at[1]) === conversation) {
      const q = Math.min(Number(at[2]), list.length - 1);
      i = list.length - 1;
      for (let k = q + 1; k < list.length; k++) {
        if (starts(list[k])) {
          i = k - 1;
          break;
        }
      }
    }
    if (!out.has(i)) out.set(i, []);
    out.get(i).push(p);
  }
  for (const v of out.values()) v.sort((a, b) => (a.ts || 0) - (b.ts || 0));
  return out;
}

/** The plain conversations (the Chat side): no workspace. */
export function plainOnly(conversations, chats) {
  return (conversations ?? []).filter((c) => !chats?.[c.id]);
}

/**
 * The workspaces as the picker lists them: most recently used first (Rust's
 * order, `usedTs`), the one in use marked.
 */
export function pickerRows(workspaces, current) {
  return (workspaces ?? []).map((w) => ({ ...w, on: !!current && samePath(w.path, current.path) }));
}

// ---- an empty Code chat's greeting (CodeEmpty.svelte) ----

/** What a Code chat is for, in one line (the phone's empty Code chat, phone/web/page/link.js). */
export const CODE_INTRO = 'Ask for a change, a fix or an explanation. Agents run your own Claude Code here, and you can follow each step beside the chat.';

/**
 * **The welcome** (25 Dec 2026, after the Claude app's Projects): "Hi Sam, excited to get started on
 * garden-planner. Here are a few ways to begin." under "Work in garden-planner". `name`: About you's
 * (`aboutName`, cut as Chat's greeting cuts it: core/greeting.js `greetName`, not imported, so this module
 * stays one file the phone can load on its own); none: no "Hi".
 */
export function codeWelcome(name, workspace) {
  const one = String(name ?? '').replace(/\s+/g, ' ').trim();
  const cut = one.slice(0, 40);
  const who = one.length <= 40 ? one : (cut.lastIndexOf(' ') > 0 ? cut.slice(0, cut.lastIndexOf(' ')) : cut).trim();
  const where = String(workspace ?? '').trim() || 'this project';
  return `${who ? `Hi ${who}, excited` : 'Excited'} to get started on ${where}. Here are a few ways to begin.`;
}

/**
 * The one-tap ways to begin, the Claude app's Projects chips (its four, in its order) with an icon each: `label` on the chip, `text` into the
 * box (never sent by itself: a request here can send an agent), `icon` a key of CodeEmpty's icons.
 */
export const CODE_PROMPTS = [
  { label: 'Pick up recent work', text: 'Pick up where this project left off: look at the recent changes and tell me what is in progress.', icon: 'recent' },
  { label: 'Add a repo', text: 'Clone this repo into this folder: ', icon: 'repo' },
  { label: 'Make a plan', text: 'Make a plan for ', icon: 'plan' },
  { label: 'Use my tools', text: 'Look at the tools and MCP servers I have set up, and use them to ', icon: 'tools' },
];

/**
 * **What stands between this PC and an agent**, from Claude Code's status
 * (stores/claudePlan.svelte.js) and how agents pay (`agentsPay`): nothing (null,
 * also while it's still being looked for), or a line and its one button —
 * `install` (not on this PC), `update` (too old), `sign-in` (signed out, on
 * the plan: a key pays without a sign-in), `check` (signing in, in the
 * terminal Yap opened).
 */
export function claudeCodeHint(cc, pay = 'plan') {
  if (!cc?.loaded) return null;
  if (!cc.installed) return { state: 'missing', text: `${FEATURE_NAME} runs your own Claude Code, and it isn't on this PC yet.`, action: 'install', label: 'Install Claude Code' };
  if (cc.tooOld) {
    const version = cc.version ? `Claude Code ${cc.version}` : 'This Claude Code';
    return { state: 'old', text: `${version} is too old for ${FEATURE_NAME}: Yap needs ${cc.minVersion} or newer.`, action: 'update', label: 'How to update' };
  }
  if (cc.loggedIn || pay === 'key') return null;
  if (cc.signingIn) return { state: 'signing-in', text: 'Finish signing in to Claude Code in the terminal Yap opened.', action: 'check', label: 'Check again' };
  return { state: 'signed-out', text: "Claude Code isn't signed in on this PC yet.", action: 'sign-in', label: 'Sign in' };
}
