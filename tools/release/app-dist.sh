#!/usr/bin/env bash
# Builds app/dist for the installed apps (the iPhone app in mobile/ and the desktop app in desktop/), the one way both
# get it, so the two never drift: the website build (scripts/build-web.sh), less the files only a web host needs,
# plus every cinematic packed in (tools/release/bundle-films.mjs), so a whole game plays with no connection.
# Usage: tools/release/app-dist.sh [--skip-wasm]      (arguments go to scripts/build-web.sh)
#        tools/release/app-dist.sh --art-only         (no web build: only the art this script adds to app/public's, for
#                                                      the native screens' screenshots, mobile/ios/screens/art.sh)
set -euo pipefail
cd "$(dirname "$0")/../.."
if [ "${1:-}" != --art-only ]; then
scripts/build-web.sh "$@"
# The README's teaser video, and the host files a static web host reads (headers, the not-found page).
rm -rf app/dist/media app/dist/_headers app/dist/404.html
# Every engine the apps use reads .woff2, so the web build's .woff fallbacks would only ship each face a second time.
node -e '
  const fs = require("node:fs"), dir = "app/dist/assets/";
  let cut = 0;
  for (const f of fs.readdirSync(dir).filter((f) => f.endsWith(".css"))) {
    const css = fs.readFileSync(dir + f, "utf8");
    const out = css.replace(/,\s*url\([^)]*\.woff["\x27]?\)\s*format\(["\x27]?woff["\x27]?\)/g, () => (cut++, ""));
    if (out !== css) fs.writeFileSync(dir + f, out);
  }
  if (!cut) throw new Error("app-dist: found no .woff fallback in the built styles");
  for (const f of fs.readdirSync(dir)) if (f.endsWith(".woff")) fs.unlinkSync(dir + f);
'
node tools/release/check-dist-refs.mjs app/dist
# The game-upload server the web build was made with (scripts/build-web.sh checked it), for the iPhone app's own game
# screens, which send games the way the web build does (mobile/ios/.../NativeUploads.swift). Empty: no uploads.
# The accounts server likewise, for its sign-in and synced games (NativeAccount.swift). Empty: no accounts.
# Its own online games (mobile/ios/.../OnlineGame.swift) need the relay and the build label as the web build has them
# (worked out as scripts/build-web.sh does), so the lobby lists the app's games and the website's together.
games_url="${LEGATUM_GAMES_URL:-}"
accounts_url="${LEGATUM_ACCOUNTS_URL:-}"
relay_url="${LEGATUM_RELAY_URL:-https://relay.playlegatum.com}"
[ "$relay_url" = none ] && relay_url=""
version="$(node -p "require('./app/package.json').version")"
commit="$(git rev-parse --short=7 HEAD 2>/dev/null || true)"
build_label="${LEGATUM_BUILD_LABEL:-Version $version${commit:+ · web $commit}}"
GAMES_URL="${games_url%/}" ACCOUNTS_URL="${accounts_url%/}" RELAY_URL="${relay_url%/}" BUILD_LABEL="$build_label" node -e '
  const e = process.env;
  process.stdout.write(JSON.stringify({
    gamesUrl: e.GAMES_URL, accountsUrl: e.ACCOUNTS_URL, relayUrl: e.RELAY_URL, buildLabel: e.BUILD_LABEL,
  }) + "\n");
' > app/dist/app-config.json
node tools/release/bundle-films.mjs app/dist
# The iPhone app finds Random's painting in the web build by the start of its name (NativePortraits.swift).
random="$(find app/dist/assets -name 'random-choice-360-*.jpg' | wc -l)"
if [ "$random" -ne 1 ]; then
  echo "app/dist/assets must hold exactly one random-choice-360-*.jpg; it holds $random" >&2
  exit 1
fi
fi
# The native map (crates/render, the iPhone app) paints towns from the same city art the web map imports
# (app/src/map/cityArt.ts); Vite renames those files, so the apps also carry them under their own names.
mkdir -p app/dist/terrain/construction
(cd app/src/assets && find cities -name '*.png') | while read -r f; do
  mkdir -p "app/dist/terrain/$(dirname "$f")" && cp "app/src/assets/$f" "app/dist/terrain/$f"
done
cp app/src/assets/construction/*-walls-stage1*.png app/dist/terrain/construction/
# ...and the art of the layers it paints over the land (crates/render/src/terrain/overlay): improvements, ruins and
# camps, built wonders and their sites, resource medallions and the far-zoom seals' icons. Its fonts need no copy:
# they live in app/public/terrain/fonts (the .woff of each face the web loads as .woff2).
for d in improvements map-features landmarks; do
  mkdir -p "app/dist/terrain/$d" && cp app/src/assets/$d/*.png "app/dist/terrain/$d/"
done
mkdir -p app/dist/terrain/resources
cp app/src/assets/resources/*-32.png app/src/assets/resources/*-64.png app/src/assets/resources/*-256.png \
  app/dist/terrain/resources/
mkdir -p app/dist/terrain/unlocks app/dist/terrain/icons
cp app/src/assets/unlocks/building-*.png app/dist/terrain/unlocks/
cp app/src/assets/construction/building-*.png app/dist/terrain/construction/
cp app/src/assets/icons/building-*.svg app/dist/terrain/icons/
# ...and what it paints the units and city banners with (crates/render/src/pieces): the 256 px miniatures and the
# roundels, every icon and the faction glyphs.
mkdir -p app/dist/terrain/units app/dist/terrain/heraldry
cp app/src/assets/units/*-256.png app/src/assets/units/*-roundel.svg app/dist/terrain/units/
cp app/src/assets/icons/*.svg app/src/assets/rewards/emblem-*.svg app/dist/terrain/icons/
cp app/src/assets/heraldry/glyph-*.svg app/dist/terrain/heraldry/
# ...and the aircraft that fly over the fights (crates/render/src/effects).
mkdir -p app/dist/terrain/units/air
cp app/src/assets/units/air/*-plan.png app/dist/terrain/units/air/
# ...and the paintings its pickers and city page show beside a build or a technology (crates/native/src/art.rs), at the
# sizes they draw (256 px for a slot over 42 points); the buildings, units and resources are above.
cp app/src/assets/unlocks/improvement-*-128.png app/src/assets/unlocks/project-*-128.png \
  app/src/assets/unlocks/effect-*-128.png app/dist/terrain/unlocks/
cp app/src/assets/unlocks/improvement-*-256.png app/src/assets/unlocks/project-*-256.png \
  app/src/assets/unlocks/effect-*-256.png app/dist/terrain/unlocks/
# Less those that nothing in the app draws, at either size (the_app_carries_no_painting_nothing_draws in art.rs keeps this list).
rm app/dist/terrain/unlocks/effect-codeoflaws-buy-128.png
rm app/dist/terrain/unlocks/effect-codeoflaws-buy-256.png
rm app/dist/terrain/unlocks/effect-machinery-256.png
rm app/dist/terrain/unlocks/effect-mathematics-256.png
rm app/dist/terrain/unlocks/effect-printingpress-128.png
rm app/dist/terrain/unlocks/effect-printingpress-256.png
rm app/dist/terrain/unlocks/effect-quantumcomputing-256.png
rm app/dist/terrain/unlocks/effect-recursiveai-256.png
rm app/dist/terrain/unlocks/improvement-aquaculture-256.png
rm app/dist/terrain/unlocks/improvement-deep-quarry-256.png
rm app/dist/terrain/unlocks/improvement-farm-256.png
rm app/dist/terrain/unlocks/improvement-fishing-boats-256.png
rm app/dist/terrain/unlocks/improvement-lumber-mill-256.png
rm app/dist/terrain/unlocks/improvement-mine-256.png
rm app/dist/terrain/unlocks/improvement-oil-well-256.png
rm app/dist/terrain/unlocks/improvement-quarry-256.png
rm app/dist/terrain/unlocks/improvement-quartz-mine-256.png
rm app/dist/terrain/unlocks/improvement-ranch-128.png
rm app/dist/terrain/unlocks/improvement-ranch-256.png
rm app/dist/terrain/unlocks/improvement-saltpetre-works-256.png
rm app/dist/terrain/unlocks/project-food-256.png
rm app/dist/terrain/unlocks/project-gold-256.png
rm app/dist/terrain/unlocks/project-grow-256.png
rm app/dist/terrain/unlocks/project-science-256.png
# ...and the peoples' paintings the native pages show beside a name (NativePortraits.swift).
tools/release/native-portraits.sh app/dist
# ...and the era paintings the native game moments stand on (crates/native/src/moments.rs; the web's
# app/src/celebrate/eraArt.ts imports the same files under hashed names).
mkdir -p app/dist/terrain/eras
cp app/src/assets/eras/*-1920.jpg app/dist/terrain/eras/
# ...and the small paintings of its strips, a city founded or a camp cleared (crates/native/src/moments/strips.rs).
mkdir -p app/dist/terrain/celebrations
cp app/src/assets/art/celebrations/moment-*-104.png app/dist/terrain/celebrations/
echo "App build ready: $(du -sh app/dist | cut -f1) in app/dist"
