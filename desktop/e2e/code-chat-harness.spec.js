// **Yap's own agent harness** (desktop/src-tauri/src/agents/harness.rs, 19 Dec
// 2026): a Code chat on the person's ChatGPT plan, with "Yap's own harness for
// other models (preview)" on, works directly through Yap's own tool loop — no
// Claude Code anywhere (none is installed in this test Yap). The fake ChatGPT
// (support/fake-chatgpt.js) plays the model: its tool calls scripted, its
// requests checked as OpenAI would.
//
// - The model reads the workspace with Yap's tools (in Yap's namespace), its
//   steps the same rows as Claude Code's, its words between steps; its
//   answer is the chat's, its reasoning sent back whole; the Yap bar says
//   "ChatGPT is working" while it works (the maintainer: "the pill … switches
//   to ChatGPT or whatever model is working").
// - The next message carries its session on (the earlier turn, its
//   reasoning); a path outside the workspace is refused.
// - Stop ends a call at once.
// - The preview off: a Code chat on ChatGPT is Chat's model's, as before.
import fs from 'node:fs';
import path from 'node:path';
import { test as base, expect, openView, openSettings, closeSettings, setConfig } from './support/fixtures.js';
import { startFakeChatGpt } from './support/fake-chatgpt.js';
import { RUNS } from './support/yap.js';
import { newCodeChat, toSide } from './support/code-chats.js';
import { workingLine, workerName } from '../src/lib/core/working.js';

const HERE = path.join(RUNS, 'code-chat-harness-spec');
const GARDEN = path.join(HERE, 'folders', 'garden-beds');
const CHAT = { enabled: true, provider: 'chatgpt', baseUrl: 'https://api.openai.com/v1', model: 'gpt-6.1-sol', apiKey: '', apiKeys: {}, prompt: '', disableThinking: false };

const test = base.extend({
  gpt: [
    async ({}, use) => {
      const fake = await startFakeChatGpt();
      await use(fake);
      await fake.close();
    },
    { scope: 'worker' },
  ],
  yapOptions: [
    async ({ gpt }, use) => {
      fs.rmSync(HERE, { recursive: true, force: true });
      fs.mkdirSync(path.join(GARDEN, 'src'), { recursive: true });
      fs.writeFileSync(path.join(GARDEN, 'notes.md'), '# Beds\nNorth bed: carrots\nSouth bed: beans\n');
      fs.writeFileSync(path.join(GARDEN, 'src', 'beds.js'), 'export const beds = 3;\nexport function water(bed) {\n  return bed.dry;\n}\n');
      fs.writeFileSync(path.join(GARDEN, 'AGENTS.md'), 'Beds are listed in notes.md.\n');
      fs.writeFileSync(path.join(HERE, 'folders', 'outside.txt'), 'not for the model\n');
      await use({
        name: 'code-chat-harness',
        env: gpt.env,
        config: { postProcessEnabled: false, ppProvider: 'ondevice', llmScopes: { chat: CHAT }, meetingReminder: 'never', memoryLearnChats: false },
      });
    },
    { scope: 'worker' },
  ],
});
test.describe.configure({ mode: 'serial' });

const thread = (main) => main.locator('.msgs');
const box = (main) => main.getByRole('textbox', { name: 'Message' });
const agents = (yap) => yap.invoke('agent_list');
const opened = (yap) => yap.invoke('chatgpt_e2e_opened');

async function send(main, text) {
  await box(main).fill(text);
  await main.getByRole('button', { name: 'Send' }).click();
}

/** Back in the Code chat the first test started (each test opens on Home): its agent's chat, on the Code side. */
async function backToChat(yap, main) {
  const agent = (await agents(yap))[0];
  await openView(main, 'Chat');
  await toSide(main, 'Code');
  await main.locator(`.conv[data-conv="${agent.conversation}"]`).click();
  await expect(main.getByTestId('chat-workspace-chip')).toHaveAttribute('data-workspace', 'garden-beds');
  return agent;
}

async function ended(yap, id, timeout = 30_000) {
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === id)?.status, { timeout, message: `agent ${id} to end` }).toMatch(/^(done|failed|stopped)$/);
  return (await agents(yap)).find((j) => j.id === id);
}

/** What the model was asked last, as the person said it. */
const lastAsked = (body) => {
  const u = [...(body.input || [])].reverse().find((i) => i.role === 'user');
  return typeof u?.content === 'string' ? u.content : (u?.content || []).map((p) => p.text || '').join(' ');
};
/** This turn's tool results (after the newest user message: a session carried on has earlier turns' too). */
const outputs = (body) => {
  const input = body.input || [];
  const from = input.map((i) => i.role).lastIndexOf('user');
  return input.slice(from + 1).filter((i) => i.type === 'function_call_output');
};
const call = (id, name, args) => ({ id: `fc_${id}`, type: 'function_call', status: 'completed', namespace: 'yap', name, call_id: id, arguments: JSON.stringify(args) });
const reasoning = (id, text) => ({ id: `rs_${id}`, type: 'reasoning', summary: [{ type: 'summary_text', text }], encrypted_content: `gAAAA-${id}` });
const message = (text) => ({ id: 'msg', type: 'message', role: 'assistant', content: [{ type: 'output_text', text, annotations: [] }] });

