<script>
  // **An agent's work, in the thread** (11 Nov 2026, after Claude Code's own
  // transcript): under the answer that sent it, in a Code chat, what the agent
  // says as it goes — plain words, no bubble — and between them one quiet line
  // for each stretch of steps ("Ran 3 commands, edited convert.js +4 −1 ›"),
  // which opens into a row for each step, each opening to its diff or its
  // command and what it printed (StepRows). Before, the thread said "On it"
  // and then nothing until the report: all of this was only in the Agent tab.
  //
  // - Its log comes from stores/agentLogs.svelte.js (read once, then live);
  //   the turn's events are `turnsOf`'s, grouped by core/agents.js `workOf`.
  // - While it works, the last line is the step it's on, with a spinner —
  //   in the thread, **the lead** instead (14 Nov 2026, the maintainer: the
  //   chat's own Claude "like the leader… clearly different from the agent
  //   animations"): its crew character in a captain's cap, conducting
  //   (CrewAvatar's `lead`), and how long it's worked ("3m 44s"; its tokens
  //   aren't here: the context ring under the message box has them — the
  //   maintainer, 14 Nov 2026). Writing, or
  //   between steps, the lead stays on a line of its own at the foot.
  // - **Its words as it writes them** (12 Nov 2026, as Claude Code's own
  //   transcript shows them): the message it's writing now is the last
  //   paragraph, growing (`agentLogs.saying`, live only); once it's whole
  //   it's the `said` line that was coming, or its final words (the
  //   chat's answer, below). Before, each message appeared at once when it
  //   was finished.
  // - A step whose tool call came back with a picture (a picture file read,
  //   a screenshot a tool took: agents/pictures.rs) ends its line with it,
  //   small (StepPictures), as Claude Code's transcript does; opened, its
  //   row has it. A click opens it (`onview`).
  // - Its final words aren't here once they're the chat's answer, right
  //   below (`answered`: the thread has it). Until then they stay where
  //   they were written: never shown twice, never gone for a moment.
  // - A turn's end is its own last event's (core/agents.js `turnEnd`): the
  //   store's record follows a moment later.
  // - Nothing to show (no log yet, a turn that never ran): nothing drawn.
  //
  // **Whose work shows where** (12 Nov 2026, the maintainer: "if you send out
  // an agent I don't think I see the work the agent does in the main chat
  // window, only if you yourself do it"): in the thread, only a Code chat
  // that works directly (its own session's work, under the message that
  // asked). An agent Chat sent out shows this same work in its row of the
  // Agent panel (`events`: that turn's, handed in; `wide`: the row's width),
  // with its last words too, since no report follows it there.
  //
  // **In order with the person's own messages** (15 Nov 2026, as Claude
  // Code's app lays a turn out): a message they sent while it worked shows
  // where Claude read it, and the work after it under it (core/agents.js
  // `turnParts`: the log's `read` events). The thread draws a turn as one
  // AgentWork a part — the first under the message that asked, each next
  // under the message read there (`notes`, `after`); only the last has the
  // lead, its words as written and its final words.
  //
  // **Its to-do list** (the thread's, `cards`; 16 Nov 2026, as the Claude
  // app has it): while the turn works, the live list isn't here but at the
  // thread's foot, the last thing above the message box (ChatThread,
  // core/agents.js `todoAtFoot`). A part followed by a message it read keeps
  // the list as it stood at its end — "Plan from before your last message" —
  // and the live one goes on at the foot once Claude writes it again after
  // that message (AgentTodoCard). **Once the turn ends, no list** (6 Dec 2026,
  // as the Claude app: "do we need to have the to-dos once it's done?"): its
  // answer and "Edited N files" say what came of it (TurnChanges).
  //
  // **The transcript view** (`view`, threadView.svelte.js: the chat's ⋯):
  // Normal, Thinking — its thinking too, between the stretches, quiet and
  // italic (the log's `thought`), under "Thought for 4s" (`thoughtMs`) — or
  // Verbose: that, and every stretch and row open. Opus 5.5's and Sonnet
  // 5.5's thinking comes with no words in a Claude Code run like Yap's (no
  // flag, setting or variable asks for them: yap-code.md): its line is the
  // time alone, the first saying plainly why.
  //
  // **A picture opens the viewer, paged** (`onpaged(list, at)`): ‹ 2 of 4 ›
  // across the whole turn's pictures, each captioned with its step, as
  // Claude Code's app pages a turn's. (The Agent panel's rows open the
  // panel's picture tab: `onview`.)
  //
  // **Waiting for its background work** (16 Nov 2026, agents/runner/
  // background.rs): its answer is in and a helper or a command it left
  // running hasn't reported back, so the lead stays, its line saying what
  // it waits for ("Waiting for background work (1 helper)"); what comes back
  // is the rest of its answer. Waited 45 minutes, it asks under the lead
  // whether to keep waiting (`agent_keep_waiting`) or stop it (`agent_stop`).
  //
  // Its own small chunk (ChatThread and AgentPanel import it lazily).
  import { invoke } from '@tauri-apps/api/core';
  import { workOf, workSummary, turnsOf, turnEnd, groupPictures, shownStepPicture, turnParts, turnPictures, todosIn, thoughtFor, THOUGHT_NOT_SENT } from '../../core/agents.js';
  import { isLive } from '../../core/agentNow.js';
  import { renderMarkdown } from '../../core/markdown.js';
  import { colourCode } from '../../ui/colourCode.js';
  import { codeCopy } from '../../ui/codeCopy.js';
  import { markdownVisuals } from '../../ui/markdownVisuals.js';
  import { freshWords } from '../../ui/freshWords.js';
  import { getContext } from 'svelte';
  import { fileLinks, CODE_FILES } from '../../ui/fileLinks.js';
  import { agentLogs, watchAgentLog, watchSaying } from '../../stores/agentLogs.svelte.js';
  import StepPictures from './StepPictures.svelte';
  import CrewAvatar from './CrewAvatar.svelte';
  import { characterFor } from '../../core/crew.js';
  import { workerName } from '../../core/working.js';
  import { workClock } from '../../core/agents.js';
  import { turnSecs } from '../../core/agentPanel.js';
  import StepRows from './StepRows.svelte';
  import AgentTodoCard from './AgentTodoCard.svelte';
  import { showsThinking } from './threadView.svelte.js';

  /**
   * `agent`: the pill's (its record, as the store has it); `turn`: which of
   * its turns; `line`: the line it's on now; `onview(picture)`: open a step's
   * picture (a `ShownPicture`); `answered`: its final words are the
   * chat's answer in the thread now (null: go by the turn's end). In the
   * Agent panel's row: `events` (the turn's own, so its log isn't read
   * again), `status` (the turn's) and `wide`. In the thread: `notes` (the
   * ids of the messages it may have read as it worked), `after` (which part
   * this is: the message it follows, null for the first), `view` (the chat's
   * transcript view), `cards` (its to-do list here) and `onpaged(list, at)`.
   * A row's own view (AgentTaskTab): `events` as the row, `stretchesOpen`.
   */
  let {
    agent,
    turn = 1,
    line = '',
    onview = null,
    events = null,
    status = null,
    wide = false,
    answered = null,
    notes = [],
    after = null,
    view = 'normal',
    cards = false,
    onpaged = null,
    stretchesOpen = false,
  } = $props();
  // A Code chat's paths in what Claude said are links to the file (ChatView's context).
  const codeFiles = getContext(CODE_FILES) ?? null;

  $effect(() => {
    if (events == null && agent?.id) watchAgentLog(agent.id);
  });
  const log = $derived(events == null ? agentLogs.by[agent?.id] || [] : []);
  const note = $derived(events == null ? (turnsOf(agent, log).find((t) => t.n === turn) ?? null) : null);
  const end = $derived(turnEnd(events == null ? note?.events : null));
  const live = $derived(events == null ? isLive(note?.status) && !end.over : isLive(status));
  /** The turn's parts, at the messages it read (one in the Agent panel's row). */
  const parts = $derived(events != null ? [{ after: null, events }] : turnParts(note?.events || [], notes));
  const at = $derived(parts.findIndex((p) => p.after === after));
  const part = $derived(at >= 0 ? parts[at] : null);
  /** This is its last part: where it is now. */
  const latest = $derived(at === parts.length - 1);
  /** At work, here (an earlier part is done with). */
  const working = $derived(live && latest);
  /** Its final words, left out of its work: once the turn is over, or — in the thread — once they're the answer there. */
  const final = $derived(latest && (answered ?? !live) ? note?.text || end.text : '');
  $effect(() => {
    watchSaying();
  });
  /** The message it's writing now, so far (this turn's, while it works). */
  const saying = $derived.by(() => {
    const now = working && agent?.id ? agentLogs.saying[agent.id] : null;
    return now && now.turn === turn ? now.text : '';
  });
  // (Housekeeping alone — "Starting Claude Code" — is a line only while it's what the agent is on: not once it writes.)
  const onStep = $derived(working && !saying);
  const thinking = $derived(showsThinking(view));
  const items = $derived(!part ? [] : events != null ? workOf(events, '', onStep, { thinking }) : note?.startedTs || live ? workOf(part.events, final, onStep, { thinking }) : []);
  /** The first thought here whose words weren't sent: it says why, the rest their time alone. */
  const firstUnsent = $derived(items.findIndex((it) => it.kind === 'thought' && !it.text));
  /** **The lead**: in the thread it's the chat's own Claude at work (an agent's row in the Agent panel has its own walking crew). */
  const lead = $derived(events == null);
  let now = $state(Date.now() / 1000);
  $effect(() => {
    if (!lead || !working) return;
    now = Date.now() / 1000;
    const tick = setInterval(() => (now = Date.now() / 1000), 1000);
    return () => clearInterval(tick);
  });
  /** **The turn's over, its answer not in yet** (its words still the work's last, as they were written): the
      lead's line keeps its place, empty, until the answer takes it — one swap, never a line gone and then the answer
      half a second later (12 Dec 2026, the maintainer's recording). */
  const holding = $derived(lead && !working && answered === false && items.at(-1)?.kind === 'said');
  /** "1m 12s": how long it's worked this turn. */
  const clock = $derived(lead && working && note ? workClock(turnSecs(note, now)) : '');
  /** Its step line is up now (the last item a stretch of steps): the lead's on it; else on a line of its own. */
  const stepUp = $derived(onStep && items.length > 0 && items[items.length - 1].kind === 'work');
  // (Yap's own harness: its model's character and name — "ChatGPT is working", core/working.js.)
  const leadName = $derived(characterFor(agent?.engine === 'yap' ? agent?.provider : 'claude-plan', agent?.model));
  const leadLabel = $derived(`${workerName(agent)} is working`);
  /** The stretches the person opened or folded (by their first call: a stretch keeps it as more come, and whichever view shows it); Verbose opens them all. */
  let opened = $state({});
  const keyOf = (it, i) => it.steps?.[0]?.calls?.[0] ?? `at${i}`;
  // (`stretchesOpen`: every stretch starts open — a row's own view, AgentTaskTab — its rows folded.)
  const isOpen = (key) => opened[key] ?? (view === 'verbose' || stretchesOpen);
  const toggle = (key) => (opened = { ...opened, [key]: !isOpen(key) });

  // ---- Its to-do list (the thread's)
  // (No record of the list once the turn's over: 6 Dec 2026, as the Claude app — while it works it's at the thread's
  // foot, `todoAtFoot`.)
  /** The list as it stood at this part's end, before the message after it: while the turn still works. */
  const beforeList = $derived(cards && part && !latest && live ? todosIn(part.events) : null);
  const beforeLabel = $derived(at === parts.length - 2 ? 'Plan from before your last message' : 'Plan from before your message');

  // ---- Its pictures, paged in the viewer
  const pictures = $derived(onpaged && events == null ? turnPictures(note?.events || []).map((p) => shownStepPicture(p, agent?.folder)) : []);
  function viewPicture(p) {
    const k = pictures.findIndex((x) => x.id === p?.id);
    if (onpaged && k >= 0) onpaged(pictures, k);
    else onview?.(shownStepPicture(p, agent?.folder));
  }
  const hasCard = $derived(!!beforeList?.length);

  // ---- Waiting for its background work: asked whether to keep waiting
  /** Waited long enough that the person is asked (Rust's `waiting.ask`): here, at the lead. */
  const waitAsk = $derived(lead && working && agent?.waiting?.ask ? agent.waiting : null);
  const waitedMins = $derived(waitAsk ? Math.max(1, Math.round((now - (Number(waitAsk.since) || now)) / 60)) : 0);
  let answering = $state(false);
  async function keepWaiting(stop) {
    if (answering || !agent?.id) return;
    answering = true;
    try {
      await invoke(stop ? 'agent_stop' : 'agent_keep_waiting', { id: agent.id });
    } catch {
      /* it ended meanwhile: its record says so */
    } finally {
      answering = false;
    }
  }
