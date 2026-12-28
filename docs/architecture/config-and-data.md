# Config and data

`config.rs` (every setting) and the files Yap keeps in `%APPDATA%/yap/` and elsewhere, with the notable defaults.

[Architecture index](./README.md) · [CLAUDE.md](../../CLAUDE.md)

## `config.rs`

- **`config.rs`** — `YapConfig` (hotkey, model_size, use_gpu (since
  2026-10-22 it mirrors stt_device: `save` sets it to stt_device != "cpu",
  `load` turns an old `false` into "cpu"), stt_device (Settings →
  Speech-to-Text → Runs on: "auto" — the graphics card unless the processor
  measured clearly faster on this PC, `dictation/stt_speed.rs` — | "gpu" | "cpu"), keep_recent_audio (a day of dictation
  audio to run one again, on; `dictation/recent_audio.rs`), as_said_hotkey ("Use what I
  said", "" = unbound) + as_said_offer (the bar's offer after AI cleanup,
  off: since 2026-10-25, `migrate_once` v5 turned it off once; both
  `pasting/as_said.rs`), paste_last_hotkey + copy_last_hotkey
  (`pasteLastHotkey` / `copyLastHotkey`, Paste / Copy last transcript, "" =
  unbound, the default; never a clash — `input_hook::configure_paste_last_from`
  / `configure_copy_last_from` leave one another shortcut has unbound;
  `pasting/last.rs`), quick_note_hotkey (`quickNoteHotkey`, 2026-10-28: the
  **Quick note** window from any app — held, a dictation into it —, Settings → Shortcuts; "" = unbound,
  the default; never a clash — `input_hook::configure_quick_note_from`
  gives way to all nine older shortcuts; `notes/quick_note.rs`. An older Yap
  sharing the folder drops it, and its `moreHotkeys` entry, on its next
  save: unbound again, nothing else), send_hotkey (`sendHotkey`,
  2026-10-29: **Send**, the send key in the window in front from another
  key or a mouse button, Settings → Shortcuts; "" = unbound, the default;
  never Enter, never a clash — `input_hook::configure_send_from` gives way
  to all ten older shortcuts; `pasting/send_key.rs`. An older Yap drops it,
  and its `moreHotkeys` entry: unbound again, nothing else), ask_hotkey
  (`askHotkey`, 2026-10-31: **Ask about the selection**, a question about
  the text selected in any app, answered as the Voice Assistant's and never
  replacing it, Settings → Shortcuts and Commands; "" = unbound, the
  default; never a clash — `input_hook::configure_ask_from` gives way to
  all eleven older shortcuts; `chat/assistant/selected.rs`. An older Yap
  drops it, and its `moreHotkeys` entry: unbound again, nothing else),
  ask_about_selection (`askAboutSelection`, on, 2026-10-31: "Answer
  questions about the selected text", Settings → Commands — the rewrite
  shortcut's question about a selection answered instead of replacing it,
  `dictation/ask_or_edit.rs`; off, it rewrites as before; an older Yap
  drops it: on again), commands_screen (`commandsScreen`, on, 2026-10-31:
  "Let Commands read the window in front when you ask for a reply",
  Settings → Commands → Replies to what's on screen,
  `dictation/command_screen.rs`) + commands_screen_cloud
  (`commandsScreenCloud`, "With cloud models too", off) +
  commands_screen_asked (`commandsScreenAsked`, the one ask about the cloud
  shown, false; set from Rust by the ask, the cloud one by its Allow, read
  from the file by the next Command) — new fields only: an older Yap drops
  them on its save, so the first comes back on (an older Yap never reads
  the window for a Command), the cloud one off and the ask may come once
  more — no `migrate_once` step, more_hotkeys (`moreHotkeys`, 2026-10-25: **more
  shortcuts for one action**, Settings → Shortcuts' "+ Add another" — a map
  from an action's first shortcut's field ("hotkey", "editHotkey",
  "meetingHotkey", "assistantHotkey", "readHotkey", "asSaidHotkey",
  "snipHotkey", "pasteLastHotkey", "copyLastHotkey", "quickNoteHotkey") to up to 3 more specs.
  The first stays in its own field, so a config from before reads as it
  is (no migration: nothing moved) and an older Yap still finds its key —
  an older Yap's save (the installed nightly sharing the folder with a dev
  build) drops only `moreHotkeys` and `tripleTapMeeting`, never a first
  shortcut (`an_older_yap_saving_this_config_keeps_every_first_shortcut`);
  `load` tidies the lists (`input_hook::tidy_more`: unknown actions, blanks
  and repeats out, at most 3, and an action whose first was emptied by hand
  gets its next one moved up); the hook gives every first shortcut and
  earlier one precedence, `input_hook::assign_more`), triple_tap_meeting
  (`tripleTapMeeting`, off: push-to-talk's triple-tap starts meeting notes,
  `dictation/gesture.rs`), snip_hotkey (Snip to Chat, default Win+Alt+S "kb:alt+win+83", "" = unbound; never a clash, `input_hook::configure_snip_from`) + snip_voice ("Say “snip” to take a screenshot", on) + snip_listen ("Then listen for my question", on, 2026-10-25: after a spoken "snip" lands in Chat a Voice Assistant question starts by itself; `snip::listens_after`) + snip_copy ("Copy every snip to the clipboard", on, 2026-10-25: Settings → Shortcuts; a snip to Chat is copied too, out of Win+V history). Both new fields: an older Yap sharing the folder drops them on its next save and they come back on (their default) — harmless + chat_image_days ("Keep chat screenshots": 7 / 30 (default) / 90 / 0 = forever; another value counts as 30; changing it sweeps at once; all `snip.rs`, docs/architecture/snip.md) + chat_file_days ("Keep chat files", 2026-11-15: the same choices for the files attached to Chat's questions; `chat/attachments.rs`) + chat_archive_days ("Archive chats you haven't used in", Settings → Privacy & data, 2026-11-15: 7 / 30 / 90 days, **0 = never, the default**; a chat whose last message is that old moves to Archived by itself, at start, once a day and when the setting changes; `chat/auto_archive.rs`. Off by default, so no migration; an older Yap drops it on its next save and auto-archive is off again) + snip_save_dir (the folder a snip's or a chat screenshot's Save opened in last, "" = Pictures; `snip/copy_save.rs`), rewrite_last_dictation (`rewriteLastDictation`,
  serde default on: the rewrite shortcut with nothing selected rewrites the
  last dictation — within a minute, in the same field, still ending at the
  cursor —; off, it writes new text as before 2026-10-23; Settings →
  Commands; `as_said::rewritable`; saved transforms follow it too),
  transforms (`transforms`, **saved transforms**, Settings → Commands →
  Transforms, `dictation/transforms.rs`: a list of `{id, builtin, name, instruction,
  hotkey, language}` in the person's order — `builtin` one of "polish" |
  "shorter" | "grammar" | "translate" | "prompt" (its name and instruction
  are Yap's, the stored ones ignored), else "" with the person's name and
  instruction; `hotkey` an input-hook spec or ""; `language` Translate's,
  "Spanish" until picked. Serde default = Yap's five, no shortcuts; at most
  12 run (`transforms::list`: usable ones, each id once). A key that would
  fire with one of the ten fixed shortcuts or an earlier transform's is
  left unbound, `transforms::assign`; a language shortcut's too) +
  `auto_transform` / `auto_transform_kind` (**a transform on every
  dictation**, 2026-10-25, Settings → Commands → Transforms: a transform's id,
  "" = none, the default; a `cleanup_styles` kind's id, "" = every app;
  `transforms::for_dictation`), **My
  languages** (Settings → Dictation, `dictation/languages.rs`, 2026-10-25):
  `my_languages` (the languages you speak, codes in your order; empty = none
  picked, and a config from before keeps the one `selected_language` names),
  `language_shortcuts` (at most 4 `{id, language, translateTo, hotkey}`:
  `language` a code or "auto" — any of yours —, `translateTo` a code or "" —
  as spoken —, `hotkey` an input-hook spec; a key that would fire with one of
  the ten fixed shortcuts or an earlier one is left unbound,
  `languages::assign`), `language_nudge` ("Tell me when I speak a language I
  didn't pick", on; no `migrate_once` step), `hinglish` ("Write in Latin
  letters (Hinglish)", 2026-10-29, `languages/hinglish.rs`: off; it acts only
  with Hindi among `my_languages`; an older Yap drops it on a save, and Hindi
  is then written in Devanagari again — nothing else is lost), mic_order (Settings → Dictation →
  Microphone, 2026-10-25, `dictation/mics.rs`: `[{id, name}]` — the Core
  Audio endpoint id, else the name — in the person's order; the first one
  connected is used, then Windows' default; empty, the default, is Windows'
  default alone) + mic_not_now (the microphones answered "Not now" to
  "… connected · Use it for dictation?": never asked again), input_device
  (the one mic picked before 25 Oct; **`migrate_once` v4** puts it at the
  front of `mic_order` by name; an unplugged pick now falls back to Windows'
  default instead of "No microphone found". It stays for an older Yap, which
  reads only this: `save` writes the first of `mic_order` there, and a
  different name on load — picked in an older build — goes first,
  `follow_an_older_builds_mic`), sounds (Settings → Dictation → Sounds,
  `dictation/sound.rs`, 2026-10-31): sound_enabled (all of them; an older
  Yap reads only this, its start and stop chime) + audio_feedback_volume
  (their volume) + sound_pack ("classic" — the chime Yap always played —,
  "soft", "crisp", "minimal"; one this build doesn't know plays Classic) +
  a switch per moment: sound_start, sound_stop, sound_locked (push-to-talk
  gone hands-free), sound_cancelled, sound_call (a call in Chat starting and ending, 28 Dec
  2026; on for every config, no migration) — on — and sound_error, sound_slow,
  sound_meeting (meeting notes' start and stop, one switch), sound_notice (a
  card on the Yap bar) — off. **`migrate_once` v6** turns sound_locked and
  sound_cancelled off for a config from before them, so an existing install
  keeps exactly the sounds it had; an older Yap drops the new fields when it
  saves, and their defaults come back. output_device (the sounds' and
  spoken replies' speakers, by Windows' name for it: `mics::device_name`), quiet_other_apps ("Silence other apps while you
  dictate", off; reads old configs' `muteWhileRecording`) + pause_media
  ("Pause music and videos while you dictate", off; both `dictation/mute.rs`),
  keep_mic_ready ("Keep the microphone ready", off: the mic opens when you
  dictate, stays warm a minute and closes, at once on Bluetooth; on, it's
  open the whole time Yap runs, as before 2026-10-22; `dictation/mic.rs`), recording_mode,
  overlay_position, dictionary (`DictionaryEntry`: from/to + `fuzzy` (default
  on) + `snippet` (default off) + `starred` (default off, written only when
  set; 2026-10-25); a word heard several ways is a row per way, grouped
  only in the Dictionary view, so an older Yap sharing config.json keeps
  them all — `alsoHeard` is never written, an entry sent with it saved as
  rows: `dictionary/variants.rs`), append_trailing_space, smart_spacing ("Match
  the text around the cursor", default on), screen_names ("Spell names the
  way they're written on screen", default on; `dictionary/screen_terms.rs`),
  chat_no_full_stop ("Leave the full
  stop off chat messages", default on), stacked_messages (`stackedMessages`,
  2026-10-29: "Send several messages: say “new message”", **off** by
  default — a message can't be taken back; `pasting/stacked.rs`),
  chat_mentions (`chatMentions`, "Turn “at Sam” into a mention", on;
  `pasting/mentions.rs`) and file_tags (`fileTags`, "Tag files in AI chat
  boxes", on; `pasting/file_tags.rs`) — the last two use the names
  `screen_names` reads; an older Yap sharing the folder drops all three on
  its next save, and they read back as their defaults (off, on, on),
  nothing else (`compose::tests::an_older_yaps_save_leaves_the_defaults`),
  auto_submit(+key),
  voice_enter (the "press enter" voice command, default on), terminal_mode
  ("Safer pasting into terminals", default on; both `pasting/app_kind.rs`),
  restore_clipboard, autostart, model_unload_timeout, selected_language (the
  main shortcut's language: "auto" — with My languages, the likeliest of
  them — or a code; set in Dictation → My languages since 2026-10-25),
  translate_to_english, the `pp*` AI-cleanup fields incl. `pp_preset` (Default/Email/
  Notes/Slack/Code/Custom), the editable `pp_prompt` body, `pp_api_keys` (per-provider
  key store — the UI swaps the active `pp_api_key` from it on provider switch),
  `pp_local_model` (the on-device GGUF; empty = the 1.5B) + `local_llm_upgrade_dismissed`
  (the 4B offered once, `local_llm::models::upgrade_offer`) + `local_context` (the
  on-device model's context in tokens; 0 = 8,192; `local_llm::context::effective_context`) +
  `local_model_at_launch` ("Load the on-device model when Yap starts", off: it loads on
  first use) + `local_model_idle_mins` ("Free its memory after it's unused for": 5 / 15
  (default) / 60, 0 = never) — both 2026-10-25, `ai/local_llm/on_demand.rs`; new fields
  only, so an older Yap sharing the folder drops them on its save and they come back
  at their defaults (it keeps its own autostart) + `local_vision` ("Read screenshots on
  this PC", on by default: the on-device model loads its projector, once it's
  downloaded, when a screenshot goes to it; off keeps the file and sends screenshots as
  their text — 2026-10-28, `ai/local_llm/vision.rs`; an older Yap drops it on its save
  and it's on again, which only matters with the projector downloaded, and an older Yap
  never loads the projector anyway), `cleanup_profiles` (each
  with an optional per-profile LLM override: provider/base_url/model/api_key — empty
  provider = inherit global; since 2026-10-24 also **styles by app**,
  `ai/cleanup_styles.rs`: a profile with a `category` — "email", "workChat",
  "personalChat", "documents", "aiPrompts", "terminal", "other", ids
  `style-<category>`, one each, added at load — its `tone` ("formal",
  "casual", "veryCasual", "natural", "literal", "command", "off"; defaults
  formal / casual / casual / formal / literal / command / natural), `apps`
  (added: a process name or a site's name) and `removed_apps` (built-in apps
  taken out, by name); a style's `prompt` is *added* to `pp_prompt`) +
  `app_routes` smart routing (a rule may name a style) + `cleanup_styles`
  ("Match the style to the app": missing = decided once at load, on unless
  `pp_preset` isn't "default" — a body the person picked for everywhere
  stays as it was; no `migrate_once`) + `cleanup_offer_seen` (the one tip
  offering cleanup was shown; `cleanup_styles::offer`) + `cleanup_strength`
  (2026-10-25, `ai/cleanup_strength.rs`: "light" | "medium" | "high"; missing
  = "medium", exactly what cleanup did before — no `migrate_once` step, as
  no saved value changes; None on the page is `post_process_enabled` off)
  + `cursor_context_cloud` ("Send the text before the cursor to cleanup",
  Privacy & data, off: a sentence or two before the cursor to a cleanup
  model off this PC; one on this PC gets it whenever `smart_spacing` reads
  it; `ai/cleanup_context.rs`), streaming_partials,
  history_enabled + history_keep (2026-10-29, "Keep dictation history",
  Privacy & data: "always", "day" = 24 hours, "never" = history_enabled
  off; "" = never chosen, so always — the default, no `migrate_once` step
  as no saved value changes; an older Yap reads only history_enabled and
  drops history_keep on its save: a copy kept in
  `<data>/dictation_stats.json` brings "day" back at the next start while
  history is still on; `dictation/history/keep.rs`), update_checks_enabled, dictionary_fuzzy, learn_words
  ("Suggest words from your corrections", default on, `dictionary/learn.rs`),
  show_tips ("Show tips", default on: coaching hints and nudges;
  `notices/policy.rs`) + notify_suggestions / notify_milestones /
  notify_feature_tips / notify_news (2026-10-29, Settings → General →
  Notifications, each default on: one kind of nice-to-know notice each,
  `notices/kinds.rs`; an older Yap drops them when it saves, so one switched
  off comes back on — harmless, a few tips more) + notify_agents
  ("Claude's replies and finished agents", 2026-11-14, default on: the Yap
  bar's "Claude replied" / "Agent done" card, `chat/turn/report.rs` `tells`;
  off, only its questions, plans waiting and failures show), the meeting
  notepad: meeting_open_notepad (default on) + meeting_split_screen (default
  off) + meeting_live_transcript (default on) + meeting_consent_message (the
  notepad's "Copy consent message" text; empty = the default), meeting
  audio (`meetings/audio.rs`, Settings → Meetings): meeting_keep_audio ("Keep
  meeting audio", on: to transcribe a meeting again and play its lines; off,
  it's still written while a meeting records and deleted once it's
  transcribed) + meeting_audio_days (14; 1 / 7 / 14 / 30 / 90; never longer
  than the transcripts': `meetings::audio::keep_days`) +
  meeting_transcript_days ("Delete meeting transcripts after", Privacy &
  data: 0 = never, the default; 30 / 90 / 365 — a meeting's lines, digests
  and audio go, its notes, summary and tasks stay; `notes/retention.rs`) +
  meeting_refine ("Improve the transcript after the meeting",
  `meetings/refine.rs`: "auto" — when chunks failed or a more accurate
  speech model is installed for the meeting's language —, "always",
  "never"; default "auto"), speaker
  diarization: meeting_diarization ("Tell speakers apart in meetings", beta,
  off) + diarization_model (a `speakers/diarize/registry.rs` id, default
  `nemotron-3-diarization`), speaker names: meeting_speaker_names ("Suggest
  who's speaking", on: the name cards, Yap's strong guesses, the AI step at a
  meeting's end; `speakers/naming.rs`) + meeting_call_names (read who's
  talking from the call app's window, experimental, off, no setting;
  `speakers/call_ui.rs`, whose rules a `<data>/call_speakers.json` can
  override per app), call detection:
  meeting_detection + meeting_detect_style ("popup"|"quiet") +
  meeting_detect_apps (app id → bool overrides of `meeting_detect::APPS`'
  defaults) + meeting_auto_start (the opt-in 10-second countdown, off) +
  meeting_auto_start_apps (2026-10-29: app ids whose calls count down
  and start notes by themselves, whatever meeting_auto_start says — a yes
  to "Start notes automatically for Teams calls?", asked once,
  `calls/meeting_detect.rs`; empty by default; an older Yap drops it on its
  save and those calls ask again),
  meeting guard rails: meeting_hide_from_capture (true),
  meeting_max_minutes (120; 0 = no limit), meeting_call_end ("ask"|"stop"),
  meeting_end_when_quiet ("End notes when the meeting goes quiet", true),
  meeting_hotkey (`kb:alt+win+77`), meeting_reminder (the calendar's card:
  "15s" | "1min" | "2min" | "never"), meeting_brief ("Prepare a brief before
  meetings", true; `calendar/brief.rs`), bridge_enabled, mcp_allow_writes (AI apps
  may save notes over MCP; default off), mcp_code_chats (AI apps may read the
  Code chats and message their Claude over MCP, `agents/linked.rs`
  `outside_message`; default off; 12 Dec 2026), connectors_preview (`connectorsPreview`,
  2026-11-08: Connectors, Yap as an MCP client, `integrations/connectors.rs`;
  default off, and nothing about connectors is read, started or sent while
  it is; a debug build also takes `YAP_CONNECTORS=1`, as the e2e suite does;
  not in Settings until the whole feature lands; an older Yap drops it on
  its save, and it's off again), link_enabled (Settings → Phone's "Use
  Yap from your phone (on your home Wi-Fi)": Yap Link's HTTPS server on port
  51443, `link.rs`; default off), link_remote_control (Settings → Phone →
  Remote Control: Yap Code from the paired phones ticked for it,
  `link/code.rs`; default off — an older Yap drops it on its save, which turns
  it off) + link_keep_awake ("Keep this PC awake while agents work",
  `shell/awake.rs`; default on), the Yap bar: bar_enabled (true) +
  bar_hide_fullscreen (true) + bar_theme ("app" — Match app, the theme of
  Yap's windows — | "light" | "dark", app) +
  bar_dictation_buttons (the capsule's ✕ / ✓: "off" | "hover" | "always",
  off) + bar_quick_note (`barQuickNote`, 2026-10-29: the quick note's button
  on the open bar, off; switched on from the quick note's empty page —
  `quick_note_bar_button` — or Settings → General → Yap bar. An older Yap
  sharing the folder drops it on its next save: the button goes until it's
  switched on again, nothing else), General → Appearance (`desktop/src/lib/core/appearance.js`, every window):
  theme ("system" — Windows' app mode, followed live — | "light" | "dark",
  system; `shell/theme.rs` gives the opaque windows' webviews its background) +
  reading_font ("default" Figtree | "sans" Geist | "serif" Literata |
  "system" Segoe UI | "dyslexic" OpenDyslexic, default) + reading_size
  ("small" | "default" | "large" | "larger", default) + motion ("system" |
  "reduced", system) + message_actions (`messageActions`, 2026-11-16:
  Message actions, the rows under Chat's messages — "hover", the default,
  as the Claude app's, or "always"; `data-message-actions` on `<html>`. A
  new field, no migration: an older Yap drops it on its next save and the
  rows go back to hover), spoken replies (`voice/tts.rs`): speak_replies (off), speak_when ("voice" |
  "always", voice), spoken_length (how much of an answer is read out by
  itself: "short" | "30s" | "1m" | "2m" | "whole", 1m;
  `assistant::SpokenLength`), talk_back_hands_free (true; only while speak_replies is
  on), tts_engine ("kokoro" — Windows voices until it's downloaded — or
  "windows"), tts_voice (Kokoro's, "af_bella"), tts_windows_voice ("" =
  Windows' default), tts_rate (1.0, 0.5–2.0), tts_volume (0.5: Yap's own
  gain on the voice, squared — `tts::gain`, half = −12 dB, 10 % = −40 dB —
  under the Windows mixer, live mid-sentence via the rodio player's volume;
  `tts_volume_set {volume, save?}` → `yap-voice-volume`), duck_other_apps
  (true: "Turn other apps down while Yap speaks", `voice/duck.rs` — other
  apps' sessions to 30 % of their level while Yap's voice plays on this PC;
  an older Yap drops it on its save: on again), tts_provider
  ("local" — the engines above —, "elevenlabs", or "openai" / "gemini" /
  "groq" — their voices on the key Language Models has for them,
  `ai_model::provider_key`, no key of their own; `voice/tts/cloud.rs`,
  `voice/tts/hosted.rs`) + tts_cloud_keys (ElevenLabs → its API key, like
  web_search_keys: never logged, sent only to that service in its header) +
  tts_cloud (service → `CloudVoiceChoice {voice, voiceName, model}`, empty =
  the service's default: George and `eleven_flash_v2_5`; OpenAI's marin and
  `gpt-4o-mini-tts`; Gemini's Kore and `gemini-3.8-flash-lite-tts`; Groq's
  hannah and `canopylabs/orpheus-v1-english`); config v2 moved a saved
  Windows voice from tts_voice to tts_windows_voice and "windows" (never a
  choice before) to "kokoro"), the Voice Assistant's assistant_hotkey (""
  = unbound, the default) + assistant_answer_card (true) + call_button (true: the Call button in Chat, chat-and-assistant.md#calls) +
  assistant_screen ("Let the Voice Assistant see the window in front when
  you ask about it", true) + assistant_screen_cloud ("With cloud models
  too", false) + assistant_screen_asked (the one ask about the cloud shown,
  false) — 2026-10-29, `chat/assistant/screen.rs`; new fields only: an
  older Yap sharing the folder drops them on its save, so the first comes
  back on (an older Yap never takes the window anyway), the cloud one off
  and the ask may come once more — no `migrate_once` step + computer_use
  ("Let Yap's AI use apps on your PC", false; needs both screen switches;
  2026-11-19, `computer.rs`: an older Yap drops it, off again) +
  chat_clean_speech ("Clean up what you say in Chat", Settings → Voice
  Assistant: a spoken question in a plain chat cleaned up as an AI prompt,
  word for word, on Dictation cleanup's model, `cleanup_styles::cleans_question`;
  true) — 2026-11-07, a new field: an older Yap drops it, on again +
  chat_outline_review ("Show the outline before writing", Settings →
  Language Models → Chat & Voice Assistant: a new document's outline a card
  first, Go or Edit, `chat/cards/outline.rs`; true) — 2026-11-15, a new
  field: an older Yap drops it, on again +
  chat_bypass (Chat's permissions, the chip under a plain chat's box: Bypass
  permissions, nothing asks in any plain chat, `chat/mode.rs`; false) +
  chat_bypass_confirmed (its warning seen once; false) — 2026-12-08, new
  fields: an older Yap drops them, Ask permissions again +
  (assistant_stop_on_pause, "Stop listening when I pause", removed
  2026-10-25: an older Yap still reads it, default on), Read aloud's read_hotkey ("" = unbound, the
  default; `voice/read_aloud.rs`: the selection in any app read aloud, its speed
  the card's − / +, saved as tts_rate), opening apps (`apps.rs`): open_apps (true) +
  apps_blocked (app ids, "Don't open this one") + app_nicknames
  (`AppNickname {say, app, name}`), the web (`web.rs`): web_search (false) +
  web_search_native (true: cloud models use their provider's own search) +
  web_search_service ("exa" | "tavily") + web_search_keys (service → key) +
  web_search_browser ("duckduckgo", the default, | "google" | "bing" |
  "brave" | "ecosia" | "startpage": the engine an answer's "Search in your
  browser" opens, `web/sources.rs`, 2026-11-01; a new field, no
  `migrate_once` step; an older Yap drops it on save and the button opens
  DuckDuckGo) — web_search stays off by default (the research recommended
  on for the free sources alone, but today's switch also turns on paid
  provider search for cloud chats: the maintainer's call),
  which browser links open in (`shell/browsers.rs`, 2026-11-01, Settings →
  General → Links): open_links_in ("" = Windows' default, the default; else a
  registered browser's key, "Brave"; a new field: no migration) — and the
  pages Chat brings up beside it (`chat/pages/view.rs`) keep their cookies
  and storage in a WebView2 profile of their own (`YapPages`), inside
  WebView2's own folder beside Yap's main webview's, never in Yap's data
  folder (not yet in "Delete some of your data"),
  each model's effort (`ai/effort.rs`, 2026-10-31, Chat's model picker and
  Language Models → Chat): chat_effort (`"<provider>:<model>"` → "low" |
  "medium" | "high" | "xhigh" | "max"; a model missing from it runs at its
  provider's default) + fast_mode (Claude Opus 5.5's fast mode, false: twice
  the price) — new fields only: nothing saved before meant anything else
  (Think was one question at a time, never saved), so no `migrate_once`
  step; an older Yap sharing the folder drops them on its save (each model
  back to its default, fast mode off),
  About you (`ai/about_you.rs`, Settings → General): about_name + about_me (≤
  300 characters; told to the AI model with each question, never to Yap) +
  about_birthday ("MM-DD", "" none; 25 Dec 2026: only Chat's greeting
  reads it, never told to a model; Report a problem says only set or not) +
  region_country (ISO; "" = Automatic, Windows' home location: the
  currency, units, language and spelling follow it, the time zone is the
  PC's — the language/currency/units/time-zone fields of before 22 Oct
  2026 still load and go on the next save) + region_spelling ("Write in
  my region's spelling", Dictation cleanup, on),
  Memory's switches (`memory.rs`, Settings → Memory; what Yap remembers is
  in memory.json, never here): memory_search_chats ("Search and reference
  past chats", on) + memory_learn_chats ("Learn from my chats", on) +
  memory_learn_meetings ("Learn from meetings", off) + memory_sensitive
  ("Include sensitive topics in memory", off),
  search_by_meaning ("Search my meetings by meaning", off; `search/`,
  Settings → Privacy & data: switched on by the model's download, off by its
  Delete; the index and model live in the data folder, below),
  Yap Code (2026-11-07, `agents.rs`, Settings → Assistant → Yap Code; the agents, the
  workspaces and each chat's Mode are in agents.json and workspaces.json, never
  here): agents_enabled (Yap Code, off) + agents_pay ("plan" — the
  person's Claude plan, through Claude Code's own sign-in — | "key", their
  Anthropic key; "plan") + agents_model (a full id, "claude-sonnet-5-5") +
  agents_effort (low | medium | high | xhigh | max, "medium"; the two are what
  an agent runs on when Chat doesn't size it for the task) +
  agents_ceiling_model / agents_ceiling_effort ("Most Chat may choose",
  2026-11-08, `agents/sizing.rs`: the biggest model and most effort Chat may
  size an agent to; "" = "No limit", the default, and "high" — new fields an
  older Yap drops on its save: No limit again) + agents_mode (the
  Mode a new chat starts in: "auto" | "manual" | "acceptEdits" | "plan" |
  "bypassPermissions", Bypass only once confirmed; "auto") + agents_ask ("Ask
  before sending an agent": "new-or-web" — a folder used for the first time,
  or a chat that read the web —, "always" or "never"; "new-or-web") +
  agents_speak ("Read agent reports aloud": "voice" — when the agent was asked by
  voice —, "always" or "never"; "voice") + agents_max (at most this many agents
  at once, one per folder, 1 to 3; 3) + agents_animate ("Animate Code chats":
  a slow light round a Code chat's box while its agent runs; on) +
  agents_clean_speech ("Clean up what you say in Code chats": chat_clean_speech's
  twin for a Code chat's spoken questions, its own switch; on, 2026-11-07) +
  agents_compact_away (`agentsCompactAway`, "Compact long chats while you're
  away", Settings → Yap Code, 2026-12-13, `agents/away.rs`: a long Code chat
  that works directly, left alone while the person is away, compacted in the
  background by Claude Code's own `/compact`; on. A new field: an older Yap
  drops it on its save, on again) +
  agents_carry_on (`agentsCarryOn`, "Carry on when your plan's limit resets",
  Settings → Yap Code, 2026-12-15, `agents/carry_on.rs`: a Code chat stopped
  at the Claude plan's limit is told to carry on once it resets — the agent's
  `carryOnAt` and `carryOns` in agents.json, the message a `kind: "carryOn"`
  one in chats.json; on. A new field: an older Yap drops it on its save, on
  again) +
  claude_code_auto_update (`claudeCodeAutoUpdate`, "Keep Claude Code up to
  date", Settings → Yap Code, 2026-12-28, `ai/claude_code/updater.rs`: Yap
  runs `claude update` once a day for someone on the Claude plan or with Yap
  Code on; on. A new field: an older Yap drops it on its save, on again) +
  agents_harness (`agentsHarness`, "Yap's own harness for other models
  (preview)", Settings → Yap Code, 2026-12-19, `agents/harness.rs`: a Code
  chat on the ChatGPT plan worked by Yap's own tool loop — the agent's
  `engine: "yap"` and `provider` in agents.json, its conversation in
  `agents/<id>/session.json`; off. A new field: an older Yap drops it on its
  save, off again) +
  agents_open_files (`agentsOpenFiles`, "Open file links in", Settings → Yap
  Code → Files in Code chats, 2026-11-16, `agents/editors.rs`: where a Code
  chat's file link opens on a click — "yap", Yap's file view, the default;
  "default", Windows' default app, never for a file it would run; or an
  editor's id, "vscode", "cursor", "zed", "notepadpp", "idea"… — an editor
  no longer on the PC, or a value Yap doesn't know, opens Yap's view. A new
  field: an older Yap drops it on its save and links open in Yap's view
  again; no `migrate_once` step) — `jobs_*` (`jobsEnabled`…) until the same day: each
  field reads its old name as an alias, and `migrate_once` v8 saves them
  once under the new ones, every value kept; an older Yap sharing the folder
  drops them on its save (Yap Code off again),
  Commands' edit_hotkey (the rewrite shortcut)
  + agent_name + the `voiceAgent` scope (field and key names unchanged by
  the 2026-10-18 rename, so no setting resets). JSON
  load/save + `apply_dictionary` (corrections; skips snippets) +
  `apply_snippets` + `term_regex` (the whole-word matcher both use) +
  `dictionary_prompt` (the Whisper `initial_prompt` vocabulary, in the order
  given — callers pass `dictionary::usage::ranked(..)`; no snippets; ~600-char cap) +
  `resolve_cleanup` (per-app plan: body + endpoint).
  `data_dir()` is portable-aware. `load()` also migrates saved Groq picks (cleanup,
  LLM scopes, profiles) off models Groq retired in 2026 (`RETIRED_GROQ_MODELS` —
  default is now `openai/gpt-oss-20b`); extend that table when Groq retires more
  (`is_retired_groq_model` keeps them out of Groq's live model list too).
  Those fixes are idempotent; changes that must run only ONCE go in
  `migrate_once`, keyed by `config_version` (`CONFIG_VERSION`; a missing field =
  0, a pre-versioning file). `load()` saves straight after one runs, and `save()`
  stamps the current version, so a later user choice is never undone.
  **An older Yap reads the same files** (2026-10-25): the installed nightly and
  Yap - Dev share `%APPDATA%\yap`, and anyone can go back a version. An older
  build ignores fields it doesn't know and drops them on its next save. So new
  saved data never moves the person's settings or content out of a field an
  older Yap reads: the main value stays in today's field (a second shortcut goes
  in a new field, the first stays where it was); a migration never removes or
  renames a field that's still read; and new content lives in its own file, or
  in fields whose loss on an old save is harmless (a flag, a cached copy).
  **config.json is never lost** (2026-10-23; before, any file that didn't
  parse — and any read error — became the defaults, and the next save wrote
  them over the real file: API keys, dictionary, hotkeys gone). `load_at`:
  no file → the defaults; a file another program holds open → tried for
  ~200 ms, then the defaults *and* `save` refuses to write over it
  (`UNREAD`) until a read works again; a file this build can't read (torn,
  not JSON, a value of another type — a newer build's, after a downgrade) →
  `repair_at`, under the save lock: the file is **set aside as it was**
  (`config.corrupt-<unix secs>`, `-2`… if taken; copied when it can't be
  moved; never saved over), the settings that still read on their own are
  **kept** (`salvage`: only the unreadable ones reset) and written back,
  and the person is told **once** (`report_reset` → `init`, 4 s after start
  as the first load runs before logging and the windows: an `notices/alert.rs`
  "configReset" — "Your settings were reset" / "Some of your settings were
  reset", where the old file is, **Show file** → Explorer; the log says the
  copy's file name and counts, never the contents). A UTF-8 byte-order mark
  (Notepad) is read past. **Saves, one at a time**: `save` (and `load`'s
  migration and repair writes) hold one save lock (`SAVES`, re-entrant on
  its thread); `update(|c| …)` loads, changes and saves under it in one
  step (saving only if anything changed), so a change another thread saved
  meanwhile isn't lost — the tray's model switch, the bar's "off",
  `download_model_size`/`set_active_model`, `set_autostart`, learned words,
  the notepad's consent message and call detection's "Stop asking" /
  "Don't ask for …" (`calls/meeting_detect.rs`, outside its state lock) use it.
  `try_update(|c| … -> Result)` is the same for a change that can be
  refused (nothing saved, not half of it), and `settings::change_config`
  runs it and then applies the result as a Settings save does
  (`apply_config`: hotkeys, the pipeline, the bar…): the Chat picker's model
  and key (`ai/ai_model.rs`), the voice's volume and Speak replies (`voice/tts.rs`),
  Read aloud's speed (`voice/read_aloud.rs`) and the on-device context
  (`ai/local_llm.rs`), which until 2026-10-24 loaded, changed and saved on
  their own (a lint-style test keeps them so). A page's **`save_config`**
  goes through it too (2026-10-30): the page sends the config it read
  (`base`, from `get_config`) with its changed copy, and
  `config::merge_saved` puts what the page changed onto config.json as it
  is then (a JSON three-way merge as the page's own `merge3`: objects key by
  key, a setting changed on both sides keeps the page's), so a change Rust
  saved between the page's read and its save (the bar's mic pick, an
  offer's answer, a migration) is never put back. Without `base` (an e2e
  test's `save_config`) the copy is saved as it is. A save that fails says
  so as every store's does (`shell/saving.rs`'s words): "Couldn't save your
  settings: the disk is full." — nothing kept in Rust: the page that saved
  holds the change and its Try again saves it again (`saveErrors.js`
  `retry`; the Dictionary view, and Settings' auto-save, whose next save
  that works also takes the toast down: frontend-settings.md).
  `e2e_fail_saves` with "config" stages one.
  Every save then emits **`yap-config-saved`** to every window (`init`
  registers the app; Settings' copy adopts what changed,
  [frontend-settings.md](./frontend-settings.md); the theme follows). A unit
  test never sets aside or writes the real config.json (`load` reads it at
  most, `save` is a no-op); the mechanics are tested on scratch files
  (`load_at` / `save_at` / `update_at`: torn, salvaged, held open, 8 threads
  saving at once, 8 threads updating at once). v1
  (2026-10-05) turned live partials back on: `Default` said off until then, so
  every install since July had saved `false`. v3 (2026-10-22, the dark
  theme) turned a saved bar_theme "light" — the old default, saved by every
  install — into "app" (Match app), once; a bar made dark stays dark. A test
  keeps `Default` and the serde defaults identical (bar `config_version`).

## Config & data

- Config: `%APPDATA%/yap/config.json` (auto-created; old files load — every field is
  `#[serde(default)]`). Portable mode → `<exe>/Data/`.
- Models: `%APPDATA%/yap/models/` — Whisper `.bin` files and extracted ONNX dirs,
  downloaded from `https://blob.handy.computer/` (SHA-256 verified).
- **Downloads under way** (every big one, `shell/download.rs`, 2026-10-25):
  a file's bytes wait as `<name>.partial` (`llm/<model>.partial`,
  `models/<file>.partial`, `models/tts|diarization/<folder>.<n>.partial`,
  `models/search/<file>.partial`) and a package's files in
  `<folder>.installing/` until checked and moved into place, so no Yap —
  this one or an older one sharing the folder — takes a half download for
  a model. A download cut off (a dropped connection, Yap closed) leaves
  its `.partial` to resume next time; Cancel deletes it (and the
  `.installing` folder). Safe to delete.
- **The on-device model's engine** (llama.cpp's own builds, 2026-11-01,
  `ai/local_llm/engine.rs`): `%APPDATA%/yap/llm/engine/` — a folder per
  build and variant (`b11982-vulkan/`, `b11982-cuda13/`, `b11982-cpu/`:
  `llama-server.exe`, its DLLs and licences, unpacked from llama.cpp's
  zip; the other tools left out), NVIDIA's CUDA runtime once for every
  build that uses it (`cudart-<sha12>/`), `downloads/` (a zip's
  `.partial` while it downloads; the zip goes once unpacked), `server.log`
  (the sidecar's log on a llama.cpp build), `trial.log` /
  `trial-vision.log` (the last trial), `engine-update.lock` (one update at
  a time across Yaps, the owner's pid) and **`engine.json`**, the marker:
  `{current, previous, unproven, retry, refused, failures, mtp_failed,
  paused, checked_at, latest, updated_at, event, pick}` — the build that
  runs (`{build, variant, sha256, cudart?, device?}`), the one before
  (kept for Go back), switched-to-not-yet-started, a build to try again
  after a failed first start, builds never taken again (`b11990-cuda13`; the
  floor's own, `b11982-cuda13`, when a fresh install's floor didn't start or
  its trial failed — so the fallback never downloads one again at the next
  launch; Try again, or a new graphics driver, forgets those), failed
  sessions per build, MTP failures per build and model, **"Keep the
  engine up to date" off** (`paused`: here, not config.json, so an older
  Yap's save never drops it), the last look and the newest build it could
  take, the last update, what happened last (Settings' line: an update, a
  refusal, a way back, the floor's fallback — `fallback {variant, tried}` —
  or none running here — `noEngine {tried, print}`), and CUDA or
  Vulkan as measured on this card and driver. Kept: the current build, the
  one before and a retry; any other build's folder, and a CUDA runtime none
  of them uses, goes at launch and after an update (`engine::tidy`; one
  another Yap still runs from stays until the next tidy). **llamafile's
  files are never touched** (`llm/llamafile.exe`, `llamafile.json`,
  `llamafile.log`): the installed nightly beside a dev build may still run
  it, and it's this Yap's way back when no llama.cpp build runs here. An
  older Yap ignores `engine/`. Safe to delete (the floor comes back with
  the next install).
- **The on-device model's projector** ("Read screenshots on this PC",
  2026-10-28, `ai/local_llm/vision.rs`): `%APPDATA%/yap/llm/vision/` —
  `mmproj-Qwen_Qwen3.5-4B-f16.gguf` (641 MiB, bartowski's, SHA-256
  `659b59dd…`), downloaded only when asked for (Settings → Language Models,
  or Chat's "can't read images" line), its `.partial` beside it meanwhile;
  removed with Remove, or with its model's Uninstall. A folder of its own,
  never among the models (`local_llm::is_model_file` leaves out
  `mmproj-…` names in `llm/` too). An older Yap ignores it.
- Speaker models: `%APPDATA%/yap/models/diarization/` — `nemotron-3-diarization/`
  (the GGUF from Hugging Face `nvidia/`, pinned commit) and
  `nemo-speech-0.2.0-cpu/` (NVIDIA's runtime DLLs + `licenses/`) and
  `eres2net-voxceleb-en/` (voice matching: 3D-Speaker's ERes2Net ONNX from
  k2-fsa's release, Apache-2.0, 26.5 MB; installed with the speaker model, or
  on its own for one from before 25 Oct), each with a
  `NOTICE.txt` naming its source and licence (`speakers/diarize/registry.rs`; size +
  SHA-256 verified). No voiceprint is ever written anywhere: they're made
  from a meeting's audio when needed (`speakers/voiceprint.rs`). Yap has no central third-party notices page: the
  attribution is in Settings → Speech-to-Text → Speakers in meetings and in
  those files.
- Kokoro (spoken replies' natural voice): `%APPDATA%/yap/models/tts/` —
  `kokoro-v1.0/` (model.onnx + `voices/` from Hugging Face
  onnx-community/Kokoro-82M-v1.0-ONNX @ 1939ad2a, Apache-2.0; `lexicon/`:
  misaki's US/GB dictionaries + LICENSE from hexgrad/misaki @ fba12365,
  Apache-2.0) and `espeak-ng-1.52.0/` (eSpeak NG's program, DLL and the data
  of the languages Kokoro reads, from its 1.52.0 MSI; **GPL-3.0**, run as a
  separate program, never linked; `COPYING` + the source link in
  NOTICE.txt), each with a `NOTICE.txt` (`voice/tts/registry.rs`; size + SHA-256
  verified). Attribution: Settings → Voice Assistant → Voice. Deleted from the
  Kokoro row; ~352 MB.
- Search by meaning (`search/`, [search.md](./search.md)): the model in
  `%APPDATA%/yap/models/search/` — `embeddinggemma-300M-Q8_0.gguf` (Hugging
  Face ggml-org/embeddinggemma-300M-GGUF at a pinned commit, Gemma Terms of
  Use; size + SHA-256 verified; ~318 MiB; named in one place,
  `search::embedder::MODEL`) with a `NOTICE.txt`, and the embedding
  server's `embedder.log`; it runs on the on-device model's engine
  (a llama.cpp build in `llm/engine/`, or `llm/llamafile.exe` on an older
  install; the floor build downloaded with it when there's none). The index
  in `%APPDATA%/yap/search-index/vectors.bin` — each passage's vector of
  every note, meeting, chat (archived too) and memory item (int8 + a scale,
  by a hash of its words; **no text**), appended as they change, compacted
  at once when one is deleted (search by meaning on or off) and at the first
  look after a start (what another Yap on the same folder deleted);
  `vectors.bin.old` when one for another model was set aside. Settings →
  Privacy & data → "Search by meaning": Rebuild deletes the index and reads
  everything again; Delete… removes the model and the index (the engine
  stays).
- Groq usage: `%APPDATA%/yap/groq_usage.json` — Groq's "Usage today" meter
  (`ai/usage/groq.rs`): today's tokens and requests (UTC day), Groq's
  daily request cap, each provider's day. Unchanged by the AI usage
  tracker (2026-10-25): the same shape, so an older Yap sharing the folder
  reads and writes it as ever.
- AI usage: `%APPDATA%/yap/ai_usage.json` (2026-10-25, `ai/usage/store.rs`)
  — every AI call's tokens: `{version: 1, days: {"2026-10-25": [{provider,
  model, here, feature, calls, unreported?, prompt, answer, costMicros?,
  readTokens?, readMs?, genTokens?, genMs?}]}}`, one row per local day and
  provider + model + on this PC + feature (`cleanup`, `chat`, `assistant`,
  `commands`, `transforms`, `translation`, `meetings`, `notes`, `memory`,
  `speakers`, `brief`, `search`, `voice` — a cloud voice's request, by the
  token or, for Groq's Orpheus, the character —, `other`); `costMicros` an estimate at list
  prices in millionths of a dollar, the times llama.cpp's. **Counts only**:
  never a word asked or answered, never a key. Kept 90 days (older days
  go at each write). Written by its own thread (every 3 s when something
  was added, and at exit) through `saving.rs`; what this Yap added since
  its last write is added to the file as another Yap left it (Yap - Dev
  beside the installed nightly), so neither's counts are lost. **A file of
  its own**: an older Yap never reads or writes it (its AI calls aren't
  counted here, only in `groq_usage.json`). Safe to delete (the counts
  start again). Chats keep each answer's tokens too (`chats.json`
  messages' `tokens`, below).
- Speech engine timings: `%APPDATA%/yap/stt_speed.json` — per model id, the
  benchmark of each device on this PC (load, the first run after loading,
  the warm ms at three dictation lengths, its time for your dictations,
  whether its words matched), the pick, when, the processor's load before,
  how this person's dictations weigh the lengths (`shortShare`), and what it was measured on
  (the method, the model's files, the graphics adapters and drivers): a
  stale one is measured again (`dictation/stt_speed.rs`). Safe to delete (the graphics card until measured again).
- Recent dictation audio: `%APPDATA%/yap/recent-audio/` — `<id>.wav` (16 kHz
  mono) for each dictation of the last 24 h (≤ 500, ≤ 200 MB) — cancelled
  ones included (history's "Cancelled", 2026-10-25) —, `<id>.pending` while
  one is being transcribed, and `kept/<id>.wav` for one Home's **Keep** holds
  past its day (a folder no sweep reads, outside the caps — an older Yap
  sharing the folder never deletes it either) (`dictation/recent_audio.rs`). Never
  leaves the PC (Save audio… writes a copy only where the person picks);
  deleted on schedule, with its history entry, by clearing
  history and by Settings → Privacy & data → Clear recent audio.
- Meeting audio: `%APPDATA%/yap/meeting-audio/<note id>/` — for each
  recording of the meeting, `<recording>-you.flac` and `-them.flac` (16 kHz
  mono FLAC, written as it records: ~50–70 MB an hour for the mic, far less
  for a call side that's often silent) and `<recording>.json` (when it
  started, how far each side is in the note, where dictations began,
  whether it ended — not after a crash, which the next start offers to
  transcribe) (`meetings/audio.rs`). Never leaves the PC; kept
  `meeting_audio_days` (14) from the recording's start, ≤ 10 GB in all (the
  oldest first), deleted with its note, by Settings → Meetings → Delete all
  meeting audio, or once transcribed with "Keep meeting audio" off — held
  until the refine after the meeting or a Try again is done when one is
  due, a day at most (`release`, `HELD_MS`). Its `.json` also names the
  speech model of the live pass (`model`), for the refine. `cuts.json` beside
  them: the places of lines the person deleted (`meetings::audio::Cut`), so a
  meeting transcribed again never brings them back; it goes with the last
  recording. Every one of these `.json` saved through `saving.rs`
  (`meetings::audio::SAVER`), a torn one set aside (`.json.corrupt-<secs>`) and
  made again from the audio. With "Delete meeting transcripts after" set, a
  meeting's audio goes with its transcript (or sooner, by its own days).
- Tasks: `%APPDATA%/yap/tasks.json` — the tasks the person added (in a
  meeting's Tasks tab, `noteId`, or in the Tasks view with none) and the
  summary tasks they archived (by note and words) (`notes/task_store.rs`,
  through `saving.rs`). A file of its own, not new fields in notes.json, so an
  older Yap sharing the data folder (it drops notes.json fields it doesn't
  know when it saves) never loses them. A note's go with it.
- Meeting folder rules: `%APPDATA%/yap/meeting_folders.json` (2026-10-29) —
  `{rules: {<series id>: {folder, title, createdTs}}}`, "Always file Weekly
  sync in Design" (`calendar/filing.rs`, through `saving.rs`): the folder
  each recurring meeting's notes go to (the series: an iCal UID, or
  Google's recurring event id). A file of its own, not fields in notes.json
  or calendar.json: an older Yap never reads it, so the notes it makes for
  the series go to Meetings and stay there. A renamed folder's rules
  follow it; a deleted one's go. Reset app keeps it (setup, like the
  folders). Since 2026-10-31 also the **rules by company**
  (`calendar/filing/companies.rs`): "Meetings with people from example.com
  go in Clients" as a `rules` entry under `company:<domain>` (`{folder:
  "Clients", title: "example.com", createdTs}`: an older Yap that reads the
  file keeps it, renames or drops it with its folder, and never matches it
  to a series), `companyOffers {lastTs, asked: ["example.com|clients"],
  never: ["example.net"]}` (the offer's answers; one a day) and
  `noteDomains {<noteId>: {createdTs, domains}}` (each meeting note's
  attendees' companies, for the past meetings a new rule moves; matched by
  `createdTs`, as note ids come round again). Those two are fields an
  older Yap's save drops: an offer may then come once more, and past
  meetings are found by the calendar's kept invites alone. A deleted
  note's `noteDomains` entry goes with it; Reset app empties
  `noteDomains` (its notes went) and keeps the rest.
- Skills: `%APPDATA%/yap/skills.json` (2026-10-29) — the person's own Skills
  (`{skills: [{id, name, command, description, instructions, runsOn,
  basedOn, createdMs, updatedMs}], menu: {<skill id>: bool}}`, ≤ 50; Yap's
  own are in code, never stored) (`chat/skills.rs`, through `saving.rs` as
  "your Skills"; a file that doesn't read is set aside). **`menu`**
  (2026-10-31): Settings → Skills' "Show in the / menu" switches, by Skill
  id (`builtin:tickets`, `s1730…`) — only the ones set; a Skill not there
  is as Yap has it: the core six (/followup-email, /prep, /standup, /todos,
  /decisions, /summary-for) and the person's own in the `/` menus and the
  one-tap prompts, the other nine not. Written at once by `skill_show` (not
  Settings' auto-saved config); a deleted Skill's switch goes with it.
  **`migrate_once` v7** (an existing config from v5 on, which may have run
  a Yap with Skills) puts `builtin:risks`, `builtin:coach` and
  `builtin:weekly-recap` there as `true`, so an install keeps the six that
  were built in before the core six (Yap keeps no count of the Skills run);
  an older config and a new install get the core six. An older Yap's save
  of skills.json (only a Skill saved or deleted there) drops `menu`: the
  menus are Yap's defaults again, nothing else lost. A file of its own
  rather than notes.json's actions: a Yap from before Skills never opens
  it, so nothing it saves can drop or turn a Skill into an action.
  Reset app keeps it, switches and all (setup, like folders and actions:
  `privacy/reset.rs` STAYS); Download your data includes it (`skills.json`
  in the zip).
- Routines: `%APPDATA%/yap/routines.json` (2026-11-15, `chat/routines.rs`,
  through `saving.rs` as "your routines"; a file that doesn't read is set
  aside) — Skills that run by themselves: `{routines: [{id ("r<ms>"), skill
  (a Skill's id), words, trigger: {kind: "schedule", days: "daily" |
  "weekdays" | "weekly", weekday (0 = Monday), time ("09:00")} | {kind:
  "meetingEnd", folder, outside} | {kind: "beforeEvent", minutes}, on, to:
  "chat" | "note", chat (its own chat's id, 0 none yet), handled (a
  schedule's last time run or skipped, unix seconds), events ([{key, start}]:
  the calendar meetings a "before" one ran for, a day kept), createdMs,
  updatedMs}], runs: [{id, routine, command, name, cause: "schedule" |
  "missed" | "now" | "meeting" | "event", slot, queued, started, ended,
  state: "waiting" | "running" | "done" | "failed" | "skipped", why, chat,
  note, thread, about}]}` — ≤ 20 routines, the newest 50 runs. **A new file
  an older Yap never opens**: nothing of a routine is in a store an older
  Yap rewrites; its chat is an ordinary conversation in chats.json, marked
  in Chat's list from here (`chats_list`'s `routine`), and a deleted chat
  leaves its routine (`routines::chats_deleted`: a later conversation may
  get the id). Runs left waiting or running when Yap closed read as failed
  at the next start. Reset app keeps the routines (setup, like Skills:
  STAYS) and Delete some of your data → Chats takes their chats' ids
  (`reset_chats`: each makes a new one at its next run); Download your data
  includes it when there are any (`routines.json` in the zip).
- Note versions: `%APPDATA%/yap/note-versions/<note id>.json` — each note's
  version history (2026-10-29, `notes/versions.rs`): `{note, created, next,
  versions: [{n, field: "notes" | "summary", kind, label?, from?, turn?,
  sinceMs, ms, text}]}`, the last 50 texts of its My thoughts and summary,
  each with how it came (typed, dictated, summary, action, transform, chat,
  restored, edited, earlier); `turn` (2026-10-31): the Chat turn that made
  it, so a turn's versions undo together (an older Yap's save drops it:
  each of those versions is then a turn of its own). Through `saving.rs` ("your notes' history"; a file that
  doesn't read set aside). `created` is the note's `createdTs`: a file left
  by a note an older Yap deleted is ignored by a new note given its id.
  Deleted with its note; a meeting's summary versions go with its
  transcript ("Delete meeting transcripts after"). Never sent anywhere.
  Files of their own, not notes.json fields: an older Yap never opens them
  (its notes have no history there; an edit it makes shows here as an
  "earlier" version), and notes.json stays the size it was. Download your
  data puts every note's history in `notes/versions.json`; Reset app
  deletes the folder's files with the notes (`versions::reset`).
- Pinned notes: `%APPDATA%/yap/note_pins.json` — `{pins: [{id, created,
  ms}]}` (2026-10-29, `notes/pins.rs`): the notes pinned in Notes, each by
  its id and `createdTs`. A file of its own, so an older Yap saving
  notes.json never drops a pin (it lists the notes unpinned and never opens
  the file). A note's pin goes with it, and every pin with Reset app
  (`pins::reset`); not in Download your data (a pin is a place in a list,
  not something the person wrote). Through `saving.rs` ("your pinned
  notes").
- Paired phones (Yap Link): `%APPDATA%/yap/link_devices.json` — `{devices:
  [{id, name, secretHash, paired, lastSeen}]}` (2026-10-31, `link/devices.rs`):
  each phone paired in Settings → Phone, with the SHA-256 of its secret, never
  the secret (only the phone keeps that); times in unix ms; at most 20 (pairing
  one more forgets the one used longest ago). Remove takes a phone out and cuts
  it off. Kept by Reset app, like an account sign-in; not in Download your
  data. Through `saving.rs` ("your paired phones").
- Remote Control (Yap Link's Code side, 2026-11-08): `%APPDATA%/yap/remote_control.json`
  — `{phones: {<device>: {on, since}}, workspaces: {<name>: false}, turns:
  [{key, device}], asked: [{key, device}], recent: [audit…]}` (`agents/remote.rs`):
  each phone's Remote Control tick (off for a phone paired before the switch
  was on), each workspace's switch (on unless `false`), the agent turns a
  phone asked for (`<agent>:<turn>`, and the phone's questions by message id:
  run at most at Auto, reported on that phone; 500 each) and the audit trail
  (the last 200 remote actions: who, what, which agent, turn, conversation and
  workspace, when, the outcome — never a command, a file, a brief or words). A
  file of its own, never fields in agents.json, workspaces.json or
  link_devices.json (an older Yap drops fields it doesn't know). Delete some of
  your data → Yap Code clears the turns, questions and trail; the ticks and
  switches stay (Reset app too), as the pairing does; a phone removed takes its
  tick and marks with it. Through `saving.rs` ("Remote Control's settings").
- Yap Link's certificate: `%APPDATA%/yap/link/` — `cert.der` and `key.der`
  (the self-signed ECDSA P-256 certificate the phone's page is served on, and
  its private key; `link/cert.rs`) and `cert.json` (the addresses and names it's
  for, its last day). Made once; made again when the QR's address isn't one it
  names, or a month before its two years end (the phone then warns once more).
  Kept by Reset app.
- Chat's attached files (2026-11-15, `chat/attachments.rs`):
  `%APPDATA%/yap/chat-files/` — `file_<16 hex>/<name>`, the file's copy, and
  `file_<16 hex>.txt`, its text as sent (a PDF's — its scanned pages read
  with Windows' OCR —, a Word document's, `.docx` or an older `.doc`, and a
  PowerPoint presentation's, read on this PC); `chats.json` keeps the
  question's `attachments` (id, name, kind, bytes, tokens, a PDF's pages,
  and since 16 Nov 2026 `ocrPages` / `unreadPages`: its pages read with OCR,
  and those with no text left unread), never the text. Deleted with its
  conversation, after "Keep chat files" (`chat_file_days`: 7 / 30 (default) /
  90 / 0 = forever; another value counts as 30), and a day after a file
  that was never sent. **New field**: an older Yap's save drops
  `attachments`, so every save also writes
  `%APPDATA%/yap/chat_attachments.json` (`{version, messages:
  [{conversation, index, ts, files}]}`, removed when there are none), put
  back at the next start (`attachments::restore_from_disk`); so are
  `ocrPages` / `unreadPages`, which a Yap from before them drops from a
  question's files. Never logged; leaves the PC only inside the Chat
  request it's sent with.
- Screen recordings: `%APPDATA%/yap/chat-videos/` — `rec_<16 hex>.mp4` (H.264, with
  your voice as AAC while "Record what I say while recording" is on) and `rec_<16 hex>.json` (its length, size, kind and frames) for each
  (2026-12-12, `recording.rs`); its frames are chat screenshots below, naming it.
  Kept by "Keep recordings" (below), frames and video together; deleted with
  every chat screenshot too (Chats in Delete some of your data, `privacy/reset.rs`). `record_hotkey` (Settings → Shortcuts, default Win+Alt+V
  `kb:alt+win+86`; an older Yap drops it and it comes back as the default),
  `recording_days` ("Keep recordings", 7 / 30 default / 90 / 0 = forever) and
  `recording_dir` ("Where recordings go", "" = this folder; a video made
  elsewhere is named in its `.json`) and `recording_voice` ("Record what I say
  while recording", on: the words in the `.json`'s `said`, your voice in the video's
  sound track; neither on Claude's recordings).
- Chat screenshots: `%APPDATA%/yap/chat-images/` — `img_<16 hex>.png` for each
  screenshot a question carries (Snip to Chat, `snip/images.rs`); `chats.json`
  keeps only its id, size, bytes and source. Deleted with its conversation, after
  "Keep chat screenshots" (30 days by default), and a day after a snip that was
  never sent. Never leaves the PC except inside the Chat request you send;
  never logged. Pictures pasted or dropped into Chat are stored here too (as
  PNGs, `snip/attach.rs`); a question whose screenshot went as its text
  (Windows' OCR, `snip/ocr.rs`) keeps it marked `asText`. A picture Chat
  showed from the web (`chat/pictures.rs`, 2026-10-31) is stored here the
  same way, its answer's `pictures` in `chats.json` (id, size, caption, its
  address and page), kept and deleted like a screenshot. A snip copied or
  saved from the overlay keeps nothing here; a save goes where the Save
  dialog says, in the folder used last (`snip_save_dir`). Beside them,
  `chat-images/thumbs/<id>-<w>x<h>.png` (2026-10-31, `snip/thumbs.rs`): each
  screenshot's thumbnails at the device pixels Chat draws it at, a few sizes
  each, deleted with it (and by the sweep once it's gone); not in Download
  your data, not in Settings' count.
- A Code chat's screenshots as files (18 Nov 2026, `agents/shots.rs`):
  `%APPDATA%/yap/code-shots/` — a folder per Code chat
  (`<chat id>-<its createdTs>/`: a reused id's folder is another chat's)
  holding a copy of each screenshot sent to its Claude Code
  (`shot-<n>.png`, numbered as they came), so Claude can read one or hand
  its path to a helper; the folder is on the chat's runs as `--add-dir`.
  Beside it, `<chat id>-<createdTs>.json` (`{shots: [{n, id}]}`: which
  picture in `chat-images/` each is). A copy goes when its picture does,
  the folder with its chat; all of them with Delete all… and Delete some
  of your data → Chats. Not in Download your data (copies of
  `chat-images/`'s), never logged.
- History: `%APPDATA%/yap/history.json` (local-only; cleared from Settings → Privacy & data → History,
  kept always, 24 hours or not at all). Since 2026-10-29 a new entry has `secs`, how long it was
  spoken for (its audio's length); an older Yap drops it when it saves history, which only leaves
  that entry untimed: the stats below have it already.
- Dictation stats: `%APPDATA%/yap/dictation_stats.json` (2026-10-29, `dictation/stats.rs`) — what
  Home and Insights show, kept whether or not history is: a row a day (`date`, the PC's own;
  `words`, `dictations`, `timed` / `timedWords` / `speakingSecs` for words a minute, `apps` —
  words per app's exe name —, `cleanupWords`, `dictionaryFixes`), `countedTo` (history up to there
  is counted: the first start counts the history already there, a later one what an older Yap
  saved since), `milestone` (the word milestone said last), `returned` / `welcomed` (Home's
  welcome back), `historyKeep` (a copy of the setting). Numbers, dates and app names only, never a
  word said. Clearing history keeps it; Reset app clears it with the other usage stats; Download
  your data has it as `history/dictation-stats.json`. An older Yap never reads or writes it.
- Notes: `%APPDATA%/yap/notes.json` — the AI Notepad store (folders, actions,
  participants, meeting transcripts; a meeting's speaker map, with its
  name cards and the "may be one voice / two people" offers and answers:
  [speakers.md](./speakers.md)). Since 2026-10-25 a note may also keep
  `summaryAi` (Yap's own summary, for "Back to Yap's summary") and
  `summaryRating` (`{up, why, ms}`, the person's 👍 / 👎 — never sent); an
  older Yap on the same data drops both when it saves, never the person's
  summary (`enhancedContent`). Since 2026-10-29 a meeting transcript may
  hold "Your PC was asleep for 12 min" (a line with `asleepMs`, no text,
  `meetings/sleep.rs`); an older Yap's save drops the field, leaving an
  empty "You" line (shown as an empty bubble there; nothing else lost). The built-in Action Plan's `prompt` moves on
  to the recap-and-reasons layout once, when it's still an earlier default
  word for word (`notes::seed_missing_builtins`: no field renamed or
  removed).
- Chats: `%APPDATA%/yap/chats.json` — AI Chat conversations (`chat/chats.rs`),
  never an **incognito chat** (2026-11-15, `chat/incognito.rs`: kept in
  memory only — the save leaves it out, a read never makes one — and its
  pictures in `chat-images/` deleted when it ends or Yap quits),
  and since 2026-10-25 meetings' Ask threads: conversations with `note`
  (the note's id; Chat leaves them out, deleted with the note) whose
  answers may be `plain` (`chat/note_chats.rs`). An older Yap's save drops
  `note`: the thread is then an ordinary chat in Chat, its messages kept.
  An archived conversation has `archivedTs` (when; 2026-10-25, written only when
  set — a Yap from before keeps the conversation and drops the field on
  its next save, so it shows in the list again); auto-archive
  (`chat_archive_days`, `chat/auto_archive.rs`) sets the same field, in one
  write per run, and leaves `updatedTs` as it was. An answer may keep
  `tokens` (`{prompt, answer, perSecond?}`, 2026-10-25: its last model
  call's counts, for Chat's context ring); an older Yap's save drops it,
  and the ring estimates instead. An answer Yap's free web sources couldn't
  give may keep `browserSearch` (`{query, url, engine}`, 2026-11-01,
  `web/sources.rs`: the "Search in your browser" button); an older Yap's
  save drops it, and the button with it. An answer thought through (Chat's Think,
  2026-10-29, `chat/think.rs`) keeps `thinking` (`{text?, ms}`: the model's
  thinking when it sent it, and how long); a source may be `screen: true`
  (the window's text the Voice Assistant read on this PC); a question's
  screenshot may have `source: "window"` (the window in front). New fields
  only: an older Yap's save drops `thinking` (the answer stays) and
  `screen` (the chip then opens nothing). A long conversation (or Ask thread) may
  keep `summary` (2026-10-25, `chat/compact.rs`: `{text, upto, after,
  model?, ts}` — what its messages before `upto` said, the count when it
  was written, the model that wrote it), written only when there is one.
  **A cache**: the messages all stay; an older Yap sharing the folder drops
  the field on its next save (harmless — the next long turn writes it
  again), and a summary covering more messages than there are is never
  used (`Conversation::usable_summary`). An answer that made or changed a
  **document beside the chat** (2026-10-30, `chat/documents.rs`) keeps
  `documents` (`[{id, title}]`: the note and its title when written; the
  pill under the answer, and which documents the conversation has for the
  next question's context), written only when there are some. **New field
  only**: an older Yap's save drops it — the pill goes and the model is no
  longer told the chat's documents, while the document itself stays an
  ordinary note in Notes (folder "Chat documents", `source` "chat"). Nothing
  about documents goes in notes.json beyond the note itself; what the model
  last saw of each is kept in memory (after a restart, the newest Chat
  version in `note-versions/`). An answer that **shared files into the
  conversation** (2026-11-08, `share_files`, `chat/shares.rs`) keeps `files`
  — a share a call, `[{caption?, items: [{name, path, folder, kind, bytes,
  id?, w?, h?, pages?, imageUrl?, page?}], morePictures?, moreFiles?}]`: a
  picture's copy in `chat-images/` by its `id` (kept and deleted like a
  screenshot), any other file only its path and facts, never its contents
  (a card's preview is read from the file when it's unfolded) —, and so does
  an agent's report marker (the pictures and new files its turn made),
  written only when there are some. **New field**: an older Yap's save
  drops it, so every save of chats.json also writes the shares to
  `%APPDATA%/yap/chat_files.json` (`{version, messages: [{conversation,
  index, ts, files}]}`, removed when there are none), which no older Yap
  touches; the next start puts back any share a message lost
  (`shares::restore_from_disk`: the same conversation, place and time).
  Rewritten with chats.json, it goes with the chats in Delete some of your
  data and Reset app. Its picture a sweep took (an older Yap's, which
  doesn't know them) shows as its file's card.
- **A conversation's other versions** (2026-11-15, Edit, and Retry's from 15–16 Nov:
  `chat/chats/branches.rs`, [chat-and-assistant.md](./chat-and-assistant.md#edit-and-versions-2026-11-15))
  keep `branches` on the conversation — `[{at, shown, ts?, others: [{n,
  messages, forks?, summary?}]}]`, the forks along the branch shown, which is
  `messages` — written only when there are some. **New field**: an older
  Yap reads and keeps the branch shown, and its save drops `branches`; so
  every save of chats.json also writes them to
  `%APPDATA%/yap/chat_branches.json` (`{version, conversations: [{id,
  forks}]}`, removed when there are none), which no older Yap touches; the
  next start puts back each fork that still fits a conversation with none
  (its shown branch's first message there at its time). It goes with the
  chats in Delete some of your data and Reset app.
- **`%APPDATA%/yap/chat_feedback.json`** (16 Nov 2026 only): the 👍 / 👎 given
  on answers the day Yap had them, and their copy for an older Yap's save.
  Taken out the same day: never written or read again, never deleted but
  with the chats in Delete some of your data and Reset app, and in Download
  your data as it was left (`chats/feedback.json`). A message's `feedback`
  in chats.json is read past and dropped at its next save.
- **A pinned chapter** (16 Nov 2026, Pin as chapter under an answer:
  `chat_chapter_pin`) is the answer's `chapter` with `pinned: true`
  (`{title, summary?, pinned?}`); an older Yap's save drops `pinned` (the
  chapter stays, drawn above the question as a model's).
- What a chat made (15 Nov 2026, `chat/made.rs`): `%APPDATA%/yap/chat-made/` —
  a folder per conversation (`<chat id>/`) with its `made.json` (`{version,
  created, items: [{id, kind, title, format, after: {index, ts}, at,
  outside?, bytes}]}`: `created` the conversation's `createdTs`, so a
  reused id's folder is another chat's; fields a later Yap adds are kept
  as they are; a page's `versions: [{n, at, bytes, after, title}]`) and
  each visual's code (`v_<16 hex>.svg` / `.html`) and each kept page's
  versions (`pg_<16 hex>.v<n>.html`, `chat/made/pages.rs`); never
  in chats.json, so an older Yap's save can't drop it. `chat-made/lib/`
  keeps the chart libraries a visual loaded (Chart.js, D3: checked against
  their pinned SHA-256). Deleted with its chat, and whole with the chats
  in Delete some of your data and Reset app; in Download your data as
  `chat-made/<chat>/…`.
- The Chat document panel's width: the main window's `localStorage`
  (`yapChatDocWidth`, px), a convenience of that window, never config.json.
- Model lists: `%APPDATA%/yap/model_catalog.json` — each keyed AI provider's
  chat models as it last listed them (id, name, created, context, tools,
  first seen), when, and why the last check failed (`ai/model_catalog.rs`).
  Never a key. Safe to delete (the curated lists show until the next check).
- Your Claude plan's newest models: `%APPDATA%/yap/claude_plan_models.json`
  — each family's newest full id as Claude Code last named it, the Claude
  Code version asked and when (`ai/claude_plan/newest.rs`). A cache: safe to
  delete (asked again).
- Network receipts: `%APPDATA%/yap/connections.json` — every connection Yap
  made in the last 7 days, folded per purpose, feature and host within 10
  minutes (when, the host — never a path, query, header or body —, the
  purpose label, the feature, this PC / your network / internet, the
  count, failures, the last status, bytes sent and received), ≤ 4,000
  entries (`privacy/net.rs`, [privacy-receipts.md](./privacy-receipts.md)). Never
  content or a key. Cleared from Settings → Privacy & data → Network
  connections, and by Delete some of your data's Network receipts (and Reset
  app); safe to delete.
- Updates: `%APPDATA%/yap/updates.json` — which update was announced (and when),
  the last check time, and the restart marker (`updates.rs`).
- Sign in with ChatGPT: `%APPDATA%/yap/chatgpt.json` (2026-11-01,
  `ai/chatgpt.rs`) — this PC's host id (`urn:uuid:…`), the registration
  OpenAI issued Yap (`clientId`), the account's opaque id, email and name,
  the scopes granted, whether it's signed in and whether "You're using your
  ChatGPT plan" was seen. Nothing secret: the tokens are in Windows
  Credential Manager (`yap-chatgpt[-2…6]`), removed by Sign out and by the
  uninstaller's "Delete the application data". It stays through Delete some
  of your data and Reset app, like the account sign-in.
- Your Claude plan's chats: `%APPDATA%/yap/claude_sessions.json` (2026-11-07,
  `ai/claude_plan/sessions.rs`) — each Chat conversation's Claude Code
  session id, its `createdTs`, how many of its messages the session has seen,
  and the model it last ran on. Nothing secret (Claude Code keeps its own
  sign-in). It goes with Chats in Delete some of your data, and comes in
  Download your data (`chats/claude_sessions.json`). Claude Code keeps the
  sessions themselves in its own config folder (`CLAUDE_CONFIG_DIR`, else
  `~/.claude`), never Yap's: each chat session's transcript as
  `projects/<the working folder, encoded>/<session id>.jsonl`
  (`ai/claude_code/transcripts.rs`). **Yap deletes that copy with the
  chat**: Chat's delete, Delete some of your data → Chats and Reset app
  delete the transcripts of the sessions `claude_sessions.json` names (and a
  session a conversation moved on from, as soon as it's replaced), only
  where Claude Code files Yap's own `claude\chat\` folder — never another
  project's (an agent's sessions are the person's own, in their folders).
  One-shot calls run with `--no-session-persistence`, so they leave none,
  and so does an incognito chat's session (2026-11-15): kept in memory
  while Yap runs (`Kept::unsaved`), never in `claude_sessions.json`.
- Your Claude plan's working folders: `<data>/claude/` — two empty folders
  the plan's runs work in, `claude\chat\` (Chat turns) and `claude\ask\`
  (one-shot calls), so no project's settings, CLAUDE.md or MCP servers are
  in them; Yap writes nothing into them. They stay through Delete some of
  your data and Reset app (Yap's own bookkeeping, `privacy/reset.rs`
  `STAYS`).
- **Yap Code** (2026-11-07, `agents/store.rs`, [yap-code.md](./yap-code.md)):
  `jobs.json`, `jobs/` and `job_folders.json` until the same day, moved to
  these names once, before anything reads them, each only when its new name
  isn't taken (`agents::moved`, [yap-code.md](./yap-code.md#names)).
  `%APPDATA%/yap/agents.json` — every agent Chat started (its conversation and the
  message that asked, typed or by voice, the folder's name and path, the
  brief, model, effort, mode, how it pays, Claude Code's session id, status
  and times, the files it changed, the commands it ran, what it wasn't
  allowed to do, its final words, its cost so far — Claude Code's estimate —,
  a problem, whether it was a plan or asks something, reported and swept
  (`undone` and `noBackups` from an older Yap are ignored); each
  turn's to-do list, `todos`, and what it used, `usage` — its tokens, its
  context's fill against the model's window, an estimate of its cost while
  Claude Code hasn't priced it: 2026-11-08, `agents/usage.rs`, new fields of
  the turn's own that an older Yap drops on its save, so the turn then shows
  no numbers and its log's list); why Chat sized each turn so (`sizing`, a
  few words, the Agent panel's ▸) and whether the agent's latest model or
  effort was Chat's pick (`sized`, left out while false: Continue keeps it)
  — 2026-11-08, `agents/sizing.rs`, harmless to lose on an older Yap's save
  (no reason shown; a Continue then takes Settings'); a plan nobody acted on, set aside once a
  newer turn began in its chat (`planUnused`, "Plan not used": the turn's,
  and the agent's for its latest turn) and an Agent panel row dismissed
  (`dismissed`, the turn's) — 2026-11-08, flags left out while false, whose
  loss on an older Yap's save is harmless: at the next start
  `store::migrate` sets aside again every plan still waiting that isn't its
  chat's latest turn, and a dismissed row just shows again; a turn the person's own message started in a Code chat that works
  directly (`direct`, the turn's, 2026-11-11, left out while false), and the
  screenshots that message came with (`shots`, the turn's, 2026-11-12: their
  ids in `chat-images/`, left out when none; lost on an older Yap's save, a
  turn still waiting starts without its pictures); a turn
  whose
  report waits for the next one's (`reportHeld`, the turn's, 2026-11-11: a
  request came while it worked, so one report covers both; left out while
  false, and lost on an older Yap's save that turn is just left out of the
  report); each
  chat's Mode chip (`modes`), each Code chat's folder (`codeChats`:
  conversation id → `{path, ts}`, yap-code.md "Code chats") and the one-time Bypass OK
  (`bypassConfirmed`); and `%APPDATA%/yap/agents/`, a folder per agent:
  `log.jsonl` (its `yap-agent` events: its steps, words, diffs and what its commands printed; appended line by line, at most 5,000
  lines: full, its oldest turns go, its helpers' rows kept — 18 Nov 2026, yap-code.md "agents/<id>/log.jsonl"), `log.base`
  (how many lines those cuts took: its lines' numbers count on), `pictures/` (the pictures its steps came back with, as PNGs, at
  most 120; yap-code.md "A step's pictures"), `words/<n>.md` (turn `n`'s
  final words whole when they're longer than the 8,000 characters
  agents.json keeps, 200,000 at most; 17 Nov 2026, yap-code.md "An agent's
  words, whole": kept when the log goes), `session.json` (an agent on Yap's
  own harness: its conversation with its model, the model's encrypted
  reasoning with it, never a picture's bytes; 19 Dec 2026, yap-code.md
  "Yap's own harness for other models": swept with the log), `snapshots/<turn>/`
  (the files a harness turn changed, as they were before it, for Rewind;
  `index.json` + copies), `commands/<n>.sh` (a harness command's bash
  line as a script, when it ran in Git Bash). No `backup/` since 16 Nov 2026
  (an older Yap's is deleted at start): files go back through Claude Code's
  own checkpoints (yap-code.md "Rewind's files"). An agent's log and pictures go 7 days after it ended (its record
  stays, `swept`); an agent still live when Yap starts is marked interrupted.
  `%APPDATA%/yap/workspaces.json` (`agents/workspaces.rs`) — the folders agents may
  work in: name, path, an optional cap on the mode, when added.
  `%APPDATA%/yap/code_menu.json` (`agents/menu.rs`, 17 Nov 2026) — a Code chat's +
  menu: per workspace, what Claude Code offers there (its slash commands and
  skills with their lines, its MCP servers, its plugins; from a run's init or a
  look), and per chat the folders it added (`--add-dir`), the servers it
  switched off and its `/clear`s (where the thread's divider goes, the agents
  set aside: `agents/slash.rs`) and its compactions while the person was away
  (`compacts`: where the thread's line goes, when, the sizes, Claude Code's
  summary up to 20,000 characters: `agents/away.rs`).
  `%APPDATA%/yap/code_links.json` (`agents/linked.rs`, 7 Dec 2026) — Code chats
  that work together: which chat started which side chat (`started`), the side
  chats a chat's Claude proposed (`proposals`: their cards, started or
  dismissed) and what waits to go to a chat's Claude (`inbox`: a side chat's
  report, another chat's message). The messages themselves are the chats' own
  in chats.json (`kind` `chatBrief`, `chatEvent`). Also the side chats' own
  engines (`engines`) and the threads marked resolved (`resolved`: when, 28 Dec
  2026, `agents/threads.rs`).
  `%APPDATA%/yap/code-memory/<workspace>-<hash>/` (`agents/workspace_memory.rs`,
  28 Dec 2026) — a workspace's memory, shared by its Code chats and threads:
  `MEMORY.md` (an index, a line a file) and a Markdown file a subject, 4 KB and 40
  files at most. Reset deletes it. The setting that makes a Code chat coordinate
  is `agentsCoordinate` (on by default).
  `%APPDATA%/yap/code_worktrees.json` (`agents/worktrees.rs`, 10 Dec 2026) — each
  side chat's own git worktree: the chat, where it works, the worktree's folder,
  its branch, what it was cut from (a branch and its commit) and its workspace.
  The worktrees themselves are folders in the person's repository
  (`.claude/worktrees/<name>`): they stay when this file goes.
  `%APPDATA%/yap/pr_watch.json` (`agents/prs/watch.rs`, 10 Dec 2026) — Auto-fix:
  the pull requests Code chats watch (the chat, `owner/repo` and number, its
  link and title, when it was switched on, the person's GitHub login, what
  Claude was last told — the commit and failing checks, a conflict, the
  comments read — and why a watch ended).
  `%APPDATA%/yap/page_folders.json` (`chat/pages/files.rs`, 12 Dec 2026) — the
  folders of HTML pages a Code chat's Claude opened beside the chat, each with
  its address's token and when it was last opened (30 days, 100 at most), so an
  open tab loads again after a restart; it goes with Yap Code in Delete some of
  your data (not in Download your data: folder paths only). Files of
  their own, never fields in chats.json (an older Yap drops fields it doesn't
  know). All of them go with **Yap Code** in Delete some of your data (running agents
  stopped first; the files the agents changed stay) and come in Download your
  data. Nothing secret.
- **Claude Code's run files**: `%TEMP%\yap-claude\<id>-<tag>\` — a run's
  `settings.json` (its hooks), `mcp.json` (Yap's run endpoint; the run's key
  named as `${YAP_RUN_KEY}`, never written: it's only in the run's
  environment), its system prompt and `yap-owner` (the Yap that made it: its
  process id and when it started), removed when the session ends. Not in
  the data folder. A crash can leave a run's folder behind: at the next
  start Yap removes those whose Yap isn't running
  (`session::sweep_run_folders`; one with no owner once it's a day old),
  only folders named as Yap names them — never another running Yap's, never
  anything else in `%TEMP%`.
- **Markdown files** opened in Yap (2026-11-07, `notes/md_file.rs`) stay where
  they are: Yap reads and writes the file itself, never a copy in the data
  folder. Its window's Preview / Source choice is the page's `localStorage`
  (`yap.doc.view`).
- Calendar: `%APPDATA%/yap/calendar.json` — connected calendars (name, kind,
  last sync, error), meetings from 12 h ago to 7 days ahead, answered reminders,
  the nudge, and meetings' pre-meeting briefs (`briefs`, by event key, until
  2 days after the meeting, ≤ 40: their lines, sources — note and memory ids,
  titles, dates — and a fingerprint), and since 2026-10-25 **busy time of
  your own** (`busy`: events nobody else is on, over the same window, only
  for Chat's calendar tool; an older Yap's save drops it until the next
  sync), and since 2026-10-29 each meeting's **join codes** (`codes`:
  "meet:abc-defg-hij", "zoom:81234567890"…, to match a call by the code its
  window shows; an older Yap's save drops them until the next sync, and
  calls match by time and service meanwhile), and since 2026-10-31 each
  connection's `own` (the domains of the addresses its meetings list as
  you, so the folder rules by company leave the person's own company out;
  an older Yap's save drops them until the next sync) (`calendar.rs`). Chats' answers may cite calendar meetings
  (`chats.json` sources with `event`, `field: "calendar"`; an older Yap's
  save drops `event`, and such a pill then shows as plain "[1]"). Never a token or a link: those are Credential
  Manager generic credentials `yap-calendar-<1-8>.com.yap.dictation` (Local
  persistence; portable adds a data-dir hash), deleted on Disconnect and, for
  an installed copy, by the uninstaller's "Delete the application data".
- Dictionary usage: `%APPDATA%/yap/dictionary_usage.json` — each dictionary
  word's use count and last use, which orders the Whisper vocabulary prompt
  (`dictionary/usage.rs`) and the Dictionary view's "Most used" sort.
  Safe to delete (the order falls back to the list's).
- The Dictionary view's sort: the main window's `localStorage`
  (`yap.dictionarySort`), a convenience of that window, never config.json.
- Hints: `%APPDATA%/yap/hints.json` — how often each push-to-talk coaching hint
  showed (`tap`, `longHold`, `chord` — "Hold only {key}" —, `longDictation`
  — "Try meeting notes", once ever), when the last did, and whether
  double-tap has been used (`dictation/coaching.rs`); since 2026-10-29 the
  notepad's first-meeting coach marks too (`notepadNotes`,
  `notepadCatchUp`: `meetings/coach_marks.rs`). An older Yap reads the file
  and drops those two fields when it next saves a hint, which is harmless:
  the marks only ever show in a first meeting, and once a meeting has talk
  in it no later one is a first. Also since then
  the feature tips shown (`features`: kind → when, once each,
  `dictation/tips.rs`), the Yap bar's first-use pointers shown (`pointers`:
  "idle" / "recording" → when, `bar/pointer.rs`) and whether a dictation has
  ever finished (`dictated`). An older Yap keeps the file's own counts but
  drops these three when it next saves a hint: a feature tip or a pointer
  may then show once more (the pointers never once a dictation is in the
  history).
- Getting started: `%APPDATA%/yap/onboarding.json` (2026-10-29,
  `shell/guide.rs`) — the first-run setup's calendar step answered
  (`calendarStep`: "connected" | "skipped"; never shown again either way),
  the typing test's numbers (`typingWpm`, `speakingWpm`, `typingAt`: words a
  minute, nothing typed or said), and the "Set up meeting notes" checklist
  dismissed (`checklistDismissed`). A file of its own: an older Yap never
  reads or writes it. Safe to delete (the calendar step and the checklist
  come back, the typing test is forgotten). Reset app keeps it with Yap's
  own records.
- Call apps: `%APPDATA%/yap/call_apps.json` (2026-10-29,
  `calls/meeting_detect/auto_offer.rs`) — how many meetings were recorded
  from each call app's calls and the apps already asked "Start notes
  automatically for Teams calls?": `{recorded: {teams: 3}, offered:
  ["teams"]}`. Counts only. A file of its own: an older Yap never reads or
  writes it. Safe to delete (the counting starts again; an app may be asked
  again). Reset app keeps it (an answer to an offer).
- Quick note tabs: `%APPDATA%/yap/quick_note_tabs.json` (2026-10-29) —
  `{tabs: [note ids, in order], active: id | null}`, the quick notes open
  as tabs in the quick note's window (`notes/quick_note/tabs.rs`): read at
  the first open, written after every change the page makes (at most 20,
  ids only — the notes are in notes.json). A file of its own, so an older
  Yap never reads or saves it; deleting it closes the tabs and loses
  nothing else. Reset app clears it with the notes (`tabs::reset`). The quick note's "Not now" on its offer of the bar button
  is that window's `localStorage` (`yap.quickNote.barOfferDismissed`).
- Mic tips: `%APPDATA%/yap/mic_tips.json` (2026-10-29,
  `dictation/mic_tips.rs`) — how often each mic-quality tip ("Yap didn't
  hear you clearly": quiet, noisy, clipped, a Bluetooth headset in its call
  profile) showed and when, and when the last did: `{quiet: {shown, lastAt},
  …, lastShownAt}`. Counts only. A file of its own: an older Yap never reads
  or writes it. Safe to delete (each tip may show again).
- Quieted apps: `%APPDATA%/yap/quieted_apps.json` — only while a dictation
  has other apps silenced or Yap's voice has them turned down (each
  session's id, exe, level before and the level Yap set: `{id, exe, before,
  setTo, at}`, the same rows since 2026-10-17), so a Yap that crashed with
  them down brings them back at its next start (`dictation/other_apps.rs`,
  shared by `mute.rs` and `voice/duck.rs`); gone again once they're back.
- Word suggestions: `%APPDATA%/yap/word_suggestions.json` — when Yap last
  offered a word for the dictionary, per "heard→term" pair your "Not now"
  count and "Don't suggest this", and the words you removed from the
  dictionary (`removed`, never suggested again) (`dictionary/learn.rs`). Never the
  field text it read. Delete some of your data's Dictionary suggestions (and
  Reset app) deletes it (`learn::forget_all`): a word may be offered again.
- Snippet suggestions: `%APPDATA%/yap/snippet_suggestions.json` — "Type
  that often? Save it as a snippet" (`dictionary/snippet_offer.rs`): whether
  it's off ("Don't suggest this again", or the Dictionary view's switch),
  when Yap last offered one, the phrases offered and answered, and the
  phrases typed right after a dictation in the last week — fingerprints of
  their words and when, never the text (dictated phrases are counted from
  `history.json`). Dictionary suggestions (Delete some of your data, Reset
  app) forget the phrases, the answers and the last offer; the switch stays
  (`snippet_offer::forget_noted`).
- Writing samples: `%APPDATA%/yap/writing_samples.json` (2026-10-29,
  `ai/writing_samples.rs`, Settings → Commands → Writing samples) —
  `{samples: [{id, text, kind, addedMs}]}`: things the person wrote, so
  rewrites sound like them (`kind`: "" any app, "email", "chat",
  "documents"; at most 12, each at most 1,500 characters). The person's own text: a file of its
  own, never config.json, so an older Yap never reads or writes it (it simply
  rewrites without them); fields a newer Yap adds are kept when this one
  saves. An unreadable one is set aside, never written over. Never logged
  (counts only). Sent only inside a rewrite or a rewording transform, to the
  model that call uses (never with AI cleanup). Reset app keeps it (like the dictionary); Download your data
  has it (`writing_samples.json`).
- Answer styles: `%APPDATA%/yap/chat_styles.json` (2026-11-15,
  `chat/styles.rs`, Chat's Style chip and "Create & edit styles…") —
  `{styles: [{id, name, instructions, from, createdMs}], chats: {"<conversation
  id>": "<style id>"}, last}`: the person's own styles (at most 30; a name
  at most 40 characters, instructions at most 1,200; `from` "description"
  or "sample", never the sample itself), each chat's pick (Normal: none)
  and the last one picked (a new chat starts with it). A file of its own,
  never config.json or chats.json, so an older Yap never reads or writes it;
  fields a newer Yap adds are kept. A deleted chat's pick goes with it (and
  Delete some of your data → Chats, Reset app: every pick; the styles stay,
  as settings do); a deleted style's chats go back to Normal. Download your
  data has it (`chats/chat_styles.json`). Never logged (counts only).
- Projects: `%APPDATA%/yap/projects.json` (2026-11-15, `chat/projects.rs`,
  Chat's Projects) — `{projects: [{id, name, description, instructions,
  files: [{id, name, kind, bytes, tokens, pages?, ocrPages?, unreadPages?,
  addedMs}], createdMs,
  updatedMs}], chats: {"<conversation id>": "<project id>"}}`: the person's
  projects (at most 100; a name at most 60 characters, what it's for 300,
  instructions 8,000; at most 50 files each) and which chat is in which.
  Each file's copy and its text (as read: `chat/attachments.rs` `read`) are
  in `%APPDATA%/yap/projects/<project id>/` (`<file id>/<name>`,
  `<file id>.txt`), deleted with the file or the project. A file of its own,
  never chats.json, so an older Yap never reads or writes it; fields a newer
  Yap adds are kept. A deleted chat leaves its project (and Delete some of
  your data → Chats, Reset app: every chat leaves; the projects and their
  files stay, as settings do). Download your data has projects.json
  (`chats/projects.json`; the files stay in `projects/`). Never logged
  (counts, sizes and tokens only).
- Language nudges: `%APPDATA%/yap/language_nudges.json` — when Yap last
  offered to add a language to My languages, and per language your "Not now"
  count and "Don't ask about it" (`dictation/languages/nudge.rs`). Codes only.
- Memory: `%APPDATA%/yap/memory.json` — what Yap remembers about the person
  (Profile, Preferences, People, Projects, Topics: each a title, a summary,
  facts, where it came from, when), how far each chat has been read for it,
  the chats waiting to be read (across a quit) and the meetings read
  (`memory.rs`). Changed only as changes (Undo in the app); cleared from
  Settings → Memory, exported there as a .zip of Markdown. Sent with questions
  to the AI model the person uses, never to Yap.
- **Download your data, Delete some of your data and Reset app**
  (2026-10-29, by kind 2026-10-31; Settings → Privacy & data → Your data;
  [privacy-receipts.md](./privacy-receipts.md)): one .zip of the history,
  notes and meetings (and each note's earlier versions), chats, tasks,
  memory, the dictionary and settings without keys (the audio and
  screenshots with a tick box), never uploaded; a tick box per **kind** of
  data — dictation history (and its audio), dictation audio, dictation
  stats; meetings (their audio, summaries, tasks, Ask threads, versions),
  other notes (quick notes and Chat's documents too; and the quick note's
  tabs), tasks added on their own; chats (and screenshots), memory;
  dictionary suggestions; AI usage counts, network receipts, the search
  index, logs —, each deleted through its store's own module; and "Clear
  everything and keep my settings": every kind at once. A store several
  kinds share (notes.json, tasks.json, chats.json, note-versions/,
  note_pins.json) goes whole only when they all go, else only their part;
  memory forgets what it read of chats and meetings that went, the search
  index drops their vectors, the pre-meeting briefs (calendar.json's
  `briefs`) go with notes, meetings or memory. config.json,
  `dictionary_usage.json`, Skills, meeting folder rules, writing samples,
  the models, the account, calendars and paired phones, and Yap's own
  records stay. **Every file this page names is changed by exactly the
  kinds that own it, or stays** (`privacy/reset.rs` `KINDS` / `STAYS`; unit
  tests read this page): a new store put here has to be decided there too.
- All of the above (plus config) write atomically and quarantine a corrupt file
  on load rather than crashing (`config::atomic_write`/`quarantine_corrupt`;
  config.json its own way, above), and **never write over a file they
  couldn't read** (another program holding it, Windows refusing, a cloud
  file offline): see [A file Yap couldn't read](#a-file-yap-couldnt-read)
  below. Each write has a temp file of its own
  (`<name>.<pid>-<n>.tmp`, renamed over the file, tried again for ~100 ms
  while another program holds it): until 2026-10-23 every write of a file
  shared `<name>.tmp`, so two at once could rename a half-written file into
  place. The app icons' cache writes the same way. A crash mid-write leaves
  its temp file behind, which nothing replaces any more, so **start-up
  sweeps them** (`config::sweep_temp_files`, on a thread of its own,
  2026-10-24): in the data folder, `icons/`, `llm/` and each meeting's
  `meeting-audio/` folder, only Yap's own names — `<file>.<pid>-<n>.tmp`,
  and a store's `<stem>.tmp` of before 2026-10-23 (`OLD_TEMP_STEMS`) — and
  only files over 10 minutes old (a dev build beside the installed one
  writes the same folder); anything else is never touched.
- **A write that fails is said, and nothing is lost** (`shell/saving.rs`,
  2026-10-24; until then it was a warning in the log while the page said
  it saved). Every store writes through its `Saver` (`notes::SAVER`,
  `history::SAVER`…): a failed write — the disk full, another program
  holding the file during the rename, a read-only file — leaves the store's
  data in memory, marked unsaved, and its next save writes all of it (each
  store writes its whole state every time); quitting tries once more
  (`saving::flush`). The person is told once, in plain words: "Couldn't save
  your note: the disk is full." (`SaveError`; `Reason` tells a full disk, a
  file another program holds — Windows reports that as access denied on a
  file that isn't read-only —, a read-only file and a folder Yap can't write
  apart). A command that changed the store (a note's edit, a folder, an
  action, a chat's rename or delete, memory's edits, Clear history, a
  history entry's delete) returns it as its error (each store's `saved()`),
  and the page shows it with **Try again** (`saves_retry` → every unsaved
  store written again; `desktop/src/lib/notices/saveErrors.js`, frontend.md); a save that
  failed by itself (history after a dictation, memory learning, calendar
  sync, usage and dictionary counts, call-prompt counts, word suggestions)
  is said by one alert through the notice policy (kind `saveFailed`,
  [notices.md](./notices.md)), 1.5 s later unless a command said it, naming
  the first store and whether others failed too, with Try again — and not
  again for that store until a save of it worked. The local API and the
  chat's note tools answer an AI app or model with the failure too, so
  neither says it saved. Caches (`model_catalog.json`, `stt_speed.json`,
  `updates.json`, `hints.json`, `onboarding.json`, `quieted_apps.json`, `quick_note_tabs.json`,
  `connections.json` — written through `saving.rs` since 2026-10-30) are only logged. The
  log names the store and the error's kind, never what it holds.
  **Since 2026-10-25**: notes.json is written **off its lock** (a snapshot
  taken under it, written after, `saving::Ordered`: one write at a time,
  never an older snapshot over a newer one); meeting audio's own `.json`
  files go through a `Saver` of their own (`Saver::write_each`: a store in
  several files, unsaved while any failed); `tasks.json`, `skills.json` and `routines.json` have one; the
  summary an action writes (`note_enhance`, the action plan at a meeting's
  end) and `calendar_add_link` / `calendar_disconnect` check their save and
  return the failure (the page treats the change as made, with Try again;
  the action plan's job ends done and the notice says it).
- Logs: `%APPDATA%/yap/logs/` — `yap.log.<date>`, a file a day (UTC),
  at `info` (Debug mode raises Yap's own lines to `debug`), never a word
  dictated or a key (`shell/logging.rs`, `privacy/log_privacy.rs`). Report
  a problem includes the last 3 days', scrubbed. Delete some of your data's
  Logs (and Reset app) deletes them all but the one being written, which is
  emptied and carries on (`logging::clear`).
- App icons: `%APPDATA%/yap/icons/` — `<app>.png` per installed call app and
  `sources.json` (what each was made from); a cache, rebuilt whenever it's
  missing, stale or unreadable (`calls/app_icons.rs`).
- Local API bridge discovery: `~/.yap/cli-bridge.json` (fixed path, NOT the
  data dir; written while the app runs, deleted on exit — see `integrations/bridge.rs` +
  `docs/local-api.md`).
- AI apps' own config files (Settings → AI apps (MCP) → Add to …): Yap only adds or
  removes its `yap` entry, keeps the original as `<file>.bak` the first time,
  and never edits a file that isn't plain JSON (`integrations/mcp_clients.rs`).
- Connectors (preview, 2026-11-08; [integrations.md](./integrations.md#connectors-preview)),
  only while `connectors_preview` is on:
  - `%APPDATA%/yap/connectors.json` (`integrations/connectors/store.rs`) —
    `{version, connectors: [{id, slug, name, enabled, origin, transport, auth,
    where, tools, added, timeoutSecs}]}`: each connector (`c1`…`c24`, the
    lowest free id), how it's reached (`remote`: `url`, `fallbackSse`, `sse`,
    header *names*; `local`: the command as given, its `resolved` full path,
    `args`, variables — a plain one's value, a secret's name only — and
    `approved`, the fingerprint of the command line the person saw), how it
    signs in (`auth.kind`: `none` | `bearer` | `header` | `oauth`), where Yap
    may use it, and each tool's setting (`allow` | `ask` | `off`) with the
    hash of the definition it was set for. A browser sign-in (`oauth.rs`,
    2026-11-08) adds to `auth`: `issuer` (the authorization server the
    resource named), `resource` (what the tokens are for), `client` (`{kind:
    own | catalog | cimd | dcr, clientId}`: the client it used), `scopes`
    (asked for and granted), `signedIn`, `expired`, `wants` (scopes a server
    asked for since: the next sign-in's step-up), `server` (the authorization
    server's endpoints as discovered: authorize, token, revocation,
    registration, whether it sends `iss`, its client-authentication methods),
    `registration` (the dynamic registration Yap made, for that issuer only:
    `{issuer, clientId, authMethod, redirectUris, registered}`) and `own`
    (`{clientId}`: the person's own client). `origin` says where it came
    from (`{kind: "custom"}`; `{kind: "catalog", catalog, catalogVersion}`
    for one added from Discover's bundled catalogue; `{kind: "import", from:
    "claude-desktop" | "paste"}`), and `lastUsed` (unix seconds) when one
    of its tools was last called, saved at most once a minute (Settings'
    "Last used"; 2026-11-08). Never a token or a secret.
    Fields this build doesn't know are kept on its save (a newer Yap's).
    Settings: it stays through Delete some of your data and Reset app, all
    but its browser sign-ins' part (`signedIn`, the scopes, `wants`), which
    goes with **Connector sign-ins** (`privacy/reset.rs`, Connectors wave 8:
    the registration and the person's own client stay). Download your data
    has an allow-list of it as `connectors/connectors.json`, Report a
    problem only counts. Those three go by what's stored, whatever
    `connectors_preview` says now (the preview tried, then turned off:
    Reset app still ends the sign-ins). Through `saving.rs` ("your connectors").
  - `%APPDATA%/yap/connector_tools.json` (`cache.rs`) — `{version, listings:
    {c3: {listedAt, ttlMs, server, tools, truncated}}}`: each connector's tools
    as last listed (name, title, the description capped at 1,000
    characters, the input schema made safe for every provider, annotations,
    kind, hash, tokens, a flag or the reason it's skipped). A cache: rebuilt at
    the next listing, a failed save only logged (`Saver::quiet`). It stays
    through Delete some of your data and Reset app, with the connectors.
  - `%APPDATA%/yap/connector_chats.json` (`integrations/connectors/chats.rs`,
    wave 6) — `{version, chats: {"12": {off: ["c2"]}}}`: the connectors each
    Chat conversation switched off in its + menu (Connectors ▸), by its id;
    a chat that switched none off has no entry, so a connector added later
    is on everywhere. Ids only, never a name, and never a field in
    chats.json. Gone with its chat (`chat_delete`, Delete some of your
    data's Chats — even with the preview off), with its connector (the id
    taken out of every chat), and whole with Chats and Reset app; no file
    when nothing's off. Fields this build doesn't know are kept. Through
    `saving.rs` ("your chats' connectors").
  - `%APPDATA%/yap/connectors/` — `c<N>/`, a program connector's working
    folder (empty to start with; what the program writes there is its own),
    and `c<N>.refresh.lock` while a sign-in's refresh (or sign-out) runs: one
    at a time across the Yaps that share this folder (`refresh.rs`; it holds
    the owner's pid, and a gone Yap's is taken back).
  - Its secrets — a link's token and header values, a program's secret
    variables, a browser sign-in's tokens (`grant`: the access and refresh
    tokens, when they run out and were issued, the scopes granted, and the
    issuer, resource and client they're bound to) and a client's secret (a
    registration's, the person's own client's) — are one JSON value per
    connector in Windows Credential Manager,
    `yap-connector-c<N>-<part>.com.yap.dictation` (parts `-1`…`-8`, 1,100
    characters each; a portable Yap adds a hash of its data folder), never in
    a file; removed with the connector (a sign-in revoked first) and by the
    uninstaller's "Delete the application data" (all 24 × 8 names, by
    `CredDeleteW`). Signing out removes the tokens and keeps the client's
    secret; so do Delete some of your data's Connector sign-ins and Reset
    app, for every connector at once (a pasted token, headers and secret
    variables stay: keys the person gave on purpose). Download your data
    never reads them. A test run
    (`YAP_E2E=1`) keeps them in `connector-secrets.e2e.json` in its own data
    folder instead.
- Account session: a Windows Credential Manager generic credential
  (`yap-account.com.yap.dictation`, Local persistence), not a file — see `auth.rs`.
  Uninstalling with "Delete the application data" removes it too (updates never do).
- Notable defaults: hotkey `kb:120` (F9, rebindable), **default model
  `parakeet-tdt-0.6b-v3`** (fast/accurate, ONNX→DirectML), `use_gpu = true`,
  recording mode `toggle`, dictations **fitted to the text around the cursor**
  (`smart_spacing`) with **names spelled as the window shows them**
  (`screen_names`) and kept out of clipboard history (always), **one line and
  no Enter of Yap's own in a terminal** (`terminal_mode`; Claude Code/Codex in
  Windows Terminal keep line breaks), **no full stop on a short chat message**
  (`chat_no_full_stop`), the **Yap bar on** (`bar_enabled`), hidden over
  fullscreen apps (`bar_hide_fullscreen`), the dictation overlay always shown
  while recording/transcribing (no off switch — it's the hot-mic indicator),
  without ✕ / ✓ (`bar_dictation_buttons` "off": Cancel is in the tray),
  speech models on the graphics card unless the processor measured clearly
  faster on this PC (`stt_device` "auto"; the graphics card until measured), a day of dictation audio kept
  (`keep_recent_audio`), "Use what I said" offered on the bar after AI cleanup
  (`as_said_offer`) with no shortcut (`as_said_hotkey` ""), no Paste last /
  Copy last transcript shortcuts (`paste_last_hotkey`, `copy_last_hotkey`
  ""), Snip to Chat on
  Win+Alt+S (`snip_hotkey`), saying "snip" taking one (`snip_voice`) and then
  listening for the question (`snip_listen`), every snip to Chat on the
  clipboard too (`snip_copy`), and chat
  screenshots kept 30 days (`chat_image_days`), chats never archived by
  themselves (`chat_archive_days` 0), a snip's Save opening in
  Pictures until a folder is chosen (`snip_save_dir` ""), the rewrite
  shortcut taking the last dictation when nothing is selected
  (`rewrite_last_dictation` on; the shortcut itself unbound), Yap's five
  saved transforms with no shortcuts (`transforms`; Translate to Spanish),
  no languages picked and no language shortcuts (`my_languages`,
  `language_shortcuts`; the main shortcut on Auto) with the language nudge
  on (`language_nudge`) and Hindi in Devanagari (`hinglish` off), no writing
  samples (`writing_samples.json` absent),
  live transcription preview **on**
  (`streaming_partials`), AI cleanup **off** (turned on locally, the model
  recommended for this PC: Qwen3.5 4B on a graphics card with ≥ 5.5 GiB of its
  own, else Qwen2.5 1.5B), on your Claude plan **no fallback to the API key**
  (`pp_plan_fallback`, a scope's `plan_fallback`: "If your plan can't answer,
  use my API key", off: it spends money; ai-models.md), the "press enter" voice command
  **on** (`voice_enter`), word suggestions from your corrections **on**
  (`learn_words` — it only asks; nothing is added without a click), the
  region the AI models are told **following Windows** (About you's Region
  "Automatic", `region_country` empty) with cleanup keeping its spelling (`region_spelling`), looking
  things up on the web **off** (`web_search`; once on, cloud models use
  their provider's own search — `web_search_native` — and local ones Exa),
  opening apps when asked **on** (`open_apps` — only apps in the Start
  menu, `apps.rs`), tips
  **on** (`show_tips`; one notice at a time either way, `notices/policy.rs`), call
  detection **on**
  (`meeting_detection` — it only asks; nothing records without a click) as
  **pop-ups** (`meeting_detect_style`), for work apps only (Discord, WhatsApp,
  Signal and Telegram start switched off; `meeting_detect_apps` holds changes),
  no auto-start countdown (`meeting_auto_start` off);
  meeting guard rails: meeting windows **hidden from screen capture** while
  recording (`meeting_hide_from_capture`), a **2-hour** maximum recording length
  (`meeting_max_minutes`), **ask** when a recorded call ends
  (`meeting_call_end`), a recording that's gone **quiet for 10 minutes**
  ending after a 30 s countdown (`meeting_end_when_quiet`), meeting shortcut **Win+Alt+M** (`meeting_hotkey`); the
  meeting notepad opening when a meeting starts (`meeting_open_notepad`) with
  its live transcript (`meeting_live_transcript`), but **not** splitting the
  screen (`meeting_split_screen` off: it moves another app's window); with a
  calendar connected, the reminder card **right before** a meeting (15 s,
  `meeting_reminder`) and a **brief** of what to know going in
  (`meeting_brief`, on), meeting audio **kept 14 days** on this PC to
  transcribe a meeting again and play its lines (`meeting_keep_audio`,
  `meeting_audio_days`), meeting transcripts **kept** until the meeting is
  deleted (`meeting_transcript_days` 0), and a meeting **improved after it ends when it
  helps** (`meeting_refine` "auto": chunks failed, or a more accurate model
  is installed); spoken replies **off** (`speak_replies`; once on, only
  for questions asked by voice, `speak_when`, and a dictated question is sent
  by itself, `talk_back_hands_free`) in **Kokoro's af_bella** at 1× once
  Kokoro is downloaded (`tts_engine` "kokoro"), Windows' default voice
  until then; **Yap Code off** (`agents_enabled`), and once on: paid with the
  Claude plan, Sonnet 5.5 at medium effort, a new chat in Auto, asked first
  only for a new folder or after the web, reports read aloud when asked by
  voice, 3 at once (2026-11-07). **Settings' first save** writes any
  Language Models scope config.json lacks (Commands, Note Formatting, Chat:
  `ensureScopes`, seeded off), once — a fresh install's `llmScopes` is `{}`
  (2026-11-07: until then it was filled in again every 400 ms,
  frontend-settings.md).

## Secrets in Credential Manager (`shell/credentials.rs`)

(2026-11-08.) Every secret Yap keeps in Windows Credential Manager goes
through one module: the account session (`auth.rs`), the calendars'
(`calendar/vault.rs`), the ChatGPT sign-in's (`ai/chatgpt/vault.rs`) and the
connectors' (`integrations/connectors/vault.rs`). Each keeps its own names
and format (generic credentials `<user>.com.yap.dictation`, Local
persistence, keyring-core's UTF-16 value), so an installed Yap reads what it
kept before exactly as it did.

**Why writes take turns.** Credential Manager loses a write when another
thread or process writes other names at the same moment: a value just
written reads back as missing or as the one before. Measured with three
processes writing names of their own at once, 60 writes each: up to half
of each process's lost (0 to 37 a run); one process alone, none. Two token refreshes at once
(a connector's and ChatGPT's), the session beside a calendar's token, or the
installed Yap beside Yap - Dev could each drop a sign-in or store one half
written. So:

- **One at a time.** Every read, write and delete takes a `Turn`: a gate in this
  process, then the named mutex `Local\YapCredentials`, which every Yap on
  this Windows sign-in shares (the installed app, Yap - Dev, a test build).
  It waits up to 5 s in all, then goes ahead and logs it at warn. A turn is
  held only around Credential Manager's own calls, never across the network.
  A thread that already holds one takes it again at no cost.
- **Whole secrets in one turn.** A secret split into parts (the connectors'
  and ChatGPT's `PARTS`) is read, written and removed within one turn, so a
  read never sees half of a write. A connector's `update` (read, change,
  write) is one turn too.
- **Read back.** Every write is read back and compared, in memory only. A
  write that differs, or is refused, is written once more, and then it's an
  error, so the caller's "couldn't save" runs instead of the sign-in going
  missing. A delete is checked the same way. A multi-part save whose
  leftover part can't be removed fails too, since that part would join the
  next read.
- **Reads take turns too.** With only the writes in turns, a read beside
  another Yap's write still came back wrong about once in 4,500 in the
  stress test.
- **Nothing logged but outcomes**: never a name or a value, keyring's
  errors by kind only.
- **Off Windows** there's no store wired up yet: secrets are kept in memory
  for one run (the session not at all, as before).

**Tests.** The fake store's tests cover the read-back, the second try, the
error after two and a checked delete, plus the bounded waits on the gate and
on the named mutex. `many_yaps_writing_at_once_lose_nothing` runs three
processes on the real Credential Manager under test names of its own,
removed however it ends. Each process writes and reads 60 times: with
keyring's own calls (before), with the module's writes but reads without a
turn (both printed), and through the module, where it asserts none lost. It takes turns with the
connectors' real-store tests through the same lock file in the temp folder.

## A file Yap couldn't read

(2026-10-30, `shell/saving.rs`.) Until then every store took **any** read
error at load, not only a missing file, as "no file": another program holding
`notes.json` (an antivirus, a backup tool, a sync client), a OneDrive file
offline in portable mode, Windows refusing. The store started empty and its
next save wrote that over the real file — notes saved straight away (it seeds
its folders), so every note was gone. config.json was already safe (above);
now every store is.

**How a store reads** (`Saver::read` → `Found`; `Saver::load` for most,
`Saver::loaded` for a store kept in an `Option` slot):

- **no file**: empty, as before;
- **not the store's shape** — torn, not JSON, **not UTF-8**: set aside as
  `<name>.corrupt-<secs>` (`config::quarantine_corrupt`, kept as it was) and
  the store starts empty. A UTF-8 byte-order mark (Notepad) is read past;
- **a file Yap couldn't read** — tried again for ~200 ms while another
  program holds it — or one not the store's shape that couldn't be set
  aside: the store **starts empty in memory and keeps working there**, but
  every write of that file is refused (`Reason::Unread`: "Couldn't save your
  note: Yap couldn't read the file (another program may be using it), so
  nothing was changed.") — **never written over**, never deleted. It's said
  **once**, through the failed-save notice: "Yap couldn't read your notes" /
  "Another program may be using the file. Nothing was changed, and Yap won't
  save over it: it'll try again in a moment, keeping anything new until
  then.", with **Try again** (said by `saving::init` if it happened before
  the app was up). A cache's is only logged.

**Read again, then kept together.** The file is read again in the
background — 2 s, 5 s, 15 s, 30 s, then every minute, until it reads
(`reread_later`: each store's own `save_now`, which reads first) — whenever
the store is used (at most every 2 s, `REREAD_GAP`), and at once by Try
again and on quitting. Once it reads, what's in it and what was added in
memory meanwhile are put together and saved (`saving::merge_json`, pure and
tested: the store's empty default is the base, so nothing in the file is
lost — lists keep the file's items and add memory's new ones, matched by
`id`, else `key`, else equal; a number changed on both sides takes the
larger, as counts and times want; anything else changed on both, memory's).
While a store couldn't be read, **new items' ids start past the time it was
found so** (`Saver::next_id` / `id_floor`: notes, actions, chats, tasks,
memory items), so nothing made meanwhile shares an id — or a note's audio
folder, version file or pin — with anything in the file. Quitting with the
file still unread keeps what the store last tried to save **beside** it as
`<name>.unsaved-<secs>.json` (`saving::flush`; never the file itself); Reset
app deletes those of the stores it clears, like the set-aside copies.

**What each store does** (all through `saving.rs`):

- notes.json, chats.json, memory.json, tasks.json, skills.json, routines.json,
  meeting_folders.json, note_pins.json, writing_samples.json, history.json
  (kept in time order), dictation_stats.json (each count the larger),
  dictionary_usage.json, word_suggestions.json, snippet_suggestions.json,
  language_nudges.json, notices.json, hints.json, mic_tips.json,
  onboarding.json, call_apps.json, updates.json, stt_speed.json,
  model_catalog.json, quick_note_tabs.json: as above, merged with
  `merge_json`, read again on use and by their `save_now`;
- calendar.json: as above, read again by its `save_now` (the background reads
  and Try again), synced at once when it reads; **connecting a calendar is
  refused meanwhile** ("Yap couldn't read your calendar settings just
  now…"): a new connection would take a slot, and its secret in Credential
  Manager, that one in the file has;
- groq_usage.json: the same day merged, else the later day's counts;
- ai_usage.json: nothing written until it reads; this Yap's counts stay
  pending and are added to the file then, as they are to another Yap's;
- connections.json: a quiet `Saver` of its own now; the receipts kept since
  join the file's when it reads;
- quieted_apps.json: never written over **nor deleted**; a crash's leftovers
  read late join this session's and come back after the next release (a
  dictation's, or Yap's voice's);
- note-versions/: per file — a history it couldn't read starts empty for that
  note, is never written over, and once it reads its versions come first and
  the ones made meanwhile follow, numbered on from them (`versions::take_in`);
- a meeting's `cuts.json`: never written over; the places deleted meanwhile
  join the file's once it reads. A recording's own `.json` that can't be
  read leaves the recording unlisted and is never written (as before).

**What waits for a store that couldn't be read.** Anything that deletes what
a store no longer names: meeting audio of "deleted" notes
(`meetings::audio::kept_all`, `notes::unread`), chat screenshots no
conversation names (`snip::images::sweep`, `chats::unread`), search by
meaning's vectors of gone passages (`search::index::sweep`). **Reset app and
Download your data are refused** meanwhile (`saving::unread_store`,
`saving::unread_among`): Reset can't clear what it hasn't read (it would come
back once read), and the download would miss it. Delete some of your data
refuses only the kinds whose stores couldn't be read (their tick boxes say
so; the others can still go).

Not covered: config.json (its own way, above), the app icons' and search
index's caches (rebuilt from their sources), `call_speakers.json` (read
only). Tests: `saving.rs` (no file, set aside, held open, Try again,
quitting, the merge), `notes.rs` and `dictation/history.rs` (a file held
open at load never written over, then kept with what was added),
`versions::take_in`, and `desktop/e2e/unread-stores.spec.js` (`YAP_E2E_FAIL_READS`
stages reads that fail from launch, `e2e_fail_reads { store, count }` stages
or clears them — 0 also reads every such file again at once).