/** Settings → Language Models → ChatGPT → Continue with ChatGPT, approved on the fake's consent page. */
async function signIn(yap, main, gpt) {
  const dialog = await openSettings(main, 'Language Models');
  await dialog.getByRole('tab', { name: 'Chat & Voice Assistant' }).click();
  await dialog.getByRole('tab', { name: 'ChatGPT' }).click();
  const card = dialog.getByTestId('chatgpt-card');
  await card.getByRole('button', { name: 'Continue with ChatGPT' }).click();
  await expect.poll(async () => (await opened(yap)).length).toBeGreaterThan(0);
  const back = await fetch(gpt.approve((await opened(yap)).at(-1)));
  expect(back.status).toBe(200);
  const notice = main.getByRole('dialog', { name: "You're using your ChatGPT plan" });
  await notice.getByRole('button', { name: 'Got it' }).click();
  await expect(card).toContainText('Connected');
  await closeSettings(main);
}

test('a Code chat on the ChatGPT plan works through Yap\'s own harness: it reads the workspace, answers in its own words, and the bar says ChatGPT is working', async ({ yap, main, gpt, shot }) => {
  test.setTimeout(150_000);
  await setConfig(yap, main, { agentsEnabled: true, agentsDirect: true, agentsHarness: true, agentsSpeak: 'never', agentsMode: 'auto', webSearch: false, speakReplies: false, assistantScreen: false });
  await signIn(yap, main, gpt);
  if (!(await yap.invoke('workspaces_list')).some((f) => f.name === 'garden-beds')) await yap.invoke('workspaces_add', { path: GARDEN });
  await openView(main, 'Chat');
  await newCodeChat(main, 'garden-beds');

  // The model: reads notes.md, then (held back, so the turn is caught at work) searches, then answers.
  let release;
  const held = new Promise((r) => (release = r));
  gpt.script(
    (b, asked) => /beds/i.test(asked) && outputs(b).length === 0,
    () => [reasoning('r1', 'Check the notes first.'), message('Let me look at the notes.'), call('c1', 'read_file', { path: 'notes.md' })],
  );
  gpt.script(
    (b, asked) => /beds/i.test(asked) && outputs(b).length === 1,
    () => held.then(() => [reasoning('r2', 'Now the code.'), call('c2', 'grep', { pattern: 'water', path: 'src' })]),
  );
  gpt.script(
    (b, asked) => /beds/i.test(asked) && outputs(b).length === 2,
    () => [message('The north bed has carrots and the south bed beans (notes.md:2). Watering is in src/beds.js:2.')],
  );
  const before = (await agents(yap)).length;
  const asked = gpt.responses.length;
  await send(main, 'What is in the beds?');

  // Its own agent, on Yap's harness, on the plan's model — no Claude Code.
  await expect.poll(async () => (await agents(yap)).length, { timeout: 20_000 }).toBe(before + 1);
  const agent = (await agents(yap))[0];
  expect(agent).toMatchObject({ engine: 'yap', provider: 'chatgpt', model: 'gpt-6.1-sol' });

  // At work: the bar names ChatGPT, never Claude.
  await expect.poll(async () => gpt.responses.length, { timeout: 20_000 }).toBeGreaterThanOrEqual(asked + 2);
  await expect.poll(async () => (await yap.invoke('bar_status')).chats, { timeout: 20_000 }).toBe(1);
  expect((await yap.invoke('bar_status')).who).toEqual(['ChatGPT']);
  await expect(yap.overlay.getByTestId('bar-agents')).toHaveText('ChatGPT is working');
  await shot(yap.overlay, '01-bar-chatgpt-is-working');
  // The thread's working line: ChatGPT's own character, named.
  const lead = thread(main).getByTestId('chat-lead').first();
  await expect(lead).toHaveAttribute('aria-label', 'ChatGPT is working');
  await expect(lead).toHaveAttribute('data-character', 'gpt');
  await shot(main, '02-harness-at-work');
  release();

  const done = await ended(yap, agent.id);
  expect(done.status).toBe('done');
  await expect(thread(main)).toContainText('The north bed has carrots and the south bed beans');
  await shot(main, '03-harness-answered');

  // What OpenAI was asked: Yap's tools in its namespace, the workspace's own notes, the file's lines back, the
  // step's reasoning and call sent back whole.
  const first = gpt.responses[asked];
  const names = first.tools[0].tools.map((t) => t.name);
  expect(first.tools[0]).toMatchObject({ type: 'namespace', name: 'yap' });
  expect(names).toEqual(['read_file', 'list_dir', 'glob', 'grep', 'update_plan']);
  expect(first.instructions).toContain('Beds are listed in notes.md.');
  expect(first.instructions).toContain("can't change files or run commands yet");
  const second = gpt.responses[asked + 1];
  expect(outputs(second)[0].output).toContain('     2\tNorth bed: carrots');
  expect(second.input.some((i) => i.type === 'reasoning' && i.encrypted_content === 'gAAAA-r1' && !('id' in i))).toBe(true);
  const third = gpt.responses[asked + 2];
  expect(outputs(third)[1].output).toBe('src/beds.js:2:export function water(bed) {');
  expect(gpt.problems).toEqual([]);

  // Its steps: Claude Code's rows; its words between them; its thinking.
  const log = (await yap.invoke('agent_get', { id: agent.id })).log;
  const steps = log.filter((e) => e.step).map((e) => e.step);
  expect(steps).toEqual(expect.arrayContaining(['Thinking', 'Reading notes.md', 'Searching src · water']));
  expect(steps.indexOf('Reading notes.md')).toBeLessThan(steps.indexOf('Searching src · water'));
  expect(log.some((e) => e.said === 'Let me look at the notes.')).toBe(true);
  expect(log.some((e) => e.thought === 'Check the notes first.')).toBe(true);
  expect(log.some((e) => e.step === 'Starting Claude Code')).toBe(false);
  // Its session is Yap's own, in the agent's folder.
  const kept = JSON.parse(fs.readFileSync(path.join(yap.dataDir, 'agents', agent.id, 'session.json'), 'utf8'));
  expect(kept.messages.map((m) => m.role)).toEqual(['user', 'assistant', 'tool', 'assistant', 'tool', 'assistant']);
  expect((await yap.invoke('bar_status')).chats).toBe(0);
  gpt.unscript();

  // The bar's words for every mix (core/working.js).
  expect([workingLine(0, 1, ['ChatGPT']), workingLine(0, 2, ['ChatGPT', 'ChatGPT']), workingLine(0, 2, ['ChatGPT', 'Claude']), workingLine(1, 1, ['ChatGPT']), workingLine(0, 1, []), workingLine(0, 1)]).toEqual([
    'ChatGPT is working',
    'ChatGPT is working in 2 chats',
    'ChatGPT and Claude are working',
    'ChatGPT and 1 agent working',
    'Claude is working',
    'Claude is working',
  ]);
  expect([workerName({ engine: 'yap', provider: 'chatgpt' }), workerName({ engine: '', provider: '' }), workerName(null)]).toEqual(['ChatGPT', 'Claude', 'Claude']);
});

