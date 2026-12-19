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
// - Phase 2, edits: a patch across three files (each a step with its diff,
//   "Edited 3 files", View changes, each file's line endings kept); Rewind
//   puts them back and cuts the session; Manual mode asks on a card (no
//   leaves the file, yes writes it); Plan mode has no edit tools.
// - Phase 3, commands (real PowerShell in the test workspace): a look and a
//   change run in Auto, their output on their rows, a file a command made
//   listed "By a command", the exit code back; a risky one (git push) asks
//   even in Auto; a background session stopped with kill_command; Plan mode
//   refuses a command that changes things; Stop ends a running command.
// - Phase 4, Yap's own tools (as a Claude Code chat's own session has them):
//   offered beside the harness's; a chapter and the next-step box in the
//   thread; the other Code chats listed — another chat's words, so a command
//   after them asks even in Auto.
// - Phase 4b, helpers: two spawn_helper calls in one step, each its own loop
//   with a fresh context and read-only tools, their steps under their calls
//   (the crew), their reports the calls' results; a helper's command that
//   would change something refused.
// - Phase 4c: /compact summarises the session with its own model (as text,
//   never its encrypted reasoning) and the next message goes on from the
//   summary; at the ChatGPT plan's usage limit it tries again every 30
//   minutes — a try still over the limit leaves nothing in the chat (a tiny
//   check call first), one after the limit lifts carries on.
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
const NOTES0 = '# Beds\nNorth bed: carrots\nSouth bed: beans\n';
const PLAN0 = 'Week 1: dig\r\nWeek 2: sow\r\n';
const read = (rel) => fs.readFileSync(path.join(GARDEN, rel), 'utf8');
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
      fs.writeFileSync(path.join(GARDEN, 'notes.md'), NOTES0);
      fs.writeFileSync(path.join(GARDEN, 'src', 'beds.js'), 'export const beds = 3;\nexport function water(bed) {\n  return bed.dry;\n}\n');
      fs.writeFileSync(path.join(GARDEN, 'AGENTS.md'), 'Beds are listed in notes.md.\n');
      fs.writeFileSync(path.join(GARDEN, 'plan.txt'), PLAN0);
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
/** A helper's own request (its instructions say so). */
const isHelper = (body) => /^You're a helper/.test(body.instructions || '');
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
  // (Auto mode: the reads, and the edit tools GPT models are trained on.)
  expect(names.slice(0, 11)).toEqual(['read_file', 'list_dir', 'glob', 'grep', 'update_plan', 'apply_patch', 'write_file', 'exec_command', 'read_output', 'write_stdin', 'kill_command']);
  // …and Yap's own (phase 4), as a Claude Code chat's own session has them: its reads, visuals, the other chats, the cards.
  expect(names.slice(11)).toEqual(expect.arrayContaining(['list_meetings', 'search_notes', 'show_visual', 'list_chats', 'read_chat', 'ask_user', 'suggest_next_step', 'mark_chapter']));
  expect(names).not.toContain('approve');
  expect(first.instructions).toContain('Beds are listed in notes.md.');
  expect(first.instructions).toContain('Run commands with exec_command');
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

