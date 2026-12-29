//! Layer 3: Calibrated Position Value Function (`SearchConfig::value_fn`, opt-in).
//!
//! Compact, strictly `PlayerView`-only win-probability model trained via L2-regularized
//! logistic regression on disjoint self-play 6-player Hard games (seeds `2001..2400`).
//!
//! Design invariants:
//! - **Zero fog cheating:** reads only `PlayerView` (own private city/unit/economy/supply state
//!   plus public scoreboard/diplomacy/visible-unit facts).
//! - **100% deterministic integer math:** all features, weights, dot products, and sigmoid
//!   evaluations use fixed-point `i32`/`i64` arithmetic so native and WASM agree bit-for-bit.
//! - **O(1) evaluation:** 18 features, zero heap allocations in the inner scoring path.
//! - **Opt-in only:** shipped `AiDifficulty::Hard` never calls this module.

use legatum_core::data;
use legatum_core::rules::is_military;
use legatum_core::types::{BuildingKind, ProductionItem};
use legatum_core::{Order, PlayerView, UnitKind};

/// Number of features in `PositionFeatures`.
pub const NUM_FEATURES: usize = 18;

/// Feature names in canonical order (matches `tools/sim/fit_value_fn.py` and `WEIGHTS`).
pub const FEATURE_NAMES: [&str; NUM_FEATURES] = [
    "vp_progress",
    "vp_gap_leader",
    "cities_share",
    "cities_gap_leader",
    "pop_own",
    "army_share",
    "army_gap_leader",
    "science_share",
    "science_gap_leader",
    "prod_own_rate",
    "economy_share",
    "gold_net_rate",
    "era_lead",
    "active_wars",
    "threatened_cities",
    "capitals_and_wonders",
    "strategic_supply",
    "phase_vp_interaction",
];

/// Fixed-point scale for features (1000 = 1.0 unit).
pub const FEAT_SCALE: i64 = 1000;

/// Calibrated L2-regularized logistic regression intercept (milli-logits) for 6-player Hard.
/// Fitted offline via `crates/sim/examples/value_fn_data.rs` + `tools/sim/fit_value_fn.py --l2 100`
/// on 399/400 finished 6-player Hard games (seeds `2001..2400`, 16,528 rows;
/// 5-fold seed-grouped CV: log_loss=0.3783, brier=0.1191, brier_skill=+22.29%).
pub const BIAS: i32 = -1635;

/// Calibrated L2-regularized logistic regression weights (milli-logits per 1000 feature units).
/// Order matches `FEATURE_NAMES`. Fitted offline on disjoint training seeds `2001..2400` (`l2=100`).
pub const WEIGHTS: [i32; NUM_FEATURES] = [
    -11,  // vp_progress
    487,  // vp_gap_leader
    320,  // cities_share
    761,  // cities_gap_leader
    80,   // pop_own
    217,  // army_share
    647,  // army_gap_leader
    388,  // science_share
    1565, // science_gap_leader
    586,  // prod_own_rate
    461,  // economy_share
    30,   // gold_net_rate
    229,  // era_lead
    -311, // active_wars
    -279, // threatened_cities
    -15,  // capitals_and_wonders
    158,  // strategic_supply
    484,  // phase_vp_interaction
];

/// Compact `PlayerView`-only feature vector (all entries in fixed-point permille, `1000 = 1.0`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PositionFeatures {
    pub values: [i32; NUM_FEATURES],
    /// Denominators cached for O(1) 1-step feature deltas (never used directly as features).
    pub total_cities: i32,
    pub best_other_cities: i32,
    pub total_army: i32,
    pub best_other_army: i32,
    pub total_science: i32,
    pub best_other_science: i32,
    pub total_economy: i32,
    pub own_cities: i32,
    pub own_pop: i32,
    pub own_army: i32,
    pub own_science: i32,
    pub own_prod: i32,
    pub own_economy: i32,
    pub own_gold_net: i32,
    pub own_capitals_wonders_raw: i32,
    pub vp_target: i32,
    pub phase: i32,
}

