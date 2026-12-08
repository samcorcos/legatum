//! Attack-only pure-integer Entity-Attention Tactical Combat Transformer (#1122 Step 2b).
//!
//! - **Pure deterministic integer math (`i8`/`i32`/`i64` Q16 fixed-point):** zero `f32`/`f64`,
//!   identical on native x86_64/arm64 and `wasm32`.
//! - **Compile-time Pillar 5 fairness:** takes only `&PlayerView` (never `&GameState`).
//! - **Attack-only scope:** activates only for enemy cities at War with `>= 2` friendly non-Scout
//!   land military units within 3 hexes, and is gated behind the default-off sim-only `nt` flag.
//! - **Rules-version guard:** refuses to override orders if `RULES_VERSION != TRAINED_RULES_VERSION`.

use super::neural_tactics_weights as w;
use legatum_core::data::{self, FORTIFY_MAX};
use legatum_core::view::UnitView;
use legatum_core::{
    AttackMode, Hex, Order, PlayerView, RULES_VERSION, UnitId, UnitKind, forecast_attack_mode, los,
};
use std::collections::BTreeSet;

pub const FEAT_DIM: usize = 24;
pub const D_MODEL: usize = 64;
pub const N_HEAD: usize = 4;
pub const D_HEAD: usize = D_MODEL / N_HEAD; // 16
pub const D_FF: usize = 128;
pub const NUM_ACTIONS: usize = 12;
pub const MAX_ENTITIES: usize = 20;
pub const MAX_OWN: usize = 8;

const Q: u32 = 16;
const ONE: i32 = 1 << Q; // 65536
const ONE64: i64 = 1 << Q;
const MASKED_LOGIT: i32 = -10_000 * ONE;

#[inline]
fn q_div(num: i32, den: i32) -> i32 {
    if den == 0 {
        return 0;
    }
    ((i64::from(num) * ONE64) / i64::from(den)) as i32
}

#[inline]
fn isqrt_u64(n: u64) -> u64 {
    if n < 2 {
        return n;
    }
    let mut x = 1u64 << ((64 - n.leading_zeros()).div_ceil(2));
    loop {
        let next = (x + n / x) >> 1;
        if next >= x {
            return x;
        }
        x = next;
    }
}

fn i_linear(
    x: &[i32],
    w_i8: &[i8],
    scale_q16: i32,
    bias_q16: &[i32],
    in_dim: usize,
    out_dim: usize,
) -> Vec<i32> {
    let mut out = vec![0i32; out_dim];
    let s64 = i64::from(scale_q16);
    for (o, dst) in out.iter_mut().enumerate() {
        let base = o * in_dim;
        let mut acc: i64 = 0;
        for i in 0..in_dim {
            acc += i64::from(x[i]) * i64::from(w_i8[base + i]);
        }
        *dst = ((acc * s64) / ONE64) as i32 + bias_q16[o];
    }
    out
}

fn i_layernorm(x: &[i32], gamma: &[i32], beta: &[i32]) -> Vec<i32> {
    let d = x.len();
    let sum: i64 = x.iter().map(|&v| i64::from(v)).sum();
    let mean = (sum / d as i64) as i32;
    let mut var_sum: i64 = 0;
    for &v in x {
        let diff = i64::from(v) - i64::from(mean);
        var_sum += (diff * diff) / ONE64;
    }
    let var_q16 = (var_sum / d as i64).max(0) as u64 + 1;
    let std_q16 = isqrt_u64(var_q16 << Q).max(1) as i64;
    let mut out = vec![0i32; d];
    for i in 0..d {
        let norm = ((i64::from(x[i]) - i64::from(mean)) * ONE64) / std_q16;
        out[i] = ((norm * i64::from(gamma[i])) / ONE64) as i32 + beta[i];
    }
    out
}

#[inline]
fn i_exp_neg_q16(neg_x_q16: i32) -> i32 {
    if neg_x_q16 <= 0 {
        return ONE;
    }
    if neg_x_q16 >= 8 * ONE {
        return 0;
    }
    let idx = (neg_x_q16 >> 11) as usize;
    let frac = i64::from(neg_x_q16 & ((1 << 11) - 1));
    let y0 = i64::from(w::EXP_LUT[idx]);
    let y1 = i64::from(w::EXP_LUT[idx + 1]);
    (y0 - (((y0 - y1) * frac) >> 11)) as i32
}

