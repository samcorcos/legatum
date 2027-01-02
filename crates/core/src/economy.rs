//! City and empire yields, with breakdowns. Shared by resolution, views and scoring.

use crate::data::{self, *};
use crate::experiments::{FactionRule, FactionRuleSet};
use crate::hex::Hex;
use crate::state::{City, GameState};
use crate::types::*;
use serde::{Deserialize, Serialize};

/// Gold a Celtic sack carries off per population of the sacked city.
pub const SACK_GOLD_PER_POPULATION: i32 = 60;

/// Gold the Celts take when they sack a city: a fixed amount per population, nothing else, so the
/// forecast can show it exactly.
pub fn celts_sack_gold(population: i32) -> i32 {
    population.max(0) * SACK_GOLD_PER_POPULATION
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct YieldSource {
    pub label: String,
    pub yields: Yields,
    /// What the city's Science is converted into (`before_conversion`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub conversion: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CityYields {
    pub total: Yields,
    pub sources: Vec<YieldSource>,
    pub worked: Vec<Hex>,
    /// Derived from the build and population; never saved as a city setting.
    pub focus: CityFocus,
    pub focus_reason: String,
}

impl CityYields {
    /// Nothing: an after-yields preview a decision view leaves out (`view::ViewDetail`).
    pub fn empty() -> Self {
        Self {
            total: Yields::ZERO,
            sources: Vec::new(),
            worked: Vec::new(),
            focus: CityFocus::Balanced,
            focus_reason: String::new(),
        }
    }

    fn add(&mut self, label: impl AsRef<str> + Into<String>, yields: Yields) {
        // Only kept sources need an owned label.
        if yields != Yields::ZERO
            || label.as_ref().starts_with("India: local network")
            || label.as_ref().starts_with(CORRUPTION_LABEL)
        {
            self.total += yields;
            self.sources.push(YieldSource {
                label: label.into(),
                yields,
                conversion: false,
            });
        }
    }
}

/// Automatic tile-claim priorities from population and active build, shared with client forecasts.
pub fn auto_focus_for(population: i32, item: Option<ProductionItem>) -> CityFocus {
    match item {
        Some(ProductionItem::Unit { unit }) if crate::data::unit_class(unit).is_some() => {
            CityFocus::Production
        }
        Some(item) if data::is_great_work_item(item) => CityFocus::Production,
        Some(ProductionItem::Unit {
            unit: UnitKind::Settler,
        }) if population < 2 => CityFocus::Growth,
        _ => CityFocus::Balanced,
    }
}

/// Automatic tile-claim priorities, shared by humans, AI and production previews.
/// Scouts retain balanced yields, matching the AI's combat-unit build rule.
pub fn auto_focus(city: &City, item: Option<ProductionItem>) -> CityFocus {
    auto_focus_for(city.population, item)
}

/// Tile claim score for a city's focus. Claim ties break on hex order in cities::next_claim.
pub fn tile_score(y: Yields, focus: CityFocus) -> i32 {
    match focus {
        CityFocus::Balanced => y.food * 4 + y.production * 3 + y.gold * 2,
        CityFocus::Growth => y.food * 8 + y.production * 2 + y.gold,
        CityFocus::Production => y.food * 3 + y.production * 8 + y.gold,
    }
}

/// Tiles the city works: every tile of its territory within the work radius (population is
/// territory, so there is no citizen assignment). Automatic by design.
pub fn worked_tiles(state: &GameState, city: &City) -> Vec<Hex> {
    worked_tiles_for(state, city)
}

/// Additional Food per worked Farm before city modifiers, including Wheat Farms.
pub const FOOD_PER_FERTILIZED_FARM: i32 = 2;

fn working_farm(state: &GameState, tile: &crate::state::Tile) -> bool {
    tile.improved
        && !tile.pillaged
        && tile.landmark.is_none()
        && crate::improvements::tile_kind(state, tile) == Some(ImprovementKind::Farm)
}

/// Potential recipients. The city centre never counts, even if founded on Wheat.
pub(crate) fn fertilizer_farms(state: &GameState, city: &City) -> Vec<Hex> {
    if !state.setup.rule_experiments.industry || city.resistance > 0 {
        return Vec::new();
    }
    let mut farms = worked_tiles(state, city);
    farms.retain(|h| state.map.get(*h).is_some_and(|t| working_farm(state, t)));
    farms
}

/// Potential extra Food from a supplied Fertilizer Works in this city.
pub fn fertilizer_food(state: &GameState, city: &City) -> i32 {
    fertilizer_farms(state, city).len() as i32 * FOOD_PER_FERTILIZED_FARM
}

/// Tile yields for this city's owner, including resources it knows (or is about to learn).
pub(crate) fn owner_tile_yields(
    state: &GameState,
    owner: PlayerId,
    tile: &crate::state::Tile,
    research: Option<TechId>,
) -> Yields {
    let player = state.player(owner);
    crate::resources::tile_yields(state.setup.rule_experiments, player.faction, tile, |t| {
        player.techs.contains(&t) || research == Some(t)
    })
}

/// What the tile would yield once its resource is improved, in yields the owner can use: claim
/// and release scoring.
pub(crate) fn owner_tile_potential(
    state: &GameState,
    owner: PlayerId,
    tile: &crate::state::Tile,
) -> Yields {
    let player = state.player(owner);
    let mut y = crate::resources::tile_potential_yields(
        state.setup.rule_experiments,
        player.faction,
        tile,
        |t| player.techs.contains(&t),
    );
    // The Inca have no Gold, so it never draws their borders.
    if data::no_gold_rules(
        state.setup.rule_experiments.faction_rules_off,
        player.faction,
    ) {
        y.gold = 0;
    }
    y
}

/// Owned tiles within the work radius, in hex order, except tiles barbarians hold. (A city
/// centre always belongs to its own city, so no other centre qualifies.)
fn worked_tiles_for(state: &GameState, city: &City) -> Vec<Hex> {
    worked_tiles_squatted(state, city, &denied_near(state, city))
}

/// `worked_tiles_for` with `denied_near(state, city)` already computed.
fn worked_tiles_squatted(state: &GameState, city: &City, squatted: &[Hex]) -> Vec<Hex> {
    let worked: Vec<Hex> = city
        .pos
        .within_iter(crate::capital_supply::reach_of(state, city))
        .filter(|h| *h != city.pos)
        .filter(|h| {
            state.map.get(*h).is_some_and(|t| t.city == Some(city.id)) && !squatted.contains(h)
        })
        .collect();
    debug_assert!(worked.is_sorted());
    worked
}

/// Natural wonders on the map (`(tile_index, wonder)`), gathered once so yield loops over
/// multiple cities avoid scanning every map tile per city.
pub(crate) fn map_wonders(state: &GameState) -> Vec<(usize, crate::wonders::Wonder)> {
    state
        .map
        .tiles
        .iter()
        .enumerate()
        .filter_map(|(i, t)| t.wonder.map(|w| (i, w)))
        .collect()
}

/// Hexes in this city's work radius that yield nothing to it: a barbarian camp, a barbarian
/// unit, or an at-War rival military unit on a non-city-centre tile. One pass over the units
/// instead of one per tile (yield previews call this thousands of times a turn).
pub(crate) fn denied_near(state: &GameState, city: &City) -> Vec<Hex> {
    let reach = crate::capital_supply::reach_of(state, city);
    let mut out: Vec<Hex> = state
        .units
        .values()
        .filter(|u| {
            u.pos != city.pos
                && u.pos.distance(city.pos) <= reach
                && (u.owner.is_barbarian()
                    || (crate::rules::is_military(u.kind)
                        && crate::rules::hostile(state, city.owner, u.owner)))
        })
        .map(|u| u.pos)
        .collect();
    if let Some(barbarians) = &state.barbarians {
        out.extend(
            barbarians
                .camps
                .iter()
                .map(|c| c.pos)
                .filter(|h| *h != city.pos && h.distance(city.pos) <= reach),
        );
    }
    if out.len() > 1 {
        out.sort();
        out.dedup();
    }
    out
}

/// All hexes that deny worked-tile yields to `owner`'s cities: barbarian units, barbarian
/// camps, and at-War rival military units. Collected once per player so multi-city loops
/// avoid scanning every unit on the map for each city.
pub(crate) fn denial_sources(state: &GameState, owner: crate::types::PlayerId) -> Vec<Hex> {
    let mut out: Vec<Hex> = state
        .units
        .values()
        .filter(|u| {
            u.owner.is_barbarian()
                || (crate::rules::is_military(u.kind)
                    && crate::rules::hostile(state, owner, u.owner))
        })
        .map(|u| u.pos)
        .collect();
    if let Some(barbarians) = &state.barbarians {
        out.extend(barbarians.camps.iter().map(|c| c.pos));
    }
    if out.len() > 1 {
        out.sort();
        out.dedup();
    }
    out
}

/// [`denied_near`] computed from pre-collected [`denial_sources`].
pub(crate) fn denied_near_from(state: &GameState, city: &City, sources: &[Hex]) -> Vec<Hex> {
    if sources.is_empty() {
        return Vec::new();
    }
    let reach = crate::capital_supply::reach_of(state, city);
    sources
        .iter()
        .copied()
        .filter(|&h| h != city.pos && h.distance(city.pos) <= reach)
        .collect()
}

/// Whether a denied hex is held by Barbarians (a camp or barbarian unit) rather than
/// solely by a hostile rival empire. Shared by `yields_base` and `yields_cache::CityKey`.
pub(crate) fn denied_by_barbarian(state: &GameState, h: Hex) -> bool {
    state
        .barbarians
        .as_ref()
        .is_some_and(|b| b.camps.iter().any(|c| c.pos == h))
        || state
            .units
            .values()
            .any(|u| u.pos == h && u.owner.is_barbarian())
}

pub fn city_yields(state: &GameState, city: &City) -> CityYields {
    city_yields_for(state, city, city.producing)
}

/// Income if this build were selected now, without mutating state.
pub fn city_yields_for(state: &GameState, city: &City, item: Option<ProductionItem>) -> CityYields {
    city_yields_with_research(state, city, item, None)
}

pub fn city_yields_with_research(
    state: &GameState,
    city: &City,
    item: Option<ProductionItem>,
    research: Option<TechId>,
) -> CityYields {
    city_yields_squatted(state, city, item, research, &denied_near(state, city))
}

/// `city_yields_with_research` with `denied_near(state, city)` already computed. It depends
/// only on the city's position and owner, so previews of one city (other builds, more
/// population, an installed building) can share it.
pub(crate) fn city_yields_squatted(
    state: &GameState,
    city: &City,
    item: Option<ProductionItem>,
    research: Option<TechId>,
    squatted: &[Hex],
) -> CityYields {
    yields_in::<true, true>(state, city, item, research, squatted, None)
}

/// `city_yields(state, city).total`, without building the labelled sources.
pub fn city_totals(state: &GameState, city: &City) -> Yields {
    city_yield_totals(state, city, city.producing, None)
}

/// `city_totals` reusing a pre-collected `map_wonders(state)` list.
pub(crate) fn city_totals_with_wonders(
    state: &GameState,
    city: &City,
    wonders: &[(usize, crate::wonders::Wonder)],
) -> Yields {
    city_totals_squatted_with_wonders(
        state,
        city,
        city.producing,
        None,
        &denied_near(state, city),
        Some(wonders),
    )
}

/// `city_totals` reusing pre-collected `map_wonders(state)` and `denial_sources(state, city.owner)`.
pub(crate) fn city_totals_with_wonders_and_denials(
    state: &GameState,
    city: &City,
    wonders: &[(usize, crate::wonders::Wonder)],
    denials: &[Hex],
) -> Yields {
    let squatted = denied_near_from(state, city, denials);
    debug_assert_eq!(squatted, denied_near(state, city));
    city_totals_squatted_with_wonders(state, city, city.producing, None, &squatted, Some(wonders))
}

/// Sum of `city_totals(state, city)` over every city of each alive player, sharing one
/// `map_wonders` scan across the map and one `denial_sources` pass per player.
pub fn alive_city_totals_by_player(state: &GameState) -> Vec<(PlayerId, Yields)> {
    let wonders = map_wonders(state);
    state
        .players
        .iter()
        .filter(|p| p.alive)
        .map(|p| {
            let denials = denial_sources(state, p.id);
            let mut sum = Yields::ZERO;
            for city in state.cities_of(p.id) {
                let y = city_totals_with_wonders_and_denials(state, city, &wonders, &denials);
                sum.food += y.food;
                sum.production += y.production;
                sum.gold += y.gold;
                sum.science += y.science;
            }
            (p.id, sum)
        })
        .collect()
}

/// Only the totals of `city_yields_with_research`: the same arithmetic without building the
/// labelled sources, the focus reason or the worked-tile list.
pub fn city_yield_totals(
    state: &GameState,
    city: &City,
    item: Option<ProductionItem>,
    research: Option<TechId>,
) -> Yields {
    city_totals_squatted(state, city, item, research, &denied_near(state, city))
}

/// Precomputed city-invariant yield inputs for evaluating many building or single-tile
/// improvement candidates on the same city (e.g. `governor::choose`) without re-scanning map
/// wonders, worked tiles, road networks, or unit upkeep on every candidate.
pub(crate) struct CityYieldEval<'a> {
    state: &'a GameState,
    owner: &'a crate::state::Player,
    population: i32,
    is_capital: bool,
    inactive: bool,
    occupied_freeze: bool,
    handicap_pct: i32,
    converts_science: bool,
    recursive_ai_pct: i32,
    inca_food_upkeep: i32,
    india_neighbors: i32,
    capital_distance: Option<i32>,
    silk_road: bool,
    wonders: Vec<crate::wonders::Wonder>,
    tile_totals: Yields,
    fertilized_farms: i32,
}

impl<'a> CityYieldEval<'a> {
    pub(crate) fn new(
        state: &'a GameState,
        city: &City,
        squatted: &[Hex],
        wonders: Option<&[(usize, crate::wonders::Wonder)]>,
        tile_overrides: &[(Hex, crate::state::Tile)],
    ) -> Self {
        let owner = state.player(city.owner);
        let rules = state.setup.rule_experiments;
        let inactive = crate::limited_wars::is_occupied(state, city) || city.resistance > 0;
        if inactive {
            return Self {
                state,
                owner,
                population: city.population,
                is_capital: false,
                inactive: true,
                occupied_freeze: false,
                handicap_pct: 0,
                converts_science: false,
                recursive_ai_pct: 0,
                inca_food_upkeep: 0,
                india_neighbors: 0,
                capital_distance: None,
                silk_road: false,
                wonders: Vec::new(),
                tile_totals: Yields::ZERO,
                fertilized_farms: 0,
            };
        }

        let tile_at = |h: Hex| -> Option<&crate::state::Tile> {
            tile_overrides
                .iter()
                .rev()
                .find(|(pos, _)| *pos == h)
                .map(|(_, t)| t)
                .or_else(|| state.map.get(h))
        };
        let knows = |tech| owner.techs.contains(&tech);

        let center_tile = tile_at(city.pos);
        let mut tile_totals = CITY_CENTER_YIELDS
            + center_tile
                .map(|t| data::terrain_yields(owner.faction, t.terrain))
                .unwrap_or(Yields::ZERO);
        if center_tile.is_some_and(crate::state::Tile::has_river) {
            tile_totals.food += crate::rivers::RIVER_CITY_FOOD;
        }
        if let Some(tile) = center_tile
            && tile.landmark.is_none()
        {
            tile_totals += crate::improvements::tile_improvement_yields(rules, tile, true, knows);
        }

        let mut fertilized_farms = 0;
        for h in city
            .pos
            .within_iter(crate::capital_supply::reach_of(state, city))
        {
            if h == city.pos {
                continue;
            }
            if let Some(tile) = tile_at(h)
                && tile.city == Some(city.id)
                && (squatted.is_empty() || !squatted.contains(&h))
                && tile.landmark.is_none()
            {
                if rules.industry && working_farm(state, tile) {
                    fertilized_farms += 1;
                }
                tile_totals +=
                    crate::improvements::tile_improvement_yields(rules, tile, false, knows);
                tile_totals += data::terrain_yields(owner.faction, tile.terrain);
                tile_totals.food += crate::resources::tile_river_yields(tile).food;
            }
        }

        let capital = state.capital_of(city.owner);
        let is_capital = capital.is_some_and(|c| c.id == city.id);
        let (india_neighbors, capital_distance) = if owner.faction == Faction::India {
            let neighbors = crate::limited_wars::owned_cities(state, city.owner)
                .filter(|other| {
                    other.id != city.id && other.pos.distance(city.pos) <= INDIA_NETWORK_RADIUS
                })
                .count() as i32;
            (neighbors, capital.map(|c| c.pos.distance(city.pos)))
        } else {
            (0, None)
        };
        let city_wonders = if let Some(ws) = wonders {
            ws.iter()
                .filter_map(|&(i, w)| (state.map.tiles[i].city == Some(city.id)).then_some(w))
                .collect()
        } else {
            state
                .map
                .tiles
                .iter()
                .filter_map(|t| (t.city == Some(city.id)).then_some(t.wonder).flatten())
                .collect()
        };
        let inca_food_upkeep = if owner.faction == Faction::Inca && rules.inca_mita() {
            inca_city_food_upkeep(state, city.id)
        } else {
            0
        };

        Self {
            state,
            owner,
            population: city.population,
            is_capital,
            inactive: false,
            occupied_freeze: crate::rules::occupation::city_freeze(state, city).is_some(),
            handicap_pct: crate::handicap::of(state, city.owner).yields,
            converts_science: crate::recursive_ai::converts_science(owner),
            recursive_ai_pct: recursive_ai_percent(state, owner, None),
            inca_food_upkeep,
            india_neighbors,
            capital_distance,
            silk_road: silk_road(state, city),
            wonders: city_wonders,
            tile_totals,
            fertilized_farms,
        }
    }

    /// Post-base-modifier yields (`yields_base_with_tiles::<false, false>().total`) for a candidate
    /// building set and optional single-tile yield/farm delta.
    pub(crate) fn base_totals(
        &self,
        buildings: &crate::kind_set::KindSet<BuildingKind>,
        tile_delta: Yields,
        farm_delta: i32,
    ) -> Yields {
        if self.inactive {
            return Yields::ZERO;
        }
        let mut y = YieldsBuilder::<false> {
            y: CityYields {
                total: self.tile_totals + tile_delta,
                sources: Vec::new(),
                worked: Vec::new(),
                focus: CityFocus::Balanced,
                focus_reason: String::new(),
            },
        };
        apply_yields_base_modifiers::<false>(
            &self.state.setup.rule_experiments,
            self.owner.faction,
            self.population,
            self.is_capital,
            buildings,
            |b| buildings.has_building(b),
            |tech| self.owner.techs.contains(&tech),
            || self.india_neighbors,
            || self.capital_distance,
            self.silk_road,
            self.recursive_ai_pct,
            |add_wonder| {
                for &wonder in &self.wonders {
                    add_wonder(wonder);
                }
            },
            self.occupied_freeze,
            String::new,
            &mut y,
            self.fertilized_farms + farm_delta,
        );
        y.y.total
    }

    /// Post-item-modifier yields (`yields_for_item::<false>().total`) from `base_after_modifiers`.
    pub(crate) fn for_item(
        &self,
        base_after_modifiers: Yields,
        item: Option<ProductionItem>,
        governor: bool,
    ) -> Yields {
        if self.inactive {
            return Yields::ZERO;
        }
        let mut y = YieldsBuilder::<false> {
            y: CityYields {
                total: base_after_modifiers,
                sources: Vec::new(),
                worked: Vec::new(),
                focus: CityFocus::Balanced,
                focus_reason: String::new(),
            },
        };
        apply_yields_item_modifiers::<false>(
            &self.state.setup.rule_experiments,
            self.owner.faction,
            self.population,
            item,
            0,
            self.inca_food_upkeep,
            0,
            self.handicap_pct,
            self.converts_science,
            self.recursive_ai_pct,
            self.owner.science_conversion,
            self.owner.tomb_work,
            governor,
            &mut y,
        );
        y.y.total
    }

    /// Tile yield and fertilized-farm delta from replacing one non-centre worked tile's
    /// improvement state (`old_tile` -> `new_tile` from `improvements::completed_tile`).
    pub(crate) fn tile_delta(
        &self,
        old_tile: &crate::state::Tile,
        new_tile: &crate::state::Tile,
    ) -> (Yields, i32) {
        if old_tile.landmark.is_some() {
            return (Yields::ZERO, 0);
        }
        let rules = self.state.setup.rule_experiments;
        let knows = |tech| self.owner.techs.contains(&tech);
        let old_bonus = crate::improvements::tile_improvement_yields(rules, old_tile, false, knows);
        let new_bonus = crate::improvements::tile_improvement_yields(rules, new_tile, false, knows);
        let farm_delta = if rules.industry {
            i32::from(working_farm(self.state, new_tile))
                - i32::from(working_farm(self.state, old_tile))
        } else {
            0
        };
        (new_bonus - old_bonus, farm_delta)
    }
}

