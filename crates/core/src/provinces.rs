//! Industry (Beta) Slice 2 (#3333): Provinces, standing programmes, paid Pattern blueprint,
//! opt-in city manual override, and Annex/Occupy/Raze conquest disposition.
//!
//! The Colonies beta also uses the paid build scheduler, without enabling Seats. Standard
//! games (`provinces == false`) never form Seats, never set `Pending`/`Occupied` dispositions,
//! never auto-schedule builds, and emit identical serialized states and views.

use crate::data;
use crate::economy;
use crate::events::Event;
use crate::hex::Hex;
use crate::improvements;
use crate::orders::Order;
use crate::resources;
use crate::rules::{cities, occupation};
use crate::state::{City, GameState};
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Provincial Seat coordination radius in hexes (before Railways).
pub const PROVINCE_RADIUS: i32 = 6;
/// Provincial Seat coordination radius in hexes once the owner knows `TechId::Railways`.
pub const PROVINCE_RADIUS_RAILWAYS: i32 = 10;

/// Standing provincial programme set on a Seat (`Order::SetProvinceProgramme`).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum ProvinceProgramme {
    #[default]
    Develop,
    Industrialize,
    Fortify,
}

/// Conquest disposition of a city (`City::disposition`).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum CityDisposition {
    /// Normal integrated city (default).
    #[default]
    Annexed,
    /// Freshly captured non-capital awaiting player's Annex / Occupy / Raze choice.
    Pending,
    /// Resource & road outpost only: zero yields, zero growth, zero city upkeep, dormant
    /// buildings consume 0 strategic supply, supplies deposits & roads only while garrisoned.
    Occupied,
}

impl CityDisposition {
    pub fn is_annexed(&self) -> bool {
        *self == Self::Annexed
    }
}

/// Player choice for `Order::SetCityDisposition`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CityDispositionChoice {
    Annex,
    Occupy,
    Raze,
}

/// Fog-safe summary of one of the viewer's provincial Seats (`PlayerView::provinces`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProvinceView {
    pub seat: CityId,
    pub name: String,
    pub programme: ProvinceProgramme,
    pub members: Vec<CityId>,
    pub pattern: Vec<BuildingKind>,
    pub remaining_pattern_production: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub estimated_turns: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub manual_overrides: Vec<CityId>,
}

/// Whether the Provinces rule experiment is enabled for `state`.
#[inline]
pub fn enabled(state: &GameState) -> bool {
    state.setup.rule_experiments.provinces
}

/// Coordination radius of a provincial Seat given whether `TechId::Railways` is known.
/// Shared by [`province_radius`] and client-side forecasts (`crates/client/src/plan.rs`).
#[inline]
pub fn province_radius_for(has_railways: bool) -> i32 {
    if has_railways {
        PROVINCE_RADIUS_RAILWAYS
    } else {
        PROVINCE_RADIUS
    }
}

/// Coordination radius of a provincial Seat owned by `owner`.
pub fn province_radius(state: &GameState, owner: PlayerId) -> i32 {
    province_radius_for(state.player(owner).techs.contains(&TechId::Railways))
}

/// Whether `city` is an active `Occupied` outpost (provinces enabled + `CityDisposition::Occupied`).
#[inline]
pub fn is_occupied_outpost(state: &GameState, city: &City) -> bool {
    enabled(state) && city.disposition == CityDisposition::Occupied
}

/// Whether `city` is awaiting a conquest disposition choice (`Pending`).
#[inline]
pub fn is_pending_disposition(state: &GameState, city: &City) -> bool {
    enabled(state) && city.disposition == CityDisposition::Pending
}

/// Whether `city` is currently suspended as an unannexed outpost (`Pending` or `Occupied` when
/// `provinces` is enabled): zero yields, zero growth, zero city upkeep, dormant buildings,
/// owner-garrison-only deposits & roads, and no military basing/upgrade services.
#[inline]
pub fn is_unannexed_outpost(state: &GameState, city: &City) -> bool {
    (enabled(state) && city.disposition != CityDisposition::Annexed)
        || crate::limited_wars::is_occupied(state, city)
}

/// Whether `pos` lies inside an own unannexed (`Pending` or `Occupied`) outpost or its territory.
pub fn in_unannexed_outpost_territory(state: &GameState, player: PlayerId, pos: Hex) -> bool {
    if !enabled(state) && !crate::limited_wars::enabled(state) {
        return false;
    }
    if state
        .city_at(pos)
        .is_some_and(|c| c.owner == player && is_unannexed_outpost(state, c))
    {
        return true;
    }
    state
        .map
        .get(pos)
        .and_then(|t| t.city)
        .and_then(|cid| state.cities.get(&cid))
        .is_some_and(|c| c.owner == player && is_unannexed_outpost(state, c))
}

/// Whether buildings in `city` are dormant and consume 0 strategic supply.
#[inline]
pub fn buildings_dormant(state: &GameState, city: &City) -> bool {
    is_unannexed_outpost(state, city)
}

/// Whether the city owner's own military unit garrisons `city` (matching `rules/battle.rs` and
/// occupation lock; a teammate's unit does not activate an outpost).
pub fn city_garrisoned(state: &GameState, city: &City) -> bool {
    state
        .units_at(city.pos)
        .any(|u| crate::rules::is_military(u.kind) && u.owner == city.owner)
}

/// Pure outpost deposit-suppression predicate shared by [`deposit_suppressed_by_occupation`]
/// and client-side forecasts (`crates/client/src/plan.rs`).
#[inline]
pub fn outpost_deposits_suppressed(
    provinces_enabled: bool,
    disposition: CityDisposition,
    garrisoned: bool,
) -> bool {
    provinces_enabled && disposition != CityDisposition::Annexed && !garrisoned
}

