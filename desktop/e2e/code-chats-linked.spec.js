// Code chats that work together (7 Dec 2026, desktop/src-tauri/src/agents/
// linked.rs), as the Claude app's sessions do (the maintainer: "So our chats on
// the side, can Claude interact with those i.e like you can with claude
// desktop?"). A Code chat's own Claude has four tools of Yap's:
//
// - start_chat: a side chat with a brief — a new Code chat under it in the
//   list, its own Claude working from the brief; started at once only when the
//   person asked this turn (a turn another chat began is refused: propose it),
//   else a card in the chat the person starts or dismisses.
// - Its reply goes back by itself: the side chat's final words are the next
//   turn of the chat that started it ("Reply from …"), which carries on.
// - list_chats, read_chat: the Code chats and one's conversation.
// - message_chat: words for another chat's Claude, its next turn; its answer
//   comes back the same way.
// - What another chat sent is drawn as theirs (views/chat/LinkedMessage.svelte),
//   never the person's bubble; a click on its chat's name opens it.
//
// Chat is on the plan with Yap's stand-in for Claude Code (`yap.exe fake-claude`,
// claude-plan.spec.js' way); one script plays every chat, each turn the part its
// message asks for (`_if_text`). No one's real Claude Code, account or files.
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { test as base, expect, openView, setConfig, jsonLines } from './support/fixtures.js';
import { fakeClaude, planConfig } from './support/claude-plan.js';
import { RUNS } from './support/yap.js';
import { newCodeChat } from './support/code-chats.js';
import { nestSideChats, withoutThreads, linkedBlocks, proposalsAt, groupByWorkspace } from '../src/lib/core/codeChats.js';
import { workSummary, stepKind } from '../src/lib/core/agents.js';
import { artifactsOf } from '../src/lib/core/threads.js';

const HERE = path.join(RUNS, 'code-chats-linked-spec');
const SCRIPTS = path.join(HERE, 'scripts');
const GARDEN = path.join(HERE, 'folders', 'garden-planner');
/** A workspace that's a Git repository: a side chat there gets a worktree and branch of its own. */
const ORCHARD = path.join(HERE, 'folders', 'orchard');
const git = (dir, ...args) => execFileSync('git', ['-c', 'user.name=Test', '-c', 'user.email=test@example.com', '-c', 'commit.gpgsign=false', ...args], { cwd: dir, encoding: 'utf8' }).trim();
const ARGS = path.join(HERE, 'args.jsonl');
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
/** A call to one of Yap's tools, answered as Claude Code hands it back, and what it gave appended to TOOLS. */
const call = (n, tool, args) => [
  said(`a${n}`, [{ type: 'tool_use', id: `toolu_${n}`, name: `mcp__yap__${tool}`, input: args }]),
  { _mcp: { tool, arguments: args, result_for: `toolu_${n}`, dump: TOOLS } },
];
/** Before a first message's words that pick its part: a chat's title is its first 50 characters, and a side chat's
 * brief names its starter by title, so the words that pick the starter's part stay out of it. */
const LEAD = 'When you have a moment and have looked round the garden: ';
/** A reply that ends the turn. */
const ends = (id, text) => [said(id, [{ type: 'text', text }], 'end_turn'), result(text)];

const SIDE = { title: 'Run the garden tests', brief: 'Run the garden tests and say how many pass.', propose: false };
const STARTED = 'I started a side chat for the tests.';
const SIDE_DONE = 'All 12 garden tests pass.';
const CARRIED_ON = 'The side chat says all 12 tests pass, so the beds are safe to change.';
const SUGGEST = { title: 'Tidy the readme', brief: 'Tidy the readme: one heading per bed.', propose: true };
const SUGGESTED = 'I suggested a side chat for the readme.';
const BEDS = 'There are 3 beds.';
const CARRIED_ON2 = 'The side chat counted 3 beds.';
const PANEL_REPLY = 'Got your reply from the thread.';

/** Every chat's part, by what its turn was sent. `child`: the side chat's id, once known (list, read, message). */
function lines(child = 0) {
  return [
    { _wait_user: true },
    { _dump_args: ARGS },
    init(),
    { _if_text: 'Start a side chat' },
    { _mcp: { list: true, dump: TOOLS } },
    ...call(1, 'start_chat', SIDE),
    ...ends('s1', STARTED),
    { _if_text: 'Suggest a side chat' },
    ...call(2, 'start_chat', SUGGEST),
    ...ends('s2', SUGGESTED),
    // The side chat: its brief. It may not start one itself (a turn another chat began), then it answers.
    { _if_text: '<chat-brief' },
    ...call(3, 'start_chat', { title: 'More', brief: 'Something else.', propose: false }),
    ...ends('b1', SIDE_DONE),
    // The chat that started it: its reply, as its next turn.
    { _if_text: 'kind="report"' },
    ...ends('r1', CARRIED_ON),
    { _if_text: 'List the chats' },
    ...call(4, 'list_chats', {}),
    ...call(5, 'read_chat', { chat: child }),
    ...call(6, 'message_chat', { chat: child, text: 'Also count the beds.' }),
    ...ends('l1', 'Sent it the question.'),
    // The side chat: a message from the chat that started it.
    { _if_text: 'kind="message"' },
    ...ends('m1', BEDS),
    // The side chat: the person's reply in its thread (the Threads panel).
    { _if_text: 'Reply from the panel' },
    // (It keeps a note in the workspace's memory, which its starter shares.)
    ...call(7, 'save_memory', { file: 'Garden tests', text: '# Garden tests\nAll 12 pass with npm test.', summary: 'How the garden tests run' }),
    ...call(8, 'read_memory', {}),
    ...ends('p1', PANEL_REPLY),
    { _if_text: '' },
    { _wait_user: true },
  ];
}
/** After the message: the reply that comes back is about the beds. */
function linesAfterMessage(child) {
  const l = lines(child);
  const at = l.findIndex((x) => x?._if_text === 'kind="report"');
  l.splice(at + 1, 2, ...ends('r2', CARRIED_ON2));
  return l;
}

