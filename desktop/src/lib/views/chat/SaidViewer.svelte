<script>
  // Every line said while recording, each with its moment (recording/voice.rs),
  // opened from its card (SaidCard): over the scrim as a screenshot opens, a
  // click outside or Esc closes it; Copy takes the lines with their moments.
  import { onMount } from 'svelte';
  import { clock } from './recordings.svelte.js';

  let { said, length = 0, onclose } = $props();

  let el = $state(null);
  let copied = $state(false);
  onMount(() => {
    const before = document.activeElement;
    el?.focus({ preventScroll: true });
    return () => {
      if (before?.isConnected) before.focus?.({ preventScroll: true });
    };
  });
  function keydown(e) {
    if (e.key !== 'Escape') return;
    e.preventDefault();
    e.stopPropagation();
    onclose();
  }
  async function copy(e) {
    e.stopPropagation();
    try {
      await navigator.clipboard.writeText(said.map((s) => `${clock(s.tMs)}  ${s.text}`).join('\n'));
      copied = true;
      setTimeout(() => (copied = false), 1500);
    } catch {
      // (The clipboard refused: nothing to say.)
    }
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<div class="saidview" bind:this={el} role="dialog" aria-label="What you said while recording" aria-modal="true" tabindex="-1" data-testid="said-viewer" onclick={onclose} onkeydown={keydown}>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="spanel" onclick={(e) => e.stopPropagation()}>
    <header>
      <strong>What you said</strong>
      {#if length}<span class="slen">while recording · {clock(length)}</span>{/if}
      <button type="button" class="scopy" onclick={copy}>{copied ? 'Copied' : 'Copy'}</button>
      <button type="button" class="sclose" aria-label="Close" onclick={onclose}>
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" aria-hidden="true"><path d="M7 7l10 10M17 7 7 17" /></svg>
      </button>
    </header>
    <ol>
      {#each said as s, i (i)}
        <li><span class="sat">{clock(s.tMs)}</span><span>{s.text}</span></li>
      {/each}
    </ol>
  </div>
</div>

<style>
  .saidview {
    position: fixed;
    inset: 0;
    z-index: 60;
    display: grid;
    place-items: center;
    padding: 32px;
    background: var(--yap-shot-scrim);
  }
  .saidview:focus {
    outline: none;
  }
  .spanel {
    display: flex;
    flex-direction: column;
    width: min(560px, 100%);
    max-height: min(70vh, 640px);
    border-radius: 12px;
    background: var(--yap-s1);
    box-shadow: var(--yap-shadow-modal);
    color: var(--yap-text);
    overflow: hidden;
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 12px 12px 10px 16px;
    border-bottom: 1px solid var(--yap-border);
    font-size: 13.5px;
  }
  .slen {
    color: var(--yap-muted);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }
  .scopy {
    margin-left: auto;
    padding: 3px 10px;
    border: 1px solid var(--yap-border);
    border-radius: 7px;
    background: transparent;
    color: var(--yap-text);
    font-size: 12px;
    cursor: pointer;
  }
  .sclose {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    padding: 0;
    border: 0;
    border-radius: 7px;
    background: transparent;
    color: var(--yap-muted);
    cursor: pointer;
  }
  .sclose svg {
    width: 15px;
    height: 15px;
  }
  .scopy:hover,
  .sclose:hover {
    background: var(--yap-s3);
  }
  ol {
    margin: 0;
    padding: 8px 16px 14px;
    overflow: auto;
    list-style: none;
  }
  li {
    display: flex;
    gap: 12px;
    padding: 5px 0;
    font-size: 13.5px;
    line-height: 1.45;
  }
  .sat {
    flex: 0 0 auto;
    min-width: 34px;
    color: var(--yap-muted);
    font-variant-numeric: tabular-nums;
  }
</style>
