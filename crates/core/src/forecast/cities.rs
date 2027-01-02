//! City/economy forecasts with current queues and positions held fixed. Pending orders,
//! movement, combat and other empires' production are deliberately not predicted.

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
/// `history`) empty. Exhaustively destructures `GameState` and `Player` so newly
/// added fields must be classified at compile time.
fn clone_for_city_forecast(state: &GameState) -> GameState {
    let GameState {
        dice_seed,
        wonders_discovered,
        barbarians,
        diplomacy,
        setup,
        turn,
        map,
        players,
        units,
        cities,
        next_unit_id,
        next_city_id,
        winner,
        finished,
        continued_after_victory,
        vp_holds,
        fought,
        era_firsts,
        market: _,
        market_trades: _,
        world_age,
        aircraft,
        air_recons: _,
        air_contacts: _,
        history: _,
        mission_edition,
        printing_press_start: _,
    } = state;
    let players = players
        .iter()
        .map(|p| {
            let crate::state::Player {
                id,
                name: _,
                faction,
                team,
                is_human,
                alive,
                gold,
                science_stored,
                science_conversion,
                researching,
                research_queue: _,
                research_goal,
                recursive_ai,
                techs,
                explored: _,
                tile_memory: _,
                observed_threats: _,
                failed_city_sites: _,
                ruins_explored,
                settlers_trained,
                military_purchases,
                science_history: _,
                power_history: _,
                provinces,
                missions,
                stopped_mission_chapter,
                mission_cities,
                faction_goal_done,
                hall_city,
                diwan_city,
                colonia_city,
                tomb_work,
                tomb_turns,
                tomb_city,
                hajj_turns,
                hajj_last_paid: _,
                free_techs_pending,
                free_techs_from,
                free_techs_captured,
                free_techs_pool,
                veterans_retired,
                stock,
                arriving,
                sell_above: _,
                buy_rules: _,
                cities_bought,
                wild_called_turn,
            } = p;
            crate::state::Player {
                id: *id,
                name: String::new(),
                faction: *faction,
                team: *team,
                is_human: *is_human,
                alive: *alive,
                gold: *gold,
                science_stored: *science_stored,
                science_conversion: *science_conversion,
                researching: *researching,
                research_queue: Vec::new(),
                research_goal: *research_goal,
                recursive_ai: *recursive_ai,
                techs: techs.clone(),
                explored: crate::bitset::BitSet::new(0),
                tile_memory: Vec::new(),
                observed_threats: Vec::new(),
                failed_city_sites: Default::default(),
                ruins_explored: *ruins_explored,
                settlers_trained: *settlers_trained,
                military_purchases: *military_purchases,
                science_history: Vec::new(),
                power_history: Vec::new(),
                provinces: provinces.clone(),
                missions: missions.clone(),
                stopped_mission_chapter: *stopped_mission_chapter,
                mission_cities: mission_cities.clone(),
                faction_goal_done: *faction_goal_done,
                hall_city: *hall_city,
                diwan_city: *diwan_city,
                colonia_city: *colonia_city,
                tomb_work: *tomb_work,
                tomb_turns: *tomb_turns,
                tomb_city: *tomb_city,
                hajj_turns: *hajj_turns,
                hajj_last_paid: Default::default(),
                free_techs_pending: *free_techs_pending,
                free_techs_from: *free_techs_from,
                free_techs_captured: *free_techs_captured,
                free_techs_pool: free_techs_pool.clone(),
                veterans_retired: *veterans_retired,
                stock: stock.clone(),
                arriving: arriving.clone(),
                sell_above: Default::default(),
                buy_rules: Default::default(),
                cities_bought: *cities_bought,
                wild_called_turn: *wild_called_turn,
            }
        })
        .collect();
    GameState {
        dice_seed: *dice_seed,
        wonders_discovered: wonders_discovered.clone(),
        barbarians: barbarians.clone(),
        diplomacy: diplomacy.clone(),
        setup: setup.clone(),
        turn: *turn,
        map: map.clone(),
        players,
        units: units.clone(),
        cities: cities.clone(),
        next_unit_id: *next_unit_id,
        next_city_id: *next_city_id,
        winner: *winner,
        finished: *finished,
        continued_after_victory: *continued_after_victory,
        vp_holds: vp_holds.clone(),
        fought: fought.clone(),
        era_firsts: era_firsts.clone(),
        market: Default::default(),
        market_trades: Vec::new(),
        world_age: *world_age,
        aircraft: aircraft.clone(),
        air_recons: Vec::new(),
        air_contacts: Default::default(),
        history: Default::default(),
        mission_edition: *mission_edition,
        printing_press_start: BTreeMap::new(),
    }
}

