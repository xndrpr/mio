<script lang="ts">
  import { onDestroy, untrack } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { settings } from "$lib/settings.svelte";
  import { languageName, withVerifiedLanguages, type Stream } from "$lib/streams";
  import { formatSize, isLarge, type selectStreams } from "$lib/streamSelection";
  import { formatTime } from "$lib/player.svelte";
  import FilterMenu from "./FilterMenu.svelte";

  let { streams = $bindable(), audio = $bindable(), hdrOnly = $bindable(), selection, play, resumeAt, browseAll }: {
    streams: Stream[];
    audio: string;
    hdrOnly: boolean;
    selection: ReturnType<typeof selectStreams>;
    play: (stream: Stream) => void;
    resumeAt?: number;
    browseAll: boolean;
  } = $props();

  let expanded = $state(untrack(() => browseAll || streams.length === 1));
  // If the shortlist has no alternative, take “Change stream” straight to the full list.
  export function showAlternatives() {
    if (selection.picks.length === 1 && selection.ranked.length > 1) expanded = true;
  }

  let disposed = false;
  onDestroy(() => (disposed = true));

  // Source filters ("Any" = no filter).
  const NO_FILTERS = { quality: "Any", hdr: "Any", source: "Any", audio: "Any", codec: "Any", size: "Any", provider: "Any" };
  let f = $state({ ...NO_FILTERS });
  let instantOnly = $state(false);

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

  const langOptions = $derived(optionsFor(
    (s) => s.languagesUncertain ? [] : s.languages.filter((l) => l !== "Unknown"),
    [settings.audioLanguage],
  ).map((o) => ({ ...o, label: o.value === settings.audioLanguage ? o.value + " · Preferred" : o.value })));
  const hdrCount = $derived(streams.filter((s) => s.hdr).length);
  const filtered = $derived(audio !== "Any" || hdrOnly);
  const count = $derived(selection.ranked.length);

  const filterDefs = $derived([
    { key: "quality", label: "Quality", options: optionsFor((x) => x.quality, ["4K", "1080p", "720p", "SD"]) },
    { key: "hdr", label: "Video format", options: optionsFor((x) => hdrOnly && !x.hdr ? "" : x.hdrType, ["Dolby Vision", "HDR10+", "HDR10", "HDR", "SDR"]) },
    { key: "audio", label: "Audio format", options: optionsFor((x) => x.audioFormat, ["Atmos", "TrueHD", "DTS-HD MA", "DTS-X", "DTS", "DD+", "DD", "AAC", "FLAC"]) },
    { key: "source", label: "Source", options: optionsFor((x) => x.source, ["REMUX", "BluRay", "WEB-DL", "WEBRip", "HDTV"]) },
    { key: "codec", label: "Codec", options: optionsFor((x) => x.codec, ["HEVC", "AV1", "H.264"]) },
    { key: "size", label: "Size", options: optionsFor((x) => sizeBucket(x.size), ["Under 5 GB", "5–15 GB", "15–40 GB", "Over 40 GB"]) },
    { key: "provider", label: "Addon", options: optionsFor((x) => x.provider) },
  ] as { key: keyof typeof NO_FILTERS; label: string; options: { value: string; count: number }[] }[]);

  // ---- Real audio tracks: read from the files themselves (Instant/cached sources only,
  // so nothing new gets downloaded to TorBox).
  const canProbe = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
  let checking = $state<{ done: number; total: number } | null>(null);
  const unchecked = $derived.by(() => {
    // Check the visible recommendations first, then look for unlisted audio in other files.
    const priority = selection.picks.map((p) => p.stream);
    return [...priority, ...streams.filter((s) => !priority.includes(s))].filter((s) => s.cached && !s.languagesVerified);
  });

  async function checkAudio(limit = 12) {
    if (checking || !canProbe) return;
    const targets = unchecked.slice(0, limit);
    if (!targets.length) return;
    checking = { done: 0, total: targets.length };
    const queue = [...targets];
    const worker = async () => {
      while (queue.length && !disposed) {
        const t = queue.shift()!;
        try {
          const tracks = await invoke<{ lang?: string }[]>("probe_audio_tracks", { url: t.url });
          if (disposed) return;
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

  const anyCached = $derived(streams.some((x) => x.cached));
  const filtersActive = $derived(instantOnly || Object.values(f).some((v) => v !== "Any"));

  const visible = $derived(
    selection.ranked.filter(
      (x) =>
        (f.quality === "Any" || x.quality === f.quality) &&
        (f.hdr === "Any" || x.hdrType === f.hdr) &&
        (f.source === "Any" || x.source === f.source) &&
        (f.audio === "Any" || x.audioFormat === f.audio) &&
        (f.codec === "Any" || x.codec === f.codec) &&
        (f.size === "Any" || sizeBucket(x.size) === f.size) &&
        (f.provider === "Any" || x.provider === f.provider) &&
        (!instantOnly || x.cached),
    ),
  );

  /** Short audio-language summary for a source row. */
  const langLine = (x: Stream) => {
    if (x.languagesUncertain) return `Multi · ${x.languages.length} languages listed`;
    if (!x.languages.length) return x.multiAudio ? "Multi audio" : "";
    const langs = x.languages.includes(audio) ? [audio, ...x.languages.filter((l) => l !== audio)] : x.languages;
    const shown = langs.slice(0, 4).join(", ");
    return x.languages.length > 4 ? `${shown} +${x.languages.length - 4}` : shown;
  };

  // Keep opening a large catalog cheap. Filters always search every result.
  const batch = 30;
  let limit = $state(batch);
  const rows = $derived(expanded
    ? visible.slice(0, limit).map((stream) => ({ stream, label: selection.picks.find((p) => p.stream === stream)?.label }))
    : selection.picks);

  function details(s: Stream) {
    return [
      s.provider,
      s.cached && "Instant",
      langLine(s),
      s.languagesVerified && s.languages.length && "✓ verified",
    ].filter(Boolean).join(" · ");
  }

  function resetAdvanced() {
    limit = batch;
    f = { ...NO_FILTERS };
    instantOnly = false;
  }

  function resetFilters() {
    audio = "Any";
    hdrOnly = false;
    resetAdvanced();
  }
</script>

<div class="picker">
  <div class="toolbar">
    <span>{resumeAt ? `Resume at ${formatTime(resumeAt)}` : "Play from the beginning"}</span>
    {#if streams.length > 1 && (expanded || count > 1)}
      <button class="browse" aria-expanded={expanded} aria-controls="stream-options" onclick={() => {
        expanded = !expanded;
        resetAdvanced();
      }}>
        {expanded ? "Show top picks" : `Browse all ${count} streams`}
        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m6 9 6 6 6-6" /></svg>
      </button>
    {/if}
  </div>

  <div class="filters">
    {#if langOptions.length || audio !== "Any"}
      <FilterMenu
        label={audio !== "Any" ? "Audio" : langOptions.length === 1 ? "Audio · " + langOptions[0].value : `Audio · ${langOptions.length} languages`}
        value={audio} options={langOptions} anyLabel="All languages"
        onchange={(v) => { audio = v; limit = batch; }}
      />
    {:else}
      <span class="unknown">Audio languages unknown</span>
    {/if}
    <button class="toggle" class:on={hdrOnly} disabled={!hdrCount} aria-pressed={hdrOnly}
      onclick={() => { hdrOnly = !hdrOnly; f.hdr = "Any"; limit = batch; }}>
      {hdrCount ? `HDR · ${hdrCount}` : "No HDR listed"}
    </button>
    {#if canProbe && unchecked.length && !checking}
      <button class="reset" onclick={() => checkAudio()} title="Read audio tracks from up to 12 Instant files">Check audio</button>
    {/if}
    {#if filtersActive || filtered}
      <button class="reset" onclick={resetFilters}>Reset</button>
    {/if}
  </div>

  {#if expanded && streams.length > 1}
    <div class="filters">
      {#each filterDefs as d (d.key)}
        {#if d.options.length > 1 || f[d.key] !== "Any"}
          <FilterMenu label={d.label} value={f[d.key]} options={d.options} onchange={(v) => { f[d.key] = v; limit = batch; }} />
        {/if}
      {/each}
      {#if anyCached}
        <button class="toggle" class:on={instantOnly} aria-pressed={instantOnly} onclick={() => { instantOnly = !instantOnly; limit = batch; }}>
          <svg width="12" height="12" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M13 2 4 14h7l-1 8 9-12h-7z" /></svg>Instant
        </button>
      {/if}
    </div>
  {/if}

  {#if checking}
    <div class="checking" role="status">
      <span class="spin" aria-hidden="true"></span>
      Checking audio tracks… {checking.done}/{checking.total}
    </div>
  {:else if !rows.length}
    <div class="checking" role="status">
      No streams match these filters.
      <button class="link" onclick={resetFilters}>Clear filters</button>
    </div>
  {:else if expanded && (filtersActive || filtered)}
    <div class="matches" role="status">{visible.length} of {streams.length} streams</div>
  {/if}

  <div id="stream-options" class="list">
    {#each rows as { stream: s, label } (s.key)}
      {@const primary = s === selection.primary}
      <button
        class="row" class:primary
        onclick={() => play(s)}
        title={s.filename ?? s.raw.description ?? s.raw.title}
      >
        <span class="play">
          <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M6 4.5a1 1 0 0 1 1.5-.87l13 7.5a1 1 0 0 1 0 1.74l-13 7.5a1 1 0 0 1-1.5-.87z" /></svg>
        </span>
        <span class="info">
          <span class="name">
            {#if label}<strong>{label}</strong>{/if}
            {#if expanded}{s.label}
            {:else}{s.quality === "?" ? "Stream" : s.quality}{s.hdr ? " · " + s.hdrType : ""}{/if}
          </span>
          <span class="detail">{details(s)}</span>
          {#if expanded}
            {#if s.meta}<span class="detail">{s.meta}</span>{/if}
            {#if s.filename}<span class="filename">{s.filename}</span>{/if}
          {/if}
        </span>
        <span class="size" class:large={isLarge(s)}>
          {s.size ? formatSize(s.size) : "Size unknown"}
          {#if isLarge(s) && label !== "Large file"}<small>Large file</small>{/if}
        </span>
      </button>
    {/each}
  </div>
  {#if expanded && visible.length > limit}
    <button class="browse more" onclick={() => limit += batch}>Show {Math.min(batch, visible.length - limit)} more</button>
  {/if}
</div>

<style>
  .toolbar, .browse, .row, .play {
    display: flex;
    align-items: center;
  }
  .toolbar {
    margin-top: 6px;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 6px;
    font-size: 14px;
    color: var(--text-2);
  }
  .browse {
    gap: 6px;
    padding: 8px 0;
    font-weight: 600;
    color: var(--text);
    background: transparent;
    border: 0;
  }
  .more { margin: 8px auto; }
  .unknown, .toggle:disabled { color: var(--text-2); font-size: 14px; cursor: default; }
  .browse:hover {
    text-decoration: underline;
  }
  .browse svg {
    transition: transform 0.2s var(--ease-out);
  }
  .browse[aria-expanded="true"] svg {
    transform: rotate(180deg);
  }
  .list {
    margin-top: 12px;
    border-radius: 16px;
    overflow: hidden;
    background: var(--surface);
  }
  .row {
    width: 100%;
    gap: 16px;
    padding: 18px;
    border: 0;
    border-bottom: 1px solid var(--line);
    background: transparent;
    text-align: left;
    transition: background 0.1s;
  }
  .row:last-child {
    border-bottom: 0;
  }
  .row.primary {
    background: var(--surface-2);
  }
  .row:hover, .row:focus-visible {
    background: #39393d;
    outline-offset: -3px;
  }
  .play {
    flex: 0 0 36px;
    height: 36px;
    border-radius: 50%;
    justify-content: center;
    background: var(--fill);
    transition: transform 0.18s var(--spring);
  }
  .primary .play, .row:hover .play {
    background: var(--text);
    color: #000;
  }
  .row:hover .play {
    transform: scale(1.08);
  }
  .info {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 4px;
  }
  .info > span {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .name {
    font-size: 16px;
    font-weight: 500;
  }
  .name strong {
    margin-right: 8px;
    font-weight: 700;
  }
  .detail, .matches, .filename {
    font-size: 14px;
    color: #c7c7cc;
  }
  .filename {
    font-size: 12px;
    color: var(--text-2);
  }
  .matches {
    margin-top: 16px;
  }
  .size {
    text-align: right;
    font-variant-numeric: tabular-nums;
    font-size: 15px;
    font-weight: 600;
  }
  .size.large {
    color: #ffd59a;
  }
  .size small {
    display: block;
    margin-top: 3px;
    font-weight: 500;
  }
  .filters {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin-top: 10px;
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
  .toggle:enabled:hover,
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
</style>
