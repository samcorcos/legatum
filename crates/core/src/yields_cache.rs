//! Cross-turn cache of city yield computations for view building (`view::player_view_cached`).
//!
//! A city's yields read only a few things: its position, owner, population, resistance,
//! buildings; its owner's decadence, faction,
//! technologies and post-research Science conversion; the tiles within the work radius;
//! barbarians holding any of them; and where
//! its owner's other cities and capital are (capital bonus, India network and distance,
//! and whether the Mongols' Silk Road reaches it); and every wonder in the city's territory, including beyond work radius.
//! `CityKey` holds exactly those inputs, compared by value, so an entry is reused only when
//! every input is unchanged, from any state: a cache can be shared across
//! turns, seats and even unrelated states (search rollouts) without ever going stale.
//! Rule experiments are compared once per cache (`ViewCache::begin`).
//!
//! Debug builds recompute every cached read from scratch and assert equality, so a missing
//! input fails loudly in tests instead of drifting silently.
use crate::data::CITY_WORK_RADIUS;
use crate::economy;
use crate::flat_map::FlatMap;
use crate::hex::Hex;
use crate::kind_set::KindSet;
use crate::resources::Resource;
use crate::state::{City, GameState};
use crate::types::{
    BuildingKind, CityId, Faction, PlayerId, ProductionItem, ScienceConversion, TechId, Terrain,
    Yields,
};
use crate::wonders::Wonder;

/// City yield results carried from one view build to the next. Hold one per game (or per
/// rollout); it never changes results, only how often they are computed.
#[derive(Debug, Default)]
pub struct ViewCache {
    rules: Option<crate::experiments::RuleExperiments>,
    cities: FlatMap<CityId, Option<CityCache>>,
    /// Counts view builds: within one build the state is fixed, so an entry checked against
    /// it once (`CityCache::checked`) needs no second check.
    build: u64,
    /// Map tiles holding a wonder for the current build, gathered once in `begin`.
    wonders: Vec<(usize, Hex, Wonder)>,
    /// Per-owner denial sources (`economy::denial_sources`) for the current build.
    denials: Vec<(PlayerId, Vec<Hex>)>,
}

/// Everything a city's yields read (see the module docs).
#[derive(Clone, Debug, PartialEq, Eq)]
struct CityKey {
    owner: PlayerId,
    faction: Faction,
    pos: Hex,
    population: i32,
    resistance: i32,
    /// The civ whose war freezes the city's Production (`rules::occupation::city_freeze`).
    freeze: Option<PlayerId>,
    /// Limited wars: held but not owned, so it pays nothing.
    occupied: bool,
    /// The owner's decadence, the cut taken from every yield when enabled.
    decadence: i32,
    /// The owner's cut for an easier AI (`handicap::Handicap::yields`).
    handicap: i32,
    buildings: KindSet<BuildingKind>,
    techs: KindSet<TechId>,
    science_conversion: ScienceConversion,
    recursive_ai: crate::recursive_ai::Repeats,
    /// Egypt's Royal Tomb takes the city's Production and surplus Food (`economy::yields_for_item`).
    tomb_work: bool,
    /// Inca's Mit'a army Food upkeep borne by this city (`economy::inca_city_food_upkeep`).
    inca_food_upkeep: i32,
    /// The part of it war weariness adds (`economy::inca_city_weary_food`), its own breakdown line.
    inca_weary_food: i32,
    /// The Mongols' Silk Road pays here (`economy::silk_road`).
    silk_road: bool,
    /// Tiles within the work radius, in `Hex::within_iter` order: what yields read of the
    /// centre and of the city's own tiles (`tile_key`); None for every other tile.
    tiles: Vec<TileKey>,
    wonders: Vec<(Hex, Wonder)>,
    squatted: Vec<Hex>,
    /// Whether each `squatted` hex is held by Barbarians (vs a rival empire), matching
    /// `economy::yields_base`'s denial explanation note.
    squatted_barbarian: Vec<bool>,
    /// The owner's cities (`empire_key`), in id order.
    empire: Vec<(CityId, Hex, bool, bool)>,
}

/// Terrain, resource and improvement of a tile a city's yields read: its centre and the tiles
/// it owns (`Tile::city`). The rest of the radius doesn't enter them (barbarian-held tiles are separate).
type TileKey = Option<(
    Terrain,
    Option<Resource>,
    bool,
    Option<crate::types::ImprovementKind>,
    bool,
)>;

