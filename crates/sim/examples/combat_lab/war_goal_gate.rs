// War goals (#4845), Test A items 4 and 5: fixed battles, and Hills and river at twice the strength.
use super::*;
use legatum_ai::war_goal::{ArmyGoal, army_orders};
use legatum_core::{player_view, rules::units::order_unit};
use std::collections::BTreeSet;

fn goal_orders(s: &GameState, city: legatum_core::CityId, army: &[UnitId]) -> Vec<Order> {
legatum_ai::war_goal::OPT.set(std::env::var("WG_OPT").ok().and_then(|x| x.parse().ok()).unwrap_or(0)); // DEV
    let army: BTreeSet<_> = army
        .iter()
        .copied()
        .filter(|u| s.units.contains_key(u))
        .collect();
    let goal = ArmyGoal {
        target: Some(city),
        open: BTreeSet::from([city]),
    };
    let orders = army_orders(&player_view(s, PlayerId(0)), &army, goal, &[]);
    assert!(
        orders
            .iter()
            .all(|o| order_unit(o).is_some_and(|u| army.contains(&u)))
    );
    orders
}

/// Turns to take the city (None: held to the limit) and units lost.
fn fight(
    mut s: GameState,
    city: legatum_core::CityId,
    army: &[UnitId],
    relief: Option<Era>,
    economy: bool,
) -> (Option<u32>, usize) {
    let enemy = PlayerId(1);
    let normal = ScriptedBrain::with_difficulty(Faction::India, 4171, enemy, AiDifficulty::Normal);
    let mut spender =
        ScriptedBrain::with_difficulty(Faction::India, 4171, enemy, AiDifficulty::Normal);
    let lost = |s: &GameState| army.iter().filter(|u| !s.units.contains_key(u)).count();
    for turn in 1..=LIMIT {
        if turn == 3
            && let Some(era) = relief
        {
            for row in [CITY_ROW - 1, CITY_ROW + 1] {
                spawn_unit(&mut s, enemy, era.melee(), Hex::from_offset(CITY_COL + 2, row));
            }
        }
        let theirs = player_view(&s, enemy);
        if economy {
            let build: Vec<_> = spender
                .orders(&theirs)
                .into_iter()
                .filter(|o| {
                    matches!(o,
                    Order::SetProduction { city: id, .. } | Order::SetProductionQueue { city: id, .. }
                    | Order::BuyItem { city: id, .. } if *id == city)
                })
                .collect();
            legatum_core::rules::cities::apply_city_orders(&mut s, enemy, &build, &mut Vec::new());
        }
        let ours = goal_orders(&s, city, army);
        (s, _) = resolve_tactical_turn(
            &s,
            &BTreeMap::from([
                (PlayerId(0), ours),
                (enemy, normal.tactical_orders(&theirs, None)),
            ]),
        );
        if s.cities.get(&city).is_none_or(|c| c.owner == PlayerId(0)) {
            return (Some(turn), lost(&s));
        }
        if lost(&s) == army.len() {
            break;
        }
    }
    (None, lost(&s))
}

fn attackers(s: &GameState) -> Vec<UnitId> {
    s.units_of(PlayerId(0))
        .filter(|u| {
            !s.cities
                .values()
                .any(|c| c.is_capital && c.pos == u.pos)
        })
        .map(|u| u.id)
        .collect()
}

#[test]
fn war_goal_takes_the_seven_attack_battles() {
    let mut held = vec![];
    for (name, n, garrison, ground) in [
        ("clear", 8, 1, Ground::Flat),
        ("even", 3, 3, Ground::Flat),
        ("relief", 5, 2, Ground::Flat),
        ("blockers", 8, 1, Ground::Flat),
        ("hills", 8, 1, Ground::Hills),
        ("river", 8, 1, Ground::River),
        ("march", 8, 1, Ground::Flat),
    ] {
        let cell = Cell {
            era: Era::Classical,
            faction: "generic".into(),
            mix: Mix::Mixed,
            n,
            walls: name == "relief",
            fort: 0,
            garrison,
            garrison_ranged: false,
            city_hp: data::CITY_HP,
            ground,
            dist: if name == "march" { 8 } else { 2 },
            scout: false,
            variant: String::new(),
            eng_tier: 0,
        };
        let (mut s, id) = arena(&cell, 4171);
        if name == "blockers" {
            for at in s.cities[&id].pos.neighbors() {
                if at.to_offset().0 < CITY_COL {
                    spawn_unit(&mut s, PlayerId(1), cell.era.melee(), at);
                }
            }
        }
        let army = attackers(&s);
        assert_eq!(army.len(), n);
        let relief = (name == "relief").then_some(cell.era);
        let (turns, lost) = fight(s, id, &army, relief, false);
        println!("BATTLE {name}: {turns:?} lost={lost}");
        if turns.is_none() {
            held.push(name);
        }
    }
    assert!(held.is_empty(), "not taken: {held:?}");
}

