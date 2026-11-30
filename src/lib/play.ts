import { goto } from "$app/navigation";
import { settings } from "./settings.svelte";
import { getStreams, type Stream } from "./streams";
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
}

/** Open the player for a specific stream. */
export function playStream(s: Stream, ctx: PlayContext) {
  const q = new URLSearchParams({
    url: s.url,
    title: ctx.name,
    type: ctx.type,
    meta: ctx.metaId,
    video: ctx.videoId,
  });
  if (ctx.subtitle) q.set("subtitle", ctx.subtitle);
  if (ctx.start && ctx.start > 5) q.set("t", String(Math.floor(ctx.start)));
  return goto(`/play?${q}`);
}

/**
 * Play the first stream AIOStreams returns (its order is the user's ranking).
 * Falls back to the title page when nothing is configured or found.
 */
export async function playBest(ctx: PlayContext): Promise<boolean> {
  if (!settings.aiostreamsUrl) {
    goto(`/title/${ctx.type}/${ctx.metaId}`);
    return false;
  }
  try {
    const [best] = await getStreams(settings.aiostreamsUrl, ctx.type, ctx.videoId);
    if (best) {
      await playStream(best, ctx);
      return true;
    }
  } catch (e) {
    console.warn(e);
  }
  goto(`/title/${ctx.type}/${ctx.metaId}`);
  return false;
}

/** Larger poster than Cinemeta's catalog default. */
export function posterUrl(url?: string) {
  return url?.replace("/poster/small/", "/poster/medium/");
}
