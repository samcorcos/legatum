//! Exact Rust legality mask generators and fast deterministic multi-head action decoder.
//!
//! All legality checks delegate directly to `legatum-core` rules (`economy::tech_available`,
//! `economy::can_produce`, `economy::buy_block`, `diplomacy::check_order`,
//! `rules::battle::ranged_target`, `rules::validate_orders`).

use legatum_core::bitset::BitSet;
use legatum_core::data;
use legatum_core::diplomacy::{self, TreatyKind};
use legatum_core::economy;
use legatum_core::hex::Hex;
use legatum_core::orders::Order;
use legatum_core::resources::{self, Resource};
use legatum_core::rules;
use legatum_core::state::{City, GameState, Player, Unit};
use legatum_core::types::{
    BuildingKind, CityId, IndustryProject, PlayerId, ProductionItem, TeamId, TechId, UnitKind,
};
use legatum_core::visibility;

/// Number of technologies in the Research head (`TechId::ALL.len()`).
pub const RESEARCH_ACTIONS: usize = 50;

const _: () = assert!(TechId::ALL.len() == RESEARCH_ACTIONS);
/// Maximum own cities controlled by the City Economy head.
pub const MAX_CITIES: usize = 16;
/// Number of macro choices per city in the City Economy head:
/// 0=keep/noop, 1=melee/mounted, 2=ranged, 3=settler, 4=scout, 5=building, 6=project, 7=gold-buy.
pub const CITY_ACTIONS: usize = 8;
/// Maximum rivals in the Diplomacy head.
pub const MAX_RIVALS: usize = 7;
/// Number of choices per rival in the Diplomacy head:
/// 0=noop, 1=declare war, 2=propose peace, 3=accept pending proposal.
pub const DIPLO_ACTIONS: usize = 4;
/// Maximum own units controlled by the Unit Tactics head.
pub const MAX_UNITS: usize = 32;
/// Number of choices per unit in the Unit Tactics head:
/// 0=skip, 1..=6=step/attack neighbor dir 0..6, 7=ranged attack, 8=found city, 9=sleep.
pub const UNIT_ACTIONS: usize = 10;

/// Flat `i32` action slice length per player:
/// `1 (research) + 16 (cities) + 7 (diplomacy) + 32 (units) = 56`.
pub const ACTION_DIM: usize = 1 + MAX_CITIES + MAX_RIVALS + MAX_UNITS;

/// Flat `u8` legality mask length per player:
/// `50 (research) + 16*8 (cities) + 7*4 (diplomacy) + 32*10 (units) = 526`.
pub const MASK_LEN: usize = RESEARCH_ACTIONS
    + MAX_CITIES * CITY_ACTIONS
    + MAX_RIVALS * DIPLO_ACTIONS
    + MAX_UNITS * UNIT_ACTIONS;

/// Multi-head discrete action for one player on one turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerAction {
    /// Tech index `0..50` or `-1` for no-op.
    pub research: i32,
    /// Per-city macro choice `0..8` (sorted by `CityId`).
    pub cities: [i32; MAX_CITIES],
    /// Per-rival diplomacy choice `0..4` (in `state.players` order, skipping self).
    pub diplomacy: [i32; MAX_RIVALS],
    /// Per-unit tactics choice `0..10` (sorted by `UnitId`).
    pub units: [i32; MAX_UNITS],
}

impl Default for PlayerAction {
    fn default() -> Self {
        Self {
            research: -1,
            cities: [0; MAX_CITIES],
            diplomacy: [0; MAX_RIVALS],
            units: [0; MAX_UNITS],
        }
    }
}

impl PlayerAction {
    /// Parse a `PlayerAction` from a flat `i32` slice of length >= `ACTION_DIM`.
    pub fn from_slice(slice: &[i32]) -> Self {
        let mut act = Self::default();
        if slice.is_empty() {
            return act;
        }
        act.research = slice[0];
        let mut off = 1;
        for c in &mut act.cities {
            if off < slice.len() {
                *c = slice[off];
            }
            off += 1;
        }
        for d in &mut act.diplomacy {
            if off < slice.len() {
                *d = slice[off];
            }
            off += 1;
        }
        for u in &mut act.units {
            if off < slice.len() {
                *u = slice[off];
            }
            off += 1;
        }
        act
    }

