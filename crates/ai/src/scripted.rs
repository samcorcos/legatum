//! The scripted AI: knob-weighted heuristics over a PlayerView.
//!
//! One `Planner` is built per `orders()` call. It plans research, then cities (production, focus,
//! buying), then civilians (settlers, scouts), then the army. Each step records which units have
//! an order so no unit ever gets two, and which tiles units are headed for so they don't bounce.

use crate::Brain;
use crate::analysis::Ctx;
use crate::difficulty;
use crate::knobs::Knobs;
use legatum_core::rng::{Rng, purpose};
use legatum_core::state::Map;
use legatum_core::view::UnitView;
use legatum_core::{AiDifficulty, Faction, Hex, Order, PlayerId, PlayerView, UnitId};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// Lazily populated connected-component labels for `prospective.movement_path_with(entry, ..)`.
/// `0` = unvisited, `BLOCKED` = impassable or closed border, `1..` = component ID.
pub(crate) struct LazyRegionMap {
    open_owner: [bool; 257],
    can_embark: bool,
    regions: Vec<u32>,
    next_id: u32,
}

impl LazyRegionMap {
    const BLOCKED: u32 = u32::MAX;

    pub(crate) fn new(prospective: &PlayerView, entry: &legatum_core::view::EntryTable) -> Self {
        let mut open_owner = [false; 257];
        open_owner[usize::from(legatum_core::view::PACKED_NO_OWNER)] = true;
        for p in &prospective.players {
            open_owner[usize::from(p.id.0)] = entry.can_enter(prospective, Some(p.id));
        }
        open_owner[usize::from(legatum_core::PlayerId::BARBARIAN.0)] =
            entry.can_enter(prospective, Some(legatum_core::PlayerId::BARBARIAN));
        Self {
            open_owner,
            can_embark: prospective.can_embark_coast(prospective.me),
            regions: vec![0u32; prospective.tiles.len()],
            next_id: 1,
        }
    }

    #[inline(always)]
    fn passable(&self, packed: &[u16], owners: &[u16], idx: usize) -> bool {
        let info = packed[idx];
        let terrain_ok = (info >> legatum_core::view::PACKED_COST_SHIFT) != 0
            || (self.can_embark && (info & legatum_core::view::PACKED_COAST) != 0);
        terrain_ok && self.open_owner[usize::from(owners[idx])]
    }

    /// Ensure `start`'s connected component is flooded, returning its non-zero component ID
    /// (or `0` if `start` itself is impassable or closed-border).
    pub(crate) fn region_of(&mut self, prospective: &PlayerView, start: usize) -> u32 {
        let existing = self.regions[start];
        if existing == Self::BLOCKED {
            return 0;
        }
        if existing != 0 {
            return existing;
        }
        let (packed, _) = prospective.packed_tiles_for(prospective.me);
        let owners = prospective.tiles.packed_owners();
        if !self.passable(packed, owners, start) {
            self.regions[start] = Self::BLOCKED;
            return 0;
        }
        let id = self.next_id;
        self.next_id += 1;
        self.regions[start] = id;
        let table = crate::analysis::neighbor_table(prospective.width, prospective.height);
        thread_local! {
            static STACK: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) };
        }
        STACK.with(|cell| {
            let mut stack = cell.borrow_mut();
            stack.clear();
            stack.push(start);
            while let Some(i) = stack.pop() {
                for &j in &table[i] {
                    let j = j as usize;
                    if j != crate::analysis::OFF_MAP && self.regions[j] == 0 {
                        if self.passable(packed, owners, j) {
                            self.regions[j] = id;
                            stack.push(j);
                        } else {
                            self.regions[j] = Self::BLOCKED;
                        }
                    }
                }
            }
        });
        id
    }

    #[inline]
    pub(crate) fn labels(&self) -> &[u32] {
        &self.regions
    }
}

pub(crate) type MovementRegions = Rc<RefCell<LazyRegionMap>>;

/// Scoped RAII guard for `Planner::outlook_cache`. Holds `&Planner` so the borrow checker
/// forbids any `&mut Planner` mutation while memoization is active, and clears the cache on drop.
pub(crate) struct OutlookMemoGuard<'p, 'a>(&'p Planner<'a>);

impl Drop for OutlookMemoGuard<'_, '_> {
    fn drop(&mut self) {
        self.0.outlook_memo_active.set(false);
        self.0.outlook_cache.borrow_mut().clear();
    }
}

/// The scripted AI. Knobs are chosen per faction; decisions are deterministic given the view
/// and the seed plus prior observations. All evidence comes from PlayerView; session saves
/// preserve the observation memory.
pub struct ScriptedBrain {
    pub player: PlayerId,
    pub faction: Faction,
    pub seed: u64,
    pub knobs: Knobs,
    pub decisions: crate::DecisionParams,
    /// The faction's personality before difficulty scaling (built-in or tuned params).
    pub base: Knobs,
    pub difficulty: AiDifficulty,
    pub strategy: Option<crate::Strategy>,
    pub opponents: crate::opponents::OpponentAssessments,
    pub(crate) adaptation: crate::adaptation::Adaptation,
    pub(crate) strategy_switches: Vec<crate::opponents::StrategySwitch>,
    pub(crate) threat_log: Vec<crate::threat::ThreatEvent>,
    pub(crate) campaigns: crate::campaign::CampaignMemory,
    /// Current-turn Roman veterans committed to a founding action by `plan_rome_found_now`.
    pub(crate) rome_founders_now: BTreeSet<UnitId>,
    /// Replanning the same observation starts from the same campaign state. An
    /// actual turn advance commits the preceding decision to persistent memory.
    planning_campaigns: Option<(u32, crate::campaign::CampaignMemory)>,
    /// Hard routes strategy through its goal-driven plan (`plan.rs`). On by default; off only
    /// to measure the plan layer against the scripted rules it replaces.
    pub plan_layer: bool,
    /// Hard+Search: plan review points are decided by rollouts (`search`). None, the default,
    /// is plain Hard.
    pub search: Option<crate::search::SearchConfig>,
    pub(crate) search_log: Vec<crate::search::SearchEvent>,
    /// Rollout-only policy level (0 = full scripted Hard; see `SearchConfig::rollout_policy`).
    /// Never set on a brain that plays the real game.
    pub(crate) fast: u8,
    /// Diagnostic only (`SearchConfig::omniscient`): the true state, set by the simulator.
    pub(crate) oracle: Option<std::sync::Arc<legatum_core::GameState>>,
    /// Map-generation samples for unexplored terrain, one per determinization sample.
    prior_maps:
        std::sync::Mutex<std::collections::BTreeMap<u64, std::sync::Arc<crate::search::Prior>>>,
    /// Hard+Search Layer 1 strategic win-plan commitment memory (opt-in via `SearchConfig::win_plan`).
    pub(crate) win_plan: crate::search::win_plan::WinPlanMemory,
    /// What our own air strikes taught us about enemy Fighters (`air::AirMemory`).
    air_memory: std::sync::Mutex<crate::air::AirMemory>,
    /// Persistent operational resource allocation threaded through all downstream refinements.
    pub allocation: crate::OperationAllocation,
    /// Ephemeral per-turn merged allocation (`(turn, allocation)`) computed by
    /// `plan_staged_with_allocation` so `Brain::add_air_orders(&self, ...)` and
    /// `Brain::protected_units(&self, ...)` honor the same merged gold floor and protected
    /// units as `orders_staged`.
    last_turn_allocation: Option<(u32, crate::OperationAllocation)>,
    /// Ephemeral per-turn set of own aircraft that `joint_tactics` (`jta`) explicitly held on
    /// guard / suppressed from striking so `extend_air` does not overwrite those holds.
    jta_held_planes: Option<(u32, BTreeSet<UnitId>)>,
    /// Opt-in Phase 2 readable `i32` additive operation ranker (`op_ranker.rs`).
    /// `None` by default so shipped Hard remains 100% bit-identical.
    pub(crate) op_ranker: Option<crate::op_ranker::OpRankerConfig>,
}

#[cfg(test)]
mod saved_memory_tests {
    use super::*;
    use crate::fixture::{ME, ViewBuilder, off};
    use crate::search::win_plan::WinPosture;
    use legatum_core::UnitKind;

    fn hard() -> ScriptedBrain {
        ScriptedBrain::with_difficulty(Faction::India, 1, ME, AiDifficulty::Hard)
    }

    /// Issue 2410: a Bomber that came back damaged keeps its warning, and the win plan its
    /// commitment, through a save. A save from before these fields loads with neither.
    #[test]
    fn a_save_keeps_the_win_plan_and_where_our_bombers_were_intercepted() {
        let target = off(9, 4);
        let mut view = ViewBuilder::new(20, 10)
            .faction(Faction::India)
            .city(1, ME, off(4, 4), 3)
            .aircraft(30, UnitKind::Bomber, 1)
            .build();
        let mut brain = hard();
        brain.win_plan.posture = WinPosture::VpHoldDefense;
        brain.win_plan.committed_turn = view.turn;
        brain.remember_strikes(
            &view,
            &[Order::AirStrike {
                plane: UnitId(30),
                target,
            }],
        );
        let saved = serde_json::to_value(brain.opponent_memory().unwrap()).unwrap();
        view.turn += 1;
        view.aircraft[0].hp = 40;

        let mut loaded = hard();
        loaded.restore_opponent_memory(serde_json::from_value(saved.clone()).unwrap());
        assert_eq!(loaded.win_plan, brain.win_plan);
        assert_eq!(loaded.front_policy(&view).avoid, vec![target]);

        let mut older = saved;
        for field in ["win_plan", "air"] {
            assert!(older.as_object_mut().unwrap().remove(field).is_some());
        }
        let mut loaded = hard();
        loaded.restore_opponent_memory(serde_json::from_value(older).unwrap());
        assert_eq!(loaded.win_plan, Default::default());
        assert!(loaded.front_policy(&view).avoid.is_empty());
    }
}

#[cfg(test)]
mod sparta_war_policy_tests {
    use super::*;

    #[test]
    fn plain_hard_plays_the_sparta_war_policy_by_default() {
        // Hard Sparta retune (Refs #1050): keeps the conquest opening and capture-heal valuation
        // while clearing legacy pre-upkeep war-bloat overrides and raising the recovery floor to 50.
        let brain =
            ScriptedBrain::with_difficulty(Faction::Sparta, 1, PlayerId(0), AiDifficulty::Hard);
        let hard = brain.planner_decisions();
        assert_eq!(hard.sparta_force_campaign, 0);
        assert_eq!(hard.sparta_conquest_bundle, 0);
        assert_eq!(hard.sparta_march_min_hp, 50);
        assert_eq!(hard.recover_hp, 50);
        assert_eq!(hard.sparta_capture_heal_forecast, 1);
        assert_eq!(hard.army_hard_extra, 2);
    }

    #[test]
    fn hard_sparta_retune_leaves_easy_and_normal_unchanged() {
        let blank = crate::AiParams {
            schema: 1,
            name: "empty".into(),
            ..Default::default()
        };
        let builtin = crate::AiParams::builtin();
        for (label, hard, normal, easy) in [
            (
                "with_difficulty",
                ScriptedBrain::with_difficulty(Faction::Sparta, 1, PlayerId(0), AiDifficulty::Hard),
                ScriptedBrain::with_difficulty(
                    Faction::Sparta,
                    1,
                    PlayerId(0),
                    AiDifficulty::Normal,
                ),
                ScriptedBrain::with_difficulty(Faction::Sparta, 1, PlayerId(0), AiDifficulty::Easy),
            ),
            (
                "with_params(blank)",
                ScriptedBrain::with_params(
                    Faction::Sparta,
                    1,
                    PlayerId(0),
                    AiDifficulty::Hard,
                    &blank,
                ),
                ScriptedBrain::with_params(
                    Faction::Sparta,
                    1,
                    PlayerId(0),
                    AiDifficulty::Normal,
                    &blank,
                ),
                ScriptedBrain::with_params(
                    Faction::Sparta,
                    1,
                    PlayerId(0),
                    AiDifficulty::Easy,
                    &blank,
                ),
            ),
            (
                "with_params(builtin)",
                ScriptedBrain::with_params(
                    Faction::Sparta,
                    1,
                    PlayerId(0),
                    AiDifficulty::Hard,
                    &builtin,
                ),
                ScriptedBrain::with_params(
                    Faction::Sparta,
                    1,
                    PlayerId(0),
                    AiDifficulty::Normal,
                    &builtin,
                ),
                ScriptedBrain::with_params(
                    Faction::Sparta,
                    1,
                    PlayerId(0),
                    AiDifficulty::Easy,
                    &builtin,
                ),
            ),
        ] {
            assert_eq!(hard.base, crate::params::HARD_SPARTA_BASE_KNOBS, "{label}");
            assert_eq!(normal.base, Knobs::for_faction(Faction::Sparta), "{label}");
            assert_eq!(easy.base, Knobs::for_faction(Faction::Sparta), "{label}");
            for other in [normal, easy] {
                let d = other.planner_decisions();
                assert_eq!(d.army_hard_extra, 4, "{label}");
                assert_eq!(d.sparta_force_campaign, 1, "{label}");
                assert_eq!(d.sparta_conquest_bundle, 1, "{label}");
                assert_eq!(d.sparta_march_min_hp, 20, "{label}");
                assert_eq!(d.recover_hp, 20, "{label}");
            }
        }
    }
}

#[cfg(test)]
mod swiss_playbook_difficulty_tests {
    use super::*;

    #[test]
    fn expansion_level_three_changes_hard_swiss_only() {
        let hard = ScriptedBrain::with_difficulty(
            Faction::Switzerland,
            1,
            PlayerId(0),
            AiDifficulty::Hard,
        )
        .planner_decisions();
        let normal = ScriptedBrain::with_difficulty(
            Faction::Switzerland,
            1,
            PlayerId(0),
            AiDifficulty::Normal,
        )
        .planner_decisions();
        assert_eq!(hard.swiss_playbook, 3);
        assert_eq!(hard.settler_chain_priority, 1500);
        assert_eq!(hard.settler_min_site_score, 40);
        assert_eq!(normal.swiss_playbook, 2);
        assert_eq!(normal.settler_chain_priority, 500);
        assert_eq!(normal.settler_min_site_score, 60);
    }

