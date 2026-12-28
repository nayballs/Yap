# CLAUDE.md — how Yap works

Yap is a **local voice-dictation app** for Windows: press a global hotkey, speak, press
again — Yap transcribes **on this PC's GPU**, optionally runs an **AI cleanup pass**, and
types the text into the focused window. Around it: meeting notes, Chat (and **Yap Code**:
the person's own Claude Code working in a folder), **Commands** (say Yap's name in a
dictation: the AI writes and types for you), the **Voice Assistant** (ask out loud from any
app, hear the answer), and the **Yap bar**, a small pill above the taskbar showing what
Yap is doing.

This file is the short version: the rules, how to build, test and ship, and a one-line
index of every module. **The detail lives in
[`docs/architecture/`](./docs/architecture/README.md)**, one file per area: read the one
for the area you're changing before you change it.

> **Mission:** the best of superwhisper, OpenWhispr, Wispr Flow, Handy, Aqua and
> FluidVoice in one Windows-first, local-first app, porting proven patterns **from
> source**, not screenshots: OpenWhispr and Handy are cloned at `../references/` — read
> their implementation first. Settings / Language Models / Prompt Studio track OpenWhispr's
> UX and wording over Yap's backend contract (immutable guardrails + editable body).
> [Background](./docs/architecture/README.md#background-notes-from-claudemd).
>
> **Private docs** live in `nayballs/yap-private`, cloned beside this repo as
> **`../yap-private`**: the roadmap (`ROADMAP.md`), competitor research, feature
> checklists, test plans and the maintainer's working notes (`docs/maintainer.md`: what
> you may do without asking, how to hand over a change). `ROADMAP.md` or a competitor
> `docs/` file named anywhere means that repo. New research and plans go there (or in
> `../references/`), never here: this repo's `docs/` is only how Yap works.
>
> **Privacy in the repo.** It's public: fixtures, tests, evals and comments use fictional
> people and details (example.com, 07700 900xxx), never real names, emails, places or
> details of the maintainer or of users. The pre-push guard enforces it
> (`scripts/privacy-guard.mjs`; `npm run hooks:install` once per clone).

---

## Where things are

