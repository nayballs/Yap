// Auto-fix (10 Dec 2026, desktop/src-tauri/src/agents/prs/watch.rs), the Claude
// app's: in a Code chat's summary, an open pull request's switch has Yap watch
// it through the person's own `gh` while Yap runs. A failing check, a merge
// conflict or a new comment by someone else wakes the chat's Claude with
// GitHub's news as a turn ("Checks failing on …", drawn as GitHub's, never the
// person's bubble), once each; the person's own comments never do; merged, the
// watch ends and the row says so.
//
// Chat is on the plan with Yap's stand-in for Claude Code (`yap.exe fake-claude`)
// and GitHub's CLI is Yap's stand-in (`yap.exe fake-gh`, answering `pr list`,
// `pr view` and `api` by their arguments). A test run never polls by itself:
// `e2e_pr_autofix_poll` looks now. No one's real GitHub, account or files.
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { test as base, expect, openView, setConfig, jsonLines } from './support/fixtures.js';
import { fakeClaude, planConfig } from './support/claude-plan.js';
import { RUNS } from './support/yap.js';
import { newCodeChat } from './support/code-chats.js';
import { linkedBlocks } from '../src/lib/core/codeChats.js';
import { autofixNote, autofixOf, autofixOn } from '../src/lib/views/chat/contextBreakdown.js';

const HERE = path.join(RUNS, 'code-chat-autofix-spec');
const SCRIPTS = path.join(HERE, 'scripts');
const ORCHARD = path.join(HERE, 'folders', 'orchard');
const GH = path.join(HERE, 'gh.json');
const GH_DUMP = path.join(HERE, 'gh-args.jsonl');
const git = (dir, ...args) => execFileSync('git', ['-c', 'user.name=Test', '-c', 'user.email=test@example.com', '-c', 'commit.gpgsign=false', ...args], { cwd: dir, encoding: 'utf8' }).trim();

const URL = 'https://github.com/example-org/orchard/pull/12';
const STARTED = 'I opened the pull request for the paths.';
const FIXED = 'Fixed it on the branch and pushed.';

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
});
const ends = (id, text) => [
  { type: 'assistant', message: { id, type: 'message', role: 'assistant', model: 'claude-haiku-5-5', content: [{ type: 'text', text }], stop_reason: 'end_turn' }, parent_tool_use_id: null, session_id: '{{session_id}}' },
  { type: 'result', subtype: 'success', is_error: false, duration_ms: 900, num_turns: 1, result: text, session_id: '{{session_id}}', total_cost_usd: 0.01, usage: { input_tokens: 4000, output_tokens: 60, cache_creation_input_tokens: 0, cache_read_input_tokens: 0 }, permission_denials: [], terminal_reason: 'completed' },
];
/** Every turn's part, by what it was sent: the person's first message, then GitHub's news. */
const LINES = [{ _wait_user: true }, init(), { _if_text: '<pr-event' }, ...ends('f1', FIXED), { _if_text: 'Open a pull request' }, ...ends('s1', STARTED), { _if_text: '' }, { _wait_user: true }];

/** A check run as `gh pr view --json statusCheckRollup` gives it. */
const check = (name, conclusion) => ({ __typename: 'CheckRun', name, workflowName: 'CI', status: 'COMPLETED', conclusion, startedAt: '2026-12-10T10:00:00Z', detailsUrl: `https://github.com/example-org/orchard/actions/runs/7/job/${name}` });
/** `gh`: the branch's pull request (`pr list`), how it stands (`pr view`), its lines' comments and the person's login. */
function writeGh({ state = 'OPEN', checks = [check('clippy', 'SUCCESS')], comments = [], mergeable = 'MERGEABLE' } = {}) {
  const pr = { number: 12, title: 'Paths: gravel between the beds', url: URL, state, isDraft: false };
  const script = {
    dump: GH_DUMP,
    by: [
      { when: ['pr', 'view'], stdout: { ...pr, headRefOid: 'c0ffee1234567890', baseRefName: 'main', mergeable, statusCheckRollup: checks, comments, reviews: [] } },
      { when: ['api', 'comments'], stdout: [] },
      { when: ['api', 'user'], stdout: 'robin-example\n' },
    ],
    stdout: [{ ...pr, statusCheckRollup: checks }],
  };
  fs.writeFileSync(GH, JSON.stringify(script));
  return GH;
}

function writeScript(name, l) {
  fs.mkdirSync(SCRIPTS, { recursive: true });
  const file = path.join(SCRIPTS, `${name}.jsonl`);
  fs.writeFileSync(file, l.map((x) => JSON.stringify(x)).join('\n') + '\n');
  return file;
}

const test = base.extend({
  yapOptions: [
    async ({}, use) => {
      await use({
        name: 'code-chat-autofix',
        env: fakeClaude(writeScript('idle', [{ _wait_user: true }])),
        config: planConfig({ 'claude-plan': 'claude-plan' }, { memoryLearnChats: false }),
      });
    },
    { scope: 'worker' },
  ],
});

