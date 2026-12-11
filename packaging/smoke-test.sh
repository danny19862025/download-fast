#!/usr/bin/env bash
# Install the freshly built .deb and check it end to end (Debian/Ubuntu, needs sudo).
#   packaging/smoke-test.sh
set -euo pipefail
cd "$(dirname "$0")/.."
deb=$(ls -t dist/downloadfast_*.deb | head -1)
echo "==> Installing $deb"
sudo apt-get install -y "./$deb"

export DOWNLOADFAST_HOME="$(mktemp -d)"
work="$(mktemp -d)"
trap 'downloadfast stop >/dev/null 2>&1 || true; kill "${srv:-0}" 2>/dev/null || true; rm -rf "$DOWNLOADFAST_HOME" "$work"' EXIT

echo "==> Installed files"
test -x /usr/bin/downloadfast
test -f /usr/share/applications/downloadfast.desktop
test -f /usr/lib/mozilla/native-messaging-hosts/app.downloadfast.host.json
test -f /etc/opt/chrome/native-messaging-hosts/app.downloadfast.host.json
ls /usr/share/downloadfast/extension/
downloadfast --version

echo "==> Download from a local server"
head -c 3000000 /dev/urandom > "$work/sample.bin"
(cd "$work" && exec python3 -m http.server 8765 --bind 127.0.0.1 >/dev/null 2>&1) & srv=$!
sleep 1
downloadfast config --dir "$work/out" >/dev/null
downloadfast get http://127.0.0.1:8765/sample.bin
cmp "$work/sample.bin" "$work/out/Programs/sample.bin"

echo "==> Browser bridge"
reply=$(printf '\x0e\x00\x00\x00{"cmd":"ping"}' | downloadfast chrome-extension://lmgmihaadaddpnodkkfgefobenmajdmc/ | tail -c +5)
echo "$reply"
echo "$reply" | grep -q '"ok":true'

if ls dist/DownloadFast-*.AppImage >/dev/null 2>&1; then
    echo "==> AppImage"
    app=$(ls -t dist/DownloadFast-*.AppImage | head -1)
    chmod +x "$app"
    APPIMAGE_EXTRACT_AND_RUN=1 "$app" --version
fi
echo "==> All good"
