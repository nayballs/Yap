// A Code chat that works directly (11 Nov 2026, desktop/src-tauri/src/agents/
// direct.rs), as Claude Code's own app does: on the person's Claude plan,
// what they type in a Code chat goes straight to the chat's Claude Code
// session in its workspace — their words its brief, each later message its
// next turn — with no model of Chat's in between. Before, Chat couldn't
// touch files: it worded every request into a brief for an agent ("On it:
// I've sent an agent…") and told what came of it second-hand.
//
// - The first message: a session with it as its brief, on the chat's own
//   model, at the chat's Mode; its words and steps show under the message
//   (views/chat/AgentWork.svelte), and its final words are the chat's answer
//   as they are (chat/turn/report.rs `own_words`). No "On it" bubble.
// - The next message: the same session's next turn, on `--resume`.
// - A message while it works: handed to it at once, the same turn.
// - A message with a screenshot (12 Nov 2026): straight to its session too,
//   the picture with its words, as Claude Code's own app sends a pasted
//   one — the first message, the next one (that turn's own picture only),
//   and a note while it works. Before, a screenshot made the message
//   Chat's own business: Chat's model read it and sent an agent. Each is
//   also a file in the chat's own folder (18 Nov 2026, agents/shots.rs),
//   given to the run with --add-dir and named after the words, so Claude
//   can hand it to a helper; deleted with the chat.
// - Its words as it writes them (12 Nov 2026): the message being written is
//   the last paragraph of its work, growing; whole, it's the line that was
//   coming (or the chat's answer). Never a line of its log.
// - Claude Code's own question (AskUserQuestion, 12 Nov 2026) is a card in
//   the thread: its options as buttons (one question with one answer is
//   answered by the click), several questions sent together, the person's
//   own words, or "Let it decide". The stand-in asks the run's permission
//   prompt as Claude Code does (`_mcp approve`) and its answer is read back
//   from a file. Before, every question was refused at once.
// - Asked out loud with the Code chat in view (the Voice Assistant, 12 Nov
//   2026): straight to its session too; its answer is read aloud when it's
//   done, and nothing is said before it. Before, a spoken question was
//   handed over by Chat's model.
// - A plain reply is a plain reply (12 Nov 2026, the maintainer, on a spoken
//   "just testing": "it always said On it, then would send an agent to do
//   something then report back"): Claude Code gets the person's words as
//   they are (no "finish with a summary" line of Yap's), and a turn that
//   ended with nothing to report has no line of its own and no "Agent
//   done" line in the thread: the message, then the answer.
// - Its session reads Yap's own data (12 Nov 2026): meetings, notes, tasks
//   and the calendar over Yap's endpoint, allowed with no prompt — never
//   Yap's memory. (An agent Chat sent out has none: agents-turns.spec.js.)
// - "Work directly in Code chats" off: nothing goes to a session by itself
//   (Chat's model answers; plan-agents.spec.js covers its hand-off).
//
// Chat is on the plan with Yap's stand-in for Claude Code (claude-plan.spec.js'
// way: `yap.exe fake-claude <script>`, switched per turn with
// `e2e_claude_script`); the workspace is in this run's own folder. No one's
// real Claude Code, account or files.
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import { test as base, expect, openView, setConfig, jsonLines } from './support/fixtures.js';
import { fakeClaude, planConfig } from './support/claude-plan.js';
import { RUNS } from './support/yap.js';
import { newCodeChat, toSide } from './support/code-chats.js';
import { writePng } from './support/png.js';
import { startMcp } from './support/mcp-client.js';
import { startFakeWeb, FORT_JOY_URL, LEVELING_URL, BASKET_URL, BASKET_APP } from './support/fake-web.js';
import { workingDirectly, worksDirectly, turnEnd, answeredAfter, plainReply, directLine, plainReport, runningLine, turnParts, notesAfter, workOf, turnPictures, todosIn, lastRead, cardPart, thoughtFor } from '../src/lib/core/agents.js';
import { messageTurn, draftOf, directReport, turnChanges, changesTitle, timelineOf, hunkRows, unmodifiedLines } from '../src/lib/core/agents.js';
import { picturesOnly } from '../src/lib/views/chat/shares.js';
import { panelRows, panelGroups, panelTotals } from '../src/lib/core/agentPanel.js';
import { workingLine } from '../src/lib/core/working.js';
import { sayingOver, questionAnswers, questionsAnswered } from '../src/lib/core/agentNow.js';
import { mentionAt, withMention, mentionParts, mentionedPaths, written } from '../src/lib/views/chat/chatMentions.js';

const HERE = path.join(RUNS, 'agents-direct-spec');
const SCRIPTS = path.join(HERE, 'scripts');
const GARDEN = path.join(HERE, 'folders', 'garden-planner');
const ARGS = path.join(HERE, 'args.jsonl');
const ANSWERS = path.join(HERE, 'answers.jsonl');
const TOOLS = path.join(HERE, 'tools.jsonl');

const DONE1 = 'Done. notes.md has a watering schedule now.';
const DONE2 = 'Done. There is a minimap button for the beds.';
const NOTES0 = 'Draft notes\n';
const NOTES1 = 'Draft notes\nWatering: twice a week\n';
const MINIMAP = 'export const minimap = true;\n';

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
const said = (id, content, stop = 'tool_use') => ({
  type: 'assistant',
  message: { id, type: 'message', role: 'assistant', model: 'claude-haiku-5-5', content, stop_reason: stop },
  parent_tool_use_id: null,
  session_id: '{{session_id}}',
});
const toolResult = (id, text) => ({ type: 'user', message: { role: 'user', content: [{ type: 'tool_result', tool_use_id: id, content: text }] }, parent_tool_use_id: null, session_id: '{{session_id}}' });
const result = (text, cost) => ({
  type: 'result',
  subtype: 'success',
  is_error: false,
  duration_ms: 900,
  num_turns: 2,
  result: text,
  session_id: '{{session_id}}',
  total_cost_usd: cost,
  usage: { input_tokens: 4000, output_tokens: 120, cache_creation_input_tokens: 0, cache_read_input_tokens: 0 },
  permission_denials: [],
  terminal_reason: 'completed',
});
/** Its first turn: says what it will do, edits notes.md, says it's done. */
const WATERING = [
  { _wait_user: true },
  { _dump_args: ARGS },
  init(),
  said('w1', [{ type: 'text', text: "I'll add the watering schedule to notes.md." }]),
  said('w1a', [{ type: 'tool_use', id: 'toolu_w', name: 'Edit', input: { file_path: '{{cwd}}\\notes.md', old_string: 'Draft notes', new_string: 'Draft notes\nWatering: twice a week' } }]),
  { _hook: { event: 'PreToolUse', input: { tool_name: 'Edit', tool_use_id: 'toolu_w', tool_input: { file_path: 'notes.md', old_string: 'Draft notes', new_string: 'Draft notes\nWatering: twice a week' } } } },
  { _write_file: { path: 'notes.md', text: NOTES1 } },
  toolResult('toolu_w', 'The file notes.md has been updated.'),
  said('w2', [{ type: 'text', text: DONE1 }], 'end_turn'),
  result(DONE1, 0.03),
  { _wait_user: true },
];
/** Its next: a new minimap.js. */
const MINIMAP_TURN = [
  { _wait_user: true },
  { _dump_args: ARGS },
  init(),
  said('m1', [{ type: 'tool_use', id: 'toolu_map', name: 'Write', input: { file_path: '{{cwd}}\\minimap.js', content: MINIMAP } }]),
  { _hook: { event: 'PreToolUse', input: { tool_name: 'Write', tool_use_id: 'toolu_map', tool_input: { file_path: 'minimap.js' } } } },
  { _write_file: { path: 'minimap.js', text: MINIMAP } },
  toolResult('toolu_map', 'File created successfully at: minimap.js'),
  said('m2', [{ type: 'text', text: DONE2 }], 'end_turn'),
  result(DONE2, 0.02),
  { _wait_user: true },
];
/** A turn that takes its time: a message that comes meanwhile is with it at its tool call's end (`{{notes}}`). */
const SLOWISH = [
  { _wait_user: true },
  { _dump_args: ARGS },
  init(),
  said('s1', [{ type: 'tool_use', id: 'toolu_read', name: 'Read', input: { file_path: '{{cwd}}\\notes.md' } }]),
  { _sleep_ms: 6000 },
  toolResult('toolu_read', 'Draft notes'),
  result('Read notes.md. Noted: {{notes}}', 0.01),
  { _wait_user: true },
];

// ---- Work Claude leaves in the background (16 Nov 2026, agents/runner/background.rs), in Claude Code 2.1.296's own shapes ----
const HELPER_STARTED = "I've asked a helper to compare the seed suppliers.";
const HELPER_BACK = 'The helper is back: Hedgerow is cheapest.';
/** A helper in the background (`run_in_background`): the call back at once, its answer, then — the helper back — Claude
 * Code's own turn on what came back (`origin` task-notification). Waited for: before, the process was ended 15 s on. */
const BACKGROUND_HELPER = [
  { _wait_user: true },
  { _dump_args: ARGS },
  init(),
  said('h1', [{ type: 'tool_use', id: 'toolu_bg', name: 'Agent', input: { description: 'Compare seed suppliers', prompt: 'Which supplier is cheapest?', run_in_background: true } }]),
  { type: 'system', subtype: 'background_tasks_changed', tasks: [{ task_id: 'a1', task_type: 'local_agent' }], session_id: '{{session_id}}' },
  { type: 'system', subtype: 'task_started', task_id: 'a1', tool_use_id: 'toolu_bg', description: 'Compare seed suppliers', is_backgrounded: true, task_type: 'local_agent', session_id: '{{session_id}}' },
  toolResult('toolu_bg', 'Async agent launched successfully.'),
  said('h2', [{ type: 'text', text: HELPER_STARTED }], 'end_turn'),
  result(HELPER_STARTED, 0.01),
  { _sleep_ms: 5000 },
  { type: 'system', subtype: 'task_notification', task_id: 'a1', tool_use_id: 'toolu_bg', status: 'completed', output_file: '', summary: 'Hedgerow is cheapest.', session_id: '{{session_id}}' },
  { type: 'system', subtype: 'background_tasks_changed', tasks: [], session_id: '{{session_id}}' },
  said('h3', [{ type: 'text', text: HELPER_BACK }], 'end_turn'),
  { ...result(HELPER_BACK, 0.02), num_turns: 1, origin: { kind: 'task-notification' } },
  { _wait_user: true },
];
/** 18 Nov 2026, the Agent panel: a helper in the background that works a while — a step of its own, then 9 s — while
 * the chat waits for it (the maintainer's "Audit goal logic" helper had no Running row). */
const AUDIT_TITLE = 'Audit the watering rules';
const AUDIT_STARTED = "I've sent a helper to audit the watering rules; it reports back when it's done.";
const AUDIT_BACK = 'The audit is back: two watering rules clash.';
const BACKGROUND_FOR_THE_PANEL = [
  { _wait_user: true },
  init(),
  said('p1', [{ type: 'tool_use', id: 'toolu_audit', name: 'Agent', input: { description: AUDIT_TITLE, prompt: 'Check the watering rules for clashes.', run_in_background: true } }]),
  { type: 'system', subtype: 'background_tasks_changed', tasks: [{ task_id: 'p1', task_type: 'local_agent' }], session_id: '{{session_id}}' },
  { type: 'system', subtype: 'task_started', task_id: 'p1', tool_use_id: 'toolu_audit', description: AUDIT_TITLE, is_backgrounded: true, task_type: 'local_agent', session_id: '{{session_id}}' },
  toolResult('toolu_audit', 'Async agent launched successfully.'),
  said('p2', [{ type: 'text', text: AUDIT_STARTED }], 'end_turn'),
  result(AUDIT_STARTED, 0.01),
  // The helper's own step meanwhile (its messages say the call that sent it).
  { ...said('p3', [{ type: 'tool_use', id: 'toolu_rules', name: 'Read', input: { file_path: '{{cwd}}\\notes.md' } }]), parent_tool_use_id: 'toolu_audit' },
  { _sleep_ms: 9000 },
  { ...toolResult('toolu_rules', 'Draft notes'), parent_tool_use_id: 'toolu_audit' },
  { type: 'system', subtype: 'task_notification', task_id: 'p1', tool_use_id: 'toolu_audit', status: 'completed', output_file: '', summary: 'Two watering rules clash.', session_id: '{{session_id}}' },
  { type: 'system', subtype: 'background_tasks_changed', tasks: [], session_id: '{{session_id}}' },
  said('p4', [{ type: 'text', text: AUDIT_BACK }], 'end_turn'),
  { ...result(AUDIT_BACK, 0.02), num_turns: 1, origin: { kind: 'task-notification' } },
  { _wait_user: true },
];
/** Resumed after background work of its was ended: Claude Code says the task stopped and ends a turn of its own with no
 * model call before it reads the message — then works on it longer than Yap's 15 s grace once a turn's input ends. */
const RESUMED_AFTER_STOP = [
  { type: 'system', subtype: 'task_notification', task_id: 'a0', tool_use_id: 'toolu_old', status: 'stopped', output_file: '', summary: "Background agent didn't finish before the previous session ended", session_id: '{{session_id}}' },
  init(),
  { type: 'result', subtype: 'success', is_error: false, num_turns: 0, result: '', session_id: '{{session_id}}', total_cost_usd: 0, usage: {}, permission_denials: [], origin: { kind: 'task-notification' } },
  { _wait_user: true },
  { _dump_args: ARGS },
  init(),
  said('r1', [{ type: 'tool_use', id: 'toolu_r', name: 'Read', input: { file_path: '{{cwd}}\\notes.md' } }]),
  { _sleep_ms: 17000 },
  toolResult('toolu_r', 'Draft notes'),
  said('r2', [{ type: 'text', text: 'Answer to: {{user_text}}' }], 'end_turn'),
  result('Answer to: {{user_text}}', 0.01),
  { _wait_user: true },
];

/** Reads a file for a while (a tool call out), answers, then answers the next message as a turn of its own. */
const READS_THEN_ANSWERS = [
  ...SLOWISH.slice(0, 6),
  said('s1b', [{ type: 'text', text: 'Answer to: {{user_text}} Noted: {{notes}}' }], 'end_turn'),
  result('Answer to: {{user_text}} Noted: {{notes}}', 0.01),
  { _wait_user: true },
  said('s2', [{ type: 'text', text: 'Answer to: {{user_text}}' }], 'end_turn'),
  result('Answer to: {{user_text}}', 0.01),
  { _wait_user: true },
];

/** Writes for a while with no tool call, then answers the message it has; a message read after that answer is a turn of
 * its own in the same process (as Claude Code does), answered the same way. */
const WRITES_SLOWLY = [
  { _wait_user: true },
  { _dump_args: ARGS },
  init(),
  { _sleep_ms: 5000 },
  said('w1', [{ type: 'text', text: 'Answer to: {{user_text}}' }], 'end_turn'),
  result('Answer to: {{user_text}}', 0.01),
  { _wait_user: true },
  said('w2', [{ type: 'text', text: 'Answer to: {{user_text}}' }], 'end_turn'),
  result('Answer to: {{user_text}}', 0.01),
  { _wait_user: true },
];
/** Answers each message as a turn of its own, its last message's place in the session marked (the stream's `uuid`: where a
 * Rewind or a Fork from here resumes it). */
const ECHOES = [
  { _wait_user: true },
  { _dump_args: ARGS },
  init(),
  { ...said('e1', [{ type: 'text', text: 'Answer to: {{user_text}}' }], 'end_turn'), uuid: 'end-{{user_text}}' },
  result('Answer to: {{user_text}}', 0.01),
  { _wait_user: true },
];
/** The same, after a few seconds' work (Rewind is unavailable meanwhile). */
const ECHOES_SLOWLY = [ECHOES[0], ECHOES[1], ECHOES[2], { _sleep_ms: 4000 }, ...ECHOES.slice(3)];
/** WATERING, its end marked. */
const WATERING_MARKED = WATERING.map((l) => (l.message?.id === 'w2' ? { ...l, uuid: 'end-watering' } : l));
/** ECHOES on a Claude Code without `--resume-session-at` (the CLI reference doesn't list it): "unknown option", as any. */
const ECHOES_NO_FLAG = [{ _exit_if_arg: { arg: '--resume-session-at', stderr: "error: unknown option '--resume-session-at'", code: 1 } }, ...ECHOES];
/** ECHOES on one that knows the flag but can't find the point (its transcript changed): the branched run never starts. */
const ECHOES_NO_POINT = [{ _exit_if_arg: { arg: '--resume-session-at', stderr: 'No message found with message.uuid of: end-One', code: 1 } }, ...ECHOES];
/** The words the latest turn's first message carried, as the stand-in saw them. */
const lastUserText = () => jsonLines(ARGS).at(-1)?.user_text ?? '';
/** The row under the person's message `text`: ✓✓ and its time, Copy, Rewind to here, Fork from here. */
const actionsOf = (main, text) => thread(main).locator('.cbubble.user', { hasText: text }).locator('xpath=following-sibling::*[1][@data-testid="chat-message-actions"]');
const queuedBubble = (main) => thread(main).getByTestId('chat-queued');
/** The ticks of the one message sent from the queue (each test sends one). */
const ticksOf = (main) => thread(main).getByTestId('chat-ticks');
/** Says how many pictures its message came with (the stand-in's `{{user_pictures}}`). */
const SEES = [{ _wait_user: true }, { _dump_args: ARGS }, init(), said('p1', [{ type: 'text', text: 'Pictures with it: {{user_pictures}}.' }], 'end_turn'), result('Pictures with it: {{user_pictures}}.', 0.01), { _wait_user: true }];
/** A turn that takes its time, then says how many pictures its messages came with: its first, and a note's meanwhile. */
const SEES_LATER = [
  { _wait_user: true },
  init(),
  said('l1', [{ type: 'tool_use', id: 'toolu_read', name: 'Read', input: { file_path: '{{cwd}}\\notes.md' } }]),
  { _sleep_ms: 6000 },
  toolResult('toolu_read', 'Draft notes'),
  { _dump_args: ARGS },
  result('Pictures with it: {{user_pictures}}. Noted: {{notes}}', 0.01),
  { _wait_user: true },
];

/** A piece of Claude Code's stream (`--include-partial-messages`). */
const piece = (event) => ({ type: 'stream_event', event, parent_tool_use_id: null, session_id: '{{session_id}}' });
const starts = (id) => piece({ type: 'message_start', message: { id, type: 'message', role: 'assistant', model: 'claude-haiku-5-5', content: [] } });
const writes = (text) => piece({ type: 'content_block_delta', index: 0, delta: { type: 'text_delta', text } });
const FIRST_WORDS = "I'll read the notes first, then add the schedule.";
const LAST_WORDS = 'Done: nothing needed changing.';
/** A turn whose words come a piece at a time: a message before a step, then its final words. */
const WRITES_AS_IT_GOES = [
  { _wait_user: true },
  init(),
  starts('msg_1'),
  piece({ type: 'content_block_start', index: 0, content_block: { type: 'text', text: '' } }),
  writes("I'll read the notes "),
  { _sleep_ms: 300 },
  writes('first, then'),
  { _sleep_ms: 4000 },
  writes(' add the schedule.'),
  piece({ type: 'content_block_stop', index: 0 }),
  said('w1', [{ type: 'text', text: FIRST_WORDS }]),
  said('w1a', [{ type: 'tool_use', id: 'toolu_read', name: 'Read', input: { file_path: '{{cwd}}\\notes.md' } }]),
  { _sleep_ms: 1200 },
  toolResult('toolu_read', 'Draft notes'),
  starts('msg_2'),
  writes('Done: nothing'),
  { _sleep_ms: 4000 },
  writes(' needed changing.'),
  said('w2', [{ type: 'text', text: LAST_WORDS }], 'end_turn'),
  result(LAST_WORDS, 0.01),
  { _wait_user: true },
];

/** A long final answer, written a piece at a time after a step, then a pause before the turn ends (to measure it). */
const LONG_ANSWER =
  'The watering schedule is in notes.md now. Each bed has its own line: the tomatoes every other morning, the herbs twice a week, and the new seedlings a light mist each evening until they are settled. I kept your headings as they were and put the schedule under Watering, so the feeding notes below it are untouched. Next week we could add a column for rain, so a wet day skips a watering.';
const WRITES_A_LONG_ANSWER = [
  { _wait_user: true },
  init(),
  said('l1', [{ type: 'tool_use', id: 'toolu_lr', name: 'Read', input: { file_path: '{{cwd}}\\notes.md' } }]),
  { _sleep_ms: 600 },
  toolResult('toolu_lr', 'Draft notes'),
  starts('msg_2'),
  piece({ type: 'content_block_start', index: 0, content_block: { type: 'text', text: '' } }),
  writes(LONG_ANSWER.slice(0, 160)),
  { _sleep_ms: 150 },
  writes(LONG_ANSWER.slice(160)),
  { _sleep_ms: 2500 },
  piece({ type: 'content_block_stop', index: 0 }),
  said('l2', [{ type: 'text', text: LONG_ANSWER }], 'end_turn'),
  result(LONG_ANSWER, 0.01),
  { _wait_user: true },
];

const ONE_QUESTION = [{ question: 'Which bed should get the watering line first?', header: 'Bed', options: [{ label: 'North bed', description: 'The tomatoes' }, { label: 'South bed', description: 'The herbs' }], multiSelect: false }];
const TWO_QUESTIONS = [
  { question: 'How often should it say to water?', header: 'How often', options: [{ label: 'Twice a week', description: '' }, { label: 'Every day', description: 'In hot weather' }], multiSelect: false },
  { question: 'Which sections should the notes have?', header: 'Sections', options: [{ label: 'Watering', description: '' }, { label: 'Feeding', description: '' }, { label: 'Pests', description: '' }], multiSelect: true },
];
/** A turn that asks the person (Claude Code's AskUserQuestion, through the run's permission prompt as Claude Code sends it), then carries on. */
const asks = (questions) => [
  { _wait_user: true },
  init(),
  said('q1', [{ type: 'tool_use', id: 'toolu_q', name: 'AskUserQuestion', input: { questions } }]),
  { _mcp: { tool: 'approve', arguments: { tool_name: 'AskUserQuestion', input: { questions }, tool_use_id: 'toolu_q' }, result_for: 'toolu_q', dump: ANSWERS } },
  said('q2', [{ type: 'text', text: 'Thanks: carrying on.' }], 'end_turn'),
  result('Thanks: carrying on.', 0.01),
  { _wait_user: true },
];
/** What Claude Code was told for each question so far (the permission prompt's own answers). */
const decisions = () => jsonLines(ANSWERS).map((l) => JSON.parse(l.content[0].text));

/** A turn that lists what Yap's endpoint offers it, and reads the person's tasks with one of them. */
const READS_YAP = [
  { _wait_user: true },
  { _dump_args: ARGS },
  init(),
  { _mcp: { list: true, dump: TOOLS } },
  said('y1', [{ type: 'tool_use', id: 'toolu_tasks', name: 'mcp__yap__list_tasks', input: {} }]),
  { _mcp: { tool: 'list_tasks', arguments: {}, result_for: 'toolu_tasks', dump: TOOLS } },
  said('y2', [{ type: 'text', text: 'Read your tasks.' }], 'end_turn'),
  result('Read your tasks.', 0.01),
  { _wait_user: true },
];
/** What Yap's endpoint gave the stand-in so far: a list of its tools, then each call's answer. */
const toolDumps = () => jsonLines(TOOLS);

/** Says back the words it was given, exactly (the stand-in's `{{user_text}}`): a reply, no work. */
const SAYS_BACK = [{ _wait_user: true }, { _dump_args: ARGS }, init(), said('b1', [{ type: 'text', text: 'Got: {{user_text}}' }], 'end_turn'), result('Got: {{user_text}}', 0.001), { _wait_user: true }];
/** Claude Code beginning a tool call (its stream's `content_block_start`, before the call runs). */
const begins = (id, name) => piece({ type: 'content_block_start', index: 0, content_block: { type: 'tool_use', id, name, input: {} } });
const OPENED = 'It is open beside the chat.';
/** The chat's own Claude opens a page in Yap's browser beside the chat (the address the person gave). */
const OPENS_A_PAGE = [
  { _wait_user: true },
  { _dump_args: ARGS },
  init(),
  { _mcp: { list: true, dump: TOOLS } },
  begins('toolu_nav', 'mcp__yap__browser_navigate'),
  said('p1', [{ type: 'tool_use', id: 'toolu_nav', name: 'mcp__yap__browser_navigate', input: { url: FORT_JOY_URL } }]),
  { _mcp: { tool: 'browser_navigate', arguments: { url: FORT_JOY_URL }, result_for: 'toolu_nav', dump: TOOLS } },
  said('p2', [{ type: 'text', text: OPENED }], 'end_turn'),
  result(OPENED, 0.01),
  { _wait_user: true },
];
/** Refs the guide's elements get (`browser_find` numbers them in the page's order, its controls first, then
 * its text: the notes field at its end moved the "Build Order" heading from 7 to 8; checked below). */
const REF = { order: 8, tab: 2, buy: 4 };
const CLICKED = 'The build order starts at Moss Shield.';
/** The chat's own Claude acts on a page, as Claude Code's own app's browser does: opens the guide, finds the
 * collapsed "Build Order" and clicks it open, reads it, switches the build's tab, then tries to buy (Yap asks). */
const call = (n, tool, args) => [
  begins(`toolu_${n}`, `mcp__yap__${tool}`),
  said(`a${n}`, [{ type: 'tool_use', id: `toolu_${n}`, name: `mcp__yap__${tool}`, input: args }]),
  { _mcp: { tool, arguments: args, result_for: `toolu_${n}`, dump: TOOLS } },
];
/** **Its next-step box and a chapter** (chat/cards.rs, 15 Nov 2026): a new piece of work marked as a chapter, and
 * the turn ended with a box whose buttons answer it, as Claude Code's own app ends a turn. */
const BOX = { recap: 'The watering line is in notes.md and the tests pass.', question: 'Add a feeding line too?', buttons: [{ label: 'Yes, add it' }, { label: 'Not now' }] };
const CARDED = 'Added the watering line.';
const CARDS = [
  { _wait_user: true },
  { _dump_args: ARGS },
  init(),
  { _mcp: { list: true, dump: TOOLS } },
  ...call(31, 'mark_chapter', { title: 'Watering line', summary: 'The watering schedule in notes.md.' }),
  ...call(32, 'suggest_next_step', BOX),
  said('c99', [{ type: 'text', text: CARDED }], 'end_turn'),
  result(CARDED, 0.01),
  { _wait_user: true },
];
const CLICKS = [
  { _wait_user: true },
  { _dump_args: ARGS },
  init(),
  { _mcp: { list: true, dump: TOOLS } },
  ...call(1, 'browser_navigate', { url: LEVELING_URL }),
  ...call(2, 'browser_find', { query: 'Build Order' }),
  ...call(3, 'browser_click', { ref: REF.order }),
  ...call(4, 'browser_read', {}),
  ...call(5, 'browser_find', { query: 'Damage' }),
  ...call(6, 'browser_click', { ref: REF.tab }),
  ...call(7, 'browser_find', { query: 'Buy the full guide' }),
  ...call(8, 'browser_click', { ref: REF.buy }),
  ...call(9, 'browser_read', {}),
  // Just the opened section, by its heading's ref (one part of a long page: browser_read's ref).
  ...call(10, 'browser_read', { ref: REF.order }),
  said('a99', [{ type: 'text', text: CLICKED }], 'end_turn'),
  result(CLICKED, 0.01),
  { _wait_user: true },
];
const NOT_BOUGHT = 'I didn’t buy it: you said no.';
/** …a message read mid-turn, then buying asks: the card goes with the work after that message (its latest part). */
const ASKS_LATER = [
  { _wait_user: true },
  { _dump_args: ARGS },
  init(),
  ...call(1, 'browser_navigate', { url: LEVELING_URL }),
  said('k1', [{ type: 'tool_use', id: 'toolu_slow', name: 'Read', input: { file_path: '{{cwd}}\\notes.md' } }]),
  { _sleep_ms: 7000 },
  // (The person's message is read as this call ends.)
  toolResult('toolu_slow', '# Notes'),
  said('k2', [{ type: 'text', text: 'Noted. Looking for the guide.' }]),
  ...call(7, 'browser_find', { query: 'Buy the full guide' }),
  ...call(8, 'browser_click', { ref: REF.buy }),
  said('k99', [{ type: 'text', text: NOT_BOUGHT }], 'end_turn'),
  result(NOT_BOUGHT, 0.01),
  { _wait_user: true },
];
const BOUGHT = 'Bought it, as you asked.';
/** …in Bypass permissions, asked to buy: nothing asks (no card), the click goes ahead. */
const BUYS = [
  { _wait_user: true },
  { _dump_args: ARGS },
  init(),
  ...call(1, 'browser_navigate', { url: LEVELING_URL }),
  ...call(2, 'browser_find', { query: 'Buy the full guide' }),
  ...call(3, 'browser_click', { ref: REF.buy }),
  ...call(4, 'browser_read', {}),
  said('b99', [{ type: 'text', text: BOUGHT }], 'end_turn'),
  result(BOUGHT, 0.01),
  { _wait_user: true },
];
const DEVVED = 'The page logged one line and made one request.';
const LIMITED = 'The scripts ran and the value is saved.';
/** browser_javascript's limits (10 Dec 2026, a Code chat's Claude capturing 28 guide pages): a scope of its own each
 * call, a returned promise awaited, a wait it sets (and says it stopped waiting), a long value cut and read on without
 * running again, the whole value saved to a file in the workspace; and in Bypass permissions an address it writes
 * opens after the page was read. */
const SCRIPT_LIMITS = [
  { _wait_user: true },
  init(),
  { _mcp: { list: true, dump: TOOLS } },
  ...call(1, 'browser_navigate', { url: LEVELING_URL }),
  ...call(2, 'browser_javascript', { code: 'let i = 1; i' }),
  ...call(3, 'browser_javascript', { code: 'let i = 2; i' }),
  ...call(4, 'browser_javascript', { code: '(async () => { await new Promise((r) => setTimeout(r, 50)); return "later"; })()' }),
  ...call(5, 'browser_javascript', { code: 'new Promise((r) => setTimeout(r, 3000))', timeout_ms: 1000 }),
  ...call(6, 'browser_javascript', { code: '"x".repeat(25000)' }),
  ...call(7, 'browser_javascript', { offset: 20000 }),
  ...call(8, 'browser_javascript', { code: '({ title: document.title, tabs: document.querySelectorAll("[role=tab]").length })', save_to: 'guide.json' }),
  ...call(9, 'browser_read', {}),
  ...call(10, 'browser_navigate', { url: FORT_JOY_URL }),
  said('l99', [{ type: 'text', text: LIMITED }], 'end_turn'),
  result(LIMITED, 0.01),
  { _wait_user: true },
];
/** The developer's tools, as Claude Code's own browser has them: the console, the network, a script (asked
 * first), the page as on a phone in dark. */
