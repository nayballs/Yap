// The in-page hotkey fallback: when one of Yap's own windows has the focus,
// the global low-level hook never sees the hotkey (WebView2 front-runs the
// hook chain; log-proven 2026-07-05). The page gets the keydown normally,
// so drive the pipeline directly — combo-aware via lib/core/hotkeys.js, matching
// the Rust hook's semantics. Settings runs it for the main window's whole
// life (it's always mounted); it stands down while a shortcut is being
// picked (settings/hotkeys.svelte.js).
//
// The meeting shortcut (Win+Alt+M) goes first: a combo is more specific than
// a bare dictation key; then the Voice Assistant's shortcut, Ask about the
// selection (with what this page has selected), Read aloud, Snip to Chat,
// Copy last, Quick note and the language shortcuts (My languages), then Chat's
// own side question (Ctrl+;, stores/sideQuestionKey.js). Down and up go to
// `dictation_key` / `assistant_key` / `ask_selection_key` / `language_key`, the hook's own paths:
// the recording mode (and push-to-talk's tap / double-tap) is Rust's to
// decide. A mouse button on Dictate (a side button) goes the same way.
import { invoke } from '@tauri-apps/api/core';
import {
  actionMatchesKeydown as downOn,
  actionMatchesKeyup as upOn,
  actionMatchesMouse,
  hotkeyMatchesKeydown,
  hotkeyMatchesKeyup,
} from '../core/hotkeys.js';
import { askSelectionKey, readPageSelection } from '../stores/speech.svelte.js';
import { hotkeyCapture } from './hotkeys.svelte.js';
import { languageShortcuts } from './languages.svelte.js';
import { sideQuestionKey } from '../stores/sideQuestionKey.js';

