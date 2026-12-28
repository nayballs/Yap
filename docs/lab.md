# Yap Lab (`npm run lab`)

A developer tool for the Claude Code session that maintains Yap: it starts an
**isolated test Yap**, puts questions to **that Yap's own Chat** (its AI, with all of
Yap's tools), and reads back **exactly what each turn did** — the tools it called with
their arguments and results, the cards it asked, the pages it brought up, the answer.
So Yap's own model can test Yap's tools from the inside on the real web, and the
maintaining session can fix what it finds.

Why: when Chat on a Claude plan tested every browser tool and wrote a report, it found
problems the e2e suite's fakes never would (spoken turns refusing page actions, an
address the model knows refused, paging missing). The lab makes that loop routine.

It's dev tooling only: the shipped app's behaviour doesn't change. A release build has
none of it (`shell/lab.rs` is debug-only, like test mode).

## The loop

```bash
npm run -s lab -- build                      # the test Yap, from this checkout (~1 min incremental)
npm run -s lab -- start                      # Chat on the person's Claude plan, the real web on
npm run -s lab -- ask "Open https://en.wikipedia.org/wiki/Lighthouse beside the chat and read me its first section"
npm run -s lab -- ask "Now scroll to the history section" --chat 3
npm run -s lab -- ask "What's on the page beside the chat?" --spoken --chat 3
npm run -s lab -- sheet                      # every turn's screenshots on one PNG
npm run -s lab -- report browser-tools       # the whole family tested, a Markdown report
npm run -s lab -- run browser-tools          # a feature script: its steps, its checks, a sheet
npm run -s lab -- stop
```

Read the JSON, find what's wrong (a refusal that shouldn't be, a parameter ignored, a
step that never shows), look at the turn's screenshots (every question takes them, in
the light and the dark theme: [Screenshots](#screenshots)), fix it, `build`, `start`
again, ask again. `-s` keeps npm's
own banner off stdout, so stdout is exactly one line of JSON (or run
`node scripts/lab/lab.mjs <command>`). Every command exits 0 when `ok` is true, 1
otherwise. A real question can take minutes and a report much longer: keep
`--timeout` under your shell's own limit (a Claude Code Bash call stops at 10
minutes) and `wait` for the rest — the turn goes on in the test Yap whether or not a
command is waiting on it.

**Cost.** A real run's Chat is the person's own Claude Code on their own Claude plan:
each question uses their plan's usage (a `report` uses a lot). **Ask the maintainer
before any real `ask`, `report` or `run`.** `start`, `check`, `state`, `shot`, `probe`,
`spoken`, `set`, `sheet`, `logs` and `stop` ask the model nothing. `--fake` runs cost nothing at all. An API model
(`--model anthropic:…`) costs money and only works with a key the person set in
`YAP_LAB_ANTHROPIC_KEY` themselves.

**The PC.** You can use the PC while the lab runs: the test Yap's windows sit behind
yours and never take the focus (test mode), nothing is typed into or clicked in your
apps, and Playwright's clicks go to the test Yap's own webviews over CDP, never the
mouse. It may feel a little slower.

## Commands

All of them print one line of JSON: `{"ok": true, …}` or `{"ok": false, "error": "…"}`.

### `build [--engines] [--target <dir>]`