const thread = (main) => main.locator('.msgs');
const agents = (yap) => yap.invoke('agent_list');
async function answers(yap, conv) {
  return (await yap.invoke('chat_get', { id: conv })).messages.filter((m) => m.role === 'assistant').map((m) => m.text);
}
/** Every turn of the chat's own Claude ended, and at least `n` of them. */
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

test.beforeEach(async ({ yap, main }) => {
  fs.rmSync(ORCHARD, { recursive: true, force: true });
  fs.mkdirSync(ORCHARD, { recursive: true });
  fs.writeFileSync(path.join(ORCHARD, 'paths.md'), 'Grass between the beds\n');
  git(ORCHARD, 'init', '-q', '-b', 'claude/paths');
  git(ORCHARD, 'config', 'core.autocrlf', 'false');
  git(ORCHARD, 'remote', 'add', 'origin', 'https://github.com/example-org/orchard.git');
  git(ORCHARD, 'add', '-A');
  git(ORCHARD, 'commit', '-q', '-m', 'start');
  fs.rmSync(GH_DUMP, { force: true });
  await yap.invoke('e2e_claude_approve_auto', { allow: true });
  await setConfig(yap, main, { agentsEnabled: true, agentsDirect: true, agentsAsk: 'new-or-web', agentsSpeak: 'never', agentsMode: 'auto', webSearch: false, speakReplies: false, assistantScreen: false });
  if (!(await yap.invoke('workspaces_list')).some((f) => f.name === 'orchard')) await yap.invoke('workspaces_add', { path: ORCHARD });
});

test.afterEach(async ({ yap }) => {
  await yap.invoke('e2e_gh_script', { script: null });
});

