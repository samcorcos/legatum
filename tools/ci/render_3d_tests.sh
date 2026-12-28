#!/usr/bin/env bash
# TEMPORARY (issue 3588): tells two suspects apart on software chips. Replaced by the real script before review.
set -uo pipefail
cd "$(dirname "$0")/../.."
part="${1:-all}"
t=(cargo test --profile ci-test -p legatum-render --features landscape --test board --no-fail-fast)
[ "$part" != build ] || exec "${t[@]}" --no-run
one() { # environment, test
  echo "=== DIAG run [$1] $2 $(date +%T)"
  env $1 timeout 900 "${t[@]}" -- --nocapture "$2" 2>&1 | grep -E 'DIAG|panicked|pixels|skipped|error|test result'
}
if [ "$part" = hidden-land ]; then
  export VK_DRIVER_FILES=/opt/google/chrome/vk_swiftshader_icd.json VK_ICD_FILENAMES=/opt/google/chrome/vk_swiftshader_icd.json
  echo "DIAG chip SwiftShader"
  one "LEGATUM_DIAG=SNAP LEGATUM_DIAG_STEPS=2" a_game_that_grew
else
  echo "DIAG chip Mesa"
  for s in "" SNAP SHORT SNAP,SHORT; do one "LEGATUM_DIAG=$s LEGATUM_DIAG_STEPS=4" a_game_that_grew; done
  one "LEGATUM_DIAG=SNAP" another_player_never_sees_the_ground
  one "LEGATUM_DIAG=SNAP" a_game_that_grew
fi
exit 0
