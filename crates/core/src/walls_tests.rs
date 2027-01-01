//! Breakable Walls (2026-11-25; rules 62) with passive repair for standing Walls (rules 105,
//! #863): the Walls bar takes hits before the city's HP, standing Walls passively repair
//! `WALLS_REPAIR_PER_TURN` (20) HP/turn after `WALLS_QUIET_TURNS` (5) quiet turns with no adjacent
//! at-war military unit, while breached Walls stay down and are rebuilt only with Production, including under attack.
use crate::rules::battle::{self, FightKind, Target};
use crate::rules::test_support::{city, game as fixture, hex, unit};
use crate::{combat, economy, events::Event, rules::cities, *};

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);

fn quiet_turn(s: &mut GameState) {
    cities::process_cities(s, &mut Vec::new());
    s.turn += 1;
}

fn walls(level: u8) -> ProductionItem {
    ProductionItem::Building {
        building: if level == 0 {
            BuildingKind::Walls
        } else {
            BuildingKind::UpgradeWalls
        },
    }
}

fn walled(s: &mut GameState, level: u8) -> CityId {
    for era in 0..level.saturating_sub(1) {
        for tech in crate::eras::era_techs(era) {
            s.player_mut(P1).techs.insert(tech);
        }
    }
    let id = city(s, 1, hex(5, 3), 3);
    let c = s.cities.get_mut(&id).unwrap();
    c.buildings.insert(BuildingKind::Walls);
    c.walls_level = level;
    id
}

#[test]
fn the_walls_bar_grows_fifty_a_level() {
    assert_eq!(
        (1..=9).map(combat::walls_max_hp).collect::<Vec<_>>(),
        [100, 150, 200, 250, 300, 350, 400, 450, 500]
    );
}

#[test]
fn a_hit_lands_on_the_walls_bar_first_and_the_rest_carries_on_at_full_rate() {
    // Half damage to the bar: 40 takes 20 off a full bar.
    assert_eq!(
        combat::city_hit(100, 200, 40, 50),
        combat::CityHit {
            walls: 20,
            hp: 0,
            past: 0
        }
    );
    // 5 left on the bar uses 10 of the hit; the other 30 hits the city's HP in full.
    assert_eq!(
        combat::city_hit(5, 200, 40, 50),
        combat::CityHit {
            walls: 5,
            hp: 30,
            past: 0
        }
    );
    // No Walls: the HP takes it, and what is past the HP carries on.
    assert_eq!(
        combat::city_hit(0, 10, 40, 50),
        combat::CityHit {
            walls: 0,
            hp: 10,
            past: 30
        }
    );
}

#[test]
fn breaking_the_bar_destroys_the_walls_and_the_city_stops_firing() {
    let mut s = fixture(&[0, 1]);
    let c = walled(&mut s, 3);
    s.cities.get_mut(&c).unwrap().walls_damage = combat::walls_max_hp(3) - 5;
    let a = unit(&mut s, 0, UnitKind::Spearman, hex(4, 3));
    let mut fight = battle::plan_fight(&s, a, Target::City(c), FightKind::Melee);
    fight.damage_to_defender = 40;
    fight.damage_to_attacker = 0;
    assert_eq!(fight.wall_percent, 50);
    let mut events = Vec::new();
    battle::apply_fights(&mut s, &[fight], &mut events);
    let city = &s.cities[&c];
    assert_eq!(city.wall_tier(), 0, "the Walls are gone");
    assert_eq!(city.walls_damage, 0);
    assert_eq!(city.hp, data::CITY_HP - 30);
    assert!(!combat::city_can_fire(city.wall_tier() > 0, city.hp));
    assert!(events.iter().any(|e| matches!(
        e,
        Event::WallsBreached { city, owner, by: Some(by) } if *city == c && *owner == P1 && *by == P0
    )));
}

