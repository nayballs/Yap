<script>
  // **An agent's mark** (28 Dec 2026, in place of Yap's pixel crew): one glyph for where a row of the Agent panel
  // stands, as the Threads panel and Claude's own app draw it: ✻ working (a slow pulse, still under reduced motion or
  // while it can't be seen: `[data-paused='true']` above it), ! needs you, ✓ done, ■ stopped, ✕ didn't finish,
  // ○ queued, – a plan nobody went ahead with. One `role="img"` with its label ("Working, Auto mode").
  /** `pose`: core/agentPanel.js `poseOf`; `label`: what it says aloud; `size`: 1, or smaller in a compact row. */
  let { pose = 'working', label = '', testid = '', size = 1 } = $props();

  const GLYPHS = { working: '✻', needs: '!', done: '✓', stopped: '■', failed: '✕', queued: '○', unused: '–' };
  const glyph = $derived(GLYPHS[pose] ?? GLYPHS.working);
</script>

<span class="amark" role="img" aria-label={label || null} data-testid={testid || null} data-pose={pose} style:--amark-size={size}>{glyph}</span>

<style>
  .amark {
    display: inline-flex;
    flex: none;
    align-items: center;
    justify-content: center;
    width: calc(18px * var(--amark-size, 1));
    height: calc(18px * var(--amark-size, 1));
    font-size: calc(14px * var(--amark-size, 1));
    font-weight: 600;
    line-height: 1;
    color: var(--yap-paper-muted);
  }
  .amark[data-pose='working'] {
    color: var(--yap-primary);
    animation: amark-pulse 1.2s ease-in-out infinite;
  }
  .amark[data-pose='needs'] {
    color: var(--yap-warning);
  }
  .amark[data-pose='done'] {
    color: var(--yap-success);
  }
  .amark[data-pose='failed'] {
    color: var(--yap-danger);
  }
  .amark[data-pose='stopped'] {
    font-size: calc(9px * var(--amark-size, 1));
  }
  :global([data-paused='true']) .amark {
    animation-play-state: paused;
  }
  @keyframes amark-pulse {
    50% {
      opacity: 0.35;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .amark[data-pose='working'] {
      animation: none;
    }
  }
</style>
