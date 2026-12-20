<script lang="ts">
  import { page } from "$app/state";
  import { goto } from "$app/navigation";
  import PosterCard from "$lib/components/PosterCard.svelte";
  import Segmented from "$lib/components/Segmented.svelte";
  import { getCatalog, art, isImdb, type MetaPreview } from "$lib/cinemeta";
  import { posterUrl } from "$lib/play";
  import { animeCatalogs, searchable, addonCatalog, type Catalog } from "$lib/addon";

  type Chip = "All" | "Films" | "Series" | "Anime";

  // Anime search comes from the AIOStreams manifest (e.g. Anime Kitsu), when it has one.
  let animeSearch = $state<Catalog | undefined>();
  animeCatalogs().then((c) => (animeSearch = searchable(c)));
  const chips = $derived<Chip[]>(animeSearch ? ["All", "Films", "Series", "Anime"] : ["All", "Films", "Series"]);

  let query = $state(page.url.searchParams.get("q") ?? "");
  let chip = $state<Chip>("All");
  let films = $state<MetaPreview[]>([]);
  let series = $state<MetaPreview[]>([]);
  let anime = $state<MetaPreview[]>([]);
  let loading = $state(false);
  let searched = $state("");
  let input: HTMLInputElement;

  let gen = 0;

  $effect(() => {
    const q = query.trim();
    void animeSearch; // re-run once the manifest's anime search is known
    const my = ++gen;
    if (q.length < 2) {
      films = [];
      series = [];
      anime = [];
      searched = "";
      loading = false;
      return;
    }
    loading = true;
    const timer = setTimeout(() => run(q, my), 160);
    return () => {
      clearTimeout(timer);
      gen++;
    };
  });

  async function run(q: string, my: number) {
    goto(`/search?q=${encodeURIComponent(q)}`, { replaceState: true, keepFocus: true, noScroll: true });
    const [m, s, a] = await Promise.all([
      getCatalog("movie", "top", { search: q }).catch(() => []),
      getCatalog("series", "top", { search: q }).catch(() => []),
      animeSearch ? addonCatalog(animeSearch, { search: q }).catch(() => []) : Promise.resolve([]),
    ]);
    if (my !== gen) return;
    anime = a;
    films = m.map((x) => ({ ...x, type: "movie", poster: posterUrl(x.poster) }));
    series = s.map((x) => ({ ...x, type: "series", poster: posterUrl(x.poster) }));
    searched = q;
    loading = false;
  }

  /** Best overall hit: an exact-ish name match wins, else the first film/series by popularity. */
  const top = $derived.by(() => {
    const pool =
      chip === "Films" ? films
      : chip === "Series" ? series
      : chip === "Anime" ? anime
      : [...films.slice(0, 5), ...series.slice(0, 5), ...anime.slice(0, 5)];
    if (!pool.length) return null;
    const q = searched.toLowerCase();
    return pool.find((p) => p.name.toLowerCase() === q) ?? pool.find((p) => p.name.toLowerCase().startsWith(q)) ?? pool[0];
  });

  const sections = $derived(
    [
      chip === "All" || chip === "Films" ? { title: "Films", items: films.filter((f) => f.id !== top?.id) } : null,
      chip === "All" || chip === "Series" ? { title: "Series", items: series.filter((f) => f.id !== top?.id) } : null,
      chip === "All" || chip === "Anime" ? { title: "Anime", items: anime.filter((f) => f.id !== top?.id) } : null,
    ].filter((s): s is { title: string; items: MetaPreview[] } => !!s && s.items.length > 0),
  );

  $effect(() => {
    input?.focus();
  });
</script>

