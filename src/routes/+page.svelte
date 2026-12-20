<script lang="ts">
  import Atmosphere from "$lib/components/Atmosphere.svelte";
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import Shelf from "$lib/components/Shelf.svelte";
  import PosterCard from "$lib/components/PosterCard.svelte";
  import ContinueCard from "$lib/components/ContinueCard.svelte";
  import { library } from "$lib/library.svelte";
  import { getCatalog, art, type MetaPreview } from "$lib/cinemeta";
  import { playBest, posterUrl } from "$lib/play";
  import { GENRES } from "$lib/genres";
  import { animeCatalogs, browsable, addonCatalog, shortName } from "$lib/addon";
  import { fade } from "$lib/fade";

  let movies = $state<MetaPreview[]>([]);
  let series = $state<MetaPreview[]>([]);

  // Anime from the AIOStreams manifest (e.g. Anime Kitsu "Trending"), when available.
  let anime = $state<MetaPreview[]>([]);
  let animeTitle = $state("Anime");
  animeCatalogs().then(async (cats) => {
    const c = browsable(cats)[0];
    if (!c) return;
    animeTitle = `${shortName(c)} Anime`;
    anime = await addonCatalog(c).catch(() => []);
  });
  let error = $state<string | null>(null);

  let heroIndex = $state(0);
  let heroPaused = $state(false);
  let starting = $state(false);

  const hero = $derived.by(() => {
    const picks: MetaPreview[] = [];
    for (let i = 0; i < 4; i++) {
      if (movies[i]) picks.push(movies[i]);
      if (series[i] && i < 2) picks.push(series[i]);
    }
    return picks.filter((m) => m.background || m.id).slice(0, 6);
  });
  const current = $derived(hero[heroIndex] ?? null);

  onMount(() => {
    Promise.all([getCatalog("movie"), getCatalog("series")])
      .then(([m, s]) => {
        movies = m.map((x) => ({ ...x, type: "movie", poster: posterUrl(x.poster) }));
        series = s.map((x) => ({ ...x, type: "series", poster: posterUrl(x.poster) }));
      })
      .catch((e) => (error = String(e)));

    const t = setInterval(() => {
      if (!heroPaused && hero.length) heroIndex = (heroIndex + 1) % hero.length;
    }, 9000);
    return () => clearInterval(t);
  });

  async function heroPlay() {
    if (!current) return;
    if (current.type === "series") {
      goto(`/title/series/${current.id}`);
      return;
    }
    starting = true;
    await playBest({ type: "movie", metaId: current.id, videoId: current.id, name: current.name });
    starting = false;
  }

  let logoFailed = $state<Record<string, boolean>>({});
</script>

