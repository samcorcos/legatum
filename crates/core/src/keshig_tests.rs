//! The Mongol Keshig can charge or shoot each turn. A shot never moves it.
use crate::combat;
use crate::data::{self, KESHIG_KIND};
use crate::events::Event;
use crate::orders::Order;
use crate::rules::battle::{FightKind, Target, plan_fight};
use crate::rules::test_support::{city, game, hex, orders, resolve_units, unit};
use crate::*;

fn mongols(s: &mut GameState, player: u8) {
    s.player_mut(PlayerId(player)).faction = Faction::Mongols;
}

fn parts(s: &GameState, a: UnitId, d: UnitId, kind: FightKind) -> (Vec<String>, Vec<String>) {
    let f = plan_fight(s, a, Target::Unit(d), kind);
    let labels = |b: &Breakdown| b.parts.iter().map(|(l, _)| l.clone()).collect();
    (labels(&f.attacker_strength), labels(&f.defender_strength))
}

#[test]
fn only_the_medieval_mongol_rider_has_a_bow() {
    let k = data::unit_stats_for(Faction::Mongols, KESHIG_KIND);
    assert_eq!(KESHIG_KIND, UnitKind::Knight);
    assert_eq!(
        (k.strength, k.ranged, k.range, k.moves, k.cost),
        (38, 20, 2, 5, 223)
    );
    assert_eq!(k.requires, Some(TechId::Chivalry));
    assert_eq!(k.upgrades_to, Some(UnitKind::Cuirassier));
    assert_eq!(data::unit_name_for(Faction::Mongols, KESHIG_KIND), "Keshig");
    assert_eq!(data::unit_class(KESHIG_KIND), Some(UnitClass::Mounted));
    for kind in [
        UnitKind::Horseman,
        UnitKind::Cataphract,
        UnitKind::Cuirassier,
    ] {
        let rider = data::unit_stats_for(Faction::Mongols, kind);
        let base = data::unit_stats(kind);
        assert_eq!(
            (rider.cost, rider.strength, rider.ranged, rider.moves),
            (base.cost, base.strength, 0, base.moves + 1)
        );
        assert_eq!(
            data::unit_name_for(Faction::Mongols, kind),
            data::unit_name(kind)
        );
    }
    for f in Faction::ALL {
        if f != Faction::Mongols {
            assert_eq!(data::unit_stats_for(f, KESHIG_KIND).ranged, 0);
        }
    }
    let scout = data::unit_stats_for(Faction::Mongols, UnitKind::Scout);
    assert_eq!((scout.cost, scout.strength), (60, 5));
    assert_eq!(
        data::unit_name_for(Faction::Mongols, UnitKind::Scout),
        "Scout"
    );
    assert!(data::attacks_in_melee(KESHIG_KIND));
    assert!(!data::attacks_in_melee(UnitKind::Archer));
    assert!(data::attacks_in_melee(UnitKind::Spearman));
}

#[test]
fn chivalry_upgrades_both_earlier_riders_to_keshigs() {
    use crate::industry::{SupplyKind, unit_costs};
    use crate::rules::test_support::stock;
    use crate::rules::units::upgrade_plan;
    use UnitKind::{Cataphract, Cuirassier, Horseman};

    for (industry, material) in [(true, SupplyKind::Steel), (false, SupplyKind::Iron)] {
        let mut s = game(&[0, 1]);
        mongols(&mut s, 0);
        let p = PlayerId(0);
        city(&mut s, 0, hex(4, 4), 2);
        s.setup.rule_experiments.industry = industry;
        let rules = s.setup.rule_experiments;
        s.player_mut(p).techs.insert(TechId::Horsemanship);
        assert_eq!(upgrade_plan(&s, p, Horseman).unwrap().0, Cataphract);
        assert!(upgrade_plan(&s, p, Cataphract).is_none());

        s.player_mut(p).techs.insert(TechId::Chivalry);
        let costs = unit_costs(rules, KESHIG_KIND);
        assert_eq!(costs.len(), 1);
        assert_eq!(costs[0].kind, material);
        for (from, gold) in [(Horseman, 226), (Cataphract, 146)] {
            let mut start = s.clone();
            let rider = unit(&mut start, 0, from, hex(4, 5));
            start.player_mut(p).gold = gold;
            // In the old tree a Cataphract already paid the Iron.
            if industry || from == Horseman {
                stock(&mut start, p, &[(material, 10)]);
            }
            let (next, events) =
                resolve_units(&start, &orders(0, vec![Order::UpgradeUnit { unit: rider }]));
            assert_eq!(next.units[&rider].kind, KESHIG_KIND, "{events:?}");
            assert_eq!(next.player(p).gold, 0);
            assert!(next.player(p).stock.is_empty());
        }
        s.player_mut(p).techs.insert(TechId::Metallurgy);
        let (to, _, price) = upgrade_plan(&s, p, KESHIG_KIND).unwrap();
        assert_eq!((to, price.total), (Cuirassier, 110));
    }
}