/// The first campaign system's grid (#1476) at two attackers or more for each defender.
fn grid_capture(ground: Ground) -> f64 {
    let mut cells = vec![];
    for era in Era::ALL {
        for mix in [Mix::Mixed, Mix::Melee, Mix::Shooters] {
            for n in [6, 8, 12] {
                for walls in [false, true] {
                    for garrison in [1, 2] {
                        for screen in [0, 2, 4] {
                            if n < 2 * (garrison + screen + 1 + usize::from(walls)) {
                                continue;
                            }
                            for (dist, bystander) in [(4, false), (6, false), (4, true), (6, true)]
                            {
                                let cell = Cell {
                                    era,
                                    faction: "generic".into(),
                                    mix,
                                    n,
                                    walls,
                                    fort: 0,
                                    garrison,
                                    garrison_ranged: garrison == 2,
                                    city_hp: data::CITY_HP,
                                    ground,
                                    dist,
                                    scout: false,
                                    variant: String::new(),
                                    eng_tier: 0,
                                };
                                cells.push((cell, screen, bystander));
                            }
                        }
                    }
                }
            }
        }
    }
    let rows: Vec<_> = cells
        .par_iter()
        .map(|(cell, screen, bystander)| {
            let (mut s, id) = arena(cell, 1000);
            s.player_mut(PlayerId(0)).gold = 1_000_000;
            let army = attackers(&s);
            let centre = s.cities[&id].pos;
            let west = Hex::from_offset(CITY_COL - cell.dist, CITY_ROW);
            let free = |s: &GameState, ring: i32| {
                let mut at: Vec<_> = centre
                    .ring(ring)
                    .into_iter()
                    .filter(|h| passable(&s.map, *h) && s.units_at(*h).next().is_none())
                    .collect();
                at.sort_by_key(|h| (h.distance(west), h.q, h.r));
                at
            };
            if *bystander && let Some(&at) = free(&s, cell.dist + 1).first() {
                spawn_unit(&mut s, PlayerId(0), cell.era.melee(), at);
            }
            for at in free(&s, 2).into_iter().take(*screen) {
                let u = spawn_unit(&mut s, PlayerId(1), cell.era.melee(), at);
                s.units.get_mut(&u).unwrap().fortify = FORTIFY_MAX;
            }
            let (turns, lost) = fight(s, id, &army, None, true);
            (cell.walls, turns.is_some(), lost)
        })
        .collect();
    let rate = |walls: Option<bool>| {
        let r: Vec<_> = rows.iter().filter(|r| walls.is_none_or(|w| w == r.0)).collect();
        let won = r.iter().filter(|r| r.1).count();
        let lost: usize = r.iter().map(|r| r.2).sum();
        (100.0 * won as f64 / r.len() as f64, r.len(), lost as f64 / r.len() as f64)
    };
    println!(
        "GRID {ground:?}: all {:?} open {:?} walled {:?}",
        rate(None),
        rate(Some(false)),
        rate(Some(true))
    );
    rate(None).0
}

#[test]
#[ignore = "Test A item 5: 612 battles each"]
fn war_goal_hills_at_twice_the_strength() {
    assert!(grid_capture(Ground::Hills) >= 63.6);
}

#[test]
#[ignore = "Test A item 5: 612 battles each"]
fn war_goal_rivers_at_twice_the_strength() {
    assert!(grid_capture(Ground::River) >= 57.7);
}