    /// Write into a flat `i32` slice of length >= `ACTION_DIM`.
    pub fn write_to_slice(&self, out: &mut [i32]) {
        assert!(out.len() >= ACTION_DIM);
        out[0] = self.research;
        let mut off = 1;
        out[off..off + MAX_CITIES].copy_from_slice(&self.cities);
        off += MAX_CITIES;
        out[off..off + MAX_RIVALS].copy_from_slice(&self.diplomacy);
        off += MAX_RIVALS;
        out[off..off + MAX_UNITS].copy_from_slice(&self.units);
    }
}

/// Exact binary legality masks (`1` = legal, `0` = illegal) for all four heads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerActionMasks {
    pub research: [u8; RESEARCH_ACTIONS],
    pub cities: [[u8; CITY_ACTIONS]; MAX_CITIES],
    pub diplomacy: [[u8; DIPLO_ACTIONS]; MAX_RIVALS],
    pub units: [[u8; UNIT_ACTIONS]; MAX_UNITS],
    pub num_cities: usize,
    pub num_rivals: usize,
    pub num_units: usize,
}

impl PlayerActionMasks {
    /// Write all four legality masks contiguously into a flat `u8` slice of length >= `MASK_LEN`.
    pub fn write_flat(&self, out: &mut [u8]) {
        assert!(out.len() >= MASK_LEN);
        let mut off = 0;
        out[off..off + RESEARCH_ACTIONS].copy_from_slice(&self.research);
        off += RESEARCH_ACTIONS;
        for c in &self.cities {
            out[off..off + CITY_ACTIONS].copy_from_slice(c);
            off += CITY_ACTIONS;
        }
        for d in &self.diplomacy {
            out[off..off + DIPLO_ACTIONS].copy_from_slice(d);
            off += DIPLO_ACTIONS;
        }
        for u in &self.units {
            out[off..off + UNIT_ACTIONS].copy_from_slice(u);
            off += UNIT_ACTIONS;
        }
    }
}

impl Default for PlayerActionMasks {
    fn default() -> Self {
        Self {
            research: [0; RESEARCH_ACTIONS],
            cities: [[0; CITY_ACTIONS]; MAX_CITIES],
            diplomacy: [[0; DIPLO_ACTIONS]; MAX_RIVALS],
            units: [[0; UNIT_ACTIONS]; MAX_UNITS],
            num_cities: 0,
            num_rivals: 0,
            num_units: 0,
        }
    }
}

/// Compute exact legality mask for the 50-tech Research head.
pub fn research_mask(state: &GameState, player: PlayerId) -> [u8; RESEARCH_ACTIONS] {
    let mut mask = [0u8; RESEARCH_ACTIONS];
    if (player.0 as usize) >= state.players.len() || !state.player(player).alive {
        return mask;
    }
    for (i, &tech) in TechId::ALL.iter().enumerate() {
        if economy::tech_available(state, player, tech) {
            mask[i] = 1;
        }
    }
    mask
}

/// Tracks projected strategic resource supply across sequential city orders in one turn
/// without cloning `GameState` on the common path.
#[derive(Default)]
struct StrategicSupplyTracker {
    /// Lazily cached `resources::spare(state, player, res, None)` per `Resource::STRATEGIC`.
    base_spare: [Option<i32>; Resource::STRATEGIC.len()],
    /// Cumulative delta to unreserved spare supply from earlier city orders decoded this turn.
    delta: [i32; Resource::STRATEGIC.len()],
}

impl StrategicSupplyTracker {
    fn is_clean(&self) -> bool {
        self.delta.iter().all(|&d| d == 0)
    }

    fn slot_of(player: &Player, item: ProductionItem) -> Option<usize> {
        resources::item_need_for(player, item)
            .and_then(|res| Resource::STRATEGIC.iter().position(|&r| r == res))
    }

    fn spare_for_city(
        &mut self,
        state: &GameState,
        player: PlayerId,
        resource: Resource,
        except: Option<&City>,
    ) -> i32 {
        let Some(slot) = Resource::STRATEGIC.iter().position(|&r| r == resource) else {
            return resources::spare(state, player, resource, except.map(|c| c.id));
        };
        let base = *self.base_spare[slot]
            .get_or_insert_with(|| resources::spare(state, player, resource, None));
        let returned = except
            .and_then(|c| c.producing)
            .and_then(|item| resources::item_need_for(state.player(player), item))
            .filter(|&r| r == resource)
            .map_or(0, |_| 1);
        base + self.delta[slot] + returned
    }

    fn record_set_production(&mut self, player: &Player, city: &City, item: ProductionItem) {
        if city.producing == Some(item) {
            return;
        }
        if let Some(old_slot) = city.producing.and_then(|old| Self::slot_of(player, old)) {
            self.delta[old_slot] += 1;
        }
        if let Some(new_slot) = Self::slot_of(player, item) {
            self.delta[new_slot] -= 1;
        }
    }

