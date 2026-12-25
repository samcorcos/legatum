//! City, research, border and economy phases. Owned by the "rules-cities" work (story S3/S4).
//! `rules::resolve_turn` (mod.rs) calls these in the fixed phase order:
//! `apply_city_orders` (phase 1), `found_city` (phase 5), `process_cities` (phases 6, 7 and 10),
//! `process_research` (phase 8), `process_borders` (phase 9), then `scoring::update`.

use crate::bitset::BitSet;
use crate::data::{self, *};
use crate::economy::{self, PlayerIncome};
use crate::events::{Event, TileContestRule};
use crate::game;
use crate::hex::Hex;
use crate::kind_set::KindSet;
use crate::orders::{Order, OrderError};
use crate::rng;
use crate::state::{City, GameState, WonderLoss};
use crate::types::*;
use crate::visibility;
use std::collections::{BTreeMap, BTreeSet};

/// Production stored with an empty production plan stops accumulating here.
pub const IDLE_PRODUCTION_CAP: i32 = 60;

/// Ordinary buildings alone use Egypt's Food construction rule.
pub fn egypt_building(state: &GameState, c: &City, item: ProductionItem) -> bool {
    matches!(item, ProductionItem::Building { .. })
        && state.player(c.owner).faction == Faction::Egypt
        && state.setup.rule_experiments.egypt_construction()
}

/// Most Production a city banks while it builds nothing: the idle cap with an
/// empty plan, or the first queued item's cost while the queue waits (so a blocked Settler
/// can't bank toward a Great Work).
pub fn bank_cap(state: &GameState, c: &City) -> i32 {
    match c.production_queue.first() {
        Some(&next) => economy::city_production_cost(state, c, next),
        None => IDLE_PRODUCTION_CAP,
    }
}
/// Strategic-deposit pull (`resources::border_pull`) in claim-score points: one pull point is
/// worth one Food under the Balanced focus.
pub const CLAIM_PULL_WEIGHT: i32 = 4;

/// The item's name as `faction` sees it in its production list (e.g. the Swiss "Reisläufer"
/// for a Pikeman, the Roman "Castrum" for Walls).
pub fn item_name_for(faction: Faction, item: ProductionItem) -> &'static str {
    match item {
        ProductionItem::Unit { unit } => data::unit_name_for(faction, unit),
        ProductionItem::Building { building } | ProductionItem::Wonder { building, .. } => {
            data::building_name_for(faction, building)
        }
        _ => item_name(item),
    }
}

pub fn item_name(item: ProductionItem) -> &'static str {
    match item {
        ProductionItem::Unit { unit } => data::unit_name(unit),
        ProductionItem::Building { building } | ProductionItem::Wonder { building, .. } => {
            data::building_name(building)
        }
        ProductionItem::Project {
            project: IndustryProject::Gold,
        } => "Gold project",
        ProductionItem::Project {
            project: IndustryProject::Science,
        } => "Science project",
        ProductionItem::Project {
            project: IndustryProject::Food,
        } => "Food project",
        ProductionItem::Project {
            project: IndustryProject::Grow,
        } => "Grow",
        ProductionItem::Improvement { improvement, .. } => {
            crate::improvements::name(improvement, false)
        }
    }
}

fn is_city_order(order: &Order) -> bool {
    matches!(
        order,
        Order::SetProduction { .. }
            | Order::SetCityAutomation { .. }
            | Order::Raze { .. }
            | Order::SetProductionQueue { .. }
            | Order::BuyItem { .. }
            | Order::BuyTile { .. }
            | Order::SetResearch { .. }
            | Order::SetResearchQueue { .. }
            | Order::SetResearchGoal { .. }
            | Order::SetScienceConversion { .. }
    )
}

fn owned_city(state: &GameState, player: PlayerId, city: CityId) -> Result<&City, String> {
    state
        .cities
        .get(&city)
        .filter(|c| c.owner == player)
        .ok_or_else(|| "No such city of yours".into())
}

/// Share the exact refusal with the owner's view, AI and order validation.
pub fn raze_blocker(state: &GameState, player: PlayerId, city: CityId) -> Option<String> {
    validate_city_order(state, player, &Order::Raze { city, razing: true }).err()
}

/// The last captor's victim, if the chronicle reaches that capture; otherwise the founder. No private information is exposed: the razer's empire already holds the city.
pub fn former_owner(state: &GameState, c: &City) -> PlayerId {
    state
        .history
        .chronicle
        .iter()
        .rev()
        .find_map(|entry| match entry {
            crate::history::Chronicle::Captured { from, by, city, .. }
                if *by == c.owner && city == &c.name =>
            {
                Some(*from)
            }
            _ => None,
        })
        .unwrap_or(c.founder)
}

/// A captured capital loses `is_capital`; its first founding remains in the chronicle.
pub fn is_original_capital(state: &GameState, c: &City) -> bool {
    if c.original_capital || c.is_capital {
        return true;
    }
    let first_founding = state
        .history
        .chronicle
        .iter()
        .find_map(|entry| match entry {
            crate::history::Chronicle::Founded {
                player: founder,
                city: name,
                turn,
            } if *founder == c.founder => Some((name.as_str(), *turn)),
            _ => None,
        });
    first_founding == Some((c.name.as_str(), c.founded_turn))
}

/// Check one city order against `state`. `bought` holds cities that already bought this turn.
fn check_order(
    state: &GameState,
    player: PlayerId,
    order: &Order,
    bought: &BTreeSet<CityId>,
) -> Result<(), String> {
    if !is_city_order(order) {
        return Ok(());
    }
    let Some(p) = state.players.get(player.0 as usize) else {
        return Err(format!("Unknown player #{}", player.0));
    };
    if !p.alive {
        return Err(format!("{} has been eliminated", p.name));
    }
    match *order {
        Order::SetCityAutomation { city, picked, .. } => {
            owned_city(state, player, city)?;
            // The pick is kept on the city as it is, so a tile off the map would make the next save
            // unloadable (`validation::check_state`). In an online game the order comes from a guest.
            if let Some(
                ProductionItem::Wonder { tile, .. } | ProductionItem::Improvement { tile, .. },
            ) = picked
                && !state.map.contains(tile)
            {
                return Err("that tile is off the map".to_string());
            }
        }
        Order::Raze { city, razing } => {
            let c = owned_city(state, player, city)?;
            if razing {
                if c.founder == player {
                    return Err(format!("{} was founded by you", c.name));
                }
                if c.original_capital {
                    return Err(format!(
                        "{} is an original capital and cannot be razed",
                        c.name
                    ));
                }
                if c.resistance >= data::CAPTURE_RESISTANCE_TURNS {
                    return Err(format!(
                        "{} can be razed from the turn after its capture",
                        c.name
                    ));
                }
            }
        }
        Order::SetProduction { city, item } => {
            let c = owned_city(state, player, city)?;
            if let Some(reason) = economy::production_blocker(state, c, item, true) {
                return Err(format!(
                    "{} cannot produce {}: {reason}",
                    c.name,
                    item_name_for(state.player(c.owner).faction, item)
                ));
            }
            if c.producing != Some(item)
                && let Some(reason) = crate::resources::start_blocker(state, c, item)
            {
                return Err(format!(
                    "{} cannot start {}: {reason}",
                    c.name,
                    item_name_for(state.player(c.owner).faction, item)
                ));
            }
        }
        Order::SetProductionQueue { city, ref queue } => {
            let c = owned_city(state, player, city)?;
            if queue.len() > 50 {
                return Err("A production queue can contain at most 50 items".into());
            }
            let mut projected = c.clone();
            projected.production_queue.clear();
            projected.producing = None;
            let mut work = false;
            let mut wonder_tiles = BTreeSet::new();
            for (index, item) in queue.iter().copied().enumerate() {
                let continuing = index == 0 && c.producing == Some(item);
                if let Some(reason) =
                    economy::production_blocker(state, &projected, item, !continuing)
                {
                    return Err(format!(
                        "Queue item {}: {} cannot produce {}: {reason}",
                        index + 1,
                        c.name,
                        item_name_for(state.player(c.owner).faction, item)
                    ));
                }
                // Only the head starts now; later items pay when they start.
                if index == 0
                    && !continuing
                    && let Some(reason) = crate::resources::start_blocker(state, c, item)
                {
                    return Err(format!(
                        "{} cannot start {}: {reason}",
                        c.name,
                        item_name_for(state.player(c.owner).faction, item)
                    ));
                }
                if data::is_great_work_item(item) {
                    if work {
                        return Err("Only one world wonder can be queued per empire".into());
                    }
                    work = true;
                }
                if let ProductionItem::Wonder { tile, .. } = item
                    && !wonder_tiles.insert(tile)
                {
                    return Err("A wonder tile can only be queued once".into());
                }
                match item {
                    // Each queued Upgrade Walls counts toward the +50% cap, so a plan can hold
                    // the city's remaining stacks (Walls first when they are not built yet).
                    ProductionItem::Building {
                        building: BuildingKind::UpgradeWalls,
                    } => {
                        if projected.walls_upgrades < data::MAX_WALL_UPGRADES {
                            projected.walls_upgrades += 1;
                        }
                        projected.walls_damage = 0;
                    }
                    ProductionItem::Building { building }
                    | ProductionItem::Wonder { building, .. } => {
                        economy::install_building(&mut projected, building);
                    }
                    _ => {}
                }
            }
        }
        Order::BuyItem { city, item } => {
            let c = owned_city(state, player, city)?;
            if bought.contains(&city) {
                return Err(format!("{} already bought something this turn", c.name));
            }
            if let Some(reason) = economy::buy_blocker(state, c, item) {
                return Err(reason);
            }
        }
        Order::BuyTile { city, tile } => {
            let c = owned_city(state, player, city)?;
            if bought.contains(&city) {
                return Err(format!("{} already bought something this turn", c.name));
            }
            if let Some(reason) = buy_tile_blocker(state, c, tile) {
                return Err(reason);
            }
        }
        Order::SetResearch { tech } if !economy::tech_available(state, player, tech) => {
            return Err(if p.techs.contains(&tech) {
                format!("{} is already researched", data::tech_name(tech))
            } else if let Some(blocker) = crate::eras::research_blocker(&p.techs, tech) {
                crate::eras::blocker_message(tech, &blocker, false)
            } else {
                format!("{} is not available to research", data::tech_name(tech))
            });
        }
        Order::SetResearchQueue { ref techs } => {
            let mut seen = BTreeSet::new();
            for (i, tech) in techs.iter().enumerate() {
                let name = data::tech_name(*tech);
                if p.techs.contains(tech) {
                    return Err(format!("{name} is already researched"));
                }
                if !seen.insert(*tech) {
                    return Err(format!(
                        "{name} appears more than once in the research queue"
                    ));
                }
                if let Some(blocker) = crate::eras::queue_blocker(&p.techs, techs, i) {
                    return Err(crate::eras::blocker_message(*tech, &blocker, true));
                }
            }
        }
        Order::SetResearchGoal { tech: Some(tech) } if p.techs.contains(&tech) => {
            return Err(format!("{} is already researched", data::tech_name(tech)));
        }
        Order::SetScienceConversion { .. } if !crate::eras::all_researched(&p.techs) => {
            return Err("Finish the technology tree before choosing a Science yield".into());
        }
        Order::SetScienceConversion {
            to: ScienceConversion::Gold,
        } if data::no_gold_rules(state.setup.rule_experiments.faction_rules_off, p.faction) => {
            return Err(data::INCA_NO_GOLD_REASON.into());
        }
        _ => {}
    }
    Ok(())
}

/// Apply one already-checked city order.
fn apply_order(
    state: &mut GameState,
    player: PlayerId,
    order: &Order,
    bought: &mut BTreeSet<CityId>,
    events: &mut Vec<Event>,
) {
    match *order {
        Order::Raze { city, razing } => {
            state.cities.get_mut(&city).expect("checked").razing = razing;
        }
        Order::SetProduction { city, item } => {
            let egypt = egypt_building(state, &state.cities[&city], item);
            let c = state.cities.get_mut(&city).expect("checked");
            c.wonder_lost = None;
            c.auto_queued = None;
            c.last_auto_pick = None;
            c.production_queue.clear();
            c.production_queue_notified.clear();
            if c.producing != Some(item) {
                // The old build's progress stays banked with it; the new one resumes its own.
                c.switch_production_for(Some(item), egypt);
                if let ProductionItem::Building { building }
                | ProductionItem::Wonder { building, .. } = item
                    && data::is_great_work(building)
                {
                    events.push(Event::MegaprojectStarted {
                        city,
                        owner: player,
                        building,
                    });
                }
            }
        }
        Order::SetCityAutomation {
            city,
            focus,
            picked,
        } => {
            let c = state.cities.get_mut(&city).expect("checked");
            if focus.is_some() {
                c.wonder_lost = None;
            }
            if c.build_automation != focus {
                if c.auto_queued.is_some() && c.production_queue.last().copied() == c.auto_queued {
                    c.production_queue.pop();
                }
                c.auto_queued = None;
                c.last_auto_pick = None;
            }
            c.build_automation = focus;
            if focus.is_none() {
                c.last_auto_pick = None;
            }
            if let Some(item) = picked.filter(|_| focus.is_some()) {
                c.last_auto_pick = Some(item);
                c.auto_queued = (c.production_queue.last() == Some(&item)).then_some(item);
            }
        }
        Order::SetProductionQueue { city, ref queue } => {
            let egypt = queue
                .first()
                .is_some_and(|item| egypt_building(state, &state.cities[&city], *item));
            let c = state.cities.get_mut(&city).expect("checked");
            c.wonder_lost = None;
            c.auto_queued = None;
            c.last_auto_pick = None;
            let next = queue.first().copied();
            let started = c.producing != next;
            c.switch_production_for(next, egypt);
            c.production_queue = queue.iter().skip(1).copied().collect();
            c.production_queue_notified
                .retain(|item| queue.contains(item));
            if started {
                announce_start(city, player, next, events);
            }
        }
        Order::BuyItem { city, item } => {
            let gold = economy::buy_cost_for(state, &state.cities[&city], item).expect("checked");
            state.player_mut(player).gold -= gold;
            if matches!(item, ProductionItem::Unit { unit } if data::unit_stats(unit).military) {
                state.player_mut(player).military_purchases += 1;
            }
            state
                .cities
                .get_mut(&city)
                .expect("checked")
                .last_purchase_turn = Some(state.turn);
            bought.insert(city);
            events.push(Event::ItemBought {
                city,
                owner: player,
                item,
                gold,
            });
            let completed = complete_item(state, city, item, events);
            debug_assert!(
                completed,
                "purchase was checked immediately before completion"
            );
            // A purchased building needs no second construction. Production already earned
            // toward it carries on like a completion's overflow: into the current build, or
            // into the next one when it was the current build.
            if matches!(
                item,
                ProductionItem::Building { .. }
                    | ProductionItem::Wonder { .. }
                    | ProductionItem::Improvement { .. }
            ) {
                let was_active = state.cities[&city].producing == Some(item);
                if was_active {
                    let c = state.cities.get_mut(&city).expect("checked");
                    c.forfeit_purchase();
                    c.producing = None;
                    advance_queue(state, city, events);
                } else {
                    let c = state.cities.get_mut(&city).expect("checked");
                    let banked = c.take_banked(item);
                    c.production_stored =
                        crate::validation::add_stored(c.production_stored, banked);
                }
                let queue = &mut state
                    .cities
                    .get_mut(&city)
                    .expect("checked")
                    .production_queue;
                if item
                    == (ProductionItem::Building {
                        building: BuildingKind::UpgradeWalls,
                    })
                {
                    // A plan can hold one Upgrade Walls per stack left: the purchase is one of
                    // them, so only that copy leaves the plan (none when it was the active build).
                    if !was_active
                        && let Some(first) = queue.iter().position(|queued| *queued == item)
                    {
                        queue.remove(first);
                    }
                } else {
                    queue.retain(|queued| *queued != item);
                }
            }
        }
        Order::BuyTile { city, tile } => {
            let gold = tile_price(&state.cities[&city], tile);
            state.player_mut(player).gold -= gold;
            state
                .cities
                .get_mut(&city)
                .expect("checked")
                .last_purchase_turn = Some(state.turn);
            bought.insert(city);
            claim_tile(state, city, tile);
            events.push(Event::TileBought {
                city,
                owner: player,
                tile,
                gold,
            });
        }
        Order::SetResearch { tech } => {
            // Stored science is one pool, so switching keeps it.
            state.player_mut(player).researching = Some(tech);
            state.player_mut(player).research_queue = vec![tech];
        }
        Order::SetResearchQueue { ref techs } => {
            let p = state.player_mut(player);
            p.researching = techs.first().copied();
            p.research_queue.clone_from(techs);
        }
        Order::SetResearchGoal { tech } => {
            state.player_mut(player).research_goal = tech;
            follow_research_goal(state, player);
        }
        Order::SetScienceConversion { to } => {
            state.player_mut(player).science_conversion = to;
        }
        _ => {}
    }
}

