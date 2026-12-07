// A question asked out loud from another app, on the Claude plan (7 Dec 2026,
// chat/turn/plan.rs `lean_turn`, claude_plan/sessions.rs `lean_slot`). Measured
// on the maintainer's own transcripts: a spoken question to a long Code chat went
// to the conversation's own Claude Code session, which holds the whole chat
// (800K tokens and more), and read all of it again — 2.4 times a typed turn's
// cost, for no work. Now it gets a lean session of its own:
//
// - a new process beside the conversation's (its warm one left as it is), never
//   resuming its session nor saved (`--no-session-persistence`), the chat's
//   latest messages going in first as the Voice Assistant's history;
// - the next spoken question, nothing between, carries on in it (no history
//   again); anything typed between: a new one;
// - the conversation's own session stays the conversation's (claude_sessions.json),
//   and a typed question after it hears of the spoken ones as the chat so far.
//
// Asked with Chat in view, or from a paired phone, it's the conversation's session
// as before (plan.rs' unit test has the rule). A stand-in plays Claude Code
// (`yap.exe fake-claude`); no real Claude Code or account.
import fs from 'node:fs';
import path from 'node:path';
import { test as base, expect, openView, jsonLines } from './support/fixtures.js';
import { fakeClaude, planConfig } from './support/claude-plan.js';
import { RUNS } from './support/yap.js';

const HERE = path.join(RUNS, 'claude-plan-spoken-spec');
const ARGS = path.join(HERE, 'args.jsonl');

const init = () => ({ type: 'system', subtype: 'init', cwd: '{{cwd}}', session_id: '{{session_id}}', tools: ['WebFetch', 'WebSearch'], mcp_servers: [{ name: 'yap', status: 'connected' }], model: 'claude-haiku-5-5', permissionMode: 'dontAsk', apiKeySource: 'none', claude_code_version: '2.1.296', capabilities: ['interrupt_receipt_v1'] });
const answer = (n) => [
  { _wait_user: true },
  { _dump_args: ARGS },
  init(),
  { type: 'assistant', message: { id: `msg_${n}`, type: 'message', role: 'assistant', model: 'claude-haiku-5-5', content: [{ type: 'text', text: `Answer ${n}.` }], stop_reason: 'end_turn' }, parent_tool_use_id: null, session_id: '{{session_id}}' },
  { type: 'result', subtype: 'success', is_error: false, duration_ms: 300, num_turns: 1, result: `Answer ${n}.`, session_id: '{{session_id}}', total_cost_usd: 0.001, usage: { input_tokens: 900, output_tokens: 4, cache_creation_input_tokens: 0, cache_read_input_tokens: 0 }, permission_denials: [], terminal_reason: 'completed' },
];
/** Each process answers its questions in turn ("Answer 1.", "Answer 2." …), each turn's launch and words dumped. */
const SCRIPT = [1, 2, 3, 4, 5].flatMap(answer).concat([{ _wait_user: true }]);

function writeScript() {
  fs.mkdirSync(HERE, { recursive: true });
  const file = path.join(HERE, 'plan.jsonl');
  fs.writeFileSync(file, SCRIPT.map((l) => JSON.stringify(l)).join('\n') + '\n');
  return file;
}

const test = base.extend({
  yapOptions: [
    async ({}, use) => {
      await use({ name: 'claude-plan-spoken', env: fakeClaude(writeScript()), config: planConfig({ 'claude-plan': 'claude-plan' }, { memoryLearnChats: false, speakReplies: false, webSearch: false }) });
    },
    { scope: 'worker' },
  ],
});

const box = (main) => main.getByRole('textbox', { name: 'Message' });
const turns = () => (fs.existsSync(ARGS) ? jsonLines(ARGS) : []);
const flag = (args, name) => {
  const i = args.indexOf(name);
  return i >= 0 ? args[i + 1] : undefined;
};
async function send(main, text) {
  await box(main).fill(text);
  await main.getByRole('button', { name: 'Send', exact: true }).click();
}
async function answered(yap, id, n) {
  await expect.poll(async () => (await yap.invoke('chat_get', { id })).messages.filter((m) => m.role === 'assistant').length, { timeout: 30_000, message: `${n} answers` }).toBe(n);
}

test('asked out loud from another app: a lean session beside the chat’s own, its latest messages only; the chat’s own session untouched', async ({ yap, main }) => {
  fs.rmSync(ARGS, { force: true });
  await openView(main, 'Chat');
  await main.getByRole('button', { name: 'New chat' }).click();
  // Two typed questions: the conversation's own session, one process.
  await send(main, 'The garden has three beds: north, south and west. Remember the north one gets the most sun.');
  await expect.poll(() => turns().length, { timeout: 30_000 }).toBe(1);
  const id = (await yap.invoke('chats_list')).find((c) => c.title.startsWith('The garden has three beds')).id;
  await answered(yap, id, 1);
  await send(main, 'What should go in the north bed?');
  await answered(yap, id, 2);
  const [typed1, typed2] = turns();
  expect(typed2.pid).toBe(typed1.pid);
  const own = flag(typed1.args, '--session-id');
  expect(own).toBeTruthy();
  expect(yap.readJson('claude_sessions.json').conversations[String(id)].session).toBe(own);

  // Asked out loud from another app (Yap's window not in front): a process of its own, never
  // resuming the chat's session nor saved, the chat's latest messages first.
  await yap.invoke('e2e_focus', { focused: false });
  await yap.invoke('e2e_assistant_ask', { text: 'When should I water it?', listenMs: 0 });
  await answered(yap, id, 3);
  const spoken1 = turns()[2];
  expect(spoken1.pid).not.toBe(typed1.pid);
  expect(spoken1.args).toContain('--no-session-persistence');
  expect(spoken1.args).not.toContain('--resume');
  expect(flag(spoken1.args, '--session-id')).not.toBe(own);
  expect(spoken1.user_text).toContain('<earlier_in_this_chat>');
  expect(spoken1.user_text).toContain('What should go in the north bed?');
  expect(spoken1.user_text).toContain('When should I water it?');
  // The chat's own session is still the chat's.
  expect(yap.readJson('claude_sessions.json').conversations[String(id)].session).toBe(own);

  // The next one, nothing between: the same lean process carries on, nothing of the chat again.
  await yap.invoke('e2e_assistant_ask', { text: 'And in a heatwave?', listenMs: 0 });
  await answered(yap, id, 4);
  const spoken2 = turns()[3];
  expect(spoken2.pid).toBe(spoken1.pid);
  expect(spoken2.user_text).not.toContain('<earlier_in_this_chat>');
  expect(spoken2.user_text).toContain('And in a heatwave?');

  await yap.invoke('e2e_focus', { focused: true });
  // Typed again: the chat's own session (its warm process), told what it missed — the spoken questions and answers.
  await send(main, 'Thanks. What about the west bed?');
  await answered(yap, id, 5);
  const typed3 = turns()[4];
  expect(typed3.pid).toBe(typed1.pid);
  expect(typed3.user_text).toContain('<earlier_in_this_chat>');
  expect(typed3.user_text).toContain('When should I water it?');
  expect(typed3.user_text).toContain('And in a heatwave?');
  expect(yap.readJson('claude_sessions.json').conversations[String(id)].session).toBe(own);
});
