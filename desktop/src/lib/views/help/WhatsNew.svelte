<script>
  // **What's new** (10 Dec 2026; the maintainer: "a game type changelog
  // screen … every update gets this screen … when you boot up the app it
  // shows What's new", with "places for pictures"): this version's patch
  // notes, the entries bundled with it (lib/whatsNew/entries/,
  // core/patchNotes.js) grouped by day, each New, Improved or Fixed, with its
  // picture when it has one. Opened by itself after an update restart with
  // what's new since this PC last looked (stores/updates.svelte.js), and from
  // Help and Settings → About with everything. Its one bold thing: the
  // release's own waveform across the top, drawn from the version (the same
  // version, the same shape), rising once as it opens. An update waiting to
  // install says so under it. Esc, ✕, Got it or the scrim close it, and
  // what it showed is then seen.
  import { onMount, tick } from 'svelte';
  import { renderMarkdown } from '../../core/markdown.js';
  import { markdownVisuals } from '../../ui/markdownVisuals.js';
  import { openExternalLink } from '../../core/externalLinks.js';
  import { updates, releaseUrlFor, installUpdate } from '../../stores/updates.svelte.js';
  import { entries } from '../../whatsNew/index.js';
  import { KINDS, since, byDay, counts, versionParts, dayLabel, waveBars } from '../../core/patchNotes.js';
  import { patchNotes, closePatchNotes } from '../../stores/patchNotes.svelte.js';

  let { onclose } = $props();
  let dialog = $state(null);
  let opener = null;
  let filter = $state('all');

  const version = $derived(updates.currentVersion || '');
  const parts = $derived(versionParts(version));
  const bars = $derived(waveBars(version));
  // What's new since this PC last looked; nothing new: every entry.
  const fresh = $derived(since(entries, patchNotes.since));
  const list = $derived(fresh.length ? fresh : entries);
  const tally = $derived(counts(list));
  const kinds = $derived(KINDS.filter((k) => tally[k.id] > 0));
  const days = $derived(byDay(filter === 'all' ? list : list.filter((e) => e.kind === filter)));
  const labelOf = (kind) => KINDS.find((k) => k.id === kind)?.label ?? kind;
  // A newer version found and waiting to be installed.
  const waiting = $derived(!!updates.version && updates.version !== updates.currentVersion && ['available', 'ready'].includes(updates.status));

  onMount(() => {
    opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    tick().then(() => dialog?.focus({ preventScroll: true }));
    return () => opener?.focus?.({ preventScroll: true });
  });

  function close() {
    closePatchNotes();
    onclose?.();
  }

  function onKeydown(e) {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      close();
    }
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && close()}>
  <div class="box" bind:this={dialog} role="dialog" aria-modal="true" aria-labelledby="pn-title" tabindex="-1" onkeydown={onKeydown} data-testid="patch-notes">
    <header class="hero" data-testid="patch-hero">
      <svg class="wave" viewBox="0 0 {bars.length * 6} 64" preserveAspectRatio="none" aria-hidden="true">
        {#each bars as b, i (i)}
          <rect x={i * 6 + 1.5} y={32 - b * 30} width="3" height={b * 60} rx="1.5" style="--i: {i}; opacity: {0.35 + b * 0.65}" />
        {/each}
      </svg>
      <div class="titles">
        <h2 id="pn-title">What's new in Yap</h2>
        <p class="version">
          <span class="num">{parts.number}</span>
          {#if parts.build}<span class="build">{parts.build}</span>{/if}
        </p>
      </div>
      <button type="button" class="x" aria-label="Close" onclick={close}>
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" aria-hidden="true"><path d="M6.5 6.5l11 11M17.5 6.5l-11 11" /></svg>
      </button>
    </header>

    {#if waiting}
      <div class="ready" data-testid="patch-ready">
        <div class="ready-line">
          <span>Yap {updates.version} is ready to install.</span>
          <button type="button" class="primary small" onclick={() => installUpdate()}>Restart to update</button>
        </div>
        {#if updates.notes}
          <details>
            <summary>What's in {updates.version}</summary>
            <!-- Sanitised by renderMarkdown (DOMPurify); maths, diagrams and pictures drawn (ui/markdownVisuals.js). -->
            <div class="notes md" use:markdownVisuals>{@html renderMarkdown(updates.notes)}</div>
          </details>
        {/if}
      </div>
    {/if}

    {#if kinds.length > 1}
      <div class="filters" role="group" aria-label="Show">
        <button type="button" class="filter" aria-pressed={filter === 'all'} onclick={() => (filter = 'all')}>All <span class="n">{list.length}</span></button>
        {#each kinds as k (k.id)}
          <button type="button" class="filter {k.id}" aria-pressed={filter === k.id} data-testid="patch-filter" onclick={() => (filter = k.id)}>
            <span class="dot" aria-hidden="true"></span>{k.label} <span class="n">{tally[k.id]}</span>
          </button>
        {/each}
      </div>
    {/if}

    <div class="body">
      {#if !list.length}
        <p class="empty">This version's changes aren't written up here yet. Every change is on GitHub.</p>
      {/if}
      {#each days as day (day.date)}
        <section class="day" aria-labelledby="pn-day-{day.date}">
          <h3 id="pn-day-{day.date}">{dayLabel(day.date) || 'Earlier'}</h3>
          {#each day.entries as e (e.id)}
            <article class="entry {e.kind}" data-testid="patch-entry" data-kind={e.kind}>
              <p class="tag"><span class="dot" aria-hidden="true"></span>{labelOf(e.kind)}</p>
              <h4>{e.title}</h4>
              <!-- Sanitised by renderMarkdown (DOMPurify); our own words, bundled with the app. -->
              <div class="text md">{@html renderMarkdown(e.body)}</div>
              {#if e.picture}
                <figure>
                  <img src={e.picture} alt={e.caption || e.title} loading="lazy" />
                  {#if e.caption}<figcaption>{e.caption}</figcaption>{/if}
                </figure>
              {/if}
            </article>
          {/each}
        </section>
      {/each}
    </div>

    <footer>
      <button type="button" class="link" onclick={() => openExternalLink(releaseUrlFor(version))}>Every change on GitHub</button>
      <button type="button" class="primary" onclick={close}>Got it</button>
    </footer>
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 120;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--yap-scrim);
  }
  .box {
    display: flex;
    flex-direction: column;
    width: min(640px, calc(100vw - 48px));
    max-height: calc(100vh - 56px);
    overflow: hidden;
    border: 1px solid var(--yap-border);
    border-radius: var(--yap-r-xl);
    background: var(--yap-s1);
    box-shadow: var(--yap-shadow-modal);
    color: var(--yap-fg);
    outline: none;
  }

  /* The hero: the release's waveform on the feature band, the version over it. */
  .hero {
    position: relative;
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    min-height: 148px;
    padding: 20px 18px 0 28px;
    border-bottom: 1px solid var(--yap-feature-edge);
    background: var(--yap-feature);
    color: var(--yap-feature-fg);
  }
  .wave {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 14px;
    width: 100%;
    height: 64px;
  }
  .wave rect {
    fill: var(--yap-live);
    transform-box: fill-box;
    transform-origin: center;
    animation: rise 620ms var(--yap-ease-spring, cubic-bezier(0.2, 0.9, 0.3, 1.2)) both;
    animation-delay: calc(var(--i) * 9ms);
  }
  @keyframes rise {
    from {
      transform: scaleY(0.08);
    }
    to {
      transform: scaleY(1);
    }
  }
  .titles {
    position: relative;
    padding-bottom: 76px;
  }
  h2 {
    margin: 0;
    font-size: 13.5px;
    font-weight: 600;
    color: color-mix(in srgb, var(--yap-feature-fg) 78%, transparent);
  }
  .version {
    display: flex;
    align-items: baseline;
    gap: 12px;
    margin: 2px 0 0;
  }
  .num {
    font-family: var(--yap-font-display);
    font-size: 46px;
    font-weight: 600;
    line-height: 1;
    font-variant-numeric: lining-nums tabular-nums;
    letter-spacing: -0.01em;
  }
  .build {
    font-size: 13.5px;
    color: color-mix(in srgb, var(--yap-feature-fg) 70%, transparent);
  }
  .x {
    position: relative;
    display: inline-flex;
    width: 32px;
    height: 32px;
    align-items: center;
    justify-content: center;
    border: none;
    border-radius: 8px;
    background: none;
    color: color-mix(in srgb, var(--yap-feature-fg) 75%, transparent);
    cursor: pointer;
  }
  .x:hover {
    background: color-mix(in srgb, var(--yap-feature-fg) 12%, transparent);
  }
  .x svg {
    width: 18px;
    height: 18px;
  }

  /* An update waiting. */
  .ready {
    padding: 10px 24px 10px 28px;
    border-bottom: 1px solid var(--yap-border-subtle);
    background: var(--yap-primary-wash);
    font-size: 13px;
  }
  .ready-line {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .ready summary {
    margin-top: 6px;
    color: var(--yap-link);
    cursor: pointer;
  }
  .ready .notes {
    max-height: 40vh;
    overflow-y: auto;
    margin-top: 6px;
    font-size: 13px;
    line-height: 1.55;
  }

  /* New / Improved / Fixed. */
  .filters {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 14px 24px 4px 28px;
  }
  .filter {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 10px;
    border: 1px solid var(--yap-border);
    border-radius: var(--yap-r-full);
    background: var(--yap-s2);
    color: var(--yap-fg-80);
    font: inherit;
    font-size: 12.5px;
    cursor: pointer;
  }
  .filter[aria-pressed='true'] {
    border-color: var(--yap-fg-45);
    background: var(--yap-s3);
    color: var(--yap-fg);
  }
  .n {
    color: var(--yap-muted);
    font-variant-numeric: tabular-nums;
  }

  .new {
    --kind: var(--yap-success);
  }
  .improved {
    --kind: var(--yap-status-new);
  }
  .fixed {
    --kind: var(--yap-warning);
  }
  .dot {
    display: inline-block;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--kind);
  }

  .body {
    overflow-y: auto;
    padding: 6px 24px 8px 28px;
  }
  .day h3 {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 16px 0 6px;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--yap-muted);
  }
  .day h3::after {
    content: '';
    flex: 1;
    border-top: 1px solid var(--yap-border-subtle);
  }
  .entry {
    padding: 10px 0 12px 16px;
    border-left: 3px solid var(--kind);
    margin: 8px 0 14px;
  }
  .tag {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    margin: 0;
    font-size: 12px;
    font-weight: 600;
    color: var(--yap-fg-62);
  }
  h4 {
    margin: 3px 0 4px;
    font-size: 15.5px;
    font-weight: 600;
    line-height: 1.35;
  }
  .text {
    max-width: 68ch;
    font-size: 13.5px;
    line-height: 1.6;
    color: var(--yap-fg-80);
  }
  .text :global(p) {
    margin: 0;
  }
  figure {
    margin: 10px 0 0;
  }
  figure img {
    display: block;
    width: 100%;
    height: auto;
    border: 1px solid var(--yap-border);
    border-radius: var(--yap-r-lg);
  }
  figcaption {
    margin-top: 6px;
    font-size: 12px;
    color: var(--yap-muted);
  }
  .empty {
    margin: 18px 0;
    font-size: 13.5px;
    color: var(--yap-fg-62);
  }

  footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 12px 20px 14px 28px;
    border-top: 1px solid var(--yap-border-subtle);
  }
  .link {
    border: none;
    background: none;
    padding: 0;
    color: var(--yap-link);
    font: inherit;
    font-size: 13px;
    cursor: pointer;
    text-decoration: underline;
  }
  .primary {
    padding: 7px 18px;
    border: none;
    border-radius: var(--yap-r);
    background: var(--yap-primary);
    color: var(--yap-primary-fg);
    font: inherit;
    font-size: 13.5px;
    font-weight: 600;
    cursor: pointer;
  }
  .primary:hover {
    background: var(--yap-primary-hover);
  }
  .primary.small {
    padding: 5px 12px;
    font-size: 12.5px;
  }
  button:focus-visible {
    outline: 2px solid var(--yap-focus);
    outline-offset: 2px;
  }
</style>