/// Whether a tile belonging to `tile_city` has its strategic deposit supply suppressed because
/// its owning city is an ungarrisoned `Occupied` or `Pending` outpost.
pub fn deposit_suppressed_by_occupation(state: &GameState, tile_city: Option<CityId>) -> bool {
    if !enabled(state) && !crate::limited_wars::enabled(state) {
        return false;
    }
    let Some(city) = tile_city.and_then(|cid| state.cities.get(&cid)) else {
        return false;
    };
    // An occupied city's deposits supply nobody, garrison or not.
    if crate::limited_wars::is_occupied(state, city) {
        return true;
    }
    if city.disposition == CityDisposition::Annexed {
        return false;
    }
    outpost_deposits_suppressed(true, city.disposition, city_garrisoned(state, city))
}

/// Whether `city`'s Roadworks / Tambos actively project road links. An `Occupied` or `Pending`
/// outpost projects roads only while its owner's military unit garrisons it.
pub fn road_hub_active(state: &GameState, city: &City) -> bool {
    !is_unannexed_outpost(state, city)
        || (!crate::limited_wars::is_occupied(state, city) && city_garrisoned(state, city))
}

/// Ordinary buildings eligible for a provincial Seat's paid Pattern blueprint.
/// Excludes World Wonders, faction unique victory landmarks (`YamRelayStation`, `ImperialDiwan`,
/// `WallsOfConstantinople`), repeatable `UpgradeWalls`, retired tiers (`RiceStorehouse`, `Castle`,
/// `StarFort`), and `Roadworks` (the Seat's own hub building; `Industrialize` builds it directly).
pub fn is_pattern_building(building: BuildingKind) -> bool {
    matches!(
        building,
        BuildingKind::Granary
            | BuildingKind::Mill
            | BuildingKind::Supermarket
            | BuildingKind::Workshop
            | BuildingKind::Forge
            | BuildingKind::Factory
            | BuildingKind::Market
            | BuildingKind::Bank
            | BuildingKind::StockExchange
            | BuildingKind::Library
            | BuildingKind::University
            | BuildingKind::ResearchLab
            | BuildingKind::Walls
            | BuildingKind::Agoge
            | BuildingKind::AirDefence
    )
}

/// Full upgrade chain from base tier up to `target` (e.g. `Factory -> [Workshop, Forge, Factory]`).
pub fn building_chain(target: BuildingKind) -> Vec<BuildingKind> {
    let mut chain = Vec::new();
    let mut cur = Some(target);
    while let Some(b) = cur {
        chain.push(b);
        cur = data::building_predecessor(b);
    }
    chain.reverse();
    chain
}

/// Seed a Seat's Pattern from an existing building collection in deterministic order.
/// Shared by [`seed_pattern`] and client-side forecasts (`crates/client/src/plan.rs`).
pub fn seed_pattern_from(buildings: impl IntoIterator<Item = BuildingKind>) -> Vec<BuildingKind> {
    let mut pattern = Vec::new();
    for b in buildings {
        if is_pattern_building(b) {
            insert_pattern_building(&mut pattern, b);
        }
    }
    pattern
}

/// Seed a Seat's Pattern from its existing ordinary buildings in deterministic order.
pub fn seed_pattern(city: &City) -> Vec<BuildingKind> {
    seed_pattern_from(city.buildings.iter().copied())
}

/// Add `building` to `pattern`, replacing any lower tier of the same family and never downgrading
/// an already-present higher tier.
pub fn insert_pattern_building(pattern: &mut Vec<BuildingKind>, building: BuildingKind) {
    if !is_pattern_building(building) {
        return;
    }
    let family = data::building_family(building);
    let new_depth = building_chain(building).len();
    for existing in pattern.iter_mut() {
        if data::building_family(*existing) == family {
            let existing_depth = building_chain(*existing).len();
            if new_depth > existing_depth {
                *existing = building;
            }
            return;
        }
    }
    pattern.push(building);
}

/// Pure nearest-Seat lookup within `radius` of `pos` (ties broken by lowest `CityId`).
/// Shared by [`seat_within_range`] and client-side forecasts (`crates/client/src/plan.rs`).
pub fn nearest_seat_from(
    pos: Hex,
    exclude: Option<CityId>,
    radius: i32,
    seats: impl IntoIterator<Item = (CityId, Hex)>,
) -> Option<CityId> {
    seats
        .into_iter()
        .filter(|&(id, seat_pos)| Some(id) != exclude && seat_pos.distance(pos) <= radius)
        .min_by_key(|&(id, seat_pos)| (seat_pos.distance(pos), id))
        .map(|(id, _)| id)
}

/// Nearest active own provincial Seat within `province_radius(state, owner)` of `pos`
/// (excluding `exclude`, ties broken by lowest `CityId`).
pub fn seat_within_range(
    state: &GameState,
    owner: PlayerId,
    pos: Hex,
    exclude: Option<CityId>,
) -> Option<CityId> {
    if !enabled(state) {
        return None;
    }
    let radius = province_radius(state, owner);
    nearest_seat_from(
        pos,
        exclude,
        radius,
        state
            .cities_of(owner)
            .filter(|c| c.province_seat && c.disposition == CityDisposition::Annexed)
            .map(|c| (c.id, c.pos)),
    )
}

/// The provincial Seat governing `city`, if `city` is an `Annexed`, non-razing non-seat member
/// within range.
pub fn governing_seat(state: &GameState, city: &City) -> Option<CityId> {
    if !enabled(state)
        || state.overseas(city.pos)
        || city.province_seat
        || city.disposition != CityDisposition::Annexed
        || city.razing
        || crate::limited_wars::is_occupied(state, city)
    {
        return None;
    }
    seat_within_range(state, city.owner, city.pos, Some(city.id))
}

/// Nearest own Seat covering `city` for Pattern catch-up forecasts (works for non-razing `Pending`,
/// `Occupied`, and `Annexed` non-seat cities).
pub fn nearest_seat_for_forecast(state: &GameState, city: &City) -> Option<CityId> {
    if !enabled(state) || city.province_seat || city.razing {
        return None;
    }
    seat_within_range(state, city.owner, city.pos, Some(city.id))
}

