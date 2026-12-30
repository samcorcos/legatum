use super::*;
use legatum_ai::search::joint_tactics::objective;
use legatum_core::{
    forecast::{AttackMode, forecast_attack_mode_quiet},
    player_view,
    rules::units::order_unit,
};

#[test]
fn campaign_gate() {
    let a = PlayerId(0);
    let d = PlayerId(1);
    let seed = 4171;
    let hard = |p| ScriptedBrain::with_difficulty(Faction::India, seed, p, AiDifficulty::Hard);
    let mut failures = vec![];
    for (name, n, garrison, ground) in [
        ("clear", 8, 1, Ground::Flat),
        ("even", 3, 3, Ground::Flat),
        ("relief", 5, 2, Ground::Flat),
        ("blockers", 8, 1, Ground::Flat),
        ("hills", 8, 1, Ground::Hills),
        ("river", 8, 1, Ground::River),
        ("march", 8, 1, Ground::Flat),
        ("defend", 4, 3, Ground::Flat),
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
        let (mut start, id) = arena(&cell, seed);
        let center = start.cities[&id].pos;
        if name == "blockers" {
            for at in center
                .neighbors()
                .into_iter()
                .filter(|h| h.to_offset().0 < CITY_COL)
            {
                spawn_unit(&mut start, d, cell.era.melee(), at);
            }
        }
        let side = if name == "defend" { d } else { a };
        let other = if side == a { d } else { a };
        let roster: Vec<_> = start
            .units_of(side)
            .filter(|u| {
                !start
                    .cities
                    .values()
                    .any(|c| c.is_capital && c.pos == u.pos)
            })
            .map(|u| u.id)
            .collect();
        assert_eq!(roster.len(), if side == a { n } else { garrison });
        let mut results = vec![];
        for policy in ["direct", "hard", "campaign"] {
            let mut s = start.clone();
            let mut status = "limit";
            let mut elapsed = 0;
            let mut alternatives = 0;
            for step in 1..=LIMIT {
                if step == 3 && name == "relief" {
                    for row in [CITY_ROW - 1, CITY_ROW + 1] {
                        let at = Hex::from_offset(CITY_COL + 2, row);
                        assert!(s.units_at(at).next().is_none());
                        spawn_unit(&mut s, d, cell.era.melee(), at);
                    }
                }
                let view = player_view(&s, side);
                let members: Vec<_> = roster
                    .iter()
                    .copied()
                    .filter(|u| s.units.contains_key(u))
                    .collect();
                if members.is_empty() {
                    status = "lost";
                    break;
                }
                let own = match policy {
                    "campaign" => {
                        let Some(plan) = objective::plan(&view, id, &members) else {
                            status = "return";
                            break;
                        };
                        alternatives = alternatives.max(plan.alternatives);
                        assert!(
                            plan.orders
                                .iter()
                                .all(|o| order_unit(o).is_some_and(|u| members.contains(&u)))
                        );
                        plan.orders
                    }
                    "hard" => hard(side)
                        .tactical_orders(&view, (side == a).then_some(id))
                        .into_iter()
                        .filter(|o| order_unit(o).is_some_and(|u| members.contains(&u)))
                        .collect(),
                    _ => members
                        .iter()
                        .map(|&unit| {
                            let target = if side == a {
                                center
                            } else {
                                view.units
                                    .iter()
                                    .filter(|u| u.owner == a)
                                    .min_by_key(|u| (u.pos.distance(center), u.id))
                                    .map_or(center, |u| u.pos)
                            };
                            if forecast_attack_mode_quiet(&view, unit, target, AttackMode::Ranged)
                                .is_some()
                            {
                                Order::RangedAttack { unit, target }
                            } else {
                                Order::MoveUnit { unit, to: target }
                            }
                        })
                        .collect(),
                };
                let enemy = hard(other)
                    .tactical_orders(&player_view(&s, other), (other == a).then_some(id));
                (s, _) = resolve_tactical_turn(&s, &BTreeMap::from([(side, own), (other, enemy)]));
                elapsed = step;
                if !s.cities.contains_key(&id) {
                    status = "destroyed";
                    break;
                }
                if s.cities[&id].owner == a {
                    status = "taken";
                    break;
                }
            }
            let lost = roster.iter().filter(|u| !s.units.contains_key(u)).count();
            println!("{name} {policy}: {status} {elapsed} lost={lost} alternatives={alternatives}");
            results.push((status, elapsed, lost, alternatives));
        }
        if matches!(name, "clear" | "blockers")
            && (results[2].0 != "taken" || results[2].2 > results[1].2 || results[2].3 <= 1)
        {
            failures.push(name);
        }
    }
    assert!(failures.is_empty(), "Failed objectives: {failures:?}");
}
