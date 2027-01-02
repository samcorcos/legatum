//! Read-only barbarian observations per game, from the event log only.

use legatum_core::events::Defender;
use legatum_core::{Event, GameState, Hex, PlayerId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// "Early" losses: before this resolved turn.
pub const EARLY_TURN: u32 = 50;
/// "Late" camp-persistence measures (issue #675): from this resolved turn on.
pub const LATE_TURN: u32 = 200;
/// An empire military unit this close to a camp counts as near it: the camp's roam radius
/// (3) plus two, the reach of a roamer's move or shot.
pub const NEAR_CAMP: i32 = 5;
/// The scripted AI considers a known camp for clearing when its nearest own city is this
/// close (`crates/ai/src/barbarians.rs::CAMP_RANGE`; up to 4 more with good land behind it).
pub const AI_CAMP_RANGE: i32 = 8;

/// One barbarian camp's life, observed read-only from events and the state after each turn.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampLife {
    pub id: u32,
    pub spawned: u32,
    /// Resolved turn it was cleared or dispersed; `None`: still standing at game end.
    pub ended: Option<u32>,
    /// Cleared by a unit (true) or dispersed by borders (false); meaningful only if `ended`.
    pub cleared: bool,
    /// Raised by the Celtic rite rather than spawned naturally.
    pub rite: bool,
    /// Turn ends at which some team knew the camp.
    pub known_turns: u32,
    /// Closest any empire city stood to the camp at a turn end.
    pub min_city_distance: Option<i32>,
    /// Turn ends with an empire city within `AI_CAMP_RANGE`.
    pub city_range_turns: u32,
    /// Sum over turn ends of the tiles inside an empire city's land and work radius that this
    /// camp denies (the camp tile itself or its guard, scout or raiders standing there).
    pub blocked_tile_turns: u32,
    /// Turn ends with at least one such tile, and the most in one turn.
    pub blocked_turns: u32,
    pub max_blocked: u32,
    /// Sum over turn ends of empire military field units (not in a city) within `NEAR_CAMP`,
    /// and the most at once.
    pub near_unit_turns: u32,
    pub max_near_units: u32,
    /// The same three sums from `LATE_TURN` on.
    pub late_turns_alive: u32,
    pub late_blocked_tile_turns: u32,
    pub late_near_unit_turns: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BarbarianTelemetry {
    pub camps_spawned: u32,
    /// Cleared by a unit (with Gold).
    pub camps_cleared: u32,
    /// Dispersed by growing borders.
    pub camps_dispersed: u32,
    pub first_camp_turn: Option<u32>,
    pub scouts_spotted: u32,
    pub raids_launched: u32,
    pub barbarian_units_killed: u32,
    /// Empire units killed in any fight with barbarians (attacking or defending).
    pub empire_units_killed: u32,
    /// Empire units killed or settlers captured, by the era reached by half the living empires.
    #[serde(default)]
    pub empire_units_lost_by_era: BTreeMap<u8, u32>,
    /// Cities captured or razed by barbarians, by that same world era.
    #[serde(default)]
    pub cities_lost_by_era: BTreeMap<u8, u32>,
    /// Of those, units that died attacking barbarians (the rest died defending).
    #[serde(default)]
    pub empire_units_killed_attacking: u32,
    /// Empire units killed by barbarians, by unit kind.
    #[serde(default)]
    pub empire_losses_by_kind: BTreeMap<String, u32>,
    /// Settlers (the only civilians) taken by barbarians, and taken back from them.
    pub settlers_captured: u32,
    pub settlers_rescued: u32,
    /// Barbarian attacks that left a city at 0 HP.
    pub cities_zeroed: u32,
    pub gold_awarded: i64,
    /// Per empire: units (military or civilian) lost to barbarians before `EARLY_TURN`.
    pub early_losses: BTreeMap<u8, u32>,
    /// Per empire: Settlers lost to barbarians before `EARLY_TURN`.
    pub early_settler_losses: BTreeMap<u8, u32>,
    /// One record per camp, in spawn order (diagnostic only).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub camp_lives: Vec<CampLife>,
    /// Empire military field-unit (not in a city) turn-ends from `LATE_TURN` on, and those
    /// within `NEAR_CAMP` of any standing camp.
    #[serde(default)]
    pub late_military_unit_turns: u64,
    #[serde(default)]
    pub late_military_near_camp_turns: u64,
    /// Improvements barbarians pillaged, and the plunder they carried home from them.
    #[serde(default)]
    pub pillages: u32,
    #[serde(default)]
    pub pillage_plunder: i64,
    /// Capitals barbarians looted (`Event::CityLooted`), and the Gold taken from treasuries.
    #[serde(default)]
    pub capitals_looted: u32,
    #[serde(default)]
    pub loot_gold: i64,
    /// Gold carried off from burned cities.
    #[serde(default)]
    pub burn_gold: i64,
    /// Barbarians that died of the reply to their own melee attack.
    #[serde(default)]
    pub barbarian_suicides: u32,
    /// Attacks barbarians made on units and cities.
    #[serde(default)]
    pub barbarian_attacks: u32,
    /// Cities barbarians burned before `EARLY_TURN`.
    #[serde(default)]
    pub early_cities_burned: u32,
    /// Towns that turned barbarian with Constantinople: nobody burned them.
    #[serde(skip)]
    pub scattered: BTreeSet<legatum_core::CityId>,
}

impl BarbarianTelemetry {
    pub fn observe(&mut self, turn: u32, world_era: u8, event: &Event) {
        let early = turn < EARLY_TURN;
        let lost = |t: &mut Self, owner: PlayerId, settler: bool| {
            if early && !owner.is_barbarian() {
                *t.early_losses.entry(owner.0).or_default() += 1;
                if settler {
                    *t.early_settler_losses.entry(owner.0).or_default() += 1;
                }
            }
        };
        match event {
            Event::BarbarianCampSpawned { camp, .. } => {
                self.camps_spawned += 1;
                self.first_camp_turn.get_or_insert(turn);
                self.camp_lives.push(CampLife {
                    id: *camp,
                    spawned: turn,
                    ..CampLife::default()
                });
            }
            Event::BarbarianCampCleared {
                camp, unit, gold, ..
            } => {
                if let Some(life) = self.camp_lives.iter_mut().rev().find(|l| l.id == *camp) {
                    life.ended = Some(turn);
                    life.cleared = unit.is_some();
                }
                if unit.is_some() {
                    self.camps_cleared += 1;
                } else {
                    self.camps_dispersed += 1;
                }
                self.gold_awarded += i64::from(*gold);
            }
            Event::BarbarianScoutSpotted { .. } => self.scouts_spotted += 1,
            Event::BarbarianRaidLaunched { .. } => self.raids_launched += 1,
            Event::SettlerCaptured { from, to, .. } if to.is_barbarian() => {
                self.settlers_captured += 1;
                *self.empire_units_lost_by_era.entry(world_era).or_default() += 1;
                lost(self, *from, true);
            }
            Event::CityCaptured { to, .. } if to.is_barbarian() => {
                *self.cities_lost_by_era.entry(world_era).or_default() += 1;
            }
            Event::CapitalFell { cities, .. } => self.scattered.extend(cities),
            Event::CityRazed {
                by,
                city,
                sack_gold,
                ..
            } if by.is_barbarian() && !self.scattered.contains(city) => {
                self.burn_gold += i64::from(sack_gold.unwrap_or(0));
                *self.cities_lost_by_era.entry(world_era).or_default() += 1;
                if early {
                    self.early_cities_burned += 1;
                }
            }
            Event::TilePillaged { raider, gold, .. } if raider.is_barbarian() => {
                self.pillages += 1;
                self.pillage_plunder += i64::from(*gold);
            }
            Event::CityLooted { gold, .. } => {
                self.capitals_looted += 1;
                self.loot_gold += i64::from(*gold);
            }
            Event::SettlerCaptured { from, .. } if from.is_barbarian() => {
                self.settlers_rescued += 1;
            }
            Event::Battle {
                attacker,
                attacker_owner,
                defender,
                attacker_hp_after,
                defender_hp_after,
                ..
            } => {
                let (def_owner, def_kind) = match defender {
                    Defender::Unit {
                        owner, unit_kind, ..
                    } => (*owner, Some(*unit_kind)),
                    Defender::City { owner, .. } => (*owner, None),
                };
                if !attacker_owner.is_barbarian() && !def_owner.is_barbarian() {
                    return;
                }
                if attacker_owner.is_barbarian() {
                    self.barbarian_attacks += 1;
                    self.barbarian_suicides += u32::from(*attacker_hp_after == 0);
                }
                if attacker_owner.is_barbarian() && def_kind.is_none() && *defender_hp_after == 0 {
                    self.cities_zeroed += 1;
                }
                let attacker_kind = match event {
                    Event::Battle {
                        attacker_strength, ..
                    } => attacker_strength
                        .parts
                        .first()
                        .map(|p| p.0.clone())
                        .unwrap_or_default(),
                    _ => String::new(),
                };
                for (owner, dead, attacking, kind) in [
                    (
                        *attacker_owner,
                        attacker.unit().is_some() && *attacker_hp_after == 0,
                        true,
                        attacker_kind,
                    ),
                    (
                        def_owner,
                        def_kind.is_some() && *defender_hp_after == 0,
                        false,
                        def_kind.map(|k| format!("{k:?}")).unwrap_or_default(),
                    ),
                ] {
                    if !dead {
                        continue;
                    }
                    if owner.is_barbarian() {
                        self.barbarian_units_killed += 1;
                    } else {
                        self.empire_units_killed += 1;
                        *self.empire_units_lost_by_era.entry(world_era).or_default() += 1;
                        self.empire_units_killed_attacking += u32::from(attacking);
                        *self.empire_losses_by_kind.entry(kind).or_default() += 1;
                        lost(self, owner, false);
                    }
                }
            }
            _ => {}
        }
    }

    /// Call once per resolved turn with the state after it (read-only).
    pub fn observe_state(&mut self, turn: u32, state: &GameState) {
        let Some(barbarians) = &state.barbarians else {
            return;
        };
        let late = turn >= LATE_TURN;
        // Field units: empire military not standing in a city (garrisons are not tied down).
        let city_tiles: std::collections::BTreeSet<Hex> =
            state.cities.values().map(|c| c.pos).collect();
        let military: Vec<Hex> = state
            .units
            .values()
            .filter(|u| {
                !u.owner.is_barbarian()
                    && legatum_core::rules::is_military(u.kind)
                    && !city_tiles.contains(&u.pos)
            })
            .map(|u| u.pos)
            .collect();
        if late {
            self.late_military_unit_turns += military.len() as u64;
            self.late_military_near_camp_turns += military
                .iter()
                .filter(|p| {
                    barbarians
                        .camps
                        .iter()
                        .any(|c| c.pos.distance(**p) <= NEAR_CAMP)
                })
                .count() as u64;
        }
        let cities: Vec<_> = state
            .cities
            .values()
            .filter(|c| !c.owner.is_barbarian())
            .collect();
        for camp in &barbarians.camps {
            let Some(life) = self.camp_lives.iter_mut().rev().find(|l| l.id == camp.id) else {
                continue;
            };
            life.rite = camp.rite.is_some();
            if barbarians.known.values().any(|k| k.contains(&camp.pos)) {
                life.known_turns += 1;
            }
            let nearest = cities.iter().map(|c| c.pos.distance(camp.pos)).min();
            if let Some(d) = nearest {
                life.min_city_distance = Some(life.min_city_distance.map_or(d, |m| m.min(d)));
                if d <= AI_CAMP_RANGE {
                    life.city_range_turns += 1;
                }
            }
            let mut held: Vec<Hex> = vec![camp.pos];
            held.extend(
                camp.guard
                    .iter()
                    .chain(camp.scout.iter())
                    .chain(camp.raiders.iter())
                    .filter_map(|id| state.units.get(id))
                    .map(|u| u.pos),
            );
            held.sort();
            held.dedup();
            let blocked = held
                .iter()
                .filter(|h| {
                    state.map.get(**h).and_then(|t| t.city).is_some_and(|id| {
                        cities.iter().any(|c| {
                            c.id == id
                                && c.pos != **h
                                && c.pos.distance(**h)
                                    <= legatum_core::capital_supply::reach_of(state, c)
                        })
                    })
                })
                .count() as u32;
            let near = military
                .iter()
                .filter(|p| p.distance(camp.pos) <= NEAR_CAMP)
                .count() as u32;
            life.blocked_tile_turns += blocked;
            life.blocked_turns += u32::from(blocked > 0);
            life.max_blocked = life.max_blocked.max(blocked);
            life.near_unit_turns += near;
            life.max_near_units = life.max_near_units.max(near);
            if late {
                life.late_turns_alive += 1;
                life.late_blocked_tile_turns += blocked;
                life.late_near_unit_turns += near;
            }
        }
    }
}
