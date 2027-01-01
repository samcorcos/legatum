//! The stockpile rules (#4200): income without a cap, a cost paid once, materials set aside for
//! builds, and the works that make goods. Lump deals are in `tests/deals.rs`; the wording and
//! the raw costs are in `resources/tests.rs`, the recipes in `industry_tests.rs`.

use crate::events::Event;
use crate::hex::Hex;
use crate::industry::SupplyKind::{self, *};
use crate::orders::Order;
use crate::resources::Resource;
use crate::rules::test_support::{city, hex, income, stock, unit, war_game};
use crate::state::GameState;
use crate::stockpile::{self, held};
use crate::types::*;
use crate::validation::{MAX_STORED, check_state};
use crate::{economy, industry, player_view, resolve_turn, validate_orders};
use std::collections::BTreeMap;

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);
const PIKEMAN: ProductionItem = ProductionItem::Unit {
    unit: UnitKind::Pikeman,
};
const WALLS: ProductionItem = ProductionItem::Building {
    building: BuildingKind::Walls,
};

/// Two Swiss empires at War, far apart; P0's two cities can train Pikemen (10 Iron each).
fn iron_game() -> (GameState, CityId, CityId) {
    let seats = [(Faction::Switzerland, 0), (Faction::Switzerland, 1)];
    let mut s = war_game(7, 24, 20, &seats);
    let a = city(&mut s, 0, hex(4, 4), 5);
    let b = city(&mut s, 0, hex(4, 10), 5);
    city(&mut s, 1, hex(19, 15), 3);
    let p = s.player_mut(P0);
    p.gold = 5_000;
    p.techs.extend([
        TechId::BronzeWorking,
        TechId::IronWorking,
        TechId::Masonry,
        TechId::Mathematics,
        TechId::Feudalism,
    ]);
    (s, a, b)
}

fn deposit(s: &mut GameState, at: Hex, resource: Resource) {
    s.map.get_mut(at).unwrap().resource = Some(resource);
}

fn iron(s: &GameState) -> i32 {
    held(s.player(P0), Iron)
}

fn start(city: CityId, item: ProductionItem) -> Order {
    Order::SetProduction { city, item }
}

fn buy(city: CityId, item: ProductionItem) -> Order {
    Order::BuyItem { city, item }
}

fn play(s: &GameState, orders: &[Order]) -> (GameState, Vec<Event>) {
    resolve_turn(s, &BTreeMap::from([(P0, orders.to_vec())]))
}

/// The indices of the orders refused in planning.
fn refused(s: &GameState, orders: &[Order]) -> Vec<usize> {
    let errors = validate_orders(s, P0, orders);
    errors.iter().map(|e| e.index).collect()
}

fn failures(events: &[Event]) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, Event::OrderFailed { player, .. } if *player == P0))
        .count()
}

#[test]
fn deposits_pay_every_turn_and_the_stockpile_has_no_cap() {
    let (mut s, ..) = iron_game();
    deposit(&mut s, hex(5, 4), Resource::Iron);
    deposit(&mut s, hex(5, 10), Resource::Iron);
    s.map.get_mut(hex(5, 10)).unwrap().improved = true;
    assert_eq!(income(&s, P0, Iron), 1, "only the improved one pays");
    for turn in 1..=40 {
        s = play(&s, &[]).0;
        assert_eq!(iron(&s), turn);
    }
    stock(&mut s, P0, &[(Iron, 100_000)]);
    assert_eq!(iron(&play(&s, &[]).0), 100_001);
    // Only the save format's limit stops it.
    stock(&mut s, P0, &[(Iron, MAX_STORED - 1)]);
    let (full, _) = play(&s, &[]);
    assert_eq!(iron(&full), MAX_STORED);
    check_state(&full).unwrap();
}

