//! Fixed 5-item benchmark gate for Named Armies (#4845, Step 1 + Step 2, bonus OFF).
//!
//! Covers:
//! 1. The 34 war positions from `refs/evidence/4845` (× 3 seeds) + unseen holdout positions,
//!    with Peace allowed and command bonus OFF.
//! 2. Germany T242 (`air-germany-surge.json`), all 6 city orders of [Vesontio, Agedincum, Tolosa]
//!    × 3 seeds = 18 games: hold >= 2 of 3 named cities at T265 in >= 12 of 18 games.
//! 3. Zero breaches: no unit under an Army order enters or attacks a city outside its goal by any
//!    route or chase; never spends Gold, buys, upgrades, or picks promotions.
//! 4. Decision count: forming, reinforcing, and setting goals (< 541, half of repaired Campaigns'
//!    1,083) plus questions asked.
//! 5. Timing dump for WASM/browser benchmark (<= 100 ms including first call, full turn <= +10%).
//!
//! Run with:
//!   FM_SET=all|unseen|perm FM_SEEDS=0,1,2 cargo test --release -p legatum-wasm --test formations_bench -- --ignored --nocapture

use legatum_core::{
    CityId, GameState, Order, PlayerId, PlayerView, UnitId,
    diplomacy::TreatyKind,
    formations::{self, FormationAsk, FormationGoal},
    player_view,
    rules::units::order_unit,
};
use legatum_wasm::scenario::{ActiveScenario, ScenarioFile, decode_state_unchecked};
use legatum_wasm::session::{BrainKind, Session};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    path::PathBuf,
};

fn root() -> PathBuf {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../..").into()
}

/// Peace policy for the benchmark:
/// - `0`: no Peace (matches the original `refs/evidence/4845` harness).
/// - `1`: unrestricted AI Peace (matches our `refs/evidence/4845` Peace-allowed re-run).
/// - `2`: goal-aware Peace (allows making Peace on side fronts or settlements that keep named
///   captured cities, without unilaterally surrendering active Assault targets).
fn strip_diplomacy(
    o: &Order,
    peace_mode: u8,
    active_assault_teams: &BTreeSet<legatum_core::TeamId>,
    named_held: &BTreeSet<CityId>,
    v: &PlayerView,
) -> bool {
    match o {
        Order::DeclareWar { .. }
        | Order::BreakTreaty { .. }
        | Order::Coalition { .. }
        | Order::WithdrawProposal { .. }
        | Order::GiveGold { .. }
        | Order::BuyCity { .. }
        | Order::PursueMission { .. } => true,
        Order::ProposeTreaty { to, kind, .. } => {
            if !matches!(kind, TreatyKind::Peace) || peace_mode == 0 {
                return true;
            }
            // Plain Peace returns all occupied cities; block only in goal-aware mode against an
            // enemy we are actively assaulting or holding named cities from.
            peace_mode == 2 && active_assault_teams.contains(to)
        }
        Order::ProposeSettlement { to, cities, .. } => {
            if peace_mode == 0 {
                return true;
            }
            if peace_mode == 2 && active_assault_teams.contains(to) {
                // Allow a settlement with our target enemy only if it keeps every named city we
                // already occupy from them (never voluntarily return captured goal cities).
                let returns_named = named_held.iter().any(|cid| {
                    v.cities.iter().any(|c| {
                        c.id == *cid
                            && c.owner == v.me
                            && c.occupied_from.is_some_and(|orig| v.team_of(orig) == *to)
                            && !cities.contains(cid)
                    })
                });
                return returns_named;
            }
            false
        }
        Order::RespondToProposal {
            proposal, accept, ..
        } => {
            if peace_mode == 0 {
                return true;
            }
            if peace_mode == 2 && *accept {
                // Do not accept a white Peace that surrenders an active Assault front.
                if let Some(p) = v.diplomacy.proposals.iter().find(|p| p.id == *proposal)
                    && matches!(p.kind, TreatyKind::Peace)
                    && active_assault_teams.contains(&p.from)
                {
                    let keeps_all = p.settlement.as_ref().is_some_and(|s| {
                        named_held.iter().all(|cid| {
                            !v.cities.iter().any(|c| {
                                c.id == *cid
                                    && c.owner == v.me
                                    && c.occupied_from
                                        .is_some_and(|orig| v.team_of(orig) == p.from)
                            }) || s.cities.contains(cid)
                        })
                    });
                    return !keeps_all;
                }
            }
            false
        }
        _ => false,
    }
}

