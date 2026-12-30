//! Read-only record of every empire's stockpiles (#4200): what it held, what it had used and how
//! many deals it had signed at each listed turn. It never touches orders, RNG, saves or hashes.

use legatum_core::experiments::RuleExperiments;
use legatum_core::industry::{self, SupplyKind};
use legatum_core::kind_set::KindSet;
use legatum_core::{
    Event, GameState, PlayerId, Resource, TeamId, TechId, UnitId, UnitKind, stockpile,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// A row is taken every this many turns.
pub const EVERY: u32 = 50;

/// One empire at a listed turn. Counts run from the start of the game.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StockRow {
    pub held: BTreeMap<SupplyKind, i32>,
    /// Of `held`, what builds in progress have set aside.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub set_aside: BTreeMap<SupplyKind, i32>,
    /// The change at the end of the next turn as things stand.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub income: BTreeMap<SupplyKind, i32>,
    /// Uses paid for (`stockpile::COST` each): finished items, upgrades and Siege.
    pub used: BTreeMap<SupplyKind, u32>,
    /// Accepted deals that moved Gold, Food or materials, and the part that moved materials.
    pub deals: u32,
    pub material_deals: u32,
    /// Cities that can't start something they otherwise could, by the material they lack.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub short_cities: BTreeMap<SupplyKind, i32>,
    /// The most units it has upgraded in one turn.
    #[serde(default)]
    pub most_upgrades: u32,
}

/// The collector: running counts, and what the last turn's end showed of each empire (an event
/// does not say which unit was upgraded, or what its owner knows).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Observer {
    rules: RuleExperiments,
    teams: BTreeMap<u8, TeamId>,
    techs: BTreeMap<u8, KindSet<TechId>>,
    kinds: BTreeMap<UnitId, UnitKind>,
    used: BTreeMap<u8, BTreeMap<SupplyKind, u32>>,
    deals: BTreeMap<u8, [u32; 2]>,
    /// Per seat, the turn of its last upgrade, how many it made then, and the most in one turn.
    upgrades: BTreeMap<u8, (u32, u32, u32)>,
    /// Per seat, the first turn it used each raw resource (`Resource::STRATEGIC` order).
    pub first_use: BTreeMap<u8, [Option<u32>; 5]>,
    rows: BTreeMap<u8, BTreeMap<u32, StockRow>>,
}

impl Observer {
    fn remember(&mut self, state: &GameState) {
        self.rules = state.setup.rule_experiments;
        self.teams = state.players.iter().map(|p| (p.id.0, p.team)).collect();
        self.techs = state
            .players
            .iter()
            .map(|p| (p.id.0, p.techs.clone()))
            .collect();
        self.kinds = (state.units.values().map(|u| (u.id, u.kind)))
            .chain(state.aircraft.iter().map(|a| (a.id, a.kind)))
            .collect();
    }

    pub fn observe_initial(&mut self, state: &GameState) {
        self.remember(state);
    }

    pub fn observe_event(&mut self, turn: u32, event: &Event) {
        let (owner, kinds) = match event {
            // A purchase reports its own completion too, so each item counts once.
            Event::ProductionCompleted { owner, item, .. } => {
                let techs = self.techs.get(&owner.0).cloned().unwrap_or_default();
                (
                    owner,
                    industry::item_supply_kinds(self.rules, &techs, *item),
                )
            }
            Event::UnitUpgraded {
                owner, unit, to, ..
            } => {
                let (last, count, most) = self.upgrades.entry(owner.0).or_default();
                *count = if *last == turn { *count + 1 } else { 1 };
                *last = turn;
                *most = (*most).max(*count);
                let from = self.kinds.insert(*unit, *to).unwrap_or(*to);
                (owner, industry::upgrade_supply_needs(self.rules, from, *to))
            }
            Event::SiegeBought { owner, .. } => (
                owner,
                industry::siege_supply_kind(self.rules)
                    .into_iter()
                    .collect(),
            ),
            Event::ProposalAccepted { proposal, .. } => {
                let materials = !proposal.resources.is_empty();
                if materials
                    || proposal.gold != 0
                    || proposal.gold_per_turn != 0
                    || proposal.food_per_turn != 0
                {
                    for (&seat, &team) in &self.teams {
                        if team == proposal.from || team == proposal.to {
                            let count = self.deals.entry(seat).or_default();
                            count[0] += 1;
                            count[1] += u32::from(materials);
                        }
                    }
                }
                return;
            }
            _ => return,
        };
        for kind in kinds {
            *self
                .used
                .entry(owner.0)
                .or_default()
                .entry(kind)
                .or_default() += 1;
            if let Some(i) = Resource::STRATEGIC
                .iter()
                .position(|&r| Some(r) == kind.as_resource())
            {
                self.first_use.entry(owner.0).or_default()[i].get_or_insert(turn);
            }
        }
    }

