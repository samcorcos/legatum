//! Industry (Beta) (#3333): opt-in mid-to-late-game industrial logistics mode.
//!
//! Strictly gated behind `GameSetup::industry` / `RuleExperiments::industry` (default `false`;
//! all new setup/save/view fields are omitted when off).
//!
//! Core mechanics when `industry` is enabled:
//! - Uneven contested borderland Coal & Oil fields (`resources::placement`).
//! - Building supply simplification: `University`, `Bank`, `StockExchange`, and `ResearchLab`
//!   consume no strategic supply; `Forge` (1 Iron) and `Factory` (1 Coal, waived by Fusion Power)
//!   remain the industrial foundation.
//! - Processed Goods (continuous supply, zero stockpiles): each owned, non-resisting city with a
//!   working `Factory` supplies `1 Steel` unless converted to ammonia. A Haber–Bosch Plant
//!   reserves that Steel during construction and then provides 2 domestic Niter. Fertilizer
//!   Works commits one Niter for its city's Farms. Each `1 Steel + 1 spare Oil`
//!   (once `Combustion` is known) yields `1 Machines`.
//! - Hard military progression: Armour and Aircraft require `1 Machines` supply (plus `1 Silicon`
//!   for Future Autonomous Armour / Stealth aircraft) AND a working `Factory` in the building city
//!   to train or buy. Foot Infantry & Artillery (`TrenchInfantry..RocketArtillery`) use `Iron`.
//! - Egypt (`EgyptNile`) may build `Workshop`, `Forge`, `Factory` (and `HighlandParkFordPlant`)
//!   with stripped 0 Production yield for their strategic industrial utility, and does not skip
//!   `BronzeWorking` or `AssemblyLine`.
//! - Contestable road corridors: an idle or project-running working `Factory` city with unused
//!   `Steel` capacity projects its local Production along an unblocked road to accelerate a
//!   connected friendly city building `Workshop`, `Forge`, or `Factory` (1 donor per recipient,
//!   1 recipient per donor, single post-combat snapshot, never re-exported, unused Production stays
//!   local).

use crate::economy::{self, Reason};
use crate::experiments::RuleExperiments;
use crate::hex::Hex;
use crate::resources::{self, Resource};
use crate::roads::{self, RoadLinkStatus};
use crate::state::{City, GameSetup, GameState};
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

/// Steel output of a working Factory that has not been specialized for ammonia.
pub const STEEL_PER_FACTORY: i32 = 1;

/// Ammonia from one specialized Factory, measured in domestic Niter supply.
pub const NITER_PER_PLANT: i32 = 2;

pub const PLANT: ProductionItem = ProductionItem::Building {
    building: BuildingKind::HaberBoschPlant,
};

/// Whether a city's Factory Steel is diverted to ammonia synthesis (either converting or built).
pub fn steel_diverted_for(producing: Option<ProductionItem>, has_plant: bool) -> bool {
    producing == Some(PLANT) || has_plant
}

/// Conversion holds the Factory's Steel from the start, but yields Niter only on completion.
pub(crate) fn steel_diverted(city: &City) -> bool {
    steel_diverted_for(
        city.producing,
        city.buildings.has_building(BuildingKind::HaberBoschPlant),
    )
}

/// Pure Steel-availability check for starting or buying a Haber–Bosch Plant. Shared by
/// [`plant_check`] and client-side forecasts (`crates/client/src/plan.rs`).
pub fn plant_steel_blocked(
    steel_supply: i32,
    machines_used: i32,
    machines_reserved: i32,
    already_diverted: bool,
    replacing_machines: bool,
) -> bool {
    let released = i32::from(replacing_machines);
    let diverted = if already_diverted {
        0
    } else {
        STEEL_PER_FACTORY
    };
    steel_supply - diverted < machines_used + machines_reserved - released
}

/// The proposed conversion replaces the current production order.
pub fn plant_blocker(state: &GameState, city: &City) -> Option<&'static str> {
    plant_check(state, city, true)
}