/// All `Annexed` non-seat member cities currently governed by `seat_id`, sorted by `CityId`.
pub fn province_members(state: &GameState, seat_id: CityId) -> Vec<CityId> {
    let Some(seat) = state.cities.get(&seat_id) else {
        return Vec::new();
    };
    if !enabled(state) || !seat.province_seat || seat.disposition != CityDisposition::Annexed {
        return Vec::new();
    }
    let mut members: Vec<CityId> = state
        .cities_of(seat.owner)
        .filter(|c| c.id != seat_id && governing_seat(state, c) == Some(seat_id))
        .map(|c| c.id)
        .collect();
    members.sort();
    members
}

/// Promote `city_id` to a provincial Seat, seeding its Pattern and emitting `Event::ProvinceFormed`.
fn promote_to_seat(state: &mut GameState, city_id: CityId, events: &mut Vec<Event>) {
    let (owner, name, at) = {
        let c = state.cities.get_mut(&city_id).expect("city exists");
        c.province_seat = true;
        if c.province_programme.is_none() {
            c.province_programme = Some(ProvinceProgramme::Develop);
        }
        let seeded = seed_pattern(c);
        for b in seeded {
            insert_pattern_building(&mut c.province_pattern, b);
        }
        (c.owner, c.name.clone(), c.pos)
    };
    events.push(Event::ProvinceFormed {
        owner,
        seat: city_id,
        name,
        at,
    });
}

/// Called from `rules::cities::complete_item` whenever a city finishes a building.
/// - Auto-seats the city if it completed `Roadworks` while its owner knows `Feudalism` and no
///   existing own Seat is within range.
/// - Updates a Seat's Pattern blueprint whenever it completes a new ordinary building.
pub fn on_building_completed(
    state: &mut GameState,
    city_id: CityId,
    building: BuildingKind,
    events: &mut Vec<Event>,
) {
    if !enabled(state) {
        return;
    }
    let Some(c) = state.cities.get(&city_id) else {
        return;
    };
    let owner = c.owner;
    let pos = c.pos;
    if building == BuildingKind::Roadworks
        && !state.overseas(pos)
        && !c.province_seat
        && !c.razing
        && c.resistance == 0
        && c.disposition == CityDisposition::Annexed
        && state.player(owner).techs.contains(&TechId::Feudalism)
        && seat_within_range(state, owner, pos, Some(city_id)).is_none()
    {
        promote_to_seat(state, city_id, events);
        return;
    }
    if c.province_seat && is_pattern_building(building) {
        let seat = state.cities.get_mut(&city_id).expect("city exists");
        insert_pattern_building(&mut seat.province_pattern, building);
    }
}

/// Called from `eras::learn` when an empire first learns `TechId::Feudalism`: auto-seats any
/// qualifying `Annexed` city that already has `Roadworks` and has no existing own Seat in range
/// (in deterministic `CityId` order).
pub fn on_feudalism_learned(state: &mut GameState, player: PlayerId, events: &mut Vec<Event>) {
    if !enabled(state) {
        return;
    }
    let candidates: Vec<CityId> = state
        .cities_of(player)
        .filter(|c| {
            !c.province_seat
                && !state.overseas(c.pos)
                && !c.razing
                && !crate::limited_wars::is_occupied(state, c)
                && c.resistance == 0
                && c.disposition == CityDisposition::Annexed
                && data::has_building(&c.buildings, BuildingKind::Roadworks)
        })
        .map(|c| c.id)
        .collect();
    for cid in candidates {
        let pos = state.cities[&cid].pos;
        if seat_within_range(state, player, pos, Some(cid)).is_none() {
            promote_to_seat(state, cid, events);
        }
    }
}

/// Whether `order` is one of the Province / Conquest Disposition orders.
pub fn is_province_order(order: &Order) -> bool {
    matches!(
        order,
        Order::SetProvinceSeat { .. }
            | Order::SetProvinceProgramme { .. }
            | Order::SetCityProvinceOverride { .. }
            | Order::SetCityDisposition { .. }
    )
}

/// Validate a Province or Conquest Disposition order against `state`.
pub fn check_order(state: &GameState, player: PlayerId, order: &Order) -> Result<(), String> {
    if !is_province_order(order) {
        return Ok(());
    }
    if !enabled(state) {
        return Err("Provinces are not enabled in this game".into());
    }
    let owned = |city: CityId| -> Result<&City, String> {
        state
            .cities
            .get(&city)
            .filter(|c| c.owner == player && !state.overseas(c.pos))
            .ok_or_else(|| "Expected a home city of yours".into())
    };
    match *order {
        Order::SetProvinceSeat { city, active } => {
            let c = owned(city)?;
            if active {
                if !state.player(player).techs.contains(&TechId::Feudalism) {
                    return Err("Requires Feudalism to establish a provincial Seat".into());
                }
                if !data::has_building(&c.buildings, BuildingKind::Roadworks) {
                    let rw_name = data::building_name_for(
                        state.player(player).faction,
                        BuildingKind::Roadworks,
                    );
                    return Err(format!(
                        "{} needs {rw_name} to become a provincial Seat",
                        c.name
                    ));
                }
                if crate::limited_wars::is_occupied(state, c) {
                    return Err(crate::limited_wars::occupied_refusal(&c.name));
                }
                if c.disposition != CityDisposition::Annexed {
                    return Err(format!(
                        "{} must be Annexed before becoming a provincial Seat",
                        c.name
                    ));
                }
                if c.resistance > 0 {
                    return Err(format!(
                        "{} cannot become a provincial Seat while resisting occupation",
                        c.name
                    ));
                }
                if c.razing {
                    return Err(format!(
                        "{} cannot become a provincial Seat while being razed",
                        c.name
                    ));
                }
            }
            Ok(())
        }
        Order::SetProvinceProgramme { seat, .. } => {
            let c = owned(seat)?;
            if !c.province_seat {
                return Err(format!("{} is not a provincial Seat", c.name));
            }
            Ok(())
        }
        Order::SetCityProvinceOverride { city, .. } => {
            owned(city)?;
            Ok(())
        }
        Order::SetCityDisposition { city, disposition } => {
            let c = owned(city)?;
            match disposition {
                CityDispositionChoice::Annex => {
                    if c.disposition == CityDisposition::Annexed {
                        return Err(format!("{} is already Annexed", c.name));
                    }
                    Ok(())
                }
                CityDispositionChoice::Occupy => {
                    if c.founder == player {
                        return Err(format!("{} was founded by you", c.name));
                    }
                    if c.original_capital || c.is_capital {
                        return Err(format!(
                            "{} is a capital and cannot be set to Occupied",
                            c.name
                        ));
                    }
                    if c.disposition == CityDisposition::Occupied {
                        return Err(format!("{} is already Occupied", c.name));
                    }
                    if c.disposition == CityDisposition::Annexed {
                        return Err(format!(
                            "{} is already Annexed; only a Pending captured city can be Occupied",
                            c.name
                        ));
                    }
                    Ok(())
                }
                CityDispositionChoice::Raze => {
                    if c.razing {
                        return Err(format!("{} is already being razed", c.name));
                    }
                    cities::validate_city_order(state, player, &Order::Raze { city, razing: true })
                }
            }
        }
        _ => Ok(()),
    }
}