    #[test]
    fn hard_rome_retune_leaves_easy_and_normal_unchanged() {
        let blank: crate::AiParams =
            serde_json::from_str(r#"{"schema":1,"name":"blank"}"#).unwrap();
        let builtin = crate::AiParams::builtin();
        let stock = Knobs::for_faction(Faction::Rome);
        let stock_dec = crate::DecisionParams::builtin_for(Faction::Rome);

        for (label, hard, normal, easy) in [
            (
                "with_difficulty",
                ScriptedBrain::with_difficulty(Faction::Rome, 1, PlayerId(0), AiDifficulty::Hard),
                ScriptedBrain::with_difficulty(Faction::Rome, 1, PlayerId(0), AiDifficulty::Normal),
                ScriptedBrain::with_difficulty(Faction::Rome, 1, PlayerId(0), AiDifficulty::Easy),
            ),
            (
                "with_params(blank)",
                ScriptedBrain::with_params(
                    Faction::Rome,
                    1,
                    PlayerId(0),
                    AiDifficulty::Hard,
                    &blank,
                ),
                ScriptedBrain::with_params(
                    Faction::Rome,
                    1,
                    PlayerId(0),
                    AiDifficulty::Normal,
                    &blank,
                ),
                ScriptedBrain::with_params(
                    Faction::Rome,
                    1,
                    PlayerId(0),
                    AiDifficulty::Easy,
                    &blank,
                ),
            ),
            (
                "with_params(builtin)",
                ScriptedBrain::with_params(
                    Faction::Rome,
                    1,
                    PlayerId(0),
                    AiDifficulty::Hard,
                    &builtin,
                ),
                ScriptedBrain::with_params(
                    Faction::Rome,
                    1,
                    PlayerId(0),
                    AiDifficulty::Normal,
                    &builtin,
                ),
                ScriptedBrain::with_params(
                    Faction::Rome,
                    1,
                    PlayerId(0),
                    AiDifficulty::Easy,
                    &builtin,
                ),
            ),
        ] {
            assert_eq!(hard.base, crate::params::HARD_ROME_BASE_KNOBS, "{label}");
            assert_eq!(hard.decisions.walls_near_enemy_bonus, 200, "{label}");

            assert_eq!(normal.base, stock, "{label}");
            assert_eq!(normal.decisions, stock_dec, "{label}");
            assert_eq!(easy.base, stock, "{label}");
            assert_eq!(easy.decisions, stock_dec, "{label}");
        }
    }
}

/// Below this health a player campaign member may move away from its target (Hard pulls it back
/// to heal); at or above it the leash keeps it on the target.
const CAMPAIGN_HEAL_HP: i32 = 50;

/// The same leash as `campaign_plan`, on the look-ahead's orders: a healthy member the search
/// would move farther from the target than it stands, or keep idle where the planner has it
/// act, plays its planner orders (`base`) instead. A member below `CAMPAIGN_HEAL_HP` may still
/// be pulled back to heal or held.
pub(crate) fn leash_search_orders(
    view: &PlayerView,
    target: legatum_core::CityId,
    found: Vec<Order>,
    base: Vec<Order>,
) -> Vec<Order> {
    let unit = legatum_core::rules::units::order_unit;
    let Some(pos) = view.cities.iter().find(|c| c.id == target).map(|c| c.pos) else {
        return base;
    };
    let healthy = |id: UnitId| {
        view.units
            .iter()
            .find(|u| u.id == id)
            .filter(|u| u.hp >= CAMPAIGN_HEAL_HP)
    };
    let acts = |o: &Order| {
        matches!(
            o,
            Order::MoveUnit { .. }
                | Order::MoveUnitPath { .. }
                | Order::RangedAttack { .. }
                | Order::Pillage { .. }
        )
    };
    let acting =
        |orders: &[Order], id: UnitId| orders.iter().any(|o| unit(o) == Some(id) && acts(o));
    let mut strays: BTreeSet<UnitId> = found
        .iter()
        .filter_map(|o| match o {
            Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. } => healthy(*unit)
                .filter(|u| to.distance(pos) > u.pos.distance(pos))
                .map(|u| u.id),
            _ => None,
        })
        .collect();
    // Nor does a healthy member sit out a turn the planner would have it act: the rollouts
    // can't see the defender's Gold or purchases, so sparing its wounds looks free when it
    // delays the capture.
    strays.extend(
        base.iter()
            .filter_map(unit)
            .filter(|id| healthy(*id).is_some() && acting(&base, *id) && !acting(&found, *id)),
    );
    found
        .into_iter()
        .filter(|o| unit(o).is_none_or(|u| !strays.contains(&u)))
        .chain(
            base.into_iter()
                .filter(|o| unit(o).is_some_and(|u| strays.contains(&u))),
        )
        .collect()
}

/// The player campaign look-ahead's budget: up to 512 rollouts of 8 turns for the battle at the
/// target, 8 per candidate (2 to screen), a soft cap of `cap_ms` on the caller's clock (read
/// between batches of 8 rollouts), and a turn sooner worth `CAMPAIGN_TURN_WEIGHT` Production.
pub fn campaign_search_config() -> crate::training::TrainingConfig {
    crate::training::TrainingConfig {
        rollouts: 8,
        screen: 2,
        max_rollouts_per_battle: 512,
        horizon: 8,
        cap_ms: 2_000,
        max_battles: 1,
        turn_weight: CAMPAIGN_TURN_WEIGHT,
        source: "campaign".into(),
        ..Default::default()
    }
}

/// What a turn sooner is worth to a campaign's look-ahead, in Production (Hard's battle search
/// uses 15). Its rollouts can't see the defender's Gold, so they expect the city to fall sooner
/// than it does; at 15, holding a turn to spare wounds looked free and the lab took fewer cities.
const CAMPAIGN_TURN_WEIGHT: i64 = 600;

impl ScriptedBrain {
    /// Run Hard's existing tactical planner on a small arena view, without asking its
    /// strategic layer to fund a campaign or choose production. Offline studies only.
    /// The view remains the sole source of information.
    pub fn tactical_orders(
        &self,
        view: &PlayerView,
        target_city: Option<legatum_core::CityId>,
    ) -> Vec<Order> {
        let mut p = Planner::new(view, self.knobs, self.faction, self.seed);
        p.difficulty = self.difficulty;
        p.decisions = self.planner_decisions();
        if let Some(city) = target_city.filter(|id| {
            view.cities
                .iter()
                .any(|c| c.id == *id && view.at_war(view.me, c.owner))
        }) {
            let _ = p.conquest_city.set(Some(city));
        }
        p.plan_siege_buys();
        p.plan_military();
        p.dedupe_first_steps();
        p.supported_defence_orders();
        self.finish(view, p)
    }

    /// Player campaigns (#1431): Hard's tactical planner pinned on `target`, for `members`
    /// only. Only members get orders; nothing is bought, upgraded or spent; no difficulty lapse.
    /// A leash keeps the force on the objective: a member never moves farther from the target
    /// than where it stands now. Hard's planner may still want a member elsewhere (a strike on
    /// another target, a staging tile out of the city's fire); the leash drops that move and the
    /// member marches on, or attacks, the target instead. Below half health a member may still
    /// pull back to heal. Members are not held back to wait for stragglers (that cost captures and units in
    /// the combat lab); an army that happens to gather earns the Prepared assault bonus in core.
    /// (A first version ran Hard's committed strike operation, `operation.rs`; it took fewer
    /// cities with twice the losses in the combat lab, so it was dropped.)
    pub fn campaign_orders(
        &self,
        view: &PlayerView,
        target: legatum_core::CityId,
        members: &[UnitId],
    ) -> Vec<Order> {
        self.campaign_plan(view, target, members).orders
    }

    /// `campaign_orders` with the campaign's phase, for the player's campaign card.
    pub fn campaign_plan(
        &self,
        view: &PlayerView,
        target: legatum_core::CityId,
        members: &[UnitId],
    ) -> CampaignPlan {
        let status = campaign_status(view, target, members);
        let Some(city) = view.cities.iter().find(|c| c.id == target) else {
            return CampaignPlan {
                orders: Vec::new(),
                ..status
            };
        };
        let pos = city.pos;
        let mut p = Planner::new(view, self.knobs, self.faction, self.seed);
        p.difficulty = self.difficulty;
        p.decisions = self.planner_decisions();
        let _ = p.conquest_city.set(Some(target));
        p.plan_military();
        p.dedupe_first_steps();
        p.supported_defence_orders();
        let here = |id: UnitId| view.units.iter().find(|u| u.id == id).map(|u| u.pos);
        // A healthy member never moves away from the target: Hard may want it elsewhere (a strike
        // on another target, a staging tile out of the city's fire), and the leash drops that move
        // and sends it at the target instead. A member below `CAMPAIGN_HEAL_HP` keeps Hard's move,
        // which may pull it back to heal.
        let mut leashed: Vec<UnitId> = Vec::new();
        let orders = std::mem::take(&mut p.orders)
            .into_iter()
            .filter(|o| {
                legatum_core::rules::units::order_unit(o).is_some_and(|u| members.contains(&u))
            })
            .filter(|o| match o {
                Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. } => {
                    let hurt = view
                        .units
                        .iter()
                        .any(|u| u.id == *unit && u.hp < CAMPAIGN_HEAL_HP);
                    let kept =
                        hurt || here(*unit).is_some_and(|at| to.distance(pos) <= at.distance(pos));
                    if !kept {
                        leashed.push(*unit);
                    }
                    kept
                }
                Order::UpgradeUnit { .. }
                | Order::UpgradeSiege { .. }
                | Order::DisbandUnit { .. } => false,
                _ => true,
            })
            .collect::<Vec<_>>();
        // Hard's planner may keep a member back as a city's garrison or a reserve. A campaign
        // member is the player's to send: one still outside the gathering ring with nothing to do
        // marches on the city instead (a member in its own city included), and so does one the
        // leash stopped, wherever it stands (beside the city, that is an attack).
        let acts = |o: &Order| {
            matches!(
                o,
                Order::MoveUnit { .. }
                    | Order::MoveUnitPath { .. }
                    | Order::RangedAttack { .. }
                    | Order::Pillage { .. }
            )
        };
        let idle: Vec<UnitId> = members
            .iter()
            .copied()
            .filter(|id| {
                view.units.iter().any(|u| {
                    u.id == *id
                        && u.owner == view.me
                        // The view's `moves_left` is what last turn left; the coming turn refreshes it.
                        && u.max_moves > 0
                        && u.occupation_lock.is_none()
                        && (leashed.contains(id)
                            || u.pos.distance(pos) > legatum_core::campaigns::GATHER_RADIUS)
                })
            })
            .filter(|id| {
                !orders
                    .iter()
                    .any(|o| legatum_core::rules::units::order_unit(o) == Some(*id) && acts(o))
            })
            .collect();
        let mut orders: Vec<Order> = orders
            .into_iter()
            .filter(|o| {
                legatum_core::rules::units::order_unit(o).is_none_or(|u| !idle.contains(&u))
            })
            .collect();
        orders.extend(
            idle.into_iter()
                .map(|unit| Order::MoveUnit { unit, to: pos }),
        );
        CampaignPlan { orders, ..status }
    }

    /// `campaign_orders` with a look-ahead: once members are in reach of the city, the battle
    /// search (`training.rs`) tries other orders for each member and plays every candidate a few
    /// turns ahead, keeping the one that takes the city soonest at the least cost. It searches a
    /// state built from the seat's own view (`search::determinize`), so it sees nothing the player
    /// cannot. `cfg` sets its budget. Only members get orders.
    pub fn campaign_search_orders(
        &self,
        view: &PlayerView,
        target: legatum_core::CityId,
        members: &[UnitId],
        cfg: &crate::training::TrainingConfig,
        clock: &dyn Fn() -> u64,
    ) -> Vec<Order> {
        let base = self.campaign_orders(view, target, members);
        let seed = self.seed ^ u64::from(view.turn);
        let prior = crate::search::prior_map(view, seed);
        let state = crate::search::determinize(view, &prior, seed);
        let only: BTreeSet<UnitId> = members.iter().copied().collect();
        let cfg = crate::training::TrainingConfig {
            campaign: members.to_vec(),
            ..cfg.clone()
        };
        let mut run = crate::training::TrainingRun::with_units(
            &state,
            BTreeMap::from([(view.me, base.clone())]),
            &cfg,
            &[],
            |b| b.city == Some(target),
            Some(&only),
        );
        if run.is_done() {
            return base;
        }
        let start = clock();
        while !run.step(8, clock().saturating_sub(start)) {}
        let unit = legatum_core::rules::units::order_unit;
        let mut result = run.finish(clock().saturating_sub(start));
        let found: Vec<Order> = result
            .orders
            .remove(&view.me)
            .unwrap_or_default()
            .into_iter()
            .filter(|o| unit(o).is_some_and(|u| only.contains(&u)))
            .collect();
        leash_search_orders(view, target, found, base)
    }

    /// `campaign_plan` with the look-ahead's orders (`campaign_search_orders` on
    /// `campaign_search_config`): what the game plays for a player campaign. `clock` (ms) softly
    /// enforces the config's time cap, read between batches of 8 rollouts; the best orders found
    /// by then are played.
    pub fn campaign_search_plan(
        &self,
        view: &PlayerView,
        target: legatum_core::CityId,
        members: &[UnitId],
        clock: &dyn Fn() -> u64,
    ) -> CampaignPlan {
        let status = campaign_status(view, target, members);
        CampaignPlan {
            orders: self.campaign_search_orders(
                view,
                target,
                members,
                &campaign_search_config(),
                clock,
            ),
            ..status
        }
    }

    /// Faction knobs scaled for `difficulty` (see `difficulty.rs`).
    pub fn with_difficulty(
        faction: Faction,
        seed: u64,
        player: PlayerId,
        difficulty: AiDifficulty,
    ) -> Self {
        let base = crate::params::builtin_base(faction, difficulty);
        let knobs = difficulty::scale_knobs(base, difficulty);
        Self {
            difficulty,
            base,
            decisions: crate::DecisionParams::builtin_for_difficulty(faction, difficulty),
            ..Self::with_knobs(faction, seed, player, knobs)
        }
    }

    /// Tuned decision parameters (`--ai-params`) for this faction and difficulty.
    pub fn with_params(
        faction: Faction,
        seed: u64,
        player: PlayerId,
        difficulty: AiDifficulty,
        params: &crate::AiParams,
    ) -> Self {
        Self {
            difficulty,
            base: params.base_for(faction, difficulty),
            decisions: params.decisions_for(faction, difficulty),
            ..Self::with_knobs(faction, seed, player, params.knobs(faction, difficulty))
        }
    }

    pub fn new(faction: Faction, seed: u64, player: PlayerId) -> Self {
        Self::with_knobs(faction, seed, player, Knobs::for_faction(faction))
    }

    pub fn with_knobs(faction: Faction, seed: u64, player: PlayerId, knobs: Knobs) -> Self {
        Self {
            player,
            faction,
            seed,
            knobs: knobs.clamped(),
            decisions: crate::DecisionParams::builtin_for(faction),
            base: Knobs::for_faction(faction),
            difficulty: AiDifficulty::Normal,
            strategy: None,
            opponents: Default::default(),
            adaptation: Default::default(),
            strategy_switches: Vec::new(),
            threat_log: Vec::new(),
            campaigns: Default::default(),
            rome_founders_now: BTreeSet::new(),
            planning_campaigns: None,
            plan_layer: true,
            search: None,
            search_log: Vec::new(),
            fast: 0,
            oracle: None,
            prior_maps: Default::default(),
            win_plan: Default::default(),
            air_memory: Default::default(),
            allocation: Default::default(),
            last_turn_allocation: None,
            jta_held_planes: None,
            op_ranker: None,
        }
    }

    /// Install an enforceable `OperationAllocation` (gold floor, protected units, reserved
    /// production cities, and research priority) honored end-to-end across all passes.
    ///
    /// Live play derives the turn's merged `gold_floor` automatically from `city_buy_savings`,
    /// `closing_tribute_reserve_for(&orders)`, and `operation_reserve_for(&orders)` (including an
    /// active `Defend` operation's outstanding
    /// emergency defender reserve, net of surviving emergency defense buys and frontline upgrades),
    /// protects active `Operation` roster units in `protected_units` (keeping live `Defend`
    /// roster units editable in `joint_tactics` defensive/field theaters while fixed against
    /// `TheaterKind::Attack` and non-operation macro/civilian/upgrade/retirement passes), and
    /// registers the defended city in `reserved_production_cities`.
    /// Stale entries (dead units, lost cities, already-known `research_priority`, and expired
    /// `expires_turn`) are pruned automatically at the start of every turn in
    /// `plan_staged_with_allocation`.
    pub fn set_allocation(&mut self, allocation: crate::OperationAllocation) {
        self.allocation = allocation;
        self.last_turn_allocation = None;
        self.jta_held_planes = None;
    }

    /// Read the currently active operational resource allocation.
    pub fn allocation(&self) -> &crate::OperationAllocation {
        &self.allocation
    }

    /// Hard+Search: this brain decides its plan review points by rollouts.
    pub fn with_search(mut self, config: crate::search::SearchConfig) -> Self {
        self.search = Some(config);
        self
    }

    /// Opt-in Phase 2 readable `i32` additive operation ranker (`op_ranker.rs`).
    /// `min_margin` is in `weights.score_unit` units; `OpRankerWeights::ZERO` leaves shipped Hard
    /// 100% unchanged.
    pub fn with_op_ranker(
        mut self,
        weights: crate::op_ranker::OpRankerWeights,
        min_margin: i64,
    ) -> Self {
        self.op_ranker = Some(crate::op_ranker::OpRankerConfig::new(weights, min_margin));
        self
    }

    /// Opt-in Phase 2 readable `i32` additive operation ranker with full configuration.
    pub fn with_op_ranker_config(mut self, config: crate::op_ranker::OpRankerConfig) -> Self {
        self.op_ranker = Some(config);
        self
    }

    /// A rollout copy playing rollout policy level `fast` (`SearchConfig::rollout_policy`).
    pub(crate) fn rollout_copy_with(&self, fast: u8) -> Self {
        let mut b = self.rollout_copy();
        b.fast = fast;
        b
    }

    #[doc(hidden)]
    pub fn rollout_copy(&self) -> Self {
        Self {
            player: self.player,
            faction: self.faction,
            seed: self.seed,
            knobs: self.knobs,
            decisions: self.decisions,
            base: self.base,
            difficulty: self.difficulty,
            strategy: self.strategy,
            opponents: self.opponents.clone(),
            adaptation: self.adaptation,
            strategy_switches: Vec::new(),
            threat_log: Vec::new(),
            campaigns: self.campaigns.clone(),
            rome_founders_now: BTreeSet::new(),
            planning_campaigns: None,
            plan_layer: self.plan_layer,
            // A rollout copy never runs nested lookahead rollouts; its continuation layers
            // follow the outer config's explicit `RolloutContinuation` policy.
            search: self
                .search
                .and_then(|c| c.rollout_continuation.continuation_search_config(c)),
            search_log: Vec::new(),
            fast: 0,
            oracle: None,
            prior_maps: Default::default(),
            win_plan: self.win_plan,
            air_memory: std::sync::Mutex::new(self.air_memory.lock().expect("air memory").clone()),
            allocation: self.allocation.clone(),
            last_turn_allocation: self.last_turn_allocation.clone(),
            jta_held_planes: None,
            // Rollouts never start new ranked operations; keep lookahead copies non-recursive.
            op_ranker: None,
        }
    }

    /// Commit an operation (gene `operations`, `operation.rs`; offline only). The planning
    /// memo of this turn is dropped so the next pass sees it.
    #[doc(hidden)]
    pub fn set_operation(&mut self, operation: crate::operation::Operation) {
        self.campaigns.operation = Some(operation);
        self.planning_campaigns = None;
    }

    /// The map-generation sample `index` for unexplored terrain (fixed for the whole game).
    pub(crate) fn prior_map(
        &self,
        view: &PlayerView,
        index: u64,
    ) -> std::sync::Arc<crate::search::Prior> {
        let mut maps = self.prior_maps.lock().expect("prior map cache");
        maps.entry(index)
            .or_insert_with(|| {
                let seed = Rng::derive(self.seed, &[0x5EA4_C403, index]).next_u64();
                std::sync::Arc::new(crate::search::prior_map(view, seed))
            })
            .clone()
    }

    pub fn with_strategy(
        faction: Faction,
        seed: u64,
        player: PlayerId,
        strategy: crate::Strategy,
    ) -> Self {
        Self {
            strategy: Some(strategy),
            ..Self::with_knobs(faction, seed, player, strategy.knobs())
        }
    }
}

