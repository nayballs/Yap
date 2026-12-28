// **Claude and ChatGPT side by side** (25 Dec 2026, the threads plan's phase 1,
// desktop/src-tauri/src/agents/linked.rs `Engine`): the maintainer wants "the
// ability for claude-codes to message back and forth or Claude → ChatGPT inside
// these threads". A Claude Code chat starts a side chat with `engine: chatgpt`:
//
// - the side chat keeps that engine whatever Chat's model chip says (Chat is on
//   the Claude plan here): its turns go to Yap's own harness on the ChatGPT
//   plan, while its starter's go to Claude Code;
// - ChatGPT's answer comes back to the Claude chat as its next turn, as any
//   side chat's report does;
// - in the side chat, the model chip shows its own model ("this chat's own"),
//   and "Use Chat's model instead" gives it back to Chat's.
//
// Yap's stand-ins play both: `yap.exe fake-claude` for Claude Code (one script,
// each turn's part picked by what it was sent) and support/fake-chatgpt.js for
// the ChatGPT plan. No one's real accounts or files.
import fs from 'node:fs';
import path from 'node:path';
import { test as base, expect, openView, openSettings, closeSettings, setConfig, jsonLines } from './support/fixtures.js';
import { fakeClaude, planConfig, PLAN_CHAT } from './support/claude-plan.js';
import { startFakeChatGpt } from './support/fake-chatgpt.js';
import { RUNS } from './support/yap.js';
import { newCodeChat } from './support/code-chats.js';

const HERE = path.join(RUNS, 'code-chats-engines-spec');
const SCRIPTS = path.join(HERE, 'scripts');
const GARDEN = path.join(HERE, 'folders', 'garden-planner');
const TOOLS = path.join(HERE, 'tools.jsonl');

const init = () => ({
  type: 'system',
  subtype: 'init',
  cwd: '{{cwd}}',
  session_id: '{{session_id}}',
  tools: ['Bash', 'Edit', 'Read', 'Write'],
  mcp_servers: [{ name: 'yap', status: 'connected' }],
  model: 'claude-haiku-5-5',
  permissionMode: 'auto',
  apiKeySource: 'none',
  claude_code_version: '2.1.296',
  capabilities: ['interrupt_receipt_v1'],
});
const said = (id, content, stop = 'tool_use') => ({
  type: 'assistant',
  message: { id, type: 'message', role: 'assistant', model: 'claude-haiku-5-5', content, stop_reason: stop },
  parent_tool_use_id: null,
  session_id: '{{session_id}}',
});
const result = (text) => ({
  type: 'result',
  subtype: 'success',
  is_error: false,
  duration_ms: 900,
  num_turns: 2,
  result: text,
  session_id: '{{session_id}}',
  total_cost_usd: 0.01,
  usage: { input_tokens: 4000, output_tokens: 120, cache_creation_input_tokens: 0, cache_read_input_tokens: 0 },
  permission_denials: [],
  terminal_reason: 'completed',
});
const call = (n, tool, args) => [
  said(`a${n}`, [{ type: 'tool_use', id: `toolu_${n}`, name: `mcp__yap__${tool}`, input: args }]),
  { _mcp: { tool, arguments: args, result_for: `toolu_${n}`, dump: TOOLS } },
];
const ends = (id, text) => [said(id, [{ type: 'text', text }], 'end_turn'), result(text)];

const REVIEW = { title: 'Review the beds', brief: 'Review notes.md and say which beds need water.', propose: false, engine: 'chatgpt' };
const ASKED = 'I asked ChatGPT to review the beds.';
const GPT_SAYS = 'ChatGPT here: only the north bed needs water.';
const CARRIED_ON = 'ChatGPT reviewed it: water the north bed.';

/** Claude's part in every turn, by what it was sent. */
const lines = () => [
  { _wait_user: true },
  init(),
  { _if_text: 'Ask ChatGPT' },
  ...call(1, 'start_chat', REVIEW),
  ...ends('s1', ASKED),
  // ChatGPT's report, as the Claude chat's next turn.
  { _if_text: 'kind="report"' },
  ...ends('r1', CARRIED_ON),
  { _if_text: '' },
  { _wait_user: true },
];

