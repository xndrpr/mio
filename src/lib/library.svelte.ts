/** Local library: saved titles ("My List") and watch progress. Stored in localStorage. */

import type { PlayedStream } from "./streamSelection";
import { getMeta, type MediaType, type Video } from "./cinemeta";

export interface LibItem {
  id: string;
  type: MediaType;
  name: string;
  poster?: string;
  background?: string;
  releaseInfo?: string;
  genres?: string[];
  addedAt: number;
}

export interface Progress {
  videoId: string; // movie id or "tt…:S:E"
  metaId: string;
  type: MediaType;
  name: string;
  subtitle?: string; // "S2, E4 · The Crossing"
  time: number;
  duration: number;
  updatedAt: number;
  stream?: PlayedStream;
  /** Queued as the next episode after finishing the previous one. */
  upNext?: boolean;
}

/** Counts as watched past this fraction. */
export const WATCHED = 0.92;

const LIB_KEY = "mio:library";
const PROG_KEY = "mio:progress";

function read<T>(key: string, fallback: T): T {
  try {
    const raw = localStorage.getItem(key);
    return raw ? (JSON.parse(raw) as T) : fallback;
  } catch {
    return fallback;
  }
}

class Library {
  items = $state<Record<string, LibItem>>(read(LIB_KEY, {}));
  progress = $state<Record<string, Progress>>(read(PROG_KEY, {}));

  #persist() {
    try {
      localStorage.setItem(LIB_KEY, JSON.stringify(this.items));
      localStorage.setItem(PROG_KEY, JSON.stringify(this.progress));
    } catch (e) {
      console.warn("library save failed", e);
    }
  }

  // ---- My List ----
  has(id: string) {
    return !!this.items[id];
  }
  toggle(m: Omit<LibItem, "addedAt">) {
    if (this.items[m.id]) {
      delete this.items[m.id];
    } else {
      this.items[m.id] = {
        id: m.id,
        type: m.type,
        name: m.name,
        poster: m.poster,
        background: m.background,
        releaseInfo: m.releaseInfo,
        genres: m.genres,
        addedAt: Date.now(),
      };
    }
    this.#persist();
  }
  get list() {
    return Object.values(this.items).sort((a, b) => b.addedAt - a.addedAt);
  }

  // ---- Progress ----
  get(videoId: string): Progress | undefined {
    return this.progress[videoId];
  }
  fraction(videoId: string) {
    const p = this.progress[videoId];
    return p && p.duration ? Math.min(1, p.time / p.duration) : 0;
  }
  isWatched(videoId: string) {
    return this.fraction(videoId) >= WATCHED;
  }
  /** Seconds to resume from, or undefined when starting fresh. */
  resumeAt(videoId: string) {
    const p = this.progress[videoId];
    if (!p || !p.duration || p.time < 30 || p.time / p.duration >= WATCHED) return undefined;
    return p.time;
  }

  save(p: Omit<Progress, "updatedAt" | "upNext">) {
    if (!p.duration || p.duration < 60) return; // ignore trailers/garbage
    this.progress[p.videoId] = { ...p, updatedAt: Date.now(), upNext: p.time < 30 ? this.progress[p.videoId]?.upNext : undefined };
    this.#persist();
  }

  /** After finishing an episode, queue the next one so it shows in Up Next. */
  async queueNext(metaId: string, videoId: string) {
    const next = await nextEpisode(metaId, videoId);
    if (!next) return null;
    const existing = this.progress[next.video.id];
    if (!existing || existing.time / (existing.duration || 1) >= WATCHED) {
      this.progress[next.video.id] = {
        videoId: next.video.id,
        metaId,
        type: "series",
        name: next.name,
        subtitle: next.subtitle,
        time: 0,
        duration: existing?.duration ?? 0,
        stream: existing?.stream,
        updatedAt: Date.now(),
        upNext: true,
      };
      this.#persist();
    }
    return next;
  }

  /** Remove a title from Continue Watching (keeps per-episode watched state). */
  dismiss(metaId: string) {
    for (const [k, p] of Object.entries(this.progress)) {
      if (p.metaId === metaId && (p.upNext || p.time / (p.duration || 1) < WATCHED)) {
        delete this.progress[k];
      }
    }
    this.#persist();
  }

  /** One entry per title: the most recent unfinished video, or a queued next episode. */
  get continueWatching(): Progress[] {
    const latest = new Map<string, Progress>();
    for (const p of Object.values(this.progress)) {
      const eligible = p.upNext || (p.time >= 30 && p.duration > 0 && p.time / p.duration < WATCHED);
      if (!eligible) continue;
      const cur = latest.get(p.metaId);
      if (!cur || p.updatedAt > cur.updatedAt) latest.set(p.metaId, p);
    }
    return [...latest.values()].sort((a, b) => b.updatedAt - a.updatedAt);
  }

  /** Where to pick up a series: its Continue Watching entry, if any. */
  resumePoint(metaId: string) {
    return this.continueWatching.find((p) => p.metaId === metaId);
  }
}

export const library = new Library();

export function episodeSubtitle(v: Pick<Video, "season" | "episode" | "name" | "title">) {
  const t = v.name ?? v.title;
  return `S${v.season}, E${v.episode}${t ? " · " + t : ""}`;
}

/** The episode after `videoId` (crossing seasons, skipping specials). */
export async function nextEpisode(metaId: string, videoId: string) {
  const meta = await getMeta("series", metaId);
  const eps = (meta.videos ?? [])
    .filter((v) => v.season > 0)
    .sort((a, b) => a.season - b.season || a.episode - b.episode);
  const i = eps.findIndex((v) => v.id === videoId);
  const video = i >= 0 ? eps[i + 1] : undefined;
  if (!video) return null;
  // Don't offer episodes that haven't aired yet.
  if (video.released && new Date(video.released).getTime() > Date.now()) return null;
  return { video, name: meta.name, subtitle: episodeSubtitle(video), background: meta.background };
}
