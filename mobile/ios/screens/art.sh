#!/usr/bin/env bash
# Lays out in DIR the pictures the shipped app has in its public/ folder, with no web build: what Vite copies from
# app/public, then what app-dist.sh adds. No sound: the tour must stay silent on a developer's Mac.
# crates/render/tests/overlays.rs paints the map from this layout and compares it with the checkout's.
# Usage: mobile/ios/screens/art.sh DIR
set -euo pipefail
root=$(cd "$(dirname "$0")/../../.." && pwd)
mkdir -p "$1"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
# app-dist.sh fills the app/dist beside it. A new one here, as the checkout's may still hold art that is gone.
mkdir -p "$work/app" "$work/tools"
cp -R "$root/tools/release" "$work/tools/release"
ln -s "$root/app/src" "$work/app/src"
"$work/tools/release/app-dist.sh" --art-only > /dev/null
for entry in "$root"/app/public/*; do
  [ "${entry##*/}" = audio ] || cp -R "$entry" "$1/"
done
cp -R "$work/app/dist/." "$1/"
# The one picture the native screens read from Vite's own output (NativePortraits.swift): Random's painting.
mkdir -p "$1/assets"
cp "$root/app/src/assets/art/random-choice-360.jpg" "$1/assets/random-choice-360-tour.jpg"
