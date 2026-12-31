//! Throwaway probe for #4845. Never committed.
use legatum_core::{campaigns, player_view, rules::units::order_unit, CityId, GameState, Order, PlayerId, PlayerView, UnitId};
use legatum_wasm::scenario::{decode_state_unchecked, ActiveScenario, ScenarioFile};
use legatum_wasm::session::{BrainKind, OrderMap, Session};
use std::collections::{BTreeMap, BTreeSet};

fn root() -> std::path::PathBuf { concat!(env!("CARGO_MANIFEST_DIR"), "/../..").into() }

fn game(id: &str) -> (GameState, PlayerId, Vec<Vec<Order>>) {
    let text = std::fs::read_to_string(root().join(format!("tools/sim/fixtures/human-games/{id}.json"))).unwrap();
    let mut f: serde_json::Value = serde_json::from_str(&text).unwrap();
    let state = decode_state_unchecked(&serde_json::from_value(f["state"].take()).unwrap()).unwrap();
    let turns = f["turns"].as_array_mut().unwrap().iter_mut().map(|t| {
        t["orders"].as_array().unwrap().iter()
            .filter(|o| !legatum_wasm::tape::removed_action(o))
            .filter_map(|o| serde_json::from_value(o.clone()).ok()).collect()
    }).collect();
    (state, PlayerId(0), turns)
}

fn name(o: &Order) -> String { format!("{o:?}").split([' ', '{', '(']).next().unwrap().to_string() }
fn diplomatic(o: &Order) -> bool {
    matches!(name(o).as_str(), "DeclareWar" | "BreakTreaty" | "ProposeTreaty" | "ProposeSettlement" | "Coalition" | "RespondToProposal" | "WithdrawProposal" | "GiveGold" | "BuyCity" | "PursueMission")
}

/// Idle fighting units: eligible, in no campaign, not the unit standing in an own city.
static HOME: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn idle(v: &PlayerView, busy: &BTreeSet<UnitId>) -> Vec<UnitId> {
    let home: BTreeSet<_> = v.cities.iter().filter(|c| c.owner == v.me && (!HOME.load(std::sync::atomic::Ordering::Relaxed) || campaigns::threat(v, c.pos))).map(|c| c.pos).collect();
    v.units.iter().filter(|u| campaigns::eligible(v.me, u) && !busy.contains(&u.id) && !home.contains(&u.pos)).map(|u| u.id).collect()
}

/// What a sensible player would click: each idle unit joins the nearest target; threatened own cities first.
fn assign(v: &PlayerView, cool: &BTreeMap<CityId, u32>, max_targets: usize, goal: &[CityId]) -> Vec<(CityId, Vec<UnitId>)> {
    let mut groups: BTreeMap<CityId, Vec<UnitId>> = v.campaigns.iter().filter(|g| g.stopped.is_none()).map(|g| (g.city, g.members.clone())).collect();
    let before = groups.clone();
    let busy: BTreeSet<_> = groups.values().flatten().copied().collect();
    let mut free = idle(v, &busy);
    for c in v.cities.iter().filter(|c| c.owner == v.me && campaigns::threat(v, c.pos)) {
        if groups.contains_key(&c.id) { continue; }
        let mut near: Vec<_> = free.iter().copied().filter(|id| v.units.iter().any(|u| u.id == *id && u.pos.distance(c.pos) <= 4)).collect();
        near.truncate(4);
        if near.is_empty() { continue; }
        free.retain(|id| !near.contains(id));
        groups.insert(c.id, near);
    }
    let mut targets: Vec<_> = v.cities.iter().filter(|c| c.owner != v.me && v.at_war(v.me, c.owner) && cool.get(&c.id).is_none_or(|t| *t <= v.turn)).collect();
    if targets.iter().any(|c| goal.contains(&c.id)) { targets.retain(|c| goal.contains(&c.id)); }
    // Nearest to the free army as a whole.
    let pos: Vec<_> = free.iter().filter_map(|id| v.units.iter().find(|u| u.id == *id)).map(|u| u.pos).collect();
    targets.sort_by_key(|c| (!before.contains_key(&c.id), { let mut d: Vec<_> = pos.iter().map(|p| p.distance(c.pos)).collect(); d.sort(); d.iter().take(4).sum::<i32>() }, c.id));
    targets.truncate(max_targets);
    for id in free {
        let u = v.units.iter().find(|u| u.id == id).unwrap();
        if let Some(c) = targets.iter().filter(|c| groups.get(&c.id).is_none_or(|m| m.len() < campaigns::MAX_MEMBERS) && u.pos.distance(c.pos) <= 14).min_by_key(|c| (u.pos.distance(c.pos), c.id)) {
            groups.entry(c.id).or_default().push(id);
        }
    }
    groups.into_iter().filter(|(c, m)| before.get(c) != Some(m)).collect()
}

