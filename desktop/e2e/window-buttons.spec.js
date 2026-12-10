// The title bar's window buttons (views/ControlPanel.svelte, 10 Dec 2026: the
// maintainer saw Minimise "got its own little square box"): the window went
// while the pointer was on the button, so the page never saw it leave and the
// hover's background stayed when the window came back. Now a window button's
// click leaves no hover behind; the pointer moving again brings hover back.
import { test, expect } from './support/fixtures.js';

const minimise = (main) => main.locator('.winbtns').getByRole('button', { name: 'Minimize', exact: true });
const background = (loc) => loc.evaluate((el) => getComputedStyle(el).backgroundColor);
const NONE = 'rgba(0, 0, 0, 0)';

test('minimised and back: no hover box left on Minimize, and hover still works after', async ({ yap, main }) => {
  const button = minimise(main);
  await expect(button).toBeVisible();
  await button.hover();
  await expect.poll(() => background(button)).not.toBe(NONE);
  await button.click();
  // Back, as the taskbar brings it (the pointer still where it was, on the button).
  await yap.invoke('open_settings');
  await expect.poll(() => main.evaluate(() => document.visibilityState)).toBe('visible');
  await main.waitForTimeout(400);
  expect(await background(button)).toBe(NONE);
  // The pointer moves: hover is back as ever.
  await main.mouse.move(400, 400);
  await button.hover();
  await expect.poll(() => background(button)).not.toBe(NONE);
  await main.mouse.move(400, 400);
});
