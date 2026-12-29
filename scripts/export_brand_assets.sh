#!/usr/bin/env bash
# Regenerate Captionr brand exports and the Tauri app icon PNGs from the SVG master.
set -euo pipefail
cd "$(dirname "$0")/.."

master="branding/vector-c/captionr-mark.svg"
mono="branding/vector-c/captionr-mark-mono.svg"
exports="branding/vector-c/exports"

mkdir -p "$exports" src-tauri/icons

for size in 16 24 32 48 64 128 256 512 1024; do
  rsvg-convert -w "$size" -h "$size" "$master" -o "${exports}/captionr-mark-${size}.png"
done

for size in 32 64 128 256 512; do
  rsvg-convert -w "$size" -h "$size" "$mono" -o "${exports}/captionr-mark-mono-${size}.png"
done

# App, tray, and package icons. Keep the filenames expected by tauri.conf.json.
rsvg-convert -w 32 -h 32 "$master" -o src-tauri/icons/32x32.png
rsvg-convert -w 128 -h 128 "$master" -o src-tauri/icons/128x128.png
rsvg-convert -w 256 -h 256 "$master" -o src-tauri/icons/128x128@2x.png
rsvg-convert -w 256 -h 256 "$master" -o src-tauri/icons/256x256.png
rsvg-convert -w 512 -h 512 "$master" -o src-tauri/icons/512x512.png
rsvg-convert -w 512 -h 512 "$master" -o src-tauri/icons/icon.png

echo "Brand exports and app icons updated."
