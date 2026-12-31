//! Who is friend, foe or neutral, from the viewer's side, and where a unit may step across
//! borders. Mirrors `app/src/diplomacy.ts` (`relationWith`, `atWar`, `canEnter`, `neutralBlocker`,
//! `borderSteps`) on top of the core's `PlayerView::teams_at_war`, `passage_allowed` and
//! `exit_distances_for`.

use legatum_core::diplomacy::RelationState;
use legatum_core::view::PlayerView;
use legatum_core::{Hex, PlayerId, TeamId, UnitKind};
use std::cell::OnceCell;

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

/// TS `canEnter`: may a unit of the viewer enter land owned by `owner`? With `city`, a city of
/// another team at Peace is never entered (nobody stops in a foreign city at Peace). Otherwise
/// the core's `passage_allowed`.
pub fn can_enter(view: &PlayerView, kind: UnitKind, owner: Option<PlayerId>, city: bool) -> bool {
    let Some(o) = owner else {
        return true;
    };
    let team = team_of(view, o);
    if city && team.is_some_and(|t| t != view.team) && !at_war(view, o) {
        return false;
    }
    if o.is_barbarian() || team.is_some() {
        return view.passage_allowed(view.me, kind, Some(o));
    }
    // An owner the view does not list: only a Courier Hall opens its land (TS, unknown team).
    view.courier_halls.iter().any(|h| h.holder == o)
}

/// TS `guardGivesWay`: another empire's guard in the city at `at` does not stop the viewer's soldiers
/// (core `occupation::make_way`): it steps aside for an enemy of the city it isn't at War with, and changes places with the
/// city's own side.
pub fn guard_gives_way(view: &PlayerView, at: Hex) -> bool {
    view.cities.iter().any(|c| {
        c.pos == at && (at_war(view, c.owner) || team_of(view, c.owner) == Some(view.team))
    })
}

/// TS `neutralBlocker`, for every tile at once: a unit of another team that is neither allied
/// nor at War stands there, and is no guard that gives way. Moves never enter such a tile.
pub fn neutral_tiles(view: &PlayerView) -> Vec<bool> {
    let mut out = vec![false; view.tiles.len()];
    for u in view.units.iter() {
        let team = team_of(view, u.owner);
        if team != Some(view.team)
            && !allied_owner(view, u.owner)
            && !at_war(view, u.owner)
            && !guard_gives_way(view, u.pos)
            && let Some(i) = view.index(u.pos)
        {
            out[i] = true;
        }
    }
    out
}

/// TS `borderSteps`: which single steps the viewer's units may take across borders. A unit in
/// land it may not stay in (a closed border it was caught inside) may only step toward the
/// nearest open land (`exit_distances_for`); elsewhere it may enter only open land. The exit
/// distances do not depend on where the unit starts, so one table answers every start.
pub struct BorderSteps<'a> {
    view: &'a PlayerView,
    open: Vec<bool>,
    exits: OnceCell<Vec<i32>>,
}

impl<'a> BorderSteps<'a> {
    pub fn new(view: &'a PlayerView, kind: UnitKind) -> Self {
        let open = view
            .tiles
            .iter()
            .map(|t| can_enter(view, kind, t.owner, false))
            .collect();
        Self {
            view,
            open,
            exits: OnceCell::new(),
        }
    }

    pub fn open(&self, h: Hex) -> bool {
        self.view.index(h).is_some_and(|i| self.open[i])
    }

    /// May a unit whose search started on `start` step from `a` to `b`?
    pub fn step(&self, start: Hex, a: Hex, b: Hex) -> bool {
        if self.open(start) || self.open(b) {
            return self.open(b);
        }
        if self.open(a) {
            return false;
        }
        let (Some(ai), Some(bi)) = (self.view.index(a), self.view.index(b)) else {
            return false;
        };
        let exits = self.exits.get_or_init(|| {
            let map = self
                .view
                .tiles
                .terrain_map(self.view.width, self.view.height);
            self.view
                .exit_distances_for(map, self.view.me, |h| self.open(h))
        });
        exits[bi] < exits[ai]
    }
}
