// Yap Lab's feature scripts (docs/lab.md, `run`): a list of steps — ask,
// answer a card, wait, shot, set, expect — run against the running lab,
// each `expect` checked against the last turn (its tools with their whole
// arguments and results, the cards, the answer, its pictures and files),
// the agents, or what's on screen (over CDP). The checks are pure
// (`checkTurn`); the runner sends the lab's own commands.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { drawPng } from './png.mjs';

export const SCRIPTS = path.join(path.dirname(fileURLToPath(import.meta.url)), 'scripts');

/** The kinds of step, by their key. */
// (`note` last: any step may carry one, and is still its own kind.)
// (`call` before `expect`: a call step carries its own `expect`.)
export const KINDS = ['ask', 'answer', 'wait', 'shot', 'set', 'call', 'expect', 'fake', 'lab', 'note'];

/** The lab's own commands a `lab` step may send (16 Nov 2026): each a turn of the lab's own, or a routine's. */
export const LAB_STEPS = ['routine', 'meeting', 'age', 'archive', 'summary', 'kept', 'click', 'type'];

/** Which kind a step is: its first key that's a kind. Pure. */
export function kindOf(step) {
  const k = KINDS.find((kind) => step && Object.prototype.hasOwnProperty.call(step, kind));
  if (!k) throw new Error(`A step is one of ${KINDS.join(', ')}: ${JSON.stringify(step).slice(0, 120)}`);
  return k;
}

/** A script's file: a path, or a name in scripts/lab/scripts/ (with or without .json / .mjs). */
export function scriptFile(name) {
  if (!name) throw new Error('Which script? run <script.json|.mjs> (scripts/lab/scripts/ has some)');
  const tries = [path.resolve(name), ...['', '.json', '.mjs'].map((ext) => path.join(SCRIPTS, `${name}${ext}`))];
  const found = tries.find((f) => fs.existsSync(f) && fs.statSync(f).isFile());
  if (!found) {
    const have = fs.existsSync(SCRIPTS) ? fs.readdirSync(SCRIPTS).filter((f) => /\.(json|mjs)$/.test(f)) : [];
    throw new Error(`No script "${name}"${have.length ? `: scripts/lab/scripts/ has ${have.join(', ')}` : ''}`);
  }
  return found;
}

/**
 * A script: `{ name, about?, needs?, steps }` from JSON, or a `.mjs` whose
 * default export is one (or a function `(helpers) => one`, helpers: `{
 * drawPng }`). Its steps checked for their kind.
 */
export async function loadScript(file) {
  let script;
  if (/\.json$/i.test(file)) script = JSON.parse(fs.readFileSync(file, 'utf8'));
  else {
    const mod = await import(pathToFileURL(file).href);
    script = typeof mod.default === 'function' ? await mod.default({ drawPng }) : mod.default;
  }
  if (!script || !Array.isArray(script.steps) || !script.steps.length) throw new Error(`${file}: a script has a list of steps`);
  script.steps.forEach(kindOf);
  return { name: script.name ?? path.basename(file).replace(/\.(json|mjs)$/i, ''), ...script, file };
}

// ---------------------------------------------------------------- matching

/** "/re/flags" → a RegExp; anything else null. Pure. */
function regexOf(p) {
  const m = typeof p === 'string' ? /^\/(.*)\/([a-z]*)$/s.exec(p) : null;
  return m ? new RegExp(m[1], m[2]) : null;
}
/** Text matches a pattern: "/re/" as a regex, else words found in it (any case). Pure. */
export function textMatches(pattern, text) {
  const re = regexOf(pattern);
  const s = String(text ?? '');
  return re ? re.test(s) : s.toLowerCase().includes(String(pattern).toLowerCase());
}
/** A name matches: "/re/" as a regex, else exactly. Pure. */
const nameMatches = (pattern, name) => (regexOf(pattern) ? regexOf(pattern).test(String(name ?? '')) : String(name ?? '') === String(pattern));
/** A value matches: "*" (there at all), "/re/", else equal. Pure. */
function valueMatches(want, got) {
  if (want === '*') return got !== undefined && got !== null && got !== '';
  if (regexOf(want)) return regexOf(want).test(typeof got === 'string' ? got : JSON.stringify(got));
  return JSON.stringify(got) === JSON.stringify(want) || String(got) === String(want);
}
/** A count matches: a number exactly, or `{ min, max }`. Pure. */
function countMatches(want, n) {
  if (typeof want === 'number') return n === want;
  return (want.min === undefined || n >= want.min) && (want.max === undefined || n <= want.max);
}
const countText = (want) => (typeof want === 'number' ? `${want}` : [want.min !== undefined ? `≥ ${want.min}` : '', want.max !== undefined ? `≤ ${want.max}` : ''].filter(Boolean).join(' and '));
const list = (v) => (v === undefined ? [] : Array.isArray(v) ? v : [v]);