function writeScript(name, l) {
  fs.mkdirSync(SCRIPTS, { recursive: true });
  const file = path.join(SCRIPTS, `${name}.jsonl`);
  fs.writeFileSync(file, l.map((x) => JSON.stringify(x)).join('\n') + '\n');
  return file;
}
const script = (yap, l, name) => yap.invoke('e2e_claude_script', { script: writeScript(name, l) });
const toolDumps = () => (fs.existsSync(TOOLS) ? jsonLines(TOOLS) : []);
const dumpOf = (tool) => toolDumps().filter((d) => d.tool === tool);
const textOf = (d) => d?.content?.map((c) => c.text || '').join('') ?? '';

const test = base.extend({
  yapOptions: [
    async ({}, use) => {
      await use({
        name: 'code-chats-linked',
        env: fakeClaude(writeScript('idle', [{ _wait_user: true }])),
        config: planConfig({ 'claude-plan': 'claude-plan' }, { memoryLearnChats: false }),
      });
    },
    { scope: 'worker' },
  ],
});

const thread = (main) => main.locator('.msgs');
const agents = (yap) => yap.invoke('agent_list');
const row = (main, id) => main.locator(`.conv[data-conv="${id}"]`);
const threadRow = (main, id) => main.getByTestId('chat-thread-row').and(main.locator(`[data-id="${id}"]`));
/** The Threads tab beside the chat (a thread just started may have opened it already). */
async function openThreads(main) {
  const panel = main.getByTestId('chat-threads');
  await expect(async () => {
    if (!(await panel.isVisible())) await main.getByTestId('chat-threads-button').click();
    await expect(panel).toBeVisible({ timeout: 1500 });
  }).toPass({ timeout: 15_000 });
}

