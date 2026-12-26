//! Rome opening census (#3358). Offline only. Camp IDs are observer truth, never
//! passed to a brain. A nearby soldier is a distance proxy, not a path guarantee.
use crate::seat_record::SeatRecord;
use legatum_core::{Event, GameState, PlayerId, UnitClass, UnitId, UnitKind, data};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    promotions: u32,
    veteran_deaths: u32,
    veteran_cities: u32,
    camp_cities: u32,
    camps_known: u32,
    camps_legal: u32,
    camps_near: u32,
    camps_cleared: u32,
    field_units: u32,
    cities_lost: u32,
    captures: u32,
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
    // Use the pre-order information set. Ignore stale remembered hexes where
    // no camp remains. Count each camp once per stage even across rediscovery.
    pub fn before(&mut self, state: &GameState, seat: PlayerId) {
        let Some(barbs) = &state.barbarians else {
            return;
        };
        let Some(known) = barbs.known.get(&state.team_of(seat)) else {
            return;
        };
        if !state.player(seat).alive || known.is_empty() {
            return;
        }
        let mut view = None;
        for camp in &barbs.camps {
            if self.near.contains(&camp.id) || !known.contains(&camp.pos) {
                continue;
            }
            self.known.insert(camp.id);
            let v = view.get_or_insert_with(|| {
                legatum_core::player_view_detail(
                    state,
                    seat,
                    &legatum_core::public_view(state),
                    legatum_core::ViewDetail::Decisions,
                )
            });
            if !legatum_core::settlement::known_legal_site(v, camp.pos) {
                continue;
            }
            self.legal.insert(camp.id);
            if state
                .units_of(seat)
                .any(|u| field(u.kind) && u.hp >= 60 && u.pos.distance(camp.pos) <= 5)
            {
                self.near.insert(camp.id);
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
                    level: 1,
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
                    at,
                    ..
                } if *by == seat => {
                    s.camps_cleared += 1;
                    if events.iter().any(|e| {
                        matches!(e, Event::CityFounded { owner, at: site, veteran: false, .. }
                            if *owner == seat && site == at)
                    }) {
                        s.camp_cities += 1;
                    }
                }
                _ => {}
            }
        }
        s.city_turns += state.cities_of(seat).count() as u32;
        if !matches!(turn, 25 | 50 | 75 | 100) {
            return;
        }
        s.promotions = self.promoted.len() as u32;
        s.veteran_cities = record.roman_foundations;
        s.camps_known = self.known.len() as u32;
        s.camps_legal = self.legal.len() as u32;
        s.camps_near = self.near.len() as u32;
        s.field_units = state.units_of(seat).filter(|u| field(u.kind)).count() as u32;
        s.cities_lost = record.cities_lost;
        s.captures = record.cities_captured;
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
        assert!(!record.rome_opening.contains_key("50"));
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
            level: 1,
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
}
