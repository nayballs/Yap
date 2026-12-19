<script>
  // The Yap bar (the `overlay` window; behaviour in desktop/src-tauri/src/bar.rs).
  // One fixed-size transparent window, bottom-centre on the monitor with the
  // cursor; everything is drawn inside it, to the measurements of Wispr
  // Flow's Flow Bar (references/wispr-flow/flowbar-spec.md, beside this repo):
  //   idle      a 40 × 8 pill outline, its bottom 14 px above the work area,
  //             in a 60 × 20 hit wrapper;
  //   hover     it opens into 🎤 Dictate, ◉ Meeting notes, 🔊 Read aloud (the
  //             selection in the app you're in; ■ while reading), ✂ Snip to
  //             Chat (snip.rs), the quick note's button when it's switched
  //             on (bar_quick_note) and a ^ menu, with a tooltip naming each
  //             button's shortcut;
  //   dictating the dictation overlay (waveform, live text, Transcribing…,
  //             the error) in the pill's place, with ✕ / ✓ while it records
  //             (as Settings says: off by default, when pointed at, or
  //             always; never while the push-to-talk key is held) and "Dictation
  //             cancelled · Undo" after a cancel; a question to the Voice
  //             Assistant gets its own variant (✦ "Ask Yap…", "Thinking…",
  //             "Speaking…" with ■) and its answer a card;
  //   meeting   a 69 × 30 recording pill at half opacity (5 bars, the stop
  //             circle) that shows its timer when hovered;
  //   pointer   for someone who has never dictated, a small first-use
  //             pointer above the pill ("Click a text box, then press F9"),
  //             then above the first dictation ("Talk, then press F9
  //             again"), once each (bar/pointer.rs); not a region, never
  //             with a card up;
  //   cards     26 px above the pill: Yap's notices while its window isn't
  //             focused, one at a time (notices/policy.rs picks it; the rest wait);
  //             the reading card (voice/read_aloud.rs) nearest the pill while Yap
  //             reads aloud, bar on or off, a notice above it (an answer's or a
  //             note's reading: only while the window it was read from is out
  //             of view, `reading.onBar`);
  //   snips     the snips waiting to go to Chat (snip/tray.rs, SnipTray.svelte:
  //             Shift held as you let go of a snip), above the reading card,
  //             bar on or off, each popping in as it lands.
  // The window is click-through except over what this page reports as
  // interactive (`data-region`: the pill's hover zone, cards, the menu):
  // Rust watches the cursor against those rects and makes the window
  // clickable only there, and tells us which one the pointer is on
  // (`yap-bar-pointer`) — the authority on hover, since a click-through
  // window gets no mouseleave. With the bar off this is just the dictation
  // overlay, shown only while dictating (as before the bar).
  import { listen } from '@tauri-apps/api/event';
  import { invoke } from '@tauri-apps/api/core';
  import { onMount, untrack } from 'svelte';
  import { fade, fly, scale } from 'svelte/transition';
  import { flip } from 'svelte/animate';
  import { cubicOut } from 'svelte/easing';
  // Motion: Reduced (Settings → General → Appearance) — the transitions
  // below take 0 ms; app.css stops the CSS ones.
  import { motionMs, setBarChoice } from '../core/appearance.js';
  import { formatHotkeySpec } from '../core/hotkeys.js';
  import { workingLine } from '../core/working.js';
  import { dictation, initDictation } from './dictation.svelte.js';
  import DictationCapsule from './DictationCapsule.svelte';
  import BarCard from './BarCard.svelte';
  import CallCard from './CallCard.svelte';
  import ReadingCard from './ReadingCard.svelte';
  import SnipTray from './SnipTray.svelte';
  import { reading, initReading } from './reading.svelte.js';

  initDictation();
  initReading();

  let bar = $state({
    enabled: true,
    shown: false,
    edge: 'bottom',
    // 'none' | 'borderless' | 'exclusive': over a fullscreen app the idle
    // pill hides (a card can still show over a borderless one).
    fullscreen: 'none',
    hotkey: '',
    meetingHotkey: null,
    readHotkey: null,
    snipHotkey: null,
    // The quick-note button (`bar_quick_note`, off by default) and its shortcut.
    quickNote: false,
    quickNoteHotkey: null,
    meeting: { recording: false },
    call: null,
    cards: [],
    // Ids of the cards waiting their turn.
    waiting: [],
    // 'app' (Yap's own theme) | 'light' | 'dark': Settings → Yap bar →
    // Colours. null until Rust's status arrives (the head script and the
    // saved config have put the right colours on meanwhile).
    theme: null,
    // The dictation capsule's ✕ / ✓: 'off' (the default) | 'hover' | 'always'.
    dictationButtons: 'off',
    // The first-use pointers still due (bar/pointer.rs): { idle, recording, hold } | null.
    firstUse: null,
    // Agents sent out not over yet (agents/): "1 agent working" while the bar is idle…
    agents: 0,
    // …and Code chats at work on the person's own words (agents/direct.rs): "Claude is working".
    chats: 0,
    // …and who works each ("Claude", "ChatGPT": agents/harness.rs `who`): "ChatGPT is working".
    who: [],
    // A phone connected with Remote Control on (its name, link/code.rs): a
    // small phone mark beside "1 agent working".
    phone: null,
    // One of Yap's own windows in front under "1 agent working" (bar/overlay.rs `yap_under_chip`): it steps aside.
    overYap: false,
    // Computer use driving the PC (computer/indicator.rs): its latest action's summary, or null.
    computer: null,
    // The screen being recorded (recording.rs): { since (unix ms), hotkey }, or null.
    recording: null,
    // The snips waiting to go to Chat (snip/tray.rs): [{ id, w, h }] in order.
    snips: [],
  });
  // The --bar-* colours (app.css): `data-bar-theme`, Match app resolved with
  // the theme of Yap's windows (lib/core/appearance.js, which also follows it as
  // it changes).
  $effect(() => {
    if (bar.theme) setBarChoice(bar.theme);
  });
  /** The region under the pointer, as Rust sees it ('pill' | 'menu' | 'card:…' | null). */
  let pointer = $state(null);
  /** The DOM's view while the window is clickable (Rust's `pointer` wins on leave). */
  let domHover = $state(false);
  let expanded = $state(false);
  let menuOpen = $state(false);
  /** The hovered button's tooltip: 'dictate' | 'notes' | 'read' | 'open' | 'stop' | null. */
  let tip = $state(null);
  let popping = $state(false);

  const busy = $derived(
    dictation.state === 'recording' ||
      dictation.state === 'processing' ||
      dictation.state === 'processing-slow' ||
      dictation.state === 'error' ||
      dictation.state === 'cancelled' ||
      // "Cleaned up · Use what I said" (pasting/as_said.rs), a few seconds.
      dictation.state === 'cleaned' ||
      // A question to the Voice Assistant, until its answer has been said.
      dictation.assistant !== 'idle'
  );
  const mode = $derived(
    busy
      ? 'dictation'
      : !bar.enabled
        ? 'off'
        : bar.meeting?.recording
          ? 'meeting'
          : bar.fullscreen !== 'none'
            ? 'cards-only'
            : 'idle'
  );
  const hovering = $derived(pointer === 'pill' || pointer === 'menu' || domHover);
  // One card at a time: Rust's notice policy (notices/policy.rs) picks which, and
  // the rest wait their turn (`bar.waiting`), so nothing stacks.
  const cards = $derived(bar.enabled ? bar.cards.slice(-1) : []);
  // The pill's place, measured: cards sit 26 px above the pill whatever it
  // shows (the stage's 8 px + the dock + 20 px), gliding when it grows.
  let dockH = $state(20);

  // Open on hover; close a moment after the pointer leaves, so moving
  // between the pill and its menu doesn't snap it shut.
  let collapseTimer = null;
  $effect(() => {
    const want = mode === 'idle' && (hovering || menuOpen);
    clearTimeout(collapseTimer);
    if (want) {
      expanded = true;
    } else if (untrack(() => expanded)) {
      collapseTimer = setTimeout(() => {
        expanded = false;
        tip = null;
      }, 260);
    }
  });
  // The menu closes once the pointer has left the bar for a moment.
  let menuTimer = null;
  $effect(() => {
    clearTimeout(menuTimer);
    if (menuOpen && pointer === null && !domHover) {
      menuTimer = setTimeout(() => (menuOpen = false), 600);
    }
  });
  $effect(() => {
    if (mode !== 'idle') menuOpen = false;
  });

  // ---- first-use pointers (bar/pointer.rs) ----
  // Each shows once: Rust says which are due, this tells it one showed
  // (counted, so it never comes back) and keeps it up for this time — the
  // idle one up to 45 s or until a dictation starts, the recording one for
  // the first dictation. A dictation over, neither again.
  const POINTER_MS = 45_000;
  let idleLatched = $state(false);
  let idleOver = $state(false);
  let recLatched = $state(false);
  let dictatedHere = $state(false);
  // The reading card is on the bar (an answer's or a note's reading stays off it
  // while its window is in view: voice/read_aloud.rs).
  const readingCard = $derived(reading.active && reading.onBar);
  let idleTimer = null;
  const pointerKey = $derived(keys(bar.hotkey) || 'your dictation shortcut');
  const pointerKind = $derived.by(() => {
    if (cards.length || readingCard || dictatedHere) return null;
    if (mode === 'idle' && bar.shown && !expanded && !idleOver && (idleLatched || bar.firstUse?.idle)) return 'idle';
    if (mode === 'dictation' && dictation.state === 'recording' && dictation.assistant === 'idle' && (recLatched || bar.firstUse?.recording)) {
      return 'recording';
    }
    return null;
  });
  const pointerText = $derived.by(() => {
    const hold = !!bar.firstUse?.hold;
    if (pointerKind === 'idle') return hold ? `Click a text box, then hold ${pointerKey} and talk` : `Click a text box, then press ${pointerKey}`;
    if (pointerKind === 'recording') return hold ? `Talk, then let go of ${pointerKey} to paste` : `Talk, then press ${pointerKey} again to paste`;
    return '';
  });
  $effect(() => {
    const kind = pointerKind;
    untrack(() => {
      if (kind === 'idle' && !idleLatched) {
        idleLatched = true;
        invoke('bar_pointer_shown', { kind: 'idle' }).catch(() => {});
        clearTimeout(idleTimer);
        idleTimer = setTimeout(() => (idleOver = true), POINTER_MS);
      } else if (kind === 'recording' && !recLatched) {
        recLatched = true;
        idleOver = true;
        invoke('bar_pointer_shown', { kind: 'recording' }).catch(() => {});
      }
    });
  });
  // A dictation recorded and over: no pointer again (Rust counts it too).
  let sawRecording = false;
  $effect(() => {
    const st = dictation.state;
    untrack(() => {
      if (st === 'recording') {
        sawRecording = true;
        idleOver = true;
      } else if (sawRecording && (st === 'idle' || st === 'processing')) {
        dictatedHere = true;
      }
    });
  });

  // ---- the meeting timer ----
  // Started from the recording's elapsed time once per recording (later
  // snapshots carry whole seconds, which would only make it stutter).
  let now = $state(Date.now());
  let meetingStart = $state(0);
  let timedNote = null;
  $effect(() => {
    const m = bar.meeting;
    if (!m?.recording) {
      timedNote = null;
    } else if (m.noteId !== timedNote) {
      timedNote = m.noteId;
      meetingStart = Date.now() - (m.elapsedSecs ?? 0) * 1000;
      now = Date.now();
    }
  });
  $effect(() => {
    if (mode !== 'meeting') return;
    now = Date.now();
    const t = setInterval(() => (now = Date.now()), 500);
    return () => clearInterval(t);
  });
  const elapsed = $derived.by(() => {
    const s = Math.max(0, Math.floor((now - meetingStart) / 1000));
    const h = Math.floor(s / 3600);
    const m = Math.floor((s % 3600) / 60);
    const ss = String(s % 60).padStart(2, '0');
    return h ? `${h}:${String(m).padStart(2, '0')}:${ss}` : `${m}:${ss}`;
  });

  // ---- tooltips ----
  const keys = (spec) => {
    const text = spec ? formatHotkeySpec(spec) : '';
    return text && text !== 'None' ? text : '';
  };
  const tips = $derived({
    dictate: { label: 'Dictate', keys: keys(bar.hotkey) },
    notes: { label: bar.call ?? 'New note', keys: keys(bar.meetingHotkey) },
    read: { label: reading.phase === 'reading' || reading.phase === 'paused' ? 'Stop reading' : 'Read aloud', keys: keys(bar.readHotkey) },
    snip: { label: 'Snip to Chat', keys: keys(bar.snipHotkey) },
    quicknote: { label: 'Quick note', keys: keys(bar.quickNoteHotkey) },
    open: { label: 'Open notes', keys: '' },
    stop: { label: 'Stop and summarise', keys: keys(bar.meetingHotkey) },
  });
  /** Where the tooltip points: the hovered button's centre, in the hover zone. */
  let tipX = $state(0);
  let tipTimer = null;
  function hoverTip(which, e) {
    clearTimeout(tipTimer);
    if (!which) {
      tip = null;
      return;
    }
    const btn = e?.currentTarget;
    const zone = btn?.closest?.('.hit');
    if (btn && zone) {
      const b = btn.getBoundingClientRect();
      tipX = b.left + b.width / 2 - zone.getBoundingClientRect().left;
    }
    tipTimer = setTimeout(() => (tip = which), tip ? 0 : 220);
  }

  // ---- actions ----
  // Every button goes through `bar_action`: Rust gives the focus back to the
  // app you're in first, then dictates, starts or stops meeting notes (as
  // the meeting shortcut does, calls/meeting_guard.rs; a stop ends the meeting in
  // meetings/end.rs, which writes the action plan), or opens the notepad.
  async function act(action) {
    tip = null;
    try {
      await invoke('bar_action', { action });
    } catch (e) {
      invoke('frontend_log', { msg: `bar: ${action} failed: ${e}` }).catch(() => {});
    }
  }
  const dictate = () => act('dictate');
  // "● Recording 0:12 ■" (recording.rs): its clock, ticking only while it shows.
  let clockNow = $state(Date.now());
  $effect(() => {
    if (!bar.recording) return;
    clockNow = Date.now();
    const t = setInterval(() => (clockNow = Date.now()), 500);
    return () => clearInterval(t);
  });
  const recordClock = $derived.by(() => {
    if (!bar.recording) return '';
    const secs = Math.max(0, Math.floor((clockNow - bar.recording.since) / 1000));
    return `${Math.floor(secs / 60)}:${String(secs % 60).padStart(2, '0')}`;
  });
  const stopRecording = () => act('record-stop');
  // "1 agent working" (Yap Code): Chat on the newest one's chat and its tab. "Claude is working": a Code chat
  // at work on the person's own words — the chat's own session, never called an agent (core/working.js).
  const openAgents = () => act('agents');
  // Shown beside the idle (or meeting) pill only, never over a dictation,
  // the reading card or a first-use pointer — nor over Yap's own window in
  // front (16 Nov 2026: a maximised main window's message box sits there,
  // and Chat says what's at work itself).
  const agentsLine = $derived(
    bar.enabled && bar.shown && bar.agents + bar.chats > 0 && (mode === 'idle' || mode === 'meeting') && !readingCard && !pointerText && !bar.overYap
      ? workingLine(bar.agents, bar.chats, bar.who)
      : ''
  );
  const meetingNotes = () => act('meeting');
  // 🔊: the selection in the app you're in (the bar never takes the focus,
  // so it's still selected there); ■ while Yap reads.
  const readingNow = $derived(reading.phase === 'reading' || reading.phase === 'paused');
  const readAloud = () => act(readingNow ? 'read-stop' : 'read-aloud');
  // ✂: Snip to Chat (snip.rs) — drag a box over any screen, into Chat.
  const snip = () => act('snip');
  // The quick note (notes/quick_note.rs), when its button is on: up, or away
  // while it's in front. The bar never takes the focus, so Send goes to the
  // app you're in.
  const quickNote = () => act('quick-note');
  const stopMeeting = () => act('stop-meeting');
  const openMeeting = () => act('open-note');
  function menuItem(action) {
    menuOpen = false;
    act(action);
  }
  // The menu's extras (bar/menu.rs), read as it opens: the microphones in
  // the order Yap tries them (the one in use first), Paste last transcript,
  // the language shortcuts' languages.
  let extras = $state(null);
  let micsOpen = $state(false);
  const micInUse = $derived(extras?.mics?.find((m) => m.inUse) ?? null);
  $effect(() => {
    if (!menuOpen) {
      micsOpen = false;
      return;
    }
    invoke('bar_menu')
      .then((x) => (extras = x))
      .catch(() => (extras = null));
  });
  function useMic(m) {
    menuOpen = false;
    if (m.inUse) return;
    invoke('bar_use_mic', { id: m.id }).catch((e) =>
      invoke('frontend_log', { msg: `bar: picking a microphone failed: ${e}` }).catch(() => {})
    );
  }
  function cardAction(card, action) {
    invoke('bar_card_action', { id: card.id, action }).catch((e) =>
      invoke('frontend_log', { msg: `bar: card ${card.id} ${action} failed: ${e}` }).catch(() => {})
    );
  }

  // ---- regions → Rust ----
  // Everything marked `data-region` takes the pointer; Rust makes the window
  // clickable only over these rects. Re-sent on every layout change.
  let lastSent = '';
  let raf = 0;
  function report() {
    raf = 0;
    const regions = [...document.querySelectorAll('[data-region]')]
      .map((el) => {
        const r = el.getBoundingClientRect();
        return { id: el.dataset.region, x: r.left, y: r.top, w: r.width, h: r.height };
      })
      .filter((r) => r.w > 0 && r.h > 0);
    afterAnimations();
    // Anything besides the idle pill (a card, a line, a pointer, the menu, the opened pill): the window stays
    // full size; with only the idle pill, Rust may make it small (bar.rs `wants_compact`), so another app that
    // masks windows by their rectangle loses only that strip.
    const busy = (document.querySelector('.stage > .cards')?.childElementCount ?? 0) > 0 || regions.some((r) => r.id !== 'pill' || r.w > 90 || r.h > 32);
    const json = JSON.stringify([regions, busy]);
    if (json === lastSent) return;
    lastSent = json;
    invoke('bar_regions', { regions, busy }).catch(() => {});
  }
  // Svelte's transitions and `animate:flip` run on the Web Animations API,
  // which fires no transitionend / animationend. A card growing as its
  // answer is written is flipped from its old size: read mid-animation, its
  // rect stayed the region, and its ✕ (now above it) took no clicks (29 Oct).
  // Once the short animations running now end, report again.
  let settling = false;
  function afterAnimations() {
    if (settling) return;
    const short = document.getAnimations().filter((a) => {
      const t = a.playState === 'running' ? a.effect?.getComputedTiming?.() : null;
      return t && Number.isFinite(t.endTime) && t.endTime - (Number(t.localTime) || 0) <= 2000;
    });
    if (!short.length) return;
    settling = true;
    Promise.allSettled(short.map((a) => a.finished)).then(() => {
      settling = false;
      scheduleReport();
    });
  }
  function scheduleReport() {
    if (!raf) raf = requestAnimationFrame(report);
  }
  // The pointer moved onto a transparent part while the window was
  // clickable: click-through again at once (not at Rust's next poll).
  let leftSent = false;
  function onStageMove(e) {
    if (e.target.closest?.('[data-region]')) {
      leftSent = false;
      return;
    }
    domHover = false;
    if (!leftSent) {
      leftSent = true;
      invoke('bar_pointer_left').catch(() => {});
    }
  }

  onMount(() => {
    const uns = [];
    invoke('bar_status')
      .then((s) => {
        Object.assign(bar, s);
        if (s?.assistant) dictation.assistant = s.assistant;
      })
      .catch(() => {});
    listen('yap-bar', (e) => Object.assign(bar, e.payload)).then((u) => uns.push(u));
    listen('yap-bar-pointer', (e) => {
      pointer = e.payload?.region ?? null;
      if (pointer === null) {
        // Click-through again: no mouseleave will come, so drop DOM hover.
        domHover = false;
        hoverTip(null);
      }
      leftSent = false;
    }).then((u) => uns.push(u));
    listen('yap-bar-moved', () => {
      popping = false;
      requestAnimationFrame(() => (popping = true));
      setTimeout(() => (popping = false), 260);
    }).then((u) => uns.push(u));
    const mo = new MutationObserver(scheduleReport);
    mo.observe(document.body, { subtree: true, childList: true, attributes: true });
    // A card that changes size with no change to the page's elements (a
    // picture shown in it, maths' fonts arriving): its rect again.
    const ro = new ResizeObserver(scheduleReport);
    const cardsEl = document.querySelector('.stage > .cards');
    if (cardsEl) ro.observe(cardsEl);
    document.addEventListener('transitionend', scheduleReport);
    document.addEventListener('animationend', scheduleReport);
    window.addEventListener('resize', scheduleReport);
    scheduleReport();
    return () => {
      uns.forEach((u) => u && u());
      mo.disconnect();
      ro.disconnect();
      document.removeEventListener('transitionend', scheduleReport);
      document.removeEventListener('animationend', scheduleReport);
      window.removeEventListener('resize', scheduleReport);
    };
  });
