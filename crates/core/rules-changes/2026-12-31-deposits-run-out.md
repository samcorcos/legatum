# Deposits run out, and Nuclear Fission leaves the tree

A strategic deposit holds what its size says (`resources::DepositSize`: Small 30, Medium 60, Large 120, Vast 250) and a working Mine takes what it digs out of the ground (`resources::dig`, called by `stockpile::collect`). Germany is paid double and the ground loses only what was dug. When nothing is left the resource leaves the tile, `Tile::emptied` records it, and the improvement stays only where the land could hold it anyway (#4768).

Placement: each start's Iron is Medium. The other Iron deposits take every size, one of them Vast. In the fields of Niter, Coal, Oil and Silicon the centre of the first field is Vast, the next deposits Large and the rest Medium. A quarter of each kind are Small pockets away from the fields (`placement::place_pockets`). The number of deposits is unchanged.

Save shape: `Tile` has `deposit_size` (omitted at Medium), `dug` (omitted at 0) and `emptied` (omitted when none). `Tile::low_warned` names the empire already told that a deposit runs out soon. `TileView` has `ground` and `emptied`, `DepositView` has `to_come`, `ground` and `turns_left`, and `SiteResource` has `value`. New events: `DepositLow` at 10 turns left and `DepositEmpty`. A city site scores 6 points for each known deposit and 1 more for each 10 left in it, which is 12 for a full Medium one, as before.

`TechId::NuclearFission` is removed and a Chip Fab always makes 2 Microchips. An older position loses it from its known and queued technologies.