#[test]
fn a_keshig_shot_fights_as_ranged_and_its_charge_as_mounted() {
    let mut s = game(&[0, 1]);
    mongols(&mut s, 0);
    let keshig = unit(&mut s, 0, KESHIG_KIND, hex(4, 4));
    let spear = unit(&mut s, 1, UnitKind::Spearman, hex(5, 4));
    // Arrows: the spear line gets no bonus, and the shot takes no retaliation.
    let (att, def) = parts(&s, keshig, spear, FightKind::Ranged);
    assert!(att.iter().any(|l| l == "Keshig (ranged)"), "{att:?}");
    assert!(def.iter().all(|l| !l.contains("against")), "{def:?}");
    assert_eq!(
        plan_fight(&s, keshig, Target::Unit(spear), FightKind::Ranged).damage_to_attacker,
        0
    );
    // The charge: the spear line meets it with the class bonus.
    let (_, def) = parts(&s, keshig, spear, FightKind::Melee);
    assert!(
        def.iter().any(|l| l == combat::MELEE_VS_MOUNTED_LABEL),
        "{def:?}"
    );

    let mut s = game(&[0, 1]);
    mongols(&mut s, 0);
    let keshig = unit(&mut s, 0, KESHIG_KIND, hex(4, 4));
    let archer = unit(&mut s, 1, UnitKind::Archer, hex(5, 4));
    let horse = unit(&mut s, 1, UnitKind::Horseman, hex(4, 5));
    // Charging an Archer it is cavalry; shooting it, archer against archer.
    let (att, _) = parts(&s, keshig, archer, FightKind::Melee);
    assert!(
        att.iter().any(|l| l == combat::MOUNTED_VS_RANGED_LABEL),
        "{att:?}"
    );
    let (att, def) = parts(&s, keshig, archer, FightKind::Ranged);
    assert!(att.iter().chain(&def).all(|l| !l.contains("against")));
    // A rider gets no bonus against its arrows, as against an Archer's (designer, 2026-11-10).
    let (_, def) = parts(&s, keshig, horse, FightKind::Ranged);
    assert!(def.iter().all(|l| !l.contains("against")), "{def:?}");
    let (_, def) = parts(&s, archer, keshig, FightKind::Ranged);
    assert!(def.iter().all(|l| !l.contains("against")), "{def:?}");
}

#[test]
fn a_keshig_shoots_from_where_it_stands_or_charges_but_never_both() {
    let mut s = game(&[0, 1]);
    mongols(&mut s, 0);
    let keshig = unit(&mut s, 0, KESHIG_KIND, hex(4, 4));
    let spear = unit(&mut s, 1, UnitKind::Spearman, hex(5, 4));
    let shot = vec![Order::RangedAttack {
        unit: keshig,
        target: hex(5, 4),
    }];
    let (next, events) = resolve_units(&s, &orders(0, shot.clone()));
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::OrderFailed { .. })),
        "{events:?}"
    );
    assert_eq!(next.units[&keshig].pos, hex(4, 4), "a shot never moves it");
    assert_eq!(next.units[&keshig].hp, 100, "no retaliation");
    assert!(next.units[&spear].hp < 100);
    // A second order for the same unit in the same turn is refused: one order a turn.
    let mut both = shot;
    both.push(Order::MoveUnit {
        unit: keshig,
        to: hex(3, 4),
    });
    let (next, events) = resolve_units(&s, &orders(0, both));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::OrderFailed { .. })),
        "{events:?}"
    );
    assert_eq!(next.units[&keshig].pos, hex(4, 4), "no shoot-and-ride-away");
    // Out of range: the shot is refused with the range in the reason.
    let far = unit(&mut s, 1, UnitKind::Spearman, hex(4, 7));
    let (_, events) = resolve_units(
        &s,
        &orders(
            0,
            vec![Order::RangedAttack {
                unit: keshig,
                target: s.units[&far].pos,
            }],
        ),
    );
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::OrderFailed { reason, .. } if reason.contains("out of range")
        )),
        "{events:?}"
    );
}