test('a patch changes the workspace\'s files: a step and a diff each, "Edited 3 files", View changes, each file\'s line endings kept', async ({ yap, main, gpt, shot }) => {
  test.setTimeout(120_000);
  const { id } = await backToChat(yap, main);
  const patch = [
    '*** Begin Patch',
    '*** Update File: notes.md',
    ' # Beds',
    '-North bed: carrots',
    '+North bed: carrots and leeks',
    ' South bed: beans',
    '*** Update File: plan.txt',
    '-Week 2: sow',
    '+Week 2: sow the leeks',
    '*** Add File: src/water.js',
    '+export const days = 2;',
    '*** End Patch',
  ].join('\n');
  gpt.script(
    (b, asked) => /leeks/i.test(asked) && outputs(b).length === 0,
    () => [message('Adding the leeks.'), call('p1', 'apply_patch', { input: patch })],
  );
  gpt.script(
    (b, asked) => /leeks/i.test(asked) && outputs(b).length === 1,
    () => [message('Done: leeks in the north bed, sown in week 2, watered every 2 days.')],
  );
  const asked = gpt.responses.length;
  await send(main, 'Plant leeks in the north bed.');
  await expect(thread(main)).toContainText('Done: leeks in the north bed', { timeout: 30_000 });
  await ended(yap, id);
  // On disk, each file in its own shape (plan.txt's CRLF kept; a new file LF).
  expect(read('notes.md')).toBe('# Beds\nNorth bed: carrots and leeks\nSouth bed: beans\n');
  expect(read('plan.txt')).toBe('Week 1: dig\r\nWeek 2: sow the leeks\r\n');
  expect(read('src/water.js')).toBe('export const days = 2;\n');
  expect(outputs(gpt.responses[asked + 1])[0].output).toBe('Done: updated notes.md, updated plan.txt, created src/water.js.');
  // Each file a step of its own, with its diff.
  const log = (await yap.invoke('agent_get', { id })).log;
  expect(log.filter((e) => e.file).map((e) => e.step)).toEqual(['Editing notes.md', 'Editing plan.txt', 'Writing src/water.js']);
  expect(log.filter((e) => e.diff).map((e) => [e.diff.file, e.diff.kind, e.diff.added, e.diff.removed])).toEqual([
    ['notes.md', 'edit', 1, 1],
    ['plan.txt', 'edit', 1, 1],
    ['src/water.js', 'new', 1, 0],
  ]);
  // The thread: "Edited 3 files", and View changes beside the chat.
  const changes = thread(main).getByTestId('chat-turn-changes').last();
  await expect(changes.locator('.chead')).toHaveText('Edited 3 files');
  await shot(main, '04-harness-edited-3-files');
  await changes.getByTestId('chat-turn-changes-view').click();
  const tab = main.getByTestId('chat-changes');
  await expect(tab.getByTestId('chat-changes-file')).toHaveCount(3);
  await expect(tab.getByTestId('chat-changes-diff').first()).toContainText('North bed: carrots and leeks');
  await shot(main, '05-harness-view-changes');
  gpt.unscript();
});

test('Rewind to before the message puts the files back and cuts the session there', async ({ yap, main, gpt, shot }) => {
  test.setTimeout(90_000);
  const agent = await backToChat(yap, main);
  const turn = agent.turnList.find((t) => t.request?.includes('Plant leeks'));
  // Its changes beside the chat (View changes): they go with the turn (chatDoc `dropTurns`) — the maintainer saw the
  // diff stay up after a Rewind.
  await thread(main).getByTestId('chat-turn-changes').last().getByTestId('chat-turn-changes-view').click();
  await expect(main.getByTestId('chat-changes')).toBeVisible();
  // The message's Rewind, asked first, offering to put back the 3 files ChatGPT changed.
  const bubble = thread(main).locator('.cbubble.user', { hasText: 'Plant leeks' });
  await bubble.hover();
  await bubble.locator('xpath=following-sibling::*[1][@data-testid="chat-message-actions"]').getByTestId('chat-rewind').click();
  const ask = main.getByRole('alertdialog', { name: 'Rewind to before this message?' });
  await expect(ask).toContainText("ChatGPT won't see them again");
  await expect(ask.getByTestId('chat-rewind-files')).toHaveText('Also put back the 3 files ChatGPT changed since, as they were');
  await expect(ask.getByTestId('chat-rewind-files').getByRole('checkbox')).toBeChecked();
  await shot(main, '06-harness-rewind-asked');
  await ask.getByRole('button', { name: 'Rewind', exact: true }).click();
  await expect(ask).toHaveCount(0);
  // The thread is back to before it, its words in the box; the files as they were; the session cut there.
  await expect(thread(main)).not.toContainText('Done: leeks in the north bed');
  await expect(box(main)).toHaveValue('Plant leeks in the north bed.');
  await expect(main.getByTestId('chat-changes')).toHaveCount(0);
  expect(read('notes.md')).toBe(NOTES0);
  expect(read('plan.txt')).toBe(PLAN0);
  expect(fs.existsSync(path.join(GARDEN, 'src', 'water.js'))).toBe(false);
  const rewound = (await agents(yap)).find((a) => a.id === agent.id);
  expect(rewound.turnList.find((t) => t.n === turn.n).rewound).toBe(true);
  const kept = JSON.parse(fs.readFileSync(path.join(yap.dataDir, 'agents', agent.id, 'session.json'), 'utf8'));
  expect(JSON.stringify(kept.messages)).not.toContain('Plant leeks');
  expect(kept.turns.map((t) => t.n)).not.toContain(turn.n);
  // The next message goes on from before it: the earlier turns, never the rewound one.
  gpt.script(
    (b, asked) => /which bed/i.test(asked),
    () => [message('The south bed has the beans.')],
  );
  const asked = gpt.responses.length;
  await box(main).fill('');
  await send(main, 'Which bed has the beans?');
  await expect(thread(main)).toContainText('The south bed has the beans.', { timeout: 30_000 });
  const sent = JSON.stringify(gpt.responses[asked].input);
  expect(sent).toContain('What is in the beds?');
  expect(sent).not.toContain('Plant leeks');
  await ended(yap, agent.id);
  gpt.unscript();
});

