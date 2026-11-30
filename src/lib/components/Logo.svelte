<script lang="ts">
  /** The Mio mark: a lantern orb with a play triangle cut out, plus the wordmark. */
  let { size = 28, wordmark = true }: { size?: number; wordmark?: boolean } = $props();
  const uid = `mio-${Math.random().toString(36).slice(2, 8)}`;
</script>

<span class="logo" style="--s: {size}px">
  <svg width={size} height={size} viewBox="0 0 100 100" aria-hidden="true">
    <defs>
      <radialGradient id="{uid}-orb" cx="0.38" cy="0.32" r="0.75">
        <stop offset="0" stop-color="#fff3dc" />
        <stop offset="0.28" stop-color="#ffd39a" />
        <stop offset="0.62" stop-color="#ff9a5c" />
        <stop offset="1" stop-color="#d9532b" />
      </radialGradient>
      <mask id="{uid}-cut">
        <rect width="100" height="100" fill="#fff" />
        <path d="M42.2 28.2 L75.6 47.3 Q80.4 50.0 75.6 52.7 L42.2 71.8 Q37.4 74.5 37.4 69.0 L37.4 31.0 Q37.4 25.5 42.2 28.2 Z" fill="#000" />
      </mask>
    </defs>
    <circle cx="50" cy="50" r="46" fill="url(#{uid}-orb)" mask="url(#{uid}-cut)" />
  </svg>
  {#if wordmark}<span class="word">Mio</span>{/if}
</span>

<style>
  .logo {
    display: inline-flex;
    align-items: center;
    gap: calc(var(--s) * 0.34);
  }
  svg {
    flex: 0 0 auto;
    filter: drop-shadow(0 0 calc(var(--s) * 0.35) rgba(255, 150, 90, 0.35));
  }
  .word {
    font-weight: 800;
    font-size: calc(var(--s) * 0.8);
    letter-spacing: -0.045em;
    line-height: 1;
  }
</style>
