#!/usr/bin/env bash
# Stops a web build that holds too many files, before it is uploaded. Cloudflare Pages refuses a deployment of more than
# 20,000 files, counted over the whole site: assets/, the kept builds under v/ and everything else.
# Usage: tools/release/check-file-count.sh DIST [MOST]     MOST defaults to 19500
set -euo pipefail
dist="$1"
most="${2:-19500}"
count="$(find "$dist" -type f | wc -l | tr -d ' ')"
[ "$count" -gt "$most" ] || exit 0
cat >&2 <<EOF
check-file-count: this build holds $count files. The most allowed is $most, because Cloudflare Pages refuses more than 20,000.
This build must not be uploaded; the live site stays as it is. What to do:
  1. Run the deploy again later. Most files of earlier builds leave after 3 days, so the count falls by itself when deploys slow down.
  2. If it does not fall, find what added files: count them by folder in $dist, and add fewer per build.
  3. Keeping earlier builds for a shorter time also works, but it breaks games left open in a tab: ask the maintainer first.
     The settings are --recent-days in keep-builds.mjs and --keep-days in carry-assets.mjs.
EOF
exit 1