/// Apply an already-validated Province or Conquest Disposition order.
pub fn apply_order(
    state: &mut GameState,
    player: PlayerId,
    order: &Order,
    events: &mut Vec<Event>,
) {
    match *order {
        Order::SetProvinceSeat { city, active } => {
            let was_seat = state.cities[&city].province_seat;
            if active {
                if !was_seat {
                    promote_to_seat(state, city, events);
                }
            } else {
                let c = state.cities.get_mut(&city).expect("checked");
                c.province_seat = false;
                c.province_programme = None;
                c.province_pattern.clear();
            }
        }
        Order::SetProvinceProgramme { seat, programme } => {
            let c = state.cities.get_mut(&seat).expect("checked");
            c.province_programme = Some(programme);
        }
        Order::SetCityProvinceOverride { city, manual } => {
            let c = state.cities.get_mut(&city).expect("checked");
            c.province_manual_override = manual;
        }
        Order::SetCityDisposition { city, disposition } => {
            let c = state.cities.get_mut(&city).expect("checked");
            match disposition {
                CityDispositionChoice::Annex => {
                    c.disposition = CityDisposition::Annexed;
                    c.razing = false;
                }
                CityDispositionChoice::Occupy => {
                    c.disposition = CityDisposition::Occupied;
                    c.razing = false;
                    c.province_seat = false;
                    c.province_programme = None;
                    c.province_pattern.clear();
                    c.switch_production(None);
                    c.production_queue.clear();
                    c.production_queue_notified.clear();
                }
                CityDispositionChoice::Raze => {
                    c.disposition = CityDisposition::Annexed;
                    c.razing = true;
                    c.province_seat = false;
                    c.province_programme = None;
                    c.province_pattern.clear();
                }
            }
            events.push(Event::CityDispositionSet {
                owner: player,
                city,
                disposition,
            });
        }
        _ => {}
    }
}

/// Whether `city` can legally start `item` via provincial coordination (using paid local
/// Production, respecting supply, Walls-under-attack, enemy-occupied tiles, and faction yields).
fn can_schedule(
    state: &GameState,
    city: &City,
    item: ProductionItem,
    supply: Option<&resources::ViewSupply>,
) -> bool {
    if economy::production_blocker(state, city, item, true).is_some() {
        return false;
    }
    if resources::start_check_with_supply::<economy::Blocked>(state, city, item, supply).is_some() {
        return false;
    }
    match item {
        ProductionItem::Improvement { tile, .. } => {
            !improvements::gives_nothing(state, city.owner, item)
                && !resources::tile_occupied_by_enemy(state, city.owner, tile)
        }
        ProductionItem::Building {
            building: BuildingKind::Walls | BuildingKind::UpgradeWalls,
        } => !cities::walls_work_blocked(state, city),
        _ => true,
    }
}

/// Improvement-selection filter used by [`choose_programme_build`] and [`score_improvement_candidate`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImprovementMode {
    /// Any pillaged improvement (strategic deposits first, then bonus, then terrain).
    PillagedOnly,
    /// Pillaged strategic deposits and bonus resources (for Fortify).
    RepairDepositsOnly,
    /// Strategic deposits (pillaged or unimproved) for Industrialize.
    StrategicDepositsOnly,
    /// Productive resource or terrain improvements (for Industrialize).
    ProductiveOnly,
    /// High-value improvements across all worked tiles (for Develop).
    HighValue,
}

/// Deterministic priority key for provincial improvement selection (higher wins).
pub type ImprovementScoreKey = (
    i32,
    i32,
    i32,
    std::cmp::Reverse<i32>,
    std::cmp::Reverse<Hex>,
);

