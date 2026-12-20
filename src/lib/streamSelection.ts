import type { Stream } from "./streams";

export interface PlayedStream {
  id: string;
  summary: string;
  language?: string;
}

export function formatSize(bytes: number) {
  if (bytes >= 1e12) return (bytes / 1e12).toFixed(1) + " TB";
  if (bytes >= 1e9) return (bytes / 1e9).toFixed(1) + " GB";
  return Math.round(bytes / 1e6) + " MB";
}

/** Match fresh addon results without saving playable URLs or their credentials in history. */
export function streamIdentity(s: Pick<Stream, "filename" | "size" | "url"> & Partial<Pick<Stream, "raw">>) {
  if (s.filename) return `${s.filename}|${s.size ?? ""}`;
  if (s.raw?.infoHash) return `info:${s.raw.infoHash}`;
  // Some addons use one endpoint for every file. Keep file selectors, drop transient signatures.
  const url = new URL(s.url);
  for (const key of [...url.searchParams.keys()]) {
    if (/^(token|expires?|signature|sig|auth|key|x-amz-.+)$/i.test(key)) url.searchParams.delete(key);
  }
  url.hash = "";
  let fingerprint = 2166136261;
  for (const c of url.href) fingerprint = Math.imul(fingerprint ^ c.charCodeAt(0), 16777619);
  return `link:${fingerprint >>> 0}|${s.size ?? ""}`;
}

export function streamSummary(s: Stream) {
  return [s.quality !== "?" && s.quality, s.hdr && s.hdrType, s.size && formatSize(s.size), s.provider].filter(Boolean).join(" · ");
}

export const isLarge = (s: Stream) => (s.size ?? 0) >= 15e9;
const isCamera = (s: Stream) => s.source === "CAM" || s.source === "TS";

function priority(s: Stream, language: string) {
  const size = s.size ?? 0;
  const matches = language && !s.languagesUncertain && s.languages.includes(language);
  // Compare in order. A cache hit or language tag shouldn't push a 60 GB remux to the top.
  return [
    Number(isCamera(s)),
    size >= 40e9 ? 2 : isLarge(s) ? 1 : 0,
    matches ? 0 : 1,
    Number(!size && (s.quality === "4K" || s.source === "REMUX")),
    Number(!s.cached),
    ({ "1080p": 0, "720p": 1, "4K": 2, SD: 3, "?": 4 })[s.quality],
    isLarge(s) ? size : !size ? 2 : size > 8e9 ? 1 : 0,
    Number(s.source === "REMUX"),
  ];
}

/** Keep addon order as the tie-breaker. A previous choice always beats our defaults. */
export function selectStreams(
  streams: Stream[],
  previous?: PlayedStream,
  language = "",
  filters: { audio?: string; hdrOnly?: boolean } = {},
) {
  // Settings are a preference. An explicit choice on the title page is a requirement.
  const saved = previous && streams.find((s) => streamIdentity(s) === previous.id);
  const matches = streams.filter((s) =>
    (!filters.hdrOnly || s.hdr) &&
    (!filters.audio || (!s.languagesUncertain && s.languages.includes(filters.audio))),
  );
  const last = saved && matches.includes(saved) ? saved : undefined;
  const byPreference = matches
    .map((stream) => ({ stream, rank: priority(stream, filters.audio ?? language) }))
    .sort((a, b) => {
      for (let i = 0; i < a.rank.length; i++) {
        const diff = a.rank[i] - b.rank[i];
        if (diff) return diff;
      }
      return 0;
    })
    .map(({ stream }) => stream);
  const primary = last ?? byPreference.at(0);
  const picks: { stream: Stream; label: string }[] = [];
  if (primary) {
    picks.push({ stream: primary, label: last ? "Last played" : isLarge(primary) ? "Large file" : "Recommended" });
    const add = (stream: Stream | undefined, label: string) => {
      if (stream && !picks.some((p) => p.stream === stream)) picks.push({ stream, label });
    };
    const alternatives = byPreference.filter((s) => !isCamera(s) && !isLarge(s));
    if (last) add(alternatives[0], "Recommended");
    if (!picks.some((p) => p.stream.hdr)) add(alternatives.find((s) => s.hdr), "HDR pick");
    // Only offer a smaller file if it saves at least a quarter of the data.
    const smaller = alternatives.filter((s) => s.size && primary.size && s.size <= primary.size * 0.75);
    add(smaller.find((s) => s.quality === "720p" || s.quality === "1080p") ?? smaller[0], "Smaller file");
    if (primary.quality !== "4K") add(alternatives.find((s) => s.quality === "4K"), "Ultra HD");
  }
  // Direct play has no file details on screen. Show the title page first if the
  // saved stream disappeared or the only good option is unusually large.
  const autoPlay = last ?? (!previous && primary && !isLarge(primary) ? primary : undefined);
  const ranked = last ? [last, ...byPreference.filter((s) => s !== last)] : byPreference;
  return { primary, last, missingPrevious: !!previous && !saved, autoPlay, picks: picks.slice(0, 3), ranked };
}