pub(crate) fn plant_check(state: &GameState, city: &City, replacing: bool) -> Option<&'static str> {
    if !city_has_working_factory(state, city) {
        return Some(NEEDS_WORKING_FACTORY);
    }
    let summary = supply_summary(state, city.owner);
    plant_steel_blocked(
        summary.steel_supply,
        summary.machines_used,
        summary.machines_reserved,
        steel_diverted(city),
        replacing && city.producing.is_some_and(item_machines_need),
    )
    .then_some("This Factory’s Steel is needed for existing or reserved Machines")
}

/// Refusal wording when a city tries to train or buy Armour/Aircraft without a working Factory.
pub const NEEDS_WORKING_FACTORY: &str = "Needs a working Factory";

/// Write the Industry (Beta) rule flag into `rules`.
pub fn rules(rules: &mut RuleExperiments) {
    rules.industry = true;
}

/// `setup` with the Industry (Beta) rules written in when `setup.industry` is set; otherwise
/// `setup` unchanged.
pub fn apply(setup: &GameSetup) -> GameSetup {
    let mut setup = setup.clone();
    if setup.industry {
        rules(&mut setup.rule_experiments);
    }
    setup
}

/// Units that require `1 Machines` supply and a working `Factory` in the building city under
/// `industry` mode: Armour and Aircraft.
pub fn unit_machines_need(unit: UnitKind) -> bool {
    matches!(
        unit,
        UnitKind::EarlyTank
            | UnitKind::Tank
            | UnitKind::MainBattleTank
            | UnitKind::AutonomousArmour
            | UnitKind::Biplane
            | UnitKind::Fighter
            | UnitKind::Bomber
            | UnitKind::JetFighter
            | UnitKind::JetBomber
            | UnitKind::StealthFighter
            | UnitKind::StealthBomber
    )
}

/// Whether `item` trains or buys a `Machines`-using unit.
pub fn item_machines_need(item: ProductionItem) -> bool {
    matches!(item, ProductionItem::Unit { unit } if unit_machines_need(unit))
}

/// Machine Age / World War / Modern foot infantry & artillery that use `Iron` (instead of Oil)
/// in `industry` mode so an empire without Coal/Oil can still defend itself.
pub fn is_foot_infantry_or_artillery(unit: UnitKind) -> bool {
    matches!(
        unit,
        UnitKind::TrenchInfantry
            | UnitKind::Infantry
            | UnitKind::MechanisedInfantry
            | UnitKind::Howitzer
            | UnitKind::Artillery
            | UnitKind::RocketArtillery
    )
}

/// Buildings eligible to receive Factory-to-Factory road corridor Production support.
pub fn is_corridor_building(building: BuildingKind) -> bool {
    matches!(
        building,
        BuildingKind::Workshop | BuildingKind::Forge | BuildingKind::Factory
    )
}

/// Whether `city` currently operates a working `Factory` (owned, non-resisting, has a Factory,
/// and neither its Forge nor its Factory tier is idle for lack of strategic supply).
pub fn city_has_working_factory(state: &GameState, city: &City) -> bool {
    resources::building_is_working(state, city, BuildingKind::Factory)
}

/// Refusal when `city` lacks a working `Factory` for training or buying `unit` in `industry` mode.
pub fn factory_blocker(state: &GameState, city: &City, unit: UnitKind) -> Option<&'static str> {
    if !state.setup.rule_experiments.industry || !unit_machines_need(unit) {
        return None;
    }
    if city_has_working_factory(state, city) {
        None
    } else {
        Some(NEEDS_WORKING_FACTORY)
    }
}

/// Continuous Steel and Machines supply accounting for one empire.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IndustrySupply {
    pub steel_supply: i32,
    pub steel_used: i32,
    pub machines_supply: i32,
    pub machines_used: i32,
    pub machines_reserved: i32,
    pub factory_cities: Vec<CityId>,
}

