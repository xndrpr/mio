/** Cinemeta: Stremio's public, keyless metadata service (IMDb ids). */

const BASE = "https://v3-cinemeta.strem.io";

export type MediaType = "movie" | "series";

export interface MetaPreview {
  id: string;
  type: MediaType;
  name: string;
  poster?: string;
  background?: string;
  logo?: string;
  releaseInfo?: string;
  year?: string;
  imdbRating?: string;
  genres?: string[];
  description?: string;
  runtime?: string;
}

export interface Video {
  id: string; // "tt123:1:2"
  season: number;
  episode: number;
  name?: string;
  title?: string;
  overview?: string;
  description?: string;
  thumbnail?: string;
  released?: string;
}

export interface Meta extends MetaPreview {
  cast?: string[];
  director?: string[] | null;
  writer?: string[] | null;
  country?: string;
  awards?: string;
  trailers?: { source: string; type: string }[];
  videos?: Video[];
}

const cache = new Map<string, Promise<unknown>>();

async function get<T>(path: string): Promise<T> {
  if (!cache.has(path)) {
    const p = fetch(BASE + path).then((r) => {
      if (!r.ok) throw new Error(`Cinemeta ${r.status}`);
      return r.json();
    });
    p.catch(() => cache.delete(path));
    cache.set(path, p);
  }
  return cache.get(path) as Promise<T>;
}

/** Metadata for any title: IMDb ids from Cinemeta, everything else (kitsu:…) from the addon. */
export async function getMeta(type: MediaType, id: string): Promise<Meta> {
  if (!isImdb(id)) {
    const { addonMeta } = await import("./addon");
    return addonMeta(type, id);
  }
  const { meta } = await get<{ meta: Meta }>(`/meta/${type}/${id}.json`);
  return meta;
}

export async function getCatalog(
  type: MediaType,
  catalog: "top" | "imdbRating" | "year" = "top",
  extra: { genre?: string; search?: string; skip?: number } = {},
): Promise<MetaPreview[]> {
  const parts = Object.entries(extra)
    .filter(([, v]) => v !== undefined && v !== "")
    .map(([k, v]) => `${k}=${encodeURIComponent(String(v))}`);
  const path = `/catalog/${type}/${catalog}${parts.length ? "/" + parts.join("&") : ""}.json`;
  const { metas } = await get<{ metas: MetaPreview[] }>(path);
  return metas ?? [];
}

export const isImdb = (id: string) => /^tt\d+/.test(id);

/** Larger artwork than Cinemeta's defaults. */
export function art(kind: "poster" | "background" | "logo", id: string, size: "small" | "medium" | "large" = "large") {
  return `https://images.metahub.space/${kind}/${size}/${id}/img`;
}

export function episodeLabel(v: Pick<Video, "season" | "episode">) {
  return `S${v.season}, E${v.episode}`;
}
