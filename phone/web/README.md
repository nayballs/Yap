# Yap Link: the phone's page

The page a phone opens to talk to Yap's AI on the PC, through a Bluetooth headset
or the phone itself: ask out loud and hear the answer, or type a question.
Yap on the PC embeds these files in `yap.exe` and serves them over HTTPS on
the home Wi-Fi (port 51443, a self-signed certificate the phone accepts once),
with the WebSocket at `/ws`.

Plain HTML, CSS and JavaScript modules: no build step, no framework, nothing
fetched from anywhere but the PC (no CDN; Yap's two fonts come from the PC
too). **It's Yap's Chat on a phone, in the Claude app's layout**
(2026-11-03): ☰ and a drawer of Chat's conversations, the thread, a composer
card with the pictures, +, Chat's model chip with its effort, the mic and
Send — **Chat's own picker** the desktop's code itself, served beside the
page ("Chat's own modules", below) — in Yap's tokens (`desktop/src/app.css`), fonts
and mark, on a phone's terms ("The look", below). About 356 KB as served
(36 KB of it the fonts, 54 KB Chat's picker modules, 22 KB the logos), 140
KB gzipped (317 KB and 127 KB before the Claude-app layout; 175 KB and 80 KB
before the Chat redesign).

**The protocol** (v1: the hello, pairing, the JSON messages and the binary
audio frames) is written down in
[`docs/architecture/link.md`](../../docs/architecture/link.md). This page keeps
to it exactly; the notes below are what it does where the protocol leaves a
choice.

## The files

This folder is the phone's web app (moved here from `desktop/src-tauri/link-page/` and
`e2e-link/` on 2026-11-04): **`page/`** holds what Yap serves (every file
in it, embedded in yap.exe by `desktop/src-tauri/build.rs`; `tauri dev` rebuilds when
one changes), **`tests/`** its tests (`npm run test:link`), and this README its
notes. The PC's side of the conversation is the desktop app's
`desktop/src-tauri/src/link/`. The files in `page/`:

| File | What it is | Served as |
|---|---|---|
| `index.html` | The page: the header (☰, "Yap · <PC>" with the connection's dot and the chat's title, the spinner, ⋯), pairing, the thread and Chat's activity line, the composer card (Chat's line for pictures its model can't read, the pictures, the text box, then +, the model chip, the mic, Send / ■ or hands-free talk's waveform (End while it's on), ✕ / ■, the waveform and time while Yap listens), the drawer, the settings sheet (hands-free talk's wait, Clearer sound in a headset, the microphone picker, Sound details) and the model sheet. | `text/html` |
| `link.css` | The look ("The look", below): Yap's warm light and dark `--yap-*` tokens (values copied from `desktop/src/app.css`, following `prefers-color-scheme`; `phone/web/tests/tokens.spec.js` holds them to it), its fonts, mobile first, 48 px targets, reduced motion respected. | `text/css` |
| `markdown.js` | An answer's markdown as Chat shows it (its spoken-answer subset: paragraphs and line breaks, headings, lists, bold, italic, struck, code, quotes, rules), built as DOM nodes, never HTML; links as their words, `[1]` citations left out, a mark still being written shown without its stars. | `text/javascript` |
| `fonts/figtree.woff2`, `fonts/eb-garamond.woff2` | Yap's UI font and its display serif, cut down from the desktop's own (below). | `font/woff2` |
| `link.js` | Everything the page does: the connection (hello, pairing, reconnects with backoff, keep-alive pings), typed questions and ▶ Read aloud, the composer and the keyboard, the mic (opened a timed step at a time), Talk (tap or hold; its words in the box, `words`), hands-free talk (the call: `startCall`, `callNext`, `endCall`), the spoken answer (cut at its pauses into WAVs for the media player, `mediaVoice`; where the browser refuses that, resampled frame after frame and posted to the player worklet, `fallBack`), Clearer sound, barge-in, the conversation (kept in this tab's sessionStorage across a reload), the step and its time, the model chip, the settings sheet, Sound details, the screen wake lock. Exposes a read-only `window.__yapLink.snapshot()` for the tests. | `text/javascript` |
| `picker.js` | Chat's model picker as a sheet ("Chat's picker", below): the rail with the logos, the panes, More models, the effort; its rows built by `core/chatPicker.js`; a PC from before gets its plain list. The chip's words and its effort (`chipWords`, `chipEffort`). | `text/javascript` |
| `drawer.js` | The drawer of chats ("The drawer", below): Recents from the PC (`chats`), the search, the one this phone is in marked, + New chat. | `text/javascript` |
| `photos.js` | A question's pictures ("Pictures", below): a photo made smaller (2,048 px, a JPEG of at most 3 MB, upright, on white) and sent in `0x03` frames. | `text/javascript` |
| `code.js` | Remote Control's **Code side** ("The Code side", below): what the PC says of it (`code_list`, `code_status`), the status dots worked out by the desktop's own rules (`core/chatStatus.js`, with this phone's "seen"), the drawer's Code side (the agents working, the workspaces and their Code chats, + New code chat), the Mode and workspace sheets; the pure helpers a Code chat's thread uses (each message's chat index, an answer's pills, a report's agent). | `text/javascript` |
| `cards.js` | The cards an agent waits on (Allow once / Deny, a plan's Go ahead / Not yet, Start / Don't) — each a fresh tap — and the Needs-you banner's words. | `text/javascript` |
| `agent.js` | An agent's live view: the snapshot and live events merged by log line, its turns, steps, to-dos, files, commands, Stop / Continue / Go ahead / Undo, "Tell the agent…". | `text/javascript` |
| `diff.js` | One file's diff in the live view (marked lines, Wrap) and a file's +N −M. | `text/javascript` |
| `notify.js` | Notifications while the page is in the background, where the browser allows a page's own (asked on a tap only). | `text/javascript` |
| `dom.js` | The Code side's small DOM builders (`h`, `fill`, `svg`): nodes and text, never HTML. | `text/javascript` |
| `core/*.js` | **Not in this folder**: Chat's own picker modules from `desktop/src/lib/core/` (`chatPicker`, `modelCatalog`, `latestModels`, `ppModels`, `localContext`, `modelIcons`, `providerIds`, `effort`), and for Remote Control the wire (`codeWire`) and Yap Code's own rules (`agents`, `money`, `codeChats`, `chatStatus`, and `pageConfirm` from `views/chat/`), served as they are (`build.rs` `LINK_SHARED`). | `text/javascript` |
| `providers/*.svg` | **Not in this folder**: the provider and model-family logos from `desktop/src/assets/providers/` the picker and the chip show (Yap's own assets; `build.rs` `LINK_SHARED`). | `image/svg+xml` |
| `dsp.js` | The sound maths, with nothing of the page in it: the streaming resampler (windowed sinc, a polyphase table where the rates allow: the mic's rate down to 16 kHz, Yap's 24 kHz voice up to the phone's rate), the answer's ring and jitter buffer (`Playout`), the media player's pieces cut at the voice's pauses (`Segmenter`) and their WAV files (`wav`), Int16, the frame level, hands-free talk's energy voice detector and its waits, the times as Chat says them. Runs in the page, both worklets and Node's tests. | `text/javascript` |
| `mic-worklet.js` | The mic's AudioWorklet: the mic at the phone's own rate, mixed to mono, resampled to 16 kHz Int16 (imports `dsp.js`), cut into 20 ms frames. | `text/javascript` |
| `player-worklet.js` | The answer's AudioWorklet, the fallback where the browser refuses the media player: Yap's voice, already at the phone's rate, played as one stream from `dsp.js`'s `Playout` (the jitter buffer, its fades, underruns counted); reports to the page every ~50 ms. | `text/javascript` |
| `manifest.webmanifest` | Add to Home screen: name, the page's background as its colours (light, and dark in `user_preferences.color_scheme_dark` where the browser reads it), the icon. | `application/manifest+json` |
| `icon.svg` | The Yap mark (a copy of `desktop/src/assets/yap-logo.svg`; `tokens.spec.js` checks it's the same). | `image/svg+xml` |
| `README.md` | This file (not served). | — |

The `.js` files are ES modules: the PC must serve them as
`text/javascript`, or the browser refuses them (module scripts and worklets
check the type).

**No service worker**, on purpose: on an origin whose certificate Chrome only
accepted after a warning, registration fails. The page always comes from the PC,
which is fine: without the PC there's nothing to talk to.

**The headset's button** isn't used: a page can't own it while the mic is open
(the headset is in call mode, and Media Session only fires for media that
plays). That's for a native app (phone-remote design §4.5, §6.2).

## The look (2026-11-03)

**It's Yap's Chat in the Claude app's layout** (the day's third pass: the
maintainer wanted "screenshots … into the chat window on the phone" and the
model picker with its effort "in the chat window", not the header): the
header with ☰ and ⋯, the conversation filling the screen, a composer card
at the bottom, a drawer of chats. Yap's look throughout; where a phone needs
its own way, the phone wins.

- **The header**: ☰ on the left (the drawer; hidden for a PC from before
  it), the title in the middle — "Yap · <PC name>" with the connection's dot
  (green connected, amber connecting, grey unpaired), the chat's title under
  it, or how the connection is ("Reconnecting to Office PC…") —, a small
  amber spinner while Yap works the question out, and ⋯ on the right: the
  settings sheet (hands-free talk's "Wait before sending", Clearer sound in
  a headset, the microphone, Sound details, Done). No rule under it, as the
  Claude app.
- **The thread**: your question in a bubble on the right (Chat's amber
  wash, a small tail at the bottom right, 🎙 "Asked by voice" when it was
  said; its pictures above it — their thumbnails while this page has them,
  else "2 pictures"); **the answer as plain text** the width of the screen,
  with its markdown (`markdown.js`) and, while it streams, Chat's amber
  caret; under a finished answer **Copy** and **▶ Read aloud** as quiet
  icons (Copy says ✓ for a moment). While an answer is being said, the bar's
  three bars and "Speaking…" under it, a status only: **one Stop at a time**
  — the composer's for a spoken answer (where the thumb is), or, when ▶ on
  an answer started it, that ▶ turned into ■ in place (the composer's stays
  away then). The step Yap is on as Chat's activity line (three amber dots,
  the step, the time) under the thread. Nothing asked yet: the Voice
  Assistant's ✦, "Ask Yap anything" in Yap's display serif, how to ask, and
  "Keep this page open…". A conversation opened with more messages than the
  PC sends: "Earlier messages are in Chat on your PC." at its top.
- **The composer card** (Yap's paper, a hairline, a soft shadow, 26 px
  corners): **the pictures** inside it, above the text — 88 px thumbnails,
  each with ✕ on its corner (a 44 px target), a shimmer while one is made
  ready; **the text box** ("Ask Yap, or hold to talk"); then a row — **+**
  (a small menu above it: Take photo, Choose photos), **the model chip with
  its effort** (the provider's mark, the model, "· Extra" — or "· where it
  runs" without an effort —, a chevron; a narrow card drops "Claude", where
  it runs and then the chevron, in `em` so it follows the text size: "Opus
  5.5 · Extra", as the Claude app's chip; it opens Chat's picker), a gap,
  **the mic** (round; Talk: a tap, then Done, or a hold while held — a
  *question* for Yap's AI, never dictation into the PC's apps) and **Send
  ↑** in Yap's amber (the Claude app's orange; dim while a picture is
  being made ready), which is **■** while Yap works the question out
  (cancel) or says an answer (Stop) — unless there are words to send
  instead. **With nothing to send, hands-free talk's waveform is in Send's
  place** (a filled ink circle, "Talk hands-free"), as the Claude app's
  voice mode button is: it starts the call ("Hands-free talk", below), and
  while the call is on it's **End**, the bar's ink pill with ✕ (✕ alone on a
  narrow card at the largest text). **While it listens the card is the Yap
  bar's capsule**, the Voice Assistant's variant (`bar/DictationCapsule.svelte`):
  an amber edge, ✕ on the left, the ✦ and the bar's live waveform (thin amber
  bars, newest on the right, at least 7 % tall, `--yap-live`), the time, and
  the mic turned into the bar's ink pill saying **Done** — with a ✓ as its
  words go in the box (the Claude and ChatGPT apps finish dictation so; ↑
  on a PC from before words, where it sends) — or "Release when done" /
  "Release to send" while held, "Wait…" while the mic opens, with "Opening
  the microphone…" where the waveform goes. **Transcribing** (Talk's words
  for the box): the capsule a moment more, ✕, the ✦, "Transcribing…" and
  Chat's three amber dots — no waveform, no Done — then the text box is
  back with the words in it ("Talk's words in the box", below). **In
  hands-free talk the card is the call's capsule** all along: the ✦, where
  it's at — "Opening the mic…", **Listening**, **Thinking**, **Speaking** —
  with the bar's waveform (the mic's while it listens, Yap's voice while it
  speaks) or Chat's three dots while it thinks, a quiet ■ while Yap answers,
  and End; the amber glow while it's your turn to talk, the amber edge alone
  while it's Yap's. The round buttons are 44 px and grow with large text to
  56 px at most (`--round`), so the row still fits at Android's largest
  text (200 %).