const DEV_TOOLS = [
  { _wait_user: true },
  { _dump_args: ARGS },
  init(),
  { _mcp: { list: true, dump: TOOLS } },
  ...call(1, 'browser_navigate', { url: LEVELING_URL }),
  ...call(2, 'browser_wait', { seconds: 1 }),
  ...call(3, 'browser_console', {}),
  ...call(4, 'browser_network', { pattern: 'progress' }),
  ...call(5, 'browser_javascript', { code: 'document.title + " / " + document.querySelectorAll("[role=tab]").length' }),
  ...call(6, 'browser_view', { preset: 'mobile', color_scheme: 'dark' }),
  ...call(7, 'browser_javascript', { code: 'innerWidth + " " + matchMedia("(prefers-color-scheme: dark)").matches' }),
  // The colours back; the size back by the tab's width (the panel's), which clears the phone's layout too.
  ...call(8, 'browser_view', { color_scheme: 'auto' }),
  ...call(21, 'browser_tabs', { action: 'width', width: 0 }),
  ...call(22, 'browser_javascript', { code: 'String(innerWidth)' }),
  // Typed at the cursor (no ref), as Claude Code's own browser types: real input, what was there kept.
  ...call(19, 'browser_type', { text: 'Healing' }),
  ...call(20, 'browser_type', { text: ' guide' }),
  // Any key or combination as real keystrokes; a scroll and a hover at a point of the latest shot.
  ...call(9, 'browser_key', { keys: 'ctrl+a x' }),
  ...call(10, 'browser_read', {}),
  ...call(11, 'browser_screenshot', {}),
  ...call(12, 'browser_scroll', { direction: 'down', x: 60, y: 60 }),
  ...call(13, 'browser_hover', { x: 60, y: 40 }),
  // The page's structure as a tree (its controls alone too), a find by role, a scroll sideways.
  ...call(14, 'browser_read', { mode: 'tree' }),
  ...call(15, 'browser_read', { mode: 'tree', filter: 'interactive' }),
  ...call(16, 'browser_find', { query: 'tab' }),
  ...call(17, 'browser_scroll', { direction: 'right' }),
  ...call(18, 'browser_find', { query: 'tablist' }),
  said('d99', [{ type: 'text', text: DEVVED }], 'end_turn'),
  result(DEVVED, 0.01),
  { _wait_user: true },
];
const PREVIEWED = 'The garden server ran; it shows 3 beds.';
/** A Code chat's dev servers, as the Claude Code app's preview tools (.claude/launch.json): listed, started (its
 * page beside the chat), read, its output, stopped — by name. */
const DEV_SERVER = [
  { _wait_user: true },
  { _dump_args: ARGS },
  init(),
  { _mcp: { list: true, dump: TOOLS } },
  ...call(31, 'preview_list', {}),
  ...call(32, 'preview_start', { name: 'garden' }),
  ...call(33, 'browser_read', {}),
  ...call(34, 'preview_logs', { name: 'garden' }),
  ...call(35, 'preview_stop', { name: 'garden' }),
  said('s99', [{ type: 'text', text: PREVIEWED }], 'end_turn'),
  result(PREVIEWED, 0.01),
  { _wait_user: true },
];
const LOOKED = 'Those are two monitors, both blank.';
/** The chat's own Claude looks at the screen when asked (Yap's look_at_screen). */
const LOOKS_AT_THE_SCREEN = [
  { _wait_user: true },
  { _dump_args: ARGS },
  init(),
  { _mcp: { list: true, dump: TOOLS } },
  begins('toolu_look', 'mcp__yap__look_at_screen'),
  said('s1', [{ type: 'tool_use', id: 'toolu_look', name: 'mcp__yap__look_at_screen', input: {} }]),
  { _mcp: { tool: 'look_at_screen', arguments: {}, result_for: 'toolu_look', dump: TOOLS } },
  said('s2', [{ type: 'text', text: LOOKED }], 'end_turn'),
  result(LOOKED, 0.01),
  { _wait_user: true },
];
/** Two fake monitors (test mode never reads the real screen: `e2e_snip`). */
const MONITORS = [
  { x: 0, y: 0, width: 1280, height: 720, scale: 1, hdr: false, whiteNits: 80 },
  { x: 1280, y: 0, width: 1280, height: 720, scale: 1, hdr: false, whiteNits: 80 },
];
/** Opens the person's page, then takes `n` shots of it (Chat's own loop stops at 12 a turn). */
const SHOTS = 14;
const MANY_SHOTS = [
  { _wait_user: true },
  { _dump_args: ARGS },
  init(),
  begins('toolu_open', 'mcp__yap__browser_navigate'),
  said('o1', [{ type: 'tool_use', id: 'toolu_open', name: 'mcp__yap__browser_navigate', input: { url: FORT_JOY_URL } }]),
  { _mcp: { tool: 'browser_navigate', arguments: { url: FORT_JOY_URL }, result_for: 'toolu_open' } },
  ...Array.from({ length: SHOTS }, (_, i) => [
    begins(`toolu_shot${i}`, 'mcp__yap__browser_screenshot'),
    said(`o${i + 2}`, [{ type: 'tool_use', id: `toolu_shot${i}`, name: 'mcp__yap__browser_screenshot', input: {} }]),
    { _mcp: { tool: 'browser_screenshot', arguments: {}, result_for: `toolu_shot${i}`, dump: TOOLS } },
  ]).flat(),
  said('o99', [{ type: 'text', text: 'Looked at it closely.' }], 'end_turn'),
  result('Looked at it closely.', 0.01),
  { _wait_user: true },
];
/** A line Claude Code's own helper (`Task`) says, under the call that sent it. */
const under = (call, line) => ({ ...line, parent_tool_use_id: call });
const HELPED = 'The notes are checked.';
/**
 * The chat's own Claude hands part of the work to a helper (Claude Code's `Task`), which reads a file
 * (taking its time over it: it's seen at work) and edits one; then the session says it's done.
 */
const SENDS_A_HELPER = [
  { _wait_user: true },
  { _dump_args: ARGS },
  init(),
  // (It thinks a moment first: its opening line is seen.)
  { _sleep_ms: 2500 },
  said('h1', [{ type: 'tool_use', id: 'toolu_task', name: 'Task', input: { description: 'Check the notes', prompt: 'Read notes.md and add a line.' } }]),
  under('toolu_task', said('h2', [{ type: 'tool_use', id: 'toolu_hr', name: 'Read', input: { file_path: '{{cwd}}\\notes.md' } }])),
  { _sleep_ms: 5000 },
  under('toolu_task', toolResult('toolu_hr', '1\tDraft notes')),
  under('toolu_task', said('h3', [{ type: 'tool_use', id: 'toolu_he', name: 'Edit', input: { file_path: '{{cwd}}\\notes.md', old_string: 'Draft notes', new_string: 'Draft notes\nChecked' } }])),
  { _hook: { event: 'PreToolUse', input: { tool_name: 'Edit', tool_use_id: 'toolu_he', tool_input: { file_path: 'notes.md' } } } },
  { _write_file: { path: 'notes.md', text: 'Draft notes\nChecked\n' } },
  under('toolu_task', toolResult('toolu_he', 'The file notes.md has been updated.')),
  toolResult('toolu_task', 'The notes are in order.'),
  said('h4', [{ type: 'text', text: HELPED }], 'end_turn'),
  result(HELPED, 0.02),
  { _wait_user: true },
];

/** A tool call's answer carrying a picture, as Claude Code hands a picture file `Read` back. */
const pictureBack = (id, png) => ({
  type: 'user',
  message: { role: 'user', content: [{ type: 'tool_result', tool_use_id: id, content: [{ type: 'image', source: { type: 'base64', media_type: 'image/png', data: png.toString('base64') } }] }] },
  parent_tool_use_id: null,
  session_id: '{{session_id}}',
});
/** Its to-do list with the first `done` ticked off (the next in progress). */
const bedsPlan = (done) =>
  ['Look at the beds', 'Look at the path', 'Place the herbs'].map((content, i) => ({ content, activeForm: `${content.replace(/^Look/, 'Looking').replace(/^Place/, 'Placing')}`, status: i < done ? 'completed' : i === done ? 'in_progress' : 'pending' }));
/** A thinking block starting, in Claude Code's stream (`--include-partial-messages`): its own message's. */
const thinkingStarts = (index = 0) => ({ type: 'stream_event', event: { type: 'content_block_start', index, content_block: { type: 'thinking', thinking: '', signature: '' } }, parent_tool_use_id: null, session_id: '{{session_id}}' });
/**
 * **Opus 5.5 in a `-p` run** (16 Nov 2026, seen on Claude Code 2.1.296): its thinking blocks come with their words
 * empty — the API's default for it, and no flag, setting or variable of Claude Code's asks for them there. It thinks,
 * reads a file, thinks twice more in a row (one line, their time added), says what it found and answers.
 */
const UNSENT = [
  { _wait_user: true },
  { ...init(), model: 'claude-opus-5-5' },
  thinkingStarts(),
  { _sleep_ms: 1200 },
  said('u0', [{ type: 'thinking', thinking: '', signature: 'sig-u0' }]),
  said('u1', [{ type: 'tool_use', id: 'toolu_flock', name: 'Read', input: { file_path: '{{cwd}}\\flock.md' } }]),
  toolResult('toolu_flock', '17 sheep; all but 9 ran away.'),
  thinkingStarts(),
  { _sleep_ms: 700 },
  said('u2', [{ type: 'thinking', thinking: '', signature: 'sig-u2' }]),
  thinkingStarts(1),
  { _sleep_ms: 700 },
  said('u2', [{ type: 'thinking', thinking: '', signature: 'sig-u2b' }]),
  said('u3', [{ type: 'text', text: 'Nine stayed; he buys 27 more and sells a quarter of the 36.' }]),
  said('u4', [{ type: 'text', text: '27 sheep.' }], 'end_turn'),
  result('27 sheep.', 0.01),
  { _wait_user: true },
];
const THOUGHT = 'They want the beds laid out. Plan first, then look at each picture.';
const LOOK_FIRST = "I'll make a plan, then look at the beds.";
const LOOK_NEXT = 'The beds are in two rows. Now the path.';
const NOTED = "Noted: I'll keep the herbs by the door.";
const LAID_OUT = 'Laid out: two rows of beds, the path between them, the herbs by the door.';
const BEDS_PNG = writePng(120, 80, [92, 140, 70]);
const PATH_PNG = writePng(90, 90, [170, 150, 120]);
const HERBS_PNG = writePng(80, 120, [60, 110, 90]);
/**
 * A long turn with words between its steps (as Claude Code works): it thinks, says what it'll do, makes a plan,
 * looks at a picture, says something, looks at another — taking its time there, so the person writes — and after
 * reading their message plans again, says so, looks at a third, and answers.
 */
const IN_ORDER = [
  { _wait_user: true },
  init(),
  // (Its thinking's start, as Claude Code's partial messages have it: the block's time, once it's whole.)
  thinkingStarts(),
  { _sleep_ms: 1100 },
  said('o0', [{ type: 'thinking', thinking: THOUGHT, signature: 'sig-o0' }]),
  said('o1', [{ type: 'text', text: LOOK_FIRST }]),
  said('o2', [{ type: 'tool_use', id: 'toolu_todo1', name: 'TodoWrite', input: { todos: bedsPlan(0) } }]),
  toolResult('toolu_todo1', 'Todos have been modified successfully.'),
  said('o3', [{ type: 'tool_use', id: 'toolu_beds', name: 'Read', input: { file_path: '{{cwd}}\\beds.png' } }]),
  pictureBack('toolu_beds', BEDS_PNG),
  said('o4', [{ type: 'tool_use', id: 'toolu_todo2', name: 'TodoWrite', input: { todos: bedsPlan(1) } }]),
  toolResult('toolu_todo2', 'Todos have been modified successfully.'),
  said('o5', [{ type: 'text', text: LOOK_NEXT }]),
  said('o6', [{ type: 'tool_use', id: 'toolu_path', name: 'Read', input: { file_path: '{{cwd}}\\path.png' } }]),
  { _sleep_ms: 7000 },
  // (The person's message is read as this call ends.)
  pictureBack('toolu_path', PATH_PNG),
  said('o7', [{ type: 'tool_use', id: 'toolu_todo3', name: 'TodoWrite', input: { todos: bedsPlan(2) } }]),
  toolResult('toolu_todo3', 'Todos have been modified successfully.'),
  said('o8', [{ type: 'text', text: NOTED }]),
  said('o9', [{ type: 'tool_use', id: 'toolu_herbs', name: 'Read', input: { file_path: '{{cwd}}\\herbs.png' } }]),
  // (A moment on the herbs: the plan from before stays above the message, the live one at the foot.)
  { _sleep_ms: 3000 },
  pictureBack('toolu_herbs', HERBS_PNG),
  said('o10', [{ type: 'tool_use', id: 'toolu_todo4', name: 'TodoWrite', input: { todos: bedsPlan(3) } }]),
  toolResult('toolu_todo4', 'Todos have been modified successfully.'),
  said('o11', [{ type: 'text', text: LAID_OUT }], 'end_turn'),
  result(LAID_OUT, 0.02),
  { _wait_user: true },
];

async function theme(yap, main, which) {
  await setConfig(yap, main, { theme: which });
  await expect.poll(() => main.evaluate(() => document.documentElement.dataset.yapTheme)).toBe(which);
}

function writeScript(name, lines) {
  fs.mkdirSync(SCRIPTS, { recursive: true });
  const file = path.join(SCRIPTS, `${name}.jsonl`);
  fs.writeFileSync(file, lines.map((l) => JSON.stringify(l)).join('\n') + '\n');
  return file;
}
function freshFolder(dir) {
  fs.rmSync(dir, { recursive: true, force: true });
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(path.join(dir, 'notes.md'), NOTES0);
}
const argsSeen = () => jsonLines(ARGS).map((l) => l.args);
/** The pictures each turn's messages came with, as the stand-in saw them (each its type and size, never its data). */
const picturesSeen = () => jsonLines(ARGS).map((l) => l.user_pictures);
const after = (args, flag) => {
  const i = args.indexOf(flag);
  return i >= 0 ? args[i + 1] : undefined;
};
/** Every value after `flag`, up to the next flag (`--add-dir <a> <b>`). */
const valuesAfter = (args, flag) => {
  const i = args.indexOf(flag);
  const out = [];
  for (let j = i + 1; i >= 0 && j < args.length && !args[j].startsWith('--'); j++) out.push(args[j]);
  return out;
};

// ---- the app ----

const test = base.extend({
  // The web Yap's browser beside the chat reaches (wiki.example.com, as chat-pages.spec.js has it).
  fakeWeb: [
    async ({}, use) => {
      const fake = await startFakeWeb();
      await use(fake);
      await fake.close();
    },
    { scope: 'worker' },
  ],
  yapOptions: [
    async ({ fakeWeb }, use) => {
      await use({
        name: 'agents-direct',
        // (Each test loads the script it needs: e2e_claude_script.)
        env: { ...fakeClaude(writeScript('idle', [{ _wait_user: true }])), ...fakeWeb.env, YAP_E2E_NET_ALIASES: `${new URL(fakeWeb.base).host}=wiki.example.com` },
        config: planConfig({ 'claude-plan': 'claude-plan' }, { memoryLearnChats: false }),
      });
    },
    { scope: 'worker' },
  ],
});

const thread = (main) => main.locator('.msgs');
const agents = (yap) => yap.invoke('agent_list');
/** A question asked out loud (the Voice Assistant's shortcut, its words given). */
const askAloud = (yap, text) => yap.invoke('e2e_assistant_ask', { text, listenMs: 0 });
/** What Yap has said out loud so far. */
const spoken = async (yap) => (await yap.invoke('tts_e2e_spoken')).map((s) => s.text);
const script = (yap, lines, name) => yap.invoke('e2e_claude_script', { script: writeScript(name, lines) });
const tab = (main) => main.getByTestId('chat-agent');
/** An Agent panel row's own view (AgentTaskTab: a click on the row). */
const taskView = (main) => main.getByTestId('chat-task');

async function send(main, text) {
  await main.getByRole('textbox', { name: 'Message' }).fill(text);
  await main.getByRole('button', { name: 'Send', exact: true }).click();
}
const attachments = (main) => main.getByTestId('chat-attachments');
/** A picture file dropped on Chat: it waits in the box, as a snip does (`count` of them there now). */
async function dropPicture(yap, main, name, colour, count = 1) {
  const dir = path.join(HERE, 'to-drop');
  fs.mkdirSync(dir, { recursive: true });
  const file = path.join(dir, name);
  fs.writeFileSync(file, writePng(96, 60, colour));
  await yap.invoke('e2e_drag_drop', { paths: [file] });
  await expect(attachments(main).locator('.shotchip')).toHaveCount(count);
}
/** The garden workspace's dev server (.claude/launch.json): a tiny node server, its page "Garden planner (dev)" (.cjs: the
 * repo's package.json makes .js files modules). */
function gardenServer(port) {
  fs.mkdirSync(path.join(GARDEN, '.claude'), { recursive: true });
  fs.writeFileSync(
    path.join(GARDEN, 'server.cjs'),
    "const p=+process.env.PORT;require('http').createServer((q,r)=>{r.setHeader('content-type','text/html');r.end('<!doctype html><title>Garden planner (dev)</title><h1>Garden planner</h1><p>Beds: 3</p>');}).listen(p,'127.0.0.1',()=>console.log('garden server on '+p));",
  );
  fs.writeFileSync(path.join(GARDEN, '.claude', 'launch.json'), JSON.stringify({ version: '0.0.1', configurations: [{ name: 'garden', program: 'server.cjs', port }] }, null, 2) + '\n');
}
async function codeChat(main) {
  await openView(main, 'Chat');
  if (await tab(main).count()) await tab(main).getByRole('button', { name: 'Close the panel' }).click();
  await newCodeChat(main, 'garden-planner');
}
async function ended(yap, id, timeout = 30_000) {
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === id)?.status, { timeout, message: `agent ${id} to end` }).toMatch(/^(done|failed|stopped)$/);
  return (await agents(yap)).find((j) => j.id === id);
}
async function newAgent(yap, before) {
  await expect.poll(async () => (await agents(yap)).length, { timeout: 20_000, message: 'a session to start' }).toBe(before + 1);
  return (await agents(yap))[0];
}
async function messagesOf(yap, id, n) {
  await expect.poll(async () => (await yap.invoke('chat_get', { id })).messages.length, { timeout: 30_000, message: `${n} messages` }).toBe(n);
  return (await yap.invoke('chat_get', { id })).messages;
}
/** What the thread shows, top to bottom: the person's messages, a session's work, its report line, an answer. */
const laidOut = (main) =>
  thread(main)
    .locator('.cbubble.user, .cbubble.assistant, [data-testid="chat-agent-work"], [data-testid="chat-agent-report"], [data-testid="chat-turn-changes"]')
    .evaluateAll((els) =>
      els.map((e) => (e.dataset.testid === 'chat-agent-work' ? 'work' : e.dataset.testid === 'chat-agent-report' ? 'report' : e.dataset.testid === 'chat-turn-changes' ? 'changes' : e.classList.contains('user') ? 'you' : 'answer'))
    );

test.beforeEach(async ({ yap, main }) => {
  freshFolder(GARDEN);
  fs.rmSync(ARGS, { force: true });
  await yap.invoke('e2e_claude_approve_auto', { allow: true });
  await setConfig(yap, main, { agentsEnabled: true, agentsDirect: true, agentsAsk: 'new-or-web', agentsSpeak: 'never', agentsMode: 'auto', webSearch: false, speakReplies: false, assistantScreen: false });
  if (!(await yap.invoke('workspaces_list')).some((f) => f.name === 'garden-planner')) await yap.invoke('workspaces_add', { path: GARDEN });
});

// ---- @-mention a file (agents/mention.rs, 15 Nov 2026, as Claude Code's own @)

test("the mention being typed, the mention written, and a sent message's mentions found again", () => {
  expect(mentionAt('Tidy @no', 8)).toEqual({ start: 5, query: 'no' });
  expect(mentionAt('@', 1)).toEqual({ start: 0, query: '' });
  expect(mentionAt('Mail sam@example.com', 20)).toBeNull();
  expect(mentionAt('Tidy @notes.md then', 19)).toBeNull();
  expect(mentionAt('Open @"bed pl', 13)).toEqual({ start: 5, query: 'bed pl' });
  expect(written('beds/bed plan.md')).toBe('@"beds/bed plan.md"');
  expect(withMention('Tidy @no please', { start: 5, query: 'no' }, 'notes.md', 8)).toEqual({ text: 'Tidy @notes.md please', caret: 15 });
  expect(withMention('Tidy @no', { start: 5, query: 'no' }, 'notes.md', 8)).toEqual({ text: 'Tidy @notes.md ', caret: 15 });
  expect(mentionParts('Compare @beds/north.md with @"beds/bed plan.md", not sam@example.com or @Sam.')).toEqual([
    { text: 'Compare ' },
    { path: 'beds/north.md' },
    { text: ' with ' },
    { path: 'beds/bed plan.md' },
    { text: ', not sam@example.com or @Sam.' },
  ]);
  expect(mentionedPaths('@a.md and @a.md and @src/')).toEqual(['a.md', 'src/']);
  // A sentence's full stop isn't the file's.
  expect(mentionedPaths('Compare @beds/north.md and @beds/south.md.')).toEqual(['beds/north.md', 'beds/south.md']);
  expect(mentionedPaths('See @beds/. Then')).toEqual(['beds/']);
});

test('@ in a Code chat opens a picker of its workspace files; Enter puts one in, and it goes with the message as Claude Code reads it', async ({ yap, main, shot }) => {
  await script(yap, ECHOES, 'echoes');
  fs.mkdirSync(path.join(GARDEN, 'beds'), { recursive: true });
  fs.writeFileSync(path.join(GARDEN, 'beds', 'north.md'), '# North bed\n');
  fs.writeFileSync(path.join(GARDEN, 'beds', 'south.md'), '# South bed\n');
  fs.writeFileSync(path.join(GARDEN, 'schedule.js'), 'export const days = 2;\n');
  fs.mkdirSync(path.join(GARDEN, 'node_modules', 'dep'), { recursive: true });
  fs.writeFileSync(path.join(GARDEN, 'node_modules', 'dep', 'north.js'), '');
  await codeChat(main);
  const box = main.getByRole('textbox', { name: 'Message' });
  await box.click();
  await box.pressSequentially('Compare @nor');
  const menu = main.getByTestId('mention-menu');
  await expect(menu).toBeVisible();
  // Best first, never a build folder's.
  await expect(menu.getByRole('option').first()).toContainText('north.md');
  await expect(menu.getByRole('option').first()).toContainText('beds');
  await expect(menu).not.toContainText('node_modules');
  await shot(main, '94-the-mention-picker');
  await box.press('Enter');
  await expect(menu).toHaveCount(0);
  await expect(box).toHaveValue('Compare @beds/north.md ');
  // Its chip over the box, as the message carries it.
  await expect(main.getByTestId('chat-mentions').getByText('north.md')).toBeVisible();
  // Keyboard first: ↓ moves, Tab puts it in too; Esc closes without one.
  await box.pressSequentially('and @bed');
  await expect(menu.getByRole('option')).toHaveCount(2);
  await box.press('ArrowDown');
  await expect(menu.getByRole('option').nth(1)).toHaveAttribute('aria-selected', 'true');
  await box.press('Tab');
  await expect(box).toHaveValue('Compare @beds/north.md and @beds/south.md ');
  await box.pressSequentially('or @sch');
  await expect(menu).toBeVisible();
  await box.press('Escape');
  await expect(menu).toHaveCount(0);
  // (One more: a file outside the workspace, beside it.)
  fs.writeFileSync(path.join(GARDEN, '..', 'secret.md'), '# Not the workspace’s\n');
  const said = 'Compare @beds/north.md and @beds/south.md, not @beds/east.md or @../secret.md.';
  await box.fill(said);
  await main.getByRole('button', { name: 'Send', exact: true }).click();
  // Claude Code gets the mentions as written; the sent message shows each as a pill.
  await expect.poll(() => (fs.existsSync(ARGS) ? lastUserText() : ''), { timeout: 20_000 }).toBe(said);
  const pills = thread(main).locator('.cbubble.user').last().getByTestId('chat-mention');
  await expect(pills).toHaveText(['@beds/north.md', '@beds/south.md', '@beds/east.md', '@../secret.md']);
  // **A mention of a file of the workspace is a link to its view** (15 Nov 2026, as the Claude app's sent message):
  // checked by Rust as an answer's paths are; one that isn't there, or is outside the workspace, stays a pill.
  await expect(pills.nth(0)).toHaveAttribute('data-rel', 'beds/north.md');
  await expect(pills.nth(1)).toHaveAttribute('data-rel', 'beds/south.md');
  await expect(pills.nth(0)).toHaveAttribute('role', 'link');
  await expect(pills.nth(0)).toHaveClass(/md-filelink/);
  for (const i of [2, 3]) {
    await expect(pills.nth(i)).not.toHaveClass(/md-filelink/);
    expect(await pills.nth(i).getAttribute('data-rel')).toBeNull();
  }
  await shot(main, '95-a-message-with-mentions');
  // A click opens it beside the chat; Enter on another opens that one.
  await pills.nth(1).click();
  const fileTab = main.getByTestId('chat-file');
  await expect(fileTab).toHaveAttribute('data-rel', 'beds/south.md');
  await expect(fileTab.getByTestId('chat-file-body')).toContainText('# South bed');
  await shot(main, '96-a-mention-opened');
  await theme(yap, main, 'dark');
  await shot(main, '97-a-mention-opened-dark');
  await theme(yap, main, 'light');
  await pills.nth(0).focus();
  await main.keyboard.press('Enter');
  await expect(fileTab).toHaveAttribute('data-rel', 'beds/north.md');
  await main.getByTestId('chat-doc').getByRole('button', { name: 'Close the panel' }).click();
});

test('@ in a plain chat is just an @: no picker', async ({ main }) => {
  await openView(main, 'Chat');
  await toSide(main, 'Chat');
  await main.getByRole('button', { name: 'New chat' }).click();
  const box = main.getByRole('textbox', { name: 'Message' });
  await box.click();
  await box.pressSequentially('Ask @not');
  await expect(main.getByTestId('mention-menu')).toHaveCount(0);
});

test('a message typed in a Code chat on the plan goes straight to its session, and its own words are the answer', async ({ yap, main, shot }) => {
  await script(yap, WATERING, 'watering');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'Add a watering schedule to notes.md.');
  // Its session: their words its brief, on the chat's own model, marked as theirs.
  const agent = await newAgent(yap, before);
  expect(agent).toMatchObject({ folder: 'garden-planner', brief: 'Add a watering schedule to notes.md.', model: 'claude-haiku-5-5', mode: 'auto' });
  expect(agent.turnList[0]).toMatchObject({ n: 1, direct: true, request: 'Add a watering schedule to notes.md.', title: 'Add a watering schedule to notes.md' });
  const done = await ended(yap, agent.id);
  expect(fs.readFileSync(path.join(GARDEN, 'notes.md'), 'utf8')).toBe(NOTES1);
  const args = argsSeen();
  expect(args).toHaveLength(1);
  expect(after(args[0], '--model')).toBe('claude-haiku-5-5');
  expect(after(args[0], '--permission-mode')).toBe('auto');
  expect(args[0]).toContain('--replay-user-messages');
  // The chat: their message, its report line, and its own final words — no
  // "On it" of Chat's, and no second-hand telling.
  const messages = await messagesOf(yap, done.conversation, 3);
  expect(messages.map((m) => m.kind || m.role)).toEqual(['user', 'agentReport', 'assistant']);
  expect(messages[2].text).toBe(DONE1);
  expect(messages[2].model).toMatchObject({ provider: 'claude-plan' });
  // The thread: the message, its session's work under it, then the answer.
  await expect(thread(main).locator('.cbubble.assistant')).toHaveText([DONE1]);
  // (Its work is drawn once its log is read: a moment after the thread.)
  // (6 Dec 2026, as the Claude app ends a turn: no "Agent done" line, its answer and then "Edited N files".)
  await expect.poll(() => laidOut(main)).toEqual(['you', 'work', 'answer', 'changes']);
  const work = thread(main).getByTestId('chat-agent-work');
  await expect(work.getByTestId('chat-agent-work-said')).toHaveText(["I'll add the watering schedule to notes.md."]);
  await expect(work.getByTestId('chat-agent-work-steps').locator('.wtext')).toHaveText([/^Edited notes\.md\s*\+1$/]);
  await expect(thread(main).getByTestId('chat-agent-report')).toHaveCount(0);
  const changes = thread(main).getByTestId('chat-turn-changes');
  await expect(changes.locator('.chead')).toHaveText('Edited 1 file');
  await expect(changes.getByTestId('chat-turn-change')).toHaveText([/^\s*notes\.md\s*\+1\s*$/]);
  await expect(changes.getByTestId('chat-turn-changes-view')).toHaveText(/View changes\s*\+1/);
  // **No tab opens by itself** (14 Nov 2026): that's the chat talking, as in Claude Code's own app — not an
  // agent sent out. Nor is it in "Agents working" above the chats (its own row there has its dot).
  await expect(tab(main)).toHaveCount(0);
  await expect(main.getByTestId('chat-running-agents')).toHaveCount(0);
  await shot(main, '01-a-code-chat-works-directly');

  // The next message: the same session's next turn, on --resume.
  await script(yap, MINIMAP_TURN, 'minimap');
  await send(main, 'could you add a minimap button for it as well?');
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).turnList.length, { timeout: 20_000 }).toBe(2);
  const again = await (async () => {
    await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).turnList[1].status, { timeout: 30_000 }).toBe('done');
    return ended(yap, agent.id);
  })();
  expect((await agents(yap)).length).toBe(before + 1);
  expect(again.turnList[1]).toMatchObject({ n: 2, direct: true, request: 'could you add a minimap button for it as well?' });
  expect(after(argsSeen()[1], '--resume')).toBe(again.session);
  expect(after(argsSeen()[1], '--model')).toBe('claude-haiku-5-5');
  const then = await messagesOf(yap, done.conversation, 6);
  expect(then.map((m) => m.kind || m.role)).toEqual(['user', 'agentReport', 'assistant', 'user', 'agentReport', 'assistant']);
  expect(then[5].text).toBe(DONE2);
  await expect(thread(main).locator('.cbubble.assistant')).toHaveText([DONE1, DONE2]);
  await expect.poll(() => laidOut(main)).toEqual(['you', 'work', 'answer', 'changes', 'you', 'work', 'answer', 'changes']);
  await expect(thread(main).getByTestId('chat-turn-changes').nth(1).getByTestId('chat-turn-change')).toHaveText([/^\s*minimap\.js\s*New\s*\+\d+\s*$/]);
  await expect(tab(main)).toHaveCount(0);
  await shot(main, '02-its-next-message-its-next-turn');
  // **View changes**: that turn's changes beside the chat, diffs only (ChangesTab, 6 Dec 2026, as the Claude app's):
  // its file, both line numbers, the lines it added — never the turn's whole record.
  await thread(main).getByTestId('chat-turn-changes').nth(1).getByTestId('chat-turn-changes-view').click();
  const diffs = main.getByTestId('chat-changes');
  await expect(diffs).toBeVisible();
  await expect(diffs).toHaveAttribute('data-turn', '2');
  await expect(diffs.getByTestId('chat-changes-sum')).toHaveText(/^1 file\s*\+\d+\s*$/);
  await expect(diffs.getByTestId('chat-changes-file')).toHaveCount(1);
  await expect(diffs.getByTestId('chat-changes-file')).toHaveAttribute('data-file', 'minimap.js');
  const added = diffs.getByTestId('chat-changes-diff').locator('.dl.add');
  await expect(added.first()).toHaveAttribute('data-new', '1');
  await expect(added.first()).toHaveAttribute('data-old', '');
  await expect(tab(main)).toHaveCount(0);
  await shot(main, '02b-view-changes');
  // Viewed: the circle folds it, ticked.
  await diffs.getByTestId('chat-changes-viewed').click();
  await expect(diffs.getByTestId('chat-changes-file')).toHaveAttribute('data-open', 'false');
  await expect(diffs.getByTestId('chat-changes-file')).toHaveAttribute('data-viewed', 'true');
  await expect(diffs.getByTestId('chat-changes-diff')).toHaveCount(0);
  await diffs.getByRole('button', { name: 'Close the panel' }).click();

  // No line of its own above a turn that finished (6 Dec 2026). The chat's Agent panel (as /agents opens it) lists
  // the agents at work for the chat — none sent here yet: the chat's own turns are no agents; the header adds up all
  // the chat used.
  await expect(thread(main).getByTestId('chat-agent-pill')).toHaveCount(0);
  await yap.invoke('plugin:event|emit', { event: 'yap-agent-open', payload: { id: agent.id, conversation: done.conversation } });
  await expect(tab(main).getByTestId('chat-agent-panel')).toBeVisible();
  await expect(tab(main).getByTestId('chat-agent-row')).toHaveCount(0);
  await expect(tab(main).getByTestId('chat-agent-panel-empty')).toHaveText('No agents yet. Claude sends one when part of the work needs it.');
  await expect(tab(main).getByTestId('chat-agent-total-cost').locator('.tv')).toHaveText('≈ $0.05');
  await shot(main, '03-no-agents-yet');
  await tab(main).getByRole('button', { name: 'Close the panel' }).click();
});

