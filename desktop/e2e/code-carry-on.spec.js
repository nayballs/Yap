// A Code chat stopped at the Claude plan's limit carries on by itself once the limit resets (15 Dec 2026,
// desktop/src-tauri/src/agents/carry_on.rs; the maintainer: "if a plan hits limits and I'm away I'd like for it to
// keep continuing when it resets").
// - The limit's reset kept: Claude Code's `rate_limit_event` says when, and the error right after it doesn't (before,
//   the chat said "It resets in a few hours" over Claude Code's own "resets 11:10am"). With no event, the result's own
//   words say it ("resets 11:10am (Europe/London)").
// - A line above the box: "Carries on by itself at …, when your Claude plan's limit resets", with Don't carry on.
// - At the reset Yap tells its Claude to carry on (a line in the thread, never the person's bubble; Claude Code gets
//   Yap's words, saying they're Yap's), its next turn on --resume; the answer comes under it.
// - Anything the person sends first takes its place; the setting off, nothing carries on.
// The reset is waived in a test run (`e2e_code_carry_on`). Chat is on the plan with Yap's stand-in for Claude Code
// (`yap.exe fake-claude`, a script per turn); the workspace is in this run's own folder. No one's real Claude Code.
import fs from 'node:fs';
import path from 'node:path';
import { test as base, expect, openView, setConfig, jsonLines } from './support/fixtures.js';
import { fakeClaude, planConfig } from './support/claude-plan.js';
import { RUNS } from './support/yap.js';
import { newCodeChat } from './support/code-chats.js';
import { carryOnWhen, problemWords } from '../src/lib/core/agents.js';

const HERE = path.join(RUNS, 'code-carry-on-spec');
const SCRIPTS = path.join(HERE, 'scripts');
const GARDEN = path.join(HERE, 'folders', 'garden-planner');
const ARGS = path.join(HERE, 'args.jsonl');
const LIMIT_WORDS = "You've hit your session limit · resets 11:10am (Europe/London)";
const CARRIED = 'Picked up where the limit stopped me: the beds are planned.';

// ---- the stand-in's scripts ----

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
const said = (id, text, stop = 'end_turn') => ({
  type: 'assistant',
  message: { id, type: 'message', role: 'assistant', model: 'claude-haiku-5-5', content: [{ type: 'text', text }], stop_reason: stop },
  parent_tool_use_id: null,
  session_id: '{{session_id}}',
});
const usage0 = { input_tokens: 0, output_tokens: 0, cache_creation_input_tokens: 0, cache_read_input_tokens: 0 };
/** A turn the plan's limit stops: its reset in a `rate_limit_event` (`resetsAt`), or only in its words (`null`). */
const limitTurn = (resetsAt) => [
  { _wait_user: true },
  { _dump_args: ARGS },
  init(),
  said('l1', "I'll plan the beds.", 'tool_use'),
  ...(resetsAt ? [{ type: 'rate_limit_event', rate_limit_info: { status: 'rejected', resetsAt, utilization: 1 }, session_id: '{{session_id}}' }] : []),
  { type: 'assistant', message: { id: 'l2', type: 'message', role: 'assistant', model: '<synthetic>', content: [{ type: 'text', text: LIMIT_WORDS }], stop_reason: 'stop_sequence' }, parent_tool_use_id: null, session_id: '{{session_id}}', error: 'rate_limit', is_api_error_message: true },
  { type: 'result', subtype: 'success', is_error: true, api_error_status: 429, duration_ms: 900, num_turns: 1, result: LIMIT_WORDS, stop_reason: 'stop_sequence', session_id: '{{session_id}}', total_cost_usd: 0, usage: usage0, permission_denials: [], terminal_reason: 'api_error' },
  { _wait_user: true },
];
/** The turn Yap's carry-on starts: its answer. */
const CARRY_TURN = [
  { _wait_user: true },
  { _dump_args: ARGS },
  init(),
  said('c1', CARRIED),
  { type: 'result', subtype: 'success', is_error: false, duration_ms: 900, num_turns: 1, result: CARRIED, session_id: '{{session_id}}', total_cost_usd: 0.01, usage: { ...usage0, input_tokens: 4000, output_tokens: 80 }, permission_denials: [], terminal_reason: 'completed' },
  { _wait_user: true },
];

function writeScript(name, lines) {
  fs.mkdirSync(SCRIPTS, { recursive: true });
  const file = path.join(SCRIPTS, `${name}.jsonl`);
  fs.writeFileSync(file, lines.map((l) => JSON.stringify(l)).join('\n') + '\n');
  return file;
}

