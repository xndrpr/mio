<script lang="ts">
  import type { MetaPreview } from "$lib/cinemeta";

  let { item, width = 0, rank }: { item: MetaPreview; width?: number; rank?: number } = $props();
  let failed = $state(false);

  const meta = $derived(
    [item.genres?.[0], item.releaseInfo ?? item.year].filter(Boolean).join(" · "),
  );
</script>

<a class="card" class:ranked={rank !== undefined} href="/title/{item.type}/{item.id}" style={width ? `flex: 0 0 ${width}px` : ""}>
  {#if rank !== undefined}<span class="rank" aria-hidden="true">{rank}</span>{/if}
  <span class="stack">
    <span class="poster">
      {#if item.poster && !failed}
        <img src={item.poster} alt="" loading="lazy" onerror={() => (failed = true)} />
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
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.5);
    transition: transform 0.2s ease, box-shadow 0.2s ease;
  }
  .card:hover .poster,
  .card:focus-visible .poster {
    transform: translateY(-4px);
    box-shadow: 0 0 0 2px rgba(255, 255, 255, 0.85), 0 16px 36px rgba(0, 0, 0, 0.6);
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
    flex: 0 0 64px;
    margin-bottom: 44px;
    font-weight: 800;
    font-size: 120px;
    line-height: 0.8;
    letter-spacing: -0.08em;
    color: #1c1c1e;
    -webkit-text-stroke: 2px #636366;
    text-align: right;
  }
</style>
