<script>
  // The Chat view's model chip: the model the next message goes to,
  // resolved the way chat_send resolves it (ai/ai_model.rs: the Chat scope,
  // else the Dictation Cleanup endpoint, the on-device model included) —
  // the provider's mark, the model, "· Groq" / "· On this PC" — and its
  // warnings: "no note tools" (a local model under 4B, or one its provider
  // says can't call tools: answers come from a plain search of the notes)
  // and "no longer offered" (the provider's live list dropped it). A cloud
  // model's effort follows its name, as the Claude Code app shows it
  // ("Claude Opus 5.5 Extra", core/effort.js; ai/effort.rs), and "Fast" when
  // fast mode is on.
  //
  // Click → ChatModelPicker.svelte, "Switch the Chat model": a provider
  // rail with every provider's models, connecting a provider in place, and
  // On this PC (Yap's on-device models, downloaded right there, and
  // self-hosted servers). It changes the Chat scope only (chat_set_model,
  // saved like Settings saves; Settings adopts it from
  // `yap-chat-model-changed`). With no AI set up it opens too: connecting
  // one is right there.
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import { onMount, tick } from 'svelte';
  import ProviderMark from './ProviderMark.svelte';
  import { modelName, providerName, modelIcon, whereItRuns, noLongerOffered } from '../../core/aiModel.js';
  import { loadCatalog } from '../../stores/modelCatalog.svelte.js';
  import { refreshLocal, local, pushRecent } from './chatModels.svelte.js';
  import { chipContextLine } from '../../core/localContext.js';
  import { isKeyed } from '../../core/providers.js';
  import { menuOrDialogOpen } from '../../ui/contextMenu.svelte.js';
  import { effortLabel, effortNow } from '../../core/effort.js';
  import { createExternalLinkHandler } from '../../core/externalLinks.js';
  import { loadClaudePlan } from '../../stores/claudePlan.svelte.js';
  import PlanUsageRing from './PlanUsageRing.svelte';

  // Chat on the person's ChatGPT plan (Sign in with ChatGPT): "Using
  // ChatGPT plan" by the model, and "Manage usage" (OpenAI's UI rules). On an
  // OpenAI API key, "OpenAI API key": the picker's one ChatGPT entry has
  // both ways, so the chip says which pays (2026-11-02).
  const USAGE_URL = 'https://chatgpt.com/settings/usage';
  // Claude the same way (2026-11-07): your Claude plan (your own Claude
  // Code, ai/claude_plan.rs) or an Anthropic API key. On the plan, the usage
  // ring in place of Manage usage (PlanUsageRing.svelte: "Plan usage
  // limits", its See all to the plan's usage page).
  const CLAUDE_USAGE_URL = 'https://claude.ai/settings/usage';
  const PAYS = { chatgpt: 'Using ChatGPT plan', openai: 'OpenAI API key', 'claude-plan': 'Using Claude plan', anthropic: 'Anthropic API key' };

  // `quiet`: no pill, just the words (under the Chat composer, as Claude
  // Code shows its model). `conversationId`: the open conversation (the
  // plan's usage ring says how full it is). `own`: a side chat's own engine
  // (`{provider, model, effort}`, agents/linked.rs `Engine`, 25 Dec 2026): it
  // works on the other model than Chat's (Claude beside ChatGPT), so the chip
  // shows that one, and a click offers Chat's model instead (`ongiveback`).
  let { onopensettings = null, quiet = false, conversationId = null, own = null, ongiveback = null } = $props();

  const ownModel = $derived(own ? { provider: own.provider, id: own.model } : null);
  const ownWho = $derived(own?.provider === 'chatgpt' ? 'ChatGPT' : 'Claude');
  let ownOpen = $state(false);

  let status = $state(null);
  let open = $state(false);
  let wrapEl = $state(null);
  let chipEl = $state(null);

  const model = $derived(status?.ready ? status.model : null);
  // The provider's live list no longer has the chat model (modelCatalog.js).
  const gone = $derived(noLongerOffered(model));
  const GONE = $derived(gone ? `${providerName(model)} no longer offers ${modelName(model)}. Pick another model.` : '');
  const NO_TOOLS =
    "It's too small for Yap's note tools: answers come from a plain search of your notes, and it can't change them.";
  const NO_TOOLS_SAID = "Its provider says it can't use Yap's note tools: answers come from a plain search of your notes.";
  // A cloud model without note tools is one its provider said can't call them.
  const noToolsLine = $derived(
    model && isKeyed(model.provider) ? NO_TOOLS_SAID : NO_TOOLS
  );
  // The on-device model's context ("Context: 8K tokens"), in the tooltip.
  const ctxLine = $derived(model?.provider === 'ondevice' ? chipContextLine(status?.context) : '');
  // Its effort ("Extra"), and fast mode.
  const effort = $derived(model ? effortLabel(effortNow(status?.effort)) : '');
  const fast = $derived(!!model && status?.effort?.fast === true);
  const prov = $derived(model ? PAYS[model.provider] || providerName(model) : '');
  const chipLabel = $derived(
    !status
      ? ''
      : !model
        ? 'No AI model. Set one up'
        : `Chat model: ${modelName(model)}, ${prov}.${effort ? ` Effort: ${effort}.` : ''}${fast ? ' Fast mode.' : ''}${status.tools ? '' : ` ${noToolsLine}`}${gone ? ` ${GONE}` : ''} Change model`
  );

  export async function refresh() {
    try {
      status = await invoke('ai_model_status', { scope: 'chat' });
    } catch {
      /* keep the last one */
    }
  }

  /** What Recent keeps of the model in use (so it lists it too). */
  function currentEntry() {
    if (!model) return null;
    if (model.provider === 'ondevice') {
      const st = local.status;
      return { provider: 'ondevice', model: '', file: st?.activeFile || st?.modelFile || '', baseUrl: '' };
    }
    if (model.provider === 'local' || model.provider === 'custom') {
      const s = (status.servers || []).find((x) => x.provider === model.provider && x.host === status.host);
      return s ? { provider: model.provider, model: model.id, file: '', baseUrl: s.baseUrl } : null;
    }
    return { provider: model.provider, model: model.id, file: '', baseUrl: '' };
  }

  async function onChip() {
    if (open) {
      close(true);
      return;
    }
    // The providers' live lists too (a day-old one is checked behind it),
    // and the on-device models on this PC. On your Claude plan: Claude Code
    // looked at behind it (a sign-out since takes its marker away).
    if (model?.provider === 'claude-plan') loadClaudePlan();
    await Promise.all([refresh(), loadCatalog(), refreshLocal()]);
    const cur = currentEntry();
    if (cur && (cur.provider !== 'ondevice' || cur.file)) pushRecent(cur);
    open = true;
  }

  function close(focusChip) {
    open = false;
    if (focusChip) tick().then(() => chipEl?.focus());
  }

  /** Open the picker (Chat's "Choose another model…" for a screenshot). */
  export function openPicker() {
    if (!open) onChip();
  }

  // Outside the chip and its picker: closed. On pointerdown (the path is
  // taken as the event starts, so a row the click re-renders still counts
  // as inside). Not while a row's menu or its confirm dialog is up (they're
  // drawn outside it): a click there is theirs, and Uninstall's row moves
  // to Download in front of you.
  function onWindowPointer(e) {
    if (open && wrapEl && !menuOrDialogOpen() && !e.composedPath().includes(wrapEl)) close(false);
    if (ownOpen && wrapEl && !e.composedPath().includes(wrapEl)) ownOpen = false;
  }

  onMount(() => {
    refresh();
    // A switch here or in another window, the sidecar coming up, and any
    // save from Settings: read it again.
    const uns = [listen('yap-chat-model-changed', refresh), listen('yap-config-saved', refresh)];
    loadCatalog();
    return () => uns.forEach((u) => u.then((f) => f()));
  });