fn city_wonders_iter<'a>(
    state: &'a GameState,
    city: &'a City,
    wonders: &'a [(usize, Hex, Wonder)],
) -> impl Iterator<Item = (Hex, Wonder)> + 'a {
    wonders
        .iter()
        .filter(|&&(i, _, _)| state.map.tiles[i].city == Some(city.id))
        .map(|&(_, h, w)| (h, w))
}

fn tile_key(state: &GameState, city: &City, h: Hex) -> TileKey {
    state
        .map
        .get(h)
        .filter(|t| h == city.pos || t.city == Some(city.id))
        .map(|t| {
            (
                t.terrain,
                t.resource,
                t.improved,
                t.terrain_improvement,
                t.pillaged,
            )
        })
}

impl CityKey {
    /// Whether this key still describes `city` in `state`, without building a new key.
    fn matches(
        &self,
        state: &GameState,
        city: &City,
        wonders: &[(usize, Hex, Wonder)],
        denials: &[Hex],
    ) -> bool {
        let owner = state.player(city.owner);
        self.owner == city.owner
            && self.faction == owner.faction
            && self.pos == city.pos
            && self.population == city.population
            && self.resistance == city.resistance
            && self.freeze == crate::rules::occupation::city_freeze(state, city)
            && self.occupied == crate::limited_wars::is_occupied(state, city)
            && self.decadence == crate::scoring::decadence_percent(state, owner.id)
            && self.handicap == crate::handicap::of(state, owner.id).yields
            && self.buildings == city.buildings
            && self.techs == owner.techs
            && self.science_conversion == owner.science_conversion
            && self.recursive_ai == owner.recursive_ai
            && self.tomb_work == owner.tomb_work
            && self.inca_food_upkeep == economy::inca_city_food_upkeep(state, city.id)
            && self.inca_weary_food == economy::inca_city_weary_food(state, city.id)
            && self.silk_road == economy::silk_road(state, city)
            && self.tiles.iter().copied().eq(city
                .pos
                .within_iter(CITY_WORK_RADIUS)
                .map(|h| tile_key(state, city, h)))
            && self
                .wonders
                .iter()
                .copied()
                .eq(city_wonders_iter(state, city, wonders))
            && self
                .empire
                .iter()
                .copied()
                .eq(state.cities_of(city.owner).map(|c| empire_key(state, c)))
            && {
                let squatted = economy::denied_near_from(city, denials);
                debug_assert_eq!(squatted, economy::denied_near(state, city));
                self.squatted == squatted
                    && self.squatted_barbarian.iter().copied().eq(squatted
                        .iter()
                        .map(|&h| economy::denied_by_barbarian(state, h)))
            }
    }

    fn of(
        state: &GameState,
        city: &City,
        wonders: &[(usize, Hex, Wonder)],
        denials: &[Hex],
    ) -> Self {
        let owner = state.player(city.owner);
        let squatted = economy::denied_near_from(city, denials);
        debug_assert_eq!(squatted, economy::denied_near(state, city));
        let squatted_barbarian = squatted
            .iter()
            .map(|&h| economy::denied_by_barbarian(state, h))
            .collect();
        Self {
            owner: city.owner,
            faction: owner.faction,
            pos: city.pos,
            population: city.population,
            resistance: city.resistance,
            freeze: crate::rules::occupation::city_freeze(state, city),
            occupied: crate::limited_wars::is_occupied(state, city),
            decadence: crate::scoring::decadence_percent(state, owner.id),
            handicap: crate::handicap::of(state, owner.id).yields,
            buildings: city.buildings.clone(),
            techs: owner.techs.clone(),
            science_conversion: owner.science_conversion,
            recursive_ai: owner.recursive_ai,
            tomb_work: owner.tomb_work,
            inca_food_upkeep: economy::inca_city_food_upkeep(state, city.id),
            inca_weary_food: economy::inca_city_weary_food(state, city.id),
            silk_road: economy::silk_road(state, city),
            tiles: city
                .pos
                .within_iter(CITY_WORK_RADIUS)
                .map(|h| tile_key(state, city, h))
                .collect(),
            wonders: city_wonders_iter(state, city, wonders).collect(),
            squatted,
            squatted_barbarian,
            empire: state
                .cities_of(city.owner)
                .map(|c| empire_key(state, c))
                .collect(),
        }
    }
}

