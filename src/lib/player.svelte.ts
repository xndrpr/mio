import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface Track {
  id: number;
  type: "video" | "audio" | "sub";
  title?: string;
  lang?: string;
  codec?: string;
  "audio-channels"?: number;
  "demux-channel-count"?: number;
  external?: boolean;
  default?: boolean;
  forced?: boolean;
  selected?: boolean;
}

/** Reactive mirror of the embedded mpv instance. */
class Player {
  time = $state(0);
  duration = $state(0);
  paused = $state(false);
  buffering = $state(true);
  seeking = $state(false);
  ended = $state(false);
  cacheEnd = $state(0); // absolute timestamp of the last buffered packet
  volume = $state(100);
  muted = $state(false);
  tracks = $state<Track[]>([]);
  loaded = $state(false);
  error = $state<string | null>(null);

  #unlisten: UnlistenFn | null = null;

  #restoreTracks?: { audio?: number; sub: number | "no" };

  async open(
    url: string,
    start?: number,
    meta: { title?: string; subtitle?: string; alang?: string; restoreTracks?: boolean } = {},
  ) {
    if (!meta.restoreTracks) this.#restoreTracks = undefined;
    else if (this.tracks.length) {
      this.#restoreTracks = {
        audio: this.audioTracks.find((t) => t.selected)?.id,
        sub: this.subTracks.find((t) => t.selected)?.id ?? "no",
      };
    }
    this.reset();
    const resume = start && start > 5 ? start : null;
    this.time = resume ?? 0;
    if (!this.#unlisten) {
      this.#unlisten = await listen<{ name: string; value: unknown }>("mpv", (e) =>
        this.#apply(e.payload.name, e.payload.value),
      );
    }
    try {
      await invoke("player_open", {
        url,
        start: resume,
        title: meta.title ?? null,
        subtitle: meta.subtitle ?? null,
        alang: meta.alang ?? null,
      });
    } catch (e) {
      this.error = String(e);
    }
  }

  async close() {
    await invoke("player_close").catch(() => {});
    this.#unlisten?.();
    this.#unlisten = null;
  }

  command(...args: (string | number)[]) {
    return invoke("player_command", { args: args.map(String) }).catch((e) => console.warn(e));
  }

  set(name: string, value: string | number | boolean) {
    return invoke("player_set", { name, value }).catch((e) => console.warn(e));
  }

  togglePause = () => this.set("pause", !this.paused);
  seekBy = (s: number) => this.command("seek", s, "relative+exact");
  seekTo = (s: number) => this.command("seek", Math.max(0, s), "absolute+keyframes");
  setVolume = (v: number) => this.set("volume", Math.round(Math.min(100, Math.max(0, v))));
  toggleMute = () => this.set("mute", !this.muted);
  selectTrack = (type: "audio" | "sub", id: number | "no") => {
    // Optimistic: show the checkmark immediately; mpv confirms via a fresh track list.
    this.tracks = this.tracks.map((t) => (t.type === type ? { ...t, selected: t.id === id } : t));
    return this.set(type === "audio" ? "aid" : "sid", String(id));
  };

  get audioTracks() {
    return this.tracks.filter((t) => t.type === "audio");
  }
  get subTracks() {
    return this.tracks.filter((t) => t.type === "sub");
  }

  reset() {
    this.time = 0;
    this.duration = 0;
    this.paused = false;
    this.buffering = true;
    this.seeking = false;
    this.ended = false;
    this.cacheEnd = 0;
    this.tracks = [];
    this.loaded = false;
    this.error = null;
  }

  #apply(name: string, v: unknown) {
    switch (name) {
      case "time-pos":
        // Keep the resume point if mpv loses the stream.
        if (typeof v === "number") this.time = v;
        break;
      case "duration":
        this.duration = (v as number) ?? 0;
        break;
      case "pause":
        this.paused = !!v;
        break;
      case "paused-for-cache":
        this.buffering = !!v;
        break;
      case "seeking":
        this.seeking = !!v;
        break;
      case "eof-reached":
        this.ended = !!v;
        break;
      case "volume":
        this.volume = (v as number) ?? 100;
        break;
      case "mute":
        this.muted = !!v;
        break;
      case "demuxer-cache-time":
        this.cacheEnd = (v as number) ?? 0;
        break;
      case "track-list":
        this.tracks = Array.isArray(v) ? (v as Track[]) : [];
        break;
      case "file-loaded":
        if (this.#restoreTracks) {
          const { audio, sub } = this.#restoreTracks;
          this.#restoreTracks = undefined;
          if (audio !== undefined) void this.set("aid", String(audio));
          void this.set("sid", String(sub));
        }
        this.loaded = true;
        this.buffering = false;
        break;
      case "error":
        if (!this.loaded) this.error = String(v);
        break;
    }
  }
}

export const player = new Player();

export function formatTime(s: number) {
  if (!isFinite(s) || s < 0) s = 0;
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = Math.floor(s % 60);
  const mm = h ? String(m).padStart(2, "0") : String(m);
  return `${h ? h + ":" : ""}${mm}:${String(sec).padStart(2, "0")}`;
}

const LANGS: Record<string, string> = {
  en: "English", eng: "English", uk: "Ukrainian", ukr: "Ukrainian", ru: "Russian", rus: "Russian",
  es: "Spanish", spa: "Spanish", fr: "French", fre: "French", fra: "French", de: "German", ger: "German",
  deu: "German", it: "Italian", ita: "Italian", pt: "Portuguese", por: "Portuguese", ja: "Japanese",
  jpn: "Japanese", ko: "Korean", kor: "Korean", zh: "Chinese", chi: "Chinese", zho: "Chinese",
  pl: "Polish", pol: "Polish", nl: "Dutch", dut: "Dutch", tr: "Turkish", tur: "Turkish",
};

export function trackLabel(t: Track) {
  const lang = t.lang ? (LANGS[t.lang.toLowerCase()] ?? t.lang.toUpperCase()) : "";
  const name = t.title && t.title !== lang ? t.title : "";
  const ch = t["demux-channel-count"] ?? t["audio-channels"];
  const chLabel = t.type === "audio" && ch ? (ch >= 6 ? `${ch - 1}.1` : ch === 2 ? "Stereo" : ch === 1 ? "Mono" : `${ch}ch`) : "";
  const codec = t.codec ? t.codec.toUpperCase().replace("EAC3", "DD+").replace(/^AC3$/, "DD").replace("TRUEHD", "TrueHD").replace("SUBRIP", "SRT").replace("HDMV_PGS_SUBTITLE", "PGS").replace("ASS", "ASS") : "";
  return {
    lang: lang || (name ? "" : `Track ${t.id}`),
    name,
    main: [lang, name].filter(Boolean).join(" · ") || `Track ${t.id}`,
    detail: [chLabel, t.forced ? "Forced" : "", t.external ? "External" : "", codec].filter(Boolean).join(" · "),
  };
}
