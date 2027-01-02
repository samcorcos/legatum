//! What one player can see: fog applied, teammates share vision. The UI and the AI both read
//! only this, so the AI can never cheat.

use crate::combat;
use crate::data::{self, CITY_HP, FOOD_PER_POP};
use crate::economy::{self, CityYields};
use crate::forecast::{self, BankruptcyForecast, ProductionStall};
use crate::hex::Hex;
use crate::scoring;
use crate::state::{AiDifficulty, City, CityMemory, GameState, Unit};
use crate::types::*;
use crate::visibility;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::{Deref, DerefMut};
use std::sync::Arc;

#[cfg(test)]
mod forecast_tests;
pub mod guest;
#[cfg(test)]
mod guest_tests;
pub mod unmet;
#[cfg(test)]
mod unmet_tests;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileView {
    pub explored: bool,
    /// Currently in sight of this player's team.
    pub visible: bool,
    /// Known once explored.
    pub terrain: Option<Terrain>,
    /// An unexplored ruin, if known.
    pub ruin: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wonder: Option<crate::wonders::Wonder>,
    /// Built landmark, public on explored land even while the tile is in fog.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub landmark: Option<crate::landmarks::Landmark>,
    /// The wonder's one-time discovery reward has been paid, to someone. Public, like the wonder.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub wonder_found: bool,
    /// Current owner on explored land.
    pub owner: Option<PlayerId>,
    /// A map resource the viewer knows about (G11): bonus resources on every explored tile,
    /// strategic ones once the viewer knows the revealing technology. Deposits never move, so
    /// fogged tiles show them like terrain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource: Option<crate::resources::Resource>,
    /// What is left of a strategic `resource`: public and current on explored land, like roads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ground: Option<crate::resources::Ground>,
    /// A strategic resource the viewer knows ran out here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emptied: Option<crate::resources::Resource>,
    /// An improvement on the tile's resource, last seen (`Tile::improved`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub improvement: Option<TileImprovement>,
    /// The tile's road links (`Tile::road`): public, so known on every explored tile and always
    /// current (roads are laid for everyone to see, and never removed). 0 = none.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub road: u8,
    /// River edges along this tile's hex borders (`Tile::river`): public terrain feature, known
    /// on every explored tile. 0 = none.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub river: u8,
    /// Own non-city-centre tile occupied by an enemy military unit or barbarian camp: yields and
    /// strategic supply from this tile are 0 while occupied.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub blocked: bool,
}

fn is_zero_u8(v: &u8) -> bool {
    *v == 0
}

fn is_zero_i32(v: &i32) -> bool {
    *v == 0
}

fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}

impl TileView {
    /// Movement cost to enter this known tile (`Map::move_cost`: a road tile costs 1); `None`
    /// when its terrain is unknown or impassable.
    pub fn move_cost(&self) -> Option<i32> {
        self.terrain
            .and_then(Terrain::move_cost)
            .map(|c| if self.road != 0 { 1 } else { c })
    }

    /// The strategic resource here and what is left of it. A position recorded before deposits
    /// ran out has no `ground`: its deposits count as full Medium ones.
    pub fn deposit(&self) -> Option<(crate::resources::Resource, crate::resources::Ground)> {
        let r = self
            .resource
            .filter(|r| crate::resources::is_strategic(*r))?;
        let size = crate::resources::DepositSize::default();
        let full = crate::resources::Ground {
            size,
            left: size.holds(),
        };
        Some((r, self.ground.unwrap_or(full)))
    }

    pub fn has_river(&self) -> bool {
        self.river != 0
    }

    pub fn has_river_edge(&self, dir: usize) -> bool {
        (self.river & (1 << (dir % 6))) != 0
    }
}

/// A built tile improvement as the viewer sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileImprovement {
    pub kind: ImprovementKind,
    /// This Farm's additional Food from an active Fertilizer Works, before city modifiers.
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub fertilizer_food: i32,
    /// The upgraded form (Deep Mine...): known only for the viewer's own tiles.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub upgraded: bool,
    /// A technology's +1 Production on the improvement (Steam Power on Mines and Quartz Mines,
    /// Horsemanship on Pastures; the field keeps its first name): known only for the viewer's own tiles.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub railways: bool,
    /// Pillaged: yields no resource bonus and no improved-deposit supply bonus until repaired.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pillaged: bool,
}

/// What pillaging the tile this unit stands on would yield right now (own units only, when legal).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PillagePreview {
    pub improvement: ImprovementKind,
    /// Health restored (Farm/Pasture: +50, capped at 100), 0 for Gold improvements.
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub heal: i32,
    /// Instant Gold gained (Quarry/Mine/Saltpetre Works/Oil Well/Quartz Mine: 25 * (era + 1)), 0 for heal improvements.
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub gold: i32,
    /// For an empire with no Gold (the Inca, rules 144): that payout as Food in its nearest city.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub food: Option<crate::events::FoodReward>,
}

/// What building an improvement does, for its production option.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImprovementPreview {
    pub tile: Hex,
    /// Known resource on the tile, if any (`None` for non-resource terrain improvements).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource: Option<crate::resources::Resource>,
    /// What the tile gains when built (or repaired), at the owner's current technology.
    pub gain: Yields,
    /// True when this item repairs a pillaged improvement (half Production/Gold cost).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub repair: bool,
    /// The automatic upgrade the owner doesn't have yet: its name, technology and extra yields.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upgrade: Option<ImprovementUpgrade>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WonderPreview {
    pub tile: Hex,
    /// Income this tile stops giving when the wonder completes.
    pub lost: Yields,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImprovementUpgrade {
    pub tech: TechId,
    pub name: String,
    pub gain: Yields,
}

/// Packed per-tile movement info (2 bytes/tile, ~3KB per map, L1-resident) built once alongside
/// `SharedTileViews::terrain_map` so hot A* loops avoid touching the 40+ byte `Map::tiles` slice.
/// Bits: `0..=5` river edge mask, `6` road, `7` coast, `8` explored with known terrain, `9` rough
/// terrain (Hills/Forest), `14..=15` base land move cost (`0..=2`).
pub const PACKED_ROAD: u16 = 1 << 6;
pub const PACKED_COAST: u16 = 1 << 7;
pub const PACKED_EXPLORED: u16 = 1 << 8;
pub const PACKED_ROUGH: u16 = 1 << 9;
pub const PACKED_COST_SHIFT: u32 = 14;
/// Sentinel owner code in [`SharedTileViews::packed_owners`] representing an unowned tile (`None`).
pub const PACKED_NO_OWNER: u16 = 256;

/// Cloning a view shares its fogged map until a test or fixture edits a tile.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SharedTileViews(
    Arc<Vec<TileView>>,
    /// The known-terrain map (`terrain_map`), built lazily only when a caller needs `&Map`.
    #[serde(skip)]
    Arc<std::sync::OnceLock<crate::state::Map>>,
    /// Compact L1 tile-info table (`packed_tiles`) plus `has_roads`, built without allocating `Map`.
    #[serde(skip)]
    Arc<std::sync::OnceLock<(Vec<u16>, bool)>>,
    /// Compact L1 tile-owner table (`packed_owners`: `PACKED_NO_OWNER` or `owner.0 as u16`).
    #[serde(skip)]
    Arc<std::sync::OnceLock<Vec<u16>>>,
    /// Separate derived tables for alpine, ocean, and both abilities.
    #[serde(skip)]
    Arc<[std::sync::OnceLock<Vec<u16>>; 3]>,
);

impl PartialEq for SharedTileViews {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl Eq for SharedTileViews {}

impl SharedTileViews {
    /// The map as the viewer knows it: known terrain, Grassland where unexplored, no owners.
    pub fn terrain_map(&self, width: i32, height: i32) -> &crate::state::Map {
        self.1.get_or_init(|| {
            let mut map = crate::state::Map::new(width, height, Terrain::Grassland);
            for (tile, known) in map.tiles.iter_mut().zip(self.0.iter()) {
                let terrain = known.terrain.unwrap_or(Terrain::Grassland);
                tile.terrain = terrain;
                tile.road = known.road;
                tile.river = known.river;
                map.roaded |= known.road != 0;
            }
            map
        })
    }

    /// Compact L1-packed per-tile movement info plus `has_roads`, built without allocating `Map`.
    pub fn packed_tiles(&self) -> (&[u16], bool) {
        let (packed, has_roads) = self.2.get_or_init(|| {
            let mut packed = Vec::with_capacity(self.0.len());
            let mut has_roads = false;
            for known in self.0.iter() {
                let (bits, road) = pack_tile_view(known);
                has_roads |= road;
                packed.push(bits);
            }
            (packed, has_roads)
        });
        (packed.as_slice(), *has_roads)
    }

    /// Compact L1-packed per-tile owner codes (`PACKED_NO_OWNER` for `None`, else `owner.0 as u16`),
    /// shared across cloned views and invalidated on tile mutation.
    pub fn packed_owners(&self) -> &[u16] {
        self.3
            .get_or_init(|| {
                self.0
                    .iter()
                    .map(|t| t.owner.map_or(PACKED_NO_OWNER, |o| u16::from(o.0)))
                    .collect()
            })
            .as_slice()
    }

    pub(crate) fn with_packed(tiles: Vec<TileView>, packed: Vec<u16>, has_roads: bool) -> Self {
        let lock = std::sync::OnceLock::new();
        let _ = lock.set((packed, has_roads));
        Self(
            Arc::new(tiles),
            Arc::new(std::sync::OnceLock::new()),
            Arc::new(lock),
            Arc::new(std::sync::OnceLock::new()),
            Default::default(),
        )
    }

    /// Like [`Self::terrain_map`], returning the L1-packed per-tile movement info alongside it.
    pub fn terrain_map_and_packed(&self, width: i32, height: i32) -> (&crate::state::Map, &[u16]) {
        (self.terrain_map(width, height), self.packed_tiles().0)
    }

    fn edit(&mut self) -> &mut Vec<TileView> {
        self.1 = Default::default();
        self.2 = Default::default();
        self.3 = Default::default();
        self.4 = Default::default();
        Arc::make_mut(&mut self.0)
    }
}

#[inline(always)]
fn pack_tile_view(known: &TileView) -> (u16, bool) {
    let terrain = known.terrain.unwrap_or(Terrain::Grassland);
    let road = known.road != 0;
    let base = if road {
        if terrain.move_cost().is_some() {
            1u16
        } else {
            0u16
        }
    } else {
        terrain.move_cost().unwrap_or(0) as u16
    };
    let mut bits = u16::from(known.river & 0x3f) | (base << PACKED_COST_SHIFT);
    if road {
        bits |= PACKED_ROAD;
    }
    if terrain == Terrain::Coast {
        bits |= PACKED_COAST;
    }
    if known.explored && known.terrain.is_some() {
        bits |= PACKED_EXPLORED;
    }
    if known
        .terrain
        .is_some_and(|t| matches!(t, Terrain::Hills | Terrain::Forest))
    {
        bits |= PACKED_ROUGH;
    }
    (bits, road)
}

impl From<Vec<TileView>> for SharedTileViews {
    fn from(tiles: Vec<TileView>) -> Self {
        Self(
            Arc::new(tiles),
            Default::default(),
            Default::default(),
            Default::default(),
            Default::default(),
        )
    }
}

impl Deref for SharedTileViews {
    type Target = Vec<TileView>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for SharedTileViews {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.edit()
    }
}

impl<'a> IntoIterator for &'a SharedTileViews {
    type Item = &'a TileView;
    type IntoIter = std::slice::Iter<'a, TileView>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<'a> IntoIterator for &'a mut SharedTileViews {
    type Item = &'a mut TileView;
    type IntoIter = std::slice::IterMut<'a, TileView>;

    fn into_iter(self) -> Self::IntoIter {
        self.edit().iter_mut()
    }
}

/// Bitmask index over `DiplomacyView` for O(1) `teams_at_war`, `teams_allied`, and
/// `open_borders` queries on games with up to 64 teams (larger team ids fall back to
/// scanning `DiplomacyView`).
#[derive(Debug)]
struct DiplomacyLookup {
    war: [u64; 64],
    allied: [u64; 64],
    open_borders: [u64; 64],
}

impl DiplomacyLookup {
    fn build(d: &crate::diplomacy::DiplomacyView) -> Self {
        let mut seen = [0u64; 64];
        let mut war = [0u64; 64];
        let mut allied = [0u64; 64];
        let mut open_borders = [0u64; 64];
        for r in &d.relations {
            let (a, b) = (r.a.0 as usize, r.b.0 as usize);
            if a < 64 && b < 64 && (seen[a] & (1u64 << b)) == 0 {
                seen[a] |= 1u64 << b;
                seen[b] |= 1u64 << a;
                match r.state {
                    crate::diplomacy::RelationState::War => {
                        war[a] |= 1u64 << b;
                        war[b] |= 1u64 << a;
                    }
                    crate::diplomacy::RelationState::Alliance => {
                        allied[a] |= 1u64 << b;
                        allied[b] |= 1u64 << a;
                    }
                    crate::diplomacy::RelationState::Peace => {}
                }
            }
        }
        for &(ta, tb) in &d.open_borders {
            let (a, b) = (ta.0 as usize, tb.0 as usize);
            if a < 64 && b < 64 {
                open_borders[a] |= 1u64 << b;
                open_borders[b] |= 1u64 << a;
            }
        }
        Self {
            war,
            allied,
            open_borders,
        }
    }
}

/// Shared diplomacy view with a lazily populated O(1) bitmask index, dropped on any mutable
/// access (like `SharedTileViews`). Serialized identically to `DiplomacyView`.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SharedDiplomacy(
    Arc<crate::diplomacy::DiplomacyView>,
    #[serde(skip)] Arc<std::sync::OnceLock<DiplomacyLookup>>,
);

impl PartialEq for SharedDiplomacy {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl Eq for SharedDiplomacy {}

impl SharedDiplomacy {
    #[inline(always)]
    fn lookup(&self) -> &DiplomacyLookup {
        if let Some(cached) = self.1.get() {
            return cached;
        }
        self.lookup_slow()
    }

    #[cold]
    #[inline(never)]
    fn lookup_slow(&self) -> &DiplomacyLookup {
        self.1.get_or_init(|| DiplomacyLookup::build(&self.0))
    }

    #[inline(always)]
    pub(crate) fn is_war(&self, a: TeamId, b: TeamId) -> bool {
        let (ai, bi) = (a.0 as usize, b.0 as usize);
        if ai < 64 && bi < 64 {
            (self.lookup().war[ai] & (1u64 << bi)) != 0
        } else {
            crate::diplomacy::relation_between(&self.0.relations, a, b)
                .is_some_and(|r| r.state == crate::diplomacy::RelationState::War)
        }
    }

    #[inline(always)]
    pub(crate) fn is_allied(&self, a: TeamId, b: TeamId) -> bool {
        let (ai, bi) = (a.0 as usize, b.0 as usize);
        if ai < 64 && bi < 64 {
            (self.lookup().allied[ai] & (1u64 << bi)) != 0
        } else {
            crate::diplomacy::relation_between(&self.0.relations, a, b)
                .is_some_and(|r| r.state == crate::diplomacy::RelationState::Alliance)
        }
    }

    #[inline(always)]
    pub(crate) fn has_open_borders(&self, a: TeamId, b: TeamId) -> bool {
        let (ai, bi) = (a.0 as usize, b.0 as usize);
        if ai < 64 && bi < 64 {
            (self.lookup().open_borders[ai] & (1u64 << bi)) != 0
        } else {
            self.0.open_borders.contains(&crate::diplomacy::pair(a, b))
        }
    }
}

impl From<crate::diplomacy::DiplomacyView> for SharedDiplomacy {
    fn from(value: crate::diplomacy::DiplomacyView) -> Self {
        Self(Arc::new(value), Default::default())
    }
}

impl Deref for SharedDiplomacy {
    type Target = crate::diplomacy::DiplomacyView;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for SharedDiplomacy {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.1 = Default::default();
        Arc::make_mut(&mut self.0)
    }
}

/// A view part that AI projections clone often but rarely edit: cloning shares it, and the
/// first edit copies it (like `SharedTileViews`). Serialized exactly as the inner value.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Shared<T>(Arc<T>);

impl<T> From<T> for Shared<T> {
    fn from(value: T) -> Self {
        Self(Arc::new(value))
    }
}

impl<T> Deref for Shared<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

fn shared_set_is_empty<T>(set: &Shared<BTreeSet<T>>) -> bool {
    set.is_empty()
}

impl<T: Clone> DerefMut for Shared<T> {
    fn deref_mut(&mut self) -> &mut T {
        Arc::make_mut(&mut self.0)
    }
}

impl<T> FromIterator<T> for Shared<Vec<T>> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        Self(Arc::new(iter.into_iter().collect()))
    }
}

impl<T: Clone> IntoIterator for Shared<Vec<T>> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        Arc::unwrap_or_clone(self.0).into_iter()
    }
}

impl<'a, T> IntoIterator for &'a Shared<Vec<T>> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<'a, T: Clone> IntoIterator for &'a mut Shared<Vec<T>> {
    type Item = &'a mut T;
    type IntoIter = std::slice::IterMut<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        Arc::make_mut(&mut self.0).iter_mut()
    }
}

#[cfg(test)]
#[test]
fn shared_tiles_clone_copies_only_on_write_and_keeps_json_array() {
    let tile = TileView {
        explored: true,
        visible: true,
        terrain: Some(Terrain::Grassland),
        ruin: false,
        wonder: None,
        landmark: None,
        wonder_found: false,
        owner: None,
        resource: None,
        ground: None,
        emptied: None,
        improvement: None,
        road: 0,
        river: 0,
        blocked: false,
    };
    let original: SharedTileViews = vec![tile.clone()].into();
    let mut projected = original.clone();
    assert!(Arc::ptr_eq(&original.0, &projected.0));
    assert_eq!(
        serde_json::to_string(&original).unwrap(),
        serde_json::to_string(&vec![tile]).unwrap()
    );
    projected[0].visible = false;
    assert!(!Arc::ptr_eq(&original.0, &projected.0));
    assert!(original[0].visible);
    assert_eq!(
        serde_json::from_str::<SharedTileViews>(&serde_json::to_string(&projected).unwrap())
            .unwrap(),
        projected
    );
}

/// The Siege upgrade of one of the viewer's units (`rules::siege`): the Gold price and, when it
/// cannot be bought now, the reason in words (technology, Mongol era, territory, Gold, Iron).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiegeOffer {
    pub price: Breakdown,
    pub blocker: Option<String>,
    /// Gold is the only thing missing: it can be bought as soon as the treasury has the price.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub waits_for_gold: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitView {
    pub id: UnitId,
    pub owner: PlayerId,
    pub kind: UnitKind,
    pub pos: Hex,
    pub hp: i32,
    pub moves_left: i32,
    pub max_moves: i32,
    /// Only for this player's own units.
    pub goto: Option<Hex>,
    /// Only the viewer's own confirmed route; other players' plans are private.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub path: Vec<Hex>,
    /// This turn's default walk out of closed land. Only the owner sees it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_path: Option<Vec<Hex>>,
    /// Only the owner knows whether this route stops instead of replanning.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub path_stop_on_block: bool,
    /// Private intent, visible only to the owner. Absent in older saves/views.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub automation: Option<Automation>,
    /// Private standing order; the combat defense bonus below is independent of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub standing_order: Option<StandingOrder>,
    /// Owner-only request for a new decision, even if this unit is fortified.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub needs_orders: bool,
    /// Own units only: the enemy unit an attack order pursues (see `Unit::attack_target`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack_target: Option<UnitId>,
    pub fortify: i32,
    /// Own units only; creation times of foreign units are private.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_turn: Option<u32>,
    pub strength: i32,
    pub ranged: i32,
    pub range: i32,
    pub military: bool,
    /// Percent off its base strength on an easier level (`handicap`).
    #[serde(default, skip_serializing_if = "crate::state::is_zero_i32")]
    pub handicap: i32,
    /// Promotion level (0..=5, or 6 for Sparta), public like Civ 6's promotion pips: every forecast against
    /// this unit includes it.
    #[serde(default)]
    pub level: u8,
    /// Own military units only: cumulative combat experience.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xp: Option<u32>,
    /// Own military units only: cumulative XP for the next level; None at the maximum level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xp_next: Option<u32>,
    /// Chosen veteran specializations (public, like `level`, so every combat forecast includes them).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub promotions: Vec<VeteranPerk>,
    /// Deterministic or player-chosen veteran name (visible only where the unit itself is visible).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Own units only: the unit's battle record (battles, enemies destroyed, cities taken).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record: Option<crate::state::BattleRecord>,
    /// Own ground combat units only: when an unpicked veteran promotion tier is ready, the two
    /// binary A/B choices available via `Order::PromoteUnit`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promotion_choices: Option<[VeteranPerk; 2]>,
    /// The civ this unit is locked in its city against, until Peace with it
    /// (`rules::occupation::lock`). Filled for every unit the viewer sees (2104): the lock follows
    /// from public facts, the city's previous owner and the war.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub occupation_lock: Option<PlayerId>,
    /// Gold to upgrade now, if possible (own units in own territory with the tech).
    pub upgrade_cost: Option<i32>,
    /// The upgrade this unit takes (the most advanced researched form the stockpiles
    /// can pay for, `rules::units::supplied_upgrade_plan`) and the paid forms along the way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upgrade_to: Option<UnitKind>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub upgrade_steps: Vec<UnitKind>,
    #[serde(default)]
    pub upgrade_breakdown: Option<Shared<Breakdown>>,
    /// Own units: the strategic resource the upgrade costs in the rules without Industry (Spearman→Phalangite: Iron).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upgrade_need: Option<crate::resources::Resource>,
    /// The materials this upgrade costs, beyond what the unit cost already
    /// (`industry::upgrade_costs`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub upgrade_supply_needs: Vec<crate::industry::Cost>,
    /// Own units: why the stockpiles can't pay for the upgrade now (the build card's sentence).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upgrade_supply_blocker: Option<String>,
    /// Own units whose upgrade stops short of the newest researched form for want of materials
    /// (`rules::units::upgrade_held_back`): that form and what it lacks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upgrade_held_back: Option<UpgradeHeldBack>,
    /// Full researched upgrade path and price breakdown when `upgrade_to` stopped short of a newer
    /// researched form at turn start, so clients can project the unlocked upgrade when an earlier
    /// order in the plan frees materials (a build switched away).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upgrade_full_plan: Option<UpgradeFullPlan>,
    /// The unit has bought Siege (`Unit::siege`): its attacks on a city ignore the Walls its owner's
    /// technology reaches. Public: the siege gear is drawn beside it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub siege: bool,
    /// Own land military units without Siege, once Mathematics is known: its price and why it
    /// cannot be bought now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub siege_offer: Option<Shared<SiegeOffer>>,
    pub sight: Option<i32>,
    pub resting_heal: Option<Shared<Breakdown>>,
    /// Own units only: Gold per turn of upkeep disbanding this unit saves (0 for units that pay
    /// none, such as Scouts and Settlers, or while it sits in the free allowance).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disband_saves: Option<i32>,
    /// Own units only: pillage preview when this unit can legally pillage the tile it stands on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pillage: Option<PillagePreview>,
}

impl UnitView {
    /// Slim copy for combat-only simulations (`PlayerView::clone_for_combat_sim`): preserves
    /// every field combat forecasts and `add_siege_cover` inspect while dropping non-combat heap
    /// fields (`path`, `name`, `record`, upgrade/pillage UI previews).
    pub(crate) fn slim_for_combat(&self) -> Self {
        Self {
            id: self.id,
            owner: self.owner,
            kind: self.kind,
            pos: self.pos,
            hp: self.hp,
            moves_left: self.moves_left,
            max_moves: self.max_moves,
            goto: self.goto,
            path: Vec::new(),
            exit_path: None,
            path_stop_on_block: false,
            automation: self.automation,
            standing_order: self.standing_order,
            needs_orders: self.needs_orders,
            attack_target: self.attack_target,
            fortify: self.fortify,
            created_turn: self.created_turn,
            strength: self.strength,
            ranged: self.ranged,
            range: self.range,
            military: self.military,
            handicap: self.handicap,
            level: self.level,
            xp: self.xp,
            xp_next: self.xp_next,
            promotions: self.promotions.clone(),
            name: None,
            record: None,
            promotion_choices: self.promotion_choices,
            occupation_lock: self.occupation_lock,
            upgrade_cost: self.upgrade_cost,
            upgrade_to: self.upgrade_to,
            upgrade_steps: Vec::new(),
            upgrade_breakdown: None,
            upgrade_need: self.upgrade_need,
            upgrade_supply_needs: Vec::new(),
            upgrade_supply_blocker: None,
            upgrade_held_back: None,
            upgrade_full_plan: None,
            siege: self.siege,
            siege_offer: self.siege_offer.clone(),
            sight: self.sight,
            resting_heal: None,
            disband_saves: self.disband_saves,
            pillage: None,
        }
    }
}

/// The newest researched form a unit's upgrade skips for want of materials.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpgradeHeldBack {
    pub to: UnitKind,
    /// The resource it costs and the stockpile lacks ("Musketman needs Niter").
    pub need: crate::resources::Resource,
    /// Industry (Beta) (#3691): the material (`Steel`, `Munitions`, `Machines`, or raw)
    /// holding back this upgrade when `industry` is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supply_need: Option<crate::industry::SupplyKind>,
    /// The first sentence of the refusal ("Needs 10 Niter: you have 4."); the fix is on the build card.
    pub reason: String,
}

/// Full researched upgrade path and price quote when `UnitView::upgrade_to` stopped short at turn start.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpgradeFullPlan {
    pub to: UnitKind,
    pub steps: Vec<UnitKind>,
    pub breakdown: Shared<Breakdown>,
}

/// Military upkeep effect of building one more of this unit, for the production picker card
/// (legatum-ui: "every build card shows its ongoing cost"). Absent for civilian units,
/// buildings and projects, which have no upkeep.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpkeepPreview {
    /// True while the empire still has a free military slot for this unit.
    pub free: bool,
    /// Free military slots left before this unit (0 once all are used).
    pub free_slots_left: i32,
    /// Gold/turn this unit costs once paid (1, or 3 for the Switzerland).
    pub rate: i32,
    /// The empire's net Gold/turn after building this unit.
    pub gold_per_turn_after: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductionOption {
    pub item: ProductionItem,
    pub cost: i32,
    /// Additional Food before modifiers the proposed Fertilizer Works would add.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fertilizer_food: Option<i32>,
    /// A human player's map highlights the affected Farms.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fertilizer_farms: Vec<Hex>,
    /// Progress this item would have if selected now: its own progress when active, else its
    /// banked progress plus any unassigned Production (overflow, idle banking).
    pub production_stored: i32,
    /// Progress banked for this item from an earlier switch (0 for the active build).
    #[serde(default)]
    pub production_banked: i32,
    /// Full purchase price, independent of the active build and stored progress.
    pub buy_cost: Option<i32>,
    #[serde(default)]
    pub buy_blocker: Option<String>,
    /// Why buying is blocked, as data (`buy_blocker` words it). The AI reads this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub buy_block: Option<economy::BuyBlock>,
    #[serde(default)]
    pub buy_quote: Option<economy::BuyQuote>,
    /// Income with this item's automatic tile priorities, at the current population.
    pub yields: CityYields,
    /// What this building or improvement changes in this city. Full views only; None for other items, and where the
    /// engine can't promise a number (`building_gains`), so the listed yields stand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gain: Option<Box<economy::BuildingGain>>,
    /// Turns at this item's production rate, including transferable stored progress and purchases of
    /// this item. Assumes sufficient population and space to spawn a completed unit.
    /// -1 during resistance or when more production is needed and none accumulates.
    pub turns: i32,
    /// The strategic resource this item costs in the rules without Industry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supply_need: Option<crate::resources::Resource>,
    /// The materials this item costs, once (`industry::item_costs`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub supply_needs: Vec<crate::industry::Cost>,
    /// Why this item can't start now for lack of materials, with how to get more. It can
    /// still be queued behind other work; the queue starts it once there is enough.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_blocker: Option<String>,
    /// A unit with nowhere to stand, or an aircraft with no hangar slot, now: queued, it waits
    /// (`economy::placement_blocker`). Present in both `Full` and `Decisions` views.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_room: bool,
    /// Military upkeep effect of building this unit now; None for civilians, buildings and
    /// projects (no upkeep).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upkeep: Option<UpkeepPreview>,
    /// For an Improvement item: its tile and what it adds (plus the upgrade still to come).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub improvement: Option<ImprovementPreview>,
    /// For a tile wonder: the yield replaced on completion.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wonder: Option<WonderPreview>,
    /// True when completing or buying this item consumes city population, 1 for each of its `units`
    /// (Settlers, and Russian land military under Mass Conscription).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub consumes_population: bool,
    /// The units one build or purchase gives: 2 Conscripts, else 1 (`economy::units_made`).
    #[serde(default = "economy::one", skip_serializing_if = "economy::is_one")]
    pub units: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueBlocker {
    pub item: ProductionItem,
    pub reason: String,
}

fn prerequisite(c: &City, item: ProductionItem) -> Option<BuildingKind> {
    match item {
        ProductionItem::Building {
            building: BuildingKind::UpgradeWalls,
        } if !c.walls_complete() => Some(BuildingKind::Walls),
        ProductionItem::Building {
            building: BuildingKind::FertilizerWorks,
        } if !c.buildings.has_building(BuildingKind::Mill) => Some(BuildingKind::Mill),
        ProductionItem::Building {
            building: BuildingKind::HaberBoschPlant,
        } if !c.buildings.has_building(BuildingKind::Factory) => Some(BuildingKind::Factory),
        ProductionItem::Building { building } => crate::data::building_predecessor(building)
            .filter(|previous| !c.buildings.has_building(*previous)),
        _ => None,
    }
}

/// Check the same missing chain the picker appends, including otherwise hidden
/// requirements after each predecessor. Pending orders decide which item starts now.
fn upgrade_blocker(state: &GameState, c: &City, item: ProductionItem) -> Option<QueueBlocker> {
    let mut building = prerequisite(c, item)?;
    let mut chain = vec![item];
    loop {
        let parent = ProductionItem::Building { building };
        chain.push(parent);
        let Some(next) = prerequisite(c, parent) else {
            break;
        };
        building = next;
    }
    let mut projected = c.clone();
    projected.production_queue.clear();
    projected.producing = None;
    for (index, item) in chain.into_iter().rev().enumerate() {
        let continuing = index == 0 && c.producing == Some(item);
        if let Some(reason) =
            crate::rules::cities::project_queue_item(state, &mut projected, item, continuing)
        {
            return Some(QueueBlocker { item, reason });
        }
    }
    None
}

/// A researched item the city can't choose now, and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnavailableOption {
    pub item: ProductionItem,
    pub cost: i32,
    pub reason: String,
    /// Missing in-city predecessor for a building upgrade. Kept as data so the UI does not
    /// infer upgrade paths from the wording of `reason`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prerequisite_building: Option<BuildingKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queue_blocker: Option<QueueBlocker>,
    /// As `ProductionOption::gain`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gain: Option<Box<economy::BuildingGain>>,
    /// Progress banked for this item, waiting until the city can build it again.
    pub production_banked: i32,
}

/// The current owner captured this city on `turn` (the chronicle records every capture).
fn taken_on(state: &GameState, c: &City, turn: u32) -> bool {
    state.history.chronicle.iter().rev().any(|e| {
        matches!(e, crate::history::Chronicle::Captured { turn: t, by, city, .. }
            if *t == turn && *by == c.owner && *city == c.name)
    })
}

/// A governor's build at normal speed (`CityDetail::normal_speed`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NormalSpeed {
    pub yields: CityYields,
    /// Turns to finish; None for a project or with no output.
    pub turns: Option<i32>,
}

