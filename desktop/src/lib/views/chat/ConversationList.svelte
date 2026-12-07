<script>
  // Chat's conversation list (OpenWhispr's ConversationList): its head — the
  // list's own button (Hide your chats · Ctrl+B, at its top left as the
  // Claude app's sidebar has it: chatLayout.svelte.js), the Chat | Code switch
  // and the list's ⋯ (Select all, Delete all chats…) —, New chat on its own
  // row, and the conversations grouped
  // Today / Yesterday / Previous 7 Days / Older. A conversation — also from
  // its hover ⋯ and the ContextMenu key / Shift+F10 — has Rename (in place:
  // Enter or leaving it saves, Esc cancels; chat/chats.rs `rename`), Copy as
  // Markdown, Export… (a .md file and its pictures: chatExport.js), Outputs (what it made, beside it), Archive
  // and Delete… (asked first); a right-click opens it too.
  // Shift+click and Ctrl+click pick several (the "N selected" bar deletes
  // them); Delete, Esc and Ctrl+A from the keyboard.
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import { toast } from '../../ui/toast.svelte.js';
  import { openContextMenu, menuKey, menuOpenFor, devInspect } from '../../ui/contextMenu.svelte.js';
  import { THREAD_VIEWS, threadViewOf, setThreadView } from './threadView.svelte.js';
  import { overflowTip } from '../../ui/overflowTip.js';
  import { showSaveError } from '../../notices/saveErrors.js';
  import { copyText, conversationMarkdown } from '../../core/itemMenus.js';
  import { exportConversation } from './chatExport.js';
  import { createChatLibrary } from './chatLibrary.svelte.js';
  // The agents running now, above the list (Yap Code).
  import RunningAgents from './RunningAgents.svelte';
  // Code chats (codeChats.svelte.js): with Yap Code on, the Chat | Code switch;
  // the Code side's chats grouped by workspace, "New code chat" its picker.
  import ChatSideSwitch from './ChatSideSwitch.svelte';
  import WorkspacePicker from './WorkspacePicker.svelte';
  // Each row's status dot — working, needs you, new (core/chatStatus.js,
  // stores/chatStatus.svelte.js); a folded workspace's, its strongest.
  import StatusDot from './StatusDot.svelte';
  import { chatStatus } from '../../stores/chatStatus.svelte.js';
  import { strongest } from '../../core/chatStatus.js';
  import { agents } from '../../stores/agents.svelte.js';
  import { ownSession } from '../../core/agents.js';

  /**
   * `chat`: the view's state (chatState.svelte.js); `code`: its Code chats
   * (codeChats.svelte.js); `ontogglelist()`: the list's own button, Hide
   * your chats · Ctrl+B (ChatView: chatLayout.svelte.js); `el`: the list
   * itself, for its edge's drag (its width is ChatView's `--chat-list-w`).
   */
  let { chat, code = null, ontogglelist = null, el = $bindable(null) } = $props();

  const onCode = $derived(!!code?.onCode);
  let newCodeEl = $state(null);
  let picking = $state(false);

  // Search every chat, and the archive (chatLibrary.svelte.js; their lists
  // are ChatLibraryList.svelte, loaded the first time one shows).
  const lib = createChatLibrary(() => chat);
  // Chats auto-archived, or brought back by its Undo (chat/auto_archive.rs): Archived looks again.
  $effect(() => {
    const un = listen('yap-chats-archived', async () => {
      await lib.refreshArchived();
      if (!lib.archived.length) lib.showArchived = false;
    });
    return () => un.then((f) => f()).catch(() => {});
  });
  let searchEl = $state(null);
  let libView = $state(null);
  function searchKeydown(e) {
    if (e.key === 'Escape' && lib.query) {
      e.preventDefault();
      e.stopPropagation();
      lib.clear();
    } else libView?.keydown(e);
  }

  // Rename in place, like Notes' folders: `{ id, value }`.
  let renaming = $state(null);

  // **The rows the list shows**, all that Select all, Ctrl+A and "Delete all
  // chats…" ever act on: this side's (Chat | Code), its open workspaces'
  // (chat.ordered); none while the search's results or Archived show in the
  // list's place (their rows can't be picked, and an archived chat is never
  // "all chats"), and a selection lets go then.
  const listing = $derived(!lib.query.trim() && !lib.showArchived);
  const rows = $derived(listing ? chat.ordered : []);
  $effect(() => {
    if (!listing && chat.picked.length) chat.clearPicked();
  });

  // **The bar's count**: "12 selected" while it fits beside the buttons;
  // else the rows' ✓ and the number, "selected" wrapped out of sight (still
  // read out: the bar says "12 selected"); else the number alone. By the room
  // the count has, so any width and any number of digits (`data-fit`: full,
  // short, num).
  function countFits(node) {
    const num = node.querySelector('.selnum');
    const word = node.querySelector('.selword');
    const mark = node.querySelector('.selcheck');
    // `a` wrapped onto a line below `b`'s (the ✓ is shorter than the line).
    const below = (a, b) => a.offsetTop >= b.offsetTop + b.offsetHeight / 2;
    const fit = () => {
      node.dataset.fit = 'full';
      if (!below(word, num)) return;
      node.dataset.fit = 'short';
      if (!below(num, mark)) return;
      node.dataset.fit = 'num';
    };
    const sized = new ResizeObserver(fit);
    sized.observe(node);
    // (A number growing a digit changes what fits, not the count's box.)
    const counted = new MutationObserver(fit);
    counted.observe(num, { characterData: true, childList: true, subtree: true });
    document.fonts?.ready.then(fit);
    fit();
    return {
      destroy() {
        sized.disconnect();
        counted.disconnect();
      },
    };
  }

  // The list's own keys: Delete, Esc and Ctrl+A (Enter and the menu keys
  // stay with each row).
  function listKeydown(e) {
    if (renaming || e.target.closest?.('input, textarea')) return;
    if (e.key === 'Delete' && (chat.picked.length || e.target.dataset?.conv)) {
      e.preventDefault();
      chat.askDeleteMany(chat.picked.length ? chat.picked : [Number(e.target.dataset.conv)]);
    } else if (e.key === 'Escape' && chat.picked.length) {
      e.preventDefault();
      e.stopPropagation();
      chat.clearPicked();
    } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'a') {
      e.preventDefault();
      chat.picked = rows.map((c) => c.id);
    }
  }

  function listMenu(e) {
    openContextMenu(
      e,
      [
        { label: 'Select all', icon: 'check', onselect: () => (chat.picked = rows.map((c) => c.id)) },
        { separator: true },
        {
          label: 'Delete all chats…',
          icon: 'trash',
          danger: true,
          onselect: () => chat.askDeleteMany(rows.map((c) => c.id), { all: true }),
        },
      ],
      { label: 'Chats' }
    );
  }

  // ---- Right-click menus (ui/contextMenu.svelte.js) ----

  function conversationMenu(e, c) {
    const picked = chat.picked;
    // On a row of a selection: the selection's menu.
    if (picked.length > 1 && picked.includes(c.id)) {
      openContextMenu(
        e,
        [
          { label: `Archive ${picked.length} chats`, icon: 'archive', onselect: () => lib.archive([...chat.picked]) },
          { label: `Delete ${picked.length} chats…`, icon: 'trash', danger: true, onselect: () => chat.askDeleteMany(chat.picked) },
          { separator: true },
          { label: 'Clear selection', onselect: chat.clearPicked },
        ],
        { label: `${picked.length} selected chats`, row: chat.convEls[c.id] }
      );
      return;
    }
    chat.clearPicked();
    // A right-click opens it too, as a click does (not while an answer comes).
    if (e.type === 'contextmenu' && !devInspect(e) && !chat.sending && chat.activeId !== c.id) chat.selectConversation(c.id);
    // A Code chat: how its thread shows Claude's work (threadView.svelte.js, as Claude Code's app's transcript view),
    // and **Open in terminal** (6 Dec 2026: its own Claude Code session in Windows Terminal, in its folder, to carry
    // on there — until then only in a turn's record, which a finished turn no longer opens). Not while Claude works
    // in it: one session, one place at a time.
    const own = code?.of(c.id) ? ownSession(agents.list, c.id) : null;
    const terminal = own
      ? [
          { label: 'Open in terminal', icon: 'terminal', disabled: own.working, onselect: () => openTerminal(own.agent) },
          ...(own.working ? [{ note: 'Once Claude has finished working in it.' }] : []),
        ]
      : [];
    const views = code?.of(c.id)
      ? [
          ...terminal,
          { separator: true },
          {
            label: 'Transcript view',
            icon: 'lines',
            items: [
              ...THREAD_VIEWS.map((v) => ({ label: v.label, checked: threadViewOf(c.id) === v.id, onselect: () => setThreadView(c.id, v.id) })),
              { separator: true },
              { note: 'Thinking adds Claude’s thinking; Verbose opens every step too.' },
            ],
          },
        ]
      : [];
    openContextMenu(
      e,
      [
        { label: 'Rename', icon: 'pencil', onselect: () => startRename(c) },
        ...views,
        { separator: true },
        { label: 'Copy as Markdown', icon: 'copy', onselect: () => copyConversation(c.id) },
        { label: 'Export…', icon: 'download', onselect: () => exportConversation(c) },
        // What it made (chat/made/pages.rs): its pages, documents and files, beside it.
        { label: 'Outputs', icon: 'folder', onselect: () => openOutputs(c) },
        // Projects (chat/projects.rs): Chat's side only (a Code chat has its workspace).
        ...(onCode ? [] : [{ label: 'Move to project', icon: 'folder', items: projectItems(c) }]),
        { label: 'Archive', icon: 'archive', onselect: () => lib.archive([c.id]) },
        { separator: true },
        { label: 'Delete…', icon: 'trash', danger: true, onselect: () => chat.askDelete(c) },
      ],
      { label: `Conversation ${c.title || 'Untitled'}`, row: chat.convEls[c.id] }
    );
  }

  /** Its own Claude Code session in Windows Terminal, in its folder (agents/runner.rs `open_terminal`). */
  async function openTerminal(agent) {
    try {
      await invoke('agent_open_terminal', { id: agent.id });
    } catch (e) {
      toast({ title: "Couldn't open the terminal", description: String(e?.message ?? e), variant: 'destructive' });
    }
  }

  /** "Move to project ▸": each project (the one it's in ticked), and out of it. */
  function projectItems(c) {
    const list = chat.projects;
    if (!list.length) return [{ note: 'No projects yet' }, { label: 'Open Projects', onselect: () => chat.openProjects() }];
    const inOne = list.find((p) => p.chatIds?.includes(c.id));
    return [
      ...list.map((p) => ({ label: p.name, checked: p.id === inOne?.id, onselect: () => chat.moveToProject(c.id, p.id) })),
      ...(inOne ? [{ separator: true }, { label: 'Remove from project', onselect: () => chat.moveToProject(c.id, null) }] : []),
    ];
  }

  /** **Outputs**: the chat open, its Outputs beside it (OutputsTab). */
  async function openOutputs(c) {
    if (chat.activeId !== c.id) await chat.selectConversation(c.id);
    if (chat.activeId === c.id) chat.doc.showOutputs();
  }

  function startRename(c) {
    renaming = { id: c.id, value: c.title || '' };
  }
  async function finishRename(save = true) {
    const r = renaming;
    if (!r) return;
    renaming = null;
    const before = chat.conversations.find((c) => c.id === r.id)?.title || '';
    const title = r.value.trim();
    if (save && title && title !== before) {
      try {
        const stored = await invoke('chat_rename', { id: r.id, title });
        chat.conversations = chat.conversations.map((c) => (c.id === r.id ? { ...c, title: stored } : c));
      } catch (e) {
        if (showSaveError(e)) await chat.refreshList();
        else toast({ title: "Couldn't rename the conversation", description: String(e), variant: 'destructive' });
      }
    }
    setTimeout(() => chat.convEls[r.id]?.focus({ preventScroll: true }), 0);
  }
  function focusOnMount(el) {
    el.focus();
    el.select();
  }

  async function copyConversation(id) {
    try {
      const conv = await invoke('chat_get', { id });
      await copyText(conversationMarkdown(conv), 'Copied as Markdown');
    } catch (e) {
      toast({ title: "Couldn't copy", description: String(e), variant: 'destructive' });
    }
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<aside class="convs" id="chat-list" aria-label="Your chats" bind:this={el} onkeydown={listKeydown}>
  <!-- The list's head (as the Claude app's sidebar): its button at the top
       left (Hide your chats · Ctrl+B: chatLayout.svelte.js), the Chat | Code
       switch, the list's ⋯. -->
  <div class="head">
    {#if ontogglelist}
      <button
        type="button"
        class="sidebtn"
        aria-label="Hide your chats"
        title="Hide your chats · Ctrl+B"
        aria-keyshortcuts="Control+B"
        aria-expanded="true"
        aria-controls="chat-list"
        data-testid="chat-list-toggle"
        onclick={() => ontogglelist()}
      >
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="4" width="18" height="16" rx="2.5" /><path d="M9 4v16" /></svg>
      </button>
    {/if}
    {#if code?.enabled}<ChatSideSwitch {chat} {code} />{/if}
    <span class="headgap"></span>
    {#if rows.length && !chat.picked.length}
      <button class="listmore" title="More" aria-label="More for chats" aria-haspopup="menu" onclick={listMenu}>
        <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><circle cx="5" cy="12" r="1.7" /><circle cx="12" cy="12" r="1.7" /><circle cx="19" cy="12" r="1.7" /></svg>
      </button>
    {/if}
  </div>
  {#if chat.picked.length}
    <div class="tools selbar" role="toolbar" aria-label="Selected chats">
      <span class="selcount" title="Shift+click selects a range, Ctrl+click adds or takes out one" use:countFits>
        <span class="pickmark selcheck" aria-hidden="true"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><path d="m5 12.5 4.5 4.5L19 7.5" /></svg></span>
        <span class="selnum">{chat.picked.length}</span>{' '}<span class="selword">selected</span>
      </span>
      <button class="selbtn" onclick={() => lib.archive([...chat.picked])}>Archive</button>
      <button class="selbtn danger" onclick={() => chat.askDeleteMany(chat.picked)}>Delete</button>
      <button class="selbtn selx" title="Cancel · Esc" aria-label="Cancel" aria-keyshortcuts="Escape" onclick={chat.clearPicked}>
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6 6 18" /></svg>
      </button>
    </div>
  {:else}
    <div class="tools">
      {#if onCode}
        <button class="tool newcode" bind:this={newCodeEl} aria-haspopup="menu" aria-expanded={picking} onclick={() => (picking = !picking)}>
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M13.4 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-7.4" /><path d="M18.4 2.6a2 2 0 0 1 2.8 2.8L13 13.6 9 14.6l1-4z" /></svg>
          <span class="tlabel">New code chat</span>
        </button>
        {#if picking}
          <WorkspacePicker
            {code}
            anchor={newCodeEl}
            place="below"
            title="New code chat in"
            onpick={(ws) => code.newCodeChat(ws)}
            onclose={(back) => {
              picking = false;
              if (back) newCodeEl?.focus();
            }}
          />
        {/if}
      {:else}
        <button class="tool" onclick={chat.newChat}>
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M13.4 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-7.4" /><path d="M18.4 2.6a2 2 0 0 1 2.8 2.8L13 13.6 9 14.6l1-4z" /></svg>
          New chat
        </button>
      {/if}
    </div>
    {#if !onCode}
      <!-- Projects (chat/projects.rs): their page in the thread's place. -->
      <div class="tools">
        <button class="tool" class:on={!!chat.page} aria-current={chat.page ? 'page' : undefined} onclick={() => chat.openProjects()}>
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 7.5A2.5 2.5 0 0 1 5.5 5H9l2 2.5h7.5A2.5 2.5 0 0 1 21 10v6.5a2.5 2.5 0 0 1-2.5 2.5h-13A2.5 2.5 0 0 1 3 16.5z" /></svg>
          Projects
        </button>
      </div>
    {/if}
  {/if}

  <!-- (With Yap Code on, on the Code side only: the Chat side has nothing agent-like.) -->
  {#if !code?.enabled || onCode}<RunningAgents {chat} />{/if}

  {#if chat.conversations.length || lib.archived.length}
    <div class="searchrow">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="11" cy="11" r="7" /><path d="m21 21-4.3-4.3" /></svg>
      <input
        bind:this={searchEl}
        class="searchinput"
        type="search"
        aria-label="Search chats"
        placeholder="Search chats…"
        bind:value={lib.query}
        oninput={lib.run}
        onkeydown={searchKeydown}
      />
    </div>
  {/if}

  {#if lib.query.trim() || lib.showArchived}
    {#await import('./ChatLibraryList.svelte') then { default: ChatLibraryList }}
      <ChatLibraryList bind:this={libView} {chat} {lib} {searchEl} oncopy={copyConversation} onexport={exportConversation} />
    {/await}
  {:else if chat.groups.length === 0}
    {#if onCode}
      <p class="convempty" data-testid="chat-code-empty">No code chats yet. New code chat picks a workspace on this PC to work in.</p>
    {:else}
      <p class="convempty">Start your first conversation</p>
    {/if}
  {:else}
    <div class="convscroll" data-side={code?.enabled ? code.side : undefined}>
      {#each chat.groups as g (g.key ?? g.label)}
        {#if g.collapsible}
          <!-- A workspace's Code chats (codeChats.svelte.js): its name, its path on hover; folds. -->
          <button
            type="button"
            class="gcap wsgroup"
            aria-expanded={!g.collapsed}
            title={g.path}
            data-testid="chat-workspace-group"
            data-workspace={g.label}
            onclick={() => code.fold(g.path)}
          >
            <svg class="gchev" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m9 6 6 6-6 6" /></svg>
            <svg class="gglyph" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m8 7-5 5 5 5" /><path d="m16 7 5 5-5 5" /></svg>
            <span class="gname">{g.label}</span>
            {#if g.collapsed}
              <StatusDot s={strongest(chatStatus.byId, g.ids)} code testid="chat-group-status" />
              <span class="gcount">{g.count}</span>
            {/if}
          </button>
        {:else}
          <div class="gcap">{g.label}</div>
        {/if}
        {#each g.items as c (c.id)}
          {#if renaming?.id === c.id}
            <!-- Rename in place (as Notes' folders): Enter or leaving it saves, Esc cancels. -->
            <div class="conv renaming">
              <input
                class="renameinput"
                aria-label={`Rename conversation ${c.title || 'Untitled'}`}
                maxlength="80"
                bind:value={renaming.value}
                use:focusOnMount
                onkeydown={(e) => {
                  if (e.key === 'Enter') finishRename(true);
                  if (e.key === 'Escape') {
                    e.stopPropagation();
                    finishRename(false);
                  }
                }}
                onblur={() => finishRename(true)}
              />
            </div>
          {:else}
            <div
              bind:this={chat.convEls[c.id]}
              class="conv"
              class:active={chat.activeId === c.id}
              class:picked={chat.picked.includes(c.id)}
              class:menuopen={menuOpenFor(chat.convEls[c.id])}
              class:sidechat={!!c.sideDepth}
              style:--side-depth={c.sideDepth || 0}
              data-side={c.sideDepth ? c.startedBy : undefined}
              role="button"
              tabindex="0"
              aria-haspopup="menu"
              data-conv={c.id}
              use:overflowTip
              onmousedown={(e) => e.shiftKey && e.preventDefault()}
              onclick={(e) => chat.clickConversation(e, c)}
              oncontextmenu={(e) => conversationMenu(e, c)}
              onkeydown={(e) => {
                if (e.target !== e.currentTarget) return;
                if (e.key === 'Enter' || e.key === ' ') chat.selectConversation(c.id);
                else menuKey(e, (ev) => conversationMenu(ev, c));
              }}
            >
              {#if chat.picked.includes(c.id)}
                <span class="pickmark" aria-hidden="true"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><path d="m5 12.5 4.5 4.5L19 7.5" /></svg></span>
              {/if}
              {#if c.sideDepth}
                <!-- A side chat (agents/linked.rs): under the chat whose Claude started it, as the Claude app nests side sessions. -->
                <span class="sidemark" title="A side chat: started by the chat above" aria-hidden="true" data-testid="chat-side-mark">
                  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M6 4v8a4 4 0 0 0 4 4h8" /><path d="m15 13 3 3-3 3" /></svg>
                </span>
              {/if}
              {#if c.routine}
                <!-- A routine's own chat (chat/routines.rs): the Skill that runs by itself there. -->
                <span class="rmark" title={`Routine: /${c.routine} runs by itself here`} aria-hidden="true" data-testid="chat-routine-mark">
                  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20 12a8 8 0 1 1-2.34-5.66" /><path d="M20 4v4h-4" /><path d="M12 8v4l2.5 1.5" /></svg>
                </span>
              {/if}
              <span class="ctitle">{c.title || 'Untitled'}{#if c.sideDepth}<span class="sr-only">, a side chat</span>{/if}{#if c.routine}<span class="sr-only">, a routine's chat</span>{/if}{#if chat.picked.includes(c.id)}<span class="sr-only">, selected</span>{/if}</span>
              <StatusDot s={chatStatus.byId[c.id]} code={onCode} />
              <button
                class="more"
                title="More"
                aria-label={`More for ${c.title || 'Untitled'}`}
                aria-haspopup="menu"
                data-more
                onclick={(e) => conversationMenu(e, c)}
              >
                <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><circle cx="5" cy="12" r="1.7" /><circle cx="12" cy="12" r="1.7" /><circle cx="19" cy="12" r="1.7" /></svg>
              </button>
            </div>
          {/if}
        {/each}
      {/each}
    </div>
  {/if}
  {#if lib.archived.length && !lib.showArchived && !lib.query.trim()}
    <button class="archivedbtn" onclick={() => (lib.showArchived = true)}>
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="4" width="18" height="5" rx="1" /><path d="M5 9v10a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1V9M10 13h4" /></svg>
      Archived
      <span class="fcount">{lib.archived.length}</span>
    </button>
  {/if}
</aside>

<style>
  /* The same width on both sides (its rows ellipsize): switching Chat | Code
     never moves the thread. Its edge sets it (ChatView: `--chat-list-w`,
     224 px until dragged). */
  .convs {
    flex: 0 0 var(--chat-list-w, 224px);
    width: var(--chat-list-w, 224px);
    min-width: 0;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    min-height: 0;
    border-right: 1px solid var(--yap-border-subtle);
    background: var(--yap-s0, var(--yap-s1));
  }
  /* Sized nearer the Claude app's sidebar (7 Dec 2026, the maintainer beside it: "small in comparison"): its rows
     and tools 13.5px with 16px icons, its groups 12.5px; its width as ever (224px, the person's to drag). */
  /* Its head: the list's button, the Chat | Code switch, ⋯. */
  .head {
    flex: 0 0 auto;
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
    padding: 10px 8px 2px;
  }
  .headgap {
    flex: 1 1 auto;
  }
  .sidebtn {
    flex: 0 0 auto;
    width: 32px;
    height: 32px;
    display: grid;
    place-items: center;
    padding: 0;
    border: none;
    border-radius: var(--yap-r);
    background: none;
    color: var(--yap-muted);
    cursor: pointer;
  }
  .sidebtn:hover {
    background: var(--yap-s2);
    color: var(--yap-fg);
  }
  .sidebtn:focus-visible,
  .listmore:focus-visible {
    outline: 2px solid var(--yap-focus-ring);
    outline-offset: 1px;
  }
  .sidebtn svg {
    width: 18px;
    height: 18px;
  }
  .tools {
    padding: 2px 8px 4px;
    display: flex;
    align-items: center;
    gap: 2px;
    min-width: 0;
  }
  .listmore {
    flex: 0 0 auto;
    width: 32px;
    height: 32px;
    display: grid;
    place-items: center;
    border: none;
    border-radius: var(--yap-r);
    background: none;
    color: var(--yap-muted);
    cursor: pointer;
  }
  .listmore:hover {
    background: var(--yap-s2);
    color: var(--yap-fg);
  }
  .listmore svg {
    width: 16px;
    height: 16px;
  }
  /* (As tall as New chat's row: picking never moves the list.) One row inside
     the list at every width its edge allows (200–420 px), never past its
     border: tight buttons, Cancel an ✕, and the count giving way when there's
     no room for its words (`countFits`). Above the list's edge (ChatView
     .listedge, z-index 3), so a button near the border is always the
     button, never the edge's grab. */
  .selbar {
    position: relative;
    z-index: 4;
    gap: 4px;
    min-height: 40px;
    box-sizing: border-box;
    padding: 2px 8px 4px;
  }
  /* One line tall: a part that wraps is out of sight (never cut mid-word),
     still read out. */
  .selcount {
    flex: 1 1 auto;
    min-width: 0;
    height: 16px;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    overflow: hidden;
    font-size: 12px;
    font-weight: 600;
    line-height: 16px;
    color: var(--yap-fg);
  }
  .selnum,
  .selword {
    flex: 0 0 auto;
    white-space: nowrap;
  }
  .selword {
    margin-left: 0.3em;
  }
  .selcount .selcheck {
    display: none;
    margin-right: 5px;
  }
  .selcount:global([data-fit='short']) .selcheck {
    display: grid;
  }
  .selbtn {
    flex: 0 0 auto;
    height: 28px;
    padding: 0 8px;
    border: 1px solid var(--yap-border);
    border-radius: var(--yap-r);
    background: none;
    color: var(--yap-fg);
    font: inherit;
    font-size: 12px;
    cursor: pointer;
  }
  .selbtn:hover {
    border-color: var(--yap-border-hover);
  }
  .selbtn.danger {
    color: var(--yap-danger);
  }
  .selx {
    width: 26px;
    padding: 0;
    display: grid;
    place-items: center;
  }
  .selx svg {
    width: 14px;
    height: 14px;
  }
  .conv.picked,
  .conv.picked:hover,
  .conv.picked.active {
    background: var(--yap-primary-tint);
  }
  .pickmark {
    flex: 0 0 auto;
    width: 16px;
    height: 16px;
    border-radius: 4px;
    display: grid;
    place-items: center;
    background: var(--yap-primary);
    color: var(--yap-primary-fg);
  }
  .pickmark svg {
    width: 11px;
    height: 11px;
  }
  .rmark {
    flex: 0 0 auto;
    display: inline-flex;
    margin-right: 2px;
    color: var(--yap-muted);
  }
  .rmark svg {
    width: 15px;
    height: 15px;
  }
  .conv.active .rmark {
    color: var(--yap-fg-80);
  }
  /* A side chat, under the chat that started it (agents/linked.rs): stepped in a level a depth. */
  .conv.sidechat {
    padding-left: calc(10px + 12px * var(--side-depth, 1));
  }
  .sidemark {
    flex: 0 0 auto;
    display: inline-flex;
    margin-right: 2px;
    color: var(--yap-muted);
  }
  .sidemark svg {
    width: 14px;
    height: 14px;
  }
  .conv.active .sidemark {
    color: var(--yap-fg-80);
  }
  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
    white-space: nowrap;
  }
  .tool {
    display: flex;
    align-items: center;
    gap: 9px;
    flex: 1 1 auto;
    width: 100%;
    min-width: 0;
    white-space: nowrap;
    height: 34px;
    padding: 0 10px;
    border: none;
    border-radius: var(--yap-r);
    background: none;
    color: var(--yap-muted);
    font: inherit;
    font-size: 13.5px;
    text-align: left;
    cursor: pointer;
  }
  .tool:hover {
    background: var(--yap-s2);
    color: var(--yap-fg);
  }
  /* Projects open in the thread's place. */
  .tool.on {
    background: var(--yap-s2);
    color: var(--yap-fg);
  }
  .tool svg {
    width: 16px;
    height: 16px;
    flex: 0 0 auto;
  }
  .convempty {
    margin: 10px 18px;
    font-size: 12.5px;
    color: var(--yap-muted-55);
  }
  .convscroll {
    flex: 1 1 auto;
    overflow-y: auto;
    min-height: 0;
    padding: 0 8px 12px;
  }
  .gcap {
    padding: 12px 10px 4px;
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.09em;
    color: var(--yap-muted-55);
  }
  /* New code chat: one line beside the switch, however narrow the list. */
  .tool.newcode {
    min-width: 0;
    gap: 7px;
    padding: 0 8px;
    white-space: nowrap;
  }
  .tlabel {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* A workspace's group on the Code side: its name, a fold. */
  .wsgroup {
    display: flex;
    align-items: center;
    gap: 5px;
    width: 100%;
    border: none;
    border-radius: var(--yap-r-sm);
    background: none;
    font: inherit;
    font-size: 11px;
    font-weight: 700;
    text-transform: none;
    letter-spacing: 0.02em;
    color: var(--yap-muted);
    text-align: left;
    cursor: pointer;
  }
  .wsgroup:hover {
    color: var(--yap-fg);
  }
  .wsgroup:focus-visible {
    outline: 1.5px solid var(--yap-primary-line);
    outline-offset: -1px;
  }
  .gchev {
    flex: 0 0 auto;
    width: 12px;
    height: 12px;
    transition: transform var(--yap-dur);
  }
  .wsgroup[aria-expanded='true'] .gchev {
    transform: rotate(90deg);
  }
  .gglyph {
    flex: 0 0 auto;
    width: 13px;
    height: 13px;
    color: var(--yap-code);
  }
  .gname {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12.5px;
    font-weight: 650;
  }
  .gcount {
    margin-left: auto;
    font-size: 11px;
    font-weight: 500;
    color: var(--yap-muted-55);
  }
  .conv {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 8px 10px;
    border-radius: var(--yap-r);
    cursor: pointer;
  }
  .conv:hover {
    background: var(--yap-s2);
  }
  .conv.active {
    background: var(--yap-primary-wash);
  }
  .ctitle {
    flex: 1 1 auto;
    min-width: 0;
    font-size: 13.5px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .conv.active .ctitle {
    font-weight: 600;
  }
  .conv.menuopen {
    background: var(--yap-s2);
  }
  .conv.active.menuopen {
    background: var(--yap-primary-wash);
  }
  .conv:focus-visible {
    outline: 1.5px solid var(--yap-primary-line);
    outline-offset: -1px;
  }
  .conv.renaming {
    padding: 3px 4px;
    cursor: default;
  }
  /* Search: the box under New chat; a result's title, its line, its tags. */
  .searchrow {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 2px 8px 4px;
    padding: 0 8px;
    height: 32px;
    border: 1px solid var(--yap-border-subtle);
    border-radius: var(--yap-r);
    background: var(--yap-s1);
    color: var(--yap-muted);
  }
  .searchrow:focus-within {
    border-color: var(--yap-primary-line);
  }
  .searchrow svg {
    width: 15px;
    height: 15px;
    flex: 0 0 auto;
  }
  .searchinput {
    flex: 1 1 auto;
    min-width: 0;
    height: 100%;
    border: none;
    background: none;
    color: var(--yap-fg);
    font: inherit;
    font-size: 13.5px;
    outline: none;
  }
  /* (Esc clears it; the browser's own × isn't in Yap's colours.) */
  .searchinput::-webkit-search-cancel-button {
    appearance: none;
  }
  /* The archive's button, under the list. */
  .archivedbtn {
    display: flex;
    flex: 0 0 auto;
    align-items: center;
    gap: 7px;
    height: 36px;
    margin: 4px 8px 10px;
    padding: 6px 10px 0;
    border: none;
    border-top: 1px solid var(--yap-border-subtle);
    background: none;
    color: var(--yap-muted);
    font: inherit;
    font-size: 13px;
    font-weight: 600;
    text-align: left;
    cursor: pointer;
  }
  .archivedbtn:hover {
    color: var(--yap-fg);
  }
  .archivedbtn svg {
    width: 15px;
    height: 15px;
    flex: 0 0 auto;
  }
  .archivedbtn .fcount {
    margin-left: auto;
    font-size: 11px;
    font-weight: 500;
    color: var(--yap-muted-55);
  }
  .renameinput {
    width: 100%;
    min-width: 0;
    height: 30px;
    padding: 0 7px;
    box-sizing: border-box;
    border: 1px solid var(--yap-primary-line);
    border-radius: var(--yap-r-sm);
    background: var(--yap-s1);
    color: var(--yap-fg);
    font: inherit;
    font-size: 13.5px;
    outline: none;
  }
  /* The ⋯ on a row (its menu without right-clicking), as in Notes: shown on
     hover, on focus and while its menu is open. */
  .more {
    display: inline-flex;
    width: 24px;
    height: 24px;
    align-items: center;
    justify-content: center;
    border: none;
    border-radius: var(--yap-r-sm);
    background: none;
    color: var(--yap-muted);
    cursor: pointer;
    opacity: 0;
    flex: 0 0 auto;
  }
  .more:hover {
    background: var(--yap-s3);
    color: var(--yap-fg);
  }
  .more:focus-visible {
    opacity: 1;
    outline: 1.5px solid var(--yap-primary-line);
    outline-offset: -1px;
  }
  .more svg {
    width: 15px;
    height: 15px;
  }
  .conv:hover .more,
  .conv:focus-within .more,
  .conv.menuopen .more {
    opacity: 1;
  }
</style>
