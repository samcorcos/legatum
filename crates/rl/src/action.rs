//! Exact Rust legality mask generators and fast deterministic multi-head action decoder.
//!
//! All legality checks delegate directly to `legatum-core` rules (`economy::tech_available`,
//! `economy::can_produce`, `economy::buy_block`, `diplomacy::check_order`,
//! `rules::battle::ranged_target`, `rules::validate_orders`).

use legatum_core::bitset::BitSet;
use legatum_core::data::{self, EMBARK_TECH};
use legatum_core::diplomacy::{self, TreatyKind};
use legatum_core::economy;
use legatum_core::hex::Hex;
use legatum_core::orders::Order;
use legatum_core::rules;
use legatum_core::state::{City, GameState, Unit};
use legatum_core::types::{
    BuildingKind, IndustryProject, PlayerId, ProductionItem, TechId, Terrain, UnitKind,
};
use legatum_core::visibility;

/// Number of technologies in the Research head (`TechId::ALL.len()`).
pub const RESEARCH_ACTIONS: usize = 50;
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
    if !state.player(player).alive {
        return mask;
    }
    for (i, &tech) in TechId::ALL.iter().enumerate() {
        if economy::tech_available(state, player, tech) {
            mask[i] = 1;
        }
    }
    mask
}

fn best_melee_or_mounted(state: &GameState, city: &City) -> Option<ProductionItem> {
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
        if economy::can_produce(state, city, item)
            && best.is_none_or(|(best_str, _)| stats.strength > best_str)
        {
            best = Some((stats.strength, item));
        }
    }
    best.map(|(_, item)| item)
}

fn best_ranged(state: &GameState, city: &City) -> Option<ProductionItem> {
    let mut best: Option<(i32, ProductionItem)> = None;
    let faction = state.player(city.owner).faction;
    let off = state.setup.rule_experiments.faction_rules_off;
    for &kind in &UnitKind::ALL {
        let stats = data::unit_stats_for_rules(off, faction, kind);
        if !stats.military || stats.ranged <= 0 {
            continue;
        }
        let item = ProductionItem::Unit { unit: kind };
        if economy::can_produce(state, city, item)
            && best.is_none_or(|(best_r, _)| stats.ranged > best_r)
        {
            best = Some((stats.ranged, item));
        }
    }
    best.map(|(_, item)| item)
}

