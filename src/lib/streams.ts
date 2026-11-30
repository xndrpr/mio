/** Streams from the user's AIOStreams addon (Stremio stream protocol). */

import { addonBase } from "./settings.svelte";
import type { MediaType } from "./cinemeta";

export interface RawStream {
  name?: string;
  title?: string;
  description?: string;
  url?: string;
  infoHash?: string;
  behaviorHints?: { filename?: string; videoSize?: number; bingeGroup?: string; notWebReady?: boolean };
}

export type Quality = "4K" | "1080p" | "720p" | "SD" | "?";

export interface Stream {
  key: string;
  url: string;
  quality: Quality;
  label: string; // "2160p · HDR10 · WEB-DL"
  meta: string; // "9.4 GB · Atmos · HEVC"
  size?: number;
  hdr: boolean;
  cached: boolean;
  /** Audio languages found in the stream description/filename, e.g. ["English", "Italian"]. */
  languages: string[];
  /** Release says multi / dual audio without (or besides) naming languages. */
  multiAudio: boolean;
  filename?: string;
  raw: RawStream;
}

export async function getStreams(manifestUrl: string, type: MediaType, id: string): Promise<Stream[]> {
  const res = await fetch(`${addonBase(manifestUrl)}/stream/${type}/${encodeURIComponent(id)}.json`);
  if (!res.ok) throw new Error(`AIOStreams returned ${res.status}`);
  const { streams = [] } = (await res.json()) as { streams?: RawStream[] };
  // Keep AIOStreams' own order (it already sorts by the user's rules); only playable URLs.
  return streams.filter((s) => s.url && /^https?:/i.test(s.url)).map(parseStream);
}

export async function getManifest(manifestUrl: string): Promise<{ name: string; version?: string; description?: string }> {
  const res = await fetch(manifestUrl);
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  return res.json();
}

const RE = {
  q4k: /\b(2160p|4k|uhd)\b/i,
  q1080: /\b1080[pi]\b/i,
  q720: /\b720p\b/i,
  qsd: /\b(480p|576p|360p|sd)\b/i,
  dv: /\b(dolby ?vision|dovi|dv)\b/i,
  hdr10p: /\bhdr10(\+|plus)\b/i,
  hdr: /\bhdr(10)?\b/i,
  source: /\b(remux|blu-?ray|bdrip|web-?dl|webrip|web|hdtv|dvdrip|cam|ts)\b/i,
  codec: /\b(hevc|x265|h\.?265|av1|x264|h\.?264|avc)\b/i,
  audio: /\b(atmos|truehd|dts-?hd(?: ma)?|dts-?x|dts|ddp ?5\.1|dd\+|eac3|ac3|aac|flac)\b/i,
  channels: /\b(7\.1|5\.1|2\.0)\b/,
  size: /(\d+(?:[.,]\d+)?)\s*(TB|GB|MB)\b/i,
  cached: /⚡|\+\]|\[(?:TB|RD|AD|PM|DL|ED)\+|\bcached\b|instant/i,
};

function parseStream(s: RawStream, i: number): Stream {
  const text = [s.name, s.title, s.description, s.behaviorHints?.filename].filter(Boolean).join("\n");
  const quality: Quality = RE.q4k.test(text)
    ? "4K"
    : RE.q1080.test(text)
      ? "1080p"
      : RE.q720.test(text)
        ? "720p"
        : RE.qsd.test(text)
          ? "SD"
          : "?";

  let size = s.behaviorHints?.videoSize;
  if (!size) {
    const m = text.match(RE.size);
    if (m) {
      const n = parseFloat(m[1].replace(",", "."));
      size = n * { TB: 1e12, GB: 1e9, MB: 1e6 }[m[2].toUpperCase() as "TB" | "GB" | "MB"];
    }
  }

  const dv = RE.dv.test(text);
  const hdrTag = RE.hdr10p.test(text) ? "HDR10+" : RE.hdr.test(text) ? "HDR" : "";
  const source = text.match(RE.source)?.[1];
  const codec = text.match(RE.codec)?.[1];
  const audio = text.match(RE.audio)?.[1];
  const channels = text.match(RE.channels)?.[1];

  const label = [qualityName(quality), dv ? "Dolby Vision" : hdrTag, source && normSource(source)]
    .filter(Boolean)
    .join(" · ");
  const meta = [size ? formatSize(size) : "", audio && normAudio(audio), channels, codec && normCodec(codec)]
    .filter(Boolean)
    .join(" · ");

  return {
    key: `${i}:${s.url}`,
    url: s.url!,
    quality,
    label: label || firstLine(s.title || s.description || s.name || "Stream"),
    meta: meta || firstLine(s.name || ""),
    size,
    hdr: dv || !!hdrTag,
    cached: RE.cached.test(s.name ?? "") || RE.cached.test(text),
    ...parseLanguages(text),
    filename: s.behaviorHints?.filename,
    raw: s,
  };
}

function qualityName(q: Quality) {
  return q === "4K" ? "2160p" : q === "?" ? "" : q;
}
function firstLine(s: string) {
  return s.split("\n")[0].replace(/\s+/g, " ").trim();
}
function normSource(s: string) {
  const l = s.toLowerCase().replace("-", "");
  if (l === "remux") return "REMUX";
  if (l.startsWith("blu") || l === "bdrip") return "BluRay";
  if (l === "webdl" || l === "web") return "WEB-DL";
  if (l === "webrip") return "WEBRip";
  return s.toUpperCase();
}
function normCodec(c: string) {
  const l = c.toLowerCase().replace(".", "");
  if (["hevc", "x265", "h265"].includes(l)) return "HEVC";
  if (l === "av1") return "AV1";
  return "H.264";
}
function normAudio(a: string) {
  const l = a.toLowerCase();
  if (l === "atmos") return "Atmos";
  if (l.startsWith("truehd")) return "TrueHD";
  if (l.startsWith("dts")) return a.toUpperCase().replace(/ MA$/, "-MA");
  if (l.startsWith("ddp") || l === "dd+" || l === "eac3") return "DD+";
  return a.toUpperCase();
}

