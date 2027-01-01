//! Diagnosis harness for #4919 (evidence only, not merged). See PLAN.md.
use legatum_core::{
    CityId, GameState, Hex, Order, PlayerId, PlayerView, ProductionItem, UnitId, data, events::Attacker,
    events::Event, forecast, player_view, resolve_turn, rules::units::order_unit, validate_orders,
};
use legatum_wasm::scenario::{ScenarioFile, decode_state_unchecked};
use legatum_wasm::session::{BrainKind, Session};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
type Orders = BTreeMap<PlayerId, Vec<Order>>;

const TURNS: u32 = 30;
const AFTER: u32 = 5;
const LEAD: u32 = 3;

fn root() -> std::path::PathBuf {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../..").into()
}
fn load(id: &str) -> GameState {
    let games = root().join(format!("tools/sim/fixtures/human-games/{id}.json"));
    let mut s = if games.exists() {
        let mut f: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(games).unwrap()).unwrap();
        decode_state_unchecked(&serde_json::from_value(f["state"].take()).unwrap()).unwrap()
    } else {
        let d = if id.starts_with("war-") { "war" } else { "lab" };
        let t = std::fs::read_to_string(root().join(format!("scenarios/{d}/{id}.json"))).unwrap();
        ScenarioFile::parse_fixture(&t).unwrap().prepare().unwrap()
    };
    // Every seat is the AI's own play.
    for i in 0..s.players.len() {
        if !s.players[i].id.is_barbarian() {
            s.players[i].is_human = false;
        }
    }
    for p in &mut s.setup.players {
        p.is_human = false;
    }
    s
}
fn session(s: GameState) -> Session {
    let mut x = Session::from_state(s, |_| BrainKind::Scripted);
    x.history = None;
    x
}
fn acts(o: &Order) -> Option<UnitId> {
    match *o {
        Order::AirStrike { plane, .. }
        | Order::Rebase { plane, .. }
        | Order::AirHeal { plane }
        | Order::AirRecon { plane, .. }
        | Order::UpgradeAircraft { plane, .. } => Some(plane),
        Order::PromoteUnit { .. } | Order::RenameUnit { .. } => None,
        _ => order_unit(o),
    }
}
fn replace(os: &mut Vec<Order>, unit: UnitId, new: Option<Order>) {
    os.retain(|o| acts(o) != Some(unit));
    os.extend(new);
}
fn occupied(s: &GameState, c: CityId, p: PlayerId) -> bool {
    s.cities.get(&c).is_some_and(|c| {
        c.owner == p && c.occupied_from.is_some_and(|f| s.player(f).alive && s.at_war(p, f))
    })
}

#[derive(Clone, Debug)]
struct Loss {
    city: CityId,
    p: PlayerId,
    took: Option<u32>,
    lost: u32,
}

