// A Call in Chat (desktop/src-tauri/src/chat/call.rs, desktop/src/lib/stores/voiceCall.svelte.js,
// the call parts of desktop/src/lib/views/chat/Composer.svelte), as the Claude app's: no call
// screen, the call lives in the message box.
// - The five-bar button beside the mic ("Talk to Yap"; "Talk to Claude" in a Code chat) starts
//   one; Settings → Voice Assistant → "Call button in Chat" hides it.
// - On a call the box says what's happening ("Listening…", "Muted…"), a glow behind it, the mic
//   mutes and unmutes, End call (with its dots) where the button was. Typing still works.
// - What's heard (staged with the debug-only `e2e_call_said`: a finished turn's transcript, as the
//   ear and the transcriber would hand it over) goes into this chat as a question, the answer is
//   read aloud (test mode: kept for `tts_e2e_spoken`), and the call carries on listening.
//
// Test mode's microphone is made up and the ear works on loudness: no models are downloaded
// (chat/call/models.rs), nothing real is heard. Turn-taking, echo cancellation and Smart Turn have
// their own unit tests (chat/call/turn.rs, echo.rs, mel.rs, ear.rs).
import {
  test as base,
  expect,
  openView,
  openSettings,
  closeSettings,
} from './support/fixtures.js';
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
        name: 'voice-call',
        config: {
          // Off in every other test run (support/yap.js): on here for the call's sounds.
          soundEnabled: true,
          ppApiKeys: { groq: TEST_KEY },
          llmScopes: {
            chat: {
              enabled: true,
              provider: 'groq',
              baseUrl: fakeLlm.base,
              model: 'openai/gpt-oss-20b',
              apiKey: TEST_KEY,
              apiKeys: {},
              prompt: '',
              disableThinking: false,
            },
          },
        },
      });
    },
    { scope: 'worker' },
  ],
});

const box = (main) => main.getByRole('textbox', { name: 'Message' });
const thread = (main) => main.locator('.msgs');
const spoken = (yap) => yap.invoke('tts_e2e_spoken');
/** Yap's sounds that played (test mode keeps them), oldest first. */
const sounds = async (yap) => (await yap.invoke('sound_e2e_heard', { clear: false })).filter((h) => !h.preview).map((h) => h.id);

test.beforeEach(async ({ yap }) => {
  await yap.invoke('call_end');
  await yap.invoke('tts_stop');
  await yap.invoke('tts_e2e_spoken', { clear: true });
  await yap.invoke('sound_e2e_heard', { clear: true });
});

test('a call in Chat: start, the box says Listening…, mute, a question answered out loud, End call', async ({
  yap,
  main,
  fakeLlm,
  shot,
}) => {
  await openView(main, 'Chat');
  await main.getByRole('button', { name: 'New chat' }).click();
  const start = main.getByRole('button', { name: 'Talk to Yap' });
  await expect(start).toBeVisible();
  await shot(main, '01-call-button');

  await start.click();
  const composer = main.locator('[data-callphase]');
  await expect(composer).toHaveAttribute('data-callphase', 'listening');
  await expect(box(main)).toHaveAttribute('placeholder', 'Listening…');
  await expect(main.getByRole('button', { name: 'End call' })).toBeVisible();
  // ■ right of End call for the whole call, as the Claude app's: the box never shifts.
  await expect(main.getByTestId('call-stop')).toBeVisible();
  await expect(start).toHaveCount(0);
  expect((await yap.invoke('call_state')).phase).toBe('listening');
  // A soft sound: you're on the call.
  await expect.poll(() => sounds(yap)).toEqual(['classic.callStart']);
  await shot(main, '02-listening');

  // The mic mutes the call, and unmutes it.
  await main.getByRole('button', { name: 'Mute', exact: true }).click();
  await expect(box(main)).toHaveAttribute('placeholder', /^Muted/);
  await expect(main.getByRole('button', { name: 'Unmute' })).toHaveAttribute('aria-pressed', 'true');
  await shot(main, '03-muted');
  await main.getByRole('button', { name: 'Unmute' }).click();
  await expect(box(main)).toHaveAttribute('placeholder', 'Listening…');

  // A turn heard: a question in this chat, the answer said out loud.
  fakeLlm.scriptChat([{ content: 'It starts at ten, in the big room.' }]);
  await yap.invoke('e2e_call_said', { text: 'what time does the fictional party start' });
  await expect(thread(main).locator('.cbubble.user').last()).toContainText('what time does the fictional party start');
  await expect(thread(main)).toContainText('It starts at ten, in the big room.');
  await expect.poll(async () => (await spoken(yap)).map((s) => s.text).join(' ')).toContain('It starts at ten');
  await shot(main, '04-answered');
  await yap.invoke('tts_stop');
  // Still on the call, listening again.
  await expect(composer).toHaveAttribute('data-callphase', 'listening');
  // Typing still works on a call.
  await box(main).fill('typed on a call');
  await expect(box(main)).toHaveValue('typed on a call');
  await box(main).fill('');

  await main.getByRole('button', { name: 'End call' }).click();
  await expect(main.getByRole('button', { name: 'Talk to Yap' })).toBeVisible();
  await expect(main.locator('[data-callphase]')).toHaveCount(0);
  expect((await yap.invoke('call_state')).phase).toBe('off');
  // And its end's sound.
  await expect.poll(() => sounds(yap)).toEqual(['classic.callStart', 'classic.callEnd']);
});

test('Settings: "Call button in Chat" hides the button and refuses a call', async ({ yap, main }) => {
  await openView(main, 'Chat');
  const dialog = await openSettings(main, 'Voice Assistant');
  const toggle = dialog.getByRole('button', { name: 'Call button in Chat' });
  await expect(toggle).toHaveAttribute('aria-pressed', 'true');
  await toggle.click();
  await expect(toggle).toHaveAttribute('aria-pressed', 'false');
  await closeSettings(main);
  await expect(main.getByRole('button', { name: 'Talk to Yap' })).toHaveCount(0);
  await expect(yap.invoke('call_start', { conversationId: null, code: false })).rejects.toThrow();

  // Back on for the other tests.
  const again = await openSettings(main, 'Voice Assistant');
  await again.getByRole('button', { name: 'Call button in Chat' }).click();
  await closeSettings(main);
  await expect(main.getByRole('button', { name: 'Talk to Yap' })).toBeVisible();
});