#[test]
fn standing_walls_repair_after_five_quiet_turns_and_reset_on_hit() {
    assert_eq!(combat::WALLS_QUIET_TURNS, 5);
    assert_eq!(combat::WALLS_REPAIR_PER_TURN, 20);
    let mut s = fixture(&[0, 1]);
    s.turn = 10;
    let c = walled(&mut s, 3); // 200 max HP
    let a = unit(&mut s, 0, UnitKind::Spearman, hex(4, 3));
    let mut fight = battle::plan_fight(&s, a, Target::City(c), FightKind::Melee);
    fight.damage_to_defender = 110; // 55 damage to walls
    fight.damage_to_attacker = 0;
    battle::apply_fights(&mut s, &[fight], &mut Vec::new());
    assert_eq!(s.cities[&c].hp, data::CITY_HP);
    assert_eq!(s.cities[&c].walls_damage, 55);
    assert_eq!(s.cities[&c].walls_hp(), 145);
    s.units.clear();

    // Turn of the hit (turn 10) and four quiet turns (11..=14): no passive repair yet.
    quiet_turn(&mut s);
    assert_eq!(s.cities[&c].walls_damage, 55, "turn of the hit");
    for q in 1..combat::WALLS_QUIET_TURNS {
        let view = view::player_view(&s, P1);
        let d = view
            .cities
            .iter()
            .find(|cv| cv.id == c)
            .unwrap()
            .detail
            .as_ref()
            .unwrap();
        assert_eq!(d.walls_repair_in, Some(combat::WALLS_QUIET_TURNS - q));
        assert!(!d.walls_repair_blocked);
        quiet_turn(&mut s);
        assert_eq!(s.cities[&c].walls_damage, 55, "quiet turn {q}");
    }

    // Start of turn 15 (the 5th quiet turn): view reports 0 turns wait; end of turn repairs +20.
    let view = view::player_view(&s, P1);
    let d = view
        .cities
        .iter()
        .find(|cv| cv.id == c)
        .unwrap()
        .detail
        .as_ref()
        .unwrap();
    assert_eq!(d.walls_repair_in, Some(0));
    quiet_turn(&mut s);
    assert_eq!(
        s.cities[&c].walls_damage, 35,
        "repaired +20 on 5th quiet turn"
    );

    // A new hit resets the 5-turn quiet timer.
    s.cities.get_mut(&c).unwrap().last_attacked_turn = Some(s.turn);
    for _ in 0..combat::WALLS_QUIET_TURNS {
        quiet_turn(&mut s);
        assert_eq!(s.cities[&c].walls_damage, 35, "timer reset by new hit");
    }
    quiet_turn(&mut s);
    assert_eq!(
        s.cities[&c].walls_damage, 15,
        "resumes +20 after 5 more quiet turns"
    );

    // Max HP cap: 15 remaining damage heals to 0, never overshoots.
    quiet_turn(&mut s);
    assert_eq!(s.cities[&c].walls_damage, 0);
    assert_eq!(s.cities[&c].walls_hp(), combat::walls_max_hp(3));
    let view = view::player_view(&s, P1);
    let d = view
        .cities
        .iter()
        .find(|cv| cv.id == c)
        .unwrap()
        .detail
        .as_ref()
        .unwrap();
    assert_eq!(d.walls_repair_in, None);
    assert!(!d.walls_repair_blocked);
}

