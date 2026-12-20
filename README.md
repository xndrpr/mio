<p align="center">
  <img src="design/logo/mio-icon-1024.png" width="128" height="128" alt="Mio app icon">
</p>

<h1 align="center">Mio</h1>

<p align="center">
  A lean, native-feeling macOS player for films, series and anime.<br>
  Browse like Apple TV, play anything with mpv, bring your own streams.
</p>

<p align="center">
  <sub><del>Stre</del>mio = <b>Mio</b>. Same idea, less baggage.</sub>
</p>

<p align="center">
  <img src="docs/screenshots/home.jpg" alt="Mio home screen" width="900">
</p>

<table>
  <tr>
    <td><img src="docs/screenshots/title.jpg" alt="Title page with seasons and episodes"></td>
    <td><img src="docs/screenshots/discover.jpg" alt="Discover grid"></td>
  </tr>
</table>

## What it is

Mio is a small, fast replacement for the Stremio desktop app, built for one person's workflow and polished like a Mac app should be:

- **No accounts, no telemetry, no addon store.** Settings, your list and watch progress stay on your Mac.
- **Streams come from you.** Point Mio at your [AIOStreams](https://github.com/Viren070/AIOStreams) manifest (typically configured with a debrid service such as TorBox), and optionally extra Stremio stream addons. Mio doesn't host, index or provide any content.
- **A real player.** Video plays through libmpv inside the window: MKV, HEVC, Dolby Vision/HDR, multiple audio and subtitle tracks, with hardware decoding.

The whole app is a ~29 MB DMG.

## Features

**Browse**
- Home with a featured hero, *Up Next*, *My List*, top films, trending series, trending anime and genres
- Discover: films, series and anime; popular, top rated or by year; genre filters; infinite scroll
- Live search across films, series and anime
- Title pages with seasons, episode thumbnails, cast photos and trailers
- Anime via the catalogs your AIOStreams manifest provides (e.g. Anime Kitsu)

**Sources**
- Play resumes the last stream and audio language you used for that film or episode. For a new title, Mio favors manageable HD files, Instant availability and your preferred audio language. Addon order breaks ties.
- **Change stream** shows up to three picks, including an HDR option when a suitable one is available. Choose an audio language or turn on HDR to narrow those picks and update Play. **Browse all** opens the full list and filters. If your previous stream disappears or the suggested file is 15 GB or larger, quick play opens the title for review. A large file you already chose resumes directly.
- Dropdown filters: quality, HDR (Dolby Vision, HDR10+, HDR10, SDR), audio language, audio format, source (REMUX, BluRay, WEB-DL…), codec, size, Instant (cached) only, addon
- Audio languages read from AIOStreams' language field, release tags and flags. **Check audio** reads the actual tracks for up to 12 Instant files at a time.
- Extra stream sources (e.g. Torrentio) queried straight from your Mac and merged into one list
- *Import from Stremio*: reuse the addons you already set up in Stremio for Mac

**Player**
- Glass overlay controls, seek bar with frame previews (GPU-rendered thumbnail strip), two-column audio/subtitle picker
- Resume where you left off, Up Next for the following episode, preferred audio language
- Media keys, AirPods and Control Center, plus the Now Playing widget
- Keeps the display awake while playing

**Feels native**
- Use the moon button in the toolbar or player to choose Ember, Dusk or Classic. Drifting lights appear on featured artwork and paused video. Turn them off separately or use macOS Reduce Motion.
- Player controls show the estimated finish time. In Ember and Dusk, each seek preview casts a soft glow in the colours of the scene.
- Real macOS menu bar, two-finger swipe back/forward, window position remembered, no launch flash
- Header aligned to the actual traffic-light buttons (measured from AppKit), sliding segmented controls, spring animations

## Install

Mio currently targets **macOS on Apple Silicon** and is built from source. See below.

Builds run on macOS 12 or later and are ad-hoc signed (not notarized). The first time you open one, right-click **Mio.app → Open**, or run `xattr -dr com.apple.quarantine /Applications/Mio.app`.

## Setup

1. Open **Settings** (⌘,).
2. Paste your **AIOStreams manifest URL**, or click **Import from Stremio** to reuse the addon you already use there.
3. Optional: add **Extra sources**, such as a personal Torrentio link (Torrentio blocks shared AIOStreams servers but works from your own Mac).
4. Optional: pick a **preferred audio language**.

If a title shows no sources, turn off *hide errors* in your AIOStreams configuration. Mio then shows AIOStreams' error messages under **Playback**.

## Build from source

Requirements: macOS 13+, Node 20+, Rust (stable) and Homebrew.

```bash
brew install mpv rustup
rustup default stable          # rustup from Homebrew is keg-only:
export PATH="/opt/homebrew/opt/rustup/bin:$PATH"

npm install
npm run tauri dev              # run in development
npm run build:mac              # standalone Mio.app + Mio.dmg in src-tauri/target/release/bundle/
```

`npm run build:mac` bundles libmpv and its dependencies into `Mio.app/Contents/Frameworks`, so the app runs without Homebrew. It uses the prebuilt libmpv/FFmpeg dylibs published by [IINA](https://iina.io) (built for macOS 12+), which `scripts/fetch-libmpv.sh` downloads into `src-tauri/libmpv/`. Homebrew's mpv is built for your own macOS version, so an app bundling it won't launch on older ones. Without `src-tauri/libmpv/`, development builds fall back to Homebrew's libmpv.

## Shortcuts

| Where | Keys |
| --- | --- |
| Anywhere | `/` or ⌘F search · ⌘1/2/3 Home/Discover/Library · ⌘[ / ⌘] back/forward · ⌘, settings |
| Player | Space/K play/pause · ←/→ 10 s (⇧ 60 s) · ↑/↓ volume · M mute · F full screen · Esc close |
| Player (menu bar) | ⌘← / ⌘→ skip · ⌘⇧→ next episode · ⌘. stop |

## How it works

- **Shell:** Tauri 2 (Rust) with a WKWebView; UI in Svelte 5 / SvelteKit (static SPA).
- **Video:** macOS mpv can't embed into a foreign view (`--wid` is X11/Windows/Android only), so Mio uses the libmpv **render API**. An `NSOpenGLView` sits *behind* a transparent web view, and a render thread draws mpv frames into it ([`video.rs`](src-tauri/src/video.rs)). The controls are HTML on top.
- **Seek previews:** a second, silent mpv instance renders keyframes into an offscreen OpenGL framebuffer (same GPU path, so HDR/DV colours are right) and fills a thumbnail strip in the background ([`preview.rs`](src-tauri/src/preview.rs)).
- **Native bits:** menu bar ([`menu.rs`](src-tauri/src/menu.rs)), Now Playing and media keys via MediaPlayer ([`nowplaying.rs`](src-tauri/src/nowplaying.rs)), a display-sleep assertion ([`power.rs`](src-tauri/src/power.rs)), traffic-light geometry ([`chrome.rs`](src-tauri/src/chrome.rs)), audio-track probing ([`probe.rs`](src-tauri/src/probe.rs)).
- **Data:** metadata from [Cinemeta](https://v3-cinemeta.strem.io) (IMDb ids) and from your AIOStreams manifest (e.g. `kitsu:` ids); cast photos from Wikipedia; streams from your addons via the Stremio addon protocol.

## Privacy

Mio has no backend and no analytics. It only talks to the services you'd expect: Cinemeta and Wikipedia for metadata and photos, artwork CDNs, and the addon URLs you configure (which may contain your debrid key and are stored only in Mio's local storage on your Mac).

## Disclaimer

Mio is a media player and catalog browser. It doesn't host, index, link to or distribute any content, and it isn't affiliated with Stremio, AIOStreams, Torrentio, TorBox, Kitsu or IMDb. You're responsible for the sources you configure and for complying with the laws where you live.

## License

Mio's source code is released under the [MIT License](LICENSE).

Release builds bundle **libmpv** and **FFmpeg**, which are built with GPL components, so the bundled libraries, and the app binary distributed with them, are covered by the GPL. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
