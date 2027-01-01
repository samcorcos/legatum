//! Test A harness for #4845 (evidence only, not merged): 34 positions, the goal against repaired Campaigns.
use legatum_core::{
    CityId, GameState, Order, PlayerId, PlayerView, UnitId, campaigns, player_view,
    rules::units::order_unit,
    war_goals::{self, Ask},
};
use legatum_wasm::scenario::{ActiveScenario, ScenarioFile, decode_state_unchecked};
use legatum_wasm::session::{BrainKind, Session};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
};

fn root() -> std::path::PathBuf {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../..").into()
}
fn name(o: &Order) -> String {
    format!("{o:?}")
        .split([' ', '{', '('])
        .next()
        .unwrap()
        .to_string()
}
fn diplomatic(o: &Order) -> bool {
    matches!(
        name(o).as_str(),
        "DeclareWar"
            | "BreakTreaty"
            | "ProposeTreaty"
            | "ProposeSettlement"
            | "Coalition"
            | "RespondToProposal"
            | "WithdrawProposal"
            | "GiveGold"
            | "BuyCity"
            | "PursueMission"
    )
}

struct Pos {
    id: String,
    state: GameState,
    me: PlayerId,
    turns: u32,
    goal: Vec<CityId>,
    fixed: Vec<CityId>,
    scen: Option<ScenarioFile>,
}