impl IndustrySupply {
    pub fn machines_spare(&self) -> i32 {
        self.machines_supply - self.machines_used - self.machines_reserved
    }

    pub fn steel_spare(&self) -> i32 {
        (self.steel_supply - self.steel_used).max(0)
    }
}

/// Compute continuous Steel and Machines supply for `player`.
pub fn supply_summary(state: &GameState, player: PlayerId) -> IndustrySupply {
    supply_summary_for(
        state,
        player,
        resources::supplied(state, player, Resource::Oil),
    )
}

pub(crate) fn supply_summary_for(
    state: &GameState,
    player: PlayerId,
    oil_supply: i32,
) -> IndustrySupply {
    supply_except(state, player, None, oil_supply)
}

fn supply_except(
    state: &GameState,
    player: PlayerId,
    except: Option<CityId>,
    oil_supply: i32,
) -> IndustrySupply {
    let mut factory_cities: Vec<CityId> = state
        .cities_of(player)
        .filter(|c| city_has_working_factory(state, c))
        .map(|c| c.id)
        .collect();
    factory_cities.sort();
    let steel_supply = factory_cities
        .iter()
        .filter(|&&id| {
            let city = &state.cities[&id];
            !steel_diverted(city) || (Some(id) == except && city.producing == Some(PLANT))
        })
        .count() as i32
        * STEEL_PER_FACTORY;
    let machines_supply = steel_supply.min(oil_supply);

    let ground_used = state
        .units_of(player)
        .filter(|u| unit_machines_need(u.kind))
        .count() as i32;
    let air_used = state
        .aircraft
        .iter()
        .filter(|a| state.cities.get(&a.city).is_some_and(|c| c.owner == player))
        .filter(|a| unit_machines_need(a.kind))
        .count() as i32;
    let machines_used = ground_used + air_used;

    let machines_reserved = state
        .cities_of(player)
        .filter(|c| Some(c.id) != except && c.producing.is_some_and(item_machines_need))
        .count() as i32;

    IndustrySupply {
        steel_supply,
        steel_used: machines_used,
        machines_supply,
        machines_used,
        machines_reserved,
        factory_cities,
    }
}

/// Spare `Machines` supply for `player`, returning the reservation held by `except` if that city
/// is currently producing a `Machines`-using item.
pub fn machines_spare(state: &GameState, player: PlayerId, except: Option<CityId>) -> i32 {
    machines_spare_with_supply(state, player, except, None)
}

fn oil(state: &GameState, player: PlayerId, supply: Option<&resources::ViewSupply>) -> i32 {
    supply.map_or_else(
        || resources::supplied(state, player, Resource::Oil),
        |s| s.supplied(player, Resource::Oil),
    )
}

pub(crate) fn machines_spare_with_supply(
    state: &GameState,
    player: PlayerId,
    except: Option<CityId>,
    supply: Option<&resources::ViewSupply>,
) -> i32 {
    supply_except(state, player, except, oil(state, player, supply)).machines_spare()
}

/// Whether an existing `Machines`-using unit or aircraft (`unit_id`) currently holds a covered
/// `Machines` allocation so it may upgrade into another `Machines`-using form without requiring
/// a second Machine (false when Oil is unrevealed, `machines_supply < 1`, or the unit is
/// currently idle for Oil or Steel).
pub(crate) fn existing_machines_covered(
    state: &GameState,
    player: PlayerId,
    unit_id: UnitId,
    supply: Option<&resources::ViewSupply>,
) -> bool {
    let p = state.player(player);
    if !resources::known_to(Resource::Oil, &p.techs) {
        return false;
    }
    if supply_summary_for(state, player, oil(state, player, supply)).machines_supply < 1 {
        return false;
    }
    let oil_idle = resources::is_idle_for(
        p,
        resources::SupplyUser::Unit { unit: unit_id },
        Resource::Oil,
    ) || resources::is_idle(p, resources::SupplyUser::Machines { unit: unit_id });
    let steel_idle = p.steel_idle.binary_search(&unit_id).is_ok();
    !oil_idle && !steel_idle
}

