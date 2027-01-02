//! What a province's governor builds (#4107): buildings, tile improvements and repairs, then a
//! standing project. Units, Walls, wonders and anything that needs a strategic resource are the
//! player's to order, so the governor never picks them. Every number is the city's own real yield
//! with the item built, from the same rules a player's city uses.

use crate::provinces::ProvinceFocus;
use crate::state::{City, GameState};
use crate::types::*;
use crate::{data, economy, improvements, resources};

/// Buildings that develop a city. Air Defence and the Agoge serve the army; the industrial
/// specialists (Munitions Works, Haber-Bosch Plant, Chip Fab) turn strategic resources into others.
pub fn develops(building: BuildingKind) -> bool {
    use BuildingKind::*;
    matches!(
        building,
        Granary
            | Mill
            | Supermarket
            | Workshop
            | Factory
            | Market
            | Bank
            | StockExchange
            | Library
            | University
            | ResearchLab
            | Roadworks
    )
}

/// Whether the governor may pick `item` in `city` at all.
pub fn may_pick(state: &GameState, city: &City, item: ProductionItem) -> bool {
    match item {
        ProductionItem::Building { building } => {
            develops(building)
                && resources::building_need_in(
                    state.setup.rule_experiments,
                    state.player(city.owner),
                    building,
                )
                .is_none()
        }
        ProductionItem::Improvement { .. } | ProductionItem::Project { .. } => true,
        ProductionItem::Unit { .. } | ProductionItem::Wonder { .. } => false,
    }
}

/// Whether the city can be developed now.
pub(crate) fn at_work(state: &GameState, city: &City) -> bool {
    city.resistance == 0
        && !city.razing
        && crate::rules::occupation::city_freeze(state, city).is_none()
        && !state.player(city.owner).tomb_work
}

/// Whether `city` can start `item` now, on land no enemy stands on, to some effect.
pub(crate) fn can_start(state: &GameState, city: &City, item: ProductionItem) -> bool {
    if economy::production_blocker(state, city, item, true).is_some()
        || crate::stockpile::start_check::<economy::Blocked>(state, city, item).is_some()
    {
        return false;
    }
    let ProductionItem::Improvement { tile, .. } = item else {
        return true;
    };
    !improvements::gives_nothing(state, city.owner, item)
        && !resources::tile_occupied_by_enemy(state, city.owner, tile)
}

/// What one more of each yield is worth to this city under `focus`.
fn weights(focus: ProvinceFocus, surplus: i32, production: i32, nile: bool) -> Yields {
    // A starving city feeds itself first, whatever the focus.
    let mut w = Yields::new(
        if surplus < 0 {
            30
        } else if surplus < 3 {
            6
        } else {
            3
        },
        if production < 8 { 6 } else { 4 },
        4,
        4,
    );
    if nile {
        // Surplus Food is what an Egyptian city builds with.
        w.food = w.food.max(6);
    }
    match focus {
        ProvinceFocus::Balanced => {}
        ProvinceFocus::Food => w.food *= 3,
        ProvinceFocus::Industry => w.production *= 3,
        ProvinceFocus::Gold => w.gold *= 3,
        ProvinceFocus::Science => w.science *= 3,
    }
    w
}

/// What `building` adds to the city's `base` yields. An upgrade replaces the tier below it.
pub(crate) fn building_gain(
    state: &GameState,
    city: &City,
    base: Yields,
    building: BuildingKind,
) -> Yields {
    let mut built = city.clone();
    economy::install_building(&mut built, building);
    economy::city_yield_totals(state, &built, None, None) - base
}

fn worth(w: Yields, y: Yields) -> i32 {
    w.food * y.food + w.production * y.production + w.gold * y.gold + w.science * y.science
}

