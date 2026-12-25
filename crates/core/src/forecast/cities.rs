//! City/economy forecasts with current queues and positions held fixed. Pending orders,
//! movement, combat and other empires' production are deliberately not predicted.

use crate::data;
use crate::economy::{self, PlayerIncome};
use crate::hex::Hex;
use crate::rules::cities;
use crate::state::GameState;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum ProductionStall {
    Population { required: i32, available: i32 },
    SpawnBlocked,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisbandForecast {
    /// None for a unit completing next turn: its future id is not yet known.
    pub unit: Option<UnitId>,
    pub kind: UnitKind,
    pub pos: Hex,
    /// The producing city, only for a unit completing next turn.
    pub city: Option<CityId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankruptcyForecast {
    /// Treasury plus city income minus upkeep, before the bankruptcy reset to zero.
    pub gold: Breakdown,
    pub disband: Option<DisbandForecast>,
}

pub(crate) struct CityForecasts {
    pub bankruptcy: Option<BankruptcyForecast>,
    pub stalls: BTreeMap<CityId, ProductionStall>,
    /// Current builds priced after earlier cities' projected completions, in resolution order.
    pub production_costs: BTreeMap<CityId, i32>,
    /// Upkeep-paying land units after this turn's completions (used to preview a new build).
    pub military_units: i32,
}

/// Slim `GameState` copy for `forecast_cities`: keeps every field read by `cities::grow`,
/// `cities::spawn_tile`, `cities::produce`, `economy::upkeep*`, and `cities::bankruptcy_victim`,
/// while leaving multi-megabyte fog/history buffers (`tile_memory`, `explored`, `observed_threats`,
/// `campaigns`, `history`) empty.
fn clone_for_city_forecast(state: &GameState) -> GameState {
    let players = state
        .players
        .iter()
        .map(|p| crate::state::Player {
            id: p.id,
            name: String::new(),
            faction: p.faction,
            team: p.team,
            is_human: p.is_human,
            alive: p.alive,
            gold: p.gold,
            science_stored: p.science_stored,
            science_conversion: p.science_conversion,
            researching: p.researching,
            research_queue: Vec::new(),
            research_goal: p.research_goal,
            techs: p.techs.clone(),
            explored: crate::bitset::BitSet::new(0),
            tile_memory: Vec::new(),
            observed_threats: Vec::new(),
            failed_city_sites: Default::default(),
            campaigns: Default::default(),
            ruins_explored: p.ruins_explored,
            settlers_trained: p.settlers_trained,
            military_purchases: p.military_purchases,
            science_history: Vec::new(),
            power_history: Vec::new(),
            decadence_percent: p.decadence_percent,
            fight: p.fight,
            eras: p.eras.clone(),
            great_work_completed: p.great_work_completed,
            great_work_holder: p.great_work_holder,
            faction_goal_done: p.faction_goal_done,
            faction_goal_reached_before: p.faction_goal_reached_before,
            goal_holder: p.goal_holder,
            hall_city: p.hall_city,
            diwan_city: p.diwan_city,
            colonia_city: p.colonia_city,
            tomb_work: p.tomb_work,
            tomb_turns: p.tomb_turns,
            tomb_city: p.tomb_city,
            scorched_earth_used: p.scorched_earth_used,
            free_techs_pending: p.free_techs_pending,
            free_techs_from: p.free_techs_from,
            free_techs_captured: p.free_techs_captured,
            free_techs_pool: p.free_techs_pool.clone(),
            veterans_retired: p.veterans_retired,
            sakoku_turns: p.sakoku_turns,
            goal_rule: p.goal_rule,
            supply: p.supply.clone(),
            treatise: p.treatise,
            food_tribute: p.food_tribute,
            levy: p.levy.clone(),
            cities_bought: p.cities_bought,
            wild_called_turn: p.wild_called_turn,
        })
        .collect();
    GameState {
        dice_seed: state.dice_seed,
        wonders_discovered: state.wonders_discovered.clone(),
        barbarians: state.barbarians.clone(),
        diplomacy: state.diplomacy.clone(),
        setup: state.setup.clone(),
        turn: state.turn,
        map: state.map.clone(),
        players,
        units: state.units.clone(),
        cities: state.cities.clone(),
        next_unit_id: state.next_unit_id,
        next_city_id: state.next_city_id,
        winner: state.winner,
        finished: state.finished,
        continued_after_victory: state.continued_after_victory,
        vp_holds: Default::default(),
        era_firsts: state.era_firsts.clone(),
        aircraft: state.aircraft.clone(),
        air_recons: Vec::new(),
        air_contacts: Default::default(),
        history: Default::default(),
    }
}

/// Forecast only the viewer's city completions. Neighbors of owned cities are visible, so
/// spawn checks do not reveal hidden units. Do not simulate other players' private queues.
pub(crate) fn forecast_cities(
    state: &GameState,
    me: PlayerId,
    income: &PlayerIncome,
) -> CityForecasts {
    // Most views need no copy. Reuse the actual growth/production rules on a slim private copy
    // only when a unit has enough production to complete during the next city phase.
    let mut owned_sim: Option<GameState> = None;
    let mut stalls = BTreeMap::new();
    let mut production_costs = BTreeMap::new();
    let mut completions = BTreeMap::new();
    let wonders = economy::map_wonders(state);
    for city in state.cities_of(me) {
        let Some(item) = city.producing else {
            continue;
        };
        let cur: &GameState = owned_sim.as_ref().unwrap_or(state);
        let cost = economy::city_production_cost(cur, city, item);
        production_costs.insert(city.id, cost);
        let ProductionItem::Unit { unit } = item else {
            continue;
        };
        if city.resistance > 0 || !economy::can_produce(cur, city, item) {
            continue;
        }
        let yields = economy::city_totals_with_wonders(state, city, &wonders);
        if city.production_stored + yields.production < cost {
            continue;
        }
        let sim = owned_sim.get_or_insert_with(|| clone_for_city_forecast(state));
        let mut events = Vec::new();
        cities::grow(sim, city.id, yields.food, &mut events);
        let grown = &sim.cities[&city.id];
        if economy::consumes_population(sim, me, item) && grown.population < data::SETTLER_MIN_POP {
            stalls.insert(
                city.id,
                ProductionStall::Population {
                    required: data::SETTLER_MIN_POP,
                    available: grown.population,
                },
            );
        } else if cities::spawn_tile(sim, me, city.pos, unit).is_none() {
            stalls.insert(city.id, ProductionStall::SpawnBlocked);
        } else {
            cities::produce(sim, city.id, yields.production, &mut events);
            completions.insert(UnitId(sim.next_unit_id), city.id);
        }
    }

    let projected: &GameState = owned_sim.as_ref().unwrap_or(state);
    let military_units = economy::upkeep_unit_count(projected, me) as i32;

    let mut gold = Breakdown::default();
    gold.add("Treasury", state.player(me).gold);
    for (label, value) in &income.gold.parts {
        gold.add(label.clone(), *value);
    }
    gold.add(
        "Upkeep of completing units",
        income.upkeep - economy::upkeep(projected, me),
    );
    let bankruptcy = (state.player(me).alive && gold.total < 0).then(|| BankruptcyForecast {
        gold,
        disband: cities::bankruptcy_victim(projected, me).map(|id| {
            let u = &projected.units[&id];
            let city = completions.get(&id).copied();
            DisbandForecast {
                unit: city.is_none().then_some(id),
                kind: u.kind,
                pos: u.pos,
                city,
            }
        }),
    });
    CityForecasts {
        bankruptcy,
        stalls,
        production_costs,
        military_units,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GameSetup, new_game};

    #[test]
    fn clone_for_city_forecast_preserves_city_and_bankruptcy_forecasts() {
        let mut setup = GameSetup::all_ai(42);
        setup.players.truncate(4);
        let mut state = new_game(&setup);
        crate::visibility::update_explored(&mut state);
        for p in &state.players {
            let income = economy::player_income(&state, p.id);
            let full = state.clone();
            let slim = clone_for_city_forecast(&state);
            let a = forecast_cities(&slim, p.id, &income);
            let b = forecast_cities(&full, p.id, &income);
            assert_eq!(
                a.bankruptcy, b.bankruptcy,
                "bankruptcy mismatch for {:?}",
                p.id
            );
            assert_eq!(a.stalls, b.stalls, "stalls mismatch for {:?}", p.id);
            assert_eq!(
                a.production_costs, b.production_costs,
                "production_costs mismatch for {:?}",
                p.id
            );
            assert_eq!(
                a.military_units, b.military_units,
                "military_units mismatch for {:?}",
                p.id
            );
        }
    }
}
