#!/usr/bin/env bash
#   tools/ci/render_3d_tests.sh [all | build | hidden-land | growing | rest-1 | rest-2 | nightly]
#
# The 3D map's own Rust tests: crates/render with its `landscape` feature, which no group in rust_test_groups.py turns
# on. Run by local-ci.sh (all) and by ci.yml's `render-3d`, which gives the long-running ones two runners of their own:
# some by name (hidden-land), and the modules that draw many pictures of one thing (growing). The others are dealt in
# turn, by name, to `rest-1` and `rest-2`: a new test lands in one of those unless it is named below or stands in one
# of those modules.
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
  a_lone_hill_reads_as_a_hill_from_every_side
  a_work_is_worked_only_in_sight
  unseen_land_changes_no_pixel
  water_moves_at_the_wonders_somebody_built
)

# Whole modules, so that a new test in one of them lands here by itself.
growing=(close_units:: settling::)

cargo_test=(cargo test --profile ci-test -p legatum-render --features landscape --lib --test board --no-fail-fast)
part="${1:-all}"
filter=()
case "$part" in
  build) exec "${cargo_test[@]}" --no-run ;;
  hidden-land) filter=(--exact "${hidden_land[@]}") ;;
  growing) filter=("${growing[@]}") ;;
  nightly) filter=(--exact "${nightly[@]}") ;;
  rest-1|rest-2|all)
    filter=(--exact)  # Skip these names only, not a longer name that holds one.
    for name in "${nightly[@]}"; do filter+=(--skip "$name"); done
    if [ "$part" != all ]; then
      for name in "${hidden_land[@]}"; do filter+=(--skip "$name"); done
      names="$("${cargo_test[@]}" -- --list "${filter[@]}" | sed -n 's/: test$//p' | grep -vF "${growing[@]/#/-e}" | LC_ALL=C sort)"
      # A name that both programs have goes to one half, and counts twice there.
      mapfile -t dealt < <(uniq <<<"$names" | awk -v half="${part#rest-}" 'NR % 2 == half % 2')
      expected=$(grep -cxFf <(printf '%s\n' "${dealt[@]}") <<<"$names")
      filter=(--exact "${dealt[@]}")
    fi
    ;;
  *) echo "unknown part: $part" >&2; exit 2 ;;
esac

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
if [[ "$part" = rest-* ]]; then
  # Every test dealt to this half ran, or is one the code itself marks as ignored.
  seen=$(awk '/^test result: ok\./ { n += $4 + $8 } END { print n+0 }' "$log")
  if [ "$seen" -ne "$expected" ]; then
    echo "FAILED: saw $seen of the $expected tests dealt to $part" >&2
    exit 1
  fi
fi
if [ "$part" = nightly ]; then
  # Cargo prints a separate summary for the library and the board integration tests.
  passed=$(awk '/^test result: ok\./ { n += $4 } END { print n+0 }' "$log")
  if [ "$passed" -ne "${#nightly[@]}" ]; then
    echo "FAILED: ran $passed of ${#nightly[@]} nightly tests" >&2
    exit 1
  fi
fi