The e2e suite's build (stub debug build: Chat needs no speech-to-text; the frontend
embedded; test mode compiled in) into the lab's own Cargo target dir:
`YAP_LAB_TARGET_DIR`, else `E:\Builds\yap-lab` on a PC with an `E:\Builds` folder (the
maintainer's keeps every build there), else `desktop/src-tauri/target/lab`. A kept
cache: leave it there. Writes `lab-build.json` beside `debug/` (the commit it was built
from). The build's output goes to `test-results/lab/build.log`.

**From a git worktree** (a session's own checkout), `E:\Builds\yap-lab` is refused
(16 Nov 2026): it's the main checkout's kept cache, which a branch's build would
overwrite and whose build a lab started there would run. Set `YAP_LAB_TARGET_DIR` to a
folder of the task's own (`E:\Builds\yap\<task>\lab`) for **every** `lab` and
`test:lab` command (`build`, `start`, `check`, `run` look there); `build`, `start` and
`npm run test:lab` say so and stop otherwise.

**`--engines`** (28 Dec 2026, for [`call`](#call-startsayplayendstate-28-dec-2026)): the
robot tests' build with the real speech engine (`desktop/e2e-real/build.mjs --engines`:
whisper on Vulkan, ONNX on DirectML; needs the Vulkan SDK), into a target dir of its own:
`YAP_LAB_ENGINES_TARGET_DIR`, else `<drive>:\t-lab` at the checkout's drive's root
(whisper.cpp's CMake paths pass Windows' MAX_PATH under a deep folder). `start --engines`
runs it.

```json
{"ok":true,"exe":"E:\\Builds\\yap-lab\\debug\\yap.exe","commit":"29e5e3917919a1a430e3ac9e69395ac8a69ae038","dirty":true,"log":"…\\test-results\\lab\\build.log","ms":58891}
```

### `start [options]`

Starts the test Yap and a small **control process** that keeps it running between
commands (holding the CDP connection; it answers the CLI on `127.0.0.1` with a random
token in `control.json`). Returns once the test Yap is ready.

| Option | |
|---|---|
| `--model <m>` | `claude-plan` (the default: the plan's Claude Sonnet 5.5), `claude-plan:<model id>`, or `haiku` / `sonnet` / `opus` / `fable` (Claude Fable 5.2) — all on the person's Claude plan. `anthropic:<model id>`: the Anthropic API on `YAP_LAB_ANTHROPIC_KEY` (money; refused without it). `ondevice[:<gguf file>]` (16 Nov 2026): Yap's own tool loop on the on-device model, free — its sidecar an OpenAI-compatible server **you** started on this PC, named in `YAP_LAB_LOCAL_LLM=http://127.0.0.1:<port>/v1` (test mode's stand-in path, `YAP_E2E_LOCAL_LLM`, with an empty model file of that name in the lab's data folder): see [A model of Yap's own tool loop](#a-model-of-yaps-own-tool-loop-the-on-device-one). |
| `--effort <e>` | `low`, `medium`, `high`, `xhigh`, `max`: Chat's effort for that model. |
| `--web on\|off` | Web search and the pages beside the chat (default on). |
| `--yap-code on\|off` | Yap Code: agents, Code chats (default off). With it, the scratch workspace `lab-sandbox` is made (a tiny made-up project) and added, unless `--workspace <dir>` names another; `--keep-workspace` keeps the scratch one's changes from last time. |
| `--connectors on\|off` | The connectors feature (default off). The lab never connects or signs in to one. |
| `--build <exe>` | Another build than the lab's own. |
| `--engines` | The build with the real speech engine (`build --engines`), for [`call`](#call-startsayplayendstate-28-dec-2026): your installed Yap's Parakeet V3 and the call's two listening models (Silero VAD, Smart Turn) **copied read-only** from `%APPDATA%\yap\models` into the lab's data folder, as the robot tests do (`desktop/e2e-real/support/engines.js`). No Parakeet: it says so and stops; no listening models (start one call in Yap once): it says so in `enginesNote` and the call hears on loudness. |
| `--stale-ok` | Start even though the build is older than the checkout's last commit (refused otherwise). |
| `--idle <min>` | Quit after this many minutes without a command (default 120). |
| `--size <W>x<H>` | The main window's size in CSS pixels (default `1280x860`, at least `860x600`), set at the end of the test Yap's setup (`shell/lab.rs`, `YAP_LAB_WINDOW`), so shots compare between runs. `start` says what it got: `window: {width, height, dpr}`. |
| `--no-shots` | No screenshots after each question (they're on by default). |
| `--theme light\|dark` | Shots in one theme only (both by default). `ask`, `report` and `run` take both flags too, for themselves. |
| `--fake` | Offline: the e2e suite's fake AI (`fake-gpt-5`, scripted with `fake`) and stand-in web; with `--model claude-plan`, Yap's stand-in for Claude Code (`yap.exe fake-claude`) on `desktop/e2e/support/fake-claude/plan-chat.jsonl` (`--fake-claude-script <file>` for another). `--fake --live-web`: the fake AI on the real web (the lab's own checks). |

For the plan (and for `--yap-code on`), `start` checks Claude Code the way Yap does
(`claude_plan_status`: found, its version, `claude auth status`): not installed, too
old or **not signed in, it says so and stops** — the lab never signs in.

```json
{"ok":true,"pid":30064,"model":{"kind":"plan","provider":"claude-plan","model":"claude-sonnet-5-5"},"dataDir":"…\\test-results\\lab\\runs\\lab\\app\\Data","windows":["onboarding","settings","notepad","quick-note","overlay"],"window":{"width":1280,"height":860,"dpr":1},"yapPid":49136,"claudeCode":{"installed":true,"version":"2.1.296","tooOld":false,"signedIn":true,"plan":"max","authMethod":"claude.ai","error":null,"standIn":false},"lab":"…\\test-results\\lab"}
```

### A model of Yap's own tool loop: the on-device one

A plan chat is the person's own Claude Code: Yap's tool loop never runs there, so what
only the tool loop has — its research's caps, the small context's fitting, among others —
can't be tried on the plan (documents and their outline card can since 16 Nov 2026: over
Yap's run endpoint). `--model ondevice` tries them on a real model for free: the
on-device Qwen, served by llama.cpp's own `llama-server` that **you** start (the lab never
starts or downloads one), with Yap's own sidecar arguments:

```bash
# a copy of the engine Yap downloaded (never run from %APPDATA%\yap), the model read where it is
llama-server.exe --host 127.0.0.1 --port 8791 -m "%APPDATA%\yap\llm\Qwen_Qwen3.5-4B-Q4_K_M.gguf" -ngl 999 -c 16384 --reasoning off --alias Qwen_Qwen3.5-4B-Q4_K_M --no-webui
YAP_LAB_LOCAL_LLM=http://127.0.0.1:8791/v1 npm run -s lab -- start --model ondevice
```

It reads the model file and writes nothing of Yap's. Stop the server when you're done.

### `check`

`start` on the plan, then `stop`: is Claude Code on this PC and signed in, as Yap sees
it? Asks the model nothing.

### `ask "<text>" [--spoken [--away]] [--chat new|same|<id>|code:<workspace>] [--attach <path>[,<path>…]] [--edit] [--style <name>] [--research] [--incognito] [--project <name> [--project-instructions <text>] [--project-page] [--project-files <path>[,<path>…]]] [--timeout 600] [--cards allow|deny] [--no-shots] [--theme light|dark]`

Puts a question to Chat and waits until the turn ends (answered, stopped or failed),
**or a card waits for the person**, or `--timeout` seconds pass.

- Typed: in Chat's own box and Send, as a person would (Playwright over CDP: the
  same `chat_send` and stream the Chat view uses). `--spoken`: through the Voice
  Assistant's path (`e2e_assistant_ask`: its shortcut's steps with the words in place
  of the microphone). The test Yap's window counts as in front, so a spoken answer
  shows in Chat; `--spoken --away` (16 Nov 2026) asks it from another app instead
  (`e2e_focus`, as the e2e suite's `inAnotherApp`): the answer is the Voice
  Assistant's card on the Yap bar, for `shot --window bar` (or `probe --window bar`).
  It stays so until a question is asked without `--away`.
- `--chat new` (default) a new chat; `same` the last turn's conversation (left as it
  is when Chat still shows it: a follow-up in a Code chat too); `<id>` that
  conversation (Chat opens on it); `code:<workspace>` a new Code chat there
  (`--yap-code on`).
- `--attach`: files dropped on Chat first (15 Nov 2026, `chat/attachments.rs`), as a
  person drops them: each read by the test Yap and waiting as a chip in the box, sent
  with the question. Paths on this PC: made-up files of your own, or the scratch
  workspace's. With `--spoken` too (16 Nov 2026): dropped first, then asked out loud
  with Chat in view, which takes them as a typed question does (as do `pictures` in a
  feature script's spoken `ask`).
- `--style <name>` (15 Nov 2026): the chat's style picked from the message box's + menu (Style ›; under the
  box until 16 Nov 2026) first, by its name in the menu (`Concise`, one of the person's own…; `chat/styles.rs`);
  `--incognito`: the new chat's ghost turned on first (`chat/incognito.rs`); `--project
  <name>`: a new chat started from that project's page, the project made first if there's
  none (`--project-instructions` sets its instructions; `--project-files <path>[,<path>…]`
  adds files on this PC, each once by its name, as its page's Add files… does — absolute
  paths; `chat/projects.rs`); `--project-page` (16 Nov 2026) leaves the project's page
  in view instead of pressing its New chat — with `--spoken`, the Voice Assistant's new
  chat starts in it. A feature script's `ask` step takes `style`, `incognito`,
  `project`, `projectInstructions`, `projectFiles` (a list) and `projectPage` too.
- `--research` (16 Nov 2026): Research switched on first from the message box's + menu (under the box until 16 Nov 2026)
  (`chat/research.rs`; refused when it can't be, its tooltip saying why — waited on up to
  5 s: the chip asks Yap whether Chat's model can research before it turns on, and read
  at once it said "can't" though it came on a moment later). Its plan is a
  card (`kind: "outline"`, its `outline` the plan): `answer confirm:<n> allow` clicks
  **Start research**, `edit` changes it, as a document's outline. A plain "research …"
  researches without the switch. A feature script's `ask` step takes `research` too.
- `--while`: typed and sent in the chat shown **while a turn still goes**, as the person
  would mid-answer (14 Nov 2026, the message box's queue), with no turn of the lab's
  own: returns at once; the queued bubble, its ✓✓ and the answers show in the thread
  (`probe`, `shot`, `wait --agents`).
- `--edit`: **Edit** the person's last message to `<text>` instead (15 Nov 2026, the
  Claude app's message actions: chat/chats/branches.rs), in the chat shown — the
  pencil, the words in place, Save and send — a new version from there (‹ 2/2 ›;
  `probe --css '[data-testid="chat-branch-count"]'`). A turn of the lab's own, waited
  on as `ask` is. It starts at the person's message it replaces (`turns.mjs`
  `branchFrom`), so its `answer` is the new one; the JSON says `branch: "edit"`. A
  script's `ask` step takes `edit: true`. (A Code chat has no Edit since 16 Nov 2026,
  as the Claude app's: its Rewind to here puts the words back in the box. `--retry`
  and `--feedback` went with ↻ Retry and 👍 / 👎 the same day.)
- `--cards allow|deny`: answer every card this turn asks at once (otherwise `ask`
  returns `status: "waiting"` and you `answer` it).
- `shots`: the turn's screenshots ([Screenshots](#screenshots)) — after it ends, and
  of each card while it waited — each `{file, window, theme, set, width, height,
  dpr}` (the thread's with `pieces`, `cssHeight`, `scrollHeight`); `shotErrors` says
  what couldn't be taken.
- `questionImages`: the screenshots Chat kept with the question itself, each
  `{source, asText}` — a snip, the window in front a spoken question's words took
  (`"window"`), the model's own `look_at_screen` (`"screen"`, or `"window"` asked out
  loud from another app). Not the lab's shots: Yap's.

```json
{"ok":true,"turn":2,"status":"answered","conversation":2,"question":"Buy me a ticket for the 09:42 here: https://rail.example.com/results?…","spoken":false,
 "answer":"I did not buy it: you said no.","model":{"provider":"custom","id":"fake-gpt-5","onThisPc":true},
 "steps":["Brought up rail.example.com/results?… beside the chat","Read rail.example.com/results?… beside the chat","Didn't click ‘Buy tickets’: you said no"],
 "tools":[{"via":"yap","name":"browser_navigate","args":"{\"url\":\"https://rail.example.com/results?…\"}","result":"Brought up rail.example.com/results?… beside the chat","ok":true},
          {"via":"yap","name":"browser_click","args":"{\"ref\":1}","result":"Didn't click ‘Buy tickets’: you said no · error: The user said no to pressing ‘Buy tickets’, so Yap didn't. … · data: {\"allowed\":false,\"asked\":true}","ok":false,"refused":true}],
 "cards":[{"id":"confirm:1","kind":"page","act":"press","label":"Buy tickets","site":"rail.example.com","does":"buy","state":"refused","answers":["allow","deny"]}],
 "pending":[],"pages":[{"url":"https://rail.example.com/results?…","onScreen":true,"loaded":true}],"pagesShown":["https://rail.example.com/results?…"],
 "pictures":[],"documents":[],"sources":["https://rail.example.com/results?…"],"error":null,"ms":62834,"transcript":"…\\test-results\\lab\\turns\\002.json"}
```

- `status`: `answered`, `stopped`, `failed` (`error` says why), `waiting` (a card:
  `pending` and `hint` say which and how to answer) or `running` (timed out: still
  going; `wait`).
- `steps`: the answer's chips, as Chat shows them. `tools`: every tool call, in order —
  `via: "yap"` from Yap's tool loop (an API or fake model), `via: "claude"` from Claude
  Code's own stream (a plan chat: its own tools such as `WebSearch`, and Yap's MCP
  tools as `server: "yap"` under Yap's names). `ok: false` is what the tool said;
  `refused: true` is the lab's guess that it was one of Yap's rules rather than a
  failure. Pictures are counted, never inlined. `agentTools`: the names of the
  calls an agent at work made meanwhile, in its own Claude Code (a note sent to
  a working agent: its Read and Edit are the agent's, never this turn's — the
  record says which process is an agent's run, and a script's checks leave
  them out; the transcript has them whole as `via: "agent"`).
- **A Code chat that works directly** (14 Nov 2026; before, `ask` came back at
  once with no answer: the message goes straight to the chat's own Claude Code
  session, whose work isn't Chat's stream). `chat_send`'s reply names the
  session (`direct: {id, turn}`), and the turn is the session's: `ask` waits
  until its answer is in the chat (`yap-agent-report` for it; its turn over and
  no answer 20 s on, over anyway), or a card waits. Then `steps` are the
  session's own lines ("Opening … beside the chat", "Clicking on the page beside
  the chat"), `tools` its calls (`via: "session"`: Claude Code's own tools, and
  Yap's as `server: "yap"`, each with its result — told apart from another
  agent's by its Claude Code session id), `model` its model, `cards` and
  `pagesShown` what it showed beside the chat (`yap-agent-shown`: an
  ask-first card is `confirm:<n>`, answered with `answer` as a Chat turn's),
  and `session` says which: `{id, turn, folder, mode, effort, status, cost}`.
  `--chat same` asks its next turn, so a conversation with it is one `ask`
  after another.
- Long fields are cut with their full length said (`… [+1234 chars, 1634 in all]`);
  the **transcript** file has everything: the result, every tool call whole, the
  conversation as Chat saved it, the pages, and the turn's part of the record.

### `wait [--timeout 600] [--agents [--cards allow|deny]]`

Waits on the current turn again (after `running`), and returns `ask`'s JSON.
`--agents`: waits until no Yap Code agent is queued or running (one asking counts as
stopped), **then for their reports** (each ended agent's latest turn reported in its
chat and answered, up to 45 s more: the chat's own model words a report, a few seconds
on a real plan; `reportsIn` says whether they are), and returns the agents, the cards
they wait on and the reports they put in their chats. With `--cards`, it answers each card the agents ask on the way (a
permission prompt, a plan's Go ahead) — shots of it first, into the last turn's folder
— and goes on waiting; `autoAnswered` lists them. `agents` returns the same view at
once, without waiting.

### `answer <card-id> allow|deny|always [--timeout 600] [--no-wait]`

Answers a card as the person would, then waits on as `wait` does. Card ids:
`confirm:<n>` (Chat's "Yap wants to…" cards: a page action, an agent starting, a
connector's tool; `always` is a connector's Always allow), `approve:<n>` (an agent's
permission prompt), `plan:<agent id>` (an agent's plan: `allow` is Go ahead, `deny`
stops it). A card unanswered for 2 minutes is a no (Yap's own rule), so answer
promptly.

**A question of Chat's own model** (`ask_user`, 15 Nov 2026: `confirm:<n>` with
`kind: "question"`, its `questions` and their options listed in `cards`, and once
answered `picked` and `said`): `answer confirm:<n> pick "Plain text"` picks an option
(several questions: `"Plain text|Short"`, in order; several picks on one: `"Route,Budget"`;
words that aren't an option are the person's own), `allow` each question's first
option, `deny` Let Yap decide. A single question with one answer is clicked on its card
in the thread, as the person would; the rest go through `chat_question_answer`. It
waits 10 minutes. Out loud: `answer confirm:<n> said "the second one"` (the Voice
Assistant's next question in that chat: whatever is said next there is its answer),
or the same as `ask "the second one" --spoken --chat same` while the card waits.

**A new document's outline** (`chat/cards/outline.rs`, 15 Nov 2026: `confirm:<n>` with
`kind: "outline"`, its `outline` `{title, sections}` in `cards`, and once answered `changed`,
`note`, `said`): `answer confirm:<n> allow` is Go (clicked on the card when it's there),
`answer confirm:<n> edit '{"sections":["Skills","Gear","Costs"],"note":"Keep it short"}'`
Edit's Go (each section a heading, or `{key, intent}`), and `said "drop the second part"`
(or `ask "…" --spoken --chat same`) answers it out loud. The lab seeds the e2e suite's
config, which has "Show the outline before writing" off: `set '{"config":{"chatOutlineReview":true}}'`
first. Any model shows it: a plan chat's `create_document` comes over Yap's run endpoint
(16 Nov 2026, `claude_live/documents.rs`; before, a plan chat made no documents), the tool
loop's on `--model ondevice` (free: [below](#a-model-of-yaps-own-tool-loop-the-on-device-one)),
`--fake` or `--model anthropic:…` (money). The `outline-card` script. Typing into the
document yourself: `type --window panel --css '.docedit p' --text "…"` (the person's words,
which the next edit must keep).

**Comments on an agent's plan** (`claude_live/approve.rs`, 15 Nov 2026): `answer approve:<n>
revise "seedlings every morning::Every other morning is enough|::Water the herbs too"` sends
the plan card back with comments (`<words of the plan>::<comment>`, `|` between them, no words
before `::` for one on the whole plan; or JSON `[{quote, text}]`): Claude Code stays in Plan
mode and answers with a new plan, its card `approve:<n+1>`. `set '{"config":{"agentsDirect":true,"agentsMode":"plan"}}'`
before a new Code chat for its chip to start at Plan.

```json
{"ok":true,"answered":{"id":"approve:1","how":"allow","wasWaiting":true},"agents":[{"id":"1a1bad23b2f261d619b","folder":"lab-sandbox","status":"done","conversation":1,"mode":"auto","plan":false,"text":"Done. I changed Draft to Final in notes.md and the tests pass.","files":["notes.md"],"commands":["npm test"],"denials":[],"error":null,"cost":0.041}],"pending":[],"reports":[{"conversation":1,"report":"The agent in lab-sandbox: it's done.\n…","answer":"OK"}]}
```

### `cancel`

Chat's ■ for the current turn (the Voice Assistant's stop for a spoken one).

### `shot [--window thread|main|bar|panel|page] [--theme light|dark|both] [--name <n>] [--selector <css>]`

A PNG over CDP. `thread`: the current turn of Chat's thread, whole (scrolled and
stitched); `main`: the main window; `bar`: the Yap bar; `panel`: the panel beside the
chat; `page`: the live page beside the chat itself (its own WebView2 — in `main` and
`panel` its area is blank). `--selector`: one element of that window instead (the first
match, scrolled into view), e.g. `--window main --selector
'[data-testid="chat-agent-todo-card"]'`. Without `--theme` it's as it is now, saved as
`shots/<time>-<window>.png`; with it, in that theme or both. `--name`: into the current
turn's folder as `<name>-01-panel-light.png`…, listed with the turn's shots (the sheet
shows it under "Shot “<name>”").

```json
{"ok":true,"shot":"…\\shots\\003\\agent-done-01-panel-light.png","window":"panel","shots":[{"file":"…\\shots\\003\\agent-done-01-panel-light.png","window":"panel","theme":"light","set":"named:agent-done","width":460,"height":808,"dpr":1},{"file":"…\\shots\\003\\agent-done-02-panel-dark.png","window":"panel","theme":"dark","set":"named:agent-done","width":460,"height":808,"dpr":1}]}
```

### `probe --window main|thread|panel|page|bar [--css <selector>] [--text <words>] [--at end|start]`

What's on screen, over CDP: how many elements match `--css` in that window and how
many of them show; whether `--text` is in its visible words (`thread`: Chat's thread;
`panel`: the panel beside the chat); and the window's theme. A script's `expect`
uses it. With `--css` (16 Nov 2026), whether something else is over the first match
that shows, at its centre (`covered`), and what (`over`: a toast's words, or the
element on top) — a toast over the message box's Send, say. (Toasts never cover the
message box since 16 Nov 2026, `ui/toastClear.js`, so `ask` clicks Send as the person
does, closing nothing first.) `--at end` / `--at start` (16 Nov 2026): that check at
the end of its last line (or the start of its first), 2 px in — a file link's ⋯ over
its end, say. `--css` is the page's own CSS here (no Playwright `>>`): pick one link
by its file, `.cbody .md-filelink[data-rel="TODO.md"]`.

```json
{"ok":true,"window":"thread","found":true,"theme":"light","words":"THE END","has":true}
{"ok":true,"window":"main","css":"button[aria-label=\"Send\"]","found":true,"theme":"light","count":1,"visible":1,"covered":false}
```

### `click --window main|thread|panel|bar --css <selector> [--right|--hover] [--at end|start]`

Clicks one of the test Yap's own buttons, as the person would (14 Nov 2026, for the
message box's queue: a queued message's **Send now** — `[data-testid="chat-queued-send-now"]`
— and **Cancel and edit** — `[data-testid="chat-queued-cancel"]`): the first match that
shows, in Yap's own windows only, never a page beside the chat. `--right` right-clicks
(16 Nov 2026: a file link's menu, `.md-filelink`). `--hover` puts the pointer on it and
clicks nothing (16 Nov 2026: a file link's ⋯ comes up, `[data-testid="md-filelink-more"]`
to click next; `shot` takes it). Playwright's own `:has-text("…")` picks a menu's item:
`--css '[role="menuitem"]:has-text("Open in VS Code")'`. `--window bar` (16 Nov 2026): the Yap
bar's own buttons, the reading card's ⏸ (`[aria-label="Pause"]`) or ⏭. `--at end` / `--at start`
(16 Nov 2026): clicked (or hovered) at the end of its last line, or the start of its first, 2 px
in, not its middle — a short file link's very end, where its ⋯ once was.

```json
{"ok":true,"window":"thread","css":"[data-testid=\"chat-queued-send-now\"]","clicked":true}
```

### `spoken [--clear]`

What the test Yap's voice was given (16 Nov 2026, for maths said in words:
`voice/tts/maths.rs`). Test mode plays nothing, so this is the words each spoken reply,
Voice Assistant answer or read-aloud was handed (`tts_e2e_spoken`: its sentences, the
engine, the message id), and the reading card as it is now (`read_aloud_state`: the
sentence as shown, the word lit, how it was timed). `--clear` forgets them after
reading, so the next `spoken` shows only what's new. An answer's ▶ is `click --window
thread --css '[aria-label="Read aloud"]'`, the card's ⏸ `click --window bar --css
'[aria-label="Pause"]'` (`set '{"config":{"ttsRate":0.5}}'` first gives time to catch a
sentence), and the reading card is `shot --window bar`. Asks the model nothing.

```json
{"ok":true,"spoken":[{"messageId":"chat:1:2","engine":"windows","streamed":false,"sentences":["The area of a circle is A equals pi r squared, where r is the radius."]}],"reading":{"phase":"paused","index":0,"count":3,"shown":"The area of a circle is $A = \\pi r^2$, where $r$ is the radius.","word":7,"lit":"pi","timing":"estimate","messageId":"chat:1:2"}}
```

### `copied [--clear]`

What the test Yap copied (16 Nov 2026, the rows under Chat's messages: Copy, `click
--window thread --css '[data-testid="chat-answer-copy"]'`). From `start` on, its page's
clipboard writes are held in the page, never put on this PC's clipboard — the person's
own, in use meanwhile. `--clear` forgets them after reading. Asks the model nothing.

```json
{"ok":true,"copied":["Pack layers, a waterproof and a flask."]}
```

### `teach [next|exit]`

Computer use's guided tour (20 Nov 2026, `computer/teach.rs`, with `set --computer on`): the
tooltip a `teach_step` or `teach_batch` shows (a test Yap never puts it on the real screen),
and Next or Exit pressed on it as the person would. The turn waits on the tooltip, so ask
with a short `--timeout`, then `teach next` for each step and `wait` for the answer. Asks
the model nothing.

```json
{"ok":true,"tip":{"explanation":"This is the note box.","nextPreview":"Next: I'll select its text.","step":1,"of":1,"anchor":[620,160],"display":{"x":0,"y":0,"w":1920,"h":1080}},"pressed":true,"placed":null,"tour":{"conversation":3,"mainHidden":true,"exited":false}}
```

### `type --window main|thread|panel [--css <selector>] [--text <words>] [--press <keys>]`

Types into the test Yap's own window as the person would (16 Nov 2026, for the sheet
view's cells): `--css` clicked first (the first match that shows), then `--text` typed
as real key presses, then each of `--press` (`Enter`, `Tab`, `Escape`, `Control+z`…,
comma-separated). Yap's own windows only, never a page beside the chat.

```json
{"ok":true,"window":"panel","css":"[data-cell=\"B4\"]","typed":2,"pressed":["Enter"]}
```

### `side "<question>" [--keep] [--close] [--timeout 180]`

A side question (Ctrl+;, 15 Nov 2026, `chat/side.rs`) about the chat shown, asked as the
person asks one: the key, the words in the box over the thread, Enter. The answer is read
back from the box. Nothing of it is in the chat unless `--keep` presses Keep it, waiting
first while the chat's own answer, or its Claude's work, is still going
(`keptAfterWaiting`). `--close` presses Esc after. `shot` takes the box with the thread.
Ask one while a Code chat's Claude works with `ask … --no-wait`, then `side`.

```json
{"ok":true,"question":"Which file holds the schedule?","answer":"notes.md, going by the chat so far.","error":null,"seconds":6.2,"conversation":3,"keptAfterWaiting":true,"kept":true}
```

### `pick "<words on the page>"` or `pick --css <selector>`

Selects an element on the page beside the chat as a person does (14 Nov 2026; the
page tab's arrow, "Select an element or annotate"): the page's tools open with Select
on, the smallest element showing those words (or matching the selector) is scrolled
into view and clicked through DevTools' own inspect overlay (real input:
`e2e_page_click`), and its chip is awaited in the message box. The next `ask` (typed:
`--chat same`) sends it with the words, as `chat_send`'s `elements` — its picture too.

```json
{"ok":true,"picked":"<h1 class=\"title\">","page":"http://localhost:5180/","chips":1}
```

### `set '<json>'` or `set [--web on|off] [--yap-code on|off] [--connectors on|off] [--clock <time>] [--folder-pick <dir>]`

Changes the running test Yap as another surface would (`save_config`, Settings told,
checked after): `web`, `yapCode` (with it: Claude Code checked, the scratch workspace
made and added), `connectors`, `bypass` (new chats' Mode Bypass permissions, the test Yap's own one-time OK given; off: Auto), `config: {…}` (other settings; never a key, a sign-in
or Chat's model — `start` sets those), and `files: [{path, text} | {path, png: {width,
height, shape, color, background}}]` seeded into **the lab's scratch workspace only**
(`shape`: circle, square, triangle, stripes; drawn by the lab, nothing from outside).
`--clock <time>` (16 Nov 2026): a time of the lab's own for Chat's start screen greeting
only — `23:40` (today), `2026-11-18T23:40`, or `now` for the real time again — so its
late-night line can be shot (`window.__yapTestClock`, ChatThread.svelte).
`--folder-pick <dir>` (17 Nov 2026): the folder a Code chat's next **Add folder** (its
+ menu, `agents/menu.rs`) takes in place of Windows' picker, which test mode never
opens (`e2e_workspace`); Yap's own folder rules still check it.

```json
{"ok":true,"config":{"webSearch":true},"files":["pictures/sun.png","notes.md"]}
```

`--computer on|off` (19 Nov 2026): **computer use on a stand-in desktop** (`computer/sim.rs`). Two
displays of test windows the test Yap draws itself:
- Notepad, Calculator, a browser and an Explorer desktop and taskbar on the first display, with a mail
  window and one of Yap's own over them;
- Paint on the second display.

Its Start menu is a stand-in list of test apps (`YAP_E2E_APPS`, written then), with a password manager
among them. Computer use's switch and the two screen switches go on. The real screen, mouse and
keyboard are never touched (test mode), so the Claude inside Yap can be asked to use apps and the
tools compared one for one with the desktop app's (the private plan's parity pass).

`--computer real` (20 Nov 2026, a lab started with `start --real-screen on`): **computer use on the
person's real screen, mouse and keyboard**, for a real-world pass. The test Yap runs in robot mode
with `YAP_LAB_REAL_SCREEN=1` (`shell/realtest.rs` `lab_screen`):
- computer use's own grants and cards are the only gate (robot mode's "only the test's own windows"
  doesn't apply to it);
- its Start menu is this PC's own (`apps/index.rs` reads it under `lab_screen`, as a person's Yap
  does), and an app it opens is really started. Every app on it can be asked for: answer each
  access card as the person would, and deny the ones a test must not touch.

Debug builds only, opt-in per run. **It takes the keyboard and mouse**, so start it only on an idle
PC and say so. Put the robot tests' input watcher over the daemon (`yaprobot watch <daemon pid> -
<note>`), so the person's first key, click or mouse move ends the run. In robot mode the test Yap's
own hook hears only the robot's keys, so Esc is pretended with `e2e_computer_touch`.

Two more (16 Nov 2026), for a Code chat summary's Changes (`summary` below):

- `--gh on|off`: **the lab's read-only `gh`** (`agents/prs/lab.rs`, only in a live lab:
  never the e2e suite, never `--fake`). Test mode never runs the person's GitHub CLI, so
  a test Yap's summary says "Install GitHub's gh". With it on, Yap's calls go through
  `yap.exe lab-gh <gh.exe> …`, which runs the person's own `gh` (their own sign-in, as
  the app does) **only** for `gh pr list` and `gh pr view`, **only** with their reading
  flags (`--head`, `--state`, `--limit`, `--json`; one pull request for `view`), and
  **only** on Yap's own public repository (`--repo nayballs/Yap` added; another `--repo`
  refused). Anything else — `--web` (the person's browser), `--jq`, `--template`, another
  command — is refused before `gh` starts. Off: test mode's "no gh" again.
- `--git <branch>`: the scratch workspace made a git repository on that branch, its one
  remote `https://github.com/nayballs/Yap.git` — no commit, nothing fetched or pushed (Yap
  reads the branch from HEAD). Only the lab's own scratch workspace.

```json
{"ok":true,"gh":{"on":true,"exe":"C:\\Program Files\\GitHub CLI\\gh.exe"},"git":{"branch":"claude/elastic-heyrovsky-69fd45","remote":"https://github.com/nayballs/Yap.git"}}
```

### The lab's own turns (16 Nov 2026)

Some features aren't a question to Chat: a routine that runs by itself, auto-archive, a
Code chat's summary, a kept page saved. Each of these commands is **a turn of the lab's
own**: numbered with the questions, with a transcript (`turns/NNN.json`), shots in both
themes (`shots/NNN/`), a section on the sheet ("the lab's own", "a routine"), and a
script's `expect` on it — `status` (`answered`, or `failed` with its `error`), and its
own fields with `result` ([Feature scripts](#feature-scripts)). `--chat same` after one
is still the last question's chat. `--no-shots` and `--theme` as for `ask`.

#### `routine new|now|wait|list|on|off|delete`

Routines (`chat/routines.rs`): Skills that run by themselves, on the test Yap's own clock.

- `routine new --skill <command> [--instructions "<what it does>" --name <n> --runs-on
  meeting|meetings|both] [--in <minutes> | --at HH:MM | --after-meeting [--with-note]
  [--folder <f>] [--outside]] [--words "<…>"] [--away]`: the Skill (made first as one of
  the person's own with `--instructions`, as Settings → Skills makes one), then the
  routine saved as Settings' form saves it — every day at a time (`--in 2`, the default:
  the next whole minute at least two away; the scheduler looks every 30 s), or after
  each meeting (`--with-note`: the answer goes with the meeting's note, a new Ask thread
  there). Its next run is a turn that's running now: `wait` (or `routine wait`) until
  Settings' runs list says it's over (`done` → `answered`; `failed` or `skipped` →
  `failed`, its `why` the error). Then the turn's `answer`, `model` and `tools` are the
  run's, and `run` says what ran: `{id, routine, command, cause, state, why, chat, note,
  thread, about, queued, started, ended, sameChat}`. `--away`: the person in another app
  while it runs (test mode's focus), so its one quiet card goes on the Yap bar — shot
  first ("The Yap bar as the run ended") — then they're back in Yap.
- `routine now [<id>]`: Settings' Run now (no id: the routine `routine new` made last),
  waited on the same way (`--no-wait`). A routine's turn still waiting for its time (no run
  yet: `routine new --at 23:50`) gives way to it, set aside as `stopped` — so a routine made
  for later can be run now (16 Nov 2026: refused until its time before). Any other turn still
  going is waited on first.
- `routine list`: Settings' list (`routines_list`); `on|off|delete <id>`.

```json
{"ok":true,"turn":2,"status":"answered","conversation":1,"question":"/latest-points","answer":"From **Budget check-in** (Mon 16 Nov):

- **Revised budget, due Friday afternoon:** …","model":{"provider":"claude-plan","id":"claude-opus-5-5"},"run":{"id":1794793391540,"routine":"r1794793232630","command":"latest-points","cause":"schedule","state":"done","why":null,"chat":1,"note":null,"thread":null,"about":null,"queued":"2026-11-16T01:43:11.000Z","started":"2026-11-16T01:43:11.000Z","ended":"2026-11-16T01:43:17.000Z","slot":"2026-11-16T01:43:00.000Z"},"shots":[…]}
```

#### `meeting "<title>" [--folder <f>] [--lines "them: …|you: …"]`

A made-up meeting recorded and ended in the test Yap, as the routines spec does it: a
note, the recorder started, test mode's lines fed in (fictional ones by default: a
budget to send by Friday), ended. An "after a meeting" routine then runs on it once its
summary is written, or couldn't be. Not a turn: `{note, title, lines}`.

#### `age <days> [--chat <id>|same|all]` and `archive [--days 7|30|90] [--undo]`

Auto-archive (`chat/auto_archive.rs`) without waiting days. `age`: chats made that many
days older (`e2e_chat_age`, test mode only: when they started, were last used and each
message's time moved back) — `--chat same` the last turn's, `all` (the default) every
chat but a meeting's Ask thread or an incognito one. Not a turn: `{aged, days}`.

`archive`: auto-archive's run now, as the daily one runs (`e2e_chat_auto_archive`), with
Chat's list on screen; `--days` sets "Archive chats you haven't used in" first (which, as
in Settings, runs it at once). A turn of the lab's own: `archived` (the chats it moved
this time), `notice` (the quiet toast in Yap's window, or `null`), `list` and
`archivedList` after; `--undo` presses the notice's Undo (`undone`). Shots: the main
window.

```json
{"ok":true,"turn":5,"kind":"lab","status":"answered","question":"Auto-archive (30 days), then Undo","days":30,"archived":[1],"lastRun":[],"notice":"Chat Archived a chat you hadn't used in 30 days It's in Archived, at the foot of Chat's list. A new message brings one back. Undo","list":[{"id":2,"title":"Name one colour of the rainbow"},{"id":1,"title":"In one sentence: what is a haiku"}],"archivedList":[],"undone":true}
```

#### `summary [--chat <id>|same]`

A Code chat's summary beside it (the title bar's Summary), opened afresh: its branch, its
Changes — `prs` (`code_chat_pull_requests`, asked afresh: `{status, branch, list}`,
`status` `ok`, `no-gh`, `no-remote`, `signed-out`…), the `rows` it draws (`{text, state,
checks, archive}`) or its one quiet `note`. Shots: the panel. With `set --gh on` and the
scratch workspace on a branch of Yap's repository (`set --git`), the rows are that
branch's real pull requests.

#### `kept save [--name <file>]` and `kept open`

A kept page beside the chat (`chat/made/pages.rs`, a page Chat's model keeps with
`save_page`), outside Yap, through its ⋯ as the person does it:

- **save**: Save as…, with **Windows' dialog answered by the lab**: the dialog plugin's
  IPC (`plugin:dialog|save`, a fetch to `ipc.localhost` in Yap's main window — Tauri's
  `invoke` itself can't be replaced) is answered with a file in the lab's own `saved/`
  folder, and what the dialog was asked is kept (`dialog: {defaultPath, filters}`). No
  dialog opens. Then the toast (`toast`) and the file read back (`file`, `page: {bytes,
  title, policy, scripts, integrity, sendPrompt}`: `policy` is the sandbox's
  Content-Security-Policy `<meta>`).
- **open**: Open in browser. Test mode keeps the copy's `file:` address instead of
  opening the person's browser (`e2e_opened_urls`); the lab reads the copy back and opens
  it in **its own headless browser** (the sheet's), light and dark — `outside: {errors,
  refused, shots}`: its console errors, what its policy refused, and its shots (the sheet's
  "Outside Yap" set, window `browser`).

### `call start|say|play|end|state` (28 Dec 2026)

**A Call in Chat driven by a voice** instead of a mic, to catch what only shows on a real
call: cut off in a pause, live words that stand still, jump, wipe or retype, a word lost, the
view moving off the call. A test run's call hears silence (its made-up mic is a tone) and its
turns are staged as words; here a voice is played into the call's thread through
`e2e_call_play` (`chat/call/replay.rs`), at the pace it was spoken, so the echo canceller,
Silero, Smart Turn, the turn detector, the live words and the speech engine all run as on a
real call. Start the lab with **`--engines`** (the stub build's "speech engine" answers
placeholder text and its ear works on loudness: only the turns mean anything there).
`--fake` is free (the fake AI answers); a Code chat's call is Claude's Haiku on the plan:
ask first.

```bash
npm run -s lab -- build --engines
npm run -s lab -- start --engines --fake
npm run -s lab -- call start                       # a new chat (--chat same|<id>|code:<workspace>)
npm run -s lab -- call say "Can you get a task in the thread to do a long [1.4s] piece of work"
npm run -s lab -- call say "…" --expect '{"lastWordShown":true,"rewrites":0}'
npm run -s lab -- call play C:\path\to\voice.wav --turns 2   # your own voice file (never kept by the lab)
npm run -s lab -- call end
npm run -s lab -- run call-turns
```

- **`say "<words>"`**: Windows' own voice (System.Speech, straight to a 16 kHz WAV, never
  through the speakers; kept in the lab's `voices/` by its words, so a script's voice is
  the same each run) with a pause wherever the words have `[1.2s]` (or `[1.2]`,
  `[600ms]`): each part trimmed to its sound, the pauses a mic's quiet room noise (never
  digital silence: `--noise`, 16-bit units, default 40), half a second either side.
  `--rate` -10 to 10 (the voice's speed), `--speed` (the playback's, up to 4×),
  `--timeout` (seconds: by default the voice's length + 60).
- **`play <file>`**: a voice file of yours — a WAV, or a screen recording's sound (Upload's
  decoder: MP4/AAC, MP3, FLAC…). What was said isn't known, so the word checks are off and
  the turns only checked with `--turns`; a 16 kHz mono WAV is also read for where it
  speaks (the stall and cut-off checks), anything else is "the whole of it". To replay a
  real call's failure, `ffmpeg -i rec.mp4 -ac 1 -ar 16000 voice.wav` and play that. The
  lab never copies it anywhere: keep such files out of the repo.

Each `say` and `play` watches until the call has settled (the voice over, the box back to
Listening with nothing over it for 2.5 s) and answers with:

| Field | |
|---|---|
| `sent` | The messages the call put in the chat (`chat_get`), each `{t, text}`: `t` in seconds from the voice's start. `turns`: how many. |
| `speech` | Where the voice spoke (`start`, `end`). |
| `cutOff` | Messages sent before the voice was done, with the words still to come. |
| `words` | `said`, `heard` (in the messages), `recall` (the words said found in order), `lastWordSent`, `lastWordShown` (in the box before the message went). |
| `liveWords` | The box's words as they showed (the page read every ~50 ms over CDP): `firstAfter` (s), `longestStall` (the longest stretch of speech with no change, s), `biggestJump` (words in at once), `rewrites` (a word already shown taken back: more than the last word changed), `wipes` (the box emptied mid-turn, not as a message went). |
| `partials` | `yap-call-partial` as Rust sent them: `count`, `medianGap`, `longestGap`, `rewrites`, `wipes` — beside `liveWords`, whether a jump is the partials' or the page's. |
| `screen` | `callConversation`, `conversationsShown`, `offScreenSamples` / `offScreenFrom` (the call on while the box on screen isn't its). |
| `voice`, `answers` | What the voice was given (Claude's lines, test mode's TTS) and the answers in the chat. |
| `checks`, `passed`, `failures` | The checks below. |
| `log` | The test Yap's `Call:` lines meanwhile (Smart Turn's verdict, transcription times, "carried on", "stops mid-sentence"). |
| `timeline` | `calls/<n>.json`: every sample, partial, phase and message, for a closer look. |

**The checks** (`scripts/lab/call.mjs` `CALL_DEFAULTS`; `--expect '<json>'` or a script
step's `expect` changes one, `null` turns it off): `turns` 1, `cutOff` false, `recall`
0.8, `lastWordSent` true, `lastWordShown` (off unless asked), `wipes` 0, `rewrites` 1,
`longestStall` 1.2 s, `biggestJump` 4 words, `firstWordsWithin` 2.5 s, `staysOnScreen`
true, `saidContains` (words the voice said). A feature script's `call` step: `{ "call":
"start", "chat": "new" }`, `{ "call": "say", "text": "…", "expect": {…} }`, `{ "call":
"play", "file": "…", "turns": 2 }`, `{ "call": "end" }`; a say's or play's checks are
its own, `soft` makes them warn. `needs: { "engines": true }`.

**What it can't catch**: how it feels, a real room (noise, echo off speakers, a voice
not Windows'), and the timing of a real person's speech beyond the pauses written in;
`play` with a recording of your own gets closer.

### `state`

```json
{"ok":true,"lab":{"model":{…},"effort":null,"web":true,"yapCode":false,"connectors":false,"fake":true,"shots":true,"theme":"both","size":"1280x860","dataDir":"…","pid":51836,"upMs":80769,"workspace":null},
 "turn":{"n":2,"status":"waiting","conversation":2,"question":"…"},
 "conversations":[{"id":2,"title":"Buy me a ticket…","updated":1794135484}],
 "pages":[{"key":"page:https://rail.example.com/…","loaded":true,"onScreen":true,"tab":1,"url":"https://rail.example.com/…"}],
 "agents":[],"pending":[{"id":"confirm:1","kind":"page","label":"Buy tickets","site":"rail.example.com","does":"buy","state":"asking","answers":["allow","deny"]}],"appsOpened":[]}
```

### `logs [--since N] [--grep <regex>] [--tail N]`

The test Yap's log (debug level: its own data folder): the last 200 lines, or from line
`N` on (`next` is where to go on from).

```json
{"ok":true,"file":"…\\runs\\lab\\stdout.log","next":75,"lines":["72: … INFO yap_lib::chat::tools::agent::fold: Chat tool call tool=browser_click success=false", "…"]}
```

### `report <prompt> [--timeout 540] [--cards deny|allow] [--no-wait] [--no-shots] [--theme light|dark]`

Asks one of the built-in testing prompts (`scripts/lab/prompts/`) in a new chat and
saves the answer as Markdown in `test-results/lab/reports/<prompt>-<time>.md`, with a
table and a list of every tool call the lab recorded (to check the model's claims
against), and a **Screenshots** section: the turn's contact sheet beside the report
(`<prompt>-<time>.sheet.png` and `.sheet.html`) and a relative link to each shot. Its
JSON has `sheet: {png, html, width, height}`. Cards are answered `deny` unless `--cards allow` (the yap-code prompt needs
`allow` for its agents' edits: they're in the scratch workspace). A report takes a
while: if `--timeout` passes first, the lab still saves it when the turn ends — `wait`
returns its path.

| Prompt | Start with |
|---|---|
| `browser-tools` | the default `start` (web on): search, the pages beside the chat, pictures, on example.com, Wikipedia and MDN. |
| `yap-code` | `start --yap-code on`, then `report yap-code --cards allow`: every agent tool in `lab-sandbox`. |
| `connectors` | `start --connectors on`: connector tools and tool search; it never connects or signs in, so it tests only what's there. |

Each prompt tells the model to list its tools of that family with their parameters,
test each one and each parameter on safe public pages or the scratch workspace, note
refusals word for word, and report what works, what fails (with the exact error),
what's inconsistent and suggested fixes, most important first. No sign-ins, purchases
or forms with personal details. A new prompt is a Markdown file in that folder.

### `sheet [--turns 1-3] [--out <png>]`

A **contact sheet** of the run's shots: one PNG, 1600 pixels wide, and the same page as
HTML beside it (`.html`, the shots by relative path, so it opens from disk) —
`test-results/lab/sheets/sheet-<time>.png` unless `--out`. A section a turn (its
number, how it ended, its question's first words), then its sets of shots (after the
turn, while a card waited, each named shot), light beside dark, each at no more than
its own CSS size; a thread shot taller than 1,400 pixels is cut into even pieces
(`1/3`, `2/3`…) with light and dark side by side, so it stays readable. `--turns`: `3`,
`1-3`, `2-` or `1,4`. Rendered in the lab's own headless browser (Playwright's Chromium
when it's installed, else Edge; `YAP_LAB_CHANNEL` to choose). Works after `stop` too.
A sheet taller than 7,600 pixels is also written as **pages** (`<sheet>-p1.png`, …),
cut between its shots (`pageCuts`), each under the 8,000 pixels a chat app accepts
whole: send those, not the tall one. The JSON lists them in `pages`.

```json
{"ok":true,"png":"…\\sheets\\sheet-2026-11-08T13-38-52.png","html":"…\\sheets\\sheet-2026-11-08T13-38-52.html","width":1600,"height":4688,"turns":[1],"shots":6}
```

### `run <script.json|.mjs> [--no-shots] [--theme light|dark]`

Runs a **feature script** ([below](#feature-scripts)) on the running lab: its steps in
order, its checks, then a contact sheet of its turns
(`sheets/<script>-<time>.png`). A path, or a name in `scripts/lab/scripts/`. Prints one
JSON summary and **exits 1 when any check failed** (a soft one only warns). A step the
rest depend on (`ask`, `answer`, `wait`, `set`, `fake`) stops the script when it fails
(`stopped`). A real run's questions use the plan like `ask`: **ask the maintainer
first**, and run a long script in the background (a Bash call stops at 10 minutes).

`agent-panel` on a `--fake` lab (abridged):

```json
{"ok":true,"script":"…\\scripts\\lab\\scripts\\agent-panel.json","name":"agent-panel","passed":13,"failed":0,"failures":[],
 "warnings":[{"step":13,"check":"thread: [data-testid=\"chat-agent-todo-card\"] shows","detail":"{\"count\":0,\"visible\":0}","note":"The to-do card shows only when the agent kept a to-do list.","soft":true}],
 "turns":[1],"sheet":{"png":"…\\sheets\\agent-panel-2026-11-08T13-41-32.png","html":"…","width":1600,"height":5329,"turns":[1],"shots":16},
 "steps":[{"n":1,"step":"fake","ok":true},{"n":2,"step":"ask","ok":true,"turn":1,"status":"answered","conversation":1,"tools":["start_agent"],"shots":4},
          {"n":3,"step":"expect","ok":true,"checks":[{"check":"used start_agent","pass":true},{"check":"nothing refused","pass":true}]},
          {"n":5,"step":"shot","ok":true,"skipped":"main (light): nothing in the main window matches [data-testid=\"chat-agent-todo-card\"]; …"},
          {"n":7,"step":"wait","ok":true,"agents":["1a1bb647a2bde18b288: done"],"answered":["approve:1 allow"]},…],"ms":7717}
```

A failed check says what it wanted and what there was:
`{"step":3,"check":"used browser_click","detail":"no call of browser_click (called: browser_navigate, browser_read)"}`.

### `fake '<json steps>'` (`--fake` only)

Scripts the fake AI's next calls, as the e2e specs' `fakeLlm.scriptChat` does:
`[{"tools":[{"name":"browser_navigate","args":{"url":"…"}}]},{"content":"The answer."}]`.

An argument that depends on what the turn has seen — a ref on a live page
(`--fake --live-web`), a point of its screenshot — is a **placeholder** the lab
fills in as the call is made, from the request's tool results (`fake.mjs`, as an
e2e spec's `args: (r) => …`): `"$ref:<words>"` the ref of the element or match
named exactly so in the turn's latest `browser_read` (elements) or `browser_find`
that lists it, `"$ref:<kind>:<words>"` only of that kind (`heading`, `link`,
`button`, `item`, `text`, `textbox`, `frame`…), words ending in `*` any that
start so (`"$ref:text:A lighthouse is a tower*"`: a paragraph); `"$x:0.5"`,
`"$y:0.3"` that fraction of the latest `browser_screenshot`'s width or height.
Not found: 0, which the tool refuses as it would a model's wrong ref.
`{"tools":[{"name":"browser_drag","args":{"from":{"ref":"$ref:item:Item 3"},"to":{"ref":"$ref:item:Item 1"}}}]}`.
The shots and zooms need a fake that reads images: `start --fake --model fake-gpt-5-vision`.

### `stop`

Closes the test Yap and the control process; the lab folder stays for inspection.

## Screenshots

Every `ask` and `report` takes them (unless `--no-shots`), over CDP, without touching
the screen:

- **after the turn ends**, and **whenever a card is waiting** (before it's answered,
  once a card; `wait --agents --cards` does the same for an agent's cards);
- of **the thread's turn, whole**: from the turn's question to the end of the thread,
  however long — the thread scrolled a screen at a time, each screen captured at the
  device's pixels, the pieces stitched into one tall PNG (from just above the question,
  never into the turn before it; the "↓" button and the list's button hidden — the
  list's button sat over every capture's top-left corner, half cut off, 8 Nov 2026; the
  thread's scroll put back after). Its entry says
  how many `pieces`, its `cssHeight` and the thread's `scrollHeight`;
- of **the panel beside the chat**, when it's open: its document, picture, page or
  Agent tab, as it shows (a page tab's own area is blank: the page is a webview of its
  own);
- of **the live page tab** (that webview), when one is on screen (a tab set to a
  desktop width comes out at its CSS size, the page drawn small in its top-left
  corner: Playwright's capture under the page's zoom — Yap's own shots of it, and
  the person's view, are the panel's size);
- each **in both themes**: Yap's windows marked `data-yap-theme="light"`, then
  `"dark"`, as Settings' Theme marks them (core/appearance.js), motion reduced while
  they're taken (no transition caught half way), then put back; the live page — a
  site, not Yap — with `prefers-color-scheme` light, then dark (a site with no dark
  scheme looks the same). `--theme light|dark` takes one.

The main window is the same size every run (`--size`, 1280 × 860 by default), so shots
of one run compare with another's. They go in `test-results/lab/shots/<turn>/`, window
by window and theme by theme: `01-thread-light.png`, `02-thread-dark.png`,
`03-panel-light.png`…; a card's set `card-confirm-1-01-thread-light.png`…; a named
shot's `<name>-01-panel-light.png`…. The turn's JSON lists them, and so does
`shots/<turn>/index.json` (what `sheet` reads). A shot that couldn't be taken is in
`shotErrors`; it never fails the turn.

## Feature scripts

A feature's check written down once and run again after each fix: `run <script>`. A
script is JSON (or a `.mjs` whose default export is one, or a function `({ drawPng }) =>
one`), in `scripts/lab/scripts/`:

```json
{
  "name": "example",
  "about": "What it checks, in a line.",
  "needs": { "web": true },
  "steps": [
    { "set": { "web": true } },
    { "ask": "Open https://example.com/ beside the chat and read me its heading.", "timeout": 300 },
    { "expect": { "status": "answered", "used": "browser_navigate", "refused": false,
                  "tool": { "name": "browser_read", "ok": true, "result": "Example Domain" },
                  "answerContains": "Example Domain", "visible": "Example Domain",
                  "selector": { "window": "main", "css": "[data-testid=\"chat-panel-slot\"]" } } },
    { "shot": "the-page", "window": "page" },
    { "ask": "Now scroll it to the bottom.", "chat": "same" },
    { "expect": { "tool": { "name": "browser_scroll", "path": "data.scroll.at_end", "equals": true } },
      "soft": true, "note": "Why this one only warns." }
  ]
}
```

`needs`: what the lab must have been started with (`web`, `yapCode`, `connectors`;
`live`: not `--fake`; `toolLoop`: a model of Yap's own tool loop, not the plan):
`run` says how to start it otherwise. `todo`: a line `run` repeats as a warning. Every
step can carry a `note` (shown with its failures) and `soft: true` (its failures only
warn).

| Step | |
|---|---|
| `ask` | `"ask": "<text>"`, with `spoken`, `chat` (`new`, `same`, an id, `code:<workspace>`), `edit: true` (Edit the last message to the text), `cards` (`allow`/`deny`), `timeout`, `shots: false`, `theme`, `pictures` (made-up pictures put in the message box with a typed question, as a person drops a picture file there: a list of `{ width, height, shape, color, background, word?, wordColor? }`, drawn here, nothing from outside; `word` written across the shape's middle in a 5 × 7 pixel font, A–Z and 0–9: a picture whose word only reading it tells). |
| `answer` | `"answer": "next"` (the first card waiting), a card's id, or `{ "kind": "page", "label": "…" }`; `how`: `allow` (default), `deny`, `always`, `pick`, `said`, `edit`, `revise`; `with`: what `pick`, `said`, `edit` or `revise` carry (an outline's `{ "sections": […], "note": "…" }`, an option, the words). |
| `wait` | `"wait": "turn"` or `"agents"` (with `cards`: answer the agents' cards on the way). |
| `shot` | `"shot": "<name>"`, `window` (`thread` default, `main`, `panel`, `page`, `bar`), `theme` (both by default), `selector`, `optional: true` (nothing to shoot is a skip, not a failure). |
| `set` | As the `set` command: `{ "web": true, "yapCode": true, "config": {…}, "files": [ … ] }`. |
| `expect` | Checks on the last turn (below). |
| `fake` | The fake AI's next calls (as `fake`): played only in a `--fake` lab, skipped otherwise, so one script can be checked offline too. |
| `lab` | One of the lab's own commands (16 Nov 2026): `"lab": "archive"` or `["routine", "new"]` / `["age", "40"]` (its words), `args` its flags (`{ "skill": "…", "in": 2 }`). `routine`, `meeting`, `age`, `archive`, `summary`, `kept`; and `click` and `type` on Yap's own window (`args` `{ "window": "thread", "css": "…", "hover": true }`: not turns, a probe `expect` checks what shows after). One that's a turn is the last turn after it (`routine new`'s is still running: `wait` next). |
| `note` | Just words, in the summary. |

| `expect` | Passes when |
|---|---|
| `status` | the turn ended so (`answered`, `waiting`, `failed`, …; a list: any of them). |
| `used` / `notUsed` | each tool named was called / wasn't (a name, or `"/regex/"`; Yap's and Claude Code's calls, MCP names as Yap's). |
| `session` | `true` (18 Nov 2026): `used`, `notUsed`, `tool`, `refused`, `failed` and `tools` look at a Code chat's own session's calls instead (the turn's `via: "session"` ones, a helper's steps among them), which the rest leave out as an agent's. |
| `refused` | `true`: some call was refused; `false`: none; a tool's name: that one was. |
| `failed` | `true`: some call failed (`ok: false`); `false`: none did. |
| `card` | `true` / `false`: a card was asked or not; `{ "kind": "page", "does": "buy", … }`: one like it was. |
| `answerContains` / `answerNotContains` / `answerMatches` | the answer has the words (any case) / hasn't / matches the regex. |
| `pictures`, `files`, `documents`, `pagesShown`, `sources`, `questionImages`, `tools` | how many: a number, or `{ "min": 1, "max": 3 }` (`questionImages`: the screenshots kept with the question itself). |
| `tool` | some call matches all of it (a list: each one does): `name`, `via`, `ok`, `refused`, `args` (`{ "tab": 1, "keys": "/enter/i", "ref": "*" }`: equal, a regex, or there at all), `argsHas` / `argsLack`, `result` / `resultNot` (words or a regex on the whole result), and `path` into the result's JSON (`"data.scroll.y"`) with `equals`, `gt`, `gte`, `lt`, `matches` or `notMatches`. The whole arguments and results: the turn's transcript. |
| `agent` | an agent (from the last `wait agents`, else now) has `status`, `files` (a count), `folder`, `error` (`null`: none), `mode` (`bypassPermissions`…), `plan`, `readOnly` (its latest turn read only), `model` (its latest turn's: an id, a list, or `"/regex/"`), `effort` (a level, or a list: any of them); `count` how many must (one by default). The summary shows each agent's model, effort and why Chat sized it so (`sizing`). |
| `selector` | `{ "window": "main", "css": "…" }` shows (`present: false`: doesn't; `count`: how many show), over CDP (`probe`). `covered: false` (16 Nov 2026): it shows and nothing else is over it, at its centre or `at` its `end` / `start` (`probe --at`). |
| `visible` / `notVisible` | the thread's visible words have / haven't these. |
| `result` | the turn's JSON at a `path` (a list: each) — a lab command's own fields, `"archived.length"`, `"run.state"`, `"page.policy"`, `"rows.0.state"` — with `equals`, `gt`, `gte`, `lt`, `lte`, `matches` or `notMatches` (none: there at all). |

**The scripts there:**

| Script | Start with | What it covers |
|---|---|---|
| `browser-tools` | the default `start` (web on) | The browser tools' fixes of 8 Nov 2026, in three questions on Wikipedia, MDN and example.com: `browser_scroll` reporting where it ended (`data.scroll.y`, not at the top), `browser_scroll_to` by ref scrolling, `tab` on `browser_find` and `browser_scroll`, "changed" after a hover, PageDown and a click that opens a box, Escape closing a hover preview (soft), Enter after typing submitting through the check (`went to`, no card), a dropdown's choice not called typing, `find_pictures` and the lead picture (the thread's shot shows which), the bad-ref error not blaming the page. Then, in two more, the gaps closed the same day: a double click selecting a word and a right-click on Wikipedia (no menu of its own: said so); MDN at a desktop width (`browser_tabs` width 1280: its shot saying so, its live examples listed as frames from another site; soft, MDN decides what it draws); jQuery UI's sortable demo, a list in a same-origin frame, read and an item dragged (`browser_drag`, what moved said: soft). Turns 4 and 5 carry the fake AI's calls (placeholders for the live pages' refs), so `start --fake --live-web --model fake-gpt-5-vision` runs them with no model's usage; turns 1–3 carry none. |
| `share-files` | `start --yap-code on` | Chat sharing files from a Code chat's workspace: one picture, then three (inline), then `notes.md` (a card); the workspace seeded with three drawn pictures and a made-up `notes.md`. Each turn checks it used `share_files` and how many pictures and file cards the answer kept (`turns.mjs` `files`). |
| `agent-panel` | `start --yap-code on` | An agent at work in `lab-sandbox`, its cards allowed: the Agent panel and the thread's to-do card while it runs and once it's done (named shots, both themes), the agent done with a file changed. Then a plan nobody acts on (8 Nov 2026): a fresh agent asked for a plan first, its prompt answered no (`answer next deny`), its plan in Needs you with its buttons in the row (`plan-waiting`); a newer fresh agent at work in the same Code chat (`newer-turn-running`), and once it's done the plan is "Plan not used" in Finished, not Needs you (`plan-not-used`). Then a Bypass permissions Code chat asked to catch up on the workspace (`set` `bypass`): no card, the agent read only at Bypass, never a plan, done, nothing in Needs you. Its `fake` steps make it pass on `--fake` too (the stand-in agent). |
| `agent-notes` | `start --yap-code on` | A note while an agent works (11 Nov 2026, `runner::passes_now`): in a Bypass Code chat on `lab-sandbox`, an agent sent on a task of several steps, then "tell the agent to keep the function names" while it works. The note goes to its Claude Code at once ("at its next step"), one row in its panel, one report card, one answer (the checks that need the note to land mid-work are soft: the timing is the real agent's). Then a request once it's done: its next turn, with a report of its own. On `--fake` the stand-in agent is done at once, so the note is its next turn: the plumbing only. |
| `step-pictures` | `start --yap-code on` (the real Claude Code) | A step that read a picture ends its line with it (11 Nov 2026, `agents/pictures.rs`): a made-up picture is seeded into `lab-sandbox`, a Bypass Code chat that works directly is asked what it shows, and the stretch's line in the thread ends with the picture Claude Code handed back in the Read call's own result (one to three small pictures under the message; that its words name the shape is a soft check). |
| `direct-screenshot` | `start --yap-code on` (the real Claude Code) | A screenshot goes straight to a Code chat's session (12 Nov 2026, `agents/direct.rs`): a made-up picture is put in the message box of a Bypass Code chat that works directly and the session is asked what it shows. No tool of Chat's is used (no model of Chat's read the picture and sent an agent), the session answers in its own words, and those say what the picture is (soft: its own words). |
| `shots-as-files` | `start --yap-code on --model opus` (the real Claude Code) | A Code chat's screenshot is also a file its Claude can hand to a helper (18 Nov 2026, `agents/shots.rs`): a made-up picture with a word on it in the message box of a Code chat on `lab-sandbox` that works directly, and Claude asked to start a helper that opens the screenshot's file and reports the word — at Auto (no card about reading it), then at Bypass permissions in a new Code chat. The helper's `Read` of `code-shots/<chat>-<createdTs>/shot-1.png`, and the word in the answer. |
| `question-card` | `start --yap-code on` (the real Claude Code) | Claude Code's own question is a card (12 Nov 2026, `integrations/claude_live/approve.rs`): in a Code chat at Auto that works directly the session is asked to put a two-option question to the person with its AskUserQuestion tool; the Lab answers the card with the first option (`cards: allow`), the session carries on and says which was picked. That its words name the option is a soft check. |
| `tool-lines` | `start --yap-code on` (the real Claude Code) | Another tool's call is a line in the thread (11 Nov 2026, `core/agents.js` `stepKind`): a Bypass Code chat that works directly is asked to hand a small look-up to a subagent; its work shows as a line under the message and it answers. That the line says "a helper" is a soft check (using a subagent is the model's own choice). |
| `routines` | the default `start` (`--fake` passes too) | Routines (16 Nov 2026; #131 had only its e2e spec): a made-up meeting (`meeting`), then a Skill of the person's own on a schedule two minutes away, run by the scheduler with the person in another app — its own chat, marked in Chat's list, its one quiet card on the bar (shot) — following its instructions (on the plan they never reached Claude Code before: fixed, `chat/turn/plan.rs` `across_lines`); Run now into the same chat (`run.sameChat`); then a Skill on one meeting after another made-up meeting, with the meeting's note: a new Ask thread on it. |
| `code-chat-prs` | `start --yap-code on` (live) | A Code chat summary's Changes from the real `gh` (16 Nov 2026; #128): the lab's read-only `gh` on, the scratch workspace on a merged branch of Yap's repository (`set --git`, `--gh`), one short question, then `summary`: the branch's pull requests, merged, each `nayballs/Yap #N` with Archive; `gh` off, the quiet line. |
| `code-chat-file-links` | `start --yap-code on` (live) | A Code chat's file links and Outputs, and Changes on a real pull request with cancelled checks (16 Nov 2026): the scratch workspace on `claude/lab-untested` (#146: two cancelled E2E shards, CodeQL's neutral) with the read-only `gh`; one change to `src/convert.js` asked in a Bypass Code chat; the answer's link hovered (`click --hover`), its ⋯ shown and clicked (the link's menu under it), Open in Yap from it; then the summary: the row "Checks cancelled · N of M passed", never "Checks failing"; the changed file's Outputs row with links opening in Notepad (Windows' own, so on every PC; the file view stays shut: `state`'s `filesOpened` has the command; an editor the PC hasn't opens in Yap instead, as the first pass found with VS Code) and under Windows' default app (a `.js`: shown in Yap instead, said so). Shots of the ⋯, its menu, the outputs' menu and the toast. |
| `code-chat-link-dots` | `start --yap-code on` (live) | A file link's ⋯ never over its link (16 Nov 2026, `ui/fileLinks.js` `moreSpot`: a short link ending its line had the ⋯ over its end). In a Bypass Code chat on `lab-sandbox`: a new file with a long path written, the answer's short links (`TODO.md`, `src/convert.js`) and the long one that wraps each hovered — its ⋯ shows, nothing over the link's start or end (`covered: false`, `at`) — then a one-line answer ending in `README.md` at the answer's edge, hovered, and clicked at its very end (`click --at end`): the file view, no menu. Shots of each, light and dark. Passed 20 of 20 on Opus the day it was written. |
| `kept-page-outside` | the default `start` | A kept page outside Yap (16 Nov 2026; #130): Chat's model keeps a tip calculator (`save_page`), then `kept save` (Windows' dialog answered by the lab: the suggested `.html` name, the toast, the file with the sandbox's policy and a title) and `kept open` (the copy test mode would have opened, run in the lab's own browser, light and dark; no console errors or policy refusals: soft). |
| `outline-card` | any `start`: the plan (since 16 Nov 2026), `--model ondevice` or `--fake` | A new document's outline before the writing on a real model (16 Nov 2026; #129 was checked on `--fake` only): asked for a short guide, its `create_document` is a card first, nothing written; Edit's Go with a section renamed, one taken out and a note; the document made with those sections. Its `fake` steps make it pass on `--fake` too. |
| `agent-sizing` | `start --yap-code on` | Chat sizes each agent (8 Nov 2026, `agents/sizing.rs`): in a Code chat on `lab-sandbox`, a trivial change ("rename the variable x to count in convert.js"), then a hard one ("the tests fail intermittently, find the root cause and fix it"). Soft checks on each turn's `model` and `effort` (the model's judgement): the first small (Haiku or Sonnet, low or medium), the second big (Opus or Fable, high or above); the panel's rows shot. Its `fake` steps size them as the guide says, so `--fake` checks the plumbing. |
| `call-turns` | `start --engines --fake` (free) | A Call through the real listening path (28 Dec 2026), on Windows' own voice: a pause after "and also" and one mid-phrase after "a long" (one message each, not cut off), a pause before the last word (in the message and shown in the box), a 20-second turn with breaths (the live words flow: no stall over 1.2 s, no wipe, at most 2 words taken back, never 5 at once), a thinking pause after a whole sentence (soft: Smart Turn's call), a question answered out loud (soft). Every say checks the call's chat stayed on screen. |
| `call-code-chat` | `start --engines --yap-code on` (live: the plan) | A Code chat's call (28 Dec 2026): the chat's Claude reads `src/convert.js` first (typed), then on the call "what were the two functions you just found" — the voice's line names one (the voice knows the chat); then a side chat started by voice, and the call's chat stays on screen (Yap snapped to the new chat with the call going on unseen). |
| `research-screenshot` | the default `start` (web on; a real model) | Research on a question about a screenshot (20 Nov 2026): a made-up message picture ("BANANAS ARE RADIOACTIVE") and "Is this true? Research it" with Research on. The plan step sees the picture (until that day it had only the words and answered as any turn), its plan card is started, and the research runs uncapped — a helper for each part of the plan searching at the same time, then the lead writing from their findings (20 Nov 2026; the turn's chip "Researched for … with N helpers") — to a report beside the chat: `questionImages` 1, one document, "The full report is open on the right.", at least 4 sources (soft). Nothing for `--fake`. |

## Checking that it looks right

The JSON says what a turn did; the shots say how it looked. The maintaining session can
look at PNGs itself (its Read tool shows them), so:

1. **Open the sheet first** (`sheet`, or the one `run` and `report` made): one picture
   of every turn, light beside dark. Then open a single shot when something needs a
   closer look — a thread shot at its full size, the panel, the page.
2. **What to look for**, in both themes:
   - text cut off: a line ending mid-word at an edge, an ellipsis where the whole
     thing should show, a card or a pill clipped by its box;
   - overlap: a button over text, a card over the composer, two things in one place;
   - contrast in dark: grey on grey, a light box left in the dark theme (a hard-coded
     colour), an icon that vanishes, a link you can't tell from text;
   - alignment: the thread's column, cards' edges and the panel's header lining up;
     spacing that differs between two cards of one kind;
   - things that didn't render: an empty panel, a picture's empty frame, a chip with
     no words, raw Markdown (`**`, `|---|`) in an answer, a spinner left spinning
     after the turn ended;
   - the content itself: the right picture (the lead image, not a logo), the
     document's sections all written, the to-do card's items ticked when it's done.
3. Compare with an earlier run's sheet when a change was visual: the window's size is
   fixed, so the same question lays out the same way.
4. **When the feature is visual, send the sheet to the maintainer** with the exact
   steps to see it in the dev build (the private `docs/maintainer.md` says how): the
   sheet is a quick way to show light and dark at once, never a replacement for them
   trying it. Lab sheets and reports stay in `test-results/` (git-ignored): never
   commit them (the repo is public).

## Where its files are

`test-results/lab/` (git-ignored; `YAP_LAB_DIR` for another):

| Path | What |
|---|---|
| `control.json` | the running lab: its state, port, token, pids (token: only for the CLI on this PC) |
| `start.json`, `daemon.log` | the options it started with; the control process's log |
| `record.jsonl` | the test Yap's record (below) |
| `turns/NNN.json` | each turn's full transcript (its shots listed in `result.shots`) |
| `shots/NNN/` | each turn's screenshots and their `index.json`; `shots/` itself: `shot`'s own unnamed ones |
| `sheets/` | contact sheets (`sheet`, `run`), each PNG with its HTML |
| `reports/` | `report`'s Markdown, each with its sheet (`.sheet.png`, `.sheet.html`) |
| `workspace/lab-sandbox/` | the scratch workspace (`--yap-code on`) |
| `calls/NNN.json`, `calls/NNN-voice.wav` | each `call say` / `play`: its whole timeline and checks; the voice `say` played |
| `voices/` | Windows' voice for each part a `call say` said, kept by its words (the same voice every run) |
| `runs/lab/app/Data/` | the test Yap's own data folder (config, chats, logs): portable mode, never `%APPDATA%\yap` (`--engines` copies its speech models in, read-only) |
| `runs/lab/stdout.log` | its log (`logs`) |
| `build.log` | the last `build` |

`npm run test:lab` uses `test-results/lab-test/`, so a lab in use keeps running.
Each `start` begins a new run: the last run's `turns/` and `shots/NNN/` go (its turn
numbers start at 1 again); reports, sheets and `shot`'s own files stay.

## How it works

- **The test Yap** is the e2e harness's (`desktop/e2e/support/yap.js` `launchYap`):
  a copy of the build in portable mode with its own data folder, WebView2 profile and
  CDP port, in **test mode** (`YAP_E2E=1`, `shell/e2e.rs`), seeded with the e2e suite's
  base config plus the lab's: Chat's model (a meeting's summary on it too), the switches asked for, debug logging, and
  nothing that spends the model's time behind the lab's back (no cleanup, no learning
  from chats, no meeting reminders, no spoken replies). Nothing of the person's is
  copied: no config, keys, memory or chats.
- **A lab run** is test mode with `YAP_LAB=1` (`shell/lab.rs`). Unless `--fake`
  (`YAP_LAB_LIVE=1`), the two things test mode swaps for stand-ins are real again:
  **the web** (`web::Endpoints::current`: search, page reads, Yap's free sources and
  the pages beside the chat, with all of Yap's usual safety rules) and **Claude Code**
  (`claude_code::cli::find`: the person's own, on their own sign-in).
- **The record** (`YAP_LAB_RECORD`, `record.jsonl`): `stream` — every event the Chat
  view's channel got (steps, chips, cards, page tabs, pictures; the answer's text only
  as its length); `sent` — what `chat_send` answered; `tool` — each call of Yap's tool
  loop with its arguments and result (the hook the model evaluations already use,
  `eval::tool_called`); `claude` — Claude Code's own stream-json messages for a run Yap
  started (its tool calls and results, never the deltas); `event` — the app-wide
  events a spoken question and an agent go by (`yap-assistant-turn`,
  `yap-assistant-stream`, `yap-chat-answering`, `yap-claude-approve`, `yap-agent`, `yap-agent-shown`,
  `yap-alert`…). Long strings are cut and pictures' base64 left out. The lab sums a
  turn up from it (`scripts/lab/turns.mjs`) with the conversation as Chat saved it
  (`chat_get`) and the live pages (`e2e_page_views`) — never by reading the screen.
- **Cards** are answered with the app's own commands (`chat_page_confirm`,
  `chat_connector_confirm`, `claude_approve_answer`, `agent_go_ahead` /
  `agent_stop`), exactly as the card's buttons do.
- **Screenshots** (`scripts/lab/shots.mjs`) are Playwright's CDP captures of the test
  Yap's own webviews (clips at the device's pixels), the thread's pieces stitched with
  Playwright's bundled PNG codec (`png.mjs`); the theme is marked on `<html>` and held
  by a MutationObserver while they're taken. The main window's size is set by
  `shell/lab.rs` from `YAP_LAB_WINDOW`. The contact sheet (`sheet.mjs`) is an HTML page
  rendered in a headless browser of the lab's own. Scripts: `script.mjs` (the runner,
  and the checks, pure); `fake.mjs` (the fake AI's placeholders, filled in from each
  request's tool results: `fake`, pure).

## What still works as in a test run, not as for a person

Test mode stays on, so these are as in the e2e suite even in a real lab run — a report
that hits one should say so, and it isn't a bug in the tool:

- **The screen**: `look_at_screen` (and the Voice Assistant's look at the window in
  front) sees test mode's made-up monitors (`e2e_snip`), never the person's real
  screen, so nothing on it ever goes to the model.
- **Apps**: `open_app` records the app (`state`'s `appsOpened`) instead of launching
  it; the person's browser is never opened ("Search in your browser", "Open in …", a
  kept page's Open in browser: `kept open` runs the copy in the lab's own browser).
- **Windows' file dialogs** open only if something asks for one: `kept save` answers
  its Save as itself, in the lab's folder.
- **GitHub's `gh`**: none (a Code chat's summary says "Install GitHub's gh"), unless
  `set --gh on`: then the person's own, read only, on Yap's public repository only.
- **Editors** (16 Nov 2026, a Code chat's file links, `agents/editors.rs`): a link
  opened in an editor or Windows' default app starts nothing; `state`'s
  `filesOpened` has the command it would have run (`program`, `args`,
  `commandLine`). The editors are the ones on this PC, or the stand-ins a JSON
  file names when `YAP_LAB_EDITORS` points at one before `start`
  (`[{"id": "vscode", "program": "C:\\Tools\\Microsoft VS Code\\Code.exe"}]`;
  the ids are `agents/editors.rs` `KINDS`' and `JETBRAINS`').
- **Other apps' text**: no reading the window in front, the selection or the text
  around the cursor in another app; no pastes, no keys into other apps.
- **Claude Code's own copies of plan chats**: a test run never looks in the person's
  `~/.claude`, so deleting a lab chat doesn't delete Claude Code's transcript of it
  (it stays in Claude Code's projects folder, named after the lab's data folder).
- **Model lists**: providers' live model lists aren't fetched (the plan's models are
  Yap's own list).
- **About you's region**: Windows' country isn't read: no region in the prompts.
- **Connectors**: their tokens would live in the lab's data folder, never Credential
  Manager — but the lab never connects one (no sign-in), and has no command to add
  one yet: the `connectors` report tests what a fresh test Yap offers (tool search,
  the feature's own refusals), not a connected service.
- **Notifications, the tray, the keyboard hook**: off, as in every test run.

## Safety rules

- Never `%APPDATA%\yap`: the test Yap is portable, in the lab's folder. Nothing of the
  person's is copied into it.
- Never a sign-in: the lab doesn't run `claude auth login` (test mode never opens it),
  never reads Claude Code's credentials (`claude auth status` says whether it's
  signed in), never connects a connector.
- Never a key, unless the person set `YAP_LAB_ANTHROPIC_KEY` themselves: it goes only
  into the test Yap's config in the lab's folder, for an `anthropic:` model.
- Never the person's screen, apps, mouse or keyboard (test mode; Playwright works on
  the test Yap's own webviews).
- The person's `gh` only through `yap.exe lab-gh` (`set --gh on`): `gh pr list` and
  `gh pr view` on `nayballs/Yap`, nothing that writes, opens a browser or reads another
  repository (each refused before `gh` starts; `agents/prs/lab.rs`'s tests list them).
- The prompts and anything you ask: public, neutral pages (example.com, Wikipedia,
  MDN) or the scratch workspace; no logins, purchases, bookings, messages, or forms
  with personal details. The repo is public: no personal details in prompts or
  reports you commit (reports stay in `test-results/`, git-ignored).
- **Ask the maintainer before a real `ask` or `report`**: it uses their Claude plan.

## Its own tests (`npm run test:lab`)

Offline, ~1 minute plus the incremental build (`YAP_LAB_NO_BUILD=1` skips it; the
build goes where `lab build` puts it, so set `YAP_LAB_TARGET_DIR` when that's someone
else's — from a worktree it must be set: [`build`](#build---target-dir)): the pure parts (options, the model, the config, the build's freshness, a
turn's record summed up, shot names and themes, PNG stitching, the sheet's layout, a
script's checks), then a `--fake` run end to end — build, start (its own data folder,
the scratch workspace, the window at 1280 × 860, one lab at a time), a typed question
with its tools' arguments and results and the page beside the chat, a long answer's
shots (the thread stitched from several screens, its height the thread's whole
`scrollHeight`, the question at its top and the answer's end at its bottom, the dark
shot darker than the light one, the panel and the page, the theme put back), a card
that waits (its shots taken first) and is answered Don't (the click refused), shots of
the main window, the panel and the page, state, a spoken question and a follow-up in
the same conversation, an agent's permission prompt answered, a report with its sheet
and Screenshots section, `set` (a setting, files seeded, a path outside refused), a
script `run` that passes and one whose wrong `expect` fails it with exit 1, a `sheet`
of two turns (1600 wide, its HTML beside it), logs, stop — and the plan's path on
Yap's stand-in for Claude Code (Claude Code's own `WebSearch` recorded). You can use
the PC while it runs.
