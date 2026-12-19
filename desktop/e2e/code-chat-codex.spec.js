// A Code chat on the ChatGPT plan works through the person's own Codex (19 Dec 2026,
// desktop/src-tauri/src/agents/codex_run.rs; the maintainer: a chat on ChatGPT "should be prioritizing their own
// agents" — it had sent a Claude Code agent).
// - The message goes straight to Codex (`codex app-server`): a thread started in the workspace, the turn's steps (a
//   command run, a file edited and listed), its to-do list, its words as it writes them, its answer the chat's.
// - Yap's endpoint is Codex's `yap` MCP server for the run (its key in the environment, never in a file), so it can
//   reach the other Code chats; the person's ChatGPT sign-in pays (no OPENAI_API_KEY handed on).
// - The chat's Mode as Codex's sandbox and approvals; what Codex asks comes as Yap's card.
// - The next message resumes the same thread; Stop interrupts the turn.
// - The plan's limit: when it resets (as Codex reports the plan's limits), and the chat carries on then.
// - The ChatGPT plan's limits beside the model chip, as Codex reports them.
// Codex is this build's stand-in (`yap.exe fake-codex <script>`, a script per turn); nothing reaches OpenAI.
import fs from 'node:fs';
import path from 'node:path';
import { test as base, expect, openView, setConfig, jsonLines } from './support/fixtures.js';
import { RUNS } from './support/yap.js';
import { newCodeChat } from './support/code-chats.js';
import { PLAN_CHAT } from './support/claude-plan.js';

const HERE = path.join(RUNS, 'code-chat-codex-spec');
const SCRIPTS = path.join(HERE, 'scripts');
const GARDEN = path.join(HERE, 'folders', 'garden-planner');
const DUMP = path.join(HERE, 'dump.jsonl');
const ASKED = path.join(HERE, 'asked.jsonl');
const TOOLS = path.join(HERE, 'tools.jsonl');
const DONE = 'Done: notes.md has a watering schedule now.';
const CHAT = { enabled: true, provider: 'chatgpt', baseUrl: 'https://api.openai.com/v1', model: 'gpt-6.3-astra', apiKey: '', apiKeys: {}, prompt: '', disableThinking: false };

const note = (method, params) => ({ method, params: { threadId: '{{thread_id}}', turnId: '{{turn_id}}', ...params } });
/** Its first turn: a command, an edit, a plan, its words as it writes them, the tokens. */
const WATERING = [
  { _dump: DUMP },
  note('turn/plan/updated', { plan: [{ step: 'Read the notes', status: 'completed' }, { step: 'Add the schedule', status: 'inProgress' }] }),
  note('item/started', { item: { type: 'commandExecution', id: 'c1', command: 'Get-Content notes.md', status: 'inProgress' } }),
  note('item/completed', { item: { type: 'commandExecution', id: 'c1', command: 'Get-Content notes.md', status: 'completed', exitCode: 0 } }),
  note('item/started', { item: { type: 'fileChange', id: 'f1', changes: [{ path: 'notes.md', kind: { type: 'update', move_path: null }, diff: '' }], status: 'inProgress' } }),
  note('item/completed', { item: { type: 'fileChange', id: 'f1', changes: [{ path: 'notes.md', kind: { type: 'update', move_path: null }, diff: '' }], status: 'completed' } }),
  note('item/agentMessage/delta', { itemId: 'm1', delta: 'Done: notes.md ' }),
  { _sleep_ms: 200 },
  note('item/agentMessage/delta', { itemId: 'm1', delta: 'has a watering schedule now.' }),
  note('item/completed', { item: { type: 'agentMessage', id: 'm1', text: DONE } }),
  note('thread/tokenUsage/updated', { tokenUsage: { total: { totalTokens: 5200, inputTokens: 5000, cachedInputTokens: 4000, cacheWriteInputTokens: 0, outputTokens: 200, reasoningOutputTokens: 80 }, last: { totalTokens: 5200, inputTokens: 5000, cachedInputTokens: 4000, cacheWriteInputTokens: 0, outputTokens: 200, reasoningOutputTokens: 80 }, modelContextWindow: 1050000 } }),
  { _end: 'completed' },
];
const answer = (id, text) => [{ _dump: DUMP }, note('item/completed', { item: { type: 'agentMessage', id, text } }), { _end: 'completed' }];

