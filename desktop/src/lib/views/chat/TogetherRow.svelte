<script>
  // **Models together** (agents/together.rs, 20 Dec 2026, experimental), above a Code chat's box: with the switch on,
  // "+ Add ChatGPT" (or Claude); with two models in the chat, a chip each — its mark, name and role — the one the next
  // message goes to lit (whoever spoke last, unless you click another or start the message with a name). A chip's ⌄
  // opens its role and "Remove from chat".
  import ProviderMark from './ProviderMark.svelte';
  import { together, markOf, nameOf } from './together.svelte.js';

  let { conversation = null } = $props();

  $effect(() => together.follow(conversation));

  const s = $derived(together.conversation === conversation ? together.state : null);
  const shown = $derived(!!s?.on && conversation != null && (s.active || s.canAdd?.length));
  let editing = $state(null);
  let role = $state('');
  let roleEl = $state(null);

  function edit(m) {
    if (editing === m.key) {
      editing = null;
      return;
    }
    editing = m.key;
    role = m.role || '';
    queueMicrotask(() => roleEl?.focus());
  }
  async function saveRole() {
    const key = editing;
    editing = null;
    if (key) await together.setRole(key, role);
  }
  async function remove() {
    const key = editing;
    editing = null;
    if (key) await together.remove(key);
  }
  const editingName = $derived(s?.members?.find((m) => m.key === editing)?.name ?? '');
  // Turns Yap hands on by itself (Both, a talk, a check): who's at it now.
  const chain = $derived(s?.active ? s.chain : null);
  const chainLine = $derived(
    !chain ? '' : chain.kind === 'talk' ? `Talking it through · ${nameOf(chain.current)}'s turn` : chain.kind === 'check' ? `${nameOf(chain.current)} is checking` : `You asked both · ${nameOf(chain.current)}'s turn`,
  );
</script>

