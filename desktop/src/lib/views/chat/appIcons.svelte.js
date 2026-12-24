// **The logo of an app Yap opened, on its answer** (24 Dec 2026): "open
// ChatGPT" in Chat answers "Opening ChatGPT." with ChatGPT's own icon in
// the bubble, and the step "Opened ChatGPT" has it too. The answer's steps
// say which apps (`openedApps`, chatSteps.js); the icons are the ones
// Explorer draws, from Yap's app index (`apps_icons_by_name`, apps.rs),
// asked for once per name and kept for the run. A name with no icon (or no
// app: the index changed) shows nothing.
import { invoke } from '@tauri-apps/api/core';

/** `{ name: data URL }`: the icons found so far. */
export const appIcons = $state({});

const asked = new Set();
let waiting = [];
let timer = null;

/** Ask for these apps' icons (once each; several answers' at once in one call). */
export function wantAppIcons(names) {
  for (const n of names ?? []) {
    if (!n || asked.has(n)) continue;
    asked.add(n);
    waiting.push(n);
  }
  if (!waiting.length || timer) return;
  timer = setTimeout(() => {
    const names = waiting;
    waiting = [];
    timer = null;
    invoke('apps_icons_by_name', { names })
      .then((got) => {
        if (got && typeof got === 'object') for (const [n, url] of Object.entries(got)) if (typeof url === 'string' && url.startsWith('data:image/')) appIcons[n] = url;
      })
      .catch(() => {});
  }, 0);
}