/// `city_yield_totals` with `denied_near(state, city)` already computed and optional tile
/// overrides (e.g. previewing an improvement without cloning `GameState`).
#[cfg(test)]
pub(crate) fn city_totals_squatted_with_tiles(
    state: &GameState,
    city: &City,
    item: Option<ProductionItem>,
    research: Option<TechId>,
    squatted: &[Hex],
    tile_overrides: &[(Hex, crate::state::Tile)],
) -> Yields {
    let base = yields_base_with_tiles::<false, false>(
        state,
        city,
        research,
        squatted,
        None,
        true,
        tile_overrides,
    );
    yields_for_item::<false>(state, city, item, base, 0, research).total
}

/// `city_yield_totals` with `denied_near(state, city)` already computed.
pub(crate) fn city_totals_squatted(
    state: &GameState,
    city: &City,
    item: Option<ProductionItem>,
    research: Option<TechId>,
    squatted: &[Hex],
) -> Yields {
    city_totals_squatted_with_wonders(state, city, item, research, squatted, None)
}

/// `city_totals_squatted` reusing a pre-collected list of map wonders.
pub(crate) fn city_totals_squatted_with_wonders(
    state: &GameState,
    city: &City,
    item: Option<ProductionItem>,
    research: Option<TechId>,
    squatted: &[Hex],
    wonders: Option<&[(usize, crate::wonders::Wonder)]>,
) -> Yields {
    yields_in::<false, false>(state, city, item, research, squatted, wonders).total
}

/// How a check reports a block: `String` words it, `Blocked` only says it is blocked, so
/// simulations ask whether something is possible without formatting why not
/// (`view::ViewDetail::Decisions`).
pub trait Reason: Sized {
    fn word(text: impl FnOnce() -> String) -> Self;
}

impl Reason for String {
    fn word(text: impl FnOnce() -> String) -> Self {
        text()
    }
}

/// A block without its wording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blocked;

impl Reason for Blocked {
    fn word(_: impl FnOnce() -> String) -> Self {
        Blocked
    }
}

/// A yield-source label, built only when `FULL` records sources.
pub(crate) trait Label {
    fn text(self) -> String;
}

impl Label for &str {
    fn text(self) -> String {
        self.into()
    }
}

impl Label for String {
    fn text(self) -> String {
        self
    }
}

impl<F: FnOnce() -> String> Label for F {
    fn text(self) -> String {
        self()
    }
}

/// `CityYields` being built: with `FULL`, every source and the focus reason as in
/// `CityYields::add`; without, only the totals (identical, since a skipped source adds zero).
struct YieldsBuilder<const FULL: bool> {
    y: CityYields,
}

impl<const FULL: bool> YieldsBuilder<FULL> {
    fn add(&mut self, label: impl Label, yields: Yields) {
        if FULL {
            self.y.add(label.text(), yields);
        } else {
            self.y.total += yields;
        }
    }

    /// A zero-yield source that only explains something.
    fn note(&mut self, label: impl Label) {
        if FULL {
            self.y.sources.push(YieldSource {
                label: label.text(),
                yields: Yields::ZERO,
                conversion: false,
            });
        }
    }
}

fn yields_in<const FULL: bool, const NEED_WORKED: bool>(
    state: &GameState,
    city: &City,
    item: Option<ProductionItem>,
    research: Option<TechId>,
    squatted: &[Hex],
    wonders: Option<&[(usize, crate::wonders::Wonder)]>,
) -> CityYields {
    let base = yields_base::<FULL, NEED_WORKED>(state, city, research, squatted, wonders, true);
    yields_for_item::<FULL>(state, city, item, base, 0, research)
}

/// Local city totals with `corridor_export` Production exported along an `industry` road corridor or
/// to the capital (`capital_supply`; below zero at the capital, where it arrives)
/// so a donor city running a Gold/Science/Food project converts only its retained Production.
pub(crate) fn city_totals_with_wonders_denials_and_export(
    state: &GameState,
    city: &City,
    wonders: &[(usize, crate::wonders::Wonder)],
    denials: &[Hex],
    corridor_export: i32,
) -> Yields {
    let base = yields_base::<false, false>(state, city, None, denials, Some(wonders), true);
    yields_for_item::<false>(state, city, city.producing, base, corridor_export, None).total
}

const MIN_PRODUCTION_LABEL: &str = "Minimum city production";
const CORRUPTION_LABEL: &str = "Corruption:";

/// How far an Indian city is from its capital, where that costs it yields.
pub(crate) fn corrupt_distance(state: &GameState, city: &City) -> Option<i32> {
    if state.player(city.owner).faction != Faction::India
        || (state.setup.rule_experiments).rule_off(FactionRule::IndiaCorruption)
    {
        return None;
    }
    let distance = state.capital_of(city.owner)?.pos.distance(city.pos);
    (distance > INDIA_CAPITAL_RADIUS).then_some(distance)
}

/// What a finished building changes in its city each turn. Every yield is for the city with nothing
/// being built, so it never counts what a running project makes of the building's Production, and
/// Egypt's Food is Food rather than build progress. Food is counted before roads share it, and
/// Science before it is converted (`before_conversion`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildingGain {
    /// The city's yields with it, less its yields without it.
    pub total: Yields,
    /// The part of `total` that is corruption no longer taken. Negative where corruption takes a
    /// share of what the building makes.
    #[serde(default, skip_serializing_if = "is_no_yield")]
    pub won_back: Yields,
    /// The city's yields with it, where `research::UnlockCity::yields_after` doesn't say the same:
    /// under corruption, and with the Silk Road that new Roadworks open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<CityYields>,
    /// The city shares Food by road, or would with the roads this building lays.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shares_food: bool,
    /// Gold in `total` that comes from the Silk Road its roads open.
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub silk_road: i32,
    /// Food a turn that sharing over the roads it lays adds across the empire at today's harvest:
    /// the average over ten turns, rounded down.
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub road_food: i32,
    /// What new Walls do for the city.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_walls: Option<NewWalls>,
    /// What Upgrade Walls does to the full Walls bar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub walls: Option<WallsGain>,
}

/// What new Walls give a city in its owner's era, and the strength standard Walls would add then.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewWalls {
    pub strength: i32,
    pub health: i32,
    pub standard: i32,
}

/// Health that one Upgrade Walls adds to the full Walls bar, at the city's Walls level now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WallsGain {
    pub added: i32,
    /// The full bar with every upgrade.
    pub most: i32,
}

fn is_no_yield(y: &Yields) -> bool {
    *y == Yields::ZERO
}

/// Walls in this city. None when it has them, and for a people that never builds them.
pub(crate) fn new_walls(state: &GameState, city: &City) -> Option<NewWalls> {
    let (owner, era) = (state.player(city.owner), state.era_of(city.owner));
    let off = state.setup.rule_experiments.faction_rules_off;
    let level = crate::rules::cities::era_walls_level(state, city.owner);
    (!city.walls_complete() && !data::never_walls(off, owner.faction)).then(|| NewWalls {
        strength: crate::combat::walls_strength(off, owner.faction, era),
        health: crate::combat::walls_max_hp_upgraded(level, 0, city.has_constantinople_walls()),
        standard: data::era_scaled(data::building_stats(BuildingKind::Walls).city_strength, era),
    })
}

/// The next Upgrade Walls in this city. None without Walls, and when only a repair is left.
pub(crate) fn walls_gain(city: &City) -> Option<WallsGain> {
    let bar = |upgrades| {
        let citadel = city.has_constantinople_walls();
        crate::combat::walls_max_hp_upgraded(city.wall_tier(), upgrades, citadel)
    };
    let now = city.walls_upgrades;
    (city.walls_complete() && now < data::MAX_WALL_UPGRADES).then(|| WallsGain {
        added: bar(now + 1) - bar(now),
        most: bar(data::MAX_WALL_UPGRADES),
    })
}

/// What corruption costs an Indian city each turn, and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CityCorruption {
    /// Tiles from the capital.
    pub distance: i32,
    /// The city's yields without corruption, less its yields now.
    pub lost: Yields,
    /// Bonuses paid after the direct deduction, and how much less each gives.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reduced: Vec<YieldSource>,
    /// The minimum city Production gives some of it back.
    pub at_minimum: bool,
    /// The city is so far away that the loss would pass 100%.
    pub at_limit: bool,
    /// The city pools Food by road with others of its empire, after these numbers.
    pub shares_food: bool,
}

/// Runs the ordinary yield rules on a city that loses yields to corruption: with and without a
/// building, and with and without the corruption.
pub(crate) struct CorruptCity<'a> {
    state: &'a GameState,
    city: &'a City,
    wonders: Vec<(usize, crate::wonders::Wonder)>,
    denials: Vec<Hex>,
    /// Its yields with nothing being built, and what corruption takes from them.
    idle: Yields,
    idle_lost: Yields,
    pub corruption: CityCorruption,
}

impl<'a> CorruptCity<'a> {
    /// `now`: the city's full yields for its build, before Food is shared; `idle`: with none. None
    /// where corruption takes nothing.
    pub fn new(
        state: &'a GameState,
        city: &'a City,
        wonders_and_denials: impl FnOnce() -> (Vec<(usize, crate::wonders::Wonder)>, Vec<Hex>),
        corridor_export: i32,
        now: &CityYields,
        idle: Yields,
        shares_food: bool,
    ) -> Option<Self> {
        let distance = corrupt_distance(state, city)?;
        let beyond = distance - INDIA_CAPITAL_RADIUS;
        let (wonders, denials) = wonders_and_denials();
        let row = now
            .sources
            .iter()
            .position(|s| s.label.starts_with(CORRUPTION_LABEL))?;
        let later = &now.sources[row + 1..];
        let mut this = Self {
            state,
            city,
            wonders,
            denials,
            idle,
            idle_lost: Yields::ZERO,
            corruption: CityCorruption {
                distance,
                lost: Yields::ZERO,
                reduced: Vec::new(),
                at_minimum: later.iter().any(|s| s.label == MIN_PRODUCTION_LABEL),
                at_limit: data::india_distance_loss_percent(beyond)
                    < data::INDIA_YIELD_PERCENT_PER_HEX * beyond,
                shares_food,
            },
        };
        let base = this.base::<true>(city, false);
        let idle_base = CityYields {
            total: base.total,
            ..CityYields::empty()
        };
        this.idle_lost =
            yields_for_item::<false>(state, city, None, idle_base, 0, None).total - idle;
        let without =
            yields_for_item::<true>(state, city, city.producing, base, corridor_export, None);
        this.corruption.lost = without.total - now.total;
        if this.corruption.lost == Yields::ZERO {
            return None;
        }
        // The rows before corruption are identical. Later rows can vanish at zero, and a
        // governor can have two rows with the same label, so compare totals by name.
        let reduced = &mut this.corruption.reduced;
        for source in without.sources.into_iter().skip(row) {
            if let Some(first) = reduced.iter_mut().find(|s| s.label == source.label) {
                first.yields += source.yields;
            } else {
                reduced.push(source);
            }
        }
        reduced.retain_mut(|source| {
            for actual in later.iter().filter(|s| s.label == source.label) {
                source.yields = source.yields - actual.yields;
            }
            let y = source.yields;
            y.food > 0 || y.production > 0 || y.gold > 0 || y.science > 0
        });
        Some(this)
    }

    fn base<const FULL: bool>(&self, city: &City, corrupt: bool) -> CityYields {
        let wonders = Some(&self.wonders[..]);
        yields_base::<FULL, FULL>(self.state, city, None, &self.denials, wonders, corrupt)
    }

    fn yields<const FULL: bool>(&self, city: &City, corrupt: bool) -> CityYields {
        let base = self.base::<FULL>(city, corrupt);
        yields_for_item::<FULL>(self.state, city, None, base, 0, None)
    }

    pub fn building(&self, building: BuildingKind) -> BuildingGain {
        let mut built = self.city.clone();
        install_building(&mut built, building);
        let after = self.yields::<true>(&built, true);
        let own = |total| before_conversion(self.state.player(self.city.owner), total);
        let total = own(after.total) - own(self.idle);
        let uncorrupted =
            own(self.yields::<false>(&built, false).total) - own(self.idle + self.idle_lost);
        BuildingGain {
            total,
            won_back: total - uncorrupted,
            after: Some(after),
            ..BuildingGain::default()
        }
    }
}

/// What the unowned natural wonder on `tile` would add to `city` each turn if the city owned the
/// tile: the city's yields with the wonder there, less its yields with the same tile without one,
/// both with nothing being built and no Science conversion. None for Food the Royal Tomb would take.
/// It copies the state, so ask only about a tile the city can take now.
pub(crate) fn wonder_gain(state: &GameState, city: &City, tile: Hex) -> Option<Yields> {
    state.map.get(tile)?.wonder?;
    let mut owned = state.clone();
    let owner = owned.player_mut(city.owner);
    owner.science_conversion = ScienceConversion::Gold; // adds nothing to a city's own yields
    let tomb = std::mem::take(&mut owner.tomb_work);
    let t = owned.map.get_mut(tile)?;
    (t.owner, t.city) = (Some(city.owner), Some(city.id));
    let with = city_yield_totals(&owned, city, None, None);
    owned.map.get_mut(tile)?.wonder = None;
    let gain = with - city_yield_totals(&owned, city, None, None);
    (!tomb || gain.food == 0).then_some(gain)
}

/// `city_yields_squatted`, or with `full` false only what decisions read: totals, worked
/// tiles and focus, without the labelled sources and the focus reason (`ViewDetail`).
pub(crate) fn city_yields_mode_with_wonders(
    state: &GameState,
    city: &City,
    item: Option<ProductionItem>,
    research: Option<TechId>,
    squatted: &[Hex],
    wonders: Option<&[(usize, crate::wonders::Wonder)]>,
    full: bool,
) -> CityYields {
    if full {
        yields_in::<true, true>(state, city, item, research, squatted, wonders)
    } else {
        yields_in::<false, true>(state, city, item, research, squatted, wonders)
    }
}

/// Everything in a city's yields that doesn't depend on the build (`yields_base`), with `full`
/// false only what decisions read.
pub(crate) fn city_yields_base_mode_with_wonders(
    state: &GameState,
    city: &City,
    squatted: &[Hex],
    wonders: Option<&[(usize, crate::wonders::Wonder)]>,
    full: bool,
) -> CityYields {
    if full {
        yields_base::<true, true>(state, city, None, squatted, wonders, true)
    } else {
        yields_base::<false, true>(state, city, None, squatted, wonders, true)
    }
}

/// `city_yields_squatted(state, city, item, None, squatted)` from
/// `city_yields_base_mode_with_wonders(state, city, squatted, full, wonders)`.
pub(crate) fn city_yields_for_item(
    state: &GameState,
    city: &City,
    item: Option<ProductionItem>,
    base: &CityYields,
    full: bool,
) -> CityYields {
    city_yields_for_item_with_export(state, city, item, base, full, 0)
}

/// Like [`city_yields_for_item`], accounting for `corridor_export` Production exported along an
/// `industry` road corridor (projects convert only retained Production).
pub(crate) fn city_yields_for_item_with_export(
    state: &GameState,
    city: &City,
    item: Option<ProductionItem>,
    base: &CityYields,
    full: bool,
    corridor_export: i32,
) -> CityYields {
    if full {
        yields_for_item::<true>(state, city, item, base.clone(), corridor_export, None)
    } else {
        yields_for_item::<false>(state, city, item, base.clone(), corridor_export, None)
    }
}

/// The build-dependent part: focus, its reason and Germany's industry projects.
fn yields_for_item<const FULL: bool>(
    state: &GameState,
    city: &City,
    item: Option<ProductionItem>,
    base: CityYields,
    corridor_export: i32,
    research: Option<TechId>,
) -> CityYields {
    let owner = state.player(city.owner);
    let rules = &state.setup.rule_experiments;
    let focus = auto_focus(city, item);
    let focus_reason = match item {
        _ if !FULL => String::new(),
        Some(item) => {
            let name = match item {
                ProductionItem::Unit { unit } => rules.unit_name(owner.faction, unit),
                ProductionItem::Building { building } | ProductionItem::Wonder { building, .. } => {
                    data::building_name_for(owner.faction, building)
                }
                ProductionItem::Project { project } => match project {
                    IndustryProject::Gold => "Gold project",
                    IndustryProject::Science => "Science project",
                    IndustryProject::Food => "Food project",
                    IndustryProject::Grow => "Grow",
                },
                ProductionItem::Improvement { improvement, .. } => {
                    crate::improvements::name(improvement, false)
                }
            };
            if focus == CityFocus::Growth {
                format!(
                    "building {name}; needs population 2 (currently {})",
                    city.population
                )
            } else {
                format!("building {name}")
            }
        }
        None => "no active build".into(),
    };
    let mut y = YieldsBuilder::<FULL> { y: base };
    y.y.focus = focus;
    y.y.focus_reason = focus_reason;
    if city.resistance > 0 || crate::limited_wars::is_occupied(state, city) {
        return y.y;
    }
    let inca_food_upkeep =
        if owner.faction == Faction::Inca && state.setup.rule_experiments.inca_mita() {
            inca_city_food_upkeep(state, city.id)
        } else {
            0
        };
    let inca_weary_food = if FULL {
        inca_city_weary_food(state, city.id)
    } else {
        0
    };
    apply_yields_item_modifiers::<FULL>(
        &state.setup.rule_experiments,
        owner.faction,
        city.population,
        item,
        corridor_export,
        inca_food_upkeep,
        inca_weary_food,
        crate::handicap::of(state, city.owner).yields,
        crate::recursive_ai::converts_science(owner),
        recursive_ai_percent(state, owner, research),
        owner.science_conversion,
        owner.tomb_work,
        crate::provinces::boosted(city, item),
        &mut y,
    );
    y.y
}

/// What `science` is converted into in its city. Gold is paid to the empire, not the city.
fn converted(science: i32, to: ScienceConversion) -> Yields {
    match to {
        ScienceConversion::Food => Yields::new(science / 2, 0, 0, 0),
        ScienceConversion::Production => Yields::new(0, science / 2, 0, 0),
        ScienceConversion::Gold => Yields::ZERO,
    }
}

/// A city's `total` without what its Science is converted into: what a building's gain counts.
pub(crate) fn before_conversion(owner: &crate::state::Player, total: Yields) -> Yields {
    if crate::recursive_ai::converts_science(owner) {
        total - converted(total.science, owner.science_conversion)
    } else {
        total
    }
}

/// Apply all build-dependent and empire-wide city yield modifiers in core's exact order:
/// Egypt Nile, Inca Mit'a (+25% Production and army Food upkeep), Industry projects,
/// post-tech-tree Science conversion (Food / Production / Gold), Royal Tomb, and Inca no-Gold.
/// Shared by [`yields_for_item`] and [`city_totals_from_tiles`].
#[allow(clippy::too_many_arguments)]
fn apply_yields_item_modifiers<const FULL: bool>(
    rules: &crate::experiments::RuleExperiments,
    faction: Faction,
    population: i32,
    item: Option<ProductionItem>,
    corridor_export: i32,
    inca_food_upkeep: i32,
    inca_weary_food: i32,
    handicap_pct: i32,
    converts_science: bool,
    recursive_ai_percent: i32,
    science_conversion: ScienceConversion,
    tomb_work: bool,
    governor: bool,
    y: &mut YieldsBuilder<FULL>,
) {
    if faction == Faction::Egypt && rules.egypt_nile() {
        nile(rules, population, item, recursive_ai_percent, y);
    }
    if faction == Faction::Inca && rules.inca_mita() {
        mita_city(inca_food_upkeep, inca_weary_food, y);
    }
    // The governor's own pick, projects included, is made with more Production. Egypt's Grow makes none, so its
    // surplus Food gains instead.
    let surplus = y.y.total.food - FOOD_PER_POP * population;
    let grow = Some(ProductionItem::Project {
        project: IndustryProject::Grow,
    });
    if governor && item == grow && surplus > 0 {
        let extra = crate::provinces::boost(surplus);
        y.add(
            || format!("Governor (+{}%)", crate::provinces::GOVERNOR_BOOST_PERCENT),
            Yields::new(extra, 0, 0, 0),
        );
    }
    if governor && y.y.total.production > 0 {
        let extra = crate::provinces::boost(y.y.total.production);
        y.add(
            || format!("Governor (+{}%)", crate::provinces::GOVERNOR_BOOST_PERCENT),
            Yields::new(0, extra, 0, 0),
        );
    }
    // A Gold or Science project turns part of the city's retained (non-exported) Production into
    // Gold or Science; after the Nile, so an Egyptian city converts the build progress its surplus
    // Food makes.
    if let Some(ProductionItem::Project { project }) = item
        && project != IndustryProject::Grow
    {
        let pct = rules.project_percent(faction, project);
        let retained = (y.y.total.production - corridor_export).max(0);
        let made = retained * pct / 100;
        // Egypt has no Production: its project converts the build progress its Food makes.
        let from = if faction == Faction::Egypt {
            "build progress"
        } else {
            "Production"
        };
        match project {
            IndustryProject::Gold => y.add(
                || format!("Gold project ({pct}% of {from})"),
                Yields::new(0, 0, made, 0),
            ),
            IndustryProject::Science => y.add(
                || format!("Science project ({pct}% of {from})"),
                Yields::new(0, 0, 0, made),
            ),
            IndustryProject::Food => y.add(
                || format!("Food project ({pct}% of {from})"),
                Yields::new(made, 0, 0, 0),
            ),
            IndustryProject::Grow => {}
        }
    }
    if handicap_pct > 0 {
        let cut = handicap_cut(y.y.total, handicap_pct);
        if cut != Yields::ZERO {
            y.add(|| crate::handicap::label(handicap_pct), Yields::ZERO - cut);
        }
    }
    if converts_science {
        let label = match science_conversion {
            ScienceConversion::Food => "Science conversion: Food (50%)",
            ScienceConversion::Production => "Science conversion: Production (50%)",
            ScienceConversion::Gold => "",
        };
        let made = converted(y.y.total.science, science_conversion);
        if made != Yields::ZERO {
            y.add(label, made);
            if let Some(source) = y.y.sources.last_mut() {
                source.conversion = true;
            }
        }
    }
    if tomb_work {
        // The royal tomb (Egypt, `goals::GoalRule::Tomb`): the city's Production and its Food
        // beyond what its people eat are taken, so it neither builds nor grows. A Food
        // deficit is left, so it still starves.
        let surplus = (y.y.total.food - FOOD_PER_POP * population).max(0);
        let production = y.y.total.production.max(0);
        if surplus > 0 || production > 0 {
            y.add(
                "The Royal Tomb: this city works on it",
                Yields::new(-surplus, -production, 0, 0),
            );
        }
    }
    if faction == Faction::Inca && rules.inca_mita() && y.y.total.gold != 0 {
        let gold = y.y.total.gold;
        y.add("Mit'a: Inca use no Gold", Yields::new(0, 0, -gold, 0));
    }
}

