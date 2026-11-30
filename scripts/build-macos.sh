#!/usr/bin/env bash
# Build a standalone Mio.app (libmpv and its dylibs bundled into Contents/Frameworks)
# and a compressed DMG next to it.
#
# Needs: Rust (rustup), Node, Homebrew mpv and dylibbundler.
#   brew install mpv dylibbundler
set -euo pipefail

cd "$(dirname "$0")/.."
export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"

echo "==> Building Mio.app"
npm run tauri build -- --bundles app

APP="src-tauri/target/release/bundle/macos/Mio.app"
BIN="$APP/Contents/MacOS/mio"
FW="$APP/Contents/Frameworks"

echo "==> Bundling libmpv and dependencies"
rm -rf "$FW"
mkdir -p "$FW"
dylibbundler --overwrite-dir --bundle-deps --create-dir \
  --fix-file "$BIN" \
  --dest-dir "$FW" \
  --install-path "@executable_path/../Frameworks/" \
  --search-path /opt/homebrew/lib >/dev/null

# Nothing may still point into Homebrew.
if otool -L "$BIN" "$FW"/*.dylib | grep -q "/opt/homebrew"; then
  echo "error: some libraries still reference /opt/homebrew" >&2
  otool -L "$BIN" "$FW"/*.dylib | grep "/opt/homebrew" >&2
  exit 1
fi

# dylibbundler can add an rpath a library already has; dyld refuses duplicates.
for f in "$BIN" "$FW"/*.dylib; do
  otool -l "$f" | awk '/LC_RPATH/{getline; getline; print $2}' | sort | uniq -d | while read -r rp; do
    install_name_tool -delete_rpath "$rp" "$f" 2>/dev/null
  done
done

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
