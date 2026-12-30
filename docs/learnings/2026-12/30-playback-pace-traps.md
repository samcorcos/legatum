## 2026-12-30: Playback pace: what breaks when a step gets longer (#4152)

- **An attacker's way in must stay under half a step.** The giving-way solver joins events that overlap. A fixed 250 ms lunge met the end of
  the walk before it, the two became one long meeting, and a neighbour jumped 5.7 units in a frame. The way in is now 0.42 of a step.
- **A hop along a hex edge flickers.** A unit that jumps a corner travels on the line between two hexes, so rounding put it in one, then the
  other, and a neighbour twitched into it. `unitPoses.ts` counts it as inside a hex only within 0.85 of the hex's radius.
- **Tests that hold clock times hide the rule.** Checks written as "at 1,420 ms" passed or failed with the pace. They now give shares of a step
  and run at the 2D pace, the 3D pace and the fastest 3D pace a long move reaches.
- **The Rust copy of the timeline (`crates/client/src/combat_fx`) mirrors 2D only.** The defaults must stay at `FLAT_PACE`, or the parity test
  in `app/src/combatFx.wasm.test.ts` fails.
