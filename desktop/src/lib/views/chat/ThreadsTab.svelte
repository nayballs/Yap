<script>
  // **A Code chat's threads** (28 Dec 2026, the Claude app's Projects as the
  // model: its Threads panel beside the project chat). The chats this chat's
  // Claude started (agents/linked.rs `start_chat`, agents/threads.rs), never in
  // the conversation list: here, grouped by where each stands — Waiting on
  // you, Working, Idle, Resolved — each row its state's ring, title, age, the
  // step it's on or its last words' first line, its checklist ("5/8") and
  // branch. Search threads narrows them.
  //
  // **One opened** (`doc.thread`): ‹ its title and ⋯ (Open as a chat, Mark
  // resolved / Reopen), its conversation (the person's and the workspace
  // chat's words as bubbles, its Claude's as text), its checklist card, the
  // line it's working on, what it waits on the person for (its cards: a step
  // to allow, a plan, a question's options — AgentApprove, answered here as in
  // its own chat), then **Reply in thread**: the person's words go to
  // its Claude as their own message (`chat_send` to that conversation, as
  // typed in it), its model and effort under the box.
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import { onMount, tick, untrack } from 'svelte';
  import { renderMarkdown } from '../../core/markdown.js';
  import { streamCall } from '../../core/streaming.js';
  import { threadGroups, threadMessages, shortAge, checklistCount, threadModel, waitingCount, artifactsOf } from '../../core/threads.js';
  import { chatThreads } from '../../stores/chatThreads.svelte.js';
  import { agents } from '../../stores/agents.svelte.js';
  import { isLive } from '../../core/agentNow.js';
  import { ctxPercent } from '../../core/agentPanel.js';
  import { outputItems } from './outputs.js';
  import { openOutput } from './outputsOpen.js';
  import { made } from './made.svelte.js';
  import { openContextMenu } from '../../ui/contextMenu.svelte.js';
  import { CodeMenu, CommandPicker, serverRows, serverName } from './codeMenu.svelte.js';
  import CommandMenu from './CommandMenu.svelte';
  import FileChip from './FileChip.svelte';
  import { toast } from '../../ui/toast.svelte.js';

  /** `doc`: the panel's state; `conversationId`: the workspace chat; `onopen(id)`: show a thread as a chat. */
  let { doc, narrow = false, conversationId = null, onopen = () => {} } = $props();

  let threads = $state([]);
  let loaded = $state(false);
  let query = $state('');
  let folded = $state({});
  let now = $state(Date.now() / 1000);
  /** The open thread's conversation, as `chat_get` gives it. */
  let conv = $state(null);
  let reply = $state('');
  let sending = $state(false);
  let failed = $state('');
  let menuOpen = $state(false);
  let showAllTodos = $state(false);
  let bodyEl = $state(null);
  let boxEl = $state(null);
  /** Search threads' filter: one group only (its state), or all. */
  let only = $state(null);
  let filterOpen = $state(false);
  /** Each thread's pull request once it has one (`gh`, agents/prs.rs), by id: `{ number, state }`. */
  let prs = $state({});
  let stopping = $state(false);
  /** **The workspace's memory** (agents/workspace_memory.rs): open, its files, the one being edited and its words. */
  let mem = $state({ open: false, files: [], file: null, text: '', saved: '', fresh: false, sure: false, failed: '' });

  const open = $derived(doc.thread != null ? (threads.find((t) => t.id === doc.thread) ?? null) : null);
  const groups = $derived(threadGroups(threads, query).filter((g) => only == null || g.state === only));
  const shown = $derived(threadMessages(conv?.messages));
  const todos = $derived(open?.todos ?? []);
  /** The step the open thread's Claude is on right now (its live agent's latest: "Running a command"), else its checklist's. */
  const stepOf = (id) => {
    const live = id == null ? null : agents.list.find((a) => a.conversation === id && isLive(a.status));
    return (live && agents.steps[live.id]) || '';
  };
  const liveStep = $derived(stepOf(doc.thread));
  /** How full the open thread's session is: its latest turn that counted (the Claude app's ring under the box), or null. */
  const ctxPct = $derived.by(() => {
    if (doc.thread == null) return null;
    for (const a of agents.list.filter((x) => x.conversation === doc.thread)) {
      const t = [...(a.turnList || [])].reverse().find((x) => x.usage);
      const p = t ? ctxPercent(t.usage) : null;
      if (p != null) return p;
    }
    return null;
  });
  const RING = 2 * Math.PI * 6;
  /** What the open thread's Claude waits on the person for: a step to allow, a plan, a question (its decision card). */
  const asks = $derived(doc.thread == null ? [] : agents.approvals.filter((a) => a.conversation === doc.thread));
  // Five at most until Show more, the step in progress always among them (the ones before it make way).
  const todosShown = $derived.by(() => {
    if (showAllTodos || todos.length <= 5) return todos;
    const at = todos.findIndex((t) => t.status === 'in_progress');
    const from = at < 5 ? 0 : Math.min(at - 3, todos.length - 5);
    return todos.slice(from, from + 5);
  });

  async function load() {
    const id = conversationId;
    if (id == null) {
      threads = [];
      return;
    }
    try {
      const rows = await invoke('code_threads_list', { conversation: id });
      if (id !== conversationId) return;
      threads = Array.isArray(rows) ? rows : [];
    } catch {
      /* keep the last */
    }
    loaded = true;
    loadPrs();
  }

  // A thread on its own branch: its pull request, once there is one (the
  // Claude app's #N chip), else its branch. Asked again at most each minute.
  const prAsked = new Map();
  function loadPrs() {
    const at = Date.now();
    for (const t of threads) {
      if (!t.branch || at - (prAsked.get(t.id) ?? 0) < 60_000) continue;
      prAsked.set(t.id, at);
      invoke('code_chat_pull_requests', { conversation: t.id })
        .then((r) => {
          const pr = r?.status === 'ok' && r.branch === t.branch ? r.list?.[0] : null;
          prs = { ...prs, [t.id]: pr ? { number: pr.number, state: pr.state, title: pr.title } : null };
        })
        .catch(() => {});
    }
  }

  async function loadThread() {
    const id = doc.thread;
    if (id == null) {
      conv = null;
      return;
    }
    try {
      const c = await invoke('chat_get', { id });
      if (id !== doc.thread) return;
      const atEnd = !bodyEl || bodyEl.scrollHeight - bodyEl.scrollTop - bodyEl.clientHeight < 60;
      conv = c;
      if (!made.of(id).length) made.load(id);
      if (atEnd) tick().then(() => bodyEl && (bodyEl.scrollTop = bodyEl.scrollHeight));
    } catch {
      conv = null;
    }
  }

  // Each change heard reads them again (a moment later: several come together).
  let soon = null;
  function again() {
    clearTimeout(soon);
    soon = setTimeout(() => {
      load();
      loadThread();
    }, 250);
  }

  $effect(() => {
    void conversationId;
    untrack(() => {
      loaded = false;
      load();
    });
  });
  $effect(() => {
    void doc.thread;
    untrack(() => {
      conv = null;
      menuOpen = false;
      failed = '';
      showAllTodos = false;
      loadThread();
    });
  });
  // The title bar's dot: how many wait on the person.
  $effect(() => {
    chatThreads.waiting = waitingCount(threads);
  });

  onMount(() => {
    const t = setInterval(() => (now = Date.now() / 1000), 30_000);
    const uns = [listen('yap-code-links', again), listen('yap-agent', again), listen('yap-code-chat', again)];
    return () => {
      clearInterval(t);
      clearTimeout(soon);
      uns.forEach((u) => u.then((f) => f()).catch(() => {}));
    };
  });

  /** **Reply in thread**: the person's words to its Claude, as typed in it. */
  // **The reply box's +** (28 Dec 2026, as the Claude app's thread box): Add files or photos (Ctrl+U), Slash commands,
  // Connectors ›, Work in a local folder ›. The thread's own lists (codeMenu.svelte.js: what its Claude Code offers,
  // its servers off and its added folders); its "/" list as a Code chat's box has it.
  const threadMenu = new CodeMenu();
  const commands = new CommandPicker(threadMenu);
  commands.setOn(true);
  $effect(() => {
    const id = open?.id ?? null;
    untrack(() => {
      threadMenu.follow(id, null);
      if (id != null) threadMenu.load();
    });
  });
  $effect(() => commands.update(reply));
  onMount(() => () => threadMenu.destroy());
  /** Files attached to the reply (chat/attachments.rs, as Chat's box keeps them), sent with it. */
  let attached = $state([]);

  function pickCommand(c) {
    if (!c?.name) return;
    const rest = reply.replace(/^\s*\/[^\s]*\s*/, '').trimStart();
    reply = `/${c.name} ${rest}`;
    commands.close();
    tick().then(() => {
      boxEl?.focus();
      const at = `/${c.name} `.length;
      boxEl?.setSelectionRange?.(at, at);
    });
  }

  async function attachFiles(paths) {
    const list = (paths || []).filter(Boolean);
    if (!list.length) return;
    try {
      const got = await invoke('chat_files_add', { paths: list, room: Math.max(0, 20 - attached.length), budget: null });
      const fresh = (got?.files || []).filter((f) => f?.id && !attached.some((x) => x.id === f.id));
      attached = [...attached, ...fresh];
      if (got?.skipped?.length) toast({ title: got.skipped.length === 1 ? "That file wasn't attached" : `${got.skipped.length} files weren't attached`, description: got.skipped.map((x) => x?.why || x?.name || '').filter(Boolean).join('; '), chip: 'Chat' });
    } catch (e) {
      toast({ title: "Couldn't attach the files", description: String(e?.message ?? e), variant: 'destructive' });
    }
    boxEl?.focus();
  }
  /** Add files or photos: Windows' picker, several at once (a test run: its own picker, as Chat's box). */
  async function pickFiles() {
    if (typeof window.__yapTestPickFiles === 'function') return attachFiles((await window.__yapTestPickFiles()) || []);
    try {
      const { open: openDialog } = await import('@tauri-apps/plugin-dialog');
      const picked = await openDialog({ multiple: true, title: 'Add files or photos to your reply' });
      await attachFiles(Array.isArray(picked) ? picked : picked ? [picked] : []);
    } catch (e) {
      toast({ title: "Couldn't open the file picker", description: String(e?.message ?? e), variant: 'destructive' });
    }
  }
  function unattach(f) {
    attached = attached.filter((x) => x.id !== f.id);
    invoke('chat_attachment_remove', { id: f.id }).catch(() => {});
  }

  function plusItems() {
    const servers = serverRows(threadMenu.offered, threadMenu.serversOff);
    const connectors = servers.length
      ? servers.map((sv) => ({ label: serverName(sv), checked: sv.on, toggle: true, onselect: () => threadMenu.setServer(sv.name, !sv.on) }))
      : [{ note: threadMenu.loaded ? 'No connectors in this workspace' : 'Looking…' }];
    const folders = [
      ...threadMenu.folders.map((f) => ({ label: f.name || f.path, checked: true, toggle: true, onselect: () => threadMenu.removeFolder(f.path) })),
      ...(threadMenu.folders.length ? [{ separator: true }] : []),
      { label: 'Add folder…', icon: 'plus', onselect: () => threadMenu.addFolder() },
    ];
    return [
      { label: 'Add files or photos', icon: 'clip', hint: 'Ctrl+U', onselect: pickFiles },
      {
        label: 'Slash commands',
        icon: 'slash',
        onselect: () => {
          if (!reply.startsWith('/')) reply = `/${reply}`;
          tick().then(() => {
            boxEl?.focus();
            boxEl?.setSelectionRange?.(1, 1);
          });
        },
      },
      { label: 'Connectors', icon: 'grid', items: connectors },
      { label: 'Work in a local folder', icon: 'laptop', items: folders },
    ];
  }
  function plusMenu(e) {
    if (!threadMenu.loaded) threadMenu.load();
    openContextMenu(e, plusItems(), { label: 'Add to your reply' });
  }

  async function send() {
    const text = reply.trim();
    const id = doc.thread;
    if (!text || id == null || sending) return;
    sending = true;
    failed = '';
    try {
      const files = attached.map((f) => f.id);
      const call = streamCall('chat_send', { conversationId: id, text, ...(files.length ? { files } : {}) }, () => {});
      reply = '';
      attached = [];
      await call.promise;
    } catch (e) {
      failed = String(e?.message || e || 'It couldn’t be sent.');
      if (!reply) reply = text;
    } finally {
      sending = false;
      again();
    }
  }

  async function memLoad() {
    if (conversationId == null) return;
    try {
      mem.files = (await invoke('code_memory_list', { conversation: conversationId })) || [];
    } catch (e) {
      mem.files = [];
      mem.failed = String(e?.message || e || '');
    }
  }
  function memShow(on) {
    mem = { open: on, files: mem.files, file: null, text: '', saved: '', fresh: false, sure: false, failed: '' };
    if (on) memLoad();
  }
  async function memEdit(file) {
    mem.failed = '';
    mem.sure = false;
    mem.saved = '';
    mem.fresh = file == null;
    mem.file = file ?? '';
    mem.text = '';
    if (file == null) return;
    try {
      mem.text = await invoke('code_memory_read', { conversation: conversationId, file });
    } catch (e) {
      mem.failed = String(e?.message || e || '');
    }
  }
  async function memSave() {
    mem.failed = '';
    try {
      mem.saved = await invoke('code_memory_save', { conversation: conversationId, file: mem.file, text: mem.text });
      mem.fresh = false;
      await memLoad();
    } catch (e) {
      mem.failed = String(e?.message || e || '');
    }
  }
  async function memDelete() {
    if (!mem.sure) {
      mem.sure = true;
      return;
    }
    try {
      await invoke('code_memory_delete', { conversation: conversationId, file: mem.file });
      mem.file = null;
      await memLoad();
    } catch (e) {
      mem.failed = String(e?.message || e || '');
    }
  }
  // Another chat's memory: back to the threads.
  $effect(() => {
    void conversationId;
    untrack(() => memShow(false));
  });

  /** ■ while the thread works and nothing is typed: its turn stopped. */
  async function stop() {
    const id = doc.thread;
    if (id == null || stopping) return;
    stopping = true;
    failed = '';
    try {
      const live = ((await invoke('agent_list')) || []).filter((a) => a.conversation === id && ['queued', 'running', 'asking'].includes(a.status));
      await Promise.all(live.map((a) => invoke('agent_stop', { id: a.id })));
    } catch (e) {
      failed = String(e?.message || e || 'It couldn’t be stopped.');
    } finally {
      stopping = false;
      again();
    }
  }

  /** Words dictated into this box (ChatView hands it `yap-chat-dictation` while it's ours): at its end, sent if asked. */
  let micOn = $state(false);
  function intoBox(p) {
    const text = (p?.text || '').trim();
    if (text) reply = reply.trim() ? `${reply.trimEnd()} ${text}` : text;
    micOn = false;
    if (p?.send && reply.trim()) send();
    else tick().then(() => boxEl?.focus());
  }
  /** The box focused: a dictation (the hotkey here, or its mic) is a reply in this thread, as Chat's own box does. */
  function boxFocus(on) {
    if (on) {
      chatThreads.dictation = intoBox;
      invoke('chat_input_focus', { focused: true }).catch(() => {});
    } else if (!micOn && chatThreads.dictation === intoBox) {
      chatThreads.dictation = null;
      invoke('chat_input_focus', { focused: false }).catch(() => {});
    }
  }
  /** The mic: a dictation into this box (chat_dictate: again stops it). */
  function dictate() {
    micOn = !micOn;
    chatThreads.dictation = intoBox;
    boxEl?.focus();
    invoke('chat_dictate').catch(() => (micOn = false));
  }
  onMount(() => () => {
    if (chatThreads.dictation === intoBox) chatThreads.dictation = null;
  });

  function onKey(e) {
    const picked = commands.key(e);
    if (picked?.command) return pickCommand(picked.command);
    if (picked) return;
    if (e.key.toLowerCase() === 'u' && e.ctrlKey && !e.shiftKey && !e.altKey) {
      e.preventDefault();
      pickFiles();
      return;
    }
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      send();
    }
  }

  async function resolve(done) {
    menuOpen = false;
    if (open == null) return;
    threads = threads.map((t) => (t.id === open.id ? { ...t, state: done ? 'done' : 'idle' } : t));
    try {
      await invoke('code_thread_resolve', { conversation: open.id, done });
    } finally {
      again();
    }
  }

  const fold = (state) => (folded = { ...folded, [state]: !folded[state] });
  const FILTERS = [[null, 'All threads'], ['waiting', 'Waiting on you'], ['working', 'Working'], ['idle', 'Idle'], ['done', 'Resolved']];
  /** **The thread's artifacts** (the Claude app's strip above its reply box, one row of chips): the pages it keeps
      and the documents it wrote, newest first (outputs.js, as its Outputs list has them), then the pictures it
      shared, then its pull request. One of a kind is its own chip, named; several are one chip with their count
      ("3 images"), opening a menu of them. */
  const outputs = $derived(conv && open ? outputItems({ messages: conv.messages || [], made: made.of(open.id) }) : []);
  const artifactGroups = $derived(artifactsOf(outputs));
  function openArtifacts(e, g) {
    if (g.items.length === 1) {
      openOutput(g.items[0], { doc, conversationId: open.id });
      return;
    }
    openContextMenu(e, g.items.map((it) => ({ label: it.name, icon: 'open', onselect: () => openOutput(it, { doc, conversationId: open.id }) })), { label: g.words });
  }
  const todoState = (s) => (s === 'completed' ? 'done' : s === 'in_progress' ? 'now' : 'todo');