fn fighters(v: &PlayerView, os: &mut Vec<Order>, at: Hex, used: &mut BTreeSet<UnitId>, n: &mut Notes) {
    let pos = |c: CityId| v.cities.iter().find(|x| x.id == c).map(|c| c.pos);
    let (mut cover, mut far) = (vec![], vec![]);
    for a in v.aircraft.iter().filter(|a| a.owner == v.me && data::is_fighter(a.kind)) {
        let r = data::fighter_guard_radius(a.kind);
        if pos(a.city).is_some_and(|h| h.distance(at) <= r) {
            cover.push(a.id)
        } else {
            far.push((a.id, r, a.hp))
        }
    }
    n.cover = n.cover.max(cover.len());
    n.fighters = n.fighters.max(cover.len() + far.len());
    for id in cover {
        used.insert(id);
        replace(os, id, None);
    }
    far.sort_by_key(|x| (-x.2, x.0));
    let cap = |c: CityId| v.aircraft.iter().filter(|a| a.city == c).count();
    let mut sent = 0;
    let mut room: BTreeMap<CityId, usize> = BTreeMap::new();
    for (id, r, hp) in far {
        if sent == 2 || hp < 40 {
            break;
        }
        let mut bases: Vec<_> = v
            .cities
            .iter()
            .filter(|c| {
                c.owner == v.me
                    && c.occupied_from.is_none()
                    && c.pos.distance(at) <= r
                    && cap(c.id) + room.get(&c.id).copied().unwrap_or(0) < data::AIR_BASE_CAP
            })
            .collect();
        bases.sort_by_key(|c| (c.pos.distance(at), c.id));
        if let Some(b) = bases.first() {
            *room.entry(b.id).or_default() += 1;
            used.insert(id);
            replace(os, id, Some(Order::Rebase { plane: id, to: b.id }));
            sent += 1;
            n.rebased += 1;
        }
    }
}
fn relief(v: &PlayerView, os: &mut Vec<Order>, at: Hex, want: usize, used: &mut BTreeSet<UnitId>, n: &mut Notes) {
    let danger = |h: Hex| {
        v.units
            .iter()
            .any(|u| v.at_war(v.me, u.owner) && u.military && u.pos.distance(h) <= 3)
    };
    let mut c: Vec<_> = v
        .units
        .iter()
        .filter(|u| {
            u.owner == v.me
                && u.military
                && u.pos != at
                && u.hp >= 40
                && u.occupation_lock.is_none()
                && !used.contains(&u.id)
                && u.pos.distance(at) <= 8
                && !(v.cities.iter().any(|c| c.owner == v.me && c.pos == u.pos) && danger(u.pos))
        })
        .collect();
    c.sort_by_key(|u| (u.pos.distance(at), -(u.hp * u.strength), u.id));
    n.near = n.near.max(c.len());
    for u in c.into_iter().take(want) {
        used.insert(u.id);
        n.relief += 1;
        if u.pos.distance(at) == 1 {
            n.beside += 1;
        }
        replace(os, u.id, Some(Order::MoveUnit { unit: u.id, to: at }));
    }
}
fn guns(v: &PlayerView, os: &mut Vec<Order>, at: Hex, used: &mut BTreeSet<UnitId>, n: &mut Notes) {
    let mut t: Vec<_> = v
        .units
        .iter()
        .filter(|u| v.at_war(v.me, u.owner) && u.military && u.pos.distance(at) <= 4)
        .collect();
    t.sort_by_key(|u| (u.ranged == 0, u.pos.distance(at), u.hp, u.id));
    n.targets = n.targets.max(t.len());
    for e in t {
        let mut left = e.hp;
        for a in v.aircraft.iter().filter(|a| a.owner == v.me) {
            if left <= 0 {
                break;
            }
            if used.contains(&a.id) {
                continue;
            }
            if let Some(f) = forecast::forecast_air_strike(v, a.id, e.pos) {
                left -= f.expected_damage_to_defender;
                used.insert(a.id);
                n.strikes += 1;
                replace(os, a.id, Some(Order::AirStrike { plane: a.id, target: e.pos }));
            }
        }
        for u in v.units.iter().filter(|u| u.owner == v.me && u.military) {
            if left <= 0 {
                break;
            }
            let d = u.pos.distance(e.pos);
            if used.contains(&u.id) || u.occupation_lock.is_some() {
                continue;
            }
            let shot = u.ranged > 0 && d <= u.range;
            if !shot && !(data::attacks_in_melee(u.kind) && d <= 2) {
                continue;
            }
            if let Some(f) = forecast::forecast_attack(v, u.id, e.pos) {
                if f.expected_damage_to_attacker >= u.hp {
                    continue;
                }
                left -= f.expected_damage_to_defender;
                used.insert(u.id);
                n.strikes += 1;
                let o = if shot {
                    Order::RangedAttack { unit: u.id, target: e.pos }
                } else {
                    Order::MoveUnit { unit: u.id, to: e.pos }
                };
                replace(os, u.id, Some(o));
            }
        }
    }
}
fn mend(v: &PlayerView, os: &mut Vec<Order>, at: Hex, n: &mut Notes) {
    for u in v.units.iter().filter(|u| u.owner == v.me && u.pos == at && u.military) {
        if let Some([perk, _]) = u.promotion_choices {
            if !os.iter().any(|o| matches!(o, Order::PromoteUnit { unit, .. } if *unit == u.id)) {
                os.push(Order::PromoteUnit { unit: u.id, perk });
                n.mends += 1;
            }
        }
        if !os.iter().any(|o| matches!(o, Order::UpgradeUnit { unit } if *unit == u.id)) {
            let mut w = os.clone();
            replace(&mut w, u.id, Some(Order::UpgradeUnit { unit: u.id }));
            n.upgrade_tries.push(w);
        }
    }
}

