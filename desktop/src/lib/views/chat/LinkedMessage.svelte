<script>
  // **Words from other Code chats** (agents/linked.rs, 7 Dec 2026), as the
  // Claude app shows what another session sent: a side chat's brief (its
  // first message, from the chat that started it) or what other chats sent
  // this chat's Claude as its next turn — a side chat's report at the end of a
  // turn this chat began, or a message. Never drawn as the person's bubble:
  // the person didn't say it. Each names the chat it came from (a click opens
  // it); a long one is folded. GitHub's news about the chat's pull request
  // (Auto-fix: agents/prs/watch.rs, 10 Dec 2026) the same way: what it is,
  // the pull request (a click opens it in the browser), the words. And a
  // message from an AI app outside Yap (Yap's MCP server, 12 Dec 2026): its
  // name, "outside Yap", the words.
  import { renderMarkdown } from '../../core/markdown.js';
  import { openExternalLink } from '../../core/externalLinks.js';
  import { linkedBlocks } from '../../core/codeChats.js';
  import { markdownVisuals } from '../../ui/markdownVisuals.js';
  import ProviderMark from './ProviderMark.svelte';

  /**
   * `m`: the message (`kind` "chatBrief", "chatEvent" or "prEvent"); `onopen(chatId)`: opens the chat a block came from;
   * `isThread(chatId)`: whether it's one of this chat's threads, whose report is one line (`onthread(chatId)` opens it
   * in the Threads panel), as the Claude app's project chat shows a thread's result.
   */
  let { m, onopen, isThread = null, onthread = null } = $props();

  const blocks = $derived(linkedBlocks(m) ?? []);
  /** Folded past this many characters or lines, until "Show more". */
  const LONG = 700;
  const LINES = 9;
  let open = $state({});
  // (Another Claude's message is never folded: the maintainer reads the two Claudes' talk whole.)
  const long = (b) => b.kind !== 'outside' && (b.text.length > LONG || b.text.split('\n').length > LINES);
  /** An AI app outside Yap that's a Claude (Claude Code, the Claude app): its logo. */
  const isClaude = (b) => b.kind === 'outside' && /claude/i.test(b.title || '');

  function label(b) {
    if (b.github) return b.kind === 'checks' ? 'Checks failing on' : b.kind === 'conflict' ? 'Merge conflict on' : 'New on';
    if (b.kind === 'brief') return 'Brief from';
    if (b.kind === 'outside') return 'Message from';
    if (b.kind === 'report') return 'Reply from';
    return 'Message from';
  }
  /** A report from one of this chat's threads: one line that opens the thread (28 Dec 2026). */
  const threadLine = (b) => b.kind === 'report' && b.from != null && !!isThread?.(b.from);
  const unfinished = (b) => b.kind === 'report' && b.status && b.status !== 'done';
  const statusWord = (s) => (s === 'stopped' ? 'Stopped' : s === 'interrupted' ? 'Interrupted' : "Didn't finish");
  /** A report's first line that says something, without Markdown's marks, 180 characters at most. */
  function gist(text) {
    const line = String(text || '')
      .split('\n')
      .map((l) => l.trim().replace(/^[#>*\-\s]+/, ''))
      .find((l) => l) ?? '';
    const plain = line.replace(/\*\*|__|`/g, '');
    return plain.length > 180 ? `${plain.slice(0, 179).trimEnd()}…` : plain;
  }
</script>

<div class="linked" data-testid="chat-linked" data-kind={m.kind}>
  {#each blocks as b, i (i)}
    {#if threadLine(b)}
      <div class="lthreadrow" data-testid="chat-linked-block" data-from={b.from} data-block="thread">
        <svg class="lcurve" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" aria-hidden="true"><path d="M1 11V7a5 5 0 0 1 5-5h5" /></svg>
        <button type="button" class="lthread" title="Open this thread" onclick={() => onthread?.(b.from)} data-testid="chat-linked-thread">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21 11.5a8.4 8.4 0 0 1-9 8.4 9 9 0 0 1-4-1L3 20l1.2-4.2A8.4 8.4 0 0 1 12 3.1a8.4 8.4 0 0 1 9 8.4z" /></svg>
          <span>{b.title || `Thread ${b.from}`}</span>
        </button>
        {#if unfinished(b)}<span class="lstatus" data-testid="chat-linked-status">{statusWord(b.status)}</span>{/if}
        <button type="button" class="lpeek" onclick={() => (open = { ...open, [i]: !open[i] })} aria-expanded={!!open[i]} data-testid="chat-linked-more">{open[i] ? 'Hide report' : 'Report'}</button>
      </div>
      {#if !open[i] && gist(b.text)}
        <!-- (Its answer in a line under it, as the Claude app's project chat shows a thread's result.) -->
        <p class="lgist" data-testid="chat-linked-gist">{gist(b.text)}</p>
      {/if}
      {#if open[i]}
        <!-- eslint-disable-next-line svelte/no-at-html-tags — renderMarkdown sanitises its output -->
        <div class="lbody lpeeked" use:markdownVisuals>{@html renderMarkdown(b.text)}</div>
      {/if}
    {:else}
    <div class="lblock" class:outside={b.kind === 'outside'} data-testid="chat-linked-block" data-from={b.from} data-block={b.kind}>
      <div class="lhead">
        {#if isClaude(b)}
          <!-- (Claude's logo in its own colour, as the model chip draws it.) -->
          <span class="lapp" data-testid="chat-linked-claude"><ProviderMark icon="claude" size={16} /></span>
        {:else}
        <svg class="licon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          {#if b.github}
            <circle cx="6" cy="5" r="2" /><circle cx="6" cy="19" r="2" /><circle cx="18" cy="19" r="2" /><path d="M6 7v10M18 17V9a3 3 0 0 0-3-3h-4M13 3.5 10.5 6 13 8.5" />
          {:else if b.kind === 'report'}
            <path d="M9 14 4 9l5-5" /><path d="M4 9h10.5a5.5 5.5 0 0 1 0 11H11" />
          {:else}
            <path d="M6 4v8a4 4 0 0 0 4 4h8" /><path d="m15 13 3 3-3 3" />
          {/if}
        </svg>
        {/if}
        <span class="lwhat">{label(b)}</span>
        {#if b.github}
          <button type="button" class="lchat" title="Open this pull request in your browser" onclick={() => b.url && openExternalLink(b.url)} data-testid="chat-linked-pr">{b.title || 'the pull request'}</button>
        {:else if b.from != null}
          <button type="button" class="lchat" title="Open this chat" onclick={() => onopen?.(b.from)} data-testid="chat-linked-open">{b.title || `Chat ${b.from}`}</button>
        {:else if b.kind === 'outside'}
          <!-- An AI app outside Yap (Yap's MCP server, agents/linked.rs OUTSIDE): named, never a chat to open. -->
          <span class="lchat plain" data-testid="chat-linked-app">{b.title || 'an AI app'}</span>
          <span class="loutside" title="Sent through Yap's MCP server: Settings → MCP">outside Yap</span>
        {:else}
          <span class="lchat plain">{b.title || 'another chat'}</span>
        {/if}
        {#if unfinished(b)}
          <span class="lstatus" data-testid="chat-linked-status">{statusWord(b.status)}</span>
        {/if}
      </div>
      <!-- eslint-disable-next-line svelte/no-at-html-tags — renderMarkdown sanitises its output -->
      <div class="lbody" class:folded={long(b) && !open[i]} use:markdownVisuals>{@html renderMarkdown(b.text)}</div>
      {#if long(b)}
        <button type="button" class="lmore" onclick={() => (open = { ...open, [i]: !open[i] })} data-testid="chat-linked-more">{open[i] ? 'Show less' : 'Show more'}</button>
      {/if}
    </div>
    {/if}
  {:else}
    <div class="lblock"><div class="lbody">{m.text}</div></div>
  {/each}
</div>

<style>
  /* A thread's result: one muted line (a curve, its bubble and title), as the Claude app's project chat has it. */
  .lthreadrow {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    color: var(--yap-paper-muted);
    font-size: 12.5px;
  }
  .lcurve {
    flex: 0 0 auto;
    width: 12px;
    height: 12px;
    margin-top: 4px;
  }
  .lthread {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    min-width: 0;
    padding: 2px 4px;
    border: 0;
    border-radius: var(--yap-r);
    background: none;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }
  .lthread span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .lthread:hover {
    background: var(--yap-paper-s2);
    color: var(--yap-paper-ink);
  }
  .lthread svg {
    flex: 0 0 auto;
    width: 13px;
    height: 13px;
  }
  .lpeek {
    padding: 0 4px;
    border: 0;
    background: none;
    color: var(--yap-paper-muted);
    font: inherit;
    font-size: 11.5px;
    cursor: pointer;
    opacity: 0.8;
  }
  .lpeek:hover {
    color: var(--yap-paper-ink);
  }
  .lthread:focus-visible,
  .lpeek:focus-visible {
    outline: 2px solid var(--yap-focus-ring);
    outline-offset: 1px;
  }
  .lpeeked {
    margin: 2px 0 0 18px;
    padding-left: 10px;
    border-left: 2px solid var(--yap-paper-rule);
    font-size: 13px;
  }
  .linked {
    box-sizing: border-box;
    width: min(640px, 100%);
    margin: 6px 0 4px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .lblock {
    padding: 8px 12px 9px;
    border: 1px solid var(--yap-paper-rule);
    border-left: 3px solid var(--yap-code);
    border-radius: 8px;
    background: var(--yap-paper-s1);
    color: var(--yap-paper-ink);
    font-size: 13px;
    line-height: 1.5;
  }
  .lhead {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    margin-bottom: 3px;
    color: var(--yap-paper-muted);
    font-size: 12px;
  }
  /* A message from an AI app outside Yap: its own look, Claude's coral, so the two Claudes' talk stands out. */
  .lblock.outside {
    padding: 10px 14px 11px;
    border-color: color-mix(in srgb, var(--yap-claude) 32%, var(--yap-paper-rule));
    border-left-color: var(--yap-claude);
    background: color-mix(in srgb, var(--yap-claude) 7%, var(--yap-paper-s1));
  }
  .lblock.outside .lhead {
    margin-bottom: 6px;
    font-size: 12.5px;
  }
  .lapp {
    display: inline-flex;
    flex: 0 0 auto;
  }
  .licon {
    flex: 0 0 auto;
    width: 13px;
    height: 13px;
    color: var(--yap-code);
  }
  .lchat {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    padding: 0;
    border: 0;
    background: none;
    color: var(--yap-paper-ink);
    font: inherit;
    font-weight: 650;
    cursor: pointer;
  }
  .lchat:hover {
    text-decoration: underline;
  }
  .lchat.plain {
    cursor: default;
  }
  .lchat:focus-visible,
  .lmore:focus-visible {
    outline: 2px solid var(--yap-focus-ring);
    outline-offset: 1px;
    border-radius: 3px;
  }
  .loutside {
    flex: 0 0 auto;
    padding: 0 6px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--yap-claude) 14%, var(--yap-paper-s2));
    color: var(--yap-claude);
    font-size: 11px;
    font-weight: 600;
  }
  .lstatus {
    flex: 0 0 auto;
    padding: 0 6px;
    border-radius: 999px;
    background: var(--yap-paper-s2);
    color: var(--yap-paper-danger);
    font-size: 11px;
    font-weight: 600;
  }
  .lbody {
    overflow-wrap: anywhere;
  }
  .lbody :global(p) {
    margin: 0 0 6px;
  }
  .lbody :global(p:last-child) {
    margin-bottom: 0;
  }
  .lbody :global(pre) {
    max-width: 100%;
    overflow-x: auto;
  }
  .lbody.folded {
    max-height: 9.5em;
    overflow: hidden;
    -webkit-mask-image: linear-gradient(to bottom, #000 70%, transparent);
    mask-image: linear-gradient(to bottom, #000 70%, transparent);
  }
  .lmore {
    margin-top: 4px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--yap-paper-muted);
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }
  .lmore:hover {
    color: var(--yap-paper-ink);
  }
  .lgist {
    margin: 2px 0 6px 34px;
    color: var(--yap-paper-muted);
    font-size: 13px;
    line-height: 1.45;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
</style>
