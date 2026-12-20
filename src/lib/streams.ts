/** Streams from the user's AIOStreams addon (Stremio stream protocol). */

import { addonBase, settings } from "./settings.svelte";
import { streamIdentity } from "./streamSelection";
import type { MediaType } from "./cinemeta";

export { formatSize, streamIdentity } from "./streamSelection";

export interface RawStream {
  name?: string;
  title?: string;
  description?: string;
  url?: string;
  infoHash?: string;
  behaviorHints?: { filename?: string; videoSize?: number; bingeGroup?: string; notWebReady?: boolean };
}

export type Quality = "4K" | "1080p" | "720p" | "SD" | "?";
export type HdrType = "Dolby Vision" | "HDR10+" | "HDR10" | "HDR" | "SDR";

export interface Stream {
  key: string;
  /** Which addon it came from ("AIOStreams", "Torrentio", …). */
  provider: string;
  url: string;
  quality: Quality;
  label: string; // "2160p · HDR10 · WEB-DL"
  meta: string; // "Atmos · 5.1 · HEVC"
  size?: number;
  hdr: boolean;
  hdrType: HdrType;
  source: string; // REMUX, BluRay, WEB-DL, WEBRip, HDTV, …, or "Other"
  codec: string; // HEVC, AV1, H.264 or "Other"
  audioFormat: string; // Atmos, TrueHD, DTS-HD MA, DTS, DD+, DD, AAC, FLAC or "Other"
  cached: boolean;
  /** Audio languages found in the stream description/filename, e.g. ["English", "Italian"]. */
  languages: string[];
  /** Release says multi / dual audio without (or besides) naming languages. */
  multiAudio: boolean;
  /** Languages couldn't be pinned to audio (e.g. a long list that likely includes subtitles). */
  languagesUncertain: boolean;
  /** Languages confirmed from the file's real audio tracks (after playing it once). */
  languagesVerified: boolean;
  filename?: string;
  raw: RawStream;
}

/** Streams plus any non-playable entries AIOStreams sent (errors, statistics, notes). */
export async function getStreamsWithNotices(
  manifestUrl: string,
  type: MediaType,
  id: string,
): Promise<{ streams: Stream[]; notices: string[] }> {
  const res = await fetch(`${addonBase(manifestUrl)}/stream/${type}/${encodeURIComponent(id)}.json`);
  if (!res.ok) throw new Error(`AIOStreams returned ${res.status}`);
  const { streams = [] } = (await res.json()) as { streams?: RawStream[] };
  const playable = (s: RawStream) => {
    if (!s.url || !/^https?:/i.test(s.url)) return false;
    try {
      return !!new URL(s.url).hostname;
    } catch {
      return false;
    }
  };
  // Keep addon order for ties and read the audio cache only once per response.
  const known = readKnown();
  const results: Stream[] = [];
  const notices: string[] = [];
  for (const raw of streams) {
    if (playable(raw)) {
      const stream = parseStream(raw, results.length);
      results.push(applyKnownLanguages(stream, known[streamIdentity(stream)]));
    } else {
      const notice = [raw.name, raw.title ?? raw.description].filter(Boolean).join(" — ").replace(/\s+/g, " ").trim();
      if (notice) notices.push(notice);
    }
  }
  return { streams: results, notices };
}

export async function getStreams(manifestUrl: string, type: MediaType, id: string): Promise<Stream[]> {
  return (await getStreamsWithNotices(manifestUrl, type, id)).streams;
}

/**
 * Streams from every configured source (AIOStreams first, then extra addons such as
 * Torrentio), fetched in parallel from this Mac. The same file found by two addons is
 * shown once; a failing source becomes a notice instead of breaking the list.
 */
