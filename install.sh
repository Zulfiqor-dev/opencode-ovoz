#!/usr/bin/env bash
# Installs the ovoz program for this user: from a ready binary next to this script, or by building it with Rust.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
if [ -n "${PREFIX:-}" ] && [ -d "$PREFIX/bin" ] && [[ "$PREFIX" == *com.termux* ]]; then
  bin="$PREFIX/bin"
else
  bin="${OVOZ_BIN:-$HOME/.local/bin}"
fi
new="$here/bin/ovoz"
if [ ! -f "$new" ]; then
  if ! command -v cargo >/dev/null; then
    echo "Rust kerak / Rust is needed:  Termux: pkg install rust   |   boshqalar / others: https://rustup.rs" >&2
    exit 1
  fi
  echo "Yig'ilmoqda, bir necha daqiqa oladi / Building, this takes a few minutes..."
  (cd "$here" && cargo build --release --offline --locked)
  new="${CARGO_TARGET_DIR:-$here/target}/release/ovoz"
fi
mkdir -p "$bin"
# a running copy can't be overwritten, but it can be replaced
cp "$new" "$bin/.ovoz.new"
chmod 755 "$bin/.ovoz.new"
mv -f "$bin/.ovoz.new" "$bin/ovoz"
echo "O'rnatildi / Installed: $bin/ovoz"
case ":$PATH:" in
  *":$bin:"*) echo "Endi / Now:  ovoz setup" ;;
  *) echo "PATH'ga qo'shing / Add to PATH:  export PATH=\"$bin:\$PATH\""; echo "Endi / Now:  $bin/ovoz setup" ;;
esac
echo
echo "OpenCode sozlamasiga shuni qo'shing / Add this to the OpenCode settings, ~/.config/opencode/opencode.jsonc:"
echo "  \"plugins\": [\"$here\"]"
