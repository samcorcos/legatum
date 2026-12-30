use super::*;
use crate::fixture::{ENEMY, ME, ViewBuilder, planner};
use legatum_core::view::PlayerView;
use legatum_core::{AiDifficulty, UnitKind};

const HOME: Hex = Hex::new(10, 8);

/// A Hard Rome with `cities` cities in a row four hexes apart (the tightest legal spacing),
/// the first at `HOME`, each with a level-0 guard inside.
fn rome(cities: u32) -> ViewBuilder {
    let mut b = ViewBuilder::new(48, 24).faction(Faction::Rome);
    for i in 0..cities {
        let pos = Hex::new(HOME.q + 4 * i as i32, HOME.r);
        b = b
            .city(i + 1, ME, pos, 3)
            .unit(100 + i, ME, UnitKind::Spearman, pos);
    }
    b
}

fn veteran(b: ViewBuilder, id: u32, pos: Hex, hp: i32) -> ViewBuilder {
    let mut v = b.unit_hp(id, ME, UnitKind::Spearman, pos, hp).build();
    let u = v.units.iter_mut().find(|u| u.id == UnitId(id)).unwrap();
    u.level = 1;
    u.xp = Some(20);
    ViewBuilder { view: v }
}

fn hard(v: &PlayerView, gene: i32) -> Planner<'_> {
    let mut p = planner(v, 7);
    p.difficulty = AiDifficulty::Hard;
    p.decisions.rome_found_now = gene;
    p
}

fn founds(p: &Planner<'_>, unit: u32) -> bool {
    p.orders.contains(&Order::FoundCity { unit: UnitId(unit) })
}

fn walks(p: &Planner<'_>, unit: u32) -> Option<Hex> {
    p.orders.iter().find_map(|o| match o {
        Order::MoveUnit { unit: id, to } | Order::MoveUnitPath { unit: id, to, .. }
            if *id == UnitId(unit) =>
        {
            Some(*to)
        }
        _ => None,
    })
}

fn legal(v: &PlayerView, h: Hex) -> bool {
    legatum_core::settlement::known_legal_site(v, h)
}

/// A legal site exactly four hexes below the first city, and one below the third.
fn sites(v: &PlayerView) -> (Hex, Hex) {
    let (a, b) = (
        Hex::new(HOME.q, HOME.r + 4),
        Hex::new(HOME.q + 8, HOME.r + 4),
    );
    assert!(legal(v, a) && legal(v, b));
    assert!(a.distance(b) > 3);
    (a, b)
}

fn at_peace(mut v: PlayerView) -> PlayerView {
    v.diplomacy.legacy = false;
    v
}

#[test]
fn every_veteran_founds_up_to_six_cities_then_stays_a_soldier() {
    // Four cities, four guards and two veterans: both veterans found in the same turn up to 6.
    let base = at_peace(rome(4).build());
    let (a, b) = sites(&base);
    let v = at_peace(veteran(veteran(rome(4), 1, a, 100), 2, b, 100).build());
    let mut on = hard(&v, 1);
    on.plan_settlers();
    assert!(founds(&on, 1) && founds(&on, 2), "{:?}", on.orders);
    // At 10+ cities, veterans stay as soldiers instead of founding past the cap.
    let v10 = at_peace(veteran(veteran(rome(10), 1, a, 100), 2, b, 100).build());
    let mut capped = hard(&v10, 1);
    capped.plan_settlers();
    assert!(
        !founds(&capped, 1) && !founds(&capped, 2),
        "{:?}",
        capped.orders
    );
}

#[test]
fn one_city_rome_keeps_a_standing_army_and_respects_public_war_through_fog() {
    // 1-city Rome with only 1 soldier (the veteran itself) refuses to spend its last soldier.
    let base = at_peace(
        ViewBuilder::new(48, 24)
            .faction(Faction::Rome)
            .city(1, ME, HOME, 3)
            .build(),
    );
    let (a, _) = sites(&base);
    let solo = at_peace(
        veteran(
            ViewBuilder::new(48, 24)
                .faction(Faction::Rome)
                .city(1, ME, HOME, 3),
            1,
            a,
            100,
        )
        .build(),
    );
    let mut p_solo = hard(&solo, 1);
    p_solo.plan_settlers();
    assert!(
        !founds(&p_solo, 1),
        "must not spend only soldier: {:?}",
        p_solo.orders
    );

    // Adding a capital guard lets 1-city Rome found at peace (leaving 1 soldier).
    let peace_two = at_peace(veteran(rome(1), 1, a, 100).build());
    let mut p_peace = hard(&peace_two, 1);
    p_peace.plan_settlers();
    assert!(
        founds(&p_peace, 1),
        "should found with guard at peace: {:?}",
        p_peace.orders
    );

    // At public War with ENEMY even with zero revealed enemy cities, wartime floor (cities + 1 = 2)
    // holds back a 2-soldier Rome from founding.
    let war_fogged = veteran(rome(1), 1, a, 100).build();
    assert!(war_fogged.at_war(ME, ENEMY));
    assert!(war_fogged.cities.iter().all(|c| c.owner == ME));
    let mut p_war = hard(&war_fogged, 1);
    p_war.plan_settlers();
    assert!(
        !founds(&p_war, 1),
        "must respect public war even when enemy cities are in fog: {:?}",
        p_war.orders
    );
}

