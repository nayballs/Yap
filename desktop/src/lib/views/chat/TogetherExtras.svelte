<script>
  // **Models together** (agents/together.rs), under an answer in a chat with two models:
  // - a talk's agreed plan (its `<agreed>` block) as a card, with "Build it, ChatGPT" / "Build it, Claude" — the
  //   person's own message to that model when clicked;
  // - under a check (Yap's "Claude is checking ChatGPT's last turn" line before it): "Ask ChatGPT to fix" and
  //   "Fix it, Claude", each the person's message;
  // - under the chat's latest answer, with nothing handed on: "Ask ChatGPT to check" (Claude to check ChatGPT's) —
  //   a turn that only looks (`together_check`).
  import ProviderMark from './ProviderMark.svelte';
  import { together, markOf, nameOf, agreedPlan, checkLineFor, speakerOf, builders } from './together.svelte.js';

  let { chat, m, i } = $props();

  const s = $derived(together.state);
  const me = $derived(speakerOf(s, m));
  const other = $derived(me ? (s.members.find((x) => x.key !== me.key) ?? null) : null);
  const check = $derived(me ? checkLineFor(s, chat.messages, i, me.key) : null);
  const plan = $derived(me && !m.streaming ? agreedPlan(m.text) : null);
  const latest = $derived.by(() => {
    for (let j = chat.messages.length - 1; j >= 0; j--) {
      const x = chat.messages[j];
      if (x?.role === 'assistant' && !x.kind) return j === i;
    }
    return false;
  });
  const busy = $derived(chat.sending || !!s?.chain || together.busy);
  const send = (text) => chat.send({ text });
</script>

{#if me && !m.streaming}
  {#if plan?.length}
    <div class="tplan" data-testid="together-plan">
      <div class="phd">Agreed plan</div>
      <ul>
        {#each plan as p, n (n)}<li>{p}</li>{/each}
      </ul>
      <div class="pacts">
        {#each builders(s.members, me.key) as b, n (b.key)}
          <button type="button" class:pri={n === 0} data-testid={`together-build-${b.key}`} disabled={busy} onclick={() => send(`${b.name}, build the agreed plan.`)}>
            Build it, {b.name}
          </button>
        {/each}
      </div>
    </div>
  {/if}
  {#if check}
    <div class="tacts" data-testid="together-check-actions">
      <button type="button" class="pri" data-testid={`together-fix-${check.of}`} disabled={busy} onclick={() => send(`${nameOf(check.of)}, fix what ${me.name} found.`)}>
        Ask {nameOf(check.of)} to fix
      </button>
      <button type="button" data-testid={`together-fix-${me.key}`} disabled={busy} onclick={() => send(`${me.name}, fix what you found.`)}>Fix it, {me.name}</button>
    </div>
  {:else if latest && other && !s.chain}
    <div class="tacts quiet">
      <button type="button" data-testid={`together-check-${other.key}`} disabled={busy} title={`${other.name} looks over ${me.name}'s last turn — reading only — and says what's right and what's wrong`} onclick={() => together.check(other.key)}>
        <ProviderMark icon={markOf(other.key)} size={13} />
        Ask {other.name} to check
      </button>
    </div>
  {/if}
{/if}

<style>
  .tplan {
    max-width: var(--yap-answer-width, 78%);
    margin: 4px 0 6px;
    border: 1px solid var(--yap-paper-s2-strong);
    border-radius: 12px;
    background: var(--yap-paper-card);
    overflow: hidden;
  }
  .phd {
    padding: 8px 12px;
    font-weight: 650;
    font-size: 14px;
    background: color-mix(in srgb, var(--yap-paper-ring) 60%, var(--yap-paper-card));
  }
  .tplan ul {
    margin: 0;
    padding: 8px 12px 4px 30px;
    font-size: 14px;
  }
  .tplan li {
    margin: 2px 0;
  }
  .pacts,
  .tacts {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .pacts {
    padding: 6px 12px 12px;
  }
  .tacts {
    margin: 2px 0 6px;
  }
  button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font: inherit;
    font-size: 13px;
    padding: 5px 12px;
    min-height: 30px;
    border-radius: 8px;
    border: 1px solid var(--yap-paper-s2-strong);
    background: var(--yap-paper-card);
    color: var(--yap-paper-ink);
    cursor: pointer;
  }
  button.pri {
    background: var(--yap-paper-ink);
    border-color: var(--yap-paper-ink);
    color: var(--yap-paper-card);
  }
  .tacts.quiet button {
    border-style: dashed;
    color: var(--yap-paper-muted);
  }
  .tacts.quiet button:hover:not(:disabled) {
    color: var(--yap-paper-ink);
    background: var(--yap-paper-s1);
  }
  button:disabled {
    opacity: 0.55;
    cursor: default;
  }
  button:focus-visible {
    outline: none;
    box-shadow: 0 0 0 3px var(--yap-paper-ring);
  }
</style>