function writeScript(name, l) {
  fs.mkdirSync(SCRIPTS, { recursive: true });
  const file = path.join(SCRIPTS, `${name}.jsonl`);
  fs.writeFileSync(file, l.map((x) => JSON.stringify(x)).join('\n') + '\n');
  return file;
}
const textOf = (d) => d?.content?.map((c) => c.text || '').join('') ?? '';
const toolDumps = () => (fs.existsSync(TOOLS) ? jsonLines(TOOLS) : []);
const message = (text) => ({ id: 'msg', type: 'message', role: 'assistant', content: [{ type: 'output_text', text, annotations: [] }] });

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
      fs.mkdirSync(GARDEN, { recursive: true });
      fs.writeFileSync(path.join(GARDEN, 'notes.md'), '# Beds\nNorth bed: dry\nSouth bed: damp\n');
      await use({
        name: 'code-chats-engines',
        env: { ...fakeClaude(writeScript('idle', [{ _wait_user: true }])), ...gpt.env },
        config: planConfig({ 'claude-plan': 'claude-plan' }, { memoryLearnChats: false }),
      });
    },
    { scope: 'worker' },
  ],
});

const thread = (main) => main.locator('.msgs');
const agents = (yap) => yap.invoke('agent_list');
const row = (main, id) => main.locator(`.conv[data-conv="${id}"]`);
const answers = async (yap, conv) => (await yap.invoke('chat_get', { id: conv })).messages.filter((m) => m.role === 'assistant').map((m) => m.text);

/** Settings → Language Models → ChatGPT → Continue with ChatGPT, approved on the fake's consent page. */
async function signIn(yap, main, gpt) {
  const dialog = await openSettings(main, 'Language Models');
  await dialog.getByRole('tab', { name: 'Chat & Voice Assistant' }).click();
  await dialog.getByRole('tab', { name: 'ChatGPT' }).click();
  const card = dialog.getByTestId('chatgpt-card');
  await card.getByRole('button', { name: 'Continue with ChatGPT' }).click();
  await expect.poll(async () => (await yap.invoke('chatgpt_e2e_opened')).length).toBeGreaterThan(0);
  const back = await fetch(gpt.approve((await yap.invoke('chatgpt_e2e_opened')).at(-1)));
  expect(back.status).toBe(200);
  const notice = main.getByRole('dialog', { name: "You're using your ChatGPT plan" });
  if (await notice.isVisible().catch(() => false)) await notice.getByRole('button', { name: 'Got it' }).click();
  await expect(card).toContainText('Connected');
  await closeSettings(main);
}