impl ScriptedBrain {
    pub(crate) fn planner_decisions(&self) -> crate::DecisionParams {
        let mut decisions = self.decisions;
        // Easy and Normal preserve legacy tape pins (symmetric 1:1 tactical trades, promotion-blind).
        if self.difficulty != AiDifficulty::Hard {
            decisions.unit_preservation = 100;
            decisions.veteran_value_percent = 0;
        }
        // The third Swiss playbook level was measured for Hard alone. Easy and Normal keep
        // the level-two Settler valuation even when Hard Switzerland uses level three.
        if self.faction == Faction::Switzerland
            && self.difficulty != AiDifficulty::Hard
            && decisions.swiss_playbook >= 3
        {
            decisions.swiss_playbook = 2;
        }
        decisions.for_faction(self.faction)
    }

    pub(crate) fn planner_with<'a>(
        &'a self,
        view: &'a PlayerView,
        production_trace: bool,
    ) -> Planner<'a> {
        let mut p = self.planner_through_plan(view, production_trace);
        p.pass("plan");
        p.plan_diplomacy();
        p.pass("execute_snipe");
        p.execute_snipe();
        p.pass("plan_egress");
        p.plan_egress();
        p.plan_research();
        p.plan_yields();
        p.pass("age_cards");
        if p.plays_missions() {
            p.choose_missions();
        } else {
            p.plan_age_cards();
        }
        p.pass("execute_hold");
        if p.active_defend_operation().is_none() {
            p.execute_hold();
        }
        p.pass("cities");
        p.plan_city_purchase();
        p.operation_buys();
        p.plan_siege_buys();
        p.plan_cities();
        p.plan_provinces();
        p.plan_raze();
        p.pass("plan_settlers");
        p.plan_settlers();
        p.plan_rome_peace_siege_buys();
        p.pass("stalk_settlers");
        p.stalk_settlers();
        p.pass("refresh_stale_nominee");
        p.refresh_stale_nominee();
        p.pass("plan_scouts");
        p.plan_scouts();
        p.choose_stance();
        p.plan_military();
        p.tag_buys("after_cities");
        p.pass("dedupe_first_steps");
        p.dedupe_first_steps();
        p.pass("defend_support");
        p.defend_city_support_orders();
        p.supported_defence_orders();
        p.pass("guard_capital");
        p.guard_capital();
        p.enforce_purchase_generation();
        p.pass("finish_for_score");
        p.finish_for_score();
        p.release_retiring_units();
        let dropped_for_floor = p.allocation.enforce_gold_floor(view, &mut p.orders);
        if !dropped_for_floor.is_empty()
            && let Some(trace) = &p.decision_trace
        {
            let mut decisions = trace.borrow_mut();
            for (order, cost) in dropped_for_floor {
                let mut row = crate::DecisionOption::new(
                    "allocation",
                    format!("gold_floor={}: {order:?}", p.allocation.gold_floor),
                    "refused",
                );
                row.gate = Some("gold_floor".into());
                row.commitment = Some("gold_floor_enforced".into());
                row.displaced_by = Some(format!(
                    "dropped discretionary purchase (cost {cost}g) to hold gold_floor={}",
                    p.allocation.gold_floor
                ));
                decisions.push(row);
            }
        }
        p.enforce_reserved_production();
        p.pass("end");
        p
    }

    /// The planner as diplomacy sees it: set up, the campaign reconciled and the plan chosen.
    fn planner_through_plan<'a>(
        &'a self,
        view: &'a PlayerView,
        production_trace: bool,
    ) -> Planner<'a> {
        let knobs = crate::plan::Posture::apply(self.campaigns.plan.posture, self.adapted_knobs());
        let mut p = Planner::new(view, knobs, self.faction, self.seed);
        p.personality_aggression = self.knobs.aggression;
        p.campaigns = self.campaigns.clone();
        p.allocation = self.allocation.clone();
        p.opponents = Some(&self.opponents);
        p.difficulty = self.difficulty;
        p.decisions = self.planner_decisions();
        p.strategy = if self.adaptation == crate::adaptation::Adaptation::Expand
            && self.strategy == Some(crate::Strategy::Rush)
        {
            Some(crate::Strategy::Wide)
        } else {
            self.strategy
        };
        if self.search.is_some_and(|c| c.holds) {
            p.campaigns.plan.holds = true;
        }
        if self.search.is_some_and(|c| c.fronts) {
            p.campaigns.plan.fronts = true;
        }
        // A searched stance is this turn's alone: chosen again before the army moves.
        if self.search.is_some_and(|c| c.stances) {
            p.campaigns.plan.stance = None;
        }
        p.fast = self.fast;
        p.search = self
            .search
            .filter(|_| p.difficulty == AiDifficulty::Hard)
            .map(|config| crate::search::SearchHook {
                config,
                brain: self,
                oracle: self.oracle.as_deref().filter(|_| config.omniscient),
            });
        p.op_ranker = if p.difficulty == AiDifficulty::Hard {
            self.op_ranker.or_else(|| {
                self.search
                    .filter(|c| c.op_ranker)
                    .map(|_| crate::op_ranker::OpRankerConfig::builtin())
            })
        } else {
            None
        };
        p.plan_routing = self.plan_layer && crate::plan::routes_plans(self.difficulty);
        if production_trace {
            p.production_trace = Some(Default::default());
            p.pass_trace = Some(PassTrace::default());
            p.decision_trace = Some(Default::default());
        }
        p.spare_own_camp_guards();
        p.prepare_hard_defense();
        p.note_city_sightings();
        p.review_operation();
        p.start_defend_operation();
        p.start_second_front();
        p.start_ranked_operation();
        p.review_operation();
        p.update_roster();
        p.reconcile_campaign();
        p.choose_plan();
        p.choose_rome_opening();
        p.choose_rome_second_war();
        p.note_operation_took();
        p
    }

    /// Final orders from a planning pass, recording threat-driven decisions in `log`.
    pub(crate) fn finish_logged(
        &self,
        view: &PlayerView,
        p: &mut Planner<'_>,
        log: &mut Vec<crate::threat::ThreatEvent>,
    ) -> Vec<Order> {
        let orders = std::mem::take(&mut p.orders);
        let orders = difficulty::lapse(orders, self.difficulty, self.seed, view, &p.assault_groups);
        p.adopt_started_siege(view, &orders);
        p.note_war_fights(&orders);
        crate::threat::log_decisions(p, &orders, log);
        orders
    }

    pub(crate) fn finish(&self, view: &PlayerView, p: Planner<'_>) -> Vec<Order> {
        difficulty::lapse(
            p.orders,
            self.difficulty,
            self.seed,
            view,
            &p.assault_groups,
        )
    }
}

