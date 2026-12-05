#!/usr/bin/env bash
# Build a standalone Mio.app (libmpv and its dylibs bundled into Contents/Frameworks)
# and a compressed DMG next to it.
#
# libmpv comes from scripts/fetch-libmpv.sh (prebuilt for macOS 12+), so the app
# also runs on older macOS versions than the one it was built on.
#
# Needs: Rust (rustup) and Node.
set -euo pipefail

cd "$(dirname "$0")/.."
export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"

LIBMPV="src-tauri/libmpv"
[[ -f "$LIBMPV/libmpv.2.dylib" ]] || scripts/fetch-libmpv.sh

echo "==> Building Mio.app"
npm run tauri build -- --bundles app

APP="src-tauri/target/release/bundle/macos/Mio.app"
BIN="$APP/Contents/MacOS/mio"
FW="$APP/Contents/Frameworks"

echo "==> Bundling libmpv and dependencies"
rm -rf "$FW"
mkdir -p "$FW"
find "$LIBMPV" -name '*.dylib' -type f -exec cp {} "$FW/" \;

# The binary must load libmpv via @rpath, and nothing may point outside the bundle.
if ! otool -L "$BIN" | grep -q "@rpath/libmpv.2.dylib"; then
  echo "error: $BIN does not link @rpath/libmpv.2.dylib (was it built against Homebrew's?)" >&2
  exit 1
fi
if otool -L "$BIN" "$FW"/*.dylib | grep -qE "/opt/homebrew|/usr/local"; then
  echo "error: some libraries reference Homebrew paths" >&2
  otool -L "$BIN" "$FW"/*.dylib | grep -E "/opt/homebrew|/usr/local" >&2
  exit 1
fi
for f in "$BIN" "$FW"/*.dylib; do
  for dep in $(otool -L "$f" | awk 'NR>1 && $1 ~ /^@rpath\//{sub("@rpath/","",$1); print $1}'); do
    [[ -f "$FW/$dep" ]] || { echo "error: $(basename "$f") needs missing $dep" >&2; exit 1; }
  done
done

MINOS="$(for f in "$BIN" "$FW"/*.dylib; do otool -l "$f" | awk '/minos/{print $2; exit}'; done | sort -V | tail -1)"
echo "    requires macOS $MINOS or later"

echo "==> Signing (ad-hoc)"
codesign --force --sign - "$FW"/*.dylib 2>/dev/null
codesign --force --deep --sign - "$APP" 2>/dev/null

echo "==> Creating DMG"
DMG="src-tauri/target/release/bundle/Mio.dmg"
STAGE="$(mktemp -d)"
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
rm -f "$DMG"
hdiutil create -volname Mio -srcfolder "$STAGE" -ov -format ULFO "$DMG" >/dev/null 2>&1
rm -rf "$STAGE"

echo
echo "App: $(du -sh "$APP" | cut -f1)  $APP"
echo "DMG: $(du -sh "$DMG" | cut -f1)  $DMG"
