<script>
  // **A Code chat stopped at the Claude plan's limit, set to carry on** (agents/carry_on.rs, 15 Dec 2026; the
  // maintainer: "if a plan hits limits and I'm away I'd like for it to keep continuing when it resets"): when Yap
  // tells its Claude to carry on, at the thread's foot just above the box, and Don't carry on. Anything sent to the
  // chat's Claude first takes its place.
  import { invoke } from '@tauri-apps/api/core';
  import { carryOnWhen } from '../../core/agents.js';

  /** `at`: when it carries on (unix seconds); `conversation`: the chat; `who`: whose plan ("Claude", or the model of
   * Yap's own harness — "ChatGPT", whose limit says no reset time, so it tries again every 30 minutes). */
  let { at, conversation, who = 'Claude' } = $props();

  let now = $state(Date.now() / 1000);
  $effect(() => {
    const t = setInterval(() => (now = Date.now() / 1000), 30_000);
    return () => clearInterval(t);
  });
  const when = $derived(carryOnWhen(at, now));
  let busy = $state(false);

  async function cancel() {
    busy = true;
    try {
      await invoke('code_carry_on_cancel', { conversation });
    } finally {
      busy = false;
    }
  }
</script>

<div class="carryon" role="status" data-testid="chat-carry-on" data-at={at}>
  <svg class="cicon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    <path d="M20 12a8 8 0 1 1-2.34-5.66" /><path d="M20 4v5h-5" /><path d="M12 8v4l2.5 1.5" />
  </svg>
  {#if who === 'Claude'}
    <span class="ctext">Carries on by itself {when}, when your Claude plan's limit resets.</span>
  {:else}
    <span class="ctext">Tries again by itself {when}, in case your {who} plan's limit has reset.</span>
  {/if}
  <button type="button" class="cbtn" onclick={cancel} disabled={busy} data-testid="chat-carry-on-cancel" title="Leave it stopped: you'll carry it on yourself">Don't carry on</button>
</div>

<style>
  .carryon {
    box-sizing: border-box;
    display: flex;
    align-items: center;
    gap: 8px;
    width: min(640px, 100%);
    margin: 8px 0 4px;
    padding: 7px 8px 7px 12px;
    border: 1px solid var(--yap-paper-rule);
    border-radius: 10px;
    background: var(--yap-paper-s1);
    color: var(--yap-paper-text-2);
    font-size: 12.5px;
    line-height: 1.4;
  }
  .cicon {
    flex: 0 0 auto;
    width: 15px;
    height: 15px;
    color: var(--yap-code);
  }
  .ctext {
    flex: 1 1 auto;
    min-width: 0;
  }
  .cbtn {
    flex: 0 0 auto;
    padding: 4px 10px;
    border: 1px solid var(--yap-paper-rule);
    border-radius: var(--yap-r);
    background: var(--yap-paper);
    color: var(--yap-paper-ink);
    font: inherit;
    font-size: 12px;
    cursor: pointer;
  }
  .cbtn:hover:not(:disabled) {
    background: var(--yap-paper-s2);
  }
  .cbtn:disabled {
    opacity: 0.6;
    cursor: default;
  }
  .cbtn:focus-visible {
    outline: 2px solid var(--yap-focus-ring);
    outline-offset: 1px;
  }
</style>