#[test]
fn a_keshig_charge_can_take_a_city_and_its_shot_cannot() {
    let mut s = game(&[0, 1]);
    mongols(&mut s, 0);
    let c = city(&mut s, 1, hex(5, 4), 2);
    s.cities.get_mut(&c).unwrap().hp = 0;
    let keshig = unit(&mut s, 0, KESHIG_KIND, hex(4, 4));
    let (next, _) = resolve_units(
        &s,
        &orders(
            0,
            vec![Order::MoveUnit {
                unit: keshig,
                to: hex(5, 4),
            }],
        ),
    );
    assert_eq!(next.cities[&c].owner, PlayerId(0), "the charge captures");
    let (next, _) = resolve_units(
        &s,
        &orders(
            0,
            vec![Order::RangedAttack {
                unit: keshig,
                target: hex(5, 4),
            }],
        ),
    );
    assert_eq!(next.cities[&c].owner, PlayerId(1), "a shot never captures");
    assert_eq!(
        next.cities[&c].population, 1,
        "it kills population (rules 141)"
    );
}

#[test]
fn the_forecast_offers_both_attacks_with_their_own_class_lines() {
    let mut s = game(&[0, 1]);
    mongols(&mut s, 0);
    let keshig = unit(&mut s, 0, KESHIG_KIND, hex(4, 4));
    unit(&mut s, 1, UnitKind::Spearman, hex(5, 4));
    crate::visibility::update_explored(&mut s);
    let v = player_view(&s, PlayerId(0));
    let shot = forecast::forecast_attack_mode(&v, keshig, hex(5, 4), forecast::AttackMode::Ranged)
        .expect("a shot in range");
    let charge = forecast::forecast_attack_mode(&v, keshig, hex(5, 4), forecast::AttackMode::Melee)
        .expect("a charge");
    assert!(shot.ranged && !charge.ranged);
    assert_eq!(shot.expected_damage_to_attacker, 0);
    assert!(charge.expected_damage_to_attacker > 0);
    let lines = |b: &Breakdown| b.parts.iter().map(|(l, _)| l.clone()).collect::<Vec<_>>();
    assert!(
        lines(&shot.defender_strength)
            .iter()
            .all(|l| !l.contains("against"))
    );
    assert!(
        lines(&charge.defender_strength)
            .iter()
            .any(|l| l == combat::MELEE_VS_MOUNTED_LABEL)
    );
    assert!(shot.expected_damage_to_defender > 0);
}

