use crate::experiments::{FactionRule, FactionRuleSet};
use crate::game::spawn_unit;
use crate::rules::cities::tests::{P0, P1, at, found, test_game};
use crate::rules::promotion;
use crate::{BuildingKind, Faction, UnitClass, UnitKind, combat, data, goals, scoring};

#[test]
fn grain_trade_pays_for_current_surplus_without_consuming_food() {
    let mut s = test_game(&[(Faction::Poland, 0), (Faction::Athens, 1)]);
    let city = found(&mut s, P0, at(5, 5));
    s.cities.get_mut(&city).unwrap().population = 1;
    for item in [
        None,
        Some(crate::ProductionItem::Project {
            project: crate::IndustryProject::Food,
        }),
    ] {
        s.setup
            .rule_experiments
            .faction_rules_off
            .insert(FactionRule::PolandGrainTrade);
        let plain = crate::economy::city_yields_for(&s, &s.cities[&city], item);
        s.setup
            .rule_experiments
            .faction_rules_off
            .remove(FactionRule::PolandGrainTrade);
        let grain = crate::economy::city_yields_for(&s, &s.cities[&city], item);
        let surplus = (plain.total.food - data::FOOD_PER_POP).max(0);
        let gold = surplus / crate::economy::POLAND_GRAIN_FOOD_PER_GOLD;
        assert!(gold > 0);
        assert_eq!(grain.total.gold, plain.total.gold + gold);
        assert_eq!(grain.total.food, plain.total.food);
        assert_eq!(grain.total.production, plain.total.production);
        assert_eq!(grain.total.science, plain.total.science);
        assert!(
            grain
                .sources
                .iter()
                .any(|s| s.label.starts_with("Grain trade") && s.yields.gold == gold)
        );
    }
    s.cities.get_mut(&city).unwrap().population = 100;
    let y = crate::economy::city_yields(&s, &s.cities[&city]);
    assert!(
        !y.sources.iter().any(|s| s.label.starts_with("Grain trade")),
        "food deficits earn no trade Gold"
    );
    s.cities.get_mut(&city).unwrap().population = 1;
    s.cities.get_mut(&city).unwrap().resistance = 2;
    assert_eq!(
        crate::economy::city_yields(&s, &s.cities[&city]).total,
        crate::Yields::ZERO
    );
    s.cities.get_mut(&city).unwrap().resistance = 0;
    s.players[0].faction = Faction::Athens;
    let y = crate::economy::city_yields(&s, &s.cities[&city]);
    assert!(
        !y.sources.iter().any(|s| s.label.starts_with("Grain trade")),
        "other factions do not gain the bonus"
    );
}

#[test]
fn grain_trade_rounds_per_city_ignores_stored_food_and_matches_ai_yields() {
    let mut s = test_game(&[(Faction::Poland, 0), (Faction::Athens, 1)]);
    let city = found(&mut s, P0, at(5, 5));
    s.cities.get_mut(&city).unwrap().population = 2;
    s.setup.rule_experiments.decadence_slope = Some(100);
    for stored in [0, 500] {
        s.cities.get_mut(&city).unwrap().food_stored = stored;
        for (surplus, gold) in [(-1, 0), (0, 0), (1, 0), (2, 1), (3, 1), (20, 10)] {
            for (decadence, expected) in [(0, gold), (50, gold / 2), (100, 0)] {
                s.players[0].decadence_percent = decadence;
                let mut base = crate::economy::CityYields::empty();
                base.total.food = 2 * data::FOOD_PER_POP + surplus;
                for full in [false, true] {
                    let y = crate::economy::city_yields_for_item(
                        &s,
                        &s.cities[&city],
                        None,
                        &base,
                        full,
                    );
                    assert_eq!(y.total.gold, expected);
                    assert_eq!(y.total.food, base.total.food);
                }
            }
        }
    }
}

#[test]
fn hussar_charge_is_an_attack_bonus_and_disappears_on_upgrade_or_ablation() {
    let off = FactionRuleSet::EMPTY;
    let base = data::unit_stats(UnitKind::Cuirassier).strength;
    let attack = |off, kind| {
        combat::unit_attack_strength_for_rules(off, Faction::Poland, Faction::Poland, kind, 100, 0)
            .total
    };
    assert_eq!(
        attack(off, UnitKind::Cuirassier),
        base + base * data::HUSSAR_CHARGE_PERCENT / 100
    );
    assert_eq!(
        attack(off, UnitKind::Cavalry),
        data::unit_stats(UnitKind::Cavalry).strength
    );
    let mut disabled = off;
    disabled.insert(FactionRule::PolandHussar);
    assert_eq!(attack(disabled, UnitKind::Cuirassier), base);
    assert_eq!(
        data::unit_stats_for(Faction::Poland, UnitKind::Cuirassier).strength,
        base
    );
    assert_eq!(data::special_unit(Faction::Poland), UnitKind::Cuirassier);
}