fn best_building(state: &GameState, city: &City) -> Option<ProductionItem> {
    let mut best: Option<(i32, ProductionItem)> = None;
    for &b in &BuildingKind::ALL {
        let item = ProductionItem::Building { building: b };
        if economy::can_produce(state, city, item) {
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

fn best_air_or_scout(state: &GameState, city: &City) -> Option<ProductionItem> {
    for kind in [
        UnitKind::Bomber,
        UnitKind::Fighter,
        UnitKind::Biplane,
        UnitKind::Scout,
    ] {
        let item = ProductionItem::Unit { unit: kind };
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
) -> Option<(ProductionItem, i32)> {
    let candidates = [
        best_air_or_scout(state, city).filter(|item| {
            !matches!(
                item,
                ProductionItem::Unit {
                    unit: UnitKind::Scout
                }
            )
        }),
        best_melee_or_mounted(state, city),
        best_ranged(state, city),
        best_building(state, city),
    ];
    for item in candidates.into_iter().flatten() {
        if economy::buy_block(state, city, item).is_none()
            && let Some(cost) = economy::buy_cost_for(state, city, item)
            && cost <= remaining_gold
        {
            return Some((item, cost));
        }
    }
    None
}

/// Compute exact legality mask for one city's 8 macro economy choices.
pub fn city_mask(state: &GameState, city: &City, remaining_gold: i32) -> [u8; CITY_ACTIONS] {
    let mut mask = [0u8; CITY_ACTIONS];
    mask[0] = 1; // keep / no-op is always legal
    if best_melee_or_mounted(state, city).is_some() {
        mask[1] = 1;
    }
    if best_ranged(state, city).is_some() {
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
    if best_air_or_scout(state, city).is_some() {
        mask[4] = 1;
    }
    if best_building(state, city).is_some() {
        mask[5] = 1;
    }
    if best_project(state, city).is_some() {
        mask[6] = 1;
    }
    if best_buy_item(state, city, remaining_gold).is_some() {
        mask[7] = 1;
    }
    mask
}

/// Compute exact legality mask for diplomacy actions against one rival.
pub fn diplomacy_mask(state: &GameState, player: PlayerId, rival: PlayerId) -> [u8; DIPLO_ACTIONS] {
    let mut mask = [0u8; DIPLO_ACTIONS];
    mask[0] = 1; // no-op always legal
    if !state.player(player).alive || !state.player(rival).alive {
        return mask;
    }
    let my_team = state.team_of(player);
    let rival_team = state.team_of(rival);
    if my_team == rival_team {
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

fn can_step_to(
    state: &GameState,
    player: PlayerId,
    unit: &Unit,
    to: Hex,
    visible: &BitSet,
) -> bool {
    let Some(idx) = state.map.index(to) else {
        return false;
    };
    let tile = &state.map.tiles[idx];
    let passable = if tile.terrain == Terrain::Coast {
        state.player(player).techs.contains(&EMBARK_TECH)
    } else {
        tile.terrain.move_cost().is_some()
    };
    if !passable {
        return false;
    }
    if state.passage_allowed(player, unit.kind, tile.owner) {
        return true;
    }
    // Attacking a visible hostile unit or city on an adjacent tile is legal for military units.
    let stats = data::unit_stats(unit.kind);
    if !stats.military || !visible.get(idx) {
        return false;
    }
    let hostile_unit = state
        .units_at(to)
        .any(|u| rules::hostile(state, player, u.owner));
    let hostile_city = state
        .city_at(to)
        .is_some_and(|c| rules::hostile(state, player, c.owner));
    hostile_unit || hostile_city
}

fn best_ranged_target(
    state: &GameState,
    player: PlayerId,
    unit: &Unit,
    vision: &mut Option<BitSet>,
) -> Option<Hex> {
    let stats = data::unit_stats_for_rules(
        state.setup.rule_experiments.faction_rules_off,
        state.player(player).faction,
        unit.kind,
    );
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
    mask[0] = 1; // skip always legal
    mask[9] = 1; // sleep always legal

    for dir in 0..6 {
        let to = unit.pos.neighbor(dir);
        if can_step_to(state, player, unit, to, visible) {
            mask[1 + dir] = 1;
        }
    }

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
    if !state.player(player).alive {
        return masks;
    }

    masks.research = research_mask(state, player);

    let gold = state.player(player).gold;
    for (idx, city) in state.cities_of(player).take(MAX_CITIES).enumerate() {
        masks.cities[idx] = city_mask(state, city, gold);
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

/// Compute exact legality masks for a Hybrid Neural Commander seat:
/// - `research`, `cities`, `diplomacy`: exact macro legality masks (`0 = Keep Hard AI`)
/// - `units[0]`: all 10 empire strategic posture / upgrade modes (`0 = Stock Hard`)
/// - `units[1..MAX_UNITS]`: forced `[1, 0, ...]` (no 1-hex micro; Hard AI handles tactics)
pub fn compute_hybrid_action_masks(state: &GameState, player: PlayerId) -> PlayerActionMasks {
    let mut masks = PlayerActionMasks::default();
    if !state.player(player).alive {
        return masks;
    }

    // Keep Hard AI's tech queue (steered via the strategic posture head in units[0])
    // so Step-0 hybrid policy matches Hard AI's exact research path instead of random techs.
    // (masks.research stays all-zeros -> no-op).

    let gold = state.player(player).gold;
    for (idx, city) in state.cities_of(player).take(MAX_CITIES).enumerate() {
        let mut cm = city_mask(state, city, gold);
        // Protect in-progress builds from mid-build thrashing; still allow Keep (0) and Gold-Buy (7).
        if city.producing.is_some() && city.production_stored > 0 {
            for slot in &mut cm[1..7] {
                *slot = 0;
            }
        }
        masks.cities[idx] = cm;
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

    masks.units[0] = [1u8; UNIT_ACTIONS];
    for slot in masks.units.iter_mut().skip(1) {
        *slot = [0u8; UNIT_ACTIONS];
        slot[0] = 1;
    }
    masks.num_units = 1;

    masks
}

/// Merge a Hybrid Neural Commander's macro overrides on top of a backing Hard AI's orders.
///
/// Any slot set to `0` (`Keep`) preserves the Hard AI's exact order. Non-zero overrides
/// replace only the corresponding Research, City Production/Buy, or Diplomacy order while
/// keeping all Hard AI tactical movement, attacks, air ops, tile buys, and promotions intact.
pub fn merge_hybrid_orders(
    state: &GameState,
    player: PlayerId,
    action: &PlayerAction,
    mut orders: Vec<Order>,
) -> Vec<Order> {
    let p = state.player(player);
    if !p.alive {
        return Vec::new();
    }

    // 1. Research override
    if action.research >= 0 && (action.research as usize) < RESEARCH_ACTIONS {
        let tech = TechId::ALL[action.research as usize];
        if economy::tech_available(state, player, tech) {
            orders.retain(|o| {
                !matches!(
                    o,
                    Order::SetResearch { .. } | Order::SetResearchQueue { .. }
                )
            });
            if p.researching != Some(tech) {
                orders.push(Order::SetResearch { tech });
            }
        }
    }

    // 2. Per-city production & gold-buy overrides (0 = keep Hard AI's choice)
    let mut remaining_gold = p.gold;
    for (idx, city) in state.cities_of(player).take(MAX_CITIES).enumerate() {
        let choice = action.cities[idx];
        if choice == 0 {
            continue;
        }
        let override_order = match choice {
            1 => best_melee_or_mounted(state, city).map(|item| Order::SetProduction {
                city: city.id,
                item,
            }),
            2 => best_ranged(state, city).map(|item| Order::SetProduction {
                city: city.id,
                item,
            }),
            3 => {
                let item = ProductionItem::Unit {
                    unit: UnitKind::Settler,
                };
                if economy::can_produce(state, city, item) {
                    Some(Order::SetProduction {
                        city: city.id,
                        item,
                    })
                } else {
                    None
                }
            }
            4 => best_air_or_scout(state, city).map(|item| Order::SetProduction {
                city: city.id,
                item,
            }),
            5 => best_building(state, city).map(|item| Order::SetProduction {
                city: city.id,
                item,
            }),
            6 => best_project(state, city).map(|item| Order::SetProduction {
                city: city.id,
                item,
            }),
            7 => best_buy_item(state, city, remaining_gold).map(|(item, cost)| {
                remaining_gold = remaining_gold.saturating_sub(cost);
                Order::BuyItem {
                    city: city.id,
                    item,
                }
            }),
            _ => None,
        };
        if let Some(new_order) = override_order {
            orders.retain(|o| match o {
                Order::SetProduction { city: cid, .. } | Order::BuyItem { city: cid, .. } => {
                    *cid != city.id
                }
                _ => true,
            });
            let redundant = matches!(
                new_order,
                Order::SetProduction { item, .. } if city.producing == Some(item)
            );
            if !redundant {
                orders.push(new_order);
            }
        }
    }

    // 3. Per-rival diplomacy overrides (0 = keep Hard AI's diplomacy)
    let my_team = p.team;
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
        if choice == 0 || !other.alive {
            continue;
        }
        let rival_team = state.team_of(other.id);
        if my_team == rival_team {
            continue;
        }
        match choice {
            1 => {
                let order = Order::DeclareWar {
                    against: rival_team,
                    breach: false,
                };
                if diplomacy::check_order(state, player, &order).is_ok() {
                    orders.retain(|o| !matches!(
                        o,
                        Order::DeclareWar { against, .. } if *against == rival_team
                    ));
                    orders.push(order);
                }
            }
            2 => {
                let order = Order::ProposeTreaty {
                    to: rival_team,
                    kind: TreatyKind::Peace,
                    gold: 0,
                    gold_per_turn: 0,
                    resources: Vec::new(),
                };
                if diplomacy::check_order(state, player, &order).is_ok() {
                    orders.retain(|o| !matches!(
                        o,
                        Order::ProposeTreaty { to, .. } if *to == rival_team
                    ));
                    orders.push(order);
                }
            }
            3 => {
                if let Some(d) = state.diplomacy.as_ref()
                    && let Some(prop) = d
                        .proposals
                        .iter()
                        .find(|pr| pr.from == rival_team && pr.to == my_team)
                {
                    let order = Order::RespondToProposal {
                        proposal: prop.id,
                        accept: true,
                        explanation: None,
                    };
                    if diplomacy::check_order(state, player, &order).is_ok() {
                        orders.retain(|o| !matches!(
                            o,
                            Order::RespondToProposal { proposal, .. } if *proposal == prop.id
                        ));
                        orders.push(order);
                    }
                }
            }
            _ => {}
        }
    }

    // 4. Optional force-upgrade pass when strategic_mode (units[0]) >= 6
    if action.units[0] >= 6
        && !matches!(
            p.faction,
            legatum_core::types::Faction::Inca
                | legatum_core::types::Faction::Switzerland
                | legatum_core::types::Faction::Byzantium
        )
        && remaining_gold > 250
    {
        for u in state.units_of(player) {
            let already_upgrading = orders
                .iter()
                .any(|o| matches!(o, Order::UpgradeUnit { unit } if *unit == u.id));
            if already_upgrading {
                continue;
            }
            let upg = Order::UpgradeUnit { unit: u.id };
            if rules::validate_orders(state, player, &[upg.clone()]).is_empty() {
                orders.push(upg);
            }
        }
    }

    orders
}

/// Deterministically decode a `PlayerAction` into legal `legatum_core::orders::Order`s.
///
/// Any illegal or out-of-range action index is cleanly ignored (no-op), guaranteeing
/// deterministic, panic-free execution against `legatum-core`.
pub fn decode_orders(state: &GameState, player: PlayerId, action: &PlayerAction) -> Vec<Order> {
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
    let mut remaining_gold = p.gold;
    for (idx, city) in state.cities_of(player).take(MAX_CITIES).enumerate() {
        let choice = action.cities[idx];
        match choice {
            1 => {
                if let Some(item) = best_melee_or_mounted(state, city)
                    && city.producing != Some(item)
                {
                    orders.push(Order::SetProduction {
                        city: city.id,
                        item,
                    });
                }
            }
            2 => {
                if let Some(item) = best_ranged(state, city)
                    && city.producing != Some(item)
                {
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
                if economy::can_produce(state, city, item) && city.producing != Some(item) {
                    orders.push(Order::SetProduction {
                        city: city.id,
                        item,
                    });
                }
            }
            4 => {
                if let Some(item) = best_air_or_scout(state, city)
                    && city.producing != Some(item)
                {
                    orders.push(Order::SetProduction {
                        city: city.id,
                        item,
                    });
                }
            }
            5 => {
                if let Some(item) = best_building(state, city)
                    && city.producing != Some(item)
                {
                    orders.push(Order::SetProduction {
                        city: city.id,
                        item,
                    });
                }
            }
            6 => {
                if let Some(item) = best_project(state, city)
                    && city.producing != Some(item)
                {
                    orders.push(Order::SetProduction {
                        city: city.id,
                        item,
                    });
                }
            }
            7 => {
                if let Some((item, cost)) = best_buy_item(state, city, remaining_gold) {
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

    // 3. Diplomacy head
    let my_team = p.team;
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
        if !other.alive || other.team == my_team {
            continue;
        }
        match choice {
            1 => {
                let ord = Order::DeclareWar {
                    against: other.team,
                    breach: false,
                };
                if diplomacy::check_order(state, player, &ord).is_ok() {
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
        match choice {
            1..=6 => {
                let dir = (choice - 1) as usize;
                let to = unit.pos.neighbor(dir);
                if can_step_to(state, player, unit, to, &visible) {
                    orders.push(Order::MoveUnit { unit: unit.id, to });
                }
            }
            7 => {
                if let Some(target) = best_ranged_target(state, player, unit, &mut vision_cache) {
                    orders.push(Order::RangedAttack {
                        unit: unit.id,
                        target,
                    });
                }
            }
            8 => {
                let ord = Order::FoundCity { unit: unit.id };
                if rules::validate_orders(state, player, std::slice::from_ref(&ord)).is_empty() {
                    orders.push(ord);
                }
            }
            9 => {
                orders.push(Order::SleepUnit {
                    unit: unit.id,
                    until_healed: false,
                });
            }
            _ => {
                orders.push(Order::SkipUnit { unit: unit.id });
            }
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
