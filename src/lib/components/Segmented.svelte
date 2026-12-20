<script lang="ts" generics="T extends string | number">
  import { untrack } from "svelte";
  /**
   * Segmented control / chip row with a white indicator that slides to the active item.
   * variant: "glass" (nav bar), "solid" (filled track), "chips" (bare row, can wrap or scroll).
   */
  interface Item {
    value: T;
    label: string;
    href?: string;
  }

  let {
    items,
    value,
    onchange,
    variant = "solid",
    size = "md",
    label,
    scroll = false,
  }: {
    items: Item[];
    value: T | undefined;
    onchange?: (v: T) => void;
    variant?: "glass" | "solid" | "chips";
    size?: "sm" | "md";
    label?: string;
    scroll?: boolean;
  } = $props();

  let root = $state<HTMLElement>();
  let ind = $state({ x: 0, y: 0, w: 0, h: 0, show: false });
  let animate = $state(false);

  function measure() {
    if (!root) return;
    const el = root.querySelector<HTMLElement>('[data-active="true"]');
    if (!el) {
      ind = { ...ind, show: false };
      return;
    }
    ind = { x: el.offsetLeft, y: el.offsetTop, w: el.offsetWidth, h: el.offsetHeight, show: true };
    if (scroll) {
      const left = el.offsetLeft - root.clientWidth / 2 + el.offsetWidth / 2;
      if (el.offsetLeft < root.scrollLeft || el.offsetLeft + el.offsetWidth > root.scrollLeft + root.clientWidth) {
        root.scrollTo({ left, behavior: animate ? "smooth" : "instant" });
      }
    }
  }

  // Re-measure when the selection or the items change.
  $effect(() => {
    void value;
    void items.map((i) => i.label).join();
    untrack(measure);
    const frame = requestAnimationFrame(() => (animate = true));
    return () => cancelAnimationFrame(frame);
  });

  $effect(() => {
    if (!root) return;
    const ro = new ResizeObserver(() => measure());
    ro.observe(root);
    document.fonts?.ready.then(measure);
    return () => ro.disconnect();
  });
</script>

<div
  bind:this={root}
  class="seg {variant} {size}"
  class:scroll
  role={items.some((i) => i.href) ? undefined : "tablist"}
  aria-label={label}
>
  <span
    class="ind"
    class:animate
    aria-hidden="true"
    style="transform: translate({ind.x}px, {ind.y}px); width: {ind.w}px; height: {ind.h}px; opacity: {ind.show ? 1 : 0}"
  ></span>
  {#each items as it (it.value)}
    {@const active = it.value === value}
    {#if it.href}
      <a class="item" href={it.href} data-active={active} aria-current={active ? "page" : undefined}>{it.label}</a>
    {:else}
      <button
        class="item" role="tab" aria-selected={active} data-active={active}
        onclick={() => onchange?.(it.value)}
      >{it.label}</button>
    {/if}
  {/each}
</div>

<style>
  .seg {
    position: relative;
    display: flex;
    gap: 4px;
    isolation: isolate;
  }
  .seg.glass {
    box-sizing: border-box;
    height: var(--control);
    padding: 3px;
    border-radius: 999px;
    background: var(--glass);
    border: 1px solid var(--line);
    backdrop-filter: var(--blur);
    -webkit-backdrop-filter: var(--blur);
  }
  .seg.solid {
    padding: 4px;
    border-radius: 999px;
    background: var(--surface);
  }
  .seg.chips {
    flex-wrap: wrap;
    gap: 6px;
  }
  .seg.scroll {
    flex-wrap: nowrap;
    overflow-x: auto;
    overflow-y: hidden;
    scrollbar-width: none;
  }
  .seg.scroll::-webkit-scrollbar {
    display: none;
  }

  .ind {
    position: absolute;
    left: 0;
    top: 0;
    z-index: 0;
    border-radius: 999px;
    background: linear-gradient(160deg, var(--text), var(--highlight));
    box-shadow: 0 2px 12px rgba(0, 0, 0, 0.25);
    pointer-events: none;
  }
  .ind.animate {
    transition:
      transform 0.19s var(--ease-out),
      width 0.19s var(--ease-out),
      height 0.19s var(--ease-out),
      opacity 0.2s ease;
  }

  .item {
    position: relative;
    z-index: 1;
    flex: 0 0 auto;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border: 0;
    border-radius: 999px;
    background: transparent;
    color: var(--text);
    font-weight: 600;
    white-space: nowrap;
    transition:
      color 0.12s ease,
      background 0.2s ease,
      transform 0.15s ease;
  }
  .glass .item {
    height: 32px !important;
    padding: 0 18px !important;
  }
  .md .item {
    height: 38px;
    padding: 0 18px;
    font-size: 15px;
  }
  .sm .item {
    height: 34px;
    padding: 0 15px;
    font-size: 14px;
  }
  .chips .item {
    color: var(--text-2);
    background: rgba(120, 120, 128, 0.16);
    font-weight: 600;
  }
  .item:hover:not([data-active="true"]) {
    background: rgba(255, 255, 255, 0.08);
    color: var(--text);
  }
  .chips .item:hover:not([data-active="true"]) {
    background: rgba(120, 120, 128, 0.28);
  }
  .item:active {
    transform: scale(0.96);
  }
  .item[data-active="true"] {
    color: #000;
  }
  .chips .item[data-active="true"] {
    background: transparent;
  }
</style>