/// Refusal when an existing `Machines`-using unit or aircraft (`unit_id`) cannot upgrade into
/// another `Machines`-using form because its current Machine allocation is uncovered.
pub(crate) fn existing_machines_blocker(
    state: &GameState,
    player: PlayerId,
    unit_id: UnitId,
    supply: Option<&resources::ViewSupply>,
) -> Option<String> {
    if existing_machines_covered(state, player, unit_id, supply) {
        return None;
    }
    let p = state.player(player);
    if !resources::known_to(Resource::Oil, &p.techs) {
        return Some("Needs Machines: Combustion reveals Oil on the map".into());
    }
    let summary = supply_summary_for(state, player, oil(state, player, supply));
    let oil_supply = oil(state, player, supply);
    if summary.steel_supply < 1 || p.steel_idle.binary_search(&unit_id).is_ok() {
        Some(if summary.steel_supply == 0 {
            "Needs 1 Machines: build a working Factory for Steel.".into()
        } else {
            "No Machines to spare: build another working Factory.".into()
        })
    } else if oil_supply == 0 {
        if let Some(text) = resources::levy_text_for(state, player, Resource::Oil, supply) {
            Some(format!("Needs 1 Machines: {text}"))
        } else if let Some(text) =
            resources::undelivered_clause(state, player, Resource::Oil, supply)
        {
            Some(format!("Needs 1 Machines: {text}."))
        } else {
            Some(format!(
                "Needs 1 Machines: you have no Oil yet. {}",
                resources::fix_clause(
                    Resource::Oil,
                    resources::supplied_ignoring_levy(state, player, Resource::Oil) > 0,
                    resources::mine_supply_gain(
                        p.faction,
                        state.setup.rule_experiments.faction_rules_off,
                    ),
                )
            ))
        }
    } else {
        Some("Needs 1 Machines: this unit is unsupplied.".into())
    }
}

/// Supply refusal when `player` cannot spare `1 + earlier` `Machines` supply (excluding any
/// reservation held by `except`).
pub(crate) fn machines_shortage<R: Reason>(
    state: &GameState,
    player: PlayerId,
    except: Option<CityId>,
    earlier: i32,
    supply: Option<&resources::ViewSupply>,
) -> Option<R> {
    let p = state.player(player);
    if !resources::known_to(Resource::Oil, &p.techs) {
        return Some(R::word(|| {
            "Needs Machines: Combustion reveals Oil on the map".into()
        }));
    }
    let oil_supply = oil(state, player, supply);
    let summary = supply_except(state, player, except, oil_supply);
    if summary.machines_spare() - earlier >= 1 {
        return None;
    }
    Some(R::word(|| {
        let needed = summary.machines_used + summary.machines_reserved + earlier + 1;
        if summary.steel_supply < needed {
            if summary.steel_supply == 0 {
                "Needs 1 Machines: build a working Factory for Steel.".into()
            } else {
                "No Machines to spare: build another working Factory.".into()
            }
        } else if oil_supply == 0 {
            if let Some(text) = resources::levy_text_for(state, player, Resource::Oil, supply) {
                format!("Needs 1 Machines: {text}")
            } else if let Some(text) =
                resources::undelivered_clause(state, player, Resource::Oil, supply)
            {
                format!("Needs 1 Machines: {text}.")
            } else {
                format!(
                    "Needs 1 Machines: you have no Oil yet. {}",
                    resources::fix_clause(
                        Resource::Oil,
                        resources::supplied_ignoring_levy(state, player, Resource::Oil) > 0,
                        resources::mine_supply_gain(
                            p.faction,
                            state.setup.rule_experiments.faction_rules_off,
                        ),
                    )
                )
            }
        } else if let Some(text) =
            resources::undelivered_clause(state, player, Resource::Oil, supply)
        {
            format!("No Machines to spare: {text}.")
        } else {
            format!(
                "No Machines to spare: all {oil_supply} Oil in use. {}",
                resources::fix_clause(
                    Resource::Oil,
                    true,
                    resources::mine_supply_gain(
                        p.faction,
                        state.setup.rule_experiments.faction_rules_off,
                    ),
                )
            )
        }
    }))
}