/// Validate a SetProduction, BuyItem or SetResearch order. Other orders: Ok(()).
/// Checks against `state` as it is; see `validate_city_orders` for a whole order list.
pub fn validate_city_order(
    state: &GameState,
    player: PlayerId,
    order: &Order,
) -> Result<(), String> {
    check_order(state, player, order, &BTreeSet::new())
}

/// Validate a player's whole order list the way `apply_city_orders` will apply it: in order,
/// each city order seeing the effects of the earlier ones (a SetProduction followed by a
/// BuyItem, gold spent by earlier buys, one buy per city). Non-city orders are ignored.
pub fn validate_city_orders(
    state: &GameState,
    player: PlayerId,
    orders: &[Order],
) -> Vec<OrderError> {
    validate_city_orders_projected(state, player, orders).0
}

/// `validate_city_orders`, also returning the state after the valid city orders are applied: what
/// the later phases of the same turn (aircraft upgrades and rebases) see of the treasury, supply,
/// and raze toggles.
pub fn validate_city_orders_projected(
    state: &GameState,
    player: PlayerId,
    orders: &[Order],
) -> (Vec<OrderError>, GameState) {
    let (errors, sim, _) = validate_city_orders_with_evacuations(state, player, orders);
    (errors, sim)
}

pub(crate) fn validate_city_orders_with_evacuations(
    state: &GameState,
    player: PlayerId,
    orders: &[Order],
) -> (Vec<OrderError>, GameState, BTreeSet<(PlayerId, UnitId)>) {
    let mut sim = state.clone();
    let mut bought = BTreeSet::new();
    let mut errors = Vec::new();
    for (index, order) in orders.iter().enumerate() {
        match check_order(&sim, player, order, &bought) {
            Ok(()) => {
                apply_order(&mut sim, player, order, &mut bought, &mut Vec::new());
            }
            Err(message) => errors.push(OrderError { index, message }),
        }
    }
    (errors, sim, BTreeSet::new())
}

/// Build the order list that Confirm Raze submits for `city`: replace any existing `Order::Raze`
/// for `city` with `Order::Raze { city, razing: true }`, or append it if absent.
fn orders_with_prospective_raze(city: CityId, orders: &[Order]) -> Vec<Order> {
    let mut prospective: Vec<Order> = orders
        .iter()
        .filter(|o| !matches!(o, Order::Raze { city: c, .. } if *c == city))
        .cloned()
        .collect();
    prospective.push(Order::Raze { city, razing: true });
    prospective
}

/// Whether `city` in `sim` will complete a population-consuming production item this turn
/// (before `process_razing` runs), reducing its population by 1.
fn completes_pop_consuming_build_this_turn(
    sim: &GameState,
    player: PlayerId,
    city: CityId,
) -> bool {
    let Some(c) = sim.cities.get(&city) else {
        return false;
    };
    let Some(item) = c.producing else {
        return false;
    };
    if c.resistance > 0
        || c.population < data::SETTLER_MIN_POP
        || super::occupation::city_freeze(sim, c).is_some()
        || !economy::consumes_population(sim, player, item)
        || economy::production_blocker(sim, c, item, false).is_some()
    {
        return false;
    }
    if let ProductionItem::Unit { unit } = item
        && !data::is_aircraft(unit)
        && spawn_tile(sim, player, c.pos, unit).is_none()
    {
        return false;
    }
    let y = economy::city_yields(sim, c);
    // While the royal tomb is built the city makes no Production, but a build already paid for
    // still completes.
    let cost = economy::city_production_cost(sim, c, item);
    c.production_stored.saturating_add(y.total.production) >= cost
}

/// Aircraft based in `city` that would be destroyed this turn if `player` enabled razing on `city`
/// alongside `orders` (including the prospective `Order::Raze { city, razing: true }` if not yet
/// queued). Only a city at population <= 1 (after purchases and completing population-consuming
/// production) is destroyed on this turn's raze tick; larger cities survive the tick and lose no
/// aircraft this turn. Runs the exact same pre-city unit-phase projection, city-order validation,
/// Phase 2 `Rebase` resolution (before production), and ordered city production as turn resolution.
pub fn projected_raze_lost_aircraft(
    state: &GameState,
    player: PlayerId,
    city: CityId,
    orders: &[Order],
) -> Vec<UnitId> {
    if (player.0 as usize) >= state.players.len() || !state.player(player).alive {
        return Vec::new();
    }
    let prospective = orders_with_prospective_raze(city, orders);
    let pre_city = super::project_unit_orders_before_cities(state, player, &prospective);
    let sim_base = pre_city.after_units.as_ref().unwrap_or(state);
    let (_, mut sim, _) = validate_city_orders_with_evacuations(sim_base, player, &prospective);
    // Phase 1 actions resolve before cities: a queued Royal Tomb Build or Pause flips `tomb_work`,
    // changing whether cities produce this turn (#2810).
    for order in &prospective {
        if let Order::Action {
            action: crate::orders::Action::Tomb { build },
        } = order
            && super::actions::tomb_blocker(&sim, player, *build).is_none()
        {
            sim.player_mut(player).tomb_work = *build;
        }
    }
    // Phase 2 rebases resolve in deterministic aircraft-id order BEFORE ordinary city production
    // (so a size-2 razing city completing a Settler still accepts an incoming rebase in Phase 2,
    // then drops to pop 1 during production and is destroyed with the rebased plane in razing).
    for (plane, (to, _)) in super::air::first_rebase_orders(&prospective) {
        if super::air::validate_rebase(&sim, player, plane, to, &mut BTreeMap::new()).is_ok()
            && let Some(a) = sim.aircraft.iter_mut().find(|a| a.id == plane)
        {
            a.city = to;
        }
    }
    // Phase 6 production resolves in deterministic CityId order; an earlier Settler
    // completion spawns a live Settler (raising `settler_scale_count` = cities + live Settlers
    // and incrementing `settlers_trained`), so `economy::city_production_cost` prices later
    // Settlers with exact scaling and faction modifiers (e.g. Sparta's premium).
    let own_cids: Vec<CityId> = sim
        .cities
        .values()
        .filter(|c| c.owner == player)
        .map(|c| c.id)
        .collect();
    for cid in own_cids {
        if completes_pop_consuming_build_this_turn(&sim, player, cid) {
            let is_settler = sim.cities[&cid].producing
                == Some(ProductionItem::Unit {
                    unit: UnitKind::Settler,
                });
            let pos = sim.cities[&cid].pos;
            if let Some(c) = sim.cities.get_mut(&cid) {
                c.population -= 1;
            }
            if is_settler {
                if let Some(tile) = spawn_tile(&sim, player, pos, UnitKind::Settler) {
                    game::spawn_unit(&mut sim, player, UnitKind::Settler, tile);
                }
                sim.player_mut(player).settlers_trained += 1;
            }
        }
    }
    let Some(c) = sim.cities.get(&city) else {
        return Vec::new();
    };
    if !c.razing || c.population > 1 {
        return Vec::new();
    }
    let mut lost: Vec<UnitId> = sim
        .aircraft
        .iter()
        .filter(|a| a.city == city)
        .map(|a| a.id)
        .collect();
    lost.sort();
    lost
}

/// Mirror `rules::project_unit_orders_before_cities` on a `PlayerView`: apply valid unit-phase
/// disbands, upgrades, and Siege purchases to `gold` and `spare_supply` before city orders run.
fn apply_view_unit_orders_before_cities(
    view: &crate::view::PlayerView,
    orders: &[Order],
    gold: &mut i32,
    spare_supply: &mut BTreeMap<crate::resources::Resource, i32>,
) {
    let own_units: BTreeMap<UnitId, &crate::view::UnitView> = view
        .units
        .iter()
        .filter(|u| u.owner == view.me)
        .map(|u| (u.id, u))
        .collect();
    let mut acted: BTreeSet<UnitId> = BTreeSet::new();
    let mut disbanded: Vec<UnitId> = Vec::new();
    let mut candidate_upgrades: Vec<(UnitId, UnitKind, Option<crate::resources::Resource>)> =
        Vec::new();
    let mut candidate_siege: Vec<UnitId> = Vec::new();

    for order in orders {
        let Some(id) = super::units::order_unit(order) else {
            continue;
        };
        let Some(&u) = own_units.get(&id) else {
            continue;
        };
        if !acted.insert(id) {
            continue;
        }
        let in_allied_city = view
            .cities
            .iter()
            .any(|c| c.pos == u.pos && view.allied(c.owner, view.me));
        if in_allied_city
            && !matches!(order, Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. } if *to != u.pos)
        {
            continue;
        }
        match order {
            Order::DisbandUnit { .. } => {
                if u.occupation_lock.is_none() {
                    disbanded.push(id);
                }
            }
            Order::UpgradeUnit { .. } => {
                if let (Some(cost), Some(to)) = (u.upgrade_cost, u.upgrade_to)
                    && *gold >= cost
                {
                    *gold -= cost;
                    candidate_upgrades.push((id, to, u.upgrade_need));
                }
            }
            Order::UpgradeSiege { .. } => {
                if let Some(offer) = &u.siege_offer
                    && offer.blocker.is_none()
                    && *gold >= offer.price.total
                {
                    *gold -= offer.price.total;
                    candidate_siege.push(id);
                }
            }
            _ => {}
        }
    }

    let start_spare = spare_supply.clone();
    let mut taken: BTreeMap<crate::resources::Resource, i32> = BTreeMap::new();
    let mut upgraded: Vec<(UnitId, UnitKind)> = Vec::new();
    for (id, to, need) in candidate_upgrades {
        if let Some(res) = need {
            let earlier = taken.entry(res).or_default();
            if start_spare.get(&res).copied().unwrap_or(0) - *earlier <= 0 {
                continue;
            }
            *earlier += 1;
        }
        upgraded.push((id, to));
    }
    let mut sieged: Vec<UnitId> = Vec::new();
    for id in candidate_siege {
        if let Some(res) = crate::resources::siege_need() {
            let earlier = taken.entry(res).or_default();
            if start_spare.get(&res).copied().unwrap_or(0) - *earlier <= 0 {
                continue;
            }
            *earlier += 1;
        }
        sieged.push(id);
    }

    for (id, to) in upgraded {
        let u = own_units[&id];
        if let Some(old_res) = crate::resources::unit_need(u.kind) {
            *spare_supply.entry(old_res).or_insert(0) += 1;
        }
        if let Some(new_res) = crate::resources::unit_need(to) {
            *spare_supply.entry(new_res).or_insert(0) -= 1;
        }
        if u.siege
            && data::built_in_siege(to)
            && let Some(res) = crate::resources::siege_need()
        {
            *spare_supply.entry(res).or_insert(0) += 1;
        }
    }
    for _ in sieged {
        if let Some(res) = crate::resources::siege_need() {
            *spare_supply.entry(res).or_insert(0) -= 1;
        }
    }
    for id in disbanded {
        let u = own_units[&id];
        if let Some(res) = crate::resources::unit_need(u.kind) {
            *spare_supply.entry(res).or_insert(0) += 1;
        }
        if u.siege
            && let Some(res) = crate::resources::siege_need()
        {
            *spare_supply.entry(res).or_insert(0) += 1;
        }
    }
}

