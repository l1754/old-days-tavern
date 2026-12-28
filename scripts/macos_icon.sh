#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
icons="$root/apps/desktop/src-tauri/icons"
temp="$(mktemp -d)"
trap 'rm -rf "$temp"' EXIT
mkdir "$temp/AppIcon.iconset"
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" "$icons/icon.png" --out "$temp/AppIcon.iconset/icon_${size}x${size}.png" >/dev/null
  double=$((size * 2))
  sips -z "$double" "$double" "$icons/icon.png" --out "$temp/AppIcon.iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$temp/AppIcon.iconset" -o "$icons/icon.icns"