#[test]
fn cloth_hall_and_paid_retinues_have_independent_ablation_switches() {
    let mut off = FactionRuleSet::EMPTY;
    assert_eq!(
        data::building_stats_for_rules(off, Faction::Poland, BuildingKind::Market)
            .yields
            .gold,
        5
    );
    assert_eq!(data::paid_military_upkeep_rules(off, Faction::Poland, 3), 6);
    off.insert(FactionRule::PolandClothHall);
    off.insert(FactionRule::PolandRetinues);
    assert_eq!(
        data::building_stats_for_rules(off, Faction::Poland, BuildingKind::Market)
            .yields
            .gold,
        3
    );
    assert_eq!(data::paid_military_upkeep_rules(off, Faction::Poland, 3), 3);
}

#[test]
fn muster_needs_four_owned_cities_with_level_one_mounted_garrisons() {
    let mut s = test_game(&[(Faction::Poland, 0), (Faction::Athens, 1)]);
    found(&mut s, P1, at(18, 18));
    let mut guards = Vec::new();
    for (i, pos) in [at(2, 2), at(8, 2), at(2, 8), at(8, 8)]
        .into_iter()
        .enumerate()
    {
        found(&mut s, P0, pos);
        let id = spawn_unit(&mut s, P0, UnitKind::Cuirassier, pos);
        s.units.get_mut(&id).unwrap().xp = promotion::threshold_for(Faction::Poland, 1).unwrap();
        guards.push(id);
        assert_eq!(goals::reached(&s, P0), i == 3);
    }
    scoring::update(&mut s, &mut vec![]);
    assert!(s.player(P0).faction_goal_done);
    assert_eq!(goals::spec(Faction::Poland).vp, 2);
    assert_eq!(goals::view(&s, P0).unwrap().value, 4);
    found(&mut s, P0, at(14, 8));
    scoring::update(&mut s, &mut vec![]);
    assert!(s.player(P0).faction_goal_done, "extra cities need no guard");
    assert_eq!(goals::view(&s, P0).unwrap().target, 4);
    let pos = s.units[&guards[0]].pos;
    s.units.get_mut(&guards[0]).unwrap().pos = at(3, 2);
    scoring::update(&mut s, &mut vec![]);
    assert!(!s.player(P0).faction_goal_done);
    s.units.get_mut(&guards[0]).unwrap().pos = pos;
    s.units.get_mut(&guards[0]).unwrap().owner = P1;
    assert!(
        !goals::reached(&s, P0),
        "allied or foreign guards do not qualify"
    );
    s.units.get_mut(&guards[0]).unwrap().owner = P0;
    s.units.get_mut(&guards[0]).unwrap().xp = 0;
    assert!(!goals::reached(&s, P0), "unpromoted units do not qualify");
    s.units.get_mut(&guards[0]).unwrap().xp = promotion::threshold_for(Faction::Poland, 1).unwrap();
    s.units.get_mut(&guards[0]).unwrap().kind = UnitKind::Musketman;
    assert!(!goals::reached(&s, P0), "infantry does not qualify");
    s.units.get_mut(&guards[0]).unwrap().kind = UnitKind::Tank;
    assert_eq!(data::unit_class(UnitKind::Tank), Some(UnitClass::Mounted));
    assert!(goals::reached(&s, P0), "mounted upgrades keep the goal");
    let fifth = spawn_unit(&mut s, P0, UnitKind::AutonomousArmour, at(14, 8));
    s.units.get_mut(&fifth).unwrap().xp = promotion::threshold_for(Faction::Poland, 1).unwrap();
    s.units.get_mut(&guards[0]).unwrap().pos = at(3, 2);
    scoring::update(&mut s, &mut vec![]);
    assert!(
        s.player(P0).faction_goal_done,
        "four of five guards still score"
    );
    s.units.get_mut(&guards[1]).unwrap().pos = at(9, 2);
    scoring::update(&mut s, &mut vec![]);
    assert!(
        !s.player(P0).faction_goal_done,
        "three guards lose the live goal"
    );
    s.units.get_mut(&guards[1]).unwrap().pos = at(8, 2);
    assert!(goals::reached(&s, P0));
    s.setup
        .rule_experiments
        .faction_rules_off
        .insert(FactionRule::PolandGoal);
    assert!(!goals::reached(&s, P0));
}
