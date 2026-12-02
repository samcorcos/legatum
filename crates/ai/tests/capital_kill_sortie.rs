//! Kill attacks out of a capital that the adaptive opponent can still reach (#482, lead 3 of
//! `docs/learnings/2026-12/02-nonlethal-defensive-sortie.md`).
//!
//! Healthy Byzantine Spearmen stand beside their capital with a Mongol Keshig screen next to
//! them; one Keshig (the target) is wounded far enough that Hard's `focus_fire` pass may order a
//! joint kill. Three Byzantine arms: `Hard` is the shipped brain, `Hold` is the same brain with
//! the Spearmen's first-turn orders replaced by Skip, and `Unreached` keeps Hard's first-turn
//! attacks only when no other visible enemy unit could reach the attacker's end tile next turn
//! (its moves plus its range, from Byzantium's own view); otherwise that unit holds too. After
//! the first turn every arm replans with default Hard from its own view for five turns, each turn
//! through the full `resolve_turn`, with every order set validated. The Mongols are either
//! default Hard (adaptive) or a screen whose Keshigs hold and shoot the weakest Byzantine unit in
//! range while Hard runs the rest.
//!
//! The paired table is an ignored diagnostic:
//! `cargo test --release -p legatum-ai --test capital_kill_sortie -- --ignored --nocapture`.
//! `CKS_SALTS` (default 32) sets the paired dice seeds per cell, `CKS_LAYOUT` filters layouts by
//! name, and `CKS_TRACE=<salt>:<Arm>:<Mode>` prints one run turn by turn.
use legatum_ai::{Brain, ScriptedBrain};
use legatum_core::game::{blank_game, spawn_unit};
use legatum_core::rules::cities::found_city;
use legatum_core::state::Map;
use legatum_core::visibility::update_explored;
use legatum_core::*;
use std::collections::BTreeMap;

const BYZ: PlayerId = PlayerId(0);
const MON: PlayerId = PlayerId(1);
const TURNS: u32 = 5;
const AI_SEED: u64 = 7;

fn at(col: i32, row: i32) -> Hex {
    Hex::from_offset(col, row)
}

#[derive(Clone, Copy)]
struct Layout {
    name: &'static str,
    /// The capital, beside which the Spearmen stand.
    city: (i32, i32),
    city_hp: i32,
    /// The Spearmen (all at full HP), each beside the target and within two tiles of the capital.
    spears: &'static [(i32, i32)],
    /// The Keshig screen and its HP; the first is the wounded target.
    screen: &'static [((i32, i32), i32)],
    garrison: UnitKind,
}

const BASE: Layout = Layout {
    name: "west T50",
    city: (6, 4),
    city_hp: 200,
    spears: &[(5, 4), (5, 5)],
    screen: &[((4, 5), 50), ((3, 5), 100), ((4, 6), 100)],
    garrison: UnitKind::Horseman,
};

fn layouts() -> Vec<Layout> {
    vec![
        BASE,
        Layout {
            name: "west T35",
            screen: &[((4, 5), 35), ((3, 5), 100), ((4, 6), 100)],
            ..BASE
        },
        Layout {
            name: "west T20",
            screen: &[((4, 5), 20), ((3, 5), 100), ((4, 6), 100)],
            ..BASE
        },
        Layout {
            name: "west T50, capital 100",
            city_hp: 100,
            ..BASE
        },
        Layout {
            name: "west T35, capital 100",
            city_hp: 100,
            screen: &[((4, 5), 35), ((3, 5), 100), ((4, 6), 100)],
            ..BASE
        },
        Layout {
            name: "west T50, Archer garrison",
            garrison: UnitKind::Archer,
            ..BASE
        },
        Layout {
            name: "west T35, one Spearman",
            spears: &[(5, 5)],
            screen: &[((4, 5), 35), ((3, 5), 100), ((4, 6), 100)],
            ..BASE
        },
        Layout {
            name: "west T50, three Spearmen",
            spears: &[(5, 4), (5, 5), (4, 4)],
            ..BASE
        },
        // The base layout rotated around the capital: the threat comes from the south.
        Layout {
            name: "south T35",
            spears: &[(5, 5), (6, 5)],
            screen: &[((6, 6), 35), ((5, 7), 100), ((6, 7), 100)],
            ..BASE
        },
        // Control: the target stands alone, so nothing can punish the attackers afterwards.
        Layout {
            name: "west T35, lone target",
            screen: &[((4, 5), 35)],
            ..BASE
        },
    ]
}

struct Start {
    state: GameState,
    city: CityId,
    garrison: UnitId,
    spears: Vec<UnitId>,
    screen: Vec<UnitId>,
}