/** Call while the component initialises; `getCfg()` = Settings' config copy (or null). */
export function followHotkeyFallback(getCfg) {
  function onKeyDown(e) {
    // (Not while a shortcut is being picked: settings/hotkeys.svelte.js.)
    if (hotkeyCapture.on || e.repeat) return;
    const cfg = getCfg();
    if (downOn(e, cfg, 'meetingHotkey')) {
      e.preventDefault();
      e.stopPropagation();
      invoke('meeting_shortcut', { origin: 'settings' }).catch(() => {});
      return;
    }
    if (downOn(e, cfg, 'assistantHotkey')) {
      e.preventDefault();
      e.stopPropagation();
      invoke('assistant_key', { pressed: true }).catch(() => {});
      return;
    }
    // Ask about the selection (chat/assistant/selected.rs): what's selected
    // on this page, then a question about it.
    if (downOn(e, cfg, 'askHotkey')) {
      e.preventDefault();
      e.stopPropagation();
      askSelectionKey(true);
      return;
    }
    // Read aloud: what's selected on this page (voice/read_aloud.rs).
    if (downOn(e, cfg, 'readHotkey')) {
      e.preventDefault();
      e.stopPropagation();
      readPageSelection();
      return;
    }
    // Snip to Chat (snip.rs): Yap's own windows leave the shot.
    if (downOn(e, cfg, 'snipHotkey')) {
      e.preventDefault();
      e.stopPropagation();
      invoke('snip_start', { origin: 'shortcut' }).catch(() => {});
      return;
    }
    // Record the screen (recording.rs): choose what, or stop the one under way.
    if (downOn(e, cfg, 'recordHotkey')) {
      e.preventDefault();
      e.stopPropagation();
      invoke('record_start', { origin: 'shortcut' }).catch(() => {});
      return;
    }
    // Copy last transcript (pasting/last.rs): onto the clipboard here too.
    // (Paste last has no fallback: it pastes into another app, as "Use
    // what I said" and the transforms do.)
    if (downOn(e, cfg, 'copyLastHotkey')) {
      e.preventDefault();
      e.stopPropagation();
      invoke('copy_last_transcript').catch(() => {});
      return;
    }
    // Quick note (notes/quick_note/key.rs): its window comes up in front;
    // held, a dictation into it (the release comes here or to the quick note).
    if (downOn(e, cfg, 'quickNoteHotkey')) {
      e.preventDefault();
      e.stopPropagation();
      invoke('quick_note_key', { pressed: true }).catch(() => {});
      return;
    }
    // A language shortcut (My languages, dictation/languages.rs): a dictation in its
    // language, down and up as the dictation key's.
    const lang = languageShortcuts(cfg).find((s) => hotkeyMatchesKeydown(e, s.hotkey));
    if (lang) {
      e.preventDefault();
      e.stopPropagation();
      invoke('language_key', { id: lang.id, pressed: true }).catch(() => {});
      return;
    }
    if (downOn(e, cfg, 'hotkey')) {
      e.preventDefault();
      e.stopPropagation();
      invoke('dictation_key', { pressed: true }).catch(() => {});
      return;
    }
    // Chat's side question (Ctrl+;, chat/side.rs), after every shortcut of the
    // person's own: Chat, while it's on screen, takes it (stores/sideQuestionKey.js).
    if (sideQuestionKey(e)) {
      e.preventDefault();
      e.stopPropagation();
    }
  }
  function onKeyUp(e) {
    if (hotkeyCapture.on) return;
    const cfg = getCfg();
    // The quick note's key has a hold of its own (quick_note/key.rs); the
    // others below share the dictation's. A key coming up can end both (a
    // modifier in each): each hears it, or push-to-talk keeps recording
    // after its key is let go.
    if (upOn(e, cfg, 'quickNoteHotkey')) {
      e.preventDefault();
      invoke('quick_note_key', { pressed: false }).catch(() => {});
    }
    if (upOn(e, cfg, 'assistantHotkey')) {
      e.preventDefault();
      invoke('assistant_key', { pressed: false }).catch(() => {});
      return;
    }
    if (upOn(e, cfg, 'askHotkey')) {
      e.preventDefault();
      askSelectionKey(false);
      return;
    }
    const lang = languageShortcuts(cfg).find((s) => hotkeyMatchesKeyup(e, s.hotkey));
    if (lang) {
      e.preventDefault();
      invoke('language_key', { id: lang.id, pressed: false }).catch(() => {});
      return;
    }
    if (!upOn(e, cfg, 'hotkey')) return;
    e.preventDefault();
    invoke('dictation_key', { pressed: false }).catch(() => {});
  }
  // A mouse button on Dictate (a side button: Settings → Shortcuts' side
  // buttons, dictation/side_buttons.rs), down and up as the key's, in case
  // the hook doesn't hear it while this window has the focus as it doesn't
  // hear keys. (When the hook hears it, it swallows it: the page never does.)
  // Its release isn't let go back in the page either.
  function onMouse(e) {
    if (hotkeyCapture.on || !actionMatchesMouse(e, getCfg(), 'hotkey')) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.type === 'mousedown' || e.type === 'mouseup') {
      invoke('dictation_key', { pressed: e.type === 'mousedown' }).catch(() => {});
    }
  }
  // A page beside the chat has the focus (its own webview, Rust's:
  // chat/pages/view.rs): its function keys and Ctrl / Alt combos come here
  // from WebView2 (`yap-page-key`, the page itself never talks to Yap), as
  // this page's own keydown and keyup, so the shortcuts still work.
  function onPageKey(p) {
    if (!p || !Number.isFinite(p.vk)) return;
    const e = new KeyboardEvent(p.down ? 'keydown' : 'keyup', {
      bubbles: true,
      cancelable: true,
      repeat: !!p.repeat,
      ctrlKey: !!p.ctrl,
      altKey: !!p.alt,
      shiftKey: !!p.shift,
      metaKey: !!p.meta,
    });
    Object.defineProperty(e, 'keyCode', { get: () => p.vk });
    Object.defineProperty(e, 'which', { get: () => p.vk });
    window.dispatchEvent(e);
  }
  $effect(() => {
    window.addEventListener('keydown', onKeyDown, true);
    window.addEventListener('keyup', onKeyUp, true);
    window.addEventListener('mousedown', onMouse, true);
    window.addEventListener('mouseup', onMouse, true);
    window.addEventListener('auxclick', onMouse, true);
    let unPage = null;
    let gone = false;
    if ('__TAURI_INTERNALS__' in window) {
      import('@tauri-apps/api/event')
        .then(({ listen }) => listen('yap-page-key', (ev) => onPageKey(ev.payload)))
        .then((u) => (gone ? u() : (unPage = u)))
        .catch(() => {});
    }
    return () => {
      gone = true;
      unPage?.();
      window.removeEventListener('keydown', onKeyDown, true);
      window.removeEventListener('keyup', onKeyUp, true);
      window.removeEventListener('mousedown', onMouse, true);
      window.removeEventListener('mouseup', onMouse, true);
      window.removeEventListener('auxclick', onMouse, true);
    };
  });
}