test('Manual mode asks on a card before an edit: no leaves the file as it is, yes writes it', async ({ yap, main, gpt, shot }) => {
  test.setTimeout(120_000);
  const { id, conversation } = await backToChat(yap, main);
  await yap.invoke('agent_mode_set', { conversation, mode: 'manual' });
  const patch = '*** Begin Patch\n*** Update File: notes.md\n-North bed: carrots\n+North bed: carrots and onions\n*** End Patch';
  gpt.script(
    (b, asked) => /onions/i.test(asked) && outputs(b).length < 2,
    () => [call(`m${Date.now()}`, 'apply_patch', { input: patch })],
  );
  gpt.script(
    (b, asked) => /onions/i.test(asked) && outputs(b).length === 2,
    () => [message('Onions are in the north bed now.')],
  );
  const asked = gpt.responses.length;
  await send(main, 'Add onions to the north bed.');
  const card = async () => {
    let found = null;
    await expect.poll(async () => (found = (await yap.invoke('claude_approve_pending')).find((p) => p.run === id)) ?? null, { timeout: 30_000 }).not.toBeNull();
    return found;
  };
  // The card says what it would change; the turn waits for the person.
  const first = await card();
  expect(first.summary).toBe('Edit file: notes.md');
  expect(first.detail).toContain('+North bed: carrots and onions');
  expect((await agents(yap)).find((a) => a.id === id).status).toBe('asking');
  await shot(main, '07-harness-manual-asks');
  // No: the model hears it, the file stays as it is.
  await yap.invoke('claude_approve_answer', { id: first.id, allow: false });
  const second = await card();
  expect(read('notes.md')).toBe(NOTES0);
  expect(outputs(gpt.responses[asked + 1])[0].output).toContain('The user said no');
  // Yes: written.
  await yap.invoke('claude_approve_answer', { id: second.id, allow: true });
  await expect(thread(main)).toContainText('Onions are in the north bed now.', { timeout: 30_000 });
  await ended(yap, id);
  expect(read('notes.md')).toBe('# Beds\nNorth bed: carrots and onions\nSouth bed: beans\n');
  await yap.invoke('agent_mode_set', { conversation, mode: 'auto' });
  gpt.unscript();
});

