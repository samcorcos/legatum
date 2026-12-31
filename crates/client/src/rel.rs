use legatum_core::diplomacy::RelationState;
use legatum_core::view::PlayerView;
use legatum_core::{PlayerId, TeamId};

/// `owner`'s team, or None for barbarians and owners the view does not list (TS: `players.find`).
pub fn team_of(view: &PlayerView, owner: PlayerId) -> Option<TeamId> {
    if owner.is_barbarian() {
        return None;
    }
    view.players.iter().find(|p| p.id == owner).map(|p| p.team)
}

/// The viewer's relation with `team` (TS `relationWith(...)?.state`): None for its own team and
/// teams with no relation.
pub fn relation_with(view: &PlayerView, team: TeamId) -> Option<RelationState> {
    view.diplomacy
        .relations
        .iter()
        .find(|r| r.between(view.team, team) && team != view.team)
        .map(|r| r.state)
}

/// The viewer's team is in an Alliance with `owner`'s team.
pub fn allied_owner(view: &PlayerView, owner: PlayerId) -> bool {
    team_of(view, owner).is_some_and(|t| relation_with(view, t) == Some(RelationState::Alliance))
}

/// TS `atWar`: barbarians are always hostile; the viewer's own team and unknown owners never are.
pub fn at_war(view: &PlayerView, owner: PlayerId) -> bool {
    if owner.is_barbarian() {
        return true;
    }
    match team_of(view, owner) {
        None => false,
        Some(t) if t == view.team => false,
        Some(t) => view.teams_at_war(view.team, t),
    }
}