    fn record_buy(&mut self, player: &Player, city: &City, item: ProductionItem) {
        let Some(slot) = Self::slot_of(player, item) else {
            return;
        };
        // Buying an actively-produced building installs it (+1 in_use) and clears
        // `city.producing` (-1 reserved), leaving net spare supply unchanged when the
        // production queue is empty (non-empty queues project through core). Buying a unit
        // (even when `city.producing == Some(item)`) or a non-active building adds 1 in_use
        // without clearing `city.producing`.
        let clears_own_reservation = city.producing == Some(item)
            && matches!(
                item,
                ProductionItem::Building { .. }
                    | ProductionItem::Wonder { .. }
                    | ProductionItem::Improvement { .. }
            );
        if !clears_own_reservation {
            self.delta[slot] -= 1;
        }
    }
}

/// Exact equivalent of `resources::start_check::<economy::Blocked>(sim, city, item).is_none()`
/// against projected strategic supply in `tracker`.
fn start_supply_ok(
    state: &GameState,
    city: &City,
    item: ProductionItem,
    tracker: &mut StrategicSupplyTracker,
) -> bool {
    let p = state.player(city.owner);
    let Some(need) = resources::item_need_for(p, item) else {
        return true;
    };
    if let ProductionItem::Building { building } = item
        && let Some(below) = data::building_predecessor(building)
        && resources::idle_tier(p, city.id, below).is_some()
    {
        return false;
    }
    if !resources::known_to(need, &p.techs) {
        return false;
    }
    let ok = tracker.spare_for_city(state, city.owner, need, Some(city)) >= 1;
    if tracker.is_clean() {
        debug_assert_eq!(
            ok,
            resources::start_check::<economy::Blocked>(state, city, item).is_none()
        );
    }
    ok
}

fn can_start_or_keep(
    state: &GameState,
    city: &City,
    item: ProductionItem,
    tracker: &mut StrategicSupplyTracker,
) -> bool {
    economy::can_produce(state, city, item)
        && (city.producing == Some(item) || start_supply_ok(state, city, item, tracker))
}

/// Exact equivalent of `resources::buy_check::<economy::Blocked>(sim, city, item).is_none()`
/// against projected strategic supply in `tracker`.
fn buy_supply_ok(
    state: &GameState,
    city: &City,
    item: ProductionItem,
    tracker: &mut StrategicSupplyTracker,
) -> bool {
    let p = state.player(city.owner);
    let Some(need) = resources::item_need_for(p, item) else {
        return true;
    };
    if !resources::known_to(need, &p.techs) {
        return false;
    }
    let except = (city.producing == Some(item)).then_some(city);
    let ok = tracker.spare_for_city(state, city.owner, need, except) >= 1;
    if tracker.is_clean() {
        debug_assert_eq!(
            ok,
            resources::buy_check::<economy::Blocked>(state, city, item).is_none()
        );
    }
    ok
}

/// Exact buyability check against `remaining_gold` and projected strategic supply in `tracker`.
fn can_buy_item(
    state: &GameState,
    city: &City,
    item: ProductionItem,
    remaining_gold: i32,
    tracker: &mut StrategicSupplyTracker,
) -> Option<i32> {
    if !buy_supply_ok(state, city, item, tracker) {
        return None;
    }
    let cost = economy::buy_cost_for(state, city, item)?;
    if cost > remaining_gold {
        return None;
    }
    match economy::buy_block(state, city, item) {
        None => Some(cost),
        // `economy::buy_block` checks resource supply against the unmutated `state` BEFORE
        // checking gold; when an earlier city freed strategic supply this turn, `buy_supply_ok`
        // and `cost <= remaining_gold` supersede the stale `BuyBlock::Resource` result.
        Some(economy::BuyBlock::Resource) => Some(cost),
        Some(_) => None,
    }
}

fn best_melee_or_mounted(
    state: &GameState,
    city: &City,
    tracker: &mut StrategicSupplyTracker,
) -> Option<ProductionItem> {
    let mut best: Option<(i32, ProductionItem)> = None;
    let faction = state.player(city.owner).faction;
    let off = state.setup.rule_experiments.faction_rules_off;
    for &kind in &UnitKind::ALL {
        if matches!(
            kind,
            UnitKind::Scout | UnitKind::Settler | UnitKind::HeirToTheThrone
        ) {
            continue;
        }
        let stats = data::unit_stats_for_rules(off, faction, kind);
        if !stats.military || stats.ranged > 0 {
            continue;
        }
        let item = ProductionItem::Unit { unit: kind };
        if can_start_or_keep(state, city, item, tracker)
            && best.is_none_or(|(best_str, _)| stats.strength > best_str)
        {
            best = Some((stats.strength, item));
        }
    }
    best.map(|(_, item)| item)
}