test('commands run in the workspace: a look and a change in Auto, their output on their rows, a file a command made listed, the exit code back', async ({ yap, main, gpt, shot }) => {
  test.setTimeout(120_000);
  const { id } = await backToChat(yap, main);
  gpt.script(
    (b, asked) => /commands/i.test(asked) && outputs(b).length === 0,
    () => [message('Checking the notes first.'), call('x1', 'exec_command', { cmd: 'Get-Content notes.md', description: 'Read the notes' })],
  );
  gpt.script(
    (b, asked) => /commands/i.test(asked) && outputs(b).length === 1,
    () => [call('x2', 'exec_command', { cmd: "Set-Content -Path made.txt -Value 'seeds'; exit 3", description: 'Make a seeds file' })],
  );
  gpt.script(
    (b, asked) => /commands/i.test(asked) && outputs(b).length === 2,
    () => [message('Ran both commands: the second one exited with 3.')],
  );
  const asked = gpt.responses.length;
  await send(main, 'Run a couple of commands for the beds.');
  await expect(thread(main)).toContainText('Ran both commands', { timeout: 60_000 });
  const agent = await ended(yap, id);
  // What the model heard: the exit code, the shell, the output.
  const looked = outputs(gpt.responses[asked + 1])[0].output;
  expect(looked).toMatch(/^Exit code: 0 · [\d.]+ s · (PowerShell 7|Windows PowerShell)\nOutput:\n/);
  expect(looked).toContain('North bed: carrots');
  expect(outputs(gpt.responses[asked + 2])[1].output).toMatch(/^Exit code: 3 /);
  expect(read('made.txt').trim()).toBe('seeds');
  // Their rows: Claude Code's command rows, their lines from their descriptions ("Reading the notes"), their output on them.
  const log = (await yap.invoke('agent_get', { id })).log;
  expect(log.filter((e) => e.command).map((e) => [e.step, e.command])).toEqual([
    ['Reading the notes', 'Get-Content notes.md'],
    ['Making a seeds file', "Set-Content -Path made.txt -Value 'seeds'; exit 3"],
  ]);
  expect(log.find((e) => e.output && e.call === 'x1').output.text).toContain('North bed');
  // (It said nothing: its row says how it ended, failed.)
  expect(log.find((e) => e.output && e.call === 'x2').output).toMatchObject({ text: 'Exit code 3', failed: true });
  // The file it made: in the turn's files, "By a command", new.
  const turn = agent.turnList.at(-1);
  expect(turn.byCommand).toEqual([{ file: 'made.txt', new: true }]);
  await expect(thread(main).getByTestId('chat-turn-changes').last().locator('.chead')).toHaveText('Edited 1 file');
  await shot(main, '08-harness-commands');
  fs.rmSync(path.join(GARDEN, 'made.txt'));
  gpt.unscript();
});

test('a risky command asks even in Auto, and a no goes back to the model', async ({ yap, main, gpt }) => {
  test.setTimeout(90_000);
  const { id } = await backToChat(yap, main);
  gpt.script(
    (b, asked) => /push/i.test(asked) && outputs(b).length === 0,
    () => [call('r1', 'exec_command', { cmd: 'git push', description: 'Push the changes' })],
  );
  gpt.script(
    (b, asked) => /push/i.test(asked) && outputs(b).length === 1,
    () => [message('You said no to pushing, so nothing went to the remote.')],
  );
  const asked = gpt.responses.length;
  await send(main, 'Push the changes.');
  let card = null;
  await expect.poll(async () => (card = (await yap.invoke('claude_approve_pending')).find((p) => p.run === id)) ?? null, { timeout: 30_000 }).not.toBeNull();
  expect(card.summary).toBe('Run a command: git push');
  await yap.invoke('claude_approve_answer', { id: card.id, allow: false });
  await expect(thread(main)).toContainText('You said no to pushing', { timeout: 30_000 });
  await ended(yap, id);
  expect(outputs(gpt.responses[asked + 1])[0].output).toContain('The user said no');
  gpt.unscript();
});

test('a long command goes on in the background as a session, and kill_command stops it', async ({ yap, main, gpt }) => {
  test.setTimeout(90_000);
  const { id } = await backToChat(yap, main);
  const sessionIn = (b) => Number(/as session (\d+)/.exec(outputs(b)[0].output)?.[1]);
  gpt.script(
    (b, asked) => /watcher/i.test(asked) && outputs(b).length === 0,
    () => [call('w1', 'exec_command', { cmd: 'Write-Output watching; Start-Sleep -Seconds 60', description: 'Start a watcher', background: true })],
  );
  gpt.script(
    (b, asked) => /watcher/i.test(asked) && outputs(b).length === 1,
    (b) => [call('w2', 'kill_command', { session_id: sessionIn(b) })],
  );
  gpt.script(
    (b, asked) => /watcher/i.test(asked) && outputs(b).length === 2,
    () => [message('Started the watcher, then stopped it.')],
  );
  const asked = gpt.responses.length;
  await send(main, 'Start a watcher, then stop it.');
  await expect(thread(main)).toContainText('Started the watcher, then stopped it.', { timeout: 60_000 });
  await ended(yap, id);
  const started = outputs(gpt.responses[asked + 1])[0].output;
  expect(started).toMatch(/^Still running after \d+ s, as session \d+ in the background/);
  expect(outputs(gpt.responses[asked + 2])[1].output).toMatch(/^Session \d+ was stopped after/);
  gpt.unscript();
});

