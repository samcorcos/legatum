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
    p.decisions.roman_founders = 1;
    p.decisions.roman_soldier_route = 1;
    p.decisions.rome_colonia = 0;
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
        p.decisions.rome_opening_march = 1;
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

fn recruits(v: &PlayerView, gene: i32) -> Planner<'_> {
    let mut p = hard(v, 1);
    p.decisions.rome_recruit_captures = gene;
    p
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
fn a_recruit_in_reach_takes_the_fallen_city_in_the_veterans_place() {
    let v = fallen_city(Some(1));
    let mut p = recruits(&v, 1);
    assert!(enter(&mut p, 1));
    assert_eq!(walks(&p, 2), Some(FALLEN), "{:?}", p.orders);
    assert!(walks(&p, 1).is_none() && !p.has_acted(UnitId(1)));
    // A second veteran order on the same city this turn does not follow the recruit in.
    assert!(!enter(&mut p, 1));
    // Gene off: the veteran captures and takes the lock.
    let mut off = recruits(&v, 0);
    assert!(enter(&mut off, 1));
    assert_eq!(walks(&off, 1), Some(FALLEN));
    assert!(walks(&off, 2).is_none());
}

#[test]
fn the_capture_waits_one_turn_for_a_recruit_two_turns_away_then_goes_ahead() {
    let v = fallen_city(Some(4));
    let mut p = recruits(&v, 1);
    assert!(!enter(&mut p, 1), "{:?}", p.orders);
    assert_eq!(p.campaigns.rome_capture_waits, vec![(FALLEN, v.turn)]);
    // It waited last turn: the veteran takes the city itself.
    let mut next = recruits(&v, 1);
    next.campaigns.rome_capture_waits = vec![(FALLEN, v.turn - 1)];
    assert!(enter(&mut next, 1));
    assert_eq!(walks(&next, 1), Some(FALLEN));
}

#[test]
fn with_no_recruit_the_veteran_captures_and_a_recruit_is_never_held_back() {
    let v = fallen_city(None);
    let mut p = recruits(&v, 1);
    assert!(enter(&mut p, 1));
    assert_eq!(walks(&p, 1), Some(FALLEN));
    // The recruit's own capture order stands untouched.
    let v = fallen_city(Some(1));
    let mut p = recruits(&v, 1);
    assert!(enter(&mut p, 2));
    assert_eq!(walks(&p, 2), Some(FALLEN));
}

#[test]
fn a_unit_one_fight_from_promotion_and_badly_hurt_counts_as_a_wounded_veteran() {
    for (xp, hp, hurt) in [(13, 40, true), (13, 60, false), (7, 40, false)] {
        let mut v = ViewBuilder::new(48, 24)
            .faction(Faction::Rome)
            .city(1, ME, HOME, 3)
            .unit_hp(1, ME, UnitKind::Spearman, Hex::new(HOME.q + 5, HOME.r), hp)
            .build();
        v.units[0].xp = Some(xp);
        let p = recruits(&v, 1);
        assert_eq!(
            p.rome_near_veteran_hurt(&v.units[0]),
            hurt,
            "xp {xp} hp {hp}"
        );
        assert!(!recruits(&v, 0).rome_near_veteran_hurt(&v.units[0]));
    }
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