#[test]
fn a_veteran_off_a_site_walks_to_the_nearest_one_and_keeps_it() {
    // One hex short of the tight sites beside the city: it takes one a single march away.
    let base = at_peace(rome(2).build());
    let (a, _) = sites(&base);
    let start = Hex::new(a.q, a.r - 1);
    assert!(!legal(&base, start));
    let v = at_peace(veteran(rome(2), 1, start, 100).build());
    let mut p = hard(&v, 1);
    p.plan_settlers();
    let to = walks(&p, 1).expect("a march to a site");
    assert!(legal(&v, to) && start.distance(to) <= 2, "{to:?}");
    assert_eq!(p.campaigns.rome_found_sites.get(&UnitId(1)), Some(&to));
    assert!(p.rome_founders_now.contains(&UnitId(1)));
    // Next turn another site is just as near: the remembered one stands.
    let other = start
        .neighbors()
        .into_iter()
        .find(|h| *h != to && legal(&v, *h))
        .expect("a second site beside it");
    let mut again = hard(&v, 1);
    again.campaigns.rome_found_sites.insert(UnitId(1), other);
    again.plan_settlers();
    assert_eq!(walks(&again, 1), Some(other));
}

#[test]
fn a_remembered_site_that_stops_being_legal_is_replaced() {
    let base = at_peace(rome(2).build());
    let (a, _) = sites(&base);
    let start = Hex::new(a.q, a.r - 1);
    let v = at_peace(veteran(rome(2), 1, start, 100).build());
    let mut p = hard(&v, 1);
    // A tile inside the first city's spacing: no longer a site.
    let stale = Hex::new(HOME.q, HOME.r + 2);
    assert!(!legal(&v, stale));
    p.campaigns.rome_found_sites.insert(UnitId(1), stale);
    p.plan_settlers();
    let to = walks(&p, 1).expect("a march to a site");
    assert!(to != stale && legal(&v, to), "{to:?}");
}

#[test]
fn two_veterans_never_take_sites_inside_each_others_spacing() {
    let base = at_peace(rome(2).build());
    let (a, _) = sites(&base);
    let beside = a.neighbors()[0];
    assert!(legal(&base, beside));
    // Include one extra guard so the peacetime standing-army floor lets both veterans found.
    let v = at_peace(
        veteran(
            veteran(
                rome(2).unit(99, ME, UnitKind::Spearman, Hex::new(HOME.q + 1, HOME.r)),
                1,
                a,
                100,
            ),
            2,
            beside,
            100,
        )
        .build(),
    );
    let mut p = hard(&v, 1);
    p.plan_settlers();
    assert!(founds(&p, 1), "{:?}", p.orders);
    assert!(!founds(&p, 2), "found orders within spacing all fail");
    let to = walks(&p, 2).expect("the second veteran walks on");
    assert!(to.distance(a) > 3 && legal(&v, to), "{to:?}");
}

#[test]
fn the_garrison_of_a_city_under_attack_and_a_wounded_veteran_do_not_found() {
    // The veteran is the unit inside the city and an at-war Spearman stands two hexes away.
    let enemy = Hex::new(HOME.q + 2, HOME.r);
    let v = veteran(
        ViewBuilder::new(48, 24)
            .faction(Faction::Rome)
            .city(1, ME, HOME, 3)
            .unit(50, ENEMY, UnitKind::Spearman, enemy),
        1,
        HOME,
        100,
    )
    .build();
    assert!(v.at_war(ME, ENEMY));
    let mut p = hard(&v, 1);
    assert_eq!(p.rome_founder_kept(&v.units[1]), Some(Kept::Garrison));
    p.plan_settlers();
    assert!(!p.rome_founders_now.contains(&UnitId(1)));
    assert!(!founds(&p, 1) && walks(&p, 1).is_none(), "{:?}", p.orders);
    // The rules refuse a wounded founder: it is not sent.
    let base = rome(2).build();
    let (a, _) = sites(&base);
    let v = veteran(rome(2), 1, a, 60).build();
    let mut p = hard(&v, 1);
    p.plan_settlers();
    assert!(!founds(&p, 1), "{:?}", p.orders);
}