fn positions() -> Vec<Pos> {
    let mut out = vec![];
    for id in ["air-germany-surge", "air-byz-surge", "air-inca-surge"] {
        let text = std::fs::read_to_string(
            root().join(format!("tools/sim/fixtures/human-games/{id}.json")),
        )
        .unwrap();
        let mut f: serde_json::Value = serde_json::from_str(&text).unwrap();
        let state =
            decode_state_unchecked(&serde_json::from_value(f["state"].take()).unwrap()).unwrap();
        out.push(Pos {
            id: id.into(),
            state,
            me: PlayerId(0),
            turns: 24,
            goal: vec![],
            fixed: vec![],
            scen: None,
        });
    }
    for d in ["scenarios/war", "scenarios/lab"] {
        let mut fs: Vec<_> = std::fs::read_dir(root().join(d))
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .collect();
        fs.sort();
        for p in fs {
            let f = ScenarioFile::parse_fixture(&std::fs::read_to_string(&p).unwrap()).unwrap();
            if d.ends_with("lab")
                && !f.objective.summary.to_lowercase().contains("take")
                && !format!("{:?}", f.objective).contains("ake")
            {
                continue;
            }
            let state = f.prepare().unwrap();
            let v = player_view(&state, f.seat);
            if !v
                .cities
                .iter()
                .any(|c| c.owner != f.seat && v.at_war(f.seat, c.owner))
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
            out.push(Pos {
                id: f.id.clone(),
                state,
                me: f.seat,
                turns: f.objective.turns.min(24),
                goal,
                fixed: vec![],
                scen: Some(f),
            });
        }
    }
    // Item 3: the fixed list.
    let g = &out[0];
    let fixed = ["Vesontio", "Agedincum", "Tolosa"]
        .iter()
        .map(|n| g.state.cities.values().find(|c| c.name == *n).unwrap().id)
        .collect();
    let item3 = Pos {
        id: "ITEM3-germany".into(),
        state: g.state.clone(),
        me: g.me,
        turns: 24,
        goal: vec![],
        fixed,
        scen: None,
    };
    for (k, order) in [[0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]]
        .iter()
        .enumerate()
    {
        out.push(Pos {
            id: format!("PERM{k}-germany"),
            state: item3.state.clone(),
            me: item3.me,
            turns: 24,
            goal: vec![],
            fixed: order.iter().map(|&i| item3.fixed[i]).collect(),
            scen: None,
        });
    }
    out.push(item3);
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

/// The rival's player: every idle unit joins the nearest of two cities, threatened own cities first.
/// A unit in a threatened own city stays out, like the goal's guards.
fn assign(v: &PlayerView, cool: &BTreeMap<CityId, u32>, goal: &[CityId]) -> Vec<Order> {
    let mut groups: BTreeMap<CityId, Vec<UnitId>> = v
        .campaigns
        .iter()
        .filter(|g| g.stopped.is_none())
        .map(|g| (g.city, g.members.clone()))
        .collect();
    let before = groups.clone();
    let busy: BTreeSet<_> = groups.values().flatten().copied().collect();
    let home: BTreeSet<_> = v
        .cities
        .iter()
        .filter(|c| c.owner == v.me && campaigns::threat(v, c.pos))
        .map(|c| c.pos)
        .collect();
    let mut free: Vec<_> = v
        .units
        .iter()
        .filter(|u| campaigns::eligible(v.me, u) && !busy.contains(&u.id) && !home.contains(&u.pos))
        .map(|u| u.id)
        .collect();
    for c in v
        .cities
        .iter()
        .filter(|c| c.owner == v.me && campaigns::threat(v, c.pos))
    {
        if groups.contains_key(&c.id) {
            continue;
        }
        let mut near: Vec<_> = free
            .iter()
            .copied()
            .filter(|id| {
                v.units
                    .iter()
                    .any(|u| u.id == *id && u.pos.distance(c.pos) <= 4)
            })
            .collect();
        near.truncate(4);
        if near.is_empty() {
            continue;
        }
        free.retain(|id| !near.contains(id));
        groups.insert(c.id, near);
    }
    let mut targets: Vec<_> = nearest(v, goal, &free)
        .into_iter()
        .filter(|c| cool.get(c).is_none_or(|t| *t <= v.turn))
        .collect();
    targets.sort_by_key(|c| !before.contains_key(c));
    targets.truncate(2);
    let at = |c: &CityId| v.cities.iter().find(|x| x.id == *c).unwrap().pos;
    for id in free {
        let u = v.units.iter().find(|u| u.id == id).unwrap();
        if let Some(c) = targets
            .iter()
            .filter(|c| {
                groups
                    .get(c)
                    .is_none_or(|m| m.len() < campaigns::MAX_MEMBERS)
                    && u.pos.distance(at(c)) <= 14
            })
            .min_by_key(|c| (u.pos.distance(at(c)), **c))
        {
            groups.entry(*c).or_default().push(id);
        }
    }
    groups
        .into_iter()
        .filter(|(c, m)| before.get(c) != Some(m))
        .map(|(city, members)| Order::SetCampaign { city, members })
        .collect()
}

fn run(p: &Pos, arm: &str, seed: u64, out: &mut String) {
    let me = p.me;
    let mut s = p.state.clone();
    s.setup.seed = s.setup.seed.wrapping_add(seed * 1_000_003);
    s.setup.rule_experiments.campaigns = true;
    s.player_mut(me).is_human = false;
    let own: BTreeSet<CityId> = s
        .cities
        .values()
        .filter(|c| c.owner == me)
        .map(|c| c.id)
        .collect();
    let mut sess = Session::from_state(s, |_| BrainKind::Scripted);
    sess.history = None;
    legatum_ai::search::joint_tactics::objective::RELAXED.set(arm == "rival");
    legatum_ai::war_goal::OPT.set(
        arm.strip_prefix("goal")
            .and_then(|x| x.parse().ok())
            .unwrap_or(0),
    );
    let (mut dec, mut asks, mut lost, mut units, mut bad, mut met) = (0, 0, 0, 0, vec![], None);
    let (mut named, mut other): (BTreeSet<CityId>, usize) = Default::default();
    let mut cool: BTreeMap<CityId, u32> = BTreeMap::new();
    let act = p
        .scen
        .as_ref()
        .map(|f| ActiveScenario::new(f.clone(), p.state.clone()));
    let _ = writeln!(out, "RUNSTART {} {arm} {seed}", p.id);
    for i in 0..p.turns {
        let before = sess.state.clone();
        let v = player_view(&before, me);
        let mut orders = sess.ai_orders();
        let mil: BTreeSet<_> = before
            .units
            .values()
            .filter(|u| u.owner == me && legatum_core::data::unit_stats(u.kind).strength > 0)
            .map(|u| u.id)
            .collect();
        let mut keep = orders.remove(&me).unwrap_or_default();
        keep.retain(|o| !diplomatic(o));
        let unit_like = |o: &Order| {
            order_unit(o).is_some_and(|u| mil.contains(&u))
                && !matches!(o, Order::UpgradeUnit { .. } | Order::DisbandUnit { .. })
        };
        let mut listed: Vec<CityId> = vec![];
        if arm == "rival" {
            keep.retain(|o| !unit_like(o));
            let set = assign(&v, &cool, &p.goal);
            dec += set.len();
            listed = v
                .campaigns
                .iter()
                .filter(|g| g.stopped.is_none())
                .map(|g| g.city)
                .collect();
            listed.extend(set.iter().filter_map(|o| match o {
                Order::SetCampaign { city, .. } => Some(*city),
                _ => None,
            }));
            keep.extend(set);
        } else if arm.starts_with("goal") {
            keep.retain(|o| !unit_like(o));
            let g = war_goals::current(&v, &[]).0;
            let ask = g.as_ref().and_then(|g| g.ask);
            let list = match (&g, ask) {
                (Some(g), None) => {
                    listed = g.cities.iter().map(|t| t.city).collect();
                    None
                }
                (Some(g), Some(Ask::Stalled | Ask::Losses)) => {
                    asks += 1;
                    Some(g.cities.iter().map(|t| t.city).collect::<Vec<_>>())
                }
                _ if !p.fixed.is_empty() => {
                    if i == 0 {
                        Some(p.fixed.clone())
                    } else {
                        listed = p.fixed.clone();
                        None
                    }
                }
                (g, _) => {
                    let near = nearest(&v, &p.goal, &war_goals::army(&v));
                    near.first().map(|&n| {
                        let owner = before.cities[&n].owner;
                        let mut l: Vec<CityId> = g
                            .iter()
                            .filter(|g| g.enemy == owner)
                            .flat_map(|g| g.cities.iter().map(|t| t.city))
                            .collect();
                        l.push(n);
                        l
                    })
                }
            };
            if let Some(cities) = list {
                dec += 1;
                listed = cities.clone();
                let _ = writeln!(
                    out,
                    "  T{} SET {:?} after {ask:?}",
                    before.turn,
                    cities
                        .iter()
                        .map(|c| before.cities[c].name.clone())
                        .collect::<Vec<_>>()
                );
                keep.push(Order::SetWarGoal { cities });
            }
        }
        let given = keep.len();
        orders.insert(me, keep);
        sess.step(&orders);
        if arm.starts_with("goal") {
            for o in sess.last_orders()[&me].iter().skip(given) {
                let ok = match o {
                    Order::MoveUnit { to, .. }
                    | Order::MoveUnitPath { to, .. }
                    | Order::RangedAttack { target: to, .. } => before.cities.values().all(|c| {
                        c.pos != *to
                            || c.owner == me
                            || listed.contains(&c.id)
                            || c.occupied_from == Some(me)
                    }),
                    Order::SkipUnit { .. }
                    | Order::SleepUnit { .. }
                    | Order::WarGoalReport { .. } => true,
                    _ => false,
                };
                if !ok {
                    bad.push(format!("T{} {o:?}", before.turn));
                }
            }
        }
        for g in &sess.state.player(me).campaigns {
            if g.stopped.as_ref().is_some_and(|r| r.starts_with("No "))
                && before
                    .player(me)
                    .campaigns
                    .iter()
                    .all(|o| o.city != g.city || o.stopped.is_none())
            {
                cool.insert(g.city, before.turn + 4);
            }
        }
        let after = &sess.state;
        for (id, c) in &after.cities {
            let was = before.cities.get(id).map(|c| c.owner);
            if c.owner == me && was.is_some_and(|w| w != me) {
                let kind = if own.contains(id) {
                    "retaken"
                } else if listed.contains(id) {
                    named.insert(*id);
                    "named"
                } else {
                    other += 1;
                    if arm.starts_with("goal") {
                        bad.push(format!("T{} took {} unnamed", before.turn, c.name));
                        for u in after
                            .units
                            .values()
                            .filter(|u| u.owner == me && u.pos == c.pos)
                        {
                            let b = before.units.get(&u.id);
                            let _ = writeln!(
                                out,
                                "  WHO {:?} {:?} city={:?} from={:?} goto={:?} path={:?} orders={:?}",
                                u.id,
                                u.kind,
                                c.pos,
                                b.map(|b| b.pos),
                                b.map(|b| b.goto),
                                b.map(|b| b.path.clone()),
                                sess.last_orders()[&me]
                                    .iter()
                                    .filter(|o| order_unit(o) == Some(u.id))
                                    .collect::<Vec<_>>()
                            );
                        }
                    }
                    "other"
                };
                let _ = writeln!(out, "  T{} CAPTURE {kind} {}", before.turn, c.name);
            }
            if was == Some(me) && c.owner != me {
                lost += 1;
                let g: Vec<_> = before
                    .units
                    .values()
                    .filter(|u| u.owner == me && u.pos == c.pos)
                    .map(|u| format!("{:?} hp{}", u.kind, u.hp))
                    .collect();
                let near = before
                    .units
                    .values()
                    .filter(|u| {
                        u.owner == me
                            && mil.contains(&u.id)
                            && u.pos.distance(c.pos) <= 2
                            && u.pos != c.pos
                    })
                    .count();
                let foes: Vec<_> = v
                    .units
                    .iter()
                    .filter(|u| v.at_war(me, u.owner) && u.pos.distance(c.pos) <= 3)
                    .map(|u| format!("{:?}@{}", u.kind, u.pos.distance(c.pos)))
                    .collect();
                let _ = writeln!(
                    out,
                    "  T{} LOSTCITY {} to {:?} guard={g:?} near={near} foes={foes:?} hp{}->{}",
                    before.turn,
                    c.name,
                    after.player(c.owner).faction,
                    before.cities[id].hp,
                    c.hp
                );
            }
        }
        for id in before.cities.keys() {
            if before.cities[id].owner == me && !after.cities.contains_key(id) {
                lost += 1;
                let _ = writeln!(
                    out,
                    "  T{} LOSTCITY {} destroyed",
                    before.turn, before.cities[id].name
                );
            }
        }
        let gone: Vec<_> = before
            .units
            .values()
            .filter(|u| mil.contains(&u.id) && !after.units.contains_key(&u.id))
            .map(|u| format!("{}{:?}", u.id.0, u.kind))
            .collect();
        units += gone.len();
        if !gone.is_empty() {
            let _ = writeln!(out, "  T{} GONE {gone:?} army={}", before.turn, mil.len());
        }
        if let Some(a) = &act {
            if met.is_none() && format!("{:?}", a.status(after).outcome).starts_with("Won") {
                met = Some(i + 1);
            }
        }
        if !after.player(me).alive {
            break;
        }
    }
    let held: Vec<_> = named
        .iter()
        .filter(|c| sess.state.cities.get(c).is_some_and(|c| c.owner == me))
        .map(|c| sess.state.cities[c].name.clone())
        .collect();
    let _ = writeln!(
        out,
        "RESULT {} arm={arm} seed={seed} named={} held={} other={other} lost={lost} units={units} dec={dec} asks={asks} met={} bad={} {bad:?} heldnames={held:?}",
        p.id,
        named.len(),
        held.len(),
        u8::from(met.is_some()),
        bad.len()
    );
}

#[test]
#[ignore = "Test A"]
fn positions_against_repaired_campaigns() {
    let env = |k: &str, d: &str| option_env_rt(k).unwrap_or_else(|| d.into());
    let arms = env("WG_ARMS", "rival,goal0");
    let seed: u64 = env("WG_SEED", "0").parse().unwrap();
    let set = env("WG_SET", "all");
    let ps: Vec<Pos> = positions();
    let hold = held_out(&ps);
    let jobs: Vec<(usize, String, u64)> = (0..ps.len())
        .filter(|&i| match set.as_str() {
            "all" => !ps[i].id.starts_with("PERM"),
            "tune" => !hold.contains(&ps[i].id) && !ps[i].id.starts_with("PERM"),
            "perm" => !ps[i].fixed.is_empty(),
            one => ps[i].id == one,
        })
        .flat_map(|i| {
            arms.split(',')
                .map(move |a| (i, a.to_string(), seed))
                .collect::<Vec<_>>()
        })
        .filter(|(i, a, _)| ps[*i].fixed.is_empty() || a != "rival")
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(BTreeMap::new());
    let n = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|sc| {
        for _ in 0..n {
            std::thread::Builder::new()
                .stack_size(64 << 20)
                .spawn_scoped(sc, || {
                    loop {
                        let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some((i, a, s)) = jobs.get(k) else { break };
                        let mut out = String::new();
                        let t = std::time::Instant::now();
                        run(&ps[*i], a, *s, &mut out);
                        let _ = writeln!(out, "RUNEND {:.1}s", t.elapsed().as_secs_f32());
                        done.lock().unwrap().insert(k, out);
                    }
                })
                .unwrap();
        }
    });
    println!("HOLDOUT {hold:?}");
    for (_, o) in done.into_inner().unwrap() {
        print!("{o}");
    }
}
fn option_env_rt(k: &str) -> Option<String> {
    std::env::var(k).ok()
}

/// Never looked at while tuning: every other scenario in file order, plus the Inca war.
fn held_out(ps: &[Pos]) -> BTreeSet<String> {
    ps.iter()
        .filter(|p| p.scen.is_some())
        .skip(1)
        .step_by(2)
        .map(|p| p.id.clone())
        .chain(["air-inca-surge".to_string()])
        .collect()
}

/// Saves and targets for the browser timing.
#[test]
#[ignore = "Test A"]
fn dump_for_timing() {
    std::fs::create_dir_all(root().join("out")).unwrap();
    for p in positions() {
        if p.id.starts_with("PERM") {
            continue;
        }
        let mut s = p.state.clone();
        s.setup.rule_experiments.campaigns = true;
        let v = player_view(&s, p.me);
        let near = nearest(&v, &p.goal, &war_goals::army(&v));
        let Some(city) = near.first() else { continue };
        let sess = Session::from_state(s, |_| BrainKind::Scripted);
        std::fs::write(root().join(format!("out/{}.save", p.id)), sess.save_json()).unwrap();
        std::fs::write(
            root().join(format!("out/{}.meta", p.id)),
            format!("{} {} {}", p.me.0, city.0, war_goals::army(&v).len()),
        )
        .unwrap();
    }
}
