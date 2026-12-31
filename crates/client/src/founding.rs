use legatum_core::view::{PlayerPublic, PlayerView};
/// Another player's empire in a sentence: its name, or "an unknown empire" until you have met it (`empires.ts`
/// `empireIfMet`).
pub fn empire_if_met(view: &PlayerView, id: legatum_core::PlayerId) -> String {
    let unmet = |p: &PlayerPublic| p.id == id && crate::diplomacy::unmet_team(view, p.team);
    if view.players.iter().any(unmet) {
        crate::report::UNKNOWN_EMPIRE.into()
    } else {
        empire_of_player(view, id)
    }
}

/// `empires.ts` `empireOfPlayer`: an empire is named by its faction; the seat name is added only when a rival you
/// know on another team plays the same faction and the seat has a name of its own.
pub fn empire_of_player(view: &PlayerView, id: legatum_core::PlayerId) -> String {
    let Some(p) = view.players.iter().find(|p| p.id == id) else {
        return format!("Empire {}", id.0 as u32 + 1);
    };
    crate::diplomacy::player_name(view, p)
}
