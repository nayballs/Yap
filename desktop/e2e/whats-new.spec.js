// What's new (10 Dec 2026, views/help/WhatsNew.svelte, core/patchNotes.js,
// stores/patchNotes.svelte.js): this version's patch notes, the entries
// bundled with the app (lib/whatsNew/entries/) grouped by day, each New,
// Improved or Fixed, a picture where it has one, the release's waveform
// across the top. From Help with every entry; by itself after an update
// restart with what this PC hasn't seen; and when there's nothing new, the
// "Updated to X" toast whose What's new opens it.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { test, expect, setConfig } from './support/fixtures.js';
import { parseEntry, sortEntries, since, byDay, counts, versionParts, waveBars, newestPr, KINDS } from '../src/lib/core/patchNotes.js';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const ENTRIES = path.join(HERE, '..', 'src', 'lib', 'whatsNew', 'entries');
const PICTURES = path.join(HERE, '..', 'src', 'assets', 'whats-new');
const bundled = sortEntries(
  fs
    .readdirSync(ENTRIES)
    .filter((f) => f.endsWith('.md'))
    .map((f) => parseEntry(f.replace(/\.md$/, ''), fs.readFileSync(path.join(ENTRIES, f), 'utf8'))),
);

const notes = (main) => main.getByRole('dialog', { name: "What's new in Yap" });
const entriesIn = (main) => notes(main).getByTestId('patch-entry');
const SEEN = 'yap.patchNotes.seenPr';

test('every bundled entry is whole: a title, a kind, a day, its pull request, its picture there', () => {
  expect(bundled.length).toBeGreaterThan(0);
  for (const e of bundled) {
    expect(e, 'a title and a known kind').not.toBeNull();
    expect(e.date).toMatch(/^\d{4}-\d{2}-\d{2}$/);
    expect(e.pr).toBeGreaterThan(0);
    expect(e.body.length).toBeGreaterThan(20);
    if (e.image) expect(fs.existsSync(path.join(PICTURES, e.image)), e.image).toBe(true);
  }
});

test('core/patchNotes.js: entries read, sorted, counted and grouped; the version and its waveform', () => {
  const a = parseEntry('a', '---\npr: 12\ndate: 2026-12-09\nkind: fixed\ntitle: A fix\n---\nIt works now.');
  expect(a).toEqual({ id: 'a', pr: 12, date: '2026-12-09', kind: 'fixed', title: 'A fix', image: '', caption: '', body: 'It works now.' });
  expect(parseEntry('b', '---\npr: 13\nkind: shiny\ntitle: Odd\n---\n')).toBeNull();
  expect(parseEntry('c', 'no front matter')).toBeNull();
  const b = { ...a, id: 'b', pr: 14, date: '2026-12-10', kind: 'new' };
  const c = { ...a, id: 'c', pr: 13, date: '2026-12-10', kind: 'new' };
  expect(sortEntries([a, c, b]).map((e) => e.id)).toEqual(['b', 'c', 'a']);
  expect(since([a, b, c], 12).map((e) => e.id)).toEqual(['b', 'c']);
  expect(since([a, b], null)).toHaveLength(2);
  expect(newestPr([a, b, c])).toBe(14);
  expect(byDay([a, b, c]).map((d) => [d.date, d.entries.length])).toEqual([['2026-12-10', 2], ['2026-12-09', 1]]);
  expect(counts([a, b, c])).toEqual({ new: 2, improved: 0, fixed: 1 });
  expect(KINDS.map((k) => k.label)).toEqual(['New', 'Improved', 'Fixed']);
  expect(versionParts('0.2.1-nightly.193')).toEqual({ number: '0.2.1', build: 'Nightly build 193' });
  expect(versionParts('0.3.0')).toEqual({ number: '0.3.0', build: 'Stable release' });
  // The release's own shape: the same version the same bars, another version others, every bar in range.
  const w = waveBars('0.2.1-nightly.193');
  expect(w).toHaveLength(56);
  expect(waveBars('0.2.1-nightly.193')).toEqual(w);
  expect(waveBars('0.2.1-nightly.194')).not.toEqual(w);
  expect(w.every((h) => h >= 0.12 && h <= 1)).toBe(true);
});

