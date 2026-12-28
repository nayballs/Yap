<script>
  // **A Code chat's Context tab** (28 Dec 2026, after the Claude app's project Context tab, beside Threads):
  // what the workspace's chats and threads work from (agents/project_files.rs `code_context`).
  // - **All files** at the top, with search (the list filtered by name) and the order (Edited ↓, or Name).
  // - **Instructions**: the workspace's own CLAUDE.md, which its Claude Code reads in every chat and thread there.
  //   Click to edit; Save writes it only while it's unchanged on disk (`code_instructions_save`).
  // - **The files**: the workspace itself first (its linked folder on this PC), then its top-level folders and files
  //   (newest edited first), then the documents this chat wrote. A folder shows in Explorer; a file opens where file
  //   links open (fileOpen.svelte.js); a document beside the chat.
  // - **Storage**: the room left on the workspace's drive.
  // (The Claude app's Pinned, its + and its own storage are a cloud project's: a workspace on this PC has none.)
  import { invoke } from '@tauri-apps/api/core';
  import { untrack } from 'svelte';
  import { toast } from '../../ui/toast.svelte.js';
  import { formatBytes } from '../../core/downloads.js';
  import { outputItems } from './outputs.js';
  import { openOutput } from './outputsOpen.js';
  import { openFileLink } from './fileOpen.svelte.js';

  /** `doc`: the panel; `conversationId`: the workspace chat; `messages`: its thread (its documents). */
  let { doc, conversationId = null, messages = [] } = $props();

  let ctx = $state(null);
  let failed = $state('');
  let editing = $state(false);
  let draft = $state('');
  let saving = $state(false);
  let searching = $state(false);
  let query = $state('');
  let byName = $state(false);
  let searchEl = $state(null);
  let editEl = $state(null);

  async function load() {
    const id = conversationId;
    if (id == null) return;
    try {
      const got = await invoke('code_context', { conversation: id });
      if (id !== conversationId) return;
      ctx = got;
      failed = '';
    } catch (e) {
      failed = String(e?.message ?? e);
    }
  }
  $effect(() => {
    void conversationId;
    untrack(() => {
      ctx = null;
      editing = false;
      load();
    });
  });

  const docs = $derived(outputItems({ messages }).filter((it) => it.kind === 'doc' || it.kind === 'page'));
  const ext = (name) => (/\.([a-z0-9]{1,8})$/i.exec(name)?.[1] || '').toUpperCase();
  const rows = $derived.by(() => {
    const q = query.trim().toLowerCase();
    const entries = (ctx?.entries || []).map((e) => ({ key: `e:${e.name}`, kind: e.kind, name: e.name, sub: e.kind === 'folder' ? 'Folder' : ext(e.name) ? `${ext(e.name)} file` : 'File', at: e.modified }));
    const made = docs.map((d) => ({ key: d.key, kind: 'doc', name: d.name, sub: d.kind === 'page' ? 'Page · Yap' : 'Doc · Yap', at: 0, item: d }));
    let all = [...entries, ...made];
    if (q) all = all.filter((r) => r.name.toLowerCase().includes(q));
    if (byName) all = [...all].sort((a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: 'base' }));
    return all;
  });
  const instructionsLine = $derived(
    (ctx?.instructions || '')
      .split('\n')
      .map((l) => l.replace(/^#+\s*/, '').trim())
      .find(Boolean) || '',
  );

  function age(secs) {
    if (!secs) return '';
    const d = Math.max(0, Date.now() / 1000 - secs);
    if (d < 60) return 'just now';
    if (d < 3600) return `${Math.floor(d / 60)}m ago`;
    if (d < 86400) return `${Math.floor(d / 3600)}h ago`;
    if (d < 86400 * 30) return `${Math.floor(d / 86400)}d ago`;
    return new Date(secs * 1000).toLocaleDateString(undefined, { day: 'numeric', month: 'short' });
  }

  function edit() {
    draft = ctx?.instructions || '';
    editing = true;
    queueMicrotask(() => editEl?.focus());
  }
  async function save() {
    if (saving || conversationId == null) return;
    saving = true;
    try {
      const at = await invoke('code_instructions_save', { conversation: conversationId, text: draft, at: ctx?.instructionsAt || 0 });
      ctx = { ...ctx, instructions: draft, instructionsAt: at };
      editing = false;
    } catch (e) {
      toast({ title: "The instructions weren't saved", description: String(e?.message ?? e), variant: 'destructive' });
    } finally {
      saving = false;
    }
  }
  function editKey(e) {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      editing = false;
    } else if (e.key === 'Enter' && e.ctrlKey) {
      e.preventDefault();
      save();
    }
  }

  async function openRow(r) {
    try {
      if (r.kind === 'doc') await openOutput(r.item, { doc, conversationId });
      else if (r.kind === 'folder') await invoke('code_context_open', { conversation: conversationId, name: r.name });
      else await openFileLink({ rel: r.name, line: null }, { doc, conversation: conversationId });
    } catch (e) {
      toast({ title: "Couldn't open it", description: String(e?.message ?? e), variant: 'destructive' });
    }
  }
  function toggleSearch() {
    searching = !searching;
    if (!searching) query = '';
    else queueMicrotask(() => searchEl?.focus());
  }
</script>

<section class="ctx" data-testid="chat-context" aria-label="Context">
  <header class="head">
    <h2>All files</h2>
    <span class="grow"></span>
    <button type="button" class="hbtn" class:on={searching} onclick={toggleSearch} aria-label="Search the files" title="Search the files" data-testid="chat-context-search">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true"><circle cx="11" cy="11" r="6.5" /><path d="m20 20-4.2-4.2" /></svg>
    </button>
    <button type="button" class="hbtn" onclick={() => (byName = !byName)} aria-label={byName ? 'Order by when edited' : 'Order by name'} title={byName ? 'Order by when edited' : 'Order by name'} data-testid="chat-context-sort">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true"><path d="M4 7h16M7 12h10M10 17h4" /></svg>
    </button>
  </header>
  {#if searching}
    <input class="search" bind:this={searchEl} bind:value={query} placeholder="Search files" aria-label="Search files" data-testid="chat-context-query" onkeydown={(e) => e.key === 'Escape' && toggleSearch()} />
  {/if}

  <div class="body">
    {#if failed}
      <p class="failed" role="alert">{failed}</p>
    {/if}
    <div class="card">
      {#if editing}
        <div class="instr editing">
          <span class="ititle">Instructions</span>
          <textarea bind:this={editEl} bind:value={draft} rows="8" placeholder="Tell Claude how to work in this project: how to run its tests, what to never touch…" aria-label="Instructions (CLAUDE.md)" onkeydown={editKey} data-testid="chat-context-instructions-text"></textarea>
          <span class="ifoot">
            <span class="where">Saved as CLAUDE.md in the workspace</span>
            <button type="button" class="ibtn" onclick={() => (editing = false)}>Cancel</button>
            <button type="button" class="ibtn primary" disabled={saving} onclick={save} data-testid="chat-context-instructions-save">Save</button>
          </span>
        </div>
      {:else}
        <button type="button" class="instr" onclick={edit} disabled={!ctx} data-testid="chat-context-instructions">
          <span class="ititle">Instructions</span>
          <span class="isub">{instructionsLine || 'Tell Claude how to work in this project.'}</span>
        </button>
      {/if}
    </div>

    <div class="cols" aria-hidden="true"><span>Name</span><span class="grow"></span><span>{byName ? 'Name ↓' : 'Edited ↓'}</span></div>
    <ul class="list">
      {#if ctx && !query.trim()}
        <li>
          <button type="button" class="row" onclick={() => invoke('code_context_open', { conversation: conversationId, name: '' }).catch(() => {})} title={ctx.workspace} data-testid="chat-context-workspace">
            <svg class="ico linked" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v3" /><path d="M3 7v10a2 2 0 0 0 2 2h6" /><path d="M15.5 17.5h4M16 15.5h-.5a2 2 0 0 0 0 4h.5M19 15.5h.5a2 2 0 0 1 0 4H19" /></svg>
            <span class="rtext"><span class="rname">{ctx.name} <span class="rnote">This computer</span></span><span class="rsub">Linked folder</span></span>
          </button>
        </li>
      {/if}
      {#each rows as r (r.key)}
        <li>
          <button type="button" class="row" onclick={() => openRow(r)} data-testid="chat-context-row" data-kind={r.kind} data-name={r.name}>
            {#if r.kind === 'folder'}
              <svg class="ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" /></svg>
            {:else}
              <svg class="ico file" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z" /><path d="M14 3v5h5" />{#if r.kind === 'doc'}<path d="M9 13h6M9 17h4" />{/if}</svg>
            {/if}
            <span class="rtext"><span class="rname">{r.name}</span><span class="rsub">{r.sub}</span></span>
            <span class="rage">{age(r.at)}</span>
          </button>
        </li>
      {/each}
      {#if ctx && !rows.length && query.trim()}
        <li class="none" data-testid="chat-context-none">No files match.</li>
      {/if}
    </ul>
  </div>

  {#if ctx?.freeBytes != null}
    <footer class="foot" data-testid="chat-context-storage"><b>Storage</b><span>{formatBytes(ctx.freeBytes)} left on this drive</span></footer>
  {/if}
</section>

<style>
  .ctx {
    display: flex;
    flex-direction: column;
    flex: 1 1 auto;
    min-height: 0;
    color: var(--yap-paper-ink);
  }
  .head {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 8px 12px;
    border-bottom: 1px solid var(--yap-paper-rule);
  }
  .head h2 {
    margin: 0;
    font-size: 13px;
    font-weight: 600;
  }
  .grow {
    flex: 1 1 auto;
  }
  .hbtn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 26px;
    padding: 0;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--yap-paper-muted);
    cursor: pointer;
  }
  .hbtn svg {
    width: 15px;
    height: 15px;
  }
  .hbtn:hover,
  .hbtn.on {
    background: var(--yap-paper-s1);
    color: var(--yap-paper-ink);
  }
  .search {
    margin: 8px 12px 0;
    padding: 6px 10px;
    border: 1px solid var(--yap-paper-rule);
    border-radius: 8px;
    background: transparent;
    color: inherit;
    font: inherit;
    font-size: 13px;
  }
  .body {
    flex: 1 1 auto;
    min-height: 0;
    overflow: auto;
    padding: 12px;
  }
  .failed {
    margin: 0 0 10px;
    color: var(--yap-paper-danger);
    font-size: 12.5px;
  }
  .card {
    padding: 10px;
    border-radius: var(--yap-r-lg);
    background: var(--yap-paper-s1);
  }
  .instr {
    display: flex;
    flex-direction: column;
    gap: 3px;
    width: 100%;
    padding: 10px 12px;
    border: 0;
    border-radius: 8px;
    background: var(--yap-paper);
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .instr.editing {
    cursor: auto;
    gap: 8px;
  }
  .ititle {
    font-size: 13px;
    font-weight: 600;
  }
  .isub {
    overflow: hidden;
    color: var(--yap-paper-muted);
    font-size: 12.5px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .instr textarea {
    width: 100%;
    box-sizing: border-box;
    padding: 8px;
    border: 1px solid var(--yap-paper-rule);
    border-radius: 6px;
    background: transparent;
    color: inherit;
    font: 12.5px/1.5 var(--yap-mono, ui-monospace, Consolas, monospace);
    resize: vertical;
  }
  .ifoot {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .where {
    flex: 1 1 auto;
    color: var(--yap-paper-muted);
    font-size: 11.5px;
  }
  .ibtn {
    padding: 4px 12px;
    border: 1px solid var(--yap-paper-rule);
    border-radius: 999px;
    background: none;
    color: inherit;
    font: inherit;
    font-size: 12px;
    cursor: pointer;
  }
  .ibtn.primary {
    border-color: transparent;
    background: var(--yap-primary);
    color: var(--yap-primary-fg);
  }
  .cols {
    display: flex;
    margin: 16px 0 2px;
    padding: 0 4px 6px;
    border-bottom: 1px solid var(--yap-paper-rule);
    color: var(--yap-paper-muted);
    font-size: 12px;
  }
  .list {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .list li {
    border-bottom: 1px solid var(--yap-paper-rule);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    padding: 9px 4px;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .row:hover {
    background: var(--yap-paper-s1);
  }
  .row:focus-visible,
  .instr:focus-visible {
    outline: 2px solid var(--yap-primary-line);
    outline-offset: -2px;
  }
  .ico {
    flex: 0 0 auto;
    width: 20px;
    height: 20px;
    color: var(--yap-link, var(--yap-primary));
  }
  .ico.file {
    color: var(--yap-paper-muted);
  }
  .rtext {
    display: flex;
    flex-direction: column;
    flex: 1 1 auto;
    min-width: 0;
  }
  .rname {
    overflow: hidden;
    font-size: 13px;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .rnote {
    margin-left: 4px;
    color: var(--yap-paper-muted);
    font-size: 11.5px;
    font-weight: 400;
  }
  .rsub {
    color: var(--yap-paper-muted);
    font-size: 12px;
  }
  .rage {
    flex: 0 0 auto;
    color: var(--yap-paper-muted);
    font-size: 12px;
  }
  .none {
    padding: 16px 4px;
    color: var(--yap-paper-muted);
    font-size: 12.5px;
  }
  .foot {
    display: flex;
    align-items: baseline;
    gap: 8px;
    margin: 8px 12px 12px;
    padding: 10px 12px;
    border-radius: var(--yap-r-lg);
    background: var(--yap-paper-s1);
    font-size: 12.5px;
  }
  .foot span {
    color: var(--yap-paper-muted);
  }
</style>