    pub fn observe_resolved_turn(&mut self, turn: u32, state: &GameState) {
        self.remember(state);
        if !turn.is_multiple_of(EVERY) {
            return;
        }
        for p in state.players.iter().filter(|p| p.alive) {
            let views = stockpile::views(state, p.id);
            let column = |of: &dyn Fn(&stockpile::StockpileView) -> i32| {
                (views.iter().map(|v| (v.kind, of(v))))
                    .filter(|&(_, n)| n != 0)
                    .collect::<BTreeMap<_, _>>()
            };
            let [deals, material_deals] = self.deals.get(&p.id.0).copied().unwrap_or_default();
            let row = StockRow {
                held: column(&|v| v.held),
                set_aside: column(&|v| v.set_aside),
                income: column(&|v| v.income.total),
                used: self.used.get(&p.id.0).cloned().unwrap_or_default(),
                deals,
                material_deals,
                short_cities: short_cities(state, p.id),
                most_upgrades: self.upgrades.get(&p.id.0).map_or(0, |u| u.2),
            };
            self.rows.entry(p.id.0).or_default().insert(turn, row);
        }
    }

    pub fn finish(&self) -> BTreeMap<u8, BTreeMap<u32, StockRow>> {
        self.rows.clone()
    }
}

fn short_cities(state: &GameState, seat: PlayerId) -> BTreeMap<SupplyKind, i32> {
    let (rules, techs) = (state.setup.rule_experiments, &state.player(seat).techs);
    let view = legatum_core::player_view(state, seat);
    let mut cities = BTreeMap::new();
    for d in view.cities.iter().filter_map(|c| c.detail.as_ref()) {
        let short: BTreeSet<SupplyKind> = d
            .options
            .iter()
            .filter(|o| o.resource_blocker.is_some())
            .flat_map(|o| {
                let mut kinds = industry::item_supply_kinds(rules, techs, o.item);
                kinds.extend(stockpile::works_inputs(rules, techs, o.item));
                kinds
            })
            .filter(|&kind| stockpile::affordable(state, seat, kind, None) == 0)
            .collect();
        for kind in short {
            *cities.entry(kind).or_default() += 1;
        }
    }
    cities
}

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_core::{CityId, ProductionItem};

    #[test]
    fn a_row_holds_the_stock_and_counts_each_use_once() {
        let mut state = legatum_core::new_game(&legatum_core::GameSetup::all_ai(1));
        state.setup.rule_experiments.industry = false;
        let seat = PlayerId(0);
        state.player_mut(seat).stock.insert(SupplyKind::Iron, 34);
        let unit = *state.units.keys().next().unwrap();
        state.units.get_mut(&unit).unwrap().kind = UnitKind::Spearman;
        let mut o = Observer::default();
        o.observe_initial(&state);
        let item = ProductionItem::Unit {
            unit: UnitKind::Pikeman,
        };
        o.observe_event(
            40,
            &Event::ItemBought {
                city: CityId(1),
                owner: seat,
                item,
                gold: 100,
            },
        );
        o.observe_event(
            40,
            &Event::ProductionCompleted {
                city: CityId(1),
                owner: seat,
                item,
            },
        );
        o.observe_event(
            41,
            &Event::UnitUpgraded {
                unit,
                owner: seat,
                to: UnitKind::Pikeman,
                gold: 50,
            },
        );
        o.observe_resolved_turn(EVERY - 1, &state);
        assert!(o.finish().is_empty());
        o.observe_resolved_turn(EVERY, &state);
        let row = &o.finish()[&0][&EVERY];
        assert_eq!(row.held[&SupplyKind::Iron], 34);
        assert_eq!(row.used, BTreeMap::from([(SupplyKind::Iron, 2)]));
        assert_eq!(row.most_upgrades, 1);
        assert_eq!(o.first_use[&0][0], Some(40));
    }

    #[test]
    fn a_city_without_iron_for_a_pikeman_counts_as_short() {
        let mut state = legatum_core::new_game(&legatum_core::GameSetup::all_ai(1));
        state.setup.rule_experiments.industry = false;
        let seat = PlayerId(0);
        for tech in TechId::ALL {
            state.player_mut(seat).techs.insert(tech);
        }
        assert_eq!(short_cities(&state, seat).get(&SupplyKind::Iron), Some(&1));
        for kind in Resource::STRATEGIC
            .into_iter()
            .filter_map(SupplyKind::from_resource)
        {
            state.player_mut(seat).stock.insert(kind, 10);
        }
        assert_eq!(short_cities(&state, seat), BTreeMap::new());
    }
}