test('the chat’s own Claude is no agent: “Thinking”, no tab, “Claude is working” on the bar — and the helpers it sends are the panel’s rows', async ({ yap, main, shot }) => {
  test.setTimeout(120_000);
  await script(yap, SENDS_A_HELPER, 'sends-a-helper');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'Check the notes for me.');
  const agent = await newAgent(yap, before);
  // Its first line is the chat thinking, as Chat's own turn says it — not "Starting Claude Code" on every message.
  await expect(thread(main).getByTestId('chat-agent-work').locator('[data-busy="true"] .wtext')).toHaveText('Thinking', { timeout: 20_000 });
  expect((await yap.invoke('agent_get', { id: agent.id })).log.some((e) => e.step === 'Starting Claude Code')).toBe(false);
  // **The lead** on its line (14 Nov 2026): its crew character in a captain's cap, conducting — never an agent's walk — and
  // how long it's worked, as Claude Code's own working line ("3m 44s · 9.4k tokens").
  const lead = thread(main).getByTestId('chat-lead').first();
  await expect(lead).toBeVisible();
  await expect(lead).toHaveAttribute('data-prop', 'lead');
  await expect(lead).toHaveAttribute('data-pose', 'working');
  await expect(lead.locator('.c-cap')).toHaveCount(1);
  await expect(thread(main).getByTestId('chat-lead-clock').first()).toHaveText(/^\d+s/);
  await shot(main, '61-the-lead-at-work');
  // No tab of its own, nothing in "Agents working"; the bar: "Claude is working", never "1 agent working".
  await expect(tab(main)).toHaveCount(0);
  await expect(main.getByTestId('chat-running-agents')).toHaveCount(0);
  await expect.poll(async () => (await yap.invoke('bar_status')).chats, { timeout: 20_000 }).toBe(1);
  expect((await yap.invoke('bar_status')).agents).toBe(0);
  await expect(yap.overlay.getByTestId('bar-agents')).toHaveText('Claude is working');
  await shot(yap.overlay, '60-bar-claude-is-working');

  const done = await ended(yap, agent.id);
  await messagesOf(yap, done.conversation, 3);
  await expect(thread(main).locator('.cbubble.assistant')).toHaveText([HELPED]);
  await expect.poll(async () => (await yap.invoke('bar_status')).chats).toBe(0);
  // Its turn over, the lead's gone: the answer is all there is.
  await expect(thread(main).getByTestId('chat-lead')).toHaveCount(0);
  await expect(tab(main)).toHaveCount(0);

  // **The helper it sent is the agent**: in the panel (as /agents opens it), a row of its own — what it was asked,
  // how many steps it took, opening to them.
  await yap.invoke('plugin:event|emit', { event: 'yap-agent-open', payload: { id: agent.id, conversation: done.conversation } });
  const rows = tab(main).getByTestId('chat-agent-row');
  await expect(rows).toHaveCount(1);
  await expect(rows.first()).toHaveAttribute('data-kind', 'helper');
  await expect(rows.first()).toHaveAttribute('data-state', 'finished');
  await expect(rows.first().getByTestId('chat-agent-row-title')).toHaveText('Check the notes');
  await expect(rows.first().getByTestId('chat-agent-row-sub')).toHaveText('Helper');
  await expect(rows.first().getByTestId('chat-agent-row-line')).toHaveText('2 steps');
  await expect(rows.first().getByTestId('chat-agent-row-menu')).toHaveCount(0);
  await rows.first().getByTestId('chat-agent-row-fold').click();
  await expect(rows.first().getByTestId('chat-agent-row-steps').getByTestId('chat-agent-work-row').locator('.rtext')).toHaveText(['Read notes.md', 'Edited notes.md']);
  await shot(main, '61-a-helper-is-the-panels-row');

  // **A click on its row opens the helper's own view** (15 Nov 2026, as the Claude app opens a background task):
  // its row's character, "Helper", how long it took, its steps (an edit opening to its diff), and what it came
  // back with.
  const rowFace = rows.first().getByTestId('chat-agent-row-avatar');
  const looks = {};
  for (const a of ['data-character', 'data-prop', 'data-pose']) looks[a] = (await rowFace.getAttribute(a)) ?? '';
  await rows.first().locator('> button.rhead').click();
  const view = taskView(main);
  await expect(view).toHaveAttribute('data-kind', 'helper');
  await expect(view.getByTestId('chat-task-title')).toHaveText('Check the notes');
  await expect(view.getByTestId('chat-task-sub')).toHaveText('Helper');
  const face = view.getByTestId('chat-task-avatar');
  for (const [a, v] of Object.entries(looks)) await expect(face).toHaveAttribute(a, v);
  await expect(face).toHaveAttribute('data-pose', 'done');
  await expect(view.getByTestId('chat-task-clock')).toHaveText(/^0:0[4-9]$/);
  await expect(view.getByTestId('chat-task-stop')).toHaveCount(0);
  const steps = view.getByTestId('chat-task-work').getByTestId('chat-agent-work-row');
  await expect(steps.locator('.rtext')).toHaveText(['Read notes.md', 'Edited notes.md']);
  await steps.nth(1).locator('button.rhead').click();
  await expect(view.getByTestId('chat-task-work')).toContainText('Checked');
  await expect(view.getByTestId('chat-task-report-title')).toHaveText('Helper done');
  await expect(view.getByTestId('chat-task-report-text')).toHaveText('The notes are in order.');
  await expect(view.getByTestId('chat-task-report-counts')).toHaveText('2 steps');
  await shot(main, '62-a-helpers-own-view');
  await theme(yap, main, 'dark');
  await shot(main, '63-a-helpers-own-view-dark');
  await theme(yap, main, 'light');
  // Its tab in the panel's row, beside the agent's; the panel as it was behind it.
  await main.getByTestId('chat-panel-tab').filter({ hasText: 'garden-planner' }).click();
  await expect(rows.first()).toHaveAttribute('data-open', 'true');
  await main.getByTestId('chat-panel-tab').filter({ hasText: 'Check the notes' }).click();
  await expect(taskView(main)).toBeVisible();
  await view.getByRole('button', { name: 'Close the panel' }).click();
});


test('a message while it works is handed to it at once: the same turn, one answer', async ({ yap, main }) => {
  await script(yap, SLOWISH, 'slowish');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'Read notes.md.');
  const agent = await newAgent(yap, before);
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).status, { timeout: 20_000 }).toBe('running');
  await send(main, 'Keep the headings as they are.');
  // With it now: the thread says so, live, under the first message.
  await expect(thread(main).getByTestId('chat-agent-work').locator('[data-busy="true"] .wtext')).toHaveText('Your note is with the agent: it reads it at its next step');
  const done = await ended(yap, agent.id, 40_000);
  expect(done.turnList.map((t) => [t.n, t.status, !!t.direct])).toEqual([[1, 'done', true]]);
  expect(done.turnList[0].request).toBe('Read notes.md.\n\nKeep the headings as they are.');
  expect(argsSeen()).toHaveLength(1);
  // Both messages, one report line, one answer in its own words.
  const messages = await messagesOf(yap, done.conversation, 4);
  expect(messages.map((m) => m.kind || m.role)).toEqual(['user', 'user', 'agentReport', 'assistant']);
  expect(messages[3].text).toContain('Read notes.md. Noted: Keep the headings as they are.');
  // (It changed nothing: its answer is all there is, with no "Agent done" line.)
  await expect.poll(() => laidOut(main)).toEqual(['you', 'work', 'you', 'answer']);
  // (A tool call was out: it went at once, never queued — and shows it was read.)
  await expect(queuedBubble(main)).toHaveCount(0);
  await expect(ticksOf(main)).toHaveAttribute('data-state', 'read');
});

// 16 Nov 2026, from a Code chat whose Claude lost its research helper at every reply's end, and whose next reply was cut
// off 3 s in by Claude Code's own empty turn about the stopped helper (agents/runner.rs `take_result`, runner/background.rs).
test('work Claude leaves in the background is waited for: its answer, “Waiting for background work”, then what came back; a stopped task never cuts the next answer off', async ({ yap, main, shot }) => {
  test.setTimeout(120_000);
  await script(yap, BACKGROUND_HELPER, 'background-helper');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'Which seed supplier is cheapest?');
  const agent = await newAgent(yap, before);
  // Its answer is in, and it waits for the helper: the lead's line says so, the turn still at work.
  await expect(thread(main).getByTestId('chat-agent-work')).toContainText('Waiting for background work (1 helper)', { timeout: 20_000 });
  await expect(thread(main).getByTestId('chat-agent-work')).toContainText(HELPER_STARTED);
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id)?.waiting?.what).toBe('1 helper');
  expect((await agents(yap)).find((j) => j.id === agent.id).status).toBe('running');
  await shot(main, '130-background-waiting');
  // Back: Claude Code's own turn on it is the rest of the answer — one turn, its answer what came back (what Claude said
  // before it waited stays in its work, as shown meanwhile), never shown twice.
  const done = await ended(yap, agent.id, 40_000);
  expect(done.turnList.map((t) => [t.n, t.status])).toEqual([[1, 'done']]);
  expect(done.waiting).toBeUndefined();
  const messages = await messagesOf(yap, done.conversation, 3);
  expect(messages.at(-1).text).toBe(HELPER_BACK);
  await expect.poll(() => laidOut(main)).toEqual(['you', 'work', 'answer']);
  await expect(thread(main).getByTestId('chat-agent-work-said')).toHaveText([HELPER_STARTED]);
  await expect(thread(main).locator('.cbubble.assistant', { hasText: HELPER_BACK })).toHaveCount(1);
  await shot(main, '131-background-back');

  // The next message, on a session resumed after a task of its stopped: Claude Code's empty turn of its own about it
  // comes 0.1 s in and isn't the answer — the input stays open while it works on past 15 s, and its answer is whole.
  await script(yap, RESUMED_AFTER_STOP, 'resumed-after-stop');
  await send(main, 'Now read notes.md.');
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id)?.turnList?.length, { timeout: 20_000 }).toBe(2);
  const second = await (async () => {
    await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id)?.turnList?.[1]?.status, { timeout: 60_000 }).toMatch(/^(done|failed|stopped)$/);
    return (await agents(yap)).find((j) => j.id === agent.id);
  })();
  expect(second.turnList[1].status).toBe('done');
  const all = await messagesOf(yap, done.conversation, 6);
  expect(all.at(-1).text).toBe('Answer to: Now read notes.md.');
  // The stopped task: one quiet line in that turn's work.
  await expect(thread(main).getByTestId('chat-agent-work-notice')).toHaveText('Background work from before was stopped before it finished');
  await shot(main, '132-background-stopped-line');
});

// 18 Nov 2026: the maintainer's Code chat said "Waiting for background work (1 helper) · 11m" while its Agent panel had
// no running row for the helper (its log was full and kept nothing newer: agents/store.rs `log_cut`).
test('the Agent panel: a helper sent in the background is under Running while it works — its clock, its step, a live bar — then in Finished today once back', async ({ yap, main, shot }) => {
  test.setTimeout(120_000);
  await script(yap, BACKGROUND_FOR_THE_PANEL, 'background-for-the-panel');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'Audit the watering rules while you tidy the notes.');
  const agent = await newAgent(yap, before);
  await expect(thread(main).getByTestId('chat-agent-work')).toContainText('Waiting for background work (1 helper)', { timeout: 20_000 });
  // The chat's Agent panel (as /agents opens it).
  await yap.invoke('plugin:event|emit', { event: 'yap-agent-open', payload: { id: agent.id, conversation: agent.conversation } });
  const helper = tab(main).locator('[data-testid="chat-agent-row"][data-kind="helper"]');
  await expect(helper).toHaveCount(1, { timeout: 20_000 });
  await expect(helper).toHaveAttribute('data-state', 'running');
  await expect(helper).toHaveAttribute('data-variant', 'running');
  await expect(tab(main).locator('[data-testid="chat-agent-group"][data-group="running"] [data-testid="chat-agent-group-head"]')).toHaveText('Running · 1');
  await expect(helper.getByTestId('chat-agent-row-title')).toHaveText(AUDIT_TITLE);
  await expect(helper.getByTestId('chat-agent-row-sub')).toHaveText('Helper');
  await expect(helper.getByTestId('chat-agent-row-line')).toHaveText('Reading notes.md', { timeout: 10_000 });
  await expect(helper.getByTestId('chat-agent-row-avatar')).toHaveAttribute('data-pose', 'working');
  await expect(helper.getByTestId('chat-agent-row-bar')).toHaveAttribute('data-kind', 'live');
  // Its clock ticks, in the Code teal.
  const clock = helper.getByTestId('chat-agent-row-clock');
  await expect(clock).toHaveText(/^0:\d\d$/);
  const first = await clock.textContent();
  await expect.poll(() => clock.textContent(), { timeout: 5_000 }).not.toBe(first);
  await shot(main, '135-background-helper-running');
  await theme(yap, main, 'dark');
  await shot(main, '136-background-helper-running-dark');
  await theme(yap, main, 'light');
  // Back: Finished today, two lines — Helper · 1 step · its time, a ✓ — and Running gone.
  await ended(yap, agent.id, 40_000);
  await expect(helper).toHaveAttribute('data-state', 'finished', { timeout: 10_000 });
  await expect(helper).toHaveAttribute('data-variant', 'compact');
  await expect(tab(main).locator('[data-testid="chat-agent-group"][data-group="running"]')).toHaveCount(0);
  await expect(tab(main).locator('[data-testid="chat-agent-group"][data-group="finished"] [data-testid="chat-agent-group-head"]')).toHaveText('Finished today · 1');
  await expect(helper.getByTestId('chat-agent-row-line')).toHaveText('1 step');
  await expect(helper.getByTestId('chat-agent-row-stats')).toHaveText(/^0:\d\d$/);
  await expect(helper.getByTestId('chat-agent-row-mark')).toHaveText('✓');
  await shot(main, '137-background-helper-finished');
  await theme(yap, main, 'dark');
  await shot(main, '138-background-helper-finished-dark');
  await theme(yap, main, 'light');
  // Its own view: what it came back with.
  await helper.locator('> button.rhead').click();
  await expect(taskView(main).getByTestId('chat-task-report-text')).toHaveText('Two watering rules clash.');
  await taskView(main).getByRole('button', { name: 'Close the panel' }).click();
});

/** A turn that reworks beds.js in two places (a line taken out, lines added) and writes a new legend.md. */
const BEDS_DONE = 'Done. The beds are reworked and there is a legend.';
const BEDS_AFTER = `${Array.from({ length: 11 }, (_, i) => `// bed note ${i + 1}`).join('\n')}\nconst beds = [\n  { name: 'North border', size: 6 },\n  { name: 'Herb spiral', size: 2 },\n];\n`;
const LEGEND_MD = '# Legend\n\n- Green: watered today\n- Brown: needs water\n';
const BEDS_REWORK = [
  { _wait_user: true },
  { _dump_args: ARGS },
  init(),
  said('b1', [{ type: 'tool_use', id: 'toolu_beds', name: 'Edit', input: { file_path: '{{cwd}}\\beds.js', old_string: "{ name: 'North', size: 4 },", new_string: "{ name: 'North border', size: 6 },\n  { name: 'Herb spiral', size: 2 }," } }]),
  { _hook: { event: 'PreToolUse', input: { tool_name: 'Edit', tool_use_id: 'toolu_beds', tool_input: { file_path: 'beds.js' } } } },
  { _write_file: { path: 'beds.js', text: BEDS_AFTER } },
  {
    type: 'user',
    message: { role: 'user', content: [{ type: 'tool_result', tool_use_id: 'toolu_beds', content: 'The file beds.js has been updated.' }] },
    tool_use_result: {
      filePath: 'beds.js',
      structuredPatch: [
        { oldStart: 12, oldLines: 3, newStart: 12, newLines: 4, lines: [' const beds = [', "-  { name: 'North', size: 4 },", "+  { name: 'North border', size: 6 },", "+  { name: 'Herb spiral', size: 2 },", ' ];'] },
        { oldStart: 40, oldLines: 3, newStart: 41, newLines: 3, lines: [' export function water(bed) {', '-  return bed.size * 2;', '+  return bed.size * 3;', ' }'] },
      ],
      userModified: false,
      replaceAll: false,
    },
    parent_tool_use_id: null,
    session_id: '{{session_id}}',
  },
  said('b2', [{ type: 'tool_use', id: 'toolu_leg', name: 'Write', input: { file_path: '{{cwd}}\\legend.md', content: LEGEND_MD } }]),
  { _hook: { event: 'PreToolUse', input: { tool_name: 'Write', tool_use_id: 'toolu_leg', tool_input: { file_path: 'legend.md' } } } },
  { _write_file: { path: 'legend.md', text: LEGEND_MD } },
  toolResult('toolu_leg', 'File created successfully at: legend.md'),
  said('b3', [{ type: 'text', text: BEDS_DONE }], 'end_turn'),
  result(BEDS_DONE, 0.04),
  { _wait_user: true },
];

test('View changes: the turn’s diffs only, as the Claude app’s viewer — both line numbers, the lines left alone, viewed, open', async ({ yap, main, shot }) => {
  await script(yap, BEDS_REWORK, 'beds-rework');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'Rework the beds and add a legend.');
  const agent = await newAgent(yap, before);
  await ended(yap, agent.id);
  await expect(thread(main).locator('.cbubble.assistant').last()).toHaveText(BEDS_DONE);
  const box = thread(main).getByTestId('chat-turn-changes').last();
  await expect(box.locator('.chead')).toHaveText('Edited 2 files');
  await box.getByTestId('chat-turn-changes-view').click();
  const diffs = main.getByTestId('chat-changes');
  await expect(diffs).toBeVisible();
  await expect(diffs.getByTestId('chat-changes-sum')).toHaveText(/^2 files\s*\+7\s*−2\s*$/);
  const beds = diffs.locator('[data-testid="chat-changes-file"][data-file="beds.js"]');
  // The lines left alone above the first part and between the two, from Claude Code's own patch.
  await expect(beds.getByTestId('chat-changes-unmodified')).toHaveText([/11 unmodified lines/, /25 unmodified lines/]);
  // Both numbers: a line taken out has its number before, one added its number after.
  await expect(beds.locator('.dl.del').first()).toHaveAttribute('data-old', '13');
  await expect(beds.locator('.dl.del').first()).toHaveAttribute('data-new', '');
  await expect(beds.locator('.dl.add')).toHaveCount(3);
  await expect(beds.locator('.dl.add').nth(1)).toHaveAttribute('data-new', '14');
  await expect(beds.locator('.dl.ctx').first()).toHaveAttribute('data-old', '12');
  // The replaced part of a changed line is marked.
  await expect(beds.locator('.dl.add .chg').first()).toBeVisible();
  // The new file, whole, from line 1.
  const legend = diffs.locator('[data-testid="chat-changes-file"][data-file="legend.md"]');
  await expect(legend.locator('.ctag')).toHaveText('New');
  await expect(legend.locator('.dl.add')).toHaveCount(4);
  await shot(main, '90-view-changes');
  await theme(yap, main, 'dark');
  await shot(main, '90b-view-changes-dark');
  await theme(yap, main, 'light');
  // Its files' list jumps to one.
  await diffs.getByTestId('chat-changes-list').click();
  await expect(diffs.getByTestId('chat-changes-files').locator('li')).toHaveCount(2);
  await diffs.getByTestId('chat-changes-list').click();
  // Open: a workspace file where its links open (Yap's file view), at its first changed line.
  await beds.getByTestId('chat-changes-open').click();
  const file = main.getByTestId('chat-file');
  await expect(file).toHaveAttribute('data-rel', 'beds.js');
  await expect(file).toHaveAttribute('data-line', '13');
  // Fold all, then each opens again.
  await main.getByTestId('chat-file').getByRole('button', { name: 'Close the panel' }).click();
  await box.getByTestId('chat-turn-changes-view').click();
  await diffs.getByTestId('chat-changes-fold-all').click();
  await expect(diffs.locator('[data-testid="chat-changes-file"][data-open="true"]')).toHaveCount(0);
  await diffs.getByTestId('chat-changes-fold-all').click();
  await expect(diffs.locator('[data-testid="chat-changes-file"][data-open="true"]')).toHaveCount(2);
  await diffs.getByRole('button', { name: 'Close the panel' }).click();

  // **Open in terminal**, from the chat's ⋯ (its own Claude Code session, in its folder; a test run opens none).
  await main.getByRole('button', { name: /^More for Rework the beds/ }).click();
  const menu = main.locator('[data-context-menu]');
  const terminal = menu.getByRole('menuitem', { name: 'Open in terminal' });
  await expect(terminal).toBeVisible();
  await expect(terminal).not.toHaveAttribute('aria-disabled', 'true');
  await shot(main, '90c-open-in-terminal');
  await terminal.click();
  await expect(menu).toHaveCount(0);
  await expect(main.getByText("Couldn't open the terminal")).toHaveCount(0);
});

test('core/agents.js: a turn ends as the Claude app ends one — the report once, "Edited N files", the pictures alone', () => {
  // 6 Dec 2026: Claude wrote its report, called the next-step box, then wrote the report again, reworded: the thread
  // showed it in the work and again as the answer.
  const ev = (o) => ({ id: 'a1', status: 'running', turn: 1, ts: 1, ...o });
  const draft = 'I compared our planting guide with the seed catalogue and built the gaps, in three local commits. Where we stood: the beds, the watering rota and the frost dates were in already.';
  const final = 'I compared our planting guide with the seed catalogue and built what was missing, in three commits. Where we stood: we had the beds, the watering rota and the frost dates already.';
  expect(draftOf(draft, final)).toBe(true);
  // Short words, or other words, are never a draft.
  expect(draftOf('Done.', 'Done.')).toBe(false);
  expect(draftOf('Now the tests, then I commit the third batch of the planting guide work.', final)).toBe(false);
  const log = [ev({ step: 'Running the tests', command: 'npm test', call: 'c1' }), ev({ said: draft }), ev({ step: 'Wrapping up', call: 'c2' }), ev({ said: final })];
  // The work: its stretch, never the draft nor the final words (they're the answer).
  expect(workOf(log, final).map((x) => x.kind)).toEqual(['work']);
  expect(timelineOf(log, final).filter((x) => x.kind === 'said')).toEqual([]);
  // Words after which it worked on are kept, as words between steps always are.
  const between = [ev({ said: draft }), ev({ step: 'Editing notes.md', file: 'notes.md', call: 'c3' }), ev({ step: 'Wrapping up', call: 'c2' }), ev({ said: final })];
  expect(workOf(between, final).map((x) => x.kind)).toEqual(['said', 'work']);
  // While it works nothing is taken out.
  expect(workOf(log, '').map((x) => x.kind)).toEqual(['work', 'said', 'said']);

  // Its report: the chat's own Claude's turn (not a plan waiting) has no line of its own.
  const agent = { id: 'a1', turnList: [{ n: 2, direct: true, status: 'done', files: ['notes.md'], reportMessageId: 'chat:4:6' }, { n: 3, direct: true, plan: true, status: 'done', reportMessageId: 'chat:4:8' }, { n: 4, status: 'done', reportMessageId: 'chat:4:10' }] };
  expect(directReport({ id: 'chat:4:6' }, agent)?.n).toBe(2);
  expect(directReport({ id: 'chat:4:8' }, agent)).toBeNull();
  expect(directReport({ id: 'chat:4:10' }, agent)).toBeNull();
  expect(directReport({ id: 'chat:4:6' }, null)).toBeNull();

  // "Edited N files": each file with its lines added and removed, a new one marked, a name two share with its folder.
  const turn = { files: ['notes.md', 'src/a/index.js', 'src/b/index.js', 'tools/build.py'], created: ['tools/build.py'], byCommand: [{ file: 'src/b/index.js', new: false }] };
  const diffs = [
    ev({ diff: { file: 'notes.md', kind: 'edit', added: 4, removed: 1, lines: ['+a'] } }),
    ev({ diff: { file: 'notes.md', kind: 'edit', added: 2, removed: 0, lines: ['+b'] } }),
    ev({ diff: { file: 'src/a/index.js', kind: 'new', added: 12, removed: 0, lines: ['+c'] } }),
  ];
  const c = turnChanges(turn, diffs);
  expect(c.rows.map((r) => [r.name, r.dir, r.added, r.removed, r.made, r.byCommand, r.diffs.length])).toEqual([
    ['notes.md', '', 6, 1, null, null, 2],
    ['index.js', 'src/a', 12, 0, 'new', null, 1],
    ['index.js', 'src/b', 0, 0, null, 'changed', 0],
    ['build.py', '', 0, 0, 'new', null, 0],
  ]);
  expect([c.added, c.removed]).toEqual([18, 1]);
  // The workspace's files first, then those outside it (a scratch script in another folder), each in order.
  const mixed = turnChanges({ files: ['D:\\scratch\\patch1.py', 'notes.md', '/tmp/patch2.py', 'src/app.js'] }, []);
  expect(mixed.rows.map((r) => [r.name, r.outside])).toEqual([['notes.md', false], ['app.js', false], ['patch1.py', true], ['patch2.py', true]]);
  expect(turnChanges({ files: [] }, []).rows).toEqual([]);
  expect([changesTitle(1), changesTitle(4)]).toEqual(['Edited 1 file', 'Edited 4 files']);
  // The Changes tab's rows (as the Claude app's diff viewer): both line numbers, and the lines left alone between
  // the parts and above the first — from Claude Code's own patch.
  const patch = { kind: 'edit', lines: ['@@ -122,3 +122,5 @@', ' a', ' b', '+c', '+d', ' e', '@@ -162,2 +166,3 @@', ' f', '-g', '+h', '+i'] };
  expect(hunkRows(patch).map((r) => [r.mark, r.old, r.new, r.lines ?? ''])).toEqual([
    ['gap', null, null, 121],
    ['ctx', 122, 122, ''],
    ['ctx', 123, 123, ''],
    ['add', null, 124, ''],
    ['add', null, 125, ''],
    ['ctx', 124, 126, ''],
    ['gap', null, null, 39],
    ['ctx', 162, 166, ''],
    ['del', 163, null, ''],
    ['add', null, 167, ''],
    ['add', null, 168, ''],
  ]);
  // A file written whole: from 1, nothing before; a patch from the top: no band above it.
  expect(hunkRows({ kind: 'new', lines: ['+x', '+y'] }).map((r) => [r.mark, r.old, r.new])).toEqual([['add', null, 1], ['add', null, 2]]);
  expect(hunkRows({ kind: 'edit', lines: ['@@ -1,1 +1,1 @@', '-x', '+y'] })[0].mark).toBe('del');
  // Parts with no place said: a band between them, its count not known.
  expect(hunkRows({ kind: 'edit', lines: ['-x', '+y', '@', '-z'] }).map((r) => [r.mark, r.lines])).toEqual([['del', undefined], ['add', undefined], ['gap', null], ['del', undefined]]);
  expect([unmodifiedLines(121), unmodifiedLines(1), unmodifiedLines(null)]).toEqual(['121 unmodified lines', '1 unmodified line', 'Unmodified lines']);
  // Its report's pictures stay; its files are in the box.
  const shares = [{ items: [{ id: 'p1', path: 'shot.png' }, { path: 'notes.md' }] }, { items: [{ path: 'b.md' }], moreFiles: 2 }];
  expect(picturesOnly(shares)).toEqual([{ items: [{ id: 'p1', path: 'shot.png' }], moreFiles: 0 }]);
});

test('core/agents.js: a quiet line of Yap’s own is an item of its own in the work, never a step of a stretch', () => {
  const ev = (o) => ({ id: 'a1', status: 'running', turn: 1, ts: 1, ...o });
  const items = workOf([ev({ notice: 'Background work from before was stopped before it finished' }), ev({ step: 'Reading notes.md', call: 'c1' })]);
  expect(items.map((x) => x.kind)).toEqual(['notice', 'work']);
  expect(items[0].text).toBe('Background work from before was stopped before it finished');
  expect(items[1].steps.map((s) => s.step)).toEqual(['Reading notes.md']);
});