/// Diagnostics: one turn's orders as each stage of the live path saw them. `proposed` is what the
/// planner emitted; every later stage lists what it added and what it rejected, with the reason;
/// `executed` is exactly what `Brain::orders` returns. Recording never changes a decision.
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct OrderTrace {
    #[serde(skip)]
    active: bool,
    pub proposed: Vec<Order>,
    pub stages: Vec<OrderStage>,
    pub executed: Vec<Order>,
    /// What every idle city weighed and chose (a city given production by an earlier planning
    /// step, such as an emergency, a victory or a faction goal, has no entry).
    pub production: Vec<crate::production::ProductionTrace>,
    /// Per unit, the planning passes that gave or changed its order, in order (the last one
    /// set the proposed order); `-pass` marks a pass that dropped the unit's order.
    pub passes: BTreeMap<u32, Vec<&'static str>>,
    /// Production orders by city, including passes before routine scoring.
    pub city_passes: BTreeMap<u32, Vec<&'static str>>,
    #[serde(skip)]
    pub(crate) city_choices: Vec<(Order, &'static str)>,
    pub production_defense: Vec<crate::production::ProductionDefenseTrace>,
    /// Options seen by the live Hard planner, including gates before valuation.
    pub decisions: Vec<crate::DecisionOption>,
    /// Resolution snapshot of the turn's selected strategic plan (for truthful trace labels).
    #[serde(skip)]
    pub(crate) plan_resolution: crate::decision_trace::PlanResolution,
}

/// Diagnostics: which planning pass produced each unit order (`Planner::pass`).
#[derive(Clone, Debug, Default)]
pub(crate) struct PassTrace {
    current: &'static str,
    snapshot: Vec<Order>,
    by_unit: BTreeMap<u32, Vec<&'static str>>,
    by_city: BTreeMap<u32, Vec<&'static str>>,
    choices: Vec<(Order, &'static str)>,
}

impl PassTrace {
    /// Credit every unit order new since the last mark to the pass that just ran.
    fn mark(&mut self, orders: &[Order], next: &'static str) {
        let unit = legatum_core::rules::units::order_unit;
        for o in orders {
            if let Order::SetProduction { city, .. } | Order::BuyItem { city, .. } = o
                && !self.snapshot.contains(o)
            {
                self.by_city.entry(city.0).or_default().push(self.current);
                self.choices.push((o.clone(), self.current));
            }
            if let Some(u) = unit(o)
                && !self.snapshot.contains(o)
            {
                let chain = self.by_unit.entry(u.0).or_default();
                if chain.last() != Some(&self.current) {
                    chain.push(self.current);
                }
            }
        }
        for o in &self.snapshot {
            if let Some(u) = unit(o)
                && !orders.contains(o)
                && !orders.iter().any(|x| unit(x) == Some(u))
            {
                self.by_unit.entry(u.0).or_default().push("-");
            }
        }
        self.snapshot = orders.to_vec();
        self.current = next;
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct OrderStage {
    pub name: &'static str,
    pub added: Vec<Order>,
    pub rejected: Vec<RejectedOrder>,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct RejectedOrder {
    pub order: Order,
    pub reason: &'static str,
}

impl OrderTrace {
    fn recording() -> Self {
        Self {
            active: true,
            ..Self::default()
        }
    }

    /// The orders as they stand before a stage, kept only when recording.
    fn before(&self, orders: &[Order]) -> Vec<Order> {
        if self.active {
            orders.to_vec()
        } else {
            Vec::new()
        }
    }

    /// Record what a stage changed: orders gone from `after` are rejected with `reason`, orders
    /// new in `after` are added (in their order).
    fn stage(
        &mut self,
        name: &'static str,
        reason: &'static str,
        before: Vec<Order>,
        after: &[Order],
    ) {
        if !self.active {
            return;
        }
        let mut unmatched: Vec<Option<&Order>> = after.iter().map(Some).collect();
        let mut rejected = Vec::new();
        for order in before {
            match unmatched
                .iter_mut()
                .find(|slot| slot.is_some_and(|o| *o == order))
            {
                Some(slot) => *slot = None,
                None => rejected.push(RejectedOrder { order, reason }),
            }
        }
        let added = unmatched.into_iter().flatten().cloned().collect();
        self.stages.push(OrderStage {
            name,
            added,
            rejected,
        });
    }
}

#[cfg(test)]
mod order_trace_tests {
    use super::*;

    #[test]
    fn production_passes_record_early_overrides_and_replacements() {
        let mut trace = PassTrace::default();
        let city = legatum_core::CityId(7);
        let unit = Order::SetProduction {
            city,
            item: legatum_core::ProductionItem::Unit {
                unit: legatum_core::UnitKind::Spearman,
            },
        };
        let building = Order::SetProduction {
            city,
            item: legatum_core::ProductionItem::Building {
                building: legatum_core::BuildingKind::Granary,
            },
        };
        trace.mark(&[], "emergency_production");
        trace.mark(std::slice::from_ref(&unit), "routine_production");
        trace.mark(std::slice::from_ref(&unit), "fund_production_runway");
        trace.mark(&[building], "end");
        assert_eq!(
            trace.by_city[&7],
            vec!["emergency_production", "fund_production_runway"]
        );
        assert!(trace.by_unit.is_empty());
    }

    #[test]
    fn a_stage_lists_rejections_with_reasons_and_additions_in_order() {
        let skip = |n| Order::SkipUnit { unit: UnitId(n) };
        let sleep = |n| Order::SleepUnit {
            unit: UnitId(n),
            until_healed: false,
        };
        let mut trace = OrderTrace::recording();
        let before = vec![skip(1), skip(2), skip(2), skip(3)];
        let after = vec![skip(1), sleep(9), skip(2), sleep(8)];
        trace.stage("test", "why", before, &after);
        let stage = &trace.stages[0];
        let rejected: Vec<_> = stage
            .rejected
            .iter()
            .map(|r| (&r.order, r.reason))
            .collect();
        assert_eq!(rejected, [(&skip(2), "why"), (&skip(3), "why")]);
        assert_eq!(stage.added, [sleep(9), sleep(8)]);
        // An untraced run records nothing and copies nothing.
        let mut off = OrderTrace::default();
        assert!(off.before(&after).is_empty());
        off.stage("test", "why", after.clone(), &[]);
        assert!(off.stages.is_empty());
    }
}

impl ScriptedBrain {
    /// A copy that keeps every observation and log, so it plans exactly as `self` would this
    /// turn. Diagnostics only: it lets a `&self` diagnostic run the live path.
    fn diagnostic_copy(&self) -> Self {
        Self {
            player: self.player,
            faction: self.faction,
            seed: self.seed,
            knobs: self.knobs,
            decisions: self.decisions,
            base: self.base,
            difficulty: self.difficulty,
            strategy: self.strategy,
            opponents: self.opponents.clone(),
            adaptation: self.adaptation,
            strategy_switches: self.strategy_switches.clone(),
            threat_log: self.threat_log.clone(),
            campaigns: self.campaigns.clone(),
            rome_founders_now: self.rome_founders_now.clone(),
            planning_campaigns: self.planning_campaigns.clone(),
            plan_layer: self.plan_layer,
            search: self.search,
            search_log: self.search_log.clone(),
            fast: self.fast,
            oracle: self.oracle.clone(),
            prior_maps: Default::default(),
            win_plan: self.win_plan,
            air_memory: std::sync::Mutex::new(self.air_memory.lock().expect("air memory").clone()),
            allocation: self.allocation.clone(),
            last_turn_allocation: self.last_turn_allocation.clone(),
            jta_held_planes: self.jta_held_planes.clone(),
            op_ranker: self.op_ranker,
        }
    }

    /// Diagnostics: this turn's orders and the trace of how they were reached. Runs the live
    /// path (`Brain::orders`) on this brain, so the orders and the memory left behind are exactly
    /// those of an untraced call.
    #[doc(hidden)]
    pub fn order_diagnosis(&mut self, view: &PlayerView) -> (Vec<Order>, OrderTrace) {
        let mut trace = OrderTrace::recording();
        let orders = self.orders_staged(view, &mut trace);
        trace.executed = orders.clone();
        crate::decision_trace::complete_production(&mut trace, view, &orders);
        crate::decision_trace::reconcile(
            &mut trace.decisions,
            view,
            &orders,
            &trace.stages,
            &trace.passes,
            &trace.city_passes,
            &trace.plan_resolution,
            self.campaigns.operation.as_ref(),
        );
        (orders, trace)
    }

    /// Diagnostics: this turn's orders (exactly those `orders` returns) plus what every idle city
    /// weighed and chose. Works on a copy: this brain's memory is untouched.
    #[doc(hidden)]
    pub fn production_diagnosis(
        &self,
        view: &PlayerView,
    ) -> (Vec<Order>, Vec<crate::production::ProductionTrace>) {
        let (orders, trace) = self.diagnostic_copy().order_diagnosis(view);
        (orders, trace.production)
    }

    /// Diagnostics: why Settler `unit` got this turn's order (its plan branch, the verdict on
    /// its own tile and the best site of each kind) and, given `probe`, the site search's
    /// verdict on that tile too. Works on a copy: memory is untouched.
    #[doc(hidden)]
    pub fn settler_diagnosis(
        &self,
        view: &PlayerView,
        unit: legatum_core::UnitId,
        probe: Option<legatum_core::Hex>,
    ) -> Vec<String> {
        let mut copy = self.diagnostic_copy();
        crate::civilians::trace_settler(unit, probe, || copy.order_diagnosis(view)).1
    }
}

impl ScriptedBrain {
    /// Diagnostics: how this AI would answer a Peace with `against` this turn, as its
    /// diplomacy sees it (after the plan is chosen), and why.
    #[doc(hidden)]
    pub fn peace_diagnosis(
        &self,
        view: &PlayerView,
        against: legatum_core::TeamId,
    ) -> crate::PeaceDiagnosis {
        let affordable = crate::supply::affordable(view);
        self.planner_through_plan(&affordable, false)
            .peace_diagnosis(against)
    }

    pub(crate) fn quote_copy(&self) -> Self {
        let mut copy = self.rollout_copy();
        copy.planning_campaigns = self.planning_campaigns.clone();
        copy.search = self.search;
        copy.oracle = self.oracle.clone();
        copy.op_ranker = self.op_ranker;
        copy
    }

    /// Read-only valuation query: exact Gold threshold at which this AI accepts an incoming
    /// `kind` offer from `from_team` (positive = proposer pays AI, negative = AI pays proposer).
    pub fn suggest_deal_gold(
        &self,
        view: &PlayerView,
        from_team: legatum_core::TeamId,
        kind: legatum_core::diplomacy::TreatyKind,
        gold_per_turn: i32,
        max_payer_gold: i32,
        max_receiver_gold: i32,
    ) -> crate::DealSuggestion {
        self.suggest_deal_gold_with_resources(
            view,
            from_team,
            kind,
            gold_per_turn,
            &[],
            max_payer_gold,
            max_receiver_gold,
        )
    }

    /// Read-only valuation query with optional strategic resource lease terms.
    #[allow(clippy::too_many_arguments)]
    pub fn suggest_deal_gold_with_resources(
        &self,
        view: &PlayerView,
        from_team: legatum_core::TeamId,
        kind: legatum_core::diplomacy::TreatyKind,
        gold_per_turn: i32,
        resources: &[legatum_core::diplomacy::ResourceTerm],
        max_payer_gold: i32,
        max_receiver_gold: i32,
    ) -> crate::DealSuggestion {
        self.suggest_deal_gold_with_food(
            view,
            from_team,
            kind,
            gold_per_turn,
            resources,
            0,
            max_payer_gold,
            max_receiver_gold,
        )
    }

    /// Quote a deal including Food per turn, signed like Gold per turn.
    #[allow(clippy::too_many_arguments)]
    pub fn suggest_deal_gold_with_food(
        &self,
        view: &PlayerView,
        from_team: legatum_core::TeamId,
        kind: legatum_core::diplomacy::TreatyKind,
        gold_per_turn: i32,
        resources: &[legatum_core::diplomacy::ResourceTerm],
        food_per_turn: i32,
        max_payer_gold: i32,
        max_receiver_gold: i32,
    ) -> crate::DealSuggestion {
        if view.finished {
            return crate::DealSuggestion::Refused { reason: None };
        }
        let affordable = crate::supply::affordable(view);
        let mut copy = self.quote_copy();
        copy.assess_opponents(&affordable);
        let starting_campaigns = copy
            .planning_campaigns
            .as_ref()
            .filter(|(turn, _)| *turn == affordable.turn)
            .map_or_else(|| copy.campaigns.clone(), |(_, memory)| memory.clone());
        copy.planning_campaigns = Some((affordable.turn, starting_campaigns.clone()));
        copy.campaigns = starting_campaigns;
        let mut p = copy.planner_through_plan(&affordable, false);
        p.suggest_deal_gold_with_food(
            from_team,
            kind,
            gold_per_turn,
            resources,
            food_per_turn,
            max_payer_gold,
            max_receiver_gold,
        )
    }
}

/// Add the air planner's orders, except for a plane the ground planner already ordered (gene
/// `breach`), which keeps that order.
impl ScriptedBrain {
    /// Keep this turn's strike orders, to learn next turn which were intercepted.
    fn remember_strikes(&self, view: &PlayerView, orders: &[Order]) {
        if self.difficulty == AiDifficulty::Hard && self.decisions.bomber_avoid_cover > 0 {
            self.air_memory
                .lock()
                .expect("air memory")
                .record(view, orders);
        }
    }

    /// The air genes of issue 2205, Hard only.
    fn front_policy(&self, view: &PlayerView) -> crate::air::FrontPolicy {
        let hard = self.difficulty == AiDifficulty::Hard;
        // The Fighter guard (basing, holding, upgrading) runs on Normal too; Easy stays without.
        let guards = self.difficulty != AiDifficulty::Easy;
        let avoid = if hard && self.decisions.bomber_avoid_cover > 0 {
            let mut memory = self.air_memory.lock().expect("air memory");
            memory.observe(view);
            memory.covered(view.turn, self.decisions.bomber_avoid_cover as u32)
        } else {
            Vec::new()
        };
        crate::air::FrontPolicy {
            avoid,
            by_era: self.decisions.air_front_era.clamp(0, 2) as u8,
            rebase: guards,
            hold: if guards {
                self.decisions.air_front_hold.clamp(0, 2) as u8
            } else {
                0
            },
            upgrade: guards,
            bomber_split: hard && (self.decisions.air_offense_v2 & 1) != 0,
        }
    }
}

fn extend_air(
    view: &PlayerView,
    orders: &mut Vec<Order>,
    air: Vec<Order>,
    allocation: &crate::OperationAllocation,
    held_planes: Option<&BTreeSet<UnitId>>,
) {
    let ordered: BTreeSet<UnitId> = orders
        .iter()
        .filter_map(|o| match o {
            Order::AirStrike { plane, .. }
            | Order::Rebase { plane, .. }
            | Order::AirHeal { plane }
            | Order::AirRecon { plane, .. }
            | Order::UpgradeAircraft { plane, .. } => Some(*plane),
            _ => None,
        })
        .collect();
    let gold_floor = allocation.gold_floor;
    let enforce_floor = gold_floor > 0
        && !legatum_core::data::no_gold_rules(
            view.rule_experiments.faction_rules_off,
            view.faction_of(view.me),
        );
    let mut gold_left = if enforce_floor {
        view.economy.gold - crate::air::planned_gold_spent(view, orders)
    } else {
        0
    };
    for order in air {
        let plane = match &order {
            Order::AirStrike { plane, .. }
            | Order::Rebase { plane, .. }
            | Order::AirHeal { plane }
            | Order::AirRecon { plane, .. }
            | Order::UpgradeAircraft { plane, .. } => Some(*plane),
            _ => None,
        };
        if plane.is_some_and(|p| {
            ordered.contains(&p)
                || allocation.protected_units.contains(&p)
                || held_planes.is_some_and(|h| h.contains(&p))
        }) {
            continue;
        }
        if enforce_floor {
            let cost = crate::OperationAllocation::order_gold_cost(view, &order);
            if cost > 0 {
                if gold_left - cost < gold_floor {
                    continue;
                }
                gold_left -= cost;
            }
        }
        orders.push(order);
    }
}

impl ScriptedBrain {
    /// Effective merged allocation for `view.turn`, combining any explicit `self.allocation`
    /// with the per-turn merged `gold_floor` and active operation roster cached by
    /// `plan_staged_with_allocation`.
    pub(crate) fn effective_turn_allocation(
        &self,
        view: &PlayerView,
    ) -> crate::OperationAllocation {
        match &self.last_turn_allocation {
            Some((turn, cached)) if *turn == view.turn => {
                let mut merged = self.allocation.with_min_gold_floor(cached.gold_floor);
                merged
                    .protected_units
                    .extend(cached.protected_units.iter().copied());
                for (&cid, &constraint) in &cached.reserved_production_cities {
                    merged
                        .reserved_production_cities
                        .entry(cid)
                        .or_insert(constraint);
                }
                merged
            }
            _ => self.allocation.clone(),
        }
    }

    /// The one live order path, optionally traced: plan, goal actions, air, budget, allied-city
    /// filters. `Brain::orders` and the diagnostics both run it.
    fn orders_staged(&mut self, view: &PlayerView, trace: &mut OrderTrace) -> Vec<Order> {
        let affordable = crate::supply::affordable(view);
        let (mut orders, turn_allocation) = self.plan_staged_with_allocation(&affordable, trace);
        let before = trace.before(&orders);
        crate::goal_actions::with_goal_actions_for_difficulty(
            &affordable,
            &mut orders,
            &self.decisions,
            self.difficulty == AiDifficulty::Hard,
            &turn_allocation.protected_units,
        );
        trace.stage(
            "goal-actions",
            "replaced or dropped by a faction goal action",
            before,
            &orders,
        );
        if self.difficulty != AiDifficulty::Easy {
            let attack_view = projected_attack_view(&affordable, &orders);
            let held = self
                .jta_held_planes
                .as_ref()
                .filter(|(t, _)| *t == view.turn)
                .map(|(_, s)| s);
            let air = crate::air::air_orders_with_offense_floor_and_held(
                &attack_view,
                true,
                true,
                &orders,
                self.decisions.air_defense,
                true,
                self.difficulty == AiDifficulty::Hard,
                (self.decisions.air_offense & 2) != 0 && self.difficulty == AiDifficulty::Hard,
                self.front_policy(view),
                turn_allocation.gold_floor,
                held,
            );
            let before = trace.before(&orders);
            extend_air(&affordable, &mut orders, air, &turn_allocation, held);
            trace.stage("air", "", before, &orders);
        }
        self.remember_strikes(view, &orders);
        let before = trace.before(&orders);
        let mut orders = crate::supply::within_budget(&affordable, orders);
        trace.stage(
            "budget",
            "over budget (supply::within_budget)",
            before,
            &orders,
        );
        // An ally's units may pass through its cities but not stop there: a move that ends in one
        // is refused by the engine, so drop it and let the unit be planned again next turn.
        let before = trace.before(&orders);
        orders.retain(|o| match o {
            Order::MoveUnit { to, .. } => !view.cities.iter().any(|c| {
                c.pos == *to && !view.same_team(view.me, c.owner) && view.allied(view.me, c.owner)
            }),
            _ => true,
        });
        trace.stage(
            "allied-move",
            "move would end in an allied city",
            before,
            &orders,
        );
        let before = trace.before(&orders);
        crate::route_around_own_locked_cities(view, &mut orders);
        trace.stage(
            "locked-route",
            "rerouted or skipped: route crosses our own occupation-locked city",
            before,
            &orders,
        );
        let before = trace.before(&orders);
        crate::drop_stays_in_allied_cities(view, &mut orders);
        trace.stage(
            "allied-stay",
            "stay or path move ends in an allied city",
            before,
            &orders,
        );
        let before = trace.before(&orders);
        crate::drop_leaving_orders_of_locked_units(view, &mut orders);
        trace.stage(
            "occupation-lock",
            "order would take a locked unit out of its captured city",
            before,
            &orders,
        );
        let before = trace.before(&orders);
        crate::drop_purchases_in_frozen_cities(view, &mut orders);
        trace.stage(
            "occupation-freeze",
            "purchase or hire in a city frozen by the occupation lock",
            before,
            &orders,
        );
        orders
    }

    /// `Brain::plan`, optionally traced: the planner's orders, the final transform
    /// (`finish_logged`) and searched tactics.
    fn plan_staged(&mut self, view: &PlayerView, trace: &mut OrderTrace) -> Vec<Order> {
        self.plan_staged_with_allocation(view, trace).0
    }

    fn plan_staged_with_allocation(
        &mut self,
        view: &PlayerView,
        trace: &mut OrderTrace,
    ) -> (Vec<Order>, crate::OperationAllocation) {
        if view.finished {
            return (Vec::new(), self.allocation.clone());
        }
        self.allocation.prune_stale(view);
        self.assess_opponents(view);
        let starting_campaigns = self
            .planning_campaigns
            .as_ref()
            .filter(|(turn, _)| *turn == view.turn)
            .map_or_else(|| self.campaigns.clone(), |(_, memory)| memory.clone());
        self.planning_campaigns = Some((view.turn, starting_campaigns.clone()));
        self.campaigns = starting_campaigns;
        let mut log = std::mem::take(&mut self.threat_log);
        let mut p = self.planner_with(view, trace.active);
        if trace.active {
            trace.production_defense = p.production_defense_trace();
        }
        trace.proposed = trace.before(&p.orders);
        let orders = self.finish_logged(view, &mut p, &mut log);
        let proposed = trace.proposed.clone();
        trace.stage(
            "finish",
            "difficulty lapse or first-volley delay",
            proposed,
            &orders,
        );
        if let Some(production) = p.production_trace.take() {
            trace.production = production.into_inner();
        }
        if let Some(passes) = p.pass_trace.take() {
            trace.passes = passes.by_unit;
            trace.city_passes = passes.by_city;
            trace.city_choices = passes.choices;
        }
        if let Some(decisions) = p.decision_trace.take() {
            trace.decisions = decisions.into_inner();
        }
        let searched = p
            .search_event
            .take()
            .into_iter()
            .chain(p.posture_event.take())
            .chain(p.stance_event.take());
        let mut turn_gold_floor = p
            .city_buy_savings
            .max(p.closing_tribute_reserve_for(&orders))
            .max(p.operation_reserve_for(&orders));
        if p.plays_missions() {
            turn_gold_floor = turn_gold_floor.max(p.allocation.gold_floor);
        }
        let mut allocation = self.allocation.with_min_gold_floor(turn_gold_floor);
        allocation
            .protected_units
            .extend(p.active_operation_protected_units());
        if let Some((city_id, _, _)) = p.active_defend_operation() {
            let ordered_item = orders.iter().rev().find_map(|o| match *o {
                Order::SetProduction { city, item } if city == city_id => Some(item),
                _ => None,
            });
            let constraint = match ordered_item {
                Some(item) => crate::ProductionConstraint::Item(item),
                None => crate::ProductionConstraint::Preserve,
            };
            allocation
                .reserved_production_cities
                .entry(city_id)
                .or_insert(constraint);
        }
        if trace.active {
            trace.plan_resolution = p.plan_resolution();
        }
        let campaigns = p.campaigns.clone();
        let rome_founders_now = p.rome_founders_now.clone();
        self.campaigns = campaigns;
        self.rome_founders_now = rome_founders_now;
        self.search_log.extend(searched);
        self.threat_log = log;
        self.last_turn_allocation = Some((view.turn, allocation.clone()));
        self.jta_held_planes = None;
        // Hard+Search Layer 3 macro refinement (strictly opt-in via SearchConfig::value_fn).
        let orders = match self
            .search
            .filter(|c| c.value_fn && self.difficulty == AiDifficulty::Hard)
        {
            Some(_) => {
                let before = trace.before(&orders);
                let orders =
                    crate::search::value_fn::refine_macro_orders(view, orders, &allocation);
                trace.stage(
                    "value-fn-macro",
                    "refined by calibrated position value function",
                    before,
                    &orders,
                );
                orders
            }
            None => orders,
        };
        // Hard+Search Layer 1 strategic win-plan refinement (strictly opt-in via SearchConfig::win_plan).
        let orders = match self
            .search
            .filter(|c| c.win_plan && self.difficulty == AiDifficulty::Hard)
        {
            Some(_) => {
                let before = trace.before(&orders);
                let orders = crate::search::win_plan::refine_turn(
                    &mut self.win_plan,
                    view,
                    orders,
                    &allocation,
                );
                trace.stage(
                    "win-plan-macro",
                    "refined by strategic win-plan & macro lookahead",
                    before,
                    &orders,
                );
                orders
            }
            None => orders,
        };
        // Hard+Search tactics: the engaged units' orders this turn are searched.
        let orders = match self
            .search
            .filter(|c| c.joint_tactics && self.difficulty == AiDifficulty::Hard)
            .map(|config| config.tactics_at(view.turn))
        {
            Some(config) => {
                let before = trace.before(&orders);
                let (orders, event) = if config.joint_tactics_air && config.joint_tactics_depth >= 1
                {
                    let scripted_air = if view.aircraft.iter().any(|a| a.owner == view.me) {
                        let attack_view = projected_attack_view(view, &orders);
                        crate::air::air_orders_with_offense_and_floor(
                            &attack_view,
                            true,
                            true,
                            &orders,
                            self.decisions.air_defense,
                            true,
                            true,
                            (self.decisions.air_offense & 2) != 0,
                            self.front_policy(view),
                            allocation.gold_floor,
                        )
                    } else {
                        Vec::new()
                    };
                    let mut held_planes = BTreeSet::new();
                    let res = crate::search::joint_tactics::choose_with_air(
                        self,
                        &config,
                        view,
                        orders,
                        &allocation,
                        &scripted_air,
                        &mut held_planes,
                    );
                    if !held_planes.is_empty() {
                        self.jta_held_planes = Some((view.turn, held_planes));
                    }
                    res
                } else {
                    crate::search::joint_tactics::choose(self, &config, view, orders, &allocation)
                };
                self.search_log.extend(event);
                trace.stage(
                    "search-tactics",
                    "replaced by searched tactics",
                    before,
                    &orders,
                );
                orders
            }
            None => orders,
        };
        (orders, allocation)
    }
}

impl Brain for ScriptedBrain {
    fn orders_with_decision_trace(
        &mut self,
        view: &PlayerView,
    ) -> (Vec<Order>, Option<OrderTrace>) {
        if self.difficulty == AiDifficulty::Hard {
            let (orders, trace) = self.order_diagnosis(view);
            (orders, Some(trace))
        } else {
            (self.orders(view), None)
        }
    }
    fn protected_units(&self, view: &PlayerView) -> BTreeSet<UnitId> {
        self.effective_turn_allocation(view).protected_units
    }

    fn add_air_orders(&self, view: &PlayerView, orders: &mut Vec<Order>) {
        if self.difficulty == AiDifficulty::Easy {
            return;
        }
        let turn_allocation = self.effective_turn_allocation(view);
        let attack_view = projected_attack_view(view, orders);
        let held = self
            .jta_held_planes
            .as_ref()
            .filter(|(t, _)| *t == view.turn)
            .map(|(_, s)| s);
        let air = crate::air::air_orders_with_offense_floor_and_held(
            &attack_view,
            true,
            true,
            orders,
            self.decisions.air_defense,
            true,
            self.difficulty == AiDifficulty::Hard,
            (self.decisions.air_offense & 2) != 0 && self.difficulty == AiDifficulty::Hard,
            self.front_policy(view),
            turn_allocation.gold_floor,
            held,
        );
        extend_air(view, orders, air, &turn_allocation, held);
        self.remember_strikes(view, orders);
    }

    fn suggest_deal_gold(
        &self,
        view: &PlayerView,
        from_team: legatum_core::TeamId,
        kind: legatum_core::diplomacy::TreatyKind,
        gold_per_turn: i32,
        max_payer_gold: i32,
        max_receiver_gold: i32,
    ) -> crate::DealSuggestion {
        ScriptedBrain::suggest_deal_gold(
            self,
            view,
            from_team,
            kind,
            gold_per_turn,
            max_payer_gold,
            max_receiver_gold,
        )
    }

    fn suggest_deal_gold_with_resources(
        &self,
        view: &PlayerView,
        from_team: legatum_core::TeamId,
        kind: legatum_core::diplomacy::TreatyKind,
        gold_per_turn: i32,
        resources: &[legatum_core::diplomacy::ResourceTerm],
        max_payer_gold: i32,
        max_receiver_gold: i32,
    ) -> crate::DealSuggestion {
        ScriptedBrain::suggest_deal_gold_with_resources(
            self,
            view,
            from_team,
            kind,
            gold_per_turn,
            resources,
            max_payer_gold,
            max_receiver_gold,
        )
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
    ) -> crate::DealSuggestion {
        ScriptedBrain::suggest_deal_gold_with_food(
            self,
            view,
            from_team,
            kind,
            gold_per_turn,
            resources,
            food_per_turn,
            max_payer_gold,
            max_receiver_gold,
        )
    }

    /// Plan and return orders using the scripted policy.
    fn orders(&mut self, view: &PlayerView) -> Vec<Order> {
        self.orders_staged(view, &mut OrderTrace::default())
    }

    fn plan_profile(&self) -> Option<crate::BrainProfile> {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let feed = |h: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(0x0100_0000_01b3);
            }
        };
        let payload = serde_json::to_vec(&(
            self.player,
            self.faction,
            self.seed,
            self.knobs,
            self.base,
            self.decisions,
            self.strategy,
            self.plan_layer,
            self.fast,
        ))
        .expect("brain profile parameters serialize");
        feed(&mut hash, &payload);
        if let Some(cfg) = &self.op_ranker {
            let op_payload =
                serde_json::to_vec(cfg).expect("op_ranker config serializes for brain profile");
            feed(&mut hash, &op_payload);
        }
        Some(crate::BrainProfile {
            model_revision: crate::PARAMS_SCHEMA,
            difficulty: Some(self.difficulty),
            search: self.search,
            params_fingerprint: hash,
        })
    }

    fn opponent_memory(&self) -> Option<crate::OpponentMemory> {
        Some(crate::OpponentMemory {
            assessments: self.opponents.clone(),
            adaptation: self.adaptation,
            switches: self.strategy_switches.clone(),
            threat_log: self.threat_log.clone(),
            campaigns: self.campaigns.clone(),
            win_plan: self.win_plan,
            air: self.air_memory.lock().expect("air memory").clone(),
            planning_campaigns: self.planning_campaigns.clone(),
            allocation: self.allocation.clone(),
        })
    }
    fn restore_opponent_memory(&mut self, memory: crate::OpponentMemory) {
        self.opponents = memory.assessments;
        self.adaptation = memory.adaptation;
        self.strategy_switches = memory.switches;
        self.threat_log = memory.threat_log;
        self.campaigns = memory.campaigns;
        self.win_plan = memory.win_plan;
        self.air_memory = std::sync::Mutex::new(memory.air);
        self.planning_campaigns = memory.planning_campaigns;
        self.allocation = memory.allocation;
    }

    fn strategy_switches(&self) -> &[crate::opponents::StrategySwitch] {
        &self.strategy_switches
    }
    fn threat_log(&self) -> &[crate::threat::ThreatEvent] {
        &self.threat_log
    }
    fn campaign_events(&self) -> &[crate::campaign::CampaignEvent] {
        &self.campaigns.events
    }
    fn plan_events(&self) -> &[crate::plan::PlanEvent] {
        &self.campaigns.plan.events
    }
    fn war_diagnosis(&self, view: &PlayerView) -> Vec<String> {
        ScriptedBrain::war_diagnosis(self, view)
    }
    fn blocked_expenses(&self) -> u32 {
        self.campaigns.plan.blocked_expenses
    }
    fn search_events(&self) -> &[crate::search::SearchEvent] {
        &self.search_log
    }
    fn wants_true_state(&self) -> bool {
        self.search.is_some_and(|c| c.omniscient)
    }
    fn observe_true_state(&mut self, state: std::sync::Arc<legatum_core::GameState>) {
        if self.wants_true_state() {
            self.oracle = Some(state);
        }
    }
    fn plan(&mut self, view: &PlayerView) -> Vec<Order> {
        self.plan_staged(view, &mut OrderTrace::default())
    }
}

/// Jitter streams, so different decisions draw independent noise.
pub(crate) mod tag {
    pub const RESEARCH: u64 = 1;
    pub const PRODUCTION: u64 = 2;
    pub const SETTLE: u64 = 3;
}

/// Per-pass memo of hard-defence declaration reach, by rival unit.
pub(crate) type RouteMemo = RefCell<BTreeMap<UnitId, Rc<Vec<bool>>>>;
/// Per-pass memo of each city's attacks (`purchase_defense::city_attacks`).
pub(crate) type AttackMemo =
    RefCell<BTreeMap<legatum_core::CityId, Rc<Vec<(i32, UnitId, legatum_core::AttackMode)>>>>;
/// Per-pass memo of strike forces by (city, window, at war with its owner).
pub(crate) type StrikeMemo = RefCell<BTreeMap<StrikeKey, Rc<Vec<(UnitId, Hex, i32)>>>>;
/// (city, approach window, at war with its owner).
pub(crate) type StrikeKey = (legatum_core::CityId, i32, bool);
/// Packed `(region_slot, from_idx, to_idx, unit max_moves)` key for `assault_walk_turns`.
pub(crate) type WalkTurnKey = u64;
#[inline(always)]
pub(crate) fn pack_walk_turn_key(
    region_slot: usize,
    from_idx: usize,
    to_idx: usize,
    max_moves: i32,
) -> WalkTurnKey {
    debug_assert!(region_slot <= u16::MAX as usize);
    debug_assert!(from_idx <= u16::MAX as usize);
    debug_assert!(to_idx <= u16::MAX as usize);
    ((region_slot as u64) << 48)
        | ((from_idx as u64) << 32)
        | ((to_idx as u64) << 16)
        | ((max_moves as u16) as u64)
}

#[derive(Default)]
pub(crate) struct FastU64Hasher(u64);

impl std::hash::Hasher for FastU64Hasher {
    #[inline(always)]
    fn finish(&self) -> u64 {
        self.0
    }
    #[inline(always)]
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0.rotate_left(5) ^ u64::from(b)).wrapping_mul(0x517cc1b727220a95);
        }
    }
    #[inline(always)]
    fn write_u64(&mut self, i: u64) {
        self.0 = i.wrapping_mul(0x517cc1b727220a95);
        self.0 ^= self.0 >> 32;
    }
}