/// Inca Mit'a moneyless economy (#1218): +25% Production in every city (rounded down on positive
/// Production) and army Food upkeep deducted across cities instead of Gold upkeep.
/// `weary_food` is the part of `food_upkeep` that war weariness adds, for the breakdown.
fn mita_city<const FULL: bool>(food_upkeep: i32, weary_food: i32, y: &mut YieldsBuilder<FULL>) {
    let prod = y.y.total.production;
    if prod > 0 {
        let extra = (i64::from(prod) * i64::from(data::INCA_MITA_PRODUCTION_PERCENT) / 100) as i32;
        if extra > 0 {
            y.add("Mit'a (+25%)", Yields::new(0, extra, 0, 0));
        }
    }
    let army = food_upkeep - weary_food;
    if army > 0 {
        y.add(
            || format!("Mit'a army upkeep (−{army} Food)"),
            Yields::new(-army, 0, 0, 0),
        );
    }
    if weary_food > 0 {
        y.add(
            || format!("War weariness (−{weary_food} Food)"),
            Yields::new(-weary_food, 0, 0, 0),
        );
    }
}

/// Total Food per turn paid by an Inca empire for `upkeep_units` upkeep-paying military units
/// beyond the free allowance. War `weariness` raises it by the share of city Gold it takes from
/// everyone else. Shared by [`inca_army_food_upkeep_total`] and client forecasts.
pub fn inca_army_food_upkeep_total_for(
    rules: &crate::experiments::RuleExperiments,
    faction: Faction,
    upkeep_units: i32,
    weariness: i32,
) -> i32 {
    if faction != Faction::Inca || !rules.inca_mita() {
        return 0;
    }
    let food = (upkeep_units - FREE_MILITARY_UNITS).max(0) * data::INCA_MITA_ARMY_FOOD_UPKEEP;
    food + food * weariness / crate::limited_wars::WEARY_GOLD_DIVISOR
}

/// Total Food per turn paid by an Inca empire for military units beyond the free allowance.
pub fn inca_army_food_upkeep_total(state: &GameState, p: PlayerId) -> i32 {
    inca_army_food_upkeep_total_for(
        &state.setup.rule_experiments,
        state.player(p).faction,
        upkeep_unit_count(state, p) as i32,
        crate::limited_wars::highest_weariness(state, p),
    )
}

/// Deterministic share of Inca's army Food upkeep borne by `city_id`, given `upkeep_units` and
/// every non-resisting owned city's `(id, population)`. Shared by [`inca_city_food_upkeep`] and
/// client forecasts.
pub fn inca_city_food_upkeep_for(
    rules: &crate::experiments::RuleExperiments,
    faction: Faction,
    upkeep_units: i32,
    weariness: i32,
    active_cities: impl IntoIterator<Item = (CityId, i32)>,
    city_id: CityId,
) -> i32 {
    let total = inca_army_food_upkeep_total_for(rules, faction, upkeep_units, weariness);
    if total <= 0 {
        return 0;
    }
    let mut owned: Vec<(std::cmp::Reverse<i32>, CityId)> = active_cities
        .into_iter()
        .map(|(id, pop)| (std::cmp::Reverse(pop), id))
        .collect();
    owned.sort_unstable();
    let n = owned.len() as i32;
    if n == 0 {
        return 0;
    }
    let Some(idx) = owned.iter().position(|&(_, id)| id == city_id) else {
        return 0;
    };
    total / n + i32::from((idx as i32) < (total % n))
}

/// Deterministic share of Inca's army Food upkeep borne by `city_id`: distributed evenly across
/// non-resisting owned cities, with remainder assigned to the largest cities first (tie-break by
/// lowest `CityId`). Resisting cities produce no yields and bear 0 share so capturing a resisting
/// city cannot lower active cities' upkeep or artificially raise Imperial Granaries net Food.
pub fn inca_city_food_upkeep(state: &GameState, city_id: CityId) -> i32 {
    inca_food_share(state, city_id, |p| {
        crate::limited_wars::highest_weariness(state, p)
    })
}

/// The part of [`inca_city_food_upkeep`] that war weariness adds.
pub fn inca_city_weary_food(state: &GameState, city_id: CityId) -> i32 {
    let total = inca_city_food_upkeep(state, city_id);
    if total == 0 {
        return 0;
    }
    total - inca_food_share(state, city_id, |_| 0)
}

fn inca_food_share(state: &GameState, city_id: CityId, weariness: impl Fn(PlayerId) -> i32) -> i32 {
    let Some(city) = state.cities.get(&city_id) else {
        return 0;
    };
    if city.resistance > 0 || crate::limited_wars::is_occupied(state, city) {
        return 0;
    }
    let owner = state.player(city.owner);
    inca_city_food_upkeep_for(
        &state.setup.rule_experiments,
        owner.faction,
        upkeep_unit_count(state, city.owner) as i32,
        weariness(city.owner),
        state
            .cities_of(city.owner)
            .filter(|c| c.resistance == 0 && !crate::limited_wars::is_occupied(state, c))
            .map(|c| (c.id, c.population)),
        city_id,
    )
}

/// Whether an Egyptian city on the Nile rule turns its surplus Food into build progress: it does
/// with anything in production except the Grow project, and grows with nothing in production.
pub fn egypt_nile_builds(item: Option<ProductionItem>) -> bool {
    !matches!(
        item,
        None | Some(ProductionItem::Project {
            project: IndustryProject::Grow
        })
    )
}

/// The Nile (designer, 2026-11-21): Egypt's Food gains 50% and it has no Production. While the
/// city builds anything but Grow, its surplus Food (above 2 per population) becomes build
/// progress (one per Food, `EGYPT_NILE_BUILD_PERCENT`) instead of being stored, so a building city grows only
/// on Food stored earlier; a deficit is left as Food, so it still starves. On Grow, or with nothing in production, the
/// surplus grows it.
fn nile<const FULL: bool>(
    rules: &crate::experiments::RuleExperiments,
    population: i32,
    item: Option<ProductionItem>,
    recursive_ai_percent: i32,
    y: &mut YieldsBuilder<FULL>,
) {
    let food = y.y.total.food;
    if food > 0 {
        let pct = rules.egypt_nile_food_percent();
        let extra = (i64::from(food) * i64::from(pct - 100) / 100) as i32;
        y.add(
            || {
                let whole = pct / 100;
                let tenths = pct % 100 / 10;
                if tenths == 0 {
                    format!("The Nile: Food \u{00d7}{whole}")
                } else {
                    format!("The Nile: Food \u{00d7}{whole}.{tenths}")
                }
            },
            Yields::new(extra, 0, 0, 0),
        );
    }
    let production = y.y.total.production;
    if production != 0 {
        y.add(
            "The Nile: Egypt has no Production",
            Yields::new(0, -production, 0, 0),
        );
    }
    if egypt_nile_builds(item) {
        let surplus = y.y.total.food - FOOD_PER_POP * population;
        if surplus > 0 {
            let pct = rules.egypt_nile_build_percent();
            let progress = (i64::from(surplus) * i64::from(pct) / 100) as i32;
            y.add(
                || {
                    if pct == 100 {
                        "The Nile: surplus Food builds instead of growing".to_string()
                    } else {
                        format!("The Nile: surplus Food builds at {pct}% instead of growing")
                    }
                },
                Yields::new(-surplus, progress, 0, 0),
            );
            // Egypt has no Production, so Recursive AI speeds up what its Food builds. The older
            // comparison rules keep it out.
            if rules.industry && recursive_ai_percent > 0 {
                y.add(
                    || format!("Recursive AI (+{recursive_ai_percent}% build progress)"),
                    Yields::new(0, progress * recursive_ai_percent / 100, 0, 0),
                );
            }
        }
    }
}

/// What an easier AI's handicap takes from a city's Production, Gold and Science at `pct`
/// percent, each rounded to the nearest whole point. Food is not cut.
pub(crate) fn handicap_cut(total: Yields, pct: i32) -> Yields {
    let share = |v: i32| {
        let v = v.max(0);
        ((i64::from(v) * i64::from(pct) + 50) / 100) as i32
    };
    Yields::new(
        0,
        share(total.production),
        share(total.gold),
        share(total.science),
    )
}

/// Everything in a city's yields that doesn't depend on the build (`yields_for_item` adds
/// the rest). The focus and its reason are placeholders. `corrupt` false leaves India's corruption
/// out, to show what it takes.
fn yields_base<const FULL: bool, const NEED_WORKED: bool>(
    state: &GameState,
    city: &City,
    research: Option<TechId>,
    squatted: &[Hex],
    wonders: Option<&[(usize, crate::wonders::Wonder)]>,
    corrupt: bool,
) -> CityYields {
    yields_base_with_tiles::<FULL, NEED_WORKED>(
        state,
        city,
        research,
        squatted,
        wonders,
        corrupt,
        &[],
    )
}

fn yields_base_with_tiles<const FULL: bool, const NEED_WORKED: bool>(
    state: &GameState,
    city: &City,
    research: Option<TechId>,
    squatted: &[Hex],
    wonders: Option<&[(usize, crate::wonders::Wonder)]>,
    corrupt: bool,
    tile_overrides: &[(Hex, crate::state::Tile)],
) -> CityYields {
    let tile_at = |h: Hex| -> Option<&crate::state::Tile> {
        tile_overrides
            .iter()
            .rev()
            .find(|(pos, _)| *pos == h)
            .map(|(_, t)| t)
            .or_else(|| state.map.get(h))
    };
    let owner = state.player(city.owner);
    let knows = |tech| owner.techs.contains(&tech) || research == Some(tech);
    let mut y = YieldsBuilder::<FULL> {
        y: CityYields {
            total: Yields::ZERO,
            sources: Vec::new(),
            worked: if NEED_WORKED {
                worked_tiles_squatted(state, city, squatted)
            } else {
                Vec::new()
            },
            focus: CityFocus::Balanced,
            focus_reason: String::new(),
        },
    };

    if crate::limited_wars::is_occupied(state, city) {
        y.note("Occupied: it pays nobody until Peace settles who owns it");
        return y.y;
    }
    if city.resistance > 0 {
        y.note(|| format!("Resistance after capture ({} turns left)", city.resistance));
        return y.y;
    }

    if FULL && !squatted.is_empty() {
        for h in city
            .pos
            .within_iter(crate::capital_supply::reach_of(state, city))
        {
            if state.map.get(h).is_some_and(|t| t.city == Some(city.id)) && squatted.contains(&h) {
                let barb = denied_by_barbarian(state, h);
                y.note(|| {
                    if barb {
                        format!(
                            "Barbarians hold the tile: it yields nothing at {},{}",
                            h.q, h.r
                        )
                    } else {
                        format!(
                            "Enemy unit holds the tile: it yields nothing at {},{}",
                            h.q, h.r
                        )
                    }
                });
            }
        }
    }

    let center_tile = tile_at(city.pos);
    let center_terrain = center_tile
        .map(|t| data::terrain_yields(owner.faction, t.terrain))
        .unwrap_or(Yields::ZERO);
    y.add("City center", CITY_CENTER_YIELDS + center_terrain);
    if center_tile.is_some_and(crate::state::Tile::has_river) {
        y.add(
            "Fresh water (river)",
            Yields::new(crate::rivers::RIVER_CITY_FOOD, 0, 0, 0),
        );
    }

    let mut tiles = Yields::ZERO;
    let mut river_food = 0;
    let mut resources = Yields::ZERO;
    let mut improvements = Yields::ZERO;
    let mut names = Vec::new();
    let mut imp_names = Vec::new();
    let has_works = state.setup.rule_experiments.industry
        && city.buildings.has_building(BuildingKind::FertilizerWorks);
    let mut farms = 0;
    let mut add_tile_bonus = |tile: &crate::state::Tile, is_centre: bool| {
        if tile.landmark.is_some() {
            return;
        }
        if has_works && !is_centre && working_farm(state, tile) {
            farms += 1;
        }
        let bonus = crate::improvements::tile_improvement_yields(
            state.setup.rule_experiments,
            tile,
            is_centre,
            knows,
        );
        if bonus != Yields::ZERO {
            // A known resource counts as a resource only when its own works (or the city centre)
            // yield it; a mismatched terrain improvement on the deposit (a Farm on Oil) is listed
            // as that improvement.
            if let Some(resource) = tile
                .resource
                .filter(|r| crate::resources::known(state.setup.rule_experiments, *r, knows))
                .filter(|r| is_centre || crate::improvements::has_resource_improvement(tile, *r))
            {
                resources += bonus;
                if FULL {
                    let kind = crate::improvements::kind_for(resource);
                    let upgraded = crate::improvements::upgraded(kind, knows);
                    names.push(if is_centre {
                        crate::resources::name(resource).to_string()
                    } else {
                        format!(
                            "{} ({})",
                            crate::resources::name(resource),
                            crate::improvements::name(kind, upgraded)
                        )
                    });
                }
            } else if let Some(kind) = tile
                .terrain_improvement
                .or_else(|| crate::improvements::terrain_kind(tile.terrain))
            {
                improvements += bonus;
                if FULL {
                    let upgraded = crate::improvements::upgraded(kind, knows);
                    imp_names.push(crate::improvements::name(kind, upgraded).to_string());
                }
            }
        }
    };
    if let Some(tile) = center_tile {
        add_tile_bonus(tile, true);
    }
    if NEED_WORKED {
        for &h in &y.y.worked {
            if let Some(tile) = tile_at(h) {
                add_tile_bonus(tile, false);
                if tile.landmark.is_none() {
                    tiles += data::terrain_yields(owner.faction, tile.terrain);
                    river_food += crate::resources::tile_river_yields(tile).food;
                }
            }
        }
    } else {
        for h in city
            .pos
            .within_iter(crate::capital_supply::reach_of(state, city))
        {
            if h == city.pos {
                continue;
            }
            if let Some(tile) = tile_at(h)
                && tile.city == Some(city.id)
                && (squatted.is_empty() || !squatted.contains(&h))
            {
                add_tile_bonus(tile, false);
                if tile.landmark.is_none() {
                    tiles += data::terrain_yields(owner.faction, tile.terrain);
                    river_food += crate::resources::tile_river_yields(tile).food;
                }
            }
        }
    }
    y.add("Worked tiles", tiles);
    y.add("River tiles", Yields::new(river_food, 0, 0, 0));
    y.add(|| format!("Resources: {}", names.join(", ")), resources);
    y.add(
        || format!("Improvements: {}", imp_names.join(", ")),
        improvements,
    );

    let is_capital = state
        .capital_of(city.owner)
        .is_some_and(|capital| capital.id == city.id);
    let occupied_from = crate::rules::occupation::city_freeze(state, city);
    apply_yields_base_modifiers::<FULL>(
        &state.setup.rule_experiments,
        owner.faction,
        city.population,
        is_capital,
        &city.buildings,
        |building| city.buildings.has_building(building),
        knows,
        || {
            crate::limited_wars::owned_cities(state, city.owner)
                .filter(|other| {
                    other.id != city.id && other.pos.distance(city.pos) <= INDIA_NETWORK_RADIUS
                })
                .count() as i32
        },
        || {
            state
                .capital_of(city.owner)
                .filter(|_| corrupt)
                .map(|cap| cap.pos.distance(city.pos))
        },
        silk_road(state, city),
        recursive_ai_percent(state, owner, research),
        |add_wonder| {
            if let Some(ws) = wonders {
                for &(i, wonder) in ws {
                    if state.map.tiles[i].city == Some(city.id) {
                        add_wonder(wonder);
                    }
                }
            } else {
                for tile in &state.map.tiles {
                    if tile.city != Some(city.id) {
                        continue;
                    }
                    if let Some(wonder) = tile.wonder {
                        add_wonder(wonder);
                    }
                }
            }
        },
        occupied_from.is_some(),
        || {
            let from = occupied_from.expect("occupied");
            format!(
                "Occupied: builds nothing {}",
                crate::rules::occupation::until_peace(state, from)
            )
        },
        &mut y,
        farms,
    );
    y.y
}

/// The empire's Recursive AI bonus in percent. `research` previews a technology as known, or, when
/// Recursive AI is known already, one more repeat of it.
fn recursive_ai_percent(
    state: &GameState,
    owner: &crate::state::Player,
    research: Option<TechId>,
) -> i32 {
    let known = owner.techs.contains(&TechId::RecursiveAi);
    let preview = research == Some(TechId::RecursiveAi);
    crate::recursive_ai::percent(
        state.setup.rule_experiments,
        known || preview,
        owner.recursive_ai.done + i32::from(known && preview),
    )
}

/// Production a turn one more Recursive AI step would add with today's cities and builds.
pub(crate) fn recursive_ai_gain(state: &GameState, p: PlayerId) -> i32 {
    state
        .cities_of(p)
        .map(|city| {
            let squatted = denied_near(state, city);
            let with = |research| {
                city_totals_squatted(state, city, city.producing, research, &squatted).production
            };
            with(Some(TechId::RecursiveAi)) - with(None)
        })
        .sum()
}

/// Whether the Mongols' Silk Road pays in this city.
pub(crate) fn silk_road(state: &GameState, city: &City) -> bool {
    state.player(city.owner).faction == Faction::Mongols
        && crate::roads::joined_to_own_city(state, city)
}