/// View-only counterpart to [`projected_raze_lost_aircraft`] for clients that hold a
/// [`crate::view::PlayerView`] without the full [`GameState`] (such as online remote clients).
/// Mirrors `project_unit_orders_before_cities` + `validate_city_orders_with_evacuations`: uses the
/// same core hangar capacity (`data::air_base_cap`), shared `first_rebase_orders` aircraft-id
/// evacuation order, simultaneous-raze refusal, pre-city unit disband/upgrade treasury and supply
/// effects, and preceding city-order effects (including queued aircraft purchases that fill
/// destination hangars, plus treasury, supply, and one-purchase-per-city limits).
pub fn projected_raze_lost_aircraft_from_view(
    view: &crate::view::PlayerView,
    city: CityId,
    orders: &[Order],
) -> Vec<UnitId> {
    let prospective = orders_with_prospective_raze(city, orders);
    let view_cities: BTreeMap<CityId, &crate::view::CityView> = view
        .cities
        .iter()
        .filter(|c| c.owner == view.me)
        .map(|c| (c.id, c))
        .collect();
    if !view_cities.contains_key(&city) {
        return Vec::new();
    }
    let own_cities: BTreeSet<CityId> = view_cities.keys().copied().collect();
    let mut city_pop: BTreeMap<CityId, i32> = view_cities
        .iter()
        .map(|(&id, c)| (id, c.population))
        .collect();
    let razeable: BTreeSet<CityId> = view_cities
        .iter()
        .filter(|(_, c)| {
            c.detail
                .as_ref()
                .is_some_and(|d| d.captured && d.raze_blocker.is_none())
        })
        .map(|(&id, _)| id)
        .collect();

    let mut razing: BTreeSet<CityId> = view_cities
        .iter()
        .filter(|(_, c)| c.razing)
        .map(|(&id, _)| id)
        .collect();
    for order in &prospective {
        if let Order::Raze {
            city: c,
            razing: enable,
        } = *order
            && own_cities.contains(&c)
        {
            if enable {
                if razeable.contains(&c) {
                    razing.insert(c);
                }
            } else {
                razing.remove(&c);
            }
        }
    }
    if !razing.contains(&city) {
        return Vec::new();
    }

    let mut plane_city: BTreeMap<UnitId, (CityId, UnitKind)> = view
        .aircraft
        .iter()
        .filter(|a| own_cities.contains(&a.city))
        .map(|a| (a.id, (a.city, a.kind)))
        .collect();
    let known_techs: KindSet<TechId> = view.research.known.iter().copied().collect();
    let cap = data::air_base_cap(&known_techs);
    let first_rebase = super::air::first_rebase_orders(&prospective);

    let mut gold = view.economy.gold;
    let mut spare_supply: BTreeMap<crate::resources::Resource, i32> = view
        .supply
        .iter()
        .map(|s| (s.resource, s.supplied.total - s.used.total))
        .collect();
    for (_, plane, order) in super::air::first_air_orders(&prospective) {
        if matches!(order, Order::DisbandUnit { .. })
            && let Some((_, kind)) = plane_city.remove(&plane)
            && let Some(res) = crate::resources::unit_need(kind)
        {
            *spare_supply.entry(res).or_insert(0) += 1;
        }
    }
    let has_plane_for_city = plane_city.values().any(|&(c, _)| c == city)
        || first_rebase.values().any(|&(to, _)| to == city);
    if !has_plane_for_city {
        return Vec::new();
    }

    apply_view_unit_orders_before_cities(view, &prospective, &mut gold, &mut spare_supply);
    let mut bought: BTreeSet<CityId> = BTreeSet::new();
    let mut settlers_bought: i32 = 0;
    let mut purchased_hangar: BTreeMap<CityId, usize> = BTreeMap::new();

    for order in &prospective {
        match *order {
            Order::BuyItem {
                city: buy_city,
                item,
            } => {
                if !own_cities.contains(&buy_city) || bought.contains(&buy_city) {
                    continue;
                }
                let Some(detail) = view_cities.get(&buy_city).and_then(|c| c.detail.as_ref())
                else {
                    continue;
                };
                let Some(opt) = detail.options.iter().find(|o| o.item == item) else {
                    continue;
                };
                let Some(base_cost) = opt.buy_cost else {
                    continue;
                };
                let is_air =
                    matches!(item, ProductionItem::Unit { unit } if data::is_aircraft(unit));
                let statically_blocked = matches!(
                    opt.buy_block,
                    Some(
                        economy::BuyBlock::AlreadyBought
                            | economy::BuyBlock::Resistance
                            | economy::BuyBlock::SettlerPopulation
                            | economy::BuyBlock::NotBuyable
                            | economy::BuyBlock::WallsNeedProduction
                            | economy::BuyBlock::EgyptBuildingsNeedFood
                            | economy::BuyBlock::UnderThreat
                    )
                );
                // A full hangar is rechecked below against this turn's disbands and purchases.
                if statically_blocked
                    || (opt.buy_block == Some(economy::BuyBlock::NoSpawnTile) && !is_air)
                {
                    continue;
                }
                let cost = if item
                    == (ProductionItem::Unit {
                        unit: UnitKind::Settler,
                    })
                    && settlers_bought > 0
                    && let Some(q) = &opt.buy_quote
                {
                    let extra = q
                        .additional_settler_production
                        .saturating_mul(settlers_bought);
                    q.gold_price(extra)
                } else {
                    base_cost
                };
                if gold < cost {
                    continue;
                }
                if let Some(res) = opt.supply_need
                    && spare_supply.get(&res).copied().unwrap_or(0) <= 0
                {
                    continue;
                }
                if opt.consumes_population
                    && city_pop.get(&buy_city).copied().unwrap_or(0) < data::SETTLER_MIN_POP
                {
                    continue;
                }
                if is_air {
                    let used = plane_city.values().filter(|&&(c, _)| c == buy_city).count()
                        + purchased_hangar.get(&buy_city).copied().unwrap_or(0);
                    if used >= cap {
                        continue;
                    }
                }
                gold -= cost;
                bought.insert(buy_city);
                if opt.consumes_population
                    && let Some(p) = city_pop.get_mut(&buy_city)
                {
                    *p -= 1;
                }
                if let Some(res) = opt.supply_need {
                    *spare_supply.entry(res).or_insert(0) -= 1;
                }
                if item
                    == (ProductionItem::Unit {
                        unit: UnitKind::Settler,
                    })
                {
                    settlers_bought += 1;
                }
                if is_air {
                    *purchased_hangar.entry(buy_city).or_insert(0) += 1;
                }
            }
            Order::BuyTile {
                city: buy_city,
                tile,
            } => {
                if !own_cities.contains(&buy_city) || bought.contains(&buy_city) {
                    continue;
                }
                let Some(detail) = view_cities.get(&buy_city).and_then(|c| c.detail.as_ref())
                else {
                    continue;
                };
                if detail.buy_tile_blocker.is_some() {
                    continue;
                }
                let Some(bt) = detail.buyable_tiles.iter().find(|t| t.tile == tile) else {
                    continue;
                };
                if gold < bt.price {
                    continue;
                }
                gold -= bt.price;
                bought.insert(buy_city);
            }
            _ => {}
        }
    }

    // Phase 2 rebases resolve in deterministic aircraft-id order BEFORE ordinary city production:
    // a size-2 razing city completing a Settler still accepts an incoming rebase in Phase 2.
    let doomed_before_prod: BTreeSet<CityId> = razing
        .iter()
        .copied()
        .filter(|c| city_pop.get(c).copied().unwrap_or(0) <= 1)
        .collect();
    for (plane, (to, _)) in first_rebase {
        let Some(&(from, kind)) = plane_city.get(&plane) else {
            continue;
        };
        let used = plane_city.values().filter(|&&(c, _)| c == to).count()
            + purchased_hangar.get(&to).copied().unwrap_or(0);
        if own_cities.contains(&to) && to != from && !doomed_before_prod.contains(&to) && used < cap
        {
            plane_city.insert(plane, (to, kind));
        }
    }

    // Account for ordinary population-consuming production (e.g. a Settler) completing this turn
    // before `process_razing`, respecting queued `SetProduction` / `SetProductionQueue` orders
    // and Settler cost escalation from live Settlers + cities (plus faction modifiers such as
    // Sparta's +50% non-military premium and the first-Settler discount).
    let me_player = view.players.iter().find(|p| p.id == view.me);
    let tomb_now = me_player.is_some_and(|p| p.tomb_work);
    let mut tomb_after = tomb_now;
    if let Some(tomb_view) = view.actions.tomb.as_ref() {
        for order in &prospective {
            if let Order::Action {
                action: crate::orders::Action::Tomb { build },
            } = order
                && *build != tomb_after
                && (*build == tomb_now || tomb_view.blocker.is_none())
            {
                tomb_after = *build;
            }
        }
    }
    let live_settlers_start = view
        .units
        .iter()
        .filter(|u| u.owner == view.me && u.kind == UnitKind::Settler)
        .count();
    let settler_cost_for = |extra_settlers: i32| -> i32 {
        let faction = me_player.map_or(Faction::Rome, |p| p.faction);
        let scale = (view_cities.len() + live_settlers_start)
            .saturating_add(extra_settlers.max(0) as usize)
            .saturating_sub(1) as i32;
        economy::settler_production_cost_for(
            &view.rule_experiments,
            faction,
            known_techs.contains(&TechId::MilitaryScience),
            scale,
        )
    };
    let mut extra_settlers = settlers_bought;
    for (&cid, c) in &view_cities {
        let Some(detail) = &c.detail else {
            continue;
        };
        if detail.resistance > 0 || c.occupation_lock.is_some() {
            continue;
        }
        let mut producing = detail.producing;
        for order in &prospective {
            match order {
                Order::SetProduction { city: id, item } if *id == cid => {
                    producing = Some(*item);
                }
                Order::SetProductionQueue { city: id, queue } if *id == cid => {
                    producing = queue.first().copied();
                }
                _ => {}
            }
        }
        if let Some(item) = producing
            && let Some(opt) = detail
                .options
                .iter()
                .find(|o| o.item == item && o.consumes_population)
        {
            let is_settler = item
                == ProductionItem::Unit {
                    unit: UnitKind::Settler,
                };
            let opt_production = if tomb_after == tomb_now {
                opt.yields.total.production
            } else if tomb_after {
                0
            } else {
                // Reversing the Royal Tomb's negative production source restores this turn's
                // production (`economy::city_yields`).
                let taken = opt
                    .yields
                    .sources
                    .iter()
                    .find(|s| s.label == "The Royal Tomb: this city works on it")
                    .map_or(0, |s| s.yields.production);
                opt.yields.total.production.saturating_sub(taken)
            };
            let completes = if tomb_after == tomb_now && !(is_settler && extra_settlers > 0) {
                opt.turns == 1
            } else if opt.resource_blocker.is_some() {
                false
            } else {
                let cost = if is_settler && extra_settlers > 0 {
                    settler_cost_for(extra_settlers)
                } else {
                    opt.cost
                };
                opt.production_stored.saturating_add(opt_production) >= cost
            };
            if completes
                && let Some(p) = city_pop.get_mut(&cid)
                && *p >= data::SETTLER_MIN_POP
            {
                *p -= 1;
                if is_settler {
                    extra_settlers += 1;
                }
            }
        }
    }

    if !razing.contains(&city) || city_pop.get(&city).copied().unwrap_or(0) > 1 {
        return Vec::new();
    }

    let mut lost: Vec<UnitId> = plane_city
        .iter()
        .filter_map(|(&id, &(c, _))| (c == city).then_some(id))
        .collect();
    lost.sort();
    lost
}

/// One empire's bid in a same-turn contest for a tile: its buying city and its place in the
/// line of succession (`TileBid::rank`, lower wins).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TileBid {
    pub player: PlayerId,
    pub city: CityId,
    /// Whether the order could buy the tile at the start of the phase. A bid that could not
    /// (not its city, not enough Gold, out of reach) ranks after every bid that could.
    valid: bool,
    distance: i32,
    population: i32,
    founded_turn: u32,
    price: i32,
    /// Place in the seeded draw, the very last resort.
    draw: usize,
}

impl TileBid {
    /// The line of succession: a valid bid first, then the closer city, the larger, the older,
    /// the higher price, and only then the draw.
    fn rank(&self) -> (bool, i32, i32, u32, i32, usize) {
        (
            !self.valid,
            self.distance,
            -self.population,
            self.founded_turn,
            -self.price,
            self.draw,
        )
    }

    /// The first rule on which `self` beats `loser`.
    fn beats_by(&self, loser: &TileBid) -> TileContestRule {
        if self.distance != loser.distance {
            TileContestRule::Closer
        } else if self.population != loser.population {
            TileContestRule::Larger
        } else if self.founded_turn != loser.founded_turn {
            TileContestRule::Older
        } else if self.price != loser.price {
            TileContestRule::PaidMore
        } else {
            TileContestRule::Draw
        }
    }
}

/// A losing tile buy set aside by [`defer_contested_tile_buys`]: its empire, its order, and every
/// bid on that tile in ranked order.
pub(crate) type DeferredTileBuy = (PlayerId, Order, Vec<TileBid>);

/// Orders split by [`defer_contested_tile_buys`]: each empire's kept list, then the deferred
/// losing tile buys in ranked order.
pub(crate) type ContestedTileBuys = (BTreeMap<PlayerId, Vec<Order>>, Vec<DeferredTileBuy>);

