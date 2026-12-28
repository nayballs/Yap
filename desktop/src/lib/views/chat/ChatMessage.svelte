<script>
  // One message in Chat's thread: the bubble — an answer's markdown,
  // written as it streams (half-written markdown closed off, a soft caret at
  // its end) with its citations as pills, or a question with its
  // screenshots and the mic if it was asked by voice; under an answer, what
  // its tools did folded into one line that opens to the steps
  // (ChatSteps.svelte: "Searched the web 3 times, read 2 pages ▸"; growing
  // while it streams, the thread's line saying what's under way);
  // "Stopped" under a question stopped before any answer came; a web
  // answer's Sources; the pills of the documents it wrote and the pictures
  // it found online (PicturePills, its own chunk), each opening the panel
  // beside the chat; and its row, as the Claude app's (16 Nov 2026): Copy,
  // Fork from here, Pin as chapter, Read aloud, its time and the model that
  // wrote it. Under the person's message: ✓✓ and its time in a Code chat,
  // Copy, then Edit — or in a Code chat Rewind to here and Fork from here.
  // Both rows on hovering the message or its keyboard focus, as the app's (or
  // always: Settings → Appearance → Message actions); a Code chat's ✓ / ✓✓
  // always, as a status. Its right-click menu: Copy / Copy as Markdown / Read aloud,
  // Fork from here and Pin as chapter (ChatThread's), a question's Copy.
  import { renderMarkdown, markdownToText } from '../../core/markdown.js';
  import { colourCode } from '../../ui/colourCode.js';
  import { codeCopy } from '../../ui/codeCopy.js';
  import { markdownVisuals } from '../../ui/markdownVisuals.js';
  import { getContext } from 'svelte';
  // A Code chat's file paths as links and ▶ Run on a one-line shell block (ChatView's context; none elsewhere).
  import { fileLinks, mentionLinks, CODE_FILES } from '../../ui/fileLinks.js';
  import { codeRun } from '../../ui/codeRun.js';
  import { paidLine, whereItRuns } from '../../core/aiModel.js';
  import { closePartial, settle } from '../../core/streaming.js';
  import { menuKey, openContextMenu } from '../../ui/contextMenu.svelte.js';
  import { removedLine, sizeLine, imageItems, splitScreenText, sentPlaced, shown } from './chatImages.js';
  import { groupShots, videoSrc, clock as recClock, lengthOf, saidOf } from './recordings.svelte.js';
  import { splitElements } from '../../core/selectedElements.js';
  import { copyText } from '../../core/itemMenus.js';
  import ElementChip from './ElementChip.svelte';
  import FileChip from './FileChip.svelte';
  import { mentionParts } from './chatMentions.js';
  import { screenPixels } from './chatShots.svelte.js';
  import { thoughtLabel } from './chatThink.svelte.js';
  import { appLabel } from '../../core/appNames.js';
  import SourcesRow from './SourcesRow.svelte';
  import ChatSteps from './ChatSteps.svelte';
  import { openedApps } from './chatSteps.js';
  import { appIcons, wantAppIcons } from './appIcons.svelte.js';
  import BranchSwitch from './BranchSwitch.svelte';
  import { actionTip } from '../../ui/actionTip.js';
  import { whenSaid, whenFull } from '../../core/whenSaid.js';
  import { clock } from './clock.svelte.js';

  /**
   * `m`: the message; `last`: the thread's last; `sources`: what its
   * citations point at (chatState's `citedSources`); `reading`: being read
   * aloud; `keepDays`: how long screenshots are kept; `room`: the width a
   * question's screenshots may take (CSS px, the thread's); `onview(img)`
   * opens a screenshot large, `onmenu(e)` its right-click menu, `onread()` ▶,
   * `onsource(s)` opens a passage of the person's meetings at its line (an
   * answer asked across meetings: search/ask.rs); `ondoc(d)` opens a
   * document it made or changed in the panel beside the chat
   * (chat/documents.rs); `onpicture(p)` a picture it showed (a
   * `ShownPicture`, chat/pictures.rs) there; `onpage(p)` a live page it
   * brought up (a `ShownPage`, chat/pages.rs). The files it shared into the
   * conversation (`files`, chat/shares.rs) show under it (SharedFiles, its
   * own chunk): `conversation` the chat's id, `onshared(p)` a shared picture
   * opened (a `ShownPicture`). `pagethumb(url)`: a page's picture taken
   * since the answer was read (chat/pages/thumb.rs), for its card.
   */
  const codeFiles = getContext(CODE_FILES) ?? null;
  let { m, last, sources, reading, keepDays, room = 0, onview, onmenu, onread, onsource = null, ondoc = null, onpicture = null, onpage = null, conversation = null, onshared = null, tick = null, pagethumb = null, actions = null, answer = null, visuals = null, onvisualprompt = null, keptPages = null, onkept = null, branch = null, editing = null, onedited = null, oneditcancel = null, onnext = null, busy = false, changes = null, onchanges = null } = $props();
  // `changes`: a Code chat's answer to its own Claude's turn that changed files — `{agent, n}`, its "Edited N files"
  // under the words (TurnChanges.svelte, 6 Dec 2026); `onchanges(changes, file?)` opens the turn's changes beside the chat (at `file`).
  // `visuals`: what the answer made to be seen, not read (chat/made.rs: "Made a visual", above its words;
  // VisualFrame, its own chunk); `onvisualprompt(text, v)` a message one's button sends. `keptPages`: the
  // pages it saved (chat/made/pages.rs: `[{page, version}]`, a card each, PageCard); `onkept(page, n)` opens one.
  // **Edit and ‹ ›** (15 Nov 2026, the Claude app's; chat/chats/branches.rs): `branch` — `{ fork, why, onbranch }`,
  // this message's versions (‹ 2/3 ›; `why` it can't switch now: an Edit's on the person's message, an older Retry's on
  // its answer) —; `actions.onedit` (and `actions.edit`, why not now) under the person's message; `editing` —
  // `{ text }` — it's open in place (MessageEdit, its own chunk): `onedited(words)` Save and send, `oneditcancel()`.
  // **Under the person's message in a Code chat** (14 Nov 2026, the Claude Code app's: ✓✓ and its time, Copy, Rewind to
  // here, Fork from here; `actions`: `{ rewind, fork }` — why each can't run now, '' when it can —, `onrewind`, `onfork`,
  // `code: true`; agents/rewind.rs).
  // **When the rows show** (16 Nov 2026, the Claude app's): on hovering the message — its bubble, its row or anything
  // of its between — or on its keyboard focus (Tab to the bubble or a button); always with Settings → Appearance →
  // Message actions → Always show (`messageActions`, <html data-message-actions>: core/appearance.js). A Code chat's
  // ✓ / ✓✓ is a status and always shows, under the bubble's edge as WhatsApp's ticks (✓✓ in --yap-tick-read once read);
  // on hover it's the row's own, first, as the app's ("✓✓ 12 minutes ago · …"). Its ‹ 1/2 › always.
  // **Under an answer** (16 Nov 2026, the Claude app's row; no 👍 / 👎 or ↻ Retry): `answer` — `{ fork, onfork, code,
  // pinned, onpin, pinning }` — Copy, Fork from here (why it can't now; a Code chat's through its session), Pin as
  // chapter (on: the answer starts a chapter, a second click takes it off), Read aloud, then its time and its model.
  const act = (why, run) => () => {
    if (!why) run?.();
  };
  // (What else goes again with an edit: its screenshots.)
  const editNote = $derived.by(() => {
    const n = (m.images || []).filter((i) => !i.gone).length;
    return !n ? '' : n === 1 ? 'Its screenshot goes again' : 'Its screenshots go again';
  });
  // **Its time** ("12 minutes ago", core/whenSaid.js): as Chat saved it, or — just sent, not read back yet — when it
  // showed here; moved on with the thread's clock.
  const saidAt = $derived(m.ts || m.shownAt || 0);
  /** **An answer just in** (as it's drawn first, within a few seconds of its time): its card's ground and edge fade in
      round its words, which were already there as they were written (AgentWork's `.wsaid`, set as this card sets them):
      never a card snapping in at once (12 Dec 2026, the maintainer's recording). */
  const freshCard = m.role === 'assistant' && (!!m.streaming || Date.now() / 1000 - (Number(m.ts) || 0) < 5);
  const when = $derived(whenSaid(saidAt, clock.now));
  // A message sent from the queue (chatState's `ticks`): ✓ sent, ✓✓ once Claude read it, and when.
  const readAt = $derived(tick?.readAt ? new Date(tick.readAt).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' }) : '');
  // A Code chat's message: ✓ while it waits in the queue, ✓✓ once Claude has it (every message a turn of its read).
  const tickState = $derived(tick?.state === 'sent' ? 'sent' : 'read');
  // Copy's ✓ for a moment after it copied.
  let copied = $state(false);
  let copiedTimer = 0;
  async function copyIt(text) {
    if (!(await copyText(text))) return;
    copied = true;
    clearTimeout(copiedTimer);
    copiedTimer = setTimeout(() => (copied = false), 1500);
  }
  const forkTip = $derived(answer?.code || actions?.code ? 'Starts a new session from this point. This one stays as it is.' : 'Starts a new chat from this point. This one stays as it is.');

  // The documents it made or changed: saved with it, or (while it's
  // written) as they come.
  const docs = $derived(m.role === 'assistant' ? (m.documents?.length ? m.documents : m.liveDocs || []) : []);
  // The pictures it found online and showed beside the chat: the same.
  // (A shot the model took for itself is on its step, never a pill: `chip`.)
  const pics = $derived(m.role === 'assistant' ? (m.pictures?.length ? m.pictures : m.livePictures || []).filter((p) => !p?.chip) : []);
  // The live pages it brought up, and the buttons it offered for the
  // person's browser (chat/pages.rs): the same.
  const pages = $derived(m.role === 'assistant' ? (m.pages?.length ? m.pages : m.livePages || []) : []);
  const offers = $derived(m.role === 'assistant' ? (m.offers?.length ? m.offers : m.liveOffers || []) : []);
  // The files it shared into the conversation (chat/shares.rs): the same.
  const shared = $derived(m.role === 'assistant' ? (m.files?.length ? m.files : m.liveFiles || []) : []);
  // The apps it opened ("open ChatGPT": "Opening ChatGPT."), each with its own logo in the bubble (appIcons.svelte.js).
  const openedNames = $derived(m.role === 'assistant' ? openedApps(m.tools) : []);
  $effect(() => wantAppIcons(openedNames));
  const appMarks = $derived(openedNames.filter((n) => appIcons[n]).slice(0, 4));
  // Its cards that ask: a question of the model's own, a document's outline before the writing and apps on the
  // PC asked for (above the answer, where it asked), and the rest (under it).
  const above = (c) => c.act === 'question' || c.act === 'outline' || c.act === 'access';
  const asked = $derived(m.role === 'assistant' ? (m.confirms || []).filter(above) : []);
  const acts = $derived(m.role === 'assistant' ? (m.confirms || []).filter((c) => !above(c)) : []);

  // A question whose screenshot went as its text (snip/ocr.rs): its own
  // words, and the text read from the picture, folded under them.
  // Elements picked on a page beside the chat (chat/pages/pick.rs): their blocks out of the words, a chip
  // each (core/selectedElements.js) — the question's own `elements` while it's new, its text's once saved.
  const picks = $derived(m.role === 'user' ? splitElements(m.text) : { text: m.text, elements: [] });
  const chips = $derived(m.role === 'user' ? (m.elements?.length ? m.elements : picks.elements) : []);
  // Their pictures, each in its chip's card (in order), never a screenshot of the question's own.
  const elPics = $derived((m.images || []).filter((i) => i.source === 'element'));
  const shotList = $derived((m.images || []).filter((i) => i.source !== 'element'));
  // A screen recording's frames as its one video (recording.rs), the rest as screenshots.
  const shotItems = $derived(groupShots(shotList));
  const said = $derived(m.role === 'user' ? splitScreenText(picks.text) : { question: m.text, screenText: null });

  // A question's own words, a quoted passage or the text read from its
  // screenshot: the bubble (under its screenshots, as the Claude app has it).
  const hasText = $derived(m.role === 'user' && (!shotList.length || !!(said.question || m.quote?.text || said.screenText || m.voice)));
  /** The picture of picked element `i`: its own id while new, else the question's element pictures in order. */
  /** A moment of what was said, clicked: its recording plays from there. */
  function playFrom(e, id, tMs) {
    const video = [...(e.currentTarget.closest('.cbubble')?.querySelectorAll('video[data-rec]') ?? [])].find((v) => v.dataset.rec === id);
    if (!video) return;
    video.currentTime = tMs / 1000;
    video.play?.()?.catch?.(() => {});
  }
  function picOf(el, i) {
    if (el.image) return el.image;
    const withPic = chips.slice(0, i + 1).filter((c) => c.picture || c.image).length;
    return el.picture ? (elPics[withPic - 1]?.id ?? null) : null;
  }

  /** A screenshot's right-click menu (its own: not the question's). */
  function shotMenu(e, img) {
    e.stopPropagation();
    openContextMenu(e, imageItems(img, { onview }), { label: 'Screenshot' });
  }

  // A passage pill in the answer ("[2]"): opened in Yap at its line.
  function clickAnswer(e) {
    const a = e.target instanceof Element ? e.target.closest('a.md-passage') : null;
    if (!a) return;
    e.preventDefault();
    const n = Number(a.textContent);
    const s = (sources || []).find((x) => x.n === n);
    if (s) onsource?.(s);
  }
</script>

{#snippet tickMark()}
  {#if tickState === 'read'}
    <svg viewBox="0 0 28 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 12.5l4.5 4.5L17 7.5" /><path d="M12.5 16l1 1L23 7.5" /></svg>
    <span class="vh">Read</span>
  {:else}
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7.5" /></svg>
    Sent
  {/if}
{/snippet}

<!-- The message and everything under it, one box-less group (display: contents, so the thread's layout is as
     before): hovering any of it, or a keyboard focus in it, shows its rows. -->
<div class="chatmsg">
{#if m.role === 'assistant' && !(m.streaming && !m.text) && (m.thinking || m.liveThinking)}
  <!-- Thought through (Think, chat/think.rs): the thinking, folded above
       the answer; only the time when the model doesn't send it back. -->
  {@const thought = (m.thinking?.text ?? m.liveThinking ?? '').trim()}
  {#if thought}
    <details class="thought" data-testid="chat-thought">
      <summary>{m.streaming ? 'Thought it through' : thoughtLabel(m.thinking?.ms)}</summary>
      <div class="thoughttext">{thought}</div>
    </details>
  {:else}
    <p class="thoughtline" data-testid="chat-thought">{thoughtLabel(m.thinking?.ms)}</p>
  {/if}
{/if}
{#if m.role === 'assistant' && asked.length}
  <!-- Chat's model asked the person (ask_user, chat/cards/ask.rs): its card where it asked, above the answer that
       follows from it — answered, the question and the choice stay here (its own chunk). -->
  {#await import('./PageConfirm.svelte') then { default: PageConfirm }}
    <PageConfirm confirms={asked} />
  {/await}
{/if}
{#if m.role === 'assistant' && visuals?.length}
  <!-- The visuals it made (show_visual), above its words: each a sandboxed frame of its own. -->
  {#await import('./VisualFrame.svelte') then { default: VisualFrame }}
    {#each visuals as v (v.id)}
      <VisualFrame {v} {conversation} onprompt={onvisualprompt} />
    {/each}
  {/await}
{/if}
{#if m.role === 'assistant' && keptPages?.length}
  <!-- The pages it saved (save_page): a card each version, › opens it beside the chat. -->
  {#await import('./PageCard.svelte') then { default: PageCard }}
    {#each keptPages as p (`${p.page.id}:${p.version.n}`)}
      <div class="keptcard"><PageCard page={p.page} version={p.version} onopen={onkept} /></div>
    {/each}
  {/await}
{/if}
{#if m.role === 'user' && editing}
  <!-- Edit: open in place with its words (its own small chunk). -->
  {#await import('./MessageEdit.svelte') then { default: MessageEdit }}
    <MessageEdit text={editing.text} note={editNote} onsave={onedited} oncancel={oneditcancel} />
  {/await}
{:else if m.role === 'assistant' && m.streaming && !m.text}
  <!-- Before the first words (tools run, a dictation waited out): no bubble
       yet, the thread's line says what's under way. Its thinking as it
       comes (Think), folded. -->
  {#if m.liveThinking}
    <details class="thought live" data-testid="chat-thinking">
      <summary>Show its thinking</summary>
      <div class="thoughttext">{m.liveThinking}</div>
    </details>
  {/if}
{:else}
<!-- Focusable for its menu from the keyboard (the ContextMenu key, Shift+F10). -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class="cbubble {m.role}"
  class:withshots={m.role === 'user' && shotList.length > 0}
  class:reading
  class:streaming={m.streaming}
  class:fresh={freshCard}
  class:withapp={appMarks.length > 0}
  class:spoken={m.role === 'assistant' && !!m.voice}
  role="article"
  tabindex="0"
  aria-label={m.role === 'assistant' ? 'Answer' : 'Your question'}
  aria-busy={m.streaming ? 'true' : undefined}
  data-testid={m.streaming ? 'chat-streaming' : undefined}
  data-msg-id={m.id || undefined}
  use:settle={m.revisedFrom || 0}
  oncontextmenu={onmenu}
  onkeydown={(e) => e.target === e.currentTarget && menuKey(e, onmenu)}
>
  {#if m.role === 'assistant'}
    <!-- (Its passage pills are links: Enter on one clicks it.) -->
    <!-- eslint-disable-next-line svelte/no-at-html-tags — renderMarkdown sanitises its output -->
    <!-- (Said on a call, chat/call/code.rs: the Claude app's sound-wave mark before it, glued to the words so they gain no space.) -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    {#if m.voice}<span class="spokenmark" title="Said on a call" aria-label="Said on a call" data-testid="chat-spoken"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M4 10v4" /><path d="M8 7v10" /><path d="M12 4v16" /><path d="M16 7v10" /><path d="M20 10v4" /></svg></span>{/if}<div class="cbody" onclick={clickAnswer} use:colourCode use:codeCopy use:markdownVisuals use:fileLinks={codeFiles} use:codeRun={m.streaming ? null : codeFiles}>{@html renderMarkdown(m.streaming ? closePartial(m.text) : m.text, { sources })}</div>
    {#if m.streaming && m.waiting}
      <p class="cwait" aria-live="polite">Waiting for your dictation to finish…</p>
    {/if}{#if appMarks.length}<span class="appmarks" data-testid="chat-opened-app">{#each appMarks as n (n)}<img src={appIcons[n]} alt="" title={n} draggable="false" data-app={n} />{/each}</span>{/if}
    <!-- (↑ The logo of each app it opened, as Explorer draws it: put before its words by the grid, `.appmarks`. Glued to
         the block before it, so the answer's text gains no space before or after: a spec reads it exactly.) -->
  {:else}
    {#if shotList.length}
      <!-- The screenshots it asked about (snip.rs), over its words as the
           Claude app has them: each at its own pixels when it fits (one per
           device pixel), at most 480 × 320 (240 wide each of several), in the
           screenshot frame (chatImages.js `sentPlaced`); one past "Keep chat
           screenshots" says so in its place. -->
      <div class="shots" role="group" aria-label="Screenshots">
        {#each shotItems as item (item.kind + item.id)}
          {#if item.kind === 'recording'}
            <!-- A screen recording (recording.rs): it plays here, its first frame the poster; its length and
                 how many frames the model had under it. Every frame gone: said in its place. -->
            {@const live = item.frames.filter((f) => !f.gone)}
            {#if !live.length}
              <span class="shot gone" data-testid="chat-shot-gone">{removedLine(keepDays)}</span>
            {:else}
              {@const p = sentPlaced(live[0], screenPixels.ratio, room, false)}
              <figure class="recording" data-testid="chat-recording">
                <div class="shotframe recframe" style:width="{p.frame.w}px" style:aspect-ratio="{p.frame.w} / {p.frame.h}">
                  <!-- svelte-ignore a11y_media_has_caption -->
                  <video src={videoSrc(item.id)} poster={p.src} controls preload="metadata" playsinline data-rec={item.id} data-testid="chat-recording-video"></video>
                </div>
                <figcaption class="reccap">Screen recording · {recClock(lengthOf(item.id, item.frames))} · {live.length} {live.length === 1 ? 'frame' : 'frames'}</figcaption>
              </figure>
            {/if}
          {:else}
          {@const img = item.img}
          {#if img.gone}
            <span class="shot gone" data-testid="chat-shot-gone">{removedLine(keepDays)}</span>
          {:else}
            {@const p = sentPlaced(img, screenPixels.ratio, room, shotItems.length > 1)}
            <div class="shotframe" class:astext={img.asText} style:width="{p.frame.w}px" style:aspect-ratio="{p.frame.w} / {p.frame.h}">
              <button
                type="button"
                class="shot"
                title={img.asText ? 'Sent as its text (read on this PC)' : 'Open the screenshot'}
                aria-label={`Screenshot, ${sizeLine(img)}${img.asText ? ', sent as its text' : ''}`}
                onclick={() => onview(img)}
                oncontextmenu={(e) => shotMenu(e, img)}
              >
                <img
                  src={p.src}
                  alt=""
                  draggable="false"
                  decoding="async"
                  use:shown
                  style:left={p.pic.x}
                  style:top={p.pic.y}
                  style:width={p.pic.w}
                  style:height={p.pic.h}
                />
              </button>
              {#if img.asText}<span class="astextnote">Sent as text</span>{/if}
            </div>
          {/if}
          {/if}
        {/each}
      </div>
      {#each shotItems.filter((i) => i.kind === 'recording' && saidOf(i.id).length) as item (item.id)}
        <!-- What was said while recording (recording/voice.rs), as a written message under it (12 Dec 2026, the
             maintainer: "the card to look exactly like a written message does, but perhaps time stamps"): a line
             each, its moment first; a click on the moment plays the recording from there. -->
        <div class="utext" data-testid="chat-recording-said">
          {#each saidOf(item.id) as s, i (i)}
            <p class="cbody saidline">
              <button type="button" class="saidat" title={`Play from ${recClock(s.tMs)}`} data-testid="chat-recording-said-at" onclick={(e) => playFrom(e, item.id, s.tMs)}>{recClock(s.tMs)}</button><span class="saidtext">{s.text}</span>
            </p>
          {/each}
        </div>
      {/each}
    {/if}
    {#if chips.length}
      <!-- The elements picked on a page with it: a chip each, its card on hover (ElementChip). -->
      <div class="elchips" data-testid="chat-elements-sent">
        {#each chips as el, i (i)}
          <ElementChip {el} picture={picOf(el, i)} />
        {/each}
      </div>
    {/if}
    {#if m.attachments?.length}
      <!-- The files it carried (chat/attachments.rs): a chip each, as the Claude app's; a click opens it. -->
      <div class="elchips" data-testid="chat-files-sent">
        {#each m.attachments as f (f.id)}
          <FileChip file={f} />
        {/each}
      </div>
    {/if}
    {#if hasText}
      <div class="utext">
        {#if m.quote?.text}
          <!-- The passage of a document it was asked about (the panel's selection),
               or text selected in another app (chat/assistant/selected.rs: no note,
               its app named). -->
          <!-- prettier-ignore -->
          <blockquote class="quoted" data-testid="chat-quote-sent" title={m.quote.text}>{#if !m.quote.noteId}<span class="quotefrom" data-testid="chat-quote-from">{m.quote.app ? `Selected in ${appLabel(m.quote.app)}` : 'Selected text'}</span>{/if}{m.quote.text}</blockquote>
        {/if}
        <p class="cbody">
          {#if m.voice}
            <span class="viavoice" title="Asked by voice" aria-label="Asked by voice">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="9" y="2" width="6" height="12" rx="3" /><path d="M5 10v1a7 7 0 0 0 14 0v-1" /><path d="M12 18v4" /></svg>
            </span>
          {/if}<span class="saidtext" data-testid="chat-question-text" use:mentionLinks={codeFiles}>{#each mentionParts(said.question) as part, pi (pi)}{#if part.path}<span class="mention" title={part.path} data-path={part.path} data-testid="chat-mention">@{part.path}</span>{:else}{part.text}{/if}{/each}</span>
        </p>
        {#if said.screenText}
          <!-- What Windows read from the screenshot, sent in its place. -->
          <details class="screentext" data-testid="chat-screen-text">
            <summary>Text from the screenshot</summary>
            <pre>{said.screenText}</pre>
          </details>
        {/if}
      </div>
    {/if}
  {/if}
</div>
{/if}
{#if m.role === 'user' && !editing && (actions || branch || tick)}
  <!-- Under the person's message, as the Claude app's (16 Nov 2026): on hovering the message (or its keyboard focus) —
       in a Code chat "✓✓ 12 minutes ago ·", then Copy, Rewind to here (unavailable while Claude works) and Fork from
       here; in Chat, Copy and Edit. Its versions' ‹ 1/2 › always, and a Code chat's ✓ / ✓✓ always (.rest). -->
  <div class="uacts" class:forked={!!branch} data-testid="chat-message-actions">
    {#if branch}
      <BranchSwitch fork={branch.fork} why={branch.why} onbranch={branch.onbranch} />
    {/if}
    <span class="reveal">
    {#if actions?.code || tick}
      <!-- ✓ with Claude, ✓✓ read (as Claude Code's own app ticks a message), and when it was sent. -->
      <span
        class="ticks"
        data-testid={tick ? 'chat-ticks' : 'chat-read'}
        data-state={tickState}
        use:actionTip={{ title: tickState === 'read' ? 'Claude has read it' : 'Sent', text: tickState === 'read' ? (readAt ? `At ${readAt}` : '') : 'Claude reads it at its next step' }}
      >
        {@render tickMark()}
      </span>
      {#if when}<time class="when" datetime={new Date(saidAt * 1000).toISOString()} title={whenFull(saidAt)}>{when}</time>{/if}
      {#if actions}<span class="dot" aria-hidden="true">·</span>{/if}
    {/if}
    {#if actions}
      <button type="button" class="act" onclick={() => copyIt(picks.text)} aria-label="Copy" use:actionTip={{ title: copied ? 'Copied' : 'Copy' }} data-testid="chat-message-copy">
        {#if copied}
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7.5" /></svg>
        {:else}
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="8.5" y="8.5" width="11.5" height="11.5" rx="2.2" /><path d="M15.5 8.5V6.2A2.2 2.2 0 0 0 13.3 4H6.2A2.2 2.2 0 0 0 4 6.2v7.1a2.2 2.2 0 0 0 2.2 2.2h2.3" /></svg>
        {/if}
      </button>
      {#if actions.onedit}
        <button
          type="button"
          class="act"
          class:off={!!actions.edit}
          aria-disabled={actions.edit ? 'true' : undefined}
          onclick={act(actions.edit, actions.onedit)}
          aria-label={actions.edit ? `Edit (${actions.edit.toLowerCase()})` : 'Edit'}
          use:actionTip={{ title: 'Edit', text: actions.edit || 'Change it and send it again' }}
          data-testid="chat-edit-message"
        >
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 20h8.5" /><path d="M16.3 3.8a2.1 2.1 0 0 1 3 3L7.2 18.9 3.5 20l1.1-3.7z" /></svg>
        </button>
      {/if}
      {#if actions.onrewind}
        <button
          type="button"
          class="act"
          class:off={!!actions.rewind}
          aria-disabled={actions.rewind ? 'true' : undefined}
          onclick={act(actions.rewind, actions.onrewind)}
          aria-label={actions.rewind ? `Rewind to here (${actions.rewind.toLowerCase()})` : 'Rewind to here'}
          use:actionTip={{ title: 'Rewind to here', text: actions.rewind || 'Takes this message and everything after it out of the conversation' }}
          data-testid="chat-rewind"
        >
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4.6 13.2A7.6 7.6 0 1 0 6.9 6.6L4.5 9" /><path d="M4.5 4.6V9h4.4" /></svg>
        </button>
      {/if}
      {#if actions.onfork}
        <button
          type="button"
          class="act"
          class:off={!!actions.fork}
          aria-disabled={actions.fork ? 'true' : undefined}
          onclick={act(actions.fork, actions.onfork)}
          aria-label={actions.fork ? `Fork from here (${actions.fork.toLowerCase()})` : 'Fork from here'}
          use:actionTip={{ title: 'Fork from here', text: actions.fork || forkTip }}
          data-testid="chat-fork"
        >
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3.5 12H8l5-6h7" /><path d="M8 12l5 6h7" /><path d="M17.5 3.5 20.5 6l-3 2.5" /><path d="M17.5 15.5l3 2.5-3 2.5" /></svg>
        </button>
      {/if}
    {/if}
    </span>
    {#if actions?.code || tick}
      <!-- The ✓ / ✓✓ at rest, under the bubble's edge as WhatsApp's ticks: a status, shown while the row isn't (the
           row's own, above, is the one read out). -->
      <span class="ticks rest" data-state={tickState} data-testid="chat-ticks-rest" aria-hidden="true">{@render tickMark()}</span>
    {/if}
  </div>
{/if}
{#if shared.length}
  <!-- The files it shared into the conversation (share_files): a picture
       large, several as a grid, other files as cards (their own chunk). -->
  {#await import('./SharedFiles.svelte') then { default: SharedFiles }}
    <SharedFiles shares={shared} {conversation} {room} onpicture={onshared} />
  {/await}
{/if}
{#if m.role === 'assistant' && m.tools?.length}
  <!-- What its tools did, folded under it (chat/activity.rs). -->
  <ChatSteps tools={m.tools} {m} {onview} />
{/if}
{#if m.role === 'assistant' && acts.length}
  <!-- Yap asks before a click that buys, pays, books… on a page beside the
       chat (chat/pages/act/confirm.rs): Allow once / Don't (its own chunk). -->
  {#await import('./PageConfirm.svelte') then { default: PageConfirm }}
    <PageConfirm confirms={acts} />
  {/await}
{/if}
{#if m.role === 'user' && m.stopped && last}
  <!-- Stopped before any of the answer came. -->
  <p class="stoppednote">Stopped</p>
{/if}
{#if m.role === 'assistant' && m.sources?.length}
  <!-- Where an answer came from (SourcesRow: a few, then "+N more"). -->
  <SourcesRow {m} {onsource} {onpage} />
{/if}
{#if offers.length}
  <!-- Its buttons for the person's browser (a small chunk of their own). -->
  {#await import('./BrowserOffers.svelte') then { default: BrowserOffers }}
    <BrowserOffers {offers} />
  {/await}
{/if}
{#if m.role === 'assistant' && m.browserSearch?.url && !m.streaming}
  <!-- Yap's free web sources couldn't give it: "Search in your browser" (its own small chunk). -->
  {#await import('./SearchInBrowser.svelte') then { default: SearchInBrowser }}
    <SearchInBrowser search={m.browserSearch} model={m.model} {onpage} />
  {/await}
{/if}
{#if docs.length || pics.length || pages.length}
  <!-- The documents it made or changed, the pictures it showed and the
       pages it brought up: each opens beside the chat (one row, wrapping). -->
  <div class="docpills" role="group" aria-label={pages.length ? 'Beside the chat' : !pics.length ? 'Documents' : !docs.length ? 'Pictures' : 'Documents and pictures'}>
    {#each docs as d (d.id)}
      <button type="button" class="docpill" data-testid="chat-doc-pill" onclick={() => ondoc?.(d)} aria-label={`Open the document ${d.title || 'Untitled document'}`}>
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z" /><path d="M14 3v5h5" /><path d="M9 13h6M9 17h4" /></svg>
        <span class="doctitle">{d.title || 'Untitled document'}</span>
        <span class="docopen" aria-hidden="true">· Open</span>
      </button>
    {/each}
    {#if pics.length}
      <!-- Their pills, in a small chunk of their own (the main window's is full). -->
      {#await import('./PicturePills.svelte') then { default: PicturePills }}
        <PicturePills {pics} {onpicture} />
      {/await}
    {/if}
    {#if pages.length}
      {#await import('./PageCards.svelte') then { default: PageCards }}
        <PageCards {pages} {onpage} thumbFor={pagethumb} />
      {/await}
    {/if}
  </div>
{/if}
{#if m.role === 'assistant' && changes}
  <!-- What the chat's own Claude changed this turn: "Edited N files", as the Claude app ends a turn (its own chunk). -->
  {#await import('./TurnChanges.svelte') then { default: TurnChanges }}
    <TurnChanges agent={changes.agent} turn={changes.n} onview={(file) => onchanges?.(changes, file)} />
  {/await}
{/if}
{#if m.role === 'assistant' && !m.streaming}
  <!-- Under an answer, as the Claude app's (16 Nov 2026): Copy, Fork from here, Pin as chapter, Read aloud, then its
       time and the model that wrote it (cut short when the row's narrow). No 👍 / 👎, no ↻ Retry. On hovering the
       answer or its keyboard focus, and while it's read aloud or its chapter named (.held). -->
  <div class="msgfoot" class:held={reading || !!answer?.pinning} data-testid="chat-answer-actions">
    {#if branch}
      <!-- Its versions (an older Retry's): ‹ 2/2 ›. -->
      <BranchSwitch fork={branch.fork} why={branch.why} onbranch={branch.onbranch} />
    {/if}
    <span class="reveal">
    {#if m.text?.trim()}
      <!-- Copy, as the right-click menu's Copy (markdown marks dropped; Copy as Markdown stays in the menu). -->
      <button type="button" class="act" aria-label="Copy" use:actionTip={{ title: copied ? 'Copied' : 'Copy' }} data-testid="chat-answer-copy" onclick={() => copyIt(m.plain ? m.text : markdownToText(m.text))}>
        {#if copied}
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7.5" /></svg>
        {:else}
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="8.5" y="8.5" width="11.5" height="11.5" rx="2.2" /><path d="M15.5 8.5V6.2A2.2 2.2 0 0 0 13.3 4H6.2A2.2 2.2 0 0 0 4 6.2v7.1a2.2 2.2 0 0 0 2.2 2.2h2.3" /></svg>
        {/if}
      </button>
    {/if}
    {#if answer?.onfork}
      <button
        type="button"
        class="act"
        class:off={!!answer.fork}
        aria-disabled={answer.fork ? 'true' : undefined}
        onclick={act(answer.fork, answer.onfork)}
        aria-label={answer.fork ? `Fork from here (${answer.fork.toLowerCase()})` : 'Fork from here'}
        use:actionTip={{ title: 'Fork from here', text: answer.fork || forkTip }}
        data-testid="chat-answer-fork"
      >
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3.5 12H8l5-6h7" /><path d="M8 12l5 6h7" /><path d="M17.5 3.5 20.5 6l-3 2.5" /><path d="M17.5 15.5l3 2.5-3 2.5" /></svg>
      </button>
    {/if}
    {#if answer?.onpin}
      <button
        type="button"
        class="act"
        class:on={answer.pinned}
        class:busy={answer.pinning}
        aria-pressed={answer.pinned ? 'true' : 'false'}
        aria-busy={answer.pinning ? 'true' : undefined}
        onclick={() => !answer.pinning && answer.onpin()}
        aria-label={answer.pinned ? 'Unpin chapter' : 'Pin as chapter'}
        use:actionTip={{ title: answer.pinning ? 'Naming the chapter…' : answer.pinned ? 'Unpin chapter' : 'Pin as chapter' }}
        data-testid="chat-pin-chapter"
      >
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><g transform="rotate(45 12 12)"><path class="pinhead" d="M8.6 2.6h6.8l-1 6.4 3.6 3.4v2.4H6.6v-2.4L10.2 9z" /><path d="M12 14.8v6.8" /></g></svg>
      </button>
    {/if}
    {#if m.id}
      <button
        type="button"
        class="act"
        class:on={reading}
        class:reading
        aria-label={reading ? 'Stop reading' : 'Read aloud'}
        use:actionTip={{ title: reading ? 'Stop reading' : 'Read aloud', text: reading ? 'Esc' : '' }}
        data-testid="chat-read-aloud"
        onclick={onread}
      >
        {#if reading}
          <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><rect x="6" y="6" width="12" height="12" rx="2.2" /></svg>
        {:else}
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3.5 9h3.8l5.2-4.5v15L7.3 15H3.5z" /><path d="M15.6 8.6a4.8 4.8 0 0 1 0 6.8" /><path d="M18.6 5.6a9 9 0 0 1 0 12.8" /></svg>
        {/if}
      </button>
    {/if}
    {#if reading}
      <span class="speaking" role="status">
        <span class="bars" aria-hidden="true"><i></i><i></i><i></i></span>
        Speaking…
      </span>
    {:else}
      {#if when}<time class="when" datetime={new Date(saidAt * 1000).toISOString()} title={whenFull(saidAt)}>{when}</time>{/if}
      {#if m.model}
        <!-- The model that wrote it (older answers don't say), after its time; cut short when the row's narrow. -->
        {#if when}<span class="dot" aria-hidden="true">·</span>{/if}
        <span class="byline" title={whereItRuns(m.model)}>{paidLine(m.model, m.tokens)}</span>
      {/if}
    {/if}
    {#if m.stopped}
      <span class="byline stopped" title="You stopped this answer while it was being written">· Stopped</span>
    {/if}
    </span>
  </div>
{/if}
{#if m.role === 'assistant' && m.nextStep?.recap && last && !m.streaming}
  <!-- The next-step box (suggest_next_step): under the chat's latest answer only, its buttons sending the
       person's answer (its own chunk). -->
  {#await import('./NextStepBox.svelte') then { default: NextStepBox }}
    <NextStepBox next={m.nextStep} onpick={onnext} {busy} />
  {/await}
{/if}
</div>

<style>
  /* A workspace file the message mentions (@path, a Code chat's: agents/mention.rs). */
  .mention {
    padding: 0 2px;
    border-radius: 5px;
    background: var(--yap-primary-wash);
    color: var(--yap-fg);
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  /* …a link to its view once Rust says it's a file of the chat's workspace (ui/fileLinks.js `mentionLinks`):
     the pill as it is, underlined as every file link is (app.css `.md-filelink`). */
  .mention:global(.md-filelink):hover {
    background: color-mix(in srgb, var(--yap-primary) 24%, transparent);
  }
  .elchips {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 6px;
    margin-bottom: 6px;
  }
  /* Reading text: Settings → General → Appearance (app.css). */
  .cbubble {
    max-width: 78%;
    border-radius: 12px;
    padding: 8px 12px;
    font-family: var(--yap-font-reading);
    font-size: calc(12.5px * var(--yap-reading-scale));
    line-height: calc(1.6 * var(--yap-reading-leading));
  }
  .cbubble.user {
    align-self: flex-end;
    background: var(--yap-primary-wash);
  }
  .cbubble.assistant {
    align-self: flex-start;
    /* (A Code chat's: up to where its words were as they were written, ChatThread's --answer-pull: AgentWork's .wsaid.) */
    margin-top: var(--answer-pull, 0px);
    background: var(--yap-s2);
    border: 1px solid var(--yap-border-subtle);
  }
  /* An answer that opened an app: its logo before the words, the words' column beside it. */
  .cbubble.assistant.withapp {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    column-gap: 8px;
    align-items: start;
  }
  .cbubble.assistant.withapp > :global(:not(.appmarks)) {
    grid-column: 2;
  }
  .appmarks {
    grid-column: 1;
    grid-row: 1 / span 9;
    display: flex;
    gap: 4px;
    /* The first line's middle (under its paragraph's 4px): its height less the logo's, halved. */
    padding-top: calc(4px + (1.6em * var(--yap-reading-leading) - 20px) / 2);
  }
  .appmarks img {
    width: 20px;
    height: 20px;
    object-fit: contain;
    user-select: none;
  }
  .cbubble.assistant.fresh {
    animation: yap-card-in 280ms ease-out both;
  }
  @keyframes -global-yap-card-in {
    from {
      background-color: transparent;
      border-color: transparent;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .cbubble.assistant.fresh {
      animation: none;
    }
  }
  :global(:root[data-motion='reduced']) .cbubble.assistant.fresh {
    animation: none;
  }
  .cbubble:focus-visible {
    outline: 1.5px solid var(--yap-primary-line);
    outline-offset: 1px;
  }
  .cbody {
    margin: 0;
    overflow-wrap: anywhere;
  }
  /* An answer being written: a soft caret at the end of its last line. */
  .cbubble.streaming .cbody > :global(:is(p, h2, h3, h4, h5, blockquote):last-child)::after,
  .cbubble.streaming .cbody > :global(:is(ul, ol):last-child > li:last-child)::after {
    content: '';
    display: inline-block;
    width: 7px;
    height: 7px;
    margin-left: 5px;
    border-radius: 50%;
    background: var(--yap-primary);
    vertical-align: middle;
    animation: caret 1s ease-in-out infinite;
  }
  @keyframes caret {
    0%,
    100% {
      opacity: 0.25;
    }
    50% {
      opacity: 0.9;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .cbubble.streaming .cbody > :global(*)::after,
    .cbubble.streaming .cbody > :global(* > li)::after {
      animation: none;
    }
  }
  :global(:root[data-motion='reduced']) .cbubble.streaming .cbody > :global(*)::after,
  :global(:root[data-motion='reduced']) .cbubble.streaming .cbody > :global(* > li)::after {
    animation: none;
  }
  /* **The rows under a message** (16 Nov 2026): the Claude app's own sizes, measured with Yap beside it on one screen
     at one Windows scale (the first pass, sized to a share of Yap's text, came out about 0.75 of the app's):
     24 px squares side by side, glyphs about 12 px (a 16.5 px icon), the time 13.5 px. Those at Yap's default reading
     size, and in step with Settings → Appearance's reading size from there (--row). */
  .uacts,
  .msgfoot {
    --row: var(--yap-reading-scale);
    display: flex;
    align-items: center;
    min-width: 0;
    max-width: 100%;
    font-size: calc(13.5px * var(--row));
    line-height: 1.2;
  }
  .uacts {
    position: relative;
    justify-content: flex-end;
    gap: 0;
    /* (The last icon's ink under the bubble's text edge: the square's half less the glyph's.) */
    margin: 3px calc(13px - 5.9px * var(--row)) 0 auto;
  }
  /* The message and what's under it: no box of its own (the thread's flex column lays its parts out as before). */
  .chatmsg {
    display: contents;
  }
  /* **On hover, as the Claude app's** (16 Nov 2026): a row shows on hovering its message — the bubble, the row, or
     anything of the message's between —, on a keyboard focus in it (not a click's), and while an answer's read aloud
     or its chapter named; always with Message actions → Always show. Its ‹ 1/2 › always. It goes a moment after the
     pointer leaves, so the pointer can cross from the bubble to its row. */
  .reveal {
    display: inline-flex;
    align-items: center;
    gap: 0;
    opacity: 0;
    transition: opacity 120ms ease 160ms;
  }
  .chatmsg:hover .reveal,
  .chatmsg:has(:global(:focus-visible)) .reveal,
  .held .reveal,
  :global(:root[data-message-actions='always']) .reveal {
    opacity: 1;
    transition-delay: 0s;
  }
  /* A Code chat's ✓ / ✓✓ at rest: under the bubble's edge (its ink at the text's edge, as the row's last icon's), in
     the row's place; it gives way to the row's own when the row shows. */
  .ticks.rest {
    position: absolute;
    top: 50%;
    right: calc(5.9px * var(--row) - 0.23em);
    transform: translateY(-50%);
    pointer-events: none;
    transition: opacity 120ms ease 160ms;
  }
  .chatmsg:hover .ticks.rest,
  .chatmsg:has(:global(:focus-visible)) .ticks.rest {
    opacity: 0;
    transition-delay: 0s;
  }
  :global(:root[data-message-actions='always']) .ticks.rest {
    display: none;
  }
  .act {
    flex: 0 0 auto;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: calc(24px * var(--row));
    height: calc(24px * var(--row));
    padding: 0;
    border: none;
    border-radius: calc(6px * var(--row));
    background: none;
    color: var(--yap-muted);
    font: inherit;
    cursor: pointer;
    transition:
      background 0.12s,
      color 0.12s;
  }
  .act svg {
    width: calc(16.5px * var(--row));
    height: calc(16.5px * var(--row));
  }
  .act:hover {
    background: color-mix(in srgb, var(--yap-fg) 8%, transparent);
    color: var(--yap-fg);
  }
  .act:focus-visible {
    outline: 2px solid var(--yap-focus-ring);
    outline-offset: 0;
  }
  .act.on {
    color: var(--yap-fg);
  }
  .act.off,
  .act.off:hover {
    opacity: 0.45;
    background: none;
    color: var(--yap-muted);
    cursor: default;
  }
  /* Pinned as a chapter: the pin filled; while it's named, a soft pulse. */
  .act.on :global(.pinhead) {
    fill: currentColor;
  }
  .act.busy {
    cursor: progress;
    animation: pinning 1s ease-in-out infinite;
  }
  @keyframes pinning {
    50% {
      opacity: 0.45;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .act.busy {
      animation: none;
    }
  }
  :global(:root[data-motion='reduced']) .act.busy {
    animation: none;
  }
  .when,
  .dot {
    flex: 0 0 auto;
    color: var(--yap-muted);
    white-space: nowrap;
  }
  .when {
    margin: 0 0.2em 0 0.75em;
  }
  .dot {
    margin: 0 0.4em;
  }
  .ticks {
    flex: 0 0 auto;
    display: inline-flex;
    align-items: center;
    gap: 0.25em;
    color: var(--yap-muted);
  }
  /* Read: ✓✓ in WhatsApp's read blue (the ticks alone, nothing behind them); ✓ Sent stays grey. */
  .ticks[data-state='read'] {
    color: var(--yap-tick-read);
  }
  .ticks + .when {
    margin-left: 0.35em;
  }
  .ticks svg {
    width: 1.3em;
    height: 1.1em;
  }
  .vh {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
    white-space: nowrap;
  }
  .stoppednote {
    align-self: flex-end;
    margin: -4px 4px 2px 0;
    font-size: 10.5px;
    color: var(--yap-muted-55);
  }
  .cwait {
    margin: 4px 0 0;
    font-size: 12px;
    color: var(--yap-muted);
  }
  /* A web answer's citations: small numbered pills in the text. */
  .cbubble.assistant :global(.md-cites) {
    display: inline-flex;
    gap: 2px;
    margin-left: 2px;
    vertical-align: 1px;
  }
  .cbubble.assistant :global(a.md-cite) {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 15px;
    height: 15px;
    padding: 0 4px;
    box-sizing: border-box;
    border-radius: var(--yap-r-full);
    background: var(--yap-s1);
    border: 1px solid var(--yap-border-subtle);
    color: var(--yap-muted);
    font-size: 9.5px;
    font-weight: 650;
    line-height: 1;
    text-decoration: none;
  }
  .cbubble.assistant :global(a.md-cite:hover) {
    color: var(--yap-primary);
    border-color: color-mix(in srgb, var(--yap-primary) 45%, var(--yap-border-subtle));
  }
  /* The passage a question was about, over it: quiet, three lines at most. */
  .quoted {
    margin: 0 0 6px;
    padding: 2px 0 2px 9px;
    border-left: 2px solid var(--yap-primary-line);
    font-size: 12.5px;
    line-height: 1.45;
    color: var(--yap-muted);
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
    overflow-wrap: anywhere;
    white-space: pre-line;
  }
  /* "Selected in Notepad": text from another app (chat/assistant/selected.rs). */
  .quotefrom {
    display: block;
    font-size: 11.5px;
    font-weight: 600;
    color: var(--yap-fg-62);
  }
  /* A document's pill under the answer that made or changed it. */
  .docpills {
    align-self: flex-start;
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    max-width: 78%;
  }
  .docpill {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    max-width: 340px;
    height: 32px;
    padding: 0 12px 0 10px;
    border: 1px solid var(--yap-border-subtle);
    border-radius: var(--yap-r);
    background: var(--yap-s1);
    color: var(--yap-fg);
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }
  .docpill:hover {
    border-color: var(--yap-border-hover);
    background: var(--yap-s2);
  }
  .docpill:focus-visible {
    outline: 2px solid var(--yap-primary-line);
    outline-offset: 1px;
  }
  .docpill svg {
    flex: 0 0 auto;
    width: 15px;
    height: 15px;
    color: var(--yap-primary);
  }
  .docpill .doctitle {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .docopen {
    flex: 0 0 auto;
    color: var(--yap-primary);
  }
  .cbubble.assistant :global(p) {
    margin: 4px 0;
  }
  .cbubble.assistant :global(ul),
  .cbubble.assistant :global(ol) {
    margin: 4px 0;
    padding-left: 18px;
  }
  /* Headings (markdown.js draws `#` as h2 … `####` as h5): four sizes, as
     the Claude app's answers have them. */
  .cbubble.assistant :global(h2),
  .cbubble.assistant :global(h3),
  .cbubble.assistant :global(h4),
  .cbubble.assistant :global(h5) {
    margin: 12px 0 4px;
    font-weight: 650;
    line-height: 1.3;
  }
  .cbubble.assistant :global(h2) {
    font-size: calc(18px * var(--yap-reading-scale));
  }
  .cbubble.assistant :global(h3) {
    font-size: calc(15.5px * var(--yap-reading-scale));
  }
  .cbubble.assistant :global(h4) {
    font-size: calc(13.5px * var(--yap-reading-scale));
  }
  .cbubble.assistant :global(h5) {
    font-size: calc(12.5px * var(--yap-reading-scale));
  }
  .cbubble.assistant :global(.cbody > :is(h2, h3, h4, h5):first-child) {
    margin-top: 2px;
  }
  .cbubble.assistant :global(code) {
    font-family: ui-monospace, Consolas, monospace;
    font-size: calc(11.5px * var(--yap-reading-step));
    background: var(--yap-s1);
    border-radius: 4px;
    padding: 1px 5px;
  }

  .cbubble.reading {
    border-color: color-mix(in srgb, var(--yap-primary) 45%, var(--yap-border-subtle));
  }
  /* The person's words as they wrote them: their line breaks kept (a pasted list, a prompt in parts). */
  .saidtext {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  /* What was said while recording: a line each, its moment first (a click plays from there). */
  .saidline {
    display: flex;
    gap: 10px;
  }
  .saidline + .saidline {
    margin-top: 2px;
  }
  .saidat {
    flex: 0 0 auto;
    padding: 0;
    border: 0;
    background: none;
    color: var(--yap-primary);
    font: inherit;
    font-size: 0.9em;
    font-variant-numeric: tabular-nums;
    text-decoration: underline;
    text-decoration-color: var(--yap-primary-line);
    text-underline-offset: 2px;
    cursor: pointer;
  }
  .saidat:hover {
    text-decoration-color: currentColor;
  }
  .viavoice {
    display: inline-flex;
    vertical-align: -1px;
    margin-right: 5px;
    color: var(--yap-primary);
  }
  .viavoice svg {
    width: 11px;
    height: 11px;
  }
  /* Under an answer: Copy, Fork from here, Pin as chapter, Read aloud (■ while it reads), then its time and model or
     "Speaking…" (the rows' sizes: .uacts, .msgfoot above). The first icon's ink under the bubble's text. */
  .msgfoot {
    align-self: flex-start;
    gap: 0;
    min-height: calc(24px * var(--row));
    margin: -2px 0 2px calc(13px - 5.9px * var(--row));
  }
  /* (Its shown part shrinks, so the model's name is cut short in a narrow row.) */
  .msgfoot .reveal {
    flex: 0 1 auto;
    min-width: 0;
  }
  /* (Being read: Read aloud's square in the primary colour.) */
  .msgfoot .act.reading {
    color: var(--yap-primary);
  }
  .speaking {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    margin-left: 0.75em;
    font-size: 0.93em;
    font-weight: 600;
    color: var(--yap-primary);
  }
  .bars {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    height: 10px;
  }
  .bars i {
    width: 2px;
    height: 100%;
    border-radius: 1px;
    background: currentColor;
    animation: talk 0.9s ease-in-out infinite;
  }
  .bars i:nth-child(2) {
    animation-delay: 0.15s;
  }
  .bars i:nth-child(3) {
    animation-delay: 0.3s;
  }
  @keyframes talk {
    0%,
    100% {
      transform: scaleY(0.35);
    }
    50% {
      transform: scaleY(1);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .bars i {
      animation: none;
      transform: scaleY(0.7);
    }
  }
  /* The model that wrote it: after the time, quieter, cut short when the row's narrow. */
  .byline {
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    /* (Smaller than the time: the app has none, so it stays out of the way.) */
    font-size: 0.89em;
    color: var(--yap-muted-55);
  }
  .byline.stopped {
    flex: 0 0 auto;
    margin-left: 0.35em;
  }

  /* ---- Snip to Chat: the screenshots in a question ---- */
  /* With screenshots, the question is a column: the pictures, then its
     words in the bubble (the Claude app's user turn). */
  .cbubble.user.withshots {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 6px;
    padding: 0;
    background: none;
  }
  .cbubble.user.withshots .utext {
    max-width: 100%;
    padding: 8px 12px;
    border-radius: 12px;
    background: var(--yap-primary-wash);
  }
  .shots {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    /* Each its own height (its frame's aspect-ratio), lined up at the foot. */
    align-items: flex-end;
    gap: 6px;
    max-width: 100%;
  }
  /* A screen recording: its player in the screenshot frame, a quiet line under it. */
  .recording {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 4px;
    margin: 0;
  }
  .recframe video {
    display: block;
    width: 100%;
    height: 100%;
    border-radius: inherit;
    background: #000;
  }
  .reccap {
    color: var(--yap-muted);
    font-size: 11.5px;
    font-variant-numeric: tabular-nums;
  }

  /* The picture's button fills its frame (app.css .shotframe). */
  .shot {
    position: absolute;
    inset: 0;
    display: block;
    padding: 0;
    border: none;
    border-radius: inherit;
    overflow: hidden;
    background: none;
    cursor: zoom-in;
  }
  .shot:focus-visible {
    outline: none;
  }
  .shotframe:has(.shot:focus-visible) {
    box-shadow: var(--yap-focus);
  }
  .shot.gone {
    position: static;
    padding: 10px 14px;
    border: 1px dashed var(--yap-border);
    border-radius: 10px;
    font-family: var(--yap-font-ui, inherit);
    font-size: 11.5px;
    color: var(--yap-muted);
    background: var(--yap-s2);
    cursor: default;
  }
  /* Sent as its text: the picture stays for you, quieter. */
  .shotframe.astext .shot {
    opacity: 0.75;
  }
  .astextnote {
    position: absolute;
    right: 6px;
    bottom: 6px;
    z-index: 2;
    padding: 1px 7px;
    border-radius: var(--yap-r-full);
    background: var(--yap-s2);
    color: var(--yap-muted);
    font-family: var(--yap-font-ui, inherit);
    font-size: 10.5px;
    font-weight: 600;
  }
  .screentext {
    margin-top: 6px;
    font-family: var(--yap-font-ui, inherit);
    font-size: 11.5px;
    color: var(--yap-muted);
  }
  .screentext summary {
    cursor: pointer;
  }
  .screentext pre {
    max-height: 180px;
    overflow: auto;
    margin: 6px 0 0;
    padding: 6px 8px;
    border-radius: var(--yap-r-sm, 6px);
    background: var(--yap-s1);
    color: var(--yap-fg);
    font-family: ui-monospace, Consolas, monospace;
    font-size: 11px;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  /* Thought through (Think): the thinking, folded above the answer. */
  .thought,
  .thoughtline {
    align-self: flex-start;
    max-width: 78%;
    margin: 0;
    font-size: 11.5px;
    color: var(--yap-muted);
  }
  .thought summary {
    cursor: pointer;
    width: fit-content;
  }
  .thought summary:focus-visible {
    outline: 2px solid var(--yap-primary-line);
    outline-offset: 1px;
    border-radius: var(--yap-r-sm, 6px);
  }
  /* (Its thinking as it comes, over the thread's line.) */
  .thought.live {
    width: 78%;
  }
  .thoughttext {
    max-height: 220px;
    overflow: auto;
    margin: 6px 0 2px;
    padding: 6px 10px;
    border-left: 2px solid var(--yap-border);
    color: var(--yap-muted);
    font-family: var(--yap-font-reading);
    font-size: calc(11.5px * var(--yap-reading-scale));
    line-height: 1.5;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  /* Said on a call: the sound-wave mark in the gutter left of the reply, as the Claude app draws it. */
  .cbubble.assistant.spoken {
    position: relative;
  }
  .spokenmark {
    position: absolute;
    left: -24px;
    top: 3px;
    width: 16px;
    height: 16px;
    color: var(--yap-muted);
    opacity: 0.7;
  }
  .spokenmark svg {
    width: 16px;
    height: 16px;
    display: block;
  }
</style>