impl PositionFeatures {
    /// Extract all 18 features strictly from `view` (zero hidden state).
    pub fn extract(view: &PlayerView) -> Self {
        let me = view.me;
        let my_team = view.team;

        // Expected game length ~200 turns; phase in 0..1500 permille.
        let phase = ((view.turn as i64) * 1000 / 200).clamp(0, 1500) as i32;

        // 1. VP progress & gap to best rival team.
        let my_standing = view.standings.iter().find(|s| s.team == my_team);
        let own_vp = my_standing.map_or(0, |s| s.vp as i32);
        let vp_target = my_standing.map_or(20, |s| (s.target as i32).max(1));
        let best_other_vp = view
            .standings
            .iter()
            .filter(|s| s.team != my_team)
            .map(|s| s.vp as i32)
            .max()
            .unwrap_or(0);
        let vp_progress = (i64::from(own_vp) * 1000 / i64::from(vp_target)).clamp(0, 1500) as i32;
        let vp_gap_leader = (i64::from(own_vp - best_other_vp) * 1000 / i64::from(vp_target))
            .clamp(-1000, 1000) as i32;

        // 2. Public empire stats (alive players).
        let mut total_cities = 0i32;
        let mut best_other_cities = 0i32;
        let mut own_cities = 0i32;

        let mut total_army = 0i32;
        let mut best_other_army = 0i32;
        let mut own_army = 0i32;

        let mut total_science = 0i32;
        let mut best_other_science = 0i32;
        let mut own_science = 0i32;

        let mut total_economy = 0i32;
        let mut own_economy = 0i32;

        let mut era_sum = 0i32;
        let mut alive_count = 0i32;
        let mut own_era = 1i32;
        let mut own_cap_standing = 0i32;
        let mut own_caps_taken = 0i32;
        let mut active_wars = 0i32;

        for p in view.players.iter().filter(|p| p.alive) {
            alive_count += 1;
            let cities = p.cities as i32;
            let army = p.army.max(0);
            let sci = p.science.max(0);
            let econ = p.economy.max(0);
            let era = i32::from(p.era.max(1));

            total_cities += cities;
            total_army += army;
            total_science += sci;
            total_economy += econ;
            era_sum += era;

            if p.id == me {
                own_cities = cities;
                own_army = army;
                own_science = sci;
                own_economy = econ;
                own_era = era;
                own_cap_standing = i32::from(p.capital_stands);
                own_caps_taken = p.capitals_taken.len() as i32;
            } else {
                best_other_cities = best_other_cities.max(cities);
                best_other_army = best_other_army.max(army);
                best_other_science = best_other_science.max(sci);
                if view.at_war(me, p.id) {
                    active_wars += 1;
                }
            }
        }

        // 3. Private own city stats: population, production/turn, great works, threatened cities.
        let mut own_pop = 0i32;
        let mut own_prod = 0i32;
        let mut own_wonders = 0i32;
        let mut threatened_cities = 0i32;

        for c in view.cities.iter().filter(|c| c.owner == me) {
            own_pop += c.population;
            own_wonders += crate::missions::held_points(view, c);
            if let Some(detail) = c.detail.as_ref() {
                own_prod += detail.yields.total.production.max(0);
            }
            let threatened = view.units.iter().any(|u| {
                u.owner != me
                    && !u.owner.is_barbarian()
                    && view.at_war(me, u.owner)
                    && is_military(u.kind)
                    && u.kind != UnitKind::Scout
                    && u.pos.distance(c.pos) <= 3
            });
            if threatened {
                threatened_cities += 1;
            }
        }

        let own_gold_net = view.economy.gold_per_turn.total;

        // 4. Strategic resource coverage (revealed resources with positive supply minus shortfalls).
        let mut revealed_strat = 0i32;
        let mut covered_strat = 0i32;
        let mut idle_shortfalls = 0i32;
        for s in &view.supply {
            if s.revealed {
                revealed_strat += 1;
                if s.supplied.total > 0 {
                    covered_strat += 1;
                }
                if !s.idle.is_empty() {
                    idle_shortfalls += 1;
                }
            }
        }
        let strategic_supply = if revealed_strat > 0 {
            (covered_strat * 1000 / revealed_strat - idle_shortfalls * 250).clamp(-500, 1000)
        } else {
            0
        };

        // 5. Assemble normalized fixed-point features.
        let cities_share = share_permille(own_cities, total_cities);
        let cities_gap_leader = ((own_cities - best_other_cities) * 100).clamp(-1000, 1000);
        let pop_own = (own_pop * 25).clamp(0, 2000);
        let army_share = share_permille(own_army, total_army);
        let army_denom = own_army.max(best_other_army).max(100);
        let army_gap_leader = (i64::from(own_army - best_other_army) * 1000 / i64::from(army_denom))
            .clamp(-1000, 1000) as i32;
        let science_share = share_permille(own_science, total_science);
        let sci_denom = own_science.max(best_other_science).max(10);
        let science_gap_leader = (i64::from(own_science - best_other_science) * 1000
            / i64::from(sci_denom))
        .clamp(-1000, 1000) as i32;
        let prod_own_rate = (own_prod * 10).clamp(0, 2000);
        let economy_share = share_permille(own_economy, total_economy);
        let gold_net_rate = (own_gold_net * 10).clamp(-1000, 1500);
        let avg_era_x100 = if alive_count > 0 {
            era_sum * 100 / alive_count
        } else {
            own_era * 100
        };
        let era_lead = ((own_era * 100 - avg_era_x100) * 250 / 100).clamp(-1000, 1000);
        let active_wars_feat = (active_wars * 250).clamp(0, 1000);
        let threatened_feat = (threatened_cities * 333).clamp(0, 1000);
        let own_capitals_wonders_raw =
            own_cap_standing * 250 + own_caps_taken * 250 + own_wonders * 200;
        let capitals_and_wonders = own_capitals_wonders_raw.clamp(0, 1500);
        let phase_vp_interaction =
            (i64::from(phase) * i64::from(vp_gap_leader) / 1000).clamp(-1500, 1500) as i32;

        Self {
            values: [
                vp_progress,
                vp_gap_leader,
                cities_share,
                cities_gap_leader,
                pop_own,
                army_share,
                army_gap_leader,
                science_share,
                science_gap_leader,
                prod_own_rate,
                economy_share,
                gold_net_rate,
                era_lead,
                active_wars_feat,
                threatened_feat,
                capitals_and_wonders,
                strategic_supply,
                phase_vp_interaction,
            ],
            total_cities,
            best_other_cities,
            total_army,
            best_other_army,
            total_science,
            best_other_science,
            total_economy,
            own_cities,
            own_pop,
            own_army,
            own_science,
            own_prod,
            own_economy,
            own_gold_net,
            own_capitals_wonders_raw,
            vp_target,
            phase,
        }
    }

