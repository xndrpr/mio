<script lang="ts">
  import { settings, normalizeManifestUrl } from "$lib/settings.svelte";
  import { getManifest, LANG_CODES } from "$lib/streams";
  import { invoke } from "@tauri-apps/api/core";
  import { slide } from "svelte/transition";

  interface StremioAddon {
    name: string;
    url: string;
    host: string;
    aiostreams: boolean;
  }

  let input = $state(settings.aiostreamsUrl);
  let status = $state<{ ok: boolean; text: string } | null>(null);
  let testing = $state(false);
  let reveal = $state(false);

  // ---- Import from Stremio (reads Stremio's addon list only when clicked) ----
  const canImport = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
  let stremio = $state<StremioAddon[] | null>(null);
  let stremioError = $state<string | null>(null);
  let importing = $state(false);

  async function loadStremio() {
    importing = true;
    stremioError = null;
    try {
      stremio = await invoke<StremioAddon[]>("stremio_stream_addons");
    } catch (e) {
      stremio = null;
      stremioError = String(e);
    } finally {
      importing = false;
    }
  }

  // ---- Extra sources (e.g. Torrentio, which blocks shared AIOStreams servers) ----
  let extraInput = $state("");
  let extraStatus = $state<{ ok: boolean; text: string } | null>(null);
  let addingExtra = $state(false);

  async function addExtra(url: string, fallbackName = "Addon") {
    const u = normalizeManifestUrl(url);
    if (!u) return;
    addingExtra = true;
    extraStatus = null;
    try {
      const m = await getManifest(u);
      settings.addExtraSource({ url: u, name: m.name || fallbackName });
      extraInput = "";
      extraStatus = { ok: true, text: `Added ${m.name || fallbackName}.` };
    } catch (err) {
      extraStatus = { ok: false, text: `Couldn't reach that addon (${err instanceof Error ? err.message : err}).` };
    } finally {
      addingExtra = false;
    }
  }

  const hostOf = (u: string) => u.split("/")[2] ?? "";

  async function useAddon(a: StremioAddon) {
    input = a.url;
    stremio = null;
    await save();
  }

  async function save(e?: Event) {
    e?.preventDefault();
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

    {#if canImport}
      <div class="import">
        <button class="btn-secondary small" onclick={loadStremio} disabled={importing}>
          <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3v12M7 10l5 5 5-5M5 21h14" /></svg>
          {importing ? "Reading Stremio…" : "Import from Stremio"}
        </button>
        <span class="fine">Uses the same addon as your Stremio app, so you get the same sources.</span>
      </div>
      {#if stremioError}
        <p class="status bad">{stremioError}</p>
      {/if}
      {#if stremio}
        <div class="addons" transition:slide={{ duration: 220 }}>
          {#each stremio as a (a.url)}
            <div class="addon">
              <span class="addon-text">
                <span class="addon-name">{a.name}{#if a.aiostreams}<span class="tag">AIOStreams</span>{/if}</span>
                <span class="addon-host">{a.host}</span>
              </span>
              <button class="btn-secondary small" onclick={() => addExtra(a.url, a.name)}>Add as extra</button>
              <button class="btn-primary small" onclick={() => useAddon(a)}>Use</button>
            </div>
          {/each}
        </div>
      {/if}
    {/if}
    {#if status}
      <p class="status" class:bad={!status.ok}>{status.text}</p>
    {:else if masked}
      <p class="status">Saved: {masked}</p>
    {/if}
    <p class="fine">Stored only on this Mac.</p>
  </section>

  <section class="card">
    <h2>Extra sources</h2>
    <p class="hint">
      More stream addons, asked directly from this Mac alongside AIOStreams, with results merged into one list. Useful for
      addons that block shared AIOStreams servers, like Torrentio. Paste the addon's manifest link, including your debrid
      settings.
    </p>
    {#if settings.extraSources.length}
      <div class="addons">
        {#each settings.extraSources as src (src.url)}
          <div class="addon">
            <span class="addon-text">
              <span class="addon-name">{src.name}</span>
              <span class="addon-host">{hostOf(src.url)}</span>
            </span>
            <button class="btn-secondary small" onclick={() => settings.removeExtraSource(src.url)}>Remove</button>
          </div>
        {/each}
      </div>
    {/if}
    <form class="extra-form" onsubmit={(e) => { e.preventDefault(); addExtra(extraInput); }}>
      <label for="extra" class="sr">Addon manifest URL</label>
      <div class="row">
        <input id="extra" type="password" bind:value={extraInput} placeholder="https://torrentio.strem.fun/…/manifest.json" autocomplete="off" spellcheck="false" />
        <button class="btn-primary small" type="submit" disabled={addingExtra || !extraInput.trim()}>{addingExtra ? "Checking…" : "Add"}</button>
      </div>
    </form>
    {#if extraStatus}<p class="status" class:bad={!extraStatus.ok}>{extraStatus.text}</p>{/if}
    <p class="fine">Stored only on this Mac.</p>
  </section>

  <section class="card">
    <h2>Playback</h2>
    <p class="hint">Mio ranks streams with this audio language higher. You can choose another language under Playback on each title.</p>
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
  .import {
    display: flex;
    align-items: center;
    gap: 14px;
    flex-wrap: wrap;
    margin-top: 16px;
  }
  .import .fine {
    margin: 0;
  }
  .import .btn-secondary {
    gap: 8px;
  }
  .addons {
    margin-top: 14px;
    border-radius: 14px;
    overflow: hidden;
    background: #000;
    border: 1px solid var(--line);
  }
  .addon {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 12px 14px;
  }
  .addon + .addon {
    border-top: 1px solid rgba(255, 255, 255, 0.08);
  }
  .addon-text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .addon-name {
    font-weight: 600;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .addon-host {
    font-size: 13px;
    color: var(--text-2);
  }
  .tag {
    padding: 2px 7px;
    border-radius: 6px;
    background: rgba(255, 255, 255, 0.12);
    font-size: 11px;
    font-weight: 700;
  }
  .addon .small {
    height: 36px;
    padding: 0 18px;
  }
  .extra-form {
    margin-top: 14px;
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
  }
  .addon .btn-secondary.small {
    height: 36px;
    padding: 0 16px;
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
