<script>
  // AI Chat — the Chat surface, ported from OpenWhispr's chat/ChatView.tsx +
  // ConversationList: two panes (conversation sidebar w/ Today / Yesterday /
  // Previous 7 Days / Older grouping + the thread), conversations created on
  // first message (title = first 50 chars), last-20-turn context, and **eager
  // keyword-RAG** over the notes library (chat_send injects top-5 note
  // snippets under their exact framing). Ctrl+N = new chat.
  //
  // A model that can call tools (chat/tools.rs) looks notes up and changes them;
  // each answer shows what it did as chips above it ("Edited "Launch plan":
  // "Friday." → "Monday.""), kept with the message in chats.json. No
  // conversation search/archive yet.
  //
  // Streamed (chat/stream.rs, core/streaming.js; 2026-10-22): the answer grows in
  // place as it's written — markdown rendered as it comes (closePartial), a
  // tool call shown as its chip ("Searching the web…") while it runs, the
  // ■ in the composer stopping it (what came stays, checked like any
  // answer, marked Stopped). At the end the CHECKED answer (chat_send's
  // reply: no made-up sources list, no claimed search, no citation with
  // nothing behind it) takes the streamed text's place: the same text
  // stays put; a changed one glides to its new height and fades in
  // (`settle`). A question asked out loud streams here too
  // (`yap-assistant-stream`).
  //
  // Right-click menus (ui/contextMenu.svelte.js, as in Notes): a
  // conversation (Rename, Copy as Markdown, Delete…) and a message (Copy /
  // Copy as Markdown / Read aloud; a question: Copy).
  //
  // The composer's model chip (ModelChip.svelte) says which model the next
  // message goes to and switches the Chat scope's; each answer keeps the
  // model that wrote it (chat/chats.rs `model`), shown quietly under it.
  //
  // Spoken replies (voice/tts.rs, Settings → Voice Assistant): the composer's +
  // turns "Speak replies" on and off (voice_replies_set; Settings' copy
  // adopts it from `yap-voice-replies`); every answer has ▶ Read aloud
  // (■ Stop while it's read, "Speaking…" on it); with replies on, an answer
  // is read by itself as "When to speak" says (chat_send's `speak`: always,
  // or only for a question that came by voice — kept per message, `voice`).
  // A question dictated into the box (the mic, or the hotkey while the box
  // has the focus) arrives as `yap-chat-dictation`, never as a paste, and
  // is sent at once when Rust says so ("Talk back hands-free", or "press
  // enter" said). Esc, leaving Chat, sending the next question and any
  // dictation starting (Rust's barge-in) stop the voice.
  //
  // The Voice Assistant (chat/assistant.rs): a question asked out loud with its
  // shortcut, from any app, lands in Chat — the conversation open here, else
  // the last one if it's recent, else a new one — so this view tells Rust
  // what it shows (`chat_view_state`) and follows the question live
  // (`yap-assistant-turn`: the question, marked asked by voice, then
  // "Thinking…", then the answer, which Rust reads aloud). With no shortcut
  // set, the empty thread says how to set one.
  //
  // A newer question replaces an older one still being answered in the
  // same conversation (chat/stream.rs `Halt::Superseded`, a tester's voice chat,
  // 2026-10-23): asked out loud, typed here while a spoken one is answered,
  // or dictated here and sent by itself while this view's answer comes
  // (`replaceAnswer`). The older turn saves no answer: its bubble goes, its
  // question stays (the model reads it with the newer one), and no error
  // shows (`SUPERSEDED`, phase `superseded`). Each spoken question's events
  // carry its id (`userMessageId`), so an older one's never land in the
  // newer one's bubble.
  //
  // The web (web.rs, "Look things up on the web" in Settings → Voice
  // Assistant): an answer written from web pages cites them as [1], drawn
  // as small pills (core/markdown.js), with a Sources row under it — number,
  // title, site — that opens each in the browser (open_external). Kept with
  // the message (chat/chats.rs `sources`). Its search / read chips carry a globe,
  // and an action refused after reading the web a shield.
  //
  // Snip to Chat (snip.rs, 2026-10-23): a snip lands here (`yap-snip`, or
  // ControlPanel's chatRequest when Chat wasn't open) in the conversation
  // Rust chose — the one open here, if the window was on screen on one; else
  // a new chat — as a thumbnail above the box, the caret in the box: type or
  // dictate a question, or press Enter on an empty box to send it by itself
  // (no words made up for it). Nothing is ever sent by itself. A model
  // that can't read images says so above the box with a one-click switch
  // (ai_model_status `images` / `imagesSwitch`, snip/vision.rs); Send waits
  // meanwhile. The question keeps its screenshots (chat/chats.rs `images`): a
  // thumbnail in its bubble, or "Screenshot removed after 30 days" once
  // "Keep chat screenshots" has removed it. + → "Take a screenshot" snips too.
  // Phase 2 (2026-10-25): a picture pasted into the box (Ctrl+V) or files
  // dropped on Chat join the screenshots (snip/attach.rs); a screenshot's
  // right-click menu copies it (out of Win+V history) or saves it; a model
  // that can't read images is also offered "Send its text instead"
  // (Windows' OCR on this PC, snip/ocr.rs: the text folds under the
  // question in its bubble).
  //
  // Documents beside the chat (chat/documents.rs, 2026-10-30): an answer to
  // keep (a build, a plan, a guide) is written as a document that opens in
  // a panel on the right (DocPanel, chatDoc.svelte.js) and fills section by
  // section; a pill under the answer reopens it. The split between the
  // conversation and the panel is dragged (or moved with the arrow keys on
  // its handle, a double-click back to the default) and remembered; with no
  // room beside the conversation (a narrow window) the panel covers it, ✕
  // going back. The conversation list has its own button (Hide your chats ·
  // Ctrl+B, 2026-11-07, as the Claude app's sidebar), remembered; it steps
  // aside by itself only while a panel needs the room, its button showing
  // (chatLayout.svelte.js, chatRoom.js). Words selected there
  // ("Change this…") wait over the box as a quote, and the next question
  // takes them however it comes: typed, dictated into the box, or asked out
  // loud with Chat in view (Rust keeps a copy, `yap-chat-quote`).
  //
  // The panel is a workspace (2026-10-31, find and show): a tab per document
  // and per picture Chat found online in this conversation (its answers'
  // `pictures`, chat/pictures.rs; a turn's `picture` event opens it on one);
  // a picture's tab fits it at its device pixels, zooms and pans
  // (PictureTab.svelte).
  //
  // This file is the view: it makes its state (chatState.svelte.js), follows
  // Rust's events while Chat is open, takes the keys, and lays out the
  // conversation list (ConversationList) beside the thread (ChatThread,
  // ChatMessage) and the composer (Composer), and the document panel.
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import { getCurrentWebview } from '@tauri-apps/api/webview';
  import { onMount, onDestroy, untrack, tick, setContext } from 'svelte';
  import { motionMs } from '../../core/appearance.js';
  import { chatRequest } from '../../stores/chatRequest.svelte.js';
  import { openContextMenu } from '../../ui/contextMenu.svelte.js';
  import { createChatState } from './chatState.svelte.js';
  import { createCodeChats } from './codeChats.svelte.js';
  import ConversationList from './ConversationList.svelte';
  import ChatThread from './ChatThread.svelte';
  import Composer from './Composer.svelte';
  import ShotViewer from './ShotViewer.svelte';
  import { MIN_WIDTH, tabKeyOf } from './chatDoc.svelte.js';
  import { LIST_MIN } from './chatRoom.js';
  import { createChatLayout } from './chatLayout.svelte.js';
  import { layoutMotion } from './pageMotion.svelte.js';
  import { chatBrowser } from '../../stores/chatBrowser.svelte.js';
  import { chatThreads } from '../../stores/chatThreads.svelte.js';
  import { waitingCount } from '../../core/threads.js';
  import { chatSummary } from '../../stores/chatSummary.svelte.js';
  import { CodeMenu } from './codeMenu.svelte.js';
  import { chatOutputs } from '../../stores/chatOutputs.svelte.js';
  import { CODE_FILES } from '../../ui/fileLinks.js';
  import { openFileLink, openFileLinkMenu, loadEditors } from './fileOpen.svelte.js';
  import { SHARED_FILES, openShared, openSharedMenu } from './sharedOpen.js';
  import { archiveChats } from './chatLibrary.svelte.js';
  import { SHEETS } from './sheetView.js';
  import { runCommand } from './codeRuns.svelte.js';
  import { memoryTakesDrops } from '../../stores/memory.svelte.js';
  import { agents, initAgents, agentById } from '../../stores/agents.svelte.js';
  import { workingDirectly } from '../../core/agents.js';
  import { initChatStatus, setShown, markSeen, chatStatus } from '../../stores/chatStatus.svelte.js';
  import { lastAnswerAt } from '../../core/chatStatus.js';
  import { toast } from '../../ui/toast.svelte.js';
  import { onSideQuestionKey } from '../../stores/sideQuestionKey.js';
  import { createSideQuestion } from './sideQuestion.svelte.js';
  import SideQuestion from './SideQuestion.svelte';
  // A message a kept page's button sends (chat/made/pages.rs): into its own chat, as a visual's.
  import { promptFromVisual } from './made.svelte.js';

  // Opens a Settings section (ControlPanel's openSettings): the chip's
  // "Language model settings…". `onopennote({id, line, ts, field})`: a
  // passage an answer cites, opened in Notes at its line (ControlPanel).
  // `onopenusage()`: the context ring's "See all" (Insights' AI usage card).
  let { onopensettings = null, onopennote = null, onopenusage = null } = $props();

  const chat = createChatState({ onopensettings: () => onopensettings, onopennote: () => onopennote });
  const doc = chat.doc;
  // **Code chats** (codeChats.svelte.js): with Yap Code on, the list's Chat |
  // Code switch, a Code chat's workspace and its look.
  const code = createCodeChats(chat, { opensettings: () => onopensettings });
  // **A Code chat's + menu, "/" commands and choices** (codeMenu.svelte.js, agents/menu.rs): one for the view — the
  // box's menu and "/" list, the edge's "+N folders", the thread's /clear dividers.
  const codeMenu = new CodeMenu();
  $effect(() => {
    codeMenu.follow(chat.activeId ?? null, code.current?.path ?? null);
  });
  onDestroy(() => codeMenu.destroy());
  // **A Code chat's files and ▶ Run** (15 Nov 2026, agents/files.rs, agents/run_block.rs): its
  // answers and rows read this (ui/fileLinks.js, ui/codeRun.js, StepRows): a path in the workspace
  // opens the file beside the chat; ▶ on a one-line shell block runs it (asked first but in Bypass),
  // its output in the Runs tab. `conversation` is null outside a Code chat: nothing is a link.
  setContext(CODE_FILES, {
    get conversation() {
      return code.current ? (chat.activeId ?? null) : null;
    },
    // Where Settings → Yap Code's "Open file links in" says (fileOpen.svelte.js, agents/editors.rs):
    // Yap's view by default (a spreadsheet as a sheet, as Excel draws it: SheetTab), an editor, the default app.
    open: (ref) => openFileLink(ref, { doc, conversation: chat.activeId }),
    // A link's right-click menu: Open in Yap, Open in <editor>, Show in folder, Copy path.
    menu: (e, ref, el) => openFileLinkMenu(e, ref, el, { doc, conversation: chat.activeId }),
    run: (block) => runCommand(chat.activeId, block, () => doc.showRuns()),
    addToMessage: (text) => {
      chat.input = chat.input.trim() ? `${chat.input.trimEnd()}\n\n${text}` : text;
      tick().then(() => chat.inputEl?.focus());
    },
    openSettings: (section) => onopensettings?.(section),
    // A merged pull request's Archive in the summary (SummaryTab.svelte): this chat, as the list archives it.
    archive: (id) => archiveChats(chat, [id], true),
  });
  // **Plain Chat's start screen** (16 Nov 2026, after the Claude app's new-chat screen): no messages yet, the greeting
  // (ChatThread) and the box right under it sit in the middle of the thread; the first message sends the box down to
  // its place at the foot, a gentle move (none with Motion → Reduced). Plain chats read on a column of their own
  // (`--yap-chat-width`, app.css), the box two rows: words, then + and the mic (Composer). Code chats as ever.
  const plainChat = $derived(!code.current && !code.onCode && !chat.page);
  const startScreen = $derived(plainChat && chat.messages.length === 0);
  let threadSection = $state(null);
  /** The box's top before the start screen went, for its move down. */
  let boxFrom = null;
  $effect.pre(() => {
    if (startScreen) return;
    // (Read just before the thread replaces the start screen: the box still in the middle.)
    untrack(() => {
      const el = threadSection?.querySelector(':scope > .composer');
      boxFrom = el && chat.sending ? el.getBoundingClientRect().top : null;
    });
  });
  $effect(() => {
    if (startScreen) return;
    untrack(() => {
      const from = boxFrom;
      boxFrom = null;
      const el = threadSection?.querySelector(':scope > .composer');
      const ms = motionMs(320);
      if (from == null || !el || !ms || typeof el.animate !== 'function') return;
      const dy = from - el.getBoundingClientRect().top;
      if (Math.abs(dy) < 2) return;
      el.animate([{ transform: `translateY(${dy}px)` }, { transform: 'translateY(0)' }], { duration: ms, easing: 'cubic-bezier(0.2, 0.7, 0.2, 1)' });
    });
  });
  // **An attached spreadsheet** (chat/attachments/sheet.rs): its chip opens it beside the chat, as Excel draws it.
  setContext(SHEETS, { open: (file) => doc.showSheet({ src: { from: 'attachment', id: file.id }, name: file.name }) });
  // **A file shared into the chat** (16 Nov 2026, its chip: SharedFiles.svelte, AgentReportCard.svelte): a click
  // opens it beside the chat — where a Code chat's links open for a file of its workspace, else Yap's file or sheet
  // view, else its own app — and its ⋯ is its menu (sharedOpen.js).
  setContext(SHARED_FILES, {
    get conversation() {
      return chat.activeId ?? null;
    },
    get code() {
      return !!code.current;
    },
    open: (item) => openShared(item, { doc, conversation: chat.activeId, code: !!code.current }),
    menu: (e, item, el) => openSharedMenu(e, item, el, { doc, conversation: chat.activeId, code: !!code.current }),
  });
  // A message sent while a Code chat's own session works waits in the queue (chatState's `queued`).
  // (A Code chat: Rust says whether its own session works — the page's list of agents lags a moment behind.)
  chat.setQueueGate(() => code.current != null);
  // **@ in a Code chat** (agents/mention.rs): its workspace's files; a plain chat's @ is just an @.
  chat.setMentionGate(() => (code.current ? { folder: code.current.path || code.current.name || null } : null));

  // **Yap Code** (stores/agents.svelte.js): the bar card's or a notification's
  // Open (`yap-agent-open`) shows the agent's chat and its tab (a Code chat at
  // work on the person's own words: the chat alone, as Claude Code's app opens
  // a session — 14 Nov 2026); a report landing
  // in the chat shown (`yap-agent-report`) is read in, never switching chats.
  initAgents();
  $effect(() => {
    const want = agents.openWanted;
    if (!want?.id) return;
    agents.openWanted = null;
    untrack(async () => {
      if (want.conversation != null && want.conversation !== chat.activeId) await chat.selectConversation(want.conversation);
      if (want.direct) return;
      const j = agentById(want.id);
      doc.showAgent(j ?? { id: want.id, conversation: want.conversation });
    });
  });
  // **The status dots** (stores/chatStatus.svelte.js): the conversation on
  // screen is never "new", and its answers are seen as they land.
  initChatStatus();
  $effect(() => {
    const id = chat.activeId ?? null;
    untrack(() => setShown(id));
  });
  $effect(() => {
    const id = chat.activeId;
    const at = lastAnswerAt(chat.messages);
    if (id != null && at >= 0) untrack(() => markSeen(id, at));
  });
  onDestroy(() => setShown(null));
  let reportsSeen = agents.reports;
  $effect(() => {
    const n = agents.reports;
    const r = agents.report;
    untrack(() => {
      if (n === reportsSeen) return;
      reportsSeen = n;
      if (r?.conversation != null && r.conversation === chat.activeId) chat.reloadActive();
      chat.refreshList();
    });
  });

  // **A side question** (Ctrl+;, chat/side.rs; the Claude app's side chat): a
  // box over the thread asks Chat's model about this chat, and nothing of it
  // goes in the thread unless it's kept. The key comes through the in-page
  // hotkey fallback (stores/sideQuestionKey.js); never from Settings, a
  // dialog or a menu over Chat. Another chat opened: the box goes.
  const side = createSideQuestion();
  function sideKey(e) {
    const modal = [...document.querySelectorAll('[aria-modal="true"]')].some((m) => m.getClientRects().length > 0);
    if (modal || e.target?.closest?.('[role="dialog"]:not([data-testid="chat-sideq"]), [role="alertdialog"], [role="menu"]')) return false;
    if (side.open) {
      side.close();
      tick().then(() => chat.inputEl?.focus());
      return true;
    }
    if (chat.activeId == null || chat.page) {
      toast({ title: 'Nothing to ask about yet', description: 'A side question is about the chat open here: start one first.' });
      return true;
    }
    side.show(chat.activeId);
    return true;
  }
  $effect(() => onSideQuestionKey(sideKey));
  $effect(() => {
    const id = chat.activeId;
    const page = chat.page;
    untrack(() => {
      if (side.open && (side.conversation !== id || page)) side.close();
    });
  });
  onDestroy(() => side.close());
  // The thread answering: a turn being written there (any surface's), or a Code chat's own Claude at work.
  const sideBusy = $derived(
    side.conversation != null &&
      ((chat.sending && chat.activeId === side.conversation) || chatStatus.answering.includes(String(side.conversation)) || !!workingDirectly(agents.list, side.conversation))
  );
  function sideKept() {
    chat.reloadActive();
    chat.refreshList();
    tick().then(() => chat.inputEl?.focus());
  }

  // **The browser** (the title bar's button, Ctrl+Shift+B; as Claude Code's):
  // the panel's page tabs — the last page shown, unless its tab was closed,
  // else a new tab — or, with a page tab showing, the panel closed (the pages
  // stay alive behind it).
  function toggleBrowser() {
    if (doc.open && doc.showing === 'page') {
      doc.close();
      return;
    }
    const last = doc.page;
    if (last && !doc.hidden.includes(tabKeyOf(last))) doc.showPage(last);
    else doc.newPage();
  }
  let browserPresses = untrack(() => chatBrowser.presses);
  $effect(() => {
    const n = chatBrowser.presses;
    if (n === browserPresses) return;
    browserPresses = n;
    untrack(toggleBrowser);
  });
  $effect(() => {
    chatBrowser.open = doc.open && doc.showing === 'page';
  });
  onDestroy(() => (chatBrowser.open = false));

  // **The summary** (the title bar's button while a Code chat shows, as the Claude app's): its tab,
  // or the panel closed while it shows.
  let summaryPresses = untrack(() => chatSummary.presses);
  $effect(() => {
    const n = chatSummary.presses;
    if (n === summaryPresses) return;
    summaryPresses = n;
    untrack(() => doc.toggleSummary());
  });
  $effect(() => {
    chatSummary.shown = !!code.current;
    chatSummary.open = doc.open && doc.showing === 'summary';
  });
  onDestroy(() => {
    chatSummary.shown = false;
    chatSummary.open = false;
  });

  // **Threads** (the title bar's button while a Code chat shows, as the Claude app's Projects have
  // a Threads panel beside the project chat): its Threads tab, or the panel closed while it shows.
  let threadsPresses = untrack(() => chatThreads.presses);
  $effect(() => {
    const n = chatThreads.presses;
    if (n === threadsPresses) return;
    threadsPresses = n;
    untrack(() => doc.showThreads(null, { toggle: true }));
  });
  $effect(() => {
    chatThreads.shown = !!code.current && chat.activeId != null && code.parentOf(chat.activeId) == null;
    chatThreads.open = doc.open && doc.showing === 'threads';
  });
  // A thread's result line in the chat opens that thread in the panel.
  $effect(() => {
    const want = chatThreads.want;
    if (want == null) return;
    untrack(() => {
      chatThreads.want = null;
      doc.showThreads(want);
    });
  });
  // How many of the open chat's threads wait on the person (the button's dot), and a thread it
  // just started opens the Threads tab (the panel closed), as the Claude app's panel shows it.
  let threadsSeen = null;
  let threadsSoon = null;
  async function countThreads() {
    const id = chat.activeId;
    if (id == null || !code.current) {
      chatThreads.waiting = 0;
      threadsSeen = null;
      return;
    }
    const rows = await invoke('code_threads_list', { conversation: id }).catch(() => null);
    if (!Array.isArray(rows) || id !== chat.activeId) return;
    chatThreads.waiting = waitingCount(rows);
    const ids = rows.map((t) => t.id);
    if (threadsSeen?.id === id && ids.some((t) => !threadsSeen.ids.includes(t)) && !doc.open) doc.showThreads(null);
    threadsSeen = { id, ids };
  }
  $effect(() => {
    void chat.activeId;
    void code.current;
    untrack(countThreads);
  });
  onMount(() => {
    const later = () => {
      clearTimeout(threadsSoon);
      threadsSoon = setTimeout(countThreads, 400);
    };
    const uns = [listen('yap-code-links', later), listen('yap-agent', later)];
    return () => {
      clearTimeout(threadsSoon);
      uns.forEach((u) => u.then((f) => f()).catch(() => {}));
    };
  });
  onDestroy(() => {
    chatThreads.shown = false;
    chatThreads.open = false;
    chatThreads.waiting = 0;
  });

  // **Outputs** (the title bar's button while a chat is open, beside Summary): the chat's
  // Outputs tab, or the panel closed while it shows.
  let outputsPresses = untrack(() => chatOutputs.presses);
  $effect(() => {
    const n = chatOutputs.presses;
    if (n === outputsPresses) return;
    outputsPresses = n;
    untrack(() => doc.toggleOutputs());
  });
  $effect(() => {
    chatOutputs.shown = chat.activeId != null;
    chatOutputs.open = doc.open && doc.showing === 'outputs';
  });
  onDestroy(() => {
    chatOutputs.shown = false;
    chatOutputs.open = false;
  });

  // **Chat's layout** (chatLayout.svelte.js, the rules chatRoom.js's): the
  // conversation list shown or hidden (its button, Ctrl+B; stepped aside
  // while a panel needs the room, back when it closes), the split between
  // the thread and the panel, and what gives way in a narrow window (the
  // list, then the panel's width, then the panel covering the conversation).
  const layout = createChatLayout(doc);
  const room = $derived(layout.room);
  const cover = $derived(room.cover);
  const narrow = $derived(room.narrow);
  let chatEl = $state(null);
  $effect(() => {
    const el = chatEl;
    if (!el || typeof ResizeObserver === 'undefined') return;
    // The app's rail beside Chat (ControlPanel), measured with it: the two
    // always add up to the same, gliding or not (chatRoom.js).
    const rail = document.querySelector('[data-nav-rail]');
    const measure = () => {
      layout.chatWidth = el.clientWidth;
      layout.railWidth = rail ? Math.round(rail.getBoundingClientRect().width) : 0;
    };
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    if (rail) ro.observe(rail);
    measure();
    return () => ro.disconnect();
  });
  // The split or the list's edge held: a page beside the chat shows a still of itself meanwhile (PageTab.svelte).
  $effect(() => {
    layoutMotion.held = layout.dragging;
  });
  $effect(() => () => (layoutMotion.held = false));

  // The panel's own chunk (DocPanel: documents, pictures, pages, agents),
  // fetched once Chat is idle so a panel opens whole in its first frame —
  // never an empty gap it then pops into (an agent starting, 7 Nov 2026).
  let DocPanel = $state(null);
  let panelLoading = null;
  function loadPanel() {
    panelLoading ??= import('./DocPanel.svelte')
      .then((m) => (DocPanel = m.default))
      .catch(() => (panelLoading = null));
    return panelLoading;
  }
  onMount(() => {
    const idle = window.requestIdleCallback ?? ((f) => setTimeout(f, 300));
    idle(() => loadPanel());
  });
  $effect(() => {
    if (doc.open && !DocPanel) untrack(loadPanel);
  });

  // The split's handle: dragged (the whole of Chat keeps the resize cursor
  // while it's held; Esc puts it back), its keys, a double-click to the default.
  function splitDown(e) {
    if (e.button !== 0) return;
    layout.dragStart();
    e.currentTarget.setPointerCapture?.(e.pointerId);
    e.currentTarget.focus?.({ preventScroll: true });
    e.preventDefault();
  }
  function splitMove(e) {
    if (!layout.dragging || !chatEl) return;
    layout.dragTo(e.clientX, chatEl.getBoundingClientRect().right);
  }
  function splitUp() {
    layout.dragEnd();
  }
  function splitKey(e) {
    if (e.key === 'Escape' && layout.dragging) {
      e.preventDefault();
      e.stopPropagation();
      layout.dragEnd(true);
    } else if (layout.key(e)) e.preventDefault();
  }

  // The list's edge (as the split's): dragged from the list's own left edge
  // (Chat's, or the floating list's), its keys, a double-click to 224 px.
  let listEl = $state(null);
  function edgeDown(e) {
    if (e.button !== 0) return;
    layout.listDragStart();
    e.currentTarget.setPointerCapture?.(e.pointerId);
    e.currentTarget.focus?.({ preventScroll: true });
    e.preventDefault();
  }
  function edgeMove(e) {
    if (!layout.listDragging) return;
    const left = (listEl ?? chatEl)?.getBoundingClientRect().left ?? 0;
    layout.listDragTo(e.clientX, left);
  }
  function edgeUp() {
    layout.listDragEnd();
  }
  function edgeKey(e) {
    if (e.key === 'Escape' && layout.listDragging) {
      e.preventDefault();
      e.stopPropagation();
      layout.listDragEnd(true);
    } else if (layout.listKey(e)) e.preventDefault();
  }

  // B, by its letter or (a page beside the chat's keys come as `yap-page-key`) its key code.
  const isB = (e) => e.key?.toLowerCase() === 'b' || (!e.key && e.keyCode === 66);
  /**
   * Ctrl+U for Upload or add files: a plain chat's, and a Code chat's "Add files or photos" (17 Nov 2026), the focus
   * in Chat itself (never a document, a dialog or Settings).
   */
  const isUploadKey = (e) =>
    (e.ctrlKey || e.metaKey) &&
    !e.shiftKey &&
    !e.altKey &&
    (e.key?.toLowerCase() === 'u' || (!e.key && e.keyCode === 85)) &&
    !e.repeat &&
    !e.defaultPrevented &&
    (plainChat || !!code.current) &&
    !chat.page &&
    !e.target?.closest?.('.ProseMirror, [contenteditable="true"], [role="alertdialog"], [role="dialog"]:not([data-testid="chat-plus-menu"]):not([data-testid="code-plus-menu"])');

  /**
   * Ctrl+B: the list shown or hidden — not where Ctrl+B makes text bold (a
   * document beside the chat, any rich text), nor under a panel covering
   * the conversation.
   */
  function listKey(e) {
    if (e.defaultPrevented || cover) return false;
    if (e.target?.closest?.('.ProseMirror, [contenteditable="true"], [contenteditable=""], .docpart')) return false;
    // (Nor from a dialog or a menu over Chat: Settings, a confirm.)
    if (e.target?.closest?.('[role="dialog"], [role="alertdialog"], [role="menu"]')) return false;
    toggleList();
    return true;
  }

  /**
   * The list's button (either of its places) and Ctrl+B. The focus on the
   * button, or in the list as it goes, moves to the button's other place, so
   * the keyboard never loses its way; anywhere else (the box) it stays.
   */
  async function toggleList() {
    const had = document.activeElement;
    const follow = !had || had === document.body || !!had.closest?.('.convs, .showchats');
    layout.toggle();
    if (!follow) return;
    await tick();
    chatEl?.querySelector(room.listShown ? '[data-testid="chat-list-toggle"]' : '.showchats')?.focus();
  }

  function onKeydown(e) {
    // The list floating over the thread (asked back with no room beside it): Esc puts it aside.
    if (e.key === 'Escape' && room.listFloats && !e.defaultPrevented) {
      const inList = !!document.activeElement?.closest?.('.convs');
      layout.dismissFloating();
      if (inList) tick().then(() => chatEl?.querySelector('.showchats')?.focus());
      return;
    }
    // The document covering the conversation (expanded): Esc puts it back beside it.
    if (e.key === 'Escape' && doc.open && doc.expanded && !narrow && !e.defaultPrevented) {
      doc.expanded = false;
      return;
    }
    if (e.key === 'Escape' && chat.viewing) {
      chat.viewing = null;
      return;
    }
    if (e.key === 'Escape' && chat.plusOpen) {
      chat.plusOpen = false;
      return;
    }
    // A spoken question being listened for (after saying "snip", say): Esc
    // calls it off, as ✕ on the capsule does; the screenshot stays in the box.
    if (e.key === 'Escape' && chat.assistantListening && !e.defaultPrevented) {
      e.preventDefault();
      chat.assistantListening = false;
      invoke('cancel_recording').catch(() => {});
      return;
    }
    if (e.key === 'Escape' && chat.picked.length && !e.defaultPrevented) {
      chat.clearPicked();
      return;
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'n') {
      e.preventDefault();
      // On the Code side: a new code chat in this one's workspace.
      if (code.onCode && (code.current ?? code.workspaces[0])) code.newCodeChat(code.current ?? code.workspaces[0]);
      else chat.newChat();
    } else if (isUploadKey(e)) {
      // Ctrl+U in a plain chat: Upload or add files (the + menu's first row, as the Claude app's) — not a key Yap's
      // in-page shortcuts took first, nor in a document being written (its own Ctrl+U), a dialog or Settings.
      e.preventDefault();
      chat.pickFiles();
    } else if ((e.ctrlKey || e.metaKey) && e.shiftKey && !e.altKey && isB(e) && !e.defaultPrevented && !e.target?.closest?.('.ProseMirror')) {
      // (Not over a document being written: the editor's own keys first.)
      e.preventDefault();
      toggleBrowser();
    } else if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && isB(e) && !e.repeat) {
      // The list's button (Hide / Show your chats).
      if (listKey(e)) e.preventDefault();
    } else if (e.key === 'Escape' && chat.speakingId?.startsWith('chat:')) {
      e.preventDefault();
      chat.stopReading();
    } else if (e.key === 'Escape' && ((chat.sending && chat.streaming) || chat.assistantAnswering) && !e.defaultPrevented) {
      e.preventDefault();
      chat.stopAnswer();
    } else if (e.key === 'Escape' && !e.defaultPrevented && e.target === chat.inputEl && !chat.input.trim() && !chat.attached.length) {
      // In the empty message box while the Code chat's own session works:
      // Stop, as the box's ■ (Composer.svelte) and Claude Code's own Esc.
      const working = workingDirectly(agents.list, chat.activeId);
      if (working) {
        e.preventDefault();
        invoke('agent_stop', { id: working.id }).catch(() => {});
      }
    }
  }

  // Ctrl+V of a picture anywhere in Chat but another text field (a thumbnail
  // or the thread has the focus): into the box too. The box's own paste
  // handled it already when it had the focus.
  function onPaste(e) {
    if (e.defaultPrevented) return;
    if (e.target?.closest?.('input, textarea, [contenteditable="true"], [contenteditable=""]') && e.target !== chat.inputEl) return;
    chat.pasteImage(e);
  }

  onMount(() => {
    chat.refreshList();
    chat.loadVoiceSettings();
    chat.refreshVision();
    chat.refreshLimits();
    // Where file links open (Settings → Yap Code): the editor a link's menu names.
    loadEditors();
    // Opened while the Voice Assistant thinks or speaks: its ■ shows here too
    // (on its question's conversation).
    chat.refreshAssistant();
    setTimeout(() => chat.inputEl?.focus(), 0);
    const uns = [
      // A snip landed while Chat is open (snip.rs).
      listen('yap-snip', (e) => chat.takeSnip(e.payload)),
      // Another Chat model: can it read the screenshot? And what may a
      // question be for it (chat/budget.rs)?
      listen('yap-chat-model-changed', () => {
        chat.refreshVision();
        chat.refreshLimits();
      }),
      // The on-device model's context changed (Give it more room, Settings).
      listen('yap-local-llm-changed', chat.refreshLimits),
      // A long chat's older messages were summarised (chat/compact.rs).
      listen('yap-chat-summary', (e) => chat.onSummary(e.payload)),
      listen('yap-chat-images-deleted', chat.reloadActive),
      // A phone switched a version or retried an answer (Yap Link): one version shown, here too.
      listen('yap-chat-versions', (e) => chat.onVersions(e.payload)),
      // Chats auto-archived, or brought back by its Undo (chat/auto_archive.rs).
      listen('yap-chats-archived', () => chat.refreshList()),
      // The document beside the chat, changed in another window or by Chat's
      // tools (its sections landing), or deleted.
      listen('yap-note-changed', (e) => doc.onNoteChanged(e.payload)),
      listen('yap-note-deleted', (e) => doc.onNoteDeleted(e.payload)),
      // (A thread's reply box beside the chat takes it while its mic is on: ThreadsTab.)
      listen('yap-chat-dictation', (e) => (chatThreads.dictation ? chatThreads.dictation(e.payload) : chat.onChatDictation(e.payload))),
      // The quote over the box, taken by a question asked out loud (or
      // given back: no answer came).
      listen('yap-chat-quote', (e) => chat.onQuote(e.payload)),
      // …and the files in the box (chat/attachments.rs).
      listen('yap-chat-files', (e) => chat.onBoxFiles(e.payload)),
      // Words selected on a page beside the chat, asked about (its menu).
      listen('yap-page-quote', (e) => chat.onPageQuote(e.payload)),
      // A question asked with the assistant shortcut, live (and its card's
      // "Open in Chat").
      listen('yap-assistant-turn', (e) => chat.followAssistant(e.payload)),
      listen('yap-assistant-stream', (e) => chat.followAssistantStream(e.payload)),
      // What a Code chat's own Claude opened in Yap's browser beside the chat (agents/runner.rs).
      listen('yap-agent-shown', (e) => chat.agentShown(e.payload)),
      // The queue: a step beginning takes what waits, a message read ticks ✓✓, a turn's end lets the next go.
      listen('yap-agent', (e) => chat.agentEvent(e.payload)),
      listen('yap-agent-report', (e) => chat.agentReported(e.payload)),
      // A routine ran (chat/routines.rs): its chat in the list, its answer in the thread shown.
      listen('yap-routine-ran', (e) => chat.routineRan(e.payload)),
      // A question asked out loud while Claude works in the Code chat shown: through the same queue (chat/assistant.rs).
      listen('yap-chat-spoken', (e) => chat.spokenWhileWorking(e.payload)),
      // A Code chat's call kept your words and Claude's spoken line in this chat (chat/call/code.rs).
      listen('yap-call-said', (e) => {
        if (e.payload?.keptIn != null && e.payload.keptIn === chat.activeId) chat.reloadActive();
      }),
      // A page's picture for its card, taken once it loaded (chat/pages/thumb.rs).
      listen('yap-page-thumb', (e) => chat.pageThumbTaken(e.payload)),
      // Whether a spoken question is being listened for (Esc calls it off).
      listen('yap-assistant', (e) => {
        chat.assistantListening = e.payload?.phase === 'listening';
        // (Its phase and its question's conversation: its ■ shows there only.)
        chat.assistantPhase = e.payload;
      }),
      listen('yap-voice-replies', (e) => {
        if (typeof e.payload?.on === 'boolean') chat.speakReplies = e.payload.on;
      }),
      listen('yap-voice-volume', (e) => {
        if (Number.isFinite(e.payload?.volume)) chat.voiceVolume = e.payload.volume;
      }),
      // Settings changed "Speak replies" or "When to speak" (or the Chat
      // model, or how long screenshots are kept).
      listen('yap-config-saved', () => {
        loadEditors();
        chat.loadVoiceSettings();
        chat.refreshVision();
        chat.refreshLimits();
      }),
      // Pictures dropped on Chat (Windows' drag and drop: Tauri reports the
      // files' paths) go in the box like a snip (snip/attach.rs).
      getCurrentWebview().onDragDropEvent((event) => {
        const t = event.payload.type;
        // Settings → Memory over Chat takes it as a memory import.
        if (memoryTakesDrops()) {
          chat.dragging = false;
          return;
        }
        if (t === 'enter' || t === 'over') chat.dragging = true;
        else if (t === 'leave') chat.dragging = false;
        else if (t === 'drop') chat.dropFiles(event.payload.paths || []);
      }),
    ];
    return () => uns.forEach((u) => u.then((f) => f()).catch(() => {}));
  });

  // Leaving Chat: its voice stops, and its box no longer has the focus.
  onDestroy(() => {
    chat.close();
    chat.stopReading();
    chat.reportFocus(false);
    chat.reportView(false);
  });

  // A question handed over by another view (the Meetings view's Ask bar):
  // ask it in a new chat.
  $effect(() => {
    const req = chatRequest.pending;
    if (!req) return;
    chatRequest.pending = null;
    untrack(() => {
      // A snip that landed while Chat wasn't open (ControlPanel brought it up).
      if (req.snip) {
        chat.takeSnip(req.snip);
        return;
      }
      if (req.dictated) {
        chat.onChatDictation(req);
        return;
      }
      // A question asked out loud while Chat wasn't open (ControlPanel
      // brought it up): its conversation, as it goes.
      if (req.assistant) {
        chat.followAssistant(req.assistant);
        return;
      }
      // (A plain chat, on the Chat side: never a Code chat's.)
      code.toChat();
      chat.newChat();
      chat.scope = req.scope ?? null;
      chat.input = req.text;
      // A one-tap prompt or a "/" Skill from the Meetings view's Ask bar.
      chat.send(req.skill ? { skill: req.skill } : undefined);
    });
  });
