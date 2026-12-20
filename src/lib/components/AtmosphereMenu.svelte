<script lang="ts">
  import { prefersReducedMotion } from "svelte/motion";
  import { settings } from "$lib/settings.svelte";

  let { open = $bindable(false), onclose }: { open?: boolean; onclose?: () => void } = $props();
  let root: HTMLDivElement;
  let trigger: HTMLButtonElement;
  const styles = ["ember", "dusk", "classic"] as const;
  const disabled = $derived(settings.atmosphere === "classic" || prefersReducedMotion.current);

  function close() {
    open = false;
    onclose?.();
  }

  function outside(e: Event) {
    if (open && e.target instanceof Node && !root.contains(e.target)) close();
  }

  function onKey(e: KeyboardEvent) {
    if (!open) return;
    if (e.key === "Escape") {
      e.preventDefault();
      close();
      trigger.focus();
    } else if (e.key === "Tab") {
      // Check after the browser has moved focus. A click outside is handled separately
      // so dismissing the menu on the video surface doesn't also toggle playback.
      requestAnimationFrame(() => {
        if (open && root && !root.contains(document.activeElement)) close();
      });
    }
  }
</script>

<svelte:window onclick={outside} onkeydown={onKey} />

<div class="atmosphere" bind:this={root}>
  <button
    class="icon-btn glass" bind:this={trigger}
    aria-label="Atmosphere" title="Atmosphere" aria-expanded={open}
    aria-controls="atmosphere-panel" onclick={() => open ? close() : (open = true)}
  >
    <svg width="21" height="21" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <path d="M20.7 14.3A9 9 0 0 1 9.7 3.3a9 9 0 1 0 11 11Z" />
      <path d="M17 2c.4 3.2.8 3.6 4 4-3.2.4-3.6.8-4 4-.4-3.2-.8-3.6-4-4 3.2-.4 3.6-.8 4-4Z" fill="currentColor" stroke="none" />
    </svg>
  </button>

  {#if open}
    <section class="panel glass" id="atmosphere-panel" aria-label="Atmosphere">
      <h2>Atmosphere</h2>
      <div class="styles">
        {#each styles as style (style)}
          <button aria-pressed={settings.atmosphere === style} onclick={() => (settings.atmosphere = style)}>
            <span class="scene {style}">
              <svg viewBox="0 0 88 56" aria-hidden="true">
                {#if style === "ember"}
                  <circle cx="54" cy="29" r="10" fill="#ffefb4" />
                {:else}
                  <path d="M54 10a9 9 0 1 0 10 12A10 10 0 0 1 54 10Z" fill="#fff4df" />
                  <path d="M12 12h1m9 6h1m9-11h1m10 15h1m29-10h1m5 8h1" stroke="#fff" stroke-linecap="round" />
                {/if}
                <path d="M0 24 12 29 25 23 40 34 48 31 55 34 78 24 88 26V56H0Z" fill="currentColor" opacity=".42" />
                <path d="M0 30Q28 30 60 45L88 49V56H0Z" fill="currentColor" opacity=".76" />
                <path d="M0 48Q40 51 88 28V56H0Z" fill="currentColor" />
                {#each [4, 11, 17, 72, 79, 85] as x, i (x)}
                  <path transform="translate({x} {i < 3 ? 51 : 44}) scale({[1.25, 1, .66, .7, 1.15, .95][i]})" d="M0-23 4-12H2L6-4H1V2H-1V-4H-6L-2-12H-4Z" fill="currentColor" />
                {/each}
              </svg>
            </span>
            {style}
          </button>
        {/each}
      </div>
      <button class="lights" role="switch" aria-checked={!disabled && settings.driftingLights}
        {disabled} onclick={() => (settings.driftingLights = !settings.driftingLights)}>
        <span>Drifting lights
          <small>{prefersReducedMotion.current ? "Off with Reduce Motion" : settings.atmosphere === "classic" ? "Available in Ember and Dusk" : "On artwork and when paused"}</small>
        </span>
        <span class="switch"></span>
      </button>
    </section>
  {/if}
</div>

<style>
  .atmosphere {
    position: relative;
    display: flex;
  }
  .icon-btn {
    color: var(--highlight);
  }
  .icon-btn svg {
    filter: drop-shadow(0 0 5px rgba(var(--glow), 0.8));
  }
  .icon-btn.glass[aria-expanded="true"] {
    color: #16131a;
    background: var(--highlight);
  }
  .panel {
    position: absolute;
    top: calc(100% + 12px);
    right: 0;
    width: 284px;
    padding: 18px;
    border-radius: 21px;
    background: var(--glass-strong);
    box-shadow: 0 16px 58px #0008, inset 0 1px #ffffff0f;
    transform-origin: top right;
    animation: appear 0.28s var(--spring);
  }
  @keyframes appear {
    from { opacity: 0; transform: translateY(-6px) scale(0.95); }
  }
  h2 {
    margin: 0 0 15px;
    font-size: 17px;
    letter-spacing: -0.02em;
  }
  .panel button {
    background: transparent;
    border: 0;
    padding: 0;
    font-weight: 600;
    border-radius: 10px;
  }
  .styles {
    display: flex;
    gap: 12px;
  }
  .styles button {
    flex: 1;
    text-transform: capitalize;
    color: var(--text-2);
    font-size: 13px;
  }
  .scene {
    display: block;
    overflow: hidden;
    border-radius: 10px;
    margin-bottom: 8px;
    transition: filter .2s ease;
  }
  .scene svg { display: block; width: 100%; }
  .ember {
    color: #3b1919;
    background: radial-gradient(ellipse at 62% 62%, #ffdc8e, #ef8342 46%, #843346 100%);
  }
  .dusk {
    color: #271b41;
    background: linear-gradient(#46377a, #a16db3 44%, #ffb491 80%);
  }
  .classic {
    color: #131318;
    background: linear-gradient(#292932, #8e8e99 75%);
  }
  .styles button:hover .scene { filter: brightness(1.17); }
  .styles button[aria-pressed="true"] { color: var(--highlight); }
  .styles button[aria-pressed="true"] .scene {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .panel .lights {
    display: flex;
    justify-content: space-between;
    align-items: center;
    text-align: left;
    width: 100%;
    border-top: 1px solid var(--line);
    border-radius: 0;
    padding-top: 14px;
    margin-top: 16px;
    font-size: 14px;
  }
  small {
    display: block;
    font-size: 12px;
    font-weight: 400;
    color: var(--text-2);
    margin-top: 3px;
  }
  .switch {
    width: 36px;
    border-radius: 20px;
    background: var(--fill);
    padding: 2px;
    transition: background .2s;
  }
  .switch::before {
    content: "";
    display: block;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: white;
    box-shadow: 0 1px 4px #0004;
    transition: transform .25s var(--spring);
  }
  [aria-checked="true"] .switch { background: var(--accent); }
  [aria-checked="true"] .switch::before { transform: translateX(18px); }
</style>
