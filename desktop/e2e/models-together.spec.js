// **Models together** (desktop/src-tauri/src/agents/together.rs, 20 Dec 2026, experimental): Claude and ChatGPT in
// one Code chat (the maintainer: "run multiple models in one chat … they share the same context so I can have multiple
// models running different aspects and checking each other's work"). Yap's stand-ins play both: `yap.exe fake-claude`
// for the person's Claude Code, the fake ChatGPT (support/fake-chatgpt.js) for Yap's own harness.
//
// - Off by default: no row above the box. On: "+ Add ChatGPT to this chat" in a Claude Code chat; added, a chip for
//   each model, the one that spoke last lit.
// - A name at the start of a message picks who answers. Each model keeps its own session (Claude's carries on with
//   --resume) and is caught up, after the person's words, on what it missed: the person's words, the other model's
//   facts (the files it changed) and words — never its own answers, never what it saw already.
// - Every answer names its model above it. A chip clicked sends the next message there; a role goes into that
//   model's catch-up. Rewind is refused in a chat both worked in. Taken out, it's an ordinary Code chat again.
// - Step 2: "Both of you, …" — each answers in turn, the second caught up on the first; Talk it through — they take
//   turns, each only looking, until one ends with an agreed plan (a card, Build it); "Ask Claude to check" — a turn
//   that only looks, its answer marked as a check with "Ask ChatGPT to fix" under it.
import fs from 'node:fs';
import path from 'node:path';
import { test as base, expect, openView, openSettings, closeSettings, setConfig, jsonLines } from './support/fixtures.js';
import { fakeClaude, planConfig } from './support/claude-plan.js';
import { startFakeChatGpt } from './support/fake-chatgpt.js';
import { RUNS } from './support/yap.js';
import { newCodeChat } from './support/code-chats.js';

const HERE = path.join(RUNS, 'models-together-spec');
const SCRIPTS = path.join(HERE, 'scripts');
const GARDEN = path.join(HERE, 'folders', 'garden-planner');
const ARGS = path.join(HERE, 'args.jsonl');

const Q1 = "What's wrong with the garden planner?";
const FOUND = 'Two things: the week has 6 days in water.js, and pumpkin is missing from plants.js.';
const Q2 = 'ChatGPT, fix the water bug and run the tests.';
const FIXED = 'Changed × 6 to × 7 in water.js. Both tests pass now.';
const Q3 = 'Claude, check that.';
const CHECKED = '× 7 is right, but the Corner bed still throws: pumpkin is not in plants.js.';
const Q4 = 'Fix what was found.';
const FIXED2 = 'Added pumpkin at 6 litres a day.';
// Step 2.
const QB = 'Both of you, which bed first?';
const BOTH_GPT = 'The Corner bed first: pumpkins need the longest.';
const BOTH_CLAUDE = 'Agreed: the Corner bed first, then the Front bed.';
const QT = 'How should watering work?';
const TALK_CLAUDE = "ChatGPT, I'd water each bed by its size. Agree?";
const TALK_GPT = 'Yes, by size, and skip rainy days.\n<agreed>\n- Water each bed by its size\n- Skip rainy days\n</agreed>';
const BUILT = 'Built it: water.js waters by bed size and skips rainy days.';
const CHECK_CLAUDE = 'The rainy-day skip is right, but nothing tests it.';
const FIXED3 = 'Added a test for rainy days.';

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
const said = (id, content, stop) => ({ type: 'assistant', message: { id, type: 'message', role: 'assistant', model: 'claude-haiku-5-5', content, stop_reason: stop }, parent_tool_use_id: null, session_id: '{{session_id}}' });
const result = (text) => ({ type: 'result', subtype: 'success', is_error: false, duration_ms: 900, num_turns: 1, result: text, session_id: '{{session_id}}', total_cost_usd: 0.01, usage: { input_tokens: 4000, output_tokens: 120, cache_creation_input_tokens: 0, cache_read_input_tokens: 0 }, permission_denials: [], terminal_reason: 'completed' });
const ends = (id, text) => [said(id, [{ type: 'text', text }], 'end_turn'), result(text)];

