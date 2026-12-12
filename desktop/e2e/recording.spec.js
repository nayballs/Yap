// Record the screen into Chat (desktop/src-tauri/src/recording.rs,
// docs/architecture/recording.md): choose a box, a window or a screen on
// Snip's own overlay, record, press again to stop — the video and the frames
// a model sees land in Chat's box as one recording.
//
// Test mode never records the real screen: the overlay comes up over Snip's
// fake monitors (`e2e_snip`, never shown, driven by posted messages), and
// the recording is a stand-in (`capture::start_fake`): made-up pages turning
// every second, looked at every half second, and a small fixture MP4 for its
// video (pages turning, nothing of anyone's). The frames are kept by the real
// code (`frames::Keeper`, chat screenshots naming their recording).
//
// - The shortcut's overlay says what it's for; letting go records: "●
//   Recording" on the Yap bar with its clock; stopping puts one recording in
//   the box (its first frame, ▶, its length), its frames waiting as
//   screenshots that name it, in order; its video served in parts (206).
// - Sent: the model gets the frames as pictures and a line saying what they
//   are and when; the question keeps them; the thread plays the video.
// - ■ on the bar stops it too; Esc while choosing records nothing.
// - Settings → Shortcuts has its shortcut, Win+Alt+V.
import fs from 'node:fs';
import path from 'node:path';
import { test as base, expect, openSettings, closeSettings, expectStore } from './support/fixtures.js';
import { startFakeLlm } from './support/fake-llm.js';

const TEST_KEY = 'e2e-fake-key';

const test = base.extend({
  fakeLlm: [
    async ({}, use) => {
      const fake = await startFakeLlm();
      await use(fake);
      await fake.close();
    },
    { scope: 'worker' },
  ],
  yapOptions: [
    async ({ fakeLlm }, use) => {
      await use({
        name: 'recording',
        config: {
          ppApiKeys: { anthropic: TEST_KEY },
          llmScopes: {
            chat: { enabled: true, provider: 'anthropic', baseUrl: fakeLlm.base, model: 'claude-haiku-5-5', apiKey: TEST_KEY, apiKeys: {}, prompt: '', disableThinking: false },
          },
          meetingReminder: 'never',
        },
      });
    },
    { scope: 'worker' },
  ],
});

const MONITORS = [
  { x: 0, y: 0, width: 1280, height: 720, scale: 1 },
  { x: 1280, y: 0, width: 960, height: 540, scale: 1.5 },
];

const box = (main) => main.getByRole('textbox', { name: 'Message' });
const attachments = (main) => main.getByTestId('chat-attachments');
const last = (yap) => yap.invoke('e2e_snip_last');
const state = (yap) => yap.invoke('record_state');

/** The record shortcut's overlay over the fake monitors. */
async function choose(yap) {
  await yap.invoke('e2e_snip', { monitors: MONITORS, start: false });
  await yap.invoke('record_start', { origin: 'shortcut' });
  await expect.poll(async () => (await last(yap))?.outcome, { message: 'the overlay to come up' }).toBe('selecting');
  await expect.poll(async () => (await state(yap)).phase).toBe('choosing');
}

/** A box dragged on the first fake monitor: the recording starts. */
async function record(yap) {
  await yap.invoke('e2e_snip_input', {
    screen: 0,
    events: [
      { kind: 'down', x: 100, y: 80 },
      { kind: 'move', x: 400, y: 260 },
      { kind: 'up', x: 740, y: 440 },
    ],
  });
  await expect.poll(async () => (await last(yap))?.outcome, { message: 'the recording to start' }).toBe('recording');
  await expect.poll(async () => (await state(yap)).phase).toBe('recording');
}

async function waitingFrames(yap) {
  return ((await yap.invoke('chat_waiting_get'))?.images ?? []).filter((i) => i.video && i.source === 'recording');
}

async function waitingSheets(yap) {
  return ((await yap.invoke('chat_waiting_get'))?.images ?? []).filter((i) => i.source === 'recording-sheet');
}