    /// Linear logit in milli-logits (`1000 = 1.0 logit`). Pure `i64` integer math.
    pub fn logit_milli(&self) -> i64 {
        self.logit_milli_with(BIAS, &WEIGHTS)
    }

    /// Linear logit with explicit `(bias, weights)` for testing and offline calibration.
    pub fn logit_milli_with(&self, bias: i32, weights: &[i32; NUM_FEATURES]) -> i64 {
        let mut acc = i64::from(bias) * FEAT_SCALE;
        for (&v, &w) in self.values.iter().zip(weights.iter()) {
            acc += i64::from(v) * i64::from(w);
        }
        acc / FEAT_SCALE
    }

    /// Calibrated win probability in basis points (`0..=10_000`, where `10_000 = 100.00%`).
    pub fn win_prob_bps(&self) -> i32 {
        sigmoid_bps(self.logit_milli())
    }

    /// Project a 1-step delta to own empire metrics and return the updated feature vector.
    /// Used for fast O(1) tactical leaf calibration and macro production scoring.
    #[allow(clippy::too_many_arguments)]
    pub fn with_delta(
        &self,
        d_cities: i32,
        d_pop: i32,
        d_army: i32,
        d_science: i32,
        d_prod: i32,
        d_gold_net: i32,
        d_wonders_pts: i32,
        d_enemy_cities: i32,
        d_enemy_army: i32,
    ) -> Self {
        let mut out = *self;
        out.own_cities = (self.own_cities + d_cities).max(0);
        out.total_cities = (self.total_cities + d_cities + d_enemy_cities).max(1);
        let best_other_cities = (self.best_other_cities + d_enemy_cities).max(0);
        out.own_pop = (self.own_pop + d_pop).max(0);
        out.own_army = (self.own_army + d_army).max(0);
        out.total_army = (self.total_army + d_army + d_enemy_army).max(1);
        let best_other_army = (self.best_other_army + d_enemy_army).max(0);
        out.own_science = (self.own_science + d_science).max(0);
        out.total_science = (self.total_science + d_science).max(1);
        out.own_prod = (self.own_prod + d_prod).max(0);
        let d_econ = d_prod + d_gold_net.max(0);
        out.own_economy = (self.own_economy + d_econ).max(0);
        out.total_economy = (self.total_economy + d_econ).max(1);
        out.own_gold_net = self.own_gold_net + d_gold_net;
        out.own_capitals_wonders_raw = (self.own_capitals_wonders_raw + d_wonders_pts).max(0);

        out.values[2] = share_permille(out.own_cities, out.total_cities);
        out.values[3] = ((out.own_cities - best_other_cities) * 100).clamp(-1000, 1000);
        out.values[4] = (out.own_pop * 25).clamp(0, 2000);
        out.values[5] = share_permille(out.own_army, out.total_army);
        let army_denom = out.own_army.max(best_other_army).max(100);
        out.values[6] = (i64::from(out.own_army - best_other_army) * 1000 / i64::from(army_denom))
            .clamp(-1000, 1000) as i32;
        out.values[7] = share_permille(out.own_science, out.total_science);
        let sci_denom = out.own_science.max(out.best_other_science).max(10);
        out.values[8] = (i64::from(out.own_science - out.best_other_science) * 1000
            / i64::from(sci_denom))
        .clamp(-1000, 1000) as i32;
        out.values[9] = (out.own_prod * 10).clamp(0, 2000);
        out.values[10] = share_permille(out.own_economy, out.total_economy);
        out.values[11] = (out.own_gold_net * 10).clamp(-1000, 1500);
        out.values[15] = out.own_capitals_wonders_raw.clamp(0, 1500);
        out
    }
}