/// Pure deterministic improvement score key for provincial scheduling (higher key wins).
/// Shared by `best_improvement` and client-side forecasts (`crates/client/src/plan.rs`).
#[allow(clippy::too_many_arguments)]
pub fn score_improvement_candidate(
    rules: crate::experiments::RuleExperiments,
    faction: Faction,
    knows: impl Fn(TechId) -> bool,
    city_pos: Hex,
    tile: Hex,
    known_res: Option<crate::resources::Resource>,
    improvement: ImprovementKind,
    is_repair: bool,
    mode: ImprovementMode,
) -> Option<ImprovementScoreKey> {
    let no_production = faction == Faction::Egypt && rules.egypt_nile();
    let no_gold = data::no_gold_rules(rules.faction_rules_off, faction);
    let is_strategic = known_res.is_some_and(resources::is_strategic);
    let is_bonus = known_res.is_some_and(|r| !resources::is_strategic(r));
    let mut gain = match known_res.filter(|r| improvements::kind_for(*r) == improvement) {
        Some(r) => improvements::resource_yields(rules, r, knows),
        None => improvements::terrain_yields(improvement, knows),
    };
    if no_production {
        gain.production = 0;
    }
    if no_gold {
        gain.gold = 0;
    }

    let keep = match mode {
        ImprovementMode::PillagedOnly => is_repair,
        ImprovementMode::RepairDepositsOnly => is_repair && (is_strategic || is_bonus),
        ImprovementMode::StrategicDepositsOnly => is_strategic,
        ImprovementMode::ProductiveOnly => gain.production > 0 || is_strategic,
        ImprovementMode::HighValue => true,
    };
    if !keep {
        return None;
    }

    let tier = if is_strategic {
        3
    } else if is_bonus {
        2
    } else {
        1
    };
    let yield_score = match mode {
        ImprovementMode::ProductiveOnly => {
            gain.production * 6 + gain.food * 2 + gain.gold + gain.science
        }
        _ => gain.food * 3 + gain.production * 3 + gain.gold * 2 + gain.science * 2,
    };
    let dist = tile.distance(city_pos);
    Some((
        i32::from(is_repair),
        tier,
        yield_score,
        std::cmp::Reverse(dist),
        std::cmp::Reverse(tile),
    ))
}

fn best_improvement(
    state: &GameState,
    city: &City,
    mode: ImprovementMode,
    supply: Option<&resources::ViewSupply>,
) -> Option<ProductionItem> {
    let player = state.player(city.owner);
    let faction = player.faction;
    let rules = state.setup.rule_experiments;
    let knows = |t: TechId| player.techs.contains(&t);

    improvements::candidates(state, city)
        .into_iter()
        .filter_map(|item| {
            if !can_schedule(state, city, item, supply) {
                return None;
            }
            let ProductionItem::Improvement { improvement, tile } = item else {
                return None;
            };
            let t = state.map.get(tile)?;
            let is_repair = improvements::is_repair_kind(state, tile, improvement);
            let known_res = t
                .resource
                .filter(|r| resources::known(state.setup.rule_experiments, *r, knows));
            let key = score_improvement_candidate(
                rules,
                faction,
                knows,
                city.pos,
                tile,
                known_res,
                improvement,
                is_repair,
                mode,
            )?;
            Some((key, item))
        })
        .max_by_key(|&(key, _)| key)
        .map(|(_, item)| item)
}

/// Pure provincial programme build selector shared by [`choose_city_build_for_programme`] and
/// client-side forecasts (`crates/client/src/plan.rs`).
#[allow(clippy::too_many_arguments)]
pub fn choose_programme_build(
    programme: ProvinceProgramme,
    seat_pattern: &[BuildingKind],
    has_building: impl Fn(BuildingKind) -> bool,
    wall_tier: u8,
    walls_damage: i32,
    walls_upgrades: u8,
    never_walls: bool,
    can_schedule: impl Fn(ProductionItem) -> bool,
    cost_of: impl Fn(ProductionItem) -> i32,
    best_improvement: impl Fn(ImprovementMode) -> Option<ProductionItem>,
) -> Option<ProductionItem> {
    let next_step = |target: BuildingKind| -> Option<BuildingKind> {
        if has_building(target) {
            return None;
        }
        let step = building_chain(target)
            .into_iter()
            .find(|&b| !has_building(b))?;
        let item = ProductionItem::Building { building: step };
        can_schedule(item).then_some(step)
    };
    let next_pattern = || -> Option<ProductionItem> {
        seat_pattern
            .iter()
            .enumerate()
            .filter_map(|(idx, &target)| {
                let step = next_step(target)?;
                let item = ProductionItem::Building { building: step };
                let cost = cost_of(item);
                Some((cost, idx, step, item))
            })
            .min_by_key(|&(cost, idx, step, _)| (cost, idx, step))
            .map(|(_, _, _, item)| item)
    };
    match programme {
        ProvinceProgramme::Develop => best_improvement(ImprovementMode::PillagedOnly)
            .or_else(next_pattern)
            .or_else(|| best_improvement(ImprovementMode::HighValue)),
        ProvinceProgramme::Industrialize => {
            best_improvement(ImprovementMode::StrategicDepositsOnly)
                .or_else(|| {
                    next_step(BuildingKind::Factory)
                        .map(|building| ProductionItem::Building { building })
                })
                .or_else(|| {
                    let rw = ProductionItem::Building {
                        building: BuildingKind::Roadworks,
                    };
                    (!has_building(BuildingKind::Roadworks) && can_schedule(rw)).then_some(rw)
                })
                .or_else(|| best_improvement(ImprovementMode::ProductiveOnly))
                .or_else(next_pattern)
                .or_else(|| best_improvement(ImprovementMode::HighValue))
        }
        ProvinceProgramme::Fortify => {
            let walls_pick = if never_walls {
                None
            } else {
                let walls = ProductionItem::Building {
                    building: BuildingKind::Walls,
                };
                let repair = ProductionItem::Building {
                    building: BuildingKind::UpgradeWalls,
                };
                if wall_tier == 0 && can_schedule(walls) {
                    Some(walls)
                } else if wall_tier > 0 && walls_damage > 0 && can_schedule(repair) {
                    Some(repair)
                } else {
                    None
                }
            };
            walls_pick
                .or_else(|| best_improvement(ImprovementMode::RepairDepositsOnly))
                .or_else(|| {
                    let ad = ProductionItem::Building {
                        building: BuildingKind::AirDefence,
                    };
                    (!has_building(BuildingKind::AirDefence) && can_schedule(ad)).then_some(ad)
                })
                .or_else(|| {
                    let up = ProductionItem::Building {
                        building: BuildingKind::UpgradeWalls,
                    };
                    (!never_walls
                        && wall_tier > 0
                        && walls_upgrades < data::MAX_WALL_UPGRADES
                        && can_schedule(up))
                    .then_some(up)
                })
                .or_else(next_pattern)
                .or_else(|| best_improvement(ImprovementMode::HighValue))
        }
    }
}