</script>

<svelte:window onkeydown={onKeydown} onpaste={onPaste} />

<div class="chat" class:resizing={layout.dragging} bind:this={chatEl}>
  <!-- The conversation list: hidden by its button (or Ctrl+B), stepped aside
       for a panel in a narrow Chat, floating over the thread when asked back
       with no room beside both; out of reach while a panel covers it. -->
  <div
    class="listslot"
    class:aside={!room.listShown}
    class:floating={room.listFloats}
    inert={cover || !room.listShown || undefined}
    style:--chat-list-w="{room.listWidth}px"
  >
    <ConversationList bind:el={listEl} {chat} {code} ontogglelist={toggleList} />
    <!-- The list's edge: drag it (Esc puts it back), ←/→ (Shift: further),
         Home / End, a double-click back to 224 px. A focusable separator
         is a widget (WAI-ARIA's window splitter). -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex a11y_no_noninteractive_element_interactions -->
    <div
      class="listedge"
      class:held={layout.listDragging}
      role="separator"
      aria-orientation="vertical"
      aria-label="Resize your chats"
      aria-controls="chat-list"
      aria-valuenow={room.listWidth}
      aria-valuemin={LIST_MIN}
      aria-valuemax={room.listMax}
      aria-valuetext={`${room.listWidth} pixels wide`}
      title="Drag to resize · Double-click to reset"
      tabindex="0"
      data-testid="chat-list-edge"
      onpointerenter={() => layoutMotion.near++}
      onpointerdown={edgeDown}
      onpointermove={edgeMove}
      onpointerup={edgeUp}
      onpointercancel={edgeUp}
      onlostpointercapture={edgeUp}
      ondblclick={() => layout.listReset()}
      onkeydown={edgeKey}
    ></div>
  </div>

  <!-- Thread (a press in it puts a floating list aside) -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <section
    class="thread"
    class:withbtn={!room.listShown}
    class:incognito={chat.incognito}
    class:plain={plainChat}
    class:start={startScreen}
    bind:this={threadSection}
    inert={cover || undefined}
    onpointerdown={room.listFloats ? () => layout.dismissFloating() : undefined}
  >
    {#if !room.listShown}
      <!-- The list's button in its other place: the list back. -->
      <button
        type="button"
        class="showchats"
        onclick={toggleList}
        aria-label="Show your chats"
        title="Show your chats · Ctrl+B"
        aria-keyshortcuts="Control+B"
        aria-expanded="false"
        aria-controls="chat-list"
        data-testid="chat-list-show"
      >
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="4" width="18" height="16" rx="2.5" /><path d="M9 4v16" /></svg>
      </button>
    {/if}
    {#if chat.activeId == null && !chat.messages.length && !code?.current && !code?.onCode && !chat.page && !chat.newProject}
      <!-- Incognito (chat/incognito.rs): a new chat's ghost, at the thread's
           top right as the Claude app has it. -->
      <button
        type="button"
        class="ghostbtn"
        class:on={chat.incognito}
        aria-pressed={chat.incognito}
        aria-label="Incognito chat"
        title={chat.incognito ? 'Incognito chat: on' : "Incognito chat: not saved, and memory isn't used"}
        data-testid="chat-incognito"
        onclick={() => chat.setGhost(!chat.incognito)}
      >
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 20V11a7 7 0 0 1 14 0v9l-2.33-1.5L14.33 20 12 18.5 9.67 20l-2.34-1.5z" /><circle cx="9.5" cy="11" r="1" fill="currentColor" stroke="none" /><circle cx="14.5" cy="11" r="1" fill="currentColor" stroke="none" /></svg>
      </button>
    {/if}
    {#if chat.page && !code?.onCode}
      <!-- Projects (chat/projects.rs): the list, or one project's page, in the thread's place. -->
      {#await import('./ProjectsView.svelte') then { default: ProjectsView }}
        <ProjectsView {chat} />
      {/await}
    {:else}
      <ChatThread {chat} {code} {codeMenu} {onopensettings} />
      <Composer {chat} {code} {codeMenu} {onopensettings} {onopenusage} />
      {#if startScreen}
        <!-- The start screen's lower part: the greeting and the box sit a little above the middle. -->
        <div class="startgap chatstart" aria-hidden="true"></div>
      {/if}
      {#if side.open}
        <SideQuestion {side} busy={sideBusy} code={!!code.current} onkept={sideKept} onclose={() => tick().then(() => chat.inputEl?.focus())} />
      {/if}
    {/if}
  </section>

  {#if doc.open}
    {#if !cover}
      <!-- The split: drag it (Esc puts it back), the arrow keys (Shift:
           further; Home / End), a double-click back to the default. A
           focusable separator is a widget (WAI-ARIA's window splitter). -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex a11y_no_noninteractive_element_interactions -->
      <div
        class="split"
        class:held={layout.dragging}
        role="separator"
        aria-orientation="vertical"
        aria-label="Resize the panel"
        aria-controls="chat-panel"
        aria-valuenow={room.panelWidth}
        aria-valuemin={MIN_WIDTH}
        aria-valuemax={room.maxWidth}
        aria-valuetext={`${room.panelWidth} pixels wide`}
        title="Drag to resize · Double-click to reset"
        tabindex="0"
        data-testid="chat-split"
        onpointerenter={() => layoutMotion.near++}
        onpointerdown={splitDown}
        onpointermove={splitMove}
        onpointerup={splitUp}
        onpointercancel={splitUp}
        onlostpointercapture={splitUp}
        ondblclick={() => layout.reset()}
        onkeydown={splitKey}
      ></div>
    {/if}
    <!-- Its width from its first frame, its content faded in once (never with
         reduced motion); the panel's ground while its chunk is on its way. -->
    <div id="chat-panel" class="docslot" class:cover class:ground={!DocPanel} style={cover ? undefined : `width: ${room.panelWidth}px`} data-testid="chat-panel-slot">
      {#if DocPanel}
        <DocPanel {doc} {cover} {narrow} onquote={chat.setQuote} messages={chat.messages} conversationId={chat.activeId} workspace={code.current?.path ?? null} onopenthread={(id) => chat.selectConversation(id)} onvisualprompt={(text, v) => promptFromVisual(chat, text, v, chat.activeId)} />
      {/if}
    </div>
  {/if}
</div>

{#if chat.viewing}
  <!-- A screenshot opened large: a click or Esc closes it; its right-click
       menu copies or saves it. -->
  <ShotViewer img={chat.viewing} onclose={() => (chat.viewing = null)} />
{/if}

<style>
  .chat {
    position: relative;
    flex: 1 1 auto;
    display: flex;
    min-height: 0;
  }
  /* The split held: the resize cursor everywhere, nothing selected on the way. */
  .chat.resizing,
  .chat.resizing :global(*) {
    cursor: col-resize !important;
    user-select: none;
  }
  .listslot.aside {
    display: none;
  }
  .listslot {
    display: contents;
  }
  /* Asked back with no room beside the thread and the panel: over the thread. */
  .listslot.floating {
    position: absolute;
    top: 0;
    bottom: 0;
    left: 0;
    z-index: 4;
    display: flex;
    box-shadow: var(--yap-shadow-menu);
  }
  /* The panel beside the conversation, its width the split's from its first
     frame; its content fades in once as it opens (nothing moves). */
  /* (Its size never comes from what's in it: its width is set, its height the chat's. `contain: size` says so,
     or every word typed or streamed into the chat measured the whole panel again: a turn's 49 files of diffs
     made each keystroke 120 ms, 12 with it. Only size: `strict` would clip a menu that opens out of the panel.) */
  .docslot {
    flex: 0 0 auto;
    display: flex;
    min-width: 0;
    min-height: 0;
    contain: size;
    animation: yap-panel-in 140ms ease-out;
  }
  .docslot.ground {
    background: var(--yap-paper);
    border-left: 1px solid var(--yap-border-subtle);
  }
  @keyframes yap-panel-in {
    from {
      opacity: 0;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .docslot {
      animation: none;
    }
  }
  :global(:root[data-motion='reduced']) .docslot {
    animation: none;
  }
  .docslot > :global(.docpanel) {
    flex: 1 1 auto;
  }
  .docslot.cover {
    position: absolute;
    inset: 0;
    z-index: 5;
  }
  /* The split: a 10 px handle over the panel's edge; its line and grip on
     hover, focus and while it's held. */
  .split {
    flex: 0 0 10px;
    margin: 0 -5px;
    position: relative;
    z-index: 3;
    cursor: col-resize;
    touch-action: none;
  }
  .split::after {
    content: '';
    position: absolute;
    top: 0;
    bottom: 0;
    left: 4px;
    width: 2px;
    background: transparent;
    transition: background var(--yap-dur, 0.15s);
  }
  .split::before {
    content: '';
    position: absolute;
    top: 50%;
    left: 2px;
    z-index: 1;
    width: 6px;
    height: 32px;
    margin-top: -16px;
    border-radius: var(--yap-r-full);
    background: var(--yap-primary-line);
    opacity: 0;
    transition: opacity var(--yap-dur, 0.15s);
  }
  .split:hover::after,
  .split:focus-visible::after,
  .split.held::after {
    background: var(--yap-primary-line);
  }
  .split:hover::before,
  .split:focus-visible::before,
  .split.held::before {
    opacity: 1;
  }
  .split.held::after,
  .split.held::before {
    background: var(--yap-primary);
  }
  .split:focus-visible {
    outline: none;
  }
  /* The list's edge: the split's look, over the list's right border. */
  .listedge {
    flex: 0 0 10px;
    margin: 0 -5px;
    position: relative;
    z-index: 3;
    cursor: col-resize;
    touch-action: none;
  }
  .listedge::after {
    content: '';
    position: absolute;
    top: 0;
    bottom: 0;
    left: 4px;
    width: 2px;
    background: transparent;
    transition: background var(--yap-dur, 0.15s);
  }
  .listedge::before {
    content: '';
    position: absolute;
    top: 50%;
    left: 2px;
    z-index: 1;
    width: 6px;
    height: 32px;
    margin-top: -16px;
    border-radius: var(--yap-r-full);
    background: var(--yap-primary-line);
    opacity: 0;
    transition: opacity var(--yap-dur, 0.15s);
  }
  .listedge:hover::after,
  .listedge:focus-visible::after,
  .listedge.held::after {
    background: var(--yap-primary-line);
  }
  .listedge:hover::before,
  .listedge:focus-visible::before,
  .listedge.held::before {
    opacity: 1;
  }
  .listedge.held::after,
  .listedge.held::before {
    background: var(--yap-primary);
  }
  .listedge:focus-visible {
    outline: none;
  }
  .thread {
    position: relative;
    flex: 1 1 auto;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    padding: 16px 20px;
  }
  /* The list's button over the thread's top left: the thread's own parts
     keep clear of it; the composer keeps its whole width (a narrow thread).
     The messages' column (ChatThread) keeps clear by itself, only as far as
     it needs to: centred in a wide thread, it never moves. */
  .thread.withbtn {
    --thread-clear: 26px;
  }
  .thread.withbtn > :global(:not(.composer):not(.showchats):not(.threadbox):not(.scopeline):not(.chatstart)) {
    margin-left: 26px;
  }
  /* A plain chat's column (app.css --yap-chat-width): the messages, the box and the lines over them, the Claude
     app's proportions. A Code chat and the projects' pages keep --yap-thread-width. */
  .thread.plain {
    --yap-thread-width: var(--yap-chat-width);
  }
  /* The start screen: the room above the box (ChatThread's greeting at its foot) and below it, shared so the box
     sits a little above the middle, as the Claude app's. */
  .startgap {
    flex: 1.25 1 0;
    min-height: 0;
  }
  /* An incognito chat (chat/incognito.rs): a ring round the whole thread,
     as the Claude app's border. */
  .thread.incognito {
    box-shadow: inset 0 0 0 2px var(--yap-fg-80);
    border-radius: var(--yap-r-lg);
  }
  /* A new chat's ghost, at the thread's top right. */
  .ghostbtn {
    position: absolute;
    top: 10px;
    right: 12px;
    z-index: 3;
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    padding: 0;
    border: none;
    border-radius: var(--yap-r);
    background: none;
    color: var(--yap-muted);
    cursor: pointer;
  }
  .ghostbtn svg {
    width: 18px;
    height: 18px;
  }
  .ghostbtn:hover {
    background: var(--yap-s2);
    color: var(--yap-fg);
  }
  .ghostbtn.on {
    background: var(--yap-fg);
    color: var(--yap-bg);
  }
  .ghostbtn:focus-visible {
    outline: 2px solid var(--yap-focus-ring);
    outline-offset: 2px;
  }
  /* The list's button where the list was: as in its head, the same place. */
  .showchats {
    position: absolute;
    top: 10px;
    left: 8px;
    z-index: 3;
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    padding: 0;
    border: none;
    border-radius: var(--yap-r);
    background: none;
    color: var(--yap-muted);
    cursor: pointer;
  }
  .showchats:hover {
    background: var(--yap-s2);
    color: var(--yap-fg);
  }
  .showchats:focus-visible {
    outline: 2px solid var(--yap-focus-ring);
    outline-offset: 1px;
  }
  .showchats svg {
    width: 16px;
    height: 16px;
  }
</style>