fn is_zero_i32(v: &i32) -> bool {
    *v == 0
}

/// One active or interdicted Factory-to-Factory road corridor in `IndustryView`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CorridorView {
    pub from: CityId,
    pub to: CityId,
    pub production: i32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub path: Vec<Hex>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked_at: Option<Hex>,
}

/// Viewer's own Industry (Beta) supply & corridor state (`PlayerView::industry`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndustryView {
    pub steel_supply: i32,
    pub steel_used: i32,
    pub machines_supply: i32,
    pub machines_used: i32,
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub machines_reserved: i32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub factory_cities: Vec<CityId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub active_corridors: Vec<CorridorView>,
}

impl IndustryView {
    pub fn machines_spare(&self) -> i32 {
        self.machines_supply - self.machines_used - self.machines_reserved
    }
}

fn corridor_building_priority(building: BuildingKind) -> u8 {
    match building {
        BuildingKind::Factory => 0,
        BuildingKind::Forge => 1,
        BuildingKind::Workshop => 2,
        _ => 3,
    }
}

/// Compute all active (and interdicted) Factory-to-Factory road corridors for `player` from a
/// single local `yields` snapshot, using true world state (for turn resolution only).
///
/// Determinism invariants:
/// - Single post-combat snapshot (`yields`), never re-exported.
/// - At most 1 donor per recipient and 1 recipient per donor.
/// - Number of active donors capped by unused `Steel` capacity (`steel_supply - machines_used`).
/// - Only accelerates friendly cities building `Workshop`, `Forge`, or `Factory` (never Walls or
///   Wonders).
/// - Unused donor Production stays local (transfer capped by recipient's remaining needed
///   Production beyond its own local output).
pub fn corridors_for_player(
    state: &GameState,
    player: PlayerId,
    yields: &BTreeMap<CityId, Yields>,
) -> Vec<CorridorView> {
    corridors_for_player_with(state, player, yields, |from, to| {
        roads::connected_unblocked(state, player, from, to)
    })
}

/// Fog-of-war-safe variant of [`corridors_for_player`] for `PlayerView` and turn forecasts:
/// uses only explored roads and visible hostile blockers (`roads::connected_unblocked_visible`).
pub fn corridors_for_player_visible(
    state: &GameState,
    player: PlayerId,
    yields: &BTreeMap<CityId, Yields>,
    visible: &crate::bitset::BitSet,
) -> Vec<CorridorView> {
    corridors_for_player_with(state, player, yields, |from, to| {
        roads::connected_unblocked_visible(state, player, from, to, visible)
    })
}

