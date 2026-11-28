//! Read-only Poland evidence. Snapshot sums are rates at turn boundaries, not treasury receipts.
use legatum_core::{
    BuildingKind, Event, Faction, GameState, Hex, PlayerId, UnitId, UnitKind, data, economy, goals,
    rules::occupation,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counters {
    pub observed_turns: u32,
    pub grain_gold_rate_sum: i64,
    pub military_upkeep_rate_sum: i64,
    pub cloth_hall_city_turns: u64,
    pub hussar_unit_turns: u64,
    pub hussar_charge_events: u64,
    pub occupied_departures: u64,
    pub muster_turns: u32,
    pub first_muster_turn: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Observer {
    pub seats: BTreeMap<u8, Counters>,
    // Only departures from units already in an occupied city at the previous boundary count.
    occupied: BTreeMap<UnitId, (PlayerId, Hex)>,
}
impl Observer {
    pub fn initial(&mut self, state: &GameState) {
        for p in &state.players {
            if p.faction == Faction::Poland {
                self.seats.entry(p.id.0).or_default();
            }
        }
    }
    pub fn event(&mut self, event: &Event) {
        match event {
            Event::Battle {
                attacker_owner,
                attacker_strength,
                ..
            } => {
                if let Some(c) = self.seats.get_mut(&attacker_owner.0) {
                    c.hussar_charge_events +=
                        u64::from(attacker_strength.parts.iter().any(|(label, amount)| {
                            label.starts_with("Winged Hussar charge") && *amount > 0
                        }));
                }
            }
            Event::UnitMoved {
                unit,
                owner,
                from,
                to,
            } if from != to => {
                if self.occupied.get(unit) == Some(&(*owner, *from)) {
                    self.seats.get_mut(&owner.0).unwrap().occupied_departures += 1;
                    self.occupied.remove(unit);
                }
            }
            _ => {}
        }
    }
    pub fn resolved(&mut self, turn: u32, state: &GameState) {
        self.occupied.clear();
        for (&seat, c) in &mut self.seats {
            let id = PlayerId(seat);
            if !state.player(id).alive {
                continue;
            }
            c.observed_turns += 1;
            c.military_upkeep_rate_sum += i64::from(economy::upkeep(state, id));
            for city in state.cities_of(id) {
                c.cloth_hall_city_turns +=
                    u64::from(city.buildings.contains(&BuildingKind::Market));
                let yields = economy::city_yields(state, city);
                c.grain_gold_rate_sum += yields
                    .sources
                    .iter()
                    .filter(|s| {
                        s.label.starts_with("Grain trade") || s.label == "Decadence: grain trade"
                    })
                    .map(|s| i64::from(s.yields.gold))
                    .sum::<i64>();
            }
            for unit in state.units_of(id) {
                c.hussar_unit_turns += u64::from(unit.kind == UnitKind::Cuirassier);
                if data::unit_class(unit.kind) == Some(legatum_core::UnitClass::Mounted)
                    && state.city_at(unit.pos).is_some_and(|city| {
                        city.owner == id && occupation::city_freeze(state, city).is_some()
                    })
                {
                    self.occupied.insert(unit.id, (id, unit.pos));
                }
            }
            if goals::reached(state, id) {
                c.muster_turns += 1;
                c.first_muster_turn.get_or_insert(turn);
            }
        }
    }
}
