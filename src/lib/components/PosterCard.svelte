<script lang="ts">
  import type { MetaPreview } from "$lib/cinemeta";
  import { fade } from "$lib/fade";

  let { item, width = 0, rank }: { item: MetaPreview; width?: number; rank?: number } = $props();
  let failed = $state(false);

  const meta = $derived(
    [item.genres?.[0], item.releaseInfo ?? item.year].filter(Boolean).join(" · "),
  );
</script>

<a class="card" class:ranked={rank !== undefined} href="/title/{item.type}/{item.id}" style={width ? `flex: 0 0 ${width}px` : ""}>
  {#if rank !== undefined}
    <!-- SVG so the outline is painted *under* the fill: system-font digits have overlapping
         contours, and a CSS text-stroke would draw those inner lines (the "star" in 2, 6, 9). -->
    <svg class="rank" viewBox="0 0 {rank >= 10 ? 128 : 72} 100" aria-hidden="true">
      <text x="100%" y="92" text-anchor="end" paint-order="stroke" stroke="var(--text-3)" stroke-width="4" stroke-linejoin="round" fill="var(--surface)">{rank}</text>
    </svg>
  {/if}
  <span class="stack">
    <span class="poster lift">
      {#if item.poster && !failed}
        <img src={item.poster} alt="" loading="lazy" use:fade onerror={() => (failed = true)} />
      {:else}
        <span class="fallback">{item.name}</span>
      {/if}
    </span>
    <span class="name">{item.name}</span>
    {#if meta}<span class="meta">{meta}</span>{/if}
  </span>
</a>

<style>
  .card {
    display: flex;
    align-items: flex-end;
    gap: 4px;
    min-width: 0;
  }
  .stack {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .poster {
    position: relative;
    display: block;
    aspect-ratio: 2 / 3;
    border-radius: 12px;
    overflow: hidden;
    background: var(--surface-2);
  }
  .card:focus-visible {
    outline: none;
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .fallback {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: flex-end;
    padding: 14px;
    font-weight: 800;
    font-size: 20px;
    line-height: 1.05;
    letter-spacing: -0.03em;
    background: linear-gradient(160deg, #3a3a3c, #1c1c1e);
  }
  .name {
    margin-top: 6px;
    font-size: 15px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .meta {
    font-size: 13px;
    color: var(--text-2);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .rank {
    flex: 0 0 auto;
    height: 118px;
    margin-bottom: 44px;
    overflow: visible;
  }
  .rank text {
    font-family: -apple-system, BlinkMacSystemFont, system-ui, sans-serif;
    font-weight: 800;
    font-size: 124px;
    letter-spacing: -0.08em;
  }
</style>
