//! AI brains. A brain reads only a PlayerView and returns orders, so it can never cheat.
//!
//! Brains are deterministic given (view, seed): integer math only, ordered iteration only, and
//! randomness only through `Rng::derive(seed, [turn, purpose::AI, player, ...])`. Scripted and
//! opening brains retain only view-derived rival observations between turns.

/// The AI's decision numbers (keep values, loss ratios, military budgets) were tuned with unit
/// and building costs in half Production points (a Spearman was 40, a Settler 75). The tables now
/// hold the real prices, so a listed cost is halved where it feeds one of those numbers.
pub(crate) const fn tuned(listed_cost: i32) -> i32 {
    listed_cost / 2
}

mod adaptation;
mod air;
mod allied_pinning;
pub mod allocation;
mod analysis;
mod arena;
mod army_commit;
#[doc(hidden)]
pub mod assembly_trace;
mod barbarians;
pub mod buy_trace;
mod byzantium;
mod campaign;
mod capitals;
mod civilians;
mod composition;
mod cover_fallen;
mod decisive_buy;
mod defend_op;
mod exploration;
mod funding;
mod goal_actions;
mod goal_cities;
mod goal_forge_heir;
mod goal_hall;
mod goal_sparta_wild;
mod goal_tomb;
mod gold_hold;
mod intel;
mod missions;
pub mod opponents;
pub use diplomacy::{
    ALLIANCE_ACQUAINTANCE_TURNS, PeaceDiagnosis, TREATY_HELD_PENALTY, TreatyBudget, TreatyCost,
    alliance_acquainted, alliance_opportunity, alliance_security, nearest_known, offer_slot_open,
    treaty_cost, treaty_reach,
};
pub use exploration::{EXPLORE_MIN_HP, explore_step};
mod conquest;
pub mod deals;
pub use deals::{DealRefusalReason, DealSuggestion};
mod decision_trace;
mod development;
mod difficulty;
mod diplomacy;
mod door;
mod dual;
mod focus;
pub mod hire;
pub mod hold;
mod investment;
mod knobs;
mod leave_first;
mod market;
mod military;
mod modernization;
mod movement;
mod normal_defense;
pub mod op_ranker;
pub mod operation;
mod opportunity;
mod params;
pub mod payment;
pub mod plan;
mod production;
mod provinces;
mod proxy_playbook;
mod purchase_defense;
mod random;
mod raze;
mod research;
mod rome_drill;
mod rome_finish;
mod rome_found_now;
mod rome_opening;
mod rome_second_war;
mod runaway;
mod scripted;
pub mod search;
mod settlement;
mod siege_buy;
mod site_strategy;
mod strategy;
mod strength;
mod supply;
mod supply_value;
mod tactics;
pub mod threat;
pub mod training;
mod victory;
mod war_diagnosis;
pub mod winchance;

/// The same target choice used by the scripted army's ranged-fire pass, for a human
/// garrison that has opted into automatic fire. Reads only that player's visible view.
pub fn automatic_garrison_target(
    view: &legatum_core::PlayerView,
    unit: legatum_core::UnitId,
) -> Option<legatum_core::Hex> {
    let u = view
        .units
        .iter()
        .find(|u| u.id == unit && u.owner == view.me)?;
    if u.ranged <= 0
        || u.occupation_lock.is_some()
        || !view
            .cities
            .iter()
            .any(|c| c.owner == view.me && c.pos == u.pos)
    {
        return None;
    }
    let faction = view.faction_of(view.me);
    let planner = scripted::Planner::new(view, knobs::Knobs::for_faction(faction), faction, 0);
    planner.best_shot_automatic(u, &std::collections::BTreeMap::new())
}

#[cfg(test)]
mod ally_guard_tests;
#[cfg(test)]
mod army_commit_tests;
#[cfg(test)]
mod dead_war_tests;
#[cfg(test)]
mod door_tests;
#[cfg(test)]
mod dual_tests;
#[cfg(test)]
mod fall_charge_tests;
#[cfg(test)]
mod fixture;
#[cfg(test)]
mod focus_tests;
#[cfg(test)]
mod hollow_tests;
#[cfg(test)]
mod intel_tests;
#[cfg(test)]
mod market_tests;
#[cfg(test)]
mod near_win_tests;
#[cfg(test)]
mod normal_defense_tests;
#[cfg(test)]
mod payment_tests;
#[cfg(test)]
mod plan_tests;
#[cfg(test)]
mod reaim_tests;
#[cfg(test)]
mod tests;

use legatum_core::{Order, PlayerView};

pub use allocation::{OperationAllocation, ProductionConstraint};
pub use campaign::{
    Campaign, CampaignEnd, CampaignEvent, CampaignMemory, CampaignRefusal,
    favorable_visible_capture,
};
pub use decision_trace::DecisionOption;
pub use knobs::Knobs;
pub use military::AssaultProbe;
pub use params::{AiParams, DecisionOverrides, DecisionParams, KnobValues, PARAMS_SCHEMA};
pub use production::{ProductionTrace, SettlerGates};
pub use proxy_playbook::{
    HumanMongolsBrain, HumanPlaybookV6Brain, HumanPlaybookV7Brain, HumanSpartaBrain,
    PROXY_V6_VERSION, PROXY_V7_VERSION, PROXY_V8_MONGOLS_VERSION, PROXY_V8_SPARTA_VERSION,
};
pub use random::RandomBrain;
pub use scripted::{OrderStage, OrderTrace, RejectedOrder, ScriptedBrain};
pub use strategy::Strategy;