struct Tot { decisions: Vec<usize>, taken: Vec<String>, lost_cities: Vec<String>, lost_units: usize, kills: usize, stops: BTreeMap<String, usize>, skips: usize, acts: usize, idle_turns: usize, hand: Vec<usize>, econ: Vec<usize> }

fn run(label: &str, start: GameState, me: PlayerId, turns: u32, arm: &str, rec: &[Vec<Order>], goal: &[CityId], scen: Option<&ActiveScenario>, verbose: bool) -> Tot {
    let mut s = start;
    s.setup.rule_experiments.campaigns = true;
    s.player_mut(me).is_human = false;
    let army0 = s.units.values().filter(|u| u.owner == me && legatum_core::data::unit_stats(u.kind).strength > 0).count();
    eprintln!("RUNSTART {label} {arm}");
    let mut sess = Session::from_state(s, |_| BrainKind::Scripted);
    sess.history = None;
    let mut t = Tot { decisions: vec![], taken: vec![], lost_cities: vec![], lost_units: 0, kills: 0, stops: BTreeMap::new(), skips: 0, acts: 0, idle_turns: 0, hand: vec![], econ: vec![] };
    let mut cool: BTreeMap<CityId, u32> = BTreeMap::new();
    let mut met = None;
    let mut pin: Option<CityId> = None;
    let mut last_pin: Option<CityId> = None;
    let (mut since, mut asks) = (0, 0);
    let mut real = legatum_wasm::session::make_brain(BrainKind::Scripted, &sess.state, me);
    let mut named: BTreeSet<CityId> = BTreeSet::new();
    legatum_ai::search::joint_tactics::objective::RELAXED.store(arm.starts_with("frontfix"), std::sync::atomic::Ordering::Relaxed);
    HOME.store(arm.ends_with("home"), std::sync::atomic::Ordering::Relaxed);
    let mut plain = legatum_ai::ScriptedBrain::with_difficulty(player_view(&sess.state, me).faction_of(me), 1, me, legatum_core::AiDifficulty::Normal);
    let own_start: BTreeSet<CityId> = sess.state.cities.values().filter(|c| c.owner == me).map(|c| c.id).collect();
    let own0 = sess.state.cities.values().filter(|c| c.owner == me).count();
    let (mut near_idle, mut field, mut back, mut unit_orders) = (0, 0, 0, 0);
    let mut hist: BTreeMap<UnitId, (legatum_core::Hex, ())> = BTreeMap::new();
    for i in 0..turns {
        let before = sess.state.clone();
        let v = player_view(&before, me);
        if verbose { eprintln!("  WARS T{} {:?}", before.turn, before.players.iter().filter(|p| p.alive && before.at_war(me, p.id)).map(|p| p.faction).collect::<Vec<_>>()); }
        let mut orders = sess.ai_orders();
        let mut mine = orders.remove(&me).unwrap_or_default();
        let recorded = arm.starts_with("rec");
        if recorded { mine = rec.get(i as usize).cloned().unwrap_or_default(); }
        let mil: BTreeSet<_> = before.units.values().filter(|u| u.owner == me && legatum_core::data::unit_stats(u.kind).strength > 0 || false).map(|u| u.id).collect();
        let mut keep: Vec<Order> = mine.into_iter().filter(|o| recorded || !diplomatic(o)).collect();
        let air = |o: &Order| matches!(name(o).as_str(), "AirStrike" | "Rebase" | "AirRecon" | "AirHeal");
        let unit_like = |o: &Order| order_unit(o).is_some_and(|u| mil.contains(&u)) && !matches!(o, Order::UpgradeUnit { .. } | Order::DisbandUnit { .. });
        let aid: Vec<Order> = keep.iter().filter(|o| air(o)).cloned().collect();
        t.hand.push(keep.iter().filter(|o| unit_like(o) || air(o)).count());
        t.econ.push(keep.iter().filter(|o| !(unit_like(o) || air(o))).count());
        let mut n = 0;
        let is_war = arm.ends_with("war") || arm.ends_with("ai");
        if is_war {
            // One goal for the whole army: Normal's planner, pinned on the current goal city.
            keep.retain(|o| !unit_like(o) && !air(o));
            let mut open: Vec<_> = v.cities.iter().filter(|c| c.owner != me && v.at_war(me, c.owner)).collect();
            if open.iter().any(|c| goal.contains(&c.id)) { open.retain(|c| goal.contains(&c.id)); }
            let army: Vec<_> = v.units.iter().filter(|u| campaigns::eligible(me, u)).map(|u| u.pos).collect();
            if pin.is_none_or(|p| !open.iter().any(|c| c.id == p)) {
                pin = open.iter().min_by_key(|c| { let mut d: Vec<_> = army.iter().map(|p| p.distance(c.pos)).collect(); d.sort(); (d.iter().take(4).sum::<i32>(), c.id) }).map(|c| c.id);
            }
            if pin != last_pin { n = 1; last_pin = pin; since = 0; } else { since += 1; if since == 5 { asks += 1; since = 0; } }
            let mut w = v.clone();
            if arm.contains("named") { w.cities.retain(|c| !v.at_war(me, c.owner) || Some(c.id) == pin || c.occupied_from == Some(me)); }
            *legatum_ai::conquest::PIN.lock().unwrap() = if arm.contains("pin") { pin.map(|p| (me, p)) } else { None };
            let given = if arm.contains("nolook") { legatum_ai::Brain::orders(&mut plain, &w) } else if arm.ends_with("ai") { real.orders(&w) } else {
                legatum_ai::ScriptedBrain::with_difficulty(v.faction_of(me), 1, me, legatum_core::AiDifficulty::Normal).tactical_orders(&w, pin) };
            keep.extend(given.into_iter().filter(|o| {
                let u = order_unit(o);
                let garrison = u.is_some_and(|u| before.units.get(&u).is_some_and(|x| before.cities.values().any(|c| c.owner == me && c.pos == x.pos)));
                let threatened = u.is_some_and(|u| before.units.get(&u).is_some_and(|x| before.cities.values().any(|c| c.owner == me && c.pos == x.pos && campaigns::threat(&v, c.pos))));
                let unnamed = match o { Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. } => before.cities.values().any(|c| c.pos == *to && c.owner != me && Some(c.id) != pin && c.occupied_from != Some(me)), _ => false };
                unit_like(o) && !matches!(o, Order::UpgradeSiege { .. }) && !((arm.contains("named") || arm.contains("pin")) && unnamed) && !(arm.starts_with("safe") && threatened && matches!(o, Order::MoveUnit { .. } | Order::MoveUnitPath { .. })) && !(arm.starts_with("guard") && garrison)
            }));
            *legatum_ai::conquest::PIN.lock().unwrap() = None;
            { keep.extend(aid); }
        }
        if arm != "normal" && arm != "rec" && !(arm.ends_with("war") || arm.ends_with("ai")) {
            keep.retain(|o| !unit_like(o));
            if arm == "noair" { keep.retain(|o| !air(o)); }
            let wanted = match arm { "once" if i > 0 => vec![], "front" | "frontfix" | "fronthome" | "frontfixhome" | "noair" | "rec-front" => assign(&v, &cool, 2, goal), _ => assign(&v, &BTreeMap::new(), 9, goal) };
            n = wanted.len();
            for (city, members) in wanted { keep.push(Order::SetCampaign { city, members }); }
        }
        t.decisions.push(n);
        let given = keep.len();
        if verbose { if let Some(p) = pin { eprintln!("  PIN T{} {}", before.turn, before.cities.get(&p).map_or("?", |c| c.name.as_str())); } }
        let setc: Vec<String> = keep.iter().filter_map(|o| match o { Order::SetCampaign { city, members } => Some(format!("{}<-{:?}", before.cities[city].name, members.iter().map(|m| m.0).collect::<Vec<_>>())), _ => None }).collect();
        orders.insert(me, keep);
        sess.step(&orders);
        let eff = &sess.last_orders()[&me];
        let mut line = String::new();
        if arm != "normal" && arm != "rec" && !arm.ends_with("war") {
            let groups = &sess.state.player(me).campaigns;
            let member: BTreeSet<_> = groups.iter().flat_map(|g| g.members.iter().copied()).collect();
            for o in eff.iter().skip(given) {
                let Some(u) = order_unit(o) else { continue };
                let hp = before.units.get(&u).map_or(0, |x| x.hp);
                let near = |r| before.units.get(&u).is_some_and(|x| groups.iter().any(|g| g.members.contains(&u) && g.at.distance(x.pos) <= r));
                if matches!(o, Order::SkipUnit { .. }) && hp >= 80 { t.skips += 1; line += &format!(" skip:{}({:?},hp{hp},near{})", u.0, before.units[&u].kind, near(4)); } else { t.acts += 1; }
            }
            for g in groups { if let Some(r) = &g.stopped { if before.player(me).campaigns.iter().all(|o| o.city != g.city || o.stopped.is_none()) { *t.stops.entry(r.clone()).or_default() += 1; line += &format!(" STOP {} [{}] members{} lost{} age-progress stalled{}", g.name, r, g.members.len(), g.lost, g.stalled); if r.starts_with("No safe") || r.starts_with("No progress") { cool.insert(g.city, before.turn + 4); } } } }
            let home: BTreeSet<_> = sess.state.cities.values().filter(|c| c.owner == me).map(|c| c.pos).collect();
            let v2 = player_view(&sess.state, me);
            let left: Vec<_> = v2.units.iter().filter(|u| campaigns::eligible(me, u) && !member.contains(&u.id) && !home.contains(&u.pos)).map(|u| u.id.0).collect();
            t.idle_turns += left.len();
            if !left.is_empty() { line += &format!(" unassigned:{left:?}"); }
        }
        let after = &sess.state;
        for u in before.units.values().filter(|u| u.owner == me && mil.contains(&u.id)) {
            let Some(a) = after.units.get(&u.id) else { continue };
            let incity = before.cities.values().any(|c| c.owner == me && c.pos == u.pos);
            let ordered = eff.iter().any(|o| order_unit(o) == Some(u.id) && matches!(o, Order::MoveUnit { .. } | Order::MoveUnitPath { .. } | Order::RangedAttack { .. } | Order::Pillage { .. }));
            if !incity && u.hp >= 80 && !ordered && before.cities.values().any(|c| c.owner != me && before.at_war(me, c.owner) && c.pos.distance(u.pos) <= 3) { near_idle += 1; }
            if !incity { field += 1; }
            if let Some((p1, _)) = hist.get(&u.id) { if *p1 == a.pos && a.pos != u.pos { back += 1; } }
            hist.insert(u.id, (u.pos, ()));
            if ordered { unit_orders += 1; }
        }
        for (id, c) in &after.cities {
            let was = before.cities.get(id).map(|c| c.owner);
            if c.owner == me && was != Some(me) && was.is_some() { let kind = if before.cities[id].occupied_from == Some(me) || own_start.contains(id) { "retaken" } else if Some(*id) == pin || before.player(me).campaigns.iter().any(|g| g.city == *id) || sess.state.player(me).campaigns.iter().any(|g| g.city == *id) { "named" } else if before.cities[id].occupied_from == Some(me) { "retaken" } else { "other" }; if kind == "named" { named.insert(*id); } eprintln!("CAPTURE {arm} {kind} {label} {} T{}", c.name, before.turn); t.taken.push(format!("{}@{}", c.name, before.turn)); }
            if was == Some(me) && c.owner != me { eprintln!("LOSTCITY {arm} {label} {} T{} to {:?} garrison_before={}", c.name, before.turn, after.player(c.owner).faction, before.units.values().filter(|u| u.owner == me && u.pos == c.pos).count()); t.lost_cities.push(format!("{}@{}", c.name, before.turn)); }
        }
        let gone: Vec<_> = before.units.values().filter(|u| u.owner == me && mil.contains(&u.id) && !after.units.contains_key(&u.id)).map(|u| format!("{}({:?})", u.id.0, u.kind)).collect();
        t.lost_units += gone.len();
        t.kills += before.units.values().filter(|u| u.owner != me && before.at_war(me, u.owner) && !after.units.contains_key(&u.id)).count();
        if verbose { eprintln!("  T{} n={} army={} set={:?} gone={:?} taken={:?}{}", before.turn, n, mil.len(), setc, gone, t.taken.iter().filter(|x| x.ends_with(&format!("@{}", before.turn))).collect::<Vec<_>>(), line); }
        if let Some(a) = scen { if met.is_none() && format!("{:?}", a.status(after).outcome).starts_with("Won") { met = Some(i + 1); } }
        if !after.player(me).alive { break; }
    }
    let sum = |v: &Vec<usize>| v.iter().sum::<usize>();
    eprintln!("RUNEND");
    eprintln!("RESULT {label} arm={arm} turns={turns} taken={} {:?} lostcities={:?} unitslost={} enemygone={} decisions={} perturn={:?} skips80={} acts={} idleunitturns={} stops={:?} met={met:?} hand={} econ={} nearidle={near_idle} field={field} back={back} unitorders={unit_orders} army={}->{} cities={} own0={own0} uniq={} heldnamed={} asks={asks}", t.taken.len(), t.taken, t.lost_cities, t.lost_units, t.kills, sum(&t.decisions), t.decisions, t.skips, t.acts, t.idle_turns, t.stops, sum(&t.hand), sum(&t.econ), army0, sess.state.units.values().filter(|u| u.owner == me && legatum_core::data::unit_stats(u.kind).strength > 0).count(), sess.state.cities.values().filter(|c| c.owner == me).count(), named.len(), named.iter().filter(|c| sess.state.cities.get(c).is_some_and(|c| c.owner == me)).count());
    t
}

