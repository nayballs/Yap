// **New words fade in as they arrive** (12 Dec 2026; the maintainer's recording of a Code chat's reply beside the Claude
// app's: there "new words arrive dim and brighten over about half a second", so the chunks Claude Code sends every 100 ms
// never pop; in Yap they landed at full brightness). An action on an element whose markdown is drawn again with each
// piece (`{@html}`): after each draw, the text added since the one before is wrapped in spans that fade from dim to full
// over FADE ms, each carried on from where it had got to (a negative animation-delay), so the newest words are the
// faintest and nothing jumps when the next piece redraws the rest. Spans older than FADE aren't made again: a long
// reply never holds more than a few. Off with reduced motion (the system's, or Settings → Appearance → Motion).
// The class's animation is the page's (`.fresh` / `yap-fresh-word`, AgentWork.svelte).

/** How long a word takes to come up to full (ms). */
export const FADE = 420;

const reduced = () =>
  (typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches) || document.documentElement.dataset.motion === 'reduced';

/**
 * **Which parts of a text are still fading** at `now`: each arrival `{ from, to, at }` (offsets into the element's text,
 * when it came) younger than FADE, as `{ from, to, age }`. Pure.
 */
export function fading(arrivals, now) {
  return arrivals.filter((a) => now - a.at < FADE && a.to > a.from).map((a) => ({ from: a.from, to: a.to, age: Math.max(0, now - a.at) }));
}

/** `node`'s text from `from` to `to` (offsets into its whole text) wrapped in a fading span, `age` ms on. */
function wrapRanges(node, ranges) {
  const walker = document.createTreeWalker(node, NodeFilter.SHOW_TEXT);
  const jobs = [];
  let pos = 0;
  for (let t = walker.nextNode(); t; t = walker.nextNode()) {
    const start = pos;
    pos += t.data.length;
    for (const r of ranges) {
      const s = Math.max(r.from, start);
      const e = Math.min(r.to, pos);
      if (s < e) jobs.push({ t, s: s - start, e: e - start, age: r.age });
    }
  }
  // From the end, so each split leaves the offsets before it as they were.
  for (const j of jobs.reverse()) {
    if (!j.t.parentNode || j.e > j.t.data.length) continue;
    const mid = j.s > 0 ? j.t.splitText(j.s) : j.t;
    if (j.e - j.s < mid.data.length) mid.splitText(j.e - j.s);
    const span = document.createElement('span');
    span.className = 'fresh';
    span.style.animationDelay = `${-Math.round(j.age)}ms`;
    mid.replaceWith(span);
    span.append(mid);
  }
}

/** The action: `use:freshWords={text}` on the element `{@html}` draws `text` into. */
export function freshWords(node, text) {
  let arrivals = [];
  let seen = 0;
  let last = text;
  const apply = () => {
    const total = node.textContent.length;
    const now = performance.now();
    // (A redraw that shortened the text — a ** closing into bold — adds nothing.)
    if (total > seen) arrivals.push({ from: seen, to: total, at: now });
    seen = total;
    arrivals = arrivals.filter((a) => now - a.at < FADE);
    if (!arrivals.length || reduced()) return;
    wrapRanges(node, fading(arrivals, now));
  };
  // The first draw is whole already (a reply opened mid-way): nothing fades.
  seen = node.textContent.length;
  return {
    update(next) {
      if (next === last) return;
      last = next;
      // After Svelte has drawn it, before it's painted.
      queueMicrotask(apply);
    },
  };
}