fn corridors_for_player_with(
    state: &GameState,
    player: PlayerId,
    yields: &BTreeMap<CityId, Yields>,
    link_fn: impl Fn(Hex, Hex) -> RoadLinkStatus,
) -> Vec<CorridorView> {
    if !state.setup.rule_experiments.industry
        || !state.map.has_roads()
        || !state.player(player).alive
        || state.player(player).tomb_work
    {
        return Vec::new();
    }
    let summary = supply_summary(state, player);
    let max_donors = summary.steel_spare() as usize;
    if max_donors == 0 {
        return Vec::new();
    }

    // Eligible donors: working Factory cities that are idle or running a project, with positive
    // local Production, not frozen by occupation.
    let donors: Vec<(CityId, Hex, i32)> = summary
        .factory_cities
        .iter()
        .filter_map(|&cid| {
            let c = state.cities.get(&cid)?;
            if steel_diverted(c) || crate::rules::occupation::city_freeze(state, c).is_some() {
                return None;
            }
            let eligible_build = matches!(c.producing, None | Some(ProductionItem::Project { .. }));
            if !eligible_build {
                return None;
            }
            let local_prod = yields.get(&cid).map_or(0, |y| y.production).max(0);
            (local_prod > 0 && state.map.is_road(c.pos)).then_some((cid, c.pos, local_prod))
        })
        .collect();
    if donors.is_empty() {
        return Vec::new();
    }

    // Eligible recipients: own non-resisting, non-frozen cities building Workshop/Forge/Factory
    // that still need additional Production beyond their own local output to complete this turn.
    let recipients: Vec<(CityId, Hex, BuildingKind, i32)> = state
        .cities_of(player)
        .filter_map(|c| {
            if c.resistance > 0
                || !state.map.is_road(c.pos)
                || crate::rules::occupation::city_freeze(state, c).is_some()
            {
                return None;
            }
            let item = c.producing?;
            let ProductionItem::Building { building } = item else {
                return None;
            };
            if !is_corridor_building(building) {
                return None;
            }
            if economy::production_blocker(state, c, item, false).is_some() {
                return None;
            }
            let cost = economy::city_production_cost(state, c, item);
            let local_prod = yields.get(&c.id).map_or(0, |y| y.production).max(0);
            let needed = cost.saturating_sub(c.production_stored.saturating_add(local_prod));
            (needed > 0).then_some((c.id, c.pos, building, needed))
        })
        .collect();
    match_corridors(max_donors, donors, recipients, link_fn)
}

/// Pure Factory-to-Factory road-corridor matcher shared by [`corridors_for_player`],
/// [`corridors_for_player_visible`], and client-side forecasts (`crates/client/src/plan.rs`).
pub fn match_corridors(
    max_donors: usize,
    mut donors: Vec<(CityId, Hex, i32)>,
    mut recipients: Vec<(CityId, Hex, BuildingKind, i32)>,
    link_fn: impl Fn(Hex, Hex) -> RoadLinkStatus,
) -> Vec<CorridorView> {
    if max_donors == 0 || donors.is_empty() || recipients.is_empty() {
        return Vec::new();
    }
    donors.sort_by_key(|&(cid, _, prod)| (Reverse(prod), cid));
    recipients.sort_by_key(|&(cid, _, b, _)| (corridor_building_priority(b), cid));

    let mut matched_recipients: BTreeSet<CityId> = BTreeSet::new();
    let mut active_count = 0usize;
    let mut out = Vec::new();

    for (donor_id, donor_pos, donor_prod) in donors {
        if active_count >= max_donors {
            break;
        }
        let mut best_connected: Option<(usize, u8, CityId, Vec<Hex>, i32)> = None;
        let mut best_blocked: Option<(i32, u8, CityId, Hex)> = None;

        for &(recip_id, recip_pos, building, needed) in &recipients {
            if recip_id == donor_id || matched_recipients.contains(&recip_id) {
                continue;
            }
            let prio = corridor_building_priority(building);
            match link_fn(donor_pos, recip_pos) {
                RoadLinkStatus::Connected { path } => {
                    let key = (path.len(), prio, recip_id);
                    if best_connected
                        .as_ref()
                        .is_none_or(|(blen, bprio, bid, _, _)| key < (*blen, *bprio, *bid))
                    {
                        best_connected = Some((path.len(), prio, recip_id, path, needed));
                    }
                }
                RoadLinkStatus::Blocked { blockers } => {
                    if let Some(&first_blocker) = blockers.first() {
                        let dist = donor_pos.distance(recip_pos);
                        let key = (dist, prio, recip_id);
                        if best_blocked
                            .as_ref()
                            .is_none_or(|(bdist, bprio, bid, _)| key < (*bdist, *bprio, *bid))
                        {
                            best_blocked = Some((dist, prio, recip_id, first_blocker));
                        }
                    }
                }
                RoadLinkStatus::Disconnected => {}
            }
        }

        if let Some((_, _, recip_id, path, needed)) = best_connected {
            let transfer = donor_prod.min(needed);
            matched_recipients.insert(recip_id);
            active_count += 1;
            out.push(CorridorView {
                from: donor_id,
                to: recip_id,
                production: transfer,
                path,
                blocked_at: None,
            });
        } else if let Some((_, _, recip_id, blocker)) = best_blocked {
            out.push(CorridorView {
                from: donor_id,
                to: recip_id,
                production: 0,
                path: Vec::new(),
                blocked_at: Some(blocker),
            });
        }
    }

    out
}

