#!/usr/bin/env bash
#   tools/ci/render_3d_tests.sh [all | build | 1 to 9 | nightly]
#
# The 3D map's own Rust tests: crates/render with its `landscape` feature, which no group in rust_test_groups.py turns
# on. Run by local-ci.sh (all) and by ci.yml's `render-3d`, which shares them out over nine runners (1 to 9).
# `build` also checks that every test runs in exactly one part.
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

# The nine parts that ci.yml's `render-3d` runs. Each test goes to the part with the least work so far, longest first,
# so new tests spread over all nine. A test that is not listed here counts as `usual` seconds. The numbers are each
# test's share of a hosted runner's time in seconds, so a part takes about their sum (how to measure them from CI logs:
# docs/learnings/2027-01/01-render-3d-test-lengths-from-logs.md). A name that no longer exists does nothing.
parts=(1 2 3 4 5 6 7 8 9)
usual=2
slowest="
388 caravans_go_only_where_the_seat_sees_the_road
357 new_houses_from_close_by_are_there_when_the_dust_clears
332 a_game_that_grew_looks_like_the_same_game_opened_afresh
169 a_work_is_worked_only_in_sight
133 close_units::nothing_strange_shows_while_a_unit_grows
127 land_just_found_comes_softly_out_of_the_fog
113 the_shadow_of_the_fallen_neither_jumps_nor_shows_through_him
89 a_finer_pack_that_comes_late_is_drawn_to_the_end
87 a_lone_hill_reads_as_a_hill_from_every_side
87 unseen_land_changes_no_pixel
80 skyline::towers_never_hide_a_piece
71 no_hedge_stands_on_the_sand_of_a_beach
70 a_gust_leaves_a_farms_river_and_beach_alone
70 close_units::a_finer_copy_starts_as_the_lighter_one_however_it_moves
69 new_land_repaints_as_far_as_the_woods_beside_it_colour
65 close_units::no_frame_of_a_slow_zoom_changes_much_more_than_those_round_it
62 close_units::he_stands_on_the_land_in_his_ring_as_he_grows
60 close_units::the_quality_may_change_from_close_by
57 two_of_a_kind_never_march_in_step
53 water_moves_at_the_wonders_somebody_built
51 a_lone_remembered_hex_is_washed_and_its_neighbours_are_painted_with_it
46 a_town_never_changes_all_at_once
42 a_unit_stands_in_a_ring_of_its_owners_colour
40 settling::a_work_that_something_else_hides_has_no_dust_once_it_is_bare
37 an_aircraft_and_the_fallen_fade_over_the_land
36 unseen_dry_land_changes_no_pixel
34 the_middle_of_a_known_hex_is_clear_of_fog
31 a_wood_shows_the_marks_on_its_ground
31 farms_join_over_a_shared_edge
29 close_units::a_unit_and_a_town_grow_in_one_view
27 a_raided_work_burns_where_it_stands_and_the_land_shows_through
27 siege_gear_fades_with_whoever_goes_aboard
26 a_near_town_goes_out_of_sight_as_its_land_does
25 settling::nothing_settles_on_a_stopped_clock_or_on_remembered_land
23 settling::what_comes_with_a_pack_that_is_still_loading_has_its_dust_once_it_is_here
22 close_units::a_finer_copy_that_comes_late_grows_from_the_lighter_one
22 settling::a_pennant_comes_with_its_roof
20 close_units::a_unit_asks_for_its_finer_copy_only_from_close_by
"

cargo_test=(cargo test --profile ci-test -p legatum-render --features landscape --lib --test board --no-fail-fast)

listed() { "${cargo_test[@]}" -- --list --format terse "$@"; }

# Sets `filter`, the arguments that make the test binaries run one part.
choose() {
  local name names every
  filter=(--exact)
  case "$1" in
    nightly) filter+=("${nightly[@]}") ;;
    all) for name in "${nightly[@]}"; do filter+=(--skip "$name"); done ;;
    [1-9])
      every="$(listed)" || exit
      names="$(awk -v usual="$usual" '
        FILENAME == ARGV[1] { if (NF) seconds[$2] = $1; next }
        FILENAME == ARGV[2] { nightly[$1] = 1; next }
        sub(/: test$/, "") && !($0 in nightly) && !seen[$0]++ { print ($0 in seconds ? seconds[$0] : usual), $0 }
      ' <(echo "$slowest") <(printf '%s\n' "${nightly[@]}") <(echo "$every") | LC_ALL=C sort -k1,1nr -k2 |
        awk -v part="$1" -v parts="${#parts[@]}" '{
          least = 1
          for (i = 2; i <= parts; i++) if (work[i] < work[least]) least = i
          work[least] += $1
          if (least == part) print $2
        }')" || exit
      # Without a name the test binaries would run everything.
      if [ -z "$names" ]; then echo "FAILED: part $1 has no tests" >&2; exit 1; fi
      while IFS= read -r name; do filter+=("$name"); done <<<"$names"
      ;;
    *) echo "unknown part: $1" >&2; exit 2 ;;
  esac
}

part="${1:-all}"
if [ "$part" = build ]; then
  "${cargo_test[@]}" --no-run
  every="$(listed | sort)"
  split="$(for p in "${parts[@]}" nightly; do
    choose "$p"
    listed "${filter[@]}" || exit
  done | sort)"
  if [ -z "$every" ] || ! diff <(echo "$every") <(echo "$split"); then
    echo "FAILED: a test runs in no part (<) or in more than one (>)" >&2
    exit 1
  fi
  choose nightly
  found="$(listed "${filter[@]}" | LC_ALL=C sort)"
  expected="$(printf '%s: test\n' "${nightly[@]}" | LC_ALL=C sort -u)"
  if [ "$found" != "$expected" ]; then
    echo "FAILED: a nightly name matches no test, or two" >&2
    exit 1
  fi
  if ! grep -qxF "        part: [1, 2, 3, 4, 5, 6, 7, 8, 9]" .github/workflows/ci.yml; then
    echo "FAILED: render-3d in ci.yml does not run parts ${parts[*]}" >&2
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
