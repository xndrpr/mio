<script lang="ts">
  import { goto } from "$app/navigation";
  import { settings } from "$lib/settings.svelte";

  // Temporary entry screen until Discover/Search land (step 3).
  let input = $state("");

  function open(e: Event) {
    e.preventDefault();
    const m = input.match(/tt\d{5,}/);
    if (!m) return;
    goto(`/title/${isSeries ? "series" : "movie"}/${m[0]}`);
  }
  let isSeries = $state(false);
</script>

<main>
  <header data-tauri-drag-region>
    <div style="flex: 1" data-tauri-drag-region></div>
    <a href="/settings" class="icon-btn glass" aria-label="Settings">
      <svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="3" /><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z" /></svg>
    </a>
  </header>

  <div class="body">
    <h1>Mio</h1>
    {#if !settings.aiostreamsUrl}
      <a class="notice" href="/settings"><strong>Connect AIOStreams</strong><span>Add your manifest URL to get sources.</span></a>
    {/if}
    <p>Discover and Search come next. For now, open a title:</p>
    <div class="samples">
      <a class="btn-secondary" href="/title/movie/tt0111161">The Shawshank Redemption</a>
      <a class="btn-secondary" href="/title/series/tt0903747">Breaking Bad</a>
    </div>
    <form onsubmit={open}>
      <label for="imdb">IMDb ID or link</label>
      <div class="row">
        <input id="imdb" bind:value={input} placeholder="tt0133093" autocomplete="off" spellcheck="false" />
        <label class="check"><input type="checkbox" bind:checked={isSeries} /> Series</label>
        <button class="btn-primary" type="submit">Open</button>
      </div>
    </form>
  </div>
</main>

<style>
  header {
    display: flex;
    padding: 22px 48px 0 120px;
  }
  .body {
    max-width: 760px;
    margin: 0 auto;
    padding: 80px 48px;
  }
  h1 {
    margin: 0 0 20px;
    font-size: 80px;
    font-weight: 800;
    letter-spacing: -0.045em;
  }
  p {
    color: var(--text-2);
    font-size: 17px;
  }
  .samples {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    margin-bottom: 32px;
  }
  .notice {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-bottom: 20px;
    padding: 20px;
    border-radius: 18px;
    background: var(--surface);
  }
  .notice span {
    color: var(--text-2);
  }
  label {
    display: block;
    font-size: 13px;
    font-weight: 600;
    color: var(--text-2);
    margin-bottom: 8px;
  }
  .row {
    display: flex;
    gap: 12px;
    align-items: center;
  }
  .row input:not([type="checkbox"]) {
    flex: 1;
    height: 52px;
    padding: 0 18px;
    border-radius: 12px;
    border: 1px solid var(--line);
    background: var(--surface);
    color: var(--text);
    font: inherit;
    user-select: text;
    -webkit-user-select: text;
  }
  .check {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 0;
    font-size: 15px;
    color: var(--text);
  }
</style>
