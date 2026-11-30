<script lang="ts">
  import type { Snippet } from "svelte";

  let {
    title,
    note,
    seeAll,
    children,
  }: { title: string; note?: string; seeAll?: string; children: Snippet } = $props();

  let scroller: HTMLDivElement;
  let canLeft = $state(false);
  let canRight = $state(true);

  function update() {
    if (!scroller) return;
    canLeft = scroller.scrollLeft > 4;
    canRight = scroller.scrollLeft + scroller.clientWidth < scroller.scrollWidth - 4;
  }
  function page(dir: number) {
    scroller.scrollBy({ left: dir * scroller.clientWidth * 0.85, behavior: "smooth" });
  }
</script>

<section>
  <div class="head">
    <h2>{title}</h2>
    {#if note}<span class="note">{note}</span>{/if}
    <div style="flex: 1"></div>
    {#if seeAll}<a href={seeAll} class="see-all">See All</a>{/if}
  </div>
  <div class="wrap">
    <div class="scroller stagger" bind:this={scroller} onscroll={update}>
      {@render children()}
    </div>
    {#if canLeft}
      <button class="arrow left" aria-label="Scroll left" onclick={() => page(-1)}>
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M15 18l-6-6 6-6" /></svg>
      </button>
    {/if}
    {#if canRight}
      <button class="arrow right" aria-label="Scroll right" onclick={() => page(1)}>
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9 6l6 6-6 6" /></svg>
      </button>
    {/if}
  </div>
</section>

<style>
  section {
    padding: 44px 0 0 48px;
  }
  .head {
    display: flex;
    align-items: baseline;
    gap: 10px;
    padding-right: 48px;
  }
  h2 {
    margin: 0;
    font-size: 22px;
    font-weight: 700;
    letter-spacing: -0.02em;
  }
  .note,
  .see-all {
    color: var(--text-2);
    font-size: 15px;
  }
  .see-all {
    font-weight: 500;
  }
  .see-all:hover {
    color: var(--text);
  }
  .wrap {
    position: relative;
  }
  .scroller {
    display: flex;
    gap: 20px;
    margin-top: 14px;
    overflow-x: auto;
    padding: 6px 48px 14px 2px;
    scrollbar-width: none;
    scroll-snap-type: x proximity;
  }
  .scroller::-webkit-scrollbar {
    display: none;
  }
  .scroller > :global(*) {
    scroll-snap-align: start;
  }
  .arrow {
    position: absolute;
    top: calc(50% - 38px);
    width: 44px;
    height: 44px;
    border-radius: 22px;
    border: 1px solid var(--line);
    background: var(--glass-strong);
    backdrop-filter: var(--blur);
    -webkit-backdrop-filter: var(--blur);
    display: flex;
    align-items: center;
    justify-content: center;
    opacity: 0;
    transition: opacity 0.2s;
  }
  .wrap:hover .arrow {
    opacity: 1;
  }
  .arrow.left {
    left: -26px;
  }
  .arrow.right {
    right: 22px;
  }
</style>