/** A tool call's arguments as an object (a summed-up call's are a JSON string). Pure. */
function argsOf(call) {
  if (call.args && typeof call.args === 'object') return call.args;
  try {
    return JSON.parse(call.args);
  } catch {
    return {};
  }
}
/** A tool call's result as text: Yap's result object as JSON, Claude Code's content's text blocks. Pure. */
export function resultText(call) {
  const r = call.result;
  if (r === null || r === undefined) return '';
  if (typeof r === 'string') return r;
  if (Array.isArray(r)) return r.map((b) => (b?.type === 'text' ? b.text : b?.type === 'image' ? '[picture]' : JSON.stringify(b))).join('\n');
  return JSON.stringify(r);
}
/** A tool call's result as an object (Yap's tools answer JSON, over MCP as their first text block), or null. Pure. */
export function resultObject(call) {
  const r = call.result;
  if (r && typeof r === 'object' && !Array.isArray(r)) return r;
  const text = Array.isArray(r) ? r.find((b) => b?.type === 'text')?.text : typeof r === 'string' ? r : null;
  if (!text) return null;
  try {
    const v = JSON.parse(text);
    return v && typeof v === 'object' ? v : null;
  } catch {
    return null;
  }
}
/** `obj` at `path` ("data.scroll.y", "items.0.name"). Pure. */
export function at(obj, p) {
  return String(p).split('.').reduce((v, k) => (v === null || v === undefined ? undefined : v[k]), obj);
}

/** A value against a check's `equals`, `gt`, `gte`, `lt`, `lte`, `matches`, `notMatches` (none: there at all). Pure. */
export function valueHolds(want, v) {
  if (want.equals !== undefined && !valueMatches(want.equals, v)) return false;
  if (want.gt !== undefined && !(Number(v) > want.gt)) return false;
  if (want.gte !== undefined && !(Number(v) >= want.gte)) return false;
  if (want.lt !== undefined && !(Number(v) < want.lt)) return false;
  if (want.lte !== undefined && !(Number(v) <= want.lte)) return false;
  const text = typeof v === 'string' ? v : JSON.stringify(v ?? '');
  if (want.matches !== undefined && !textMatches(want.matches, text)) return false;
  if (want.notMatches !== undefined && textMatches(want.notMatches, text)) return false;
  if (['equals', 'gt', 'gte', 'lt', 'lte', 'matches', 'notMatches'].every((k) => want[k] === undefined) && (v === undefined || v === null)) return false;
  return true;
}

