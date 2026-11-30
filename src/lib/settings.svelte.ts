/** App settings, persisted locally (WKWebView localStorage lives in the app's data dir). */

const KEY = "mio:settings";

interface SettingsData {
  aiostreamsUrl: string;
}

function load(): SettingsData {
  try {
    return { aiostreamsUrl: "", ...JSON.parse(localStorage.getItem(KEY) ?? "{}") };
  } catch {
    return { aiostreamsUrl: "" };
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
