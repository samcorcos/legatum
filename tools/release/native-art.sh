#!/usr/bin/env bash
# Copies the art the iPhone app's own screens and its natively drawn map read into a web build, under its own names.
# Usage: tools/release/native-art.sh <dist>      (tools/release/app-dist.sh runs it on app/dist, and
# mobile/ios/screens/run.sh on the screenshots' app)
set -euo pipefail
dist="$(cd "$1" && pwd)"
cd "$(dirname "$0")/../.."
# The native map (crates/render, the iPhone app) paints towns from the same city art the web map imports
# (app/src/map/cityArt.ts); Vite renames those files, so the apps also carry them under their own names.
mkdir -p "$dist/terrain/construction"
(cd app/src/assets && find cities -name '*.png') | while read -r f; do
  mkdir -p "$dist/terrain/$(dirname "$f")" && cp "app/src/assets/$f" "$dist/terrain/$f"
done
cp app/src/assets/construction/*-walls-stage1*.png "$dist/terrain/construction/"
# ...and the art of the layers it paints over the land (crates/render/src/terrain/overlay): improvements, ruins and
# camps, built wonders and their sites, resource medallions and the far-zoom seals' icons. Its fonts need no copy:
# they live in app/public/terrain/fonts (the .woff of each face the web loads as .woff2).
for d in improvements map-features landmarks; do
  mkdir -p "$dist/terrain/$d" && cp app/src/assets/$d/*.png "$dist/terrain/$d/"
done
mkdir -p "$dist/terrain/resources"
cp app/src/assets/resources/*-32.png app/src/assets/resources/*-64.png app/src/assets/resources/*-256.png \
  "$dist/terrain/resources/"
mkdir -p "$dist/terrain/unlocks" "$dist/terrain/icons"
cp app/src/assets/unlocks/building-*.png "$dist/terrain/unlocks/"
cp app/src/assets/construction/building-*.png "$dist/terrain/construction/"
cp app/src/assets/icons/building-*.svg "$dist/terrain/icons/"
# ...and what it paints the units and city banners with (crates/render/src/pieces): the 256 px miniatures and the
# roundels, every icon and the faction glyphs.
mkdir -p "$dist/terrain/units" "$dist/terrain/heraldry"
cp app/src/assets/units/*-256.png app/src/assets/units/*-roundel.svg "$dist/terrain/units/"
cp app/src/assets/icons/*.svg "$dist/terrain/icons/"
cp app/src/assets/heraldry/glyph-*.svg "$dist/terrain/heraldry/"
