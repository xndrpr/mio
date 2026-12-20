/** App settings, persisted locally (WKWebView localStorage lives in the app's data dir). */

const KEY = "mio:settings";
export type Atmosphere = "ember" | "dusk" | "classic";

export interface ExtraSource {
  /** Manifest URL (may contain the user's debrid key — stored locally only). */
  url: string;
  /** Addon name from its manifest, e.g. "Torrentio". */
  name: string;
}

interface SettingsData {
  atmosphere: Atmosphere;
  driftingLights: boolean;
  aiostreamsUrl: string;
  /** Preferred audio language (display name), "" = original / English. */
  audioLanguage: string;
  /** Additional stream addons queried directly from this Mac (e.g. Torrentio). */
  extraSources: ExtraSource[];
}

const DEFAULTS: SettingsData = {
  aiostreamsUrl: "", audioLanguage: "", extraSources: [],
  atmosphere: "ember", driftingLights: true,
};

function load(): SettingsData {
  try {
    return { ...DEFAULTS, ...JSON.parse(localStorage.getItem(KEY) ?? "{}") };
  } catch {
    return { ...DEFAULTS };
  }
}

class Settings {
  #data = $state<SettingsData>(load());

  get aiostreamsUrl() {
    return this.#data.aiostreamsUrl;
  }
  set aiostreamsUrl(v: string) {
    this.#data.aiostreamsUrl = normalizeManifestUrl(v);
    localStorage.setItem(KEY, JSON.stringify(this.#data));
  }

  #save() {
    localStorage.setItem(KEY, JSON.stringify(this.#data));
  }

  get atmosphere() {
    return this.#data.atmosphere;
  }
  set atmosphere(v: Atmosphere) {
    this.#data.atmosphere = v;
    this.#save();
  }

  get driftingLights() {
    return this.#data.driftingLights;
  }
  set driftingLights(v: boolean) {
    this.#data.driftingLights = v;
    this.#save();
  }

  get extraSources(): ExtraSource[] {
    return this.#data.extraSources ?? [];
  }
  addExtraSource(src: ExtraSource) {
    const url = normalizeManifestUrl(src.url);
    if (!url || url === this.#data.aiostreamsUrl || this.extraSources.some((s) => s.url === url)) return;
    this.#data.extraSources = [...this.extraSources, { url, name: src.name }];
    this.#save();
  }
  removeExtraSource(url: string) {
    this.#data.extraSources = this.extraSources.filter((s) => s.url !== url);
    this.#save();
  }

  /** Every stream source: AIOStreams first, then extras. */
  get allSources(): ExtraSource[] {
    const main = this.#data.aiostreamsUrl ? [{ url: this.#data.aiostreamsUrl, name: "AIOStreams" }] : [];
    return [...main, ...this.extraSources];
  }

  get audioLanguage() {
    return this.#data.audioLanguage;
  }
  set audioLanguage(v: string) {
    this.#data.audioLanguage = v;
    localStorage.setItem(KEY, JSON.stringify(this.#data));
  }
}

export const settings = new Settings();

/** Accepts `stremio://…/manifest.json`, `https://…/manifest.json` or the base URL. */
export function normalizeManifestUrl(input: string) {
  let u = input.trim();
  if (!u) return "";
  u = u.replace(/^stremio:\/\//i, "https://");
  if (!/^https?:\/\//i.test(u)) u = "https://" + u;
  u = u.replace(/\/+$/, "");
  if (!u.endsWith("/manifest.json")) u += "/manifest.json";
  return u;
}

/** The addon base, i.e. the manifest URL without `/manifest.json`. */
export function addonBase(manifestUrl: string) {
  return manifestUrl.replace(/\/manifest\.json$/, "");
}