test('the next message carries its session on, and a file outside the workspace is refused', async ({ yap, main, gpt }) => {
  test.setTimeout(90_000);
  gpt.script(
    (b, asked) => /outside/i.test(asked) && outputs(b).length === 0,
    () => [call('c3', 'read_file', { path: '../outside.txt' })],
  );
  gpt.script(
    (b, asked) => /outside/i.test(asked) && outputs(b).length === 1,
    () => [message('That file is outside this chat\'s workspace, so I can\'t read it.')],
  );
  const { id } = await backToChat(yap, main);
  const asked = gpt.responses.length;
  await send(main, 'Read the outside file too.');
  await expect(thread(main)).toContainText("That file is outside this chat's workspace", { timeout: 30_000 });
  const agent = await ended(yap, id);
  expect(agent.id).toBe(id);
  // The same agent, its earlier turn sent again: the first question, the answer, the first step's reasoning.
  const next = gpt.responses[asked];
  expect(next.input.some((i) => i.role === 'user' && /What is in the beds\?/.test(typeof i.content === 'string' ? i.content : i.content.map((p) => p.text).join(' ')))).toBe(true);
  expect(next.input.some((i) => i.type === 'reasoning' && i.encrypted_content === 'gAAAA-r1')).toBe(true);
  expect(lastAsked(next)).toBe('Read the outside file too.');
  // Refused, in Yap's words; the file's text never sent.
  const back = outputs(gpt.responses[asked + 1]).at(-1).output;
  expect(back).toBe("That file isn't in this chat's workspace.");
  expect(JSON.stringify(gpt.responses.slice(asked))).not.toContain('not for the model');
  gpt.unscript();
});

test('Stop ends a model call at once', async ({ yap, main, gpt }) => {
  test.setTimeout(90_000);
  gpt.script(
    (b, asked) => /forever/i.test(asked),
    () => new Promise(() => {}),
  );
  const { id } = await backToChat(yap, main);
  await send(main, 'Think about it forever.');
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === id)?.status, { timeout: 20_000 }).toBe('running');
  await main.getByTestId('chat-stop-work').click();
  const agent = await ended(yap, id, 15_000);
  expect(agent.status).toBe('stopped');
  gpt.unscript();
});

test('the preview off: a Code chat on ChatGPT is Chat\'s model\'s, as before', async ({ yap, main, gpt }) => {
  test.setTimeout(90_000);
  await setConfig(yap, main, { agentsHarness: false });
  await backToChat(yap, main);
  const before = (await agents(yap)).length;
  const asked = gpt.responses.length;
  await send(main, 'Say hello');
  await expect(thread(main)).toContainText('Hello from your ChatGPT plan.', { timeout: 30_000 });
  // Chat's own model answered (Chat's own tools, not the harness's), and no session started.
  expect(gpt.responses[asked].tools?.[0]?.tools?.some((t) => t.name === 'read_file')).toBeFalsy();
  expect((await agents(yap)).length).toBe(before);
});