/// Full detail, only for this player's own cities.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CityDetail {
    /// Net Food change from the road network, included in yields.
    #[serde(default, skip_serializing_if = "crate::orders::is_zero")]
    pub shared_food: i32,
    /// What this city sends to Byzantium's capital, or what the capital receives, included in
    /// yields (`capital_supply`, #5298).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capital_supply: Option<Box<crate::capital_supply::SupplyView>>,
    /// The Mongols' Silk Road pays here this turn (`economy::silk_road`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub silk_road: bool,
    /// The owner took this city from another founder, so a Raze control is relevant.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub captured: bool,
    /// Original capital status survives capture; replacement capitals do not have it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub original_capital: bool,
    /// Last owner, owner-only while the city is held; used to value denial.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub former_owner: Option<PlayerId>,
    /// Why a captured city cannot be razed now; None means Raze is legal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raze_blocker: Option<String>,
    pub yields: CityYields,
    #[serde(default)]
    pub idle_yields: Option<CityYields>,
    /// What corruption takes from this Indian city. Full views only; None close to the
    /// capital, where it takes nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corruption: Option<economy::CityCorruption>,
    pub food_stored: i32,
    pub growth_threshold: i32,
    #[serde(default)]
    pub growth_breakdown: Breakdown,
    /// None when the city is not growing.
    pub turns_to_grow: Option<i32>,
    pub producing: Option<ProductionItem>,
    #[serde(default)]
    pub production_queue: Vec<ProductionItem>,
    pub production_stored: i32,
    pub production_cost: Option<i32>,
    pub turns_to_complete: Option<i32>,
    /// Egypt's building is held until its population requirement returns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub food_construction_paused: Option<String>,
    /// Why a unit with enough production cannot complete next turn, after growth.
    pub production_stall: Option<ProductionStall>,
    /// Most Production banked while nothing is being built: the idle cap with an
    /// empty plan, or the first queued item's cost while the queue waits.
    pub idle_production_cap: i32,
    /// Production lost next turn if this city stays idle or waiting, at current yields.
    pub idle_production_waste: i32,
    /// Progress a building in this city gains per turn at current yields (Production, or
    /// Egypt's surplus Food conversion): the app times queued rows the options don't price,
    /// such as later Upgrade Walls copies.
    #[serde(default)]
    pub building_rate: i32,
    pub buy_cost: Option<i32>,
    pub buildings: Vec<BuildingKind>,
    pub options: Vec<ProductionOption>,
    /// Researched units and buildings this city can't choose or queue right now, with the
    /// reason (a Settler at population 1, a building's population gate or missing lower
    /// tier). Shown greyed out; Great Works have their own section and are not listed.
    #[serde(default)]
    pub unavailable: Vec<UnavailableOption>,
    /// Progress banked per item from earlier switches, sorted by item.
    #[serde(default)]
    pub production_banked: Vec<crate::state::BankedProduction>,
    /// Every tile the city owns, its centre included. Those within its reach (`capital_supply::reach`)
    /// are worked (`yields.worked`, plus the centre); the rest only block rivals.
    pub territory: Vec<Hex>,
    /// Tiles claimed by population growth, in claim order (purchased tiles and the founding ring
    /// are excluded). Present only when `CityDetail` is populated in full views (the city's owner
    /// in a seated player view, or every city in an omniscient observer view); empty in decision
    /// and tactical views.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub grown_tiles: Vec<Hex>,
    /// The tile the city claims when it next grows (`rules::cities::next_claim`), or None
    /// when no unowned tile touches its territory.
    pub next_claim: Option<ClaimPreview>,
    /// The price before the ring surcharge: `TILE_GOLD_BASE` plus `TILE_GOLD_PER_TILE` per tile
    /// the city gained since founding (grown or bought). A tile costs this times
    /// `100 + TILE_RING_STEP_PERCENT * (ring - 1)` percent.
    #[serde(default)]
    pub tile_base_price: i32,
    /// Explored unowned tiles touching this city's borders within its reach (`capital_supply::reach`),
    /// nearest ring first, each with its price (`Order::BuyTile`). Tiles beyond the radius only
    /// come from growth. Empty in a decision view.
    #[serde(default)]
    pub buyable_tiles: Vec<BuyableTile>,
    /// Why this city cannot buy any tile this turn (its purchase is used, an occupation freeze,
    /// resistance, or no explored tile to buy), or None. Gold is not part of it: each tile's
    /// price is in `buyable_tiles`. None in a decision view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub buy_tile_blocker: Option<String>,
    pub resistance: i32,
    /// Turns until starvation costs a population at current yields: stored Food runs out and the
    /// next deficit shrinks the city. None while fed, resisting, or at population 1 (which cannot
    /// shrink).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turns_to_starve: Option<i32>,
    /// Turns until the city is back to full HP if nothing damages it, at `data::CITY_HEAL` per
    /// turn. None at full HP.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turns_to_heal: Option<i32>,
    /// An at-war military unit stands next to the city, so it regains no HP at the end of this
    /// turn (it doesn't heal on a turn it takes damage either).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub heal_blocked: bool,
    /// Under attack. Only upgrades and the wonder wait.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub walls_blocked: bool,
    /// Wall health added after combat, before clamping to missing health.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_work: Option<i32>,
    /// Turns until passive Walls repair begins (`0` when quiet and repairing at the end of this
    /// turn, unless `walls_repair_blocked`). Set for damaged standing Walls and damaged or
    /// breached Walls of Constantinople; None otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub walls_repair_in: Option<u32>,
    /// An at-war military unit stands next to a city with damaged standing regular Walls, pausing
    /// passive Walls repair until it leaves.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub walls_repair_blocked: bool,
    /// The city took battle damage on the turn that just resolved (`City.last_attacked_turn`),
    /// and the current owner already held it then: the hits that won a city are its new owner's own,
    /// so a city taken that turn says no. Owner-only like the rest of the detail; the app's siege
    /// alerts read it on a loaded game, where no turn report exists.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub attacked_last_turn: bool,
    /// What this city can make only from a population (the Settler at 2, upgrade buildings), in
    /// population order. Lists every such item it could otherwise make, reached or not, so a
    /// growth notice can name what the new population unlocked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub population_unlocks: Vec<PopulationUnlock>,
    /// Held in a limited war, not owned (`limited_wars::is_occupied`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub occupied: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub colony: bool,
    /// Provinces: the province this city is in (`Province::id`). None in a city run by hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub province: Option<u32>,
    /// Provinces: the governor picked the active build, so it is built with the boost.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub governed: bool,
    /// Provinces: the active build without the governor's boost, for a player or a mission that
    /// takes it over. Only in a person's full view of a `governed` city.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub normal_speed: Option<NormalSpeed>,
    /// Provinces: what the governor builds after the active item if nobody orders anything. Only
    /// in a person's own full view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub governor_next: Option<ProductionItem>,
    /// Provinces: the border neighbour within `governor::WALLS_BORDER_RANGE` tiles when the
    /// governor picked Walls, so the city panel can explain why. Only in a person's own full view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub governor_walls_neighbour: Option<PlayerId>,
    /// Provinces: the governor asks whether to build a Forge here.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub asks_forge: bool,
}

/// A tile a city can buy, with its ring and price.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuyableTile {
    pub tile: Hex,
    /// Hex distance from the city (1 to the city's reach).
    pub ring: i32,
    /// Gold to buy it now.
    pub price: i32,
    /// What the natural wonder on it would add to this city each turn, with the city as it is today.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wonder_gain: Option<Yields>,
}

/// The tile a city's next growth claims, with what it adds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClaimPreview {
    pub tile: Hex,
    /// The tile's yields for the owner (terrain plus known resources).
    pub yields: Yields,
    /// Within the work radius, so the city works it as soon as it is claimed; otherwise it only
    /// blocks rivals.
    pub worked: bool,
}

/// An item gated by city population.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PopulationUnlock {
    pub population: i32,
    pub item: ProductionItem,
}

/// The population an item needs before it can start (Settler) or begin (upgrade buildings).
pub fn item_min_population(item: ProductionItem) -> i32 {
    match item {
        ProductionItem::Unit {
            unit: UnitKind::Settler,
        } => data::SETTLER_MIN_POP,
        ProductionItem::Building { building } | ProductionItem::Wonder { building, .. } => {
            data::building_min_population(building)
        }
        _ => 0,
    }
}

/// The population `item` needs in `owner`'s city, including Russian Mass Conscription's pop >= 2 gate
/// (3 for Conscripts)
/// and Industry (Beta) Forge's pop 3 gate.
pub fn item_min_population_for(state: &GameState, owner: PlayerId, item: ProductionItem) -> i32 {
    if economy::consumes_population(state, owner, item) {
        economy::min_population(state, owner, item)
    } else if let ProductionItem::Building { building } | ProductionItem::Wonder { building, .. } =
        item
    {
        state
            .setup
            .rule_experiments
            .building_min_population(building)
    } else {
        item_min_population(item)
    }
}

/// An aircraft of the viewer's team, in a city's hangar (`rules::air`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AircraftView {
    pub id: UnitId,
    pub owner: PlayerId,
    pub kind: UnitKind,
    pub city: CityId,
    pub hp: i32,
    /// Promotion level (0..=5, or 6 for Sparta); every strike and interception forecast includes it.
    #[serde(default)]
    pub level: u8,
    /// Cumulative combat experience.
    #[serde(default)]
    pub xp: u32,
    /// Cumulative XP for the next level; None at the maximum level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xp_next: Option<u32>,
    /// Chosen air veteran specializations; every strike and duel forecast includes them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub promotions: Vec<crate::types::VeteranPerk>,
    /// When an unpicked air promotion tier is ready, the two choices (`Order::PromoteUnit`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promotion_choices: Option<[crate::types::VeteranPerk; 2]>,
    /// Its nose-art name, earned with its third air promotion or chosen by its owner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Its battle record: strikes and air duels fought, enemy units destroyed.
    #[serde(default, skip_serializing_if = "crate::state::BattleRecord::is_empty")]
    pub record: crate::state::BattleRecord,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upgrade_cost: Option<i32>,
    /// Every line it can upgrade along now, the default first (`data::upgrade_choices`): one
    /// for most aircraft, a Fighter and a Bomber for a Biplane once Air Power is known. Empty
    /// when it cannot upgrade.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub upgrade_options: Vec<AircraftUpgradeOption>,
    /// What it regains on a turn it rests in its hangar (no order, no interception).
    #[serde(default)]
    pub resting_heal: Breakdown,
}

/// One line an aircraft can upgrade along now (`Order::UpgradeAircraft::to` is `via`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AircraftUpgradeOption {
    /// The first form on this line (Fighter or Bomber for a Biplane).
    pub via: UnitKind,
    /// The newest researched form it becomes.
    pub to: UnitKind,
    /// Gold for the whole upgrade.
    pub cost: i32,
}

/// Aircraft in a rival hangar currently visible to this player's team. A sighting exposes
/// only the kind and base, never aircraft health, supply or upgrade information.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AirSighting {
    pub owner: PlayerId,
    pub kind: UnitKind,
    pub city: CityId,
}