/// View-derived opponent observations and strategic adjustments retained in session saves.
/// This contains no hidden game state and does not alter core state or replay hashes.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OpponentMemory {
    pub assessments: opponents::OpponentAssessments,
    pub(crate) adaptation: adaptation::Adaptation,
    pub switches: Vec<opponents::StrategySwitch>,
    /// Threat-driven decisions (absent in older saves).
    #[serde(default)]
    pub threat_log: Vec<threat::ThreatEvent>,
    #[serde(default)]
    pub campaigns: campaign::CampaignMemory,
    /// The committed win plan (absent in older saves, which start it afresh).
    #[serde(default)]
    pub(crate) win_plan: search::win_plan::WinPlanMemory,
    /// Where our air strikes met enemy Fighters (absent in older saves).
    #[serde(default)]
    pub(crate) air: air::AirMemory,
    /// The campaign memory a planned turn started from, with that turn, so a save made after the
    /// AI has planned replans the same orders (absent in older saves).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) planning_campaigns: Option<(u32, campaign::CampaignMemory)>,
    /// Persistent operational resource allocation (absent in older saves).
    #[serde(default, skip_serializing_if = "OperationAllocation::is_empty")]
    pub allocation: OperationAllocation,
}

/// Configuration identity of a brain (model/parameter schema revision, difficulty, active
/// search profile, and parameter fingerprint). Used to validate that a background-planned
/// session matches the live session before adopting its preplanned turn.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BrainProfile {
    /// Schema/model revision of the AI parameter set (`PARAMS_SCHEMA` for scripted brains).
    pub model_revision: u32,
    /// Configured difficulty, when applicable.
    pub difficulty: Option<legatum_core::AiDifficulty>,
    /// Active lookahead / search configuration, if any (`Fast` vs `Live` vs none).
    pub search: Option<search::SearchConfig>,
    /// Deterministic fingerprint of the active personality knobs and decision parameters.
    pub params_fingerprint: u64,
}

pub trait Brain: Send {
    /// Configuration identity of this brain for background-plan adoption validation.
    /// Returns `None` for brains whose configuration/state cannot be validated for off-thread
    /// adoption (e.g. stateful proxy or random brains); `Session::adopt_planned` refuses any
    /// session containing a seat that returns `None`.
    fn plan_profile(&self) -> Option<BrainProfile> {
        None
    }

    /// None for brains that do not maintain the opponent-assessment layer.
    fn opponent_memory(&self) -> Option<OpponentMemory> {
        None
    }
    fn restore_opponent_memory(&mut self, _memory: OpponentMemory) {}

    fn strategy_switches(&self) -> &[opponents::StrategySwitch] {
        &[]
    }
    /// Threat-driven decisions (top-threat marks, walls, treaties, second fronts).
    fn threat_log(&self) -> &[threat::ThreatEvent] {
        &[]
    }
    fn campaign_events(&self) -> &[campaign::CampaignEvent] {
        &[]
    }
    /// Goal-driven plan switches and blocked purchases (Normal scripted seats).
    fn plan_events(&self) -> &[plan::PlanEvent] {
        &[]
    }
    /// Every purchase the plan layer blocked, including those not kept as events.
    /// Diagnostics (`war_trace`): why the seat does or doesn't march on an enemy city.
    #[doc(hidden)]
    fn war_diagnosis(&self, _view: &PlayerView) -> Vec<String> {
        Vec::new()
    }
    fn blocked_expenses(&self) -> u32 {
        0
    }
    /// Normal+Search rollouts, one per searched plan review point.
    fn search_events(&self) -> &[search::SearchEvent] {
        &[]
    }
    /// Diagnostic only: whether this brain asks for the true state (omniscient search, a
    /// flagged upper bound that reads hidden state). Never true for a shipped brain.
    fn wants_true_state(&self) -> bool {
        false
    }
    fn observe_true_state(&mut self, _state: std::sync::Arc<legatum_core::GameState>) {}
    /// This brain's decisions for one turn.
    fn plan(&mut self, view: &PlayerView) -> Vec<Order>;

    /// Rollout policies only: this seat submits no orders on `turn`, so the caller may skip
    /// building its view (`search::Lazy`). Every real brain plays every turn.
    fn rests(&self, _turn: u32) -> bool {
        false
    }

    /// Add aircraft actions after ground and goal orders are known. Policy wrappers forward
    /// this hook to their underlying scripted brain; calling `plan` alone omits aircraft.
    fn add_air_orders(&self, _view: &PlayerView, _orders: &mut Vec<Order>) {}

    /// The last pass, on orders already cut to the budget: `ScriptedBrain` drops builds its own
    /// mission orders closed and trades at the world market. `affordable` is `view` with only
    /// the production it has materials for. Policy wrappers forward this hook too.
    fn finish_orders(
        &mut self,
        _view: &PlayerView,
        _affordable: &PlayerView,
        _orders: &mut Vec<Order>,
    ) {
    }

    /// Whether this AI would sign `offer`, a Peace naming cities, now.
    /// `None` when it can't say.
    fn would_settle(
        &self,
        _view: &PlayerView,
        _offer: &legatum_core::diplomacy::PeaceProposal,
    ) -> Option<bool> {
        None
    }

    /// What this AI would pay `recipient` for the cities `offer`, without a payment yet, hands back to
    /// it: each choice in `terms` it could sign, with the most Gold on top. Empty if it refuses the
    /// cities themselves, `None` when it can't say.
    fn payment_limits(
        &self,
        _view: &PlayerView,
        _offer: &legatum_core::diplomacy::PeaceProposal,
        _recipient: legatum_core::PlayerId,
        _terms: &[Option<payment::Goods>],
    ) -> Option<Vec<payment::GoldLimit>> {
        None
    }

    /// Read-only valuation query: exact Gold threshold at which this AI accepts an incoming
    /// `kind` offer from `from_team` (positive = proposer pays AI, negative = AI pays proposer).
    fn suggest_deal_gold(
        &self,
        _view: &PlayerView,
        _from_team: legatum_core::TeamId,
        _kind: legatum_core::diplomacy::TreatyKind,
        _gold_per_turn: i32,
        _max_payer_gold: i32,
        _max_receiver_gold: i32,
    ) -> DealSuggestion {
        DealSuggestion::Unavailable
    }

