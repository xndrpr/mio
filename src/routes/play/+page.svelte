<script lang="ts">
  import { onMount } from "svelte";
  import { page } from "$app/state";
  import { goto } from "$app/navigation";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { player, formatTime, trackLabel } from "$lib/player.svelte";

  const url = page.url.searchParams.get("url") ?? "";
  const title = page.url.searchParams.get("title") ?? "Now Playing";
  const subtitle = page.url.searchParams.get("subtitle") ?? "";
  const start = Number(page.url.searchParams.get("t") ?? 0);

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
    if (url) player.open(url, start);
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
    <div class="spinner" aria-label="Loading"></div>
  {/if}

  {#if player.error}
    <div class="error glass">
      <strong>Couldn't play this source</strong>
      <span>{player.error}</span>
      <button class="btn-secondary" onclick={exit}>Back</button>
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
      <div class="menu" role="dialog" aria-label="Audio and subtitles">
        <div class="menu-h">Subtitles</div>
        <button class="menu-row" class:on={!player.subTracks.some((t) => t.selected)} onclick={() => player.selectTrack("sub", "no")}>
          <span class="check">{player.subTracks.some((t) => t.selected) ? "" : "✓"}</span><span class="grow">Off</span>
        </button>
        {#each player.subTracks as t (t.id)}
          {@const l = trackLabel(t)}
          <button class="menu-row" class:on={t.selected} onclick={() => player.selectTrack("sub", t.id)}>
            <span class="check">{t.selected ? "✓" : ""}</span><span class="grow">{l.main}</span><span class="dim">{l.detail}</span>
          </button>
        {/each}
        {#if player.audioTracks.length}
          <div class="sep"></div>
          <div class="menu-h">Audio</div>
          {#each player.audioTracks as t (t.id)}
            {@const l = trackLabel(t)}
            <button class="menu-row" class:on={t.selected} onclick={() => player.selectTrack("audio", t.id)}>
              <span class="check">{t.selected ? "✓" : ""}</span><span class="grow">{l.main}</span><span class="dim">{l.detail}</span>
            </button>
          {/each}
        {/if}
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
          <div class="tip" style="left: {scrub * 100}%">{formatTime(scrub * player.duration)}</div>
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
    top: 28px;
    left: 36px;
    right: 36px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding-left: 72px; /* clear the traffic lights */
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
    position: absolute;
    right: 36px;
    bottom: 150px;
    width: 320px;
    max-height: 60vh;
    overflow-y: auto;
    padding: 8px;
    border-radius: 16px;
    background: var(--glass-strong);
    border: 1px solid var(--line);
    backdrop-filter: blur(30px) saturate(1.6);
    -webkit-backdrop-filter: blur(30px) saturate(1.6);
    box-shadow: 0 24px 60px rgba(0, 0, 0, 0.5);
  }
  .menu-h {
    padding: 8px 12px 6px;
    font-size: 13px;
    font-weight: 600;
    color: var(--text-2);
  }
  .menu-row {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 40px;
    padding: 0 12px;
    border-radius: 9px;
    border: 0;
    background: transparent;
    font-weight: 500;
    font-size: 15px;
    text-align: left;
  }
  .menu-row:hover,
  .menu-row.on {
    background: rgba(255, 255, 255, 0.1);
  }
  .check {
    width: 16px;
    font-size: 14px;
  }
  .grow {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .dim {
    color: var(--text-2);
    font-size: 13px;
  }
  .sep {
    height: 1px;
    margin: 6px 12px;
    background: rgba(255, 255, 255, 0.1);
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
  .icon-btn.active {
    background: var(--text);
    color: #000;
  }

  .bar {
    position: relative;
    margin-top: 14px;
    padding: 6px 0;
    cursor: pointer;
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