/// Apply all post-tile base city yield modifiers in core's exact order: minimum city Production
/// floor, citizens Science, capital bonus, standing buildings, Germany
/// industry Food, tech bonuses, faction bonuses (Switzerland, India, Mongols), Recursive AI,
/// natural wonders, and occupation freeze. Shared by [`yields_base`] and
/// [`city_totals_from_tiles`].
#[allow(clippy::too_many_arguments)]
fn apply_yields_base_modifiers<'a, const FULL: bool>(
    rules: &crate::experiments::RuleExperiments,
    faction: Faction,
    population: i32,
    is_capital: bool,
    buildings: impl IntoIterator<Item = &'a BuildingKind> + Copy,
    has_building: impl Fn(BuildingKind) -> bool,
    knows: impl Fn(TechId) -> bool,
    india_neighbors: impl FnOnce() -> i32,
    capital_distance: impl FnOnce() -> Option<i32>,
    silk_road: bool,
    recursive_ai_percent: i32,
    for_each_wonder: impl FnOnce(&mut dyn FnMut(crate::wonders::Wonder)),
    occupied: bool,
    occupied_label: impl FnOnce() -> String,
    y: &mut YieldsBuilder<FULL>,
    fertilized_farms: i32,
) {
    // Keep low-production starts moving without accelerating already productive cities.
    // Buildings still add their full output; the final floor survives India modifiers.
    let production_floor = (CITY_MIN_PRODUCTION - y.y.total.production).max(0);
    y.add(MIN_PRODUCTION_LABEL, Yields::new(0, production_floor, 0, 0));

    y.add("Citizens", Yields::new(0, 0, 0, population / 2));
    if is_capital {
        y.add("Capital", Yields::new(0, 2, 0, CAPITAL_BASE_SCIENCE));
    }

    for &b in buildings {
        let mut tier = Some(b);
        while let Some(building) = tier {
            if building == BuildingKind::FertilizerWorks && rules.industry {
                let bonus = Yields::new(fertilized_farms * FOOD_PER_FERTILIZED_FARM, 0, 0, 0);
                y.add(
                    || {
                        format!(
                            "Fertilizer Works ({fertilized_farms} × {FOOD_PER_FERTILIZED_FARM} Food)"
                        )
                    },
                    bonus,
                );
            } else {
                let yields = rules.building_stats_for(faction, building).yields;
                y.add(data::building_name_for(faction, building), yields);
            }
            tier = data::building_predecessor(building);
        }
    }
    if faction == Faction::Germany && !rules.rule_off(FactionRule::GermanyIndustryFood) {
        let mut names = Vec::new();
        let mut count = 0;
        for &built in buildings {
            let mut tier = Some(built);
            let mut family = Vec::new();
            while let Some(building) = tier {
                family.push(building);
                tier = data::building_predecessor(building);
            }
            for building in family
                .into_iter()
                .rev()
                .filter(|b| data::is_production_building(*b))
            {
                count += 1;
                if FULL {
                    names.push(data::building_name_for(faction, building));
                }
            }
        }
        if count > 0 {
            y.add(
                || format!("Industry: −{count} Food ({})", names.join(", ")),
                Yields::new(-count, 0, 0, 0),
            );
        }
    }
    if knows(TechId::Irrigation) {
        y.add("Irrigation", Yields::new(IRRIGATION_FOOD, 0, 0, 0));
    }
    if knows(TechId::FusionPower) {
        y.add("Fusion Power", Yields::new(0, 5, 0, 0));
    }
    if knows(TechId::Philosophy) {
        y.add("Philosophy", Yields::new(0, 0, 0, 1));
    }
    if knows(TechId::CropRotation) && has_building(BuildingKind::Granary) {
        y.add("Crop Rotation: Granary", Yields::new(1, 0, 0, 0));
    }
    let egypt_stripped_workshop = rules.industry && faction == Faction::Egypt && rules.egypt_nile();
    if !egypt_stripped_workshop && knows(TechId::Guilds) && has_building(BuildingKind::Workshop) {
        y.add("Guilds: Workshop", Yields::new(0, 1, 0, 0));
    }
    if !egypt_stripped_workshop
        && knows(TechId::AssemblyLine)
        && has_building(BuildingKind::Factory)
    {
        y.add("Assembly Line: Factory", Yields::new(0, 2, 0, 0));
    }
    if faction == Faction::Egypt && rules.egypt_nile() {
        if knows(TechId::Guilds) && has_building(BuildingKind::Market) {
            y.add("Guilds: Market", Yields::new(0, 0, 1, 0));
        }
        if knows(TechId::AssemblyLine) && has_building(BuildingKind::Bank) {
            y.add("Assembly Line: Bank", Yields::new(0, 0, 1, 0));
        }
    }
    if knows(TechId::PrintingPress) && has_building(BuildingKind::Market) {
        y.add("Printing Press: Market", Yields::new(0, 0, 1, 0));
    }
    if has_building(BuildingKind::Library) {
        // Printing Press adds Science to the Library family.
        if knows(TechId::PrintingPress) {
            y.add("Printing Press", Yields::new(0, 0, 0, 1));
        }
    }
    // Electricity: lit laboratories. +1 Science per University family.
    if knows(TechId::Electricity) && has_building(BuildingKind::University) {
        y.add("Electricity: University", Yields::new(0, 0, 0, 1));
    }

    match faction {
        Faction::Switzerland if !rules.rule_off(FactionRule::SwissTolls) => y.add(
            "Switzerland: tolls",
            Yields::new(0, 0, population / SWISS_TOLL_POPULATION, 0),
        ),
        Faction::India => {
            if !rules.rule_off(FactionRule::IndiaFood) {
                y.add("India network", Yields::new(INDIA_NETWORK_FOOD, 0, 0, 0));
            }
            let neighbors = india_neighbors();
            if neighbors > 0 && !rules.rule_off(FactionRule::IndiaNetwork) {
                let percent = neighbors * INDIA_NETWORK_PERCENT_PER_CITY;
                let bonus = Yields::new(
                    (y.y.total.food * percent + 50) / 100,
                    (y.y.total.production * percent + 50) / 100,
                    0,
                    0,
                );
                y.add(
                    || format!("India: local network (+{}% Food/Production)", percent),
                    bonus,
                );
            }
            if !rules.rule_off(FactionRule::IndiaCorruption)
                && let Some(dist) = capital_distance()
            {
                let beyond = (dist - INDIA_CAPITAL_RADIUS).max(0);
                if beyond > 0 {
                    let office = has_building(BuildingKind::Market)
                        && !rules.rule_off(FactionRule::IndiaOfficeCorruption);
                    let loss = data::india_city_loss_percent(beyond, office);
                    let penalty = y.y.total.percent(100 - loss) - y.y.total;
                    y.add(
                        || {
                            let halved = if office {
                                ", halved by the Revenue Office"
                            } else {
                                ""
                            };
                            format!("{CORRUPTION_LABEL} {dist} tiles from the capital (−{loss}%{halved})")
                        },
                        penalty,
                    );
                }
            }
            y.add(
                MIN_PRODUCTION_LABEL,
                Yields::new(0, (CITY_MIN_PRODUCTION - y.y.total.production).max(0), 0, 0),
            );
        }
        Faction::Mongols if silk_road && !rules.rule_off(FactionRule::MongolsSilkRoad) => {
            y.add("Silk Road", Yields::new(0, 0, data::SILK_ROAD_GOLD, 0));
        }
        _ => {}
    }
    if rules.industry && knows(TechId::ScientificMethod) && has_building(BuildingKind::University) {
        let science = y.y.total.science * data::SCIENTIFIC_METHOD_PERCENT / 100;
        y.add("Scientific Method", Yields::new(0, 0, 0, science));
    }
    // Egypt's comes in `nile`, on what its Food builds.
    if recursive_ai_percent > 0 && !(faction == Faction::Egypt && rules.egypt_nile()) {
        let production = y.y.total.production * recursive_ai_percent / 100;
        y.add(
            || format!("Recursive AI (+{recursive_ai_percent}% Production)"),
            Yields::new(0, production, 0, 0),
        );
    }
    // Landmarks scale from the city's ordinary output, including faction and building bonuses.
    // Use one pre-wonder base for every landmark so two wonders never compound one another.
    let base = y.y.total;
    for_each_wonder(&mut |wonder| {
        let bonus = wonder.bonus(base);
        y.add(|| format!("{} (+25%)", wonder.name()), bonus);
    });
    // Occupation lock: a frozen city makes no Production (Food, Gold and Science stay).
    if occupied {
        let lost = y.y.total.production;
        y.add(occupied_label, Yields::new(0, -lost, 0, 0));
    }
}

/// Pure inputs for [`city_totals_from_tiles`], decoupling core's city-yield arithmetic from
/// `GameState` so client-side forecasts share the exact same formulas and modifier order.
pub struct CityYieldInputs<'a> {
    pub rules: &'a crate::experiments::RuleExperiments,
    pub faction: Faction,
    pub population: i32,
    pub is_capital: bool,
    pub resisting: bool,
    pub occupied: bool,
    pub buildings: &'a [BuildingKind],
    pub wonders: &'a [crate::wonders::Wonder],
    pub india_neighbors: i32,
    pub capital_distance: Option<i32>,
    /// `silk_road`: roads join this Mongol city to another of the empire.
    pub silk_road: bool,
    /// `handicap::Handicap::yields`.
    pub handicap_percent: i32,
    /// `recursive_ai::converts_science`.
    pub converts_science: bool,
    /// `recursive_ai::percent`.
    pub recursive_ai_percent: i32,
    pub science_conversion: ScienceConversion,
    pub tomb_work: bool,
    pub inca_food_upkeep: i32,
    pub corridor_export: i32,
    pub fertilized_farms: i32,
    pub item: Option<ProductionItem>,
    /// The governor picked `item` (`provinces::boosted`).
    pub governor: bool,
}

/// Compute total city yields from pre-summed tile yields (`city center + fresh water + worked
/// tiles + river tiles + resources + improvements`) using the exact same post-tile and per-item
/// modifier pipeline as [`city_totals`].
pub fn city_totals_from_tiles(
    inputs: &CityYieldInputs<'_>,
    tile_totals: Yields,
    knows: impl Fn(TechId) -> bool,
) -> Yields {
    if inputs.resisting {
        return Yields::ZERO;
    }
    let mut y = YieldsBuilder::<false> {
        y: CityYields {
            total: tile_totals,
            sources: Vec::new(),
            worked: Vec::new(),
            focus: CityFocus::Balanced,
            focus_reason: String::new(),
        },
    };
    apply_yields_base_modifiers::<false>(
        inputs.rules,
        inputs.faction,
        inputs.population,
        inputs.is_capital,
        inputs.buildings,
        |building| data::has_building(inputs.buildings, building),
        knows,
        || inputs.india_neighbors,
        || inputs.capital_distance,
        inputs.silk_road,
        inputs.recursive_ai_percent,
        |add_wonder| {
            for &wonder in inputs.wonders {
                add_wonder(wonder);
            }
        },
        inputs.occupied,
        String::new,
        &mut y,
        inputs.fertilized_farms,
    );
    apply_yields_item_modifiers::<false>(
        inputs.rules,
        inputs.faction,
        inputs.population,
        inputs.item,
        inputs.corridor_export,
        inputs.inca_food_upkeep,
        0,
        inputs.handicap_percent,
        inputs.converts_science,
        inputs.recursive_ai_percent,
        inputs.science_conversion,
        inputs.tomb_work,
        inputs.governor,
        &mut y,
    );
    y.y.total
}

/// Gold paid each turn by this empire for its team's active Alliances, by partner. Every empire
/// on both teams pays the same, one for each city of the smallest of them, until the Alliance ends, except on a turn its members are at War with a
/// team close to winning (`diplomacy::upkeep_waived_by`): the waiver is its own line.
pub fn treaty_upkeep(state: &GameState, p: PlayerId) -> Breakdown {
    let mut b = Breakdown::default();
    if state.player(p).faction == Faction::Inca && state.setup.rule_experiments.inca_mita() {
        return b;
    }
    let Some(d) = state.diplomacy.as_ref() else {
        return b;
    };
    let team = state.team_of(p);
    for r in d
        .relations
        .iter()
        .filter(|r| r.security.is_some() && (r.a == team || r.b == team))
    {
        let other = if r.a == team { r.b } else { r.a };
        let kind = crate::diplomacy::TreatyKind::Alliance;
        let upkeep = crate::diplomacy::upkeep_between(state, kind, team, other);
        let partner = crate::diplomacy::empire_label(state, d, &[team], other);
        b.add(format!("{kind:?} with {partner}"), upkeep);
        if let Some(winner) = crate::diplomacy::upkeep_waived_by(state, team, other) {
            b.add(
                format!(
                    "{kind:?} with {partner} (free while at War with {}, close to winning)",
                    crate::diplomacy::empire_label_seen(state, d, &[team], winner)
                ),
                -upkeep,
            );
        }
    }
    b
}

/// Feed the warbands (Celts, rules 101): how many barbarian camps lie within
/// `CELTS_WARBAND_FEED_RADIUS` tiles of one of this empire's cities. Each camp counts once, the
/// Celts' own Raise the Warbands camps included. 0 for every other faction and with the rule off.
pub fn warband_feed_camps(state: &GameState, p: PlayerId) -> i32 {
    if state.player(p).faction != Faction::Celts
        || state
            .setup
            .rule_experiments
            .rule_off(FactionRule::CeltsFeedWarbands)
        || crate::hire::on(state, p)
    {
        return 0;
    }
    let Some(barbarians) = &state.barbarians else {
        return 0;
    };
    barbarians
        .camps
        .iter()
        .filter(|camp| {
            crate::limited_wars::owned_cities(state, p)
                .any(|city| city.pos.distance(camp.pos) <= data::CELTS_WARBAND_FEED_RADIUS)
        })
        .count() as i32
}

/// The breakdown label for the Celts' warband upkeep.
pub fn warband_feed_label(camps: i32) -> String {
    format!(
        "Feeding the warbands ({camps} camp{} × {} Gold)",
        if camps == 1 { "" } else { "s" },
        data::CELTS_WARBAND_FEED_GOLD
    )
}

/// Gold a turn for `units` military units that pay upkeep (`data::pays_upkeep`), the free ones
/// included. `off`: faction rules switched off.
pub fn army_upkeep(off: FactionRuleSet, faction: Faction, units: i32) -> i32 {
    data::paid_military_upkeep_rules(off, faction, (units - FREE_MILITARY_UNITS).max(0))
}

/// Military upkeep and treaty upkeep.
pub fn upkeep(state: &GameState, p: PlayerId) -> i32 {
    upkeep_breakdown(state, p).total
}

/// Round the empire's total paid upkeep up, after faction modifiers and the free allowance.
pub fn upkeep_breakdown(state: &GameState, p: PlayerId) -> Breakdown {
    upkeep_breakdown_with_military(state, p, upkeep_unit_count(state, p) as i32)
}

/// Gold per turn the empire stops paying if one of its `military` upkeep-paying units is
/// disbanded: the same upkeep breakdown with one unit fewer, so the free allowance, faction rates
/// and rounding all apply.
pub fn disband_upkeep_saving(state: &GameState, p: PlayerId, military: i32) -> i32 {
    if military <= 0 {
        return 0;
    }
    upkeep_breakdown_with_military(state, p, military).total
        - upkeep_breakdown_with_military(state, p, military - 1).total
}

/// `upkeep_breakdown`, but with an explicit military count: used to preview the upkeep effect of
/// a unit not yet built (e.g. one more than the player's current, forecast-adjusted count).
pub(crate) fn upkeep_breakdown_with_military(
    state: &GameState,
    p: PlayerId,
    military: i32,
) -> Breakdown {
    if state.player(p).faction == Faction::Inca && state.setup.rule_experiments.inca_mita() {
        return Breakdown::default();
    }
    let paid = (military - FREE_MILITARY_UNITS).max(0);
    let mut b = Breakdown::default();
    b.add(
        "Military units beyond two free (not counting Scouts)",
        paid * UPKEEP_PER_UNIT,
    );
    b.add(
        "Faction",
        army_upkeep(
            state.setup.rule_experiments.faction_rules_off,
            state.player(p).faction,
            military,
        ) - paid * UPKEEP_PER_UNIT,
    );
    b.add("Treaties", treaty_upkeep(state, p).total);
    let camps = warband_feed_camps(state, p);
    if camps > 0 {
        b.add(
            warband_feed_label(camps),
            camps * data::CELTS_WARBAND_FEED_GOLD,
        );
    }
    b
}

/// Food a city needs to grow (`data::growth_threshold`), with its label.
pub fn growth_threshold(city: &City) -> Breakdown {
    let mut b = Breakdown::default();
    b.add(
        if city.population <= 1 {
            "First growth"
        } else {
            "Population growth"
        },
        data::growth_threshold(city.population),
    );
    b
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerIncome {
    /// Sum of all city yields.
    pub cities: Yields,
    pub upkeep: i32,
    /// Net gold per turn, by source.
    pub gold: Breakdown,
    pub science: Breakdown,
}

/// Interest paid at the start of the economy phase: 1 Gold a turn for every 100 Gold held, with no
/// maximum. It is not a city yield, so it does not count toward Power.
pub fn swiss_interest(state: &GameState, p: PlayerId) -> i32 {
    if state.player(p).faction != Faction::Switzerland
        || state
            .setup
            .rule_experiments
            .rule_off(FactionRule::SwissInterest)
    {
        return 0;
    }
    state.player(p).gold.max(0) / SWISS_INTEREST_THRESHOLD
}

/// Public payout at current treasury and population, before the captured city's population falls.
pub fn swiss_capture_bounty(state: &GameState, city: &City) -> i32 {
    if crate::limited_wars::is_occupied(state, city)
        || state.player(city.owner).faction != Faction::Switzerland
        || state
            .setup
            .rule_experiments
            .rule_off(FactionRule::SwissCaptureBounty)
    {
        return 0;
    }
    let total: i32 = crate::limited_wars::owned_cities(state, city.owner)
        .map(|c| c.population)
        .sum();
    if total <= 0 {
        return 0;
    }
    let multiplier = if city.is_capital { 2_i64 } else { 1_i64 };
    ((i64::from(state.player(city.owner).gold.max(0)) * i64::from(city.population) * multiplier)
        / i64::from(total))
    .min(i64::from(state.player(city.owner).gold.max(0))) as i32
}

/// The rows after city income that can change with a production order. Interest stays
/// between research and weariness in the breakdown.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct GoldRates {
    science_to_gold: bool,
    interest: i32,
    weariness: i32,
}

impl GoldRates {
    fn of(state: &GameState, p: PlayerId) -> Self {
        let player = state.player(p);
        let uses_gold = !data::no_gold_rules(
            state.setup.rule_experiments.faction_rules_off,
            player.faction,
        );
        Self {
            science_to_gold: uses_gold
                && crate::recursive_ai::converts_science(player)
                && player.science_conversion == ScienceConversion::Gold,
            interest: swiss_interest(state, p),
            weariness: if uses_gold {
                crate::limited_wars::highest_weariness(state, p)
            } else {
                0
            },
        }
    }

    fn apply(&self, gold: &mut Breakdown, gross: i32, science: i32) {
        let cut = crate::limited_wars::cut_at_weariness(gross, self.weariness);
        if self.science_to_gold {
            gold.add(
                format!(
                    "Research after the last technology: {science} Science → {} Gold",
                    science / 2
                ),
                science / 2,
            );
        }
        gold.add("Switzerland: interest", self.interest);
        gold.add(crate::limited_wars::WEARINESS_ROW, -cut);
    }
}

/// Keep zero earners and city ids. Two cities can have the same name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoldForecast {
    cities: Vec<(CityId, String, i32, i32)>,
    rates: GoldRates,
    fixed: Vec<(String, i32)>,
}

impl GoldForecast {
    pub(crate) fn new(
        state: &GameState,
        p: PlayerId,
        cities: &[crate::view::CityView],
        income: &Breakdown,
    ) -> Option<Self> {
        let mut plan = Self {
            cities: cities
                .iter()
                .filter(|c| c.owner == p)
                .filter_map(|c| {
                    let y = c.detail.as_ref()?.yields.total;
                    Some((c.id, c.name.clone(), y.gold, y.science))
                })
                .collect(),
            rates: GoldRates::of(state, p),
            fixed: Vec::new(),
        };
        // Keep upkeep and signed payments, including zero payments, exactly as shown.
        let prefix = plan.forecast(&Default::default());
        plan.fixed = income.parts.strip_prefix(prefix.parts.as_slice())?.to_vec();
        Some(plan)
    }

    pub fn forecast(&self, changes: &std::collections::BTreeMap<CityId, (i32, i32)>) -> Breakdown {
        let mut result = Breakdown::default();
        let mut science = 0;
        for (id, name, gold, research) in &self.cities {
            let (g, s) = changes.get(id).copied().unwrap_or((*gold, *research));
            result.add(name.clone(), g);
            science += s;
        }
        let gross = result.total;
        self.rates.apply(&mut result, gross, science);
        for (name, amount) in &self.fixed {
            result.add_shown(name.clone(), *amount);
        }
        result
    }
}

pub(crate) fn base_player_income_with_yields(
    state: &GameState,
    p: crate::types::PlayerId,
    city_yields: &std::collections::BTreeMap<crate::types::CityId, Yields>,
) -> PlayerIncome {
    base_player_income_inner(state, p, Some(city_yields), &[])
}

fn base_player_income_inner(
    state: &GameState,
    p: crate::types::PlayerId,
    city_yields: Option<&std::collections::BTreeMap<crate::types::CityId, Yields>>,
    wonders: &[(usize, crate::wonders::Wonder)],
) -> PlayerIncome {
    let mut cities = Yields::ZERO;
    let mut gold = Breakdown::default();
    let mut science = Breakdown::default();
    let mut denials: Option<Vec<Hex>> = None;
    // A project earns only on the Production its city has left, or has received (`capital_supply`).
    let supplied = match city_yields {
        None => supplied_yields(state, p, wonders),
        Some(_) => None,
    };
    let city_yields = city_yields.or(supplied.as_ref());
    for c in state.cities_of(p) {
        let y = match city_yields {
            Some(map) => map.get(&c.id).copied().unwrap_or_else(|| {
                let d = denials.get_or_insert_with(|| denial_sources(state, p));
                city_totals_with_wonders_and_denials(state, c, wonders, d)
            }),
            None => {
                let d = denials.get_or_insert_with(|| denial_sources(state, p));
                city_totals_with_wonders_and_denials(state, c, wonders, d)
            }
        };
        cities += y;
        gold.add(c.name.clone(), y.gold);
        science.add(c.name.clone(), y.science);
    }
    let upkeep = upkeep(state, p);
    GoldRates::of(state, p).apply(&mut gold, cities.gold, science.total);
    let treaties = treaty_upkeep(state, p);
    let feed_camps = warband_feed_camps(state, p);
    let feed = feed_camps * data::CELTS_WARBAND_FEED_GOLD;
    gold.add("Unit upkeep", treaties.total + feed - upkeep);
    for (label, amount) in treaties.parts {
        gold.add(format!("Treaty upkeep: {label}"), -amount);
    }
    if feed > 0 {
        gold.add(warband_feed_label(feed_camps), -feed);
    }
    PlayerIncome {
        cities,
        upkeep,
        gold,
        science,
    }
}

/// The Gold that changes hands each turn under signed terms, as paid in one turn.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct GoldPaid {
    /// One amount for each of `DiplomacyState::concessions`.
    pub peace: Vec<i32>,
    /// One amount for each of `DiplomacyState::gpt_deals`.
    pub deals: Vec<i32>,
}

/// What each of `state.diplomacy.gpt_deals` pays this turn: see [`gold_transfers`].
#[cfg(test)]
pub(crate) fn effective_gpt_transfers(
    state: &GameState,
    available: impl Fn(crate::types::PlayerId) -> i64,
) -> Vec<i32> {
    gold_transfers(state, None, available).deals
}