#[test]
fn adjacent_enemy_pauses_wall_repair_without_resetting_quiet_timer() {
    let mut s = fixture(&[0, 1]);
    s.turn = 10;
    let c = walled(&mut s, 2); // 150 max HP
    {
        let city = s.cities.get_mut(&c).unwrap();
        city.walls_damage = 60;
        city.last_attacked_turn = Some(10);
    }
    // Wait until turn 15 (5th quiet turn), when repair would otherwise fire.
    s.turn = 15;
    let enemy = unit(&mut s, 0, UnitKind::Spearman, hex(4, 3));
    let view = view::player_view(&s, P1);
    let d = view
        .cities
        .iter()
        .find(|cv| cv.id == c)
        .unwrap()
        .detail
        .as_ref()
        .unwrap();
    assert!(d.walls_repair_blocked);
    quiet_turn(&mut s);
    assert_eq!(
        s.cities[&c].walls_damage, 60,
        "paused while enemy is adjacent"
    );

    // Once the enemy leaves without attacking, repair resumes on the very next turn.
    s.units.remove(&enemy);
    let view = view::player_view(&s, P1);
    let d = view
        .cities
        .iter()
        .find(|cv| cv.id == c)
        .unwrap()
        .detail
        .as_ref()
        .unwrap();
    assert!(!d.walls_repair_blocked);
    assert_eq!(d.walls_repair_in, Some(0));
    quiet_turn(&mut s);
    assert_eq!(s.cities[&c].walls_damage, 40, "resumes after enemy leaves");
}

#[test]
fn breached_regular_walls_never_passively_rebuild() {
    let mut s = fixture(&[0, 1]);
    s.turn = 10;
    let c = walled(&mut s, 2);
    s.cities.get_mut(&c).unwrap().walls_damage = combat::walls_max_hp(2) - 5;
    let a = unit(&mut s, 0, UnitKind::Spearman, hex(4, 3));
    let mut fight = battle::plan_fight(&s, a, Target::City(c), FightKind::Melee);
    fight.damage_to_defender = 40;
    fight.damage_to_attacker = 0;
    battle::apply_fights(&mut s, &[fight], &mut Vec::new());
    assert_eq!(s.cities[&c].wall_tier(), 0);
    s.units.clear();

    for _ in 0..15 {
        quiet_turn(&mut s);
    }
    assert_eq!(
        s.cities[&c].wall_tier(),
        0,
        "breached regular walls never rebuild"
    );
    assert_eq!(s.cities[&c].walls_hp(), 0);
}

#[test]
fn siege_gap_repairs_standing_walls_while_adjacent_siege_hold_pauses_repair() {
    // Paired siege-pacing test: same initial damaged walled city (level II, 150 max HP, 90 HP left).
    // Case A: attacker withdraws for a 5-turn gap -> walls repair +20 on turn 5 and +20 on turn 6.
    // Case B: attacker stays adjacent holding the siege without attacking for 6 turns -> 0 repair.
    let setup_siege = || {
        let mut s = fixture(&[0, 1]);
        s.turn = 10;
        let c = walled(&mut s, 2); // 150 max HP
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(4, 3));
        let mut fight = battle::plan_fight(&s, a, Target::City(c), FightKind::Melee);
        fight.damage_to_defender = 120; // 60 damage to walls -> 90/150 left
        fight.damage_to_attacker = 0;
        battle::apply_fights(&mut s, &[fight], &mut Vec::new());
        assert_eq!(s.cities[&c].walls_hp(), 90);
        (s, c, a)
    };

    // Case A: 5-turn gap with no adjacent enemy.
    let (mut gap, c_gap, a_gap) = setup_siege();
    gap.units.remove(&a_gap);
    for _ in 0..5 {
        quiet_turn(&mut gap); // turn 10 (hit) + 4 quiet turns (11..=14)
    }
    assert_eq!(
        gap.cities[&c_gap].walls_hp(),
        90,
        "no repair before 5th quiet turn"
    );
    quiet_turn(&mut gap); // turn 15 (5th quiet turn)
    assert_eq!(gap.cities[&c_gap].walls_hp(), 110, "+20 on 5th quiet turn");
    quiet_turn(&mut gap); // turn 16 (6th quiet turn)
    assert_eq!(gap.cities[&c_gap].walls_hp(), 130, "+20 on 6th quiet turn");

    // Case B: adjacent enemy holds the siege for the exact same turns without attacking.
    let (mut hold, c_hold, _a_hold) = setup_siege();
    for _ in 0..7 {
        quiet_turn(&mut hold); // turns 10..=16 with adjacent enemy present
    }
    assert_eq!(
        hold.cities[&c_hold].walls_hp(),
        90,
        "adjacent enemy holding the siege pauses passive wall repair"
    );
}

