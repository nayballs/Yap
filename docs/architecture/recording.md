# Recording the screen into Chat

Choose a box, a window or a whole screen, record it, press again to stop:
the video goes into Chat's message box, plays in Yap, and the model sees
stills of it — one each time the picture changed, named by when it was
(2026-12-12). The maintainer asked for it while building a WoW addon in a
Code chat: "be able to record so it can see the whole tutorial layout", by
a shortcut or Chat's + menu, "the same concept as snip", and "a tool for
Claude to do this itself and for me to do this". The person's recording is
below; Claude's own (`start_recording` / `stop_recording`, an allowed app's
window) is in [computer-use.md](./computer-use.md#recording-a-window) and
shares this capture, encoder and frames (`recording::begin_for_claude`,
`stop_for_claude`: its frames back to Claude, never into the box).

Snip to Chat, whose overlay and capture this reuses, is [snip.md](./snip.md);
Chat is [chat-and-assistant.md](./chat-and-assistant.md); a Code chat's
Claude Code is [yap-code.md](./yap-code.md).

[Architecture index](./README.md) · [CLAUDE.md](../../CLAUDE.md)

## How it works

```
Win+Alt+V · Chat's + "Record the screen" · tray "Record the screen"
        │   (again while choosing: cancel; again while recording: stop)
        ▼
recording::start ─ refused during a dictation ("Finish the dictation first")
        ▼
snip::start_for(origin, record) ─ Snip's own capture and overlay, its hints
        │   "Drag to choose what to record · Click for the whole screen ·
        │   Space for a window · Esc to cancel", the box "1280 × 720 · Let go
        │   to record"
        ▼
recording::begin ─ the box on the monitor holding its middle, cut to it
        │   (`on_monitor`); the app you were in back in front
        ├── capture::start (record-capture thread): WGC of that monitor, the
        │   box drawn into each video frame by a pixel shader (FP16 → sRGB on
        │   an HDR monitor), ≤ 30 fps, ≤ 1920 on the long side, even
        │   ├── encode::Encoder (record-encode thread): MediaStreamSource →
        │   │   MediaTranscoder → <data>/chat-videos/<id>.mp4 (H.264; AAC: your voice)
        │   └── every 500 ms the latest frame read back → collect
        │       (record-frames thread): frames::Keeper keeps it if it changed
        │       → a chat screenshot (source "recording", video = <id>,
        │       atMs); past 60, thinned evenly
        ├── the red border round the box, just outside it, never captured
        │   (computer/indicator.rs's border); the Yap bar out of the capture
        │   while it records (calls/capture.rs `for_recording`: Yap's other
        │   windows stay in, so recording Yap records Yap) — whatever else
        │   comes and goes: a snip mid-recording used to put every window
        │   back as the meeting setting wanted, and "● Recording 0:49" was in
        │   the rest of the video (12 Dec 2026; `RECORDING`, `keep_out`); the
        │   snip picker's own windows never in any capture (snip/overlay.rs:
        │   a snip mid-recording put black frames and a crosshair in it)
        └── "● Recording 0:12 · Win+Alt+V to stop · ■" on the Yap bar
            (bar::set_recording, bar on or off), "Stop recording" in the tray
        ▼
recording::stop ─ the shortcut again · ■ · the tray · 15 minutes · the
        │   capture ending by itself (record-watch)
        ▼
<id>.json beside the video (its length, size, kind, frames) → its frames
        into Chat's box as screenshots (snip::hand_to_chat) → the main window
        up on Chat: one recording tile (its first frame, ▶, its length);
        never sent by itself
```

## The capture and the video (`recording/capture.rs`, `recording/encode.rs`)

- **Windows.Graphics.Capture**, kept running: a free-threaded frame pool of
  two on a Direct3D 11 device of its own (`D3D11_CREATE_DEVICE_VIDEO_SUPPORT`,
  multithread-protected, since the encoder uses the frames from its threads),
  the cursor in (where you click shows), the yellow border off where Windows
  allows it (`snip::capture::borderless`). A `Window` target (a window by its
  handle, wherever it goes, its own pixels only) is there for Claude's tool;
  the person's choice is always a box on a monitor — a window picked with
  Space records that window's area of the screen, as a snip of it would.
- **One pass a frame**: the box copied out of the monitor's frame
  (`CopySubresourceRegion`), then drawn into a fresh BGRA texture the video's
  size by a pixel shader compiled at start (`D3DCompile`, d3dcompiler_47 is in
  Windows), sampled smoothly. On an HDR monitor the frame is FP16 scRGB and
  the shader divides Windows' boost out (`80 / white nits`) and applies the
  sRGB curve: `snip/hdr.rs`'s sums, so a recording isn't washed out where a
  screenshot isn't. A window that changes size is fitted into the video's
  frame, its shape kept (`fitted`).
- **The pace**: Windows hands a frame only when the picture changes; 30 a
  second at most go on (`encode::FPS`). A still screen sends nothing, so at
  the stop the last frame is pushed again at the stop's time and the video
  lasts as long as the recording.
- **The encoder**: `MediaStreamSource` (`CreateFromDescriptor`, BGRA8
  uncompressed, no buffer time) pulled by `MediaTranscoder` (hardware
  acceleration on) writing an MP4 (`CreateMp4`, the size and frame rate set,
  0.2 bit a pixel a frame, 3–20 Mbit/s) through
  `CreateRandomAccessStreamOnFile` (the file made first: read-write needs it
  there). Each `SampleRequested` waits for the next frame; `None` ends it.
  Six frames at most in flight: a slow encoder drops frames, never memory.
- **Your voice in the video** (12 Dec 2026, the maintainer: "I'd like to hear my
  own voice … in the recording"): with "Record what I say while recording" on (and
  never Claude's recording, never a test's), the source has a second stream
  (`CreateFromDescriptors`, 16-bit PCM at 48 kHz mono) and the profile AAC (48 kHz
  mono, 96 kbit/s). The sound comes as `encode::SoundIn` pieces from the
  narration's own microphone stream, in its cpal callback (`voice::Feed`: the
  microphone's rate made 48 kHz, so a slow transcription never holds it up), gapless
  from the recording's start: `encode::lead_in` puts quiet before the first piece
  (its moment) and wherever the microphone stalled a quarter second; each piece is
  stamped by the samples before it. `SoundIn` dropped ends it (a tenth of a second
  of quiet first if nothing came: never an empty track); the narration stops first
  at the stop (`Narration::wind_down`), so the sound ends with the video, and should
  it never end the sound stops 2 s after the last frame (`next_sound`). A sound
  request answers when a piece comes (every callback, ~10 ms); a frame request
  still waits for the next frame. Measured (`record-dump --monitor --tone`: a
  440 Hz tone from 0.5 s, in 0.1 s pieces): ffprobe shows `aac` 48 kHz mono from
  0:00 beside the H.264, −91 dB before 0.5 s, a steady −13.5 dB after, no gaps.
- **Measured on the maintainer's PC** (`yap.exe record-dump`, debug build,
  a test window of its own on the HDR monitor): 4 s of a page turning every
  0.7 s → a valid 640 × 360 H.264 MP4 (yuv420p, 30 fps, 12 KB), one kept frame
  a page; #202020 and a magenta read back exactly through the HDR path, in
  the frames and in the video; the capture up in ~0.85 s, stopped in ~0.1 s.