/// Forecast only the viewer's city completions. Neighbors of owned cities are visible, so
/// spawn checks do not reveal hidden units. Do not simulate other players' private queues.
pub(crate) fn forecast_cities(
    state: &GameState,
    me: PlayerId,
    income: &PlayerIncome,
    food: &BTreeMap<CityId, i32>,
) -> CityForecasts {
    forecast_cities_with_clone(state, me, income, food, clone_for_city_forecast)
}

fn forecast_cities_with_clone(
    state: &GameState,
    me: PlayerId,
    income: &PlayerIncome,
    food: &BTreeMap<CityId, i32>,
    clone_state: fn(&GameState) -> GameState,
) -> CityForecasts {
    // Most views need no copy. Reuse the actual growth/production rules on a slim private copy
    // only when a unit has enough production to complete during the next city phase.
    let mut owned_sim: Option<GameState> = None;
    let mut stalls = BTreeMap::new();
    let mut production_costs = BTreeMap::new();
    let mut completions = BTreeMap::new();
    let wonders = economy::map_wonders(state);
    let sent = crate::industry::seen_supply(state, me);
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
        if city.resistance > 0
            || !economy::can_produce(cur, city, item)
            || crate::stockpile::build_unpaid(cur, city, item)
        {
            continue;
        }
        let mut yields = economy::city_totals_with_wonders(state, city, &wonders);
        yields.production -= sent.get(&city.id).copied().unwrap_or(0);
        if city.production_stored + yields.production < cost {
            continue;
        }
        let sim = owned_sim.get_or_insert_with(|| clone_state(state));
        let mut events = Vec::new();
        let harvest = yields.food + food.get(&city.id).copied().unwrap_or_default();
        cities::grow(sim, city.id, harvest, &mut events);
        let grown = &sim.cities[&city.id];
        let required = economy::min_population(sim, me, item);
        if grown.population < required {
            stalls.insert(
                city.id,
                ProductionStall::Population {
                    required,
                    available: grown.population,
                },
            );
        } else if cities::spawn_tiles(sim, me, city.pos, unit).is_none() {
            stalls.insert(city.id, ProductionStall::SpawnBlocked);
        } else {
            let first = sim.next_unit_id;
            cities::produce(sim, city.id, yields.production, &mut events);
            completions.extend((first + 1..=sim.next_unit_id).map(|id| (UnitId(id), city.id)));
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
    use crate::{GameSetup, UnitKind, new_game};

    #[test]
    fn clone_for_city_forecast_preserves_city_and_bankruptcy_forecasts() {
        let mut setup = GameSetup::all_ai(42);
        setup.players.truncate(4);
        let mut state = new_game(&setup);
        crate::visibility::update_explored(&mut state);
        // Stage a completing unit and a VP hold so forecast_cities actually triggers the clone path.
        state.vp_holds.insert(crate::TeamId(2), 1);
        for city in state.cities.values_mut() {
            city.producing = Some(ProductionItem::Unit {
                unit: UnitKind::Spearman,
            });
            city.production_stored = 500;
        }
        for p in &mut state.players {
            p.gold = -1;
        }
        for p in &state.players {
            let income = economy::player_income(&state, p.id);
            let food = crate::food::forecast(&state, p.id);
            let slim =
                forecast_cities_with_clone(&state, p.id, &income, &food, clone_for_city_forecast);
            let full = forecast_cities_with_clone(&state, p.id, &income, &food, GameState::clone);
            assert_eq!(
                slim.bankruptcy, full.bankruptcy,
                "bankruptcy mismatch for {:?}",
                p.id
            );
            assert_eq!(slim.stalls, full.stalls, "stalls mismatch for {:?}", p.id);
            assert_eq!(
                slim.production_costs, full.production_costs,
                "production_costs mismatch for {:?}",
                p.id
            );
            assert_eq!(
                slim.military_units, full.military_units,
                "military_units mismatch for {:?}",
                p.id
            );
        }
    }
}
