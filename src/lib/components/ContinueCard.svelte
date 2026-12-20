<script lang="ts">
  import { art, getMeta, isImdb } from "$lib/cinemeta";
  import { library, type Progress } from "$lib/library.svelte";
  import { playBest } from "$lib/play";
  import { formatTime } from "$lib/player.svelte";
  import { fade } from "$lib/fade";

  let { p }: { p: Progress } = $props();
  let busy = $state(false);

  // IMDb titles have artwork by id; anime (kitsu:…) carries its own art in its metadata.
  let bg = $state("");
  $effect(() => {
    const { metaId, type } = p;
    if (isImdb(metaId)) {
      bg = art("background", metaId, "medium");
      return;
    }
    bg = "";
    getMeta(type, metaId)
      .then((m) => (bg = m.background ?? m.poster ?? ""))
      .catch(() => {});
  });

  const pct = $derived(p.duration ? Math.min(1, p.time / p.duration) : 0);
  const label = $derived(p.subtitle ?? "Film");
  const right = $derived(p.upNext || p.time < 30 ? "Next episode" : `${formatTime(p.duration - p.time)} left`);

  async function go() {
    busy = true;
    await playBest({
      type: p.type,
      metaId: p.metaId,
      videoId: p.videoId,
      name: p.name,
      subtitle: p.subtitle,
      start: p.upNext ? undefined : p.time,
    });
    busy = false;
  }
</script>

<div class="card">
  <button class="art-btn" onclick={go} disabled={busy} aria-label="{p.upNext ? 'Play' : 'Resume'} {p.name} {label}">
   <span class="art lift">
    {#if bg}<img src={bg} alt="" loading="lazy" use:fade />{/if}
    <span class="shade"></span>
    <span class="title">{p.name}</span>
    {#if busy}<span class="busy">Finding a source…</span>{/if}
    {#if pct > 0 && !p.upNext}
      <span class="track"><span style="width: {pct * 100}%"></span></span>
    {/if}
   </span>
  </button>
  <button class="x" aria-label="Remove {p.name} from Continue Watching" onclick={() => library.dismiss(p.metaId)}>
    <svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6 6 18" /></svg>
  </button>
  <a class="meta" href="/title/{p.type}/{p.metaId}">
    <span class="ep">{label}</span>
    <span class="left">{right}</span>
    {#if p.stream && !p.upNext}
      <span class="last">Last played · {p.stream.summary}{p.stream.language ? " · " + p.stream.language : ""}</span>
    {/if}
  </a>
</div>

<style>
  .card {
    position: relative;
    flex: 0 0 400px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .art-btn {
    display: block;
    width: 100%;
    padding: 0;
    border: 0;
    background: transparent;
    text-align: left;
  }
  .art {
    display: block;
    width: 100%;
    height: 225px;
    border-radius: 14px;
    overflow: hidden;
    background: var(--surface-2);
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .shade {
    position: absolute;
    inset: 0;
    background: linear-gradient(180deg, rgba(0, 0, 0, 0) 45%, rgba(0, 0, 0, 0.75) 100%);
  }
  .title {
    position: absolute;
    left: 16px;
    right: 16px;
    bottom: 28px;
    font-weight: 800;
    font-size: 26px;
    letter-spacing: -0.035em;
    line-height: 1.05;
  }
  .busy {
    position: absolute;
    top: 14px;
    left: 16px;
    font-size: 13px;
    font-weight: 600;
    padding: 4px 10px;
    border-radius: 8px;
    background: var(--glass-strong);
  }
  .track {
    position: absolute;
    left: 16px;
    right: 16px;
    bottom: 14px;
    height: 4px;
    border-radius: 2px;
    background: rgba(255, 255, 255, 0.3);
  }
  .track span {
    display: block;
    height: 4px;
    border-radius: 2px;
    background: var(--accent);
  }
  .x {
    position: absolute;
    top: 10px;
    right: 10px;
    width: 28px;
    height: 28px;
    border-radius: 14px;
    border: 0;
    padding: 0;
    background: var(--glass-strong);
    display: flex;
    align-items: center;
    justify-content: center;
    opacity: 0;
    transition: opacity 0.15s;
  }
  .card:hover .x,
  .x:focus-visible {
    opacity: 1;
  }
  .meta {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 4px 12px;
    font-size: 15px;
  }
  .ep {
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .last {
    grid-column: 1 / -1;
    font-size: 13px;
    color: var(--text-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .left {
    color: var(--text-2);
  }
</style>
