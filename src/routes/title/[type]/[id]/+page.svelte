<script lang="ts">
  import Atmosphere from "$lib/components/Atmosphere.svelte";
  import { tick } from "svelte";
  import { page } from "$app/state";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { getMeta, episodeLabel, type Meta, type MediaType, type Video } from "$lib/cinemeta";
  import { getAllStreams, type Stream } from "$lib/streams";
  import { selectStreams, streamSummary } from "$lib/streamSelection";
  import StreamPicker from "$lib/components/StreamPicker.svelte";
  import { settings } from "$lib/settings.svelte";
  import { playStream } from "$lib/play";
  import { library, WATCHED } from "$lib/library.svelte";
  import { formatTime } from "$lib/player.svelte";
  import Segmented from "$lib/components/Segmented.svelte";
  import { personPhoto } from "$lib/people";
  import { fade } from "$lib/fade";

  const type = $derived(page.params.type as MediaType);
  const id = $derived(page.params.id as string);

  let meta = $state<Meta | null>(null);
  let metaError = $state<string | null>(null);
  let season = $state<number>(1);
  let episode = $state<Video | null>(null);

  let streams = $state.raw<Stream[]>([]);
  let audio = $state("Any");
  let hdrOnly = $state(false);
  /** Non-playable messages from AIOStreams (e.g. "[❌] Torrentio: …"). */
  let notices = $state<string[]>([]);
  let streamsState = $state<"idle" | "loading" | "ok" | "error">("idle");
  let streamsError = $state("");
  let logoFailed = $state(false);
  let retry = $state(0);

  // Load metadata whenever the route changes.
  $effect(() => {
    const [t, i] = [type, id];
    meta = null;
    metaError = null;
    episode = null;
    logoFailed = false;
    getMeta(t, i)
      .then((m) => {
        meta = m;
        if (t === "series") {
          const eps = (m.videos ?? [])
            .filter((v) => v.season > 0)
            .sort((a, b) => a.season - b.season || a.episode - b.episode);
          const resumeId = page.url.searchParams.get("video") ?? library.resumePoint(i)?.videoId;
          const start = eps.find((v) => v.id === resumeId) ?? eps[0];
          season = start?.season ?? 1;
          episode = start ?? null;
        }
      })
      .catch((e) => (metaError = String(e)));
  });

  const seasons = $derived.by(() => {
    const s = new Set((meta?.videos ?? []).map((v) => v.season));
    const list = [...s].filter((n) => n > 0).sort((a, b) => a - b);
    return s.has(0) ? [...list, 0] : list;
  });
  const episodes = $derived(
    (meta?.videos ?? []).filter((v) => v.season === season).sort((a, b) => a.episode - b.episode),
  );

  // The stream id we fetch sources for: the movie, or the selected episode.
  const streamId = $derived(type === "movie" ? id : episode?.id ?? null);

  $effect(() => {
    const sid = streamId;
    const url = settings.allSources.map((x) => x.url).join("|");
    void retry;
    streams = [];
    audio = "Any";
    hdrOnly = false;
    notices = [];
    if (!sid || !url) {
      streamsState = "idle";
      return;
    }
    streamsState = "loading";
    let cancelled = false;
    getAllStreams(type, sid)
      .then((r) => {
        if (cancelled) return;
        streams = r.streams;
        notices = r.notices;
        streamsState = "ok";
      })
      .catch((e) => {
        if (cancelled) return;
        streamsError = e instanceof Error ? e.message : String(e);
        streamsState = "error";
      });
    return () => (cancelled = true);
  });

  const previous = $derived(streamId ? library.get(streamId)?.stream : undefined);
  const chosenLanguage = $derived(audio === "Any" ? undefined : audio);
  const selection = $derived(selectStreams(streams, previous, settings.audioLanguage, { audio: chosenLanguage, hdrOnly }));
  const best = $derived(selection.primary);
  const language = $derived.by(() => {
    if (chosenLanguage) return chosenLanguage;
    if (selection.last && previous?.language) return previous.language;
    if (!best || best.languagesUncertain) return;
    if (best.languages.includes(settings.audioLanguage)) return settings.audioLanguage;
    if (best.languages.length === 1 && best.languages[0] !== "Unknown") return best.languages[0];
  });

  let picker = $state<StreamPicker>();
  async function showStreams() {
    await tick();
    const panel = document.getElementById("sources");
    panel?.focus({ preventScroll: true });
    panel?.scrollIntoView({ behavior: "smooth", block: "start" });
  }

  // "Choose another stream" in the player goes directly to this episode's full list.
  const browseAll = $derived(page.url.searchParams.get("streams") === "all" && page.url.searchParams.get("video") === streamId);
  $effect(() => {
    if (browseAll && meta && streamsState === "ok") void showStreams();
  });

  const subtitleLine = $derived(
    type === "series" && episode ? `${episodeLabel(episode)} · ${episode.name ?? episode.title ?? ""}` : "",
  );

  const resumeAt = $derived(streamId ? library.resumeAt(streamId) : undefined);

  function play(s: Stream) {
    if (!meta || !streamId) return;
    playStream(s, {
      type,
      metaId: id,
      videoId: streamId,
      name: meta.name,
      subtitle: subtitleLine || undefined,
      start: resumeAt,
      lang: chosenLanguage,
    });
  }

  // Cast portraits (Wikipedia), loaded after the page is up.
  let photos = $state<Record<string, string>>({});
  $effect(() => {
    const cast = meta?.cast?.slice(0, 8) ?? [];
    photos = {};
    for (const name of cast) personPhoto(name).then((url) => url && (photos = { ...photos, [name]: url }));
  });

  const inList = $derived(library.has(id));
  function toggleList() {
    if (!meta) return;
    library.toggle({
      id,
      type,
      name: meta.name,
      poster: meta.poster?.replace("/poster/small/", "/poster/medium/"),
      background: meta.background,
      releaseInfo: meta.releaseInfo,
      genres: meta.genres,
    });
  }

  function epState(v: Video) {
    const p = library.get(v.id);
    if (!p || !p.duration) return { pct: 0, text: "" };
    const f = p.time / p.duration;
    if (f >= WATCHED) return { pct: 1, text: "Watched" };
    if (p.time < 30) return { pct: 0, text: "" };
    return { pct: f, text: `${formatTime(p.duration - p.time)} left` };
  }

  function pickEpisode(v: Video) {
    episode = v;
    void showStreams();
  }

  const facts = $derived(
    meta
      ? [
          meta.genres?.length ? { k: "Genre", v: meta.genres.slice(0, 3).join(", ") } : null,
          meta.releaseInfo ? { k: "Released", v: meta.releaseInfo } : null,
          meta.director?.length ? { k: "Director", v: meta.director.join(", ") } : null,
          meta.runtime ? { k: "Runtime", v: meta.runtime } : null,
        ].filter((x): x is { k: string; v: string } => !!x)
      : [],
  );
  const trailer = $derived(meta?.trailers?.find((t) => t.type === "Trailer") ?? meta?.trailers?.[0]);
