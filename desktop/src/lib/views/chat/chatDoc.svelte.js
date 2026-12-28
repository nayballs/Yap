// The document panel beside Chat's conversation (desktop/src-tauri/src/chat/documents.rs):
// which document it shows, its text, the sections being written as they
// stream (`section` events), its two views and the Source box's saves,
// expanded or split, and the split's width (remembered).
//
// - A turn makes or changes a document: `document` events open the panel
//   on it (`fromTurn`), `section` events fill a placeholder as the model
//   writes it (`onSection`), and the note's own `yap-note-changed` brings
//   the text as each section lands (`onNoteChanged`).
// - Two views (2026-10-31, after Claude Code's file view): **Preview**, the
//   page to read — and, once nothing's flowing in, to edit (DocPanel's
//   editor: its changes come through `input` as Source's do) — and
//   **Source**, the markdown itself, coloured and editable — it took the
//   Edit box's place (one raw view, not two). Each
//   document's scroll is kept per view while Yap runs; a change Chat makes
//   lands with its blocks marked a moment (`landed`).
// - The person's words win: the Source box (and the page's editor) saves through
//   `chat_document_save` with the text it started from (`base`), and Rust
//   lays the person's edit over whatever Chat wrote meanwhile (documents.rs
//   `merge3`). A save that comes back while more was typed keeps the newer
//   typing and saves again from the text it was typed over.
// - Undo: the newest change, when it's Chat's (its writing, or a restore it
//   did), goes back to the version before Chat's last turn — every version
//   that turn made (`undoTarget`) — never to half of it (notes/versions.rs;
//   itself a version, so it can be undone too).
// - Copy (the whole document as Markdown) and Export as Markdown (the Notes
//   view's `note_export`): `docTools.js`, in the panel's own chunk.
// - **A workspace** (2026-10-31, find and show): the panel holds every
//   document and picture of the open conversation as tabs — its answers'
//   `documents` and `pictures`, each once, newest last, and any a turn
//   opened before its answer was kept (`extra`): the row is panelTabs.js's,
//   in the panel's chunk. One shows at a time (`showing`: the document
//   loaded here, or `picture`, a chat-images picture Chat found online:
//   DocPanel's picture tab). A tab closed (`closeTab`) leaves the row until
//   its pill opens it again; another conversation starts it afresh (`reset`).
// - **Closed stays closed** (14 Nov 2026, the maintainer: the tabs "always
//   open the same tabs each time"): the keys of the tabs closed are kept
//   with the conversation (`onclosed` → `chat_tabs_closed`, chats.rs
//   `closed_tabs`) and come back with it (`reset(closed)`). Before, they
//   lasted only until another chat was opened, and every page, picture and
//   document its answers ever showed was back in the row. A tab shown again
//   (its pill, a turn) leaves the list, and that's kept too.
// - **An agent's tab** (Yap Code, 2026-11-07): an agent Chat started (`agent` event,
//   its pill, the bar card's Open) shows in a `agent:<id>` tab (AgentTab.svelte):
//   what it's doing as it does it, and Stop, Continue, Undo. Closing the tab
//   never stops the agent.
// - **Stream-in** (2026-10-31): each section on its way to the page is
//   `live` (key → its text as it came); the panel lets it flow in at its
//   own pace (DocPanel, docStream.js), so it reads line by line instead of
//   in the bursts it comes in. A section that lands stays live as saved
//   (`settled`) until the panel has all of it shown (`release`); while a
//   turn writes, one a provider sent whole is live too.
import { invoke } from '@tauri-apps/api/core';
import { toast } from '../../ui/toast.svelte.js';
import { showSaveError } from '../../notices/saveErrors.js';
import { isPlaceholder, pendingSections } from '../../core/markdown.js';
import { sectionText } from './docSections.js';
import { saveDelay } from '../../core/typingSave.js';
// The panel's widths and the room it leaves (chatRoom.js: the rules, pure).
import { MIN_WIDTH, DEFAULT_WIDTH, THREAD_MIN, LIST_STAYS } from './chatRoom.js';

export { sectionRange } from './docSections.js';

/** The origin of the panel's saves (`yap-note-changed`): its own aren't news. */
export const PANEL_ORIGIN = 'chat-panel';

const WIDTH_KEY = 'yapChatDocWidth';
export { MIN_WIDTH, DEFAULT_WIDTH, THREAD_MIN, LIST_STAYS };

/** Where each document was scrolled to, per view (`${id}:${view}` → px), while Yap runs. */
const scrolls = new Map();

function loadWidth() {
  try {
    const w = Number(localStorage.getItem(WIDTH_KEY));
    return Number.isFinite(w) && w >= MIN_WIDTH ? w : DEFAULT_WIDTH;
  } catch {
    return DEFAULT_WIDTH;
  }
}

/** A version Chat made: its writing, or a restore it did (`restore_document`). */
function chatsOwn(v) {
  return v?.kind === 'chat' || (v?.kind === 'restored' && v?.label === 'Chat');
}