    /// Read-only valuation query: exact Gold threshold at which this AI accepts an incoming
    /// `kind` offer from `from_team` carrying `gold_per_turn` and `resources`.
    #[allow(clippy::too_many_arguments)]
    fn suggest_deal_gold_with_resources(
        &self,
        view: &PlayerView,
        from_team: legatum_core::TeamId,
        kind: legatum_core::diplomacy::TreatyKind,
        gold_per_turn: i32,
        resources: &[legatum_core::diplomacy::ResourceTerm],
        max_payer_gold: i32,
        max_receiver_gold: i32,
    ) -> DealSuggestion {
        if resources.is_empty() {
            self.suggest_deal_gold(
                view,
                from_team,
                kind,
                gold_per_turn,
                max_payer_gold,
                max_receiver_gold,
            )
        } else {
            DealSuggestion::Unavailable
        }
    }

    /// Quote a deal including Food per turn, signed like Gold per turn.
    #[allow(clippy::too_many_arguments)]
    fn suggest_deal_gold_with_food(
        &self,
        view: &PlayerView,
        from_team: legatum_core::TeamId,
        kind: legatum_core::diplomacy::TreatyKind,
        gold_per_turn: i32,
        resources: &[legatum_core::diplomacy::ResourceTerm],
        food_per_turn: i32,
        max_payer_gold: i32,
        max_receiver_gold: i32,
    ) -> DealSuggestion {
        if food_per_turn == 0 {
            self.suggest_deal_gold_with_resources(
                view,
                from_team,
                kind,
                gold_per_turn,
                resources,
                max_payer_gold,
                max_receiver_gold,
            )
        } else {
            DealSuggestion::Unavailable
        }
    }

    /// Units protected by the active operational allocation for `view.turn`, honored by
    /// post-plan passes such as `goal_actions::retire_units`.
    fn protected_units(
        &self,
        _view: &PlayerView,
    ) -> std::collections::BTreeSet<legatum_core::UnitId> {
        std::collections::BTreeSet::new()
    }

    /// Every brain sees only production it has the materials for and never spends more of one
    /// than is free, so its orders stay valid.
    fn orders(&mut self, view: &PlayerView) -> Vec<Order> {
        let full_view = view;
        let view = supply::affordable(view);
        let mut orders = self.plan(&view);
        let protected = self.protected_units(&view);
        goal_actions::with_goal_actions_for_difficulty(&view, &mut orders, false, &protected);
        self.add_air_orders(&view, &mut orders);
        let mut orders = supply::within_budget(&view, orders);
        route_around_own_locked_cities(&view, &mut orders);
        drop_stays_in_allied_cities(&view, &mut orders);
        drop_leaving_orders_of_locked_units(&view, &mut orders);
        drop_purchases_in_frozen_cities(&view, &mut orders);
        self.finish_orders(full_view, &view, &mut orders);
        plan_exits(full_view, &mut orders);
        orders
    }

    /// The same live call with optional observer data. Only scripted Normal overrides this.
    fn orders_with_decision_trace(
        &mut self,
        view: &PlayerView,
    ) -> (Vec<Order>, Option<OrderTrace>) {
        (self.orders(view), None)
    }
}

/// Project this submission's immediate surprise War declarations (including direct defensive
/// allies that join at once) onto `view`, matching `core`'s `validate_unit_order` / `check_exit`
/// (`views.at_war`).
fn exit_view<'a>(view: &'a PlayerView, orders: &[Order]) -> std::borrow::Cow<'a, PlayerView> {
    let alive = |t: legatum_core::TeamId| view.players.iter().any(|p| p.alive && p.team == t);
    let our_side: std::collections::BTreeSet<_> = view
        .diplomacy
        .alliances
        .iter()
        .find(|side| side.contains(&view.team))
        .into_iter()
        .flatten()
        .copied()
        .collect();
    let mut at_war_now = std::collections::BTreeSet::new();
    for o in orders {
        let Order::DeclareWar {
            against,
            breach: false,
        } = *o
        else {
            continue;
        };
        if !alive(against)
            || !view
                .diplomacy
                .relations
                .iter()
                .find(|r| r.between(view.team, against))
                .is_some_and(|r| legatum_core::diplomacy::surprise_war(r, view.turn))
        {
            continue;
        }
        at_war_now.insert(against);
        for r in &view.diplomacy.relations {
            if r.state == legatum_core::diplomacy::RelationState::Alliance
                && (r.a == against || r.b == against)
            {
                let ally = if r.a == against { r.b } else { r.a };
                if alive(ally) && ally != view.team && !our_side.contains(&ally) {
                    at_war_now.insert(ally);
                }
            }
        }
    }
    if at_war_now.is_empty() {
        return std::borrow::Cow::Borrowed(view);
    }
    let mut projected = view.clone();
    let teams: Vec<_> = at_war_now.into_iter().collect();
    legatum_core::forecast::project_wars_on_view(&mut projected, &teams);
    std::borrow::Cow::Owned(projected)
}

/// Closed borders override routine jobs, including a planner's choice to
/// disband a trapped unit to start a War. Never spend a unit on withdrawal.
pub(crate) fn plan_exits(view: &PlayerView, orders: &mut Vec<Order>) {
    let view = exit_view(view, orders);
    let view = view.as_ref();
    let plans = legatum_core::rules::movement::exit_plans(view);
    for &unit in plans.keys() {
        orders.retain(|o| legatum_core::rules::units::order_unit(o) != Some(unit));
    }
    let mut added = Vec::new();
    for (unit, plan) in plans {
        if !plan.keep_route
            && let Some(&to) = plan.path.last()
        {
            let path = plan.path;
            added.push(unit);
            orders.push(Order::MoveUnitPath {
                unit,
                to,
                path,
                stop_on_block: true,
            });
        }
    }
    // `exit_plans` assumes an outside friend with a stored `goto` will keep walking, but an
    // explicit non-move order in `orders` overrides that and would make core's `check_exit` reject
    // a landing on its tile. Drop any added exit `MoveUnitPath` whose landing holds a friend that
    // `orders` stops from leaving (repeating to fixpoint for columns).
    let mut dropped = std::collections::BTreeSet::new();
    loop {
        let mut drop = std::collections::BTreeSet::new();
        for &id in &added {
            let Some(u) = view.units.iter().find(|u| u.id == id) else {
                continue;
            };
            let Some(Order::MoveUnitPath { to, .. }) = orders
                .iter()
                .find(|o| legatum_core::rules::units::order_unit(o) == Some(id))
            else {
                continue;
            };
            let blocked = view.units.iter().any(|other| {
                other.id != u.id
                    && other.owner == view.me
                    && other.military == u.military
                    && other.pos == *to
                    && (dropped.contains(&other.id)
                        || match orders
                            .iter()
                            .find(|o| legatum_core::rules::units::order_unit(o) == Some(other.id))
                        {
                            Some(
                                Order::MoveUnit { to: d, .. } | Order::MoveUnitPath { to: d, .. },
                            ) => *d == other.pos,
                            Some(_) => true,
                            None => false,
                        })
            });
            if blocked {
                drop.insert(id);
            }
        }
        if drop.is_empty() {
            break;
        }
        orders.retain(|o| {
            legatum_core::rules::units::order_unit(o).is_none_or(|id| !drop.contains(&id))
        });
        added.retain(|id| !drop.contains(id));
        dropped.extend(drop);
    }
}