test("a Claude chat starts a ChatGPT side chat: it works on ChatGPT whatever Chat's model is, its answer comes back to Claude, and its chip shows its own model", async ({ yap, main, gpt, shot }) => {
  test.setTimeout(180_000);
  await yap.invoke('e2e_claude_approve_auto', { allow: true });
  await setConfig(yap, main, { agentsEnabled: true, agentsDirect: true, agentsHarness: true, agentsSpeak: 'never', agentsMode: 'auto', webSearch: false, speakReplies: false, assistantScreen: false });
  await signIn(yap, main, gpt);
  // Signing in makes ChatGPT Chat's model: put Chat back on the Claude plan, so the side chat is the one on ChatGPT.
  await setConfig(yap, main, { llmScopes: { chat: PLAN_CHAT } });
  await expect.poll(async () => (await yap.invoke('get_config')).llmScopes.chat.provider).toBe('claude-plan');
  if (!(await yap.invoke('workspaces_list')).some((f) => f.name === 'garden-planner')) await yap.invoke('workspaces_add', { path: GARDEN });
  await yap.invoke('e2e_claude_script', { script: writeScript('engines', lines()) });
  gpt.script(
    (b, asked) => asked.includes(REVIEW.brief),
    () => [message(GPT_SAYS)],
  );

  await openView(main, 'Chat');
  await newCodeChat(main, 'garden-planner');
  await main.getByRole('textbox', { name: 'Message' }).fill('Ask ChatGPT for a second opinion on the beds.');
  await main.getByRole('button', { name: 'Send', exact: true }).click();
  await expect.poll(async () => (await agents(yap)).length, { timeout: 20_000 }).toBeGreaterThan(0);
  const parent = (await agents(yap))[0].conversation;

  // Started on ChatGPT, said so to Claude.
  await expect.poll(() => toolDumps().filter((d) => d.tool === 'start_chat').length, { timeout: 30_000 }).toBe(1);
  const started = toolDumps().find((d) => d.tool === 'start_chat');
  expect(started.isError).toBe(false);
  expect(textOf(started)).toMatch(/^Started side chat \d+ "Review the beds" on ChatGPT in garden-planner\./);
  await expect.poll(async () => Object.entries((await yap.invoke('code_chats_list')).startedBy || {}).find(([, by]) => by === parent)?.[0], { timeout: 20_000 }).toBeTruthy();
  const listed = await yap.invoke('code_chats_list');
  const child = Number(Object.entries(listed.startedBy).find(([, by]) => by === parent)[0]);
  expect(listed.engines[child]).toMatchObject({ provider: 'chatgpt' });
  expect(listed.engines[parent]).toBeUndefined();

  // The side chat works on Yap's harness on the ChatGPT plan; its starter on Claude Code.
  await expect.poll(async () => (await agents(yap)).find((a) => a.conversation === child)?.status, { timeout: 45_000 }).toMatch(/^(done|failed|stopped)$/);
  const childAgent = (await agents(yap)).find((a) => a.conversation === child);
  expect(childAgent).toMatchObject({ engine: 'yap', provider: 'chatgpt', status: 'done' });
  // (Claude Code's agents carry no engine: it's left out when empty.)
  expect((await agents(yap)).find((a) => a.conversation === parent).engine ?? '').toBe('');
  expect(await answers(yap, child)).toEqual([GPT_SAYS]);
  expect(gpt.problems).toEqual([]);

  // ChatGPT's answer is the Claude chat's next turn, which carries on.
  await expect.poll(() => answers(yap, parent), { timeout: 45_000 }).toEqual([ASKED, CARRIED_ON]);
  const reply = thread(main).getByTestId('chat-linked').last();
  await expect(reply).toContainText('Reply from');
  await expect(reply).toContainText(GPT_SAYS);
  await shot(main, '01-chatgpts-answer-back-in-the-claude-chat');

  // Its chip: its own model, not Chat's.
  await expect(main.getByTestId('chip-own-engine')).toHaveCount(0);
  // (A side chat is one of its threads, in the panel beside the chat: opened from there as a chat.)
  const panel = main.getByTestId('chat-threads');
  await expect(async () => {
    if (!(await panel.isVisible())) await main.getByTestId('chat-threads-button').click();
    await expect(panel).toBeVisible({ timeout: 1500 });
  }).toPass({ timeout: 15_000 });
  await main.getByTestId('chat-thread-row').and(main.locator(`[data-id="${child}"]`)).click();
  await main.getByTestId('chat-thread-more').click();
  await main.getByTestId('chat-thread-open').click();
  await expect(row(main, child)).toHaveClass(/active/);
  const own = main.getByTestId('chip-own-engine');
  await expect(own).toBeVisible();
  await expect(own).toContainText("this chat's own");
  await own.click();
  await expect(main.getByTestId('chip-own-engine-pop')).toContainText('picked ChatGPT for it');
  await shot(main, '02-the-side-chats-own-model');
  // Given back to Chat's model.
  await main.getByTestId('chip-own-engine-giveback').click();
  await expect(own).toHaveCount(0);
  expect((await yap.invoke('code_chats_list')).engines[child]).toBeUndefined();
  gpt.unscript();
});