export async function getAllStreams(type: MediaType, id: string): Promise<{ streams: Stream[]; notices: string[] }> {
  const sources = settings.allSources;
  const results = await Promise.all(
    sources.map(async (src, si) => {
      try {
        const r = await getStreamsWithNotices(src.url, type, id);
        return {
          streams: r.streams.map((st) => ({ ...st, provider: src.name, key: `${si}:${st.key}` })),
          notices: r.notices.map((n) => (si === 0 ? n : `${src.name}: ${n}`)),
        };
      } catch (e) {
        return { streams: [], notices: [`${src.name}: ${e instanceof Error ? e.message : e}`] };
      }
    }),
  );
  const seen = new Set<string>();
  const streams: Stream[] = [];
  for (const r of results)
    for (const st of r.streams) {
      const id = st.filename ? `${st.filename}|${st.size ?? ""}` : st.url;
      if (seen.has(id)) continue;
      seen.add(id);
      streams.push(st);
    }
  return { streams, notices: results.flatMap((r) => r.notices) };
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
  dv: /\b(dolby[ .-]?vision|dovi|dv)\b/i,
  hdr10only: /\bhdr[ .-]?10\b/i,
  hdr10p: /\bhdr[ .-]?10\s*(?:\+|plus\b)/i,
  hdr: /\bhdr(10)?\b/i,
  source: /\b(remux|blu-?ray|bdrip|web-?dl|webrip|web|hdtv|dvdrip|cam|ts)\b/i,
  codec: /\b(hevc|x265|h\.?265|av1|x264|h\.?264|avc)\b/i,
  audio: /\b(atmos|truehd|dts-?hd(?:[ .]?ma)?|dts-?x|dts|ddp ?5\.1|ddp|dd\+|eac3|ac3|aac|flac)\b/i,
  channels: /\b(7\.1|5\.1|2\.0)\b/,
  size: /(\d+(?:[.,]\d+)?)\s*([TGM])(i?)B\b/i,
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
      const power = "KMGT".indexOf(m[2].toUpperCase()) + 1;
      size = n * (m[3] ? 1024 : 1000) ** power;
    }
  }

  const dv = RE.dv.test(text);
  const hdrTag = RE.hdr10p.test(text) ? "HDR10+" : RE.hdr.test(text) ? "HDR" : "";
  const source = /\bremux\b/i.test(text) ? "remux" : text.match(RE.source)?.[1];
  const codec = text.match(RE.codec)?.[1];
  const audio = /\batmos\b/i.test(text) ? "atmos" : text.match(RE.audio)?.[1];
  const channels = text.match(RE.channels)?.[1];

  const hdrType: HdrType = dv ? "Dolby Vision" : hdrTag === "HDR10+" ? "HDR10+" : RE.hdr10only.test(text) ? "HDR10" : hdrTag ? "HDR" : "SDR";
  const audioFormat = audio ? normAudio(audio).replace(/^DTS-HD(?: MA)?$/, "DTS-HD MA") : "Other";
  // Row labels use exactly the same names as the filters.
  const label = [qualityName(quality), hdrType !== "SDR" ? hdrType : "", source && normSource(source)]
    .filter(Boolean)
    .join(" · ");
  const meta = [audioFormat !== "Other" ? audioFormat : "", channels, codec && normCodec(codec)]
    .filter(Boolean)
    .join(" · ");

  return {
    key: `${i}:${s.url}`,
    provider: "AIOStreams",
    url: s.url!,
    quality,
    label: label || firstLine(s.title || s.description || s.name || "Stream"),
    meta,
    size,
    hdr: dv || !!hdrTag,
    hdrType,
    source: source ? normSource(source) : "Other",
    codec: codec ? normCodec(codec) : "Other",
    audioFormat,
    cached: RE.cached.test(s.name ?? "") || RE.cached.test(text),
    ...parseLanguages(text),
    languagesVerified: false,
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
  if (l.startsWith("dts-hd") || l.startsWith("dtshd")) return "DTS-HD MA";
  if (l.replace("-", "") === "dtsx") return "DTS-X";
  if (l.startsWith("dts")) return "DTS";
  if (l.startsWith("ddp") || l === "dd+" || l === "eac3") return "DD+";
  if (l === "ac3") return "DD";
  return a.toUpperCase();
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
// Capitalised release-name tags ("Movie.2021.Rus.Ukr.Eng.mkv").
const CAP_TAG_LANG: Record<string, string> = {
  Rus: "Russian", Ukr: "Ukrainian", Eng: "English", Ita: "Italian", Fre: "French", Fra: "French",
  Ger: "German", Deu: "German", Spa: "Spanish", Esp: "Spanish", Jpn: "Japanese", Kor: "Korean",
  Pol: "Polish", Por: "Portuguese", Tur: "Turkish", Cze: "Czech", Hun: "Hungarian",
};
const CAP_TAG_RE = new RegExp(`(?:^|[\\s.\\-_\\[\\](|/•,])(${Object.keys(CAP_TAG_LANG).join("|")})(?=$|[\\s.\\-_\\[\\]()|/•,])`, "g");
// Russian scene voice-over markers and Cyrillic text are strong hints of a Russian track.
const RU_HINT = /\b(MVO|DVO|AVO)\b|[\u0400-\u04FF]{4,}/;

const MULTI_RE = /\b(multi(?:-?audio)?|dual[\s.-]?audio|dual)\b/i;

const SUB_LINE = /(💬|📝|🔤|🔠|\bsubs?\b|subtitles?|\bcc\b|subbed|\bsdh\b)/i;
const AUDIO_LINE = /(🗣|🔊|🎙|🎧|🌐|🌎|🌍|🌏|\baudio\b|\bdub(bed)?\b|\blang)/i;

function languagesIn(text: string): string[] {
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
  return found;
}

// AIOStreams' formatter writes audio languages after 🌎 and subtitles after 📝 —
// often on the same line ("🌎 English • Hindi📝 English"), so split on the markers, not lines.
const AIO_AUDIO = /🌎\s*([^\n📝]*)/u;
const AIO_SUBS = /📝[^\n]*/gu;

/**
 * Audio languages from a stream's description/filename.
 * - AIOStreams' explicit 🌎 audio field is authoritative when present.
 * - Subtitle lists (📝 …, "Subs: …") are always ignored.
 * - Otherwise: lines explicitly about audio/dubs, release-name tags, Russian scene hints.
 * Very long lists without an explicit audio marker are reported as uncertain.
 */
export function parseLanguages(text: string): { languages: string[]; multiAudio: boolean; languagesUncertain: boolean } {
  const explicit = text.match(AIO_AUDIO)?.[1];
  if (explicit !== undefined && languagesIn(explicit).length) {
    const languages = languagesIn(explicit);
    return { languages, multiAudio: languages.length > 1, languagesUncertain: false };
  }

  const noSubs = text.replace(AIO_SUBS, "");
  const lines = noSubs.split(/\n|\r/).filter((l) => !SUB_LINE.test(l));
  const audioLines = lines.filter((l) => AUDIO_LINE.test(l) && languagesIn(l).length);
  const pool = audioLines.length ? audioLines : lines;
  const languages: string[] = [];
  for (const l of pool) for (const lang of languagesIn(l)) if (!languages.includes(lang)) languages.push(lang);
  // Release-name tags (ITA.ENG, Rus.Eng) are reliable audio markers wherever they appear.
  const push = (lang?: string) => lang && !languages.includes(lang) && languages.push(lang);
  for (const l of lines) {
    for (const m of l.matchAll(TAG_RE)) push(TAG_LANG[m[1]]);
    for (const m of l.matchAll(CAP_TAG_RE)) push(CAP_TAG_LANG[m[1]]);
    if (RU_HINT.test(l)) push("Russian");
  }
  const uncertain = !audioLines.length && languages.length > 6;
  return { languages, multiAudio: MULTI_RE.test(noSubs) || languages.length > 1, languagesUncertain: uncertain };
}

// ---- Languages learned from real playback ----

const KNOWN_KEY = "mio:audio-langs";

function readKnown(): Record<string, string[]> {
  try {
    return JSON.parse(localStorage.getItem(KNOWN_KEY) ?? "{}");
  } catch {
    return {};
  }
}

export function rememberAudioLanguages(identity: string, languages: string[]) {
  if (!identity || !languages.length) return;
  const known = readKnown();
  known[identity] = languages;
  const keys = Object.keys(known);
  if (keys.length > 500) delete known[keys[0]];
  try {
    localStorage.setItem(KNOWN_KEY, JSON.stringify(known));
  } catch {
    /* storage full — not important */
  }
}

function applyKnownLanguages(s: Stream, known?: string[]): Stream {
  if (!known?.length) return s;
  return { ...s, languages: known, multiAudio: known.length > 1, languagesUncertain: false, languagesVerified: true };
}

/** Mark a stream's languages as verified from its real audio tracks. */
export function withVerifiedLanguages(s: Stream, languages: string[]): Stream {
  rememberAudioLanguages(streamIdentity(s), languages.length ? languages : ["Unknown"]);
  return { ...s, languages, multiAudio: languages.length > 1, languagesUncertain: false, languagesVerified: true };
}

/** ISO 639 codes mpv understands for `alang`, by display name. */
export const LANG_CODES: Record<string, string> = {
  English: "en,eng", Russian: "ru,rus", Ukrainian: "uk,ukr", Italian: "it,ita", French: "fr,fre,fra",
  German: "de,ger,deu", Spanish: "es,spa", Latino: "es,spa", Portuguese: "pt,por", Polish: "pl,pol",
  Dutch: "nl,dut,nld", Turkish: "tr,tur", Japanese: "ja,jpn", Korean: "ko,kor", Chinese: "zh,chi,zho",
  Hindi: "hi,hin", Arabic: "ar,ara", Czech: "cs,cze,ces", Hungarian: "hu,hun", Romanian: "ro,rum,ron",
  Greek: "el,gre,ell", Swedish: "sv,swe", Norwegian: "no,nor,nob", Danish: "da,dan", Finnish: "fi,fin",
  Hebrew: "he,heb", Thai: "th,tha", Vietnamese: "vi,vie", Bulgarian: "bg,bul", Croatian: "hr,hrv",
  Serbian: "sr,srp", Slovak: "sk,slo,slk", Slovenian: "sl,slv", Indonesian: "id,ind", Malay: "ms,may,msa",
  Tamil: "ta,tam", Telugu: "te,tel", Persian: "fa,per,fas", Lithuanian: "lt,lit", Latvian: "lv,lav",
  Estonian: "et,est", Malayalam: "ml,mal", Kannada: "kn,kan", Bengali: "bn,ben", Urdu: "ur,urd",
  Filipino: "fil,tl,tgl",
};

/** Display name for an ISO 639 code from mpv's track list. */
export function languageName(code?: string) {
  if (!code || /^(und|unknown)$/i.test(code)) return "";
  const c = code.toLowerCase().split("-")[0];
  for (const [name, codes] of Object.entries(LANG_CODES)) if (codes.split(",").includes(c)) return name === "Latino" ? "Spanish" : name;
  return code.toUpperCase();
}