/// City orders are applied one empire at a time, so without this the lower id would win every
/// tile two empires buy in the same turn. For each tile that several empires order `BuyTile` on,
/// a line of succession picks the order they are tried in (rules 103; before, a seeded draw): the
/// buying city closest to the tile, then the larger city, then the older (earlier founding turn),
/// then the higher price; a seeded draw (`purpose::TILE_CONTEST`) settles only a bid equal on all
/// four. A bid that could not buy the tile anyway ranks last. Every city's order on the tile is a
/// bid of its own, so a second city of either empire ranks by its own distance and size. The top
/// bid keeps its place; every other order on that tile is taken out of its list and returned to
/// be tried after every empire's city orders, in ranked order (`settle_deferred_tile_buy`), so
/// if the top bid fails, the next-ranked bid gets the tile. None when nothing is contested.
pub(crate) fn defer_contested_tile_buys(
    state: &GameState,
    orders: &BTreeMap<PlayerId, &[Order]>,
) -> Option<ContestedTileBuys> {
    // Every city's order on a tile is a bid; the tile is contested when several empires bid.
    let mut bids: BTreeMap<Hex, Vec<(PlayerId, usize, CityId)>> = BTreeMap::new();
    for (p, os) in orders {
        for (i, order) in os.iter().enumerate() {
            if let Order::BuyTile { tile, city } = order {
                let tile_bids = bids.entry(*tile).or_default();
                if !tile_bids.iter().any(|(q, _, c)| q == p && c == city) {
                    tile_bids.push((*p, i, *city));
                }
            }
        }
    }
    let mut removed: BTreeSet<(PlayerId, usize)> = BTreeSet::new();
    let mut deferred = Vec::new();
    for (tile, tile_bids) in bids.iter() {
        let players: Vec<PlayerId> = tile_bids
            .iter()
            .map(|(p, _, _)| *p)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        if players.len() < 2 {
            continue;
        }
        let drawn = rng::seeded_order(
            state.dice_seed(),
            &[
                u64::from(state.turn),
                rng::purpose::TILE_CONTEST,
                tile.q as u64,
                tile.r as u64,
            ],
            &players,
        );
        let mut ranked: Vec<(TileBid, usize)> = tile_bids
            .iter()
            .map(|&(player, i, city)| {
                let draw = drawn.iter().position(|q| *q == player).expect("drawn");
                let c = state.cities.get(&city).filter(|c| c.owner == player);
                let bid = TileBid {
                    player,
                    city,
                    valid: c.is_some_and(|c| buy_tile_blocker(state, c, *tile).is_none()),
                    distance: c.map_or(i32::MAX, |c| c.pos.distance(*tile)),
                    population: c.map_or(0, |c| c.population),
                    founded_turn: c.map_or(u32::MAX, |c| c.founded_turn),
                    price: c.map_or(0, |c| tile_price(c, *tile)),
                    draw,
                };
                (bid, i)
            })
            .collect();
        ranked.sort_by_key(|(bid, i)| (bid.rank(), *i));
        let line: Vec<TileBid> = ranked.iter().map(|(bid, _)| *bid).collect();
        for (bid, _) in &ranked[1..] {
            // Every order this city gave on the tile waits (a repeat order fails as usual).
            for (i, order) in orders[&bid.player].iter().enumerate() {
                if matches!(order, Order::BuyTile { tile: t, city } if t == tile && *city == bid.city)
                    && removed.insert((bid.player, i))
                {
                    deferred.push((bid.player, order.clone(), line.clone()));
                }
            }
        }
    }
    if deferred.is_empty() {
        return None;
    }
    let kept = orders
        .iter()
        .map(|(p, os)| {
            let list = os
                .iter()
                .enumerate()
                .filter(|(i, _)| !removed.contains(&(*p, *i)))
                .map(|(_, o)| o.clone())
                .collect();
            (*p, list)
        })
        .collect();
    Some((kept, deferred))
}

/// Try a tile buy set aside by [`defer_contested_tile_buys`]. If a higher-ranked bidder's city
/// bought the tile, the loser gets `Event::TileBuyLost` naming the deciding rule and spends no
/// Gold; otherwise (every higher bid failed) the order is applied the ordinary way.
pub(crate) fn settle_deferred_tile_buy(
    state: &mut GameState,
    (player, order, ranked): DeferredTileBuy,
    evacuated: &mut BTreeSet<(PlayerId, UnitId)>,
    events: &mut Vec<Event>,
) {
    if let Order::BuyTile { city, tile } = order {
        let holder = state.map.get(tile).and_then(|t| t.city);
        let winner = ranked.iter().find(|b| Some(b.city) == holder);
        let loser = ranked.iter().find(|b| b.player == player && b.city == city);
        if let (Some(winner), Some(loser)) = (winner, loser)
            && winner.player != player
            && loser.valid
        {
            events.push(Event::TileBuyLost {
                city,
                owner: player,
                tile,
                winner: winner.player,
                winner_city: winner.city,
                rule: winner.beats_by(loser),
            });
            return;
        }
    }
    apply_city_orders_with_evacuations(
        state,
        player,
        std::slice::from_ref(&order),
        evacuated,
        events,
    );
}

/// Apply a player's SetProduction, SetResearch and BuyItem orders in list order
/// (other orders are ignored). Invalid orders are skipped and reported as `OrderFailed`.
/// Runs before movement.
pub fn apply_city_orders(
    state: &mut GameState,
    player: PlayerId,
    orders: &[Order],
    events: &mut Vec<Event>,
) {
    apply_city_orders_with_evacuations(state, player, orders, &mut BTreeSet::new(), events);
}

pub(crate) fn apply_city_orders_with_evacuations(
    state: &mut GameState,
    player: PlayerId,
    orders: &[Order],
    _evacuated: &mut BTreeSet<(PlayerId, UnitId)>,
    events: &mut Vec<Event>,
) {
    let mut bought = BTreeSet::new();
    for order in orders {
        match check_order(state, player, order, &bought) {
            Ok(()) => {
                apply_order(state, player, order, &mut bought, events);
            }
            Err(reason) => events.push(Event::OrderFailed { player, reason }),
        }
    }
}

/// Summary of gradual raze ticks resolved this turn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RazeOutcome {
    /// At least one razing city lost population (possibly shrinking territory and releasing resources).
    pub ticked: bool,
    /// At least one razing city reached 0 population and was destroyed.
    pub destroyed: bool,
}

/// Resolve one gradual raze tick for every city with `razing == true` that is still held by a
/// non-founder owner after combat and ownership changes. Each active city loses 1 population and
/// pays `data::RAZE_GOLD_PER_POP` (10 Gold; 0 for no-Gold empires). A city reaching 0 population
/// is destroyed (losing any remaining based aircraft and releasing all tiles and improvements).
pub(crate) fn process_razing(state: &mut GameState, events: &mut Vec<Event>) -> RazeOutcome {
    let mut outcome = RazeOutcome::default();
    let ids: Vec<CityId> = state
        .cities
        .values()
        .filter(|c| c.razing)
        .map(|c| c.id)
        .collect();
    for city in ids {
        let Some(c) = state.cities.get(&city) else {
            continue;
        };
        let owner = c.owner;
        if c.founder == owner
            || c.original_capital
            || c.resistance >= data::CAPTURE_RESISTANCE_TURNS
        {
            if let Some(c) = state.cities.get_mut(&city) {
                c.razing = false;
            }
            continue;
        }
        outcome.ticked = true;
        let from = former_owner(state, c);
        let at = c.pos;
        let original_capital = c.original_capital;
        let gold = if data::no_gold_rules(
            state.setup.rule_experiments.faction_rules_off,
            state.player(owner).faction,
        ) {
            0
        } else {
            data::RAZE_GOLD_PER_POP
        };
        state.player_mut(owner).gold =
            crate::validation::credit_gold(state.player(owner).gold, gold);
        let pop_after = {
            let c = state.cities.get_mut(&city).expect("city exists");
            c.population -= 1;
            c.population
        };
        if pop_after <= 0 {
            outcome.destroyed = true;
            super::air::lose_city_aircraft(state, city, events);
            state.cities.remove(&city);
            for t in state.map.tiles.iter_mut().filter(|t| t.city == Some(city)) {
                t.city = None;
                t.owner = None;
                t.improved = false;
                t.terrain_improvement = None;
                t.pillaged = false;
                t.landmark = None;
            }
            events.push(Event::CityRazed {
                city,
                from,
                by: owner,
                at,
                original_capital,
                sack_gold: (gold > 0).then_some(gold),
                camp: None,
                ordered: true,
                bombed: false,
                prize: false,
                walled: false,
            });
        } else {
            shrink_territory(state, city, events);
            events.push(Event::CityRazeTick {
                city,
                owner,
                from,
                at,
                population_left: pop_after,
                gold,
            });
        }
    }
    outcome
}

pub use super::city_names::city_names;

/// The owner's next city name: the first name on the faction's list that no city in the game uses,
/// so the capital takes the historic capital (Rome, Athens, ...) unless another empire of the same
/// faction already holds it. A list that runs out goes on to "New <name>", then "<Faction> Colony N".
pub fn next_city_name(state: &GameState, owner: PlayerId) -> String {
    let faction = state.player(owner).faction;
    let names = city_names(faction);
    let used: BTreeSet<&str> = state.cities.values().map(|c| c.name.as_str()).collect();
    if let Some(name) = names.iter().find(|name| !used.contains(**name)) {
        return name.to_string();
    }
    if let Some(name) = names
        .iter()
        .map(|name| format!("New {name}"))
        .find(|name| !used.contains(name.as_str()))
    {
        return name;
    }
    let mut n = state.cities.values().filter(|c| c.founder == owner).count() + 1;
    loop {
        let name = format!("{} Colony {n}", data::faction_name(faction));
        if !used.contains(name.as_str()) {
            return name;
        }
        n += 1;
    }
}

/// Mirrors the city admission check in `player_view`.
fn city_known_to(state: &GameState, viewer: PlayerId, pos: Hex, visible: &BitSet) -> bool {
    let Some(i) = state.map.index(pos) else {
        return false;
    };
    let player = state.player(viewer);
    player.explored.get(i)
        || player.tile_memory.get(i).is_some_and(Option::is_some)
        || visible.get(i)
}

/// Check founder eligibility without changing state, before simultaneous conflicts are resolved.
pub(crate) fn check_found_city(state: &GameState, settler: UnitId) -> Result<(), String> {
    let unit = state
        .units
        .get(&settler)
        .ok_or_else(|| "No such unit of yours".to_string())?;
    let roman = state.player(unit.owner).faction == Faction::Rome
        && !state
            .setup
            .rule_experiments
            .rule_off(crate::experiments::FactionRule::RomeVeteranCities)
        && data::unit_class(unit.kind) == Some(UnitClass::Melee);
    if unit.kind != UnitKind::Settler && !roman {
        return Err(format!(
            "{}, not {}",
            if state.player(unit.owner).faction == Faction::Rome {
                "Only Settlers or Roman melee veterans found cities"
            } else {
                "Only Settlers found cities"
            },
            unit_name(unit.kind)
        ));
    }
    if roman && unit.kind != UnitKind::Settler {
        if crate::rules::promotion::level_for(Faction::Rome, unit.xp) == 0 {
            return Err("Roman founder needs at least one promotion".into());
        }
        if unit.hp < data::UNIT_HP {
            return Err(format!(
                "Roman founder needs full health ({} of {})",
                unit.hp,
                data::UNIT_HP
            ));
        }
    }
    let (owner, pos) = (unit.owner, unit.pos);
    let tile = state
        .map
        .get(pos)
        .ok_or_else(|| "The settler is off the map".to_string())?;
    if tile.wonder.is_none()
        && crate::settlement::legal_site(
            owner,
            state
                .setup
                .rule_experiments
                .min_city_gap(state.player(owner).faction),
            tile.terrain,
            tile.owner,
            pos,
            state.cities.values().map(|c| c.pos),
        )
    {
        return Ok(());
    }
    // Diagnostics only; the shared predicate above is the sole acceptance path.
    if let Some(wonder) = tile.wonder {
        return Err(format!("Cannot found a city on {}", wonder.name()));
    }
    if !tile.terrain.is_land() || tile.terrain.move_cost().is_none() {
        return Err(format!("Cannot found a city on {:?}", tile.terrain));
    }
    if let Some(o) = tile.owner
        && o != owner
    {
        return Err(format!(
            "This tile belongs to {}",
            state.player(o).name.clone()
        ));
    }
    let gap = state
        .setup
        .rule_experiments
        .min_city_gap(state.player(owner).faction);
    let near: Vec<&City> = state
        .cities
        .values()
        .filter(|c| c.pos.distance(pos) <= gap)
        .collect();
    if !near.is_empty() {
        let visible = visibility::visible_tiles(state, state.team_of(owner));
        if let Some(near) = near
            .iter()
            .filter(|c| city_known_to(state, owner, c.pos, &visible))
            .min_by_key(|c| (c.pos.distance(pos), c.id))
        {
            let d = near.pos.distance(pos);
            return Err(format!(
                "Too close to {} ({d} {} away): cities must be at least {} tiles apart",
                near.name,
                if d == 1 { "tile" } else { "tiles" },
                gap + 1,
            ));
        }
        return Err(format!(
            "Too close to another city: cities must be at least {} tiles apart",
            gap + 1,
        ));
    }

    Err("Cannot found a city here".into())
}

/// Found a city with this unit if legal (consumes the unit). The first city is the capital.
pub fn found_city(
    state: &mut GameState,
    settler: UnitId,
    events: &mut Vec<Event>,
) -> Result<CityId, String> {
    check_found_city(state, settler)?;
    let unit = &state.units[&settler];
    let (owner, pos) = (unit.owner, unit.pos);
    let military_founder = unit.kind != UnitKind::Settler;
    let legionary = military_founder
        && unit.kind == UnitKind::Phalangite
        && !state
            .setup
            .rule_experiments
            .rule_off(crate::experiments::FactionRule::RomeLegionary);
    let colonia = military_founder && crate::goals::founds_colonia(state, unit);
    state.units.remove(&settler);
    let id = found_city_at(state, owner, pos, military_founder, legionary, events);
    if colonia {
        // Scoring reports it this turn end (`scoring::check_held_goal`), publicly.
        state.player_mut(owner).colonia_city = Some(id);
    }
    Ok(id)
}

/// The shared founding effects for an ordered founder and a map-generated starting capital.
pub(crate) fn found_city_at(
    state: &mut GameState,
    owner: PlayerId,
    pos: Hex,
    military_founder: bool,
    legionary: bool,
    events: &mut Vec<Event>,
) -> CityId {
    let name = next_city_name(state, owner);
    let is_capital = state.capital_of(owner).is_none();
    let original_capital = is_capital
        && !state.cities.values().any(|c| c.founder == owner)
        && !state.history.chronicle.iter().any(|entry| {
            matches!(entry,
            crate::history::Chronicle::Founded { player, .. } if *player == owner)
        });
    let id = state.alloc_city_id();
    state.cities.insert(
        id,
        City {
            last_attacked_turn: None,
            walls_damage: 0,
            id,
            owner,
            founder: owner,
            name: name.clone(),
            pos,
            population: if legionary { 2 } else { 1 },
            food_stored: 0,
            production_stored: 0,
            producing: None,
            bought: None,
            production_queue: Vec::new(),
            build_automation: None,
            last_auto_pick: None,
            auto_queued: None,
            production_banked: Vec::new(),
            production_queue_notified: Default::default(),
            wonder_lost: None,
            last_purchase_turn: None,
            buildings: KindSet::new(),
            walls_level: 0,
            walls_upgrades: 0,
            hp: CITY_HP,
            tiles_claimed: 0,
            grown_tiles: Vec::new(),
            is_capital,
            original_capital,
            greece_captive_paid: BTreeSet::new(),
            occupied_from: None,
            walls_breached_by: None,
            founded_turn: state.turn,
            resistance: 0,
            razing: false,
        },
    );
    // The centre is always the new city's (it may have been another own city's grown tile);
    // ring 1 takes only unowned tiles.
    if let Some(previous) = state.map.get(pos).and_then(|t| t.city)
        && let Some(other) = state.cities.get_mut(&previous)
        && other.grown_tiles.contains(&pos)
    {
        other.grown_tiles.retain(|h| *h != pos);
        other.tiles_claimed = (other.tiles_claimed - 1).max(0);
    }
    for h in pos.within(1) {
        if let Some(t) = state.map.get_mut(h)
            && (h == pos || t.owner.is_none())
        {
            t.owner = Some(owner);
            t.city = Some(id);
            // A city on an improved tile replaces the improvement.
            if h == pos {
                t.improved = false;
                t.terrain_improvement = None;
                t.pillaged = false;
            }
        }
    }
    events.push(Event::CityFounded {
        city: id,
        owner,
        name,
        at: pos,
        veteran: military_founder,
    });
    if legionary {
        settle_territory(state, id, events);
    }
    if state.player(owner).techs.contains(&TechId::CodeOfLaws) {
        claim_code_of_laws_tile(state, id, events);
    }
    id
}