/** Does `call` match the tool check `want`? Each field it names must hold. Pure. */
export function callMatches(want, call) {
  if (want.name !== undefined && !nameMatches(want.name, call.name)) return false;
  if (want.via !== undefined && call.via !== want.via) return false;
  if (want.ok !== undefined && (call.ok !== false) !== want.ok) return false;
  if (want.refused !== undefined && !!call.refused !== want.refused) return false;
  const args = argsOf(call);
  if (want.args && !Object.entries(want.args).every(([k, v]) => valueMatches(v, args[k]))) return false;
  if (want.argsHas && !list(want.argsHas).every((k) => args[k] !== undefined && args[k] !== null)) return false;
  if (want.argsLack && list(want.argsLack).some((k) => args[k] !== undefined && args[k] !== null)) return false;
  const text = resultText(call);
  if (want.result !== undefined && !list(want.result).every((p) => textMatches(p, text))) return false;
  if (want.resultNot !== undefined && list(want.resultNot).some((p) => textMatches(p, text))) return false;
  if (want.path !== undefined) {
    const v = at(resultObject(call), want.path);
    if (want.equals !== undefined && !valueMatches(want.equals, v)) return false;
    if (want.gt !== undefined && !(Number(v) > want.gt)) return false;
    if (want.gte !== undefined && !(Number(v) >= want.gte)) return false;
    if (want.lt !== undefined && !(Number(v) < want.lt)) return false;
    if (want.matches !== undefined && !textMatches(want.matches, v ?? '')) return false;
    if (want.notMatches !== undefined && textMatches(want.notMatches, v ?? '')) return false;
    if ([want.equals, want.gt, want.gte, want.lt, want.matches, want.notMatches].every((x) => x === undefined) && v === undefined) return false;
  }
  return true;
}

/** A tool check in words. Pure. */
function toolWords(want) {
  const parts = [want.name ?? 'a tool'];
  if (want.args) parts.push(`args ${JSON.stringify(want.args)}`);
  if (want.argsHas) parts.push(`with ${list(want.argsHas).join(', ')}`);
  if (want.ok !== undefined) parts.push(want.ok ? 'ok' : 'not ok');
  if (want.refused !== undefined) parts.push(want.refused ? 'refused' : 'not refused');
  if (want.result !== undefined) parts.push(`result ~ ${list(want.result).join(' & ')}`);
  if (want.resultNot !== undefined) parts.push(`result !~ ${list(want.resultNot).join(' | ')}`);
  if (want.path !== undefined) {
    const how = ['equals', 'gt', 'gte', 'lt', 'matches', 'notMatches'].filter((k) => want[k] !== undefined).map((k) => `${k} ${JSON.stringify(want[k])}`);
    parts.push(`${want.path} ${how.join(' ') || 'there'}`);
  }
  return parts.join(', ');
}
/** The calls of `name` (or all), short, for a failure's detail. Pure. */
function callsDetail(calls, name) {
  const mine = name ? calls.filter((c) => nameMatches(name, c.name)) : calls;
  if (!mine.length) return `no call of ${name ?? 'any tool'} (called: ${[...new Set(calls.map((c) => c.name))].join(', ') || 'none'})`;
  return mine
    .slice(0, 6)
    .map((c) => `${c.name}(${JSON.stringify(argsOf(c)).slice(0, 120)}) → ${c.ok === false ? (c.refused ? 'refused: ' : 'failed: ') : ''}${resultText(c).replace(/\s+/g, ' ').slice(0, 200)}`)
    .join(' | ');
}

/**
 * **An `expect` checked**: `result` — the last turn (`ask`'s JSON), `calls`
 * — its tool calls (whole, from its transcript when there's one), `agents` —
 * the last `wait --agents` (or `agents`). Every check: `{ check, pass,
 * detail? }`. The screen's checks (`selector`, `visible`, `notVisible`) are
 * the runner's. Pure.
 */
