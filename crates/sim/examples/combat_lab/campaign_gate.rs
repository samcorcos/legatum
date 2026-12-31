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
    let normal = |p| ScriptedBrain::with_difficulty(Faction::India, seed, p, AiDifficulty::Normal);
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
        ("defend-strong", 2, 5, Ground::Flat),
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
        let side = if name.starts_with("defend") { d } else { a };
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
        if name == "clear" {
            let mut view = player_view(&start, side);
            let mut extra = roster.clone();
            for i in 0..3 {
                let mut u = view
                    .units
                    .iter()
                    .find(|u| u.id == roster[0])
                    .unwrap()
                    .clone();
                u.id = UnitId(400 + i);
                extra.push(u.id);
                view.units.push(u);
            }
            assert!(objective::plan(&view, id, &extra, 0).is_none());
            let mut view = player_view(&start, side);
            assert!(objective::plan(&view, id, &roster, 5).is_none());
            assert!(
                objective::plan(&view, id, &roster, 4).is_some(),
                "a forecast win with no further losses is allowed"
            );
            let shooters: Vec<_> = view
                .units
                .iter()
                .filter(|u| roster.contains(&u.id) && !data::attacks_in_melee(u.kind))
                .map(|u| u.id)
                .collect();
            assert!(objective::plan(&view, id, &shooters, 0).is_none());
            let mut fog = view.clone();
            fog.cities.iter_mut().find(|c| c.id == id).unwrap().visible = false;
            let at = fog.index(center).unwrap();
            fog.tiles[at].visible = false;
            fog.units.retain(|u| u.pos != center);
            let mut blocker = view.units.iter().find(|u| u.pos == center).unwrap().clone();
            blocker.pos = center.neighbor(0);
            fog.units.push(blocker);
            let unseen = objective::plan(&fog, id, &roster, 0).expect("fight the visible screen");
            assert!(unseen.turns.is_none() && unseen.losses.is_none());
            assert!(
                !unseen
                    .orders
                    .iter()
                    .any(|o| matches!(o,Order::RangedAttack{target,..} if *target==center))
            );
            let bystander = roster[0];
            let subset = &roster[1..];
            let plan = objective::plan(&view, id, subset, 0).expect("seven attackers");
            assert!(plan.orders.iter().all(|o| order_unit(o) != Some(bystander)));
            view.units
                .iter_mut()
                .find(|u| u.id == bystander)
                .unwrap()
                .occupation_lock = Some(d);
            assert!(objective::plan(&view, id, &roster, 0).is_none());
            view.units
                .iter_mut()
                .find(|u| u.id == bystander)
                .unwrap()
                .owner = PlayerId::BARBARIAN;
            assert!(objective::plan(&view, id, subset, 0).is_none());
        }
        let mut results = vec![];
        for policy in ["direct", "hard", "campaign"] {
            let started = Instant::now();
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
                        let Some(plan) =
                            objective::plan(&view, id, &members, roster.len() - members.len())
                        else {
                            status = if side == d
                                && !view
                                    .units
                                    .iter()
                                    .any(|u| u.owner == a && u.pos.distance(center) <= 3)
                            {
                                "quiet"
                            } else {
                                "return"
                            };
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
                    "hard" => normal(side)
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
                let enemy = normal(other)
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
            println!(
                "{name} {policy}: {status} {elapsed} lost={lost} alternatives={alternatives} time={:?}",
                started.elapsed()
            );
            results.push((status, elapsed, lost, alternatives));
        }
        let (status, duration, lost, choices) = results[2];
        let passed = match name {
            "clear" | "blockers" => status == "taken" && lost <= results[1].2 && choices > 1,
            "river" | "hills" | "march" => {
                status == "taken" && lost <= results[0].2.max(results[1].2)
            }
            "even" => status == "taken" && lost == 0,
            "relief" => {
                duration > 0
                    && matches!(status, "taken" | "return")
                    && lost <= results[0].2.max(results[1].2)
            }
            "defend" => duration > 0 && status != "taken" && lost <= results[1].2,
            "defend-strong" => {
                duration > 0 && matches!(status, "quiet" | "limit") && lost <= results[1].2
            }
            _ => unreachable!(),
        };
        if !passed {
            failures.push(name);
        }
    }
    assert!(failures.is_empty(), "Failed objectives: {failures:?}");
}