async function send(main, text) {
  await main.getByRole('textbox', { name: 'Message' }).fill(text);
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
async function answers(yap, conv) {
  return (await yap.invoke('chat_get', { id: conv })).messages.filter((m) => m.role === 'assistant').map((m) => m.text);
}
async function sideChatOf(yap, parent) {
  await expect.poll(async () => Object.entries((await yap.invoke('code_chats_list')).startedBy || {}).find(([, by]) => by === parent)?.[0], { timeout: 20_000, message: 'a side chat' }).toBeTruthy();
  return Number(Object.entries((await yap.invoke('code_chats_list')).startedBy).find(([, by]) => by === parent)[0]);
}

test.beforeEach(async ({ yap, main }) => {
  fs.rmSync(GARDEN, { recursive: true, force: true });
  fs.mkdirSync(GARDEN, { recursive: true });
  fs.writeFileSync(path.join(GARDEN, 'notes.md'), 'Draft notes\n');
  fs.rmSync(ARGS, { force: true });
  fs.rmSync(TOOLS, { force: true });
  await yap.invoke('e2e_claude_approve_auto', { allow: true });
  await setConfig(yap, main, { agentsEnabled: true, agentsDirect: true, agentsAsk: 'new-or-web', agentsSpeak: 'never', agentsMode: 'auto', webSearch: false, speakReplies: false, assistantScreen: false });
  if (!(await yap.invoke('workspaces_list')).some((f) => f.name === 'garden-planner')) await yap.invoke('workspaces_add', { path: GARDEN });
});

test("a Code chat's Claude starts a side chat: a thread beside it, working from the brief, its reply the chat's next turn; then lists, reads and messages it", async ({ yap, main, shot }) => {
  await script(yap, lines(), 'start');
  await openView(main, 'Chat');
  await newCodeChat(main, 'garden-planner');
  await send(main, `${LEAD}Start a side chat to run the tests.`);
  await expect.poll(async () => (await agents(yap)).length, { timeout: 20_000 }).toBeGreaterThan(0);
  const parent = (await agents(yap))[0].conversation;

  // Its session was offered the four tools, allowed with no prompt; the side chat started.
  await expect.poll(() => dumpOf('start_chat').length, { timeout: 30_000 }).toBeGreaterThan(0);
  const listed = toolDumps().find((d) => d.tools);
  expect(listed.tools.map((t) => t.name)).toEqual(expect.arrayContaining(['list_chats', 'read_chat', 'start_chat', 'message_chat', 'read_memory', 'save_memory']));
  expect(listed.tools.filter((t) => /_chats?$/.test(t.name)).map((t) => [t.name, t.readOnlyHint])).toEqual(
    expect.arrayContaining([['list_chats', true], ['read_chat', true], ['start_chat', false], ['message_chat', false]]),
  );
  const allowed = jsonLines(ARGS)[0].args;
  expect(allowed[allowed.indexOf('--allowedTools') + 1].split(',')).toEqual(expect.arrayContaining(['mcp__yap__start_chat', 'mcp__yap__message_chat']));
  const [started] = dumpOf('start_chat');
  expect(started.isError).toBe(false);
  expect(textOf(started)).toMatch(/^Started side chat \d+ "Run the garden tests" in garden-planner\. It works in this chat's folder, where one Claude works at a time, so it starts once your turn ends/);
  const child = await sideChatOf(yap, parent);

  // One of its threads: in the Threads panel beside it, never in the list.
  await expect(row(main, child)).toHaveCount(0);
  await openThreads(main);
  await expect(threadRow(main, child)).toContainText('Run the garden tests');

  // The side chat works from the brief; it may not start one itself (its turn came from another chat).
  await turnsEnded(yap, child, 1);
  const refused = dumpOf('start_chat').find((d) => d.isError);
  expect(textOf(refused)).toContain('this turn came from another chat, not from the user. Propose it instead');
  expect(await answers(yap, child)).toEqual([SIDE_DONE]);
  const brief = (await yap.invoke('chat_get', { id: child })).messages[0];
  expect(brief.kind).toBe('chatBrief');
  expect(linkedBlocks(brief)).toEqual([{ from: parent, title: expect.any(String), kind: 'brief', status: '', text: SIDE.brief }]);

  // …and its reply is the parent's next turn, which carries on.
  await expect.poll(() => answers(yap, parent), { timeout: 45_000 }).toEqual([STARTED, CARRIED_ON]);
  const reply = thread(main).getByTestId('chat-linked').last();
  await expect(reply).toHaveAttribute('data-kind', 'chatEvent');
  // One of its threads: its result is one line that opens the thread; its report under "Report".
  await expect(reply.getByTestId('chat-linked-block')).toHaveAttribute('data-block', 'thread');
  await expect(reply.getByTestId('chat-linked-thread')).toHaveText('Run the garden tests');
  // (Its answer in a line under it until the report is opened.)
  await expect(reply.getByTestId('chat-linked-gist')).toHaveText(SIDE_DONE);
  await reply.getByTestId('chat-linked-more').click();
  await expect(reply.getByTestId('chat-linked-gist')).toHaveCount(0);
  await expect(reply).toContainText(SIDE_DONE);
  // (Never the person's bubble.)
  await expect(thread(main).locator('.cbubble.user')).toHaveText([`${LEAD}Start a side chat to run the tests.`]);
  await expect(thread(main).locator('.cbubble.assistant').last()).toHaveText(CARRIED_ON);
  await shot(main, '01-a-side-chat-and-its-reply');

  // Its line opens the thread beside the chat; Open as a chat shows it: the brief from the chat that started it, then
  // its answer.
  await reply.getByTestId('chat-linked-thread').click();
  await expect(main.getByTestId('chat-thread-title')).toHaveText('Run the garden tests');
  await main.getByTestId('chat-thread-more').click();
  await main.getByTestId('chat-thread-open').click();
  await expect(row(main, child)).toHaveClass(/active/);
  const shown = thread(main).getByTestId('chat-linked').first();
  await expect(shown).toHaveAttribute('data-kind', 'chatBrief');
  await expect(shown).toContainText('Brief from');
  await expect(shown).toContainText(SIDE.brief);
  await expect(thread(main).locator('.cbubble.assistant')).toHaveText([SIDE_DONE]);
  await shot(main, '02-the-side-chat-its-brief');

  // Back in the parent: it lists and reads the chats, and messages the side chat.
  await row(main, parent).click();
  await script(yap, linesAfterMessage(child), 'list-read-message');
  await send(main, 'List the chats, read the side one and ask it to count the beds.');
  await expect.poll(() => dumpOf('message_chat').length, { timeout: 30_000 }).toBe(1);
  const list = JSON.parse(textOf(dumpOf('list_chats')[0]));
  expect(list.chats[0]).toMatchObject({ id: parent, thisChat: true, workspace: 'garden-planner' });
  expect(list.chats.find((c) => c.id === child)).toMatchObject({ title: 'Run the garden tests', startedBy: parent, startedByThisChat: true });
  const read = textOf(dumpOf('read_chat')[0]);
  expect(read).toContain(`Chat ${child} "Run the garden tests" in garden-planner`);
  expect(read).toContain('started by this chat');
  expect(read).toContain(`Brief from another chat:\n[brief from chat ${parent}]\n${SIDE.brief}`);
  expect(read).toContain(`Claude:\n${SIDE_DONE}`);
  expect(textOf(dumpOf('message_chat')[0])).toMatch(/^Sent to chat \d+ "Run the garden tests"|is working: it gets your message when its turn ends/);

  // The side chat answers; its answer comes back to the parent, which carries on.
  await expect.poll(() => answers(yap, child), { timeout: 45_000 }).toEqual([SIDE_DONE, BEDS]);
  const asked = (await yap.invoke('chat_get', { id: child })).messages.find((m) => m.kind === 'chatEvent');
  expect(linkedBlocks(asked)).toEqual([{ from: parent, title: expect.any(String), kind: 'message', status: '', text: 'Also count the beds.' }]);
  await expect.poll(() => answers(yap, parent), { timeout: 45_000 }).toEqual([STARTED, CARRIED_ON, 'Sent it the question.', CARRIED_ON2]);
  const beds = thread(main).getByTestId('chat-linked').last();
  // (A thread's report: one line, its words under Report.)
  await expect(beds.getByTestId('chat-linked-thread')).toContainText('Run the garden tests');
  await beds.getByTestId('chat-linked-more').click();
  await expect(beds).toContainText(BEDS);
  // (Each turn's end has no line of its own once the page has its report: a reply is the message and the answer.)
  await expect(thread(main).getByTestId('chat-agent-report')).toHaveCount(0);
  // Its work in its own words, never "Read 2 files".
  await expect(thread(main)).toContainText('Looked at your Code chats, read a chat, messaged a chat');
  await shot(main, '03-its-answer-back');
  // In the dark theme too.
  await setConfig(yap, main, { theme: 'dark' });
  await expect.poll(() => main.evaluate(() => document.documentElement.dataset.yapTheme)).toBe('dark');
  await shot(main, '03b-its-answer-back-dark');
  await setConfig(yap, main, { theme: 'light' });
});

test('a side chat in a Git workspace works in a worktree and branch of its own beside its starter, and an unchanged one goes with it', async ({ yap, main, shot }) => {
  fs.rmSync(ORCHARD, { recursive: true, force: true });
  fs.mkdirSync(ORCHARD, { recursive: true });
  fs.writeFileSync(path.join(ORCHARD, 'trees.md'), 'Row 1: apples\n');
  git(ORCHARD, 'init', '-q', '-b', 'main');
  git(ORCHARD, 'config', 'core.autocrlf', 'false');
  git(ORCHARD, 'add', '-A');
  git(ORCHARD, 'commit', '-q', '-m', 'start');
  const start = git(ORCHARD, 'rev-parse', 'HEAD');
  if (!(await yap.invoke('workspaces_list')).some((f) => f.name === 'orchard')) await yap.invoke('workspaces_add', { path: ORCHARD });
  await script(yap, lines(), 'worktree');
  await openView(main, 'Chat');
  await newCodeChat(main, 'orchard');
  await send(main, `${LEAD}Start a side chat to run the tests.`);
  await expect.poll(() => dumpOf('start_chat').length, { timeout: 30_000 }).toBeGreaterThan(0);
  // (The chat in the orchard that no chat started.)
  const listing = await yap.invoke('code_chats_list');
  const parent = Number(Object.entries(listing.chats).find(([id, f]) => f.name === 'orchard' && !listing.startedBy[id])[0]);
  const [started] = dumpOf('start_chat');
  // Its own worktree and branch, cut from the commit the starter's folder is at: it runs alongside.
  const said = textOf(started);
  expect(said).toMatch(/^Started side chat \d+ "Run the garden tests" in orchard\. It works in a worktree of its own at .+ on branch claude\/run-the-garden-tests-[0-9a-f]{6}, cut from main at [0-9a-f]{8} \(your uncommitted changes aren't in it\), so it runs alongside you/);
  expect(said).not.toContain('starts once your turn ends');
  const branch = said.match(/on branch (claude\/[^,]+),/)[1];
  const tree = path.join(ORCHARD, '.claude', 'worktrees', branch.slice('claude/'.length));
  expect(said).toContain(start.slice(0, 8));
  const child = await sideChatOf(yap, parent);
  await turnsEnded(yap, child, 1);
  // Its Claude ran there, told so in its brief; the starter's ran in the workspace.
  const runs = jsonLines(ARGS);
  const sideRun = runs.find((r) => String(r.user_text).includes('<chat-brief'));
  expect(path.resolve(sideRun.cwd).toLowerCase()).toBe(path.resolve(tree).toLowerCase());
  expect(path.resolve(runs[0].cwd).toLowerCase()).toBe(path.resolve(ORCHARD).toLowerCase());
  // (Paths compared as Windows does: case aside.)
  expect(sideRun.user_text.toLowerCase()).toContain(`You work in a git worktree of your own at ${tree}, on branch ${branch} (cut from main at ${start.slice(0, 8)})`.toLowerCase());
  expect(git(tree, 'symbolic-ref', '--short', 'HEAD')).toBe(branch);
  expect(fs.readFileSync(path.join(tree, 'trees.md'), 'utf8')).toBe('Row 1: apples\n');
  // Kept out of the starter's checkout (this PC's own exclude, never the project's .gitignore).
  expect(git(ORCHARD, 'status', '--porcelain')).toBe('');
  expect(fs.existsSync(path.join(ORCHARD, '.gitignore'))).toBe(false);
  // Its report names the branch.
  await expect.poll(() => answers(yap, parent), { timeout: 45_000 }).toEqual([STARTED, CARRIED_ON]);
  const report = (await yap.invoke('chat_get', { id: parent })).messages.find((m) => m.kind === 'chatEvent');
  expect(linkedBlocks(report)[0].text.toLowerCase()).toBe(`${SIDE_DONE}\n\n(This chat's work is on branch ${branch}, in its own worktree at ${tree}.)`.toLowerCase());
  // One of its starter's threads, as any side chat: not in the list.
  await expect(row(main, child)).toHaveCount(0);
  await shot(main, '06-a-side-chat-in-its-own-worktree');
  // Nothing changed in it: deleted, its worktree and branch go too.
  await yap.invoke('chat_delete', { id: child });
  await expect.poll(() => fs.existsSync(tree), { timeout: 20_000, message: 'its worktree gone' }).toBe(false);
  expect(git(ORCHARD, 'branch', '--list', branch)).toBe('');
  await yap.invoke('chat_delete', { id: parent });
  await yap.invoke('workspaces_remove', { name: 'orchard' }).catch(() => {});
});

test("a side chat Claude suggests is a card: Start makes it under the chat, Dismiss puts it away", async ({ yap, main, shot }) => {
  await script(yap, lines(), 'suggest');
  await openView(main, 'Chat');
  await newCodeChat(main, 'garden-planner');
  await send(main, `${LEAD}Suggest a side chat for the readme.`);
  await expect.poll(async () => (await agents(yap)).length, { timeout: 20_000 }).toBeGreaterThan(0);
  const parent = (await agents(yap))[0].conversation;
  await turnsEnded(yap, parent, 1);
  expect(textOf(dumpOf('start_chat')[0])).toMatch(/^Proposed: a card in this chat offers "Tidy the readme" in garden-planner/);
  // Nothing started by itself: a card after the turn, under its answer.
  expect(Object.values((await yap.invoke('code_chats_list')).startedBy || {})).not.toContain(parent);
  const card = thread(main).getByTestId('chat-side-proposal');
  await expect(card).toHaveAttribute('data-state', 'proposed');
  await expect(card).toContainText('Suggested side chat');
  await expect(card).toContainText('Tidy the readme');
  await expect(card).toContainText(SUGGEST.brief);
  const below = await thread(main).evaluate((el) => {
    const answer = [...el.querySelectorAll('.cbubble.assistant')].at(-1);
    const c = el.querySelector('[data-testid="chat-side-proposal"]');
    return !!(answer && c && answer.compareDocumentPosition(c) & Node.DOCUMENT_POSITION_FOLLOWING);
  });
  expect(below).toBe(true);
  await expect(thread(main).getByTestId('chat-agent-report')).toHaveCount(0);
  await shot(main, '04-a-suggested-side-chat');
  await setConfig(yap, main, { theme: 'dark' });
  await expect.poll(() => main.evaluate(() => document.documentElement.dataset.yapTheme)).toBe('dark');
  await shot(main, '04b-a-suggested-side-chat-dark');
  await setConfig(yap, main, { theme: 'light' });

  // Start: the side chat under this one, shown, working from the brief.
  await card.getByTestId('chat-side-proposal-start').click();
  const child = await sideChatOf(yap, parent);
  await expect(row(main, child)).toHaveClass(/active/);
  await expect(row(main, child)).toHaveClass(/sidechat/);
  await expect(thread(main).getByTestId('chat-linked').first()).toContainText(SUGGEST.brief);
  await expect.poll(() => answers(yap, child), { timeout: 45_000 }).toEqual([SIDE_DONE]);
  // Its reply goes back to the chat that suggested it.
  await expect.poll(() => answers(yap, parent), { timeout: 45_000 }).toEqual([SUGGESTED, CARRIED_ON]);
  await row(main, parent).click();
  await expect(thread(main).getByTestId('chat-side-proposal')).toHaveAttribute('data-state', 'started');
  await thread(main).getByTestId('chat-side-proposal-open').click();
  await expect(row(main, child)).toHaveClass(/active/);

  // Another suggestion, dismissed: a quiet line, nothing started.
  await row(main, parent).click();
  await send(main, 'Suggest a side chat for the readme again.');
  // (The side chat's own refused try counts too: the parent's two, its one.)
  await expect.poll(() => dumpOf('start_chat').length, { timeout: 30_000 }).toBe(3);
  await turnsEnded(yap, parent, 3);
  const second = thread(main).getByTestId('chat-side-proposal').last();
  await expect(second).toHaveAttribute('data-state', 'proposed');
  await second.getByTestId('chat-side-proposal-dismiss').click();
  await expect(thread(main).getByTestId('chat-side-proposal').last()).toHaveAttribute('data-state', 'dismissed');
  await expect(thread(main).getByTestId('chat-side-proposal').last()).toHaveText('Suggested side chat dismissed: Tidy the readme');
  expect(Object.values((await yap.invoke('code_chats_list')).startedBy).filter((by) => by === parent)).toHaveLength(1);
  await shot(main, '05-dismissed');
});

test("a Code chat's threads: in the Threads panel by where each stands, one opened shows its conversation, takes a reply and is marked resolved", async ({ yap, main, shot }) => {
  // The workspace chat coordinates (on by default; off in the other specs): its own turns read only, its threads edit.
  await setConfig(yap, main, { agentsCoordinate: true });
  await script(yap, lines(), 'threads');
  await openView(main, 'Chat');
  await newCodeChat(main, 'garden-planner');
  await send(main, `${LEAD}Start a side chat to run the tests.`);
  await expect.poll(async () => (await agents(yap)).length, { timeout: 20_000 }).toBeGreaterThan(0);
  const parent = (await agents(yap))[0].conversation;
  const child = await sideChatOf(yap, parent);
  await turnsEnded(yap, child, 1);
  await expect.poll(() => answers(yap, parent), { timeout: 45_000 }).toEqual([STARTED, CARRIED_ON]);
  // The workspace chat's turns ran with the editing tools off (the brief, then the report); the thread's with them on.
  const off = (run) => (run.args.includes('--disallowedTools') ? run.args[run.args.indexOf('--disallowedTools') + 1].split(',') : []);
  const runs = jsonLines(ARGS);
  expect(runs.length).toBeGreaterThanOrEqual(3);
  expect(off(runs[0])).toEqual(expect.arrayContaining(['Edit', 'Write', 'MultiEdit']));
  expect(off(runs[1])).not.toContain('Edit');
  expect(off(runs[2])).toEqual(expect.arrayContaining(['Edit', 'Write']));

  // Its result in the workspace chat: one line that opens it in the Threads panel.
  await thread(main).getByTestId('chat-linked-thread').last().click();
  await expect(main.getByTestId('chat-thread-title')).toHaveText('Run the garden tests');
  await main.getByTestId('chat-thread-back').click();

  // Its turn over: Idle, its last words its row's line, its model named; never in the list.
  await openThreads(main);
  await expect(row(main, child)).toHaveCount(0);
  const idle = main.getByTestId('chat-threads-group').and(main.locator('[data-state="idle"]'));
  await expect(idle).toContainText('Idle · 1');
  await expect(idle.getByTestId('chat-thread-row')).toHaveAttribute('data-id', String(child));
  await expect(threadRow(main, child)).toContainText('Run the garden tests');
  await expect(threadRow(main, child)).toContainText(SIDE_DONE);
  await expect(threadRow(main, child).getByTestId('chat-thread-model')).not.toBeEmpty();
  const rows = await yap.invoke('code_threads_list', { conversation: parent });
  expect(rows).toEqual([expect.objectContaining({ id: child, title: 'Run the garden tests', state: 'idle', failed: false, engine: 'Claude', line: SIDE_DONE })]);
  // Search narrows them.
  await main.getByTestId('chat-threads-search').fill('readme');
  await expect(main.getByTestId('chat-threads-empty')).toHaveText('No threads match.');
  await main.getByTestId('chat-threads-search').fill('garden');
  await expect(threadRow(main, child)).toBeVisible();
  // The filter: one group only.
  await main.getByTestId('chat-threads-filter').click();
  await main.locator('[role="menuitemradio"][data-state="working"]').click();
  await expect(main.getByTestId('chat-threads-empty')).toHaveText('No threads match.');
  await main.getByTestId('chat-threads-filter').click();
  await main.locator('[role="menuitemradio"][data-state="all"]').click();
  await expect(threadRow(main, child)).toBeVisible();
  await shot(main, '07-the-threads-panel');

  // Opened: the brief from the workspace chat as a bubble, its answer as text.
  await threadRow(main, child).click();
  await expect(main.getByTestId('chat-thread-title')).toHaveText('Run the garden tests');
  await expect(main.getByTestId('chat-thread-bubble').first()).toContainText(SIDE.brief);
  await expect(main.getByTestId('chat-threads')).toContainText('From the workspace chat');
  await expect(main.getByTestId('chat-thread-said').first()).toContainText(SIDE_DONE);
  await expect(main.getByTestId('chat-thread-chip')).not.toBeEmpty();
  // Idle: ↑ (■ only while it works), the mic beside it; a dictation with the box focused lands in it, not in Chat's box.
  await expect(main.getByTestId('chat-thread-stop')).toHaveCount(0);
  await expect(main.getByTestId('chat-thread-mic')).toBeVisible();
  await main.getByTestId('chat-thread-reply').focus();
  await yap.invoke('e2e_chat_dictation', { text: 'Dictated into the thread' });
  await expect(main.getByTestId('chat-thread-reply')).toHaveValue(/Dictated into the thread/);
  await expect(main.getByRole('textbox', { name: 'Message' })).not.toHaveValue(/Dictated into the thread/);

  // The box's + (as the Claude app's thread box): Add files or photos, Slash commands, Connectors ›, Work in a local
  // folder ›. Add files attaches one to the reply (Ctrl+U too); Slash commands puts "/" in the box, its list open.
  await main.getByTestId('chat-thread-plus').click();
  // The top level only: the pointer resting on the last item can open its submenu (its Add folder… row).
  await expect(main.locator('[data-context-menu]').first().locator(':scope > [role="menuitem"]')).toHaveText([/^Add files or photos\s*Ctrl\+U$/, 'Slash commands', 'Connectors', 'Work in a local folder']);
  await main.getByRole('menuitem', { name: 'Slash commands' }).click();
  await expect(main.getByTestId('chat-thread-reply')).toHaveValue(/^\//);
  await main.getByTestId('chat-thread-reply').fill('');
  const note = path.join(HERE, 'bed-notes.txt');
  fs.writeFileSync(note, 'North bed: carrots. South bed: beans.\n');
  await main.evaluate((p) => (window.__yapTestPickFiles = async () => [p]), note);
  await main.getByTestId('chat-thread-plus').click();
  await main.getByRole('menuitem', { name: 'Add files or photos' }).click();
  await expect(main.getByTestId('chat-thread-attached').getByTestId('chat-file-chip')).toContainText('bed-notes.txt');
  await main.evaluate(() => delete window.__yapTestPickFiles);

  // Reply in thread: the person's own words (and the file), its Claude's next turn; the workspace chat isn't woken.
  await main.getByTestId('chat-thread-reply').fill('Reply from the panel: thanks.');
  await main.getByTestId('chat-thread-send').click();
  await expect(main.getByTestId('chat-thread-attached')).toHaveCount(0);
  await expect.poll(() => answers(yap, child), { timeout: 45_000 }).toEqual([SIDE_DONE, PANEL_REPLY]);
  const asked = (await yap.invoke('chat_get', { id: child })).messages.filter((m) => m.role === 'user' && !m.kind);
  expect(asked.map((m) => m.text)).toEqual(['Reply from the panel: thanks.']);
  expect(asked[0].attachments.map((f) => f.name)).toEqual(['bed-notes.txt']);
  // The workspace's memory: saved by the thread, its index listing it.
  expect(textOf(dumpOf('save_memory')[0])).toBe("Saved garden-tests.md in this workspace's memory.");
  expect(textOf(dumpOf('read_memory')[0])).toContain('- [garden-tests.md](garden-tests.md): How the garden tests run');
  await expect(main.getByTestId('chat-thread-said').last()).toContainText(PANEL_REPLY);
  await expect(main.getByTestId('chat-thread-bubble').last()).toHaveText('Reply from the panel: thanks.');
  await shot(main, '08-a-thread-opened');
  expect(await answers(yap, parent)).toEqual([STARTED, CARRIED_ON]);

  // Mark resolved: under Resolved; Reopen takes it back.
  await main.getByTestId('chat-thread-more').click();
  await main.getByTestId('chat-thread-resolve').click();
  await expect.poll(async () => (await yap.invoke('code_threads_list', { conversation: parent }))[0]?.state).toBe('done');
  await main.getByTestId('chat-thread-back').click();
  await expect(main.getByTestId('chat-threads-group').and(main.locator('[data-state="done"]'))).toContainText('Resolved · 1');
  await threadRow(main, child).click();
  await main.getByTestId('chat-thread-more').click();
  await main.getByTestId('chat-thread-reopen').click();
  await expect.poll(async () => (await yap.invoke('code_threads_list', { conversation: parent }))[0]?.state).toBe('idle');

  // The workspace's memory, from the panel: the thread's file listed, read, edited by the person, taken out.
  await main.getByTestId('chat-thread-back').click();
  await main.getByTestId('chat-threads-memory').click();
  const memFile = main.getByTestId('chat-memory-file').and(main.locator('[data-file="garden-tests.md"]'));
  await expect(memFile).toContainText('How the garden tests run');
  await memFile.click();
  await expect(main.getByTestId('chat-memory-text')).not.toHaveValue('');
  await main.getByTestId('chat-memory-text').fill('# Garden tests\nRun them with npm test, never in parallel.');
  await main.getByTestId('chat-memory-save').click();
  await expect(main.getByTestId('chat-memory')).toContainText("Saved garden-tests.md in this workspace's memory.");
  expect(await yap.invoke('code_memory_read', { conversation: parent, file: 'garden-tests.md' })).toContain('never in parallel');
  await main.getByTestId('chat-memory-delete').click();
  await main.getByTestId('chat-memory-delete').click();
  await expect(main.getByTestId('chat-memory-empty')).toBeVisible();
  expect(await yap.invoke('code_memory_list', { conversation: parent })).toEqual([]);
  await main.getByTestId('chat-memory-back').click();
  await threadRow(main, child).click();

  // **The Context tab** beside Threads (the Claude app's): the workspace as its linked folder, its files, and its
  // Instructions (its CLAUDE.md), edited here and saved there; search filters the files.
  const ctxTab = main.getByTestId('chat-context');
  await main.getByTestId('chat-panel-tab').filter({ hasText: 'Context' }).click();
  await expect(ctxTab.getByTestId('chat-context-workspace')).toContainText('garden-planner');
  await expect(ctxTab.getByTestId('chat-context-workspace')).toContainText('Linked folder');
  await expect(ctxTab.getByTestId('chat-context-row').and(main.locator('[data-name="notes.md"]'))).toContainText('MD file');
  await expect(ctxTab.getByTestId('chat-context-instructions')).toContainText('Tell Claude how to work in this project.');
  await ctxTab.getByTestId('chat-context-instructions').click();
  await ctxTab.getByTestId('chat-context-instructions-text').fill('# Garden planner\nRun npm test, never in parallel.\n');
  await ctxTab.getByTestId('chat-context-instructions-save').click();
  await expect(ctxTab.getByTestId('chat-context-instructions')).toContainText('Garden planner');
  expect(fs.readFileSync(path.join(GARDEN, 'CLAUDE.md'), 'utf8')).toBe('# Garden planner\nRun npm test, never in parallel.\n');
  await ctxTab.getByTestId('chat-context-search').click();
  await ctxTab.getByTestId('chat-context-query').fill('no such file');
  await expect(ctxTab.getByTestId('chat-context-none')).toHaveText('No files match.');
  await ctxTab.getByTestId('chat-context-query').fill('notes');
  await expect(ctxTab.getByTestId('chat-context-row').first()).toHaveAttribute('data-name', 'notes.md');
  await ctxTab.getByTestId('chat-context-search').click();
  await ctxTab.getByTestId('chat-context-workspace').click();
  await expect.poll(() => yap.invoke('e2e_opened_urls')).toContainEqual('context-open:');
  await shot(main, '09-the-context-tab');
  fs.rmSync(path.join(GARDEN, 'CLAUDE.md'), { force: true });
  await main.getByTestId('chat-panel-tab').filter({ hasText: 'Threads' }).click();
  await expect(main.getByTestId('chat-thread-title')).toHaveText('Run the garden tests');

  // Open as a chat: the thread shows as its own chat, under its starter in the list while it does.
  await main.getByTestId('chat-thread-more').click();
  await main.getByTestId('chat-thread-open').click();
  await expect(row(main, child)).toHaveClass(/active/);
  await expect(row(main, child)).toHaveAttribute('data-side', String(parent));
});

test('core/codeChats.js: side chats nest under their starter, their words read back, a card goes after its turn', () => {
  // Newest first, each side chat after the chat that started it (deeper a level each), one whose starter isn't there
  // where it was.
  const nested = nestSideChats([{ id: 5 }, { id: 4 }, { id: 3 }, { id: 2 }, { id: 9 }], { 4: 2, 5: 4, 9: 77 });
  expect(nested).toEqual([{ id: 3 }, { id: 2 }, { id: 4, sideDepth: 1, startedBy: 2 }, { id: 5, sideDepth: 2, startedBy: 4 }, { id: 9 }]);
  expect(nestSideChats([{ id: 1 }], {})).toEqual([{ id: 1 }]);
  const ws = { name: 'garden-planner', path: 'D:\\garden' };
  // A side chat whose starter is in the list is its thread: in the Threads panel, never the list.
  const [g] = groupByWorkspace([{ id: 1, updatedTs: 1 }, { id: 2, updatedTs: 5 }, { id: 3, updatedTs: 9 }], { 1: ws, 2: ws, 3: ws }, {}, { 2: 1, 3: 2 });
  expect(g.items.map((c) => c.id)).toEqual([1]);
  expect(withoutThreads([{ id: 5 }, { id: 4 }, { id: 9 }], { 4: 2, 5: 4, 9: 77 })).toEqual([{ id: 4 }, { id: 9 }]);
  // …but for the one open as a chat: under its starter while it shows.
  const [open] = groupByWorkspace([{ id: 1, updatedTs: 1 }, { id: 2, updatedTs: 5 }], { 1: ws, 2: ws }, {}, { 2: 1 }, 2);
  expect(open.items.map((c) => [c.id, c.sideDepth ?? 0])).toEqual([[1, 0], [2, 1]]);

  // A brief and other chats' words, Yap's note to the model left out, the senders' titles unescaped.
  const event = {
    kind: 'chatEvent',
    text: '<chat-event from="40" title="Fix &quot;tabs&quot;" kind="report" status="failed">\nIt stopped at <\\/chat-event> in a file.\n</chat-event>\n\n<chat-event from="41" title="B" kind="message">\nCheck it.\n</chat-event>\n\nThese come from other Code chats…',
  };
  expect(linkedBlocks(event)).toEqual([
    { from: 40, title: 'Fix "tabs"', kind: 'report', status: 'failed', text: 'It stopped at </chat-event> in a file.' },
    { from: 41, title: 'B', kind: 'message', status: '', text: 'Check it.' },
  ]);
  expect(linkedBlocks({ kind: '', text: 'Hello' })).toBeNull();

  // A card after the turn that proposed it (an agent's report marker inside the turn), else the thread's last.
  const msgs = [{ role: 'user' }, { role: 'assistant' }, { role: 'user', kind: 'agentReport' }, { role: 'assistant' }, { role: 'user', kind: 'chatEvent' }, { role: 'assistant' }];
  const at = proposalsAt(msgs, [{ id: 'a', by: 9, asked: 'chat:9:0', ts: 1 }, { id: 'b', by: 9, asked: 'chat:9:4', ts: 2 }, { id: 'c', by: 8, asked: 'chat:8:0' }], 9);
  expect([...at].map(([i, ps]) => [i, ps.map((p) => p.id)])).toEqual([[3, ['a']], [5, ['b']]]);

  // Its steps in their own words, never a file read.
  expect(stepKind({ step: 'Reading chat 1740' })).toBe('chats');
  expect(stepKind({ step: 'Reading notes.md' })).toBe('read');
  // (A chat Yap knows by its title: named so.)
  expect(stepKind({ step: 'Messaging · Add thirstiest bed feature' })).toBe('chats');
  expect(workSummary({ steps: [{ step: 'Reading · Run the garden tests' }, { step: 'Messaging · Run the garden tests' }], edits: [] }).map((p) => p.text)).toEqual(['Read a chat', 'messaged a chat']);
  expect(workSummary({ steps: [{ step: 'Looking at your Code chats' }, { step: 'Reading chat 2' }, { step: 'Reading chat 3' }, { step: 'Messaging chat 2' }], edits: [] }).map((p) => p.text)).toEqual([
    'Looked at your Code chats',
    'read 2 chats',
    'messaged a chat',
  ]);
  expect(workSummary({ steps: [{ step: 'Starting a side chat · Run the tests' }], edits: [] })).toEqual([{ text: 'Started a side chat · Run the tests' }]);
});

test("core/threads.js: a thread's artifacts strip, one chip a kind, named alone or counted", () => {
  const doc = (id, name) => ({ key: `doc:${id}`, kind: 'doc', name, id });
  const pic = (id) => ({ key: `shared:${id}`, kind: 'shared', name: `bed-${id}.png`, picture: true, item: { id } });
  expect(artifactsOf([])).toEqual([]);
  expect(artifactsOf(null)).toEqual([]);
  // One document: named. (A changed file or a shared file that isn't a picture isn't on the strip.)
  const one = artifactsOf([doc(1, 'Watering plan'), { key: 'changed:a', kind: 'changed', name: 'a.js' }, { key: 'shared:x', kind: 'shared', name: 'notes.txt', picture: false }]);
  expect(one.map((g) => [g.kind, g.words, g.items.length])).toEqual([['doc', 'Watering plan', 1]]);
  // Several: counted, pages with documents; pictures after.
  const many = artifactsOf([{ key: 'page:p', kind: 'page', name: 'Bed map', page: { id: 'p' } }, doc(1, 'Watering plan'), pic(1), pic(2), pic(3)]);
  expect(many.map((g) => [g.kind, g.words, g.items.length])).toEqual([
    ['doc', '2 documents', 2],
    ['image', '3 images', 3],
  ]);
  expect(artifactsOf([pic(1)])[0].words).toBe('1 image');
});