test('Stop ends a running command at once', async ({ yap, main, gpt }) => {
  test.setTimeout(90_000);
  const { id } = await backToChat(yap, main);
  gpt.script(
    (b, asked) => /sleep/i.test(asked) && outputs(b).length === 0,
    () => [call('s1', 'exec_command', { cmd: 'Start-Sleep -Seconds 120', description: 'Wait a long while' })],
  );
  await send(main, 'Sleep for a while.');
  await expect.poll(async () => (await yap.invoke('agent_get', { id })).log.some((e) => e.call === 's1' && e.command), { timeout: 30_000 }).toBe(true);
  const began = Date.now();
  await main.getByTestId('chat-stop-work').click();
  const agent = await ended(yap, id, 20_000);
  expect(agent.status).toBe('stopped');
  expect(Date.now() - began).toBeLessThan(15_000);
  gpt.unscript();
});

test('Yap\'s own tools: a chapter and the next-step box in the thread; after another chat\'s words a command asks, even in Auto', async ({ yap, main, gpt, shot }) => {
  test.setTimeout(120_000);
  const { id, conversation } = await backToChat(yap, main);
  const BOX = { recap: 'The seed list is in seeds.txt.', question: 'Order the seeds now?', buttons: [{ label: 'Yes, order them' }, { label: 'Not now' }] };
  gpt.script(
    (b, asked) => /seed list/i.test(asked) && outputs(b).length === 0,
    () => [call('y1', 'mark_chapter', { title: 'Seed list', summary: 'A list of seeds for the beds.' })],
  );
  gpt.script(
    (b, asked) => /seed list/i.test(asked) && outputs(b).length === 1,
    () => [call('y2', 'list_chats', {})],
  );
  gpt.script(
    (b, asked) => /seed list/i.test(asked) && outputs(b).length === 2,
    () => [call('y3', 'exec_command', { cmd: "Set-Content -Path seeds.txt -Value 'leeks'", description: 'Write the seed list' })],
  );
  gpt.script(
    (b, asked) => /seed list/i.test(asked) && outputs(b).length === 3,
    () => [call('y4', 'suggest_next_step', BOX)],
  );
  gpt.script(
    (b, asked) => /seed list/i.test(asked) && outputs(b).length === 4,
    () => [message('The seed list is written.')],
  );
  const asked = gpt.responses.length;
  await send(main, 'Make a seed list.');
  // The other chats' words came in: the command that would run at once in Auto asks first.
  let card = null;
  await expect.poll(async () => (card = (await yap.invoke('claude_approve_pending')).find((p) => p.run === id)) ?? null, { timeout: 30_000 }).not.toBeNull();
  expect(card.summary).toBe("Run a command: Set-Content -Path seeds.txt -Value 'leeks'");
  expect(outputs(gpt.responses[asked + 2])[1].output).toBeTruthy();
  await yap.invoke('claude_approve_answer', { id: card.id, allow: true });
  await expect(thread(main)).toContainText('The seed list is written.', { timeout: 30_000 });
  await ended(yap, id);
  expect(read('seeds.txt').trim()).toBe('leeks');
  // The chapter's divider and the box under its answer, as a Claude Code chat's.
  await expect(thread(main).getByTestId('chat-chapter').last()).toHaveText('Seed list');
  const box = thread(main).getByTestId('chat-next-step').last();
  await expect(box).toContainText(BOX.recap);
  await expect(box.getByTestId('chat-next-step-button')).toHaveText(['Yes, order them', 'Not now']);
  await shot(main, '09-harness-yap-tools');
  // Kept with its answer.
  const saved = (await yap.invoke('chat_get', { id: conversation })).messages.filter((m) => m.role === 'assistant' && m.text === 'The seed list is written.');
  expect(saved.at(-1).nextStep).toEqual(BOX);
  expect(saved.at(-1).chapter).toEqual({ title: 'Seed list', summary: 'A list of seeds for the beds.' });
  fs.rmSync(path.join(GARDEN, 'seeds.txt'));
  gpt.unscript();
});