// 15 Nov 2026, the Claude app's Code tab side by side with a Code chat: its work and words in order — several folded
// lines a turn, each followed by what Claude said —, a message sent mid-turn where Claude read it with the work after it
// under it, the plan as it stood kept above that message, a step's picture paged across the turn's, and the
// transcript view (Normal, Thinking, Verbose) from the chat's ⋯.
test('a long turn reads in order: its words between its lines, a message sent meanwhile where Claude read it, the plan from before it, pictures paged, the transcript view', async ({ yap, main, shot }) => {
  test.setTimeout(120_000);
  await script(yap, IN_ORDER, 'in-order');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'Lay out the beds from the three pictures.');
  const agent = await newAgent(yap, before);
  // On the path's picture, it takes its time: the person writes meanwhile (a call is out: it goes at once).
  await expect(thread(main).getByTestId('chat-agent-work').locator('[data-busy="true"] .wtext')).toHaveText('Reading path.png', { timeout: 20_000 });
  // The plan, live, at the thread's foot (as the Claude app keeps it): the last thing in the thread, under the work,
  // the column's whole width — never inside the work, where it would scroll away as it grows.
  const foot = thread(main).getByTestId('chat-todo-foot');
  await expect(foot.getByTestId('chat-agent-todo-card')).toHaveAttribute('data-live', 'true');
  await expect(thread(main).getByTestId('chat-agent-work').getByTestId('chat-agent-todo-card')).toHaveCount(0);
  expect(await foot.evaluate((f) => f === f.parentElement.lastElementChild)).toBe(true);
  expect(await foot.evaluate((f) => Math.round(f.firstElementChild.getBoundingClientRect().width) === Math.round(f.parentElement.clientWidth))).toBe(true);
  const work = thread(main).getByTestId('chat-agent-work').last();
  expect(await foot.evaluate((f, w) => f.getBoundingClientRect().top >= w.getBoundingClientRect().bottom, await work.elementHandle())).toBe(true);
  // In view while the thread follows the bottom, just above the message box.
  await expect(foot).toBeInViewport();
  await shot(main, '70-a-long-turn-at-work');
  await send(main, 'Keep the herbs by the door.');
  // Read mid-turn: the plan as it stood stays above the message, titled so; the live one goes to the foot, under it.
  await expect(thread(main).getByTestId('chat-agent-work').last().locator('[data-busy="true"] .wtext')).toHaveText('Reading herbs.png', { timeout: 20_000 });
  await expect(thread(main).getByTestId('chat-agent-todo-before')).toHaveAttribute('aria-label', 'Plan from before your last message');
  await expect(foot.getByTestId('chat-agent-todo-card')).toHaveAttribute('data-live', 'true');
  expect(await foot.evaluate((f) => f === f.parentElement.lastElementChild)).toBe(true);
  const herbs = thread(main).locator('.cbubble.user', { hasText: 'Keep the herbs by the door.' });
  expect(await foot.evaluate((f, b) => f.getBoundingClientRect().top >= b.getBoundingClientRect().bottom, await herbs.elementHandle())).toBe(true);
  await shot(main, '70b-the-live-plan-at-the-foot-after-a-message');
  const done = await ended(yap, agent.id, 40_000);
  expect(done.turnList.map((t) => [t.n, t.status])).toEqual([[1, 'done']]);
  // (Both messages, its report's marker — a plain reply's, not drawn —, its answer.)
  expect((await messagesOf(yap, done.conversation, 4)).map((m) => m.kind || m.role)).toEqual(['user', 'user', 'agentReport', 'assistant']);
  await expect(thread(main).locator('.cbubble.assistant')).toHaveText([LAID_OUT]);

  // **In order**: the message, the work up to where Claude read the next one, that message, the work after it, the answer.
  await expect.poll(() => laidOut(main)).toEqual(['you', 'work', 'you', 'work', 'answer']);
  const parts = thread(main).getByTestId('chat-agent-work');
  const first = parts.nth(0);
  const second = parts.nth(1);
  await expect(first).toHaveAttribute('data-part', '0');
  await expect(second).toHaveAttribute('data-part', '1');
  // Several folded lines a turn, each after the words Claude said before it.
  const rows = (work) =>
    work.locator('[data-testid="chat-agent-work-said"], [data-testid="chat-agent-work-steps"]').evaluateAll((els) => els.map((e) => (e.dataset.testid === 'chat-agent-work-said' ? `said: ${e.textContent.trim()}` : `line: ${e.querySelector('.wtext').textContent.trim()}`)));
  expect(await rows(first)).toEqual([`said: ${LOOK_FIRST}`, 'line: Read beds.png', `said: ${LOOK_NEXT}`, 'line: Read path.png']);
  expect(await rows(second)).toEqual([`said: ${NOTED}`, 'line: Read herbs.png']);
  // (Its final words are the answer's alone; its thinking isn't shown in the Normal view.)
  await expect(thread(main).getByTestId('chat-agent-work-thought')).toHaveCount(0);

  // (The turn over: no list at all — not at the foot, not as its record, not the plan from before the message:
  // 6 Dec 2026, as the Claude app, "do we need to have the to-dos once it's done?")
  await expect(thread(main).getByTestId('chat-todo-foot')).toHaveCount(0);
  await expect(thread(main).getByTestId('chat-agent-todo-before')).toHaveCount(0);
  await expect(thread(main).getByTestId('chat-agent-todo-card')).toHaveCount(0);
  await shot(main, '71-in-order-once-its-over');

  // **A step's picture opens the viewer, paged across the turn's**: ‹ 3 of 3 ›, the step's name in the corner.
  await second.getByTestId('agent-step-picture').click();
  const viewer = main.getByTestId('shot-viewer');
  await expect(viewer).toBeVisible();
  await expect(viewer.getByTestId('shot-viewer-count')).toHaveText('3 of 3');
  await expect(viewer.getByTestId('shot-viewer-caption')).toHaveText('Claude · Read herbs.png');
  await shot(main, '72-a-picture-paged');
  await main.keyboard.press('ArrowLeft');
  await expect(viewer.getByTestId('shot-viewer-count')).toHaveText('2 of 3');
  await expect(viewer.getByTestId('shot-viewer-caption')).toHaveText('Claude · Read path.png');
  await viewer.getByRole('button', { name: 'Previous picture' }).click();
  await expect(viewer.getByTestId('shot-viewer-caption')).toHaveText('Claude · Read beds.png');
  // (Round from the first to the last; the arrows never close it.)
  await main.keyboard.press('ArrowLeft');
  await expect(viewer.getByTestId('shot-viewer-count')).toHaveText('3 of 3');
  await viewer.getByRole('button', { name: 'Next picture' }).click();
  await expect(viewer.getByTestId('shot-viewer-count')).toHaveText('1 of 3');
  await expect.poll(() => viewer.locator('img').evaluate((el) => el.naturalWidth), { message: 'the picture to load' }).toBeGreaterThan(0);
  await main.keyboard.press('Escape');
  await expect(viewer).toHaveCount(0);

  // **The transcript view**, from the chat's ⋯: Thinking adds its thinking, in order.
  const view = async (name) => {
    await main.getByRole('button', { name: /^More for Lay out the beds/ }).click();
    const menu = main.locator('[data-context-menu]');
    await menu.getByRole('menuitem', { name: 'Transcript view' }).click();
    await main.locator('[data-context-menu]').last().getByRole('menuitemradio', { name }).click();
    await expect(main.locator('[data-context-menu]')).toHaveCount(0);
  };
  await view('Thinking');
  await expect(first).toHaveAttribute('data-view', 'thinking');
  // (Under how long it took: its block's start in the stream to the block whole. Its words came: no note.)
  await expect(first.getByTestId('chat-agent-work-thought')).toHaveText([new RegExp(`^Thought for \\d+s\\s*${THOUGHT}`)]);
  await expect(first.getByTestId('chat-agent-work-thought')).toHaveAttribute('data-sent', 'true');
  await expect(thread(main).getByTestId('chat-agent-work-thought-not-sent')).toHaveCount(0);
  // (First, before its words: as it came.)
  expect((await rows(first))[0]).toBe(`said: ${LOOK_FIRST}`);
  await expect(first.locator('[data-testid="chat-agent-work-thought"] + [data-testid="chat-agent-work-said"]')).toHaveCount(1);
  await expect(first.getByTestId('chat-agent-work-steps').first()).toHaveAttribute('data-open', 'false');
  await shot(main, '73-the-thinking-view');
  // Verbose: every line open, and every row with something to show.
  await view('Verbose');
  await expect(parts.getByTestId('chat-agent-work-steps')).toHaveCount(3);
  for (const g of await parts.getByTestId('chat-agent-work-steps').all()) await expect(g).toHaveAttribute('data-open', 'true');
  await expect(parts.getByTestId('chat-agent-work-step-picture')).toHaveCount(3);
  await shot(main, '74-the-verbose-view');
  await theme(yap, main, 'dark');
  await shot(main, '75-the-verbose-view-dark');
  await theme(yap, main, 'light');
  // Kept for this chat (its ⋯ says which); Normal again.
  await main.getByRole('button', { name: /^More for Lay out the beds/ }).click();
  await main.locator('[data-context-menu]').getByRole('menuitem', { name: 'Transcript view' }).click();
  await expect(main.locator('[data-context-menu]').last().getByRole('menuitemradio', { name: 'Verbose' })).toHaveAttribute('aria-checked', 'true');
  await main.keyboard.press('Escape');
  await main.keyboard.press('Escape');
  await view('Normal');
  await expect(thread(main).getByTestId('chat-agent-work-thought')).toHaveCount(0);
  await expect(parts.getByTestId('chat-agent-work-step-picture')).toHaveCount(0);

  // Its log kept the thinking (never a phone's: link/code/view.rs) — its own event, no words said.
  const log = (await yap.invoke('agent_get', { id: agent.id })).log;
  expect(log.filter((e) => e.thought).map((e) => [e.thought, e.said ?? null, e.step ?? null])).toEqual([[THOUGHT, null, null]]);
  expect(log.find((e) => e.thought).thoughtMs).toBeGreaterThanOrEqual(1000);
  expect(log.filter((e) => e.read).length).toBe(1);
});

// 16 Nov 2026: on Opus 5.5 and Sonnet 5.5 the Thinking view looked the same as Normal — Claude Code's `-p` stream has
// their thinking blocks with the words empty (the API's default for them; no documented flag, setting or variable
// asks for them there: docs/architecture/yap-code.md). The view says so plainly and shows how long it thought.
test("a model whose thinking Claude Code doesn't send: the Thinking view has how long it thought, and says why there are no words", async ({ yap, main, shot }) => {
  test.setTimeout(90_000);
  await script(yap, UNSENT, 'unsent-thinking');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'Work out the flock.');
  const agent = await newAgent(yap, before);
  await ended(yap, agent.id, 30_000);
  await expect(thread(main).locator('.cbubble.assistant')).toHaveText(['27 sheep.']);
  const work = thread(main).getByTestId('chat-agent-work');
  // Normal: no thinking at all, one stretch and its words.
  await expect(work.getByTestId('chat-agent-work-thought')).toHaveCount(0);
  const view = async (name) => {
    await main.getByRole('button', { name: /^More for Work out the flock/ }).click();
    await main.locator('[data-context-menu]').getByRole('menuitem', { name: 'Transcript view' }).click();
    await main.locator('[data-context-menu]').last().getByRole('menuitemradio', { name }).click();
    await expect(main.locator('[data-context-menu]')).toHaveCount(0);
  };
  await view('Thinking');
  await expect(work).toHaveAttribute('data-view', 'thinking');
  // Where it thought, in order: its time alone (the two in a row one line), the first saying why there are no words.
  const order = () =>
    work.locator('[data-testid="chat-agent-work-thought"] .wthink, [data-testid="chat-agent-work-said"], [data-testid="chat-agent-work-steps"] .wtext').evaluateAll((els) => els.map((e) => (e.classList.contains('wthink') ? 'thought' : e.dataset.testid === 'chat-agent-work-said' ? 'said' : 'line')));
  expect(await order()).toEqual(['thought', 'line', 'thought', 'said']);
  const thoughts = work.getByTestId('chat-agent-work-thought');
  await expect(thoughts.locator('.wthink')).toHaveText([/^Thought for \d+s$/, /^Thought for \d+s$/]);
  for (const t of await thoughts.all()) await expect(t).toHaveAttribute('data-sent', 'false');
  const why = work.getByTestId('chat-agent-work-thought-not-sent');
  await expect(why).toHaveCount(1);
  await expect(why).toHaveText("Claude Code doesn't send this model's thinking to Yap, only how long it thought.");
  await expect(thoughts.first().getByTestId('chat-agent-work-thought-not-sent')).toHaveCount(1);
  // (The others say it on hover.)
  await expect(thoughts.nth(1)).toHaveAttribute('title', /only how long it thought/);
  // Never an empty box: no thought without its line.
  for (const t of await thoughts.all()) expect((await t.textContent()).trim().length).toBeGreaterThan(10);
  await shot(main, '76-thinking-not-sent');
  await theme(yap, main, 'dark');
  await shot(main, '77-thinking-not-sent-dark');
  await theme(yap, main, 'light');
  // Verbose too; Normal again none.
  await view('Verbose');
  await expect(work.getByTestId('chat-agent-work-thought')).toHaveCount(2);
  await view('Normal');
  await expect(work.getByTestId('chat-agent-work-thought')).toHaveCount(0);

  // Its log: each block's time, no words (none came), nothing said.
  const log = (await yap.invoke('agent_get', { id: agent.id })).log;
  const timed = log.filter((e) => e.thoughtMs != null);
  expect(timed.map((e) => [e.thought ?? null, e.said ?? null, e.step ?? null])).toEqual([
    [null, null, null],
    [null, null, null],
    [null, null, null],
  ]);
  expect(timed[0].thoughtMs).toBeGreaterThanOrEqual(1000);
});

// The maintainer, 14 Nov 2026: a message sent while Claude wrote a paragraph came back joined to that answer, and the
// answer shown twice. As in Claude Code's own app it waits now — Queued, × Cancel and edit, Send now — and gets its own.
test('a message while Claude writes waits in the queue, a bubble of its own, then is its own turn with its own answer', async ({ yap, main, shot }) => {
  test.setTimeout(90_000);
  await script(yap, WRITES_SLOWLY, 'writes-slowly');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'Write a paragraph.');
  const agent = await newAgent(yap, before);
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).status, { timeout: 20_000 }).toBe('running');
  await send(main, 'Hello next');
  // Waiting: its own bubble, Queued, with Cancel and edit and Send now; nothing sent to Claude yet.
  await expect(queuedBubble(main)).toHaveCount(1);
  await expect(queuedBubble(main)).toContainText('Hello next');
  await expect(queuedBubble(main)).toContainText('Queued');
  await expect(queuedBubble(main).getByRole('button', { name: 'Send now' })).toBeVisible();
  await shot(main, '90-a-queued-message');
  // Something typed meanwhile stays in the box: the queued message goes with its own words only.
  const box = main.getByRole('textbox', { name: 'Message' });
  await box.fill('A draft, not sent yet');
  // The first turn's answer is its own; then the message goes as the next turn, its own answer.
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).turnList.length, { timeout: 40_000 }).toBe(2);
  await expect(queuedBubble(main)).toHaveCount(0);
  const done = await ended(yap, agent.id, 40_000);
  expect(done.turnList.map((t) => [t.n, t.request])).toEqual([[1, 'Write a paragraph.'], [2, 'Hello next']]);
  const messages = await messagesOf(yap, done.conversation, 6);
  expect(messages.map((m) => m.kind || m.role)).toEqual(['user', 'agentReport', 'assistant', 'user', 'agentReport', 'assistant']);
  expect([messages[2].text, messages[5].text]).toEqual(['Answer to: Write a paragraph.', 'Answer to: Hello next']);
  // Each answer once, each after its own message — never joined, never twice; the second read (✓✓).
  await expect(thread(main).locator('.cbubble.assistant')).toHaveText(['Answer to: Write a paragraph.', 'Answer to: Hello next']);
  await expect(ticksOf(main)).toHaveAttribute('data-state', 'read');
  await expect(box).toHaveValue('A draft, not sent yet');
  await shot(main, '91-each-its-own-answer');
});

// The Claude app's box while Claude works: "Enter to send, Ctrl+Enter to queue for later" (15 Nov 2026). Ctrl+Enter queues
// a message on purpose — even with a tool call out, when Enter hands it to Claude at once — and it goes as the next turn.
test('Ctrl+Enter queues a message for later even with a tool call out: it waits for the turn to end, then is its own turn', async ({ yap, main, shot }) => {
  test.setTimeout(90_000);
  await script(yap, READS_THEN_ANSWERS, 'reads-then-answers');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'Read notes.md.');
  const agent = await newAgent(yap, before);
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).status, { timeout: 20_000 }).toBe('running');
  const box = main.getByRole('textbox', { name: 'Message' });
  // The box says how, as the Claude app's does while it works.
  await expect(box).toHaveAttribute('placeholder', 'Enter to send, Ctrl+Enter to queue for later');
  // A tool call out (Enter would hand it over now): Ctrl+Enter keeps it for later.
  await expect.poll(() => yap.invoke('agent_queue', { conversation: agent.conversation }), { timeout: 15_000 }).toBe('taking');
  await box.fill('Keep the headings as they are.');
  await box.press('Control+Enter');
  await expect(queuedBubble(main)).toHaveCount(1);
  await expect(queuedBubble(main)).toContainText('Keep the headings as they are.');
  await expect(queuedBubble(main).locator('[data-later="true"]')).toHaveCount(1);
  await expect(box).toHaveValue('');
  await shot(main, '93-queued-for-later');
  // Never handed over mid-turn: the first turn ends without it, then it's the next turn, its own answer.
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).turnList.length, { timeout: 40_000 }).toBe(2);
  await expect(queuedBubble(main)).toHaveCount(0);
  const done = await ended(yap, agent.id, 40_000);
  expect(done.turnList.map((t) => [t.n, t.request])).toEqual([[1, 'Read notes.md.'], [2, 'Keep the headings as they are.']]);
  const messages = await messagesOf(yap, done.conversation, 6);
  expect(messages[2].text).not.toContain('Keep the headings');
  expect(messages[5].text).toContain('Answer to: Keep the headings as they are.');
  await expect(ticksOf(main)).toHaveAttribute('data-state', 'read');
});

// The maintainer, 15 Nov 2026: "it's just text" — a question asked out loud (the Voice Assistant's shortcut, the Code
// chat in view) while Claude wrote went into its turn at once, past the queue. It goes through the same queue now.
test('asked out loud while Claude writes: it waits in the queue as a typed message does, then its own turn, its answer read aloud', async ({ yap, main, shot }) => {
  test.setTimeout(90_000);
  await script(yap, WRITES_SLOWLY, 'writes-slowly');
  await setConfig(yap, main, { speakReplies: true, agentsSpeak: 'voice' });
  await yap.invoke('tts_e2e_spoken', { clear: true });
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'Write a paragraph.');
  const agent = await newAgent(yap, before);
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).status, { timeout: 20_000 }).toBe('running');
  await askAloud(yap, 'Hello next');
  // Waiting as a typed one would: its own bubble, Queued, the mic a spoken message has; nothing sent to Claude yet.
  await expect(queuedBubble(main)).toHaveCount(1);
  await expect(queuedBubble(main)).toContainText(/hello next/i);
  await expect(queuedBubble(main)).toContainText('Queued');
  await expect(queuedBubble(main).getByTestId('chat-queued-voice')).toBeVisible();
  expect((await agents(yap)).find((j) => j.id === agent.id).turnList).toHaveLength(1);
  await shot(main, '92-a-spoken-message-queued');
  // The first turn's answer is its own; then it goes as the next turn, its own answer.
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).turnList.length, { timeout: 40_000 }).toBe(2);
  await expect(queuedBubble(main)).toHaveCount(0);
  const done = await ended(yap, agent.id, 40_000);
  expect(done.turnList[1].request).toMatch(/^hello next/i);
  const messages = await messagesOf(yap, done.conversation, 6);
  expect(messages.map((m) => m.kind || m.role)).toEqual(['user', 'agentReport', 'assistant', 'user', 'agentReport', 'assistant']);
  expect([!!messages[0].voice, messages[3].voice]).toEqual([false, true]);
  await expect(thread(main).locator('.cbubble.assistant')).toHaveText(['Answer to: Write a paragraph.', /^Answer to: hello next/i]);
  await expect(ticksOf(main)).toHaveAttribute('data-state', 'read');
  // Asked out loud, its answer read aloud (as said: a full stop added); the typed one's isn't.
  await expect.poll(() => spoken(yap), { timeout: 30_000 }).toEqual([expect.stringMatching(/^Answer to: hello next/i)]);
});

test('a message queued in one chat waits while another is shown, and goes once its chat opens again', async ({ yap, main }) => {
  test.setTimeout(120_000);
  await script(yap, WRITES_SLOWLY, 'writes-slowly');
  // Another chat to look at meanwhile.
  const first = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'Just a chat to look at.');
  await ended(yap, (await newAgent(yap, first)).id, 40_000);
  await expect(thread(main).locator('.cbubble.assistant')).toHaveCount(1, { timeout: 30_000 });
  const other = await main.locator('.conv.active').getAttribute('data-conv');
  const before = (await agents(yap)).length;
  await newCodeChat(main, 'garden-planner');
  await send(main, 'Write a paragraph.');
  const agent = await newAgent(yap, before);
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).status, { timeout: 20_000 }).toBe('running');
  const mine = await main.locator('.conv.active').getAttribute('data-conv');
  await send(main, 'Hello next');
  await expect(queuedBubble(main)).toHaveCount(1);
  // Away while its turn ends and its answer comes in.
  await main.locator(`.conv[data-conv="${other}"]`).click();
  await ended(yap, agent.id, 40_000);
  await expect.poll(async () => (await yap.invoke('chat_get', { id: Number(mine) })).messages.length, { timeout: 30_000 }).toBe(3);
  await new Promise((r) => setTimeout(r, 2500));
  // Nothing went while away; back in its chat, it goes as the next turn.
  expect((await agents(yap)).find((j) => j.id === agent.id).turnList).toHaveLength(1);
  await main.locator(`.conv[data-conv="${mine}"]`).click();
  await expect(queuedBubble(main)).toHaveCount(0, { timeout: 15_000 });
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).turnList.length, { timeout: 30_000 }).toBe(2);
  const done = await ended(yap, agent.id, 40_000);
  const messages = await messagesOf(yap, done.conversation, 6);
  expect(messages[5].text).toBe('Answer to: Hello next');
});

// Yap Lab, 14 Nov 2026: back in the chat through the bar's "Claude replied" Open (not a click in the list), the queued
// message stayed put — that Open shows the chat its own way. However the chat comes up, what waits in it goes.
test('a queued message goes when its chat comes back through the bar card\'s Open, not only a click', async ({ yap, main }) => {
  test.setTimeout(120_000);
  await script(yap, WRITES_SLOWLY, 'writes-slowly');
  const first = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'Just a chat to look at.');
  await ended(yap, (await newAgent(yap, first)).id, 40_000);
  await expect(thread(main).locator('.cbubble.assistant')).toHaveCount(1, { timeout: 30_000 });
  const other = await main.locator('.conv.active').getAttribute('data-conv');
  const before = (await agents(yap)).length;
  await newCodeChat(main, 'garden-planner');
  await send(main, 'Write a paragraph.');
  const agent = await newAgent(yap, before);
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).status, { timeout: 20_000 }).toBe('running');
  const mine = Number(await main.locator('.conv.active').getAttribute('data-conv'));
  await send(main, 'Hello next');
  await expect(queuedBubble(main)).toHaveCount(1);
  await main.locator(`.conv[data-conv="${other}"]`).click();
  await ended(yap, agent.id, 40_000);
  await expect.poll(async () => (await yap.invoke('chat_get', { id: mine })).messages.length, { timeout: 30_000 }).toBe(3);
  // The card's Open, as `open_agent` sends it: Chat on that conversation.
  await yap.invoke('plugin:event|emit', { event: 'yap-assistant-turn', payload: { phase: 'open', conversationId: mine, show: true } });
  await expect(main.locator(`.conv.active[data-conv="${mine}"]`)).toHaveCount(1, { timeout: 10_000 });
  await expect(queuedBubble(main)).toHaveCount(0, { timeout: 15_000 });
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).turnList.length, { timeout: 30_000 }).toBe(2);
  const done = await ended(yap, agent.id, 40_000);
  expect((await messagesOf(yap, done.conversation, 6))[5].text).toBe('Answer to: Hello next');
});

test('Cancel and edit takes a queued message back into the box, and nothing goes', async ({ yap, main }) => {
  test.setTimeout(90_000);
  await script(yap, WRITES_SLOWLY, 'writes-slowly');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'Write a paragraph.');
  const agent = await newAgent(yap, before);
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).status, { timeout: 20_000 }).toBe('running');
  await send(main, 'Hello next');
  await expect(queuedBubble(main)).toHaveCount(1);
  await queuedBubble(main).getByRole('button', { name: 'Cancel and edit message' }).click();
  await expect(queuedBubble(main)).toHaveCount(0);
  await expect(main.getByRole('textbox', { name: 'Message' })).toHaveValue('Hello next');
  const done = await ended(yap, agent.id, 40_000);
  await new Promise((r) => setTimeout(r, 1500));
  expect((await agents(yap)).find((j) => j.id === agent.id).turnList).toHaveLength(1);
  expect(argsSeen()).toHaveLength(1);
  const messages = await messagesOf(yap, done.conversation, 3);
  expect(messages.map((m) => m.kind || m.role)).toEqual(['user', 'agentReport', 'assistant']);
});

test('Send now hands a queued message to Claude at once: read after its answer, each answer its own, never shown twice', async ({ yap, main }) => {
  test.setTimeout(90_000);
  await script(yap, WRITES_SLOWLY, 'writes-slowly');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'Write a paragraph.');
  const agent = await newAgent(yap, before);
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).status, { timeout: 20_000 }).toBe('running');
  await send(main, 'Hello next');
  await expect(queuedBubble(main)).toHaveCount(1);
  await queuedBubble(main).getByRole('button', { name: 'Send now' }).click();
  await expect(queuedBubble(main)).toHaveCount(0);
  // With no tool call left, Claude reads it after its answer: a turn of its own in the same process (one run).
  const done = await ended(yap, agent.id, 40_000);
  expect(argsSeen()).toHaveLength(1);
  const messages = await messagesOf(yap, done.conversation, 4);
  expect(messages.map((m) => m.kind || m.role)).toEqual(['user', 'user', 'agentReport', 'assistant']);
  // Its answer is only what came after it read the message; what came before stays under the first message.
  expect(messages[3].text).toBe('Answer to: Hello next');
  await expect(thread(main).locator('.cbubble.assistant')).toHaveText(['Answer to: Hello next']);
  await expect(thread(main).getByTestId('chat-agent-work')).toContainText('Answer to: Write a paragraph.');
  await expect(thread(main).getByTestId('chat-agent-work')).not.toContainText('Answer to: Hello next');
  await expect(ticksOf(main)).toHaveAttribute('data-state', 'read');
});

// The maintainer, 14 Nov 2026, from the Claude Code app's message actions: Copy, Rewind (unavailable while Claude works),
// Fork from here (agents/rewind.rs).
test('Rewind takes a Code chat back to before a message: it and what came after go, from the chat and from Claude’s session', async ({ yap, main, shot }) => {
  test.setTimeout(150_000);
  await script(yap, ECHOES, 'echoes');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'One');
  const agent = await newAgent(yap, before);
  await ended(yap, agent.id);
  await expect(thread(main).locator('.cbubble.assistant')).toHaveText(['Answer to: One']);
  // While Claude works, Rewind is unavailable; Copy and Fork from here on a finished message aren't.
  await script(yap, ECHOES_SLOWLY, 'echoes-slowly');
  await send(main, 'Two');
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).status, { timeout: 20_000 }).toBe('running');
  await thread(main).locator('.cbubble.user', { hasText: 'One' }).hover();
  await expect(actionsOf(main, 'One').getByTestId('chat-rewind')).toHaveAttribute('aria-disabled', 'true');
  await expect(actionsOf(main, 'One').getByTestId('chat-rewind')).toHaveAttribute('aria-label', /unavailable while claude is working/);
  await expect(actionsOf(main, 'One').getByTestId('chat-fork')).not.toHaveAttribute('aria-disabled', 'true');
  await shot(main, '95-rewind-unavailable-while-working');
  await ended(yap, agent.id, 40_000);
  await script(yap, ECHOES, 'echoes');
  await send(main, 'Three');
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).turnList.length, { timeout: 20_000 }).toBe(3);
  const three = await ended(yap, agent.id);
  await expect(thread(main).locator('.cbubble.assistant')).toHaveText(['Answer to: One', 'Answer to: Two', 'Answer to: Three']);
  expect(three.turnList.map((t) => t.endUuid)).toEqual(['end-One', 'end-Two', 'end-Three']);
  // Rewind to before "Two": asked first; nothing changed files, so there's nothing to put back.
  await thread(main).locator('.cbubble.user', { hasText: 'Two' }).hover();
  await actionsOf(main, 'Two').getByTestId('chat-rewind').click();
  const ask = main.getByRole('alertdialog', { name: 'Rewind to before this message?' });
  await expect(ask).toBeVisible();
  await expect(ask.getByTestId('chat-rewind-files')).toHaveCount(0);
  await shot(main, '96-rewind-asked-first');
  await ask.getByRole('button', { name: 'Rewind', exact: true }).click();
  await expect(ask).toHaveCount(0);
  // The thread is back to before it; its words are in the box.
  await expect(thread(main).locator('.cbubble.user')).toHaveText(['One']);
  await expect(thread(main).locator('.cbubble.assistant')).toHaveText(['Answer to: One']);
  await expect(main.getByRole('textbox', { name: 'Message' })).toHaveValue('Two');
  const rewound = (await agents(yap)).find((j) => j.id === agent.id);
  expect(rewound.turnList.map((t) => [t.n, !!t.rewound])).toEqual([[1, false], [2, true], [3, true]]);
  expect(rewound.branch).toEqual({ at: 'end-One' });
  expect((await yap.invoke('chat_get', { id: rewound.conversation })).messages).toHaveLength(3);
  await shot(main, '97-rewound');
  // The next message: Claude Code's own fork of the session as it stood at the end of "One" — "Two" and "Three" unseen.
  const oldSession = rewound.session;
  await send(main, 'Two, again');
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).turnList.length, { timeout: 20_000 }).toBe(4);
  const done = await ended(yap, agent.id);
  const args = argsSeen().at(-1);
  expect([after(args, '--resume'), after(args, '--resume-session-at'), args.includes('--fork-session')]).toEqual([oldSession, 'end-One', true]);
  expect(done.session).not.toBe(oldSession);
  expect(done.branch).toBeUndefined();
  await expect(thread(main).locator('.cbubble.user')).toHaveText(['One', 'Two, again']);
  await expect(thread(main).locator('.cbubble.assistant')).toHaveText(['Answer to: One', 'Answer to: Two, again']);
});

// 16 Nov 2026, the Claude app's rows: under the person's message in a Code chat ✓✓ and its time, Copy, Rewind to here
// and Fork from here (no Edit: Rewind puts its words back in the box), with the app's tooltips; under Claude's answer
// Copy, Fork from here, Pin as chapter, Read aloud and its time — no 👍 / 👎, no ↻ Retry. Fork from here under an
// answer forks at the message it answers; Pin as chapter puts a titled divider above the answer's turn and in the
// chat's contents, and a second click takes it off.
test('a Code chat’s rows are the Claude app’s: ✓✓ time, Copy, Rewind to here, Fork under the message; Copy, Fork, Pin, Read aloud, time under the answer', async ({ yap, main, shot }) => {
  test.setTimeout(150_000);
  await script(yap, ECHOES, 'echoes');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'One');
  const agent = await newAgent(yap, before);
  await ended(yap, agent.id);
  await send(main, 'Two');
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).turnList.length, { timeout: 20_000 }).toBe(2);
  const original = await ended(yap, agent.id);
  await expect(thread(main).locator('.cbubble.assistant')).toHaveText(['Answer to: One', 'Answer to: Two']);
  const labels = (row) => row.locator('button').evaluateAll((bs) => bs.map((b) => b.getAttribute('aria-label')));

  // Under the message, on hover: ✓✓ and when, then Copy, Rewind to here, Fork from here — no Edit.
  await thread(main).locator('.cbubble.user', { hasText: 'Two' }).hover();
  const row = actionsOf(main, 'Two');
  await expect(row.getByTestId('chat-read')).toHaveAttribute('data-state', 'read');
  await expect(row.locator('time.when')).toHaveText(/just now|1 minute ago/);
  await expect.poll(() => labels(row)).toEqual(['Copy', 'Rewind to here', 'Fork from here']);
  await expect(row.getByTestId('chat-edit-message')).toHaveCount(0);
  // The app's tooltip: its name, and what it does.
  await row.getByTestId('chat-rewind').hover();
  await expect(main.getByTestId('action-tip')).toContainText('Rewind to here');
  await expect(main.getByTestId('action-tip')).toContainText('Takes this message and everything after it out of the conversation');
  await shot(main, '98-code-message-row');
  await row.getByTestId('chat-fork').hover();
  await expect(main.getByTestId('action-tip')).toContainText('Starts a new session from this point. This one stays as it is.');

  // Under the answer: Copy, Fork from here, Pin as chapter, Read aloud, then when — never 👍 / 👎 or ↻.
  const foot = thread(main).getByTestId('chat-answer-actions').last();
  await expect.poll(() => labels(foot)).toEqual(['Copy', 'Fork from here', 'Pin as chapter', 'Read aloud']);
  await expect(foot.locator('time.when')).toHaveText(/just now|1 minute ago/);

  // Pin as chapter: a titled divider above the answer's turn (under its message), in the contents, the pin filled.
  await foot.getByTestId('chat-pin-chapter').click();
  await expect(foot.getByTestId('chat-pin-chapter')).toHaveAttribute('aria-pressed', 'true', { timeout: 60_000 });
  const divider = thread(main).getByTestId('chat-chapter');
  await expect(divider).toHaveCount(1);
  await expect(divider.locator('.ctitle')).not.toHaveText('');
  // (Under "Two", before its answer: each message's parts in one box-less group, .chatmsg.)
  expect(await divider.evaluate((d) => d.previousElementSibling?.querySelector('.cbubble.user')?.innerText.trim())).toBe('Two');
  await expect(main.getByTestId('chat-chapters')).toBeVisible();
  const kept = (await yap.invoke('chat_get', { id: original.conversation })).messages.at(-1);
  expect(kept.chapter).toMatchObject({ pinned: true });
  await shot(main, '98-code-answer-pinned');
  // A second click takes it off.
  await foot.getByTestId('chat-pin-chapter').click();
  await expect(divider).toHaveCount(0);
  await expect(foot.getByTestId('chat-pin-chapter')).toHaveAttribute('aria-pressed', 'false');
  expect((await yap.invoke('chat_get', { id: original.conversation })).messages.at(-1).chapter).toBeUndefined();

  // Fork from here under "Answer to: One": a new Code chat up to that answer, as Fork from here under "One".
  const count = (await yap.invoke('chat_get', { id: original.conversation })).messages.length;
  await thread(main).getByTestId('chat-answer-actions').first().getByTestId('chat-answer-fork').click();
  await expect.poll(async () => Number(await main.locator('.conv.active').getAttribute('data-conv')), { timeout: 10_000 }).not.toBe(original.conversation);
  const fork = Number(await main.locator('.conv.active').getAttribute('data-conv'));
  await expect(thread(main).locator('.cbubble.user')).toHaveText(['One']);
  await expect(thread(main).locator('.cbubble.assistant')).toHaveText(['Answer to: One']);
  expect((await yap.invoke('code_chats_list')).chats[fork]?.name).toBe('garden-planner');
  // The original as it was.
  expect((await yap.invoke('chat_get', { id: original.conversation })).messages).toHaveLength(count);
});


