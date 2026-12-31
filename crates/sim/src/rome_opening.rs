//! Rome opening census (#3358). Offline only. Camp IDs are observer truth, never
//! passed to a brain. A nearby soldier is a distance proxy, not a path guarantee.
use crate::seat_record::SeatRecord;
use legatum_core::{Event, GameState, PlayerId, UnitClass, UnitId, UnitKind, data};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    promotions: u32,
    /// Destruction events only. Disbands and elimination are not battle deaths.
    veteran_deaths: u32,
    veterans_alive: u32,
    settler_cities: u32,
    veteran_cities: u32,
    camp_cities: u32,
    /// Distinct pre-turn opportunities, including late arrivals with no time to act.
    camps_known: u32,
    camps_legal: u32,
    camps_near: u32,
    /// Of camps_near, how many were occupied at first proximity.
    guarded_at_first_approach: u32,
    /// All walk-in clears, even illegal sites and Scout clears. These can happen
    /// on the discovery turn, before an opportunity exists at a turn boundary.
    camps_cleared: u32,
    camp_cities_from_near: u32,
    field_units: u32,
    cities_lost: u32,
    /// Gross capture events including recaptures. cities_at_turns is the net stock.
    captures: u32,
    purchases: u32,
    city_turns: u32,
}

#[derive(Default)]
pub struct Observer {
    promoted: BTreeSet<UnitId>,
    known: BTreeSet<u32>,
    legal: BTreeSet<u32>,
    near: BTreeSet<u32>,
    totals: Snapshot,
}

fn field(kind: UnitKind) -> bool {
    kind != UnitKind::Scout && legatum_core::rules::is_military(kind)
}

impl Observer {
    // Only consider live camps at positions remembered by the team. Legality is
    // observer truth at turn start, including hidden spacing and rite ownership,
    // not the planner's estimate or a guarantee at movement resolution.
    pub fn before(&mut self, state: &GameState, seat: PlayerId) {
        use legatum_core::{Faction, experiments::FactionRule, settlement::legal_site};
        let Some(barbs) = &state.barbarians else {
            return;
        };
        let Some(known) = barbs.known.get(&state.team_of(seat)) else {
            return;
        };
        let player = state.player(seat);
        if !player.alive || player.faction != Faction::Rome || known.is_empty() {
            return;
        }
        let rules = state.setup.rule_experiments;
        for camp in &barbs.camps {
            if self.near.contains(&camp.id) || !known.contains(&camp.pos) {
                continue;
            }
            self.known.insert(camp.id);
            if rules.rule_off(FactionRule::RomeBarbarianBonus)
                || camp
                    .rite
                    .is_some_and(|raiser| state.same_team(raiser, seat))
            {
                continue;
            }
            let Some(tile) = state.map.get(camp.pos) else {
                continue;
            };
            if tile.wonder.is_some()
                || !legal_site(
                    seat,
                    rules.min_city_gap(Faction::Rome),
                    tile.terrain,
                    tile.owner,
                    camp.pos,
                    state.cities.values().map(|city| city.pos),
                )
            {
                continue;
            }
            self.legal.insert(camp.id);
            if state
                .units_of(seat)
                .any(|u| field(u.kind) && u.hp >= 60 && u.pos.distance(camp.pos) <= 5)
            {
                self.near.insert(camp.id);
                if state.units_at(camp.pos).any(|u| u.owner.is_barbarian()) {
                    self.totals.guarded_at_first_approach += 1;
                }
            }
        }
    }