#[test]
fn unfinished_walls_protect_even_when_switched_and_damage_is_not_banked() {
    let mut s = fixture(&[0, 1]);
    s.player_mut(P1).faction = Faction::India;
    s.player_mut(P1).techs.insert(TechId::Masonry);
    let c = city(&mut s, 1, hex(5, 3), 3);
    let a = unit(&mut s, 0, UnitKind::Horseman, hex(4, 3));
    let town = s.cities.get_mut(&c).unwrap();
    town.production_stored = 60;
    town.switch_production(Some(walls(0)));
    assert_eq!(town.walls_hp(), 0);
    cities::produce(&mut s, c, 0, &mut vec![]);
    let town = s.cities.get_mut(&c).unwrap();
    assert_eq!(town.walls_hp(), 60);
    assert!(!town.walls_complete());
    town.switch_production(Some(ProductionItem::Building {
        building: BuildingKind::Granary,
    }));
    let mut hit = battle::plan_fight(&s, a, Target::City(c), FightKind::Melee);
    hit.damage_to_defender = 20;
    battle::apply_fights(&mut s, &[hit], &mut vec![]);
    assert_eq!(s.cities[&c].walls_hp(), 50);
    assert!(!economy::can_produce(&s, &s.cities[&c], walls(1)));
    s.cities
        .get_mut(&c)
        .unwrap()
        .switch_production(Some(walls(0)));
    for expected in [60, 70, 80, 90, 100] {
        cities::produce(&mut s, c, 10, &mut vec![]);
        assert_eq!(s.cities[&c].walls_hp(), expected);
        assert_eq!(s.cities[&c].walls_complete(), expected == 100);
    }
}

#[test]
fn the_first_turn_of_walls_comes_after_the_attack() {
    use std::collections::BTreeMap;
    let mut s = fixture(&[0, 1]);
    s.player_mut(P1).techs.insert(TechId::Masonry);
    city(&mut s, 0, hex(1, 1), 3);
    let to = hex(5, 3);
    let c = city(&mut s, 1, to, 3);
    let horse = unit(&mut s, 0, UnitKind::Horseman, hex(4, 3));
    let mut orders = BTreeMap::from([(P0, vec![Order::MoveUnit { unit: horse, to }])]);
    let (bare, _) = rules::resolve_turn(&s, &orders);
    orders.insert(
        P1,
        vec![Order::SetProduction {
            city: c,
            item: walls(0),
        }],
    );
    let (next, _) = rules::resolve_turn(&s, &orders);
    assert!(next.cities[&c].hp < data::CITY_HP);
    assert_eq!(next.cities[&c].hp, bare.cities[&c].hp);
    assert!(next.cities[&c].walls_hp() > 0);
    assert!(!next.cities[&c].walls_complete());
}

#[test]
fn food_construction_matches_the_preview_and_mongols_cannot_build() {
    let mut s = fixture(&[0, 1]);
    let id = city(&mut s, 1, hex(5, 3), 3);
    s.player_mut(P1).techs.insert(TechId::Masonry);
    s.player_mut(P1).faction = Faction::Mongols;
    assert!(!economy::can_produce(&s, &s.cities[&id], walls(0)));
    s.player_mut(P1).faction = Faction::Egypt;
    // Exercise both the Nile and the earlier Food construction rule.
    for earlier in [false, true] {
        let mut s = s.clone();
        if earlier {
            s.setup
                .rule_experiments
                .faction_rules_off
                .insert(crate::experiments::FactionRule::EgyptNile);
        }
        let c = s.cities.get_mut(&id).unwrap();
        c.production_stored = 0;
        c.producing = Some(walls(0));
        c.last_attacked_turn = Some(s.turn);
        let view = crate::view::player_view(&s, P1);
        let detail = view
            .cities
            .iter()
            .find(|c| c.id == id)
            .unwrap()
            .detail
            .as_ref()
            .unwrap();
        let forecast = detail.wall_work.unwrap();
        assert!(forecast > 0);
        assert_eq!(
            cities::egypt_building(&s, &s.cities[&id], walls(0)),
            earlier
        );
        quiet_turn(&mut s);
        assert_eq!(s.cities[&id].walls_hp(), forecast);
    }
}

