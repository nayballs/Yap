# Snip to Chat

Drag a box over any screen, and the picture goes into Chat for the selected
AI model (2026-10-23). The capture, the HDR conversion, the native overlay,
the chat screenshots on disk, which models read images and how a question
carries one. Chat itself is [chat-and-assistant.md](./chat-and-assistant.md);
the models are [ai-models.md](./ai-models.md).

**Phase 2 (2026-10-25)**: a click or Enter takes the whole monitor, Space
(or Alt held) picks a window, a box can cross from one monitor into
another; Ctrl as you let go copies and Shift saves (and a chat screenshot's
right-click menu does both); pictures pasted (Ctrl+V) or dropped on Chat go
in like a snip; a model that can't read images can be sent the screenshot's
text, read on this PC by Windows' OCR; the model picker and Settings tag
the models that read images.

**Phase 3 (2026-10-28)**: the on-device model reads the screenshot itself.
Qwen3.5 4B with its projector (`--mmproj`, an optional 642 MB download:
"Read screenshots on this PC") answers about a screenshot on this PC, free,
the picture never leaving it — all 11 of the evaluations' screenshot
questions, asked twice (22/22), where its OCR text got 12 of 22 — loaded
only while it's needed, so a dictation never waits for it. Below: [The on-device model reads
screenshots](#the-on-device-model-reads-screenshots-phase-3-2026-10-28).

**The clipboard and the voice (2026-10-25, the maintainer trying it)**:
"When you take a screenshot it should go into Ctrl+V, so you can paste it
anywhere" — every snip to Chat is on the clipboard too ("Copy every snip to
the clipboard", on); "If I press the AI Assistant after saying snip, it
doesn't send what I said and the snip; just one or the other" — Rust keeps
the screenshots waiting in Chat's box (`snip/waiting.rs`) and a Voice
Assistant question takes them; and after saying "snip" Yap listens for the
question by itself ("Then listen for my question", on). Below: [Every snip on
the clipboard](#every-snip-on-the-clipboard-2026-10-25), [The screenshots
waiting in the box](#the-screenshots-waiting-in-the-box-snipwaitingrs-2026-10-25),
[After saying "snip"](#after-saying-snip-yap-listens-for-the-question-2026-10-25).

**The Voice Assistant sees the window in front (2026-10-29)**: a spoken
question about the screen takes the window that was in front when its
shortcut was pressed, by snip's own capture — the window's visible frame
(`pick::window_frame`, as Space picks one) cut from every monitor captured
at once (`cut_frames`), every Yap window left out (`capture::for_snip`) —
kept as a chat screenshot (`keep_as`, source "window"), and on to the model
as a snip goes (`turn::prepare`, the on-device projector), or as its text
read on this PC (`ocr`). How it decides and where it may go:
[chat-and-assistant.md](./chat-and-assistant.md) (`chat/assistant/screen.rs`).
A test run takes it from the fake monitors and the first fake window
(`e2e_snip {start: false}`, `take_fake`), never the real screen.

[Architecture index](./README.md) · [CLAUDE.md](../../CLAUDE.md)

## How it works

```
Win+Alt+S · ✂ on the bar · tray "Snip to Chat" · Chat's + · saying "snip"
        │   (the shortcut again while it's up: cancel)
        ▼
snip::start ─ refused during a dictation ("Finish the dictation first")
        │      remembers the window in front (focus back on a cancel) and
        │      where it goes: the conversation Chat shows, if the main window
        │      is on screen on one, else a new chat
        ▼
capture::for_snip(true) ─ every Yap window on screen leaves the capture
        │                 (WDA_EXCLUDEFROMCAPTURE, one DwmFlush)
        ▼
snip/capture.rs ─ every monitor at once: WGC, FP16 + SDR white on an HDR
        │         monitor, BGRA8 elsewhere, GDI if WGC can't
        ▼
capture::for_snip(false) ─ back as the meeting setting wants
        ▼
snip/overlay.rs ─ one native window per monitor, the frozen picture dimmed,
        │         painted while cloaked, uncloaked together, the focus taken;
        │         the windows on screen listed (snip/pick.rs, rects only)
        ├── Esc · right-click · the shortcut again · another app · the
        │   monitors changing · two minutes: cancelled, focus back
        ▼
what's taken (overlay::Select, virtual-desktop pixels):
        a box (≥ 6×6 px, may cross monitors) · a click / Enter: the monitor
        · Space or Alt, then a click: a window's visible frame
        ▼
cut at physical pixels (one monitor's frame, or put together from each)
        ├── Shift held as you let go → onto the tray on the Yap bar
        │   (snip/tray.rs), the overlay gone, the screen live; the snip
        │   shortcut again → a fresh capture; let go without Shift (or the
        │   tray's Send to Chat) → all of them, in order (2026-12-01)
        ├── Ctrl held / Ctrl+C → the clipboard (PNG + DIB, out of Win+V
        │   history), focus back
        ├── Ctrl+S → the Save dialog, the folder used last
        ▼
PNG → <data>/chat-images/ → waiting in the box (snip/waiting.rs,
        yap-chat-waiting) → yap-snip {image, conversationId} → the main
        window up on Chat, the screenshot in the message box, the caret
        there — never sent by itself; the copy for the selected model made
        in the background
        ├── then, off that thread: on the clipboard too (snip_copy)
        └── said "snip": a Voice Assistant question starts by itself
            (snip_listen; not in a meeting or a call) and takes it
```

Pictures pasted into Chat's box or dropped on Chat join the same path at
the PNG (`snip/attach.rs`).

**Recording the screen** (2026-12-12) uses this overlay to choose what to
record (`snip::start_for(…, record)`: its own hints, letting go starts the
recording instead of cutting a picture) and keeps a recording's frames as
chat screenshots: [recording.md](./recording.md).

In a Code chat that works directly a sent screenshot goes to the chat's
Claude Code session with the message, not to a model of Chat's
([yap-code.md](./yap-code.md#a-code-chat-that-works-directly), 2026-11-12).

## Modules

- **`snip.rs`** — the feature's root: [`start`] (its own thread), the
  state (`CURRENT`, the generation, `Last` for the tests and the log),
  [`finish`] (save, hand to Chat, or give the focus back), the voice phrase
  (`is_snip_phrase`: "snip", "snip it", "snip this", "take a snip",
  "screenshot", "take a screenshot", "screen shot", "please" either side —
  only the whole utterance), the page's commands (`snip_start {origin}`,
  `chat_images_usage`, `chat_images_prepare`), the `yapsnip` URI scheme
  (`serve`: a chat screenshot's PNG by id only, `http://yapsnip.localhost/<id>`
  in WebView2, `?w=&h=` its thumbnail at that size, anything else a 404;
  `agent/<agent id>/<img id>` a picture an agent's step came back with,
  the same way, from that agent's own folder: `agents/pictures.rs`;
  answered off the main thread since 2026-10-31, `lib.rs`
  `register_asynchronous_uri_scheme_protocol`) and `init` (the capture device
  warmed 8 s after launch when the shortcut is bound; the retention sweep
  30 s after launch and daily).
- **`snip/capture.rs`** — monitors (`EnumDisplayMonitors`, physical pixels,
  per-monitor DPI) and their HDR state from DisplayConfig
  (`QueryDisplayConfig` → each path's GDI source name, its advanced colour
  state — HDR = enabled and not "wide colour enforced", which is auto colour
  management on an SDR display — and `DISPLAYCONFIG_SDR_WHITE_LEVEL`, "a
  multiplier of 80 nits × 1000"). **Windows.Graphics.Capture**, one frame per
  monitor, every monitor's session started together on one warm Direct3D 11
  device (its own MTA thread, `snip-capture`): `R16G16B16A16Float` on an HDR
  monitor, `B8G8R8A8UIntNormalized` elsewhere, the cursor off, the yellow
  border off (`GraphicsCaptureAccess::RequestAccessAsync(Borderless)`, asked
  once — Windows allowed it on the maintainer's PC). A monitor whose frame
  doesn't come within 800 ms, or that WGC refuses (Windows' "Let desktop apps
  take screenshots" switch), is read with **GDI** (`BitBlt` | `CAPTUREBLT`:
  SDR only). Ported from robmikh/screenshot-rs and windows-capture (MIT,
  [THIRD-PARTY-NOTICES.md](../../THIRD-PARTY-NOTICES.md)); no capture crate
  (both pull a second `windows` crate, 0.62, and neither converts HDR).
- **`snip/hdr.rs`** — pure, unit-tested: FP16 ↔ f32, the sRGB curve, and
  `ToSrgb8`, one 65,536-entry table per white level from a channel's FP16
  bits straight to its 8-bit sRGB value (`v × 80 / white_nits`, negatives →
  0, highlights clip; never a frame-adaptive tone map — ShareX #8895's
  bug), the frame converted on every core.
- **`snip/geom.rs`** — pure: the drag's box (on a monitor, or across the
  desktop's bounds: `drag_box_on`; a twitch under 6 px snips nothing), a
  click (`is_click`), the window under a point, a box's pieces on each
  monitor and the picture put together from them (`compose_rgba`, black
  where no monitor is), the size label's place, a box scaled to a frame of
  another size, the crop (BGRA → RGBA), the monitor under a point, `scaled`
  (the overlay's own lengths at a monitor's DPI). Physical pixels end to
  end, so mixed DPI needs no conversion.
- **`snip/overlay.rs`** — the native overlay and its pure selection
  (`Select`) (below).
- **`snip/pick.rs`** — the windows a click can pick (below).
- **`snip/copy_save.rs`** — copy and save (below).
- **`snip/attach.rs`** — pictures pasted or dropped into Chat (below).
- **`snip/ocr.rs`** — "Send its text instead": Windows' OCR (below).
- **`snip/images.rs`** — the screenshots on disk and the copies models get
  (below).
- **`snip/thumbs.rs`** — Chat's thumbnails at exactly the device pixels the
  page draws a screenshot at, kept beside it and deleted with it (below,
  "How a screenshot looks").
- **`snip/turn.rs`** — a question's screenshots on their way to the model
  (below).
- **`snip/vision.rs`** — which models read images, and the switch (below).
- **`snip/tray.rs`** — the snips waiting on the Yap bar (Shift held as
  you let go): [Several at once](#the-overlay-native-not-a-webview-the-spike), below.
- **`snip/waiting.rs`** — the screenshots waiting in Chat's box, kept in
  Rust so a spoken question takes them too (below).
- **`snip/dump.rs`** — `yap.exe snip-dump` (debug builds), the spike.

## The overlay: native, not a webview (the spike)

`yap.exe snip-dump --out <folder> [--runs N] [--no-overlay] [--demo]`
captures every monitor with each path (WGC + Yap's HDR conversion, WGC
8-bit, GDI), times it, writes the PNGs, shows the overlay over the frozen
pictures click-through and never focused (it takes neither the mouse nor the
keys), and checks a window of known swatches; `--demo` draws a box on the
overlay with posted window messages and saves a capture of it
(`overlay-demo.png`). On the maintainer's PC (two
2560×1440 monitors, the primary HDR at 240 nits, Windows 11 build 26200):

| | debug build | optimised build |
|---|---|---|
| Direct3D device, first time | 127–162 ms | 118 ms |
| every monitor captured, warm (FP16 conversion of the HDR one) | 38 ms (12 ms) | 26 ms (1.5 ms) |
| overlay painted and on screen after the capture | ~48 ms | ~23 ms |
| **request → overlay on screen** | **87–91 ms** | **50–61 ms** |
| a full monitor as PNG (`Compression::Fast`) | 60–85 ms* | 6–7 ms |

\* with the PNG crates optimised in dev builds too (`[profile.dev.package]`
in Cargo.toml); unoptimised it was 1.4 s.

A webview overlay would have to be handed each monitor's frame — 15 MB raw at
1440p, 33 MB at 4K, through WebView2's resource handler, or a PNG encode
first — then decode and draw it, inside WebView2's own compositor. A native
window paints straight from memory: **the native overlay was chosen**, after
PowerToys ZoomIt's `SelectRectangle` (MIT) with Kiri's per-monitor physical
placement (MIT). The e2e suite can't drive it over CDP, so test mode drives
it with posted window messages instead.

How it looks and behaves:

- One `YapSnipOverlay` window per monitor (`WS_POPUP`, topmost, tool
  window), made once and kept **hidden and DWM-cloaked** (Yap's rule: never
  "parked off-screen"), DWM's transitions off. A snip places each on its
  monitor at physical pixels (`WM_DPICHANGED` ignored: its size is the
  monitor's), paints it while cloaked (`RedrawWindow` with
  `RDW_UPDATENOW`), then uncloaks them all and waits one composition pass
  (`DwmFlush`): the picture is whole from its first frame — no white or
  half-drawn one, no flicker.
- The frozen picture, dimmed (each channel × 150/256, on every core); the
  box at full brightness with a 1.5 px (× scale) edge in Yap's amber; the
  size in physical pixels ("812 × 430") in an ink pill by its corner (below,
  else above, else inside); "Drag to snip · Esc to cancel" at the top of the
  monitor under the cursor, fading after 2.5 s. Repaints compose each changed
  rectangle off screen and copy it in one go; labels are anti-aliased pills
  (software coverage, `AlphaBlend`), text in Segoe UI Variable.
- Its colours are the bar's tokens (`--bar-tooltip`, `--bar-tooltip-key`,
  `--bar-chip`): a native window can't read app.css, so a test reads app.css
  and checks they match.
- Input: drag (the mouse captured, so the drag goes on past the monitor's
  edge — **into the next monitor**); release = done; Esc, right-click, the
  shortcut again, Alt+F4, another app taking the focus (`WM_ACTIVATEAPP`),
  the monitors changing (`WM_DISPLAYCHANGE`) or two minutes cancel. If
  Windows didn't let the overlay take the focus, Esc still cancels through
  Yap's keyboard hook (`input_hook::snip_escape`: swallowed while a snip is
  up).

### What a snip takes (phase 2)

The windows only feed their messages to one **`overlay::Select`** (pure,
unit-tested), which keeps the selection in **virtual-desktop pixels** (each
window's point plus its monitor's place: physical pixels in a per-monitor-
DPI-aware process, so the sum is exact at mixed DPI) and says what to draw
and when the snip is done. Every monitor's window draws its own part of the
lit box (edge and all); the size label goes on the monitor holding most of
it.

| You do | It takes |
|---|---|
| drag (≥ 6 px each way) | the box — on one monitor, or across two or more: clamped to the desktop's bounds |
| a click (moved under 6 px) | the whole monitor under the pointer |
| Enter | what's lit, else the whole monitor under the pointer |
| Space, then a click | the window under the pointer (Space again: boxes) |
| Alt held, then a click | the same, while Alt is held |
| a thin drag (under 6 px one way) | nothing: the box goes, the snip goes on |

- **Windows** (`snip/pick.rs`): read once, after the capture (the picture's
  z-order), topmost first, as each one's **visible frame**
  (`DWMWA_EXTENDED_FRAME_BOUNDS`: no invisible resize borders; a maximised
  window is its monitor); left out: hidden, minimised, cloaked (another
  virtual desktop, a suspended Store app), click-through
  (`WS_EX_TRANSPARENT` overlays), the desktop itself (`Progman` /
  `WorkerW`), anything under 6 px, and Yap's own. Rects only — never a
  title. While picking windows the one under the pointer is lit with its
  frame, the cursor is the arrow, and the hint says "Click a window · Space
  to drag a box · Esc to cancel". A window is what's on screen in its frame
  at the capture (a window over it shows too): the "visible area" of the
  plan, not a capture of the window alone.
- **What's for** — **Ctrl held as you let go** (or **Ctrl+C** while the box
  is up, Ctrl+Enter): copy; **Ctrl+S**: save; neither: Chat. The label says
  it as you hold them: "812 × 430 · Ctrl copy · Shift another", then
  "812 × 430 · Copy".
- **Several at once** (1 Dec 2026; the maintainer: "take a screenshot and
  then … it queues it into a little cool window with like an animation. And
  then you can continue taking screenshots of different things and then it
  all goes into the chat"). From 14 Nov Shift kept the overlay up and cut
  every shot from the same frozen pictures, so nothing new could be taken
  ("the screen is still frozen from the first screenshot"). Now **Shift
  held as you let go puts the shot on the Yap bar's tray**
  (`overlay::Action::Keep`, `snip/tray.rs`; saved as a chat screenshot at
  once, the frames freed) and the overlay goes, the focus back in the app
  you were in: **the screen is live again** — scroll, switch windows — and
  the snip shortcut (or ✂) takes the next, **a fresh capture**. With shots
  waiting (`overlay::Options::waiting`) its hint says "2 waiting · Drag to
  snip the next · Shift for more · Esc to cancel" and the label "812 × 430 ·
  3 to Chat". **Letting go without Shift** (or Enter) lands them all in
  Chat's box together, in order, this one last (`tray::take` in `finish`:
  the conversation and origin of the first shot; `yap-snip`'s `images`,
  `Last.images`), and a spoken "snip" then listens once for the question
  about them all. **The tray** (`lib/bar/SnipTray.svelte`, `bar::Status.snips`,
  shown bar on or off, hidden for an hour or over a fullscreen app): the
  thumbnails at their device pixels, numbered in the order they'll go
  ("Win + Alt + S for the next" under them), each
  dropping in from above with a little overshoot as it lands (Motion off:
  none); **Send to Chat** (`bar_action "snip-send"`), a shot's own ✕ on
  hover (`snip-remove:<id>`) and the tray's ✕ (`snip-clear`), their files
  deleted. **Esc — or anything that would cancel (right-click, another app,
  the monitors changing, the time) — cancels that snip only**: the shots
  waiting stay on the bar. While shots wait the snip is Chat's (Ctrl and
  Ctrl+S do nothing more). Up to `overlay::MAX_KEPT` (a question's own
  limit): the last one allowed goes to Chat with them, Shift or not. In
  memory only: a restart starts with none (their PNGs swept with the chat
  screenshots' retention). Shift saved before;
  saving is Ctrl+S's alone now (Chat comes first: the 23 Oct decision). Ctrl+C / Ctrl+S with nothing lit take the monitor
  under the pointer. Kept from the plan's "small toolbar after selecting":
  release = done stays (the 23 Oct decision, no second confirm), so the
  toolbar is the label's legend and the keys rather than buttons to click.
- **The picture** (`snip::cut`): a box on one monitor is cut from that
  monitor's frame alone, at the frame's own resolution (as phase 1); one
  across monitors is put together from each frame it touches
  (`geom::compose_rgba`), black where the box is on no monitor (two
  monitors of different heights).
- The hint at the top of the monitor under the pointer: "Drag to snip ·
  Click for the whole screen · Space for a window · Esc to cancel"; it
  comes back (on the pointer's monitor) when Space or Alt switch modes.

## No Yap window in the shot

`capture::for_snip(app, true)` gives every Yap window on screen
`WDA_EXCLUDEFROMCAPTURE` for the moment of the capture (the bar, the main
window when the snip came from Chat or its in-page shortcut, the notepad),
then waits one composition pass; `for_snip(false)` puts back what the
meeting setting and a running screen recording want (the bar stays out while one
records: `capture::keep_out`, 12 Dec 2026). The picker's own windows
(`YapSnipOverlay`) are made with `WDA_EXCLUDEFROMCAPTURE` once and for all, so
no screen recording or screen share ever shows the picker (a snip taken
mid-recording put black frames and a crosshair in the video). (`meeting_hide_from_capture` keeps the meeting
windows excluded while a meeting records). The overlay windows themselves
come up after the capture, so they're never in it. Yap's meeting windows
are left out of every capture while a meeting records anyway (their own
setting): they never show in your own snips then either.

## HDR, done right

With HDR on, Windows composes in scRGB (FP16, linear, 1.0 = 80 nits) and
boosts every SDR app to the SDR white level; an 8-bit read of that desktop
clips everything above `80 / white` linear — the washed-out screenshot.
Yap captures FP16 on an HDR monitor and divides the boost out
(`snip/hdr.rs`). The round trip is exact (unit-tested: every 8-bit sRGB
value through Windows' boost at 80, 120, 200, 280 and 480 nits comes back
within ±1; at 200 nits #C0C0C0, #E8E8E8 and #F5F5F5 exactly).

**On the maintainer's PC** (`snip-dump`'s swatch check: #202020, #808080,
#C0C0C0, #E8E8E8, #F5F5F5 and a red painted by a plain GDI window on each
monitor): Yap's FP16 path read every swatch exactly (worst error 0) on the
240-nit HDR monitor and on the SDR one. On this Windows build (26200) the
8-bit WGC and GDI reads of that plain GDI window were exact too — Windows
now composes an 8-bit capture of SDR windows without the boost. The case
that still washes out is an **HDR-aware app** (Chromium, WebView2, Discord)
that draws SDR content into an FP16 surface at the white level itself
(ShareX #8895): the robot test (`desktop/e2e-real/snip.real.js`) snips swatches on
an Edge page on every monitor for that. Real HDR highlights (video, games)
clip to white in phase 1.

## The shortcut

Win+Alt+S by default (`snip_hotkey`, "S for snip", beside Win+Alt+M),
recorded in Settings → Shortcuts like the others, never sharing a key
(`input_hook::clashes`; `configure_snip_from` leaves it unbound if a
hand-edited config clashes, and the log says why). Checked free on the
maintainer's PC with `RegisterHotKey` (2026-10-23): Win+Alt+S, H, X, C, Q
and Z are free; Win+Alt+R, B, G, T, K, D, PrtScn, Win+Shift+S and Win+S are
taken by Windows and Game Bar (Win+Alt+M is registered by another program
too; Yap's hook sees it first, for meeting notes). The hook taps the
menu mask with it, so letting go of Win and Alt opens nothing. The main
window's in-page fallback (`settings/hotkeyFallback.svelte.js`, run by
Settings) starts a snip too, since the
global hook never sees keys while a Yap window has the focus.

## Into Chat

- `yap-snip {image, conversationId, origin}` goes to the main window, which
  comes up (`window::show_settings`); ControlPanel switches to Chat
  (`chatRequest.pending = {snip}`), or ChatView takes it itself while it's
  open (`takeSnip`). **Which conversation**: the one Chat shows, when the
  main window was on screen on one at the snip (`assistant::chat_viewing`
  + `notices::policy::window_view`); else a new chat.
- The composer: the screenshot's 120 px tile (its size and ✕ on hover:
  "How a screenshot looks", below), "Ask about this screenshot…" in the
  box, the caret there (dictating into it works: Chat's mic, or the hotkey's
  in-page fallback). **Enter on an empty box sends the screenshot by
  itself**, no words made up for it (1 Dec 2026, the maintainer: a pasted
  screenshot went as "What's this?" — "remove anything that gets
  auto-pasted like that"): `chatState.svelte.js` `send` sends only what was
  typed or said; Rust takes a question with no words when it carries a
  screenshot or a file (`chat/turn.rs` `answer_turn`), its parts the
  pictures alone (`snip/turn.rs` `content`: never an empty text part; a
  Code chat's Claude Code gets the picture and Yap's line about its file),
  and a new chat it starts is named after what it carried (`turn.rs`
  `untitled`: "Screenshot", "3 screenshots", a file's name). **Up to
  100 screenshots a question** (14 Nov 2026; the maintainer: "it should be as
  many as the user wants"; before, 4): as many as Claude takes in one request
  on a 200k-token model (600 above; OpenAI 1,500), each made smaller as there
  are more so they fit one request (`Fit::cap_for`). Snipping again, or
  Shift as you let go, adds more. A model that takes fewer — Groq's 3, a
  model on this PC 4 (`images::per_request`) — says so when it's sent ("Groq's
  model takes 3 screenshots a message, and this one has 6. Remove 3, or
  choose another model.", `images::too_many_line`), nothing sent and every
  one left in the box (until 14 Nov the extra ones were dropped without a
  word, `turn::prepare`). They wait while another
  view shows — Rust keeps them since 2026-10-25 (`snip/waiting.rs`, below),
  so a question asked out loud takes them too. Never sent by itself.
- A question keeps its screenshots: over its bubble, at their own pixels
  (click: large; Esc closes), or "Screenshot removed after 30 days" (the
  setting's period) once the sweep removed it (`chat_get` marks it `gone`).
- + → "Take a screenshot" starts one from Chat (the main window leaves the
  shot).
- **Pasted or dropped** (`snip/attach.rs`, phase 2): Ctrl+V of a picture in
  the message box (WebView2's paste event carries it as a PNG file; its
  bytes go to `chat_image_paste` as the call's raw body, never base64; not
  when the paste has text too — Excel's cells, PowerPoint's text bring a
  picture of themselves: the text pastes — unless that text is only an
  address, as Firefox's copied picture has: `pastedImage`), or
  image files dropped on Chat (Tauri's drag-drop event, its paths to
  `chat_image_drop`; the box says "Drop files or pictures to ask about
  them" while they're dragged over: since 2026-11-15 any other file dropped
  goes in as an attached file, its text read on this PC,
  [chat-and-assistant.md](chat-and-assistant.md#files-attached-to-a-question-2026-11-15)). Only pictures (PNG, JPEG, GIF, BMP, WebP, TIFF,
  HEIC with Windows' codec), ≤ 50 MB a file, ≤ 100 MP, as many as the
  question has room for (100; 4 until 14 Nov 2026); the rest are left with
  a line saying so. With 100 waiting, a paste or a drop says "A question
  carries 100 screenshots at most" and adds nothing (until 2026-10-30 a
  paste took the oldest's place without a word). Each
  is decoded — PNG here, anything else by **Windows' own codecs**
  (`Windows.Graphics.Imaging.BitmapDecoder`: EXIF rotation and colour
  profile applied; no image crate) — its see-through pixels laid on white,
  and stored again as a PNG in `chat-images/`: from there it's a snip
  (retention, deletion with its conversation, the vision rules, the copy for
  the model). `source` says "paste" / "drop" in the page's copy.
- **A screenshot's right-click menu** (in the box, in a question, opened
  large): Open, **Copy image**, **Save image as…** (`chat_image_copy`,
  `chat_image_save`: below).

## How a screenshot looks (2026-10-31, after the Claude app's)

The maintainer: the Claude Code app's screenshots "have this nice white
tinge to them and they look really crisp". Measured in the Claude desktop
app's own bundle (the private repo's `docs/claude-desktop-screenshots.md`
has the teardown and the numbers) and ported, not copied:

- **The frame** (app.css `.shotframe`, every screenshot in Chat: the box's
  tile, a question's picture, the viewer): a fill (`--yap-shot-fill`: white;
  `#12100d` in the dark, a step under the page) with a soft drop
  (`--yap-shot-drop`), radius 10 px, the picture in it, and a **ring laid
  over the picture's edge** — an `::after` with an inset box-shadow, not a
  border round it — **one device pixel wide** (`--yap-hairline`: 1px, 0.8px
  at 125 %, ⅔ px at 150 %, 0.5px at 200 %…; Claude's steps stop at 2x, 3x,
  4x, so its ring is a 1.5-pixel blur at 150 %). Its colour
  (`--yap-shot-ring`) is **white at 20 % in the dark theme** — Claude's
  exact value, the "white tinge": the picture's outermost device pixels
  lifted (on the fill, `#12100d` → `#41403d`) — and warm ink at 16 % in the
  light; a little stronger on hover.
- **The box's tile** (Composer.svelte): a 120 × 120 px square (Claude's
  7.5rem) whatever the picture's shape, the whole picture contained in it
  (never cropped; the old 52 px strip cropped it), the fill where it doesn't
  reach. ✕ is a 20 px round button out over the top-right corner and the
  size a quiet badge bottom-left, both shown on hover or keyboard focus (✕
  always on a touch screen). Click: large; right-click: the menu.
- **In a question** (ChatMessage.svelte): the pictures over its words, the
  words in the bubble under them (Claude's user turn), right-aligned and
  lined up at the foot. Each as wide as **its own pixels over the device
  pixel ratio** — one image pixel per device pixel, so a snip comes back the
  size it was on screen — at most 480 × 320 px, 240 wide each of several,
  never wider than a bubble (78 % of the column as it is with the thread's
  scrollbar, shown or not, so a scrollbar's width is always left out and
  its coming or going never moves a picture — 16 Nov 2026: it did, a second
  jump a moment after the first; settled 250 ms after a resize) and never
  under a 120 px frame (a small snip sits on the fill).
- **Opened large** (ShotViewer.svelte): a darker scrim
  (`--yap-shot-scrim`), the whole picture 1:1 when it fits the window less
  32 px all round, else as big as fits; the frame and the modal shadow.
  A Code chat's step pictures come paged (2026-11-15): ‹ 2 of 4 › at the
  foot, ← and →, the step's name in the top corner, in
  `--yap-shot-on-scrim` ([yap-code.md](./yap-code.md#a-steps-pictures)).
- **Crisp**: the browser never scales a picture. `chatImages.js` `placed`
  works out, from the picture's size, the box and `devicePixelRatio`
  (followed: `chatShots.svelte.js` `screenPixels`), the exact device pixels
  it's drawn at, puts it there on whole device pixels (centred by whole
  pixels, sized in % of its frame), and asks for that size:
  `http://yapsnip.localhost/<id>?w=<px>&h=<px>`. **`snip/thumbs.rs`** makes
  it — the stored PNG area-averaged (`images::shrink`: every source pixel
  counts) to exactly that size — keeps it beside the image
  (`chat-images/thumbs/<id>-<w>x<h>.png`, 6 sizes an image, the least used
  going), and serves it; the picture's own size is the PNG itself. The
  box's tile is made ahead as a snip, a paste or a drop lands
  (`thumbs::prepare_tiles`, at the main window's scale); anything else the
  first time it's asked for, one at a time. A size that isn't the picture's
  shape, or bigger than it, gets the PNG. **Deleted with the image**: by id
  (`images::delete`: a conversation deleted, Delete all), by the sweep
  (`thumbs::sweep_in`: a thumbnail whose image is gone). Claude's app lets
  Chromium scale the original into its box (`object-fit: contain`) and only
  uses `srcset="… 2x"` on a 2x screen; on Windows' 125 % and 150 % that's a
  rescale.
- **Measured** (`desktop/e2e/chat-shots.spec.js` + `-150`: a made-up 1920 × 1080
  screenshot of a dark editor, the drawn device pixels against its ideal
  area-averaged copy at the same size; mean difference per channel / edge
  contrast against the ideal's): before, at 100 % the tile 3.92 / 1.11
  (aliased, and cropped), a question's picture 2.61 / 0.87 (soft), the
  viewer 2.36 / 1.04; at 150 % 2.27 / 0.88, 2.79 / 0.96, 2.55 / 1.01. Now
  **0 / 1.00 everywhere, at both scalings**: what's on screen is the ideal,
  pixel for pixel. (CDP's emulated device scale factor lays a page out at
  100 % and scales it, which no real screen does: the 150 % specs run
  WebView2 at a real 1.5 with `--force-device-scale-factor`.)

## Copy and save (`snip/copy_save.rs`, phase 2)

- **Copy**: the PNG and a 32-bit `CF_DIBV5` (bottom-up BGRA, sRGB; Windows
  makes `CF_DIB` / `CF_BITMAP` from it for older apps) on the clipboard with
  the formats that keep a dictation's paste out of **Win+V history**, cloud
  clipboard sync and clipboard managers
  (`text_injector::copy_image_privately`), checked by the clipboard's
  sequence number and retried. "Screenshot copied" says it (an alert, so
  the bar shows it when Yap's window isn't in front); the focus goes back
  to the app you were in.
- **Save**: Windows' Save dialog through the dialog plugin, opened in the
  folder used last (`snip_save_dir`; at first Pictures), named "Snip
  2026-10-25 at 14.03.12.png"; the folder chosen is remembered. "Screenshot
  saved" with **Show in folder**.
- A copy or a save from the overlay keeps nothing in `chat-images/`.
- Test runs never touch the real clipboard (a pretend one, read by
  `e2e_snip_clipboard`, `{clear: true}` empties it) nor open the dialog
  (`e2e_snip_save_path` names the file); the robot tests use the real
  clipboard, saved and put back.

## Every snip on the clipboard (2026-10-25)

A snip that goes to Chat is **also copied**, as Windows' Snipping Tool
does, so Ctrl+V pastes it anywhere (Claude Code, a mail): the same copy as
Ctrl on release (`copy_save::copy`: the PNG Chat keeps and a `CF_DIBV5`,
out of Win+V history and cloud clipboard sync, checked by the sequence
number), on its own thread (`snip-copy`) **after** the main window is up on
Chat — the overlay closing and Chat coming up never wait for it. No alert
(the box says it): the thumbnail area shows "Copied · Ctrl+V to paste it
anywhere" for six seconds (`yap-snip-copied {id}`, `chatShots.svelte.js`).
`Last.copied` says it happened.

- **"Copy every snip to the clipboard"** (`snip_copy`, on; Settings →
  Shortcuts, under Snip to Chat; `settingsIndex.js` `snip-copy`). Off: Chat
  only.
- Ctrl on release (copy only, no Chat) and Ctrl+S (save) are unchanged; several
  kept with Shift: the last of them is the one copied.
- A picture **pasted or dropped** into Chat (`attach.rs`) is never copied
  back: it came from the clipboard or a file.

## The screenshots waiting in the box (`snip/waiting.rs`, 2026-10-25)

Before, only the page held the screenshots waiting in Chat's box, so a
Voice Assistant question (`assistant::heard` → `turn::chat_turn`) went
without them. **Rust keeps them now**, and the page follows:

- **One box, in one conversation** (`Waiting {conversationId, images}`), as
  the page has it: where a snip landed, then whichever conversation Chat
  shows (`chat_view_state` → `waiting::viewing`: the box goes with it, as
  the page's does). A snip landing in a new chat while the box waits in a
  conversation starts it afresh (the page's `newChat`); landing in a
  conversation adds. At most 4. Ids and sizes only; not saved (a restart
  starts empty; never-sent PNGs are swept after a day as before).
- **In**: a snip landing (`waiting::landed`, before `yap-snip`), a paste or
  a drop (`chat_image_paste` / `chat_image_drop`: `waiting::added`).
- **Out**: the box's ✕ (`chat_waiting_remove`), "New chat" and "Send
  without the screenshot" (`chat_waiting_clear`), a typed question
  (`chat_send` takes the ids it sends; a failure before the answer — not a
  newer question replacing it, not ■ — puts them back, as the page gives the
  question back), a spoken question (`waiting::take_for_question`: all of
  them, with their conversation; a file the sweep removed is left out).
- **The page** (`chatShots.svelte.js` `waitingShots`): follows
  `yap-chat-waiting {conversationId, images}` (listened once per window,
  read with `chat_waiting_get` each time Chat opens) and changes its copy at
  once too (Send, ✕), so the box never lags; `chatState`'s `attached` is
  that list.
- **A spoken question with screenshots** (`assistant.rs` `answer`): goes to
  the conversation they wait in (not `choose_conversation`'s), through the
  typed path's image steps — `vision::reads_images`, `turn::prepare` (the
  provider's size and per-request cap), `turn::with` around `chat_turn` —
  so the question is saved with them and shows in Chat with its thumbnails
  (the Chat view reloads it on `asked`); the box clears; the answer is
  spoken as usual. **A model known not to read images** (the on-device one,
  GPT-OSS…): nothing goes — the screenshots stay, the question goes into the
  box (`yap-chat-dictation {send: false}`), Chat comes up with its line (the
  switch, "Send its text instead", without), and an alert says so
  (`assistant::cant_read`). A server that turns the image down: that model
  is a "no" from then (`vision::refused`), the screenshots back in the box,
  the same. Another failure: the screenshots back in the box, "couldn't
  answer" as ever. "Open Teams" said with a screenshot waiting opens the app
  and leaves it.
- A **dictation into the Chat box** (its mic, or the hotkey while the box
  has the focus) is unchanged: the words go in beside the screenshot and
  Enter sends both.

## After saying "snip", Yap listens for the question (2026-10-25)

When a snip started by voice (`Origin::Voice`: "snip" said as a whole
dictation or Voice Assistant question) **lands in Chat**, a Voice Assistant
question starts by itself, as if its shortcut had been pressed
(`snip::listens_after`, pure; `pipeline::listen_after_snip` →
`Shared::listen_after_snip`): the start chime, the capsule saying **"Ask
about this screenshot…"** (`assistant::about_screenshot` → `yap-assistant
{phase: listening, about: "screenshot"}`), and the question takes the
screenshot as above.

- **It ends** as a spoken question does: either key pressed — the
  assistant's shortcut or the dictation key that said "snip" (a recording's
  destination is fixed at its start) — or ✓ on the capsule; in push-to-talk
  nobody holds it, so a key pressed joins it and its release ends it, a tap
  or a hold (`gesture::State::Joinable` / `JoinHeld`). **Never on a pause**
  ("Stop listening when I pause" went on 25 Oct, `41b55aa`).
- **Esc** (the main window's Chat view, `chat.assistantListening`) or **✕**
  on the capsule cancel it (`cancel_recording`); the screenshot stays in the
  box.
- **Not** while the Voice Assistant is off (a meeting records or a call is
  on, `assistant::is_off` — quietly: the snip just waits in the box), nor
  after a cancelled snip (Esc in the overlay), a copy or a save (they never
  land), nor with a dictation still recording or transcribing.
- **"Then listen for my question"** (`snip_listen`, on; Settings →
  Dictation, under "Say 'snip' to take a screenshot", shown while that's
  on). `Last.listened` says it started.
- A test run has no microphone: the question is staged (`e2e_snip_question
  {text, listenMs}`) and asked the robot's way (`Robot::ask_assistant`,
  "listening" about the screenshot for `listenMs`).

## Which models read images

`ai_model_status` says `images` (true / false / null) and `imagesSwitch`
for the Chat model (`snip/vision.rs`), most certain first:

1. **a refusal this session**: a server that turned an image down
   (`vision::is_image_refusal`: OpenRouter's "No endpoints found that support
   image input", llama-server without its projector, a 400 naming
   `image_url`) makes that model a "no" until restart;
2. **the provider's own list** (`model_catalog`, `CatalogModel.vision`):
   Anthropic's `capabilities.image_input.supported`, Groq's and
   OpenRouter's input modalities;
3. **family rules** where the list doesn't say: every Claude model; every
   `gemini-*` chat model; OpenAI's GPT-4o, 4.1, 5.x, 6, o1, o3, o4-mini (not
   gpt-oss, o1-mini, o3-mini, 3.5); ids that say so ("vision", "vl",
   "llava", "pixtral", Groq's `qwen3.8`); **the on-device model: yes
   when its projector is downloaded and "Read screenshots on this PC" is
   on** (phase 3, `local_llm::vision::reads_images`: loaded or not — it
   loads when a screenshot goes to it), else no.

Anything else — a self-hosted server, an id nothing says about — is **not
known**: Chat lets it try, and a refusal teaches it.

When the model can't: one amber line above the box, "**GPT-OSS 20B can't
read images.** [Use Qwen3.8 27B on Groq] [Choose another model…] Send
without the screenshot", Send waiting meanwhile. The switch
(`vision::suggest`) is the same provider first (same key, no setup), then
every provider with a key in Settings' order; each provider's pick is Yap's
curated one its live list has (`PICKS`: Groq `qwen/qwen3.8-27b`, Anthropic
`claude-haiku-5-5`, Gemini `gemini-3.6-flash`, OpenAI `gpt-5.6-luna`,
OpenRouter `openai/gpt-5-mini`), else its list's first model that reads
images. One click: `chat_set_model`, the copies for the new model made
(`chat_images_prepare`). No provider has one: "None of your models can:
Claude, Gemini and OpenAI models can. [Connect one…]" (the model picker).
`chat_send` refuses a question with screenshots to a model known not to
read them (`vision::CANT_READ`), and turns a server's refusal into
`vision::COULDNT_READ`: the page shows the line instead of an error, the
question and its screenshot back in the box.

**Earlier screenshots** never go again to a model known not to read
images (switched to after a question with one): each is a line
(`turn::with_history_images` with the model). One Yap knows nothing about
that turns them down on a follow-up (a question without screenshots of
its own) is learned to be a "no" there and then (`vision::refused`), and
the step is asked again with each said in that line
(`turn::without_images`, `chat/tools/agent/step.rs`, 2026-10-30): until then
every follow-up to it failed, and the refusal was never learned.

## The on-device model reads screenshots (phase 3, 2026-10-28)

The maintainer's ask: screenshots asked about in Chat, free and on his own
PC. Qwen3.5 is a vision-language model: with its **projector** (a second
GGUF) llama.cpp's server takes the same `image_url` parts as the cloud, so
`snip/turn.rs` needed no change — the model, its server and the switch did
(`ai/local_llm/vision.rs`, [ai-models.md](./ai-models.md)).

**Found first, by hand** (llamafile 0.10.6 as Yap pins it, Yap's server
arguments, the 4B's Q4_K_M from Yap's folder, bartowski's
`mmproj-Qwen_Qwen3.5-4B-f16.gguf`; RTX 5070 Ti 16 GB, with a game running on
it, so times vary by a tenth or two):

| | without the projector | with it |
|---|---|---|
| starts with MTP (`--spec-type draft-mtp`) | yes | **yes**: "loaded multimodal model", then "speculative decoding context initialized" |
| load (ready on `/health`) | 3.1 s | 4.4 s (5.1–8.8 s with the game busy on the card) |
| on the card | ~4.4 GB | ~5.2 GB (its weights 641 MiB, its compute buffer 223 MiB) |
| a dictation's cleanup, back to back (`eval --cleanup`, 96) | 176 ms mean | 180 ms mean |
| a screenshot question, its own request | — | 0.33–0.66 s (a 900×700 receipt: 657 tokens, encoded in 94–134 ms); 1.1–1.5 s for a long answer |
| the projector on the processor (`--no-mmproj-offload`) | — | 2.2–6.4 s a question, the model's speed unchanged |

So: it works, MTP included, and the projector costs a dictation nothing
while it's loaded — but **memory and load time**. Hence:

- **An optional download**, offered where it makes sense: Settings →
  Language Models → the on-device models ("Read screenshots on this PC":
  Download (642 MB), then the switch, where it runs and Remove), and Chat's
  line when a screenshot meets the on-device model without it: "**Qwen3.5
  4B can read screenshots on this PC** with a 642 MB download: free, and
  the picture never leaves it." [Download it (642 MB)] — its progress in
  the line — beside "Send its text instead" and a cloud model that reads
  images. Switched off: "Reading screenshots on this PC is off." [Turn it
  on]. Only for a model Yap has a projector for (the 4B so far).
- **Loaded only while it's needed**: a screenshot to the on-device model
  loads it (`vision::ensure`, before the question goes): the model started
  with it, or — running without it — restarted with it once no dictation
  or answer uses the model (a dictation during the restart waits for the
  model, "Loading the AI model…" on the bar, as for any load). It stays
  until the model is freed for being idle; the next load is without it.
  The question waits ~4–5 s the first time.
- **Never in the model's way on the card**: on the graphics card only when
  the model as planned (context, MTP, KV cache) and the projector fit in
  the card's room together; else on the processor (slower answers about
  screenshots, the model untouched). On the processor tier, the processor.
- **A start with it that fails**: not tried again this session, the model
  back without it, and Chat's line says "couldn't load its screenshot
  reader", with "Send its text instead". A server that turns an image down
  is still a refusal (`vision::is_image_refusal`).
- The picker's "Reads images" tag on the on-device row once it's
  downloaded and on (`local_llm_status` `readsImages`); a copy for the
  model on this PC is still 1,024 px on its long edge (`images::long_edge`),
  and earlier screenshots aren't sent again to it (`turn::history_budget`).

**Measured against today's OCR path** (`yap.exe eval --vision`,
[model-evals.md](../model-evals.md#the-on-device-model-reads-screenshots-28-oct-2026)):
the 4B with its projector answered every screenshot question; with
Windows' OCR text it got the ones whose answer is in the text and was
wrong where the layout or the picture says it — a receipt's prices in
columns, a chart's bars, which switch is on.

### "Send its text instead" (`snip/ocr.rs`, phase 2)

The line also offers **Send its text instead** (the first button when no
connected provider has a model that reads images): the screenshots' text,
read **on this PC** by Windows' own OCR (`Windows.Media.Ocr`: free,
offline, in every Windows 10 and 11), goes after the question in their
place, to any model — GPT-OSS, the on-device model.

- `chat_send(images, asText: true)`: Rust reads each screenshot
  (`OcrEngine::TryCreateFromUserProfileLanguages`, else the first language
  Windows has text recognition for; a picture bigger than
  `MaxImageDimension` made smaller, a small one twice as big — smoothly: on
  a fixture of 13 px Segoe UI, 2× bilinear read "settings.json" where 1×
  and a blocky 2× lost its dot), tidies the lines (`assemble`; a hex code
  read "Ox80070005" gets its zero back, `fix_hex`), and sends
  `compose(question, texts)`: the question, then "[Text read from the
  screenshot on this PC, sent instead of the picture]" and the text (≤
  12,000 characters). No image part goes; the vision check is skipped.
- The question is saved as sent; its screenshots stay with it marked
  `asText` (`ChatImage.asText`), so the thread still shows what was asked
  about ("Sent as text" on the thumbnail) and the bubble folds the text
  under the question ("Text from the screenshot", `chatImages.js`
  `splitScreenText`). A new conversation is named by the question's own
  words (`ocr::question_of`). The reply's `question` is the saved text.
- No text in it: "No text found in the screenshot"; no OCR language on the
  PC: "Windows' text recognition isn't set up on this PC: add a language in
  Settings → Time & language" — the question and screenshot back in the box.
- Logs: line and character counts, never the text.

### The "Reads images" tag (phase 2)

The Chat model picker (each provider's rows, Recent, search, a self-hosted
server's models) and Settings → Language Models → Chat & Voice Assistant's
model list tag the models that read images, "Reads images". The page asks
Rust (`chat_models_read_images`, every model a picker shows in one call a
moment after it draws: `stores/visionTags.svelte.js`), so the tag says
exactly what Chat sends by — a refusal this session, the provider's list,
the family rules — for cloud and on-device models alike (the on-device
model never has it). Asked afresh each time the picker opens. Searching
"images" or "vision" in the picker finds them. Dictation Cleanup's list
doesn't show it (a screenshot never goes there).

## A question's screenshots on their way (`snip/turn.rs`)

- Every provider takes the same OpenAI-style part, `{"type": "image_url",
  "image_url": {"url": "data:image/png;base64,…"}}`, in a user message:
  the images first, then the text (Anthropic's advice); **the text first for
  OpenRouter** (its advice); OpenAI's gets `detail: "auto"`.
- `chat_send(images: [ids])` checks the model, fits the copies
  (`turn::prepare`, off the async runtime) and runs the turn inside a
  task-local (`turn::with`); the two places that put the question in a
  request — `tools::tool_loop` (every step re-sends the messages) and
  `llm::note_chat` (a model without tools) — call `turn::attach`, which
  makes the question's message a content array. `chat_turn` saves the
  question with its images (`chats::append_question`). Outside a turn with
  screenshots nothing changes.
- **Earlier screenshots** (`turn::with_history_images`): the newest 3 in
  the history window are sent again (fewer within the provider's cap: Groq
  takes 3 a request in all), each older one becomes "(An earlier
  screenshot, not sent again.)", a removed one "(A screenshot was here; it
  was removed.)". None to a model on this PC. A screenshot of the window in
  front (the Voice Assistant's, source "window") goes again only where the
  window itself may go now (`assistant::screen::window_may_go`): one taken
  for a model on this PC is a line, never a picture, to a cloud model
  without "…with cloud models too" (2026-10-29).
- **Sizes per provider** (`images::fit_for`, 2026-10-25, after Groq
  answered 413 "Request Entity Too Large" to a question re-sending three
  2,000 px game screenshots): each copy at most the provider's long edge and
  `max_bytes` (Groq 2.8 MB and Anthropic 3.6 MB before base64, under their 4
  and 5 MB base64 caps; others 4 MB), and a request's images together at
  most `request_bytes` (Groq 4.5 MB, Gemini 13, Anthropic 18, others 12):
  several of the question's own share it (`Fit::cap_for`), and earlier
  screenshots go again only while there's room, newest first
  (`turn::within_room`). A copy too big as a PNG for its cap goes as a JPEG at
  the same size before it's made smaller (`images::fit_png`, `encode_jpeg`:
  Windows' own encoder, quality 0.9; 12 Dec 2026 — twelve 1578 px game frames
  at a megabyte each went at 887 and 665 px, small text unreadable; a 1.5 MB
  frame is ~0.3 MB as a JPEG). A 413 that still happens reads "That was too big
  for the AI provider…" (`core/aiErrors.js`).
- A request carrying images gets at least 45 s (`llm::IMAGE_TIMEOUT`: the
  upload). Code that reads a message's text accepts parts
  (`turn::text_of`). A model evaluation's log has each image as its size
  (`turn::redact_images`: "data:image/png;base64,<183 KB>").

## Screenshots on disk (`snip/images.rs`)

- `<data>/chat-images/img_<16 hex>.png` (portable: `<exe>\Data\…`), written
  atomically; `chats.json` keeps `ChatImage {id, w, h, bytes, source}` on
  the question (`ChatMessage.images`, only when there are some) — never
  pixels. Ids are checked everywhere (`is_id`): no path can hide in one.
- **Kept**: with their conversation (`chats::delete_many` deletes its
  screenshots after the store write), and for "Keep chat screenshots"
  (Settings → Privacy & data, `chat_image_days`: 7 / 30 (default) / 90 /
  0 = forever; anything else counts as 30). The sweep (`images::sweep`, at
  launch and daily, and at once when the setting changes) deletes files past
  it, an image no conversation refers to (a snip never sent) after a day,
  and leftover temp files — and the thumbnails of every image gone
  (`thumbs::sweep_in`; `images::delete` takes an image's with it). **A
  picture shared into the conversation** (`share_files`, `chat/shares.rs`,
  2026-11-08: a file's on this PC, source "file", or one of a turn's from
  the web, "web"; an agent's report's pictures too) is stored the same way
  and referred to by its answer's (or report marker's) `files`, so the sweep
  keeps it and its chat takes it (`ChatMessage::image_ids`); its thumbnails
  as any picture's (the large one at the thread's width). A grid's tile is
  **filled** (`?w=&h=&fit=cover`, `thumbs::get_cover`): the picture's middle
  of the tile's shape (`cover_crop`, as CSS's `object-fit: cover`),
  area-averaged to exactly the tile's device pixels, kept as
  `thumbs/<id>-<w>x<h>c.png` beside its other sizes (pruned, swept and
  deleted with them); never enlarged — a tile bigger than that part gets the
  PNG, the browser filling it. **A
  picture Chat showed from the web** (`chat/pictures.rs`, 2026-10-31) is
  stored the same way (`attach::keep`, source "web") and referred to by its
  answer's `pictures` (`chats::image_ids` counts those too), so it's kept,
  swept and deleted with its chat like a screenshot. **A Code chat's
  screenshots are also files** its Claude can read or hand to a helper
  (18 Nov 2026, `agents/shots.rs`: `code-shots/<chat>-<createdTs>/shot-<n>.png`,
  given to its runs with `--add-dir`): copies, gone when their picture here
  goes (`images::delete` and the sweep take them), the chat's folder with
  the chat, every one with Delete all… ([yap-code.md](./yap-code.md)).
- **Settings → Privacy & data → Chat screenshots** (2026-10-25) says where
  they are — Yap's own folder, never Pictures (a snip goes elsewhere only
  when it's saved: Shift, Save image) — with **Open folder**
  (`chat_images_open_folder`, never in a test run) and **Delete all…**
  (`chat_images_delete_all`, asked first: every file, the waiting box
  emptied, `yap-chat-images-deleted` → Chat reads the open conversation
  again, its pictures "removed"); `chat_images_usage` is `{count, bytes,
  folder}`.
- **The copy a model gets** (`fitted`): never the stored PNG changed; long
  edge ≤ 2,576 px for Claude, 3,072 for Gemini, 2,048 for OpenAI, Groq and
  OpenRouter, 1,024 for a model on this PC (`long_edge`), area-averaged
  (`shrink`), re-encoded, smaller again while over 4 MB; made in the
  background as the snip lands (`prepare`) and kept in memory (the last 12):
  Send is instant.
- **Privacy**: never logged (sizes, counts and timings only; `privacy/log_privacy.rs`
  now also flags `png`, `rgba`, `bgra`, `pixels`, `data_url`), never synced,
  not in the local API or the MCP server; an image leaves the PC only inside
  the Chat request you send (and that conversation's follow-ups). Phase 2:
  the OCR text is read on this PC and never logged (counts only); a copy
  stays out of Win+V history and cloud clipboard sync; the window list is
  rects only; a pasted or dropped picture is decoded and stored again, so
  nothing but a PNG lands in `chat-images/`.

## When capture can't work

- **The secure desktop** (UAC prompts, the lock screen): no app can capture
  it, and Yap's shortcut doesn't fire there.
- **Protected content**: DRM video and windows that ask to be left out
  (`WDA_EXCLUDEFROMCAPTURE`: some password managers and banking apps) come out
  black or missing — exactly as the frozen picture shows them.
- **Windows' "Let desktop apps take screenshots" off**: WGC fails, GDI
  takes over (SDR only; logged).
- Nothing captured at all: "Couldn't take the screenshot" (an alert,
  `alert::snip_failed`), saying the two cases above. The Shortcuts row's
  hint says them too.

## Tests

- **Unit** (`cargo test`): `snip/hdr.rs` (every half; the round trip at five
  white levels; a light grey isn't white; out of gamut, NaN, highlights; a
  frame row by row), `snip/geom.rs` (drags any way, clamping, the 6 px
  minimum, physical pixels at 100–200 %, a monitor left of the primary,
  frames of another size, the crop, the label; phase 2: a box across two
  monitors and one left of and above the primary, its pieces, a click, the
  window under a point, the picture put together from two frames — one
  scaled — with black off them), `snip/overlay.rs` `Select` (a drag across
  monitors, a click and Enter, Space and Alt picking windows, Ctrl and
  Shift — onto the bar's tray, `Action::Keep` —, Ctrl+C / Ctrl+S, the
  label and hint), `snip/tray.rs` (the first shot says where they all go, a
  shot dropped), `bar.rs` (the tray shows and takes clicks bar on or off),
  `snip/pick.rs` (which
  windows can be picked), `snip/copy_save.rs` (the DIB, the file name, the
  folder), `snip/attach.rs` (picture names, PNG and a BMP through Windows'
  decoder, see-through on white), `snip/ocr.rs` (the lines, the question
  with its text and its title, scaling for the engine, the hex fix, and
  **Windows' real OCR on a fixture**, `snip/fixtures/ocr-error.png`: a
  made-up dialog's "Error 0x80070005: Access is denied." — it says so and
  passes on a PC with no OCR language), `snip/images.rs` (ids, PNG
  round trip, per-provider sizes, area averaging, fitting, the sweep and
  retention, deleting with a conversation — its thumbnail too),
  `snip/thumbs.rs` (contained, never enlarged, the tile at 100 / 125 / 150 /
  200 %; only the picture's own shape and smaller; made at its size from
  the whole picture, kept, deleted by id and by the sweep; six sizes an
  image, the least used going), `snip.rs` `thumb_size` (the query), `snip/turn.rs` (request shapes
  per provider, only the question gets the images, the task-local,
  redaction, which earlier images go again), `snip/vision.rs` (family rules,
  the lists first, refusals, the switch), `snip/overlay.rs` (the dim, the
  pill, the colours against app.css), `snip.rs` (the voice phrases and their
  negatives), `model_catalog` (the lists' vision flags), `input_hook`
  (Win+Alt+S, its clashes).
- **e2e** (`desktop/e2e/snip.spec.js`, 11 tests in phase 1): fake monitors through
  `e2e_snip` (a 1280×720 HDR one at 240 nits through the real FP16 path, a
  960×540 one at 150 %), the hidden overlay driven by `e2e_snip_input`, how
  it went from `e2e_snip_last`: the snip in a new chat with its pixels exact,
  Enter on an empty box, no one-tap prompts, Esc / right-click / a click, the
  conversation Chat shows, the "can't read images" line and its switch, a
  server's refusal, saying "snip", the Settings rows, ✂ / + / the in-page
  shortcut, retention and deletion. `desktop/e2e/support/png.js` reads PNGs with
  Playwright's own pngjs; the fake AI records `images` and can refuse them
  (`rejectImages`). Phase 2 (19 tests in all): a click and Enter take the
  whole monitor (the HDR one's colours converted back); Space and Alt pick
  fake windows (`e2e_snip {windows}`) on either monitor, and over none the
  monitor; a box dragged from one fake monitor into the other is put
  together from both, black below the shorter; Ctrl on release and Ctrl+C
  copy (a pretend clipboard, `e2e_snip_clipboard`), Ctrl+S saves
  (`e2e_snip_save_path`, the folder remembered), Home still showing; Shift
  puts shots on the bar's tray, each next snip a fresh capture, all landing
  in Chat together (the tray's Send to Chat, ✕ and a shot's ✕ too); a chat
  screenshot's menu copies and saves it; a picture pasted (a synthetic paste
  event carrying a PNG) and files dropped (`e2e_drag_drop`: Tauri's
  drag-drop event — a PNG, a JPEG through Windows' decoder, a text file
  left out) go in and on to the model; "Send its text instead" with a fake
  OCR text (`e2e_snip_ocr`) to GPT-OSS, folded in its bubble, and "No text
  found"; "Reads images" in the picker and Settings' Chat list (not
  Cleanup's). The clipboard and the voice (25 tests in all): a snip to
  Chat lands on the pretend clipboard too (the very PNG, "Copied · Ctrl+V…"
  in the box), Settings → Shortcuts' switch off stops it, a pasted picture
  isn't copied back; a waiting screenshot plus a question asked out loud
  (`e2e_assistant_ask`): the fake AI gets the image part and the question,
  the box clears (Rust's too, `chat_waiting_get`), the bubble has the
  thumbnail; a dictation into the box sends both with Enter; GPT-OSS:
  nothing sent, the question and screenshot in the box with the line; ✕
  then a question: no image; "Snip." dictated → the overlay → Chat → a
  question listened for by itself ("Ask about this screenshot…" on the
  capsule, the transcript staged with `e2e_snip_question`) → sent with the
  image; during a call, and after Esc in the overlay, nothing listens.
- **Unit**, 2026-10-25: `snip/waiting.rs` (land / add / remove / take /
  put back, per conversation, cleared on send, the box following Chat),
  `snip.rs` `listens_after` (voice and landed, not in a meeting, not after
  a cancel, the setting), `dictation/gesture.rs` (Yap's own recording: a
  key joins it, its release ends it, tap or hold).
- **Phase 3, 2026-10-28**: unit — `ai/local_llm/vision.rs` (the projector
  table, the card rule, its arguments, the log, the setting),
  `local_llm::is_model_file` (no `mmproj-…` among the models),
  `ai/eval/vision.rs` (the cases file and every screenshot, the judging);
  e2e `desktop/e2e/local-vision.spec.js` (3 tests, a stand-in sidecar and a fake
  projector download): Chat on the 4B with a screenshot offers "Download it
  (642 MB)" beside "Send its text instead", its progress in the line, then
  the question goes with the picture and the model loaded its projector for
  it; a model running without it is restarted with it, never while a
  dictation is going on; Settings' switch (off: Chat's "Turn it on"),
  Remove, the download there; the picker's "Reads images" on the 4B. The
  model evaluations (`yap.exe eval --vision`, model-evals.md).
- **e2e, how they look** (2026-10-31, `desktop/e2e/chat-shots.spec.js` at 100 %,
  `desktop/e2e/chat-shots-150.spec.js` at a real 150 %; the tests in
  `desktop/e2e/support/chat-shots.js`, the measuring in `desktop/e2e/support/sharpness.js`;
  4 each): the box's tile — a 120 px square, Rust's thumbnail at its device
  pixels (120 × 68 / 180 × 101 for a 16:9 screen) drawn 1:1 and kept in
  `thumbs/`, the ring's colour and width per theme read from `::after` and
  from the screen's own pixels (the fill lifted on the top row only), ✕ and
  the size on hover out over the corner, ✕ takes it out; a question's
  pictures — a small snip at its own pixels, a screen as a thumbnail at its
  device pixels within 480 × 320, two side by side within 240 each, lined up
  at the foot; the menu on the tile (Copy image), a sent picture (Open) and
  the viewer (Save image as…), the viewer 1:1 for a small picture and a
  thumbnail at its device pixels for a screen; and the measuring above
  (fails over a mean difference of 1). Named screenshots at the device's own
  pixels, light and dark (`test-results/app/screenshots/chat-shots/`).
  `snip.spec.js`: the tile's thumbnail at 120 × 60 for a 200 × 100 snip,
  and a screenshot's thumbnails gone with it (the 7-day sweep, a deleted
  conversation).
- **Real-app robot** (`desktop/e2e-real/snip.real.js`): real monitors, a real drag
  (`yaprobot snipdrag`, only onto the robot's own overlay) over swatches on
  an Edge page on each monitor: every swatch within ±2, the overlay within
  150 ms; a real Esc cancels and the focus goes back. Phase 2: a real click
  takes the whole monitor and Enter (`yaprobot snipkey … enter x y`) the
  one under the pointer, every swatch where it is; Space then a real click
  picks the Edge window — exactly its DWM frame (`yaprobot framerect`); Ctrl
  held as a real box is let go (`snipdrag … ctrl`): on the real clipboard
  the very PNG, a DIB and the privacy formats (`realtest_clipboard
  checkSnip`), and a real Ctrl+V in Chat's box pastes it back pixel for
  pixel. On the maintainer's PC (two 2560×1440 monitors, one HDR at 240
  nits), 25 Oct: 5 of 5 (twice), the overlay up in 92–101 ms (debug build), a
  window of 12–13 on screen picked exactly. 2026-10-25 (written, not yet
  run): a plain real snip goes to Chat and onto the real clipboard too —
  `checkSnip`: the very PNG, a DIB, the privacy formats.

## Not done yet

- **Phase 2, left**: a magnifier; HDR highlight roll-off; a "Reads images"
  filter switch in the picker (searching "images" finds them now); a JPEG
  fallback for photo-heavy snips (a big photo dropped in is stored as a PNG,
  sent fitted); an "Also save each snip" setting (copying is done:
  "Copy every snip to the clipboard"); a true capture of
  a window alone (an occluded one: WGC `CreateForWindow`) — Space picks
  what's on screen in its frame; the window pick's child controls.
- **Phase 3, left**: projectors for the other Qwen3.5 sizes (0.8B, 2B, 9B:
  bartowski's repos have them, untried) and a GGUF of the person's own
  (its `mmproj-…` beside it); vision detection for Ollama / LM Studio /
  llama-server (they're "not known": Chat lets them try); a "Loading the
  screenshot reader…" line in Chat while the model restarts with it (the
  usual "Still working…" after 8 s says so for now); not yet tried by hand
  in the dev build (the e2e suite drives a stand-in sidecar).
- The Voice Assistant's window in front (2026-10-29): what's on screen in
  the window's frame when the question ends, as Space picks it — a window
  moved over it meanwhile is in it; not yet a capture of the window alone
  (WGC `CreateForWindow`). Not yet tried by hand with a real microphone.
- Snips in the Voice Assistant: done 2026-10-25 (a waiting screenshot goes
  with a spoken question; after saying "snip" Yap listens). Not yet tried
  by hand with a real microphone: the start chime after the snip, either
  key ending it, push-to-talk's join-and-release.
