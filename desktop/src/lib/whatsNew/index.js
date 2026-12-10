// The What's new entries bundled with this build (core/patchNotes.js says what
// an entry is): every file in ./entries/, its picture from
// src/assets/whats-new/. Built into the app: nothing is fetched.
import { parseEntry, sortEntries } from '../core/patchNotes.js';

const files = import.meta.glob('./entries/*.md', { query: '?raw', import: 'default', eager: true });
const pictures = import.meta.glob('../../assets/whats-new/*.{png,jpg,jpeg,webp}', { query: '?url', import: 'default', eager: true });

/** A picture's address by its file name. */
function pictureUrl(name) {
  if (!name) return '';
  const hit = Object.entries(pictures).find(([path]) => path.endsWith(`/${name}`));
  return hit ? hit[1] : '';
}

export const entries = sortEntries(
  Object.entries(files)
    .map(([path, text]) => parseEntry(path.split('/').pop().replace(/\.md$/, ''), text))
    .filter(Boolean)
    .map((e) => ({ ...e, picture: pictureUrl(e.image) })),
);