#[derive(Default, Debug, Clone)]
struct Notes {
    cover: usize,
    fighters: usize,
    rebased: usize,
    near: usize,
    relief: usize,
    beside: usize,
    targets: usize,
    strikes: usize,
    mends: usize,
    refused: BTreeMap<String, usize>,
    swap: String,
    upgrade_tries: Vec<Vec<Order>>,
}

/// Change `p`'s orders for these cities. Everything comes from `p`'s view; refused orders are dropped.
fn edit(s: &GameState, p: PlayerId, cities: &[Hex], arm: &str, all: &mut Orders, n: &mut Notes) {
    let v = player_view(s, p);
    let old = all.entry(p).or_default().clone();
    let mut os = old.clone();
    let mut used: BTreeSet<UnitId> = old
        .iter()
        .filter(|o| match o {
            Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. } => {
                cities.contains(to) && !s.cities.values().any(|c| c.pos == *to && c.owner == p)
            }
            _ => false,
        })
        .filter_map(acts)
        .collect();
    for &at in cities {
        // '?': act only while the owner sees an enemy soldier within four tiles.
        if arm.contains('?')
            && !v.units.iter().any(|u| v.at_war(p, u.owner) && u.military && u.pos.distance(at) <= 4)
        {
            continue;
        }
        if arm.contains('M') {
            mend(&v, &mut os, at, n);
            for w in std::mem::take(&mut n.upgrade_tries) {
                if validate_orders(s, p, &w).len() <= validate_orders(s, p, &os).len() {
                    os = w;
                    n.mends += 1;
                }
            }
        }
        if arm.contains('F') {
            fighters(&v, &mut os, at, &mut used, n);
        }
        if arm.contains('R') {
            relief(&v, &mut os, at, if arm.contains('4') { 4 } else { 2 }, &mut used, n);
        }
        if arm.contains('G') {
            guns(&v, &mut os, at, &mut used, n);
        }
    }
    for _ in 0..8 {
        let bad: Vec<_> = validate_orders(s, p, &os)
            .into_iter()
            .filter(|e| !old.contains(&os[e.index]))
            .collect();
        if bad.is_empty() {
            break;
        }
        let drop: BTreeSet<_> = bad.iter().map(|e| e.index).collect();
        for e in bad {
            *n.refused.entry(e.message).or_default() += 1;
        }
        let mut i = 0;
        os.retain(|_| {
            i += 1;
            !drop.contains(&(i - 1))
        });
    }
    all.insert(p, os);
}

/// The capture turn: let the strongest unit that can also take the city take it. Tried in the engine.
fn stronger(s: &GameState, p: PlayerId, c: CityId, all: &mut Orders, n: &mut Notes) {
    let at = s.cities[&c].pos;
    let guard = |t: &GameState| {
        (t.cities.get(&c).is_some_and(|c| c.owner == p))
            .then(|| {
                t.units
                    .values()
                    .find(|u| u.pos == at && u.owner == p && data::unit_stats(u.kind).military)
                    .map(|u| (u.id, u.kind, u.hp, u.hp * data::unit_stats(u.kind).strength))
            })
            .flatten()
    };
    let Some(was) = guard(&resolve_turn(s, all).0) else {
        n.swap = "no capture".into();
        return;
    };
    let mut best = (was.3, None, was);
    for u in s.units.values().filter(|u| {
        u.owner == p
            && u.id != was.0
            && u.pos.distance(at) <= 4
            && data::attacks_in_melee(u.kind)
            && u.hp * data::unit_stats(u.kind).strength > was.3
    }) {
        for hold in [true, false] {
            let mut t = all.clone();
            let os = t.get_mut(&p).unwrap();
            replace(os, u.id, Some(Order::MoveUnit { unit: u.id, to: at }));
            if hold {
                replace(os, was.0, Some(Order::SkipUnit { unit: was.0 }));
            }
            if let Some(g) = guard(&resolve_turn(s, &t).0) {
                if g.3 > best.0 {
                    best = (g.3, Some(t), g);
                }
            }
        }
    }
    n.swap = format!("{:?} hp{} -> {:?} hp{}", was.1, was.2, best.2.1, best.2.2);
    match best.1 {
        Some(t) => *all = t,
        None => n.swap = format!("none better than {:?} hp{}", was.1, was.2),
    }
}
fn delay(s: &GameState, p: PlayerId, at: Hex, all: &mut Orders) {
    let os = all.entry(p).or_default();
    let mut stop: BTreeSet<UnitId> = os
        .iter()
        .filter(|o| match o {
            Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. } => *to == at,
            _ => false,
        })
        .filter_map(acts)
        .collect();
    stop.extend(
        s.units.values().filter(|u| {
            u.owner == p
                && (u.goto == Some(at)
                    || u.attack_target.and_then(|t| s.units.get(&t)).is_some_and(|t| t.pos == at))
        })
        .filter(|u| !os.iter().any(|o| acts(o) == Some(u.id)))
        .map(|u| u.id),
    );
    for u in stop {
        replace(os, u, Some(Order::SkipUnit { unit: u }));
    }
}

