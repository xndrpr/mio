# Third-party notices

Mio's own source code is MIT-licensed (see [LICENSE](LICENSE)). It builds on the
projects below, which keep their own licenses.

## Bundled in release builds

`npm run build:mac` copies these native libraries from [IINA](https://iina.io) into
`Mio.app/Contents/Frameworks`:

| Component | License | Source |
| --- | --- | --- |
| [mpv / libmpv](https://mpv.io) | GPL-2.0-or-later (built with GPL features) | https://github.com/mpv-player/mpv |
| [FFmpeg](https://ffmpeg.org) | GPL-2.0-or-later (built with x264/x265) | https://ffmpeg.org/download.html |
| [libplacebo](https://code.videolan.org/videolan/libplacebo) | LGPL-2.1-or-later | https://code.videolan.org/videolan/libplacebo |
| x264, x265 | GPL-2.0-or-later | https://www.videolan.org/developers/ |
| libass, HarfBuzz, FreeType, and other mpv/FFmpeg dependencies | various (LGPL, MIT, BSD, FTL, ISC…) | prebuilt by the [IINA](https://github.com/iina/iina) project; see each upstream project |

Because GPL libraries are linked into the distributed app, binary builds of Mio
are covered by the GPL (version 3 or later, given the Apache-2.0 Rust
dependencies). The complete corresponding source is this repository plus the
upstream sources linked above, at the versions bundled by IINA. To get the
exact list of bundled libraries for a build, run:

```bash
otool -L Mio.app/Contents/Frameworks/*.dylib
```

## Libraries used at build time / in the app

- [Tauri](https://tauri.app) (MIT / Apache-2.0)
- [Svelte](https://svelte.dev) and [SvelteKit](https://kit.svelte.dev) (MIT)
- [libmpv2](https://crates.io/crates/libmpv2) Rust bindings (LGPL-2.1)
- [objc2](https://github.com/madsmtm/objc2) family of crates (MIT)
- [rusqlite](https://github.com/rusqlite/rusqlite) (MIT)
- Other crates and npm packages listed in `src-tauri/Cargo.lock` and `package-lock.json`, under their own licenses

## Data sources

- Metadata: [Cinemeta](https://v3-cinemeta.strem.io) and images from metahub; anime metadata from the user's AIOStreams manifest (e.g. Anime Kitsu)
- Cast photos: [Wikipedia](https://www.wikipedia.org) page summaries (Wikimedia Commons images, under their respective licenses)