struct LayerWeights {
    n1_w: &'static [i32],
    n1_b: &'static [i32],
    qkv_w: &'static [i8],
    qkv_s: i32,
    qkv_b: &'static [i32],
    out_w: &'static [i8],
    out_s: i32,
    out_b: &'static [i32],
    n2_w: &'static [i32],
    n2_b: &'static [i32],
    ff1_w: &'static [i8],
    ff1_s: i32,
    ff1_b: &'static [i32],
    ff2_w: &'static [i8],
    ff2_s: i32,
    ff2_b: &'static [i32],
}

const LAYERS: [LayerWeights; 2] = [
    LayerWeights {
        n1_w: &w::L0_N1_W,
        n1_b: &w::L0_N1_B,
        qkv_w: &w::L0_QKV_W,
        qkv_s: w::L0_QKV_S,
        qkv_b: &w::L0_QKV_B,
        out_w: &w::L0_OUT_W,
        out_s: w::L0_OUT_S,
        out_b: &w::L0_OUT_B,
        n2_w: &w::L0_N2_W,
        n2_b: &w::L0_N2_B,
        ff1_w: &w::L0_FF1_W,
        ff1_s: w::L0_FF1_S,
        ff1_b: &w::L0_FF1_B,
        ff2_w: &w::L0_FF2_W,
        ff2_s: w::L0_FF2_S,
        ff2_b: &w::L0_FF2_B,
    },
    LayerWeights {
        n1_w: &w::L1_N1_W,
        n1_b: &w::L1_N1_B,
        qkv_w: &w::L1_QKV_W,
        qkv_s: w::L1_QKV_S,
        qkv_b: &w::L1_QKV_B,
        out_w: &w::L1_OUT_W,
        out_s: w::L1_OUT_S,
        out_b: &w::L1_OUT_B,
        n2_w: &w::L1_N2_W,
        n2_b: &w::L1_N2_B,
        ff1_w: &w::L1_FF1_W,
        ff1_s: w::L1_FF1_S,
        ff1_b: &w::L1_FF1_B,
        ff2_w: &w::L1_FF2_W,
        ff2_s: w::L1_FF2_S,
        ff2_b: &w::L1_FF2_B,
    },
];

