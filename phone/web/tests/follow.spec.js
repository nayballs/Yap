// The open chat, followed (7 Dec 2026): a chat open on the phone changes
// as the PC's does, whoever asked there. `chat_changed` (a question asked on
// the PC, an answer, a report) asks for the thread again, at once or once
// this phone's own question is over; `live` draws the answer being written
// there (or a Code chat's own Claude at work) under the thread's last
// message, with its step, until the thread has the answer (`end`, `kept`).
// Back after a dropped connection (the phone locked, the Wi-Fi), the page
// asks for its chat again. Yap on the PC mocked. Fictional, as everything
// in this public repo.
import { test, expect } from '@playwright/test';
import { servePage, seedDevice, mockPc, open, ready, type, snapshot, CAN } from './support/harness.js';
import { mockCodePc, AGENT_ID } from './support/code-pc.js';

const DIR = 'test-results/link/screenshots';

/** Chat 41 as the PC has it: one question and its answer. */
const before = () => ({
  title: 'Trip packing list',
  messages: [
    { role: 'user', text: 'What should I pack for three days of hiking in the rain?' },
    { role: 'assistant', text: 'Layers: a waterproof jacket, two base layers and spare socks.', id: 'chat:41:1' },
  ],
});
/** …with a question typed on the PC. */
const asked = () => {
  const t = before();
  t.messages.push({ role: 'user', text: 'Is a 35-litre rucksack enough?' });
  return t;
};
/** …and its answer. */
const answered = () => {
  const t = asked();
  t.messages.push({ role: 'assistant', text: 'Yes, for three days if you stay in huts.', id: 'chat:41:3' });
  return t;
};

/** The phone in chat 41 from the start (`yap.link.chat`): it asks for it once it's up. */
async function inChat(page, opts = {}) {
  await page.addInitScript(() => {
    if (!sessionStorage.getItem('in-chat')) {
      localStorage.setItem('yap.link.chat', '41');
      sessionStorage.setItem('in-chat', '1');
    }
  });
  const pc = await mockPc(page, { can: CAN, threads: { 41: before() }, ...opts });
  await open(page);
  await ready(page, pc);
  await expect(page.getByTestId('turn')).toHaveCount(1);
  return pc;
}

const live = (page) => page.getByTestId('live');
const opens = (pc) => pc.of('open_chat').length;

test.beforeEach(async ({ page }) => {
  await servePage(page);
  await seedDevice(page);
});

test('a question asked on the PC comes in, then its answer as it is written, then the answer itself', async ({ page }) => {
  const pc = await inChat(page);
  const first = opens(pc);
  // The PC saved a question typed there: the thread again, the question in it.
  pc.threads[41] = asked();
  pc.send({ type: 'chat_changed', chat: 41 });
  await expect.poll(() => opens(pc)).toBe(first + 1);
  await expect(page.getByTestId('turn')).toHaveCount(2);
  await expect(page.getByTestId('turn').nth(1).getByTestId('heard')).toHaveText('Is a 35-litre rucksack enough?');
  // Its answer being written there: its step first, under the question…
  pc.send({ type: 'live', chat: 41, text: '', step: 'Searching the web · rucksack sizes' });
  await expect(live(page).getByTestId('live-step')).toBeVisible();
  await expect(live(page).getByTestId('live-step')).toContainText('Searching the web · rucksack sizes');
  await expect(live(page).getByTestId('live-answer')).toHaveCount(0);
  // …then its words, whole so far each time.
  pc.send({ type: 'live', chat: 41, text: 'Yes, for three', step: 'Writing the answer' });
  await expect(live(page).getByTestId('live-answer')).toHaveText('Yes, for three');
  pc.send({ type: 'live', chat: 41, text: 'Yes, for three days if you', step: 'Writing the answer' });
  await expect(live(page).getByTestId('live-answer')).toHaveText('Yes, for three days if you');
  await expect(live(page).getByTestId('live-step')).toContainText('Writing the answer');
  // (Another chat's answer: not this one's.)
  pc.send({ type: 'live', chat: 38, text: 'Something else', step: 'Thinking' });
  await page.waitForTimeout(200);
  await expect(live(page).getByTestId('live-answer')).toHaveText('Yes, for three days if you');
  await page.screenshot({ path: `${DIR}/follow-live-answer-390x844-light.png` });
  // Saved: over, and the thread asked for again has it — the live answer gives way to it.
  pc.threads[41] = answered();
  pc.send({ type: 'live', chat: 41, text: '', step: '', end: true, kept: true });
  await expect.poll(() => opens(pc)).toBe(first + 2);
  await expect(live(page)).toHaveCount(0);
  await expect(page.getByTestId('turn')).toHaveCount(2);
  await expect(page.getByTestId('turn').nth(1).getByTestId('answer')).toHaveText('Yes, for three days if you stay in huts.');
  // (The page's own record of it: nothing live left.)
  expect((await snapshot(page)).live).toBeNull();
});