test('the shortcut chooses what, letting go records, stopping puts one recording in the box', async ({ yap, main, shot }) => {
  await choose(yap);
  await record(yap);
  // "● Recording 0:01 ■" on the Yap bar, its clock going.
  const line = yap.overlay.getByTestId('bar-recording');
  await expect(line).toBeVisible();
  await expect(line).toContainText('Recording');
  await expect(line).toContainText('to stop');
  await expect.poll(() => yap.overlay.getByTestId('bar-recording-clock').textContent(), { timeout: 5_000 }).toMatch(/^0:0[1-9]$/);
  const id = (await state(yap)).id;
  expect(id).toMatch(/^rec_[0-9a-f]{16}$/);
  // The bar (its "● Recording") is out of the capture while it records; the main window stays in.
  const affinity = () => yap.invoke('capture_affinity').then((a) => a.windows);
  await expect.poll(async () => (await affinity()).overlay).toBe(0x11);
  expect((await affinity()).settings).toBe(0);
  await shot(yap.overlay, '01-recording-on-the-bar');
  // Three pages turn while it records (one a second).
  await main.waitForTimeout(3_200);
  await yap.invoke('record_stop');
  await expect.poll(async () => (await state(yap)).phase, { timeout: 10_000 }).toBe('idle');
  await expect(line).toHaveCount(0);
  // …and back in once it stops.
  await expect.poll(async () => (await affinity()).overlay).toBe(0);

  // Chat comes up with one recording in the box: its first frame, ▶, its length.
  await expect(attachments(main)).toBeVisible();
  const tile = main.getByTestId('chat-recording-tile');
  await expect(tile).toHaveCount(1);
  // (Its length: from the start to the stop, the bar's checks above included.)
  await expect(main.getByTestId('chat-recording-length')).toHaveText(/^0:(0[3-9]|1\d)$/);
  // Its frames wait as screenshots that name it, in order, one per page.
  const frames = await waitingFrames(yap);
  expect(frames.length).toBeGreaterThanOrEqual(3);
  expect(new Set(frames.map((f) => f.video))).toEqual(new Set([id]));
  expect(frames.every((f) => f.source === 'recording')).toBe(true);
  const times = frames.map((f) => f.atMs);
  expect([...times].sort((a, b) => a - b)).toEqual(times);
  // Its video and details beside them, in chat-videos/.
  const dir = path.join(yap.dataDir, 'chat-videos');
  expect(fs.existsSync(path.join(dir, `${id}.mp4`))).toBe(true);
  const meta = JSON.parse(fs.readFileSync(path.join(dir, `${id}.json`), 'utf8'));
  expect(meta.frames.map((f) => f.image)).toEqual(frames.map((f) => f.id));
  expect(meta.durationMs).toBeGreaterThanOrEqual(3_000);
  // The video comes in parts, as a player asks (206, Content-Range).
  const part = await main.evaluate(async (rec) => {
    const r = await fetch(`http://yapsnip.localhost/video%2F${rec}`, { headers: { Range: 'bytes=0-99' } });
    return { status: r.status, range: r.headers.get('content-range'), type: r.headers.get('content-type'), bytes: (await r.arrayBuffer()).byteLength };
  }, id);
  expect(part).toMatchObject({ status: 206, type: 'video/mp4', bytes: 100 });
  expect(part.range).toMatch(/^bytes 0-99\/\d+$/);
  // A click plays it, in the viewer.
  await tile.locator('.thumb').click();
  const player = main.getByTestId('recording-player');
  await expect(player).toBeVisible();
  await expect(player).toHaveAttribute('src', new RegExp(`video%2F${id}$`));
  await expect.poll(() => player.evaluate((v) => v.readyState >= 1 && v.duration > 0), { timeout: 10_000 }).toBe(true);
  await shot(main, '02-recording-in-the-box');
  await main.keyboard.press('Escape');
  await expect(player).toHaveCount(0);
});