- `desktop/` — the desktop app (Tauri): `src/` its windows (Svelte), `src-tauri/` its core (Rust), `e2e/` UI tests, `e2e-real/` robot tests. Windows today; Windows-only code stays behind `cfg(windows)` with a fallback that builds elsewhere ([Platforms](./docs/architecture/app-shell.md#platforms-windows-today-macos-and-linux-later)).
- `phone/` — the phone app ([README](./phone/README.md)): `web/` today, served by the PC (`desktop/src-tauri/src/link/`).
- `cloud/` accounts service · `site/` website · `evals/` model evaluations · `docs/` how Yap works · `scripts/` dev, build, release, guards.
- An npm workspace: `npm ci` at the root installs it all; the root's scripts run the desktop app's. Paths in these docs are from the repo root.

## Stack

Versions and details: [app-shell.md](./docs/architecture/app-shell.md#stack).

- **Shell:** Tauri 2 — Rust + Svelte 5 / Vite 6; TipTap 3 for rich text. **Windows:** `settings` (the main window), `onboarding`, `notepad`, `quick-note`, `overlay` (the Yap bar), `doc-<hash>` (a Markdown file's).
- **Audio / STT:** `cpal`, `rodio`; vendored `transcribe-rs` — whisper.cpp on Vulkan, ONNX on DirectML (no CUDA); `whatlang`.
- **AI:** any OpenAI-compatible endpoint, Anthropic, the ChatGPT plan, the on-device llama.cpp `llama-server`. **Claude Code** is the person's own install, unmodified, as a child process (`claude -p`, stream-json) on their own sign-in; never "Claude Code" in a feature's name.
- **Voices:** Kokoro-82M (ONNX on `ort`), Windows', ElevenLabs, OpenAI, Gemini, Groq. **Speakers (beta):** Nemotron-3-Diarization on NeMo-Speech.cpp.
- **Pasting:** Win32 clipboard + `SendInput`; UI Automation reads the field.
- **Around it:** `tauri-plugin-updater` + a custom NSIS installer; single-instance held on 2.4.x; Better Auth on a Cloudflare Worker + D1; Google / iCal calendars (`rrule`, `chrono-tz`); `rmcp` for Yap's MCP server and connectors; `webview2-com` for the context menu.

## Runtime flow

```
global hotkey ─▶ input_hook ─▶ "dictation-key-pressed" / "-released" ─▶ pipeline.on_key
  start: cpal mic → 16 kHz mono f32 buffer; "yap-amp" drives the waveform, "yap-state" the bar + tray
  stop:  STT (warm engine, blocking task) → AI cleanup (if on) → dictionary → paste → "yap-transcript"
```

The full order after transcription: cleanup → a transform on every dictation → dictionary
→ "press enter" → snippets → fit to the app and the text around the cursor → paste →
submit key or the correction watch. Cleanup is best-effort: any error or timeout falls
back to the raw transcript, so dictation never blocks
([dictation.md](./docs/architecture/dictation.md#the-pipeline-order)).

---

## Module index (`desktop/src-tauri/src/`)

One folder per area (`<area>.rs` lists its modules); a big module's parts are its children
(`dictation/pipeline/`…); a module never repeats its folder's name ([the tree](./docs/architecture/app-shell.md#modules)).
One line per module: what it is, and at most the one or two facts to know before touching it.

**Dictation** — [dictation.md](./docs/architecture/dictation.md)
- `dictation/pipeline.rs` (+ `pipeline/`) — record, transcribe, deliver, Undo; the `Busy` guard is let go however a task ends; the warm engine is lent (`EngineCell`), never loaded twice.
- `dictation/gesture.rs` — push-to-talk's state machine: hold, double-tap hands-free, tap, triple-tap.
- `dictation/input_hook.rs` (+ `input_hook/held.rs`) — low-level keyboard and mouse hooks: every binding, clashes, the keys held.
- `dictation/side_buttons.rs` / `coaching.rs` / `tips.rs` — mouse side buttons; coaching hints and feature tips (`hints.json`).
- `dictation/transforms.rs` / `ask_or_edit.rs` — saved one-key rewrites; the rewrite shortcut on a selection.
- `dictation/command_screen.rs` — a Command drafting from the window in front (a cloud model sees it only once allowed).
- `dictation/languages.rs` (+ `languages/`) — My languages, language shortcuts, the "You spoke French" nudge.
- `dictation/partials.rs` / `agent_detect.rs` — live partials; Commands by name.
- `dictation/mic.rs` / `mics.rs` (+ `mics/`) — the dictation mic, on its own thread; the mics' order and Windows' list watched.
- `dictation/mic_watch.rs` / `mic_quiz.rs` / `mic_privacy.rs` / `mic_tips.rs` / `lid.rs` — a dead mic, the mic quiz, privacy switches, mic tips, the laptop's lid.
- `dictation/stt.rs` / `stt_speed.rs` — `SttEngine`: model registry, download + verify; the device measured fastest on this PC.
- `dictation/slow.rs` / `cap.rs` / `meter.rs` — "Taking longer than usual…"; the 15-minute limit; the waveform's level.
- `dictation/recent_audio.rs` / `media.rs` — a day of audio to run a dictation again; Upload's decoding.
- `dictation/sound.rs` (+ `sound/packs.rs`) — Yap's sounds, made from numbers.
- `dictation/mute.rs` / `media_pause.rs` / `other_apps.rs` — other apps quieted or paused while dictating, restored exactly (one ledger).
- `dictation/history.rs` / `stats.rs` / `milestones.rs` — history; stats that outlast it (numbers only); milestones.
- `dictation/check.rs` — `yap.exe dictation-check`: your own dictations against a baseline.

**Pasting** — [pasting.md](./docs/architecture/pasting.md)
- `pasting/text_injector.rs` — verified clipboard paste, every `SendInput` checked; left on the clipboard when it can't land.
- `pasting/read_check.rs` / `rich.rs` / `as_said.rs` — did the app read it (the clipboard put back); rich snippets; "Use what I said".
- `pasting/last.rs` / `send_key.rs` / `elevated.rs` / `modifiers.rs` — Paste last; the Send shortcut (never Enter); admin apps; stuck modifiers let go.
- `pasting/slices.rs` — long pastes in slices, under CLIs' and terminals' limits.
- `pasting/stacked.rs` / `mentions.rs` / `file_tags.rs` / `compose.rs` — stacked messages, "at Sam", files said aloud, a dictation in steps.
- `pasting/selection.rs` / `smart_insert.rs` / `app_kind.rs` — UI Automation reads; fitting to the text around the cursor; the kind of app.

**Dictionary** — [dictionary.md](./docs/architecture/dictionary.md)
- `dictionary/fuzzy.rs` — near-miss correction (never everyday words), the prompt-echo guard.
- `dictionary/usage.rs` / `variants.rs` / `files.rs` — usage counts; several ways one word is heard; Import / Export.
- `dictionary/learn.rs` / `snippet_offer.rs` / `spoken_names.rs` — words and snippets offered; how odd names sound.
- `dictionary/screen_terms.rs` (+ `screen_terms/`) — terms read off the window in front, for that dictation only.

**AI models** — [ai-models.md](./docs/architecture/ai-models.md)
- `ai/about_you.rs` — About you: the block every prompt ends with.
- `ai/llm.rs` (+ `llm/anthropic.rs`, `llm/responses.rs`) — the OpenAI-compatible client, immutable base prompts; Anthropic's and the ChatGPT plan's APIs.
- `ai/chatgpt.rs` — Sign in with ChatGPT (tokens in Credential Manager).
- `ai/claude_code.rs` (+ `claude_code/`) — the person's Claude Code as a child process, kept up to date daily (`updater.rs`); `yap.exe fake-claude` is the tests' stand-in.
- `ai/claude_plan.rs` (+ `claude_plan/`) — your Claude plan in every scope; signed out → Sign in again, watched until back; its newest models asked of Claude Code offline (`newest.rs`).
- `ai/cleanup_styles.rs` / `cleanup_strength.rs` / `cleanup_format.rs` / `cleanup_context.rs` — cleanup's tone per kind of app (an answer that lost the dictation is thrown out), strength, lists, the text before the cursor.
- `ai/writing_samples.rs` — your own writing for rewrites, never cleanup.
- `ai/local_llm.rs` (+ `local_llm/`) — the on-device sidecar on llama.cpp's own builds, self-updating; a key per launch, never on the command line.
- `ai/gguf.rs` / `gpu.rs` / `hardware.rs` — GGUF memory estimates, graphics cards, picks by hardware.
- `ai/ai_model.rs` / `effort.rs` / `model_catalog.rs` — which model a scope's call goes to; effort and Fast mode; providers' model lists.
- `ai/usage.rs` (+ `usage/`) — every AI call's tokens, counted in one place (`llm::post_chat_request`).
- `ai/eval.rs` (+ `eval/`) — `yap.exe eval`: model evaluations through the real Chat code.

**Chat and the Voice Assistant** — [chat-and-assistant.md](./docs/architecture/chat-and-assistant.md)
- `chat/chats.rs` (+ `chats/branches.rs`) — conversations (`chats.json`) and the checks on every answer; Edit's versions (`chat_branches.json`).
- `chat/turn.rs` (+ `turn/`) / `commands.rs` / `activity.rs` / `stream.rs` — one turn's steps, in order; the view's commands; what Chat is doing; streamed answers, ■ Stop.
- `chat/budget.rs` / `compact.rs` — long chats sized to the model's real context.
- `chat/tools.rs` (+ `tools/`) / `note_text.rs` — the tool loop; after outside content (web, screen, a connector) apps, the clipboard and memory stay locked.
- `chat/tools/agents.rs` / `tools/connectors.rs` — Yap Code's tools (never after web content); connectors' tools, every call through `consent::decide`.
- `chat/assistant.rs` (+ `assistant/`) — the Voice Assistant, off during meetings; every card that asks first, said and answered out loud.
- `chat/call.rs` (+ `call/`) — Calls in Chat's box: hands-free turns (Silero + Smart Turn), echo cancellation (`sonora`, every sound through `echo::Tap`), talk over to interrupt; a Code chat's call talks through Haiku, approvals on screen.
- `chat/mode.rs` — Ask or Bypass permissions for plain chats; in Bypass nothing asks, and one question a turn only when stuck.
- `chat/pages.rs` (+ `pages/`) — the browser beside the chat: its own WebView2, no Yap IPC, public http(s) only (a Code chat's own files and running dev server excepted); `dev.rs` and `preview.rs` are a Claude Code session's only.
- `chat/see_screen.rs` / `think.rs` — `look_at_screen` (never in a meeting); Think it through, on the on-device model.
- `chat/documents.rs` (+ `documents/`) — documents beside the chat; the person's edits win (`merge3`).
- `chat/pictures.rs` / `shares.rs` — pictures found and shown; `share_files`.
- `chat/attachments.rs` (+ `attachments/`) — attached files read on this PC (text, PDF with OCR, Word, PowerPoint, sheets), kept in `chat-files/`.
- `chat/sheets.rs` (+ `sheets/`) — spreadsheets read (IronCalc, calamine, CSV) and a Code chat's edited: saved only while unchanged on disk, by patching just the cells changed (never IronCalc's writer).
- `chat/projects.rs` (+ `projects/`) — Projects: chats sharing instructions and files, searched in parts when too big, cited as numbered sources.
- `chat/research.rs` (+ `research/`) — Research: a plan to approve, helpers searching at once, a report citing only pages read; uncapped but for 45 minutes.
- `chat/skills.rs` / `routines.rs` (+ `routines/`) — Skills (`/name`); Routines that run by themselves (`routines.json`; never over a dictation or a meeting).
- `chat/styles.rs` / `incognito.rs` / `side.rs` — answer styles; incognito chats (in memory only); side questions (Ctrl+;, never saved unless kept).
- `chat/cards.rs` (+ `cards/`) — the model's cards in the thread: `ask_user`, the next-step box, chapters, a document's outline.
- `chat/made.rs` (+ `made/`) — `show_visual` in a sandboxed `yapmade` frame (no Yap IPC); `made/pages.rs` the pages Yap keeps, versioned.
- `chat/note_chats.rs` / `auto_archive.rs` / `export.rs` — a meeting's Ask thread; Auto-archive (off by default); Export a chat to Markdown.

**Computer use** — [computer-use.md](./docs/architecture/computer-use.md)
- `computer.rs` — Chat's model sees and drives the apps the person allows, one executor for the tool loop and Claude Code (`yap-computer`); Claude only, never in a meeting, a call or a dictation.
- `computer/access.rs` / `grants.rs` — the access card; apps allowed per chat by tier (browsers read only, terminals and IDEs clicks only); never Yap or a password manager.
- `computer/windows.rs` / `shot.rs` / `frame.rs` / `sim.rs` — whose window is whose; one display captured, every other window masked; pixel maths; the tests' stand-in desktop.
- `computer/act.rs` / `checks.rs` / `input.rs` / `uia.rs` — the input tools and the checks before each (tier, system combos, links, passwords, a Send asked first).
- `computer/batch.rs` / `open.rs` / `clipboard.rs` — `computer_batch`, `open_application`, the clipboard.
- `computer/teach.rs` / `record.rs` / `elements.rs` — teach mode's tooltips; recording an app while Claude acts; UI Automation elements by ref.
- `computer/watch.rs` / `indicator.rs` — one chat drives at a time; Esc or the person's own input stops it; the border round the display.

**Snip to Chat** — [snip.md](./docs/architecture/snip.md)
- `snip.rs` — drag a box over any screen into Chat (Shift: the bar's tray; Ctrl copies, Ctrl+S saves); never sent by itself; the `yapsnip` scheme.
- `snip/tray.rs` / `waiting.rs` — snips waiting on the bar; screenshots waiting in Chat's box (kept in Rust).
- `snip/capture.rs` / `hdr.rs` / `overlay.rs` / `geom.rs` / `pick.rs` / `copy_save.rs` — every monitor at once, HDR → sRGB; the native overlay.
- `snip/attach.rs` / `ocr.rs` / `thumbs.rs` / `images.rs` / `turn.rs` / `vision.rs` / `dump.rs` — pasted pictures, OCR, thumbnails, `chat-images/`, which models read images.

**Recording the screen** — [recording.md](./docs/architecture/recording.md)
- `recording.rs` — Win+Alt+V: a screen, window or area recorded into Chat's box; its frames as screenshots, its video in `chat-videos/`.
- `recording/clicks.rs` / `frames.rs` — the clicks (the person's and Claude's) and which frames to keep; `yap.exe record-replay`.
- `recording/voice.rs` — what you say while recording, transcribed on the frames' clock.
- `recording/capture.rs` / `encode.rs` — WGC and a shader (HDR right); Windows' own H.264 + AAC (no ffmpeg).

**Memory, search, web** — [memory.md](./docs/architecture/memory.md), [search.md](./docs/architecture/search.md), [web-and-apps.md](./docs/architecture/web-and-apps.md)
- `memory.rs` (+ `memory/`) — what Yap remembers about you (`memory.json`).
- `search.rs` (+ `search/`) — search by meaning on this PC; never in a dictation's way.
- `web.rs` (+ `web/`) / `apps.rs` (+ `apps/`) — web search (never a search engine scraped); opening Start-menu apps.

**Spoken replies** — [spoken-replies.md](./docs/architecture/spoken-replies.md)
- `voice/tts.rs` (+ `tts/`) — the voices, the speaker queue, word timing; maths said in words.
- `voice/duck.rs` / `read_aloud.rs` — other apps turned down while Yap speaks; Read aloud anywhere.

**Notes** — [notes.md](./docs/architecture/notes.md)
- `notes.rs` — the notes store (`notes.json`); nothing new only in fields an older Yap's save would drop.
- `notes/edits.rs` / `transcript_edits.rs` — fixing lines and the summary; a summary run never writes over the person's words.
- `notes/tasks.rs` / `task_store.rs` / `pins.rs` / `retention.rs` — checkboxes and tasks (`tasks.json`); pinned notes; deleting old transcripts.
- `notes/versions.rs` / `transform.rs` — each note's version history; transforms on a note.
- `notes/quick_note.rs` / `md_file.rs` — the quick note window; Markdown files in a `doc-<hash>` window, saved only while unchanged on disk.

**Meetings** — [meetings.md](./docs/architecture/meetings.md) (guide: [`docs/meetings.md`](./docs/meetings.md))
- `meetings/recorder.rs` — mic + loopback, chunking, echo, one clock; one recorder per start.
- `meetings/audio.rs` (+ `audio/`) / `disk_watch.rs` — the meeting's audio as FLAC; the drive's room.
- `meetings/summary.rs` (+ `summary/`) / `end.rs` / `refine.rs` — rolling digests and the action plan; a recording's end; the refined transcript.
- `meetings/assist.rs` / `notepad.rs` / `coach_marks.rs` / `sleep.rs` — the notepad and its AI; coach marks; the PC asleep mid-meeting.
- `meetings/import.rs` (+ `import/`) — Import a transcript… from other apps.

**Speakers** — [speakers.md](./docs/architecture/speakers.md)
- `speakers/diarize.rs` (+ `diarize/`) — the beta speaker engine in a `yap.exe diarize` child.
- `speakers.rs` / `labels.rs` / `naming.rs` — the speaker map, names on lines, who each voice is.
- `speakers/voiceprint.rs` / `voices.rs` — voiceprints, never kept.
- `speakers/rerun.rs` / `flags.rs` / `clip.rs` / `call_ui.rs` — Find speakers, Merge / Split, a voice's ▶, the call app's view.

**Calls and the calendar** — [call-detection-and-guards.md](./docs/architecture/call-detection-and-guards.md), [calendar.md](./docs/architecture/calendar.md) (guide: [`docs/calendar.md`](./docs/calendar.md))
- `calls/meeting_detect.rs` (+ `meeting_detect/`) — notices calls and asks.
- `calls/audio.rs` / `app_icons.rs` / `meeting_guard.rs` / `capture.rs` — the call's mic and mute; icons; length limit and check-ins; meeting windows hidden from capture.
- `calendar.rs` (+ `calendar/`) — Google / iCal sync, reminders, pre-meeting briefs, folder rules.

**Yap bar and notices** — [yap-bar.md](./docs/architecture/yap-bar.md), [notices.md](./docs/architecture/notices.md)
- `bar.rs` (+ `bar/overlay.rs`) — click-through, never focused, one card at a time; sized by `overlay::size_on`, never placed at what Windows reports.
- `bar/pointer.rs` / `menu.rs` — first-use pointers; the ^ menu.
- `notices/policy.rs` — the notice policy, in one place.
- `notices/alert.rs` / `kinds.rs` / `win_toast.rs` — notices to act on; kinds with a daily cap; Windows notifications.

**Integrations** — [integrations.md](./docs/architecture/integrations.md)
- `integrations/bridge.rs` — the token-authenticated local API (`~/.yap/cli-bridge.json`).
- `integrations/mcp.rs` / `mcp_clients.rs` — `yap.exe mcp` (meetings and notes; Code chats while allowed); "Add to Claude / ChatGPT / …".
- `integrations/claude_live.rs` (+ `claude_live/`) — the loopback endpoint Claude Code runs talk back to, a key per run.
- `integrations/connectors.rs` (+ `connectors/`) — Connectors (preview; off: nothing read, started or sent).

**Yap Code** — [yap-code.md](./docs/architecture/yap-code.md)
- `agents.rs` (+ `agents/`) — Yap Code (off by default): the person's Claude Code in a workspace, at the chat's Mode, sized by `agents/sizing.rs` (the person's words win); its name one constant (`agents::FEATURE`).
- `agents/direct.rs` — a Code chat that works directly: what's typed goes to its Claude Code session as it is, its words the answer; the chat itself, never an agent.
- `agents/rewind.rs` — Rewind and Fork from here through Claude Code's own fork and checkpoints; not while Claude works.
- `agents/slash.rs` / `away.rs` — `/clear` and `/compact`; a long chat compacted while the person is away.
- `agents/carry_on.rs` — a Code chat stopped at the plan's limit carried on once it resets (`carry_on_at`, kept over a restart); anything sent first clears it.
- `agents/harness.rs` (+ `harness/`) — Yap's own harness (preview): a Code chat on the ChatGPT plan worked by Yap's own tool loop; reads, edits (snapshots for Rewind), commands by the Mode's rules, Yap's own tools in-process, read-only helpers, compaction; never another vendor's CLI.
- `agents/servers.rs` — dev servers from `.claude/launch.json`, never outliving Yap.
- `agents/files.rs` / `editors.rs` / `mention.rs` — paths as links (workspace files only, after `canonicalize`); where links open; `@` mentions.
- `agents/usage.rs` / `context.rs` / `words.rs` — a turn's tokens and cost; Context broken down (never written into the session); a turn's words kept whole.
- `agents/changes.rs` / `output.rs` / `pictures.rs` / `shots.rs` — files a command changed; a command's output; a step's pictures; screenshots as files.
- `agents/prs.rs` (+ `prs/`) — pull requests and checks from the person's own `gh`; `prs/watch.rs` Auto-fix (never merges).
- `agents/run_block.rs` — ▶ Run on a one-line shell block, run by Yap, asked first but in Bypass.
- `agents/menu.rs` / `plugins.rs` — the + menu: slash commands, MCP servers, plugins, added folders (`code_menu.json`).
- `agents/linked.rs` / `worktrees.rs` — Code chats working together (never above the sender's Mode), a side chat on Claude or ChatGPT whatever Chat's model; a side chat's own git worktree.
- `agents/threads.rs` — a Code chat's side chats as its threads (the Threads panel, never the list): states derived, only Resolved kept; the workspace chat coordinates (its own turns read only).
- `agents/workspace_memory.rs` — a workspace's memory for its chats and threads (`read_memory`, `save_memory`), kept in `code-memory/`, never in the workspace.
- `agents/project_files.rs` — the Context tab: the workspace's `CLAUDE.md` (saved only while unchanged on disk), its top-level files, its drive's room.

**Yap Link (the phone)** — [link.md](./docs/architecture/link.md)
- `link.rs` (+ `link/`) — Yap's AI from a paired phone on the home Wi-Fi (off by default; never on a Public network); the phone follows the PC's open chat.
- `link/code.rs` / `lanes.rs` — Remote Control: Yap Code from a phone, every message through the gates.

**Accounts, privacy, updates** — [accounts.md](./docs/architecture/accounts.md), [privacy-receipts.md](./docs/architecture/privacy-receipts.md), [updates-and-release.md](./docs/architecture/updates-and-release.md)
- `auth.rs` — optional accounts: sign-in, the session.
- `privacy/net.rs` — every request through one place (`send_for(Purpose)`); never content.
- `privacy/diagnostics.rs` / `export.rs` / `reset.rs` — Report a problem and Download your data (a .zip, never uploaded); Reset.
- `updates.rs` — background update checks and downloads, safe install; the installer never stops at a running Yap (renamed aside, `nsis/installer.nsi`).

**App shell, config, tests** — [app-shell.md](./docs/architecture/app-shell.md), [config-and-data.md](./docs/architecture/config-and-data.md), [build-and-test.md](./docs/architecture/build-and-test.md)
- `main.rs` — entry; the `yap.exe` subcommands (`mcp`, `diarize`, `eval`, `bench`, `dictation-check`, `fake-claude`, `fake-gh`…) run before the app starts.
- `lib.rs` — setup, plugins, every command (`generate_handler!`), shutdown. Commands live in each module, else its area's `commands.rs`.
- `config.rs` — `YapConfig`, saved one at a time (`config::update`), migrations.
- `shell/saving.rs` — every JSON store's writes: a failed write retried; an unreadable file never written over.
- `shell/credentials.rs` — every secret in Windows Credential Manager, written one at a time and read back.
- `shell/window.rs` / `settings.rs` / `autostart.rs` / `logging.rs` / `commands.rs` — the main window (`show_quietly`), config applied, launch at sign-in, the log, links.
- `shell/tray.rs` / `context_menu.rs` / `guide.rs` / `help.rs` — the tray; WebView2's menu cut down; getting started; the shortcut sheet.
- `shell/procs.rs` / `com.rs` / `awake.rs` — helpers never outlive Yap; COM kept up; the PC kept awake for Remote Control.
- `shell/child_env.rs` — what every program Yap starts inherits: a dev run's own variables (`CARGO_*`, `npm_*`, `TAURI_*`, `WEBVIEW2_*`) and `PATH` folders taken off.
- `shell/browsers.rs` / `download.rs` / `file_drop.rs` / `webview_memory.rs` / `theme.rs` / `portable.rs` — link browser, downloads, dropped files, hidden webviews' memory, theme, portable mode.
- `shell/view_fit.rs` / `page_watch.rs` / `webview_gone.rs` — the page refitted to its window; a blank or crashed page reloaded; WebView2 gone → restart once nothing would be lost.
- `shell/bench.rs` / `e2e.rs` / `realtest.rs` / `lab.rs` — `yap.exe bench`; test mode, robot mode, Yap Lab ([lab.md](./docs/lab.md)).
- `privacy/log_privacy.rs` — a test: no user content in the log at `info` and above.

## Frontend index (`desktop/src/`)

[frontend.md](./docs/architecture/frontend.md) unless noted; its [folder layout](./docs/architecture/frontend.md#the-folder-layout-2026-10-24) lists every folder and the big views' parts. Paths are under `desktop/src/lib/`.
- `desktop/src/` — `main.js`, `App.svelte` (a chunk per window), `app.css`; `lib/` by kind: `views/`, `settings/`, a folder per other window, `components/`, `stores/`, `notices/`, `core/`, `ui/`.
- Theme — `--yap-*` / `--yap-paper-*` tokens in `app.css`, light and dark; never hard-code a colour ([dark theme](./docs/architecture/frontend.md#the-dark-theme-2026-10-22)).
- `views/ControlPanel.svelte` — the main window: the sidebar rail, Settings, the title bar.
- `ui/toast.svelte.js` + `ui/noticePolicy.js` — toasts under the notice policy, never over a message box (`use:keepClear`).
- `views/home/`, `insights/`, `UploadView`, `dictionary/`, `notes/`, `TasksView`, `MeetingsView` + `notepad/` — the main views (each in its area's doc).
- `components/richtext/` — the rich editor for documents and notes; the note stays markdown exactly ([notes.md](./docs/architecture/notes.md#notes-as-pages-you-can-format-componentsrichtext-2026-10-31)).
- `core/markdown.js` — every rendered answer and note (markdown-it + DOMPurify); drawing-only rules go in `renderMarkdown`, never `markdownTokens`, which the editor writes back exactly ([notes.md](./docs/architecture/notes.md#the-markdown-renderer)).
- `core/codeColours.js` — code colours (highlight.js, loaded when first needed), drawn as text tokens, never HTML.
- `views/chat/` — Chat ([chat-and-assistant.md](./docs/architecture/chat-and-assistant.md)): `ChatView` + `chatState.svelte.js`, `ConversationList`, `ChatThread`, `Composer`, the cards, the panel (`DocPanel`, `PageTab`, `SheetTab`, `OutputsTab`), `VisualFrame` (`sendPrompt` only on a click).
- `views/chat/` Code side ([yap-code.md](./docs/architecture/yap-code.md)): `AgentWork` + `StepRows` (a Code chat's work in the thread), `AgentPanel` + `AgentMark`, `TurnChanges`, `QueuedMessage`, `SummaryTab`; `core/agents.js` a turn's parts.
- `views/help/WhatsNew.svelte` + `whatsNew/entries/` — What's new after an update. **Every PR people would notice adds an entry.**
- `bar/` — the Yap bar's page ([yap-bar.md](./docs/architecture/yap-bar.md)).
- `settings/` — Settings in the modal: a `*Page.svelte` per page, `configSync.svelte.js`, `hotkeyFallback.svelte.js` (the in-page keys) ([frontend-settings.md](./docs/architecture/frontend-settings.md#the-module-map-split-2026-10-24)).
- `onboarding/`, `components/`, `stores/`, `ui/` — first run, shared parts, stores, primitives. Window config: `tauri.conf.json` ([app-shell.md](./docs/architecture/app-shell.md#window-config-desktopsrc-tauritauriconfjson)).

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

## Build, run, test, ship

Details: [build-and-test.md](./docs/architecture/build-and-test.md).

- **Feature flags:** the default build is a **stub** (no `transcribe-rs`, placeholder text, fast `cargo check`); `engines` is the real STT (whisper on Vulkan, ONNX on DirectML; needs the **Vulkan SDK**; release and nightly use it); `custom-protocol` embeds the frontend (`tauri build` sets it).
- **Dev:** `scripts/dev.bat` (= `npm run tauri dev -- --features engines`, Vite on **:51437**) behind the "Yap - Dev" shortcut; it fast-forwards to `origin/main` first, so merged work reaches the maintainer by pushing to main.
- A release build bakes the frontend in: if :51437 isn't listening, edits to `desktop/src/` won't show. Dev and the installed Yap share `%APPDATA%\yap`: one at a time.
- **Builds:** cargo goes through **sccache** on the maintainer's PC; give a task its own target dir with **`--target-dir`, never `CARGO_TARGET_DIR`** ([why](./docs/architecture/build-and-test.md#the-shared-compile-cache-sccache-2026-11-16)).
- **CI on every push** (`ci.yml`): the privacy guard, `npm run build`, `cargo clippy --locked --all-targets -- -D warnings` on the stub and `--release` too (gate debug-only code with `#[cfg(debug_assertions)]`), the phone tests, this file's size.
- Zero warnings on the **latest stable** Rust: keep it current (`rustup update`). `e2e.yml` runs the UI suite in nine shards.

**Tests.** Say in bold whether the maintainer can use the PC when a big run starts or ends: **Hands off the keyboard (about N min)** for robot tests, **You can use the PC** for the UI suite, builds and agent batches (it may feel slower).
- `npm run test:app` — the e2e UI suite on a stub build (~25 min for all). Run the specs a change touches: `npm run test:app:build`, then `npx playwright test -c desktop/e2e <spec>` ([guide](./docs/e2e-tests.md)).
- `npm run test:real` — robot tests pasting into real windows; takes the keyboard for ~2 min, only after 10 idle minutes.
- `npm run test:link` — the phone page in Chromium and Firefox ([README](./phone/web/README.md)).
- `npm run privacy:scan` / `npm run test:privacy` — the privacy guard over the tree, and its tests.
- `npm run eval` — real models through Chat's own code; before changing a prompt, a tool or the default local model ([guide](./docs/model-evals.md)).
- `npm run -s lab -- <command>` — Yap Lab: question a test Yap through its own Chat, with screenshots; real runs use the person's Claude plan, so **ask first** ([guide](./docs/lab.md)).
- `yap.exe dictation-check run <dir> --cleanup` — the maintainer's own dictations (private: `../yap-private/dictation-tests/`) against a baseline, before any STT or cleanup change.

**Dev → nightly → stable** ([in full](./docs/architecture/build-and-test.md#the-dev--nightly--stable-workflow-agreed-2026-10-05)):
1. Claude builds and tests it: `npm run build`, clippy, `cargo test`, the e2e specs it touches (a new spec for anything new); robot tests for pasting, the clipboard, the mic or STT; `dictation-check` for STT or cleanup.
2. The maintainer tries it in Yap - Dev: anything visual or about how it feels is checked there, never in a nightly.
3. A nightly once a batch feels right (`gh workflow run nightly.yml --repo nayballs/Yap`, or the 05:00 UTC cron), for what only an installed build shows: the updater, the installer, notifications, deep links, start on login ([how](./docs/architecture/updates-and-release.md)).
4. Stable: a `v*` tag when the maintainer is happy.

## Config & data

Everything lives in `%APPDATA%/yap/` (portable: `<exe>/Data/`). Every file, setting and
default: [config-and-data.md](./docs/architecture/config-and-data.md). Every JSON store
writes atomically through `shell/saving.rs`: a corrupt file is set aside, never saved
over. Secrets never go in files: they live in Windows Credential Manager.

## Current status

Dictation is complete and real. Meetings, Chat, the Voice Assistant, Yap Code, computer
use, Snip and screen recording, Yap Link (home preview), accounts and the updater are
built and tested (unit, e2e, robot), but much is not yet tried in real use. Not done: a
streaming STT model, Authenticode signing, macOS and Linux. What was tested how, and
every gap: [status.md](./docs/architecture/status.md).

**Positioning:** local-first dictation and meeting notes for Windows, free and open
source, the core never paywalled. Competitor research lives in the private repo, never here.

---

## Keeping these docs current

When a feature lands, update its area's file in
[`docs/architecture/`](./docs/architecture/README.md) — it should always match the code —
and its line in the index above (a new module gets a new line). **This file stays an
index:** detail goes in the area doc, never here. `npm run check:claude-md` (run by CI)
fails past 40 KB or on a list line over 300 characters: shorten, don't raise the limit.
