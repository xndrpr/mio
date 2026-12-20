<script lang="ts">
  import { untrack } from "svelte";
  import { page } from "$app/state";
  import { goto } from "$app/navigation";
  import PosterCard from "$lib/components/PosterCard.svelte";
  import Segmented from "$lib/components/Segmented.svelte";
  import { getCatalog, type MediaType, type MetaPreview } from "$lib/cinemeta";
  import { posterUrl } from "$lib/play";
  import { GENRES } from "$lib/genres";
  import { animeCatalogs, browsable, addonCatalog, genresOf, shortName, type Catalog } from "$lib/addon";

  type Sort = "top" | "imdbRating" | "year";
  type Kind = MediaType | "anime";

  const type = $derived((page.url.searchParams.get("type") as Kind) || "movie");
  // Anime lists come from the AIOStreams manifest (e.g. Anime Kitsu).
  let animeCats = $state<Catalog[]>([]);
  animeCatalogs().then((c) => (animeCats = browsable(c)));
  const catId = $derived(page.url.searchParams.get("cat") ?? "");
  const animeCat = $derived(animeCats.find((c) => c.id === catId) ?? animeCats[0]);
  const sort = $derived((page.url.searchParams.get("sort") as Sort) || "top");
  const genre = $derived(page.url.searchParams.get("genre") ?? "");

  const YEARS = Array.from({ length: 30 }, (_, i) => String(new Date().getFullYear() - i));

  let items = $state<MetaPreview[]>([]);
  let loading = $state(false);
  let done = $state(false);
  let error = $state<string | null>(null);
  let sentinel = $state<HTMLDivElement>();
  let gen = 0;

  function setParam(next: Partial<{ type: string; sort: string; genre: string; cat: string }>) {
    const q = new URLSearchParams({ type, sort, genre, cat: catId, ...next });
    if (!q.get("genre")) q.delete("genre");
    if (q.get("sort") === "top") q.delete("sort");
    if (!q.get("cat") || q.get("type") !== "anime") q.delete("cat");
    goto(`/discover?${q}`, { replaceState: true, keepFocus: true, noScroll: true });
  }

  async function loadMore() {
    if (loading || done) return;
    loading = true;
    const myGen = gen;
    try {
      let batch: MetaPreview[];
      if (type === "anime") {
        if (!animeCat) return; // catalogs not loaded yet; the reset effect re-runs when they are
        batch = await addonCatalog(animeCat, { genre: genre || undefined, skip: items.length || undefined });
      } else {
        const g = sort === "year" ? genre || YEARS[0] : genre || undefined;
        batch = (await getCatalog(type, sort, { genre: g, skip: items.length || undefined })).map((b) => ({ ...b, type }));
      }
      if (myGen !== gen) return;
      const seen = new Set(items.map((i) => i.id));
      const fresh = batch.filter((b) => !seen.has(b.id)).map((b) => ({ ...b, poster: posterUrl(b.poster) }));
      items = [...items, ...fresh];
      if (batch.length < 20 || !fresh.length) done = true;
    } catch (e) {
      if (myGen === gen) error = String(e);
    } finally {
      if (myGen === gen) loading = false;
    }
  }

  // Reset whenever filters change.
  $effect(() => {
    void [type, sort, genre, type === "anime" && animeCat?.id];
    gen++;
    items = [];
    done = false;
    error = null;
    loading = false;
    untrack(loadMore);
  });

  // Infinite scroll.
  $effect(() => {
    if (!sentinel) return;
    const io = new IntersectionObserver((e) => e[0].isIntersecting && loadMore(), { rootMargin: "800px" });
    io.observe(sentinel);
    return () => io.disconnect();
  });

  const genreOptions = $derived(
    type === "anime" ? genresOf(animeCat) : sort === "year" ? YEARS : GENRES.map((g) => g.label),
  );
</script>

<main>
  <h1>Discover</h1>

  <div class="bar">
    <Segmented
      label="Type" value={type}
      items={[
        { value: "movie", label: "Films" },
        { value: "series", label: "Series" },
        ...(animeCats.length ? [{ value: "anime", label: "Anime" }] : []),
      ]}
      onchange={(v) => setParam({ type: v, sort: "top", genre: v !== "anime" && sort === "year" ? genre : "", cat: "" })}
    />
    {#if type === "anime"}
      {#if animeCats.length > 1}
        <Segmented
          label="List" value={animeCat?.id}
          items={animeCats.map((c) => ({ value: c.id, label: shortName(c) }))}
          onchange={(v) => setParam({ cat: v, genre: "" })}
        />
      {/if}
    {:else}
      <Segmented
        label="List" value={sort}
        items={[{ value: "top", label: "Popular" }, { value: "imdbRating", label: "Top Rated" }, { value: "year", label: "By Year" }]}
        onchange={(v) => setParam({ sort: v, genre: v === "year" ? YEARS[0] : "" })}
      />
    {/if}
  </div>

  {#if genreOptions.length}
  <div class="chips">
    <Segmented
      variant="chips" size="sm" scroll label="Genre"
      value={sort === "year" ? genre || YEARS[0] : genre}
      items={[...(sort === "year" ? [] : [{ value: "", label: "All" }]), ...genreOptions.map((g) => ({ value: g, label: g }))]}
      onchange={(v) => setParam({ genre: v })}
    />
  </div>
  {/if}

  {#if error}
    <p class="msg">Couldn't load this list. {error}</p>
  {/if}

  <div class="grid stagger">
    {#each items as item (item.id)}
      <PosterCard {item} />
    {/each}
    {#if loading}
      {#each Array(items.length ? 6 : 18) as _, i (i)}<div class="skel"></div>{/each}
    {/if}
  </div>

  {#if !loading && !items.length && !error}
    <p class="msg">Nothing here yet.</p>
  {/if}
  <div bind:this={sentinel} class="sentinel"></div>
</main>

<style>
  main {
    padding: 8px 48px 80px;
  }
  h1 {
    margin: 8px 0 22px;
    font-size: 48px;
    font-weight: 800;
    letter-spacing: -0.04em;
  }
  .bar {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
  }
  .chips {
    margin: 16px -48px 0;
  }
  .chips > :global(.seg) {
    padding: 0 48px 4px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(168px, 1fr));
    gap: 28px 20px;
    margin-top: 28px;
  }
  .skel {
    aspect-ratio: 2 / 3;
    border-radius: 12px;
    background: linear-gradient(90deg, var(--surface) 0%, var(--surface-2) 50%, var(--surface) 100%);
    background-size: 200% 100%;
    animation: shimmer 1.2s linear infinite;
  }
  @keyframes shimmer {
    to {
      background-position: -200% 0;
    }
  }
  .msg {
    color: var(--text-2);
    margin-top: 32px;
  }
  .sentinel {
    height: 1px;
  }
</style>