test('Rewind to before the first message puts back the files Claude changed, and the next message starts a new session', async ({ yap, main }) => {
  test.setTimeout(120_000);
  await script(yap, WATERING_MARKED, 'watering-marked');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'Add a watering schedule');
  const agent = await newAgent(yap, before);
  const finished = await ended(yap, agent.id, 40_000);
  expect(fs.readFileSync(path.join(GARDEN, 'notes.md'), 'utf8')).toBe(NOTES1);
  // Claude Code's own checkpoint before the turn (its session, its first message): what Rewind takes the files back
  // with, through `--rewind-files` — never a copy of Yap's.
  expect(finished.turnList[0].checkpoint).toMatchObject({ session: finished.session });
  expect(fs.existsSync(path.join(yap.dataDir, 'agents', agent.id, 'backup'))).toBe(false);
  // Its changes open beside the chat: they go with the turn when it's rewound (chatDoc `dropTurns`).
  await thread(main).getByTestId('chat-turn-changes').last().getByTestId('chat-turn-changes-view').click();
  await expect(main.getByTestId('chat-changes')).toBeVisible();
  await thread(main).locator('.cbubble.user', { hasText: 'Add a watering schedule' }).hover();
  await actionsOf(main, 'Add a watering schedule').getByTestId('chat-rewind').click();
  const ask = main.getByRole('alertdialog', { name: 'Rewind to before this message?' });
  // The file it changed goes back too (ticked by default).
  await expect(ask.getByTestId('chat-rewind-files')).toHaveText('Also put back the file Claude changed since, as it was');
  await expect(ask.getByTestId('chat-rewind-files').getByRole('checkbox')).toBeChecked();
  await ask.getByRole('button', { name: 'Rewind', exact: true }).click();
  await expect(ask).toHaveCount(0);
  expect(fs.readFileSync(path.join(GARDEN, 'notes.md'), 'utf8')).toBe(NOTES0);
  await expect(thread(main).locator('.cbubble.user')).toHaveCount(0);
  await expect(main.getByTestId('chat-changes')).toHaveCount(0);
  await expect(main.getByRole('textbox', { name: 'Message' })).toHaveValue('Add a watering schedule');
  const rewound = (await agents(yap)).find((j) => j.id === agent.id);
  expect(rewound.branch).toEqual({});
  // A new session: nothing of the first turn in it.
  await script(yap, ECHOES, 'echoes');
  await send(main, 'Hello again');
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).turnList.length, { timeout: 20_000 }).toBe(2);
  const done = await ended(yap, agent.id);
  const args = argsSeen().at(-1);
  expect([args.includes('--resume'), args.includes('--fork-session'), after(args, '--session-id')]).toEqual([false, false, done.session]);
  expect(done.session).not.toBe(rewound.session);
  await expect(thread(main).locator('.cbubble.assistant')).toHaveText(['Answer to: Hello again']);
});

test('Fork from here: a new Code chat with the conversation up to that message’s answer, its session Claude Code’s own fork; the original untouched', async ({ yap, main, shot }) => {
  test.setTimeout(120_000);
  await script(yap, ECHOES, 'echoes');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'One');
  const agent = await newAgent(yap, before);
  await ended(yap, agent.id);
  await send(main, 'Two');
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).turnList.length, { timeout: 20_000 }).toBe(2);
  const original = await ended(yap, agent.id);
  await expect(thread(main).locator('.cbubble.assistant')).toHaveText(['Answer to: One', 'Answer to: Two']);
  // Every message's row on hover, the latest's too (as Claude Code's app has it); its ✓✓ always, in the read blue —
  // the ticks alone, nothing behind them.
  await main.getByRole('textbox', { name: 'Message' }).hover();
  for (const said of ['One', 'Two']) {
    await expect(actionsOf(main, said).locator('.reveal')).toHaveCSS('opacity', '0');
    const rest = actionsOf(main, said).getByTestId('chat-ticks-rest');
    await expect(rest).toHaveAttribute('data-state', 'read');
    await expect(rest).toHaveCSS('opacity', '1');
    await expect(rest).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
  }
  const blue = () => main.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue('--yap-tick-read').trim());
  expect(await blue()).toBe('#2196d3');
  await expect(actionsOf(main, 'Two').getByTestId('chat-ticks-rest')).toHaveCSS('color', 'rgb(33, 150, 211)');
  await shot(main, '98-message-ticks-at-rest');
  await thread(main).locator('.cbubble.user', { hasText: 'One' }).hover();
  await expect(actionsOf(main, 'One').locator('.reveal')).toHaveCSS('opacity', '1');
  await expect(actionsOf(main, 'One').getByTestId('chat-ticks-rest')).toHaveCSS('opacity', '0');
  await expect(actionsOf(main, 'One').getByTestId('chat-read')).toHaveCSS('color', 'rgb(33, 150, 211)');
  await expect(actionsOf(main, 'Two').locator('.reveal')).toHaveCSS('opacity', '0');
  await shot(main, '98-message-actions');
  // Dark: WhatsApp's own read blue.
  await setConfig(yap, main, { theme: 'dark' });
  await expect.poll(blue).toBe('#53bdeb');
  await expect(actionsOf(main, 'Two').getByTestId('chat-ticks-rest')).toHaveCSS('color', 'rgb(83, 189, 235)');
  await shot(main, '98-message-actions-dark');
  await setConfig(yap, main, { theme: 'light' });
  await actionsOf(main, 'One').getByTestId('chat-fork').click();
  // The fork is shown: "One" and its answer, nothing after.
  await expect.poll(async () => Number(await main.locator('.conv.active').getAttribute('data-conv')), { timeout: 10_000 }).not.toBe(original.conversation);
  const fork = Number(await main.locator('.conv.active').getAttribute('data-conv'));
  await expect(thread(main).locator('.cbubble.user')).toHaveText(['One']);
  await expect(thread(main).locator('.cbubble.assistant')).toHaveText(['Answer to: One']);
  expect((await yap.invoke('chat_get', { id: fork })).title).toMatch(/\(fork\)$/);
  expect((await yap.invoke('code_chats_list')).chats[fork]?.name).toBe('garden-planner');
  // The original as it was.
  expect((await yap.invoke('chat_get', { id: original.conversation })).messages).toHaveLength(6);
  await shot(main, '99-forked');
  // Its first message: Claude Code's own fork of the original session, at the end of "One".
  await send(main, 'Another way');
  const forked = await newAgent(yap, before + 1);
  expect(forked.conversation).toBe(fork);
  const done = await ended(yap, forked.id);
  const args = argsSeen().at(-1);
  expect([after(args, '--resume'), after(args, '--resume-session-at'), args.includes('--fork-session')]).toEqual([original.session, 'end-One', true]);
  expect(done.session).not.toBe(original.session);
  await expect(thread(main).locator('.cbubble.assistant')).toHaveText(['Answer to: One', 'Answer to: Another way']);
  // The original chat's session is its own still.
  expect((await agents(yap)).find((j) => j.id === agent.id).session).toBe(original.session);
  // Rewound to before the fork's own first message: back to the fork's point (the history it carried), never a blank session.
  await thread(main).locator('.cbubble.user', { hasText: 'Another way' }).hover();
  await actionsOf(main, 'Another way').getByTestId('chat-rewind').click();
  await main.getByRole('alertdialog', { name: 'Rewind to before this message?' }).getByRole('button', { name: 'Rewind', exact: true }).click();
  await expect(thread(main).locator('.cbubble.user')).toHaveText(['One']);
  await send(main, 'A third way');
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === forked.id).turnList.length, { timeout: 20_000 }).toBe(2);
  await ended(yap, forked.id);
  const again = argsSeen().at(-1);
  expect([after(again, '--resume'), after(again, '--resume-session-at'), again.includes('--fork-session')]).toEqual([original.session, 'end-One', true]);
  await expect(thread(main).locator('.cbubble.assistant')).toHaveText(['Answer to: One', 'Answer to: A third way']);
});

// The flag isn't in Claude Code's CLI reference (the Agent SDK's resumeSessionAt is): where a Claude Code doesn't take
// it, or can't branch at the point, the next turn starts afresh with the conversation kept so far as text.
test('on a Claude Code without --resume-session-at, a Rewind’s next turn starts afresh with the conversation so far as text', async ({ yap, main }) => {
  test.setTimeout(120_000);
  await script(yap, ECHOES_NO_FLAG, 'echoes-no-flag');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'One');
  const agent = await newAgent(yap, before);
  await ended(yap, agent.id);
  await send(main, 'Two');
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).turnList.length, { timeout: 20_000 }).toBe(2);
  await ended(yap, agent.id);
  await thread(main).locator('.cbubble.user', { hasText: 'Two' }).hover();
  await actionsOf(main, 'Two').getByTestId('chat-rewind').click();
  await main.getByRole('alertdialog', { name: 'Rewind to before this message?' }).getByRole('button', { name: 'Rewind', exact: true }).click();
  await expect(thread(main).locator('.cbubble.user')).toHaveText(['One']);
  const rewound = (await agents(yap)).find((j) => j.id === agent.id);
  expect(rewound.branch.at).toBeUndefined();
  expect(rewound.branch.seed).toContain('Me: One\n\nYou: Answer to: One');
  await send(main, 'Two, again');
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).turnList.length, { timeout: 20_000 }).toBe(3);
  const done = await ended(yap, agent.id);
  expect(done.status).toBe('done');
  // A new session, never a resume; its first message the conversation as text, then the person's words.
  const args = argsSeen().at(-1);
  expect([args.includes('--resume'), args.includes('--resume-session-at'), after(args, '--session-id')]).toEqual([false, false, done.session]);
  expect(lastUserText()).toMatch(/Me: One\s+You: Answer to: One[\s\S]*Two, again$/);
  expect(done.branch).toBeUndefined();
});

test('a branch Claude Code can’t make: the turn says so, and the next message starts afresh with the conversation so far as text', async ({ yap, main }) => {
  test.setTimeout(120_000);
  await script(yap, ECHOES_NO_POINT, 'echoes-no-point');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'One');
  const agent = await newAgent(yap, before);
  await ended(yap, agent.id);
  await send(main, 'Two');
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).turnList.length, { timeout: 20_000 }).toBe(2);
  await ended(yap, agent.id);
  await thread(main).locator('.cbubble.user', { hasText: 'Two' }).hover();
  await actionsOf(main, 'Two').getByTestId('chat-rewind').click();
  await main.getByRole('alertdialog', { name: 'Rewind to before this message?' }).getByRole('button', { name: 'Rewind', exact: true }).click();
  // It takes the flag: a branch at the end of "One"…
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).branch?.at).toBe('end-One');
  await send(main, 'Two, again');
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).turnList.length, { timeout: 20_000 }).toBe(3);
  // …that it can't make: the turn fails and says what happens next; nothing is stuck.
  const failed = await ended(yap, agent.id);
  expect(failed.status).toBe('failed');
  expect(failed.turnList.at(-1).error).toMatch(/couldn’t pick the conversation up|couldn't pick the conversation up/);
  expect(failed.branch.seed).toContain('Me: One\n\nYou: Answer to: One');
  await send(main, 'Two, third try');
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).turnList.length, { timeout: 20_000 }).toBe(4);
  const done = await ended(yap, agent.id);
  expect(done.status).toBe('done');
  const args = argsSeen().at(-1);
  expect([args.includes('--resume-session-at'), after(args, '--session-id')]).toEqual([false, done.session]);
  expect(lastUserText()).toMatch(/Me: One\s+You: Answer to: One[\s\S]*Two, third try$/);
});

test('a message with a screenshot goes straight to its session too: the picture with its words, each turn its own', async ({ yap, main, shot }) => {
  await script(yap, SEES, 'sees');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await dropPicture(yap, main, 'beds.png', [40, 120, 200]);
  await send(main, 'Make the beds look like this.');
  // Its session, their words its brief: no model of Chat's read the picture and worded one.
  const agent = await newAgent(yap, before);
  expect(agent).toMatchObject({ folder: 'garden-planner', brief: 'Make the beds look like this.' });
  expect(agent.turnList[0]).toMatchObject({ n: 1, direct: true, request: 'Make the beds look like this.' });
  expect(agent.turnList[0].shots).toHaveLength(1);
  const done = await ended(yap, agent.id);
  // Claude Code got the picture itself, with the words.
  expect(picturesSeen()).toHaveLength(1);
  expect(picturesSeen()[0]).toHaveLength(1);
  expect(picturesSeen()[0][0].type).toBe('image/png');
  expect(picturesSeen()[0][0].bytes).toBeGreaterThan(50);
  const messages = await messagesOf(yap, done.conversation, 3);
  expect(messages.map((m) => m.kind || m.role)).toEqual(['user', 'agentReport', 'assistant']);
  expect(messages[0].images.map((i) => i.id)).toEqual(agent.turnList[0].shots);
  expect(messages[2].text).toBe('Pictures with it: 1.');
  // The thread: their message with its screenshot, its session's own answer.
  await expect(thread(main).locator('.cbubble.user img')).toHaveCount(1);
  await expect(thread(main).locator('.cbubble.assistant')).toHaveText(['Pictures with it: 1.']);
  await expect(attachments(main)).toBeHidden();
  await shot(main, '10-a-screenshot-goes-straight-to-its-session');

  // The next message, with two: its next turn on --resume, with its own pictures — never the first turn's again.
  await dropPicture(yap, main, 'legend.png', [200, 120, 40]);
  await dropPicture(yap, main, 'path.png', [90, 160, 90], 2);
  await send(main, 'And the legend and the path like these.');
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).turnList.length, { timeout: 20_000 }).toBe(2);
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).turnList[1].status, { timeout: 30_000 }).toBe('done');
  const again = await ended(yap, agent.id);
  expect((await agents(yap)).length).toBe(before + 1);
  expect(again.turnList[1]).toMatchObject({ n: 2, direct: true, request: 'And the legend and the path like these.' });
  expect(again.turnList[1].shots).toHaveLength(2);
  expect(after(argsSeen()[1], '--resume')).toBe(again.session);
  expect(picturesSeen()[1].map((p) => p.type)).toEqual(['image/png', 'image/png']);
  const then = await messagesOf(yap, done.conversation, 6);
  expect(then[5].text).toBe('Pictures with it: 2.');

  await expect(thread(main).locator('.cbubble.assistant')).toHaveText(['Pictures with it: 1.', 'Pictures with it: 2.']);

  // **Each also a file** (18 Nov 2026, agents/shots.rs): in the chat's own folder under Yap's data, never the
  // workspace, given to every run with --add-dir, and named in a line after the words — so Claude can hand
  // one to a helper. Numbered as they came; the same folder on the next turn.
  const runs = jsonLines(ARGS);
  const dirs = runs.map((r) => valuesAfter(r.args, '--add-dir'));
  expect(dirs[0]).toHaveLength(1);
  const shotsDir = dirs[0][0];
  expect(path.dirname(path.resolve(shotsDir))).toBe(path.resolve(yap.dataDir, 'code-shots'));
  expect(path.basename(shotsDir)).toMatch(new RegExp(`^${done.conversation}-\\d+$`));
  expect(dirs[1]).toEqual([shotsDir]);
  const file = (n) => path.join(shotsDir, `shot-${n}.png`);
  expect(runs[0].user_text).toBe(`Make the beds look like this.\n\n(This screenshot is also a file you can read or pass to a helper: ${file(1)})`);
  expect(runs[1].user_text).toBe(`And the legend and the path like these.\n\n(These screenshots are also files you can read or pass to a helper, in the order they came: ${file(2)}, ${file(3)})`);
  // The pictures themselves, byte for byte; nothing else in the folder, nothing in the workspace.
  const stored = (id) => fs.readFileSync(path.join(yap.dataDir, 'chat-images', `${id}.png`));
  expect(fs.readFileSync(file(1)).equals(stored(agent.turnList[0].shots[0]))).toBe(true);
  expect(fs.readFileSync(file(3)).equals(stored(again.turnList[1].shots[1]))).toBe(true);
  expect(fs.readdirSync(shotsDir).sort()).toEqual(['shot-1.png', 'shot-2.png', 'shot-3.png']);
  expect(fs.readdirSync(GARDEN).filter((f) => /^shot-\d+\.png$/.test(f))).toEqual([]);

  // The chat deleted: its screenshots' files go with it (a later chat may get its id).
  await yap.invoke('chat_delete', { id: done.conversation });
  await expect.poll(() => fs.existsSync(shotsDir)).toBe(false);
});

test('a screen recording goes to its session as pictures, every frame a file with its moment, the video named', async ({ yap, main }) => {
  await script(yap, SEES, 'sees-recording');
  const before = (await agents(yap)).length;
  await codeChat(main);
  // A recording (recording.rs): the record shortcut's overlay over a fake monitor, a stand-in recording of
  // pages turning (one a second), stopped into the box.
  await yap.invoke('e2e_snip', { monitors: [{ x: 0, y: 0, width: 1280, height: 720, scale: 1 }], start: false });
  await yap.invoke('record_start', { origin: 'chat' });
  await expect.poll(async () => (await yap.invoke('e2e_snip_last'))?.outcome).toBe('selecting');
  await yap.invoke('e2e_snip_input', {
    screen: 0,
    events: [
      { kind: 'down', x: 100, y: 80 },
      { kind: 'move', x: 400, y: 260 },
      { kind: 'up', x: 740, y: 440 },
    ],
  });
  await expect.poll(async () => (await yap.invoke('record_state')).phase).toBe('recording');
  await main.waitForTimeout(3_200);
  await yap.invoke('record_stop');
  await expect(main.getByTestId('chat-recording-tile')).toBeVisible();
  const waiting = (await yap.invoke('chat_waiting_get'))?.images ?? [];
  const frames = waiting.filter((i) => i.video && i.source === 'recording');
  const sheets = waiting.filter((i) => i.source === 'recording-sheet');
  expect(frames.length).toBeGreaterThanOrEqual(3);
  expect(sheets).toHaveLength(1);
  await send(main, 'Watch the pages turn.');
  const agent = await newAgent(yap, before);
  await ended(yap, agent.id);
  // Claude Code got them as pictures (all of them: fewer than twelve)…
  expect(picturesSeen()[0]).toHaveLength(frames.length);
  // …each a file in the chat's own folder too, listed with its moment after the words, and the video's own file.
  const run = jsonLines(ARGS)[0];
  expect(run.user_text).toMatch(/^Watch the pages turn\.\n\n\(Screen recording, 0:0\d\.\d long: \d+ frames kept/);
  expect(run.user_text).toContain(`${frames.length} of these came with this message as pictures`);
  expect(run.user_text).toMatch(new RegExp(`Video \\(MP4\\): .*chat-videos.${frames[0].video}\\.mp4`));
  expect(run.user_text).toMatch(/0:00\.0 {2}\S+shot-1\.png {2}\[picture 1\]/);
  // Each picture that came is marked with its place, so Claude can name the file it is.
  expect(run.user_text).toContain(`[picture ${frames.length}]`);
  expect(run.user_text).toContain('each marked [picture N] above by its place');
  expect(run.user_text).toContain('Contact sheets of every frame');
  const [shotsDir] = valuesAfter(run.args, '--add-dir');
  // Every frame a file, and its contact sheet.
  expect(fs.readdirSync(shotsDir).filter((n) => n.endsWith('.png'))).toHaveLength(frames.length + sheets.length);
});

test('a recording sent with no words goes to its session as one, what was said in its index', async ({ yap, main }) => {
  // 12 Dec 2026: a recording sent by itself was refused ("Say what to tell the agent").
  await script(yap, SEES, 'sees-recording-alone');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await yap.invoke('e2e_recording_said', { lines: [{ tMs: 900, text: 'watch the light spin' }] });
  await yap.invoke('e2e_snip', { monitors: [{ x: 0, y: 0, width: 1280, height: 720, scale: 1 }], start: false });
  await yap.invoke('record_start', { origin: 'chat' });
  await expect.poll(async () => (await yap.invoke('e2e_snip_last'))?.outcome).toBe('selecting');
  await yap.invoke('e2e_snip_input', {
    screen: 0,
    events: [
      { kind: 'down', x: 100, y: 80 },
      { kind: 'move', x: 400, y: 260 },
      { kind: 'up', x: 740, y: 440 },
    ],
  });
  await expect.poll(async () => (await yap.invoke('record_state')).phase).toBe('recording');
  await main.waitForTimeout(2_200);
  await yap.invoke('record_stop');
  await expect(main.getByTestId('chat-recording-tile')).toBeVisible();
  // Enter on the empty box: it goes.
  await main.getByRole('textbox', { name: 'Message' }).press('Enter');
  const agent = await newAgent(yap, before);
  const run = (await ended(yap, agent.id)) && jsonLines(ARGS)[0];
  expect(run.user_text).toMatch(/^Here's a screen recording\.\n\n\(Screen recording/);
  expect(run.user_text).toContain('What the user said while recording, on the same clock:\n0:00.9  watch the light spin');
  await expect(main.getByText("Say what to tell the agent")).toHaveCount(0);
});

test('a question asked out loud with a recording waiting takes it: the words and the recording to its session', async ({ yap, main }) => {
  // 12 Dec 2026, the maintainer: two recordings in the box, then a question out loud — it went without its words.
  await script(yap, SEES, 'sees-recording-aloud');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await yap.invoke('e2e_snip', { monitors: [{ x: 0, y: 0, width: 1280, height: 720, scale: 1 }], start: false });
  await yap.invoke('record_start', { origin: 'chat' });
  await expect.poll(async () => (await yap.invoke('e2e_snip_last'))?.outcome).toBe('selecting');
  await yap.invoke('e2e_snip_input', {
    screen: 0,
    events: [
      { kind: 'down', x: 100, y: 80 },
      { kind: 'move', x: 400, y: 260 },
      { kind: 'up', x: 740, y: 440 },
    ],
  });
  await expect.poll(async () => (await yap.invoke('record_state')).phase).toBe('recording');
  await main.waitForTimeout(2_200);
  await yap.invoke('record_stop');
  await expect(main.getByTestId('chat-recording-tile')).toBeVisible();
  const frames = ((await yap.invoke('chat_waiting_get'))?.images ?? []).filter((i) => i.video && i.source === 'recording');
  expect(frames.length).toBeGreaterThanOrEqual(2);
  await askAloud(yap, 'Hopefully you get to see these recordings.');
  const agent = await newAgent(yap, before);
  const run = (await ended(yap, agent.id)) && jsonLines(ARGS)[0];
  expect(run.user_text).toMatch(/^Hopefully you get to see these recordings\.\n\n\(Screen recording/);
  expect(picturesSeen()[0]).toHaveLength(frames.length);
  const done = await ended(yap, agent.id);
  const messages = await messagesOf(yap, done.conversation, 3);
  expect(messages[0]).toMatchObject({ role: 'user', voice: true });
  expect(messages[0].text).toBe('Hopefully you get to see these recordings.');
  expect(messages[0].images.filter((i) => i.video && i.source === 'recording')).toHaveLength(frames.length);
});

test('a note with a screenshot while it works is handed to it at once, the picture with it', async ({ yap, main }) => {
  await script(yap, SEES_LATER, 'sees-later');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'Read notes.md.');
  const agent = await newAgent(yap, before);
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).status, { timeout: 20_000 }).toBe('running');
  await dropPicture(yap, main, 'headings.png', [120, 40, 160]);
  await send(main, 'Keep the headings like this.');
  const done = await ended(yap, agent.id, 40_000);
  // The same turn, one process; the note's picture reached it with the note.
  expect(done.turnList.map((t) => [t.n, t.status, !!t.direct])).toEqual([[1, 'done', true]]);
  expect(picturesSeen()).toHaveLength(1);
  expect(picturesSeen()[0].map((p) => p.type)).toEqual(['image/png']);
  const messages = await messagesOf(yap, done.conversation, 4);
  expect(messages.map((m) => m.kind || m.role)).toEqual(['user', 'user', 'agentReport', 'assistant']);
  expect(messages[1].images).toHaveLength(1);
  expect(messages[3].text).toContain('Pictures with it: 1. Noted: Keep the headings like this.');
  // Its file named in the note, in the chat's folder the run had from its start (made then, before any screenshot).
  const [shotsDir] = valuesAfter(argsSeen()[0], '--add-dir');
  expect(path.dirname(path.resolve(shotsDir))).toBe(path.resolve(yap.dataDir, 'code-shots'));
  const escaped = path.join(shotsDir, 'shot-1.png').replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  expect(messages[3].text).toMatch(new RegExp(`Keep the headings like this\\.\\s+\\(This screenshot is also a file you can read or pass to a helper: ${escaped}\\)`));
  expect(fs.readFileSync(path.join(shotsDir, 'shot-1.png')).equals(fs.readFileSync(path.join(yap.dataDir, 'chat-images', `${messages[1].images[0].id}.png`)))).toBe(true);
});

test('its words show as it writes them: the message so far, then the whole line; its final words become the answer', async ({ yap, main, shot }) => {
  await script(yap, WRITES_AS_IT_GOES, 'writes');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'Add a watering schedule to notes.md.');
  const agent = await newAgent(yap, before);
  const work = thread(main).getByTestId('chat-agent-work');
  const writing = work.getByTestId('chat-agent-work-saying');
  // The message it's writing, so far: under their message before any step, no line of steps yet.
  await expect(writing).toHaveText("I'll read the notes first, then", { timeout: 20_000 });
  // (From here its words are never off the page, not for a frame: being written, then written — 12 Dec 2026, they
  // blinked out for the 60 ms the whole line waited to join the log.)
  await main.evaluate(() => {
    const el = document.querySelector('.msgs');
    window.__wordsGone = 0;
    window.__wordsWatch = new MutationObserver(() => {
      if (!el.textContent.includes("I'll read the notes")) window.__wordsGone++;
    });
    window.__wordsWatch.observe(el, { childList: true, subtree: true, characterData: true });
  });
  await expect(work.getByTestId('chat-agent-work-said')).toHaveCount(0);
  // (Its start-up line was only what it was on until it wrote.)
  await expect(work.getByTestId('chat-agent-work-steps')).toHaveCount(0);
  await shot(main, '30-its-words-as-it-writes-them');
  // Whole: the line that was coming, and what was being written is let go.
  await expect(work.getByTestId('chat-agent-work-said')).toHaveText([FIRST_WORDS], { timeout: 20_000 });
  await expect(writing).toHaveCount(0);
  expect(await main.evaluate(() => (window.__wordsWatch.disconnect(), window.__wordsGone))).toBe(0);
  // Its final words come the same way, after its step…
  await expect(writing).toHaveText('Done: nothing', { timeout: 20_000 });
  await expect(work.getByTestId('chat-agent-work-steps').locator('.wtext')).toHaveText(['Read notes.md']);
  await expect(work.locator('[data-busy="true"]')).toHaveCount(0);
  // …and are the chat's answer once it's done: never left behind in its work.
  const done = await ended(yap, agent.id, 40_000);
  await expect(thread(main).locator('.cbubble.assistant')).toHaveText([LAST_WORDS]);
  await expect(writing).toHaveCount(0);
  await expect(work.getByTestId('chat-agent-work-said')).toHaveText([FIRST_WORDS]);
  // Nothing half-written is a line of its log: its words are there whole, once.
  const log = (await yap.invoke('agent_get', { id: done.id })).log;
  expect(log.filter((e) => e.said).map((e) => e.said)).toEqual([FIRST_WORDS, LAST_WORDS]);
  expect(JSON.stringify(log)).not.toContain('first, then"');
  expect(log.some((e) => 'saying' in e)).toBe(false);
});

test('its answer comes into its card where it was written: the same place and width, never wrapped again; its row where the working line was', async ({ yap, main, shot }) => {
  await script(yap, WRITES_A_LONG_ANSWER, 'writes-a-long-answer');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'Add a watering schedule to notes.md.');
  const agent = await newAgent(yap, before);
  const writing = thread(main).getByTestId('chat-agent-work-saying');
  await expect(writing).toContainText('a wet day skips a watering.', { timeout: 20_000 });
  // (Its words as they're written: the text's box, its lines, and the working line under it.)
  const box = (el) => {
    const r = el.getBoundingClientRect();
    const range = document.createRange();
    range.selectNodeContents(el);
    const t = range.getBoundingClientRect();
    return { left: Math.round(t.left), top: Math.round(t.top), width: Math.round(r.width), height: Math.round(t.height), lines: range.getClientRects().length };
  };
  const live = await writing.locator('p').first().evaluate(box);
  const leadTop = await thread(main).getByTestId('chat-lead-line').evaluate((el) => Math.round(el.getBoundingClientRect().top));
  await shot(main, '30b-its-answer-as-it-writes-it');
  await ended(yap, agent.id, 40_000);
  const card = thread(main).locator('.cbubble.assistant').last();
  await expect(card).toContainText('a wet day skips a watering.');
  await expect(writing).toHaveCount(0);
  const done = await card.locator('.cbody p').first().evaluate(box);
  // Where it was written, as wide, the same lines: nothing moved, nothing wrapped again.
  expect(Math.abs(done.left - live.left)).toBeLessThanOrEqual(1);
  expect(Math.abs(done.top - live.top)).toBeLessThanOrEqual(1);
  expect(Math.abs(done.width - live.width)).toBeLessThanOrEqual(1);
  expect(Math.abs(done.height - live.height)).toBeLessThanOrEqual(1);
  // Its row (Copy, Read aloud, its time) where the working line was.
  const rowTop = await thread(main).getByTestId('chat-answer-actions').last().evaluate((el) => Math.round(el.getBoundingClientRect().top));
  expect(Math.abs(rowTop - leadTop)).toBeLessThanOrEqual(2);
  await shot(main, '30c-its-answer-in-its-card');
});

