#!/bin/bash
# Makes src-tauri/icons from the two icon sources: app-icon.png (macOS: Apple's grid, its icon.icns) and app-icon-full.png
# (Windows and Linux: the mark filling the canvas, their .ico and PNGs). Render each .svg to its .png at 1024 first.
set -euo pipefail
cd "$(dirname "$0")/.."
mac=$(mktemp -d) full=$(mktemp -d)
npx tauri icon app-icon.png -o "$mac" >/dev/null 2>&1
npx tauri icon app-icon-full.png -o "$full" >/dev/null 2>&1
cp "$mac/icon.icns" src-tauri/icons/icon.icns
for f in src-tauri/icons/*.png src-tauri/icons/icon.ico; do cp "$full/$(basename "$f")" "$f"; done
rm -r "$mac" "$full"
echo "icons: icon.icns from app-icon.png, the rest from app-icon-full.png"