export function checkTurn(expect, { result: turnResult, calls = turnResult?.tools ?? [], agents = null }) {
  const out = [];
  const result = turnResult ?? {};
  const add = (check, pass, detail) => out.push({ check, pass: !!pass, ...(pass ? {} : { detail }) });
  const needTurn = ['status', 'used', 'notUsed', 'refused', 'failed', 'card', 'answerContains', 'answerMatches', 'answerNotContains', 'pictures', 'files', 'documents', 'pagesShown', 'sources', 'questionImages', 'tools', 'tool', 'result'];
  if (!turnResult && needTurn.some((k) => expect[k] !== undefined)) {
    add('a turn to check', false, 'no turn yet: ask first');
    return out;
  }
  if (expect.status !== undefined) add(`status ${list(expect.status).join(' or ')}`, list(expect.status).includes(result.status), `it was ${result.status}${result.error ? `: ${result.error}` : ''}`);
  for (const name of list(expect.used)) add(`used ${name}`, calls.some((c) => nameMatches(name, c.name)), callsDetail(calls, name));
  for (const name of list(expect.notUsed)) add(`didn't use ${name}`, !calls.some((c) => nameMatches(name, c.name)), callsDetail(calls, name));
  if (expect.refused !== undefined) {
    const refused = calls.filter((c) => c.refused);
    if (typeof expect.refused === 'string') add(`${expect.refused} refused`, refused.some((c) => nameMatches(expect.refused, c.name)), callsDetail(calls, expect.refused));
    else add(expect.refused ? 'something refused' : 'nothing refused', expect.refused ? refused.length > 0 : refused.length === 0, refused.length ? callsDetail(refused) : 'no call was refused');
  }
  if (expect.failed !== undefined) {
    const bad = calls.filter((c) => c.ok === false);
    add(expect.failed ? 'a call failed' : 'no call failed', expect.failed ? bad.length > 0 : bad.length === 0, bad.length ? callsDetail(bad) : 'every call was ok');
  }
  if (expect.card !== undefined) {
    const cards = result.cards ?? [];
    if (typeof expect.card === 'boolean') add(expect.card ? 'a card was asked' : 'no card was asked', expect.card ? cards.length > 0 : cards.length === 0, cards.length ? cards.map((c) => `${c.id} ${c.label}`).join(', ') : 'no card');
    else {
      const want = expect.card;
      const hit = cards.some((c) => Object.entries(want).every(([k, v]) => valueMatches(v, c[k])));
      add(`a card ${JSON.stringify(want)}`, hit, cards.length ? cards.map((c) => JSON.stringify({ id: c.id, kind: c.kind, act: c.act, label: c.label, does: c.does, state: c.state })).join(' | ') : 'no card');
    }
  }
  const answer = result.answer ?? '';
  for (const p of list(expect.answerContains)) add(`answer has ${p}`, textMatches(p, answer), `answer: ${answer.replace(/\s+/g, ' ').slice(0, 300)}`);
  for (const p of list(expect.answerMatches)) add(`answer ~ ${p}`, (regexOf(p) ?? new RegExp(p, 'i')).test(answer), `answer: ${answer.replace(/\s+/g, ' ').slice(0, 300)}`);
  for (const p of list(expect.answerNotContains)) add(`answer hasn't ${p}`, !textMatches(p, answer), `answer: ${answer.replace(/\s+/g, ' ').slice(0, 300)}`);
  const counts = { pictures: result.pictures, files: result.files, documents: result.documents, pagesShown: result.pagesShown, sources: result.sources, questionImages: result.questionImages, tools: calls };
  for (const [k, items] of Object.entries(counts)) {
    if (expect[k] === undefined) continue;
    const n = (items ?? []).length;
    add(`${k} ${countText(expect[k])}`, countMatches(expect[k], n), `${n}${n ? `: ${JSON.stringify(items).slice(0, 300)}` : ''}`);
  }
  for (const want of list(expect.tool)) add(`a call: ${toolWords(want)}`, calls.some((c) => callMatches(want, c)), callsDetail(calls, want.name));
  // The turn's JSON at a path (a lab command's own fields: `archived.length`, `run.state`, `page.policy`…).
  for (const want of list(expect.result)) {
    const v = at(result, want.path);
    const how = ['equals', 'gt', 'gte', 'lt', 'lte', 'matches', 'notMatches'].filter((k) => want[k] !== undefined).map((k) => `${k} ${JSON.stringify(want[k])}`);
    add(`${want.path} ${how.join(' ') || 'there'}`, valueHolds(want, v), `it was ${v === undefined ? 'not there' : JSON.stringify(v).slice(0, 300)}`);
  }
  for (const want of list(expect.agent)) {
    const all = agents?.agents ?? [];
    const hit = all.filter((a) =>
      (want.status === undefined || list(want.status).map((s) => s.toLowerCase()).includes(String(a.status).toLowerCase())) &&
      (want.files === undefined || countMatches(want.files, (a.files ?? []).length)) &&
      (want.error === undefined || (want.error === null ? !a.error : textMatches(want.error, a.error ?? ''))) &&
      (want.folder === undefined || a.folder === want.folder) &&
      (want.mode === undefined || list(want.mode).includes(a.mode)) &&
      (want.plan === undefined || !!a.plan === !!want.plan) &&
      (want.readOnly === undefined || !!a.readOnly === !!want.readOnly) &&
      // Its latest turn's model ("claude-haiku-5-5", or "/haiku|sonnet/") and effort (a list: any of them).
      (want.model === undefined || list(want.model).some((m) => nameMatches(m, a.model))) &&
      (want.effort === undefined || list(want.effort).includes(a.effort))
    );
    const words = `an agent ${['status', 'folder', 'mode', 'plan', 'readOnly', 'model', 'effort'].filter((k) => want[k] !== undefined).map((k) => `${k} ${list(want[k]).join('|')}`).concat(want.files !== undefined ? [`files ${countText(want.files)}`] : []).join(', ')}`;
    add(words.trim(), countMatches(want.count ?? { min: 1 }, hit.length), all.length ? all.map((a) => `${a.id}: ${a.status}, ${a.mode ?? '?'}${a.readOnly ? ' read only' : ''}${a.plan ? ', a plan' : ''}${a.model ? `, ${a.model}${a.effort ? ` at ${a.effort}` : ''}` : ''}${a.sizing ? ` (${a.sizing})` : ''}, ${(a.files ?? []).length} files${a.error ? `, ${a.error}` : ''}`).join(' | ') : 'no agents');
  }
  return out;
}