test('helpers: two in one step, each its own loop with read-only tools, its steps under its call, its report the result', async ({ yap, main, gpt, shot }) => {
  test.setTimeout(120_000);
  const { id } = await backToChat(yap, main);
  // The turn's own model: two helpers at once, then its answer from their reports.
  gpt.script(
    (b, asked) => !isHelper(b) && /helpers/i.test(asked) && outputs(b).length === 0,
    () => [
      call('h1', 'spawn_helper', { description: 'Find the watering code', brief: 'Find where watering is defined in src.' }),
      call('h2', 'spawn_helper', { description: 'Read the bed notes', brief: 'Say what notes.md lists.' }),
    ],
  );
  gpt.script(
    (b, asked) => !isHelper(b) && /helpers/i.test(asked) && outputs(b).length === 2,
    () => [message('Both helpers are back: watering is in src/beds.js:2, and notes.md lists the beds.')],
  );
  // Helper one: a search, then its report.
  gpt.script(
    (b, asked) => isHelper(b) && /watering is defined/.test(asked) && outputs(b).length === 0,
    () => [call('g1', 'grep', { pattern: 'water', path: 'src' })],
  );
  gpt.script(
    (b, asked) => isHelper(b) && /watering is defined/.test(asked) && outputs(b).length === 1,
    () => [message('Watering is defined in src/beds.js:2.')],
  );
  // Helper two: a command that would change something (refused), a read, then its report.
  gpt.script(
    (b, asked) => isHelper(b) && /notes\.md lists/.test(asked) && outputs(b).length === 0,
    () => [call('c1', 'exec_command', { cmd: "Set-Content -Path x.txt -Value 'y'" })],
  );
  gpt.script(
    (b, asked) => isHelper(b) && /notes\.md lists/.test(asked) && outputs(b).length === 1,
    () => [call('r1', 'read_file', { path: 'notes.md' })],
  );
  gpt.script(
    (b, asked) => isHelper(b) && /notes\.md lists/.test(asked) && outputs(b).length === 2,
    () => [message('notes.md lists the north and south beds.')],
  );
  const asked = gpt.responses.length;
  await send(main, 'Use helpers to look into the beds.');
  await expect(thread(main)).toContainText('Both helpers are back', { timeout: 60_000 });
  await ended(yap, id);
  const mine = gpt.responses.slice(asked);
  // Each helper its own loop: a fresh context (its brief only), the read-only tools.
  const helperFirst = mine.filter((b) => isHelper(b) && outputs(b).length === 0);
  expect(helperFirst.map(lastAsked).sort()).toEqual(['Find where watering is defined in src.', 'Say what notes.md lists.']);
  for (const b of helperFirst) {
    expect(b.input.filter((i) => i.role === 'user')).toHaveLength(1);
    expect(b.tools[0].tools.map((t) => t.name)).toEqual(['read_file', 'list_dir', 'glob', 'grep', 'exec_command']);
  }
  // The refused command: said to the helper, nothing made.
  const refusedBody = mine.find((b) => isHelper(b) && /notes\.md lists/.test(lastAsked(b)) && outputs(b).length === 1);
  expect(outputs(refusedBody)[0].output).toContain('A helper runs only commands that look');
  expect(fs.existsSync(path.join(GARDEN, 'x.txt'))).toBe(false);
  // Their reports, the calls' results for the turn's model.
  const final = mine.find((b) => !isHelper(b) && outputs(b).length === 2);
  expect(outputs(final).map((o) => o.output)).toEqual(["The helper's report:\nWatering is defined in src/beds.js:2.", "The helper's report:\nnotes.md lists the north and south beds."]);
  // The crew: each call's step, its steps under it, its end with its report.
  const log = (await yap.invoke('agent_get', { id })).log;
  expect(log.filter((e) => e.step?.startsWith('Handing part of it to a helper')).map((e) => [e.step, e.call])).toEqual([
    ['Handing part of it to a helper · Find the watering code', 'h1'],
    ['Handing part of it to a helper · Read the bed notes', 'h2'],
  ]);
  expect(log.filter((e) => e.under === 'h1').map((e) => e.step)).toEqual(['Searching src · water']);
  expect(log.filter((e) => e.under === 'h2' && e.step).map((e) => e.step)).toEqual(expect.arrayContaining(['Reading notes.md']));
  // (They work at once: either may be back first.)
  expect(log.filter((e) => e.helper).map((e) => [e.call, e.helper, e.report]).sort()).toEqual([
    ['h1', 'back', 'Watering is defined in src/beds.js:2.'],
    ['h2', 'back', 'notes.md lists the north and south beds.'],
  ]);
  // The thread's row for them, as a Claude Code chat's.
  await expect(thread(main).getByTestId('chat-agent-work').last()).toHaveText('Handed parts of it to 2 helpers');
  await shot(main, '10-harness-helpers');
  gpt.unscript();
});

