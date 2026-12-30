//! The Walls of Constantinople (rules 81, #487; raised to 10× ordinary Walls in rules 119, #1108):
//! Byzantium's goal and its capital's great walls. They keep the city's Walls at Byzantium's era
//! level with a bar of `CONSTANTINOPLE_WALLS_HP` (10× ordinary Walls at every era, 1,000 to
//! 5,000 HP), recover after five turns without a hit, survive a breach (the Walls fall and rise
//! again) and are destroyed by a capture. The siege tables at the end measure how long a real army
//! takes to breach them through `resolve_turn`.
use crate::combat::{
    self, CONSTANTINOPLE_WALLS_HP, CONSTANTINOPLE_WALLS_QUIET_TURNS,
    CONSTANTINOPLE_WALLS_RECOVERY_PERCENT,
};
use crate::rules::test_support::{city, game as fixture, hex, know_eras_before, unit};
use crate::{events::Event, rules::cities, *};
use std::collections::BTreeMap;

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);

/// A Byzantium (P1) in `era` whose original capital has the Walls of Constantinople, as their
/// completion leaves them; P0 is at War with it.
fn constantinople(era: u8) -> (GameState, CityId) {
    let mut s = fixture(&[0, 1]);
    s.players[1].faction = Faction::Byzantium;
    s.setup.players[1].faction = Faction::Byzantium;
    know_eras_before(&mut s, P1, era);
    let c = city(&mut s, 1, hex(5, 4), 8);
    s.player_mut(P1).techs.insert(TechId::Engineering);
    missions::fixture::begin_great_deed(&mut s, P1);
    s.cities.get_mut(&c).unwrap().producing = Some(ProductionItem::Building {
        building: BuildingKind::WallsOfConstantinople,
    });
    cities::produce(&mut s, c, 10_000, &mut Vec::new());
    assert!(s.cities[&c].has_constantinople_walls());
    (s, c)
}

fn full_bar(level: u8) -> i32 {
    CONSTANTINOPLE_WALLS_HP[usize::from(level) - 1]
}

/// One end-of-turn city phase with nothing attacking, then the next turn.
fn quiet_turn(s: &mut GameState) {
    cities::process_cities(s, &mut Vec::new());
    s.turn += 1;
}

#[test]
fn completing_them_raises_the_walls_to_the_era_level_with_a_bigger_bar() {
    for era in 0..=8 {
        let (s, c) = constantinople(era);
        let level = era + 1;
        let city = &s.cities[&c];
        assert_eq!(city.wall_tier(), level, "era {era}");
        assert_eq!(city.walls_hp(), full_bar(level), "era {era}");
        assert_eq!(city.walls_max_hp(), full_bar(level));
        assert_eq!(full_bar(level), combat::walls_max_hp(level) * 10);
    }
}

#[test]
fn walls_work_is_refused_where_they_stand() {
    let (mut s, c) = constantinople(3);
    s.player_mut(P1).techs.insert(TechId::Masonry);
    s.cities.get_mut(&c).unwrap().walls_damage = 50;
    for building in [BuildingKind::Walls, BuildingKind::UpgradeWalls] {
        let why = economy::production_blocker(
            &s,
            &s.cities[&c],
            ProductionItem::Building { building },
            true,
        );
        assert_eq!(
            why.as_deref(),
            Some(economy::CONSTANTINOPLE_KEEPS_WALLS),
            "{building:?}"
        );
    }
}

#[test]
fn the_bar_recovers_only_after_five_turns_without_a_hit() {
    let (mut s, c) = constantinople(2);
    let max = full_bar(3);
    let step = max * CONSTANTINOPLE_WALLS_RECOVERY_PERCENT / 100;
    let initial = step * 4;
    assert_eq!(CONSTANTINOPLE_WALLS_QUIET_TURNS, 5);
    s.turn = 10;
    {
        let city = s.cities.get_mut(&c).unwrap();
        city.walls_damage = initial;
        city.last_attacked_turn = Some(10);
    }
    // End of the turn it was hit, and of the next four: no recovery.
    quiet_turn(&mut s);
    assert_eq!(s.cities[&c].walls_damage, initial, "the turn of the hit");
    for q in 1..CONSTANTINOPLE_WALLS_QUIET_TURNS {
        quiet_turn(&mut s);
        assert_eq!(s.cities[&c].walls_damage, initial, "quiet turn {q}");
    }
    // The fifth quiet turn ends: it recovers a tenth of the full bar a turn.
    quiet_turn(&mut s);
    assert_eq!(s.cities[&c].walls_damage, initial - step);
    quiet_turn(&mut s);
    assert_eq!(s.cities[&c].walls_damage, initial - 2 * step);
    // A new hit resets the count.
    s.cities.get_mut(&c).unwrap().last_attacked_turn = Some(s.turn);
    let before = s.cities[&c].walls_damage;
    for _ in 0..CONSTANTINOPLE_WALLS_QUIET_TURNS {
        quiet_turn(&mut s);
    }
    assert_eq!(
        s.cities[&c].walls_damage, before,
        "five turns from the new hit"
    );
    quiet_turn(&mut s);
    assert_eq!(s.cities[&c].walls_damage, before - step);
    // It never overshoots: a full bar stays full.
    for _ in 0..20 {
        quiet_turn(&mut s);
    }
    assert_eq!(s.cities[&c].walls_damage, 0);
    assert_eq!(s.cities[&c].walls_hp(), max);
}