/// Where a newly completed unit appears: the city tile, else the first free adjacent passable
/// tile in hex order. A tile is free when it holds no enemy city, no unit of another team and no
/// unit of the same class (military / civilian) as the new one.
pub fn spawn_tile(state: &GameState, owner: PlayerId, center: Hex, kind: UnitKind) -> Option<Hex> {
    // Aircraft never stand on a tile: they need room in the city's hangar (`rules::air`).
    if data::is_aircraft(kind) {
        return state
            .city_at(center)
            .filter(|c| super::air::hangar_blocker(state, c.id).is_none())
            .map(|_| center);
    }
    if can_spawn_at(state, owner, center, kind) {
        return Some(center);
    }
    spawn_neighbour_tile(state, owner, center, kind)
}

/// Ruin gifts always step out beside the finder, even when the finder is a civilian.
pub fn spawn_neighbour_tile(
    state: &GameState,
    owner: PlayerId,
    center: Hex,
    kind: UnitKind,
) -> Option<Hex> {
    let mut adjacent = center.neighbors().to_vec();
    adjacent.sort();
    adjacent
        .into_iter()
        .find(|h| can_spawn_at(state, owner, *h, kind))
}

fn can_spawn_at(state: &GameState, owner: PlayerId, at: Hex, kind: UnitKind) -> bool {
    let military = data::unit_stats(kind).military;
    state.map.move_cost(at).is_some()
        && state.passage_allowed(owner, kind, state.map.get(at).and_then(|t| t.owner))
        && state
            .city_at(at)
            .is_none_or(|c| state.same_team(c.owner, owner))
        && state.units_at(at).all(|u| {
            state.same_team(u.owner, owner) && data::unit_stats(u.kind).military != military
        })
}

/// Growth, starvation, production (spawning units), gold income and upkeep, city healing.
/// City yields are taken from the start of the phase; upkeep includes newly produced units.
/// A city in resistance produces nothing; its counter ticks down at the end of
/// `process_borders`.
pub fn process_cities(state: &mut GameState, events: &mut Vec<Event>) {
    process_cities_recorded(state, events);
}

/// `process_cities`, returning the Production each empire's cities made this turn (from the same
/// yield snapshot the cities spend; a city in resistance makes none) for `history::record`.
pub(crate) fn process_cities_recorded(
    state: &mut GameState,
    events: &mut Vec<Event>,
) -> BTreeMap<PlayerId, i32> {
    crate::diplomacy::cancel_lapsed_gpt_deals(state);
    let wonders = economy::map_wonders(state);
    let mut denials_by_player: BTreeMap<PlayerId, Vec<Hex>> = BTreeMap::new();
    let yields: BTreeMap<CityId, Yields> = state
        .cities
        .values()
        .map(|c| {
            let denials = denials_by_player
                .entry(c.owner)
                .or_insert_with(|| economy::denial_sources(state, c.owner));
            (
                c.id,
                economy::city_totals_with_wonders_and_denials(state, c, &wonders, denials),
            )
        })
        .collect();
    let incomes: Vec<(PlayerId, PlayerIncome)> = state
        .players
        .iter()
        .filter(|p| p.alive)
        .map(|p| {
            (
                p.id,
                economy::base_player_income_with_yields(state, p.id, &yields),
            )
        })
        .collect();
    let mut production: BTreeMap<PlayerId, i32> = BTreeMap::new();
    for (id, y) in &yields {
        let c = &state.cities[id];
        if c.resistance == 0 {
            let total = production.entry(c.owner).or_default();
            *total = total.saturating_add(y.production.max(0));
        }
    }

    for id in &wonder_race_order(state, &yields) {
        let y = &yields[id];
        if state.cities[id].resistance > 0 {
            continue;
        }
        // All cities use the same pre-growth yield snapshot. Egypt diverts only this turn's
        // positive surplus, so stored Food cannot buy a building and deficits still starve.
        let egypt = state.cities[id]
            .producing
            .is_some_and(|item| egypt_building(state, &state.cities[id], item));
        let gate_open = state.cities[id].producing.is_some_and(|item| {
            !egypt || economy::production_blocker(state, &state.cities[id], item, false).is_none()
        });
        let surplus = (y.food - FOOD_PER_POP * state.cities[id].population).max(0);
        let mut grew = false;
        if state.cities[id].razing {
            // Voluntary razing pauses growth (no Food stored or population gained while active).
        } else if egypt && gate_open && y.food < FOOD_PER_POP * state.cities[id].population {
            // Deficits still consume reserves and starve, but never grow a city on a
            // construction turn even if its old Food reserve passed a threshold.
            let c = state.cities.get_mut(id).expect("city exists");
            let balance = c
                .food_stored
                .saturating_add(y.food - FOOD_PER_POP * c.population);
            c.food_stored = balance.max(0);
            if balance < 0 && c.population > 1 {
                c.population -= 1;
                events.push(Event::CityStarved {
                    city: *id,
                    owner: c.owner,
                    population: c.population,
                });
            }
        } else if !egypt || !gate_open {
            // An Inca Tribute in Food takes the city's surplus instead of growth: while it runs
            // a city with a surplus neither stores Food nor grows, even with Food banked above
            // its threshold; a city short of Food still eats into its store and can starve.
            let owner = state.cities[id].owner;
            if let Some(t) = state.player_mut(owner).food_tribute.as_mut() {
                // Never grows while it runs, at any surplus: the surplus is paid, the store
                // stays put, and a deficit still eats the store and can starve the city.
                t.paid = t.paid.saturating_add(surplus as u32);
                let c = state.cities.get_mut(id).expect("city exists");
                events.extend(grow_city(c, y.food - surplus, i32::MAX));
            } else {
                grew = grow(state, *id, y.food, events);
            }
        }
        // Occupation lock: a frozen city's Production is lost, not banked.
        if super::occupation::city_freeze(state, &state.cities[id]).is_none()
            && (!egypt || (gate_open && surplus > 0))
        {
            produce(
                state,
                *id,
                if egypt {
                    surplus.saturating_mul(2)
                } else {
                    y.production
                },
                events,
            );
        }
        // Natural food-driven growth completes Egypt's Grow project when items wait behind it.
        // Running this after `produce` ensures the next item never uses the Grow turn's yield
        // snapshot or completes on the transition turn.
        if grew
            && state.cities[id].producing
                == Some(ProductionItem::Project {
                    project: IndustryProject::Grow,
                })
            && !state.cities[id].production_queue.is_empty()
        {
            prune_stale_banks(state, *id);
            let c = state.cities.get_mut(id).expect("city exists");
            c.producing = None;
            c.bought = None;
            advance_queue(state, *id, events);
        }
    }

    // A Food Tribute scores once this turn's surplus has paid it.
    let paying: Vec<PlayerId> = state
        .players
        .iter()
        .filter(|p| p.alive && p.food_tribute.is_some())
        .map(|p| p.id)
        .collect();
    for p in paying {
        crate::objectives::finish_food_tribute(state, p, events);
    }

    // Power is recorded after everyone has paid, so no empire's bill depends on turn order.
    let powers: Vec<(PlayerId, i32)> = incomes
        .iter()
        .map(|(p, income)| {
            let y = income.cities;
            (
                *p,
                y.food
                    .saturating_add(y.production)
                    .saturating_add(y.gold)
                    .saturating_add(y.science),
            )
        })
        .collect();
    // Compute pre-GPT net Gold per player (including newly produced units' upkeep), then resolve
    // active GPT transfers from each payer's available funds before applying `pay_gold`. That way:
    // - An insolvent payer transfers only what it can cover (zero Gold minted from nothing).
    // - A recipient receives incoming GPT before bankruptcy/disbanding is checked, matching
    //   `economy::player_income` and the bankruptcy forecast.
    let pre_gpt_nets: BTreeMap<PlayerId, i64> = incomes
        .iter()
        .map(|(p, income)| {
            let new_upkeep = i64::from(economy::upkeep(state, *p)) - i64::from(income.upkeep);
            (*p, i64::from(income.gold.total) - new_upkeep)
        })
        .collect();
    let transfers = economy::effective_gpt_transfers(state, |payer| {
        i64::from(state.player(payer).gold) + pre_gpt_nets.get(&payer).copied().unwrap_or(0)
    });
    let mut gpt_net: BTreeMap<PlayerId, i64> = BTreeMap::new();
    if let Some(d) = state.diplomacy.as_mut() {
        for (deal, paid) in d.gpt_deals.iter_mut().zip(transfers) {
            if paid > 0 {
                *gpt_net.entry(deal.from).or_default() -= i64::from(paid);
                *gpt_net.entry(deal.to).or_default() += i64::from(paid);
            }
            deal.turns_left = deal.turns_left.saturating_sub(1);
        }
        d.gpt_deals.retain(|deal| deal.turns_left > 0);
    }
    for (p, income) in incomes {
        let base_net = pre_gpt_nets.get(&p).copied().unwrap_or(0);
        let deal_net = gpt_net.get(&p).copied().unwrap_or(0);
        pay_gold(state, p, base_net + deal_net, events);
        let history_turns = crate::data::SCIENCE_HISTORY_TURNS;
        let history = &mut state.player_mut(p).science_history;
        history.push(income.science.total.clamp(0, crate::validation::MAX_STORED));
        let excess = history.len().saturating_sub(history_turns);
        history.drain(..excess);
    }
    let window = usize::from(crate::experiments::POWER_WINDOW_TURNS);
    // Power remains public for AI economic threat estimates and optional decadence.
    for (p, total) in powers {
        let history = &mut state.player_mut(p).power_history;
        history.push(total.clamp(0, crate::validation::MAX_STORED));
        let excess = history.len().saturating_sub(window);
        history.drain(..excess);
    }
    crate::scoring::refresh_decadence(state);

    heal_cities(state);
    scale_walls_to_era(state);
    repair_walls(state);
    constantinople_walls_turn(state);
    production
}

/// The base Walls level for `owner`'s current era (Ancient I .. Future IX).
pub fn era_walls_level(state: &GameState, owner: PlayerId) -> u8 {
    (state.era_of(owner) + 1).min(data::MAX_WALL_TIER)
}

/// Sync standing regular Walls to the owner's current era level (rules 108, #1010).
/// - When the tier rises (era advance or transfer to a more advanced owner), a full bar stays full
///   and a damaged bar keeps its current remaining HP (newly added max HP arrives as damage), so an
///   era advance never repairs damaged Walls mid-siege.
/// - When the tier drops (e.g., a city bought by a less advanced owner), the Walls bar scales down
///   to the new owner's era tier; a full bar stays full and a damaged bar is clamped to stay intact
///   (`walls_damage <= new_max_hp - 1`).
pub(crate) fn scale_walls_to_era(state: &mut GameState) -> bool {
    let mut changed = false;
    let ids: Vec<CityId> = state
        .cities
        .values()
        .filter(|c| !c.has_constantinople_walls() && c.wall_tier() > 0)
        .map(|c| c.id)
        .collect();
    for id in ids {
        let owner = state.cities[&id].owner;
        let level = era_walls_level(state, owner);
        let c = state.cities.get_mut(&id).expect("city exists");
        if c.wall_tier() != level {
            changed = true;
            let before = c.walls_max_hp();
            c.walls_level = level;
            c.buildings.remove(&BuildingKind::Castle);
            c.buildings.remove(&BuildingKind::StarFort);
            let after = c.walls_max_hp();
            if c.walls_damage > 0 {
                if after > before {
                    c.walls_damage += after - before;
                } else {
                    c.walls_damage = c.walls_damage.min(after.saturating_sub(1));
                }
            }
        }
    }
    changed
}

/// Whether standing regular Walls in `c` have gone enough quiet turns without a hit to repair
/// passively this turn (`City::last_attacked_turn`, set by any attack that damages the city's
/// Walls or HP).
pub fn walls_repair_quiet(state: &GameState, c: &City) -> bool {
    c.last_attacked_turn
        .is_none_or(|t| t + crate::combat::WALLS_QUIET_TURNS <= state.turn)
}

/// Passive repair for damaged standing regular Walls at the end of each turn (rules 105, #863):
/// once the city has gone `WALLS_QUIET_TURNS` (5) turns without a hit (`walls_repair_quiet`) and
/// no at-war military unit stands adjacent (`heal_blocked_by_adjacent_enemy`), standing Walls
/// (`wall_tier() > 0 && walls_damage > 0`) regain `WALLS_REPAIR_PER_TURN` (20) HP, capped at full
/// wall HP. Breached regular Walls (`wall_tier() == 0`) never rebuild passively; Walls of
/// Constantinople use [`constantinople_walls_turn`].
fn repair_walls(state: &mut GameState) {
    let ids: Vec<CityId> = state
        .cities
        .values()
        .filter(|c| {
            !c.has_constantinople_walls()
                && c.wall_tier() > 0
                && c.walls_damage > 0
                && walls_repair_quiet(state, c)
                && !heal_blocked_by_adjacent_enemy(state, c)
        })
        .map(|c| c.id)
        .collect();
    for id in ids {
        let c = state.cities.get_mut(&id).expect("city exists");
        c.walls_damage = (c.walls_damage - crate::combat::WALLS_REPAIR_PER_TURN).max(0);
    }
}

/// The Walls level the Walls of Constantinople keep for `owner`: its era's level (Ancient I ..
/// Future IX).
pub fn constantinople_walls_level(state: &GameState, owner: PlayerId) -> u8 {
    era_walls_level(state, owner)
}

/// Whether the Walls of Constantinople in `c` recover this turn: the city was not hit this turn
/// or in the `CONSTANTINOPLE_WALLS_QUIET_TURNS - 1` turns before it (`City::last_attacked_turn`,
/// set by any attack that damages its Walls or HP: a shot, a melee attack or an air strike).
pub fn constantinople_walls_quiet(state: &GameState, c: &City) -> bool {
    c.last_attacked_turn
        .is_none_or(|t| t + crate::combat::CONSTANTINOPLE_WALLS_QUIET_TURNS <= state.turn)
}