</script>


<div class="stage" class:top={bar.edge === 'top'} class:pop={popping} onpointermove={onStageMove} role="presentation">
  <div class="cards" style={`${bar.edge === 'top' ? 'top' : 'bottom'}:${8 + Math.max(dockH, 20) + 20}px`}>
    {#if bar.computer}
      <!-- Computer use driving the PC (computer/indicator.rs): never clickable (the model's pointer would hit it);
           Esc, or the person's own mouse or keys, stop it (computer/watch.rs). -->
      <div class="computerline" data-testid="bar-computer" role="status" aria-live="polite" transition:fade={{ duration: motionMs(140) }}>
        <span class="cdot" aria-hidden="true"></span><strong>Yap is using your PC</strong><span class="cdoing">{bar.computer}</span><span class="cesc">Esc to stop</span>
      </div>
    {/if}
    {#if bar.recording}
      <!-- The screen being recorded (recording.rs): its clock, the shortcut that stops it, ■. -->
      <div class="computerline recordline" data-region="recording" data-testid="bar-recording" role="status" transition:fade={{ duration: motionMs(140) }}>
        <span class="cdot" aria-hidden="true"></span><strong>Recording</strong><span class="rclock" data-testid="bar-recording-clock">{recordClock}</span>
        {#if bar.recording.voice}
          <!-- What's said is transcribed too (recording/voice.rs). -->
          <span class="rmic" title="What you say is transcribed with it" data-testid="bar-recording-voice"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="9" y="3" width="6" height="11" rx="3" /><path d="M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21" /></svg></span>
        {/if}
        {#if keys(bar.recording.hotkey)}<span class="cesc">{keys(bar.recording.hotkey)} to stop</span>{/if}
        <button type="button" class="rstop" aria-label="Stop recording" title="Stop recording" data-testid="bar-record-stop" onclick={stopRecording}><span aria-hidden="true"></span></button>
      </div>
    {/if}
    {#if agentsLine}
      <!-- Agents at work (agents/): a quiet line nearest the pill; a click opens Chat on the newest. -->
      <button
        type="button"
        class="agentsline"
        data-region="agents"
        data-testid="bar-agents"
        aria-label={`${agentsLine}: open in Chat${bar.phone ? `. ${bar.phone} is connected` : ''}`}
        onclick={openAgents}
        transition:fade={{ duration: motionMs(140) }}
      ><span class="jdot" aria-hidden="true"></span>{agentsLine}{#if bar.phone}<span class="phonemark" title={`${bar.phone} is connected`} data-testid="bar-phone" aria-hidden="true"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="7" y="2.5" width="10" height="19" rx="2.2" /><path d="M11 18h2" /></svg></span>{/if}</button>
    {/if}
    {#if pointerText}
      <!-- First-use pointer (bar/pointer.rs): words only, click-through. -->
      <div class="pointer" data-testid="bar-pointer" data-kind={pointerKind} role="note" transition:fade={{ duration: motionMs(160) }}>
        {pointerText}
      </div>
    {/if}
    {#if readingCard}
      <!-- Reading aloud: nearest the pill, a notice above it. -->
      <div class="cardwrap" in:fade={{ duration: motionMs(120) }} out:fade={{ duration: motionMs(120) }}>
        <ReadingCard />
        <span class="strip" data-region="reading" aria-hidden="true"></span>
      </div>
    {/if}
    {#if bar.snips?.length}
      <!-- The snips waiting to go to Chat (snip/tray.rs): it rises from the pill as the first one lands. -->
      <div class="cardwrap" in:fly={{ y: 14, duration: motionMs(240), easing: cubicOut }} out:fade={{ duration: motionMs(140) }}>
        <SnipTray shots={bar.snips} hotkey={keys(bar.snipHotkey)} />
        <span class="strip" data-region="snips" aria-hidden="true"></span>
      </div>
    {/if}
    {#each cards as card (card.id)}
      <div
        class="cardwrap"
        animate:flip={{ duration: motionMs(160), easing: cubicOut }}
        in:fade={{ duration: motionMs(120) }}
        out:fade={{ duration: motionMs(120) }}
      >
        {#if card.style === 'call'}
          <CallCard
            {card}
            hovered={pointer === `card:${card.id}`}
            paused={pointer === `card:${card.id}` || !bar.shown}
            onaction={(a) => cardAction(card, a)}
          />
        {:else}
          <BarCard {card} paused={pointer === `card:${card.id}` || !bar.shown} onaction={(a) => cardAction(card, a)} />
        {/if}
        <!-- Wispr's 4 px hit strip on the pill's side of every card. -->
        <span class="strip" data-region={`card:${card.id}`} aria-hidden="true"></span>
      </div>
    {/each}
  </div>

  <div class="dock" bind:clientHeight={dockH}>
    {#if mode === 'dictation'}
      <div class="hit quiet" in:scale={{ start: 0.7, duration: motionMs(220), easing: cubicOut }} out:fade={{ duration: motionMs(120) }}>
        <DictationCapsule buttons={bar.dictationButtons} hovered={pointer === 'dictation'} />
      </div>
    {:else if mode === 'meeting'}
      <div
        class="hit"
        data-region="pill"
        role="presentation"
        onpointerenter={() => (domHover = true)}
        onpointerleave={() => (domHover = false)}
      >
        <div class="slot" in:scale={{ start: 0.7, duration: motionMs(220), easing: cubicOut }} out:fade={{ duration: motionMs(120) }}>
          <div class="meeting" class:hot={hovering} aria-label="Recording meeting notes">
            <button
              class="mbody"
              aria-label="Open the meeting notes"
              onclick={openMeeting}
              onpointerenter={(e) => hoverTip('open', e)}
              onpointerleave={() => hoverTip(null)}
            >
              <span class="bars" aria-hidden="true"><i></i><i></i><i></i><i></i><i></i></span>
              <span class="time">{elapsed}</span>
            </button>
            <button
              class="mstop"
              aria-label="Stop and summarise"
              onclick={stopMeeting}
              onpointerenter={(e) => hoverTip('stop', e)}
              onpointerleave={() => hoverTip(null)}
            >
              <span class="square" aria-hidden="true"></span>
            </button>
          </div>
        </div>
        {#if tip && !menuOpen}
          <span class="tip" style={`left:${tipX}px`} role="tooltip" transition:fade={{ duration: motionMs(110) }}>
            {tips[tip].label}{#if tips[tip].keys}<b>{tips[tip].keys}</b>{/if}
          </span>
        {/if}
      </div>
    {:else if mode === 'idle'}
      <div
        class="hit"
        data-region="pill"
        role="presentation"
        onpointerenter={() => (domHover = true)}
        onpointerleave={() => (domHover = false)}
      >
        <div class="pill" class:open={expanded} class:wide={bar.quickNote} aria-label="Yap bar">
          <button
            class="btn mic"
            aria-label="Dictate"
            tabindex={expanded ? 0 : -1}
            onclick={dictate}
            onpointerenter={(e) => hoverTip('dictate', e)}
            onpointerleave={() => hoverTip(null)}
          >
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="9" y="3" width="6" height="11" rx="3" /><path d="M5.5 11a6.5 6.5 0 0 0 13 0" /><path d="M12 17.5V21" /></svg>
          </button>
          <span class="sep" aria-hidden="true"></span>
          <button
            class="btn notes"
            aria-label={bar.call ?? 'Meeting notes'}
            tabindex={expanded ? 0 : -1}
            onclick={meetingNotes}
            onpointerenter={(e) => hoverTip('notes', e)}
            onpointerleave={() => hoverTip(null)}
          >
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><circle cx="12" cy="12" r="7.5" /><circle cx="12" cy="12" r="3.4" fill="currentColor" stroke="none" /></svg>
            {#if bar.call}<span class="live" aria-hidden="true"></span>{/if}
          </button>
          <button
            class="btn read"
            class:on={readingNow}
            aria-label={readingNow ? 'Stop reading' : 'Read aloud'}
            tabindex={expanded ? 0 : -1}
            onclick={readAloud}
            onpointerenter={(e) => hoverTip('read', e)}
            onpointerleave={() => hoverTip(null)}
          >
            {#if readingNow}
              <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><rect x="6.5" y="6.5" width="11" height="11" rx="2.2" /></svg>
            {:else}
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 9.5v5h3.5L12 18.5v-13L7.5 9.5z" /><path d="M15.5 9a4 4 0 0 1 0 6" /><path d="M18.5 6.5a7.5 7.5 0 0 1 0 11" /></svg>
            {/if}
          </button>
          <button
            class="btn snip"
            aria-label="Snip to Chat"
            tabindex={expanded ? 0 : -1}
            onclick={snip}
            onpointerenter={(e) => hoverTip('snip', e)}
            onpointerleave={() => hoverTip(null)}
          >
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="6" cy="6" r="3" /><circle cx="6" cy="18" r="3" /><path d="M20 4 8.1 15.9" /><path d="M14.5 14.5 20 20" /><path d="M8.1 8.1 12 12" /></svg>
          </button>
          {#if bar.quickNote}
            <button
              class="btn qnote"
              aria-label="Quick note"
              tabindex={expanded ? 0 : -1}
              onclick={quickNote}
              onpointerenter={(e) => hoverTip('quicknote', e)}
              onpointerleave={() => hoverTip(null)}
            >
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M14 3.5H7a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8.5z" /><path d="M14 3.5v5h5" /><path d="M9 13h6M9 16.5h4" /></svg>
            </button>
          {/if}
          <button
            class="btn more"
            class:on={menuOpen}
            aria-label="More"
            aria-haspopup="menu"
            aria-expanded={menuOpen}
            tabindex={expanded ? 0 : -1}
            onclick={() => {
              tip = null;
              menuOpen = !menuOpen;
            }}
          >
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M7 14.5l5-5 5 5" /></svg>
          </button>
        </div>
        {#if tip && !menuOpen}
          <span class="tip" style={`left:${tipX}px`} role="tooltip" transition:fade={{ duration: motionMs(110) }}>
            {tips[tip].label}{#if tips[tip].keys}<b>{tips[tip].keys}</b>{/if}
          </span>
        {/if}
        {#if menuOpen}
          <div class="menu" data-region="menu" role="menu" transition:fade={{ duration: motionMs(120) }}>
            <button role="menuitem" onclick={() => menuItem('open')}>Open Yap</button>
            <button role="menuitem" onclick={() => menuItem('new-note')}>New meeting note</button>
            {#if extras?.pasteLast}
              <button role="menuitem" onclick={() => menuItem('paste-last')}>Paste last transcript</button>
            {/if}
            <button role="menuitem" onclick={() => menuItem('settings')}>Settings</button>
            {#if micInUse || extras?.languages?.length}
              <span class="rule" aria-hidden="true"></span>
            {/if}
            {#if micInUse}
              <button
                role="menuitem"
                class="mic-in-use"
                aria-haspopup="true"
                aria-expanded={micsOpen}
                title="The microphone Yap dictates with"
                onclick={() => (micsOpen = !micsOpen)}
              >
                <span class="mname">Microphone: {micInUse.name}</span>
                {#if extras.mics.length > 1}
                  <svg class="chev" class:up={micsOpen} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M6 9l6 6 6-6" /></svg>
                {/if}
              </button>
              {#if micsOpen && extras.mics.length > 1}
                <div class="mics" role="group" aria-label="Microphones">
                  {#each extras.mics as m (m.id)}
                    <button role="menuitemradio" aria-checked={m.inUse} class="mic-row" onclick={() => useMic(m)}>
                      <span class="tick" aria-hidden="true">{m.inUse ? '✓' : ''}</span>
                      <span class="mname">{m.name}</span>
                    </button>
                  {/each}
                </div>
              {/if}
            {/if}
            {#each extras?.languages ?? [] as l (l.id)}
              <button role="menuitem" onclick={() => menuItem(`dictate-in:${l.id}`)}>Dictate in {l.name}</button>
            {/each}
            <span class="rule" aria-hidden="true"></span>
            <button role="menuitem" onclick={() => menuItem('hide')}>Hide the bar for 1 hour</button>
            <button role="menuitem" onclick={() => menuItem('off')}>Turn off the bar</button>
          </div>
        {/if}
      </div>
    {/if}
  </div>
</div>

<style>
  /* The window is transparent and click-through; only what's drawn here
     shows. Sizes, colours and timings follow Wispr's measured Flow Bar
     (flowbar-spec.md). No shadow on the pills, and the cards' is 1–2 px, so
     nothing reaches a transparent WebView2 window's edge (a grey box) and
     there's no backdrop-filter for the same reason. */
  .stage {
    position: fixed;
    inset: 0;
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    align-items: center;
    /* The hit wrapper's bottom 8 px up + its 6 px padding: every pill sits
       14 px above the work area, as Wispr's does. */
    padding: 0 0 8px;
    box-sizing: border-box;
    font-family: inherit;
    user-select: none;
  }
  .stage.top {
    justify-content: flex-start;
    padding: 8px 0 0;
  }
  /* Cards, anchored 26 px above the pill's top (positioned by the script
     from the dock's height); the first nearest the pill. */
  .cards {
    position: absolute;
    left: 0;
    right: 0;
    display: flex;
    flex-direction: column-reverse;
    align-items: center;
    gap: 12px;
    transition:
      bottom 0.16s cubic-bezier(0.05, 0.6, 0.4, 0.95),
      top 0.16s cubic-bezier(0.05, 0.6, 0.4, 0.95);
  }
  .stage.top .cards {
    flex-direction: column;
  }
  /* The first-use pointer: the tooltip's ink, a little larger, an arrow to
     the pill. No shadow, no backdrop-filter (a transparent window). */
  .pointer {
    position: relative;
    margin-bottom: -10px;
    padding: 8px 14px;
    border-radius: 10px;
    background: var(--bar-tooltip);
    color: var(--bar-tooltip-text);
    font-size: 13px;
    font-weight: 600;
    line-height: 18px;
    white-space: nowrap;
    pointer-events: none;
  }
  .pointer::after {
    content: '';
    position: absolute;
    left: 50%;
    top: 100%;
    margin-left: -6px;
    border: 6px solid transparent;
    border-top-color: var(--bar-tooltip);
  }
  .stage.top .pointer {
    margin: 0 0 0 0;
    margin-top: -10px;
  }
  .stage.top .pointer::after {
    top: auto;
    bottom: 100%;
    border-top-color: transparent;
    border-bottom-color: var(--bar-tooltip);
  }
  /* "1 agent working": a small chip of the bar's own surface (no shadow: a
     transparent window), nearest the pill. */
  .computerline {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    max-width: 480px;
    height: 26px;
    margin-bottom: -6px;
    padding: 0 12px 0 10px;
    border: 1px solid var(--bar-border);
    border-radius: 13px;
    background: var(--bar-surface);
    color: var(--bar-text);
    font-size: 12px;
    white-space: nowrap;
  }
  .stage.top .computerline {
    margin-bottom: 0;
    margin-top: -6px;
  }
  .computerline strong {
    font-weight: 650;
  }
  .cdoing {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--bar-text-soft);
  }
  .cesc {
    flex: 0 0 auto;
    padding: 1px 6px;
    border: 1px solid var(--bar-border);
    border-radius: 6px;
    color: var(--bar-text-soft);
    font-size: 11px;
  }
  .cdot {
    flex: 0 0 auto;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--bar-recording);
  }
  .recordline {
    padding-right: 4px;
  }
  .rclock {
    font-variant-numeric: tabular-nums;
    color: var(--bar-text-soft);
  }
  .rmic {
    display: inline-grid;
    place-items: center;
    color: var(--bar-text-soft);
  }
  .rmic svg {
    width: 13px;
    height: 13px;
  }
  .rstop {
    display: inline-grid;
    place-items: center;
    flex: 0 0 auto;
    width: 20px;
    height: 20px;
    padding: 0;
    border: 0;
    border-radius: 10px;
    background: transparent;
    cursor: pointer;
  }
  .rstop:hover {
    background: var(--bar-hover);
  }
  .rstop span {
    width: 9px;
    height: 9px;
    border-radius: 2px;
    background: var(--bar-recording);
  }
  .agentsline {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    height: 24px;
    margin-bottom: -6px;
    padding: 0 11px 0 9px;
    border: 1px solid var(--bar-border);
    border-radius: 12px;
    background: var(--bar-surface);
    color: var(--bar-text-soft);
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    white-space: nowrap;
    cursor: pointer;
  }
  .agentsline:hover {
    background: var(--bar-surface-hover);
    color: var(--bar-text);
  }
  .stage.top .agentsline {
    margin-bottom: 0;
    margin-top: -6px;
  }
  /* A phone with Remote Control is connected (link/code.rs). */
  .phonemark {
    display: inline-flex;
    width: 13px;
    height: 13px;
    margin-left: -1px;
    color: var(--bar-text-soft);
  }
  .phonemark svg {
    width: 100%;
    height: 100%;
  }
  .jdot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--bar-accent);
  }
  @media (prefers-reduced-motion: no-preference) {
    .jdot {
      animation: jpulse 1.4s ease-in-out infinite;
    }
  }
  :global(:root[data-motion='reduced']) .jdot {
    animation: none;
  }
  @keyframes jpulse {
    50% {
      opacity: 0.35;
    }
  }
  .cardwrap {
    position: relative;
  }
  /* Wispr's 4 px hit strip, on the pill's side of each card, so the
     pointer can travel from the pill up onto a card. */
  .strip {
    position: absolute;
    left: 1px;
    right: 1px;
    bottom: -3px;
    height: 4px;
    background: rgba(0, 0, 0, 0.004);
  }
  .stage.top .strip {
    bottom: auto;
    top: -3px;
  }
  .stage.pop .dock,
  .stage.pop .cards {
    animation: pop 240ms cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  @keyframes pop {
    from {
      opacity: 0.35;
      transform: translateY(6px) scale(0.94);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }

  /* The pill's place. Its states share one grid cell, so one can fade out
     while the next scales in, centred, without moving anything else. */
  .dock {
    display: grid;
    place-items: end center;
  }
  .stage.top .dock {
    place-items: start center;
  }
  .dock > :global(*) {
    grid-area: 1 / 1;
  }
  .slot {
    display: flex;
  }
  /* The hit wrapper (reported as region "pill"): Wispr's 6 × 10 px of
     nearly invisible padding round the pill, 60 × 20 when idle, so hovering
     just outside the pill still counts; it grows with what it holds. */
  .hit {
    position: relative;
    display: flex;
    align-items: flex-end;
    justify-content: center;
    padding: 6px 10px;
    background: rgba(0, 0, 0, 0.004);
  }
  .stage.top .hit {
    align-items: flex-start;
  }
  .hit.quiet {
    background: none;
  }

  /* ---- the idle pill (40 × 8) → the open pill (one capsule morphing) ---- */
  .pill {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 40px;
    height: 8px;
    padding: 0;
    box-sizing: border-box;
    overflow: hidden;
    border-radius: 6px;
    background: var(--bar-pill);
    border: 1px solid var(--bar-pill-border);
    transition: all 0.1s cubic-bezier(0.05, 0.6, 0.4, 0.95);
  }
  /* (The open pill isn't measured yet: Yap's own until it is — 128 px for
     Wispr's two buttons and its menu, 34 more for 🔊, 34 for ✂.) */
  .pill.open {
    width: 196px;
    height: 38px;
    padding: 0 4px;
    border-radius: 19px;
    background: var(--bar-surface);
    border-color: var(--bar-border);
    transition: all 0.16s cubic-bezier(0.05, 0.6, 0.4, 0.95);
  }
  /* The quick-note button switched on (bar_quick_note): 34 more. */
  .pill.open.wide {
    width: 230px;
  }
  .btn {
    position: relative;
    display: inline-flex;
    flex: 0 0 auto;
    align-items: center;
    justify-content: center;
    width: 0;
    height: 30px;
    padding: 0;
    border: none;
    border-radius: 999px;
    background: none;
    color: var(--bar-text);
    opacity: 0;
    cursor: pointer;
    pointer-events: none;
    transition:
      width 0.16s cubic-bezier(0.05, 0.6, 0.4, 0.95),
      opacity 0.1s ease,
      background 0.15s ease;
  }
  .pill.open .btn {
    width: 34px;
    opacity: 1;
    pointer-events: auto;
    transition:
      width 0.16s cubic-bezier(0.05, 0.6, 0.4, 0.95),
      opacity 0.14s ease 0.06s,
      background 0.15s ease;
  }
  .pill.open .btn.more {
    width: 26px;
  }
  .btn svg {
    width: 17px;
    height: 17px;
    flex: 0 0 auto;
  }
  .btn.more svg {
    width: 15px;
    height: 15px;
    transition: transform 200ms ease;
  }
  .btn.more.on svg {
    transform: rotate(180deg);
  }
  .btn:hover,
  .btn.on {
    background: var(--bar-active);
  }
  .sep {
    flex: 0 0 auto;
    width: 0;
    height: 16px;
    margin: 0;
    background: var(--bar-sep);
    opacity: 0;
    transition: opacity 0.14s ease;
  }
  .pill.open .sep {
    width: 1px;
    margin: 0 4px;
    opacity: 1;
  }
  /* A live call ◉ would record: a small green light on it. */
  .live {
    position: absolute;
    top: 5px;
    right: 6px;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--bar-now);
    box-shadow: 0 0 0 1.5px var(--bar-surface);
  }

  /* ---- tooltip: "Dictate F9", "New note Win + Alt + M" (Wispr's ink
     tooltip: radius 8, 12 / 600 / 20) ---- */
  .tip {
    position: absolute;
    bottom: calc(100% + 2px);
    transform: translateX(-50%);
    display: inline-flex;
    gap: 5px;
    padding: 6px 12px;
    border-radius: 8px;
    background: var(--bar-tooltip);
    color: var(--bar-tooltip-text);
    font-size: 12px;
    font-weight: 600;
    line-height: 20px;
    white-space: nowrap;
    pointer-events: none;
  }
  .tip b {
    font-weight: 600;
    color: var(--bar-tooltip-key);
  }
  .stage.top .tip {
    bottom: auto;
    top: calc(100% + 2px);
  }

  /* ---- the ^ menu ---- */
  .menu {
    position: absolute;
    bottom: calc(100% + 4px);
    left: 50%;
    transform: translateX(-50%);
    display: flex;
    flex-direction: column;
    min-width: 214px;
    max-width: 300px;
    /* The window is 560 tall: a long list of microphones scrolls. */
    max-height: 440px;
    overflow-y: auto;
    padding: 6px;
    border-radius: 12px;
    background: var(--bar-surface);
    border: 1px solid var(--bar-border);
    box-shadow: var(--bar-shadow);
  }
  .stage.top .menu {
    bottom: auto;
    top: calc(100% + 4px);
  }
  .menu button {
    padding: 8px 12px;
    border: none;
    border-radius: 8px;
    background: none;
    color: var(--bar-text-soft);
    font: inherit;
    font-size: 14px;
    font-weight: 500;
    text-align: left;
    cursor: pointer;
  }
  .menu button:hover {
    background: var(--bar-hover);
    color: var(--bar-text);
  }
  .rule {
    flex: 0 0 auto;
    height: 1px;
    margin: 5px 8px;
    background: var(--bar-border);
  }
  /* The microphone in use, opening the list of the others. */
  .menu .mic-in-use,
  .menu .mic-row {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .mname {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .chev {
    flex: 0 0 auto;
    width: 14px;
    height: 14px;
    transition: transform 160ms ease;
  }
  .chev.up {
    transform: rotate(180deg);
  }
  .mics {
    display: flex;
    flex-direction: column;
  }
  .menu .mic-row {
    padding: 6px 12px 6px 14px;
    font-size: 13px;
  }
  .tick {
    flex: 0 0 auto;
    width: 14px;
    color: var(--bar-text);
  }

  /* ---- the meeting recording pill: 69 × 30, black, a 2 px ring in Yap's
     recording red (Wispr: emerald), half opacity until hovered, when it
     comes up and shows its timer ---- */
  .meeting {
    display: flex;
    align-items: center;
    gap: 12px;
    height: 30px;
    padding: 0 5px;
    box-sizing: border-box;
    border-radius: 22.5px;
    background: var(--bar-surface);
    border: 2px solid var(--bar-recording);
    opacity: 0.5;
    transition:
      opacity 0.16s cubic-bezier(0.05, 0.6, 0.4, 0.95),
      border-color 0.13s ease;
  }
  .meeting.hot {
    opacity: 1;
  }
  .mbody,
  .mstop {
    position: relative;
    display: inline-flex;
    align-items: center;
    padding: 0;
    border: none;
    background: none;
    color: var(--bar-text);
    font: inherit;
    cursor: pointer;
  }
  .mbody {
    height: 26px;
    gap: 0;
  }
  /* 5 white bars, 2 × 18, gap 2, Wispr's staggered timing. */
  .bars {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    height: 18px;
    padding: 0 1.5px 0 4.5px;
  }
  .bars i {
    width: 2px;
    height: 18px;
    border-radius: 0.5px;
    background: var(--bar-wave); /* Yap amber, as the dictation capsule's */
    transform-origin: center;
    animation: eq 1s ease-in-out infinite;
  }
  .bars i:nth-child(2) {
    animation-delay: 0.1s;
  }
  .bars i:nth-child(3) {
    animation-delay: 0.2s;
  }
  .bars i:nth-child(4) {
    animation-delay: -0.2s;
  }
  .bars i:nth-child(5) {
    animation-delay: -0.1s;
  }
  /* The timer: folded away at rest (69 px has no room), out on hover. */
  .time {
    max-width: 0;
    overflow: hidden;
    opacity: 0;
    font-size: 12.5px;
    font-weight: 650;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    color: var(--bar-text);
    transition:
      max-width 0.16s cubic-bezier(0.05, 0.6, 0.4, 0.95),
      margin 0.16s cubic-bezier(0.05, 0.6, 0.4, 0.95),
      opacity 0.12s ease;
  }
  .meeting.hot .time {
    max-width: 52px;
    margin-left: 10px;
    opacity: 1;
  }
  /* The stop: a 19 px circle holding an 8 × 8 rounded square. */
  .mstop {
    justify-content: center;
    width: 19px;
    height: 19px;
    border-radius: 50%;
    background: var(--bar-stop);
    transition: background 0.15s ease;
  }
  .mstop:hover {
    background: var(--bar-stop-hover);
  }
  .square {
    width: 8px;
    height: 8px;
    border-radius: 2px;
    background: var(--bar-text);
  }
  @keyframes eq {
    0%,
    100% {
      transform: scaleY(0.3);
    }
    50% {
      transform: scaleY(1);
    }
  }
</style>