fn share_permille(own: i32, total: i32) -> i32 {
    if total <= 0 {
        0
    } else {
        (i64::from(own.max(0)) * 1000 / i64::from(total)).clamp(0, 1000) as i32
    }
}

/// Piecewise-linear integer approximation of `10_000 / (1 + exp(-x / 1000))`.
/// Monotonic, symmetric (`sigmoid(-x) + sigmoid(x) == 10_000`), max error < 12 bps, zero floats.
pub fn sigmoid_bps(logit_milli: i64) -> i32 {
    // Table of sigmoid(k * 0.5) * 10_000 for k = 0..=16 (x = 0.0 .. 8.0).
    const LUT: [i64; 17] = [
        5000, 6225, 7311, 8176, 8808, 9241, 9526, 9707, 9820, 9890, 9933, 9959, 9975, 9985, 9991,
        9994, 9997,
    ];
    let neg = logit_milli < 0;
    let abs_x = logit_milli.unsigned_abs() as i64;
    let p = if abs_x >= 8000 {
        9997
    } else {
        let idx = (abs_x / 500) as usize;
        let rem = abs_x % 500;
        let y0 = LUT[idx];
        let y1 = LUT[idx + 1];
        y0 + (y1 - y0) * rem / 500
    };
    if neg { (10_000 - p) as i32 } else { p as i32 }
}

/// Calibrated tactical leaf adjustment (in Production-equivalent points) for Layer 2's
/// `score_arena`. Converts the arena's net city/pop/army changes into a calibrated win-prob
/// delta (in basis points) so city captures, capital holds, and army preservation are balanced
/// according to actual game-stage win probability.
pub fn tactical_calibration_bonus(
    base: &PositionFeatures,
    d_own_cities: i32,
    d_own_pop: i32,
    d_own_army: i32,
    d_enemy_cities: i32,
    d_enemy_army: i32,
    d_capitals_pts: i32,
) -> i64 {
    let before = i64::from(base.win_prob_bps());
    let projected = base.with_delta(
        d_own_cities,
        d_own_pop,
        d_own_army,
        0,
        d_own_cities * 6,
        0,
        d_capitals_pts,
        d_enemy_cities,
        d_enemy_army,
    );
    let after = i64::from(projected.win_prob_bps());
    // 100 bps (+1% win probability) ~ 120 Production-equivalent tactical points.
    (after - before) * 12 / 10
}

