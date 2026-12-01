<script>
  // The snips waiting on the Yap bar (desktop/src-tauri/src/snip/tray.rs, 1 Dec 2026; the maintainer: "it queues
  // it into a little cool window with like an animation. And then you can continue taking screenshots of
  // different things and then it all goes into the chat"). Shift held as you let go of a snip puts the shot here
  // and the screen is live again: the snip shortcut takes the next, a fresh capture. Each one pops in as it lands
  // (drops in from above with a little overshoot; Motion off: no movement). Send to Chat puts them all in Chat's
  // box, in order (the next snip let go without Shift does too, with itself last); a shot's own ✕ drops it, the
  // tray's ✕ all of them (their files deleted). Nearest the pill but for the reading card, bar on or off.
  //
  // The whole card is a `data-region` (Rust makes the click-through window take clicks only over it); no
  // backdrop-filter, a 1–2 px shadow, as every card on the transparent bar window. The thumbnails are Rust's,
  // at exactly their device pixels (snip/thumbs.rs, chatImages.js `placed`).
  import { invoke } from '@tauri-apps/api/core';
  import { flip } from 'svelte/animate';
  import { backOut, cubicOut } from 'svelte/easing';
  import { motionMs } from '../core/appearance.js';
  import { placed } from '../views/chat/chatImages.js';

  /** `shots`: `[{ id, w, h }]` in order (bar::Status.snips); `hotkey`: the snip shortcut as said ("Win+Alt+S"). */
  let { shots = [], hotkey = '' } = $props();

  /** The newest this many show; "+N" says the rest. */
  const SHOWN = 6;
  /** Each thumbnail's frame, CSS px. */
  const TILE_W = 64;
  const TILE_H = 44;
  const ratio = typeof window !== 'undefined' ? window.devicePixelRatio || 1 : 1;

  const visible = $derived(shots.slice(-SHOWN));
  const more = $derived(Math.max(0, shots.length - SHOWN));
  const count = $derived(shots.length === 1 ? '1 screenshot' : `${shots.length} screenshots`);
  const next = $derived(hotkey ? `${hotkey} for the next` : 'Snip the next');

  const act = (action) =>
    invoke('bar_action', { action }).catch((e) => invoke('frontend_log', { msg: `bar: ${action} failed: ${e}` }).catch(() => {}));

  /** A shot landing: drops in from above, overshoots a touch and settles. */
  function pop(node, { duration }) {
    return {
      duration,
      css: (t) => {
        const e = backOut(t);
        return `transform: translateY(${(1 - e) * -18}px) scale(${0.35 + 0.65 * e}); opacity: ${Math.min(1, t * 2.5)}`;
      },
    };
  }
  /** A shot dropped: shrinks away. */
  function shrink(node, { duration }) {
    return { duration, css: (t) => `transform: scale(${0.6 + 0.4 * cubicOut(t)}); opacity: ${t}` };
  }
</script>

