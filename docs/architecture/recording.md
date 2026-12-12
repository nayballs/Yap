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
        │   │   MediaTranscoder → <data>/chat-videos/<id>.mp4 (H.264, no sound)
        │   └── every 500 ms the latest frame read back → collect
        │       (record-frames thread): frames::Keeper keeps it if it changed
        │       → a chat screenshot (source "recording", video = <id>,
        │       atMs); past 60, thinned evenly
        ├── the red border round the box, just outside it, never captured
        │   (computer/indicator.rs's border); the Yap bar out of the capture
        │   while it records (calls/capture.rs `for_recording`: Yap's other
        │   windows stay in, so recording Yap records Yap)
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
  ~0.1 bit a pixel a frame, 1.5–12 Mbit/s, no audio) through
  `CreateRandomAccessStreamOnFile` (the file made first: read-write needs it
  there). Each `SampleRequested` waits for the next frame; `None` ends it.
  Six frames at most in flight: a slow encoder drops frames, never memory.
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
cursor alone moving doesn't). A frame is kept at most 1568 px on its long side
(what Claude reads at full detail), saved as an ordinary chat screenshot
(`snip::keep_as`, source "recording") with `ChatImage::video` (the
recording's id) and `ChatImage::at_ms`. Past 60 frames every other one goes
(the first and the last stay) and the next ones come half as often: an even
spread over a long recording. `recording::frame_of` answers which recording
a screenshot is from (filled as frames are kept, else from the recordings'
`.json` files); `snip::images::stored` puts `video`/`atMs` back on a frame
wherever it's read.

**To a plain chat's model** (`snip::turn::prepare` → `recording::for_model`):
each recording's frames cut to 24 (and to what the provider takes a request),
spread over it with the first and the last, sent as pictures; the rest kept
with the question (`TurnImages::extra`, `snip::turn::kept_images`); and a line
in the question's context: "A screen recording came with this question, 0:42.0
long. The 12 pictures from it are its frames in order, each a still from when
the picture changed, at 0:00.0, 0:03.5, …".

**To a Code chat's Claude Code** (`agents/runner.rs` `shots_for`): 12 frames as
pictures, every frame a file in the chat's `code-shots/` folder, and an index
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

## Keeping and deleting

A recording's frames are screenshots, so they go as screenshots do ("Keep chat
screenshots", a deleted chat, Rewind). Its video stays while any of its frames
does, and any recording for a day (it may be waiting in the box):
`recording::sweep` runs after the screenshots' sweep. Settings → Privacy's
Delete all chat screenshots deletes every recording too (`delete_all`).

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
- `yap.exe record-dump --out <folder> [--seconds N] [--monitor]` (debug): the
  real capture and encoder on a test window of its own (or its box on its
  monitor), the MP4 and the kept frames written there, a JSON summary.