/// A unit standing in an ally's city must move out: a Skip or Sleep there is refused, so it is
/// left without an order (free Alliances put units in allied cities more often). A move that
/// ends in an ally's city is refused too (it may be crossed, never stopped in), so it is dropped.
pub(crate) fn drop_stays_in_allied_cities(view: &PlayerView, orders: &mut Vec<Order>) {
    let ally_city_at = |at: legatum_core::Hex| {
        view.cities.iter().any(|c| {
            c.pos == at && !view.same_team(view.me, c.owner) && view.allied(view.me, c.owner)
        })
    };
    let in_ally_city = |id: legatum_core::UnitId| {
        // A soldier that freed the city may stay.
        view.units.iter().any(|u| {
            u.id == id
                && !legatum_core::rules::is_military(u.kind)
                && view.cities.iter().any(|c| {
                    c.pos == u.pos
                        && !view.same_team(view.me, c.owner)
                        && view.allied(view.me, c.owner)
                })
        })
    };
    orders.retain(|o| match o {
        Order::SkipUnit { unit } | Order::SleepUnit { unit, .. } => !in_ally_city(*unit),
        Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. } => !ally_city_at(*to),
        _ => true,
    });
}

/// Occupation lock: a military unit that ends a move in one of our captured cities still at War
/// with its old owner is held there until Peace (rules 31, `rules::occupation::lock`), and the
/// engine's route ignores that. A unit bound elsewhere must not cross one: a strike stopped there
/// by fire is trapped for the rest of the war (issue 2104). A move whose route crosses one of
/// them gets an explicit route around them, or, with none, a Skip (clearing any stored
/// destination that would cross it next turn). Moves that end in such a city (a garrison) and
/// units already inside one are left alone.
pub(crate) fn route_around_own_locked_cities(view: &PlayerView, orders: &mut [Order]) {
    let locked: std::collections::BTreeSet<legatum_core::Hex> = view
        .cities
        .iter()
        .filter(|c| c.owner == view.me && c.occupation_lock.is_some())
        .map(|c| c.pos)
        .collect();
    if locked.is_empty() {
        return;
    }
    for o in orders.iter_mut() {
        let (unit, to, given) = match o {
            Order::MoveUnit { unit, to } => (*unit, *to, None),
            Order::MoveUnitPath { unit, to, path, .. } => (*unit, *to, Some(path.clone())),
            _ => continue,
        };
        let Some(u) = view.units.iter().find(|u| {
            u.id == unit
                && u.owner == view.me
                && u.military
                && !legatum_core::data::is_aircraft(u.kind)
        }) else {
            continue;
        };
        if locked.contains(&to) || locked.contains(&u.pos) || to == u.pos {
            continue;
        }
        let Some(route) = given.or_else(|| view.movement_path(view.me, u.kind, u.pos, to)) else {
            continue;
        };
        let crosses = route
            .iter()
            .take(route.len().saturating_sub(1))
            .any(|h| locked.contains(h));
        if !crosses {
            continue;
        }
        *o = match path_avoiding(view, u.kind, u.pos, to, &locked) {
            Some(path) => Order::MoveUnitPath {
                unit,
                to,
                path,
                // Keep the detour when blocked: the engine's own reroute may cross the city.
                stop_on_block: true,
            },
            None => Order::SkipUnit { unit },
        };
    }
}

/// A route `MoveUnitPath` validation accepts (explored passable tiles, open borders, no known
/// enemy before the destination) that never enters `avoid`.
fn path_avoiding(
    view: &PlayerView,
    kind: legatum_core::UnitKind,
    from: legatum_core::Hex,
    to: legatum_core::Hex,
    avoid: &std::collections::BTreeSet<legatum_core::Hex>,
) -> Option<Vec<legatum_core::Hex>> {
    let map = view.tiles.terrain_map(view.width, view.height);
    let to_idx = map.index(to)?;
    let attack = view.can_attack_peak(view.me, kind, to);
    let entry = view.entry_table(view.me, kind);
    let open_idx = |i: usize| entry.can_enter(view, view.tiles[i].owner);
    let exits = (!open_idx(map.index(from)?))
        .then(|| view.exit_distances_for(map, view.me, |h| view.index(h).is_some_and(open_idx)));
    let can_embark = view.can_embark_coast(view.me);
    let coast = |i: usize| !map.tiles[i].terrain.is_land();
    let enemy_at = |h: legatum_core::Hex| {
        view.units
            .iter()
            .any(|u| u.pos == h && view.at_war(view.me, u.owner))
            || view
                .cities
                .iter()
                .any(|c| c.pos == h && view.at_war(view.me, c.owner))
    };
    let path = legatum_core::path::find_path_by_index_dir(map, from, to, |ai, bi, dir| {
        let b = map.hex_at(bi);
        if bi != to_idx && (avoid.contains(&b) || enemy_at(b)) {
            return None;
        }
        let base = if bi == to_idx && attack {
            legatum_core::data::mountain_cost(view.tiles[bi].road != 0)
        } else {
            view.tile_move_cost_for(view.me, b)?
        };
        let border_ok =
            open_idx(bi) || (!open_idx(ai) && exits.as_deref().is_some_and(|d| d[bi] < d[ai]));
        if !border_ok {
            return None;
        }
        // The step costs of `PlayerView::movement_path_with`.
        if (can_embark && coast(bi)) || coast(ai) {
            return Some(1);
        }
        if map.tiles[bi].terrain == legatum_core::Terrain::Mountains {
            return Some(base + i32::from(view.has_unbridged_river(map.hex_at(ai), b)));
        }
        map.step_cost_dir(ai, bi, dir)
    })?;
    (!path.is_empty()).then_some(path)
}

