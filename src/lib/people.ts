/**
 * Cast photos from Wikipedia's public page-summary API (no key needed).
 * A photo is only used when the page clearly describes a screen/stage person,
 * so ambiguous names don't show a stranger. Results (including misses) are cached.
 */

const KEY = "mio:people";
const PERSON = /\b(act(or|ress)|film|television|tv|comedian|director|producer|screenwriter|model|singer|rapper|musician|presenter|host|voice|entertainer|stunt|dancer|wrestler|personality)\b/i;

let cache: Record<string, string> | null = null;
const inflight = new Map<string, Promise<string>>();

function load(): Record<string, string> {
  if (!cache) {
    try {
      cache = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    } catch {
      cache = {};
    }
  }
  return cache!;
}

function save() {
  try {
    localStorage.setItem(KEY, JSON.stringify(cache));
  } catch {
    /* ignore */
  }
}

/** Photo URL for a person, or "" when none is known. */
export function personPhoto(name: string): Promise<string> {
  const c = load();
  if (name in c) return Promise.resolve(c[name]);
  if (inflight.has(name)) return inflight.get(name)!;
  const p = (async () => {
    let url = "";
    try {
      const res = await fetch(
        `https://en.wikipedia.org/api/rest_v1/page/summary/${encodeURIComponent(name.replace(/ /g, "_"))}`,
      );
      if (res.ok) {
        const d = await res.json();
        if (d.type === "standard" && PERSON.test(d.description ?? "") && d.thumbnail?.source) {
          url = d.thumbnail.source as string;
        }
      }
    } catch {
      return ""; // offline: don't cache a miss
    }
    load()[name] = url;
    save();
    return url;
  })();
  inflight.set(name, p);
  p.finally(() => inflight.delete(name));
  return p;
}