test('an answer over before its thread has it stays until the thread does; one over with nothing saved goes at once', async ({ page }) => {
  const pc = await inChat(page);
  pc.threads[41] = asked();
  pc.send({ type: 'chat_changed', chat: 41 });
  await expect(page.getByTestId('turn')).toHaveCount(2);
  pc.send({ type: 'live', chat: 41, text: 'Yes, for three days', step: 'Writing the answer' });
  await expect(live(page).getByTestId('live-answer')).toHaveText('Yes, for three days');
  // Over, its answer saved, but the thread the page asks for doesn't have it yet (a report still being made): the
  // words stay, their step gone.
  const n = opens(pc);
  pc.send({ type: 'live', chat: 41, text: '', step: '', end: true, kept: true });
  await expect.poll(() => opens(pc)).toBe(n + 1);
  await expect(live(page)).toHaveAttribute('data-ended', 'true');
  await expect(live(page).getByTestId('live-answer')).toHaveText('Yes, for three days');
  await expect(live(page).getByTestId('live-step')).toHaveCount(0);
  // The PC's notice once it's in: the answer, the live words gone.
  pc.threads[41] = answered();
  pc.send({ type: 'chat_changed', chat: 41 });
  await expect(live(page)).toHaveCount(0);
  await expect(page.getByTestId('turn').nth(1).getByTestId('answer')).toHaveText('Yes, for three days if you stay in huts.');

  // A turn that ended with nothing saved (an error on the PC): gone at once, nothing asked.
  pc.send({ type: 'live', chat: 41, text: 'Half an', step: 'Writing the answer' });
  await expect(live(page)).toHaveCount(1);
  const m = opens(pc);
  pc.send({ type: 'live', chat: 41, text: '', step: '', end: true });
  await expect(live(page)).toHaveCount(0);
  await page.waitForTimeout(200);
  expect(opens(pc)).toBe(m);
});

test("this phone's own question: its own answer shows it, never a live answer over it, and the thread waits till it's over", async ({ page }) => {
  const pc = await inChat(page);
  await type(page, pc, 'And for five days?');
  pc.send({ type: 'heard', text: 'And for five days?' });
  pc.send({ type: 'state', phase: 'thinking' });
  // (The PC never tees a phone's own question back to it; were one to come, it's not drawn.)
  pc.send({ type: 'live', chat: 41, text: 'Someone else', step: 'Thinking' });
  pc.threads[41] = asked();
  pc.send({ type: 'chat_changed', chat: 41 });
  await expect.poll(async () => (await snapshot(page)).threadAgain).toBe(true);
  await expect(live(page)).toHaveCount(0);
  const n = opens(pc);
  pc.send({ type: 'answer', text: 'Add a second base layer.', final: true, id: 'chat:41:3' });
  pc.send({ type: 'state', phase: 'idle' });
  // Over: the thread as the PC has it now.
  await expect.poll(() => opens(pc)).toBe(n + 1);
});

test('back after a dropped connection: the open chat asked for again, with what happened there meanwhile', async ({ page }) => {
  const pc = await inChat(page);
  const first = opens(pc);
  // An answer being written on the PC when the phone loses it (locked, the Wi-Fi gone).
  pc.threads[41] = asked();
  pc.send({ type: 'chat_changed', chat: 41 });
  await expect(page.getByTestId('turn')).toHaveCount(2);
  pc.send({ type: 'live', chat: 41, text: 'Yes, for', step: 'Writing the answer' });
  await expect(live(page)).toHaveCount(1);
  const asks = opens(pc);
  pc.threads[41] = answered();
  pc.close();
  // Back (its own retry): the chat as the PC has it now, the answer that came meanwhile in it.
  await expect(page.getByTestId('conn')).toHaveText('Connected to Office PC', { timeout: 15_000 });
  await expect.poll(() => opens(pc), { timeout: 15_000 }).toBe(asks + 1);
  expect(pc.conns.length).toBe(2);
  await expect(live(page)).toHaveCount(0);
  await expect(page.getByTestId('turn').nth(1).getByTestId('answer')).toHaveText('Yes, for three days if you stay in huts.');
  expect(first).toBeGreaterThan(0);
});

test("a Code chat's own Claude at work: what it writes and its step, and See each step opens its agent", async ({ page }) => {
  await page.addInitScript(() => {
    if (!sessionStorage.getItem('in-chat')) {
      localStorage.setItem('yap.link.chat', '12');
      sessionStorage.setItem('in-chat', '1');
    }
  });
  const pc = await mockCodePc(page);
  await open(page);
  await ready(page, pc);
  // (Its request and answer, then the agent's report and its answer.)
  await expect(page.getByTestId('turn')).toHaveCount(2);
  // A message typed in the Code chat on the PC, then Claude at work on it.
  pc.threads[12].messages.push({ role: 'user', text: 'Add the herbs bed to the schedule' });
  pc.send({ type: 'chat_changed', chat: 12 });
  await expect(page.getByTestId('turn')).toHaveCount(3);
  pc.send({ type: 'live', chat: 12, text: '', step: 'Reading notes.md', agent: AGENT_ID });
  await expect(live(page).getByTestId('live-step')).toContainText('Reading notes.md');
  pc.send({ type: 'live', chat: 12, text: "I'll add a row for the herbs bed.\n\nThe schedule", step: 'Editing notes.md', agent: AGENT_ID });
  await expect(live(page).getByTestId('live-answer')).toContainText("I'll add a row for the herbs bed.");
  await expect(live(page).getByTestId('live-answer')).toContainText('The schedule');
  await expect(live(page).getByTestId('live-step')).toContainText('Editing notes.md');
  await page.screenshot({ path: `${DIR}/follow-code-at-work-390x844-light.png` });
  // Its steps in full: the agent's live view.
  await expect(live(page)).toBeVisible();
  await live(page).getByTestId('live-open').click();
  await expect.poll(() => pc.of('agent_open').length).toBe(1);
  expect(pc.of('agent_open')[0].id).toBe(AGENT_ID);
});