function writeScript(name, lines) {
  fs.mkdirSync(SCRIPTS, { recursive: true });
  const file = path.join(SCRIPTS, `${name}.jsonl`);
  fs.writeFileSync(file, lines.map((l) => JSON.stringify(l)).join('\n') + '\n');
  return file;
}

const test = base.extend({
  yapOptions: [
    async ({}, use) => {
      await use({ name: 'code-chat-codex', config: { memoryLearnChats: false, postProcessEnabled: false, meetingReminder: 'never', ppApiKeys: { chatgpt: 'chatgpt-plan' }, llmScopes: { chat: CHAT } } });
    },
    { scope: 'worker' },
  ],
});

const script = (yap, lines, name) => yap.invoke('e2e_codex_script', { script: writeScript(name, lines) });
const agents = (yap) => yap.invoke('agent_list');
const thread = (main) => main.locator('.msgs');
async function send(main, text) {
  await main.getByRole('textbox', { name: 'Message' }).fill(text);
  await main.getByRole('button', { name: 'Send', exact: true }).click();
}
async function theme(yap, main, which) {
  await setConfig(yap, main, { theme: which });
  await expect.poll(() => main.evaluate(() => document.documentElement.dataset.yapTheme)).toBe(which);
}
/** The Codex agents earlier tests left (a test Yap keeps them): never this test's. */
let earlier = new Set();
/** This test's Codex agent once its turn `n` is over. */
async function turnOver(yap, n) {
  const mine = async () => (await agents(yap)).find((x) => x.engine === 'codex' && !earlier.has(x.id));
  await expect
    .poll(async () => {
      const a = await mine();
      const t = a?.turnList?.find((x) => x.n === n);
      return t && /^(done|failed|stopped)$/.test(t.status) ? t.status : null;
    }, { timeout: 30_000, message: `turn ${n} to end` })
    .not.toBeNull();
  return mine();
}

test.beforeEach(async ({ yap, main }) => {
  fs.rmSync(GARDEN, { recursive: true, force: true });
  fs.mkdirSync(GARDEN, { recursive: true });
  fs.writeFileSync(path.join(GARDEN, 'notes.md'), '# Beds\n');
  for (const f of [DUMP, ASKED, TOOLS]) fs.rmSync(f, { force: true });
  await yap.invoke('e2e_claude_approve_auto', { allow: true });
  await setConfig(yap, main, { agentsEnabled: true, agentsDirect: true, agentsCarryOn: true, agentsAsk: 'new-or-web', agentsSpeak: 'never', agentsMode: 'auto', webSearch: false, speakReplies: false, assistantScreen: false, theme: 'light' });
  if (!(await yap.invoke('workspaces_list')).some((f) => f.name === 'garden-planner')) await yap.invoke('workspaces_add', { path: GARDEN });
  earlier = new Set((await agents(yap)).map((a) => a.id));
});