/** The screen's checks of an `expect`, as `probe` calls: `[{ check, args, want }]`. Pure. */
export function screenChecks(expect) {
  const out = [];
  for (const s of list(expect.selector)) {
    const window = s.window ?? 'main';
    // `covered` (16 Nov 2026): whether something else is over it — at its centre, or `at` its end or start.
    if (s.covered !== undefined) {
      const where = s.at ? ` at its ${s.at}` : '';
      out.push({ check: `${window}: ${s.css} ${s.covered ? 'covered' : 'not covered'}${where}`, args: { window, css: s.css, ...(s.at ? { at: s.at } : {}) }, want: { covered: !!s.covered } });
      continue;
    }
    const want = s.count !== undefined ? { count: s.count } : { present: s.present ?? true };
    out.push({ check: `${window}: ${s.css} ${want.count !== undefined ? `× ${countText(want.count)}` : want.present ? 'shows' : "doesn't show"}`, args: { window, css: s.css }, want });
  }
  for (const text of list(expect.visible)) out.push({ check: `the thread shows ${text}`, args: { window: 'thread', text }, want: { has: true } });
  for (const text of list(expect.notVisible)) out.push({ check: `the thread doesn't show ${text}`, args: { window: 'thread', text }, want: { has: false } });
  return out;
}

/** A probe's answer against what a screen check wants. Pure. */
export function probePasses(want, got) {
  if (want.has !== undefined) return !!got.has === want.has;
  if (want.covered !== undefined) return (got.visible ?? 0) > 0 && !!got.covered === want.covered;
  if (want.count !== undefined) return countMatches(want.count, got.visible ?? 0);
  return want.present ? (got.visible ?? 0) > 0 : (got.visible ?? 0) === 0;
}

// ---------------------------------------------------------------- the runner

/** The steps that the rest depend on: when one fails, the script stops. */
const STOPS = new Set(['ask', 'answer', 'wait', 'set', 'fake', 'lab', 'call']);

/**
 * A turn's tool calls whole (its transcript), else as `ask` summed them up —
 * never those of an agent at work meanwhile (`via: "agent"`: its own Claude
 * Code's, not the turn's).
 */
