<script lang="ts">
  import { untrack } from "svelte";
  import { page } from "$app/state";
  import { goto } from "$app/navigation";
  import Nav from "$lib/components/Nav.svelte";
  import PosterCard from "$lib/components/PosterCard.svelte";
  import Segmented from "$lib/components/Segmented.svelte";
  import { getCatalog, type MediaType, type MetaPreview } from "$lib/cinemeta";
  import { posterUrl } from "$lib/play";
  import { GENRES } from "$lib/genres";

  type Sort = "top" | "imdbRating" | "year";

  const type = $derived((page.url.searchParams.get("type") as MediaType) || "movie");
  const sort = $derived((page.url.searchParams.get("sort") as Sort) || "top");
  const genre = $derived(page.url.searchParams.get("genre") ?? "");

  const YEARS = Array.from({ length: 30 }, (_, i) => String(new Date().getFullYear() - i));

  let items = $state<MetaPreview[]>([]);
  let loading = $state(false);
  let done = $state(false);
  let error = $state<string | null>(null);
  let sentinel = $state<HTMLDivElement>();
  let gen = 0;

  function setParam(next: Partial<{ type: string; sort: string; genre: string }>) {
    const q = new URLSearchParams({ type, sort, genre, ...next });
    if (!q.get("genre")) q.delete("genre");
    if (q.get("sort") === "top") q.delete("sort");
    goto(`/discover?${q}`, { replaceState: true, keepFocus: true, noScroll: true });
  }

  async function loadMore() {
    if (loading || done) return;
    loading = true;
    const myGen = gen;
    try {
      const g = sort === "year" ? genre || YEARS[0] : genre || undefined;
      const batch = await getCatalog(type, sort, { genre: g, skip: items.length || undefined });
      if (myGen !== gen) return;
      const seen = new Set(items.map((i) => i.id));
      const fresh = batch.filter((b) => !seen.has(b.id)).map((b) => ({ ...b, type, poster: posterUrl(b.poster) }));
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
    void [type, sort, genre];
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

  const genreOptions = $derived(sort === "year" ? YEARS : GENRES.map((g) => g.label));
</script>

<Nav />

<main>
  <h1>Discover</h1>

  <div class="bar">
    <Segmented
      label="Type" value={type}
      items={[{ value: "movie", label: "Films" }, { value: "series", label: "Series" }]}
      onchange={(v) => setParam({ type: v, genre: sort === "year" ? genre : "" })}
    />
    <Segmented
      label="List" value={sort}
      items={[{ value: "top", label: "Popular" }, { value: "imdbRating", label: "Top Rated" }, { value: "year", label: "By Year" }]}
      onchange={(v) => setParam({ sort: v, genre: v === "year" ? YEARS[0] : "" })}
    />
  </div>

  <div class="chips">
    <Segmented
      variant="chips" size="sm" scroll label="Genre"
      value={sort === "year" ? genre || YEARS[0] : genre}
      items={[...(sort === "year" ? [] : [{ value: "", label: "All" }]), ...genreOptions.map((g) => ({ value: g, label: g }))]}
      onchange={(v) => setParam({ genre: v })}
    />
  </div>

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