/// The city's next build under `focus`, leaving out `except` (the one under way). None only when
/// the city can start nothing at all.
pub(crate) fn choose(
    state: &GameState,
    city: &City,
    focus: ProvinceFocus,
    except: Option<ProductionItem>,
) -> Option<ProductionItem> {
    if !at_work(state, city) {
        return None;
    }
    let owner = state.player(city.owner);
    let rules = state.setup.rule_experiments;
    let nile = owner.faction == Faction::Egypt && rules.egypt_nile();
    let base = economy::city_yield_totals(state, city, None, None);
    let surplus = base.food - data::FOOD_PER_POP * city.population;
    let w = weights(focus, surplus, base.production, nile);
    let left = state
        .setup
        .turn_limit
        .unwrap_or(data::DEFAULT_TURN_LIMIT)
        .saturating_sub(state.turn) as i32;
    let project = || project(state, city, focus, surplus);
    // Egypt grows only on a Grow project and builds only from surplus Food, so a small city grows
    // first and one without a surplus can't build.
    if nile && (surplus <= 0 || city.population < 3) {
        return project();
    }

    // What is left for its own builds (`capital_supply`).
    let sent = if crate::capital_supply::sends(state, city) {
        crate::capital_supply::half(base.production)
    } else {
        0
    };
    let rate = (base.production - sent).max(1);
    let buildings = BuildingKind::ALL
        .into_iter()
        .map(|building| ProductionItem::Building { building })
        .filter(|item| Some(*item) != except && may_pick(state, city, *item))
        .filter(|item| can_start(state, city, *item))
        .map(|item| {
            let ProductionItem::Building { building } = item else {
                unreachable!("buildings only");
            };
            let gain = building_gain(state, city, base, building);
            // Roadworks also bring roads, trade and supply.
            let roads = i32::from(building == BuildingKind::Roadworks) * 8;
            (item, worth(w, gain) + roads, false)
        });
    let knows = |t: TechId| owner.techs.contains(&t);
    let tiles = improvements::candidates(state, city)
        .into_iter()
        .filter(|item| Some(*item) != except && can_start(state, city, *item))
        .filter_map(|item| {
            let ProductionItem::Improvement { improvement, tile } = item else {
                return None;
            };
            let resource = state
                .map
                .get(tile)?
                .resource
                .filter(|r| resources::known(rules, *r, knows))
                .filter(|r| improvements::kind_for(*r) == improvement);
            let mut gain = Yields::ZERO;
            if tile.distance(city.pos) <= crate::capital_supply::reach_of(state, city) {
                gain = match resource {
                    Some(r) => improvements::resource_yields(rules, r, knows),
                    None => improvements::terrain_yields(improvement, knows),
                };
                if nile {
                    gain.production = 0;
                }
                if data::no_gold_rules(rules.faction_rules_off, owner.faction) {
                    gain.gold = 0;
                }
            }
            // A deposit supplies the whole empire, whatever its tile yields.
            let deposit = i32::from(resource.is_some_and(resources::is_strategic)) * 24;
            let repair = improvements::is_repair_kind(state, tile, improvement);
            Some((item, worth(w, gain) + deposit, repair))
        });
    buildings
        .chain(tiles)
        .filter_map(|(item, worth, repair)| {
            let cost = economy::city_production_cost(state, city, item);
            let need = (cost - city.banked(item).max(0)).max(1);
            // Nothing that finishes as the game ends.
            let turns = (need + rate - 1) / rate;
            (worth > 0 && turns < left).then(|| {
                // Repairs first, then the best return on Production; ties go to the lower item.
                (repair, worth * 10_000 / need, std::cmp::Reverse(item))
            })
        })
        .max()
        .map(|(_, _, item)| item.0)
        .or_else(project)
}

/// The project a developed city runs: its focus's own, or Gold. Where a people lacks one, the next
/// it can run.
fn project(
    state: &GameState,
    city: &City,
    focus: ProvinceFocus,
    surplus: i32,
) -> Option<ProductionItem> {
    use IndustryProject::*;
    let owner = state.player(city.owner);
    let nile = owner.faction == Faction::Egypt && state.setup.rule_experiments.egypt_nile();
    let food = if nile { Grow } else { Food };
    let grow_first = surplus < 0 || (nile && city.population < 8);
    let first = match focus {
        ProvinceFocus::Food => food,
        ProvinceFocus::Science if !grow_first => Science,
        _ if grow_first => food,
        _ => Gold,
    };
    [first, Gold, food, Science]
        .into_iter()
        .map(|project| ProductionItem::Project { project })
        .find(|item| can_start(state, city, *item))
}
