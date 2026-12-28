<script>
  // The main window "control panel" — ported from OpenWhispr's ControlPanel.tsx
  // + ControlPanelSidebar.tsx. Yap's main window is no longer a settings dialog:
  // a slim sidebar routes between surfaces (Home = the dictation feed, Chat,
  // Notes, Meetings, Upload, Dictionary…), and Settings opens as a modal
  // overlay via the cogwheel — exactly OpenWhispr's structure.
  //
  // <Settings> stays ALWAYS MOUNTED (hidden when the modal is closed): its
  // window-level listeners (in-window hotkey fallback — the WebView2-focus
  // gotcha), auto-save effect, and attention badge must run for the lifetime
  // of the window, not only while the modal is open.
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { onMount } from 'svelte';
  import yapIcon from '../../assets/yap-logo.svg';
  import ToastHost from '../ui/ToastHost.svelte';
  import { toast } from '../ui/toast.svelte.js';
  import { fillHotkey } from '../core/hotkeys.js';
  import Settings from '../settings/Settings.svelte';
  import { attention } from '../stores/attention.svelte.js';
  import { account, displayName, initAccount, initials } from '../stores/account.svelte.js';
  import { initUpdates } from '../stores/updates.svelte.js';
  import { initMeetingDetect, noteRequest } from '../stores/meetingDetect.svelte.js';
  import { initMeetingSummary, askStartedByMistake } from '../stores/meetingSummary.svelte.js';
  import { initMeetingGuard } from '../notices/meetingGuard.js';
  import { initCalendar, closeConnectDialog } from '../stores/calendar.svelte.js';
  import { initWordSuggestions } from '../notices/wordSuggestions.js';
  import { initSnippetSuggestions } from '../notices/snippetSuggestions.js';
  import { initMilestones } from '../notices/milestones.js';
  import { initLanguageNudge } from '../notices/languageNudge.js';
  import { initAlerts } from '../notices/alerts.js';
  import { initMicOffers } from '../notices/micOffer.js';
  import { initMicTips } from '../notices/micTips.js';
  import { initCompanyFolders } from '../notices/companyFolders.js';
  import { initChatsArchived } from '../notices/chatsArchived.js';
  import { initUpload } from '../stores/upload.svelte.js';
  import { transcriptImport, initTranscriptImport } from '../stores/transcriptImport.svelte.js';
  import { initMemory } from '../stores/memory.svelte.js';
  import { initSkills } from '../stores/skills.svelte.js';
  import { initCleanupOffer } from '../notices/cleanupOffer.js';
  import { initFeatureTips } from '../notices/featureTips.js';
  import { openConnectDialog } from '../stores/calendar.svelte.js';
  import ConnectCalendarDialog from '../components/ConnectCalendarDialog.svelte';
  import HomeView from './home/HomeView.svelte';
  import { chatRequest } from '../stores/chatRequest.svelte.js';
  import { chatBrowser } from '../stores/chatBrowser.svelte.js';
  import { chatSummary } from '../stores/chatSummary.svelte.js';
  import { chatThreads } from '../stores/chatThreads.svelte.js';
  import { chatOutputs } from '../stores/chatOutputs.svelte.js';
  import { menuOrDialogOpen } from '../ui/contextMenu.svelte.js';
  import { noteAccountPicture } from '../core/connections.js';
  import { prefetchHome } from './home/homeData.js';
  // Yap Code's agents: followed from the start, so a bar card's Open (`yap-agent-open`)
  // finds Chat ready for it.
  import { initAgents } from '../stores/agents.svelte.js';
  // Chat's status dots (core/chatStatus.js): followed from the start, so the
  // rail's Chat says when something needs you, or works while you're elsewhere.
  import { chatStatus, initChatStatus } from '../stores/chatStatus.svelte.js';
  import { any } from '../core/chatStatus.js';
  import StatusDot from './chat/StatusDot.svelte';
  // The sidebar as a rail (core/navRail.js): its ☰ and Ctrl+\, remembered;
  // Chat narrows it for a panel's room (chatRoom.js).
  import { RAIL_WIDE, RAIL_NARROW, RAIL_SHORTCUT, isRailKey } from '../core/navRail.js';
  import { navRail, railIsNarrow, toggleRail, glided } from '../stores/navRail.svelte.js';
  import { watchViewFit } from '../core/viewFit.js';
  import { patchNotes, openPatchNotes } from '../stores/patchNotes.svelte.js';

  // Home is in this window's chunk; every other view is a chunk of its own,
  // loaded the first time it shows and fetched once the window is idle
  // (onMount below), so switching to one never waits (frontend.md, "One
  // chunk per window"). One arrow per view, as in App.svelte: each import()
  // gets its own preload list.
  const VIEWS = {
    insights: () => import('./insights/InsightsView.svelte'),
    chat: () => import('./chat/ChatView.svelte'),
    notes: () => import('./notes/NotesView.svelte'),
    meetings: () => import('./MeetingsView.svelte'),
    tasks: () => import('./TasksView.svelte'),
    upload: () => import('./UploadView.svelte'),
    dictionary: () => import('./dictionary/DictionaryView.svelte'),
    integrations: () => import('./integrations/IntegrationsView.svelte'),
  };

  // Home's data first, before the ~60 calls the rest of the window makes as
  // it starts (homeData.js; App.svelte has usually asked already, while
  // this view's code loaded: then this does nothing).
  prefetchHome().catch(() => {});

  let activeView = $state('home');
  // **The rail's Chat** (core/chatStatus.js): amber while anything waits on
  // you, wherever you are; a soft pulse while a chat works and another view
  // shows. Nothing for "new": that's the list's to say.
  const chatDot = $derived(
    any(chatStatus.byId, 'needs')
      ? { state: 'needs', why: '' }
      : activeView !== 'chat' && any(chatStatus.byId, 'working')
        ? { state: 'working', why: '' }
        : null
  );
  const chatDotWords = $derived(chatDot?.state === 'needs' ? 'Needs you' : chatDot ? 'Working' : '');
  // A part of Insights to bring into view when it opens ('ai-usage': Chat's
  // context ring's "See all").
  let insightsFocus = $state(null);

  // Sidebar account button: who's signed in (auth.rs via account.svelte.js).
  initAccount();
  // Update state + the "Yap X is ready" toast (updates.rs via
  // updates.svelte.js). This window owns the ToastHost, so it starts it.
  initUpdates();
  let acctUser = $derived(account.status?.signedIn ? account.status.user : null);
  // The rail narrow now (the person's, or Chat's for a panel's room).
  const railNarrow = $derived(railIsNarrow());
  const railTip = $derived(`${railNarrow ? 'Expand' : 'Collapse'} the sidebar · ${RAIL_SHORTCUT}`);
  let acctImgFailed = $state(false);
  let settingsOpen = $state(false);
  // Call detection (calls/meeting_detect.rs via meetingDetect.svelte.js): "call
  // detected — Record notes?" toasts, opening the meeting note in Notes, and
  // "Won't ask about Teams calls" → Settings → Meetings.
  initMeetingDetect({
    showNotes: () => {
      settingsOpen = false;
      activeView = 'notes';
    },
    openSettings: (section) => openSettings(section),
  });
  // The action plan Rust writes when a meeting ends (meetings/end.rs), for
  // the Notes view; started here so no job's progress is missed.
  initMeetingSummary();
  // Meeting guard rails (calls/meeting_guard.rs, calls/capture.rs via meetingGuard.js):
  // "Notes stop in 5 minutes · Keep going", the screen-share tip → Settings
  // → Meetings, and the stops Yap makes itself.
  initMeetingGuard({ openSettings: (section) => openSettings(section) });
  // The calendar (calendar.rs via calendar.svelte.js): the reminder card
  // before a meeting, the "Connect your calendar" nudge and dialog, and the
  // Meetings view.
  initCalendar({
    showView: (view) => {
      settingsOpen = false;
      activeView = view;
    },
    openSettings: (section) => openSettings(section),
  });
  // "Add “Kubernetes” to your dictionary?" after you fix a word Yap typed
  // (dictionary/learn.rs via wordSuggestions.js), with Open Dictionary once added.
  initWordSuggestions({
    showView: (view) => {
      settingsOpen = false;
      activeView = view;
    },
  });
  // "Type that often? Save it as a snippet" (dictionary/snippet_offer.rs
  // via snippetSuggestions.js), with Open Dictionary once saved.
  initSnippetSuggestions({
    showView: (view) => {
      settingsOpen = false;
      activeView = view;
    },
  });
  // "You've dictated 1,000 words" (dictation/milestones.rs via milestones.js),
  // with See Insights.
  initMilestones({
    showView: (view) => {
      settingsOpen = false;
      activeView = view;
    },
  });
  // A dictation's alerts (notices/alert.rs): a paste into an app running as
  // administrator left on the clipboard, Windows' microphone privacy
  // switch — with Open settings.
  initAlerts();
  // "Contoso H2 connected · Use it for dictation?" (dictation/mics/offer.rs).
  initMicOffers();
  // "Yap didn't hear you clearly" with one tip (dictation/mic_tips.rs).
  initMicTips();
  // "File every meeting with example.com in Clients?" after a meeting filed
  // by hand (calendar/filing/companies.rs), with Undo after Yes.
  initCompanyFolders();
  // "Archived 3 chats you hadn't used in 30 days", with Undo (chat/auto_archive.rs).
  initChatsArchived();
  // Reset app (privacy/reset.rs): the views below are shown afresh — not for
  // the pages beside the chat alone (their cookies went; the pages stay open).
  let dataGeneration = $state(0);
  listen('yap-data-reset', (e) => {
    const kinds = e.payload?.kinds || [];
    if (kinds.length === 1 && kinds[0] === 'pages') return;
    dataGeneration++;
  });
  // Upload's job (upload.svelte.js): its progress, Cancel and result, and
  // the "Transcription complete" toast, whichever view is up — the view
  // unmounts when you leave it (or Chat opens by itself).
  initUpload();
  // Import a transcript… (transcriptImport.svelte.js): "Open" on its toast
  // opens the meeting in Notes.
  initTranscriptImport({ openNote: (id) => openNoteAt({ id }) });
  // Memory (memory.rs via memory.svelte.js): "Yap remembered: your sister
  // is Rochelle" with Undo and Manage (→ Settings → Memory).
  initMemory({ openSettings: (section) => openSettings(section) });
  // Skills (chat/skills.rs via skills.svelte.js): the "/" menus' More
  // Skills → Settings → Skills.
  initSkills({ openSettings: (section) => openSettings(section) });
  // The one offer of AI cleanup, to someone with it off on a PC the
  // on-device model fits (ai/cleanup_styles.rs via cleanupOffer.js).
  initCleanupOffer({ openSettings: (section) => openSettings(section) });
  // "You spoke French · Add it to My languages?" after a dictation Whisper
  // heard in a language you didn't pick (dictation/languages/nudge.rs via languageNudge.js).
  initLanguageNudge({ openSettings: (section) => openSettings(section) });
  // "Yap caught your correction", "Yap made that a list"… once each
  // (dictation/tips.rs via featureTips.js).
  initFeatureTips({
    showView: (view) => {
      settingsOpen = false;
      activeView = view;
    },
    openSettings: (section) => openSettings(section),
  });
  let bellOpen = $state(false);
  // Help (views/help/): its menu, the shortcut sheet (Ctrl+/ too) and What's new.
  let helpOpen = $state(false);
  let sheetOpen = $state(false);
  // (What's new: its own store, opened after an update by stores/updates.svelte.js too.)
  const whatsNewOpen = $derived(patchNotes.open);

  // Sidebar nav (Wispr order: Home, Insights, then the work surfaces).
  const NAV = [
    { id: 'home', label: 'Home' },
    { id: 'insights', label: 'Insights' },
    { id: 'chat', label: 'Chat' },
    { id: 'notes', label: 'Notes' },
    { id: 'meetings', label: 'Meetings' },
    // The meetings' action plans' tasks, ticked here or in the note (notes/tasks.rs).
    { id: 'tasks', label: 'Tasks' },
    { id: 'upload', label: 'Upload' },
    { id: 'dictionary', label: 'Dictionary' },
    { id: 'integrations', label: 'Integrations' },
  ];

  // Custom window chrome (the settings window is undecorated — Wispr-style
  // warm frame all the way to the top). Buttons mirror the native caption
  // controls; double-click on the drag region toggles maximize (Tauri
  // built-in). Close goes through close() so hide-on-close keeps working.
  const appWindow = getCurrentWindow();
  let maximized = $state(false);
  // **No hover box left on Minimize or Close** (10 Dec 2026, the maintainer:
  // Minimize "got its own little square box"): their click takes the window
  // away under the pointer, so the page never sees it leave and the button
  // kept its hover when the window came back. Off until the pointer moves.
  let winHoverOff = $state(false);
  $effect(() => {
    if (!winHoverOff) return;
    const back = () => (winHoverOff = false);
    document.addEventListener('pointermove', back, { once: true });
    return () => document.removeEventListener('pointermove', back);
  });
  async function refreshMaximized() {
    try {
      maximized = await appWindow.isMaximized();
    } catch {
      /* ignore */
    }
  }

  function openSettings(section = null) {
    closeConnectDialog();
    settingsOpen = true;
    if (section) {
      window.dispatchEvent(new CustomEvent('yap-settings-goto', { detail: section }));
    }
  }

  // A moment of a meeting or note (a passage an answer cites, a search
  // result in the Meetings view: search/ask.rs) opened in Notes — a
  // transcript at its line, else the tab it's on.
  function openNoteAt({ id, line = null, ts = null, field = '' }) {
    const transcript = field === 'transcript' || (!field && line != null);
    noteRequest.pending = {
      id,
      stop: false,
      line: transcript ? line : null,
      ts: transcript ? ts : null,
      tab: field === 'summary' ? 'enhanced' : field === 'content' ? 'raw' : null,
    };
    activeView = 'notes';
  }

  function onOverlayKeydown(e) {
    // Ctrl+/ anywhere in the window: the shortcut sheet (again: closed).
    if (e.key === '/' && (e.ctrlKey || e.metaKey) && !e.altKey && !e.repeat) {
      e.preventDefault();
      helpOpen = false;
      sheetOpen = !sheetOpen;
      return;
    }
    // Ctrl+\ anywhere in the window: the sidebar collapsed or expanded — not
    // a key Yap's in-page shortcuts took first (one of the person's own
    // global shortcuts), nor from Settings, a dialog or a menu over it.
    if (isRailKey(e) && !e.repeat && !e.defaultPrevented) {
      if (settingsOpen || sheetOpen || whatsNewOpen || menuOrDialogOpen()) return;
      if (e.target?.closest?.('[role="dialog"], [role="alertdialog"], [role="menu"]')) return;
      e.preventDefault();
      toggleRail();
      return;
    }
    // Esc closes a right-click menu or the confirm dialog first (ui/contextMenu.svelte.js).
    if (e.key === 'Escape' && (e.defaultPrevented || menuOrDialogOpen())) return;
    if (e.key === 'Escape' && helpOpen) {
      helpOpen = false;
      e.stopPropagation();
      document.querySelector('.helpwrap .help')?.focus();
      return;
    }
    if (e.key === 'Escape' && bellOpen) {
      bellOpen = false;
      e.stopPropagation();
      return;
    }
    if (e.key === 'Escape' && settingsOpen) {
      settingsOpen = false;
      e.stopPropagation();
    }
  }

  // Close the notifications dropdown on any click outside its wrapper.
  function onWindowClick(e) {
    if (bellOpen && !e.target.closest?.('.bellwrap')) bellOpen = false;
    if (helpOpen && !e.target.closest?.('.helpwrap')) helpOpen = false;
  }

  // Backend errors that aren't a dictation's (a call that couldn't be
  // recorded, meeting notes that didn't start…) surface as alert toasts in
  // the main window. A dictation's own errors are the dictation overlay's
  // (`yap-dictation-error`): one place.
  onMount(() => {
    const uns = [];
    initAgents();
    initChatStatus();
    // The views' chunks (VIEWS above), fetched once the window is idle, so
    // opening one never waits.
    const idle = window.requestIdleCallback ?? ((f) => setTimeout(f, 2000));
    idle(() => Object.values(VIEWS).forEach((view) => view().catch(() => {})));
    listen('yap-error', (e) => {
      const msg = String(e.payload || 'Something went wrong');
      toast({ kind: 'alert', title: 'Yap ran into a problem', description: msg, variant: 'destructive' });
    }).then((u) => uns.push(u));
    // Push-to-talk coaching (dictation/coaching.rs): a lone tap of the dictation
    // hotkey, or a very long hold, while this window is on screen. The texts
    // say `{key}`; the hotkey's name is written here.
    listen('yap-hint', (e) => {
      const h = e.payload;
      if (!h?.title) return;
      toast({
        kind: 'tip',
        title: fillHotkey(h.title, h.hotkey),
        description: fillHotkey(h.body, h.hotkey),
        chip: 'Tip',
        duration: 10_000,
      });
    }).then((u) => uns.push(u));
    // A deep link asked for a Settings section (auth.rs: "Open Yap" on the
    // account service's /security page → "account").
    listen('yap-open-settings', (e) => openSettings(String(e.payload || '') || null)).then((u) => uns.push(u));
    // A question dictated for the Chat view (dictation/pipeline.rs `deliver_to_chat`)
    // that arrives after you left Chat: back to Chat with it (ChatView takes
    // it from there; while it's open it gets the event itself).
    listen('yap-chat-dictation', (e) => {
      const p = e.payload;
      if (activeView === 'chat' || !p?.text?.trim()) return;
      chatRequest.pending = { text: p.text, send: !!p.send, dictated: true };
      settingsOpen = false;
      activeView = 'chat';
    }).then((u) => uns.push(u));
    // A question asked with the Voice Assistant's shortcut (chat/assistant.rs)
    // while this window is the one in front, or its card's "Open in Chat":
    // Chat comes up on it (ChatView follows it from there; while it's open it
    // gets the events itself).
    listen('yap-assistant-turn', (e) => {
      const p = e.payload;
      if (!p?.show || p.conversationId == null) return;
      settingsOpen = false;
      if (activeView === 'chat') return;
      chatRequest.pending = { assistant: p };
      activeView = 'chat';
    }).then((u) => uns.push(u));
    // A routine's answer kept with a meeting's note (chat/routines.rs), its
    // Open: Notes comes up on the note.
    listen('yap-open-note', (e) => {
      const id = e.payload?.id;
      if (id == null) return;
      settingsOpen = false;
      openNoteAt({ id });
    }).then((u) => uns.push(u));
    // A snip landed (Snip to Chat, snip.rs): Chat comes up with it in the
    // message box (ChatView takes it from there; while it's open it gets
    // the event itself). Rust has brought the window up.
    listen('yap-snip', (e) => {
      const p = e.payload;
      if (!p?.image?.id) return;
      settingsOpen = false;
      if (activeView === 'chat') return;
      chatRequest.pending = { snip: p };
      activeView = 'chat';
    }).then((u) => uns.push(u));
    // A meeting with only a few words ended: "Started by mistake?", when Rust
    // picked this window to ask (the meeting notepad asks when it's open).
    listen('yap-meeting-ended', (e) => {
      if (e.payload?.mistake && e.payload.surface === 'settings') askStartedByMistake(e.payload.noteId);
    }).then((u) => uns.push(u));
    refreshMaximized();
    appWindow.onResized(() => refreshMaximized()).then((u) => uns.push(u));
    // The page laid out at another size than its window (a Snap layouts drop
    // left it at the snapped size, 18 Nov 2026): fitted again (core/viewFit.js).
    uns.push(watchViewFit({ invoke, appWindow }));
    return () => uns.forEach((u) => u && u());
  });