pub(crate) type FastU64BuildHasher = std::hash::BuildHasherDefault<FastU64Hasher>;
pub(crate) type RegionMemo = RefCell<Vec<(legatum_core::view::EntryTable, MovementRegions)>>;
#[derive(Clone, Copy, Debug)]
pub(crate) enum WalkTurnEntry {
    Exact(Option<i32>),
    Beyond(i32),
}

/// Pure point-lookup memo (never iterated), so hash-table order cannot affect determinism.
pub(crate) type WalkTurnMemo = RefCell<
    std::collections::HashMap<WalkTurnKey, WalkTurnEntry, FastU64BuildHasher>, // gate-allow: lookup only, never iterated
>;

pub(crate) struct Planner<'a> {
    pub conquest_city: std::cell::OnceCell<Option<legatum_core::CityId>>,
    /// Per unit, tiles it can't reach this pass once a campaign approach search failed.
    pub(crate) approach_reach: std::cell::RefCell<
        std::collections::BTreeMap<UnitId, std::rc::Rc<crate::military::ApproachReach>>,
    >,
    /// Hard-defence declaration reach per rival unit this pass (`hard_defense.rs`).
    pub(crate) declaration_routes: RouteMemo,
    /// A prospective planner's link to its parent's `declaration_routes`.
    pub(crate) shared_routes: Option<&'a RouteMemo>,
    /// A prospective planner's link to its parent's `prospective_regions`.
    pub(crate) shared_regions: Option<&'a RegionMemo>,
    /// A prospective planner's link to its parent's `assault_walk_turns`.
    pub(crate) shared_walk_turns: Option<&'a WalkTurnMemo>,
    /// `purchase_defense::can_arrive` per (unit, target) this pass (the view is fixed).
    pub(crate) arrivals: std::cell::RefCell<std::collections::BTreeMap<(UnitId, Hex), bool>>,
    /// Gene `border_explained`: `civilians::unexplained_border_risks` of this view.
    pub(crate) unexplained_border_risks: std::cell::OnceCell<Vec<bool>>,
    /// `purchase_defense::city_attacks` per city this pass.
    pub(crate) city_attacks: AttackMemo,
    /// One survival forecast per own city on this fixed player view. Counterfactual defenders
    /// are deliberately uncached; the baseline is shared by all production and hold passes.
    pub(crate) defense_clocks: std::cell::RefCell<
        std::collections::BTreeMap<legatum_core::CityId, crate::purchase_defense::DefenseRisk>,
    >,
    /// `strike_force_within` per (city, window, at war with its owner) this pass.
    pub(crate) strike_forces: StrikeMemo,
    /// `diplomatic_campaign` per rival team this pass (it builds a prospective planner).
    pub(crate) diplomatic_campaigns:
        std::cell::RefCell<std::collections::BTreeMap<legatum_core::TeamId, Option<Hex>>>,
    /// This turn's Yam Relay Station decision (`goal_hall.rs`).
    pub(crate) hall_plan: std::cell::OnceCell<crate::goal_hall::HallPlan>,
    /// Which of our cities roads join, or could (`missions::road_hubs`).
    pub road_links: std::cell::OnceCell<crate::missions::RoadLinks>,
    /// Technologies the pending faction goal's buildings need (`goal_techs`).
    pub goal_techs: std::cell::OnceCell<legatum_core::kind_set::KindSet<legatum_core::TechId>>,
    pub strike_plan: std::cell::OnceCell<Option<crate::opportunity::Strike>>,
    pub ctx: Ctx<'a>,
    pub opponents: Option<&'a crate::opponents::OpponentAssessments>,
    pub knobs: Knobs,
    /// Stable diplomatic disposition; strategic adaptation may lower military aggression
    /// when a local target is unsuitable, without making a personality trust strangers.
    pub personality_aggression: i32,
    pub decisions: crate::DecisionParams,
    pub faction: Faction,
    pub seed: u64,
    pub orders: Vec<Order>,
    /// Units that already have their one unit-action order this turn.
    acted: BTreeSet<UnitId>,
    pub(crate) modernization_savings: i32,
    pub(crate) modernization_cache: RefCell<Vec<(Hex, crate::modernization::ModernizationFront)>>,
    /// Tiles a military unit is ordered into (or holding), to avoid friendly bounces.
    pub mil_dest: crate::analysis::HexSet,
    /// Exposed staging moves stand or fall together during movement reconciliation.
    pub assault_groups: Vec<Vec<UnitId>>,
    /// Melee orders approved by a whole-city capture forecast, including attrition.
    pub assault_attacks: BTreeSet<UnitId>,
    /// Tactical escapes keep their priority through the final movement reservations.
    pub retreats: BTreeSet<UnitId>,
    /// Units sent to remove a rival's VP source this turn (gene `contest_hold`).
    pub contest_units: BTreeSet<UnitId>,
    /// Sites settlers are headed for this turn (found orders within 3 of each other all fail).
    pub settle_targets: Vec<Hex>,
    /// Sites settlers are walking to (not founding at this turn): candidates for an escort.
    pub escort_sites: Vec<Hex>,
    /// The Roman veteran sent to found a city this turn.
    pub(crate) roman_founder: Option<UnitId>,
    /// Gene `rome_found_now`: the Roman veterans founding or walking to their site this turn.
    pub(crate) rome_founders_now: BTreeSet<UnitId>,
    /// Gold not yet committed this turn.
    pub gold_left: i32,
    /// Outgoing Gold per turn committed this turn by accepted incoming demands or outgoing offers.
    pub gpt_committed: i32,
    /// Per-turn grain commitments from proposals answered in this pass.
    pub(crate) food_sold: i32,
    pub(crate) food_bought: i32,
    /// Outgoing strategic resource supply committed this turn by accepted demands or outgoing offers.
    pub(crate) resource_committed: BTreeMap<legatum_core::Resource, i32>,
    /// Incoming strategic resource supply already accepted or requested this turn (for marginal bid pricing).
    pub(crate) resource_bought_committed: BTreeMap<legatum_core::Resource, i32>,
    /// Gold set aside for the Siege the war on a walled city still needs (`siege_buy.rs`).
    pub siege_savings: i32,
    /// Gold kept for Biplane-to-Fighter upgrades against known enemy aircraft
    /// (`air_guard_upgrade`), worked out once a turn.
    pub(crate) air_guard_savings: std::cell::OnceCell<i32>,
    /// This turn's guard bases (`air::front`), nearest the threat first; none without known
    /// enemy aircraft. Worked out once.
    pub(crate) air_front_known: std::cell::OnceCell<Option<Vec<legatum_core::CityId>>>,
    /// Byzantium: Gold banked toward its best city offer (`byzantium.rs`).
    pub city_buy_savings: i32,
    /// Gold kept toward an open Tribute card (`age_cards.rs`).
    pub age_card_savings: i32,
    /// Hard-only: narrow closing-only Gold floor for an unpaid winning Tribute or downstream
    /// multi-card closing Tribute when no own city is threatened or endangered (`age_cards.rs`).
    pub closing_tribute_reserve: i32,
    /// Era of the single unpaid winning Tribute reserved by `closing_tribute_reserve`, if any.
    pub(crate) closing_tribute_era: Option<u8>,
    /// Cities where an emergency defense purchase was issued for the active `Defend` operation
    /// this turn. `defend_city_reserve_for` sums the surviving `BuyItem` costs at these cities so
    /// post-buy mutations (`enforce_purchase_generation`, `enforce_gold_floor`) can never leave
    /// the reserve stale.
    pub(crate) defend_buy_cities: BTreeSet<legatum_core::CityId>,
    /// Forward-stamped enemy-city fire exposure per tile index (computed once on first read).
    pub(crate) city_exposure_grid: std::cell::OnceCell<Vec<(i32, i32)>>,
    /// Forward-stamped enemy-unit exposure per tile index (computed once on first read).
    pub(crate) enemy_exposure_grid: std::cell::OnceCell<Vec<(i32, i32)>>,
    /// Forward-stamped remembered-threat reach mask per tile index (computed once on first read).
    pub(crate) remembered_reach_grid: std::cell::OnceCell<Vec<bool>>,
    /// `safe_campaign_tile` per tile index (it reads the same fixed facts as `exposure_key`).
    pub(crate) safe_memo: std::cell::RefCell<Vec<Option<bool>>>,
    /// Memoized `local_defense` per city position on this fixed `PlayerView`.
    pub(crate) local_defense_cache: RefCell<Vec<(Hex, i32)>>,
    /// Memoized `opening_exposed` per city position on this fixed `PlayerView`.
    pub(crate) opening_exposed_cache: RefCell<Vec<(Hex, bool)>>,
    /// Memoized `has_reachable_enemy_city()` on this fixed `PlayerView`.
    pub(crate) has_reachable_enemy_city_cache: std::cell::OnceCell<bool>,
    /// Memoized `top_wariness()` on this fixed `PlayerView`.
    pub(crate) top_wariness_cache: std::cell::OnceCell<Option<(legatum_core::TeamId, i32)>>,
    /// Memoized strategic supply demand per resource (5 slots) on this fixed `PlayerView`.
    pub(crate) supply_demand: crate::supply_value::SupplyDemandCache,
    /// Early-exit memo for `count_good_sites(1)` on this fixed `PlayerView`.
    pub(crate) has_good_site: std::cell::OnceCell<bool>,
    /// Greedy non-overlapping good settling sites on this fixed `PlayerView`, computed once.
    pub(crate) good_sites: std::cell::OnceCell<Vec<legatum_core::Hex>>,
    /// Per-city `(army_delta, rangers_delta)` discount for `item_value` modernization tally.
    pub(crate) modernization_tally_deltas: RefCell<BTreeMap<legatum_core::Hex, (i32, i32)>>,
    /// Enemy combat unit indices into `view.units` paired with whether each lies within 6 hexes of an own city.
    pub(crate) combat_foes: std::cell::OnceCell<Vec<(usize, bool)>>,
    /// Tiles blocked by any unit or city in `self.view()` for `assault_tiles`, computed once.
    pub(crate) assault_blocked: std::cell::OnceCell<Vec<bool>>,
    /// Memoized `walk_turns` for own-unit routes in `assault_tiles`, keyed by
    /// `(region_slot, from_idx, to_idx, max_moves)`.
    pub(crate) assault_walk_turns: WalkTurnMemo,
    /// Memoized `remembered_border_risks()` for this planning pass.
    pub(crate) remembered_border_risks_memo: std::cell::OnceCell<Vec<bool>>,
    /// Gene `buy_hold`: this pass's held Gold (`gold_hold.rs`), computed once.
    pub(crate) held_gold: std::cell::Cell<Option<i32>>,
    /// Prospective war views cloned at most once per rival team during this planning pass.
    pub(crate) prospective_war: RefCell<BTreeMap<legatum_core::TeamId, Option<Rc<PlayerView>>>>,
    /// Connected components of `movement_path_with` passability for own Spearman entry,
    /// keyed by `EntryTable` so teams sharing identical border passability share one flood.
    pub(crate) prospective_regions: RegionMemo,
    /// Cached `campaign_outlook(city)` results, enabled only inside a pure-`&self` RAII
    /// `OutlookMemoGuard` scope (so no `Planner` mutation can ever stale an entry).
    pub(crate) outlook_memo_active: std::cell::Cell<bool>,
    pub(crate) outlook_cache:
        RefCell<BTreeMap<legatum_core::CityId, Option<crate::plan::CampaignOutlook>>>,
    /// Read through `work_plan()`: many planners never ask for it.
    pub(crate) work_plan: std::cell::OnceCell<Option<crate::investment::WorkPlan>>,
    /// `ctx.threat` as the planner was built, once `prepare_hard_defense` has replaced it: the
    /// Great Work plan is made from these scores.
    pub(crate) first_threat: Option<Vec<i32>>,
    /// Decision policy only; the planner still receives exactly the same fogged view.
    pub difficulty: AiDifficulty,
    pub strategy: Option<crate::Strategy>,
    /// Production choices recorded for diagnostics; never read by planning.
    pub production_trace: Option<std::cell::RefCell<Vec<crate::production::ProductionTrace>>>,
    pub(crate) decision_trace: Option<std::cell::RefCell<Vec<crate::DecisionOption>>>,
    /// Which pass gave each unit its order, recorded for diagnostics; never read by planning.
    pub(crate) pass_trace: Option<PassTrace>,
    /// Gene `capture_hold`: front cities whose holder waits for the attack passes this turn.
    pub(crate) capture_deferred: Vec<legatum_core::Hex>,
    /// Gene `forecast_garrison_holds` 1: the siege forecast is running for the stance pass.
    pub(crate) stance_forecast: std::cell::Cell<bool>,
    pub campaigns: crate::campaign::CampaignMemory,
    pub allocation: crate::OperationAllocation,
    /// Roster units released by `execute_operation` to home-city defense this turn.
    pub(crate) operation_released_units: BTreeSet<UnitId>,
    /// Pre-computed initial `Defend` emergency Gold reserve target locked once before
    /// `operation_buys`, so `defend_city_reserve_for` stays monotone and never flips upward after
    /// `Defend` frontline upgrades execute.
    pub(crate) defend_reserve_initial: Option<i32>,
    /// Units upgraded directly by `OperationKind::Defend` this turn (`defend_upgrade_frontline_units`).
    /// `defend_city_reserve_for` sums surviving `defend_buy_cities` `BuyItem` costs plus surviving
    /// `defend_upgrade_units` `UpgradeUnit` costs so `Defend` never breaches its own `gold_floor`
    /// and post-buy mutations (`enforce_purchase_generation`, `enforce_gold_floor`) stay exact.
    pub(crate) defend_upgrade_units: BTreeSet<UnitId>,
    pub(crate) plan_refusal: Option<crate::campaign::CampaignRefusal>,
    pub campaign_withdraw: Vec<UnitId>,
    /// Hard's goal-driven plan routes war, peace and purchases (`plan.rs`).
    pub plan_routing: bool,
    /// Rollout-only policy level (`ScriptedBrain::fast`).
    pub(crate) fast: u8,
    /// Own cities a rival army is attacking (Hard). Defenders near them may stand in the
    /// attackers' reach instead of keeping clear of it.
    pub(crate) relief: Vec<legatum_core::Hex>,
    /// Cities short of their door-defence gap this turn (`door.rs`): a combat unit they are
    /// building is kept, not reconsidered.
    pub(crate) door_cities: Vec<legatum_core::CityId>,
    /// Hard+Search: rollouts decide plan review points (`search`).
    pub(crate) search: Option<crate::search::SearchHook<'a>>,
    /// Opt-in Phase 2 readable `i32` additive operation ranker (`op_ranker.rs`).
    pub(crate) op_ranker: Option<crate::op_ranker::OpRankerConfig>,
    /// This pass's search, for the brain's log.
    pub(crate) search_event: Option<crate::search::SearchEvent>,
    /// This pass's posture search (Hard+Search with postures).
    pub(crate) posture_event: Option<crate::search::SearchEvent>,
    /// This pass's stance search (Hard+Search tactics).
    pub(crate) stance_event: Option<crate::search::SearchEvent>,
}

