<script>
  // **Where a Code chat works, under its box** (19 Dec 2026, the maintainer, of the Claude app's row under its box —
  // "Yap · Local · merge-278": "I like the merge and the local stuff"): beside the workspace chip, **Local** (Claude
  // works on this PC; its menu has the workspace's Remote Control switch) and **the branch** its folder is on (a side
  // chat's own worktree says so; its menu copies the name and opens the branch's pull request). The summary panel has
  // the same facts (`code_chat_environment`, `link_remote_status`, `code_chat_pull_requests`); read again when a turn
  // of this chat ends (Claude may have switched branch) and when the window comes back.
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import { openContextMenu } from '../../ui/contextMenu.svelte.js';
  import { openExternalLink } from '../../core/externalLinks.js';
  import { toast } from '../../ui/toast.svelte.js';
  import ConfirmDialog from '../../ui/ConfirmDialog.svelte';
  import { REMOTE_ASK, remoteStatus, remoteOn, toggleRemote, remoteOnEverywhere } from './remoteControl.js';

  /** `conversation`: the chat; `workspace`: its workspace ({name, path}). */
  let { conversation = null, workspace = null } = $props();

  let env = $state(null);
  let remote = $state(null);
  let pr = $state(null);
  let askingRemote = $state(false);
  let seq = 0;

  async function load() {
    const mine = ++seq;
    const ws = workspace?.name ?? null;
    if (conversation == null && !ws) {
      env = remote = pr = null;
      return;
    }
    try {
      const got = await invoke('code_chat_environment', { conversation, workspace: ws });
      if (mine !== seq) return;
      env = got;
      remote = got?.name ? await remoteStatus(got.name) : null;
      if (mine !== seq) return;
      pr = null;
      if (got?.repo && got?.branch) {
        const prs = await invoke('code_chat_pull_requests', { conversation, workspace: ws, fresh: false }).catch(() => null);
        if (mine === seq) pr = (prs?.list ?? []).find((p) => p.state === 'open' || p.state === 'draft') ?? (prs?.list ?? [])[0] ?? null;
      }
    } catch {
      if (mine === seq) env = remote = pr = null;
    }
  }

  $effect(() => {
    void conversation;
    void workspace?.name;
    load();
  });
  $effect(() => {
    let timer = null;
    const soon = () => {
      clearTimeout(timer);
      timer = setTimeout(load, 800);
    };
    // A turn of this chat over (Claude may have switched branch or made a pull request).
    const un = listen('yap-agent', (e) => {
      const p = e.payload;
      if (p?.conversation != null && p.conversation === conversation && /^(done|failed|stopped|interrupted)$/.test(p.status ?? '')) soon();
    });
    const onFocus = () => soon();
    window.addEventListener('focus', onFocus);
    return () => {
      clearTimeout(timer);
      window.removeEventListener('focus', onFocus);
      un.then((f) => f()).catch(() => {});
    };
  });

  const branch = $derived(env?.repo && env?.exists ? env.branch || (env.detached ? 'Detached' : 'No branch') : '');
  const rcOn = $derived(remoteOn(remote));

  async function flipRemote() {
    if (!remote || !env?.name) return;
    try {
      // (Settings → Phone's switch off: asked once, with what it allows — the summary's way.)
      if ((await toggleRemote(env.name, remote)) === 'ask') {
        askingRemote = true;
        return;
      }
    } catch (e) {
      toast({ title: "Couldn't change Remote Control", description: String(e?.message ?? e), variant: 'destructive' });
    }
    remote = await remoteStatus(env.name);
  }
  async function rcEverywhere() {
    try {
      await remoteOnEverywhere(env.name);
    } catch (e) {
      toast({ title: "Couldn't turn Remote Control on", description: String(e?.message ?? e), variant: 'destructive' });
    }
    askingRemote = false;
    setTimeout(async () => (remote = await remoteStatus(env.name)), 400);
  }

  function localMenu(e) {
    const items = [{ note: `Claude Code works on this PC, in ${env?.path || workspace?.path || 'its folder'}.` }];
    if (remote) {
      items.push({ separator: true });
      items.push({ label: 'Remote Control', checked: rcOn, toggle: true, onselect: flipRemote });
      items.push({ note: rcOn ? 'Your paired phones can follow it and send it work.' : 'On: your paired phones can follow it and send it work.' });
    }
    openContextMenu(e, items, { label: 'Where it works' });
  }

  async function copyBranch() {
    try {
      await navigator.clipboard.writeText(env?.branch ?? '');
      toast({ title: 'Branch name copied' });
    } catch {
      /* the clipboard said no */
    }
  }
  function branchMenu(e) {
    const items = [{ note: env?.worktree ? `${branch} · a worktree of this chat's own: its changes stay on this branch.` : env?.detached ? 'Not on a branch (a detached HEAD).' : `The branch ${env?.name ?? 'its folder'} is on.` }];
    if (env?.branch) items.push({ label: 'Copy branch name', icon: 'copy', onselect: copyBranch });
    if (pr?.url) items.push({ label: `Open pull request #${pr.number}`, icon: 'open', onselect: () => openExternalLink(pr.url) });
    openContextMenu(e, items, { label: 'Branch' });
  }
