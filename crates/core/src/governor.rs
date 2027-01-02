//! What a province's governor builds (#4107, #5371): buildings, tile improvements and repairs,
//! border Walls, then a standing project. Units, Walls upgrades, wonders and anything that needs a
//! strategic resource are the player's to order, so the governor never picks them. Every number is
//! the city's own real yield with the item built, from the same rules a player's city uses.

use crate::hex::Hex;
use crate::provinces::ProvinceFocus;
use crate::rules::cities::WALLS;
use crate::state::{City, GameState, Tile};
use crate::types::*;
use crate::{data, economy, improvements, resources};

/// A province city builds Walls when another living non-allied empire's known land lies within
/// this many hexes (#5371).
pub const WALLS_BORDER_RANGE: i32 = 4;

/// Unfocused worth of border Walls at Peace (100 Production): after Library, Market, Workshop and
/// Granary; before University, Bank, Mill and plain-land Farms once the city makes at least 8.
const PEACE_WALLS_WORTH: i32 = 11;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Priority {
    Normal,
    Repair,
    WarWalls,
}

/// Buildings that develop a city. Air Defence and the Agoge serve the army; the industrial
/// specialists (Munitions Works, Haber-Bosch Plant, Chip Fab) turn strategic resources into others.
/// Walls stay outside this list so AI empires can still order urgent or mission Walls directly.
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
            let allowed =
                develops(building) || (building == BuildingKind::Walls && !city.walls_complete());
            allowed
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