/**
 * What the panel's Undo goes back to (`versions`: the document's notes
 * versions, newest first): the version before Chat's last turn. A turn
 * writes a document a call at a time — its outline, then each section —
 * and each is a version, all marked with the turn (`turn`,
 * notes/versions.rs `in_turn`): going back one call brought the last
 * section's placeholder back ("1 section not written yet", 31 Oct 2026).
 * `null`: the newest change isn't Chat's, or that turn made the document
 * (nothing of it before). A version without a turn (an older Yap's) is a
 * turn of its own. Pure.
 */
export function undoTarget(versions) {
  const newest = versions?.[0];
  if (!chatsOwn(newest)) return null;
  let i = 1;
  if (newest.turn) while (i < versions.length && versions[i].turn === newest.turn) i++;
  return versions[i] ?? null;
}

/** A tab's key: a document's, a picture's, a page's (panelTabs.js). */
export const docKey = (id) => `doc:${id}`;
export const picKey = (id) => `pic:${id}`;
/** A page's: its address without its fragment or a trailing slash (one tab a page). */
/** An agent's tab (Yap Code: AgentTab.svelte). */
export const agentKey = (id) => `agent:${id}`;
/** A Code chat's file, its Runs and its summary (FileTab, RunsTab, SummaryTab: 15 Nov 2026). */
export const fileKey = (rel) => `file:${rel}`;
/** A spreadsheet beside the chat (SheetTab, chat/sheets/view.rs): a Code chat's file's, an attached one's, a project's. */
export const sheetKey = (src) =>
  src?.from === 'attachment' ? `sheet:att:${src.id}` : src?.from === 'project' ? `sheet:pf:${src.file}` : src?.from === 'shared' ? `sheet:sh:${src.path}` : `sheet:ws:${src?.rel}`;
/** A big project's file as Yap read it (ProjectFileTab, chat/projects/sources.rs): its tab's key, one a file. */
export const projectFileKey = (file) => `pfile:${file}`;
export const RUNS_KEY = 'runs';
export const SUMMARY_KEY = 'summary';
/** A Code chat's threads (ThreadsTab: its side chats, 28 Dec 2026). */
export const THREADS_KEY = 'threads';
/** A Code chat's Context tab (ContextTab.svelte), beside Threads as the Claude app has it. */
export const CONTEXT_KEY = 'context';
/** A page Yap keeps (chat/made/pages.rs): its tab's key. The chat's Outputs: its tab's. */
export const keptKey = (id) => `kept:${id}`;
/** An Agent panel row's own view (AgentTaskTab): by its row's key (`<agent>:<turn>`, a helper's `…:<call>`). */
export const taskKey = (rowKey) => `task:${rowKey}`;
/** A turn's changes, diffs only (ChangesTab: "View changes" under a Code chat's answer): by its agent and turn. */
export const changesKey = (agentId, n) => `changes:${agentId}:${n}`;
export const OUTPUTS_KEY = 'outputs';
export const pageKey = (url) => `page:${String(url || '').trim().replace(/#.*$/, '').replace(/\/+$/, '')}`;
/** A page tab's key: a new tab's own (`page:new:1`), else its page's. */
export const tabKeyOf = (p) => p?.tabKey || pageKey(p?.url);

/** A conversation's `closedTabs` as the row takes them: its keys, each once. Pure. */
export const closedKeys = (keys) => [...new Set((Array.isArray(keys) ? keys : []).filter((k) => typeof k === 'string' && k))];

/** `key` among `keys`, as documents.rs matches a section's key (case aside). */
const hasKey = (keys, key) => keys.some((k) => k.trim().toLowerCase() === String(key).trim().toLowerCase());

/**
 * The panel's state. `onopennote({id})`: ControlPanel's Open in Notes, as
 * the view has it now.
 */