</script>

{#if items.length || saying || hasCard}
  <div class="agentwork" class:wide data-testid="chat-agent-work" data-agent={agent?.id} data-turn={turn} data-part={at} data-live={working ? 'true' : 'false'} data-view={view}>
    {#each items as it, i (i)}
      {#if it.kind === 'said'}
        <div class="wsaid" data-testid="chat-agent-work-said" use:colourCode use:codeCopy use:markdownVisuals use:fileLinks={codeFiles}>{@html renderMarkdown(it.text)}</div>
      {:else if it.kind === 'notice'}
        <!-- A quiet line of Yap's own: background work from before that Claude Code says stopped. -->
        <div class="wnotice" data-testid="chat-agent-work-notice">{it.text}</div>
      {:else if it.kind === 'thought'}
        <!-- Its thinking (the Thinking and Verbose views): quieter than its words, with how long it took. Words
             Claude Code didn't send (Opus 5.5, Sonnet 5.5): its time alone, and the first such line says why. -->
        <div class="wthought" class:unsent={!it.text} data-testid="chat-agent-work-thought" data-sent={it.text ? 'true' : 'false'} title={it.text ? null : THOUGHT_NOT_SENT}>
          <span class="wthink">{thoughtFor(it.ms)}</span>
          {#if it.text}
            <div class="wthoughttext">{@html renderMarkdown(it.text)}</div>
          {:else if i === firstUnsent}
            <span class="wnotsent" data-testid="chat-agent-work-thought-not-sent">{THOUGHT_NOT_SENT}</span>
          {/if}
        </div>
      {:else}
        {@const busy = onStep && i === items.length - 1}
        {@const summary = busy && line ? [{ text: line }] : workSummary(it, busy)}
        {@const key = keyOf(it, i)}
        {@const open = isOpen(key)}
        <div class="wgroup" data-testid="chat-agent-work-steps" data-open={open ? 'true' : 'false'} data-busy={busy ? 'true' : 'false'}>
          <div class="wrow">
            <button type="button" class="wline" aria-expanded={open} onclick={() => toggle(key)} title={open ? 'Hide the steps' : 'Show the steps'}>
              {#if busy && lead}<CrewAvatar character={leadName} prop="lead" pose="working" size={0.75} label={leadLabel} testid="chat-lead" />{:else if busy}<span class="spin" aria-hidden="true"></span>{/if}
              <span class="wtext">
                {#each summary as p, k (k)}{k ? ', ' : ''}{p.text}{#if p.added}<span class="plus">+{p.added}</span>{/if}{#if p.removed}<span class="minus">−{p.removed}</span>{/if}{/each}
              </span>
              {#if busy && clock}<span class="wclock" data-testid="chat-lead-clock">{clock}</span>{/if}
              <svg class="chev" class:down={open} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9 6l6 6-6 6" /></svg>
            </button>
            <!-- The pictures its steps came back with, at the end of the line (opened: each by its step). -->
            {#if !open}<StepPictures pictures={groupPictures(it)} onview={viewPicture} />{/if}
          </div>
          {#if open}<StepRows steps={it.steps} {busy} onview={viewPicture} allOpen={view === 'verbose'} />{/if}
        </div>
      {/if}
    {/each}
    {#if saying}
      <!-- (Its code is coloured once the message is whole: not at every piece. New words fade in: freshWords.) -->
      <div class="wsaid" data-testid="chat-agent-work-saying" aria-live="off" use:freshWords={saying}>{@html renderMarkdown(saying)}</div>
    {/if}
    {#if lead && working && !stepUp}
      <!-- The lead, writing or between steps: on a line of its own at the foot, as Claude Code's working line.
           Under its words — being written, or just written and now thinking — it's where the answer's row will be,
           at its height (`underwords`). -->
      <div class="wlead" class:underwords={!!saying || items.at(-1)?.kind === 'said'} data-testid="chat-lead-line">
        <CrewAvatar character={leadName} prop="lead" pose="working" size={0.75} label={leadLabel} testid="chat-lead" />
        <span class="wtext">{saying ? 'Writing' : line || 'Thinking'}</span>
        {#if clock}<span class="wclock" data-testid="chat-lead-clock">{clock}</span>{/if}
      </div>
    {:else if holding}
      <div class="wlead underwords held" aria-hidden="true" data-testid="chat-lead-held"></div>
    {/if}
    {#if waitAsk}
      <!-- Waited long for its background work: keep waiting, or stop it (never stopped unasked). -->
      <div class="wwait" role="group" aria-label="Background work" data-testid="chat-agent-wait-ask">
        <span class="wwaittext">Still waiting for background work{waitAsk.what ? ` (${waitAsk.what})` : ''} after {waitedMins === 1 ? '1 minute' : `${waitedMins} minutes`}.</span>
        <span class="wwaitbtns">
          <button type="button" class="wbtn primary" disabled={answering} onclick={() => keepWaiting(false)} data-testid="chat-agent-wait-keep">Keep waiting</button>
          <button type="button" class="wbtn" disabled={answering} onclick={() => keepWaiting(true)} data-testid="chat-agent-wait-stop">Stop it</button>
        </span>
      </div>
    {/if}
    {#if beforeList?.length}
      <!-- The plan as it stood when the person wrote: it stays here, above their message. -->
      <div class="wcard"><AgentTodoCard {agent} {turn} list={beforeList} before={beforeLabel} /></div>
    {/if}
  </div>
{/if}

<style>
  .agentwork {
    align-self: flex-start;
    display: flex;
    flex-direction: column;
    gap: 6px;
    box-sizing: border-box;
    /* (Never narrower than an answer's card and its edge, so its words wrap as the card's: ChatThread's --yap-answer-width.) */
    width: max(min(620px, 86%), calc(var(--yap-answer-width, 0px) + 15px));
    /* (In line with a bubble's words: its border and padding.) */
    padding: 2px 2px 2px 13px;
    color: var(--yap-fg);
    font-size: calc(12.5px * var(--yap-reading-scale, 1));
    line-height: 1.5;
  }
  /* In the Agent panel's row: the row's own width, no bubble to line up with. */
  .agentwork.wide {
    align-self: stretch;
    width: 100%;
    padding: 0;
  }
  /* **What it said**: plain words, no bubble — set exactly as an answer's card sets its words (ChatMessage's
     `.cbubble.assistant`: the reading font, size and leading, its paragraphs, lists, headings and code, the card's
     words' width — its 78 % is its content box's — `--yap-answer-width` from ChatThread), and as far below what's above as the
     card's words will be. So when the words being written become the answer, the card comes round them and nothing
     moves or wraps again (12 Dec 2026: the maintainer's recording, the text "snaps into its card in one frame,
     re-wrapping and jumping": 525 → 490 px wide, 21 → 22 px lines, the view 130 px). The sums: the card's words sit
     1 + 8 + 4 px into it, the card 8 px (the column's gap) less --answer-pull (4 px in a Code chat) after the work,
     whose foot is 2 px; so 9 px above words after a step (6 px of gap with it) and 3 px above the first (2 px of
     padding, 8 px of gap before the work). */
  .wsaid {
    min-width: 0;
    max-width: var(--yap-answer-width, 100000px);
    margin-top: 9px;
    overflow-wrap: anywhere;
    font-family: var(--yap-font-reading);
    line-height: calc(1.6 * var(--yap-reading-leading, 1));
  }
  .wsaid:first-child {
    margin-top: 3px;
  }
  .agentwork.wide .wsaid {
    margin-top: 0;
  }
  .wsaid :global(p) {
    margin: 4px 0;
  }
  .wsaid :global(ul),
  .wsaid :global(ol) {
    margin: 4px 0;
    padding-left: 18px;
  }
  .wsaid :global(:is(h2, h3, h4, h5)) {
    margin: 12px 0 4px;
    font-weight: 650;
    line-height: 1.3;
  }
  .wsaid :global(h2) {
    font-size: calc(18px * var(--yap-reading-scale, 1));
  }
  .wsaid :global(h3) {
    font-size: calc(15.5px * var(--yap-reading-scale, 1));
  }
  .wsaid :global(h4) {
    font-size: calc(13.5px * var(--yap-reading-scale, 1));
  }
  .wsaid :global(h5) {
    font-size: calc(12.5px * var(--yap-reading-scale, 1));
  }
  .wsaid > :global(:is(h2, h3, h4, h5):first-child) {
    margin-top: 2px;
  }
  .wsaid :global(code) {
    font-family: ui-monospace, Consolas, monospace;
    font-size: calc(11.5px * var(--yap-reading-step, 1));
    background: var(--yap-s1);
    border-radius: 4px;
    padding: 1px 5px;
  }
  .wsaid :global(pre) {
    margin: 4px 0;
    padding: 8px 10px;
    border-radius: 8px;
    background: var(--yap-s2);
    overflow-x: auto;
  }
  .wsaid :global(pre code) {
    padding: 0;
    background: none;
  }
  /* A word just arrived: dim, brightening to full (freshWords.js). */
  .wsaid :global(.fresh) {
    animation: yap-fresh-word 420ms ease-out both;
  }
  @keyframes -global-yap-fresh-word {
    from {
      opacity: 0.3;
    }
  }
  /* Its to-do list: in line with the thread's edge, not its words'. */
  .wcard {
    margin-left: -13px;
  }
  /* Its thinking (Thinking, Verbose): quiet, italic, a hairline to its left. */
  .wthought {
    min-width: 0;
    padding: 1px 0 1px 9px;
    border-left: 2px solid var(--yap-border-subtle);
    color: var(--yap-muted);
    font-size: 12px;
    overflow-wrap: anywhere;
  }
  .wthink {
    display: block;
    margin-bottom: 1px;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.01em;
  }
  .wthoughttext {
    font-style: italic;
  }
  /* A thought whose words weren't sent: its time on one quiet line, the first one saying why. */
  .wthought.unsent .wthink {
    display: inline;
    margin: 0;
  }
  .wnotsent {
    display: block;
    color: var(--yap-muted-70);
    font-size: 11px;
    font-style: italic;
  }
  .wthoughttext :global(p) {
    margin: 0 0 4px;
  }
  .wthoughttext :global(p:last-child) {
    margin-bottom: 0;
  }
  .wthoughttext :global(ul),
  .wthoughttext :global(ol) {
    margin: 0 0 4px;
    padding-left: 18px;
  }
  /* A stretch of steps: one quiet line, its pictures at its end. */
  .wgroup {
    min-width: 0;
  }
  .wrow {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .wline {
    display: inline-flex;
    align-items: center;
    gap: 6px;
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
  /* The lead, taller than a line of words: drawn whole, laid out as the words' line, so a step's end moves nothing. */
  .wline :global(.crew.size-line),
  .wlead :global(.crew.size-line) {
    margin: -4px 0;
  }
  .wline:hover {
    color: var(--yap-fg-80);
  }
  .wline:focus-visible {
    outline: 2px solid var(--yap-primary-line);
    outline-offset: 1px;
  }
  .wtext {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .plus,
  .minus {
    margin-left: 5px;
  }
  .plus {
    color: var(--yap-success-text);
    font-variant-numeric: tabular-nums;
  }
  .minus {
    color: var(--yap-danger);
    font-variant-numeric: tabular-nums;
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
  /* How long it's worked: quieter than its words. */
  .wclock {
    flex: 0 0 auto;
    color: var(--yap-muted-70);
    font-variant-numeric: tabular-nums;
  }
  /* The lead on a line of its own (writing, or between steps). */
  .wlead {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 2px 0;
    color: var(--yap-muted);
  }
  /* Under its words: in the answer's row's place and at its height (ChatMessage's .msgfoot: 6 px under the card,
     24 px a row), so the line and the row swap in one slot. */
  .wlead.underwords {
    box-sizing: border-box;
    min-height: calc(24px * var(--yap-reading-scale, 1));
    margin-top: 9px;
    padding: 0;
  }
  .wlead.held {
    visibility: hidden;
  }
  /* A quiet line of Yap's own (background work from before, stopped). */
  .wnotice {
    color: var(--yap-muted);
    font-size: 12px;
    font-style: italic;
  }
  /* Waited long for its background work: keep waiting, or stop it (PageConfirm's card, quieter). */
  .wwait {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 10px;
    max-width: min(520px, 100%);
    margin: 2px 0;
    padding: 8px 12px;
    border: 1px solid var(--yap-primary-line);
    border-radius: 10px;
    background: var(--yap-paper);
    color: var(--yap-paper-ink);
    font-size: 13px;
  }
  .wwaittext {
    min-width: 0;
  }
  .wwaitbtns {
    display: flex;
    gap: 8px;
  }
  .wbtn {
    height: 28px;
    padding: 0 12px;
    border: 1px solid var(--yap-paper-rule);
    border-radius: 999px;
    background: var(--yap-paper);
    color: var(--yap-paper-ink);
    font: inherit;
    font-size: 12.5px;
    font-weight: 600;
    cursor: pointer;
  }
  .wbtn.primary {
    border-color: var(--yap-primary-line);
    background: var(--yap-primary);
    color: var(--yap-primary-fg);
  }
  .wbtn:hover {
    background: var(--yap-paper-s2);
  }
  .wbtn.primary:hover {
    background: var(--yap-primary-hover);
  }
  .wbtn:disabled {
    opacity: 0.6;
    cursor: default;
  }
  .wbtn:focus-visible {
    outline: 2px solid var(--yap-focus-ring);
    outline-offset: 1px;
  }
  .spin {
    flex: 0 0 auto;
    width: 12px;
    height: 12px;
    border: 1.5px solid color-mix(in srgb, var(--yap-code) 30%, transparent);
    border-top-color: var(--yap-code);
    border-radius: 50%;
    animation: work-spin 0.9s linear infinite;
  }
  @keyframes work-spin {
    to {
      transform: rotate(360deg);
    }
  }
  :global(:root[data-motion='reduced']) .spin {
    animation: none;
  }
  :global(:root[data-motion='reduced']) .chev {
    transition: none;
  }
</style>