test('/compact: the session summarised by its own model, and the next message goes on from the summary', async ({ yap, main, gpt }) => {
  test.setTimeout(90_000);
  const agent = await backToChat(yap, main);
  const SUMMARY = 'The user is planning garden beds in notes.md: carrots north, beans south; a seed list was written.';
  let summaryAsk = null;
  gpt.script(
    (b, asked) => /Write a handoff summary/.test(asked),
    (b) => {
      summaryAsk = b;
      return [message(SUMMARY)];
    },
  );
  gpt.script(
    (b, asked) => /after the summary/i.test(asked) && outputs(b).length === 0,
    () => [message('Carrying on from the summary.')],
  );
  const done = await yap.invoke('code_chat_compact', { conversation: agent.conversation, instructions: 'keep the bed names' });
  expect(done.handled).toBe(true);
  expect(done.after).toBeLessThan(done.before);
  // Asked as text (each side's words, each call), never its encrypted reasoning; the person's words for it with it.
  const asked = lastAsked(summaryAsk);
  expect(asked).toContain('User: What is in the beds?');
  expect(asked).toContain('You called apply_patch(');
  expect(asked).toContain('The user asked the summary to: keep the bed names');
  expect(JSON.stringify(summaryAsk)).not.toContain('gAAAA-r1');
  expect(summaryAsk.tools).toBeUndefined();
  // Its session starts again from the summary.
  const kept = JSON.parse(fs.readFileSync(path.join(yap.dataDir, 'agents', agent.id, 'session.json'), 'utf8'));
  expect(kept.messages).toHaveLength(2);
  expect(kept.messages[0].content).toContain(SUMMARY);
  // The next message: the summary, then it — none of the conversation before.
  const before = gpt.responses.length;
  await backToChat(yap, main);
  await send(main, 'Go on after the summary.');
  await expect(thread(main)).toContainText('Carrying on from the summary.', { timeout: 30_000 });
  await ended(yap, agent.id);
  const next = JSON.stringify(gpt.responses[before].input);
  expect(next).toContain(SUMMARY);
  expect(next).not.toContain('What is in the beds?');
  gpt.unscript();
});

