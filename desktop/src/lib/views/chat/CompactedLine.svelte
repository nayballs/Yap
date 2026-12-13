<script>
  // **A compaction while the person was away** (agents/away.rs, 13 Dec 2026: the Claude app's "Compacted session
  // while you were away · from 422.5K tokens ›"): a quiet line in a Code chat's thread where Claude Code summarised
  // the session, how full it was, and — on a click — the summary Claude goes on from. `c`: `{at, ts, before, after,
  // summary}` (agents/menu.rs `Compacted`).
  import { renderMarkdown } from '../../core/markdown.js';
  import { roughTokens } from './codeMenu.svelte.js';

  let { c } = $props();
  let open = $state(false);
  const words = $derived(`Compacted while you were away · from ${roughTokens(c.before)} tokens`);
  const tip = 'Claude Code summarised the conversation here to free up context: Claude goes on from the summary. Every message stays here for you.';
</script>

<div class="compacted" data-testid="chat-compacted">
  {#if c.summary}
    <button type="button" class="cline" aria-expanded={open} title={tip} onclick={() => (open = !open)}>
      <span class="ctext">{words}</span>
      <svg class="chev" class:down={open} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9 6l6 6-6 6" /></svg>
    </button>
    {#if open}
      <div class="csum" data-testid="chat-compacted-summary">{@html renderMarkdown(c.summary)}</div>
    {/if}
  {:else}
    <span class="cline still" title={tip}><span class="ctext">{words}</span></span>
  {/if}
</div>

<style>
  /* In line with the work's words (AgentWork's 13 px), at their size and colour. */
  .compacted {
    align-self: flex-start;
    display: flex;
    flex-direction: column;
    gap: 6px;
    box-sizing: border-box;
    width: min(620px, 86%);
    margin: 4px 0;
    padding: 0 2px 0 13px;
    font-size: calc(12.5px * var(--yap-reading-scale, 1));
    line-height: 1.5;
  }
  .cline {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    align-self: flex-start;
    min-width: 0;
    max-width: 100%;
    margin: 0;
    padding: 1px 4px 1px 0;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--yap-muted);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .cline.still {
    cursor: default;
  }
  button.cline:hover {
    color: var(--yap-fg-80);
  }
  button.cline:focus-visible {
    outline: 2px solid var(--yap-primary-line);
    outline-offset: 1px;
  }
  .ctext {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .chev {
    flex: 0 0 auto;
    width: 13px;
    height: 13px;
    opacity: 0.8;
    transition: transform 120ms ease;
  }
  .chev.down {
    transform: rotate(90deg);
  }
  /* The summary: quiet, scrolled when long, a hairline to its left (as a thought in the Thinking view). */
  .csum {
    max-height: 320px;
    overflow: auto;
    padding: 2px 8px 2px 10px;
    border-left: 2px solid var(--yap-border-subtle);
    color: var(--yap-muted);
    font-family: var(--yap-font-reading);
    overflow-wrap: anywhere;
  }
  .csum :global(p) {
    margin: 0 0 6px;
  }
  .csum :global(p:last-child) {
    margin-bottom: 0;
  }
  .csum :global(ul),
  .csum :global(ol) {
    margin: 0 0 6px;
    padding-left: 18px;
  }
  .csum :global(:is(h1, h2, h3, h4)) {
    margin: 8px 0 4px;
    font-size: 1em;
    font-weight: 650;
  }
  .csum :global(code) {
    font-family: ui-monospace, Consolas, monospace;
    font-size: 0.92em;
  }
  :global(:root[data-motion='reduced']) .chev {
    transition: none;
  }
</style>