test('Claude Code’s own question is a card: an option answers it, several are sent together, or it is left to decide', async ({ yap, main, shot }) => {
  fs.rmSync(ANSWERS, { force: true });
  // (Asked as in the app: nothing answers for the person.)
  await yap.invoke('e2e_claude_approve_auto', { allow: null });
  await script(yap, asks(ONE_QUESTION), 'asks-one');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'Add a watering line.');
  const agent = await newAgent(yap, before);
  const statusNow = async () => (await agents(yap)).find((j) => j.id === agent.id).status;
  const card = thread(main).locator('[data-testid="chat-agent-approve"][data-kind="question"]');
  await expect(card).toBeVisible({ timeout: 20_000 });
  await expect(card).toContainText('The agent has a question');
  await expect(card.getByTestId('chat-agent-question')).toHaveCount(1);
  await expect(card.getByTestId('chat-agent-question').locator('.qtext')).toContainText('Which bed should get the watering line first?');
  await expect(card.getByTestId('chat-agent-question').locator('.qhead')).toHaveText('Bed');
  await expect(card.getByTestId('chat-agent-question-option').locator('.qlabel')).toHaveText(['North bed', 'South bed']);
  await expect(card.getByTestId('chat-agent-question-option').locator('.qdesc')).toHaveText(['The tomatoes', 'The herbs']);
  // One question, one answer: no Send; it waits on the person, and says what for.
  await expect(card.getByRole('button', { name: 'Send', exact: true })).toHaveCount(0);
  await expect.poll(statusNow, { timeout: 20_000 }).toBe('asking');
  // Its turn's work is above the card by now, saying what it waits for. (The stand-in asks the instant its turn
  // starts, so the card can be up a moment before that line is, and moves down a line when it comes: a click
  // made meanwhile lands beside its button. A real session asks seconds in. Every card below waits for this.)
  const settled = () => expect(thread(main).getByTestId('chat-agent-work').locator('[data-busy="true"] .wtext')).toHaveText('Waiting for you: it has a question', { timeout: 20_000 });
  await settled();
  await shot(main, '40-a-question-from-claude-code');
  // The click on an option is the answer, under the question's own words.
  await card.getByRole('button', { name: /South bed/ }).click();
  await expect(card).toHaveCount(0);
  await expect.poll(() => decisions().length, { timeout: 20_000 }).toBe(1);
  expect(decisions()[0]).toEqual({ behavior: 'allow', updatedInput: { questions: ONE_QUESTION, answers: { [ONE_QUESTION[0].question]: 'South bed' } } });
  await ended(yap, agent.id);
  await expect(thread(main).locator('.cbubble.assistant')).toHaveText(['Thanks: carrying on.']);

  // Several questions: each answered, then sent together — one option, several options, or their own words.
  await script(yap, asks(TWO_QUESTIONS), 'asks-two');
  await send(main, 'And tidy the notes.');
  await expect(card).toBeVisible({ timeout: 20_000 });
  await settled();
  const sets = card.getByTestId('chat-agent-question');
  const sendAnswers = card.getByRole('button', { name: 'Send', exact: true });
  await expect(sets).toHaveCount(2);
  await expect(sets.nth(1)).toContainText('Pick any that fit.');
  await expect(sendAnswers).toBeDisabled();
  await sets.nth(0).getByRole('button', { name: /Every day/ }).click();
  await expect(sets.nth(0).getByRole('button', { name: /Every day/ })).toHaveAttribute('aria-pressed', 'true');
  await expect(sendAnswers).toBeDisabled();
  await sets.nth(1).getByRole('button', { name: 'Watering', exact: true }).click();
  await sets.nth(1).getByRole('button', { name: 'Feeding', exact: true }).click();
  await sets.nth(1).getByRole('button', { name: 'Pests', exact: true }).click();
  // (Picked again: put back.)
  await sets.nth(1).getByRole('button', { name: 'Feeding', exact: true }).click();
  await expect(sets.nth(1).getByRole('button', { name: 'Feeding', exact: true })).toHaveAttribute('aria-pressed', 'false');
  await expect(sendAnswers).toBeEnabled();
  // Their own words for the first: what they meant, whatever was picked.
  await sets.nth(0).getByRole('button', { name: 'Something else…' }).click();
  await sets.nth(0).getByRole('textbox', { name: 'Your own answer' }).fill('Every other day');
  await expect(sets.nth(0).getByRole('button', { name: /Every day/ })).toHaveAttribute('aria-pressed', 'false');
  await shot(main, '41-several-questions-answered-together');
  await sendAnswers.click();
  await expect(card).toHaveCount(0);
  await expect.poll(() => decisions().length, { timeout: 20_000 }).toBe(2);
  expect(decisions()[1].behavior).toBe('allow');
  expect(decisions()[1].updatedInput.questions).toEqual(TWO_QUESTIONS);
  expect(decisions()[1].updatedInput.answers).toEqual({ [TWO_QUESTIONS[0].question]: 'Every other day', [TWO_QUESTIONS[1].question]: 'Watering, Pests' });
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).turnList[1]?.status, { timeout: 30_000 }).toBe('done');

  // "Let it decide": Claude chooses for itself, and is told to say what it chose.
  await script(yap, asks(ONE_QUESTION), 'asks-again');
  await send(main, 'One more thing.');
  await expect(card).toBeVisible({ timeout: 20_000 });
  await settled();
  await card.getByRole('button', { name: 'Let it decide' }).click();
  await expect(card).toHaveCount(0);
  await expect.poll(() => decisions().length, { timeout: 20_000 }).toBe(3);
  expect(decisions()[2].behavior).toBe('deny');
  expect(decisions()[2].message).toContain('The user left this one to you in Yap.');
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).turnList[2]?.status, { timeout: 30_000 }).toBe('done');
  // Its work says it asked: a step like any other.
  const log = (await yap.invoke('agent_get', { id: agent.id })).log;
  expect(log.filter((e) => e.step === 'Asking you a question')).toHaveLength(3);
  expect(log.some((e) => e.step === 'Waiting for you: it has a question')).toBe(true);
});

test('just chatting: Claude Code gets the words as they are, and the thread is the message and the answer — typed or out loud', async ({ yap, main, shot }) => {
  await script(yap, SAYS_BACK, 'says-back');
  await setConfig(yap, main, { speakReplies: true, agentsSpeak: 'voice' });
  await yap.invoke('tts_e2e_spoken', { clear: true });
  const before = (await agents(yap)).length;
  await codeChat(main);
  const HELLO = "Hey, just testing the app's working.";
  await send(main, HELLO);
  const agent = await ended(yap, (await newAgent(yap, before)).id);
  // The words as they were typed: nothing of Yap's added (it used to end "When you're done, finish with a
  // short summary of what you changed…", and a hello came back as "I didn't change anything this time").
  const wordsSeen = () => jsonLines(ARGS).map((l) => l.user_text);
  expect(wordsSeen()).toEqual([HELLO]);
  const messages = await messagesOf(yap, agent.conversation, 3);
  expect(messages[2].text).toBe(`Got: ${HELLO}`);
  // The thread: the message and the answer. No line of its own, no "Agent done", no work to show.
  await expect(thread(main).locator('.cbubble.assistant')).toHaveText([`Got: ${HELLO}`]);
  await expect.poll(() => laidOut(main)).toEqual(['you', 'answer']);
  await expect(thread(main).getByTestId('chat-agent-pill')).toHaveCount(0);
  await expect(thread(main).getByTestId('chat-agent-report')).toHaveCount(0);
  await shot(main, '50-a-plain-reply');

  // Out loud, the chat in view: the same — and the only thing said is the answer.
  const THANKS = 'Thanks, that was all.';
  await askAloud(yap, THANKS);
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).turnList[1]?.status, { timeout: 30_000 }).toBe('done');
  expect(wordsSeen()).toEqual([HELLO, THANKS]);
  const then = await messagesOf(yap, agent.conversation, 6);
  expect(then[5].text).toBe(`Got: ${THANKS}`);
  await expect.poll(() => spoken(yap), { timeout: 30_000 }).toEqual([`Got: ${THANKS}`]);
  await expect.poll(() => laidOut(main)).toEqual(['you', 'answer', 'you', 'answer']);
  await expect(thread(main).getByTestId('chat-agent-pill')).toHaveCount(0);
  await expect(thread(main).getByTestId('chat-agent-report')).toHaveCount(0);
  expect((await agents(yap)).length).toBe(before + 1);

  // A reply that ends with a question ("What do you need?") is still just the reply: never "The agent has a question".
  await setConfig(yap, main, { speakReplies: false });
  const ASKS = 'Are you still there?';
  await send(main, ASKS);
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).turnList[2]?.status, { timeout: 30_000 }).toBe('done');
  expect((await agents(yap)).find((j) => j.id === agent.id).turnList[2].asks ?? false).toBe(false);
  await expect(thread(main).locator('.cbubble.assistant')).toHaveText([`Got: ${HELLO}`, `Got: ${THANKS}`, `Got: ${ASKS}`]);
  await expect.poll(() => laidOut(main)).toEqual(['you', 'answer', 'you', 'answer', 'you', 'answer']);
  await expect(thread(main).getByTestId('chat-agent-pill')).toHaveCount(0);
  await expect(thread(main).getByTestId('chat-agent-report')).toHaveCount(0);
});

test('asked out loud with the Code chat in view: straight to its session, nothing said first, its own answer read aloud', async ({ yap, main }) => {
  await script(yap, WATERING, 'watering');
  await setConfig(yap, main, { speakReplies: true, agentsSpeak: 'voice' });
  await yap.invoke('tts_e2e_spoken', { clear: true });
  const before = (await agents(yap)).length;
  await codeChat(main);
  // A typed message first, so the Code chat exists and is the one in view.
  await send(main, 'Add a watering schedule to notes.md.');
  const agent = await newAgent(yap, before);
  const first = await ended(yap, agent.id);
  await messagesOf(yap, first.conversation, 3);
  // Typed: its answer isn't read aloud ("Read agent reports aloud": when asked by voice).
  expect(await spoken(yap)).toEqual([]);

  // Asked out loud, the chat in view: its session's next turn — no model of Chat's, and nothing said first.
  await script(yap, MINIMAP_TURN, 'minimap');
  await askAloud(yap, 'Could you add a minimap button for it as well?');
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).turnList.length, { timeout: 20_000 }).toBe(2);
  expect((await agents(yap)).length).toBe(before + 1);
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).turnList[1].status, { timeout: 30_000 }).toBe('done');
  const again = (await agents(yap)).find((j) => j.id === agent.id);
  expect(again.turnList[1]).toMatchObject({ n: 2, direct: true });
  expect(again.turnList[1].request.toLowerCase()).toContain('minimap button');
  expect(after(argsSeen()[1], '--resume')).toBe(again.session);
  // Its own words are the chat's answer, and — this turn was asked out loud — read aloud.
  const then = await messagesOf(yap, first.conversation, 6);
  expect(then.map((m) => m.kind || m.role)).toEqual(['user', 'agentReport', 'assistant', 'user', 'agentReport', 'assistant']);
  expect(then[3].voice).toBe(true);
  expect(then[5].text).toBe(DONE2);
  await expect.poll(() => spoken(yap), { timeout: 30_000 }).toEqual([DONE2]);
  // The thread: the spoken question, its session's work under it, the answer.
  await expect(thread(main).locator('.cbubble.assistant')).toHaveText([DONE1, DONE2]);
  await expect.poll(() => laidOut(main)).toEqual(['you', 'work', 'answer', 'changes', 'you', 'work', 'answer', 'changes']);
});

test('its session opens pages in Yap’s browser beside the chat, as Claude Code’s own app has its browser pane; its answer keeps them', async ({ yap, main, shot }) => {
  fs.rmSync(TOOLS, { force: true });
  await setConfig(yap, main, { webSearch: true });
  await script(yap, OPENS_A_PAGE, 'opens-a-page');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, `Bring up ${FORT_JOY_URL} beside the chat please.`);
  const agent = await newAgent(yap, before);
  // Its session lists Yap's browser, acting on its pages too (never the screen, switched off here), and may use it without a prompt.
  await expect.poll(() => toolDumps().length, { timeout: 20_000 }).toBeGreaterThan(0);
  const listed = toolDumps()[0].tools.map((t) => t.name);
  expect(listed).toEqual(expect.arrayContaining(['browser_navigate', 'browser_read', 'browser_screenshot', 'show_picture', 'browser_click', 'browser_type', 'browser_key']));
  for (const name of ['look_at_screen', 'search_memory']) expect(listed).not.toContain(name);
  expect(after(argsSeen()[0], '--allowedTools')).toContain('mcp__yap__browser_navigate');
  expect(after(argsSeen()[0], '--allowedTools')).toContain('mcp__yap__browser_click');
  // The page opens beside the chat, in its own tab, as a plan chat's does.
  await expect(main.getByTestId('chat-page')).toBeVisible({ timeout: 30_000 });
  await expect.poll(async () => (await yap.invoke('e2e_page_views')).some((v) => v.key === `page:${FORT_JOY_URL}` && v.loaded), { timeout: 20_000 }).toBe(true);
  const done = await ended(yap, agent.id);
  expect(toolDumps().find((d) => d.tool === 'browser_navigate')).toMatchObject({ isError: false });
  // Its work says so in plain words; no Agent tab opened.
  await expect(thread(main).getByTestId('chat-agent-work').getByRole('button').first()).toBeVisible();
  const log = (await yap.invoke('agent_get', { id: agent.id })).log;
  expect(log.some((e) => e.step === 'Opening wiki.example.com/wiki/Fort_Joy beside the chat')).toBe(true);
  // Its answer keeps the page (its pill under the answer, its tab back with the chat).
  const messages = await messagesOf(yap, done.conversation, 3);
  expect(messages[2].text).toBe(OPENED);
  expect(messages[2].pages?.map((p) => p.url)).toEqual([FORT_JOY_URL]);
  expect((await agents(yap)).find((j) => j.id === agent.id).turnList[0].beside?.pages?.length).toBe(1);
  // Under its answer, the page's card with its picture (chat/pages/thumb.rs), as in Chat — kept with the answer.
  const card = thread(main).getByTestId('chat-page-card');
  await expect(card).toHaveCount(1);
  await expect(card).toContainText('wiki.example.com, opened beside the chat');
  await expect(card.getByTestId('chat-page-thumb')).toBeVisible({ timeout: 20_000 });
  await expect.poll(async () => (await messagesOf(yap, done.conversation, 3))[2].pages?.[0]?.thumb?.id ?? '', { timeout: 20_000 }).toMatch(/^img_[0-9a-f]{16}$/);
  await shot(main, '70-a-page-opened-beside-the-chat');
  await main.getByTestId('chat-doc').getByRole('button', { name: 'Close the panel' }).click();
});

test('its session acts on the page as Claude Code’s own browser does: a collapsed section clicked open, a tab switched; buying asks first, in the thread', async ({ yap, main, shot }) => {
  test.setTimeout(120_000);
  fs.rmSync(TOOLS, { force: true });
  await setConfig(yap, main, { webSearch: true });
  await script(yap, CLICKS, 'clicks');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, `Open ${LEVELING_URL} and tell me the build order.`);
  const agent = await newAgent(yap, before);
  // Buying waits on the person: a card under its work in the thread, and in the page's strip. Don't.
  const card = thread(main).getByTestId('chat-page-confirm');
  await expect(card).toBeVisible({ timeout: 60_000 });
  await expect(card).toContainText('Buy the full guide');
  await shot(main, '72-acting-asks-before-buying');
  await card.getByRole('button', { name: "Don't" }).click();
  const done = await ended(yap, agent.id, 60_000);
  const dumps = toolDumps();
  const text = (d) => (d?.content || []).filter((b) => b.type === 'text').map((b) => b.text).join(' ');
  // Its session lists the acting tools.
  expect(dumps[0].tools.map((t) => t.name)).toEqual(expect.arrayContaining(['browser_click', 'browser_type', 'browser_key', 'browser_hover', 'browser_drag', 'browser_form_input']));
  const find = dumps.filter((d) => d.tool === 'browser_find').map(text);
  // (The refs it found, for the script's clicks.)
  expect(find[0]).toContain(`[${REF.order}]`);
  expect(find[1]).toContain(`[${REF.tab}]`);
  expect(find[2]).toContain(`[${REF.buy}]`);
  const clicks = dumps.filter((d) => d.tool === 'browser_click');
  expect(clicks.slice(0, 2).map((d) => d.isError)).toEqual([false, false]);
  // The section opened (its rows made by the page's own script on the click), and the tab switched.
  const reads = dumps.filter((d) => d.tool === 'browser_read').map(text);
  expect(reads[0]).toContain('10 Moss Shield Rank 1');
  // A real click (DevTools' input, isTrusted, as Claude Code's own browser clicks), never the script's own events.
  expect(reads[1]).toContain('Build: Damage (real click)');
  // One part: the heading's section, its rows a line each, in the page's own script.
  expect(reads[2]).toContain('"section":"Build Order"');
  // (The result is JSON as Claude Code gets it: its line breaks written \n.)
  expect(reads[2]).toMatch(/Build Order\\n10 Moss Shield Rank 1\\n11 Moss Shield Rank 2/);
  // Buying: asked, refused — nothing bought.
  expect(text(clicks[2])).toMatch(/didn't|not|refused|said no/i);
  expect(reads[1]).not.toContain('Bought');
  // Its work says what it did, in plain words.
  const log = (await yap.invoke('agent_get', { id: agent.id })).log;
  expect(log.some((e) => e.step === 'Clicking on the page beside the chat')).toBe(true);
  const messages = await messagesOf(yap, done.conversation, 3);
  expect(messages[2].text).toBe(CLICKED);
  await expect(card).toHaveAttribute('data-state', /refused|timedOut/);
  await main.getByTestId('chat-doc').getByRole('button', { name: 'Close the panel' }).click();
});

// 15 Nov 2026 (the Claude app keeps a card with the work it's about): a card asked after Claude read a message sent
// mid-turn goes under that message's part of the work — the latest — not under the message that asked.
test('a card asking before acting on a page goes with the work it’s about: the latest part, after the message Claude read', async ({ yap, main, shot }) => {
  test.setTimeout(120_000);
  fs.rmSync(TOOLS, { force: true });
  await setConfig(yap, main, { webSearch: true });
  await script(yap, ASKS_LATER, 'asks-later');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, `Open ${LEVELING_URL} and find the guide.`);
  const agent = await newAgent(yap, before);
  // On the slow read the person writes (a call is out: it goes at once, read as that call ends).
  await expect(thread(main).getByTestId('chat-agent-work').locator('[data-busy="true"] .wtext')).toHaveText('Reading notes.md', { timeout: 30_000 });
  await send(main, 'Buy the full guide if it is cheap.');
  const card = thread(main).locator('[data-testid="chat-page-confirm"][data-state="asking"]');
  await expect(card).toBeVisible({ timeout: 60_000 });
  await expect(card).toContainText('Buy the full guide');
  // In order: the message, the work up to where Claude read the next, that message, the work after it — and the card.
  const order = () =>
    thread(main)
      .locator('.cbubble.user, [data-testid="chat-agent-work"], [data-testid="chat-page-confirm"]')
      .evaluateAll((els) => els.map((e) => (e.dataset.testid === 'chat-agent-work' ? `work ${e.dataset.part}` : e.dataset.testid === 'chat-page-confirm' ? 'card' : 'you')));
  await expect.poll(order, { timeout: 20_000 }).toEqual(['you', 'work 0', 'you', 'work 1', 'card']);
  await shot(main, '73-the-card-with-the-latest-work');
  await card.getByRole('button', { name: "Don't" }).click();
  const done = await ended(yap, agent.id, 60_000);
  expect((await messagesOf(yap, done.conversation, 4)).at(-1).text).toBe(NOT_BOUGHT);
  // Answered, it stays with the work it was about.
  await expect(thread(main).getByTestId('chat-page-confirm')).toHaveAttribute('data-state', /refused|timedOut/);
  expect(await order()).toEqual(['you', 'work 0', 'you', 'work 1', 'card']);
  await main.getByTestId('chat-doc').getByRole('button', { name: 'Close the panel' }).click();
});

// The maintainer, 14 Nov 2026: the buy card "must not appear in bypass permissions" (Claude asks in the chat instead: its instructions, rpc.rs).
test('its session has Claude Code’s developer tools: the console, the network (secrets hidden), a script asked first, a phone’s layout in dark', async ({ yap, main }) => {
  test.setTimeout(120_000);
  fs.rmSync(TOOLS, { force: true });
  await setConfig(yap, main, { webSearch: true });
  await script(yap, DEV_TOOLS, 'dev-tools');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, `Open ${LEVELING_URL} and check its console and requests.`);
  const agent = await newAgent(yap, before);
  // A script asks first (outside Bypass): its card in the thread, its words on it. Allow once (twice).
  for (let i = 0; i < 3; i++) {
    const card = thread(main).getByTestId('chat-page-confirm').locator('.asking, [data-state="asking"]').first();
    const asking = thread(main).locator('[data-testid="chat-page-confirm"][data-state="asking"]').first();
    await expect(asking).toBeVisible({ timeout: 60_000 });
    await expect(asking).toContainText('run a script');
    await asking.getByRole('button', { name: 'Allow once' }).click();
    void card;
  }
  await ended(yap, agent.id, 60_000);
  const dumps = toolDumps();
  const text = (d) => (d?.content || []).filter((b) => b.type === 'text').map((b) => b.text).join(' ');
  const of = (tool, i = 0) => text(dumps.filter((d) => d.tool === tool)[i]);
  expect(dumps[0].tools.map((t) => t.name)).toEqual(expect.arrayContaining(['browser_console', 'browser_network', 'browser_javascript', 'browser_view']));
  expect(of('browser_console')).toContain('[log] Guide loaded');
  // Once: a line is never repeated by Yap (the same one again at once is counted, "(×N)").
  expect(of('browser_console').match(/Guide loaded/g)).toHaveLength(1);
  // The request, its token hidden, its status (the site has no such page: the stand-in's 404), at the page's own
  // address (support/fake-web.js says why it's relative).
  expect(of('browser_network')).toMatch(/GET \S+\/api\/progress\?token=REDACTED&level=20 4\d\d \[Fetch\]/);
  expect(of('browser_network')).not.toContain('abc123');
  expect(of('browser_javascript')).toContain('Leveling guide - Example Wiki / 2');
  expect(of('browser_view')).toContain('375×812 (touch), dark colours');
  expect(of('browser_javascript', 1)).toContain('375 true');
  expect(of('browser_view', 1)).toContain("the system's colours");
  // The panel's width again: no longer a phone's 375.
  expect(of('browser_tabs')).toContain('back to the panel');
  expect(of('browser_javascript', 2)).not.toMatch(/"value":"375"/);
  // Typed at the cursor in the field with the focus, as keys: the second after the first.
  expect(of('browser_type')).toContain('"field":"Healing"');
  expect(of('browser_type')).toContain('"typed":"as keys"');
  expect(of('browser_type', 1)).toContain('"field":"Healing guide"');
  // Real keystrokes, a combination among them; the scroll and the hover at a point done.
  // The words typed at the cursor came as key presses (no "(script)" mark), then the keys pressed.
  expect(of('browser_read')).toContain('Keys: H e a l i n g');
  expect(of('browser_read')).toContain('g u i d e Ctrl+a x');
  expect(dumps.filter((d) => ['browser_key', 'browser_scroll', 'browser_hover'].includes(d.tool)).map((d) => [d.tool, d.isError])).toEqual([['browser_key', false], ['browser_scroll', false], ['browser_hover', false], ['browser_scroll', false]]);
  // (The guide is shorter than the view: the wheel there moved nothing, and says so.)
  expect(of('browser_scroll')).toContain("Didn't scroll down at that point on wiki.example.com: nothing there goes further");
  // The tree: landmarks, the tabs with their state, headings by level, every node's ref; the folded rows not there.
  const tree = of('browser_read', 1);
  for (const want of ['- tablist', '- tab \\"Healing\\" (selected) [', '- heading (level 2) \\"Build Order\\"', '- button \\"Buy the full guide\\" [', '- paragraph \\"Keys: H e a l i n g']) expect(tree).toContain(want);
  expect(tree).not.toContain('Moss Shield');
  const controls = of('browser_read', 2);
  expect(controls).toContain('- tab \\"Damage\\"');
  expect(controls).not.toContain('heading');
  expect(of('browser_find')).toContain('tab \\"Damage\\"');
  expect(of('browser_scroll', 1)).toContain('Scrolled right on');
  expect(of('browser_scroll', 1)).toMatch(/"x":\s*[1-9]/);
  // How far it goes sideways, and a role neither a control nor a block of text has: found by it.
  expect(of('browser_scroll', 1)).toMatch(/"max_x":\s*[1-9]/);
  expect(of('browser_find', 1)).toMatch(/\[\d+\] tablist/);
  const log = (await yap.invoke('agent_get', { id: agent.id })).log;
  expect(log.some((e) => e.step === "Reading the page's console beside the chat")).toBe(true);
  await main.getByTestId('chat-doc').getByRole('button', { name: 'Close the panel' }).click();
});

test('the Dev servers menu starts the workspace’s server from .claude/launch.json and opens its page; ■ stops it; Add server writes one', async ({ yap, main, shot }) => {
  test.setTimeout(120_000);
  gardenServer(43_517);
  await setConfig(yap, main, { webSearch: true });
  await codeChat(main);
  // The browser (the title bar's button): a new tab offering the workspace's servers, as Claude Code's app does.
  await main.getByRole('button', { name: 'Browser', exact: true }).click();
  await expect(main.getByTestId('chat-page-new-servers').getByRole('button', { name: /garden/ })).toContainText(':43517');
  // The page's buttons in the panel's tab row, as the app has them; the address bar has its row to itself.
  await expect(main.getByTestId('chat-page-actions').getByTestId('chat-dev-servers')).toBeVisible();
  await expect(main.getByTestId('chat-page').getByTestId('chat-dev-servers')).toHaveCount(0);
  await main.getByTestId('chat-dev-servers').click();
  const row = main.getByTestId('chat-dev-server').filter({ hasText: 'garden' });
  await expect(row).toHaveAttribute('data-state', 'stopped');
  await shot(main, '80-dev-servers-menu');
  await row.getByTestId('chat-dev-server-start').click();
  // Its page beside the chat, from this PC (the one exception to "never this PC": a server running now).
  await expect(main.getByTestId('chat-page-address')).toHaveValue(/^http:\/\/localhost:\d+\/$/, { timeout: 30_000 });
  await expect(main.getByTestId('chat-panel-tab').last()).toHaveText('Garden planner (dev)', { timeout: 20_000 });
  await shot(main, '81-dev-server-page');
  // Running: said so in the menu; ■ stops it.
  await main.getByTestId('chat-dev-servers').click();
  await expect(row).toHaveAttribute('data-state', 'ready');
  // Open over the live page, the menu is in sight: a still of the page stands in for it, the page under Yap's own
  // (a window of its own, it covered the menu: the maintainer's screenshot, 15 Nov 2026).
  const standin = main.getByTestId('chat-page-standin');
  const devPage = async () => (await yap.invoke('e2e_page_views')).find((v) => v.loaded && /^http:\/\/localhost:\d+/.test(String(v.url || '')));
  await expect(standin).toBeVisible({ timeout: 3_000 });
  await expect.poll(async () => (await devPage())?.overYap).toBe(false);
  expect((await devPage()).layer).toBe('under');
  await shot(main, '82-dev-servers-over-the-page');
  // Shut, the page is back in sight and the still goes.
  await main.getByTestId('chat-dev-servers').click();
  await expect(standin).toHaveCount(0, { timeout: 3_000 });
  await expect.poll(async () => (await devPage())?.overYap).toBe(true);
  await main.getByTestId('chat-dev-servers').click();
  await expect(row).toHaveAttribute('data-state', 'ready');
  await row.getByTestId('chat-dev-server-stop').click();
  await expect(row).toHaveAttribute('data-state', 'stopped', { timeout: 15_000 });
  // Add server: written to launch.json, as the Claude Code app reads it.
  await main.getByTestId('chat-dev-server-add').click();
  const form = main.getByTestId('chat-dev-server-add-form');
  await form.getByLabel('Name').fill('docs');
  await form.getByLabel('Command').fill('npm run docs -- --port 4400');
  await form.getByLabel('Port').fill('4400');
  await form.getByRole('button', { name: 'Add' }).click();
  await expect(main.getByTestId('chat-dev-server').filter({ hasText: 'docs' })).toBeVisible();
  const launch = JSON.parse(fs.readFileSync(path.join(GARDEN, '.claude', 'launch.json'), 'utf8'));
  expect(launch.configurations.map((c) => c.name)).toEqual(['garden', 'docs']);
  expect(launch.configurations[1]).toEqual({ name: 'docs', runtimeExecutable: 'npm', runtimeArgs: ['run', 'docs', '--', '--port', '4400'], port: 4400 });
});

test('its session has the workspace’s dev servers, as the Claude Code app’s preview tools: started by name, its page beside the chat, its output, stopped', async ({ yap, main }) => {
  test.setTimeout(120_000);
  fs.rmSync(TOOLS, { force: true });
  gardenServer(43_518);
  await setConfig(yap, main, { webSearch: true });
  await script(yap, DEV_SERVER, 'dev-server');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'Start the dev server and tell me how many beds it shows.');
  const agent = await newAgent(yap, before);
  await ended(yap, agent.id, 90_000);
  const dumps = toolDumps();
  const text = (d) => (d?.content || []).filter((b) => b.type === 'text').map((b) => b.text).join(' ');
  const of = (tool, i = 0) => text(dumps.filter((d) => d.tool === tool)[i]);
  expect(dumps[0].tools.map((t) => t.name)).toEqual(expect.arrayContaining(['preview_start', 'preview_list', 'preview_stop', 'preview_logs']));
  expect(of('preview_list')).toContain('"name":"garden"');
  expect(of('preview_start')).toContain('Started ‘garden’ on port 43518');
  expect(of('preview_start')).toContain('"url":"http://localhost:43518/"');
  // The tab it opened in, by its number (as the browser tools take it).
  expect(of('preview_start')).toMatch(/"tab":\d+/);
  // Its page, read beside the chat.
  expect(of('browser_read')).toContain('Beds: 3');
  expect(of('preview_logs')).toContain('garden server on 43518');
  expect(of('preview_stop')).toContain('Stopped ‘garden’');
  expect(of('preview_stop')).toContain('"state":"stopped"');
  expect(dumps.filter((d) => d.tool.startsWith('preview_')).map((d) => [d.tool, d.isError])).toEqual([['preview_list', false], ['preview_start', false], ['preview_logs', false], ['preview_stop', false]]);
  // Its lines in the work, in words.
  const log = (await yap.invoke('agent_get', { id: agent.id })).log;
  expect(log.some((e) => e.step === 'Starting the dev server ‘garden’')).toBe(true);
  await main.getByTestId('chat-doc').getByRole('button', { name: 'Close the panel' }).click();
});

/** A tiny PNG (1×1, opaque). */
const DOT_PNG = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==', 'base64');

test('an HTML file in its workspace opens beside the chat: its folder served (its picture, its files), nothing outside it, never a folder the chat can’t use', async ({ yap, main }) => {
  test.setTimeout(120_000);
  fs.rmSync(TOOLS, { force: true });
  // The page Claude wrote, in the workspace: a picture and a file of its folder, and a file above it it never reaches.
  const page = path.join(GARDEN, 'page-preview');
  const outside = path.join(os.tmpdir(), `yap-e2e-outside-${process.pid}`);
  fs.rmSync(page, { recursive: true, force: true });
  fs.mkdirSync(path.join(page, 'img'), { recursive: true });
  fs.mkdirSync(outside, { recursive: true });
  fs.writeFileSync(path.join(page, 'img', 'bed one.png'), DOT_PNG);
  fs.writeFileSync(path.join(page, 'notes.txt'), 'water at dawn');
  fs.writeFileSync(path.join(GARDEN, 'beds-secret.txt'), 'never for pages');
  fs.writeFileSync(
    path.join(page, 'index.html'),
    `<!doctype html><title>Garden preview</title><h1>Three beds</h1>
<p id="pic">picture: waiting</p><p id="notes">notes: waiting</p><p id="up">outside: waiting</p>
<img src="img/bed%20one.png" onload="document.getElementById('pic').textContent='picture: loaded'" onerror="document.getElementById('pic').textContent='picture: failed'">
<script>
fetch('notes.txt').then(r => r.text()).then(t => document.getElementById('notes').textContent = 'notes: ' + t);
fetch('../beds-secret.txt').then(r => document.getElementById('up').textContent = 'outside: ' + r.status, () => document.getElementById('up').textContent = 'outside: refused');
</script>`
  );
  fs.writeFileSync(path.join(outside, 'page.html'), '<h1>Elsewhere</h1>');
  await setConfig(yap, main, { webSearch: true });
  try {
    await script(
      yap,
      [
        { _wait_user: true },
        { _dump_args: ARGS },
        init(),
        { _mcp: { list: true, dump: TOOLS } },
        ...call(41, 'browser_navigate', { url: '{{cwd}}\\page-preview\\index.html' }),
        ...call(42, 'browser_wait', { seconds: 1 }),
        ...call(43, 'browser_read', {}),
        // A page outside the workspace, the chat not in Bypass permissions: refused, saying where pages open from.
        ...call(44, 'browser_navigate', { url: path.join(outside, 'page.html') }),
        said('l99', [{ type: 'text', text: 'The preview shows three beds.' }], 'end_turn'),
        result('The preview shows three beds.', 0.01),
        { _wait_user: true },
      ],
      'local-page'
    );
    const before = (await agents(yap)).length;
    await codeChat(main);
    await send(main, 'Open the preview page you wrote and tell me what it shows.');
    const agent = await newAgent(yap, before);
    await ended(yap, agent.id, 90_000);
    const dumps = toolDumps();
    const text = (d) => (d?.content || []).filter((b) => b.type === 'text').map((b) => b.text).join(' ');
    const of = (tool, i = 0) => dumps.filter((d) => d.tool === tool)[i];
    // Opened at an address of Yap's own, never a file: address.
    expect(of('browser_navigate').isError).toBe(false);
    expect(text(of('browser_navigate'))).toContain('Brought up index.html beside the chat');
    // At an address of Yap's own (its file's name on the chip, never the token).
    const views = await yap.invoke('e2e_page_views');
    expect(views.some((v) => /^https:\/\/[0-9a-f]{32}\.files\.yap\.invalid\/index\.html$/.test(String(v.url || '')))).toBe(true);
    // Its words, its picture and its folder's file; the file above its folder never.
    const read = text(of('browser_read'));
    expect(read).toContain('Three beds');
    expect(read).toContain('picture: loaded');
    expect(read).toContain('notes: water at dawn');
    expect(read).toContain('outside: 404');
    expect(read).not.toContain('never for pages');
    // Outside the workspace: refused, saying where a page opens from.
    expect(of('browser_navigate', 1).isError).toBe(true);
    expect(text(of('browser_navigate', 1))).toContain("in this chat's workspace or a folder it added");
    await main.getByTestId('chat-doc').getByRole('button', { name: 'Close the panel' }).click();
  } finally {
    fs.rmSync(page, { recursive: true, force: true });
    fs.rmSync(path.join(GARDEN, 'beds-secret.txt'), { force: true });
    fs.rmSync(outside, { recursive: true, force: true });
  }
});