#[test]
fn nothing_that_stands_uses_anything() {
    let (mut s, a, _) = iron_game();
    for i in 0..5 {
        unit(&mut s, 0, UnitKind::Pikeman, hex(7 + i, 7));
    }
    s.player_mut(P0).techs.insert(TechId::Industrialization);
    economy::install_building(s.cities.get_mut(&a).unwrap(), BuildingKind::Factory);
    stock(&mut s, P0, &[(Iron, 10), (Coal, 3)]);
    let before = s.player(P0).stock.clone();
    for _ in 0..5 {
        s = play(&s, &[]).0;
        assert_eq!(s.player(P0).stock, before);
    }
    // And with nothing in stock a unit is as strong as ever.
    let id = s.units_of(P0).next().unwrap().id;
    let strength = |s: &GameState| {
        let v = player_view(s, P0);
        v.units.iter().find(|u| u.id == id).unwrap().strength
    };
    let full = strength(&s);
    stock(&mut s, P0, &[]);
    assert_eq!(strength(&s), full);
}

#[test]
fn a_building_bought_while_it_is_built_is_paid_once() {
    let (mut s, a, _) = iron_game();
    let forge = ProductionItem::Building {
        building: BuildingKind::Forge,
    };
    s.player_mut(P0).techs.extend(TechId::ALL);
    let c = s.cities.get_mut(&a).unwrap();
    economy::install_building(c, BuildingKind::Workshop);
    c.producing = Some(forge);
    stock(&mut s, P0, &[(Iron, 10)]);
    assert_eq!(stockpile::free(&s, P0, Iron, None), 0);
    assert!(refused(&s, &[buy(a, forge)]).is_empty());
    let (next, _) = play(&s, &[buy(a, forge)]);
    assert!(next.cities[&a].buildings.has_building(BuildingKind::Forge));
    assert_eq!(iron(&next), 0);
    assert_ne!(next.cities[&a].producing, Some(forge));

    // Building it out costs the same 10.
    s.cities.get_mut(&a).unwrap().production_stored = 10_000;
    stock(&mut s, P0, &[(Iron, 25)]);
    let (next, _) = play(&s, &[]);
    assert!(next.cities[&a].buildings.has_building(BuildingKind::Forge));
    assert_eq!(iron(&next), 15);
}

#[test]
fn orders_in_one_list_share_one_stockpile() {
    let (mut s, a, b) = iron_game();
    let spear = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
    stock(&mut s, P0, &[(Iron, 19)]);
    let upgrade = Order::UpgradeUnit { unit: spear };
    let siege = Order::UpgradeSiege { unit: spear };
    // Each is fine alone; whichever comes second in these lists is refused.
    let pairs = [
        [start(a, PIKEMAN), start(b, PIKEMAN)],
        [buy(a, PIKEMAN), start(b, PIKEMAN)],
        [start(a, PIKEMAN), buy(b, PIKEMAN)],
        [start(a, PIKEMAN), buy(a, PIKEMAN)],
        [buy(a, PIKEMAN), buy(b, PIKEMAN)],
        [upgrade.clone(), start(b, PIKEMAN)],
        [siege, buy(b, PIKEMAN)],
    ];
    for pair in pairs {
        for order in &pair {
            assert!(
                refused(&s, std::slice::from_ref(order)).is_empty(),
                "{order:?}"
            );
        }
        assert_eq!(refused(&s, &pair), [1], "{pair:?}");
        // Sent anyway, the turn refuses the same order and spends no more than there is.
        let (next, events) = play(&s, &pair);
        assert_eq!(failures(&events), 1, "{pair:?}: {events:?}");
        assert_eq!(stockpile::free(&next, P0, Iron, None), 9, "{pair:?}");
        check_state(&next).unwrap();
    }
    // Switching the build away first frees its Iron for the other city.
    s.cities.get_mut(&a).unwrap().producing = Some(PIKEMAN);
    assert_eq!(refused(&s, &[start(b, PIKEMAN)]), [0]);
    let swap = [start(a, WALLS), start(b, PIKEMAN)];
    assert!(refused(&s, &swap).is_empty());
    let (next, _) = play(&s, &swap);
    assert_eq!(
        (iron(&next), next.cities[&b].producing),
        (19, Some(PIKEMAN))
    );
    // An offer to sell counts against the same Iron as the build (`for_sale`).
    assert_eq!(stockpile::for_sale(&next, P0, Iron), 9);
}