<main>
  <label class="field" for="q">
    <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="#8E8E93" stroke-width="2.2" stroke-linecap="round" aria-hidden="true"><circle cx="11" cy="11" r="7" /><path d="m20 20-3.5-3.5" /></svg>
    <span class="sr">Search</span>
    <input
      id="q" bind:this={input} bind:value={query} placeholder={animeSearch ? "Films, series and anime" : "Films and series"}
      autocomplete="off" spellcheck="false"
      onkeydown={(e) => e.key === "Enter" && top && goto(`/title/${top.type}/${top.id}`)}
    />
    {#if query}
      <button class="clear" aria-label="Clear search" onclick={() => { query = ""; input.focus(); }}>
        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6 6 18" /></svg>
      </button>
    {/if}
  </label>

  <div class="chips">
    <Segmented
      variant="chips" size="sm" label="Filter" value={chip}
      items={chips.map((c) => ({ value: c, label: c }))}
      onchange={(v) => (chip = v)}
    />
    <div style="flex: 1"></div>
    {#if searched && !loading}<span class="count">{films.length + series.length + anime.length} results</span>{/if}
    {#if loading}<span class="count">Searching…</span>{/if}
  </div>

  {#if top}
    <h2>Top Result</h2>
    <a class="top" href="/title/{top.type}/{top.id}">
      <span class="top-art">
        <img src={top.background ?? (isImdb(top.id) ? art("background", top.id, "medium") : top.poster)} alt="" />
      </span>
      <span class="top-text">
        <span class="top-k">{top.type === "series" ? "Series" : "Film"}{top.genres?.[0] ? " · " + top.genres[0] : ""}</span>
        <span class="top-name">{top.name}</span>
        <span class="top-meta">{[top.releaseInfo, top.imdbRating ? `IMDb ${top.imdbRating}` : ""].filter(Boolean).join(" · ")}</span>
        {#if top.description}<span class="top-desc">{top.description}</span>{/if}
      </span>
      <span class="top-go">Open</span>
    </a>
  {/if}

  {#each sections as sec (sec.title)}
    <section>
      <div class="sec-head">
        <h2>{sec.title}</h2>
        <span class="count">{sec.items.length} result{sec.items.length === 1 ? "" : "s"}</span>
      </div>
      <div class="grid stagger">
        {#each sec.items as item (item.id)}
          <PosterCard {item} />
        {/each}
      </div>
    </section>
  {/each}

  {#if searched && !loading && !films.length && !series.length && !anime.length}
    <p class="empty">No results for “{searched}”.</p>
  {:else if !query}
    <p class="empty">Search films and series by title.</p>
  {/if}
</main>

<style>
  main {
    padding: 8px 48px 80px;
  }
  .field {
    display: flex;
    align-items: center;
    gap: 14px;
    height: 64px;
    padding: 0 20px;
    border-radius: 18px;
    background: var(--surface);
    border: 1px solid var(--line);
  }
  .field:focus-within {
    border-color: rgba(255, 255, 255, 0.35);
  }
  input {
    flex: 1;
    min-width: 0;
    height: 100%;
    border: 0;
    outline: none;
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: 22px;
    font-weight: 500;
    user-select: text;
    -webkit-user-select: text;
  }
  input::placeholder {
    color: #8e8e93;
  }
  .clear {
    width: 26px;
    height: 26px;
    border-radius: 13px;
    border: 0;
    background: rgba(120, 120, 128, 0.4);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0;
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
  }
  .chips {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 16px;
  }
  .count {
    color: var(--text-2);
    font-size: 15px;
  }
  h2 {
    margin: 36px 0 14px;
    font-size: 22px;
    font-weight: 700;
    letter-spacing: -0.02em;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 24px;
    padding: 16px;
    border-radius: 20px;
    background: var(--surface);
    transition: background 0.15s;
  }
  .top:hover {
    background: var(--surface-2);
  }
  .top-art {
    flex: 0 0 300px;
    height: 169px;
    border-radius: 12px;
    overflow: hidden;
    background: var(--surface-2);
  }
  .top-art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .top-text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .top-k {
    font-size: 13px;
    font-weight: 600;
    color: var(--text-2);
  }
  .top-name {
    font-size: 30px;
    font-weight: 800;
    letter-spacing: -0.035em;
  }
  .top-meta {
    font-size: 15px;
    color: var(--text-2);
  }
  .top-desc {
    margin-top: 6px;
    font-size: 15px;
    line-height: 1.45;
    color: #d1d1d6;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .top-go {
    flex: 0 0 auto;
    padding: 12px 22px;
    border-radius: 12px;
    background: var(--text);
    color: #000;
    font-weight: 600;
  }
  .sec-head {
    display: flex;
    align-items: baseline;
    gap: 10px;
    margin: 36px 0 14px;
  }
  .sec-head h2 {
    margin: 0;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(168px, 1fr));
    gap: 28px 20px;
  }
  .empty {
    color: var(--text-2);
    margin-top: 40px;
    font-size: 17px;
  }
</style>