/// Occupation lock: a locked unit cannot leave its city, disband, or shoot out of it,
/// and validation refuses those orders, so the AI never issues one.
pub(crate) fn drop_leaving_orders_of_locked_units(view: &PlayerView, orders: &mut Vec<Order>) {
    let locked_at = |id: legatum_core::UnitId| {
        view.units
            .iter()
            .find(|u| u.id == id && u.owner == view.me && u.occupation_lock.is_some())
            .map(|u| u.pos)
    };
    orders.retain(|o| match o {
        Order::MoveUnit { unit, to, .. } | Order::MoveUnitPath { unit, to, .. } => {
            locked_at(*unit).is_none_or(|at| at == *to)
        }
        Order::SetAutomation {
            unit,
            automation: Some(_),
            ..
        }
        | Order::DisbandUnit { unit }
        | Order::RangedAttack { unit, .. }
        | Order::SetAutoFire {
            unit,
            enabled: true,
            ..
        } => locked_at(*unit).is_none(),
        _ => true,
    });
}

/// Occupation lock: a captured city at war with its victim buys nothing,
/// and validation refuses it, so the AI never issues one. Its own cities carry the civ in
/// `CityView::occupation_lock` exactly while they are frozen.
pub(crate) fn drop_purchases_in_frozen_cities(view: &PlayerView, orders: &mut Vec<Order>) {
    orders.retain(|o| match o {
        Order::BuyItem { city, .. } => !view
            .cities
            .iter()
            .any(|c| c.id == *city && c.owner == view.me && c.occupation_lock.is_some()),
        _ => true,
    });
}

#[cfg(test)]
mod endgame_tests;
#[cfg(test)]
mod expansion_tests;
#[cfg(test)]
mod faction_tests;
#[cfg(test)]
mod india_settler_tests;
#[cfg(test)]
mod settler_scout_tests;
#[cfg(test)]
mod spend_hoard_tests;

#[cfg(test)]
mod occupation_lock_tests {
    use super::*;
    use legatum_core::{Hex, UnitId, UnitKind};

    /// Issue 2104: our Knight at (2,5) charges an enemy Arquebusier at (6,5); the straight route
    /// runs through our captured city at (4,5), still locked against its old owner.
    fn charge_through_locked_city() -> (PlayerView, Hex, Hex) {
        use crate::fixture::{ENEMY, ME, off};
        let city = off(4, 5);
        let target = off(6, 5);
        let mut view = crate::fixture::ViewBuilder::new(12, 12)
            .city(1, ME, city, 3)
            .unit(10, ME, UnitKind::Knight, off(2, 5))
            .unit(20, ENEMY, UnitKind::Arquebusier, target)
            .build();
        view.cities[0].occupation_lock = Some(ENEMY);
        (view, city, target)
    }

    fn charge(to: Hex) -> Vec<Order> {
        vec![Order::MoveUnit {
            unit: UnitId(10),
            to,
        }]
    }

    #[test]
    fn a_strike_is_routed_around_our_own_locked_city() {
        let (view, city, target) = charge_through_locked_city();
        let plain = view
            .movement_path(view.me, UnitKind::Knight, crate::fixture::off(2, 5), target)
            .expect("route");
        assert!(plain.contains(&city), "the engine's route crosses the city");
        let mut orders = charge(target);
        route_around_own_locked_cities(&view, &mut orders);
        let [
            Order::MoveUnitPath {
                unit,
                to,
                path,
                stop_on_block: true,
            },
        ] = orders.as_slice()
        else {
            panic!("expected a held detour, got {orders:?}");
        };
        assert_eq!((*unit, *to), (UnitId(10), target));
        assert!(!path.contains(&city), "detour avoids the city: {path:?}");
        assert_eq!(path.last(), Some(&target));
        let mut prev = crate::fixture::off(2, 5);
        for h in path {
            assert_eq!(prev.distance(*h), 1, "adjacent steps: {path:?}");
            prev = *h;
        }
        assert!(path.len() <= plain.len() + 2, "a short detour: {path:?}");
        crate::fixture::assert_valid(&view, &orders);

        // A given route through the city is replaced the same way.
        let mut given = vec![Order::MoveUnitPath {
            unit: UnitId(10),
            to: target,
            path: plain.clone(),
            stop_on_block: false,
        }];
        route_around_own_locked_cities(&view, &mut given);
        assert!(
            matches!(&given[..], [Order::MoveUnitPath { path, .. }] if !path.contains(&city)),
            "{given:?}"
        );
    }

    #[test]
    fn a_strike_with_no_way_around_is_skipped() {
        let (view, _, target) = charge_through_locked_city();
        let mut b = crate::fixture::ViewBuilder { view }.faction(legatum_core::Faction::Rome);
        for row in 0..12 {
            if row != 5 {
                b = b.terrain(
                    crate::fixture::off(4, row),
                    legatum_core::Terrain::Mountains,
                );
            }
        }
        let view = b.build();
        let mut orders = charge(target);
        route_around_own_locked_cities(&view, &mut orders);
        assert_eq!(orders, vec![Order::SkipUnit { unit: UnitId(10) }]);
    }

