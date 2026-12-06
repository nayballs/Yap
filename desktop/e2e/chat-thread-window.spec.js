// A long chat stays quick — the thread's window (6 Dec 2026; the maintainer's Code chat of 778 messages and ~37 MB of
// step logs lagged, and Claude's working line never showed until the answer did):
// - The thread draws its latest stretch (views/chat/threadWindow.js: `WINDOW`), "Show N earlier
//   messages" at its top; scrolling up to it draws `MORE`, the message you were reading staying
//   where it was. Nothing is lost: every message stays in the conversation.
// - A chapter far up (the chapters menu) and a search result far up are drawn first, then shown.
// - Another chat opens at its latest stretch again.
// - core/agents.js `turnsOf`: worked out once a log, and a turn that didn't change handed back as
//   the same object (AgentWork's steps aren't worked out again while another turn works).
// - threadWindow.js's own arithmetic.
import { test as base, expect, openView } from './support/fixtures.js';
import { turnsOf, sameTurn } from '../src/lib/core/agents.js';
import { WINDOW, MORE, windowStart, earlierStart, startFor } from '../src/lib/views/chat/threadWindow.js';

const NOW = Math.floor(Date.now() / 1000);
const COUNT = 300;
/** A long chat: questions and answers, a chapter's mark near its start, a word only message 7 has. */
function longChat(id, title) {
  const messages = [];
  for (let i = 0; i < COUNT; i++) {
    const asking = i % 2 === 0;
    const m = asking
      ? { role: 'user', text: `Question ${i} about the allotment plan`, ts: NOW - (COUNT - i) * 60 }
      : { role: 'assistant', text: `Answer ${i}: a short note on beds, paths and the compost heap.`, ts: NOW - (COUNT - i) * 60 + 5 };
    if (i === 7) m.text = 'Answer 7: the quinceberry hedge goes along the north fence.';
    if (i === 9) m.chapter = { title: 'Planting the hedge', summary: 'Where the hedge goes' };
    messages.push(m);
  }
  return { id, title, createdTs: NOW - COUNT * 60, updatedTs: NOW, messages };
}
const CHATS = {
  conversations: [longChat(201, 'Allotment planning'), { id: 202, title: 'Short chat', createdTs: NOW - 60, updatedTs: NOW - 60, messages: [{ role: 'user', text: 'Hi', ts: NOW - 60 }, { role: 'assistant', text: 'Hello.', ts: NOW - 59 }] }],
};

const test = base.extend({
  yapOptions: [
    async ({}, use) => {
      await use({ name: 'chat-thread-window', config: { memoryLearnChats: false }, data: { 'chats.json': CHATS } });
    },
    { scope: 'worker' },
  ],
});

const bubbles = (main) => main.getByTestId('chat-column').locator('[data-msg-id]');
const earlier = (main) => main.getByTestId('chat-earlier');

async function openChat(main, id) {
  await openView(main, 'Chat');
  await main.locator(`.conv[data-conv="${id}"]`).click();
  await expect(main.locator(`.conv[data-conv="${id}"]`)).toHaveClass(/active/);
}

test('a long chat draws its latest stretch; scrolling up draws earlier ones, your place kept', async ({ main, shot }) => {
  await openChat(main, 201);
  // The latest WINDOW drawn, the newest at the foot; the rest waiting above.
  await expect(bubbles(main).last()).toHaveAttribute('data-msg-id', `chat:201:${COUNT - 1}`);
  await expect(bubbles(main)).toHaveCount(WINDOW);
  await expect(bubbles(main).first()).toHaveAttribute('data-msg-id', `chat:201:${COUNT - WINDOW}`);
  await expect(earlier(main)).toContainText(`Show ${COUNT - WINDOW} earlier messages`);
  await shot(main, '01-long-chat-latest-stretch');

  // Scrolled up to the top: MORE drawn, the message that was first still where it was on screen.
  const first = main.locator(`[data-msg-id="chat:201:${COUNT - WINDOW}"]`);
  const thread = main.getByTestId('chat-column').locator('xpath=..');
  await thread.evaluate((el) => el.scrollTo({ top: 0 }));
  await expect(bubbles(main)).toHaveCount(WINDOW + MORE);
  const top = await first.evaluate((el) => el.getBoundingClientRect().top);
  expect(Math.abs(top - (await thread.evaluate((el) => el.getBoundingClientRect().top)))).toBeLessThan(80);
  await expect(earlier(main)).toContainText(`Show ${COUNT - WINDOW - MORE} earlier messages`);
  // Up to the top again: more again.
  await thread.evaluate((el) => el.scrollTo({ top: 0 }));
  await expect(bubbles(main)).toHaveCount(WINDOW + 2 * MORE);
});