/// The closest living, non-allied rival whose remembered land (`tile_memory`) lies within
/// `WALLS_BORDER_RANGE` hexes of `city`, along with whether `city.owner` is at War with them.
/// Prefers an at-War neighbour, then nearest distance, then lowest `PlayerId`. Reads only stored
/// memory and public diplomacy, so unexplored land never leaks and previews match turn resolution.
pub fn border_neighbour(state: &GameState, city: &City) -> Option<(PlayerId, bool)> {
    let owner = state.player(city.owner);
    let mut best: Option<(bool, std::cmp::Reverse<i32>, std::cmp::Reverse<PlayerId>)> = None;
    for h in city.pos.within_iter(WALLS_BORDER_RANGE) {
        let Some(i) = state.map.index(h) else {
            continue;
        };
        let Some(other) = owner
            .tile_memory
            .get(i)
            .and_then(|m| m.as_ref())
            .and_then(|m| m.owner)
        else {
            continue;
        };
        if other.is_barbarian()
            || !state.player(other).alive
            || state.same_team(city.owner, other)
            || state.allied(city.owner, other)
        {
            continue;
        }
        let war = state.at_war(city.owner, other);
        let key = (
            war,
            std::cmp::Reverse(city.pos.distance(h)),
            std::cmp::Reverse(other),
        );
        if best.is_none_or(|b| key > b) {
            best = Some(key);
        }
    }
    best.map(|(war, _, std::cmp::Reverse(other))| (other, war))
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
#[cfg(test)]
pub(crate) fn building_gain(
    state: &GameState,
    city: &City,
    base: Yields,
    building: BuildingKind,
) -> Yields {
    let squatted = economy::denied_near(state, city);
    building_gain_with_tiles(state, city, base, building, &squatted, &[])
}

fn building_gain_with_tiles(
    state: &GameState,
    city: &City,
    base: Yields,
    building: BuildingKind,
    squatted: &[Hex],
    tile_overrides: &[(Hex, Tile)],
) -> Yields {
    let mut built = city.clone();
    economy::install_building(&mut built, building);
    economy::city_totals_squatted_with_tiles(state, &built, None, None, squatted, tile_overrides)
        - base
}

/// The Production a city puts into a governor-chosen non-project build each turn, including the
/// governor's boost, handicaps, and any share sent to Byzantium's capital (`capital_supply`).
pub(crate) fn governed_rate(
    state: &GameState,
    city: &City,
    squatted: &[Hex],
    tile_overrides: &[(Hex, Tile)],
) -> i32 {
    // Any non-project building triggers the governor's Production boost without project conversion.
    const DUMMY: ProductionItem = ProductionItem::Building {
        building: BuildingKind::Granary,
    };
    let mut c = city.clone();
    c.producing = Some(DUMMY);
    c.governor_pick = Some(DUMMY);
    let prod = economy::city_totals_squatted_with_tiles(
        state,
        &c,
        Some(DUMMY),
        None,
        squatted,
        tile_overrides,
    )
    .production;
    let sent = if crate::capital_supply::sends(state, city) {
        crate::capital_supply::half(prod)
    } else {
        0
    };
    (prod - sent).max(1)
}

fn worth(w: Yields, y: Yields) -> i32 {
    w.food * y.food + w.production * y.production + w.gold * y.gold + w.science * y.science
}

struct Candidate {
    item: ProductionItem,
    priority: Priority,
    worth: i32,
    need: i32,
    rate_after: i32,
}

impl Candidate {
    fn score_key(&self) -> (Priority, i32, std::cmp::Reverse<ProductionItem>) {
        (
            self.priority,
            self.worth * 10_000 / self.need,
            std::cmp::Reverse(self.item),
        )
    }
}

/// The city's next build under `focus`, leaving out `except` (the one under way). None only when
/// the city can start nothing at all.
pub(crate) fn choose(
    state: &GameState,
    city: &City,
    focus: ProvinceFocus,
    except: Option<ProductionItem>,
) -> Option<ProductionItem> {
    choose_with_tiles(state, city, focus, except, &[])
}

/// What the governor will build after `city.producing` completes, counting the active building or
/// tile improvement as finished so the preview uses the resulting yields and build rate.
pub(crate) fn choose_next(
    state: &GameState,
    city: &City,
    focus: ProvinceFocus,
) -> Option<ProductionItem> {
    match city.producing {
        Some(ProductionItem::Building { building }) => {
            let mut after = city.clone();
            economy::install_building(&mut after, building);
            choose_with_tiles(state, &after, focus, city.producing, &[])
        }
        Some(ProductionItem::Improvement { tile, improvement }) => {
            if let Some(done) = improvements::completed_tile(state, tile, improvement) {
                choose_with_tiles(state, city, focus, city.producing, &[(tile, done)])
            } else {
                choose_with_tiles(state, city, focus, city.producing, &[])
            }
        }
        other => choose_with_tiles(state, city, focus, other, &[]),
    }
}

fn choose_with_tiles(
    state: &GameState,
    city: &City,
    focus: ProvinceFocus,
    except: Option<ProductionItem>,
    tile_overrides: &[(Hex, Tile)],
) -> Option<ProductionItem> {
    if !at_work(state, city) {
        return None;
    }
    let owner = state.player(city.owner);
    let rules = state.setup.rule_experiments;
    let nile = owner.faction == Faction::Egypt && rules.egypt_nile();
    let squatted = economy::denied_near(state, city);
    let base = economy::city_totals_squatted_with_tiles(
        state,
        city,
        None,
        None,
        &squatted,
        tile_overrides,
    );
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

    let rate = governed_rate(state, city, &squatted, tile_overrides);
    let border = border_neighbour(state, city);
    let knows = |t: TechId| owner.techs.contains(&t);
    let mut candidates = Vec::new();

    for building in BuildingKind::ALL {
        let item = ProductionItem::Building { building };
        if Some(item) == except || !may_pick(state, city, item) || !can_start(state, city, item) {
            continue;
        }
        let (priority, item_worth, rate_after) = if building == BuildingKind::Walls {
            let Some((_, at_war)) = border else {
                continue;
            };
            let priority = if at_war {
                Priority::WarWalls
            } else {
                Priority::Normal
            };
            (priority, PEACE_WALLS_WORTH, rate)
        } else {
            let gain =
                building_gain_with_tiles(state, city, base, building, &squatted, tile_overrides);
            // Roadworks also bring roads, trade and supply.
            let roads = i32::from(building == BuildingKind::Roadworks) * 8;
            let rate_after = if !nile && gain.production > 0 {
                let mut built = city.clone();
                economy::install_building(&mut built, building);
                governed_rate(state, &built, &squatted, tile_overrides)
            } else {
                rate
            };
            (Priority::Normal, worth(w, gain) + roads, rate_after)
        };
        let cost = economy::city_production_cost(state, city, item);
        let need = (cost - city.banked(item).max(0)).max(1);
        let turns = (need + rate - 1) / rate;
        if item_worth > 0 && turns < left {
            candidates.push(Candidate {
                item,
                priority,
                worth: item_worth,
                need,
                rate_after,
            });
        }
    }

    for item in improvements::candidates(state, city) {
        if Some(item) == except || !can_start(state, city, item) {
            continue;
        }
        let ProductionItem::Improvement { improvement, tile } = item else {
            continue;
        };
        if tile_overrides.iter().any(|(h, _)| *h == tile) {
            continue;
        }
        let Some(done) = improvements::completed_tile(state, tile, improvement) else {
            continue;
        };
        let resource = state
            .map
            .get(tile)
            .and_then(|t| t.resource)
            .filter(|r| resources::known(rules, *r, knows))
            .filter(|r| improvements::kind_for(*r) == improvement);
        // Real city yield gain with the completed tile (respects CITY_MIN_PRODUCTION, reach,
        // Egypt Nile, Inca Mit'a, India corruption, and replacing an existing terrain improvement).
        let mut with_done = Vec::with_capacity(tile_overrides.len() + 1);
        with_done.extend_from_slice(tile_overrides);
        with_done.push((tile, done));
        let after_base = economy::city_totals_squatted_with_tiles(
            state, city, None, None, &squatted, &with_done,
        );
        let mut gain = after_base - base;
        if nile {
            gain.production = 0;
        }
        if data::no_gold_rules(rules.faction_rules_off, owner.faction) {
            gain.gold = 0;
        }
        // A deposit supplies the whole empire, whatever its tile yields.
        let deposit = i32::from(resource.is_some_and(resources::is_strategic)) * 24;
        let item_worth = worth(w, gain) + deposit;
        let repair = improvements::is_repair_kind(state, tile, improvement);
        let cost = economy::city_production_cost(state, city, item);
        let need = (cost - city.banked(item).max(0)).max(1);
        let turns = (need + rate - 1) / rate;
        if item_worth > 0 && turns < left {
            let rate_after = if !nile && gain.production > 0 {
                governed_rate(state, city, &squatted, &with_done)
            } else {
                rate
            };
            candidates.push(Candidate {
                item,
                priority: if repair {
                    Priority::Repair
                } else {
                    Priority::Normal
                },
                worth: item_worth,
                need,
                rate_after,
            });
        }
    }

    let Some(target) = candidates.iter().max_by_key(|c| c.score_key()) else {
        return project();
    };

    // Free-acceleration lookahead: if building a Production booster first finishes `target` on the
    // same turn or earlier, build the booster first. Skipped for Egypt (Food-based building rates)
    // and for Walls while under attack (unfinished Walls absorb hits each turn).
    let under_attack_walls =
        target.item == WALLS && crate::rules::cities::walls_work_blocked(state, city);
    if !nile && !under_attack_walls {
        let turns_direct = (target.need + rate - 1) / rate;
        if let Some(booster) = candidates
            .iter()
            .filter(|b| b.item != target.item && b.rate_after > rate)
            .filter_map(|b| {
                let turns_seq =
                    (b.need + rate - 1) / rate + (target.need + b.rate_after - 1) / b.rate_after;
                (turns_seq <= turns_direct).then_some((
                    std::cmp::Reverse(turns_seq),
                    b.rate_after,
                    b.score_key(),
                    b.item,
                ))
            })
            .max()
        {
            return Some(booster.3);
        }
    }

    Some(target.item)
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