#[test]
fn a_wounded_veteran_leaves_a_siege_below_half_health_but_not_a_fallen_city() {
    // Once Rome has 3 cities, the opening siege keeps a lightly wounded veteran at the walls,
    // not a badly hurt one (unless the city is already at 0 HP).
    let rival = Hex::new(HOME.q + 14, HOME.r);
    let at = Hex::new(rival.q - 1, rival.r);
    for (hp, city_hp, stays) in [(70, 100, true), (40, 100, false), (40, 0, true)] {
        let mut v = veteran(rome(3).city(50, ENEMY, rival, 3), 1, at, hp).build();
        v.cities.iter_mut().find(|c| c.pos == rival).unwrap().hp = city_hp;
        let mut p = hard(&v, 1);
        // `rome_opening_finish` rests wounded units at the siege; off, to test this rule alone.
        p.decisions.rome_opening_finish = 0;
        p.campaigns.rome_opening_target = Some(legatum_core::CityId(50));
        assert!(p.rome_opening_active());
        let u = v.units.iter().find(|u| u.id == UnitId(1)).unwrap();
        assert_eq!(p.rome_founder_kept(u), Some(Kept::Siege));
        assert_eq!(p.rome_wounded_fights_on(u), stays, "hp {hp} city {city_hp}");
    }
}

#[test]
fn replacement_melee_override_stops_past_early_expansion() {
    // Past 5 cities, Rome stops forcing melee-only replacement builds so cities can invest in
    // buildings, science, and combined arms.
    let v = rome(6).build();
    let mut p = hard(&v, 1);
    p.plan_cities();
    let melee_orders = p
        .orders
        .iter()
        .filter(|o| {
            matches!(o, Order::SetProduction {
                item: legatum_core::ProductionItem::Unit { unit },
                ..
            } if data::unit_class(*unit) == Some(UnitClass::Melee))
        })
        .count();
    assert_eq!(
        melee_orders, 0,
        "past 5 cities Rome should not force melee-only spam"
    );
}

const FALLEN: Hex = Hex::new(HOME.q + 8, HOME.r);

/// Rome at war beside a fallen (0 HP) enemy city, a veteran (unit 1) adjacent to it and an
/// optional fresh recruit (unit 2) `recruit` hexes west of the city.
fn fallen_city(recruit: Option<i32>) -> PlayerView {
    let mut b = ViewBuilder::new(48, 24)
        .faction(Faction::Rome)
        .city(1, ME, HOME, 3)
        .city(5, ENEMY, FALLEN, 3);
    if let Some(d) = recruit {
        b = b.unit(
            2,
            ME,
            UnitKind::Spearman,
            Hex::new(FALLEN.q - d, FALLEN.r + 1),
        );
    }
    let mut v = veteran(b, 1, Hex::new(FALLEN.q - 1, FALLEN.r), 100).build();
    let city = v.cities.iter_mut().find(|c| c.pos == FALLEN).unwrap();
    city.hp = 0;
    city.visible = true;
    city.occupation_lock = Some(ENEMY);
    assert!(v.at_war(ME, ENEMY));
    v
}

fn enter(p: &mut Planner<'_>, unit: u32) -> bool {
    p.unit_order(
        UnitId(unit),
        Order::MoveUnit {
            unit: UnitId(unit),
            to: FALLEN,
        },
    )
}

#[test]
fn the_veteran_captures_the_fallen_city_itself_with_a_recruit_in_reach() {
    let v = fallen_city(Some(1));
    let mut p = hard(&v, 1);
    assert!(enter(&mut p, 1));
    assert_eq!(walks(&p, 1), Some(FALLEN));
    assert!(walks(&p, 2).is_none());
}

