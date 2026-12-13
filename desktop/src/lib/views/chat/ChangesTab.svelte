<script>
  // **A turn's changes, diffs only** (6 Dec 2026: "View changes" under a Code chat's answer). The maintainer, of the
  // turn's whole record that opened before: "Do we need to have this?… Yes, diffs only", and of the Claude app's own
  // Changes pane, "this beautiful diff viewer" — laid out as that one is, from what the maintainer sees:
  //
  // - **Its bar**: the workspace and its branch ("AddOns › main"), how many files and the turn's lines added and
  //   removed; the files' list (jump to one), fold or unfold all, full width, close.
  // - **A file**: flat, one under another, its header sticky while its diff scrolls by — ⌄, its name and folder,
  //   "New" / "By a command", its lines added and removed, **viewed** (a circle that folds it, ticked), **open** (a
  //   workspace file where its links open) and ⋯ (Add to message, Mark as viewed, then a file link's own menu: Open
  //   in Yap, Open in <editor>, Show in folder, Copy path).
  // - **Its diff**: each line with its numbers before and after (core/agents.js `hunkRows`), removed red and added
  //   green with a bar down their edge, the replaced part of a changed line stronger (core/intralineDiff.js), its
  //   code in colour (core/codeColours.js), a long line wrapped under itself; between its parts, and above the
  //   first, "121 unmodified lines". A file a command made or changed has no diff Yap kept: said so.
  // - The workspace's files first, then any outside it (a scratch script in another folder) under a line of their
  //   own. Opened at a file (`doc.changes.file`: an "Edited N files" row outside the workspace): scrolled to it.
  //
  // The steps, the commands and the to-do list stay in the thread, as the Claude app keeps them there.
  import { invoke } from '@tauri-apps/api/core';
  import { getContext, tick } from 'svelte';
  import { turnsOf, turnChanges, hunkRows, diffTitle, moreLines, unmodifiedLines } from '../../core/agents.js';
  import { languageOf, colourDiff, loadColours } from '../../core/codeColours.js';
  import { pairChanges, linePieces } from '../../core/intralineDiff.js';
  import { copyText } from '../../core/itemMenus.js';
  import { openContextMenu, menuKey } from '../../ui/contextMenu.svelte.js';
  import { agentById } from '../../stores/agents.svelte.js';
  import { agentLogs, watchAgentLog } from '../../stores/agentLogs.svelte.js';
  import { CODE_FILES } from '../../ui/fileLinks.js';
  import { workspaceRef } from './sharedOpen.js';
  import { fileLinkMenuItems } from './fileOpen.svelte.js';

  /** `doc`: the chat's panel (its `changes`: `{agentId, n, title, file?, seq}`); `narrow`: a narrow window. */
  let { doc, narrow = false } = $props();
  const codeFiles = getContext(CODE_FILES) ?? null;

  const ref = $derived(doc.changes);
  const agent = $derived(ref ? agentById(ref.agentId) : null);
  $effect(() => {
    if (ref?.agentId) watchAgentLog(ref.agentId);
  });
  const note = $derived(agent ? (turnsOf(agent, agentLogs.by[agent.id] || []).find((t) => t.n === ref.n) ?? null) : null);
  const changes = $derived(turnChanges(note ?? (agent?.turnList || []).find((t) => t.n === ref?.n), note?.events || []));
  const inside = $derived(changes.rows.filter((r) => !r.outside));
  const outside = $derived(changes.rows.filter((r) => r.outside));
  const count = (n) => Number(n).toLocaleString('en-GB');

  // The workspace's branch, for the bar (the summary's Environment, agents/files.rs).
  let branch = $state('');
  $effect(() => {
    const conv = codeFiles?.conversation;
    if (conv == null) return;
    invoke('code_chat_environment', { conversation: conv, workspace: null })
      .then((env) => (branch = env?.branch || ''))
      .catch(() => (branch = ''));
  });

  // The highlighter, once it's loaded (a library's object: never made reactive inside).
  let colours = $state.raw(null);
  $effect(() => {
    loadColours()
      .then((h) => (colours = h))
      .catch(() => {});
  });

  /** Files folded, and files marked viewed (folded too), by path. */
  let folded = $state({});
  let viewed = $state({});
  const isShut = (r) => folded[r.path] ?? !!viewed[r.path];
  const allShut = $derived(changes.rows.length > 0 && changes.rows.every(isShut));
  const foldAll = (on) => (folded = Object.fromEntries(changes.rows.map((r) => [r.path, on])));
  function markViewed(r) {
    const on = !viewed[r.path];
    viewed = { ...viewed, [r.path]: on };
    folded = { ...folded, [r.path]: on };
  }
  let listOpen = $state(false);

  /** A file's rows as drawn: each diff of it in turn (a whole file's title between two), coloured. */
  function rowsOf(r) {
    const out = [];
    r.diffs.forEach((d, i) => {
      const title = diffTitle(d);
      if (r.diffs.length > 1) out.push({ mark: 'note', text: title || `Edit ${i + 1} of ${r.diffs.length}` });
      out.push(...colourDiff(colours, pairChanges(hunkRows(d)), languageOf(r.path)));
      if (d.more) out.push({ mark: 'note', text: moreLines(d.more) });
    });
    return out;
  }
  // An open file out of view isn't drawn (`content-visibility: auto`, below): a turn of 49 files drew in 175 ms, 38
  // with it. Until it's first drawn it holds the height its lines would take (a line 11.5 px at 1.65, its header and
  // padding), so the scrollbar and a jump from the files' list land where they will; once drawn, its real height.
  const HEAD_PX = 44;
  const LINE_PX = 19;
  const digitsOf = (rows) => Math.max(2, ...rows.map((x) => Math.max(String(x.old ?? '').length, String(x.new ?? '').length)));
  /** A piece's classes: its colour's, and "chg" on the part that was replaced. */
  const pieceClass = (p) => [p.kind ? `syn-${p.kind}` : '', p.changed ? 'chg' : ''].filter(Boolean).join(' ') || undefined;

  // A workspace file's own link (Rust says what's in it), for Open and its menu.
  let refs = $state({});
  $effect(() => {
    const conv = codeFiles?.conversation;
    if (conv == null) return;
    for (const r of inside) {
      if (r.path in refs) continue;
      workspaceRef(conv, r.path).then((x) => (refs = { ...refs, [r.path]: x }));
    }
  });
  /** The first line it changed (where Open goes). */
  function firstLine(r) {
    for (const d of r.diffs) {
      const x = hunkRows(d).find((y) => (y.mark === 'add' && y.new) || (y.mark === 'del' && y.old));
      if (x) return x.new ?? x.old;
    }
    return null;
  }
  const linkOf = (r) => (refs[r.path] ? { ...refs[r.path], line: firstLine(r) } : null);
  const openFile = (r) => linkOf(r) && codeFiles?.open?.(linkOf(r));

  function fileMenu(e, r, el = null) {
    const link = linkOf(r);
    const items = [];
    if (link && codeFiles?.addToMessage) items.push({ label: 'Add to message', icon: 'plus', onselect: () => codeFiles.addToMessage(`@${link.rel}`) });
    items.push({ label: viewed[r.path] ? 'Mark as not viewed' : 'Mark as viewed', icon: 'check', onselect: () => markViewed(r) });
    items.push({ separator: true });
    if (link) items.push(...fileLinkMenuItems(link, { doc, conversation: codeFiles?.conversation }));
    else items.push({ label: 'Copy path', icon: 'copy', onselect: () => copyText(r.path, 'Path copied') });
    openContextMenu(e, items, { label: r.name, row: el });
  }

  // Opened at a file: there, once it's drawn; a file picked from the list too.
  let body = $state(null);
  function goTo(path) {
    folded = { ...folded, [path]: false };
    tick().then(() => body?.querySelector(`[data-file="${CSS.escape(path)}"]`)?.scrollIntoView({ block: 'start' }));
  }
  $effect(() => {
    const want = ref?.file;
    void ref?.seq;
    if (want && body && changes.rows.length) goTo(want);
  });