- **Chat's line for pictures its model can't read** (`Composer.svelte`'s
  vision line), in the card above the pictures: "Qwen3.5 4B can't read
  images." (or "couldn't read the picture", after the PC's `cant_read`), then
  **Use <the model that can>** (the PC's `imagesSwitch`: `set_model`, then
  the question goes), **Send its text instead** (read on the PC by Windows'
  OCR), Choose another model… (Chat's picker) and Send without the pictures.
- **The drawer** (`drawer.js`), from the left over a scrim, on Yap's paper:
  "Yap" in its display serif and ✕, a search box ("Search chats": every word,
  any case, without accents), **Recents** (each a chat bubble and its title,
  the one this phone is in marked), and at the foot the PC's name (a
  computer mark) and **+ New chat**. Esc, ✕ or a tap on the scrim closes it.
- **Tokens.** `link.css` copies `desktop/src/app.css`'s `--yap-*` values: `:root` for
  light, `:root[data-yap-theme='dark']` for Yap's warm dark, here following
  the phone's `prefers-color-scheme`. It can't import them (no build step, a
  page served on its own), so `phone/web/tests/tokens.spec.js` compares every
  `--yap-*` link.css sets with app.css's, in both themes: **change a colour in
  app.css and that test says which line here to change.** Only the font
  stacks (phone fallbacks added) and the page's own `--gutter` aren't
  app.css's. The page sits on Chat's content sheet (`--yap-s1`), which is
  also the address bar's colour (the `theme-color` metas) and the manifest's,
  light and dark.
- **Fonts.** Figtree for everything, EB Garamond (Yap's display serif, as
  Settings' and Insights' titles) for the pairing title, the empty thread's
  line and the sheets' titles. **Served from the PC, never Google Fonts**:
  the phone may have no internet. Cut down from the desktop's own files
  (`@fontsource-variable/figtree` 5.2.10 and `/eb-garamond` 5.2.7, their
  `latin` `wght-normal` subsets), with fontTools (`varLib.instancer`, then
  `subset`, keeping every name-table entry so the OFL copyright and licence
  stay in each file; neither font has a Reserved Font Name): Figtree's weight
  axis held to 400–700 (16.5 KB), EB Garamond fixed at weight 550 and Latin-1
  plus quotes, dashes and the ellipsis (19.8 KB). Both preloaded. A
  character a font lacks (→, ✓, a Polish ł in an answer) falls back to the
  phone's own font, as on the desktop.