/// Pure-integer Q16 forward pass of the Gen 4 Entity-Attention Transformer for a single own unit slot.
pub fn forward_q16(
    ents: &[[i32; FEAT_DIM]],
    mask: &[u8],
    own_slot: usize,
    amask: &[u8; NUM_ACTIONS],
) -> [i32; NUM_ACTIONS] {
    let n = ents.len();
    assert!(n > 0 && own_slot < n && mask.len() == n);

    // 1. Entity encoder: Linear(24->64) -> ReLU -> Linear(64->64)
    let mut h: Vec<Vec<i32>> = (0..n)
        .map(|t| {
            let mut h1 = i_linear(
                &ents[t],
                &w::ENC0_W,
                w::ENC0_S,
                &w::ENC0_B,
                FEAT_DIM,
                D_MODEL,
            );
            for v in &mut h1 {
                if *v < 0 {
                    *v = 0;
                }
            }
            i_linear(&h1, &w::ENC2_W, w::ENC2_S, &w::ENC2_B, D_MODEL, D_MODEL)
        })
        .collect();

    let valid_idx: Vec<usize> = (0..n).filter(|&t| mask[t] != 0 || t == 0).collect();

    // 2. Two pre-LN Transformer encoder layers
    for lw in &LAYERS {
        let qkv: Vec<Vec<i32>> = (0..n)
            .map(|t| {
                let xn = i_layernorm(&h[t], lw.n1_w, lw.n1_b);
                i_linear(&xn, lw.qkv_w, lw.qkv_s, lw.qkv_b, D_MODEL, 3 * D_MODEL)
            })
            .collect();

        let mut attn_cat = vec![vec![0i32; D_MODEL]; n];
        for head in 0..N_HEAD {
            let off = head * D_HEAD;
            for qi in 0..n {
                let mut scores = Vec::with_capacity(valid_idx.len());
                let mut max_sc = i32::MIN;
                for &ki in &valid_idx {
                    let mut dot: i64 = 0;
                    for j in 0..D_HEAD {
                        dot += i64::from(qkv[qi][off + j]) * i64::from(qkv[ki][D_MODEL + off + j]);
                    }
                    let sc = (dot / (4 * ONE64)) as i32;
                    if sc > max_sc {
                        max_sc = sc;
                    }
                    scores.push(sc);
                }
                let mut exps = Vec::with_capacity(scores.len());
                let mut s_exp: i64 = 0;
                for sc in scores {
                    let e = i_exp_neg_q16(max_sc.saturating_sub(sc));
                    s_exp += i64::from(e);
                    exps.push(e);
                }
                let s_exp = s_exp.max(1);
                for j in 0..D_HEAD {
                    let mut acc: i64 = 0;
                    for (idx_k, &ki) in valid_idx.iter().enumerate() {
                        acc += i64::from(exps[idx_k]) * i64::from(qkv[ki][2 * D_MODEL + off + j]);
                    }
                    attn_cat[qi][off + j] = (acc / s_exp) as i32;
                }
            }
        }

        for t in 0..n {
            let ao = i_linear(&attn_cat[t], lw.out_w, lw.out_s, lw.out_b, D_MODEL, D_MODEL);
            for j in 0..D_MODEL {
                h[t][j] += ao[j];
            }
            let xn2 = i_layernorm(&h[t], lw.n2_w, lw.n2_b);
            let mut ff1 = i_linear(&xn2, lw.ff1_w, lw.ff1_s, lw.ff1_b, D_MODEL, D_FF);
            for v in &mut ff1 {
                if *v < 0 {
                    *v = 0;
                }
            }
            let ff2 = i_linear(&ff1, lw.ff2_w, lw.ff2_s, lw.ff2_b, D_FF, D_MODEL);
            for j in 0..D_MODEL {
                h[t][j] += ff2[j];
            }
        }
    }

    // 3. Policy head on own_slot
    let raw = i_linear(
        &h[own_slot],
        &w::POL_W,
        w::POL_S,
        &w::POL_B,
        D_MODEL,
        NUM_ACTIONS,
    );
    let mut eff_mask = *amask;
    if eff_mask.iter().all(|&m| m == 0) {
        eff_mask[0] = 1;
    }
    let mut out = [MASKED_LOGIT; NUM_ACTIONS];
    for a in 0..NUM_ACTIONS {
        if eff_mask[a] != 0 {
            out[a] = raw[a];
        }
    }
    out
}

fn passable(view: &PlayerView, h: Hex) -> bool {
    view.tile_move_cost_for(view.me, h).is_some()
}

fn touches_unit(order: &Order, units: &BTreeSet<UnitId>) -> bool {
    let unit = match order {
        Order::SetAutomation { unit, .. }
        | Order::SetAutoFire { unit, .. }
        | Order::MoveUnit { unit, .. }
        | Order::MoveUnitPath { unit, .. }
        | Order::SleepUnit { unit, .. }
        | Order::SkipUnit { unit }
        | Order::FoundCity { unit }
        | Order::DisbandUnit { unit }
        | Order::RangedAttack { unit, .. }
        | Order::UpgradeUnit { unit } => *unit,
        _ => return false,
    };
    units.contains(&unit)
}