/// The combat relationship after this submission's valid surprise declarations resolve.
pub(crate) fn projected_attack_view<'a>(
    view: &'a PlayerView,
    orders: &[Order],
) -> std::borrow::Cow<'a, PlayerView> {
    let declarations: Vec<_> = orders
        .iter()
        .filter_map(|o| match o {
            Order::DeclareWar {
                against,
                breach: false,
            } => Some(*against),
            _ => None,
        })
        .collect();
    if declarations.is_empty() {
        return std::borrow::Cow::Borrowed(view);
    }
    let mut projected = view.clone();
    for relation in &mut projected.diplomacy.relations {
        if declarations
            .iter()
            .any(|team| relation.between(projected.team, *team))
            && legatum_core::diplomacy::surprise_war(relation, projected.turn)
        {
            relation.state = legatum_core::diplomacy::RelationState::War;
        }
    }
    std::borrow::Cow::Owned(projected)
}

impl<'a> Planner<'a> {
    pub(crate) fn note_option(&self, option: crate::DecisionOption) {
        if let Some(trace) = &self.decision_trace {
            trace.borrow_mut().push(option);
        }
    }
    /// Diagnostics: the pass named `next` is about to run (see `PassTrace`). Free when not
    /// tracing; never changes a decision.
    pub(crate) fn pass(&mut self, next: &'static str) {
        if let Some(t) = &mut self.pass_trace {
            t.mark(&self.orders, next);
        }
    }

