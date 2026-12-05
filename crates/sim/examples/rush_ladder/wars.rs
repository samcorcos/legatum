//! The measured seat's wars: how many living rival teams it fights each turn, and every war
//! and Peace that starts or ends for it. Diagnostic output only, read from the omniscient state
//! and events after the brains have chosen; nothing here reaches a brain.

use legatum_core::{Event, GameState, PlayerId, TeamId};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// Front counts are capped at this index in `front_turns` ("4 or more").
const FRONT_BUCKETS: usize = 5;

#[derive(Default)]
pub struct Wars {
    /// Turns the living seat started with 0, 1, 2, 3 and 4 or more fronts.
    front_turns: [u32; FRONT_BUCKETS],
    max_fronts: usize,
    /// `[turn, other team, fronts at the start of that turn]` per event.
    declared: Vec<(u32, u8, usize)>,
    declared_on: Vec<(u32, u8, usize)>,
    joined: Vec<(u32, u8, usize)>,
    joined_against: Vec<(u32, u8, usize)>,
    peaces: Vec<(u32, u8, usize)>,
}

/// A front: a rival team with a living empire that is at War with the seat's team. Barbarians
/// are not a front.
fn fronts(state: &GameState, my_team: TeamId) -> BTreeSet<TeamId> {
    state
        .players
        .iter()
        .filter(|p| p.alive && !p.id.is_barbarian() && p.team != my_team)
        .filter(|p| state.teams_at_war(p.team, my_team))
        .map(|p| p.team)
        .collect()
}

#[derive(Debug, PartialEq, Eq)]
enum Kind {
    /// The seat's team is among the war's declarers.
    Declared,
    /// A war was declared on the seat's team.
    DeclaredOn,
    /// The seat's team entered an ally's war.
    Joined,
    /// Another team entered a war against the seat's team.
    JoinedAgainst,
    Peace,
}

/// What `event` started or ended for `my_team`, and the other team; `None` when the event is
/// not a war or Peace of `my_team`'s.
fn classify(event: &Event, my_team: TeamId) -> Option<(Kind, TeamId)> {
    let (relation, kind) = match event {
        Event::WarDeclared { relation } if relation.declarers.contains(&my_team) => {
            (relation, Kind::Declared)
        }
        Event::WarDeclared { relation } => (relation, Kind::DeclaredOn),
        Event::WarJoined { relation, team, .. } if *team == my_team => (relation, Kind::Joined),
        Event::WarJoined { relation, .. } => (relation, Kind::JoinedAgainst),
        Event::PeaceEstablished { relation } => (relation, Kind::Peace),
        _ => return None,
    };
    match (relation.a == my_team, relation.b == my_team) {
        (true, false) => Some((kind, relation.b)),
        (false, true) => Some((kind, relation.a)),
        _ => None,
    }
}

impl Wars {
    /// `before` is the state the turn's orders were planned on; `events` are that turn's.
    pub fn resolve(&mut self, before: &GameState, events: &[Event], seat: PlayerId) {
        if !before.player(seat).alive {
            return;
        }
        let my_team = before.player(seat).team;
        let count = fronts(before, my_team).len();
        self.front_turns[count.min(FRONT_BUCKETS - 1)] += 1;
        self.max_fronts = self.max_fronts.max(count);
        let turn = before.turn;
        for event in events {
            let Some((kind, other)) = classify(event, my_team) else {
                continue;
            };
            let list = match kind {
                Kind::Declared => &mut self.declared,
                Kind::DeclaredOn => &mut self.declared_on,
                Kind::Joined => &mut self.joined,
                Kind::JoinedAgainst => &mut self.joined_against,
                Kind::Peace => &mut self.peaces,
            };
            list.push((turn, other.0, count));
        }
    }

    pub fn report(&self) -> Value {
        json!({
            "version": 1,
            "front_turns": self.front_turns,
            "max_fronts": self.max_fronts,
            "declared": self.declared,
            "declared_on": self.declared_on,
            "joined": self.joined,
            "joined_against": self.joined_against,
            "peaces": self.peaces,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_core::diplomacy::{Relation, RelationState};

    fn relation(a: u8, b: u8, state: RelationState, declarers: &[u8]) -> Relation {
        Relation {
            a: TeamId(a),
            b: TeamId(b),
            state,
            effective_turn: 0,
            guarantee_until: 0,
            version: 0,
            security: None,
            war_id: None,
            declarers: declarers.iter().map(|t| TeamId(*t)).collect(),
        }
    }

    #[test]
    fn a_war_is_declared_by_or_on_the_seat() {
        let war = |declarer| Event::WarDeclared {
            relation: relation(1, 3, RelationState::War, &[declarer]),
        };
        assert_eq!(
            classify(&war(1), TeamId(1)),
            Some((Kind::Declared, TeamId(3)))
        );
        assert_eq!(
            classify(&war(1), TeamId(3)),
            Some((Kind::DeclaredOn, TeamId(1)))
        );
        assert_eq!(classify(&war(1), TeamId(2)), None);
    }

    #[test]
    fn a_joined_war_is_not_a_declaration() {
        // Team 2 joins its ally 4's war on team 0, which team 4 declared.
        let join = Event::WarJoined {
            relation: relation(0, 2, RelationState::War, &[4]),
            team: TeamId(2),
            ally: TeamId(4),
        };
        assert_eq!(classify(&join, TeamId(2)), Some((Kind::Joined, TeamId(0))));
        assert_eq!(
            classify(&join, TeamId(0)),
            Some((Kind::JoinedAgainst, TeamId(2)))
        );
        assert_eq!(classify(&join, TeamId(4)), None);
    }

    #[test]
    fn peace_names_the_other_team() {
        let peace = Event::PeaceEstablished {
            relation: relation(2, 5, RelationState::Peace, &[]),
        };
        assert_eq!(classify(&peace, TeamId(5)), Some((Kind::Peace, TeamId(2))));
        assert_eq!(classify(&peace, TeamId(1)), None);
    }

    #[test]
    fn front_turns_cap_at_four_or_more() {
        let wars = Wars {
            front_turns: [3, 2, 1, 0, 4],
            max_fronts: 5,
            ..Wars::default()
        };
        let report = wars.report();
        assert_eq!(report["front_turns"], json!([3, 2, 1, 0, 4]));
        assert_eq!(report["max_fronts"], 5);
    }
}
