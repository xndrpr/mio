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
