#!/usr/bin/env bash
# Download prebuilt arm64 libmpv + FFmpeg dylibs (built for macOS 12+) from the IINA
# project into src-tauri/libmpv/. Homebrew's mpv is built for the macOS it runs on,
# so bundling it makes Mio.app refuse to launch on older macOS versions.
#
# Usage: scripts/fetch-libmpv.sh [version]   (default: latest)
set -euo pipefail

cd "$(dirname "$0")/.."
VERSION="${1:-latest}"
BASE="https://iina.io/dylibs/${VERSION}/arm64"
DEST="src-tauri/libmpv"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

echo "==> Fetching IINA dylibs ($VERSION, arm64)"
curl -fsSL "$BASE/filelist.txt" -o "$TMP/filelist.txt"
while IFS= read -r f; do
  [[ -z "$f" ]] && continue
  [[ "$f" =~ ^[A-Za-z0-9._+-]+\.dylib$ ]] || { echo "error: unexpected file name: $f" >&2; exit 1; }
  curl -fsSL "$BASE/$f" -o "$TMP/$f"
done < "$TMP/filelist.txt"

[[ -f "$TMP/libmpv.2.dylib" ]] || { echo "error: libmpv.2.dylib missing from download" >&2; exit 1; }

rm -rf "$DEST"
mkdir -p "$DEST"
mv "$TMP"/*.dylib "$DEST/"
# The linker looks for libmpv.dylib.
ln -s libmpv.2.dylib "$DEST/libmpv.dylib"

echo "    $(ls "$DEST"/*.dylib | wc -l | tr -d ' ') libraries in $DEST"
echo "    min macOS: $(for f in "$DEST"/*.dylib; do otool -l "$f" | awk '/minos/{print $2; exit}'; done | sort -V | tail -1)"
