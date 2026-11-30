<script lang="ts">
  import Nav from "$lib/components/Nav.svelte";
  import Shelf from "$lib/components/Shelf.svelte";
  import PosterCard from "$lib/components/PosterCard.svelte";
  import ContinueCard from "$lib/components/ContinueCard.svelte";
  import { library } from "$lib/library.svelte";

  type Filter = "All" | "Films" | "Series";
  let filter = $state<Filter>("All");

  const list = $derived(
    library.list.filter((i) => filter === "All" || (filter === "Films" ? i.type === "movie" : i.type === "series")),
  );
</script>

<Nav />

<main>
  <h1>Library</h1>

  {#if library.continueWatching.length}
    <div class="cw">
      <Shelf title="Continue Watching">
        {#each library.continueWatching as p (p.metaId)}
          <ContinueCard {p} />
        {/each}
      </Shelf>
    </div>
  {/if}

  <section>
    <div class="head">
      <h2>My List</h2>
      <div class="chips">
        {#each ["All", "Films", "Series"] as f (f)}
          <button class="pill" class:on={filter === f} aria-pressed={filter === f} onclick={() => (filter = f as Filter)}>{f}</button>
        {/each}
      </div>
    </div>

    {#if list.length}
      <div class="grid">
        {#each list as item (item.id)}
          <PosterCard item={item} />
        {/each}
      </div>
    {:else}
      <div class="empty">
        <strong>{library.list.length ? "Nothing in this filter" : "Your list is empty"}</strong>
        <span>Use <b>My List</b> on any film or series to keep it here.</span>
        <a class="btn-secondary" href="/discover">Browse Discover</a>
      </div>
    {/if}
  </section>
</main>

<style>
  main {
    padding: 8px 0 80px;
  }
  h1 {
    margin: 8px 48px 0;
    font-size: 48px;
    font-weight: 800;
    letter-spacing: -0.04em;
  }
  .cw :global(section) {
    padding-top: 28px;
  }
  section {
    padding: 44px 48px 0;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 16px;
    flex-wrap: wrap;
  }
  h2 {
    margin: 0;
    font-size: 22px;
    font-weight: 700;
    letter-spacing: -0.02em;
  }
  .chips {
    display: flex;
    gap: 8px;
  }
  .pill {
    height: 32px;
    padding: 0 14px;
    border-radius: 999px;
    border: 0;
    background: rgba(120, 120, 128, 0.24);
    font-weight: 600;
    font-size: 14px;
  }
  .pill.on {
    background: var(--text);
    color: #000;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(168px, 1fr));
    gap: 28px 20px;
    margin-top: 18px;
  }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 8px;
    margin-top: 18px;
    padding: 28px;
    border-radius: 18px;
    background: var(--surface);
  }
  .empty span {
    color: var(--text-2);
    margin-bottom: 8px;
  }
  .empty b {
    color: var(--text);
  }
</style>
