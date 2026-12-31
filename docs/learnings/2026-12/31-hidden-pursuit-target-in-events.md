# 2026-12-31: a pursuit's own events can name a hidden target's tile

A pursuer's `goto` is its target's real tile. While a chase ended at lost sight, that was safe. Once cavalry chases out of sight (#4642), any event that copies `goto` tells the player where a hidden unit is: `MoveBlocked` "no route to the destination" did, through `toward`. A chase that ended without a report also told the player that the hidden target had died.

`Pursuit::hidden` in `crates/core/src/rules/movement.rs` marks these pursuers. A new event in the movement round that uses `goto` or the target must check it. The tests are `a_chase_with_no_way_to_a_hidden_target_does_not_name_its_tile` and `the_report_does_not_tell_that_a_hidden_target_died` in `rules/pursuit_tests.rs`.
