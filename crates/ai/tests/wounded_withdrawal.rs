//! Wounded defenders beside a threatened city (#482, lead 1 of
//! `docs/learnings/2026-12/02-nonlethal-defensive-sortie.md`).
//!
//! Wounded Byzantine Spearmen stand beside a city with a Mongol Keshig screen next to them.
//! Four Byzantine arms: `Retreat` is Hard with gene `wounded_screen_hold` at 0 (the former
//! default: wounded units step back to the least-exposed tile), `Hold` is the same brain with
//! the Spearmen's first-turn orders replaced by Skip, and `Screen2`/`Screen3` are Hard with the
//! gene at 2 (the default) or 3. After the first turn every arm replans with its own brain from
//! its own view for five turns, each turn through the full `resolve_turn`, with every order set
//! validated. The Mongols are either default Hard (adaptive) or a screen whose Keshigs hold and
//! shoot the weakest Byzantine unit in range while Hard runs the rest.
//!
//! The paired table is an ignored diagnostic:
//! `cargo test --release -p legatum-ai --test wounded_withdrawal -- --ignored --nocapture`.
//! `WW_SALTS` (default 32) sets the paired dice seeds per cell, `WW_LAYOUT` filters layouts by
//! name, and `WW_TRACE=<salt>:<Arm>:<Mode>` prints one run turn by turn.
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
    /// The threatened city, beside which the wounded Spearmen stand.
    city: (i32, i32),
    /// Whether that city is the capital; otherwise the capital is at (11, 2).
    is_capital: bool,
    /// The wounded Spearmen and their HP.
    spears: &'static [((i32, i32), i32)],
    /// The Keshig screen and its HP.
    screen: &'static [((i32, i32), i32)],
    garrison: UnitKind,
}

const ORIGINAL: Layout = Layout {
    name: "west 25/25",
    city: (6, 4),
    is_capital: true,
    spears: &[((5, 4), 25), ((5, 5), 25)],
    screen: &[((4, 5), 100), ((3, 5), 100), ((4, 6), 100)],
    garrison: UnitKind::Horseman,
};

fn layouts() -> Vec<Layout> {
    vec![
        ORIGINAL,
        Layout {
            name: "west 40/40",
            spears: &[((5, 4), 40), ((5, 5), 40)],
            ..ORIGINAL
        },
        Layout {
            name: "west 25/40, screen 70",
            spears: &[((5, 4), 25), ((5, 5), 40)],
            screen: &[((4, 5), 70), ((3, 5), 70), ((4, 6), 70)],
            ..ORIGINAL
        },
        // The original layout rotated around the capital: the threat comes from the south.
        Layout {
            name: "south 30/30",
            spears: &[((5, 5), 30), ((6, 5), 30)],
            screen: &[((6, 6), 100), ((5, 7), 100), ((6, 7), 100)],
            ..ORIGINAL
        },
        // Rotated again: the threat comes from the east, between the capital and its
        // other cities.
        Layout {
            name: "east 25/25",
            spears: &[((7, 4), 25), ((6, 3), 25)],
            screen: &[((7, 3), 100), ((8, 3), 100), ((8, 2), 100)],
            ..ORIGINAL
        },
        // A Spearman, not a Horseman, garrisons the capital.
        Layout {
            name: "west 25/25, spear garrison",
            garrison: UnitKind::Spearman,
            ..ORIGINAL
        },
        // Controls where the city is in less danger: fewer Keshigs, or an ordinary city.
        Layout {
            name: "west 25/25, lone Keshig",
            screen: &[((4, 5), 100)],
            ..ORIGINAL
        },
        Layout {
            name: "west 40/40, two Keshigs",
            spears: &[((5, 4), 40), ((5, 5), 40)],
            screen: &[((4, 5), 100), ((4, 6), 100)],
            ..ORIGINAL
        },
        Layout {
            name: "west 25/25, not the capital",
            is_capital: false,
            ..ORIGINAL
        },
    ]
}