    #[test]
    fn garrisons_civilians_clear_routes_and_open_cities_are_untouched() {
        let (mut view, city, target) = charge_through_locked_city();
        // Moving into the locked city is a garrison order: kept.
        let mut garrison = charge(city);
        route_around_own_locked_cities(&view, &mut garrison);
        assert_eq!(garrison, charge(city));
        // A route that does not cross it: kept.
        let beside = crate::fixture::off(3, 3);
        let mut clear = charge(beside);
        route_around_own_locked_cities(&view, &mut clear);
        assert_eq!(clear, charge(beside));
        // A civilian is never locked: kept.
        view.units[0].kind = UnitKind::Settler;
        view.units[0].military = false;
        let mut civilian = charge(target);
        route_around_own_locked_cities(&view, &mut civilian);
        assert_eq!(civilian, charge(target));
        // No lock on the city (Peace, or never captured): kept.
        let (mut view, _, _) = charge_through_locked_city();
        view.cities[0].occupation_lock = None;
        let mut open = charge(target);
        route_around_own_locked_cities(&view, &mut open);
        assert_eq!(open, charge(target));
    }

    #[test]
    fn locked_units_get_no_leaving_orders() {
        let home = crate::fixture::off(5, 5);
        let mut view = crate::fixture::ViewBuilder::new(12, 12)
            .city(1, crate::fixture::ME, home, 3)
            .unit(10, crate::fixture::ME, UnitKind::Spearman, home)
            .unit(
                11,
                crate::fixture::ME,
                UnitKind::Spearman,
                crate::fixture::off(4, 5),
            )
            .build();
        let out = crate::fixture::off(6, 5);
        let orders = |to: Hex| {
            vec![
                Order::MoveUnit {
                    unit: UnitId(10),
                    to,
                },
                Order::MoveUnit {
                    unit: UnitId(10),
                    to: home,
                },
                Order::DisbandUnit { unit: UnitId(10) },
                Order::MoveUnit {
                    unit: UnitId(11),
                    to,
                },
                Order::SkipUnit { unit: UnitId(10) },
            ]
        };
        let mut all = orders(out);
        drop_leaving_orders_of_locked_units(&view, &mut all);
        assert_eq!(all, orders(out), "no locked unit: nothing is dropped");
        view.units[0].occupation_lock = Some(legatum_core::PlayerId(1));
        let mut kept = orders(out);
        drop_leaving_orders_of_locked_units(&view, &mut kept);
        let buy = || Order::BuyItem {
            city: legatum_core::CityId(1),
            item: legatum_core::ProductionItem::Unit {
                unit: UnitKind::Spearman,
            },
        };
        let mut bought = vec![buy()];
        drop_purchases_in_frozen_cities(&view, &mut bought);
        assert_eq!(
            bought,
            vec![buy()],
            "no record on the city: nothing dropped"
        );
        view.cities[0].occupation_lock = Some(legatum_core::PlayerId(1));
        drop_purchases_in_frozen_cities(&view, &mut bought);
        assert!(bought.is_empty());
        assert_eq!(
            kept,
            vec![
                Order::MoveUnit {
                    unit: UnitId(10),
                    to: home
                },
                Order::MoveUnit {
                    unit: UnitId(11),
                    to: out
                },
                Order::SkipUnit { unit: UnitId(10) },
            ]
        );
    }
}

#[cfg(test)]
mod automatic_garrison_tests {
    use super::*;
    use legatum_core::{PlayerId, UnitId, UnitKind};

    #[test]
    fn garrison_uses_the_armys_visible_ranged_target_choice() {
        let home = crate::fixture::off(5, 5);
        let enemy = crate::fixture::off(6, 5);
        let view = crate::fixture::ViewBuilder::new(12, 12)
            .city(1, crate::fixture::ME, home, 3)
            .unit(10, crate::fixture::ME, UnitKind::Archer, home)
            .unit(20, crate::fixture::ENEMY, UnitKind::Spearman, enemy)
            .build();
        assert_eq!(automatic_garrison_target(&view, UnitId(10)), Some(enemy));
        let mut peaceful = view.clone();
        peaceful.diplomacy.legacy = false;
        assert_eq!(automatic_garrison_target(&peaceful, UnitId(10)), None);
    }

    /// Rules 141: a shot at a fallen enemy city with nobody in it kills population. The planner
    /// takes it when nothing better is in reach; a garrison's standing auto-fire never does.
    #[test]
    fn the_planner_bombards_an_empty_fallen_city_but_auto_fire_does_not() {
        let home = crate::fixture::off(5, 5);
        let theirs = crate::fixture::off(7, 5);
        let mut view = crate::fixture::ViewBuilder::new(12, 12)
            .city(1, crate::fixture::ME, home, 3)
            .city(2, crate::fixture::ENEMY, theirs, 2)
            .unit(10, crate::fixture::ME, UnitKind::Archer, home)
            .build();
        view.cities.iter_mut().find(|c| c.pos == theirs).unwrap().hp = 0;
        assert_eq!(automatic_garrison_target(&view, UnitId(10)), None);
        let faction = view.faction_of(view.me);
        let planner = scripted::Planner::new(&view, knobs::Knobs::for_faction(faction), faction, 0);
        let archer = view.units.iter().find(|u| u.id == UnitId(10)).unwrap();
        assert_eq!(
            planner.best_shot(archer, &std::collections::BTreeMap::new()),
            Some(theirs)
        );
        // Not at its last population, which no shot can kill, nor once an ordered shot takes it
        // there.
        let mut last = view.clone();
        last.cities
            .iter_mut()
            .find(|c| c.pos == theirs)
            .unwrap()
            .population = 1;
        let at_floor =
            scripted::Planner::new(&last, knobs::Knobs::for_faction(faction), faction, 0);
        assert_eq!(
            at_floor.best_shot(archer, &std::collections::BTreeMap::new()),
            None
        );
        let mut volley =
            scripted::Planner::new(&view, knobs::Knobs::for_faction(faction), faction, 0);
        volley.orders.push(legatum_core::Order::RangedAttack {
            unit: UnitId(11),
            target: theirs,
        });
        assert_eq!(
            volley.best_shot(archer, &std::collections::BTreeMap::new()),
            None
        );
        // A real target in reach comes first.
        let mut both = view.clone();
        let spear = crate::fixture::ViewBuilder::new(12, 12)
            .unit(
                20,
                crate::fixture::ENEMY,
                UnitKind::Spearman,
                crate::fixture::off(6, 4),
            )
            .build()
            .units[0]
            .clone();
        both.units.push(spear);
        let planner = scripted::Planner::new(&both, knobs::Knobs::for_faction(faction), faction, 0);
        assert_eq!(
            planner.best_shot(archer, &std::collections::BTreeMap::new()),
            Some(crate::fixture::off(6, 4))
        );
    }