fn army(s: &GameState, p: PlayerId) -> i32 {
    s.units
        .values()
        .filter(|u| u.owner == p)
        .map(|u| u.hp * data::unit_stats(u.kind).strength / 100)
        .sum()
}

/// One line a turn for an occupied city: garrison, hits, sight, friends, cover.
fn describe(out: &mut String, b: &GameState, a: &GameState, ev: &[Event], c: CityId, p: PlayerId) {
    let v = player_view(b, p);
    let city = &b.cities[&c];
    let at = city.pos;
    let guard: Vec<_> = b
        .units
        .values()
        .filter(|u| u.pos == at && u.owner == p && data::unit_stats(u.kind).military)
        .map(|u| format!("{:?} hp{} L{}", u.kind, u.hp, v.units.iter().find(|x| x.id == u.id).map_or(0, |x| x.level)))
        .collect();
    let friends = |r: i32| {
        b.units
            .values()
            .filter(|u| u.owner == p && data::unit_stats(u.kind).military && u.pos != at && u.pos.distance(at) <= r)
            .count()
    };
    let cover = b
        .aircraft
        .iter()
        .filter(|x| {
            b.cities.get(&x.city).is_some_and(|k| {
                k.owner == p && data::is_fighter(x.kind) && k.pos.distance(at) <= data::fighter_guard_radius(x.kind)
            })
        })
        .count();
    let mut hits = vec![];
    for e in ev {
        if let Event::Battle {
            attacker: Attacker::Unit(id),
            attacker_owner,
            at: h,
            attacker_at,
            damage_to_defender,
            defender_hp_after,
            ranged,
            air_strike,
            defender,
            ..
        } = e
        {
            if *h != at || *attacker_owner == p {
                continue;
            }
            let kind = b
                .units
                .get(id)
                .map(|u| u.kind)
                .or_else(|| b.aircraft.iter().find(|x| x.id == *id).map(|x| x.kind));
            let from = attacker_at.or_else(|| b.units.get(id).map(|u| u.pos));
            let seen = v.units.iter().any(|u| u.id == *id);
            let base = from.is_some_and(|f| v.cities.iter().any(|k| k.pos == f));
            let what = if *air_strike { "AIR" } else if *ranged { "GUN" } else { "MELEE" };
            let target = match defender {
                legatum_core::events::Defender::City { .. } => "city".to_string(),
                legatum_core::events::Defender::Unit { unit_kind, .. } => format!("{unit_kind:?}"),
            };
            hits.push(format!(
                "{what} {}@{} {} -{damage_to_defender} {target}->{defender_hp_after}",
                kind.map_or("?".into(), |k| format!("{k:?}")),
                from.map_or(-1, |f| f.distance(at)),
                if seen { "seen" } else if *air_strike && base { "base-known" } else { "UNSEEN" },
            ));
        }
    }
    let foes = v
        .units
        .iter()
        .filter(|u| v.at_war(p, u.owner) && u.military && u.pos.distance(at) <= 4)
        .count();
    let _ = writeln!(
        out,
        "    T{} {} guard={guard:?} walls={} hp={} friends2={} friends4={} cover={cover} seenfoes4={foes} hits={hits:?} now={:?}",
        b.turn,
        city.name,
        city.walls_hp(),
        city.hp,
        friends(2),
        friends(4),
        a.cities.get(&c).map(|c| c.owner.0)
    );
}

