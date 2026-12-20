// Run with node --test on Node 22.18+.
import { test } from "node:test";
import assert from "node:assert/strict";
import { selectStreams, streamIdentity, streamSummary } from "../src/lib/streamSelection.ts";

function stream(name, quality, gb, extra = {}) {
  return {
    url: `https://example.test/${name}`,
    filename: name + ".mkv",
    size: gb ? gb * 1e9 : undefined,
    provider: "Test",
    quality,
    cached: true,
    languages: [],
    source: "WEB-DL",
    raw: {},
    ...extra,
  };
}

const saved = (s) => ({ id: streamIdentity(s), summary: streamSummary(s) });
const huge = stream("remux", "4K", 60, { source: "REMUX" });
const hd = stream("hd", "1080p", 4);
const small = stream("small", "720p", 1);
const uhd = stream("uhd", "4K", 10);

test("the default and shortlist skip oversized files while all streams remain accessible", () => {
  const streams = [huge, uhd, small, hd, stream("similar", "1080p", 5)];
  const result = selectStreams(streams);
  assert.equal(result.primary, hd);
  assert.equal(result.autoPlay, hd);
  assert.deepEqual(result.picks.map((p) => p.stream), [hd, small, uhd]);
  assert.equal(result.ranked.length, streams.length);
  assert.equal(result.ranked.at(-1), huge);
  assert.equal(streams[0], huge);
});

test("resume finds the chosen file even after reordering and refreshing its URL", () => {
  const fresh = { ...huge, url: "https://another.test/new-link" };
  const result = selectStreams([hd, small, fresh], saved(huge));
  assert.equal(result.last, fresh);
  assert.equal(result.primary, fresh);
  assert.equal(result.autoPlay, fresh);
  assert.equal(result.ranked[0], fresh);
  assert.equal(result.picks[0].label, "Last played");
  assert.equal(result.picks[1].stream, hd);
  assert.ok(result.picks.length <= 3);
  assert.equal(new Set(result.picks.map((p) => p.stream)).size, result.picks.length);
});

test("a missing release, an empty list or only large files require review", () => {
  const missing = selectStreams([hd], saved(small));
  assert.equal(missing.primary, hd);
  assert.equal(missing.last, undefined);
  assert.equal(missing.autoPlay, undefined);
  assert.equal(selectStreams([]).autoPlay, undefined);
  assert.deepEqual(selectStreams([]).picks, []);
  const large = selectStreams([huge, stream("large", "4K", 15)]);
  assert.equal(large.autoPlay, undefined);
  assert.equal(large.picks[0].label, "Large file");
  assert.equal(large.primary.size, 15e9);
});

test("prefer confident language matches, Instant availability and reasonable sizes", () => {
  const french = { ...small, languages: ["French"] };
  assert.equal(selectStreams([hd, french], undefined, "French").primary, french);
  assert.equal(selectStreams([hd, { ...french, languagesUncertain: true }], undefined, "French").primary, hd);
  assert.equal(selectStreams([{ ...huge, languages: ["French"] }, hd], undefined, "French").primary, hd);
  assert.equal(selectStreams([{ ...hd, cached: false }, small]).primary, small);
  assert.equal(selectStreams([stream("cam", "1080p", 1, { source: "CAM" }), hd]).primary, hd);
  assert.equal(selectStreams([stream("unknown", "4K"), hd]).primary, hd);
  assert.equal(selectStreams([stream("bulky", "1080p", 12), hd]).primary, hd);
});

test("without filenames, renewed signatures match but distinct file selectors stay separate", () => {
  const link = (file, token) => ({ ...hd, filename: undefined, url: `https://example.test/play?file=${file}&token=${token}` });
  const previous = saved(link(1, "private"));
  assert.doesNotMatch(JSON.stringify(previous), /private|https/);
  const fresh = link(1, "renewed");
  assert.equal(selectStreams([link(2, "renewed"), fresh], previous).last, fresh);
});

const hdr = { ...uhd, hdr: true, hdrType: "HDR10+", languages: ["English", "French"] };
const dv = { ...huge, hdr: true, hdrType: "Dolby Vision", languages: ["Japanese"] };

test("reserve an HDR pick without displacing the default or promoting a 60 GB file", () => {
  const result = selectStreams([dv, hdr, hd, small]);
  assert.deepEqual(result.picks.map((p) => p.stream), [hd, hdr, small]);
  assert.equal(result.picks[1].label, "HDR pick");
  assert.equal(streamSummary(hdr), "4K · HDR10+ · 10.0 GB · Test");
  assert.deepEqual(selectStreams([dv, hd]).picks.map((p) => p.stream), [hd]);
  assert.deepEqual(selectStreams([hdr, hd], saved(hdr)).picks.map((p) => p.stream), [hdr, hd]);
  assert.equal(selectStreams([hd, hdr], undefined, "French").picks.filter((p) => p.stream.hdr).length, 1);
});

test("the settings language ranks results, while title filters narrow them before choosing", () => {
  const french = { ...small, languages: ["French"] };
  const english = { ...hd, languages: ["English"] };
  const streams = [dv, hdr, french, english];
  const previous = saved(english);
  assert.equal(selectStreams(streams, undefined, "English").ranked.length, 4);
  const picks = selectStreams(streams, previous, "English", { audio: "French" });
  assert.equal(picks.primary, french);
  assert.deepEqual(picks.ranked, [french, hdr]);
  assert.equal(picks.last, undefined);
  assert.equal(picks.missingPrevious, false);
  const both = selectStreams(streams, previous, "English", { audio: "French", hdrOnly: true });
  assert.deepEqual(both.ranked, [hdr]);
  assert.equal(selectStreams(streams, previous).last, english);
  assert.equal(selectStreams([hdr], previous).missingPrevious, true);
});

test("HDR filtering shows large-only results with a warning and respects unavailable combinations", () => {
  const result = selectStreams([hd, dv], undefined, "", { hdrOnly: true });
  assert.equal(result.primary, dv);
  assert.equal(result.picks[0].label, "Large file");
  assert.equal(result.autoPlay, undefined);
  const uncertain = { ...hdr, languagesUncertain: true };
  const none = selectStreams([uncertain, dv], undefined, "Japanese", { audio: "French", hdrOnly: true });
  assert.equal(none.primary, undefined);
  assert.deepEqual(none.picks, []);
});