fn scenario(layout: &Layout, salt: u64) -> Start {
    let seed = 9001 + 7919 * salt;
    let mut setup = GameSetup::standard(seed, [Faction::Byzantium, Faction::Mongols]);
    setup.width = 14;
    setup.height = 12;
    setup.turn_limit = None;
    setup.barbarians = false;
    setup.legacy_all_war = true;
    setup.players.truncate(2);
    for (seat, player) in setup.players.iter_mut().enumerate() {
        player.team = TeamId(seat as u8);
        player.is_human = false;
        player.difficulty = AiDifficulty::Hard;
    }
    let mut state = blank_game(&setup, Map::new(14, 12, Terrain::Grassland));
    let city_pos = at(layout.city.0, layout.city.1);
    // The first city founded is the capital.
    let byz_cities = [city_pos, at(11, 2), at(11, 9)];
    let mon_cities = [at(1, 1), at(1, 10), at(0, 6)];
    let mut garrison = None;
    for (owner, cities) in [(BYZ, byz_cities), (MON, mon_cities)] {
        for pos in cities {
            let settler = spawn_unit(&mut state, owner, UnitKind::Settler, pos);
            found_city(&mut state, settler, &mut Vec::new()).unwrap();
            let id = state.cities.values().find(|c| c.pos == pos).unwrap().id;
            state.cities.get_mut(&id).unwrap().population = 3;
            let kind = if pos == city_pos {
                layout.garrison
            } else {
                UnitKind::Spearman
            };
            let unit = spawn_unit(&mut state, owner, kind, pos);
            if pos == city_pos {
                garrison = Some(unit);
            }
        }
    }
    for p in [BYZ, MON] {
        let player = state.player_mut(p);
        player.gold = 100;
        player.faction_goal_done = true;
        for era in 0..=1 {
            player.techs.extend(legatum_core::eras::era_techs(era));
        }
        for i in 0..state.map.len() {
            state.player_mut(p).explored.set(i);
        }
    }
    state.turn = 60;
    let spears = layout
        .spears
        .iter()
        .map(|&(c, r)| spawn_unit(&mut state, BYZ, UnitKind::Spearman, at(c, r)))
        .collect::<Vec<_>>();
    let screen = layout
        .screen
        .iter()
        .map(|&((c, r), hp)| {
            let id = spawn_unit(&mut state, MON, data::KESHIG_KIND, at(c, r));
            state.units.get_mut(&id).unwrap().hp = hp;
            id
        })
        .collect::<Vec<_>>();
    let city = state
        .cities
        .values()
        .find(|c| c.pos == city_pos)
        .unwrap()
        .id;
    state.cities.get_mut(&city).unwrap().hp = layout.city_hp;
    update_explored(&mut state);
    let target = state.units[&screen[0]].pos;
    for s in &spears {
        assert!(
            state.units[s].pos.distance(city_pos) <= 2,
            "{}",
            layout.name
        );
        assert_eq!(state.units[s].pos.distance(target), 1, "{}", layout.name);
    }
    assert!(state.cities[&city].is_capital, "{}", layout.name);
    Start {
        city,
        garrison: garrison.unwrap(),
        state,
        spears,
        screen,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Arm {
    Hard,
    Hold,
    /// Hard's first-turn attacks, kept only where no other visible enemy can reach the
    /// attacker's end tile next turn.
    Unreached,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    Adaptive,
    Screen,
}

#[derive(Default, Clone, Debug)]
struct Outcome {
    captured: bool,
    /// Turn-1 attack orders (melee or ranged) among the Spearmen and the garrison.
    attacks: usize,
    /// Whether the target Keshig died on turn 1.
    target_killed_t1: bool,
    defenders_lost: usize,
    screen_killed: usize,
}

fn order_unit(o: &Order) -> Option<UnitId> {
    legatum_core::rules::units::order_unit(o)
}

/// The tile an attack order leaves its unit on, if the order is an attack on a visible enemy
/// unit: the target's tile for a melee charge (a kill advances it), its own tile for a shot.
fn attack_end(view: &PlayerView, o: &Order) -> Option<(UnitId, Hex, Hex)> {
    let enemy_at = |h: Hex| view.units.iter().any(|u| u.owner != view.me && u.pos == h);
    match *o {
        Order::MoveUnit { unit, to } if enemy_at(to) => Some((unit, to, to)),
        Order::RangedAttack { unit, target } if enemy_at(target) => {
            let pos = view.units.iter().find(|u| u.id == unit)?.pos;
            Some((unit, target, pos))
        }
        _ => None,
    }
}

/// Whether a visible enemy military unit other than the one on `target` could hit `end` next
/// turn (its moves plus its range), from the viewer's own view.
fn reachable(view: &PlayerView, target: Hex, end: Hex) -> bool {
    view.units.iter().any(|u| {
        u.owner != view.me
            && u.military
            && u.pos != target
            && u.pos.distance(end) <= u.max_moves + u.range.max(1)
    })
}

/// Hold and shoot the weakest Byzantine unit this Keshig can legally hit, from the
/// Mongols' own view.
fn screen_order(state: &GameState, k: UnitId) -> Order {
    let view = player_view(state, MON);
    let Some(me) = view.units.iter().find(|u| u.id == k) else {
        return Order::SkipUnit { unit: k };
    };
    let mut targets: Vec<_> = view
        .units
        .iter()
        .filter(|u| u.owner == BYZ && u.military && u.pos.distance(me.pos) <= data::KESHIG_RANGE)
        .map(|u| (u.hp, u.id, u.pos))
        .collect();
    targets.sort();
    for (_, _, pos) in targets {
        let order = Order::RangedAttack {
            unit: k,
            target: pos,
        };
        if validate_orders(state, MON, std::slice::from_ref(&order)).is_empty() {
            return order;
        }
    }
    Order::SkipUnit { unit: k }
}

const ARMS: [Arm; 3] = [Arm::Hard, Arm::Hold, Arm::Unreached];

fn hard(faction: Faction, me: PlayerId) -> ScriptedBrain {
    ScriptedBrain::with_difficulty(faction, AI_SEED, me, AiDifficulty::Hard)
}

/// Byzantium's first-turn orders under `arm`, and how many attacks they keep.
fn first_orders(
    state: &GameState,
    start: &Start,
    arm: Arm,
    brain: &mut ScriptedBrain,
) -> (Vec<Order>, usize) {
    let view = player_view(state, BYZ);
    let mut orders = brain.orders(&view);
    let mut ours = start.spears.clone();
    ours.push(start.garrison);
    let replace = |orders: &mut Vec<Order>, u: UnitId| {
        orders.retain(|o| order_unit(o) != Some(u));
        orders.push(Order::SkipUnit { unit: u });
    };
    match arm {
        Arm::Hard => {}
        Arm::Hold => {
            for &s in &start.spears {
                replace(&mut orders, s);
            }
        }
        Arm::Unreached => {
            let punished: Vec<UnitId> = orders
                .iter()
                .filter_map(|o| attack_end(&view, o))
                .filter(|&(u, target, end)| ours.contains(&u) && reachable(&view, target, end))
                .map(|(u, _, _)| u)
                .collect();
            for u in punished {
                replace(&mut orders, u);
            }
        }
    }
    let attacks = orders
        .iter()
        .filter_map(|o| attack_end(&view, o))
        .filter(|(u, _, _)| ours.contains(u))
        .count();
    (orders, attacks)
}

fn run(layout: &Layout, salt: u64, arm: Arm, mode: Mode) -> Outcome {
    let start = scenario(layout, salt);
    let mut state = start.state.clone();
    let mut byz = hard(Faction::Byzantium, BYZ);
    let mut mon = hard(Faction::Mongols, MON);
    let mut out = Outcome::default();
    for turn in 0..TURNS {
        let b = if turn == 0 {
            let (b, attacks) = first_orders(&state, &start, arm, &mut byz);
            out.attacks = attacks;
            b
        } else {
            byz.orders(&player_view(&state, BYZ))
        };
        let mut m = mon.orders(&player_view(&state, MON));
        if mode == Mode::Screen {
            m.retain(|o| order_unit(o).is_none_or(|u| !start.screen.contains(&u)));
            for &k in &start.screen {
                if state.units.contains_key(&k) {
                    m.push(screen_order(&state, k));
                }
            }
        }
        for (p, o) in [(BYZ, &b), (MON, &m)] {
            let errors = validate_orders(&state, p, o);
            assert!(
                errors.is_empty(),
                "{} salt {salt} {arm:?} {mode:?} turn {turn} {p:?}: {errors:?}",
                layout.name
            );
        }
        if std::env::var("CKS_TRACE").is_ok_and(|t| t == format!("{salt}:{arm:?}:{mode:?}")) {
            trace(&state, start.city, &b, &m);
        }
        let (next, _events) = resolve_turn(&state, &BTreeMap::from([(BYZ, b), (MON, m)]));
        state = next;
        update_explored(&mut state);
        if turn == 0 {
            out.target_killed_t1 = !state.units.contains_key(&start.screen[0]);
        }
        if state.cities.get(&start.city).is_none_or(|c| c.owner != BYZ) {
            out.captured = true;
            break;
        }
    }
    out.defenders_lost = start
        .spears
        .iter()
        .chain([&start.garrison])
        .filter(|s| !state.units.get(s).is_some_and(|u| u.owner == BYZ))
        .count();
    out.screen_killed = start
        .screen
        .iter()
        .filter(|k| !state.units.contains_key(k))
        .count();
    out
}

/// `CKS_TRACE=<salt>:<Arm>:<Mode>` prints each turn's nearby units and orders (diagnosis only).
fn trace(state: &GameState, city: CityId, b: &[Order], m: &[Order]) {
    let Some(c) = state.cities.get(&city) else {
        return;
    };
    println!("turn {} city hp {} owner {:?}", state.turn, c.hp, c.owner);
    for u in state
        .units
        .values()
        .filter(|u| u.kind != UnitKind::Settler && u.pos.distance(c.pos) <= 4)
    {
        println!(
            "  {:?} {:?} {:?} at {:?} hp {}",
            u.owner,
            u.id,
            u.kind,
            u.pos.to_offset(),
            u.hp
        );
    }
    let show = |o: &Order| match o {
        Order::MoveUnit { unit, to } => Some(format!("{unit:?}->{:?}", to.to_offset())),
        Order::RangedAttack { unit, target } => {
            Some(format!("{unit:?} shoots {:?}", target.to_offset()))
        }
        Order::SkipUnit { unit } => Some(format!("{unit:?} holds")),
        Order::BuyItem { city, item } => Some(format!("{city:?} buys {item:?}")),
        _ => None,
    };
    println!("  BYZ: {:?}", b.iter().filter_map(show).collect::<Vec<_>>());
    println!("  MON: {:?}", m.iter().filter_map(show).collect::<Vec<_>>());
}

fn salts() -> u64 {
    std::env::var("CKS_SALTS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(32)
}

#[test]
#[ignore = "paired diagnostic table (#482 lead 3); run with --ignored --nocapture"]
fn capital_kill_sortie_paired_table() {
    let n = salts();
    let only = std::env::var("CKS_LAYOUT").ok();
    println!(
        "| Layout | Mode | Arm | Runs with a turn-1 attack /{n} | Target killed turn 1 /{n} | Capital lost /{n} | Defenders lost (mean) | Screen killed (mean) | Discordant vs Hard (arm lost only / Hard lost only) |"
    );
    println!("|---|---|---|---|---|---|---|---|---|");
    for layout in layouts() {
        if only.as_deref().is_some_and(|o| !layout.name.contains(o)) {
            continue;
        }
        for mode in [Mode::Adaptive, Mode::Screen] {
            let results: Vec<[Outcome; 3]> = (0..n)
                .map(|salt| ARMS.map(|arm| run(&layout, salt, arm, mode)))
                .collect();
            for (i, arm) in ARMS.into_iter().enumerate() {
                let count =
                    |f: &dyn Fn(&[Outcome; 3]) -> bool| results.iter().filter(|r| f(r)).count();
                let mean = |f: &dyn Fn(&Outcome) -> usize| {
                    results.iter().map(|r| f(&r[i])).sum::<usize>() as f64 / n as f64
                };
                println!(
                    "| {} | {mode:?} | {arm:?} | {} | {} | {} | {:.2} | {:.2} | {}/{} |",
                    layout.name,
                    count(&|r| r[i].attacks > 0),
                    count(&|r| r[i].target_killed_t1),
                    count(&|r| r[i].captured),
                    mean(&|o| o.defenders_lost),
                    mean(&|o| o.screen_killed),
                    count(&|r| r[i].captured && !r[0].captured),
                    count(&|r| !r[i].captured && r[0].captured),
                );
            }
        }
    }
}

fn layout(name: &str) -> Layout {
    layouts().into_iter().find(|l| l.name == name).unwrap()
}

#[test]
fn every_layout_builds_and_default_hard_orders_are_valid() {
    for l in layouts() {
        let start = scenario(&l, 0);
        let orders = hard(Faction::Byzantium, BYZ).orders(&player_view(&start.state, BYZ));
        assert!(
            validate_orders(&start.state, BYZ, &orders).is_empty(),
            "{}",
            l.name
        );
        assert_eq!(start.state.cities[&start.city].hp, l.city_hp, "{}", l.name);
    }
}

#[test]
fn hard_attacks_a_wounded_keshig_and_unreached_holds_only_when_others_can_punish() {
    // At target HP 35 Hard's `focus_fire` orders a turn-1 attack; with the rest of the screen
    // in reach the Unreached arm drops it, and with the target alone it keeps it.
    let screened = layout("west T35");
    let lone = layout("west T35, lone target");
    let attacks = |l: &Layout, arm| {
        let start = scenario(l, 0);
        let state = start.state.clone();
        first_orders(&state, &start, arm, &mut hard(Faction::Byzantium, BYZ)).1
    };
    assert!(attacks(&screened, Arm::Hard) > 0);
    assert_eq!(attacks(&screened, Arm::Unreached), 0);
    assert_eq!(attacks(&screened, Arm::Hold), 0);
    assert!(attacks(&lone, Arm::Unreached) > 0);
}