#[test]
fn no_free_recovery_or_capture_of_unfinished_walls() {
    let mut s = fixture(&[0, 1]);
    s.player_mut(P1).techs.insert(TechId::Masonry);
    let c = city(&mut s, 1, hex(5, 3), 3);
    let town = s.cities.get_mut(&c).unwrap();
    town.production_stored = 0;
    town.producing = Some(walls(0));
    cities::produce(&mut s, c, 61, &mut vec![]);
    s.cities.get_mut(&c).unwrap().switch_production(None);
    for _ in 0..6 {
        quiet_turn(&mut s);
    }
    assert_eq!(s.cities[&c].walls_hp(), 50);
    battle::capture_city(&mut s, c, P0, &mut vec![]);
    assert_eq!(s.cities[&c].wall_tier(), 0);
    assert_eq!(s.cities[&c].walls_fraction, 0);
}

#[test]
fn unused_reinforcement_keeps_the_normal_idle_bank() {
    for (damage, stored, expected) in [(0, 60, 60), (1, 60, 60), (0, 20, 30), (1, 20, 29)] {
        let mut s = fixture(&[0, 1]);
        s.player_mut(P1).faction = Faction::India;
        s.player_mut(P1).techs.insert(TechId::Masonry);
        let c = walled(&mut s, 1);
        let town = s.cities.get_mut(&c).unwrap();
        town.walls_damage = damage;
        town.production_stored = stored;
        town.producing = Some(walls(0));
        cities::produce(&mut s, c, 10, &mut vec![]);
        let town = &s.cities[&c];
        assert_eq!(town.production_stored, expected);
        assert_eq!(town.walls_hp(), 100);
        assert!(town.producing.is_none());
    }
}

#[test]
fn reinforce_after_combat_or_restart_after_a_breach() {
    let mut s = fixture(&[0, 1]);
    s.player_mut(P1).faction = Faction::India;
    s.player_mut(P1).techs.insert(TechId::Masonry);
    let c = walled(&mut s, 1);
    let a = unit(&mut s, 0, UnitKind::Horseman, hex(4, 3));
    let town = s.cities.get_mut(&c).unwrap();
    town.production_stored = 0;
    town.switch_production(Some(walls(0)));
    for (damage, after) in [(100, 60), (120, 10)] {
        let mut hit = battle::plan_fight(&s, a, Target::City(c), FightKind::Melee);
        hit.damage_to_defender = damage;
        hit.damage_to_attacker = 0;
        battle::apply_fights(&mut s, &[hit], &mut vec![]);
        cities::produce(&mut s, c, 10, &mut vec![]);
        assert_eq!(s.cities[&c].walls_hp(), after);
        assert_eq!(s.cities[&c].walls_complete(), after == 60);
    }
}