</script>

{#if env}
  <button type="button" class="echip local" aria-haspopup="menu" title={`Runs on this PC${rcOn ? ' · Remote Control on' : ''}`} data-testid="chat-local-chip" data-remote={rcOn ? 'on' : 'off'} onclick={localMenu}>
    <svg class="eglyph" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="4" width="18" height="12" rx="2" /><path d="M8 20h8M12 16v4" /></svg>
    <span class="elabel">Local</span>
    {#if rcOn}<span class="edot" aria-label="Remote Control on"></span>{/if}
  </button>
  {#if branch}
    <button type="button" class="echip branch" aria-haspopup="menu" title={env.worktree ? `${branch} (its own worktree)` : branch} data-testid="chat-branch-chip" data-branch={env.branch ?? ''} data-worktree={env.worktree ? 'true' : 'false'} onclick={branchMenu}>
      <svg class="eglyph" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="6" cy="6" r="2" /><circle cx="6" cy="18" r="2" /><circle cx="18" cy="8" r="2" /><path d="M6 8v8M18 10c0 4-6 3-11 6" /></svg>
      <span class="elabel">{branch}</span>
    </button>
  {/if}
{/if}

<ConfirmDialog bind:open={askingRemote} title={REMOTE_ASK.title} body={REMOTE_ASK.body} confirmLabel={REMOTE_ASK.confirmLabel} danger={false} onconfirm={rcEverywhere} />

<style>
  /* Quiet beside the workspace chip, as the Claude app's: no border until hovered. */
  .echip {
    flex: 0 1 auto;
    min-width: 0;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    max-width: 180px;
    height: 26px;
    padding: 0 8px;
    border: 1px solid transparent;
    border-radius: var(--yap-r-full);
    background: none;
    color: var(--yap-paper-muted);
    font: inherit;
    font-size: 11.5px;
    white-space: nowrap;
    cursor: pointer;
    transition:
      background var(--yap-dur),
      color var(--yap-dur);
  }
  /* Short: never cut. The branch gives way first in a narrow thread (down to its mark), before the model's name. */
  .echip.local {
    flex: none;
  }
  .echip.branch {
    flex: 0 6 auto;
    min-width: 30px;
  }
  /* **A narrow box** (19 Dec 2026: the chat at 340 px beside an agent's tab, its foot 300 px — every chip at its
     least and the model chip squeezed to nothing, the context ring past the edge): the branch gives way first, then
     Local's word (its icon stays, the word in its title); the model chip and the ring keep their room. */
  @container cfoot (max-width: 420px) {
    .echip.branch {
      display: none;
    }
  }
  @container cfoot (max-width: 360px) {
    .echip.local .elabel {
      display: none;
    }
  }
  .echip:hover {
    background: var(--yap-paper-s2);
    color: var(--yap-paper-ink);
  }
  .echip:focus-visible {
    outline: 2px solid var(--yap-primary);
    outline-offset: 1px;
  }
  .eglyph {
    flex: none;
    width: 13px;
    height: 13px;
  }
  .elabel {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .edot {
    flex: none;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--yap-success, var(--yap-code));
  }
</style>