test('at the plan\'s usage limit it tries again every 30 minutes: a try still over the limit leaves nothing, one after it carries on', async ({ yap, main, gpt, shot }) => {
  test.setTimeout(120_000);
  const agent = await backToChat(yap, main);
  const { conversation } = agent;
  gpt.setLimited(true);
  await send(main, 'Plant tulips.');
  await expect.poll(async () => (await agents(yap)).find((a) => a.id === agent.id)?.status, { timeout: 30_000 }).toBe('failed');
  // Stopped at the limit: the problem said, a try set for half an hour on.
  let a = (await agents(yap)).find((x) => x.id === agent.id);
  expect(a.problem).toMatchObject({ kind: 'rateLimited' });
  const now = Math.floor(Date.now() / 1000);
  expect(a.carryOnAt).toBeGreaterThan(now + 29 * 60);
  expect(a.carryOnAt).toBeLessThan(now + 32 * 60);
  const line = main.getByTestId('chat-carry-on');
  await expect(line).toContainText("Tries again by itself");
  await expect(line).toContainText("in case your ChatGPT plan's limit has reset");
  await shot(main, '11-harness-limit-tries-again');
  // (Its answer says the limit first: the chat as it stands once that's in.)
  await expect(thread(main)).toContainText('usage limit', { timeout: 30_000 });
  // A try while it's still over the limit: a tiny check call, nothing in the chat, the next try later.
  const messagesBefore = (await yap.invoke('chat_get', { id: conversation })).messages.length;
  expect(await yap.invoke('e2e_code_carry_on', { conversation })).toEqual([]);
  a = (await agents(yap)).find((x) => x.id === agent.id);
  expect(a.carryOns).toBe(1);
  expect(a.carryOnAt).toBeGreaterThan(Math.floor(Date.now() / 1000) + 29 * 60);
  expect((await yap.invoke('chat_get', { id: conversation })).messages).toHaveLength(messagesBefore);
  // The limit lifted: the check goes through, Yap tells it to carry on, it does.
  gpt.setLimited(false);
  gpt.script(
    (b, asked) => /usage limit has reset/.test(asked) && outputs(b).length === 0,
    () => [message('Carrying on: the tulips are planted.')],
  );
  expect(await yap.invoke('e2e_code_carry_on', { conversation })).toEqual([conversation]);
  await expect(thread(main).getByTestId('chat-carried-on').last()).toContainText('Yap told ChatGPT to carry on');
  await expect(thread(main)).toContainText('Carrying on: the tulips are planted.', { timeout: 30_000 });
  await ended(yap, agent.id);
  a = (await agents(yap)).find((x) => x.id === agent.id);
  expect(a.carryOnAt ?? null).toBeNull();
  expect(a.carryOns ?? 0).toBe(0);
  // Carried on: nothing waits any more, and the line above the box goes.
  await expect(main.getByTestId('chat-carry-on')).toHaveCount(0);
  const told = (await yap.invoke('chat_get', { id: conversation })).messages.filter((m) => m.kind === 'carryOn').at(-1);
  expect(told.text).toMatch(/^Your ChatGPT plan's usage limit has reset/);
  await shot(main, '12-harness-carried-on');
  gpt.unscript();
});

// (A plan waiting keeps the chat's next turn a plan until its go-ahead, as a Claude Code chat's: so Plan mode comes
// after the cases that need Auto; the model call below is stopped in any Mode.)
test('Plan mode has no edit tools: it finishes with a plan waiting for the go-ahead', async ({ yap, main, gpt }) => {
  test.setTimeout(90_000);
  const { id, conversation } = await backToChat(yap, main);
  await yap.invoke('agent_mode_set', { conversation, mode: 'plan' });
  gpt.script(
    (b, asked) => /fence/i.test(asked) && outputs(b).length === 0,
    () => [call('f1', 'exec_command', { cmd: "Set-Content -Path fence.txt -Value 'gate'", description: 'Make a fence file' })],
  );
  gpt.script(
    (b, asked) => /fence/i.test(asked) && outputs(b).length === 1,
    () => [message('Plan: 1. Add a fence line to notes.md. 2. Mark the gate.')],
  );
  const asked = gpt.responses.length;
  await send(main, 'Plan a fence round the beds.');
  await expect(thread(main)).toContainText('Plan: 1. Add a fence line', { timeout: 30_000 });
  const agent = await ended(yap, id);
  expect(agent.plan).toBe(true);
  const body = gpt.responses[asked];
  // (No edit tools: the reads, the commands — looks only — and Yap's own.)
  const planTools = body.tools[0].tools.map((t) => t.name);
  expect(planTools.slice(0, 9)).toEqual(['read_file', 'list_dir', 'glob', 'grep', 'update_plan', 'exec_command', 'read_output', 'write_stdin', 'kill_command']);
  expect(planTools).not.toContain('apply_patch');
  expect(planTools).not.toContain('write_file');
  expect(body.instructions).toContain('This is Plan mode');
  // A command that would change something: refused in Plan mode, nothing made.
  expect(outputs(gpt.responses[asked + 1])[0].output).toContain('This is Plan mode: only commands that look run');
  expect(fs.existsSync(path.join(GARDEN, 'fence.txt'))).toBe(false);
  await yap.invoke('agent_mode_set', { conversation, mode: 'auto' });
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