test('a chapter far up and a search result far up are drawn first, then shown', async ({ main }) => {
  await openChat(main, 201);
  await expect(bubbles(main)).toHaveCount(WINDOW);
  // The chapters menu: its chapter starts at message 8 (the question before its answer), far above what's drawn.
  const chapters = main.getByTestId('chat-chapters');
  await chapters.hover();
  await chapters.getByTestId('chat-chapters-item').filter({ hasText: 'Planting the hedge' }).click();
  const divider = main.locator('[data-testid="chat-chapter"][data-chapter="8:above"]');
  await expect(divider).toBeVisible();
  await expect(divider).toBeInViewport();

  // Another chat, then back: its latest stretch again.
  await openChat(main, 202);
  await openChat(main, 201);
  await expect(bubbles(main)).toHaveCount(WINDOW);

  // A search for a word only message 7 has: the result opens the chat there.
  await openChat(main, 202);
  await main.getByRole('searchbox', { name: 'Search chats' }).fill('quinceberry');
  const hits = main.getByRole('group', { name: 'Chats that match' });
  await expect(hits.getByRole('button')).toHaveCount(1);
  await hits.getByRole('button').first().click();
  const hit = main.locator('[data-msg-id="chat:201:7"]');
  await expect(hit).toBeFocused();
  await expect(hit).toBeInViewport();
});

test("threadWindow.js: the latest stretch, earlier ones, and a message's place", () => {
  expect(windowStart(10)).toBe(0);
  expect(windowStart(COUNT)).toBe(COUNT - WINDOW);
  expect(windowStart(COUNT, 100)).toBe(100);
  // Never past the latest stretch; a bad value is none.
  expect(windowStart(COUNT, COUNT)).toBe(COUNT - WINDOW);
  expect(windowStart(COUNT, -3)).toBe(COUNT - WINDOW);
  expect(earlierStart(100)).toBe(100 - MORE);
  expect(earlierStart(10)).toBe(0);
  expect(startFor(7, 260)).toBe(5);
  expect(startFor(0, 260)).toBe(0);
  expect(startFor(280, 260)).toBe(260);
});

test('core/agents.js turnsOf: once a log, and an unchanged turn is the same object', () => {
  const agent = { id: 'a1', turnList: [{ n: 1, title: 'First', status: 'done' }, { n: 2, title: 'Second', status: 'running' }] };
  const log = [
    { turn: 1, step: { kind: 'read' } },
    { turn: 1, said: 'Done one.' },
    { turn: 2, step: { kind: 'edit' } },
  ];
  const a = turnsOf(agent, log);
  // The same log and list: the very same answer.
  expect(turnsOf(agent, log)).toBe(a);
  expect(a.map((t) => t.events.length)).toEqual([2, 1]);
  // The log grows in turn 2 only: turn 1 is the object it was; turn 2 a new one with the new event.
  const grown = [...log, { turn: 2, said: 'Working on two.' }];
  const b = turnsOf(agent, grown);
  expect(b[0]).toBe(a[0]);
  expect(b[1]).not.toBe(a[1]);
  expect(b[1].events).toHaveLength(2);
  // A turn whose record changed (its status) is new too, though its events didn't.
  const done = { id: 'a1', turnList: [agent.turnList[0], { ...agent.turnList[1], status: 'done' }] };
  const c = turnsOf(done, grown);
  expect(c[0]).toBe(a[0]);
  expect(c[1]).not.toBe(b[1]);
  expect(c[1].status).toBe('done');
  // sameTurn: empty lists are as good as each other; a different last event is another turn.
  expect(sameTurn({ n: 1, files: [], events: [] }, { n: 1, files: [], events: [] })).not.toBeNull();
  expect(sameTurn({ n: 1, events: [{ x: 1 }] }, { n: 1, events: [{ x: 1 }] })).toBeNull();
});
