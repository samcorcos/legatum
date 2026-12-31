//! Read-only border and Alliance observations per game: owned tiles at fixed turns, tiles grown
//! Alliances signed, what they cost in Gold, betrayals, wars between former allies
//! and forced disbands while paying for Alliances. Never participates in orders, RNG, saves or
//! hashes.

use legatum_core::diplomacy::RelationState;
use legatum_core::{Event, GameState, PlayerId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Resolved turns at which every alive seat's owned tile count is recorded.
pub const SNAPSHOT_TURNS: [u32; 4] = [50, 100, 150, 200];
/// A war declared within this many turns of the pair last being allied is a war between
/// former allies.
pub const FORMER_ALLY_TURNS: u32 = 10;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BorderTelemetry {
    /// Resolved turn → seat → owned map tiles (alive seats only).
    pub owned_tiles_at: BTreeMap<u32, BTreeMap<u8, u32>>,
    /// Border tiles gained by growth (`Event::TileClaimed`), by seat.
    pub tiles_claimed: BTreeMap<u8, u32>,
    /// Alliances activated, counted once for each team in the pair (team id).
    pub treaties_signed: BTreeMap<u8, u32>,
    /// Gold spent on Alliances (upkeep and breaches), by seat.
    pub treaty_spend: BTreeMap<u8, i64>,
    /// Forced upkeep disbands in a resolved turn in which the seat paid for an Alliance.
    pub treaty_turn_disbands: BTreeMap<u8, u32>,
    /// Betrayals (`Event::AllianceBetrayed`) by the betraying team id.
    #[serde(default)]
    pub betrayals: BTreeMap<u8, u32>,
    /// Wars declared between teams allied within `FORMER_ALLY_TURNS` (or at declaration).
    #[serde(default)]
    pub former_ally_wars: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Collector {
    pub telemetry: BorderTelemetry,
    /// Seats that paid Gold for an Alliance in the turn being resolved (breaches or upkeep).
    paid_treaty: BTreeSet<u8>,
    disbanded: BTreeMap<u8, u32>,
    /// Last resolved turn each team pair (lower id first) was allied.
    last_allied: BTreeMap<(u8, u8), u32>,
}

impl Collector {
    pub fn observe_event(&mut self, resolved_turn: u32, event: &Event) {
        let t = &mut self.telemetry;
        match event {
            Event::TileClaimed { owner, .. } => *t.tiles_claimed.entry(owner.0).or_default() += 1,
            Event::TreatyActivated { relation, .. } => {
                *t.treaties_signed.entry(relation.a.0).or_default() += 1;
                *t.treaties_signed.entry(relation.b.0).or_default() += 1;
            }
            Event::TreatyPayment { player, gold, .. } => {
                *t.treaty_spend.entry(player.0).or_default() += i64::from(*gold);
                if *gold > 0 {
                    self.paid_treaty.insert(player.0);
                }
            }
            Event::AllianceBetrayed { betrayal } => {
                *t.betrayals.entry(betrayal.by.0).or_default() += 1;
            }
            Event::WarDeclared { relation } => {
                let pair = (
                    relation.a.0.min(relation.b.0),
                    relation.a.0.max(relation.b.0),
                );
                if self
                    .last_allied
                    .get(&pair)
                    .is_some_and(|turn| resolved_turn <= turn.saturating_add(FORMER_ALLY_TURNS))
                {
                    t.former_ally_wars += 1;
                }
            }
            Event::UnitDisbanded { owner, reason, .. } if reason.contains("Treasury ran dry") => {
                *self.disbanded.entry(owner.0).or_default() += 1;
            }
            _ => {}
        }
    }

    /// The Gold each empire was charged for its Alliances in the turn just resolved, from the
    /// engine: a founding, a loss or a War that turn has already changed it. Call before
    /// `observe_resolved_turn`.
    pub fn observe_alliance_upkeep(&mut self, charged: &BTreeMap<PlayerId, i32>) {
        for (seat, gold) in charged.iter().filter(|(_, gold)| **gold > 0) {
            *self.telemetry.treaty_spend.entry(seat.0).or_default() += i64::from(*gold);
            self.paid_treaty.insert(seat.0);
        }
    }

    /// Call once after each step, with the turn number from before the step.
    pub fn observe_resolved_turn(&mut self, resolved_turn: u32, state: &GameState) {
        for (seat, n) in std::mem::take(&mut self.disbanded) {
            if self.paid_treaty.contains(&seat) {
                *self.telemetry.treaty_turn_disbands.entry(seat).or_default() += n;
            }
        }
        self.paid_treaty.clear();
        if let Some(d) = &state.diplomacy {
            for r in d
                .relations
                .iter()
                .filter(|r| r.state == RelationState::Alliance)
            {
                let pair = (r.a.0.min(r.b.0), r.a.0.max(r.b.0));
                self.last_allied.insert(pair, resolved_turn);
            }
        }
        if SNAPSHOT_TURNS.contains(&resolved_turn) {
            let mut owned: BTreeMap<u8, u32> = state
                .players
                .iter()
                .filter(|p| p.alive)
                .map(|p| (p.id.0, 0))
                .collect();
            for tile in &state.map.tiles {
                if let Some(n) = tile.owner.and_then(|o| owned.get_mut(&o.0)) {
                    *n += 1;
                }
            }
            self.telemetry.owned_tiles_at.insert(resolved_turn, owned);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_core::diplomacy::TreatyKind;
    use legatum_core::game::{blank_game, spawn_unit};
    use legatum_core::state::Map;
    use legatum_core::{GameSetup, Hex, Order, TeamId, Terrain, UnitId, UnitKind, rules};

    type Orders = Vec<(u8, Order)>;

    fn at(col: i32, row: i32) -> Hex {
        Hex::from_offset(col, row)
    }

    fn found(s: &mut GameState, p: u8, pos: Hex) {
        let settler = spawn_unit(s, PlayerId(p), UnitKind::Settler, pos);
        rules::cities::found_city(s, settler, &mut Vec::new()).expect("a legal site");
    }

    /// Three empires on their own teams; the first two are allied, with 5 and 4 cities.
    fn allied() -> GameState {
        let mut setup = GameSetup::all_ai(19);
        (setup.width, setup.height) = (30, 16);
        setup.players.truncate(3);
        for (i, p) in setup.players.iter_mut().enumerate() {
            p.team = TeamId(i as u8);
        }
        let mut s = blank_game(&setup, Map::new(30, 16, Terrain::Grassland));
        for (p, cities) in [(0, 5), (1, 4), (2, 1)] {
            for i in 0..cities {
                found(&mut s, p, at(2 + i * 5, 2 + i32::from(p) * 5));
            }
        }
        for p in &mut s.players {
            p.gold = 500;
        }
        let teams = s.teams();
        s.diplomacy.as_mut().unwrap().meet_all(&teams);
        let offer = Order::ProposeTreaty {
            to: TeamId(1),
            kind: TreatyKind::Alliance,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        };
        let s = rules::resolve_turn(&s, &[(PlayerId(0), vec![offer])].into()).0;
        let accept = Order::RespondToProposal {
            proposal: s.diplomacy.as_ref().unwrap().proposals[0].id,
            accept: true,
            explanation: None,
        };
        rules::resolve_turn(&s, &[(PlayerId(1), vec![accept])].into()).0
    }

    /// Resolve a turn in which the first empire also loses a unit to an empty treasury.
    fn turn(c: &mut Collector, s: &GameState, orders: Orders) -> GameState {
        let orders = orders
            .into_iter()
            .map(|(p, o)| (PlayerId(p), vec![o]))
            .collect();
        let (next, events, upkeep) = rules::resolve_turn_with_upkeep(s, &orders);
        for e in &events {
            c.observe_event(s.turn, e);
        }
        c.observe_event(
            s.turn,
            &Event::UnitDisbanded {
                unit: UnitId(9_999),
                owner: PlayerId(0),
                reason: "Treasury ran dry, 1 Gold short of upkeep".into(),
            },
        );
        c.observe_alliance_upkeep(&upkeep);
        c.observe_resolved_turn(s.turn, &next);
        next
    }

    #[test]
    fn alliance_spend_is_what_the_turn_really_charged() {
        let mut s = allied();
        let settler = spawn_unit(&mut s, PlayerId(1), UnitKind::Settler, at(22, 7));
        let mut c = Collector::default();
        let spent = |c: &Collector| {
            let t = &c.telemetry;
            let of = |p| t.treaty_spend.get(&p).copied().unwrap_or(0);
            (of(0), of(1), t.treaty_turn_disbands.get(&0).copied())
        };
        // The ally founds its fifth city this turn, and the charge that follows counts it.
        let gold = s.player(PlayerId(0)).gold;
        assert_eq!(legatum_core::economy::upkeep(&s, PlayerId(0)), 4);
        let mut s = turn(&mut c, &s, vec![(1, Order::FoundCity { unit: settler })]);
        assert_eq!(s.cities_of(PlayerId(1)).count(), 5);
        assert_eq!(spent(&c), (5, 5, Some(1)));
        assert!(!c.telemetry.treaty_spend.contains_key(&2));
        let income = s.player(PlayerId(0)).gold - gold;
        // At War with an empire on a victory hold the Alliance is free, so a disband that turn
        // is not one that happened while paying for it.
        let relation = s.diplomacy.as_mut().unwrap().relations.iter_mut();
        relation
            .filter(|r| (r.a, r.b) == (TeamId(0), TeamId(2)))
            .for_each(|r| r.state = RelationState::War);
        s.vp_holds.insert(TeamId(2), 1);
        let gold = s.player(PlayerId(0)).gold;
        let mut s = turn(&mut c, &s, Vec::new());
        assert_eq!(spent(&c), (5, 5, Some(1)));
        assert_eq!(s.player(PlayerId(0)).gold - gold, income + 5);
        // Once nobody is close to winning, it is charged again.
        s.vp_holds.clear();
        turn(&mut c, &s, Vec::new());
        assert_eq!(spent(&c), (10, 10, Some(2)));
    }
}
