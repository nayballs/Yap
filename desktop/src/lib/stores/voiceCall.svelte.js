// A Call in Chat, as a page sees it (chat/call.rs): its phase
// ("listening", "hearing", "thinking", "speaking", "muted", or "off"), the
// chat it's in, whether it's a Code chat's (Claude talks), and Mute.
// `yap-call` keeps it current; Start / End / Mute go to Rust. One store per
// window.
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { steadyWords, typeToward } from '../core/callWords.js';

export const voiceCall = $state({ phase: 'off', callId: 0, conversationId: null, code: false, muted: false, starting: false, enabled: true, said: '', hearing: '' });

let saidTimer = null;

// The live words: the newest partial as heard, what's steady of it (the target), and a frame loop
// typing `voiceCall.hearing` toward it, so words flow in rather than jump once a partial lands.
let heardRaw = '';
let hearTarget = '';
let hearFrame = 0;
let hearAt = 0;
let pauseTimer = null;
const reducedMotion = () => typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;

function clearHearing() {
  clearTimeout(pauseTimer);
  heardRaw = '';
  hearTarget = '';
  if (hearFrame) cancelAnimationFrame(hearFrame);
  hearFrame = 0;
  voiceCall.hearing = '';
}

function hearTick(now) {
  hearFrame = 0;
  voiceCall.hearing = typeToward(voiceCall.hearing, hearTarget, Math.min(100, now - (hearAt || now) || 16));
  hearAt = now;
  if (voiceCall.hearing !== hearTarget) hearFrame = requestAnimationFrame(hearTick);
}

function aim(target) {
  hearTarget = target;
  if (reducedMotion() || typeof requestAnimationFrame !== 'function') {
    voiceCall.hearing = hearTarget;
    return;
  }
  if (!hearFrame) {
    hearAt = 0;
    hearFrame = requestAnimationFrame(hearTick);
  }
}

// `settled`: the words as finally heard (a turn that ended, waiting for Claude or for the rest), shown whole.
// Otherwise a partial: its last word shows once the next agrees, or once you pause (no newer partial soon).
function heard(text, settled) {
  clearTimeout(pauseTimer);
  if (!text) return clearHearing();
  if (settled) {
    heardRaw = text;
    return aim(text.trim());
  }
  const steady = steadyWords(heardRaw, text) || hearTarget;
  heardRaw = text;
  pauseTimer = setTimeout(() => aim(text.trim().replace(/\.+$/, '')), 700);
  aim(steady);
}

let started = false;

function apply(ev) {
  if (!ev) return;
  voiceCall.phase = ev.phase || 'off';
  voiceCall.callId = ev.callId || 0;
  voiceCall.conversationId = ev.conversationId ?? null;
  voiceCall.code = !!ev.code;
  voiceCall.muted = !!ev.muted;
  if (voiceCall.phase === 'off') clearHearing();
}

export function initVoiceCall() {
  if (started) return;
  started = true;
  invoke('call_state').then(apply).catch(() => {});
  invoke('get_config')
    .then((c) => (voiceCall.enabled = c?.callButton !== false))
    .catch(() => {});
  listen('yap-call', (e) => apply(e.payload)).catch(() => {});
  // Your words as you say them (chat/call.rs `PARTIAL`), over the box until they're asked; "" clears.
  listen('yap-call-partial', (e) => {
    if (e.payload?.callId && voiceCall.callId && e.payload.callId !== voiceCall.callId) return;
    heard(String(e.payload?.text || ''), !!e.payload?.settled);
  }).catch(() => {});
  // Claude's line on a Code chat's call (chat/call/code.rs), shown over the box for a while.
  listen('yap-call-said', (e) => {
    // A line kept in the thread is shown there only, as the Claude app's (never twice); only a line that isn't
    // (Claude's "on it" as it passes a request on, "needs your OK on screen") shows over the box.
    if (e.payload?.keptIn != null) return;
    voiceCall.said = String(e.payload?.text || '');
    clearTimeout(saidTimer);
    saidTimer = setTimeout(() => (voiceCall.said = ''), Math.min(14000, 4000 + voiceCall.said.length * 60));
  }).catch(() => {});
  listen('yap-config-saved', () => {
    invoke('get_config')
      .then((c) => (voiceCall.enabled = c?.callButton !== false))
      .catch(() => {});
  }).catch(() => {});
}

/** On a call now (in any chat). */
export const onCall = () => voiceCall.phase !== 'off';

/** On a call in this chat: `conversationId` (null: the new chat on screen). */
export function callHere(conversationId) {
  if (voiceCall.phase === 'off') return false;
  return voiceCall.conversationId === null || voiceCall.conversationId === conversationId;
}

/**
 * The words in the message box while a call is on (the Claude app's:
 * "Listening..." and "Claude is speaking..."). Pure.
 */
export function callPlaceholder(phase, code) {
  switch (phase) {
    case 'speaking':
      return code ? 'Claude is speaking…' : 'Yap is speaking…';
    case 'thinking':
      return 'Thinking…';
    case 'muted':
      return 'Muted. Click the mic to talk again';
    default:
      return 'Listening…';
  }
}

export async function startCall(conversationId, code) {
  if (voiceCall.starting) return;
  voiceCall.starting = true;
  try {
    apply(await invoke('call_start', { conversationId: conversationId ?? null, code: !!code }));
  } finally {
    voiceCall.starting = false;
  }
}

export function endCall() {
  voiceCall.phase = 'off';
  voiceCall.said = '';
  return invoke('call_end').catch(() => {});
}

export async function muteCall(on) {
  apply(await invoke('call_mute', { on }));
}