#[test]
fn a_disbanded_unit_gives_nothing_back() {
    let (mut s, a, _) = iron_game();
    let pike = unit(&mut s, 0, UnitKind::Pikeman, hex(4, 4));
    stock(&mut s, P0, &[(Iron, 9)]);
    let orders = [Order::DisbandUnit { unit: pike }, start(a, PIKEMAN)];
    assert_eq!(refused(&s, &orders), [1]);
    let (next, _) = play(&s, &orders);
    assert_eq!(next.units_of(P0).count(), 0);
    assert_eq!((iron(&next), next.cities[&a].producing), (9, None));
}

#[test]
fn a_build_without_its_materials_is_dropped_not_finished_free() {
    let (mut s, a, b) = iron_game();
    for id in [a, b] {
        let c = s.cities.get_mut(&id).unwrap();
        c.producing = Some(PIKEMAN);
        c.production_stored = 10_000;
    }
    // Two builds and the Iron for one: the first city finishes, the second stops.
    stock(&mut s, P0, &[(Iron, 10)]);
    let (next, events) = play(&s, &[]);
    assert_eq!(next.units_of(P0).count(), 1);
    assert_eq!((iron(&next), next.cities[&b].producing), (0, None));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::OrderFailed { reason, .. }
            if reason.contains("can no longer produce") && reason.contains("Needs 10 Iron"))),
        "{events:?}"
    );
    check_state(&next).unwrap();
}

#[test]
fn a_city_that_changes_hands_leaves_the_stockpile_and_an_unpaid_build_behind() {
    let (mut s, a, _) = iron_game();
    let techs = s.player(P0).techs.clone();
    s.player_mut(P1).techs = techs;
    deposit(&mut s, hex(5, 4), Resource::Iron);
    s.map.get_mut(hex(5, 4)).unwrap().improved = true;
    s.cities.get_mut(&a).unwrap().producing = Some(PIKEMAN);
    stock(&mut s, P0, &[(Iron, 30)]);
    for (buyer_iron, producing) in [(0, None), (10, Some(PIKEMAN))] {
        let mut sold = s.clone();
        stock(&mut sold, P1, &[(Iron, buyer_iron)]);
        crate::buy_city::transfer_city(&mut sold, a, P1, &mut Vec::new());
        assert_eq!(sold.cities[&a].producing, producing);
        assert_eq!((iron(&sold), held(sold.player(P1), Iron)), (30, buyer_iron));
        // The deposit pays its new owner, and nothing is set aside at home any more.
        assert_eq!((income(&sold, P0, Iron), income(&sold, P1, Iron)), (0, 1));
        assert_eq!(stockpile::free(&sold, P0, Iron, None), 30);
    }
    let mut taken = s.clone();
    crate::rules::battle::capture_city(&mut taken, a, P1, &mut Vec::new());
    assert_eq!((iron(&taken), held(taken.player(P1), Iron)), (30, 0));
    assert_eq!(income(&taken, P0, Iron), 0);
    assert_ne!(taken.cities[&a].producing, Some(PIKEMAN));
}

/// P0 with every technology but the two that change what works make or cost, in the Industry rules.
fn works(buildings: &[BuildingKind]) -> (GameState, CityId) {
    let (mut s, a, _) = iron_game();
    let mut setup = s.setup.clone();
    setup.industry = true;
    s.setup = industry::apply(&setup);
    let p = s.player_mut(P0);
    p.techs.extend(TechId::ALL);
    p.techs.remove(&TechId::FusionPower);
    for &b in buildings {
        economy::install_building(s.cities.get_mut(&a).unwrap(), b);
    }
    (s, a)
}