const test = base.extend({
  yapOptions: [
    async ({}, use) => {
      await use({ name: 'code-carry-on', env: fakeClaude(writeScript('idle', [{ _wait_user: true }])), config: planConfig({ 'claude-plan': 'claude-plan' }, { memoryLearnChats: false }) });
    },
    { scope: 'worker' },
  ],
});

const script = (yap, lines, name) => yap.invoke('e2e_claude_script', { script: writeScript(name, lines) });
const agents = (yap) => yap.invoke('agent_list');
const line = (main) => main.getByTestId('chat-carry-on');
async function theme(yap, main, which) {
  await setConfig(yap, main, { theme: which });
  await expect.poll(() => main.evaluate(() => document.documentElement.dataset.yapTheme)).toBe(which);
}
async function send(main, text) {
  await main.getByRole('textbox', { name: 'Message' }).fill(text);
  await main.getByRole('button', { name: 'Send', exact: true }).click();
}
/** The chat's own agent once its latest turn is over. */
async function over(yap, conversation) {
  await expect
    .poll(async () => (await agents(yap)).find((a) => a.conversation === conversation)?.status, { timeout: 30_000, message: 'its turn to end' })
    .toMatch(/^(done|failed|stopped)$/);
  return (await agents(yap)).find((a) => a.conversation === conversation);
}
async function conversationOf(yap) {
  await expect.poll(async () => (await agents(yap)).length, { timeout: 20_000 }).toBeGreaterThan(0);
  return (await agents(yap))[0].conversation;
}
const london = (secs) => new Date(secs * 1000).toLocaleTimeString('en-GB', { timeZone: 'Europe/London', hour: '2-digit', minute: '2-digit' });

test.beforeEach(async ({ yap, main }) => {
  fs.rmSync(GARDEN, { recursive: true, force: true });
  fs.mkdirSync(GARDEN, { recursive: true });
  fs.writeFileSync(path.join(GARDEN, 'notes.md'), '# Beds\n');
  fs.rmSync(ARGS, { force: true });
  await yap.invoke('e2e_claude_approve_auto', { allow: true });
  await setConfig(yap, main, { agentsEnabled: true, agentsDirect: true, agentsCarryOn: true, agentsAsk: 'new-or-web', agentsSpeak: 'never', agentsMode: 'auto', webSearch: false, speakReplies: false, assistantScreen: false, theme: 'light' });
  if (!(await yap.invoke('workspaces_list')).some((f) => f.name === 'garden-planner')) await yap.invoke('workspaces_add', { path: GARDEN });
});

test('when it carries on, and the panel says Yap carries on then', () => {
  const now = Date.UTC(2026, 11, 15, 7, 38) / 1000;
  expect(carryOnWhen(now - 5, now)).toBe('in a moment');
  expect(carryOnWhen(now + 600, now)).toMatch(/^at \d/);
  expect(carryOnWhen(now + 86_400, now)).toMatch(/^tomorrow at /);
  expect(carryOnWhen(now + 3 * 86_400, now)).toMatch(/^on \S+ at /);
  expect(carryOnWhen(now + 30 * 86_400, now)).toMatch(/^on .+ at /);
  const limited = { kind: 'rateLimited', message: "You've reached your Claude plan's limit (resets at 11:10 am).", resetsAt: now + 3600 };
  expect(problemWords(limited, { carryOn: 'ask Claude in the chat to carry on' }).check).toMatch(/Ask Claude in the chat to carry on then\.$/);
  expect(problemWords(limited, { carryOn: 'ask Claude in the chat to carry on', carryOnAt: now + 3660 }).check).toMatch(/Yap carries on then by itself\.$/);
});