/// The Walls of Constantinople at the end of each turn (rules 81, #487; quiet wait raised to 5 in
/// rules 105, #863), after city healing:
/// - **Era:** standing Walls rise to the owner's era level (`constantinople_walls_level`). A full
///   bar stays full; a damaged one keeps its current strength (the new levels arrive as damage),
///   so an era change never repairs it.
/// - **Recovery:** once the city has gone `CONSTANTINOPLE_WALLS_QUIET_TURNS` turns without a hit
///   (`constantinople_walls_quiet`), the bar regains `CONSTANTINOPLE_WALLS_RECOVERY_PERCENT` of
///   its full size each turn. Breached Walls (knocked down, level 0) rise again at the era's level
///   holding that much.
fn constantinople_walls_turn(state: &mut GameState) {
    use crate::combat::CONSTANTINOPLE_WALLS_RECOVERY_PERCENT as RECOVERY;
    let ids: Vec<CityId> = state
        .cities
        .values()
        .filter(|c| c.has_constantinople_walls())
        .map(|c| c.id)
        .collect();
    for id in ids {
        let c = &state.cities[&id];
        let level = constantinople_walls_level(state, c.owner);
        let quiet = constantinople_walls_quiet(state, c);
        let c = state.cities.get_mut(&id).expect("city exists");
        if c.wall_tier() == 0 {
            if quiet {
                economy::install_building(c, BuildingKind::Walls);
                c.walls_level = level;
                let max = c.walls_max_hp();
                c.walls_damage = max - max * RECOVERY / 100;
                c.walls_breached_by = None;
            }
            continue;
        }
        if c.wall_tier() < level {
            let before = c.walls_max_hp();
            c.walls_level = level;
            c.buildings.remove(&BuildingKind::Castle);
            c.buildings.remove(&BuildingKind::StarFort);
            if c.walls_damage > 0 {
                c.walls_damage += c.walls_max_hp() - before;
            }
        }
        if quiet && c.walls_damage > 0 {
            let max = c.walls_max_hp();
            c.walls_damage = (c.walls_damage - max * RECOVERY / 100).max(0);
        }
    }
}

/// The order cities produce in this phase: by city id, except that cities about to finish the
/// same world wonder this turn go in the order that settles the race (otherwise the lower city
/// id would always win it). Most overflow Production first; an exact tie is drawn
/// (`purpose::WONDER_RACE`). Only the racing cities swap places among themselves.
fn wonder_race_order(state: &GameState, yields: &BTreeMap<CityId, Yields>) -> Vec<CityId> {
    let mut order: Vec<CityId> = yields.keys().copied().collect();
    let mut races: BTreeMap<BuildingKind, Vec<(CityId, i32)>> = BTreeMap::new();
    for (id, y) in yields {
        let c = &state.cities[id];
        if c.resistance > 0 || super::occupation::city_freeze(state, c).is_some() {
            continue;
        }
        let Some(
            item
            @ (ProductionItem::Building { building } | ProductionItem::Wonder { building, .. }),
        ) = c.producing
        else {
            continue;
        };
        if !data::is_great_work(building) {
            continue;
        }
        // The Production `process_cities` will add (Egypt builds from surplus Food).
        let production = if egypt_building(state, c, item) {
            let surplus = (y.food - FOOD_PER_POP * c.population).max(0);
            if surplus == 0 || economy::production_blocker(state, c, item, false).is_some() {
                continue;
            }
            surplus.saturating_mul(2)
        } else {
            y.production
        };
        let overflow = crate::validation::add_stored(c.production_stored, production)
            - economy::city_production_cost(state, c, item);
        if overflow >= 0 {
            races.entry(building).or_default().push((*id, overflow));
        }
    }
    for (building, racers) in races.into_iter().filter(|(_, r)| r.len() > 1) {
        let ids: Vec<CityId> = racers.iter().map(|(id, _)| *id).collect();
        let drawn = rng::seeded_order(
            state.dice_seed(),
            &[
                u64::from(state.turn),
                rng::purpose::WONDER_RACE,
                building as u64,
            ],
            &ids,
        );
        let mut ranked: Vec<(CityId, i32)> = drawn
            .iter()
            .map(|id| *racers.iter().find(|(r, _)| r == id).expect("racer"))
            .collect();
        // Stable: equal overflow keeps the drawn order.
        ranked.sort_by_key(|(_, overflow)| std::cmp::Reverse(*overflow));
        let mut slots: Vec<usize> = ids
            .iter()
            .map(|id| order.iter().position(|o| o == id).expect("city in order"))
            .collect();
        slots.sort_unstable();
        for (slot, (id, _)) in slots.into_iter().zip(ranked) {
            order[slot] = id;
        }
    }
    order
}

pub(crate) fn grow(state: &mut GameState, id: CityId, food: i32, events: &mut Vec<Event>) -> bool {
    let threshold = economy::growth_threshold(state, &state.cities[&id]).total;
    let c = state.cities.get_mut(&id).expect("city exists");
    let event = grow_city(c, food, threshold);
    let grew = matches!(event, Some(Event::CityGrew { .. }));
    events.extend(event);
    grew
}

/// One active city's growth phase, shared with forecasts. Callers skip resisting cities.
pub(crate) fn grow_city(c: &mut City, food: i32, threshold: i32) -> Option<Event> {
    let food_total = i64::from(c.food_stored) + i64::from(food)
        - i64::from(FOOD_PER_POP) * i64::from(c.population);
    c.food_stored = food_total.clamp(0, i64::from(crate::validation::MAX_STORED)) as i32;
    if c.food_stored >= threshold && c.population < crate::validation::MAX_POPULATION {
        c.food_stored -= threshold;
        c.population += 1;
        return Some(Event::CityGrew {
            city: c.id,
            owner: c.owner,
            population: c.population,
        });
    } else if food_total < 0 && c.population > 1 {
        c.population -= 1;
        return Some(Event::CityStarved {
            city: c.id,
            owner: c.owner,
            population: c.population,
        });
    }
    None
}

fn announce_start(
    city: CityId,
    owner: PlayerId,
    item: Option<ProductionItem>,
    events: &mut Vec<Event>,
) {
    if let Some(ProductionItem::Building { building } | ProductionItem::Wonder { building, .. }) =
        item
        && data::is_great_work(building)
    {
        events.push(Event::MegaprojectStarted {
            city,
            owner,
            building,
        });
    }
}

/// Visit each queued item once. Temporary placement failures retain their relative order.
fn advance_queue(state: &mut GameState, id: CityId, events: &mut Vec<Event>) {
    let mut skipped = Vec::new();
    let count = state.cities[&id].production_queue.len();
    for _ in 0..count {
        if state.cities[&id].producing.is_some() {
            break;
        }
        let item = state
            .cities
            .get_mut(&id)
            .expect("city exists")
            .production_queue
            .remove(0);
        let automated = state.cities[&id].auto_queued == Some(item);
        let c = &state.cities[&id];
        let invalid = economy::production_blocker(state, c, item, true);
        let temporary = economy::placement_blocker(state, c, item)
            .or_else(|| crate::resources::start_blocker(state, c, item));
        if let Some(reason) = invalid.as_ref().or(temporary.as_ref()) {
            if invalid.is_some() || !c.production_queue_notified.contains(&item) {
                events.push(Event::OrderFailed {
                    player: c.owner,
                    reason: format!(
                        "{} skipped queued {}: {}{}",
                        c.name,
                        item_name_for(state.player(c.owner).faction, item),
                        reason.trim_end_matches('.'),
                        if invalid.is_none() {
                            "; kept in queue"
                        } else {
                            ""
                        }
                    ),
                });
            }
            if invalid.is_none() {
                skipped.push(item);
                state
                    .cities
                    .get_mut(&id)
                    .expect("city exists")
                    .production_queue_notified
                    .insert(item);
            } else if automated {
                state.cities.get_mut(&id).expect("city exists").auto_queued = None;
            }
        } else {
            let egypt = egypt_building(state, c, item);
            announce_start(id, c.owner, Some(item), events);
            if automated {
                state.cities.get_mut(&id).expect("city exists").auto_queued = None;
            }
            // Unassigned Production (overflow) joins the item's own banked progress.
            state
                .cities
                .get_mut(&id)
                .expect("city exists")
                .switch_production_for(Some(item), egypt);
        }
    }
    let c = state.cities.get_mut(&id).expect("city exists");
    skipped.append(&mut c.production_queue);
    c.production_queue = skipped;
    c.production_queue_notified
        .retain(|item| c.production_queue.contains(item));
}

/// A manually selected build may wait for population; with a queue it must not starve later work.
fn defer_blocked_head(state: &mut GameState, id: CityId, events: &mut Vec<Event>) {
    let c = &state.cities[&id];
    let Some(item) = c.producing else {
        return;
    };
    if c.production_queue.is_empty() || economy::placement_blocker(state, c, item).is_none() {
        return;
    }
    let c = state.cities.get_mut(&id).expect("city exists");
    c.switch_production(None);
    c.production_queue.insert(0, item);
    advance_queue(state, id, events);
}

/// Complete a separate item, without consuming or replacing the city's active production.
fn complete_item(
    state: &mut GameState,
    id: CityId,
    item: ProductionItem,
    events: &mut Vec<Event>,
) -> bool {
    let c = &state.cities[&id];
    let owner = c.owner;
    let agoge = c.buildings.contains(&BuildingKind::Agoge);
    match item {
        ProductionItem::Unit { unit } => {
            if economy::consumes_population(state, owner, item) && c.population < SETTLER_MIN_POP {
                return false;
            }
            if data::is_aircraft(unit) {
                if super::air::hangar_blocker(state, id).is_some() {
                    return false;
                }
                super::air::base_new(state, id, unit);
                events.push(Event::ProductionCompleted {
                    city: id,
                    owner,
                    item,
                });
                return true;
            }
            let Some(tile) = spawn_tile(state, owner, c.pos, unit) else {
                return false;
            };
            let uid = game::spawn_unit(state, owner, unit, tile);
            if data::unit_stats(unit).military
                && state.player(owner).faction == Faction::Sparta
                && agoge
            {
                let xp = crate::rules::promotion::threshold(2).unwrap();
                let u = state.units.get_mut(&uid).expect("just spawned");
                u.xp = u.xp.max(xp);
            }
            state.units.get_mut(&uid).expect("just spawned").moves_left = 0;
            if unit == UnitKind::Settler {
                state.cities.get_mut(&id).expect("city exists").population -= 1;
                state.player_mut(owner).settlers_trained += 1;
            } else if economy::russia_conscription_applies(state, owner, item) {
                state.cities.get_mut(&id).expect("city exists").population -= 1;
                shrink_territory(state, id, events);
            }
        }
        ProductionItem::Project { .. } => return false,
        ProductionItem::Improvement { improvement, tile } => {
            if crate::improvements::blocker(state, &state.cities[&id], improvement, tile).is_some()
            {
                return false;
            }
            crate::improvements::complete_kind(state, tile, improvement);
        }
        ProductionItem::Building {
            building: BuildingKind::UpgradeWalls,
        } => {
            if walls_work_blocked(state, &state.cities[&id]) {
                return false;
            }
            let era_level = era_walls_level(state, owner);
            let city = state.cities.get_mut(&id).expect("city exists");
            city.walls_level = city.wall_tier().max(era_level);
            // Below the fortification cap it adds +10% Walls HP; at the cap it repairs (Repair Walls).
            if city.walls_upgrades < data::MAX_WALL_UPGRADES {
                city.walls_upgrades += 1;
            }
            city.walls_damage = 0;
            city.walls_breached_by = None;
            city.buildings.remove(&BuildingKind::Castle);
            city.buildings.remove(&BuildingKind::StarFort);
        }
        ProductionItem::Building {
            building: BuildingKind::Walls | BuildingKind::WallsOfConstantinople,
        } if walls_work_blocked(state, &state.cities[&id]) => return false,
        ProductionItem::Building {
            building: BuildingKind::WallsOfConstantinople,
        } => {
            // They raise the city's Walls at once to the era's level, at full strength.
            let level = constantinople_walls_level(state, owner);
            let city = state.cities.get_mut(&id).expect("city exists");
            city.buildings.insert(BuildingKind::WallsOfConstantinople);
            economy::install_building(city, BuildingKind::Walls);
            city.walls_level = city.wall_tier().max(level);
            city.buildings.remove(&BuildingKind::Castle);
            city.buildings.remove(&BuildingKind::StarFort);
            city.walls_damage = 0;
            city.walls_breached_by = None;
        }
        ProductionItem::Building { building } | ProductionItem::Wonder { building, .. } => {
            let era_level = era_walls_level(state, owner);
            economy::install_building(state.cities.get_mut(&id).expect("city exists"), building);
            if building == BuildingKind::Walls {
                let city = state.cities.get_mut(&id).expect("city exists");
                city.walls_level = era_level;
                city.walls_upgrades = 0;
                city.walls_damage = 0;
                city.walls_breached_by = None;
            }
            if let ProductionItem::Wonder { tile, .. } = item {
                crate::landmarks::complete(state, id, building, tile);
            }
            if building == BuildingKind::YamRelayStation {
                state.player_mut(owner).hall_city = Some(id);
            }
            if building == BuildingKind::ImperialDiwan {
                state.player_mut(owner).diwan_city = Some(id);
            }
            if data::is_great_work(building) {
                state.player_mut(owner).great_work_completed = Some(building);
                resolve_wonder_race(state, id, owner, building, events);
            }
        }
    }
    events.push(Event::ProductionCompleted {
        city: id,
        owner,
        item,
    });
    true
}

