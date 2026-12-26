#!/usr/bin/env bash
# Makes the files for Releases: scripts/package.sh <folder with ovoz-*/ from the builds> <output folder>
set -euo pipefail
from="$(cd "$1" && pwd)"
mkdir -p "$2"
out="$(cd "$2" && pwd)"
cd "$(dirname "${BASH_SOURCE[0]}")/.."
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
for name in windows-x64 linux-x64 linux-arm64 termux-arm64; do
  top="$work/$name/opencode-ovoz"
  mkdir -p "$top/plugin"
  cp plugin/index.js plugin/daemon.js plugin/voice.js plugin/tui.tsx "$top/plugin/"
  cp package.json README.md README.uz.md INSTALL-AI.md NOTICE.md LICENSE "$top/"
  if [ "$name" = windows-x64 ]; then
    cp "$from/ovoz-$name/ovoz.exe" install.cmd "$top/"
    (cd "$work/$name" && python3 -m zipfile -c "$out/opencode-ovoz-$name.zip" opencode-ovoz)
  else
    mkdir "$top/bin"
    install -m 755 "$from/ovoz-$name/ovoz" "$top/bin/ovoz"
    install -m 755 install.sh "$top/install.sh"
    tar czf "$out/opencode-ovoz-$name.tar.gz" --owner=0 --group=0 -C "$work/$name" opencode-ovoz
  fi
done
cd "$out"
sha256sum opencode-ovoz-* > SHA256SUMS
cat SHA256SUMS