/// Actual Gold transferred this turn under each Peace that asked for Gold each turn, and then under
/// each active GPT deal. Each payer's payments are capped by `available(payer).max(0)`, its treasury
/// and income after upkeep: Peace terms first, the oldest first, then deals in their order. So no
/// Gold is ever created from nothing when a payer is insolvent, no payment bankrupts it, and nothing
/// received this turn pays anyone.
pub(crate) fn gold_transfers(
    state: &GameState,
    viewer: Option<crate::types::PlayerId>,
    available: impl Fn(crate::types::PlayerId) -> i64,
) -> GoldPaid {
    let Some(d) = state.diplomacy.as_ref() else {
        return GoldPaid::default();
    };
    let mut remaining: std::collections::BTreeMap<crate::types::PlayerId, i64> =
        std::collections::BTreeMap::new();
    let mut peace = vec![0; d.concessions.len()];
    for (i, due) in crate::concessions::gold_due(state, d) {
        let payer = d.concessions[i].terms.payer;
        let avail = remaining
            .entry(payer)
            .or_insert_with(|| available(payer).max(0));
        let paid = i64::from(due).min(*avail) as i32;
        *avail -= i64::from(paid);
        peace[i] = paid;
    }
    let mut out = Vec::with_capacity(d.gpt_deals.len());
    for deal in &d.gpt_deals {
        if deal.turns_left == 0
            || deal.gold_per_turn <= 0
            || !state.player(deal.from).alive
            || !state.player(deal.to).alive
            || !crate::roads::commercial_connected_inner(state, deal.from, deal.to, viewer)
        {
            out.push(0);
            continue;
        }
        let avail = remaining
            .entry(deal.from)
            .or_insert_with(|| available(deal.from).max(0));
        let paid = i64::from(deal.gold_per_turn).min(*avail).max(0) as i32;
        *avail -= i64::from(paid);
        out.push(paid);
    }
    GoldPaid { peace, deals: out }
}

/// Whether Gold is due each turn under any signed terms, to or from `p` if it is given.
fn gold_flows(d: &crate::diplomacy::DiplomacyState, p: Option<crate::types::PlayerId>) -> bool {
    let party = |a, b| p.is_none_or(|p| a == p || b == p);
    (d.gpt_deals.iter()).any(|g| g.turns_left > 0 && g.gold_per_turn > 0 && party(g.from, g.to))
        || (d.concessions.iter())
            .any(|r| r.gold_stream().is_some() && party(r.terms.payer, r.terms.recipient))
}

pub fn player_income(state: &GameState, p: crate::types::PlayerId) -> PlayerIncome {
    let wonders = map_wonders(state);
    player_income_with_wonders(state, p, &wonders)
}

/// What a proposal is checked against: income by the viewer's known routes and revealed blockers.
/// The view shows [`player_income`] instead, what the running deals really pay.
pub fn player_income_visible(state: &GameState, p: crate::types::PlayerId) -> PlayerIncome {
    player_income_with_wonders_and_yields(state, p, &map_wonders(state), None, Some(p))
}

/// The rows of `p`'s Gold income for what it pays and gets under signed terms. What a Peace brings in
/// is only what `p` can expect (`Record::gold_expected`): the payer's income is private.
fn apply_gold_paid(
    state: &GameState,
    p: crate::types::PlayerId,
    d: &crate::diplomacy::DiplomacyState,
    transfers: &GoldPaid,
    income: &mut PlayerIncome,
) {
    for (i, due) in crate::concessions::gold_due(state, d) {
        let r = &d.concessions[i];
        let (other, amount) = if r.terms.payer == p {
            (r.terms.recipient, -transfers.peace[i])
        } else if r.terms.recipient == p {
            (r.terms.payer, r.gold_expected())
        } else {
            continue;
        };
        let people = data::faction_name(state.player(other).faction);
        let mut label = format!("Peace terms with {people}");
        if amount.abs() < due {
            label += &format!(" ({due} agreed)");
        }
        // A payment that comes to nothing still says so.
        income.gold.add_shown(label, amount);
    }
    for (deal, &paid) in d.gpt_deals.iter().zip(&transfers.deals) {
        if paid <= 0 {
            continue;
        }
        let turns = if deal.turns_left == 1 {
            "turn"
        } else {
            "turns"
        };
        if deal.from == p {
            income.gold.add(
                format!(
                    "Deal to {} ({} {turns} left)",
                    data::faction_name(state.player(deal.to).faction),
                    deal.turns_left
                ),
                -paid,
            );
        } else if deal.to == p {
            income.gold.add(
                format!(
                    "Deal from {} ({} {turns} left)",
                    data::faction_name(state.player(deal.from).faction),
                    deal.turns_left
                ),
                paid,
            );
        }
    }
}

pub(crate) fn player_income_with_wonders(
    state: &GameState,
    p: crate::types::PlayerId,
    wonders: &[(usize, crate::wonders::Wonder)],
) -> PlayerIncome {
    player_income_with_wonders_and_yields(state, p, wonders, None, None)
}

/// `player_income_with_wonders`, accounting for `corridor_out` Production exported from donor
/// cities running projects (so forecasts conserve project Gold/Science/Food without leaking
/// fog-of-war data).
pub(crate) fn player_income_with_exports(
    state: &GameState,
    p: crate::types::PlayerId,
    wonders: &[(usize, crate::wonders::Wonder)],
    corridor_out: &std::collections::BTreeMap<crate::types::CityId, i32>,
) -> PlayerIncome {
    let city_yields = yields_with_exports(state, p, wonders, corridor_out);
    player_income_with_wonders_and_yields(state, p, wonders, Some(&city_yields), None)
}

/// The same with the Gold paid under signed terms as measured.
pub(crate) fn player_income_with_payments(
    state: &GameState,
    p: crate::types::PlayerId,
    corridor_out: &std::collections::BTreeMap<crate::types::CityId, i32>,
    paid: &GoldPaid,
) -> PlayerIncome {
    let wonders = map_wonders(state);
    let yields = yields_with_exports(state, p, &wonders, corridor_out);
    let mut income = base_player_income_inner(state, p, Some(&yields), &wonders);
    if let Some(d) = state.diplomacy.as_ref() {
        apply_gold_paid(state, p, d, paid, &mut income);
    }
    income
}

/// Whether `p` runs a project whose yield falls when its Production goes to another city.
pub(crate) fn may_export_a_project(state: &GameState, p: crate::types::PlayerId) -> bool {
    (state.setup.rule_experiments.industry || crate::capital_supply::capital(state, p).is_some())
        && state.cities_of(p).any(|c| {
            matches!(c.producing, Some(ProductionItem::Project { project })
                if project != crate::types::IndustryProject::Grow)
        })
}

/// What signed terms pay when the turn resolves with no orders: a payer's project earns
/// nothing on the Production its corridors really carry off. For `deal_start` only.
pub(crate) fn settled_gold_transfers(state: &GameState) -> GoldPaid {
    let wonders = map_wonders(state);
    gold_transfers(state, None, |payer| {
        let none = Default::default();
        let mut yields = yields_with_exports(state, payer, &wonders, &none);
        if may_export_a_project(state, payer) {
            let corridors = crate::industry::corridors_for_player(state, payer, &yields);
            let mut exports = crate::industry::transfers_from_corridors(&corridors).1;
            let sent = crate::capital_supply::production(state, payer, &yields);
            crate::capital_supply::add(&mut exports, &sent);
            yields = yields_with_exports(state, payer, &wonders, &exports);
        }
        let base = base_player_income_inner(state, payer, Some(&yields), &wonders);
        i64::from(state.player(payer).gold) + i64::from(base.gold.total)
    })
}

/// What `p`'s cities make when half of it goes to the capital first (`capital_supply`), which changes
/// what their projects earn. None for every other empire.
pub(crate) fn supplied_yields(
    state: &GameState,
    p: crate::types::PlayerId,
    wonders: &[(usize, crate::wonders::Wonder)],
) -> Option<std::collections::BTreeMap<crate::types::CityId, Yields>> {
    let sent = crate::industry::seen_supply(state, p);
    (!sent.is_empty()).then(|| yields_with_exports(state, p, wonders, &sent))
}

fn yields_with_exports(
    state: &GameState,
    p: crate::types::PlayerId,
    wonders: &[(usize, crate::wonders::Wonder)],
    corridor_out: &std::collections::BTreeMap<crate::types::CityId, i32>,
) -> std::collections::BTreeMap<crate::types::CityId, Yields> {
    let denials = denial_sources(state, p);
    state
        .cities_of(p)
        .map(|c| {
            let exported = corridor_out.get(&c.id).copied().unwrap_or(0);
            (
                c.id,
                city_totals_with_wonders_denials_and_export(state, c, wonders, &denials, exported),
            )
        })
        .collect()
}

fn player_income_with_wonders_and_yields(
    state: &GameState,
    p: crate::types::PlayerId,
    wonders: &[(usize, crate::wonders::Wonder)],
    city_yields: Option<&std::collections::BTreeMap<crate::types::CityId, Yields>>,
    viewer: Option<crate::types::PlayerId>,
) -> PlayerIncome {
    let mut income = base_player_income_inner(state, p, city_yields, wonders);
    if let Some(d) = state.diplomacy.as_ref()
        && gold_flows(d, Some(p))
    {
        let transfers = gold_transfers(state, viewer, |payer| {
            let base = if payer == p {
                income.gold.total
            } else {
                base_player_income_inner(state, payer, None, wonders)
                    .gold
                    .total
            };
            i64::from(state.player(payer).gold) + i64::from(base)
        });
        apply_gold_paid(state, p, d, &transfers, &mut income);
    }
    income
}

/// Compute `player_income_with_wonders` for every alive player once, sharing base incomes
/// across GPT-transfer solvency checks so `public_view` and `build_player_view` avoid repeating
/// full-empire city-yield passes.
pub(crate) fn player_incomes_all(
    state: &GameState,
    wonders: &[(usize, crate::wonders::Wonder)],
) -> Vec<Option<PlayerIncome>> {
    let mut incomes: Vec<Option<PlayerIncome>> = state
        .players
        .iter()
        .map(|p| {
            p.alive
                .then(|| base_player_income_inner(state, p.id, None, wonders))
        })
        .collect();
    if let Some(d) = state.diplomacy.as_ref()
        && gold_flows(d, None)
    {
        let transfers = gold_transfers(state, None, |payer| {
            let base = incomes
                .get(payer.0 as usize)
                .and_then(Option::as_ref)
                .map_or_else(
                    || {
                        base_player_income_inner(state, payer, None, wonders)
                            .gold
                            .total
                    },
                    |inc| inc.gold.total,
                );
            i64::from(state.player(payer).gold) + i64::from(base)
        });
        for (p, slot) in state.players.iter().zip(incomes.iter_mut()) {
            if let Some(income) = slot.as_mut() {
                apply_gold_paid(state, p.id, d, &transfers, income);
            }
        }
    }
    incomes
}

/// Whether `o` is alive and knows `tech` from research. A faction that skipped it
/// (`data::skipped_techs`) never researched it.
fn researched(state: &GameState, o: &crate::state::Player, tech: TechId) -> bool {
    o.alive
        && o.techs.contains(&tech)
        && !data::tech_skipped(state.setup.rule_experiments, o.faction, tech)
}

/// Other living empires that know a tech: a public count. Only those joined by a trade road make
/// it cheaper (`tech_teachers`).
pub fn tech_known_by(state: &GameState, p: crate::types::PlayerId, tech: TechId) -> i32 {
    (state.players.iter())
        .filter(|o| o.id != p && researched(state, o, tech))
        .count() as i32
}

/// The empires that make `tech` cheaper for `p`: those that know it and are joined to `p` by an
/// open trade road.
pub(crate) fn tech_teachers(
    state: &GameState,
    roads: &crate::roads::TradeRoads,
    p: crate::types::PlayerId,
    tech: TechId,
) -> Vec<crate::types::PlayerId> {
    (roads.joined(p).iter().copied())
        .filter(|&o| researched(state, state.player(o), tech))
        .collect()
}

/// Science cost of a tech for a player on this state's own roads.
pub fn tech_cost(state: &GameState, p: crate::types::PlayerId, tech: TechId) -> Breakdown {
    let roads = crate::roads::TradeRoads::of(state);
    let teachers = tech_teachers(state, &roads, p, tech).len() as i32;
    tech_cost_from(state, p, tech, teachers)
}

/// The percent that `others` who teach a technology (`tech_teachers`) take off its listed cost, Education's part included.
pub(crate) fn diffusion_percent(others: i32, has_education: bool) -> i32 {
    let further = if others > 0 && has_education {
        data::EDUCATION_DIFFUSION_PERCENT
    } else {
        0
    };
    (others * TECH_DIFFUSION_PER_EMPIRE).min(TECH_DIFFUSION_MAX) + further
}

/// Science cost of a tech for a player: the base cost, less tech diffusion for each of the
/// `others` that teach it (`tech_teachers`), up to `TECH_DIFFUSION_MAX`.
pub(crate) fn tech_cost_from(
    state: &GameState,
    p: crate::types::PlayerId,
    tech: TechId,
    others: i32,
) -> Breakdown {
    let base = data::tech_stats(state.setup.rule_experiments, tech).cost;
    let pct = (others * TECH_DIFFUSION_PER_EMPIRE).min(TECH_DIFFUSION_MAX);
    // Round the discounted cost, not the discount.
    let discounted = base * (100 - pct) / 100;
    let mut b = Breakdown::default();
    b.add("Listed cost", base);
    b.add(
        match others {
            1 => "Tech diffusion (1 empire joined by road knows it)".into(),
            n => format!("Tech diffusion ({n} empires joined by road know it)"),
        },
        discounted - base,
    );
    // Education: scholars read abroad. A technology with any diffusion discount costs a further 5%
    // of its listed cost less.
    if others > 0 && state.player(p).techs.contains(&TechId::Education) {
        let further = base * (100 - pct - data::EDUCATION_DIFFUSION_PERCENT) / 100;
        b.add(
            format!(
                "Education (a further {}%)",
                data::EDUCATION_DIFFUSION_PERCENT
            ),
            further - discounted,
        );
    }
    if state.setup.rule_experiments.city_research {
        let extra = (crate::limited_wars::owned_cities(state, p).count() as i32 - 2).max(0);
        b.add(
            format!("City research (+5% per city beyond two: {extra})"),
            (b.total * extra * 5 + 99) / 100,
        );
    }
    if let Some(percent) = state.setup.rule_experiments.tech_cost_percent {
        let discounted = b.total * i32::from(percent) / 100;
        b.add(
            format!("Experimental tech cost ({percent}%)"),
            discounted - b.total,
        );
    }
    b
}

/// Total science cost of `tech` for `p` without allocating `Breakdown::parts`, given precomputed
/// `others` (how many `tech_teachers`) and `extra_cities`.
pub(crate) fn tech_cost_total(
    state: &GameState,
    p: crate::types::PlayerId,
    tech: TechId,
    others: i32,
    has_education: bool,
    extra_cities: i32,
) -> i32 {
    let base = data::tech_stats(state.setup.rule_experiments, tech).cost;
    let mut total = base * (100 - diffusion_percent(others, has_education)) / 100;
    if state.setup.rule_experiments.city_research {
        total += (total * extra_cities * 5 + 99) / 100;
    }
    if let Some(percent) = state.setup.rule_experiments.tech_cost_percent {
        total = total * i32::from(percent) / 100;
    }
    debug_assert_eq!(total, tech_cost_from(state, p, tech, others).total);
    total
}

/// Whether the player may research `tech` now. It is unknown, and its prerequisites and every
/// technology two or more eras back are known (`crate::eras`).
pub fn tech_available(state: &GameState, p: crate::types::PlayerId, tech: TechId) -> bool {
    crate::eras::researchable(state.setup.rule_experiments, state.player(p), tech)
}

/// Number of additional cities and live Settlers beyond the first, used to scale Settler cost.
pub fn settler_scale_count(state: &GameState, owner: crate::types::PlayerId) -> i32 {
    let cities = crate::limited_wars::owned_cities(state, owner).count();
    let settlers = state
        .units_of(owner)
        .filter(|u| u.kind == UnitKind::Settler)
        .count();
    (cities + settlers).saturating_sub(1) as i32
}

/// Production cost of an item for this city's owner. Settlers get pricier with each additional
/// city or live Settler currently owned; an empire's first Settler costs
/// `data::FIRST_SETTLER_PERCENT` of its price.
pub fn production_cost(
    state: &GameState,
    owner: crate::types::PlayerId,
    item: ProductionItem,
) -> i32 {
    production_cost_after(state, owner, item, settler_scale_for(state, owner, item))
}

/// `settler_scale_count` for the price of `item`. Only a Settler's price reads it, so other items
/// skip the count.
fn settler_scale_for(
    state: &GameState,
    owner: crate::types::PlayerId,
    item: ProductionItem,
) -> i32 {
    let settler = ProductionItem::Unit {
        unit: UnitKind::Settler,
    };
    if item == settler {
        settler_scale_count(state, owner)
    } else {
        0
    }
}

/// The first-Settler discount on a Settler's otherwise final price (0 for other items).
fn first_settler_discount(item: ProductionItem, trained: i32, cost: i32) -> i32 {
    if trained == 0
        && item
            == (ProductionItem::Unit {
                unit: UnitKind::Settler,
            })
    {
        cost * data::FIRST_SETTLER_PERCENT / 100 - cost
    } else {
        0
    }
}

/// Authoritative Production cost of a Settler given `rules`, `faction`, whether the empire
/// knows `TechId::MilitaryScience`, and `scale = (cities + live_settlers).saturating_sub(1)`.
/// `production_cost` for a Settler.
pub fn settler_production_cost_for(
    rules: &crate::experiments::RuleExperiments,
    faction: Faction,
    has_military_science: bool,
    scale: i32,
) -> i32 {
    let item = ProductionItem::Unit {
        unit: UnitKind::Settler,
    };
    let base = rules.base_production_cost(faction, item) + rules.settler_cost_step() * scale;
    let full = if faction == Faction::Sparta && !rules.rule_off(FactionRule::SpartaPremium) {
        (base * 3 + 1) / 2
    } else {
        base
    };
    let discounted = if has_military_science {
        full * 90 / 100
    } else {
        full
    };
    discounted + first_settler_discount(item, scale, discounted)
}

/// Authoritative Production cost of `item` given `(rules, faction, has_military_science,
/// settler_scale, is_repair)`. Shared by [`production_cost`] and client-side production
/// projections.
pub fn production_cost_for(
    rules: &crate::experiments::RuleExperiments,
    faction: Faction,
    has_military_science: bool,
    item: ProductionItem,
    settler_scale: i32,
    is_repair: bool,
) -> i32 {
    if item
        == (ProductionItem::Unit {
            unit: UnitKind::Settler,
        })
    {
        return settler_production_cost_for(rules, faction, has_military_science, settler_scale);
    }
    if matches!(item, ProductionItem::Project { .. }) {
        return 0;
    }
    let faction_cost = rules.base_production_cost(faction, item);
    let full = if sparta_nonmilitary_premium_for(rules, faction, item) {
        (faction_cost * 3 + 1) / 2
    } else if mongols_horse_discount_for(rules, faction, item) {
        faction_cost * MONGOLS_HORSE_COST_PERCENT / 100
    } else if russia_conscription_applies_for(rules, faction, item) {
        faction_cost * rules.russia_cost_percent() / 100
    } else {
        faction_cost
    };
    let full = if is_repair { full / 2 } else { full };
    if has_military_science
        && matches!(item, ProductionItem::Unit { unit } if data::unit_class(unit) != Some(UnitClass::Air))
    {
        full * 90 / 100
    } else {
        full
    }
}

/// `production_cost` as if the owner had trained `trained` Settlers.
fn production_cost_after(
    state: &GameState,
    owner: crate::types::PlayerId,
    item: ProductionItem,
    trained: i32,
) -> i32 {
    let player = state.player(owner);
    let is_repair = matches!(
        item,
        ProductionItem::Improvement { improvement, tile }
            if crate::improvements::is_repair_kind(state, tile, improvement)
    );
    production_cost_for(
        &state.setup.rule_experiments,
        player.faction,
        player.techs.contains(&TechId::MilitaryScience),
        item,
        trained,
        is_repair,
    )
}

fn undiscounted_production_cost(
    state: &GameState,
    owner: crate::types::PlayerId,
    item: ProductionItem,
    trained: i32,
) -> i32 {
    if matches!(item, ProductionItem::Project { .. }) {
        return 0;
    }
    let player = state.player(owner);
    let faction_cost = state
        .setup
        .rule_experiments
        .base_production_cost(player.faction, item)
        + if item
            == (ProductionItem::Unit {
                unit: UnitKind::Settler,
            })
        {
            state.setup.rule_experiments.settler_cost_step() * trained
        } else {
            0
        };
    let full = if sparta_nonmilitary_premium(state, owner, item) {
        (faction_cost * 3 + 1) / 2
    } else if mongols_horse_discount(state, owner, item) {
        faction_cost * MONGOLS_HORSE_COST_PERCENT / 100
    } else if russia_conscription_applies(state, owner, item) {
        faction_cost * state.setup.rule_experiments.russia_cost_percent() / 100
    } else {
        faction_cost
    };
    let full = if matches!(item, ProductionItem::Improvement { improvement, tile } if crate::improvements::is_repair_kind(state, tile, improvement))
    {
        full / 2
    } else {
        full
    };
    if military_science_discount(state, owner, item) {
        full * 90 / 100
    } else {
        full
    }
}