#[test]
fn second_veteran_founds_when_first_takes_the_last_spare_iron() {
    // Two eligible Roman Spearman veterans standing on distinct founding sites with enough
    // Gold for both Legionary upgrades, but only 1 spare Iron: the first upgrades for the
    // Pop-2 Legionary founding and the second falls back to founding immediately.
    let base = at_peace(rome(4).build());
    let (a, b) = sites(&base);
    let mut v = at_peace(veteran(veteran(rome(4), 1, a, 100), 2, b, 100).build());
    v.economy.gold = 500;
    for id in [UnitId(1), UnitId(2)] {
        let u = v.units.iter_mut().find(|u| u.id == id).unwrap();
        u.upgrade_to = Some(UnitKind::Phalangite);
        u.upgrade_cost = Some(100);
        u.upgrade_need = Some(legatum_core::Resource::Iron);
        u.upgrade_supply_blocker = None;
    }
    v.supply.push(legatum_core::resources::SupplyView {
        resource: legatum_core::Resource::Iron,
        revealed_by: None,
        revealed: true,
        supplied: Default::default(),
        deposits: Vec::new(),
        used: Default::default(),
        idle: Vec::new(),
        undelivered: Vec::new(),
        held: Vec::new(),
        spare: 1,
    });
    let mut p = hard(&v, 1);
    p.plan_settlers();
    let upgrades: Vec<UnitId> = p
        .orders
        .iter()
        .filter_map(|o| match o {
            Order::UpgradeUnit { unit } => Some(*unit),
            _ => None,
        })
        .collect();
    let founds: Vec<UnitId> = p
        .orders
        .iter()
        .filter_map(|o| match o {
            Order::FoundCity { unit } => Some(*unit),
            _ => None,
        })
        .collect();
    assert_eq!(
        upgrades.len(),
        1,
        "only one veteran should consume the 1 spare Iron: {:?}",
        p.orders
    );
    assert_eq!(
        founds.len(),
        1,
        "the second veteran should fall back to FoundCity: {:?}",
        p.orders
    );
    assert_ne!(
        upgrades[0], founds[0],
        "each veteran should receive one order: {:?}",
        p.orders
    );
    assert_eq!(
        p.gold_left, 400,
        "gold should only be deducted for the single upgrade"
    );
}

#[test]
fn wounded_veteran_heals_before_founding_in_order_generation_and_turn_resolution() {
    use crate::Brain;
    let site = Hex::new(HOME.q, HOME.r + 4);
    let far_rival = Hex::new(HOME.q + 16, HOME.r);
    let v = at_peace(veteran(rome(1).city(99, ENEMY, far_rival, 3), 1, site, 85).build());
    let prior = crate::search::prior_map(&v, 1049);
    let mut state = crate::search::determinize(&v, &prior, 1049);
    let mut brain = crate::ScriptedBrain::with_difficulty(
        Faction::Rome,
        1,
        ME,
        legatum_core::AiDifficulty::Hard,
    );

    // Turn 1: veteran is wounded (85 HP < 100 HP) — must not issue FoundCity, and turn
    // resolution heals it without founding a second city yet.
    let view1 = legatum_core::player_view(&state, ME);
    let orders1 = brain.plan(&view1);
    assert!(
        legatum_core::rules::validate_orders(&state, ME, &orders1).is_empty(),
        "turn-1 orders must validate: {:?}",
        orders1
    );
    assert!(
        !orders1
            .iter()
            .any(|o| matches!(o, Order::FoundCity { unit } if *unit == UnitId(1))),
        "wounded veteran at 85 HP must not issue FoundCity: {:?}",
        orders1
    );
    let (next, _) =
        legatum_core::resolve_turn(&state, &std::collections::BTreeMap::from([(ME, orders1)]));
    state = next;
    let cities_after_t1 = state.cities.values().filter(|c| c.owner == ME).count();
    assert_eq!(
        cities_after_t1, 1,
        "wounded veteran must not have founded a city on turn 1"
    );

    // Once healed to full HP on the founding site, order generation issues FoundCity and
    // turn resolution creates Rome's second city.
    let vet = state.units.get_mut(&UnitId(1)).unwrap();
    vet.hp = data::UNIT_HP;
    vet.pos = site;
    let view2 = legatum_core::player_view(&state, ME);
    let orders2 = brain.plan(&view2);
    assert!(
        legatum_core::rules::validate_orders(&state, ME, &orders2).is_empty(),
        "turn-2 orders must validate: {:?}",
        orders2
    );
    assert!(
        orders2
            .iter()
            .any(|o| matches!(o, Order::FoundCity { unit } if *unit == UnitId(1))),
        "healed full-HP veteran must issue FoundCity: {:?}",
        orders2
    );
    let (after_found, _) =
        legatum_core::resolve_turn(&state, &std::collections::BTreeMap::from([(ME, orders2)]));
    let cities_after_t2 = after_found
        .cities
        .values()
        .filter(|c| c.owner == ME)
        .count();
    assert_eq!(
        cities_after_t2, 2,
        "turn resolution of FoundCity must create Rome's second city"
    );
}

