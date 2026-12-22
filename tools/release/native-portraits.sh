#!/usr/bin/env bash
# Copies each people's 512 px painting (the JPEG) from the repository's art to <dist>/people/<id>.jpg, where the iPhone
# app's own screens look for it (NativePortraits.swift). It needs no web build and no image tool.
# Usage: tools/release/native-portraits.sh <dist>      (tools/release/app-dist.sh runs it on app/dist)
set -euo pipefail
mkdir -p "$1/people"
dist="$(cd "$1" && pwd)"
for painting in "$(dirname "$0")"/../../app/src/assets/art/people-*-512.jpg; do
  id="$(basename "$painting" -512.jpg)"
  cp "$painting" "$dist/people/${id#people-}.jpg"
done