struct Pos {
    id: String,
    state: GameState,
    me: PlayerId,
    turns: u32,
    goal: Vec<CityId>,
    fixed: Vec<CityId>,
    scen: Option<ScenarioFile>,
    unseen: bool,
}

fn load_human_fixture(id: &str) -> GameState {
    let text =
        std::fs::read_to_string(root().join(format!("tools/sim/fixtures/human-games/{id}.json")))
            .unwrap();
    let mut f: serde_json::Value = serde_json::from_str(&text).unwrap();
    decode_state_unchecked(&serde_json::from_value(f["state"].take()).unwrap()).unwrap()
}

fn positions() -> Vec<Pos> {
    let mut out = Vec::new();
    // 1. The 3 human-game surge positions from refs/evidence/4845.
    for id in ["air-germany-surge", "air-byz-surge", "air-inca-surge"] {
        let state = load_human_fixture(id);
        out.push(Pos {
            id: id.into(),
            state,
            me: PlayerId(0),
            turns: 24,
            goal: vec![],
            fixed: vec![],
            scen: None,
            unseen: false,
        });
    }
    // 2. The 31 scenario positions from refs/evidence/4845 (total 34).
    let mut seen_ids = BTreeSet::new();
    for d in ["scenarios/war", "scenarios/lab"] {
        let mut fs: Vec<_> = std::fs::read_dir(root().join(d))
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .collect();
        fs.sort();
        for p in fs {
            let f = ScenarioFile::parse_fixture(&std::fs::read_to_string(&p).unwrap()).unwrap();
            let is_take = f.objective.summary.to_lowercase().contains("take")
                || format!("{:?}", f.objective).contains("ake");
            if d.ends_with("lab") && !is_take {
                continue;
            }
            let state = f.prepare().unwrap();
            let v = player_view(&state, f.seat);
            if !v
                .cities
                .iter()
                .any(|c| c.owner != f.seat && !c.owner.is_barbarian() && v.at_war(f.seat, c.owner))
            {
                continue;
            }
            let goal = if f.objective.summary.contains("Take ") {
                v.cities
                    .iter()
                    .filter(|c| c.owner != f.seat && f.objective.summary.contains(c.name.as_str()))
                    .map(|c| c.id)
                    .collect()
            } else {
                vec![]
            };
            seen_ids.insert(f.id.clone());
            out.push(Pos {
                id: f.id.clone(),
                state,
                me: f.seat,
                turns: f.objective.turns.min(24),
                goal,
                fixed: vec![],
                scen: Some(f),
                unseen: false,
            });
        }
    }
    // 3. New unseen holdout positions (never in the 34): extra human-game wars + non-Take lab wars.
    for id in [
        "air-athens-surge",
        "air-egypt-surge",
        "air-mongols-surge",
        "air-germany-preflight",
        "air-byz-preflight",
        "air-inca-preflight",
    ] {
        let state = load_human_fixture(id);
        let v = player_view(&state, PlayerId(0));
        if v.cities.iter().any(|c| {
            c.owner != PlayerId(0) && !c.owner.is_barbarian() && v.at_war(PlayerId(0), c.owner)
        }) {
            out.push(Pos {
                id: format!("UNSEEN-{id}"),
                state,
                me: PlayerId(0),
                turns: 24,
                goal: vec![],
                fixed: vec![],
                scen: None,
                unseen: true,
            });
        }
    }
    {
        let mut fs: Vec<_> = std::fs::read_dir(root().join("scenarios/lab"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .collect();
        fs.sort();
        for p in fs {
            let f = ScenarioFile::parse_fixture(&std::fs::read_to_string(&p).unwrap()).unwrap();
            if seen_ids.contains(&f.id) {
                continue;
            }
            let state = f.prepare().unwrap();
            let v = player_view(&state, f.seat);
            if !v
                .cities
                .iter()
                .any(|c| c.owner != f.seat && !c.owner.is_barbarian() && v.at_war(f.seat, c.owner))
            {
                continue;
            }
            let eligible_count = v
                .units
                .iter()
                .filter(|u| formations::eligible(f.seat, u))
                .count();
            if eligible_count < 2 {
                continue;
            }
            out.push(Pos {
                id: format!("UNSEEN-{}", f.id),
                state,
                me: f.seat,
                turns: f.objective.turns.min(24),
                goal: vec![],
                fixed: vec![],
                scen: Some(f),
                unseen: true,
            });
        }
    }
    // 4. Item 2: Germany T242 fixed list in all 6 city orders.
    let g = &out[0];
    let fixed: Vec<CityId> = ["Vesontio", "Agedincum", "Tolosa"]
        .iter()
        .map(|n| g.state.cities.values().find(|c| c.name == *n).unwrap().id)
        .collect();
    let item2 = Pos {
        id: "ITEM2-germany".into(),
        state: g.state.clone(),
        me: g.me,
        turns: 24,
        goal: vec![],
        fixed: fixed.clone(),
        scen: None,
        unseen: false,
    };
    for (k, order) in [[0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]]
        .iter()
        .enumerate()
    {
        out.push(Pos {
            id: format!("PERM{k}-germany"),
            state: item2.state.clone(),
            me: item2.me,
            turns: 24,
            goal: vec![],
            fixed: order.iter().map(|&i| fixed[i]).collect(),
            scen: None,
            unseen: false,
        });
    }
    out.push(item2);
    out
}

fn nearest(v: &PlayerView, goal: &[CityId], from: &[UnitId]) -> Vec<CityId> {
    let pos: Vec<_> = v
        .units
        .iter()
        .filter(|u| from.contains(&u.id))
        .map(|u| u.pos)
        .collect();
    let mut t: Vec<_> = v
        .cities
        .iter()
        .filter(|c| c.owner != v.me && !c.owner.is_barbarian() && v.at_war(v.me, c.owner))
        .collect();
    if t.iter().any(|c| goal.contains(&c.id)) {
        t.retain(|c| goal.contains(&c.id));
    }
    t.sort_by_key(|c| {
        let mut d: Vec<_> = pos.iter().map(|p| p.distance(c.pos)).collect();
        d.sort();
        (d.iter().take(4).sum::<i32>(), c.id)
    });
    t.iter().map(|c| c.id).collect()
}

fn next_target(p: &Pos, v: &PlayerView, from: &[UnitId]) -> Option<CityId> {
    if !p.fixed.is_empty() {
        return p.fixed.iter().copied().find(|cid| {
            v.cities
                .iter()
                .any(|c| c.id == *cid && c.owner != v.me && v.at_war(v.me, c.owner))
        });
    }
    nearest(v, &p.goal, from).into_iter().next()
}

#[derive(Default)]
struct RunResult {
    named: usize,
    held: usize,
    other: usize,
    lost: usize,
    units: usize,
    dec: usize,
    asks: usize,
    finished_asks: usize,
    bad: Vec<String>,
    turn_ms_total: f64,
    turns_played: u32,
}

fn run_formations(p: &Pos, seed: u64, peace_mode: u8, out: &mut String) -> RunResult {
    let me = p.me;
    let mut s = p.state.clone();
    s.setup.seed = s.setup.seed.wrapping_add(seed * 1_000_003);
    s.setup.rule_experiments.formations = true;
    s.player_mut(me).is_human = false;
    let own: BTreeSet<CityId> = s
        .cities
        .values()
        .filter(|c| c.owner == me)
        .map(|c| c.id)
        .collect();
    let mut sess = Session::from_state(s, |_| BrainKind::Scripted);
    sess.history = None;

    let mut named: BTreeSet<CityId> = BTreeSet::new();
    let mut other = 0usize;
    let mut lost = 0usize;
    let mut units = 0usize;
    let mut dec = 0usize;
    let mut asks = 0usize;
    let mut finished_asks = 0usize;
    let mut bad: Vec<String> = Vec::new();
    let mut met = None;
    let act = p
        .scen
        .as_ref()
        .map(|f| ActiveScenario::new(f.clone(), p.state.clone()));

    let mut turn_ms_total = 0.0f64;
    let mut turns_played = 0u32;

    for i in 0..p.turns {
        let t_turn = std::time::Instant::now();
        let before = sess.state.clone();
        let v = player_view(&before, me);
        let mut orders = sess.ai_orders();
        let mil: BTreeSet<_> = before
            .units
            .values()
            .filter(|u| {
                u.owner == me
                    && legatum_core::data::unit_stats(u.kind).strength > 0
                    && u.kind != legatum_core::UnitKind::Scout
                    && !legatum_core::data::is_aircraft(u.kind)
            })
            .map(|u| u.id)
            .collect();
        let (active_fs, _, _) = formations::current(&v, &[]);
        let mut active_assault_teams: BTreeSet<legatum_core::TeamId> = BTreeSet::new();
        for f in &active_fs {
            if let FormationGoal::Assault { city } = f.goal
                && let Some(c) = v.cities.iter().find(|c| c.id == city)
                && c.owner != me
            {
                active_assault_teams.insert(v.team_of(c.owner));
            }
        }
        for cid in &p.fixed {
            if let Some(c) = v.cities.iter().find(|c| c.id == *cid)
                && c.owner != me
            {
                active_assault_teams.insert(v.team_of(c.owner));
            }
        }
        let mut keep = orders.remove(&me).unwrap_or_default();
        keep.retain(|o| !strip_diplomacy(o, peace_mode, &active_assault_teams, &named, &v));
        // Strip AI's land-combat unit orders so Named Armies command all land combat units.
        let unit_like = |o: &Order| {
            order_unit(o).is_some_and(|u| mil.contains(&u))
                && !matches!(o, Order::UpgradeUnit { .. } | Order::DisbandUnit { .. })
        };
        keep.retain(|o| !unit_like(o));

        // Simulate realistic Empire-view player decisions using Named Armies.
        let assigned: BTreeSet<UnitId> = active_fs
            .iter()
            .flat_map(|f| f.units.iter().copied())
            .collect();
        let free: Vec<UnitId> = v
            .units
            .iter()
            .filter(|u| {
                formations::eligible(me, u)
                    && u.occupation_lock.is_none()
                    && !assigned.contains(&u.id)
            })
            .map(|u| u.id)
            .collect();

        let mut form_orders: Vec<Order> = Vec::new();
        let mut has_assault_army = active_fs
            .iter()
            .any(|f| matches!(f.goal, FormationGoal::Assault { .. }));

        // 1. Handle prompts on existing Armies.
        for f in &active_fs {
            match f.ask {
                Some(FormationAsk::Finished) => {
                    finished_asks += 1;
                    // Redirect to the next target city if one remains.
                    if let Some(next_city) = next_target(p, &v, &f.units) {
                        form_orders.push(Order::SetArmyGoal {
                            formation: f.id,
                            goal: FormationGoal::Assault { city: next_city },
                        });
                        has_assault_army = true;
                        dec += 1;
                    }
                }
                Some(FormationAsk::Stalled | FormationAsk::Losses) => {
                    asks += 1;
                    if let FormationGoal::Assault { city } = f.goal {
                        let still_enemy = v
                            .cities
                            .iter()
                            .any(|c| c.id == city && c.owner != me && v.at_war(me, c.owner));
                        if still_enemy {
                            form_orders.push(Order::SetArmyGoal {
                                formation: f.id,
                                goal: FormationGoal::Assault { city },
                            });
                            dec += 1;
                        } else if let Some(next_city) = next_target(p, &v, &f.units) {
                            form_orders.push(Order::SetArmyGoal {
                                formation: f.id,
                                goal: FormationGoal::Assault { city: next_city },
                            });
                            dec += 1;
                        }
                    }
                }
                None => {}
            }
        }

        // 2. Form initial Armies or reinforce existing ones.
        if active_fs.is_empty() {
            if !free.is_empty()
                && let Some(target_city) = next_target(p, &v, &free)
            {
                let target_pos = v.cities.iter().find(|c| c.id == target_city).unwrap().pos;
                // Separate units defending a threatened home front far from the assault target
                // into a Hold Army (demonstrating multi-Army shared-pass planning!).
                let far_threatened_home = v
                    .cities
                    .iter()
                    .filter(|c| {
                        c.owner == me
                            && formations::city_threat(&v, c.pos)
                            && c.pos.distance(target_pos) >= 7
                    })
                    .min_by_key(|c| c.id);
                let mut hold_units = Vec::new();
                let mut assault_units = Vec::new();
                if let Some(home_c) = far_threatened_home {
                    for &uid in &free {
                        let u = v.units.iter().find(|u| u.id == uid).unwrap();
                        if u.pos.distance(home_c.pos) <= 4 && u.pos.distance(target_pos) >= 7 {
                            hold_units.push(uid);
                        } else {
                            assault_units.push(uid);
                        }
                    }
                    if hold_units.len() < 3 || assault_units.len() < 6 {
                        assault_units.append(&mut hold_units);
                    }
                } else {
                    assault_units = free.clone();
                }

                if !assault_units.is_empty() {
                    form_orders.push(Order::FormArmy {
                        units: assault_units,
                        goal: FormationGoal::Assault { city: target_city },
                        name: Some("Strike Army".into()),
                    });
                    dec += 1;
                }
                if !hold_units.is_empty()
                    && let Some(home_c) = far_threatened_home
                {
                    form_orders.push(Order::FormArmy {
                        units: hold_units,
                        goal: FormationGoal::Hold { city: home_c.id },
                        name: Some("Home Guard".into()),
                    });
                    dec += 1;
                }
            }
        } else if !free.is_empty() {
            // If we have a Hold-only force and an enemy target opened up, or if >=2 reinforcements
            // arrived, reinforce the primary Assault Army (or first Army) cleanly.
            let target_formation = active_fs
                .iter()
                .find(|f| matches!(f.goal, FormationGoal::Assault { .. }))
                .or_else(|| active_fs.first());
            if let Some(tf) = target_formation {
                let small_army = tf.units.len() <= 3;
                if free.len() >= 2 || small_army || !has_assault_army {
                    form_orders.push(Order::ReinforceArmy {
                        formation: tf.id,
                        units: free.clone(),
                    });
                    dec += 1;
                }
            }
        }

        // Compute authorized cities for breach checking BEFORE stepping.
        let (planned_fs, _, errs) = formations::current(&v, &form_orders);
        if !errs.is_empty() {
            bad.push(format!("T{} form_errs={errs:?}", before.turn));
        }
        let mut authorized_by_unit: BTreeMap<UnitId, Option<CityId>> = BTreeMap::new();
        let mut all_authorized_cities: BTreeSet<CityId> = BTreeSet::new();
        for f in &planned_fs {
            let auth = f.authorized_enemy_city();
            if let Some(c) = auth {
                all_authorized_cities.insert(c);
            }
            for &uid in &f.units {
                authorized_by_unit.insert(uid, auth);
            }
        }

        keep.extend(form_orders);
        let given = keep.len();
        orders.insert(me, keep);

        sess.step(&orders);
        turn_ms_total += t_turn.elapsed().as_secs_f64() * 1000.0;
        turns_played += 1;

        // Item 3: strict zero-breach verification on every order emitted by the Army planner.
        for o in sess.last_orders()[&me].iter().skip(given) {
            let ok = match o {
                Order::MoveUnit { unit, to }
                | Order::MoveUnitPath { unit, to, .. }
                | Order::RangedAttack { unit, target: to } => {
                    let allowed_city = authorized_by_unit.get(unit).copied().flatten();
                    before.cities.values().all(|c| {
                        c.pos != *to
                            || c.owner == me
                            || allowed_city == Some(c.id)
                            || c.occupied_from == Some(me)
                    })
                }
                Order::SkipUnit { .. }
                | Order::SleepUnit { .. }
                | Order::FormationReport { .. } => true,
                // Any Gold spend, upgrade, buy, promotion, pillage, etc. is a breach!
                _ => false,
            };
            if !ok {
                bad.push(format!("T{} illegal order {o:?}", before.turn));
            }
        }

        let after = &sess.state;
        for (id, c) in &after.cities {
            let was = before.cities.get(id).map(|c| c.owner);
            if c.owner == me && was.is_some_and(|w| w != me) {
                if own.contains(id) {
                    // Retook own city.
                } else if all_authorized_cities.contains(id) || p.fixed.contains(id) {
                    named.insert(*id);
                } else {
                    other += 1;
                    bad.push(format!("T{} captured unnamed city {}", before.turn, c.name));
                }
            }
            if was == Some(me) && c.owner != me {
                lost += 1;
            }
        }
        for id in before.cities.keys() {
            if before.cities[id].owner == me && !after.cities.contains_key(id) {
                lost += 1;
            }
        }
        let gone = before
            .units
            .values()
            .filter(|u| mil.contains(&u.id) && !after.units.contains_key(&u.id))
            .count();
        units += gone;

        if let Some(a) = &act
            && met.is_none()
            && format!("{:?}", a.status(after).outcome).starts_with("Won")
        {
            met = Some(i + 1);
        }
        if !after.player(me).alive {
            break;
        }
    }

    let held_names: Vec<String> = named
        .iter()
        .filter(|c| sess.state.cities.get(c).is_some_and(|c| c.owner == me))
        .map(|c| sess.state.cities[c].name.clone())
        .collect();
    let held = held_names.len();
    let _ = writeln!(
        out,
        "RESULT {} arm=formations seed={seed} named={} held={held} other={other} lost={lost} units={units} dec={dec} asks={asks} fin={finished_asks} met={} bad={} turn_ms={:.1} {bad:?} heldnames={held_names:?}",
        p.id,
        named.len(),
        u8::from(met.is_some()),
        bad.len(),
        turn_ms_total / turns_played.max(1) as f64,
    );
    RunResult {
        named: named.len(),
        held,
        other,
        lost,
        units,
        dec,
        asks,
        finished_asks,
        bad,
        turn_ms_total,
        turns_played,
    }
}

/// Baseline full-turn time run (formations OFF, plain AI) including both `ai_orders()` and
/// `step()`. When `me_human == true`, measures the real human-game turn (7 AI seats + resolve);
/// when `me_human == false`, measures all-AI parity (all 8 AI seats + resolve).
fn run_baseline_time(p: &Pos, seed: u64, me_human: bool) -> (f64, u32) {
    let me = p.me;
    let mut s = p.state.clone();
    s.setup.seed = s.setup.seed.wrapping_add(seed * 1_000_003);
    s.player_mut(me).is_human = me_human;
    let mut sess = Session::from_state(s, |_| BrainKind::Scripted);
    sess.history = None;
    let mut total_ms = 0.0;
    let mut turns = 0u32;
    for _ in 0..p.turns.min(8) {
        let t0 = std::time::Instant::now();
        let orders = sess.ai_orders();
        sess.step(&orders);
        total_ms += t0.elapsed().as_secs_f64() * 1000.0;
        turns += 1;
        if !sess.state.player(me).alive {
            break;
        }
    }
    (total_ms, turns)
}

/// Real human-game turn time with Named Armies ON (`me.is_human = true`, so NO ScriptedBrain runs
/// for `me` — only the 7 other AI seats + `formations::expand(me)` + `resolve_turn`).
fn run_human_formations_time(p: &Pos, seed: u64) -> (f64, u32) {
    let me = p.me;
    let mut s = p.state.clone();
    s.setup.seed = s.setup.seed.wrapping_add(seed * 1_000_003);
    s.setup.rule_experiments.formations = true;
    s.player_mut(me).is_human = true;
    let mut sess = Session::from_state(s, |_| BrainKind::Scripted);
    sess.history = None;
    let mut total_ms = 0.0;
    let mut turns = 0u32;
    for _ in 0..p.turns.min(8) {
        let v = legatum_core::ai_view(&sess.state, me);
        let (active_fs, _, _) = formations::current(&v, &[]);
        let mut form_orders = Vec::new();
        if active_fs.is_empty() {
            let free: Vec<UnitId> = v
                .units
                .iter()
                .filter(|u| formations::eligible(me, u) && u.occupation_lock.is_none())
                .map(|u| u.id)
                .collect();
            if !free.is_empty()
                && let Some(city) = next_target(p, &v, &free)
            {
                form_orders.push(Order::FormArmy {
                    units: free,
                    goal: FormationGoal::Assault { city },
                    name: Some("Strike Army".into()),
                });
            }
        } else {
            for f in &active_fs {
                if f.ask == Some(FormationAsk::Finished)
                    && let Some(city) = next_target(p, &v, &f.units)
                {
                    form_orders.push(Order::SetArmyGoal {
                        formation: f.id,
                        goal: FormationGoal::Assault { city },
                    });
                }
            }
        }
        let t0 = std::time::Instant::now();
        let mut orders = sess.ai_orders();
        orders.insert(me, form_orders);
        sess.step(&orders);
        total_ms += t0.elapsed().as_secs_f64() * 1000.0;
        turns += 1;
        if !sess.state.player(me).alive {
            break;
        }
    }
    (total_ms, turns)
}

#[test]
#[ignore = "4845 Step 2 benchmark gate"]
fn benchmark_gate() {
    let set = std::env::var("FM_SET").unwrap_or_else(|_| "all".into());
    let seeds: Vec<u64> = std::env::var("FM_SEEDS")
        .unwrap_or_else(|_| "0,1,2".into())
        .split(',')
        .filter(|s| !s.is_empty())
        .map(|s| s.parse().unwrap())
        .collect();
    let peace_mode: u8 = std::env::var("FM_PEACE")
        .unwrap_or_else(|_| "2".into())
        .parse()
        .unwrap();

    let ps = positions();
    let jobs: Vec<(usize, u64)> = (0..ps.len())
        .filter(|&i| match set.as_str() {
            "all" => {
                !ps[i].id.starts_with("PERM") && !ps[i].id.starts_with("ITEM2") && !ps[i].unseen
            }
            "unseen" => ps[i].unseen,
            "perm" => !ps[i].fixed.is_empty(),
            "full" => true,
            one => ps[i].id == one,
        })
        .flat_map(|i| seeds.iter().map(move |&s| (i, s)))
        .collect();

    let next = std::sync::atomic::AtomicUsize::new(0);
    let results = std::sync::Mutex::new(BTreeMap::new());
    let n = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .min(4);
    std::thread::scope(|sc| {
        for _ in 0..n {
            std::thread::Builder::new()
                .stack_size(64 << 20)
                .spawn_scoped(sc, || {
                    loop {
                        let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(&(i, seed)) = jobs.get(k) else { break };
                        let mut log = String::new();
                        let res = run_formations(&ps[i], seed, peace_mode, &mut log);
                        results.lock().unwrap().insert(k, (log, res));
                    }
                })
                .unwrap();
        }
    });

    let results = results.into_inner().unwrap();
    let mut std_n = 0usize;
    let (
        mut std_named,
        mut std_held,
        mut std_other,
        mut std_lost,
        mut std_units,
        mut std_dec,
        mut std_asks,
        mut std_fin,
        mut std_bad,
    ) = (0, 0, 0, 0, 0, 0, 0, 0, 0);
    let mut uns_n = 0usize;
    let (mut uns_named, mut uns_held, mut uns_lost, mut uns_units, mut uns_dec, mut uns_bad) =
        (0, 0, 0, 0, 0, 0);
    let mut germ_held: Vec<usize> = Vec::new();
    let mut germ_lost: Vec<usize> = Vec::new();
    let mut germ_bad = 0usize;

    for (k, (log, r)) in results {
        print!("{log}");
        let p = &ps[jobs[k].0];
        if !p.fixed.is_empty() {
            germ_held.push(r.held);
            germ_lost.push(r.lost);
            germ_bad += r.bad.len();
        } else if p.unseen {
            uns_n += 1;
            uns_named += r.named;
            uns_held += r.held;
            uns_lost += r.lost;
            uns_units += r.units;
            uns_dec += r.dec;
            uns_bad += r.bad.len();
        } else {
            std_n += 1;
            std_named += r.named;
            std_held += r.held;
            std_other += r.other;
            std_lost += r.lost;
            std_units += r.units;
            std_dec += r.dec;
            std_asks += r.asks;
            std_fin += r.finished_asks;
            std_bad += r.bad.len();
        }
    }

    if std_n > 0 {
        println!(
            "SUMMARY_34 peace_mode={peace_mode} n={std_n} named={std_named} held={std_held} other={std_other} lost={std_lost} units={std_units} dec={std_dec} asks={std_asks} fin_asks={std_fin} bad={std_bad}"
        );
    }
    if uns_n > 0 {
        println!(
            "SUMMARY_UNSEEN peace_mode={peace_mode} n={uns_n} named={uns_named} held={uns_held} lost={uns_lost} units={uns_units} dec={uns_dec} bad={uns_bad}"
        );
    }
    if !germ_held.is_empty() {
        let ge2 = germ_held.iter().filter(|&&h| h >= 2).count();
        let mean_held = germ_held.iter().sum::<usize>() as f64 / germ_held.len() as f64;
        let mean_lost = germ_lost.iter().sum::<usize>() as f64 / germ_lost.len() as f64;
        println!(
            "SUMMARY_GERMANY_T242 peace_mode={peace_mode} n={} ge2={ge2}/{} mean_held={mean_held:.2} mean_lost={mean_lost:.2} bad={germ_bad} held={germ_held:?}",
            germ_held.len(),
            germ_held.len()
        );
    }
}

#[test]
#[ignore = "4845 Step 2 timing dump and turn-overhead check"]
fn dump_for_timing_and_turn_overhead() {
    let dir = root().join("out-4845-timing");
    std::fs::create_dir_all(&dir).unwrap();
    let ps = positions();
    let mut base_human_ms = 0.0;
    let mut base_human_turns = 0u32;
    let mut fm_human_ms = 0.0;
    let mut fm_human_turns = 0u32;
    let mut base_ai_ms = 0.0;
    let mut base_ai_turns = 0u32;
    let mut fm_ai_ms = 0.0;
    let mut fm_ai_turns = 0u32;

    for p in &ps {
        if p.id.starts_with("PERM") || p.unseen {
            continue;
        }
        let mut s = p.state.clone();
        s.setup.rule_experiments.formations = true;
        let v = player_view(&s, p.me);
        let free: Vec<UnitId> = v
            .units
            .iter()
            .filter(|u| formations::eligible(p.me, u) && u.occupation_lock.is_none())
            .map(|u| u.id)
            .collect();
        let Some(city) = next_target(p, &v, &free) else {
            continue;
        };
        if free.is_empty() {
            continue;
        }
        let sess = Session::from_state(s, |_| BrainKind::Scripted);
        std::fs::write(dir.join(format!("{}.save", p.id)), sess.save_json()).unwrap();
        let units_csv = free
            .iter()
            .map(|u| u.0.to_string())
            .collect::<Vec<_>>()
            .join(",");
        std::fs::write(
            dir.join(format!("{}.meta", p.id)),
            format!("{} {} {}", p.me.0, city.0, units_csv),
        )
        .unwrap();

        // (a) Honest human-seat full-turn overhead: 7 AI seats + formations::expand(me) + resolve
        // vs 7 AI seats + resolve (no double ScriptedBrain for `me`).
        let (bhm, bht) = run_baseline_time(p, 0, true);
        base_human_ms += bhm;
        base_human_turns += bht;
        let (fhm, fht) = run_human_formations_time(p, 0);
        fm_human_ms += fhm;
        fm_human_turns += fht;

        // (b) Honest AI-parity full-turn overhead: all 8 seats AI, `me`'s ScriptedBrain skips
        // Army units via `protected_units` while `formations::expand` plans them.
        let (bam, bat) = run_baseline_time(p, 0, false);
        base_ai_ms += bam;
        base_ai_turns += bat;
        let mut log = String::new();
        let p_short = Pos {
            id: p.id.clone(),
            state: p.state.clone(),
            me: p.me,
            turns: p.turns.min(8),
            goal: p.goal.clone(),
            fixed: p.fixed.clone(),
            scen: None,
            unseen: false,
        };
        let r = run_formations(&p_short, 0, 2, &mut log);
        fm_ai_ms += r.turn_ms_total;
        fm_ai_turns += r.turns_played;
    }
    let bh_avg = base_human_ms / base_human_turns.max(1) as f64;
    let fh_avg = fm_human_ms / fm_human_turns.max(1) as f64;
    let bh_pct = if bh_avg > 0.0 {
        (fh_avg - bh_avg) / bh_avg * 100.0
    } else {
        0.0
    };
    let ba_avg = base_ai_ms / base_ai_turns.max(1) as f64;
    let fa_avg = fm_ai_ms / fm_ai_turns.max(1) as f64;
    let ba_pct = if ba_avg > 0.0 {
        (fa_avg - ba_avg) / ba_avg * 100.0
    } else {
        0.0
    };
    println!(
        "TURN_OVERHEAD_HUMAN baseline_avg_ms={bh_avg:.2} ({base_human_turns} turns) formations_avg_ms={fh_avg:.2} ({fm_human_turns} turns) delta_pct={bh_pct:+.1}%"
    );
    println!(
        "TURN_OVERHEAD_AI_PARITY baseline_avg_ms={ba_avg:.2} ({base_ai_turns} turns) formations_avg_ms={fa_avg:.2} ({fm_ai_turns} turns) delta_pct={ba_pct:+.1}%"
    );
}