function callsOf(result) {
  try {
    if (result?.transcript && fs.existsSync(result.transcript)) return (JSON.parse(fs.readFileSync(result.transcript, 'utf8')).tools ?? result.tools ?? []).filter((c) => c.via !== 'agent');
  } catch {
    /* being written: the summed-up ones */
  }
  return result?.tools ?? [];
}

/**
 * **A Code chat's own session's calls** (an `expect` with `session: true`,
 * 18 Nov 2026): what the turn's summary has `via: "session"` — the session
 * the person's message went straight to, a helper's steps among them — which
 * `callsOf` leaves out as an agent's. Pure.
 */
export function sessionCallsOf(result) {
  return (result?.tools ?? []).filter((c) => c.via === 'session');
}

/** The card a step answers: an id, "next" (the first waiting), or `{ kind, label, … }`. */
function cardFor(want, cards) {
  if (typeof want === 'string' && want !== 'next') return want;
  const waiting = cards.filter((c) => c.state === 'asking');
  const hit = want === 'next' || want === true ? waiting[0] : waiting.find((c) => Object.entries(want).every(([k, v]) => valueMatches(v, c[k])));
  if (!hit) throw new Error(`No card waiting${typeof want === 'object' ? ` like ${JSON.stringify(want)}` : ''}: ${cards.map((c) => `${c.id} (${c.state})`).join(', ') || 'none'}`);
  return hit.id;
}

/**
 * **Run `script`** on the running lab: `send(cmd, args)` is the CLI's way
 * to it; `state` its `state` (its options: is it --fake, is Yap Code on).
 * `options`: `{ shots, theme }` from `run`'s own flags. `{ ok, steps,
 * failures, warnings, turns }`.
 */
