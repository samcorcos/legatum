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
    if economy::production_check::<economy::Blocked>(state, city, item, true).is_some()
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
    let mut built = city.clone();
    economy::install_building(&mut built, building);
    economy::city_totals_squatted_with_tiles(state, &built, None, None, &squatted, &[]) - base
}

/// Any non-project building triggers the governor's Production boost without project conversion.
const GOVERNED_DUMMY: ProductionItem = ProductionItem::Building {
    building: BuildingKind::Granary,
};

/// The Production a city puts into a governor-chosen non-project build each turn, including the
/// governor's boost, handicaps, and any share sent to Byzantium's capital (`capital_supply`).
#[cfg(test)]
pub(crate) fn governed_rate(
    state: &GameState,
    city: &City,
    squatted: &[Hex],
    tile_overrides: &[(Hex, Tile)],
) -> i32 {
    let mut c = city.clone();
    c.producing = Some(GOVERNED_DUMMY);
    c.governor_pick = Some(GOVERNED_DUMMY);
    let prod = economy::city_totals_squatted_with_tiles(
        state,
        &c,
        Some(GOVERNED_DUMMY),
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
#[cfg(test)]
pub(crate) fn choose(
    state: &GameState,
    city: &City,
    focus: ProvinceFocus,
    except: Option<ProductionItem>,
) -> Option<ProductionItem> {
    let squatted = economy::denied_near(state, city);
    choose_cached(state, city, focus, except, &squatted, None)
}

/// [`choose`] reusing pre-collected `denied_near` tiles and optional map wonders.
pub(crate) fn choose_cached(
    state: &GameState,
    city: &City,
    focus: ProvinceFocus,
    except: Option<ProductionItem>,
    squatted: &[Hex],
    wonders: Option<&[(usize, crate::wonders::Wonder)]>,
) -> Option<ProductionItem> {
    choose_with_tiles(state, city, focus, except, &[], squatted, wonders)
}

/// What the governor will build after `city.producing` completes, counting the active building or
/// tile improvement as finished so the preview uses the resulting yields and build rate.
#[cfg(test)]
pub(crate) fn choose_next(
    state: &GameState,
    city: &City,
    focus: ProvinceFocus,
) -> Option<ProductionItem> {
    let squatted = economy::denied_near(state, city);
    choose_next_cached(state, city, focus, &squatted, None)
}

/// [`choose_next`] reusing pre-collected `denied_near` tiles and optional map wonders.
pub(crate) fn choose_next_cached(
    state: &GameState,
    city: &City,
    focus: ProvinceFocus,
    squatted: &[Hex],
    wonders: Option<&[(usize, crate::wonders::Wonder)]>,
) -> Option<ProductionItem> {
    match city.producing {
        Some(ProductionItem::Building { building }) => {
            let mut after = city.clone();
            economy::install_building(&mut after, building);
            choose_with_tiles(state, &after, focus, city.producing, &[], squatted, wonders)
        }
        Some(ProductionItem::Improvement { tile, improvement }) => {
            if let Some(done) = improvements::completed_tile(state, tile, improvement) {
                choose_with_tiles(
                    state,
                    city,
                    focus,
                    city.producing,
                    &[(tile, done)],
                    squatted,
                    wonders,
                )
            } else {
                choose_with_tiles(state, city, focus, city.producing, &[], squatted, wonders)
            }
        }
        other => choose_with_tiles(state, city, focus, other, &[], squatted, wonders),
    }
}

fn choose_with_tiles(
    state: &GameState,
    city: &City,
    focus: ProvinceFocus,
    except: Option<ProductionItem>,
    tile_overrides: &[(Hex, Tile)],
    squatted: &[Hex],
    wonders: Option<&[(usize, crate::wonders::Wonder)]>,
) -> Option<ProductionItem> {
    if !at_work(state, city) {
        return None;
    }
    let owner = state.player(city.owner);
    let rules = state.setup.rule_experiments;
    let nile = owner.faction == Faction::Egypt && rules.egypt_nile();
    let eval = economy::CityYieldEval::new(state, city, squatted, wonders, tile_overrides);
    let base_mods = eval.base_totals(&city.buildings, Yields::ZERO, 0);
    let base = eval.for_item(base_mods, None, false);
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

    let sends_capital_supply = crate::capital_supply::sends(state, city);
    let rate_for = |mods: Yields| -> i32 {
        let prod = eval.for_item(mods, Some(GOVERNED_DUMMY), true).production;
        let sent = if sends_capital_supply {
            crate::capital_supply::half(prod)
        } else {
            0
        };
        (prod - sent).max(1)
    };
    let rate = rate_for(base_mods);
    let era = state.era_of(city.owner);
    let knows = |t: TechId| owner.techs.contains(&t);
    let no_gold = data::no_gold_rules(rules.faction_rules_off, owner.faction);
    let mut candidates = Vec::new();

    for building in BuildingKind::ALL {
        let item = ProductionItem::Building { building };
        if Some(item) == except
            || !may_pick(state, city, item)
            || economy::production_check_at_era::<economy::Blocked>(state, city, item, true, era)
                .is_some()
            || crate::stockpile::start_check::<economy::Blocked>(state, city, item).is_some()
        {
            continue;
        }
        let (priority, item_worth, rate_after) = if building == BuildingKind::Walls {
            let Some((_, at_war)) = border_neighbour(state, city) else {
                continue;
            };
            let priority = if at_war {
                Priority::WarWalls
            } else {
                Priority::Normal
            };
            (priority, PEACE_WALLS_WORTH, rate)
        } else {
            let mut built = city.buildings.clone();
            economy::install_building_in(&mut built, building);
            let after_mods = eval.base_totals(&built, Yields::ZERO, 0);
            let gain = eval.for_item(after_mods, None, false) - base;
            // Roadworks also bring roads, trade and supply.
            let roads = i32::from(building == BuildingKind::Roadworks) * 8;
            let rate_after = if !nile && gain.production > 0 {
                rate_for(after_mods)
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
        if Some(item) == except {
            continue;
        }
        let ProductionItem::Improvement { improvement, tile } = item else {
            continue;
        };
        if tile_overrides.iter().any(|(h, _)| *h == tile)
            || economy::production_check_at_era::<economy::Blocked>(state, city, item, true, era)
                .is_some()
            || crate::stockpile::start_check::<economy::Blocked>(state, city, item).is_some()
            || improvements::gives_nothing(state, city.owner, item)
            || (!squatted.is_empty()
                && squatted.contains(&tile)
                && resources::tile_occupied_by_enemy(state, city.owner, tile))
        {
            continue;
        }
        let Some(old_tile) = state.map.get(tile) else {
            continue;
        };
        let Some(done) = improvements::completed_tile(state, tile, improvement) else {
            continue;
        };
        let resource = old_tile
            .resource
            .filter(|r| resources::known(rules, *r, knows))
            .filter(|r| improvements::kind_for(*r) == improvement);
        // Real city yield gain with the completed tile (respects CITY_MIN_PRODUCTION, reach,
        // Egypt Nile, Inca Mit'a, India corruption, and replacing an existing terrain improvement).
        let (tile_delta, farm_delta) = if squatted.contains(&tile) {
            (Yields::ZERO, 0)
        } else {
            eval.tile_delta(old_tile, &done)
        };
        let (after_mods, mut gain) = if tile_delta == Yields::ZERO && farm_delta == 0 {
            (base_mods, Yields::ZERO)
        } else {
            let after_mods = eval.base_totals(&city.buildings, tile_delta, farm_delta);
            (after_mods, eval.for_item(after_mods, None, false) - base)
        };
        if nile {
            gain.production = 0;
        }
        if no_gold {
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
                rate_for(after_mods)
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Reference implementation using uncached `economy::city_totals_squatted_with_tiles` on every
    /// candidate, used to verify bit-for-bit parity of the cached `CityYieldEval` fast path.
    fn reference_choose_with_tiles(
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
        if nile && (surplus <= 0 || city.population < 3) {
            return project();
        }

        let rate = governed_rate(state, city, &squatted, tile_overrides);
        let border = border_neighbour(state, city);
        let knows = |t: TechId| owner.techs.contains(&t);
        let mut candidates = Vec::new();

        for building in BuildingKind::ALL {
            let item = ProductionItem::Building { building };
            if Some(item) == except || !may_pick(state, city, item) || !can_start(state, city, item)
            {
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
                let mut built = city.clone();
                economy::install_building(&mut built, building);
                let gain = economy::city_totals_squatted_with_tiles(
                    state,
                    &built,
                    None,
                    None,
                    &squatted,
                    tile_overrides,
                ) - base;
                let roads = i32::from(building == BuildingKind::Roadworks) * 8;
                let rate_after = if !nile && gain.production > 0 {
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

        let under_attack_walls =
            target.item == WALLS && crate::rules::cities::walls_work_blocked(state, city);
        if !nile && !under_attack_walls {
            let turns_direct = (target.need + rate - 1) / rate;
            if let Some(booster) = candidates
                .iter()
                .filter(|b| b.item != target.item && b.rate_after > rate)
                .filter_map(|b| {
                    let turns_seq = (b.need + rate - 1) / rate
                        + (target.need + b.rate_after - 1) / b.rate_after;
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

    fn reference_choose_next(
        state: &GameState,
        city: &City,
        focus: ProvinceFocus,
    ) -> Option<ProductionItem> {
        match city.producing {
            Some(ProductionItem::Building { building }) => {
                let mut after = city.clone();
                economy::install_building(&mut after, building);
                reference_choose_with_tiles(state, &after, focus, city.producing, &[])
            }
            Some(ProductionItem::Improvement { tile, improvement }) => {
                if let Some(done) = improvements::completed_tile(state, tile, improvement) {
                    reference_choose_with_tiles(state, city, focus, city.producing, &[(tile, done)])
                } else {
                    reference_choose_with_tiles(state, city, focus, city.producing, &[])
                }
            }
            other => reference_choose_with_tiles(state, city, focus, other, &[]),
        }
    }

    fn build_late_game_empire(
        faction: Faction,
        num_cities: usize,
        improv_per_city: usize,
    ) -> GameState {
        let mut setup = crate::state::GameSetup::all_ai(42);
        setup.industry = true;
        setup.rule_experiments.industry = true;
        setup.rule_experiments.peoples_test = true;
        setup.players[0].faction = faction;
        setup.players[0].is_human = true;
        let mut state = crate::new_game(&setup);
        state.turn = 200;

        for p in &mut state.players {
            for &t in &[
                TechId::Irrigation,
                TechId::BronzeWorking,
                TechId::Masonry,
                TechId::Writing,
                TechId::Horsemanship,
                TechId::IronWorking,
                TechId::Currency,
                TechId::Philosophy,
                TechId::CropRotation,
                TechId::Machinery,
                TechId::Guilds,
                TechId::Education,
                TechId::PrintingPress,
                TechId::SteamPower,
                TechId::ScientificMethod,
                TechId::Combustion,
                TechId::Electricity,
                TechId::AssemblyLine,
                TechId::Electronics,
                TechId::GreenRevolution,
            ] {
                p.techs.insert(t);
            }
        }

        let mut wonder_placed = 0;
        for (i, t) in state.map.tiles.iter_mut().enumerate() {
            if i % 250 == 17 && !matches!(t.terrain, Terrain::Ocean | Terrain::Mountains) {
                t.wonder = Some(
                    crate::wonders::Wonder::ALL[wonder_placed % crate::wonders::Wonder::ALL.len()],
                );
                wonder_placed += 1;
                if wonder_placed >= 6 {
                    break;
                }
            }
        }

        let p0 = PlayerId(0);
        let p1 = PlayerId(1);
        let mut land_hexes = Vec::new();
        for r in 2..(state.map.height - 2) {
            for q in 2..(state.map.width - 2) {
                let h = Hex::from_offset(q, r);
                if let Some(t) = state.map.get(h)
                    && !matches!(
                        t.terrain,
                        Terrain::Ocean | Terrain::Coast | Terrain::Mountains
                    )
                {
                    land_hexes.push(h);
                }
            }
        }

        let mut chosen: Vec<Hex> = Vec::new();
        for &h in &land_hexes {
            if chosen.iter().all(|c| c.distance(h) >= 4)
                && state.cities.values().all(|c| c.pos.distance(h) >= 4)
            {
                chosen.push(h);
                if chosen.len() >= num_cities + 6 {
                    break;
                }
            }
        }

        for (idx, &pos) in chosen.iter().take(num_cities).enumerate() {
            let id = state.alloc_city_id();
            let mut c = crate::rules::test_support::bare_city(id, p0, pos, false);
            c.population = 8 + (idx as i32 % 8);
            if idx.is_multiple_of(2) {
                economy::install_building(&mut c, BuildingKind::Granary);
                economy::install_building(&mut c, BuildingKind::Library);
                economy::install_building(&mut c, BuildingKind::Market);
                economy::install_building(&mut c, BuildingKind::Workshop);
            } else {
                economy::install_building(&mut c, BuildingKind::Granary);
            }
            if idx.is_multiple_of(3) {
                c.producing = Some(ProductionItem::Building {
                    building: BuildingKind::University,
                });
            }
            state.cities.insert(id, c);
            let mut unimproved_left = improv_per_city;
            for h in pos.within_iter(3) {
                if let Some(t) = state.map.get_mut(h)
                    && t.city.is_none()
                    && !matches!(t.terrain, Terrain::Ocean | Terrain::Mountains)
                {
                    t.owner = Some(p0);
                    t.city = Some(id);
                    if h != pos {
                        if unimproved_left > 0 {
                            t.improved = false;
                            t.pillaged = false;
                            if matches!(t.terrain, Terrain::Desert | Terrain::Tundra) {
                                t.terrain = if unimproved_left.is_multiple_of(2) {
                                    Terrain::Hills
                                } else {
                                    Terrain::Grassland
                                };
                            }
                            unimproved_left -= 1;
                        } else {
                            t.improved = true;
                            t.pillaged = false;
                        }
                    }
                }
            }
        }

        for &pos in chosen.iter().skip(num_cities) {
            let id = state.alloc_city_id();
            let c = crate::rules::test_support::bare_city(id, p1, pos, false);
            state.cities.insert(id, c);
            for h in pos.within_iter(2) {
                if let Some(t) = state.map.get_mut(h)
                    && t.city.is_none()
                {
                    t.owner = Some(p1);
                    t.city = Some(id);
                }
            }
        }

        let mem_len = state.map.tiles.len();
        state.player_mut(p0).tile_memory.resize(mem_len, None);
        for i in 0..mem_len {
            let owner = state.map.tiles[i].owner;
            state.player_mut(p0).tile_memory[i] = Some(crate::state::TileMemory {
                owner,
                ruin: false,
                improved: false,
                terrain_improvement: None,
                pillaged: false,
                city: None,
            });
        }

        for (i, &h) in land_hexes.iter().step_by(9).take(60).enumerate() {
            let owner = PlayerId((i % 8) as u8);
            crate::game::spawn_unit(&mut state, owner, UnitKind::Infantry, h);
        }

        crate::provinces::reconcile(&mut state, &mut vec![]);
        state
    }

    #[test]
    fn optimized_choose_and_choose_next_match_reference_across_factions() {
        let focuses = [
            ProvinceFocus::Balanced,
            ProvinceFocus::Food,
            ProvinceFocus::Industry,
            ProvinceFocus::Gold,
            ProvinceFocus::Science,
        ];
        for (idx, &faction) in Faction::ALL.iter().enumerate() {
            let mut state = build_late_game_empire(faction, 12, 16);
            let p0 = PlayerId(0);
            let p1 = PlayerId(1);
            // Vary diplomacy, difficulty handicap, science conversion, recursive AI,
            // FertilizerWorks, squatted tiles, pillaged tiles, and mismatched terrain
            // improvements on revealed strategic resources.
            if idx.is_multiple_of(2) {
                let pair = crate::diplomacy::pair(state.team_of(p0), state.team_of(p1));
                if let Some(d) = state.diplomacy.as_mut()
                    && let Some(r) = d.relations.iter_mut().find(|r| (r.a, r.b) == pair)
                {
                    r.state = crate::diplomacy::RelationState::War;
                }
            }
            if idx % 4 == 1 {
                state.setup.players[0].is_human = false;
                state.setup.players[0].difficulty = crate::AiDifficulty::Easy;
            }
            if idx.is_multiple_of(3) {
                state.player_mut(p0).techs.insert(TechId::RecursiveAi);
                state.player_mut(p0).recursive_ai.done = 2;
                state.player_mut(p0).science_conversion = match idx % 6 {
                    0 => ScienceConversion::Production,
                    3 => ScienceConversion::Food,
                    _ => ScienceConversion::Gold,
                };
            }
            let cids: Vec<CityId> = state.cities_of(p0).map(|c| c.id).collect();
            for (ci, &cid) in cids.iter().enumerate() {
                let pos = state.cities[&cid].pos;
                if ci.is_multiple_of(3) {
                    economy::install_building(
                        state.cities.get_mut(&cid).unwrap(),
                        BuildingKind::FertilizerWorks,
                    );
                }
                if ci % 4 == 1 {
                    economy::install_building(
                        state.cities.get_mut(&cid).unwrap(),
                        BuildingKind::Walls,
                    );
                }
                if ci.is_multiple_of(5) {
                    state.cities.get_mut(&cid).unwrap().last_attacked_turn = Some(state.turn);
                }
                // Create a pillaged Farm, a Farm on revealed Oil, and an enemy-occupied worked
                // tile to cover repairs, replacements, and squatted-tile filtering.
                let neighbors = pos.neighbors();
                if let Some(t) = state.map.get_mut(neighbors[0])
                    && t.city == Some(cid)
                {
                    t.terrain = Terrain::Grassland;
                    t.resource = None;
                    t.improved = true;
                    t.pillaged = true;
                    t.terrain_improvement = Some(ImprovementKind::Farm);
                }
                if let Some(t) = state.map.get_mut(neighbors[1])
                    && t.city == Some(cid)
                {
                    t.terrain = Terrain::Plains;
                    t.resource = Some(crate::resources::Resource::Oil);
                    t.improved = true;
                    t.pillaged = false;
                    t.terrain_improvement = Some(ImprovementKind::Farm);
                }
                if ci % 4 == 2
                    && state
                        .map
                        .get(neighbors[2])
                        .is_some_and(|t| t.city == Some(cid))
                {
                    crate::game::spawn_unit(&mut state, p1, UnitKind::Infantry, neighbors[2]);
                }
                // Exercise `choose_next` with active improvement on every 3rd city.
                if ci % 3 == 2 {
                    let cands = improvements::candidates(&state, &state.cities[&cid]);
                    if let Some(&first_imp) = cands.first() {
                        state.cities.get_mut(&cid).unwrap().producing = Some(first_imp);
                    }
                }
            }
            let wonders = economy::map_wonders(&state);
            let denials = economy::denial_sources(&state, p0);
            for &cid in &cids {
                let city = &state.cities[&cid];
                let squatted = economy::denied_near_from(&state, city, &denials);
                for &focus in &focuses {
                    let expected = reference_choose_with_tiles(&state, city, focus, None, &[]);
                    let actual = choose(&state, city, focus, None);
                    let actual_cached =
                        choose_cached(&state, city, focus, None, &squatted, Some(&wonders));
                    assert_eq!(
                        actual, expected,
                        "choose mismatch for {faction:?} {cid:?} {focus:?}"
                    );
                    assert_eq!(
                        actual_cached, expected,
                        "choose_cached mismatch for {faction:?} {cid:?} {focus:?}"
                    );

                    let expected_next = reference_choose_next(&state, city, focus);
                    let actual_next = choose_next(&state, city, focus);
                    let actual_next_cached =
                        choose_next_cached(&state, city, focus, &squatted, Some(&wonders));
                    assert_eq!(
                        actual_next, expected_next,
                        "choose_next mismatch for {faction:?} {cid:?} {focus:?}"
                    );
                    assert_eq!(
                        actual_next_cached, expected_next,
                        "choose_next_cached mismatch for {faction:?} {cid:?} {focus:?}"
                    );
                }
            }
        }
    }
}
