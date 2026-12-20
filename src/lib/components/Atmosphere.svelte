<script lang="ts">
  import { prefersReducedMotion } from "svelte/motion";
  import { settings } from "$lib/settings.svelte";

  let { paused = false }: { paused?: boolean } = $props();
  let visible = $state(true);

  // Avoid keeping the animations running while browsing the shelves below the artwork.
  function observe(node: HTMLElement) {
    const observer = new IntersectionObserver(([entry]) => (visible = entry.isIntersecting));
    observer.observe(node);
    return { destroy: () => observer.disconnect() };
  }

  // Stagger both sides of the frame, leaving the middle clear.
  const lights = Array.from({ length: 36 }, (_, i) => ({
    x: (i % 2 ? 100 : 0) + (i % 2 ? -1 : 1) * (1 + (i * 13.7) % 32),
    y: 16 + (i * 31) % 76,
    size: [2, 3, 1.5, 4, 2.5][i % 5],
    drift: (i * 39) % 87 - 43,
    duration: 12 + (i * 7) % 11,
    phase: (i * 0.618) % 1,
  }));
</script>

{#if settings.atmosphere !== "classic"}
  <div class="light" class:paused aria-hidden="true" use:observe>
    {#if visible && settings.driftingLights && !prefersReducedMotion.current}
      {#each lights as dot, i (i)}
        <i style="left: {dot.x}%; top: {dot.y}%; width: {dot.size}px; --drift: {dot.drift}px; animation-duration: {dot.duration}s; animation-delay: {-dot.phase * dot.duration}s"></i>
      {/each}
    {/if}
  </div>
{/if}

<style>
  .light {
    position: absolute;
    inset: 0;
    overflow: hidden;
    pointer-events: none;
    background:
      radial-gradient(ellipse 52% 60% at 0% 78%, rgba(var(--glow), 0.23), transparent),
      radial-gradient(ellipse 44% 52% at 102% 85%, rgba(var(--glow), 0.25), transparent);
  }
  .paused {
    background:
      radial-gradient(ellipse 42% 83% at -12% 85%, rgba(var(--glow), 0.25), transparent),
      radial-gradient(ellipse 42% 83% at 112% 85%, rgba(var(--glow), 0.25), transparent);
    animation: light-in 0.7s ease both;
  }
  i {
    position: absolute;
    aspect-ratio: 1;
    border-radius: 50%;
    background: var(--highlight);
    box-shadow: 0 0 4px var(--accent), 0 0 10px 2px rgba(var(--glow), 0.65);
    animation: drift linear infinite;
  }
  i:nth-child(5n + 4) {
    filter: blur(1.5px);
  }
  @keyframes light-in {
    from { opacity: 0; }
  }
  @keyframes drift {
    0% { opacity: 0; transform: translate(0, 65px); }
    24% { opacity: 0.68; }
    60% { opacity: 0.32; }
    75% { opacity: 0.55; }
    100% { opacity: 0; transform: translate(var(--drift), -110px); }
  }
</style>