/// The aircraft in the hangars of `team`'s cities.
pub fn aircraft_views(state: &GameState, team: TeamId) -> Vec<AircraftView> {
    state
        .aircraft
        .iter()
        .filter_map(|a| {
            let owner = state.cities.get(&a.city)?.owner;
            (state.team_of(owner) == team).then_some(AircraftView {
                id: a.id,
                owner,
                kind: a.kind,
                city: a.city,
                hp: a.hp,
                level: crate::rules::promotion::level_for_rules(
                    state.setup.rule_experiments.faction_rules_off,
                    state.player(owner).faction,
                    a.xp,
                ),
                xp: a.xp,
                xp_next: crate::rules::promotion::next_level_xp_for_rules(
                    state.setup.rule_experiments.faction_rules_off,
                    state.player(owner).faction,
                    a.xp,
                ),
                promotions: a.promotions.clone(),
                promotion_choices: crate::rules::promotion::next_choices_for_rules(
                    state.setup.rule_experiments.faction_rules_off,
                    state.player(owner).faction,
                    a.kind,
                    a.xp,
                    &a.promotions,
                ),
                name: a.name.clone(),
                record: a.record.clone(),
                upgrade_cost: crate::rules::air::upgrade_price(state, owner, a.id, None)
                    .ok()
                    .map(|(_, cost)| cost),
                upgrade_options: crate::data::upgrade_choices(a.kind)
                    .into_iter()
                    .filter_map(|via| {
                        crate::rules::air::upgrade_price(state, owner, a.id, Some(via))
                            .ok()
                            .map(|(to, cost)| AircraftUpgradeOption { via, to, cost })
                    })
                    .collect(),

                resting_heal: crate::rules::air::resting_heal(state, a),
            })
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CityView {
    pub id: CityId,
    pub owner: PlayerId,
    /// The empire this city belongs to while `owner`'s army occupies it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub occupied_from: Option<PlayerId>,
    /// The only city its empire owns by law: destroying it ends that empire.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub last_city: bool,
    /// The friend this city goes back to if the viewer takes it (`rules::occupation::freed_for`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub freed_for: Option<PlayerId>,
    pub name: String,
    pub pos: Hex,
    pub population: i32,
    pub hp: i32,
    pub max_hp: i32,
    pub strength: i32,
    pub is_capital: bool,
    /// Original founding capital, even after its capital status changes hands.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub original_capital: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original_capital_of: Option<PlayerId>,
    /// The empire that founded this city (public: founding is in the chronicle). A Celtic
    /// capture of a city its own founder retakes is not a sack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub founder: Option<PlayerId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capture_bounty: Option<i32>,
    /// This viewer has not yet been paid for capturing this Athenian city.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub greece_captive_tech: bool,
    /// An own Athenian city's remaining free-technology liability to at least one rival.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub greece_captive_at_risk: bool,
    pub walls: bool,
    /// The viewer's team breached this city's Walls during the ongoing war (last observed;
    /// third-party breaches and unseen fog changes are never exposed).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub walls_breached: bool,
    /// Last observed completed Walls level (0 when unwalled).
    #[serde(default)]
    pub walls_level: u8,
    /// Last observed stackable `UpgradeWalls` count (each +10% Walls HP).
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub walls_upgrades: u8,
    /// Last observed Walls bar and its full size at this level (`combat::walls_hp_upgraded`,
    /// `combat::walls_max_hp_upgraded`): hits land on it before the city's HP.
    #[serde(default)]
    pub walls_hp: i32,
    #[serde(default)]
    pub walls_max_hp: i32,
    #[serde(default)]
    pub citadel: bool,
    #[serde(default)]
    pub star_fort: bool,
    /// Whether the last visible observation showed a Workshop or its upgrade.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_workshop: bool,
    /// A Forge or upgrade at the last observation, including a Ruhr Foundry.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_forge: bool,
    /// Pending losses and total credit on destruction for an active razing mission.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raze_progress: Option<(u32, u32)>,
    /// Whether the last visible observation showed an Air Defence: it intercepts air strikes on
    /// this city (`rules::air`), and an air-strike forecast says so.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_air_defence: bool,
    /// Occupation lock: the civ a military unit of the viewer would be locked against
    /// by ending a move in this city (`rules::occupation::entering_lock`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub occupation_lock: Option<PlayerId>,
    /// Completed Great Works are public for every explored city, even under fog.
    #[serde(default)]
    pub great_works: Vec<BuildingKind>,
    /// A chosen wonder tile under construction. Public at the city, including through fog.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub construction: Option<ConstructionView>,
    /// The city is building Walls. Public at the city, including through fog, like a wonder site.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub walls_building: bool,
    /// The Walls of Constantinople stand here (public, like Great Works): the Walls bar is
    /// `combat::CONSTANTINOPLE_WALLS_HP` at its level and recovers on its own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub constantinople_walls: bool,
    /// The Walls of Constantinople under construction here (public through fog, like a wonder
    /// site): 1 footings, 2 half built, 3 nearly done; 0 when they are not being built.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub constantinople_walls_stage: u8,
    /// Voluntary raze toggle is active on this city (last observed; cleared on ownership transfer).
    /// Visible to everyone who can see the city so rivals see the countdown (`population` turns left).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub razing: bool,
    /// Currently in sight (otherwise only identity and ownership are current).
    pub visible: bool,
    /// True when `population` is current (the city is in sight, or the viewer's team knows
    /// Printing Press and has met the city's owner). Screens check this instead of guessing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub population_known: bool,
    pub detail: Option<Shared<CityDetail>>,
}

impl CityView {
    /// Slim copy for combat-only simulations (`PlayerView::clone_for_combat_sim`): keeps all
    /// combat/fortification/ownership fields while dropping heap-owned `name`, `great_works`,
    /// `construction`, and `detail` so mutating city HP/walls avoids heap allocations.
    pub(crate) fn slim_for_combat(&self) -> Self {
        Self {
            id: self.id,
            owner: self.owner,
            occupied_from: self.occupied_from,
            last_city: self.last_city,
            freed_for: self.freed_for,
            name: String::new(),
            pos: self.pos,
            population: self.population,
            hp: self.hp,
            max_hp: self.max_hp,
            strength: self.strength,
            is_capital: self.is_capital,
            original_capital: self.original_capital,
            original_capital_of: self.original_capital_of,
            founder: self.founder,
            capture_bounty: self.capture_bounty,
            greece_captive_tech: self.greece_captive_tech,
            greece_captive_at_risk: self.greece_captive_at_risk,
            walls: self.walls,
            walls_breached: self.walls_breached,
            walls_level: self.walls_level,
            walls_upgrades: self.walls_upgrades,
            walls_hp: self.walls_hp,
            walls_max_hp: self.walls_max_hp,
            citadel: self.citadel,
            star_fort: self.star_fort,
            has_workshop: self.has_workshop,
            has_forge: self.has_forge,
            raze_progress: self.raze_progress,
            has_air_defence: self.has_air_defence,
            occupation_lock: self.occupation_lock,
            great_works: Vec::new(),
            construction: None,
            walls_building: self.walls_building,
            constantinople_walls: self.constantinople_walls,
            constantinople_walls_stage: self.constantinople_walls_stage,
            razing: self.razing,
            visible: self.visible,
            population_known: self.population_known,
            detail: None,
        }
    }

    pub fn wall_defense(&self) -> combat::WallDefense {
        combat::WallDefense {
            tier: self
                .walls_level
                .max(u8::from(self.walls) + self.fort_tier()),
            complete: self.walls,
            hp: self.walls_hp,
            max: self.walls_max_hp,
        }
    }

    /// Legacy helper: upgrades above plain Walls (the public level is `walls_level`).
    pub fn fort_tier(&self) -> u8 {
        self.walls_level
            .saturating_sub(1)
            .max(u8::from(self.citadel) + u8::from(self.star_fort))
    }

    fn observed(
        city: &CityMemory,
        pos: Hex,
        visible: bool,
        detail: Option<CityDetail>,
        faction: Faction,
        rules: crate::experiments::RuleExperiments,
        era: u8,
    ) -> Self {
        Self {
            id: city.id,
            owner: city.owner,
            occupied_from: None,
            last_city: false,
            freed_for: None,
            name: city.name.clone(),
            pos,
            population: city.population,
            hp: city.hp,
            max_hp: CITY_HP,
            strength: combat::city_defense_vs(
                rules,
                faction,
                city.population,
                combat::WallDefense {
                    tier: city
                        .walls_level
                        .max(u8::from(city.walls) + city.fort_tier()),
                    complete: city.walls,
                    hp: combat::walls_hp(city.walls_level, city.walls_damage),
                    max: combat::walls_max_hp(city.walls_level),
                },
                0,
                city.hp,
                era,
            )
            .total,
            is_capital: city.is_capital,
            original_capital: false,
            original_capital_of: None,
            founder: None,
            capture_bounty: None,
            greece_captive_tech: false,
            greece_captive_at_risk: false,
            walls: city.walls,
            walls_breached: false,
            walls_level: city.walls_level,
            walls_upgrades: city.walls_upgrades,
            walls_hp: combat::walls_hp_upgraded(
                city.walls_level,
                city.walls_upgrades,
                city.walls_damage,
                city.constantinople_walls,
            ),
            walls_max_hp: combat::walls_max_hp_upgraded(
                city.walls_level,
                city.walls_upgrades,
                city.constantinople_walls,
            ),
            citadel: city.citadel,
            star_fort: city.star_fort,
            has_workshop: city.has_workshop,
            has_forge: city.has_forge,
            raze_progress: None,
            has_air_defence: city.has_air_defence,
            occupation_lock: None,
            great_works: Vec::new(),
            construction: None,
            walls_building: false,
            constantinople_walls: city.constantinople_walls,
            constantinople_walls_stage: 0,
            razing: city.razing,
            visible,
            population_known: visible,
            detail: detail.map(Shared::from),
        }
    }
}

/// The Walls of Constantinople's public construction stage in `c` (`CityView`): 0 when they are
/// not being built, else 1 footings, 2 half built (40% of the cost), 3 nearly done (75%).
fn constantinople_walls_stage(state: &GameState, c: &crate::state::City) -> u8 {
    let item = ProductionItem::Building {
        building: BuildingKind::WallsOfConstantinople,
    };
    if c.producing != Some(item) {
        return 0;
    }
    let cost = economy::city_production_cost(state, c, item).max(1);
    let progress = c.production_stored.max(0) as i64 * 1000 / cost as i64;
    match progress {
        p if p >= 750 => 3,
        p if p >= 400 => 2,
        _ => 1,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConstructionView {
    pub building: BuildingKind,
    pub tile: Hex,
    /// 0 plot, 1 footing, 2 half built, 3 roofline.
    pub stage: u8,
    /// Thousandths of the current item's production cost, for the step between turns.
    pub progress: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerPublic {
    pub id: PlayerId,
    pub name: String,
    pub faction: Faction,
    pub team: TeamId,
    pub is_human: bool,
    /// The AI level selected at game creation. Easy is omitted for old-view compatibility.
    #[serde(default, skip_serializing_if = "AiDifficulty::is_easy")]
    pub difficulty: AiDifficulty,
    /// Normal + Search uses rollouts; only meaningful for a Normal AI.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub search: bool,
    pub alive: bool,
    pub vp: u32,
    /// Every VP this empire scores, by typed source (`VpSource`).
    pub vp_sources: Vec<(VpSource, u32)>,
    /// Public: the rival original capitals this empire holds now, each worth 1 VP while held
    /// (`scoring::capitals_held`). A capital retaken or razed leaves the list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub capitals_taken: Vec<(CityId, String)>,
    /// Whether this empire's original capital still stands in its own team's hands.
    /// Public like the treasuries: it is the capitals victory's whole race
    /// (`scoring::capital_stands`). Absent in older views, read as standing.
    #[serde(default = "capital_stands_default")]
    pub capital_stands: bool,
    pub cities: u32,
    /// How many of `cities` it only occupies: no price counts them (`limited_wars::owned_cities`).
    /// `GameHistory` shows the cities each empire you know owns, so this tells nothing new.
    #[serde(default, skip_serializing_if = "crate::state::is_zero_u32")]
    pub occupied_cities: u32,
    pub faction_goal_done: bool,
    /// This empire is building its royal tomb (public): none of its cities builds or grows.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tomb_work: bool,
    /// Turn ends of work this empire has put toward its royal tomb (public).
    #[serde(default, skip_serializing_if = "crate::state::is_zero_u32")]
    pub tomb_turns: u32,
    /// The empire's current era, **1-based** (1 Ancient .. 9 Future; `ResearchView::era` is the
    /// same era 0-based). Public. It rises the turn the previous era's last technology lands.
    #[serde(default)]
    pub era: u8,
    /// The empire's current Gold, public to every player (rules 31: every treasury is visible; 0
    /// once dead).
    #[serde(default)]
    pub gold: i32,
    /// Public economy value: Gold plus Production across the empire's cities (0 once dead).
    #[serde(default)]
    pub economy: i32,
    /// Public army strength: combat value of its units and aircraft (0 once dead).
    #[serde(default)]
    pub army: i32,
    /// Public technological progress: furthest era entered (times 1000) plus technologies known
    /// (0 once dead).
    #[serde(default)]
    pub advancement: i32,
    /// Public Science per turn, the same total as the owner's `EconomyView::science_per_turn`
    /// (0 once dead). Shown in every player's rivals table.
    #[serde(default)]
    pub science: i32,
    #[serde(default)]
    pub power: i32,
    #[serde(default)]
    pub lead_percent: i32,
    /// The turn this Celtic empire last raised the warbands (public: `Event::WildCalled`); the
    /// next call waits `goals::WILD_COOLDOWN_TURNS` after it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wild_called_turn: Option<u32>,
    /// This seat has not met the empire, so its people is a placeholder. Set in a view a brain plans from, where the
    /// numbers are guesses (`unmet::hide_unmet`), and in one sent to an online guest (`guest::hide_unmet_for_guest`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unmet: bool,
    /// Only for a met empire in the view of an online guest who has not met every empire, and so cannot work it out
    /// (`guest::hide_unmet_for_guest`): the people whose colour it wears (`data::colors_worn`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wears: Option<Faction>,
}

fn capital_stands_default() -> bool {
    true
}

impl PlayerPublic {
    /// The rule this empire's goal follows.
    pub fn rule(&self) -> crate::goals::GoalRule {
        crate::goals::default_rule(self.faction)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EconomyView {
    pub gold: i32,
    #[serde(default)]
    pub military_purchases: u32,
    pub gold_per_turn: Breakdown,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gold_forecast: Option<economy::GoldForecast>,
    pub science_per_turn: Breakdown,
    pub upkeep: i32,
    #[serde(default)]
    pub upkeep_breakdown: Breakdown,
    /// Current queues and positions, including upkeep of completing units. Orders and
    /// simultaneous movement/combat can change the outcome.
    pub bankruptcy: Option<BankruptcyForecast>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TechOption {
    pub tech: TechId,
    pub cost: Breakdown,
    pub turns: Option<i32>,
    /// The era (0-based) the technology belongs to.
    pub era: u8,
    /// Direct prerequisite technologies from the single-source-of-truth table (`eras::TECHS`).
    #[serde(default)]
    pub prerequisites: Vec<TechId>,
    /// Direct prerequisites not yet known by this empire.
    #[serde(default)]
    pub missing_prerequisites: Vec<TechId>,
    /// Zero-based era `E - 2` that (with all earlier eras) must be complete before researching
    /// this technology; `None` for Ancient and Classical.
    #[serde(default)]
    pub foundation_era: Option<u8>,
    /// Unknown technologies at or below `foundation_era` (faction-skipped techs count as known).
    #[serde(default)]
    pub missing_foundations: Vec<TechId>,
    /// Engine-authoritative immediate legality, independent of the displayed era.
    pub researchable: bool,
    pub income_change: Vec<economy::YieldSource>,
    #[serde(default)]
    pub effects: crate::research::TechEffects,
    /// Other living empires that know it: a public count, whatever the roads.
    #[serde(default)]
    pub known_by: i32,
    /// The empires whose knowledge makes it cheaper: they know it, and an open trade road joins
    /// them to this one (`economy::tech_teachers`). All of them are met. Empty for a technology this
    /// player knows or skips, whose `cost` then takes no discount either.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cheaper_from: Vec<PlayerId>,
}

/// One queued technology's arrival forecast (`ResearchView::schedule`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduleSlot {
    pub tech: TechId,
    /// Its Science cost now (diffusion included).
    pub cost: i32,
    /// Turns from now until it completes, after the queued ones before it and the stored
    /// Science; None with no Science income.
    pub turns: Option<i32>,
    pub arrival_turn: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResearchView {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ocean_tech: Option<TechId>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ocean_open: bool,
    #[serde(default)]
    pub science_conversion: ScienceConversion,
    /// The empire's current era (the first era with an unknown technology; finishing all of its
    /// technologies enters the next era).
    #[serde(default)]
    pub era: u8,
    pub era_name: String,
    /// Technologies in the current era, and how many of them are known.
    #[serde(default)]
    pub era_total: u32,
    #[serde(default)]
    pub era_known: u32,
    /// The first empire into each era, public (`GameState::era_firsts`), as (era, empire).
    #[serde(default)]
    pub era_firsts: Vec<(u8, PlayerId)>,
    /// Arrival forecast of the queued order: when each queued technology completes at the
    /// current Science income, in queue order.
    #[serde(default)]
    pub schedule: Vec<ScheduleSlot>,
    pub current: Option<TechId>,
    /// Includes the current technology, also for saves predating queues.
    #[serde(default)]
    pub queue: Vec<TechId>,
    pub progress: i32,
    pub cost: Option<i32>,
    pub turns_left: Option<i32>,
    pub known: Vec<TechId>,
    /// Technologies this faction skips: known from the start because they give it nothing
    /// (`data::skipped_techs`). Research screens leave them out, and the era counts above
    /// exclude them.
    #[serde(default)]
    pub skipped: Vec<TechId>,
    /// Researching Recursive AI again, once every technology is known (`recursive_ai`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub again: Option<crate::recursive_ai::AgainView>,
    /// The tech tree's goal (`Player::research_goal`), if any.
    #[serde(default)]
    pub goal: Option<TechId>,
    pub available: Vec<TechOption>,
    /// Every existing technology, including locked nodes, at current diffusion prices.
    pub catalog: Vec<TechOption>,
    pub unlocks: Vec<crate::research::TechUnlock>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamStanding {
    pub team: TeamId,
    pub members: Vec<PlayerId>,
    pub vp: u32,
    pub target: u32,
    /// Set while the team holds its VP target: it wins when `turns_held` reaches `turns_needed`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub victory_hold: Option<VictoryHold>,
    /// The team has fought a rival (`scoring::has_fought`). Until it has, it cannot win. Public for
    /// every team, met or not; it says nothing of where, when or whom it fought.
    #[serde(default)]
    pub fought: bool,
}

/// A team's progress towards winning by holding its VP target (public to every player).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VictoryHold {
    /// Consecutive turn ends at or above the target, counting the turn it was reached (1 then).
    pub turns_held: u32,
    pub turns_needed: u32,
}

/// A standing Yam Relay Station: Mongols empire `of`'s, in `city`, held by `holder` (its owner).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CourierHallView {
    pub of: PlayerId,
    pub holder: PlayerId,
    pub city: CityId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tile: Option<Hex>,
}

/// The Imperial Diwan's original India empire, current city and holder; public like the Yam Relay Station.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImperialDiwanView {
    pub of: PlayerId,
    pub holder: PlayerId,
    pub city: CityId,
}

/// A city that carries a great deed for whoever holds it (Rome's Colonia Victrix,
/// Egypt's royal tomb): the empire whose deed it is, the holder, and the city with its place and
/// name. Public to every empire, in fog and on unexplored land too, like the Heir.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoalCityView {
    pub of: PlayerId,
    pub holder: PlayerId,
    pub city: CityId,
    pub at: Hex,
    pub name: String,
}

/// Passive Printing Press map expansion reach for the viewer's team.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapExpansionView {
    /// Current reveal reach in hexes beyond the team's owned borders (starts at 5, +1 every 5 turns).
    pub radius: u32,
    /// Turns until the reveal reach grows by 1 hex (1..=5).
    pub turns_to_next_ring: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerView {
    #[serde(
        default,
        skip_serializing_if = "crate::experiments::RuleExperiments::is_default"
    )]
    pub rule_experiments: crate::experiments::RuleExperiments,
    /// The game started with the AI-only teams allied in pairs (`GameSetup::ai_alliances`).
    /// Public setup fact; omitted when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ai_alliances: bool,
    pub diplomacy: SharedDiplomacy,
    pub turn: u32,
    pub turn_limit: Option<u32>,
    pub me: PlayerId,
    pub team: TeamId,
    /// True for an omniscient spectator view (`observer_view` / `observer_view_for`), where
    /// `me` and `team` stay anchored on a perspective seat rather than an active seated player.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub observer: bool,
    pub width: i32,
    pub height: i32,
    /// Row-major, same indexing as the map.
    pub tiles: SharedTileViews,
    /// Own and teammates' units, and everyone on a visible tile.
    pub units: Shared<Vec<UnitView>>,
    /// Own and teammates' cities, plus enemy cities on explored tiles.
    pub cities: Shared<Vec<CityView>>,
    /// Only this player's failed founding locations; no enemy city or rejection reason.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub failed_city_sites: BTreeSet<Hex>,
    /// The viewer's own hand-run cities and provinces.
    #[serde(
        default,
        skip_serializing_if = "crate::provinces::ProvincesView::is_empty"
    )]
    pub provinces: crate::provinces::ProvincesView,
    /// Explored, otherwise-foundable tiles inside the real founding gap of any city. Only the blocked tile is exposed;
    /// a city on unexplored land contributes no identity, owner or center position to the view.
    #[serde(default, skip_serializing_if = "shared_set_is_empty")]
    pub city_gap_blocked: Shared<BTreeSet<Hex>>,
    /// Recent sightings, not live units or valid combat targets. Each has an observation turn.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub observed_threats: Vec<crate::state::ThreatObservation>,
    /// Barbarian camps this team sees or remembers, in hex order. Empty with barbarians off.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub barbarian_camps: Vec<BarbarianCampView>,
    pub players: Shared<Vec<PlayerPublic>>,
    pub economy: Shared<EconomyView>,
    /// The viewer's stockpiles: every raw resource, revealed or not, then every good.
    #[serde(default)]
    pub stockpiles: Shared<Vec<crate::stockpile::StockpileView>>,
    /// What their forecasts come from, for the client to change by this turn's orders.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stock_plan: Option<Box<crate::stockpile::StockPlan>>,
    /// The world market: the price of every material, and what the viewer can do there.
    #[serde(default)]
    pub market: Shared<Vec<crate::market::MarketView>>,
    /// Industry (Beta) supply & road-corridor state (`industry`, #3333). Present only when
    /// `rule_experiments.industry` is enabled; omitted in standard games.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub industry: Option<crate::industry::IndustryView>,
    pub research: Shared<ResearchView>,
    /// Own ground army's exact contributions; omitted from the AI's lightweight view.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub army_breakdown: Vec<crate::army::Contribution>,
    /// The World Age (`GameState::world_age`), 1-based. Public.
    #[serde(default)]
    pub world_age: u8,
    #[serde(default)]
    pub development: Option<crate::projects::DevelopmentForecast>,
    /// Your own great deed's progress (every faction). A Permanent goal has none once it is done;
    /// a Live or Held goal always has one. Rivals' progress is private.
    #[serde(default)]
    pub faction_goal: Option<crate::goals::FactionGoalView>,
    /// Mission trees: all 16 of your own, and what every other empire has begun or done
    /// (`missions::views`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missions: Vec<crate::missions::MissionView>,
    /// Newest open chapter still needing a first start, once a city can take it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mission_choice: Option<u8>,
    /// The viewer's one-time actions and pending free technologies (`rules::actions`).
    #[serde(default)]
    pub actions: crate::rules::actions::ActionsView,
    /// What beginning the great deed's mission this turn would open. Full views only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deed_preview: Option<Box<crate::missions::DeedPreview>>,
    /// Every standing Yam Relay Station (public): who holds it and in which city.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub courier_halls: Vec<CourierHallView>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub imperial_diwans: Vec<ImperialDiwanView>,
    /// Each Colonia Victrix on the map and who holds it. Public: rivals see what the city is worth.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub colonias: Vec<GoalCityView>,
    /// Each royal tomb on the map and who holds it. Public: rivals see what the city is worth.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub royal_tombs: Vec<GoalCityView>,
    /// Where each royal tomb under construction will stand (`goals::tomb_site`), for every
    /// empire whose work is on. Public, like the work and its count: rivals see the city to watch.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tomb_sites: Vec<GoalCityView>,
    /// Own deliveries and passing traffic in sight, for the 3D map (`caravans`). Only in the `Full` view.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub caravans: Vec<crate::caravans::Caravan>,
    /// Who brings the technology under research along the roads in sight, for the 3D map. Only in the `Full` view.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scholars: Vec<crate::caravans::Scholar>,
    /// Your team's aircraft, each in one city's hangar (`rules::air`); nobody else's are visible.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aircraft: Vec<AircraftView>,
    /// Rival aircraft based in cities currently in sight. Fogged hangars remain private.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub air_sightings: Vec<AirSighting>,
    /// Rival aircraft this team saw in hangars or battle reports, with last observation turn.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub air_contacts: Vec<crate::state::AirContact>,
    /// Buy a city (`buy_city::buy_views`): each city price this viewer may see, with its breakdown
    /// and refusal. A Byzantium sees every known rival city with its own `buy_city::blocker`;
    /// anyone else sees the cities a met Byzantium could buy now and its own cities that touch a
    /// Byzantium's land. Empty with the rule off and in the map-only view.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub city_buys: Vec<crate::buy_city::CityBuyView>,
    /// How many rival cities this viewer (`me`) has bought via Buy a city; drives the progressive surcharge.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub cities_bought: u32,
    /// Peoples test: where the viewer hires its soldiers, and whom (`hire::view`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hire: Option<Box<crate::hire::HireView>>,
    /// The fall of Constantinople, public: each living Byzantium's capital (`buy_city::capital_views`). Empty with the rule off.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub byzantine_capitals: Vec<crate::buy_city::CapitalFallView>,
    #[serde(default)]
    pub great_works: Vec<crate::projects::GreatWorkView>,
    pub standings: Shared<Vec<TeamStanding>>,
    pub winner: Option<TeamId>,
    pub finished: bool,
    /// True once a single-player game has been resumed after victory ("One more turn").
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub continued_after_victory: bool,
    /// True once the players ended the game themselves ("End game", `GameState::ended_early`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ended_early: bool,
    /// The game's per-turn record (`Full` view only). Complete once the game is finished; during
    /// play it is `GameHistory::during_play`, for the charts on the Rivals table: nothing but VP for
    /// an empire this viewer has not met, and no places or map changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history: Option<crate::history::GameHistory>,
    /// Full map terrain for the post-game map replay, in row-major tile order. Present only once
    /// the game is finished and the view is `Full` (zero fog-of-war leakage during live play).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub replay_terrain: Vec<Terrain>,
    /// Printing Press passive map expansion progress for the viewer's team, once started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map_expansion: Option<MapExpansionView>,
}

/// A barbarian camp as the viewer knows it: seen now, or remembered where last seen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BarbarianCampView {
    pub pos: Hex,
    /// Currently in sight (otherwise last known).
    pub visible: bool,
}

impl PlayerView {
    /// A player's public army strength (0 for an unknown or dead empire).
    pub fn army_of(&self, p: PlayerId) -> i32 {
        self.players
            .iter()
            .find(|q| q.id == p)
            .map_or(0, |q| q.army)
    }

    /// A player's public technological progress (0 for an unknown or dead empire).
    pub fn advancement_of(&self, p: PlayerId) -> i32 {
        self.players
            .iter()
            .find(|q| q.id == p)
            .map_or(0, |q| q.advancement)
    }

    /// A player's public economy value (0 for an unknown or dead empire).
    pub fn economy_of(&self, p: PlayerId) -> i32 {
        self.players
            .iter()
            .find(|q| q.id == p)
            .map_or(0, |q| q.economy)
    }

    #[inline(always)]
    pub fn team_of(&self, player: PlayerId) -> TeamId {
        if player.is_barbarian() {
            return TeamId::BARBARIAN;
        }
        self.player_public(player).expect("known player").team
    }

    /// The public record of `player` (ids are unique). Players are listed by id, so the record
    /// is usually at index `player`; hand-built views may differ, so fall back to a search.
    #[inline(always)]
    fn player_public(&self, player: PlayerId) -> Option<&PlayerPublic> {
        match self.players.get(player.0 as usize) {
            Some(p) if p.id == player => Some(p),
            _ => self.player_public_slow(player),
        }
    }

    #[cold]
    #[inline(never)]
    fn player_public_slow(&self, player: PlayerId) -> Option<&PlayerPublic> {
        self.players.iter().find(|p| p.id == player)
    }

    #[inline(always)]
    pub fn same_team(&self, a: PlayerId, b: PlayerId) -> bool {
        self.team_of(a) == self.team_of(b)
    }

    #[inline(always)]
    pub fn at_war(&self, a: PlayerId, b: PlayerId) -> bool {
        if a == b {
            return false;
        }
        if a.is_barbarian() || b.is_barbarian() {
            return true;
        }
        self.teams_at_war(self.team_of(a), self.team_of(b))
    }

    /// Gold per turn each empire pays for a treaty between our team and `partner`, before any
    /// waiver. Mirrors `diplomacy::upkeep_between`.
    pub fn treaty_upkeep(&self, kind: crate::diplomacy::TreatyKind, partner: TeamId) -> i32 {
        kind.upkeep_for(
            (self.players.iter())
                .filter(|p| p.alive && (p.team == self.team || p.team == partner))
                .map(|p| p.cities - p.occupied_cities),
        )
    }

    /// Whether an Alliance between our team and `partner` would cost no upkeep this turn, because either is at
    /// War with a team close to winning. Mirrors `diplomacy::upkeep_waived_by`. An enemy we have not met is no
    /// War in this view, so the engine says only that there is one (`DiplomacyView::upkeep_waivers`).
    pub fn alliance_upkeep_waived(&self, partner: TeamId) -> bool {
        let known = self.standings.iter().any(|s| {
            s.team != self.team
                && s.team != partner
                && (self.teams_at_war(self.team, s.team) || self.teams_at_war(partner, s.team))
                && (self.players.iter()).any(|p| p.alive && s.members.contains(&p.id))
                && (s.victory_hold.is_some()
                    || s.vp.saturating_add(crate::scoring::NEAR_VICTORY_VP) >= s.target)
        });
        known || self.diplomacy.upkeep_waivers.contains(&(partner, None))
    }

    #[inline(always)]
    pub fn teams_at_war(&self, a: TeamId, b: TeamId) -> bool {
        if a == TeamId::BARBARIAN || b == TeamId::BARBARIAN {
            return a != b;
        }
        a != b && (self.diplomacy.legacy || self.diplomacy.is_war(a, b))
    }

    /// Mirrors `GameState::passage_allowed`.
    #[inline]
    pub fn passage_allowed(
        &self,
        player: PlayerId,
        _kind: UnitKind,
        owner: Option<PlayerId>,
    ) -> bool {
        owner.is_none_or(|o| {
            let (a, b) = (self.team_of(player), self.team_of(o));
            a == b
                || self.teams_at_war(a, b)
                || (!player.is_barbarian()
                    && (self.teams_allied(a, b) || self.diplomacy.has_open_borders(a, b)))
        })
    }

    /// `passage_allowed` for one mover and kind, precomputed for every known owner (see
    /// `EntryTable`).
    pub fn entry_table(&self, player: PlayerId, kind: UnitKind) -> EntryTable {
        let mut open = [None; 256];
        for p in &self.players {
            open[p.id.0 as usize] = Some(self.passage_allowed(player, kind, Some(p.id)));
        }
        open[PlayerId::BARBARIAN.0 as usize] =
            Some(self.passage_allowed(player, kind, Some(PlayerId::BARBARIAN)));
        EntryTable { player, kind, open }
    }

    #[inline]
    pub fn allied(&self, a: PlayerId, b: PlayerId) -> bool {
        // Teams are only looked up when there is a relation to compare, as before.
        !self.diplomacy.relations.is_empty() && self.teams_allied(self.team_of(a), self.team_of(b))
    }

    #[inline]
    fn teams_allied(&self, a: TeamId, b: TeamId) -> bool {
        self.diplomacy.is_allied(a, b)
    }

    #[inline]
    fn relation(&self, a: TeamId, b: TeamId) -> Option<&crate::diplomacy::Relation> {
        crate::diplomacy::relation_between(&self.diplomacy.relations, a, b)
    }

    /// Lightweight clone for combat-only simulations (`forecast_siege_rounds`, assault rollouts):
    /// keeps O(1) `Shared` handles for map/diplomacy/players/research/economy/cities,
    /// builds slim combat `UnitView`s (dropping `path`, `name`, `record`, upgrade/pillage UI
    /// previews so callers can mutate `units` in place without cloning non-combat fields),
    /// clones only `aircraft` and `courier_halls`, and drops all unshared UI/planning collections
    /// (`city_gap_blocked`, `failed_city_sites`, `stockpiles`, `market`, `observed_threats`,
    /// `barbarian_camps` — ranged shots at empty camps are not simulated here, etc.).
    pub fn clone_for_combat_sim(&self) -> Self {
        self.clone_for_combat_sim_filtered(|_| true)
    }

    /// Like [`Self::clone_for_combat_sim`], retaining only units matching `keep` so siege
    /// forecasts avoid cloning friendly units outside the assault force.
    pub fn clone_for_combat_sim_filtered(&self, keep: impl Fn(&UnitView) -> bool) -> Self {
        let units: Vec<UnitView> = self
            .units
            .iter()
            .filter(|u| keep(u))
            .map(UnitView::slim_for_combat)
            .collect();
        let cities: Vec<CityView> = self.cities.iter().map(CityView::slim_for_combat).collect();
        Self {
            rule_experiments: self.rule_experiments,
            ai_alliances: self.ai_alliances,
            diplomacy: self.diplomacy.clone(),
            turn: self.turn,
            turn_limit: self.turn_limit,
            me: self.me,
            team: self.team,
            observer: self.observer,
            width: self.width,
            height: self.height,
            tiles: self.tiles.clone(),
            units: Shared::from(units),
            cities: Shared::from(cities),
            failed_city_sites: BTreeSet::new(),
            provinces: Default::default(),
            city_gap_blocked: Shared::default(),
            observed_threats: Vec::new(),
            barbarian_camps: Vec::new(),
            players: self.players.clone(),
            economy: self.economy.clone(),
            stockpiles: Shared::default(),
            stock_plan: None,
            market: Shared::default(),
            industry: None,
            research: self.research.clone(),
            army_breakdown: Vec::new(),
            world_age: self.world_age,
            development: None,
            faction_goal: None,
            missions: Vec::new(),
            mission_choice: None,
            actions: Default::default(),
            deed_preview: None,
            courier_halls: self.courier_halls.clone(),
            imperial_diwans: Vec::new(),
            colonias: Vec::new(),
            royal_tombs: Vec::new(),
            tomb_sites: Vec::new(),
            caravans: Vec::new(),
            scholars: Vec::new(),
            aircraft: self.aircraft.clone(),
            air_sightings: Vec::new(),
            air_contacts: Vec::new(),
            city_buys: Vec::new(),
            cities_bought: self.cities_bought,
            hire: None,
            byzantine_capitals: Vec::new(),
            great_works: Vec::new(),
            standings: self.standings.clone(),
            winner: self.winner,
            finished: self.finished,
            continued_after_victory: self.continued_after_victory,
            ended_early: self.ended_early,
            history: None,
            replay_terrain: Vec::new(),
            map_expansion: self.map_expansion,
        }
    }

    pub fn shares_vision(&self, a: PlayerId, b: PlayerId) -> bool {
        let (a, b) = (self.team_of(a), self.team_of(b));
        a == b
            || self
                .relation(a, b)
                .is_some_and(crate::diplomacy::shares_sight)
    }

    /// Whether `owner` can embark onto Coast in this viewer-scoped view. Techs of other empires
    /// are hidden, so only `self.me` checks `self.techs` (zero fog/info leakage).
    #[inline]
    pub fn can_embark_coast(&self, owner: PlayerId) -> bool {
        owner == self.me && self.research.known.contains(&crate::data::EMBARK_TECH)
    }

    pub fn packed_tiles_for(&self, owner: PlayerId) -> (&[u16], bool) {
        let (ordinary, roads) = self.tiles.packed_tiles();
        let alpine = self.can_cross_mountains(owner);
        let ocean = self.can_cross_ocean(owner);
        let key = usize::from(alpine) + 2 * usize::from(ocean);
        if key == 0 {
            return (ordinary, roads);
        }
        let packed = self.tiles.4[key - 1].get_or_init(|| {
            let mut costs = ordinary.to_vec();
            for (p, t) in costs.iter_mut().zip(self.tiles.iter()) {
                if ocean && t.terrain == Some(Terrain::Ocean) {
                    *p |= PACKED_COAST;
                }
                if alpine && t.terrain == Some(Terrain::Mountains) {
                    *p |= (crate::data::mountain_cost(t.road != 0) as u16) << PACKED_COST_SHIFT;
                }
            }
            costs
        });
        (packed, roads)
    }

    /// Movement costs for a route ending at `to`. A hostile peak may be the
    /// final combat step, never a shortcut on a route to somewhere else.
    pub fn packed_route_tiles(
        &self,
        owner: PlayerId,
        kind: UnitKind,
        to: Hex,
    ) -> (std::borrow::Cow<'_, [u16]>, bool) {
        let (packed, roads) = self.packed_tiles_for(owner);
        let mut route = std::borrow::Cow::Borrowed(packed);
        if self.can_attack_peak(owner, kind, to) {
            let i = self.index(to).expect("visible peak");
            route.to_mut()[i] |=
                (crate::data::mountain_cost(self.tiles[i].road != 0) as u16) << PACKED_COST_SHIFT;
        }
        (route, roads)
    }

    pub fn can_attack_peak(&self, owner: PlayerId, kind: UnitKind, to: Hex) -> bool {
        self.tile(to)
            .is_some_and(|t| t.terrain == Some(Terrain::Mountains) && t.visible)
            && !self.can_cross_mountains(owner)
            && crate::rules::is_military(kind)
            && self.units.iter().any(|u| {
                u.pos == to && crate::rules::is_military(u.kind) && self.at_war(owner, u.owner)
            })
    }

    pub fn can_cross_mountains(&self, owner: PlayerId) -> bool {
        !owner.is_barbarian()
            && crate::data::alpine_passes(
                self.rule_experiments.faction_rules_off,
                self.faction_of(owner),
            )
    }

    /// Price only the final combat edge. Callers must verify a hostile military target.
    pub fn mountain_attack_cost(&self, u: &UnitView, from: Hex, to: Hex) -> Option<i32> {
        let t = self.tile(to)?;
        if t.terrain != Some(Terrain::Mountains) || self.can_cross_mountains(u.owner) {
            return None;
        }
        self.priced_step(u, from, to, crate::data::mountain_cost(t.road != 0))
    }

    /// Movement cost for `owner` entering explored tile `index` (Coast costs 1 when embarked).
    #[inline]
    pub fn tile_move_cost_at_for(&self, owner: PlayerId, index: usize) -> Option<i32> {
        let t = &self.tiles[index];
        if t.terrain == Some(Terrain::Mountains) && self.can_cross_mountains(owner) {
            return Some(crate::data::mountain_cost(t.road != 0));
        }
        if (t.terrain == Some(Terrain::Coast) && self.can_embark_coast(owner))
            || (t.terrain == Some(Terrain::Ocean) && self.can_cross_ocean(owner))
        {
            return Some(1);
        }
        t.move_cost()
    }

    /// Movement cost for `owner` entering explored tile `h` (Coast costs 1 when embarked).
    #[inline]
    pub fn tile_move_cost_for(&self, owner: PlayerId, h: Hex) -> Option<i32> {
        self.index(h)
            .and_then(|i| self.tile_move_cost_at_for(owner, i))
    }

    /// `path::exit_distances` over this view's map with every known city a wall (a unit stranded
    /// in closed land never routes out through a foreign city: it could not stop there).
    pub fn exit_distances(&self, map: &crate::state::Map, open: impl Fn(Hex) -> bool) -> Vec<i32> {
        self.exit_distances_for(map, self.me, open)
    }

    /// `exit_distances` for `owner`, allowing Coast exit tiles when `owner` can embark.
    pub fn exit_distances_for(
        &self,
        map: &crate::state::Map,
        owner: PlayerId,
        open: impl Fn(Hex) -> bool,
    ) -> Vec<i32> {
        let can_embark = self.can_embark_coast(owner);
        let mut city_bits = crate::bitset::BitSet::new(map.len());
        for c in self.cities.iter() {
            if let Some(ci) = map.index(c.pos) {
                city_bits.set(ci);
            }
        }
        self.known_exits(
            |i| {
                (can_embark && map.tiles[i].terrain == Terrain::Coast)
                    || (self.can_cross_ocean(owner) && map.tiles[i].terrain == Terrain::Ocean)
                    || map.move_cost_at(i).is_some()
                    || (map.tiles[i].terrain == Terrain::Mountains
                        && self.can_cross_mountains(owner))
            },
            |i| open(map.hex_at(i)),
            |i| city_bits.get(i),
        )
    }

    /// Indexed `exit_distances` over L1-packed tiles, avoiding `terrain_map` and `Hex` conversions.
    fn exit_distances_packed(
        &self,
        owner: PlayerId,
        packed: &[u16],
        open_idx: impl Fn(usize) -> bool,
    ) -> Vec<i32> {
        let can_embark = self.can_embark_coast(owner);
        let mut city_bits = crate::bitset::BitSet::new(packed.len());
        for c in self.cities.iter() {
            if let Some(ci) = self.index(c.pos) {
                city_bits.set(ci);
            }
        }
        self.known_exits(
            |i| {
                let p = packed[i];
                (can_embark && (p & PACKED_COAST) != 0) || (p >> PACKED_COST_SHIFT) != 0
            },
            open_idx,
            |i| city_bits.get(i),
        )
    }

    // A frontier can look like an exit until the next step reveals more
    // closed land. Prefer explored routes in every component that has one.
    fn known_exits(
        &self,
        passable: impl Fn(usize) -> bool,
        open: impl Fn(usize) -> bool,
        city: impl Fn(usize) -> bool,
    ) -> Vec<i32> {
        let distances = |known: bool| {
            crate::path::exit_distances_on_grid(
                self.width,
                self.height,
                |i| (!known || self.tiles[i].explored) && passable(i),
                &open,
                &city,
            )
        };
        let mut best = distances(true);
        if best.iter().enumerate().any(|(i, d)| {
            *d == i32::MAX && self.tiles[i].explored && !open(i) && passable(i) && !city(i)
        }) {
            for (d, frontier) in best.iter_mut().zip(distances(false)) {
                if *d == i32::MAX {
                    *d = frontier;
                }
            }
        }
        best
    }

    /// Only known owners constrain this route; unknown terrain is potentially passable.
    pub fn movement_path(
        &self,
        owner: PlayerId,
        kind: UnitKind,
        from: Hex,
        to: Hex,
    ) -> Option<Vec<Hex>> {
        self.movement_path_with(&self.entry_table(owner, kind), from, to)
    }

    /// `movement_path` for the mover of `entry` (`entry_table(owner, kind)`), for callers
    /// routing many units of one owner and kind on one view.
    pub fn movement_path_with(&self, entry: &EntryTable, from: Hex, to: Hex) -> Option<Vec<Hex>> {
        let from_idx = self.index(from)?;
        if from == to {
            return Some(Vec::new());
        }
        let to_idx = self.index(to)?;
        let (route, has_roads) = self.packed_route_tiles(entry.player, entry.kind, to);
        let packed = route.as_ref();
        let owners = self.tiles.packed_owners();
        let can_embark = self.can_embark_coast(entry.player);
        let p_to = packed[to_idx];
        if !(can_embark && (p_to & PACKED_COAST) != 0) && (p_to >> PACKED_COST_SHIFT) == 0 {
            return None;
        }
        let open_from = entry.can_enter_packed(self, owners[from_idx]);
        if open_from && !entry.can_enter_packed(self, owners[to_idx]) {
            return None;
        }
        #[inline(always)]
        fn packed_movement_edge_cost(
            packed: &[u16],
            can_embark: bool,
            ai: usize,
            bi: usize,
            dir: usize,
        ) -> Option<i32> {
            let pb = packed[bi];
            let road_b = (pb & PACKED_ROAD) != 0;
            if (pb & PACKED_COAST) != 0 {
                return can_embark.then_some(crate::path::STEP_SCALE + 1 - i32::from(road_b));
            }
            let base = i32::from(pb >> PACKED_COST_SHIFT);
            if base == 0 {
                return None;
            }
            let pa = packed[ai];
            if (pa & PACKED_COAST) != 0 {
                return Some(crate::path::STEP_SCALE - i32::from(road_b));
            }
            let river =
                i32::from((pa & (1u16 << dir)) != 0 && !((pa & PACKED_ROAD) != 0 && road_b));
            Some((base + river) * crate::path::STEP_SCALE - i32::from(road_b))
        }
        if open_from {
            struct OpenMovementCost<'a> {
                view: &'a PlayerView,
                entry: &'a EntryTable,
                packed: &'a [u16],
                owners: &'a [u16],
                can_embark: bool,
            }
            impl crate::path::IndexedCost for OpenMovementCost<'_> {
                #[inline(always)]
                fn edge_cost(&self, ai: usize, bi: usize, dir: usize) -> Option<i32> {
                    if !self.entry.can_enter_packed(self.view, self.owners[bi]) {
                        return None;
                    }
                    packed_movement_edge_cost(self.packed, self.can_embark, ai, bi, dir)
                }
            }
            let edge_cost = OpenMovementCost {
                view: self,
                entry,
                packed,
                owners,
                can_embark,
            };
            crate::path::find_path_on_grid_scaled_dir_within_cost(
                self.width,
                self.height,
                has_roads,
                from,
                to,
                i32::MAX,
                &edge_cost,
            )
        } else {
            let exits = self.exit_distances_packed(
                entry.player,
                self.packed_tiles_for(entry.player).0,
                |i| entry.can_enter_packed(self, owners[i]),
            );
            struct EgressMovementCost<'a> {
                view: &'a PlayerView,
                entry: &'a EntryTable,
                packed: &'a [u16],
                owners: &'a [u16],
                exits: &'a [i32],
                can_embark: bool,
            }
            impl crate::path::IndexedCost for EgressMovementCost<'_> {
                #[inline(always)]
                fn edge_cost(&self, ai: usize, bi: usize, dir: usize) -> Option<i32> {
                    let border_ok = self.entry.can_enter_packed(self.view, self.owners[bi])
                        || (!self.entry.can_enter_packed(self.view, self.owners[ai])
                            && self.exits[bi] < self.exits[ai]);
                    if !border_ok {
                        return None;
                    }
                    packed_movement_edge_cost(self.packed, self.can_embark, ai, bi, dir)
                }
            }
            let edge_cost = EgressMovementCost {
                view: self,
                entry,
                packed,
                owners,
                exits: &exits,
                can_embark,
            };
            crate::path::find_path_on_grid_scaled_dir_within_cost(
                self.width,
                self.height,
                has_roads,
                from,
                to,
                i32::MAX,
                &edge_cost,
            )
        }
    }

    /// Fast path for `movement_path_with` when the caller already built connected-component
    /// `regions` under `entry.can_enter && passable` and `regions[from_idx] == region_id != 0`.
    /// Because `from` is open, no egress step can occur and every reachable enterable tile has
    /// `regions[i] == region_id`, avoiding `TileView` and `EntryTable` lookups inside A*.
    pub fn movement_path_with_region(
        &self,
        regions: &[u32],
        region_id: u32,
        can_embark: bool,
        from: Hex,
        to: Hex,
    ) -> Option<Vec<Hex>> {
        self.movement_path_with_region_within(regions, region_id, can_embark, from, to, i32::MAX)
    }

    /// Bounded form of [`Self::movement_path_with_region`], pruning any state whose total
    /// movement cost cannot fit within `max_cost`.
    pub fn movement_path_with_region_within(
        &self,
        regions: &[u32],
        region_id: u32,
        can_embark: bool,
        from: Hex,
        to: Hex,
        max_cost: i32,
    ) -> Option<Vec<Hex>> {
        if from == to {
            return Some(Vec::new());
        }
        let to_idx = self.index(to)?;
        if regions.get(to_idx).copied() != Some(region_id) {
            return None;
        }
        let (packed, has_roads) = self.packed_tiles_for(self.me);
        struct RegionEdgeCost<'a> {
            regions: &'a [u32],
            region_id: u32,
            packed: &'a [u16],
            can_embark: bool,
        }
        impl crate::path::IndexedCost for RegionEdgeCost<'_> {
            #[inline(always)]
            fn edge_cost(&self, ai: usize, bi: usize, dir: usize) -> Option<i32> {
                if self.regions[bi] != self.region_id {
                    return None;
                }
                let pb = self.packed[bi];
                if (pb & PACKED_COAST) != 0 {
                    return self.can_embark.then_some(crate::path::STEP_SCALE + 1);
                }
                let pa = self.packed[ai];
                if (pa & PACKED_COAST) != 0 {
                    let road = i32::from((pb & PACKED_ROAD) != 0);
                    return Some(crate::path::STEP_SCALE - road);
                }
                let base = i32::from(pb >> PACKED_COST_SHIFT);
                if base == 0 {
                    return None;
                }
                let road_b = (pb & PACKED_ROAD) != 0;
                let river =
                    i32::from((pa & (1u16 << dir)) != 0 && !((pa & PACKED_ROAD) != 0 && road_b));
                Some((base + river) * crate::path::STEP_SCALE - i32::from(road_b))
            }
        }
        let edge_cost = RegionEdgeCost {
            regions,
            region_id,
            packed,
            can_embark,
        };
        crate::path::find_path_on_grid_scaled_dir_within_cost(
            self.width,
            self.height,
            has_roads,
            from,
            to,
            max_cost,
            &edge_cost,
        )
    }

    /// True if a single adjacent step `from -> to` is permitted by border/egress rules for
    /// `(owner, kind)`. Unlike checking `movement_path(from, to) == Some([to])`, this does not
    /// falsely reject a direct step when an unbridged river makes a 2-step detour cheaper.
    pub fn can_step_borders(&self, owner: PlayerId, kind: UnitKind, from: Hex, to: Hex) -> bool {
        if from.distance(to) != 1 {
            return false;
        }
        let (Some(ai), Some(bi)) = (self.index(from), self.index(to)) else {
            return false;
        };
        let entry = self.entry_table(owner, kind);
        let owners = self.tiles.packed_owners();
        if entry.can_enter_packed(self, owners[bi]) {
            return true;
        }
        if entry.can_enter_packed(self, owners[ai]) {
            return false;
        }
        let (packed, _) = self.packed_tiles_for(owner);
        let exits = self.exit_distances_packed(entry.player, packed, |i| {
            entry.can_enter_packed(self, owners[i])
        });
        exits[bi] < exits[ai]
    }

    /// True if `a` and `b` are adjacent hexes separated by a known river edge.
    #[inline]
    pub fn has_river_between(&self, a: Hex, b: Hex) -> bool {
        let ta = self.tile(a);
        let tb = self.tile(b);
        if ta.map_or(0, |t| t.river) == 0 && tb.map_or(0, |t| t.river) == 0 {
            return false;
        }
        let Some(dir) = a.direction_to(b) else {
            return false;
        };
        let opp = (dir + 3) % 6;
        ta.is_some_and(|t| t.has_river_edge(dir)) || tb.is_some_and(|t| t.has_river_edge(opp))
    }

    /// True if `a` and `b` are separated by a known river edge without roads bridging both sides.
    #[inline]
    pub fn has_unbridged_river(&self, a: Hex, b: Hex) -> bool {
        let ta = self.tile(a);
        let tb = self.tile(b);
        if ta.map_or(0, |t| t.river) == 0 && tb.map_or(0, |t| t.river) == 0 {
            return false;
        }
        let Some(dir) = a.direction_to(b) else {
            return false;
        };
        let opp = (dir + 3) % 6;
        if !(ta.is_some_and(|t| t.has_river_edge(dir)) || tb.is_some_and(|t| t.has_river_edge(opp)))
        {
            return false;
        }
        let bridged = ta.is_some_and(|t| t.road != 0) && tb.is_some_and(|t| t.road != 0);
        !bridged
    }

    /// Movement points `u` (owned by `self.me`) will have at the start of a turn on `at`, once
    /// `rules::units::reset_turn` refreshes movement and applies any road/Coast start-of-turn
    /// bonus. (`UnitView::moves_left` reflects what remained after *last* turn's resolution — 0 for
    /// any unit that attacked, fired, or exhausted its moves.)
    pub fn next_turn_moves(&self, u: &UnitView, at: Hex) -> i32 {
        if u.max_moves <= 0 {
            return 0;
        }
        let bonus = match self.tile(at) {
            Some(t) if t.road != 0 => {
                if self.research.known.contains(&TechId::Railways) {
                    crate::data::RAILWAY_MOVES
                } else {
                    crate::data::ROAD_MOVES
                }
            }
            Some(t)
                if t.terrain
                    .is_some_and(|t| self.rule_experiments.embarked_on(t)) =>
            {
                crate::data::COAST_MOVES
            }
            _ => 0,
        };
        u.max_moves + bonus
    }

    /// What `u` pays to step from `from` into explored tile `to`: `tile_move_cost_for` under
    /// its own unit rules, including unbridged river crossing cost (`+1`, waived when both sides
    /// have roads), or `None` when impassable or unexplored. Shore transitions (Coast embarkation
    /// and disembarkation) cost 1 move.
    pub fn unit_step_cost_from(&self, u: &UnitView, from: Hex, to: Hex) -> Option<i32> {
        self.priced_step(u, from, to, self.tile_move_cost_for(u.owner, to)?)
    }

    fn priced_step(&self, u: &UnitView, from: Hex, to: Hex, base: i32) -> Option<i32> {
        let t_to = self.tile(to)?;
        let t_from = self.tile(from);
        if t_to
            .terrain
            .is_some_and(|t| self.rule_experiments.embarked_on(t))
            || t_from.is_some_and(|t| {
                t.terrain
                    .is_some_and(|t| self.rule_experiments.embarked_on(t))
            })
        {
            return Some(1);
        }
        let river = if (t_to.river | t_from.map_or(0, |t| t.river)) != 0 {
            match from.direction_to(to) {
                Some(dir)
                    if (t_from.is_some_and(|t| t.has_river_edge(dir))
                        || t_to.has_river_edge((dir + 3) % 6))
                        && !(t_from.is_some_and(|t| t.road != 0) && t_to.road != 0) =>
                {
                    1
                }
                _ => 0,
            }
        } else {
            0
        };
        if u.owner.is_barbarian() {
            return Some(base + river);
        }
        let faction = self.faction_of(u.owner);
        let off = self.rule_experiments.faction_rules_off;
        if crate::data::is_chariot_archer_rules(off, faction, u.kind) {
            Some(crate::data::chariot_step_cost(base, u.max_moves) + river)
        } else if crate::data::ignores_rough_terrain_rules(off, faction, u.kind)
            && t_to
                .terrain
                .is_some_and(|t| matches!(t, Terrain::Hills | Terrain::Forest | Terrain::Mountains))
        {
            Some(1 + river)
        } else {
            Some(base + river)
        }
    }

    /// Factions are public information, including the owners of remembered cities.
    #[inline]
    pub fn faction_of(&self, owner: PlayerId) -> Faction {
        if owner.is_barbarian() {
            return Faction::India;
        }
        self.player_public(owner).expect("known player").faction
    }

    /// The faction whose version of `u` it is: its owner's (`GameState::made_by`).
    #[inline]
    pub fn made_by(&self, u: &UnitView) -> Faction {
        self.faction_of(u.owner)
    }

    /// Barbarians never attack the Celts (`rules::barbarians::spares`): true when the viewer is
    /// the Celts, whose units, cities and civilians barbarians leave alone. Public rule.
    #[inline]
    pub fn barbarians_spare_me(&self) -> bool {
        self.faction_of(self.me) == Faction::Celts
            && !self
                .rule_experiments
                .rule_off(crate::experiments::FactionRule::CeltsBarbarianPeace)
    }

    /// Whether `other` is a threat to `observer` (`rules::is_threat`): at War, except barbarians
    /// toward the Celts, who are spared. Automatic fire, wake-ups, alarms and warnings ask this;
    /// attack orders ask `at_war`. Public rules only.
    #[inline]
    pub fn is_threat(&self, observer: PlayerId, other: PlayerId) -> bool {
        self.at_war(observer, other)
            && !(other.is_barbarian()
                && self.faction_of(observer) == Faction::Celts
                && !self
                    .rule_experiments
                    .rule_off(crate::experiments::FactionRule::CeltsBarbarianPeace))
    }

    /// An empire's era, 0-based (0 Ancient). Public. Barbarians are in the first era.
    #[inline]
    pub fn era_of(&self, owner: PlayerId) -> u8 {
        if owner.is_barbarian() {
            return crate::eras::FIRST_ERA;
        }
        self.player_public(owner)
            .map_or(crate::eras::FIRST_ERA, |p| p.era.saturating_sub(1))
    }

    #[inline]
    pub fn index(&self, h: Hex) -> Option<usize> {
        let (c, r) = h.to_offset();
        if c < 0 || r < 0 || c >= self.width || r >= self.height {
            None
        } else {
            Some((r * self.width + c) as usize)
        }
    }

    #[inline]
    pub fn tile(&self, h: Hex) -> Option<&TileView> {
        self.index(h).map(|i| &self.tiles[i])
    }
}

/// `PlayerView::passage_allowed` for one mover and kind, answered from a table for every owner the view knows
/// (players and barbarians); any other owner falls back to the view's own rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EntryTable {
    player: PlayerId,
    kind: UnitKind,
    open: [Option<bool>; 256],
}

impl EntryTable {
    #[inline]
    pub fn can_enter(&self, view: &PlayerView, owner: Option<PlayerId>) -> bool {
        match owner {
            None => true,
            Some(o) => self.open[o.0 as usize]
                .unwrap_or_else(|| view.passage_allowed(self.player, self.kind, owner)),
        }
    }

    #[inline(always)]
    pub(crate) fn can_enter_packed(&self, view: &PlayerView, owner: u16) -> bool {
        if owner == PACKED_NO_OWNER {
            true
        } else {
            self.open[owner as usize].unwrap_or_else(|| {
                view.passage_allowed(self.player, self.kind, Some(PlayerId(owner as u8)))
            })
        }
    }
}

/// `ceil(amount / per_turn)`, at least 1. Already funded work resolves next turn even at zero
/// income; callers must handle blockers such as resistance separately.
fn turns_needed(amount: i32, per_turn: i32) -> Option<i32> {
    if amount <= 0 {
        return Some(1);
    }
    if per_turn <= 0 {
        return None;
    }
    Some(((amount + per_turn - 1) / per_turn).max(1))
}

/// Every production item, in a fixed order: units, then buildings.
fn all_items() -> impl Iterator<Item = ProductionItem> {
    UnitKind::ALL
        .into_iter()
        .map(|unit| ProductionItem::Unit { unit })
        .chain(
            BuildingKind::ALL
                .into_iter()
                .filter(|building| !crate::landmarks::is_landmark(*building))
                .map(|building| ProductionItem::Building { building }),
        )
        .chain(
            [
                IndustryProject::Gold,
                IndustryProject::Science,
                IndustryProject::Food,
                IndustryProject::Grow,
            ]
            .map(|project| ProductionItem::Project { project }),
        )
}

/// The improvement a viewer sees on a tile: the live one while visible, else the remembered one.
/// Only a tile's own owner sees it in its upgraded form (which would reveal their technology).
fn improvement_view(
    state: &GameState,
    me: PlayerId,
    t: &crate::state::Tile,
    seen: Option<(bool, Option<ImprovementKind>, bool)>,
    worked_at: Option<Hex>,
) -> Option<TileImprovement> {
    let (improved, terrain_improvement, pillaged) = seen?;
    if !improved {
        return None;
    }
    let kind = crate::improvements::tile_kind_with(state, t, terrain_improvement)?;
    let has_resource = t.owner == Some(me)
        && t.resource.is_some_and(|r| {
            let knows = |tech: TechId| state.player(me).techs.contains(&tech);
            crate::resources::known(state.setup.rule_experiments, r, knows)
                && terrain_improvement.is_none_or(|k| k == crate::improvements::kind_for(r))
        });
    let upgraded = has_resource
        && crate::improvements::upgraded(kind, |tech| state.player(me).techs.contains(&tech));
    let railways = has_resource
        && t.resource
            .and_then(crate::improvements::production_bonus_tech)
            .is_some_and(|tech| state.player(me).techs.contains(&tech));
    let fertilized = state.setup.rule_experiments.industry
        && kind == ImprovementKind::Farm
        && !pillaged
        && t.owner == Some(me)
        && t.landmark.is_none()
        && t.city
            .and_then(|id| state.cities.get(&id))
            .is_some_and(|city| {
                worked_at.is_some_and(|h| {
                    h != city.pos
                        && city.pos.distance(h) <= crate::capital_supply::reach_of(state, city)
                }) && crate::resources::building_is_working(
                    state,
                    city,
                    BuildingKind::FertilizerWorks,
                )
            });
    Some(TileImprovement {
        kind,
        fertilizer_food: i32::from(fertilized) * economy::FOOD_PER_FERTILIZED_FARM,
        upgraded,
        railways,
        pillaged,
    })
}