/// What another city of the empire changes here; one only occupied links no Indian network.
fn empire_key(state: &GameState, c: &City) -> (CityId, Hex, bool, bool) {
    let occupied = crate::limited_wars::is_occupied(state, c);
    (c.id, c.pos, c.is_capital, occupied)
}

/// (population, resistance > 0, the build when it is an industry project, whether Egypt's Nile builds, whether the
/// governor's boost applies).
type TotalsSlot = (i32, bool, Option<ProductionItem>, bool, bool);

/// One city's cached results, valid while its `CityKey` holds.
#[derive(Debug)]
pub(crate) struct CityCache {
    key: CityKey,
    /// The view build (`ViewCache::build`) that last checked `key` against the state.
    checked: u64,
    /// `city_totals_squatted` by (population, resistance > 0, project item).
    totals: Vec<(TotalsSlot, Yields)>,
    /// `city_yields_mode_with_wonders(.., None, None, ..)` with nothing or one building installed, by
    /// (building, full).
    yields: Vec<((Option<BuildingKind>, bool), economy::CityYields)>,
    /// `city_yields_base_mode_with_wonders` by `full`: the build-independent part the view derives every
    /// build's yields from.
    base: Vec<(bool, economy::CityYields)>,
}

impl ViewCache {
    /// Call at the start of each view build: forgets everything if the rules differ, and
    /// drops cities that no longer exist.
    pub(crate) fn begin(&mut self, state: &GameState) {
        self.begin_common(state);
        for (i, tile) in state.map.tiles.iter().enumerate() {
            if let Some(wonder) = tile.wonder {
                self.wonders.push((i, state.map.hex_at(i), wonder));
            }
        }
    }

    /// Like [`Self::begin`], reusing map wonders already collected in `PublicView`.
    pub(crate) fn begin_with_wonders(
        &mut self,
        state: &GameState,
        wonders: &[(usize, Hex, Wonder)],
    ) {
        self.begin_common(state);
        self.wonders.extend_from_slice(wonders);
    }

    fn begin_common(&mut self, state: &GameState) {
        self.build += 1;
        if self.rules != Some(state.setup.rule_experiments) {
            self.rules = Some(state.setup.rule_experiments);
            self.cities.clear();
        }
        self.cities.retain(|id, _| state.cities.contains_key(id));
        self.wonders.clear();
        self.denials.clear();
    }

    fn ensure_denials(&mut self, state: &GameState, owner: PlayerId) -> usize {
        if let Some(pos) = self.denials.iter().position(|(p, _)| *p == owner) {
            return pos;
        }
        self.denials
            .push((owner, economy::denial_sources(state, owner)));
        self.denials.len() - 1
    }

    /// The entry for `city`, taken out of the cache (fresh if any input changed). Return it
    /// with `put` so later builds can reuse it.
    pub(crate) fn take(&mut self, state: &GameState, city: &City) -> CityCache {
        let build = self.build;
        if build == 0 {
            self.wonders.clear();
            self.denials.clear();
            for (i, tile) in state.map.tiles.iter().enumerate() {
                if let Some(wonder) = tile.wonder {
                    self.wonders.push((i, state.map.hex_at(i), wonder));
                }
            }
        }
        let existing = self.cities.get_mut(&city.id).and_then(Option::take);
        let d_idx = self.ensure_denials(state, city.owner);
        let denials = &self.denials[d_idx].1;
        let wonders = &self.wonders;
        match existing {
            Some(entry) if entry.checked == build => {
                debug_assert_eq!(
                    entry.key,
                    CityKey::of(state, city, wonders, denials),
                    "state changed in a build"
                );
                entry
            }
            Some(mut entry) if entry.key.matches(state, city, wonders, denials) => {
                debug_assert_eq!(
                    entry.key,
                    CityKey::of(state, city, wonders, denials),
                    "CityKey::matches"
                );
                entry.checked = build;
                entry
            }
            _ => CityCache {
                key: CityKey::of(state, city, wonders, denials),
                checked: build,
                totals: Vec::new(),
                yields: Vec::new(),
                base: Vec::new(),
            },
        }
    }

    pub(crate) fn put(&mut self, city: CityId, entry: CityCache) {
        if let Some(slot) = self.cities.get_mut(&city) {
            *slot = Some(entry);
        } else {
            self.cities.insert(city, Some(entry));
        }
    }
}

impl CityCache {
    /// `economy::denied_near(state, city)` for the city this entry was taken for.
    pub(crate) fn squatted(&self) -> &[Hex] {
        &self.key.squatted
    }

