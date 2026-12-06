<script>
  // **"Edited N files" under a Code chat's answer** (6 Dec 2026, as the Claude app ends a turn): what the chat's own
  // Claude changed this turn, one row a file — its name and its lines added and removed (core/agents.js
  // `turnChanges`, from the turn's log) — and **View changes** with the turn's totals. In place of the report's
  // "Agent done · … Changed …" line and its file chips: the maintainer, comparing the two apps, "a really nice
  // displayed box, seeing what's been changed, and you can click it".
  //
  // - **A row's click**: a file in the chat's workspace opens where its links open (Settings → Yap Code → "Open file
  //   links in": Yap's file view by default; `CODE_FILES`, `workspaceRef`: Rust says what's in it); one outside it
  //   (a scratch script in another folder) opens the turn's changes, as View changes does.
  // - **View changes**: the turn's changes beside the chat, diffs only (ChangesTab, as the Claude app's).
  //   A file outside the workspace opens there, at that file.
  // - Many files: the first `FEW`, then "Show N more".
  //
  // Its own small chunk.
  import { getContext } from 'svelte';
  import { turnsOf, turnChanges, changesTitle } from '../../core/agents.js';
  import { agentLogs, watchAgentLog } from '../../stores/agentLogs.svelte.js';
  import { CODE_FILES } from '../../ui/fileLinks.js';
  import { workspaceRef } from './sharedOpen.js';

  /** `agent`: the chat's own Claude (its record); `turn`: the turn's number; `onview(file?)`: its changes beside the chat (at `file`). */
  let { agent, turn, onview = null } = $props();

  const codeFiles = getContext(CODE_FILES) ?? null;
  /** Rows shown before "Show N more". */
  const FEW = 6;

  $effect(() => {
    if (agent?.id) watchAgentLog(agent.id);
  });
  const note = $derived(turnsOf(agent, agentLogs.by[agent?.id] || []).find((t) => t.n === turn) ?? null);
  const changes = $derived(turnChanges(note ?? (agent?.turnList || []).find((t) => t.n === turn), note?.events || []));
  let all = $state(false);
  const shown = $derived(all ? changes.rows : changes.rows.slice(0, FEW));

  async function openRow(r) {
    const ref = codeFiles ? await workspaceRef(codeFiles.conversation, r.path) : null;
    if (ref && codeFiles?.open) codeFiles.open({ ...ref, line: null });
    else onview?.(r.path);
  }
</script>

{#if changes.rows.length}
  <div class="changes" role="group" aria-label={changesTitle(changes.rows.length)} data-testid="chat-turn-changes">
    <p class="chead">{changesTitle(changes.rows.length)}</p>
    <ul class="crows">
      {#each shown as r (r.path)}
        <li>
          <button type="button" class="crow" title={r.path} onclick={() => openRow(r)} data-testid="chat-turn-change" data-file={r.path}>
            <svg class="cicon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m8 7-5 5 5 5" /><path d="m16 7 5 5-5 5" /></svg>
            <span class="cname">{r.name}</span>
            {#if r.dir}<span class="cdir">{r.dir}</span>{/if}
            {#if r.made === 'new'}<span class="cnew">New</span>{/if}
            <span class="ccount" aria-label={r.added || r.removed ? `${r.added} added, ${r.removed} removed` : undefined}>
              {#if r.added}<span class="plus">+{r.added.toLocaleString('en-GB')}</span>{/if}
              {#if r.removed}<span class="minus">−{r.removed.toLocaleString('en-GB')}</span>{/if}
            </span>
          </button>
        </li>
      {/each}
    </ul>
    {#if changes.rows.length > FEW}
      <button type="button" class="cmore" aria-expanded={all} onclick={() => (all = !all)}>{all ? 'Show fewer' : `Show ${changes.rows.length - FEW} more`}</button>
    {/if}
    <button type="button" class="cview" onclick={() => onview?.()} data-testid="chat-turn-changes-view">
      View changes
      {#if changes.added}<span class="plus">+{changes.added.toLocaleString('en-GB')}</span>{/if}
      {#if changes.removed}<span class="minus">−{changes.removed.toLocaleString('en-GB')}</span>{/if}
    </button>
  </div>
{/if}

<style>
  .changes {
    align-self: flex-start;
    box-sizing: border-box;
    width: min(620px, 86%);
    margin: 2px 0 2px 13px;
    padding: 4px 0 6px;
    border: 1px solid var(--yap-border-subtle);
    border-radius: 12px;
    background: var(--yap-s1);
    color: var(--yap-fg);
    font-size: calc(12.5px * var(--yap-reading-scale, 1));
  }
  .chead {
    margin: 0;
    padding: 6px 14px 8px;
    border-bottom: 1px solid var(--yap-border-subtle);
    font-weight: 600;
  }
  .crows {
    margin: 4px 0 0;
    padding: 0;
    list-style: none;
  }
  .crow,
  .cmore,
  .cview {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    box-sizing: border-box;
    padding: 5px 14px;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .crow:hover,
  .cmore:hover,
  .cview:hover {
    background: var(--yap-s2);
  }
  .crow:focus-visible,
  .cmore:focus-visible,
  .cview:focus-visible {
    outline: 2px solid var(--yap-primary-line);
    outline-offset: -2px;
  }
  .cicon {
    flex: 0 0 auto;
    width: 13px;
    height: 13px;
    color: var(--yap-muted);
  }
  .cname {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .cdir {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--yap-muted);
    font-size: 0.92em;
  }
  .cnew {
    flex: 0 0 auto;
    padding: 0 6px;
    border-radius: var(--yap-r-full);
    background: var(--yap-s2);
    color: var(--yap-muted);
    font-size: 0.85em;
  }
  .ccount {
    flex: 0 0 auto;
    margin-left: auto;
    white-space: nowrap;
  }
  .plus,
  .minus {
    margin-left: 5px;
    font-variant-numeric: tabular-nums;
  }
  .plus {
    color: var(--yap-success-text);
  }
  .minus {
    color: var(--yap-danger);
  }
  .cmore {
    color: var(--yap-muted);
  }
  .cview {
    margin-top: 2px;
    font-weight: 500;
  }
  .cview .plus {
    margin-left: 8px;
  }
</style>