    pub fn after(
        &mut self,
        seat: PlayerId,
        turn: u32,
        state: &GameState,
        events: &[Event],
        record: &mut SeatRecord,
    ) {
        let s = &mut self.totals;
        for e in events {
            match e {
                Event::UnitPromoted {
                    owner,
                    unit,
                    unit_kind,
                    level: 1..,
                    ..
                } if *owner == seat && data::unit_class(*unit_kind) == Some(UnitClass::Melee) => {
                    self.promoted.insert(*unit);
                }
                Event::UnitDestroyed { owner, unit, .. }
                    if *owner == seat && self.promoted.contains(unit) =>
                {
                    s.veteran_deaths += 1
                }
                Event::BarbarianCampCleared {
                    by,
                    unit: Some(_),
                    bombed: false,
                    ..
                } if *by == seat => {
                    s.camps_cleared += 1;
                }
                Event::CityFounded {
                    owner,
                    at,
                    veteran: false,
                    ..
                } if *owner == seat => {
                    let conversion = events.iter().find_map(|e| match e {
                        Event::BarbarianCampCleared {
                            by,
                            camp,
                            gold: 0,
                            food: None,
                            unit: Some(_),
                            bombed: false,
                            at: site,
                        } if *by == seat && site == at => Some(camp),
                        _ => None,
                    });
                    if let Some(camp) = conversion {
                        s.camp_cities += 1;
                        s.camp_cities_from_near += u32::from(self.near.contains(camp));
                    } else {
                        s.settler_cities += 1;
                    }
                }
                Event::CityFounded {
                    owner,
                    veteran: true,
                    ..
                } if *owner == seat => {
                    s.veteran_cities += 1;
                }
                Event::CityCaptured { from, to, .. } => {
                    s.captures += u32::from(*to == seat);
                    s.cities_lost += u32::from(*from == seat);
                }
                // An ordered raze removes the occupier's city. The former owner
                // already lost it at capture. Instant sacks remove it from the victim.
                Event::CityRazed {
                    from, by, ordered, ..
                } => {
                    let owner = if *ordered { by } else { from };
                    s.cities_lost += u32::from(*owner == seat);
                }
                Event::CityBought { seller, buyer, .. } => {
                    s.cities_lost += u32::from(*seller == seat);
                    s.purchases += u32::from(*buyer == seat);
                }
                _ => {}
            }
        }
        s.city_turns += state.cities_of(seat).count() as u32;
        if !matches!(turn, 25 | 50 | 75 | 100) {
            return;
        }
        s.promotions = self.promoted.len() as u32;
        s.veterans_alive = state
            .units_of(seat)
            .filter(|u| self.promoted.contains(&u.id))
            .count() as u32;
        s.camps_known = self.known.len() as u32;
        s.camps_legal = self.legal.len() as u32;
        s.camps_near = self.near.len() as u32;
        s.field_units = state.units_of(seat).filter(|u| field(u.kind)).count() as u32;
        record.rome_opening.insert(turn.to_string(), s.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_core::{CityId, GameSetup, Hex, new_game};

    #[test]
    fn distinguishes_camp_veteran_and_settler_and_censors_late_turns() {
        let state = new_game(&GameSetup::all_ai(4));
        let mut observer = Observer::default();
        let mut record = SeatRecord::default();
        let seat = PlayerId(0);
        let at = Hex::new(0, 0);
        let clear = |camp, at| Event::BarbarianCampCleared {
            by: seat,
            camp,
            at,
            unit: Some(UnitId(1)),
            gold: 0,
            bombed: false,
            food: None,
        };
        let found = |id, at, veteran| Event::CityFounded {
            owner: seat,
            city: CityId(id),
            at,
            veteran,
            name: String::new(),
        };
        let events = [
            clear(1, at),
            clear(2, Hex::new(8, 0)),
            found(8, at, false),
            found(9, Hex::new(4, 0), true),
            found(10, Hex::new(12, 0), false),
        ];
        record.observe(seat, 25, &state, &events);
        observer.after(seat, 25, &state, &events, &mut record);
        let s = &record.rome_opening["25"];
        assert_eq!(
            (s.camps_cleared, s.camp_cities, s.veteran_cities),
            (2, 1, 1)
        );
        assert_eq!((s.settler_cities, s.city_turns), (1, 1));
        assert!(!record.rome_opening.contains_key("50"));
        let events = [
            Event::CityRazed {
                food: None,
                city: CityId(8),
                from: seat,
                by: PlayerId::BARBARIAN,
                at,
                original_capital: false,
                sack_gold: None,
                camp: None,
                ordered: false,
                occupied: false,
                bombed: false,
                legal: None,
            },
            Event::CityBought {
                city: CityId(9),
                buyer: PlayerId(1),
                seller: seat,
                paid: 50,
            },
        ];
        observer.after(seat, 50, &state, &events, &mut record);
        assert_eq!(record.rome_opening["50"].cities_lost, 2);
        assert_eq!(record.rome_opening["50"].settler_cities, 1);
        let encoded = serde_json::to_value(&record).unwrap();
        assert_eq!(
            serde_json::from_value::<SeatRecord>(encoded).unwrap(),
            record
        );
        assert!(
            serde_json::to_value(SeatRecord::default())
                .unwrap()
                .get("rome_opening")
                .is_none()
        );
    }

    #[test]
    fn follows_promoted_melee_by_identity_across_checkpoints() {
        let state = new_game(&GameSetup::all_ai(4));
        let mut observer = Observer::default();
        let mut record = SeatRecord::default();
        let owner = PlayerId(0);
        let at = Hex::new(0, 0);
        let promote = |unit, unit_kind| Event::UnitPromoted {
            unit: UnitId(unit),
            owner,
            unit_kind,
            level: 2,
            healed: 10,
            at,
        };
        let death = |unit| Event::UnitDestroyed {
            unit: UnitId(unit),
            owner,
            unit_kind: UnitKind::Spearman,
            at,
            unit_name: None,
        };
        observer.after(
            owner,
            25,
            &state,
            &[
                promote(1, UnitKind::Spearman),
                promote(2, UnitKind::Archer),
                death(3),
            ],
            &mut record,
        );
        observer.after(owner, 50, &state, &[death(1)], &mut record);
        assert_eq!(record.rome_opening["25"].promotions, 1);
        assert_eq!(record.rome_opening["25"].veteran_deaths, 0);
        assert_eq!(record.rome_opening["50"].veteran_deaths, 1);
    }
    #[test]
    fn known_camps_require_reward_legal_land_and_a_fit_non_scout() {
        use legatum_core::{Faction, experiments::FactionRule, rules::barbarians::Camp};
        let mut state = new_game(&GameSetup::all_ai(4));
        let seat = PlayerId(0);
        state.player_mut(seat).faction = Faction::Rome;
        let team = state.team_of(seat);
        state.player_mut(PlayerId(1)).team = team;
        let capital = state.capital_of(seat).unwrap().pos;
        let gap = state.setup.rule_experiments.min_city_gap(Faction::Rome);
        let pos = state
            .map
            .hexes()
            .find(|&h| {
                let tile = state.map.get(h).unwrap();
                tile.wonder.is_none()
                    && legatum_core::settlement::legal_site(
                        seat,
                        gap,
                        tile.terrain,
                        tile.owner,
                        h,
                        state.cities.values().map(|c| c.pos),
                    )
            })
            .unwrap();
        let camp = |id, pos| Camp {
            id,
            pos,
            founded_turn: 1,
            guard: None,
            scout: None,
            raiders: Vec::new(),
            scout_report: None,
            raid: None,
            next_raid_turn: 0,
            next_spawn_turn: 0,
            rite: None,
            plunder: 0,
            foe: None,
        };
        let barbs = state.barbarians.as_mut().unwrap();
        barbs.camps = vec![camp(1, capital), camp(2, pos)];
        barbs.known.insert(team, BTreeSet::from([capital]));
        let mut observer = Observer::default();
        observer.before(&state, seat);
        assert_eq!(observer.known, BTreeSet::from([1]));
        assert!(observer.legal.is_empty());
        let barbs = state.barbarians.as_mut().unwrap();
        barbs.camps.remove(0);
        barbs.known.get_mut(&team).unwrap().insert(pos);
        barbs.camps[0].rite = Some(PlayerId(1));
        let mut observer = Observer::default();
        observer.before(&state, seat);
        assert_eq!(observer.known, BTreeSet::from([2])); // stale capital ignored
        assert!(observer.legal.is_empty());
        state.barbarians.as_mut().unwrap().camps[0].rite = None;
        let rules = state.setup.rule_experiments;
        state
            .setup
            .rule_experiments
            .faction_rules_off
            .insert(FactionRule::RomeBarbarianBonus);
        observer.before(&state, seat);
        assert!(observer.legal.is_empty());
        state.setup.rule_experiments = rules;
        let far = state.map.hexes().find(|h| h.distance(pos) == 6).unwrap();
        let near = state.map.hexes().find(|h| h.distance(pos) == 5).unwrap();
        let soldier = state.units_of(seat).find(|u| field(u.kind)).unwrap().id;
        for u in state.units.values_mut().filter(|u| u.owner == seat) {
            if u.id != soldier {
                u.kind = UnitKind::Scout;
            }
            u.pos = if u.id == soldier { far } else { near };
            u.hp = 100;
        }
        observer.before(&state, seat);
        assert_eq!(observer.legal, BTreeSet::from([2]));
        assert!(observer.near.is_empty()); // only a Scout in range
        let unit = state.units.get_mut(&soldier).unwrap();
        unit.pos = near;
        unit.hp = 59;
        observer.before(&state, seat);
        assert!(observer.near.is_empty());
        state.units.get_mut(&soldier).unwrap().hp = 60;
        observer.before(&state, seat);
        observer.before(&state, seat);
        assert_eq!(observer.near, BTreeSet::from([2]));
    }
}
