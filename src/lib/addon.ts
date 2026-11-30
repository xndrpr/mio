/**
 * Catalogs and metadata served by the user's AIOStreams manifest itself — e.g. Anime
 * Kitsu, which AIOStreams wraps (ids like `kitsu:7442`, episodes `kitsu:7442:1`).
 * Cinemeta stays the source for IMDb titles; anything else comes from here.
 */

import { settings, addonBase } from "./settings.svelte";
import type { Meta, MetaPreview, MediaType } from "./cinemeta";

export interface CatalogExtra {
  name: string;
  isRequired?: boolean;
  options?: string[];
}

export interface Catalog {
  type: string;
  id: string;
  name: string;
  extra?: CatalogExtra[];
}

interface Manifest {
  name?: string;
  catalogs?: Catalog[];
}

let manifestUrl = "";
let manifestP: Promise<Manifest> | null = null;
const cache = new Map<string, Promise<unknown>>();

function base() {
  return settings.aiostreamsUrl ? addonBase(settings.aiostreamsUrl) : "";
}

async function getJson<T>(url: string): Promise<T> {
  if (!cache.has(url)) {
    const p = fetch(url).then((r) => {
      if (!r.ok) throw new Error(`Addon ${r.status}`);
      return r.json();
    });
    p.catch(() => cache.delete(url));
    cache.set(url, p);
  }
  return cache.get(url) as Promise<T>;
}

export function addonManifest(): Promise<Manifest | null> {
  const url = settings.aiostreamsUrl;
  if (!url) return Promise.resolve(null);
  if (manifestUrl !== url || !manifestP) {
    manifestUrl = url;
    manifestP = getJson<Manifest>(url);
    manifestP.catch(() => (manifestP = null));
  }
  return manifestP;
}

/** Anime catalogs in the manifest (empty when there are none). */
export async function animeCatalogs(): Promise<Catalog[]> {
  try {
    return ((await addonManifest())?.catalogs ?? []).filter((c) => c.type === "anime");
  } catch {
    return [];
  }
}

/** Catalogs you can browse without typing (no required extras). */
export const browsable = (cats: Catalog[]) => cats.filter((c) => !c.extra?.some((e) => e.isRequired));
/** The catalog that supports `search`. */
export const searchable = (cats: Catalog[]) => cats.find((c) => c.extra?.some((e) => e.name === "search"));
/** Genre options a catalog offers. */
export const genresOf = (c?: Catalog) => c?.extra?.find((e) => e.name === "genre")?.options ?? [];
/** "Kitsu Top Airing" → "Top Airing". */
export const shortName = (c: Catalog) => c.name.replace(/^kitsu\s+/i, "").trim() || c.name;

function normalize(m: MetaPreview & { type: string }): MetaPreview {
  return { ...m, type: (m.type === "movie" ? "movie" : "series") as MediaType };
}

export async function addonCatalog(
  c: Catalog,
  extra: { genre?: string; search?: string; skip?: number } = {},
): Promise<MetaPreview[]> {
  const b = base();
  if (!b) return [];
  const parts = Object.entries(extra)
    .filter(([, v]) => v !== undefined && v !== "")
    .map(([k, v]) => `${k}=${encodeURIComponent(String(v))}`);
  const url = `${b}/catalog/${c.type}/${encodeURIComponent(c.id)}${parts.length ? "/" + parts.join("&") : ""}.json`;
  const { metas = [] } = await getJson<{ metas?: (MetaPreview & { type: string })[] }>(url);
  return metas.map(normalize);
}

export async function addonMeta(type: MediaType, id: string): Promise<Meta> {
  const b = base();
  if (!b) throw new Error("Add your AIOStreams URL in Settings to open this title.");
  const { meta } = await getJson<{ meta: Meta & { type: string } }>(`${b}/meta/${type}/${encodeURIComponent(id)}.json`);
  if (!meta) throw new Error("Not found");
  return normalize(meta) as Meta;
}
