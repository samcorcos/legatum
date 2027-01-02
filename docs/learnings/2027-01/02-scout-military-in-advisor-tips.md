# `military` includes Scouts, so threat and tile-holding checks are different questions

2027-01-02 (#5378). `UnitKind::Scout` has `military: true` in `crates/core/src/data.rs` (and `attacks_in_melee` is true), so a plain `u.military` filter treats Scouts like combat units. In `app/src/ui/advisorTips.ts`, that caused a lone enemy Scout near a city to trigger `Defend <city>`, a friendly Scout in a city to hide `Defend <city>`, and fallback or planned builds to point at `u:Scout`.

"Is this unit a combat threat or defender?" and "does this unit hold the city tile?" are different questions:

- **Threat, defender, and build checks** (`warTip`, `warDeclared`, `strikers`, `defenderTip`) leave Scouts out, because a Scout alone can't take a healthy city or serve as a real combat defender.
- **Tile-holding checks** (`garrisoned` in `supportMove` and `defenderTip`) keep Scouts in. A friendly Scout standing in a city holds the tile, so units ordered in support it and newly built or bought defenders spawn beside it. Removing Scouts from `garrisoned` silences `tip:defender` and `tip:support` when two real enemy units threaten a city whose only garrison is a Scout.