fn best_ranged(
    state: &GameState,
    city: &City,
    tracker: &mut StrategicSupplyTracker,
) -> Option<ProductionItem> {
    let mut best: Option<(i32, ProductionItem)> = None;
    let faction = state.player(city.owner).faction;
    let off = state.setup.rule_experiments.faction_rules_off;
    for &kind in &UnitKind::ALL {
        let stats = data::unit_stats_for_rules(off, faction, kind);
        if !stats.military || stats.ranged <= 0 {
            continue;
        }
        let item = ProductionItem::Unit { unit: kind };
        if can_start_or_keep(state, city, item, tracker)
            && best.is_none_or(|(best_r, _)| stats.ranged > best_r)
        {
            best = Some((stats.ranged, item));
        }
    }
    best.map(|(_, item)| item)
}

fn best_building(
    state: &GameState,
    city: &City,
    tracker: &mut StrategicSupplyTracker,
) -> Option<ProductionItem> {
    let mut best: Option<(i32, ProductionItem)> = None;
    for &b in &BuildingKind::ALL {
        let item = ProductionItem::Building { building: b };
        if can_start_or_keep(state, city, item, tracker) {
            let cost = economy::city_production_cost(state, city, item);
            // Prefer cheaper foundational economy/science/defense buildings deterministically.
            if best.is_none_or(|(best_cost, _)| cost < best_cost) {
                best = Some((cost, item));
            }
        }
    }
    best.map(|(_, item)| item)
}

fn best_project(state: &GameState, city: &City) -> Option<ProductionItem> {
    for proj in [
        IndustryProject::Science,
        IndustryProject::Gold,
        IndustryProject::Food,
        IndustryProject::Grow,
    ] {
        let item = ProductionItem::Project { project: proj };
        if economy::can_produce(state, city, item) {
            return Some(item);
        }
    }
    None
}

fn best_buy_item(
    state: &GameState,
    city: &City,
    remaining_gold: i32,
    tracker: &mut StrategicSupplyTracker,
) -> Option<(ProductionItem, i32)> {
    if city.resistance > 0 || city.last_purchase_turn == Some(state.turn) {
        return None;
    }
    let faction = state.player(city.owner).faction;
    let off = state.setup.rule_experiments.faction_rules_off;

    // 1. Strongest buyable melee/mounted unit.
    let mut best_melee: Option<(i32, ProductionItem, i32)> = None;
    for &kind in &UnitKind::ALL {
        if matches!(
            kind,
            UnitKind::Scout | UnitKind::Settler | UnitKind::HeirToTheThrone
        ) {
            continue;
        }
        let stats = data::unit_stats_for_rules(off, faction, kind);
        if !stats.military || stats.ranged > 0 {
            continue;
        }
        let item = ProductionItem::Unit { unit: kind };
        if let Some(cost) = can_buy_item(state, city, item, remaining_gold, tracker)
            && best_melee.is_none_or(|(best_str, _, _)| stats.strength > best_str)
        {
            best_melee = Some((stats.strength, item, cost));
        }
    }
    if let Some((_, item, cost)) = best_melee {
        return Some((item, cost));
    }

    // 2. Strongest buyable ranged unit.
    let mut best_rng: Option<(i32, ProductionItem, i32)> = None;
    for &kind in &UnitKind::ALL {
        let stats = data::unit_stats_for_rules(off, faction, kind);
        if !stats.military || stats.ranged <= 0 {
            continue;
        }
        let item = ProductionItem::Unit { unit: kind };
        if let Some(cost) = can_buy_item(state, city, item, remaining_gold, tracker)
            && best_rng.is_none_or(|(best_r, _, _)| stats.ranged > best_r)
        {
            best_rng = Some((stats.ranged, item, cost));
        }
    }
    if let Some((_, item, cost)) = best_rng {
        return Some((item, cost));
    }

    // 3. Cheapest buyable building.
    let mut best_bldg: Option<(i32, ProductionItem, i32)> = None;
    for &b in &BuildingKind::ALL {
        let item = ProductionItem::Building { building: b };
        if let Some(cost) = can_buy_item(state, city, item, remaining_gold, tracker) {
            let prod_cost = economy::city_production_cost(state, city, item);
            if best_bldg.is_none_or(|(best_pc, _, _)| prod_cost < best_pc) {
                best_bldg = Some((prod_cost, item, cost));
            }
        }
    }
    best_bldg.map(|(_, item, cost)| (item, cost))
}