/// Option B2 build chooser for an `Annexed` non-seat member city governed by a provincial Seat.
/// Always picks a legal, **paid** local Production item (never spends Gold, never free!).
pub fn choose_city_build(state: &GameState, city: &City) -> Option<ProductionItem> {
    let seat_id = governing_seat(state, city)?;
    let seat = state.cities.get(&seat_id)?;
    let programme = seat
        .province_programme
        .unwrap_or(ProvinceProgramme::Develop);
    choose_city_build_for_programme(state, city, programme)
}

/// Like [`choose_city_build`], evaluating a specific standing `programme` for `city`.
/// Shared with `view.rs` (`scheduled_programmes_for_city`) so AI callers read the exact same
/// core eligibility checks (including enemy-occupied tiles and faction rules) with zero duplication.
pub fn choose_city_build_for_programme(
    state: &GameState,
    city: &City,
    programme: ProvinceProgramme,
) -> Option<ProductionItem> {
    choose_city_build_for_programme_inner(state, city, programme, true, None)
}

fn choose_city_build_for_programme_inner(
    state: &GameState,
    city: &City,
    programme: ProvinceProgramme,
    check_override: bool,
    supply: Option<&resources::ViewSupply>,
) -> Option<ProductionItem> {
    if !enabled(state)
        || city.disposition != CityDisposition::Annexed
        || (check_override && city.province_manual_override)
        || city.resistance > 0
        || city.razing
        || occupation::city_freeze(state, city).is_some()
        || state.player(city.owner).tomb_work
    {
        return None;
    }
    let seat_id = governing_seat(state, city)?;
    let seat = state.cities.get(&seat_id)?;
    let owner = state.player(city.owner);
    // Egypt (The Nile): surplus Food drives construction. Avoid locking a city with <= 0 surplus
    // into a building that would make 0 progress.
    if owner.faction == Faction::Egypt && state.setup.rule_experiments.egypt_nile() {
        let idle = economy::city_yield_totals(state, city, None, None);
        if idle.food <= data::FOOD_PER_POP * city.population {
            return None;
        }
    }
    let never_walls = data::never_walls(
        state.setup.rule_experiments.faction_rules_off,
        owner.faction,
    );
    choose_programme_build(
        programme,
        &seat.province_pattern,
        |b| data::has_building(&city.buildings, b),
        city.wall_tier(),
        city.walls_damage,
        city.walls_upgrades,
        never_walls,
        |item| can_schedule(state, city, item, supply),
        |item| economy::city_production_cost(state, city, item),
        |mode| best_improvement(state, city, mode, supply),
    )
}

/// Auto-resolve any city still in `CityDisposition::Pending` after phase-1 city orders.
///
/// A freshly captured non-capital enters `Pending` during movement (phase 3) and is shown to its
/// captor on the next planning turn. If no `SetCityDisposition` (or `Raze`) order answers it
/// during that turn's city orders — including on a skipped/disconnected turn or under wartime
/// `occupation::city_freeze` — it defaults to `Occupied` (zero upkeep, dormant buildings,
/// owner-garrison-only deposits/roads) so `Pending` never persists as an indefinite fourth
/// economic mode. The owner may later `Annex` or `Raze` it at any time.
pub(crate) fn resolve_unanswered_pending(state: &mut GameState, events: &mut Vec<Event>) {
    if !enabled(state) {
        return;
    }
    let pending: Vec<(CityId, PlayerId)> = state
        .cities
        .values()
        .filter(|c| c.disposition == CityDisposition::Pending)
        .map(|c| (c.id, c.owner))
        .collect();
    for (cid, owner) in pending {
        let c = state.cities.get_mut(&cid).expect("pending city exists");
        c.disposition = CityDisposition::Occupied;
        c.razing = false;
        c.province_seat = false;
        c.province_programme = None;
        c.province_pattern.clear();
        c.switch_production(None);
        c.production_queue.clear();
        c.production_queue_notified.clear();
        events.push(Event::CityDispositionSet {
            owner,
            city: cid,
            disposition: CityDispositionChoice::Occupy,
        });
    }
}

/// Schedule paid local Production builds for all eligible idle member cities (in deterministic
/// `CityId` order). Never overwrites an active build, non-empty queue, or manual-override city.
pub fn schedule_member_builds(state: &mut GameState) {
    schedule_member_builds_except(state, &BTreeSet::new());
}

/// Like [`schedule_member_builds`], skipping cities that received an explicit manual production
/// order (`SetProduction` or `SetProductionQueue`, including an explicit empty queue) this turn.
pub(crate) fn schedule_member_builds_except(state: &mut GameState, skip_cities: &BTreeSet<CityId>) {
    schedule_member_builds_with_planning(state, skip_cities, None);
}

/// Planning-visibility variant of [`schedule_member_builds_except`] for `projected_raze_lost_aircraft`:
/// schedules `player`'s idle member cities using start-of-turn visibility for strategic resource leases.
pub(crate) fn schedule_member_builds_planning(
    state: &mut GameState,
    skip_cities: &BTreeSet<CityId>,
    player: PlayerId,
    visible: &crate::bitset::BitSet,
) {
    schedule_member_builds_with_planning(state, skip_cities, Some((player, visible)));
}