<div class="card" data-region="snips" role="region" aria-label="Screenshots waiting to go to Chat" data-testid="bar-snips" data-count={shots.length}>
  <div class="head">
    <span class="chip">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="6" cy="6" r="3" /><circle cx="6" cy="18" r="3" /><path d="M20 4 8.12 15.88M14.47 14.48 20 20M8.12 8.12 12 12" /></svg>
      Snips
    </span>
    {#key shots.length}
      <span class="count" role="status" aria-live="polite" data-testid="bar-snips-count">{count}</span>
    {/key}
    <button type="button" class="close" aria-label="Drop them all" title="Drop them all" data-testid="bar-snips-clear" onclick={() => act('snip-clear')}>
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6 6 18" /></svg>
    </button>
  </div>
  <div class="shots">
    {#if more}
      <span class="more" title={`${more} more`}>+{more}</span>
    {/if}
    {#each visible as shot, i (shot.id)}
      {@const p = placed(shot, { maxW: TILE_W, maxH: TILE_H, minW: TILE_W, minH: TILE_H, ratio })}
      <div
        class="shot"
        style={`width:${p.frame.w}px;height:${p.frame.h}px`}
        data-testid="bar-snip"
        data-id={shot.id}
        animate:flip={{ duration: motionMs(180), easing: cubicOut }}
        in:pop={{ duration: motionMs(420) }}
        out:shrink={{ duration: motionMs(150) }}
      >
        <img src={p.src} alt={`Screenshot ${more + i + 1}, ${shot.w} × ${shot.h}`} style={`left:${p.pic.x};top:${p.pic.y};width:${p.pic.w};height:${p.pic.h}`} draggable="false" />
        <span class="num" aria-hidden="true">{more + i + 1}</span>
        <button type="button" class="x" aria-label={`Drop screenshot ${more + i + 1}`} title="Drop this one" onclick={() => act(`snip-remove:${shot.id}`)}>
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" aria-hidden="true"><path d="M7 7l10 10M17 7 7 17" /></svg>
        </button>
      </div>
    {/each}
  </div>
  <div class="foot">
    <!-- (The snip's own hint and label say Shift adds another: here, the shortcut alone, which always fits.) -->
    <span class="hint" title="Let go of the next one with Shift held to add it here, or without Shift to send them all">{next}</span>
    <button type="button" class="cream" data-testid="bar-snips-send" onclick={() => act('snip-send')}>Send to Chat</button>
  </div>
</div>

<style>
  .card {
    position: relative;
    display: flex;
    flex-direction: column;
    width: 400px;
    box-sizing: border-box;
    padding: 14px 16px 14px;
    border-radius: 16px;
    background: var(--bar-surface);
    border: 1px solid var(--bar-border);
    box-shadow: var(--bar-shadow);
    color: var(--bar-text);
    pointer-events: auto;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 8px;
    padding-right: 28px;
  }
  /* The chip: amber, as every bar card's. */
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 8px;
    border-radius: 6px;
    background: var(--bar-chip);
    color: var(--bar-chip-text);
    font-size: 12px;
    font-weight: 550;
    line-height: 20px;
  }
  .chip svg {
    width: 12px;
    height: 12px;
  }
  .count {
    font-size: 15px;
    font-weight: 600;
    line-height: 20px;
    animation: bump 0.36s cubic-bezier(0.2, 0.9, 0.25, 1.3);
  }
  @keyframes bump {
    from {
      transform: scale(1.12);
    }
    to {
      transform: scale(1);
    }
  }
  .close {
    position: absolute;
    top: 12px;
    right: 12px;
    display: flex;
    width: 24px;
    height: 24px;
    align-items: center;
    justify-content: center;
    padding: 0;
    border: none;
    border-radius: 6px;
    background: none;
    color: var(--bar-text-soft);
    opacity: 0.45;
    cursor: pointer;
    transition:
      opacity 0.15s ease,
      background 0.15s ease;
  }
  .close:hover {
    opacity: 0.85;
    background: var(--bar-hover);
  }
  .close svg {
    width: 14px;
    height: 14px;
  }
  .shots {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 44px;
    margin-top: 12px;
  }
  .shot {
    position: relative;
    flex: none;
    border-radius: 8px;
    overflow: hidden;
    background: var(--bar-mark-tile);
    box-shadow: inset 0 0 0 1px var(--bar-border);
  }
  .shot img {
    position: absolute;
    display: block;
  }
  /* Its number in the order they'll go, small in the corner. */
  .num {
    position: absolute;
    left: 3px;
    bottom: 3px;
    min-width: 14px;
    padding: 0 3px;
    border-radius: 4px;
    background: var(--bar-tooltip);
    color: var(--bar-tooltip-key);
    font-size: 10px;
    font-weight: 650;
    line-height: 14px;
    text-align: center;
  }
  /* A shot's own ✕: on hovering it. */
  .x {
    position: absolute;
    top: 3px;
    right: 3px;
    display: flex;
    width: 18px;
    height: 18px;
    align-items: center;
    justify-content: center;
    padding: 0;
    border: none;
    border-radius: 5px;
    background: var(--bar-tooltip);
    color: var(--bar-tooltip-key);
    opacity: 0;
    cursor: pointer;
    transition: opacity 0.12s ease;
  }
  .shot:hover .x,
  .x:focus-visible {
    opacity: 1;
  }
  .x svg {
    width: 10px;
    height: 10px;
  }
  .more {
    flex: none;
    font-size: 13px;
    font-weight: 600;
    color: var(--bar-text-muted);
  }
  .foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-top: 12px;
  }
  .hint {
    font-size: 13px;
    line-height: 18px;
    color: var(--bar-text-muted);
    white-space: pre;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .cream {
    flex: none;
    padding: 6px 12px;
    border: none;
    border-radius: 8px;
    background: var(--bar-button);
    color: var(--bar-button-text);
    font: inherit;
    font-size: 15px;
    font-weight: 600;
    line-height: 20px;
    cursor: pointer;
    transition: background-color 0.4s cubic-bezier(0.2, 0.9, 0.25, 1.1);
  }
  .cream:hover {
    background: var(--bar-button-hover);
  }
</style>
