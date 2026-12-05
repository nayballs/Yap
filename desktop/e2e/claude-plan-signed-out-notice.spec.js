// Your Claude plan signed out, said wherever you are (desktop/src-tauri/src/ai/claude_plan/sign_in.rs,
// 5 Dec 2026; the maintainer: "I had no way to tell this was the case from inside yap"). The stand-in
// plays Claude Code (support/claude-plan.js), its `claude auth status` signed in while a file of this
// test's is there (YAP_FAKE_CLAUDE_SIGNED_IN_FILE), every run playing Claude Code's real "Not logged
// in" recording.
// - Signed in at the start: the plan's marker set. The file goes (Claude Code's sign-in ended), and
//   the next question on the plan hits it: Yap asks Claude Code again at once, the marker goes, and
//   "Your Claude plan is signed out" says so wherever the person is (a toast in the main window or
//   the Yap bar's card), with Sign in again.
// - Sign in again: Claude Code's own sign-in (test mode opens no terminal), watched; the file back
//   (signed in), the plan's marker comes back by itself — no focus on Yap's window needed — and
//   "Your Claude plan is back" says so, in the stale "signed out" notice's place.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { test, expect, expectStore } from './support/fixtures.js';
import { RECORDINGS, fakeClaude, planConfig, sendToast, askInNewChat } from './support/claude-plan.js';

const HERE = path.dirname(fileURLToPath(import.meta.url));
// A worker's own (`--repeat-each` runs copies side by side).
const DIR = path.join(HERE, '..', '..', 'test-results', `claude-plan-notice-w${process.env.TEST_WORKER_INDEX ?? 0}`);
const SIGNED_IN = path.join(DIR, 'signed-in');
fs.mkdirSync(DIR, { recursive: true });
fs.writeFileSync(SIGNED_IN, 'signed in');

test.use({
  yapOptions: {
    name: 'claude-plan-notice',
    env: fakeClaude(path.join(RECORDINGS, 'real-not-logged-in.jsonl'), { YAP_FAKE_CLAUDE_SIGNED_IN_FILE: SIGNED_IN }),
    // As left by an earlier sign-in: the marker set, Chat on the plan.
    config: planConfig({ 'claude-plan': 'claude-plan' }),
  },
});

/**
 * Where a notice titled `title` is: a toast in the main window ('window'), the Yap bar's card ('bar'), or
 * nowhere (null) — the notice policy puts it where the person is looking. With it, its button's label.
 */
async function notice(yap, main, title) {
  const toast = main.locator('.toast').filter({ hasText: title });
  if (await toast.count()) {
    const button = toast.last().getByRole('button', { name: 'Sign in again' });
    return { where: 'window', button: (await button.count()) ? 'Sign in again' : null };
  }
  const card = (await yap.invoke('bar_status')).cards.find((c) => c.title === title);
  return card ? { where: 'bar', button: card.primary?.label ?? null } : null;
}

test('Claude Code signed out: said wherever you are, with Sign in again; signed in, the plan is back by itself', async ({ yap, main, shot }) => {
  // Signed in at the start: the plan's marker set.
  await expectStore(yap, 'config.json', (c) => c.ppApiKeys?.['claude-plan'] === 'claude-plan');

  // Claude Code's sign-in ends; the next question on the plan hits it (Chat says so with the question, as ever).
  fs.rmSync(SIGNED_IN, { force: true });
  await askInNewChat(main, 'What is on today?');
  await expect(sendToast(main)).toContainText("Claude Code isn't signed in on this PC.", { timeout: 15_000 });
  // Yap asked Claude Code again at once: the marker went, and the notice says so, with Sign in again.
  await expectStore(yap, 'config.json', (c) => !c.ppApiKeys?.['claude-plan']);
  await expect.poll(() => notice(yap, main, 'Your Claude plan is signed out'), { timeout: 15_000 }).toMatchObject({ button: 'Sign in again' });
  await shot(main, '01-claude-plan-signed-out-notice');

  // Sign in again: Claude Code's own sign-in, watched. Signed in (the file back): the plan's marker by itself.
  await yap.invoke('alert_action', { action: 'planSignIn' });
  fs.writeFileSync(SIGNED_IN, 'signed in');
  await expectStore(yap, 'config.json', (c) => c.ppApiKeys?.['claude-plan'] === 'claude-plan');
  await expect.poll(() => notice(yap, main, 'Your Claude plan is back'), { timeout: 15_000 }).not.toBeNull();
  // …in the stale "signed out" notice's place: it's gone, from the window and the bar alike.
  await expect.poll(() => notice(yap, main, 'Your Claude plan is signed out')).toBeNull();
  await shot(main, '02-claude-plan-back');
});
