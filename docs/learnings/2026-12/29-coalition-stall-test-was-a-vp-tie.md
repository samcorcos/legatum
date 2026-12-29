# The coalition stall test failed on a tie, not a stall (2026-12-29, #4088)

`held_out_coalition_stall_seed_finishes` failed on rules 197 with "stalled at turn 501". The game had reached the 500-turn limit with two teams on 1 VP, which is a draw.

**Check.** The test's setup (eight solo teams, rotation 4, Normal, no turn limit set) was played on seeds 910020 to 910059, on master at rules 196 and on the #4126 branch.

| | Games that hit the 500-turn limit | Ended in a VP tie |
| --- | --- | --- |
| Rules 196 | 40 of 40 | 16 |
| Rules 197 | 40 of 40 | 19 |

Sixteen against nineteen is well within chance, and top scores were 1 to 5 VP. So the winner check passed or failed by luck of the seed, and seed 910036 had been won by one point. The test now plays 910044, where the leader is 3 or more VP clear on both versions.

**What to know next time.** If this test fails again, look at the VP table before looking for a stall. Nobody comes near the VP target in this setup, so it no longer recreates the original pile-on at 8 of 10 VP. The rule that a tie at the top has no coalition target is held by `the_leader_three_vp_ahead_is_the_target_and_a_tie_has_none` in `diplomacy/pact.rs`.
