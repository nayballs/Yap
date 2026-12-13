# Build and test

Feature flags, running in dev, the dev → nightly → stable workflow, CI, the end-to-end UI suite and the real-app robot tests, plus test mode (`shell/e2e.rs`) and robot mode (`shell/realtest.rs`). The guides are [`docs/e2e-tests.md`](../e2e-tests.md) and [`docs/model-evals.md`](../model-evals.md); the speaker engine's tests are in [speakers.md](./speakers.md).

[Architecture index](./README.md) · [CLAUDE.md](../../CLAUDE.md)

## Where the desktop app's build lives (2026-11-04)

The desktop app is the folder `desktop/`, laid out as a standard Tauri app:
`package.json` (its own packages and scripts), `index.html`, `vite.config.js`,
`svelte.config.js`, `src/` and `src-tauri/`, with its tests beside them
(`e2e/`, `e2e-real/`). The repository is an **npm workspace** around it:

- `npm ci` at the root installs every package into the root's `node_modules`
  (one `package-lock.json`), the desktop's and the root's own (Playwright,
  which the phone's tests use too).
- The root's scripts run the desktop's: `npm run tauri dev` is
  `npm run tauri -w desktop -- dev`, so the Tauri CLI, Vite and `tauri.conf.json`'s
  `beforeDevCommand` all run in `desktop/`, and paths given to them (`-c
  src-tauri/tauri.nightly.conf.json`) are from there.
- The release and nightly builds give `tauri-action` `projectPath: desktop`;
  CI's Rust steps run in `desktop/src-tauri`.
- Build output stays where it was relative to the app: `desktop/dist/`
  (Vite), `desktop/src-tauri/target/` (Cargo, unless `CARGO_TARGET_DIR`, as
  dev.bat's `<drive>:\t`). Test output stays at the root, `test-results/`.
- `scripts/` stays at the root (the "Yap - Dev" shortcut runs
  `scripts\dev.bat`), and so do `evals/` (the model evaluations' cases, read
  from the repo root) and `docs/`.

A checkout from before the move keeps folders git no longer tracks
(`src-tauri\gen`, `dist`); `.gitignore` still ignores them, and they can be
deleted.

## Build, run & feature flags (important)

Cargo features in `desktop/src-tauri/Cargo.toml`:

| Feature | Effect |
|---------|--------|
| *(default)* | **STUB** — no `transcribe-rs`. `cargo check` stays fast. The app runs but returns placeholder text. |
| `engines` | Real multi-engine STT: `transcribe-rs` with **whisper-vulkan** + ONNX + **ort-directml**. Whisper runs on the GPU via **Vulkan** (any GPU), ONNX via DirectML; CPU fallback with no GPU. **This is what release + nightly builds use.** |
| `whisper` | Back-compat alias for `engines`. |
| `custom-protocol` | Required for release/standalone builds — embeds the frontend. `tauri build` sets it automatically. |

GPU policy: **UNIVERSAL, no CUDA.** Whisper → **Vulkan** (NVIDIA/AMD/Intel; `vulkan-1.dll`
ships with the GPU driver), ONNX → **DirectML** (any DX12 GPU). Same approach as **Handy**
(`references/Handy`, whose Windows target is `["whisper-vulkan","ort-directml"]`). Building
`whisper-vulkan` needs the **Vulkan SDK** at build time (glslc + headers + loader) — install
from https://vulkan.lunarg.com locally; CI uses `humbletim/install-vulkan-sdk`. No nvcc /
CUDA arch list. One small installer, GPU on every GPU.

`ort` is built **without its `copy-dylibs` feature** (2026-11-12; `Cargo.toml` and the
vendored transcribe-rs's, which must list the same features). ort-sys's build script
copies `DirectML.dll` beside the executable by counting folders up from `OUT_DIR`, and
Cargo 1.100's new build layout made that a folder that isn't there: an `engines` build
failed at `ort-sys` on any PC where Windows allows symlinks (Developer Mode), and
elsewhere the DLL landed in the wrong folder. Yap loads Windows' own DirectML either way
(`stt::fix_directml_stub`), so the copy was never wanted. A new dependency that pulls in
`ort` with its default features brings it back: `cargo tree -i ort-sys -e features`
shows `copy-dylibs` when it has.

**yap.exe's main thread has an 8 MB stack** (2026-11-15; `build.rs`, `/STACK:8388608`
for MSVC binaries). Tauri runs every sync command, and the setup, on the main thread
through one generated handler, and a debug build gives each command's locals a slot of
its own there, so the frame grows with every command added. With Windows' 1 MB a debug
build (Yap - Dev, the e2e suite) crashed as its first window's commands came in —
"thread 'main' has overflowed its stack" in the run's `stdout.log` — once routines and
spreadsheets landed together. It's only reserved; a release build uses what it did.
That crash again means the frame grew past 8 MB: move commands' heavy locals off the
main thread (an `async` command runs on the async runtime) before raising it.

### Run in dev (what we use)
Use **`scripts/dev.bat`** ("yap.dev") — it runs `npm run tauri dev -- --features engines`
(the **real** GPU pipeline; needs the Vulkan SDK installed), or the fast no-GPU stub by itself
when `VULKAN_SDK` isn't set. Dev hot-reloads the frontend on every edit (Vite on **:51437**).
It runs behind the launcher's animated screen (below).
A **"Yap - Dev"** desktop shortcut launches it; the plain **"Yap"** desktop shortcut is the
*installed* app (it follows the nightly channel).
**It always runs the latest main** (2026-10-17): before starting, dev.bat runs
`scripts/dev-update.ps1`, which fast-forwards the checkout to `origin/main` (putting back
files whose only change is line endings — the Tauri CLI rewrites `desktop/src-tauri/Cargo.toml` —
listing what's new, and running `npm install` when `package-lock.json` changed), then
dev.bat starts its updated self afresh (cmd reads a running batch file line by line, so
reading on in a rewritten one would go wrong). It skips the update and says why on another
branch, with real local edits, offline, or when it isn't a fast-forward — Yap still starts.
It then stops any AI app's `yap.exe mcp` helper running from the dev build's own exe
(`<drive>:\Builds\yap-dev\debug\yap.exe`), which would otherwise make the build fail with "Access is
denied" (see `integrations/mcp_clients.rs`).
So merged work reaches the maintainer's dev build by pushing to main; never fast-forward
that checkout by hand while Yap - Dev runs.

#### The launcher screen (`scripts/dev-launcher.mjs`, 2026-10-31)
dev.bat runs both its steps through a Node launcher (plain Node, no dependencies) that
replaces the wall of log lines with one animated screen, so a two-minute link never looks
hung: the Yap mark in half blocks with 24-bit colour (the mouth yaps and the three arcs
appear one after another while it works; calm when running, mouth shut on an error), the
"Yap · dev" wordmark, the commit it runs and a waveform like the Yap bar's. Then the stages:
- **Updating from GitHub**: dev-update.ps1's result (up to date / N new commits with their
  titles / not updated and why, npm install). dev.bat's first pass runs the script with
  `--update`, leaves the screen up and writes the result to `last-update.json`; the second
  pass (after the re-exec) reads it back, matched by `YAP_DEV_RUN`. Without Node the first
  pass runs dev-update.ps1 bare, as before.
- **Starting Vite** → **Compiling Rust** with a real bar: cargo's own `Building [...] N/M`
  (`CARGO_TERM_PROGRESS_WHEN=always`, which the Tauri CLI also sets) for the dependencies;
  yap's own crate and the link of `yap.exe` (they sit at M-2/M and M-1/M for a minute or
  more) move by time against the last build here, "Linking yap.exe · 0:35 of ~1:20". The
  timings live in `timings.json`, per stub / engines build. → **Launching** → **Running**:
  uptime, hot reloads (Vite's `hmr update`) and Rust rebuilds with their files, the app log's
  warning and error counts. A Rust edit ("File … changed. Rebuilding application…") goes
  back to the bar.
- **Errors** (`error[E…]`, `could not compile`, a panic while building, npm / Tauri errors,
  Vite's port taken, `yap.exe` locked with "Access is denied") stop the animation and show
  the error lines in red with a hint; a rebuild clears them.

Keys: **L** flips to the raw log (Up/Down, PgUp/PgDn, End), **O** opens the log file in
Notepad, **Ctrl+C** stops Yap: `taskkill /T /F` of the whole tree, so `yap.exe` and Vite never
linger (closing the window does the same). When the summary is printed the screen is put
back, and dev.bat's "Press any key" follows. Every run's output (escape codes and progress
redraws taken out, the update's output at the top, the launcher's own milestones marked
`[launcher …]`) goes to `%LOCALAPPDATA%\com.yap.dictation\dev-launcher\logs\dev-<date>.log`,
the newest 20 kept; `timings.json` and `last-update.json` sit beside `logs\`.

**As administrator** ("Run as administrator", `whoami /groups` showing the High
Mandatory Level) the screen shows a yellow notice: Windows (UIPI) then refuses drags from
Explorer into Yap, and an elevated Yap pastes into elevated apps a normal install can't, which
hides bugs. **R** stops the tree and starts dev.bat again through `explorer.exe`, which runs
it as the signed-in user; the launcher exits with 75 and dev.bat closes the elevated window.
`YAP_DEV_ALLOW_ADMIN=1` hides the notice.

**`YAP_DEV_PLAIN=1`** (or output that isn't a console) passes everything straight through,
as before the launcher; a bug in the screen itself falls back to the raw output without
stopping Yap. Glyphs stay within WGL4 (half blocks, shades, `● ○ ■`, box lines) so conhost's
Consolas draws them as well as Windows Terminal; Node writes UTF-16 to the console, so no
code page change is needed. Testing it without running dev.bat: `npm run test:launcher`
(`node --test`: the parsing, the stages, a Ctrl+C taking a child tree down);
`--replay <recording.jsonl> [--speed N]` plays recorded output back with its timing
(`--record <file>` saves one from a real run); `--headless 120x30` with
`YAP_DEV_FRAMES=<dir>` writes each screen as plain text with no console; `--pretend-admin`
shows the notice. `YAP_DEV_LAUNCHER_HOME` moves the logs and timings (replays default to
the temp folder).

```bash
# real GPU pipeline (default in dev.bat) — requires the Vulkan SDK
npm run tauri dev -- --features engines
# stub (fast, no transcription)
npm run tauri dev
```

Accounts: debug builds sign in against a local copy of the account server —
`cd cloud && npm run dev` (wrangler dev on :8787; email codes print to its
console; `npm run mock:provider` stands in for a social provider). See
`cloud/README.md`.

> ⚠️ A *compiled release build* bakes the frontend into the binary — editing `desktop/src/`
> and restarting that `.exe` changes nothing. For live frontend changes use dev
> (Vite on :51437). If :51437 isn't listening, you're looking at a release build.

## The shared compile cache (sccache, 2026-11-16)
Agents and sessions each build Yap in a target dir of their own
(`E:\Builds\yap\<task>\`), often several at once, each from scratch. On the
maintainer's PC every `cargo` run inside Yap's checkout goes through **sccache**,
one cache of compiled crates they all share:

- **What's installed**: sccache 0.19.0, Mozilla's release zip from GitHub
  (`sccache-v0.19.0-x86_64-pc-windows-msvc.zip`, its SHA-256 checked), as
  `%USERPROFILE%\.cargo\bin\sccache.exe`, on the PATH beside cargo. (`cargo
  install sccache --locked` gives the same.)
- **Yap's cargo runs use it, nothing else on the PC**: a `.cargo\config.toml` at
  the checkout's root (`E:\Projects\Yap\.cargo\config.toml`, and the same in
  `E:\Projects\yap-integration`) has `[build] rustc-wrapper = '<that
  sccache.exe>'`. Cargo finds it by walking up from where it runs, so dev.bat's
  `tauri dev`, the e2e, robot and eval builds and a plain `cargo test` /
  `cargo clippy` in the checkout or any worktree under `.claude\worktrees\` go
  through it; other Rust projects on the PC don't. The file is local to this PC
  and never committed (`/.cargo/` in `.git/info/exclude`), so CI and other
  clones are untouched. `RUSTC_WRAPPER=` (empty) turns it off for one command;
  deleting the file turns it off. (Until 16 Nov it sat in
  `%USERPROFILE%\.cargo\config.toml`, for every project; moved to Yap only.)
- **Its cache** is `E:\Builds\sccache`, at most 30 GiB (the least recently used
  goes first), from sccache's own settings file
  `%APPDATA%\Mozilla\sccache\config\config`. `sccache --show-stats` says what
  hit; its server starts with the first build and stops after 10 idle minutes
  (`sccache --stop-server` now).
- **Give cargo the target dir as `--target-dir`, never `CARGO_TARGET_DIR`.**
  sccache keys each crate on every `CARGO_*` variable rustc sees, so a target dir
  of the task's own in the environment made every crate a miss in every other
  task's build (0 hits in 946, measured). The e2e, robot-engines and eval builds
  do it themselves (`cargoEnv` in `desktop/e2e/support/yap.js`, `scripts/eval.mjs`);
  by hand: `cargo test --target-dir E:\Builds\yap\<task>`. dev.bat still sets
  `CARGO_TARGET_DIR` (the Tauri CLI finds the exe by it), so its entries are its
  own; its incremental target dir is what keeps it quick anyway.
- **What it can't cache**: crates compiled incrementally, i.e. Yap's own `yap`
  crate (and the vendored transcribe-rs) in a debug build — sccache hands those
  to rustc as they are, so incremental rebuilds work as before; bins, proc
  macros and DLLs (they link); C and C++ (whisper.cpp's CMake build); and a
  crate whose code includes a file its build script wrote (in the target dir's
  `OUT_DIR`), with the crates built on it. Clippy is safe with it: a `cargo
  check` never answers for `cargo clippy`, and `-D warnings` still fails
  (checked on a crate with a lint, 16 Nov 2026).
- **What it saves** (the stub e2e build in a new folder, `CARGO_BUILD_JOBS=4`,
  the PC otherwise quiet, 16 Nov 2026):

  | | cargo's part | the whole `npm run test:app:build` |
  |---|---|---|
  | no cache (before) | 209 s | 234 s |
  | sccache, its cache empty (it fills it) | 223 s | 248 s |
  | sccache warm, `CARGO_TARGET_DIR` in the environment | 208 s: 0 of 473 crates hit | 233 s |
  | sccache warm, `--target-dir` (now) | 168–184 s: 335 of 473 hit | 210 s |
  | an incremental rebuild of Yap's crate | 29.4 s without, 30.6 s with | |

  The rest is Yap's own crate (106 of the 171 s in `cargo build --timings`), which
  no cache shares between tasks (its source differs, and it's incremental), and
  the crates that use a build script's output with the ones built on them (the
  138 misses).

## The dev → nightly → stable workflow (agreed 2026-10-05)

**Dev first, nightly for batches.** Every change goes through these steps in order
(CLAUDE.md keeps the short version):

1. **Claude builds it and tests it.** `npm run build` + `cargo clippy --all-targets
   --locked -- -D warnings` + `cargo test`, then **the e2e specs the change touches**
   (`npx playwright test -c desktop/e2e <spec>` after `npm run test:app:build`; add or
   extend a spec for anything new); the full suite only for a batch or before a nightly.
   For **pasting, inserting text, the clipboard, terminals/chat apps, the mic path or
   STT**, also the robot tests (`npm run test:real`, + `npm run test:real:build --
   --engines` for real STT), so Claude checks it itself instead of handing over a
   checklist (they take the keyboard focus ~1.5 min). For **speech-to-text or cleanup**,
   also the maintainer's own dictations (`yap.exe dictation-check collect`, then
   `run … --cleanup`: nothing flagged or worse than the baseline). Push to main: CI, the
   E2E workflow and the pre-push privacy guard re-check every push.
2. **The maintainer tries it in the dev build** ("Yap - Dev" = `scripts\dev.bat`, the
   real GPU pipeline from this checkout). Anything visual or about how it feels is
   checked HERE: Vite hot-reloads `desktop/src/` in seconds; Rust edits need a restart
   (a minute or two). Something off → Claude fixes it → it shows straight away. Never
   burn a 15-min nightly on something dev shows in seconds. Hand it over with exact
   steps (the private `docs/maintainer.md` says how).
3. **Nightly, once a batch feels right.** Claude dispatches it (or the 05:00 UTC cron
   picks up main) and the maintainer uses it day to day. Nightlies catch what only the
   installed release build shows: the updater, the installer, Windows notifications
   under Yap's own name (dev builds borrow PowerShell's), `com.contextmirror.yap://`
   deep links, start on login — those go straight to a nightly check; everything else
   goes through dev first. How to cut one:
   [updates-and-release.md](./updates-and-release.md#how-to-run--cut-a-nightly-its-all-ci--no-local-build-needed).
4. **Stable** — tag `v*` deliberately for curated milestones, when the maintainer is
   happy (a draft GitHub Release; polish its notes by hand).

The dev build skips the single-instance lock and shares `%APPDATA%\yap` with the
installed app: quit the installed Yap before starting Yap - Dev, or one hotkey press
starts two dictations.

## CI on every push
`.github/workflows/ci.yml` runs on every push/PR to `main`: `npm run build` (frontend,
also produces the `desktop/dist/` that `generate_context!` needs) + `cargo clippy --locked
--all-targets -- -D warnings` (test code included) on the fast **stub** build (no
`engines`, no Vulkan SDK) — a few minutes on a Windows runner, so a broken commit
can never reach a nightly. Then `cargo clippy --locked --release -- -D warnings`
(lib + exe, the release profile, since 2026-10-22): code only debug builds call —
the e2e hooks, the model evaluations (`ai/eval.rs`, `#[cfg(debug_assertions)]`) — is
dead in release, and gets `#[cfg(debug_assertions)]` (or `any(test,
debug_assertions)`) itself; until then six such warnings showed only in release
builds. The real GPU pipeline is only exercised by
nightly/release builds. ⚠ Zero-warnings ratchet: any warning or clippy lint fails
the push, and the runner uses the **latest stable** toolchain, whose clippy can flag
lints an older local one doesn't — keep local Rust current (`rustup update`) or read
the CI log. (It sat red Jul 9 → Sep 25 2026 on accumulated lints, masking real
failures.)

Beside it, the **phone** job (2026-11-04) runs the phone app's tests, `npm run
test:link` (`phone/web/tests/`: the sound maths in Node, then the page in
Playwright's Chromium and Firefox against a mocked PC; no Yap build), on a
Windows runner too. Before, they ran only on the maintainer's PC.

`.github/workflows/e2e.yml` runs the **end-to-end UI suite** on the same triggers
(plus `workflow_dispatch`), separately so `ci.yml` stays quick — see below.

CI's check job also runs `npm run test:issue-labels`, the bug form against the
issue-labels workflow (below, "Issue labels").

**Node 24** in every workflow that sets Node up (ci, e2e, nightly, release, pins; since
3 Nov 2026, was 20, out of support since April 2026), the PC's own major; setup-node
takes the newest 24.x. The actions themselves run on Node 24 (checkout, setup-node,
upload-artifact v7, tauri-action v1, rust-cache v2, github-script v9 in issue-labels),
except `humbletim/install-vulkan-sdk@v1.2` in nightly
and release, whose SDK cache step is `actions/cache@v4` on Node 20 (its latest release:
the one deprecation warning left). **jsdom stays on 26** (the Node-side specs:
`markdown`, `doc-stream`, `doc-markdown`, `note-markdown`): jsdom 30 needs
`^22.22.2 || ^24.15.0 || >=26` (its undici uses Node's zstd), and on an older 24
(24.11) Playwright's loader can't load it (`ERR_VM_MODULE_LINK_FAILURE`, "module is not
linked", from its `require()` of an ES module): move it once the PC's Node is 24.15 or
later.

CI also checks that **CLAUDE.md stays an index** (2026-12-13, `scripts/claude-md-check.mjs`,
`npm run check:claude-md`): at most 40 KB, and no list line over 300 characters of
visible text (a link's target isn't counted, nor a code block). Every Claude session
in the repo reads the whole file before it starts; it had crept from 48 KB (the 8 Nov
trim) back to 80 KB in five weeks, each change adding a little to its module's line.
Shorten it, moving detail into the area's doc; don't raise the limits.

## Issue labels (`issue-labels.yml`, 2026-11-04)
`.github/workflows/issue-labels.yml` runs when an issue is opened or edited and
labels a bug report by its area: the bug form's "Which part of Yap?" answer (the
`### Which part of Yap?` section of the issue's body) → one label, `area:
dictation`, `pasting`, `cleanup`, `dictionary`, `meetings`, `chat`, `voice`, `bar`,
`settings` or `other`. Only an answer that is exactly one of the form's options
counts; anything else does nothing. An edit that changes the answer adds the new
label and takes the old answer's off; an edit that doesn't (the title, the
description) leaves the labels alone, so one set by hand stays. A label the repo
doesn't have yet isn't made: the run warns and stops (the labels are made by hand,
with their colours). The bug form adds `bug` and `needs-triage` itself, and Report
a problem opens it filled in (privacy-receipts.md, "The issue on GitHub").

It is one `actions/github-script@v9` step on `ubuntu-latest` with `permissions:
issues: write` and nothing else, and no checkout. Issue text is untrusted: the
script reads the body from `context.payload`, compares it with its fixed list and
never puts it in a shell, an expression or the log (the only expression is the
issue's number, for one run per issue at a time). `npm run test:issue-labels`
(`scripts/issue-labels.test.mjs`, in CI's check job) holds the script's list to
the form's dropdown, word for word and in order, runs the script on made-up
events with a fake client (each option, CRLF, edits, near-misses, a missing label)
and checks the permissions, the action and the expressions. A new option goes in
both files.

## Keeping what Yap is built from current (2026-11-01)

- **Crates, npm packages and GitHub Actions**: Dependabot (`.github/dependabot.yml`), a PR
  a week per ecosystem with the minor and patch bumps grouped (TipTap's packages and the
  fonts each in one), tested by CI and the E2E workflow like any PR. Left alone on purpose:
  `tauri-plugin-single-instance` / `tauri-plugin-deep-link` past 2.4.x (2.5 needed tauri
  2.12, which Yap is on since 3 Nov 2026; 2.5.5 lets the single-instance lock go in
  `cleanup_before_exit`, which the updater's exit hook calls, so that move waits for a
  check on an installed nightly), `ort` (pinned to the ONNX Runtime transcribe-rs links),
  `transcribe-rs` (vendored), and `windows` / `windows-core` / `webview2-com` past their
  minor (they move with tauri / wry: one copy of each, the versions wry builds on).
  `tao` (tauri's window layer) moves with tauri again: from 0.37.1 (tao #1342) every
  `show()` of a window built with `focus: false` activates it on Windows, and the bar and
  the meeting notepad took the focus (`bar.spec.js`, `notepad.spec.js` caught it, 3 Nov
  2026; held on 0.37.0 for a day), so Yap shows its windows without activating them
  itself: `shell::window::show_quietly` (app-shell.md, "Window config"), and a unit test
  fails on any other `.show()`.
- **cpal and rodio** move together: each rodio builds on one cpal minor
  (0.22 on 0.17, since 3 Nov 2026), and the tree keeps one cpal. From 0.17
  cpal's `name()` is Windows' bare description ("Microphone", "Speakers"),
  so Yap names devices itself (`mics::device_name`: the FriendlyName, as
  before) and finds a microphone by its endpoint id (`mics::input_device`);
  rodio 0.22's 50 ms output buffer is set back to the device's own period
  (`sound::open_device`). Its streams' threads really run at time-critical
  priority from cpal 0.16 (0.15 passed a thread id as the handle). A stub
  build never opens a device: the robot tests (`mic`, `audio`, `stt`,
  `meeting-audio`, `read-aloud`, `other-apps`) are what prove a move.
- **The Tauri pair**: the `tauri` crate and `@tauri-apps/api` / `@tauri-apps/cli` share a
  major.minor (2.12 since 3 Nov 2026), as do each `tauri-plugin-*` crate and its
  `@tauri-apps/plugin-*` package (dialog: 2.8). The CLI refuses a `tauri build` whose
  pair differs ("Found version mismatched Tauri packages"); the e2e build is a plain
  `cargo build` and never runs that check, so Dependabot's separate cargo and npm PRs
  can each look green while a nightly would fail: land a minor of the pair together.
- **The downloads Yap pins in its own code** (GitHub release assets: the speaker engine,
  sherpa-onnx, eSpeak NG, the on-device engine's floor): `scripts/check-pins.mjs` reads
  every `github.com/<owner>/<repo>/releases/download/<version>/` URL in `desktop/src-tauri/src`,
  asks GitHub for each project's latest release and reports which are behind
  (`npm run pins:check`; its tests `npm run test:pins`). A project that releases several
  times a day (`FLOOR_DAYS`: llama.cpp) is only behind once its pin is 30 days older than
  its latest — the app moves past that floor by itself. `.github/workflows/pins.yml` runs it
  every Monday with `--issue`: one issue, "Pinned downloads behind upstream", kept current
  while anything is behind and closed once nothing is. Hugging Face models pinned to a
  commit aren't checked (a repo's README edit would look like a new version). A pin is
  updated by hand — the new URL and the SHA-256 the release publishes — and checked on a
  real PC before it ships. First run (1 Nov 2026): NeMo-Speech.cpp v0.2.0 → v0.3.0 and
  sherpa-onnx v1.13.8 → v2.0.1 behind (the speaker engine) — both moved the same day
  (speakers.md, "NeMo-Speech.cpp 0.3.0").

## The privacy guard (`scripts/privacy-guard.mjs`)
The repo is public, so nothing personal or secret may land in it (2026-10-22).
**Before a push** (`.githooks/pre-push`, which `npm run hooks:install`, once per
clone, copies into the repository's shared hooks folder so every worktree runs it,
and removes any `core.hooksPath`; the guard itself is also copied to
`%USERPROFILE%\.yap-private\` for worktrees on branches older than it, and the
hook refuses the push when it finds neither) it reads the
commits about to go out — the remote's tip..the new one, or for a new branch
whatever no remote branch has — and checks the lines their diffs add (a merge:
the lines its resolution adds), their messages and the paths they touch, never
the author/committer headers, for:
- **the private terms**: names and details listed one per line in a file outside
  every repo, `%USERPROFILE%\.yap-private\terms.txt` (or `YAP_PRIVATE_TERMS`),
  matched case-insensitively as whole words (a phrase's spaces match any
  whitespace). No file: skipped with one warning. A hit prints the line with the
  term masked as `[private term]`, never the term (terminal output ends up in logs);
- **API-key shapes** (Groq, OpenAI, Anthropic, xAI, Tavily, ElevenLabs, AWS,
  GitHub, Google, Stripe, Slack, Resend, private-key PEM headers) unless plainly a
  fake (a test word, a run like `abcdef` or `aaaaaa`, too few distinct
  characters) — printed cut short;
- **email addresses** except documentation domains (`example.com/.org/.net`,
  `*.example.*`, `.test`…), GitHub's noreply, Dependabot's sign-off
  (`support@github.com`), Google Calendar ids and the
  product's own (`no-reply@mail.contextmirror.com`, `contextmirror@proton.me`);
- **UK phone numbers** except Ofcom's drama ranges (07700 900xxx, 020 7946 0xxx…).

A finding blocks the push with the commit, file, line and rule. Only for a false
positive, after checking it really is one: `git push --no-verify`. `npm run
privacy:scan` (`--scan-tree`) checks every tracked file as it is now;
`--range A..B` a range of commits. CI (`ci.yml`, first step) runs the tree scan
and the pushed range without private terms (it has no file), then the guard's
own tests (`npm run test:privacy`: a throwaway repo, terms file and commits,
the real hook through `git push`). Fixtures use fictional people and details
(Imogen, Declan, Rochelle; Bristol, Norwich; example.com; 07700 900xxx).

## End-to-end UI tests (`npm run test:app`)
Playwright drives a real **stub** debug build (frontend embedded) over WebView2's
CDP: every window is a page, tests click through Home / every view / every
Settings section / Notes / Dictionary / Account / onboarding / a stub dictation /
the no-mic path / push-to-talk's tap, hold and double-tap + the dead-mic watchdog /
the update toast / meetings and the meeting notepad (its own
page, `yap.notepad`), and save **named screenshots** to
`test-results/app/screenshots/<spec>/` (git-ignored; HTML report in
`test-results/app/report/`, each instance's logs + data in `test-results/app/runs/`).
Any uncaught JS error in any webview fails the test. ~25 min for all of it plus the build
(`npm run test:app:build`, own target dir `desktop/src-tauri/target/e2e` or
`YAP_E2E_TARGET_DIR`). Safe beside the installed app and a dev build: portable
data dir, own WebView2 profile + CDP port, F24 hotkey, test mode (`shell/e2e.rs`),
unreachable account service. (Runners are elevated, so WebView2 ignores the suite's
`WEBVIEW2_*` variables there; e2e.yml sets the DevTools flag as an HKLM WebView2
policy for `yap.exe` instead.) Locally it runs **four test Yaps at once** (2026-11-16;
`--workers=N` to change; what keeps them apart, and the `solo` specs that need the
connectors' fixed port: [`docs/e2e-tests.md`](../e2e-tests.md#several-at-once-2026-11-16)).
CI builds the test app once and runs the suite in **nine shards** side by side, split
by time (`desktop/e2e/shards.mjs` over `desktop/e2e/timings.json`, about 12 minutes of
tests each; Playwright's own `--shard` put the long `agents-*` specs together, and three
shards of it ran 31–37 minutes each by 16 Nov, most runs hitting the 40-minute limit).
A newer push cancels a branch's run, never main's. Each shard uploads its `test-results/app` as
**`e2e-results-1`** … **`e2e-results-9`** on every run — review one with
`gh run download <run-id> --repo nayballs/Yap --name e2e-results-1 --dir e2e-<run-id>`
and read the PNGs under `screenshots/`. Full guide (incl. adding a test):
[`docs/e2e-tests.md`](../e2e-tests.md).

## Real-app robot tests (`npm run test:real`)
The second layer: a **robot-mode** Yap (`shell/realtest.rs`) pastes into **real windows
the harness opens** — a WinForms test pad (`desktop/e2e-real/support/yaprobot.cs`,
compiled with the .NET Framework's `csc`), Windows Terminal (a PowerShell prompt,
and a stand-in for Claude Code: its "✳ …" title + bracketed paste, runs nothing),
Edge app windows with throwaway profiles (a web page's text box; a "WhatsApp"
page = a chat app), Notepad (skipped while Notepad is open) — and the specs
(`desktop/e2e-real/*.real.js`) assert what actually landed: smart spacing, snippets,
"press enter", Paste last transcript, the clipboard (yours back, private while
pasted), AI cleanup via the fake model, terminal one-line mode / coding-CLI line
breaks / auto-submit, Git Bash's mintty pasted with Shift+Insert, VS Code's
terminal (an Edge stand-in for xterm.js's input; `YAP_REALTEST_EDITORS`), a
lost paste typed instead (the pad's "nopaste" box), chat full stops, the mic path from a TTS WAV
(`realtest_dictate_wav`) incl. the dead-mic watchdog, the **correction-learning
flow** (the real watch over UI Automation, a word fixed in the field, Enter, the
suggestion toast, Add → `config.json`), **other apps' sound** (the test pad
looping a near-silent tone goes to 0 after the start chime and back to exactly
its level; an Edge page whose media title has the nonce pauses and plays
again: `other-apps.real.js`), an admin app (a stand-in: the
text left on the clipboard, nothing pasted), ✕ then Undo pasting into the
window the dictation started in (even with another window in front), and **real STT** (Parakeet
hears Windows TTS saying "the quick brown fox…") on an `engines` build
(`npm run test:real:build -- --engines` → `<drive>:\t-real`; the model copied
read-only from `%APPDATA%\yap\models`). **The guard**: Yap may paste / press keys /
read only in windows of `YAP_REALTEST_PIDS` (+ descendants, by start time) or
titled with the run's `YAP_REALTEST_NONCE`; everything else is refused (logged,
toast, `realtest_refusals`), the foreground re-checked right before every
`SendInput` and again just after (a focus change in between fails the test,
naming the process). Silencing and pausing other apps follow the same rule
(sessions of the test's processes, or of a process whose windows all carry
the nonce; media titled with the nonce): your own music is never touched.
⚠ **It takes the keyboard focus for ~2 min** (runs locally
only, not on CI), so a **hands-off guard** (`desktop/e2e-real/support/guard.js`) holds it: it
starts only once the PC has been idle 10 min (`YAP_ROBOT_IDLE_MIN`; `YAP_ROBOT_FORCE=1`
only when the person at the PC says so), and an input watcher (`yaprobot watch`,
low-level hooks: input without the injected flags is the person's) ends the run on
any key, click, wheel or mouse move over 10 px, killing the runner's process tree,
deleting the robot lock and saying why in `test-results/real/stopped-by-input.txt`.
Another app grabbing the focus mid-run makes Yap refuse (the harness retries a
refused paste twice). A gap it finds becomes a "known gap: …" test pinning today's result
until it's fixed (none open now). Guide: [`docs/e2e-tests.md`](../e2e-tests.md) "Real-app robot tests".

## Your own dictations as a test set (`yap.exe dictation-check`)

**`dictation/check.rs`** (+ `check/score.rs`; 2026-10-28, debug builds; `run`
needs `engines`): real dictations replayed through today's speech model and
cleanup, for any change to either. The robot's speech specs and the model
evaluations use made-up audio and stand-in dictations; two bugs only real use
found (Parakeet's "definitive d d d d d d edition" runs, 27 Oct; a cleanup
that turned 114 words into "I've.", 28 Oct).

- **`collect <dir> [--from <folder>…]`** copies every dictation Yap still has
  audio for (`recent-audio/`: a day, or kept) with its history entry into
  `<dir>/cases/` (`<audio id>.wav` + `.json`: the model, the app, what was
  heard and pasted then, and `said`, the reference, which starts as what was
  heard; correct it by hand and set `checked`). Run it every few days or the
  audio is gone. A case already there is left alone.
- **`run <dir> [--model <id>] [--cpu] [--cleanup [<local model>]] [--only
  <id,…>] [--baseline <file>] [--set-baseline]`** transcribes each case (the
  final pass; the live preview is `partials-dump`'s) and scores it
  (`score.rs`): the word error rate against `said` (filler sounds left out),
  and broken output whatever was said — a word 4+ times in a row, more than
  was said; nothing heard. `--cleanup` then runs each transcript through
  `cleanup_styles::clean` with the person's settings and the app it went into,
  on the on-device model (theirs, served by Yap's llamafile for the run,
  `eval::local`); an error, or an answer that lost the dictation, is flagged.
  Each run goes to `<dir>/runs/<unix secs>.json` and is compared with
  `<dir>/baseline.json`: 5 points worse, or a new flag, is a regression.
  Exit 1 on any flag or regression; the heard and said lines are printed
  for those.
- **Read only for Yap**: its history, audio, settings (`config::peek`, never
  `load`, which may save a migration) and models are read from their files;
  what its code writes while running (AI usage, network receipts) goes to
  `%TEMP%\yap-dictation-check` (`portable::use_data_dir`, as `bench` does).
- **Privacy**: the folder is a person's voice and words. It never goes in
  this repo; the maintainer's lives in the private docs repo, ignored by git.
- First run (28 Oct, 20 dictations, 837 words): 0.8% of words wrong against
  the references, nothing flagged, every cleanup whole (70–100% of the words
  kept). With the decoder from before 27 Oct put back: "how" 10 times and "d"
  61 times flagged, both worse than the baseline, exit 1.

## Yap Lab (`npm run lab`, 2026-11-08)

A test Yap that a Claude Code session questions through Yap's own Chat — typed in
Chat's box, or spoken through `e2e_assistant_ask` — on the real web and the person's
own Claude plan, reading back each turn's tools (arguments and results), cards, pages
and answer as JSON from the test Yap's record (`shell/lab.rs`: test mode with
`YAP_LAB=1`, and `YAP_LAB_LIVE=1` unless `--fake`), and `report <prompt>` having it
test a tool family and write up what fails. Its own build (`npm run lab -- build`,
the e2e suite's stub debug build in a target dir of its own) and folder
(`test-results/lab/`); `npm run test:lab` runs it offline on the e2e suite's
stand-ins. Real runs spend the person's Claude plan: ask first. Guide:
[`docs/lab.md`](../lab.md).

## Claude Code in tests (2026-11-07)

Chat on your Claude plan and Yap Code drive the person's own Claude Code
([ai-models.md](./ai-models.md#the-claude-code-engine-2026-11-07)). No test
ever reaches it, or anyone's Claude account.

- **The stand-in**: `yap.exe fake-claude <script.jsonl> …` (debug builds,
  `ai/claude_code/fake.rs`) replays a script as Claude Code would, calls the
  run's hooks and MCP tools when the script says, and answers `--version` and
  `auth status` itself.
- **The variables** (debug builds only): `YAP_CLAUDE_EXE` (the program to run
  as Claude Code: the build's own `yap.exe`) and `YAP_CLAUDE_ARGS_PREFIX` (a
  JSON array of the arguments before Claude Code's:
  `["fake-claude","<script.jsonl>"]`); the stand-in's own
  `YAP_FAKE_CLAUDE_LOGGED_IN` (`0`: signed out, exit 1),
  `YAP_FAKE_CLAUDE_VERSION` (another version, say a too-old one) and
  `YAP_FAKE_CLAUDE_TRANSCRIPTS` (`1`, with a `CLAUDE_CONFIG_DIR` the test
  made: each session's transcript kept there as Claude Code keeps it, unless
  `--no-session-persistence`; `claude-plan.spec.js`). A test run looks for
  Claude Code's transcripts only in a `CLAUDE_CONFIG_DIR` it set, never the
  person's `~/.claude`. **A test
  run (`YAP_E2E=1`) without `YAP_CLAUDE_EXE` finds no Claude Code**, so agents
  and the plan are never offered there by accident (a Yap Lab run that isn't
  `--fake` is the one exception: it finds the person's own, as the app does,
  and never signs in; `docs/lab.md`). `e2e_claude_script
  {script?}` switches the stand-in's script per turn; `e2e_claude_approve_auto
  {allow?}` answers every permission prompt at once; `e2e_workspace {path}`
  is the folder the next Add workspace… takes (Settings → Yap Code, or Chat's
  workspace picker).
- **`/context`** (a Code chat's summary, `agents/context.rs`): the stand-in
  answers it from the script's `_context` line (`usage`, `markdown`, `turns`,
  `cost`, `dump`), as Claude Code answers it itself — no turn, no cost.
- **GitHub's `gh`** (the summary's Changes, `agents/prs.rs`): `yap.exe fake-gh
  <script.json> …` (debug builds, `agents/prs/fake.rs`) prints the script's
  `stdout` (`gh pr list --json`'s array), `stderr` and `code`, and appends
  what it was started with to `dump`; `e2e_gh_script {script?}` switches it
  (`null`: no `gh`), `YAP_GH_EXE` / `YAP_GH_ARGS_PREFIX` as Claude Code's. A
  test run without one finds no `gh`, never the person's own — except Yap
  Lab's read-only one (16 Nov 2026, `set --gh on`, a live lab only:
  `e2e_gh_lab`): `yap.exe lab-gh <gh.exe> …` (`agents/prs/lab.rs`) runs the
  person's `gh` only for `gh pr list` / `gh pr view` with their reading flags,
  on `nayballs/Yap` only, everything else refused before `gh` starts
  ([lab.md](../lab.md#set-json-or-set---web-onoff---yap-code-onoff---connectors-onoff)).
- **The recordings**: `desktop/src-tauri/src/ai/claude_code/fixtures/<version>/`,
  per Claude Code version — `real-*` recorded from the real one **signed out,
  with an empty config folder** (`CLAUDE_CONFIG_DIR`), so no login and no
  call to the API (not logged in, an invalid key, the interrupt's receipt,
  an http MCP server's handshake); `synthetic-*` built from the documented
  shapes (text and thinking, a tool call, a denied one, the plan's limit).
  The stand-in's own examples are in `fixtures/fake/`; the e2e specs' in
  `desktop/e2e/support/fake-claude/`. Unit tests parse every recording.
- **The unit tests' stand-in, without a Yap build**: `session.rs`' round
  trips run **the test binary itself** as Claude Code (`Program` on
  `current_exe()` with the prefix `<module>::fake_claude_stand_in --exact
  --nocapture --quiet --test-threads=1 --`): libtest stops reading options at
  `--`, so Claude Code's arguments after it are filters that match no test,
  and only `fake_claude_stand_in` runs — a no-op in a normal run, the fake
  when `YAP_FAKE_CLAUDE_STAND_IN` names a script.
- **The real one, by hand**: `cargo test claude_code::session -- --ignored
  --nocapture` runs `the_real_claude_code_signed_out_says_so` against the
  Claude Code installed here, with an empty `CLAUDE_CONFIG_DIR` of its own so
  it never sees a login and never reaches the API (not signed in, the
  interrupt's receipt).
- E2E: `claude-plan*.spec.js`, `agents.spec.js`, `agents-ui.spec.js`, `agents-plans.spec.js`,
  `plan-agents.spec.js` ([`docs/e2e-tests.md`](../e2e-tests.md)).

## The benchmark (`yap.exe bench`)

**`shell/bench.rs`** (+ `shell/bench/machine.rs`, `shell/bench/cold.rs`; 2026-10-24): how fast
Yap is on a PC, in numbers anyone can reproduce and share
([`docs/benchmarks.md`](../benchmarks.md) has the published ones and how to
send yours). `yap.exe bench` runs before the app starts (main.rs, like `mcp`),
**in release builds too**; no window, tray or hook. A release build is a
windowed exe: it attaches to the console it was started from
(`AttachConsole`), and `yap.exe bench | Out-Host` (PowerShell) keeps the
shell waiting for it.

- **Scenarios** (`scenarios`, pure, unit-tested): the graphics card Yap
  uses (`gpu::speech_adapter`: the one with the most memory of its own), the
  processor with all its threads, the processor **held to 4 and 2 threads**
  (an emulated small laptop: `machine::Limit` sets the process's affinity to N
  logical processors, one per physical core first — `mask_for`, pure — and
  every runtime is told N: ONNX Runtime's intra-op threads and whisper.cpp's
  `n_threads` through `stt::set_cpu_threads`, llamafile's `-t`/`-tb`; the
  llamafile child inherits the affinity), an integrated GPU beside the card
  with 4 threads (`igpu-4t`, DirectML on that adapter:
  `stt::set_gpu_adapter`), and on request (`--scenarios …,warp-4t`) DirectML
  on Windows' software renderer — what a PC without a graphics driver gets.
- **Speech**: every installed model (`--models`) per scenario: load, the
  first dictation after it, then `--rounds` (3) warm runs of the ~3, ~11 and
  ~30 s pieces of `dictation/stt_speed.rs`'s bundled clip (`cut_points`: at the
  quietest 20 ms within 1.5 s; every run a new length, as `stt_speed`
  measures), each length's median, and its **word error rate** against the
  script the clip reads (`wer`: the fewest edits over `PASSAGE`'s sentence
  prefixes). A large Whisper on the processor is skipped (minutes a
  dictation; `--whisper-cpu`), a first dictation over 20 s ends the model's
  run.
- **Cleanup**: the installed Qwen2.5 1.5B and Qwen3.5 4B (`--llm`) on Yap's
  llamafile with `local_llm::server_args` (on the card `-ngl 999` and the
  sidecar's MTP plan; on the processor `-ngl 0`), the warm-up the sidecar
  sends, then the four `DICTATIONS` twice through `llm::cleanup`; and, when
  Yap's settings hold a cloud key (`cloud_endpoint`: the cleanup's own cloud
  provider, else Groq), three cloud cleanups.
- **Cold start** (`cold.rs`): a throwaway copy of the exe (+ its DLLs) in the
  bench's temp folder, portable, an empty data folder, a WebView2 profile of
  its own, started as a **bench child** (`YAP_BENCH_CHILD=1`, honoured only
  in portable mode, lib.rs `bench_child`: no single-instance hand-off to a
  running Yap, no keyboard hook, no autostart reconcile — which would delete
  or repoint your Yap's sign-in entry —, no window-state plugin, no orphan
  sweep) twice: the first-run window visible and uncloaked (`EnumWindows`),
  its page mounted (its log's `[onboarding] mounted`).
- **Fair numbers**: before each run it waits (`--patience`, 10 min) for other
  apps to leave the processor under `QUIET_PCT` (30 %: a desktop with a
  browser, a chat app and a dev server open idles at 10–25 %) busy, and records the
  load just before and after (`loadBefore` / `loadAfter`); a run that went
  ahead busy is marked `*` in the table.
- **Read only**: models, the runtime and `config.json` (`config::peek`: no
  migration, no save) come from `--data` or this exe's data folder
  (`portable::would_use`); the run's own temp folder is its data folder
  (`portable::use_data_dir`) for anything incidental (a usage count) and
  goes at the end. Out: the table (stdout and `.txt`) and the JSON
  (`Report`, `schema` 1: the hardware's class — processor name, cores,
  threads, GB of memory, graphics adapters — and nothing else of the PC).
  Unit tests: options, scenarios per hardware, the clip's cuts, WER, the
  cloud key's lookup, the report's shape, `mask_for`.

## Test mode and robot mode

- **`shell/e2e.rs`** — **test mode** for the end-to-end UI suite (debug builds started
  with `YAP_E2E=1`; compiled out of release builds): no global input hook, no
  paste/Enter/Ctrl+C into other apps (nor "Paste last transcript"), no other
  app's sound silenced or paused (`realtest::other_apps`), no reading the
  text around another app's cursor or its window's title (`app_kind`), no `set_focus` (tao's fallback presses Alt
  in the focused app), no Windows notifications, no native context menu on
  screen (`shell/context_menu.rs` records what it would hold; robot mode shows it), no orphan-sidecar sweep, no
  window-state plugin, no call-detection registry reads (the debug-only
  `meeting_detect_simulate` stands in), no installed apps' icons (the
  debug-only `YAP_E2E_APP_ICONS` folder of stand-ins, `app_icons_dir`), no
  audio device for meeting recordings
  (`spawn_meeting_audio`: `you.wav`/`them.wav` from `YAP_E2E_MEETING_AUDIO` at
  `YAP_E2E_MEETING_SPEED`× real time, or silence; a configured mic that isn't
  plugged in still fails, found by listing devices; it pushes through
  `meetings::recorder::push_audio` + `keep_in_step` like the real capture and logs "the
  test audio has played to the end"; with `set_live_mic` — the guard rails'
  `e2e_meeting_checkins` turns it on — its "mic" carries on with digital
  silence after the files, as a real one does, so the audio clock the
  quiet-meeting guard counts on runs), the debug-only
  `e2e_meeting_feed { segments }` command (hours of transcript in seconds,
  corrected with the dictionary like real lines), `e2e_meeting_dictation
  { from, to }` (the pipeline's dictation signal over that stretch of the test
  audio — no mic involved), `e2e_meeting_output_change { at? }` (a default-
  output switch: "Them" gets nothing for 1 s, then follows the "new device")
  and `e2e_meeting_quiet { quietSecs?, talkSecs? }` (short quiet-side
  timings), `e2e_main_on_screen` (the main window back from a minimize or
  hide the desktop did behind the suite's back — no focus, no "window shown"
  hooks; the `main` fixture runs it before every test, since call prompts
  only go in-app while the window is on screen), `e2e_dictation_mic { silent }`
  (the dictation mic's real audio zeroed, as a muted mic's — the dead-mic
  watchdog's case, its stream really reopened), `e2e_mic_status` (the
  dictation mic's state, `dictation/mic.rs`: open, live, Bluetooth, opens/closes,
  losses, the device open, the last open's timing), `e2e_mics { devices }` /
  `e2e_mic_plug { device }` / `e2e_mic_unplug { id }` and `YAP_E2E_MICS`
  (made-up microphones instead of Windows', `dictation/mics.rs`: told as
  Windows' notifications are, a stream on one a quiet tone that stops when
  it's unplugged; the meeting player follows them too; `[]` = none at all —
  the no-mic specs), `e2e_dictate_audio { seconds, amplitude? }` (a dictation of a
  tone played in the mic's place — a real start and stop, the mic held as
  for any dictation; no microphone needed; with `amplitude`, that peak in
  syllables, for the level meter), `e2e_shortcut { name }` (Paste last /
  Copy last transcript's press, as the hook sends it: `pasting/last.rs`),
  `e2e_dictation_timing { floorMs, sttMs, forget }` ("Taking longer than
  usual…" sooner, the stub's transcription slowed: `dictation/slow.rs`),
  `e2e_dictation_cap { limitMs, warnMs }` (the 15-minute limit shortened:
  `dictation/cap.rs`), `e2e_crash_next_dictation` (the
  next dictation panics in its paste step: `pipeline::Busy`),
  `e2e_crash_next_job { job }` (the next action plan or brief's summary
  panics: `RunEnds`, `BriefEnds`), `e2e_fail_saves
  { store, count }` (a store's next saves fail as a full disk would:
  `shell/saving.rs`), `e2e_fail_reads { store, count }` and
  `YAP_E2E_FAIL_READS` (a store's reads fail as another program holding its
  file would, from launch with the variable; 0 clears them and reads every
  such file again: config-and-data.md, "A file Yap couldn't read"),
  `e2e_upload_pace { ms }` (each Upload chunk held that long,
  so the job is still going when a spec comes back), `YAP_MIC_WARM_MS` (the mic's
  warm window, short) and `YAP_E2E_MODEL_LOAD_MS` (the startup model load,
  slowed down), `e2e_learn_correction` (an
  edit of a pasted dictation as the correction watch would see it, or the
  field's text read by read for the watch's rules to run over — the watch
  thread itself never runs in a test run), no spoken reply played (`voice/tts.rs`:
  stand-in voices, Kokoro as silence once its stand-in files are installed
  from the suite's local server — `YAP_TTS_SOURCES` —, a simulated clock, no
  audio device; what would have been said in `tts_e2e_spoken`), no on-device
  model downloaded but the suite's small fakes from 127.0.0.1
  (`YAP_LLM_SOURCES`, `desktop/e2e/support/local-llm.js`; meeting search's model
  under the key `embeddinggemma`), no embedding server started (`search/embedder.rs`:
  the debug-only `YAP_E2E_EMBED_URL` points at `desktop/e2e/support/fake-embed.js`;
  unset, a test run's search is keywords only), `e2e_chat_dictation {text}` (a
  question dictated into the Chat view, no mic needed), `e2e_assistant_ask
  {text, listenMs}` (a question to the Voice Assistant, as its shortcut
  asks it, no mic needed), no app ever launched (`apps.rs`: "open Teams"
  is recorded for `e2e_opened_apps`, the index is the stand-in list
  `YAP_E2E_APPS` names, no icons), never the internet for the web
  (`web.rs`: the debug-only `YAP_EXA_URL` / `YAP_TAVILY_URL` /
  `YAP_WEB_STANDIN` point at `desktop/e2e/support/fake-web.js`; unset, a search or a
  page read fails; a provider's own search goes to the chat's configured
  endpoint, the fake AI in the suite, which answers Groq's
  `browser_search` and Gemini's `generateContent` shapes), never the PC's
  own region settings (`ai/about_you.rs`: the debug-only `YAP_E2E_LOCALE` — a
  tag or JSON — stands in for Windows; unset, nothing is detected), no AI
  provider's model list (`ai/model_catalog.rs`: the debug-only
  `YAP_MODELS_STANDIN` points at `desktop/e2e/support/fake-llm.js`; unset, the
  curated lists), a stand-in recorded as the service it stands in for in
  the network receipts (`privacy/net.rs`: the debug-only `YAP_E2E_NET_ALIASES`,
  `127.0.0.1:<port>=api.groq.com;…`), Report a problem's file saved where
  `e2e_save_path` says, never through Windows' Save dialog
  (`privacy/diagnostics.rs`), `e2e_coaching_reset` (every
  push-to-talk hint due again), `e2e_notice_reset` / `e2e_focus` /
  `e2e_notice` (notices/policy.rs: cooldowns and fatigue forgotten before every
  test, whether the main window counts as focused — by default while it's on
  screen —, a notice staged through the real policy or a pretend
  dictation's `yap-state`), `e2e_paste_elevated { on }` (every paste
  target an app running as administrator), `e2e_mic_privacy { blocked }`
  (Windows' microphone privacy switches, never read in a test run), calendar secrets in
  `<data>/calendar-secrets.e2e.json` instead of
  Credential Manager and links recorded (`calendar_e2e_opened`) instead of
  opened in a browser, and it quits when its stdin closes. See
  [`docs/e2e-tests.md`](../e2e-tests.md).
- **`shell/realtest.rs`** — **robot mode** for the real-app robot tests (`desktop/e2e-real/`,
  `npm run test:real`): test mode + `YAP_REALTEST=1`, debug builds only. The paste,
  the submit key, "Paste last transcript", the UI Automation reads (the text
  around the cursor, the correction-learning watch) and `app_kind`'s title read
  are real again (`gate` / `permits` / `recheck_foreground` / `check_after`,
  called from `text_injector`, `selection`, `app_kind`, `learn`; in a normal run
  they're always "go", in plain test mode always "no") — **only into windows the
  test opened**: a process in `YAP_REALTEST_PIDS` or a descendant
  (`procs::lineage`, matched by start time) or a title containing
  `YAP_REALTEST_NONCE` (≥ 12 chars; pure `decide`, unit-tested). A refusal is
  logged, emitted as `yap-error` and kept for `realtest_refusals`; the foreground
  is re-checked right before every `SendInput` (the paste, typing, the submit
  key) and again as it returns + 10 ms later (`check_after`: "the keys may have
  gone to another window (process N)", which the suite fails on). Edit mode's
  Ctrl+C stays off. `YAP_REALTEST_EDITORS` (robot mode only:
  `stand_in_editors`) names processes `app_kind` treats as editors with an
  integrated terminal, so an Edge page can stand in for VS Code's. Debug-only
  commands: `realtest_dictate_text { text, hwnd }` (`pipeline::Robot::dictate_text`:
  `capture_target` → `selection::wait_for_context` → `deliver`, the same code a
  spoken dictation runs after its STT; returns `Delivered { text, raw, kind,
  submit, error, leftOnClipboard, paste, typed }`), `realtest_dictate_wav { path, hwnd,
  cancel? }` (`dictate_audio`: the
  WAV fed through `take_audio` in real time between a real `start_recording` and
  `stop_and_transcribe` — or, with `cancel`, the bar's ✕, kept for Undo —, the
  real mic's audio dropped meanwhile — `TEST_FEED`; a
  recording may start without a mic), `realtest_delivered` (what the latest
  dictation — an Undo's — sent to the paste), `realtest_window`, `realtest_refusals`,
  `realtest_clipboard { save | restore | setText | setImage | check }` (never
  hands the clipboard's contents out), `realtest_other_apps` (the test's own
  audio sessions and media, and what `dictation/mute.rs` holds down). **Other apps'
  sound** (`dictation/mute.rs`, `dictation/media_pause.rs`) has its own guard: `other_apps()` =
  All in a normal run, Nobody in plain test mode (nothing silenced or
  paused), TestsOwn in robot mode — an audio session only if its process or
  an ancestor is in `YAP_REALTEST_PIDS` (by start time) or a process whose
  visible titled windows **all** carry the nonce (`audio_permits`, pure
  `decide_audio`: so a Windows Terminal hosting the developer's own windows
  never counts), media only if its title has the nonce (`media_permits`) —
  so a robot run never lowers or pauses the developer's own music. See
  [`docs/e2e-tests.md`](../e2e-tests.md) "Real-app robot tests".
