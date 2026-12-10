// What's new after an update (views/help/WhatsNew.svelte, core/patchNotes.js):
// opened from Help, Settings → About, or by itself after an update restart
// (stores/updates.svelte.js `announce`), showing the entries new to this PC
// then. "New to this PC" is counted by pull request: the newest one shown is
// kept in the window's own storage when the screen closes.
import { entries } from '../whatsNew/index.js';
import { since, newestPr } from '../core/patchNotes.js';

const KEY = 'yap.patchNotes.seenPr';

/** `open`: the screen is up; `since`: show only entries after this pull request (`null`: every entry). */
export const patchNotes = $state({ open: false, since: null });

/** The newest pull request already shown on this PC (`null`: never). */
export function seenPr() {
  try {
    const v = Number.parseInt(localStorage.getItem(KEY) ?? '', 10);
    return Number.isFinite(v) ? v : null;
  } catch {
    return null;
  }
}

/** The entries not shown on this PC yet. */
export function unseen() {
  return since(entries, seenPr());
}

/** Open the screen: every entry, or only those after pull request `since`. */
export function openPatchNotes({ since: after = null } = {}) {
  patchNotes.since = after;
  patchNotes.open = true;
}

/** Close it, everything in it now seen. */
export function closePatchNotes() {
  patchNotes.open = false;
  const n = newestPr(entries);
  if (!n) return;
  try {
    localStorage.setItem(KEY, String(Math.max(n, seenPr() ?? 0)));
  } catch {
    /* (storage off: it shows again next time, nothing worse) */
  }
}