    pub(crate) fn gold_floor_allows(&self, cost: i32) -> bool {
        self.no_gold() || self.allocation.allows_spend(self.gold_left, cost)
    }

    /// Whether `op` registers its roster into `OperationAllocation::protected_units`
    /// (explicit `operations` gene, committed `OperationKind::Defend`, or `op_ranker`-launched ops).
    pub(crate) fn operation_registers_allocation(&self, op: &crate::operation::Operation) -> bool {
        self.decisions.operations > 0
            || matches!(op.kind, crate::operation::OperationKind::Defend { .. })
            || op.ranker_attribution.is_some()
            || self.op_ranker.is_some_and(|c| !c.weights.is_zero())
    }

    pub(crate) fn unit_protected_by_allocation(&self, id: UnitId) -> bool {
        self.allocation.protected_units.contains(&id)
            || (!self.operation_released_units.contains(&id)
                && self.operation().is_some_and(|op| {
                    self.operation_registers_allocation(op) && op.roster.contains(&id)
                }))
    }

    /// Active running operation roster units not released to home-city defense this turn.
    pub(crate) fn active_operation_protected_units(&self) -> Vec<UnitId> {
        let Some(op) = self.operation() else {
            return Vec::new();
        };
        if !self.operation_registers_allocation(op) {
            return Vec::new();
        }
        op.roster
            .iter()
            .copied()
            .filter(|uid| !self.operation_released_units.contains(uid))
            .collect()
    }

    /// Snapshot of how this turn's strategic plan resolved into commitments for decision tracing,
    /// excluding units released by `execute_operation` to home-city defense this turn while
    /// leaving persistent `Campaign.committed` and `Operation.roster` intact.
    pub(crate) fn plan_resolution(&self) -> crate::decision_trace::PlanResolution {
        crate::decision_trace::PlanResolution {
            selected: self
                .campaigns
                .plan
                .active
                .as_ref()
                .map(|pl| pl.kind.clone()),
            active_campaign: self.campaigns.active.as_ref().map(|c| {
                (
                    c.target,
                    c.committed
                        .iter()
                        .copied()
                        .filter(|uid| !self.operation_released_units.contains(uid))
                        .collect(),
                )
            }),
            active_operation: self
                .campaigns
                .operation
                .as_ref()
                .filter(|op| op.running())
                .map(|op| {
                    (
                        op.kind.clone(),
                        op.roster
                            .iter()
                            .copied()
                            .filter(|uid| !self.operation_released_units.contains(uid))
                            .collect(),
                    )
                }),
            refusal: self.plan_refusal,
        }
    }

    pub(crate) fn attack_view(&self) -> std::borrow::Cow<'_, PlayerView> {
        projected_attack_view(self.view(), &self.orders)
    }
    pub fn new(view: &'a PlayerView, knobs: Knobs, faction: Faction, seed: u64) -> Self {
        Self::with_ctx(view, Ctx::new(view), knobs, faction, seed)
    }

    /// A planner on a prospective view of `parent`'s (see `Ctx::prospective`).
    pub(crate) fn prospective(
        view: &'a PlayerView,
        parent: &Ctx<'_>,
        knobs: Knobs,
        faction: Faction,
        seed: u64,
    ) -> Self {
        Self::with_ctx(view, Ctx::prospective(view, parent), knobs, faction, seed)
    }

    fn with_ctx(
        view: &'a PlayerView,
        ctx: Ctx<'a>,
        knobs: Knobs,
        faction: Faction,
        seed: u64,
    ) -> Self {
        Self {
            conquest_city: Default::default(),
            diplomatic_campaigns: Default::default(),
            strike_forces: Default::default(),
            arrivals: Default::default(),
            unexplained_border_risks: Default::default(),
            city_attacks: Default::default(),
            defense_clocks: Default::default(),
            held_gold: Default::default(),
            prospective_war: Default::default(),
            prospective_regions: Default::default(),
            outlook_memo_active: Default::default(),
            outlook_cache: Default::default(),
            declaration_routes: Default::default(),
            shared_routes: None,
            shared_regions: None,
            shared_walk_turns: None,
            approach_reach: Default::default(),
            hall_plan: Default::default(),
            road_links: Default::default(),
            goal_techs: Default::default(),
            strike_plan: Default::default(),
            ctx,
            opponents: None,
            work_plan: Default::default(),
            first_threat: None,
            difficulty: AiDifficulty::Normal,
            strategy: None,
            production_trace: None,
            decision_trace: None,
            pass_trace: None,
            capture_deferred: Vec::new(),
            stance_forecast: std::cell::Cell::new(false),
            campaigns: Default::default(),
            allocation: Default::default(),
            operation_released_units: BTreeSet::new(),
            defend_reserve_initial: None,
            defend_upgrade_units: BTreeSet::new(),
            plan_refusal: None,
            campaign_withdraw: Vec::new(),
            plan_routing: false,
            search: None,
            op_ranker: None,
            search_event: None,
            fast: 0,
            relief: Vec::new(),
            door_cities: Vec::new(),
            posture_event: None,
            stance_event: None,
            knobs,
            personality_aggression: knobs.aggression,
            decisions: crate::DecisionParams::builtin_for(faction),
            faction,
            seed,
            orders: Vec::new(),
            acted: BTreeSet::new(),
            modernization_savings: 0,
            modernization_cache: Default::default(),
            mil_dest: crate::analysis::HexSet::new(view.width, view.height),
            assault_groups: Vec::new(),
            assault_attacks: BTreeSet::new(),
            retreats: BTreeSet::new(),
            contest_units: BTreeSet::new(),
            settle_targets: Vec::new(),
            escort_sites: Vec::new(),
            roman_founder: None,
            rome_founders_now: BTreeSet::new(),
            gold_left: view.economy.gold,
            gpt_committed: 0,
            resource_committed: BTreeMap::new(),
            food_sold: 0,
            food_bought: 0,
            resource_bought_committed: BTreeMap::new(),
            siege_savings: 0,
            air_guard_savings: Default::default(),
            air_front_known: Default::default(),
            city_buy_savings: 0,
            age_card_savings: 0,
            closing_tribute_reserve: 0,
            closing_tribute_era: None,
            defend_buy_cities: BTreeSet::new(),
            city_exposure_grid: Default::default(),
            enemy_exposure_grid: Default::default(),
            remembered_reach_grid: Default::default(),
            safe_memo: Default::default(),
            local_defense_cache: Default::default(),
            opening_exposed_cache: Default::default(),
            has_reachable_enemy_city_cache: Default::default(),
            top_wariness_cache: Default::default(),
            supply_demand: Default::default(),
            has_good_site: Default::default(),
            good_sites: Default::default(),
            modernization_tally_deltas: Default::default(),
            combat_foes: Default::default(),
            assault_blocked: Default::default(),
            assault_walk_turns: Default::default(),
            remembered_border_risks_memo: Default::default(),
        }
    }

    pub fn view(&self) -> &'a PlayerView {
        self.ctx.view
    }

    /// Whether a faction rule applies in this game: an ablation can switch it off, and the AI
    /// then plans without it.
    pub(crate) fn rule_on(&self, rule: legatum_core::experiments::FactionRule) -> bool {
        !self.view().rule_experiments.rule_off(rule)
    }

    pub(crate) fn movement_map(&self) -> &'a Map {
        let view = self.view();
        view.tiles.terrain_map(view.width, view.height)
    }

    /// Deterministic noise in `0..=max` for one decision.
    pub fn jitter(&self, stream: u64, id: u64, max: i32) -> i32 {
        if max <= 0 {
            return 0;
        }
        let mut r = Rng::derive(
            self.seed,
            &[
                self.view().turn as u64,
                purpose::AI,
                self.ctx.me.0 as u64,
                stream,
                id,
            ],
        );
        r.range(0, max as i64) as i32
    }

    pub fn has_acted(&self, u: UnitId) -> bool {
        self.acted.contains(&u)
    }

    /// Enables `campaign_outlook` memoization for the lifetime of the returned guard.
    /// Because the guard borrows `&self`, Rust's borrow checker forbids any `&mut self`
    /// mutation of `Planner` (`campaigns`, `orders`, etc.) while the memo is active,
    /// and `Drop` clears the cache immediately on exit.
    pub(crate) fn enter_outlook_memo(&self) -> OutlookMemoGuard<'_, 'a> {
        debug_assert!(!self.outlook_memo_active.get());
        self.outlook_cache.borrow_mut().clear();
        self.outlook_memo_active.set(true);
        OutlookMemoGuard(self)
    }

    /// Cached prospective `PlayerView` with `RelationState::War` against `team`.
    pub(crate) fn war_view_with(&self, team: legatum_core::TeamId) -> Option<Rc<PlayerView>> {
        if let Some(cached) = self.prospective_war.borrow().get(&team) {
            return cached.clone();
        }
        let v = self.view();
        let mut prospective = v.clone();
        let entry = if let Some(rel) = prospective
            .diplomacy
            .relations
            .iter_mut()
            .find(|r| r.between(v.team, team))
        {
            rel.state = legatum_core::diplomacy::RelationState::War;
            Some(Rc::new(prospective))
        } else {
            None
        };
        self.prospective_war
            .borrow_mut()
            .insert(team, entry.clone());
        entry
    }

    /// Lazy connected-component label map under `prospective.movement_path_with(entry, ..)`'s
    /// exact passability rules. Call `map.borrow_mut().region_of(prospective, start)` to flood
    /// only `start`'s connected component on demand.
    pub(crate) fn movement_regions_for(
        &self,
        prospective: &PlayerView,
        _team: legatum_core::TeamId,
        entry: &legatum_core::view::EntryTable,
    ) -> (usize, MovementRegions) {
        let store = self.shared_regions.unwrap_or(&self.prospective_regions);
        if let Some((slot, (_, cached))) = store
            .borrow()
            .iter()
            .enumerate()
            .find(|(_, (e, _))| e == entry)
        {
            return (slot, cached.clone());
        }
        let rc = Rc::new(RefCell::new(LazyRegionMap::new(prospective, entry)));
        let mut borrow = store.borrow_mut();
        let slot = borrow.len();
        borrow.push((*entry, rc.clone()));
        (slot, rc)
    }

    pub(crate) fn release_modernization_hold(&mut self, unit: UnitId) {
        self.orders
            .retain(|o| !matches!(o, Order::SkipUnit { unit: id } if *id == unit));
        self.acted.remove(&unit);
    }

    /// Issue a unit-action order, unless the unit already has one. Returns whether it was issued.
    pub fn unit_order(&mut self, unit: UnitId, order: Order) -> bool {
        if self.has_acted(unit) {
            return false;
        }
        if !self.acted.insert(unit) {
            return false;
        }
        // A longer route can cross a newly sighted enemy even when its destination remains
        // useful. Stop at the last clear tile; the core rejects known enemies inside a
        // MoveUnitPath, including when stop_on_block is set.
        let order =
            match order {
                Order::MoveUnitPath {
                    unit,
                    to,
                    path,
                    stop_on_block,
                } => {
                    let blocked =
                        path.iter()
                            .take(path.len().saturating_sub(1))
                            .position(|h| {
                                self.view().units.iter().any(|u| {
                                    u.pos == *h && self.view().at_war(self.view().me, u.owner)
                                }) || self.view().cities.iter().any(|c| {
                                    c.pos == *h && self.view().at_war(self.view().me, c.owner)
                                })
                            });
                    if let Some(i) = blocked {
                        if let Some(&safe_to) = path[..i].last() {
                            Order::MoveUnitPath {
                                unit,
                                to: safe_to,
                                path: path[..i].to_vec(),
                                stop_on_block,
                            }
                        } else {
                            Order::SkipUnit { unit }
                        }
                    } else {
                        Order::MoveUnitPath {
                            unit,
                            to,
                            path,
                            stop_on_block,
                        }
                    }
                }
                other => other,
            };
        self.orders.push(order);
        true
    }

    /// Move `u` to `to`, or hold if `to` is where it stands or not a legal target.
    pub fn move_or_hold(&mut self, u: &UnitView, to: Hex) -> bool {
        if to == u.pos || !self.ctx.reachable(u.pos, to) {
            self.unit_order(u.id, Order::SkipUnit { unit: u.id })
        } else {
            self.unit_order(u.id, Order::MoveUnit { unit: u.id, to })
        }
    }

    /// Units that had a destination but did not move at all last turn (full moves left, goto
    /// kept): they bounced off a friendly unit or were blocked.
    pub fn stuck(u: &UnitView) -> bool {
        u.goto.is_some_and(|g| g != u.pos) && u.moves_left >= u.max_moves && u.max_moves > 0
    }

    /// Friendly units of the same class stepping into the same tile all bounce, and would do
    /// so again every turn with the same orders. Break the tie: of two stuck same-class units
    /// within 2 of each other, the higher id holds this turn and the lower id goes first.
    pub fn plan_yields(&mut self) {
        let stuck: Vec<&UnitView> = self
            .ctx
            .own_units
            .iter()
            .copied()
            .filter(|u| Self::stuck(u))
            .collect();
        for u in &stuck {
            // Tactical response must not be preempted by a routine traffic hold.
            if self.exposure_at(u.pos) > 0 {
                continue;
            }
            let yields = stuck
                .iter()
                .any(|o| o.id < u.id && o.military == u.military && o.pos.distance(u.pos) <= 2)
                || self.view().units.iter().any(|o| {
                    // Other teams' destinations are private. Full movement remaining and
                    // proximity are visible; a stable ID breaks recurring neutral contests.
                    o.owner != self.ctx.me
                        && !self.view().at_war(self.ctx.me, o.owner)
                        && o.id < u.id
                        && o.moves_left >= o.max_moves
                        && o.pos.distance(u.pos) <= 2
                });
            if yields {
                if u.military {
                    self.mil_dest.insert(u.pos);
                }
                self.unit_order(u.id, Order::SkipUnit { unit: u.id });
            }
        }
    }

    pub(crate) fn attack_threshold(&self) -> i32 {
        crate::search::Stance::threshold(
            self.campaigns.plan.stance,
            self.knobs.attack_threshold() * self.decisions.attack_ratio_percent / 100,
        )
    }

    /// Whether this empire uses no Gold (`FactionRule::IncaMita`).
    pub(crate) fn no_gold(&self) -> bool {
        legatum_core::data::no_gold_rules(
            self.view().rule_experiments.faction_rules_off,
            self.faction,
        )
    }

    /// Total net Food surplus per turn across all non-resisting owned cities (after population
    /// upkeep and Mit'a army Food upkeep), matching `goals::inca_net_food`.
    pub(crate) fn inca_net_food(&self) -> i32 {
        self.ctx
            .own_cities
            .iter()
            .filter_map(|c| {
                c.detail
                    .as_ref()
                    .filter(|d| d.resistance == 0)
                    .map(|d| d.yields.total.food - legatum_core::data::FOOD_PER_POP * c.population)
            })
            .sum()
    }

    /// Gold reserve held by economy/faction/allocation passes excluding the active operation's
    /// own reserve (`operation_reserve()`).
    pub(crate) fn gold_reserve_without_operation(&self) -> i32 {
        if self.no_gold() {
            return 0;
        }
        self.ordinary_gold_reserve()
            .max(self.siege_savings)
            .max(self.city_buy_savings)
            .max(self.age_card_savings)
            .max(self.allocation.gold_floor)
            + self.modernization_savings
            + self.air_guard_upgrade_gold()
    }

    /// Gold the AI keeps in hand before buying or upgrading.
    pub fn gold_reserve(&self) -> i32 {
        if self.no_gold() {
            return 0;
        }
        self.gold_reserve_without_operation() + self.operation_reserve()
    }

    /// Whether enemy aircraft are known to threaten us this turn (`air::front`).
    pub(crate) fn air_front(&self) -> bool {
        self.air_front_bases().is_some()
    }

    /// This turn's guard bases, nearest the known air threat first (`air::front`).
    pub(crate) fn air_front_bases(&self) -> Option<&[legatum_core::CityId]> {
        self.air_front_known
            .get_or_init(|| {
                crate::air::front::front(
                    self.view(),
                    self.decisions.air_front_era.clamp(0, 2) as u8,
                )
                .map(|f| f.bases)
            })
            .as_deref()
    }

    /// `air_guard_upgrade`: the Gold our Biplanes need to become Fighters, held back from other
    /// spending while enemy aircraft are known.
    pub(crate) fn air_guard_upgrade_gold(&self) -> i32 {
        if self.difficulty == AiDifficulty::Easy {
            return 0;
        }
        *self.air_guard_savings.get_or_init(|| {
            if !self.air_front() {
                return 0;
            }
            let v = self.view();
            v.aircraft
                .iter()
                .filter(|a| a.owner == v.me && a.kind == legatum_core::UnitKind::Biplane)
                .filter_map(|a| a.upgrade_options.first().map(|o| o.cost))
                .sum()
        })
    }

    /// Swiss hoard: the plan fights a war we are in, and the not-yet-held hoard is not
    /// what wins the game, so the Gold saved toward it is spendable.
    /// `swiss_hoard_any_war` also releases it when an actual war lacks that plan.
    pub(crate) fn hoard_spent_at_war(&self) -> bool {
        if !self.hard_defense() || self.hoard_held() || self.saving_wins() {
            return false;
        }
        let v = self.view();
        self.routed_plan()
            .and_then(|p| p.kind.war_target())
            .is_some_and(|team| v.teams_at_war(v.team, team))
            || (self.faction == Faction::Switzerland
                && self.decisions.swiss_hoard_any_war > 0
                && v.players
                    .iter()
                    .any(|player| player.id != v.me && v.at_war(v.me, player.id)))
    }

    pub(crate) fn ordinary_gold_reserve(&self) -> i32 {
        self.ordinary_gold_reserve_with(true)
    }

    /// `ordinary_gold_reserve`, with `goal` false leaving out the Swiss hoard's saving (gene
    /// `modern_army`: refitting an obsolete army is defence, not routine spending).
    pub(crate) fn ordinary_gold_reserve_with(&self, goal: bool) -> i32 {
        if self.no_gold() {
            return 0;
        }
        let defender = if self.hard_defense() && self.decisions.neighbour_fall > 0 {
            self.ctx.own_cities.iter().filter(|c| self.neighbour_fall_power(c) > 0)
                .filter_map(|c| c.detail.as_ref())
                .flat_map(|d| d.options.iter())
                .filter(|o| matches!(o.item, legatum_core::ProductionItem::Unit { unit }
                    if crate::composition::is_melee_line(unit) || crate::composition::is_ranged_line(unit)))
                .filter_map(|o| o.buy_cost)
                .min().unwrap_or(0)
        } else {
            0
        };
        let deficit = self.deficit_reserve();
        if goal
            && self.faction == Faction::Switzerland
            && self.saving_for_goal()
            && !self.hoard_spent_at_war()
        {
            // Bank the treasury only when its VP is the best concrete finish.
            // Otherwise land, buildings and defenders can earn more than idle Gold.
            // Emergency defenders still bypass this ordinary purchase reserve.
            // Held, the hoard scores a live VP: only Gold above it (plus any deficit the
            // turn's income will draw down) is spendable on routine buys.
            let hoard = legatum_core::goals::SWISS_HOARD_GOLD;
            return defender.max(if self.hoard_held() {
                hoard + (-self.planned_net_gold(0)).max(0)
            } else {
                hoard
            });
        }
        if self.faction == Faction::Switzerland {
            let defense = 100;
            return defense.max(deficit).max(defender);
        }
        // Solvent empires invest their income. A reserve pays an actual deficit, not a
        // growing arbitrary tax on every city; it must not strand a dying empire's gold.
        deficit.max(defender)
    }

    /// Pressure rises in the second half, or when a hostile team approaches its public VP
    /// target. It changes objectives and army investment, never the safe-attack threshold.
    pub(crate) fn conquest_pressure(&self) -> i32 {
        let v = self.view();
        let horizon = v
            .turn_limit
            .unwrap_or(legatum_core::data::EXPECTED_GAME_TURNS)
            .max(1);
        let time = (u64::from(v.turn)
            .saturating_mul(2)
            .saturating_sub(u64::from(horizon))
            * 100
            / u64::from(horizon))
        .min(100) as i32;
        let race = v
            .standings
            .iter()
            .filter(|s| s.team != v.team && s.target > 0)
            .map(|s| {
                // Hard reads the public VP track earlier and reacts to a runaway leader
                // from 40% of its target instead of 60%.
                if self.difficulty == AiDifficulty::Hard {
                    (s.vp * 100 / s.target)
                        .saturating_sub(self.decisions.leader_pressure_hard_percent as u32)
                        .min(50) as i32
                        * 2
                } else {
                    (s.vp * 100 / s.target)
                        .saturating_sub(self.decisions.leader_pressure_percent as u32)
                        .min(40) as i32
                        * 2
                }
            })
            .max()
            .unwrap_or(0);
        // A conqueror on the war path is a race too, even with few VP (threat.rs).
        time.max(race).max(self.threat_pressure())
    }

    pub(crate) fn turns_remaining(&self) -> i32 {
        // Uncapped games must keep researching and building past the expected length.
        self.view().turn_limit.map_or(i32::MAX, |limit| {
            limit
                .saturating_sub(self.view().turn)
                .saturating_add(1)
                .min(i32::MAX as u32) as i32
        })
    }
}