/// Works make their goods from nothing, for good, and stand idle for want of nothing.
#[test]
fn works_make_goods_every_turn_and_use_nothing() {
    use industry::{
        MACHINES_PER_FACTORY, MICROCHIPS_PER_FAB, MUNITIONS_PER_WORKS, STEEL_PER_FORGE,
    };
    for (building, good, made) in [
        (BuildingKind::Forge, Steel, STEEL_PER_FORGE),
        (BuildingKind::MunitionsWorks, Munitions, MUNITIONS_PER_WORKS),
        (BuildingKind::Factory, Machines, MACHINES_PER_FACTORY),
        (BuildingKind::ChipFab, Microchips, MICROCHIPS_PER_FAB),
    ] {
        let (mut s, _) = works(&[building]);
        s.players[0].stock.clear();
        for turn in 1..=5 {
            s = play(&s, &[]).0;
            assert_eq!(held(s.player(P0), good), made * turn, "{building:?}");
        }
        // The Steel from the Forge under a Factory comes in too; no raw material is touched.
        let raws = Resource::STRATEGIC
            .into_iter()
            .filter_map(SupplyKind::from_resource);
        for raw in raws {
            assert_eq!(held(s.player(P0), raw), 0, "{building:?}");
        }
    }
}

#[test]
fn works_cost_their_materials_once() {
    let (mut s, a) = works(&[BuildingKind::Forge]);
    s.cities.get_mut(&a).unwrap().population = 6;
    let factory = ProductionItem::Building {
        building: BuildingKind::Factory,
    };
    s.players[0].stock.clear();
    let why = |s: &GameState| stockpile::start_blocker(s, &s.cities[&a], factory);
    let first = why(&s).expect("no Steel and no Coal");
    assert!(first.starts_with("Needs 50 Steel: you have 0. "), "{first}");
    for (steel, coal, short) in [
        (50, 49, Some("Coal")),
        (49, 50, Some("Steel")),
        (50, 50, None),
    ] {
        stock(&mut s, P0, &[(Steel, steel), (Coal, coal)]);
        let said = why(&s);
        assert_eq!(said.is_none(), short.is_none(), "{said:?}");
        if let (Some(said), Some(short)) = (said, short) {
            assert!(said.starts_with(&format!("Needs 50 {short}: ")), "{said}");
        }
        assert_eq!(
            stockpile::buy_blocker(&s, &s.cities[&a], factory).is_none(),
            short.is_none()
        );
    }
    // A purchase pays at once, and nothing after it. The Forge below still makes 1 Steel a turn.
    stock(&mut s, P0, &[(Steel, 60), (Coal, 55)]);
    let (mut next, _) = play(&s, &[buy(a, factory)]);
    let left = |s: &GameState| [Steel, Coal].map(|k| held(s.player(P0), k));
    assert_eq!(left(&next), [11, 5]);
    for _ in 0..5 {
        next = play(&next, &[]).0;
    }
    assert_eq!(left(&next), [16, 5]);
    assert!(held(next.player(P0), Machines) > 0);
}

#[test]
fn the_stockpile_shown_is_what_the_turn_pays() {
    let (mut s, a) = works(&[BuildingKind::Factory, BuildingKind::MunitionsWorks]);
    for (i, r) in Resource::STRATEGIC.into_iter().enumerate() {
        deposit(&mut s, hex(4, 4).neighbors()[i], r);
    }
    stock(&mut s, P0, &[(Iron, 30), (Steel, 14), (Coal, 12)]);
    s.cities.get_mut(&a).unwrap().producing = Some(WALLS);
    for _ in 0..12 {
        let shown = player_view(&s, P0).stockpiles.clone();
        for row in shown.iter() {
            let sum: i32 = row.income.parts.iter().map(|(_, n)| n).sum();
            assert_eq!(sum, row.income.total, "{:?}", row.kind);
            assert!(row.free() >= 0);
        }
        s = play(&s, &[]).0;
        for row in shown.iter() {
            let now = held(s.player(P0), row.kind);
            assert_eq!(now, row.held + row.income.total, "{:?}", row.kind);
        }
    }
}