fn city_mask_with_tracker(
    state: &GameState,
    city: &City,
    remaining_gold: i32,
    tracker: &mut StrategicSupplyTracker,
) -> [u8; CITY_ACTIONS] {
    let mut mask = [0u8; CITY_ACTIONS];
    mask[0] = 1; // keep / no-op is always legal
    if best_melee_or_mounted(state, city, tracker).is_some() {
        mask[1] = 1;
    }
    if best_ranged(state, city, tracker).is_some() {
        mask[2] = 1;
    }
    if economy::can_produce(
        state,
        city,
        ProductionItem::Unit {
            unit: UnitKind::Settler,
        },
    ) {
        mask[3] = 1;
    }
    if economy::can_produce(
        state,
        city,
        ProductionItem::Unit {
            unit: UnitKind::Scout,
        },
    ) {
        mask[4] = 1;
    }
    if best_building(state, city, tracker).is_some() {
        mask[5] = 1;
    }
    if best_project(state, city).is_some() {
        mask[6] = 1;
    }
    if best_buy_item(state, city, remaining_gold, tracker).is_some() {
        mask[7] = 1;
    }
    mask
}

/// Compute exact legality mask for one city's 8 macro economy choices.
pub fn city_mask(state: &GameState, city: &City, remaining_gold: i32) -> [u8; CITY_ACTIONS] {
    let mut tracker = StrategicSupplyTracker::default();
    city_mask_with_tracker(state, city, remaining_gold, &mut tracker)
}

/// Compute exact legality mask for diplomacy actions against one rival.
///
/// Strictly gated on diplomatic contact (`met`) to preserve Pillar 6 fog isolation:
/// unmet rivals always emit `[1, 0, 0, 0]` so live `alive` / war state never leaks
/// through action masks before contact.
pub fn diplomacy_mask(state: &GameState, player: PlayerId, rival: PlayerId) -> [u8; DIPLO_ACTIONS] {
    let mut mask = [0u8; DIPLO_ACTIONS];
    mask[0] = 1; // no-op always legal
    if (player.0 as usize) >= state.players.len()
        || (rival.0 as usize) >= state.players.len()
        || !state.player(player).alive
    {
        return mask;
    }
    let my_team = state.team_of(player);
    let rival_team = state.team_of(rival);
    if my_team == rival_team {
        return mask;
    }
    let met = state
        .diplomacy
        .as_ref()
        .is_some_and(|d| d.met(my_team, rival_team));
    if !met || !state.player(rival).alive {
        return mask;
    }

    let war_order = Order::DeclareWar {
        against: rival_team,
        breach: false,
    };
    if diplomacy::check_order(state, player, &war_order).is_ok() {
        mask[1] = 1;
    }

    let peace_order = Order::ProposeTreaty {
        to: rival_team,
        kind: TreatyKind::Peace,
        gold: 0,
        gold_per_turn: 0,
        resources: Vec::new(),
    };
    if diplomacy::check_order(state, player, &peace_order).is_ok() {
        mask[2] = 1;
    }

    if let Some(d) = state.diplomacy.as_ref()
        && let Some(prop) = d
            .proposals
            .iter()
            .find(|p| p.from == rival_team && p.to == my_team)
    {
        let accept = Order::RespondToProposal {
            proposal: prop.id,
            accept: true,
            explanation: None,
        };
        if diplomacy::check_order(state, player, &accept).is_ok() {
            mask[3] = 1;
        }
    }

    mask
}

fn is_standing_in_allied_city(state: &GameState, unit: &Unit) -> bool {
    state
        .city_at(unit.pos)
        .is_some_and(|c| state.allied(c.owner, unit.owner))
}

fn can_step_to(
    state: &GameState,
    player: PlayerId,
    unit: &Unit,
    to: Hex,
    visible: &BitSet,
) -> bool {
    if rules::occupation::refusal(state, unit).is_some() {
        return false;
    }
    let Some(idx) = state.map.index(to) else {
        return false;
    };
    if state.tile_move_cost_at_for(player, idx).is_none() {
        return false;
    }
    if state
        .city_at(to)
        .is_some_and(|c| !state.same_team(player, c.owner) && state.allied(player, c.owner))
    {
        return false;
    }
    // Read tile ownership fog-safely (visible tiles are live; fogged tiles fall back to memory).
    let observed_owner = if visible.get(idx) {
        state.map.tiles[idx].owner
    } else {
        state
            .player(player)
            .tile_memory
            .get(idx)
            .and_then(|m| m.as_ref().and_then(|tm| tm.owner))
    };
    state.passage_allowed(player, unit.kind, observed_owner)
}