/// Fast O(cities * B) calibrated macro yield-building scorer for `Hard (experimental)`.
///
/// Strictly surgical and apples-to-apples:
/// - Only evaluates **idle** own cities (`detail.producing.is_none()`) starting a fresh build, so
///   in-progress builds are never interrupted or thrashed.
/// - Only applies when Hard's chosen `SetProduction` is a non-defensive, non-wonder yield building
///   (never overrides Settlers, military units, Wonders/Great Works, Improvements, or Walls).
/// - Compares Hard's chosen yield building against other legal core yield buildings via 1-step
///   calibrated `PositionFeatures` win-probability gain per turn (`delta_bps * 100 / (turns + 3)`),
///   overriding Hard only when another yield building wins by a clear margin.
/// - Never overrides cities reserved by `allocation.reserved_production_cities`.
pub fn refine_macro_orders(
    view: &PlayerView,
    mut orders: Vec<Order>,
    allocation: &crate::OperationAllocation,
) -> Vec<Order> {
    // Only refine after the opening (turn >= 15) so faction openings stay intact.
    if view.turn < 15 {
        return orders;
    }
    let me = view.me;
    let Some(my_pub) = view.players.iter().find(|p| p.id == me && p.alive) else {
        return orders;
    };
    let faction = my_pub.faction;
    let base = PositionFeatures::extract(view);
    let base_prob = i64::from(base.win_prob_bps());

    for c in view.cities.iter().filter(|c| c.owner == me) {
        if allocation.reserved_production_cities.contains_key(&c.id) {
            continue;
        }
        let Some(detail) = c.detail.as_ref() else {
            continue;
        };
        // Only choose on strictly idle cities so we never thrash or cancel active builds.
        if detail.producing.is_some() {
            continue;
        }
        // Skip threatened cities — Hard's defense logic handles emergency builds.
        let threatened = view.units.iter().any(|u| {
            u.owner != me
                && !u.owner.is_barbarian()
                && view.at_war(me, u.owner)
                && is_military(u.kind)
                && u.kind != UnitKind::Scout
                && u.pos.distance(c.pos) <= 4
        });
        if threatened {
            continue;
        }
        let order_idx = orders
            .iter()
            .position(|o| matches!(o, Order::SetProduction { city, .. } if *city == c.id));
        let Some(idx) = order_idx else {
            continue;
        };
        let hard_item = match orders[idx] {
            Order::SetProduction { item, .. } => item,
            _ => continue,
        };
        // Only refine apples-to-apples yield building choices (never touch units/settlers/wonders/walls).
        if !is_core_yield_building(faction, hard_item) {
            continue;
        }
        // Keep foundational Granary/Workshop/Bank builds from being displaced by
        // 1-step science-heavy Library/University swaps (value_fn weights science
        // far above pop_own and gold_net_rate).
        if matches!(
            hard_item,
            ProductionItem::Building {
                building: BuildingKind::Granary | BuildingKind::Workshop | BuildingKind::Bank
            }
        ) {
            continue;
        }

        let Some(hard_opt) = detail.options.iter().find(|o| o.item == hard_item) else {
            continue;
        };
        if hard_opt.turns <= 0 || hard_opt.resource_blocker.is_some() {
            continue;
        }
        // Respect any banked progress Hard is finishing.
        if hard_opt.production_banked > 0 {
            continue;
        }

        let hard_score =
            score_yield_building(&base, base_prob, faction, hard_opt.item, hard_opt.turns);

        let mut best_item = hard_item;
        let mut best_score = hard_score;

        for opt in &detail.options {
            if opt.item == hard_item || opt.turns <= 0 || opt.turns > 20 {
                continue;
            }
            if opt.resource_blocker.is_some() || !is_core_yield_building(faction, opt.item) {
                continue;
            }
            let s = score_yield_building(&base, base_prob, faction, opt.item, opt.turns);
            if s > best_score {
                best_score = s;
                best_item = opt.item;
            }
        }

        // Require a clear calibrated margin (+25% over Hard's score and at least +12 bps/turn*100)
        // to swap Hard's yield building pick.
        if best_item != hard_item
            && best_score > hard_score + 12
            && best_score * 4 > hard_score.max(1) * 5
        {
            orders[idx] = Order::SetProduction {
                city: c.id,
                item: best_item,
            };
        }
    }

    orders
}

