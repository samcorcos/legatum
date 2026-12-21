#!/usr/bin/env bash
# Builds app/dist for the installed apps (the iPhone app in mobile/ and the desktop app in desktop/), the one way both
# get it, so the two never drift: the website build (scripts/build-web.sh), less the files only a web host needs,
# plus every cinematic packed in (tools/release/bundle-films.mjs), so a whole game plays with no connection.
# Usage: tools/release/app-dist.sh [--skip-wasm]      (arguments go to scripts/build-web.sh)
set -euo pipefail
cd "$(dirname "$0")/../.."
scripts/build-web.sh "$@"
# The README's teaser video, and the host files a static web host reads (headers, the not-found page).
rm -rf app/dist/media app/dist/_headers app/dist/404.html
node tools/release/bundle-films.mjs app/dist
# The native map (crates/render, the iPhone app) paints towns from the same city art the web map imports
# (app/src/map/cityArt.ts); Vite renames those files, so the apps also carry them under their own names.
mkdir -p app/dist/terrain/construction
(cd app/src/assets && find cities -name '*.png') | while read -r f; do
  mkdir -p "app/dist/terrain/$(dirname "$f")" && cp "app/src/assets/$f" "app/dist/terrain/$f"
done
cp app/src/assets/construction/*-walls-stage1*.png app/dist/terrain/construction/
# ...and the art of the layers it paints over the land (crates/render/src/terrain/overlay): improvements, ruins and
# camps, built wonders and their sites, resource medallions, the far-zoom seals' icons, and the two faces the map's
# names are lettered in (the .woff of each face the web loads as .woff2).
for d in improvements map-features landmarks; do
  mkdir -p "app/dist/terrain/$d" && cp app/src/assets/$d/*.png "app/dist/terrain/$d/"
done
mkdir -p app/dist/terrain/resources
cp app/src/assets/resources/*-32.png app/src/assets/resources/*-64.png app/src/assets/resources/*-256.png \
  app/dist/terrain/resources/
mkdir -p app/dist/terrain/unlocks app/dist/terrain/icons app/dist/terrain/fonts
cp app/src/assets/unlocks/building-*.png app/dist/terrain/unlocks/
cp app/src/assets/construction/building-*.png app/dist/terrain/construction/
cp app/src/assets/icons/building-*.svg app/dist/terrain/icons/
cp app/node_modules/@fontsource/cormorant/files/cormorant-latin-500-italic.woff \
  app/node_modules/@fontsource/libre-franklin/files/libre-franklin-latin-600-normal.woff app/dist/terrain/fonts/
# ...and what it paints the units and city banners with (crates/render/src/pieces): the 256 px miniatures and the
# roundels, every icon, the faction glyphs, and the bold faces of the banners' names and numbers.
mkdir -p app/dist/terrain/units app/dist/terrain/heraldry
cp app/src/assets/units/*-256.png app/src/assets/units/*-roundel.svg app/dist/terrain/units/
cp app/src/assets/icons/*.svg app/dist/terrain/icons/
cp app/src/assets/heraldry/glyph-*.svg app/dist/terrain/heraldry/
cp app/node_modules/@fontsource/cormorant/files/cormorant-latin-700-normal.woff \
  app/node_modules/@fontsource/libre-franklin/files/libre-franklin-latin-700-normal.woff app/dist/terrain/fonts/
echo "App build ready: $(du -sh app/dist | cut -f1) in app/dist"