test("a Code chat on ChatGPT works through Codex: its steps, its words, its answer; the next message resumes its thread; Yap's tools are its MCP server", async ({ yap, main, shot }) => {
  await script(yap, WATERING, 'watering');
  await openView(main, 'Chat');
  await newCodeChat(main, 'garden-planner');
  await send(main, 'Add a watering schedule to notes.md');
  let agent = await turnOver(yap, 1);
  expect(agent.engine).toBe('codex');
  expect(agent.status).toBe('done');
  expect(agent.model).toBe('gpt-6.3-astra');
  expect(agent.session).toMatch(/^thread-/);
  const t1 = agent.turnList[0];
  expect(t1.files).toEqual(['notes.md']);
  expect(t1.todos.map((x) => [x.content, x.status])).toEqual([['Read the notes', 'completed'], ['Add the schedule', 'stopped']]);
  expect(t1.usage).toMatchObject({ input: 1000, cacheRead: 4000, output: 200, window: 1050000 });
  // Its answer is the chat's, under the person's message.
  await expect(thread(main)).toContainText(DONE);
  await expect(thread(main)).toContainText('Ran a command, made an edit');
  // Its byline: ChatGPT's (never "Your Claude plan").
  // (Named as the account's model list names it; a test Yap has none, so its id.)
  await expect(thread(main)).toContainText(/(GPT-6\.3 Astra|gpt-6\.3-astra) · ChatGPT/);
  await expect(thread(main)).not.toContainText('Your Claude plan');
  // What Codex was started with: the thread in the workspace at Auto, Yap's endpoint as its MCP server by a key in
  // its environment (never in a file), the person's words as they typed them, no API key handed on.
  const [d1] = jsonLines(DUMP);
  expect(d1.args).toEqual(['app-server']);
  expect(path.resolve(d1.thread.cwd).toLowerCase()).toBe(path.resolve(GARDEN).toLowerCase());
  expect(d1.thread).toMatchObject({ approvalPolicy: 'on-request', sandbox: 'workspace-write', approvalsReviewer: 'auto_review', model: 'gpt-6.3-astra' });
  expect(d1.thread.config['mcp_servers.yap.url']).toMatch(/^http:\/\/127\.0\.0\.1:\d+\/mcp\//);
  expect(d1.thread.config['mcp_servers.yap.bearer_token_env_var']).toBe('YAP_RUN_KEY');
  expect(d1.thread.config['mcp_servers.yap.enabled_tools']).toEqual(expect.arrayContaining(['list_chats', 'read_chat', 'message_chat']));
  expect(JSON.stringify(d1)).not.toMatch(/[0-9a-f]{64}/);
  expect(d1.env).toEqual({ YAP_RUN_KEY: true, OPENAI_API_KEY: false });
  expect(d1.userText).toBe('Add a watering schedule to notes.md');
  expect(d1.thread.developerInstructions).toContain('garden-planner');
  await shot(main, '01-a-code-chat-on-chatgpt-light');
  await theme(yap, main, 'dark');
  await shot(main, '02-a-code-chat-on-chatgpt-dark');
  await theme(yap, main, 'light');

  // The next message: the same thread, resumed.
  await script(yap, answer('m2', 'Also watered the north bed.'), 'next');
  await send(main, 'Water the north bed too');
  agent = await turnOver(yap, 2);
  const d2 = jsonLines(DUMP)[1];
  expect(d2.thread.threadId).toBe(agent.session);
  expect(d2.thread.excludeTurns).toBe(true);
  expect(d2.userText).toBe('Water the north bed too');
  await expect(thread(main)).toContainText('Also watered the north bed.');
});

test("what Codex asks is Yap's card (allowed or not), Stop interrupts its turn, and its plan's limit says when it resets and carries on then", async ({ yap, main, shot }) => {
  // Manual: Codex reads freely and asks before a change.
  await setConfig(yap, main, { agentsMode: 'manual' });
  const ask = { _ask: { method: 'item/commandExecution/requestApproval', params: { threadId: '{{thread_id}}', turnId: '{{turn_id}}', itemId: 'c9', command: 'npm install', reason: 'It needs the network' } }, _record: ASKED };
  await script(yap, [{ _dump: DUMP }, ask, ...answer('m3', 'Installed.').slice(1)], 'ask');
  await openView(main, 'Chat');
  await newCodeChat(main, 'garden-planner');
  await send(main, 'Install the packages');
  await turnOver(yap, 1);
  expect(jsonLines(DUMP)[0].thread).toMatchObject({ approvalPolicy: 'on-request', sandbox: 'read-only' });
  expect(jsonLines(ASKED)).toEqual([{ decision: 'accept' }]);
  // Turned down: declined.
  await yap.invoke('e2e_claude_approve_auto', { allow: false });
  await script(yap, [ask, ...answer('m4', 'Left it.').slice(1)], 'ask-no');
  await send(main, 'Try again');
  await turnOver(yap, 2);
  expect(jsonLines(ASKED)[1]).toEqual({ decision: 'decline' });
  await yap.invoke('e2e_claude_approve_auto', { allow: true });

  // Stop: the turn interrupted.
  await setConfig(yap, main, { agentsMode: 'auto' });
  await script(yap, [note('item/started', { item: { type: 'commandExecution', id: 'c2', command: 'npm test' } }), { _sleep_ms: 15000 }, ...answer('m5', 'never').slice(1)], 'slow');
  await send(main, 'Run the tests');
  await expect(main.getByTestId('chat-stop-work')).toBeVisible({ timeout: 15_000 });
  await main.getByTestId('chat-stop-work').click();
  const stopped = await turnOver(yap, 3);
  expect(stopped.turnList.find((t) => t.n === 3).status).toBe('stopped');

  // The plan's limit: Codex's reset (its rate limits), and Yap carries the chat on then.
  await script(yap, [{ _end: 'failed', error: { message: 'Usage limit reached', codexErrorInfo: 'usageLimitExceeded', additionalDetails: null } }], 'limit');
  await send(main, 'Plan the spring beds');
  const limited = await turnOver(yap, 4);
  expect(limited.problem).toMatchObject({ kind: 'rateLimited', resetsAt: 1798300800 });
  expect(limited.problem.message).toContain("ChatGPT plan's usage limit");
  expect(limited.carryOnAt).toBe(1798300800 + 60);
  await expect(main.getByTestId('chat-carry-on')).toBeVisible();
  await shot(main, '03-the-plans-limit-carries-on-then');
});

test("an empty Code chat on ChatGPT says Codex works there; the ChatGPT plan's limits beside the model chip, as Codex reports them", async ({ yap, main, shot }) => {
  await script(yap, [{ _end: 'completed' }], 'idle');
  await openView(main, 'Chat');
  await newCodeChat(main, 'garden-planner');
  // Its own Codex, never Claude Code (nor "Install Claude Code": this test Yap has none, and needs none here).
  const empty = main.getByTestId('chat-code-empty');
  await expect(empty).toContainText('Your own Codex works here on your ChatGPT plan');
  await expect(empty).not.toContainText('Claude Code');
  await expect(main.getByTestId('chat-code-claude')).toHaveCount(0);
  const ring = main.locator('[data-testid="plan-usage-ring"][data-plan="chatgpt"]');
  await expect(ring).toBeVisible({ timeout: 15_000 });
  await expect(ring).toHaveAttribute('data-percent', '35');
  await ring.hover();
  const pop = main.getByTestId('plan-usage-popover');
  await expect(pop).toBeVisible();
  await expect(pop.getByTestId('plan-usage-label')).toHaveText(['Weekly']);
  await expect(pop.getByTestId('plan-usage-percent')).toHaveText(['35%']);
  // Whole in the window (near its right edge, it opens leftwards).
  await expect.poll(async () => {
    const [b, vw] = await Promise.all([pop.boundingBox(), main.evaluate(() => window.innerWidth)]);
    return b && b.x >= 0 && b.x + b.width <= vw;
  }).toBe(true);
  await shot(main, '04-the-chatgpt-plans-limits');
});

// ---- a Claude chat and a ChatGPT chat talk to each other (agents/linked.rs, through Yap's endpoint) ----

/** Claude Code's stand-in, for the Claude chat: asks the ChatGPT chat with message_chat, then carries on from its reply. */
function claudeLines(codexChat) {
  const init = { type: 'system', subtype: 'init', cwd: '{{cwd}}', session_id: '{{session_id}}', tools: ['Bash', 'Read'], mcp_servers: [{ name: 'yap', status: 'connected' }], model: 'claude-haiku-5-5', permissionMode: 'auto', apiKeySource: 'none', claude_code_version: '2.1.296', capabilities: ['interrupt_receipt_v1'] };
  const said = (id, content, stop = 'tool_use') => ({ type: 'assistant', message: { id, type: 'message', role: 'assistant', model: 'claude-haiku-5-5', content, stop_reason: stop }, parent_tool_use_id: null, session_id: '{{session_id}}' });
  const result = (text) => ({ type: 'result', subtype: 'success', is_error: false, duration_ms: 900, num_turns: 2, result: text, session_id: '{{session_id}}', total_cost_usd: 0.01, usage: { input_tokens: 4000, output_tokens: 120, cache_creation_input_tokens: 0, cache_read_input_tokens: 0 }, permission_denials: [], terminal_reason: 'completed' });
  const ends = (id, text) => [said(id, [{ type: 'text', text }], 'end_turn'), result(text)];
  const args = { chat: codexChat, text: 'How many beds are there?' };
  return [
    { _wait_user: true },
    init,
    { _if_text: 'Ask the ChatGPT chat' },
    said('c1', [{ type: 'tool_use', id: 'toolu_1', name: 'mcp__yap__message_chat', input: args }]),
    { _mcp: { tool: 'message_chat', arguments: args, result_for: 'toolu_1', dump: TOOLS } },
    ...ends('c2', 'Asked the ChatGPT chat.'),
    { _if_text: 'kind="report"' },
    ...ends('c3', 'The ChatGPT chat says there are 3 beds.'),
    { _if_text: '' },
    { _wait_user: true },
  ];
}

test('a Claude chat messages a ChatGPT chat through Yap: its Codex answers, and the reply comes back to Claude', async ({ yap, main, shot }) => {
  // The ChatGPT chat, worked by Codex.
  await script(yap, answer('m1', 'I keep the garden plan.'), 'first');
  await openView(main, 'Chat');
  await newCodeChat(main, 'garden-planner');
  await send(main, 'Keep the garden plan');
  const codexAgent = await turnOver(yap, 1);
  const codexChat = codexAgent.conversation;
  // A Claude chat beside it, on the Claude plan, worked by Claude Code.
  await setConfig(yap, main, { llmScopes: { chat: PLAN_CHAT }, ppApiKeys: { chatgpt: 'chatgpt-plan', 'claude-plan': 'claude-plan' } });
  fs.mkdirSync(SCRIPTS, { recursive: true });
  await yap.invoke('e2e_claude_script', { script: writeScript('claude', claudeLines(codexChat)) });
  await script(yap, answer('m2', 'There are 3 beds.'), 'beds');
  await newCodeChat(main, 'garden-planner');
  await send(main, 'Ask the ChatGPT chat how many beds there are');
  // Claude's message reaches the ChatGPT chat as its next turn, its Codex answers (from Claude, not the user)…
  await expect.poll(() => jsonLines(DUMP).length, { timeout: 30_000, message: "the ChatGPT chat's next turn" }).toBe(2);
  const asked = jsonLines(DUMP)[1].userText;
  expect(asked).toContain('How many beds are there?');
  expect(asked).toContain('<chat-event');
  // …and its reply comes back to the Claude chat, which carries on from it.
  await expect(main.locator('.msgs')).toContainText('The ChatGPT chat says there are 3 beds.', { timeout: 30_000 });
  const codexMessages = (await yap.invoke('chat_get', { id: codexChat })).messages;
  expect(codexMessages.some((m) => m.kind === 'chatEvent' && m.text.includes('How many beds are there?'))).toBe(true);
  expect(codexMessages.at(-1).text).toContain('There are 3 beds.');
  await shot(main, '05-claude-and-chatgpt-talk');
  await setConfig(yap, main, { llmScopes: { chat: CHAT } });
});