export function formatSize(bytes: number) {
  if (bytes >= 1e12) return (bytes / 1e12).toFixed(1) + " TB";
  if (bytes >= 1e9) return (bytes / 1e9).toFixed(1) + " GB";
  return Math.round(bytes / 1e6) + " MB";
}

// ---- Audio languages ----

const FLAG_LANG: Record<string, string> = {
  GB: "English", US: "English", AU: "English", CA: "English", IE: "English", NZ: "English",
  IT: "Italian", FR: "French", DE: "German", AT: "German", ES: "Spanish", MX: "Latino", AR: "Latino",
  PT: "Portuguese", BR: "Portuguese", RU: "Russian", UA: "Ukrainian", PL: "Polish", NL: "Dutch",
  BE: "Dutch", TR: "Turkish", JP: "Japanese", KR: "Korean", CN: "Chinese", TW: "Chinese", HK: "Chinese",
  IN: "Hindi", SA: "Arabic", AE: "Arabic", EG: "Arabic", CZ: "Czech", SK: "Slovak", HU: "Hungarian",
  RO: "Romanian", BG: "Bulgarian", GR: "Greek", SE: "Swedish", NO: "Norwegian", DK: "Danish",
  FI: "Finnish", IL: "Hebrew", TH: "Thai", VN: "Vietnamese", ID: "Indonesian", MY: "Malay",
  PH: "Filipino", HR: "Croatian", RS: "Serbian", SI: "Slovenian", LT: "Lithuanian", LV: "Latvian",
  EE: "Estonian", IR: "Persian", PK: "Urdu", BD: "Bengali",
};

const LANG_WORDS = [
  "English", "Italian", "French", "German", "Spanish", "Latino", "Castilian", "Portuguese", "Russian",
  "Ukrainian", "Polish", "Dutch", "Turkish", "Japanese", "Korean", "Chinese", "Mandarin", "Cantonese",
  "Hindi", "Tamil", "Telugu", "Malayalam", "Kannada", "Bengali", "Arabic", "Czech", "Slovak", "Hungarian",
  "Romanian", "Bulgarian", "Greek", "Swedish", "Norwegian", "Danish", "Finnish", "Hebrew", "Thai",
  "Vietnamese", "Indonesian", "Malay", "Filipino", "Croatian", "Serbian", "Slovenian", "Lithuanian",
  "Latvian", "Estonian", "Persian", "Urdu",
];
const WORD_ALIAS: Record<string, string> = { Castilian: "Spanish", Mandarin: "Chinese", Cantonese: "Chinese" };

// Release-name tags; matched case-sensitively in UPPERCASE to avoid false positives.
const TAG_LANG: Record<string, string> = {
  ENG: "English", ITA: "Italian", FRE: "French", FRA: "French", VFF: "French", VF2: "French",
  TRUEFRENCH: "French", GER: "German", DEU: "German", SPA: "Spanish", ESP: "Spanish", LAT: "Latino",
  POR: "Portuguese", RUS: "Russian", UKR: "Ukrainian", POL: "Polish", PL: "Polish", DUT: "Dutch",
  NLD: "Dutch", TUR: "Turkish", JPN: "Japanese", KOR: "Korean", CHI: "Chinese", CHS: "Chinese",
  HIN: "Hindi", TAM: "Tamil", TEL: "Telugu", ARA: "Arabic", CZE: "Czech", HUN: "Hungarian",
  ROM: "Romanian", RUM: "Romanian", GRE: "Greek", SWE: "Swedish", NOR: "Norwegian", DAN: "Danish",
  FIN: "Finnish", HEB: "Hebrew", THA: "Thai", VIE: "Vietnamese",
};

const FLAG_RE = /[\u{1F1E6}-\u{1F1FF}]{2}/gu;
const WORD_RE = new RegExp(`\\b(${LANG_WORDS.join("|")})\\b`, "gi");
const TAG_RE = new RegExp(`(?:^|[\\s.\\-_\\[\\](|/•,])(${Object.keys(TAG_LANG).join("|")})(?=$|[\\s.\\-_\\[\\]()|/•,])`, "g");
const MULTI_RE = /\b(multi(?:-?audio)?|dual[\s.-]?audio|dual)\b/i;

export function parseLanguages(text: string): { languages: string[]; multiAudio: boolean } {
  const found: string[] = [];
  const add = (l?: string) => l && !found.includes(l) && found.push(l);

  for (const flag of text.match(FLAG_RE) ?? []) {
    const code = [...flag].map((c) => String.fromCharCode(c.codePointAt(0)! - 0x1f1e6 + 65)).join("");
    add(FLAG_LANG[code]);
  }
  for (const m of text.matchAll(WORD_RE)) {
    // "Italian.Job.2003" is a title inside a release name, not an audio track.
    const before = text[m.index! - 1] ?? " ";
    const after = text[m.index! + m[1].length] ?? " ";
    if (/[._]/.test(before) || /[._]/.test(after)) continue;
    const w = m[1][0].toUpperCase() + m[1].slice(1).toLowerCase();
    add(WORD_ALIAS[w] ?? w);
  }
  for (const m of text.matchAll(TAG_RE)) add(TAG_LANG[m[1]]);

  return { languages: found, multiAudio: MULTI_RE.test(text) || found.length > 1 };
}
