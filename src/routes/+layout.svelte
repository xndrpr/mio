<script lang="ts">
  import "../app.css";
  import { page } from "$app/state";
  import { goto, onNavigate } from "$app/navigation";
  import { onMount } from "svelte";
  import { appWindow } from "$lib/window.svelte";

  let { children } = $props();
  onMount(() => {
    appWindow.init();
  });

  // Smooth page-to-page transitions. The player is excluded: it's see-through to the
  // native video view, and a snapshot crossfade would flash.
  onNavigate((nav) => {
    const from = nav.from?.url.pathname ?? "";
    const to = nav.to?.url.pathname ?? "";
    if (!document.startViewTransition || from === to || from.startsWith("/play") || to.startsWith("/play")) return;
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    return new Promise((resolve) => {
      document.startViewTransition(async () => {
        resolve();
        await nav.complete;
      });
    });
  });

  function onKey(e: KeyboardEvent) {
    if (page.url.pathname.startsWith("/play")) return; // the player has its own keys
    const t = e.target instanceof Element ? e.target : document.body;
    const typing = !!t.closest("input, textarea, [contenteditable]");
    if ((e.key === "/" && !typing) || (e.metaKey && e.key === "f")) {
      e.preventDefault();
      goto("/search");
    } else if (e.metaKey && e.key === "[") {
      e.preventDefault();
      history.back();
    } else if (e.metaKey && e.key === "]") {
      e.preventDefault();
      history.forward();
    } else if (e.metaKey && e.key === ",") {
      e.preventDefault();
      goto("/settings");
    }
  }
</script>

<svelte:window onkeydown={onKey} />

{@render children()}