#[cfg(test)]
mod inca_net_food_tests {
    use super::*;
    use legatum_core::{Faction, GameSetup, Hex, PlayerId, Terrain, UnitKind};

    #[test]
    fn ai_inca_net_food_skips_resisting_cities_matching_core() {
        let setup = GameSetup::standard(7, [Faction::Inca, Faction::Rome]);
        let mut s = legatum_core::game::new_game(&setup);
        for t in &mut s.map.tiles {
            t.terrain = Terrain::Grassland;
            t.river = 0;
            t.resource = None;
            t.wonder = None;
            t.ruin = false;
            t.owner = None;
            t.city = None;
        }
        s.cities.clear();
        s.units.clear();
        let s1 =
            legatum_core::game::spawn_unit(&mut s, PlayerId(0), UnitKind::Settler, Hex::new(4, 4));
        let c1 = legatum_core::rules::cities::found_city(&mut s, s1, &mut vec![]).unwrap();
        s.cities.get_mut(&c1).unwrap().population = 2;
        let s2 =
            legatum_core::game::spawn_unit(&mut s, PlayerId(0), UnitKind::Settler, Hex::new(12, 6));
        let c_res = legatum_core::rules::cities::found_city(&mut s, s2, &mut vec![]).unwrap();
        {
            let cr = s.cities.get_mut(&c_res).unwrap();
            cr.population = 3;
            cr.resistance = 3;
        }
        let view = legatum_core::view::player_view(&s, PlayerId(0));
        let p = Planner::new(&view, Knobs::for_faction(Faction::Inca), Faction::Inca, 0);
        assert_eq!(
            p.inca_net_food(),
            legatum_core::goals::inca_net_food(&s, PlayerId(0)),
            "AI inca_net_food must ignore resisting pop-3 city just like core goals::inca_net_food"
        );
    }
}

/// Where a player campaign stands (#1431), for its card and the map tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CampaignPhase {
    /// No member is in place yet.
    March,
    /// Some members are in place, the rest still on the way.
    Gather,
    /// The army has gathered, or a member is fighting next to the city.
    Assault,
}

/// A player campaign's orders for this turn and its phase.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CampaignPlan {
    pub orders: Vec<Order>,
    pub phase: CampaignPhase,
    /// Members within `campaigns::GATHER_RADIUS` of the city.
    pub in_place: u32,
    /// Living members.
    pub total: u32,
}

/// The phase of the campaign against `target` with these `members` (no orders).
pub fn campaign_status(
    view: &PlayerView,
    target: legatum_core::CityId,
    members: &[UnitId],
) -> CampaignPlan {
    let pos = view.cities.iter().find(|c| c.id == target).map(|c| c.pos);
    let alive: Vec<&UnitView> = view
        .units
        .iter()
        .filter(|u| u.owner == view.me && members.contains(&u.id))
        .collect();
    let in_place = pos.map_or(0, |pos| {
        alive
            .iter()
            .filter(|u| u.pos.distance(pos) <= legatum_core::campaigns::GATHER_RADIUS)
            .count()
    }) as u32;
    let record = view.campaigns.iter().find(|c| c.city == target);
    let engaged = pos.is_some_and(|pos| alive.iter().any(|u| u.pos.distance(pos) <= 1));
    let phase = if record.is_some_and(|c| c.gathered) || engaged {
        CampaignPhase::Assault
    } else if in_place > 0 {
        CampaignPhase::Gather
    } else {
        CampaignPhase::March
    };
    CampaignPlan {
        orders: Vec::new(),
        phase,
        in_place,
        total: alive.len() as u32,
    }
}

#[cfg(test)]
mod campaign_search_leash_tests {
    use super::*;
    use legatum_core::{CityId, GameState, PlayerId, player_view};

    const ME: PlayerId = PlayerId(0);
    const TARGET: CityId = CityId(31);
    const MEMBER: UnitId = UnitId(198);

    /// The recorded campaign of `tests/fixtures/campaign-leash-t131.md`, with member 198 at `hp`.
    fn view(hp: i32) -> (PlayerView, Hex, Hex) {
        let mut state: GameState = serde_json::from_reader(flate2::read::GzDecoder::new(
            &include_bytes!("../tests/fixtures/campaign-leash-t131.json.gz")[..],
        ))
        .unwrap();
        state.units.get_mut(&MEMBER).unwrap().hp = hp;
        let view = player_view(&state, ME);
        let city = view.cities.iter().find(|c| c.id == TARGET).unwrap().pos;
        let at = state.units[&MEMBER].pos;
        let away = at
            .neighbors()
            .into_iter()
            .max_by_key(|h| h.distance(city))
            .unwrap();
        assert!(away.distance(city) > at.distance(city));
        (view, city, away)
    }

    #[test]
    fn a_healthy_member_the_search_sends_away_plays_the_planner_order() {
        let (view, city, away) = view(100);
        let found = vec![Order::MoveUnit {
            unit: MEMBER,
            to: away,
        }];
        let base = vec![Order::MoveUnit {
            unit: MEMBER,
            to: city,
        }];
        assert_eq!(
            leash_search_orders(&view, TARGET, found, base.clone()),
            base
        );
    }

    #[test]
    fn a_healthy_member_the_search_holds_back_plays_the_planner_order() {
        let (view, city, _) = view(100);
        let found = vec![Order::SkipUnit { unit: MEMBER }];
        let base = vec![Order::MoveUnit {
            unit: MEMBER,
            to: city,
        }];
        assert_eq!(
            leash_search_orders(&view, TARGET, found, base.clone()),
            base
        );
    }

    #[test]
    fn a_hurt_member_may_pull_back_to_heal() {
        let (view, city, away) = view(CAMPAIGN_HEAL_HP - 1);
        let found = vec![Order::MoveUnit {
            unit: MEMBER,
            to: away,
        }];
        let base = vec![Order::MoveUnit {
            unit: MEMBER,
            to: city,
        }];
        assert_eq!(
            leash_search_orders(&view, TARGET, found.clone(), base),
            found
        );
    }
}