export function createDocPanel({ onopennote = () => null, onclosed = null } = {}) {
  let open = $state(false);
  // What shows: 'doc' (the document loaded here, `id`), 'picture' or 'page'.
  let showing = $state('doc');
  /** The thread the Threads tab shows (null: its list). */
  let thread = $state(null);
  let picture = $state(null);
  // A live page beside the chat (chat/pages.rs `ShownPage`: its Page tab).
  let page = $state(null);
  // An agent beside the chat (agents.rs `AgentRef`: `{id, folder, status, mode,
  // conversation, turn?}`; its Agent tab).
  let agent = $state(null);
  let agentSeq = 0;
  // A Code chat's file beside the chat (agents/files.rs: `{rel, line, seq}`; its File tab).
  let file = $state(null);
  let fileSeq = 0;
  // A spreadsheet beside the chat (chat/sheets/view.rs: `{src, name, seq, at?}`; its Sheet tab; `at`: `{sheet, row}`
  // to open at, a project part's).
  let sheet = $state(null);
  let sheetSeq = 0;
  // A big project's file beside the chat, as Yap read it (chat/projects/sources.rs: `{project, file, name, kind, from,
  // to, at, place, section, seq}`; ProjectFileTab), at a part's place.
  let projectFile = $state(null);
  let projectFileSeq = 0;
  // A page Yap keeps beside the chat (chat/made/pages.rs: `{id, conversation, title, n?, seq}`; KeptPageTab):
  // `n` the version asked for (none: its newest), `seq` counts each time it's asked for.
  let kept = $state(null);
  let keptSeq = 0;
  // An Agent panel row's own view (15 Nov 2026: `{key, agentId, n, helper, title}`; AgentTaskTab): an agent's
  // turn, or a helper the chat's own Claude sent, as the Claude app opens a background task.
  let task = $state(null);
  // **A turn's changes** (6 Dec 2026, ChangesTab: "View changes" under a Code chat's answer, as the Claude app's):
  // `{agentId, n, title, file?, seq}` — `file` the one to go to, `seq` counts each time it's asked for.
  let changes = $state(null);
  let changesSeq = 0;
  // Each page tab as it is now (tab key → { title, url, went }): its title
  // and address as Rust says, and where the address bar last took it (a
  // tab shown again opens there). New tabs are counted for their keys.
  let pageNow = $state({});
  // The page tab Yap is acting on now (its key), and the turn's Stop.
  let acting = $state(null);
  let stopActing = null;
  // Yap's question waiting before an action on a page (a `confirm` card,
  // chat/pages/act/confirm.rs): its page tab's strip asks it too, since the
  // panel may cover the thread (a narrow window, the page expanded).
  let asking = $state(null);
  let newTabs = 0;
  // Tabs closed (their keys), and items shown that no answer has yet (a
  // turn's, before its answer is kept).
  let hidden = $state([]);
  let extra = $state([]);
  let id = $state(null);
  let title = $state('');
  let content = $state('');
  let gone = $state(false);
  let expanded = $state(false);
  // 'preview' (the page) or 'source' (the markdown, editable).
  let view = $state('preview');
  let draft = $state('');
  // The text the Source box started from, or last took in.
  let base = '';
  let dirty = false;
  let saveTimer = null;
  // When the first change not saved yet was made (core/typingSave.js).
  let unsavedSince = 0;
  let saving = null;
  // A turn is writing it now; the section on the way (its key, '' not
  // known yet); 'writing' a section or 'editing' its blocks (edit_document,
  // restore_document).
  let busy = $state(false);
  let writing = $state(null);
  let action = $state('writing');
  // Each section on its way to the page: its text as it came (key → text).
  // One that landed (`settled`) leaves when the panel has it all shown.
  let live = $state({});
  const settled = new Set();
  // The newest change is Chat's (Undo shows).
  let canUndo = $state(false);
  let width = $state(loadWidth());
  // Counts the changes that landed from outside the panel (Chat's, Undo's):
  // the page marks the blocks new since the one before.
  let landed = $state(0);

  const pending = $derived(pendingSections(content));

  // The tab showing (panelTabs.js makes the row, in the panel's chunk).
  const active = $derived(
    !open
      ? null
      : showing === 'picture'
        ? picture
          ? picKey(picture.id)
          : null
        : showing === 'page'
          ? page
            ? tabKeyOf(page)
            : null
          : showing === 'agent'
            ? agent
              ? agentKey(agent.id)
              : null
          : showing === 'file'
            ? file
              ? fileKey(file.rel)
              : null
          : showing === 'sheet'
            ? sheet
              ? sheetKey(sheet.src)
              : null
          : showing === 'runs'
            ? RUNS_KEY
          : showing === 'summary'
            ? SUMMARY_KEY
          : showing === 'threads'
            ? THREADS_KEY
          : showing === 'context'
            ? CONTEXT_KEY
          : showing === 'kept'
            ? kept
              ? keptKey(kept.id)
              : null
          : showing === 'outputs'
            ? OUTPUTS_KEY
          : showing === 'task'
            ? task
              ? taskKey(task.key)
              : null
          : showing === 'changes'
            ? changes
              ? changesKey(changes.agentId, changes.n)
              : null
          : showing === 'pfile'
            ? projectFile
              ? projectFileKey(projectFile.file)
              : null
          : id != null
            ? docKey(id)
            : null
  );

  /**
   * An item shown: in the row again, and kept for it (an answer may not
   * have it yet: a turn's, before its answer is kept).
   */
  function inRow(item) {
    if (hidden.includes(item.key)) {
      hidden = hidden.filter((k) => k !== item.key);
      keepClosed();
    }
    if (!extra.some((t) => t.key === item.key)) extra = [...extra, item];
  }

  /** The tabs closed changed: kept with the conversation, so they stay closed when it opens again. */
  function keepClosed() {
    onclosed?.([...hidden]);
  }

  /** Nothing on its way to the page any more (another document, the panel closed). */
  function stopFlow() {
    settled.clear();
    live = {};
  }

  /** The panel has all of section `key` shown: once it has landed, it leaves. */
  function release(key) {
    if (!settled.has(key)) return;
    settled.delete(key);
    live = Object.fromEntries(Object.entries(live).filter(([k]) => k !== key));
  }

  async function load() {
    const want = id;
    if (want == null) return;
    try {
      const n = await invoke('note_get', { id: want });
      if (id !== want) return;
      gone = false;
      title = n.title || '';
      // A change that came this way first (a turn's `document` event can
      // beat the note's own `yap-note-changed`): marked as it lands too.
      if (content && (n.content || '') !== content) landed += 1;
      take(n.content || '');
      refreshUndo();
    } catch {
      if (id === want) gone = true;
    }
  }

  /** The document's text now (Rust's): shown, and the Source box's too unless typing is waiting to be saved. */
  function take(text) {
    const was = content;
    content = text;
    const lines = text.split('\n');
    const waiting = (k) => lines.some((l) => isPlaceholder(l, k));
    const next = { ...live };
    let changed = false;
    // A section that landed (or was rewritten) stays live as saved until
    // the panel has it all shown — unless it changed again since it landed
    // (a later edit): then it's shown as it is now, the change marked.
    for (const k of Object.keys(live)) {
      if (waiting(k)) continue;
      const saved = sectionText(text, k, live[k]);
      if (settled.has(k) && saved === live[k]) continue;
      changed = true;
      if (saved == null || settled.has(k)) {
        delete next[k];
        settled.delete(k);
      } else {
        next[k] = saved;
        settled.add(k);
      }
    }
    // While a turn writes: a section a provider sent whole flows in too.
    if (busy) {
      for (const { key } of pendingSections(was)) {
        if (waiting(key) || hasKey(Object.keys(next), key)) continue;
        const saved = sectionText(text, key);
        if (saved == null) continue;
        next[key] = saved;
        settled.add(key);
        changed = true;
      }
    }
    if (changed) live = next;
    if (!dirty) {
      draft = text;
      base = text;
    }
  }

  /** The document's notes versions, newest first. */
  async function notesVersions(noteId) {
    return ((await invoke('note_versions', { id: noteId })) || []).filter((v) => v.field === 'notes');
  }

  async function refreshUndo() {
    const want = id;
    if (want == null) return;
    try {
      const notes = await notesVersions(want);
      if (id !== want) return;
      canUndo = undoTarget(notes) != null;
    } catch {
      canUndo = false;
    }
  }

  /** Show note `noteId` in the panel (the pill, a turn's document, its tab). */
  function show(noteId, opts = {}) {
    if (noteId == null) return;
    showing = 'doc';
    inRow({ key: docKey(noteId), kind: 'doc', id: noteId, title: opts.title ?? '' });
    if (id !== noteId) {
      flushSave();
      id = noteId;
      title = opts.title ?? '';
      content = '';
      draft = '';
      base = '';
      dirty = false;
      view = 'preview';
      stopFlow();
      gone = false;
    }
    open = true;
    load();
  }

  /**
   * Show a picture Chat found (`ShownPicture`: its pill, its tab, a turn's
   * `picture` event). The document stays as it was behind it.
   */
  function showPicture(p) {
    if (!p?.id) return;
    if (showing === 'doc') flushSave();
    inRow({ key: picKey(p.id), kind: 'picture', id: p.id, picture: p });
    picture = p;
    showing = 'picture';
    open = true;
  }

  /**
   * Show a live page beside the chat (`ShownPage`: its pill, its tab, a
   * turn's `page` event): PageTab puts the page's own webview over the tab
   * (chat/pages/view.rs). The document stays as it was behind it.
   */
  function showPage(p) {
    if (!p?.url && !p?.tabKey) return;
    if (showing === 'doc') flushSave();
    inRow({ key: tabKeyOf(p), kind: 'page', page: p });
    page = p;
    showing = 'page';
    open = true;
  }

  /**
   * Show an agent (`AgentRef`: a turn's `agent` event, its pill, its tab, the bar
   * card's Open): its Agent tab (AgentTab.svelte follows it). The document
   * stays as it was behind it.
   */
  function showAgent(ref) {
    if (!ref?.id) return;
    if (showing === 'doc') flushSave();
    const known = extra.find((t) => t.key === agentKey(ref.id))?.agent;
    // One tab an agent, whichever of its turns it opens at (`turn`: a pill's,
    // a report's; none: its newest). `seq` tells the tab it was asked again;
    // `view: 'timeline'` (the Agent panel's Open on another agent of the
    // chat) opens its timeline, this once. `auto`: opened by itself (a turn's
    // own start), not by the person — its panel opens no row.
    agentSeq += 1;
    const j = { ...known, ...ref, turn: ref.turn ?? null, view: ref.view ?? null, auto: !!ref.auto, seq: agentSeq };
    inRow({ key: agentKey(ref.id), kind: 'agent', id: ref.id, agent: j });
    extra = extra.map((t) => (t.key === agentKey(ref.id) ? { ...t, agent: j } : t));
    agent = j;
    showing = 'agent';
    open = true;
  }

  /**
   * **Show a page Yap keeps** (chat/made/pages.rs: its card, its Outputs row, a turn saving it): its tab
   * (KeptPageTab), at version `n` or its newest. The document stays as it was behind it.
   */
  function showKept(p) {
    if (!p?.id) return;
    if (showing === 'doc') flushSave();
    keptSeq += 1;
    const k = { id: p.id, conversation: p.conversation ?? null, title: p.title || '', n: p.n || 0, seq: keptSeq };
    inRow({ key: keptKey(p.id), kind: 'kept', id: p.id, title: k.title, kept: k });
    extra = extra.map((t) => (t.key === keptKey(p.id) ? { ...t, title: k.title || t.title, kept: k } : t));
    kept = k;
    showing = 'kept';
    open = true;
  }

  /**
   * **An Agent panel row's own view** (AgentTaskTab, 15 Nov 2026: a row's click, as the Claude app opens a
   * background task): `{key, agentId, n, helper?, title}` — an agent's turn, or a helper (`helper`: its call) the
   * chat's own Claude sent. One tab a row; the panel stays as it was behind it.
   */
  function showTask(ref) {
    if (!ref?.key || !ref.agentId) return;
    if (showing === 'doc') flushSave();
    const t = { key: ref.key, agentId: ref.agentId, n: ref.n ?? null, helper: ref.helper ?? null, title: ref.title || '' };
    inRow({ key: taskKey(t.key), kind: 'task', title: t.title, task: t });
    extra = extra.map((x) => (x.key === taskKey(t.key) ? { ...x, title: t.title || x.title, task: t } : x));
    task = t;
    showing = 'task';
    open = true;
  }

  /**
   * **A turn's changes, diffs only** (ChangesTab, 6 Dec 2026: "View changes" under a Code chat's answer, as the
   * Claude app's): `{agentId, n, title?, file?}` — every file the turn changed with its diff, at `file` when asked.
   * One tab a turn; the panel stays as it was behind it.
   */
  function showChanges(ref) {
    if (!ref?.agentId || !ref.n) return;
    if (showing === 'doc') flushSave();
    changesSeq += 1;
    const c = { agentId: ref.agentId, n: ref.n, title: ref.title || 'Changes', file: ref.file ?? null, seq: changesSeq };
    inRow({ key: changesKey(c.agentId, c.n), kind: 'changes', title: c.title, changes: c });
    extra = extra.map((x) => (x.key === changesKey(c.agentId, c.n) ? { ...x, title: c.title || x.title, changes: c } : x));
    changes = c;
    showing = 'changes';
    open = true;
  }

  /**
   * **A Rewind took turns away** (19 Dec 2026): the changes of agent `agentId`'s turn `from` and every later one
   * ("View changes" beside the chat) belonged to answers that aren't in the thread any more — their tabs leave the
   * row, and the panel closes if one was showing. The maintainer, after a Rewind in a ChatGPT Code chat: the diff
   * beside the chat still showed the change it had just put back.
   */
  function dropTurns(agentId, from) {
    if (!agentId || !Number.isInteger(from)) return;
    const gone = (c) => c?.agentId === agentId && Number(c.n) >= from;
    if (extra.some((t) => t.kind === 'changes' && gone(t.changes))) extra = extra.filter((t) => !(t.kind === 'changes' && gone(t.changes)));
    if (!gone(changes)) return;
    const showingIt = open && showing === 'changes';
    changes = null;
    if (showingIt) close();
  }

  /** **The chat's Outputs** (OutputsTab): every page it kept, document it wrote and file it shared. */
  function showOutputs() {
    if (showing === 'doc') flushSave();
    inRow({ key: OUTPUTS_KEY, kind: 'outputs', title: 'Outputs' });
    showing = 'outputs';
    open = true;
  }

  /** **The chat's Outputs** from the title bar's button: shown, or (showing) the panel closed, as the browser button does. */
  function toggleOutputs() {
    if (open && showing === 'outputs') {
      close();
      return;
    }
    showOutputs();
  }

  /**
   * **A Code chat's file** (`{rel, line}`: a link in an answer or a row,
   * agents/files.rs): its File tab, scrolled to the line and marked. One tab
   * a file; `seq` tells the tab it was asked again (another line). **A file
   * shared into the chat** (16 Nov 2026, its chip: sharedOpen.js) is
   * `{rel: its full path with /, shared: true, opens}`, read by
   * `chat_file_read` (chat/shares.rs) in any chat.
   */
  function showFile(ref) {
    if (!ref?.rel) return;
    if (showing === 'doc') flushSave();
    fileSeq += 1;
    const f = { rel: ref.rel, line: Number(ref.line) || null, seq: fileSeq, ...(ref.shared ? { shared: true, opens: ref.opens || '' } : {}) };
    inRow({ key: fileKey(f.rel), kind: 'file', file: f });
    extra = extra.map((t) => (t.key === fileKey(f.rel) ? { ...t, file: f } : t));
    file = f;
    showing = 'file';
    open = true;
  }

  /**
   * **A spreadsheet** (`{src, name}`: `src` a Code chat's file `{from: 'workspace', conversation, rel}` or an
   * attached one `{from: 'attachment', id}`, or a shared one `{from: 'shared', conversation, path}` (read only),
   * chat/sheets/view.rs): its Sheet tab, drawn as Excel draws it and
   * live while it changes on disk. One tab a file; `seq` tells the tab it was asked again.
   */
  function showSheet(s) {
    if (!s?.src) return;
    if (showing === 'doc') flushSave();
    sheetSeq += 1;
    const v = { src: s.src, name: s.name || '', seq: sheetSeq, at: s.at ?? null };
    const key = sheetKey(v.src);
    inRow({ key, kind: 'sheet', sheet: v });
    extra = extra.map((t) => (t.key === key ? { ...t, sheet: v } : t));
    sheet = v;
    showing = 'sheet';
    open = true;
  }

  /**
   * **A big project's file at a part's place** (a source's pill or its row under the answer, chat/projects/sources.rs:
   * `{project, file, name, kind, from, to, at, place, section}`): its tab (ProjectFileTab), the file as Yap read it,
   * read only, scrolled to the part and the part marked. One tab a file; `seq` tells it it was asked again (another
   * part). A spreadsheet's goes to the sheet view instead (`showSheet` with `at`).
   */
  function showProjectFile(ref) {
    if (!ref?.file || !ref?.project) return;
    if (showing === 'doc') flushSave();
    projectFileSeq += 1;
    const f = { ...ref, seq: projectFileSeq };
    const key = projectFileKey(f.file);
    inRow({ key, kind: 'pfile', title: f.name || '', pfile: f });
    extra = extra.map((t) => (t.key === key ? { ...t, title: f.name || t.title, pfile: f } : t));
    projectFile = f;
    showing = 'pfile';
    open = true;
  }

  /** **The Runs tab**: what ▶ Run ran in this Code chat (RunsTab.svelte). */
  function showRuns() {
    if (showing === 'doc') flushSave();
    inRow({ key: RUNS_KEY, kind: 'runs' });
    showing = 'runs';
    open = true;
  }

  /** **The summary** of a Code chat (SummaryTab.svelte): shown, or (showing) the panel closed, as the browser button does. */
  function toggleSummary() {
    if (open && showing === 'summary') {
      close();
      return;
    }
    if (showing === 'doc') flushSave();
    inRow({ key: SUMMARY_KEY, kind: 'summary' });
    showing = 'summary';
    open = true;
  }

  /**
   * **The Threads tab** (ThreadsTab.svelte): a Code chat's threads, or one of
   * them (`id`; null: the list). Shown, or (showing the list, `toggle`) the
   * panel closed, as the title bar's button does.
   */
  function showThreads(id = null, { toggle = false } = {}) {
    if (toggle && open && showing === 'threads') {
      close();
      return;
    }
    if (showing === 'doc') flushSave();
    inRow({ key: THREADS_KEY, kind: 'threads' });
    inRow({ key: CONTEXT_KEY, kind: 'context' });
    if (!toggle || id != null) thread = id;
    showing = 'threads';
    open = true;
  }

  /** **The Context tab** (a Code chat's: its workspace's instructions and files), beside Threads. */
  function showContext() {
    if (showing === 'doc') flushSave();
    inRow({ key: THREADS_KEY, kind: 'threads' });
    inRow({ key: CONTEXT_KEY, kind: 'context' });
    showing = 'context';
    open = true;
  }

  /**
   * Yap is acting on page tab `key` (a turn's `acting` event, chat/pages/act.rs):
   * its tab says "Yap is using this page", with Stop (`stop`: the turn's ■),
   * until the turn ends.
   */
  function setActing(key, stop) {
    acting = key || null;
    stopActing = stop || null;
  }

  /** Stop: the turn acting on the page stops. */
  function stopUsing() {
    stopActing?.();
  }

  /**
   * A question card as it is now (a turn's `confirm` event): waiting, its
   * page tab's strip asks it — the tab shown, should the panel be showing
   * another; answered (here, in the thread, or not in time), the strip lets
   * it go.
   */
  function setAsking(card) {
    // (A question of Chat's own model, or a document's outline, is the thread's alone: chat/cards/ask.rs, outline.rs.)
    if (card?.act === 'question' || card?.act === 'outline') return;
    if (card?.state === 'asking') {
      asking = card;
      if (open && card.key && !(showing === 'page' && tabKeyOf(page) === card.key)) showTab(card.key);
    } else if (asking && card?.id === asking.id) {
      asking = null;
    }
  }

  /** The strip's Allow once / Don't: the waiting question answered (the thread's card follows Rust's answer). */
  function answerAsking(allow) {
    const c = asking;
    if (!c) return;
    asking = null;
    invoke('chat_page_confirm', { id: c.id, allow: !!allow }).catch(() => {});
  }

  /** Page tab `key` shown (a turn's `switchTab`: the model's switch_tab). */
  function showTab(key) {
    if (!key) return;
    const item = extra.find((t) => t.key === key);
    if (item) openTab(item);
    else if (key.startsWith('page:') && !key.startsWith('page:new:')) showPage({ url: key.slice(5) });
  }

  /** The row's +: a new page tab, its address bar waiting (Claude Code's browser pane's). */
  function newPage() {
    newTabs += 1;
    showPage({ url: '', title: '', tabKey: `page:new:${newTabs}` });
  }

  /** Page tab `key` as it is now (PageTab: Rust's title and address, where the address bar took it). */
  function pageMoved(key, now) {
    if (!key) return;
    pageNow = { ...pageNow, [key]: { ...pageNow[key], ...now } };
  }

  /** A tab of the row, shown. */
  function openTab(t) {
    if (t?.kind === 'picture') showPicture(t.picture);
    else if (t?.kind === 'page') showPage(t.page);
    // (An agent's tab clicked in the row: its face, the panel — never the turn or the timeline a pill once asked for,
    // so going back and forth with a row's own view lands where the person left it.)
    else if (t?.kind === 'agent') showAgent({ ...t.agent, turn: null, view: null, auto: true });
    else if (t?.kind === 'file') showFile(t.file);
    else if (t?.kind === 'sheet') showSheet(t.sheet);
    else if (t?.kind === 'pfile') showProjectFile(t.pfile);
    else if (t?.kind === 'runs') showRuns();
    else if (t?.kind === 'summary') {
      inRow(t);
      showing = 'summary';
      open = true;
    }
    else if (t?.kind === 'threads') showThreads(thread);
    else if (t?.kind === 'context') showContext();
    else if (t?.kind === 'kept') showKept({ ...t.kept, n: 0 });
    else if (t?.kind === 'outputs') showOutputs();
    else if (t?.kind === 'task') showTask(t.task);
    else if (t?.kind === 'changes') showChanges({ ...t.changes, file: null });
    else if (t?.kind === 'doc') show(t.id, { title: t.title });
  }

  /** Every live page closes (another conversation, Chat left): their tabs open them again. */
  function closePages() {
    invoke('page_view_close_all').catch(() => {});
  }

  /**
   * A tab closed: out of the row until its pill opens it again. The one
   * showing gives way to `next` (its neighbour, panelTabs.js); the last
   * one closes the panel.
   */
  function closeTab(key, next = null) {
    if (!key || hidden.includes(key)) return;
    hidden = [...hidden, key];
    keepClosed();
    // A page closes with its tab (its webview goes).
    if (key.startsWith('page:')) {
      invoke('page_view_close', { key }).catch(() => {});
      if (pageNow[key]) pageNow = Object.fromEntries(Object.entries(pageNow).filter(([k]) => k !== key));
    }
    if (key !== active) return;
    if (next) openTab(next);
    else close();
  }

  /** A turn made or changed a document of this chat (`document` event): the panel shows it. */
  function fromTurn(ev) {
    busy = true;
    show(ev.noteId, { title: ev.title });
  }

  /** A section as it's written (`section` event). */
  function onSection(ev) {
    if (ev?.noteId == null) return;
    busy = true;
    action = 'writing';
    if (!open || id !== ev.noteId) show(ev.noteId);
    writing = ev.key ?? '';
    live = { ...live, [ev.key]: ev.text ?? '' };
    settled.delete(ev.key);
  }

  /** A tool call began (`tool` event): a section on its way, or an edit of its blocks. */
  function onTool(ev) {
    if (!open) return;
    if (ev?.name === 'write_section' || ev?.name === 'rewrite_section') {
      busy = true;
      action = 'writing';
      writing = writing ?? '';
    } else if (ev?.name === 'edit_document' || ev?.name === 'restore_document') {
      busy = true;
      action = 'editing';
      writing = '';
    }
  }

  /** The turn is over: nothing is being written; the text as saved. */
  function turnEnded() {
    // Yap isn't using a page any more (chat/pages/act.rs).
    acting = null;
    stopActing = null;
    asking = null;
    if (!busy) return;
    busy = false;
    writing = null;
    action = 'writing';
    // What's still flowing in finishes (as saved, once `load` takes it), then leaves.
    for (const k of Object.keys(live)) settled.add(k);
    if (open) load();
    else stopFlow();
  }

  /** Another window (or Chat's tools) changed a note (`yap-note-changed`). */
  function onNoteChanged(p) {
    if (!p || p.id !== id || p.origin === PANEL_ORIGIN) return;
    if (typeof p.title === 'string') title = p.title;
    if (typeof p.content === 'string') {
      // A change landed: its blocks marked a moment on the page.
      if (p.content !== content) landed += 1;
      take(p.content);
    }
    refreshUndo();
  }

  /** A note was deleted (`yap-note-deleted`): this one says so. */
  function onNoteDeleted(p) {
    const gid = p?.id ?? p;
    if (gid != null && gid === id) gone = true;
  }

  function close() {
    flushSave();
    open = false;
    expanded = false;
    view = 'preview';
    stopFlow();
  }

  /**
   * Another conversation: the panel closes, and its row starts afresh — less
   * the tabs closed in it before (`closed`: its `closedTabs`, chats.rs).
   */
  function reset(closed = []) {
    close();
    showing = 'doc';
    picture = null;
    agent = null;
    file = null;
    sheet = null;
    projectFile = null;
    kept = null;
    task = null;
    changes = null;
    thread = null;
    if (page || Object.keys(pageNow).length) closePages();
    page = null;
    pageNow = {};
    hidden = closedKeys(closed);
    extra = [];
    asking = null;
  }

  /**
   * The conversation a new chat became (the Voice Assistant carried on one):
   * its tabs closed before stay closed — the ones shown since aside.
   */
  function takeClosed(closed = []) {
    const shown = new Set(extra.map((t) => t.key));
    hidden = [...new Set([...hidden, ...closedKeys(closed).filter((k) => !shown.has(k))])];
  }

  /** Preview (the page) or Source (the markdown, editable). */
  function setView(v) {
    const next = v === 'source' ? 'source' : 'preview';
    if (next === view) return;
    if (view === 'source') flushSave();
    if (next === 'source' && !dirty) {
      draft = content;
      base = content;
    }
    view = next;
  }

  function toggleEdit() {
    setView(view === 'source' ? 'preview' : 'source');
  }

  /** Where this document was scrolled to in view `v` (0: the top). */
  function scrollFor(v = view) {
    return id == null ? 0 : (scrolls.get(`${id}:${v}`) ?? 0);
  }

  /** Keep where it's scrolled to in view `v`. */
  function keepScroll(top, v = view) {
    if (id != null) scrolls.set(`${id}:${v}`, Math.max(0, Math.round(top)));
  }

  /**
   * The Source box (or the page) changed: saved once the typing pauses, and at least every two seconds while it goes
   * on (core/typingSave.js; only a pause saved, so a crash while someone typed on lost everything since the last one:
   * 18 Nov 2026, as notes' on 16 Nov).
   */
  function input(text) {
    draft = text;
    dirty = true;
    if (saveTimer == null) unsavedSince = Date.now();
    clearTimeout(saveTimer);
    saveTimer = setTimeout(flushSave, saveDelay(unsavedSince));
  }

  /** Save what's typed now (if anything is), merged with Chat's writing in Rust. */
  function flushSave() {
    if (saveTimer == null) return saving ?? Promise.resolve();
    clearTimeout(saveTimer);
    saveTimer = null;
    if (id == null || !dirty) return Promise.resolve();
    const sent = draft;
    const from = base;
    const noteId = id;
    const run = (saving ?? Promise.resolve()).then(async () => {
      try {
        const merged = await invoke('chat_document_save', { id: noteId, base: from, content: sent, origin: PANEL_ORIGIN });
        if (id !== noteId) return;
        content = merged;
        if (draft === sent) {
          // Chat's writing meanwhile, in the box too.
          draft = merged;
          base = merged;
          dirty = false;
        } else {
          // More was typed meanwhile: the next save lays that over what's saved.
          base = sent;
          clearTimeout(saveTimer);
          saveTimer = setTimeout(flushSave, 300);
        }
        refreshUndo();
      } catch (e) {
        if (!showSaveError(e)) toast({ title: "Couldn't save the document", description: String(e), variant: 'destructive' });
      }
    });
    saving = run.finally(() => {
      if (saving === run) saving = null;
    });
    return run;
  }

  /** Undo: back to the version before Chat's last turn (itself a version). */
  async function undo() {
    if (id == null) return;
    await flushSave();
    const noteId = id;
    try {
      const target = undoTarget(await notesVersions(noteId));
      if (!target) return;
      const r = await invoke('note_version_restore', { id: noteId, n: target.n, origin: PANEL_ORIGIN });
      if (id === noteId && r?.field === 'notes') {
        dirty = false;
        landed += 1;
        take(r.text);
      }
      refreshUndo();
      toast({ kind: 'done', chip: 'Chat', title: "Chat's last change undone", description: 'It is in the document’s Version history (Open in Notes).' });
    } catch (e) {
      if (!showSaveError(e)) toast({ title: "Couldn't undo", description: String(e), variant: 'destructive' });
    }
  }

  /** Open in Notes: the note itself, in the Notes view. */
  async function openInNotes() {
    if (id == null) return;
    await flushSave();
    onopennote()?.({ id, line: null, ts: null, field: 'content' });
  }

  function setWidth(w, max = Infinity) {
    width = Math.round(Math.max(MIN_WIDTH, Math.min(w, max)));
  }

  /** The split as it is now, kept for next time (this window's convenience). */
  function keepWidth() {
    try {
      localStorage.setItem(WIDTH_KEY, String(width));
    } catch {
      /* private storage refused: the default next time */
    }
  }

  return {
    get open() { return open; },
    get showing() { return showing; },
    get picture() { return picture; },
    get page() { return page; },
    get agent() { return agent; },
    get file() { return file; },
    get sheet() { return sheet; },
    get projectFile() { return projectFile; },
    get kept() { return kept; },
    get task() { return task; },
    get changes() { return changes; },
    get pageNow() { return pageNow; },
    get extra() { return extra; },
    get hidden() { return hidden; },
    get active() { return active; },
    get id() { return id; },
    get title() { return title; },
    get content() { return content; },
    get live() { return live; },
    get streaming() { return busy || Object.keys(live).length > 0; },
    isSettled: (key) => settled.has(key),
    release,
    get pending() { return pending; },
    get gone() { return gone; },
    get expanded() { return expanded; },
    set expanded(v) { expanded = !!v; },
    get view() { return view; },
    get editing() { return view === 'source'; },
    get draft() { return draft; },
    get busy() { return busy; },
    get writing() { return writing; },
    get action() { return action; },
    get canUndo() { return canUndo; },
    get width() { return width; },
    get landed() { return landed; },
    show,
    showPicture,
    showPage,
    showAgent,
    showFile,
    showRuns,
    showSheet,
    showProjectFile,
    toggleSummary,
    showThreads,
    showContext,
    /** The thread the Threads tab shows (null: the list). */
    get thread() { return thread; },
    set thread(v) { thread = v ?? null; },
    showKept,
    showOutputs,
    showTask,
    showChanges,
    toggleOutputs,
    showTab,
    setActing,
    stopUsing,
    get acting() { return acting; },
    setAsking,
    answerAsking,
    get asking() { return asking; },
    newPage,
    pageMoved,
    closePages,
    openTab,
    closeTab,
    dropTurns,
    reset,
    takeClosed,
    fromTurn,
    onSection,
    onTool,
    turnEnded,
    onNoteChanged,
    onNoteDeleted,
    close,
    setView,
    toggleEdit,
    scrollFor,
    keepScroll,
    input,
    flushSave,
    undo,
    openInNotes,
    setWidth,
    keepWidth,
  };
}