#[test]
fn rivals_see_what_is_for_sale_only_when_both_know_it_and_have_met() {
    let (mut s, a, _) = iron_game();
    s.setup.deals = true;
    let teams = s.teams();
    s.diplomacy.as_mut().unwrap().meet_all(&teams);
    stock(&mut s, P0, &[(Iron, 25), (Niter, 40), (Steel, 9)]);
    let seen = |s: &GameState| stockpile::public_for_sale(s, P1, P0);
    assert!(seen(&s).is_empty(), "P1 hasn't revealed Iron");
    s.player_mut(P1).techs.insert(TechId::IronWorking);
    // Niter is unknown to both, and there are no goods without Industry.
    assert_eq!(seen(&s), [(Iron, 25)].into());
    s.cities.get_mut(&a).unwrap().producing = Some(PIKEMAN);
    assert_eq!(seen(&s), [(Iron, 15)].into());
    s.diplomacy.as_mut().unwrap().contacts = Some(Default::default());
    assert!(seen(&s).is_empty(), "not met");
}

#[test]
fn a_save_keeps_the_stockpile_and_refuses_impossible_ones() {
    let (mut s, ..) = iron_game();
    let empty = serde_json::to_value(&s).unwrap();
    assert!(empty["players"][0].get("stock").is_none());
    stock(&mut s, P0, &[(Iron, 12), (Microchips, 3)]);
    let json = serde_json::to_string(&s).unwrap();
    let loaded: GameState = serde_json::from_str(&json).unwrap();
    assert_eq!((&loaded, loaded.hash()), (&s, s.hash()));
    check_state(&loaded).unwrap();
    for bad in [-1, 0, MAX_STORED + 1] {
        s.player_mut(P0).stock.insert(Iron, bad);
        let error = check_state(&s).unwrap_err();
        assert!(error.contains("stockpiles"), "{bad}: {error}");
    }
}

#[test]
fn the_same_orders_leave_the_same_stockpiles() {
    let (mut s, a) = works(&[BuildingKind::Factory, BuildingKind::ChipFab]);
    for (i, r) in Resource::STRATEGIC.into_iter().enumerate() {
        deposit(&mut s, hex(4, 4).neighbors()[i], r);
    }
    s.cities.get_mut(&a).unwrap().producing = Some(WALLS);
    let run = |mut s: GameState| {
        for _ in 0..15 {
            s = play(&s, &[]).0;
        }
        s
    };
    let (one, two) = (run(s.clone()), run(s.clone()));
    assert_eq!(one, two);
    assert_eq!(one.hash(), two.hash());
    // The stockpile is part of the state the hash covers.
    let mut other = one.clone();
    *other.player_mut(P0).stock.entry(Iron).or_default() += 1;
    assert_ne!(other.hash(), one.hash());
}

#[test]
fn a_shortage_counts_what_each_coming_turn_brings() {
    use crate::stockpile::{shortage_text, turns_to};
    let needs = crate::industry::Cost {
        kind: SupplyKind::Iron,
        amount: 10,
    };
    let text = |coming: &[i32]| shortage_text(needs, 4, 0, coming, "Find more.");
    assert_eq!(
        text(&[1, 2, 3, 4, 5, 6]),
        "Needs 10 Iron: you have 4. +1\u{a0}a\u{a0}turn, ready in 6 turns."
    );
    assert_eq!(
        text(&[1, 2, 3, 3, 3, 3]),
        "Needs 10 Iron: you have 4. You won't have enough within 60 turns."
    );
    assert_eq!(text(&[0, 0]), "Needs 10 Iron: you have 4. Find more.");
    assert_eq!(
        text(&[0, 0, 6]),
        "Needs 10 Iron: you have 4. Ready in 3 turns.",
        "a Peace takes everything until it ends"
    );
    let turns = [1, 3, 6, 8, 9].map(|n| turns_to(&[3, 6, 8, 8], n));
    assert_eq!(turns, [Some(1), Some(1), Some(2), Some(3), None]);
}
