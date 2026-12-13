# CLAUDE.md — how Yap works

Yap is a tiny **local voice-dictation tool**: press a global hotkey, speak, press
again — Yap transcribes **locally on the GPU**, optionally runs the text through an
**AI cleanup pass** (filler/punctuation/grammar), and types it into whatever window
is focused. A chime marks start/stop, a correction dictionary fixes mis-heard jargon,
and the **Yap bar** — a tiny pill above the taskbar on whichever screen you're using —
shows a live waveform while you talk, opens into Dictate / Meeting notes on hover, and
carries Yap's notices (call prompts) while its window isn't focused. Two ways to
talk to Yap's AI, kept apart: **Commands** (say its name in a dictation, or the
rewrite shortcut: the AI writes and types for you) and the **Voice Assistant**
(its own shortcut: ask out loud from any app and hear the answer).

This file is the short version: the rules we work by, how to build, test and ship,
and a one-line index of every module. **The detail lives in
[`docs/architecture/`](./docs/architecture/README.md)**, one file per area: read the
one for the area you're changing before you change it. For *where it's going* and
the competitive strategy, see `ROADMAP.md` in the **private** docs repo (below).

> **Mission — the best-of-everything blend.** Take the best of superwhisper,
> OpenWhispr, Wispr Flow, Handy, Aqua and FluidVoice into one Windows-first,
> local-first app, porting proven patterns **from source**, not screenshots:
> OpenWhispr is cloned beside this repo at `../references/openwhispr` (Handy at
> `../references/Handy`) — read its implementation first. The Settings / Language
> Models / Prompt Studio surface tracks OpenWhispr's UX and wording while keeping
> Yap's backend contract (immutable guardrails + editable body). Full notes:
> [architecture README](./docs/architecture/README.md#background-notes-from-claudemd).
>
> **Private docs (2026-10-17).** The roadmap, competitor research, feature
> checklists and internal test plans are NOT in this public repo: they live in
> the private repo `nayballs/yap-private`, cloned beside this one as **`../yap-private`**
> (`ROADMAP.md`, `docs/wispr-flow-features.md`, `docs/openwhispr-*.md`,
> `docs/competitive-analysis.md`, …). Paths in this file named `ROADMAP.md` or
> one of those `docs/` files mean that repo. Write new competitor research,
> teardown findings and plans there (or in `../references/`), never in
> this repo: its `docs/` keeps only how Yap works.
>
> **Maintainer-specific working notes live in the private repo** (`docs/maintainer.md`:
> what you may do without asking, how to hand over a change to try, the maintainer's PC).

> **Privacy in the repo.** It's public: fixtures, tests, evals and comments use fictional
> people and details (example.com, 07700 900xxx), never real names, emails, places or
> details of the maintainer or of users. The pre-push guard enforces it
> (`scripts/privacy-guard.mjs`; `npm run hooks:install` once per clone).

---

## Where things are

- `desktop/` — **the desktop app** (Tauri): `src/` its windows (Svelte), `src-tauri/` its core (Rust), `e2e/` its UI tests, `e2e-real/` its robot tests, its own `package.json`. One app for every desktop system, Windows today, macOS and Linux later: code only Windows has stays behind `cfg(windows)` with a fallback that builds elsewhere ([app-shell.md, Platforms](./docs/architecture/app-shell.md#platforms-windows-today-macos-and-linux-later)).
- `phone/` — **the phone app** ([README](./phone/README.md)): `web/` today (`page/`, served by the PC; `tests/`); native apps go beside it. The PC's side is `desktop/src-tauri/src/link/`.
- `cloud/` the accounts service · `site/` the website · `evals/` model evaluations · `docs/` how Yap works · `scripts/` dev, build, release and guards.
- The repo is an npm workspace (since 4 Nov 2026): `npm ci` at the root installs it all into the root's `node_modules`, and the root's scripts run the desktop app's (`npm run tauri dev`, `npm run build`, `npm run test:app`). Paths in these docs are from the repo root.

---

## Stack

Versions and details: [app-shell.md](./docs/architecture/app-shell.md#stack).

- **Shell:** Tauri 2 — Rust (`desktop/src-tauri/src/`) + Svelte 5 / Vite 6 (`desktop/src/`). **Rich editor:** TipTap 3 on ProseMirror.
- **Windows:** `settings` (the main window), `onboarding`, `notepad`, `quick-note`, `overlay` (the Yap bar), `doc-<hash>` (a Markdown file's).
- **Audio:** `cpal` capture, `rodio` playback. **STT:** `transcribe-rs` (vendored, `desktop/src-tauri/vendor/transcribe-rs`) — whisper.cpp on Vulkan + ONNX on DirectML; `whatlang` for a transcript's language.
- **AI:** `reqwest` → any OpenAI-compatible endpoint, the ChatGPT plan, or the on-device sidecar on llama.cpp's own `llama-server` builds.
- **Spoken replies:** Kokoro-82M (ONNX on `ort`), Windows' voices, ElevenLabs, OpenAI, Gemini, Groq. **Speaker diarization (beta):** Nemotron-3-Diarization on NeMo-Speech.cpp.
- **Text injection:** Win32 clipboard + `SendInput`; UI Automation reads the field.
- **Updates/install:** `tauri-plugin-updater` + `updates.rs` + a custom NSIS installer. **Plugins:** autostart, window-state, opener, dialog, deep-link + single-instance (held on 2.4.x).
- **Accounts (optional):** Better Auth on a Cloudflare Worker + D1 (`cloud/`). **Calendar:** Google OAuth or iCal links; `rrule` + `chrono-tz`.
- **MCP:** `rmcp` 3.9 — Yap's server (`yap.exe mcp`) and the client of connectors (preview); `toml_edit` for Codex/ChatGPT's config.
- **Claude Code:** the person's own install, unmodified, as a child process (`claude -p`, stream-json) on their own sign-in (`ai/claude_code.rs`). Never "Claude Code" in a feature's name.
- **Context menus:** `webview2-com` cuts WebView2's menu down to the editing commands.

---

## Architecture / runtime flow

```
global hotkey ─▶ input_hook ─▶ "dictation-key-pressed" / "-released"
                                        │  (lib.rs routes both → pipeline.on_key)
                                        ▼
                              Pipeline (toggle OR push-to-talk)
                    ┌───────────────────┴───────────────────┐
              start_recording                        stop_and_transcribe
                    │                                        │
        cpal mic stream → 16kHz mono f32      take audio ─▶ STT engine (blocking task)
        buffer (downmix + resample in              │  (transcribe-rs, warm engine)
        the audio callback); emits           AI cleanup pass (ai/llm.rs, if enabled)
        "yap-amp" peak for the                    │
        scrolling waveform                   apply_dictionary()
                    │                              │
            "yap-state" drives the        text_injector (clipboard paste [+ Enter])
            overlay + tray                        │
                                            emits "yap-transcript"
```

After transcription: **AI cleanup (in the style of the kind of app, at its strength) → a transform on every dictation (optional) → dictionary (exact, then fuzzy near-misses) →
the "press enter" voice command → snippets → fit to the kind of app and the text
around the cursor → inject → submit key, or the correction watch**. Cleanup is
best-effort — any error/timeout falls back to the raw transcript, so dictation never
blocks. The full order and its rules: [dictation.md](./docs/architecture/dictation.md#the-pipeline-order).

---

## Module index (`desktop/src-tauri/src/`)

One folder per area (an area's `<area>.rs` lists its modules); a big module's parts are its children
(`dictation/pipeline/`…), each named in its area's doc; a module never repeats its folder's name (`meetings/audio.rs`, not `meetings/meeting_audio.rs`). The tree and its rules: [app-shell.md](./docs/architecture/app-shell.md#modules).

**Dictation** — [dictation.md](./docs/architecture/dictation.md)
- `dictation/pipeline.rs` (+ `pipeline/`) — the heart: record, transcribe, deliver, Undo. The `processing` guard (`Busy`) is let go however a task ends; the warm engine is lent in turns (`EngineCell`), never loaded twice.
- `dictation/gesture.rs` — push-to-talk's pure state machine: hold, double-tap hands-free, tap, triple-tap.
- `dictation/coaching.rs` / `dictation/tips.rs` — push-to-talk coaching hints and feature tips, counted in `hints.json`.
- `dictation/input_hook.rs` (+ `input_hook/held.rs`) — low-level keyboard and mouse hooks: every binding, clashes, the keys held.
- `dictation/side_buttons.rs` — the mouse's side buttons set up in one step; Undo / Remove.
- `dictation/transforms.rs` — saved transforms: one-key rewrites of the selection or the last dictation.
- `dictation/ask_or_edit.rs` — the rewrite shortcut on a selection: edit it, or answer about it when in doubt.
- `dictation/command_screen.rs` — a Command that drafts from the window in front; a cloud model sees it only once allowed.
- `dictation/languages.rs` (+ `languages/`) — My languages, language shortcuts, the "You spoke French" nudge.
- `dictation/partials.rs` / `dictation/agent_detect.rs` — live partials; Commands by name.
- `dictation/mic.rs` — the dictation mic, opened on demand, on its own thread.
- `dictation/mics.rs` (+ `mics/`) — the microphones' order and Windows' list watched; `pipeline/unplugged.rs` ends a dictation whose mic left.
- `dictation/mic_watch.rs` / `dictation/mic_quiz.rs` / `dictation/mic_privacy.rs` / `dictation/mic_tips.rs` / `dictation/lid.rs` — a dead mic, the mic quiz, Windows' privacy switches, mic-quality tips, the laptop's lid.
- `dictation/stt.rs` — `SttEngine` over transcribe-rs: the model registry, download + verify.
- `dictation/stt_speed.rs` — the speech engine's device on this PC, from a one-time benchmark.
- `dictation/slow.rs` / `dictation/cap.rs` — "Taking longer than usual…"; the 15-minute dictation limit.
- `dictation/meter.rs` — the waveform's level (`yap-amp`).
- `dictation/recent_audio.rs` — a day of dictation audio (`recent-audio/`), to run one again.
- `dictation/media.rs` — Upload's audio-file decoding and chunking.
- `dictation/sound.rs` (+ `sound/packs.rs`) — Yap's sounds, made from numbers (no files).
- `dictation/mute.rs` / `dictation/media_pause.rs` / `dictation/other_apps.rs` — other apps silenced or paused while dictating, restored exactly; one ledger for every turn-down.
- `dictation/history.rs` (+ `history/keep.rs`) — local dictation history; Keep history.
- `dictation/stats.rs` (+ `stats/`) / `dictation/milestones.rs` — stats that outlast history (`dictation_stats.json`, numbers only); milestones.
- `dictation/check.rs` (+ `check/score.rs`) — `yap.exe dictation-check` (debug): your own dictations against a baseline.

**Pasting** — [pasting.md](./docs/architecture/pasting.md)
- `pasting/text_injector.rs` — private, verified clipboard paste, every `SendInput` checked; left on the clipboard when it can't land.
- `pasting/read_check.rs` — did the app itself read the paste; the person's clipboard put back after.
- `pasting/rich.rs` — rich snippets: Yap's markdown subset → plain text and CF_HTML.
- `pasting/as_said.rs` — "Use what I said", only where it can select exactly what it pasted.
- `pasting/last.rs` / `pasting/send_key.rs` — Paste / Copy last transcript; the Send shortcut (never Enter).
- `pasting/elevated.rs` — apps running as administrator: the text is left on the clipboard.
- `pasting/modifiers.rs` — stuck Alt/Win/Shift/Ctrl let go before Yap's keys.
- `pasting/slices.rs` — long pastes in slices, under coding CLIs' and terminals' limits.
- `pasting/stacked.rs` / `pasting/mentions.rs` / `pasting/file_tags.rs` / `pasting/compose.rs` — stacked messages, "at Sam" and files said aloud, a dictation in steps.
- `pasting/selection.rs` — UI Automation reads: the text around the cursor, the selection, did a paste land.
- `pasting/smart_insert.rs` — fits a dictation to the text around the cursor.
- `pasting/app_kind.rs` — terminal / coding CLI / chat app / other, and what each changes.

**Dictionary** — [dictionary.md](./docs/architecture/dictionary.md)
- `dictionary/fuzzy.rs` — near-miss correction (never everyday words), the prompt-echo guard.
- `dictionary/usage.rs` / `dictionary/variants.rs` — how often each word is used; several ways one word is heard.
- `dictionary/files.rs` — the Dictionary's Import… / Export… files.
- `dictionary/learn.rs` / `dictionary/snippet_offer.rs` — words and snippets offered from what you do.
- `dictionary/spoken_names.rs` — how names spelled far from how they're said sound.
- `dictionary/screen_terms.rs` (+ `dictionary/screen_terms/`, `screen_terms/code.rs`) — names and terms read off the window in front, for that dictation only.

**AI models** — [ai-models.md](./docs/architecture/ai-models.md)
- `ai/about_you.rs` (+ `about_you/units.rs`) — About you: Region, name and note, the block every prompt ends with.
- `ai/llm.rs` (+ `llm/anthropic.rs`, `llm/responses.rs`) — the OpenAI-compatible client, immutable base prompts; Anthropic's and the ChatGPT plan's APIs.
- `ai/chatgpt.rs` (+ `chatgpt/`) — Sign in with ChatGPT; tokens in Credential Manager.
- `ai/claude_code.rs` (+ `claude_code/`) — the person's own Claude Code as a child process; `yap.exe fake-claude` the tests' stand-in.
- `ai/claude_plan.rs` (+ `claude_plan/`) — Your Claude plan in every scope, through the person's own Claude Code; signed out, said wherever you are with Sign in again, watched until it's back (`claude_plan/sign_in.rs`); a question asked out loud from another app gets a lean session of its own with the chat's latest messages, never the conversation's whole-chat session (`chat/turn/plan.rs` `lean_turn`, `sessions::lean_slot`).
- `ai/cleanup_styles.rs` — cleanup's tone per kind of app; an answer that lost the dictation is thrown out.
- `ai/writing_samples.rs` — your own writing for rewrites, never cleanup.
- `ai/cleanup_strength.rs` / `cleanup_format.rs` / `cleanup_context.rs` — strength (None = off), lists laid out, the text before the cursor.
- `ai/local_llm.rs` (+ `local_llm/`) — the on-device sidecar on llama.cpp's own builds, self-updating; a key per launch, never on the command line; a model too big for the card left to llama.cpp's own fit, no `-ngl` (`gpu_layers`).
- `ai/gguf.rs` / `ai/gpu.rs` / `ai/hardware.rs` — GGUF headers and memory estimates; the graphics cards; picks by hardware.
- `ai/ai_model.rs` — which model a scope's next call goes to.
- `ai/effort.rs` — effort per cloud model; Fast mode.
- `ai/model_catalog.rs` — providers' live model lists, cached a day.
- `ai/usage.rs` (+ `usage/`) — every AI call's tokens, counted in one place (`llm::post_chat_request`); cached prompt tokens priced at their own rates (`usage/prices.rs`).
- `ai/eval.rs` (+ `ai/eval/`) — model evaluations (`yap.exe eval`) through the real Chat code.

**Chat and the Voice Assistant** — [chat-and-assistant.md](./docs/architecture/chat-and-assistant.md)
- `chat/chats.rs` — conversations (`chats.json`) and the checks on every answer.
- `chat/chats/branches.rs` — Edit's versions (‹ 1/2 ›; an older Retry's on its answer still switch): the branch shown is `messages`, the rest in `branches` + `chat_branches.json` (an older Yap's save drops them; put back if they fit). In a Code chat Edit is Rewind. Under an answer no 👍 / 👎 or ↻ (taken out 16 Nov 2026): Copy, Fork from here (`chat_fork`; a Code chat's `agent_fork`), Pin as chapter (`chat_chapter_pin`, `cards/chapters.rs` `pin_title`), Read aloud.
- `chat/budget.rs` / `chat/compact.rs` — long chats sized to the model's real context.
- `chat/note_chats.rs` — a meeting's Ask thread, kept with its note.
- `chat/skills.rs` — Skills: saved instructions run with `/name`.
- `chat/routines.rs` (+ `routines/schedule.rs`, `routines/run.rs`) — Routines: Skills that run by themselves (a schedule, after a meeting, before one) while Yap runs, one at a time, never over a dictation or a meeting, 20 a day; `routines.json`, never chats.json.
- `chat/tools.rs` (+ `tools/`) / `chat/note_text.rs` — the tool loop. After outside content (web, screen, a connector) apps, the clipboard and memory stay locked.
- `chat/activity.rs` / `chat/stream.rs` — what Chat is doing now; streamed answers, ■ Stop.
- `chat/commands.rs` / `chat/turn.rs` (+ `turn/`, `turn/fit.rs`) — the Chat view's commands; one chat turn's steps, in order.
- `chat/tools/agents.rs` — Yap Code's four tools; never after web content.
- `chat/tools/connectors.rs` — connectors' tools in Chat (preview), every call through `consent::decide`.
- `chat/assistant.rs` (+ `assistant/`: `connector_ask.rs`, `screen.rs`, `selected.rs`, `skill.rs`, `spoken_ok.rs`: every card that asks first, said and answered out loud) — the Voice Assistant; off during meetings. With Chat in view it takes what a typed question would (the box's files and quote, a project's new chat); from another app, only the screenshots waiting.
- `chat/pages.rs` (+ `pages/`: `view.rs`, `see.rs`, `read.rs`, `act.rs`, `backend.rs`, `sim.rs`, `dev.rs`, `preview.rs`, `pick.rs` (a React page's component, owners, props and source too), `thumb.rs`: a page's picture for its card under the answer; `find.rs`: `browser_find` by a description, ranked deterministically, no model, each match with why; `act/upload.rs`: `browser_upload`, files from this PC to a page's file field — the workspace, a file the person named, in Bypass any — never Windows', Yap's, AppData's, hidden or key files, asked first but in Bypass) — the browser beside the chat: its own WebView2, no Yap IPC, public http(s) only; clicks, keys and hover as real input (DevTools' `Input`, the script's own events the fallback, never both); `files.rs` a Code chat's own HTML file on this PC, its folder answered by the page webview's hook at `https://<token>.files.yap.invalid/` (no listener; its workspace or added folders, in Bypass any but Windows' and Yap's own); `dev.rs` the console, network, a script (asked first, but in Bypass; its own scope, a promise awaited, `timeout_ms`, a long value read on by `offset` or saved whole by `save_to`) and the view, a Claude Code session's only; `read.rs` a page read in parts (`offset`, `next`), its tables as rows and its accessibility tree (`mode: "tree"`); every page script sees inside open shadow roots (web components: `pages.rs` `deep_js!`).
- `chat/see_screen.rs` — `look_at_screen` (asked out loud from another app: the window in front); never in a meeting.
- `chat/think.rs` — Think it through, on the on-device model.
- `chat/documents.rs` (+ `documents/rich.rs`, `blocks.rs`) — documents beside the chat; the person's edits win (`merge3`); a plan chat's over the run endpoint (`claude_live/documents.rs`).
- `chat/pictures.rs` (+ `pictures/local.rs`: a picture file on this PC, by its path; `pictures/markdown.rs`: a markdown picture's "Show image", fetched only on its click, never kept) — find and show pictures.
- `chat/shares.rs` — `share_files`: files shared into the conversation (a picture inline, other files as chips that open beside the chat: `chat_file_read`), an agent's report showing its turn's pictures.
- `chat/attachments.rs` (+ `attachments/pdf.rs`, `scan.rs`, `word.rs`, `doc.rs`, `powerpoint.rs`, `sheet.rs`) — files attached to a question (+ or dropped): text, code, a PDF's (scanned pages by Windows' OCR, 20 at most, the rest named), a Word file's (`.docx`, `.doc`) and a presentation's slides and notes, read on this PC, a spreadsheet's cells as tables (cut to the model's room), sent before the question and in its history; kept in `chat-files/` like screenshots ("Keep chat files"); anything else said plainly.
- `chat/sheets.rs` (+ `sheets/xlsx.rs`, `xls.rs`, `delimited.rs`, `view.rs`) — spreadsheets read on this PC: `.xlsx`/`.xlsm` by IronCalc (styles, and formulas a script left with no results calculated), `.xls`/`.xlsb`/`.ods` by calamine, `.csv`/`.tsv`; the sheet view's commands (a Code chat's workspace or an attachment's copy only, rows a stretch at a time, live by the file's size and time).
- `chat/sheets/edit.rs` + `save.rs` + `patch.rs` — a Code chat's `.xlsx`/`.csv` edited in the sheet view (IronCalc's `UserModel`: calculated, Undo/Redo); saved only while the file is what was read (size, time and bytes), by writing just the cells changed into its own XML — never IronCalc's writer, which drops charts, comments, validation, macros; read only while an agent works in the folder; typed in the Region's locale (`xlsx::locale_for`), Alt+Enter wraps.
- `chat/sheets/shift.rs` (+ `shift/parts.rs`) — rows and columns put in or taken out (a header's menu) as Excel does it: every reference moved in every part (formulas, names, merges, rules, charts, anchors, comments, tables), read again as the workbook shown and checked cell by cell against IronCalc's own Insert/Delete; a part it can't move refused with why.
- `chat/mode.rs` — Chat's permissions (8 Dec 2026): the chip under a plain chat's box, Ask or Bypass permissions for every plain chat (`chat_bypass`, its warning once); in Bypass a turn at Chat asks no permission (`stream::Unasked`: no card before a page action, an app's access or a connector; a question about the work only when stuck, one a turn, 10 Dec 2026), a Code chat's by its own Mode; never a phone's or another app's.
- `chat/incognito.rs` — Incognito chats (a new chat's ghost): in memory only, never listed, searched or remembered, gone when left.
- `chat/side.rs` — Side questions (Ctrl+;): a quick question about the chat, Chat's model with the thread and no tools, answered in a box over it and never saved; Keep it adds an ordinary exchange (not while the thread answers). A Code chat's session never sees it, and hears of a kept one with its next message.
- `chat/projects.rs` (+ `projects/parts.rs`, `projects/knowledge.rs`, `projects/sources.rs`) — Projects: a group of chats sharing instructions and files (read as attachments are), whole while they fit half a request, else searched in parts sized to the model (pages, slides, rows, sections) — the matching parts with each question, `read_project_file` / `search_project_files`, BM25 plus meaning when it's on; the parts an answer cites are numbered sources, one numbering with the web's, a pill opening the file at its place (`views/chat/ProjectFileTab.svelte`, a spreadsheet in the sheet view); its page in Chat; `projects.json`, `projects/`.
- `chat/styles.rs` — Styles: how a chat's answers are written (Normal, Concise, Explanatory, Formal, your own), from the box's + menu (Style ›, a chip in the box while not Normal: `chatStyles.svelte.js`) or Settings → Skills' Chat styles; `chat_styles.json`.
- `chat/research.rs` (+ `turn/research.rs`; `research/helpers.rs` + `turn/research/helpers.rs`: a helper per part of the plan searching at once, then the lead writes the report from their findings) — Research: the box's + menu (a chip in the box while on) or a plain "research …"; a plan to approve (its plan step sees the question's screenshots), searches and reads uncapped since 20 Nov 2026 (45 min its only backstop; the tool loop's pages what the model holds), a report document citing only pages read, each by its own title; a question asked with the switch keeps it (`ChatMessage::research`): an Edit researches again.
- `chat/auto_archive.rs` — Auto-archive (off by default): chats not used in 7 / 30 / 90 days archived at start and daily, one `set_archived` write a run; never one at work, shown, incognito or a meeting's; said quietly in the window, with Undo.
- `chat/export.rs` — Export a chat (a conversation's ⋯): a Markdown file and its pictures in a folder beside it, never uploaded.
- `chat/cards.rs` (+ `cards/ask.rs`, `cards/next_step.rs`, `cards/chapters.rs`, `cards/outline.rs`) — the cards Chat's model puts in the thread: a question (`ask_user`, answered by click or out loud, kept answered), the next-step box, chapters, a new document's outline before the writing (Go or Edit; "Show the outline before writing"); the plan's runs and a Code chat's own session (its box and chapters, kept with its report's answer) over `claude_live/cards.rs`.
- `chat/made.rs` (+ `made/serve.rs`) — `show_visual`: an SVG diagram or small HTML widget in the answer, a sandboxed frame (`yapmade` scheme, its CSP in the response, no Yap IPC); kept in `chat-made/<chat>/`, never chats.json.
- `chat/made/pages.rs` — `save_page`: pages Yap keeps (the artifacts', local only), a version each change with its id, beside the chat in the same sandbox; in the chat's Outputs; its ⋯ Save as… and Open in browser (`outside_document`: a temp copy, swept after a day).

**Computer use** — [computer-use.md](./docs/architecture/computer-use.md)
- `computer.rs` — Chat's model sees and drives the apps the person allows, the Claude desktop app's tools (`request_access`, `screenshot`, `zoom`…), one executor for the tool loop and Claude Code (`claude_live/computer.rs`, a `yap-computer` server); Claude only, typed in Chat or asked out loud from any app (its cards on the bar), never in a meeting, a call or a dictation.
- `computer/access.rs` / `computer/grants.rs` — the access card (act "access"); the apps allowed per chat, in memory, each one's tier (browsers read only, terminals and IDEs clicks only); never Yap or a password manager.
- `computer/windows.rs` / `computer/shot.rs` / `computer/frame.rs` / `computer/sim.rs` — whose each window is; one display captured with every other window masked (Yap's too); screenshot ↔ physical pixels; the stand-in desktop for tests (widgets that take clicks and typing).
- `computer/act.rs` / `computer/checks.rs` / `computer/input.rs` / `computer/uia.rs` — the input tools; the checks before each (where it lands, the tier, system combos, links, passwords, a Send asked first); `SendInput` marked as Yap's own; what's under the point.
- `computer/batch.rs` / `computer/open.rs` / `computer/clipboard.rs` — `computer_batch` (stops at the first error, coordinates from the screenshot before it); `open_application` (an allowed app raised, else started from its Start-menu entry); the clipboard with its grants. On an Anthropic key the API's own `computer_toolset_20260801` in place of its members (`ai/llm/anthropic.rs`).
- `computer/teach.rs` (+ `teach/tooltip.rs`) — teach mode: `request_teach_access`, `teach_step`, `teach_batch`; a native, never-focused tooltip beside the anchor, kept out of captures; Next runs the step, Exit or Esc ends the tour; Yap's window steps aside until the turn ends (`chat/turn.rs`).
- `computer/record.rs` — `start_recording` / `stop_recording`: an allowed app's window recorded while Claude acts (recording.rs), up to 12 stills back as pictures, every frame a file, the MP4 named; the bar shows it, the person's ■ stops it.
- `computer/elements.rs` (+ `uia/tree.rs`) — elements instead of pixels (beyond the desktop app): `read_window` lists an allowed window's UI Automation tree by ref; `click_element` / `set_value` / `toggle_element` / `select_element` act through the element's own pattern, no mouse moved, the same checks as a click or typing; a ref found again by its place, still what was read.
- `computer/watch.rs` / `computer/indicator.rs` — one chat drives at a time, and Esc or the person's own mouse or keys stop it (fed by `input_hook`); "Yap is using your PC" on the bar and a border round the display.

**Snip to Chat** — [snip.md](./docs/architecture/snip.md)
- `snip.rs` — drag a box over any screen into Chat (Shift as you let go puts it on the bar's tray, the screen live for the next; Ctrl copies, Ctrl+S saves); never sent by itself; the `yapsnip` scheme.
- `snip/tray.rs` — the snips waiting on the Yap bar (`lib/bar/SnipTray.svelte`): each next snip a fresh capture; Send to Chat, or the next let go without Shift, puts them all in Chat's box.
- `snip/waiting.rs` — the screenshots waiting in Chat's box, kept in Rust.
- `snip/capture.rs` / `snip/hdr.rs` — every monitor at once; HDR → sRGB.
- `snip/overlay.rs` / `snip/geom.rs` / `snip/pick.rs` / `snip/copy_save.rs` — the native overlay, its pure maths, the windows to pick, copy and save.
- `snip/attach.rs` / `snip/ocr.rs` / `snip/thumbs.rs` — pictures pasted into Chat, OCR, thumbnails at exact device pixels.
- `snip/images.rs` / `snip/turn.rs` / `snip/vision.rs` / `snip/dump.rs` — `chat-images/`, image parts per provider, which models read images.

**Recording the screen** — [recording.md](./docs/architecture/recording.md)
- `recording.rs` — Win+Alt+V or Chat's +: Snip's overlay chooses what, letting go records, again stops it into Chat's box; its frames are chat screenshots naming it (`ChatImage::video`/`at_ms`), its video `chat-videos/<id>.mp4` played over `yapsnip`'s `video/<id>` (ranges).
- `recording/clicks.rs` — the clicks while recording, the person's (the mouse hook) and Claude's own (noted as computer use sends them, "by Claude"), each looked at 300 ms after (ringed) with a burst after, listed in frame pixels (a window recording's by the window's place, `capture::window_place`); with full-size frames, bursts after a change, the pointer alone never a change and contact sheets (`frames.rs`, `Meta::captured`). When to look and what to keep: `frames::Sampler` / `Collector` (past 80, the frame most like a neighbour goes, never a time gap), shared with `yap.exe record-replay` (a video's frames run again).
- `recording/voice.rs` — what you say while recording, transcribed as each stretch ends (the warm engine, lent), on the frames' clock (`Meta::said`), shown as a message under the player (a moment plays from there); your voice into the video's sound too (`Feed`, from the mic's callback); the assistant's shortcut during a recording stops it and asks about it (`recording::assistant_key`).
- `recording/capture.rs` / `recording/encode.rs` / `recording/frames.rs` — WGC kept running, a pixel shader (HDR right) into each frame; Windows' own H.264 + AAC (MediaTranscoder, no ffmpeg; the sound a second stream, `encode::SoundIn`); a still each time the picture changed (≤ 1920 px), 16 a question to a plain chat's model and 12 pictures plus every file to a Code chat's Claude Code, shared between its recordings, the frames that differ most (`frames::pick_for_model`, each one's `look`); "Keep recordings" and "Where recordings go" in Settings → Privacy (`recording_days`, `recording_dir`).

**Memory** — [memory.md](./docs/architecture/memory.md)
- `memory.rs` (+ `memory/`, `memory/small.rs`, `memory/import.rs`) — what Yap remembers about you (`memory.json`).

**Meeting search** — [search.md](./docs/architecture/search.md)
- `search.rs` (+ `search/`) — search by meaning on this PC; never in a dictation's way.

**Web search and apps** — [web-and-apps.md](./docs/architecture/web-and-apps.md)
- `web.rs` (+ `web/`) — web search, or free sources with no key; never a search engine scraped.
- `apps.rs` (+ `apps/`) — opens Start-menu apps on request.

**Spoken replies** — [spoken-replies.md](./docs/architecture/spoken-replies.md)
- `voice/tts.rs` (+ `voice/tts/`, `voice/tts/marks.rs`, `voice/tts/maths.rs`) — the voices, the speaker queue, word timing; maths said in words ("$\pi r^2$" → "pi r squared", the Region's words), lit as one formula on the reading card.
- `voice/duck.rs` / `voice/read_aloud.rs` — other apps turned down while Yap speaks; Read aloud anywhere (an answer's or a note's card off the bar while its window is in view).

**Notes** — [notes.md](./docs/architecture/notes.md)
- `notes.rs` — the notes store (`notes.json`); nothing new only in fields an older Yap's save would drop.
- `notes/edits.rs` / `notes/transcript_edits.rs` — fixing lines and the summary; a summary run never writes over the person's words.
- `notes/tasks.rs` + `notes/task_store.rs` — the summary's checkboxes; tasks (`tasks.json`).
- `notes/retention.rs` / `notes/pins.rs` — deleting old transcripts; pinned notes (`note_pins.json`).
- `notes/versions.rs` / `notes/transform.rs` — each note's version history; transforms on a note.
- `notes/quick_note.rs` (+ `quick_note/`) — the quick note: a small always-on-top window, saved as ordinary notes.
- `notes/md_file.rs` (+ `md_file/`) — Markdown files in a `doc-<hash>` window, saved back only while unchanged on disk.

**Meetings** — [meetings.md](./docs/architecture/meetings.md) (guide: [`docs/meetings.md`](./docs/meetings.md))
- `meetings/recorder.rs` — the recorder: mic + loopback, chunking, echo, one clock; one recorder per start.
- `meetings/audio.rs` (+ `meetings/audio/`) / `meetings/disk_watch.rs` — the meeting's audio kept as FLAC; the drive's room.
- `meetings/summary.rs` (+ `meetings/summary/`) — rolling digests and the action plan.
- `meetings/end.rs` / `meetings/refine.rs` — a recording's end; the refined transcript.
- `meetings/assist.rs` / `meetings/coach_marks.rs` — the notepad's AI; first-meeting coach marks.
- `meetings/notepad.rs` / `meetings/sleep.rs` — the notepad window; the PC asleep mid-meeting.
- `meetings/import.rs` (+ `import/`) — Import a transcript… from other apps.

**Speakers** — [speakers.md](./docs/architecture/speakers.md)
- `speakers/diarize.rs` (+ `speakers/diarize/`) — the beta speaker engine in a `yap.exe diarize` child.
- `speakers.rs` (+ `speakers/labels.rs`) / `speakers/naming.rs` — the speaker map and names on lines; who each voice is.
- `speakers/voiceprint.rs` (+ `voiceprint/`) + `speakers/voices.rs` — voiceprints, never kept.
- `speakers/rerun.rs` / `speakers/flags.rs` / `speakers/clip.rs` / `speakers/call_ui.rs` — Find speakers, Merge / Split, a voice's ▶, the call app's view.

**Call detection and guard rails** — [call-detection-and-guards.md](./docs/architecture/call-detection-and-guards.md)
- `calls/meeting_detect.rs` (+ `meeting_detect/auto_offer.rs`) — notices calls and asks.
- `calls/audio.rs` / `calls/app_icons.rs` — the call's own mic and mute; the call apps' icons.
- `calls/meeting_guard.rs` — length limit, quiet meetings, check-ins.
- `calls/capture.rs` — meeting windows hidden from screen capture while recording.

**Calendar** — [calendar.md](./docs/architecture/calendar.md) (guide: [`docs/calendar.md`](./docs/calendar.md))
- `calendar.rs` (+ `calendar/`: `brief.rs`, `codes.rs`, `filing.rs`, `filing/companies.rs`) — Google/iCal sync, reminders, pre-meeting briefs, folder rules.

**Yap bar** — [yap-bar.md](./docs/architecture/yap-bar.md)
- `bar.rs` (+ `bar/overlay.rs`) — the bar: click-through, never focused, one card at a time; its size `overlay::size_on` (compact while only the idle pill shows, so other apps' window masks lose only that), never placed at what Windows reports (a minimised window's 160 × 28).
- `bar/pointer.rs` / `bar/menu.rs` — first-use pointers; the ^ menu's extras.

**Notices** — [notices.md](./docs/architecture/notices.md)
- `notices/policy.rs` — the notice policy, in one place.
- `notices/alert.rs` / `notices/kinds.rs` / `notices/win_toast.rs` — notices to act on; kinds with a daily cap; Windows notifications.

**Integrations** — [integrations.md](./docs/architecture/integrations.md)
- `integrations/bridge.rs` — the token-authenticated local API (`~/.yap/cli-bridge.json`).
- `integrations/mcp.rs` — `yap.exe mcp`: Yap's MCP server (meetings + notes; while the person allows it, Code chats too: `message_code_chat` goes straight in to the chat's Claude, shown as from that app, its answer waited for: `agents/linked.rs` `outside_message`).
- `integrations/mcp_clients.rs` — "Add to Claude / ChatGPT / …": edits AI apps' configs safely.
- `integrations/claude_live.rs` (+ `claude_live/`) — the loopback endpoint Claude Code runs talk back to, a key per run.
- `integrations/connectors.rs` (+ `connectors/`) — Connectors (preview; off: nothing read, started or sent): Yap as an MCP client.

**Yap Code** — [yap-code.md](./docs/architecture/yap-code.md)
- `agents.rs` (+ `agents/`, `agents/remote.rs`) — Yap Code (off by default): the person's own Claude Code sent to work in a workspace, at the chat's Mode (Bypass: nothing asks, after outside content either; read-only runs for "catch up"), on the model and effort Chat sizes it to (`agents/sizing.rs`: the person's words win; Settings' optional "Most Chat may choose"); its name one constant (`agents::FEATURE`).
- `agents/rewind.rs` — Rewind and Fork from here on the person's message in a Code chat (the Claude Code app's message actions): Claude Code's own fork of the session at the end of a turn (`--fork-session --resume-session-at`, each turn's `end_uuid`), a Rewind's files back through Claude Code's own checkpoints (`--rewind-files`, each turn's `checkpoint`; no Undo or copies of Yap's, as the Claude app); not while Claude works.
- `agents/direct.rs` — a Code chat that works directly (on the Claude plan, on by default): what's typed goes straight to the chat's Claude Code session as it is (nothing of Yap's added, nothing said first) with its screenshots, its own words the answer (a turn with nothing to report: just the message and the answer); the chat itself, never an agent (no tab by itself, no Agent panel row, "Claude is working" on the bar: `works_directly`; the helpers it sends are the panel's rows), Yap's meetings, notes, tasks and calendar readable on request (never its memory), Yap's browser beside the chat on every turn of its session, one Chat's model handed it too (`runner::own_session`) (open, read, look, and act: clicks, typing, keys — Chat's rules, a buy or send asks first, in Bypass Claude asks in the chat instead; never a phone's turn) and the screen look when asked (Chat's switches), none of Yap's own app or page shortcuts first; a question asked out loud with Chat in view and a paired phone's go the same way (a phone's turn at most at Auto); never for one asked out loud from another app, nor a chat off the plan (Chat's model hands those over).
- `agents/servers.rs` — a Code chat's dev servers from its `.claude/launch.json` (Claude Code's own format): started, ports, output, stopped, never outliving Yap; a running one's localhost page the one exception to "never this PC" (`running_origin`); `chat/pages/preview.rs` its Claude's `preview_*` tools.
- `agents/editors.rs` — where a Code chat's file links open ("Open file links in": Yap's file view, an editor found on this PC through App Paths, the Uninstall registry, its folders and PATH, at the line, or Windows' default app, never for a file it would run): the program itself, every path quoted, only a file `agents/files.rs` found in the workspace; a test run keeps the command (`e2e_file_opens`).
- `agents/usage.rs` — what each agent turn used: tokens, the context's fill, its cost estimated (the Agent panel's numbers).
- `agents/words.rs` — a turn's final words kept whole (past 8,000 characters in `agents/<id>/words/<n>.md`, 200,000 at most), read whole by the page, the report and `agent_status`; the report tells them as the chat model's room holds, `agent_status` reads the rest in parts (`turn`, `offset`); a cut at a line or a word, never mid-word.
- `agents/changes.rs` — files a turn's commands made or changed (a script, `npm`, a formatter), for Outputs and Files changed: the workspace before and after (`git status`, else a capped walk), only what changed while a command ran; nothing copied (Rewind leaves a command's changes, as the Claude app).
- `agents/context.rs` — the summary's Context broken down: Claude Code's own `/context` for the chat's session (`--resume … --no-session-persistence`: never written into it, no turn, no cost; never while it works), its `context_usage` read, the markdown the fallback, else the one number.
- `agents/prs.rs` (+ `prs/fake.rs`) — the summary's Changes: the branch's pull requests from the person's own `gh` (no token of Yap's; a quiet line without `gh`, a sign-in or a remote), checks in GitHub's words (each one's latest run; cancelled, skipped, neutral never failing); `yap.exe fake-gh` the tests' stand-in.
- `agents/prs/watch.rs` — Auto-fix (10 Dec 2026, the Claude app's): an open pull request's switch in the summary; while Yap runs its `gh` asks every 3 minutes, and a failing check, a conflict or someone else's new comment wakes the chat's Claude once (`linked::from_github`: idle only, its own Mode, framed as GitHub's, never merge); ends merged, closed or after a week; `pr_watch.json`.
- `agents/files.rs` — a Code chat's paths as links to its files (`code_files_check`): only files in its own workspace, resolved from the conversation in Rust (`..`, device paths and links out refused after `canonicalize`); the read-only file view, Open in editor (never a file's default app), the summary's Environment (branch, worktree from `.git`).
- `agents/run_block.rs` — ▶ Run on a one-line shell block of a Code chat's answer: run in its workspace by Yap itself (not the session), asked first but in Bypass (refused unasked), Git Bash / PowerShell / cmd, output to the Runs tab (`yap-code-run`), never outliving Yap.
- `agents/output.rs` — what a command printed, its start and its end, for its row in the thread; in the agent's own log, never sent to a phone.
- `agents/mention.rs` — `@` in a Code chat: the workspace's files (`git ls-files`, else a walk past build output), fuzzy, for the picker; `@path` goes in the words as Claude Code reads it.
- `agents/pictures.rs` — a picture a step's answer carried (a picture file read, a screenshot), kept in `agents/<id>/pictures/` (the newest 120, the oldest giving way), never `chat-images/`; shown at the end of its line — a Code chat's screenshots only there, never with the message (`claude_live::eyes::shots_with_question`).
- `agents/shots.rs` — a Code chat's screenshots also as files (`code-shots/<chat>-<createdTs>/shot-<n>.png`, named after the message's words, the folder `--add-dir` on its runs) so Claude can hand one to a helper; gone with their picture, the folder with its chat.
- `agents/menu.rs` (+ `agents/plugins.rs`) — a Code chat's + menu (the Claude Code app's): what Claude Code offers in a workspace (slash commands, MCP servers, plugins: each run's init, else a look with no message), the chat's added folders (`--add-dir`, never system folders or Yap's data) and servers off (`--disallowedTools mcp__<name>`), in `code_menu.json`; plugins switched with `claude plugin`, never installed.
- `agents/linked.rs` — Code chats that work together (7 Dec 2026, the Claude app's sessions): a Code chat's own Claude has `list_chats`, `read_chat` (Code chats only, never a plain chat), `start_chat` (a side chat nested under it; at once only in a turn of the person's own words, else `propose`: a card, Start / Dismiss) and `message_chat`; a turn another chat's words began reports back to it as its next turn, delivered only when idle, at no higher a Mode than the sender's; `code_links.json`.
- `agents/worktrees.rs` — a side chat's own git worktree (10 Dec 2026, the Claude app's): in a Git workspace it works on `claude/<name>` in `<repo>/.claude/worktrees/<name>`, cut from its starter's commit, beside it; `code_chat::folder_of` is the worktree under the workspace's name and cap; gone with its chat only when nothing in it changed; `code_worktrees.json`.
- `agents/away.rs` — a long Code chat left alone, compacted in the background while the person is away (Claude Code's own `/compact`; 60 % of the window, at most 200k; 15 min alone, 10 min with no input or not shown; once a turn); a message sent meanwhile waits for it; its line in the thread with the summary.
- `agents/slash.rs` — a Code chat's own `/clear` (its agents set aside, the next message a new session, the thread kept under a divider) and `/compact` (Claude Code's own compaction of its session, run headless, saved into it); `/model` is the page's (the chip, effort kept), and so is Yap's own `/agents` (the chat's Agent panel, a plain chat's too; `codeMenu.svelte.js`).

**Yap Link (the phone)** — [link.md](./docs/architecture/link.md)
- `link.rs` (+ `link/`) — Yap's AI from a paired phone on the home Wi-Fi (off by default); never on a Public network. The chat a phone shows follows the PC's (`link/follow.rs`, 7 Dec 2026): every chats.json save tells the phones showing a chat that changed (`chat_changed`), and the answer being written there — a Chat turn's stream, a Code chat's own Claude at work — goes as `live`, never to the phone that asked; the page asks for its chat again after every reconnect. Edit's versions there: one version shown a conversation, the PC's, the last switch winning (`versions_changed`); ✎ from a phone in plain chats only (✎ names the question by its place and its time in Chat); an answer's row Copy · Read aloud · its time.
- `link/code.rs` (+ `code/gates.rs`, `code/view.rs`) / `link/lanes.rs` — Remote Control (off): Yap Code from a phone, every message through the gates.

**Accounts** — [accounts.md](./docs/architecture/accounts.md)
- `auth.rs` — optional accounts: sign-in, the session.

**Network receipts, Report a problem** — [privacy-receipts.md](./docs/architecture/privacy-receipts.md)
- `privacy/net.rs` — every request through one place (`.send_for(Purpose)`); never content.
- `privacy/diagnostics.rs` / `privacy/export.rs` — Report a problem and Download your data: a .zip, never uploaded.
- `privacy/reset.rs` — Delete some of your data and Reset app.

**Updates** — [updates-and-release.md](./docs/architecture/updates-and-release.md)
- `updates.rs` — background update checks and downloads, safe install.

**App shell, config, tests** — [app-shell.md](./docs/architecture/app-shell.md), [config-and-data.md](./docs/architecture/config-and-data.md), [build-and-test.md](./docs/architecture/build-and-test.md)
- `main.rs` — entry; `yap.exe mcp` / `diarize` / `eval` / `bench` / `call-dump` / `snip-dump` / `partials-dump` / `dictation-check` / `fake-claude` / `fake-gh` run before the app starts.
- `shell/bench.rs` (+ `shell/bench/`) — `yap.exe bench` ([`docs/benchmarks.md`](./docs/benchmarks.md)).
- `lib.rs` — setup and wiring: modules, plugins, every command (`generate_handler!`), shutdown.
- `shell/tray.rs` / `shell/context_menu.rs` — the tray; WebView2's menu cut to editing commands.
- `shell/awake.rs` — the PC kept awake while agents work with Remote Control on.
- `shell/procs.rs` — the kill-on-close job, so helpers never outlive Yap.
- `shell/com.rs` — COM's multithreaded apartment kept up while Yap runs.
- `shell/browsers.rs` / `shell/download.rs` / `shell/file_drop.rs` — which browser links open in; big downloads; files dragged in.
- `shell/webview_memory.rs` / `shell/theme.rs` / `shell/portable.rs` — hidden webviews' memory; the theme; portable mode.
- `shell/view_fit.rs` (+ `core/viewFit.js`) — the main window's page fitted to its window again once its size settles, and whenever the page finds itself at another size (a Snap layouts drop left it at the snapped size).
- `shell/page_watch.rs` (+ `index.html`'s head script, App.svelte's `<svelte:boundary>`) — a window is never left blank: a page that never says its view is in, or whose renderer crashed, is loaded again (3 in 5 minutes, quietly); the page's own "Yap couldn't show this window" with Reload, never on the transparent bar.
- `shell/webview_gone.rs` — WebView2's browser process exited (every window with it): Restart Yap in the tray, and Yap restarts by itself once nothing would be lost (no dictation, meeting, download, Chat or Voice Assistant turn, Claude at work, routine), then says so once; never by itself in a dev build.
- `shell/guide.rs` / `shell/help.rs` — getting started (`onboarding.json`); the shortcut sheet.
- Commands: each module's own, else its area's `commands.rs` (app-shell.md).
- `shell/window.rs` / `settings.rs` / `autostart.rs` / `logging.rs` / `commands.rs` — the main window (`show_quietly`), config applied, launch at sign-in, the log, links.
- `config.rs` — `YapConfig`, saved one at a time (`config::update`), migrations.
- `shell/saving.rs` — every JSON store's writes and reads: a failed write retried; an unreadable file never written over.
- `shell/credentials.rs` — every secret in Windows Credential Manager (session, calendars, ChatGPT, connectors): writes one at a time across Yaps (`Local\YapCredentials`), each read back.
- `shell/e2e.rs` / `shell/realtest.rs` / `shell/lab.rs` — test mode, robot mode, Yap Lab's record, live web and fixed window size; the Lab's read-only `gh` (`agents/prs/lab.rs`: `gh pr list`/`view` on Yap's repo only) ([`docs/lab.md`](./docs/lab.md)).
- `privacy/log_privacy.rs` — a test: no user content in the log at `info` and above.

## Frontend index (`desktop/src/`)

[frontend.md](./docs/architecture/frontend.md) unless noted; its [folder layout](./docs/architecture/frontend.md#the-folder-layout-2026-10-24) has every folder and the big views' parts. Paths below are under `desktop/src/lib/`.
- `desktop/src/` — `main.js`, `App.svelte` (one chunk per window), `app.css`; `lib/` by kind: `views/`, `settings/`, a folder per other window, `components/`, `stores/`, `notices/`, `core/`, `ui/`.
- Theme — `--yap-*` / `--yap-paper-*` tokens in `desktop/src/app.css`, light and dark; never hard-code a colour; mark `desktop/src/assets/yap-logo.svg` ([dark theme](./docs/architecture/frontend.md#the-dark-theme-2026-10-22)).
- `core/appearance.js` — General → Appearance in every window: theme, reading font, Motion.
- `views/ControlPanel.svelte` — the main window: sidebar rail (`core/navRail.js`, `stores/navRail.svelte.js`), Settings, title bar (`stores/chatBrowser.svelte.js`).
- `ui/toast.svelte.js` + `ui/noticePolicy.js` — toasts under the notice policy; `notices/` Rust's events as toasts (`companyFolders.js`, `saveErrors.js`…); never over a message box (`ui/toastClear.js`: a box marks itself `use:keepClear`).
- `views/home/HomeView` / `views/insights/InsightsView` / `views/UploadView` — the dictation feed, stats and audio-file upload; Import a transcript… (`components/TranscriptImportDialog.svelte`, [meetings.md](./docs/architecture/meetings.md)).
- `views/dictionary/` — the Dictionary view ([dictionary.md](./docs/architecture/dictionary.md)).
- `views/notes/` — the AI Notepad (`NotesView.svelte`, `NoteEditor`; [notes.md](./docs/architecture/notes.md)); `views/TasksView.svelte`; `components/MeetingTasks.svelte`.
- `components/richtext/` — the rich editor for Chat's documents and notes (`richEditor.js`, `richMarkdown.js`, `RichNote.svelte`); the note stays markdown exactly; maths and diagrams drawn on the page as decorations (`richVisuals.js`) ([notes.md](./docs/architecture/notes.md#notes-as-pages-you-can-format-componentsrichtext-2026-10-31)).
- `core/codeColours.js` (+ `codeColours.hljs.js`, `ui/colourCode.js`) — code colours in a Code chat's rows and in an answer's fenced code that names its language: highlight.js in a chunk of its own, loaded when first needed; its output drawn as text tokens, never HTML; `--yap-syn-*` ([yap-code.md](./docs/architecture/yap-code.md#an-opened-stretch-a-row-a-step)). `ui/codeCopy.js`: each answer code block's Copy.
- `core/markdown.js` — every rendered answer and note: markdown-it + DOMPurify; what's only drawn (footnotes, an image's link) runs in `renderMarkdown` alone, never in `markdownTokens`, which the document editor writes back exactly ([notes.md](./docs/architecture/notes.md#the-markdown-renderer)); maths, mermaid diagrams, diffs and "Show image" are marked there and drawn after by `ui/markdownVisuals.js` (KaTeX and mermaid in chunks of their own, sanitised by `core/visualSafety.js`) wherever markdown renders — the bar's cards, toasts and update notes too, `{ theme }` for a view on other colours; the editor's page its own way (`richVisuals.js`: maths, diagrams, pictures).
- `views/chat/VisualFrame.svelte` + `visualBridge.js` + `made.svelte.js` — "Made a visual": the sandboxed frame, Yap's colours, its height, `sendPrompt` only on the person's click, into its own chat ([chat-and-assistant.md](./docs/architecture/chat-and-assistant.md)).
- `views/chat/SheetTab.svelte` + `sheetView.js` — a spreadsheet beside the chat as Excel draws it (virtualised rows, sticky frozen panes, the formula bar, Open in Excel), live while a Code chat's file changes, and that file edited with Excel's keys (saved 700 ms after a change; changed on disk → Reload / Save as a copy); opened by a dropped or attached spreadsheet's chip, a Code chat's file link or Outputs row ([chat-and-assistant.md](./docs/architecture/chat-and-assistant.md#editing-a-sheet-2026-11-16)).
- `views/chat/recordings.svelte.js` — a screen recording's frames drawn as its one video: the box's tile, the thread's player, the viewer's video mode ([recording.md](./docs/architecture/recording.md)).
- `views/chat/SideQuestion.svelte` + `sideQuestion.svelte.js` + `stores/sideQuestionKey.js` — the side question's box over the thread (Ctrl+;, through the in-page hotkey fallback), its state, the key.
- `views/chat/PageCard.svelte` + `KeptPageTab.svelte` + `OutputsTab.svelte` — a kept page's card a version, its panel tab (‹ Version 2 of 3 ›), any chat's Outputs (the title bar's button, `stores/chatOutputs.svelte.js`, beside Summary; the conversation's ⋯): the one list, `outputs.js` + `OutputsList.svelte`, opened by `outputsOpen.js`, as a Code chat's summary shows it.
- `views/chat/` — Chat ([chat-and-assistant.md](./docs/architecture/chat-and-assistant.md)): `ChatView.svelte` + `chatState.svelte.js`, `ConversationList`, `ChatThread` (a plain chat's start screen: the greeting from `core/greeting.js`, the box in the middle; a long chat draws its latest 40 messages, earlier ones as you scroll up: `threadWindow.js`), `Composer` (a textarea: Enter sends, Shift+Enter a new line, Ctrl+Enter queues for later; `FileChip` + `fileChip.js` every file chip — attached, shared, a report's, the phone's — one file one chip a turn, `SharedFiles` + `sharedOpen.js` a shared file opened beside the chat; `chatFiles.js` the attached files; `MentionMenu` + `chatMentions.js` a Code chat's `@`), the model picker over `core/chatPicker.js` (shared with the phone), the panel (`DocPanel`, `PageTab`); the cards in the thread: `ChatQuestion` (on `QuestionForm`, shared with a Code chat's `AgentApprove`), `OutlineCard` + `outlineEdit.js`, `NextStepBox`, `ChatChapters` + `chapters.js` (the model's chapters and the ones pinned); a plan's comments (`AgentApprove`, `planComments.js`) and the plans sent back folded (`PlanHistory`); screenshots: [snip.md](./docs/architecture/snip.md#how-a-screenshot-looks-2026-10-31-after-the-claude-apps).
- `views/chat/` Code side — `ChatSideSwitch`, `codeChats.svelte.js`, `ServersMenu` (the page tab's Dev servers, a Code chat's), `ElementChip` + `PageAnnotate` (Select an element or annotate: `chat/pages/pick.rs`), `ModeChip`, `AgentTab` (its panel `AgentPanel` + `core/agentPanel.js`: Running at the top with live clocks, Finished today in two-line rows, earlier work folded by day; a row's click its own view `AgentTaskTab`, a turn's helpers entries of their own under its row; its rows' pixel characters, Yap's crew: `CrewAvatar`, `crew/`, `core/crew.js` `characterFor`; the chat's own Claude on its working line is **the lead**, cap and baton, never walking), `AgentTodoCard` (while a turn works only), `TurnChanges` (a turn's end as the Claude app's: "Edited N files" under the answer, no "Agent done" line: `core/agents.js` `turnChanges`, `directReport`) and `ChangesTab` (its View changes: the turn's diffs only, as the Claude app's diff viewer: `hunkRows`), `QueuedMessage` (a message sent while the chat's Claude writes waits as Queued: Cancel and edit, Send now; then ✓✓ Read: chatState's queue, `runner::queue_state`), the rows under a message, as the Claude app's (`ChatMessage`: the person's ✓✓ time · Copy · Rewind to here · Fork from here, `core/agents.js` `messageTurn`; an answer's Copy · Fork from here · Pin as chapter · Read aloud · time in every chat; `ui/actionTip.js` their tooltips, `core/whenSaid.js` the time), `AgentWork` (the words and steps of a Code chat's own work in the thread, and of an agent Chat sent out in its Agent panel row, never the thread; the Transcript view's thinking under "Thought for 4s", the time alone where Claude Code's `-p` sends no words (Opus/Sonnet 5.5: no documented way asks for them); its log from `stores/agentLogs.svelte.js`; `StepRows` a stretch opened: a row a step, an edit's to its numbered diff (the replaced part of a changed line marked: `core/intralineDiff.js`), a command's to itself and its output, a helper's own steps behind the row that sent it; `StepPictures` a step's picture at the end of its line); `stores/agents.svelte.js`; a turn in parts at the messages it read, each under its message, the plan as it stood above one: `core/agents.js` `turnParts`; its pictures paged in `ShotViewer`; the transcript view, Normal / Thinking / Verbose from the chat's ⋯: `threadView.svelte.js`; a Code chat's files and panel (`ui/fileLinks.js` paths and the person's @-mentions as links, a hover or focus ⋯ for the link's menu, never over the link (`moreSpot`), `FileTab` the file view, `ui/codeRun.js` + `RunsTab` + `codeRuns.svelte.js` ▶ Run, `SummaryTab` the summary with `OutputsList` + `outputs.js`, the one Outputs list every kind adds to (a workspace file's row opens where "Open file links in" says; a row's menu: `outputsOpen.js`), its Context and Changes drawn by `contextBreakdown.js`, Remote Control's switch `remoteControl.js` as `CodeEnvironment`'s); the + menu (`Composer` `codeMenuView`, `codeMenu.svelte.js`: Add folder, Slash commands, Plugins) and the box's "/" list (`CommandMenu`); other Code chats' words (`LinkedMessage`: a side chat's brief, a reply or a message, never the person's bubble) and a proposed side chat's card (`SideChatCard`), side chats nested in the list (`core/codeChats.js` `nestSideChats`) ([yap-code.md](./docs/architecture/yap-code.md)).
- `views/help/` + `views/MeetingSetup.svelte` — the title bar's Help and the "Set up meeting notes" checklist.
- `views/help/WhatsNew.svelte` + `core/patchNotes.js` + `whatsNew/entries/` — What's new: this version's patch notes (New / Improved / Fixed, pictures from `src/assets/whats-new/`), by itself after an update restart with what this PC hasn't seen. **Every PR people would notice adds an entry** ([frontend.md](./docs/architecture/frontend.md)).
- `views/MeetingsView.svelte` and `notepad/` — meetings and the notepad (`Notepad.svelte`, `stores/meetingAudio.svelte.js`; [meetings.md](./docs/architecture/meetings.md)); `components/BriefView.svelte` ([briefs](./docs/architecture/calendar.md#pre-meeting-briefs)); `components/SpeakerMenu` / `SpeakerCard`.
- `components/ConnectCalendarDialog.svelte` — "Connect your calendar" ([calendar.md](./docs/architecture/calendar.md)).
- `views/integrations/IntegrationsView.svelte` — local API and MCP cards ([integrations.md](./docs/architecture/integrations.md)).
- `bar/Overlay.svelte` + `bar/` — the Yap bar's page; `bar/ReadingCard.svelte` (maths read aloud drawn: `bar/readingPieces.js`); `bar/SnipTray.svelte` (the snips waiting to go to Chat: `snip/tray.rs`); a card's markdown body (`Card.markdown`) drawn in the bar's own colours ([yap-bar.md](./docs/architecture/yap-bar.md)).
- `settings/ConnectionsView.svelte`, `settings/ReportProblem.svelte`, `settings/YourData.svelte` — network receipts, Report a problem, your data ([privacy-receipts.md](./docs/architecture/privacy-receipts.md)).
- `settings/` — Settings, always mounted in the modal: `Settings.svelte` the shell, a `*Page.svelte` per page, `configSync.svelte.js` the config copy, `hotkeyFallback.svelte.js` the in-page keys; `core/providers.js`. Every part: [frontend-settings.md](./docs/architecture/frontend-settings.md#the-module-map-split-2026-10-24).
- `settings/MemorySection.svelte` + `stores/memory.svelte.js` — Settings → Assistant → Memory ([memory.md](./docs/architecture/memory.md)).
- `settings/SkillsPage.svelte` + `stores/skills.svelte.js` + `core/skills.js` + `components/SkillMenu.svelte` — Settings → Skills and the "/" menu ([skills](./docs/architecture/chat-and-assistant.md#skills-and-one-tap-prompts-2026-10-29)); `settings/RoutinesSection.svelte` + `stores/routines.svelte.js` + `core/routines.js` its Routines ([routines](./docs/architecture/chat-and-assistant.md#routines-skills-that-run-by-themselves-2026-11-15)).
- `settings/YapCodePage.svelte` + `settings/ClaudeCodeStatus.svelte` + `settings/ClaudePlugins.svelte` — Settings → Assistant → Yap Code, its Plugins ([yap-code.md](./docs/architecture/yap-code.md)).
- `settings/AccountSection.svelte` — Settings → Account ([accounts.md](./docs/architecture/accounts.md)).
- `settings/connectors/` — Settings → Connectors (preview, off by default): `ConnectorsPage`, `connectors.svelte.js` ([integrations.md](./docs/architecture/integrations.md#settings--connectors-wave-5-2026-11-08)).
- `settings/PhonePage.svelte` + `components/LinkPairPrompt.svelte` — Settings → Phone and the pairing prompt ([link.md](./docs/architecture/link.md)).
- `settings/ModelManager` / `ModelRow` (`stores/modelStore.svelte.js`, `core/speechModels.js`), `onboarding/` (`Onboarding.svelte`, `setupState.svelte.js`), `ui/` — speech models, first run, primitives.
- Window config (`tauri.conf.json`) — [app-shell.md](./docs/architecture/app-shell.md#window-config-desktopsrc-tauritauriconfjson).

## Gotchas that bite (details in the linked docs)

- When one of Yap's own WebView2 windows has focus the global hook never fires: every window with focusable UI needs the **in-page hotkey fallback** (`dictation/input_hook.rs`).
- WebView2 keeps `document.visibilityState === 'visible'` while a window is hidden: window visibility comes from Rust (`updates.rs`).
- Never swap the hidden windows' **DWM cloak** for "park off-screen, show+hide" (`shell/window.rs`).
- Never call a window's `.show()`: tao's activates it (the bar, the notepad took the focus) — `shell::window::show_quietly` (`app-shell.md`).
- Never `window.confirm/alert/prompt` in a Yap window — use `ui/ConfirmDialog.svelte` (`frontend.md`).
- The bar window is transparent: no `backdrop-filter`, no big shadows (`yap-bar.md`).
- A **signed-out Yap never contacts the account service** on its own (`auth.rs`).
- No user content in logs at `info`/`warn`/`error` — lengths, counts and ids only; the text at `debug` at most, never keys (`privacy/log_privacy.rs` checks; `app-shell.md`, Logging).
- Lock rules in `calls/meeting_detect.rs` and `calendar.rs`: never touch windows/WinRT/the network under their state locks.
- New settings that must change saved values once go in `config::migrate_once` (`config-and-data.md`).

---

## Build, run & feature flags (important)

| Feature | Effect |
|---------|--------|
| *(default)* | **STUB** — no `transcribe-rs`. `cargo check` stays fast. The app runs but returns placeholder text. |
| `engines` | Real STT: `transcribe-rs` with **whisper-vulkan** + ONNX + **ort-directml** (Whisper on any GPU via **Vulkan**, ONNX via DirectML; CPU with no GPU). **Release + nightly builds use it.** |
| `whisper` | Back-compat alias for `engines`. |
| `custom-protocol` | Required for release/standalone builds — embeds the frontend. `tauri build` sets it. |

GPU policy: **universal, no CUDA** (Whisper → Vulkan, ONNX → DirectML); building
`engines` needs the **Vulkan SDK**. Details: [build-and-test.md](./docs/architecture/build-and-test.md).

**Shared compile cache:** on the maintainer's PC every `cargo` run inside Yap's checkout
and its worktrees (dev.bat's included) goes through **sccache** (a local, git-excluded
`E:\Projects\Yap\.cargo\config.toml`'s `rustc-wrapper`, Yap only; cache `E:\Builds\sccache`,
30 GiB). Give cargo a task's own target dir as **`--target-dir`, never `CARGO_TARGET_DIR`**:
sccache keys crates on every `CARGO_*` variable, so a per-task one shares nothing
(the e2e/robot/eval builds do it themselves) — [build-and-test.md](./docs/architecture/build-and-test.md#the-shared-compile-cache-sccache-2026-11-16).

**Dev:** `scripts/dev.bat` (= `npm run tauri dev -- --features engines`, Vite on
**:51437**, hot-reloads `desktop/src/`) behind the **"Yap - Dev"** desktop shortcut; the plain
**"Yap"** shortcut is the *installed* app (nightly channel). It runs behind an animated
launcher screen (`scripts/dev-launcher.mjs`; `YAP_DEV_PLAIN=1` for the old output).
dev.bat first fast-forwards the checkout to `origin/main` (`scripts/dev-update.ps1`)
and stops AI apps' `yap.exe mcp` helpers running from its exe: merged work reaches the
maintainer's dev build by pushing to main; never fast-forward that checkout by hand
while Yap - Dev runs.

```bash
# real GPU pipeline (default in dev.bat) — requires the Vulkan SDK
npm run tauri dev -- --features engines
# stub (fast, no transcription)
npm run tauri dev
```

Accounts in debug builds: `cd cloud && npm run dev` (wrangler dev on :8787; see `cloud/README.md`).

> ⚠️ A *compiled release build* bakes the frontend into the binary — editing `desktop/src/`
> and restarting that `.exe` changes nothing. For live frontend changes use dev
> (Vite on :51437). If :51437 isn't listening, you're looking at a release build.

**CI on every push** (`.github/workflows/ci.yml`): the privacy guard's generic checks (keys, emails, phone numbers),
`npm run build` + `cargo clippy --locked --all-targets -- -D warnings` on the stub build,
then `cargo clippy --locked --release -- -D warnings` (debug-only code is dead in release:
gate it with `#[cfg(debug_assertions)]`), and the phone app's tests (`npm run test:link`, Chromium and Firefox).
⚠ Zero-warnings ratchet on the **latest stable** toolchain — keep local Rust current
(`rustup update`). `e2e.yml` runs the e2e suite on the same triggers (one build, nine
shards split by time: `desktop/e2e/shards.mjs`); a newer push cancels a branch's runs, never
main's, so every batch of merges gets a result. Dependabot opens
weekly update PRs; `pins.yml` keeps an issue open while a pinned download is behind
upstream (`npm run pins:check`); `issue-labels.yml` labels bug reports by area
(`npm run test:issue-labels`); both in build-and-test.md.

**Tests:**
- **Say in bold whether the maintainer can use the PC** whenever a big run starts or ends: **Hands off the keyboard (about N min)** for robot tests, which take the keyboard and focus; **You can use the PC** for the UI suite, builds and agent batches, adding that it may feel slower. Repeat it when it changes, and say plainly when it's all clear.
- `npm run test:app` — the end-to-end UI suite: Playwright drives a real stub debug build over CDP (~25 min for all 1,280+ with four test Yaps at once, ~90 one at a time; one spec in seconds), named screenshots in `test-results/app/screenshots/`; its windows sit behind yours. Guide: [`docs/e2e-tests.md`](./docs/e2e-tests.md).
- `npm run test:real` — real-app robot tests: a robot-mode Yap pastes into real windows (`--engines` build: real STT). ⚠ **It takes the keyboard focus for ~2 min** (local only): it starts only after 10 idle minutes (`YAP_ROBOT_FORCE=1` when the person says so) and stops on any real input. Guide: [`docs/e2e-tests.md`](./docs/e2e-tests.md) "Real-app robot tests".
- `npm run test:link` — Yap Link's phone page (`phone/web/page/`): its sound maths in Node, then the page in headless Chromium (or Edge) and Firefox when installed, against a mocked PC and a faked mic (~1–2 min, nothing on screen). Guide: [its README](./phone/web/README.md).
- `npm run privacy:scan` / `npm run test:privacy` — the privacy guard over the whole tree, and its own tests ([build-and-test.md](./docs/architecture/build-and-test.md#the-privacy-guard-scriptsprivacy-guardmjs)).
- `npm run eval` — model evaluations: real models through Yap's own Chat code, every request logged; run it before changing a prompt, a tool or the default local model. Guide: [`docs/model-evals.md`](./docs/model-evals.md).
- `npm run -s lab -- <command>` — **Yap Lab**: a test Yap you question through its own Chat (typed or spoken) on the real web, reading back each turn's tools, cards and answer as JSON, with screenshots of each turn in light and dark (`sheet`: one contact sheet to look at), and `report <prompt>` has it test a tool family and write up what fails; `run <script>` replays a feature script's steps and checks (`scripts/lab/scripts/`). Real runs use the person's Claude plan: **ask first**; `npm run test:lab` is offline (`--fake`). Guide: [`docs/lab.md`](./docs/lab.md).
- `yap.exe dictation-check run <dir> --cleanup` (an engines debug build, e.g. `E:\Builds\t-real`) — the maintainer's own dictations against a baseline, before pushing any change to speech-to-text or cleanup. The set is private (`../yap-private/dictation-tests/`); never copy it here ([build-and-test.md](./docs/architecture/build-and-test.md#your-own-dictations-as-a-test-set-yapexe-dictation-check)).

### The dev → nightly → stable workflow (agreed 2026-10-05)
**Dev first, nightly for batches.** Every change goes through these steps in order:
1. **Claude builds it and tests it.** `npm run build` + `cargo clippy --all-targets
   --locked -- -D warnings` + `cargo test`, then **the e2e specs the change touches**
   (`npx playwright test -c desktop/e2e <spec>` after `npm run test:app:build`; add or
   extend a spec for anything new); the full suite only for a batch or before a nightly.
   For **pasting, inserting text, the clipboard, terminals/chat apps, the mic path or
   STT**, also the robot tests (`npm run test:real`, + `npm run test:real:build --
   --engines` for real STT), so Claude checks it itself instead of handing over a
   checklist (they take the keyboard focus ~1.5 min). For **speech-to-text or cleanup**, also the maintainer's own dictations
   (`yap.exe dictation-check collect`, then `run … --cleanup`: nothing flagged or worse
   than the baseline). Push to main: CI, the E2E workflow and the pre-push privacy
   guard re-check every push.
2. **The maintainer tries it in the dev build** ("Yap - Dev" = `scripts\dev.bat`, the
   real GPU pipeline from this checkout). Anything visual or about how it feels is
   checked HERE: Vite hot-reloads `desktop/src/` in seconds; Rust edits need a restart
   (a minute or two). Something off → Claude fixes it → it shows straight away. Never burn a 15-min nightly on something dev shows in seconds.
   Hand it over with exact steps (the private `docs/maintainer.md` says how).
3. **Nightly, once a batch feels right.** Claude dispatches it (or the 05:00 UTC cron
   picks up main) and the maintainer uses it day to day. Nightlies catch what only the
   installed release build shows: the updater, the installer, Windows notifications
   under Yap's own name (dev builds borrow PowerShell's), `com.contextmirror.yap://`
   deep links, start on login — those go straight to a nightly check; everything else goes
   through dev first.
4. **Stable** — tag `v*` deliberately for curated milestones, when the maintainer is happy.

The dev build skips the single-instance lock and shares `%APPDATA%\yap` with the
installed app: quit the installed Yap before starting Yap - Dev, or one hotkey press
starts two dictations.

### Releases
Two auto-update channels, both CI-built: **stable** (tag `v*` → `release.yml` → a
draft GitHub Release; polish its notes by hand) and **nightly** (`nightly.yml`, daily
05:00 UTC cron or dispatch → one rolling `nightly` pre-release,
`<base>-nightly.<run>`, `Yap-nightly-setup.exe`). Both sign updater artifacts with
the same minisign key (`TAURI_SIGNING_PRIVATE_KEY`); Authenticode is still pending.
Installer, channels and notes: [updates-and-release.md](./docs/architecture/updates-and-release.md).

#### How to run / cut a nightly (it's all CI — no local build needed)
- **Trigger a nightly now:** `gh workflow run nightly.yml --repo nayballs/Yap`
  (otherwise it fires on the 05:00-UTC cron). Then find the run:
  `gh run list --workflow=nightly.yml --repo nayballs/Yap --limit 1`
- **Watch it to completion:** `gh run watch <run-id> --repo nayballs/Yap --exit-status`
  (build ≈ 15 min — installs the Vulkan SDK, compiles whisper.cpp + Vulkan).
- **Verify it published:**
  `curl -sL https://github.com/nayballs/Yap/releases/download/nightly/latest.json`
  → the `version` field should be the new `0.1.0-nightly.<N>`.
- **Get it on this machine:** a running installed nightly notices it by itself within
  ~4 h (tray "Restart to update to …", the toast or a Windows notification) — or
  **Settings → About → Check for updates** / the tray's "Check for updates…" right away
  (an installed nightly auto-follows the nightly channel — no reinstall). First-time
  install: grab `Yap-nightly-setup.exe` from https://github.com/nayballs/Yap/releases/tag/nightly.
- **If a nightly build fails:** `gh run view <run-id> --repo nayballs/Yap --log-failed`.

---

## Config & data

Everything lives in `%APPDATA%/yap/` (portable: `<exe>/Data/`); what each holds:
[config-and-data.md](./docs/architecture/config-and-data.md). `config.json`,
`models/` (`diarization/`, `tts/`, `search/`), `llm/` (`vision/`, `engine/`, `engine.json`),
`history.json`, `notes.json`, `tasks.json`, `note-versions/`, `note_pins.json`, `skills.json`,
`meeting_folders.json`, `routines.json`, `chats.json` (+ `chat_branches.json`), `calendar.json`, `chatgpt.json`, `updates.json`,
`model_catalog.json`, `groq_usage.json`, `ai_usage.json`, `dictation_stats.json`,
`dictionary_usage.json`, `hints.json`, `onboarding.json`, `mic_tips.json`,
`word_suggestions.json`, `snippet_suggestions.json`, `language_nudges.json`, `notices.json`,
`memory.json`, `writing_samples.json`, `chat_styles.json`, `projects.json` (+ `projects/`), `chat-images/` (+ `thumbs/`), `code-shots/`, `chat-files/`, `chat_attachments.json`, `connections.json`,
`quieted_apps.json`, `stt_speed.json`, `recent-audio/`, `meeting-audio/` (+ `cuts.json`), `chat-videos/`,
`search-index/`, `link_devices.json`, `link/`, `claude_sessions.json`, `claude/`,
`agents.json`, `agents/`, `workspaces.json`, `code_menu.json`, `code_links.json`, `code_worktrees.json`, `pr_watch.json`, `page_folders.json`, `remote_control.json`, `connectors.json`,
`connector_tools.json`, `connector_chats.json`, `connectors/`, `icons/`, `logs/`.

Every JSON store writes atomically and quarantines a corrupt file instead of crashing —
config.json too: set aside, never saved over, the person told; its saves one at a time
(`config::update`). A write that fails is kept in memory, retried with the next save and
said once, with Try again; a store file Yap couldn't read is never written over, read
again and merged (`shell/saving.rs`). Secrets never go in files: the account session,
calendar, ChatGPT and connector tokens live in Windows Credential Manager. The local
API's discovery file is `~/.yap/cli-bridge.json`.

Notable defaults: F9 in toggle mode, **Parakeet TDT 0.6B v3** on the device measured fastest here, AI cleanup off,
smart spacing / terminal mode / no full stop in chats on, the Yap bar on, Win+Alt+S snips to Chat (screenshots kept 30 days), call
detection on (it only asks), a 2-hour meeting limit, Win+Alt+M, meeting audio kept 14 days,
web search, spoken replies and search by meaning (its model downloads on demand) off, Yap Code off, other apps turned down while Yap speaks on. Every setting, file and default: [config-and-data.md](./docs/architecture/config-and-data.md).

---

## Current status

- **Dictation is complete and real**: local transcription (Whisper/Vulkan + ONNX/DirectML, or the processor where that's faster), push-to-talk, AI cleanup (cloud or on-device Qwen; a style per kind of app, offered in first setup) with "Use what I said", Commands (a reply drafted from the email or chat in front), saved transforms on one key (Polish, Translate…), My languages (several languages, a language or translation per shortcut, the "You spoke French" nudge), smart pasting into terminals and chat apps, dictionary learning, Undo, a day of audio to run a dictation again.
- **Meetings**: recorder (You/Them), its audio kept on disk (crash recovery, Transcribe again, ▶ a line), rolling digests + action plan, the notepad, call detection, guard rails, the calendar, beta speaker separation, transcripts imported from Teams, Zoom, Meet, Otter and Granola.
- **AI**: Chat with note tools, Ask across meetings (search by meaning on this PC, citing the moment), the Voice Assistant, spoken replies (Kokoro, or ElevenLabs on your key), Read aloud anywhere (karaoke card on the bar), web search, opening apps, memory (learned from chats, kept on this PC, names fed to dictation), Snip to Chat (any screen into Chat, HDR right, the overlay up ~50–60 ms after Win+Alt+S; read by the on-device 4B with its optional projector).
- **Chat and Code** (2026-11-07): with Yap Code on, Chat has two sides: **Chat**, plain conversations, and **Code**, Code chats each attached to a workspace (a folder on this PC), where a request sends an **agent**: the person's own Claude Code working headless there, followed in its Agent tab, reported back, taken back by asking Claude or Rewind (Claude Code's own checkpoints). Both pay with the person's Claude plan or an API key (what differs, and when a chat moves sides: [yap-code.md](./docs/architecture/yap-code.md#chat-and-code)). Tested on Yap's stand-in for Claude Code and the maintainer's first real runs; much not tried yet. Markdown files also open in a Yap window.
- **Around it**: MCP server + local API, Yap Link (home preview: ask Yap's AI from a paired phone on the home Wi-Fi, the answer spoken there), optional accounts (live at `auth.contextmirror.com`), installer + auto-updater on stable and nightly, network receipts (every connection, by purpose) and Report a problem (a file you check, never uploaded).
- Much is unit-, e2e- and robot-tested but not yet tried in real use (a real call, real AI apps, answers heard on speakers…).
- **Not yet done**: search by meaning outside Ask across meetings, the call app's speaker names checked in a real call, one-click Outlook, a streaming STT model, Authenticode signing, non-Windows.

What was tested how, and every gap: [status.md](./docs/architecture/status.md).

---

## Positioning

Local-first dictation and meeting notes for Windows: speech, cleanup, meetings and the
assistant run on the user's own PC, free and open source, with the core never paywalled.
Competitor research and where Yap stands live in the **private** repo
(`../yap-private/docs/market-gap-analysis-2026-10.md`, then `ROADMAP.md`), never here.

---

## Keeping these docs current

When a feature lands, update the module's file in
[`docs/architecture/`](./docs/architecture/README.md) — it should always reflect what's
actually in the code — and its one-line entry in the index above (a new module gets a
new line: its path, what it is, and at most the one or two facts to know before
touching it). Keep CLAUDE.md short: detail goes in the architecture docs, not here.
