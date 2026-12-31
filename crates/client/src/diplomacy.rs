//! Which peoples the post-game report may name.
pub use legatum_core::diplomacy::plural_people;
use legatum_core::view::{PlayerPublic, PlayerView};

/// Whether the map hides this player's people and colour (TS `unmetSeats`): not met yet, while the game goes on.
pub fn people_hidden(view: &PlayerView, p: &PlayerPublic) -> bool {
    !view.finished && view.unmet_team(p.team)
}