#[test]
fn upgrade_repairs_below_the_cap_and_reinforcement_works_at_the_cap() {
    let mut s = fixture(&[0, 1]);
    s.player_mut(P1).techs.insert(TechId::Masonry);
    let c = walled(&mut s, 1);
    s.cities.get_mut(&c).unwrap().walls_damage = 60;
    // Below MAX_WALL_UPGRADES: Upgrade Walls adds +10% HP (100 -> 110) and repairs immediately.
    assert!(economy::can_produce(&s, &s.cities[&c], walls(1)));
    let cost = economy::city_production_cost(&s, &s.cities[&c], walls(1));
    s.cities.get_mut(&c).unwrap().producing = Some(walls(1));
    cities::produce(&mut s, c, cost, &mut Vec::new());
    assert_eq!(s.cities[&c].wall_tier(), 1);
    assert_eq!(s.cities[&c].walls_upgrades, 1);
    assert_eq!(s.cities[&c].walls_hp(), 110);
    // At MAX_WALL_UPGRADES: undamaged cannot build; damaged can repair back to full.
    s.cities.get_mut(&c).unwrap().walls_upgrades = data::MAX_WALL_UPGRADES;
    assert!(!economy::can_produce(&s, &s.cities[&c], walls(1)));
    s.cities.get_mut(&c).unwrap().walls_damage = 50;
    assert!(!economy::can_produce(&s, &s.cities[&c], walls(1)));
    assert!(economy::can_produce(&s, &s.cities[&c], walls(0)));
    s.cities.get_mut(&c).unwrap().producing = Some(walls(0));
    cities::produce(&mut s, c, 120, &mut vec![]);
    assert_eq!(s.cities[&c].walls_upgrades, data::MAX_WALL_UPGRADES);
    assert_eq!(s.cities[&c].walls_hp(), 150);
    assert!(!economy::can_produce(&s, &s.cities[&c], walls(1)));
}

#[test]
fn standing_walls_auto_scale_with_owner_era_without_healing_damage() {
    let mut s = fixture(&[0, 1]);
    s.player_mut(P1).techs.insert(TechId::Masonry);
    let c = walled(&mut s, 1);
    s.cities.get_mut(&c).unwrap().walls_upgrades = 2; // +20% -> 120 max HP in Ancient
    assert_eq!(s.cities[&c].walls_max_hp(), 120);
    s.cities.get_mut(&c).unwrap().walls_damage = 40; // 80 HP remaining
    s.cities.get_mut(&c).unwrap().last_attacked_turn = Some(s.turn);
    // Advance P1 to Classical era (era 1 -> wall level 2, base 150, +20% = 180 max HP).
    for tech in crate::eras::era_techs(0) {
        s.player_mut(P1).techs.insert(tech);
    }
    assert_eq!(s.era_of(P1), 1);
    quiet_turn(&mut s);
    assert_eq!(s.cities[&c].wall_tier(), 2);
    assert_eq!(s.cities[&c].walls_max_hp(), 180);
    // Remaining HP stays 80: era-up never repairs damaged walls mid-siege.
    assert_eq!(s.cities[&c].walls_hp(), 80);
}

#[test]
fn a_queue_can_hold_every_remaining_walls_upgrade_and_no_more() {
    let mut s = fixture(&[0, 1]);
    s.player_mut(P1).techs.insert(TechId::Masonry);
    let queue = |c: CityId, items: Vec<ProductionItem>| Order::SetProductionQueue {
        city: c,
        queue: items,
    };
    // Unwalled city: Walls, then all five upgrades, each starting when the one before completes.
    let bare = city(&mut s, 1, hex(8, 3), 3);
    let mut plan = vec![walls(0)];
    plan.extend(std::iter::repeat_n(
        walls(1),
        data::MAX_WALL_UPGRADES as usize,
    ));
    assert!(crate::validate_orders(&s, P1, &[queue(bare, plan.clone())]).is_empty());
    plan.push(walls(1));
    assert_eq!(
        crate::validate_orders(&s, P1, &[queue(bare, plan)]).len(),
        1,
        "a sixth upgrade passes the +50% cap"
    );
    // Walled city with two upgrades: three more fit, a fourth does not.
    let c = walled(&mut s, 1);
    s.cities.get_mut(&c).unwrap().walls_upgrades = 2;
    let three = vec![walls(1); 3];
    assert!(crate::validate_orders(&s, P1, &[queue(c, three.clone())]).is_empty());
    assert_eq!(
        crate::validate_orders(&s, P1, &[queue(c, vec![walls(1); 4])]).len(),
        1
    );
    // The queued upgrades build one after another, each at its own rising price.
    let walled_city = s.cities.get_mut(&c).unwrap();
    walled_city.producing = Some(walls(1));
    walled_city.production_queue = vec![walls(1); 2];
    for done in 3..=5 {
        let cost = economy::city_production_cost(&s, &s.cities[&c], walls(1));
        assert_eq!(cost, data::upgrade_walls_cost(done - 1));
        cities::produce(&mut s, c, cost, &mut Vec::new());
        assert_eq!(s.cities[&c].walls_upgrades, done);
    }
    assert!(s.cities[&c].production_queue.is_empty());
}

