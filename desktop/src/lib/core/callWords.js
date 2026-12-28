// A call's live words in the message box (stores/voiceCall.svelte.js), made to
// flow as the Claude app's: each partial transcription (chat/call.rs `PARTIAL`,
// about every 0.4 s) transcribes the whole turn again, so its last word and its
// punctuation can still change. Pure, no imports.

const bare = (w) => w.toLowerCase().replace(/[^\p{L}\p{N}']/gu, '');

/**
 * What to show of the newest partial `cur`, given the one before it `prev`:
 * its last word only once two partials agree on it, and never its full stop
 * (the turn isn't over: it comes back if the sentence really ends there).
 */
export function steadyWords(prev, cur) {
  const words = String(cur || '').trim().split(/\s+/).filter(Boolean);
  if (!words.length) return '';
  const before = String(prev || '').trim().split(/\s+/).filter(Boolean);
  const last = words.length - 1;
  if (last > 0 && bare(before[last] || '') !== bare(words[last])) words.pop();
  const text = words.join(' ');
  return text.replace(/\.+$/, '');
}

/**
 * `shown` brought in line with `target` word for word, in place: each word already drawn
 * becomes the target's word at that place at once (a changed capital, comma or even word is
 * corrected where it stands), the one still being typed stays as typed, and nothing is ever
 * deleted to be typed again (28 Dec 2026, from a recording: "In YAP though" becoming "Yap
 * though" wiped the line and retyped it, as did a changed comma). Pure.
 */
export function inPlace(shown, target) {
  const sw = String(shown || '').split(' ');
  const tw = String(target || '').split(' ');
  if (!shown) return '';
  if (sw.length > tw.length) return tw.join(' ');
  const last = sw.length - 1;
  const out = tw.slice(0, last);
  // The word being typed: as typed while it's the start of the target's, else the target's.
  if (sw[last] === '' || tw[last].startsWith(sw[last])) out.push(sw[last]);
  else out.push(tw[last]);
  return out.join(' ');
}

/**
 * The next words drawn on the way to `target`, `ms` after `shown` was drawn:
 * what still matches is kept (fixed in place, `inPlace`), and the new letters
 * come in at a pace that finishes in about the gap between partials (never
 * slower than 30 letters a second, so a burst never falls behind).
 */
export function typeToward(shown, target, ms) {
  if (!target) return '';
  const fixed = inPlace(shown, target);
  let same = 0;
  const n = Math.min(fixed.length, target.length);
  while (same < n && fixed[same] === target[same]) same++;
  if (same === target.length) return target;
  const left = target.length - same;
  const perMs = Math.max(left / 380, 0.03);
  const step = Math.max(1, Math.round(perMs * ms));
  return target.slice(0, same + Math.min(left, step));
}
