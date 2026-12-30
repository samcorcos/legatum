# A revealed attacker stands on the 3D map as its solid piece (2026-12-29, #4165)

An attack shows you the unit for a turn, but not its tile, so the view can list a unit on remembered land. The 3D map had its own
stricter rule, that a unit stands only on a tile in sight, in two places: `unitPoses.ts` and `Board::pose_units`. It dropped
the unit, and the painted stand-in from #3643 showed in its place: a flat Keshig over remembered Khanbaliq.

The view decides who is seen. The 3D map now stands any unit the view lists on explored land, and still draws nobody on unexplored
land. `surfaceAudit.ts` checks the same rule. Fallen units and the selected aircraft still need a tile in sight.
