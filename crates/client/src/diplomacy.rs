//! Names for empires and treaties in reports.
use legatum_core::TeamId;
use legatum_core::diplomacy::TreatyKind;
pub use legatum_core::diplomacy::{plural_name, plural_people};
use legatum_core::view::{PlayerPublic, PlayerView};

/// Whether `team` is a rival this seat has not met (TS `unmetTeam`): not met, and no War, Alliance or Peace truce
/// with it. Such an empire shows only its VP: no name, crest, treaty or numbers. (The TS reads a view with no
/// contact record at all as every empire met; a view from the core always carries the record.)
pub fn unmet_team(view: &PlayerView, team: TeamId) -> bool {
    view.unmet_team(team)
}

/// The empire's name everywhere (TS `empireNameOf`): its peoples joined with " & ", a player's own name added
/// when another team plays the same people.
pub fn empire_name(view: &PlayerView, team: TeamId) -> String {
    let members: Vec<&PlayerPublic> = view.players.iter().filter(|p| p.team == team).collect();
    if members.is_empty() {
        return format!("Team {}", team.0);
    }
    members
        .iter()
        .map(|p| player_name(view, p))
        .collect::<Vec<_>>()
        .join(" & ")
}

/// The present-tense verb after an empire's or team's name (TS `verbFor`): "Rome offers", "Mongols offer".
pub fn verb_for(name: &str, verb: &str) -> String {
    if plural_name(name) {
        verb.into()
    } else {
        format!("{verb}s")
    }
}

/// One empire's name (TS `empireOfPlayer`): its people, with the player's own name when another team plays the
/// same people.
pub fn player_name(view: &PlayerView, p: &PlayerPublic) -> String {
    if p.unmet {
        return crate::report::UNKNOWN_EMPIRE.into();
    }
    let people = legatum_core::data::faction_name(p.faction);
    match twin_seat(view, p) {
        Some(seat) => format!("{people} · {seat}"),
        None => people.to_string(),
    }
}

/// The seat name that tells an empire from another team's of the same people ("AI 2"), or none when no other team
/// this seat has met plays it (TS `twinSeat` over `knownPlayers`): the suffix would say that a second one plays.
/// Someone who only watches and a finished game know everyone.
pub fn twin_seat<'a>(view: &PlayerView, p: &'a PlayerPublic) -> Option<&'a str> {
    let all = view.finished || !view.players.iter().any(|q| q.team == view.team);
    let known = |q: &PlayerPublic| all || !unmet_team(view, q.team);
    let twin = known(p)
        && (view.players.iter())
            .any(|o| o.id != p.id && o.team != p.team && o.faction == p.faction && known(o));
    (twin && p.name != legatum_core::data::faction_name(p.faction)).then_some(p.name.as_str())
}

/// "Peace", "Open Borders", "an Alliance" as a treaty reads in a sentence's object (TS `treatyLabel`).
pub fn treaty_name(kind: TreatyKind) -> &'static str {
    match kind {
        TreatyKind::Peace => "Peace",
        TreatyKind::Alliance => "Alliance",
        TreatyKind::OpenBorders => "Open Borders",
        TreatyKind::Trade => "Trade",
    }
}

/// Whether the map hides this player's people and colour (TS `unmetSeats`): not met yet, while the game goes on.
pub fn people_hidden(view: &PlayerView, p: &PlayerPublic) -> bool {
    !view.finished && unmet_team(view, p.team)
}