#[test]
fn an_era_change_raises_the_level_but_never_repairs_a_damaged_bar() {
    // Damaged: the new levels arrive as damage, so the bar keeps its strength.
    let (mut s, c) = constantinople(2);
    s.turn = 10;
    {
        let city = s.cities.get_mut(&c).unwrap();
        city.walls_damage = 500;
        city.last_attacked_turn = Some(10);
    }
    let hp = s.cities[&c].walls_hp();
    know_eras_before(&mut s, P1, 3);
    quiet_turn(&mut s);
    let city = &s.cities[&c];
    assert_eq!(city.wall_tier(), 4);
    assert_eq!(city.walls_max_hp(), full_bar(4));
    assert_eq!(city.walls_hp(), hp, "no free repair from an era change");
    // Intact: a full bar stays full at the new level.
    let (mut s, c) = constantinople(2);
    know_eras_before(&mut s, P1, 3);
    quiet_turn(&mut s);
    assert_eq!(s.cities[&c].walls_hp(), full_bar(4));
}

#[test]
fn a_breach_knocks_the_walls_down_but_they_rise_again_and_a_capture_ends_them() {
    let (mut s, c) = constantinople(2);
    s.turn = 10;
    {
        let city = s.cities.get_mut(&c).unwrap();
        city.walls_damage = full_bar(3) - 5;
    }
    let a = unit(&mut s, 0, UnitKind::Pikeman, hex(4, 4));
    let mut fight = crate::rules::battle::plan_fight(
        &s,
        a,
        crate::rules::battle::Target::City(c),
        crate::rules::battle::FightKind::Melee,
    );
    fight.damage_to_defender = 40;
    fight.damage_to_attacker = 0;
    let mut events = Vec::new();
    crate::rules::battle::apply_fights(&mut s, &[fight], &mut events);
    let city = &s.cities[&c];
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::WallsBreached { city, .. } if *city == c))
    );
    assert_eq!(city.wall_tier(), 0, "the Walls are down");
    assert!(
        city.has_constantinople_walls(),
        "the great walls still stand"
    );
    assert!(city.hp < data::CITY_HP, "the rest of the hit carried on");
    assert!(crate::goals::met(&s, P1), "the goal holds while they stand");
    // Five quiet turns later they rise again at the era's level, holding a tenth of the bar.
    s.units.clear();
    for _ in 0..CONSTANTINOPLE_WALLS_QUIET_TURNS {
        quiet_turn(&mut s);
        assert_eq!(s.cities[&c].wall_tier(), 0);
    }
    quiet_turn(&mut s);
    let city = &s.cities[&c];
    assert_eq!(city.wall_tier(), 3);
    assert_eq!(
        city.walls_hp(),
        full_bar(3) * CONSTANTINOPLE_WALLS_RECOVERY_PERCENT / 100
    );
    // A capture destroys them: the captor keeps no Walls and no goal.
    s.cities.get_mut(&c).unwrap().hp = 0;
    crate::rules::battle::capture_city(&mut s, c, P0, &mut Vec::new());
    let city = &s.cities[&c];
    assert!(!city.has_constantinople_walls());
    assert_eq!((city.wall_tier(), city.walls_hp()), (0, 0));
    assert!(!crate::goals::met(&s, P1));
    assert!(!crate::goals::met(&s, P0));
}

// ---------- How long a siege takes ----------

/// The first unit of `class` from era `era` (0-based) the attacker's faction can field.
fn kind_of(class: UnitClass, era: u8) -> UnitKind {
    UnitKind::ALL
        .into_iter()
        .find(|k| data::unit_class(*k) == Some(class) && data::unit_era_tier(*k) == era)
        .unwrap_or_else(|| panic!("no {class:?} in era {era}"))
}