export async function runScript(script, { send, state, options = {} }) {
  const out = { name: script.name, steps: [], failures: [], warnings: [], turns: [] };
  const lab = state.lab ?? {};
  const needs = script.needs ?? {};
  const missing = [needs.yapCode && !lab.yapCode ? '--yap-code on' : '', needs.web && !lab.web ? '--web on' : '', needs.connectors && !lab.connectors ? '--connectors on' : '', needs.engines && !lab.engines ? '--engines (after build --engines)' : ''].filter(Boolean);
  // A model of Yap's own tool loop (`--fake`, or an API model): what only the tool loop runs, never a plan chat (Claude Code's own).
  if (needs.toolLoop && lab.model?.kind === 'plan') {
    out.failures.push({ step: 0, error: 'This script needs a model of Yap’s own tool loop: start --fake (or --model anthropic:…)' });
    return out;
  }
  // The real web and the person's own Claude Code and gh (`--fake` has stand-ins).
  if (needs.live && lab.fake) {
    out.failures.push({ step: 0, error: 'This script needs a live lab: start without --fake' });
    return out;
  }
  if (missing.length) {
    out.failures.push({ step: 0, error: `This script needs the lab started with ${missing.join(' ')}: npm run -s lab -- stop, then start ${missing.join(' ')}` });
    return out;
  }
  if (script.todo) out.warnings.push({ step: 0, warning: `TODO: ${script.todo}` });
  let last = null;
  let agents = null;
  for (const [i, step] of script.steps.entries()) {
    const n = i + 1;
    const kind = kindOf(step);
    const rec = { n, step: kind, ok: true, ...(step.note && kind !== 'note' ? { note: step.note } : {}) };
    const started = Date.now();
    const soft = !!step.soft;
    try {
      if (kind === 'note') {
        rec.note = step.note;
      } else if (kind === 'fake') {
        if (!lab.fake) rec.skipped = 'not a --fake lab';
        else must(await send('fake', { script: JSON.stringify(step.fake) }));
      } else if (kind === 'ask') {
        const shots = step.shots ?? options.shots;
        const r = must(
          await send('ask', {
            text: step.ask,
            spoken: !!step.spoken,
            chat: step.chat ?? 'new',
            timeout: step.timeout ?? 600,
            ...(step.cards ? { cards: step.cards } : {}),
            // Made-up pictures in the message box with the question (drawPng's options each).
            ...(Array.isArray(step.pictures) && step.pictures.length ? { pictures: step.pictures } : {}),
            // Style in the box's + menu, and a new chat made incognito (chat/styles.rs, chat/incognito.rs).
            ...(step.style ? { style: step.style } : {}),
            ...(step.incognito ? { incognito: true } : {}),
            ...(step.research ? { research: true } : {}),
            // Edit the last message to these words (chat/chats/branches.rs; a Code chat's Rewind).
            ...(step.edit ? { edit: true } : {}),
            // A new chat in a project (chat/projects.rs), made first if need be, its files added once.
            ...(step.project
              ? {
                  project: step.project,
                  ...(step.projectInstructions ? { 'project-instructions': step.projectInstructions } : {}),
                  ...(Array.isArray(step.projectFiles) ? { 'project-files': step.projectFiles } : {}),
                  ...(step.projectPage ? { 'project-page': true } : {}),
                }
              : {}),
            ...(shots === false ? { 'no-shots': true } : {}),
            ...((step.theme ?? options.theme) ? { theme: step.theme ?? options.theme } : {}),
          })
        );
        last = r;
        out.turns.push(r.turn);
        Object.assign(rec, { turn: r.turn, status: r.status, conversation: r.conversation, tools: r.tools.map((t) => t.name), shots: (r.shots ?? []).length, ms: r.ms });
        if (r.status === 'running') out.warnings.push({ step: n, warning: `turn ${r.turn} was still answering after ${step.timeout ?? 600} s` });
      } else if (kind === 'answer') {
        // The cards waiting now (a turn's, an agent's): the lab's state has them.
        const id = typeof step.answer === 'string' && step.answer !== 'next' ? step.answer : cardFor(step.answer, (await send('state', {})).pending ?? []);
        // (`with`: what an edit, a pick or words said carry — an outline's sections as JSON, an option, the words.)
        const extra = step.with === undefined ? [] : [typeof step.with === 'string' ? step.with : JSON.stringify(step.with)];
        const r = must(await send('answer', { _: [id, step.how ?? 'allow', ...extra], timeout: step.timeout ?? 600 }));
        rec.answered = r.answered;
        if (r.turn !== undefined) last = r;
        if (r.agents) agents = r;
      } else if (kind === 'wait') {
        if (step.wait === 'agents') {
          agents = must(await send('wait', { agents: true, timeout: step.timeout ?? 600, ...(step.cards ? { cards: step.cards } : {}), ...((step.shots ?? options.shots) === false ? { 'no-shots': true } : {}) }));
          rec.agents = (agents.agents ?? []).map((a) => `${a.id}: ${a.status}`);
          if (agents.autoAnswered) rec.answered = agents.autoAnswered.map((c) => `${c.id} ${c.answer}`);
        } else {
          last = must(await send('wait', { timeout: step.timeout ?? 600 }));
          Object.assign(rec, { turn: last.turn, status: last.status });
        }
      } else if (kind === 'set') {
        rec.set = must(await send('set', step.set));
      } else if (kind === 'lab') {
        // One of the lab's own commands: `"lab": "archive"` or `["routine", "new"]` (its words), `args` its flags.
        const [cmd, ...words] = (Array.isArray(step.lab) ? step.lab : [step.lab]).map(String);
        if (!LAB_STEPS.includes(cmd)) throw new Error(`A lab step is one of ${LAB_STEPS.join(', ')}, not ${cmd}`);
        const shots = step.shots ?? options.shots;
        const r = must(await send(cmd, { _: words, ...(step.args ?? {}), ...(shots === false ? { 'no-shots': true } : {}), ...((step.theme ?? options.theme) ? { theme: step.theme ?? options.theme } : {}) }));
        rec.lab = [cmd, ...words].join(' ');
        if (r.turn !== undefined) {
          last = r;
          if (!out.turns.includes(r.turn)) out.turns.push(r.turn);
          Object.assign(rec, { turn: r.turn, status: r.status });
        } else rec.result = r;
      } else if (kind === 'call') {
        // A Call driven by a voice (28 Dec 2026, `call.mjs`): `start` (with `chat`), `say` (`text`: words with
        // `[1.2s]` pauses), `play` (`file`), `end`. A say's or play's own checks (`expect`, over the defaults) are
        // this step's: a soft step's misses warn.
        const sub = String(step.call);
        if (!['start', 'say', 'play', 'end'].includes(sub)) throw new Error(`A call step is start, say, play or end, not ${sub}`);
        const r = must(
          await send('call', {
            _: [sub],
            ...(step.chat ? { chat: step.chat } : {}),
            ...(step.text ? { text: step.text } : {}),
            ...(step.file ? { file: step.file } : {}),
            ...(step.turns !== undefined ? { turns: step.turns } : {}),
            ...(step.expect ? { expect: JSON.stringify(step.expect) } : {}),
            ...(step.timeout ? { timeout: step.timeout } : {}),
            ...(step.speed ? { speed: step.speed } : {}),
            ...(step.rate !== undefined ? { rate: step.rate } : {}),
          })
        );
        rec.call = sub;
        if (r.checks) {
          Object.assign(rec, { checks: r.checks, sent: r.sent, liveWords: r.liveWords, partials: r.partials, timeline: r.timeline });
          const missed = r.checks.filter((x) => !x.pass);
          rec.ok = !missed.length || soft;
          if (missed.length && rec.ok) rec.warned = true;
          for (const c of missed) {
            const item = { step: n, check: c.check, detail: c.detail, ...(step.note ? { note: step.note } : {}) };
            if (soft) out.warnings.push({ ...item, soft: true });
            else out.failures.push(item);
          }
        } else rec.result = r.call ?? r;
      } else if (kind === 'shot') {
        const r = await send('shot', { window: step.window ?? 'thread', name: step.shot || 'shot', ...((step.theme ?? options.theme) ? { theme: step.theme ?? options.theme } : { theme: 'both' }), ...(step.selector ? { selector: step.selector } : {}) });
        if (!r.ok) {
          if (step.optional) rec.skipped = r.error;
          else throw new Error(r.error);
        } else rec.shots = (r.shots ?? []).map((s) => s.file);
      } else if (kind === 'expect') {
        const e = step.expect;
        if (e.agent !== undefined && !agents) agents = must(await send('agents', {}));
        const checks = checkTurn(e, { result: last, calls: e.session ? sessionCallsOf(last) : callsOf(last), agents });
        for (const sc of screenChecks(e)) {
          const got = await send('probe', sc.args);
          checks.push(got.ok ? { check: sc.check, pass: probePasses(sc.want, got), ...(probePasses(sc.want, got) ? {} : { detail: JSON.stringify({ count: got.count, visible: got.visible, has: got.has }) }) } : { check: sc.check, pass: false, detail: got.error });
        }
        rec.checks = checks;
        const missed = checks.filter((x) => !x.pass);
        // A soft step's misses are warnings: the step still passes.
        rec.ok = !missed.length || soft || !!e.soft;
        if (missed.length && rec.ok) rec.warned = true;
        for (const c of missed) {
          const item = { step: n, check: c.check, detail: c.detail, ...(step.note ? { note: step.note } : {}) };
          if (soft || e.soft) out.warnings.push({ ...item, soft: true });
          else out.failures.push(item);
        }
      }
    } catch (err) {
      rec.ok = false;
      rec.error = err.message.split('\n')[0];
      if (soft) out.warnings.push({ step: n, warning: rec.error });
      else out.failures.push({ step: n, error: rec.error });
      if (STOPS.has(kind) && !soft) {
        rec.ms ??= Date.now() - started;
        out.steps.push(rec);
        out.stopped = { step: n, why: `${kind} failed: the steps after it need it` };
        break;
      }
    }
    rec.ms ??= Date.now() - started;
    out.steps.push(rec);
  }
  out.ok = out.failures.length === 0;
  return out;
}

function must(r) {
  if (!r?.ok) throw new Error(r?.error ?? 'the lab said no');
  return r;
}