</script>

{#snippet fileBlock(r)}
  {@const shut = isShut(r)}
  {@const rows = shut || !r.diffs.length ? [] : rowsOf(r)}
  <section
    class="cf"
    data-testid="chat-changes-file"
    data-file={r.path}
    data-open={shut ? 'false' : 'true'}
    data-viewed={viewed[r.path] ? 'true' : 'false'}
    style:contain-intrinsic-size={shut ? undefined : `auto ${HEAD_PX + rows.length * LINE_PX}px`}
  >
    <header class="cfh">
      <button type="button" class="cfold" aria-expanded={!shut} title={shut ? 'Show the changes' : 'Hide the changes'} onclick={() => (folded = { ...folded, [r.path]: !shut })}>
        <svg class="chev" class:down={!shut} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m9 6 6 6-6 6" /></svg>
        <svg class="code" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m8 7-5 5 5 5" /><path d="m16 7 5 5-5 5" /></svg>
        <span class="cfname">{r.name}</span>
        {#if r.dir || r.outside}<span class="cfdir">{r.dir || ''}</span>{/if}
      </button>
      {#if r.made === 'new'}<span class="ctag">New</span>{/if}
      {#if r.byCommand}<span class="ctag" title={r.byCommand === 'new' ? 'One of its commands made it' : 'One of its commands changed it'}>By a command</span>{/if}
      <span class="cfcount" aria-label={`${r.added} added, ${r.removed} removed`}>
        {#if r.added}<span class="plus">+{count(r.added)}</span>{/if}
        {#if r.removed}<span class="minus">−{count(r.removed)}</span>{/if}
      </span>
      <button type="button" class="cic" class:on={viewed[r.path]} aria-pressed={viewed[r.path] ? 'true' : 'false'} title={viewed[r.path] ? 'Viewed' : 'Mark as viewed'} aria-label={viewed[r.path] ? `${r.name}: viewed` : `Mark ${r.name} as viewed`} data-testid="chat-changes-viewed" onclick={() => markViewed(r)}>
        {#if viewed[r.path]}
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="8.5" /><path d="m8.5 12.2 2.4 2.4 4.6-5" /></svg>
        {:else}
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true"><circle cx="12" cy="12" r="8.5" /></svg>
        {/if}
      </button>
      {#if linkOf(r)}
        <button type="button" class="cic" title={`Open ${r.path}`} aria-label={`Open ${r.name}`} data-testid="chat-changes-open" onclick={() => openFile(r)}>
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M8 16 17 7M9 7h8v8" /></svg>
        </button>
      {/if}
      <button type="button" class="cic" title="More" aria-label={`More for ${r.name}`} aria-haspopup="menu" data-testid="chat-changes-more" onclick={(e) => fileMenu(e, r, e.currentTarget)} onkeydown={(e) => menuKey(e, (ev) => fileMenu(ev, r, ev.currentTarget))}>
        <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><circle cx="5.5" cy="12" r="1.6" /><circle cx="12" cy="12" r="1.6" /><circle cx="18.5" cy="12" r="1.6" /></svg>
      </button>
    </header>
    {#if !shut}
      {#if rows.length}
        <div class="cd" role="group" aria-label={`Changes to ${r.path}`} style:--digits={digitsOf(rows)} data-testid="chat-changes-diff">
          {#each rows as x, n (n)}
            {#if x.mark === 'gap'}
              <div class="dl gap" data-testid="chat-changes-unmodified">
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m8 9 4-4 4 4M8 15l4 4 4-4" /></svg>
                {unmodifiedLines(x.lines)}
              </div>
            {:else if x.mark === 'note'}
              <div class="dl note">{x.text}</div>
            {:else}
              <div class="dl {x.mark}" data-old={x.old ?? ''} data-new={x.new ?? ''}>
                <span class="dno" aria-hidden="true">{x.old ?? ''}</span><span class="dno" aria-hidden="true">{x.new ?? ''}</span><span class="dt"
                  >{#each linePieces(x) as p, m (m)}<span class={pieceClass(p)}>{p.text}</span>{:else}{' '}{/each}</span
                >{#if x.mark !== 'ctx'}<span class="sr-only">{x.mark === 'del' ? ' (removed)' : ' (added)'}</span>{/if}
              </div>
            {/if}
          {/each}
        </div>
      {:else}
        <p class="cnone">{r.byCommand ? 'A command changed it, so there are no line-by-line changes to show.' : 'No line-by-line changes were kept for this file.'}</p>
      {/if}
    {/if}
  </section>
{/snippet}

<section class="changestab" aria-label="Changes" data-testid="chat-changes" data-turn={ref?.n ?? ''}>
  <header class="chbar">
    <p class="chwhere" title={ref?.title || ''}>
      <span class="chfolder">{agent?.folder || 'Changes'}</span>
      {#if branch}<span class="chsep" aria-hidden="true">›</span><span class="chbranch">{branch}</span>{/if}
    </p>
    <span class="chsum" data-testid="chat-changes-sum">
      {changes.rows.length === 1 ? '1 file' : `${count(changes.rows.length)} files`}
      {#if changes.added}<span class="plus">+{count(changes.added)}</span>{/if}
      {#if changes.removed}<span class="minus">−{count(changes.removed)}</span>{/if}
    </span>
    <div class="chactions">
      {#if changes.rows.length > 1}
        <button type="button" class="cic" class:on={listOpen} aria-pressed={listOpen ? 'true' : 'false'} title="Files" aria-label="Files" data-testid="chat-changes-list" onclick={() => (listOpen = !listOpen)}>
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9 6h11M9 12h11M9 18h11M4.5 6h.01M4.5 12h.01M4.5 18h.01" /></svg>
        </button>
        <button type="button" class="cic" title={allShut ? 'Unfold all' : 'Fold all'} aria-label={allShut ? 'Unfold all' : 'Fold all'} data-testid="chat-changes-fold-all" onclick={() => foldAll(!allShut)}>
          {#if allShut}
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m8 9 4-4 4 4M8 15l4 4 4-4" /></svg>
          {:else}
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m8 5 4 4 4-4M8 19l4-4 4 4" /></svg>
          {/if}
        </button>
      {/if}
      {#if !narrow}
        <button type="button" class="cic" onclick={() => (doc.expanded = !doc.expanded)} aria-label={doc.expanded ? 'Back beside the chat' : 'Expand to full width'} title={doc.expanded ? 'Back beside the chat' : 'Expand to full width'}>
          {#if doc.expanded}
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 14h6v6M20 10h-6V4M14 10l7-7M3 21l7-7" /></svg>
          {:else}
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M15 3h6v6M9 21H3v-6M21 3l-7 7M3 21l7-7" /></svg>
          {/if}
        </button>
      {/if}
      <button type="button" class="cic" onclick={() => doc.close()} aria-label="Close the panel" title="Close">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6 6 18" /></svg>
      </button>
    </div>
  </header>
  {#if listOpen}
    <ul class="chlist" data-testid="chat-changes-files">
      {#each changes.rows as r (r.path)}
        <li>
          <button type="button" class="chli" class:viewed={viewed[r.path]} title={r.path} onclick={() => goTo(r.path)}>
            <span class="chliname">{r.name}</span>
            {#if r.outside}<span class="chlidir">outside</span>{/if}
            <span class="chlicount">{#if r.added}<span class="plus">+{count(r.added)}</span>{/if}{#if r.removed}<span class="minus">−{count(r.removed)}</span>{/if}</span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
  <!-- (A box that scrolls takes the keyboard's focus, so its arrows can scroll it.) -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div class="chbody" bind:this={body} tabindex="0" data-coloured={colours ? 'true' : 'false'}>
    {#if !changes.rows.length}
      <p class="cnone">{agent ? 'This turn changed no files.' : 'Reading the changes…'}</p>
    {/if}
    {#each inside as r (r.path)}{@render fileBlock(r)}{/each}
    {#if outside.length}
      <p class="chgroup" data-testid="chat-changes-outside">Outside {agent?.folder || 'the folder'}</p>
      {#each outside as r (r.path)}{@render fileBlock(r)}{/each}
    {/if}
  </div>
</section>

<style>
  .changestab {
    flex: 1 1 auto;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    color: var(--yap-paper-ink);
  }
  /* Its bar: where, how much, and its buttons. */
  .chbar {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 40px;
    padding: 4px 8px 4px 16px;
    border-bottom: 1px solid var(--yap-paper-rule);
  }
  .chwhere {
    display: flex;
    align-items: baseline;
    gap: 6px;
    min-width: 0;
    margin: 0;
    overflow: hidden;
    white-space: nowrap;
    font-size: 12.5px;
  }
  .chfolder {
    font-weight: 600;
    color: var(--yap-paper-text-2, var(--yap-paper-ink));
  }
  .chsep {
    color: var(--yap-paper-muted);
  }
  .chbranch {
    overflow: hidden;
    text-overflow: ellipsis;
    font-family: var(--yap-font-mono, ui-monospace, Consolas, monospace);
    font-size: 11.5px;
    color: var(--yap-paper-muted);
  }
  .chsum {
    flex: 0 0 auto;
    margin-left: auto;
    white-space: nowrap;
    font-size: 12px;
    color: var(--yap-paper-muted);
  }
  .chactions {
    display: flex;
    flex: 0 0 auto;
    align-items: center;
    gap: 1px;
  }
  /* The small icon buttons, the bar's and each file's. */
  .cic {
    display: inline-flex;
    flex: 0 0 auto;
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
  .cic svg {
    width: 15px;
    height: 15px;
  }
  .cic:hover,
  .cic.on {
    background: var(--yap-paper-s1);
    color: var(--yap-paper-ink);
  }
  .cic.on[data-testid='chat-changes-viewed'] {
    background: none;
    color: var(--yap-success-text);
  }
  .cic:focus-visible,
  .cfold:focus-visible,
  .chli:focus-visible,
  .chbody:focus-visible {
    outline: 2px solid var(--yap-primary-line);
    outline-offset: -2px;
  }
  /* The files' list, to jump to one. */
  .chlist {
    max-height: 40%;
    margin: 0;
    padding: 4px 0;
    overflow: auto;
    list-style: none;
    border-bottom: 1px solid var(--yap-paper-rule);
  }
  .chli {
    display: flex;
    align-items: baseline;
    gap: 8px;
    width: 100%;
    padding: 4px 16px;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    font-size: 12px;
    text-align: left;
    cursor: pointer;
  }
  .chli:hover {
    background: var(--yap-paper-s1);
  }
  .chli.viewed .chliname {
    color: var(--yap-paper-muted);
  }
  .chliname {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-family: var(--yap-font-mono, ui-monospace, Consolas, monospace);
  }
  .chlidir {
    font-size: 11px;
    color: var(--yap-paper-muted);
  }
  .chlicount {
    margin-left: auto;
    white-space: nowrap;
  }
  .chbody {
    flex: 1 1 auto;
    min-height: 0;
    overflow: auto;
    padding-bottom: 24px;
  }
  .chgroup {
    margin: 0;
    padding: 14px 16px 6px;
    border-bottom: 1px solid var(--yap-paper-rule);
    font-size: 11.5px;
    font-weight: 600;
    color: var(--yap-paper-muted);
  }
  /* A file: flat, its header sticky while its diff scrolls by. */
  .cf {
    border-bottom: 1px solid var(--yap-paper-rule);
  }
  /* (Not drawn while out of view; its header still sticks, the scroll box being the panel's.) */
  .cf[data-open='true'] {
    content-visibility: auto;
  }
  .cfh {
    position: sticky;
    top: 0;
    z-index: 1;
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 34px;
    padding: 0 8px 0 4px;
    background: var(--yap-paper);
    border-bottom: 1px solid transparent;
  }
  .cf[data-open='true'] .cfh {
    border-bottom-color: var(--yap-paper-rule);
  }
  .cfold {
    display: flex;
    align-items: center;
    gap: 6px;
    flex: 1 1 auto;
    min-width: 0;
    padding: 6px 4px;
    border: 0;
    border-radius: 6px;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .chev {
    flex: 0 0 auto;
    width: 13px;
    height: 13px;
    color: var(--yap-paper-muted);
    transition: transform 0.12s ease;
  }
  .chev.down {
    transform: rotate(90deg);
  }
  .code {
    flex: 0 0 auto;
    width: 13px;
    height: 13px;
    color: var(--yap-paper-muted);
  }
  .cfname {
    flex: 0 0 auto;
    max-width: 30ch;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12.5px;
    font-weight: 600;
  }
  .cf[data-viewed='true'] .cfname {
    color: var(--yap-paper-muted);
  }
  .cfdir {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    direction: rtl;
    text-align: left;
    font-size: 11.5px;
    color: var(--yap-paper-muted);
  }
  .ctag {
    flex: 0 0 auto;
    padding: 0 6px;
    border-radius: 999px;
    background: var(--yap-paper-s1);
    font-size: 10.5px;
    line-height: 17px;
    color: var(--yap-paper-muted);
  }
  .cfcount {
    flex: 0 0 auto;
    padding: 0 4px;
    white-space: nowrap;
    font-size: 12px;
  }
  .plus,
  .minus {
    margin-left: 5px;
    font-variant-numeric: tabular-nums;
    font-weight: 500;
  }
  .plus {
    color: var(--yap-success-text);
  }
  .minus {
    color: var(--yap-danger);
  }
  .cnone {
    margin: 0;
    padding: 12px 16px;
    font-size: 12px;
    color: var(--yap-paper-muted);
  }
  /* Its diff: both line numbers, the code; a long line wraps under itself. */
  .cd {
    padding: 2px 0 6px;
    font-size: 11.5px;
    line-height: 1.65;
  }
  /* (The code in the code font; the bands and notes between in the app's own.) */
  .dl:not(.gap):not(.note) {
    font-family: var(--yap-font-mono, ui-monospace, Consolas, monospace);
  }
  .dl {
    display: flex;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    color: var(--yap-paper-ink);
    /* The bar down a changed line's edge, as its colour says which it is. */
    box-shadow: inset 3px 0 0 transparent;
  }
  .dno {
    flex: 0 0 auto;
    box-sizing: content-box;
    width: calc(var(--digits, 2) * 1ch);
    padding: 0 0 0 10px;
    color: var(--yap-paper-muted);
    text-align: right;
    user-select: none;
    font-variant-numeric: tabular-nums;
    opacity: 0.75;
  }
  .dno + .dno {
    padding-right: 14px;
  }
  .dt {
    flex: 1 1 auto;
    min-width: 0;
    padding-right: 14px;
  }
  .dl.del {
    background: color-mix(in srgb, var(--yap-danger) 11%, transparent);
    box-shadow: inset 3px 0 0 color-mix(in srgb, var(--yap-danger) 80%, transparent);
  }
  .dl.add {
    background: color-mix(in srgb, var(--yap-success) 12%, transparent);
    box-shadow: inset 3px 0 0 color-mix(in srgb, var(--yap-success) 80%, transparent);
  }
  .dl.del .dno,
  .dl.add .dno {
    opacity: 0.95;
  }
  /* What was replaced inside a changed line, and what replaced it: stronger than the line's own tint. */
  .dl.del :global(.chg) {
    border-radius: 2px;
    background: color-mix(in srgb, var(--yap-danger) 30%, transparent);
  }
  .dl.add :global(.chg) {
    border-radius: 2px;
    background: color-mix(in srgb, var(--yap-success) 32%, transparent);
  }
  /* "121 unmodified lines": a quiet band between the parts. */
  .dl.gap {
    align-items: center;
    gap: 6px;
    margin: 3px 0;
    padding: 2px 12px;
    background: var(--yap-paper-s1);
    font-size: 11px;
    line-height: 1.6;
    color: var(--yap-paper-muted);
  }
  .dl.gap svg {
    width: 12px;
    height: 12px;
  }
  .dl.note {
    padding: 4px 14px 2px;
    font-size: 11px;
    color: var(--yap-paper-muted);
  }
  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
    white-space: nowrap;
  }
</style>
