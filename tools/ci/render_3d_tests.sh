#!/usr/bin/env bash
#   tools/ci/render_3d_tests.sh [all | build | hidden-land | rest]
#
# The 3D map's own Rust tests: crates/render with its `landscape` feature, which no group in rust_test_groups.py turns
# on. Run by local-ci.sh (all) and by ci.yml's `render-3d`, which gives the one long test a runner of its own
# (hidden-land) beside the others (rest). A new library or board test runs here unless it is named below.
#
# The drawing tests need a graphics chip; on Linux a software one does (apt-get install mesa-vulkan-drivers). Without
# one they print "skipped: ..." and pass, so any such line fails this script: green means every test really ran.
set -euo pipefail
cd "$(dirname "$0")/../.."

# Left out by name. The limits of the first group are not to be loosened (issue 3588).
left_out=(
  # Differ by a few pixels on a software chip.
  a_game_that_grew_looks_like_the_same_game_opened_afresh
  a_gun_keeps_its_wheel_angle_through_a_shot
  farms_join_over_a_shared_edge
  a_wood_shows_the_marks_on_its_ground # on SwiftShader; Mesa's passes it
  # Pass, but take one to seven minutes each on a hosted runner.
  a_change_plants_what_a_board_opened_afresh_has
  a_thin_shadow_is_one_unbroken_line
  a_wonder_on_unknown_land_stands_in_the_fog
  a_wood_with_a_border_goes_into_the_fog_with_its_ground
  another_player_never_sees_the_ground_of_the_last
  fish_go_into_the_fog_of_war_with_their_water
  known_land_fades_into_the_same_fog_everywhere
  mineral_deposit_beside_unknown_land_fades_into_fog
  mineral_deposits_show_only_when_revealed_and_fade_in_fog
  people_stand_still_on_a_stopped_clock_and_never_jump
  remembered_land_is_not_mistaken_for_land_in_sight
  small_growth_goes_into_the_fog_with_its_ground
)
hidden_land=unseen_land_changes_no_pixel

cargo_test=(cargo test --profile ci-test -p legatum-render --features landscape --lib --test board --no-fail-fast)
part="${1:-all}"
filter=()
case "$part" in
  build) exec "${cargo_test[@]}" --no-run ;;
  hidden-land) filter=(--exact "$hidden_land") ;;
  rest) left_out+=("$hidden_land") ;;
  all) ;;
  *) echo "unknown part: $part" >&2; exit 2 ;;
esac
if [ "$part" != hidden-land ]; then
  for name in "${left_out[@]}"; do filter+=(--skip "$name"); done
fi

log="$(mktemp)"
trap 'rm -f "$log"' EXIT
"${cargo_test[@]}" -- --nocapture "${filter[@]}" 2>&1 | tee "$log"
if grep -q 'skipped: ' "$log"; then
  echo "FAILED: $(grep -c 'skipped: ' "$log") tests found no graphics chip and tested nothing" >&2
  exit 1
fi
if ! grep -qE '^test result: ok\. [1-9]' "$log"; then
  echo "FAILED: no test ran" >&2
  exit 1
fi