</script>

<svelte:window onpointerdowncapture={onWindowPointer} />

<div class="modelchip" bind:this={wrapEl}>
  {#if ownModel}
    <button
      class="chip"
      class:quiet
      aria-label={`This side chat works on ${ownWho}: ${modelName(ownModel)}. Change`}
      aria-haspopup="dialog"
      aria-expanded={ownOpen}
      title={`${ownWho} works this side chat, whatever Chat's model is`}
      onclick={() => (ownOpen = !ownOpen)}
      data-testid="chip-own-engine"
    >
      <ProviderMark icon={modelIcon(ownModel)} glyph="spark" size={14} />
      <span class="cname">{modelName(ownModel)}</span>
      <span class="cprov">· this chat's own</span>
      <svg class="chev" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m6 15 6-6 6 6" /></svg>
    </button>
    {#if ownOpen}
      <div class="ownpop" role="dialog" aria-label="This side chat's model" data-testid="chip-own-engine-pop">
        <p>The chat that started this one picked {ownWho} for it, so it stays on {modelName(ownModel)} whatever Chat's model is.</p>
        <button
          type="button"
          class="ownbtn"
          onclick={async () => {
            ownOpen = false;
            await ongiveback?.();
          }}
          data-testid="chip-own-engine-giveback">Use Chat's model instead</button
        >
      </div>
    {/if}
  {:else if status}
    <button
      class="chip"
      class:quiet
      class:none={!model}
      bind:this={chipEl}
      aria-label={chipLabel}
      aria-haspopup="dialog"
      aria-expanded={open}
      title={model ? `${whereItRuns(model, status.host)}${ctxLine ? `\n${ctxLine}` : ''}${status.tools ? '' : `\n${noToolsLine}`}${gone ? `\n${GONE}` : ''}` : status.error || ''}
      onclick={onChip}
    >
      {#if model}
        <ProviderMark icon={modelIcon(model)} glyph={model.onThisPc ? 'pc' : 'spark'} size={14} />
        <span class="cname">{modelName(model)}</span>
        {#if effort}<span class="ceffort" data-testid="chip-effort">{effort}</span>{/if}
        {#if fast}<span class="ceffort">· Fast</span>{/if}
        <span class="cprov">· {prov}</span>
        {#if !status.tools}<span class="cnotools">· no note tools</span>{/if}
        {#if gone}<span class="cnotools">· no longer offered</span>{/if}
      {:else}
        <span class="nonemark"><ProviderMark glyph="none" size={14} /></span>
        <span class="cname">No AI model</span>
      {/if}
      <svg class="chev" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m6 15 6-6 6 6" /></svg>
    </button>
    {#if model?.provider === 'chatgpt'}
      <a class="usage" href={USAGE_URL} onclick={createExternalLinkHandler(USAGE_URL)}>Manage usage</a>
    {:else if model?.provider === 'claude-plan'}
      <PlanUsageRing {conversationId} usageUrl={CLAUDE_USAGE_URL} />
    {/if}
  {/if}

  {#if open && status}
    <!-- Its own chunk, loaded the first time it opens (the main window's
         stays under Vite's 700 kB warning, 2026-10-25). -->
    {#await import('./ChatModelPicker.svelte') then { default: ChatModelPicker }}
      <ChatModelPicker
        {status}
        anchor={chipEl}
        onclose={close}
        onstatus={(s) => (status = s)}
        {onopensettings}
      />
    {/await}
  {/if}
</div>

<style>
  /* In a narrow thread (the panel beside it) it gives way first: its name,
     then where it runs, ellipsized; never past its pill. */
  .modelchip {
    position: relative;
    flex: 0 4 auto;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .ownpop {
    position: absolute;
    bottom: calc(100% + 6px);
    left: 0;
    z-index: 20;
    width: 260px;
    padding: 10px 12px;
    border: 1px solid var(--yap-border-subtle);
    border-radius: var(--yap-r-lg);
    background: var(--yap-s1);
    box-shadow: var(--yap-shadow-popover);
    font-size: 12px;
    color: var(--yap-fg-80);
  }
  .ownpop p {
    margin: 0 0 8px;
    line-height: 1.4;
  }
  .ownbtn {
    font: inherit;
    font-weight: 600;
    padding: 4px 10px;
    border: 1px solid var(--yap-border-subtle);
    border-radius: var(--yap-r-full);
    background: var(--yap-s3);
    color: var(--yap-fg-80);
    cursor: pointer;
  }
  .ownbtn:focus-visible {
    outline: none;
    box-shadow: var(--yap-focus);
  }
  .usage {
    flex: none;
    font-size: 11.5px;
    font-weight: 600;
    color: var(--yap-link);
    text-decoration: none;
    white-space: nowrap;
  }
  .usage:hover {
    text-decoration: underline;
  }
  .usage:focus-visible {
    outline: none;
    border-radius: 3px;
    box-shadow: var(--yap-focus);
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    max-width: 100%;
    overflow: hidden;
    height: 26px;
    padding: 0 8px 0 6px;
    border: 1px solid var(--yap-border-subtle);
    border-radius: var(--yap-r-full);
    background: var(--yap-s1);
    color: var(--yap-fg-80);
    font: inherit;
    font-size: 11.5px;
    white-space: nowrap;
    cursor: pointer;
    transition:
      border-color var(--yap-dur),
      background var(--yap-dur);
  }
  .chip:hover,
  .chip[aria-expanded='true'] {
    border-color: var(--yap-border-hover);
    background: var(--yap-s3);
  }
  .chip.quiet {
    border-color: transparent;
    background: none;
    color: var(--yap-muted);
  }
  .chip.quiet .cname {
    font-weight: 500;
    color: var(--yap-fg-80);
  }
  .chip.quiet:hover,
  .chip.quiet[aria-expanded='true'] {
    border-color: transparent;
    background: var(--yap-s3);
  }
  .chip:focus-visible {
    outline: 2px solid var(--yap-primary);
    outline-offset: 1px;
  }
  .chip.none {
    color: var(--yap-warning);
    border-color: color-mix(in srgb, var(--yap-warning) 35%, var(--yap-border-subtle));
  }
  .nonemark {
    display: inline-flex;
    --pm-glyph: var(--yap-warning);
  }
  .cname {
    flex: 0 8 auto;
    min-width: 0;
    font-weight: 600;
    color: var(--yap-fg);
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .chip.none .cname {
    color: var(--yap-warning);
  }
  .cprov {
    color: var(--yap-muted);
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .ceffort {
    color: var(--yap-muted);
    flex: 0 0 auto;
    margin-left: -2px;
  }
  .cnotools {
    color: var(--yap-warning);
    flex: 0 0 auto;
  }
  .chev {
    width: 11px;
    height: 11px;
    flex: 0 0 auto;
    color: var(--yap-muted-70);
  }
</style>
