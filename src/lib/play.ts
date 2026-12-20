import { goto } from "$app/navigation";
import { settings } from "./settings.svelte";
import { library } from "./library.svelte";
import { selectStreams, streamIdentity, streamSummary } from "./streamSelection";
import { getAllStreams, type Stream } from "./streams";
import type { MediaType } from "./cinemeta";

export interface PlayContext {
  type: MediaType;
  /** Cinemeta id of the movie/series (tt…). */
  metaId: string;
  /** Stream id: the movie id, or the episode id "tt…:S:E". */
  videoId: string;
  name: string;
  subtitle?: string;
  start?: number;
  /** Preferred audio language (display name, e.g. "Russian"). */
  lang?: string;
}

export interface NavOpts {
  /** Replace the current history entry (used when swapping episodes inside the player). */
  replace?: boolean;
}

/** Open the player for a specific stream. */
export function playStream(s: Stream, ctx: PlayContext, opts: NavOpts = {}) {
  const q = new URLSearchParams({
    url: s.url,
    title: ctx.name,
    type: ctx.type,
    meta: ctx.metaId,
    video: ctx.videoId,
  });
  if (ctx.subtitle) q.set("subtitle", ctx.subtitle);
  const rid = streamIdentity(s);
  const previous = library.get(ctx.videoId)?.stream;
  q.set("rid", rid);
  q.set("source", streamSummary(s));
  const lang = ctx.lang ?? (previous?.id === rid ? previous.language : undefined) ?? settings.audioLanguage;
  if (lang) q.set("lang", lang);
  if (ctx.start && ctx.start > 5) q.set("t", String(Math.floor(ctx.start)));
  return goto(`/play?${q}`, { replaceState: !!opts.replace });
}

/** Ask on the title page before switching a missing release or starting a large file. */
export async function playBest(ctx: PlayContext, opts: NavOpts = {}): Promise<boolean> {
  if (settings.allSources.length) {
    try {
      const { streams } = await getAllStreams(ctx.type, ctx.videoId);
      const previous = library.get(ctx.videoId)?.stream;
      const { autoPlay } = selectStreams(streams, previous, ctx.lang ?? settings.audioLanguage);
      if (autoPlay) {
        await playStream(autoPlay, { ...ctx, start: ctx.start ?? library.resumeAt(ctx.videoId) }, opts);
        return true;
      }
    } catch (e) {
      console.warn(e);
    }
  }
  await goto(`/title/${ctx.type}/${ctx.metaId}?video=${encodeURIComponent(ctx.videoId)}`, { replaceState: !!opts.replace });
  return false;
}

/** Larger poster than Cinemeta's catalog default. */
export function posterUrl(url?: string) {
  return url?.replace("/poster/small/", "/poster/medium/");
}
