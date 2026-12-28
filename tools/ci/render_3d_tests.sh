#!/usr/bin/env bash
# TEMPORARY (issue 3588): proves the fixes on software chips. Replaced by the real script before review.
set -uo pipefail
cd "$(dirname "$0")/../.."
part="${1:-all}"
t=(cargo test --profile ci-test -p legatum-render --features landscape --lib --test board --no-fail-fast)
[ "$part" != build ] || exec "${t[@]}" --no-run
one() { # environment, test
  echo "=== DIAG run [$1] $2 $(date +%T)"
  env $1 timeout 600 "${t[@]}" -- --nocapture "$2" 2>&1 | grep -E 'DIAG|panicked|differ|skipped|error|hides|test result: (F|ok. [1-9])' | grep -v 'MASK\|CROP\|poses off'
}
D="LEGATUM_DIAG_DUMP=1"
if [ "$part" = hidden-land ]; then
  export VK_DRIVER_FILES=/opt/google/chrome/vk_swiftshader_icd.json VK_ICD_FILENAMES=/opt/google/chrome/vk_swiftshader_icd.json
  echo "DIAG chip SwiftShader"
  one "A=1" a_wood_shows
  one "A=1" a_gun_keeps
  F="LEGATUM_DIAG_STEPS=2 LEGATUM_DIAG_FEW=1"
  one "$F LEGATUM_DIAG=" a_game_that_grew
  one "$F LEGATUM_DIAG=INTERPOLATED LEGATUM_DIAG_REACH=0" a_game_that_grew
  one "$F LEGATUM_DIAG=INTERPOLATED,SHORT" a_game_that_grew
else
  echo "DIAG chip Mesa"
  one "A=1" a_wood_shows
  one "A=1" a_gun_keeps
  one "LEGATUM_DIAG=LOSTWHEEL" a_gun_keeps
  one "LEGATUM_DIAG=LOSTPART" a_gun_keeps
  one "A=1" farms_join
  one "$D LEGATUM_DIAG= LEGATUM_DIAG_STEPS=3" a_game_that_grew
  one "$D LEGATUM_DIAG= LEGATUM_DIAG_STEPS=3 LEGATUM_DIAG_REACH=0" a_game_that_grew
  one "$D LEGATUM_DIAG=" unseen_land_changes
  one "A=1" a_game_that_grew
fi
exit 0
