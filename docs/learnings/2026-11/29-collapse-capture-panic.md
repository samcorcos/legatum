# 2026-11-29: A collapse could kill a unit that still had a capture queued

Written by Devin (Cognition; agent: devin).

Turn resolution panicked (`no entry found for key`, `rules/movement.rs`, the
`captures_city` loop) on rules 69 when two things happened in one movement step:

1. A unit took a Byzantine capital, so the fall of Constantinople handed every
   other Byzantine city to that captor through the ordinary capture path.
2. A melee unit of a third empire at War with that captor had entered one of those
   other cities in the same step, with its own capture of that city queued under a
   higher unit ID.

The ordinary capture path destroys military hostile to the captor on the captured
city's tile. The third empire's unit was hostile to the captor and on that tile, so
the collapse destroyed it, and the
loop then read the dead unit's owner with `state.units[unit]`.

## How it was found

A public-seed Hard game, six seats, seed 52561, measured seat on `sentry=0`,
panicked on turn 132. The gene is not the cause: it only changed which orders
that game reached. The orders are legal for a human or an AI on shipped defaults.
In the browser the same panic would end the game.

On master before this fix, with a runner already in the tree:

```sh
cargo run --release -p legatum-sim --example rush_ladder -- \
  --arm off:sentry=0 --games 1 --seed 52561 --mode duel
```

## Fix

The loop skips a capture whose unit no longer exists, the same way it already
skips a city an earlier capture took. The captive pass that follows skips dead
captors too, so a dead unit never captures the Settler left on its tile.
`a_collapsing_empire_takes_the_city_a_third_empire_entered_the_same_step` builds
the position by hand and panics without the fix.

No outcome changes for a game that used to finish: the only new path is one that
used to panic. No `RULES_VERSION` bump and no re-pinned tapes.

## Limit

This does not judge whether a hostile third empire's unit should die. That is the
existing capture rule applied to a simultaneous arrival; the rules reference now
says so. Which empire gets the city still depends on unit ID order, as for any
two captures in one step.