test("stopped at the plan's limit, it says when it carries on; at the reset Yap tells its Claude to carry on, and its answer comes", async ({ yap, main, shot }) => {
  const resetsAt = Math.floor(Date.now() / 1000) + 2 * 3600;
  await script(yap, limitTurn(resetsAt), 'limit');
  await openView(main, 'Chat');
  await newCodeChat(main, 'garden-planner');
  await send(main, 'Plan the beds for spring');
  const conversation = await conversationOf(yap);
  let agent = await over(yap, conversation);
  // The limit's own reset kept, not the error's "no time" after it; carried on a minute after.
  expect(agent.problem).toMatchObject({ kind: 'rateLimited', resetsAt });
  expect(agent.carryOnAt).toBe(resetsAt + 60);
  await expect(line(main)).toBeVisible();
  await expect(line(main)).toHaveAttribute('data-at', String(resetsAt + 60));
  // (Run late in the evening the reset falls after midnight: "tomorrow at 0:59", agents.js `carryOnWhen`.)
  await expect(line(main)).toContainText(/Carries on by itself (tomorrow )?at .+, when your Claude plan's limit resets\./);
  await expect(line(main).getByRole('button', { name: "Don't carry on" })).toBeVisible();
  await shot(main, '01-carries-on-at-the-reset-light');
  await theme(yap, main, 'dark');
  await shot(main, '02-carries-on-at-the-reset-dark');
  await theme(yap, main, 'light');

  // The reset (waived): Yap's words to its Claude, on --resume, a line in the thread; then its answer.
  await script(yap, CARRY_TURN, 'carry');
  expect(await yap.invoke('e2e_code_carry_on', { conversation })).toEqual([conversation]);
  await expect(main.getByTestId('chat-carried-on')).toBeVisible();
  await expect(main.getByTestId('chat-carried-on')).toContainText("Your plan's limit reset · Yap told Claude to carry on");
  await expect(main.locator('.msgs')).toContainText(CARRIED, { timeout: 30_000 });
  await expect(line(main)).toHaveCount(0);
  agent = await over(yap, conversation);
  expect(agent.carryOnAt ?? null).toBeNull();
  const runs = jsonLines(ARGS);
  expect(runs).toHaveLength(2);
  expect(runs[1].user_text).toContain('from Yap, not the user');
  expect(runs[1].args).toContain('--resume');
  // Yap's words never show as the person's bubble.
  const messages = (await yap.invoke('chat_get', { id: conversation })).messages;
  const yaps = messages.filter((m) => m.kind === 'carryOn');
  expect(yaps).toHaveLength(1);
  await expect(main.locator('.cbubble.user').filter({ hasText: 'from Yap, not the user' })).toHaveCount(0);
  await main.getByTestId('chat-carried-on').scrollIntoViewIfNeeded();
  await shot(main, '03-carried-on-light');
  await theme(yap, main, 'dark');
  await shot(main, '04-carried-on-dark');
  await theme(yap, main, 'light');
});

test("with no reset in Claude Code's events, its words say when; Don't carry on, a message of the person's, or the setting off and nothing carries on", async ({ yap, main }) => {
  await script(yap, limitTurn(null), 'limit-words');
  await openView(main, 'Chat');
  await newCodeChat(main, 'garden-planner');
  await send(main, 'Plan the beds for spring');
  const conversation = await conversationOf(yap);
  let agent = await over(yap, conversation);
  // "resets 11:10am (Europe/London)": the next 11:10 in London, a minute's margin.
  expect(london(agent.problem.resetsAt)).toBe('11:10');
  expect(agent.carryOnAt).toBe(agent.problem.resetsAt + 60);
  expect(agent.carryOnAt - Date.now() / 1000).toBeLessThan(24 * 3600 + 120);
  await expect(line(main)).toBeVisible();

  // Don't carry on: gone, and nothing to carry on.
  await line(main).getByRole('button', { name: "Don't carry on" }).click();
  await expect(line(main)).toHaveCount(0);
  expect((await agents(yap)).find((a) => a.conversation === conversation).carryOnAt ?? null).toBeNull();
  expect(await yap.invoke('e2e_code_carry_on', { conversation })).toEqual([]);

  // Stopped again; the person's own message first: it takes the carry-on's place.
  await send(main, 'Try again');
  agent = await over(yap, conversation);
  await expect.poll(async () => (await agents(yap)).find((a) => a.conversation === conversation).carryOnAt ?? null).not.toBeNull();
  await expect(line(main)).toBeVisible();
  await script(yap, CARRY_TURN, 'carry-2');
  await send(main, 'Carry on when you can');
  await expect(line(main)).toHaveCount(0);
  await expect(main.locator('.msgs')).toContainText(CARRIED, { timeout: 30_000 });
  agent = await over(yap, conversation);
  expect(agent.carryOnAt ?? null).toBeNull();
  expect((await yap.invoke('chat_get', { id: conversation })).messages.filter((m) => m.kind === 'carryOn')).toHaveLength(0);

  // The setting off: stopped at the limit, nothing set, no line.
  await setConfig(yap, main, { agentsCarryOn: false });
  await script(yap, limitTurn(Math.floor(Date.now() / 1000) + 3600), 'limit-off');
  await send(main, 'One more bed');
  await expect.poll(async () => (await agents(yap)).find((a) => a.conversation === conversation)?.problem?.kind ?? null, { timeout: 30_000 }).toBe('rateLimited');
  agent = await over(yap, conversation);
  expect(agent.carryOnAt ?? null).toBeNull();
  await expect(line(main)).toHaveCount(0);
});