test('sent: the model gets its frames and a line saying what they are, and the thread plays it', async ({ yap, main, fakeLlm, shot }) => {
  // A recording of its own, the box empty first.
  await yap.invoke('chat_waiting_clear');
  await choose(yap);
  await record(yap);
  await main.waitForTimeout(3_200);
  await yap.invoke('record_stop');
  await expect(main.getByTestId('chat-recording-tile')).toHaveCount(1);
  const frames = await waitingFrames(yap);
  expect(frames.length).toBeGreaterThanOrEqual(3);
  const before = fakeLlm.requests.length;
  fakeLlm.scriptChat([{ content: 'The pages turn one by one.' }]);
  await box(main).fill('What happens in this?');
  await box(main).press('Enter');
  await expect(main.locator('.cbubble.assistant').last()).toContainText('The pages turn one by one.');
  const asked = fakeLlm.requests.slice(before).find((r) => r.images?.length);
  expect(asked, 'a request with the frames').toBeTruthy();
  expect(asked.images).toHaveLength(frames.length);
  const said = JSON.stringify(asked.messages);
  expect(said).toContain('A screen recording came with this question');
  expect(said).toContain('its frames in order, each a still from when the picture changed, at 0:00.0');
  // The question keeps every frame, naming its recording.
  const id = frames[0].video;
  await expectStore(yap, 'chats.json', (s) =>
    s.conversations.some((c) => c.messages.some((m) => m.images?.filter((i) => i.source === 'recording').length === frames.length && m.images.every((i) => i.video === id)))
  );
  // The thread plays it: its first frame the poster, its length and frames under it.
  const card = main.getByTestId('chat-recording').last();
  await expect(card).toBeVisible();
  await expect(card.getByTestId('chat-recording-video')).toHaveAttribute('src', new RegExp(`video%2F${id}$`));
  await expect(card).toContainText(`Screen recording · `);
  await expect(card).toContainText(`${frames.length} frames`);
  await expect(main.locator('.cbubble.user').last().locator('.shots .shotframe:not(.recframe)')).toHaveCount(0);
  await shot(main, '03-recording-in-the-thread');
});

test('■ on the Yap bar stops it; Esc while choosing records nothing', async ({ yap, main }) => {
  await choose(yap);
  await record(yap);
  await main.waitForTimeout(1_200);
  await yap.overlay.getByTestId('bar-record-stop').click();
  await expect.poll(async () => (await state(yap)).phase, { timeout: 10_000 }).toBe('idle');
  await expect(main.getByTestId('chat-recording-tile').first()).toBeVisible();
  await yap.invoke('chat_waiting_clear');

  await choose(yap);
  await yap.invoke('e2e_snip_input', { screen: 0, events: [{ kind: 'esc' }] });
  await expect.poll(async () => (await last(yap))?.outcome).toBe('cancelled');
  await expect.poll(async () => (await state(yap)).phase).toBe('idle');
  expect(await waitingFrames(yap)).toHaveLength(0);
});

test('Settings → Shortcuts: Record the screen, Win+Alt+V', async ({ yap, main }) => {
  const dialog = await openSettings(main, 'Shortcuts');
  const row = dialog.locator('[data-setting="shortcut-record"]');
  await expect(row).toContainText('Record the screen');
  // Win + Alt + V by default ("V for video").
  await expect(row.getByRole('button', { name: /Change$/ })).toContainText('V');
  expect((await yap.invoke('get_config')).recordHotkey).toBe('kb:alt+win+86');
  await closeSettings(main);
});