fn best_ranged_target(
    state: &GameState,
    player: PlayerId,
    unit: &Unit,
    vision: &mut Option<BitSet>,
) -> Option<Hex> {
    if is_standing_in_allied_city(state, unit) {
        return None;
    }
    let stats = state.unit_stats_of(unit);
    if stats.ranged <= 0 || stats.range <= 0 {
        return None;
    }
    let mut best: Option<(i32, Hex)> = None;
    for target in unit.pos.within_iter(stats.range) {
        if target == unit.pos || !state.map.contains(target) {
            continue;
        }
        if rules::battle::ranged_target(state, player, unit.id, target, vision).is_ok() {
            let dist = unit.pos.distance(target);
            if best.is_none_or(|(best_d, best_h)| (dist, target) < (best_d, best_h)) {
                best = Some((dist, target));
            }
        }
    }
    best.map(|(_, h)| h)
}

/// Compute exact legality mask for one unit's 10 tactics choices.
pub fn unit_mask(
    state: &GameState,
    player: PlayerId,
    unit: &Unit,
    visible: &BitSet,
    vision_cache: &mut Option<BitSet>,
) -> [u8; UNIT_ACTIONS] {
    let mut mask = [0u8; UNIT_ACTIONS];
    let in_allied_city = is_standing_in_allied_city(state, unit);

    let mut any_move = false;
    for dir in 0..6 {
        let to = unit.pos.neighbor(dir);
        if can_step_to(state, player, unit, to, visible) {
            mask[1 + dir] = 1;
            any_move = true;
        }
    }

    if in_allied_city {
        // Core rules require moving out of an allied city; fall back to skip only if boxed in.
        if !any_move {
            mask[0] = 1;
        }
        return mask;
    }

    mask[0] = 1; // skip always legal outside allied cities
    mask[9] = 1; // sleep always legal outside allied cities

    if best_ranged_target(state, player, unit, vision_cache).is_some() {
        mask[7] = 1;
    }

    if rules::validate_orders(state, player, &[Order::FoundCity { unit: unit.id }]).is_empty() {
        mask[8] = 1;
    }

    mask
}

/// Compute all exact legality masks for `player`.
pub fn compute_action_masks(state: &GameState, player: PlayerId) -> PlayerActionMasks {
    let mut masks = PlayerActionMasks::default();
    if (player.0 as usize) >= state.players.len() || !state.player(player).alive {
        return masks;
    }

    masks.research = research_mask(state, player);

    let gold = state.player(player).gold;
    let mut supply_tracker = StrategicSupplyTracker::default();
    for (idx, city) in state.cities_of(player).take(MAX_CITIES).enumerate() {
        masks.cities[idx] = city_mask_with_tracker(state, city, gold, &mut supply_tracker);
        masks.num_cities = idx + 1;
    }

    let mut rival_idx = 0usize;
    for other in &state.players {
        if other.id == player {
            continue;
        }
        if rival_idx >= MAX_RIVALS {
            break;
        }
        masks.diplomacy[rival_idx] = diplomacy_mask(state, player, other.id);
        rival_idx += 1;
    }
    masks.num_rivals = rival_idx;

    let visible = visibility::visible_tiles(state, state.team_of(player));
    let mut vision_cache = Some(visible.clone());
    for (idx, unit) in state.units_of(player).take(MAX_UNITS).enumerate() {
        masks.units[idx] = unit_mask(state, player, unit, &visible, &mut vision_cache);
        masks.num_units = idx + 1;
    }

    masks
}

