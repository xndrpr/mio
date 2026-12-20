<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { page } from "$app/state";
  import { goto } from "$app/navigation";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { player, formatTime, trackLabel } from "$lib/player.svelte";
  import Atmosphere from "$lib/components/Atmosphere.svelte";
  import AtmosphereMenu from "$lib/components/AtmosphereMenu.svelte";
  import { settings } from "$lib/settings.svelte";
  import { Channel, invoke } from "@tauri-apps/api/core";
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
  const source = $derived(params.get("source") ?? "");
  const lang = $derived(params.get("lang") ?? "");
  const alang = $derived(LANG_CODES[lang] ?? (/^[A-Z]{2,3}$/.test(lang) ? lang.toLowerCase() : undefined));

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
      recovery = null;
      next = null;
      nextDismissed = false;
      if (u) player.open(u, t, { title, subtitle, alang });
    });
  });

  /** Scroll each column so its selected track is visible when the menu opens. */
  function revealSelected(node: HTMLElement) {
    requestAnimationFrame(() =>
      node.querySelectorAll<HTMLElement>(".menu-row.on").forEach((el) => el.scrollIntoView({ block: "center" })),
    );
  }

  // ---- seek-bar previews ----
  // One bounded strip per file. Once a slot has arrived, hovering it is a
  // synchronous canvas draw with no native round trip or timer.
  let scrub = $state<number | null>(null); // 0..1 while hovering/dragging the bar
  const TW = 256, TH = 144;
  const slots = $derived(Math.min(240, Math.ceil(player.duration / 6)));
  const hoverSlot = $derived(scrub === null || !slots ? null : Math.min(slots - 1, Math.round(scrub * slots)));
  let thumbCanvas = $state<HTMLCanvasElement>();
  let haloCanvas = $state<HTMLCanvasElement>();
  let thumbReady = $state(false);
  let thumbAvailable = $state(true);
  let channelId = $state<number>();
  let frames = $state.raw(new Map<number, ImageData>());
  let shown: ImageData | undefined;

  function drawPreview(slot: number, canvas: HTMLCanvasElement) {
    let nearest = frames.get(slot);
    if (!nearest) {
      let distance = Infinity;
      for (const [i, frame] of frames) {
        if (Math.abs(i - slot) < distance) {
          distance = Math.abs(i - slot);
          nearest = frame;
        }
      }
    }
    if (!nearest || nearest === shown) return;
    canvas.getContext("2d")?.putImageData(nearest, 0, 0);
    // A tiny copy casts the preview's own colours, using only already-decoded pixels.
    haloCanvas?.getContext("2d")?.drawImage(canvas, 0, 0, 24, 14);
    shown = nearest;
    thumbReady = true;
  }

  $effect(() => {
    const sourceUrl = url;
    channelId = undefined;
    thumbAvailable = true;
    thumbReady = false;
    shown = undefined;
    const strip = new Map<number, ImageData>();
    frames = strip;
    if (!player.loaded || !slots || !sourceUrl) return;
    let active = true;
    const channel = new Channel<ArrayBuffer>((buf) => {
      if (!active) return;
      if (buf.byteLength !== 4 + TW * TH * 4) {
        thumbAvailable = strip.size > 0;
        return;
      }
      const slot = new DataView(buf).getUint32(0, true);
      strip.set(slot, new ImageData(new Uint8ClampedArray(buf, 4), TW, TH));
      if (hoverSlot !== null && thumbCanvas) drawPreview(hoverSlot, thumbCanvas);
    });
    invoke("player_previews", { url: sourceUrl, slots, frames: channel })
      .then(() => { if (active) channelId = channel.id; })
      .catch(() => { if (active) thumbAvailable = false; });
    return () => {
      active = false;
      strip.clear();
    };
  });

  $effect(() => {
    if (hoverSlot === null || !thumbCanvas) {
      // The tooltip destroys its canvas on leave, even when the next slot is identical.
      shown = undefined;
      thumbReady = false;
      return;
    }
    drawPreview(hoverSlot, thumbCanvas);
  });

  // Only nudge the worker for missing slots, or when playback needs bandwidth.
  const ahead = $derived(player.cacheEnd - player.time >= Math.min(30, player.duration - player.time - 1));
  const wanted = $derived(hoverSlot !== null && !frames.has(hoverSlot) ? hoverSlot : null);
  $effect(() => {
    if (channelId === undefined || !thumbAvailable) return;
    void invoke("player_preview", { id: channelId, slot: wanted, buffering: player.buffering, ahead }).catch(() => {});
  });

  // ---- progress ----
  function saveProgress() {
    if (!metaId || !videoId || !player.loaded || !player.duration) return;
    const language = languageName(player.audioTracks.find((t) => t.selected)?.lang) || lang || undefined;
    library.save({
      videoId,
      metaId,
      type: mediaType,
      name: title,
      subtitle: subtitle || undefined,
      stream: rid && source ? { id: rid, summary: source, language } : undefined,
      time: player.time,
      duration: player.duration,
    });
  }
  // Remember a successful choice even if the user quits before the first progress tick.
  $effect(() => {
    if (player.loaded && player.duration >= 60) untrack(saveProgress);
  });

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

  let recentlyActive = $state(true);
  let menuOpen = $state(false);
  let atmosphereOpen = $state(false);
  let dragging = $state(false);
  const visible = $derived(recentlyActive || player.paused || atmosphereOpen || menuOpen || dragging);
  const lit = $derived(settings.atmosphere !== "classic");
  let hideTimer: ReturnType<typeof setTimeout>;
  let bar: HTMLDivElement;

  const progress = $derived(player.duration ? player.time / player.duration : 0);
  const position = $derived((dragging && scrub !== null ? scrub : progress) * 100);
  const clock = new Intl.DateTimeFormat(undefined, { hour: "numeric", minute: "2-digit" });
  let endsAt = $state("");
  $effect(() => {
    if (!visible || !player.loaded || !player.duration || player.ended || player.error || player.seeking) {
      endsAt = "";
      return;
    }
    const update = () => {
      endsAt = clock.format(Date.now() + Math.max(0, player.duration - player.time) * 1000);
    };
    // Refresh even during a long pause, and immediately after a seek.
    untrack(update);
    const timer = setInterval(update, 10000);
    return () => clearInterval(timer);
  });
  const buffered = $derived(player.duration ? Math.min(1, Math.max(0, player.cacheEnd) / player.duration) : 0);
  // Give mpv a chance to reconnect before reloading the same file. Re-arm
  // only after playback advances so a broken source cannot loop on reload.
  let recovery = $state<{ position: number } | null>(null);
  let stalled = $state(false);
  const earlyEnd = $derived(player.ended && player.duration - player.time > 5);
  $effect(() => {
    stalled = false;
    if (player.error || !/^https?:/i.test(url)) return;
    if (!player.loaded) {
      if (!recovery) return;
      const timeout = setTimeout(() => (stalled = true), 25000);
      return () => clearTimeout(timeout);
    }
    if (!earlyEnd && (player.ended || (player.paused && !player.seeking))) return;
    const position = player.time;
    if (recovery && position - recovery.position >= 30 && !player.seeking && !player.buffering) {
      recovery = null;
    }
    const timer = setTimeout(() => {
      if (!recovery && (!player.paused || earlyEnd)) void retryStream();
      else stalled = true;
    }, 8000);
    return () => clearTimeout(timer);
  });

  async function retryStream() {
    const resume = player.time;
    recovery = { position: resume };
    stalled = false;
    saveProgress();
    await player.open(url, resume, { title, subtitle, alang, restoreTracks: true });
    if (!player.error) await player.set("pause", false);
  }

  const showSpinner = $derived(!stalled && !player.error && (!player.loaded || player.buffering || player.seeking));

  function poke() {
    recentlyActive = true;
    clearTimeout(hideTimer);
    hideTimer = setTimeout(() => (recentlyActive = false), 2800);
  }

  async function exit(chooseStream = false) {
    saveProgress();
    const win = getCurrentWindow();
    if (await win.isFullscreen()) await win.setFullscreen(false);
    await player.close();
    if (chooseStream && metaId && videoId) {
      await goto(`/title/${mediaType}/${metaId}?video=${encodeURIComponent(videoId)}&streams=all`, { replaceState: true });
      return;
    }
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

  function dismissMenuOutside(e: MouseEvent) {
    if (!menuOpen || !(e.target instanceof Element)) return;
    if (e.target.closest(".menu, [aria-controls='track-menu']")) return;
    menuOpen = false;
    poke();
  }

  function onKey(e: KeyboardEvent) {
    poke();
    if (atmosphereOpen || e.defaultPrevented) return;
    if (e.metaKey || e.ctrlKey) return;
    // Let focused controls handle their own keys (no double toggles / slider fights).
    const t = e.target instanceof Element ? e.target : document.body;
    if (t.closest("input, textarea") || (t.closest("button") && (e.key === " " || e.key === "Enter"))) return;
    // Keep letter shortcuts on the same physical keys across input languages.
    const key = ["KeyF", "KeyK", "KeyM"].includes(e.code) ? e.code.slice(3).toLowerCase() : e.key;
    switch (key) {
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
        if (!e.repeat) toggleFullscreen();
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

<svelte:window onkeydown={onKey} onclick={dismissMenuOutside} />

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="stage"
  class:idle={!visible}
  class:lit
  onpointermove={poke}
  ondblclick={(e) => { if (e.target instanceof Element && !e.target.closest(".atmosphere")) toggleFullscreen(); }}
>
  <!-- Click-to-pause surface (behind the controls) -->
  <button class="surface" aria-label={player.paused ? "Play" : "Pause"} onclick={() => { if (!menuOpen && !atmosphereOpen) player.togglePause(); poke(); }}></button>

  {#if showSpinner}
    <div class="spinner" aria-label="Loading" transition:fade={{ duration: 200 }}></div>
  {/if}

  {#if stalled || player.error}
    <div class="error glass" in:scale={{ start: 0.94, duration: 260, easing: cubicOut }}>
      {#if player.error}
        <strong>Couldn't play this source</strong>
        <span>{player.error}</span>
      {:else}
        <strong>Playback stalled</strong>
      {/if}
      <button class="btn-secondary" onclick={retryStream}>Retry stream</button>
      <button class="btn-secondary" onclick={() => exit(true)}>Choose another stream</button>
    </div>
  {/if}

  {#if player.paused && player.loaded && !player.error && !stalled}
    <Atmosphere paused />
  {/if}

  <div class="chrome" class:hidden={!visible}>
    <div class="shade-top"></div>
    <div class="shade-bottom"></div>

    <div class="top" data-tauri-drag-region>
      <button class="icon-btn glass" aria-label="Close player" onclick={() => exit()}>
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
      <AtmosphereMenu bind:open={atmosphereOpen} onclose={poke} />
      <button class="icon-btn glass" aria-label="Toggle full screen" onclick={toggleFullscreen}>
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5" /></svg>
      </button>
    </div>

    <div class="transport">
      <button class="round sm" aria-label="Back 10 seconds" onclick={() => player.seekBy(-10)}>
        <svg width="32" height="32" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M3 12a9 9 0 1 0 3-6.7L3.5 8M3.5 3.5V8H8" />
          <text x="12" y="15.5" text-anchor="middle" fill="currentColor" stroke="none" font-size="8" font-weight="700">10</text>
        </svg>
      </button>
      <button class="round lg" aria-label={player.paused ? "Play" : "Pause"} onclick={player.togglePause}>
        {#if player.paused}
          <svg width="38" height="38" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M7 4v16l13-8z" /></svg>
        {:else}
          <svg width="38" height="38" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><rect x="6" y="4.5" width="4" height="15" rx="1.2" /><rect x="14" y="4.5" width="4" height="15" rx="1.2" /></svg>
        {/if}
      </button>
      <button class="round sm" aria-label="Forward 10 seconds" onclick={() => player.seekBy(10)}>
        <svg width="32" height="32" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M21 12a9 9 0 1 1-3-6.7L20.5 8M20.5 3.5V8H16" />
          <text x="12" y="15.5" text-anchor="middle" fill="currentColor" stroke="none" font-size="8" font-weight="700">10</text>
        </svg>
      </button>
    </div>

    {#if menuOpen}
      <div id="track-menu" class="menu" role="dialog" aria-label="Audio and subtitles" transition:scale={{ start: 0.94, duration: 220, easing: cubicOut }} use:revealSelected>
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
          {#if source}
            <div class="playing-source">
              <span>{source}</span>
              <button onclick={() => exit(true)}>Change stream</button>
            </div>
          {/if}
        </div>
        <button
          class="icon-btn glass" class:active={menuOpen}
          aria-label="Audio and subtitles" aria-controls="track-menu" aria-expanded={menuOpen}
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
          <div class="played" style="width: {position}%"></div>
        </div>
        {#if lit && player.duration}
          <div class="spark" style="left: {position}%"></div>
        {/if}
        {#if scrub !== null && player.duration}
          <div class="tip" style="left: clamp(104px, {scrub * 100}%, calc(100% - 104px))">
            <div class="thumb" class:ready={thumbReady} class:off={!thumbAvailable}>
              <canvas class="halo" bind:this={haloCanvas} width="24" height="14" aria-hidden="true"></canvas>
              <canvas bind:this={thumbCanvas} width="256" height="144"></canvas>
            </div>
            <span class="tip-time">{formatTime(scrub * player.duration)}</span>
          </div>
        {/if}
      </div>
      <div class="times">
        <span>{formatTime(player.time)}</span>
        {#if endsAt}
          <span class="finish">
            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
              <circle cx="12" cy="12" r="9" /><path d="M12 6v6l4 2" />
            </svg>
            Ends at {endsAt}
          </span>
        {/if}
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
  .lit .shade-bottom {
    background:
      radial-gradient(ellipse 66% 70% at 26% 120%, rgba(var(--glow), 0.32), transparent),
      linear-gradient(0deg, rgba(0, 0, 0, 0.85), transparent);
  }

  .top {
    position: absolute;
    z-index: 1;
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
    background: linear-gradient(90deg, var(--highlight) var(--v), rgba(255, 255, 255, 0.3) var(--v));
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
  .lit .round {
    background: var(--glass);
    box-shadow: inset 0 1px 1px #ffffff38, inset 0 0 0 1px #ffffff14, 0 6px 18px #0003;
  }
  .lit .round:hover {
    background: var(--glass-strong);
  }
  .lit .round.lg {
    color: var(--highlight);
    background-image: radial-gradient(ellipse at 50% 110%, rgba(var(--glow), 0.36), transparent 84%);
    box-shadow: inset 0 1px 1px #ffffff55, inset 0 0 0 1px rgba(var(--glow), 0.44),
      0 2px 20px rgba(var(--glow), 0.28), 0 4px 72px rgba(var(--glow), 0.33);
    transition: transform 0.15s ease, background-color .25s, box-shadow .4s;
  }
  .lit .round.lg:hover {
    box-shadow: inset 0 0 0 1px var(--highlight), 0 0 30px rgba(var(--glow), 0.45),
      0 4px 86px rgba(var(--glow), 0.5);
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
  .playing-source {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 3px;
    color: rgba(245, 245, 247, 0.8);
    font-size: 14px;
    white-space: nowrap;
  }
  .playing-source span {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .playing-source button {
    color: var(--text);
    font-weight: 600;
    padding: 4px 0;
    border: 0;
    background: none;
  }
  .playing-source button:hover {
    text-decoration: underline;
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
    background: linear-gradient(90deg, var(--accent), var(--highlight));
  }
  .spark {
    position: absolute;
    top: 50%;
    transform: translate(-50%, -50%);
    width: 11px;
    height: 11px;
    border-radius: 50%;
    background: var(--text);
    box-shadow: 0 0 6px var(--accent), 0 0 18px 4px rgba(var(--glow), 0.8);
    pointer-events: none;
    transition: transform 0.18s var(--spring);
  }
  .bar:hover .spark {
    transform: translate(-50%, -50%) scale(1.35);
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
    position: relative;
    width: 208px;
    height: 117px;
    border-radius: 10px;
    background: rgba(28, 28, 30, 0.9);
    box-shadow: 0 0 0 2px rgba(255, 255, 255, 0.85), 0 14px 34px rgba(0, 0, 0, 0.6);
  }
  .thumb.off {
    display: none;
  }
  .thumb canvas {
    border-radius: inherit;
    width: 100%;
    height: 100%;
    display: block;
    opacity: 0;
  }
  .thumb.ready canvas {
    opacity: 1;
  }
  .thumb .halo {
    display: none;
  }
  .lit .thumb.ready .halo {
    display: block;
    position: absolute;
    inset: 0;
    z-index: -1;
    filter: blur(19px) saturate(1.65) brightness(1.4);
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
    position: relative;
    display: flex;
    justify-content: space-between;
    margin-top: 6px;
    font-size: 14px;
    font-weight: 500;
    font-variant-numeric: tabular-nums;
    color: rgba(245, 245, 247, 0.8);
  }
  .finish {
    position: absolute;
    left: 50%;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--highlight);
  }
</style>