## The frames a model sees (`recording/frames.rs`)

A model can't watch a video. Every 500 ms the latest video frame is read
back; `frames::Keeper` keeps it when it changed from the last one kept — both
shrunk to a 96 × 54 grey signature, compared in 6 × 6 blocks (any block 10
grey levels apart on average, or the whole picture 2: a tooltip counts, the
cursor alone moving doesn't). A frame is kept at most 1920 px on its long side,
saved as an ordinary chat screenshot
(`snip::keep_as`, source "recording") with `ChatImage::video` (the
recording's id) and `ChatImage::at_ms`. When to look is `frames::Sampler` and
what to keep `frames::Collector` (pure, shared with `record-replay` below): past
`frames::MAX_FRAMES` (80) the kept frame most like a neighbour goes
(`frames::most_alike`, by each one's `look`; a click's frame counts a little
more apart), never the first or the last, and never a gap in time — until 12
Dec 2026 every other frame went and the rest came half as often, then a
quarter: on the maintainer's 52 s recording 16 of its 36 screens that stayed up
0.3 s or more got no frame (some up for 2 s), and run again through the new
keeper (`record-replay`) one did (a third of a second); his 18 s one, 4 → 0.
Each frame's time is its picture's own (checked against the MP4: all within
50 ms). `recording::frame_of` answers which recording
a screenshot is from (filled as frames are kept, else from the recordings'
`.json` files); `snip::images::stored` puts `video`/`atMs` back on a frame
wherever it's read.

**To a plain chat's model** (`snip::turn::prepare` → `recording::for_model`):
a question's recording frames cut to 16 in all, shared between its recordings
(and to what the provider takes a request), each recording's the frames that
differ most with the first and the last (`frames::pick_for_model`: each frame's
`look`, 16 × 9 grey cells kept in its `FrameRef` as hex, the next picked the
least like any picked so far, alike ones by time; an older recording's frames,
with no look, spread evenly — 12 Dec 2026, Claude after a real recording: three
of one page went and none of others), sent as pictures — 12 Dec 2026, the maintainer's
first real try: two recordings at 24 each were 48 full-size pictures, over a
minute to make ready in a debug build and too much to send; the rest kept
with the question (`TurnImages::extra`, `snip::turn::kept_images`); and a line
in the question's context: "A screen recording came with this question, 0:42.0
long. The 12 pictures from it are its frames in order, each a still from when
the picture changed, at 0:00.0, 0:03.5, …".

**To a Code chat's Claude Code** (`agents/runner.rs` `shots_for`): 12 frames as
pictures (shared between the message's recordings), every frame a file in the
chat's `code-shots/` folder, and an index
after the words — "Screen recording, 0:42.0 long: 30 frames kept…", one line a
frame ("0:03.5  <its file>"), the MP4's path, and that it can read any other
frame by its file or the video with a tool such as ffmpeg.

## In Chat (the page)

- `views/chat/recordings.svelte.js`: `groupShots` (a recording's frames as one
  item, the rest as screenshots, in the order they came), `videoSrc` (the
  `yapsnip` scheme's `video/<id>`), `clock`, `lengthOf` (its `.json`'s length
  via `recording_meta`, else its last frame's moment).
- The box (`Composer.svelte`): one tile a recording — its first frame, ▶ in
  the middle, its length — a click plays it in the viewer (`ShotViewer.svelte`'s
  video mode, `img.video`), ✕ removes every frame. The + menu's "Record the
  screen" (both sides, with its shortcut) is `record_start {origin: "chat"}`.
- The thread (`ChatMessage.svelte`): a question's recording plays in place, in
  the screenshot frame, its first frame the poster, "Screen recording · 0:42 ·
  12 frames" under it; every frame gone ("Keep chat screenshots") says so.
- **Served** (`snip::serve` → `recording::serve_video`): `Range` honoured,
  206 with `Content-Range`, 4 MB a part at most (a player asks again), 416 out
  of range.

## Keeping and deleting (Settings → Privacy & data, "Screen recordings")

- **Keep recordings** (`recording_days`: 7 / 30, the default / 90 days / forever):
  a recording — video, details and frames together — goes once it's that old, or
  a day after none of its frames is in a chat or the box (never sent, its chat
  deleted): `recording::sweep` (`goes`), run first by the screenshots' daily sweep,
  which then leaves the kept recordings' frames alone (`sweep_in_except`): they
  follow "Keep recordings", never "Keep chat screenshots". Changing it sweeps at
  once.
- **Where recordings go** (`recording_dir`, "" = Yap's own `chat-videos`): Open
  folder, Change… (the folder picker; refused: not a folder, a drive's top,
  Windows' own or Program Files, or one Yap can't write in — a file written and
  removed to be sure), Use Yap's folder. New recordings' videos go there; one made
  before a change stays where it was, its details (`<id>.json`, always in Yap's
  own folder) naming its file (`Meta::video`), served and deleted from there and
  never any other file (`own_video`: `<id>.mp4` only).
- **Delete all recordings**: every recording, its frames too and the box's;
  Delete all chat screenshots deletes them as well.

## Sharper frames, bursts, the pointer, clicks, contact sheets (12 Dec 2026)

From Claude's own notes after reading the maintainer's WoW recordings ("the
bug was an animation of about a third of a second", "ten kept frames in a row
were the same screen with only the cursor somewhere else", "'picked' reads
'p cked'"):

- **Full-size frames**: a frame is the video's own size (`frames::MAX_EDGE`
  1920, the box's pixels for any box up to that), never shrunk to 1280 any more;
  a request's copies are fitted to the provider as ever. The video at a fifth of
  a bit a pixel a frame, 3–20 Mbit/s (`encode::bitrate`), so small text's
  one-pixel strokes survive it.
- **What was recorded** (`Meta::captured`, `captured_line`): "Recorded a 1506 ×
  1078 box at (120, 80) of a 2560 × 1440 screen, Windows scaling 125%; frames at
  full size; positions are frame pixels." — in a model's note and a Code chat's
  index. A box smaller than its screen adds "Only that box is in the recording:
  what showed elsewhere on the screen (a popup above it, say) isn't." (a popup
  above the box came in as a strip at its edge, and Claude didn't know why). The
  overlay's hint offers the whole screen (a click) and a window (Space).
- **Bursts** (`capture::Pace`): a change kept starts a burst — a look every
  `BURST_MS` (100 ms) until `BURST_FOR_MS` (1 s) after the last change — so a
  quick animation is caught; those frames are marked "burst" (`FrameRef::mark`;
  in the index "in a burst: it was changing fast", orange on a contact sheet).
- **The pointer alone is no change** (`Keeper::offer_at`, `cells_round`): the
  signature's cells within `CURSOR_BOX` (48 px) of the pointer, in this frame and
  the last one kept, are left out of the comparison; the pointer's place comes
  with each sample (`GetCursorPos`, `capture::to_frame`).
- **Clicks** (`recording/clicks.rs`): the person's own left/right/middle presses
  (the mouse hook, as computer use's take-over hears them; never a key) while a
  recording runs, each looked at `AFTER_CLICK_MS` (300 ms) after — kept even if
  nothing changed, with a ring where it was (`frames::ring`), marked "click" — and
  starting a burst (`CLICK_BURST_MS`, 1 s) so what it opened is caught whenever it
  shows (at 150 ms, with no burst, the look came just before the page changed
  and the page itself got no frame), and
  listed in frame pixels on the frames' clock (`Meta::clicks`): "0:04.1 left click
  at (812, 633)".
- **Claude's own clicks the same** (12 Dec 2026, the maintainer: recordings
  "always consistent, 100% reliable", asked whether Claude's tools record as his
  do): computer use's presses are injected, so the hook never hears them; they're
  noted as they're sent (`computer/input.rs` `run`: a button down at the pointer's
  place; an element clicked, toggled or selected through its own pattern at its
  middle, `computer/elements.rs`), marked `Click::by` "claude" — "left click by
  Claude at …", the list then headed "The clicks while recording". So Claude's
  recordings get the look after a click, the burst and the ring as the person's do.
- **Clicks on a window recording** (Claude's, or the person's by Space): placed
  by the window's place on the desktop (`capture::window_place`: its visible frame,
  as its picture is; computer use's stand-in in a test run) with its picture fitted
  into the frame (`capture::to_frame`'s `window`), the cursor too. Until then only
  a box's clicks were placed: a window recording listed and ringed none.
- What still differs, on purpose: Claude records only an allowed app's own window
  (never a box of the screen: other apps could be in it), and never the
  microphone. A window recording shows only that window: a menu or tooltip the app
  draws as a window of its own can be missing (a game or most apps are one window;
  computer use's screenshot masks other apps instead).
- **Contact sheets** (`frames::sheet`, `recording::sheets_of`): every frame kept,
  16 to a sheet in 4 columns of 400 px tiles, each labelled with its moment by a
  small digit font, saved as chat screenshots (source "recording-sheet", naming
  the recording; `Meta::sheets`), waiting and kept with the question. A recording
  with more frames than its share of a request's pictures sends a few sheets first
  and the frames that differ most for the rest (`pictures_for`); a Code chat gets every
  sheet as a file too, and its index marks each frame and sheet that came as a
  picture "[picture N]" by its place among the message's pictures
  (`frames::Kept::picture`, `CodeView::sheet_pictures`; Claude couldn't tell which
  inline picture was which file). Claude's own `stop_recording` labels each picture
  itself. The page keeps them out of the frame count (`groupShots`'s `sheets`).
- **Pictures under a Code chat's answer** (a turn's, Claude's own crops among
  them: `SharedFiles` with `report`) each carry their file's name, so one reads
  apart from a screenshot or a recording's frame.
- Recognising a recording's screenshots: `recording::part_of` (`Part::Frame {
  rec, t_ms, mark, look }` / `Part::Sheet { rec }`), `split` → `Rec { frames, sheets }`;
  `snip::images::stored` puts the source back on either.

## What you say while recording (`recording/voice.rs`, 12 Dec 2026)

The maintainer: "record my own voice … when I'm recording a video, and then
that gets sent", and Claude's own notes after reading his recordings: "people
talk while they record … Claude currently has to guess which moment they mean".

- **The microphone** while the screen records — the first in the person's order
  that opens, as meeting notes' "You" (`mics::candidates`), a stream of its own
  (WASAPI shares it with a dictation's) — "Record what I say while recording"
  (`recording_voice`, on; Settings → Privacy & data → Screen recordings). 🎙 on the
  bar's line while it listens (`RecordingLine::voice`). Never Claude's recording,
  and never during a Call in the recording's chat (`chat::call::on_in`, 28 Dec
  2026): the call already sends what's said as its message, and it showed twice.
  A recording made outside a call keeps its transcript.
- **Stretches of speech** (`Segmenter`, pure, unit-tested): 30 ms frames against a
  noise floor that follows the room (3× it, at least 0.012), a stretch ending after
  700 ms of quiet or at 15 s, 200 ms of quiet kept before it, under 250 ms of speech
  none (a click, a cough).
- **Transcribed as each ends** by the warm speech engine, lent in turns
  (`lease_engine`, as meeting notes' chunks are), the dictionary's corrections
  applied; each line at its first word's moment (the engine's word times), else the
  stretch's start, on the frames' clock (the recording's start). The last stretch at
  the stop. The words are kept in `Meta::said`; the sound only in the video (above),
  as long as the recording is, and never sent to a model.
- **Not twice**: while a dictation or a Voice Assistant question records, the
  narration hears silence (`dictation_state`).
- **To a model**: a plain chat's question context gets "While recording, the user
  said (on the frames' clock): 0:01.2 “the bag isn't coming in nicely”; …"
  (`said_note`); a Code chat's index gets "What the user said while recording, on
  the same clock:" and a line each (`code_line`).
- **On the page** (12 Dec 2026, the maintainer: "the card to look exactly like a
  written message does, but perhaps time stamps", from a mockup): in the thread a
  written message's bubble under the player (`ChatMessage`'s `chat-recording-said`),
  a line each with its moment first — a click on the moment plays the recording from
  there (`playFrom`); in Chat's box, before sending, 🎙 and how many lines on the
  recording's tile and its first words under the row (every line on hover). Nothing
  opens: an earlier card and its viewer were taken out the same day.
- **Sent with no words** (a Code chat that works directly): its session gets
  "Here's a screen recording." as the message (`agents::direct::alone_words`; a
  screenshot alone, "Here's a screenshot."), the recording's index — with what was
  said — after it. Before, it was refused: "Say what to tell the agent".
- A test run hears the lines staged (`e2e_recording_said`), never the microphone.

## The assistant's shortcut while you record

Pressing the Voice Assistant's shortcut during your recording (the hook's, or a
Yap window's in-page one) stops it and, once it's in Chat's box, listens for the
question straight away (`recording::assistant_key` → `stop` →
`pipeline::listen_after_snip`; the next press sends it): the recording, what you
said during it, and the question go as one message. Its press and release are
taken there, so the assistant never starts a question of its own; Claude's
recording never takes it. After the recording, the shortcut asks as ever and
takes the box.

## The record shortcut and the focus

Stopping a recording brings Chat up, and once one of Yap's own windows has the
focus the keyboard hook hears no key — so the shortcut's release, still on its
way, was missed and the key stayed held (12 Dec 2026: the maintainer's
assistant tap right after went unheard, the assistant kept listening, and the
question went without its words). The stop now runs off the hook's thread and
waits (1.5 s at most) for the shortcut's keys to be up before Chat comes up
(`input_hook::record_key_down`, `recording::wait_for_release`).

## Settings, the shortcut, the tray, the bar

- `record_hotkey` (Settings → Shortcuts, "Record the screen", default Win+Alt+V
  `kb:alt+win+86`, "V for video": Win+Alt+R is the Xbox Game Bar's). The hook's
  13th fixed action (`input_hook::RECORD`, its press only, `record-key-pressed`),
  giving way to the twelve before it; the in-page fallback in every window
  with keys (`hotkeyFallback.svelte.js`, the notepad, the quick note, a
  Markdown file's window).
- The tray: "Record the screen", or "Stop recording" while it records.
- The bar (`bar.rs` `set_recording`, `RecordingLine {since, hotkey}`;
  `Overlay.svelte`'s `.recordline`): it shows bar on or off, takes the ■ click
  (`bar_action "record-stop"`), and its clock ticks on the page.

## Tests

- Unit: `recording::tests` (ids, the box on its monitor, thinning, what a model
  is told, ranges), `frames::tests` (changes and specks, the keeper, sizes,
  names and times, picking for a model, the index), `capture::tests` (video
  size, fitting), `encode::tests` (even sizes, bitrate), the overlay's record
  hints.
- `desktop/e2e/recording.spec.js`: the shortcut's overlay over Snip's fake
  monitors, a stand-in recording (`capture::start_fake`: made-up pages turning
  every second, `recording/fixtures/pages.mp4` its video — a test window's
  pages, nothing of anyone's), the bar's line and clock, one tile in the box,
  frames in order, the `.json`, the video in parts (206), the viewer playing
  it; sent to the fake model with its line; the thread's player; ■ on the
  bar; Esc while choosing; Settings' row.
- `yap.exe record-dump --out <folder> [--seconds N] [--monitor] [--tone]` (debug):
  the real capture and encoder on a test window of its own (or its box on its
  monitor), the MP4 and the kept frames written there, a JSON summary.
- `yap.exe record-replay --size <W>x<H> --fps <N> [--clicks <recording.json>]`
  (debug, `recording/replay.rs`): the frame keeping run again on a video's raw
  BGRA frames from stdin (`ffmpeg -i rec.mp4 -vf scale=W:H -f rawvideo -pix_fmt
  bgra -`), the recording's clicks clicked at their moments, the same `Sampler`
  and `Collector`; prints the frames kept. The pointer isn't known there, so its
  moving counts as a change. Its unit test: a 20 s tour of pages each up 0.6–2 s,
  every one with a frame.