/// Deterministically decode a `PlayerAction` into legal `legatum_core::orders::Order`s.
///
/// Any illegal or out-of-range action index is cleanly ignored (no-op), guaranteeing
/// deterministic, panic-free execution against `legatum-core`.
pub fn decode_orders(state: &GameState, player: PlayerId, action: &PlayerAction) -> Vec<Order> {
    if (player.0 as usize) >= state.players.len() {
        return Vec::new();
    }
    let p = state.player(player);
    if !p.alive {
        return Vec::new();
    }

    let mut orders = Vec::new();

    // 1. Research head
    if action.research >= 0 && (action.research as usize) < RESEARCH_ACTIONS {
        let tech = TechId::ALL[action.research as usize];
        if economy::tech_available(state, player, tech) && p.researching != Some(tech) {
            orders.push(Order::SetResearch { tech });
        }
    }

    // 2. City Economy head
    let city_ids: Vec<CityId> = state
        .cities_of(player)
        .take(MAX_CITIES)
        .map(|c| c.id)
        .collect();
    let city_orders_start = orders.len();
    let mut projected: Option<GameState> = None;
    let mut remaining_gold = p.gold;
    let mut supply_tracker = StrategicSupplyTracker::default();
    for (idx, &city_id) in city_ids.iter().enumerate() {
        let choice = action.cities[idx];
        let mut needs_projection = false;
        {
            let cur_state = projected.as_ref().unwrap_or(state);
            let Some(city) = cur_state.cities.get(&city_id) else {
                continue;
            };
            let cur_player = cur_state.player(player);
            match choice {
                1 => {
                    if let Some(item) = best_melee_or_mounted(cur_state, city, &mut supply_tracker)
                        && city.producing != Some(item)
                    {
                        supply_tracker.record_set_production(cur_player, city, item);
                        orders.push(Order::SetProduction {
                            city: city.id,
                            item,
                        });
                    }
                }
                2 => {
                    if let Some(item) = best_ranged(cur_state, city, &mut supply_tracker)
                        && city.producing != Some(item)
                    {
                        supply_tracker.record_set_production(cur_player, city, item);
                        orders.push(Order::SetProduction {
                            city: city.id,
                            item,
                        });
                    }
                }
                3 => {
                    let item = ProductionItem::Unit {
                        unit: UnitKind::Settler,
                    };
                    if economy::can_produce(cur_state, city, item) && city.producing != Some(item) {
                        supply_tracker.record_set_production(cur_player, city, item);
                        orders.push(Order::SetProduction {
                            city: city.id,
                            item,
                        });
                    }
                }
                4 => {
                    let item = ProductionItem::Unit {
                        unit: UnitKind::Scout,
                    };
                    if economy::can_produce(cur_state, city, item) && city.producing != Some(item) {
                        supply_tracker.record_set_production(cur_player, city, item);
                        orders.push(Order::SetProduction {
                            city: city.id,
                            item,
                        });
                    }
                }
                5 => {
                    if let Some(item) = best_building(cur_state, city, &mut supply_tracker)
                        && city.producing != Some(item)
                    {
                        supply_tracker.record_set_production(cur_player, city, item);
                        orders.push(Order::SetProduction {
                            city: city.id,
                            item,
                        });
                    }
                }
                6 => {
                    if let Some(item) = best_project(cur_state, city)
                        && city.producing != Some(item)
                    {
                        supply_tracker.record_set_production(cur_player, city, item);
                        orders.push(Order::SetProduction {
                            city: city.id,
                            item,
                        });
                    }
                }
                7 => {
                    if let Some((item, cost)) =
                        best_buy_item(cur_state, city, remaining_gold, &mut supply_tracker)
                    {
                        let has_remaining_city_actions = ((idx + 1)..city_ids.len())
                            .any(|j| (1..=7).contains(&action.cities[j]));
                        if has_remaining_city_actions {
                            let queue_advance = city.producing == Some(item)
                                && !city.production_queue.is_empty()
                                && matches!(
                                    item,
                                    ProductionItem::Building { .. }
                                        | ProductionItem::Wonder { .. }
                                        | ProductionItem::Improvement { .. }
                                );
                            let conscription_shrink =
                                economy::russia_conscription_applies(cur_state, player, item);
                            let close_spawn_overlap =
                                matches!(
                                    item,
                                    ProductionItem::Unit { unit } if !data::is_aircraft(unit)
                                ) && city_ids[idx + 1..].iter().any(|&other_id| {
                                    cur_state
                                        .cities
                                        .get(&other_id)
                                        .is_some_and(|other| city.pos.distance(other.pos) <= 2)
                                });
                            needs_projection =
                                queue_advance || conscription_shrink || close_spawn_overlap;
                        }
                        supply_tracker.record_buy(cur_player, city, item);
                        remaining_gold = remaining_gold.saturating_sub(cost);
                        orders.push(Order::BuyItem {
                            city: city.id,
                            item,
                        });
                    }
                }
                _ => {}
            }
        }
        if needs_projection {
            let (errs, next_state) = rules::cities::validate_city_orders_projected(
                state,
                player,
                &orders[city_orders_start..],
            );
            debug_assert!(
                errs.is_empty(),
                "decoded city orders failed core validation: {errs:?}"
            );
            remaining_gold = next_state.player(player).gold;
            supply_tracker = StrategicSupplyTracker::default();
            projected = Some(next_state);
        }
    }

    // 3. Diplomacy head
    let my_team = p.team;
    let mut ordered_teams: Vec<TeamId> = Vec::with_capacity(MAX_RIVALS);
    let mut rival_idx = 0usize;
    for other in &state.players {
        if other.id == player {
            continue;
        }
        if rival_idx >= MAX_RIVALS {
            break;
        }
        let choice = action.diplomacy[rival_idx];
        rival_idx += 1;
        let met = state
            .diplomacy
            .as_ref()
            .is_some_and(|d| d.met(my_team, other.team));
        if !met || !other.alive || other.team == my_team || ordered_teams.contains(&other.team) {
            continue;
        }
        match choice {
            1 => {
                let ord = Order::DeclareWar {
                    against: other.team,
                    breach: false,
                };
                if diplomacy::check_order(state, player, &ord).is_ok() {
                    ordered_teams.push(other.team);
                    orders.push(ord);
                }
            }
            2 => {
                let ord = Order::ProposeTreaty {
                    to: other.team,
                    kind: TreatyKind::Peace,
                    gold: 0,
                    gold_per_turn: 0,
                    resources: Vec::new(),
                };
                if diplomacy::check_order(state, player, &ord).is_ok() {
                    ordered_teams.push(other.team);
                    orders.push(ord);
                }
            }
            3 => {
                if let Some(d) = state.diplomacy.as_ref()
                    && let Some(prop) = d
                        .proposals
                        .iter()
                        .find(|pr| pr.from == other.team && pr.to == my_team)
                {
                    let ord = Order::RespondToProposal {
                        proposal: prop.id,
                        accept: true,
                        explanation: None,
                    };
                    if diplomacy::check_order(state, player, &ord).is_ok() {
                        ordered_teams.push(other.team);
                        orders.push(ord);
                    }
                }
            }
            _ => {}
        }
    }

    // 4. Unit Tactics head
    let visible = visibility::visible_tiles(state, my_team);
    let mut vision_cache = Some(visible.clone());
    for (idx, unit) in state.units_of(player).take(MAX_UNITS).enumerate() {
        let choice = action.units[idx];
        let in_allied_city = is_standing_in_allied_city(state, unit);
        match choice {
            1..=6 => {
                let dir = (choice - 1) as usize;
                let to = unit.pos.neighbor(dir);
                if can_step_to(state, player, unit, to, &visible) {
                    orders.push(Order::MoveUnit { unit: unit.id, to });
                }
            }
            7 if !in_allied_city => {
                if let Some(target) = best_ranged_target(state, player, unit, &mut vision_cache) {
                    orders.push(Order::RangedAttack {
                        unit: unit.id,
                        target,
                    });
                }
            }
            8 if !in_allied_city => {
                let ord = Order::FoundCity { unit: unit.id };
                if rules::validate_orders(state, player, std::slice::from_ref(&ord)).is_empty() {
                    orders.push(ord);
                }
            }
            9 if !in_allied_city => {
                orders.push(Order::SleepUnit {
                    unit: unit.id,
                    until_healed: false,
                });
            }
            _ if !in_allied_city => {
                orders.push(Order::SkipUnit { unit: unit.id });
            }
            _ => {}
        }
    }

    orders
}

