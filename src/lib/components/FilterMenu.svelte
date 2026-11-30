<script lang="ts">
  import { scale } from "svelte/transition";
  import { cubicOut } from "svelte/easing";

  export interface Option {
    value: string;
    label?: string;
    count?: number;
  }

  let {
    label,
    value,
    options,
    onchange,
    anyLabel = "Any",
  }: {
    label: string;
    value: string;
    options: Option[];
    onchange: (v: string) => void;
    anyLabel?: string;
  } = $props();

  let open = $state(false);
  let root: HTMLDivElement;
  const active = $derived(value !== "Any");
  const current = $derived(options.find((o) => o.value === value));

  function pick(v: string) {
    onchange(v);
    open = false;
  }

  function onWindowClick(e: MouseEvent) {
    if (open && !root.contains(e.target as Node)) open = false;
  }
</script>

<svelte:window onclick={onWindowClick} onkeydown={(e) => open && e.key === "Escape" && (open = false)} />

<div class="fm" bind:this={root}>
  <button class="chip" class:active class:open aria-haspopup="listbox" aria-expanded={open} onclick={() => (open = !open)}>
    <span class="k">{label}</span>
    {#if active}<span class="v">{current?.label ?? value}</span>{/if}
    <svg width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M6 9l6 6 6-6" /></svg>
  </button>

  {#if open}
    <div class="pop" role="listbox" aria-label={label} transition:scale={{ start: 0.94, duration: 180, easing: cubicOut }}>
      <button class="opt" role="option" aria-selected={!active} class:sel={!active} onclick={() => pick("Any")}>
        <span class="check">{!active ? "✓" : ""}</span><span class="grow">{anyLabel}</span>
      </button>
      {#each options as o (o.value)}
        <button class="opt" role="option" aria-selected={o.value === value} class:sel={o.value === value} onclick={() => pick(o.value)}>
          <span class="check">{o.value === value ? "✓" : ""}</span>
          <span class="grow">{o.label ?? o.value}</span>
          {#if o.count !== undefined}<span class="count">{o.count}</span>{/if}
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .fm {
    position: relative;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 34px;
    padding: 0 12px 0 14px;
    border: 0;
    border-radius: 999px;
    background: rgba(120, 120, 128, 0.16);
    color: var(--text-2);
    font-size: 14px;
    font-weight: 600;
    white-space: nowrap;
    transition:
      background 0.2s ease,
      color 0.2s ease,
      transform 0.15s ease;
  }
  .chip:hover,
  .chip.open {
    background: rgba(120, 120, 128, 0.3);
    color: var(--text);
  }
  .chip:active {
    transform: scale(0.96);
  }
  .chip.active {
    background: var(--text);
    color: #000;
  }
  .chip.active .k {
    opacity: 0.55;
  }
  .chip svg {
    transition: transform 0.2s ease;
  }
  .chip.open svg {
    transform: rotate(180deg);
  }
  .pop {
    position: absolute;
    z-index: 40;
    top: calc(100% + 8px);
    left: 0;
    min-width: 220px;
    max-height: 340px;
    overflow-y: auto;
    padding: 6px;
    border-radius: 14px;
    background: var(--glass-strong);
    border: 1px solid var(--line);
    backdrop-filter: blur(30px) saturate(1.6);
    -webkit-backdrop-filter: blur(30px) saturate(1.6);
    box-shadow: 0 20px 50px rgba(0, 0, 0, 0.55);
    transform-origin: top left;
  }
  .opt {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 36px;
    padding: 0 10px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    font-size: 14px;
    font-weight: 500;
    text-align: left;
  }
  .opt:hover {
    background: rgba(255, 255, 255, 0.08);
  }
  .opt.sel {
    background: rgba(255, 255, 255, 0.12);
  }
  .check {
    width: 14px;
    font-size: 13px;
  }
  .grow {
    flex: 1;
    white-space: nowrap;
  }
  .count {
    color: var(--text-2);
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }
</style>