    /// `city_totals_squatted(state, variant, item, None, squatted)` for `city` at
    /// `population` and `resistance` (growth forecasts walk those).
    pub(crate) fn totals(
        &mut self,
        state: &GameState,
        city: &City,
        population: i32,
        resistance: i32,
        item: Option<ProductionItem>,
    ) -> Yields {
        // Totals depend on the build only through projects (Germany's industry, Egypt's Grow)
        // on Egypt's Nile, whether anything else is being built, and whether a governor picked it.
        let project = item.filter(|i| matches!(i, ProductionItem::Project { .. }));
        let slot = (
            population,
            resistance > 0,
            project,
            economy::egypt_nile_builds(item),
            crate::provinces::boosted(city, item),
        );
        let fresh = || {
            let mut variant = city.clone();
            variant.population = population;
            variant.resistance = resistance;
            let ws: Vec<_> = self
                .key
                .wonders
                .iter()
                .filter_map(|&(h, w)| state.map.index(h).map(|i| (i, w)))
                .collect();
            economy::city_totals_squatted_with_wonders(
                state,
                &variant,
                item,
                None,
                &self.key.squatted,
                Some(&ws),
            )
        };
        if let Some((_, totals)) = self.totals.iter().find(|(k, _)| *k == slot) {
            debug_assert_eq!(*totals, fresh(), "cached city totals for {:?}", city.id);
            return *totals;
        }
        let totals = fresh();
        self.totals.push((slot, totals));
        totals
    }

    /// `city_yields_mode_with_wonders(state, variant, None, None, squatted, full, wonders)` where the variant is
    /// `city` with `installed` built (`economy::install_building`), or `city` itself.
    pub(crate) fn yields(
        &mut self,
        state: &GameState,
        city: &City,
        installed: Option<BuildingKind>,
        full: bool,
    ) -> economy::CityYields {
        let slot = (installed, full);
        let fresh = || {
            let mut variant = city.clone();
            if let Some(building) = installed {
                economy::install_building(&mut variant, building);
            }
            let ws: Vec<_> = self
                .key
                .wonders
                .iter()
                .filter_map(|&(h, w)| state.map.index(h).map(|i| (i, w)))
                .collect();
            economy::city_yields_mode_with_wonders(
                state,
                &variant,
                None,
                None,
                &self.key.squatted,
                Some(&ws),
                full,
            )
        };
        if let Some((_, yields)) = self.yields.iter().find(|(k, _)| *k == slot) {
            debug_assert_eq!(*yields, fresh(), "cached city yields for {:?}", city.id);
            return yields.clone();
        }
        let yields = fresh();
        self.yields.push((slot, yields.clone()));
        yields
    }

    /// `economy::city_yields_base_mode_with_wonders(state, city, squatted, full, &wonders)`: the yields before the
    /// build-dependent part (`economy::city_yields_for_item` adds it).
    pub(crate) fn base(
        &mut self,
        state: &GameState,
        city: &City,
        full: bool,
    ) -> economy::CityYields {
        let fresh = || {
            let ws: Vec<_> = self
                .key
                .wonders
                .iter()
                .filter_map(|&(h, w)| state.map.index(h).map(|i| (i, w)))
                .collect();
            economy::city_yields_base_mode_with_wonders(
                state,
                city,
                &self.key.squatted,
                Some(&ws),
                full,
            )
        };
        if let Some((_, yields)) = self.base.iter().find(|(k, _)| *k == full) {
            debug_assert_eq!(
                *yields,
                fresh(),
                "cached city base yields for {:?}",
                city.id
            );
            return yields.clone();
        }
        let yields = fresh();
        self.base.push((full, yields.clone()));
        yields
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::test_support::*;

    #[test]
    fn working_the_royal_tomb_invalidates_cached_city_yields() {
        let mut s = game(&[0, 1]);
        s.player_mut(PlayerId(0)).faction = Faction::Egypt;
        city(&mut s, 0, hex(5, 3), 3);
        let mut cache = ViewCache::default();
        cache.begin(&s);
        crate::projects::development_forecast_cached(&s, PlayerId(0), &mut cache);
        s.player_mut(PlayerId(0)).tomb_work = true;
        cache.begin(&s);
        let reused = crate::projects::development_forecast_cached(&s, PlayerId(0), &mut cache);
        assert_eq!(
            reused,
            crate::projects::development_forecast(&s, PlayerId(0))
        );
    }
}