test("Help → What's new: this version's patch notes, by day and kind, a picture, the filters, Got it", async ({ yap, main, shot }) => {
  await main.evaluate((k) => localStorage.removeItem(k), SEEN);
  await main.getByRole('button', { name: 'Help', exact: true }).click();
  await main.getByRole('menu', { name: 'Help' }).getByRole('menuitem', { name: "What's new" }).click();
  const dialog = notes(main);
  await expect(dialog).toBeVisible();
  await expect(dialog).toBeFocused();
  // The hero: the version, as numbers, and its waveform.
  const version = (await yap.invoke('update_status')).currentVersion;
  await expect(dialog.getByTestId('patch-hero').locator('.num')).toHaveText(versionParts(version).number);
  await expect(dialog.getByTestId('patch-hero').locator('.wave rect')).toHaveCount(56);
  // Every entry, newest day first, each with its kind.
  await expect(entriesIn(main)).toHaveCount(bundled.length);
  await expect(entriesIn(main).locator('h4')).toHaveText(bundled.map((e) => e.title));
  await expect(dialog.locator('section.day h3').first()).not.toHaveText('');
  // A picture, loaded from the app itself.
  const withPicture = bundled.find((e) => e.image);
  const img = entriesIn(main).filter({ hasText: withPicture.title }).locator('img');
  await expect(img).toBeVisible();
  // (Pictures load as they come into view, `loading="lazy"`: newer entries have pushed this one down the list.)
  await img.scrollIntoViewIfNeeded();
  await expect.poll(() => img.evaluate((el) => el.naturalWidth)).toBeGreaterThan(100);
  await expect(dialog.locator('figcaption')).toHaveText([withPicture.caption]);
  // (The waveform's rise over.)
  await main.waitForTimeout(800);
  await shot(main, '01-whats-new-light');
  // Fixed only, then all again.
  await dialog.getByRole('button', { name: /^Fixed/ }).click();
  await expect(entriesIn(main)).toHaveCount(bundled.filter((e) => e.kind === 'fixed').length);
  await expect(entriesIn(main).first()).toHaveAttribute('data-kind', 'fixed');
  await dialog.getByRole('button', { name: /^All/ }).click();
  await expect(entriesIn(main)).toHaveCount(bundled.length);
  // Dark too.
  await setConfig(yap, main, { theme: 'dark' });
  await expect.poll(() => main.evaluate(() => document.documentElement.dataset.yapTheme)).toBe('dark');
  await main.waitForTimeout(400);
  await shot(main, '02-whats-new-dark');
  await setConfig(yap, main, { theme: 'light' });
  // Every change on GitHub; Got it closes it, all of it now seen.
  await dialog.getByRole('button', { name: 'Every change on GitHub' }).click();
  await expect.poll(() => yap.invoke('e2e_opened_urls')).toContainEqual(expect.stringContaining('github.com/nayballs/Yap/releases'));
  await dialog.getByRole('button', { name: 'Got it' }).click();
  await expect(dialog).toBeHidden();
  expect(await main.evaluate((k) => localStorage.getItem(k), SEEN)).toBe(String(newestPr(bundled)));
});

test('after an update restart it opens by itself with what this PC hasn’t seen; nothing new: the toast, whose What’s new opens it', async ({ yap, main, shot }) => {
  // Seen up to the oldest entry's pull request: the rest are new.
  const oldest = Math.min(...bundled.map((e) => e.pr));
  const fresh = bundled.filter((e) => e.pr > oldest);
  await main.evaluate(([k, v]) => localStorage.setItem(k, v), [SEEN, String(oldest)]);
  await yap.invoke('e2e_update_updated_from', { from: '0.2.0' });
  const dialog = notes(main);
  await expect(dialog).toBeVisible({ timeout: 10_000 });
  await expect(entriesIn(main)).toHaveCount(fresh.length);
  await expect(entriesIn(main).locator('h4')).toHaveText(fresh.map((e) => e.title));
  await shot(main, '03-after-an-update');
  // Esc closes it; it's all seen now.
  await main.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  expect(await main.evaluate((k) => localStorage.getItem(k), SEEN)).toBe(String(newestPr(bundled)));

  // The next update with nothing new written up: "Updated to X", its What's new the screen with everything.
  await main.reload();
  await expect(main.locator('main.view')).toBeVisible({ timeout: 20_000 });
  await yap.invoke('e2e_update_updated_from', { from: '0.2.0' });
  const updated = main.getByRole('status').filter({ hasText: 'Updated to' });
  await expect(updated).toBeVisible({ timeout: 10_000 });
  await expect(dialog).toBeHidden();
  await updated.getByRole('button', { name: "What's new" }).click();
  await expect(dialog).toBeVisible();
  await expect(entriesIn(main)).toHaveCount(bundled.length);
  await dialog.getByRole('button', { name: 'Got it' }).click();
  await expect(dialog).toBeHidden();
});