/// The preview shown with an Improvement production option.
fn improvement_preview(state: &GameState, c: &City, tile: Hex) -> Option<ImprovementPreview> {
    let t = state.map.get(tile)?;
    let techs = &state.player(c.owner).techs;
    let knows = |tech: TechId| techs.contains(&tech);
    let known_resource = t
        .resource
        .filter(|r| crate::resources::known(state.setup.rule_experiments, *r, knows));
    let kind = if let Some(resource) = known_resource {
        crate::improvements::kind_for(resource)
    } else {
        crate::improvements::terrain_kind(t.terrain)?
    };
    let (mut gain, upgrade_gain) = if let Some(resource) = known_resource {
        (
            crate::improvements::resource_yields(state.setup.rule_experiments, resource, knows),
            crate::improvements::upgrade_yields(resource),
        )
    } else {
        (
            crate::improvements::terrain_yields(kind, knows),
            crate::improvements::terrain_upgrade_yields(kind),
        )
    };
    if kind == ImprovementKind::Farm
        && state.setup.rule_experiments.industry
        && crate::resources::building_is_working(state, c, BuildingKind::FertilizerWorks)
    {
        gain.food += economy::FOOD_PER_FERTILIZED_FARM;
    }
    let upgrade = crate::improvements::upgrade_tech(kind)
        .filter(|tech| !knows(*tech) && upgrade_gain != Yields::ZERO)
        .map(|tech| ImprovementUpgrade {
            tech,
            name: crate::improvements::name(kind, true).to_string(),
            gain: upgrade_gain,
        });
    Some(ImprovementPreview {
        tile,
        resource: known_resource,
        gain,
        repair: crate::improvements::is_repair_kind(state, tile, kind),
        upgrade,
    })
}

/// Tiles this city may buy: border candidates within its work radius that its owner has
/// explored, nearest ring first (then hex order), with their prices.
fn buyable_tiles(state: &GameState, c: &City, buy_candidates: &[Hex]) -> Vec<BuyableTile> {
    let explored = &state.player(c.owner).explored;
    let mut tiles: Vec<BuyableTile> = buy_candidates
        .iter()
        .copied()
        .filter(|h| state.map.index(*h).is_some_and(|i| explored.get(i)))
        .map(|tile| BuyableTile {
            tile,
            ring: tile.distance(c.pos),
            price: crate::rules::cities::tile_price(c, tile),
            wonder_gain: economy::wonder_gain(state, c, tile),
        })
        .collect();
    tiles.sort_by_key(|b| (b.ring, b.tile));
    tiles
}

/// Build the view for `me`: fog applied, teammates share vision. Everything is ordered by id
/// (tiles by map index), so the view is deterministic.
/// The parts of every seat's view that don't depend on the viewer: players' public records,
/// titles and standings. Build them once per state with `public_view` and pass
/// them to `player_view_with` when building several seats' views of one state.
#[derive(Clone, Debug)]
pub struct PublicView {
    players: Shared<Vec<PlayerPublic>>,
    standings: Shared<Vec<TeamStanding>>,
    courier_halls: Vec<CourierHallView>,
    imperial_diwans: Vec<ImperialDiwanView>,
    colonias: Vec<GoalCityView>,
    royal_tombs: Vec<GoalCityView>,
    tomb_sites: Vec<GoalCityView>,
    /// Per-team `visible_tiles` computed once in a single batched pass and shared across all seats
    /// viewing this fixed state.
    visible_by_team: Arc<std::sync::OnceLock<BTreeMap<TeamId, crate::bitset::BitSet>>>,
    /// Display only. The unfiltered pictures never leave the engine.
    traffic: Arc<std::sync::OnceLock<crate::caravans::Traffic>>,
    /// Viewer-independent diplomacy facts (`coalition`, `pact_target`, near-victory teams)
    /// computed once per fixed state.
    diplomacy_shared: Arc<std::sync::OnceLock<crate::diplomacy::PublicDiplomacy>>,
    /// Per-player `economy::player_income` computed once in `public_view` and reused by
    /// `build_player_view` (empty for `tactical_public_view`).
    player_incomes: Arc<Vec<Option<economy::PlayerIncome>>>,
    /// Map wonders computed once in `public_view` and reused by `ViewCache::begin_with_wonders`.
    wonders: Arc<Vec<(usize, Hex, crate::wonders::Wonder)>>,
    /// Who is joined to whom by an open trade road, worked out once for every seat.
    trade_roads: Arc<std::sync::OnceLock<crate::roads::TradeRoads>>,
    /// Per-city territory hexes gathered in one map pass and shared across all seats.
    city_territories: Arc<std::sync::OnceLock<crate::flat_map::FlatMap<CityId, Vec<Hex>>>>,
    /// Pre-sorted `(Hex, tile_idx)` tiles within the standard city gap of any city, shared across
    /// all seats with that gap so `city_gap_blocked` builds via linear sorted `BTreeSet` append.
    default_gap_tiles: Arc<std::sync::OnceLock<GapTilesCache>>,
}

type GapTilesCache = (i32, Vec<(Hex, usize)>);

fn occupied_cities(state: &GameState, p: PlayerId) -> u32 {
    (state.cities_of(p))
        .filter(|c| crate::limited_wars::is_occupied(state, c))
        .count() as u32
}

pub fn public_view(state: &GameState) -> PublicView {
    let wonders = economy::map_wonders(state);
    let incomes = economy::player_incomes_all(state, &wonders);
    let players_vec: Vec<PlayerPublic> = state
        .players
        .iter()
        .enumerate()
        .map(|(idx, p)| {
            let vp_sources = scoring::vp(state, p.id);
            let vp: u32 = vp_sources.iter().map(|(_, v)| *v).sum();
            debug_assert_eq!(vp, scoring::vp_total(state, p.id));
            let inc = incomes[idx].as_ref();
            let economy = inc.map_or(0, |i| i.cities.gold.saturating_add(i.cities.production));
            debug_assert_eq!(
                economy,
                if p.alive {
                    scoring::economy_value_with_wonders(state, p.id, &wonders)
                } else {
                    0
                }
            );
            let science = inc.map_or(0, |i| i.science.total);
            debug_assert_eq!(
                science,
                if p.alive {
                    economy::player_income_with_wonders(state, p.id, &wonders)
                        .science
                        .total
                } else {
                    0
                }
            );
            PlayerPublic {
                id: p.id,
                name: p.name.clone(),
                faction: p.faction,
                team: p.team,
                is_human: p.is_human,
                difficulty: state.setup.players[p.id.0 as usize].difficulty,
                search: state.setup.players[p.id.0 as usize].search,
                alive: p.alive,
                vp,
                vp_sources,
                capitals_taken: scoring::capitals_held(state, p.id),
                capital_stands: scoring::capital_stands(state, p.id),
                cities: state.cities_of(p.id).count() as u32,
                occupied_cities: occupied_cities(state, p.id),
                faction_goal_done: p.faction_goal_done,
                tomb_work: p.tomb_work,
                tomb_turns: p.tomb_turns,
                era: crate::eras::age_of(state, p.id),
                gold: if p.alive { p.gold } else { 0 },
                economy,
                army: if p.alive {
                    scoring::army_strength(state, p.id)
                } else {
                    0
                },
                advancement: if p.alive {
                    scoring::advancement(state, p.id)
                } else {
                    0
                },
                science,
                power: scoring::power(state, p.id),
                lead_percent: scoring::lead_percent(state, p.id),
                wild_called_turn: p.wild_called_turn,
                unmet: false,
                wears: None,
            }
        })
        .collect();

    let standings = state
        .teams()
        .into_iter()
        .map(|t| {
            let team_vp: u32 = players_vec
                .iter()
                .filter(|p| p.team == t)
                .map(|p| p.vp)
                .sum();
            debug_assert_eq!(team_vp, scoring::team_vp(state, t));
            TeamStanding {
                team: t,
                members: state.team_members(t),
                vp: team_vp,
                target: scoring::team_target(state, t),
                victory_hold: state.vp_holds.get(&t).map(|held| VictoryHold {
                    turns_held: *held,
                    turns_needed: crate::data::VP_HOLD_TURNS,
                }),
                fought: scoring::has_fought(state, t),
            }
        })
        .collect();

    PublicView {
        players: players_vec.into(),
        standings,
        courier_halls: crate::goals::courier_halls(state),
        imperial_diwans: crate::goals::imperial_diwans(state),
        colonias: crate::goals::colonias(state),
        royal_tombs: crate::goals::royal_tombs(state),
        tomb_sites: crate::goals::tomb_sites(state),
        visible_by_team: Default::default(),
        traffic: Default::default(),
        diplomacy_shared: Default::default(),
        player_incomes: Arc::new(incomes),
        wonders: Arc::new(
            wonders
                .into_iter()
                .map(|(i, w)| (i, state.map.hex_at(i), w))
                .collect(),
        ),
        trade_roads: Default::default(),
        city_territories: Default::default(),
        default_gap_tiles: Default::default(),
    }
}

/// Lightweight `PublicView` for tactical search arenas (`joint_tactics`): skips income,
/// scoring, and team VP standings while keeping player identity, alive state,
/// city counts, faction rules, and landmark tables intact.
pub fn tactical_public_view(state: &GameState) -> PublicView {
    PublicView {
        players: state
            .players
            .iter()
            .map(|p| {
                let mut cities = 0u32;
                let mut capital_stands = false;
                for c in state.cities_of(p.id) {
                    cities += 1;
                    if c.original_capital && c.founder == p.id {
                        capital_stands = true;
                    }
                }
                PlayerPublic {
                    id: p.id,
                    name: String::new(),
                    faction: p.faction,
                    team: p.team,
                    is_human: p.is_human,
                    difficulty: state.setup.players[p.id.0 as usize].difficulty,
                    search: state.setup.players[p.id.0 as usize].search,
                    alive: p.alive,
                    vp: 0,
                    vp_sources: Vec::new(),
                    capitals_taken: Vec::new(),
                    capital_stands,
                    cities,
                    occupied_cities: occupied_cities(state, p.id),
                    faction_goal_done: p.faction_goal_done,
                    tomb_work: p.tomb_work,
                    tomb_turns: p.tomb_turns,
                    era: crate::eras::age_of(state, p.id),
                    gold: 0,
                    economy: 0,
                    army: 0,
                    advancement: 0,
                    science: 0,
                    power: 0,
                    lead_percent: 0,
                    wild_called_turn: p.wild_called_turn,
                    unmet: false,
                    wears: None,
                }
            })
            .collect(),
        standings: Default::default(),
        courier_halls: crate::goals::courier_halls(state),
        imperial_diwans: crate::goals::imperial_diwans(state),
        colonias: crate::goals::colonias(state),
        royal_tombs: crate::goals::royal_tombs(state),
        tomb_sites: crate::goals::tomb_sites(state),
        visible_by_team: Default::default(),
        traffic: Default::default(),
        diplomacy_shared: Default::default(),
        player_incomes: Default::default(),
        wonders: Default::default(),
        trade_roads: Default::default(),
        city_territories: Default::default(),
        default_gap_tiles: Default::default(),
    }
}

/// Lightweight `PlayerView` for tactical search arenas (`joint_tactics` and `tactical_orders`):
/// populates exact tiles, units, cities (with minimal own-city `CityDetail` carrying
/// `resistance`, `growth_threshold`, `buildings`, `former_owner`), diplomacy, known techs,
/// gold, and aircraft. Intentionally omits `economy.gold_per_turn` (0), `stockpiles` (empty), `standings` (empty), `CityDetail::options` (empty),
/// forecasts, tech unlocks, and city buys.
pub fn tactical_view(state: &GameState, me: PlayerId, public: &PublicView) -> PlayerView {
    build_player_view(state, me, public, BuildMode::Tactical, None)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BuildMode {
    Full,
    /// Omits player-only details such as building gains and the Gold forecast (`ai_view`).
    Brain,
    Decisions,
    Tactical,
    Map,
}

impl BuildMode {
    fn full(self) -> bool {
        matches!(self, Self::Full | Self::Brain)
    }
}

fn tactical_city_detail(state: &GameState, c: &City) -> CityDetail {
    CityDetail {
        shared_food: 0,
        capital_supply: None,
        silk_road: false,
        captured: c.founder != c.owner,
        original_capital: c.original_capital,
        former_owner: (c.founder != c.owner).then(|| crate::rules::cities::former_owner(state, c)),
        raze_blocker: None,
        yields: economy::CityYields::empty(),
        idle_yields: None,
        corruption: None,
        food_stored: c.food_stored,
        growth_threshold: data::growth_threshold(c.population),
        growth_breakdown: Breakdown::default(),
        turns_to_grow: None,
        producing: c.producing,
        production_queue: Vec::new(),
        production_stored: c.production_stored,
        production_cost: None,
        turns_to_complete: None,
        food_construction_paused: None,
        production_stall: None,
        idle_production_cap: 0,
        idle_production_waste: 0,
        building_rate: 0,
        buy_cost: None,
        buildings: c.buildings.iter().copied().collect(),
        options: Vec::new(),
        unavailable: Vec::new(),
        production_banked: Vec::new(),
        territory: Vec::new(),
        grown_tiles: Vec::new(),
        next_claim: None,
        tile_base_price: 0,
        buyable_tiles: Vec::new(),
        buy_tile_blocker: None,
        resistance: c.resistance,
        turns_to_starve: None,
        turns_to_heal: None,
        heal_blocked: false,
        walls_blocked: false,
        wall_work: None,
        walls_repair_in: None,
        walls_repair_blocked: false,
        attacked_last_turn: false,
        population_unlocks: Vec::new(),
        occupied: crate::limited_wars::is_occupied(state, c),
        colony: state.overseas(c.pos) && !crate::limited_wars::is_occupied(state, c),
        province: crate::provinces::province_of(state, c).map(|p| p.id),
        governed: crate::provinces::boosted(c, c.producing),
        normal_speed: None,
        governor_next: None,
        governor_walls_neighbour: None,
        asks_forge: false,
    }
}

/// `ViewDetail::Map` for the engine's order checks. Players carry only identity, faction and
/// team (the checks read nothing else), so no scoring runs.
pub(crate) fn order_check_view(state: &GameState, me: PlayerId) -> PlayerView {
    let public = tactical_public_view(state);
    player_view_detail(state, me, &public, ViewDetail::Map)
}

pub fn player_view(state: &GameState, me: PlayerId) -> PlayerView {
    player_view_with(state, me, &public_view(state))
}

/// `player_view`, with the viewer-independent parts from `public_view(state)`.
pub fn player_view_with(state: &GameState, me: PlayerId, public: &PublicView) -> PlayerView {
    player_view_detail(state, me, public, ViewDetail::Full)
}

/// `player_view` for a brain (a deal quote, a stand-in, a rollout): the same view without the charts'
/// record, `PlayerView::history`, without production gains or the Gold forecast, and without
/// what no screen shows of an unmet empire (`unmet::hide_unmet`).
/// An AI seat's own turn uses `ViewDetail::Decisions`, which omits these too.
pub fn ai_view(state: &GameState, me: PlayerId) -> PlayerView {
    let (public, cache) = (public_view(state), &mut Default::default());
    let mut view = build_player_view(state, me, &public, BuildMode::Brain, Some(cache));
    view.history = None;
    unmet::hide_unmet(&mut view);
    view
}

/// How much of a view to build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewDetail {
    /// Everything a human sees: labelled breakdowns, previews and forecasts.
    Full,
    /// Only what AI decisions read (the AI seats of a game, simulations). An empire this seat has
    /// not met shows only its VP (`unmet::hide_unmet`). Every other field the AI reads is identical
    /// to `Full`; the rest is left empty:
    /// - `CityYields::sources` and `focus_reason` (labels) in city details, build previews
    ///   and tech unlocks (totals, worked tiles on `CityDetail::yields`, and focus are kept);
    /// - `ProductionOption::yields.worked` and `CityDetail::idle_yields.worked` (only
    ///   `CityDetail::yields.worked` is read by AI);
    /// - `TechUnlock::name`, `cost_breakdown`, `upgrade_from`, `upgrade_cost`, and `cities`
    ///   (except `yields_after` and `food_surplus_after` totals of `Forge`, `Factory` and India's
    ///   Revenue Office, which the AI prices);
    /// - `TechOption::cost.parts`, `TechOption::prerequisites`, `TechOption::income_change`,
    ///   `TechOption::effects` (in `research.catalog` and `research.available`), and
    ///   `TechEffects::growth`;
    /// - `EconomyView::upkeep_breakdown`, `ResearchView::schedule`,
    ///   and `DiplomacyView::exploration`;
    /// - build options' `buy_quote` and `upkeep` previews, `CityDetail::population_unlocks`
    ///   and `UnavailableOption::queue_blocker`;
    /// - `UnitView::name`, `record`, `resting_heal`, `upgrade_steps`, `upgrade_held_back`, and `upgrade_full_plan`;
    /// - the words of blocks the AI only checks for (`ProductionOption::buy_blocker` and
    ///   `resource_blocker`, `UnavailableOption::reason`,
    ///   `UnitView::upgrade_supply_blocker`,
    ///   and `SiegeOffer::blocker`): set
    ///   exactly when a full view sets them, but empty, so nothing is formatted;
    /// - `CityDetail::next_claim`, `CityDetail::buyable_tiles`, and `buy_tile_blocker` (the AI
    ///   never buys tiles);
    /// - `PlayerView::history`.
    ///
    /// Adding a field to this list needs proof that no brain reads it (`legatum_ai`, the
    /// search AI included); `sim_bench` digests and `tools/sim/repin.sh` must not move.
    Decisions,
    /// The map as the viewer knows it, for the engine's order checks
    /// (`rules::units::check_known_path` and friends): tiles, units, cities without detail,
    /// players, diplomacy and the viewer. Everything else is empty. Never given to a brain.
    Map,
}

/// `player_view_with` at the given level of detail.
pub fn player_view_detail(
    state: &GameState,
    me: PlayerId,
    public: &PublicView,
    detail: ViewDetail,
) -> PlayerView {
    player_view_cached(
        state,
        me,
        public,
        detail,
        &mut crate::yields_cache::ViewCache::default(),
    )
}

/// `player_view_detail`, reusing city yields from earlier builds in `cache` while their inputs
/// are unchanged (`yields_cache`). The view is identical either way; keep one cache per game.
pub fn player_view_cached(
    state: &GameState,
    me: PlayerId,
    public: &PublicView,
    detail: ViewDetail,
    cache: &mut crate::yields_cache::ViewCache,
) -> PlayerView {
    let mode = match detail {
        ViewDetail::Full => BuildMode::Full,
        ViewDetail::Decisions => BuildMode::Decisions,
        ViewDetail::Map => BuildMode::Map,
    };
    let mut view = build_player_view(state, me, public, mode, Some(cache));
    if detail == ViewDetail::Decisions {
        unmet::hide_unmet(&mut view);
    } else if detail == ViewDetail::Full {
        let mut exits = crate::rules::movement::exit_plans(&view);
        if !exits.is_empty() {
            for u in view.units.iter_mut() {
                u.exit_path = exits.remove(&u.id).map(|plan| plan.path);
            }
        }
    }
    view
}

