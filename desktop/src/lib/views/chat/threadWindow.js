// **A long chat draws its latest stretch** (6 Dec 2026; the maintainer's Code chat of 778
// messages lagged — "we need to figure out how to make it so if there's long context window in
// the chat … we can never have lag in the app"): the thread (ChatThread.svelte) draws the latest
// `WINDOW` messages, and earlier ones as you scroll up to them (`MORE` at a time, the place you
// were reading kept), as long chats in messaging apps load. Nothing is archived or lost: every
// message stays in the conversation, the model's history and search; only what's drawn waits.
// A search result or a chapter far up draws from there first (chatState `revealMessage`).

/** The messages a chat draws when it opens: its latest. */
export const WINDOW = 40;
/** How many more scrolling up to the top draws. */
export const MORE = 40;

/**
 * The first message drawn, of `count`: `set` (where scrolling up or a jump got to), never past the
 * latest `WINDOW`; with none set, the latest `WINDOW`. Pure.
 */
export function windowStart(count, set = null) {
  const latest = Math.max(0, count - WINDOW);
  return Number.isInteger(set) && set >= 0 ? Math.min(set, latest) : latest;
}

/** Drawing earlier: `MORE` before `from`, never before the first. Pure. */
export const earlierStart = (from) => Math.max(0, from - MORE);

/** Message `index` drawn, with a couple before it for its place: the start it needs (never later than `from`). Pure. */
export const startFor = (index, from) => Math.min(from, Math.max(0, index - 2));