{#if shown}
  <div class="togetherrow" data-testid="together-row">
    {#if s.active}
      <span class="tlabel" title="Start a message with a model's name to pick who answers">Next goes to</span>
      {#each s.members as m (m.key)}
        <span class="tmember" class:on={s.next === m.key} class:off={!m.available}>
          <button
            type="button"
            class="tpick"
            data-testid={`together-member-${m.key}`}
            aria-pressed={s.next === m.key}
            title={m.available ? `Send the next message to ${m.name}${m.label ? ` (${m.label})` : ''}` : `${m.name} isn't available on this PC now`}
            onclick={() => together.pick(m.key)}
          >
            <ProviderMark icon={markOf(m.key)} size={14} />
            <span class="tname">{m.name}</span>
            {#if m.role}<span class="trole" data-testid={`together-role-${m.key}`}>{m.role}</span>{/if}
          </button>
          <button type="button" class="tmore" aria-label={`${m.name}'s role in this chat`} aria-expanded={editing === m.key} data-testid={`together-edit-${m.key}`} onclick={() => edit(m)}>
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m7 10 5 5 5-5" /></svg>
          </button>
        </span>
      {/each}
      {#if chain}
        <span class="tchain" role="status" data-testid="together-chain" data-kind={chain.kind}>
          <span class="tdots" aria-hidden="true"><span></span><span></span><span></span></span>
          {chainLine}
        </span>
        {#if chain.kind === 'talk'}
          <button type="button" class="tstop" data-testid="together-stop" title="Nothing more is handed on; the turn under way finishes (■ stops it)" onclick={() => together.stop()}>Stop the talk</button>
        {/if}
      {:else}
        <!-- Both answer, one after the other; or they talk it through until they agree (the next message's words are the topic). -->
        <button type="button" class="tway" class:on={s.next === 'both'} aria-pressed={s.next === 'both'} data-testid="together-both" title="Both answer the next message, one after the other — the second sees the first's answer" onclick={() => together.pick('both')}>Both</button>
        <button type="button" class="tway" class:on={s.next === 'talk'} aria-pressed={s.next === 'talk'} data-testid="together-talk" title="They talk the next message through, taking turns, until they agree on a plan — you can jump in any time" onclick={() => together.pick('talk')}>Talk it through</button>
      {/if}
    {/if}
    {#each s.canAdd ?? [] as a (a.key)}
      <button
        type="button"
        class="tadd"
        data-testid={`together-add-${a.key}`}
        disabled={!a.available || together.busy}
        title={a.available ? `Bring ${a.name} into this chat: it's told what's happened so far before its first turn` : a.key === 'chatgpt' ? "ChatGPT needs Yap's own harness on (Settings → Yap Code) and Sign in with ChatGPT" : 'Claude needs Claude Code on this PC'}
        onclick={() => together.add(a.key)}
      >
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" aria-hidden="true"><path d="M12 5v14M5 12h14" /></svg>
        <ProviderMark icon={markOf(a.key)} size={13} />
        {s.active ? a.name : `Add ${a.name} to this chat`}
      </button>
    {/each}
    {#if together.error}<span class="terr" role="alert" data-testid="together-error">{together.error}</span>{/if}
    {#if editing}
      <form
        class="tedit"
        data-testid="together-editor"
        onsubmit={(e) => {
          e.preventDefault();
          saveRole();
        }}
      >
        <label for="together-role">{editingName}'s role in this chat</label>
        <input id="together-role" bind:this={roleEl} bind:value={role} maxlength="200" placeholder="For example: builder, or plays the game and says what feels wrong" autocomplete="off" data-testid="together-role-input" />
        <div class="tbtns">
          <button type="submit" class="tsave" data-testid="together-role-save">Save</button>
          <button type="button" class="tremove" data-testid="together-remove" onclick={remove}>Remove from chat</button>
          <button type="button" class="tcancel" onclick={() => (editing = null)}>Cancel</button>
        </div>
      </form>
    {/if}
  </div>
{/if}

<style>
  .togetherrow {
    position: relative;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    margin: 0 4px 6px;
    font-size: 12.5px;
    color: var(--yap-paper-muted);
  }
  .tlabel {
    margin-right: 2px;
  }
  .tmember {
    display: inline-flex;
    align-items: stretch;
    border: 1px solid var(--yap-paper-s2-strong);
    border-radius: 999px;
    background: var(--yap-paper-card);
    overflow: hidden;
  }
  .tmember.on {
    border-color: color-mix(in srgb, var(--yap-paper-snag) 70%, transparent);
    box-shadow: 0 0 0 2px var(--yap-paper-ring);
  }
  .tmember.off {
    opacity: 0.6;
  }
  .tpick,
  .tmore,
  .tadd {
    font: inherit;
    color: var(--yap-paper-ink);
    background: none;
    border: 0;
    cursor: pointer;
  }
  .tpick {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 3px 6px 3px 8px;
    min-height: 26px;
  }
  .tname {
    font-weight: 600;
  }
  .trole {
    color: var(--yap-paper-muted);
    max-width: 18ch;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .trole::before {
    content: '· ';
  }
  .tmore {
    display: grid;
    place-items: center;
    width: 22px;
    border-left: 1px solid var(--yap-paper-s2);
    color: var(--yap-paper-muted);
  }
  .tmore svg {
    width: 13px;
    height: 13px;
  }
  .tpick:hover,
  .tmore:hover {
    background: var(--yap-paper-s1);
  }
  .tway {
    font: inherit;
    padding: 3px 10px;
    min-height: 26px;
    border: 1px solid var(--yap-paper-s2-strong);
    border-radius: 999px;
    background: var(--yap-paper-card);
    color: var(--yap-paper-ink);
    cursor: pointer;
  }
  .tway:hover {
    background: var(--yap-paper-s1);
  }
  .tway.on {
    border-color: color-mix(in srgb, var(--yap-paper-snag) 70%, transparent);
    box-shadow: 0 0 0 2px var(--yap-paper-ring);
  }
  .tchain {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--yap-paper-ink);
  }
  .tdots {
    display: inline-flex;
    gap: 3px;
  }
  .tdots span {
    width: 4px;
    height: 4px;
    border-radius: 99px;
    background: var(--yap-paper-muted);
    animation: tdot 1.2s infinite ease-in-out;
  }
  .tdots span:nth-child(2) {
    animation-delay: 0.15s;
  }
  .tdots span:nth-child(3) {
    animation-delay: 0.3s;
  }
  @keyframes tdot {
    0%,
    80%,
    100% {
      opacity: 0.3;
    }
    40% {
      opacity: 1;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .tdots span {
      animation: none;
    }
  }
  .tstop {
    font: inherit;
    padding: 3px 10px;
    min-height: 26px;
    border: 1px solid var(--yap-paper-s2-strong);
    border-radius: 999px;
    background: var(--yap-paper-card);
    color: var(--yap-paper-danger);
    cursor: pointer;
  }
  .tadd {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 3px 10px;
    min-height: 26px;
    border: 1px dashed var(--yap-paper-s2-strong);
    border-radius: 999px;
    color: var(--yap-paper-muted);
  }
  .tadd svg {
    width: 12px;
    height: 12px;
  }
  .tadd:hover:not(:disabled) {
    color: var(--yap-paper-ink);
    background: var(--yap-paper-s1);
  }
  .tadd:disabled {
    opacity: 0.55;
    cursor: default;
  }
  button:focus-visible,
  input:focus-visible {
    outline: none;
    box-shadow: 0 0 0 3px var(--yap-paper-ring);
  }
  .terr {
    color: var(--yap-paper-danger);
  }
  .tedit {
    position: absolute;
    left: 0;
    bottom: calc(100% + 6px);
    z-index: 20;
    width: min(420px, 100%);
    display: grid;
    gap: 8px;
    padding: 12px;
    border: 1px solid var(--yap-paper-s2-strong);
    border-radius: 12px;
    background: var(--yap-paper-card);
    box-shadow: 0 10px 30px -12px rgba(0, 0, 0, 0.3);
    color: var(--yap-paper-ink);
  }
  .tedit label {
    font-weight: 600;
    font-size: 13px;
  }
  .tedit input {
    font: inherit;
    font-size: 14px;
    padding: 7px 10px;
    border: 1px solid var(--yap-paper-s2-strong);
    border-radius: 8px;
    background: var(--yap-paper);
    color: var(--yap-paper-ink);
  }
  .tbtns {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .tbtns button {
    font: inherit;
    font-size: 13px;
    padding: 5px 12px;
    border-radius: 8px;
    border: 1px solid var(--yap-paper-s2-strong);
    background: var(--yap-paper-card);
    color: var(--yap-paper-ink);
    cursor: pointer;
  }
  .tbtns .tsave {
    background: var(--yap-paper-ink);
    color: var(--yap-paper-card);
    border-color: var(--yap-paper-ink);
  }
  .tbtns .tremove {
    color: var(--yap-paper-danger);
  }
</style>