// 12 Dec 2026, a Code chat's Claude setting up a Discord server: the server's icon needed a file picker, and no
// browser tool could give a page a file.
test('files from its workspace go to a page’s file field after the person’s OK: the field itself, or the picker a button opens (Windows’ never shows)', async ({ yap, main, shot }) => {
  test.setTimeout(120_000);
  fs.rmSync(TOOLS, { force: true });
  const page = path.join(GARDEN, 'upload-page');
  fs.rmSync(page, { recursive: true, force: true });
  fs.mkdirSync(page, { recursive: true });
  fs.writeFileSync(path.join(page, 'icon.png'), DOT_PNG);
  fs.writeFileSync(path.join(page, 'banner.png'), Buffer.concat([DOT_PNG, DOT_PNG]));
  fs.writeFileSync(
    path.join(page, 'index.html'),
    `<!doctype html><title>Server settings</title><h1>Server overview</h1>
<label for="icon">Server icon</label><input type="file" id="icon" accept=".png">
<button id="pick">Pick a banner</button>
<p id="got">icon: none</p><p id="banner">banner: none</p>
<script>
const said = (id, what, f) => document.getElementById(id).textContent = what + ': ' + (f ? f.name + ' ' + f.size + ' bytes' : 'none');
document.getElementById('icon').addEventListener('change', (e) => said('got', 'icon', e.target.files[0]));
document.getElementById('pick').addEventListener('click', () => {
  const i = document.createElement('input');
  i.type = 'file';
  i.onchange = () => said('banner', 'banner', i.files[0]);
  i.click();
});
</script>`
  );
  await setConfig(yap, main, { webSearch: true });
  try {
    await script(
      yap,
      [
        { _wait_user: true },
        { _dump_args: ARGS },
        init(),
        { _mcp: { list: true, dump: TOOLS } },
        ...call(51, 'browser_navigate', { url: '{{cwd}}\\upload-page\\index.html' }),
        ...call(52, 'browser_read', { mode: 'elements' }),
        // The field itself (ref 1), then the button that makes its own field as it's clicked (ref 2).
        ...call(53, 'browser_upload', { ref: 1, paths: ['{{cwd}}\\upload-page\\icon.png'] }),
        ...call(54, 'browser_upload', { ref: 2, paths: ['{{cwd}}\\upload-page\\banner.png'] }),
        ...call(55, 'browser_read', {}),
        said('u99', [{ type: 'text', text: 'The icon and the banner are uploaded.' }], 'end_turn'),
        result('The icon and the banner are uploaded.', 0.01),
        { _wait_user: true },
      ],
      'upload'
    );
    const before = (await agents(yap)).length;
    await codeChat(main);
    await send(main, 'Open the settings page you wrote and upload the icon and the banner.');
    const agent = await newAgent(yap, before);
    // Asked first, each time: what goes, from where, to where.
    for (const name of ['icon.png', 'banner.png']) {
      const asking = thread(main).locator('[data-testid="chat-page-confirm"][data-state="asking"]').first();
      await expect(asking).toBeVisible({ timeout: 60_000 });
      await expect(asking).toContainText(`Yap wants to upload ‘${name}’ from`);
      await expect(asking).toContainText('upload-page to index.html, a page on this PC');
      await expect(asking).toContainText('It sends files from your PC to the site.');
      if (name === 'icon.png') await shot(main, '80-an-upload-asks-first');
      await asking.getByRole('button', { name: 'Allow once' }).click();
    }
    await ended(yap, agent.id, 90_000);
    const dumps = toolDumps();
    const text = (d) => (d?.content || []).filter((b) => b.type === 'text').map((b) => b.text).join(' ');
    const of = (tool, i = 0) => dumps.filter((d) => d.tool === tool)[i];
    expect(dumps[0].tools.map((t) => t.name)).toContain('browser_upload');
    // The file field said so in the read; each upload went, as the page heard it (its change, the file's size).
    expect(text(of('browser_read'))).toContain('(a file field: browser_upload)');
    expect(of('browser_upload').isError).toBe(false);
    expect(text(of('browser_upload'))).toContain('Uploaded icon.png to ‘Server icon’');
    expect(of('browser_upload', 1).isError, text(of('browser_upload', 1))).toBe(false);
    const read = text(of('browser_read', 1));
    expect(read).toContain(`icon: icon.png ${DOT_PNG.length} bytes`);
    expect(read).toContain(`banner: banner.png ${DOT_PNG.length * 2} bytes`);
    await main.getByTestId('chat-doc').getByRole('button', { name: 'Close the panel' }).click();
  } finally {
    fs.rmSync(page, { recursive: true, force: true });
  }
});

// 12 Dec 2026: no limit on typing now (200 characters until then), and a line break is Shift+Enter, so a chat app's
// box takes a long message whole instead of sending each line.
const WELCOME = `${'Welcome to the guild hall, adventurer. '.repeat(7).trim()}\nRead the rules channel before you post.`;
test('a long message with a line break goes into a chat box whole: Shift+Enter between its lines sends nothing, and its card shows it all', async ({ yap, main }) => {
  test.setTimeout(120_000);
  fs.rmSync(TOOLS, { force: true });
  const page = path.join(GARDEN, 'chat-box');
  fs.rmSync(page, { recursive: true, force: true });
  fs.mkdirSync(page, { recursive: true });
  fs.writeFileSync(
    path.join(page, 'index.html'),
    `<!doctype html><title>Channel</title><h1>welcome</h1>
<textarea id="box" aria-label="Message the channel"></textarea>
<p id="sent">sent: 0</p><p id="now">box: empty</p>
<script>
const box = document.getElementById('box');
let sent = 0, trusted = true;
box.addEventListener('keydown', (e) => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); document.getElementById('sent').textContent = 'sent: ' + ++sent; } });
box.addEventListener('input', (e) => { trusted = trusted && e.isTrusted; document.getElementById('now').textContent = 'box: ' + box.value.length + ' characters, ' + box.value.split('\\n').length + ' lines, ' + (trusted ? 'typed' : 'set by a script'); });
</script>`
  );
  await setConfig(yap, main, { webSearch: true });
  try {
    await script(
      yap,
      [
        { _wait_user: true },
        { _dump_args: ARGS },
        init(),
        { _mcp: { list: true, dump: TOOLS } },
        ...call(61, 'browser_navigate', { url: '{{cwd}}\\chat-box\\index.html' }),
        ...call(62, 'browser_read', { mode: 'elements' }),
        // Clicked into, then typed at the cursor (no ref): real input, as Claude Code's own browser types.
        ...call(63, 'browser_click', { ref: 1 }),
        ...call(64, 'browser_type', { text: WELCOME }),
        ...call(65, 'browser_read', {}),
        said('t99', [{ type: 'text', text: 'The welcome message is in the box.' }], 'end_turn'),
        result('The welcome message is in the box.', 0.01),
        { _wait_user: true },
      ],
      'long-typing'
    );
    const before = (await agents(yap)).length;
    await codeChat(main);
    await send(main, 'Open the channel page and write a welcome message in its box, but don’t send it.');
    const agent = await newAgent(yap, before);
    // Words that are neither the person's nor the page's: asked first, every one of them on the card.
    const asking = thread(main).locator('[data-testid="chat-page-confirm"][data-state="asking"]').first();
    await expect(asking).toBeVisible({ timeout: 60_000 });
    await expect(asking).toContainText('Yap wants to type into ‘Message the channel’');
    await expect(asking.getByTestId('chat-page-confirm-text')).toContainText('Read the rules channel before you post.');
    expect((await asking.getByTestId('chat-page-confirm-text').textContent()).length).toBe(WELCOME.length);
    await asking.getByRole('button', { name: 'Allow once' }).click();
    await ended(yap, agent.id, 90_000);
    const dumps = toolDumps();
    const text = (d) => (d?.content || []).filter((b) => b.type === 'text').map((b) => b.text).join(' ');
    const of = (tool, i = 0) => dumps.filter((d) => d.tool === tool)[i];
    expect(of('browser_type').isError, text(of('browser_type'))).toBe(false);
    const read = text(of('browser_read', 1));
    // As a person types it (trusted input events: keys, then the rest inserted), never the script's fallback.
    expect(read).toContain(`box: ${WELCOME.length} characters, 2 lines, typed`);
    expect(read).toContain('sent: 0');
    await main.getByTestId('chat-doc').getByRole('button', { name: 'Close the panel' }).click();
  } finally {
    fs.rmSync(page, { recursive: true, force: true });
  }
});

const FIRST_ANSWER = 'The page draft is in docs/.';
const OUTSIDE_ANSWER = "I couldn't open the preview: Yap told me files on this PC never open beside the chat.";
/** A Code chat's Claude answers the person, then a message from an AI app outside Yap (Yap's MCP server): each
 * turn by what it was sent, whether it runs in the same process or a new one. */
const TALKS_TO_AN_APP = [
  { _wait_user: true },
  { _dump_args: ARGS },
  init(),
  { _if_text: 'Write the page draft.' },
  said('t1', [{ type: 'text', text: FIRST_ANSWER }], 'end_turn'),
  result(FIRST_ANSWER, 0.01),
  { _if_text: 'Why did you render the preview' },
  said('t2', [{ type: 'text', text: OUTSIDE_ANSWER }], 'end_turn'),
  result(OUTSIDE_ANSWER, 0.01),
  { _if_text: '' },
  { _wait_user: true },
  { _if_text: 'Why did you render the preview' },
  said('t3', [{ type: 'text', text: OUTSIDE_ANSWER }], 'end_turn'),
  result(OUTSIDE_ANSWER, 0.01),
  { _if_text: '' },
  { _wait_user: true },
];

test('an AI app talks to a Code chat’s Claude through yap.exe mcp: straight in, shown as its, the answer back; never while it’s off', async ({ yap, main, shot }) => {
  test.setTimeout(150_000);
  await setConfig(yap, main, { bridgeEnabled: true, mcpCodeChats: false });
  await script(yap, TALKS_TO_AN_APP, 'talks-to-an-app');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'Write the page draft.');
  const agent = await newAgent(yap, before);
  await ended(yap, agent.id, 60_000);
  await expect(thread(main).getByText(FIRST_ANSWER)).toBeVisible({ timeout: 30_000 });

  // Off (the default): the tools aren't offered, and a call is refused, saying where the switch is.
  const exe = path.join(yap.appDir, 'yap.exe');
  const off = startMcp(exe, { YAP_BRIDGE_FILE: yap.bridgeFile });
  try {
    await off.initialize();
    const names = await off.toolNames();
    expect(names).not.toContain('message_code_chat');
    const refused = await off.tool('list_code_chats', {});
    expect(refused.isError).toBe(true);
    expect(refused.text).toContain('Let AI apps talk to your Code chats');
  } finally {
    await off.close();
  }

  // On: listed, read, and a message straight in; its answer comes back.
  await setConfig(yap, main, { bridgeEnabled: true, mcpCodeChats: true });
  const mcp = startMcp(exe, { YAP_BRIDGE_FILE: yap.bridgeFile });
  try {
    // (As Claude Code names itself: shown as Claude Code, with Claude's logo.)
    await mcp.initialize('2025-06-18', 'claude-code');
    expect(await mcp.toolNames()).toEqual(expect.arrayContaining(['list_code_chats', 'read_code_chat', 'message_code_chat']));
    const listed = await mcp.tool('list_code_chats', {});
    expect(listed.isError).toBe(false);
    expect(listed.text).toContain('garden-planner');
    const id = Number(/Chat (\d+):/.exec(listed.text)?.[1]);
    expect(id).toBeGreaterThan(0);
    const read = await mcp.tool('read_code_chat', { chat: id });
    expect(read.text).toContain('Write the page draft.');
    expect(read.text).toContain(FIRST_ANSWER);
    // A long message, as one Claude writes to another: shown whole, never folded.
    const LONG = `Claude Code here, working on Yap with the user. Why did you render the preview with Edge?\n\n${'More about the page and its pictures. '.repeat(30)}`;
    const asked = await mcp.tool('message_code_chat', { chat: id, text: LONG, wait: 12 });
    expect(asked.isError).toBe(false);
    expect(asked.text).toContain('answered');
    expect(asked.text).toContain(OUTSIDE_ANSWER);
    // In the chat: from the app, never the person's bubble; its Claude told it isn't the user.
    const block = thread(main).getByTestId('chat-linked-block').filter({ hasText: 'Why did you render the preview with Edge?' });
    await expect(block).toBeVisible();
    await expect(block.getByTestId('chat-linked-app')).toHaveText('Claude Code');
    await expect(block).toContainText('outside Yap');
    await expect(block).toHaveAttribute('data-block', 'outside');
    await expect(block.getByTestId('chat-linked-claude')).toBeVisible();
    await expect(block.getByTestId('chat-linked-more')).toHaveCount(0);
    await expect(block.locator('.lbody')).not.toHaveClass(/folded/);
    await shot(main, 'outside-message');
    const messages = (await yap.invoke('chat_get', { id })).messages;
    const event = messages.find((m) => m.kind === 'chatEvent' && m.text.includes('from="outside"'));
    expect(event?.text).toContain("It isn't the user");
    expect(event?.text).toContain('title="Claude Code"');
    // Read back, it says who said it.
    expect((await mcp.tool('read_code_chat', { chat: id })).text).toContain('[message from Claude Code, outside Yap]');
  } finally {
    await mcp.close();
    await setConfig(yap, main, { mcpCodeChats: false });
  }
});

/** The fake guide open beside a Code chat by its address bar (no Claude): its page's key. */
const guideBeside = (yap, main) => pageBeside(yap, main, LEVELING_URL, 'guide/leveling');

/** Page `url` open beside a Code chat by its address bar (no Claude), once one with `part` in its address has loaded: its key. */
async function pageBeside(yap, main, url, part) {
  await main.getByRole('button', { name: 'Browser', exact: true }).click();
  const address = main.getByTestId('chat-page-address');
  await address.fill(url);
  await address.press('Enter');
  let key = null;
  await expect
    .poll(async () => {
      const v = (await yap.invoke('e2e_page_views')).find((x) => String(x.url || '').includes(part) && x.loaded);
      key = v?.key ?? null;
      return !!key;
    }, { timeout: 20_000, message: `${part} to load beside the chat` })
    .toBe(true);
  return key;
}

test('Select an element on a page beside the chat: DevTools’ own inspect mode, its chip in the message box, sent to the session with its picture', async ({ yap, main, shot }) => {
  test.setTimeout(120_000);
  await setConfig(yap, main, { webSearch: true });
  await script(yap, SEES, 'element-seen');
  const before = (await agents(yap)).length;
  await codeChat(main);
  const key = await guideBeside(yap, main);
  // The arrow at the end of the address row (Ctrl+Shift+S): the tools under the page, Select on.
  await main.getByTestId('chat-page-select').click();
  await expect(main.getByTestId('chat-page-tools')).toBeVisible();
  await expect(main.getByTestId('chat-page-tool-select')).toHaveClass(/\bon\b/);
  await expect(main.getByTestId('chat-page-tool-select')).toHaveAttribute('title', /^Select element \(Ctrl\+Shift\+S\)/);
  await shot(main, '84-select-an-element');
  // A person's click on the guide's "Build: Healing" line (real input at its point: the inspect overlay takes it).
  const at = JSON.parse(
    await yap.invoke('e2e_page_view_eval', { key, script: "(() => { const r = document.getElementById('build').getBoundingClientRect(); return { x: r.left + 12, y: r.top + r.height / 2 }; })()" }),
  );
  await yap.invoke('e2e_page_click', { key, x: at.x, y: at.y });
  // Its chip in the message box; the tools closed (one pick, as the Claude Code app's).
  const chip = main.getByTestId('chat-elements').getByTestId('chat-element-chip');
  await expect(chip).toHaveCount(1, { timeout: 20_000 });
  await expect(chip).toContainText('<p id="build">');
  await expect(main.getByTestId('chat-page-tools')).toHaveCount(0);
  // Its card: "Included with your message", the element, its words, more details; its picture in it, not a tile.
  await chip.getByRole('button', { name: /Element/ }).focus();
  const card = chip.getByTestId('chat-element-card');
  await expect(card).toBeVisible();
  await expect(card).toContainText('Included with your message');
  await expect(card.getByTestId('chat-element-line')).toHaveText('<p id="build" />');
  await expect(card.getByTestId('chat-element-text')).toHaveText('Build: Healing');
  await expect(card.locator('img.elpic')).toBeVisible();
  await expect(card.getByTestId('chat-element-more')).toContainText(/Show \d+ more details/);
  await shot(main, '85-an-element-in-the-message-box');
  await expect(main.getByTestId('chat-attachments')).toHaveCount(0);
  const waiting = await yap.invoke('chat_waiting_get');
  expect(waiting.images.map((i) => i.source)).toEqual(['element']);
  // Sent: the session gets the words, the element's block after them, and its picture.
  await send(main, 'Make this line bold.');
  const agent = await newAgent(yap, before);
  const done = await ended(yap, agent.id, 60_000);
  const seen = jsonLines(ARGS).at(-1);
  expect(seen.user_text).toMatch(/^Make this line bold\.\n\n<selected-element page="[^"]*guide\/leveling" tag="p" id="build" picture="attached">/);
  expect(seen.user_text).toContain('<text>Build: Healing</text>');
  // (No React on the guide: no React part, nothing about it on its card.)
  expect(seen.user_text).not.toContain('<react');
  expect(seen.user_text).toContain('<path>');
  expect(seen.user_pictures).toHaveLength(1);
  // The question shows the words and a chip, never the block; the box is empty again.
  const sent = thread(main).getByTestId('chat-elements-sent');
  await expect(sent.getByTestId('chat-element-chip')).toContainText('<p id="build">');
  await expect(thread(main)).not.toContainText('<selected-element');
  await expect(main.getByTestId('chat-elements')).toHaveCount(0);
  // Saved with its source: the element's picture is its chip's, never a screenshot of the question
  // (Yap Lab, 14 Nov 2026: it was kept as "snip" and showed as a tile once the chat was read again).
  const question = (await yap.invoke('chat_get', { id: done.conversation })).messages.find((m) => m.role === 'user');
  expect(question.images.map((i) => i.source)).toEqual(['element']);
  await expect(thread(main).locator('.shots')).toHaveCount(0);
  await sent.getByRole('button', { name: /Element/ }).focus();
  await expect(sent.getByTestId('chat-element-card').locator('img.elpic')).toBeVisible();
  await main.getByTestId('chat-doc').getByRole('button', { name: 'Close the panel' }).click();
});

test('Select an element on a React page: its component, owners, props and source on its card and in its block; a page without React unchanged', async ({ yap, main, shot }) => {
  // (15 Nov 2026, chat/pages/pick.rs ReactPart: React 19's own development build, read from its fiber on the node.)
  test.setTimeout(120_000);
  await setConfig(yap, main, { webSearch: true });
  await script(yap, SEES, 'react-element-seen');
  const before = (await agents(yap)).length;
  await codeChat(main);
  const key = await pageBeside(yap, main, BASKET_URL, 'shop.example.com/basket');
  // The app has drawn its rows.
  await expect.poll(async () => JSON.parse(await yap.invoke('e2e_page_view_eval', { key, script: "!!document.getElementById('remove-2')" })), { timeout: 20_000 }).toBe(true);
  await main.getByTestId('chat-page-select').click();
  await expect(main.getByTestId('chat-page-tool-select')).toHaveClass(/\bon\b/);
  // A person's click on the Moss Walker's Remove button.
  const at = JSON.parse(
    await yap.invoke('e2e_page_view_eval', { key, script: "(() => { const r = document.getElementById('remove-2').getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; })()" }),
  );
  await yap.invoke('e2e_page_click', { key, x: at.x, y: at.y });
  const chip = main.getByTestId('chat-elements').getByTestId('chat-element-chip');
  await expect(chip).toHaveCount(1, { timeout: 20_000 });
  await expect(chip).toContainText('<button id="remove-2">');
  // Its card: the component and where its JSX was written, first; its owners and props with the details.
  const line = BASKET_APP.split('\n').findIndex((l) => l.includes("jsx('button'")) + 1;
  await chip.getByRole('button', { name: /Element/ }).focus();
  const card = chip.getByTestId('chat-element-card');
  await expect(card.getByTestId('chat-element-component')).toHaveText('<BasketRow />');
  await expect(card.getByTestId('chat-element-source')).toHaveText(new RegExp(`^src/Basket\\.js:${line}:\\d+ \\(as the page serves it\\)$`));
  await card.getByTestId('chat-element-more').click();
  await expect(card).toContainText('Owners');
  await expect(card).toContainText('BasketPage ‹ App');
  await expect(card).toContainText('onRemove: ƒ handleRemove');
  await expect(card).toContainText('item: {id, name, price}');
  await shot(main, '87-a-react-element-in-the-message-box');
  // Sent: the block carries its React part.
  await send(main, 'Make this button red.');
  const agent = await newAgent(yap, before);
  await ended(yap, agent.id, 60_000);
  const seen = jsonLines(ARGS).at(-1);
  expect(seen.user_text).toMatch(/^Make this button red\.\n\n<selected-element page="[^"]*shop\.example\.com\/basket" tag="button" id="remove-2"/);
  expect(seen.user_text).toMatch(new RegExp(`<react component="BasketRow" source="src/Basket\\.js:${line}:\\d+ \\(as the page serves it\\)" build="development">\\n<owners>BasketPage ‹ App</owners>\\n<props>`));
  expect(seen.user_text).toContain('onRemove: ƒ handleRemove');
  expect(seen.user_text).toContain('currency: "GBP"');
  // The sent question's chip shows the same from its block.
  const sent = thread(main).getByTestId('chat-elements-sent');
  await sent.getByRole('button', { name: /Element/ }).focus();
  await expect(sent.getByTestId('chat-element-component')).toHaveText('<BasketRow />');
  await expect(sent.getByTestId('chat-element-source')).toContainText(`src/Basket.js:${line}:`);
  // The page itself unchanged: still its two rows, nothing added to its nodes but React's own.
  expect(JSON.parse(await yap.invoke('e2e_page_view_eval', { key, script: "document.querySelectorAll('.basket-row').length" }))).toBe(2);
  await main.getByTestId('chat-doc').getByRole('button', { name: 'Close the panel' }).click();
});

test('Annotate a page beside the chat: a rectangle and words drawn on a still of it, Ctrl+Z, its picture in the message box', async ({ yap, main, shot }) => {
  test.setTimeout(90_000);
  await setConfig(yap, main, { webSearch: true });
  await codeChat(main);
  const key = await guideBeside(yap, main);
  await main.getByTestId('chat-page-select').click();
  // A shape: a still of the page in its place (the live page out of sight), to draw on.
  await main.getByTestId('chat-page-tool-shape').click();
  const surface = main.getByTestId('chat-page-annotate');
  await expect(surface).toBeVisible();
  await expect.poll(async () => (await yap.invoke('e2e_page_views')).find((v) => v.key === key)?.onScreen, { timeout: 10_000 }).toBe(false);
  const canvas = main.getByTestId('chat-page-annotate-canvas');
  const box = await canvas.boundingBox();
  await main.mouse.move(box.x + 30, box.y + 30);
  await main.mouse.down();
  await main.mouse.move(box.x + 160, box.y + 110, { steps: 6 });
  await main.mouse.up();
  await expect(surface).toHaveAttribute('data-marks', '1');
  // Words where you click.
  await main.getByTestId('chat-page-tool-text').click();
  await canvas.click({ position: { x: 40, y: 140 } });
  const words = main.getByTestId('chat-page-annotate-text');
  await words.fill('this one');
  await words.press('Enter');
  await expect(surface).toHaveAttribute('data-marks', '2');
  // An ellipse from the shapes, and Ctrl+Z takes it back.
  await main.getByTestId('chat-page-tool-shapes').click();
  await main.getByTestId('chat-page-shape-ellipse').click();
  await main.mouse.move(box.x + 200, box.y + 40);
  await main.mouse.down();
  await main.mouse.move(box.x + 260, box.y + 90, { steps: 4 });
  await main.mouse.up();
  await expect(surface).toHaveAttribute('data-marks', '3');
  await main.keyboard.press('Control+z');
  await expect(surface).toHaveAttribute('data-marks', '2');
  await shot(main, '86-annotating-a-page');
  // Add to message: the marked still in the box as a picture; the live page back.
  await main.getByTestId('chat-page-tool-add').click();
  await expect(main.getByTestId('chat-page-tools')).toHaveCount(0);
  await expect(main.getByTestId('chat-attachments').locator('.shotchip')).toHaveCount(1, { timeout: 10_000 });
  const waiting = await yap.invoke('chat_waiting_get');
  expect(waiting.images.map((i) => i.source)).toEqual(['annotation']);
  await expect.poll(async () => (await yap.invoke('e2e_page_views')).find((v) => v.key === key)?.onScreen, { timeout: 10_000 }).toBe(true);
  await yap.invoke('chat_waiting_clear');
  await main.getByTestId('chat-doc').getByRole('button', { name: 'Close the panel' }).click();
});

test('in Bypass permissions acting on a page asks nothing: no card, the click goes ahead', async ({ yap, main }) => {
  test.setTimeout(90_000);
  fs.rmSync(TOOLS, { force: true });
  await yap.invoke('agent_bypass_confirmed');
  await setConfig(yap, main, { webSearch: true, agentsMode: 'bypassPermissions' });
  await script(yap, BUYS, 'buys');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, `Open ${LEVELING_URL} and buy the full guide for me.`);
  const agent = await newAgent(yap, before);
  const done = await ended(yap, agent.id, 60_000);
  expect(done.turnList[0].mode).toBe('bypassPermissions');
  const text = (d) => (d?.content || []).filter((b) => b.type === 'text').map((b) => b.text).join(' ');
  const click = toolDumps().find((d) => d.tool === 'browser_click');
  expect(click.isError).toBe(false);
  expect(text(toolDumps().find((d) => d.tool === 'browser_read'))).toContain('Bought');
  await expect(thread(main).getByTestId('chat-page-confirm')).toHaveCount(0);
  await expect(main.getByTestId('chat-page').getByText('Allow once')).toHaveCount(0);
  await main.getByTestId('chat-doc').getByRole('button', { name: 'Close the panel' }).click();
});

test("a page script: its own scope, a promise awaited, its wait, a long value read on or saved; in Bypass a written address opens after a page", async ({ yap, main }) => {
  test.setTimeout(120_000);
  fs.rmSync(TOOLS, { force: true });
  fs.rmSync(path.join(GARDEN, 'guide.json'), { force: true });
  await yap.invoke('agent_bypass_confirmed');
  await setConfig(yap, main, { webSearch: true, agentsMode: 'bypassPermissions' });
  await script(yap, SCRIPT_LIMITS, 'script-limits');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, `Open ${LEVELING_URL} and capture what it says.`);
  const agent = await newAgent(yap, before);
  await ended(yap, agent.id, 90_000);
  const dumps = toolDumps();
  const text = (d) => (d?.content || []).filter((b) => b.type === 'text').map((b) => b.text).join(' ');
  const runs = dumps.filter((d) => d.tool === 'browser_javascript');
  const value = (i) => JSON.parse(text(runs[i])).data?.value;
  // Each call its own scope: let i declared again.
  expect([runs[0].isError, value(0), runs[1].isError, value(1)]).toEqual([false, '1', false, '2']);
  // A promise it returned, awaited.
  expect(value(2)).toBe('later');
  // Its own wait, past which it says so plainly.
  expect(runs[3].isError).toBe(true);
  expect(text(runs[3])).toContain('Timed out after 1 s: the script may still be running in the page');
  // A long value says where it was cut, and reads on without running again.
  const cut = JSON.parse(text(runs[4]));
  expect(cut.data.cut).toEqual({ from: 0, to: 20000, of: 25000 });
  expect(cut.note).toContain('browser_javascript with offset 20000 and no code reads on');
  const rest = JSON.parse(text(runs[5]));
  expect(rest.data.value).toBe('x'.repeat(5000));
  expect(rest.displayText).toBe('Read a script\'s value from wiki.example.com again');
  // Saved whole to a file in the workspace, never through the model.
  const saved = JSON.parse(text(runs[6]));
  expect(saved.data.saved.toLowerCase()).toBe(path.join(GARDEN, 'guide.json').toLowerCase());
  // None of the value comes back with it (12 Dec 2026: its start did, and a bot token saved to keep it out of the chat was in it).
  expect(saved.data.start).toBeUndefined();
  expect(text(runs[6])).not.toContain('Leveling guide');
  expect(JSON.parse(fs.readFileSync(path.join(GARDEN, 'guide.json'), 'utf8'))).toEqual({ title: 'Leveling guide - Example Wiki', tabs: 2 });
  // After the page was read, an address it wrote itself still opens: Bypass permissions.
  const went = dumps.filter((d) => d.tool === 'browser_navigate');
  expect(went.map((d) => d.isError)).toEqual([false, false]);
  await expect(thread(main).getByTestId('chat-page-confirm')).toHaveCount(0);
  fs.rmSync(path.join(GARDEN, 'guide.json'), { force: true });
  await setConfig(yap, main, { agentsMode: 'auto' });
  await main.getByTestId('chat-doc').getByRole('button', { name: 'Close the panel' }).click();
});