fn decode_action(
    view: &PlayerView,
    city_pos: Hex,
    city_hp: i32,
    u: &UnitView,
    action: u8,
    enemies: &[&UnitView],
) -> Order {
    let clear =
        |from: Hex, to: Hex| los::visible(from, to, |h| view.tile(h).and_then(|t| t.terrain));
    let step_toward = |target: Hex, prefer_cover: bool| -> Order {
        if let Some(next) = u
            .pos
            .neighbors()
            .into_iter()
            .filter(|h| passable(view, *h))
            .min_by_key(|h| {
                let def = if prefer_cover {
                    view.tile(*h)
                        .and_then(|t| t.terrain)
                        .map_or(0, |ter| ter.defense_bonus())
                } else {
                    0
                };
                (h.distance(target), std::cmp::Reverse(def), h.q, h.r)
            })
        {
            Order::MoveUnit {
                unit: u.id,
                to: next,
            }
        } else {
            Order::SkipUnit { unit: u.id }
        }
    };

    match action {
        0 => Order::SkipUnit { unit: u.id },
        1 => {
            if u.ranged > 0 && u.pos.distance(city_pos) <= u.range && clear(u.pos, city_pos) {
                Order::RangedAttack {
                    unit: u.id,
                    target: city_pos,
                }
            } else if u.ranged == 0 {
                Order::MoveUnit {
                    unit: u.id,
                    to: city_pos,
                }
            } else {
                step_toward(city_pos, false)
            }
        }
        2 => {
            if let Some(e) = enemies.iter().min_by_key(|e| {
                (
                    e.pos.distance(u.pos) > u.range.max(1),
                    e.hp,
                    e.pos.distance(u.pos),
                    e.id,
                )
            }) {
                if u.ranged > 0 && u.pos.distance(e.pos) <= u.range && clear(u.pos, e.pos) {
                    Order::RangedAttack {
                        unit: u.id,
                        target: e.pos,
                    }
                } else if u.ranged == 0 {
                    Order::MoveUnit {
                        unit: u.id,
                        to: e.pos,
                    }
                } else {
                    step_toward(e.pos, false)
                }
            } else {
                Order::SkipUnit { unit: u.id }
            }
        }
        3 => {
            if let Some(e) = enemies
                .iter()
                .filter(|e| e.ranged > 0)
                .min_by_key(|e| (e.pos.distance(u.pos), e.hp, e.id))
            {
                if u.ranged > 0 && u.pos.distance(e.pos) <= u.range && clear(u.pos, e.pos) {
                    Order::RangedAttack {
                        unit: u.id,
                        target: e.pos,
                    }
                } else if u.ranged == 0 {
                    Order::MoveUnit {
                        unit: u.id,
                        to: e.pos,
                    }
                } else {
                    step_toward(e.pos, false)
                }
            } else {
                Order::SkipUnit { unit: u.id }
            }
        }
        4 => {
            if u.pos.distance(city_pos) <= 3 {
                Order::SkipUnit { unit: u.id }
            } else {
                step_toward(city_pos, true)
            }
        }
        5 => {
            let flank = city_pos
                .neighbors()
                .into_iter()
                .filter(|h| passable(view, *h))
                .filter(|h| {
                    !view
                        .units
                        .iter()
                        .any(|x| x.pos == *h && x.owner == view.me && x.id != u.id)
                })
                .min_by_key(|h| (h.distance(u.pos), h.q, h.r));
            if let Some(target) = flank {
                if target == u.pos {
                    Order::SkipUnit { unit: u.id }
                } else {
                    step_toward(target, false)
                }
            } else {
                Order::SkipUnit { unit: u.id }
            }
        }
        6 => {
            if let Some(safe) = u
                .pos
                .neighbors()
                .into_iter()
                .filter(|h| passable(view, *h))
                .max_by_key(|h| {
                    (
                        h.distance(city_pos),
                        std::cmp::Reverse(h.q),
                        std::cmp::Reverse(h.r),
                    )
                })
            {
                Order::MoveUnit {
                    unit: u.id,
                    to: safe,
                }
            } else {
                Order::SkipUnit { unit: u.id }
            }
        }
        7 => {
            if u.ranged > 0 {
                if let Some(e) = enemies
                    .iter()
                    .filter(|e| u.pos.distance(e.pos) <= u.range && clear(u.pos, e.pos))
                    .min_by_key(|e| (e.hp, e.id))
                {
                    return Order::RangedAttack {
                        unit: u.id,
                        target: e.pos,
                    };
                }
                if u.pos.distance(city_pos) <= u.range && clear(u.pos, city_pos) {
                    return Order::RangedAttack {
                        unit: u.id,
                        target: city_pos,
                    };
                }
                if let Some(ring2) = city_pos
                    .ring(2)
                    .into_iter()
                    .filter(|h| passable(view, *h) && clear(*h, city_pos))
                    .min_by_key(|h| (h.distance(u.pos), h.q, h.r))
                {
                    return step_toward(ring2, true);
                }
            }
            Order::SkipUnit { unit: u.id }
        }
        8 => {
            if u.ranged > 0 {
                if u.pos.distance(city_pos) <= u.range && clear(u.pos, city_pos) {
                    return Order::RangedAttack {
                        unit: u.id,
                        target: city_pos,
                    };
                }
                if let Some(ring2) = city_pos
                    .ring(2)
                    .into_iter()
                    .filter(|h| passable(view, *h) && clear(*h, city_pos))
                    .min_by_key(|h| (h.distance(u.pos), h.q, h.r))
                {
                    return step_toward(ring2, true);
                }
            }
            Order::SkipUnit { unit: u.id }
        }
        9 => {
            let good_odds = forecast_attack_mode(view, u.id, city_pos, AttackMode::Melee)
                .is_some_and(|f| f.win_chance >= 50);
            if u.ranged == 0 && u.pos.distance(city_pos) == 1 && (good_odds || city_hp <= 40) {
                Order::MoveUnit {
                    unit: u.id,
                    to: city_pos,
                }
            } else if u.pos.distance(city_pos) > 1 {
                step_toward(city_pos, true)
            } else {
                Order::SkipUnit { unit: u.id }
            }
        }
        10 => step_toward(city_pos, true),
        11 => {
            let best = enemies
                .iter()
                .filter_map(|e| {
                    let mode = if u.ranged > 0
                        && u.pos.distance(e.pos) <= u.range
                        && clear(u.pos, e.pos)
                    {
                        AttackMode::Ranged
                    } else if u.ranged == 0 && u.pos.distance(e.pos) == 1 {
                        AttackMode::Melee
                    } else {
                        return None;
                    };
                    let f = forecast_attack_mode(view, u.id, e.pos, mode)?;
                    Some((f.win_chance, std::cmp::Reverse(e.hp), e.pos, mode))
                })
                .max_by_key(|t| (t.0, t.1));
            match best {
                Some((_, _, pos, AttackMode::Ranged)) => Order::RangedAttack {
                    unit: u.id,
                    target: pos,
                },
                Some((_, _, pos, AttackMode::Melee)) => Order::MoveUnit {
                    unit: u.id,
                    to: pos,
                },
                None => Order::SkipUnit { unit: u.id },
            }
        }
        _ => Order::SkipUnit { unit: u.id },
    }
}