</script>

<div class="page">
  <section class="hero">
    {#if meta?.background}
      <img class="backdrop" src={meta.background.replace("/medium/", "/large/")} alt="" use:fade />
    {/if}
    <div class="shade-left"></div>
    <Atmosphere />
    <div class="shade-bottom"></div>

    <!-- Back sits directly under the traffic lights, centered on the middle one. -->
    <button class="back glass" aria-label="Back" onclick={() => history.back()}>
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M15 18l-6-6 6-6" /></svg>
    </button>

    {#if meta}
      <div class="hero-body">
        <div class="eyebrow">{type === "series" ? "Series" : "Film"}{meta.genres?.[0] ? " · " + meta.genres[0] : ""}</div>
        {#if meta.logo && !logoFailed}
          <img class="logo" src={meta.logo.replace("/medium/", "/large/")} alt={meta.name} onerror={() => (logoFailed = true)} />
        {:else}
          <h1>{meta.name}</h1>
        {/if}
        <div class="facts">
          {#if meta.releaseInfo}<span>{meta.releaseInfo}</span>{/if}
          {#if type === "series" && seasons.filter((s) => s > 0).length}
            <span aria-hidden="true">·</span><span>{seasons.filter((s) => s > 0).length} Season{seasons.filter((s) => s > 0).length > 1 ? "s" : ""}</span>
          {:else if meta.runtime}
            <span aria-hidden="true">·</span><span>{meta.runtime}</span>
          {/if}
          {#if meta.imdbRating}<span aria-hidden="true">·</span><span>IMDb {meta.imdbRating}</span>{/if}
        </div>
        {#if meta.description}<p class="desc">{meta.description}</p>{/if}
        <div class="actions">
          <button class="btn-primary" disabled={!best} onclick={() => best && play(best)}>
            <svg width="16" height="16" viewBox="0 0 24 24" fill="#000" aria-hidden="true"><path d="M6 3.5v17l15-8.5z" /></svg>
            {resumeAt ? "Resume" : "Play"}{#if type === "series" && episode}&nbsp;{episodeLabel(episode)}{/if}
          </button>
          <button class="btn-secondary" onclick={toggleList} aria-pressed={inList}>
            {#if inList}
              <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12l5 5 9-10" /></svg>In My List
            {:else}
              <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" aria-hidden="true"><path d="M12 5v14M5 12h14" /></svg>My List
            {/if}
          </button>
          {#if trailer}
            <button class="btn-secondary" onclick={() => openUrl(`https://www.youtube.com/watch?v=${trailer.source}`)}>Trailer</button>
          {/if}
        </div>
        <div class="play-info" aria-live="polite">
          {#if best}
            <button class="stream-link" onclick={() => { picker?.showAlternatives(); void showStreams(); }} title={best.filename}>
              <span>{selection.picks[0].label}</span>
              <span class="summary">{streamSummary(best)}{language ? " · " + language : ""}</span>
              <strong>{streams.length > 1 ? "Change stream" : "Details"}</strong>
              <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m6 9 6 6 6-6" /></svg>
            </button>
          {:else if streamsState === "loading"}
            Finding a stream…
          {:else if !settings.allSources.length}
            <a href="/settings">Connect a source to play</a>
          {:else if streams.length}
            <button class="stream-link" onclick={showStreams}>No matches · Change filters</button>
          {:else if streamsState !== "idle"}
            <button class="stream-link" onclick={showStreams}>No streams available · See details</button>
          {/if}
          {#if previous && selection.missingPrevious && streamsState === "ok"}
            <div class="unavailable">Last stream unavailable · {previous.summary}</div>
          {/if}
        </div>
      </div>
    {:else if metaError}
      <div class="hero-body"><h1>Not found</h1><p class="desc">{metaError}</p></div>
    {/if}
  </section>

  {#if meta && type === "series"}
    <section class="episodes">
      <Segmented
        variant="chips" label="Seasons" value={season}
        items={seasons.map((s) => ({ value: s, label: s === 0 ? "Specials" : `Season ${s}` }))}
        onchange={(v) => (season = v)}
      />
      {#key season}
      <div class="shelf stagger">
        {#each episodes as v (v.id)}
          {@const st = epState(v)}
          <button class="ep" class:current={episode?.id === v.id} onclick={() => pickEpisode(v)}>
            <span class="ep-art lift">
              {#if v.thumbnail}<img src={v.thumbnail} alt="" loading="lazy" use:fade />{/if}
              {#if st.pct > 0}
                <span class="ep-track"><span style="width: {st.pct * 100}%"></span></span>
              {/if}
            </span>
            <span class="ep-n">Episode {v.episode}</span>
            <span class="ep-title">{v.name ?? v.title ?? `Episode ${v.episode}`}</span>
            {#if st.text}
              <span class="ep-date">{st.text}</span>
            {:else if v.released}
              <span class="ep-date">{new Date(v.released).toLocaleDateString(undefined, { year: "numeric", month: "short", day: "numeric" })}</span>
            {/if}
          </button>
        {/each}
      </div>
      {/key}
    </section>
  {/if}

  {#if meta}
    <section class="lower">
      <section class="sources" id="sources" tabindex="-1" aria-label="Stream options">
        <div class="h-row">
          <h2>Playback</h2>
          {#if subtitleLine}<span class="sub">{subtitleLine}</span>{/if}
        </div>

        {#if !settings.allSources.length}
          <a class="notice" href="/settings">
            <strong>Connect AIOStreams</strong>
            <span>Add your AIOStreams manifest URL in Settings to see sources.</span>
          </a>
        {:else if streamsState === "loading"}
          <div class="skeleton best-skel"></div>
        {:else if streamsState === "error"}
          <div class="notice">
            <strong>Couldn't load sources</strong><span>{streamsError}</span>
            <button class="btn-secondary retry" onclick={() => (retry += 1)}>Try again</button>
          </div>
        {:else if streamsState === "ok" && !streams.length}
          <div class="notice">
            <strong>No streams found</strong>
            <span>Try again or check your sources in <a href="/settings">Settings</a>.</span>
            <button class="btn-secondary retry" onclick={() => (retry += 1)}>Try again</button>
          </div>
        {:else if streams.length}
          {#key streamId}
            <StreamPicker bind:this={picker} bind:streams bind:audio bind:hdrOnly {selection} {play} {resumeAt} {browseAll} />
          {/key}
        {/if}

        {#if notices.length}
          <details class="notices" open={!streams.length}>
            <summary>Source messages ({notices.length})</summary>
            {#each notices as n, i (i)}<span>{n}</span>{/each}
          </details>
        {/if}
      </section>

      <aside>
        <h2>About</h2>
        <div class="about">
          {#if meta.description}<p>{meta.description}</p>{/if}
          {#if facts.length}
            <dl>
              {#each facts as f (f.k)}
                <div><dt>{f.k}</dt><dd>{f.v}</dd></div>
              {/each}
            </dl>
          {/if}
        </div>
        {#if meta.cast?.length}
          <h3>Cast</h3>
          <div class="cast">
            {#each meta.cast.slice(0, 8) as c (c)}
              <div class="person">
                <span class="avatar" aria-hidden="true">
                  <span class="initials">{c.split(" ").map((p) => p[0]).slice(0, 2).join("")}</span>
                  {#if photos[c]}<img src={photos[c]} alt="" use:fade />{/if}
                </span>
                <span>{c}</span>
              </div>
            {/each}
          </div>
        {/if}
      </aside>
    </section>
  {/if}
</div>

<style>
  .page {
    min-height: 100vh;
  }
  .hero {
    position: relative;
    min-height: clamp(560px, 76vh, 720px);
    overflow: hidden;
    background: linear-gradient(180deg, #1a2129 0%, #0b0e12 100%);
  }
  .backdrop {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    object-position: center 20%;
    animation: fade 0.25s ease;
  }
  @keyframes fade {
    from {
      opacity: 0;
    }
  }
  .shade-left {
    position: absolute;
    inset: 0;
    background: linear-gradient(90deg, rgba(0, 0, 0, 0.82) 0%, rgba(0, 0, 0, 0.4) 40%, rgba(0, 0, 0, 0) 68%);
  }
  .shade-bottom {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 320px;
    background: linear-gradient(180deg, rgba(0, 0, 0, 0) 0%, rgba(0, 0, 0, 0.75) 60%, var(--bg) 100%);
  }
  .back {
    /* Scrolls away with the hero, so it never sits on top of page content. */
    position: absolute;
    z-index: 30;
    --size: 32px;
    left: calc((var(--lights-left) + var(--lights-right)) / 2 - var(--size) / 2);
    top: calc(var(--lights-cy) + 20px);
    width: var(--size);
    height: var(--size);
    padding: 0;
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text);
    transition:
      transform 0.15s ease,
      background 0.2s ease,
      left 0.35s var(--ease-out),
      top 0.35s var(--ease-out);
  }
  .back:hover {
    background: rgba(120, 120, 128, 0.5);
  }
  .back:active {
    transform: scale(0.92);
  }
  :global(html.fullscreen) .back {
    left: 32px;
    top: calc(var(--header-top) + var(--control) + 16px);
  }
  .hero-body {
    animation: rise-in 0.16s var(--ease-out);
    position: relative;
    z-index: 2;
    max-width: 640px;
    padding: clamp(108px, 17vh, 170px) 48px 100px;
  }
  .eyebrow {
    font-size: 15px;
    font-weight: 600;
    color: var(--accent);
  }
  h1 {
    margin: 10px 0 0;
    font-weight: 800;
    font-size: 80px;
    line-height: 0.95;
    letter-spacing: -0.045em;
  }
  .logo {
    display: block;
    margin-top: 14px;
    max-width: 480px;
    max-height: 160px;
    object-fit: contain;
    object-position: left bottom;
  }
  .facts {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 18px;
    font-size: 15px;
    color: rgba(245, 245, 247, 0.75);
  }
  .desc {
    margin: 16px 0 0;
    font-size: 17px;
    line-height: 1.5;
    color: rgba(245, 245, 247, 0.86);
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    margin-top: 26px;
  }
  .btn-primary:disabled {
    opacity: 0.5;
    cursor: default;
  }

  .play-info {
    min-height: 24px;
    margin-top: 12px;
    font-size: 14px;
    color: rgba(245, 245, 247, 0.85);
    text-shadow: 0 1px 5px #000;
  }
  .stream-link {
    max-width: 100%;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 5px 0;
    border: 0;
    background: transparent;
    white-space: nowrap;
    text-shadow: inherit;
  }
  .summary {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .summary::before {
    content: "· ";
  }
  .stream-link strong {
    margin-left: 8px;
    color: var(--text);
    font-weight: 600;
  }
  .stream-link:hover strong, .notice a, .play-info a {
    text-decoration: underline;
  }
  .unavailable {
    color: #ffd59a;
    margin-top: 4px;
  }
  .episodes {
    position: relative;
    z-index: 3;
    margin-top: -60px;
    padding-left: 48px;
  }
  .shelf {
    display: flex;
    gap: 20px;
    margin-top: 18px;
    overflow-x: auto;
    padding: 4px 48px 16px 4px;
    scrollbar-width: none;
  }
  .shelf::-webkit-scrollbar {
    display: none;
  }
  .ep {
    flex: 0 0 320px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 0;
    border: 0;
    background: transparent;
    text-align: left;
  }
  .ep-art {
    display: block;
    width: 320px;
    height: 180px;
    border-radius: 14px;
    overflow: hidden;
    background: var(--surface-2);
  }
  .ep-art {
    position: relative;
  }
  .ep-track {
    position: absolute;
    left: 14px;
    right: 14px;
    bottom: 12px;
    height: 4px;
    border-radius: 2px;
    background: rgba(255, 255, 255, 0.3);
  }
  .ep-track span {
    display: block;
    height: 4px;
    border-radius: 2px;
    background: var(--accent);
  }
  .ep-art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .ep.current .ep-art::after {
    opacity: 1;
    box-shadow: inset 0 0 0 3px var(--highlight);
  }
  .ep-n {
    margin-top: 6px;
    font-size: 13px;
    font-weight: 600;
    color: var(--text-2);
    text-transform: uppercase;
    letter-spacing: 0.02em;
  }
  .ep-title {
    font-size: 17px;
    font-weight: 600;
  }
  .ep-date {
    font-size: 14px;
    color: var(--text-2);
  }

  .lower {
    display: flex;
    flex-wrap: wrap;
    gap: 32px;
    padding: 48px 48px 80px;
    align-items: flex-start;
  }
  .sources {
    flex: 999 1 560px;
    min-width: 0;
    scroll-margin-top: 24px;
  }
  .sources:focus { outline: none; }
  .h-row {
    display: flex;
    align-items: baseline;
    gap: 10px;
  }
  h2 {
    margin: 0;
    font-size: 22px;
    font-weight: 700;
    letter-spacing: -0.02em;
  }
  .sub {
    color: var(--text-2);
    font-size: 15px;
  }
  .notice {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-top: 14px;
    padding: 20px;
    border-radius: 18px;
    background: var(--surface);
  }
  .notice span {
    color: var(--text-2);
    font-size: 15px;
  }
  .retry {
    align-self: flex-start;
    margin-top: 10px;
    height: 40px;
    padding: 0 18px;
    font-size: 15px;
  }
  a.notice:hover {
    background: var(--surface-2);
  }

  .notices {
    margin-top: 14px;
    padding: 14px 18px;
    border-radius: 14px;
    background: rgba(255, 159, 10, 0.12);
    border: 1px solid rgba(255, 159, 10, 0.3);
    font-size: 14px;
  }
  .notices summary {
    cursor: pointer;
  }
  .notices span {
    display: block;
    margin-top: 6px;
    overflow-wrap: anywhere;
    color: #ffd59a;
  }
  .skeleton {
    margin-top: 14px;
    border-radius: 18px;
    background: linear-gradient(90deg, var(--surface) 0%, var(--surface-2) 50%, var(--surface) 100%);
    background-size: 200% 100%;
    animation: shimmer 1.2s linear infinite;
  }
  .best-skel {
    height: 92px;
  }
  @keyframes shimmer {
    to {
      background-position: -200% 0;
    }
  }

  aside {
    flex: 1 1 320px;
    max-width: 420px;
    min-width: 0;
  }
  .about {
    margin-top: 14px;
    padding: 20px;
    border-radius: 18px;
    background: var(--surface);
  }
  .about p {
    margin: 0;
    font-size: 15px;
    line-height: 1.55;
    color: #d1d1d6;
  }
  dl {
    margin: 18px 0 0;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 16px;
    font-size: 14px;
  }
  dt {
    color: var(--text-2);
  }
  dd {
    margin: 2px 0 0;
    font-weight: 500;
  }
  .avatar img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    object-position: center 20%;
  }
  h3 {
    margin: 28px 0 0;
    font-size: 17px;
    font-weight: 700;
  }
  .cast {
    display: flex;
    flex-wrap: wrap;
    gap: 16px;
    margin-top: 12px;
  }
  .person {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    width: 76px;
    text-align: center;
    font-size: 13px;
    font-weight: 500;
  }
  .avatar {
    position: relative;
    overflow: hidden;
    width: 64px;
    height: 64px;
    border-radius: 32px;
    background: linear-gradient(135deg, #48484a, var(--surface-2));
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 18px;
    font-weight: 700;
    color: var(--text-2);
  }
</style>
