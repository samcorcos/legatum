#!/usr/bin/env bash
# Builds app/dist for the desktop app (desktop/): the website build (scripts/build-web.sh), less the files only a web host needs,
# plus every cinematic packed in (tools/release/bundle-films.mjs), so a whole game plays with no connection.
# Usage: tools/release/app-dist.sh [--skip-wasm]      (arguments go to scripts/build-web.sh)
set -euo pipefail
cd "$(dirname "$0")/../.."
# The 3D map is for the website only, whatever the shell has set.
LEGATUM_WEB_MAP=0 scripts/build-web.sh "$@"
# The README's teaser video, and the host files a static web host reads (headers, the not-found page).
rm -rf app/dist/media app/dist/_headers app/dist/404.html
# The app's browser engine reads .woff2, so the web build's .woff fallbacks would only ship each face a second time.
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
node tools/release/bundle-films.mjs app/dist
echo "App build ready: $(du -sh app/dist | cut -f1) in app/dist"