/// The Mongols pay this percent of the listed Production (and therefore Gold) price for
/// pre-Modern horse-mounted units (#463: 33% off, integer floor).
pub const MONGOLS_HORSE_COST_PERCENT: i32 = 67;

fn mongols_horse_discount_for(
    rules: &crate::experiments::RuleExperiments,
    faction: Faction,
    item: ProductionItem,
) -> bool {
    faction == Faction::Mongols
        && !rules.rule_off(FactionRule::MongolsHorseDiscount)
        && matches!(item, ProductionItem::Unit { unit } if data::is_horse_mounted(unit))
}

/// The Mongols' 33% discount applies to pre-Modern horse-mounted units (`data::is_horse_mounted`:
/// Horseman, Cataphract, Keshig, Cuirassier and Cavalry), naturally expiring at Early Tank.
pub fn mongols_horse_discount(
    state: &GameState,
    owner: crate::types::PlayerId,
    item: ProductionItem,
) -> bool {
    mongols_horse_discount_for(
        &state.setup.rule_experiments,
        state.player(owner).faction,
        item,
    )
}

/// State-free [`russia_conscription_applies`].
pub fn russia_conscription_applies_for(
    rules: &crate::experiments::RuleExperiments,
    faction: Faction,
    item: ProductionItem,
) -> bool {
    faction == Faction::Russia
        && !rules.rule_off(FactionRule::RussiaConscription)
        && matches!(item, ProductionItem::Unit { unit } if data::is_conscript_unit(unit))
}

/// Russia's Mass Conscription (#1217): halves Production (and Gold) cost of land military units
/// (a quarter of it under `RuleExperiments::peoples_test`)
/// (Melee, Ranged, Mounted; not Scouts, Settlers, or Aircraft), requires city population >= 2,
/// and consumes 1 population on completion or purchase.
pub fn russia_conscription_applies(
    state: &GameState,
    owner: crate::types::PlayerId,
    item: ProductionItem,
) -> bool {
    russia_conscription_applies_for(
        &state.setup.rule_experiments,
        state.player(owner).faction,
        item,
    )
}

/// State-free [`consumes_population`].
pub fn consumes_population_for(
    rules: &crate::experiments::RuleExperiments,
    faction: Faction,
    item: ProductionItem,
) -> bool {
    item == ProductionItem::Unit {
        unit: UnitKind::Settler,
    } || russia_conscription_applies_for(rules, faction, item)
}

/// For a view field that is left out when it is 1, as it is in every game without Conscripts.
pub(crate) fn one() -> i32 {
    1
}

pub(crate) fn is_one(n: &i32) -> bool {
    *n == 1
}

/// The units that one build or purchase of `item` gives: two Conscripts (`data::is_conscript_rules`),
/// else one.
pub fn units_made(
    rules: &crate::experiments::RuleExperiments,
    faction: Faction,
    item: ProductionItem,
) -> i32 {
    match item {
        ProductionItem::Unit { unit }
            if data::is_conscript_rules(rules.fighting_rules(), faction, unit) =>
        {
            data::CONSCRIPTS_PER_BUILD
        }
        _ => 1,
    }
}

/// The city population that completing or buying `item` takes: one for each unit that
/// `consumes_population_for` covers.
pub fn population_taken_for(
    rules: &crate::experiments::RuleExperiments,
    faction: Faction,
    item: ProductionItem,
) -> i32 {
    if consumes_population_for(rules, faction, item) {
        units_made(rules, faction, item)
    } else {
        0
    }
}

/// The population a city needs so that `item` leaves at least 1.
pub fn min_population(
    state: &GameState,
    owner: crate::types::PlayerId,
    item: ProductionItem,
) -> i32 {
    1 + population_taken_for(
        &state.setup.rule_experiments,
        state.player(owner).faction,
        item,
    )
}

/// Whether completing or buying `item` consumes city population (`population_taken_for`).
pub fn consumes_population(
    state: &GameState,
    owner: crate::types::PlayerId,
    item: ProductionItem,
) -> bool {
    consumes_population_for(
        &state.setup.rule_experiments,
        state.player(owner).faction,
        item,
    )
}

pub(crate) fn military_science_discount(
    state: &GameState,
    owner: crate::types::PlayerId,
    item: ProductionItem,
) -> bool {
    state.player(owner).techs.contains(&TechId::MilitaryScience)
        && matches!(item, ProductionItem::Unit { unit } if data::unit_class(unit) != Some(UnitClass::Air))
}

fn sparta_nonmilitary_premium_for(
    rules: &crate::experiments::RuleExperiments,
    faction: Faction,
    item: ProductionItem,
) -> bool {
    faction == Faction::Sparta
        && !rules.rule_off(FactionRule::SpartaPremium)
        && !matches!(item, ProductionItem::Unit { unit } if data::unit_stats(unit).military)
        && !matches!(item, ProductionItem::Building { building } if data::building_stats(building).war_building)
}

/// The Sparta surcharge applies to civilian production, every Settler included, except
/// war buildings.
pub fn sparta_nonmilitary_premium(
    state: &GameState,
    owner: crate::types::PlayerId,
    item: ProductionItem,
) -> bool {
    sparta_nonmilitary_premium_for(
        &state.setup.rule_experiments,
        state.player(owner).faction,
        item,
    )
}

/// A purchased item's quoted cost stays fixed until it completes or the purchase is forfeited.
pub fn city_production_cost(state: &GameState, city: &City, item: ProductionItem) -> i32 {
    if item == crate::rules::cities::WALLS && city.wall_tier() > 0 {
        let full = production_cost(state, city.owner, item);
        let max = city.walls_max_hp();
        // A full wall can still be reinforced in anticipation of damage.
        return ((city.walls_damage * full - city.walls_fraction + max - 1) / max).max(1);
    }
    city.bought.as_ref().filter(|b| b.item == item).map_or_else(
        || {
            if item
                == (ProductionItem::Building {
                    building: BuildingKind::UpgradeWalls,
                })
            {
                data::upgrade_walls_cost(city.walls_upgrades)
            } else {
                production_cost(state, city.owner, item)
            }
        },
        |b| b.cost,
    )
}

/// The base Gold rate a purchase costs this empire, in percent of the Production price: 175 for
/// the Swiss (`swiss_cheap_buys`), 200 for everyone else. Banking's discount applies alongside
/// this rate before final Gold rounding (`buy_discount_percent`, `buy_gold_price`).
pub fn buy_percent(state: &GameState, owner: PlayerId) -> i32 {
    if state.player(owner).faction == Faction::Switzerland
        && !state
            .setup
            .rule_experiments
            .rule_off(FactionRule::SwissCheapBuys)
    {
        SWISS_BUY_PERCENT
    } else {
        BUY_COST_PERCENT
    }
}

/// Percentage discount applied to production Gold purchases (`BANKING_BUY_DISCOUNT_PERCENT` once
/// Banking is researched, 0 otherwise).
pub fn buy_discount_percent(state: &GameState, owner: PlayerId) -> i32 {
    if state.player(owner).techs.contains(&TechId::Banking) {
        BANKING_BUY_DISCOUNT_PERCENT
    } else {
        0
    }
}

/// Final Gold price for `production` at `gold_percent` and `discount_percent`, carrying the exact
/// combined multiplier through to final integer rounding so e.g. Swiss 175% × 90% (= 157.5%)
/// yields 315 Gold on a 200-Production item rather than truncating 157.5% to 157% (314 Gold).
pub fn buy_gold_price(production: i32, gold_percent: i32, discount_percent: i32) -> i32 {
    (i64::from(production) * i64::from(gold_percent) * i64::from(100 - discount_percent) / 10_000)
        as i32
}

/// Final Gold price for `production` for `owner`.
pub fn buy_price_for(state: &GameState, owner: PlayerId, production: i32) -> i32 {
    buy_gold_price(
        production,
        buy_percent(state, owner),
        buy_discount_percent(state, owner),
    )
}

fn is_zero_i32(v: &i32) -> bool {
    *v == 0
}

/// Items that can never be bought, only produced: initial Walls, the Walls of Constantinople and
/// world wonders (and the retired Heir).
pub fn is_unbuyable(item: ProductionItem) -> bool {
    item == (ProductionItem::Unit {
        unit: UnitKind::HeirToTheThrone,
    }) || item
        == (ProductionItem::Building {
            building: BuildingKind::WallsOfConstantinople,
        })
        || matches!(item, ProductionItem::Building { building } if data::building_family(building) == BuildingKind::Walls)
        || data::is_great_work_item(item)
}

/// Full-price quote for the active item (a separate copy for units).
pub fn buy_cost(state: &GameState, city: &City) -> Option<i32> {
    buy_cost_for(state, city, city.producing?)
}

/// Full faction-adjusted production cost at this turn, never discounted by stored progress.
/// Affordability and temporary blockers are reported separately so the price stays visible.
pub fn buy_cost_for(state: &GameState, city: &City, item: ProductionItem) -> Option<i32> {
    if matches!(item, ProductionItem::Project { .. }) || is_unbuyable(item) {
        return None;
    }
    if !can_produce(state, city, item) {
        return None;
    }
    buy_cost_for_legal(state, city, item)
}

/// Like [`buy_cost_for`], when the caller has already verified `can_produce(state, city, item)`
/// (such as `city_detail`'s legal option list).
pub(crate) fn buy_cost_for_legal(
    state: &GameState,
    city: &City,
    item: ProductionItem,
) -> Option<i32> {
    buy_cost_for_legal_with_cost(
        state,
        city,
        item,
        None,
        buy_percent(state, city.owner),
        buy_discount_percent(state, city.owner),
    )
}

/// Authoritative Production cost of `item` for a city with `walls_upgrades`, handling
/// `UpgradeWalls` via [`data::upgrade_walls_cost`] and all other items via [`production_cost_for`].
pub fn city_item_production_cost_for(
    rules: &crate::experiments::RuleExperiments,
    faction: Faction,
    has_military_science: bool,
    walls_upgrades: u8,
    item: ProductionItem,
    settler_scale: i32,
    is_repair: bool,
) -> i32 {
    if item
        == (ProductionItem::Building {
            building: BuildingKind::UpgradeWalls,
        })
    {
        data::upgrade_walls_cost(walls_upgrades)
    } else {
        production_cost_for(
            rules,
            faction,
            has_military_science,
            item,
            settler_scale,
            is_repair,
        )
    }
}

/// Authoritative Gold purchase price of a legal `item` (or `None` for projects and unbuyable
/// items). Shared by core's [`buy_cost_for_legal_with_cost`] and client-side projections.
#[allow(clippy::too_many_arguments)]
pub fn buy_item_gold_cost_for(
    rules: &crate::experiments::RuleExperiments,
    faction: Faction,
    has_military_science: bool,
    walls_upgrades: u8,
    item: ProductionItem,
    settler_scale: i32,
    is_repair: bool,
    gold_percent: i32,
    discount_percent: i32,
) -> Option<i32> {
    if matches!(item, ProductionItem::Project { .. }) || is_unbuyable(item) {
        return None;
    }
    let production = city_item_production_cost_for(
        rules,
        faction,
        has_military_science,
        walls_upgrades,
        item,
        settler_scale,
        is_repair,
    );
    Some(buy_gold_price(production, gold_percent, discount_percent))
}

/// Like [`buy_cost_for_legal`], reusing a precomputed `city_production_cost(state, city, item)`
/// (when `city.bought` does not fix this item's cost) and city-level gold/discount rates.
pub(crate) fn buy_cost_for_legal_with_cost(
    state: &GameState,
    city: &City,
    item: ProductionItem,
    known_cost: Option<i32>,
    gold_percent: i32,
    discount_percent: i32,
) -> Option<i32> {
    if matches!(item, ProductionItem::Project { .. }) || is_unbuyable(item) {
        return None;
    }
    debug_assert!(can_produce(state, city, item));
    let price = if let Some(cost) = known_cost
        && city.bought.as_ref().is_none_or(|b| b.item != item)
    {
        buy_gold_price(cost, gold_percent, discount_percent)
    } else if item
        == (ProductionItem::Building {
            building: BuildingKind::UpgradeWalls,
        })
        && city.bought.as_ref().is_some_and(|b| b.item == item)
    {
        buy_gold_price(
            city_production_cost(state, city, item),
            gold_percent,
            discount_percent,
        )
    } else {
        let player = state.player(city.owner);
        let scale = settler_scale_for(state, city.owner, item);
        let is_repair = matches!(
            item,
            ProductionItem::Improvement { improvement, tile }
                if crate::improvements::is_repair_kind(state, tile, improvement)
        );
        buy_item_gold_cost_for(
            &state.setup.rule_experiments,
            player.faction,
            player.techs.contains(&TechId::MilitaryScience),
            city.walls_upgrades,
            item,
            scale,
            is_repair,
            gold_percent,
            discount_percent,
        )
        .expect("buyable item checked above")
    };
    debug_assert_eq!(
        Some(price),
        buy_quote(state, city, item).map(|q| q.gold_price(0))
    );
    Some(price)
}

/// Engine-owned inputs for a full-price purchase, including pending Settler escalation.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BuyQuote {
    pub production: Breakdown,
    pub gold_percent: i32,
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub discount_percent: i32,
    pub additional_settler_production: i32,
}

impl BuyQuote {
    pub fn gold_price(&self, extra_production: i32) -> i32 {
        buy_gold_price(
            self.production.total + extra_production,
            self.gold_percent,
            self.discount_percent,
        )
    }
}

/// How a cost breakdown names what a people pays above or below the listed cost.
pub(crate) fn own_cost_label(difference: i32) -> &'static str {
    if difference > 0 {
        "Your people pay more"
    } else {
        "Your people pay less"
    }
}

pub fn buy_quote(state: &GameState, city: &City, item: ProductionItem) -> Option<BuyQuote> {
    if matches!(item, ProductionItem::Project { .. }) || is_unbuyable(item) {
        return None;
    }
    if !can_produce(state, city, item) {
        return None;
    }
    let player = state.player(city.owner);
    let settler = item
        == (ProductionItem::Unit {
            unit: UnitKind::Settler,
        });
    // Each Settler bought this turn raises the next one (and ends the first-Settler discount).
    let scale = settler_scale_count(state, city.owner);
    let additional = if settler {
        production_cost_after(state, city.owner, item, scale + 1)
            - production_cost_after(state, city.owner, item, scale)
    } else {
        0
    };
    let experiments = state.setup.rule_experiments;
    let (base, own) = if item
        == (ProductionItem::Building {
            building: BuildingKind::UpgradeWalls,
        }) {
        let cost = data::upgrade_walls_cost(city.walls_upgrades);
        (cost, cost)
    } else {
        (
            data::item_cost(item),
            experiments.base_production_cost(player.faction, item),
        )
    };
    let mut production = Breakdown::default();
    production.add("Listed cost", base);
    production.add(own_cost_label(own - base), own - base);
    production.add(
        "Additional cities and Settlers",
        if settler {
            state.setup.rule_experiments.settler_cost_step() * scale
        } else {
            0
        },
    );
    if sparta_nonmilitary_premium(state, city.owner, item) {
        production.add("Sparta: non-military +50%", (production.total + 1) / 2);
    }
    if mongols_horse_discount(state, city.owner, item) {
        production.add(
            "Mongols: horse-mounted −33%",
            production.total * MONGOLS_HORSE_COST_PERCENT / 100 - production.total,
        );
    }
    if russia_conscription_applies(state, city.owner, item) {
        let rules = &state.setup.rule_experiments;
        production.add(
            rules.russia_cost_label(),
            production.total * rules.russia_cost_percent() / 100 - production.total,
        );
    }
    if matches!(item, ProductionItem::Improvement { improvement, tile } if crate::improvements::is_repair_kind(state, tile, improvement))
    {
        production.add("Repair (50%)", production.total / 2 - production.total);
    }
    if military_science_discount(state, city.owner, item) {
        production.add(
            "Military Science: land units −10%",
            production.total * 90 / 100 - production.total,
        );
    }
    let full = undiscounted_production_cost(state, city.owner, item, scale);
    production.add(
        format!("First Settler ({}%)", data::FIRST_SETTLER_PERCENT),
        first_settler_discount(item, scale, full),
    );
    Some(BuyQuote {
        production,
        gold_percent: buy_percent(state, city.owner),
        discount_percent: buy_discount_percent(state, city.owner),
        additional_settler_production: additional,
    })
}

/// Why a purchase is blocked, as data (the AI reads this; `buy_blocker` words it).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuyBlock {
    AlreadyBought,
    Resistance,
    SettlerPopulation,
    NotBuyable,
    WallsNeedProduction,
    EgyptBuildingsNeedFood,
    NoSpawnTile,
    /// Too little of a material in stock for the item (`stockpile::buy_blocker`).
    Resource,
    NotEnoughGold,
    /// Experiment `no_purchase_under_threat`: an enemy military unit stands within
    /// `THREAT_BUY_RADIUS` tiles of the city, so it cannot buy a military unit.
    UnderThreat,
}

/// Experiment `no_purchase_under_threat`: how close (in tiles from the city centre) an enemy
/// military unit at War must stand to stop the city buying military units.
pub const THREAT_BUY_RADIUS: i32 = 2;

/// Whether an at-War military unit stands within `THREAT_BUY_RADIUS` tiles of `city`
/// (barbarians count, except against the Celts: `rules::is_threat`).
pub fn enemy_near_city(state: &GameState, city: &City) -> bool {
    state.units.values().any(|u| {
        u.pos.distance(city.pos) <= THREAT_BUY_RADIUS
            && data::unit_stats(u.kind).military
            && crate::rules::is_threat(state, city.owner, u.owner)
    })
}

/// The first rule that blocks buying `item` in `city` now, if any (see `buy_blocker`).
pub fn buy_block(state: &GameState, city: &City, item: ProductionItem) -> Option<BuyBlock> {
    buy_check::<Blocked>(state, city, item, buy_cost_for(state, city, item)).map(|(block, _)| block)
}

/// Shared by validation, AI-visible quotes and the panel. Purchases happen before movement.
pub fn buy_blocker(state: &GameState, city: &City, item: ProductionItem) -> Option<String> {
    buy_check::<String>(state, city, item, buy_cost_for(state, city, item))
        .map(|(_, reason)| reason)
}

/// The first block on buying `item`, worded or not (`Reason`), given its
/// `buy_cost_for(state, city, item)`.
pub fn buy_check<R: Reason>(
    state: &GameState,
    city: &City,
    item: ProductionItem,
    buy_cost: Option<i32>,
) -> Option<(BuyBlock, R)> {
    buy_check_cached(
        state,
        city,
        item,
        buy_cost,
        None,
        &mut CityBuyCache::default(),
    )
}

/// Per-city lazily cached invariants shared across all `ProductionOption`s in `city_detail`
/// (`buy_check_cached` and `ProductionOption::no_room`), avoiding repeated
/// `state.units`/`state.cities` scans per item.
#[derive(Default)]
pub(crate) struct CityBuyCache {
    walls_blocked: Option<bool>,
    city_refusal: Option<Option<String>>,
    enemy_near: Option<bool>,
    spawn_military: Option<bool>,
    spawn_civilian: Option<bool>,
    spawn_aircraft: Option<bool>,
}

impl CityBuyCache {
    /// Whether `item` has room to spawn in `city` (`placement_blocker(state, city, item).is_none()`),
    /// cached at most once per spawn class (aircraft, military, civilian) per city.
    pub(crate) fn has_spawn_room(
        &mut self,
        state: &GameState,
        city: &City,
        item: ProductionItem,
    ) -> bool {
        let ProductionItem::Unit { unit } = item else {
            return true;
        };
        let rules = &state.setup.rule_experiments;
        if units_made(rules, state.player(city.owner).faction, item) > 1 {
            placement_blocker(state, city, item).is_none()
        } else if data::is_aircraft(unit) {
            *self.spawn_aircraft.get_or_insert_with(|| {
                crate::rules::cities::spawn_tile(state, city.owner, city.pos, unit).is_some()
            })
        } else if data::unit_stats(unit).military {
            *self.spawn_military.get_or_insert_with(|| {
                crate::rules::cities::spawn_tile(state, city.owner, city.pos, unit).is_some()
            })
        } else {
            *self.spawn_civilian.get_or_insert_with(|| {
                crate::rules::cities::spawn_tile(state, city.owner, city.pos, unit).is_some()
            })
        }
    }
}