/// Net per-city Production adjustments from a slice of corridors: `(recipient_bonus, donor_exported)`.
pub fn transfers_from_corridors(
    corridors: &[CorridorView],
) -> (BTreeMap<CityId, i32>, BTreeMap<CityId, i32>) {
    let mut incoming: BTreeMap<CityId, i32> = BTreeMap::new();
    let mut outgoing: BTreeMap<CityId, i32> = BTreeMap::new();
    for c in corridors {
        if c.blocked_at.is_none() && c.production > 0 {
            *incoming.entry(c.to).or_default() += c.production;
            *outgoing.entry(c.from).or_default() += c.production;
        }
    }
    (incoming, outgoing)
}

/// Net per-city Production adjustments from all active unblocked road corridors this turn
/// (true world state, for turn resolution only): `(recipient_bonus, donor_exported)` maps.
pub(crate) fn corridor_transfers(
    state: &GameState,
    yields: &BTreeMap<CityId, Yields>,
) -> (BTreeMap<CityId, i32>, BTreeMap<CityId, i32>) {
    let mut incoming: BTreeMap<CityId, i32> = BTreeMap::new();
    let mut outgoing: BTreeMap<CityId, i32> = BTreeMap::new();
    if !state.setup.rule_experiments.industry || !state.map.has_roads() {
        return (incoming, outgoing);
    }
    for p in &state.players {
        if !p.alive {
            continue;
        }
        let (inc, out) = transfers_from_corridors(&corridors_for_player(state, p.id, yields));
        for (cid, amt) in inc {
            *incoming.entry(cid).or_default() += amt;
        }
        for (cid, amt) in out {
            *outgoing.entry(cid).or_default() += amt;
        }
    }
    (incoming, outgoing)
}

/// Build the viewer's fog-of-war-safe `IndustryView` for `PlayerView::industry`.
pub fn view(state: &GameState, player: PlayerId) -> IndustryView {
    let visible = crate::visibility::visible_tiles(state, state.team_of(player));
    view_with_vision(state, player, &visible, None)
}

/// Fog-of-war-safe `IndustryView` reusing precomputed team visibility and map wonders.
pub(crate) fn view_with_vision(
    state: &GameState,
    player: PlayerId,
    visible: &crate::bitset::BitSet,
    wonders: Option<&[(usize, crate::wonders::Wonder)]>,
) -> IndustryView {
    let summary = supply_summary_for(
        state,
        player,
        resources::supply_for(state, player, Resource::Oil, Some(player)),
    );
    let active_corridors = if state.map.has_roads() && summary.steel_spare() > 0 {
        let owned_wonders;
        let wonders = match wonders {
            Some(w) => w,
            None => {
                owned_wonders = economy::map_wonders(state);
                &owned_wonders
            }
        };
        let denials = economy::denial_sources(state, player);
        let yields: BTreeMap<CityId, Yields> = state
            .cities_of(player)
            .map(|c| {
                (
                    c.id,
                    economy::city_totals_with_wonders_and_denials(state, c, wonders, &denials),
                )
            })
            .collect();
        corridors_for_player_visible(state, player, &yields, visible)
    } else {
        Vec::new()
    };
    IndustryView {
        steel_supply: summary.steel_supply,
        steel_used: summary.steel_used,
        machines_supply: summary.machines_supply,
        machines_used: summary.machines_used,
        machines_reserved: summary.machines_reserved,
        factory_cities: summary.factory_cities,
        active_corridors,
    }
}
