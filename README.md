# Mio

A small, fast macOS player for films and series. Mio browses titles from Cinemeta, gets streams from your
[AIOStreams](https://github.com/Viren070/AIOStreams) addon (set up with TorBox), and plays them in-window with mpv.
It has no accounts and no addon system, and everything is stored locally.

## Features

- **Home:** featured hero, Up Next, My List, Top Films, Trending Series and genres
- **Discover:** films and series, sorted by popular, top rated or year, with genre filters and infinite scroll
- **Search:** live results with a top match
- **Title page:** seasons and episodes, a source picker that keeps AIOStreams' ranking, and cast and info
- **Player:** libmpv with hardware decoding (MKV, HEVC, HDR, multiple audio tracks), subtitle and audio menus,
  resume, next episode, and keeps the display awake while playing
- **Library:** your saved list and continue watching

## Develop

Requirements: Node, Rust (`brew install rustup && rustup default stable`), `brew install mpv`.

```bash
npm install
npm run tauri dev
```

rustup from Homebrew is keg-only, so add `/opt/homebrew/opt/rustup/bin` to your `PATH`.

## Build a standalone app

```bash
brew install dylibbundler
npm run build:mac
```

This produces `src-tauri/target/release/bundle/macos/Mio.app` (about 67 MB with libmpv and FFmpeg bundled) and
`Mio.dmg` (about 29 MB). The app is ad-hoc signed. On first launch, right-click it and choose **Open**.

## Setup

Open **Settings** (⌘,) and paste your AIOStreams manifest URL. Mio never needs your TorBox key.

## Shortcuts

| Where | Keys |
| --- | --- |
| Anywhere | `/` or ⌘F search · ⌘[ / ⌘] back/forward · ⌘, settings |
| Player | Space/K play-pause · ←/→ 10s (⇧ 60s) · ↑/↓ volume · M mute · F full screen · Esc close |

## How playback works

macOS mpv can't embed into a foreign view (`--wid` is X11/Windows/Android only). Mio uses the libmpv render
API instead: an `NSOpenGLView` sits behind a transparent WKWebView, and a render thread draws mpv frames into it
(`src-tauri/src/video.rs`). The controls are plain HTML on top.

The UI follows the Lantern design in `docs/design/`.