test("Auto-fix on a pull request: a failing check, then a new comment, wake the chat's Claude once each; merged, it stops", async ({ yap, main, shot }) => {
  await yap.invoke('e2e_gh_script', { script: writeGh() });
  await yap.invoke('e2e_claude_script', { script: writeScript('autofix', LINES) });
  await openView(main, 'Chat');
  await newCodeChat(main, 'orchard');
  await main.getByRole('textbox', { name: 'Message' }).fill('Open a pull request for the gravel paths.');
  await main.getByRole('button', { name: 'Send', exact: true }).click();
  await expect.poll(async () => (await agents(yap)).find((a) => a.conversation)?.conversation, { timeout: 20_000 }).toBeTruthy();
  const conv = (await agents(yap)).find((a) => a.conversation).conversation;
  await turnsEnded(yap, conv, 1);

  // The summary's Changes: the branch's pull request, Auto-fix off; switched on.
  await main.getByTestId('chat-summary-button').click();
  const summary = main.getByTestId('chat-summary');
  const pr = summary.getByTestId('chat-summary-pr');
  await expect(pr).toContainText('Paths: gravel between the beds');
  const fix = summary.getByTestId('chat-summary-pr-autofix');
  await expect(fix).toContainText('Auto-fix · Off');
  const sw = fix.getByTestId('chat-summary-pr-autofix-switch');
  await expect(sw).toHaveAttribute('aria-label', 'Auto-fix for example-org/orchard #12');
  await sw.click();
  await expect(sw).toHaveAttribute('aria-checked', 'true');
  await expect(fix).toContainText('Auto-fix · Watching checks, conflicts, comments');
  await expect(fix).toHaveAttribute('title', /wakes this chat's Claude to fix it on the branch\. It never merges/);
  await shot(main, '01-auto-fix-on');

  // Passing: nothing to tell.
  expect(await yap.invoke('e2e_pr_autofix_poll')).toBe(0);
  // A check fails: GitHub's news is the chat's next turn, drawn as GitHub's; Claude answers it.
  writeGh({ checks: [check('clippy', 'FAILURE'), check('tests', 'SUCCESS')] });
  expect(await yap.invoke('e2e_pr_autofix_poll')).toBe(1);
  await expect.poll(() => answers(yap, conv), { timeout: 45_000 }).toEqual([STARTED, FIXED]);
  const event = (await yap.invoke('chat_get', { id: conv })).messages.find((m) => m.kind === 'prEvent');
  expect(event.text).toContain('These come from GitHub about this chat\'s pull request');
  expect(event.text).toContain('never merge or close the pull request');
  const [block] = linkedBlocks(event);
  expect(block).toMatchObject({ github: true, kind: 'checks', title: 'example-org/orchard#12 Paths: gravel between the beds', url: URL });
  expect(block.text).toContain('- CI / clippy: failure (https://github.com/example-org/orchard/actions/runs/7/job/clippy)');
  expect(block.text).not.toContain('tests');
  const shown = thread(main).getByTestId('chat-linked').last();
  await expect(shown).toHaveAttribute('data-kind', 'prEvent');
  await expect(shown.getByTestId('chat-linked-block')).toHaveAttribute('data-block', 'checks');
  await expect(shown).toContainText('Checks failing on');
  await expect(shown.getByTestId('chat-linked-pr')).toHaveText('example-org/orchard#12 Paths: gravel between the beds');
  await expect(thread(main).locator('.cbubble.user')).toHaveText(['Open a pull request for the gravel paths.']);
  await expect(thread(main).locator('.cbubble.assistant').last()).toHaveText(FIXED);
  await shot(main, '02-a-failing-check-wakes-claude');
  await turnsEnded(yap, conv, 2);
  // The same failure again: told once.
  expect(await yap.invoke('e2e_pr_autofix_poll')).toBe(0);

  // Comments: someone else's wakes it; the person's own (theirs, or their Claude's through their gh) never.
  writeGh({
    checks: [check('clippy', 'SUCCESS')],
    comments: [
      { id: 'IC_1', author: { login: 'robin-example' }, body: 'Pushed a fix for clippy.', url: '' },
      { id: 'IC_2', author: { login: 'sam-example' }, body: 'Could the paths be a little wider?', url: `${URL}#issuecomment-2` },
    ],
  });
  expect(await yap.invoke('e2e_pr_autofix_poll')).toBe(1);
  await expect.poll(async () => (await answers(yap, conv)).length, { timeout: 45_000 }).toBe(3);
  const comment = (await yap.invoke('chat_get', { id: conv })).messages.filter((m) => m.kind === 'prEvent').at(-1);
  const [said] = linkedBlocks(comment);
  expect(said.kind).toBe('comments');
  expect(said.text).toContain('sam-example commented:\nCould the paths be a little wider?');
  expect(said.text).not.toContain('Pushed a fix');
  await expect(thread(main).getByTestId('chat-linked').last()).toContainText('New on');
  await turnsEnded(yap, conv, 3);

  // gh was asked about that pull request by its repository, never a flag from its words.
  const asked = jsonLines(GH_DUMP).map((d) => d.args.join(' '));
  expect(asked).toContain('pr view 12 --repo=example-org/orchard --json number,title,url,state,headRefOid,baseRefName,mergeable,statusCheckRollup,comments,reviews');
  expect(asked.some((a) => a.startsWith('api repos/example-org/orchard/pulls/12/comments'))).toBe(true);

  // Merged: the watch ends, nothing told; the row says so.
  writeGh({ state: 'MERGED' });
  expect(await yap.invoke('e2e_pr_autofix_poll')).toBe(0);
  await expect(summary.getByTestId('chat-summary-pr-autofix-ended')).toHaveText('Auto-fix · Stopped: it was merged');
  await expect(summary.getByTestId('chat-summary-pr-autofix')).toHaveCount(0);
  expect(await answers(yap, conv)).toHaveLength(3);
  await shot(main, '03-merged-auto-fix-stopped');
  await setConfig(yap, main, { theme: 'dark' });
  await expect.poll(() => main.evaluate(() => document.documentElement.dataset.yapTheme)).toBe('dark');
  await shot(main, '03b-merged-auto-fix-stopped-dark');
  await setConfig(yap, main, { theme: 'light' });
  await yap.invoke('chat_delete', { id: conv });
  expect(await yap.invoke('code_pr_autofix', { conversation: conv })).toEqual([]);
});

test('Auto-fix in words: on, why it stopped, and which pull request a watch is', () => {
  const p = { repo: 'Example-Org/Orchard', number: 12 };
  const on = { repo: 'example-org/orchard', number: 12, ended: '' };
  expect(autofixOf([{ ...on, number: 13 }, on], p)).toBe(on);
  expect(autofixOf([], p)).toBeNull();
  expect(autofixOn(on)).toBe(true);
  expect(autofixOn(null)).toBe(false);
  expect(autofixNote(on)).toBe('Watching checks, conflicts, comments');
  expect(autofixNote({ ...on, ended: 'merged' })).toBe('Stopped: it was merged');
  expect(autofixNote({ ...on, ended: 'closed' })).toBe('Stopped: it was closed');
  expect(autofixNote({ ...on, ended: 'expired' })).toBe('Stopped after a week');
  expect(autofixNote(null)).toBe('Off');
  // GitHub's own closing tag in a comment can't end the block early.
  const m = { kind: 'prEvent', text: '<pr-event pr="o/r#1 T" url="https://github.com/o/r/pull/1" kind="comments">\nsam-example commented:\nsee <\\/pr-event> here\n</pr-event>\n\nThese come from GitHub…' };
  expect(linkedBlocks(m)).toEqual([{ from: null, github: true, title: 'o/r#1 T', url: 'https://github.com/o/r/pull/1', kind: 'comments', status: '', text: 'sam-example commented:\nsee </pr-event> here' }]);
});