#[test]
fn probe() {
    let arms = ["normal", "front", "frontfix", "fronthome", "frontfixhome", "namedwar", "namedai", "pinai", "safepinai", "pinnolookai", "safepinnolookai"];
    let only = option_env!("PROBE").unwrap_or("");
    for (id, turns) in [("air-germany-surge", 24u32), ("air-byz-surge", 24), ("air-inca-surge", 24)] {
        let (s, me, rec) = game(id);
        let v = player_view(&s, me);
        eprintln!("== {id} T{} army={} enemies={:?}", s.turn, v.units.iter().filter(|u| campaigns::eligible(me, u)).count(), v.cities.iter().filter(|c| c.owner != me && v.at_war(me, c.owner)).map(|c| (&c.name, c.id.0, c.hp, c.walls)).collect::<Vec<_>>());
        for a in arms { run(id, s.clone(), me, turns, a, &rec, &[], None, true); }
    }
    let _ = only;
    let dirs = ["scenarios/war", "scenarios/lab"];
    for d in dirs {
        let mut fs: Vec<_> = std::fs::read_dir(root().join(d)).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
        fs.sort();
        for p in fs {
            let f = ScenarioFile::parse_fixture(&std::fs::read_to_string(&p).unwrap()).unwrap();
            let sum = format!("{:?}", f.objective);
            if d.ends_with("lab") && !sum.contains("Take") && !sum.contains("take") { continue; }
            let start = f.prepare().unwrap();
            let v = player_view(&start, f.seat);
            let foes = v.cities.iter().filter(|c| c.owner != f.seat && v.at_war(f.seat, c.owner)).count();
            eprintln!("== {} T{} foes={foes} obj={} human={:?}", f.id, start.turn, f.objective.summary, f.human.as_ref().map(|h| (h.met, h.turns, h.units_lost)));
            if foes == 0 { eprintln!("  not at war at start"); continue; }
            let n = f.objective.turns.min(24);
            let goal: Vec<CityId> = if f.objective.summary.contains("Take ") { v.cities.iter().filter(|c| c.owner != f.seat && f.objective.summary.contains(c.name.as_str())).map(|c| c.id).collect() } else { vec![] };
            eprintln!("  goal {goal:?}");
            let act = ActiveScenario::new(f.clone(), start.clone());
            for a in ["normal", "front", "frontfix", "fronthome", "frontfixhome", "namedwar", "namedai", "pinai", "safepinai", "pinnolookai", "safepinnolookai"] { run(&f.id, start.clone(), f.seat, n, a, &[], &goal, Some(&act), a == "managed"); }
        }
    }
}