#[test]
fn buying_one_queued_walls_upgrade_keeps_the_other_copies() {
    let spear = ProductionItem::Unit {
        unit: UnitKind::Spearman,
    };
    for active_upgrade in [false, true] {
        let mut s = fixture(&[0, 1]);
        s.player_mut(P1).techs.insert(TechId::Masonry);
        s.player_mut(P1).gold = 5000;
        let c = walled(&mut s, 1);
        let city = s.cities.get_mut(&c).unwrap();
        city.producing = Some(if active_upgrade { walls(1) } else { spear });
        city.production_queue = vec![walls(1); 2];
        let buy = Order::BuyItem {
            city: c,
            item: walls(1),
        };
        assert!(crate::validate_orders(&s, P1, std::slice::from_ref(&buy)).is_empty());
        let (next, _) =
            crate::resolve_turn(&s, &std::collections::BTreeMap::from([(P1, vec![buy])]));
        let city = &next.cities[&c];
        assert_eq!(city.walls_upgrades, 1);
        let plan: Vec<_> = city
            .producing
            .into_iter()
            .chain(city.production_queue.iter().copied())
            .collect();
        let copies = plan.iter().filter(|item| **item == walls(1)).count();
        assert_eq!(
            copies,
            if active_upgrade { 2 } else { 1 },
            "active upgrade {active_upgrade}: {plan:?}"
        );
    }
}