    /// Rules 141, the other side: a fallen city of ours with nobody in it and an enemy archer in
    /// range would lose population to every shot, so a free unit nearby goes in to shield it.
    #[test]
    fn a_free_unit_covers_our_empty_fallen_city_from_bombardment() {
        let fallen = crate::fixture::off(6, 6);
        let mut view = crate::fixture::ViewBuilder::new(20, 14)
            .city(1, crate::fixture::ME, crate::fixture::off(2, 6), 3)
            .city(2, crate::fixture::ME, fallen, 4)
            .city(3, crate::fixture::ENEMY, crate::fixture::off(16, 6), 3)
            .unit(
                10,
                crate::fixture::ME,
                UnitKind::Spearman,
                crate::fixture::off(4, 6),
            )
            .unit(
                20,
                crate::fixture::ENEMY,
                UnitKind::Archer,
                crate::fixture::off(8, 6),
            )
            .build();
        view.cities.iter_mut().find(|c| c.pos == fallen).unwrap().hp = 0;
        let mut p = crate::fixture::planner(&view, 1);
        p.plan_military();
        assert!(
            p.orders.iter().any(|o| matches!(o,
                legatum_core::Order::MoveUnit { unit, to } | legatum_core::Order::MoveUnitPath { unit, to, .. }
                    if *unit == UnitId(10) && *to == fallen)),
            "orders: {:?}",
            p.orders
        );
    }

    /// Barbarians never attack the Celts, so a Celtic garrison's standing auto-fire passes them
    /// by (`PlayerView::is_threat`); anyone else's garrison still shoots them, and the Celts can
    /// still shoot one by an explicit order (`Planner::best_shot`).
    #[test]
    fn auto_fire_skips_barbarians_for_the_celts_only() {
        let home = crate::fixture::off(5, 5);
        let camp_guard = crate::fixture::off(6, 5);
        for (faction, fires) in [
            (legatum_core::Faction::Celts, false),
            (legatum_core::Faction::Switzerland, true),
        ] {
            let view = crate::fixture::ViewBuilder::new(12, 12)
                .faction(faction)
                .city(1, crate::fixture::ME, home, 3)
                .unit(10, crate::fixture::ME, UnitKind::Archer, home)
                .unit(20, PlayerId::BARBARIAN, UnitKind::Spearman, camp_guard)
                .build();
            assert_eq!(
                automatic_garrison_target(&view, UnitId(10)),
                fires.then_some(camp_guard),
                "{faction:?}"
            );
            let planner =
                scripted::Planner::new(&view, knobs::Knobs::for_faction(faction), faction, 0);
            assert_eq!(
                planner.best_shot(&view.units[0], &std::collections::BTreeMap::new()),
                Some(camp_guard),
                "{faction:?}: an explicit shot at a barbarian is still chosen"
            );
        }
    }

    /// `PlayerView::units` also lists next turn's attackers on tiles out of sight; the engine
    /// refuses a shot at a tile the team cannot see.
    #[test]
    fn a_ranged_unit_does_not_shoot_at_a_tile_out_of_sight() {
        let home = crate::fixture::off(5, 5);
        let enemy = crate::fixture::off(6, 5);
        let mut view = crate::fixture::ViewBuilder::new(12, 12)
            .city(1, crate::fixture::ME, home, 3)
            .unit(10, crate::fixture::ME, UnitKind::Archer, home)
            .unit(20, crate::fixture::ENEMY, UnitKind::Spearman, enemy)
            .build();
        let faction = view.faction_of(view.me);
        let shot = |view: &PlayerView| {
            scripted::Planner::new(view, knobs::Knobs::for_faction(faction), faction, 0)
                .best_shot(&view.units[0], &std::collections::BTreeMap::new())
        };
        assert_eq!(shot(&view), Some(enemy));
        let i = view.index(enemy).unwrap();
        view.tiles[i].visible = false;
        assert_eq!(shot(&view), None);
    }

    /// With a barbarian and a rival both in range, a Celtic auto-fire takes the rival.
    #[test]
    fn celtic_auto_fire_still_takes_a_rival_beside_a_barbarian() {
        let home = crate::fixture::off(5, 5);
        let barbarian = crate::fixture::off(6, 5);
        let rival = crate::fixture::off(4, 5);
        let view = crate::fixture::ViewBuilder::new(12, 12)
            .faction(legatum_core::Faction::Celts)
            .city(1, crate::fixture::ME, home, 3)
            .unit(10, crate::fixture::ME, UnitKind::Archer, home)
            .unit(20, PlayerId::BARBARIAN, UnitKind::Spearman, barbarian)
            .unit(21, crate::fixture::ENEMY, UnitKind::Spearman, rival)
            .build();
        assert_eq!(automatic_garrison_target(&view, UnitId(10)), Some(rival));
    }

    #[test]
    fn walled_garrison_auto_fires_past_forest() {
        let home = crate::fixture::off(5, 5);
        let middle = crate::fixture::off(6, 5);
        let enemy = crate::fixture::off(7, 5);
        let view = crate::fixture::ViewBuilder::new(12, 12)
            .city(1, crate::fixture::ME, home, 3)
            .terrain(middle, legatum_core::Terrain::Forest)
            .unit(10, crate::fixture::ME, UnitKind::Archer, home)
            .unit(20, crate::fixture::ENEMY, UnitKind::Spearman, enemy)
            .build();
        assert_eq!(automatic_garrison_target(&view, UnitId(10)), None);
        let mut walled = view;
        walled.cities[0].walls = true;
        assert_eq!(automatic_garrison_target(&walled, UnitId(10)), Some(enemy));
    }