test('its session looks at the screen when asked: the pictures to Claude Code, shown in its step and never with the message', async ({ yap, main, shot }) => {
  fs.rmSync(TOOLS, { force: true });
  // "Let Yap's AI see your screen" on, with cloud models too (the plan is one; until then the look is refused and
  // the alert asks once: plan-eyes.spec.js tests that for the same code).
  await setConfig(yap, main, { assistantScreen: true, assistantScreenCloud: true, assistantScreenAsked: true });
  await yap.invoke('e2e_snip', { monitors: MONITORS, windows: [], start: false });
  await script(yap, LOOKS_AT_THE_SCREEN, 'looks-at-the-screen');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'Can you have a look at my screen?');
  const agent = await newAgent(yap, before);
  const done = await ended(yap, agent.id);
  // Its session was offered the look (never acting on a page) and took both monitors, as pictures it reads.
  const [listed, looked] = toolDumps();
  const names = listed.tools.map((t) => t.name);
  expect(names).toContain('look_at_screen');
  expect(names.filter((n) => /click|type|form/.test(n))).toEqual([]);
  expect(looked).toMatchObject({ tool: 'look_at_screen', isError: false });
  expect(JSON.parse(looked.content[0].text)).toMatchObject({ success: true, data: { monitors: 2 } });
  expect(looked.content.filter((b) => b.type === 'image')).toHaveLength(2);
  // Shown at the end of its step's line, never with the person's message too (12 Dec 2026: a computer-use run's
  // screenshots were in a grid above the message as well as in Claude's steps).
  const messages = await messagesOf(yap, done.conversation, 3);
  expect(messages[0].images ?? []).toEqual([]);
  expect(messages[2].text).toBe(LOOKED);
  await expect(thread(main).getByRole('group', { name: 'Screenshots' })).toHaveCount(0);
  await expect(thread(main).getByTestId('agent-step-pictures').first()).toHaveAttribute('data-count', '2');
  // Its work says it in words.
  const log = (await yap.invoke('agent_get', { id: agent.id })).log;
  expect(log.some((e) => e.step === 'Looking at your screen')).toBe(true);
  // The thread, settled: the message (its screenshots), its work's line, the answer — no report line (nothing changed).
  await expect.poll(() => laidOut(main), { timeout: 20_000 }).toEqual(['you', 'work', 'answer']);
  await expect(thread(main).getByTestId('chat-agent-work')).toContainText('Looked at your screen');
  await shot(main, '71-it-looked-at-the-screen');
});

test('its session isn’t held to Chat’s per-turn counts: more than 12 page shots in one turn', async ({ yap, main }) => {
  test.setTimeout(120_000);
  fs.rmSync(TOOLS, { force: true });
  await setConfig(yap, main, { webSearch: true });
  await script(yap, MANY_SHOTS, 'many-shots');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, `Open ${FORT_JOY_URL} and look at it closely.`);
  const agent = await newAgent(yap, before);
  await ended(yap, agent.id, 90_000);
  // Every shot taken, past the 12 Chat's own loop stops at.
  const shots = toolDumps().filter((d) => d.tool === 'browser_screenshot');
  expect(shots).toHaveLength(SHOTS);
  expect(shots.filter((d) => d.isError)).toEqual([]);
  expect(shots.every((d) => d.content.some((b) => b.type === 'image'))).toBe(true);
  await main.getByTestId('chat-doc').getByRole('button', { name: 'Close the panel' }).click();
});

test('its session reads Yap’s own data on request: meetings, notes, tasks and the calendar, never its memory', async ({ yap, main }) => {
  fs.rmSync(TOOLS, { force: true });
  await script(yap, READS_YAP, 'reads-yap');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'Build what is on my task list.');
  const agent = await ended(yap, (await newAgent(yap, before)).id);
  expect(agent.status).toBe('done');
  // What its session was offered: Yap's reads beside its permission prompt — no memory, nothing that acts.
  const [listed, read] = toolDumps();
  const names = listed.tools.map((t) => t.name);
  expect(names).toEqual(expect.arrayContaining(['approve', 'list_meetings', 'search_meetings', 'get_meeting', 'search_notes', 'get_note', 'list_tasks', 'list_folders']));
  // (Only the workspace's own memory, kept apart from what Yap remembers about you: agents/workspace_memory.rs.)
  expect(names.filter((n) => /memory|agent|browser|screen|create|remember/.test(n))).toEqual(['read_memory', 'save_memory']);
  expect(listed.tools.find((t) => t.name === 'read_memory').description).toMatch(/workspace/i);
  // (The web off: Yap's browser isn't offered, only picture files by a path: show_picture, share_files.)
  expect(names.filter((n) => /picture|share/.test(n)).sort()).toEqual(['look_at_picture', 'share_files', 'show_picture']);
  expect(listed.tools.filter((t) => /meeting|note|task|folder|calendar/.test(t.name)).every((t) => t.readOnlyHint === true)).toBe(true);
  // Allowed with no prompt, by Claude Code's names for them; and the call answered.
  const allowed = after(argsSeen()[0], '--allowedTools').split(',');
  expect(allowed).toEqual(expect.arrayContaining(['mcp__yap__list_tasks', 'mcp__yap__get_meeting']));
  expect(allowed).not.toContain('mcp__yap__approve');
  expect(read).toMatchObject({ tool: 'list_tasks', isError: false });
  expect(read.content[0].text.length).toBeGreaterThan(0);
  // Its work says it: a step like any other tool's.
  const log = (await yap.invoke('agent_get', { id: agent.id })).log;
  expect(log.some((e) => e.step === 'Using yap · list tasks')).toBe(true);
});

test('its own Claude marks a chapter and ends with a next-step box: kept with its answer, a button its next message', async ({ yap, main, shot }) => {
  fs.rmSync(TOOLS, { force: true });
  await script(yap, SAYS_BACK, 'says-back-before-cards');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'Hello there.');
  const agent = await newAgent(yap, before);
  const turnDone = (n) => expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).turnList[n]?.status, { timeout: 30_000 }).toBe('done');
  await turnDone(0);
  await expect(thread(main).locator('.cbubble.assistant')).toHaveText(['Got: Hello there.'], { timeout: 30_000 });
  // A new piece of work: the chapter and the box, through its run (as Chat's own model has them).
  await script(yap, CARDS, 'cards');
  await send(main, 'Now add the watering line.');
  await turnDone(1);
  await expect(thread(main).locator('.cbubble.assistant').last()).toHaveText(CARDED, { timeout: 30_000 });
  const [listed, chaptered, boxed] = toolDumps();
  const names = listed.tools.map((t) => t.name);
  expect(names).toEqual(expect.arrayContaining(['suggest_next_step', 'mark_chapter']));
  // (Its questions are Claude Code's own AskUserQuestion: never Yap's ask_user.)
  expect(names).not.toContain('ask_user');
  expect(after(argsSeen().at(-1), '--allowedTools').split(',')).toEqual(expect.arrayContaining(['mcp__yap__suggest_next_step', 'mcp__yap__mark_chapter']));
  expect([chaptered.tool, chaptered.isError, boxed.tool, boxed.isError]).toEqual(['mark_chapter', false, 'suggest_next_step', false]);
  // The divider above the message that started it, the contents, and the box under its answer.
  const divider = thread(main).getByTestId('chat-chapter');
  await expect(divider).toHaveText('Watering line');
  const order = await thread(main).evaluate((el) => {
    const d = el.querySelector('[data-testid="chat-chapter"]');
    const asked = [...el.querySelectorAll('.cbubble.user')].at(-1);
    return d && asked ? !!(d.compareDocumentPosition(asked) & Node.DOCUMENT_POSITION_FOLLOWING) : false;
  });
  expect(order).toBe(true);
  await expect(main.getByTestId('chat-chapters')).toBeVisible();
  // Neither is a step of the work: no "Used yap" line for them (the box and the divider are what they show).
  await expect(thread(main)).not.toContainText('Used yap');
  const log = (await yap.invoke('agent_get', { id: agent.id })).log;
  expect(log.filter((e) => ['Wrapping up', 'Marking a chapter'].includes(e.step)).map((e) => e.step)).toEqual(['Marking a chapter', 'Wrapping up']);
  const box = thread(main).getByTestId('chat-next-step');
  await expect(box).toContainText(BOX.recap);
  await expect(box.getByTestId('chat-next-step-button')).toHaveText(['Yes, add it', 'Not now']);
  await shot(main, '60-chapter-and-next-step-in-a-code-chat');
  // Kept with its answer: the chat read again has them.
  const saved = (await yap.invoke('chat_get', { id: agent.conversation })).messages.filter((m) => m.role === 'assistant' && m.text === CARDED);
  expect(saved).toHaveLength(1);
  expect(saved[0].chapter).toEqual({ title: 'Watering line', summary: 'The watering schedule in notes.md.' });
  expect(saved[0].nextStep).toEqual(BOX);
  // A button: its words, the session's next message; the box goes once something follows.
  await script(yap, SAYS_BACK, 'says-back-after-cards');
  await box.getByRole('button', { name: 'Not now' }).click();
  await turnDone(2);
  await expect(thread(main).locator('.cbubble.assistant').last()).toHaveText('Got: Not now', { timeout: 30_000 });
  await expect(thread(main).getByTestId('chat-next-step')).toHaveCount(0);
  await expect(thread(main).getByTestId('chat-chapter')).toHaveText('Watering line');
});

// The maintainer, 14 Nov 2026, of the bar's "Claude replied" card: "I have Yap open in full screen and I
// see what is said… need to figure out what this is in settings and turn it off".
test('the bar’s “Claude replied” card: none while its chat is in view beside the app in front, none once switched off, else it shows', async ({ yap, main }) => {
  await script(yap, SAYS_BACK, 'says-back-cards');
  const before = (await agents(yap)).length;
  await codeChat(main);
  const cardNow = async () => (await yap.invoke('bar_status')).cards.find((c) => c.id === 'agentDone');
  const turnDone = (id, n) => expect.poll(async () => (await agents(yap)).find((j) => j.id === id).turnList[n]?.status, { timeout: 30_000 }).toBe('done');
  try {
    // Yap full screen on another monitor, showing this chat, another app in front: no card.
    await yap.invoke('e2e_focus', { focused: false, beside: true });
    await send(main, 'First.');
    const agent = await newAgent(yap, before);
    await turnDone(agent.id, 0);
    await main.waitForTimeout(1500);
    expect(await cardNow()).toBeUndefined();

    // Out of sight, the switch off: no card for a reply.
    await setConfig(yap, main, { notifyAgents: false });
    await yap.invoke('e2e_focus', { focused: false });
    await send(main, 'Second.');
    await turnDone(agent.id, 1);
    await main.waitForTimeout(1500);
    expect(await cardNow()).toBeUndefined();

    // Switched on again: the card, in Claude's name, Open bringing up the chat.
    await setConfig(yap, main, { notifyAgents: true });
    await send(main, 'Third.');
    await turnDone(agent.id, 2);
    await expect.poll(cardNow, { timeout: 10_000 }).toMatchObject({ title: 'Claude replied: garden-planner', body: 'Got: Third.', icon: 'agent' });
    const card = await cardNow();
    expect(card.primary.label).toBe('Open');
    await yap.invoke('bar_card_action', { id: 'agentDone', action: card.primary.id });
  } finally {
    await yap.invoke('e2e_focus', { focused: true });
  }
});

test('core/agents.js: a turn in parts at the messages it read, its thinking in order, its pictures, the plan as it stood', () => {
  const ev = (o) => ({ id: 'ab12', status: 'running', turn: 1, ts: 1, ...o });
  const events = [
    ev({ step: 'Thinking' }),
    ev({ thought: 'Plan first.' }),
    ev({ said: 'Looking first.' }),
    ev({ step: 'Planning the steps', call: 'c0', todos: [{ content: 'Look', status: 'in_progress' }] }),
    ev({ step: 'Reading a.png', call: 'c1' }),
    ev({ picture: { id: 'p1', w: 4, h: 3 }, call: 'c1' }),
    ev({ step: 'Read your note', read: 'chat:9:1' }),
    ev({ step: 'Reading b.png', call: 'c2' }),
    ev({ picture: { id: 'p2', w: 4, h: 3 }, call: 'c2' }),
    ev({ read: 'chat:9:7' }),
    ev({ status: 'done', text: 'Done.' }),
  ];
  // Split where each message of the thread's was read; a read of one the thread doesn't have splits nothing.
  const parts = turnParts(events, ['chat:9:1', 'chat:9:3']);
  expect(parts.map((p) => [p.after, p.events.length])).toEqual([[null, 6], ['chat:9:1', 5]]);
  expect(turnParts(events, []).map((p) => p.after)).toEqual([null]);
  expect(turnParts([], ['chat:9:1'])).toEqual([{ after: null, events: [] }]);
  // The plan as it stood in a part; none written there: null.
  expect(todosIn(parts[0].events)).toEqual([{ content: 'Look', status: 'in_progress' }]);
  expect(todosIn(parts[1].events)).toBeNull();
  // Thinking: an item only when asked for, and then it splits the stretches round it.
  expect(workOf(parts[0].events).map((x) => x.kind)).toEqual(['said', 'work']);
  expect(workOf(parts[0].events, '', false, { thinking: true }).map((x) => (x.kind === 'thought' ? `thought: ${x.text}` : x.kind))).toEqual(['thought: Plan first.', 'said', 'work']);
  const split = [ev({ step: 'Reading a.png' }), ev({ thought: 'Then b.' }), ev({ step: 'Reading b.png' })];
  expect(workOf(split).map((x) => x.kind)).toEqual(['work']);
  expect(workOf(split, '', false, { thinking: true }).map((x) => x.kind)).toEqual(['work', 'thought', 'work']);
  // **Its time** (16 Nov 2026): with its words, and alone when Claude Code sent none (Opus 5.5, Sonnet 5.5 in a `-p`
  // run) — two such in a row are one line, their time added; Normal shows none of them.
  const timed = [ev({ thought: 'Plan first.', thoughtMs: 3400 }), ev({ step: 'Reading a.png' }), ev({ thoughtMs: 2100 }), ev({ thoughtMs: 900 }), ev({ said: 'Looked.' }), ev({ thoughtMs: 400 })];
  const timedItems = workOf(timed, '', false, { thinking: true });
  expect(timedItems.map((x) => (x.kind === 'thought' ? [x.text, x.ms] : x.kind))).toEqual([['Plan first.', 3400], 'work', ['', 3000], 'said', ['', 400]]);
  expect(workOf(timed).map((x) => x.kind)).toEqual(['work', 'said']);
  expect(timedItems.filter((x) => x.kind === 'thought').map((x) => thoughtFor(x.ms))).toEqual(['Thought for 3s', 'Thought for 3s', 'Thought for 1s']);
  expect([thoughtFor(null), thoughtFor(75_000)]).toEqual(['Thinking', 'Thought for 1m 15s']);
  // Every picture of the turn, in order, each with its step's words.
  expect(turnPictures(events).map((p) => [p.id, p.caption])).toEqual([
    ['agent/ab12/p1', 'Claude · Read a.png'],
    ['agent/ab12/p2', 'Claude · Read b.png'],
  ]);
  // The thread's messages a direct turn may have read: the person's, up to the next that started a turn.
  const messages = [{ role: 'user', id: 'chat:9:0' }, { role: 'user', id: 'chat:9:1' }, { role: 'assistant', id: 'chat:9:2' }, { role: 'user', id: 'chat:9:3' }, { role: 'user', id: 'chat:9:4' }, { role: 'user', id: 'chat:9:5' }];
  expect(notesAfter(messages, 0, (k) => k === 4)).toEqual(['chat:9:1', 'chat:9:3']);
  expect(notesAfter(messages, 4)).toEqual(['chat:9:5']);
  expect(notesAfter([...messages, { role: 'assistant', kind: 'agentReport', id: 'chat:9:6' }], 5)).toEqual([]);
  // **An ask-first card goes with the part it asked in** (15 Nov 2026): stamped with the message the turn had
  // read last when it came; unstamped, or a part not here, the latest.
  expect(lastRead(events)).toBe('chat:9:7');
  expect(lastRead(events.slice(0, 7))).toBe('chat:9:1');
  expect(lastRead(events.slice(0, 5))).toBeNull();
  expect(lastRead([])).toBeNull();
  expect(cardPart(parts, null)).toBeNull();
  expect(cardPart(parts, 'chat:9:1')).toBe('chat:9:1');
  expect(cardPart(parts, undefined)).toBe('chat:9:1');
  expect(cardPart(parts, 'chat:9:7')).toBe('chat:9:1');
  expect(cardPart(turnParts(events.slice(0, 5), ['chat:9:1']), undefined)).toBeNull();
  expect(cardPart([], undefined)).toBeNull();
});

// 18 Nov 2026: a turn that failed before Claude Code started (signed out, say) has no end in the session, and every
// message after it read "Can't rewind past a message from before this version of Yap".
test('core/agents.js: a turn that never reached Claude Code is no Rewind point; one from before Yap kept turn ends is', () => {
  const t = (n, startedTs, endUuid, messageId) => ({ n, direct: true, status: 'done', startedTs, endUuid, messageId });
  const agent = (turnList) => [{ conversation: 9, status: 'done', turnList }];
  // Turn 2 failed before it started (no end of its own): Rewind to turn 3 branches at turn 1's end.
  const failedEarly = agent([t(1, 5, 'u1', 'chat:9:0'), { ...t(2, 0, null, 'chat:9:2'), status: 'failed' }, t(3, 9, 'u3', 'chat:9:4')]);
  expect(messageTurn(failedEarly, 9, 'chat:9:4').rewind).toBe('');
  // A turn that ran but whose end Yap didn't keep (an older Yap's): still no guess.
  const old = agent([t(1, 5, null, 'chat:9:0'), t(2, 9, 'u2', 'chat:9:2')]);
  expect(messageTurn(old, 9, 'chat:9:2').rewind).toBe("Can't rewind past a message from before this version of Yap");
});

test('core/agents.js: the Code chat’s own session at work is what the message box’s ■ stops', () => {
  // A question card's answers: each question's own words → the one label, the list picked, or the person's own words.
  const qs = [
    { question: 'How often?', options: [{ label: 'Twice a week' }, { label: 'Every day' }], multiSelect: false },
    { question: 'Which sections?', options: [{ label: 'Watering' }, { label: 'Pests' }], multiSelect: true },
  ];
  expect(questionAnswers(qs, {})).toEqual({});
  expect(questionsAnswered(qs, {})).toBe(false);
  expect(questionAnswers(qs, { 0: { labels: ['Every day'] } })).toEqual({ 'How often?': 'Every day' });
  expect(questionsAnswered(qs, { 0: { labels: ['Every day'] } })).toBe(false);
  expect(questionAnswers(qs, { 0: { labels: ['Every day'], other: ' Every other day ' }, 1: { labels: ['Watering', 'Pests'] } })).toEqual({ 'How often?': 'Every other day', 'Which sections?': ['Watering', 'Pests'] });
  // Where several may be picked, their own words join the picks.
  expect(questionAnswers(qs, { 1: { labels: ['Pests'], other: 'Pruning' } })).toEqual({ 'Which sections?': ['Pests', 'Pruning'] });
  expect(questionAnswers(qs, { 1: { other: 'Pruning' } })).toEqual({ 'Which sections?': ['Pruning'] });
  expect(questionsAnswered(qs, { 0: { other: 'Daily' }, 1: { labels: ['Pests'] } })).toBe(true);
  // Never a label the question doesn't have; blank words are no answer.
  expect(questionAnswers(qs, { 0: { labels: ['Hourly'], other: '   ' } })).toEqual({});
  expect(questionsAnswered([], {})).toBe(false);

  // **The chat itself at work** (agents/store.rs `works_directly`): the turn it's on is the person's own message.
  const t = (n, direct, status, startedTs) => ({ n, direct, status, startedTs });
  expect(worksDirectly({ status: 'running', turnList: [t(1, false, 'done', 1), t(2, true, 'running', 9)] })).toBe(true);
  expect(worksDirectly({ status: 'running', turnList: [t(1, true, 'running', 9), t(2, false, 'queued', 0)] })).toBe(true);
  expect(worksDirectly({ status: 'running', turnList: [t(1, true, 'done', 1), t(2, false, 'running', 12)] })).toBe(false);
  expect(worksDirectly({ status: 'done', turnList: [t(1, false, 'done', 1), t(2, true, 'done', 4)] })).toBe(true);
  expect(worksDirectly({ status: 'done' })).toBe(false);
  // The bar's line: agents sent out, and the chat's own Claude — never "an agent".
  expect([workingLine(0, 0), workingLine(1, 0), workingLine(3, 0), workingLine(0, 1), workingLine(0, 2), workingLine(1, 1), workingLine(2, 1)]).toEqual([
    '',
    '1 agent working',
    '3 agents working',
    'Claude is working',
    'Claude is working in 2 chats',
    'Claude and 1 agent working',
    'Claude and 2 agents working',
  ]);
  expect(runningLine(1)).toBe('1 agent working');
  // **The panel's rows**: the chat's own turns are none; the helpers they sent are, newest first; a turn Chat sent
  // its agent stays a row. The header still adds up all the chat used (`own`).
  const helping = [
    { id: 'a1', step: 'Handing part of it to a helper · Check the notes', call: 'toolu_1', turn: 2 },
    { id: 'a1', step: 'Reading notes.md', call: 'toolu_r', under: 'toolu_1', turn: 2 },
    { id: 'a1', helper: 'back', call: 'toolu_1', turn: 2 },
    { id: 'a1', step: 'Handing part of it to a helper · List the folder', call: 'toolu_2', turn: 2 },
    { id: 'a1', step: 'Running ls', command: 'ls', call: 'toolu_c', under: 'toolu_2', turn: 2 },
  ];
  const chat = {
    id: 'a1',
    folder: 'garden-planner',
    status: 'running',
    createdTs: 100,
    mode: 'auto',
    model: 'claude-haiku-5-5',
    turnList: [
      { n: 1, direct: false, title: 'Tidy the notes', status: 'done', startedTs: 100, endedTs: 110, cost: 0.02 },
      { n: 2, direct: true, title: 'Check the notes for me', status: 'running', startedTs: 120, cost: 0.01 },
    ],
  };
  const rows = panelRows([chat], { logs: { a1: helping }, now: 130 });
  expect(rows.map((r) => [r.kind, r.title, r.state, r.status, r.line])).toEqual([
    ['turn', 'Tidy the notes', 'finished', 'done', 'Done'],
    ['helper', 'Check the notes', 'finished', 'done', '1 step'],
    ['helper', 'List the folder', 'running', 'running', 'Running ls'],
  ]);
  expect(rows[2]).toMatchObject({ modeWord: 'Helper', pose: 'working', needs: null, cost: 0, turn: null, n: 2 });
  expect(rows[2].helper.steps.map((st) => st.step)).toEqual(['Running ls']);
  expect(panelGroups(rows).map((g) => [g.id, g.rows.map((r) => r.title)])).toEqual([
    ['running', ['List the folder']],
    ['finished', ['Check the notes', 'Tidy the notes']],
  ]);
  const all = panelRows([chat], { logs: { a1: helping }, now: 130, own: true });
  expect(all.filter((r) => r.kind === 'turn').map((r) => r.n)).toEqual([1, 2]);
  expect(panelTotals(all.filter((r) => r.kind === 'turn')).cost).toBeCloseTo(0.03);
  // A chat's own turn with no helpers: nothing.
  expect(panelRows([{ ...chat, turnList: [chat.turnList[1]] }], { logs: { a1: [] }, now: 130 })).toEqual([]);

  const own = (status, conversation = 4) => ({ id: 'a1', conversation, status, turnList: [{ n: 1, direct: true }] });
  for (const status of ['queued', 'running', 'asking']) expect(workingDirectly([own(status)], 4)?.id).toBe('a1');
  for (const status of ['done', 'failed', 'stopped', 'interrupted']) expect(workingDirectly([own(status)], 4)).toBeNull();
  // Another chat's; an agent Chat sent out (its latest turn isn't the person's own message); no chat open.
  expect(workingDirectly([own('running', 5)], 4)).toBeNull();
  expect(workingDirectly([{ id: 'a2', conversation: 4, status: 'running', turnList: [{ n: 1, direct: true }, { n: 2 }] }], 4)).toBeNull();
  expect(workingDirectly([{ id: 'a3', conversation: 4, status: 'running' }], 4)).toBeNull();
  expect(workingDirectly([own('running')], null)).toBeNull();
  expect(workingDirectly(null, 4)).toBeNull();

  // **A plain reply**: a direct turn that ended well with nothing to report but its words — no line in the thread.
  const reply = { n: 2, direct: true, status: 'done', files: [], denials: [] };
  expect(plainReply(reply)).toBe(true);
  expect(plainReply({ ...reply, files: ['notes.md'] })).toBe(false);
  expect(plainReply({ ...reply, denials: [{ tool: 'Bash' }] })).toBe(false);
  for (const more of [{ plan: true }, { error: 'It stopped.' }, { direct: false }]) expect(plainReply({ ...reply, ...more })).toBe(false);
  // A question at the end of its words ("What do you need?") is part of the reply (one saved as asking, before 14 Nov, too).
  expect(plainReply({ ...reply, asks: true })).toBe(true);
  for (const status of ['running', 'queued', 'asking', 'failed', 'stopped', 'interrupted']) expect(plainReply({ ...reply, status })).toBe(false);
  expect(plainReply(null)).toBe(false);
  // Its own line (title and how it ended): only when it didn't finish (6 Dec 2026: one that did has its answer and
  // "Edited N files", as the Claude app).
  const pill = (turn) => ({ id: 'a1', turn: turn.n, turnList: [{ n: 1, direct: true, status: 'done', files: ['a.md'] }, turn] });
  expect(directLine(pill(reply))).toBe(false);
  expect(directLine(pill({ ...reply, status: 'running' }))).toBe(false);
  expect(directLine(pill({ ...reply, files: ['notes.md'] }))).toBe(false);
  for (const status of ['stopped', 'failed', 'interrupted']) expect(directLine(pill({ ...reply, status }))).toBe(true);
  expect(directLine({ id: 'a1', turn: 1, turnList: [{ n: 1, direct: true, status: 'done', files: ['a.md'] }] })).toBe(false);
  expect(directLine({ id: 'a1', turn: 9, turnList: [] })).toBe(false);
  // Its report's marker: nothing to say when the turn was a plain reply — unless the marker names a file or carries one.
  const told = { id: 'a1', turnList: [{ ...reply, reportMessageId: 'chat:4:3' }, { n: 3, direct: true, status: 'done', files: ['notes.md'], reportMessageId: 'chat:4:6' }] };
  expect(plainReport({ id: 'chat:4:3', text: 'Agent done · garden-planner' }, told)).toBe(true);
  expect(plainReport({ id: 'chat:4:6', text: 'Agent done · garden-planner\nFiles it changed: notes.md' }, told)).toBe(false);
  expect(plainReport({ id: 'chat:4:3', text: 'Agent done\nFiles it changed: a.md (backed up first).' }, told)).toBe(false);
  expect(plainReport({ id: 'chat:4:3', text: 'Agent done', files: [{ path: 'shot.png' }] }, told)).toBe(false);
  // An agent Chat sent out, or one Yap no longer knows: its line stays.
  expect(plainReport({ id: 'chat:4:3', text: 'Agent done' }, { id: 'a2', turnList: [{ ...reply, direct: false, reportMessageId: 'chat:4:3' }] })).toBe(false);
  expect(plainReport({ id: 'chat:4:3', text: 'Agent done' }, null)).toBe(false);
  // What it was writing is let go when the message is whole, it moves on to a step, or it's over —
  // never for what a turn has used, its to-do list or the line it's on.
  expect(sayingOver({ id: 'a1', status: 'running', said: 'Done.' })).toBe(true);
  expect(sayingOver({ id: 'a1', status: 'running', text: 'Done.' })).toBe(true);
  expect(sayingOver({ id: 'a1', status: 'running', step: 'Reading notes.md' })).toBe(true);
  expect(sayingOver({ id: 'a1', status: 'done' })).toBe(true);
  expect(sayingOver({ id: 'a1', status: 'running', usage: { input: 10 } })).toBe(false);
  expect(sayingOver({ id: 'a1', status: 'running', todos: [] })).toBe(false);
  expect(sayingOver({ id: 'a1', status: 'asking', now: 'Waiting for you to allow a step' })).toBe(false);

  // A turn's end is its own last event's: over, and its final words, before the store's record says so.
  const going = [{ status: 'running', step: 'Reading notes.md' }, { status: 'running', said: 'Done.' }];
  expect(turnEnd(going)).toEqual({ over: false, text: '' });
  expect(turnEnd([...going, { status: 'done', text: ' Done. ', cost: 0.01 }])).toEqual({ over: true, text: 'Done.' });
  expect(turnEnd([...going, { status: 'done', text: 'Done.' }, { status: 'done', changed: 'finished' }])).toEqual({ over: true, text: 'Done.' });
  expect(turnEnd([...going, { status: 'stopped' }])).toEqual({ over: true, text: '' });
  // Carried on after it ended: at work again.
  expect(turnEnd([...going, { status: 'stopped' }, { status: 'queued', step: 'Picking up where it left off' }])).toEqual({ over: false, text: '' });
  expect(turnEnd([])).toEqual({ over: false, text: '' });
  expect(turnEnd(null)).toEqual({ over: false, text: '' });

  // Its final words are the answer's alone once the answer is in the thread: an assistant message after
  // the question, before the next message that started a turn (a note while it worked started none).
  const you = { role: 'user' };
  const report = { role: 'assistant', kind: 'agentReport' };
  const answer = { role: 'assistant', text: 'Done.' };
  expect(answeredAfter([you], 0)).toBe(false);
  expect(answeredAfter([you, report], 0)).toBe(false);
  expect(answeredAfter([you, report, answer], 0)).toBe(true);
  expect(answeredAfter([you, you, report, answer], 0)).toBe(true);
  expect(answeredAfter([you, report, { ...answer, streaming: true }], 0)).toBe(false);
  // The next question's answer isn't this one's.
  expect(answeredAfter([you, you, report, answer], 0, (k) => k === 1)).toBe(false);
  expect(answeredAfter([you, report, answer, you, report, answer], 3)).toBe(true);
  expect(answeredAfter(null, 0)).toBe(false);
});

test('while its session works the message box has ■ Stop where Send was; Esc in the empty box stops it too', async ({ yap, main, shot }) => {
  await script(yap, SLOWISH, 'slowish');
  const before = (await agents(yap)).length;
  await codeChat(main);
  const box = main.getByRole('textbox', { name: 'Message' });
  const stop = main.getByTestId('chat-stop-work');
  // Nothing at work: no ■.
  await expect(stop).toHaveCount(0);
  await send(main, 'Read notes.md.');
  const agent = await newAgent(yap, before);
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).status, { timeout: 20_000 }).toBe('running');
  await expect(stop).toBeVisible();
  await expect(stop).toHaveAccessibleName('Stop the work');
  // Something typed: Send, as ever (it would go to the session as a note).
  await box.fill('Keep the headings.');
  await expect(stop).toHaveCount(0);
  await expect(main.getByRole('button', { name: 'Send', exact: true })).toBeVisible();
  await box.fill('');
  await shot(main, '20-stop-where-send-was');
  await stop.click();
  expect((await ended(yap, agent.id)).status).toBe('stopped');
  await expect(stop).toHaveCount(0);

  // Its next message carries it on; Esc in the empty box stops that too.
  await send(main, 'Read it again.');
  await expect.poll(async () => (await agents(yap)).find((j) => j.id === agent.id).status, { timeout: 20_000 }).toBe('running');
  await expect(stop).toBeVisible();
  await box.focus();
  await box.press('Escape');
  expect((await ended(yap, agent.id)).status).toBe('stopped');
  expect((await agents(yap)).length).toBe(before + 1);
});

test('“Work directly in Code chats” off: the message goes to Chat, never to a session by itself', async ({ yap, main }) => {
  await setConfig(yap, main, { agentsDirect: false });
  // (What Chat's own session says, when it's asked.)
  await script(yap, [{ _wait_user: true }, result('Chat answered this one itself.', 0), { _wait_user: true }], 'chat-answers');
  const before = (await agents(yap)).length;
  await codeChat(main);
  await send(main, 'Add a watering schedule to notes.md.');
  // Chat's own session answered (the stand-in's words for it), and no session was started for the workspace.
  await expect(thread(main).locator('.cbubble.assistant')).toHaveText(['Chat answered this one itself.'], { timeout: 30_000 });
  expect((await agents(yap)).length).toBe(before);
  expect(argsSeen()).toHaveLength(0);
});
