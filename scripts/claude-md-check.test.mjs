import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { check, MAX_BYTES, MAX_LINE } from './claude-md-check.mjs';

test('the real CLAUDE.md passes', () => {
  assert.deepEqual(check(fs.readFileSync(new URL('../CLAUDE.md', import.meta.url), 'utf8')), []);
});

test('a file past the limit fails', () => {
  const problems = check('x'.repeat(MAX_BYTES + 1));
  assert.equal(problems.length, 1);
  assert.match(problems[0], /bytes, over/);
});

test('CRLF line ends are not counted', () => {
  assert.deepEqual(check('a\r\n'.repeat(MAX_BYTES / 2 - 10)), []);
});

test('a long list line fails, with its line number', () => {
  const problems = check(`# t\n\n- ${'w'.repeat(MAX_LINE)}\n`);
  assert.equal(problems.length, 1);
  assert.match(problems[0], /^CLAUDE\.md:3 /);
});

test("a link's target is not counted, nor a code block's lines", () => {
  const link = `- [a](${'u'.repeat(MAX_LINE)}) ok`;
  assert.deepEqual(check(link), []);
  assert.deepEqual(check(`\`\`\`\n- ${'w'.repeat(MAX_LINE)}\n\`\`\`\n`), []);
});