/// Attack-only neural tactical refinement for active enemy-city sieges (`--search nt`).
///
/// Leaves all non-siege orders (economy, settling, defense, scouting, diplomacy) untouched.
pub fn refine_attack_orders(view: &PlayerView, mut orders: Vec<Order>) -> Vec<Order> {
    if !(w::TRAINED_RULES_VERSION..=w::VERIFIED_RULES_VERSION).contains(&RULES_VERSION) {
        return orders;
    }

    let me = view.me;
    let own_city_positions: BTreeSet<Hex> = view
        .cities
        .iter()
        .filter(|c| c.owner == me)
        .map(|c| c.pos)
        .collect();

    // Find enemy cities at War with >= 2 non-Scout friendly land military units within 3 hexes.
    let mut target_cities: Vec<_> = view
        .cities
        .iter()
        .filter(|c| c.owner != me && !c.owner.is_barbarian() && view.at_war(me, c.owner))
        .filter_map(|c| {
            let near = view
                .units
                .iter()
                .filter(|u| {
                    u.owner == me
                        && u.military
                        && u.kind != UnitKind::Scout
                        && !data::is_aircraft(u.kind)
                        && !own_city_positions.contains(&u.pos)
                        && u.pos.distance(c.pos) <= 3
                })
                .count();
            (near >= 2).then_some((std::cmp::Reverse(near), c.hp, c.id, c))
        })
        .collect();
    target_cities.sort_by_key(|t| (t.0, t.1, t.2));

    let mut assigned_units: BTreeSet<UnitId> = BTreeSet::new();
    let mut new_orders: Vec<Order> = Vec::new();

    for (_, _, _, target_city) in target_cities {
        let city_pos = target_city.pos;
        let (cx, cy) = city_pos.to_offset();

        let mut own_units: Vec<&UnitView> = view
            .units
            .iter()
            .filter(|u| {
                u.owner == me
                    && u.military
                    && u.kind != UnitKind::Scout
                    && !data::is_aircraft(u.kind)
                    && !own_city_positions.contains(&u.pos)
                    && !assigned_units.contains(&u.id)
                    && u.pos.distance(city_pos) <= 3
            })
            .collect();
        if own_units.len() < 2 {
            continue;
        }
        own_units.sort_by_key(|u| (u.pos.distance(city_pos), u.id));

        let mut enemy_units: Vec<&UnitView> = view
            .units
            .iter()
            .filter(|u| {
                u.owner != me
                    && view.at_war(me, u.owner)
                    && u.military
                    && u.pos.distance(city_pos) <= 6
            })
            .collect();
        enemy_units.sort_by_key(|u| (u.pos.distance(city_pos), u.id));

        let near_allies_q16 = q_div(
            own_units
                .iter()
                .filter(|u| u.pos.distance(city_pos) <= 2)
                .count() as i32,
            own_units.len().max(1) as i32,
        );
        let city_low_hp = target_city.hp <= 50;

        let mut ents: Vec<[i32; FEAT_DIM]> = Vec::with_capacity(MAX_ENTITIES);
        let mut mask: Vec<u8> = Vec::with_capacity(MAX_ENTITIES);

        // Slot 0: target enemy city
        let city_tdef = view
            .tile(city_pos)
            .and_then(|t| t.terrain)
            .map_or(0, |ter| ter.defense_bonus());
        ents.push([
            0,
            ONE,
            ONE,
            0,
            0,
            0,
            q_div(target_city.hp, 200),
            if city_low_hp { ONE } else { 0 },
            ONE / 2,
            ONE / 2,
            q_div(2, 3),
            0,
            0,
            0,
            if target_city.walls_level > 0 { ONE } else { 0 },
            if target_city.walls_max_hp > 0 {
                q_div(target_city.walls_hp, target_city.walls_max_hp)
            } else {
                0
            },
            q_div(city_tdef, 6),
            0,
            0,
            0,
            0,
            0,
            0,
            0,
        ]);
        mask.push(1);

        let mut own_slots: Vec<(usize, &UnitView, [u8; NUM_ACTIONS])> = Vec::new();
        for u in own_units.iter().take(MAX_OWN) {
            if ents.len() >= MAX_ENTITIES {
                break;
            }
            let s_idx = ents.len();
            ents.push(encode_unit_q16(
                view,
                u,
                true,
                city_pos,
                cx,
                cy,
                city_low_hp,
                near_allies_q16,
                &enemy_units,
            ));
            mask.push(1);
            let mut amask = [1u8; NUM_ACTIONS];
            if enemy_units.is_empty() {
                amask[2] = 0;
                amask[3] = 0;
                amask[11] = 0;
            } else if !enemy_units.iter().any(|e| e.ranged > 0) {
                amask[3] = 0;
            }
            if u.ranged == 0 {
                amask[7] = 0;
                amask[8] = 0;
            }
            own_slots.push((s_idx, *u, amask));
        }

        for e in &enemy_units {
            if ents.len() >= MAX_ENTITIES {
                break;
            }
            ents.push(encode_unit_q16(
                view,
                e,
                false,
                city_pos,
                cx,
                cy,
                city_low_hp,
                near_allies_q16,
                &enemy_units,
            ));
            mask.push(1);
        }

        for (s_idx, u, amask) in own_slots {
            let logits = forward_q16(&ents, &mask, s_idx, &amask);
            let best_action = (0..NUM_ACTIONS)
                .max_by_key(|&a| (logits[a], std::cmp::Reverse(a)))
                .unwrap_or(0) as u8;
            // Hand back to Hard AI on passive/retreat actions (0=skip, 4=hold, 6=retreat)
            // so armies never freeze indefinitely outside an unwinnable siege in full games.
            if matches!(best_action, 0 | 4 | 6) {
                continue;
            }
            let decoded =
                decode_action(view, city_pos, target_city.hp, u, best_action, &enemy_units);
            if matches!(decoded, Order::SkipUnit { .. }) {
                continue;
            }
            assigned_units.insert(u.id);
            new_orders.push(decoded);
        }
    }

    if !assigned_units.is_empty() {
        orders.retain(|o| !touches_unit(o, &assigned_units));
        orders.extend(new_orders);
    }
    orders
}