#[test]
fn hard_rome_opportunistically_founds_colonia_at_ten_cities_only_when_found_now_enabled() {
    let base = at_peace(rome(10).build());
    let (a, _) = sites(&base);
    // Level-3 veteran on a qualifying Colonia border site founds even at 10 cities (+2 VP).
    let mut v10 = at_peace(veteran(rome(10), 1, a, 100).build());
    crate::fixture::begin_great_deed(&mut v10);
    v10.units
        .iter_mut()
        .find(|u| u.id == UnitId(1))
        .unwrap()
        .level = legatum_core::goals::COLONIA_LEVEL;
    // Place an explored rival-owned tile 2 hexes from `a` so `a` is a known Colonia site.
    let rival_hex = Hex::new(a.q, a.r + 2);
    let idx = v10.index(rival_hex).unwrap();
    v10.tiles[idx].explored = true;
    v10.tiles[idx].owner = Some(ENEMY);
    let mut p10 = hard(&v10, 1);
    p10.plan_settlers();
    assert!(
        founds(&p10, 1),
        "level-3 Colonia founder on a border site must found even at 10 cities: {:?}",
        p10.orders
    );

    // Custom profile with `rome_found_now = 0`: wounded Level-3 veteran at 10 cities must NOT
    // be pulled into Colonia-only healing/retreat when the Colonia-aware planner is disabled.
    let mut v_wounded = v10.clone();
    v_wounded
        .units
        .iter_mut()
        .find(|u| u.id == UnitId(1))
        .unwrap()
        .hp = 60;
    let mut p_off = hard(&v_wounded, 1);
    p_off.decisions.rome_found_now = 0;
    p_off.plan_settlers();
    assert!(
        p_off.orders.is_empty(),
        "disabled rome_found_now must not reserve a wounded Level-3 veteran at 10 cities: {:?}",
        p_off.orders
    );

    // Custom profile with `rome_found_now = 0` at 6 cities: fallback founding stops at 6 cities,
    // so a wounded Level-2 veteran must NOT be pulled into a healing skip.
    let mut v6 = at_peace(veteran(rome(6), 1, a, 60).build());
    v6.units
        .iter_mut()
        .find(|u| u.id == UnitId(1))
        .unwrap()
        .level = 2;
    let mut p6_off = hard(&v6, 1);
    p6_off.decisions.rome_found_now = 0;
    p6_off.plan_settlers();
    assert!(
        p6_off.orders.is_empty(),
        "disabled rome_found_now must not reserve a wounded Level-2 veteran at 6 cities: {:?}",
        p6_off.orders
    );

    // Even with `rome_found_now = 1`, a wounded Level-3 veteran at 10 cities on a map with zero
    // legal Colonia sites must NOT be pulled out of combat to heal.
    let mut v10_no_site = v_wounded.clone();
    v10_no_site.tiles[idx].owner = None;
    let mut p10_no_site = hard(&v10_no_site, 1);
    p10_no_site.plan_settlers();
    assert!(
        p10_no_site.orders.is_empty(),
        "wounded Level-3 veteran at 10 cities with no legal Colonia site must stay free: {:?}",
        p10_no_site.orders
    );
}

#[test]
fn hard_rome_upgrades_wounded_veteran_inside_castrum_for_instant_heal() {
    let mut v = at_peace(veteran(rome(2).gold(200), 1, HOME, 60).build());
    v.cities[0].walls = true;
    let u = v.units.iter_mut().find(|u| u.id == UnitId(1)).unwrap();
    u.upgrade_to = Some(UnitKind::Phalangite);
    u.upgrade_cost = Some(40);
    // Test through the real caller (`plan_settlers`) so Castrum upgrade-heal runs BEFORE
    // safe-wounded `SkipUnit` claims the veteran.
    let mut p = hard(&v, 1);
    p.plan_settlers();
    assert!(
        p.orders.contains(&Order::UpgradeUnit { unit: UnitId(1) }),
        "wounded Roman veteran in a Castrum must upgrade via plan_settlers instead of SkipUnit: {:?}",
        p.orders
    );
    assert!(
        !p.orders.contains(&Order::SkipUnit { unit: UnitId(1) }),
        "upgraded Castrum veteran must not also receive SkipUnit: {:?}",
        p.orders
    );

    // Expenditure guard: insufficient gold must fall back to SkipUnit without upgrading.
    let mut v_poor = v.clone();
    v_poor.economy.gold = 10;
    let mut p_poor = hard(&v_poor, 1);
    p_poor.plan_settlers();
    assert!(
        !p_poor
            .orders
            .contains(&Order::UpgradeUnit { unit: UnitId(1) }),
        "insufficient gold must not trigger Castrum upgrade heal: {:?}",
        p_poor.orders
    );

    // Without Walls (no Castrum), the wounded veteran must rest rather than upgrade here.
    let mut v_open = v.clone();
    v_open.cities[0].walls = false;
    let mut p_open = hard(&v_open, 1);
    p_open.plan_settlers();
    assert!(
        !p_open
            .orders
            .contains(&Order::UpgradeUnit { unit: UnitId(1) }),
        "unwalled city must not trigger Castrum upgrade heal: {:?}",
        p_open.orders
    );

    // When `RomeCastrum` rule is ablated off, the Castrum upgrade heal pass must stay silent.
    let mut v_off = v.clone();
    v_off
        .rule_experiments
        .faction_rules_off
        .insert(legatum_core::experiments::FactionRule::RomeCastrum);
    let mut p_off = hard(&v_off, 1);
    p_off.plan_settlers();
    assert!(
        !p_off
            .orders
            .contains(&Order::UpgradeUnit { unit: UnitId(1) }),
        "ablated RomeCastrum must not trigger Castrum upgrade heal: {:?}",
        p_off.orders
    );
}

