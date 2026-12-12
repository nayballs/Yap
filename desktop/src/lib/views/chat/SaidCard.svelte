<script>
  // "What you said" while recording (recording/voice.rs), as a card beside the
  // recording — in Chat's box before it's sent, in the thread after (12 Dec 2026,
  // the maintainer: "it should be a card as well, so you can see what was
  // transcribed, just like the others"): its first words and how many lines; a
  // click opens every line with its moment (SaidViewer).
  import SaidViewer from './SaidViewer.svelte';
  import { clock } from './recordings.svelte.js';

  /** `said`: [{ tMs, text }]; `width` × `height`: the card's size (the recording's tile beside it); `length`: the recording's ms. */
  let { said, width = 120, height = 86, length = 0 } = $props();

  let open = $state(false);
  const first = $derived(said?.[0]?.text ?? '');
</script>

<button
  type="button"
  class="shotframe saidcard"
  style:width="{width}px"
  style:height="{height}px"
  data-testid="chat-recording-said-card"
  title="What you said while recording"
  aria-label={`What you said while recording: ${said.length} ${said.length === 1 ? 'line' : 'lines'}`}
  onclick={() => (open = true)}
>
  <span class="shead">
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="9" y="3" width="6" height="11" rx="3" /><path d="M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21" /></svg>
    What you said
  </span>
  <span class="sfirst">{first}</span>
  <span class="sfoot">{said.length} {said.length === 1 ? 'line' : 'lines'}{#if said[0]} · from {clock(said[0].tMs)}{/if}</span>
</button>

{#if open}
  <SaidViewer {said} {length} onclose={() => (open = false)} />
{/if}

<style>
  .saidcard {
    display: flex;
    flex: 0 0 auto;
    flex-direction: column;
    gap: 3px;
    padding: 8px 9px;
    border: 0;
    background: var(--yap-s1);
    color: var(--yap-text);
    text-align: left;
    cursor: pointer;
    overflow: hidden;
  }
  .shead {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    color: var(--yap-muted);
    font-size: 10.5px;
    font-weight: 600;
    white-space: nowrap;
  }
  .shead svg {
    width: 12px;
    height: 12px;
    flex: 0 0 auto;
  }
  .sfirst {
    display: -webkit-box;
    flex: 1 1 auto;
    min-height: 0;
    overflow: hidden;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    font-size: 11.5px;
    line-height: 1.3;
  }
  .sfoot {
    color: var(--yap-muted);
    font-size: 10px;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
</style>