fn build_player_view(
    state: &GameState,
    me: PlayerId,
    public: &PublicView,
    mode: BuildMode,
    mut cache: Option<&mut crate::yields_cache::ViewCache>,
) -> PlayerView {
    let full = mode.full();
    let tactical = mode == BuildMode::Tactical;
    let given = state;
    let carried = if tactical {
        std::borrow::Cow::Borrowed(state)
    } else {
        crate::deal_start::DealStart::carried(state, me)
    };
    let state = &*carried;
    let lightweight = matches!(mode, BuildMode::Map | BuildMode::Tactical);
    let detail = if full {
        ViewDetail::Full
    } else {
        ViewDetail::Decisions
    };
    if !lightweight && let Some(c) = cache.as_deref_mut() {
        if !public.wonders.is_empty() || !public.player_incomes.is_empty() {
            c.begin_with_wonders(state, &public.wonders);
        } else {
            c.begin(state);
        }
    }
    let player = state.player(me);
    let team = player.team;
    let visible_map = public.visible_by_team.get_or_init(|| {
        let teams = state.teams();
        visibility::visible_tiles_by_team(state, &teams)
    });
    let fallback_visible;
    let visible: &crate::bitset::BitSet = match visible_map.get(&team) {
        Some(v) => v,
        None => {
            fallback_visible = visibility::visible_tiles(state, team);
            &fallback_visible
        }
    };
    let industry_view = (!lightweight && state.setup.rule_experiments.industry)
        .then(|| crate::industry::view_with_vision(state, me, visible, None));
    let mut roads = industry_view
        .as_ref()
        .map(|iv| crate::industry::transfers_from_corridors(&iv.active_corridors))
        .unwrap_or_default();
    let sent = if lightweight {
        Default::default()
    } else {
        crate::industry::seen_supply(state, me)
    };
    crate::capital_supply::add(&mut roads.1, &sent);
    let (corridor_in, corridor_out) = &roads;
    let (food, food_legs) = if lightweight {
        Default::default()
    } else {
        crate::food::forecast_flows_and_legs(state, me, Some(corridor_out))
    };
    let mut supplies = if lightweight {
        Default::default()
    } else {
        crate::capital_supply::views(state, me, &sent, &food)
    };
    let has_project_export = corridor_out.iter().any(|(&cid, &exported)| {
        exported != 0
            && state.cities.get(&cid).is_some_and(|c| {
                matches!(
                    c.producing,
                    Some(ProductionItem::Project { project }) if project != IndustryProject::Grow
                )
            })
    });
    let paid = crate::deal_start::DealStart::of(state, Some(me)).and_then(|s| s.gold());
    let income = (!lightweight).then(|| {
        if let Some(paid) = paid {
            return economy::player_income_with_payments(state, me, corridor_out, paid);
        }
        if has_project_export {
            let wonders = economy::map_wonders(state);
            return economy::player_income_with_exports(state, me, &wonders, corridor_out);
        }
        let cached = public
            .player_incomes
            .get(me.0 as usize)
            .and_then(Option::as_ref)
            .cloned();
        match cached {
            Some(inc) => {
                debug_assert_eq!(inc, economy::player_income(state, me));
                inc
            }
            None => economy::player_income(state, me),
        }
    });
    let mut forecasts = income.as_ref().map(|income| {
        let net = crate::food::net_changes(food.clone());
        forecast::forecast_cities(state, me, income, &net)
    });
    let military_units = forecasts.as_ref().map_or(0, |f| f.military_units);
    let gold_per_turn = income.as_ref().map_or(0, |i| i.gold.total);
    // Counted against the forecast's unit total, like a build card's upkeep preview.
    let disband_saves = full.then(|| economy::disband_upkeep_saving(state, me, military_units));
    let tile_count = state.map.tiles.len();
    // Worked out once: every card that waits for materials says how many come in.
    let (stock_plan, stockpiles) = if lightweight {
        (None, Vec::new())
    } else {
        // The app needs it for a rule the player is about to set.
        let gold = full.then(|| crate::market::GoldPlan::of(state, me, gold_per_turn));
        let (plan, views) = crate::stockpile::plan_and_views(state, me, Some(&roads), gold);
        (full.then(|| Box::new(plan)), views)
    };
    let mut own_city_count: usize = 0;
    let blocked_hexes: Vec<bool> = if tactical {
        Vec::new()
    } else {
        let mut own_centres = vec![false; tile_count];
        for c in state.cities_of(me) {
            if let Some(i) = state.map.index(c.pos) {
                own_centres[i] = true;
            }
            if !lightweight && !crate::limited_wars::is_occupied(state, c) {
                own_city_count += 1;
            }
        }
        let mut blocked = vec![false; tile_count];
        for u in state.units.values() {
            if let Some(i) = state.map.index(u.pos)
                && !own_centres[i]
                && (u.owner.is_barbarian()
                    || (crate::rules::is_military(u.kind)
                        && crate::rules::hostile(state, me, u.owner)))
            {
                blocked[i] = true;
            }
        }
        if let Some(barbarians) = &state.barbarians {
            for camp in &barbarians.camps {
                if let Some(i) = state.map.index(camp.pos)
                    && !own_centres[i]
                {
                    blocked[i] = true;
                }
            }
        }
        blocked
    };
    let mut known_res_mask = 0u32;
    for r in crate::resources::Resource::ALL {
        if crate::resources::known_to(state.setup.rule_experiments, r, &player.techs) {
            known_res_mask |= 1u32 << (r as u32);
        }
    }
    let known_res = |r: crate::resources::Resource| known_res_mask & (1u32 << (r as u32)) != 0;
    let has_discovered_wonders = !state.wonders_discovered.is_empty();
    let team_has_printing_press = player.techs.contains(&TechId::PrintingPress)
        || visibility::team_knows_printing_press(state, team);
    let map_expansion = state
        .printing_press_start
        .get(&team)
        .map(|&start| visibility::printing_press_status(start, state.turn));

    let prepack = !lightweight;
    let mut packed_tiles = if prepack {
        Vec::with_capacity(tile_count)
    } else {
        Vec::new()
    };
    let mut has_roads = false;
    let mut tiles = Vec::with_capacity(tile_count);
    for (i, t) in state.map.tiles.iter().enumerate() {
        let vis = visible.get(i);
        let blocked = !tactical && t.owner == Some(me) && blocked_hexes[i];
        let tv = if vis {
            let improvement = if !t.improved && t.terrain_improvement.is_none() {
                None
            } else {
                improvement_view(
                    state,
                    me,
                    t,
                    Some((t.improved, t.terrain_improvement, t.pillaged)),
                    (!blocked).then(|| state.map.hex_at(i)),
                )
            };
            let tv = TileView {
                explored: true,
                visible: true,
                terrain: Some(t.terrain),
                ruin: t.ruin,
                wonder: t.wonder,
                landmark: t.landmark,
                wonder_found: has_discovered_wonders
                    && t.wonder.is_some()
                    && state.wonders_discovered.contains(&state.map.hex_at(i)),
                owner: t.owner,
                resource: t.resource.filter(|&r| known_res(r)),
                ground: t
                    .resource
                    .filter(|&r| known_res(r))
                    .and_then(|_| crate::resources::ground(t)),
                emptied: t.emptied.filter(|&r| known_res(r)),
                improvement,
                road: t.road,
                river: t.river,
                blocked,
            };
            if prepack {
                let (bits, road) = pack_tile_view(&tv);
                has_roads |= road;
                packed_tiles.push(bits);
            }
            tv
        } else {
            let memory = player.tile_memory.get(i).and_then(Option::as_ref);
            let explored = player.explored.get(i) || memory.is_some();
            if !explored {
                if prepack {
                    packed_tiles.push(1u16 << PACKED_COST_SHIFT);
                }
                TileView {
                    explored: false,
                    visible: false,
                    terrain: None,
                    ruin: false,
                    wonder: None,
                    landmark: t.landmark,
                    wonder_found: false,
                    owner: if t.landmark.is_some() { t.owner } else { None },
                    resource: None,
                    ground: None,
                    emptied: None,
                    improvement: None,
                    road: 0,
                    river: 0,
                    blocked,
                }
            } else {
                let live_improvement = team_has_printing_press
                    && t.owner
                        .is_some_and(|o| !o.is_barbarian() && knows(state, team, state.team_of(o)));
                let imp_state = if live_improvement {
                    let remembered_pillaged = memory.is_some_and(|m| m.pillaged);
                    Some((t.improved, t.terrain_improvement, remembered_pillaged))
                } else {
                    memory.map(|m| (m.improved, m.terrain_improvement, m.pillaged))
                };
                let improvement = match imp_state {
                    Some((false, _, _)) | None => None,
                    other => improvement_view(state, me, t, other, None),
                };
                let tv = TileView {
                    explored: true,
                    visible: false,
                    terrain: Some(t.terrain),
                    ruin: memory.is_some_and(|m| m.ruin),
                    wonder: t.wonder,
                    landmark: t.landmark,
                    wonder_found: has_discovered_wonders
                        && t.wonder.is_some()
                        && state.wonders_discovered.contains(&state.map.hex_at(i)),
                    owner: t.owner,
                    resource: t.resource.filter(|&r| known_res(r)),
                    ground: t
                        .resource
                        .filter(|&r| known_res(r))
                        .and_then(|_| crate::resources::ground(t)),
                    emptied: t.emptied.filter(|&r| known_res(r)),
                    improvement,
                    road: t.road,
                    river: t.river,
                    blocked,
                };
                if prepack {
                    let (bits, road) = pack_tile_view(&tv);
                    has_roads |= road;
                    packed_tiles.push(bits);
                }
                tv
            }
        };
        tiles.push(tv);
    }
    let tiles = if prepack {
        SharedTileViews::with_packed(tiles, packed_tiles, has_roads)
    } else {
        SharedTileViews::from(tiles)
    };
    let city_gap_blocked: Shared<BTreeSet<Hex>> = if tactical {
        Shared::default()
    } else {
        let gap = state.setup.rule_experiments.min_city_gap(player.faction);
        let (std_gap, std_tiles) = public.default_gap_tiles.get_or_init(|| {
            let g = state
                .setup
                .rule_experiments
                .min_city_gap(Faction::Switzerland);
            let mut seen = crate::bitset::BitSet::new(tile_count);
            let mut out = Vec::new();
            let w = state.map.width;
            let h = state.map.height;
            for city in state.cities.values() {
                let Some(ci) = state.map.index(city.pos) else {
                    continue;
                };
                crate::settlement::for_each_within(w, h, ci, g, |i| {
                    if !seen.get(i) {
                        seen.set(i);
                        let t = &state.map.tiles[i];
                        if t.wonder.is_none()
                            && t.terrain.is_land()
                            && t.terrain.move_cost().is_some()
                        {
                            out.push((state.map.hex_at(i), i));
                        }
                    }
                });
            }
            out.sort_unstable_by_key(|&(hex, _)| hex);
            (g, out)
        });
        if gap == *std_gap {
            std_tiles
                .iter()
                .filter_map(|&(hex, i)| {
                    let tile = &tiles[i];
                    (tile.explored && tile.owner.is_none_or(|owner| owner == me)).then_some(hex)
                })
                .collect::<BTreeSet<Hex>>()
                .into()
        } else {
            let mut seen = crate::bitset::BitSet::new(tile_count);
            let mut hexes = Vec::new();
            let w = state.map.width;
            let h = state.map.height;
            for city in state.cities.values() {
                let Some(ci) = state.map.index(city.pos) else {
                    continue;
                };
                crate::settlement::for_each_within(w, h, ci, gap, |i| {
                    if seen.get(i) {
                        return;
                    }
                    seen.set(i);
                    let tile = &tiles[i];
                    if tile.explored
                        && tile.wonder.is_none()
                        && tile
                            .terrain
                            .is_some_and(|t| t.is_land() && t.move_cost().is_some())
                        && tile.owner.is_none_or(|owner| owner == me)
                    {
                        hexes.push(state.map.hex_at(i));
                    }
                });
            }
            hexes.sort_unstable();
            hexes.into_iter().collect::<BTreeSet<Hex>>().into()
        }
    };
    let is_visible = |h: Hex| state.map.index(h).is_some_and(|i| visible.get(i));

    let units = state
        .units
        .values()
        .filter(|u| state.team_of(u.owner) == team || is_visible(u.pos))
        .map(|u| unit_view(state, me, u, disband_saves, mode, Some(&stockpiles)))
        .collect();

    // Territory of all cities in map order, gathered once per fixed state in `PublicView`.
    let all_territories = (!lightweight).then(|| {
        public.city_territories.get_or_init(|| {
            let mut map: crate::flat_map::FlatMap<CityId, Vec<Hex>> = state
                .cities
                .keys()
                .map(|&id| (id, Vec::with_capacity(8)))
                .collect();
            for (i, t) in state.map.tiles.iter().enumerate() {
                if let Some(cid) = t.city
                    && let Some(v) = map.get_mut(&cid)
                {
                    v.push(state.map.hex_at(i));
                }
            }
            map
        })
    });

    let mut missions = crate::missions::views(state, me, visible);
    let begun = full
        .then(|| crate::missions::with_great_deed(state, me, &missions, visible))
        .flatten();
    let mut deed_builds = Vec::new();
    let mut wonder_mission = missions.iter_mut().find(|m| {
        full && m.player == me
            && !m.cities.is_empty()
            && (crate::missions::Slot {
                chapter: m.chapter,
                route: m.route,
            })
            .mission(player.faction)
            .deeds
            .iter()
            .any(|d| matches!(d, crate::missions::Deed::Wonder(_)))
    });
    let mut roads = None;
    let mut improved = None;
    let mut cities: Vec<CityView> = state
        .cities
        .values()
        .filter(|c| state.map.index(c.pos).is_some_and(|i| tiles[i].explored))
        .map(|c| {
            let vis = is_visible(c.pos);
            let memory = state.map.index(c.pos).and_then(|i| {
                player
                    .tile_memory
                    .get(i)
                    .and_then(Option::as_ref)
                    .and_then(|m| m.city.as_ref())
            });
            let current = CityMemory::from(c);
            let live_pop = vis
                || (team_has_printing_press
                    && !c.owner.is_barbarian()
                    && knows(state, team, state.team_of(c.owner)));
            let observation = if vis {
                current
            } else {
                // Walls are public through the fog, like the owner and name: a remembered
                // city shows the Walls it has now (their damage stays as last seen).
                let mut seen = CityMemory::with_public_identity(&current, memory);
                seen.walls = current.walls;
                seen.walls_level = current.walls_level;
                seen.walls_upgrades = current.walls_upgrades;
                seen.citadel = current.citadel;
                seen.star_fort = current.star_fort;
                seen.constantinople_walls = current.constantinople_walls;
                if !seen.walls {
                    seen.walls_damage = current.walls_damage;
                } else if memory.is_none_or(|old| !old.walls) {
                    seen.walls_damage = 0;
                }
                // Rebuilt Walls are public too: a remembered breach ends with them.
                if current.walls_breached_by.is_none() {
                    seen.walls_breached_by = None;
                }
                // Printing Press keeps city population current through fog for met empires.
                // Overlay before `CityView::observed` so fogged city strength matches.
                if live_pop {
                    seen.population = current.population;
                }
                seen
            };
            let city_detail_view = if vis && c.owner == me {
                if let Some(forecasts) = forecasts.as_mut() {
                    Some(city_detail(
                        wonder_mission.as_deref_mut(),
                        begun.as_ref().map(|(_, s)| (s, &mut deed_builds)),
                        state,
                        c,
                        all_territories
                            .and_then(|m| m.get(&c.id))
                            .cloned()
                            .unwrap_or_default(),
                        forecasts.production_costs.remove(&c.id),
                        forecasts.stalls.remove(&c.id),
                        military_units,
                        gold_per_turn,
                        corridor_in.get(&c.id).copied().unwrap_or(0),
                        corridor_out.get(&c.id).copied().unwrap_or(0),
                        food.get(&c.id).copied().unwrap_or_default(),
                        supplies.remove(&c.id),
                        detail,
                        &stockpiles,
                        cache.as_deref_mut().expect("city detail needs cache"),
                        (mode == BuildMode::Full).then_some(&mut roads),
                        &mut improved,
                    ))
                } else if tactical {
                    Some(tactical_city_detail(state, c))
                } else {
                    None
                }
            } else {
                None
            };
            let mut observed = CityView::observed(
                &observation,
                c.pos,
                vis,
                city_detail_view,
                state.player(c.owner).faction,
                state.setup.rule_experiments,
                state.era_of(c.owner),
            );
            observed.population_known = live_pop;
            observed.walls_breached = observation
                .walls_breached_by
                .is_some_and(|by| state.team_of(by) == team);
            observed.occupation_lock = (vis || c.owner == me)
                .then(|| crate::rules::occupation::entering_lock(state, me, c))
                .flatten();
            observed.greece_captive_tech =
                crate::rules::battle::greece_captive_available(state, c.id, me);
            observed.greece_captive_at_risk = c.owner == me
                && state.player(me).faction == Faction::Athens
                && state.players.iter().any(|r| {
                    r.alive && crate::rules::battle::greece_captive_available(state, c.id, r.id)
                });
            add_city_facts(state, me, c, vis, &mut observed);
            observed
        })
        .collect();
    cities.sort_by_key(|c| c.id);
    let byzantine_capitals = crate::buy_city::capital_views(state, me, &cities);

    let (Some(income), Some(forecasts)) = (income, forecasts) else {
        return PlayerView {
            rule_experiments: state.setup.rule_experiments,
            ai_alliances: !state.setup.ai_alliance_pairs().is_empty(),
            diplomacy: crate::diplomacy::tactical_view(state).into(),
            turn: state.turn,
            turn_limit: state.setup.turn_limit,
            me,
            team,
            observer: false,
            width: state.map.width,
            height: state.map.height,
            tiles,
            units,
            cities: cities.into(),
            failed_city_sites: Default::default(),
            provinces: Default::default(),
            city_gap_blocked,
            observed_threats: Vec::new(),
            barbarian_camps: Vec::new(),
            players: public.players.clone(),
            economy: EconomyView {
                gold: if tactical { player.gold } else { 0 },
                ..Default::default()
            }
            .into(),
            stockpiles: Shared::default(),
            stock_plan: None,
            market: Shared::default(),
            industry: None,
            research: ResearchView {
                known: player.techs.iter().copied().collect(),
                ..Default::default()
            }
            .into(),
            army_breakdown: Vec::new(),
            world_age: state.world_age,
            development: None,
            faction_goal: None,
            missions: Vec::new(),
            mission_choice: None,
            actions: Default::default(),
            deed_preview: None,
            courier_halls: public.courier_halls.clone(),
            imperial_diwans: public.imperial_diwans.clone(),
            colonias: public.colonias.clone(),
            royal_tombs: public.royal_tombs.clone(),
            tomb_sites: public.tomb_sites.clone(),
            aircraft: aircraft_views(state, team),
            air_sightings: Vec::new(),
            air_contacts: Vec::new(),
            city_buys: Vec::new(),
            cities_bought: 0,
            hire: None,
            byzantine_capitals,
            caravans: Vec::new(),
            scholars: Vec::new(),
            great_works: Vec::new(),
            standings: Default::default(),
            winner: state.winner,
            finished: state.finished,
            continued_after_victory: state.continued_after_victory,
            ended_early: state.ended_early(),
            history: None,
            replay_terrain: Vec::new(),
            map_expansion,
        };
    };
    let cache = cache.expect("full/decisions view needs cache");

    let PublicView {
        players,
        standings,
        courier_halls,
        imperial_diwans,
        colonias,
        royal_tombs,
        tomb_sites,
        visible_by_team: _,
        traffic,
        diplomacy_shared,
        player_incomes: _,
        wonders: _,
        city_territories: _,
        default_gap_tiles: _,
        trade_roads: _,
    } = public.clone();
    let science = income.science.total;
    let economy = EconomyView {
        gold: player.gold,
        military_purchases: player.military_purchases,
        gold_forecast: if mode == BuildMode::Full {
            economy::GoldForecast::new(state, me, &cities, &income.gold)
        } else {
            None
        },
        gold_per_turn: income.gold,
        science_per_turn: income.science,
        upkeep: income.upkeep,
        upkeep_breakdown: if full {
            economy::upkeep_breakdown(state, me)
        } else {
            Breakdown::default()
        },
        bankruptcy: forecasts.bankruptcy,
    };

    // Stored science carries over when switching, so it counts toward every option.
    let stored = player.science_stored;
    let has_education = player.techs.contains(&TechId::Education);
    let extra_cities = (own_city_count as i32 - 2).max(0);
    // Recursive AI again shows as the current research, at its own flat price.
    let again = player
        .recursive_ai
        .under_way
        .then(|| crate::recursive_ai::cost(state.setup.rule_experiments));
    let current = if again.is_some() {
        Some(TechId::RecursiveAi)
    } else {
        player.researching
    };
    // Prices follow the true roads of the state the turn starts from. The map-only views carry none.
    let no_roads = crate::roads::TradeRoads::default();
    let trade_roads = if lightweight {
        &no_roads
    } else {
        (public.trade_roads).get_or_init(|| crate::roads::TradeRoads::of(given))
    };
    let skipped: Vec<TechId> =
        crate::data::skipped_techs(state.setup.rule_experiments, player.faction).collect();
    // A technology this player has or skips has no price to pay: naming who would make it cheaper
    // would only tell what others learn and when a road closes. It keeps its undiscounted price.
    let teachers_of = |tech: TechId| {
        if player.techs.contains(&tech) || skipped.contains(&tech) {
            Vec::new()
        } else {
            economy::tech_teachers(state, trade_roads, me, tech)
        }
    };
    let current_cost = again.or_else(|| {
        let t = player.researching?;
        let teachers = teachers_of(t).len() as i32;
        Some(economy::tech_cost_total(
            state,
            me,
            t,
            teachers,
            has_education,
            extra_cities,
        ))
    });
    let option = |tech: TechId| {
        let cheaper_from = teachers_of(tech);
        let teachers = cheaper_from.len() as i32;
        let cost = if full {
            economy::tech_cost_from(state, me, tech, teachers)
        } else {
            Breakdown {
                total: economy::tech_cost_total(
                    state,
                    me,
                    tech,
                    teachers,
                    has_education,
                    extra_cities,
                ),
                parts: Vec::new(),
            }
        };
        TechOption {
            tech,
            known_by: economy::tech_known_by(state, me, tech),
            cheaper_from,
            turns: turns_needed(cost.total - stored, science),
            cost,
            era: crate::eras::era_of_tech(tech),
            prerequisites: if full {
                crate::eras::prerequisites(state.setup.rule_experiments, tech).to_vec()
            } else {
                Vec::new()
            },
            missing_prerequisites: crate::eras::missing_prerequisites(
                state.setup.rule_experiments,
                &player.techs,
                tech,
            ),
            foundation_era: crate::eras::foundation_era(tech),
            missing_foundations: crate::eras::missing_foundations(&player.techs, tech),
            researchable: economy::tech_available(state, me, tech),
            income_change: if full {
                crate::research::income_change(state, me, tech)
            } else {
                Vec::new()
            },
            effects: if full {
                crate::research::tech_effects_for(state, me, tech)
            } else {
                Default::default()
            },
        }
    };
    let queue: Vec<TechId> = if player.research_queue.is_empty() {
        current.into_iter().collect()
    } else {
        player.research_queue.clone()
    };
    let catalog: Vec<TechOption> = TechId::ALL.into_iter().map(option).collect();
    let mut schedule = Vec::new();
    if full {
        let mut cumulative = 0;
        let mut previous: Option<i32> = None;
        for tech in &queue {
            let listed = catalog.iter().find(|o| o.tech == *tech);
            let cost = again.unwrap_or_else(|| listed.map_or(0, |o| o.cost.total));
            cumulative += cost;
            // The engine completes one technology per turn, so each arrives at least a turn after
            // the one before it however much Science is stored.
            let turns = turns_needed(cumulative - stored, science)
                .map(|t| previous.map_or(t, |p: i32| t.max(p + 1)));
            previous = turns;
            schedule.push(ScheduleSlot {
                tech: *tech,
                cost,
                turns,
                arrival_turn: turns.map(|t| state.turn + t as u32),
            });
        }
    }
    let era = crate::eras::current_era(&player.techs);
    let era_techs = || crate::eras::era_techs(era).filter(|t| !skipped.contains(t));
    let available: Vec<TechOption> = catalog.iter().filter(|t| t.researchable).cloned().collect();
    let research = ResearchView {
        ocean_open: state.can_cross_ocean(me),
        ocean_tech: state
            .setup
            .rule_experiments
            .colonies
            .then_some(crate::colonies::OCEAN_TECH),
        science_conversion: player.science_conversion,
        era,
        era_name: crate::eras::era_name(era).into(),
        era_total: era_techs().count() as u32,
        era_known: era_techs().filter(|t| player.techs.contains(t)).count() as u32,
        era_firsts: state.era_firsts.iter().map(|(e, p)| (*e, *p)).collect(),
        schedule,
        current,
        queue,
        progress: stored,
        cost: current_cost,
        turns_left: current_cost.and_then(|cost| turns_needed(cost - stored, science)),
        known: player.techs.iter().copied().collect(),
        skipped: skipped.clone(),
        again: crate::recursive_ai::view(
            state,
            me,
            turns_needed(
                crate::recursive_ai::cost(state.setup.rule_experiments) - stored,
                science,
            ),
        ),
        goal: player.research_goal,
        catalog,
        unlocks: crate::research::tech_unlocks_for(state, me, full, cache),
        available,
    };

    let known_cities: BTreeSet<CityId> = cities.iter().map(|c| c.id).collect();
    // The map-only view returned above; every other view carries the city prices.
    let city_buys = crate::buy_city::buy_views(state, me, &known_cities);
    let diplomacy = crate::diplomacy::view_detail_with_public(
        given,
        state,
        me,
        full,
        Some(diplomacy_shared.get_or_init(|| crate::diplomacy::PublicDiplomacy::new(state))),
        Some(visible),
    );
    let caravans = if full && state.map.has_roads() {
        traffic
            .get_or_init(|| {
                let trades = crate::caravans::trades(me, food_legs);
                let sight = crate::roads::CommercialSight::with_visible(state, me, visible.clone());
                let corridors = industry_view
                    .as_ref()
                    .map_or(&[][..], |iv| iv.active_corridors.as_slice());
                let own = crate::caravans::caravans(
                    state,
                    me,
                    &sight,
                    &food,
                    &trades,
                    &sent,
                    corridors,
                    &known_cities,
                );
                crate::caravans::Traffic::new(given, visible_map, me, own)
            })
            .visible(me, |i| visible.get(i))
    } else {
        Vec::new()
    };
    let scholars = (player.researching.filter(|_| full && again.is_none()))
        .map(|tech| {
            let from = teachers_of(tech);
            if from.is_empty() {
                return Vec::new();
            }
            let percent = economy::diffusion_percent(from.len() as i32, has_education);
            let sight = crate::roads::CommercialSight::with_visible(given, me, visible.clone());
            let cities = (cities.iter())
                .filter_map(|c| {
                    let tile = given.map.index(c.pos)?;
                    let works = if c.owner == me {
                        (given.cities.get(&c.id)).is_some_and(|c| sight.endpoint(given, c, tile))
                    } else {
                        !c.razing
                    };
                    works.then_some(crate::caravans::KnownCity {
                        owner: c.owner,
                        tile,
                        is_capital: c.is_capital,
                    })
                })
                .collect();
            // Nobody is told whom an unmet empire is at War with.
            let unmet = |p: PlayerId| {
                let other = given.team_of(p);
                !p.is_barbarian() && other != team && !knows(given, team, other)
            };
            let theirs = (given.map.tiles.iter().enumerate())
                .filter(|(_, t)| t.owner.is_some_and(unmet))
                .map(|(i, _)| i);
            let guarded = (given.units.values())
                .filter(|u| crate::rules::is_military(u.kind) && unmet(u.owner))
                .filter_map(|u| given.map.index(u.pos).filter(|&i| visible.get(i)));
            let known = crate::caravans::Known {
                cities,
                unsure: theirs.chain(guarded).collect(),
            };
            let sees = |i| visible.get(i);
            crate::caravans::scholars(given, me, &sight, &known, &from, percent, sees)
        })
        .unwrap_or_default();
    PlayerView {
        rule_experiments: state.setup.rule_experiments,
        ai_alliances: !state.setup.ai_alliance_pairs().is_empty(),
        diplomacy: diplomacy.into(),
        turn: state.turn,
        turn_limit: state.setup.turn_limit,
        me,
        team,
        observer: false,
        width: state.map.width,
        height: state.map.height,
        tiles,
        units,
        cities: cities.into(),
        failed_city_sites: player.failed_city_sites.clone(),
        provinces: crate::provinces::view(state, me),
        city_gap_blocked,
        observed_threats: visibility::threat_observations(state, me, visible),
        barbarian_camps: state
            .barbarians
            .as_ref()
            .and_then(|b| b.known.get(&team))
            .into_iter()
            .flatten()
            .map(|&pos| BarbarianCampView {
                pos,
                visible: is_visible(pos),
            })
            .collect(),
        players,
        economy: economy.into(),
        market: if lightweight {
            Shared::default()
        } else {
            crate::market::views(state, me).into()
        },
        stockpiles: stockpiles.into(),
        stock_plan,
        industry: industry_view,
        research: research.into(),
        army_breakdown: if full {
            crate::army::breakdown(state, me)
        } else {
            Vec::new()
        },
        world_age: state.world_age,
        development: Some(crate::projects::development_forecast_cached(
            state, me, cache,
        )),
        faction_goal: crate::goals::view(state, me),
        mission_choice: crate::missions::chapter_to_choose(player, &missions),
        missions,
        actions: crate::rules::actions::view(state, me),
        deed_preview: begun.map(|(slot, begun)| {
            Box::new(crate::missions::DeedPreview {
                chapter: slot.chapter,
                route: slot.route,
                actions: crate::rules::actions::view(&begun, me),
                builds: deed_builds,
            })
        }),
        courier_halls,
        imperial_diwans,
        colonias,
        royal_tombs,
        tomb_sites,
        caravans,
        scholars,
        aircraft: aircraft_views(state, team),
        air_sightings: state
            .aircraft
            .iter()
            .filter_map(|a| {
                let city = state.cities.get(&a.city)?;
                (state.team_of(city.owner) != team && is_visible(city.pos)).then_some(AirSighting {
                    owner: city.owner,
                    kind: a.kind,
                    city: a.city,
                })
            })
            .collect(),
        air_contacts: state.air_contacts.get(&me).cloned().unwrap_or_default(),
        city_buys,
        cities_bought: player.cities_bought,
        hire: if lightweight {
            None
        } else {
            crate::hire::view(state, me, visible).map(|mut hire| {
                let soldier = ProductionItem::Unit {
                    unit: UnitKind::Spearman,
                };
                hire.upkeep = full
                    .then(|| unit_upkeep_preview(state, me, soldier, military_units, gold_per_turn))
                    .flatten();
                hire
            })
        },
        byzantine_capitals,
        great_works: crate::projects::great_work_views(state, me),
        standings,
        winner: state.winner,
        finished: state.finished,
        continued_after_victory: state.continued_after_victory,
        ended_early: state.ended_early(),
        history: match (full, state.finished) {
            (false, _) => None,
            (true, true) => Some(state.history.clone()),
            (true, false) if state.history.is_empty() => None,
            (true, false) => Some(
                state
                    .history
                    .during_play(|p| knows(state, team, state.team_of(p))),
            ),
        },
        replay_terrain: if state.finished && full {
            state.map.tiles.iter().map(|t| t.terrain).collect()
        } else {
            Vec::new()
        },
        map_expansion,
    }
}

/// Whether `team` knows who `other` is: they have met, or share a War, an Alliance or a truce (the
/// client's `unmet_team`, reversed).
fn knows(state: &GameState, team: TeamId, other: TeamId) -> bool {
    use crate::diplomacy::RelationState;
    state.diplomacy.as_ref().is_none_or(|d| {
        d.met(team, other)
            || d.relation(team, other).is_some_and(|r| {
                matches!(r.state, RelationState::War | RelationState::Alliance)
                    || r.guarantee_until > 0
            })
    })
}

/// The facts about a city that the player's view and the observer's both show, `visible` or
/// remembered: its Great Works, who founded it, the Walls and wonder it is building, and what
/// Switzerland loses from its treasury if the city falls.
fn add_city_facts(
    state: &GameState,
    me: PlayerId,
    c: &City,
    visible: bool,
    observed: &mut CityView,
) {
    observed.great_works = c
        .buildings
        .iter()
        .copied()
        .filter(|building| data::is_great_work(*building))
        .collect();
    observed.original_capital = c.original_capital;
    observed.original_capital_of = observed.original_capital.then_some(c.founder);
    observed.founder = Some(c.founder);
    observed.occupied_from = c
        .occupied_from
        .filter(|_| crate::limited_wars::is_occupied(state, c));
    let legal = crate::limited_wars::legal_owner(state, c);
    if c.owner == me && observed.occupied_from.is_some() && crate::missions::can_burn(state, c) {
        let player = state.player(me);
        observed.raze_progress = crate::missions::Slot::all().find_map(|slot| {
            let r = player.missions.get(&slot.key())?;
            if !r.active
                || !slot
                    .mission(player.faction)
                    .deeds
                    .iter()
                    .any(|d| matches!(d, crate::missions::Deed::Raze(_)))
            {
                return None;
            }
            let pending = r.fires.get(&c.id).copied().unwrap_or_default();
            Some((pending, pending.saturating_add(c.population as u32)))
        });
    }
    observed.last_city = !(state.cities.values())
        .any(|o| o.id != c.id && crate::limited_wars::legal_owner(state, o) == legal);
    observed.freed_for = crate::rules::occupation::freed_for(state, c, me);
    // Freeing a city takes no prize.
    observed.greece_captive_tech &= observed.freed_for.is_none();
    observed.walls_building = (!observed.walls && observed.walls_hp > 0)
        || matches!(
            c.producing,
            Some(ProductionItem::Building {
                building: BuildingKind::Walls | BuildingKind::UpgradeWalls
            })
        );
    observed.constantinople_walls = c.has_constantinople_walls();
    observed.constantinople_walls_stage = constantinople_walls_stage(state, c);
    if let Some(ProductionItem::Wonder { building, tile }) = c.producing {
        let cost = economy::city_production_cost(state, c, c.producing.unwrap()).max(1);
        let progress =
            ((c.production_stored.max(0) as i64 * 1000) / cost as i64).clamp(0, 1000) as u16;
        observed.construction = Some(ConstructionView {
            building,
            tile,
            stage: if progress >= 750 {
                3
            } else if progress >= 400 {
                2
            } else if progress >= 100 {
                1
            } else {
                0
            },
            progress,
        });
    }
    if visible
        && observed.freed_for.is_none()
        && !crate::limited_wars::is_occupied(state, c)
        && state.player(c.owner).faction == Faction::Switzerland
    {
        observed.capture_bounty = Some(crate::economy::swiss_capture_bounty(state, c));
    }
}

/// What `target` sees, for someone who only watches: an eliminated player, or whoever watches AI empires.
pub fn watched_view(state: &GameState, target: PlayerId) -> PlayerView {
    watched_view_with(state, target, &public_view(state))
}

/// Every view for a watcher comes through here. Whoever only watches researches nothing, so no scholar comes.
fn watched_view_with(state: &GameState, target: PlayerId, public: &PublicView) -> PlayerView {
    let mut view = player_view_with(state, target, public);
    view.scholars.clear();
    // Starting a mission and choosing a way out are private planning previews.
    view.deed_preview = None;
    for unit in view.units.iter_mut() {
        unit.exit_path = None;
    }
    view
}

/// Omniscient view for AI-vs-AI observer mode (anchored on seat 0).
pub fn observer_view(state: &GameState) -> PlayerView {
    observer_view_for(state, PlayerId(0))
}

/// Omniscient view for observer mode anchored on `perspective`: every tile explored and visible,
/// all units, camps, aircraft and cities (with each city's owner detail), and every empire marked
/// as met. `view.me` and `view.team` stay bound to `perspective` so an eliminated non-zero seat
/// keeps its own identity instead of looking like seat 0.
pub fn observer_view_for(state: &GameState, perspective: PlayerId) -> PlayerView {
    let public = public_view(state);
    let mut view = watched_view_with(state, perspective, &public);
    if let Some(traffic) = public.traffic.get() {
        view.caravans = traffic.visible(perspective, |_| true);
    }
    if !state.finished && !state.history.is_empty() {
        view.history = Some(state.history.during_play(|_| true));
    }
    let tiles: Vec<TileView> = state
        .map
        .tiles
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let hex = state.map.hex_at(i);
            let blocked = t
                .owner
                .is_some_and(|owner| crate::resources::tile_occupied_by_enemy(state, owner, hex));
            TileView {
                explored: true,
                visible: true,
                terrain: Some(t.terrain),
                ruin: t.ruin,
                wonder: t.wonder,
                landmark: t.landmark,
                wonder_found: t.wonder.is_some() && state.wonders_discovered.contains(&hex),
                owner: t.owner,
                resource: t.resource,
                ground: crate::resources::ground(t),
                emptied: t.emptied,
                improvement: improvement_view(
                    state,
                    t.owner.unwrap_or(perspective),
                    t,
                    Some((t.improved, t.terrain_improvement, t.pillaged)),
                    (!blocked).then_some(hex),
                ),
                road: t.road,
                river: t.river,
                blocked,
            }
        })
        .collect();
    view.tiles = tiles.into();

    view.units = state
        .units
        .values()
        .map(|u| unit_view(state, u.owner, u, None, BuildMode::Full, None))
        .collect();
    view.barbarian_camps = state
        .barbarians
        .as_ref()
        .map(|b| {
            b.camps
                .iter()
                .map(|c| BarbarianCampView {
                    pos: c.pos,
                    visible: true,
                })
                .collect()
        })
        .unwrap_or_default();

    let mut territory: BTreeMap<CityId, Vec<Hex>> = BTreeMap::new();
    for (i, t) in state.map.tiles.iter().enumerate() {
        if let Some(cid) = t.city {
            territory.entry(cid).or_default().push(state.map.hex_at(i));
        }
    }
    let snapshot = crate::rules::cities::city_snapshot(state);
    let mut owner_ctx = BTreeMap::new();
    let mut improved = None;
    let mut cities: Vec<CityView> = state
        .cities
        .values()
        .map(|c| {
            let (gold_per_turn, forecasts, stockpiles, cache, roads, supplies) =
                owner_ctx.entry(c.owner).or_insert_with(|| {
                    let income = economy::player_income(state, c.owner);
                    let net = crate::food::net_changes(snapshot.food.clone());
                    let forecasts = forecast::forecast_cities(state, c.owner, &income, &net);
                    let mut cache = crate::yields_cache::ViewCache::default();
                    cache.begin(state);
                    let stockpiles = crate::stockpile::views(state, c.owner);
                    let sent = crate::industry::seen_supply(state, c.owner);
                    let supplies =
                        crate::capital_supply::views(state, c.owner, &sent, &snapshot.food);
                    (
                        income.gold.total,
                        forecasts,
                        stockpiles,
                        cache,
                        None,
                        supplies,
                    )
                });
            let military_units = forecasts.military_units;
            let observation = CityMemory::from(c);
            let mut observed = CityView::observed(
                &observation,
                c.pos,
                true,
                Some(city_detail(
                    None,
                    None,
                    state,
                    c,
                    territory.remove(&c.id).unwrap_or_default(),
                    forecasts.production_costs.remove(&c.id),
                    forecasts.stalls.remove(&c.id),
                    military_units,
                    *gold_per_turn,
                    snapshot.corridor_in.get(&c.id).copied().unwrap_or(0),
                    snapshot.corridor_out.get(&c.id).copied().unwrap_or(0),
                    snapshot.food.get(&c.id).copied().unwrap_or_default(),
                    supplies.remove(&c.id),
                    ViewDetail::Full,
                    stockpiles,
                    cache,
                    Some(roads),
                    &mut improved,
                )),
                state.player(c.owner).faction,
                state.setup.rule_experiments,
                state.era_of(c.owner),
            );
            observed.walls_breached = c.walls_breached_by.is_some();
            add_city_facts(state, perspective, c, true, &mut observed);
            observed
        })
        .collect();
    cities.sort_by_key(|c| c.id);
    view.byzantine_capitals = crate::buy_city::capital_views(state, perspective, &cities);
    view.cities = cities.into();

    let teams: BTreeSet<TeamId> = state.players.iter().map(|p| p.team).collect();
    view.aircraft = teams
        .iter()
        .flat_map(|&team| aircraft_views(state, team))
        .collect();
    view.air_sightings = Vec::new();
    let mut diplomacy = (*view.diplomacy).clone();
    diplomacy.met = teams.into_iter().filter(|&t| t != view.team).collect();
    view.diplomacy = diplomacy.into();
    let mut market = (*view.market).clone();
    crate::market::name_every_trader(state, &mut market);
    view.market = market.into();
    view.observer = true;
    view
}

fn unit_view(
    state: &GameState,
    me: PlayerId,
    u: &Unit,
    // The viewer's saving for disbanding one upkeep-paying unit; None leaves it off the view.
    disband_saves: Option<i32>,
    mode: BuildMode,
    // The owner's `PlayerView::stockpiles`, when worked out.
    stockpiles: Option<&[crate::stockpile::StockpileView]>,
) -> UnitView {
    let full = mode.full();
    let map_only = mode == BuildMode::Map;
    let needs_upgrades = !map_only;
    let stats = state.unit_stats_of(u);
    let own = u.owner == me;
    // The upgrade this unit takes: the most advanced researched form the stockpiles can pay for.
    let plan = (own && needs_upgrades)
        .then(|| crate::rules::units::supplied_upgrade_plan(state, u.owner, u))
        .flatten();
    // No form can be paid for: the panel names the next one up and what it lacks.
    let plan = match plan {
        Some(p) if full && !crate::rules::units::has_materials(state, u.owner, u.kind, p.0) => {
            crate::rules::units::next_upgrade_step(state, u.owner, u.kind)
        }
        plan => plan,
    };
    let upgrade_supply_blocker = plan.as_ref().and_then(|plan| {
        if full {
            crate::stockpile::upgrade_shortage::<String>(state, u.owner, u.kind, plan.0, stockpiles)
        } else {
            (!crate::rules::units::has_materials(state, u.owner, u.kind, plan.0)).then(String::new)
        }
    });
    let upgrade_cost = if own && needs_upgrades {
        plan.as_ref().and_then(|(_, _, price)| {
            if upgrade_supply_blocker.is_some() || state.player(u.owner).gold < price.total {
                return None;
            }
            let in_upgrade_spot =
                crate::rules::units::upgrade_location_blocker(state, u.owner, u.pos).is_none();
            in_upgrade_spot.then_some(price.total)
        })
    } else {
        None
    };
    UnitView {
        id: u.id,
        owner: u.owner,
        kind: u.kind,
        pos: u.pos,
        hp: u.hp,
        moves_left: u.moves_left,
        max_moves: state.unit_moves_of(u),
        goto: if own { u.goto } else { None },
        path: if own { u.path.clone() } else { Vec::new() },
        exit_path: None,
        path_stop_on_block: own && u.path_stop_on_block,
        automation: if own { u.automation } else { None },
        standing_order: if own { u.standing_order } else { None },
        needs_orders: own && u.needs_orders,
        attack_target: if own { u.attack_target } else { None },
        fortify: u.fortify,
        created_turn: own.then_some(u.created_turn),
        strength: stats.strength,
        ranged: stats.ranged,
        range: stats.range,
        military: stats.military,
        handicap: crate::handicap::of(state, u.owner).strength,
        level: crate::rules::promotion::level_for_rules(
            state.setup.rule_experiments.faction_rules_off,
            state.player(u.owner).faction,
            u.xp,
        ),
        xp: (own && stats.military).then_some(u.xp),
        xp_next: if own && stats.military {
            crate::rules::promotion::next_level_xp_for_rules(
                state.setup.rule_experiments.faction_rules_off,
                state.player(u.owner).faction,
                u.xp,
            )
        } else {
            None
        },
        promotions: u.promotions.clone(),
        name: if full { u.name.clone() } else { None },
        record: (full && own && !u.record.is_empty()).then(|| u.record.clone()),
        promotion_choices: if own && needs_upgrades {
            crate::rules::promotion::next_choices_for_rules(
                state.setup.rule_experiments.faction_rules_off,
                state.player(u.owner).faction,
                u.kind,
                u.xp,
                &u.promotions,
            )
        } else {
            None
        },
        // Public facts (the city's previous owner and the war), so every unit in the view carries
        // it; `player_view` clears it on a unit seen only by its attack, off the viewer's sight.
        occupation_lock: crate::rules::occupation::lock(state, u).map(|(_, from)| from),
        sight: own
            .then(|| data::UNIT_SIGHT + data::sight_bonus(state.map.get(u.pos).map(|t| t.terrain))),
        resting_heal: (full && own).then(|| crate::rules::units::resting_heal(state, u).into()),
        disband_saves: own
            .then(|| disband_saves.map(|g| if data::pays_upkeep(u.kind) { g } else { 0 }))
            .flatten(),
        pillage: (own && !map_only)
            .then(|| crate::rules::units::pillage_preview(state, me, u))
            .flatten(),
        upgrade_cost,
        upgrade_to: plan.as_ref().map(|plan| plan.0),
        upgrade_steps: if full {
            plan.as_ref().map(|plan| plan.1.clone()).unwrap_or_default()
        } else {
            Vec::new()
        },
        upgrade_breakdown: plan.as_ref().map(|plan| plan.2.clone().into()),
        upgrade_need: plan.as_ref().and_then(|plan| {
            crate::resources::unit_upgrade_need_to_in(state.setup.rule_experiments, u, plan.0)
        }),
        upgrade_supply_needs: plan.as_ref().map_or_else(Vec::new, |plan| {
            crate::industry::upgrade_costs(state.setup.rule_experiments, u.kind, plan.0)
        }),
        upgrade_held_back: (full && own)
            .then(|| {
                // Held back is about an upgrade that can go ahead; a blocked one has its own reason.
                if upgrade_supply_blocker.is_some() {
                    return None;
                }
                crate::rules::units::upgrade_held_back(
                    state,
                    u.owner,
                    u,
                    plan.as_ref().map(|p| p.0),
                    stockpiles,
                )
            })
            .flatten(),
        upgrade_full_plan: (full && own)
            .then(|| {
                let planned_to = plan.as_ref()?.0;
                let (to, steps, breakdown) =
                    crate::rules::units::upgrade_plan(state, u.owner, u.kind)?;
                (to != planned_to).then(|| UpgradeFullPlan {
                    to,
                    steps,
                    breakdown: breakdown.into(),
                })
            })
            .flatten(),

        upgrade_supply_blocker,
        siege: u.siege,
        siege_offer: (own
            && !map_only
            && data::can_have_siege(u.kind)
            && !u.siege
            && data::siege_tier(&state.player(u.owner).techs) > 0)
            .then(|| {
                let gold = state.player(u.owner).gold;
                let blocker = worded(
                    full,
                    || {
                        crate::rules::siege::check_reason::<String>(
                            state, u.owner, u.id, gold, stockpiles,
                        )
                        .err()
                    },
                    || {
                        crate::rules::siege::check_reason::<economy::Blocked>(
                            state, u.owner, u.id, gold, stockpiles,
                        )
                        .err()
                    },
                );
                let waits_for_gold = blocker.is_some()
                    && crate::rules::siege::check_reason::<economy::Blocked>(
                        state,
                        u.owner,
                        u.id,
                        i32::MAX,
                        stockpiles,
                    )
                    .is_ok();
                SiegeOffer {
                    price: crate::rules::siege::price(state, u.owner, u.kind),
                    waits_for_gold,
                    blocker,
                }
                .into()
            }),
    }
}

/// The upkeep effect of one more build of `item` now, given `military_units` (the player's
/// current upkeep-paying land unit count, including anything the core forecast has completing this
/// turn) and the player's actual current `gold_per_turn`. None for civilians, buildings and
/// projects, which have no upkeep.
fn unit_upkeep_preview(
    state: &GameState,
    owner: PlayerId,
    item: ProductionItem,
    military_units: i32,
    gold_per_turn: i32,
) -> Option<UpkeepPreview> {
    let ProductionItem::Unit { unit } = item else {
        return None;
    };
    if !data::pays_upkeep(unit) {
        return None;
    }
    let before = economy::upkeep_breakdown_with_military(state, owner, military_units).total;
    let units = economy::units_made(
        &state.setup.rule_experiments,
        state.player(owner).faction,
        item,
    );
    let after = economy::upkeep_breakdown_with_military(state, owner, military_units + units).total;
    let delta = after - before;
    Some(UpkeepPreview {
        free: delta == 0,
        free_slots_left: (data::FREE_MILITARY_UNITS - military_units).max(0),
        // What the whole build adds: two Conscripts can be one free unit and one paid one.
        rate: if units > 1 {
            delta
        } else {
            data::military_upkeep_rules(
                state.setup.rule_experiments.faction_rules_off,
                state.player(owner).faction,
            )
        },
        gold_per_turn_after: gold_per_turn - delta,
    })
}

/// A block's wording in a full view; in a decision view only that it is blocked (empty text):
/// the AI reads whether these are set, never their words.
fn worded(
    full: bool,
    words: impl FnOnce() -> Option<String>,
    blocked: impl FnOnce() -> Option<economy::Blocked>,
) -> Option<String> {
    if full {
        words()
    } else {
        blocked().map(|_| String::new())
    }
}