#[allow(clippy::too_many_arguments)]
fn encode_unit_q16(
    view: &PlayerView,
    u: &UnitView,
    is_mine: bool,
    city_pos: Hex,
    cx: i32,
    cy: i32,
    city_low_hp: bool,
    near_allies_q16: i32,
    enemy_units: &[&UnitView],
) -> [i32; FEAT_DIM] {
    let (ux, uy) = u.pos.to_offset();
    let fac = view.faction_of(u.owner);
    let stats = data::unit_stats_for(fac, u.kind);
    let tdef = view
        .tile(u.pos)
        .and_then(|t| t.terrain)
        .map_or(0, |ter| ter.defense_bonus());
    let dist = u.pos.distance(city_pos);

    let (city_win, enemy_win, city_dmg) = if is_mine {
        let cw = forecast_attack_mode(view, u.id, city_pos, AttackMode::Melee)
            .map_or(0, |f| q_div(f.win_chance as i32, 100));
        let cd = forecast_attack_mode(
            view,
            u.id,
            city_pos,
            if u.ranged > 0 {
                AttackMode::Ranged
            } else {
                AttackMode::Melee
            },
        )
        .map_or(0, |f| q_div(f.expected_damage_to_defender, 100));
        let ew = enemy_units
            .iter()
            .filter_map(|e| {
                let mode = if u.ranged > 0 && u.pos.distance(e.pos) <= u.range {
                    AttackMode::Ranged
                } else if u.pos.distance(e.pos) == 1 {
                    AttackMode::Melee
                } else {
                    return None;
                };
                forecast_attack_mode(view, u.id, e.pos, mode)
                    .map(|f| q_div(f.win_chance as i32, 100))
            })
            .max()
            .unwrap_or(0);
        (cw, ew, cd)
    } else {
        (0, 0, 0)
    };

    [
        if is_mine { ONE } else { 0 },
        if is_mine { 0 } else { ONE },
        0,
        q_div(ux - cx, 6),
        q_div(uy - cy, 6),
        q_div(dist, 6),
        q_div(u.hp, 100),
        if city_low_hp { ONE } else { 0 },
        q_div(u.strength, 60),
        q_div(u.ranged, 60),
        q_div(u.range, 3),
        q_div(stats.moves, 4),
        if stats.moves >= 3 { ONE } else { 0 },
        if u.siege { ONE } else { 0 },
        0,
        0,
        q_div(tdef, 6),
        if dist <= 2 { ONE } else { 0 },
        q_div(u.fortify, FORTIFY_MAX),
        q_div(stats.cost, 200),
        city_win,
        enemy_win,
        city_dmg,
        near_allies_q16,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn golden_vectors_match_python_q16_bit_for_bit() {
        assert!((w::TRAINED_RULES_VERSION..=w::VERIFIED_RULES_VERSION).contains(&RULES_VERSION));
        assert_eq!(
            w::WEIGHTS_SHA256,
            "28fa6ff8f1d5516dc73540cd143d2133f83810d7b87e52ddc3858881181919fe"
        );
        for (i, case) in w::GOLDEN_CASES.iter().enumerate() {
            let got = forward_q16(case.ents, case.mask, case.own_slot, &case.amask);
            assert_eq!(
                got, case.expected_logits,
                "golden case {i} diverged from Python Q16 reference"
            );
        }
    }

    #[test]
    fn nt_flag_is_default_off_and_parses() {
        assert!(!crate::search::SearchConfig::default().neural_tactics);
        assert!(!crate::search::SearchConfig::experimental_tactics().neural_tactics);
        assert!(!crate::search::SearchConfig::experimental_full().neural_tactics);
        let cfg = crate::search::SearchConfig::parse("k=0,nt").expect("parse nt");
        assert!(cfg.neural_tactics);
        assert!(cfg.label().contains("-nt"));
    }
}
