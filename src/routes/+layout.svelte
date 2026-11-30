<script lang="ts">
  import "../app.css";
  import { page } from "$app/state";
  import { goto } from "$app/navigation";

  let { children } = $props();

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