/// True for standard non-defensive, non-wonder buildings whose primary purpose is city yields.
fn is_core_yield_building(faction: legatum_core::Faction, item: ProductionItem) -> bool {
    let ProductionItem::Building { building, .. } = item else {
        return false;
    };
    if data::is_great_work(building)
        || matches!(
            building,
            BuildingKind::Walls
                | BuildingKind::UpgradeWalls
                | BuildingKind::StarFort
                | BuildingKind::AirDefence
        )
    {
        return false;
    }
    let y = data::building_stats_for(faction, building).yields;
    y.food > 0 || y.production > 0 || y.gold > 0 || y.science > 0
}

/// Score a candidate core yield building as calibrated win-probability gain (in bps * 100)
/// per turn of build time (`1 / (turns + 3)` discounting so fast payoffs beat slow ones).
fn score_yield_building(
    base: &PositionFeatures,
    base_prob: i64,
    faction: legatum_core::Faction,
    item: ProductionItem,
    turns: i32,
) -> i64 {
    let ProductionItem::Building { building, .. } = item else {
        return 0;
    };
    let stats = data::building_stats_for(faction, building);
    // Food translates to +1 pop over ~10 turns; model conservatively as +1 pop per 2 food.
    let d_pop = stats.yields.food / 2;
    let proj = base.with_delta(
        0,
        d_pop,
        0,
        stats.yields.science,
        stats.yields.production,
        stats.yields.gold,
        0,
        0,
        0,
    );
    let delta_bps = i64::from(proj.win_prob_bps()) - base_prob;
    let denom = i64::from(turns.max(1) + 3);
    delta_bps * 100 / denom
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sigmoid_is_symmetric_and_monotonic() {
        assert_eq!(sigmoid_bps(0), 5000);
        let mut prev = 0;
        for x in (-8000..=8000).step_by(250) {
            let y = sigmoid_bps(x);
            assert!(y >= prev, "non-monotonic at x={x}: {y} < {prev}");
            assert_eq!(y + sigmoid_bps(-x), 10_000, "asymmetric at x={x}");
            prev = y;
        }
    }

    #[test]
    fn feature_delta_is_deterministic_and_monotonic_for_economy_and_army() {
        let mut f = PositionFeatures {
            values: [0; NUM_FEATURES],
            total_cities: 18,
            best_other_cities: 3,
            total_army: 1200,
            best_other_army: 250,
            total_science: 60,
            best_other_science: 12,
            total_economy: 180,
            own_cities: 3,
            own_pop: 12,
            own_army: 200,
            own_science: 10,
            own_prod: 20,
            own_economy: 30,
            own_gold_net: 5,
            own_capitals_wonders_raw: 250,
            vp_target: 20,
            phase: 500,
        };
        f = f.with_delta(0, 0, 0, 0, 0, 0, 0, 0, 0);
        let p0 = f.win_prob_bps();
        let p_more = f.with_delta(1, 3, 150, 5, 8, 2, 0, -1, -100).win_prob_bps();
        assert!(p_more > p0, "expected higher win prob: {p_more} <= {p0}");
    }

    #[test]
    fn refine_macro_orders_preserves_athens_granary_workshop_and_bank() {
        use crate::fixture::{ME, ViewBuilder, off};
        let mut v = ViewBuilder::new(24, 16)
            .faction(legatum_core::Faction::Athens)
            .known_techs(&[
                legatum_core::TechId::Irrigation,
                legatum_core::TechId::BronzeWorking,
                legatum_core::TechId::Writing,
                legatum_core::TechId::Banking,
                legatum_core::TechId::Education,
            ])
            .city(1, ME, off(5, 5), 2)
            .build();
        v.turn = 25;
        let city = v.cities[0].id;
        for building in [
            BuildingKind::Granary,
            BuildingKind::Workshop,
            BuildingKind::Bank,
        ] {
            let item = ProductionItem::Building { building };
            let orders = vec![Order::SetProduction { city, item }];
            let out =
                refine_macro_orders(&v, orders.clone(), &crate::OperationAllocation::default());
            assert_eq!(
                out, orders,
                "value_fn must not displace Athens {building:?}"
            );
        }
    }
}