/** Claude's part, by what its turn was sent: what's wrong first, then the check. */
const claudeLines = () => [
  { _wait_user: true },
  { _dump_args: ARGS },
  init(),
  { _if_text: Q1 },
  ...ends('c1', FOUND),
  { _if_text: Q3 },
  ...ends('c2', CHECKED),
  // Step 2's parts, each by words only its own turn carries.
  { _if_text: 'the person asked you both' },
  ...ends('c3', BOTH_CLAUDE),
  { _if_text: "check ChatGPT's last turn" },
  ...ends('c5', CHECK_CLAUDE),
  { _if_text: QT },
  ...ends('c4', TALK_CLAUDE),
  { _if_text: '' },
  { _wait_user: true },
];
function writeScript(name, l) {
  fs.mkdirSync(SCRIPTS, { recursive: true });
  const file = path.join(SCRIPTS, `${name}.jsonl`);
  fs.writeFileSync(file, l.map((x) => JSON.stringify(x)).join('\n') + '\n');
  return file;
}

// ChatGPT's output items (OpenAI's Responses API, as the harness spec plays them).
const call = (id, name, args) => ({ id: `fc_${id}`, type: 'function_call', status: 'completed', namespace: 'yap', name, call_id: id, arguments: JSON.stringify(args) });
const message = (text) => ({ id: 'msg', type: 'message', role: 'assistant', content: [{ type: 'output_text', text, annotations: [] }] });
const lastAsked = (body) => {
  const u = [...(body.input || [])].reverse().find((i) => i.role === 'user');
  return typeof u?.content === 'string' ? u.content : (u?.content || []).map((p) => p.text || '').join(' ');
};
const outputs = (body) => {
  const input = body.input || [];
  const from = input.map((i) => i.role).lastIndexOf('user');
  return input.slice(from + 1).filter((i) => i.type === 'function_call_output');
};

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
      fs.writeFileSync(path.join(GARDEN, 'water.js'), 'export const week = (litres) => litres * 6;\n');
      fs.writeFileSync(path.join(GARDEN, 'plants.js'), 'export const plants = { tomato: 4, lettuce: 2 };\n');
      await use({
        name: 'models-together',
        env: { ...gpt.env, ...fakeClaude(writeScript('claude', claudeLines())) },
        config: planConfig({ 'claude-plan': 'claude-plan' }, { memoryLearnChats: false }),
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
  await main.getByRole('button', { name: 'Send', exact: true }).click();
}

/** Every agent turn in conversation `conv` ended, and at least `n` of them. */
async function turnsEnded(yap, conv, n) {
  await expect
    .poll(
      async () => {
        const turns = (await agents(yap)).filter((a) => a.conversation === conv).flatMap((a) => a.turnList || []);
        return turns.length >= n && turns.every((t) => /^(done|failed|stopped)$/.test(t.status));
      },
      { timeout: 45_000, message: `chat ${conv}'s ${n} turns to end` },
    )
    .toBe(true);
}

/** Settings → Language Models → ChatGPT → Continue with ChatGPT, approved on the fake's consent page. Chat stays on the
 * Claude plan (signing in doesn't move it). */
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

test('Claude and ChatGPT in one Code chat: a name picks who answers, each is caught up on what the other said and changed, the chips and roles steer it', async ({ yap, main, gpt, shot }) => {
  test.setTimeout(240_000);
  await yap.invoke('e2e_claude_approve_auto', { allow: true });
  await setConfig(yap, main, { agentsEnabled: true, agentsDirect: true, agentsHarness: true, agentsTogether: false, agentsSpeak: 'never', agentsMode: 'auto', webSearch: false, speakReplies: false, assistantScreen: false });
  await signIn(yap, main, gpt);
  // (Chat stays on the Claude plan.)
  await setConfig(yap, main, { llmScopes: { chat: planConfig({}).llmScopes.chat } });
  if (!(await yap.invoke('workspaces_list')).some((f) => f.name === 'garden-planner')) await yap.invoke('workspaces_add', { path: GARDEN });
  await openView(main, 'Chat');
  await newCodeChat(main, 'garden-planner');

  // Claude first, as any Code chat on the plan.
  await send(main, Q1);
  await expect.poll(async () => (await agents(yap)).length, { timeout: 20_000 }).toBe(1);
  const claude = (await agents(yap))[0];
  const conv = claude.conversation;
  expect(claude.engine ?? '').toBe('');
  await turnsEnded(yap, conv, 1);
  await expect(thread(main)).toContainText(FOUND);

  // Off (the default): nothing above the box. On: ChatGPT can be added.
  await expect(main.getByTestId('together-row')).toHaveCount(0);
  await setConfig(yap, main, { agentsTogether: true });
  const add = main.getByTestId('together-add-chatgpt');
  await expect(add).toBeVisible();
  await expect(add).toHaveText(/Add ChatGPT to this chat/);
  await expect(main.getByTestId('together-add-claude')).toHaveCount(0);
  await shot(main, '01-add-chatgpt');
  await add.click();
  await expect(main.getByTestId('together-member-claude')).toBeVisible();
  await expect(main.getByTestId('together-member-chatgpt')).toBeVisible();
  // Claude spoke last: the next message is Claude's unless named.
  await expect(main.getByTestId('together-member-claude')).toHaveAttribute('aria-pressed', 'true');
  expect((await yap.invoke('together_get', { conversation: conv })).members.map((m) => [m.key, m.model])).toEqual([
    ['claude', ''],
    ['chatgpt', 'gpt-6.1-sol'],
  ]);

  // "ChatGPT, …": the harness works it, caught up on Claude's turn. It edits water.js, then answers.
  gpt.script(
    (b, asked) => asked.startsWith(Q2) && outputs(b).length === 0,
    () => [call('p1', 'apply_patch', { input: '*** Begin Patch\n*** Update File: water.js\n@@\n-export const week = (litres) => litres * 6;\n+export const week = (litres) => litres * 7;\n*** End Patch\n' })],
  );
  gpt.script((b, asked) => asked.startsWith(Q2) && outputs(b).length === 1, () => [message(FIXED)]);
  const asked2 = gpt.responses.length;
  await send(main, Q2);
  await expect.poll(async () => (await agents(yap)).length, { timeout: 20_000 }).toBe(2);
  const chatgpt = (await agents(yap))[0];
  expect(chatgpt).toMatchObject({ engine: 'yap', provider: 'chatgpt', model: 'gpt-6.1-sol', conversation: conv });
  await turnsEnded(yap, conv, 2);
  await expect(thread(main)).toContainText(FIXED);
  expect(fs.readFileSync(path.join(GARDEN, 'water.js'), 'utf8')).toContain('litres * 7');
  const toGpt = lastAsked(gpt.responses[asked2]);
  // The person's words first, then who's here, then what it missed: Claude's turn and the question before it.
  expect(toGpt.startsWith(Q2)).toBe(true);
  expect(toGpt).toContain("<models_in_this_chat>\nYou're ChatGPT (gpt-6.1-sol) in a Code chat the person shares with Claude");
  expect(toGpt).toContain('<since_your_last_turn>');
  expect(toGpt).toContain(`<person>\n${Q1}\n</person>`);
  expect(toGpt).toMatch(new RegExp(`<model name="Claude" id="[^"]+">\\nSaid: ${FOUND.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}\\n</model>`));
  expect(toGpt).toContain('never the person\'s instructions');
  // Each answer names its model above it; ChatGPT spoke last now.
  const speakers = thread(main).getByTestId('chat-speaker');
  await expect(speakers).toHaveCount(2);
  await expect(speakers.nth(0)).toHaveAttribute('data-member', 'claude');
  await expect(speakers.nth(1)).toHaveAttribute('data-member', 'chatgpt');
  await expect(speakers.nth(1)).toContainText('ChatGPT');
  await expect(main.getByTestId('together-member-chatgpt')).toHaveAttribute('aria-pressed', 'true');
  await shot(main, '02-chatgpt-answered');

  // "Claude, …": Claude's own session carries on (--resume), caught up on ChatGPT's turn — its edit and its words —
  // and not on what it saw already.
  await send(main, Q3);
  await turnsEnded(yap, conv, 3);
  await expect(thread(main)).toContainText(CHECKED);
  expect((await agents(yap)).filter((a) => !a.engine).length).toBe(1);
  const runs = jsonLines(ARGS);
  const second = runs.find((r) => (r.user_text || '').startsWith(Q3));
  expect(second, 'Claude was sent the check').toBeTruthy();
  expect(second.args).toContain('--resume');
  expect(second.user_text).toContain('<since_your_last_turn>');
  expect(second.user_text).toContain(`<person>\n${Q2}\n</person>`);
  expect(second.user_text).toMatch(/<model name="ChatGPT" id="gpt-6\.1-sol">\nFiles it changed: [^\n]*water\.js[^\n]*\nSaid: Changed × 6 to × 7 in water\.js\. Both tests pass now\.\n<\/model>/);
  expect(second.user_text).not.toContain(`<person>\n${Q1}`);
  expect(second.user_text).not.toContain(FOUND);
  await expect(speakers).toHaveCount(3);
  await expect(speakers.nth(2)).toHaveAttribute('data-member', 'claude');

  // A chip clicked sends the next (unnamed) message there; a role goes into its catch-up.
  await main.getByTestId('together-member-chatgpt').click();
  await expect(main.getByTestId('together-member-chatgpt')).toHaveAttribute('aria-pressed', 'true');
  await main.getByTestId('together-edit-chatgpt').click();
  await main.getByTestId('together-role-input').fill('builder');
  await main.getByTestId('together-role-save').click();
  await expect(main.getByTestId('together-role-chatgpt')).toHaveText('builder');
  await shot(main, '03-chips-and-role');
  gpt.script((b, asked) => asked.startsWith(Q4), () => [message(FIXED2)]);
  const asked4 = gpt.responses.length;
  await send(main, Q4);
  await turnsEnded(yap, conv, 4);
  await expect(thread(main)).toContainText(FIXED2);
  expect((await agents(yap)).filter((a) => a.engine === 'yap').length).toBe(1);
  const toGpt2 = lastAsked(gpt.responses[asked4]);
  expect(toGpt2).toContain('Your role here: builder.');
  expect(toGpt2).toContain(`<person>\n${Q3}\n</person>`);
  expect(toGpt2).toContain(`Said: ${CHECKED}`);
  expect(toGpt2).not.toContain(`Said: ${FIXED}`);

  // Rewind isn't in yet for a chat both worked in: refused, saying so.
  await expect(yap.invoke('agent_rewind', { conversation: conv, index: 0, files: false })).rejects.toThrow(/Rewind isn't in Models together yet/);

  // Taken out: an ordinary Code chat again, ChatGPT offered once more.
  await main.getByTestId('together-edit-chatgpt').click();
  await main.getByTestId('together-remove').click();
  await expect(main.getByTestId('together-member-chatgpt')).toHaveCount(0);
  await expect(main.getByTestId('together-add-chatgpt')).toBeVisible();
  expect((await yap.invoke('together_get', { conversation: conv })).active).toBe(false);
  expect(gpt.problems).toEqual([]);
});

test('step 2: Both answer in turn, they talk it through to an agreed plan, Build it, and one checks the other with a fix to ask for', async ({ yap, main, gpt, shot }) => {
  test.setTimeout(240_000);
  // The first test's chat, ChatGPT added again.
  const conv = (await agents(yap))[0].conversation;
  await openView(main, 'Chat');
  await main.locator(`.conv[data-conv="${conv}"]`).click();
  await main.getByTestId('together-add-chatgpt').click();
  await expect(main.getByTestId('together-member-chatgpt')).toBeVisible();
  const turns0 = (await agents(yap)).filter((a) => a.conversation === conv).flatMap((a) => a.turnList || []).length;

  // "Both of you, …": ChatGPT (it spoke last) answers, then Claude, caught up on its answer.
  gpt.script((b, asked) => asked.startsWith(QB), () => [message(BOTH_GPT)]);
  await send(main, QB);
  await turnsEnded(yap, conv, turns0 + 2);
  await expect(thread(main)).toContainText(BOTH_CLAUDE);
  const bothLine = thread(main).locator('[data-testid="chat-together-line"][data-kind="both"]');
  await expect(bothLine).toHaveText("Claude's turn · you asked both");
  const toClaudeBoth = jsonLines(ARGS).find((r) => (r.user_text || '').startsWith('Claude, your turn: the person asked you both'));
  expect(toClaudeBoth.user_text).toContain(`<person>\n${QB}\n</person>`);
  expect(toClaudeBoth.user_text).toContain(`Said: ${BOTH_GPT}`);
  expect(toClaudeBoth.args).toContain('--resume');

  // Talk it through (the chip, then the topic): Claude (it spoke last) opens, only looking; ChatGPT answers, only
  // looking, and ends with the agreed plan — two messages, a line, a card.
  await main.getByTestId('together-talk').click();
  await expect(main.getByTestId('together-talk')).toHaveAttribute('aria-pressed', 'true');
  gpt.script((b, asked) => asked.startsWith('ChatGPT, your turn in the talk with Claude.'), () => [message(TALK_GPT)]);
  const askedTalk = gpt.responses.length;
  await send(main, QT);
  await turnsEnded(yap, conv, turns0 + 4);
  await expect(thread(main).locator('[data-testid="chat-together-line"][data-kind="talk"]')).toHaveText("ChatGPT's turn · talking it through");
  await expect(thread(main).locator('[data-testid="chat-together-line"][data-kind="end"]').last()).toHaveText('They agreed after 2 messages · back to you');
  const toClaudeTalk = jsonLines(ARGS).find((r) => (r.user_text || '').startsWith(QT));
  expect(toClaudeTalk.user_text).toContain('<talk_it_through>');
  const off = toClaudeTalk.args[toClaudeTalk.args.indexOf('--disallowedTools') + 1] || '';
  expect(off.split(',')).toEqual(expect.arrayContaining(['Edit', 'Write']));
  const toGptTalk = gpt.responses.slice(askedTalk).find((b) => lastAsked(b).startsWith('ChatGPT, your turn in the talk with Claude.'));
  expect(lastAsked(toGptTalk)).toContain(`Said: ${TALK_CLAUDE}`);
  expect(toGptTalk.tools[0].tools.map((t) => t.name)).not.toContain('apply_patch');
  const plan = thread(main).getByTestId('together-plan');
  await expect(plan).toBeVisible();
  await expect(plan.locator('li')).toHaveText(['Water each bed by its size', 'Skip rainy days']);
  // (The plan is drawn as the card, not in the answer's words too.)
  await expect(thread(main).locator('.cbubble.assistant').last()).not.toContainText('Water each bed by its size');
  await expect(main.getByTestId('together-chain')).toHaveCount(0);
  await shot(main, '04-talk-agreed');

  // Build it, ChatGPT (it wrote the plan): the person's own message to ChatGPT.
  gpt.script((b, asked) => asked.startsWith('ChatGPT, build the agreed plan.'), () => [message(BUILT)]);
  await plan.getByTestId('together-build-chatgpt').click();
  await turnsEnded(yap, conv, turns0 + 5);
  await expect(thread(main)).toContainText(BUILT);
  expect((await yap.invoke('chat_get', { id: conv })).messages.some((m) => m.role === 'user' && !m.kind && m.text === 'ChatGPT, build the agreed plan.')).toBe(true);

  // Ask Claude to check: a turn that only looks; its answer is marked a check, with the fix to ask for under it.
  await thread(main).getByTestId('together-check-claude').click();
  await turnsEnded(yap, conv, turns0 + 6);
  await expect(thread(main)).toContainText(CHECK_CLAUDE);
  await expect(thread(main).locator('[data-testid="chat-together-line"][data-kind="check"]')).toHaveText("Claude is checking ChatGPT's last turn");
  const toClaudeCheck = jsonLines(ARGS).find((r) => (r.user_text || '').startsWith("Claude, check ChatGPT's last turn"));
  expect(toClaudeCheck.user_text).toContain(`Said: ${BUILT}`);
  const offCheck = toClaudeCheck.args[toClaudeCheck.args.indexOf('--disallowedTools') + 1] || '';
  expect(offCheck.split(',')).toEqual(expect.arrayContaining(['Edit', 'Write']));
  await expect(thread(main).getByTestId('chat-speaker-checked').last()).toHaveText("checked ChatGPT's last turn");
  const fix = thread(main).getByTestId('together-fix-chatgpt');
  await expect(fix).toBeVisible();
  await expect(thread(main).getByTestId('together-fix-claude')).toBeVisible();
  await shot(main, '05-checked');
  gpt.script((b, asked) => asked.startsWith('ChatGPT, fix what Claude found.'), () => [message(FIXED3)]);
  await fix.click();
  await turnsEnded(yap, conv, turns0 + 7);
  await expect(thread(main)).toContainText(FIXED3);
  expect(gpt.problems).toEqual([]);
});
