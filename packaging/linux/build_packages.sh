#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
VERSION="${1:-$(sed -n 's/^version = "\([^"]*\)"/\1/p' "$ROOT_DIR/Cargo.toml" | head -n 1)}"
BIN_PATH="$ROOT_DIR/target/release/milwhy-launcher"
ICON_PATH="$ROOT_DIR/assets/ico.png"
DIST_DIR="$ROOT_DIR/dist"

if [ ! -f "$BIN_PATH" ]; then
    echo "Binary not found at $BIN_PATH" >&2
    exit 1
fi

rm -rf "$DIST_DIR/deb-build" "$DIST_DIR/tar-build"
mkdir -p "$DIST_DIR"

DEB_ROOT="$DIST_DIR/deb-build/milwhy-launcher_${VERSION}_amd64"
mkdir -p "$DEB_ROOT/DEBIAN"
mkdir -p "$DEB_ROOT/usr/bin"
mkdir -p "$DEB_ROOT/usr/share/applications"
mkdir -p "$DEB_ROOT/usr/share/icons/hicolor/256x256/apps"

cp "$BIN_PATH" "$DEB_ROOT/usr/bin/milwhy-launcher"
chmod 755 "$DEB_ROOT/usr/bin/milwhy-launcher"
cp "$ICON_PATH" "$DEB_ROOT/usr/share/icons/hicolor/256x256/apps/milwhy-launcher.png"

cat > "$DEB_ROOT/usr/share/applications/milwhy-launcher.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=Milwhy Launcher
Comment=Lightweight native Rust Minecraft launcher
Exec=/usr/bin/milwhy-launcher
Icon=milwhy-launcher
Terminal=false
Categories=Game;
EOF

INSTALLED_SIZE=$(du -sk "$DEB_ROOT/usr" | awk '{print $1}')

cat > "$DEB_ROOT/DEBIAN/control" <<EOF
Package: milwhy-launcher
Version: ${VERSION}
Section: games
Priority: optional
Architecture: amd64
Installed-Size: ${INSTALLED_SIZE}
Depends: libc6, libgl1, libx11-6, libxcb1, libxcursor1, libxrandr2, libxi6, libxkbcommon0, libfontconfig1, libdbus-1-3, libgtk-3-0 | libgtk-3-0t64
Maintainer: Milwhy <m1lwh@users.noreply.github.com>
Description: Lightweight native Rust Minecraft launcher
 Fast, low-RAM Minecraft launcher with builds, Modrinth integration,
 Ely.by / Microsoft / Milwhy accounts, friends and Discord RPC.
EOF

dpkg-deb --build --root-owner-group -Zxz "$DEB_ROOT" "$DIST_DIR/milwhy-launcher_${VERSION}_amd64.deb"

TAR_ROOT="$DIST_DIR/tar-build/milwhy-launcher-${VERSION}"
mkdir -p "$TAR_ROOT"
cp "$BIN_PATH" "$TAR_ROOT/milwhy-launcher"
chmod 755 "$TAR_ROOT/milwhy-launcher"
cp "$ICON_PATH" "$TAR_ROOT/milwhy-launcher.png"

cat > "$TAR_ROOT/milwhy-launcher.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=Milwhy Launcher
Comment=Lightweight native Rust Minecraft launcher
Exec=PLACEHOLDER_BIN
Icon=milwhy-launcher
Terminal=false
Categories=Game;
EOF

cat > "$TAR_ROOT/install.sh" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PREFIX="${1:-$HOME/.local}"
mkdir -p "$PREFIX/bin" "$HOME/.local/share/applications" "$HOME/.local/share/icons/hicolor/256x256/apps"
install -m 755 "$SCRIPT_DIR/milwhy-launcher" "$PREFIX/bin/milwhy-launcher"
install -m 644 "$SCRIPT_DIR/milwhy-launcher.png" "$HOME/.local/share/icons/hicolor/256x256/apps/milwhy-launcher.png"
sed "s|PLACEHOLDER_BIN|$PREFIX/bin/milwhy-launcher|g" "$SCRIPT_DIR/milwhy-launcher.desktop" > "$HOME/.local/share/applications/milwhy-launcher.desktop"
echo "Installed Milwhy Launcher to $PREFIX/bin/milwhy-launcher"
EOF
chmod 755 "$TAR_ROOT/install.sh"

tar -C "$DIST_DIR/tar-build" -czf "$DIST_DIR/milwhy-launcher-${VERSION}-linux-x86_64.tar.gz" "milwhy-launcher-${VERSION}"

rm -rf "$DIST_DIR/deb-build" "$DIST_DIR/tar-build"
ls -lh "$DIST_DIR"