test('Settings → Privacy: where recordings go (open, change, back to Yap\'s), how long they\'re kept, delete all', async ({ yap, main }) => {
  const mine = path.join(yap.dataDir, '..', `recordings-${Date.now()}`);
  fs.mkdirSync(mine, { recursive: true });
  const dialog = await openSettings(main, 'Privacy & data');
  const group = dialog.locator('#settings-recordings');
  await expect(group).toContainText('Screen recordings');
  const where = dialog.locator('[data-setting="recordings-folder"]');
  await expect(where).toContainText('chat-videos');
  await expect(dialog.locator('[data-setting="recordings-keep"]')).toContainText('Keep recordings');
  // Change…: a folder of their own (a test run names it in place of Windows' dialog).
  await yap.invoke('e2e_workspace', { path: mine });
  await where.getByRole('button', { name: 'Change…' }).click();
  await expect(where).toContainText(path.basename(mine));
  await expect.poll(async () => (await yap.invoke('get_config')).recordingDir).toBe(mine);
  await closeSettings(main);
  // A recording made now goes there; its details stay in Yap's own folder.
  await yap.invoke('chat_waiting_clear');
  await choose(yap);
  await record(yap);
  await main.waitForTimeout(1_200);
  await yap.invoke('record_stop');
  await expect.poll(async () => (await state(yap)).phase, { timeout: 10_000 }).toBe('idle');
  const id = (await waitingFrames(yap))[0].video;
  expect(fs.existsSync(path.join(mine, `${id}.mp4`))).toBe(true);
  expect(fs.existsSync(path.join(yap.dataDir, 'chat-videos', `${id}.json`))).toBe(true);
  const part = await main.evaluate(async (rec) => (await fetch(`http://yapsnip.localhost/video%2F${rec}`, { headers: { Range: 'bytes=0-9' } })).status, id);
  expect(part).toBe(206);
  // Use Yap's folder: back to its own.
  const again = await openSettings(main, 'Privacy & data');
  const where2 = again.locator('[data-setting="recordings-folder"]');
  await where2.getByRole('button', { name: "Use Yap's folder" }).click();
  await expect(where2).toContainText('chat-videos');
  await expect.poll(async () => (await yap.invoke('get_config')).recordingDir).toBe('');
  // Delete all: the video and its frames go, and the box's.
  await again.locator('[data-setting="recordings-delete"]').getByRole('button', { name: 'Delete all…' }).click();
  await main.getByRole('button', { name: 'Delete recordings' }).click();
  await expect.poll(() => fs.existsSync(path.join(mine, `${id}.mp4`))).toBe(false);
  await expect.poll(async () => (await waitingFrames(yap)).length).toBe(0);
  await closeSettings(main);
});

test('what you say while recording goes with it, each line at its moment, to the model and under the player', async ({ yap, main, fakeLlm, shot }) => {
  // recording/voice.rs: a test run "hears" the lines it staged (never the microphone).
  await yap.invoke('chat_waiting_clear');
  await yap.invoke('e2e_recording_said', {
    lines: [
      { tMs: 1_200, text: "the bag isn't coming in nicely" },
      { tMs: 2_600, text: 'and now it spins too fast' },
    ],
  });
  await choose(yap);
  await record(yap);
  // 🎙 on the bar: what's said is transcribed too.
  await expect(yap.overlay.getByTestId('bar-recording-voice')).toBeVisible();
  await main.waitForTimeout(3_200);
  await yap.invoke('record_stop');
  await expect(main.getByTestId('chat-recording-tile')).toHaveCount(1);
  const id = (await waitingFrames(yap))[0].video;
  const meta = JSON.parse(fs.readFileSync(path.join(yap.dataDir, 'chat-videos', `${id}.json`), 'utf8'));
  expect(meta.said).toEqual([
    { tMs: 1_200, text: "the bag isn't coming in nicely" },
    { tMs: 2_600, text: 'and now it spins too fast' },
  ]);
  // In the box, before sending: how many lines on the tile, the first words under it (no card, nothing to open).
  await expect(attachments(main).getByTestId('chat-recording-said-count')).toHaveText('2');
  await expect(main.getByTestId('chat-recording-said-line')).toHaveText("the bag isn't coming in nicely");
  await shot(main, '04-what-you-said-in-the-box');
  const before = fakeLlm.requests.length;
  fakeLlm.scriptChat([{ content: 'The bag fades in late.' }]);
  await box(main).fill('What goes wrong?');
  await box(main).press('Enter');
  await expect(main.locator('.cbubble.assistant').last()).toContainText('The bag fades in late.');
  const asked = fakeLlm.requests.slice(before).find((r) => r.images?.length);
  const words = JSON.stringify(asked.messages);
  expect(words).toContain("While recording, the user said (on the frames' clock): 0:01.2 \u201cthe bag isn't coming in nicely\u201d; 0:02.6 \u201cand now it spins too fast\u201d.");
  // In the thread: a written message under the player, a line each with its moment; a moment plays from there.
  const said = main.locator('.cbubble.user').last().getByTestId('chat-recording-said');
  await expect(said.locator('.saidline')).toHaveText(["0:01the bag isn't coming in nicely", '0:03and now it spins too fast']);
  const video = main.locator('.cbubble.user').last().getByTestId('chat-recording-video');
  await video.evaluate((v) => v.readyState >= 1 || new Promise((ok) => v.addEventListener('loadedmetadata', ok, { once: true })));
  await said.getByTestId('chat-recording-said-at').last().click();
  await expect.poll(() => video.evaluate((v) => Math.abs(v.currentTime - Math.min(2.6, v.duration)) < 0.4)).toBe(true);
  await video.evaluate((v) => v.pause());
  await shot(main, '05-what-you-said-in-the-thread');
});