pub(crate) fn buy_check_cached<R: Reason>(
    state: &GameState,
    city: &City,
    item: ProductionItem,
    buy_cost: Option<i32>,
    stockpiles: Option<&[crate::stockpile::StockpileView]>,
    cache: &mut CityBuyCache,
) -> Option<(BuyBlock, R)> {
    debug_assert_eq!(buy_cost, buy_cost_for(state, city, item));
    let owner = state.player(city.owner);
    let rules = &state.setup.rule_experiments;
    if data::no_gold_rules(
        state.setup.rule_experiments.faction_rules_off,
        owner.faction,
    ) {
        return Some((
            BuyBlock::NotBuyable,
            R::word(|| data::INCA_NO_GOLD_REASON.into()),
        ));
    }
    if owner.faction == Faction::Egypt
        && state.setup.rule_experiments.egypt_construction()
        && matches!(item, ProductionItem::Building { .. })
    {
        return Some((
            BuyBlock::EgyptBuildingsNeedFood,
            R::word(|| {
                "Egypt builds ordinary buildings with surplus Food; Gold cannot buy them".into()
            }),
        ));
    }
    if matches!(item, ProductionItem::Building { building } if data::building_family(building) == BuildingKind::Walls)
    {
        return Some((
            BuyBlock::WallsNeedProduction,
            R::word(|| "Walls can't be bought.".into()),
        ));
    }
    if item
        == (ProductionItem::Building {
            building: BuildingKind::UpgradeWalls,
        })
        && *cache
            .walls_blocked
            .get_or_insert_with(|| crate::rules::cities::walls_work_blocked(state, city))
    {
        return Some((
            BuyBlock::UnderThreat,
            R::word(|| crate::rules::cities::WALLS_UNDER_ATTACK.into()),
        ));
    }
    if city.last_purchase_turn == Some(state.turn) {
        return Some((
            BuyBlock::AlreadyBought,
            R::word(|| format!("{} already bought something this turn", city.name)),
        ));
    }
    // The freeze outlasts resistance and is the rule a player can end, so it is the reason given first.
    let refusal = cache
        .city_refusal
        .get_or_insert_with(|| crate::rules::occupation::city_refusal(state, city));
    if let Some(reason) = refusal.as_ref() {
        return Some((BuyBlock::Resistance, R::word(|| reason.clone())));
    }
    if city.resistance > 0 {
        return Some((
            BuyBlock::Resistance,
            R::word(|| format!("{} is resisting occupation", city.name)),
        ));
    }
    if crate::limited_wars::is_occupied(state, city) {
        return Some((
            BuyBlock::Resistance,
            R::word(|| crate::limited_wars::occupied_refusal(&city.name)),
        ));
    }
    if state.setup.rule_experiments.no_purchase_under_threat
        && matches!(item, ProductionItem::Unit { unit } if data::unit_stats(unit).military)
        && *cache
            .enemy_near
            .get_or_insert_with(|| enemy_near_city(state, city))
    {
        return Some((
            BuyBlock::UnderThreat,
            R::word(|| {
                format!(
                    "{} can't buy military units while an enemy unit is within {THREAT_BUY_RADIUS} tiles",
                    city.name
                )
            }),
        ));
    }
    let needed = min_population(state, city.owner, item);
    if city.population < needed {
        let name = match item {
            ProductionItem::Unit { unit } => rules.unit_name(owner.faction, unit),
            _ => "Settler",
        };
        return Some((
            BuyBlock::SettlerPopulation,
            R::word(|| {
                if item
                    == (ProductionItem::Unit {
                        unit: UnitKind::Settler,
                    })
                {
                    format!(
                        "Settler needs population {SETTLER_MIN_POP} (currently {})",
                        city.population
                    )
                } else {
                    format!(
                        "{name} needs population {needed} (Mass Conscription; currently {})",
                        city.population
                    )
                }
            }),
        ));
    }
    if let ProductionItem::Unit { unit } = item
        && let Some(reason) = crate::industry::factory_blocker(state, city, unit)
    {
        return Some((BuyBlock::NotBuyable, R::word(|| reason.into())));
    }
    let Some(cost) = buy_cost else {
        return Some((
            BuyBlock::NotBuyable,
            R::word(|| {
                if owner.faction == Faction::Aztecs
                    && matches!(item, ProductionItem::Unit { unit } if data::is_horse_mounted(unit))
                {
                    return data::faction_unavailable_reason(item, owner.faction)
                        .expect("no horses");
                }
                format!(
                    "{} cannot be bought",
                    crate::rules::cities::item_name_rules(rules, owner.faction, item)
                )
            }),
        ));
    };
    if let ProductionItem::Unit { unit } = item
        && !cache.has_spawn_room(state, city, item)
    {
        return Some((
            BuyBlock::NoSpawnTile,
            R::word(|| {
                if data::is_aircraft(unit) {
                    format!(
                        "The hangar is full: a city bases {} aircraft",
                        data::air_base_cap(&owner.techs)
                    )
                } else {
                    "No room for the new unit: move a unit away from the city".into()
                }
            }),
        ));
    }
    if let Some(reason) = crate::stockpile::buy_check_with::<R>(state, city, item, stockpiles) {
        return Some((BuyBlock::Resource, reason));
    }
    let gold = owner.gold;
    if gold < cost {
        return Some((
            BuyBlock::NotEnoughGold,
            R::word(|| {
                format!(
                    "Not enough Gold: costs {cost} Gold; you have {gold} (need {} more)",
                    cost - gold
                )
            }),
        ));
    }
    None
}

/// City requirements independent of research, also used by unlock forecasts.
pub fn building_blocker(
    state: &GameState,
    city: &City,
    building: BuildingKind,
    starting: bool,
) -> Option<String> {
    building_check(state, city, building, starting)
}

/// `building_blocker`, worded or not (`Reason`).
pub fn building_check<R: Reason>(
    state: &GameState,
    city: &City,
    building: BuildingKind,
    starting: bool,
) -> Option<R> {
    building_check_at_era(state, city, building, starting, state.era_of(city.owner))
}

/// Pure city and empire queries needed by [`production_item_check`] and
/// [`building_item_check`]. Core implements this over `(&GameState, &City)` and
/// `legatum_client` implements it over projected `PlayerView` + `SimCity` state so every
/// `ProductionItem` variant (`Unit`, `Building`, `Improvement`, `Project`, `Wonder`) shares
/// one authoritative rule path.
pub trait ProductionCheckEnv {
    fn rules(&self) -> crate::experiments::RuleExperiments;
    fn faction(&self) -> Faction;
    fn era(&self) -> u8;
    fn city_name(&self) -> &str;
    /// Held in a limited war, not owned.
    fn occupied(&self) -> bool;
    /// The soldier is hired at a camp (`hire`), not trained in the city.
    fn hiring(&self) -> bool {
        false
    }
    fn population(&self) -> i32;
    fn wall_tier(&self) -> u8;
    fn walls_upgrades(&self) -> u8;
    fn walls_damage(&self) -> i32;
    fn has_constantinople_walls(&self) -> bool;
    fn is_own_original_capital(&self) -> bool;
    fn knows_tech(&self, tech: TechId) -> bool;
    fn has_building(&self, building: BuildingKind) -> bool;
    fn has_exact_building(&self, building: BuildingKind) -> bool;
    fn standing_satisfying_building(&self, building: BuildingKind) -> BuildingKind {
        building
    }
    fn has_working_factory(&self) -> bool;
    fn has_working_farm(&self) -> bool;
    fn great_work_blocker<R: Reason>(&self, building: BuildingKind) -> Option<R>;
    fn great_deed_blocker<R: Reason>(&self) -> Option<R>;
    fn yam_relay_blocker<R: Reason>(&self) -> Option<R>;
    fn imperial_diwan_blocker<R: Reason>(&self) -> Option<R>;
    fn landmark_tile_blocker<R: Reason>(&self, building: BuildingKind, tile: Hex) -> Option<R>;
    fn improvement_tile_blocker<R: Reason>(
        &self,
        improvement: ImprovementKind,
        tile: Hex,
    ) -> Option<R>;
}

struct CoreProductionEnv<'a> {
    /// Preview only. Moving the mission releases its old city's queued wonder.
    mission: Option<(crate::missions::Slot, Option<CityId>)>,
    state: &'a GameState,
    city: &'a City,
    era: u8,
    hiring: bool,
}

impl ProductionCheckEnv for CoreProductionEnv<'_> {
    fn hiring(&self) -> bool {
        self.hiring
    }
    fn rules(&self) -> crate::experiments::RuleExperiments {
        self.state.setup.rule_experiments
    }
    fn faction(&self) -> Faction {
        self.state.player(self.city.owner).faction
    }
    fn era(&self) -> u8 {
        self.era
    }
    fn city_name(&self) -> &str {
        &self.city.name
    }
    fn occupied(&self) -> bool {
        crate::limited_wars::is_occupied(self.state, self.city)
    }
    fn population(&self) -> i32 {
        self.city.population
    }
    fn wall_tier(&self) -> u8 {
        self.city.wall_tier()
    }
    fn walls_upgrades(&self) -> u8 {
        self.city.walls_upgrades
    }
    fn walls_damage(&self) -> i32 {
        self.city.walls_damage
    }
    fn has_constantinople_walls(&self) -> bool {
        self.city.has_constantinople_walls()
    }
    fn is_own_original_capital(&self) -> bool {
        is_own_original_capital(self.city)
    }
    fn knows_tech(&self, tech: TechId) -> bool {
        self.state.player(self.city.owner).techs.contains(&tech)
    }
    fn has_building(&self, building: BuildingKind) -> bool {
        self.city.buildings.has_building(building)
    }
    fn has_exact_building(&self, building: BuildingKind) -> bool {
        self.city.buildings.contains(&building)
    }
    fn standing_satisfying_building(&self, building: BuildingKind) -> BuildingKind {
        self.city
            .buildings
            .iter()
            .copied()
            .find(|built| data::building_satisfies(*built, building))
            .expect("has_building found a matching building")
    }
    fn has_working_factory(&self) -> bool {
        crate::industry::city_has_working_factory(self.state, self.city)
    }
    fn has_working_farm(&self) -> bool {
        fertilizer_food(self.state, self.city) != 0
    }
    fn great_work_blocker<R: Reason>(&self, building: BuildingKind) -> Option<R> {
        if let Some(reason) = match self.mission {
            Some((slot, _)) => crate::missions::wonder_verdict(
                self.state.player(self.city.owner).faction,
                building,
                |s| s == slot,
            ),
            None => {
                crate::missions::wonder_blocker(self.state, self.city.owner, self.city.id, building)
            }
        } {
            return Some(R::word(|| reason));
        }
        if crate::landmarks::built(self.state, self.city.owner, building) {
            return Some(R::word(|| {
                "This empire has already built this wonder".into()
            }));
        }
        if let Some((required, count)) = data::great_work_requirement(building) {
            if !self.city.buildings.has_building(required) {
                return Some(R::word(|| {
                    format!("Build in a city with {}", data::building_name(required))
                }));
            }
            let owned = crate::limited_wars::owned_cities(self.state, self.city.owner)
                .filter(|c| c.buildings.has_building(required))
                .count();
            if owned < count {
                return Some(R::word(|| {
                    format!(
                        "Requires {count} owned {} buildings (currently {owned})",
                        data::building_name(required)
                    )
                }));
            }
        }
        None
    }
    fn great_deed_blocker<R: Reason>(&self) -> Option<R> {
        crate::missions::great_deed_blocker(self.state, self.city.owner)
            .map(|reason| R::word(|| reason))
    }
    fn yam_relay_blocker<R: Reason>(&self) -> Option<R> {
        yam_relay_station_blocker(self.state, self.city).map(|reason| R::word(|| reason))
    }
    fn imperial_diwan_blocker<R: Reason>(&self) -> Option<R> {
        imperial_diwan_blocker(self.state, self.city).map(|reason| R::word(|| reason))
    }
    fn landmark_tile_blocker<R: Reason>(&self, building: BuildingKind, tile: Hex) -> Option<R> {
        crate::landmarks::check(self.state, self.city, building, tile)
    }
    fn improvement_tile_blocker<R: Reason>(
        &self,
        improvement: ImprovementKind,
        tile: Hex,
    ) -> Option<R> {
        crate::improvements::check(self.state, self.city, improvement, tile)
    }
}

/// Shared, state-free building eligibility check used by [`building_check_at_era`],
/// [`production_item_check`], and client-side projections.
pub fn building_item_check<R: Reason>(
    env: &impl ProductionCheckEnv,
    building: BuildingKind,
    starting: bool,
) -> Option<R> {
    let rules = env.rules();
    let faction = env.faction();
    let era = env.era();
    if let Some(reason) =
        data::faction_excluded_building_at_rules(rules.faction_rules_off, faction, building, era)
    {
        return Some(R::word(|| reason.into()));
    }
    if data::is_great_work(building)
        && let Some(reason) = env.great_work_blocker(building)
    {
        return Some(reason);
    }
    if building != BuildingKind::Walls && env.has_building(building) {
        let standing = env.standing_satisfying_building(building);
        return Some(R::word(|| {
            format!(
                "The {} already stands in this city",
                data::building_name_for(faction, standing)
            )
        }));
    }
    if let Some(previous) = data::building_predecessor(building)
        && !env.has_exact_building(previous)
    {
        return Some(R::word(|| {
            format!("Requires {}", data::building_name_for(faction, previous))
        }));
    }
    if building == BuildingKind::FertilizerWorks {
        if !env.has_building(BuildingKind::Mill) {
            return Some(R::word(|| {
                format!(
                    "Requires {}",
                    data::building_name_for(faction, BuildingKind::Mill)
                )
            }));
        }
        if starting && !env.has_working_farm() {
            return Some(R::word(|| "Requires a worked, unpillaged Farm".into()));
        }
    }
    if building == BuildingKind::HaberBoschPlant && starting && !env.has_working_factory() {
        return Some(R::word(|| crate::industry::NEEDS_WORKING_FACTORY.into()));
    }
    let required = rules.building_min_population(building);
    if (starting || (faction == Faction::Egypt && rules.egypt_construction()))
        && env.population() < required
    {
        return Some(R::word(|| {
            format!(
                "Requires population {required} (currently {})",
                env.population()
            )
        }));
    }
    if matches!(
        building,
        BuildingKind::YamRelayStation
            | BuildingKind::ImperialDiwan
            | BuildingKind::WallsOfConstantinople
    ) && let Some(reason) = env.great_deed_blocker()
    {
        return Some(reason);
    }
    if building == BuildingKind::YamRelayStation
        && let Some(reason) = env.yam_relay_blocker()
    {
        return Some(reason);
    }
    if building == BuildingKind::ImperialDiwan
        && let Some(reason) = env.imperial_diwan_blocker()
    {
        return Some(reason);
    }
    if building == BuildingKind::WallsOfConstantinople && !env.is_own_original_capital() {
        return Some(R::word(|| CONSTANTINOPLE_ONLY.into()));
    }
    None
}

fn building_check_at_era<R: Reason>(
    state: &GameState,
    city: &City,
    building: BuildingKind,
    starting: bool,
    era: u8,
) -> Option<R> {
    let env = CoreProductionEnv {
        hiring: false,
        state,
        city,
        era,
        mission: None,
    };
    building_item_check(&env, building, starting)
}

/// Refusal for the Walls of Constantinople outside Byzantium's own original capital.
pub const CONSTANTINOPLE_ONLY: &str = "Only in Byzantium's first capital";
/// Refusal for Walls work where the Walls of Constantinople stand: they keep these Walls.
pub const CONSTANTINOPLE_KEEPS_WALLS: &str = "The Walls of Constantinople keep these Walls";

/// Whether `city` is its owner's own original capital: founded by that empire as its first
/// capital (a captured or moved capital is not). The Walls of Constantinople stand only here.
pub fn is_own_original_capital(city: &City) -> bool {
    city.original_capital && city.founder == city.owner
}

fn imperial_diwan_blocker(state: &GameState, city: &City) -> Option<String> {
    if let Some(existing) = state
        .player(city.owner)
        .diwan_city
        .and_then(|id| state.cities.get(&id))
        && existing.buildings.has_building(BuildingKind::ImperialDiwan)
    {
        return Some(format!(
            "The Imperial Diwan stands in {}; retake that city instead",
            existing.name
        ));
    }
    if let Some(missing) = crate::limited_wars::owned_cities(state, city.owner)
        .find(|c| !c.buildings.has_building(BuildingKind::Market))
    {
        return Some(format!("Build a Revenue Office in {} first", missing.name));
    }
    if let Some(other) = state.cities_of(city.owner).find(|c| {
        c.id != city.id
            && (c.producing
                == Some(ProductionItem::Building {
                    building: BuildingKind::ImperialDiwan,
                })
                || c.production_queue.contains(&ProductionItem::Building {
                    building: BuildingKind::ImperialDiwan,
                }))
    }) {
        return Some(format!(
            "The Imperial Diwan is already being built in {}",
            other.name
        ));
    }
    None
}

/// Where `tile` lies from the nearest of `city`'s owner's cities, as the app's map words say it
/// ("2 tiles E of Bern"), so a refusal names the place without coordinates.
fn place_from(state: &GameState, city: &City, tile: Hex) -> String {
    let near = state
        .cities_of(city.owner)
        .min_by_key(|c| (c.pos.distance(tile), c.id))
        .unwrap_or(city);
    let tiles = near.pos.distance(tile);
    if tiles == 0 {
        return format!("in {}", near.name);
    }
    let bearing = match crate::rules::barbarians::direction(near.pos, tile) {
        "north" => "N",
        "south" => "S",
        "east" => "E",
        "west" => "W",
        "north-east" => "NE",
        "north-west" => "NW",
        "south-east" => "SE",
        _ => "SW",
    };
    format!(
        "{tiles} tile{} {bearing} of {}",
        if tiles == 1 { "" } else { "s" },
        near.name
    )
}

/// One Yam Relay Station per Mongols empire, rebuilt only once it no longer exists (a Celts capture
/// razed it): while it stands in another city, even one a rival captured, retake that city
/// instead. An active or queued build in another city counts too.
fn yam_relay_station_blocker(state: &GameState, city: &City) -> Option<String> {
    if let Some((tile, holder)) =
        crate::landmarks::site(state, city.owner, BuildingKind::YamRelayStation)
        && holder.is_none()
    {
        return Some(format!(
            "The Yam Relay Station stands on unclaimed land {}: reclaim that tile",
            place_from(state, city, tile)
        ));
    }
    if let Some(hall) = crate::goals::hall_city(state, city.owner) {
        return Some(if hall.owner == city.owner {
            format!("The Yam Relay Station already stands in {}", hall.name)
        } else {
            format!(
                "The Yam Relay Station stands in {}; retake the city instead",
                hall.name
            )
        });
    }
    let hall = |item: &ProductionItem| {
        matches!(
            item,
            ProductionItem::Building {
                building: BuildingKind::YamRelayStation
            } | ProductionItem::Wonder {
                building: BuildingKind::YamRelayStation,
                ..
            }
        )
    };
    let elsewhere = state.cities_of(city.owner).find(|other| {
        other.id != city.id
            && (other.producing.as_ref().is_some_and(hall)
                || other.production_queue.iter().any(hall))
    })?;
    Some(format!(
        "The Yam Relay Station is already being built in {}",
        elsewhere.name
    ))
}

/// Population gates apply when starting or buying, not after a construction commitment.
pub fn can_produce(state: &GameState, city: &City, item: ProductionItem) -> bool {
    can_produce_phase(state, city, item, true)
}

pub fn can_continue_production(state: &GameState, city: &City, item: ProductionItem) -> bool {
    can_produce_phase(state, city, item, false)
}

fn can_produce_phase(state: &GameState, city: &City, item: ProductionItem, starting: bool) -> bool {
    production_check::<Blocked>(state, city, item, starting).is_none()
}

/// The same specific requirement is shown in choices, validation and skipped-queue notices.
pub fn production_blocker(
    state: &GameState,
    city: &City,
    item: ProductionItem,
    starting: bool,
) -> Option<String> {
    production_check(state, city, item, starting)
}

/// `production_blocker`, worded or not (`Reason`).
pub fn production_check<R: Reason>(
    state: &GameState,
    city: &City,
    item: ProductionItem,
    starting: bool,
) -> Option<R> {
    production_check_at_era(state, city, item, starting, state.era_of(city.owner))
}