<main>
  <section class="hero" onmouseenter={() => (heroPaused = true)} onmouseleave={() => (heroPaused = false)} aria-label="Featured">
    {#each hero as h, i (h.id)}
      <img
        class="backdrop" class:shown={i === heroIndex}
        src={(h.background ?? art("background", h.id)).replace("/medium/", "/large/")}
        alt="" loading={i === 0 ? "eager" : "lazy"}
      />
    {/each}
    <div class="shade-left"></div>
    <Atmosphere />
    <div class="shade-bottom"></div>

    {#if current}
      {#key current.id}
        <div class="hero-body">
          <div class="eyebrow">{current.type === "series" ? "Series" : "Film"}{current.genres?.[0] ? " · " + current.genres[0] : ""}</div>
          {#if current.logo && !logoFailed[current.id]}
            <img class="logo" src={current.logo.replace("/medium/", "/large/")} alt={current.name}
              onerror={() => (logoFailed = { ...logoFailed, [current.id]: true })} />
          {:else}
            <h1>{current.name}</h1>
          {/if}
          {#if current.description}<p class="desc">{current.description}</p>{/if}
          <div class="facts">
            {#each [current.genres?.slice(0, 2).join(", "), current.releaseInfo, current.runtime, current.imdbRating ? `IMDb ${current.imdbRating}` : ""].filter(Boolean) as f, i (i)}
              {#if i > 0}<span aria-hidden="true">·</span>{/if}<span>{f}</span>
            {/each}
          </div>
          <div class="actions">
            <button class="btn-primary" onclick={heroPlay} disabled={starting}>
              <svg width="16" height="16" viewBox="0 0 24 24" fill="#000" aria-hidden="true"><path d="M6 3.5v17l15-8.5z" /></svg>
              {starting ? "Finding a source…" : current.type === "movie" && library.resumeAt(current.id) ? "Resume" : "Play"}
            </button>
            <a class="btn-secondary" href="/title/{current.type}/{current.id}">Details</a>
          </div>
        </div>
      {/key}
      <div class="dots" role="tablist" aria-label="Featured titles">
        {#each hero as h, i (h.id)}
          <button role="tab" aria-selected={i === heroIndex} aria-label={h.name} class:on={i === heroIndex} onclick={() => (heroIndex = i)}></button>
        {/each}
      </div>
    {/if}
  </section>

  {#if error}
    <p class="error">Couldn't load the catalog: {error}</p>
  {/if}

  <div class="rows">
    {#if library.continueWatching.length}
      <Shelf title="Up Next">
        {#each library.continueWatching as p (p.metaId)}
          <ContinueCard {p} />
        {/each}
      </Shelf>
    {/if}

    <Shelf title="Top Films" note="from Cinemeta" seeAll="/discover?type=movie">
      {#each movies.slice(0, 10) as m, i (m.id)}
        <PosterCard item={m} rank={i + 1} width={250} />
      {:else}
        {#each Array(6) as _, i (i)}<div class="skel poster-skel" style="flex: 0 0 186px"></div>{/each}
      {/each}
    </Shelf>

    <Shelf title="Trending Series" seeAll="/discover?type=series">
      {#each series.slice(0, 14) as s (s.id)}
        <a class="wide" href="/title/series/{s.id}">
          <span class="wide-art lift">
            <img src={s.background ?? art("background", s.id, "medium")} alt="" loading="lazy" use:fade />
            <span class="wide-shade"></span>
            <span class="wide-title">{s.name}</span>
          </span>
          <span class="wide-meta">{[s.genres?.[0], s.releaseInfo].filter(Boolean).join(" · ")}</span>
        </a>
      {:else}
        {#each Array(4) as _, i (i)}<div class="skel wide-skel"></div>{/each}
      {/each}
    </Shelf>

    {#if library.list.length}
      <Shelf title="My List" seeAll="/library">
        {#each library.list.slice(0, 20) as item (item.id)}
          <PosterCard {item} width={180} />
        {/each}
      </Shelf>
    {/if}

    {#if anime.length}
      <Shelf title={animeTitle} seeAll="/discover?type=anime">
        {#each anime.slice(0, 20) as a (a.id)}
          <PosterCard item={a} width={180} />
        {/each}
      </Shelf>
    {/if}

    <Shelf title="Popular Films" seeAll="/discover?type=movie">
      {#each movies.slice(10, 30) as m (m.id)}
        <PosterCard item={m} width={180} />
      {/each}
    </Shelf>

    <section class="genres">
      <h2>Browse by Genre</h2>
      <div class="genre-grid stagger">
        {#each GENRES.slice(0, 12) as g (g.label)}
          <a href="/discover?type=movie&genre={encodeURIComponent(g.label)}" style="background: {g.bg}">{g.label}</a>
        {/each}
      </div>
    </section>
  </div>
</main>

<style>
  .hero {
    position: relative;
    height: min(780px, 86vh);
    min-height: 560px;
    overflow: hidden;
    background: #0b0e12;
  }
  .backdrop {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    object-position: center 25%;
    opacity: 0;
    transition: opacity 0.32s ease;
  }
  .backdrop.shown {
    opacity: 1;
  }
  .shade-left {
    position: absolute;
    inset: 0;
    background: linear-gradient(90deg, rgba(0, 0, 0, 0.78) 0%, rgba(0, 0, 0, 0.35) 38%, rgba(0, 0, 0, 0) 62%);
  }
  .shade-bottom {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 340px;
    background: linear-gradient(180deg, rgba(0, 0, 0, 0) 0%, rgba(0, 0, 0, 0.7) 55%, var(--bg) 100%);
  }
  .hero-body {
    position: absolute;
    z-index: 2;
    left: 48px;
    bottom: 130px;
    max-width: 600px;
    animation: rise-in 0.16s var(--ease-out);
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
    margin-top: 12px;
    max-width: 460px;
    max-height: 150px;
    object-fit: contain;
    object-position: left bottom;
  }
  .desc {
    margin: 18px 0 0;
    font-size: 18px;
    line-height: 1.45;
    color: rgba(245, 245, 247, 0.86);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .facts {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 14px;
    font-size: 15px;
    color: rgba(245, 245, 247, 0.75);
  }
  .actions {
    display: flex;
    gap: 12px;
    margin-top: 26px;
  }
  .btn-primary:disabled {
    opacity: 0.7;
  }
  .dots {
    position: absolute;
    z-index: 2;
    right: 48px;
    bottom: 136px;
    display: flex;
    gap: 8px;
  }
  .dots button {
    width: 8px;
    height: 8px;
    padding: 0;
    border: 0;
    border-radius: 4px;
    background: rgba(245, 245, 247, 0.35);
    transition: width 0.3s ease, background 0.3s;
  }
  .dots button.on {
    width: 24px;
    background: var(--highlight);
    box-shadow: 0 0 12px rgba(var(--glow), 0.6);
  }

  .rows {
    position: relative;
    z-index: 3;
    margin-top: -90px;
    padding-bottom: 80px;
  }
  .rows > :global(section:first-child) {
    padding-top: 0;
  }

  .wide {
    flex: 0 0 340px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .wide-art {
    position: relative;
    display: block;
    height: 191px;
    border-radius: 14px;
    overflow: hidden;
    background: var(--surface-2);
  }
  .wide-art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .wide-shade {
    position: absolute;
    inset: 0;
    background: linear-gradient(180deg, rgba(0, 0, 0, 0) 40%, rgba(0, 0, 0, 0.75) 100%);
  }
  .wide-title {
    position: absolute;
    left: 14px;
    right: 14px;
    bottom: 12px;
    font-weight: 800;
    font-size: 22px;
    letter-spacing: -0.035em;
    line-height: 1.05;
  }
  .wide-meta {
    font-size: 14px;
    color: var(--text-2);
  }

  .genres {
    padding: 48px 48px 0;
  }
  .genres h2 {
    margin: 0;
    font-size: 22px;
    font-weight: 700;
    letter-spacing: -0.02em;
  }
  .genre-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
    gap: 16px;
    margin-top: 14px;
  }
  .genre-grid a {
    display: flex;
    align-items: flex-end;
    height: 112px;
    padding: 16px;
    box-sizing: border-box;
    border-radius: 14px;
    font-weight: 700;
    font-size: 20px;
    letter-spacing: -0.02em;
    transition: transform 0.18s var(--spring), filter 0.25s ease;
  }
  .genre-grid a:hover {
    transform: translateY(-4px);
    filter: brightness(1.18);
  }
  .genre-grid a:active {
    transform: scale(0.97);
    transition-duration: 0.15s;
  }

  .skel {
    border-radius: 12px;
    background: linear-gradient(90deg, var(--surface) 0%, var(--surface-2) 50%, var(--surface) 100%);
    background-size: 200% 100%;
    animation: shimmer 1.2s linear infinite;
  }
  .poster-skel {
    height: 279px;
  }
  .wide-skel {
    flex: 0 0 340px;
    height: 191px;
  }
  @keyframes shimmer {
    to {
      background-position: -200% 0;
    }
  }
  .error {
    padding: 0 48px;
    color: #ffb4a8;
  }
</style>
