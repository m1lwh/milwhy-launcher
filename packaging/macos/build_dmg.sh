#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
VERSION="${1:-$(sed -n 's/^version = "\([^"]*\)"/\1/p' "$ROOT_DIR/Cargo.toml" | head -n 1)}"
BIN_PATH="$ROOT_DIR/target/release/milwhy-launcher"
DIST_DIR="$ROOT_DIR/dist"
APP_DIR="$DIST_DIR/Milwhy Launcher.app"

rm -rf "$APP_DIR" "$DIST_DIR/dmg-stage"
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources" "$DIST_DIR/dmg-stage"

cp "$BIN_PATH" "$APP_DIR/Contents/MacOS/milwhy-launcher"
chmod 755 "$APP_DIR/Contents/MacOS/milwhy-launcher"
cp "$ROOT_DIR/assets/ico.png" "$APP_DIR/Contents/Resources/icon.png"

cat > "$APP_DIR/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key>
  <string>Milwhy Launcher</string>
  <key>CFBundleDisplayName</key>
  <string>Milwhy Launcher</string>
  <key>CFBundleIdentifier</key>
  <string>dev.milwhy.launcher</string>
  <key>CFBundleVersion</key>
  <string>${VERSION}</string>
  <key>CFBundleShortVersionString</key>
  <string>${VERSION}</string>
  <key>CFBundleExecutable</key>
  <string>milwhy-launcher</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>NSHighResolutionCapable</key>
  <true/>
</dict>
</plist>
EOF

cp -R "$APP_DIR" "$DIST_DIR/dmg-stage/"
ln -s /Applications "$DIST_DIR/dmg-stage/Applications"
hdiutil create -volname "Milwhy Launcher" -srcfolder "$DIST_DIR/dmg-stage" -ov -format UDZO "$DIST_DIR/MilwhyLauncher-${VERSION}-macOS.dmg"
rm -rf "$DIST_DIR/dmg-stage" "$APP_DIR"
ls -lh "$DIST_DIR"