/// Spend local production. Reconsider standing projects as deposits become visible.
fn colony_build(
    state: &GameState,
    city: &City,
    supply: Option<&resources::ViewSupply>,
) -> Option<ProductionItem> {
    use BuildingKind::*;
    let rules = state.setup.rule_experiments;
    let faction = state.player(city.owner).faction;
    let project = match faction {
        Faction::Egypt if rules.egypt_nile() => IndustryProject::Grow,
        Faction::Inca if rules.inca_mita() => IndustryProject::Food,
        _ => IndustryProject::Gold,
    };
    let fallback = || {
        let item = ProductionItem::Project { project };
        can_schedule(state, city, item, supply).then_some(item)
    };
    if project == IndustryProject::Grow
        && economy::city_yield_totals(state, city, None, None).food
            <= data::FOOD_PER_POP * city.population
    {
        return fallback();
    }
    best_improvement(state, city, ImprovementMode::StrategicDepositsOnly, supply)
        .or_else(|| {
            choose_programme_build(
                ProvinceProgramme::Develop,
                &[Granary, Workshop, Market, Library],
                |b| data::has_building(&city.buildings, b),
                city.wall_tier(),
                city.walls_damage,
                city.walls_upgrades,
                data::never_walls(rules.faction_rules_off, faction),
                |item| can_schedule(state, city, item, supply),
                |item| economy::city_production_cost(state, city, item),
                |mode| best_improvement(state, city, mode, supply),
            )
        })
        .or_else(fallback)
}

fn schedule_member_builds_with_planning(
    state: &mut GameState,
    skip_cities: &BTreeSet<CityId>,
    planning: Option<(PlayerId, &crate::bitset::BitSet)>,
) {
    if !enabled(state) && !state.setup.rule_experiments.colonies {
        return;
    }
    let ids: Vec<CityId> = state.cities.keys().copied().collect();
    for id in ids {
        if skip_cities.contains(&id) {
            continue;
        }
        let Some(c) = state.cities.get(&id) else {
            continue;
        };
        if let Some((player, _)) = planning
            && c.owner != player
        {
            continue;
        }
        if state.overseas(c.pos) {
            if c.resistance > 0
                || occupation::city_freeze(state, c).is_some()
                || state.player(c.owner).tomb_work
                || matches!(c.producing, Some(item) if !matches!(item, ProductionItem::Project { .. }))
            {
                continue;
            }
            let supply = planning
                .and_then(|(p, vis)| resources::ViewSupply::planning_with_visible(state, p, vis));
            if let Some(item) = colony_build(state, c, supply.as_ref())
                && c.producing != Some(item)
            {
                let egypt = cities::egypt_building(state, c, item);
                state
                    .cities
                    .get_mut(&id)
                    .unwrap()
                    .switch_production_for(Some(item), egypt);
            }
            continue;
        }
        if c.producing.is_some() || !c.production_queue.is_empty() || c.province_manual_override {
            continue;
        }
        let Some(seat_id) = governing_seat(state, c) else {
            continue;
        };
        let Some(seat) = state.cities.get(&seat_id) else {
            continue;
        };
        let programme = seat
            .province_programme
            .unwrap_or(ProvinceProgramme::Develop);
        let supply = planning
            .and_then(|(p, vis)| resources::ViewSupply::planning_with_visible(state, p, vis));
        let Some(item) =
            choose_city_build_for_programme_inner(state, c, programme, true, supply.as_ref())
        else {
            continue;
        };
        let egypt = cities::egypt_building(state, c, item);
        let c = state.cities.get_mut(&id).expect("city exists");
        c.switch_production_for(Some(item), egypt);
    }
}

/// Standing programmes under which core's provincial scheduler will select a legal paid build
/// for `city` when `city` is currently idle (`producing.is_none()`, empty queue).
/// Evaluates regardless of `city.province_manual_override` so callers can preview what the
/// province would schedule if the player returns a manual city to provincial management.
/// Fog-safe: reads only `city`, its own Seat, and `city`'s own visible worked territory.
pub fn scheduled_programmes_for_city(state: &GameState, city: &City) -> Vec<ProvinceProgramme> {
    if !enabled(state)
        || city.producing.is_some()
        || !city.production_queue.is_empty()
        || governing_seat(state, city).is_none()
    {
        return Vec::new();
    }
    let supply = resources::ViewSupply::planning(state, city.owner);
    [
        ProvinceProgramme::Develop,
        ProvinceProgramme::Industrialize,
        ProvinceProgramme::Fortify,
    ]
    .into_iter()
    .filter(|&prog| {
        choose_city_build_for_programme_inner(state, city, prog, false, supply.as_ref()).is_some()
    })
    .collect()
}

/// Ordered missing Pattern building steps for `member` against `seat.province_pattern`, matching
/// `next_pattern_building`'s order (active Pattern build first, then cheapest tiers).
fn missing_pattern_steps(state: &GameState, seat: &City, member: &City) -> Vec<(i32, i32, bool)> {
    let owner = state.player(member.owner);
    let era = state.era_of(member.owner);
    let mut steps: Vec<(bool, i32, usize, BuildingKind, i32, bool)> = Vec::new();
    for (idx, &target) in seat.province_pattern.iter().enumerate() {
        if data::has_building(&member.buildings, target) {
            continue;
        }
        for step in building_chain(target) {
            if data::has_building(&member.buildings, step) {
                continue;
            }
            let item = ProductionItem::Building { building: step };
            if !state
                .setup
                .rule_experiments
                .available_to_player(owner.faction, era, item)
            {
                continue;
            }
            let cost = economy::city_production_cost(state, member, item);
            let is_current = member.producing == Some(item);
            let done = if is_current {
                member.production_stored.max(0)
            } else {
                member.banked(item).max(0)
            };
            let egypt = cities::egypt_building(state, member, item);
            steps.push((!is_current, cost, idx, step, done, egypt));
        }
    }
    steps.sort_by_key(|&(not_cur, cost, idx, step, _, _)| (not_cur, cost, idx, step));
    steps
        .into_iter()
        .map(|(_, cost, _, _, done, egypt)| (cost, done, egypt))
        .collect()
}