/// What each building this city hasn't got would change here (`ProductionOption::gain`). Left out, so
/// that the listed yields stand: a building whose lower tier is missing, since the two would be
/// counted together, and every building that makes yields in a city that doesn't pay its owner
/// (no idle baseline), is being razed, is held by an occupation, or gives its yields to the Royal Tomb.
fn building_gains(
    state: &GameState,
    c: &City,
    cached: &mut crate::yields_cache::CityCache,
    corrupt: Option<&economy::CorruptCity>,
    road_food: crate::food::Flow,
    roads: &mut Option<crate::food::RoadForecast>,
    idle: Option<Yields>,
) -> Vec<(BuildingKind, economy::BuildingGain)> {
    let owner = state.player(c.owner);
    let mut gains = Vec::new();
    if let Some(walls) = economy::new_walls(state, c) {
        let gain = economy::BuildingGain {
            new_walls: Some(walls),
            ..Default::default()
        };
        gains.push((BuildingKind::Walls, gain));
    }
    if let Some(walls) = economy::walls_gain(c) {
        let gain = economy::BuildingGain {
            walls: Some(walls),
            ..Default::default()
        };
        gains.push((BuildingKind::UpgradeWalls, gain));
    }
    let Some(idle) = idle else { return gains };
    let rules = state.setup.rule_experiments;
    let own = |total| economy::before_conversion(owner, total);
    for building in BuildingKind::ALL {
        let item = ProductionItem::Building { building };
        if matches!(building, BuildingKind::Walls | BuildingKind::UpgradeWalls)
            || c.buildings.has_building(building)
            || crate::landmarks::is_landmark(building)
            || data::is_great_work(building)
            || data::building_predecessor(building).is_some_and(|b| !c.buildings.has_building(b))
            || data::item_requires_for_rules(rules, item).is_some_and(|t| !owner.techs.contains(&t))
        {
            continue;
        }
        let mut gain = match corrupt {
            Some(city) => city.building(building),
            None => economy::BuildingGain {
                total: own(cached.yields(state, c, Some(building), true).total) - idle,
                ..Default::default()
            },
        };
        let mut shares = road_food.shares;
        if building == BuildingKind::Roadworks {
            let forecast =
                roads.get_or_insert_with(|| crate::food::RoadForecast::new(state, c.owner));
            let opens_silk_road =
                owner.faction == Faction::Mongols && !economy::silk_road(state, c);
            forecast.with_roadworks(c.id, gain.total.food, |roaded| {
                shares |= roaded.shares;
                gain.road_food = roaded.food;
                if opens_silk_road {
                    let mut built = c.clone();
                    economy::install_building(&mut built, building);
                    let after = economy::city_yields_mode_with_wonders(
                        roaded.state,
                        &built,
                        None,
                        None,
                        cached.squatted(),
                        Some(&cached.wonders(state)),
                        true,
                    );
                    let total = own(after.total) - idle;
                    if total != gain.total {
                        gain.silk_road = (total - gain.total).gold;
                        gain.total = total;
                        gain.after = Some(after);
                    }
                }
            });
        }
        gain.shares_food = shares;
        gains.push((building, gain));
    }
    gains
}