#[test]
fn hard_rome_sparta_capital_rush_prioritizes_masonry_and_releases_melee_stream() {
    // 1. Neutral Spartan military unit within 8 hexes with NO known Spartan city:
    //    must boost Masonry by +300 in research.rs.
    let mut v_unit = at_peace(
        rome(1)
            .unit(50, ENEMY, UnitKind::Spearman, Hex::new(HOME.q + 5, HOME.r))
            .build(),
    );
    v_unit.turn = 10;
    v_unit.cities[0].is_capital = true;
    v_unit.cities[0].walls = false;
    v_unit.players[ENEMY.0 as usize].faction = Faction::Sparta;
    v_unit.research.known.clear();
    let masonry_sparta_unit = hard(&v_unit, 1).tech_value(legatum_core::TechId::Masonry);

    let mut v_egypt_unit = v_unit.clone();
    v_egypt_unit.players[ENEMY.0 as usize].faction = Faction::Egypt;
    let masonry_egypt_unit = hard(&v_egypt_unit, 1).tech_value(legatum_core::TechId::Masonry);
    assert!(
        masonry_sparta_unit >= masonry_egypt_unit + 300,
        "neutral Spartan unit near unwalled 1-city capital must boost Masonry by +300 (sparta={masonry_sparta_unit}, egypt={masonry_egypt_unit})"
    );

    // 2. Friendly/teammate Spartan city (`MATE`) and allied Spartan city must leave Masonry unchanged.
    let mut v_mate = at_peace(
        rome(1)
            .city(50, crate::fixture::MATE, Hex::new(HOME.q + 8, HOME.r), 2)
            .build(),
    );
    v_mate.turn = 10;
    v_mate.cities[0].is_capital = true;
    v_mate.cities[0].walls = false;
    v_mate.players[crate::fixture::MATE.0 as usize].faction = Faction::Sparta;
    v_mate.research.known.clear();
    let masonry_mate = hard(&v_mate, 1).tech_value(legatum_core::TechId::Masonry);
    assert_eq!(
        masonry_mate, masonry_egypt_unit,
        "teammate Spartan city must not trigger the Masonry rush boost"
    );

    let mut v_ally = at_peace(
        rome(1)
            .city(50, ENEMY, Hex::new(HOME.q + 8, HOME.r), 2)
            .build(),
    );
    v_ally.turn = 10;
    v_ally.cities[0].is_capital = true;
    v_ally.cities[0].walls = false;
    v_ally.players[ENEMY.0 as usize].faction = Faction::Sparta;
    v_ally.research.known.clear();
    let me_team = v_ally.team_of(ME);
    let enemy_team = v_ally.team_of(ENEMY);
    if let Some(rel) = v_ally
        .diplomacy
        .relations
        .iter_mut()
        .find(|r| r.between(me_team, enemy_team))
    {
        rel.state = legatum_core::diplomacy::RelationState::Alliance;
    } else {
        v_ally
            .diplomacy
            .relations
            .push(legatum_core::diplomacy::Relation {
                a: me_team,
                b: enemy_team,
                state: legatum_core::diplomacy::RelationState::Alliance,
                effective_turn: 1,
                guarantee_until: 0,
                version: 0,
                security: None,
                war_id: None,
                declarers: Vec::new(),
            });
    }
    assert!(v_ally.allied(ME, ENEMY));
    let masonry_ally = hard(&v_ally, 1).tech_value(legatum_core::TechId::Masonry);
    assert_eq!(
        masonry_ally, masonry_egypt_unit,
        "allied Spartan city must not trigger the Masonry rush boost"
    );

    // 3. Production choice: neutral Spartan force within 6 hexes releases
    //    `rome_capital_melee_stream` so the unwalled capital builds Walls when Masonry is known
    //    (whereas a non-Spartan neutral force at the same distance keeps pumping Spearmen).
    let mut v_prod = at_peace(
        ViewBuilder::new(48, 24)
            .faction(Faction::Rome)
            .known_techs(&[legatum_core::TechId::Masonry])
            .city(1, ME, HOME, 3)
            .unit(100, ME, UnitKind::Spearman, HOME)
            .unit(10, ME, UnitKind::Archer, HOME)
            .city(60, ENEMY, Hex::new(HOME.q + 9, HOME.r), 2)
            .unit(50, ENEMY, UnitKind::Spearman, Hex::new(HOME.q + 4, HOME.r))
            .unit(51, ENEMY, UnitKind::Spearman, Hex::new(HOME.q + 5, HOME.r))
            .unit(
                52,
                ENEMY,
                UnitKind::Spearman,
                Hex::new(HOME.q + 5, HOME.r + 1),
            )
            .build(),
    );
    v_prod.turn = 12;
    v_prod.cities[0].is_capital = true;
    v_prod.cities[0].walls = false;
    v_prod.cities[1].visible = true;
    v_prod.players[ME.0 as usize].army = 100;
    v_prod.players[ENEMY.0 as usize].army = 400;
    v_prod.players[ENEMY.0 as usize].faction = Faction::Sparta;
    use crate::Brain as _;
    let mut brain_sparta =
        crate::ScriptedBrain::with_difficulty(Faction::Rome, 7, ME, AiDifficulty::Hard);
    let orders_sparta = brain_sparta.plan(&v_prod);
    assert!(
        orders_sparta.contains(&Order::SetProduction {
            city: legatum_core::CityId(1),
            item: legatum_core::ProductionItem::Building {
                building: legatum_core::BuildingKind::Walls,
            },
        }),
        "neutral Spartan force within 6 hexes must release rome_capital_melee_stream to build Walls: {orders_sparta:?}"
    );

    let mut v_prod_egypt = v_prod.clone();
    v_prod_egypt.players[ENEMY.0 as usize].faction = Faction::Egypt;
    let mut brain_egypt =
        crate::ScriptedBrain::with_difficulty(Faction::Rome, 7, ME, AiDifficulty::Hard);
    let orders_egypt = brain_egypt.plan(&v_prod_egypt);
    assert!(
        !orders_egypt.contains(&Order::SetProduction {
            city: legatum_core::CityId(1),
            item: legatum_core::ProductionItem::Building {
                building: legatum_core::BuildingKind::Walls,
            },
        }),
        "non-Spartan neutral force at peace must keep rome_capital_melee_stream: {orders_egypt:?}"
    );
}

