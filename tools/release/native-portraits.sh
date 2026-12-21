#!/usr/bin/env bash
# Copies each people's 512 px painting out of a finished web build under a name the iPhone app's own screens can find
# (people/<id>.webp; Vite adds a hash to its files). They are the build's own files, so there is no second copy in the
# repository to fall out of step. Fails when a people's painting is not in the build exactly once.
# Usage: tools/release/native-portraits.sh <dist>      (tools/release/app-dist.sh runs it on app/dist)
set -euo pipefail
dist="$(cd "$1" && pwd)"
cd "$(dirname "$0")/../.."
mkdir -p "$dist/people"
for painting in app/src/assets/art/people-*-512.png; do
  name="$(basename "$painting" .png)"
  id="${name#people-}"
  id="${id%-512}"
  built=("$dist/assets/$name"-*.webp)
  if [ "${#built[@]}" -ne 1 ] || [ ! -f "${built[0]}" ]; then
    echo "native-portraits: expected one $name-*.webp in $dist/assets" >&2
    exit 1
  fi
  cp "${built[0]}" "$dist/people/$id.webp"
done
