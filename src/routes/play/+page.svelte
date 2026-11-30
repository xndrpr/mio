<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { page } from "$app/state";
  import { goto } from "$app/navigation";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { player, formatTime, trackLabel } from "$lib/player.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { library, nextEpisode, WATCHED } from "$lib/library.svelte";
  import { playBest } from "$lib/play";
  import type { MediaType } from "$lib/cinemeta";
  import { LANG_CODES, languageName, rememberAudioLanguages } from "$lib/streams";
  import { fade, fly, scale } from "svelte/transition";
  import { cubicOut } from "svelte/easing";

  const params = $derived(page.url.searchParams);
  const url = $derived(params.get("url") ?? "");
  const title = $derived(params.get("title") || "Now Playing");
  const subtitle = $derived(params.get("subtitle") ?? "");
  const mediaType = $derived((params.get("type") as MediaType) || "movie");
  const metaId = $derived(params.get("meta") ?? "");
  const videoId = $derived(params.get("video") ?? "");
  const rid = $derived(params.get("rid") ?? "");
  const lang = $derived(params.get("lang") ?? "");

  // Once the real tracks are known, remember this release's audio languages for the sources list.
  $effect(() => {
    const id = rid;
    const langs = [...new Set(player.audioTracks.map((t) => languageName(t.lang)).filter(Boolean))];
    if (id && langs.length) untrack(() => rememberAudioLanguages(id, langs));
  });

  // (Re)open whenever the stream URL changes — e.g. "next episode" swaps it in place.
  $effect(() => {
    const u = url;
    const t = Number(params.get("t") ?? 0);
    untrack(() => {
      next = null;
      nextDismissed = false;
      if (u) player.open(u, t, { title, subtitle, alang: LANG_CODES[lang] });
    });
  });

  /** Scroll each column so its selected track is visible when the menu opens. */
  function revealSelected(node: HTMLElement) {
    requestAnimationFrame(() =>
      node.querySelectorAll<HTMLElement>(".menu-row.on").forEach((el) => el.scrollIntoView({ block: "center" })),
    );
  }

  // ---- seek-bar previews ----
  // Rust keeps a thumbnail strip (GPU-rendered, filled in the background). Each request
  // returns the nearest ready frame instantly; we keep asking while hovering so the exact
  // frame replaces it as soon as it's rendered.
  const TW = 256, TH = 144;
  let thumbCanvas = $state<HTMLCanvasElement>();
  let thumbReady = $state(false);
  let thumbAvailable = $state(true);
  let hoverTime = -1;
  let shownTime = -1;
  let thumbTimer: ReturnType<typeof setTimeout>;
  let inflight = false;

  $effect(() => {
    void url;
    thumbReady = false;
    thumbAvailable = true;
    shownTime = -1;
  });

  // Warm the strip a few seconds into playback, so it's mostly ready before the first hover.
  $effect(() => {
    if (!player.loaded) return;
    const t = setTimeout(() => invoke("player_preview", { time: -1 }).catch(() => (thumbAvailable = false)), 4000);
    return () => clearTimeout(t);
  });

  $effect(() => {
    if (scrub === null || !player.duration || !player.loaded) {
      hoverTime = -1;
      clearTimeout(thumbTimer);
      return;
    }
    hoverTime = scrub * player.duration;
    untrack(() => fetchThumb());
  });

  async function fetchThumb() {
    if (inflight || hoverTime < 0 || !thumbAvailable) return;
    inflight = true;
    const want = hoverTime;
    try {
      const buf = await invoke<ArrayBuffer>("player_preview", { time: want });
      if (buf.byteLength > 4) {
        const t = new DataView(buf, 0, 4).getFloat32(0, true);
        if (t !== shownTime) {
          const img = new ImageData(new Uint8ClampedArray(buf, 4, TW * TH * 4), TW, TH);
          thumbCanvas?.getContext("2d")?.putImageData(img, 0, 0);
          shownTime = t;
          thumbReady = true;
        }
      }
    } catch {
      thumbAvailable = false; // e.g. a stream that can't be sampled
    } finally {
      inflight = false;
    }
    // Still hovering and not exact yet (or the pointer moved): ask again shortly.
    if (hoverTime >= 0 && (Math.abs(shownTime - hoverTime) > Math.max(8, player.duration / 240) || hoverTime !== want)) {
      clearTimeout(thumbTimer);
      thumbTimer = setTimeout(fetchThumb, 140);
    }
  }

  // ---- progress ----
  function saveProgress() {
    if (!metaId || !videoId || !player.loaded || !player.duration) return;
    library.save({
      videoId,
      metaId,
      type: mediaType,
      name: title,
      subtitle: subtitle || undefined,
      time: player.time,
      duration: player.duration,
    });
  }
  // Commands from the native menu bar / media keys (see +layout.svelte).
  function onPlayback(e: Event) {
    const cmd = (e as CustomEvent<string>).detail;
    poke();
    if (cmd === "toggle") player.togglePause();
    else if (cmd === "forward") player.seekBy(10);
    else if (cmd === "back") player.seekBy(-10);
    else if (cmd === "volup") player.setVolume(player.volume + 5);
    else if (cmd === "voldown") player.setVolume(player.volume - 5);
    else if (cmd === "mute") player.toggleMute();
    else if (cmd === "next") playNext();
    else if (cmd === "close") exit();
  }

  onMount(() => {
    window.addEventListener("mio:playback", onPlayback);
    const t = setInterval(saveProgress, 5000);
    return () => {
      window.removeEventListener("mio:playback", onPlayback);
      clearInterval(t);
      saveProgress();
    };
  });

  // ---- up next (series) ----
  let next = $state<Awaited<ReturnType<typeof nextEpisode>>>(null);
  let nextDismissed = $state(false);
  let nextLoading = $state(false);
  const nearEnd = $derived(
    player.duration > 0 && (player.ended || player.duration - player.time < 90 || player.time / player.duration >= WATCHED),
  );
  $effect(() => {
    if (mediaType !== "series" || !nearEnd || next || !metaId || !videoId) return;
    const [m, v] = [metaId, videoId];
    untrack(() => {
      saveProgress();
      library.queueNext(m, v).then((n) => {
        if (v === videoId) next = n;
      });
    });
  });

  async function playNext() {
    if (!next && mediaType === "series" && metaId && videoId) next = await nextEpisode(metaId, videoId);
    if (!next) return;
    nextLoading = true;
    saveProgress();
    const ok = await playBest(
      { type: "series", metaId, videoId: next.video.id, name: next.name, subtitle: next.subtitle },
      { replace: true },
    );
    nextLoading = false;
    if (!ok) player.close();
  }

  let controlsVisible = $state(true);
  let menuOpen = $state(false);
  let hideTimer: ReturnType<typeof setTimeout>;
  let scrub = $state<number | null>(null); // 0..1 while hovering/dragging the bar
  let dragging = $state(false);
  let bar: HTMLDivElement;

  const progress = $derived(player.duration ? player.time / player.duration : 0);
  const buffered = $derived(player.duration ? Math.min(1, (player.time + player.cached) / player.duration) : 0);
  const showSpinner = $derived(!player.error && (!player.loaded || player.buffering || player.seeking));

  function poke() {
    controlsVisible = true;
    clearTimeout(hideTimer);
    hideTimer = setTimeout(() => {
      if (!menuOpen && !dragging && !player.paused) controlsVisible = false;
    }, 2800);
  }

  async function exit() {
    const win = getCurrentWindow();
    if (await win.isFullscreen()) await win.setFullscreen(false);
    await player.close();
    history.length > 1 ? history.back() : goto("/");
  }

  async function toggleFullscreen() {
    const win = getCurrentWindow();
    await win.setFullscreen(!(await win.isFullscreen()));
  }

  function ratioAt(e: PointerEvent) {
    const r = bar.getBoundingClientRect();
    return Math.min(1, Math.max(0, (e.clientX - r.left) / r.width));
  }
  function barDown(e: PointerEvent) {
    dragging = true;
    bar.setPointerCapture(e.pointerId);
    scrub = ratioAt(e);
  }
  function barMove(e: PointerEvent) {
    scrub = ratioAt(e);
  }
  function barUp(e: PointerEvent) {
    if (dragging) player.seekTo(ratioAt(e) * player.duration);
    dragging = false;
  }

  function onKey(e: KeyboardEvent) {
    poke();
    if (e.metaKey || e.ctrlKey) return;
    // Let focused controls handle their own keys (no double toggles / slider fights).
    const t = e.target instanceof Element ? e.target : document.body;
    if (t.closest("input, textarea") || (t.closest("button") && (e.key === " " || e.key === "Enter"))) return;
    switch (e.key) {
      case " ":
      case "k":
        e.preventDefault();
        player.togglePause();
        break;
      case "ArrowLeft":
        player.seekBy(e.shiftKey ? -60 : -10);
        break;
      case "ArrowRight":
        player.seekBy(e.shiftKey ? 60 : 10);
        break;
      case "ArrowUp":
        e.preventDefault();
        player.setVolume(player.volume + 5);
        break;
      case "ArrowDown":
        e.preventDefault();
        player.setVolume(player.volume - 5);
        break;
      case "m":
        player.toggleMute();
        break;
      case "f":
        toggleFullscreen();
        break;
      case "Escape":
        if (menuOpen) menuOpen = false;
        else getCurrentWindow().isFullscreen().then((fs) => (fs ? getCurrentWindow().setFullscreen(false) : exit()));
        break;
    }
  }

  onMount(() => {
    document.documentElement.classList.add("video");
    poke();
    return () => {
      document.documentElement.classList.remove("video");
      clearTimeout(hideTimer);
      player.close();
    };
  });