#[test]
fn rome_founds_with_a_veteran_on_every_difficulty() {
    let base = at_peace(rome(2).build());
    let (a, _) = sites(&base);
    let v = at_peace(veteran(rome(2), 1, a, 100).build());
    for difficulty in [AiDifficulty::Easy, AiDifficulty::Normal, AiDifficulty::Hard] {
        let mut p = planner(&v, 7);
        p.difficulty = difficulty;
        p.plan_settlers();
        assert!(founds(&p, 1), "{difficulty:?}: {:?}", p.orders);
    }
}

/// Rome is on "Walk home in triumph", which names `city`; `victor` is the unit that took it.
fn triumph(v: &mut PlayerView, city: u32, victor: Option<u32>) {
    use legatum_core::CityId;
    use legatum_core::missions::{Deed, TargetView, Terms};
    crate::fixture::begin(v, CityId(1), |d| {
        matches!(
            d,
            Deed::Take {
                terms: Terms::Triumph,
                ..
            }
        )
    });
    v.missions[0].targets = vec![TargetView {
        city: CityId(city),
        name: "Gergovia".into(),
        owner: ENEMY,
        own: false,
        stand_in: false,
        taken: victor.map(|_| 5),
        captor: victor.map(UnitId),
        ringed: false,
        done: false,
    }];
}

