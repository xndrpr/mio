<script lang="ts">
  import { goto } from "$app/navigation";

  // Temporary spike screen: paste a direct stream URL (e.g. a TorBox link from AIOStreams).
  const TEST_URL = "https://test-videos.co.uk/vids/jellyfish/mkv/1080/Jellyfish_1080_10s_30MB.mkv";
  const saved = localStorage.getItem("mio:spike-url") ?? "";
  // Drop the old dead test link if it was saved.
  let url = $state(saved.includes("download.blender.org") ? TEST_URL : saved || TEST_URL);

  function play(e: Event) {
    e.preventDefault();
    if (!url.trim()) return;
    localStorage.setItem("mio:spike-url", url.trim());
    goto(`/play?url=${encodeURIComponent(url.trim())}&title=Player%20test`);
  }
</script>

<main data-tauri-drag-region>
  <h1>Mio</h1>
  <p>Player test. Paste a direct stream URL — a TorBox link from AIOStreams, or any MKV/MP4.</p>
  <form onsubmit={play}>
    <label for="u" class="sr">Stream URL</label>
    <input id="u" bind:value={url} placeholder="https://…" autocomplete="off" spellcheck="false" />
    <button class="btn-primary" type="submit">
      <svg width="16" height="16" viewBox="0 0 24 24" fill="#000" aria-hidden="true"><path d="M6 3.5v17l15-8.5z" /></svg>Play
    </button>
  </form>
  <button class="link" onclick={() => (url = TEST_URL)}>
    Use a public test video
  </button>
</main>

<style>
  main {
    min-height: 100vh;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    justify-content: center;
    padding: 48px;
    max-width: 880px;
    margin: 0 auto;
  }
  h1 {
    margin: 0;
    font-size: 80px;
    font-weight: 800;
    letter-spacing: -0.045em;
  }
  p {
    color: var(--text-2);
    font-size: 19px;
  }
  form {
    display: flex;
    gap: 12px;
    margin-top: 12px;
  }
  input {
    flex: 1;
    height: 52px;
    padding: 0 18px;
    border-radius: 12px;
    border: 1px solid var(--line);
    background: var(--surface);
    color: var(--text);
    font: inherit;
    font-size: 16px;
    user-select: text;
    -webkit-user-select: text;
  }
  .link {
    align-self: flex-start;
    margin-top: 14px;
    border: 0;
    background: none;
    color: var(--text-2);
    font-size: 15px;
    padding: 0;
  }
  .link:hover {
    color: var(--text);
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
  }
</style>