</script>

{#snippet branchChip(t, cls)}
  {@const pr = prs[t.id]}
  <span class={cls} class:pr={!!pr} data-pr-state={pr?.state} title={pr ? `Pull request #${pr.number}: ${pr.title}` : `Its own branch: ${t.branch}`} data-testid="chat-thread-pr">
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">{#if pr}<circle cx="6" cy="6" r="2" /><circle cx="6" cy="18" r="2" /><circle cx="18" cy="18" r="2" /><path d="M6 8v8M18 16V9a2 2 0 0 0-2-2h-4M14 5l-2 2 2 2" />{:else}<circle cx="6" cy="5" r="2" /><circle cx="6" cy="19" r="2" /><circle cx="18" cy="8" r="2" /><path d="M6 7v10M18 10a6 6 0 0 1-6 6H6" />{/if}</svg>{pr ? `#${pr.number}` : t.branch}
  </span>
{/snippet}

{#snippet ring(state, failedOne = false)}
  <span class="ring" data-state={state} class:failed={failedOne} aria-hidden="true">
    {#if state === 'done'}
      <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><circle cx="8" cy="8" r="6.5" /><path d="m5.3 8.2 1.8 1.8 3.6-3.8" /></svg>
    {:else if state === 'waiting'}
      <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><circle cx="8" cy="8" r="6.5" /><path d="M8 4.8v3.6M8 11h.01" /></svg>
    {:else}
      <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><circle cx="8" cy="8" r="6.5" stroke-dasharray={state === 'working' ? '30 11' : '2.2 2.6'} /></svg>
    {/if}
  </span>
{/snippet}

<section class="threads" aria-label="Threads" data-testid="chat-threads">
  {#if mem.open}
    <header class="thead">
      <button type="button" class="tbtn" onclick={() => (mem.file != null ? (mem.file = null) : memShow(false))} aria-label={mem.file != null ? 'All memory files' : 'All threads'} title={mem.file != null ? 'All memory files' : 'All threads'} data-testid="chat-memory-back">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m15 6-6 6 6 6" /></svg>
      </button>
      <h2 class="ttitle">{mem.file != null && !mem.fresh ? mem.file : mem.fresh ? 'New memory file' : 'Workspace memory'}</h2>
    </header>
    <div class="tbody memory" data-testid="chat-memory">
      {#if mem.file == null}
        <p class="memhint">What this workspace's chats and threads keep between them, on this PC. They read it when they start new work here; you can change or take out anything.</p>
        {#each mem.files as f (f.file)}
          <button type="button" class="row memrow" onclick={() => memEdit(f.file)} data-testid="chat-memory-file" data-file={f.file}>
            <span class="rmain">
              <span class="rtop"><span class="rtitle">{f.file}</span></span>
              {#if f.summary}<span class="rline">{f.summary}</span>{/if}
            </span>
          </button>
        {:else}
          <p class="memhint" data-testid="chat-memory-empty">Nothing kept yet.</p>
        {/each}
        <button type="button" class="more" onclick={() => memEdit(null)} data-testid="chat-memory-new">New file</button>
      {:else}
        {#if mem.fresh}
          <input class="memname" placeholder="Its name, like release-steps" aria-label="The file's name" bind:value={mem.file} data-testid="chat-memory-name" />
        {/if}
        <textarea class="memtext" aria-label="The file's words" bind:value={mem.text} oninput={() => ((mem.saved = ''), (mem.sure = false))} data-testid="chat-memory-text"></textarea>
        <div class="memacts">
          {#if !mem.fresh}
            <button type="button" class="memdel" onclick={memDelete} data-testid="chat-memory-delete">{mem.sure ? 'Click again to take it out' : 'Take out'}</button>
          {/if}
          <span class="memsaved" role="status">{mem.saved}</span>
          <button type="button" class="memsave" disabled={!mem.text.trim() || !String(mem.file).trim()} onclick={memSave} data-testid="chat-memory-save">Save</button>
        </div>
      {/if}
      {#if mem.failed}<p class="failed" role="alert">{mem.failed}</p>{/if}
    </div>
  {:else if doc.thread == null}
    <div class="search">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" aria-hidden="true"><circle cx="11" cy="11" r="7" /><path d="m20 20-3.5-3.5" /></svg>
      <input type="search" placeholder="Search threads" aria-label="Search threads" bind:value={query} data-testid="chat-threads-search" />
      <div class="menuwrap">
        <button type="button" class="tbtn" class:on={only != null} onclick={() => (filterOpen = !filterOpen)} aria-label="Filter threads" title="Filter threads" aria-haspopup="menu" aria-expanded={filterOpen} data-testid="chat-threads-filter">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 6h16M7 12h10M10 18h4" /></svg>
        </button>
        {#if filterOpen}
          <div class="menu" role="menu">
            {#each FILTERS as [s, label] (label)}
              <button type="button" role="menuitemradio" aria-checked={only === s} onclick={() => { only = s; filterOpen = false; }} data-state={s ?? 'all'}>{label}</button>
            {/each}
          </div>
        {/if}
      </div>
    </div>
    <div class="list">
      {#each groups as g (g.state)}
        <div class="group" data-testid="chat-threads-group" data-state={g.state}>
          <button type="button" class="ghead" onclick={() => fold(g.state)} aria-expanded={!folded[g.state]}>
            {g.label} · {g.items.length}
            <svg class="chev" class:shut={folded[g.state]} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m6 9 6 6 6-6" /></svg>
          </button>
          {#if !folded[g.state]}
            {#each g.items as t (t.id)}
              <button type="button" class="row" onclick={() => doc.showThreads(t.id)} data-testid="chat-thread-row" data-id={t.id} data-state={t.state}>
                {@render ring(t.state, t.failed)}
                <span class="rmain">
                  <span class="rtop">
                    <span class="rtitle">{t.title || 'New thread'}</span>
                    {#if checklistCount(t) && t.state === 'working'}<span class="count" data-testid="chat-thread-count">{checklistCount(t)}</span>{/if}
                    <span class="age">{shortAge(t.updatedTs, now)}</span>
                  </span>
                  {#if (t.state === 'working' && stepOf(t.id)) || t.line}<span class="rline">{(t.state === 'working' && stepOf(t.id)) || t.line}</span>{/if}
                  <span class="rmeta">
                    <span class="model" data-testid="chat-thread-model">{threadModel(t)}</span>
                    {#if t.branch}
                      {@render branchChip(t, 'branch')}
                    {/if}
                  </span>
                </span>
              </button>
            {/each}
          {/if}
        </div>
      {:else}
        {#if loaded}
          <div class="empty" data-testid="chat-threads-empty">
            <span class="icons" aria-hidden="true">
              <span class="ic a"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M5 4h14a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H10l-5 4v-4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z" /></svg><span class="badge ok" aria-hidden="true"><svg viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="m3 6.2 2 2 4-4.4" /></svg></span></span>
              <span class="ic b"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M9 11l3 3 8-8" /><path d="M20 12v7a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h9" /></svg><span class="badge web" aria-hidden="true"><svg viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.3"><circle cx="6" cy="6" r="4.3" /><path d="M1.7 6h8.6M6 1.7c1.6 1.6 1.6 7 0 8.6M6 1.7c-1.6 1.6-1.6 7 0 8.6" /></svg></span></span>
              <span class="ic c"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="6" cy="5" r="2" /><circle cx="6" cy="19" r="2" /><circle cx="18" cy="8" r="2" /><path d="M6 7v10M18 10a6 6 0 0 1-6 6H6" /></svg><span class="badge cam" aria-hidden="true"><svg viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round"><path d="M2 4.2h1.8l.9-1.2h2.6l.9 1.2H10v5H2z" /><circle cx="6" cy="6.6" r="1.4" /></svg></span></span>
            </span>
            <p>{query || only != null ? 'No threads match.' : 'No threads yet. Ask for some work and it will show up here.'}</p>
          </div>
        {/if}
      {/each}
    </div>
    <button type="button" class="memlink" onclick={() => memShow(true)} data-testid="chat-threads-memory">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 19.5V5a2 2 0 0 1 2-2h12v16H6a2 2 0 0 0-2 2zM8 7h6" /></svg>Workspace memory
    </button>
  {:else}
    <header class="thead">
      <button type="button" class="tbtn" onclick={() => (doc.thread = null)} aria-label="All threads" title="All threads" data-testid="chat-thread-back">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m15 6-6 6 6 6" /></svg>
      </button>
      <h2 class="ttitle" data-testid="chat-thread-title">{open?.title || conv?.title || 'Thread'}</h2>
      <div class="menuwrap">
        <button type="button" class="tbtn" onclick={() => (menuOpen = !menuOpen)} aria-label="More" aria-haspopup="menu" aria-expanded={menuOpen} data-testid="chat-thread-more">
          <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><circle cx="5" cy="12" r="1.6" /><circle cx="12" cy="12" r="1.6" /><circle cx="19" cy="12" r="1.6" /></svg>
        </button>
        {#if menuOpen}
          <div class="menu" role="menu">
            <button type="button" role="menuitem" onclick={() => { menuOpen = false; onopen(doc.thread); }} data-testid="chat-thread-open">Open as a chat</button>
            {#if open?.state === 'done'}
              <button type="button" role="menuitem" onclick={() => resolve(false)} data-testid="chat-thread-reopen">Reopen</button>
            {:else}
              <button type="button" role="menuitem" onclick={() => resolve(true)} data-testid="chat-thread-resolve">Mark resolved</button>
            {/if}
          </div>
        {/if}
      </div>
    </header>
    <div class="tbody" bind:this={bodyEl}>
      {#each shown as m, k (k)}
        {#if m.who === 'claude'}
          <div class="said markdown" data-testid="chat-thread-said">{@html renderMarkdown(m.text)}</div>
        {:else}
          <div class="bubblewrap">
            <div class="bubble" class:fromchat={m.who !== 'me'} data-testid="chat-thread-bubble">{m.text}</div>
            {#if m.who === 'chat'}<span class="from" title={m.from || ''}>{m.fromId == null || m.fromId === conversationId ? 'From the workspace chat' : `From ${m.from || 'another chat'}`}</span>{/if}
            {#if m.who === 'github'}<span class="from">From GitHub · {m.from}</span>{/if}
          </div>
        {/if}
      {/each}
      {#if todos.length}
        <div class="todos" data-testid="chat-thread-todos">
          {#each todosShown as t, k (k)}
            <div class="todo" data-state={todoState(t.status)}>
              {@render ring(t.status === 'completed' ? 'done' : t.status === 'in_progress' ? 'working' : 'idle')}
              <span>{t.status === 'in_progress' && t.activeForm ? t.activeForm : t.content}</span>
            </div>
          {/each}
          {#if todos.length > todosShown.length}
            <button type="button" class="more" onclick={() => (showAllTodos = true)}>Show {todos.length - todosShown.length} more</button>
          {/if}
        </div>
      {/if}
      {#if open?.state === 'working'}
        <div class="working" data-testid="chat-thread-working"><span class="dots" aria-hidden="true">✻</span>{liveStep || open.line || 'Working'}</div>
      {/if}
      {#if asks.length}
        <!-- Its cards, answered here as in its own chat: a step to allow, a plan to go ahead with, a question's options. -->
        <div class="asks" data-testid="chat-thread-asks">
          {#await import('./AgentApprove.svelte') then { default: AgentApprove }}
            <AgentApprove approvals={asks} />
          {/await}
        </div>
      {:else if open?.state === 'waiting'}
        <div class="working waiting" data-testid="chat-thread-waiting">It's waiting on you: reply below.</div>
      {/if}
    </div>
    <div class="compose">
      {#if artifactGroups.length || open?.branch}
        <div class="strip" data-testid="chat-thread-artifacts">
          {#each artifactGroups as g (g.kind)}
            <button type="button" class="chip art" title={g.items.map((it) => it.name).join(', ')} aria-haspopup={g.items.length > 1 ? 'menu' : null} data-more={g.items.length > 1 ? '' : null} onclick={(e) => openArtifacts(e, g)} data-testid="chat-thread-artifact" data-kind={g.kind} data-count={g.items.length}>
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">{#if g.kind === 'image'}<rect x="3" y="3" width="18" height="18" rx="2" /><circle cx="9" cy="9" r="2" /><path d="m21 15-5-5L5 21" />{:else}<path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z" /><path d="M14 3v5h5M9 13h6M9 17h4" />{/if}</svg><span class="artname">{g.words}</span>
            </button>
          {/each}
          {#if open?.branch}{@render branchChip(open, 'chip')}{/if}
        </div>
      {/if}
      {#if failed}<p class="failed" role="alert">{failed}</p>{/if}
      <div class="box">
        <CommandMenu picker={commands} onpick={pickCommand} />
        {#if attached.length}
          <div class="attached" data-testid="chat-thread-attached">
            {#each attached as f (f.id)}<FileChip file={f} onremove={() => unattach(f)} />{/each}
          </div>
        {/if}
        <button type="button" class="plus" data-more onclick={plusMenu} aria-label="Add files, commands, connectors or folders" aria-haspopup="menu" title="Add files or photos (Ctrl+U), commands, connectors or folders" data-testid="chat-thread-plus">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true"><path d="M12 5v14M5 12h14" /></svg>
        </button>
        <textarea bind:this={boxEl} rows="1" placeholder="Reply in thread" aria-label="Reply in thread" bind:value={reply} onkeydown={onKey} onfocus={() => boxFocus(true)} onblur={() => boxFocus(false)} data-testid="chat-thread-reply"></textarea>
        <button type="button" class="mic" class:on={micOn} onclick={dictate} aria-label="Dictate your reply" title="Dictate your reply" data-testid="chat-thread-mic">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="9" y="3" width="6" height="11" rx="3" /><path d="M5 11a7 7 0 0 0 14 0M12 18v3" /></svg>
        </button>
        {#if open?.state === 'working' && !reply.trim()}
          <button type="button" class="send stop" disabled={stopping} onclick={stop} aria-label="Stop" title="Stop the thread" data-testid="chat-thread-stop">
            <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><rect x="7" y="7" width="10" height="10" rx="2" /></svg>
          </button>
        {:else}
          <button type="button" class="send" disabled={!reply.trim() || sending} onclick={send} aria-label="Send" data-testid="chat-thread-send">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 19V5M6 11l6-6 6 6" /></svg>
          </button>
        {/if}
      </div>
      <div class="under">
        <span class="umodel" data-testid="chat-thread-chip"><b>{threadModel(open)}</b>{#if open?.effort}<span class="ueffort">{open.effort.charAt(0).toUpperCase() + open.effort.slice(1)}</span>{/if}</span>
        {#if ctxPct != null}
          <span class="uring" title={`${ctxPct}% of context used`} aria-label={`${ctxPct}% of context used`} data-testid="chat-thread-context" data-pct={ctxPct}>
            <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="6" fill="none" stroke="var(--yap-paper-rule)" stroke-width="2" /><circle cx="8" cy="8" r="6" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-dasharray={RING} stroke-dashoffset={RING * (1 - Math.min(100, ctxPct) / 100)} transform="rotate(-90 8 8)" /></svg>
          </span>
        {/if}
      </div>
    </div>
  {/if}
</section>

<style>
  .threads {
    flex: 1 1 auto;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    color: var(--yap-paper-ink);
  }
  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 10px 12px 4px;
    padding: 0 4px 0 10px;
    border: 1px solid transparent;
    border-radius: var(--yap-r);
    background: var(--yap-paper-s2);
  }
  .search:focus-within {
    border-color: var(--yap-paper-rule);
  }
  .search > svg {
    flex: 0 0 auto;
    width: 14px;
    height: 14px;
    color: var(--yap-paper-muted);
  }
  .search input {
    flex: 1 1 auto;
    min-width: 0;
    height: 30px;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    font-size: 12.5px;
    outline: none;
  }
  .tbtn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex: 0 0 auto;
    width: 28px;
    height: 28px;
    padding: 0;
    border: 0;
    border-radius: var(--yap-r);
    background: none;
    color: var(--yap-paper-muted);
    cursor: pointer;
  }
  .tbtn:hover {
    background: var(--yap-paper-s2);
    color: var(--yap-paper-ink);
  }
  .tbtn svg {
    width: 15px;
    height: 15px;
  }
  button:focus-visible,
  textarea:focus-visible {
    outline: 2px solid var(--yap-focus-ring);
    outline-offset: 1px;
  }
  .list {
    display: flex;
    flex-direction: column;
    flex: 1 1 auto;
    min-height: 0;
    overflow-y: auto;
    padding: 6px 8px 16px;
  }
  .ghead {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin: 10px 6px 4px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--yap-paper-muted);
    font: inherit;
    font-size: 12px;
    cursor: pointer;
  }
  .chev {
    width: 12px;
    height: 12px;
    transition: transform 0.12s;
  }
  .chev.shut {
    transform: rotate(-90deg);
  }
  .row {
    display: flex;
    gap: 10px;
    width: 100%;
    padding: 8px 8px;
    border: 0;
    border-radius: var(--yap-r);
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .row:hover {
    background: var(--yap-paper-s2);
  }
  .ring {
    flex: 0 0 auto;
    display: inline-flex;
    width: 15px;
    height: 15px;
    margin-top: 2px;
    color: var(--yap-paper-muted);
  }
  .ring svg {
    width: 100%;
    height: 100%;
  }
  .ring[data-state='working'] svg {
    animation: spin 1.1s linear infinite;
  }
  .ring[data-state='waiting'] {
    color: var(--yap-warning);
  }
  .ring.failed {
    color: var(--yap-paper-danger);
  }
  @media (prefers-reduced-motion: reduce) {
    .ring[data-state='working'] svg {
      animation: none;
    }
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .rmain {
    display: flex;
    flex-direction: column;
    gap: 2px;
    flex: 1 1 auto;
    min-width: 0;
  }
  .rtop {
    display: flex;
    align-items: baseline;
    gap: 8px;
  }
  .rtitle {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 13px;
    font-weight: 600;
  }
  .count {
    flex: 0 0 auto;
    color: var(--yap-paper-muted);
    font-size: 11.5px;
    font-variant-numeric: tabular-nums;
  }
  .age {
    flex: 0 0 auto;
    color: var(--yap-paper-muted);
    font-size: 11.5px;
  }
  .rline {
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    color: var(--yap-paper-muted);
    font-size: 12.5px;
    line-height: 1.4;
  }
  .rmeta {
    display: flex;
    align-items: center;
    gap: 10px;
    color: var(--yap-paper-muted);
    font-size: 11.5px;
  }
  .rmeta .model {
    font-size: 11px;
    opacity: 0.8;
  }
  .branch,
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--yap-code);
  }
  .branch svg,
  .chip svg {
    flex: 0 0 auto;
    width: 12px;
    height: 12px;
  }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    margin: auto;
    max-width: 200px;
    text-align: center;
  }
  .empty p {
    margin: 0;
    font-size: 12.5px;
    font-weight: 600;
    line-height: 1.45;
  }
  .icons {
    display: flex;
    gap: 8px;
  }
  .ic {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 26px;
    border: 1px solid var(--yap-paper-rule);
    border-radius: var(--yap-r);
    color: var(--yap-paper-muted);
  }
  .ic svg {
    width: 14px;
    height: 14px;
  }
  .ic {
    position: relative;
  }
  .badge {
    position: absolute;
    right: -5px;
    bottom: -5px;
    display: inline-flex;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: var(--yap-paper);
  }
  .badge svg {
    width: 12px;
    height: 12px;
  }
  .badge.ok {
    color: var(--yap-success);
  }
  .badge.web {
    color: var(--yap-primary);
  }
  .badge.cam {
    color: var(--yap-pr-merged);
  }
  .thead {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 8px 8px 6px 6px;
    border-bottom: 1px solid var(--yap-paper-rule);
  }
  .ttitle {
    flex: 1 1 auto;
    min-width: 0;
    margin: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--yap-paper-muted);
    font-size: 12.5px;
    font-weight: 500;
  }
  .menuwrap {
    position: relative;
  }
  .menu {
    position: absolute;
    right: 0;
    top: 32px;
    z-index: 5;
    display: flex;
    flex-direction: column;
    min-width: 160px;
    padding: 4px;
    border: 1px solid var(--yap-paper-rule);
    border-radius: var(--yap-r-lg);
    background: var(--yap-paper);
    box-shadow: var(--yap-shadow-popover);
  }
  .menu button {
    padding: 7px 10px;
    border: 0;
    border-radius: var(--yap-r);
    background: none;
    color: inherit;
    font: inherit;
    font-size: 12.5px;
    text-align: left;
    cursor: pointer;
  }
  .menu button:hover {
    background: var(--yap-paper-s2);
  }
  .tbody {
    flex: 1 1 auto;
    min-height: 0;
    overflow-y: auto;
    padding: 12px 16px 16px;
    font-size: 13px;
    line-height: 1.55;
  }
  .said {
    margin: 10px 0 14px;
    overflow-wrap: anywhere;
  }
  .said :global(p) {
    margin: 0 0 8px;
  }
  .bubblewrap {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    margin: 10px 0;
  }
  .bubble {
    max-width: 85%;
    padding: 8px 12px;
    border-radius: var(--yap-r-lg);
    background: var(--yap-paper-s2);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    max-height: 220px;
    overflow: hidden;
  }
  .from {
    margin-top: 4px;
    color: var(--yap-paper-muted);
    font-size: 11.5px;
  }
  .todos {
    margin: 12px 0;
    padding: 10px 12px;
    border: 1px solid var(--yap-paper-rule);
    border-radius: var(--yap-r-lg);
    background: var(--yap-paper-s1);
  }
  .todo {
    display: flex;
    gap: 8px;
    padding: 3px 0;
    font-size: 12.5px;
  }
  .todo[data-state='done'] span:last-child {
    color: var(--yap-paper-muted);
    text-decoration: line-through;
  }
  .more {
    margin: 4px 0 0 23px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--yap-paper-muted);
    font: inherit;
    font-size: 12px;
    cursor: pointer;
  }
  .working {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 10px 0;
    color: var(--yap-paper-muted);
    font-size: 12.5px;
  }
  .dots {
    display: inline-block;
    width: 1em;
    text-align: center;
    color: var(--yap-primary);
    font-size: 14px;
    line-height: 1;
    animation: pulse 1.2s ease-in-out infinite;
  }
  @keyframes pulse {
    50% {
      opacity: 0.3;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .dots {
      animation: none;
    }
  }
  .asks {
    margin: 10px 0;
  }
  .compose {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    padding: 8px 12px 10px;
  }
  .strip {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 6px;
    max-width: 100%;
  }
  .chip {
    padding: 3px 10px;
    border: 1px solid var(--yap-paper-rule);
    border-radius: 999px;
    font-size: 12px;
    max-width: 80%;
  }
  .chip.art {
    max-width: 220px;
    background: none;
    color: var(--yap-paper-text-2);
    font: inherit;
    font-size: 12px;
    cursor: pointer;
  }
  .chip.art:hover {
    background: var(--yap-paper-s1);
    color: var(--yap-paper-ink);
  }
  .chip.art:focus-visible {
    outline: 2px solid var(--yap-primary-line);
    outline-offset: 1px;
  }
  .artname {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .failed {
    margin: 0;
    color: var(--yap-paper-danger);
    font-size: 12px;
  }
  .box {
    position: relative;
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 6px;
    width: 100%;
    padding: 6px;
    border: 1px solid var(--yap-paper-rule);
    border-radius: var(--yap-r-lg);
    background: var(--yap-paper-s1, transparent);
    box-sizing: border-box;
  }
  .box textarea {
    flex: 1 1 auto;
    min-width: 0;
    max-height: 140px;
    padding: 5px 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    font-size: 13px;
    resize: none;
    field-sizing: content;
    outline: none;
  }
  .send {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex: 0 0 auto;
    width: 28px;
    height: 28px;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: var(--yap-paper-ink);
    color: var(--yap-paper);
    cursor: pointer;
  }
  .attached {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    flex: 1 0 100%;
    padding: 2px 0 4px;
  }
  .plus,
  .mic {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex: 0 0 auto;
    width: 28px;
    height: 28px;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: none;
    color: var(--yap-paper-muted);
    cursor: pointer;
  }
  .plus:hover,
  .mic:hover,
  .mic.on {
    color: var(--yap-paper-ink);
    background: var(--yap-paper-s2, var(--yap-paper-rule));
  }
  .mic svg {
    width: 16px;
    height: 16px;
  }
  .branch.pr,
  .chip.pr {
    color: var(--yap-pr-merged);
  }
  .tbtn.on {
    color: var(--yap-paper-ink);
  }
  .send.stop {
    background: none;
    color: var(--yap-paper-ink);
  }
  .send.stop svg {
    width: 18px;
    height: 18px;
  }
  .send:disabled {
    opacity: 0.35;
    cursor: default;
  }
  .send svg {
    width: 15px;
    height: 15px;
  }
  .under {
    display: flex;
    justify-content: flex-end;
    align-items: baseline;
    gap: 10px;
    width: 100%;
    font-size: 11.5px;
    color: var(--yap-paper-muted);
  }
  .memlink {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    margin: 4px 12px 10px;
    padding: 6px 8px;
    border: 0;
    border-radius: var(--yap-r);
    background: none;
    color: var(--yap-paper-muted);
    font: inherit;
    font-size: 12.5px;
    cursor: pointer;
    align-self: flex-start;
  }
  .memlink:hover {
    color: var(--yap-paper-ink);
    background: var(--yap-paper-s2, var(--yap-paper-rule));
  }
  .memlink svg {
    width: 14px;
    height: 14px;
  }
  .memhint {
    margin: 4px 0 10px;
    font-size: 12px;
  }
  .memname,
  .memtext {
    width: 100%;
    box-sizing: border-box;
    padding: 8px 10px;
    border: 1px solid var(--yap-paper-rule);
    border-radius: var(--yap-r);
    background: var(--yap-paper-s1, transparent);
    color: var(--yap-paper-ink);
    font: inherit;
    font-size: 13px;
  }
  .memname {
    margin-bottom: 8px;
  }
  .memtext {
    min-height: 220px;
    resize: vertical;
    font-family: var(--yap-font-mono, monospace);
    font-size: 12.5px;
  }
  .memacts {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 8px;
  }
  .memsaved {
    flex: 1 1 auto;
    font-size: 12px;
  }
  .memdel,
  .memsave {
    padding: 5px 12px;
    border: 1px solid var(--yap-paper-rule);
    border-radius: var(--yap-r);
    background: none;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }
  .memdel {
    color: var(--yap-paper-danger);
  }
  .memsave {
    background: var(--yap-paper-ink);
    color: var(--yap-paper);
    border-color: transparent;
  }
  .memsave:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .uring {
    display: inline-flex;
    align-self: center;
    color: var(--yap-paper-muted);
  }
  .uring svg {
    width: 14px;
    height: 14px;
  }
  .ueffort {
    margin-left: 6px;
  }
  .umodel b {
    color: var(--yap-paper-ink);
    font-weight: 600;
  }
</style>