#[allow(clippy::too_many_arguments)]
fn city_detail(
    mission: Option<&mut crate::missions::MissionView>,
    // The state with the great deed's mission begun, and where its landmark's choices go.
    begun: Option<(&GameState, &mut Vec<crate::missions::DeedBuild>)>,
    state: &GameState,
    c: &City,
    territory: Vec<Hex>,
    production_cost: Option<i32>,
    production_stall: Option<ProductionStall>,
    military_units: i32,
    gold_per_turn: i32,
    corridor_in: i32,
    corridor_out: i32,
    road_food: crate::food::Flow,
    supply: Option<crate::capital_supply::SupplyView>,
    detail: ViewDetail,
    stockpiles: &[crate::stockpile::StockpileView],
    cache: &mut crate::yields_cache::ViewCache,
    // None leaves out what buildings and improvements would change.
    roads: Option<&mut Option<crate::food::RoadForecast>>,
    improved: &mut Option<GameState>,
) -> CityDetail {
    let shared_food = road_food.net();
    // `corridor_out` counts what the city sends to the capital; the yields below take it off already.
    let supplied = supply.as_ref().map_or(0, |s| s.production());
    let corridor_lent = corridor_out + supplied;
    let production_cost = if matches!(c.producing, Some(ProductionItem::Project { .. })) {
        None
    } else {
        production_cost
    };
    // Builds change only the build-dependent lines (focus, Germany's industry projects, the
    // Nile): derive every preview from the build-independent base.
    let full = detail == ViewDetail::Full;
    let mut cached = cache.take(state, c);
    let base = cached.base(state, c, full);
    // In decision views (`!full`), `city_yields_for_item` has no per-item label strings and
    // depends on `item` only through: None, Project variant (4), or non-Project auto_focus (3).
    // Only `CityDetail::yields.worked` is read by AI; cached preview slots omit `worked` when
    // `!full` so cloning previews into `ProductionOption`s does zero heap allocations.
    let slot_of = |item: Option<ProductionItem>| match item {
        None => 0,
        // Only the governor's own pick is boosted, so nothing else shares its yields.
        _ if crate::provinces::boosted(c, item) => 8,
        Some(ProductionItem::Project { project }) => match project {
            IndustryProject::Gold => 1,
            IndustryProject::Science => 2,
            IndustryProject::Food => 3,
            IndustryProject::Grow => 4,
        },
        Some(_) => match economy::auto_focus(c, item) {
            crate::types::CityFocus::Balanced => 5,
            crate::types::CityFocus::Growth => 6,
            crate::types::CityFocus::Production => 7,
        },
    };
    let mut yields =
        economy::city_yields_for_item_with_export(state, c, c.producing, &base, full, corridor_out);
    let pays = c.resistance == 0 && !crate::limited_wars::is_occupied(state, c);
    let corrupt = (full && pays)
        .then(|| {
            let inputs = || (cached.wonders(state), cached.squatted().to_vec());
            let shares = road_food.shares;
            let idle = economy::city_yields_for_item(state, c, None, &base, false).total;
            economy::CorruptCity::new(state, c, inputs, corridor_out, &yields, idle, shares)
        })
        .flatten();
    // Only the player gets road forecasts. A brain also gets labels, but keeps its local option yields.
    let preview_export = if roads.is_some() {
        corridor_out
    } else {
        -supplied
    };
    let owner = state.player(c.owner);
    let idle = (full
        && roads.is_some()
        && pays
        && !c.razing
        && !owner.tomb_work
        && crate::rules::occupation::city_freeze(state, c).is_none())
    .then(|| economy::before_conversion(owner, cached.yields(state, c, None, true).total));
    let gains = if let Some(roads) = roads.filter(|_| full) {
        let corrupt = corrupt.as_ref();
        building_gains(state, c, &mut cached, corrupt, road_food, roads, idle)
    } else {
        Vec::new()
    };
    let mut wonders = None;
    let mut improvement_gain = |tile, improvement| {
        let before = idle?;
        // One scratch state per view. Completing the actual tile accounts for repairs
        // and for a resource improvement replacing an existing terrain improvement.
        let built = improved.get_or_insert_with(|| state.clone());
        crate::improvements::complete_kind(built, tile, improvement);
        let after = economy::city_totals_squatted_with_wonders(
            built,
            c,
            None,
            None,
            cached.squatted(),
            Some(wonders.get_or_insert_with(|| cached.wonders(state))),
        );
        *built.map.get_mut(tile)? = state.map.get(tile)?.clone();
        Some(Box::new(economy::BuildingGain {
            total: economy::before_conversion(owner, after) - before,
            shares_food: road_food.shares,
            ..Default::default()
        }))
    };
    let gain_of = |item: ProductionItem| match item {
        ProductionItem::Building { building } => {
            let found = gains.iter().find(|(b, _)| *b == building);
            found.map(|(_, gain)| Box::new(gain.clone()))
        }
        _ => None,
    };
    let apply_food = |y: &mut economy::CityYields, item: Option<ProductionItem>| {
        // A switch away from Grow must not turn imports into build progress.
        if item.is_some_and(|i| {
            crate::rules::cities::egypt_building(state, c, i)
                && economy::production_check::<economy::Blocked>(state, c, i, false).is_none()
        }) {
            return;
        }
        y.total.food += shared_food;
        y.total.production += supplied;
        if full {
            let name = |id| state.cities.get(&id).map_or("", |c| c.name.as_str());
            let mut line = |label: String, food, production| {
                y.sources.push(economy::YieldSource {
                    label,
                    yields: Yields::new(food, production, 0, 0),
                    conversion: false,
                });
            };
            if let Some(supply) = &supply {
                if let Some(to) = supply.to {
                    let label = format!("Sent to {}", name(to.city));
                    line(label, -to.food, -to.production);
                }
                for from in &supply.from {
                    let label = format!("Sent from {}", name(from.city));
                    line(label, from.food, from.production);
                }
                if supply.road_food != 0 {
                    line("Road bonus on Food sent here".into(), supply.road_food, 0);
                }
            }
            // Both halves, because the net alone looks like a city that shares too little.
            for (label, food) in [
                ("Sent by road", -road_food.sent),
                ("Received by road", road_food.received),
            ] {
                if food != 0 {
                    y.sources.push(economy::YieldSource {
                        label: label.into(),
                        yields: Yields::new(food, 0, 0, 0),
                        conversion: false,
                    });
                }
            }
        }
    };
    let mut item_yields_cache: [Option<(Yields, crate::types::CityFocus)>; 9] = Default::default();
    if !full && corridor_lent == 0 {
        item_yields_cache[slot_of(c.producing)] = Some((yields.total, yields.focus));
    }
    apply_food(&mut yields, c.producing);
    let mut yields_for = |item: Option<ProductionItem>| -> economy::CityYields {
        if full {
            let mut y = economy::city_yields_for_item_with_export(
                state,
                c,
                item,
                &base,
                true,
                preview_export,
            );
            apply_food(&mut y, item);
            return y;
        }
        let (total, focus) = *item_yields_cache[slot_of(item)].get_or_insert_with(|| {
            let y =
                economy::city_yields_for_item_with_export(state, c, item, &base, false, -supplied);
            (y.total, y.focus)
        });
        let mut y = economy::CityYields {
            total,
            sources: Vec::new(),
            worked: Vec::new(),
            focus,
            focus_reason: String::new(),
        };
        apply_food(&mut y, item);
        y
    };
    // Only a human's panel and map show tile prices and next-claim previews; the AI never buys
    // tiles or inspects `next_claim`, so a decision view skips the territory candidate walk.
    let claims = full.then(|| crate::rules::cities::claim_candidates_from(state, c, &territory));
    let buyable = claims.as_ref().map_or_else(Vec::new, |claims| {
        buyable_tiles(
            state,
            c,
            &crate::rules::cities::buy_candidates_among(state, c, claims),
        )
    });
    let growth_breakdown = economy::growth_threshold(c);
    let growth_threshold = growth_breakdown.total;
    let surplus = yields.total.food - FOOD_PER_POP * c.population;
    let production = yields.total.production;
    let idle_production_cap = crate::rules::cities::bank_cap(state, c);
    let idle_production_waste = if c.producing.is_none()
        && c.resistance == 0
        && !crate::limited_wars::is_occupied(state, c)
    {
        ((production - corridor_lent).max(0) - (idle_production_cap - c.production_stored).max(0))
            .max(0)
    } else {
        0
    };
    let turns_at = |surplus: i32, production: i32, remaining| {
        if c.resistance > 0 {
            None
        } else {
            let base_rate = if c
                .producing
                .is_some_and(|item| crate::rules::cities::egypt_building(state, c, item))
            {
                surplus.max(0).saturating_mul(2)
            } else {
                production
            };
            let rate = base_rate.saturating_add(corridor_in);
            turns_needed(remaining, rate)
        }
    };
    let production_turns = |remaining| turns_at(surplus, production, remaining);
    let normal_speed = (full && crate::provinces::boosted(c, c.producing)).then(|| {
        let mut plain = c.clone();
        plain.governor_pick = None;
        let mut yields = economy::city_yields_for_item_with_export(
            state,
            &plain,
            c.producing,
            &base,
            full,
            corridor_out,
        );
        apply_food(&mut yields, c.producing);
        let turns = production_cost.and_then(|cost| {
            turns_at(
                yields.total.food - FOOD_PER_POP * c.population,
                yields.total.production,
                cost - c.production_stored,
            )
        });
        NormalSpeed { yields, turns }
    });
    // Items whose only missing requirement is population: they could continue at their
    // minimum size (a Settler's population gate also applies while it is built).
    let population_unlocks: Vec<PopulationUnlock> = if full {
        let mut unlocks: Vec<PopulationUnlock> = all_items()
            .filter(|item| item_min_population_for(state, c.owner, *item) > 1)
            .filter(|item| {
                let mut grown = c.clone();
                grown.population = grown
                    .population
                    .max(item_min_population_for(state, c.owner, *item));
                economy::can_continue_production(state, &grown, *item)
            })
            .map(|item| PopulationUnlock {
                population: item_min_population_for(state, c.owner, item),
                item,
            })
            .collect();
        unlocks.sort_by_key(|u| u.population);
        unlocks
    } else {
        Vec::new()
    };
    let era = state.era_of(c.owner);
    // Check `all_items()` once and reuse the blocked flags for `unavailable` below.
    let checked_items: Vec<(ProductionItem, bool)> = all_items()
        .map(|item| {
            let blocked =
                economy::production_check_at_era::<economy::Blocked>(state, c, item, true, era)
                    .is_some();
            (item, blocked)
        })
        .collect();
    // Improvements that would give this empire nothing (Egypt has no Production, the Inca no
    // Gold) are left out; the order stays legal (`improvements::gives_nothing`).
    let mut buy_cache = economy::CityBuyCache::default();
    let gold_percent = economy::buy_percent(state, c.owner);
    let discount_percent = economy::buy_discount_percent(state, c.owner);
    let has_banked = !c.production_banked.is_empty();
    let owner_player = state.player(c.owner);
    let mut options = Vec::with_capacity(48);
    let site = |tile| {
        state.map.get(tile).map(|t| WonderPreview {
            tile,
            lost: {
                let mut lost = economy::owner_tile_yields(state, c.owner, t, None);
                if state.setup.rule_experiments.industry
                    && crate::resources::building_is_working(
                        state,
                        c,
                        BuildingKind::FertilizerWorks,
                    )
                    && economy::fertilizer_farms(state, c).contains(&tile)
                {
                    lost.food += economy::FOOD_PER_FERTILIZED_FARM;
                }
                lost
            },
        })
    };
    // `legal` is where the item can be made: the state as it is, or with a mission begun.
    let mut option = |item: ProductionItem, legal: (&GameState, &City)| {
        let cost = economy::city_production_cost(state, c, item);
        let egypt = crate::rules::cities::egypt_building(state, c, item);
        let is_producing = c.producing == Some(item);
        let banked = if is_producing || !has_banked {
            0
        } else {
            c.banked(item)
        };
        let stored = if egypt && !is_producing {
            banked
        } else {
            c.production_for_with_banked(item, banked)
        };
        let buy_cost = economy::buy_cost_for_legal_with_cost(
            legal.0,
            legal.1,
            item,
            Some(cost),
            gold_percent,
            discount_percent,
        );
        // Decision views keep only whether buying is blocked (the AI reads `buy_block`).
        let (buy_block, buy_blocker) = if full {
            economy::buy_check_cached::<String>(
                legal.0,
                legal.1,
                item,
                buy_cost,
                Some(stockpiles),
                &mut buy_cache,
            )
            .map_or((None, None), |(b, r)| (Some(b), Some(r)))
        } else {
            economy::buy_check_cached::<economy::Blocked>(
                legal.0,
                legal.1,
                item,
                buy_cost,
                Some(stockpiles),
                &mut buy_cache,
            )
            .map_or((None, None), |(b, _)| (Some(b), Some(String::new())))
        };
        let preview = yields_for(Some(item));
        let supply_need =
            crate::resources::item_need_in(state.setup.rule_experiments, owner_player, item);
        let supply_needs = crate::industry::item_costs(
            state.setup.rule_experiments,
            owner_player.faction,
            &owner_player.techs,
            item,
        );
        let works = matches!(
            item,
            ProductionItem::Building {
                building: BuildingKind::FertilizerWorks
            }
        );
        let farms = if works {
            economy::fertilizer_farms(state, c)
        } else {
            Vec::new()
        };
        ProductionOption {
            item,
            fertilizer_food: works
                .then_some(farms.len() as i32 * economy::FOOD_PER_FERTILIZED_FARM),
            fertilizer_farms: if full { farms } else { Vec::new() },
            cost,
            production_stored: stored,
            production_banked: banked,
            buy_cost,
            buy_blocker,
            buy_block,
            buy_quote: full
                .then(|| economy::buy_quote(legal.0, legal.1, item))
                .flatten(),
            turns: if matches!(item, ProductionItem::Project { .. }) || c.resistance > 0 {
                -1
            } else {
                let base_rate = if egypt {
                    (preview.total.food - FOOD_PER_POP * c.population)
                        .max(0)
                        .saturating_mul(2)
                } else {
                    preview.total.production
                };
                let rate = if is_producing {
                    base_rate.saturating_add(corridor_in)
                } else {
                    base_rate
                };
                turns_needed(cost - stored, rate).unwrap_or(-1)
            },
            yields: preview,
            gain: match item {
                ProductionItem::Improvement { tile, improvement } => {
                    improvement_gain(tile, improvement)
                }
                _ => gain_of(item),
            },
            supply_need,
            supply_needs,
            no_room: !buy_cache.has_spawn_room(state, c, item),
            resource_blocker: (!is_producing)
                .then(|| {
                    worded(
                        full,
                        || crate::stockpile::start_check_with(state, c, item, Some(stockpiles)),
                        || crate::stockpile::start_check_with(state, c, item, Some(stockpiles)),
                    )
                })
                .flatten(),
            upkeep: full
                .then(|| unit_upkeep_preview(state, c.owner, item, military_units, gold_per_turn))
                .flatten(),
            improvement: match item {
                ProductionItem::Improvement { tile, .. } => improvement_preview(state, c, tile),
                _ => None,
            },
            wonder: match item {
                ProductionItem::Wonder { tile, .. } => site(tile),
                _ => None,
            },
            consumes_population: economy::consumes_population(state, c.owner, item),
            units: economy::units_made(&state.setup.rule_experiments, owner_player.faction, item),
        }
    };
    for &(item, blocked) in &checked_items {
        if !blocked {
            options.push(option(item, (state, c)));
        }
    }
    for item in crate::improvements::candidates(state, c) {
        if !crate::improvements::gives_nothing(state, c.owner, item)
            && economy::production_check_at_era::<economy::Blocked>(state, c, item, true, era)
                .is_none()
        {
            options.push(option(item, (state, c)));
        }
    }
    for b in BuildingKind::ALL {
        if crate::landmarks::is_landmark(b)
            && economy::wonder_building_allowed_at_era(state, c, b, None, era)
        {
            for item in crate::landmarks::candidates(state, c, b) {
                options.push(option(item, (state, c)));
            }
        }
    }
    // Progress belongs to the exact tile. Share only consecutive fresh sites
    // so the picker keeps map order and each resumed build has its own forecast.
    let mut grouped = |sites: Vec<ProductionItem>,
                       legal: (&GameState, &City)|
     -> Vec<crate::missions::MissionWonder> {
        let fresh = |item: &ProductionItem| c.producing != Some(*item) && c.banked(*item) == 0;
        sites
            .chunk_by(|a, b| fresh(a) && fresh(b))
            .map(|group| crate::missions::MissionWonder {
                option: option(group[0], legal),
                other_sites: group[1..]
                    .iter()
                    .copied()
                    .filter_map(|item| match item {
                        ProductionItem::Wonder { tile, .. } => site(tile),
                        _ => None,
                    })
                    .collect(),
            })
            .collect()
    };
    if let Some(m) = mission
        && let Some(host) = m
            .cities
            .iter_mut()
            .find(|h| h.city == c.id && !h.deeds.is_empty())
    {
        let slot = crate::missions::Slot {
            chapter: m.chapter,
            route: m.route,
        };
        let from = m
            .city
            .filter(|_| m.status == crate::missions::Status::Active);
        for b in BuildingKind::ALL {
            if data::is_great_work(b)
                && economy::wonder_building_allowed_at_era(state, c, b, Some((slot, from)), era)
            {
                host.wonders.extend(grouped(
                    crate::landmarks::candidates(state, c, b),
                    (state, c),
                ));
            }
        }
    }
    let unavailable: Vec<UnavailableOption> = checked_items
        .into_iter()
        .filter_map(|(item, blocked)| blocked.then_some(item))
        .filter(|item| {
            (state.setup.rule_experiments.available_to_player(
                state.player(c.owner).faction,
                era,
                *item,
            ) || (state.player(c.owner).faction == Faction::Aztecs
                && matches!(item, ProductionItem::Unit { unit } if data::is_horse_mounted(*unit)))
                || (state.player(c.owner).faction == Faction::Mongols
                    && matches!(
                        item,
                        ProductionItem::Building {
                            building: BuildingKind::Walls | BuildingKind::UpgradeWalls
                        }
                    )))
                && !matches!(item, ProductionItem::Project { .. })
                && !data::is_great_work_item(*item)
        })
        .filter(|item| {
            data::item_requires_for_rules(state.setup.rule_experiments, *item)
                .is_none_or(|t| state.player(c.owner).techs.contains(&t))
        })
        .filter(|item| {
            !matches!(item, ProductionItem::Building { building }
                if c.buildings.has_building(*building))
        })
        // Walls at the top level: nothing more to build, so the upgrade leaves the list. Before
        // the empire can build Walls at all, the upgrade is not listed either.
        .filter(|item| {
            *item
                != (ProductionItem::Building {
                    building: BuildingKind::UpgradeWalls,
                })
                || ((c.walls_upgrades < data::MAX_WALL_UPGRADES)
                    && (c.wall_tier() > 0
                        || data::item_requires_for_rules(
                            state.setup.rule_experiments,
                            ProductionItem::Building {
                                building: BuildingKind::Walls,
                            },
                        )
                        .is_none_or(|t| state.player(c.owner).techs.contains(&t))))
        })
        .filter_map(|item| {
            let reason = if full {
                economy::production_check_at_era::<String>(state, c, item, true, era)?
            } else {
                String::new()
            };
            Some(UnavailableOption {
                item,
                cost: economy::city_production_cost(state, c, item),
                prerequisite_building: prerequisite(c, item),
                queue_blocker: if full {
                    upgrade_blocker(state, c, item)
                } else {
                    None
                },
                reason,
                gain: gain_of(item),
                production_banked: c.banked(item),
            })
        })
        .collect();
    if let Some((begun, builds)) = begun
        && let Some(building) = crate::goals::deed_building(crate::goals::rule(state, c.owner))
    {
        let after = &begun.cities[&c.id];
        let (mut sites, mut refused) = (Vec::new(), None);
        if crate::landmarks::is_landmark(building) {
            if economy::wonder_building_allowed_at_era(begun, after, building, None, era) {
                sites = crate::landmarks::candidates(state, c, building);
            }
        } else if let Some(now) =
            (unavailable.iter()).find(|u| u.item == (ProductionItem::Building { building }))
        {
            match economy::production_check_at_era::<String>(begun, after, now.item, true, era) {
                None => sites.push(now.item),
                Some(reason) => {
                    refused = Some(UnavailableOption {
                        reason,
                        ..now.clone()
                    });
                }
            }
        }
        if !sites.is_empty() || refused.is_some() {
            builds.push(crate::missions::DeedBuild {
                city: c.id,
                options: grouped(sites, (begun, after)),
                unavailable: refused,
            });
        }
    }
    let governor_next = crate::provinces::province_of(state, c)
        .filter(|_| state.player(c.owner).is_human)
        .and_then(|p| {
            let ws = wonders.get_or_insert_with(|| cached.wonders(state));
            crate::governor::choose_next_cached(state, c, p.focus, cached.squatted(), Some(ws))
        });
    cache.put(c.id, cached);
    let idle_yields = Some(yields_for(None));
    let building_rate = {
        let walls = ProductionItem::Building {
            building: BuildingKind::UpgradeWalls,
        };
        if crate::rules::cities::egypt_building(state, c, walls) {
            // UpgradeWalls stands in for a generic build even when the city has
            // no walls to upgrade. Only the local harvest buys construction.
            let local = economy::city_yields_for_item(state, c, Some(walls), &base, false);
            (local.total.food - FOOD_PER_POP * c.population)
                .max(0)
                .saturating_mul(2)
        } else {
            yields_for(Some(walls)).total.production
        }
    };
    let wall_work = options
        .iter()
        .find(|o| o.item == crate::rules::cities::WALLS && o.turns > 0)
        .map(|o| {
            let rate = building_rate
                + if c.producing == Some(o.item) {
                    corridor_in
                } else {
                    0
                };
            let max = if c.wall_tier() > 0 {
                c.walls_max_hp()
            } else {
                combat::walls_max_hp(crate::rules::cities::era_walls_level(state, c.owner))
            };
            let price = economy::production_cost(state, c.owner, o.item);
            let work = rate.saturating_add(o.production_stored);
            (work.min(price) * max + c.walls_fraction) / price
        });
    CityDetail {
        wall_work,
        shared_food,
        capital_supply: supply.map(Box::new),
        silk_road: economy::silk_road(state, c),
        captured: c.founder != c.owner,
        original_capital: crate::rules::cities::is_original_capital(state, c),
        former_owner: (c.founder != c.owner).then(|| crate::rules::cities::former_owner(state, c)),
        raze_blocker: (c.founder != c.owner)
            .then(|| crate::rules::cities::raze_blocker(state, c.owner, c.id))
            .flatten(),
        idle_yields,
        corruption: corrupt.map(|city| city.corruption),
        food_stored: c.food_stored,
        growth_threshold,
        growth_breakdown,
        turns_to_grow: if c.resistance > 0
            || c.razing
            || crate::limited_wars::is_occupied(state, c)
            || c.producing
                .is_some_and(|item| crate::rules::cities::egypt_building(state, c, item))
                && economy::production_blocker(state, c, c.producing.expect("checked"), false)
                    .is_none()
        {
            None
        } else if c.food_stored + surplus >= growth_threshold {
            Some(1)
        } else if surplus > 0 {
            turns_needed(growth_threshold - c.food_stored, surplus)
        } else {
            None
        },
        producing: c.producing,
        production_queue: c.production_queue.clone(),
        production_stored: c.production_stored,
        production_cost,
        turns_to_complete: production_cost
            .filter(|_| {
                production_stall.is_none()
                    && c.producing
                        .is_none_or(|item| economy::can_continue_production(state, c, item))
            })
            .and_then(|cost| production_turns(cost - c.production_stored)),
        food_construction_paused: c
            .producing
            .filter(|item| crate::rules::cities::egypt_building(state, c, *item))
            .and_then(|item| economy::production_blocker(state, c, item, false)),
        production_stall,
        idle_production_cap,
        idle_production_waste,
        building_rate,
        buy_cost: economy::buy_cost(state, c),
        buildings: c.buildings.iter().copied().collect(),
        options,
        unavailable,
        production_banked: c.production_banked.clone(),
        territory,
        grown_tiles: if full {
            c.grown_tiles.clone()
        } else {
            Vec::new()
        },
        next_claim: claims
            .and_then(|claims| crate::rules::cities::next_claim_among(state, c, claims))
            .map(|tile| ClaimPreview {
                tile,
                yields: state.map.get(tile).map_or(Yields::ZERO, |t| {
                    economy::owner_tile_yields(state, c.owner, t, None)
                }),
                worked: tile.distance(c.pos) <= crate::capital_supply::reach_of(state, c),
            }),
        tile_base_price: crate::rules::cities::tile_base_price(c),
        buy_tile_blocker: if full {
            crate::rules::cities::buy_tile_slot_check::<String>(state, c).or_else(|| {
                buyable.is_empty().then(|| {
                    format!(
                        "{} has no free tile to buy within {} tiles of the city.",
                        c.name,
                        crate::capital_supply::reach_of(state, c)
                    )
                })
            })
        } else {
            None
        },
        buyable_tiles: buyable,
        resistance: c.resistance,
        turns_to_starve: (!c.razing
            && c.resistance == 0
            && !crate::limited_wars::is_occupied(state, c)
            && surplus < 0
            && c.population > 1)
            .then(|| c.food_stored / -surplus + 1),
        turns_to_heal: (c.hp < data::CITY_HP)
            .then(|| (data::CITY_HP - c.hp + data::CITY_HEAL - 1) / data::CITY_HEAL),
        heal_blocked: c.hp < data::CITY_HP
            && crate::rules::cities::heal_blocked_by_adjacent_enemy(state, c),
        attacked_last_turn: c
            .last_attacked_turn
            .is_some_and(|t| t + 1 == state.turn && !taken_on(state, c, t)),
        walls_blocked: crate::rules::cities::walls_work_blocked(state, c),
        walls_repair_in: if c.has_constantinople_walls() {
            (c.wall_tier() == 0 || c.walls_damage > 0).then(|| {
                c.last_attacked_turn.map_or(0, |t| {
                    (t + crate::combat::CONSTANTINOPLE_WALLS_QUIET_TURNS).saturating_sub(state.turn)
                })
            })
        } else {
            (c.walls_complete() && c.walls_damage > 0).then(|| {
                c.last_attacked_turn.map_or(0, |t| {
                    (t + crate::combat::WALLS_QUIET_TURNS).saturating_sub(state.turn)
                })
            })
        },
        walls_repair_blocked: !c.has_constantinople_walls()
            && c.walls_complete()
            && c.walls_damage > 0
            && crate::rules::cities::heal_blocked_by_adjacent_enemy(state, c),
        population_unlocks,
        occupied: crate::limited_wars::is_occupied(state, c),
        colony: state.overseas(c.pos) && !crate::limited_wars::is_occupied(state, c),
        province: crate::provinces::province_of(state, c).map(|p| p.id),
        governed: crate::provinces::boosted(c, c.producing),
        normal_speed,
        governor_next,
        governor_walls_neighbour: (crate::provinces::boosted(c, c.producing)
            && c.producing == Some(crate::rules::cities::WALLS)
            && state.player(c.owner).is_human)
            .then(|| crate::governor::border_neighbour(state, c).map(|(p, _)| p))
            .flatten(),
        asks_forge: crate::provinces::asks_forge(state, c),
        yields,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::game::{blank_game, spawn_unit};
    use crate::state::{GameSetup, Map};

    pub(crate) const P0: PlayerId = PlayerId(0);
    pub(crate) const P1: PlayerId = PlayerId(1);
    pub(crate) const P2: PlayerId = PlayerId(2);
    pub(crate) const P3: PlayerId = PlayerId(3);

    pub(crate) fn at(col: i32, row: i32) -> Hex {
        Hex::from_offset(col, row)
    }

    /// Standard 8-empire setup (P0 + P1 on team 0, P2..P7 alone) on an all-grassland map.
    pub(crate) fn test_state(width: i32, height: i32) -> GameState {
        let mut setup = GameSetup::standard(1, [Faction::Switzerland, Faction::Byzantium]);
        setup.turn_limit = Some(150);
        setup.width = width;
        setup.height = height;
        let map = Map::new(width, height, Terrain::Grassland);
        {
            let mut state = blank_game(&setup, map);
            // These pre-diplomacy tactical fixtures assume every foreign team is at War.
            for relation in &mut state.diplomacy.as_mut().unwrap().relations {
                relation.state = crate::diplomacy::RelationState::War;
            }
            state
        }
    }

    /// Insert a city directly and give it its radius-1 territory.
    pub(crate) fn add_city(state: &mut GameState, owner: PlayerId, pos: Hex, pop: i32) -> CityId {
        let id = state.alloc_city_id();
        let is_capital = state.capital_of(owner).is_none();
        let mut city = crate::rules::test_support::bare_city(id, owner, pos, is_capital);
        city.population = pop;
        state.cities.insert(id, city);
        for h in pos.within(1) {
            if let Some(t) = state.map.get_mut(h) {
                t.owner = Some(owner);
                t.city = Some(id);
            }
        }
        id
    }

    fn unit(view: &PlayerView, id: UnitId) -> Option<&UnitView> {
        view.units.iter().find(|u| u.id == id)
    }

    fn city(view: &PlayerView, id: CityId) -> Option<&CityView> {
        view.cities.iter().find(|c| c.id == id)
    }

    #[test]
    fn improvement_promises_match_the_finished_tiles() {
        use crate::resources::{Resource, stats};
        // Give every people the same land. No growth, roads, research or changes of ownership.
        let mut start = test_state(24, 16);
        add_city(&mut start, P0, at(14, 5), 3);
        let pos = at(5, 5);
        let id = add_city(&mut start, P0, pos, 6);
        add_city(&mut start, P2, at(18, 10), 3);
        let c = start.cities.get_mut(&id).unwrap();
        c.food_stored = data::growth_threshold(c.population) / 2;
        c.producing = Some(ProductionItem::Unit {
            unit: UnitKind::Settler,
        });
        start.players[0].techs = TechId::ALL.iter().copied().collect();
        start.players[0].gold = 10000;
        let resources = Resource::ALL.map(|r| (stats(r).terrains[0], Some(r)));
        let terrain = [
            Terrain::Grassland,
            Terrain::Hills,
            Terrain::Forest,
            Terrain::Coast,
        ];
        for (h, (land, resource)) in pos
            .within(2)
            .into_iter()
            .filter(|h| *h != pos)
            .zip(resources.into_iter().chain(terrain.map(|t| (t, None))))
        {
            let t = start.map.get_mut(h).unwrap();
            t.terrain = land;
            t.resource = resource;
            t.city = Some(id);
            t.owner = Some(P0);
        }
        visibility::update_explored(&mut start);
        for faction in Faction::ALL {
            start.players[0].faction = faction;
            let view = player_view(&start, P0);
            let ai = ai_view(&start, P0);
            let detail = city(&view, id).unwrap().detail.as_ref().unwrap();
            if faction == Faction::India {
                let corruption = detail.corruption.as_ref().unwrap();
                assert_eq!(corruption.distance, 9);
                assert!(corruption.lost.food > 0);
            }
            let options = &detail.options;
            let decisions = &city(&ai, id).unwrap().detail.as_ref().unwrap().options;
            let output = |s: &GameState| economy::city_yield_totals(s, &s.cities[&id], None, None);
            let baseline = output(&crate::resolve_turn(&start, &BTreeMap::new()).0);
            let mut checked = 0;
            for o in options {
                let ProductionItem::Improvement { tile, improvement } = o.item else {
                    continue;
                };
                let choice = decisions.iter().find(|a| a.item == o.item).unwrap();
                assert!(choice.gain.is_none());
                assert_eq!(
                    choice.improvement.as_ref().unwrap().gain,
                    o.improvement.as_ref().unwrap().gain
                );
                let mut built = start.clone();
                crate::improvements::complete_kind(&mut built, tile, improvement);
                let after = crate::resolve_turn(&built, &BTreeMap::new()).0;
                let gain = o.gain.as_ref().unwrap().total;
                assert_eq!(
                    output(&built) - output(&start),
                    gain,
                    "{faction:?} {:?}",
                    o.item
                );
                assert_eq!(output(&after) - baseline, gain, "{faction:?} {:?}", o.item);
                checked += 1;
            }
            assert!(checked > 0, "{faction:?}");
        }
    }

    #[test]
    fn disband_saves_is_the_upkeep_one_unit_fewer_would_save() {
        let mut s = test_state(40, 24);
        add_city(&mut s, P0, at(2, 3), 1);
        let a = spawn_unit(&mut s, P0, UnitKind::Spearman, at(6, 6));
        spawn_unit(&mut s, P0, UnitKind::Spearman, at(7, 6));
        let scout = spawn_unit(&mut s, P0, UnitKind::Scout, at(8, 6));
        let saves = |s: &GameState, id| unit(&player_view(s, P0), id).unwrap().disband_saves;
        // Both Spearmen sit in the free allowance; a Scout never pays upkeep.
        assert_eq!(saves(&s, a), Some(0));
        assert_eq!(saves(&s, scout), Some(0));
        // A third Spearman is paid for at Switzerland's rate, so any one of them saves it.
        spawn_unit(&mut s, P0, UnitKind::Spearman, at(9, 6));
        assert_eq!(saves(&s, a), Some(3));
        assert_eq!(saves(&s, scout), Some(0));
        s.players[0].faction = Faction::Byzantium;
        assert_eq!(saves(&s, a), Some(1));
        // Never shown on another empire's units.
        let foreign = spawn_unit(&mut s, P1, UnitKind::Spearman, at(10, 6));
        assert_eq!(saves(&s, foreign), None);
    }

    #[test]
    fn fog_hides_enemy_units_outside_sight() {
        let mut s = test_state(24, 16);
        let mine = spawn_unit(&mut s, P0, UnitKind::Spearman, at(2, 2));
        let near = spawn_unit(&mut s, P2, UnitKind::Spearman, at(4, 2));
        let far = spawn_unit(&mut s, P2, UnitKind::Scout, at(18, 10));
        s.units.get_mut(&near).unwrap().goto = Some(at(0, 0));
        s.units.get_mut(&mine).unwrap().goto = Some(at(5, 5));
        s.units.get_mut(&mine).unwrap().path_stop_on_block = true;
        s.units.get_mut(&near).unwrap().path_stop_on_block = true;
        visibility::update_explored(&mut s);

        let v = player_view(&s, P0);
        assert_eq!(unit(&v, mine).unwrap().goto, Some(at(5, 5)));
        let seen = unit(&v, near).expect("enemy in sight is shown");
        assert_eq!(seen.goto, None, "enemy destinations stay hidden");
        assert!(!seen.path_stop_on_block);
        assert!(unit(&v, mine).unwrap().path_stop_on_block);
        assert!(unit(&v, far).is_none(), "enemy outside sight is hidden");
        // Ids ascending.
        assert!(v.units.windows(2).all(|w| w[0].id < w[1].id));

        // The enemy sees our soldier (within its sight) but not the other way round for P3.
        let v2 = player_view(&s, P2);
        assert!(unit(&v2, mine).is_some());
        let v3 = player_view(&s, P3);
        assert!(v3.units.is_empty());
    }

    #[test]
    fn teammates_share_vision_and_see_each_others_units() {
        let mut s = test_state(24, 16);
        let a = spawn_unit(&mut s, P0, UnitKind::Spearman, at(2, 2));
        let b = spawn_unit(&mut s, P1, UnitKind::Scout, at(18, 10));
        s.units.get_mut(&b).unwrap().goto = Some(at(20, 10));
        let enemy = spawn_unit(&mut s, P2, UnitKind::Spearman, at(19, 10));
        visibility::update_explored(&mut s);

        let v = player_view(&s, P0);
        let mate = unit(&v, b).expect("teammate's unit is always shown");
        assert_eq!(mate.goto, None, "only the viewer's own gotos are shown");
        assert_eq!(mate.upgrade_cost, None);
        assert!(
            unit(&v, enemy).is_some(),
            "seen through the teammate's eyes"
        );
        assert!(v.tile(at(19, 10)).unwrap().visible);
        assert!(v.tile(at(19, 10)).unwrap().explored);

        let v1 = player_view(&s, P1);
        assert!(unit(&v1, a).is_some());
        assert!(v1.tile(at(2, 2)).unwrap().visible);
    }

    #[test]
    fn unexplored_tiles_have_no_terrain() {
        let mut s = test_state(24, 16);
        spawn_unit(&mut s, P0, UnitKind::Scout, at(2, 2));
        let far = at(20, 12);
        s.map.get_mut(far).unwrap().owner = Some(P2);
        visibility::update_explored(&mut s);

        let v = player_view(&s, P0);
        assert_eq!(v.tiles.len(), (24 * 16) as usize);
        let near = v.tile(at(3, 2)).unwrap();
        assert!(near.explored && near.visible);
        assert_eq!(near.terrain, Some(Terrain::Grassland));
        let t = v.tile(far).unwrap();
        assert!(!t.explored && !t.visible);
        assert_eq!(t.terrain, None);
        assert_eq!(t.owner, None, "owners of unexplored tiles are hidden");

        // Explored earlier but out of sight now: terrain and owner known, not visible.
        let scout = spawn_unit(&mut s, P0, UnitKind::Scout, far);
        visibility::update_explored(&mut s);
        s.units.remove(&scout);
        let v = player_view(&s, P0);
        let t = v.tile(far).unwrap();
        assert!(t.explored && !t.visible);
        assert_eq!(t.terrain, Some(Terrain::Grassland));
        assert_eq!(t.owner, Some(P2));
    }

    #[test]
    fn fog_reveals_a_city_founded_on_a_remembered_empty_tile() {
        let mut s = test_state(24, 16);
        let site = at(5, 5);
        let scout = spawn_unit(&mut s, P0, UnitKind::Scout, site);
        visibility::update_explored(&mut s);
        s.units.get_mut(&scout).unwrap().pos = at(20, 12);
        let settler = spawn_unit(&mut s, P2, UnitKind::Settler, site);
        let id = crate::rules::cities::found_city(&mut s, settler, &mut Vec::new()).unwrap();
        visibility::update_explored(&mut s);

        for viewer in [P0, P1] {
            let v = player_view(&s, viewer);
            assert!(v.tile(site).unwrap().explored);
            assert!(!v.tile(site).unwrap().visible);
            let founded = city(&v, id).expect("public city enters the AI's view");
            assert_eq!(
                (founded.owner, founded.name.as_str()),
                (P2, s.cities.get(&id).unwrap().name.as_str())
            );
            assert!(!founded.visible);
            assert_eq!((founded.population, founded.hp), (1, CITY_HP));
            assert_eq!(v.tile(site).unwrap().owner, Some(P2));
        }
        s.units.get_mut(&scout).unwrap().pos = site;
        visibility::update_explored(&mut s);
        assert_eq!(city(&player_view(&s, P0), id).unwrap().owner, P2);
    }

    #[test]
    fn fog_does_not_reveal_a_city_on_unexplored_land_or_create_contact() {
        let mut s = test_state(24, 16);
        let site = at(20, 12);
        let id = add_city(&mut s, P2, site, 3);
        let candidate = at(17, 12);
        let water = at(18, 12);
        s.map.get_mut(water).unwrap().terrain = Terrain::Ocean;
        let settler = spawn_unit(&mut s, P0, UnitKind::Settler, at(2, 2));
        let candidate_index = s.map.index(candidate).unwrap();
        s.players[0].explored.set(candidate_index);
        let water_index = s.map.index(water).unwrap();
        s.players[0].explored.set(water_index);
        visibility::update_explored(&mut s);
        let v = player_view(&s, P0);
        assert!(!v.tile(site).unwrap().explored);
        assert_eq!(v.tile(site).unwrap().owner, None);
        assert!(city(&v, id).is_none());
        assert!(v.tile(candidate).unwrap().explored);
        assert!(v.city_gap_blocked.contains(&candidate));
        assert!(
            !v.city_gap_blocked.contains(&water),
            "non-foundable terrain gets no hidden-city signal"
        );
        assert!(
            !v.city_gap_blocked.contains(&site),
            "unexplored centers stay out of the mask"
        );
        assert_eq!(
            crate::settlement::site_blocker(&v, candidate),
            Some(crate::settlement::SiteBlocker::CityTooClose)
        );
        assert!(!crate::settlement::known_legal_site(&v, candidate));
        assert!(
            crate::settlement::settlement_scores(&v, unit(&v, settler).unwrap(), &[])
                .iter()
                .all(|score| score.pos != candidate)
        );
        assert!(
            v.city_gap_blocked
                .iter()
                .all(|&pos| v.tile(pos).unwrap().explored)
        );
        let ai = player_view_detail(&s, P0, &public_view(&s), ViewDetail::Decisions);
        assert_eq!(
            ai.city_gap_blocked, v.city_gap_blocked,
            "AI and player get the same spacing flag"
        );
        let json = serde_json::to_string(&v).unwrap();
        assert!(!json.contains(&format!("City {}", id.0)));
        assert!(!visibility::contact_pairs(&s).contains(&(s.team_of(P0), s.team_of(P2))));

        s.units.get_mut(&settler).unwrap().pos = candidate;
        visibility::update_explored(&mut s);
        let v = player_view(&s, P0);
        assert!(
            !v.tile(site).unwrap().explored,
            "three tiles away remains outside the settler's sight"
        );
        assert!(city(&v, id).is_none());

        let order = crate::orders::Order::FoundCity { unit: settler };
        let errors = crate::rules::validate_orders(&s, P0, std::slice::from_ref(&order));
        assert_eq!(errors.len(), 1);
        let message = &errors[0].message;
        assert!(message.contains("Too close to another city"), "{message}");
        assert!(!message.contains(&s.cities[&id].name), "{message}");
        assert!(!message.contains("3 tiles"), "{message}");
        assert!(!message.contains("tiles away"), "{message}");

        let (_, events) =
            crate::rules::resolve_turn(&s, &std::collections::BTreeMap::from([(P0, vec![order])]));
        let failures: Vec<_> = events
            .iter()
            .filter_map(|event| match event {
                crate::events::Event::OrderFailed { player, reason }
                    if *player == P0 && reason.contains("could not found a city") =>
                {
                    Some(reason.as_str())
                }
                _ => None,
            })
            .collect();
        assert_eq!(failures.len(), 1);
        assert!(
            failures[0].contains("Too close to another city"),
            "{}",
            failures[0]
        );
        assert!(
            !failures[0].contains(&s.cities[&id].name),
            "{}",
            failures[0]
        );
        assert!(!failures[0].contains("3 tiles"), "{}", failures[0]);
        assert!(!failures[0].contains("tiles away"), "{}", failures[0]);

        // India can found three hexes away; the mask uses the founder's gap, not the rival's.
        s.players[0].faction = Faction::India;
        let india = player_view(&s, P0);
        assert!(!india.city_gap_blocked.contains(&candidate));
        assert!(crate::settlement::known_legal_site(&india, candidate));
    }

    #[test]
    fn fog_shows_current_city_owner_name_and_walls_but_remembers_private_facts() {
        let mut s = test_state(24, 16);
        // Test a captor that keeps cities, independently of the rotating AI roster.
        s.player_mut(P3).faction = Faction::Byzantium;
        let site = at(5, 5);
        let id = add_city(&mut s, P2, site, 3);
        s.map.get_mut(site).unwrap().ruin = true;
        let scout = spawn_unit(&mut s, P0, UnitKind::Scout, at(4, 5));
        visibility::update_explored(&mut s);
        let remembered = city(&player_view(&s, P0), id).unwrap().clone();
        s.units.get_mut(&scout).unwrap().pos = at(20, 12);
        crate::rules::battle::capture_city(&mut s, id, P3, &mut Vec::new());
        let hidden_guard = spawn_unit(&mut s, P3, UnitKind::Spearman, site);
        let c = s.cities.get_mut(&id).unwrap();
        c.name = "Changed unseen".into();
        c.hp = 17;
        c.buildings.insert(BuildingKind::Walls);
        s.map.get_mut(site).unwrap().ruin = false;
        visibility::update_explored(&mut s);
        let memory = s.players[0].tile_memory[s.map.index(site).unwrap()]
            .as_ref()
            .unwrap();
        assert_eq!(memory.owner, Some(P3));
        assert_eq!(
            memory.city.as_ref().map(|c| (c.owner, c.name.as_str())),
            Some((P3, "Changed unseen"))
        );
        for viewer in [P0, P1] {
            let v = player_view(&s, viewer);
            let captured = city(&v, id).unwrap();
            assert_eq!(
                (captured.owner, captured.name.as_str()),
                (P3, "Changed unseen")
            );
            assert!(!captured.visible);
            // Population and HP stay as last seen; Walls are public through the fog.
            assert_eq!(
                (captured.population, captured.hp),
                (remembered.population, remembered.hp)
            );
            assert!(captured.walls && !remembered.walls);
            assert_eq!(v.tile(site).unwrap().owner, Some(P3));
            assert!(v.tile(site).unwrap().ruin);
            assert!(unit(&v, hidden_guard).is_none());
        }
        assert!(!visibility::contact_pairs(&s).contains(&(s.team_of(P0), s.team_of(P3))));
        let restored: GameState = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!(restored, s);
        assert_eq!(restored.hash(), s.hash());
        assert_eq!(city(&player_view(&restored, P0), id).unwrap().owner, P3);
        s.units.get_mut(&scout).unwrap().pos = at(4, 5);
        // Visible data is live even before the next memory update.
        let v = player_view(&s, P0);
        let live = city(&v, id).unwrap();
        assert_eq!((live.owner, live.population, live.hp), (P3, 1, 17));
        assert!(live.walls && !live.is_capital);
        assert_eq!(live.name, "Changed unseen");
        assert!(!v.tile(site).unwrap().ruin);
        visibility::update_explored(&mut s);
        s.units.get_mut(&scout).unwrap().pos = at(20, 12);
        let latest = city(&player_view(&s, P0), id).unwrap().clone();
        assert!(!latest.visible);
        assert_eq!((latest.owner, latest.hp), (P3, 17));
    }

    #[test]
    fn fog_removes_a_razed_city_immediately() {
        let mut s = test_state(24, 16);
        let site = at(5, 5);
        let id = add_city(&mut s, P2, site, 3);
        let scout = spawn_unit(&mut s, P0, UnitKind::Scout, at(4, 5));
        visibility::update_explored(&mut s);
        s.units.get_mut(&scout).unwrap().pos = at(20, 12);
        s.cities.remove(&id);
        for tile in &mut s.map.tiles {
            if tile.city == Some(id) {
                tile.city = None;
                tile.owner = None;
            }
        }
        visibility::update_explored(&mut s);
        assert!(
            s.players[0].tile_memory[s.map.index(site).unwrap()]
                .as_ref()
                .unwrap()
                .city
                .is_none()
        );
        let v = player_view(&s, P0);
        assert!(city(&v, id).is_none(), "a razed city disappears under fog");
        assert_eq!(v.tile(site).unwrap().owner, None);
        s.units.get_mut(&scout).unwrap().pos = at(4, 5);
        visibility::update_explored(&mut s);
        s.units.get_mut(&scout).unwrap().pos = at(20, 12);
        assert!(city(&player_view(&s, P0), id).is_none());
        assert_eq!(player_view(&s, P0).tile(site).unwrap().owner, None);
    }

    #[test]
    fn own_cities_have_detail_enemies_do_not() {
        let mut s = test_state(24, 16);
        let mine = add_city(&mut s, P0, at(3, 3), 2);
        let mate = add_city(&mut s, P1, at(9, 3), 1);
        let near_enemy = add_city(&mut s, P2, at(5, 5), 3);
        let far_enemy = add_city(&mut s, P3, at(20, 13), 1);
        visibility::update_explored(&mut s);

        let v = player_view(&s, P0);
        let own = city(&v, mine).unwrap();
        let d = own.detail.as_ref().expect("own city has detail");
        assert_eq!(d.territory.len(), 7);
        assert!(d.territory.contains(&at(3, 3)));
        assert!(own.visible && own.is_capital);

        let m = city(&v, mate).expect("teammate city shown");
        assert!(m.detail.is_none());

        let e = city(&v, near_enemy).expect("enemy city on explored tile shown");
        assert!(e.detail.is_none());
        assert!(e.visible);
        assert_eq!(e.strength, 10 + 2 * 3);
        assert!(
            city(&v, far_enemy).is_none(),
            "unexplored enemy city hidden"
        );

        // Explored but out of sight: listed as not visible.
        let scout = spawn_unit(&mut s, P0, UnitKind::Scout, at(20, 13));
        visibility::update_explored(&mut s);
        s.units.remove(&scout);
        let v = player_view(&s, P0);
        assert!(!city(&v, far_enemy).unwrap().visible);
        assert!(v.cities.windows(2).all(|w| w[0].id < w[1].id));
        assert_eq!(v.players[0].cities, 1);
        assert_eq!(v.players[3].cities, 1);
    }

    #[test]
    fn completed_great_works_are_public_only_in_explored_cities() {
        let mut s = test_state(24, 16);
        let site = at(5, 5);
        let rival = add_city(&mut s, P2, site, 3);
        let hidden = add_city(&mut s, P3, at(20, 12), 3);
        for id in [rival, hidden] {
            let buildings = &mut s.cities.get_mut(&id).unwrap().buildings;
            buildings.insert(BuildingKind::GreatLibrary);
            buildings.insert(BuildingKind::Granary);
        }
        let scout = spawn_unit(&mut s, P0, UnitKind::Scout, at(4, 5));
        visibility::update_explored(&mut s);

        let v = player_view(&s, P0);
        let seen = city(&v, rival).unwrap();
        assert!(seen.visible);
        assert_eq!(seen.great_works, vec![BuildingKind::GreatLibrary]);
        assert!(seen.detail.is_none(), "rival buildings stay private");
        assert!(city(&v, hidden).is_none(), "unexplored city stays hidden");

        s.units.get_mut(&scout).unwrap().pos = at(20, 12);
        s.cities
            .get_mut(&rival)
            .unwrap()
            .buildings
            .insert(BuildingKind::VenetianArsenal);
        visibility::update_explored(&mut s);
        let v = player_view(&s, P0);
        let fogged = city(&v, rival).unwrap();
        assert!(!fogged.visible);
        assert_eq!(
            fogged.great_works,
            vec![BuildingKind::GreatLibrary, BuildingKind::VenetianArsenal]
        );
        assert!(fogged.detail.is_none());
    }

    #[test]
    fn air_sightings_are_seen_only_with_their_city_and_expose_no_private_details() {
        let mut s = test_state(24, 16);
        add_city(&mut s, P0, at(3, 3), 2);
        let near = add_city(&mut s, P2, at(5, 5), 2);
        let far = add_city(&mut s, P3, at(20, 12), 2);
        s.aircraft.push(crate::state::Aircraft {
            id: UnitId(90),
            kind: UnitKind::Fighter,
            city: near,
            hp: 41,
            xp: 0,
            promotions: Vec::new(),
            name: None,
            record: Default::default(),
        });
        s.aircraft.push(crate::state::Aircraft {
            id: UnitId(91),
            kind: UnitKind::Bomber,
            city: far,
            hp: 85,
            xp: 0,
            promotions: Vec::new(),
            name: None,
            record: Default::default(),
        });
        visibility::update_explored(&mut s);
        let seen = player_view(&s, P0);
        assert_eq!(
            seen.air_sightings,
            vec![AirSighting {
                owner: P2,
                kind: UnitKind::Fighter,
                city: near
            }]
        );
        assert!(
            seen.air_contacts.iter().any(|a| a.owner == P2
                && a.kind == Some(UnitKind::Fighter)
                && a.city == Some(near))
        );
        assert!(
            seen.aircraft.is_empty(),
            "rival health and supply remain private"
        );
        let scout = spawn_unit(&mut s, P0, UnitKind::Scout, at(20, 12));
        visibility::update_explored(&mut s);
        s.units.remove(&scout);
        let fogged = player_view(&s, P0);
        assert!(fogged.air_sightings.iter().all(|a| a.city != far));
        assert!(
            fogged
                .air_contacts
                .iter()
                .any(|a| a.owner == P3 && a.city == Some(far)),
            "a past sighting remains an observation, not a current hangar read"
        );
    }

    #[test]
    fn queued_wonder_tile_and_stage_are_public_even_in_fog() {
        let mut s = test_state(24, 16);
        let rival = add_city(&mut s, P2, at(5, 5), 3);
        let site = at(6, 5);
        let c = s.cities.get_mut(&rival).unwrap();
        c.producing = Some(ProductionItem::Wonder {
            building: BuildingKind::GreatLibrary,
            tile: site,
        });
        c.production_stored = 240;
        let scout = spawn_unit(&mut s, P0, UnitKind::Scout, at(4, 5));
        visibility::update_explored(&mut s);
        let first = player_view(&s, P0);
        let progress = city(&first, rival).unwrap().construction.unwrap();
        assert_eq!(
            (progress.building, progress.tile),
            (BuildingKind::GreatLibrary, site)
        );
        assert!(progress.progress > 0);
        s.units.get_mut(&scout).unwrap().pos = at(20, 12);
        visibility::update_explored(&mut s);
        let fogged = city(&player_view(&s, P0), rival).unwrap().clone();
        assert!(!fogged.visible);
        assert!(fogged.detail.is_none());
        assert_eq!(fogged.construction, Some(progress));
    }

    #[test]
    fn rival_walls_under_construction_are_public_even_in_fog() {
        let mut s = test_state(24, 16);
        let rival = add_city(&mut s, P2, at(5, 5), 3);
        let scout = spawn_unit(&mut s, P0, UnitKind::Scout, at(4, 5));
        visibility::update_explored(&mut s);
        assert!(!city(&player_view(&s, P0), rival).unwrap().walls_building);
        s.cities.get_mut(&rival).unwrap().producing = Some(ProductionItem::Building {
            building: BuildingKind::Walls,
        });
        assert!(city(&player_view(&s, P0), rival).unwrap().walls_building);
        s.units.get_mut(&scout).unwrap().pos = at(20, 12);
        visibility::update_explored(&mut s);
        let fogged = city(&player_view(&s, P0), rival).unwrap().clone();
        assert!(!fogged.visible);
        assert!(fogged.walls_building);
    }

    #[test]
    fn production_option_turns_include_only_unassigned_or_own_banked_production() {
        let spearman = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let granary = ProductionItem::Building {
            building: BuildingKind::Granary,
        };
        for producing in [None, Some(granary)] {
            let mut s = test_state(24, 16);
            let id = add_city(&mut s, P0, at(5, 5), 1);
            let c = s.cities.get_mut(&id).unwrap();
            c.production_stored = 30;
            c.producing = producing;
            if producing.is_some() {
                // The Monument owns its 30; give the Spearman its own banked 30 instead.
                c.production_stored = 0;
                c.bank(spearman, 30);
            }
            let v = player_view(&s, P0);
            let detail = city(&v, id).unwrap().detail.as_ref().unwrap();
            let option = detail.options.iter().find(|o| o.item == spearman).unwrap();
            // Spearman 80, 30 stored, 5 a turn.
            assert_eq!(option.turns, 10);
            assert_eq!(option.production_stored, 30);
            assert_eq!(
                option.production_banked,
                if producing.is_some() { 30 } else { 0 }
            );
            crate::rules::cities::apply_city_orders(
                &mut s,
                P0,
                &[crate::Order::SetProduction {
                    city: id,
                    item: spearman,
                }],
                &mut Vec::new(),
            );
            for turn in 1..=10 {
                let mut events = Vec::new();
                crate::rules::cities::process_cities(&mut s, &mut events);
                assert_eq!(
                    events
                        .iter()
                        .any(|e| matches!(e, crate::Event::ProductionCompleted { .. })),
                    turn == 10
                );
            }
        }
    }

    #[test]
    fn upgrade_walls_is_unavailable_until_walls_are_built() {
        let mut s = test_state(24, 16);
        let id = add_city(&mut s, P0, at(5, 5), 5);
        let upgrade = ProductionItem::Building {
            building: BuildingKind::UpgradeWalls,
        };
        // Before the empire can build Walls, the upgrade is not listed at all.
        s.player_mut(P0).techs.clear();
        let view = player_view(&s, P0);
        let detail = city(&view, id).unwrap().detail.as_ref().unwrap();
        assert!(detail.unavailable.iter().all(|entry| entry.item != upgrade));
        s.player_mut(P0).techs.extend(crate::eras::era_techs(0));
        let view = player_view(&s, P0);
        let unavailable = city(&view, id)
            .unwrap()
            .detail
            .as_ref()
            .unwrap()
            .unavailable
            .iter()
            .find(|entry| entry.item == upgrade)
            .unwrap();
        assert_eq!(unavailable.prerequisite_building, Some(BuildingKind::Walls));

        s.cities
            .get_mut(&id)
            .unwrap()
            .buildings
            .insert(BuildingKind::Walls);
        let view = player_view(&s, P0);
        let detail = city(&view, id).unwrap().detail.as_ref().unwrap();
        assert!(detail.unavailable.iter().all(|entry| entry.item != upgrade));
        assert!(detail.options.iter().any(|entry| entry.item == upgrade));

        s.cities.get_mut(&id).unwrap().walls_upgrades = data::MAX_WALL_UPGRADES;
        let view = player_view(&s, P0);
        let detail = city(&view, id).unwrap().detail.as_ref().unwrap();
        assert!(detail.unavailable.iter().all(|entry| entry.item != upgrade));
        assert!(detail.options.iter().all(|entry| entry.item != upgrade));
    }

    #[test]
    fn production_option_quotes_match_switch_validation_and_actual_spending() {
        let spearman = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let granary = ProductionItem::Building {
            building: BuildingKind::Granary,
        };
        for faction in [Faction::India, Faction::Switzerland] {
            for producing in [None, Some(granary)] {
                for stored in [30, 1_000] {
                    let mut s = test_state(24, 16);
                    s.player_mut(P0).faction = faction;
                    let id = add_city(&mut s, P0, at(5, 5), 1);
                    let c = s.cities.get_mut(&id).unwrap();
                    c.production_stored = stored;
                    c.producing = producing;
                    let view = player_view(&s, P0);
                    let option = city(&view, id)
                        .unwrap()
                        .detail
                        .as_ref()
                        .unwrap()
                        .options
                        .iter()
                        .find(|o| o.item == spearman)
                        .unwrap();
                    // Unassigned Production joins the Spearman; a Monument's stays its own.
                    assert_eq!(
                        option.production_stored,
                        if producing.is_none() { stored } else { 0 }
                    );
                    let quote = option.buy_cost.unwrap();
                    if stored == 30 {
                        assert_eq!(
                            quote,
                            if faction == Faction::Switzerland {
                                140
                            } else {
                                160
                            }
                        );
                    }
                    if stored == 1_000 {
                        assert!(quote > 0, "stored production never discounts purchases");
                    }
                    let orders = [
                        crate::Order::SetProduction {
                            city: id,
                            item: spearman,
                        },
                        crate::Order::BuyItem {
                            city: id,
                            item: spearman,
                        },
                    ];
                    s.player_mut(P0).gold = quote;
                    assert!(crate::rules::cities::validate_city_orders(&s, P0, &orders).is_empty());
                    if quote > 0 {
                        s.player_mut(P0).gold = quote - 1;
                        assert_eq!(
                            crate::rules::cities::validate_city_orders(&s, P0, &orders)[0].index,
                            1
                        );
                        s.player_mut(P0).gold = quote;
                    }
                    let mut events = Vec::new();
                    crate::rules::cities::apply_city_orders(&mut s, P0, &orders, &mut events);
                    assert_eq!(s.player(P0).gold, 0);
                    assert!(events.contains(&crate::Event::ItemBought {
                        city: id,
                        owner: P0,
                        item: spearman,
                        gold: quote
                    }));
                }
            }
        }
    }

    #[test]
    fn separate_purchases_do_not_change_production_forecasts() {
        let mut s = test_state(24, 16);
        let id = add_city(&mut s, P0, at(5, 5), 1);
        let spearman = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let granary = ProductionItem::Building {
            building: BuildingKind::Granary,
        };
        s.cities.get_mut(&id).unwrap().production_stored = 10;
        s.player_mut(P0).gold = 1_000;
        crate::rules::cities::apply_city_orders(
            &mut s,
            P0,
            &[
                crate::Order::SetProduction {
                    city: id,
                    item: spearman,
                },
                crate::Order::BuyItem {
                    city: id,
                    item: spearman,
                },
            ],
            &mut Vec::new(),
        );
        let v = player_view(&s, P0);
        let detail = city(&v, id).unwrap().detail.as_ref().unwrap();
        let bought = detail.options.iter().find(|o| o.item == spearman).unwrap();
        assert!(
            bought
                .buy_blocker
                .as_ref()
                .unwrap()
                .contains("already bought")
        );
        let switched = detail.options.iter().find(|o| o.item == granary).unwrap();
        // The 10 unassigned joined the Spearman when it started; a Monument starts from 0.
        assert_eq!(switched.production_stored, 0);
        let quote = switched.buy_cost;
        assert_eq!(quote, Some(switched.cost * 175 / 100));
        let mut projected = s.clone();
        crate::rules::cities::apply_city_orders(
            &mut projected,
            P0,
            &[crate::Order::SetProduction {
                city: id,
                item: granary,
            }],
            &mut Vec::new(),
        );
        assert_eq!(economy::buy_cost(&projected, &projected.cities[&id]), quote);
        assert_eq!(
            detail
                .options
                .iter()
                .find(|o| o.item == spearman)
                .unwrap()
                .turns,
            14
        );
        assert_eq!(
            detail
                .options
                .iter()
                .find(|o| o.item == granary)
                .unwrap()
                .turns,
            10
        );
    }

    #[test]
    fn bought_settlers_escalate_the_active_build_cost_and_resistance_still_blocks() {
        let mut s = test_state(24, 16);
        // Population 3: the bought Settler leaves 2, so the active Settler stays buildable.
        let id = add_city(&mut s, P0, at(5, 5), 3);
        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        s.player_mut(P0).gold = 1_000;
        crate::rules::cities::apply_city_orders(
            &mut s,
            P0,
            &[
                crate::Order::SetProduction {
                    city: id,
                    item: settler,
                },
                crate::Order::BuyItem {
                    city: id,
                    item: settler,
                },
            ],
            &mut Vec::new(),
        );
        s.player_mut(P0).settlers_trained = 1;
        let v = player_view(&s, P0);
        let detail = city(&v, id).unwrap().detail.as_ref().unwrap();
        assert_eq!(detail.production_cost, Some(120));
        assert_ne!(detail.turns_to_complete, Some(1));
        let option = detail.options.iter().find(|o| o.item == settler).unwrap();
        assert_eq!(option.cost, 120);
        assert!(option.turns > 1);
        assert!(
            option
                .buy_blocker
                .as_ref()
                .unwrap()
                .contains("already bought")
        );
        s.cities.get_mut(&id).unwrap().resistance = 2;
        let v = player_view(&s, P0);
        let detail = city(&v, id).unwrap().detail.as_ref().unwrap();
        assert_eq!(detail.turns_to_complete, None);
        assert!(detail.options.iter().all(|o| o.turns == -1));
    }

    #[test]
    fn fully_funded_research_takes_one_turn_without_science_income() {
        let cost_of = |s: &GameState, tech| economy::tech_cost(s, P0, tech).total;
        let irrigation = cost_of(&test_state(24, 16), TechId::Irrigation);
        for stored in [irrigation, irrigation + 5] {
            let mut s = test_state(24, 16);
            let city = add_city(&mut s, P0, at(5, 5), 1);
            s.cities.get_mut(&city).unwrap().is_capital = false;
            s.player_mut(P0).science_stored = stored;
            let v = player_view(&s, P0);
            assert_eq!(v.economy.science_per_turn.total, 0);
            assert_eq!(
                v.research
                    .available
                    .iter()
                    .find(|o| o.tech == TechId::Irrigation)
                    .unwrap()
                    .turns,
                Some(1)
            );
            // Another tech is funded the same way if the bank covers it, else it never arrives.
            assert_eq!(
                v.research
                    .available
                    .iter()
                    .find(|o| o.tech == TechId::Masonry)
                    .unwrap()
                    .turns,
                (stored >= cost_of(&s, TechId::Masonry)).then_some(1)
            );
            crate::rules::cities::apply_city_orders(
                &mut s,
                P0,
                &[crate::Order::SetResearch {
                    tech: TechId::Irrigation,
                }],
                &mut Vec::new(),
            );
            assert_eq!(player_view(&s, P0).research.turns_left, Some(1));
            crate::rules::cities::process_cities(&mut s, &mut Vec::new());
            crate::rules::test_support::process_research(&mut s, &mut Vec::new());
            assert!(s.player(P0).techs.contains(&TechId::Irrigation));
            assert_eq!(s.player(P0).science_stored, stored - irrigation);
        }
    }

    #[test]
    fn growth_and_production_turns() {
        let mut s = test_state(24, 16);
        let pos = at(5, 5);
        let id = add_city(&mut s, P0, pos, 2);
        // Two forest tiles (food 1, prod 2) outscore grassland under Balanced focus.
        let forests: Vec<Hex> = pos.ring(1).into_iter().take(2).collect();
        for h in &forests {
            s.map.get_mut(*h).unwrap().terrain = Terrain::Forest;
        }
        {
            let c = s.cities.get_mut(&id).unwrap();
            c.food_stored = 10;
            c.production_stored = 12;
            c.producing = Some(ProductionItem::Building {
                building: BuildingKind::Granary,
            });
            c.tiles_claimed = 2;
        }
        visibility::update_explored(&mut s);

        let v = player_view(&s, P0);
        let d = city(&v, id).unwrap().detail.clone().unwrap();
        // Ring 1 is all worked. Food: center 2 + grassland 2 + forests 1 + 1 + four grassland
        // 8 = 14; production: center 1 + forests 2 + 2 + capital 2 = 7.
        assert_eq!(d.yields.total.food, 14);
        assert_eq!(d.yields.total.production, 7);
        assert_eq!(d.yields.worked.len(), 6);
        // Threshold 15 + 8 = 23; surplus 14 - 4 = 10; (23 - 10) / 10 rounded up = 2.
        assert_eq!(d.growth_threshold, 46);
        assert_eq!(d.turns_to_grow, Some(4));
        // Granary 50, 12 stored, 7 per turn: 38 / 7 rounded up = 6.
        assert_eq!(d.production_cost, Some(50));
        assert_eq!(d.turns_to_complete, Some(6));
        // Switzerland buy a separate full-price Granary: 50 * 1.75 = 87 (rounded down).
        assert_eq!(d.buy_cost, Some(87));
        // The next growth claims a worked ring-2 grassland tile.
        let claim = d.next_claim.clone().unwrap();
        assert_eq!(claim.tile.distance(pos), 2);
        assert_eq!((claim.yields.food, claim.worked), (2, true));

        let turns_for = |item: ProductionItem| {
            d.options
                .iter()
                .find(|o| o.item == item)
                .map(|o| (o.cost, o.turns))
        };
        let granary = ProductionItem::Building {
            building: BuildingKind::Granary,
        };
        let spearman = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let market = ProductionItem::Building {
            building: BuildingKind::Market,
        };
        assert_eq!(turns_for(granary), Some((50, 6)), "counts stored progress");
        assert_eq!(
            turns_for(spearman),
            Some((80, 12)),
            "the Granary's progress stays banked with it; a Spearman starts from its own"
        );
        assert_eq!(turns_for(market), None, "needs Exchange");
        assert!(
            turns_for(ProductionItem::Unit {
                unit: UnitKind::Pikeman
            })
            .is_none()
        );

        // Starving city: no growth ETA. Resistance: no output, so no production ETA.
        {
            let c = s.cities.get_mut(&id).unwrap();
            c.population = 5;
            c.resistance = 2;
        }
        let v = player_view(&s, P0);
        let d = city(&v, id).unwrap().detail.clone().unwrap();
        assert_eq!(d.turns_to_grow, None);
        assert_eq!(d.turns_to_complete, None);
        assert_eq!(d.resistance, 2);
        assert!(d.options.iter().all(|o| o.turns == -1));
    }

    #[test]
    fn economy_and_army_are_public() {
        let mut s = test_state(24, 16);
        add_city(&mut s, P0, at(3, 3), 3);
        add_city(&mut s, P2, at(15, 10), 5);
        let v = player_view(&s, P0);
        assert_eq!(v.players[2].economy, scoring::economy_value(&s, P2));
        assert_eq!(v.players[0].economy, scoring::economy_value(&s, P0));
        assert_eq!(v.players[2].army, scoring::army_strength(&s, P2));
        assert_eq!(v.players[2].vp, 0);
        assert!(v.players[2].vp_sources.is_empty());
    }

    #[test]
    fn standings_sum_teams() {
        let mut s = test_state(24, 16);
        crate::missions::fixture::score(&mut s, P1, 2);
        s.turn = 42;
        let v = player_view(&s, P0);
        assert_eq!(v.standings.len(), 7);
        let team0 = &v.standings[0];
        assert_eq!(team0.members, vec![P0, P1]);
        assert_eq!(team0.vp, 2); // Two missions.
        assert_eq!(team0.target, 20);
        let p3_team = v.standings.iter().find(|t| t.members == vec![P3]).unwrap();
        assert_eq!(p3_team.vp, 0);
        assert_eq!(p3_team.target, 10);
        assert_eq!((v.turn, v.turn_limit), (42, Some(150)));
        assert_eq!((v.winner, v.finished), (None, false));
    }

    #[test]
    fn upgrade_cost_needs_territory_tech_and_gold() {
        let mut s = test_state(24, 16);
        add_city(&mut s, P0, at(3, 3), 1);
        let inside = spawn_unit(&mut s, P0, UnitKind::Phalangite, at(4, 3));
        let outside = spawn_unit(&mut s, P0, UnitKind::Phalangite, at(8, 8));
        let scout = spawn_unit(&mut s, P0, UnitKind::Scout, at(3, 4));
        s.players[0].gold = 200;
        let cost = |s: &GameState, id| unit(&player_view(s, P0), id).unwrap().upgrade_cost;

        assert_eq!(cost(&s, inside), None, "needs Feudalism");
        s.players[0].techs.insert(TechId::Feudalism);
        // In this fixture the Phalangite already paid the Iron the Pikeman needs.
        // 2 x (76 - 55) = 42, doubled for Standard costs.
        assert_eq!(cost(&s, inside), Some(84));
        assert_eq!(cost(&s, outside), None, "outside own territory");
        assert_eq!(cost(&s, scout), None, "nothing to upgrade to");
        s.players[0].gold = 83;
        assert_eq!(cost(&s, inside), None, "not enough gold");
    }

    #[test]
    fn economy_and_research() {
        let mut s = test_state(24, 16);
        add_city(&mut s, P0, at(3, 3), 2);
        for kind in [UnitKind::Spearman, UnitKind::Spearman, UnitKind::Archer] {
            spawn_unit(&mut s, P0, kind, at(3, 3));
        }
        s.players[0].gold = 33;
        s.players[0].science_stored = 5;
        s.players[0].researching = Some(TechId::Irrigation);
        s.players[2].techs.insert(TechId::Irrigation);
        let v = player_view(&s, P0);

        assert_eq!(v.economy.gold, 33);
        assert_eq!(v.economy.upkeep, 3, "3 Swiss military units, 2 free");
        let income = economy::player_income(&s, P0);
        assert_eq!(v.economy.gold_per_turn, income.gold);
        // Science: pop 2 / 2 + 2 from the capital = 3 per turn.
        assert_eq!(v.economy.science_per_turn.total, 3);

        let r = &v.research;
        assert_eq!(r.current, Some(TechId::Irrigation));
        // The listed cost: another empire knows it, but no road joins you.
        let irrigation = data::tech_stats(s.setup.rule_experiments, TechId::Irrigation).cost;
        assert_eq!(r.cost, Some(irrigation));
        assert_eq!(r.turns_left, Some((irrigation - 5 + 2) / 3));
        assert!(
            r.known
                .iter()
                .all(|t| !crate::eras::in_tree(s.setup.rule_experiments, *t)),
            "nothing researched yet"
        );
        // The strict gate: only the five Ancient techs, nothing from the Classical era.
        let avail: Vec<TechId> = r.available.iter().map(|t| t.tech).collect();
        assert_eq!(
            avail,
            vec![
                TechId::Irrigation,
                TechId::BronzeWorking,
                TechId::Masonry,
                TechId::Currency,
                TechId::Writing
            ]
        );
        let bronze = data::tech_stats(s.setup.rule_experiments, TechId::BronzeWorking).cost;
        assert_eq!(r.available[1].cost.total, bronze);
        assert_eq!(r.available[1].turns, Some((bronze - 5 + 2) / 3));
        assert!(r.available.iter().all(|t| t.researchable && t.era == 0));
        assert_eq!((r.era, r.era_name.as_str()), (0, "Ancient"));
        assert_eq!((r.era_total, r.era_known), (6, 0));
        let locked = r
            .catalog
            .iter()
            .find(|t| t.tech == TechId::Mathematics)
            .unwrap();
        assert!(!locked.researchable);
        assert_eq!(locked.era, 1);

        s.players[0].techs.insert(TechId::BronzeWorking);
        let v = player_view(&s, P0);
        assert!(
            !v.research
                .available
                .iter()
                .any(|t| t.tech == TechId::BronzeWorking),
            "a known tech is no longer offered"
        );
        let writing = v
            .research
            .available
            .iter()
            .find(|t| t.tech == TechId::Writing)
            .unwrap();
        assert!(writing.researchable, "Writing has no prerequisites");
        assert_eq!(
            v.research
                .known
                .iter()
                .filter(|t| crate::eras::in_tree(s.setup.rule_experiments, **t))
                .collect::<Vec<_>>(),
            [&TechId::BronzeWorking]
        );
        assert_eq!((v.research.era_total, v.research.era_known), (6, 1));
    }

    #[test]
    fn view_is_deterministic() {
        let mut s = test_state(24, 16);
        add_city(&mut s, P0, at(3, 3), 2);
        add_city(&mut s, P2, at(7, 4), 2);
        spawn_unit(&mut s, P2, UnitKind::Spearman, at(6, 3));
        visibility::update_explored(&mut s);
        let a = serde_json::to_string(&player_view(&s, P0)).unwrap();
        let b = serde_json::to_string(&player_view(&s.clone(), P0)).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn performance_full_size_map() {
        let mut s = test_state(data::MAP_WIDTH, data::MAP_HEIGHT);
        // 30 cities spread over 8 empires, 80 units.
        let mut n = 0;
        for row in 0..5 {
            for col in 0..6 {
                let owner = PlayerId((n % 8) as u8);
                add_city(&mut s, owner, at(3 + col * 8, 3 + row * 6), 1 + n % 6);
                n += 1;
            }
        }
        for i in 0..80 {
            let owner = PlayerId((i % 8) as u8);
            let kind = UnitKind::ALL[(i % 5) as usize];
            spawn_unit(&mut s, owner, kind, at((i * 7) % 48, (i * 5) % 32));
        }
        visibility::update_explored(&mut s);
        let start = std::time::Instant::now();
        let runs = 20u32;
        let mut units = 0;
        for p in 0..runs {
            units += player_view(&s, PlayerId((p % 8) as u8)).units.len();
        }
        let per_view = start.elapsed() / runs;
        println!("player_view on 48x32, 30 cities, 80 units: {per_view:?} per view");
        assert!(units > 0);
    }

    #[test]
    fn every_empires_gold_is_public_to_every_viewer() {
        let mut s = test_state(12, 12);
        s.players[0].gold = 123;
        s.players[1].gold = 456;
        s.players[2].gold = 789;
        for viewer in [P0, P1, P2] {
            let v = player_view(&s, viewer);
            let gold = |p: PlayerId| v.players.iter().find(|x| x.id == p).unwrap().gold;
            assert_eq!(
                [gold(P0), gold(P1), gold(P2)],
                [123, 456, 789],
                "viewer {viewer:?}"
            );
        }
        s.players[2].alive = false;
        let v = player_view(&s, P0);
        assert_eq!(
            v.players.iter().find(|x| x.id == P2).unwrap().gold,
            0,
            "the dead hold nothing"
        );
    }

    #[test]
    fn observer_view_preserves_pillaged_and_blocked_tiles() {
        let mut s = test_state(20, 14);
        add_city(&mut s, P0, at(3, 3), 2);
        let p2_city = at(15, 10);
        add_city(&mut s, P2, p2_city, 2);

        let pillaged_hex = at(16, 10);
        let blocked_hex = at(14, 10);
        let friendly_hex = at(15, 9);
        let empty_owned_hex = at(15, 11);

        let tile = s.map.get_mut(pillaged_hex).unwrap();
        tile.resource = Some(crate::Resource::Wheat);
        tile.improved = true;
        tile.pillaged = true;

        // P3 is at War with P2, while P0 has no vision near P2's territory.
        spawn_unit(&mut s, P3, UnitKind::Spearman, blocked_hex);
        spawn_unit(&mut s, P2, UnitKind::Spearman, friendly_hex);
        visibility::update_explored(&mut s);

        let idx = |hex: Hex| s.map.index(hex).unwrap();

        let god = observer_view(&s);
        let god_pillaged = &god.tiles[idx(pillaged_hex)];
        assert!(god_pillaged.visible && god_pillaged.explored);
        assert!(
            god_pillaged
                .improvement
                .as_ref()
                .is_some_and(|i| i.pillaged),
            "observer God view must expose pillaged improvements"
        );
        assert!(
            god.tiles[idx(blocked_hex)].blocked,
            "observer God view must mark enemy-occupied owned tiles as blocked"
        );
        assert!(
            !god.tiles[idx(friendly_hex)].blocked,
            "friendly military units must not block their own tile"
        );
        assert!(
            !god.tiles[idx(empty_owned_hex)].blocked,
            "unoccupied owned tiles must not be blocked"
        );
        assert!(
            !god.tiles[idx(p2_city)].blocked,
            "city centres must not be blocked"
        );

        // Faction views retain normal fog-of-war boundaries.
        let p0_view = player_view(&s, P0);
        let p0_pillaged = &p0_view.tiles[idx(pillaged_hex)];
        assert!(!p0_pillaged.explored && !p0_pillaged.visible);
        assert!(p0_pillaged.improvement.is_none());
        assert!(!p0_pillaged.blocked);
        let p0_blocked = &p0_view.tiles[idx(blocked_hex)];
        assert!(!p0_blocked.explored && !p0_blocked.visible);
        assert!(!p0_blocked.blocked);

        // The owning faction still sees its own pillaged and blocked tiles.
        let p2_view = player_view(&s, P2);
        assert!(
            p2_view.tiles[idx(pillaged_hex)]
                .improvement
                .as_ref()
                .is_some_and(|i| i.pillaged)
        );
        assert!(p2_view.tiles[idx(blocked_hex)].blocked);
    }

    #[test]
    fn fertilizer_forecast_matches_the_works_and_only_highlights_working_farms() {
        let mut s = test_state(12, 12);
        s.setup.industry = true;
        s.setup.rule_experiments.industry = true;
        s.player_mut(P0).techs.extend(TechId::ALL);
        let center = at(5, 5);
        let id = add_city(&mut s, P0, center, 8);
        economy::install_building(s.cities.get_mut(&id).unwrap(), BuildingKind::Mill);
        let [wheat, farm, pillaged, ..] = center.neighbors();
        for h in [wheat, farm, pillaged] {
            s.map.get_mut(h).unwrap().improved = true;
        }
        s.map.get_mut(wheat).unwrap().resource = Some(crate::Resource::Wheat);
        s.map.get_mut(pillaged).unwrap().pillaged = true;
        visibility::update_explored(&mut s);
        let v = player_view(&s, P0);
        let before = city(&v, id).unwrap().detail.as_ref().unwrap();
        let option = before
            .options
            .iter()
            .find(|o| {
                o.item
                    == ProductionItem::Building {
                        building: BuildingKind::FertilizerWorks,
                    }
            })
            .unwrap();
        assert!(option.resource_blocker.is_some());
        assert_eq!(option.fertilizer_food, Some(4));
        assert_eq!(option.fertilizer_farms.len(), 2);
        for h in [wheat, farm] {
            assert!(option.fertilizer_farms.contains(&h));
        }
        s.map.get_mut(center).unwrap().resource = Some(crate::Resource::Niter);
        economy::install_building(
            s.cities.get_mut(&id).unwrap(),
            BuildingKind::FertilizerWorks,
        );
        let after = player_view(&s, P0);
        for (h, bonus) in [(wheat, 2), (farm, 2), (pillaged, 0)] {
            assert_eq!(
                after.tile(h).unwrap().improvement.unwrap().fertilizer_food,
                bonus
            );
        }
        let detail = city(&after, id).unwrap().detail.as_ref().unwrap();
        assert!(
            detail
                .yields
                .sources
                .iter()
                .any(|line| line.label.starts_with("Fertilizer Works") && line.yields.food == 4)
        );
        let repair = detail
            .options
            .iter()
            .filter_map(|o| o.improvement.as_ref())
            .find(|imp| imp.tile == pillaged)
            .unwrap();
        assert_eq!(repair.gain.food, 3);
    }

    #[test]
    fn bare_terrain_improvements_never_report_upgraded_or_railways_in_view() {
        let mut s = test_state(12, 12);
        let city_hex = at(5, 5);
        add_city(&mut s, P0, city_hex, 2);
        let bare_farm = at(6, 5);
        let wheat_farm = at(4, 5);
        let bare_mine = at(5, 6);
        let iron_mine = at(5, 4);
        for hex in [bare_farm, wheat_farm, bare_mine, iron_mine] {
            s.map.get_mut(hex).unwrap().owner = Some(P0);
        }
        {
            let t = s.map.get_mut(bare_farm).unwrap();
            t.terrain = Terrain::Grassland;
            t.resource = None;
            t.improved = true;
            t.terrain_improvement = Some(ImprovementKind::Farm);
        }
        {
            let t = s.map.get_mut(wheat_farm).unwrap();
            t.terrain = Terrain::Grassland;
            t.resource = Some(crate::Resource::Wheat);
            t.improved = true;
            t.terrain_improvement = None;
        }
        {
            let t = s.map.get_mut(bare_mine).unwrap();
            t.terrain = Terrain::Hills;
            t.resource = None;
            t.improved = true;
            t.terrain_improvement = Some(ImprovementKind::Mine);
        }
        {
            let t = s.map.get_mut(iron_mine).unwrap();
            t.terrain = Terrain::Hills;
            t.resource = Some(crate::Resource::Iron);
            t.improved = true;
            t.terrain_improvement = None;
        }
        let techs = &mut s.player_mut(P0).techs;
        techs.insert(TechId::Irrigation);
        techs.insert(TechId::CropRotation);
        techs.insert(TechId::BronzeWorking);
        techs.insert(TechId::IronWorking);
        techs.insert(TechId::SteamPower);
        visibility::update_explored(&mut s);

        let v = player_view(&s, P0);
        let idx = |hex: Hex| s.map.index(hex).unwrap();

        let bf = v.tiles[idx(bare_farm)].improvement.as_ref().unwrap();
        assert_eq!(bf.kind, ImprovementKind::Farm);
        assert!(!bf.upgraded, "bare Farm stays Farm after Crop Rotation");
        assert!(!bf.railways);

        let wf = v.tiles[idx(wheat_farm)].improvement.as_ref().unwrap();
        assert_eq!(wf.kind, ImprovementKind::Farm);
        assert!(wf.upgraded, "Wheat Farm upgrades to Irrigated Farm");

        let bm = v.tiles[idx(bare_mine)].improvement.as_ref().unwrap();
        assert_eq!(bm.kind, ImprovementKind::Mine);
        assert!(!bm.upgraded, "bare-Hill Mine stays Mine after Iron Working");
        assert!(!bm.railways, "bare-Hill Mine does not get Railways flag");

        let im = v.tiles[idx(iron_mine)].improvement.as_ref().unwrap();
        assert_eq!(im.kind, ImprovementKind::Mine);
        assert!(im.upgraded, "Iron Mine upgrades to Deep Mine");
        assert!(im.railways, "Iron Mine gets Railways flag");
    }

    #[test]
    fn movement_path_with_early_returns_match_passability_and_borders() {
        let mut setup = GameSetup::all_ai(41);
        setup.players.truncate(2);
        setup.width = 14;
        setup.height = 10;
        let mut s = crate::new_game(&setup);
        for t in &mut s.map.tiles {
            t.terrain = Terrain::Plains;
            t.owner = None;
            t.city = None;
            t.river = 0;
        }
        let from = Hex::from_offset(3, 4);
        let mountain = Hex::from_offset(5, 4);
        let coast = Hex::from_offset(4, 4);
        let foreign_inner = Hex::from_offset(9, 4);
        let foreign_outer = Hex::from_offset(8, 4);
        s.map.get_mut(mountain).unwrap().terrain = Terrain::Mountains;
        s.map.get_mut(coast).unwrap().terrain = Terrain::Coast;
        for h in foreign_inner.within_iter(1) {
            if let Some(t) = s.map.get_mut(h) {
                t.owner = Some(P1);
            }
        }
        let tile_count = s.map.tiles.len();
        for i in 0..tile_count {
            s.player_mut(P0).explored.set(i);
        }
        visibility::update_explored(&mut s);

        let v = player_view(&s, P0);
        let entry = v.entry_table(P0, UnitKind::Spearman);

        // `from == to`: on-map returns empty path, off-map returns None.
        assert_eq!(v.movement_path_with(&entry, from, from), Some(Vec::new()));
        let off_map = Hex::from_offset(-1, -1);
        assert_eq!(v.movement_path_with(&entry, off_map, off_map), None);

        // Impassable destinations (Mountain, and Coast without Currency).
        assert_eq!(v.movement_path_with(&entry, from, mountain), None);
        assert_eq!(v.movement_path_with(&entry, from, coast), None);

        // `open_from && !open_to`: Peace borders block entry from open land.
        assert_eq!(v.movement_path_with(&entry, from, foreign_outer), None);

        // `!open_from`: a unit trapped in foreign land can still egress step-by-step.
        let egress = v.movement_path_with(&entry, foreign_inner, foreign_outer);
        assert!(
            egress.is_some(),
            "egress from deeper foreign tile toward open land must still succeed"
        );

        // With the embarkation tech, Coast becomes passable.
        s.player_mut(P0).techs.insert(crate::data::EMBARK_TECH);
        let v_embark = player_view(&s, P0);
        let entry_embark = v_embark.entry_table(P0, UnitKind::Spearman);
        assert!(
            v_embark
                .movement_path_with(&entry_embark, from, coast)
                .is_some(),
            "Coast destination must succeed once EMBARK_TECH enables embarkation"
        );
    }

    #[test]
    fn tactical_view_matches_decisions_on_combat_fields_and_shared_diplomacy_invalidates() {
        let mut setup = GameSetup::all_ai(77);
        setup.players.truncate(2);
        let mut s = crate::new_game(&setup);
        visibility::update_explored(&mut s);

        let full_pub = public_view(&s);
        let decisions = player_view_detail(&s, P0, &full_pub, ViewDetail::Decisions);
        let tact_pub = tactical_public_view(&s);
        let mut tact = tactical_view(&s, P0, &tact_pub);

        assert_eq!(*tact.tiles, *decisions.tiles);
        assert_eq!(tact.units, decisions.units);
        assert_eq!(tact.cities.len(), decisions.cities.len());
        for (tc, dc) in tact.cities.iter().zip(decisions.cities.iter()) {
            assert_eq!(tc.id, dc.id);
            assert_eq!(tc.pos, dc.pos);
            assert_eq!(tc.owner, dc.owner);
            assert_eq!(tc.hp, dc.hp);
            assert_eq!(tc.walls, dc.walls);
            assert_eq!(tc.detail.is_some(), dc.detail.is_some());
        }
        assert_eq!(tact.economy.gold, decisions.economy.gold);
        assert_eq!(tact.research.known, decisions.research.known);
        assert_eq!(tact.at_war(P0, P1), decisions.at_war(P0, P1));
        assert_eq!(tact.allied(P0, P1), decisions.allied(P0, P1));
        let (t0, t1) = (tact.team_of(P0), tact.team_of(P1));
        assert_eq!(
            tact.diplomacy.has_open_borders(t0, t1),
            decisions.diplomacy.has_open_borders(t0, t1)
        );

        // Populate SharedDiplomacy lookup cache, then mutate via DerefMut and verify invalidation.
        assert!(!tact.diplomacy.has_open_borders(t0, t1));
        tact.diplomacy
            .open_borders
            .push(crate::diplomacy::pair(t0, t1));
        assert!(
            tact.diplomacy.has_open_borders(t0, t1),
            "mutating SharedDiplomacy must invalidate its cached open_borders bitmask"
        );
        let before_war = tact.at_war(P0, P1);
        for rel in &mut tact.diplomacy.relations {
            if (rel.a == t0 && rel.b == t1) || (rel.a == t1 && rel.b == t0) {
                rel.state = if before_war {
                    crate::diplomacy::RelationState::Peace
                } else {
                    crate::diplomacy::RelationState::War
                };
            }
        }
        assert_eq!(
            tact.at_war(P0, P1),
            !before_war,
            "mutating SharedDiplomacy relations must invalidate its cached war bitmask"
        );
    }

    #[test]
    fn decisions_view_preserves_ai_fields_and_omits_ui_only_wave4_fields() {
        let mut setup = GameSetup::all_ai(88);
        setup.players.truncate(2);
        let mut s = crate::new_game(&setup);
        visibility::update_explored(&mut s);

        let pub_v = public_view(&s);
        let full = player_view_detail(&s, P0, &pub_v, ViewDetail::Full);
        let dec = player_view_detail(&s, P0, &pub_v, ViewDetail::Decisions);

        // DiplomacyView::exploration omitted (zeroed) on Decisions.
        assert_eq!(dec.diplomacy.exploration.native_land, 0);
        assert_eq!(dec.diplomacy.exploration.borrowed_current, 0);

        // TechOption: total cost and missing_prerequisites preserved; parts and prerequisites omitted.
        assert_eq!(dec.research.catalog.len(), full.research.catalog.len());
        for (dt, ft) in dec
            .research
            .catalog
            .iter()
            .zip(full.research.catalog.iter())
        {
            assert_eq!(dt.tech, ft.tech);
            assert_eq!(dt.cost.total, ft.cost.total);
            assert_eq!(dt.missing_prerequisites, ft.missing_prerequisites);
            assert!(dt.cost.parts.is_empty());
            assert!(dt.prerequisites.is_empty());
        }

        // CityDetail: yields.worked preserved; next_claim and option yields.worked omitted.
        let fc = full
            .cities
            .iter()
            .find(|c| c.owner == P0)
            .and_then(|c| c.detail.as_ref())
            .expect("full view has own city detail");
        let dc = dec
            .cities
            .iter()
            .find(|c| c.owner == P0)
            .and_then(|c| c.detail.as_ref())
            .expect("decisions view has own city detail");
        assert_eq!(dc.yields.worked, fc.yields.worked);
        assert_eq!(dc.yields.total, fc.yields.total);
        assert!(dc.next_claim.is_none());
        assert_eq!(dc.options.len(), fc.options.len());
        for (do_, fo) in dc.options.iter().zip(fc.options.iter()) {
            assert_eq!(do_.item, fo.item);
            assert_eq!(do_.cost, fo.cost);
            assert_eq!(do_.buy_cost, fo.buy_cost);
            assert_eq!(do_.buy_block, fo.buy_block);
            assert_eq!(do_.no_room, fo.no_room);
            assert_eq!(do_.yields.total, fo.yields.total);
            assert!(do_.yields.worked.is_empty());
        }
    }

    #[test]
    fn packed_tiles_invalidates_on_edit_and_slim_city_clears_detail() {
        let mut setup = GameSetup::all_ai(42);
        setup.players.truncate(2);
        let mut s = crate::new_game(&setup);
        visibility::update_explored(&mut s);

        let mut v = player_view(&s, P0);
        let (packed_before, has_roads_before) = v.tiles.packed_tiles();
        let target_idx = v
            .tiles
            .iter()
            .position(|t| t.terrain == Some(Terrain::Grassland) && t.road == 0)
            .expect("grassland without road");
        assert_eq!(packed_before[target_idx] & PACKED_ROAD, 0);
        let _ = has_roads_before;

        // Mutating a tile through DerefMut must invalidate both packed_tiles and terrain_map.
        v.tiles[target_idx].road = 1;
        let (packed_after, has_roads_after) = v.tiles.packed_tiles();
        assert!(has_roads_after);
        assert_ne!(packed_after[target_idx] & PACKED_ROAD, 0);

        let own_city = v
            .cities
            .iter()
            .find(|c| c.owner == P0 && c.detail.is_some())
            .expect("own city with detail");
        let slim = own_city.slim_for_combat();
        assert!(slim.detail.is_none());
        assert_eq!(slim.id, own_city.id);
        assert_eq!(slim.pos, own_city.pos);
        assert_eq!(slim.population, own_city.population);
    }

    #[test]
    fn production_for_with_banked_matches_production_for() {
        let mut setup = GameSetup::all_ai(51);
        setup.players.truncate(2);
        let mut s = crate::new_game(&setup);
        let city = s.cities.values_mut().find(|c| c.owner == P0).unwrap();
        let spear = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let granary = ProductionItem::Building {
            building: BuildingKind::Granary,
        };
        // Unassigned city with banked progress + assigned city with active item.
        city.producing = None;
        city.production_stored = 17;
        city.production_banked.push(crate::state::BankedProduction {
            item: granary,
            progress: 9,
        });
        for item in [spear, granary] {
            assert_eq!(
                city.production_for_with_banked(item, city.banked(item)),
                city.production_for(item)
            );
        }
        city.producing = Some(spear);
        for item in [spear, granary] {
            assert_eq!(
                city.production_for_with_banked(item, city.banked(item)),
                city.production_for(item)
            );
        }
    }

    #[test]
    fn public_diplomacy_cache_matches_direct_diplomacy_view() {
        let mut setup = GameSetup::all_ai(63);
        setup.players.truncate(3);
        let mut s = crate::new_game(&setup);
        visibility::update_explored(&mut s);
        let pub_v = public_view(&s);
        for p in &s.players {
            let via_pub = player_view_with(&s, p.id, &pub_v).diplomacy;
            let direct = crate::diplomacy::view_detail(&s, p.id, true);
            assert_eq!(*via_pub, direct, "diplomacy view mismatch for {:?}", p.id);
        }
    }

    #[test]
    fn shared_tile_views_packed_caches_invalidate_on_edit() {
        let mut setup = GameSetup::all_ai(71);
        setup.players.truncate(2);
        let mut s = crate::new_game(&setup);
        visibility::update_explored(&mut s);
        let mut v = player_view(&s, PlayerId(0));
        let fresh = SharedTileViews::from(v.tiles.to_vec());
        assert_eq!(v.tiles.packed_tiles(), fresh.packed_tiles());
        assert_eq!(v.tiles.packed_owners(), fresh.packed_owners());
        for (t, &o) in v.tiles.iter().zip(v.tiles.packed_owners().iter()) {
            assert_eq!(o, t.owner.map_or(PACKED_NO_OWNER, |p| u16::from(p.0)));
        }
        v.tiles[0].owner = Some(PlayerId(1));
        v.tiles[0].road = 1;
        assert_eq!(v.tiles.packed_owners()[0], 1);
        assert_ne!(v.tiles.packed_tiles().0[0] & PACKED_ROAD, 0);
        assert!(v.tiles.packed_tiles().1);
    }

    #[test]
    fn movement_path_with_roaded_coast_matches_tie_break_on_open_and_egress() {
        let setup = GameSetup::all_ai(7_000_001);
        let hexes = [
            Hex::new(0, 0),
            Hex::new(1, 0),
            Hex::new(0, 1),
            Hex::new(1, 1),
        ];

        for egress_start in [false, true] {
            let mut s = crate::new_game(&setup);
            s.player_mut(P0).techs.insert(TechId::Sailing);
            for h in hexes {
                let idx = s.map.index(h).expect("tile in bounds");
                let t = &mut s.map.tiles[idx];
                t.terrain = if h == Hex::new(0, 1) {
                    Terrain::Coast
                } else {
                    Terrain::Grassland
                };
                t.owner = if egress_start && h == Hex::new(0, 0) {
                    Some(P1)
                } else {
                    None
                };
                t.road = if h == Hex::new(0, 1) {
                    crate::roads::NODE
                } else {
                    0
                };
                t.river = 0;
                s.player_mut(P0).explored.set(idx);
            }
            s.map.roaded = true;

            // Round-trip through JSON and `check_state`, matching save loading.
            let json = serde_json::to_string(&s).expect("state serializes");
            let loaded: GameState = serde_json::from_str(&json).expect("state deserializes");
            crate::validation::check_state(&loaded).expect("saved state is valid");

            let v = player_view(&loaded, P0);
            let entry = v.entry_table(P0, UnitKind::Spearman);
            assert_eq!(
                entry.can_enter(&v, v.tile(Hex::new(0, 0)).unwrap().owner),
                !egress_start,
                "start tile openness must match egress_start={egress_start}"
            );
            let path = v.movement_path(P0, UnitKind::Spearman, Hex::new(0, 0), Hex::new(1, 1));
            assert_eq!(
                path,
                Some(vec![Hex::new(0, 1), Hex::new(1, 1)]),
                "road-marked Coast must cost 256 (egress_start={egress_start})"
            );
        }
    }

    #[test]
    fn decisions_view_matches_full_on_no_room_for_crowded_city_and_full_hangar() {
        for faction in [Faction::Athens, Faction::Inca] {
            let mut setup = GameSetup::all_ai(7);
            setup.players.truncate(2);
            setup.players[0].faction = faction;
            let mut s = crate::game::blank_game(&setup, Map::new(12, 12, Terrain::Grassland));
            let center = Hex::from_offset(5, 5);
            let settler = crate::game::spawn_unit(&mut s, P0, UnitKind::Settler, center);
            let city_id = crate::rules::cities::found_city(&mut s, settler, &mut Vec::new())
                .expect("found city");
            {
                let c = s.cities.get_mut(&city_id).unwrap();
                c.population = 4;
                c.buildings.insert(BuildingKind::Forge);
                c.buildings.insert(BuildingKind::Factory);
            }
            s.player_mut(P0).techs.extend(TechId::ALL);
            s.player_mut(P0).gold = 3000;
            // Provide strategic resources so aircraft and modern units appear as options.
            for (i, h) in center.neighbors().into_iter().enumerate() {
                if let Some(t) = s.map.get_mut(h) {
                    t.owner = Some(P0);
                    t.city = Some(city_id);
                    t.resource = match i {
                        0 => Some(crate::Resource::Iron),
                        1 => Some(crate::Resource::Oil),
                        2 => Some(crate::Resource::Coal),
                        3 => Some(crate::Resource::Niter),
                        _ => None,
                    };
                }
            }
            visibility::update_explored(&mut s);

            let assert_parity = |s: &GameState, label: &str| {
                let pub_v = public_view(s);
                let full = player_view_detail(s, P0, &pub_v, ViewDetail::Full);
                let dec = player_view_detail(s, P0, &pub_v, ViewDetail::Decisions);
                let city = &s.cities[&city_id];
                let fc = full
                    .cities
                    .iter()
                    .find(|c| c.id == city_id)
                    .and_then(|c| c.detail.as_ref())
                    .expect("full city detail");
                let dc = dec
                    .cities
                    .iter()
                    .find(|c| c.id == city_id)
                    .and_then(|c| c.detail.as_ref())
                    .expect("decisions city detail");
                assert_eq!(dc.options.len(), fc.options.len(), "{label}");
                for (do_, fo) in dc.options.iter().zip(fc.options.iter()) {
                    assert_eq!(do_.item, fo.item, "{label}");
                    let expected = economy::placement_blocker(s, city, do_.item).is_some();
                    assert_eq!(fo.no_room, expected, "{label} full {:?}", do_.item);
                    assert_eq!(do_.no_room, fo.no_room, "{label} decisions {:?}", do_.item);
                }
                dc.options.clone()
            };

            // Crowd military tiles only: military blocked, civilian and aircraft still have room.
            for h in std::iter::once(center).chain(center.neighbors()) {
                crate::game::spawn_unit(&mut s, P0, UnitKind::Spearman, h);
            }
            let opts = assert_parity(&s, &format!("{faction:?} military crowded"));
            assert!(
                opts.iter()
                    .any(|o| matches!(o.item, ProductionItem::Unit { unit } if !data::is_aircraft(unit) && data::unit_stats(unit).military) && o.no_room),
                "{faction:?}: military units must report no_room"
            );
            assert!(
                opts.iter().any(|o| matches!(
                    o.item,
                    ProductionItem::Unit {
                        unit: UnitKind::Settler
                    }
                ) && !o.no_room),
                "{faction:?}: civilian unit must still have room"
            );
            assert!(
                opts.iter().any(
                    |o| matches!(o.item, ProductionItem::Unit { unit } if data::is_aircraft(unit))
                        && !o.no_room
                ),
                "{faction:?}: aircraft must still have hangar room"
            );

            // Also crowd civilian tiles and fill the hangar.
            for h in std::iter::once(center).chain(center.neighbors()) {
                crate::game::spawn_unit(&mut s, P0, UnitKind::Settler, h);
            }
            let cap = data::air_base_cap(&s.player(P0).techs);
            for _ in 0..cap {
                crate::rules::air::base_new(&mut s, city_id, UnitKind::Fighter);
            }
            let opts = assert_parity(&s, &format!("{faction:?} all crowded"));
            assert!(
                opts.iter().any(|o| matches!(
                    o.item,
                    ProductionItem::Unit {
                        unit: UnitKind::Settler
                    }
                ) && o.no_room),
                "{faction:?}: civilian unit must report no_room"
            );
            assert!(
                opts.iter().any(
                    |o| matches!(o.item, ProductionItem::Unit { unit } if data::is_aircraft(unit))
                        && o.no_room
                ),
                "{faction:?}: aircraft must report no_room when hangar is full"
            );
            assert!(
                opts.iter()
                    .any(|o| matches!(o.item, ProductionItem::Project { .. }) && !o.no_room),
                "{faction:?}: non-unit options must never report no_room"
            );
        }
    }
}
