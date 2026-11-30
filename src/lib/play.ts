import { goto } from "$app/navigation";
import { settings } from "./settings.svelte";
import { getStreams, streamIdentity, type Stream } from "./streams";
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
  q.set("rid", streamIdentity(s));
  const lang = ctx.lang ?? settings.audioLanguage;
  if (lang) q.set("lang", lang);
  if (ctx.start && ctx.start > 5) q.set("t", String(Math.floor(ctx.start)));
  return goto(`/play?${q}`, { replaceState: !!opts.replace });
}

/**
 * Play the first stream AIOStreams returns (its order is the user's ranking).
 * Falls back to the title page when nothing is configured or found.
 */
export async function playBest(ctx: PlayContext, opts: NavOpts = {}): Promise<boolean> {
  if (!settings.aiostreamsUrl) {
    goto(`/title/${ctx.type}/${ctx.metaId}`, { replaceState: !!opts.replace });
    return false;
  }
  try {
    const [best] = await getStreams(settings.aiostreamsUrl, ctx.type, ctx.videoId);
    if (best) {
      await playStream(best, ctx, opts);
      return true;
    }
  } catch (e) {
    console.warn(e);
  }
  goto(`/title/${ctx.type}/${ctx.metaId}`, { replaceState: !!opts.replace });
  return false;
}

/** Larger poster than Cinemeta's catalog default. */
export function posterUrl(url?: string) {
  return url?.replace("/poster/small/", "/poster/medium/");
}