fn resolve_wonder_race(
    state: &mut GameState,
    winning_city: CityId,
    winner: PlayerId,
    building: BuildingKind,
    events: &mut Vec<Event>,
) {
    let mut refunds = Vec::new();
    let turn = state.turn;
    let no_gold_players: BTreeSet<PlayerId> = state
        .players
        .iter()
        .filter(|p| {
            crate::data::no_gold_rules(state.setup.rule_experiments.faction_rules_off, p.faction)
        })
        .map(|p| p.id)
        .collect();
    for city in state.cities.values_mut().filter(|c| c.id != winning_city) {
        let matches = |item: ProductionItem| {
            matches!(item,
            ProductionItem::Building { building: b } | ProductionItem::Wonder { building: b, .. }
            if b == building)
        };
        let active = city.producing.is_some_and(matches);
        let queued = city.production_queue.iter().any(|item| matches(*item));
        let banked = city
            .production_banked
            .iter()
            .any(|entry| matches(entry.item));
        if !active && !queued && !banked {
            continue;
        }
        if active {
            city.switch_production(None);
        }
        city.production_queue.retain(|item| !matches(*item));
        city.production_queue_notified
            .retain(|item| !matches(*item));
        let mut production = 0;
        city.production_banked.retain(|entry| {
            if matches(entry.item) {
                production += entry.progress;
                false
            } else {
                true
            }
        });
        let owner = city.owner;
        let gold = if no_gold_players.contains(&owner) {
            0
        } else {
            production / 2
        };
        let city_id = city.id;
        // The city that was building it stops and asks its owner, whatever the resolution order.
        if active {
            city.wonder_lost = Some(WonderLoss {
                turn,
                winner,
                building,
                production,
                gold,
            });
        }
        refunds.push((owner, gold));
        events.push(Event::WonderRaceLost {
            city: city_id,
            owner,
            winner,
            building,
            production,
            gold,
            active,
        });
    }
    for (owner, gold) in refunds {
        let player = state.player_mut(owner);
        player.gold =
            (player.gold as i64 + gold as i64).min(crate::validation::MAX_GOLD as i64) as i32;
    }
}

/// Banked progress for something this city can never build again: an item useless to its
/// owner's faction (`data::available_to_faction`, e.g. after capture or from older saves), a
/// building already standing (or a higher tier of its family), or a Great Work once the
/// empire completed its one. Units never become obsolete (`production_blocker` checks only their tech and the
/// Settler's population), so a unit's bank never goes stale.
pub fn bank_is_stale(state: &GameState, c: &City, item: ProductionItem) -> bool {
    let owner = state.player(c.owner);
    if !state
        .setup
        .rule_experiments
        .available_to_player(owner.faction, state.era_of(c.owner), item)
    {
        return true;
    }
    match item {
        ProductionItem::Building { building } => {
            data::has_building(&c.buildings, building)
                || (data::is_great_work(building) && economy::great_work_done(state, c.owner))
        }
        ProductionItem::Wonder { building, tile } => {
            crate::landmarks::check::<economy::Blocked>(state, c, building, tile).is_some()
                || data::has_building(&c.buildings, building)
                || (data::is_great_work(building) && economy::great_work_done(state, c.owner))
        }
        ProductionItem::Unit { .. } => false,
        ProductionItem::Project { .. } => true,
        ProductionItem::Improvement { improvement, tile } => {
            crate::improvements::blocker(state, c, improvement, tile).is_some()
        }
    }
}

/// Drop banked progress that can never be used (see `bank_is_stale`).
fn prune_stale_banks(state: &mut GameState, id: CityId) {
    let c = &state.cities[&id];
    let stale: Vec<ProductionItem> = c
        .production_banked
        .iter()
        .map(|b| b.item)
        .filter(|item| bank_is_stale(state, c, *item))
        .collect();
    let c = state.cities.get_mut(&id).expect("city exists");
    for item in stale {
        c.take_banked(item);
    }
}

pub(crate) fn produce(state: &mut GameState, id: CityId, production: i32, events: &mut Vec<Event>) {
    // A city that lost a wonder race this turn holds its Production for its owner's choice
    // instead of starting its queue; from its next production phase the queue resumes.
    let stopped = match state.cities[&id].wonder_lost {
        Some(loss) => loss.turn == state.turn,
        None => false,
    };
    if !stopped {
        state.cities.get_mut(&id).expect("city exists").wonder_lost = None;
    }
    prune_stale_banks(state, id);
    if !stopped {
        advance_queue(state, id, events);
    }
    // The current build can become impossible (a Settler's city dropped below population 2).
    // Its progress stays banked with it, and the city asks for a new choice.
    while let Some(item) = state.cities[&id].producing {
        let c = &state.cities[&id];
        let Some(reason) = economy::production_blocker(state, c, item, false) else {
            break;
        };
        let kept = if c.production_stored > 0 && !bank_is_stale(state, c, item) {
            format!("; its {} Production stays banked", c.production_stored)
        } else {
            String::new()
        };
        events.push(Event::OrderFailed {
            player: c.owner,
            reason: format!(
                "{} can no longer produce {}: {reason}{kept}",
                c.name,
                item_name_for(state.player(c.owner).faction, item)
            ),
        });
        let c = state.cities.get_mut(&id).expect("city exists");
        c.switch_production(None);
        prune_stale_banks(state, id);
        advance_queue(state, id, events);
    }
    defer_blocked_head(state, id, events);
    let cap = bank_cap(state, &state.cities[&id]);
    let c = state.cities.get_mut(&id).expect("city exists");
    let Some(item) = c.producing else {
        if c.production_stored < cap {
            c.production_stored =
                crate::validation::add_stored(c.production_stored, production).min(cap);
        }
        return;
    };
    if matches!(item, ProductionItem::Project { .. }) {
        return;
    }
    c.production_stored = crate::validation::add_stored(c.production_stored, production);
    let cost = economy::city_production_cost(state, &state.cities[&id], item);
    if state.cities[&id].production_stored < cost || !complete_item(state, id, item, events) {
        return;
    }
    let egypt = egypt_building(state, &state.cities[&id], item);
    let c = state.cities.get_mut(&id).expect("city exists");
    if egypt {
        c.production_stored = 0; // Food construction never overflows to the next item.
    } else {
        c.production_stored -= cost;
    }
    c.producing = None;
    c.bought = None;
    // Existing overflow rule: at most one natural completion per city per turn.
    advance_queue(state, id, events);
}

/// Add the turn's net gold. A negative treasury disbands the costliest military unit (ties: the
/// highest id) and resets gold to 0.
fn pay_gold(state: &mut GameState, p: PlayerId, net: i64, events: &mut Vec<Event>) {
    let player = state.player_mut(p);
    let total = i64::from(player.gold) + net;
    if total >= 0 {
        player.gold = total.min(i64::from(crate::validation::MAX_GOLD)) as i32;
        return;
    }
    let debt = total;
    player.gold = 0;
    if let Some(unit) = bankruptcy_victim(state, p) {
        state.units.remove(&unit);
        events.push(Event::UnitDisbanded {
            unit,
            owner: p,
            reason: format!("Treasury ran dry, {} Gold short of upkeep", -debt),
        });
    }
}

/// The same cost and id ordering is used by the forecast and by resolution.
pub(crate) fn bankruptcy_victim(state: &GameState, p: PlayerId) -> Option<UnitId> {
    // The dearest unit goes first, then the highest id.
    state
        .units_of(p)
        .filter(|u| data::pays_upkeep(u.kind))
        .max_by_key(|u| (state.unit_stats_of(u).cost, u.id))
        .map(|u| u.id)
}

/// Walls cannot be built, upgraded, repaired or bought while the city is under attack (breakable
/// Walls, 2026-11-25): it was hit this turn or last turn, or an at-war military unit stands
/// next to it ([`heal_blocked_by_adjacent_enemy`]). Production toward them waits.
pub fn walls_work_blocked(state: &GameState, c: &City) -> bool {
    c.last_attacked_turn.is_some_and(|t| t + 1 >= state.turn)
        || heal_blocked_by_adjacent_enemy(state, c)
}

/// The refusal for Walls work under attack ([`walls_work_blocked`]).
pub const WALLS_UNDER_ATTACK: &str = "Not while the city is under attack.";

/// True when an at-war military unit stands next to the city: it regains no HP while one does.
/// Barbarians never count against the Celts (`rules::is_threat`): they cannot besiege them.
/// Shared by [`heal_cities`] and the city card's forecast.
pub(crate) fn heal_blocked_by_adjacent_enemy(state: &GameState, c: &City) -> bool {
    state.units.values().any(|u| {
        u.pos.distance(c.pos) == 1
            && data::unit_stats(u.kind).military
            && super::is_threat(state, c.owner, u.owner)
    })
}

/// A city regains `CITY_HEAL` HP at the end of a turn (up to `CITY_HP`) unless it took damage
/// this turn (`last_attacked_turn`, set when the battle phase hits it) or an at-war military
/// unit is adjacent. Battles resolve before this runs, so `state.turn` is still the turn they
/// happened on.
fn heal_cities(state: &mut GameState) {
    let ids: Vec<CityId> = state.cities.keys().copied().collect();
    for id in ids {
        let c = &state.cities[&id];
        if c.hp >= CITY_HP
            || c.last_attacked_turn == Some(state.turn)
            || heal_blocked_by_adjacent_enemy(state, c)
        {
            continue;
        }
        let c = state.cities.get_mut(&id).expect("city exists");
        c.hp = (c.hp + CITY_HEAL).min(CITY_HP);
    }
}

/// Science accumulation and tech completion. This turn's science is the value `process_cities`
/// recorded in `science_history`. Costs (with diffusion) are fixed before anyone completes a tech
/// this turn, so the result doesn't depend on player order.
pub fn process_research(state: &mut GameState, events: &mut Vec<Event>) {
    // (player, science this turn, researching tech and its cost)
    type Plan = (PlayerId, i32, Option<(TechId, i32)>);
    let plans: Vec<Plan> = state
        .players
        .iter()
        .filter(|p| p.alive)
        .map(|p| {
            let science = p.science_history.last().copied().unwrap_or(0);
            let target = p
                .researching
                .map(|t| (t, economy::tech_cost(state, p.id, t).total));
            (p.id, science, target)
        })
        .collect();
    for (id, science, target) in plans {
        let player = state.player_mut(id);
        // A Treatise takes the turn's Science before research does (`objectives::Treatise`),
        // with anything that reached the bank meanwhile (a ruin's Science, say). It runs for an
        // empire with nothing left to research too, so the card can always be finished.
        if let Some(t) = player.treatise.as_mut() {
            let banked = player.science_stored.max(0);
            player.science_stored -= banked;
            t.paid = t
                .paid
                .saturating_add(science.max(0) as u32)
                .saturating_add(banked as u32);
            crate::objectives::finish_treatise(state, id, events);
            continue;
        }
        if crate::eras::all_researched(&player.techs) {
            continue;
        }
        player.science_stored = crate::validation::add_stored(player.science_stored, science);
        let Some((tech, cost)) = target else { continue };
        let already_known = player.techs.contains(&tech);
        if !already_known {
            let ruins: i32 = events
                .iter()
                .filter_map(|e| match e {
                    Event::RuinExplored {
                        owner,
                        reward: crate::events::RuinReward::Science { amount, .. },
                        ..
                    } if *owner == id => Some(*amount),
                    _ => None,
                })
                .sum();
            let mut progress = player.science_stored - ruins;
            let turns = |progress: i32| {
                let left = (cost - progress).max(0);
                if left == 0 {
                    Some(0)
                } else if science > 0 {
                    Some((left + science - 1) / science)
                } else {
                    None
                }
            };
            for event in events.iter_mut() {
                if let Event::RuinExplored {
                    owner,
                    reward: crate::events::RuinReward::Science { amount, research },
                    ..
                } = event
                    && *owner == id
                {
                    *research = Some(crate::events::RuinResearch {
                        tech,
                        cost,
                        progress_before: progress,
                        income: science,
                        turns_saved: turns(progress)
                            .zip(turns(progress + *amount))
                            .map(|(a, b)| a - b),
                        completes: progress < cost && progress + *amount >= cost,
                    });
                    progress += *amount;
                }
            }
        }
        if !already_known && player.science_stored >= cost {
            player.science_stored -= cost;
            crate::eras::learn(state, id, tech, events);
            crate::rules::actions::prune_free_techs(state.player_mut(id));
        }
        let player = state.player_mut(id);
        if player.techs.contains(&tech) {
            player.research_queue.retain(|t| !player.techs.contains(t));
            player.researching = player.research_queue.first().copied();
            // A goal refills an empty queue before the report says what comes next.
            follow_research_goal(state, id);
            events.push(Event::ResearchQueueAdvanced {
                player: id,
                next: state.player(id).researching,
            });
        }
    }
    let ids: Vec<PlayerId> = state
        .players
        .iter()
        .filter(|p| p.alive)
        .map(|p| p.id)
        .collect();
    for id in ids {
        normalize_research(state, id);
    }
}

/// Keeps a plan legal after a completed technology updates the known set.
fn normalize_research(state: &mut GameState, id: PlayerId) {
    let player = state.player_mut(id);
    let techs = player.techs.clone();
    let mut seen = BTreeSet::new();
    player
        .research_queue
        .retain(|t| !techs.contains(t) && seen.insert(*t));
    // Keep every queued entry whose prerequisites and rolling foundation are satisfied by
    // `techs` plus the legal entries ahead of it, dropping broken entries and their dependents.
    let mut ahead = techs.clone();
    player.research_queue.retain(|t| {
        if crate::eras::researchable_with(&ahead, *t) {
            ahead.insert(*t);
            true
        } else {
            false
        }
    });
    if player
        .researching
        .is_some_and(|t| !crate::eras::researchable_with(&techs, t))
    {
        player.researching = player.research_queue.first().copied();
    }
    follow_research_goal(state, id);
}

/// The research goal fills an empty queue with the deterministic prerequisite + rolling-foundation
/// path to the goal. A known goal is cleared. A non-empty queue is never touched.
pub fn follow_research_goal(state: &mut GameState, id: PlayerId) {
    let Some(goal) = state.player(id).research_goal else {
        return;
    };
    let techs = state.player(id).techs.clone();
    if techs.contains(&goal) {
        state.player_mut(id).research_goal = None;
        return;
    }
    if !state.player(id).research_queue.is_empty() {
        return;
    }
    let queue = crate::eras::research_path(&techs, goal);
    let player = state.player_mut(id);
    player.researching = queue.first().copied();
    player.research_queue = queue;
}

/// Gold a bought tile costs before its ring surcharge: `TILE_GOLD_BASE` plus `TILE_GOLD_PER_TILE`
/// per tile this city has gained since founding (grown or bought).
pub fn tile_base_price(city: &City) -> i32 {
    TILE_GOLD_BASE + TILE_GOLD_PER_TILE * city.tiles_claimed
}

/// Percent of the base price a tile costs by its ring (hex distance from the city): 100 at ring
/// 1, plus `TILE_RING_STEP_PERCENT` per ring beyond.
pub fn tile_ring_percent(ring: i32) -> i32 {
    100 + TILE_RING_STEP_PERCENT * (ring - 1).max(0)
}

