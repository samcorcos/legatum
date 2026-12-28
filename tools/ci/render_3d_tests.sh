#!/usr/bin/env bash
# TEMPORARY (issue 3588): finds out why four tests differ on software chips. Replaced by the real script before review.
set -uo pipefail
cd "$(dirname "$0")/../.."
part="${1:-all}"
t=(cargo test --profile ci-test -p legatum-render --features landscape --lib --test board --no-fail-fast)
[ "$part" != build ] || exec "${t[@]}" --no-run
if [ "$part" = hidden-land ]; then
  icd="$(ls /opt/google/chrome/vk_swiftshader_icd.json 2>/dev/null || find / -name 'vk_swiftshader_icd.json' 2>/dev/null | head -1)"
  echo "DIAG chip SwiftShader: $icd"
  export VK_DRIVER_FILES="$icd" VK_ICD_FILENAMES="$icd"
else
  echo "DIAG chip Mesa"
fi
one() { # switches, steps, test
  echo "=== DIAG run switches=[$1] $3 $(date +%T)"
  LEGATUM_DIAG="$1" LEGATUM_DIAG_STEPS="$2" timeout 400 "${t[@]}" -- --nocapture "$3" 2>&1 | grep -E 'DIAG|panicked|differ|skipped|error|test result: (F|ok. [1-9])'
}
one "" 2 a_gun_keeps
one "" 2 a_wood_shows
for s in "" EXACT SNAP SHORT EXACT,SNAP,SHORT; do one "$s" 2 farms_join; done
for s in "" EXACT SNAP SHORT EXACT,SNAP,SHORT; do one "$s" 2 a_game_that_grew; done
exit 0