/// Remaining paid Production `member` still needs to earn to complete every unbuilt tier of
/// `seat.province_pattern` available to `member`'s faction, crediting usable unassigned/overflow
/// `production_stored` once across the Pattern (respecting `City::switch_production_for` and
/// Egypt's no-overflow rule).
pub fn member_remaining_pattern_production(state: &GameState, seat: &City, member: &City) -> i32 {
    let steps = missing_pattern_steps(state, seat, member);
    let mut carry = if !member.holds_progress() {
        member.production_stored.max(0)
    } else {
        0
    };
    let mut total: i32 = 0;
    for (cost, done, egypt) in steps {
        let starting = if egypt {
            done
        } else {
            let s = done.saturating_add(carry);
            carry = 0;
            s
        };
        if starting >= cost {
            if !egypt {
                carry = starting - cost;
            }
        } else {
            total = total.saturating_add(cost - starting);
        }
    }
    total
}

/// Exact turns `member` needs at steady `rate` Production/turn to finish all missing Pattern
/// steps, crediting usable unassigned/overflow Production once and respecting both Egypt's
/// no-overflow rule and the one-completion-per-turn limit (`rules::cities::produce`).
fn member_pattern_eta_turns(
    state: &GameState,
    seat: &City,
    member: &City,
    rate: i32,
) -> Option<u32> {
    let steps = missing_pattern_steps(state, seat, member);
    if steps.is_empty() {
        return Some(0);
    }
    if rate <= 0 {
        return None;
    }
    let mut carry = if !member.holds_progress() {
        member.production_stored.max(0)
    } else {
        0
    };
    let mut total_turns: u32 = 0;
    for (cost, done, egypt) in steps {
        let starting = if egypt {
            done
        } else {
            let s = done.saturating_add(carry);
            carry = 0;
            s
        };
        let needed = (cost - starting).max(0);
        // One completion per turn maximum: even when starting >= cost, finishing takes 1 turn.
        let turns = if needed == 0 {
            1u32
        } else {
            ((needed + rate - 1) / rate).max(1) as u32
        };
        total_turns = total_turns.saturating_add(turns);
        if !egypt {
            let end_stored = i64::from(starting) + i64::from(turns) * i64::from(rate);
            carry = (end_stored - i64::from(cost))
                .clamp(0, i64::from(crate::validation::MAX_STORED)) as i32;
        }
    }
    Some(total_turns)
}

/// Remaining Pattern catch-up Production for `city` against its nearest own Seat (or `None` when
/// `provinces` is disabled, `city` is a Seat, `city` is razing, or no own Seat covers `city`).
pub fn annex_remaining_production(state: &GameState, city: &City) -> Option<i32> {
    let seat_id = nearest_seat_for_forecast(state, city)?;
    let seat = state.cities.get(&seat_id)?;
    Some(member_remaining_pattern_production(state, seat, city))
}

fn effective_build_rate(state: &GameState, city: &City) -> i32 {
    if city.resistance > 0
        || city.razing
        || is_unannexed_outpost(state, city)
        || occupation::city_freeze(state, city).is_some()
        || state.player(city.owner).tomb_work
    {
        return 0;
    }
    let y = economy::city_yield_totals(
        state,
        city,
        Some(ProductionItem::Building {
            building: BuildingKind::Granary,
        }),
        None,
    );
    y.production.max(0)
}

/// Build `PlayerView::provinces` for `player` (empty when `provinces == false`).
pub fn views(state: &GameState, player: PlayerId) -> Vec<ProvinceView> {
    if !enabled(state) {
        return Vec::new();
    }
    let seats: Vec<CityId> = state
        .cities_of(player)
        .filter(|c| c.province_seat && c.disposition == CityDisposition::Annexed)
        .map(|c| c.id)
        .collect();
    if seats.is_empty() {
        return Vec::new();
    }
    let mut members_by_seat: BTreeMap<CityId, Vec<CityId>> =
        seats.iter().map(|&s| (s, Vec::new())).collect();
    for c in state.cities_of(player) {
        if let Some(seat_id) = governing_seat(state, c)
            && let Some(list) = members_by_seat.get_mut(&seat_id)
        {
            list.push(c.id);
        }
    }
    seats
        .into_iter()
        .map(|seat_id| {
            let seat = &state.cities[&seat_id];
            let mut members = members_by_seat.remove(&seat_id).unwrap_or_default();
            members.sort();
            let mut remaining_pattern_production: i32 = 0;
            let mut any_missing = false;
            let mut any_scheduled_missing = false;
            let mut max_turns: Option<u32> = Some(0);
            let mut manual_overrides = Vec::new();
            for &mid in &members {
                let member = &state.cities[&mid];
                if member.province_manual_override {
                    manual_overrides.push(mid);
                }
                let has_missing = !missing_pattern_steps(state, seat, member).is_empty();
                let rem = member_remaining_pattern_production(state, seat, member);
                remaining_pattern_production = remaining_pattern_production.saturating_add(rem);
                if has_missing {
                    any_missing = true;
                    if !member.province_manual_override && !member.razing {
                        any_scheduled_missing = true;
                        let rate = effective_build_rate(state, member);
                        match member_pattern_eta_turns(state, seat, member, rate) {
                            Some(t) => max_turns = max_turns.map(|cur| cur.max(t)),
                            None => max_turns = None,
                        }
                    }
                }
            }
            let estimated_turns = if !any_missing {
                Some(0)
            } else if !any_scheduled_missing {
                // Outstanding Pattern work sits exclusively in manually overridden or razing
                // members, so provincial coordination has no automatic schedule to finish it.
                None
            } else {
                max_turns
            };
            ProvinceView {
                seat: seat_id,
                name: seat.name.clone(),
                programme: seat
                    .province_programme
                    .unwrap_or(ProvinceProgramme::Develop),
                members,
                pattern: seat.province_pattern.clone(),
                remaining_pattern_production,
                estimated_turns,
                manual_overrides,
            }
        })
        .collect()
}

#[cfg(test)]
#[path = "provinces_tests.rs"]
mod tests;
