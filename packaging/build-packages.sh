#!/usr/bin/env bash
# Build Download Fast's Linux packages: .deb, .rpm and AppImage, into dist/.
#
#   packaging/build-packages.sh            # everything
#   packaging/build-packages.sh deb rpm    # only some
#
# Needs: Rust (stable), Node 18+, and the GUI build libraries:
#   Debian/Ubuntu: sudo apt install build-essential pkg-config libfontconfig1-dev \
#                  libxkbcommon-dev libxcursor-dev libxrandr-dev libxi-dev libgl1-mesa-dev
#   Fedora:        sudo dnf install gcc pkgconf-pkg-config fontconfig-devel \
#                  libxkbcommon-devel libXcursor-devel libXrandr-devel libXi-devel mesa-libGL-devel
# cargo-deb and cargo-generate-rpm are installed on first use; the AppImage step
# downloads appimagetool into target/.
set -euo pipefail
cd "$(dirname "$0")/.."

want=("$@")
[ ${#want[@]} -eq 0 ] && want=(deb rpm appimage)
has() { [[ " ${want[*]} " == *" $1 "* ]]; }

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
target=${CARGO_TARGET_DIR:-target}
mkdir -p dist

echo "==> Download Fast $version"
echo "==> Extension"
node extension/build.js

echo "==> Release build"
cargo build --release --locked -p downloadfast
bin="$target/release/downloadfast"
"$bin" --version

if has deb; then
    echo "==> .deb"
    command -v cargo-deb >/dev/null || cargo install --locked cargo-deb
    cargo deb -p downloadfast --no-build --output dist/
fi

if has rpm; then
    echo "==> .rpm"
    command -v cargo-generate-rpm >/dev/null || cargo install --locked cargo-generate-rpm
    cargo generate-rpm -p crates/app --target-dir "$target" -o dist/
fi

if has appimage; then
    echo "==> AppImage"
    arch=$(uname -m)
    tool="$target/appimagetool-$arch.AppImage"
    if [ ! -x "$tool" ]; then
        curl -fL -o "$tool" "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-$arch.AppImage"
        chmod +x "$tool"
    fi
    app="$target/DownloadFast.AppDir"
    rm -rf "$app"
    install -Dm755 "$bin" "$app/usr/bin/downloadfast"
    install -Dm644 packaging/downloadfast.desktop "$app/usr/share/applications/downloadfast.desktop"
    install -Dm644 packaging/downloadfast.svg "$app/usr/share/icons/hicolor/scalable/apps/downloadfast.svg"
    install -Dm644 packaging/downloadfast.png "$app/usr/share/icons/hicolor/256x256/apps/downloadfast.png"
    install -Dm644 extension/dist/downloadfast-firefox-"$version".zip "$app/usr/share/downloadfast/extension/downloadfast-firefox-$version.zip"
    install -Dm644 extension/dist/downloadfast-chrome-"$version".zip "$app/usr/share/downloadfast/extension/downloadfast-chrome-$version.zip"
    cp packaging/downloadfast.desktop packaging/downloadfast.png "$app/"
    cp packaging/downloadfast.svg "$app/.DirIcon"
    cat > "$app/AppRun" <<'EOF'
#!/bin/sh
# No arguments (double-click): open the window. Otherwise act as the command line,
# or as the browser bridge when a browser starts us.
here="$(dirname "$(readlink -f "$0")")"
exec "$here/usr/bin/downloadfast" "$@"
EOF
    chmod +x "$app/AppRun"
    # appimagetool is itself an AppImage; extract-and-run works without FUSE (WSL, containers).
    ARCH="$arch" APPIMAGE_EXTRACT_AND_RUN=1 "$tool" --no-appstream "$app" "dist/DownloadFast-$version-$arch.AppImage"
fi

echo "==> Done"
ls -l dist/
