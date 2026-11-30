<script lang="ts">
  import { page } from "$app/state";

  let { overlay = false }: { overlay?: boolean } = $props();

  const links = [
    { href: "/", label: "Home" },
    { href: "/discover", label: "Discover" },
    { href: "/library", label: "Library" },
  ];
  const current = $derived(page.url.pathname);
  const isActive = (href: string) => (href === "/" ? current === "/" : current.startsWith(href));
</script>

<header class:overlay data-tauri-drag-region>
  <a href="/" class="brand">Mio</a>
  <nav aria-label="Main" class="glass">
    {#each links as l (l.href)}
      <a href={l.href} aria-current={isActive(l.href) ? "page" : undefined} class:on={isActive(l.href)}>{l.label}</a>
    {/each}
  </nav>
  <div class="right" data-tauri-drag-region>
    <a href="/search" class="icon-btn glass" aria-label="Search" class:on={current.startsWith("/search")}>
      <svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" aria-hidden="true"><circle cx="11" cy="11" r="7" /><path d="m20 20-3.5-3.5" /></svg>
    </a>
    <a href="/settings" class="icon-btn glass" aria-label="Settings" class:on={current.startsWith("/settings")}>
      <svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 7h10M18 7h2M4 17h4M12 17h8" /><circle cx="16" cy="7" r="2" /><circle cx="10" cy="17" r="2" /></svg>
    </a>
  </div>
</header>

<style>
  header {
    position: sticky;
    top: 0;
    z-index: 20;
    display: flex;
    align-items: center;
    gap: 20px;
    padding: 18px 48px 18px 100px; /* clear the traffic lights */
    background: linear-gradient(180deg, rgba(0, 0, 0, 0.85) 0%, rgba(0, 0, 0, 0) 100%);
  }
  header.overlay {
    position: absolute;
    left: 0;
    right: 0;
    background: linear-gradient(180deg, rgba(0, 0, 0, 0.55) 0%, rgba(0, 0, 0, 0) 100%);
  }
  .brand {
    flex: 1 1 0;
    font-weight: 800;
    font-size: 22px;
    letter-spacing: -0.04em;
  }
  nav {
    display: flex;
    gap: 4px;
    padding: 5px;
    border-radius: 999px;
  }
  nav a {
    padding: 9px 20px;
    border-radius: 999px;
    font-weight: 500;
    font-size: 15px;
    transition: background 0.15s;
  }
  nav a:hover:not(.on) {
    background: rgba(255, 255, 255, 0.08);
  }
  nav a.on {
    background: rgba(255, 255, 255, 0.92);
    color: #000;
    font-weight: 600;
  }
  .right {
    flex: 1 1 0;
    display: flex;
    justify-content: flex-end;
    gap: 12px;
  }
  .icon-btn.on {
    background: var(--text);
    color: #000;
  }
</style>
