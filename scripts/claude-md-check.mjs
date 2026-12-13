// CLAUDE.md is read by every Claude session in this repo before it does
// anything, so it stays an index: a line per module, the detail in
// docs/architecture/. It crept back from 48 KB to 80 KB in five weeks after
// the 8 Nov 2026 trim (each change adding a little to its line), so CI checks
// it: past MAX_BYTES, or a list line whose visible text (link targets left
// out) is over MAX_LINE characters, fails. Shorten it; don't raise the limits.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const MAX_BYTES = 40_000;
export const MAX_LINE = 300;

/** The problems with a CLAUDE.md's text, empty when it's fine. */
export function check(text) {
  const lf = text.replace(/\r\n/g, '\n');
  const problems = [];
  const bytes = Buffer.byteLength(lf, 'utf8');
  if (bytes > MAX_BYTES) {
    problems.push(`CLAUDE.md is ${bytes} bytes, over ${MAX_BYTES}: move detail to docs/architecture/`);
  }
  let fenced = false;
  lf.split('\n').forEach((line, i) => {
    if (line.startsWith('```')) fenced = !fenced;
    if (fenced || !line.startsWith('- ')) return;
    const shown = line.replace(/\]\([^)]*\)/g, ']');
    if (shown.length > MAX_LINE) {
      problems.push(`CLAUDE.md:${i + 1} is ${shown.length} characters, over ${MAX_LINE}: one line, at most one or two facts`);
    }
  });
  return problems;
}

const main = process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (main) {
  const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
  const text = fs.readFileSync(path.join(root, 'CLAUDE.md'), 'utf8');
  const problems = check(text);
  for (const p of problems) console.error(p);
  if (problems.length) process.exit(1);
  console.log(`CLAUDE.md: ${Buffer.byteLength(text.replace(/\r\n/g, '\n'), 'utf8')} of ${MAX_BYTES} bytes, every list line under ${MAX_LINE} characters`);
}