/// Gold price of buying `tile` for this city: the base price (`tile_base_price`) times the ring
/// percent (`tile_ring_percent`), one integer division rounding down.
pub fn tile_price(city: &City, tile: Hex) -> i32 {
    tile_base_price(city) * tile_ring_percent(tile.distance(city.pos)) / 100
}

/// Unowned tiles this city may buy: claim candidates within its work radius (tiles beyond it
/// only come from growth). Any ring order; farther rings cost more.
pub fn buy_candidates(state: &GameState, city: &City) -> Vec<Hex> {
    buy_candidates_among(city, &claim_candidates(state, city))
}

/// `buy_candidates` from the city's `claim_candidates`.
pub fn buy_candidates_among(city: &City, claims: &[Hex]) -> Vec<Hex> {
    claims
        .iter()
        .copied()
        .filter(|h| h.distance(city.pos) <= CITY_WORK_RADIUS)
        .collect()
}

/// Unowned tiles this city could claim: anything touching its territory (no reach cap), in hex
/// order.
pub fn claim_candidates(state: &GameState, city: &City) -> Vec<Hex> {
    let mut out = BTreeSet::new();
    for (i, t) in state.map.tiles.iter().enumerate() {
        if t.city != Some(city.id) {
            continue;
        }
        for n in state.map.hex_at(i).neighbors() {
            if state.map.get(n).is_some_and(|nt| nt.owner.is_none()) {
                out.insert(n);
            }
        }
    }
    out.into_iter().collect()
}

/// `claim_candidates` from the city's territory already gathered (every tile whose `city`
/// is this city, any order).
pub fn claim_candidates_from(state: &GameState, city: &City, territory: &[Hex]) -> Vec<Hex> {
    let mut out = BTreeSet::new();
    for h in territory {
        for n in h.neighbors() {
            if state.map.get(n).is_some_and(|nt| nt.owner.is_none()) {
                out.insert(n);
            }
        }
    }
    let out: Vec<Hex> = out.into_iter().collect();
    debug_assert_eq!(
        out,
        claim_candidates(state, city),
        "territory claim candidates"
    );
    out
}

/// How much this city wants `h` as its next claim: the tile's yields by the city's focus
/// (whether or not it is worked, so tiles beyond the work radius rank by quality too), plus the
/// pull toward known unclaimed strategic deposits.
pub fn claim_score(state: &GameState, city: &City, focus: CityFocus, h: Hex) -> i32 {
    let Some(t) = state.map.get(h) else {
        return 0;
    };
    economy::tile_score(economy::owner_tile_potential(state, city.owner, t), focus)
        + CLAIM_PULL_WEIGHT * crate::resources::border_pull(state, city.owner, city.pos, h)
        + if t.wonder.is_some() { 200 } else { 0 }
}

/// The tile this city claims at its next growth, nearest first with quality inside the ring:
/// every claimable tile of the current ring (the smallest hex distance from the city among its
/// candidates) goes before any tile of the next one; within a ring the best by the city's
/// current focus (`claim_score`), ties in hex order (q, then r).
pub fn next_claim(state: &GameState, city: &City) -> Option<Hex> {
    next_claim_among(state, city, claim_candidates(state, city))
}

/// `next_claim` from the city's `claim_candidates`.
pub fn next_claim_among(state: &GameState, city: &City, candidates: Vec<Hex>) -> Option<Hex> {
    // The Nile: an Egyptian city has no use for Production, so it claims for Food.
    let focus = if state.player(city.owner).faction == Faction::Egypt
        && state.setup.rule_experiments.egypt_nile()
    {
        crate::CityFocus::Growth
    } else {
        economy::auto_focus(city, city.producing)
    };
    let ring = candidates.iter().map(|h| h.distance(city.pos)).min()?;
    candidates
        .into_iter()
        .filter(|h| h.distance(city.pos) == ring)
        .max_by_key(|h| (claim_score(state, city, focus, *h), std::cmp::Reverse(*h)))
}

/// Code of Laws grants one permanent ring-2 claim, including to cities already founded.
pub(crate) fn claim_code_of_laws_tile(state: &mut GameState, id: CityId, events: &mut Vec<Event>) {
    let city = &state.cities[&id];
    let candidates = claim_candidates(state, city)
        .into_iter()
        .filter(|h| h.distance(city.pos) == 2)
        .collect();
    let Some(tile) = next_claim_among(state, city, candidates) else {
        return;
    };
    let owner = city.owner;
    let t = state.map.get_mut(tile).expect("on map");
    t.owner = Some(owner);
    t.city = Some(id);
    events.push(Event::TileClaimed {
        city: id,
        owner,
        tile,
    });
}

/// The grown tile this city gives up when it loses population: the worst unworked one (beyond
/// `CITY_WORK_RADIUS`, so nothing is lost but the block), else its most recent claim. Ties go
/// to the more recent claim.
pub fn next_release(state: &GameState, city: &City) -> Option<Hex> {
    let held: Vec<(usize, Hex)> = city
        .grown_tiles
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, h)| state.map.get(*h).is_some_and(|t| t.city == Some(city.id)))
        .filter(|(_, h)| {
            !state.map.get(*h).is_some_and(|t| {
                t.landmark
                    .is_some_and(|site| data::is_great_work(site.building))
            })
        })
        .collect();
    let keep_value = |h: Hex| {
        let t = state.map.get(h).expect("held tile on map");
        let strategic = t.resource.is_some_and(|r| {
            crate::resources::is_strategic(r)
                && crate::resources::known_to(r, &state.player(city.owner).techs)
        });
        economy::tile_score(
            economy::owner_tile_potential(state, city.owner, t),
            CityFocus::Balanced,
        ) + if strategic { 100 } else { 0 }
    };
    held.iter()
        .filter(|(_, h)| h.distance(city.pos) > CITY_WORK_RADIUS)
        .min_by_key(|(i, h)| (keep_value(*h), std::cmp::Reverse(*i)))
        .or(held.last())
        .map(|(_, h)| *h)
}

/// Why this city cannot buy any tile now (the shared purchase slot, the occupation freeze,
/// resistance), or None. The same checks as `economy::buy_check` makes for an item.
pub fn buy_tile_slot_check<R: crate::economy::Reason>(state: &GameState, city: &City) -> Option<R> {
    if city.last_purchase_turn == Some(state.turn) {
        return Some(R::word(|| {
            format!("{} already bought something this turn", city.name)
        }));
    }
    if let Some(reason) = crate::rules::occupation::city_refusal(state, city) {
        return Some(R::word(|| reason));
    }
    if city.resistance > 0 {
        return Some(R::word(|| format!("{} is resisting occupation", city.name)));
    }
    None
}

/// Why this city can't buy `tile` now, or None. Shares the one-purchase-per-turn slot with
/// BuyItem; the tile must be explored by the buyer.
pub fn buy_tile_blocker(state: &GameState, city: &City, tile: Hex) -> Option<String> {
    buy_tile_check(state, city, tile)
}

/// `buy_tile_blocker`, worded or not (`economy::Reason`).
pub fn buy_tile_check<R: crate::economy::Reason>(
    state: &GameState,
    city: &City,
    tile: Hex,
) -> Option<R> {
    buy_tile_check_among(state, city, tile, || buy_candidates(state, city))
}

/// `buy_tile_check` with the city's `buy_candidates` given (computed only if needed).
pub fn buy_tile_check_among<R: crate::economy::Reason>(
    state: &GameState,
    city: &City,
    tile: Hex,
    candidates: impl FnOnce() -> Vec<Hex>,
) -> Option<R> {
    if data::no_gold_rules(
        state.setup.rule_experiments.faction_rules_off,
        state.player(city.owner).faction,
    ) {
        return Some(R::word(|| data::INCA_NO_GOLD_REASON.into()));
    }
    if let Some(block) = buy_tile_slot_check::<R>(state, city) {
        return Some(block);
    }
    let explored = state
        .map
        .index(tile)
        .is_some_and(|i| state.player(city.owner).explored.get(i));
    if !explored {
        return Some(R::word(|| {
            "Explore a tile before buying it: only an explored tile can be bought".into()
        }));
    }
    if state.map.get(tile).is_some_and(|t| t.owner.is_some()) {
        return Some(R::word(|| "That tile already belongs to a city".into()));
    }
    if !candidates().contains(&tile) {
        return Some(R::word(|| {
            format!(
                "{} can buy only unowned tiles next to its borders, within {CITY_WORK_RADIUS} tiles",
                city.name
            )
        }));
    }
    let price = tile_price(city, tile);
    let gold = state.player(city.owner).gold;
    if gold < price {
        return Some(R::word(|| {
            format!(
                "Not enough Gold: the tile costs {price} Gold; you have {gold} (need {} more)",
                price - gold
            )
        }));
    }
    None
}

/// Give `city` a tile (growth or purchase): ownership and the tile counter. The caller records
/// a growth claim in `grown_tiles`; a bought tile is never one.
fn claim_tile(state: &mut GameState, id: CityId, tile: Hex) {
    let owner = state.cities[&id].owner;
    crate::landmarks::attach_city(state, tile, id);
    let c = state.cities.get_mut(&id).expect("city exists");
    c.tiles_claimed += 1;
    let t = state.map.get_mut(tile).expect("on map");
    t.owner = Some(owner);
    t.city = Some(id);
}

/// Release excess grown tiles beyond the city's population allowance (`population - 1`), without
/// claiming any new tiles. Used when Mass Conscription lowers population during purchase/training
/// resolution so under-claimed cities never claim tiles early before the normal territory phase.
pub(crate) fn shrink_territory(state: &mut GameState, id: CityId, events: &mut Vec<Event>) {
    let Some(c) = state.cities.get(&id) else {
        return;
    };
    let held: Vec<Hex> = c
        .grown_tiles
        .iter()
        .copied()
        .filter(|h| {
            state.map.get(*h).is_some_and(|t| {
                t.city == Some(id)
                    && !t
                        .landmark
                        .is_some_and(|site| data::is_great_work(site.building))
            })
        })
        .collect();
    let target = (c.population - 1).max(0) as usize;
    let owner = c.owner;
    let city = state.cities.get_mut(&id).expect("city exists");
    city.tiles_claimed = (city.tiles_claimed - (city.grown_tiles.len() - held.len()) as i32).max(0);
    city.grown_tiles = held;
    while state.cities[&id].grown_tiles.len() > target {
        let Some(tile) = next_release(state, &state.cities[&id]) else {
            break;
        };
        if let Some(site) = state.map.get(tile).and_then(|t| t.landmark)
            && let Some(city) = state.cities.get_mut(&site.city)
        {
            city.buildings.remove(&site.building);
        }
        let c = state.cities.get_mut(&id).expect("city exists");
        c.grown_tiles.retain(|h| *h != tile);
        c.tiles_claimed = (c.tiles_claimed - 1).max(0);
        let t = state.map.get_mut(tile).expect("on map");
        t.owner = None;
        t.city = None;
        events.push(Event::TileReleased {
            city: id,
            owner,
            tile,
        });
    }
}

/// Population is territory: bring this city's grown tiles in line with its population (one per
/// population above 1). Extra tiles are released one at a time (`next_release`); missing ones
/// are claimed (`next_claim`), as many as there are free candidates, so a city boxed in by
/// rivals catches up once land frees. The founding ring never counts.
pub(crate) fn settle_territory(state: &mut GameState, id: CityId, events: &mut Vec<Event>) {
    shrink_territory(state, id, events);
    let Some(c) = state.cities.get(&id) else {
        return;
    };
    let owner = c.owner;
    let target = (c.population - 1).max(0) as usize;
    while state.cities[&id].grown_tiles.len() < target {
        let Some(tile) = next_claim(state, &state.cities[&id]) else {
            break;
        };
        claim_tile(state, id, tile);
        state
            .cities
            .get_mut(&id)
            .expect("city exists")
            .grown_tiles
            .push(tile);
        events.push(Event::TileClaimed {
            city: id,
            owner,
            tile,
        });
    }
}

/// Hand an out-of-reach tile to the nearest city of the same empire that can work it.
/// Scan the settled map first, then apply transfers in map order: claim order and city
/// iteration cannot affect the recipient. A transferred growth claim no longer counts
/// against its former city's population; the recipient receives existing land, not a
/// new growth claim.
pub(crate) fn reassign_workable_territory(state: &mut GameState, events: &mut Vec<Event>) {
    let transfers: Vec<_> = state
        .map
        .tiles
        .iter()
        .enumerate()
        .filter_map(|(i, tile)| {
            let from = tile.city?;
            let source = state.cities.get(&from)?;
            let at = state.map.hex_at(i);
            if tile.owner != Some(source.owner) || at.distance(source.pos) <= CITY_WORK_RADIUS {
                return None;
            }
            let to = state
                .cities
                .values()
                .filter(|city| city.owner == source.owner && city.id != from)
                .filter_map(|city| {
                    let distance = at.distance(city.pos);
                    (distance <= CITY_WORK_RADIUS).then_some((distance, city.id))
                })
                .min()?
                .1;
            Some((at, from, to, source.owner))
        })
        .collect();
    let mut by_pair: BTreeMap<(CityId, CityId, PlayerId), Vec<Hex>> = BTreeMap::new();
    for (at, from, to, owner) in transfers {
        state.map.get_mut(at).expect("tile on map").city = Some(to);
        let source = state.cities.get_mut(&from).expect("source city exists");
        if source.grown_tiles.contains(&at) {
            source.grown_tiles.retain(|h| *h != at);
            source.tiles_claimed = (source.tiles_claimed - 1).max(0);
        }
        by_pair.entry((from, to, owner)).or_default().push(at);
    }
    for ((from, to, owner), tiles) in by_pair {
        events.push(Event::TilesReassigned {
            from,
            to,
            owner,
            tiles,
        });
    }
}

/// Territory phase: every city settles its territory to its population (`settle_territory`), in
/// city order, so the lower city id wins a tile two cities want in the same turn. Also ends the
/// turn's city phases by ticking post-capture resistance down.
pub fn process_borders(state: &mut GameState, events: &mut Vec<Event>) {
    let ids: Vec<CityId> = state.cities.keys().copied().collect();
    for id in &ids {
        settle_territory(state, *id, events);
    }
    reassign_workable_territory(state, events);
    for id in &ids {
        let c = state.cities.get_mut(id).expect("city exists");
        if c.resistance > 0 {
            c.resistance -= 1;
        }
    }
}

#[cfg(test)]
#[path = "cities_tests.rs"]
pub(crate) mod tests;
