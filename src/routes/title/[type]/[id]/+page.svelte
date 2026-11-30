<script lang="ts">
  import { page } from "$app/state";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { getMeta, episodeLabel, type Meta, type MediaType, type Video } from "$lib/cinemeta";
  import { getAllStreams, type Stream, type Quality } from "$lib/streams";
  import { settings } from "$lib/settings.svelte";
  import { playStream } from "$lib/play";
  import { library, WATCHED } from "$lib/library.svelte";
  import { formatTime } from "$lib/player.svelte";
  import Segmented from "$lib/components/Segmented.svelte";
  import FilterMenu from "$lib/components/FilterMenu.svelte";
  import { personPhoto } from "$lib/people";
  import { invoke } from "@tauri-apps/api/core";
  import { untrack } from "svelte";
  import { LANG_CODES, languageName, withVerifiedLanguages } from "$lib/streams";
  import { fade } from "$lib/fade";
  import { flip } from "svelte/animate";
  import { fly } from "svelte/transition";

  const type = $derived(page.params.type as MediaType);
  const id = $derived(page.params.id as string);

  let meta = $state<Meta | null>(null);
  let metaError = $state<string | null>(null);
  let season = $state<number>(1);
  let episode = $state<Video | null>(null);

  let streams = $state<Stream[]>([]);
  /** Non-playable messages from AIOStreams (e.g. "[❌] Torrentio: …"). */
  let notices = $state<string[]>([]);
  let streamsState = $state<"idle" | "loading" | "ok" | "error">("idle");
  let streamsError = $state("");
  // Source filters ("Any" = no filter).
  const NO_FILTERS = { quality: "Any", hdr: "Any", source: "Any", audio: "Any", codec: "Any", size: "Any", lang: "Any", provider: "Any" };
  let f = $state({ ...NO_FILTERS });
  let instantOnly = $state(false);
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
          const resumeId = library.resumePoint(i)?.videoId;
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
    notices = [];
    f = { ...NO_FILTERS };
    instantOnly = false;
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

  const sizeBucket = (b?: number) =>
    !b ? "" : b < 5e9 ? "Under 5 GB" : b < 15e9 ? "5–15 GB" : b < 40e9 ? "15–40 GB" : "Over 40 GB";

  /** Options for one dimension, with counts, in a sensible order. */
  function optionsFor(get: (s: Stream) => string | string[], order: string[] = []) {
    const count = new Map<string, number>();
    for (const st of streams) {
      const v = get(st);
      for (const x of Array.isArray(v) ? v : [v]) if (x && x !== "Other" && x !== "?") count.set(x, (count.get(x) ?? 0) + 1);
    }
    const rank = (x: string) => (order.includes(x) ? order.indexOf(x) : 100);
    return [...count.entries()]
      .sort((a, b) => rank(a[0]) - rank(b[0]) || b[1] - a[1])
      .map(([value, n]) => ({ value, count: n }));
  }

  // Only confident language info participates in the language filter.
  const confidentLangs = (st: Stream) => (st.languagesUncertain ? [] : st.languages);

  /** Languages found in sources first (your preferred one on top), then every other language. */
  const langOptions = $derived.by(() => {
    const pref = settings.audioLanguage;
    const found = optionsFor(confidentLangs).sort((a, b) => (b.value === pref ? 1 : 0) - (a.value === pref ? 1 : 0));
    const have = new Set(found.map((o) => o.value));
    const rest = Object.keys(LANG_CODES).filter((l) => l !== "Latino" && !have.has(l)).sort();
    const ordered = pref && !have.has(pref) ? [pref, ...rest.filter((l) => l !== pref)] : rest;
    return [...found, ...ordered.map((value) => ({ value, count: 0 }))];
  });


  const filterDefs = $derived([
    { key: "quality", label: "Quality", options: optionsFor((x) => x.quality, ["4K", "1080p", "720p", "SD"]) },
    { key: "hdr", label: "HDR", options: optionsFor((x) => x.hdrType, ["Dolby Vision", "HDR10+", "HDR10", "HDR", "SDR"]) },
    { key: "lang", label: "Language", options: langOptions },
    { key: "audio", label: "Audio", options: optionsFor((x) => x.audioFormat, ["Atmos", "TrueHD", "DTS-HD MA", "DTS-X", "DTS", "DD+", "DD", "AAC", "FLAC"]) },
    { key: "source", label: "Source", options: optionsFor((x) => x.source, ["REMUX", "BluRay", "WEB-DL", "WEBRip", "HDTV"]) },
    { key: "codec", label: "Codec", options: optionsFor((x) => x.codec, ["HEVC", "AV1", "H.264"]) },
    { key: "size", label: "Size", options: optionsFor((x) => sizeBucket(x.size), ["Under 5 GB", "5–15 GB", "15–40 GB", "Over 40 GB"]) },
    { key: "provider", label: "Addon", options: optionsFor((x) => x.provider) },
  ] as { key: keyof typeof NO_FILTERS; label: string; options: { value: string; count: number }[] }[]);

  // ---- Real audio tracks: read from the files themselves (Instant/cached sources only,
  // so nothing new gets downloaded to TorBox). Runs automatically when you pick a language.
  const canProbe = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
  let checking = $state<{ done: number; total: number } | null>(null);
  const unchecked = $derived(streams.filter((x) => x.cached && !x.languagesVerified));

  async function checkAudio(limit = 12) {
    if (checking || !canProbe) return;
    const targets = unchecked.slice(0, limit);
    if (!targets.length) return;
    const sid = streamId;
    checking = { done: 0, total: targets.length };
    const queue = [...targets];
    const worker = async () => {
      while (queue.length) {
        const t = queue.shift()!;
        try {
          const tracks = await invoke<{ lang?: string }[]>("probe_audio_tracks", { url: t.url });
          if (streamId !== sid) return;
          const named = [...new Set(tracks.map((x) => languageName(x.lang)).filter(Boolean))];
          streams = streams.map((x) => (x.key === t.key ? withVerifiedLanguages(x, named) : x));
        } catch {
          /* unreachable source: leave it unverified */
        }
        if (checking) checking = { ...checking, done: checking.done + 1 };
      }
    };
    await Promise.all([worker(), worker(), worker()]);
    checking = null;
  }

  $effect(() => {
    if (f.lang !== "Any") untrack(() => checkAudio());
  });

  const anyCached = $derived(streams.some((x) => x.cached));
  const multiProvider = $derived(new Set(streams.map((x) => x.provider)).size > 1);
  const filtersActive = $derived(instantOnly || Object.values(f).some((v) => v !== "Any"));

  const visible = $derived(
    streams.filter(
      (x) =>
        (f.quality === "Any" || x.quality === f.quality) &&
        (f.hdr === "Any" || x.hdrType === f.hdr) &&
        (f.source === "Any" || x.source === f.source) &&
        (f.audio === "Any" || x.audioFormat === f.audio) &&
        (f.codec === "Any" || x.codec === f.codec) &&
        (f.size === "Any" || sizeBucket(x.size) === f.size) &&
        (f.lang === "Any" || confidentLangs(x).includes(f.lang)) &&
        (f.provider === "Any" || x.provider === f.provider) &&
        (!instantOnly || x.cached),
    ),
  );

  /** Short audio-language summary for a source row. */
  const langLine = (x: Stream) => {
    if (x.languagesUncertain) return `Multi · ${x.languages.length} languages listed`;
    if (!x.languages.length) return x.multiAudio ? "Multi audio" : "";
    const shown = x.languages.slice(0, 4).join(", ");
    return x.languages.length > 4 ? `${shown} +${x.languages.length - 4}` : shown;
  };
  const best = $derived(streams[0] ?? null);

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
      lang: f.lang !== "Any" ? f.lang : undefined,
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
    document.getElementById("sources")?.scrollIntoView({ behavior: "smooth", block: "start" });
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
      <div class="sources" id="sources">
        <div class="h-row">
          <h2>Sources</h2>
          {#if subtitleLine}<span class="sub">for {subtitleLine}</span>{/if}
        </div>

        {#if notices.length}
          <div class="notices" role="status">
            <strong>Messages from AIOStreams</strong>
            {#each notices.slice(0, 6) as n, i (i)}<span>{n}</span>{/each}
          </div>
        {/if}

        {#if !settings.allSources.length}
          <a class="notice" href="/settings">
            <strong>Connect AIOStreams</strong>
            <span>Add your AIOStreams manifest URL in Settings to see sources.</span>
          </a>
        {:else if streamsState === "loading"}
          <div class="skeleton best-skel"></div>
          <div class="skeleton list-skel"></div>
        {:else if streamsState === "error"}
          <div class="notice">
            <strong>Couldn't load sources</strong><span>{streamsError}</span>
            <button class="btn-secondary retry" onclick={() => (retry += 1)}>Try again</button>
          </div>
        {:else if streamsState === "ok" && !streams.length}
          <div class="notice">
            <strong>No sources found</strong>
            <span>
              AIOStreams returned an empty list for this title. If that happens for every title, the problem is in your
              AIOStreams configuration: usually an expired debrid (TorBox) key, or filters that exclude everything.
            </span>
          </div>
        {:else if best}
          <button class="best" onclick={() => play(best)}>
            <span class="best-play">
              <svg width="18" height="18" viewBox="0 0 24 24" fill="#000" aria-hidden="true"><path d="M6 3.5v17l15-8.5z" /></svg>
            </span>
            <span class="best-text">
              <span class="best-k">{resumeAt ? `Resume from ${formatTime(resumeAt)} · ` : ""}Best Match{best.cached ? " · Instant" : ""}</span>
              <span class="best-label">{best.label}</span>
              <span class="best-meta">{best.meta}{#if langLine(best)}<span class="lang"> · {langLine(best)}</span>{/if}</span>
            </span>
          </button>

          {#if streams.length > 1}
            <div class="filters">
              {#each filterDefs as d (d.key)}
                {#if d.options.length > 1 || f[d.key] !== "Any"}
                  <FilterMenu label={d.label} value={f[d.key]} options={d.options} onchange={(v) => (f[d.key] = v)} />
                {/if}
              {/each}
              {#if anyCached}
                <button class="toggle" class:on={instantOnly} aria-pressed={instantOnly} onclick={() => (instantOnly = !instantOnly)}>
                  <svg width="12" height="12" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M13 2 4 14h7l-1 8 9-12h-7z" /></svg>Instant
                </button>
              {/if}
              {#if canProbe && unchecked.length && !checking}
                <button class="toggle" onclick={() => checkAudio()} title="Read the real audio tracks of Instant sources">
                  <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M11 5 6 9H3v6h3l5 4z" /><path d="M15.5 8.5a5 5 0 0 1 0 7" /></svg>Check audio
                </button>
              {/if}
              {#if filtersActive}
                <button class="reset" onclick={() => { f = { ...NO_FILTERS }; instantOnly = false; }}>Reset</button>
              {/if}
            </div>
          {/if}

          {#if checking}
            <div class="checking" role="status">
              <span class="spin" aria-hidden="true"></span>
              Checking audio tracks of Instant sources… {checking.done}/{checking.total}
            </div>
          {:else if f.lang !== "Any" && !visible.length}
            <div class="checking" role="status">
              No checked source has {f.lang} audio{unchecked.length ? "" : ". Try a source that isn't Instant, or another release"}.
              {#if canProbe && unchecked.length}
                <button class="link" onclick={() => checkAudio(24)}>Check {Math.min(unchecked.length, 24)} more</button>
              {/if}
            </div>
          {/if}

          <div class="count">{visible.length} source{visible.length === 1 ? "" : "s"}</div>
          <div class="list">
            {#each visible as s, i (s.key)}
              <button
                class="row" onclick={() => play(s)}
                animate:flip={{ duration: 320, easing: (t) => 1 - Math.pow(1 - t, 3) }}
                in:fly={{ y: 8, duration: 260, delay: Math.min(i, 10) * 18 }} title={s.filename ?? s.raw.description ?? ""}>
                <span class="badge" class:hi={s.quality === "4K"}>{s.quality}</span>
                <span class="row-text">
                  <span class="row-label">{s.label}{#if multiProvider}<span class="prov">{s.provider}</span>{/if}</span>
                  <span class="row-meta">{s.meta}</span>
                  {#if langLine(s)}
                    <span class="row-lang">
                      <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M11 5 6 9H3v6h3l5 4z" /><path d="M15.5 8.5a5 5 0 0 1 0 7" /></svg>
                      {langLine(s)}
                      {#if s.languagesVerified}<span class="verified" title="Checked from the file's audio tracks">✓ verified</span>{/if}
                    </span>
                  {/if}
                </span>
                {#if s.cached}<span class="instant" title="Cached on TorBox">Instant</span>{/if}
                <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="#8e8e93" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9 6l6 6-6 6" /></svg>
              </button>
            {/each}
          </div>
        {/if}
      </div>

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
    min-height: 720px;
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
    animation: fade 0.6s ease;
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
    background: linear-gradient(180deg, rgba(0, 0, 0, 0) 0%, rgba(0, 0, 0, 0.75) 60%, #000 100%);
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
    animation: rise-in 0.7s var(--ease-out) both;
    position: relative;
    z-index: 2;
    max-width: 640px;
    padding: 170px 48px 110px;
  }
  .eyebrow {
    font-size: 15px;
    font-weight: 600;
    color: rgba(245, 245, 247, 0.8);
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

  .episodes {
    position: relative;
    z-index: 3;
    margin-top: -60px;
    padding-left: 48px;
  }
  .filters {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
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
    background: var(--text);
  }
  .ep-art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .ep.current .ep-art::after {
    opacity: 1;
    box-shadow: inset 0 0 0 3px var(--text);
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

  .best {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 18px;
    margin-top: 14px;
    padding: 20px;
    border-radius: 18px;
    border: 1px solid rgba(255, 255, 255, 0.1);
    background: linear-gradient(135deg, var(--surface-2) 0%, var(--surface) 100%);
    text-align: left;
    transition: border-color 0.15s;
  }
  .best:hover {
    border-color: rgba(255, 255, 255, 0.3);
  }
  .best-play {
    flex: 0 0 52px;
    width: 52px;
    height: 52px;
    border-radius: 26px;
    background: var(--text);
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .best-text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .best-k {
    font-size: 13px;
    font-weight: 600;
    color: var(--text-2);
  }
  .best-label {
    font-size: 19px;
    font-weight: 700;
    margin-top: 2px;
  }
  .best-meta {
    font-size: 14px;
    color: var(--text-2);
    margin-top: 4px;
  }
  .filters {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin-top: 20px;
  }
  .toggle,
  .reset {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 34px;
    padding: 0 14px;
    border: 0;
    border-radius: 999px;
    background: rgba(120, 120, 128, 0.16);
    color: var(--text-2);
    font-size: 14px;
    font-weight: 600;
    transition: background 0.2s ease, color 0.2s ease, transform 0.15s ease;
  }
  .toggle:hover,
  .reset:hover {
    background: rgba(120, 120, 128, 0.3);
    color: var(--text);
  }
  .toggle.on {
    background: var(--text);
    color: #000;
  }
  .toggle:active,
  .reset:active {
    transform: scale(0.96);
  }
  .reset {
    background: transparent;
  }
  .notices {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-top: 14px;
    padding: 14px 18px;
    border-radius: 14px;
    background: rgba(255, 159, 10, 0.12);
    border: 1px solid rgba(255, 159, 10, 0.3);
    font-size: 14px;
  }
  .notices span {
    color: #ffd59a;
  }
  .checking {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 14px;
    padding: 12px 16px;
    border-radius: 12px;
    background: var(--surface);
    color: var(--text-2);
    font-size: 14px;
  }
  .checking .link {
    margin-left: auto;
    border: 0;
    background: none;
    color: var(--text);
    font-weight: 600;
    font-size: 14px;
  }
  .spin {
    width: 14px;
    height: 14px;
    border-radius: 50%;
    border: 2px solid rgba(255, 255, 255, 0.2);
    border-top-color: var(--text);
    animation: spin 0.8s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .prov {
    margin-left: 8px;
    padding: 1px 6px;
    border-radius: 5px;
    background: rgba(255, 255, 255, 0.1);
    color: var(--text-2);
    font-size: 11px;
    font-weight: 700;
    vertical-align: 2px;
  }
  .verified {
    margin-left: 6px;
    color: #9fe3b0;
    font-size: 12px;
    font-weight: 600;
  }
  .row-lang {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 3px;
    font-size: 13px;
    color: #d1d1d6;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .row-lang svg {
    flex: 0 0 auto;
    color: var(--text-2);
  }
  .lang {
    color: #d1d1d6;
  }
  .count {
    margin: 22px 4px 10px;
    font-size: 14px;
    color: var(--text-2);
  }
  .list {
    border-radius: 16px;
    overflow: hidden;
    background: var(--surface);
  }
  .row {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 14px 18px;
    border: 0;
    border-top: 1px solid rgba(255, 255, 255, 0.08);
    background: transparent;
    text-align: left;
  }
  .row:first-child {
    border-top: 0;
  }
  .row:hover {
    background: rgba(255, 255, 255, 0.05);
  }
  .badge {
    flex: 0 0 56px;
    text-align: center;
    padding: 4px 0;
    border-radius: 6px;
    background: rgba(120, 120, 128, 0.3);
    font-size: 12px;
    font-weight: 700;
  }
  .badge.hi {
    background: var(--text);
    color: #000;
  }
  .row-text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .row-label {
    font-size: 16px;
    font-weight: 500;
  }
  .row-meta {
    font-size: 14px;
    color: var(--text-2);
    margin-top: 2px;
  }
  .row-label,
  .row-meta {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .instant {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-2);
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
  .list-skel {
    height: 220px;
    margin-top: 22px;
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
