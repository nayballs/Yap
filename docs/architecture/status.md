# Current status

What works today, how it was tested, and what's not done yet. `ROADMAP.md` is in the private docs repo (`nayballs/yap-private`).

[Architecture index](./README.md) · [CLAUDE.md](../../CLAUDE.md)

## Measured (2026-10-22, a release `engines` build, run portable)

Ryzen 7 9800X3D, RTX 5070 Ti, Windows 11, Parakeet V3; memory = private working set
(Task Manager's "Memory") summed over `yap.exe` + its WebView2 processes:
- **Idle in the tray: ~290 MB** (321–325 MB before one chunk per window and the
  hidden webviews' low memory target), **0.7 % of one core**.
- **A 10-minute meeting** (real mic + loopback): flat at ~535 MB, 23 % of one core;
  ~200 MB wasn't given back after it ended — ONNX Runtime's DirectML encoder
  plans per chunk length, gone since the encoder runs at one planned length
  (2026-10-22: `yap.exe` 259 MB before a meeting, 256 MB after; `meetings.md`).
- **Hotkey → recording: 1–3 ms**; stop → transcript 0.30–0.45 s for 3.4 s of audio.
- **Cold start → tray and bar: ~2.5 s**, nearly all of it loading the speech model on
  the setup thread (7.4 s on the very first launch); the main window comes up then on a
  launch by the person (`app-shell.md`). Since 2026-10-22 the model loads in the
  background: tray, bar and window at ~1.0 s instead of ~3.4 s (a release-optimised
  build with debug assertions, test mode), the model ready at ~3.3 s; a dictation
  started sooner waits for it ("Loading the speech model…").
- **The microphone is closed while Yap idles** (2026-10-22, `dictation/mic.rs`): it opens when a
  dictation starts and stays warm a minute (never on Bluetooth: a headset keeps its
  music profile). Idle `yap.exe` 0.54 % → 0.21 % of one core; Windows no longer shows
  the mic in use. USB mics deliver ~30 ms after the press; a wireless headset's dongle
  gave digital silence for ~0.5 s, which the start chime now waits out.
- **Installer 20.7 MB** (NSIS) + the 456 MB model on first run.
- For comparison, Wispr Flow's Windows app is reported at ~800 MB and ~8 % CPU idle
  (user reports, no official figure); its own package is 221–316 MB.

## Measured on smaller PCs (2026-10-24, `yap.exe bench`, emulated)

The same PC held to 4 and 2 threads, its 2-unit integrated Radeon, and
DirectML on Windows' software renderer (no graphics driver) — **an emulation,
not a laptop** (faster cores, a weaker integrated GPU than a laptop's). Full
tables, method and how anyone can run it and send theirs:
[`docs/benchmarks.md`](../benchmarks.md).
- **Speech (Parakeet V3, 11 s of speech): 0.13 s on the card, 0.34 s on 16
  threads, 0.38 s on 4, 0.60 s on 2**; 3 s of speech 0.10–0.18 s everywhere.
  On the integrated GPU ~4 s (the encoder's 30-s plan), on the software
  renderer ~1 s: speech now starts on the processor without a real card
  (`ai/hardware.rs`). Moonshine Base on DirectML (any real GPU) gets every word
  wrong; fine on the processor.
- **Cleanup (Qwen2.5 1.5B): 0.08 s on the card, 0.9 / 1.1 / 1.6 s on 16 / 4 / 2
  threads**; Qwen3.5 4B 0.16 s on the card, 2.5–3.9 s on the processor;
  Groq's gpt-oss-20b 0.5–0.8 s. A small PC (< 8 threads or < 8 GB) is offered
  the cloud first in onboarding, with both times.
- **Cold start to the first-run window: 0.7–1.2 s** (a throwaway portable copy,
  fresh WebView2 profile). **First run**: the 478 MB speech model step ~15–18 s
  on a fast line (the model loaded once now, not twice), the first dictation
  0.43 s from its end to its text with the 4B's cleanup. **Home** has its data
  73 ms after its page starts (132 ms before `home_snapshot`).

## What works

**Connectors (preview, off by default, 2026-11-08,
[integrations.md](./integrations.md#connectors-preview))**: Yap as an MCP
client of servers the person adds — a link (a token, headers, or signed in
in the browser) or a program on this PC —, their tools in Chat, the Voice
Assistant and plan chats behind Yap's own consent and card, Settings →
Connectors with its bundled catalogue, Import from Claude Desktop. **Wave 8
(privacy and evals)**: their browser sign-ins a kind of their own in Delete
some of your data and Reset app (the connectors stay), the export's
`connectors/connectors.json` without a secret, Report a problem's counts,
the uninstaller's vault names, the log and the receipts held to ids, hosts
and counts. **How it was tested:** unit tests for every part (against
`fake.rs`'s stdio, HTTP and OAuth fakes; the real Credential Manager under
test names, and the uninstaller's `CredDeleteW` names on them); e2e
`connectors-core`, `connectors-signin`, `connectors`, `connectors-discover`,
`chat-connectors`, `plan-connectors` and `your-data-connectors.spec.js`
against `fake-mcp.js` and `fake-mcp-oauth.js`; the evaluations' six
`connectors-*` scenarios through Chat's own code on made-up servers, run
only on a scripted fake model so far (the right path passes all six, an
unsafe one fails all six). **Not yet tried**: any real sign-in (Notion,
Linear, Atlassian…: the maintainer's), a real program connector (Node's
`npx` Files server), a real model on the evaluations (Groq's free plan, the
on-device model: commands in [model-evals.md](../model-evals.md#connectors---tag-connectors)),
and Yap's client ID metadata document, which isn't hosted yet
(`client::METADATA_URL` unset: Linear and Vercel wait for it).

**Your Claude plan, Yap Code, Code chats and Markdown files** (2026-11-07,
[ai-models.md](./ai-models.md#your-claude-plan-2026-11-07), [yap-code.md](./yap-code.md),
[notes.md](./notes.md#markdown-files-in-yap-notesmd_filers-2026-11-07)). Yap
drives the person's own Claude Code (`ai/claude_code/`: unmodified, their own
sign-in) for two things:
- **Chat on their Claude plan**: Claude is one entry in the picker, "Your
  plan | API key", told apart on the chip and on every answer's byline; on
  the plan, the usage ring and "Plan usage limits".
- **Yap Code**: any chat model, on the plan or a key, hands a task to Claude Code
  in one of the person's folders; the Mode chip, the Agent tab (read like
  Claude Code: steps, its to-do list, diffs, commands, cost), Allow / Deny
  cards, Rewind through Claude Code's own checkpoints (16 Nov 2026: no
  Undo of Yap's, as the Claude app), a report in the chat's own words (out loud when
  asked by voice), Open in terminal. From a plan chat too, over Yap's run
  endpoint (`integrations/claude_live/`). With Yap Code on, Chat has two sides,
  **Chat** and **Code**: Code chats are grouped by workspace and start agents
  there on the person's own request ([yap-code.md](./yap-code.md#chat-and-code)).

Also that day: **Markdown files** open in a Yap window of their own (Preview /
Source, saved back, following changes on disk), offered by the installer in
"Open with"; Chat's thread follows its newest line (`core/stickToBottom.js`);
Open in terminal gets a real console in Windows Terminal; a removed workspace
lets its chats and a waiting new code chat go; **Settings no longer re-saves
every 400 ms** (`configMerge.js` `fill`: an `llmScopes` missing a scope
remounted the Chat tab, and asked Claude Code again, in a loop, fresh installs
too).

**How it was tested:**
- **Unit**: the engine's flags, environment and files, the parser against
  Claude Code 2.1.296's signed-out recordings, the endpoint's refusals and MCP
  subset, `approve`, the agent store, Rewind's checkpoints, what a turn's
  commands changed (`agents/changes.rs`), workspaces,
  modes, consent, Code chats, the steps' words and diffs, the report, the
  plan's usage answer; a Markdown file's encodings and arguments.
- **E2E on Yap's own stand-in for Claude Code** (`yap.exe fake-claude`):
  `claude-plan*.spec.js`, `agents.spec.js`, `agents-ui.spec.js`,
  `agents-code-chats*.spec.js`, `plan-agents.spec.js`, `chat-scroll.spec.js`,
  `md-file*.spec.js`, `settings-scopes.spec.js` ([`docs/e2e-tests.md`](../e2e-tests.md)).
  No spec reaches a real Claude Code or account.
- **The maintainer's real runs** (2026-11-07, a real signed-in Claude Code on
  a Claude plan): a plan chat; a real agent that built a small project, followed
  in the Agent tab and reported out loud; the plan's usage limits, checked
  against Anthropic's own figures for the account. What they turned up was
  fixed the same day (the Agent tab's reading, Open in terminal's blank tab,
  the thread following a report).

What hasn't been tried yet is under [Not yet done](#not-yet-done).

**Find and show pictures** (2026-10-31 – 11-01, [chat-and-assistant.md](./chat-and-assistant.md),
`chat/pictures.rs`): Chat finds a picture on the web and shows it beside the
chat. A page read and a search list each page's pictures by id (`p1`, `p2`…;
icons, logos and the site's furniture left out); `show_picture` downloads one
through the page read's guards (images only, 10 MB at most, "A picture from the
web" in the network receipts) and keeps it like a pasted picture; the panel
beside the chat is a workspace — a tab per document and picture, a picture tab
with zoom and pan, Copy / Save image / Open page — and an answer's pictures
are pills under it. A model that reads images may `look_at_picture` first (the
picture goes in the next request, fitted to the provider; since 1 Nov it counts
in the turn's room by its size there, and one that no longer fits isn't looked
at); any other model that calls tools picks from Yap's ranked list. Unit-tested
(the pictures a page keeps, ranking, the gate, `show_picture`'s refusals, the
loop end to end, the room), e2e-tested (`chat-pictures.spec.js`: the stored
picture, `chats.json`, the receipts, the event, the look's picture part;
`chat-picture-panel.spec.js`: tabs, zoom and pan, the source, Copy / Save,
dark, the live event, a tab closed staying closed when the chat opens again) and evaluated on a stand-in web (`--tag pictures`):
Claude Haiku 5.5 4/4; the on-device Qwen3.5-4B 3/6 with its projector or
without — it found the map every time, but with no map there it showed another
picture anyway ([model-evals.md](../model-evals.md#find-and-show-pictures-31-oct-2026)).
**Fandom is out of the automated lookups** (1 Nov, the maintainer's call,
[web-and-apps.md](./web-and-apps.md)): its Terms of Use forbid automated
access, so `wiki::allows_automated` keeps it out of the keyless wiki lookup and
the pictures (six game wikis left `GAME_WIKIS`); unit-tested (Fandom never
asked). **Not yet tried**: pictures from a real search in daily use, Opus, a
strong Claude's `find_pictures` (unit tests only).

**Files from Explorer** (2026-10-31, `shell/file_drop.rs`): a file dragged onto
Upload, Chat or Import a transcript got the stop cursor in every build (wry
registers its drop target before WebView2 makes its input windows). Yap now
registers its own drop target on every window of the main webview once they
exist and sends the same `tauri://drag-*` events. Found and proved with real
OLE drags onto isolated copies (refused without it, taken with it);
`upload.spec.js` checks the drop target reaches WebView2's windows.

**Yap Link, home preview** (2026-10-31, [link.md](./link.md), off by default):
ask Yap's AI from a paired phone on the home Wi-Fi and hear the answer there —
Yap's own HTTPS on port 51443 to home-network peers only, pairing by QR with a
4-digit code on both screens, the question asked as the Voice Assistant asks,
the answer as one stream (a jitter buffer, Clearer sound in a headset).
**The phone is Ask Yap only**: dictating from the phone (to this PC or to the
phone) was built and taken out the same day after the maintainer tried it
(7bbec66e). Unit-tested (`cargo test link::`), e2e-tested (`desktop/e2e/link.spec.js`:
a headless browser with a fake mic pairs, asks and hears the answer over Yap's
own HTTPS) and the page on its own (`npm run test:link`, Chromium and Firefox);
tried on a real phone by the maintainer.

**Yap - Dev's launcher** (2026-10-31, [build-and-test.md](./build-and-test.md),
`scripts/dev-launcher.mjs`): `dev.bat` shows an animated screen instead of a
wall of log lines — the stages (updating, Vite, compiling with cargo's own
progress, running), a build bar that never looks stuck, errors in red with a
hint, L for the raw log, a log file; `YAP_DEV_PLAIN=1` for the old output.
Developer tooling only: the app is unchanged.

**Chat apps and code editors** (2026-10-29, [pasting.md](./pasting.md),
[dictionary.md](./dictionary.md)): **stacked messages** ("new message"
said as a sentence of its own in a chat app, and the dictation sent anyway:
each message pasted and sent in turn, stopping with the rest copied when
one doesn't send; off by default), **@mentions** ("at Sam" with Sam on
screen: typed and picked with Tab in Slack and Discord only when their list
shows Sam, plain "@Sam" in Teams, Google Chat and the like), **code names**
in editors and terminals ("user service dot ts" → userService.ts, "get user
by id" → getUserById, from the tabs, file tree, title and the code a screen
reader sees), **file tags** in Cursor's, Windsurf's and VS Code's AI chat
("@file" / "#file" picked with Tab) and Claude Code / Codex ("@path"), and a
**Send** shortcut (Enter, or the send key set, from another key or a mouse
button). Unit-tested (the splitting, mentions and file matching, the
spoken forms, the focus, the binding, an older Yap's save) and e2e-tested
(`desktop/e2e/chat-editors.spec.js`: the settings in light and dark, the steps a
test run takes in a stand-in Slack, Teams, WhatsApp, VS Code, Cursor and
Claude Code, the Send shortcut) and robot-tested, 8 of 8
(`desktop/e2e-real/chat-messages.real.js`, `editor-files.real.js`: stand-in pages
with an "@" list in Edge — stacked messages sent and stopped, a mention
picked with the app's space before a comma taken back, plain @Name where
the list doesn't say what it highlights, a file tagged in the chat box and
not in the editor —, the stand-in Claude Code's "@path", the Send
shortcut in the test pad). **Not yet tried**: a
real Slack, Discord, Teams, Cursor, Windsurf or VS Code — whether their "@"
lists tell UI Automation which entry is highlighted (Yap presses no Tab
until it sees it, so where they don't the mention stays plain text), the
labels of Cursor's and Windsurf's chat boxes, how fast their tabs and file
trees read; Visual Studio's tabs and editor (not installed here); the
spoken forms with real speech.

**Writing samples and Hinglish** (2026-10-29, [ai-models.md](./ai-models.md),
[dictation.md](./dictation.md)): Settings → Commands → **Writing samples**
keeps a few things you wrote (tagged Email, Chat, Documents or any app) in
`writing_samples.json`, and the rewrite shortcut, Commands by name, Polish,
Shorter and your own transforms carry the ones for the app you're in at the
end of their system prompt, capped (about 200 tokens to a model on this PC,
500 to a cloud one); never Fix grammar only, Translate, Make it a prompt or
AI cleanup (measured at High: no help). On the on-device Qwen3.5-4B, rewrites
sounded like the made-up writer 12 of 12 times with them (0 of 12 without),
transforms 4 of 15, nothing taken from the samples in 84 calls; 2 chat
replies wrote a name in lower case like the writer's chats. With Hindi among
**My languages**, "Write in Latin letters (Hinglish)" spells Whisper's
Devanagari out on this PC (Yap's own table) before cleanup, which then tidies
it as Hinglish: 30 of 30 on the 4B (cleanup given the Devanagari itself: 25
of 30, Devanagari left 14 times), Yap's rules alone 9 of 10; the bundled
Qwen2.5-1.5B translated it into English, so a cleanup that loses the words
gives way to Yap's spelling-out (27 of 30). Unit- and
e2e-tested (`writing-samples.spec.js`, `hinglish.spec.js`; the cleanup request
without samples pinned byte for byte). Not tried yet: a real Hindi dictation
through Whisper (the cases are what Whisper writes, typed in), a cloud model
with samples (no paid calls), samples a real person wrote.

**Getting started and getting help** (2026-10-29, [frontend.md](./frontend.md),
[dictation.md](./dictation.md), [notices.md](./notices.md), [yap-bar.md](./yap-bar.md)):
the first-run setup has eight steps — the speech model, **the languages you
speak** (English only in one click; a model that covers them offered), the
microphone with **the mic quiz** (every connected mic listens to one line at
once, each judged, a Bluetooth headset's honest note, the best put first),
AI cleanup, **a calendar for meeting notes** (never again once connected or
skipped), the tray, try it, and **an optional typing test** (typed, then
said; only the two speeds kept, also on Insights). The first time Yap catches
a self-correction, lays out a list, frames an email, expands a snippet or
fixes a word from the dictionary, one **feature tip** says so, once each;
someone who has never dictated gets **first-use pointers** on the Yap bar.
The title bar's **Help** has a keyboard shortcut sheet (Ctrl+/, every binding
as set now), Microphone help, Languages, Report a problem, What's new and
GitHub; the sidebar's **"Set up meeting notes"** ticks itself (calendar, a
first meeting, an AI app) until done or dismissed; Settings → Notifications
switches each kind of tip (suggestions, milestones, feature tips, news),
each capped a day. Unit-tested (the self-correction, list and email
detection, once each, the pointers' record, the quiz's verdicts and best
mic, the checklist, the sheet, the daily caps) and e2e-tested
(`onboarding-steps`, `help`, `meeting-setup`, `bar-pointer`,
`feature-tips`). Not tried yet: the quiz on real microphones and a real
Bluetooth headset (made-up ones in the tests), the typing test and the
pointers by a person, What's new with a real update's notes.

**Meeting chips, Skills and one-tap prompts** (2026-10-29, Wispr Flow's
Notetaker; [meetings.md](./meetings.md), [chat-and-assistant.md](./chat-and-assistant.md#skills-and-one-tap-prompts-2026-10-29)):
the notepad's Ask sheet (and the Notes view's Ask bar) offers **Make me
sound smart** while a meeting records — one or two things to say, built
on the latest talk, the brief and the invite, each citing the line it
builds on (a pill opens it) — and **Make notes longer** after it (the
summary written out in more detail, every task kept, Undo); **Skills**,
saved instructions run with "/" — 15 built-ins (/followup-email, /decisions,
/risks, /coach, /todos, /weekly-recap; since 31 Oct /summary-for,
/decision-log, /open-questions, /tickets and /prd — a Chat document —,
/standup, /prep and /one-to-one — the calendar's next meeting —,
/project-update) copyable as your own, your own made
in Settings → Skills (`skills.json`) — on the meeting in its Ask box, or
across the meetings in Chat and the Meetings view's Ask bar with their own
passages (open tasks, a week, the latest meeting's talk) and Ask across
meetings' citations and checks; Chat's and the Meetings view's one-tap
prompts (Coach me, List my open to-dos, Write a weekly recap); the first
recorded meeting's two coach marks (once each, `hints.json`); a meeting's
past chat renamed from Past chats. Unit-tested (the passages, the checks,
longer notes and their Undo, every Skill rule and gathering, the coach
marks), e2e-tested with the fake model (`meeting-chips.spec.js`,
`skills.spec.js`, `coach-marks.spec.js`, `notepad.spec.js`'s chips) and the
prompts measured on the on-device Qwen3.5-4B (`yap.exe eval --chips` and the
`skills` scenarios,
[model-evals.md](../model-evals.md#meeting-chips-and-skills-29-oct-2026),
[More Skills](../model-evals.md#more-skills-31-oct-2026)). Not
tried yet: a real meeting (what's worth saying, live), a cloud model on
these prompts (no paid calls tonight).

**Skills by voice** (2026-11-03, [chat-and-assistant.md](./chat-and-assistant.md#skills-by-voice-2026-11-03)):
a Skill said to the Voice Assistant — its slash name ("slash follow-up
email"), its name with "skill" ("run my standup skill"), or a request in its
own words for one in the `/` menus ("prep me for my next meeting") — runs as
Chat runs it, in the person's languages' framing; Yap's question when it has
nothing to run on is asked out loud and answered by voice; /tickets and /prd
write their document and say where it is. Unit-tested (the matching: hits,
near-misses, the person's own Skills, seven languages, the answer said),
e2e-tested with the fake model (`voice-skills.spec.js`: a spoken /prep asked
which meeting and answered, a spoken /tickets from another app and with Chat
in front, questions that only mention a Skill's words). Not tried yet: real
speech (what the speech model writes for "slash", a Skill's name), a real
model's Skill answer heard whole, a Yap Skill said in another language by its
English phrasing (by design only its slash name or "skill" then).

**Home's and Insights' stats, kept apart from history** (2026-10-29,
[dictation.md](./dictation.md), [frontend.md](./frontend.md#views)):
a content-free row a day in `dictation_stats.json`, written for every
dictation whether or not history keeps it, so clearing history or keeping
it 24 hours keeps Insights; the history already there is counted once, and
what an older Yap saves since. Insights shows **words a minute** over
speaking time (each new history entry keeps its audio's length; older
ones are left out of the speed), time saved at that speed and how it's
worked out, **week streaks** (now and longest, the PC's own weeks), the
words AI cleanup changed and the dictionary's fixes, this month against
the same days of last month, and **Share** (the numbers as a picture,
copied or saved). **Milestones** ("You've dictated 1,000 words", once each)
go through the notice policy. Privacy & data's history switch is **Keep
dictation history: always / 24 hours / never** (24 hours asks first, then
sweeps hourly). Home has a **meetings card** (upcoming from the calendar,
the latest meeting notes, See all) and **Welcome back** after 14 days
away, with the shortcut and one new thing. Unit-tested (the weeks across
their edges and a year's end, the month spans, words a minute, the
counting and catching up, milestones, welcome back, the 24-hour sweep,
the cleanup diff's twin, the dictionary's fixes) and e2e-tested
(`insights-stats.spec.js`, `home-meetings.spec.js`, `history-keep.spec.js`).
Not tried yet: the measured speed on real dictations (it includes the
pre-roll and the pause before the stop), a week streak across a real week
start on a PC whose week starts on Sunday, and the share picture pasted
into a real chat app.

**Pinned notes, version history, transforms in notes** (2026-10-29,
[notes.md](./notes.md#pins-version-history-and-transforms-notespinsrs-notesversionsrs-notestransformrs)):
pin a note from its menu, its ⋯ or its row, and it comes first in Notes and
its folder (`note_pins.json`). Every note keeps its last 50 versions of My
thoughts and the summary (`note-versions/`), each marked how it came —
typed, dictated, Yap's summary, an Action, a transform, Chat, restored —
one kind's saves folded for ten minutes; Version history shows them with the
changes marked, and Restore (or the toast's Undo) brings one back as a
version of its own; a meeting's summary versions go with its transcript.
The saved transforms (Polish, Shorter, Fix grammar only, Translate, Make it
a prompt, your own) run on the selection or the whole of My thoughts or the
summary, from the note's ⋯ or a right-click, on the Commands model (on this
PC or the cloud), the result in place with Undo. Unit-tested (folding, the
50, deletion with the note, the pinned order, restore, retention, offsets)
and e2e-tested (`notes-history.spec.js`: pins, history, restore and Undo, a
transform on the fake model, light and dark). Not yet tried: a real
dictation into a note marked "Dictated", the on-device model running a
transform in a note, and the meeting notepad and quick note (they can call
`note_transform`; not wired yet).

**Your data, and the microphone's quality** (2026-10-29,
[privacy-receipts.md](./privacy-receipts.md), [dictation.md](./dictation.md)):
Settings → Privacy & data → **Download your data** saves one .zip (history
as CSV and JSON, notes and meetings as Markdown, chats, tasks, memory, the
Dictionary's CSV, settings with every key, token and password left out; the
audio and screenshots with a tick box that says their size) through the Save
dialog, with progress and Cancel, never uploaded; **Delete some of your
data** (2026-10-31) deletes the kinds ticked — dictation history, its audio,
stats, meetings, other notes, tasks, chats, memory, dictionary suggestions,
AI usage, network receipts, the search index, logs —, each with its size or
count, confirmed first; **Reset app** is every kind at once, keeps the
settings, dictionary, models and account, names it all first (with Download
your data first); neither needs a restart.
After a dictation with a weak signal (quiet, noisy, clipped), or on a
Bluetooth headset in hands-free mode, one tip, rarely ("Yap didn't hear you
clearly"); with a laptop's lid closed its own microphone gives way to the
next one, or Yap says why it can't hear. Unit-tested (the zip, no secret in
it, each kind of data against the files config-and-data.md names, the signal
on synthetic speech, the lid's order) and e2e-tested (`your-data.spec.js`,
`your-data-delete.spec.js`, `mic-tips.spec.js`). Not tried yet: a real laptop's lid (this PC is a
desktop), a real Bluetooth headset, the thresholds on the robot's real
speech (`desktop/e2e-real/mic-tips.real.js`, written, not run), a reset of a big
real data folder.

**The quick note** (2026-10-28, [notes.md](./notes.md#the-quick-note-notesquick_noters)):
a small floating window on its own shortcut (Settings → Shortcuts, unbound
by default), the tray's New quick note and the Notes view's Quick note, to
jot or dictate a note from any app. Saved as you type as an ordinary note
(the Quick notes folder, its first words as the title; a blank note never
kept), so Notes, search by meaning and Chat see it; it opens on the last
quick note changed within a day, else a new one; a dictation with it in
front goes in at its cursor, cleaned up, never pasted (Undo too). Unit-
tested (titles, blank notes, what it opens on, placement, an older Yap's
save, the binding, the dictation's destination) and e2e-tested
(`quick-note.spec.js`: the shortcut, Esc, autosave, Notes, Open in Notes,
dictation and Undo, the tray, Settings, a failed save, light and dark).
Not tried yet on the maintainer's PC: the global shortcut from another app
(the focus it takes, where it comes up on two monitors), and a real
dictation's Ctrl+Z (a test run never has the focus, where the text goes in
by hand).
**Since 2026-10-29, level with Wispr Flow's Scratchpad**
([notes.md](./notes.md#the-quick-note-notesquick_noters)): a tap of the
shortcut opens or hides it, a **hold** (past 300 ms, push-to-talk's tap line)
opens it and dictates into the note until the key comes up
(`quick_note/key.rs`); several notes open as **tabs** (+, ×, Ctrl+T, Ctrl+W,
Ctrl+Tab), remembered across restarts in `quick_note_tabs.json`, a tab left
alone a day closing as the window comes up; **Send to {app}** with the
app's own icon pastes the note, or its selection, into the app it came up
over, by the ordinary paste; an opt-in **quick-note button on the Yap bar**
(its empty page offers it; Settings → Yap bar). The bar's **^ menu** gained
the microphone in use with a picker in the order Yap tries them, Paste last
transcript and the language shortcuts' languages (`bar/menu.rs`).
Unit-tested (the tap and hold, chords and a lost key-up; the tabs' rules and
file; the menu's microphones) and e2e-tested (`quick-note.spec.js`: the hold
by the test shortcut and through a Yap window's page, tabs and a restart,
Send with a stand-in app, the bar button; `bar-menu.spec.js`). Not tried
yet on the maintainer's PC: holding the real shortcut in another app (the
release lands in the quick note, which took the focus), and Send's real
paste into another app (a test run pastes nothing; no robot test yet).

**Long chats, sized to the model** (2026-10-25,
[chat-and-assistant.md](./chat-and-assistant.md#long-chats-sized-to-the-model-2026-10-25)):
Chat, the Voice Assistant and a meeting's Ask threads send their history by
tokens for the model in use — its real context (the on-device model's
`n_ctx`, a server's word, a cloud model's list), about 70% of it for the
history and the question (the Voice Assistant 35%, at most 6K), after the
system prompt and tools' schemas are measured, within a plan's tokens a
minute — instead of the last 19 messages. Once a chat fills 75% of that
room, its older messages are summarised in the background by the chat's own
model (incremental, kept in `chats.json` as a cache), and the next question
carries "Earlier in this chat: …" and the latest messages; a divider and
**Show summary** in the thread, the ring drops and says "Summarised". A
paste too long for the model is refused before it's sent; every provider's
"too long" refusal is said plainly ("That's too long for Qwen3.5 4B (64K
context).") with New chat, **Give it more room** (the on-device model, when
the card has room) and Shorten what you pasted; a turn's tool results are
trimmed to the room left. Unit-tested (the budget per model, the window,
the summary's ranges, each provider's real error shape, the pre-send check,
tool-result trimming); e2e `chat-long.spec.js`, `chat-room.spec.js`; model
evaluations `chat-long-memory` on Qwen3.5-4B and Groq
([model-evals.md](../model-evals.md#long-chats-the-window-and-the-summary-25-oct-2026)).
Not tried yet in a real long chat on the maintainer's PC, nor with Claude's,
OpenAI's or Gemini's real refusals (their shapes are from their docs).

**Chat's context ring and the AI usage tracker** (2026-10-25,
[chat-and-assistant.md](./chat-and-assistant.md#the-context-ring-2026-10-25),
[ai-models.md](./ai-models.md) `ai/usage.rs`): every AI call's tokens are
counted on this PC from the answer's own counts (OpenAI-compatible `usage`,
Groq's `x_groq.usage`, Anthropic's and Gemini's own shapes, llama.cpp's
`timings` for the on-device model's speed), streamed or whole, at the one
chat call every feature goes through, by feature (cleanup, Chat, the Voice
Assistant, Commands, transforms, translation, meeting notes, notes, memory,
speaker names, briefs, search's embeddings) — in `ai_usage.json`, 90 days,
counts only — and Groq's "Usage today" meter keeps its own file as before.
Chat's composer has a ring bottom right: the conversation's last answer
(prompt + answer) against the Chat model's context (the on-device model's,
a server's word, a cloud model's from its provider's list, else the
provider's usual, "approximate"), an estimate before any answer; hover
"38% of context used"; its panel shows this chat, the last answer's tokens
and speed, a quiet "A new chat answers best" line with New chat past
80 %, and today's and the week's use by model with an estimated cost at
list prices (a dated table of Claude, OpenAI, Gemini and Groq prices);
See all opens **Insights → AI usage** (totals for today, 7 and 30 days,
by model and feature, the on-device speed by day). Unit-tested (every
provider's counts, streamed and whole; the store's days, 90-day trim and
two Yaps writing one file; the estimate; the price table's tiers and
dates); e2e `chat-usage.spec.js` with the fake AI's counts. Not tried yet
with real providers' answers or the on-device model's real speed.

**Sturdier shortcuts, and no dictation lost** (2026-10-25,
[dictation.md](./dictation.md)): **several shortcuts per action**
(Settings → Shortcuts' "+ Add another", up to 3 more keys or mouse buttons,
`moreHotkeys` — the first stays in its old field, so an older Yap sharing
the data folder keeps it); a **stuck-key sweep** in the input hook (every
5 s, on a desktop switch, after a sleep, on a minute-long hold: a key whose
key-up was lost is let go and its recording goes on hands-free, never
stopped); a **push-to-talk press under a second that grows into a chord**
dropped silently with a "Hold only {key}" tip; a **cancelled dictation
kept** a day in Home ("Cancelled", Transcribe, Keep — `recent-audio/kept/`
— and Save audio… on any dictation); a **ten-minute dictation suggests
meeting notes** (once); and optional **triple-tap for meeting notes** and a
guided **mouse-button pick**. Unit-tested (`input_hook/held.rs`'s verdicts,
`assign_more`, `tidy_more`, an older Yap's save keeping every first
shortcut, the gestures, the hints' budget, history's cancelled entries),
e2e-tested (`shortcuts-more.spec.js`: Add another, clashes, the mouse
guide, two keys through the in-page fallback; `cancelled-dictations.spec.js`:
Cancelled → Keep → Transcribe, Undo taking it out, Save audio through the
stubbed dialog, the meeting-notes tip with a shortened length;
`bar.spec.js` counts cancelled ones apart) and robot-tested with real keys
through the real hook (`desktop/e2e-real/hotkeys.real.js`: a second key, a
key-down whose key-up the hook never heard — swept, hands-free, the next
press pasting it —, a short press growing into a chord). **Not yet
tried**: the sweep after a real lock screen, UAC prompt or sleep (the
robot stages a lost key-up; a desktop switch can't be staged), a real
mouse's side button held for push-to-talk, and the triple-tap starting a
real meeting.

**Meeting transcript, audio and tasks, the rest** (2026-10-25,
[meetings.md](./meetings.md), [notes.md](./notes.md)): a meeting's audio
**exported** (one FLAC or WAV with both sides, or each side; the notepad's ⋯,
the Meetings and Notes menus); a transcript line **reverted, deleted with
Undo, or split** at the cursor, Transcribe again and the refine keeping all
three; a meeting's **Tasks tab** (done of total, add, Complete all) and the
Tasks view's **add** and **Archive done**, the person's tasks in `tasks.json`;
**"Delete meeting transcripts after"** 30 / 90 / 365 days (Privacy & data,
off), keeping notes, summaries and tasks, the audio going with it and the
search index swept; **"About N minutes of recording left on this drive"** and
a clean stop when the disk is full; and the saves' rest — notes.json written
off its lock, meeting audio's `.json` through `saving.rs`, Enhance's summary
and calendar add/disconnect saying a failed save. An older Yap sharing the
data folder keeps the tasks, the splits and the deletions (unit-tested with
its notes.json shape). Unit- and e2e-tested (`notes-edit`, `tasks`,
`notes-retention`, `meeting-guards`, `notepad`, `right-click` specs; the real-STT
`meeting-audio.real.js`). **Not yet tried**: a real disk filling up, an
exported hour-long meeting opened in other apps, the Save dialog itself
(test runs name the file), retention over a real year of meetings.

**Smarter about the call itself** (2026-10-29,
[call-detection-and-guards.md](./call-detection-and-guards.md),
[meetings.md](./meetings.md)): **"Teams is using Contoso H2 but Yap is using
Northwind Audio"** (Windows' audio sessions per microphone; once per call
and pair; **Use Contoso H2** for this meeting; never a software mic or a
closed laptop's own); **muted in the call**, "Yap can't hear your mic"
stays quiet (the call's mute button through UI Automation, or its mic
muted in Windows; read only while "You" is quiet); **the PC asleep**
mid-meeting: paused cleanly, "Your PC was asleep for 12 min" in the
transcript in its place, Resume / Summarise on wake; **"Switch to Zoom?"**
when another app's call starts while one records; **"Stop taking notes?"**
instead of an ending when the call still looks on (it still plays, its tab
is still there), and the same app's call back within 2 minutes of Yap's
own stop carried on in the same note; **"Start notes automatically for
Teams calls?"** once, after the third meeting of an app's calls stopped by
hand. Network loss mid-meeting leaves no gap (speech is transcribed on
this PC); nothing to mark. Unit-tested (the call's mic, a mismatch once per
pair, the mute buttons, the line's place, the 2-minute window, the switch
and the ending's rules, the offer's rule) and e2e-tested with stand-ins
for Windows (`call-smarts.spec.js`: `e2e_call_audio`, `e2e_sleep`,
`meeting_detect_simulate`). **Not yet tried with a real call**: which
process holds Teams' (new Teams), Zoom's and Meet's audio session, and
whether they keep it active while muted; the mute buttons' real names and
whether Chromium exposes Meet's in a background or minimised window (and
Teams' new client at all); whether Teams and Zoom keep an output session
active after a call ends (it would make every ending "Stop taking notes?");
a real sleep and wake, Modern Standby among them (does Windows send the
suspend notification, and in time to stop the streams); "Use" opening the
call's device by its name.

**Trust: network receipts and Report a problem** (2026-10-24,
[privacy-receipts.md](./privacy-receipts.md)): every request Yap makes goes
through `privacy/net.rs` (a unit test fails on any that doesn't), recorded by host,
purpose, feature, status and bytes — never content — in `connections.json`
for a week; Settings → Privacy & data → Network connections lists them by
purpose and host, cloud and on this PC alike, with a filter and Clear.
Settings → About → Report a problem builds a diagnostic .zip (system, an
allow-listed settings summary, connections, errors, 3 days of `info`+ logs
scrubbed), shows it before it's saved through the Save dialog, uploads
nothing, then offers GitHub's bug form with Yap's version, Windows and the
graphics card filled in. Unit-tested (the recorder on
a real local request, the store's folding and roll-over, hosts without
paths or queries, a bundle seeded with fake keys and personal details
holding none of them) and e2e-tested (`desktop/e2e/network-receipts.spec.js`: a
cloud call and one on this PC through fake servers, the filter, light and
dark, Clear; the preview, Save, the zip searched, the issue page). **Not
yet tried**: the list over a real day of use (a real cloud provider, the
updater's real check against GitHub, a model download), the real Save
dialog and Show in folder.

**AI cleanup that sounds right with no set-up** (2026-10-24,
`ai/cleanup_styles.rs`, ai-models.md): **styles by app** — Email formal, Work
and Personal chat casual, Documents formal, AI prompts literal (no
"please", nothing rephrased, never answered), Terminal commands as said,
everything else in the speaker's own words — each kind a cleanup profile
with built-in apps (programs, and web apps by their tab's title; coding
CLIs and shells as `pasting/app_kind.rs` reads them), editable in Settings →
Language Models → Dictation cleanup → Styles by app with You say / Yap
types examples; the person's own app rules win as before; filler alone
asks no model. **Offered in first setup** (on this PC when the graphics
card runs the recommended model, else the cloud with what goes there;
nothing on until chosen) and once, as a tip, to someone with cleanup off
on a PC it fits. Existing installs keep cleanup as they had it; someone with
their own body keeps it everywhere (styles off for them). Model
evaluations (`--styles`, docs/model-evals.md "Styles by app"): 22 cases
per kind and tone passing 55 % → 100 % on Qwen3.5-4B, 62 % → 100 % on
Groq's gpt-oss-20b (8 cases), 55 % → 73 % on Qwen2.5-1.5B, at no time a
dictation would notice (+7 ms on the card). Unit-tested (category detection, resolution, lines,
fitting, the offer), e2e-tested (`cleanup-styles.spec.js`,
`cleanup-offer.spec.js`), robot tests written (`cleanup-styles.real.js`:
a web mail page, a chat page, a plain page, PowerShell, the Claude Code
stand-in). Not yet tried with a real voice in real Outlook, Slack or
WhatsApp, nor the 1.5B on a PC without a graphics card day to day.

**Cleanup strength, smart formatting, a transform on every dictation, the
text before the cursor** (2026-10-25; `ai/cleanup_strength.rs`,
`ai/cleanup_format.rs`, `dictation/transforms.rs` `for_dictation`,
`ai/cleanup_context.rs`): None / Light / Medium / High in Language Models →
Dictation cleanup (a config from before cleans at Medium, exactly as it
did); a spoken list ("first … second … third", "one, two, three", "bullet
points") as a list and an email's greeting and sign-off on their own
lines, a sentence with numbers left alone; one saved transform after
cleanup on every dictation or in one kind of app (off by default, never in
a terminal); a sentence or two before the cursor sent to a cleanup model on
this PC, and to a cloud one only with Privacy & data's switch (off), named
in the network receipts and "What leaves this PC". Model evaluations
(`--strength`, docs/model-evals.md "Cleanup strength and formatting"): 36
cases 64 % → 96 % on Qwen3.5-4B, 53 % → 75 % on Qwen2.5-1.5B (a busy
processor), 1/9 → 7/9 on Groq's gpt-oss-20b. Unit-tested (strengths, the
list and email cues, the layout, the bounded text and its echo, the
transform's rules), e2e-tested (`cleanup-strength.spec.js`: the row and a
config from before, each strength's line through the fake AI, a custom
body, lists and emails laid out, the transform on every dictation, the
switch, its row and the receipts). Not yet tried with a real voice, nor
robot-tested with a real field's text before the cursor (the read is
`selection.rs`'s, which the robot tests cover for fitting the paste), nor
High on a cloud model day to day.

**Dictation polish** (2026-10-25, Wispr Flow's by behaviour): **Paste last
transcript** and **Copy last transcript** on shortcuts of their own
(Settings → Shortcuts, unbound by default; Copy last also in the tray; the
copy out of Win+V history, `pasting/last.rs`); **"Taking longer than
usual…"** on the bar when the transcription or the AI cleanup runs well
past this PC's usual time — measured (`stt_speed`'s timings, this
session's dictations and cleanups), 2.5× + 1 s, never before 4 s — with
**Skip cleanup** for a slow cleanup, local or cloud (`dictation/slow.rs`);
**the 15-minute limit** warned a minute before on the bar, then stopped,
transcribed and pasted back into its own window (or left on the
clipboard) with **Recover text** (`dictation/cap.rs`; before, the buffer
stopped growing with only a log line); **a level meter that moves for
whispers** (`dictation/meter.rs`: dB over the mic's noise, gently
compressed); **"Hold on, still transcribing…"** when the shortcut is
pressed during a transcription. Tested: unit tests (the meter's scale and
floor, the usual time and its threshold, the limit's crossings and words,
the shortcuts' clash rules); e2e `dictation-polish.spec.js` (8: the
Settings rows, both shortcuts through `e2e_shortcut`, a slowed stub
transcription, a slowed fake cleanup skipped from the bar, an 8 s limit
with Recover text, whisper and full-scale tones on the waveform, Hold on);
robot (`last-transcript.real.js`: Paste last into the test pad and an Edge
text box, Copy last's private clipboard; `dictation-extras.real.js`: a 2 s
limit pasting a spoken dictation, Recover text's clipboard). Not yet tried
by hand: the shortcuts on a real keyboard, a real slow model (a big local
model's first cleanup, a slow network) and a real 15-minute dictation; how
the whisper meter looks with a real quiet voice on different mics.

**Trusting a dictation** (2026-10-22): **the speech engine's device on each
PC** (`dictation/stt_speed.rs`: a one-time background benchmark per model at three
dictation lengths, Settings → Speech-to-Text → Speed "Runs on: graphics card
— fastest for your dictations on this PC (150 ms vs 280 ms)" with Automatic
/ Graphics card / Processor; everyday lengths decide: the graphics card
unless the processor takes ≥ 20 % less time at both 3 and 11 s, weighed by
the person's own dictation lengths for the line). **Parakeet on DirectML
made ~3× faster** (vendored transcribe-rs, `vendor/transcribe-rs/YAP.md`):
the decoder loop and preprocessor on the CPU, the encoder's input padded to
the one length it planned for at load. On this PC (RTX 5070 Ti, Ryzen 7
9800X3D, the processor ~35–40 % busy with the owner's apps; release build,
the call a dictation makes, devices interleaved, medians of 7 warm runs,
each a new length), at 2.9 / 11.1 / 35.6 s of speech: V3 on DirectML
441 / 630 / 1,244 ms before → 133 / 158 / 578 ms after, the processor
140 / 424 / 1,743 ms; V2 128 / 161 / 564 ms vs 125 / 421 / 1,749 ms. The
words are the same (V3 identical on every clip; V2's 11-second clip varies
a comma between runs, as it did before and on the processor). The first
dictation after a load: ~0.17 s on DirectML (was ~0.8 s, and ~2.6 s for
the process's first) — the load takes ~0.8 s longer for it (~3.3 s, the
encoder planning at load). Automatic picks the graphics card for both;
Whisper large-v3 (q5_0) stays on Vulkan (345 / 805 / 2,279 ms warm; on the
processor one 11-second dictation took 16 minutes, so it isn't tried beside
a graphics card that's quick warm). Processor load slows the processor path
only: the benchmark waits for a processor under 50 % busy, and a narrow win
never moves a model off the graphics card. **Parakeet's runs of one token
fixed** (2026-10-27, vendored transcribe-rs reads the TDT durations): a
day's 12 real dictations and the speed clip replayed through `yap.exe
partials-dump` on V2 and V3, before and after — 4 of the 12 had a token
said ten times a frame ("d d d…", "how how how…", "h h h…") in the final
text or the live preview; after, none. Otherwise the same words, but for a
stutter or a doubled small word gone ("th thing", "to tool calling") and
one unsure word on each side ("Imogene" → "Imogen", "Siobhan" → "Sivan" in
the speed clip; "a nightly" → "nightly"). Unit tests on the decode's frame
step; not yet in the robot's STT spec. **"Use what
I said"** (`pasting/as_said.rs`: the shortcut, the bar's offer, the tray's paste as
said), checked by the robot in the test pad, Notepad, an Edge box, a chat
app and its contenteditable (swapped) and in a terminal, after an edit and
with another window in front (refused, copied). **What the AI changed, and
undo it later** (2026-10-23): Home's "AI edited · N changes" on a dictation
whose words cleanup changed opens into a word diff (`lib/core/wordDiff.js`,
history's `said`), with **Paste what I said** (the latest dictation swapped
in its app within 2 minutes, its window brought back; any other copied) —
the diff unit-tested (`word-diff.spec.js`), the Home UI e2e-tested
(`home-ai-edits.spec.js`, light and dark), the swap from Home a robot test
written (`as-said.real.js`), not yet run by the coordinator nor tried by a
person (the window brought back to the front from Home is the part only a
person's click shows). **Rewriting the last dictation** (2026-10-23): the
rewrite shortcut with nothing selected, within a minute of a dictation in
that window, rewrites it in place (the paste still ending at the cursor,
else nothing pasted and said) — the rules unit-tested (`as_said::
rewritable`, `keep_spaces`), robot tests written (`rewrite-last.real.js`:
the test pad, an Edge box, a contenteditable, typed since and the cursor
moved refused, a selection or another window as before, a terminal never),
not yet run; not yet tried with a real voice and AI model. **Asking about
selected text without replacing it** (2026-10-31; Wispr Flow's Command Mode,
its "Lens"; `dictation/ask_or_edit.rs`, `chat/assistant/selected.rs`): the
rewrite shortcut on a selection with a question said ("what does this
mean?", "summarise this", "translate this for me") answers on the Voice
Assistant's path — spoken when Speak replies is on, the bar's card, kept in
Chat with the selection as its quote — and never pastes; only a clear edit
replaces it (a rule in seven languages, then the Commands model's
`{"action": …}`, in doubt answered; read-only text always answered;
Settings → Commands' "Answer questions about the selected text", on); and
**Ask about the selection**, a shortcut of its own (unbound by default,
read-only text too, "Select some text first"). The rule (a table in
English, French, German, Spanish, Italian, Portuguese and Dutch), the
reply's parsing, the route and the shortcut's binding unit-tested; Settings,
the Help sheet, a question answered with its quote and nothing pasted, an
edit still replaced, the model's choice and its doubt, read-only and the
shortcut e2e-tested (`ask-selection.spec.js`, with stand-in selections); a
robot test (`ask-selection.real.js`: a real Edge box and a web page, the
text and the clipboard checked unchanged) passing since 31 Oct — its first
run found a web page's text, its focus on a block of the page, taken for a
text box (fixed: the selected range's own `IsReadOnly` decides,
`selection::selection_is_read_only`); not yet tried with a real voice,
model or app, nor in Chrome itself. **Saved
transforms** (2026-10-24, `dictation/transforms.rs`): one-key rewrites without
speaking — Polish, Shorter, Fix grammar only, Translate to a language you
pick, Make it a prompt, and your own — on the selection or (nothing
selected, the rewrite shortcut's rules) the last dictation, never in a
terminal; their own shortcuts (12 input-hook slots), the tray's
Transforms menu, the bar's "Polish ✓ · Undo". The rules (slots and
clashes, what a transform works on, the model's preamble stripped)
unit-tested, the Settings list and every outcome e2e-tested
(`transforms.spec.js`, through test hooks), the built-ins' prompts
measured on the 4B and Groq's gpt-oss-20b (docs/model-evals.md "Saved
transforms"); robot tests written (`transforms.real.js`: the test pad, an
Edge box and a contenteditable, Translate on the last dictation, a
terminal refused, the bar's Undo), not yet run; not yet tried by a person
(a real shortcut press, the tray's menu bringing the app back). The spoken
"undo that" / "revert" was left out: "revert" alone is a real message, and
"undo that" reads as "delete it" in Windows' own voice commands. **My
languages** (2026-10-25, `dictation/languages.rs`; Settings → Dictation →
My languages): the languages you speak picked from a search, which
installed speech model covers which and the one to recommend (the model is
never changed for you), the main shortcut on Auto or one language,
language shortcuts (a key that dictates in a language, or pastes it
translated by the AI: on this PC or in the cloud), cleanup told the
dictation's language, and the nudge ("You spoke French · Add it to My
languages?"). Whisper picks the likeliest of your languages from its own
detection (74 / 56 ms for large-v3 on an RTX 5070 Ti: the work it already
did when not given a language); Parakeet V3 and SenseVoice recognise the
language by themselves, Canary and Cohere are told your first language,
Parakeet V2 (English only) is unchanged — only Whisper says what it heard;
for the others the nudge reads the language from the text (2026-10-31,
`languages/text_id.rs`: function words and whatlang's trigrams agreeing,
five words at least; measured on 421 fictional sentences in 29 languages
and 60 tricky English ones: never a wrong language, never an English one),
and an English-only model's says "Parakeet V2 only knows English" — once,
the first time one of your languages is recognised, "Yap recognised
French". The rules (plans, slots, coverage, the nudge's limits, the
language line, the leading filler, the text's gate) unit-tested; Settings,
a translating shortcut through the fake AI (and through the stub speech
engine), the AI failing and the nudge in the main window and on the bar,
Parakeet V3's French read from its text (and through the stub engine's
transcript), Parakeet V2's offer and the one-time tip e2e-tested
(`languages.spec.js`); not yet tried on Parakeet V3's or V2's real output
from real speech; the prompts measured
on the 4B (cleanup 27/27 after vs 21/27 before, translation 12/12), the 1.5B
(0/27 → 15/27: it still writes German in English) and Groq's gpt-oss-20b
(13/13, docs/model-evals.md "My languages"); robot tests run with Whisper
large-v3 on English speech (`languages.real.js`: heard as English with
French alone picked, the nudge offered, English added, a shortcut fixed to
English with no detection asked). Not yet tried by a person: a real
non-English voice (Windows' text-to-speech here speaks only English), a real
key press of a language shortcut, Parakeet V3 or Canary with several
languages. **A day of dictation audio**
(`dictation/recent_audio.rs`): failed dictations listed, Run again (any installed
model) and Play in Home, a crash mid-dictation recovered at the next start —
e2e-tested on the stub engine (`dictation-trust.spec.js`), Run again on real
speech not yet tried by a person.

**Transcription is REAL and GPU-accelerated** (no longer a stub in `engines`
builds), and the dictation pipeline around it is complete: multi-engine STT
(Whisper/Vulkan + ONNX/DirectML), the 14-model registry + manager, recording modes
(push-to-talk with double-tap hands-free and coaching tips, 2026-10-17), a dead-mic
watchdog (reopen, then "No sound from <mic>"), **microphone management**
(2026-10-25, `dictation/mics.rs`: an order of microphones — the first
connected, then Windows' default —, "Contoso H2 connected · Use it for
dictation?" for a new one, "Using …" when the order switches by itself, and a
microphone unplugged mid-dictation ending it, its words transcribed, pasted
only into their own window and kept, the next dictation on the next one; a
meeting moving to the next microphone with a marker — unit-tested, e2e-tested
with made-up devices (`mics.spec.js`, `meeting-mic.spec.js`); Core Audio's
real notifications, a real USB headset pulled out mid-dictation and a
Bluetooth headset in the order are not yet tried by a person),
language/translate, **AI cleanup** (BYO key or local sidecar — Qwen3.5 4B on a capable
graphics card, else Qwen2.5 1.5B, 2026-10-18, chosen and measured with the model
evaluations; cleanup ~0.34 s a dictation on the 4B, ~0.13 s on the 1.5B, on an RTX
5070 Ti; since 2026-10-25 **loaded when it's needed** — from the start of a
dictation that will use it, freed after 15 idle minutes, at launch only with "Load
the on-device model when Yap starts" on (`ai/local_llm/on_demand.rs`): the 4B was up
3.2–3.3 s after launch on that card with its file in Windows' cache (llamafile 0.10.6,
Yap's own arguments, MTP), its first request 0.77 s (cold) and the next 0.19 s, so a
dictation longer than ~3 s hides the load; unit- and e2e-tested with a stand-in
(`local-on-demand.spec.js`), the first use after a cold boot and a weaker card not yet
measured) with per-app routing +
named profiles + per-profile model choice, **Commands** (the rewrite shortcut +
the agent's name in a dictation; "Voice Agent" until 2026-10-18), the **Voice
Assistant** (`chat/assistant.rs`, 2026-10-18: its own shortcut, ask Chat out loud
from any app and hear the answer, a bar capsule and card, follow-ups,
barge-in, off (and Yap silent) during a meeting recording or a call; the rules unit-tested and the whole
flow e2e-tested from a staged transcript with the main window hidden and
in front — not yet asked with a real mic and heard on speakers; a pause
ending a question, added 2026-10-23, was removed 2026-10-25 at the
maintainer's request: thinking pauses cut questions short), **opening
apps when asked** (`apps.rs`, 2026-10-18: "open Teams" in Chat or out loud,
from the Start menu's list, with no model needed; nicknames, apps switched
off, the `open_app`/`list_apps` tools; matching and the request patterns
unit-tested, this PC's real list indexed read-only, the flows e2e-tested
against a stand-in list — never launching anything; same day, games: a
desktop app opens through its Start menu shortcut (World of Warcraft's
launcher had lost its `--productcode`), numbers and sound-alikes ("boulders
gate three"), "play X", "open it again", Yap answering "yes" / "the second
one" to its own questions, a yes to the model's offer as consent, lighter
tool steps for Groq's rate limit, no "Opening…" from a model that can't —
checked with real shortcut launches in a temp folder, not yet with a real
game), **spoken replies** (`voice/tts.rs`, 2026-10-18: Chat's answers read
aloud in Windows' voices — the Voice replies toggle, ▶ on every answer,
"only when I asked by voice", hands-free talk-back, barge-in; text prep, the
queue and the decisions unit-tested, synthesis checked silently on this PC's
voices, the whole loop e2e-tested in test mode; not yet heard on speakers
by a person) with **Kokoro** as the natural local voice and the default
(2026-10-18: Kokoro-82M v1.0 fp32 on Yap's `ort`, CPU; measured on this PC
— Ryzen 7 9800X3D, release build, 4 threads: ~0.6 s to load + 0.17 s for a
lexicon, a 5.4 s sentence in 0.71 s, the research answer at RTF 0.12 (0.18
at 2 threads, 0.31 at 1), its first 6 s piece ready in 0.75 s, a stop ends
a sentence being made within ~10 ms; Parakeet round trip of the research
answer after the text pass: 0 misread words for af_bella / bf_emma /
bm_george (before it, "£12,400" lost its "pounds"); the download, the
Settings rows and the fallback e2e-tested against a local server, the real
download and msiexec unpack checked once; not yet heard on speakers by a
person) and **ElevenLabs** as an optional cloud voice on the person's own
key (2026-10-22, `voice/tts/elevenlabs.rs` + `voice/tts/cloud.rs`: streamed PCM per
sentence, the account's voices with ▶ samples, Flash v2.5 by default,
usage; any failure hands the answer to the local voice with one notice, or
a notice and silence without one; request building, PCM, errors and the
fallback rules unit-tested against an in-process stand-in, Settings and
the reply/fallback flows e2e-tested against `fake-elevenlabs.js`; first
audio measured on this PC with `first_audio_latency`: Kokoro af_bella
1.4 s cold / ~0.43 s warm for the preview sentence, ElevenLabs' path
< 1 ms of Yap's own on top of the service's answer; not yet tried with a
real key), **Read aloud, anywhere** (`voice/read_aloud.rs` + `voice/tts/marks.rs`,
2026-10-22: the selection in any app, a note or a Chat answer read in that
voice with a karaoke reading card on the Yap bar; word timing from Windows'
own word cues, ElevenLabs' `with-timestamps` alignment, else from Kokoro's
audio — measured silently against Parakeet's word times (itself −21 ms from
Windows' real cues): Kokoro's karaoke a median 100 ms off, 71 % of words
within 150 ms;
the selection read for real by the robot in the test pad, Notepad and an
Edge page, a terminal never by Ctrl+C; the card, karaoke, ⏸ ⏭ ⏮, speed,
Esc, a 30,000-character text made a sentence ahead, e2e-tested; not yet
heard on speakers by a person, nor with a real ElevenLabs key or a PDF
viewer), combo hotkeys, the audio pre-roll (anti first-word clipping), **live
streaming partials** (sliding-window, on by default, word-paced overlay reveal —
validated live 2026-07-10), transcription history + stats, cleanup presets,
**other apps silenced or paused while you dictate** (`dictation/mute.rs` + `dictation/media_pause.rs`,
2026-10-17: per app after the start chime, never calls, back to exactly
their level after the stop chime; the rules unit-tested, the volume drop and
restore and the pause and resume checked by the robot on an Edge page it
opened; since 2026-11-03 every media wait bounded and no lock held across
them, unit-tested over stand-in sessions that answer late or never — not
yet seen against a really hung session), **sounds in packs** (`dictation/sound.rs`, 2026-10-31: Classic, Soft,
Crisp and Minimal for a dictation's start, stop, hands-free and cancel, an
error, "Taking longer than usual", meeting notes' start and stop and a bar
card; every pack's lengths, levels and start/stop contours unit-tested,
Classic unchanged sample for sample; Settings, ▶ and which sound each
moment plays e2e-tested in test mode, which plays nothing; not yet heard on
speakers by a person, nor a meeting's start sound checked absent from a
real loopback recording),
the dictionary's **snippets**, the **"press enter" voice command** and a Whisper
vocabulary ranked by use (2026-10-17: unit-tested, the Dictionary/Settings UI
e2e-tested, not yet tried with real speech), **terminal & coding-CLI pasting**
and **no full stop on short chat messages** (`pasting/app_kind.rs`, 2026-10-17:
classification and text rules unit-tested, checked read-only against this PC's
real windows, the Settings switches e2e-tested; not yet dictated into a real
terminal or chat app), **word suggestions from your corrections** (`dictionary/learn.rs`,
2026-10-17: fix a word Yap typed and it offers to add it to the dictionary;
the same day aligned with Wispr Flow's measured mechanics — a 60 s watch of
the whole field that survives switching apps, the drift gate, the last good
edit judged however the watch ends (sent, Enter, time), 4-word corrections,
no contractions, removed words never offered again; the rules and the
watch's ends unit-tested, the prompt/Add/toggle/bar card, a fix-then-send
and a removed word e2e-tested through staged edits and field reads, the UIA
reads and Windows' spell checker by `--ignored` tests on hidden windows —
not yet tried in real apps),
**the Dictionary view for hundreds of entries** (`views/dictionary/`,
2026-10-25: search with Ctrl+F, stars (starred words lead the Whisper
prompt) and four remembered sorts, select several with a bar for Delete…
with Undo, ≈ and Export…, Import… / Export… as CSV or text with a preview
of what's added, already there, spelled differently and left out; the
parsing, sorting and Undo rules unit-tested, the view e2e-tested in light
and dark with 2,000 entries measured quick in the stub debug build; not yet
tried with a file exported from another app or by hand in Excel),
**the dictionary learning more by itself** (2026-10-25,
[dictionary.md](./dictionary.md)): **one entry, several ways it's heard**
(`dictionary/variants.rs`: the exact and near-miss passes take every one,
the Whisper prompt the word once; a row per way on disk, grouped in the
view, so an older Yap sharing config.json keeps every one — unit-tested
against a stand-in older reader; import/export a row a way and back; a word you fix that the
dictionary writes, heard a new way, offered as another way it's heard),
**your own name** (About you) a hidden term for the names pass and the
Whisper prompt, **names spelled far from how they're said** ("Shivon" →
Siobhan, `dictionary/spoken_names.rs`; ~200 everyday sentences and other
people's names measured unchanged with this PC's spell checker), **"Type
that often? Save it as a snippet"** (`dictionary/snippet_offer.rs`), a
**summary's word swap** offered at Done, and **snippets' length and
warnings** — the rules unit-tested, all five e2e-tested through the stub
engine's dictations (the snippet offer's bar card too); not yet tried with
real speech, a real week of dictations, or text typed after a real paste
(the watch's `typed_after` is unit-tested only),
**rich snippets** (2026-10-31, `pasting/rich.rs`: bold, italic, links and
lists in Yap's markdown subset, pasted as CF_HTML beside the plain text
except into terminals, code editors and AI prompt boxes; the Dictionary
view's formatting bar and preview) — unit-tested (the subset, escaping,
CF_HTML's offsets read back, which apps), the promise of both formats in
`read_check.rs`'s private clipboard round trip (run), the view and the
per-app choice e2e-tested; the robot spec `rich-snippets.real.js` (Edge's
contenteditable, the pad's RichEdit, PowerShell) written but not yet run,
and not yet tried in a real Outlook, Word, Gmail, Teams or Slack,
the Groq usage meter, and the installer + auto-updater (background checks + download
while Yap runs, "Restart to update" from toast/tray/About/Windows notification —
`updates.rs`, 2026-10-05) + portable mode + release CI (since 2026-10-25 every
release also carries `SHA256SUMS.txt` and a build provenance attestation for the
installer — actionlint-checked and dry-run against v0.1.0, not yet through a real
release or nightly run; [updates-and-release.md](./updates-and-release.md)).
The **Yap bar** (`bar.rs`, 2026-10-05, after Wispr Flow's Flow Bar) is the
always-there surface: a pill above the taskbar on the cursor's monitor,
clickable only where it draws, never focused, hidden over fullscreen apps,
with Dictate / Meeting notes on hover and Yap's notices as cards (call prompts
as Wispr's "Meeting detected" card) — e2e-tested with real-window checks of
its ex-styles and hit-testing, and real mouse clicks on its cards (✕, buttons,
a call card's ^ menu, a click as a card appears) robot-tested in
`desktop/e2e-real/bar.real.js` (2026-10-21); multi-monitor moves, DPI mixes and games
still want a hands-on pass.
On top of that, the main window is now a full **ControlPanel** (Home dictation feed
w/ Ctrl+K search, Chat, Notes, Upload, Dictionary, Settings as an always-mounted
modal, app-wide toasts): local audio-**file** transcription (Upload — `dictation/media.rs`
Symphonia decode + chunking; since 2026-10-24 the job, like a speech model's
download, outlives its view: leave mid-job and come back to its progress,
Cancel and result — e2e `upload.spec.js`), an **AI Notepad** (`notes.rs` — folders/actions/
participants/transcripts, an Actions engine, ActionPicker/ActionManager, attendee +
folder management, markdown export, an embedded per-note chat), a **meeting
recorder** (`meetings/recorder.rs` — mic + WASAPI loopback → You/Them transcript, cut in
pauses, speaker echo flagged, corrected with the dictionary like a dictation;
hotkey dictations kept out of "You" with a "You dictated here" marker; "Them"
follows Windows' default output device, both sides kept on one clock; a side
quiet for 3 minutes while the other talks gets a warning — all e2e-tested in
`meeting-audio.spec.js`, the real device switch only through a simulation
hook so far; `meetings/summary.rs` — rolling ~10-minute digests
while it records, then **End meeting & summarise** → an **action plan** with a
section per person + Decisions / Open questions / Unassigned, every AI call
within an 8k local context whatever the length; e2e-tested with a two-hour
meeting against a fake AI, and once with real speech through Parakeet
2026-10-05) with **call detection** (`calls/meeting_detect.rs`
— Teams/Zoom/Meet/Slack/Discord/Webex… taking the mic → "Record notes?", the
call ending → "Stop and summarise?"; per-app choice (work apps on, Discord &
co. off, "Don't ask for X" on the prompt), a pop-up or quiet style, a 30 s
fade, and a tray item; e2e-tested via a simulation hook, the
registry signal checked read-only on the test PC, no real call yet),
**guard rails** (`calls/meeting_guard.rs` + `calls/capture.rs`, Wispr Flow's Notetaker
settings: meeting windows hidden from screen capture while recording, a
2-hour maximum length with a "Keep going" warning, an optional auto-stop
when a recorded call ends, and the Win+Alt+M meeting shortcut;
e2e-tested, the capture flag also checked once with a desktop capture of the
overlay, a real screen share not yet; 2026-10-17: a meeting quiet for 10
minutes ends after an "Ending notes in 30 s…" countdown, and "Still in
your meeting?" check-ins after a calendar meeting's end and an hour in —
rules unit-tested, e2e-tested in seconds through the notepad, the bar and
a local iCal feed, not yet in a real meeting) and the **meeting notepad**
(`meetings/notepad.rs` + `Notepad.svelte`, Phase 8, 2026-10-05: a window docked to the
right of the screen when a meeting starts, in Wispr Flow's measured layout —
My thoughts synced with Notes, the live transcript in grouped bubbles with
paused/dictated dividers, search and copy, the summary written by Rust in
steps with a Retry, the Ask sheet ("What did I miss?" since you last looked,
questions, 👍 👎 kept locally; one-tap helpers, 2026-10-17: Questions to ask
while recording, a plain-text Follow-up email and Gaps and risks after, also
on a meeting note in Notes — e2e-tested against the fake AI, not yet tried
with a real model), the AI meeting title, "Started by mistake?"
Keep/Discard (on the Yap bar when no window is on screen), the ⋯ menu,
local Share (copy, .md, email), delete, an editable consent message, split
screen with the call now or when joining (a glass preview on hover); every
stop, Yap's own included, writes the action plan in Rust without bringing up
the main window; e2e-tested in `notepad.spec.js`, split screen and its
preview unit-tested only), **meeting audio kept on disk** (`meetings/audio.rs`,
2026-10-23: both sides as lossless FLAC from Yap's own small encoder,
written as they're captured, dictations blanked, 14 days by default — a
crash loses nothing: the next start offers to transcribe what never became
lines, then summarises; "Transcribe again" on the current model keeps the
notes, the summary and names on matching lines; ▶ plays a line; Settings →
Meetings keeps, ages and deletes it; unit-tested, e2e-tested with a killed
and restarted test instance, the sizes measured on Windows TTS speech
— not yet with a real call, a power cut, or hours of audio), **meeting notes
you can fix** (`notes/edits.rs`, `notes/tasks.rs`, 2026-10-24: a transcript line's
words fixed in the notepad or the Notes view — marked edited, what Yap heard
kept, ▶ still plays it, kept through Transcribe again, offered to the
dictionary by "Suggest words from your corrections"; the summary edited in
place and never written over unasked — regenerating asks, a resumed
meeting's end keeps it, "New since this summary · Update"; the action plan's
tasks ticked in place, kept through a new summary, and a **Tasks** view
across meetings by meeting or person with "Said at" back to the line; read
only over the local API and MCP; unit-tested and e2e-tested in
`notes-edit.spec.js` against the stub engine and a fake model — not yet by
hand in a real meeting, nor with a real model's plans in their many
layouts), **summaries in the meeting's language and an Ask chat that's
kept** (2026-10-25: the meeting's language read from its words — else your
first language, else English — the notes written in it with English
headings, a topic recap and a reason per decision, the checks working in
any language; measured on Qwen3.5-4B and Groq's gpt-oss-20b with
`--summaries`, French and Spanish meetings in English before, in their own
language after; a meeting's Ask thread kept with it — after a restart, in
the notepad and in Notes, New chat / Past chats, deleted with the meeting;
"Back to Yap's summary" with Undo; 👍 👎 with "What was wrong?", on this PC
only; Ctrl+F in a summary; "Copy for email" as rich HTML and text;
"Your summary is ready" on the Yap bar when no Yap window is in front;
unit-tested and e2e-tested in `notes-summary.spec.js` against a fake model —
not yet in a real meeting in another language, nor pasted into a real
Outlook or Gmail),
and since
2026-10-24 a **transcript you can trust**: a chunk that fails to transcribe
is a marker with Try again, never silence, the person told once
(`meetings/recorder.rs`); one recorder however many starts at once, the note being
recorded never deleted (the local API included); the warm engine lent in
turns, so a dictation during a meeting's chunk waits for it instead of
loading a second copy (`pipeline::EngineCell`); and the **refined
transcript** when a meeting ends (`meetings/refine.rs`: when chunks failed
or a more accurate model is installed for its language, or always; the
summary first unless the transcript has holes, then "Update summary"; low
priority, cancellable) — unit-tested (the races and the engine lease fail
on the old code), e2e-tested with a forced chunk failure, the three
settings, a dictation mid-refine and two starts at once; the real-speech
robot test is written, not yet run; not yet tried in a real meeting,
and an **AI Chat** surface (`chat/chats.rs` + eager
keyword-RAG over notes, plus a **tool-calling agent loop** in `chat/tools.rs` — nine tools,
including safe partial note edits (search → exact-once replace, `chat/note_text.rs`),
≤20-step loop, gated to cloud or ≥4B local models). An **MCP server** (`integrations/mcp.rs`,
`yap.exe mcp`) lets Claude, ChatGPT desktop/Codex, Gemini CLI, Cursor, Claude Code,
VS Code and Windsurf read meetings and notes (never dictations) through the local
API, added in one click from Settings → AI apps (MCP) (`integrations/mcp_clients.rs`); tested in-process,
against the real binary and end to end (2026-10-05), not yet with a real AI app.
The **calendar** (`calendar.rs` + `calendar/`, Wispr Flow's, local-first,
2026-10-05): Google Calendar in one click (read-only, PKCE, loopback) or any
private iCal link (Outlook's published calendar, Google's secret address,
iCloud…) under Settings → **Connectors**; a **Meetings** view (today, the next
7 days, Conflict/Maybe, Join + Start, past meeting notes with search, an Ask
bar into Chat); a reminder card before each meeting, on the Yap bar while the
main window isn't focused (**Join & take notes**, switch notes for
back-to-back meetings); every recording during a meeting
takes its name, attendees and invite, and call detection doesn't ask twice.
Recurrence and time zones (incl. Windows zone names) unit-tested; e2e-tested
against a local iCal server and a local fake of Google. Google needs the
OAuth client set up in Google Cloud + the two repository secrets
([`docs/calendar.md`](../calendar.md)); not yet tried against a real
calendar. **Day to day** (2026-10-29): the next meeting in the tray ("Next:
Weekly sync in 12 min", a click opening its note or taking notes),
recurring meetings' notes filed in a folder ("Always file Weekly sync
in…", `meeting_folders.json`), a call matched to its meeting by the join
code its window shows (Meet's tab title; Zoom's and Teams' meetings in a
browser's address bar; the Teams app and today's Zoom app show none), and
the Meetings view's free time between meetings and "Done for today";
unit-tested and e2e-tested (the tray through its test hook, a simulated
Meet call with a stand-in window), not yet with the real tray, real call
windows or a real calendar. **Calendar tools in Chat** (2026-10-25, `chat/tools/calendar.rs`):
"what's on tomorrow?", "when's my next meeting with Sam?", "am I free at 3
on Friday?" from the calendar Yap keeps (busy time of your own included),
the meetings cited and opened from the answer, spoken whole by the Voice
Assistant, looked up by Yap for a model without tools; unit-tested (dates
near midnight in two zones, the clocks going back), e2e-tested against a
local iCal feed and the fake AI, evaluated on Qwen3.5-4B (21/21) and Groq's
gpt-oss-20b (3 scenarios); not yet asked of a real calendar. **Every big
download** (2026-10-25, `shell/download.rs`) resumes, says its speed and
time left, and cancels without leaving a half file: unit-tested against a
local server, e2e-tested with the on-device models' stand-ins; Kokoro's,
the speaker engine's and meeting search's Cancel only through their specs'
progress checks, a real slow download untried by hand.
Every JSON store now writes
atomically with corrupt-file quarantine, and **a write that fails is said**
(2026-10-24, `shell/saving.rs`: the data kept in memory and saved with the next
change; "Couldn't save your note: the disk is full." with Try again where
the person made the change, one notice for a save that failed by itself;
unit-tested on locked and read-only files, e2e-tested with staged
failures in `save-errors.spec.js` — a real full disk not tried); the temp
files a crash mid-write leaves are swept at start-up, Yap's own stale ones
only (unit-tested); and every setting changed outside Settings (the Chat
picker, the voice's volume, Read aloud's speed, the on-device context,
call detection's choices) changes in one step (`config::update` /
`try_update`), never a load → change → save that could lose a change saved
meanwhile (unit-tested, with a lint-style test). The default (no-feature) build still ships
the stub for fast `cargo check`. **Optional accounts** (`auth.rs` + `cloud/`): email
codes and Google/GitHub/Discord sign-in, sign-out, delete-account — tested end
to end locally (2026-10-01, `wrangler dev` + a mock provider). **Live since
2026-10-02** at `https://auth.contextmirror.com` (contextmirror.com's DNS moved to
Cloudflare; D1 `yap-auth`, WEUR): Google (Cloud project `yap-accounts`, published;
branding verified 2026-10-04, so its chooser says "continue to Yap" with the logo)
and GitHub (OAuth app "Yap") verified with real sign-ins; email codes send via
Resend from `mail.contextmirror.com`. Discord (application "Yap") is live and
verified with a real sign-in (2026-10-04); Microsoft was dropped the same day. New
accounts need a verified email (`databaseHooks` in `cloud/src/auth.ts`). **Sign in
with your phone** (QR code, device flow) verified end to end in the installed
nightly `0.1.1-nightly.107` (2026-10-04), along with the "Where you're signed in"
device list. Known quirk: Better Auth links accounts by exact email, so
`…@gmail.com` and `…@googlemail.com` (same Gmail inbox) are separate accounts.
**Real-app robot tests** (`npm run test:real`, `shell/realtest.rs` + `desktop/e2e-real/`,
2026-10-17): paste, smart spacing, snippets, "press enter", Paste last transcript,
the clipboard, terminals (PowerShell, a Claude Code stand-in; Git Bash and a
VS Code terminal stand-in since 2026-10-21), chat apps, the mic
path, the dead-mic watchdog, learning words from corrections and real Parakeet
STT, all checked against real windows by Claude. The three gaps its first run
found are fixed (2026-10-17): a WinForms text box gives UI Automation no caret,
so mid-text dictations were fitted as if at the end — Yap now asks the edit
control (`EM_GETSEL`); the fuzzy pass swallowed a short word before a term
("Deploy it to Kubernetes" → "Deploy it Kubernetes"); and Edge/Chrome report an
empty text box's text as its label or U+FFFC (a web chat message kept its full
stop and got a trailing space) and their ranges ran past the box into the page
— reads now stay in the field and an empty one reads as empty.
**Pasting everywhere** (2026-10-21): each terminal gets its own paste keys
(Shift+Insert in Git Bash's mintty, PuTTY/KiTTY, MobaXterm; Ctrl+Shift+V in
Alacritty, WezTerm, Tabby, Hyper, Rio; Ctrl+V where it pastes), VS Code's
integrated terminal (and Cursor's, Windsurf's…) counts as a terminal when
it has the focus (xterm.js's input, over UI Automation), and a paste a
Win32 text box never got is typed instead, once (verify-after-paste: its
length and selection before and after). The mapping, the label parsing and
the verdict unit-tested, the edit-control reads by the `--ignored` hidden-
window test, and robot-tested: Shift+Insert into the real Git Bash
(`gitbash.real.js`), an Edge stand-in for VS Code's terminal
(`editor-terminal.real.js`: it showed Chromium folds the label's line
breaks, now handled), the pad's "nopaste" box typed into once, and no
other paste in the full run typed twice. VS Code itself isn't installed
here, and Alacritty, WezTerm, PuTTY & co. are untried.
**Pasting hardened** (2026-10-25): every `SendInput` checked (a refused
paste left on the clipboard, "Couldn't paste · it's copied, press
Ctrl+V", once); a stuck Alt/Win/Shift/Ctrl let go before Yap's keys and
a held one pressed again in the same call (`pasting/modifiers.rs`, the
hook saying which are held); "Select a text box first" when UI Automation
says plainly nothing that takes text has the focus, before and after the
keys; edit mode's Ctrl+C keeping every clipboard format byte for byte,
waiting for a busy clipboard or leaving it untouched, and saying when it
couldn't put it back; long pastes in slices for Claude Code / Codex (their
blob limits) and Windows Terminal (its 5 KiB warning); a classic console
window pasted through its own Edit → Paste (a raw keyboard program there
got Ctrl+V as ^V); a browser's terminal (vscode.dev, Codespaces…) and
Visual Studio's (Windows Terminal's control) count as terminals. Unit-
tested (the plan over every modifier combination, the slicing, the
editability verdict, terminal detection, the exact clipboard round trip on
a private window station), e2e (`paste-failures.spec.js`: the notices,
once, history) and robot-tested (`paste-safety.real.js`: a stuck and a
held Alt, a stuck Shift while typing, the pad's button and a web page's
focus, keys refused, a clipboard held before / after Ctrl+C;
`long-paste.real.js`: Claude Code's stand-in in Windows Terminal and
conhost, 1,000–64,000 characters intact in both). Not tried: a real
Visual Studio or JetBrains IDE (neither installed; JetBrains' terminal
can't be told from its editor — Swing shows UI Automation nothing), the
real Claude Code / Codex (their limits read from their own code, a
stand-in pasted into), a real secure desktop refusing keys (a test
stand-in refuses them).
**A paste that knows it worked** (2026-10-29, `pasting/read_check.rs`):
the dictation goes on the clipboard promised (delayed rendering from a
window of Yap's own), so an app's read of it is the proof — in web pages,
Electron apps, code editors and terminals too; a read by another app
(a clipboard manager) is refused before the keys and never counted; not
read within a second (3 s for Outlook, Word, WhatsApp and remote
desktops) → left on the clipboard, "Couldn't paste · it's copied, press
Ctrl+V"; the person's clipboard comes back half a second after the read
(not the keys), never when nothing read it, so an app reading late gets
the dictation, not the old clipboard (that read noted as late). And
**the exact text box**: the element a dictation started in is kept, the
focus put back on it at the paste if a click moved it to something that
takes no text in the same window, or followed to another text box (its
text read afresh for the fit and cleanup). Unit-tested (every decision,
the timings, the refocus choice), the real promise on a private window
station and desktop (`--ignored`: refusals, the target's read, a nameless
reader, ANSI text made from the promise, nobody, a late read, a copy
before the restore, a background restore, a remote desktop's), e2e
(`paste-failures.spec.js`: the notice, once, history) and robot-tested
(`paste-read.real.js`: the pad, a stand-in clipboard manager before and
after the keys, Edge, Windows Terminal, conhost, Claude Code's stand-in in
slices; `paste-late.real.js`: the pad's slow box at 0.7 s, 2 s, never;
`paste-refocus.real.js`: a button, another box, an Edge page's button,
another window; and `paste-safety`, `testpad`, `long-paste` again). The
robot found Edge's browser reading the clipboard with no window on any
Ctrl+V — a button focused, a page swallowing the key — so a nameless read
never overrides "Select a text box first", and in Edge the read can't
tell a page that ignored the paste. Not run: Notepad (open on this PC),
an Electron app and VS Code (neither here). Not tried: real Outlook,
Word, a remote desktop, Discord/Slack's focus-moving paste.
**Names as written on screen** (`dictionary/screen_terms.rs`, 2026-10-22;
[dictionary.md](./dictionary.md)): the target window's visible text read
over UI Automation at record start (in the background, never waited for),
its names and terms used for that dictation only — a strict near-miss pass
for every model and cleanup's names line (2026-11-07: only names the
transcript seems to say, never for a dictionary word; an answer that puts
one in thrown out — unit-tested and in the model evaluations, not yet in
real use), not the
Whisper prompt (measured: it made Whisper hear "row shell" as "Rochelle").
Extraction, the guards (≈ 50 everyday sentences against a busy screen's
~60 terms with this PC's spell checker), the session and the cleanup line
unit-tested; robot-tested on an Edge page and the test pad, with the
stand-in cleanup model, a read delayed 8 s (the paste doesn't wait), and
real speech (`screen-names-stt.real.js`: Parakeet 4 → 5 of 7 names right,
Whisper large-v3 6 → 7, no everyday sentence changed). The read: 18–107 ms,
median 39, over the robot suite's 94 reads (debug build, a busy PC), ~50–100
ms on a 3,000-paragraph Edge
page and a 5,000-line code view (a VS Code stand-in: VS Code isn't
installed here), 30–80 ms on the WinForms pad. Gaps: a name a model spells
far from the screen ("Shivon" for Siobhan with Parakeet) isn't fixed, nor a
name heard as everyday words or in lower case; the walk over a big native
app's tree is bounded, not timed in a real one (Outlook, Teams); WebView2
apps' content (another process) isn't read, as for the cursor's context.
**Dictation extras** (2026-10-17): a paste into an app running as
administrator is spotted (its integrity level) and left on the clipboard
with "Your text is copied: press Ctrl+V" (`pasting/elevated.rs`, `notices/alert.rs`); text
boxes read through their labels (LabeledBy), the text field a focused part
is in, and the legacy read-only bit (`pasting/selection.rs`); ✕ / ✓ on the
dictation capsule (off by default, the same day: Settings → Yap bar turns
them on when pointed at, or always; never while push-to-talk is held) and
"Dictation cancelled · Undo" (10 s); Windows'
microphone privacy switches named with Open settings (`dictation/mic_privacy.rs`).
Unit-tested, e2e-tested (`bar.spec.js`, `dictation-alerts.spec.js`,
`no-mic.spec.js`) and robot-tested (`dictation-extras.real.js`, the label
case in `browser.real.js`); a real elevated window and a privacy switch
really flipped in Windows are still untried (a UAC prompt; the test
PC's settings).
**Calmer notices** (2026-10-17, after Wispr Flow's rules by behaviour):
one notice policy in Rust and on the page (`notices/policy.rs`,
`ui/noticePolicy.js`): one place per notice (the window while it's focused,
else the bar), one card on the bar and one notice + one answer in a window
at a time, by priority; tips and notices held while dictating; stale ones
dropped; repeats within a cooldown dropped; call-prompt fatigue ("Stop
asking about calls?"); "Show tips"; a dictation's errors on the overlay
only; 19 success toasts that repeated what the screen showed removed.
Unit-tested and e2e-tested (`notices.spec.js` + the updated specs); real
use (a call while the window sits on a second monitor, the bar off with
Windows notifications, Focus Assist) not yet tried.

**Looking things up on the web** (`web.rs`, 2026-10-18, off by default):
Chat and the Voice Assistant search (Exa or Tavily with the person's free
key, else Wikipedia and game wikis with none), read pages on the PC behind
an SSRF guard, cite `[1]` with a Sources row, and never act (apps, note
writes, clipboard) once web content is in a turn; small local models get
a fixed search-then-answer pipeline. Unit-tested (recorded Exa/Tavily/wiki
JSON, the URL guard, the safety rule through the real loop), e2e-tested
against a local fake web (`web-search.spec.js`), and the keyless lookup
checked once for real (Wikipedia, bg3.wiki); not yet tried with a real Exa
or Tavily key. **The AI's own search** (`web/native.rs`, 2026-10-18): cloud
models search with their provider's own search as a sub-call, local ones
with Yap's. Parsers unit-tested on each provider's documented shape (Groq's
recorded), the Groq and Gemini paths and the fallback e2e-tested against
the fake AI; for real, through the eval harness on the maintainer's keys: Groq
gpt-oss-20b passed all 4 web scenarios (its search sub-call 3.9–4.8k
tokens, ~2.4 s; a searched answer ~8k tokens over 3 calls, so the free
plan's 8,000 a minute makes the next answer wait), Gemini 3.5 Flash on a
free key has no Google Search grounding ("check your plan and billing")
and fell back to bg3.wiki correctly; Gemini 2.5 Flash/Flash-Lite are
closed to new keys. Anthropic, OpenAI and OpenRouter searches untried
with real keys; Gemini grounding untried on a billed key. **Units where the
person is**: web pages' temperatures (2026-10-23), speeds and distances
(2026-10-25, `ai/about_you/units.rs`: mph and miles for the UK and the US,
km/h and km elsewhere) reach the model in the person's units first, with a
line saying so — unit-tested, and model-evaluated on stand-in pages
(Qwen3.5-4B 35/35 on the wind and distance scenarios, from 10/35; Groq
gpt-oss-20b 2/2; Qwen3.5-2B's fixed pipeline 14/14; model-evals.md); not yet
checked against real weather sites through Exa or Tavily. A Voice Assistant
already speaking a step's opening words that turn out to come before a tool
call now stops, and says the answer from its start (2026-10-25, e2e-tested).

**Memory** (`memory.rs`, 2026-10-22; [memory.md](./memory.md)): what Yap
remembers about the person, learned from quiet chats (and, opt-in,
meetings) by a Chat model that can call tools, sent with questions,
changed by "Tell Yap what to change", imports, "Remember that…" and Settings
→ Memory, the names of people and projects fed to dictation. Unit-tested
(the rules, guards, prompts, export, the names pass over ~200 everyday
sentences with this PC's spell checker, the memory tools through the real
loop), e2e-tested against the fake model (Settings → Memory, Tell, import,
the learned toast, no AI, a small model), evaluated on real models
(Qwen3.5-4B 42/42, then 43/44 with About you, on the GPU, Groq gpt-oss-20b 8/8, Qwen2.5-1.5B on the CPU
— model-evals.md "Memory"), and the dictation side robot-tested in the test
pad. Not yet used day to day: whether what a real week of chats teaches it
is worth keeping, and the 5-minute scheduler and the quit/restart path,
only unit-level.

**Snip to Chat** (2026-10-23, [snip.md](./snip.md)): Win+Alt+S, ✂ on the bar,
the tray, Chat's + or saying "snip"; every monitor captured at once on
Windows.Graphics.Capture (FP16 ÷ the SDR white level on an HDR monitor), a
native overlay per monitor, the box saved as a PNG and put in Chat's box (the
conversation Chat shows, else a new one; never sent by itself), the three
one-tap prompts (gone since), Enter on an empty box for "What's this?" (since 1 Dec 2026 the
screenshot goes by itself, no words made up), the model told when
it can't read images with a one-click switch, screenshots kept 30 days by
default. **Measured** (`snip-dump`, an optimised build, two 1440p monitors,
one HDR at 240 nits): every monitor captured in ~26 ms, the overlay on screen
**~50–60 ms after the request** (87–91 ms in a debug build); a full monitor as
PNG in 6–7 ms. HDR: known swatches from a GDI window read exactly (worst error
0) through the FP16 path on the HDR monitor. Unit-tested (the HDR round trip at
five white levels, crop maths at mixed DPI, request shapes per provider, the
vision rules, retention, the voice phrases) and e2e-tested over fake monitors
(`desktop/e2e/snip.spec.js`, 11 tests). **Not yet tried**: the interactive overlay by
hand (a real drag, the focus, Esc through the hook) — `desktop/e2e-real/snip.real.js`
is written, not yet run; an HDR-aware app's swatches (Edge) on the HDR
monitor; a real Anthropic / OpenAI / Gemini / OpenRouter request with an
image (shapes from their docs; the fake's checked).

**Snip to Chat, phase 2** (2026-10-25, [snip.md](./snip.md)): a click or
Enter takes the whole monitor, Space or Alt picks a window (its DWM frame), a
box can cross monitors (put together from each frame); Ctrl as you let go
copies (PNG + DIB, out of Win+V history), Shift saves (the dialog, the folder
used last), and a chat screenshot's menu does both; pictures pasted or
dropped into Chat go in like a snip (Windows' decoders); "Send its text
instead" sends a screenshot's text, read by Windows' OCR on this PC, to a
model that can't read images; "Reads images" in the model picker and
Settings' Chat list. **Tested**: unit (the selection state machine, the
geometry across monitors, the DIB, the decoders, and Windows' **real OCR on
a fixture** on the maintainer's PC), e2e (`desktop/e2e/snip.spec.js`, now 19 tests
over fake monitors and windows: every action above, a synthetic paste and a
Tauri drop event, a fake OCR text, the tags), and **robot-tested on the
maintainer's PC** (`desktop/e2e-real/snip.real.js`, 5 of 5, 25 Oct — which also
settles phase 1's "not yet run" above: real drags over Edge swatches on
both monitors, the HDR one included, within ±2, the overlay up in 92–101
ms in a debug build, a real Esc): a real click and Enter for the whole
monitor, Space and a real click picking the Edge window exactly, Ctrl held
on a real release putting the very PNG, a DIB and the privacy formats on
the real clipboard, and a real Ctrl+V pasting it into Chat pixel for pixel.
**Not yet tried**: a real drop from File Explorer (the e2e test sends
Tauri's own event), the Save dialog by hand, a box across monitors on real
mixed-DPI monitors (the maintainer's two are both 100 %), OCR quality on
real screenshots beyond the fixture (small print, other languages),
picking windows on a third monitor or a rotated one.

**Snip to Chat: the clipboard and the voice** (2026-10-25, the maintainer
trying it; [snip.md](./snip.md)): every snip to Chat is on the clipboard
too ("Copy every snip to the clipboard", on; Ctrl+V anywhere); Rust keeps
the screenshots waiting in Chat's box (`snip/waiting.rs`), so a **Voice
Assistant question takes them** (the image path a typed one uses; a model
that can't read images leaves the question and screenshot in the box with
its line); after saying "snip" **Yap listens for the question by itself**
("Ask about this screenshot…", "Then listen for my question", on; either
key or ✓ ends it, never a pause; not in a meeting or a call). **Tested**:
unit (the waiting box, the listen decision, push-to-talk's join-and-release),
e2e (`desktop/e2e/snip.spec.js`, 25 tests: the pretend clipboard and its switch, a
spoken question with a waiting screenshot to the fake AI, no-vision, ✕
first, a dictation into the box, the voice snip listening and sending, a
call and Esc listening for nothing). **Not yet tried**: by hand with a real
microphone (the chime after the snip, the dictation key ending it,
push-to-talk's join-and-release); the robot spec's new real-clipboard check
(`desktop/e2e-real/snip.real.js`) is written, not yet run.

**Snip to Chat, phase 3: the on-device model reads screenshots** (2026-10-28,
[snip.md](./snip.md#the-on-device-model-reads-screenshots-phase-3-2026-10-28),
`ai/local_llm/vision.rs`): Qwen3.5 4B with its projector (`--mmproj`, an
optional 642 MB download, "Read screenshots on this PC" in Settings and in
Chat's line) answers about a screenshot on this PC; loaded only when a
screenshot goes to the model (a restart once nothing uses it), on the card
only where it fits beside the model. **Tested**: by hand on the maintainer's
PC (a scratch llamafile 0.10.6 with Yap's arguments: it loads with MTP, six
screenshots answered right, load +1.3 s, +0.85 GB on the card, a dictation's
cleanup unchanged), the model evaluations (`eval --vision`: picture 22/22,
OCR text 12/22, model-evals.md), unit, e2e (`desktop/e2e/local-vision.spec.js`, 3
tests on a stand-in sidecar). **Not yet tried**: in the dev build with the
real sidecar (the restart with the projector, a dictation during it, the
idle free, the download from Hugging Face), the processor fallback on a
small card, the Voice Assistant asking about a screenshot on the on-device
model.

**The Voice Assistant sees the window in front** (2026-10-29,
[chat-and-assistant.md](./chat-and-assistant.md), `chat/assistant/screen.rs`):
a spoken question whose words point at the screen ("what's this error?")
takes a screenshot of the window that was in front when the shortcut was
pressed, at once, by snip's capture with every Yap window left out; rules in
the person's languages decide. Since 8 Nov 2026 nothing else is guessed (the
yes/no request for a lone "this" or "that" is gone, after two spoken
follow-ups about a convention each sent the game in front): asked from
another app, the answering model is offered `look_at_screen` on that window
and looks when the question needs it. On a model on this PC by default, a
cloud model only with "With cloud models too" (asked once); a model that
can't read images gets the window's text (Windows' OCR), named in the
sources; the receipts say "Voice Assistant + the window in front".
**Tested**: unit (the rules in seven languages, the person's languages, the
two follow-ups taking nothing, where it may go, the gates offering the
window's look), e2e (`desktop/e2e/assistant-screen.spec.js`, fake monitors and
window: the follow-ups with no screenshot and no request first, the model's
own look getting the window), and on the
real Qwen3.5-4B (`eval --vision --vision-path window`, model-evals.md).
**Not yet tried**: in the dev build with a real microphone and real windows
(the capture of a real window, its HDR, a window moved over it while asking),
a real cloud model (Groq, Claude) on a real screenshot.

**Think it through** (2026-10-29, chat-and-assistant.md `chat/think.rs`):
Chat's Think button, one question — the on-device Qwen3.5 thinks to a
1,500-token budget for that request alone (llamafile keeps `--reasoning
off`: measured by hand on 0.10.6, no restart); "Thinking…" with the
thinking folded, then "Thought for 6 s" above the answer. Since 31 Oct 2026
the model on this PC only: a cloud model has its **effort** (below).
**Tested**: unit (the fields, the task-local, the stream), e2e
(`desktop/e2e/chat-think.spec.js`), and on the real 4B by hand and through `eval
--vision --think`. **Not yet tried**: the dev build.

**Effort, per model** (2026-10-31, ai-models.md `ai/effort.rs`): Chat's
model picker (and Settings → Language Models → Chat) chooses how hard each
cloud model reasons — the levels it takes, the chip saying it ("Claude Opus
5.5 Extra") — sent its provider's way wherever it answers a question, and
Fast mode for Claude Opus 5.5 and Claude Fable 5.2. **Tested**: unit (every provider's body at
every level, the table, the providers' lists, the Messages API's body with
fast mode), e2e (`desktop/e2e/chat-effort.spec.js`, `chat-think.spec.js`,
`chat-documents-research.spec.js`) against the fake. **Not yet tried**: a
real provider at each level — the levels and values come from each
provider's docs (31 Oct 2026), not from real calls; fast mode on a real
account (its plan may not have it: Yap asks again at standard speed on a
400 naming `speed`); the dev build.

**Documents beside the chat, phase 1** (2026-10-30, chat-and-assistant.md
`chat/documents.rs`): an answer to keep — a build, a plan, a guide, a
comparison — is written as a document that opens in a panel to the right
of Chat's conversation: the outline at once, each section filling as the
model writes it, a pill under the answer that reopens it (after a restart
too), later questions changing it with `edit_note`. The person can edit it
in the panel while Chat writes (their words win: merged in Rust); a
section they removed is never brought back; the next question tells the
model what they changed. Undo of Chat's change, expand, Open in Notes, a
remembered split, light and dark. The Voice Assistant makes one only when
asked, says a line, and Chat shows it filling. **Tested**: unit (the
placeholders, the tools and their refusals, the merge, the diff, the
model's picture of a document, the streamed arguments, the loop end to
end), e2e (`desktop/e2e/chat-documents.spec.js`, 5 tests: the panel and its pill,
an edit kept while Chat writes, Undo, close / expand / the split / Open in
Notes, the Voice Assistant; light and dark screenshots), and the model
evaluations' `--documents` on the on-device Qwen3.5-4B (model-evals.md
"Documents beside the chat": 23/24 after tuning — every one of 15 asks
made a document, outline first, every section written, a chat line of 6
words on average; none of 12 quick asks made one). **Not yet tried**: a cloud model's run (the
Haiku command is ready, it costs credits), the dev build by hand, a narrow
window by hand (the panel covering the conversation is in the code, not in
a spec), dictating into the panel's Edit box. **Phase 2** (not done): a rich
editor (tables, checklists; one editor with Notes), "Ask about this" /
"Change this" on selected words, tabs for sources, export and copy.

**Documents, phase 2: the rich tools and the file view** (2026-10-31,
chat-and-assistant.md `chat/documents/rich.rs`, `blocks.rs`; the panel
after Claude Code's own markdown file view). The strong models (Claude,
GPT-5, Gemini, the large open ones) read a document as blocks with ids and
hashes (`read_document`, `since` a rev) and change it by block
(`edit_document`: insert, replace, delete, move; all or none; a block the
person changed refused with what it says now), with its history and a
restore; the on-device 4B keeps the simple set (the evaluations below). The
panel: Preview / Source (the markdown coloured and editable, in place of
the Edit box), find, Copy as Markdown, Export as Markdown, "Ask about
this" / "Change this…" on selected words (the passage quoted over the box
and sent with its blocks), a landed change marked, the scroll kept per
view. **Tested**: unit (block ids staying put, the hash guards, `since`,
all-or-none ops, a moved and a shifted block, history and restore, the
gating, the selection's blocks and line), e2e
(`chat-documents-rich.spec.js`, 5 tests: a table row by `edit_document`, a
stale edit refused, "Change this…" from a selection, a restore and its
Undo, Preview / Source with find and copy; light and dark screenshots; and
`chat-documents.spec.js` on Source), the 4B's evaluations (model-evals.md
"The rich document tools": 44/51 with the simple set, 40/54 with the rich
one — a read too big for its 8K context once, moves it can't build — so it
keeps the simple set). **Not yet tried**: a cloud model's run (the
Haiku command is ready: credits), the dev build by hand, the scroll kept
per view (in the code, not in a spec), a long document's pages read by a
real model. **Not done**: pinned comment threads (how they'd fit:
chat-and-assistant.md).

**Documents: stream-in and the page you can edit** (2026-10-31,
chat-and-assistant.md "The Chat view"). Stage 1: Chat's writing flows onto
the page line by line under a "Chat" caret (paced in from the bursts it
comes in; as it comes with motion reduced), the sections still to write as
grey intent lines, the page drawn a piece at a time. Stage 2: Preview is an
editor once Chat has written (TipTap on ProseMirror, its own chunk), with a
toolbar — text style, code, table, checklist, + insert — and the note stays
markdown: read and written back untouched it comes out character for
character, a change touches only its block. **Tested**: no-app specs
(`doc-stream.spec.js`: the shown pieces, the pace, the page drawn in
pieces, the caret; `doc-markdown.spec.js`: the round trip over a build and
20 odd cases, a change per kind of block, escapes, new blocks), e2e
(`chat-documents.spec.js`: the intent lines, a section flowing in frame by
frame and ending as saved, motion reduced; `chat-documents-editor.spec.js`,
3 tests: typing a word, a cell, an item with the note otherwise unchanged,
Ctrl+Z, every toolbar action, the toolbar waiting while Chat writes, Chat's
change landing with the person's words kept, Undo, find; light and dark;
the rich spec's "Change this…" and find now run on the editor). **Not yet
tried**: the dev build by hand (how it feels to type in, the swap from the
drawn page to the editor as a turn ends), a real model's stream (the
fake's comes in thirds), dictating into the page, pasting from a browser,
a very long document's typing speed. **Not done**: typing on the page while
Chat writes (Source takes it), pictures, column alignment from the toolbar.

**Notes as pages you can format** (2026-10-31, notes.md; the Wispr
checklist's "Rich text in notes"): the same editor in `components/richtext/`
for Notes' My thoughts (with Preview / Source), the meeting notepad's My
thoughts and the quick note, the note kept markdown. Unit-tested
(`note-markdown.spec.js`: summaries with tasks and My thoughts as typed,
read and written back exactly; a tick, a word, Enter touching only their
lines; pasted text; where each character is written, both ways), e2e
(`notes-rich-text.spec.js`: formatting in Notes and the notepad while a test
meeting records saved as exact markdown, a box ticked, a typed and a
dictated version, Preview / Source, a raw block, a dictation's paste at the
caret; `quick-note.spec.js`: formatting, a dictation at the caret undone in
one step, Find; the notes, notepad, history, transform and menu specs on
the page). **Not yet tried**: the dev build by hand (how typing and the
toolbar feel in each place, the plain box's swap to the page the first
time), a real dictation pasted by Yap's own Ctrl+V into the page (e2e sends
the paste event itself), a long note's typing speed. **Not done**: the
summary's Edit box on the page, pictures.

**Meeting search and Ask across meetings** (2026-10-25,
[search.md](./search.md)): every meeting and note cut into passages and read
by EmbeddingGemma-300M on Yap's own llamafile (downloaded on demand from
Settings → Privacy & data, 318 MiB), the vectors kept in
`search-index/` in the background and never in a dictation's way; hybrid
search (BM25 + meaning, weighted RRF, the question's dates and the voices it
names); the Meetings view's moments; Chat's Ask across meetings citing
passages as pills that open the meeting at the line, kept for follow-ups,
with the passages themselves when no model is set up. **Measured**
(`yap.exe eval --search`, 33 questions over a made-up team's meetings):
recall@1 0.82 / @3 1.0 hybrid against 0.30 / 0.67 for Chat's whole-note
keyword search; on an RTX 5070 Ti 100 passages/s and a question in ~8 ms,
on its processor 14 passages/s and ~14 ms; answers 33/35 on Qwen3.5-4B,
4/5 on Groq gpt-oss-20b. Unit-tested (passages, store, dates, ranking, the
checks) and e2e-tested against a stand-in embedding server
(`desktop/e2e/meeting-search.spec.js`, 5 tests). **Not yet tried**: a real year of
meetings (thousands of passages) on a laptop's processor, the app's own
download from Hugging Face (tested against a stand-in), a dictation started
mid-batch against the real server (the batch is dropped by the meeting
digests' `unless_busy`, not exercised here end to end), and other languages'
meetings (the model reads 100+; the keyword half's stemming is English).

**Search beyond the meetings** (2026-10-25, [search.md](./search.md#beyond-the-meetings-2026-10-25)):
the Notes view's search over every note (title, My thoughts, summary,
transcript: every word typed, marked, opening the note at the match) and by
meaning; Chat's sidebar search over titles and messages, and **archive**
(Archived, restore, delete from there); Chat's `search_notes` searching as
Ask across meetings does, `search_chats` and memory's items for a question
by meaning too; chats and memory items in the same index, read when they
change, their vectors gone at once when deleted (search by meaning on or
off, and at the first look after a start); Settings counting notes, chats
and memory items; the model named in one place (EmbeddingGemma, with
Qwen3-Embedding-0.6B defined beside it). **Measured** (`yap.exe eval
--search-library`, a made-up person's notes, meetings, chats and memory):
the Notes box recall@1 0.33 → 0.94, `search_notes` 0.67 → 1.0, past chats
0.44 → 1.0, memory 0.44 → 1.0 with no item for unrelated questions; Chat's
answers 12/17 → 16/17 on Qwen3.5-4B, 2/3 → 6/6 on Groq gpt-oss-20b for the
questions that need a search. Unit- and e2e-tested
(`desktop/e2e/library-search.spec.js`, 8 tests) against the stand-in embedding
server. **Not yet tried**: a real library of a thousand notes and hundreds
of chats with the real model on a processor (the search itself measured at
~36 ms over 4,000 passages in a debug build), the Qwen3-Embedding model in
the app (only in the evaluations' table so far, not run here this time),
other languages' notes and chats.

## Not yet done

Checked against the code on 2026-11-01. `ROADMAP.md` (private) has the plans.

Pages beside the chat (2026-11-01, chat-and-assistant.md "Pages beside the
chat"): unit-tested (the rules, the tools' refusals, the registered
browsers' parsing) and e2e-tested on the stand-in web (`desktop/e2e/chat-pages.spec.js`:
the page in its own webview with no Yap IPC, Save a shot, the browser toolset (scroll, find, screenshots in the steps, zoom; `chat-browse.spec.js`: clicks by ref and by point, keys, batches, tabs; `plan-eyes.spec.js` on the plan),
`offer_browser`, Ask Yap about this; 15 Nov 2026: a fast drag of the split and
Yap's window resized by its edge, from Yap's window drawn whole by Windows: a
still in the page's place mid-drag, the page exactly over its stage after;
the window's real size-move loop stood in for by `e2e_window_sizing`, not
yet felt by hand at other scalings), but not yet tried on real pages
(an interactive map, a site that signs in), on the person's screen (the
page's native window over Yap's at other scalings and on a second monitor,
toasts hiding it), with the native menu, with a chosen browser opening a
link, or with `browser_screenshot` of a tab out of sight on a second monitor at another scaling (drawn under Yap's page for a moment; it may time
out: "is Yap's window on screen?"). Not done: a popover on words selected
in the page, the pages' profile in "Delete some of your data", and a page
quote for a question asked out loud.

- **Chat and the Voice Assistant**: Chat's eager note context stays
  keyword-only (its `search_notes`, `search_chats` and memory search by
  meaning since 2026-10-25, search.md). Answers stream from every provider,
  but Gemini's, OpenAI's and OpenRouter's streams haven't met a real request
  (their shapes are taken from their docs; the on-device model's, Groq's and
  Claude's have). A meeting's past
  chat can't be renamed from the Notes view (the notepad's Past chats only).
  The on-device Qwen3.5-4B shows another picture when the one asked for
  isn't there (Find and show's evaluation, 3/6, above).
- **Connectors (preview)**: no real sign-in, program or model tried yet
  (above); Yap's client ID metadata document not hosted (the maintainer
  approves where); the uninstaller's removal of the vault's names checked in
  a unit test against names of its own, not by running the installer; a
  portable Yap's vault names (a hash of its data folder in them) aren't the
  uninstaller's — a portable Yap isn't uninstalled; a revocation that takes
  longer than 10 s during Delete some of your data or Reset app ends the
  sign-in here only (the service's own page may still list Yap).
- **Your Claude plan, Yap Code and Code chats** (2026-11-07): tried for real only
  as above (a plan chat, one agent, the usage limits, a spoken report).
  - **Not yet tried on a real run**: an agent paid by key; an agent's cost across
    several turns (`total_cost_usd`, assumed whole per process); `--resume`
    after a warm session ended and after Yap was killed mid-job; a mid-turn
    interrupt; real `permission_denied` events and Plan mode's output; Open
    in terminal since its fix; `claude auth status`'s exit code when signed
    in; real rate-limit events during a turn and their reset; the
    pays-another-way check; whether the plan takes `claude-fable-5-2`;
    screenshots as image blocks (no e2e either); WebSearch / WebFetch
    results' exact shapes.
  - **Agents from a plan chat**: whether Claude Code writes a tool call's start
    before its MCP call (else a plan chat's `start_agent` is refused on doubt
    every time), and Haiku calling `mcp__yap__start_agent` and putting the
    spoken question back.
  - **In the dev build**: the bar's cards while another app is in front, the
    real folder picker, "1 agent working" beside the idle and meeting pills.
  - **Not built**: a question of Claude Code's own (`AskUserQuestion`)
    answered from a phone (its card, 2026-11-12, is the PC's); a phone
    agent's report spoken on the phone (it's spoken on this PC); Codex as a
    second engine.
  - **Landed 7 Nov, unit- and e2e-tested, not tried for real**: Code chats
    without Yap's memory, and a Code chat on the plan as a read-only session
    in its workspace ([yap-code.md](./yap-code.md#memory-and-the-plan-in-a-code-chat)).
    **Open**: the feature's name ([yap-code.md](./yap-code.md#open-questions)).
  - An http `SessionStart` hook didn't fire in a real `-p` run (not looked
    into).
- **Markdown files** (2026-11-07): the installer's "Open with" is unverified
  until a nightly with it is installed; "Ask about this" isn't built;
  quitting from the tray can lose the last 600 ms of typing; mixed line
  endings become the more common one; the atomic replace drops the file's
  attributes.
- **Memory** isn't synced between PCs.
- **Spoken replies**: ElevenLabs isn't yet tried with a real key; Kokoro's
  Japanese and Mandarin voices aren't offered (no pronunciation step for
  them); a slow PC's speed isn't checked before Kokoro is chosen (the
  research's first-use real-time-factor check); a Call (2026-12-28) listens
  hands-free with echo cancellation, tested on synthetic audio only: turn
  ends, talking over Yap on speakers and Bluetooth headsets are untried on a
  real mic; approving by voice isn't built.
- **Notes**: no "add existing note" picker for a folder; the summary's Edit
  box is still its markdown (My thoughts, the notepad's and the quick note's
  are pages you can format since 2026-10-31); a task's "Said at" is the line
  sharing most of its words (a guess: none when no line shares enough).
- **Meetings and speakers**: the call's voices are told apart only with the
  beta speaker engine on, and named only from what's said and the invite
  (suggestions to confirm, a strong one as a guess; 0 wrong names but 34–60%
  found in the evaluation's fictional meetings). Reading the call app's
  window is built behind a flag but untried in a real call. Two recordings
  of one meeting have their voices matched by voiceprint only when sure, and
  similar voices the engine merged are offered a Split, not fixed — both
  measured on the spike's synthetic meetings only. Speaker echo is removed
  only from chunks that are entirely the call ([`docs/meetings.md`](../meetings.md)
  "Limits"). A real call (live WASAPI loopback and a real model's action
  plan, a headset plugged in mid-call, a dictation mid-call, the mic
  unplugged mid-call) still wants one hands-on pass, and Find speakers hasn't
  run on a real meeting (test meetings, real engine). The refine after a
  meeting judges models by the leaderboard's figures and takes the meeting's
  language from Settings or Windows (not measured, not detected), and lowers
  only its calling thread's priority.
- **Microphones**: their order and the unplug handling, the mic tips and the
  lid have only met made-up devices in tests (a real headset's plug, unplug
  and Bluetooth wake-up are the maintainer's to try; the tips' thresholds are
  set on synthetic speech; a laptop's built-in mic is told apart by its jack
  subtype or name, so a plain "Microphone (Realtek Audio)" inside a lid
  isn't caught).
- **Calendar**: no one-click Outlook (Microsoft Graph needs a Microsoft Entra
  app registration; [`docs/calendar.md`](../calendar.md) says what it would
  take) and no join codes for Webex, Slack or GoTo calls. The pre-meeting
  brief (unit-, e2e- and model-evaluated, not yet seen before a real
  meeting) checks the AI's lines word by word, so a mix-up of two things its
  notes both say can pass (no "In short" from a small on-device model for
  that reason).
- **Dictation and pasting**: a true streaming model for the partial pass
  (spike-gated); a rich snippet through Paste last transcript (its plain text
  only) or in a dictation pasted in steps (stacked messages, a picked
  mention); snippets with several spoken phrases; the clipboard-read check in
  Notepad, Electron, VS Code and real slow apps (Outlook, Word, a remote
  desktop), and a page in Edge that ignores the paste (Edge reads the
  clipboard anyway); a JetBrains IDE's terminal still counts as the editor
  (Visual Studio's and a browser's are told apart).
- **Your data**: a reset can't reach a second Yap running on the same data
  folder (it keeps its own copy in memory: quit it first).
- **Release and platforms**: Authenticode signing (blocked on SignPath
  approval); numbers from a real laptop (the smaller-PC numbers are an
  emulation on the test desktop; a hybrid laptop's DirectML on its card is
  untried); Linux and macOS.