/// An attacker (P0, era `attacker_era`) with `ranged` shooters two tiles out and `melee` units
/// beside the city (all with Siege where it can be bought), against Constantinople in
/// `defender_era`. Every turn each unit attacks the city; the result is the turn count to the
/// breach (None if the army breaks first or 15 turns pass). The city has no garrison: a garrison
/// would only lengthen the siege.
fn siege(
    seed: u64,
    defender_era: u8,
    attacker_era: u8,
    ranged: usize,
    melee: usize,
) -> Option<u32> {
    let (mut s, c) = constantinople(defender_era);
    s.setup.seed = seed;
    // The attacker's own city, far off, keeps it in the game.
    city(&mut s, 0, hex(11, 9), 3);
    // A treasury that pays the army's upkeep for the whole siege.
    s.player_mut(P0).gold = 100_000;
    know_eras_before(&mut s, P0, attacker_era);
    // The attacker's own era's first four technologies (its era stays `attacker_era`), so Siege
    // reaches as far as its era allows.
    s.player_mut(P0).techs.extend(
        TechId::ALL
            .into_iter()
            .filter(|t| crate::eras::era_of_tech(*t) == attacker_era)
            .take(4),
    );
    assert_eq!(s.era_of(P0), attacker_era);
    let at = s.cities[&c].pos;
    let ring1: Vec<_> = at.neighbors().into_iter().collect();
    let ring2: Vec<_> = at
        .within(2)
        .into_iter()
        .filter(|h| h.distance(at) == 2)
        .collect();
    let mut army = Vec::new();
    for h in ring2.iter().take(ranged) {
        army.push(unit(
            &mut s,
            0,
            kind_of(UnitClass::Ranged, attacker_era),
            *h,
        ));
    }
    for h in ring1.iter().take(melee) {
        army.push(unit(&mut s, 0, kind_of(UnitClass::Melee, attacker_era), *h));
    }
    for id in &army {
        let u = s.units.get_mut(id).unwrap();
        u.siege = !data::built_in_siege(u.kind);
    }
    for turn in 1..=15 {
        let orders: Vec<Order> = army
            .iter()
            .filter_map(|id| s.units.get(id))
            .map(|u| {
                if data::unit_class(u.kind) == Some(UnitClass::Ranged) {
                    Order::RangedAttack {
                        unit: u.id,
                        target: at,
                    }
                } else {
                    Order::MoveUnit { unit: u.id, to: at }
                }
            })
            .collect();
        if orders.is_empty() {
            return None;
        }

        let (next, events) = crate::rules::resolve_turn(&s, &BTreeMap::from([(P0, orders)]));
        s = next;
        if events
            .iter()
            .any(|e| matches!(e, Event::WallsBreached { city, .. } if *city == c))
        {
            return Some(turn);
        }
    }
    None
}

/// Mean turns to breach over 16 dice seeds (a failed siege counts as 16), as tenths.
fn mean_breach(defender_era: u8, attacker_era: u8, ranged: usize, melee: usize) -> (u32, u32) {
    let runs: Vec<Option<u32>> = (0..16)
        .map(|seed| siege(1_000 + seed, defender_era, attacker_era, ranged, melee))
        .collect();
    let failed = runs.iter().filter(|r| r.is_none()).count() as u32;
    let total: u32 = runs.iter().map(|r| r.unwrap_or(16)).sum();
    (total * 10 / 16, failed)
}

// Measured 2026-12-07 at rules 119 (#1108, 10× ordinary Walls: 1,000..5,000 HP; deterministic
// combat, pop-8 Constantinople with no garrison):
// - Fixed 3+3 Siege army (no replacements): wiped out before breaching in Classical..Machine Age;
//   breaches in 15t (World War), 11t (Modern), 8t (Future).
// - Persistent 3+3 Siege army (replacing losses): 15–16t (7–10 losses) in Classical..Industrial,
//   13t (4L) Machine Age, 11t (3L) World War, 10t (2L) Modern, 7t (1L) Future.
// - Heavy 6+6 Siege army (no replacements): breaches in 5–8 turns across Classical..Future.

#[test]
fn a_fixed_small_siege_fails_early_while_a_massive_assault_breaches() {
    // At 10× ordinary Walls, an unsupported 3+3 contemporary army cannot breach Constantinople in
    // Classical through Machine Age, whereas a massive 6+6 Siege army breaches in every era.
    let small: Vec<_> = (1..=8).map(|era| mean_breach(era, era, 3, 3)).collect();
    let massive: Vec<_> = (1..=8).map(|era| mean_breach(era, era, 6, 6)).collect();
    println!("3+3 {small:?} 6+6 {massive:?}");
    for (era, (_tenths, failed)) in (1..=5).zip(small) {
        assert_eq!(failed, 16, "fixed 3+3 should fail in era {era}");
    }
    for era in 1..=8 {
        let (tenths, failed) = mean_breach(era, era, 6, 6);
        assert_eq!(failed, 0, "6+6 should breach in era {era}");
        assert!(
            (30..=100).contains(&tenths),
            "6+6 breach in era {era}: {tenths} tenths"
        );
    }
}

#[test]
fn weaker_or_older_armies_take_longer_and_bigger_or_newer_ones_less() {
    for era in 1..=8 {
        let heavy = mean_breach(era, era, 6, 6).0;
        assert!(mean_breach(era, era, 3, 3).0 > heavy, "smaller, era {era}");
        assert!(
            mean_breach(era, era - 1, 6, 6).0 > heavy,
            "older, era {era}"
        );
        if era < 8 {
            assert!(
                mean_breach(era, era + 1, 6, 6).0 < heavy,
                "newer, era {era}"
            );
        }
    }
}