</script>

{#snippet navIcon(id)}
  {#if id === 'home'}
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 10.5 12 3l9 7.5" /><path d="M5 9.5V21h14V9.5" /><path d="M10 21v-6h4v6" /></svg>
  {:else if id === 'insights'}
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 20V10" /><path d="M10 20V4" /><path d="M16 20v-7" /><path d="M22 20H2" /></svg>
  {:else if id === 'chat'}
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z" /></svg>
  {:else if id === 'notes'}
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M13.4 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-7.4" /><path d="M18.4 2.6a2 2 0 0 1 2.8 2.8L13 13.6 9 14.6l1-4z" /></svg>
  {:else if id === 'meetings'}
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="4.5" width="18" height="16" rx="2.5" /><path d="M3 9.5h18M8 2.5v4M16 2.5v4" /><path d="M8 14h3" /></svg>
  {:else if id === 'tasks'}
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="3.5" width="7" height="7" rx="1.5" /><path d="M4.8 7l1.5 1.5 2.4-3" /><rect x="3" y="13.5" width="7" height="7" rx="1.5" /><path d="M13.5 7h7.5M13.5 17h7.5" /></svg>
  {:else if id === 'upload'}
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" /><path d="M17 8l-5-5-5 5" /><path d="M12 3v12" /></svg>
  {:else if id === 'dictionary'}
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M2 4h6a4 4 0 0 1 4 4v12a3 3 0 0 0-3-3H2z" /><path d="M22 4h-6a4 4 0 0 0-4 4v12a3 3 0 0 1 3-3h7z" /></svg>
  {:else if id === 'integrations'}
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9 2v5" /><path d="M15 2v5" /><path d="M6 7h12l-.8 6.4A4 4 0 0 1 13.23 17h-2.46a4 4 0 0 1-3.97-3.6z" /><path d="M12 17v5" /></svg>
  {/if}
{/snippet}

<svelte:window onkeydown={onOverlayKeydown} onclick={onWindowClick} />

<div class="panel">
  <div class="titlebar" data-tauri-drag-region>
    <div class="brand" data-tauri-drag-region>
      <img class="brandlogo" data-tauri-drag-region src={yapIcon} alt="" aria-hidden="true" />
      <span class="brandname" data-tauri-drag-region>Yap</span>
    </div>
    <div class="winbtns" class:nohover={winHoverOff}>
      {#if activeView === 'chat' && chatOutputs.shown}
        <!-- The chat's Outputs beside the chat (views/chat/OutputsTab.svelte): the pages it kept, documents it wrote and files it shared. -->
        <button
          class="winbtn browser"
          class:open={chatOutputs.open}
          aria-label="Outputs"
          aria-pressed={chatOutputs.open}
          data-tip="Outputs"
          data-testid="chat-outputs-button"
          onclick={() => chatOutputs.presses++}
        >
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3l9 5-9 5-9-5z" /><path d="M3 13l9 5 9-5" /></svg>
        </button>
      {/if}
      {#if activeView === 'chat' && chatThreads.shown}
        <!-- A Code chat's threads beside it (views/chat/ThreadsTab.svelte), as the Claude app's Projects have them. -->
        <button
          class="winbtn browser threadsbtn"
          class:open={chatThreads.open}
          aria-label={chatThreads.waiting ? `Threads, ${chatThreads.waiting} waiting on you` : 'Threads'}
          aria-pressed={chatThreads.open}
          data-tip="Threads"
          data-testid="chat-threads-button"
          onclick={() => chatThreads.presses++}
        >
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="4" width="18" height="16" rx="2.5" /><path d="M7 9h10M7 13h10M7 17h6" /></svg>
          {#if chatThreads.waiting}<span class="threadsdot" data-testid="chat-threads-waiting" aria-hidden="true"></span>{/if}
        </button>
      {/if}
      {#if activeView === 'chat' && chatSummary.shown}
        <!-- A Code chat's summary beside the chat (views/chat/SummaryTab.svelte), as the Claude app's Code tab has it. -->
        <button
          class="winbtn browser"
          class:open={chatSummary.open}
          aria-label="Summary"
          aria-pressed={chatSummary.open}
          data-tip="Summary"
          data-testid="chat-summary-button"
          onclick={() => chatSummary.presses++}
        >
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M8 6h13M8 12h13M8 18h13M3.5 6h.01M3.5 12h.01M3.5 18h.01" /></svg>
        </button>
      {/if}
      {#if activeView === 'chat'}
        <!-- Chat's browser: pages beside the chat (Ctrl+Shift+B), as Claude Code's button is. -->
        <button
          class="winbtn browser"
          class:open={chatBrowser.open}
          aria-label="Browser"
          aria-pressed={chatBrowser.open}
          data-tip="Browser (Ctrl+Shift+B)"
          data-testid="chat-browser-button"
          onclick={() => chatBrowser.presses++}
        >
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="9" /><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18" /></svg>
        </button>
      {/if}
      <!-- Help (views/help/, its own chunk: the main one stays under Vite's 700 kB). -->
      {#await import('./help/HelpMenu.svelte') then { default: HelpMenu }}
        <HelpMenu
          bind:open={helpOpen}
          onshortcuts={() => (sheetOpen = true)}
          onsettings={(section) => openSettings(section)}
          onwhatsnew={() => openPatchNotes()}
        />
      {/await}
      <div class="bellwrap">
        <button
          class="winbtn bell"
          class:open={bellOpen}
          aria-label={attention.items.length ? `Notifications (${attention.items.length})` : 'Notifications'}
          aria-expanded={bellOpen}
          data-tip="Notifications"
          onclick={() => (bellOpen = !bellOpen)}
        >
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M6.26 9a5.74 5.74 0 0 1 11.48 0c0 3.5.9 5.2 1.62 6.1a1 1 0 0 1-.78 1.63H5.42a1 1 0 0 1-.78-1.63c.72-.9 1.62-2.6 1.62-6.1" /><path d="M10 20.3a2.1 2.1 0 0 0 4 0" /></svg>
          {#if attention.items.length > 0}
            <span class="belldot">{attention.items.length}</span>
          {/if}
        </button>
        {#if bellOpen}
          <div class="bellmenu">
            <div class="bellhead">Notifications</div>
            {#if attention.items.length === 0}
              <div class="bellempty">You're all caught up.</div>
            {:else}
              {#each attention.items as item (item.section + item.label)}
                <button
                  class="bellitem"
                  onclick={() => {
                    bellOpen = false;
                    openSettings(item.section);
                  }}
                >
                  <span>{item.label}</span>
                  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9 6l6 6-6 6" /></svg>
                </button>
              {/each}
            {/if}
          </div>
        {/if}
      </div>
      <button
        class="winbtn"
        title="Minimize"
        aria-label="Minimize"
        onclick={() => {
          winHoverOff = true;
          appWindow.minimize();
        }}
      >
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" aria-hidden="true"><path d="M4 12h16" /></svg>
      </button>
      <button class="winbtn" title={maximized ? 'Restore' : 'Maximize'} aria-label={maximized ? 'Restore' : 'Maximize'} onclick={() => appWindow.toggleMaximize()}>
        {#if maximized}
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M8 8V5a1 1 0 0 1 1-1h10a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1h-3" /><rect x="4" y="8" width="12" height="12" rx="1" /></svg>
        {:else}
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linejoin="round" aria-hidden="true"><rect x="4.5" y="4.5" width="15" height="15" rx="1.5" /></svg>
        {/if}
      </button>
      <button
        class="winbtn close"
        title="Close"
        aria-label="Close"
        onclick={() => {
          winHoverOff = true;
          appWindow.close();
        }}
      >
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" /></svg>
      </button>
    </div>
  </div>

  <div class="cols">
  <!-- The sidebar, a rail (core/navRail.js): ☰ at its top (Ctrl+\) collapses
       it to its icons, each with its name as a tooltip — only on a hover or
       the keyboard's focus, never opening the rail over the view. -->
  <nav
    class="side"
    class:narrow={railNarrow}
    class:glide={navRail.animate}
    aria-label="Main"
    data-nav-rail
    data-testid="nav-rail"
    style:--rail-wide="{RAIL_WIDE}px"
    style:--rail-narrow="{RAIL_NARROW}px"
    ontransitionend={(e) => e.target === e.currentTarget && e.propertyName === 'width' && glided()}
  >
    <div class="railtop">
      <button
        type="button"
        class="navitem railbtn tipped"
        aria-label={railNarrow ? 'Expand the sidebar' : 'Collapse the sidebar'}
        aria-expanded={!railNarrow}
        aria-controls="main-nav"
        aria-keyshortcuts={'Control+\\'}
        data-tip={railTip}
        data-testid="nav-rail-toggle"
        onclick={toggleRail}
      >
        <span class="navicon">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true"><path d="M4 6.5h16M4 12h16M4 17.5h16" /></svg>
        </span>
      </button>
    </div>
    <div class="nav" id="main-nav">
      {#each NAV as item (item.id)}
        {@const dot = item.id === 'chat' ? chatDot : null}
        <button
          class="navitem"
          class:active={activeView === item.id}
          aria-current={activeView === item.id ? 'page' : undefined}
          data-tip={dot ? `${item.label} · ${chatDotWords}` : item.label}
          data-nav={item.id}
          aria-describedby={dot ? 'nav-chat-status-words' : undefined}
          onclick={() => (activeView = item.id)}
        >
          <span class="navicon">
            {@render navIcon(item.id)}
            {#if dot}<StatusDot s={dot} place="badge" decorative testid="nav-chat-status" />{/if}
          </span>
          <span class="navlabel">{item.label}</span>
        </button>
        <!-- (Its words for a screen reader, outside the button: its name stays "Chat".) -->
        {#if dot}<span id="nav-chat-status-words" class="sr-only">{chatDotWords}</span>{/if}
      {/each}
    </div>

    <div class="spacer"></div>

    <!-- "Set up meeting notes" until it's done or dismissed (shell/guide.rs;
         its own chunk); in the narrow rail its icon, which expands it. -->
    {#await import('./MeetingSetup.svelte') then { default: MeetingSetup }}
      <MeetingSetup
        view={activeView}
        compact={railNarrow}
        onexpand={toggleRail}
        onconnect={() => {
          settingsOpen = false;
          activeView = 'meetings';
          openConnectDialog();
        }}
        onmeetings={() => {
          settingsOpen = false;
          activeView = 'meetings';
        }}
        onmcp={() => openSettings('mcp')}
      />
    {/await}

    <div class="bottom">
      <button class="navitem" data-tip="Settings" onclick={() => openSettings()}>
        <span class="navicon">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="3" /><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h.01a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51h.01a1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v.01a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z" /></svg>
        </span>
        <!-- What needs doing is counted in one place, the title bar's bell
             (it names each item); inside Settings its pages show where. -->
        <span class="navlabel">Settings</span>
      </button>

      <div class="rule"></div>

      <button class="acct" class:signed={!!acctUser} data-tip={acctUser ? displayName(acctUser) : 'Sign in'} onclick={() => openSettings('account')}>
        <span class="acct-avatar">
          {#if acctUser?.image && !acctImgFailed}
            <img src={acctUser.image} alt="" referrerpolicy="no-referrer" onload={() => noteAccountPicture(acctUser.image)} onerror={() => (acctImgFailed = true)} />
          {:else if acctUser}
            <span class="acct-ini">{initials(acctUser)}</span>
          {:else}
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="8" r="3.2" /><path d="M5 20a7 7 0 0 1 14 0" /></svg>
          {/if}
        </span>
        <span class="acct-who">
          {#if acctUser}
            <span class="l1">{displayName(acctUser)}</span>
            <span class="l2">{acctUser.name?.trim() ? acctUser.email : 'Yap account'}</span>
          {:else}
            <span class="l1">Sign in</span>
            <span class="l2">Optional · works offline</span>
          {/if}
        </span>
      </button>
    </div>
  </nav>

  <!-- Home is in this window's chunk; the other views are each a chunk of
       their own (VIEWS), fetched when the window is idle, which keeps the
       main window's chunk under its budget (vite.config.js, 1 Nov 2026). -->
  <main class="view">
    <!-- Reset app (privacy/reset.rs): every view shown afresh, from the stores
         as they are now. -->
    {#key dataGeneration}
    {#if activeView === 'home'}
      <HomeView onopensettings={openSettings} onnavigate={(v) => (activeView = v)} onopennote={openNoteAt} />
    {:else if activeView === 'insights'}
      {#await VIEWS.insights() then { default: InsightsView }}
        <InsightsView focus={insightsFocus} onfocused={() => (insightsFocus = null)} />
      {/await}
    {:else if activeView === 'dictionary'}
      {#await VIEWS.dictionary() then { default: DictionaryView }}
        <DictionaryView />
      {/await}
    {:else if activeView === 'chat'}
      {#await VIEWS.chat() then { default: ChatView }}
        <ChatView
          onopensettings={openSettings}
          onopennote={openNoteAt}
          onopenusage={() => {
            insightsFocus = 'ai-usage';
            activeView = 'insights';
          }}
        />
      {/await}
    {:else if activeView === 'notes'}
      {#await VIEWS.notes() then { default: NotesView }}
        <NotesView onopensettings={openSettings} />
      {/await}
    {:else if activeView === 'meetings'}
      {#await VIEWS.meetings() then { default: MeetingsView }}
        <MeetingsView onopensettings={openSettings} onnavigate={(v) => (activeView = v)} onopennote={openNoteAt} />
      {/await}
    {:else if activeView === 'tasks'}
      {#await VIEWS.tasks() then { default: TasksView }}
        <TasksView
          onopennote={(id, line) => {
            noteRequest.pending = { id, stop: false, line };
            activeView = 'notes';
          }}
        />
      {/await}
    {:else if activeView === 'upload'}
      {#await VIEWS.upload() then { default: UploadView }}
        <UploadView />
      {/await}
    {:else if activeView === 'integrations'}
      {#await VIEWS.integrations() then { default: IntegrationsView }}
        <IntegrationsView onopensettings={openSettings} />
      {/await}
    {/if}
    {/key}
  </main>
  </div>
</div>

<ToastHost />

<!-- "Allow ‘…’ to use Yap? Code 4821": a phone pairing (Yap Link, link.rs);
     its own chunk, read at once (the questions waiting come from link_status). -->
{#await import('../components/LinkPairPrompt.svelte') then { default: LinkPairPrompt }}
  <LinkPairPrompt />
{/await}

<!-- Help's shortcut sheet and What's new (each loads on first use). -->
{#if sheetOpen}
  {#await import('./help/ShortcutSheet.svelte') then { default: ShortcutSheet }}
    <ShortcutSheet
      onclose={() => (sheetOpen = false)}
      onopensettings={(section) => {
        sheetOpen = false;
        openSettings(section);
      }}
    />
  {/await}
{/if}
{#if whatsNewOpen}
  {#await import('./help/WhatsNew.svelte') then { default: WhatsNew }}
    <WhatsNew />
  {/await}
{/if}

<!-- "Connect your calendar" (calendar.svelte.js `openConnectDialog`): every
     Connect calendar button outside Settings opens it. -->
<ConnectCalendarDialog />

<!-- "Import a transcript" (transcriptImport.svelte.js): Upload and the
     Meetings view's ⋯ open it (loads on first use). -->
{#if transcriptImport.open}
  {#await import('../components/TranscriptImportDialog.svelte') then { default: TranscriptImportDialog }}
    <TranscriptImportDialog />
  {/await}
{/if}

<!-- Settings modal overlay. <Settings> is always mounted (see header comment);
     the backdrop just hides it. -->
<div
  class="backdrop"
  class:open={settingsOpen}
  onclick={(e) => e.target === e.currentTarget && (settingsOpen = false)}
  role="presentation"
>
  <div class="card" role="dialog" aria-modal="true" aria-label="Settings">
    <Settings
      embedded
      open={settingsOpen}
      onclose={() => (settingsOpen = false)}
      onshowview={(v) => {
        settingsOpen = false;
        activeView = v;
      }}
    />
  </div>
</div>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    height: 100vh;
    background: var(--yap-bg);
    color: var(--yap-fg);
    font-size: 13.5px;
    overflow: hidden;
  }

  /* ---- custom window chrome (undecorated window) ---- */
  .titlebar {
    flex: 0 0 40px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    user-select: none;
    -webkit-user-select: none;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 0 0 0 18px;
  }
  .brandlogo {
    width: 22px;
    height: 22px;
    border-radius: 6px;
    pointer-events: none;
  }
  .brandname {
    font-size: 14px;
    font-weight: 700;
    letter-spacing: 0.01em;
  }
  .winbtns {
    display: flex;
    align-self: stretch;
  }
  /* Wispr-weight caption buttons: near-ink glyphs, thicker strokes. */
  .winbtn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 44px;
    height: 100%;
    border: none;
    background: none;
    color: var(--yap-fg);
    cursor: default;
    transition:
      background var(--yap-dur) ease,
      color var(--yap-dur) ease;
  }
  .winbtn svg {
    width: 18px;
    height: 18px;
  }
  .winbtn:hover {
    background: var(--yap-raised);
    color: var(--yap-fg);
  }
  .winbtn.close:hover {
    background: #c42b1c;
    color: #fff;
  }
  /* (Minimized or closed under the pointer: no hover until it moves again.) */
  .winbtns.nohover .winbtn:not(.open):hover {
    background: none;
    color: var(--yap-fg);
  }

  /* Notification bell (Wispr's title-bar bell + dark tooltip). */
  .bellwrap {
    position: relative;
    display: flex;
    align-self: stretch;
  }
  .winbtn.bell,
  .winbtn.browser {
    position: relative;
    cursor: pointer;
  }
  .winbtn.bell.open,
  .winbtn.browser.open {
    background: var(--yap-raised);
    color: var(--yap-fg);
  }
  .winbtn.browser svg {
    width: 17px;
    height: 17px;
  }
  .winbtn.bell::after,
  .winbtn.browser::after {
    content: attr(data-tip);
    position: absolute;
    top: calc(100% + 2px);
    right: 4px;
    padding: 4px 9px;
    border-radius: 7px;
    background: var(--yap-ink);
    color: var(--yap-ink-fg);
    font-size: 11.5px;
    font-weight: 600;
    white-space: nowrap;
    opacity: 0;
    pointer-events: none;
    transition: opacity 120ms ease;
    z-index: 60;
  }
  .winbtn.bell:hover:not(.open)::after,
  .winbtn.browser:hover::after {
    opacity: 1;
  }
  .belldot {
    position: absolute;
    top: 6px;
    right: 8px;
    min-width: 14px;
    height: 14px;
    padding: 0 3px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border-radius: var(--yap-r-full);
    background: #e5484d;
    color: #fff;
    font-size: 9px;
    font-weight: 700;
    line-height: 1;
  }
  .bellmenu {
    position: absolute;
    top: calc(100% + 4px);
    right: 0;
    width: 264px;
    padding: 6px;
    border: 1px solid var(--yap-border-subtle);
    border-radius: 12px;
    background: var(--yap-s2);
    box-shadow: var(--yap-shadow-menu);
    z-index: 90;
  }
  .bellhead {
    padding: 6px 8px;
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--yap-muted);
  }
  .bellempty {
    padding: 4px 8px 10px;
    font-size: 12.5px;
    color: var(--yap-muted);
  }
  .bellitem {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    width: 100%;
    padding: 8px 10px;
    border: none;
    border-radius: 8px;
    background: none;
    color: var(--yap-fg);
    font: inherit;
    font-size: 13px;
    font-weight: 550;
    text-align: left;
    cursor: pointer;
    transition: background var(--yap-dur) ease;
  }
  .bellitem:hover {
    background: var(--yap-raised-soft);
  }
  .bellitem svg {
    flex: 0 0 auto;
    width: 12px;
    height: 12px;
    color: var(--yap-muted);
  }

  .cols {
    flex: 1 1 auto;
    min-height: 0;
    display: flex;
  }

  /* The sidebar, a rail: 220 px with its labels, 56 px of icons narrow
     (core/navRail.js), every icon's centre 28 px from the window's edge in
     both, so nothing but the width moves. The person's ☰ glides it (one
     short transition; none with reduced motion: app.css); Chat narrowing it
     for a panel lands at once, in the panel's frame. */
  .side {
    flex: 0 0 auto;
    box-sizing: border-box;
    width: var(--rail-wide, 220px);
    display: flex;
    flex-direction: column;
    padding: 4px 8px 12px;
    background: var(--yap-bg);
  }
  .side.narrow {
    width: var(--rail-narrow, 56px);
  }
  .side.glide {
    transition: width 180ms cubic-bezier(0.2, 0, 0, 1);
  }
  .railtop {
    display: flex;
    margin-bottom: 2px;
  }
  .navitem.railbtn {
    flex: 0 0 auto;
    width: 40px;
    color: var(--yap-fg-62, var(--yap-muted));
  }
  .navitem.railbtn:hover {
    color: var(--yap-fg);
  }

  .nav,
  .bottom {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  /* Wispr-weight nav: full-ink semibold labels even when inactive. */
  .navitem {
    position: relative;
    display: flex;
    align-items: center;
    gap: 11px;
    width: 100%;
    height: 38px;
    padding: 0 11px;
    box-sizing: border-box;
    border: none;
    border-radius: var(--yap-r);
    background: none;
    color: var(--yap-fg);
    font: inherit;
    font-size: 14px;
    font-weight: 600;
    text-align: left;
    cursor: pointer;
    transition:
      background var(--yap-dur) ease,
      color var(--yap-dur) ease;
  }
  .navitem:hover {
    background: var(--yap-raised-soft);
    color: var(--yap-fg);
  }
  /* Active nav = a white pill lifted off the warm-gray sidebar (Wispr). */
  .navitem.active {
    background: var(--yap-s2);
    box-shadow: var(--yap-shadow-sm);
    color: var(--yap-fg);
  }
  .navicon {
    position: relative;
    display: inline-flex;
    width: 18px;
    height: 18px;
    flex: 0 0 auto;
    /* (Chat's status dot on its icon's top right, ringed in the rail's own surface.) */
    --sdot-top: -2px;
    --sdot-right: -3px;
    --sdot-bg: var(--yap-bg);
  }
  .navitem.active .navicon {
    --sdot-bg: var(--yap-s2);
  }
  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
    white-space: nowrap;
  }
  .navicon :global(svg) {
    width: 100%;
    height: 100%;
  }
  .navitem:focus-visible,
  .acct:focus-visible {
    outline: 2px solid var(--yap-focus-ring);
    outline-offset: -2px;
  }
  /* A label clips as the rail narrows and fades with it (it stays the
     button's name: narrow, it's the tooltip's too). */
  .navlabel,
  .acct-who {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
  }
  .side.narrow .navlabel,
  .side.narrow .acct-who {
    opacity: 0;
  }
  .side.glide .navlabel,
  .side.glide .acct-who {
    transition: opacity 140ms ease;
  }
  /* Narrow, each icon's name (and its shortcut) beside it on a hover or the
     keyboard's focus, the title bar's dark tooltip; ☰ has its own in both. */
  .side :global([data-tip])::after {
    /* (Its alt text empty: drawn, never part of the button's name.) */
    content: attr(data-tip) / '';
    position: absolute;
    top: 50%;
    left: calc(100% + 10px);
    transform: translateY(-50%);
    padding: 4px 9px;
    border-radius: 7px;
    background: var(--yap-ink);
    color: var(--yap-ink-fg);
    font-size: 11.5px;
    font-weight: 600;
    line-height: 1.35;
    white-space: nowrap;
    opacity: 0;
    pointer-events: none;
    transition: opacity 120ms ease;
    z-index: 60;
  }
  .side.narrow :global([data-tip]:hover)::after,
  .side.narrow :global([data-tip]:focus-visible)::after,
  .side .tipped:hover::after,
  .side .tipped:focus-visible::after {
    opacity: 1;
    transition-delay: 200ms;
  }
  /* (Not while it glides: a tooltip appears where the icon settles, and the
     meeting setup's card once there's room for it.) */
  .side.glide :global([data-tip])::after {
    opacity: 0 !important;
  }
  .side.glide :global(.setup) {
    opacity: 0;
    pointer-events: none;
  }
  .spacer {
    flex: 1;
  }
  .rule {
    height: 1px;
    margin: 6px 4px;
    background: var(--yap-border-subtle);
  }

  .acct {
    position: relative;
    display: flex;
    align-items: center;
    gap: 9px;
    width: 100%;
    box-sizing: border-box;
    padding: 7px 8px;
    border: none;
    border-radius: var(--yap-r);
    background: none;
    color: var(--yap-fg);
    font: inherit;
    text-align: left;
    cursor: pointer;
    transition: background var(--yap-dur) ease;
  }
  .acct:hover {
    background: var(--yap-s2);
  }
  .acct-avatar {
    display: inline-flex;
    width: 24px;
    height: 24px;
    align-items: center;
    justify-content: center;
    border-radius: 50%;
    border: 1px solid var(--yap-border);
    color: var(--yap-muted);
    flex: 0 0 auto;
  }
  .acct-avatar svg {
    width: 14px;
    height: 14px;
  }
  .acct.signed .acct-avatar {
    border: none;
    background: var(--yap-primary-tint);
    overflow: hidden;
  }
  .acct-avatar img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .acct-ini {
    font-size: 10.5px;
    font-weight: 700;
    color: var(--yap-primary-hover);
  }
  .acct-who .l1,
  .acct-who .l2 {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .acct-who {
    display: flex;
    flex-direction: column;
  }
  .acct-who .l1 {
    font-size: 13.5px;
    font-weight: 600;
  }
  .acct-who .l2 {
    font-size: 11px;
    color: var(--yap-muted-55);
  }

  /* The content pane is an inset rounded sheet on the warm-gray frame —
     the Wispr hallmark. Children keep managing their own scroll. */
  .view {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    display: flex;
    flex-direction: column;
    margin: 0 10px 10px 2px;
    background: var(--yap-s1);
    border: 1px solid var(--yap-border-subtle);
    border-radius: var(--yap-r-xl);
    box-shadow: var(--yap-shadow-sm);
  }

  /* Settings modal */
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 50;
    display: none;
    align-items: center;
    justify-content: center;
    background: var(--yap-scrim);
  }
  .backdrop.open {
    display: flex;
  }
  .card {
    width: min(1100px, calc(100vw - 48px));
    height: calc(100vh - 48px);
    border: 1px solid var(--yap-border);
    border-radius: var(--yap-r-xl);
    overflow: hidden;
    background: var(--yap-s1);
    box-shadow: var(--yap-shadow-modal);
  }
</style>
