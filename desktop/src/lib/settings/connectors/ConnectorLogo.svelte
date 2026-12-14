<script>
  // A connector's mark (catalog.js): the vendor's on a light tile, or its
  // initial on a coloured tile. Decorative: the name is always beside it.
  //
  // `bare` (14 Dec 2026, a list's rows: a Code chat's summary, the + menu):
  // the mark drawn at the full size with no tile, as the Claude app lists its
  // connectors; a one-colour dark mark (GitHub's) in the text's colour, so it
  // shows in the dark theme; with no mark, the initial on a quiet square. A
  // small tile left a list's marks a speck on a white dot ("the ICONs
  // themselves look low quality").
  import { logoUrl, initialOf, tileOf, isMonoLogo } from './catalog.js';

  let { logo = null, name = '', color = null, size = 36, bare = false } = $props();
  const url = $derived(logoUrl(logo));
  const mono = $derived(bare && !!url && isMonoLogo(logo));
</script>

{#if bare}
  <span class="tile bare" class:mark={!!url} class:ini-sq={!url} style:width="{size}px" style:height="{size}px" aria-hidden="true">
    {#if mono}
      <span class="monomark" style:mask-image={`url("${url}")`}></span>
    {:else if url}
      <img src={url} alt="" width={size} height={size} />
    {:else}
      <span class="ini quiet" style:font-size="{Math.round(size * 0.62)}px">{initialOf(name)}</span>
    {/if}
  </span>
{:else}
  <span class="tile" class:mark={!!url} style:width="{size}px" style:height="{size}px" style:--tile={url ? null : tileOf(name, color)} aria-hidden="true">
    {#if url}
      <img src={url} alt="" style:width="{Math.round(size * 0.56)}px" style:height="{Math.round(size * 0.56)}px" />
    {:else}
      <span class="ini" style:font-size="{Math.round(size * 0.44)}px">{initialOf(name)}</span>
    {/if}
  </span>
{/if}

<style>
  .tile {
    flex: 0 0 auto;
    display: inline-grid;
    place-items: center;
    box-sizing: border-box;
    border-radius: 9px;
    background: var(--tile);
  }
  /* A vendor's mark: a light tile in both themes (the marks are dark), as the
     AI apps' logos are. */
  .tile.mark {
    background: var(--yap-mark-tile);
    border: 1px solid var(--yap-border-subtle);
  }
  .ini {
    color: #fff;
    font-weight: 700;
    line-height: 1;
  }
  /* Bare: the mark itself, the whole box. */
  .tile.bare,
  .tile.bare.mark {
    border: none;
    border-radius: 4px;
    background: none;
  }
  .tile.bare img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: contain;
  }
  .monomark {
    display: block;
    width: 100%;
    height: 100%;
    background: var(--yap-paper-ink);
    mask-repeat: no-repeat;
    mask-position: center;
    mask-size: contain;
  }
  .tile.bare.ini-sq {
    background: var(--yap-paper-s2);
  }
  .ini.quiet {
    color: var(--yap-paper-text-2);
    font-weight: 600;
  }
</style>
