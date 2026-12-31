#!/usr/bin/env bash
#   tools/ci/render_3d_tests.sh [all | build | hidden-land | growing | scenery | rest | nightly]
#
# The 3D map's own Rust tests: crates/render with its `landscape` feature, which no group in rust_test_groups.py turns
# on. Run by local-ci.sh (all) and by ci.yml's `render-3d`, which splits them over four runners that take about as long
# as each other: three parts named below, by test or by module, and `rest`, where every new test runs unless it matches
# one of those names. `build` also checks that every test runs in exactly one part.
#
# The drawing tests need a graphics chip; on Linux a software one does (apt-get install mesa-vulkan-drivers). Without
# one they print "skipped: ..." and pass, so any such line fails this script: green means every test really ran.
set -euo pipefail
cd "$(dirname "$0")/../.."

# Nightly only (46–305 seconds each on hosted x86 Mesa). Use full names for --exact.
nightly=(
  board::tests::a_change_plants_what_a_board_opened_afresh_has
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
hidden_land=(
  a_game_that_grew_looks_like_the_same_game_opened_afresh
  a_gust_leaves_a_farms_river_and_beach_alone
  a_work_is_worked_only_in_sight
  water_moves_at_the_wonders_somebody_built
)

# A whole module (name::) takes its new tests along by itself.
growing=(
  close_units::
  settling::
  a_unit_stands_in_a_ring_of_its_owners_colour
)
scenery=(
  skyline::
  a_raided_work_burns_where_it_stands_and_the_land_shows_through
  a_wood_shows_the_marks_on_its_ground
  an_aircraft_and_the_fallen_fade_over_the_land
  caravans_go_only_where_the_seat_sees_the_road
  farms_join_over_a_shared_edge
  new_land_repaints_as_far_as_the_woods_beside_it_colour
  no_hedge_stands_on_the_sand_of_a_beach
  the_shadow_of_the_fallen_neither_jumps_nor_shows_through_him
  two_of_a_kind_never_march_in_step
  unseen_dry_land_changes_no_pixel
)

cargo_test=(cargo test --profile ci-test -p legatum-render --features landscape --lib --test board --no-fail-fast)

# Sets `filter`, the arguments that make the test binaries run one part.
choose() {
  local name
  filter=()
  case "$1" in
    hidden-land) filter=("${hidden_land[@]}") ;;
    growing) filter=("${growing[@]}") ;;
    scenery) filter=("${scenery[@]}") ;;
    nightly) filter=(--exact "${nightly[@]}") ;;
    rest|all)
      # `all` has no check that it misses nothing, so it skips only these exact names.
      if [ "$1" = all ]; then filter=(--exact); fi
      for name in "${nightly[@]}"; do filter+=(--skip "$name"); done
      if [ "$1" = rest ]; then
        for name in "${hidden_land[@]}" "${growing[@]}" "${scenery[@]}"; do filter+=(--skip "$name"); done
      fi
      ;;
    *) echo "unknown part: $1" >&2; exit 2 ;;
  esac
}

part="${1:-all}"
if [ "$part" = build ]; then
  "${cargo_test[@]}" --no-run
  every="$("${cargo_test[@]}" -- --list --format terse | sort)"
  split="$(for p in hidden-land growing scenery rest nightly; do
    choose "$p"
    "${cargo_test[@]}" -- --list --format terse "${filter[@]}" || exit
  done | sort)"
  if [ -z "$every" ] || ! diff <(echo "$every") <(echo "$split"); then
    echo "FAILED: a test runs in no part (<) or in more than one (>)" >&2
    exit 1
  fi
  echo "$(wc -l <<<"$every") tests, each in exactly one part"
  exit
fi
choose "$part"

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
if [ "$part" = nightly ]; then
  # Cargo prints a separate summary for the library and the board integration tests.
  passed=$(awk '/^test result: ok\./ { n += $4 } END { print n+0 }' "$log")
  if [ "$passed" -ne "${#nightly[@]}" ]; then
    echo "FAILED: ran $passed of ${#nightly[@]} nightly tests" >&2
    exit 1
  fi
fi