// Same ground and incoming orders. Vary the investment already made when the army arrives.
#[test]
fn early_rushes() {
    use crate::rules::test_support::{resolve_fights, war_game};
    use std::collections::BTreeMap;
    for (faction, kind) in [
        (Faction::Mongols, UnitKind::Horseman),
        (Faction::Sparta, UnitKind::Spearman),
        (Faction::Rome, UnitKind::Spearman),
    ] {
        for attackers in [3, 4, 6] {
            for (guard, work) in [
                (0, -1),
                (0, 0),
                (0, 50),
                (0, 90),
                (1, 0),
                (1, 50),
                (1, 90),
                (1, 100),
                (2, -1),
                (2, 0),
                (2, 50),
                (2, 90),
                (2, 100),
            ] {
                let mut s = war_game(7, 12, 10, &[(faction, 0), (Faction::India, 1)]);
                let to = hex(5, 4);
                let c = city(&mut s, 1, to, 3);
                if work >= 0 {
                    s.player_mut(P1).techs.insert(TechId::Masonry);
                }
                let town = s.cities.get_mut(&c).unwrap();
                town.production_stored = 0;
                if work < 0 && guard == 0 {
                    town.producing = Some(ProductionItem::Building {
                        building: BuildingKind::Granary,
                    });
                    town.production_queue.push(ProductionItem::Unit {
                        unit: UnitKind::Settler,
                    });
                    for _ in 0..12 {
                        cities::produce(&mut s, c, 10, &mut vec![]);
                    }
                    assert!(s.cities[&c].buildings.contains(&BuildingKind::Granary));
                    assert!(s.units.values().any(|u| u.kind == UnitKind::Settler));
                } else if work >= 0 {
                    town.producing = Some(walls(0));
                    cities::produce(&mut s, c, work, &mut vec![]);
                    if work == 100 {
                        s.cities.get_mut(&c).unwrap().producing = Some(walls(0));
                    }
                }
                let extra = (guard == 2).then(|| unit(&mut s, 1, UnitKind::Archer, hex(5, 6)));
                let g = (guard > 0).then(|| unit(&mut s, 1, UnitKind::Archer, to));
                let army: Vec<_> = to
                    .neighbors()
                    .into_iter()
                    .take(attackers)
                    .map(|at| unit(&mut s, 0, kind, at))
                    .collect();
                let mut result = "held".to_string();
                for turn in 1..=12 {
                    let Some(target) = army
                        .iter()
                        .filter_map(|id| s.units.get(id))
                        .min_by_key(|u| (u.hp, u.id))
                        .map(|u| u.pos)
                    else {
                        break;
                    };
                    let mut orders = BTreeMap::from([(
                        P0,
                        army.iter()
                            .filter(|u| s.units.contains_key(*u))
                            .map(|&unit| Order::MoveUnit { unit, to })
                            .collect(),
                    )]);
                    if let Some(unit) = g.filter(|u| s.units.contains_key(u)) {
                        orders.insert(P1, vec![Order::RangedAttack { unit, target }]);
                    }
                    if let Some(unit) = extra
                        && let Some(target) = army
                            .iter()
                            .filter_map(|id| s.units.get(id))
                            .filter(|u| u.pos.distance(s.units[&unit].pos) <= 2)
                            .min_by_key(|u| (u.hp, u.id))
                            .map(|u| u.pos)
                    {
                        orders
                            .entry(P1)
                            .or_default()
                            .push(Order::RangedAttack { unit, target });
                    }
                    s = resolve_fights(&s, &orders);
                    if s.cities[&c].owner != P1 {
                        result = format!("fell {turn}");
                        break;
                    }
                    if work >= 0 {
                        cities::produce(&mut s, c, 10, &mut vec![]);
                    }
                    s.turn += 1;
                }
                if guard == 0 && work < 0 || attackers == 6 {
                    assert_ne!(s.cities[&c].owner, P1);
                }
                if guard == 2
                    && attackers == 3
                    && (work == 100 || (work == 50 && faction != Faction::Sparta))
                {
                    assert_eq!(s.cities[&c].owner, P1);
                    assert!(army.iter().all(|id| !s.units.contains_key(id)));
                }
                println!(
                    "{faction:?} {attackers} guard={guard} work={work} {result} hp={} wall={} attackers={}",
                    s.cities[&c].hp,
                    s.cities[&c].walls_hp(),
                    army.iter().filter(|id| s.units.contains_key(*id)).count()
                );
            }
        }
    }
}

#[test]
fn reinforcement_uses_all_output_at_every_wall_level() {
    for level in [1, 3, 5, 9] {
        let mut s = fixture(&[0, 1]);
        s.player_mut(P1).techs.insert(TechId::Masonry);
        let c = walled(&mut s, level);
        let full = s.cities[&c].walls_max_hp();
        let town = s.cities.get_mut(&c).unwrap();
        town.walls_damage = full / 2;
        town.production_stored = 0;
        town.producing = Some(walls(0));
        town.last_attacked_turn = Some(s.turn);
        for _ in 0..12 {
            cities::produce(&mut s, c, 1, &mut vec![]);
        }
        assert_eq!(s.cities[&c].walls_hp(), full * 6 / 10);
        // 48 of the Swiss price of 120 restores the entire missing 40% in one turn.
        cities::produce(&mut s, c, 48, &mut vec![]);
        assert_eq!(s.cities[&c].walls_hp(), full);
        assert_eq!(s.cities[&c].walls_upgrades, 0);
    }
}
