<script lang="ts">
  import { page } from "$app/state";
  import Logo from "./Logo.svelte";
  import AtmosphereMenu from "./AtmosphereMenu.svelte";
  import Segmented from "./Segmented.svelte";

  let { overlay = false }: { overlay?: boolean } = $props();
  let scrolled = $state(false);

  const links = [
    { href: "/", label: "Home" },
    { href: "/discover", label: "Discover" },
    { href: "/library", label: "Library" },
  ];
  const current = $derived(page.url.pathname);
  const isActive = (href: string) => (href === "/" ? current === "/" : current.startsWith(href));
</script>

<svelte:window onscroll={() => (scrolled = window.scrollY > 8)} />

<header data-sveltekit-preload-code="eager" class:overlay class:scrolled data-tauri-drag-region>
  <a href="/" class="brand" aria-label="Mio home"><Logo height={22} /></a>
  <nav aria-label="Main">
    <Segmented variant="glass" items={links.map((l) => ({ value: l.href, label: l.label, href: l.href }))} value={links.find((l) => isActive(l.href))?.href} />
  </nav>
  <div class="right" data-tauri-drag-region>
    {#key current}<AtmosphereMenu />{/key}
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
    height: var(--control);
    padding: var(--header-top) 40px 12px var(--header-left); /* clear the traffic lights */
    transition:
      background 0.18s ease,
      backdrop-filter 0.18s ease;
    background: linear-gradient(180deg, rgba(0, 0, 0, 0.85) 0%, rgba(0, 0, 0, 0) 100%);
  }
  header.scrolled:not(.overlay) {
    background: rgba(0, 0, 0, 0.55);
    backdrop-filter: blur(24px) saturate(1.6);
    -webkit-backdrop-filter: blur(24px) saturate(1.6);
    box-shadow: 0 1px 0 rgba(255, 255, 255, 0.06);
  }
  header.overlay {
    position: absolute;
    left: 0;
    right: 0;
    background: linear-gradient(180deg, rgba(0, 0, 0, 0.55) 0%, rgba(0, 0, 0, 0) 100%);
  }
  .brand {
    flex: 1 1 0;
    display: flex;
    align-items: center;
    height: var(--control);
  }
  .brand :global(img) {
    transition: opacity 0.2s ease;
  }
  .brand:hover :global(img) {
    opacity: 0.85;
  }
  nav {
    display: flex;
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