/// Deterministic splitmix64 step for fast masked random rollouts.
#[inline]
fn next_u64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

#[inline]
fn pick_from_mask(mask: &[u8], rng: &mut u64) -> i32 {
    let count = mask.iter().filter(|&&m| m != 0).count();
    if count == 0 {
        return -1;
    }
    let mut target = (next_u64(rng) as usize) % count;
    for (idx, &m) in mask.iter().enumerate() {
        if m != 0 {
            if target == 0 {
                return idx as i32;
            }
            target -= 1;
        }
    }
    -1
}

/// Sample a deterministic legal `PlayerAction` uniformly from the valid entries in `masks`.
pub fn sample_masked_action(masks: &PlayerActionMasks, rng: &mut u64) -> PlayerAction {
    let mut act = PlayerAction {
        research: pick_from_mask(&masks.research, rng),
        ..Default::default()
    };
    for i in 0..masks.num_cities {
        let choice = pick_from_mask(&masks.cities[i], rng);
        act.cities[i] = choice.max(0);
    }
    for i in 0..masks.num_rivals {
        let choice = pick_from_mask(&masks.diplomacy[i], rng);
        act.diplomacy[i] = choice.max(0);
    }
    for i in 0..masks.num_units {
        let choice = pick_from_mask(&masks.units[i], rng);
        act.units[i] = choice.max(0);
    }
    act
}
