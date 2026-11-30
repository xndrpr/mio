<script lang="ts">
  import { settings, normalizeManifestUrl } from "$lib/settings.svelte";
  import { getManifest, LANG_CODES } from "$lib/streams";

  let input = $state(settings.aiostreamsUrl);
  let status = $state<{ ok: boolean; text: string } | null>(null);
  let testing = $state(false);
  let reveal = $state(false);

  async function save(e: Event) {
    e.preventDefault();
    const url = normalizeManifestUrl(input);
    if (!url) {
      settings.aiostreamsUrl = "";
      status = null;
      return;
    }
    testing = true;
    status = null;
    try {
      const m = await getManifest(url);
      settings.aiostreamsUrl = url;
      input = url;
      status = { ok: true, text: `Connected to ${m.name}${m.version ? " " + m.version : ""}` };
    } catch (err) {
      status = { ok: false, text: `Couldn't reach that addon (${err instanceof Error ? err.message : err}). Check the URL.` };
    } finally {
      testing = false;
    }
  }

  const masked = $derived(
    settings.aiostreamsUrl ? settings.aiostreamsUrl.replace(/^(https?:\/\/[^/]+\/).{8,}(\/manifest\.json)$/, "$1••••••••$2") : "",
  );
</script>

<main>

  <h1>Settings</h1>

  <section class="card">
    <h2>Streams</h2>
    <p class="hint">
      Paste your AIOStreams manifest URL. It already carries your TorBox setup, so Mio never needs your TorBox key.
      In AIOStreams, open your configuration and copy the install / manifest link.
    </p>
    <form onsubmit={save}>
      <label for="aio">AIOStreams manifest URL</label>
      <div class="row">
        <input
          id="aio" type={reveal ? "text" : "password"} bind:value={input}
          placeholder="https://…/stremio/…/manifest.json" autocomplete="off" spellcheck="false"
        />
        <button type="button" class="btn-secondary small" onclick={() => (reveal = !reveal)}>{reveal ? "Hide" : "Show"}</button>
        <button class="btn-primary small" type="submit" disabled={testing}>{testing ? "Checking…" : "Save"}</button>
      </div>
    </form>
    {#if status}
      <p class="status" class:bad={!status.ok}>{status.text}</p>
    {:else if masked}
      <p class="status">Saved: {masked}</p>
    {/if}
    <p class="fine">Stored only on this Mac.</p>
  </section>

  <section class="card">
    <h2>Playback</h2>
    <p class="hint">Mio picks this audio track when a file has it, otherwise English.</p>
    <label for="alang">Preferred audio language</label>
    <select id="alang" value={settings.audioLanguage} onchange={(e) => (settings.audioLanguage = e.currentTarget.value)}>
      <option value="">English / original</option>
      {#each Object.keys(LANG_CODES).filter((l) => l !== "English").sort() as l (l)}
        <option value={l}>{l}</option>
      {/each}
    </select>
  </section>
</main>

<style>
  main {
    max-width: 760px;
    margin: 0 auto;
    padding: 0 48px 80px;
  }
  h1 {
    margin: 24px 0 28px;
    font-size: 48px;
    font-weight: 800;
    letter-spacing: -0.04em;
  }
  .card {
    padding: 24px;
    border-radius: 18px;
    background: var(--surface);
  }
  h2 {
    margin: 0;
    font-size: 22px;
    font-weight: 700;
    letter-spacing: -0.02em;
  }
  .hint {
    margin: 8px 0 20px;
    color: var(--text-2);
    font-size: 15px;
    line-height: 1.5;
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
    gap: 10px;
  }
  input {
    flex: 1;
    min-width: 0;
    height: 48px;
    padding: 0 16px;
    border-radius: 12px;
    border: 1px solid var(--line);
    background: #000;
    color: var(--text);
    font: inherit;
    font-size: 15px;
    user-select: text;
    -webkit-user-select: text;
  }
  .small {
    height: 48px;
    padding: 0 20px;
    font-size: 15px;
  }
  .btn-primary:disabled {
    opacity: 0.6;
  }
  .status {
    margin: 14px 0 0;
    font-size: 14px;
    color: #9fe3b0;
  }
  .status.bad {
    color: #ffb4a8;
  }
  .card + .card {
    margin-top: 20px;
  }
  select {
    height: 44px;
    min-width: 260px;
    padding: 0 14px;
    border-radius: 12px;
    border: 1px solid var(--line);
    background: #000;
    color: var(--text);
    font: inherit;
    font-size: 15px;
  }
  .fine {
    margin: 8px 0 0;
    font-size: 13px;
    color: var(--text-2);
  }
</style>
