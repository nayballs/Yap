<script>
  // **A proposed side chat** (agents/linked.rs `start_chat` with `propose`,
  // 7 Dec 2026; the Claude app's "New task" card a session proposes): after
  // the turn whose Claude suggested it — its title, the workspace, the brief
  // (folded) — and Start, which makes the side chat under this one and sends
  // it the brief, or Dismiss. Once started: Open; dismissed: a quiet line.

  /** `p`: the proposal (`{id, title, brief, workspace, state, chat, engine?}`; `engine`: it works on the other model than Chat's); `onstart()`, `ondismiss()`, `onopen(chatId)`. */
  let { p, onstart, ondismiss, onopen } = $props();

  let busy = $state(false);
  let error = $state('');
  let showing = $state(false);
  const long = $derived((p.brief || '').length > 220 || (p.brief || '').split('\n').length > 3);

  async function start() {
    busy = true;
    error = '';
    try {
      await onstart?.();
    } catch (e) {
      error = String(e?.message ?? e ?? "Couldn't start it.");
    } finally {
      busy = false;
    }
  }
</script>

{#if p.state === 'dismissed'}
  <p class="dismissed" data-testid="chat-side-proposal" data-state="dismissed">Suggested side chat dismissed: {p.title}</p>
{:else}
  <div class="sidecard" role="group" aria-label={`Suggested side chat: ${p.title}`} data-testid="chat-side-proposal" data-state={p.state}>
    <div class="shead">
      <svg class="sicon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M6 4v8a4 4 0 0 0 4 4h8" /><path d="m15 13 3 3-3 3" /></svg>
      <span class="skind">{p.state === 'started' ? 'Side chat started' : 'Suggested side chat'}</span>
      {#if p.workspace}<span class="sws">· {p.workspace}</span>{/if}
      {#if p.engine}<span class="sws" data-testid="chat-side-proposal-engine">· {p.engine.provider === 'chatgpt' ? 'ChatGPT' : 'Claude'}</span>{/if}
    </div>
    <p class="stitle">{p.title}</p>
    {#if p.brief}
      <p class="sbrief" class:folded={long && !showing} data-testid="chat-side-proposal-brief">{p.brief}</p>
      {#if long}
        <button type="button" class="smore" onclick={() => (showing = !showing)}>{showing ? 'Show less' : 'Show the brief'}</button>
      {/if}
    {/if}
    {#if error}
      <p class="serror" role="alert">{error}</p>
    {/if}
    <div class="sbtns">
      {#if p.state === 'started'}
        <button type="button" class="sbtn first" onclick={() => onopen?.(p.chat)} disabled={p.chat == null} data-testid="chat-side-proposal-open">Open</button>
      {:else}
        <button type="button" class="sbtn first" disabled={busy} onclick={start} data-testid="chat-side-proposal-start">{busy ? 'Starting…' : 'Start'}</button>
        <button type="button" class="sbtn" disabled={busy} onclick={() => ondismiss?.()} data-testid="chat-side-proposal-dismiss">Dismiss</button>
      {/if}
    </div>
  </div>
{/if}

<style>
  .sidecard {
    box-sizing: border-box;
    width: min(560px, 100%);
    margin: 8px 0 2px;
    padding: 10px 12px;
    border: 1px solid var(--yap-paper-rule);
    border-radius: 10px;
    background: var(--yap-paper-s1);
    color: var(--yap-paper-ink);
    font-size: 13px;
    line-height: 1.45;
  }
  .shead {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--yap-paper-muted);
    font-size: 12px;
  }
  .sicon {
    width: 13px;
    height: 13px;
    color: var(--yap-code);
  }
  .skind {
    font-weight: 600;
  }
  .stitle {
    margin: 4px 0 0;
    font-weight: 650;
    overflow-wrap: anywhere;
  }
  .sbrief {
    margin: 4px 0 0;
    color: var(--yap-paper-muted);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .sbrief.folded {
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .smore {
    margin-top: 2px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--yap-paper-muted);
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }
  .smore:hover {
    color: var(--yap-paper-ink);
  }
  .serror {
    margin: 6px 0 0;
    color: var(--yap-paper-danger);
    font-size: 12px;
  }
  .sbtns {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 9px;
  }
  .sbtn {
    height: 28px;
    padding: 0 12px;
    border: 1px solid var(--yap-paper-rule);
    border-radius: 999px;
    background: var(--yap-paper);
    color: var(--yap-paper-ink);
    font: inherit;
    font-size: 12.5px;
    font-weight: 600;
    cursor: pointer;
  }
  .sbtn.first {
    border-color: var(--yap-primary-line);
    background: var(--yap-primary);
    color: var(--yap-primary-fg);
  }
  .sbtn:hover:not(:disabled) {
    background: var(--yap-paper-s2);
  }
  .sbtn.first:hover:not(:disabled) {
    background: var(--yap-primary-hover);
  }
  .sbtn:focus-visible,
  .smore:focus-visible {
    outline: 2px solid var(--yap-focus-ring);
    outline-offset: 1px;
  }
  .sbtn:disabled {
    cursor: default;
    opacity: 0.55;
  }
  .dismissed {
    margin: 6px 0 2px;
    color: var(--yap-paper-muted);
    font-size: 12px;
  }
</style>