struct Start {
    state: GameState,
    city: CityId,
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
    let byz_cities = if layout.is_capital {
        [city_pos, at(11, 2), at(11, 9)]
    } else {
        [at(11, 2), city_pos, at(11, 9)]
    };
    let mon_cities = [at(1, 1), at(1, 10), at(0, 6)];
    for (owner, cities) in [(BYZ, byz_cities), (MON, mon_cities)] {
        for pos in cities {
            let settler = spawn_unit(&mut state, owner, UnitKind::Settler, pos);
            found_city(&mut state, settler, &mut Vec::new()).unwrap();
            let id = state.cities.values().find(|c| c.pos == pos).unwrap().id;
            state.cities.get_mut(&id).unwrap().population = 3;
            let garrison = if pos == city_pos {
                layout.garrison
            } else {
                UnitKind::Spearman
            };
            spawn_unit(&mut state, owner, garrison, pos);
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
        .map(|&((c, r), hp)| {
            let id = spawn_unit(&mut state, BYZ, UnitKind::Spearman, at(c, r));
            state.units.get_mut(&id).unwrap().hp = hp;
            id
        })
        .collect::<Vec<_>>();
    let screen = layout
        .screen
        .iter()
        .map(|&((c, r), hp)| {
            let id = spawn_unit(&mut state, MON, data::KESHIG_KIND, at(c, r));
            state.units.get_mut(&id).unwrap().hp = hp;
            id
        })
        .collect();
    update_explored(&mut state);
    for s in &spears {
        assert_eq!(state.units[s].pos.distance(city_pos), 1, "{}", layout.name);
    }
    let city = state.cities.values().find(|c| c.pos == city_pos).unwrap();
    assert_eq!(city.is_capital, layout.is_capital, "{}", layout.name);
    Start {
        city: city.id,
        state,
        spears,
        screen,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Arm {
    Retreat,
    Hold,
    /// Gene `wounded_screen_hold` = 2.
    Screen2,
    /// Gene `wounded_screen_hold` = 3.
    Screen3,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    Adaptive,
    Screen,
}

#[derive(Default, Clone, Debug)]
struct Outcome {
    captured: bool,
    spears_alive: usize,
    screen_killed: usize,
    first_moves: Vec<(UnitId, Hex)>,
}

fn byz_brain(arm: Arm) -> ScriptedBrain {
    let mut brain =
        ScriptedBrain::with_difficulty(Faction::Byzantium, AI_SEED, BYZ, AiDifficulty::Hard);
    brain.decisions.wounded_screen_hold = match arm {
        Arm::Screen2 => 2,
        Arm::Screen3 => 3,
        Arm::Retreat | Arm::Hold => 0,
    };
    brain
}

fn unit_orders(brain: &mut ScriptedBrain, state: &GameState, me: PlayerId) -> Vec<Order> {
    brain.orders(&player_view(state, me))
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

const ARMS: [Arm; 4] = [Arm::Retreat, Arm::Hold, Arm::Screen2, Arm::Screen3];

fn order_unit(o: &Order) -> Option<UnitId> {
    legatum_core::rules::units::order_unit(o)
}

fn run(layout: &Layout, salt: u64, arm: Arm, mode: Mode) -> Outcome {
    let start = scenario(layout, salt);
    let mut state = start.state;
    let mut byz = byz_brain(arm);
    let mut mon =
        ScriptedBrain::with_difficulty(Faction::Mongols, AI_SEED, MON, AiDifficulty::Hard);
    let mut out = Outcome::default();
    for turn in 0..TURNS {
        let mut b = unit_orders(&mut byz, &state, BYZ);
        if turn == 0 {
            if arm == Arm::Hold {
                b.retain(|o| order_unit(o).is_none_or(|u| !start.spears.contains(&u)));
                for &s in &start.spears {
                    b.push(Order::SkipUnit { unit: s });
                }
            }
            for &s in &start.spears {
                let dest = b.iter().find_map(|o| match o {
                    Order::MoveUnit { unit, to } if *unit == s => Some(*to),
                    _ => None,
                });
                out.first_moves
                    .push((s, dest.unwrap_or(state.units[&s].pos)));
            }
        }
        let mut m = unit_orders(&mut mon, &state, MON);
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
        if std::env::var("WW_TRACE").is_ok_and(|t| t == format!("{salt}:{arm:?}:{mode:?}")) {
            trace(&state, start.city, &b, &m);
        }
        let (next, _events) = resolve_turn(&state, &BTreeMap::from([(BYZ, b), (MON, m)]));
        state = next;
        update_explored(&mut state);
        if state.cities.get(&start.city).is_none_or(|c| c.owner != BYZ) {
            out.captured = true;
            break;
        }
    }
    out.spears_alive = start
        .spears
        .iter()
        .filter(|s| state.units.get(s).is_some_and(|u| u.owner == BYZ))
        .count();
    out.screen_killed = start
        .screen
        .iter()
        .filter(|k| !state.units.contains_key(k))
        .count();
    out
}

/// `WW_TRACE=<salt>:<Arm>:<Mode>` prints each turn's nearby units and orders (diagnosis only).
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
            "  {:?} {:?} {:?} at {:?} hp {} fort {}",
            u.owner,
            u.id,
            u.kind,
            u.pos.to_offset(),
            u.hp,
            u.fortify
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
    std::env::var("WW_SALTS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(32)
}

#[test]
#[ignore = "paired diagnostic table (#482 lead 1); run with --ignored --nocapture"]
fn wounded_withdrawal_paired_table() {
    let n = salts();
    let only = std::env::var("WW_LAYOUT").ok();
    println!(
        "| Layout | Mode | Arm | City lost /{n} | Spearmen alive (mean) | Screen killed (mean) | Discordant vs Retreat (arm lost only / Retreat lost only) | First moves (salt 0) |"
    );
    println!("|---|---|---|---|---|---|---|---|");
    for layout in layouts() {
        if only.as_deref().is_some_and(|o| !layout.name.contains(o)) {
            continue;
        }
        for mode in [Mode::Adaptive, Mode::Screen] {
            let results: Vec<[Outcome; 4]> = (0..n)
                .map(|salt| ARMS.map(|arm| run(&layout, salt, arm, mode)))
                .collect();
            for (i, arm) in ARMS.into_iter().enumerate() {
                let lost = results.iter().filter(|r| r[i].captured).count();
                let alive: usize = results.iter().map(|r| r[i].spears_alive).sum();
                let killed: usize = results.iter().map(|r| r[i].screen_killed).sum();
                let worse = results
                    .iter()
                    .filter(|r| r[i].captured && !r[0].captured)
                    .count();
                let better = results
                    .iter()
                    .filter(|r| !r[i].captured && r[0].captured)
                    .count();
                let moves: Vec<String> = results[0][i]
                    .first_moves
                    .iter()
                    .map(|(_, h)| format!("{:?}", h.to_offset()))
                    .collect();
                println!(
                    "| {} | {mode:?} | {arm:?} | {lost} | {:.2} | {:.2} | {worse}/{better} | {} |",
                    layout.name,
                    alive as f64 / n as f64,
                    killed as f64 / n as f64,
                    moves.join(" "),
                );
            }
        }
    }
}

/// The default brain's first-turn destinations for the wounded Spearmen (None: no move).
fn first_destinations(layout: &Layout) -> Vec<Option<Hex>> {
    let start = scenario(layout, 0);
    let brain =
        &mut ScriptedBrain::with_difficulty(Faction::Byzantium, AI_SEED, BYZ, AiDifficulty::Hard);
    let orders = unit_orders(brain, &start.state, BYZ);
    assert!(validate_orders(&start.state, BYZ, &orders).is_empty());
    start
        .spears
        .iter()
        .map(|s| {
            orders.iter().find_map(|o| match o {
                Order::MoveUnit { unit, to } if unit == s => Some(*to),
                _ => None,
            })
        })
        .collect()
}

#[test]
fn wounded_spearmen_hold_beside_a_capital_three_keshigs_could_break() {
    assert_eq!(first_destinations(&ORIGINAL), vec![None, None]);
}

#[test]
fn wounded_spearmen_still_recover_when_one_keshig_cannot_break_the_capital() {
    let lone = layouts()
        .into_iter()
        .find(|l| l.name == "west 25/25, lone Keshig")
        .unwrap();
    assert!(first_destinations(&lone).iter().all(Option::is_some));
}

#[test]
fn holding_wounded_spearmen_keeps_the_capital_in_a_seeded_run() {
    // Two 40 HP Spearmen against default Hard, salt 0 (32/32 lost against 0/32 in the table):
    // the former retreat lost the capital, holding keeps it.
    let layout = layouts()
        .into_iter()
        .find(|l| l.name == "west 40/40")
        .unwrap();
    assert!(run(&layout, 0, Arm::Retreat, Mode::Adaptive).captured);
    assert!(!run(&layout, 0, Arm::Screen2, Mode::Adaptive).captured);
}
