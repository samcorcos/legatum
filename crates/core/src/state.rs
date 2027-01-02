use crate::bitset::BitSet;
use crate::data;
use crate::flat_map::FlatMap;
use crate::hex::Hex;
use crate::kind_set::KindSet;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The level of an AI empire, by its name on screen. Every level plays the same AI; Very Easy and
/// Easy handicap its empire and weaken barbarians (`handicap`), and none gets a bonus (pillar 6).
/// Ignored for human players.
///
/// Saves, tapes, online rooms and the app store the names from before 2026-12-31, each one step
/// harder: "Easy" is Very Easy, "Normal" is Easy, "Hard" is Normal. Changing that text would change
/// every state hash.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AiDifficulty {
    #[serde(rename = "Easy")]
    VeryEasy,
    /// The default only because an old save without a level means this one. New games start at Normal.
    #[default]
    #[serde(rename = "Normal")]
    Easy,
    #[serde(rename = "Hard")]
    Normal,
}

impl AiDifficulty {
    pub fn is_easy(&self) -> bool {
        *self == AiDifficulty::Easy
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerSetup {
    pub name: String,
    pub faction: Faction,
    pub team: TeamId,
    pub is_human: bool,
    /// Omitted when Easy, so saves, tapes and state hashes from before difficulty existed are
    /// unchanged.
    #[serde(default, skip_serializing_if = "AiDifficulty::is_easy")]
    pub difficulty: AiDifficulty,
    /// Normal+Search: this Normal AI decides its plans by rollouts on the engine (`legatum_ai::search`).
    /// An AI choice, not a rule: it changes only which orders the seat submits, never a resource
    /// or a price. Ignored unless the seat is an AI at Normal. Omitted when false, so saves, tapes
    /// and hashes from before it existed are unchanged.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub search: bool,
    /// Retired 2026-12-06 (#1018): Normal now uses the 3-layer search stack by default.
    /// Kept on `PlayerSetup` so historical saves and tapes with `"experimental":true`
    /// preserve their canonical JSON hash and replay their recorded turns bit-identically.
    /// New setups leave this false (omitted on serialize); `make_brain` ignores it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub experimental: bool,
}

impl PlayerSetup {
    /// The lobby's Training level: a Normal seat with `search`. An easier seat's `search` does nothing.
    pub fn is_training(&self) -> bool {
        self.search && self.difficulty == AiDifficulty::Normal
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameSetup {
    #[serde(
        default,
        skip_serializing_if = "crate::experiments::RuleExperiments::is_default"
    )]
    pub rule_experiments: crate::experiments::RuleExperiments,
    pub seed: u64,
    pub width: i32,
    pub height: i32,
    pub players: Vec<PlayerSetup>,
    /// None means play until victory. Serde also accepts legacy numeric limits.
    #[serde(default)]
    pub turn_limit: Option<u32>,
    /// Start in the legacy all-war ruleset (no diplomacy state). Only the Proxy benchmark
    /// uses it, so its numbers stay comparable with its all-war calibration. Omitted from
    /// saves when false, so every existing setup, tape and hash is unchanged.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub legacy_all_war: bool,
    /// Civ 6 style barbarian camps (`rules::barbarians`). On for new games; saves and setups
    /// from before barbarians existed have no field and load with them off, and an Off setup
    /// serializes exactly as before, so old tapes and hashes are unchanged.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub barbarians: bool,
    /// The teams with no human seat start in Alliances of two (`GameSetup::ai_alliance_pairs`).
    /// The app's Co-op preset turns it on. Omitted when false, so every existing setup, save,
    /// tape and hash is unchanged.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ai_alliances: bool,
    /// Deals (rules 61, Sam 2026-11-25): Gold in Peace, Alliance and Open Borders offers, Gold
    /// gifts to any met empire not at War, and Open Borders as a third treaty
    /// (`diplomacy::TreatyKind::OpenBorders`). The app turns it on for new games. Off, every
    /// deal is refused and nothing changes; omitted when false, so every existing setup, save,
    /// tape and hash is unchanged.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub deals: bool,
    /// Industry (Beta) (`industry`, #3333): uneven Coal/Oil fields, Steel/Machines industrial
    /// chain, Factory-gated Armour & Aircraft, stripped-yield Workshop line for Egypt, and
    /// contestable road production corridors. Omitted when false, so every existing setup,
    /// save, tape and hash is unchanged.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub industry: bool,
}

impl GameSetup {
    /// Keep established seeded setups and their order pins on the original nine-faction draw.
    /// Egypt and Rome are available through explicit seats, including the app's faction picker.
    fn seeded_faction_pool() -> Vec<Faction> {
        Faction::ALL[..9].to_vec()
    }

    /// The Alliances the AI-only teams start in when `ai_alliances` is on: the teams with no
    /// human seat, put in a seeded order (`rng::seeded_order`, so the same seed gives the same
    /// pairs and the order the seats are listed in doesn't matter), then taken two at a time.
    /// An odd team out stays unallied. Each pair has the lower team id first. Empty when off.
    pub fn ai_alliance_pairs(&self) -> Vec<(TeamId, TeamId)> {
        if !self.ai_alliances || self.legacy_all_war {
            return Vec::new();
        }
        let humans: std::collections::BTreeSet<TeamId> = self
            .players
            .iter()
            .filter(|p| p.is_human)
            .map(|p| p.team)
            .collect();
        let ai_teams: std::collections::BTreeSet<TeamId> = self
            .players
            .iter()
            .map(|p| p.team)
            .filter(|t| !humans.contains(t))
            .collect();
        let ai_teams: Vec<TeamId> = ai_teams.into_iter().collect();
        let order =
            crate::rng::seeded_order(self.seed, &[crate::rng::purpose::AI_ALLIANCES], &ai_teams);
        let (pairs, _odd_team_out) = order.as_chunks::<2>();
        pairs
            .iter()
            .map(|[a, b]| crate::diplomacy::pair(*a, *b))
            .collect()
    }

    /// The standard game: two humans on team 0, six AIs on their own teams.
    pub fn standard(seed: u64, human_factions: [Faction; 2]) -> Self {
        let mut players = vec![
            PlayerSetup {
                name: "Player 1".into(),
                faction: human_factions[0],
                team: TeamId(0),
                is_human: true,
                difficulty: AiDifficulty::Easy,
                search: false,
                experimental: false,
            },
            PlayerSetup {
                name: "Player 2".into(),
                faction: human_factions[1],
                team: TeamId(0),
                is_human: true,
                difficulty: AiDifficulty::Easy,
                search: false,
                experimental: false,
            },
        ];
        // Keep existing seeded rosters stable. Egypt and Rome enter AI seats when explicitly
        // selected or assigned by the app lobby; old simulation pins keep their roster.
        let pool: Vec<_> = Faction::ALL[..9]
            .iter()
            .copied()
            .filter(|f| !human_factions.contains(f))
            .collect();
        for i in 0..6u8 {
            players.push(PlayerSetup {
                name: format!("AI {}", i + 1),
                faction: pool[((seed % pool.len() as u64) as usize + i as usize) % pool.len()],
                team: TeamId(i + 1),
                is_human: false,
                difficulty: AiDifficulty::Normal,
                search: false,
                experimental: false,
            });
        }
        Self {
            seed,
            width: data::MAP_WIDTH,
            height: data::MAP_HEIGHT,
            players,
            turn_limit: None,
            legacy_all_war: false,
            ai_alliances: false,
            deals: false,
            industry: false,
            barbarians: true,
            rule_experiments: Default::default(),
        }
    }

    /// All-AI game with every empire on its own team, for simulations.
    pub fn all_ai(seed: u64) -> Self {
        let pool = Self::seeded_faction_pool();
        let players = (0..8u8)
            .map(|i| PlayerSetup {
                name: format!("AI {}", i + 1),
                faction: pool[((seed % pool.len() as u64) as usize + i as usize) % pool.len()],
                team: TeamId(i),
                is_human: false,
                difficulty: AiDifficulty::Normal,
                search: false,
                experimental: false,
            })
            .collect();
        Self {
            seed,
            width: data::MAP_WIDTH,
            height: data::MAP_HEIGHT,
            players,
            turn_limit: None,
            legacy_all_war: false,
            ai_alliances: false,
            deals: false,
            industry: false,
            barbarians: true,
            rule_experiments: Default::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tile {
    pub terrain: Terrain,
    /// An unexplored ancient ruin. Cleared when a unit first enters.
    pub ruin: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wonder: Option<crate::wonders::Wonder>,
    /// A built Great Work or capturable goal building occupying this tile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub landmark: Option<crate::landmarks::Landmark>,
    pub owner: Option<PlayerId>,
    /// The city whose territory this tile belongs to.
    pub city: Option<CityId>,
    /// A map resource (G11). Omitted when absent, so resource-free maps keep their hashes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource: Option<crate::resources::Resource>,
    /// How much a strategic `resource` held at first (`resources::ground`). Omitted at Medium.
    #[serde(
        default,
        skip_serializing_if = "crate::resources::DepositSize::is_medium"
    )]
    pub deposit_size: crate::resources::DepositSize,
    /// What has been dug out of it. Omitted at 0.
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub dug: i32,
    /// The empire told that it runs out soon (`resources::dig`), so it is told once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub low_warned: Option<PlayerId>,
    /// The strategic resource that ran out here (`resources::dig`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emptied: Option<crate::resources::Resource>,
    /// The tile has been improved by its owning city (`crate::improvements`).
    /// Omitted when false, so old hashes hold.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub improved: bool,
    /// When `improved` is true because a non-resource terrain improvement was built (rather than a
    /// resource improvement), records its kind so revealing a hidden strategic resource beneath it
    /// or transferring ownership never silently turns a mismatched terrain improvement into a free
    /// resource works. Omitted when `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terrain_improvement: Option<ImprovementKind>,
    /// The improvement on this tile has been pillaged (`Order::Pillage`). While pillaged, it
    /// provides no resource yield bonus and no improved-deposit supply bonus until repaired.
    /// Omitted when false, so unpillaged maps keep their hashes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pillaged: bool,
    /// A road here (`crate::roads`): bit d (0..6) links to the neighbour in direction d,
    /// `roads::NODE` marks the tile as road even with no link. 0 = no road. Roads never
    /// leave a tile, whoever owns it. Omitted at 0, so road-free maps keep their hashes.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub road: u8,
    /// River edges along this tile's hex borders (`crate::rivers`): bit d (0..6) marks a river
    /// along the edge shared with the neighbour in direction d (`hex::DIRECTIONS[d]`). Symmetric
    /// across shared edges. Omitted at 0, so river-free maps keep their hashes.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub river: u8,
}

impl Tile {
    pub fn new(terrain: Terrain) -> Self {
        Self {
            terrain,
            ruin: false,
            wonder: None,
            landmark: None,
            owner: None,
            city: None,
            resource: None,
            deposit_size: Default::default(),
            dug: 0,
            low_warned: None,
            emptied: None,
            improved: false,
            terrain_improvement: None,
            pillaged: false,
            road: 0,
            river: 0,
        }
    }

    pub fn is_road(&self) -> bool {
        self.road != 0
    }

    pub fn has_river(&self) -> bool {
        self.river != 0
    }

    pub fn has_river_edge(&self, dir: usize) -> bool {
        (self.river & (1 << (dir % 6))) != 0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Map {
    pub width: i32,
    pub height: i32,
    /// Row-major, odd-r offset: index = row * width + col.
    pub tiles: Vec<Tile>,
    /// Where the Yam Relay Station's road network is rooted: the first Station's city tile
    /// (`crate::roads`). Omitted when `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub road_hub: Option<Hex>,
    /// Whether any tile carries a road (Station roads or a city's Roadworks). Omitted when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub roaded: bool,
    /// Line-of-sight footprints already worked out on this map (`visibility::SightMemo`),
    /// shared by clones. Never serialized or compared; every entry is checked against the
    /// terrain it was computed from before it is reused.
    #[serde(skip)]
    pub(crate) sight: crate::visibility::SightMemo,
}

impl Map {
    pub fn new(width: i32, height: i32, fill: Terrain) -> Self {
        Self {
            width,
            height,
            tiles: vec![Tile::new(fill); (width * height) as usize],
            road_hub: None,
            roaded: false,
            sight: Default::default(),
        }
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
    pub fn contains(&self, h: Hex) -> bool {
        self.index(h).is_some()
    }

    #[inline]
    pub fn get(&self, h: Hex) -> Option<&Tile> {
        self.index(h).map(|i| &self.tiles[i])
    }

    #[inline]
    pub fn get_mut(&mut self, h: Hex) -> Option<&mut Tile> {
        self.index(h).map(|i| &mut self.tiles[i])
    }

    #[inline]
    pub fn hex_at(&self, index: usize) -> Hex {
        let i = index as i32;
        Hex::from_offset(i % self.width, i / self.width)
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.tiles.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }

    /// Every hex in index order.
    pub fn hexes(&self) -> impl Iterator<Item = Hex> + '_ {
        (0..self.tiles.len()).map(|i| self.hex_at(i))
    }

    /// Movement cost for a land unit entering `h`, or `None` if impassable or off-map. A road
    /// tile costs 1 whatever its terrain (`crate::roads`).
    #[inline]
    pub fn move_cost(&self, h: Hex) -> Option<i32> {
        self.index(h).and_then(|i| self.move_cost_at(i))
    }

    /// Movement cost for a land unit entering tile `index`, or `None` if impassable.
    #[inline]
    pub fn move_cost_at(&self, index: usize) -> Option<i32> {
        let t = &self.tiles[index];
        t.terrain
            .move_cost()
            .map(|c| if t.is_road() { 1 } else { c })
    }

    /// Whether any tile carries a road.
    #[inline]
    pub fn has_roads(&self) -> bool {
        self.roaded
    }

    pub fn is_road(&self, h: Hex) -> bool {
        self.get(h).is_some_and(Tile::is_road)
    }

    /// Full-turn bonus at this tile, including when a crossing must wait until next turn.
    pub(crate) fn turn_start_bonus(
        &self,
        h: Hex,
        rules: &crate::experiments::RuleExperiments,
        railways: bool,
    ) -> i32 {
        self.get(h).map_or(0, |t| {
            data::turn_start_bonus(t.is_road(), rules.embarked_on(t.terrain), railways)
        })
    }

    /// Mark a river edge symmetrically between `a` and `a.neighbor(dir)`.
    pub fn set_river_edge(&mut self, a: Hex, dir: usize) {
        let dir = dir % 6;
        let b = a.neighbor(dir);
        if let Some(ta) = self.get_mut(a) {
            ta.river |= 1 << dir;
        }
        if let Some(tb) = self.get_mut(b) {
            tb.river |= 1 << ((dir + 3) % 6);
        }
    }

    /// True if `a` and `b` are adjacent hexes separated by a river edge.
    pub fn has_river_between(&self, a: Hex, b: Hex) -> bool {
        let Some(dir) = a.direction_to(b) else {
            return false;
        };
        self.get(a).is_some_and(|t| t.has_river_edge(dir))
    }

    /// True if roads stand on both `a` and `b`, bridging any river edge between them.
    pub fn is_bridged(&self, a: Hex, b: Hex) -> bool {
        self.is_road(a) && self.is_road(b)
    }

    /// True if `a` and `b` are separated by a river edge without roads bridging both sides.
    #[inline]
    pub fn has_unbridged_river(&self, a: Hex, b: Hex) -> bool {
        let Some(ai) = self.index(a) else {
            return false;
        };
        let ta = &self.tiles[ai];
        if ta.river == 0 {
            return false;
        }
        let Some(dir) = a.direction_to(b) else {
            return false;
        };
        if !ta.has_river_edge(dir) {
            return false;
        }
        !(ta.is_road() && self.index(b).is_some_and(|bi| self.tiles[bi].is_road()))
    }

    /// Indexed form of `has_unbridged_river` for two valid tile indices.
    #[inline]
    pub fn has_unbridged_river_at(&self, from_idx: usize, to_idx: usize) -> bool {
        let ta = &self.tiles[from_idx];
        if ta.river == 0 {
            return false;
        }
        let tb = &self.tiles[to_idx];
        if ta.is_road() && tb.is_road() {
            return false;
        }
        self.hex_at(from_idx)
            .direction_to(self.hex_at(to_idx))
            .is_some_and(|dir| ta.has_river_edge(dir))
    }

    /// Indexed form of `has_unbridged_river` when the neighbor direction (`0..6`, `Hex::neighbors`
    /// order) is already known, avoiding coordinate/direction math inside A* loops.
    #[inline]
    pub fn has_unbridged_river_dir(&self, from_idx: usize, to_idx: usize, dir: usize) -> bool {
        let ta = &self.tiles[from_idx];
        ta.has_river_edge(dir) && !(ta.is_road() && self.tiles[to_idx].is_road())
    }

    /// Movement cost for a land unit stepping from `from` to adjacent `to`, or `None` if
    /// impassable. Crossing an unbridged river edge adds `RIVER_CROSSING_MOVE_COST` (+1).
    pub fn step_cost(&self, from: Hex, to: Hex) -> Option<i32> {
        let base = self.move_cost(to)?;
        let extra =
            i32::from(self.has_unbridged_river(from, to)) * crate::rivers::RIVER_CROSSING_MOVE_COST;
        Some(base + extra)
    }

    /// Indexed form of `step_cost`, fast-pathing tiles with no river edges or bridged roads.
    #[inline]
    pub fn step_cost_at(&self, from_idx: usize, to_idx: usize) -> Option<i32> {
        let base = self.move_cost_at(to_idx)?;
        let extra = i32::from(self.has_unbridged_river_at(from_idx, to_idx))
            * crate::rivers::RIVER_CROSSING_MOVE_COST;
        Some(base + extra)
    }

    /// Direction-indexed form of `step_cost`, avoiding `hex_at`/`direction_to` divisions.
    #[inline]
    pub fn step_cost_dir(&self, from_idx: usize, to_idx: usize, dir: usize) -> Option<i32> {
        let base = self.move_cost_at(to_idx)?;
        let extra = i32::from(self.has_unbridged_river_dir(from_idx, to_idx, dir))
            * crate::rivers::RIVER_CROSSING_MOVE_COST;
        Some(base + extra)
    }
}

/// A unit's battle record (`rules::battle_record::record`), updated at the end of every turn.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleRecord {
    /// Battles fought, attacking or defending (each attack or shot is one battle).
    #[serde(default, skip_serializing_if = "is_zero_u16")]
    pub battles: u16,
    /// Enemy units destroyed in its own battles.
    #[serde(default, skip_serializing_if = "is_zero_u16")]
    pub kills: u16,
    /// Cities it marched into as they were taken.
    #[serde(default, skip_serializing_if = "is_zero_u16")]
    pub cities: u16,
    /// Where its latest battle happened.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub site: Option<Hex>,
    /// The latest city it took.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub city_site: Option<Hex>,
}

impl BattleRecord {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

fn is_zero_u16(v: &u16) -> bool {
    *v == 0
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unit {
    pub id: UnitId,
    pub owner: PlayerId,
    pub kind: UnitKind,
    pub pos: Hex,
    pub hp: i32,
    pub moves_left: i32,
    /// Persistent destination; the core pathfinds each turn.
    pub goto: Option<Hex>,
    /// Remaining confirmed route. Empty for ordinary, automatically pathed gotos.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub path: Vec<Hex>,
    /// A constrained route stops when blocked instead of automatically rerouting.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub path_stop_on_block: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub automation: Option<Automation>,
    /// Only an explicit order suspends the order cycle across turns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub standing_order: Option<StandingOrder>,
    /// Stopped automation requests a new decision even while fortified, until ordered again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub needs_orders: bool,
    /// Consecutive turns this unit's move made no progress because its next step was blocked.
    /// At `MOVE_BLOCKED_STOP_TURNS` the order stops and the unit asks for new orders.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub blocked_turns: u8,
    /// The unit an explicit melee attack order targets. The attack follows the unit, not its
    /// tile: while set, movement re-aims `goto` at the target's position (see movement.rs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack_target: Option<UnitId>,
    /// Bought Siege (`Order::UpgradeSiege`, `rules::siege`): this unit's attacks on a city ignore
    /// the Walls its owner's siege technology reaches. Kept until removed (`Order::RemoveSiege`) and through unit upgrades
    /// until one into an Industrial or later kind, which has Siege built in and drops this
    /// (`data::built_in_siege`; it is always false on those). Public (the siege gear is drawn
    /// beside it). Omitted when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub siege: bool,
    /// Combat experience, cumulative; the promotion level derives from it
    /// (`rules::promotion::level`). Kept through upgrades. Omitted at 0.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub xp: u32,
    /// Chosen A/B veteran specializations (`rules::promotion`). Kept through upgrades.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub promotions: Vec<VeteranPerk>,
    /// Deterministic or player-chosen veteran name assigned at promotion level 3
    /// (`rules::promotion`). Kept through upgrades. Omitted when None.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What the unit has done in battle (`rules::battle_record`): its earned name is drawn from
    /// it. Kept through upgrades. Omitted while empty.
    #[serde(default, skip_serializing_if = "BattleRecord::is_empty")]
    pub record: BattleRecord,
    /// Fortification defense bonus (0..=FORTIFY_MAX), +3 per full idle turn.
    pub fortify: i32,
    /// Moved or fought this turn (no healing).
    pub acted: bool,
    /// Creation turn is an owner-known fact, persisted so AI commitment deadlines
    /// survive save/load. Starting units use turn one.
    #[serde(
        default = "unit_creation_turn",
        skip_serializing_if = "initial_unit_creation"
    )]
    pub created_turn: u32,
    /// Teams this unit attacked on `attack_revealed_turn`. Each sees the tile it ended that turn on
    /// (`attack_revealed_at`) for one planning turn (`visibility::add_attack_sight`).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub attack_revealed_to: BTreeSet<TeamId>,
    /// Turn of the latest ordinary attack reveal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack_revealed_turn: Option<u32>,
    /// Where it stood when that turn ended. It stays put as the unit moves on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack_revealed_at: Option<Hex>,
}

fn unit_creation_turn() -> u32 {
    1
}

fn initial_unit_creation(turn: &u32) -> bool {
    *turn == 1
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductionPurchase {
    pub item: ProductionItem,
    /// Full production cost quoted when the item was bought.
    pub cost: i32,
    /// The part of production_stored bought with gold; forfeited when switching items.
    pub progress: i32,
}

/// Progress a city has put into an item it switched away from (Civ 6 style). It waits for
/// the next time the city builds that item; it never transfers to a different item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankedProduction {
    pub item: ProductionItem,
    pub progress: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct City {
    /// The last turn the city took damage in battle; it doesn't heal at the end of that turn.
    /// Absent until the city is first damaged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_attacked_turn: Option<u32>,
    pub id: CityId,
    pub owner: PlayerId,
    pub founder: PlayerId,
    pub name: String,
    pub pos: Hex,
    pub population: i32,
    pub food_stored: i32,
    /// Progress of `producing`. With no unit or building active (idle, waiting, or a
    /// Germany project) it is unassigned Production (overflow and idle banking), which
    /// joins whatever the city starts next.
    pub production_stored: i32,
    pub producing: Option<ProductionItem>,
    /// Per-item progress banked when the city switched away, sorted by item. Omitted when
    /// empty so states without banked progress keep their serialization and hashes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub production_banked: Vec<BankedProduction>,
    /// Future or temporarily blocked builds.
    #[serde(default)]
    pub production_queue: Vec<ProductionItem>,
    /// Retained items whose current blockage has already been reported. Survives save/load.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub production_queue_notified: BTreeSet<ProductionItem>,
    #[serde(default)]
    pub last_purchase_turn: Option<u32>,
    #[serde(default)]
    pub bought: Option<ProductionPurchase>,
    pub buildings: KindSet<BuildingKind>,
    /// Fraction of a point of wall health, in units of 1 / Walls cost.
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub walls_fraction: i32,
    /// Physical Walls level, including partial construction. The building unlocks fire. Scales automatically with the owner's era.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub walls_level: u8,
    /// Stackable `UpgradeWalls` fortification count (0..=`data::MAX_WALL_UPGRADES`); each adds
    /// +10% to the city's era-scaled Walls HP bar. Reset to 0 when Walls are breached or stripped.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub walls_upgrades: u8,
    /// Damage the Walls bar has taken (`combat::walls_hp`). Standing Walls repair passively after
    /// `combat::WALLS_QUIET_TURNS` quiet turns with no adjacent at-war military unit
    /// (`rules::cities::repair_walls`), or immediately via a completed Walls build; a bar that
    /// reaches 0 destroys the Walls.
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub walls_damage: i32,
    /// Empire that breached this city's Walls during the current war (`Event::WallsBreached`).
    /// Cleared on capture, on rebuilding Walls, or when peace is established with the breacher.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub walls_breached_by: Option<PlayerId>,
    pub hp: i32,
    /// Tiles gained after founding and still held through population growth.
    pub tiles_claimed: i32,
    /// Tiles claimed by population growth, oldest first (population is territory: one per
    /// population above 1). Losing population releases one of them; the founding ring is never
    /// released.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub grown_tiles: Vec<Hex>,
    pub is_capital: bool,
    /// Remains true after conquest, unlike `is_capital`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub original_capital: bool,
    /// Empires already paid for capturing this city while Athens owned it.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub greece_captive_paid: BTreeSet<PlayerId>,
    /// Occupation lock (`rules::occupation`): the civ the last captor took this city from. Set at
    /// capture only with the experiment on; omitted when absent, so saves and hashes are unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub occupied_from: Option<PlayerId>,
    pub founded_turn: u32,
    /// Turns of post-capture resistance left (no output while > 0).
    pub resistance: i32,
    /// Voluntary raze toggle (`Order::Raze`): while true, the city pauses growth and loses 1
    /// population per turn after combat and ownership changes, paying `RAZE_GOLD_PER_POP` Gold
    /// per population removed (the same amount of Food for the Inca) and destroying the city at 0 population.
    /// Cleared on any ownership transfer.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub razing: bool,
    /// Provinces: what the governor picked, built with its boost while it is the active build
    /// (`provinces::boosted`). None for anything a player or a mission chose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub governor_pick: Option<ProductionItem>,
    /// Provinces: the player refused a Forge here, so the governor never asks again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub forge_declined: bool,
}

impl City {
    pub fn wall_defense(&self) -> crate::combat::WallDefense {
        crate::combat::WallDefense {
            tier: self.wall_tier(),
            complete: self.walls_complete(),
            hp: self.walls_hp(),
            max: self.walls_max_hp(),
        }
    }

    pub fn walls_complete(&self) -> bool {
        crate::data::has_building(&self.buildings, BuildingKind::Walls)
    }

    pub fn wall_tier(&self) -> u8 {
        crate::data::wall_tier(self)
    }
    /// What is left of the Walls bar (`combat::walls_hp_upgraded`); 0 without Walls.
    pub fn walls_hp(&self) -> i32 {
        crate::combat::walls_hp_upgraded(
            self.wall_tier(),
            self.walls_upgrades,
            self.walls_damage,
            self.has_constantinople_walls(),
        )
    }
    /// The full Walls bar at the city's level and upgrades (`combat::walls_max_hp_upgraded`); 0 without Walls.
    pub fn walls_max_hp(&self) -> i32 {
        crate::combat::walls_max_hp_upgraded(
            self.wall_tier(),
            self.walls_upgrades,
            self.has_constantinople_walls(),
        )
    }
    /// Whether Byzantium's Walls of Constantinople stand in this city.
    pub fn has_constantinople_walls(&self) -> bool {
        self.buildings
            .contains(&BuildingKind::WallsOfConstantinople)
    }
    /// Whether the active build owns `production_stored`. Projects never hold progress, so
    /// with a project (or nothing) active the stored amount is unassigned.
    pub fn holds_progress(&self) -> bool {
        matches!(
            self.producing,
            Some(
                ProductionItem::Unit { .. }
                    | ProductionItem::Building { .. }
                    | ProductionItem::Wonder { .. }
                    | ProductionItem::Improvement { .. }
            )
        )
    }

    /// Progress banked for `item` from an earlier switch (0 when none).
    #[inline]
    pub fn banked(&self, item: ProductionItem) -> i32 {
        if self.production_banked.is_empty() {
            return 0;
        }
        self.production_banked
            .iter()
            .find(|b| b.item == item)
            .map_or(0, |b| b.progress)
    }

    /// Add progress to `item`'s bank. Projects never bank.
    pub fn bank(&mut self, item: ProductionItem, progress: i32) {
        if progress <= 0 || matches!(item, ProductionItem::Project { .. }) {
            return;
        }
        match self
            .production_banked
            .binary_search_by(|b| b.item.cmp(&item))
        {
            Ok(i) => {
                self.production_banked[i].progress =
                    crate::validation::add_stored(self.production_banked[i].progress, progress)
            }
            Err(i) => self.production_banked.insert(
                i,
                BankedProduction {
                    item,
                    progress: progress.min(crate::validation::MAX_STORED),
                },
            ),
        }
    }

    /// Remove and return `item`'s banked progress.
    pub fn take_banked(&mut self, item: ProductionItem) -> i32 {
        match self
            .production_banked
            .binary_search_by(|b| b.item.cmp(&item))
        {
            Ok(i) => self.production_banked.remove(i).progress,
            Err(_) => 0,
        }
    }

    /// Progress `item` would have if the city selected it now: its own stored progress when
    /// active, else its bank plus any unassigned Production.
    #[inline]
    pub fn production_for(&self, item: ProductionItem) -> i32 {
        if self.producing == Some(item) {
            return self.production_stored;
        }
        self.production_for_with_banked(item, self.banked(item))
    }

    /// Like [`Self::production_for`], reusing a pre-looked-up `self.banked(item)`.
    #[inline]
    pub(crate) fn production_for_with_banked(&self, item: ProductionItem, banked: i32) -> i32 {
        if self.producing == Some(item) {
            return self.production_stored;
        }
        if self.carries_to(item) {
            // A legacy purchase's share is forfeited on a switch; only earned Production carries.
            let purchased = self.bought.as_ref().map_or(0, |bought| bought.progress);
            return self.production_stored - purchased + banked;
        }
        if matches!(item, ProductionItem::Project { .. }) {
            return 0;
        }
        banked
            + if self.holds_progress() {
                0
            } else {
                self.production_stored
            }
    }

    /// Whether switching the active build to `item` carries its progress over: `item` is a newer
    /// form of the unit being built (`data::is_newer_form`), so a unit line's progress is never
    /// stranded on a form the player no longer wants.
    pub fn carries_to(&self, item: ProductionItem) -> bool {
        matches!((self.producing, item),
            (Some(ProductionItem::Unit { unit: old }), ProductionItem::Unit { unit: new })
                if crate::data::is_newer_form(old, new))
    }

    /// Change the active build. The old unit or building keeps its progress in the bank;
    /// the new one resumes its own bank. Unassigned Production (overflow, idle banking)
    /// joins the new unit or building. Returns the previous build.
    pub fn switch_production(&mut self, next: Option<ProductionItem>) -> Option<ProductionItem> {
        self.switch_production_for(next, false)
    }

    /// Egypt's ordinary buildings draw only their own bank. Idle or overflow Production is
    /// discarded when one starts; other items retain the usual Production banks.
    pub fn switch_production_for(
        &mut self,
        next: Option<ProductionItem>,
        egypt: bool,
    ) -> Option<ProductionItem> {
        if self.producing == next {
            return next;
        }
        self.governor_pick = None;
        self.forfeit_purchase();
        let upgrade = next.is_some_and(|item| self.carries_to(item));
        let previous = std::mem::replace(&mut self.producing, next);
        let mut carried = self.production_stored;
        // A newer form of the same unit keeps the line's progress; anything else banks it.
        if !upgrade
            && let Some(
                old @ (ProductionItem::Unit { .. }
                | ProductionItem::Building { .. }
                | ProductionItem::Wonder { .. }
                | ProductionItem::Improvement { .. }),
            ) = previous
        {
            self.bank(old, carried);
            carried = 0;
        }
        if egypt && matches!(next, Some(ProductionItem::Building { .. })) {
            carried = 0;
        }
        self.production_stored = carried
            + match next {
                Some(
                    item @ (ProductionItem::Unit { .. }
                    | ProductionItem::Building { .. }
                    | ProductionItem::Wonder { .. }
                    | ProductionItem::Improvement { .. }),
                ) => self.take_banked(item),
                _ => 0,
            };
        previous
    }

    /// Cancel the purchase while retaining all production earned normally.
    pub fn forfeit_purchase(&mut self) {
        if let Some(bought) = self.bought.take() {
            self.production_stored -= bought.progress;
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CityMemory {
    pub id: CityId,
    pub owner: PlayerId,
    pub name: String,
    pub population: i32,
    pub hp: i32,
    pub walls: bool,
    #[serde(default)]
    pub walls_level: u8,
    /// Stackable `UpgradeWalls` fortification count when last seen (`City::walls_upgrades`).
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub walls_upgrades: u8,
    /// Damage the Walls bar had taken when last seen (`City::walls_damage`).
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub walls_damage: i32,
    #[serde(default)]
    pub citadel: bool,
    #[serde(default)]
    pub star_fort: bool,
    /// Public observation of the Workshop line, used to reconstruct a city under fog.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_workshop: bool,
    /// A Forge or upgrade at the last observation, including a Ruhr Foundry.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_forge: bool,
    /// Public observation of an Air Defence (`BuildingKind::AirDefence`): an attacker's forecast
    /// shows it, as it shows Walls.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_air_defence: bool,
    /// Last observed wall breacher (`City::walls_breached_by`), projected per-team in `CityView`
    /// so third-party breaches and unseen rebuilds in fog are never revealed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub walls_breached_by: Option<PlayerId>,
    /// Public observation of the Walls of Constantinople (`City::has_constantinople_walls`): they
    /// set the size of the Walls bar.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub constantinople_walls: bool,
    pub is_capital: bool,
    /// Last observed voluntary raze state (`City::razing`). Cleared on ownership transfer.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub razing: bool,
}

impl CityMemory {
    /// The Walls tier above plain Walls: 0 none, 1 Castle, 2 Star Fort.
    pub fn fort_tier(&self) -> u8 {
        self.walls_level
            .saturating_sub(1)
            .max(u8::from(self.citadel) + u8::from(self.star_fort))
    }
}

impl From<&City> for CityMemory {
    fn from(city: &City) -> Self {
        Self {
            id: city.id,
            owner: city.owner,
            name: city.name.clone(),
            population: city.population,
            hp: city.hp,
            walls: city.walls_complete(),
            walls_level: city.wall_tier(),
            walls_upgrades: city.walls_upgrades,
            walls_damage: city.walls_damage,
            citadel: city.wall_tier() >= 2,
            star_fort: city.wall_tier() >= 3,
            has_forge: crate::data::has_building(&city.buildings, BuildingKind::Forge),
            has_workshop: city
                .buildings
                .iter()
                .any(|building| crate::data::is_workshop_line_building(*building)),
            has_air_defence: crate::data::has_building(&city.buildings, BuildingKind::AirDefence),
            walls_breached_by: city.walls_breached_by,
            constantinople_walls: city.has_constantinople_walls(),
            is_capital: city.is_capital,
            razing: city.razing,
        }
    }
}

impl CityMemory {
    /// Public identity is current on explored land; private city facts stay at their last
    /// observation. A newly founded city has no private observation yet.
    pub fn with_public_identity(current: &Self, previous: Option<&Self>) -> Self {
        let mut memory = previous
            .filter(|old| old.id == current.id)
            .cloned()
            .unwrap_or(Self {
                id: current.id,
                owner: current.owner,
                name: String::new(),
                population: 1,
                hp: crate::data::CITY_HP,
                walls: false,
                walls_level: 0,
                walls_upgrades: 0,
                walls_damage: 0,
                citadel: false,
                star_fort: false,
                has_workshop: false,
                has_forge: false,
                has_air_defence: false,
                walls_breached_by: None,
                constantinople_walls: false,
                is_capital: false,
                razing: false,
            });
        if memory.owner != current.owner {
            memory.walls_breached_by = None;
            // A capture destroys the Walls of Constantinople, and the new owner is public.
            memory.constantinople_walls = false;
            memory.razing = false;
        }
        memory.owner = current.owner;
        memory.name.clone_from(&current.name);
        memory
    }

    /// Update an existing `CityMemory` in place from `city`, avoiding `String` allocations when
    /// the city's name is unchanged. Destructures `self` exhaustively so any future field added
    /// to `CityMemory` must be updated here.
    pub fn update_from_city(&mut self, city: &City) {
        let wall_tier = city.wall_tier();
        let Self {
            id,
            owner,
            name,
            population,
            hp,
            walls,
            walls_level,
            walls_upgrades,
            walls_damage,
            citadel,
            star_fort,
            has_workshop,
            has_forge,
            has_air_defence,
            walls_breached_by,
            constantinople_walls,
            is_capital,
            razing,
        } = self;
        *id = city.id;
        *owner = city.owner;
        if *name != city.name {
            name.clone_from(&city.name);
        }
        *population = city.population;
        *hp = city.hp;
        *walls = city.walls_complete();
        *walls_level = wall_tier;
        *walls_upgrades = city.walls_upgrades;
        *walls_damage = city.walls_damage;
        *citadel = wall_tier >= 2;
        *star_fort = wall_tier >= 3;
        *has_forge = crate::data::has_building(&city.buildings, BuildingKind::Forge);
        *has_workshop = city
            .buildings
            .iter()
            .any(|building| crate::data::is_workshop_line_building(*building));
        *has_air_defence = crate::data::has_building(&city.buildings, BuildingKind::AirDefence);
        *walls_breached_by = city.walls_breached_by;
        *constantinople_walls = city.has_constantinople_walls();
        *is_capital = city.is_capital;
        *razing = city.razing;
    }

    /// Construct a fogged public-identity `CityMemory` directly from `city` (matching
    /// `with_public_identity(&CityMemory::from(city), None)` without allocating an intermediate).
    pub fn with_public_identity_from_city(city: &City) -> Self {
        Self {
            id: city.id,
            owner: city.owner,
            name: city.name.clone(),
            population: 1,
            hp: crate::data::CITY_HP,
            walls: false,
            walls_level: 0,
            walls_upgrades: 0,
            walls_damage: 0,
            citadel: false,
            star_fort: false,
            has_workshop: false,
            has_forge: false,
            has_air_defence: false,
            walls_breached_by: None,
            constantinople_walls: false,
            is_capital: false,
            razing: false,
        }
    }

    /// Update an existing fogged `CityMemory`'s public identity directly from `city`.
    pub fn update_public_identity_from_city(&mut self, city: &City) {
        if self.id != city.id {
            *self = Self::with_public_identity_from_city(city);
            return;
        }
        if self.owner != city.owner {
            self.walls_breached_by = None;
            self.constantinople_walls = false;
            self.razing = false;
        }
        self.owner = city.owner;
        if self.name != city.name {
            self.name.clone_from(&city.name);
        }
    }
}

/// Last observation of mutable tile information. Terrain never changes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileMemory {
    pub owner: Option<PlayerId>,
    pub ruin: bool,
    /// The remembered tile was improved (`Tile::improved`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub improved: bool,
    /// The remembered non-resource terrain improvement kind (`Tile::terrain_improvement`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terrain_improvement: Option<ImprovementKind>,
    /// The remembered tile's improvement was pillaged (`Tile::pillaged`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pillaged: bool,
    pub city: Option<CityMemory>,
}

/// A military unit's last visible location, never a claim about its current position.
/// Kept separately from live units so fogged observations cannot become combat targets.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreatObservation {
    pub unit: UnitId,
    pub owner: PlayerId,
    pub kind: UnitKind,
    pub pos: Hex,
    pub seen_turn: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
    pub id: PlayerId,
    pub name: String,
    pub faction: Faction,
    pub team: TeamId,
    pub is_human: bool,
    pub alive: bool,
    pub gold: i32,
    pub science_stored: i32,
    #[serde(default, skip_serializing_if = "science_conversion_is_gold")]
    pub science_conversion: ScienceConversion,
    pub researching: Option<TechId>,
    /// Ordered research plan, including `researching` at the front.
    #[serde(default)]
    pub research_queue: Vec<TechId>,
    /// A later technology the player is heading for (the tech tree's goal). When the queue runs
    /// out it picks what comes next (`rules::cities::follow_research_goal`); cleared once known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub research_goal: Option<TechId>,
    /// Recursive AI researched again after the last technology (`recursive_ai`).
    #[serde(default, skip_serializing_if = "crate::recursive_ai::Repeats::is_none")]
    pub recursive_ai: crate::recursive_ai::Repeats,
    pub techs: KindSet<TechId>,
    /// Tiles this player has ever seen (index = map index).
    pub explored: BitSet,
    /// Last visible observation by map index; None for tiles never observed.
    #[serde(default)]
    pub tile_memory: Vec<Option<TileMemory>>,
    /// Bounded recent observations, shared through team vision for humans and AI alike.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub observed_threats: Vec<ThreatObservation>,
    /// Locations of this player's rejected founding attempts, without the hidden cause.
    /// Retained across turns and saves so a stateless AI cannot retry the same failed site.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub failed_city_sites: BTreeSet<Hex>,
    pub ruins_explored: u32,
    /// Settlers this empire has trained (raises the next settler's cost).
    pub settlers_trained: i32,
    /// Paid military reinforcements during this war. Current rules have permanent war.
    /// Owner-only history keeps stateless AI budgets stable across save/load.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub military_purchases: u32,
    /// Science generated in each of the last few turns, newest last (for "Most Advanced").
    pub science_history: Vec<i32>,
    /// Total yields (Food + Production + Gold + Science) of each of the last turns,
    /// newest last. Its average is the empire's public Power (`scoring::power`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub power_history: Vec<i32>,
    /// The cities run by hand and the provinces of the rest.
    #[serde(default, skip_serializing_if = "crate::provinces::Provinces::is_empty")]
    pub provinces: crate::provinces::Provinces,
    /// Mission trees: the missions this empire has begun, by `missions::Slot::key`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub missions: BTreeMap<u8, crate::missions::MissionRecord>,
    /// Highest chapter where an unfinished mission stopped and its record was removed.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub stopped_mission_chapter: u8,
    /// Mission trees: the rival cities a `Take` was credited with, and in which War
    /// (`missions::targets`): one city counts once in each War.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub mission_cities: BTreeMap<CityId, u32>,
    /// The empire's great deed is done, for a deed that is an action done once
    /// (`goals::GoalRule::Broadcast`, `goals::GoalRule::Retire`).
    pub faction_goal_done: bool,
    /// Mongols only: the city its Yam Relay Station was built in. The city can change hands (the
    /// Station goes with it), and razing it destroys the Station (`goals::hall_city` checks the city still stands with the Station in it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hall_city: Option<CityId>,
    /// India's Imperial Diwan stays with its city when captured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diwan_city: Option<CityId>,
    /// Rome's Colonia Victrix: the city a veteran of `goals::COLONIA_LEVEL` founded beside a rival's border. It
    /// stays the Colonia when captured (`goals::colonia_city`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colonia_city: Option<CityId>,
    /// Egypt's royal tomb (`Action::Tomb`, `goals::GoalRule::Tomb`): while the work is on, none
    /// of the empire's cities builds or grows, and each turn end adds one to `tomb_turns`. Public.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tomb_work: bool,
    /// Turn ends of work toward the royal tomb; kept when the work is paused, zeroed when the
    /// tomb stands.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub tomb_turns: u32,
    /// Egypt's royal tomb: the city it stands in. It stays the tomb's city when captured
    /// (`goals::tomb_city`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tomb_city: Option<CityId>,
    /// Mali's Great Hajj (`goals::GoalRule::Hajj`): consecutive turn ends completed so far.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub hajj_turns: u32,
    /// Mali's Great Hajj: exact share paid to each rival last turn, used like
    /// `concessions::Record::gold_expected` so each recipient's forecast shows only what it
    /// actually received without leaking Mali's current turn income. Cleared when inactive.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub hajj_last_paid: BTreeMap<PlayerId, i32>,
    /// Free technologies a rival's Share the Signal broadcast left this empire to choose
    /// (`Action::ChooseFreeTechs`). The prompt persists across turns; nothing auto-picks.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub free_techs_pending: u8,
    /// Whose broadcast granted `free_techs_pending` (for the prompt's portrait).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free_techs_from: Option<PlayerId>,
    /// Athens' Greece Captive: the captured city that granted the pending free technology
    /// (None for a broadcast), so the prompt names its real source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free_techs_captured: Option<CityId>,
    /// When non-empty, `Action::ChooseFreeTechs` may only pick from this set (technologies Athens
    /// knew when its city was captured). Empty means unrestricted (e.g. Share the Learning).
    #[serde(default, skip_serializing_if = "KindSet::is_empty")]
    pub free_techs_pool: KindSet<TechId>,
    /// Sparta, Honour the Veterans: veterans retired in Agoge cities so far
    /// (`Action::RetireVeteran`). Progress is kept; the deed is done at
    /// `goals::SPARTA_RETIRE_COUNT`.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub veterans_retired: u8,
    /// Strategic resources and goods saved up (`stockpile`). Kinds with none are left out.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub stock: crate::stockpile::Stock,
    /// Bought at the world market this turn and paid for (`Order::MarketBuy`). It joins `stock` at
    /// the end of the turn, so between turns this is empty.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub arriving: crate::stockpile::Stock,
    /// Standing sales: the market sells free stock above this each turn (`Order::SetSellAbove`).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub sell_above: crate::stockpile::Stock,
    /// Standing purchases (`Order::SetStandingBuy`).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub buy_rules: crate::market::BuyRules,
    /// Number of rival cities Byzantium has bought (`buy_city`, `Order::BuyCity`). Each prior
    /// purchase raises future city prices by `buy_city::PRIOR_PURCHASE_PERCENT`%.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub cities_bought: u32,
    /// The turn the Celts last raised the warbands (`Action::CallTheWild`); the call waits
    /// `goals::WILD_COOLDOWN_TURNS` after it (`actions::wild_blocker`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wild_called_turn: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameState {
    /// Optional continuation-only RNG seed for dice. Absent in recorded games, so their
    /// serialized states and hashes retain the original game-seed stream. Read it only through
    /// `dice_seed()`, which counts the reads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dice_seed: Option<u64>,
    /// Wonders that have paid their first-sighting reward, independent of current ownership.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub wonders_discovered: BTreeSet<Hex>,
    /// Camps, raids and camp memory; `None` when the game has barbarians off (and in saves
    /// from before barbarians existed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub barbarians: Option<crate::rules::barbarians::BarbarianState>,
    /// Absent only in saves from the legacy all-war ruleset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diplomacy: Option<crate::diplomacy::DiplomacyState>,
    pub setup: GameSetup,
    pub turn: u32,
    pub map: Map,
    pub players: Vec<Player>,
    pub units: FlatMap<UnitId, Unit>,
    pub cities: FlatMap<CityId, City>,
    pub next_unit_id: u32,
    pub next_city_id: u32,
    /// Set when the game ends; `finished` with no winner is a draw.
    pub winner: Option<TeamId>,
    pub finished: bool,
    /// Set when a single-player game is resumed after victory ("One more turn", rules 75).
    /// Preserves `winner`, clears `finished`, and suppresses further victory / turn-limit ends.
    /// Omitted when false, so saves, tapes and state hashes for normal games are unchanged.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub continued_after_victory: bool,
    /// Victory by VP is won by holding the target for `data::VP_HOLD_TURNS` turn ends: a team is listed
    /// here from the end of the turn it reaches its VP target (count 1), with the number of
    /// consecutive turn ends it has been at or above that target. It leaves the map the moment it drops below the target (or
    /// is eliminated).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub vp_holds: BTreeMap<TeamId, u32>,
    /// Teams that have fought a rival: a unit or city of theirs dealt or took damage in a battle
    /// with another team's (`scoring::record_fights`). Barbarians don't count. Only ever grows, so
    /// it outlasts the member who fought. A team not listed cannot win (`scoring::has_fought`).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub fought: BTreeSet<TeamId>,
    /// The first empire into each era (era index to player), set when it is entered
    /// (`Event::EraEntered`). Ancient has none: everyone starts there.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub era_firsts: BTreeMap<u8, PlayerId>,
    /// World market: net units of each material bought so far, which set its price (`market`).
    /// A material at 0 is left out.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub market: crate::market::Traded,
    /// The market's trades of the last `market::NEWS_TURNS` turns, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub market_trades: Vec<crate::market::Trade>,
    /// The newest World Age (1-based), which opens a chapter of missions for everyone: the highest
    /// era any living empire has reached at a turn end (`eras::open_ages`). Only ever rises.
    #[serde(default = "first_age", skip_serializing_if = "is_first_age")]
    pub world_age: u8,
    /// Aircraft (`rules::air`), each in one city's hangar; ordered by id. They are not map units:
    /// they never stand on a tile, are never garrison, and are lost with their city.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aircraft: Vec<Aircraft>,
    /// Air reconnaissance in force (`Order::AirRecon`, `rules::air`): each reveals the tiles around
    /// its target to its owner's team for the one turn after it was ordered.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub air_recons: Vec<AirRecon>,
    /// Aircraft seen in rival hangars or reported in battles, retained per player's team.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub air_contacts: BTreeMap<PlayerId, Vec<AirContact>>,
    /// The per-turn record behind the post-game report (`history::record`, appended by
    /// `resolve_turn`). Empty until a turn resolves; during play a view gets `GameHistory::during_play`.
    #[serde(default, skip_serializing_if = "crate::history::GameHistory::is_empty")]
    pub history: crate::history::GameHistory,
    /// Which mission trees this game plays (`missions::EDITION`).
    #[serde(default)]
    pub mission_edition: u32,
    /// The turn each team's Printing Press passive map expansion clock started (`visibility`).
    /// Radius is derived from it: 5 hexes on start, then +1 hex every 5 turns. Omitted when empty
    /// so pre-Printing-Press saves and hashes are unchanged.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub printing_press_start: BTreeMap<TeamId, u32>,
}

fn first_age() -> u8 {
    1
}

fn is_first_age(age: &u8) -> bool {
    *age <= 1
}

thread_local! {
    static DICE_READS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// How often this thread has read a state's dice seed. If it is unchanged across a resolution,
/// that resolution comes out the same for every `dice_seed`.
pub fn dice_reads() -> u64 {
    DICE_READS.with(std::cell::Cell::get)
}

/// What ground that costs `base` moves costs a unit: 1 for a `light` one, which rough ground does
/// not slow (`GameState::ignores_rough_terrain`).
pub(crate) fn over_ground(base: i32, light: bool, terrain: Terrain) -> i32 {
    let rough = matches!(
        terrain,
        Terrain::Hills | Terrain::Forest | Terrain::Mountains
    );
    if light && rough { 1 } else { base }
}

impl GameState {
    /// Dice and stochastic turn resolution use this stream; map and objectives use setup.seed.
    pub fn dice_seed(&self) -> u64 {
        DICE_READS.with(|n| n.set(n.get() + 1));
        self.dice_seed.unwrap_or(self.setup.seed)
    }

    /// Whether this game can resume after victory ("One more turn"): a finished game won by a
    /// team with a living human seat, that has not already continued. Games with several human
    /// seats qualify too (an online host continues for everyone).
    pub fn can_continue_after_victory(&self) -> bool {
        self.continue_refusal().is_none()
    }

    fn continue_refusal(&self) -> Option<&'static str> {
        if self.continued_after_victory {
            return Some("the game is already continuing after victory");
        }
        if !self.finished {
            return Some("the game is not finished");
        }
        let Some(winner) = self.winner else {
            return Some("only a living victor can continue after victory");
        };
        if !self
            .players
            .iter()
            .any(|p| p.is_human && p.alive && p.team == winner)
        {
            return Some("only a living victor can continue after victory");
        }
        None
    }

    /// Resume a won game after victory ("One more turn"). Preserves `winner`, sets
    /// `continued_after_victory = true`, and clears `finished` so normal turns resume without
    /// re-triggering victory or turn-limit termination.
    pub fn continue_after_victory(&mut self) -> Result<(), String> {
        if let Some(refusal) = self.continue_refusal() {
            return Err(refusal.into());
        }
        self.continued_after_victory = true;
        self.finished = false;
        Ok(())
    }

    /// End the game now, at the players' request ("End game"): nobody wins by it. A winner already
    /// decided before "One more turn" stays the winner. No field records it (`ended_early`), so the
    /// save shape is unchanged.
    pub fn end_early(&mut self) -> Result<(), String> {
        if self.finished {
            return Err("the game is already over".into());
        }
        self.finished = true;
        Ok(())
    }

    /// Whether the players ended this game before the rules did. The rules always leave a mark: a
    /// winner, or a draw in the chronicle. A game played on past its victory never ends by the rules.
    pub fn ended_early(&self) -> bool {
        use crate::history::Chronicle;
        self.finished
            && (self.continued_after_victory
                || (self.winner.is_none()
                    && !self
                        .history
                        .chronicle
                        .iter()
                        .any(|c| matches!(c, Chronicle::Drawn { .. }))))
    }
}

/// An aircraft in a city's hangar (the Modern air layer, `UnitClass::Air`). It shares the unit id
/// space, so orders and events name it like a unit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Aircraft {
    pub id: UnitId,
    pub kind: UnitKind,
    /// The city whose hangar it is in; its owner is the aircraft's owner.
    pub city: CityId,
    pub hp: i32,
    /// Cumulative combat experience (`rules::promotion`), kept through upgrades and rebasing.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub xp: u32,
    /// Chosen air veteran specializations (`rules::promotion`). Kept through upgrades.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub promotions: Vec<VeteranPerk>,
    /// Its name, earned with its third air promotion (`rules::battle_record::earned_air_name`)
    /// or chosen by its owner. Kept through upgrades and rebasing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Its battle record (strikes, duels, enemies destroyed), as for land units.
    #[serde(default, skip_serializing_if = "BattleRecord::is_empty")]
    pub record: BattleRecord,
}

/// One air reconnaissance (`Order::AirRecon`): the tiles within `data::RECON_RADIUS` of `target`
/// are in `owner`'s team's sight for the planning turn after `turn`, the turn it was ordered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AirRecon {
    pub owner: PlayerId,
    pub target: Hex,
    pub turn: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AirContact {
    pub owner: PlayerId,
    /// Exact kind only when a hangar was seen or the aircraft defended an interception.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<UnitKind>,
    pub turn: u32,
    /// Last seen hangar; absent when the aircraft was known only from a battle report.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub city: Option<CityId>,
}

/// The read-only record behind `PlayerId::BARBARIAN`. Barbarian units live in
/// `GameState::units` so movement, combat and capture treat them like any hostile unit; this
/// record lets every rule that reads a unit owner's faction or team work unchanged. India has
/// no unit modifiers (combat already uses it as the neutral faction). `player_mut` has no
/// barbarian record, so nothing can give barbarians Gold, techs or VP.
static BARBARIAN_PLAYER: std::sync::LazyLock<Player> = std::sync::LazyLock::new(|| Player {
    id: PlayerId::BARBARIAN,
    name: "Barbarians".into(),
    faction: Faction::India,
    team: TeamId::BARBARIAN,
    is_human: false,
    alive: true,
    gold: 0,
    science_stored: 0,
    science_conversion: ScienceConversion::Gold,
    researching: None,
    research_queue: Vec::new(),
    research_goal: None,
    recursive_ai: crate::recursive_ai::Repeats {
        done: 0,
        under_way: false,
    },
    techs: KindSet::new(),
    explored: BitSet::new(0),
    tile_memory: Vec::new(),
    observed_threats: Vec::new(),
    failed_city_sites: BTreeSet::new(),
    ruins_explored: 0,
    settlers_trained: 0,
    military_purchases: 0,
    science_history: Vec::new(),
    power_history: Vec::new(),
    provinces: crate::provinces::Provinces {
        hand_run: Vec::new(),
        provinces: Vec::new(),
        next_id: 0,
        offer: false,
    },
    missions: Default::default(),
    stopped_mission_chapter: 0,
    mission_cities: BTreeMap::new(),
    faction_goal_done: false,
    hall_city: None,
    diwan_city: None,
    colonia_city: None,
    tomb_work: false,
    tomb_turns: 0,
    tomb_city: None,
    hajj_turns: 0,
    hajj_last_paid: BTreeMap::new(),
    free_techs_pending: 0,
    free_techs_from: None,
    free_techs_captured: None,
    free_techs_pool: KindSet::new(),
    veterans_retired: 0,
    // Barbarians have no economy: no stockpiles.
    stock: std::collections::BTreeMap::new(),
    arriving: std::collections::BTreeMap::new(),
    sell_above: std::collections::BTreeMap::new(),
    buy_rules: std::collections::BTreeMap::new(),
    cities_bought: 0,
    wild_called_turn: None,
});

impl GameState {
    pub fn unit_moves_for(&self, owner: PlayerId, kind: UnitKind) -> i32 {
        let player = self.player(owner);
        self.setup
            .rule_experiments
            .unit_moves_for(player.faction, kind)
    }

    /// The faction whose version of `u` it is: its owner's faction. The unit's own stat line,
    /// name and rules follow it.
    pub fn made_by(&self, u: &Unit) -> Faction {
        self.player(u.owner).faction
    }

    /// The stats of `u`, as its owner fields it (`made_by` for its own line).
    pub fn unit_stats_of(&self, u: &Unit) -> crate::data::UnitStats {
        crate::data::unit_stats_made_by_rules(
            self.setup.rule_experiments.faction_rules_off,
            self.player(u.owner).faction,
            self.made_by(u),
            u.kind,
        )
    }

    /// The moves `u` gets a turn.
    pub fn unit_moves_of(&self, u: &Unit) -> i32 {
        self.unit_stats_of(u).moves + crate::rules::promotion::movement_bonus(&u.promotions)
    }

    pub(crate) fn knows_railways(&self, owner: PlayerId) -> bool {
        self.players
            .get(owner.0 as usize)
            .is_some_and(|p| p.techs.contains(&TechId::Railways))
    }

    /// Whether `owner` has researched Coast embarkation (`data::EMBARK_TECH`).
    /// Barbarians never embark.
    #[inline]
    pub fn can_embark_coast(&self, owner: PlayerId) -> bool {
        !owner.is_barbarian() && self.player(owner).techs.contains(&crate::data::EMBARK_TECH)
    }

    pub fn can_cross_mountains(&self, owner: PlayerId) -> bool {
        !owner.is_barbarian()
            && crate::data::alpine_passes(
                self.setup.rule_experiments.faction_rules_off,
                self.player(owner).faction,
            )
    }

    /// Price only the final combat edge. Callers must verify a hostile military target.
    pub fn mountain_attack_cost(&self, u: &Unit, from: Hex, to: Hex) -> Option<i32> {
        let t = self.map.get(to)?;
        if t.terrain != Terrain::Mountains || self.can_cross_mountains(u.owner) {
            return None;
        }
        self.priced_step(u, from, to, crate::data::mountain_cost(t.road != 0))
    }

    /// Movement cost for `owner` entering tile `index`, allowing Coast (cost 1, no road bonus)
    /// once `owner` knows `Currency`. Generic `Map::move_cost` stays strictly land-only.
    #[inline]
    pub fn tile_move_cost_at_for(&self, owner: PlayerId, index: usize) -> Option<i32> {
        let t = &self.map.tiles[index];
        if t.terrain == Terrain::Mountains && self.can_cross_mountains(owner) {
            return Some(crate::data::mountain_cost(t.road != 0));
        }
        if (t.terrain == Terrain::Coast && self.can_embark_coast(owner))
            || (t.terrain == Terrain::Ocean && self.can_cross_ocean(owner))
        {
            return Some(1);
        }
        self.map.move_cost_at(index)
    }

    /// Movement cost for `owner` entering `h`, allowing Coast once `owner` knows `Currency`.
    #[inline]
    pub fn tile_move_cost_for(&self, owner: PlayerId, h: Hex) -> Option<i32> {
        self.map
            .index(h)
            .and_then(|i| self.tile_move_cost_at_for(owner, i))
    }

    /// What `u` pays to step from `from` into `to`: `tile_move_cost_for` under its own unit rules,
    /// including unbridged river crossing cost (`Map::step_cost`), or `None` when impassable. Both
    /// shore transitions (embarking onto Coast or disembarking from Coast onto any passable land,
    /// including rough terrain and Egyptian Chariot Archers) cost 1 move. Movement resolution and
    /// route previews both use this.
    pub fn unit_step_cost_from(&self, u: &Unit, from: Hex, to: Hex) -> Option<i32> {
        self.priced_step(u, from, to, self.tile_move_cost_for(u.owner, to)?)
    }

    fn priced_step(&self, u: &Unit, from: Hex, to: Hex, base: i32) -> Option<i32> {
        if self
            .map
            .get(from)
            .is_some_and(|t| self.setup.rule_experiments.embarked_on(t.terrain))
            || self
                .map
                .get(to)
                .is_some_and(|t| self.setup.rule_experiments.embarked_on(t.terrain))
        {
            return Some(1);
        }
        let river = i32::from(self.map.has_unbridged_river(from, to))
            * crate::rivers::RIVER_CROSSING_MOVE_COST;
        Some(if self.is_chariot_archer(u) {
            crate::data::chariot_step_cost(base, self.unit_moves_of(u)) + river
        } else {
            let light = self.ignores_rough_terrain(u);
            let ground = (self.map.get(to)).map_or(base, |t| over_ground(base, light, t.terrain));
            ground + river
        })
    }

    /// What `u` pays to enter `h` from its current position (`unit_step_cost_from(u, u.pos, h)`).
    pub fn unit_step_cost(&self, u: &Unit, h: Hex) -> Option<i32> {
        self.unit_step_cost_from(u, u.pos, h)
    }

    /// What `u` pays to step from `from` to adjacent `to`, including unbridged river crossing
    /// cost and Coast embarkation.
    pub fn unit_edge_cost(&self, u: &Unit, from: Hex, to: Hex) -> Option<i32> {
        self.unit_step_cost_from(u, from, to)
    }

    /// Whether `u` is an Egyptian Chariot Archer (`data::is_chariot_archer_rules`).
    pub fn is_chariot_archer(&self, u: &Unit) -> bool {
        !u.owner.is_barbarian()
            && crate::data::is_chariot_archer_rules(
                self.setup.rule_experiments.faction_rules_off,
                self.made_by(u),
                u.kind,
            )
    }

    /// Whether `u` is an Inca Warak'aq (`data::is_warakaq_rules`).
    pub fn is_warakaq(&self, u: &Unit) -> bool {
        !u.owner.is_barbarian()
            && crate::data::is_warakaq_rules(
                self.setup.rule_experiments.faction_rules_off,
                self.made_by(u),
                u.kind,
            )
    }

    /// Whether `u` ignores Hills/Forest movement penalties (`data::ignores_rough_terrain_rules`).
    pub fn ignores_rough_terrain(&self, u: &Unit) -> bool {
        !u.owner.is_barbarian()
            && crate::data::ignores_rough_terrain_rules(
                self.setup.rule_experiments.faction_rules_off,
                self.player(u.owner).faction,
                u.kind,
            )
    }

    #[inline]
    pub fn player(&self, id: PlayerId) -> &Player {
        if id.is_barbarian() {
            return &BARBARIAN_PLAYER;
        }
        &self.players[id.0 as usize]
    }

    #[inline]
    pub fn player_mut(&mut self, id: PlayerId) -> &mut Player {
        &mut self.players[id.0 as usize]
    }

    #[inline]
    pub fn team_of(&self, id: PlayerId) -> TeamId {
        self.player(id).team
    }

    #[inline]
    pub fn same_team(&self, a: PlayerId, b: PlayerId) -> bool {
        self.team_of(a) == self.team_of(b)
    }

    pub fn team_members(&self, team: TeamId) -> Vec<PlayerId> {
        self.players
            .iter()
            .filter(|p| p.team == team)
            .map(|p| p.id)
            .collect()
    }

    /// All team ids, sorted.
    pub fn teams(&self) -> Vec<TeamId> {
        let set: BTreeSet<TeamId> = self.players.iter().map(|p| p.team).collect();
        set.into_iter().collect()
    }

    pub fn units_at(&self, h: Hex) -> impl Iterator<Item = &Unit> {
        self.units.values().filter(move |u| u.pos == h)
    }

    pub fn city_at(&self, h: Hex) -> Option<&City> {
        self.cities.values().find(|c| c.pos == h)
    }

    pub fn cities_of(&self, p: PlayerId) -> impl Iterator<Item = &City> {
        self.cities.values().filter(move |c| c.owner == p)
    }

    pub fn units_of(&self, p: PlayerId) -> impl Iterator<Item = &Unit> {
        self.units.values().filter(move |u| u.owner == p)
    }

    pub fn capital_of(&self, p: PlayerId) -> Option<&City> {
        self.cities_of(p).find(|c| c.is_capital)
    }

    pub fn alloc_unit_id(&mut self) -> UnitId {
        self.next_unit_id = self
            .next_unit_id
            .checked_add(1)
            .expect("unit IDs exhausted");
        UnitId(self.next_unit_id)
    }

    pub fn alloc_city_id(&mut self) -> CityId {
        self.next_city_id = self
            .next_city_id
            .checked_add(1)
            .expect("city IDs exhausted");
        CityId(self.next_city_id)
    }

    /// FNV-1a 64 over the canonical JSON serialization. Equal states hash equally everywhere.
    /// The JSON is streamed into the hash, never held in memory: the bytes and so the hash are
    /// exactly those of `serde_json::to_vec(self)`.
    pub fn hash(&self) -> u64 {
        let mut hasher = Fnv1a(FNV_OFFSET);
        serde_json::to_writer(&mut hasher, self).expect("state serializes");
        hasher.0
    }
}

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

fn fnv1a_update(mut h: u64, bytes: &[u8]) -> u64 {
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(FNV_PRIME);
    }
    h
}

/// An `io::Write` that folds every byte written into an FNV-1a 64 state.
struct Fnv1a(u64);

impl std::io::Write for Fnv1a {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0 = fnv1a_update(self.0, bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

pub fn fnv1a(bytes: &[u8]) -> u64 {
    fnv1a_update(FNV_OFFSET, bytes)
}

fn is_zero(value: &u32) -> bool {
    *value == 0
}

fn science_conversion_is_gold(value: &ScienceConversion) -> bool {
    *value == ScienceConversion::Gold
}

fn is_zero_u8(v: &u8) -> bool {
    *v == 0
}

pub(crate) fn is_zero_i32(v: &i32) -> bool {
    *v == 0
}

pub(crate) fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streamed_hash_equals_hash_of_the_serialized_bytes() {
        let state = crate::new_game(&GameSetup::all_ai(7));
        let (next, _) = crate::resolve_turn(&state, &BTreeMap::new());
        for s in [&state, &next] {
            let bytes = serde_json::to_vec(s).unwrap();
            assert_eq!(s.hash(), fnv1a(&bytes));
        }
        assert_eq!(fnv1a(b""), FNV_OFFSET);
    }
}
