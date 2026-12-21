#!/usr/bin/env bash
# Copies each people's 512 px painting from the repository's art to <dist>/people/<id>.png, where the iPhone app's own
# screens look for it (NativePortraits.swift). It needs no web build.
# Usage: tools/release/native-portraits.sh <dist>      (tools/release/app-dist.sh runs it on app/dist)
set -euo pipefail
mkdir -p "$1/people"
dist="$(cd "$1" && pwd)"
for painting in "$(dirname "$0")"/../../app/src/assets/art/people-*-512.png; do
  id="$(basename "$painting" -512.png)"
  cp "$painting" "$dist/people/${id#people-}.png"
done