#[test]
fn mongols_horse_discount_exact_integer_costs_and_early_tank_boundary() {
    let mut s = game(&[0, 1]);
    mongols(&mut s, 0);
    s.player_mut(PlayerId(1)).faction = Faction::India;
    let mongol_city = city(&mut s, 0, hex(3, 3), 2);
    let india_city = city(&mut s, 1, hex(8, 3), 2);
    // Unlock techs needed to produce/quote Horseman, Cataphract, Keshig, Cuirassier, Cavalry (note:
    // MilitaryScience is tested separately below for modifier ordering; here we check Cavalry via
    // economy::production_cost + buy_cost_for with MilitaryScience off vs on!).
    for p in [PlayerId(0), PlayerId(1)] {
        for tech in [
            TechId::IronWorking,
            TechId::Horsemanship,
            TechId::Chivalry,
            TechId::Metallurgy,
            TechId::Combustion,
        ] {
            s.player_mut(p).techs.insert(tech);
        }
        s.player_mut(p).gold = 10_000;
    }

    // Exact 67% integer floor (cost * 67 / 100) for pre-Modern horse-mounted units before Military Science.
    for (kind, expected_prod, expected_gold) in [
        (UnitKind::Horseman, 73, 146),    // 110 * 67 / 100 = 73
        (UnitKind::Cataphract, 100, 200), // 150 * 67 / 100 = 100
        (KESHIG_KIND, 149, 298),          // 223 * 67 / 100 = 149
        (UnitKind::Cuirassier, 186, 372), // 278 * 67 / 100 = 186
    ] {
        let item = ProductionItem::Unit { unit: kind };
        assert_eq!(
            economy::production_cost(&s, PlayerId(0), item),
            expected_prod,
            "Mongol production cost for {kind:?}"
        );
        assert_eq!(
            economy::buy_cost_for(&s, &s.cities[&mongol_city], item),
            Some(expected_gold),
            "Mongol Gold buy cost for {kind:?}"
        );
        let quote = economy::buy_quote(&s, &s.cities[&mongol_city], item).expect("buy quote");
        assert_eq!(quote.production.total, expected_prod);
        assert_eq!(
            quote.production.total * quote.gold_percent / 100,
            expected_gold
        );
        // Other factions pay full listed price.
        let full = data::unit_stats_for(Faction::India, kind).cost;
        assert_eq!(economy::production_cost(&s, PlayerId(1), item), full);
        assert_eq!(
            economy::buy_cost_for(&s, &s.cities[&india_city], item),
            Some(full * 2)
        );
    }

    // Cavalry before Military Science: 378 * 67 / 100 = 253.
    let cavalry = ProductionItem::Unit {
        unit: UnitKind::Cavalry,
    };
    assert_eq!(economy::production_cost(&s, PlayerId(0), cavalry), 253);

    // Early Tank is not horse-mounted: discount naturally expires.
    let early_tank = ProductionItem::Unit {
        unit: UnitKind::EarlyTank,
    };
    let tank_base = data::unit_stats(UnitKind::EarlyTank).cost;
    assert_eq!(
        economy::production_cost(&s, PlayerId(0), early_tank),
        tank_base
    );
    assert_eq!(
        economy::buy_cost_for(&s, &s.cities[&mongol_city], early_tank),
        Some(tank_base * 2)
    );

    // Non-horse units are unaffected.
    for kind in [UnitKind::Spearman, UnitKind::Archer, UnitKind::Scout] {
        let item = ProductionItem::Unit { unit: kind };
        assert_eq!(
            economy::production_cost(&s, PlayerId(0), item),
            data::unit_stats(kind).cost
        );
    }

    // Upgrade boundary: Cavalry -> Early Tank upgrade Gold is unchanged (training/buy discount only).
    assert_eq!(
        rules::units::upgrade_cost_for(Faction::Mongols, UnitKind::Cavalry),
        rules::units::upgrade_cost_for(Faction::India, UnitKind::Cavalry),
        "Cavalry -> Early Tank upgrade cost must not jump at the discount boundary"
    );

    // Modifier ordering: Mongols -33% applies BEFORE Military Science -10%.
    // Horseman: 110 * 67 / 100 = 73, then 73 * 90 / 100 = 65 (not 110 * 90 / 100 * 67 / 100 = 66).
    // Cavalry:  378 * 67 / 100 = 253, then 253 * 90 / 100 = 227.
    s.player_mut(PlayerId(0))
        .techs
        .insert(TechId::MilitaryScience);
    let horseman = ProductionItem::Unit {
        unit: UnitKind::Horseman,
    };
    assert_eq!(economy::production_cost(&s, PlayerId(0), horseman), 65);
    assert_eq!(
        economy::buy_cost_for(&s, &s.cities[&mongol_city], horseman),
        Some(130)
    );
    assert_eq!(economy::production_cost(&s, PlayerId(0), cavalry), 227);
    assert_eq!(
        economy::buy_cost_for(&s, &s.cities[&mongol_city], cavalry),
        Some(454)
    );
    let quote = economy::buy_quote(&s, &s.cities[&mongol_city], cavalry).expect("quote");
    assert_eq!(quote.production.total, 227);
}

#[test]
fn auto_fire_requires_the_mongol_bow_and_an_own_city() {
    let mut s = game(&[0, 1]);
    let pos = hex(4, 4);
    let rider = unit(&mut s, 0, KESHIG_KIND, pos);
    let order = Order::SetAutoFire {
        unit: rider,
        enabled: true,
        target: None,
    };
    let check = |state: &GameState, allowed: bool| {
        let errors = validate_orders(state, PlayerId(0), std::slice::from_ref(&order));
        assert_eq!(errors.is_empty(), allowed, "{errors:?}");
        let (next, events) = resolve_units(state, &orders(0, vec![order.clone()]));
        assert_eq!(
            next.units[&rider].standing_order,
            allowed.then_some(StandingOrder::AutoFire),
            "{events:?}"
        );
    };
    mongols(&mut s, 0);
    check(&s, false);
    city(&mut s, 0, pos, 2);
    check(&s, true);
    s.player_mut(PlayerId(0)).faction = Faction::Athens;
    check(&s, false);
    mongols(&mut s, 0);
    s.setup
        .rule_experiments
        .faction_rules_off
        .insert(crate::experiments::FactionRule::MongolsKeshig);
    check(&s, false);
}