    /// `plan_exits` drops an exit move whose landing tile holds a friend stopped by an explicit
    /// non-move order, and cascades to any column member behind it on closed land.
    #[test]
    fn plan_exits_drops_exit_onto_friend_with_non_move_order() {
        use crate::fixture::{ENEMY, ME, ViewBuilder, off};
        // A 1-hex east-west corridor surrounded by ocean: (5,5) and (6,5) are closed enemy
        // land, (7,5) is open exit ground, and (8,5) is where the outside friend's stored goto
        // points (`continuing_outside` = true). Forest on (6,5) and (7,5) costs 2 moves so each
        // Spearman stops on the next tile instead of marching two tiles past it.
        let mut b = ViewBuilder::new(12, 10)
            .faction(legatum_core::Faction::Athens)
            .city(1, ME, off(1, 1), 2)
            .city(2, ENEMY, off(6, 7), 2)
            .unit(10, ME, UnitKind::Spearman, off(5, 5))
            .unit(11, ME, UnitKind::Spearman, off(6, 5))
            .unit(12, ME, UnitKind::Spearman, off(7, 5));
        for col in 0..12 {
            for row in 0..10 {
                let h = off(col, row);
                if !(row == 5 && (5..=8).contains(&col)) && h != off(1, 1) && h != off(6, 7) {
                    b = b.terrain(h, legatum_core::Terrain::Ocean);
                }
            }
        }
        b = b
            .terrain(off(6, 5), legatum_core::Terrain::Forest)
            .terrain(off(7, 5), legatum_core::Terrain::Forest);
        let mut view = b.build();
        // Disable legacy all-war so ENEMY's tiles are closed borders (Peace).
        view.diplomacy.legacy = false;
        for r in &mut view.diplomacy.relations {
            r.state = legatum_core::diplomacy::RelationState::Peace;
        }
        for col in [5, 6] {
            let idx = view.index(off(col, 5)).unwrap();
            view.tiles[idx].owner = Some(ENEMY);
        }
        // Unit 12 stands on the open landing tile (7,5) with a stored goto to (8,5), so
        // `exit_plans` expects it to vacate (7,5) and plans exits for unit 11 -> (7,5) and
        // unit 10 -> (6,5).
        let outside = view.units.iter_mut().find(|u| u.id == UnitId(12)).unwrap();
        outside.goto = Some(off(8, 5));
        outside.path = vec![off(8, 5)];
        // Sanity check: core's exit_plans really does plan exits for units 10 and 11.
        let plans = legatum_core::rules::movement::exit_plans(&view);
        assert_eq!(plans[&UnitId(11)].path.last(), Some(&off(7, 5)));
        assert_eq!(plans[&UnitId(10)].path.last(), Some(&off(6, 5)));

        // An explicit non-move order keeps unit 12 on (7,5): plan_exits must drop unit 11's exit
        // onto (7,5) and cascade to drop unit 10's exit onto (6,5).
        let mut orders = vec![Order::SkipUnit { unit: UnitId(12) }];
        plan_exits(&view, &mut orders);
        assert_eq!(orders, vec![Order::SkipUnit { unit: UnitId(12) }]);
    }

    /// A surprise War declared in the same order list opens the target's borders before movement
    /// and shrinks exit distances on adjacent closed land. `plan_exits` must project those wars
    /// so it emits routes core's `check_exit` accepts.
    #[test]
    fn plan_exits_projects_same_turn_surprise_wars() {
        use crate::fixture::{ENEMY, ME, ViewBuilder, off};
        let third = PlayerId(3);
        let third_team = legatum_core::TeamId(3);
        let mut b = ViewBuilder::new(12, 10)
            .faction(legatum_core::Faction::Athens)
            .city(1, ME, off(1, 1), 2)
            .city(2, ENEMY, off(6, 8), 2)
            .city(3, third, off(1, 8), 2)
            .unit(10, ME, UnitKind::Spearman, off(5, 5));
        for col in 0..12 {
            for row in 0..10 {
                let h = off(col, row);
                if !(row == 5 && (4..=7).contains(&col))
                    && h != off(1, 1)
                    && h != off(6, 8)
                    && h != off(1, 8)
                {
                    b = b.terrain(h, legatum_core::Terrain::Ocean);
                }
            }
        }
        let mut view = b.build();
        view.diplomacy.legacy = false;
        view.diplomacy.relations = [legatum_core::TeamId(2), third_team]
            .into_iter()
            .map(|other| legatum_core::diplomacy::Relation {
                a: legatum_core::TeamId(0),
                b: other,
                state: legatum_core::diplomacy::RelationState::Peace,
                effective_turn: 1,
                guarantee_until: 0,
                version: 0,
                security: None,
                war_id: None,
                declarers: Vec::new(),
            })
            .collect();
        // Corridor: (4,5) belongs to `third`, (5,5) and (6,5) belong to ENEMY, (7,5) is open.
        for (col, owner) in [(4, third), (5, ENEMY), (6, ENEMY)] {
            let idx = view.index(off(col, 5)).unwrap();
            view.tiles[idx].owner = Some(owner);
        }

        // Without DeclareWar, (4,5) is closed, so exit goes east via (6,5) -> (7,5).
        let mut peace_orders = Vec::new();
        plan_exits(&view, &mut peace_orders);
        assert!(
            matches!(
                peace_orders.as_slice(),
                [Order::MoveUnitPath { unit: UnitId(10), to, path, .. }]
                    if *to == off(7, 5) && path == &[off(6, 5), off(7, 5)]
            ),
            "peace exit should go east: {peace_orders:?}"
        );

        // With DeclareWar on `third`, (4,5) opens at once, making (5,5) distance 1 from open land:
        // stepping east onto (6,5) (also distance 1) would cross closed borders, so plan_exits
        // must exit west onto (4,5) instead.
        let mut war_orders = vec![Order::DeclareWar {
            against: third_team,
            breach: false,
        }];
        plan_exits(&view, &mut war_orders);
        assert!(
            war_orders.iter().any(|o| matches!(
                o,
                Order::MoveUnitPath { unit: UnitId(10), to, path, .. }
                    if *to == off(4, 5) && path == &[off(4, 5)]
            )),
            "war exit should step into newly opened land: {war_orders:?}"
        );
    }
}