/// Play on. `edit_from` and the arm change p's orders. Returns the session and the baseline's losses.
fn turn(sess: &mut Session, f: impl FnOnce(&GameState, &mut Orders)) -> (GameState, Vec<Event>) {
    let b = sess.state.clone();
    let mut os = sess.ai_orders();
    f(&b, &mut os);
    let ev = sess.step(&os);
    (b, ev)
}

fn baseline(id: &str, seed: u64, out: &mut String) -> (Vec<Loss>, usize) {
    let mut s = load(id);
    s.setup.seed = s.setup.seed.wrapping_add(seed * 1_000_003);
    let mut sess = session(s);
    let mut took: BTreeMap<(CityId, PlayerId), u32> = BTreeMap::new();
    let (mut losses, mut caps) = (vec![], 0);
    for _ in 0..TURNS {
        if sess.state.finished {
            break;
        }
        let (b, ev) = turn(&mut sess, |_, _| {});
        let a = &sess.state;
        for (&c, k) in &b.cities {
            let p = k.owner;
            if occupied(&b, c, p) {
                describe(out, &b, a, &ev, c, p);
                let gone = a.cities.get(&c).is_none_or(|x| x.owner != p);
                let f = k.occupied_from.unwrap();
                // Razed by its holder: the city is gone and its garrison is not.
                let razed = !a.cities.contains_key(&c)
                    && b.units.values().any(|u| u.pos == k.pos && u.owner == p && a.units.contains_key(&u.id));
                if gone && a.at_war(p, f) && !razed {
                    let l = Loss { city: c, p, took: took.get(&(c, p)).copied(), lost: b.turn };
                    let _ = writeln!(
                        out,
                        "  LOSS {id} {} holder={:?} took={:?} lost=T{} to={:?}",
                        k.name,
                        b.player(p).faction,
                        l.took,
                        l.lost,
                        a.cities.get(&c).map(|x| a.player(x.owner).faction)
                    );
                    losses.push(l);
                } else if gone || !occupied(a, c, p) {
                    let _ = writeln!(out, "  ENDED {} T{} {}", k.name, b.turn, if razed { "razed" } else if gone { "Peace, given back" } else { "kept: Peace or its old owner is dead" });
                }
            }
        }
        for (&c, k) in &a.cities {
            if b.cities.get(&c).is_some_and(|x| x.owner != k.owner) && occupied(a, c, k.owner) {
                caps += 1;
                took.insert((c, k.owner), b.turn);
                let _ = writeln!(out, "  TAKE {} by {:?} T{}", k.name, a.player(k.owner).faction, b.turn);
            }
        }
    }
    let still = sess.state.cities.iter().filter(|(c, k)| occupied(&sess.state, **c, k.owner)).count();
    let _ = writeln!(out, "STILL {id} {still}");
    let _ = writeln!(out, "BASE {id} seed={seed} captures={caps} losses={} last=T{}", losses.len(), sess.state.turn);
    (losses, caps)
}

