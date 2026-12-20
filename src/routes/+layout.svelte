<script lang="ts">
  import "../app.css";
  import { page } from "$app/state";
  import { goto } from "$app/navigation";
  import Nav from "$lib/components/Nav.svelte";
  import { onMount } from "svelte";
  import { appWindow } from "$lib/window.svelte";
  import { settings } from "$lib/settings.svelte";

  let { children } = $props();

  // One nav for the whole app, so its sliding indicator survives navigation.
  const path = $derived(page.url.pathname);
  const showNav = $derived(!path.startsWith("/play"));
  const overlayNav = $derived(path === "/" || path.startsWith("/title/"));
  $effect(() => {
    document.documentElement.dataset.atmosphere = settings.atmosphere;
  });
  onMount(() => {
    appWindow.init();
    if (!("__TAURI_INTERNALS__" in window)) return;

    let unlisten: (() => void)[] = [];
    (async () => {
      const { listen } = await import("@tauri-apps/api/event");
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      const win = getCurrentWindow();

      // Native menu bar → app actions.
      unlisten.push(
        await listen<string>("menu", ({ payload: id }) => {
          const onPlayer = page.url.pathname.startsWith("/play");
          if (id === "settings") goto("/settings");
          else if (id === "nav.home") goto("/");
          else if (id === "nav.discover") goto("/discover");
          else if (id === "nav.library") goto("/library");
          else if (id === "nav.search") goto("/search");
          else if (id === "nav.back") history.back();
          else if (id === "nav.forward") history.forward();
          else if (id.startsWith("playback.") && onPlayer) {
            window.dispatchEvent(new CustomEvent("mio:playback", { detail: id.slice(9) }));
          }
        }),
      );
      // Closing the window hides it: stop playback like the TV app does.
      unlisten.push(
        await listen("window-hidden", () => {
          if (page.url.pathname.startsWith("/play")) window.dispatchEvent(new CustomEvent("mio:playback", { detail: "close" }));
        }),
      );

      // A hidden WKWebView can suspend animation frames until the window is shown.
      // Give it a paint opportunity, but don't wait on the native startup watchdog.
      const frame = requestAnimationFrame(() => {
        clearTimeout(fallback);
        void win.show();
      });
      const fallback = setTimeout(() => {
        cancelAnimationFrame(frame);
        void win.show();
      }, 100);
    })();
    return () => unlisten.forEach((u) => u());
  });


  function onKey(e: KeyboardEvent) {
    if (page.url.pathname.startsWith("/play")) return; // the player has its own keys
    const t = e.target instanceof Element ? e.target : document.body;
    const typing = !!t.closest("input, textarea, [contenteditable]");
    const native = "__TAURI_INTERNALS__" in window; // the native menu handles ⌘ shortcuts
    if (e.key === "/" && !typing) {
      e.preventDefault();
      goto("/search");
    } else if (native) {
      return;
    } else if (e.metaKey && e.key === "f") {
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

<svelte:window
  onkeydown={onKey}
  oncontextmenu={(e) => {
    // Native apps don't show a browser "Reload / Inspect" menu. Text fields keep theirs (copy/paste).
    const t = e.target instanceof Element ? e.target : null;
    if (!t?.closest("input, textarea, [contenteditable]")) e.preventDefault();
  }}
/>

{#if showNav}
  <Nav overlay={overlayNav} />
{/if}
<div class="route">
  {@render children()}
</div>