/// #4348, seed 950104 turn 77: Peace was signed and only the walk home was left, but the victor
/// was sent to a city site and used up there.
#[test]
fn the_victor_walks_home_before_he_may_found() {
    let taken = Hex::new(HOME.q + 5, HOME.r);
    let build = |captor| {
        let b = rome(1).city(50, ME, taken, 3).unit(
            2,
            ME,
            UnitKind::Spearman,
            Hex::new(taken.q, taken.r + 1),
        );
        let mut v = at_peace(veteran(b, 1, taken, 100).build());
        triumph(&mut v, 50, Some(captor));
        v
    };
    // Somebody else took the city: this veteran is free to found.
    let free = build(2);
    let mut p = hard(&free, 1);
    p.plan_settlers();
    assert!(p.rome_founders_now.contains(&UnitId(1)), "{:?}", p.orders);
    let v = build(1);
    let mut p = hard(&v, 1);
    p.plan_settlers();
    assert!(!p.rome_founders_now.contains(&UnitId(1)), "{:?}", p.orders);
    p.plan_military();
    let to = walks(&p, 1).expect("a march home");
    assert!(to.distance(HOME) <= 1, "{to:?}");
}

/// #4348, seed 950103 turn 60: Lucerne stood at 0 HP with one hurt Spearman inside. The two
/// veterans beside it were both sent off to found cities, and it was never taken.
#[test]
fn veterans_beside_a_named_city_about_to_fall_do_not_leave_to_found() {
    let target = Hex::new(HOME.q + 8, HOME.r);
    let build = |city_hp, named| {
        let b = rome(2)
            .city(50, ENEMY, target, 1)
            .unit_hp(60, ENEMY, UnitKind::Spearman, target, 62)
            .unit(
                3,
                ME,
                UnitKind::Archer,
                Hex::new(target.q - 2, target.r + 1),
            );
        let b = veteran(b, 1, Hex::new(target.q, target.r - 1), 100);
        let mut v = veteran(b, 2, Hex::new(target.q + 1, target.r - 1), 100).build();
        let c = v.cities.iter_mut().find(|c| c.pos == target).unwrap();
        (c.hp, c.visible) = (city_hp, true);
        triumph(&mut v, if named { 50 } else { 51 }, None);
        v
    };
    let leaving = |v: &PlayerView| {
        let mut p = hard(v, 1);
        assert!(!p.rome_opening_active());
        p.plan_settlers();
        p.rome_founders_now.len()
    };
    assert_eq!(leaving(&build(0, true)), 0);
    assert_eq!(leaving(&build(49, true)), 0);
    // Nowhere near falling, and no campaign needs them.
    assert!(leaving(&build(200, true)) > 0);
    // The same city, but the mission names another one.
    assert!(leaving(&build(0, false)) > 0);
}

/// A siege that needs one of two veterans keeps one: those founding or retreating this turn
/// no longer count towards it.
#[test]
fn a_siege_counts_the_veterans_already_leaving_this_turn() {
    let target = Hex::new(HOME.q + 8, HOME.r);
    let build = |first_hp| {
        // The Archer at home keeps the army above its floor, so only the siege can hold a veteran.
        let home = Hex::new(HOME.q - 1, HOME.r);
        let b = rome(2)
            .city(50, ENEMY, target, 1)
            .unit(3, ME, UnitKind::Archer, home);
        let mut b = veteran(b, 1, Hex::new(target.q, target.r - 1), first_hp);
        if first_hp < 100 {
            // Too weak to matter, but it makes the hurt veteran step out of reach.
            let near = Hex::new(target.q + 2, target.r - 3);
            b = b.unit_hp(60, ENEMY, UnitKind::Spearman, near, 20);
        }
        let mut v = veteran(b, 2, Hex::new(target.q + 1, target.r - 1), 100).build();
        let c = v.cities.iter_mut().find(|c| c.pos == target).unwrap();
        (c.hp, c.visible) = (70, true);
        v
    };
    let plan = |v: &PlayerView| {
        let mut p = hard(v, 1);
        let holds = |ids: &[u32]| {
            let ids: Vec<_> = ids.iter().map(|i| UnitId(*i)).collect();
            let city = v.cities.iter().find(|c| c.pos == target).unwrap();
            p.roman_capture_holds(city, &ids)
        };
        assert!(holds(&[1]) && holds(&[2]) && !holds(&[]));
        p.campaigns.active = Some(crate::campaign::Campaign {
            target: legatum_core::CityId(50),
            start_turn: 1,
            committed: vec![UnitId(1), UnitId(2)],
            deadline: None,
            expected_value: 100,
            target_was_unwalled: true,
            target_owner: None,
        });
        p.plan_settlers();
        (p.rome_founders_now.clone(), p.retreats.clone())
    };
    assert_eq!(plan(&build(100)).0.len(), 1);
    let (founders, retreats) = plan(&build(99));
    assert!(retreats.contains(&UnitId(1)), "{retreats:?}");
    assert!(founders.is_empty(), "{founders:?}");
}