fn replay(id: &str, l: &Loss, arm: &str, reply: u64, out: &mut String) {
    let first = load(id).turn;
    let at_capture = matches!(arm, "S" | "D") || arm.contains('^');
    let start = if at_capture {
        match l.took {
            Some(t) => t,
            None => {
                let _ = writeln!(out, "ARM {id} {} {} {arm} {reply} none", l.city.0, l.lost);
                return;
            }
        }
    } else {
        l.took.map_or(first, |t| t + 1).max(l.lost.saturating_sub(LEAD)).max(first)
    };
    // The control branches where its arm does.
    let at_capture = at_capture || arm == "C0";
    let (start, arm) = if arm == "C0" { (l.took.unwrap_or(first), "C") } else { (start, arm) };
    let mut sess = session(load(id));
    while sess.state.turn < start {
        turn(&mut sess, |_, _| {});
    }
    if reply > 0 {
        let mut s = sess.state.clone();
        s.setup.seed = s.setup.seed.wrapping_add(reply * 1_000_003);
        sess = session(s);
    }
    let mut n = Notes::default();
    let mut fell = None;
    while sess.state.turn <= l.lost + AFTER && !sess.state.finished {
        let t = sess.state.turn;
        let (b, _) = turn(&mut sess, |b, os| {
            let at = b.cities.get(&l.city).map(|c| c.pos);
            match arm {
                "S" if t == start => stronger(b, l.p, l.city, os, &mut n),
                "D" if t < start + 3 => delay(b, l.p, at.unwrap(), os),
                "C" | "S" | "D" => {}
                _ if occupied(b, l.city, l.p) || (t == start && at_capture) => edit(b, l.p, &[at.unwrap()], arm, os, &mut n),
                _ => {}
            }
        });
        let held = |s: &GameState| s.cities.get(&l.city).is_some_and(|c| c.owner == l.p);
        if held(&b) && !held(&sess.state) && fell.is_none() {
            fell = Some(t);
        }
    }
    let s = &sess.state;
    let held = s.cities.get(&l.city).is_some_and(|c| c.owner == l.p);
    let other = s.cities.values().filter(|c| c.owner == l.p && c.id != l.city).count();
    n.upgrade_tries.clear();
    let _ = writeln!(
        out,
        "ARM {id} {} {} {} {arm}{} {reply} held={} fell={fell:?} other={other} army={} start={start} {n:?}",
        l.city.0,
        l.p.0,
        l.lost,
        if at_capture { "@take" } else { "" },
        u8::from(held),
        army(s, l.p)
    );
}

/// Walls, purchases and taking the garrison out: what the validator says each turn a city is occupied.
fn refusals(id: &str, l: &Loss, out: &mut String) {
    let mut sess = session(load(id));
    let mut said: BTreeMap<String, usize> = BTreeMap::new();
    while sess.state.turn <= l.lost {
        let s = &sess.state;
        if occupied(s, l.city, l.p) {
            let item = ProductionItem::Building { building: legatum_core::BuildingKind::Walls };
            let at = s.cities[&l.city].pos;
            let mut tries = vec![
                ("buy Walls", Order::BuyItem { city: l.city, item: item.clone() }),
                ("build Walls", Order::SetProduction { city: l.city, item }),
            ];
            if let Some(u) = s.units.values().find(|u| u.pos == at && u.owner == l.p) {
                for h in at.neighbors() {
                    tries.push(("garrison leaves", Order::MoveUnit { unit: u.id, to: h }));
                }
            }
            for (what, o) in tries {
                let e = validate_orders(s, l.p, &[o]);
                *said
                    .entry(format!("{what}: {}", e.first().map_or("ALLOWED".into(), |e| e.message.clone())))
                    .or_default() += 1;
            }
        }
        turn(&mut sess, |_, _| {});
    }
    let _ = writeln!(out, "REFUSED {id} {} {} {said:?}", l.city.0, l.lost);
}

fn each<T: Send + Sync, R: Send>(jobs: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(BTreeMap::new());
    std::thread::scope(|sc| {
        for _ in 0..std::env::var("HOLD_N").map_or(2, |n| n.parse().unwrap()) {
            std::thread::Builder::new()
                .stack_size(64 << 20)
                .spawn_scoped(sc, || {
                    loop {
                        let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(j) = jobs.get(k) else { break };
                        let r = f(j);
                        done.lock().unwrap().insert(k, r);
                    }
                })
                .unwrap();
        }
    });
    done.into_inner().unwrap().into_values().collect()
}