- **Components.** Buttons as `ui/Button.svelte`'s (filled ones ink: dark on
  light, cream on dark; secondary ones a card with a hairline); switches as
  `ui/Toggle.svelte`'s (on is ink, not amber) on the right of their row, as
  Settings has them; the wait, ChatGPT's two ways and the effort as
  `ui/Segmented.svelte`; the microphone as `ui/Select.svelte`; Yap's focus
  ring (`--yap-focus`: a gap in the surface's colour, then amber) on every
  control.
- **The phone's own way.** Every target 44–48 px. Safe areas
  (`env(safe-area-inset-*)`, `viewport-fit=cover`). **The on-screen
  keyboard**: the composer rides above it — Chrome resizes the page for it
  (`interactive-widget=resizes-content` in the viewport meta), and elsewhere
  (iPhones) the page is fitted to the visual viewport (`--app-h`, `--app-top`
  from `visualViewport`, `link.js` `fitViewport`) —, and the thread keeps its
  end in view (unless you've scrolled up to read). Text in `rem`, so it grows
  with the phone's font size (`<meta name="text-scale">` for Chrome, Dynamic
  Type's body size on iPhones). The text box and the select at 16 px or more,
  so the phone doesn't zoom in on them. Nothing needs hover. On its side
  (landscape, up to 560 px tall): **two columns**, #17's idea kept — the
  conversation on the left, the composer card on the right at the bottom,
  under the thumb — and a slimmer header and empty state. Reduced motion:
  nothing pulses, blinks, spins or slides (the spinner a still ring).

## Chat's picker (2026-11-03)

The model chip in the composer card opens **Chat's own model picker**
(`views/chat/ChatModelPicker.svelte`) as a sheet from the bottom, with the
same structure and words: the **provider rail with its logos** across the
top (the picker's narrow layout: Recent, Groq, Gemini, Claude, ChatGPT,
OpenRouter, Custom when a server elsewhere is set up, On this PC; a green
dot when connected, hollow when not), the chosen provider's pane under it
(its mark on a tile, its name and status line: "Connected · checked 2 min
ago", "Not set up", "Using ChatGPT plan"), **Latest** — the newest of each of
its families — then **More models (N)** opening in place, ✓ on the model in
use, the tags ("Reads images", "New", "In use", "Recommended for this PC",
"no note tools", "Add key"), OpenAI's two ways as one **ChatGPT** entry with
**Your plan | API key** when both are connected, On this PC's installed
models and self-hosted servers, and **the effort** of the model in use (Low
… Max, its hint) with Fast mode where the model has it.

**Chat's own modules.** The rows aren't rebuilt for the phone: they're
`desktop/src/lib/core/chatPicker.js`'s, the module the desktop picker builds its rows
with too (from a `ctx` its stores fill; here `picker.js` fills it from the
PC's `ready.picker`, which is what the desktop picker reads: `link/models.rs`
`picker`). It and the pure modules it imports (`modelCatalog`: Yap's curated
lists merged with the live ones; `latestModels`: the families; `ppModels`,
`localContext`, `modelIcons`, `providerIds`, `effort`) are served as they are
at `core/`, the logos at `providers/` (`desktop/src-tauri/build.rs` `LINK_SHARED`).
So they must stay pure — no Tauri, no Svelte, no assets, no imports beyond
each other: `phone/web/tests/shared.spec.js` and `link/page.rs`'s tests hold them to
it.

**What stays on the PC**: adding a key or signing in with ChatGPT (the pane
says where: "Add an … API key in Yap on your PC: Settings → Language Models";
a provider's models show greyed with "Add key", as the desktop's do),
downloading or uninstalling an on-device model ("… to download in Chat's
model picker on your PC"), asking a self-hosted server for its list (the
model set up for it shows), and search. Picking sends `set_model` with the
row's provider, model, server or file (`chat_set_model` on the PC, its own
checks); the chip shows the pick at once, the PC's next `ready` has the last
word. Recent is the phone's own (`localStorage` `yap.link.recent`, the last
three). A PC from before the picker (no `ready.picker`) gets its plain list.

## The drawer and the phone's own conversation (2026-11-03)

☰ opens the drawer and asks the PC for Chat's conversations (`chats`: Chat's
list — not archived, not a meeting's Ask thread — newest first). Tapping
one opens it (`open_chat {id}`): its latest messages come back (`thread`:
the questions with 🎙 when said and how many pictures they carried, the
answers with their ids, so ▶ reads them), its title shows under the
header's, and **this phone's questions go there** (`chat: <id>` on `ask`
and `start`). **+ New chat** empties the thread (`new_chat`) and the next
question starts a conversation (`chat: "new"`); the PC says which it made
(`chat {id, title}`), and the questions after it go there. A phone that
never picked one sends no `chat`, and the PC asks it as the Voice Assistant
chooses — and says where it went (`chat`), which the page keeps from then
on. Whatever Yap was doing stops first (as Talk does). The conversation is
kept in `localStorage` (`yap.link.chat`: its id or `"new"`); once the page is
up, and again after every reconnect (7 Dec 2026: a phone back from the lock
screen or a Wi-Fi drop), it asks the PC for it again (`open_chat`), so a
reload or a reconnect shows what was written meanwhile, and one deleted or
archived on the PC says so and starts afresh. A rename in Chat on the PC (`title`) shows in the header and the
drawer. A PC from before the drawer (no `"chats"` in `ready.can`): no ☰,
and nothing about a conversation is sent.

## The open chat, followed (7 Dec 2026)

The chat shown here changes as the PC's does, whoever asked there (link.md,
"The open chat, followed"). **`chat_changed {chat}`** — a question asked on
the PC or another phone, an answer, a report, a Rewind — asks for the thread
again (`open_chat`), at once or once this phone's own question is over (as
`versions` does); the same chat read again leaves the thread where it was
scrolled. **`live {chat, text, step, agent?}`** is the answer being written
there now: drawn under the thread's last message as the PC's Chat draws it
(`liveTurn`: the words with the streaming dot, Chat's activity line — the
three dots, the step, its time moved on every second), never over this
phone's own question (its `answer` shows that). A Code chat's own Claude at
work shows the words it wrote this turn and its step, and with Remote
Control **See each step** opens its agent's live view. **`end`** lets it go;
with **`kept`** (its answer saved, or a Code chat's report coming) its words
stay, their step gone, the thread asked for at once, until a thread comes
with a message past the question it answers (10 s at most). Its class is
`.on-pc`, never `.live` (the composer's capsule, hidden until it listens).

## Versions and the answer's row (16 Nov 2026)

Edit's versions (Chat's ‹ 1/2 ›, `chat/chats/branches.rs` on the PC; an
older Yap's Retry made them on an answer too) show here as **whichever
version is shown**: a thread's message with versions carries `version {at,
shown, count}`, drawn as **‹ 2/3 ›** — under an edited question's bubble at
its right edge, and first under a retried answer, before Copy, the speaker
and its time (the PC's order). ‹ at the first
version and › at the last are asleep. A tap sends `show_version {chat, at,
place}` and the PC answers with the thread as it is then: **there is one
version shown a conversation, the PC's** — ‹ › here switches it on the PC
too, and the last switch wins wherever it was made (`link.md`, "Versions
on the phone"). When another screen switches it (the PC's ‹ ›,
another phone's) or edits there, every phone hears `versions
{chat}` and the page showing that chat asks for its thread again
(`open_chat`, without letting anything go) — at once, or, while a question
of its own is under way there (asked, answered, said, Talk's words on
their way), once that's over (`threadAgain`). ▶ being said stops first (its
words may be in the version set aside). The PC's refusal (an answer being
written there: "Wait for the answer being written, or stop it first.") is
said as an error and the version shown stays.

**Under an answer**, as the PC's row (the Claude app's): Copy, the speaker
(▶ Read aloud) and its **time** ("12 minutes ago": the thread message's
`ts`, or now for an answer just in; `core/whenSaid.js`, served beside the
page; moved on in place every half minute). No ↻ Retry and no 👍 / 👎: they
came and went on 16 Nov 2026 with the PC's, and a thread or an answer that
still says `retry` gets none. Fork from here and Pin as chapter stay the
PC's (no chapters here; a fork opens on the PC). The icons keep a thumb's
44 px target, their ink about 0.87 of the answer's text, the time 0.9375rem (about 0.9 of it, as the app's beside Yap on one screen).
‹ › sleeps while something's under way (woken by `render()`, not a redraw
of the thread). A PC from before (no `"versions"` in `ready.can`): no ‹ ›,
whatever a thread carries. Kept with the thread in `sessionStorage` (`qv`,
`av`, `aTs`).

## Edit (16 Nov 2026)

**✎** under your own question (the Claude app's pencil; Chat's Edit on the
PC, #106) where the PC says it may be edited from here — a thread
message's `edit`, or the checked `answer`'s for the question just asked:
that question's time in Chat, which the edit names it by with its place
(`qAt`). Plain chats only: never in a Code chat (there Edit is Claude
Code's Rewind, the PC's), and the PC leaves it off a question asked about
a passage or with files from Chat's box (the phone can't send those
again). Beside the question's ‹ k/n › in `.qfoot`, after it (the PC's
order); asleep while something's under way, as ‹ › and ↻.

A tap puts the question's words **in the composer's box** — the phone's
way, as the ChatGPT app's edit is: an **"Editing your message"** strip over
the box with ✕, the bubble outlined (`.q.being-edited`), ✎ pressed, the box
focused, the caret at the end; + and hands-free talk step aside (the
question's own pictures go again from the PC; any waiting in the card stay
there, hidden, for the next question), and Send says "Send the edited
message". Whatever the box had before is kept and comes back when the edit
is sent or left — ✕, ✎ again, Escape on a keyboard, another chat, ‹ › or ↻,
hands-free talk or an agent's live view. Talk works as ever: its words go
in at the caret, and an edit with any of them is sent as said (`speak`).

**Send** sends `edit {chat, at, ts, text, speak?}`: here the question and
everything after it leave the thread (they're the old version now) and the
new words take their place with Chat's activity line, the answer comes as
a typed question's (or said, with `speak`), and the PC's `versions` brings
the thread again with ‹ 2/2 › on the question. The PC saying no (`error`,
then `state idle`: that chat answering, the question changed there), the
answer failing, or its model unable to read the question's pictures
(`cant_read`, said as an error here): the question and what followed come
back, the new words are in the box again with the edit open, and the
thread is asked for again (`open_chat`) to show the PC's truth. A version
of that question switched on another screen while the person writes (the
thread back without it, by place and time): the edit closes, its words stay
in the box — with whatever the box had before after them — and a note says
it's a new message now; nothing is sent until Send. A PC from before (no
`"edit"` in `ready.can`): no ✎. Kept with the thread in `sessionStorage`
(`edit`).

## Pictures (2026-11-03)

**+** in the composer card opens a small menu: **Take photo** (`<input
type=file accept=image/* capture=environment>`: the camera) and **Choose
photos** (the phone's pictures, several at once). Each picture is made
ready on the phone (`photos.js`): read with `createImageBitmap(file,
{imageOrientation: 'from-image'})` (upright as the phone shows it), drawn on
white at 2,048 px on its longest side at most, and saved as a JPEG (quality
0.85; smaller tries until it's under 3 MB). It shows as a thumbnail inside
the card with ✕; four at most ("A question can carry 4 pictures at most"),
as Chat takes them. The pictures go with the next question, typed or spoken:
for each, `picture {n, size}` then its bytes in `0x03` frames of 32,000
bytes, in order, then `ask {…, pictures: N}` (or, for a spoken one, just
before `stop {pictures: N}`); the question's bubble shows them. Chat's model
known not to read images (`ready.picker.status.images` false) or the PC's
`cant_read`: **Chat's line** in the card ("The look", above) — the question
and its pictures back in the composer, then Use <the model that can>
(`set_model`, then the question), **Send its text instead** (`asText`: read on
the PC by Windows' OCR), Choose another model…, Send without the pictures.
Nothing of a picture is stored on the phone: the thumbnails live as long as
the page. A PC from before pictures (no `"pictures"` in `ready.can`): no +.

## Typing (2026-11-03)

A question typed in the composer goes to Yap's AI on the PC (`ask {text}`)
and is answered in the same conversation the spoken ones use, as Chat
answers a typed question, **not spoken**: the answer's ▶ Read aloud has Yap
say it (`read_aloud {id}`, the whole answer, on the phone). (Talk's words
sent from the box are answered out loud: "Talk's words in the box",
below.) Enter sends,
Shift+Enter makes a new line; the box grows to five lines, then scrolls. The
question shows in the thread at once (without 🎙), Chat's activity line while
Yap works it out, ■ in Send's place to stop it. Typed while Yap speaks: its voice
stops first (`interrupt`); while it works on a question: that one's
cancelled (`cancel`). A PC from before typed questions (no `"ask"` in
`ready.can`): "Yap on your PC needs an update to answer typed questions.
Update Yap there; talking works as before." — nothing sent, the words kept in
the box. **It isn't dictation**: nothing is ever typed into an app on the PC.
The conversation is kept in this tab (`sessionStorage` `yap.link.thread`), so
a reload keeps it; closing the tab doesn't.

## Talk's words in the box (2026-11-03)

The maintainer: Done "auto sends", with nothing "to see what u said". So,
as the Claude and ChatGPT apps do it, **Talk's words go in the composer's
text box to check first**, and you send them yourself. Always (since 4
Nov: hands-free talk is its own button, below), on a PC that says
`"words"` in `ready.can`, Talk — a tap
then Done (a ✓), or a hold then release — sends `start {mode: "words"}`,
the frames, `stop`: no question bubble, nothing asked. While the PC
transcribes, the capsule says "Transcribing…" (✕ cancels: `cancel`, the
box as it was, the late words dropped). Its `words` go **in at the caret,
after whatever was typed, one space between** (none before a full stop or
a closing bracket) — talking never wipes the box: a selection stays, the
words after it. The caret is the box's own, kept while it's out of focus;
the caret after them, the box grown to show them, Send ↑ lit. **Send asks
them out loud** (that evening; the maintainer: "When I hit send, I don't
hear a voice"): when any of the box's words came from Talk — since the box
was last empty or sent; fixing them by hand doesn't change that (`S.said`)
— the `ask` says `speak: true` and the PC asks it as the spoken question it
was: the bubble's 🎙, the Voice Assistant's spoken answer, said on the phone
with ■ in Send's place, Talk over it to stop it and listen, Clearer sound
letting the mic go. The page readies its sound within Send's tap (as ▶
does). Emptied by hand, the box is typed again; a question only typed is
answered on screen, ▶ to hear it. A PC from before `"speak"` in
`ready.can` reads the field as nothing and answers on screen (the bubble
without 🎙, as that PC keeps it), no error. The pictures still in the card
go with Send (Done sends none); Chat's line putting the question back keeps
it said. Nothing
heard — the PC's `error`, an empty `words`, or its `state idle` after
`transcribing` with neither — keeps the box: "Yap didn't hear anything. Try
again, or type it." The mic gone mid-talk: "What it heard is in the box."
(and it is, once the PC's words come); the PC's own 2 minutes, or the
page's: stopped there, the words in the box. Talk, a typed question, ▶ or
another chat while it transcribes drops the words first, as for a question.
A PC from before (no `"words"`) takes them at Done as before: the bubble at
once, `start {mode: "ask"}`, the answer spoken.

## Hands-free talk (4 Nov)

The maintainer, on his phone in a headset: hands-free "sends when he stops
talking and says the answer, but then stops" — he expected a continuing
conversation, like a call — and he couldn't find its switch in ⋯. So, as
the Claude app's voice mode, **hands-free talk is its own button**: the
waveform in Send's place while there's nothing to send (a filled ink
circle, `aria-label` "Talk hands-free", `aria-pressed` while it's on). Tap
it and it's a conversation:

1. **It listens** — the mic opened a timed step at a time ("Opening the
   mic…", then "Listening" once it's open) — until the wait chosen of quiet
   after speech (`EnergyVad`, the wait in the settings: "Wait before
   sending", Short 1 s · Normal 1.5 s · Long 2.5 s, `yap.link.wait`).
2. **It's sent and asked out loud**: `start {mode: "ask"}`, the frames,
   `stop` — the very messages a spoken question always used (pictures in
   the composer go with the first). The question's bubble shows from the
   start, 🎙.
3. **Yap thinks, then answers out loud** ("Thinking" with Chat's three dots,
   then "Speaking" with the waveform following its voice; the activity line
   in the thread meanwhile).
4. **Once the answer has played out** here, and the PC is idle (or 3 s
   after it played out, `CALL_SETTLE_MS`), **it listens again by itself**,
   and so on (`callNext`). With Clearer sound on (the default) the mic was
   let go while Yap spoke and opens again for the turn.

The card is the call's capsule all along ("The look", above). **■** while
Yap thinks or speaks stops that answer (`interrupt`) or calls the question
off (`cancel`) and goes straight back to listening (`callStopAnswer`): the
call goes on. A question the PC didn't catch (its `error` before any
`heard`) says "Yap didn't catch that, so it's listening again." and
listens again — once: a second in a row ends it. It **ends** (`endCall`)
with End (the same button: listening cancelled, an answer stopped, a
question called off), and with the error on screen when the PC refuses a
question while it listens (during a meeting, say) or can't answer one it
heard. It ends **quietly, with a note**, when nothing is said for 30 s
once it's listening ("Hands-free talk ended: nothing was said for 30
seconds.", `NO_SPEECH_MS`, with a soft falling tone; at 20 s a soft tone
and the capsule counting down, "Ends in 10 s", `CALL_WARN_MS`: speaking
keeps it going; the tones through the page's AudioContext, `cue`, the
mic's level not heard while one plays), the connection drops ("…the connection to
Office PC dropped."), or the page is hidden (`visibilitychange`: "…when
this page went into the background."); and with the mic's own error (it
won't open: the error says why; its track ended: what it heard is sent,
and it ends). The mic is let go when it ends. ▶, another chat or + New chat
end it too. It's still Ask Yap only — the PC sees spoken questions, one
after another — never dictation into the PC's apps. The Hands-free switch
went, and a stored `yap.link.handsFree` is ignored (and removed, with
`yap.link.media`).

## The Code side (Remote Control, 2026-11-08)

**Yap Code from the phone** (wave 2; the wire and the PC's side are wave 1,
[link.md "Remote Control"](../../docs/architecture/link.md#remote-control-yap-code-from-the-phone-2026-11-08)).
Shown only while the PC's `ready` says Remote Control is on for this phone
(`can` has `"code"`, `code.on`: `core/codeWire.js` `codeOn`); off, or a PC
from before, the page is Chat as it was. The PC checks every message
anyway: nothing here is trusted there.

- **The drawer: Chat | Code** (a segmented switch at its top, as the
  desktop's). Chat lists the plain conversations, each with its status dot;
  Code lists **the agents working** (each: its dot, workspace, the line it's
  on — "Waiting for you to allow a step" while it asks —, how long), then a
  group per workspace (its Code chats newest first, each with its dot; a +
  to start one there), and at the foot **+ New code chat** (a sheet of the
  workspaces, most recently used first; none: "Add a workspace in Yap on
  Office PC first"). The side not shown carries its strongest dot. ☰ opens
  on the Code side while a Code chat is open.
- **The dots**: the desktop's own rules (`core/chatStatus.js`) on what the
  PC sends (`code_status`: the chats answering, the agents in brief, the
  cards waiting) — working (a teal pulse), needs you (amber with a ring),
  new (blue: an agent's report came while this phone wasn't in that chat).
  "Seen" is this phone's own (`localStorage` `yap.link.seen`, a first visit
  counting everything there as seen). A chat's last answer is known from
  its agents' report markers and from what this phone showed of it (the
  wire's chats carry no answer index).
- **A Code chat**: the composer card gets the Code teal edge and a row of
  two chips — **the workspace** (its Environment sheet: the workspace and
  folder, "Runs on Office PC", the Mode, the most a phone may pick, Remote
  Control) and **the Mode** ("Auto ▾": a sheet of Auto (Recommended),
  Manual, Accept edits and Plan with Claude Code's words; **never Bypass**;
  above the workspace's cap greyed, "Never above Manual in recipe-box"; a
  chat set to Bypass on the PC shows the chip amber and lets the phone
  lower it; `set_mode`, the chip following the PC's `mode`). A new Code chat
  shows "Code · <workspace>", what it's for and `CODE_PROMPTS` (each fills
  the box, never sent by itself).
- **Its thread**: the person's words as bubbles; under an answer, **its
  agents' pills** (the dot, the workspace, the turn's title, its status; a
  tap opens the live view at that turn) — `core/agents.js` `pillsByAnswer`,
  each message's place in the chat worked out from the answers' ids (a
  user message has none on the wire); an agent's report as **a quiet card**
  ("Agent done · garden-planner", "Changed notes.md", **Open**; a plan
  still waiting, **Go ahead** once); a report arriving while the chat is
  open comes as `chat_message`s, its voice (a turn this phone asked) said
  here. **Talk** and **hands-free talk** ask into the Code chat as into any
  (`chat`).
- **The cards** (`cards.js`), at the thread's end (or in the live view):
  the workspace, what it would do ("Run a command: npm test") and the
  command or edit whole (monospace, it scrolls), "Asked 2 min ago · Yap
  says no in 8 min", **Deny** / **Allow once** (48 px each); a plan's card
  with the plan folded to its first lines (Show more), **Not yet** / **Go
  ahead**; the ask-first card with the folder, the Mode, the brief and why
  Yap asks, **Don't** / **Start** (**Send** for a follow-up). Each answer is
  **a fresh tap**: the buttons wake `MIN_SHOWN_MS` (400 ms) after the card is
  actually on screen (an IntersectionObserver, the page in front),
  `shownMs` goes with the answer, only a trusted click counts (a script's
  never, a held key's repeat never) and nothing spoken answers one. Then
  "Allowing…" until the PC says how it ended: "Allowed", "Allowed from
  Kitchen tablet", "Denied on your PC", "No answer in time, so the agent was
  told no."; a refusal shows on the card ("Tap it again: the card had only
  just come." waits again; "Already allowed from …" ends it). A card's node
  is kept and painted in place, and the thread's and the live view's
  redraws wait for a finger to lift, so a streaming answer never takes a
  button from under it.
- **The Needs-you banner**: under the header on every screen while a card
  waits ("A step in garden-planner needs you", "The plan in … is ready for
  you", "Yap asks before sending an agent to …", "2 steps need you"); a tap
  goes to the card, its chat opened first. The tab's title counts them
  ("(1) Yap Link"), and a new one buzzes 200 ms on screen (Android).
- **The agent's live view** (`agent.js`), in the thread's place with the
  header and banner above it: ✕ back to the chat (the agent carries on), its
  workspace and status; its Mode, model and how long; the cost line ("Your
  Claude plan · ≈ $0.04 on the API"); a problem in words (signing in "on
  Office PC"); the line it's on; its to-dos (✓ ● ○, "1 of 3 done"); its turns
  (the newest open, a queued one a line), each with its steps and what it
  said (long words folded to four lines), its files (+N −M; a tap opens that
  file's diff — `diff.js`: marked lines, sideways inside the code only,
  **Wrap**, "…more lines · see the rest on your PC" —, one at a time), its
  commands (three, then Show N more), what wasn't allowed and its final
  words; its cards at the live end; at the foot **Stop**, **Continue**, **Go
  ahead**, **Undo all** (and **Undo this turn** in a turn), each Undo after
  the phone's own confirm sheet listing the files. The composer is **"Tell
  the agent…"** there (no pictures, model or hands-free talk): its words go
  as `agent_message`, back in the box if the PC says no. It follows the live
  end until you scroll up (↓ to follow again), keeps a diff's scroll as
  events come, pages older steps (**Older steps**, `agent_log`), opens
  again when a `seq` is missing or the PC says `agent_resync`, and reads the
  agent again when its status turns.
- **Notifications** (`notify.js`): ⋯ → **Notify me when an agent needs me**
  (only with Remote Control on). The browser's permission is asked **only on
  that tap**, never on load, and a first "Notifications are on" shows it
  works. While the page is in the background, a card that needs you and a
  finished agent show as notifications, with no buttons (a tap brings the
  page back to the card). **What phones allow on this page** (a self-signed
  certificate, 8 Nov 2026): **Chrome on Android** never shows a page's own
  notification — `new Notification()` always throws there (MDN's
  compatibility data; Chromium's choice since 2015), notifications come
  only from a service worker, and Chrome won't register one on a page
  whose certificate it accepted after a warning — so the switch says
  "This browser shows notifications only from an installed web app…" and
  the banner stays. **Firefox for Android** follows desktop Firefox (the
  constructor works, the permission asked from a tap since Firefox 79), so
  they show while Firefox keeps the page running; a locked phone may stop
  it. Not yet tried on a real phone. Web Push (with the screen locked)
  needs a service worker, so the page on a real certificate: the design's
  phase 2.

## What it does where the protocol leaves a choice

- **Pairing.** `#pair=<token>` in the address: hello with `pair: {token}`
  **and the device, when the phone has one** (since 3 Nov; till then the
  code went instead of it, so a tab restored with an old code was refused
  however well paired the phone was — and those refusals locked it out).
  The PC counts the device first: known, it's `ready` (a live code is spent,
  and Settings says the phone is paired already); not known, the code pairs.
  The device is read afresh from `localStorage` (`yap.link.device`, shared
  by every tab) for each hello. Until the PC says which, a tab with a device
  shows the chat connecting, not the pairing screen. The 4-digit code from
  `pair_wait` shown big, `paired`'s device kept, the fragment cleared — and
  cleared at `ready` and `denied` too, so a reload or a restored tab never
  brings the code again. A code opened in a tab that's already open (the
  link pasted into its address bar: only the fragment changes, no reload) is
  said at once (`hashchange`). Later visits say hello with the device. No
  device and no code: how to pair, and no connection is tried.
- **`denied`.** How to pair, said plainly ("This phone isn't paired with Yap on
  your PC any more." / "Yap on your PC didn't allow this phone."; the `reason`
  is shown instead when it reads as a sentence, with a space in it: "Too
  many tries from this phone. Try again in 4 minutes."). No reconnecting;
  the device is kept, with a Try again button. A refused pairing code is
  dropped. **Another tab pairs the phone** (`storage`): a refused tab comes
  back with that device, once — at once if it's in front, else when it's
  next shown.
- **The hello's `name`** is "Android · Chrome", "iPhone · Safari" and so on;
  `nonce` is 16 random bytes, base64url.
- **Up frames.** `start {mode: "words"}` (Talk, a PC with `"words"`) or
  `start {mode: "ask"}` (hands-free talk, a PC from before), then frames of exactly 320 samples (20
  ms at 16 kHz; the last one padded with silence), `seq` counting from 0 for
  each question, then `stop` after the last frame. At most 6,000 frames (2
  minutes): then it stops by itself.
- **Talk** (the mic). A tap starts, the next tap (or Done) finishes; held for
  350 ms or more, letting go finishes — its words to the box (on a PC from
  before words, the question sent). Cancel (✕) while listening sends
  `cancel` (no `stop`). Hands-free talk (its own button): the wait chosen in
  the settings — **"Wait before sending": Short (1 s) · Normal (1.5 s, the
  default) · Long (2.5 s)**, remembered (`yap.link.wait`) — of quiet after
  speech sends `stop`; nothing said for 30 s sends `cancel` and ends it
  (a tone and the countdown from 20 s).
  Speech starts 12 dB over the room's noise (and over −45 dB); once started
  it carries on while the level stays 6 dB over the noise and over −52 dB
  (hysteresis), so a soft last word isn't taken for quiet. For that hold the
  noise is also the room's typical (median) level before you spoke, so a
  fluttering noise (a TV) can't keep it going for ever.
- **Barge-in.** Talk while it speaks: playback stops at once, then `interrupt`,
  then `start`. Talk while Yap is working on a question: `cancel`, then `start`.
  After a `cancel` or `interrupt`, the old question's late `heard`, `step`,
  `answer`, `speak_*` and down frames are dropped, until a `state` of `idle` or
  `listening` arrives (or 1.5 s pass).
- **`answer.text`** is taken as the whole answer so far (each one replaces the
  last), not a piece to add; `final: true` marks it done. It's shown as Chat
  shows an answer (`markdown.js`: its markdown as nodes, Chat's caret until
  it's final); `[1]`-style citations are left out, and links show as their
  words.
- **`state`.** idle → "Ready", listening → "Listening", transcribing and
  thinking → "Working it out" (Talk's words for the box: "Transcribing…";
  hands-free talk: "Thinking"), speaking → "Speaking". A `state idle` while the
  phone is listening (after the PC's own `listening`) ends the question on the
  phone without a `stop`: the PC ended it.
- **`step`** shows as Chat's activity line does: the label, then the time since
  the question was sent ("Searching the web · harbour tides · 4s"); "Thinking"
  until a step comes; gone once the answer's final.
- **Down frames** play through **the browser's media player** (since 4 Nov,
  every spoken answer, ▶ included; no setting): `mediaVoice` cuts the answer
  at its pauses (`dsp.js` `Segmenter`: in the middle of an 80 ms pause once a
  piece holds 600 ms, 1.5 s after the first; at its quietest 10 ms after 6 s
  with no pause; nothing lost or repeated), makes each piece a WAV file at 24
  kHz (`dsp.js` `wav`; the browser resamples it) and plays it with an
  `<audio>` element, the next loading in a second one meanwhile. Firefox for
  Android ignores `latencyHint` and runs Web Audio on its smallest output
  buffer (~14 ms), so a busy moment on the phone can crackle with no underrun
  counted; the media player's output keeps far more ready (on the
  maintainer's phone in Firefox, in a Bluetooth headset, Web Audio crackled
  and the media player was clean). The cost: a slightly longer pause where it
  was cut, Stop without a fade. A piece not there when the last ends is a
  gap, counted as an underrun. The two elements are made once, taken in
  turn, and **readied within the tap** that leads to a spoken answer
  (`mediaVoice.unlock`: hands-free talk's button, Send of Talk's words, ▶,
  the release of Talk on a PC from before words — never a press, which a
  touch browser doesn't count as a gesture): each plays a twentieth of a
  second of silence, as an iPhone lets an element play later, unasked, only
  once a tap has played it.
- **Where the browser refuses the media player — Web Audio, at once.** A
  tap's play refused (and none played since), a piece's `play()` rejected,
  an `<audio>` error, or a piece not started 2 s after its `play()`
  (`MEDIA_START_MS`): `fallBack` hands that answer to Web Audio from where
  the media player got to — the rest of the piece playing (by its
  `currentTime`), the pieces waiting, what isn't a piece yet: nothing lost,
  nothing said twice — and **the rest of the visit uses Web Audio** too
  (`voice.via`). Said only in Sound details ("Played through: Web Audio:
  the media player was refused (NotAllowedError)" / "…didn't start" /
  "…stopped with an error"), never as a note. There the frames play as
  **one stream**. Each is resampled from
  `speak_start`'s `rate` (24 kHz) to the AudioContext's (48 or 44.1 kHz) as it
  comes, in one windowed-sinc filter carried on from frame to frame, and posted
  to `player-worklet.js` (loaded with the mic's, so it's ready to take over),
  which plays from a jitter buffer (`dsp.js`
  `Playout`): silent until **250 ms** is waiting (or `speak_end` came), then
  faded in over 5 ms. **Running dry** (the next frame late): the last 5 ms fade
  out, an underrun is counted, and it waits for **150 ms** more before fading
  back in — never a hard gap. A frame that lands just in time only dips.
  **Stop / barge-in**: silent within 5 ms (a fade, not a cut), what's left
  dropped. `speak_end`, or a `state idle`, plays out what's left (its last 5
  ms faded); then the answer's finished and the mic's 15 s starts. Before,
  each frame was its own `AudioBufferSourceNode`: the browser resampled each
  clip on its own (a click at every join) and a late one left a hard gap.
- **Clearer sound in a headset** (a switch under the wait in the settings sheet, **on by default**
  for anyone who hasn't chosen; a saved choice is kept, `yap.link.clearer`):
  "A headset's call mode can crackle, so this closes the mic while Yap talks
  and the headset uses its music mode. You can't talk over Yap by voice; Stop
  still works." With the mic open a Bluetooth headset sits in its call link
  (HFP/SCO: narrowband, packet-loss artefacts that sound like crackles); closed,
  it can play the answer over its music link (A2DP). On by default since 31 Oct:
  that crackle was heard in a real headset and went with this on. The cost:
  Talk while Yap speaks opens the mic afresh (a moment while the headset
  switches back) instead of listening at once. When on, the mic's tracks stop
  as soon as the question is sent (so the headset can switch while Yap works it
  out) and, in any case, at `speak_start`; switched on mid-answer, at once. The
  mic opens again on Talk, or for hands-free talk's next turn once the answer
  has played out. Off, the mic stays open through the answer and
  Talk while it speaks listens on it straight away.
- **Opening the mic never waits silently.** Each step has a time limit and a
  reason on screen when it runs out (`doOpenMic`): the permission's state where
  the browser says (`navigator.permissions.query`, 1 s; Firefox may not know
  `microphone` there), then the recorder's module and the player's
  (`mic-worklet.js`, `player-worklet.js`: **one at a time**, never both
  `addModule`s at once on a context, a suspect in Firefox; 5 s each, then "The
  audio setup didn't finish: reload the page, then try again.", and the next
  Talk sets the sound up afresh on a new AudioContext), `getUserMedia` (after 6
  s, or at once when the browser says the mic is blocked: "Waiting for the
  microphone permission. Tap the icon left of the address bar → Microphone →
  Allow, then tap Talk again.", and it waits on: answering the prompt late
  still works, Talk then tries afresh, Cancel gives up), the phone's sound
  (`AudioContext.resume()`, asked in Talk's press and again once the mic is
  open, as Firefox lets a page that records start its sound: 3 s once Talk is
  let go, then "The phone's sound didn't start. Tap Talk again, or reload the
  page."), and sound from the mic (below). **Cancel** always works at any step:
  that opening is given up (a mic it gets later is stopped at once) and Talk is
  back. A touch's press may not count as a gesture yet (its release does), so
  the sound is asked to start again on every release, tap or key.
- **A tap or a hold** (350 ms) is judged by the release's own `timeStamp`, not
  when the page handled it, and counted from when the press was handled, not
  when it came: setting the sound up can keep the page busy in the press
  (Firefox's `new AudioContext()` takes 0.1–0.4 s), and a finger lifted
  meanwhile is a tap — before, a quick tap there read as a too-short hold
  ("The microphone took a moment to open…") and nothing was asked.
- **A new mic waits for sound**: after `getUserMedia`, Talk stays at "Opening
  the microphone…" until the track is live and unmuted (a headset switching
  back to its call link), at most 3 s, so no frame is counted (or VAD'd) before
  the mic really sends sound; still nothing then, it listens anyway and says so
  ("The microphone hasn't sent any sound yet…").
- **Sound details** (a disclosure at the foot of the settings sheet): the AudioContext's sample
  rate, `baseLatency` / `outputLatency` where the browser gives them, which way
  the answer played (the media player, or Web Audio and why), the last
  answer (seconds played, how long after its first sound it started and how
  much was buffered then), its gaps (underruns), whether the mic was open while
  it played (and now), **opening the microphone** (the step it's on and for how
  long, live — "Asking for the microphone… 7.2 s so far" — or where the last
  one ended: "Waiting for sound from the mic: 120 ms (open after 410 ms)",
  "Loading the recorder: stopped after 5.0 s", "…: cancelled after …"), and
  the browser. After a crackly answer: gaps mean the stream ran dry here;
  none, with the mic open, points at the headset's call link.
- **`set_model`.** Sent with the picked row's `provider`, `model`, `baseUrl` and
  `file` (with its `id` for a PC from before the picker). The chip shows the
  picked model at once; a `ready` the PC sends afterwards has the last word.
  `set_effort` and `set_fast` are sent as the effort and Fast mode change.
- **`ask` and `read_aloud`.** Before either, while Yap speaks the page stops
  its voice and sends `interrupt`, while it works it sends `cancel` (as Talk
  does), and drops the old question's late news until the PC's `state idle`.
  ▶ shows under an answer once its `answer.id` came (and the PC says
  `read_aloud` in `can`); the turn being said shows "Speaking…" (its ▶ as
  Stop when ▶ started it, else no button: the composer's Stop) until the
  voice has played out, Stop is pressed or the PC is idle. One Stop on the
  page at a time.
- **Keep-alive.** A `ping` every 15 s. Anything from the PC counts as alive;
  nothing for 8 s after a ping and the connection is dropped and made again.
  Reconnects back off from 0.5 s to 15 s (with jitter), saying "Reconnecting to
  <PC name>…"; coming back on screen or online tries at once.
- **The mic** opens on Talk with `echoCancellation`, `noiseSuppression` and
  `autoGainControl`, at the device's rate, and stays open until 15 s after the
  answer ends, so a Bluetooth headset keeps one call link (SCO) from the question
  to the end of the answer, and a follow-up starts at once (when Clearer sound
  is off, above). The chosen mic is
  remembered (`yap.link.mic`, by id and name); if it's gone, the phone's own is
  used and the page says so.
- **The screen** is kept on with a wake lock, taken again whenever the page
  comes back on screen.

## Tests

```bash
npm run test:link
```

- `phone/web/tests/dsp.test.mjs` (Node's test runner): the resampler (48 kHz and
  44.1 kHz in → exactly 16,000 samples a second, the same sine; any block size;
  aliasing filtered; DC; 24 kHz up to 48 and 44.1 kHz: a sine in 7 odd-sized
  pieces the same as whole, exactly 48,000 / 44,100 samples a second, images
  gone), the ring, the playout (silent until 250 ms, the fade in, running dry:
  a 5 ms fade, one underrun, 150 ms more, the fade back; a frame just in time
  only dips; the end played out; Stop's fade; frames resampled one after
  another played without a seam), Int16, the voice detector (each wait, a soft
  last word kept, a fluttering room neither starting nor holding it), the times.
- `phone/web/tests/*.spec.js` (Playwright, `phone/web/tests/playwright.config.js`): the page
  in a headless Chromium (Playwright's own if it's installed, else Edge;
  `YAP_LINK_CHANNEL` to choose) at a made-up HTTPS origin served by
  `page.route`, with Yap on the PC mocked by `page.routeWebSocket` and the mic
  faked from WAV files the setup writes (`--use-file-for-fake-audio-capture`):
  pairing, a later visit, denied, reconnecting, pings, the wake lock, Talk's
  frames (kind, size, `seq`, and the rate, from a 440 Hz tone's pitch), hold to
  talk, what's shown while Yap works, the answer's markdown (bold, lists one
  inside another, code, a heading; citations gone, a half-written mark without
  its stars, a link as its words, a model's HTML as text and never run), the
  answer through Web Audio (the fallback) as one stream played to the
  end, Stop (silent, a fade), barge-in, Cancel, a PC from before the picker
  (the chip, On this PC said once, its plain list), the mic picker.
  `handsfree.spec.js` (Chromium's recorded speech, played from the start
  for each stream the page opens; in Firefox the same made in the page,
  `speechMic`): hands-free talk — the waveform in Send's place, on, the
  question sent by the quiet after the speech (`start {mode: "ask"}`), the
  answer said through the media player with the mic let go, then
  listening again by itself and the next question sent; End (`cancel`, the
  composer back, the mic let go); 30 s with nothing said (the tone and
  countdown at 20 s, then the note), and speech after the warning going on; ■
  while it answers (`interrupt`, then listening) and while it thinks
  (`cancel`, then listening); a dropped connection and the page hidden
  (their notes); a mic that won't open; a question not caught (listening
  again, once) and one heard and not answered (it ends); the wait in the
  settings (no Hands-free switch), each choice remembered and used; Talk
  always the words in the box, a stored Hands-free switch ignored.
  `typing.spec.js`: a typed question (`ask` over the
  wire, the answer in the thread, nothing spoken and no mic), Enter and
  Shift+Enter and the box growing, ▶ Read aloud and its ■, typing over Yap
  speaking or working, a PC from before typed questions, the keyboard up
  (the page resized for it, or fitted to the visual viewport), a reload
  keeping the thread. `picker.spec.js`: Chat's picker — the rail in Chat's
  order with its logos (the PC's own files, loaded) and dots, opening on the
  model in use, Latest and More models in place, a switch as `set_model`,
  the PC's word after, Recent, a provider without a key, ChatGPT's two
  ways, the effort and Fast mode, a PC from before. `chats.spec.js`: the
  drawer — ☰, Recents from the PC with the PC's name and + New chat, the
  search (every word, any case), Esc; a chat opened (`open_chat`, its
  messages with 🎙 and a picture counted, its title under the header's, ▶ on
  an old answer by its id, the next `ask` and `start` with its `chat`, marked
  in the drawer); + New chat (`new_chat`, `chat: "new"`, the PC's `chat`
  then the next question there, a rename's `title`); a reload asking again,
  one gone on the PC; no `chat` from a phone that never picked one; a PC from
  before (no ☰). `follow.spec.js` (7 Dec 2026): a question asked on the PC
  (`chat_changed`, the thread again), its answer as it's written (`live`: the
  step, then the words, another chat's ignored), then the answer (`end`
  `kept`, the thread with it); an answer over before its thread has it
  (kept till the PC's notice) and one over with nothing saved (gone at once);
  this phone's own question (no live answer over it, the thread after it's
  over); a dropped connection (the chat asked for again on reconnect, what
  came meanwhile in it); a Code chat's own Claude at work (its words and
  step, See each step → `agent_open`). `pictures.spec.js`: + → Choose photos (thumbnails with ✕,
  a 3,000 × 2,000 photo made 2,048 × 1,365, under 3 MB), a typed question
  with two (`picture` and its pieces whole and in order, then `ask` with
  `pictures: 2`, JPEGs of the right size, the bubble's thumbnails), a spoken
  one (the pieces after the audio, before `stop {pictures: 1}`), four at
  most, Chat's line when its model can't read images (Send doesn't send past
  it; "Send its text instead" as `asText`; Use <model> as `set_model` then
  the question), the PC's `cant_read` (the question and its picture back in
  the composer; Send without them), a PC from before (no +). `words.spec.js`:
  Talk's words in the box — `start {mode: "words"}`, no bubble, Done's ✓,
  "Transcribing…" (no waveform, no Done, ✕), the words in the box with the
  caret after them and Send lit, then fixed by hand and sent as `ask
  {speak: true}` (the 🎙, the answer's voice played, ■ meanwhile); only
  typed, or the box emptied first, `ask` with no `speak` (no 🎙, answered on
  screen), typed first then Talk's words after it said; ■ and Talk over the
  said question's answer; after what was typed (one space, none doubled), at a
  caret in the middle, before a full stop, never over a selection; a hold
  and its release; nothing heard three ways, the box kept; ✕ while
  transcribing and the late words dropped; the pictures waiting for Send
  (and Chat's line putting the question back still said); a PC from before
  `"speak"` (on screen, no error); the PC's own 2 minutes; the mic gone;
  Send in the waveform's place while there are words, the waveform back once
  the box is emptied; a PC from before still sending; at 200 % text and on
  its side (the box grown to show them all). The specs about a spoken answer
  talk to a PC whose Done sends (`CAN_BEFORE_WORDS`, as a PC from before
  words does: the fake mic's steady tone isn't speech for hands-free talk to
  end on), the answer's voice in sentences with pauses (`sentences`: where
  the media player cuts its pieces).
  `versions.spec.js` — versions and the answer's row: ‹ 2/2 › under an
  edited question and ‹ 3/3 › first under an older retried answer (the
  foot's order — versions, Copy, the speaker, its time —, the ends asleep),
  ‹ › as `show_version` and the PC's thread after it, its refusal said with
  the version kept; `versions` from the PC asking for the thread at once, not
  for another chat, and while a typed question is answered only once it's
  over; no ↻ whatever a thread or an answer says, a new answer's "just now";
  ‹ › while ▶ is said (`interrupt` first); a PC from before showing none. ✎ Edit: the question in the box
  with "Editing your message" (its bubble marked, + and hands-free talk
  aside), sent as `edit {chat, at, ts, text}`, the question and what
  followed replaced by the new words, its answer on screen and ✎ on the new
  words from the answer's `edit`, then `versions`, ‹ 2/2 › and ‹ › between
  the versions; ✕, ✎ again, Escape and another question's ✎ (the box's
  draft back each time, nothing sent); the PC's refusal (the thread and the
  words back, the edit open again, the thread asked for); a version
  switched elsewhere meanwhile (the words stay, a new message now, sent as
  `ask`); Talk's words added to an edit (`speak`); ✎ on a question just
  asked; none from a PC from before, none in a Code chat.
  `versions-screens.spec.js` — screenshots light and dark at 360 × 780 and
  390 × 844 (`versions-thread-*`, `versions-switched-*`,
  `edit-open-*`, `edit-answering-*`, `edit-versions-*`), 44 px targets,
  nothing sideways.
  **The Code side** (Remote Control), against a PC mocked from
  `core/codeWire.js`'s own examples (`support/code-pc.js`: every message the
  PC sends is the wire's example of its type with the test's changes, and
  every Code message the page sends is checked against the wire's example,
  `wireErrors`): `code-drawer.spec.js` — Chat | Code, the agents working and
  the workspaces with their chats, the dots (working after 300 ms, needs
  you, new from a report, cleared once opened and kept in `yap.link.seen`,
  the other side's strongest on its segment), + New code chat (the
  workspaces most recent first, `code_new`, the prompts filling the box,
  the first question with `chat: "new"`, the workspace's own +), a new one
  told to the PC again after a reload, Remote Control off and a PC from
  before showing Chat only (nothing of the Code side asked for), and turned
  off mid-visit (the chips gone, why said); `code-thread.spec.js` — the
  bubbles, the pill under the answer, the report card and its Open; a
  request typed and by Talk into the chat (`ask`/`start` with its `chat`),
  the report arriving as `chat_message`s and said; a plan's Go ahead once;
  the Mode sheet (four rows, no Bypass, `set_mode`, the PC's `mode`), a
  workspace's cap greying the rest, a Bypass chat amber and lowered; the
  Environment; `agent-view.spec.js` — the snapshot's parts (status, Mode
  and model, cost, the line, to-dos, steps and narration, files with +N
  −M, commands; no pictures, model or hands-free talk in its composer), ✕
  never stopping it, live events in order, a missing `seq` and
  `agent_resync` opening it again with what came kept, a status turning,
  older steps (`agent_log {before}`), a diff with its marks and Wrap,
  nothing sideways, Stop and Continue, Undo's confirm (Cancel sends
  nothing, then `sure: true`), "Tell the agent…" and its refusal (the words
  back); `approve.spec.js` — a card asleep at first (a real tap there does
  nothing), a script's click ignored, `shownMs` ≥ 400, "Allowing…" then
  "Allowed", the banner and the title's count gone; answered from another
  phone, on the PC, "Already allowed from …", "Tap it again…", timed out; a
  plan's Not yet and Go ahead; the ask-first card's Start; the banner on a
  plain chat and in the live view, a tap opening the card's chat; a card in
  the live view answered there; notifications asked only on a tap, then a
  card and a report in the background (one each), and Chrome on Android's
  refusal said in the sheet (`fakeNotifications`); `code-screens.spec.js` —
  screenshots light and dark at 360 × 780 and 390 × 844
  (`code-drawer-*`, `code-thread-*`, `code-approve-*`, `code-mode-*`,
  `agent-view-*`, `agent-diff-*`, `code-plan-*`), 44 px targets, nothing
  sideways.
  `pairing.spec.js` — a phone's tabs, against a PC that judges hellos as
  Yap's does (the device first, a strike for each guess, five lock the
  address out): a saved device with an old `#pair=` sends both, connects,
  and the code leaves the address; six tabs restored at once with old codes
  all connect, nothing refused; a fresh code pairs after old tabs were
  refused, and those tabs come back with the new device; a tab with a
  removed device sends the new one at its next hello; a code opened in a tab
  already open (`hashchange`); "Too many tries" with its wait, no
  hammering, Try again with the device.
  `shared.spec.js` (no
  browser): the desktop modules served at `core/` import only each other,
  nothing of the app, and the logos the picker draws are served. `sound.spec.js`: the
  media player, the standard way (no switch for it; readied within the tap;
  an answer in pieces played to its end, Sound details saying so; a stored
  "off" from before ignored; Stop; a late piece counted as a gap), the
  fallback to Web Audio (refused from the start, as an iPhone may be: the
  whole answer, and every answer after, said only in Sound details;
  refused mid-answer, a piece that never starts and an `<audio>` error: the
  rest from where it got to, nothing lost or said twice — `mediaPlayer`
  rules the browser's media player), and through Web Audio the stream
  starting at ~250 ms and a late frame (one underrun, never a cut: the
  largest step between samples stays the tone's own), a short answer,
  Clearer sound (on for a fresh page, a saved off or on kept; the mic's
  tracks stopped at `speak_start` and when a question is sent; off, Talk
  over Yap listens on the mic already open, on, it opens it afresh), Sound
  details. `mic-open.spec.js`: a `getUserMedia` nobody
  answers (the permission message after ~6 s, Talk and Cancel, Cancel
  recovering, the late mic stopped), answered late, allowed and Talk tried
  afresh, blocked (said at once), an `addModule` that never resolves (the setup
  message, the player's never started beside it, Talk working after on a new
  context, one module at a time), the sound never starting, Cancel at any step,
  and Sound details' step all along; `link-page.spec.js` also has a tap whose
  release the page handles late, and one whose press a slow AudioContext keeps
  busy. `screens.spec.js` leaves named screenshots at 360 × 780 and
  390 × 844, light and dark (pairing, empty with the chip's effort, the
  drawer, a chat opened from it, typing with the keyboard up, listening,
  transcribing, Talk's words in the box, answering with ■,
  two pictures in the composer, the model sheet, the settings
  sheet; Talk's words sent from the box and said; hands-free talk — the
  composer with its waveform (`composer-call-button-*`, `call-button-*`),
  then the call listening, thinking and speaking (`call-listening-*`,
  `call-thinking-*`, `call-speaking-*`, `composer-call-speaking-*`) —; a
  tab restored with an old code connecting, "Too many tries" with its wait;
  landscape's two columns, large text at 130 and 200 %; the call's capsule
  at 200 % text on 360 and 390 px, 130 % on 360 px and on its side,
  `call-<w>x<h>-text-<n>`), in
  `test-results/link/screenshots/`, and checks every control is 44
  px or more, Yap's two fonts and the logos load from the page's own origin
  (nothing asked of anywhere else), and at 360 × 780, 390 × 844, 430 × 932 and
  on its side (844 × 390) nothing scrolls sideways and the composer and Talk
  are on the first screen, Talk low and on the right, under the thumb; at
  200 % text the row still fits, the model's name with room, the waveform
  (or Send) on the card; the call's "Speaking" whole, ■ and End on the card.
  `tokens.spec.js` (no browser): link.css's `--yap-*` values are app.css's,
  light and dark; the `theme-color` metas and the manifest are the page's
  background in each; `icon.svg` is Yap's mark. Nothing on the network, no Yap
  build, no window on screen.
- **In Firefox too** (the `firefox` project, when Playwright's own Firefox is
  installed: `npx playwright install firefox`; `YAP_LINK_FIREFOX=0` leaves it
  out): `link-page`, `sound`, `mic-open`, `typing`, `picker`, `chats`, `pictures`, `words`, `pairing`, `handsfree`, `versions` and the Code side's (`code-drawer`, `code-thread`, `agent-view`, `approve`), with Firefox's fake mic
  (`media.navigator.streams.fake`, `media.navigator.permission.disabled`, its
  tone at 440 Hz) and its output muted (`media.volume_scale`); hands-free
  talk hears speech made in the page (`speechMic`: its quiet a room's, never
  nothing — Firefox sends no sound at all for a silent stream). The
  screenshots are Chromium's.

One thing the harness does that a phone doesn't: Playwright can't route a
worklet's own requests, so the tests load `mic-worklet.js`,
`player-worklet.js` and `dsp.js` through the page and hand each worklet one
inlined module (`support/harness.js`). On a phone the worklets load them the
ordinary way.