test('the assistant\'s shortcut while recording stops it and asks about it: the recording and the question as one message', async ({ yap, main, fakeLlm }) => {
  await yap.invoke('chat_waiting_clear');
  await choose(yap);
  await record(yap);
  await main.waitForTimeout(2_200);
  // What the question will say (in the microphone's place), heard for a moment once it listens.
  await yap.invoke('e2e_snip_question', { text: 'Why does the bag fade in late?', listenMs: 300 });
  const before = fakeLlm.requests.length;
  fakeLlm.scriptChat([{ content: 'Its animation waits for the window.' }]);
  // The assistant's shortcut, pressed in Yap's own window (its in-page fallback's command).
  await yap.invoke('assistant_key', { pressed: true });
  await yap.invoke('assistant_key', { pressed: false });
  await expect.poll(async () => (await state(yap)).phase, { timeout: 10_000 }).toBe('idle');
  // One message: the question's words with the recording.
  await expect.poll(() => fakeLlm.requests.slice(before).filter((r) => r.images?.length).length, { timeout: 15_000 }).toBe(1);
  const asked = fakeLlm.requests.slice(before).find((r) => r.images?.length);
  expect(asked.user).toContain('Why does the bag fade in late?');
  expect(JSON.stringify(asked.messages)).toContain('A screen recording came with this question');
  const bubble = main.locator('.cbubble.user', { hasText: 'Why does the bag fade in late?' });
  await expect(bubble.getByTestId('chat-recording')).toBeVisible();
  await expect(main.locator('.cbubble.assistant').last()).toContainText('Its animation waits for the window.');
});

test('clicks are listed and ringed, every frame is on a contact sheet, and what was recorded is said', async ({ yap, main, fakeLlm }) => {
  await yap.invoke('chat_waiting_clear');
  await choose(yap);
  await record(yap);
  await main.waitForTimeout(1_100);
  // A click in the box (it's 100, 80 to 740, 440 on the first fake monitor): heard, looked at just after.
  await yap.invoke('e2e_recording_click', { x: 300, y: 200 });
  await main.waitForTimeout(1_600);
  await yap.invoke('record_stop');
  await expect(main.getByTestId('chat-recording-tile')).toHaveCount(1);
  const frames = await waitingFrames(yap);
  const sheets = await waitingSheets(yap);
  expect(sheets).toHaveLength(1);
  const id = frames[0].video;
  const meta = JSON.parse(fs.readFileSync(path.join(yap.dataDir, 'chat-videos', `${id}.json`), 'utf8'));
  expect(meta.clicks).toHaveLength(1);
  expect(meta.clicks[0]).toMatchObject({ button: 'left' });
  expect(meta.frames.some((f) => f.mark === 'click')).toBe(true);
  expect(meta.sheets).toHaveLength(1);
  expect(meta.captured).toMatchObject({ boxW: 640, boxH: 360, screenW: 1280, screenH: 720 });
  // The tile counts frames, never the sheet.
  const before = fakeLlm.requests.length;
  fakeLlm.scriptChat([{ content: 'You clicked the bag.' }]);
  await box(main).fill('What did I click?');
  await box(main).press('Enter');
  await expect(main.locator('.cbubble.assistant').last()).toContainText('You clicked the bag.');
  const asked = fakeLlm.requests.slice(before).find((r) => r.images?.length);
  const words = JSON.stringify(asked.messages);
  expect(words).toContain('Recorded a 640 × 360 box at (100, 80) of a 1280 × 720 screen');
  expect(words).toContain('The user clicked (frame pixels; the frame just after each is ringed):');
  // Few enough frames to send them all: no sheet among the pictures.
  expect(asked.images).toHaveLength(frames.length);
  await expect(main.getByTestId('chat-recording').last()).toContainText(`${frames.length} frames`);
});