/// The rule with no hindsight: every city this empire holds as occupied, from the first turn on.
fn rule(id: &str, p: PlayerId, arm: &str, seed: u64, out: &mut String) {
    let mut s = load(id);
    s.setup.seed = s.setup.seed.wrapping_add(seed * 1_000_003);
    let mut sess = session(s);
    let mut n = Notes::default();
    let (mut took, mut lost, mut own, mut razed) = (0, 0, 0, 0);
    for _ in 0..TURNS {
        if sess.state.finished {
            break;
        }
        let (b, _) = turn(&mut sess, |b, os| {
            let at: Vec<Hex> =
                b.cities.values().filter(|c| occupied(b, c.id, p)).map(|c| c.pos).collect();
            if arm == "N" {
                // #4845's trial dropped its seat's diplomatic orders; does that alone lose cities?
                os.entry(p).or_default().retain(|o| {
                    !matches!(
                        o,
                        Order::DeclareWar { .. }
                            | Order::BreakTreaty { .. }
                            | Order::ProposeTreaty { .. }
                            | Order::ProposeSettlement { .. }
                            | Order::Coalition { .. }
                            | Order::RespondToProposal { .. }
                            | Order::WithdrawProposal { .. }
                            | Order::GiveGold { .. }
                            | Order::BuyCity { .. }
                            | Order::PursueMission { .. }
                    )
                });
            } else if arm != "C" && !at.is_empty() {
                edit(b, p, &at, arm, os, &mut n);
            }
        });
        let a = &sess.state;
        for (c, k) in &b.cities {
            let gone = a.cities.get(c).is_none_or(|x| x.owner != p);
            if k.owner == p && gone {
                let alive = b
                    .units
                    .values()
                    .any(|u| u.pos == k.pos && u.owner == p && a.units.contains_key(&u.id));
                if !occupied(&b, *c, p) {
                    own += 1;
                } else if !a.cities.contains_key(c) && alive {
                    razed += 1;
                } else if a.at_war(p, k.occupied_from.unwrap()) {
                    lost += 1;
                }
            }
        }
        took += a
            .cities
            .keys()
            .filter(|c| occupied(a, **c, p) && b.cities.get(c).is_some_and(|x| x.owner != p))
            .count();
    }
    let s = &sess.state;
    let cities = s.cities.values().filter(|c| c.owner == p).count();
    let _ = writeln!(
        out,
        "RULE {id} {:?} {arm} {seed} took={took} lost={lost} own={own} razed={razed} cities={cities} army={} relief={} refused={:?}",
        s.player(p).faction,
        army(s, p),
        n.relief,
        n.refused
    );
}

/// Jobs from a file, one a line: `id city owner took lost arm reply`, or `rule id owner arm seed`.
#[test]
#[ignore = "diagnosis"]
fn jobs() {
    let t = std::fs::read_to_string(std::env::var("HOLD_JOBS").unwrap()).unwrap();
    let jobs: Vec<Vec<String>> =
        t.lines().map(|l| l.split(' ').map(Into::into).collect()).collect();
    for o in each(&jobs, |j| {
        let mut o = String::new();
        let n = |i: usize| j[i].parse::<u32>().unwrap();
        if j[0] == "rule" {
            let p = load(&j[1]).players.iter().find(|p| format!("{:?}", p.faction) == j[2]).unwrap().id;
            rule(&j[1], p, &j[3], n(4) as u64, &mut o);
        } else {
            let l = Loss { city: CityId(n(1)), p: PlayerId(n(2) as u8), took: j[3].parse().ok(), lost: n(4) };
            replay(&j[0], &l, &j[5], n(6) as u64, &mut o);
        }
        o
    }) {
        print!("{o}");
    }
}

#[test]
#[ignore = "diagnosis"]
fn captured_cities_lost_again() {
    let ids: Vec<String> = std::env::var("HOLD_POS").unwrap().split(',').map(Into::into).collect();
    let arms = std::env::var("HOLD_ARMS").unwrap_or_default();
    let base = each(&ids, |id| {
        let mut o = String::new();
        let (l, _) = baseline(id, 0, &mut o);
        (id.clone(), l, o)
    });
    let mut jobs = vec![];
    for (id, l, o) in base {
        println!("POSITION {id}");
        print!("{o}");
        for l in l {
            for a in arms.split(',').filter(|a| !a.is_empty()) {
                for r in 0..if a == "W" { 1 } else { 3 } {
                    jobs.push((id.clone(), l.clone(), a.to_string(), r));
                }
            }
        }
    }
    for o in each(&jobs, |(id, l, a, r)| {
        let mut o = String::new();
        if a == "W" {
            refusals(id, l, &mut o)
        } else {
            replay(id, l, a, *r, &mut o)
        }
        o
    }) {
        print!("{o}");
    }
}