/// Shared, state-free production eligibility check across all `ProductionItem` variants
/// (`Unit`, `Building`, `Improvement`, `Project`, `Wonder`).
pub fn production_item_check<R: Reason>(
    env: &impl ProductionCheckEnv,
    item: ProductionItem,
    starting: bool,
) -> Option<R> {
    let rules = env.rules();
    let faction = env.faction();
    let era = env.era();
    if env.occupied() {
        return Some(R::word(|| {
            crate::limited_wars::occupied_refusal(env.city_name())
        }));
    }
    if matches!(
        item,
        ProductionItem::Building {
            building: BuildingKind::Castle | BuildingKind::StarFort
        }
    ) {
        // Display text only: the faction's own Walls name ("Build Upgrade Alpine Redoubt instead.").
        return Some(R::word(|| {
            format!(
                "Build Upgrade {} instead.",
                data::building_name_for(faction, BuildingKind::Walls)
            )
        }));
    }
    if crate::hire::refuses(rules, faction, item) && !env.hiring() {
        return Some(R::word(|| crate::hire::REFUSAL.into()));
    }
    if !data::available_to_player_for(rules, faction, era, item) {
        return Some(R::word(|| {
            data::player_unavailable_reason_for(rules, item, faction, era)
                .expect("unavailable item")
        }));
    }
    if let Some(tech) = data::item_requires_for_rules(rules, item).filter(|t| !env.knows_tech(*t)) {
        return Some(R::word(|| {
            format!("Requires {}", data::tech_name_in(rules, tech))
        }));
    }
    if env.has_constantinople_walls()
        && matches!(item, ProductionItem::Building { building } if data::is_walls_line(building))
    {
        // They raise, repair and rebuild the Walls themselves (`rules::cities::constantinople_walls_turn`).
        return Some(R::word(|| CONSTANTINOPLE_KEEPS_WALLS.into()));
    }
    match item {
        ProductionItem::Building {
            building: BuildingKind::UpgradeWalls,
        } => {
            if !env.has_building(BuildingKind::Walls) {
                Some(R::word(|| "Build Walls first.".into()))
            } else if env.walls_upgrades() >= data::MAX_WALL_UPGRADES {
                Some(R::word(|| {
                    format!(
                        "Walls are at maximum fortification (+{}%).",
                        data::WALL_UPGRADE_BONUS_PERCENT * i32::from(data::MAX_WALL_UPGRADES)
                    )
                }))
            } else {
                None
            }
        }
        ProductionItem::Building { building } => {
            if crate::landmarks::is_landmark(building) {
                Some(R::word(|| "Choose a tile for this wonder".into()))
            } else {
                building_item_check(env, building, starting)
            }
        }
        ProductionItem::Wonder { building, tile } => building_item_check(env, building, starting)
            .or_else(|| env.landmark_tile_blocker(building, tile)),
        // As in Civ 6, a Settler (and Russian Mass Conscription land military) needs population 2
        // to be chosen, queued or continued: it consumes one population on completion.
        ProductionItem::Unit {
            unit: UnitKind::Settler,
        } if env.population() < SETTLER_MIN_POP => Some(R::word(|| {
            format!(
                "Settler needs population {SETTLER_MIN_POP} (currently {})",
                env.population()
            )
        })),
        ProductionItem::Unit { unit }
            if russia_conscription_applies_for(&rules, faction, item)
                && env.population() <= population_taken_for(&rules, faction, item) =>
        {
            Some(R::word(|| {
                format!(
                    "{} needs population {} (Mass Conscription; currently {})",
                    rules.unit_name(faction, unit),
                    1 + population_taken_for(&rules, faction, item),
                    env.population()
                )
            }))
        }
        ProductionItem::Unit { unit }
            if rules.industry
                && crate::industry::unit_machines_need(unit)
                && !env.has_working_factory() =>
        {
            Some(R::word(|| crate::industry::NEEDS_WORKING_FACTORY.into()))
        }
        ProductionItem::Improvement { improvement, tile } => {
            env.improvement_tile_blocker(improvement, tile)
        }
        ProductionItem::Unit { .. } | ProductionItem::Project { .. } => None,
    }
}

/// A view can reuse its owner's era across every production option in a city.
pub(crate) fn production_check_at_era<R: Reason>(
    state: &GameState,
    city: &City,
    item: ProductionItem,
    starting: bool,
    era: u8,
) -> Option<R> {
    let env = CoreProductionEnv {
        hiring: false,
        state,
        city,
        era,
        mission: None,
    };
    production_item_check(&env, item, starting)
}

/// [`production_check`] for a soldier hired at a camp (`hire`): what `city` could train.
pub(crate) fn hire_check<R: Reason>(
    state: &GameState,
    city: &City,
    item: ProductionItem,
) -> Option<R> {
    let env = CoreProductionEnv {
        hiring: true,
        state,
        city,
        era: state.era_of(city.owner),
        mission: None,
    };
    production_item_check(&env, item, true)
}

/// Building-level eligibility for a landmark wonder, independent of the chosen map tile.
/// Matches `production_check_at_era` for `ProductionItem::Wonder` minus the tile-specific
/// `landmarks::check` (which `landmarks::candidates` checks per tile).
pub(crate) fn wonder_building_allowed_at_era(
    state: &GameState,
    city: &City,
    building: BuildingKind,
    mission: Option<(crate::missions::Slot, Option<CityId>)>,
    era: u8,
) -> bool {
    if crate::limited_wars::is_occupied(state, city) {
        return false;
    }
    let player = state.player(city.owner);
    let faction = player.faction;
    let probe = ProductionItem::Wonder {
        building,
        tile: city.pos,
    };
    if !data::available_to_player_for(state.setup.rule_experiments, faction, era, probe) {
        return false;
    }
    if data::item_requires_for_rules(state.setup.rule_experiments, probe)
        .is_some_and(|t| !player.techs.contains(&t))
    {
        return false;
    }
    building_item_check::<Blocked>(
        &CoreProductionEnv {
            state,
            city,
            era,
            mission,
            hiring: false,
        },
        building,
        true,
    )
    .is_none()
}

/// Land units that pay ordinary military upkeep.
pub fn upkeep_unit_count(state: &GameState, owner: PlayerId) -> usize {
    state
        .units_of(owner)
        .filter(|u| data::pays_upkeep(u.kind))
        .count()
}

/// Temporary completion gates. Queues retain these items and try later choices.
pub fn placement_blocker(state: &GameState, city: &City, item: ProductionItem) -> Option<String> {
    if let ProductionItem::Unit { unit } = item
        && crate::rules::cities::spawn_tiles(state, city.owner, city.pos, unit).is_none()
    {
        return Some(if data::is_aircraft(unit) {
            format!(
                "The hangar is full: a city bases {} aircraft",
                data::air_base_cap(&state.player(city.owner).techs)
            )
        } else {
            "No room for the new unit: move a unit away from the city".into()
        });
    }
    None
}

/// Complete a paid tier in the same family in a building set. Earlier tiers are represented by this tier.
pub(crate) fn install_building_in(
    buildings: &mut crate::kind_set::KindSet<BuildingKind>,
    building: BuildingKind,
) {
    buildings.retain(|b| data::building_family(*b) != data::building_family(building));
    buildings.insert(building);
}

/// Complete a paid tier in the same family. Earlier tiers are represented by this tier.
pub fn install_building(city: &mut City, building: BuildingKind) {
    install_building_in(&mut city.buildings, building);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::blank_game;
    use crate::hex::Hex;
    use crate::state::{GameSetup, Map};
    use crate::types::PlayerId;

    fn city(id: u32, owner: PlayerId, pos: Hex, capital: bool) -> City {
        crate::rules::test_support::bare_city(CityId(id), owner, pos, capital)
    }

    #[test]
    fn castle_refusal_names_the_factions_own_walls() {
        let mut s = blank_game(&GameSetup::all_ai(1), Map::new(20, 20, Terrain::Grassland));
        let p = PlayerId(0);
        s.cities
            .insert(CityId(1), city(1, p, Hex::from_offset(5, 5), true));
        let castle = ProductionItem::Building {
            building: BuildingKind::Castle,
        };
        let refusal = |s: &GameState| production_blocker(s, &s.cities[&CityId(1)], castle, true);
        s.player_mut(p).faction = Faction::Sparta;
        assert_eq!(refusal(&s).as_deref(), Some("Build Upgrade Walls instead."));
        s.player_mut(p).faction = Faction::Switzerland;
        assert_eq!(
            refusal(&s).as_deref(),
            Some("Build Upgrade Alpine Redoubt instead.")
        );
    }

    #[test]
    fn tech_diffusion_rounds_the_discounted_cost() {
        let mut s = blank_game(&GameSetup::all_ai(1), Map::new(20, 20, Terrain::Grassland));
        s.player_mut(PlayerId(1))
            .techs
            .insert(TechId::BronzeWorking);
        crate::rules::test_support::join_by_road(&mut s);
        // The discounted cost is rounded once: the listed cost times 80 / 100, rounded down.
        let base = data::tech_stats(s.setup.rule_experiments, TechId::BronzeWorking).cost;
        assert_eq!(
            tech_cost(&s, PlayerId(0), TechId::BronzeWorking).total,
            base * 80 / 100
        );
    }

    #[test]
    fn india_penalty_reduces_small_yields() {
        let mut s = blank_game(&GameSetup::all_ai(1), Map::new(30, 10, Terrain::Grassland));
        let p = PlayerId(0);
        s.player_mut(p).faction = Faction::India;
        let far = Hex::from_offset(20, 5);
        s.cities
            .insert(CityId(1), city(1, p, Hex::from_offset(1, 5), true));
        s.cities.insert(CityId(2), city(2, p, far, false));
        // Nineteen hexes from the capital is fifteen beyond the radius: the
        // linear loss is capped at 100%, including the centre's 1 Gold.
        let y = city_yields(&s, &s.cities[&CityId(2)]);
        assert_eq!(y.total.gold, 0);
        // A penalty never turns a yield negative.
        assert!(y.total.food >= 0 && y.total.production >= 0 && y.total.gold >= 0);
        // The capital is unaffected.
        assert_eq!(city_yields(&s, &s.cities[&CityId(1)]).total.gold, 1);
    }

    #[test]
    fn project_gold_forecast_restores_a_zero_city_without_replacing_its_namesake() {
        let plan = GoldForecast {
            cities: vec![
                (CityId(1), "Rome".into(), 3, 0),
                (CityId(2), "Rome".into(), 0, 0),
            ],
            rates: GoldRates {
                science_to_gold: false,
                interest: 0,
                weariness: 0,
            },
            fixed: vec![("Treaty".into(), 0)],
        };
        let after = plan.forecast(&[(CityId(2), (4, 0))].into());
        assert_eq!(after.total, 7);
        assert_eq!(
            after.parts,
            [("Rome".into(), 3), ("Rome".into(), 4), ("Treaty".into(), 0)]
        );
    }

    #[test]
    fn completed_research_converts_half_the_current_science_to_gold() {
        let mut s = blank_game(&GameSetup::all_ai(1), Map::new(20, 20, Terrain::Grassland));
        let p = PlayerId(0);
        s.cities
            .insert(CityId(1), city(1, p, Hex::from_offset(4, 4), true));
        s.player_mut(p).techs.insert(TechId::Chivalry);
        let before = player_income(&s, p);
        s.player_mut(p).techs.extend(TechId::ALL);
        let after = player_income(&s, p);
        let science = after.science.total;
        assert_eq!(after.gold.total - before.gold.total, science / 2);
        assert!(after.gold.parts.iter().any(|(label, amount)| label
            == &format!(
                "Research after the last technology: {science} Science → {} Gold",
                science / 2
            )
            && *amount == science / 2));
    }
    /// Owns the city centre's ring and returns the city's id and one tile it works.
    fn owned_city(s: &mut GameState) -> (CityId, Hex) {
        let p = PlayerId(0);
        let home = Hex::from_offset(5, 5);
        s.cities.insert(CityId(1), city(1, p, home, true));
        for h in home.within_iter(CITY_WORK_RADIUS) {
            let t = s.map.get_mut(h).unwrap();
            t.owner = Some(p);
            t.city = Some(CityId(1));
        }
        let worked = worked_tiles(s, &s.cities[&CityId(1)]);
        (CityId(1), *worked.iter().find(|h| **h != home).unwrap())
    }

    #[test]
    fn barbarian_unit_on_a_worked_tile_removes_its_yields() {
        let mut s = blank_game(&GameSetup::all_ai(1), Map::new(12, 12, Terrain::Grassland));
        let (id, tile) = owned_city(&mut s);
        let before = city_totals(&s, &s.cities[&id]);
        crate::game::spawn_unit(&mut s, PlayerId::BARBARIAN, UnitKind::Spearman, tile);
        assert!(!worked_tiles(&s, &s.cities[&id]).contains(&tile));
        let after = city_totals(&s, &s.cities[&id]);
        assert!(after.food < before.food || after.production < before.production);
        assert!(
            city_yields(&s, &s.cities[&id])
                .sources
                .iter()
                .any(|src| src.label.starts_with("Barbarians hold the tile"))
        );
    }

    #[test]
    fn barbarian_camp_on_a_worked_tile_removes_its_yields() {
        use crate::rules::barbarians::{BarbarianState, Camp};
        let mut s = blank_game(&GameSetup::all_ai(1), Map::new(12, 12, Terrain::Grassland));
        let (id, tile) = owned_city(&mut s);
        let before = city_totals(&s, &s.cities[&id]);
        s.barbarians = Some(BarbarianState {
            camps: vec![Camp {
                id: 1,
                pos: tile,
                founded_turn: 1,
                guard: None,
                scout: None,
                raiders: Vec::new(),
                scout_report: None,
                raid: None,
                next_raid_turn: 0,
                next_spawn_turn: 99,
                rite: None,
                plunder: 0,
            }],
            ..Default::default()
        });
        assert!(!worked_tiles(&s, &s.cities[&id]).contains(&tile));
        let after = city_totals(&s, &s.cities[&id]);
        assert!(after.food < before.food || after.production < before.production);
        // A camp outside the work radius changes nothing.
        s.barbarians.as_mut().unwrap().camps[0].pos = Hex::from_offset(11, 11);
        assert_eq!(city_totals(&s, &s.cities[&id]), before);
    }

    #[test]
    fn settler_cost_scales_with_owned_cities_and_live_settlers() {
        let mut s = blank_game(&GameSetup::all_ai(2), Map::new(16, 16, Terrain::Grassland));
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);
        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let (c1, _) = owned_city(&mut s);
        assert_eq!(settler_scale_count(&s, p0), 0);
        assert_eq!(production_cost(&s, p0, settler), 70);

        // 1 city + 1 live Settler -> 120.
        let u = crate::game::spawn_unit(&mut s, p0, UnitKind::Settler, Hex::from_offset(4, 3));
        assert_eq!(settler_scale_count(&s, p0), 1);
        assert_eq!(production_cost(&s, p0, settler), 120);

        // Replace live Settler with a 2nd city (2 cities + 0 Settlers) -> still 120.
        s.units.remove(&u);
        let mut c2 = s.cities[&c1].clone();
        c2.id = CityId(2);
        c2.pos = Hex::from_offset(10, 10);
        c2.is_capital = false;
        s.cities.insert(c2.id, c2);
        assert_eq!(settler_scale_count(&s, p0), 1);
        assert_eq!(production_cost(&s, p0, settler), 120);

        // Enemy cities and Settlers do not affect p0's cost.
        crate::game::spawn_unit(&mut s, p1, UnitKind::Settler, Hex::from_offset(12, 12));
        assert_eq!(production_cost(&s, p0, settler), 120);

        // Losing the 2nd city drops back to 1 city + 0 Settlers -> 70.
        s.cities.get_mut(&CityId(2)).unwrap().owner = p1;
        assert_eq!(settler_scale_count(&s, p0), 0);
        assert_eq!(production_cost(&s, p0, settler), 70);
    }

    #[test]
    fn inca_many_cities_never_incur_gold_upkeep_or_bankruptcy() {
        let mut setup = GameSetup::all_ai(2);
        setup.players[0].faction = Faction::Inca;
        let mut s = blank_game(&setup, Map::new(24, 24, Terrain::Grassland));
        let p0 = PlayerId(0);
        let (c1, _) = owned_city(&mut s);
        for i in 2..=10 {
            let mut city = s.cities[&c1].clone();
            city.id = CityId(i);
            city.name = format!("Inca City {i}");
            city.pos = Hex::from_offset((i as i32 * 2) % 20, (i as i32 * 3) % 20);
            city.is_capital = false;
            s.cities.insert(city.id, city);
        }
        let income = player_income(&s, p0);
        assert_eq!(income.upkeep, 0);
        assert_eq!(
            income.gold.total, 0,
            "Inca must never incur negative Gold upkeep: {:?}",
            income.gold.parts
        );
    }

    #[test]
    fn player_incomes_all_matches_player_income_with_gpt_deals() {
        use crate::rules::cities::tests::{at, found, test_game};
        let mut s = test_game(&[
            (Faction::Athens, 0),
            (Faction::Rome, 1),
            (Faction::India, 2),
        ]);
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);
        let p2 = PlayerId(2);
        s.player_mut(p2).alive = false;
        for r in &mut s.diplomacy.as_mut().unwrap().relations {
            r.state = crate::diplomacy::RelationState::Peace;
        }
        found(&mut s, p0, at(3, 5));
        found(&mut s, p1, at(10, 5));
        crate::roads::connect(&mut s.map, at(3, 5), &[at(10, 5)]);
        s.player_mut(p0).gold = 10;
        assert!(crate::roads::commercial_connected(&s, p0, p1));
        s.diplomacy
            .as_mut()
            .expect("new_game enables diplomacy")
            .gpt_deals
            .push(crate::diplomacy::ActiveGptDeal {
                from: p0,
                to: p1,
                gold_per_turn: 3,
                turns_left: 10,
            });
        let wonders = map_wonders(&s);
        let all = player_incomes_all(&s, &wonders);
        assert_eq!(all[0], Some(player_income(&s, p0)));
        assert_eq!(all[1], Some(player_income(&s, p1)));
        assert_eq!(all[2], None);
    }

    #[test]
    fn alive_city_totals_by_player_matches_city_yields_sum() {
        let mut setup = GameSetup::all_ai(19);
        setup.players.truncate(3);
        let mut s = crate::new_game(&setup);
        s.player_mut(PlayerId(2)).alive = false;
        let got = alive_city_totals_by_player(&s);
        assert_eq!(got.len(), 2);
        for (pid, sum) in got {
            let mut expected = Yields::ZERO;
            for c in s.cities_of(pid) {
                let y = city_yields(&s, c).total;
                expected.food += y.food;
                expected.production += y.production;
                expected.gold += y.gold;
                expected.science += y.science;
            }
            assert_eq!(sum, expected, "totals mismatch for {pid:?}");
        }
    }

    #[test]
    fn city_totals_from_tiles_matches_city_totals_across_modifiers() {
        for faction in [
            Faction::Inca,
            Faction::Russia,
            Faction::Egypt,
            Faction::Germany,
            Faction::India,
            Faction::Switzerland,
            Faction::Mongols,
        ] {
            let mut setup = GameSetup::all_ai(7);
            setup.players.truncate(2);
            setup.players[0].faction = faction;
            let mut s = crate::new_game(&setup);
            let p0 = PlayerId(0);
            for def in crate::eras::TECHS.iter() {
                s.player_mut(p0).techs.insert(def.id);
            }
            if faction == Faction::Inca {
                s.player_mut(p0).science_conversion = ScienceConversion::Production;
                let cap_pos = s.capital_of(p0).unwrap().pos;
                for n in cap_pos.neighbors().into_iter().take(4) {
                    if s.map.move_cost(n).is_some() {
                        crate::game::spawn_unit(&mut s, p0, UnitKind::Spearman, n);
                    }
                }
            } else if faction == Faction::Russia {
                s.player_mut(p0).science_conversion = ScienceConversion::Food;
            } else if faction == Faction::Egypt {
                s.player_mut(p0).tomb_work = true;
            }
            let cid = s.capital_of(p0).unwrap().id;
            if faction == Faction::Germany {
                s.cities.get_mut(&cid).unwrap().producing = Some(ProductionItem::Project {
                    project: IndustryProject::Food,
                });
            }
            let c = &s.cities[&cid];
            let owner = s.player(p0);
            let expected = city_totals(&s, c);

            let knows = |t: TechId| owner.techs.contains(&t);
            let mut tile_totals = Yields::ZERO;
            if let Some(center) = s.map.get(c.pos) {
                tile_totals += CITY_CENTER_YIELDS + data::terrain_yields(faction, center.terrain);
                if center.has_river() {
                    tile_totals.food += crate::rivers::RIVER_CITY_FOOD;
                }
                if center.landmark.is_none() {
                    tile_totals += crate::improvements::tile_improvement_yields(
                        s.setup.rule_experiments,
                        center,
                        true,
                        knows,
                    );
                }
            }
            for h in worked_tiles(&s, c) {
                if let Some(tile) = s.map.get(h)
                    && tile.landmark.is_none()
                {
                    tile_totals += data::terrain_yields(faction, tile.terrain)
                        + crate::resources::tile_river_yields(tile)
                        + crate::improvements::tile_improvement_yields(
                            s.setup.rule_experiments,
                            tile,
                            false,
                            knows,
                        );
                }
            }
            let buildings: Vec<BuildingKind> = c.buildings.iter().copied().collect();
            let wonders: Vec<crate::wonders::Wonder> = s
                .map
                .tiles
                .iter()
                .filter(|t| t.city == Some(cid))
                .filter_map(|t| t.wonder)
                .collect();
            let active_cities: Vec<(CityId, i32)> = s
                .cities_of(p0)
                .filter(|x| x.resistance == 0)
                .map(|x| (x.id, x.population))
                .collect();
            let inca_upkeep = inca_city_food_upkeep_for(
                &s.setup.rule_experiments,
                faction,
                upkeep_unit_count(&s, p0) as i32,
                0,
                active_cities,
                cid,
            );
            let inputs = CityYieldInputs {
                rules: &s.setup.rule_experiments,
                faction,
                population: c.population,
                is_capital: true,
                resisting: c.resistance > 0,
                occupied: crate::rules::occupation::city_freeze(&s, c).is_some(),
                buildings: &buildings,
                wonders: &wonders,
                india_neighbors: s
                    .cities_of(p0)
                    .filter(|other| {
                        other.id != cid && other.pos.distance(c.pos) <= INDIA_NETWORK_RADIUS
                    })
                    .count() as i32,
                capital_distance: Some(0),
                silk_road: silk_road(&s, c),
                handicap_percent: crate::handicap::of(&s, p0).yields,
                converts_science: crate::recursive_ai::converts_science(owner),
                recursive_ai_percent: recursive_ai_percent(&s, owner, None),
                science_conversion: owner.science_conversion,
                tomb_work: owner.tomb_work,
                inca_food_upkeep: inca_upkeep,
                corridor_export: 0,
                fertilized_farms: fertilizer_farms(&s, c).len() as i32,
                item: c.producing,
                governor: crate::provinces::boosted(c, c.producing),
            };
            let got = city_totals_from_tiles(&inputs, tile_totals, knows);
            assert_eq!(got, expected, "mismatch for {faction:?}");
        }
    }
}