</script>

<svelte:window onkeydown={onKey} />

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="stage"
  class:idle={!controlsVisible}
  onpointermove={poke}
  ondblclick={toggleFullscreen}
>
  <!-- Click-to-pause surface (behind the controls) -->
  <button class="surface" aria-label={player.paused ? "Play" : "Pause"} onclick={() => { player.togglePause(); poke(); }}></button>

  {#if showSpinner}
    <div class="spinner" aria-label="Loading" transition:fade={{ duration: 200 }}></div>
  {/if}

  {#if player.error}
    <div class="error glass" in:scale={{ start: 0.94, duration: 260, easing: cubicOut }}>
      <strong>Couldn't play this source</strong>
      <span>{player.error}</span>
      <button class="btn-secondary" onclick={exit}>Choose another source</button>
    </div>
  {/if}

  <div class="chrome" class:hidden={!controlsVisible}>
    <div class="shade-top"></div>
    <div class="shade-bottom"></div>

    <div class="top" data-tauri-drag-region>
      <button class="icon-btn glass" aria-label="Close player" onclick={exit}>
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6 6 18" /></svg>
      </button>
      <div style="flex: 1" data-tauri-drag-region></div>
      <div class="volume glass">
        <button class="vol-btn" aria-label={player.muted ? "Unmute" : "Mute"} onclick={player.toggleMute}>
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M11 5 6 9H3v6h3l5 4z" />
            {#if player.muted}<path d="m16 9 5 6M21 9l-5 6" />{:else}<path d="M15.5 8.5a5 5 0 0 1 0 7" />{/if}
          </svg>
        </button>
        <input
          type="range" min="0" max="100" step="1" aria-label="Volume"
          value={player.muted ? 0 : player.volume}
          style="--v: {player.muted ? 0 : player.volume}%"
          oninput={(e) => { player.setVolume(+e.currentTarget.value); if (player.muted) player.toggleMute(); }}
        />
      </div>
      <button class="icon-btn glass" aria-label="Toggle full screen" onclick={toggleFullscreen}>
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5" /></svg>
      </button>
    </div>

    <div class="transport">
      <button class="round sm" aria-label="Back 10 seconds" onclick={() => player.seekBy(-10)}>
        <svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 12a9 9 0 1 0 3-6.7" /><path d="M3 4v5h5" /></svg>
      </button>
      <button class="round lg" aria-label={player.paused ? "Play" : "Pause"} onclick={player.togglePause}>
        {#if player.paused}
          <svg width="38" height="38" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M7 4v16l13-8z" /></svg>
        {:else}
          <svg width="38" height="38" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><rect x="6" y="4.5" width="4" height="15" rx="1.2" /><rect x="14" y="4.5" width="4" height="15" rx="1.2" /></svg>
        {/if}
      </button>
      <button class="round sm" aria-label="Forward 10 seconds" onclick={() => player.seekBy(10)}>
        <svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21 12a9 9 0 1 1-3-6.7" /><path d="M21 4v5h-5" /></svg>
      </button>
    </div>

    {#if menuOpen}
      <div class="menu" role="dialog" aria-label="Audio and subtitles" transition:scale={{ start: 0.94, duration: 220, easing: cubicOut }} use:revealSelected>
        <section class="col">
          <div class="menu-h">Audio <span class="menu-n">{player.audioTracks.length}</span></div>
          <div class="col-list">
            {#each player.audioTracks as t (t.id)}
              {@const l = trackLabel(t)}
              <button class="menu-row" class:on={t.selected} aria-pressed={!!t.selected} onclick={() => player.selectTrack("audio", t.id)}>
                <span class="check">{#if t.selected}<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12l5 5 9-10" /></svg>{/if}</span>
                <span class="grow">
                  <span class="t-main">{l.lang}{#if l.lang && l.name}<span class="t-sep"> · </span>{/if}{#if l.name}<span class="t-name">{l.name}</span>{/if}</span>
                  {#if l.detail}<span class="t-detail">{l.detail}</span>{/if}
                </span>
              </button>
            {:else}
              <p class="none">No audio tracks</p>
            {/each}
          </div>
        </section>
        <section class="col">
          <div class="menu-h">Subtitles <span class="menu-n">{player.subTracks.length}</span></div>
          <div class="col-list">
            <button class="menu-row" class:on={!player.subTracks.some((t) => t.selected)} onclick={() => player.selectTrack("sub", "no")}>
              <span class="check">{#if !player.subTracks.some((t) => t.selected)}<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12l5 5 9-10" /></svg>{/if}</span>
              <span class="grow"><span class="t-main">Off</span></span>
            </button>
            {#each player.subTracks as t (t.id)}
              {@const l = trackLabel(t)}
              <button class="menu-row" class:on={t.selected} aria-pressed={!!t.selected} onclick={() => player.selectTrack("sub", t.id)}>
                <span class="check">{#if t.selected}<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12l5 5 9-10" /></svg>{/if}</span>
                <span class="grow">
                  <span class="t-main">{l.lang}{#if l.lang && l.name}<span class="t-sep"> · </span>{/if}{#if l.name}<span class="t-name">{l.name}</span>{/if}</span>
                  {#if l.detail}<span class="t-detail">{l.detail}</span>{/if}
                </span>
              </button>
            {/each}
          </div>
        </section>
      </div>
    {/if}

    <div class="bottom">
      <div class="info-row">
        <div class="titles">
          {#if subtitle}<div class="eyebrow">{subtitle}</div>{/if}
          <div class="title">{title}</div>
        </div>
        <button
          class="icon-btn glass" class:active={menuOpen}
          aria-label="Audio and subtitles" aria-expanded={menuOpen}
          onclick={() => (menuOpen = !menuOpen)}
        >
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z" /></svg>
        </button>
        {#if next && !nextDismissed}
          <div class="up-next glass" transition:fly={{ x: 24, duration: 320, easing: cubicOut }}>
            <button class="up-next-main" onclick={playNext} disabled={nextLoading}>
              <span class="up-next-art">
                {#if next.video.thumbnail}<img src={next.video.thumbnail} alt="" />{/if}
              </span>
              <span>
                <span class="up-next-k">{nextLoading ? "Finding a source…" : "Up Next"}</span>
                <span class="up-next-t">{next.subtitle}</span>
              </span>
            </button>
            <button class="up-next-x" aria-label="Dismiss up next" onclick={() => (nextDismissed = true)}>
              <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6 6 18" /></svg>
            </button>
          </div>
        {/if}
      </div>

      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div
        class="bar" bind:this={bar}
        onpointerdown={barDown} onpointermove={barMove} onpointerup={barUp}
        onpointerleave={() => { if (!dragging) scrub = null; }}
      >
        <div class="track">
          <div class="buffered" style="width: {buffered * 100}%"></div>
          <div class="played" style="width: {(dragging && scrub !== null ? scrub : progress) * 100}%"></div>
        </div>
        {#if scrub !== null && player.duration}
          <div class="tip" style="left: clamp(104px, {scrub * 100}%, calc(100% - 104px))">
            <div class="thumb" class:ready={thumbReady} class:off={!thumbAvailable}>
              <canvas bind:this={thumbCanvas} width="256" height="144"></canvas>
            </div>
            <span class="tip-time">{formatTime(scrub * player.duration)}</span>
          </div>
        {/if}
      </div>
      <div class="times">
        <span>{formatTime(player.time)}</span>
        <span>−{formatTime(player.duration - player.time)}</span>
      </div>
    </div>
  </div>
</div>

<style>
  .stage {
    position: fixed;
    inset: 0;
    overflow: hidden;
  }
  .stage.idle {
    cursor: none;
  }
  .surface {
    position: absolute;
    inset: 0;
    background: transparent;
    border: 0;
    cursor: inherit;
  }
  .surface:focus-visible {
    outline: none;
  }

  .chrome {
    position: absolute;
    inset: 0;
    pointer-events: none;
    transition: opacity 0.35s ease;
  }
  .chrome.hidden {
    opacity: 0;
  }
  .chrome.hidden * {
    pointer-events: none !important;
  }
  .chrome > :not(.shade-top):not(.shade-bottom) {
    pointer-events: auto;
  }
  .shade-top {
    position: absolute;
    inset: 0 0 auto 0;
    height: 160px;
    background: linear-gradient(180deg, rgba(0, 0, 0, 0.55), rgba(0, 0, 0, 0));
  }
  .shade-bottom {
    position: absolute;
    inset: auto 0 0 0;
    height: 300px;
    background: linear-gradient(0deg, rgba(0, 0, 0, 0.8), rgba(0, 0, 0, 0));
  }

  .top {
    position: absolute;
    top: var(--header-top);
    height: var(--control);
    left: 0;
    right: 36px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding-left: var(--header-left); /* clear the traffic lights */
    transition: padding 0.35s var(--ease-out);
  }
  .volume {
    display: flex;
    align-items: center;
    gap: 4px;
    height: 44px;
    padding: 0 14px 0 6px;
    border-radius: 22px;
    box-sizing: border-box;
  }
  .vol-btn {
    width: 36px;
    height: 36px;
    border: 0;
    background: transparent;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  input[type="range"] {
    -webkit-appearance: none;
    appearance: none;
    width: 110px;
    height: 5px;
    border-radius: 3px;
    background: linear-gradient(90deg, var(--text) var(--v), rgba(255, 255, 255, 0.3) var(--v));
    margin: 0;
  }
  input[type="range"]::-webkit-slider-thumb {
    -webkit-appearance: none;
    width: 14px;
    height: 14px;
    border-radius: 7px;
    background: var(--text);
    opacity: 0;
    transition: opacity 0.15s;
  }
  input[type="range"]:hover::-webkit-slider-thumb {
    opacity: 1;
  }

  .transport {
    position: absolute;
    left: 50%;
    top: 50%;
    transform: translate(-50%, -50%);
    display: flex;
    align-items: center;
    gap: 48px;
  }
  .round {
    border: 0;
    border-radius: 50%;
    background: rgba(60, 60, 67, 0.42);
    backdrop-filter: var(--blur);
    -webkit-backdrop-filter: var(--blur);
    display: flex;
    align-items: center;
    justify-content: center;
    transition: transform 0.15s ease, background 0.15s ease;
  }
  .round:hover {
    background: rgba(90, 90, 96, 0.5);
  }
  .round:active {
    transform: scale(0.94);
  }
  .round.sm {
    width: 64px;
    height: 64px;
  }
  .round.lg {
    width: 96px;
    height: 96px;
  }

  .spinner {
    position: absolute;
    left: 50%;
    top: 50%;
    width: 44px;
    height: 44px;
    margin: -22px 0 0 -22px;
    border-radius: 50%;
    border: 3px solid rgba(255, 255, 255, 0.2);
    border-top-color: var(--text);
    animation: spin 0.9s linear infinite;
    pointer-events: none;
    z-index: 1;
  }
  .stage:not(.idle) .spinner {
    top: calc(50% + 90px);
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .error {
    position: absolute;
    left: 50%;
    top: 50%;
    transform: translate(-50%, -50%);
    z-index: 2;
    display: flex;
    flex-direction: column;
    gap: 10px;
    align-items: center;
    max-width: 440px;
    padding: 28px;
    border-radius: 18px;
    text-align: center;
  }
  .error span {
    color: var(--text-2);
    font-size: 14px;
  }

  .menu {
    transform-origin: bottom right;
    position: absolute;
    right: 36px;
    bottom: 150px;
    width: min(680px, calc(100vw - 72px));
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
    padding: 8px;
    border-radius: 18px;
    background: var(--glass-strong);
    border: 1px solid var(--line);
    backdrop-filter: blur(30px) saturate(1.6);
    -webkit-backdrop-filter: blur(30px) saturate(1.6);
    box-shadow: 0 24px 60px rgba(0, 0, 0, 0.5);
  }
  .col {
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .col + .col {
    border-left: 1px solid rgba(255, 255, 255, 0.08);
    padding-left: 6px;
  }
  .col-list {
    max-height: min(46vh, 420px);
    overflow-y: auto;
    overscroll-behavior: contain;
  }
  .menu-h {
    display: flex;
    align-items: baseline;
    gap: 6px;
    padding: 8px 12px 8px;
    font-size: 13px;
    font-weight: 700;
    color: var(--text);
  }
  .menu-n {
    font-weight: 500;
    color: var(--text-2);
  }
  .menu-row {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 44px;
    padding: 6px 12px;
    border: 0;
    border-radius: 10px;
    background: transparent;
    text-align: left;
    transition: background 0.15s ease;
  }
  .menu-row:hover {
    background: rgba(255, 255, 255, 0.07);
  }
  .menu-row.on {
    background: rgba(255, 255, 255, 0.92);
    color: #000;
  }
  .menu-row.on .t-detail,
  .menu-row.on .t-sep {
    color: rgba(0, 0, 0, 0.55);
  }
  .check {
    flex: 0 0 14px;
    display: flex;
  }
  .grow {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .t-main {
    font-size: 15px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .t-name {
    font-weight: 500;
  }
  .t-sep {
    color: var(--text-2);
  }
  .t-detail {
    margin-top: 1px;
    font-size: 12px;
    color: var(--text-2);
  }
  .none {
    padding: 8px 12px;
    color: var(--text-2);
    font-size: 14px;
  }

  .bottom {
    position: absolute;
    left: 36px;
    right: 36px;
    bottom: 36px;
  }
  .info-row {
    display: flex;
    align-items: flex-end;
    gap: 16px;
  }
  .titles {
    flex: 1;
    min-width: 0;
  }
  .eyebrow {
    font-size: 14px;
    font-weight: 600;
    color: rgba(245, 245, 247, 0.75);
  }
  .title {
    font-size: 28px;
    font-weight: 700;
    letter-spacing: -0.03em;
    margin-top: 2px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .up-next {
    display: flex;
    align-items: center;
    height: 56px;
    padding: 6px 6px 6px 6px;
    box-sizing: border-box;
    border-radius: 14px;
    max-width: 360px;
  }
  .up-next-main {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
    height: 44px;
    padding: 0 10px 0 0;
    border: 0;
    background: transparent;
    text-align: left;
  }
  .up-next-main > span:last-child {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .up-next-art {
    flex: 0 0 78px;
    width: 78px;
    height: 44px;
    border-radius: 9px;
    overflow: hidden;
    background: var(--surface-2);
  }
  .up-next-art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .up-next-k {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-2);
  }
  .up-next-t {
    font-size: 15px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .up-next-x {
    flex: 0 0 28px;
    width: 28px;
    height: 28px;
    border-radius: 14px;
    border: 0;
    background: rgba(120, 120, 128, 0.35);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0;
  }
  .icon-btn.active {
    background: var(--text);
    color: #000;
  }

  .bar {
    position: relative;
    margin-top: 14px;
    padding: 6px 0;
    cursor: default;
  }
  .track {
    position: relative;
    height: 8px;
    border-radius: 4px;
    background: rgba(255, 255, 255, 0.22);
    overflow: hidden;
    transition: transform 0.15s ease;
  }
  .bar:hover .track {
    transform: scaleY(1.35);
  }
  .buffered,
  .played {
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
  }
  .buffered {
    background: rgba(255, 255, 255, 0.28);
  }
  .played {
    background: var(--text);
  }
  .tip {
    position: absolute;
    bottom: 26px;
    transform: translateX(-50%);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    pointer-events: none;
  }
  .thumb {
    width: 208px;
    height: 117px;
    border-radius: 10px;
    overflow: hidden;
    background: rgba(28, 28, 30, 0.9);
    box-shadow: 0 0 0 2px rgba(255, 255, 255, 0.85), 0 14px 34px rgba(0, 0, 0, 0.6);
  }
  .thumb.off {
    display: none;
  }
  .thumb canvas {
    width: 100%;
    height: 100%;
    display: block;
    opacity: 0;
    transition: opacity 0.2s ease;
  }
  .thumb.ready canvas {
    opacity: 1;
  }
  .tip-time {
    padding: 4px 10px;
    border-radius: 8px;
    background: var(--glass-strong);
    font-size: 13px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .times {
    display: flex;
    justify-content: space-between;
    margin-top: 6px;
    font-size: 14px;
    font-weight: 500;
    font-variant-numeric: tabular-nums;
    color: rgba(245, 245, 247, 0.8);
  }
</style>
