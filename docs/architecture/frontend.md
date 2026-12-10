# Frontend: the main window

The Svelte side's look (theme, window chrome) and the main window: the ControlPanel with its toast system, Home, Insights, Upload, the speech model browser, onboarding and the UI primitives. Other views live with their feature: Notes and Tasks ([notes.md](./notes.md)), Chat ([chat-and-assistant.md](./chat-and-assistant.md)), Meetings and the notepad ([meetings.md](./meetings.md)), Dictionary ([dictionary.md](./dictionary.md)), Integrations ([integrations.md](./integrations.md)), the Yap bar ([yap-bar.md](./yap-bar.md)); Settings is [frontend-settings.md](./frontend-settings.md).

[Architecture index](./README.md) · [CLAUDE.md](../../CLAUDE.md)

## The folder layout (2026-10-24)

`desktop/src/` keeps `main.js` (fonts, the markdown links, mounting), `App.svelte`
(one chunk per window, below) and `app.css` (every token). `desktop/src/lib/` is by
kind, a folder each:

| Folder | What's in it |
|---|---|
| `views/` | The main window: `ControlPanel.svelte` (sidebar, title bar, the Settings modal, toasts) and its views; `help/` the title bar's Help (`HelpMenu`, `ShortcutSheet`, `WhatsNew`) and `MeetingSetup.svelte` the sidebar's "Set up meeting notes". A view with parts of its own has a folder: `home/` (`HomeView`, `homeData.js`), `chat/`, `notes/`, `integrations/` (`IntegrationsView`, `CalendarLinkCard`, `McpLinkCard`), `dictionary/` (`DictionaryView`, `ImportPreview`, `SnippetText` — a snippet's box, formatting bar and preview —, `dictionaryList.js`, `dictionaryFile.js`, `richSnippet.js`), `insights/` (`InsightsView`, `AiUsageCard`; 2026-10-25); the rest are one file (`UploadView`, `MeetingsView`, `TasksView`) |
| `settings/` | The Settings modal: `Settings.svelte`, its pages and every part only Settings uses (the module map: [frontend-settings.md](./frontend-settings.md#the-module-map-split-2026-10-24)) |
| `notepad/` | The meeting notepad window, and its split-screen preview (`SplitPreview.svelte`) |
| `quicknote/` | The quick-note window (2026-10-28, `notes/quick_note.rs`): `QuickNote.svelte` (the note — a page you can format since 2026-10-31, `components/richtext/RichNote` —, saved as typed one save at a time; New note, Open in Notes, Esc; a dictation at the cursor; the in-page hotkeys) and `quickNote.js` (pure: where a dictation goes, the status line). Its icons are the notepad's `NotepadIcon` |
| `onboarding/` | The first-run window |
| `bar/` | The Yap bar window: `Overlay.svelte` (its page) and its cards |
| `doc/` | A Markdown file's window (2026-11-07, `doc-<hash>`, `notes/md_file.rs`): `DocWindow.svelte` (Preview — `components/richtext/RichNote` — or Source, coloured and editable; saved back 600 ms after a change, only while the file is what the page last had; the file on disk looked at every 1.5 s, "Changed on disk · Reload · Keep mine", "Save it here again"; its own title bar with Read aloud — a `doc:` id, which the reading card reads as a note (`stores/speech.svelte.js`) —, Copy, Open folder, its icons the notepad's `NotepadIcon` (folder and speaker added); the in-page hotkeys) and `docFile.js` (pure: what a read of the file means for the page — same, reload, touched, conflict —, the footer's words) |
| `components/` | What more than one window or view draws: `BriefView`, `SpeakerMenu`, `SpeakerCard`, `MeetingJob`, `FailedChunk`, `CallAppIcon`, `CalendarMark`, `LocalContext`, `ConnectCalendarDialog` (the main window's and the setup's calendar step), `MicQuiz` (the setup's mic step, Settings → Dictation), `TypingTest` (the setup's last step, Insights); `richtext/` the rich text editor (2026-10-31: TipTap on ProseMirror, the note kept markdown) Chat's documents and notes edit on — `richEditor.js` (its own chunk), `richMarkdown.js`, `richSchema.js`, `RichToolbar.svelte`, and `RichNote.svelte` (a note's page, its own chunk) with its loader `richtext.svelte.js` ([notes.md](./notes.md#notes-as-pages-you-can-format-componentsrichtext-2026-10-31)) |
| `stores/` | App-wide reactive stores (`*.svelte.js`): `account`, `attention`, `calendar`, `callAppIcons`, `chatRequest`, `meetingAudio`, `meetingDetect`, `meetingSummary`, `memory`, `modelCatalog`, `navRail` (the sidebar collapsed or expanded: the person's, remembered, or Chat's for a panel's room; 2026-11-07), `modelStore`, `speech`, `updates`, `upload`; since 2026-11-07 `claudePlan` (Claude Code on this PC for the plan: `claude_plan_status`, probes at most one per 5 s, Check again always probes, asked again when the window gets the focus back after a sign-in), `claudePlanUsage` (the plan's usage limits and each plan chat's context: `claude_plan_usage`, `yap-claude-plan-usage`; asked only while a ring or the plan card shows them — `watchPlanUsage` —, when it mounts and on the window's focus, at most once a minute) and `agents` (every agent kept in step with `yap-agent`, the permission prompts waiting, the latest report, the bar's Open: [yap-code.md](./yap-code.md#the-agent-tab); started once per window, ControlPanel), `chatStatus` (2026-11-07: each conversation's status dot — working, needs you, new — kept live for the whole main window from Rust's list of the conversations answering, the agents, the ask-first cards and Chat's list; the last answer seen per conversation in this window's storage, `yap.chat.seen`; started by ControlPanel: chat-and-assistant.md "Status dots in Chat's list") |
| `notices/` | Rust's events turned into toasts: `alerts`, `cleanupOffer`, `featureTips`, `meetingCheckIn`, `meetingGuard`, `saveErrors`, `wordSuggestions` |
| `core/` | Helpers and catalogues with no Svelte state of their own: `markdown`, `streaming`, `hotkeys`, `providers` (its ids and short names in `providerIds`), `providerIcons` (which mark a provider or family gets: `modelIcons`), `ppModels`, `speechModels` (the speech-to-text catalogue; `models.js` until 2026-10-24), `modelCatalog`, `latestModels` (Chat's model picker's Latest and More models: the rule), `chatPicker` (Chat's model picker's rows, rail and words from a `ctx`; it and the pure modules it imports are served as they are to Yap Link's phone page, link.md), `effort`, `localContext`, `aiModel`, `aiErrors`, `aiUsage` (the AI usage tracker in words: token counts, costs, the context ring's colour and label, the features' names), `notepadText`, `noteEdits`, `typingSave` (2026-11-16: when typed words are saved — the Notes view's, the notepad's, the quick note's; since 2026-11-18 a summary's Edit box, Chat's documents and a Markdown file's window too: once typing pauses, and at least every 2 s while it goes on; pure), `itemMenus`, `wordDiff`, `appNames`, `appearance`, `brief`, `connections`, `externalLinks`, `ipcShared`, `findWords` (a search's words found again where its result opens: marked with the CSS Custom Highlight API, selected in a text box), `agents` (2026-11-07: Yap Code's screens' words — status, cost lines told apart by how they're paid, lengths of time, steps from a log, the pills by the answer that started an agent, problems with their one button, the Mode's keys; pure), `money` (`dollars`, moved out of `aiModel`: every cost line's dollars, "Your Claude plan · ≈ $0.0042 on the API" / "API key · $0.0042", the way alone when nothing was spent), `planUsage` (2026-11-07: the plan's usage limits in words — a limit's label, "Resets Sat 3:00 AM" in local time, only the time today, the ring's fill and colour by severity, extra usage in the answer's currency, "This chat · 16% of context"; pure), `stickToBottom` (2026-11-07: `followBottom`, a thread that keeps its newest line in view while it grows — a ResizeObserver on its content and scroller — and lets go at the person's scroll up; Chat's thread, chat-and-assistant.md "The thread follows its newest line"; ready for the notepad's Ask sheet, which keeps its own 120 px rule for now), `navRail` (2026-11-07: the sidebar as a rail — its widths, its storage key, ☰'s rule and its key, `Ctrl+\`), `chatStatus` (2026-11-07: Chat's status dots' rules — each conversation's state from the agents, the prompts and cards waiting, the working spells with their 300 ms floor and hold, what's been seen; the strongest of a group; their words; pure) |
| `ui/` | The primitives: rows, switches, selects, buttons, the right-click menu and confirm dialog, toasts; `followEnd.js`, a scroll box that follows its live end as a terminal does (the Agent tab's steps) |

A store, helper or component one area alone uses lives in that area's
folder (`views/chat/chatModels.svelte.js`, `settings/kokoro.svelte.js`,
`onboarding/ModelCard.svelte`); one more areas share goes to
`components/`, `stores/`, `notices/` or `core/`.

**The big views are a folder of parts.** The top component is the window
or the view: it makes the state, follows Rust's events while it's up and
lays out its parts. What the parts share lives in a `*.svelte.js` beside
them, made by the top component each time it's made (views come and go as
the sidebar switches) and handed to the parts: a function returning an
object of getters, setters and actions (`createNotesState`,
`createChatState`, `createSetupState`), or small classes where only a
slice is shared (the notepad's). Each part carries its own styles; what
several draw is in each of them, or — the notepad's tooltips and ink
button — in one shared sheet under the page's class (`notepad/notepad.css`
under `.pad`, as `settings/settings.css` under `.settings-shell`), every
selector weighing what its scoped original did, so the same rule wins.

| Folder | Parts |
|---|---|
| `notepad/` | `Notepad.svelte` — the window: the note shown and the meeting, kept in step with Rust's events and the other windows; the in-page hotkeys; the layout. `NotepadHeader` (back, ⋯, split screen, Share, window buttons), `NotepadTitle`, `NotepadTabs`, `ThoughtsTab` (My thoughts: `components/richtext/RichNote`, the plain box until it loads), `TranscriptTab` + `TranscriptLog` (the timer box, search and copy; the lines), `SummaryTab`, `GenerateSummary` (or the summary's error with Retry), `ConsentLine`, `AskTray` (Stop / Resume, the Ask sheet), `DeleteMeetingDialog`, `NotepadIcon`. What outlasts a tab switch (each tab's body is made again on every switch): `transcriptView.svelte.js`, `summaryEditor.svelte.js`, `consentMessage.svelte.js`; `actions.js` the window's label, copying, Yap's main window; `notepad.css` |
| `views/notes/` | `NotesView.svelte` (the view, its events, the note a call or Tasks asks to open) with `notesState.svelte.js` (the notes and folders, the open note saved as it's typed and kept in step, the recorder, actions, the summary edited in place, the transcript's view, the note's chat); `NoteList` (folders, notes, their menus) with `NoteSearch` (every note by words and meaning, loaded the first time a search is typed), `NoteEditor` (title, tabs, what's being written, My thoughts: `NoteThoughts`, its own chunk, on `components/richtext/RichNote` with Preview / Source, the plain box until it loads) with `NoteMeta` (the chip row), `NoteSummary`, `NoteTranscript`, `NoteChat` and `ActionPicker`; `ActionManager`; `noteFormat.js` |
| `views/chat/` | `ChatView.svelte` (the view, its events and keys) with `chatState.svelte.js` (conversations, sending and the streamed answer — each answer being written an `Answer` of its own conversation, the thread and the composer showing the open one's only, 2026-11-07 —, the Voice Assistant's questions, Snip to Chat, spoken replies, picking several); `ConversationList` (+ `chatLibrary.svelte.js` and `ChatLibraryList`, loaded when shown: the sidebar's search and the archive), `ChatThread` (+ `ActivityLine`: what the turn is doing and its time; with no messages a plain chat's start screen, its greeting from `core/greeting.js`, the box in the middle: chat-and-assistant.md "Chat's start screen") + `ChatMessage` (the bubble, its tool chips folded under it in `ChatSteps` with `chatSteps.js`, sources, ▶ and the model), `Composer` (screenshots and attached files, + — a plain chat's the Claude app's menu: Upload or add files, Skills ›, Connectors ›, Research, Style › with `chatStyles.svelte.js`, their chips in the box: chat-and-assistant.md "A plain chat's + menu" —, the box — several lines since 2026-11-15, a textarea that grows: Enter sends, Shift+Enter a new line, Ctrl+Enter queues; chat-and-assistant.md "The message box is several lines" —, ■ Stop, the model chip); `ModelChip`, `ChatModelPicker`, `ProviderMark`, `chatModels.svelte.js` (its stores and Tauri calls; the rows are `core/chatPicker.js`'s), `chatImages.js` (a screenshot's address, its menu, and where it's drawn: `placed` — the tile, a question's picture, the viewer — at exactly its device pixels, snip.md "How a screenshot looks"), `chatShots.svelte.js` (the box's waiting screenshots, the screen's pixel ratio followed), `ShotViewer.svelte` (a screenshot opened large, a Code chat turn's pictures paged; the shared frame is app.css `.shotframe`), `threadView.svelte.js` (a Code chat's transcript view: Normal, Thinking, Verbose, kept per chat); the panel beside the chat, a workspace since 2026-10-31 (a tab per document and per picture Chat found online: `panelTabs.js`, the row; `PictureTab.svelte` with `pictureZoom.js`, a picture fitted at its device pixels, zoomed and dragged about, its caption and source, ⋯ Copy / Save / Open original; `PicturePills.svelte`, an answer's picture pills, a chunk of its own; chat-and-assistant.md "The panel is a workspace"; since 2026-11-01 a tab per live page too: `PageTab.svelte`, in the panel's chunk, the page's own webview (Rust's) laid over its stage — its place sent in physical pixels, hidden while anything of Yap's covers it —, its bar after Claude Code's browser pane (Back / Forward / Reload, the address across the row: an address or words searched on the person's engine, Ctrl+L; its buttons — a Code chat's Dev servers, `ServersMenu.svelte`, Open in <browser>, expand, ✕ (Save a shot gone, 14 Nov 2026) — in the panel's tab row, together at its right end, PageTab's `actions` snippet drawn by DocPanel's `rowActions`, 14 Nov 2026; the chat's Outputs and a Code chat's Summary the title bar's buttons, `stores/chatOutputs.svelte.js` and `stores/chatSummary.svelte.js`, 15 Nov 2026), a new tab from the row's + (a Code chat's dev servers listed on it, ▶ to start one); no footer under the page (14 Nov 2026); the address row's arrow, Select an element or annotate (Ctrl+Shift+S): a compact toolbar at the page's foot, a picked element's chip in the box (`ElementChip.svelte`, `stores/pickedElements.svelte.js`, `core/selectedElements.js` for a sent question's chips), the pen, shapes and words on a still (`PageAnnotate.svelte`) (Ctrl+T: `chatDoc.svelte.js` `newPage`, `pageNow`), and the title bar's browser button while Chat shows (Ctrl+Shift+B: `stores/chatBrowser.svelte.js`, ChatView's `toggleBrowser`); `PageCards.svelte` and `BrowserOffers.svelte`, an answer's page cards (the page's picture, its title, Open and ⋯, 14 Nov 2026) and its "Open … in Brave" buttons, small chunks of their own; `stores/browserName.svelte.js`, the browser's name for every "Open in …"; chat-and-assistant.md "Pages beside the chat"); the document beside the chat (2026-10-30; two views 2026-10-31): `DocPanel.svelte` (its own chunk, loaded the first time a document or picture opens: the row of tabs, the title, Undo, Preview / Source, expand, ⋯ — Find, Copy as Markdown, Export as Markdown…, Open in Notes —, ✕; the page, or the coloured Source under its text box; find; the selection's "Ask about this" / "Change this…"; a landed change marked; stream-in 2026-10-31: a section flowing in line by line under the "Chat" caret, the sections still to write as grey intent lines) with `chatDoc.svelte.js` (made by `chatState`: the document shown, the sections on their way to the page — `live`, `settled`, `release` —, the view, the Source box's merged saves, each document's scroll per view, the split's width), `docSections.js` (a section's lines, shared), `docStream.js` and `docPieces.js` (the panel's chunk, no Svelte state: the text shown in pieces and the pace a section flows in at; the page cut at its sections, drawn a piece at a time, and the caret), the page you can edit (stage 2, 2026-10-31; shared with notes the same day, `components/richtext/`): `RichToolbar.svelte` (text style, code, table, checklist, + insert) over `richEditor.js` (TipTap 3 on ProseMirror, its own chunk imported the first time Preview is editable: the editor on the page's `.docmd`, loading the note's markdown by the blocks that differ, the toolbar's commands, a selection's lines) with `richSchema.js` (its nodes and marks, each knowing how it was written) and `richMarkdown.js` (markdown in and out, exactly: a block as it was read written as its own lines, a changed one afresh and checked), `docTools.js` (the panel's chunk: copy, export, a block's lines in the note), `core/markdownSource.js` (Source's colours: spans that add no character), the split and the room in `ChatView` with `chatLayout.svelte.js` (2026-11-07: the list's own button — Hide your chats · Ctrl+B, at the list's top left and the thread's, remembered —, the split's drag, keys and double-click) over `chatRoom.js` (pure: what gives way first — the list, the panel's width, the panel covering —, the widths; chat-and-assistant.md "The split"), DocPanel's chunk fetched once Chat is idle so a panel opens whole, the pill and a question's quote in `ChatMessage`, the quote over the box in `Composer` (`chatState`'s `quote`, sent as `chat_send`'s `selection`); the plan's usage ring (2026-11-07, `PlanUsageRing.svelte`, in `ModelChip` on your Claude plan where Manage usage was: the Claude desktop app's ring and its "Plan usage limits" popover — hover or click; Esc —, rows from `components/PlanUsageRows.svelte`, extra usage, how full this chat is, See all →; `ContextRing` hides on the plan; [ai-models.md](./ai-models.md#plan-usage-limits-2026-11-07)); Agents (2026-11-07, [yap-code.md](./yap-code.md#the-agent-tab)): Code chats (`codeChats.svelte.js`, made by `ChatView` beside `chatState`, which it gives the list's grouping — `chatState`'s `groupBy` — and a new chat's workspace — `newChatFolder`, `chat_send`'s `codeFolder`; `ChatSideSwitch` at the top of `ConversationList`, the Code side grouped by workspace; `WorkspacePicker`; `CodeChips` — the workspace chip and the Mode chip, first in `Composer`'s foot —; `CodeEdge` with `codeChat.css`, the look on `--yap-code*` tokens; `CodeEmpty`, an empty Code chat's greeting in `ChatThread`; `core/codeChats.js`, pure), `ModeChip` (beside the workspace chip, in Code chats only; kept mounted, hidden, in a plain chat; with `plain`, a plain chat's permissions chip, Ask or Bypass, 8 Dec 2026: chat-and-assistant.md "Chat's permissions"), `AgentTab` (an `agent` tab kind in `chatDoc.svelte.js` and `DocPanel`, `agentKey` "agent:<id>"; its face `AgentPanel` since 2026-11-08 — its turns as rows in groups with their totals, after savvy-progress's agents panel, the maths in `core/agentPanel.js` —, a row's Open its timeline; with `AgentTimeline`, its steps and what Claude Code says between them, following the live end with `ui/followEnd.js`, and `AgentFiles`, the files changed opening to their diffs), `AgentPills`, `AgentReportCard` (an `agentReport` message), `AgentConfirm` (in `PageConfirm`'s chunk), `AgentApprove`, `RunningAgents` (above `ConversationList`); `AgentTodoCard` (a Code chat's turn's to-do list under its pill), `AgentPills`, `AgentReportCard` and `AgentApprove` are small chunks of their own; `StatusDot` (2026-11-07: a row's status dot in `ConversationList`, a folded workspace's, the side not shown's on `ChatSideSwitch`, and the rail's Chat in `ControlPanel`; chat-and-assistant.md "Status dots in Chat's list"); the sheet view (2026-11-15, `SheetTab.svelte` with `sheetView.js`, in the panel's chunk: a `sheet` tab kind in `chatDoc.svelte.js`, `showSheet({src, name})`, `sheetKey`; a workbook drawn as Excel draws it, read only, live while a Code chat's file changes — below, "The sheet view"; chat-and-assistant.md "Spreadsheets") |
| `onboarding/` | `Onboarding.svelte` (the dots, the step shown, the footer, the in-page hotkey, the "Connect your calendar" dialog) with `setupState.svelte.js` (every step's state and this showing's steps, `steps` / `stepId`, the config this window changed, its raw event subscriptions, `listen` for its components); `StepHeader`, `ModelStep` (+ `ModelCard`), `LanguageStep`, `MicStep`, `CleanupStep`, `CalendarStep`, `TrayStep`, `TryStep`, `TypingStep`; `cleanupProviders.js` |

An answer's tool chips (2026-10-31, `ChatSteps.svelte`) fold into one
line under it ("Searched the web 3 times, read 2 pages ▸",
`chatSteps.js` `stepsSummary`) that opens to them, one a line with its
mark: a globe for the web, a calendar, a document mark for a document's
("Started "Build" (3 sections)", "Wrote 3 sections in …", the rich tools'
"Changed a table in …"; `chatSteps.js` `DOC_CHIP`), a shield for an
action refused after the web. While an answer comes, `ActivityLine.svelte`
at the thread's foot says what's under way and for how long
(chat-and-assistant.md, `chat/activity.rs`). Until then a tool's own chip
was a full-width row 30 px tall (`.toolchip.tool`) over the answer.

**The sheet view** (2026-11-15, `views/chat/SheetTab.svelte`, its sums in
`sheetView.js` — pure, so `chat-sheets.spec.js` checks them without the
app): one scrolling box (`.sgrid`) holding a canvas the sheet's full size,
and four layers on it: the cells that scroll (absolutely placed), and three
`position: sticky` layers of no size of their own — the frozen rows and the
column letters (stuck at the top), the frozen columns and the row numbers
(stuck at the left), and the corner (both) —, each with an opaque band
under it. The browser scrolls it all itself: no scroll handler moves
anything, so nothing lags a frame behind. Only what's in view is drawn
(`inView`: binary search over `gridOf`'s running totals of the heights and
widths, eight rows either side); the rows come from Rust a block of 200 at
a time as they come into view (`sheet_rows`), the window's rows and columns
kept only when they change, so a scroll within them re-renders nothing.
Each style's CSS is made once a workbook (`styleCss`, `bordersCss`); a
border box is drawn over its left and top neighbours' last pixels (`.sb`),
so a line two cells share is one line; a text's overflow is measured
(a canvas's `measureText`) and runs on as far as it needs (`spillOf`,
`spillNeeded`), a mask hiding the grid lines under it. Its colours:
`--sheet-*` on `--yap-paper-*` tokens; a file's own colours as it gives
them; Excel's "Automatic" text is `--sheet-ink`.

**Find** is one bar everywhere (`components/SummaryFind.svelte`: a
summary's Ctrl+F, and Chat's document panel with `label`): every match lit
with the CSS Custom Highlight API, found across the text's pieces (a match
spanning **bold**, or Source's colour spans), so the rendered HTML is never
changed. **`renderMarkdown(…, {lines: true})`** puts `data-line="a-b"` (the
block's source lines) on each top-level block (DOMPurify keeps only that
shape): the document panel maps a selection back to the markdown with it.

**The main window's chunk** (`ControlPanel`) is 154 kB since 2026-11-08
(179 kB on 2026-11-01; 222 kB by 2026-11-08, over its budget, before the
search index and Yap Code's words left it: "One chunk per window", below),
under a budget of its own (200 kB: `vite.config.js`' `mainChunkBudget`
warns past it; Vite's `chunkSizeWarningLimit`, 450 kB, is every other
chunk's, the page editor's the biggest): Chat, Notes and every Settings
page are chunks of their own ("One chunk per window", below). Chat's
parts are in Chat's chunk (`ChatView`, 124 kB): the document panel
itself loads on demand (`{#await import('./DocPanel.svelte')}`, with its
own `docTools.js`, `docStream.js`, `docPieces.js` and
`core/markdownSource.js`), its state, the quote and the pill load with
Chat (the stream-in's pace lives in the panel for that: Chat's chunk
keeps only what's on its way). Until 2026-11-01 Chat was in the main
chunk, held near 720 kB (`chunkSizeWarningLimit` 700 until Chat's
documents on 2026-10-30 took it to 708; 715 since the panel's two views,
a selection's quote and find across a text's pieces took it to 712 on
2026-10-31; 725 since Chat's activity line, its folded steps and Sources
row, and each model's effort on the chip and in Settings took it to 722
the same day, the picker's part in the picker's own chunk), and the
sizes below are the main chunk's then. The page's editor is a chunk of its own on
top (`components/richtext/richEditor.js` with TipTap and ProseMirror, 435 kB
/ 135 kB gzipped), imported the first time Preview is editable: the panel
(23.8 kB, its toolbar in `RichToolbar`'s chunk, 5.8 kB) opens on the drawn
page and swaps the editor in. **Notes' page** (2026-10-31: My thoughts, the
notepad's, the quick note's) is the same editor in `RichNote`'s chunk (5.2
kB with its CSS on top; the Notes view's own `NoteThoughts`, 2.1 kB),
imported the first time a window shows a note to edit, the note's plain
box standing in until then: the main chunk keeps only that box and the
switch to the page (+0.8 kB: 738.0 → 738.8 kB on 2026-10-31, most of it Vite's
preload lists naming two small chunks Rollup now cuts out — `SummaryFind`
from `streaming`, Svelte's `html` helper from `markdown` — as RichNote
shares them; the main window's first load +1.6 kB gzipped in all, the Yap
bar's +0.2 kB, nothing of the editor's). The main chunk was already over
the 725 kB warning before notes' page. **The panel as a workspace**
(2026-10-31, find and show: a tab per document and picture, the picture
tab with zoom and pan) put its row (`panelTabs.js`), the picture tab
(`PictureTab.svelte`) and its zoom maths (`pictureZoom.js`) in the panel's
chunk (23.8 → 41.5 kB; its CSS 15.4 → 21.8 kB) and an answer's picture
pills in a chunk of their own (`PicturePills.svelte`, 2.0 kB + 0.9 kB CSS,
loaded for an answer that has some); the main chunk keeps only what must
be there before the panel loads — which picture shows, the tabs closed,
the `picture` event, the pills' place — +2.6 kB (775.4 → 778.0 kB, gzipped +0.8; its CSS
unchanged). **Pages beside the chat** (2026-11-01) put the Page tab
(`PageTab.svelte`) in the panel's chunk (41.5 → 50.2 kB; CSS 21.8 → 25.0
kB), an answer's page pills and browser buttons in chunks of their own
(`PageCards.svelte` 1.3 kB, `BrowserOffers.svelte` 1.6 kB) and Settings'
"Open links in" in its own (`OpenLinksIn.svelte` 2.1 kB); the main chunk
keeps the `page` / `offer` events, which page shows, the quote from a page,
the Sources row's right-click menu, the browser's name and the page's keys
for the hotkey fallback — +5.6 kB (778.2 → 783.8 kB, gzipped +2.1; its CSS
unchanged).

## Look and the main window

- **Theme (2026-07-09)** — the main window is **warm-light, Wispr-Flow-inspired**:
  every token lives in `desktop/src/app.css` (`--yap-*`: paper surfaces w/ white cards,
  warm ink text, ONE amber accent reserved for keycap chips / active states /
  toggles, **ink** filled buttons via `--yap-ink*`, serif display numerals via
  `--yap-font-display`, light shadow tokens). Typefaces = **the exact pair Wispr Flow
  ships** (identified from its install at
  `%LOCALAPPDATA%\WisprFlow\app-*\resources\assets\fonts`; both OFL/Google
  Fonts, bundled via `@fontsource-variable/*` imports in main.js): **Figtree**
  = UI sans (Segoe UI fallback), **EB Garamond** (+italic) =
  `--yap-font-display` (hero headlines, stat numerals, Settings page titles).
  The meeting notepad's layout tokens, **`--yap-paper-*`** (paper, ink,
  text-2, muted, faint, date, rule, s1, s2, s2-strong, ring, danger, snag,
  band — the connect dialog's sand) + `--yap-live`/`--yap-live-strong`,
  `--yap-ease-spring` and the popover/dialog/sheet shadows: Wispr's measured
  roles (2026-10-05), set to **Yap's own palette** since 2026-10-06 (warm
  paper and ink, an amber focus ring, burnt-orange "live", recording-red
  Stop/Resume); the Meetings view's grey card, Take notes pill and the
  "Connect your calendar" dialog use them too. **What needs doing** (`lib/stores/attention.svelte.js`):
  Settings keeps real needs-action items live (`followAttention`) (update available / no STT model /
  cleanup on a cloud provider with no key) into a shared runes store; they're
  counted in **one place**, the title bar's **bell** (its count, its name
  "Notifications (1)", and its list naming each item, a click opening the
  Settings page that fixes it); inside Settings the matching nav rows show
  which page. (Until 2026-10-22 the sidebar's Settings row repeated the
  bell's count: "1" and "1" for one item.) **Onboarding is warm-light too** (2026-07-09
  redesign: same tokens as the main window, serif display headlines, ink CTA,
  brand icons on the model cards via `providerIcons.js`). Since 2026-10-22
  there's a **warm dark theme** too (below): every token has a dark value in
  `:root[data-yap-theme='dark']`, and no component hard-codes a surface or
  text colour. **Brand mark** (2026-07-09):
  `desktop/src/assets/yap-logo.svg` — warm-ink rounded badge, amber yapping mouth,
  cream soundwaves (replaced the old blue `yap-icon.png` in the title bar +
  onboarding; `desktop/src-tauri/icons/*` regenerated from it via `npx tauri icon`).
- **The theme** — Settings → General → Appearance → **Theme**: System (the
  default: Windows' app mode, followed live) / Light / Dark; details in
  [The dark theme](#the-dark-theme-2026-10-22) below.
- **Reading text and Motion (2026-10-22, Settings → General → Appearance;
  after Claude desktop's own Appearance settings, in free fonts)** —
  `lib/core/appearance.js` marks `<html>` in **every** window (App.svelte calls
  `initAppearance()`: `get_config` now, again on every `yap-config-saved`,
  and when `prefers-reduced-motion` changes; Settings also applies its own
  copy at once, before the 400 ms auto-save) with `data-reading-font`,
  `data-reading-size` and `data-motion`, and app.css turns them into
  tokens: **`--yap-font-reading`** (Default = Figtree, Sans = **Geist**,
  Serif = **Literata**, System = Segoe UI Variable / Segoe UI,
  **OpenDyslexic**), **`--yap-reading-step`** (Text size: Small 0.92 /
  Default 1 / Large 1.12 / Larger 1.25), **`--yap-reading-fit`** (each
  font's own size evened out by its measured x-height: Geist 0.95,
  OpenDyslexic 0.9, the rest 1), `--yap-reading-scale` = step × fit and
  **`--yap-reading-leading`** (OpenDyslexic 1.08). Only the **reading
  text** uses them, each view multiplying its own base size and line height
  (`font-size: calc(12.5px * var(--yap-reading-scale))`): Chat's messages
  and answers (`.cbubble`, tables included), Notes' content (`textarea.raw`),
  its Summary tab (`.rendered`), its transcript lines (`.bubble p`, not
  the speaker labels) and per-note Ask thread, the meeting notepad's My
  thoughts, Transcript bubbles, Summary (its display-serif section headings
  keep EB Garamond, scaled by the step) and "AI notes so far", and the Ask
  sheet's questions and answers (`.mq`, `.mabody`). Never the sidebar,
  buttons, menus, chips or titles. Code stays monospace, scaled by the step
  alone (`pre.md-code code` in app.css, the views' inline `code`). **Fonts**
  are bundled, never fetched (`main.js`: `@fontsource-variable/geist`,
  `@fontsource-variable/literata` `wght` + `wght-italic`; OpenDyslexic's
  regular, bold and italic woff2 from `@fontsource/opendyslexic` as
  `@font-face` rules in app.css, skipping the package's duplicate .woff
  files); `font-display: swap`, and WebView2 loads a font's files only once
  some text uses it (and only the scripts' subsets it shows). All are
  **SIL OFL 1.1**: Geist © The Geist Project Authors (Vercel), Literata ©
  The Literata Project Authors (TypeTogether for Google), OpenDyslexic ©
  Abbie Gonzalez (Reserved Font Name "OpenDyslexic"; used unmodified);
  each package's LICENSE ships in `node_modules`, and the woff2 files carry
  their copyright and licence in their name tables (no separate
  third-party notices file in the repo; Figtree and EB Garamond are
  credited the same way). Literata was picked over **Source Serif 4** and
  **Newsreader** (all OFL) from a side-by-side at 12.5–18 px: the most
  readable at body size (x-height 0.51 em, sturdy serifs, a distinct I / l
  / 1), where Newsreader (0.44 em) thins out. The picker (`ui/Select`'s
  per-option `style`) draws each name in its own font, the closed box too,
  and a preview line under it shows the reading text as it'll look.
  **Motion**: Reduced (or System while Windows' "Animation effects" is
  off) stops every transition and animation with one `!important` rule in
  app.css (`:root[data-motion='reduced'] *`), except what says something is
  under way or how long is left: `.spin`, `.spinner`, `.progress`,
  `.drain`, `.run-down`, `.undoline > span` and anything marked
  `data-keep-motion`. The Yap bar's Svelte transitions (`fade`, `scale`,
  `flip`, which run as Web Animations that CSS can't stop) take
  `motionMs(ms)` = 0 while reduced. `desktop/e2e/appearance.spec.js`.
  A page that animates only while it's seen asks
  `stores/windowShown.svelte.js` (the window shown and not minimised, asked
  on focus changes and every 2 s while followed: WebView2 says "visible" for
  a hidden window) — the Agent panel's crew (`views/chat/crew/`, its colours
  the `--yap-crew-*` tokens in app.css, light and dark) pauses with it.
- **Custom window chrome (2026-07-09)** — the settings window is **undecorated**
  (`decorations: false` in tauri.conf.json): ControlPanel draws a 40px
  `data-tauri-drag-region` title bar (brand left; min / max-restore / close
  right, Win11-style hover incl. red close) over the warm frame, Wispr-style.
  Buttons use `getCurrentWindow()` (capability grants: minimize,
  toggle-maximize, is-maximized, close in `capabilities/default.json`);
  close still routes through hide-on-close; double-click on the drag region
  toggles maximize (Tauri built-in). Trade-off: the native snap-layout flyout
  on hover-over-maximize is gone (Win+arrows still snap).
- **Help (2026-10-29, `lib/views/help/`)** — a "?" in the title bar
  beside the bell (`HelpMenu.svelte`, the bell's look and tooltip; a
  `menu` with ↑/↓/Home/End, Esc or a click outside closes it and the focus
  goes back to "?"): **Keyboard shortcuts** (also **Ctrl+/** anywhere in
  the main window, again to close: `ShortcutSheet.svelte`, loaded on first
  use — every global shortcut from `shortcut_sheet`, shell/help.rs, in the
  input hook's order, named here with what it does — Dictate's line
  following the recording mode — or by the hook's own name for one this
  page doesn't know yet, its keys as amber keycaps, more keys beside it,
  "Not set"; then the transforms' and the language shortcuts' keys and the
  keys inside Yap's window; "Change them in Settings" → Shortcuts; a
  dialog: Esc, ✕, the scrim), **Microphone help** (Settings → Dictation at
  the mic quiz, `dictation#mic-quiz`), **Languages** (`dictation#languages`),
  **Report a problem** (`about#report`), **What's new** (below) and
  **GitHub**. `help.spec.js`.
- **What's new (10 Dec 2026, `lib/views/help/WhatsNew.svelte`)** — this
  version's patch notes, a game's patch-notes screen (the maintainer: "a game
  type changelog screen … every update gets this screen … when you boot up
  the app it shows What's new", "places for pictures"). **The entries** are
  Markdown files in `lib/whatsNew/entries/` (front matter `pr`, `date`,
  `kind` new | improved | fixed, `title`, optional `image` from
  `src/assets/whats-new/` and `caption`; a short paragraph), bundled with the
  build by `lib/whatsNew/index.js` (`import.meta.glob`): nothing fetched.
  **Every PR people would notice adds one** (a PR may add several), in
  plain words for the person, not the code. `core/patchNotes.js` reads,
  sorts (newest day, then pull request), groups by day and counts them, and
  draws **the release's own waveform** (`waveBars`: bar heights from the
  version string, the same version the same shape) — the hero's one bold
  thing, on the feature band in the recording orange, rising once as it
  opens (still under Reduced motion), the version over it in the display
  serif ("0.2.1", "Nightly build 193"). Entries by day, each with its kind's
  dot and left rule (New `--yap-success`, Improved `--yap-status-new`, Fixed
  `--yap-warning`), its picture and caption; filters by kind with counts;
  an update waiting says so with Restart to update and its notes folded
  ("What's in X", drawn as About's: `use:markdownVisuals`); Every change on
  GitHub; Got it, Esc, ✕ or the scrim close it. **When**: Help → What's new
  and Settings → About → Learn more → What's new show every entry; after an
  update restart (`stores/updates.svelte.js` `announce`, News allowed) it
  opens by itself with the entries after the newest pull request this PC
  has seen (`stores/patchNotes.svelte.js`, kept in the window's storage when
  it closes) — nothing new: the "Updated to X" toast, its What's new the
  screen. `whats-new.spec.js` (`e2e_update_updated_from` pretends an update
  restart), `update-notes-visuals.spec.js` (the waiting update's notes).
- **"Set up meeting notes" (2026-10-29, `lib/views/MeetingSetup.svelte`)**
  — a small card in the sidebar above Settings (Wispr Flow's "Set up
  Notetaker", by behaviour): Connect a calendar (the dialog, over
  Meetings), Record your first meeting ("or try one now": Meetings, whose
  Take notes starts one), Add Yap to an AI app (Settings → AI apps (MCP)),
  each ticked by itself (`meeting_setup_status`, asked again as the view
  changes, a calendar connects, a meeting ends or the window comes back to
  the front) with a three-step bar; ✕ dismisses it for good; all done, it
  goes; under 700 px of window it's left out. `meeting-setup.spec.js`.
- **The sidebar as a rail (2026-11-07; the maintainer, in Chat's Code side
  full screen: "hide the left-hand side stuff… more space for the code and
  the thread")** — `core/navRail.js` (pure: its widths, its storage key, the
  toggle's rule, its key) and `stores/navRail.svelte.js` (its state): **☰**
  at the sidebar's top and **`Ctrl+\`** (Notion's and Figma's sidebar key;
  free in the in-page hotkey fallback, which goes first, and in every
  editor's keymap; a page beside the chat's key code 220 too; not from
  Settings, a dialog or a menu; on the shortcut sheet) collapse it from
  220 px to a 56 px rail of icons, in every view, after Windows'
  NavigationView. Each icon's name (☰'s with its key) is a dark tooltip
  beside it, on a hover after a beat or on the keyboard's focus, only while
  it's narrow; a hover never opens it (click only). Settings and the
  account stay at its foot as icons; the bell's count stays on the title
  bar; "Set up meeting notes" becomes one icon with what's left as its
  badge, which expands the rail. Every icon's centre is 28 px from the
  window's edge both ways, so only the width moves: one 180 ms glide when
  the person toggles it (labels clipped and faded; none with motion
  reduced, app.css's rule), the person's choice remembered in this
  window's storage (`yapNavCollapsed`; expanded on a first run). Chat
  narrows it by itself while a panel needs the room (`chatRoom.js`
  `railAuto`, chat-and-assistant.md "The split"): the same narrow state ☰
  shows, landing in the panel's own frame (never gliding), never
  remembered, given back when the panel closes or Chat goes; ☰ meanwhile
  keeps it open for that panel (`keptOpen`). `main-layout.spec.js`.
  **Chat's icon carries a status dot** (`stores/chatStatus.svelte.js`,
  2026-11-07): amber while any chat needs you, from every view; a soft
  pulse (Yap's accent; steady with motion reduced) while a chat works and
  another view shows; its tooltip "Chat · Needs you" / "Chat · Working",
  its words beside the button for a screen reader (`aria-describedby`), so
  its name stays "Chat".
- **`lib/views/ControlPanel.svelte`** — the **main window** (window label is still
  `settings`, historic): an OpenWhispr-style control panel — slim sidebar
  (**Home / Insights / Chat / Notes / Meetings / Tasks / Upload / Dictionary / Integrations**;
  a rail of icons when collapsed, above) + **Settings as a modal
  overlay** (cogwheel). `Settings.svelte` renders `embedded` inside the modal
  and stays **always mounted** so its in-window hotkey fallback + auto-save run
  for the window's lifetime (the shell and its modules:
  [frontend-settings.md](./frontend-settings.md#the-module-map-split-2026-10-24)). App-wide **toast notification system**
  (`ui/toast.svelte.js` + `ui/ToastHost.svelte`, OpenWhispr timer logic in
  **Wispr-Flow card styling** since 2026-07-09): dark rounded card with a
  per-variant category chip (Tip/Done/Error, override via `chip`; `icon:
  'update'`), always-visible circular ✕, optional light **action button**
  bottom-right (`action: { label, onClick, keepOpen? }` — Wispr's "Open
  Settings") + a quiet `secondary` ("Later") + a small `tertiary` text link on
  its own line under them ("Don't ask for Teams"), hover-pause, `onClose` (✕) /
  `onExpire` (timer ran out, or waited too long) callbacks, copyable mono
  error boxes, progress hairlines (`duration <= 0` sticky), plus a
  determinate `progress` bar, a `busy` chip spinner and an `expand` "What's
  new" toggle that unfolds markdown in the card (its maths, diagrams and
  pictures drawn by `ui/markdownVisuals.js` on the card's dark colours, 16
  Nov 2026: notes.md "Maths, diagrams, diffs and pictures"); `updateToast(id, patch)`
  changes a toast in place (on screen or waiting); `isToastLive` = not
  closed. It runs **Yap's notice policy** (`ui/noticePolicy.js`, the page's
  half of `notices/policy.rs`): every toast has a `kind` (prompt | offer | alert |
  update | info | warning | tip — what Yap says by itself — or error | done —
  the answer to a click; by default from the variant) and two lanes, **one
  notice + one answer on screen**, the rest queued (higher priority first,
  then oldest; a question pushes a tip back unless hovered; an `offer` —
  "Started by mistake?" — or the update gives way to its equals and comes
  back); tips/notices/updates held while a dictation records (`yap-state`,
  + 1.5 s), the update also while a meeting records; a tip waits ≤ 30 s and
  a notice ≤ 60 s unseen, then is dropped (`onExpire`); the same toast again
  (kind + text, or `key`) refreshes the one up instead of stacking; a
  `warning` doesn't repeat within 10 min. Default times: done 3 s, info 6 s,
  error 6 s, alert / tip 10 s, warning 12 s, prompts until answered. Success
  toasts only where nothing else shows it (copy from a menu, a file saved,
  a note moved, "Added to Claude" with its restart step, "Won't ask about
  Teams", "Updated to X", sign-in); a state the screen already shows gets
  none (recording / paused / ended, an action run, a switch flipped, a row
  gone, the transcript's copy ✓). **Never over a message box** (16 Nov
  2026, `ui/toastClear.js`; the stack sat on Chat's Send and Yap Lab had to
  close toasts to reach it): a box marks itself `use:keepClear` — Chat's
  composer (its chips row too), the side question, an edit in place, the
  notepad's Ask row — and the stack rises above every marked box under its
  column (`placeToasts`, pure: as Material's snackbars rise above a bottom
  bar), or goes to the window's top (`--yap-toast-top`, 56px) when there's no
  room above it; a box clear of the column (a wide window's centred
  composer) moves nothing, and the window's own corner
  (`--yap-toast-bottom` / `--yap-toast-right`) is never lowered. Measured as
  a box comes, goes or resizes, as the window does, and every 250 ms while a
  toast is up (a panel opening moves the composer without resizing it);
  cards are at most the window's width less its gutters. e2e:
  `toast-placement.spec.js`. Mounted in ControlPanel (and the notepad)
  and wired to action runs, uploads, clipboard copies, backend `yap-error`
  events (kind `alert`; a dictation's own errors are the overlay's only,
  `yap-dictation-error`), push-to-talk coaching (`yap-hint` → a 10 s Tip
  toast, kind `tip`, `{key}` named by `fillHotkey`), **word suggestions**
  (`wordSuggestions.js` — dictionary/learn.rs's `yap-word-suggestion`: "Add
  “Kubernetes” to your dictionary? Yap heard “cube and eighties”." with Add /
  Not now / a "Don't suggest this" link, chip Dictionary, `icon:
  'dictionary'`, 30 s; ✕ = Not now; after Add "“Kubernetes” is in your
  dictionary" + Open Dictionary), **snippet suggestions**
  (`snippetSuggestions.js` — dictionary/snippet_offer.rs's
  `yap-snippet-suggestion`: "Type that often? Save it as a snippet" with Save
  snippet / Not now / "Don't suggest this again", chip Dictionary, 30 s; ✕ =
  Not now; after Save "Snippet saved" + Open Dictionary), **company folder
  offers** (`companyFolders.js` — calendar/filing/companies.rs's
  `yap-company-folder-offer`: "File every meeting with example.com in
  Clients? (3 past ones too)" with Yes / Just this one / "Never for
  example.com", chip Folders, 30 s; ✕ = Just this one; after Yes "Meetings
  with example.com go in Clients · Moved 3 past meetings to Clients too."
  + Undo), **alerts** (`alerts.js` — notices/alert.rs's
  `yap-alert`, kind `alert` (a test's `level` may name another): "Your text
  is copied: press Ctrl+V" with chip Paste, `icon: 'clipboard'`; "Windows is
  blocking microphone access for desktop apps" + Open settings, chip
  Microphone, `icon: 'mic'`; "Stop asking about calls?" + Stop asking, chip
  Calls; "Couldn't save your dictation history" + Try again, chip Saving,
  `icon: 'save'`, shell/saving.rs), **failed saves** (`saveErrors.js`, 2026-10-24:
  a command whose store couldn't be saved rejects with "Couldn't save your
  note: the disk is full." — the change itself happened, kept in memory —
  so the caller carries on as if it worked and `showSaveError(e)` shows one
  toast, kind `error`, key `save-failed`: "Couldn't save your note" / "The
  disk is full. Yap is keeping your changes and will try again with the
  next one." + **Try again** (`saves_retry`: "Saved", or "Still couldn't
  save…"); false for any other error, the caller's own. Used by the Notes
  view and the notepad (note edits, folders, delete), Actions, Chat (delete,
  rename), Home (a dictation's delete), Clear history and Memory; config.json's
  savers pass their own save as `retry` — the Dictionary view and Settings'
  auto-save, whose next save that works takes its toast down with
  `clearSaveError(e, { retry })`), and the **update toast**
  (`updates.svelte.js` — the shared update store started by ControlPanel:
  sticky "Yap X is ready" + Restart to update / Later / What's new, then
  Downloading… / Restarting Yap… in place; "Updated to X" after the
  restart), and the **call prompts** (`meetingDetect.svelte.js` — mirrors
  calls/meeting_detect.rs's snapshot: "Teams call detected — Record notes / Not now"
  with a small **"Don't ask for Teams"** link on its own line under the
  buttons (the toast's `tertiary`), fading after the prompt's `fadeMs` (30 s)
  as "Not now" (the toast's `onExpire`), and a sticky "…call ended — Stop and
  summarise / Keep recording", both with `icon: 'call'` and withdrawn when
  Rust withdraws the prompt; the card's ✕ runs its `onClose` = the quiet
  answer; `yap-meeting-detect-choice` with `confirm` shows "Won't ask about
  Teams calls" + Open Settings (→ `meetings#call-apps-list`);
  `yap-meeting-open-note` switches to Notes and hands NotesView a
  `noteRequest` to open, and stop if asked), the **meeting guard rails**
  (`meetingGuard.js` — calls/meeting_guard.rs / calls/capture.rs: the sticky "Notes stop
  in 5 minutes" + **Keep going** toast (`icon: 'timer'`, counting down,
  only when `inApp`, withdrawn when Rust sends `{warning: null}`), and one-off
  `yap-meeting-notice` toasts: the screen-share tip (`icon: 'screen'`,
  **Update settings** → `meetings#screen-sharing`), "Stopped at 2 hours", "Teams
  call ended · Yap stopped recording…", "Taking notes" (a notice addressed
  to the notepad, `surface`, isn't shown here), and meetings/recorder.rs's warnings
  (kind `warning`, 12 s: "Yap can't hear the call", "Transcription is
  falling behind") in whichever view is open; and, through `meetingCheckIn.js`
  (shared with the notepad, `initMeetingCheckIns(label)`), the quiet
  countdown "Ending notes in 28 s…" — Keep going / Stop now, a draining
  bar, its ✕ only hiding it — and "Still in your meeting?" — Stop and
  summarise / Keep recording, ✕ = keep — when `yap-meeting-checkin`'s
  `surface` names this window), and **"Started by
  mistake?"** (`meetingSummary.svelte.js` — the shared store of the Rust
  action-plan jobs, `summaries.byNote` / `.progress`, also used by NotesView
  and the notepad; `askStartedByMistake` = a sticky "Only a few words were
  captured. Keep this meeting or discard it." with Discard / Keep, `icon:
  'alert'`, kind `offer`, shown by the window `yap-meeting-ended`'s `surface`
  names), and the
  **calendar** (`calendar.svelte.js` — the shared store of calendar.rs's
  snapshot, started by ControlPanel: the reminder card as a sticky toast
  while Rust says `inApp` (else it's on the bar),
  chip Meeting / Next meeting, `icon: 'calendar'`, "In 1 min" counting,
  Join & take notes / Start notes / Snooze 2 min, ✕ or Esc = dismiss,
  withdrawn when Rust withdraws it; "Calendar connected", sign-in errors
  (in the connect dialog instead while it's open); the one-time "Connect
  your calendar" nudge after a real meeting ends (`yap-meeting-ended`, not a
  mistake) with Connect calendar (the dialog, over the Meetings view) / Not
  now; `connectDialog` + `openConnectDialog`/`closeConnectDialog`).

## The dark theme (2026-10-22)

Settings → General → Appearance → **Theme** (`config.theme`: "system" |
"light" | "dark", default system; after Claude desktop's Theme, and Wispr
Flow's dark mode of 19 Oct 2026), for every Yap window.

- **The palette** — Yap's own warm dark, started from the Yap bar's dark
  scheme, not a cold grey: the frame `--yap-bg` #161410, the content sheet
  `--yap-s1` #1c1a16 (the toasts' card), cards/panels/inputs `--yap-s2`
  #24211c, menus and hovers `--yap-s3` #2b2722, toggle tracks and chips
  `--yap-raised` #36312a (elevation goes up in lightness, the frame darkest);
  cream text `--yap-fg` #f2efe8 stepped by opacity, `--yap-muted` #a8a294;
  Yap amber brightened (`--yap-primary` #e2982a, links and the focus ring
  #f0b04a), keycaps a touch deeper (#e8a33f); filled buttons **cream**
  (`--yap-ink` #ece8df with `--yap-ink-fg` #1c1a16 on it, the bar's dark
  primary); warm hairlines (#3a352b / #2e2a23); danger #e5645e as text and
  `--yap-danger-fill` #c0443c under white text (5.1:1); softer shadows (less
  blur and opacity, a faint light ring on menus: dark surfaces show depth by
  lightness). The notepad's `--yap-paper-*` roles all have dark values
  (paper #1c1a16, white pills → `--yap-paper-card` #2a2621, "Them" in a
  lighter teal). New tokens that hold in both themes: `--yap-scrim`
  (behind Settings and the Actions manager), `--yap-paper-scrim` (behind the
  paper dialogs), `--yap-feature*` (Home's tip card: ink on light, a raised
  warm card with a hairline and a cream button on dark), `--yap-mark-tile`
  (a light tile under black or coloured brand marks), `--yap-danger-fill*`.
- **How it's applied** — `lib/core/appearance.js` (every window's App.svelte
  calls `initAppearance()`) resolves the choice (System via
  `matchMedia('(prefers-color-scheme: dark)')`, followed as Windows switches)
  and marks `<html data-yap-theme="light|dark">`; Settings applies its copy
  at once, the other windows on `yap-config-saved`. **No flash of light**: the choice is kept in the
  origin's localStorage (`yap.theme`, `yap.barTheme`, shared by every Yap
  window), which an inline head script in `index.html` reads before the
  first paint, naming the window too (`data-window`, from
  `__TAURI_INTERNALS__`); app.css gives the opaque windows — main,
  onboarding, notepad — their background and `color-scheme` from
  `[data-window]` (never the bar or the split preview: a transparent window
  with a `color-scheme` paints the grey box). Rust (`shell/theme.rs`) gives the
  same three windows' **webviews** the theme's background
  (`set_background_color`: what WebView2 shows before a page paints — a
  window shown after a while hidden under the low memory target, a resize),
  at startup before their cloaked first show, after every config save, and
  on `WindowEvent::ThemeChanged` (Windows' app mode, read from
  `AppsUseLightTheme`); a unit test keeps its colours equal to app.css's.
- **What follows it** — the main window (title bar and its min / max /
  close, every view, every Settings page, dialogs, toasts — lifted a step
  lighter with a hairline on the dark page —, menus, tooltips, the model
  picker), the meeting notepad, onboarding, and the Yap bar through **Bar
  colours → Match app** (its own Light / Dark stay as overrides; `--bar-*`).
  Brand marks stay legible: monochrome provider marks invert on dark
  (`.micon.mono`, `.picon.mono`, `.sicon.mono`, Settings → MCP's), the AI
  apps' logos sit on `--yap-mark-tile`, a near-black call-app letter badge
  gets an edge, Google/GitHub sign-in buttons turn to their dark versions.
  **Exceptions, on purpose**: the QR code stays dark on white; the toasts
  and the onboarding's mock taskbar are dark in both; the split preview's
  glass and the bar's recording dots are the same in both. Onboarding, the
  one window with Windows' own title bar, gets it dark or light to match
  (`shell/theme.rs`, DWM's immersive dark mode).
- **Yap Link's phone page** (`phone/web/page/link.css`, served on its own
  with no build step) copies these `--yap-*` values, light and dark, following
  the phone's `prefers-color-scheme`; `phone/web/tests/tokens.spec.js` fails when
  they drift, naming the token (`npm run test:link`; link.md).
- **Contrast** (AA, `desktop/e2e/theme.spec.js` measures the lowest on each page):
  body text 15:1, Settings descriptions 6.8:1, nav labels 11:1 (main window
  14:1), nav group labels 7.2:1, links 9.1:1 (Chat's 6.7:1), keycaps 7.6:1,
  the tip card 7.4:1, the Home feed 4.8:1; switches: an off edge 4.9:1, on
  14:1; the focus ring 9.1:1; Insights' busiest heatmap cells 7.3:1, its
  bars 5.4:1 on their tracks, their labels 4.8:1.

## Views

- **`HomeView.svelte`** = the Wispr-style
  Home: time-of-day greeting with the hotkey as **amber keycaps**, a dark
  **rotating hero card** (5 tips — Commands (voice edit) / AI cleanup / meeting notes /
  per-app profiles / the Voice Assistant — picked by day, except that someone with no
  dictations yet starts on AI cleanup until they browse; dot nav, CTAs open the right Settings
  section or view via `onnavigate`), the dictation feed (day-grouped flat rows
  w/ hover-revealed meta + copy/delete via `delete_history_entry`, live refresh
  on `yap-history-changed`, icon-expand search on Ctrl+K), and a right-rail stats
  card with serif display numerals ("1 dictation" / "N dictations"). In a
  narrow window (a container query on `.wrap` ≤ 760 px: the 860 px window
  minimum, a laptop at 150 %) the stats go above the feed as one row of four
  and the tip card keeps its width; ≤ 560 px its button goes under its text.
  With no dictations yet and **no speech model** (Settings' attention item
  `models`), the empty feed says "One step left: a speech model" with
  **Download a speech model** (→ Settings → Speech-to-Text) instead of
  "Ready when you are" — the hotkey does nothing until there's one.
  App names are the ones people know (`lib/core/appNames.js` `appLabel`:
  "ms-teams.exe" → "Teams", "WINWORD.EXE" → "Word"; history keeps the
  process name) — Home's rows, Insights and Settings' per-app rules.
  A dictation whose audio is still kept
  (`dictation/recent_audio.rs`, a day) has **Play** (▶/■: `recent_audio_wav` as a blob)
  and **Run again** (↻: `history_rerun` on the model in use, or — with others
  installed — a menu of them; also in the row's right-click menu, with "Run
  again with ›"), answered by a "Transcribed again" toast with Copy. A failed
  one (`status`: `failed` — "Not transcribed · Yap closed before it was
  transcribed" — or `notPasted` — a "Didn't paste" flag and why) says so in the
  row, with a Run again button in view; a **cancelled** one (2026-10-25,
  `cancelled`: "Cancelled · not transcribed") has **Transcribe** (the same
  `history_rerun`, "Transcribed") and **Keep** / "Kept" (`aria-pressed`,
  `recent_audio_keep`). Any dictation with its audio has **Save audio…**
  (`recent_audio_save`, Windows' Save dialog) and **Keep its audio** /
  "Don't keep its audio" in its right-click menu. **What the AI changed** (2026-10-23):
  a dictation whose words AI cleanup changed (history's `said`, the words as
  said, beside its `text`) shows a quiet pill under its text, always in view
  — "✦ AI edited · N changes" (a `button`, `aria-expanded` /
  `aria-controls`) — that opens a panel (`role="region"`, "What AI cleanup
  changed") with the text as a word diff: words the AI took out struck
  through in `--yap-danger` on a faint danger wash (`<del>`), words it put
  in underlined in `--yap-primary` on `--yap-primary-wash` (`<ins>`), each
  with a visually hidden "taken out: " / "put in: " for screen readers
  (never colour alone; checked in light and dark), a legend, and **Paste
  what I said** (`as_said_paste_entry`: the latest dictation swapped in its
  app, its window brought back — "Swapped for what you said" —, any other
  copied: "Copied what you said" + why, unless Yap's own alert said it) and
  **Copy what I said**. `lib/core/wordDiff.js` (no dependency): a word LCS over
  normalised words (`wordKey`: lower case, letters, digits, apostrophes —
  capitals and punctuation aren't changes, cleanup adds them to almost
  every dictation, so a punctuation-only cleanup shows nothing), the same
  start and end trimmed first, a middle over 250,000 cells one change; a run
  of words out and/or in is one change; the cleaned text's line breaks
  kept. The row's menu gets Paste / Copy what I said instead of Copy raw
  transcript there.
  **The rail and the cards around the feed** (2026-10-29): the stats card's
  numbers come from `dictation/stats.rs` (they outlast clearing history:
  "N dictations, counted on this PC · See Insights"); under it
  **`home/MeetingsCard.svelte`** — "Meetings" with See all (→ Meetings):
  with a calendar connected, Upcoming / Past tabs (arrow keys between
  them; Upcoming first when something's coming), three each — a meeting to
  come opens its note made ahead (`eventAction(ev, 'open')`), a past one its
  note in Notes (`onopennote`); its notes from `calendar_meeting_notes`
  after Home's own data (`home/homeMeetings.svelte.js`, again on
  `yap-notes-changed`). Hidden for someone with no calendar and no
  meeting notes. Over the feed, **`home/WelcomeBack.svelte`** — after 14
  days without a dictation (`home_snapshot`'s `welcome`): "Welcome back",
  the gap in words ("3 weeks", "a month"), the shortcut as keycaps and one
  new thing (`core/whatsNew.js` `WHATS_NEW`, newest first, dated: the
  newest after the last dictation is "New", else the newest is "Worth a
  try"; add a line when a feature lands), its button opening Settings or a
  view; ✕ or the button answers it (`welcome_back_dismiss`, once per gap).
  Keep history 24 hours (`historyKeep` 'day'): a quiet notice over the
  feed, and Keep its audio isn't offered (it goes with its entry). Deleting
  a dictation says the stats still count it. Home re-pulls on
  `yap-history-changed` and `yap-stats-changed`, once for the two.
- **`insights/InsightsView.svelte`** = the stats
  dashboard (serif hero number, stat grid, 30-day amber heatmap, top-apps
  bars grouped by `appLabel`), all from `get_stats` (`dictation/stats.rs`,
  2026-10-29: counted on this PC, numbers only, kept when history is
  cleared): the hero says since when and the time saved, with how it's
  worked out under it ("You talk at 120 words a minute, timed over 14
  dictations; most people type about 40", or the assumed rates until a few
  are timed); six cards — words today, **words a minute** ("–" until
  measured), day streak, **week streak · longest N**, dictations, words per
  dictation —; **Fixes** — the words AI cleanup changed, the words the
  dictionary fixed, fixes this month "up 12% on this time last month";
  then the 30 days by the PC's own dates. **Share** (top right): a menu —
  Copy as a picture / Save as a picture… — of a card drawn on a canvas in
  the theme's colours (`insights/shareCard.js`, 1200 × 630: the numbers
  only, never a word said or an app), copied or saved through Rust
  (`dictation/stats/share.rs`, the PNG as the call's body).
  Settings → Privacy & data's History group has **Keep dictation history**
  (Always / 24 hours / Never, `PrivacyPage.svelte`: "24 hours" asks first
  when some would go, with the count, `history_counts`; the select is set
  back meanwhile) and Clear history (the list itself is Home's feed);
  "You've dictated 1,000 words" is `notices/milestones.js` (a tip toast
  with See Insights; `yap-open-insights` from the bar card's). Then, since
  2026-10-25, **`insights/AiUsageCard.svelte` — AI usage** (the AI usage
  tracker, [ai-models.md](./ai-models.md) `ai/usage.rs`; shown once any
  call is counted, in Insights' own chunk): "Counted on this PC from each AI
  answer's own token count. Nothing leaves this PC."; three tiles — tokens
  today, the last 7 days, the last 30 days, each "4.4K on this PC · 1.2K
  cloud · ≈ $0.01" (or "free, on your PC") —; a Today / Last 7 days / Last
  30 days switch (`aria-pressed`) for **By model** (name · where, a bar,
  tokens, "free, on your PC" / "≈ $0.02" / "no price known", the speed when
  said) and **By feature** (AI cleanup, Chat, Voice Assistant, Commands,
  Transforms, Translation, Meeting notes, Notes, Memory, Speaker names,
  Meeting briefs, Search by meaning: a bar, tokens, calls); calls that
  didn't say their tokens counted apart; **On-device speed**, one bar a
  day for the last 30 (tokens written a second, `role="img"` with the
  latest in words); the fine line on the estimates (list prices, the day
  they were checked, free plans, cached prompts, tokens with no price) and
  the 90 days kept. Bars in `--yap-primary` on `--yap-raised`, as "Where you
  dictate". Re-read on `yap-ai-usage`. `focus="ai-usage"` (Chat's context
  ring's See all, through ControlPanel's `insightsFocus`) scrolls it into
  view once drawn. Words and formats: `core/aiUsage.js` (shared with Chat's
  context ring, [chat-and-assistant.md](./chat-and-assistant.md#the-context-ring-2026-10-25)).
- **`insights/TypingCard.svelte` — Typing and speaking** (2026-10-29): the
  typing test's number (`guide_status`) beside the speaking speed over your
  dictations (`get_stats`' `wpm`), else the test's line read aloud, and how
  much faster speaking is, above AI usage, or "Take the typing test"; the
  test itself (`components/TypingTest.svelte`) opens in the card.
- **`UploadView.svelte`** = local audio-**file** transcription (drop/browse →
  Symphonia decode → chunked transcription on the warm engine with progress +
  cancel — see `dictation/media.rs`); its line names the model ("transcribes with
  Parakeet V3", `core/speechModels.js`), not its id. **The job lives in
  `upload.svelte.js`** (2026-10-24), which ControlPanel starts
  (`initUpload`, like the update store): the file, its progress, Cancel,
  the result and the `yap-upload-*` listeners outlive the view, so leaving
  Upload mid-job (another view, Chat opening by itself) and coming back
  finds it as it is, and "Transcription complete" comes wherever you are
  (until then the view held it all and unmounted with it, code review
  2026-10-23 #8). The view keeps only the drop target (its listener's
  promise kept, so leaving early still lets go) and the model's name.
  `desktop/e2e/upload.spec.js` (debug-only `e2e_upload_pace` holds each chunk).
- **Speech-to-Text's downloads** live in `modelStore.svelte.js`
  (`downloadModel`: `downloading {id, percent}` from
  `stt-download-progress`, a failure in `downloadError` until the next),
  not in `ModelManager.svelte`, which unmounts with its Settings page:
  coming back mid-download shows its bar, never Download again, and a
  failure that came meanwhile is still said.
- **Page titles** — Insights, Upload, Dictionary, Integrations, Meetings and Tasks
  use the serif display title Settings' pages have (`--yap-font-display`,
  28–30 px; `polish.spec.js` checks the face).
- **A window is never left blank** (19 Nov 2026): every window (the main
  window, onboarding, the notepad, the quick note, a Markdown file's, the
  split preview and the Yap bar) either comes back by itself or says "Yap
  couldn't show this window" with Reload, and the log says what happened.
  It began with one font stylesheet the dev server refused as Yap started,
  which left the main window blank until a restart (a module script runs
  nothing when a file it imports can't be fetched). The page's half lives in
  `index.html`'s head script, which runs even when none of the app's own
  files can be fetched:
  - **Its code couldn't load** (the entry module script's `error` event,
    caught on its way down; App.svelte's view `import()` rejecting): the
    page loads again, at most twice a minute (`__yapLoadFailed`,
    `sessionStorage` `yap.loadRetries`).
  - **Its view threw** as it started or rendered, or in an effect after
    (App.svelte wraps each window's view in a `<svelte:boundary>`), or
    main.js threw before it mounted the app (an `error` before
    `__yapStarted`, the last line of main.js), or an `error` or an
    `unhandledrejection` came before the view was in and it still isn't
    5 s later: the page loads again once a minute (`__yapViewFailed`,
    `yap.viewRetries`). The boundary throws the error again from a
    `setTimeout`, so DevTools and the e2e suite (which fails a test on an
    uncaught error) still see the bug it caught.
  - **Then the message**: a full-window "Yap couldn't show this window"
    with Reload (which forgets both counts) and Close (a `doc` window is
    closed twice: its first close asks its page, which isn't there), its
    empty space a drag region (the main window, the notepad and a
    Markdown file's have no title bar but the page's). A view that comes
    in after all takes it away. Plain DOM and inline styles, the one place
    with colours written out: app.css's tokens (`--yap-bg`, `--yap-paper`
    for the paper windows, `--yap-fg`, `--yap-muted`, `--yap-ink`,
    `--yap-border`) when they're there, mirrored light and dark for when
    they aren't, the theme from the head script's `data-yap-theme`.
  - **Never on the Yap bar or the split preview**: transparent windows,
    where a box would sit over the screen (yap-bar.md); they load again
    and log, and Rust's watchdog does the rest.
  - **No mount at all after 30 s** with nothing said (by then Rust's
    watchdog has loaded it again and given up): the message.
  - Each step is a `frontend_log` line at `warn` (`level: "warn"`):
    `[web] window settings: the settings window's view failed (TypeError at
    ControlPanel-….js:49); loading the page again` — the window, the step,
    the error's kind and where in the code, never its message (it can carry
    what a page shows).
  - Rust hears how the page is doing (`page_state`: `alive` from the head
    script, `mounted` from `lib/ui/ViewMounted.svelte` beside the view in
    the boundary, `reloading` before each reload the page makes of itself,
    `trouble` with the message), and its watchdog
    (`shell/page_watch.rs`, [app-shell.md](./app-shell.md)) loads a page
    again that never says its view is in, and one whose renderer crashed.

  e2e `page-load-retry.spec.js` (the entry refused once) and
  `never-blank.spec.js` (the entry refused every time, a view that throws —
  its own chunk served with its component swapped for one that throws, no
  hook in the app — main.js throwing, the dark message, Rust's watchdog and
  its cap, WebView2's error page, a renderer crash, the bar).
- **One chunk per window** (`App.svelte`, 2026-10-22): each window imports
  only its own view (`VIEWS[label]()`, a dynamic `import()` each — never a
  ternary of imports, which Vite gave one preload list, the last one's, so
  the main window lost its CSS). The Yap bar loads ~150 KB of script
  instead of the whole ~1 MB app; the notepad ~310 KB. **How the main
  window loads (2026-11-01):** its chunk (`ControlPanel`, 179 kB, 57 kB
  gzipped; 778 kB before; 154 kB, 52 kB gzipped, since 2026-11-08) holds
  the window's frame and sidebar, Home,
  Settings' shell (`Settings.svelte`: the nav and the search box, the
  config's copy and auto-save, the in-page hotkey fallback, the attention
  badge), the toasts and every `init…` a notice or store needs (each
  `listen` still made at start-up: no store or notice listens any later).
  Every other view is a chunk of its own (ControlPanel's `VIEWS`: Insights,
  Chat 124 kB, Notes 109 kB, Meetings, Tasks, Upload, Dictionary,
  Integrations), and so is every Settings page and the search's results
  (`Settings.svelte`'s `PAGES`: Language Models 89 kB, Voice Assistant 51,
  Dictation 37, Privacy & data 36, Account 27, Memory 23, Commands 23,
  Shortcuts 21, Meetings 18, Speech-to-Text 17, About 13, General 13, Skills
  11, Connectors 10, AI apps 10, Phone 9; the Connectors preview's page,
  `connectors/ConnectorsPage.svelte`, 87), each drawn with `{#await
  VIEWS.chat() then …}` the first time it shows. Both lists are fetched as
  soon as the window is idle (`requestIdleCallback`, two of them: views,
  pages), so a view or a page is in memory before anyone opens it and
  shows at once, with nothing to wait for (a resolved `import()` draws in
  the same frame); before that (a click in the first moments) its chunk
  comes from the app's own files in a few ms. What a view or a page hands
  over meanwhile goes through a store, as before (`chatRequest`,
  `noteRequest`, the shell's bindable props); `goto`'s anchor waits up to
  2 s for its row. **Since 2026-11-08** two more parts of the shell load on
  demand (the chunk had reached 222 kB, over its budget, with Connectors,
  Yap Code and the status dots): Settings' search index
  (`settings/settingsIndex.js`, 59 kB: every entry, its search and
  highlight) is a chunk of its own, shared with `SearchResults`, fetched
  with the pages once the window is idle and at once when Settings opens
  or a query is typed (`Settings.svelte`'s `needIndex`; until it's in a
  query shows no results pane, never an empty one); and Yap Code's words
  (`core/agents.js`, 10 kB in its own chunk, loaded with Chat and Settings
  → Yap Code) keep in the main chunk only what `stores/agents.svelte.js`
  needs at start-up, `core/agentNow.js` (`isLive`, `latestStep`,
  `PLAN_WAITING`; agents.js re-exports them). 222.4 → 154.4 kB (71.2 →
  51.6 kB gzipped). Settings' General page is still mounted at start-up
  (hidden), once its chunk is in. The chunk itself mounts once Home's data
  is in (`App.svelte`'s `homeFirst`: "Home's first paint", below). The
  other windows load the same code as before, in more pieces: the notepad
  23 chunks instead of 13 (+2 kB: the modules it shares with Notes and
  Chat are cut by who imports them), the setup 14 instead of 11, the quick
  note 10 instead of 9; the Yap bar unchanged. The pages' CSS now always
  comes after `settings.css` (frontend-settings.md, "CSS order"). Earlier:
  the main window kept its everyday views in its chunk — Home, Chat, Notes —
  and since 2026-10-25 Insights, Dictionary, Tasks, Upload and Integrations
  loaded on first use (`{#await import(…)}` in ControlPanel): the views
  added that week took the chunk to 735 KB, past `chunkSizeWarningLimit`
  700 in vite.config.js; then 683 KB. The afternoon's batch took it to
  705 KB, so Meetings loads on first use too, fetched as soon as the window
  is idle (`requestIdleCallback`) so opening it doesn't wait: 683 KB again
  (698 kB by 2026-10-30, just under the limit). Not for start-up speed — measured
  2026-10-22, when it stayed one chunk (~590 KB): loading the seven views other than
  Home on demand (with an idle-time preload, the old view kept until the
  new one's code was in) cut its initial script 904 → 711 KB and its heap
  4.9 → 4.7 MB, but Home came up no sooner — 62.7 → 57.3 ms from a reload
  to Home on screen (median of 22, inside the ±20 ms between runs), 256 →
  253 ms with the CPU throttled 4× — so it wasn't kept. V8 compiles a
  function only when it first runs; a CPU profile of the load puts ~4 ms in
  ControlPanel's code and most of the rest in IPC: 77 calls per load, 64
  before Home shows (50 `plugin:event|listen`, `get_config` ×4,
  `installed_models` ×2). Fewer round trips there is the start-up win.
  One part of it loads when first used: the Dictionary view's Import… /
  Export… (`dictionaryFile.js` + `ImportPreview.svelte`, ~16 KB, 2026-10-25),
  which kept the main chunk under the 700 KB warning (678 → 697 KB with
  the view's search, stars, sorts and selection in it). Since 2026-10-25
  Chat's model picker (`ChatModelPicker.svelte`, ~24 KB) and the context
  ring's panel (`ContextPanel.svelte`, ~7 KB) load the first time they
  open: the context ring took the chunk to 704 KB, and with them out it's
  681 KB. By 2026-10-30 it was 746 KB again, so Settings' two biggest
  pages, each on a page of its own and rarely opened, load when their page
  first shows (`{#await import(…)}` in Settings.svelte): Memory
  (`MemorySection.svelte`, ~23 KB) and Account (`AccountSection.svelte`,
  ~27 KB): 698 KB. (Neither shares a class with `settings.css` whose tie a
  chunk's CSS order would decide: frontend-settings.md, "CSS order".)
- **Home's first paint** (2026-10-24): Home's data comes in **one call
  asked first** — `home_snapshot` (`dictation/commands.rs`, async: off the window's
  thread; the history page, the stats, the settings Home shows, the
  installed models), started by `App.svelte` for the main window while
  ControlPanel's code is still loading (`lib/views/home/homeData.js`: `prefetchHome`,
  then `homeSnapshot` hands Home that answer once and asks afresh after);
  `.home[data-ready]` once it's in. Before, Home asked in four calls (two
  sync, holding the window's thread) issued after ~60 others and answered
  behind 66 of them. And **reads asked at once go once**
  (`lib/core/ipcShared.js` `shared`: a call made while the same one is on its
  way gets its answer, a copy; Appearance and the model list use it):
  `get_config` 4 → 3, `installed_models` 2 → 1. Measured from a reload of
  the main window (stub debug build, the PC busy with other builds,
  medians of 10): Home ready **132 → 73 ms**, behind **66 → 3** answered
  calls; 79 → 76 calls in all. The 52 listeners (47 events; Tauri has one
  call per listener, `listen_js` is crate-private, so they can't be
  batched) run beside it and were never what Home waited for: each takes
  ~20–30 ms, all in flight at once. e2e `home-first-paint.spec.js` guards
  the order and the count (not the milliseconds). Since the main window's
  chunk got small (2026-11-01, "One chunk per window"), it loads before
  that answer comes, and its start-up's calls, answered first, sometimes
  went ahead of it (24–82 answered calls before Home's, in a third of the
  runs, Home then ~30 ms later): so `App.svelte` mounts ControlPanel once
  the answer is in (`homeFirst`, at most 300 ms; a failed answer doesn't
  wait), as the big chunk's load used to make it. Measured the same way
  (12 reloads each): behind 3 every time, Home ready ~80 ms (median; ~99
  ms with the 778 kB chunk).
- **AI errors in plain words** (`lib/core/aiErrors.js` `aiError`): Chat's
  "Couldn't send" says "Couldn't reach the AI model on this PC
  (127.0.0.1:11434). Check that it's running (Ollama, LM Studio…)…", "…check
  your internet connection…", a refused API key, a model the provider
  dropped or a provider-side failure, with **Open Language Models** when
  that's where it's fixed; anything else stays raw in the copyable error box.

## Shared components

- **`lib/settings/ModelManager.svelte` / `ModelRow.svelte` / `core/speechModels.js`** — the 14-model
  browser, OpenWhispr-style: vendor pill tabs (All/NVIDIA/OpenAI/Community via
  `ui/PillTabs.svelte`) + compact one-line rows (status dot, brand icon from
  `providerIcons.js` + `assets/providers/*.svg` (MIT, from OpenWhispr), name,
  size, Download/Active/delete; delete asks first in `ui/ConfirmDialog.svelte` —
  ⚠ never `window.confirm/alert/prompt` in a Yap window: Tauri routes them to the
  dialog plugin, which these windows aren't allowed, so they throw).
  `ModelCard.svelte` (big cards) remains only in
  Onboarding (`onboarding/ModelCard.svelte`). `ModelRow` also draws the speaker models (`SpeakerModels.svelte`:
  `unavailable` = a listed model's note instead of Download, `deleteActive`).
- **`lib/onboarding/Onboarding.svelte`** — first-run **guided setup** (its
  parts, 2026-10-24: `setupState.svelte.js` holds every step's state across
  the steps, the config fields this window changed and its raw event
  subscriptions; `StepHeader`, `ModelStep`, `LanguageStep`, `MicStep`,
  `CleanupStep`, `CalendarStep`, `TrayStep`, `TryStep`, `TypingStep`;
  `cleanupProviders.js` the brands and cloud providers) (eight steps since
  2026-10-29, the calendar's only until it's answered: model → languages →
  mic → AI cleanup → calendar → tray → try it → typing speed): model picker
  (**two of the 14 shown**: Parakeet V3, recommended, and the best other pick
  for the PC's language — Parakeet V2 where `navigator.language` is English,
  else Whisper Large v3 Turbo; the rest behind "More models (12)", as the AI
  cleanup step does, so the Download button shows without scrolling; a model
  already installed or being set up further down keeps the list open) →
  **languages** (2026-10-29, `LanguageStep`: "I only speak English" saves
  `myLanguages` ["en"] and moves on in one click; else the PC's language
  and the common ones as chips — `aria-pressed`, saved as they're picked —
  and a search for the rest; with a speech model in use, what it makes of
  them, `my_languages_status`, and when it misses one the model that covers
  them all with Download / Use it, `setup.choose`) →
  mic check (live level meter via `set_mic_test` idle-amp mode — the bar's
  perceptual levels, `dictation/meter.rs`, "Hearing you" above 0.3 — + live device switch;
  under it the **mic quiz**, `components/MicQuiz.svelte`: read the line,
  every connected mic listens at once with its own level, each one's
  verdict, the best marked, a Bluetooth headset's note, "Use this one"
  puts it first in the order — `dictation/mic_quiz.rs`)
  → one-click **local AI cleanup** install (the model recommended for this PC
  first and picked: Qwen3.5 4B with a graphics card that can run it, "Your
  <card> runs Qwen3.5 4B quickly…", else Qwen2.5 1.5B; then Qwen2.5 1.5B as
  the light one; **two shown, the rest behind "More models (N)"** so the
  Download button shows without scrolling — a pick further down keeps the
  list open). **Which way is recommended** (2026-10-24): **Private** (on
  this PC) when the graphics card runs the recommended model or a model is
  already here, else **Cloud** ("Recommended for this PC" on that card,
  picked; Private says "slower without a graphics card"), with the privacy
  line "Your voice never leaves this PC: … only the text of each dictation
  goes to the provider you pick" (`data-privacy="cloud"`); nothing is on
  until the person enables one — "Maybe later" leaves cleanup off. Once on,
  the step says what it does where (Styles by app: Email · formal, chats ·
  casual, AI prompts · word for word…; `ai/cleanup_styles.rs`) → the
  **calendar** for meeting notes (2026-10-29, `CalendarStep`: what a calendar
  gives, Connect calendar opening the main window's own
  `ConnectCalendarDialog` over the setup, the snapshot asked every 1.5 s
  while the step is up; connected — "Calendar connected · N meetings coming
  up" — or **Skip for now**, it never shows again: `shell/guide.rs`) → the tray (the Yap bar, click the icon to open Yap,
  right-click to paste the last dictation; the footer pinned at the bottom
  of every step) → "try it here" live dictation test with **Settings' own
  shortcut picker** (`ui/HotkeyInput.svelte` + `validateHotkey`: combos,
  chords, mouse buttons, the Copilot key; the old recorder kept only the
  bare key; in push-to-talk it says "Hold …, then let go") → the optional
  **typing test** (2026-10-29, `TypingStep` + `components/TypingTest.svelte`:
  type a short passage — the clock from the first key, Enter or Done to
  stop, the characters typed right ÷ 5 a minute —, then say it with the
  dictation shortcut, timed from the dictation's own `yap-state` and
  counted from its transcript — or, once Yap has timed a few dictations,
  the speaking speed over them (`get_stats`' `wpm`, `dictation/stats.rs`),
  and no line to say; both speeds and how much faster speaking is; only
  the numbers kept, `guide_typing`; Finish works either way). With no microphone the mic step says so. **Finish** opens
  Yap's main window on Home (`open_settings`), so setup doesn't end on an
  empty screen. **By hardware** (2026-10-24, `hardware_advice`,
  ai-models.md `ai/hardware.rs`): the model step says where speech runs ("on
  its processor: no graphics card needed" without a real card); the AI
  cleanup step says what the private model and a cloud provider each add
  to a dictation on this PC (`[data-testid=cleanup-times]`), and on a small
  PC the Cloud card is picked and badged "Quicker on this PC" (the
  Private card loses "Recommended"). The download button says "Setting up
  Parakeet V3…" once the download is done (its check, unpacking and load,
  ~5–8 s), not "Downloading… 100%". Timed walk: docs/benchmarks.md "The
  first run, step by step".
- **`lib/ui/`** — primitives: Toggle, Select, Slider, Group, Row, Button, Input, Textarea,
  **ContextMenu** (at the pointer or under a ⋯ (`alignEnd`), clamped to the
  window; ↑/↓/Home/End/Enter, → into a submenu, ← / Esc back; Esc, Tab, a
  click outside, a resize or a scroll close it and the focus goes back to the
  row; `{ label, icon, onselect, disabled, danger, checked, toggle, items }`,
  separators and a quiet `note`; it cancels `contextmenu` on itself; a
  scroll in its first 250 ms — the right-clicked row scrolling into view —
  doesn't close it) and **ConfirmDialog** (the notepad's Wispr-style confirm
  for the main window: Cancel focused, Esc/scrim cancel, Tab kept inside,
  the focus returned). **Right-click is app-wide and the same everywhere**
  (`ui/contextMenu.svelte.js`): one menu + one confirm per window
  (`ui/ContextMenuHost.svelte`, mounted by App.svelte in the main window,
  onboarding and the notepad); `openContextMenu(e, items, {label, row})`
  from a right-click (at the pointer), a row's hover ⋯ (`data-more`: under
  it) or the keyboard (`menuKey`: the ContextMenu key, Shift+F10); nothing
  to offer → the event is left alone (WebView2's filter shows nothing); a
  right-click in a text field or on selected text is the native edit menu's;
  `askConfirm({title, body, run, returnFocus})` for every delete; Esc
  handlers elsewhere wait for them (`menuOrDialogOpen`). One order: the main
  action, Copy-type ones, the destructive one last in red behind the
  confirm; a right-click also selects the row where a click does (unless
  that loses unsaved work). Where: Notes' folders and notes (+ its Ask
  thread and transcript lines), Chat's conversations (Rename in place,
  Copy as Markdown, Delete…; the hover ⋯ replaced the trash) and messages
  (Copy / Copy as Markdown / Read aloud; a question: Copy — `itemMenus.js`;
  an answer also has the menu's Copy as a button beside ▶ under it, 15 Nov
  2026, `ChatMessage`'s `.copybtn`, and each of its code blocks its own Copy:
  `ui/codeCopy.js`),
  Home's dictations (Copy, Copy raw transcript — or, AI-edited, Paste what
  I said and Copy what I said —, Run again, Play, Delete…; the trash asks
  too), Meetings' past notes (Open, Generate summary, Copy as Markdown,
  Delete… via `meeting_delete`; a hover ⋯) and calendar meetings (Open note
  + their row buttons), Dictionary rows (Edit, Star, ≈ Catch near-misses,
  Delete…; × asks too unless the row is empty; a delete has Undo), model rows (`ModelRow`:
  speech, speaker, Kokoro — Download / Use / Delete…), the on-device model
  cards in Settings and the Chat model picker's installed on-device models
  (Download / Use / Uninstall…, 2026-10-27, `core/localModels.js`: off
  with a `note` naming what uses it — "Dictation cleanup uses it. Switch
  that to another model first", `local_llm_status.inUseNote` — while the
  model is in use; the picker stays open meanwhile), Connectors' calendars
  (their ⋯ = this menu: Sync now, Disconnect… asked first), Account's other
  devices (Sign out), the Actions manager's rows (Edit, Delete…), the
  notepad's transcript lines (Copy line, Who said this?) and Ask answers
  (Copy, Copy as Markdown, Read aloud, Good / Bad answer) and questions
  (Copy). `desktop/e2e/right-click.spec.js`.
