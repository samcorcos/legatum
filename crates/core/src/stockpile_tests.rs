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
use crate::stockpile::{self, COST, KEPT, held};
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
    assert_eq!(income(&s, P0, Iron), 2 + 3);
    for turn in 1..=40 {
        s = play(&s, &[]).0;
        assert_eq!(iron(&s), 5 * turn);
    }
    stock(&mut s, P0, &[(Iron, 100_000)]);
    assert_eq!(iron(&play(&s, &[]).0), 100_005);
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
    s.cities.get_mut(&a).unwrap().producing = Some(PIKEMAN);
    stock(&mut s, P0, &[(Iron, 30)]);
    for (buyer_iron, producing) in [(0, None), (10, Some(PIKEMAN))] {
        let mut sold = s.clone();
        stock(&mut sold, P1, &[(Iron, buyer_iron)]);
        crate::buy_city::transfer_city(&mut sold, a, P1, &mut Vec::new());
        assert_eq!(sold.cities[&a].producing, producing);
        assert_eq!((iron(&sold), held(sold.player(P1), Iron)), (30, buyer_iron));
        // The deposit pays its new owner, and nothing is set aside at home any more.
        assert_eq!((income(&sold, P0, Iron), income(&sold, P1, Iron)), (0, 2));
        assert_eq!(stockpile::free(&sold, P0, Iron, None), 30);
    }
    let mut taken = s.clone();
    crate::rules::battle::capture_city(&mut taken, a, P1, &mut Vec::new());
    assert_eq!((iron(&taken), held(taken.player(P1), Iron)), (30, 0));
    assert_eq!(income(&taken, P0, Iron), 0);
    assert_ne!(taken.cities[&a].producing, Some(PIKEMAN));
}

/// P0 with every technology but the two that waive an input, in the Industry rules.
fn works(buildings: &[BuildingKind]) -> (GameState, CityId) {
    let (mut s, a, _) = iron_game();
    let mut setup = s.setup.clone();
    setup.industry = true;
    s.setup = industry::apply(&setup);
    let p = s.player_mut(P0);
    p.techs.extend(TechId::ALL);
    p.techs.remove(&TechId::NuclearFission);
    p.techs.remove(&TechId::FusionPower);
    for &b in buildings {
        economy::install_building(s.cities.get_mut(&a).unwrap(), b);
    }
    (s, a)
}

fn after(s: &GameState, kinds: &[SupplyKind]) -> Vec<i32> {
    let (next, _) = play(s, &[]);
    kinds.iter().map(|&k| held(next.player(P0), k)).collect()
}

#[test]
fn the_works_leave_ten_of_each_material() {
    let (mut s, a) = works(&[BuildingKind::Forge]);
    assert_eq!(KEPT, COST);
    for (before, left, made) in [(9, 9, 0), (10, 10, 0), (11, 10, 1), (25, 24, 1)] {
        stock(&mut s, P0, &[(Iron, before)]);
        assert_eq!(after(&s, &[Iron, Steel]), [left, made], "{before} Iron");
    }
    // This turn's Iron counts.
    deposit(&mut s, hex(5, 4), Resource::Iron);
    stock(&mut s, P0, &[(Iron, 9)]);
    let gain = income(&s, P0, Iron);
    assert!(gain > 0);
    assert_eq!(after(&s, &[Iron, Steel]), [9 + gain, 1]);
    s.map.get_mut(hex(5, 4)).unwrap().resource = None;

    // What a build has set aside isn't touched either.
    let forge = ProductionItem::Building {
        building: BuildingKind::Forge,
    };
    let other = s.cities_of(P0).find(|c| c.id != a).unwrap().id;
    let c = s.cities.get_mut(&other).unwrap();
    economy::install_building(c, BuildingKind::Workshop);
    c.producing = Some(forge);
    stock(&mut s, P0, &[(Iron, 20)]);
    assert_eq!(after(&s, &[Iron, Steel]), [20, 0]);
    stock(&mut s, P0, &[(Iron, 21)]);
    assert_eq!(after(&s, &[Iron, Steel]), [20, 1]);
}

#[test]
fn munitions_works_run_up_to_twice_on_whichever_input_is_shorter() {
    let (mut s, _) = works(&[BuildingKind::MunitionsWorks]);
    let kinds = [Niter, Coal, Munitions];
    for (niter, coal, runs) in [(30, 30, 2), (11, 30, 1), (30, 11, 1), (30, 10, 0)] {
        stock(&mut s, P0, &[(Niter, niter), (Coal, coal)]);
        assert_eq!(after(&s, &kinds), [niter - runs, coal - runs, runs]);
    }
}

#[test]
fn works_leave_what_the_player_tells_them_to() {
    let (mut s, _) = works(&[BuildingKind::Factory]);
    s.players[0].stock = [(Steel, 25), (Oil, 40)].into();
    assert_eq!(after(&s, &[Machines]), [1]);
    let keep = |keep| Order::SetReserve { kind: Steel, keep };
    let (next, _) = play(&s, &[keep(40)]);
    assert_eq!(held(next.player(P0), Machines), 0);
    assert_eq!(stockpile::reserve(next.player(P0), Steel), 40);
    // Set back to the usual amount, nothing is stored.
    let (next, _) = play(&next, &[keep(KEPT)]);
    assert!(next.player(P0).reserve.is_empty());
    assert_eq!(refused(&s, &[keep(-1)]), [0]);
}

#[test]
fn a_new_factory_needs_steel() {
    let (mut s, a) = works(&[BuildingKind::Workshop]);
    let factory = ProductionItem::Building {
        building: BuildingKind::Factory,
    };
    for (keep, steel, starts) in [
        (KEPT, KEPT, false),
        (KEPT, KEPT + 1, true),
        (100, 50, false),
        (0, 1, true),
    ] {
        s.players[0].reserve.insert(Steel, keep);
        s.players[0].stock = [(Steel, steel)].into();
        let said = stockpile::start_blocker(&s, &s.cities[&a], factory);
        assert_eq!(said.is_none(), starts, "{said:?}");
        if let Some(reason) = said {
            assert!(
                reason.contains(&format!("more than {keep} Steel")),
                "{reason}"
            );
        }
    }
}

/// Steel made only from Iron in stock is not income to build a Factory on, so nothing that spends
/// or keeps Iron in the same turn changes the answer.
#[test]
fn a_new_factory_counts_steel_only_from_iron_that_comes_in() {
    let (mut s, a) = works(&[BuildingKind::Forge]);
    let factory = ProductionItem::Building {
        building: BuildingKind::Factory,
    };
    let starts = |s: &GameState| stockpile::start_blocker(s, &s.cities[&a], factory).is_none();
    stock(&mut s, P0, &[(Iron, 11)]);
    assert_eq!(income(&s, P0, Steel), 1);
    assert!(!starts(&s));
    s.cities.get_mut(&a).unwrap().population = 10;
    let save = Order::SetReserve {
        kind: Steel,
        keep: 100,
    };
    stock(&mut s, P0, &[(Steel, 50)]);
    assert_eq!(refused(&s, &[save.clone(), start(a, factory)]), [1]);
    let (next, _) = play(&s, &[start(a, factory), save.clone()]);
    assert_eq!(next.cities[&a].producing, Some(factory));
    deposit(&mut s, hex(5, 4), Resource::Iron);
    assert!(refused(&s, &[save, start(a, factory)]).is_empty());
    for (iron, keep) in [(11, KEPT), (11, 20), (0, KEPT)] {
        stock(&mut s, P0, &[(Iron, iron)]);
        let orders = [Order::SetReserve { kind: Iron, keep }, start(a, factory)];
        assert_eq!(validate_orders(&s, P0, &orders), [], "{iron}, {keep}");
        let (next, _) = play(&s, &orders);
        assert_eq!(next.cities[&a].producing, Some(factory), "{iron}, {keep}");
    }
}

#[test]
fn new_works_need_every_input_in_stock_or_coming_in() {
    let (mut s, a) = works(&[]);
    let item = ProductionItem::Building {
        building: BuildingKind::MunitionsWorks,
    };
    s.players[0].stock.clear();
    let why = |s: &GameState| stockpile::start_blocker(s, &s.cities[&a], item);
    let first = why(&s).expect("no Niter and no Coal");
    assert!(
        first.starts_with("Needs more than 10 Niter: you have 0 free. "),
        "{first}"
    );
    // Ten is what works leave alone, so ten is not enough to run on.
    for (niter, coal, short) in [
        (KEPT + 1, KEPT, Some("Coal")),
        (KEPT, KEPT + 1, Some("Niter")),
        (KEPT + 1, KEPT + 1, None),
    ] {
        s.players[0].stock = [(SupplyKind::Niter, niter), (SupplyKind::Coal, coal)].into();
        let said = why(&s);
        assert_eq!(said.is_none(), short.is_none(), "{said:?}");
        if let (Some(said), Some(short)) = (said, short) {
            assert!(
                said.starts_with(&format!("Needs more than 10 {short}:")),
                "{said}"
            );
        }
        assert_eq!(
            stockpile::buy_blocker(&s, &s.cities[&a], item).is_none(),
            short.is_none()
        );
    }
    // Work already begun goes on when the inputs run out.
    s.cities.get_mut(&a).unwrap().producing = Some(item);
    s.players[0].stock.clear();
    let (after, _) = play(&s, &[]);
    assert_eq!(after.cities[&a].producing, Some(item));
}

#[test]
fn a_chip_fab_cannot_use_machines_the_player_keeps() {
    let (mut s, a) = works(&[]);
    let fab = ProductionItem::Building {
        building: BuildingKind::ChipFab,
    };
    stock(&mut s, P0, &[(Machines, 50), (Silicon, 50), (Oil, 50)]);
    assert!(stockpile::buy_blocker(&s, &s.cities[&a], fab).is_none());
    s.player_mut(P0).reserve.insert(Machines, 50);
    for reason in [
        stockpile::start_blocker(&s, &s.cities[&a], fab),
        stockpile::buy_blocker(&s, &s.cities[&a], fab),
    ] {
        assert!(reason.unwrap().contains("more than 50 Machines"));
    }
}

/// Works that stand and works being built elsewhere have first call on the inputs (#4158).
#[test]
fn new_works_need_more_than_the_other_works_take() {
    let works_item = ProductionItem::Building {
        building: BuildingKind::MunitionsWorks,
    };
    let take = industry::MUNITIONS_PER_WORKS;
    let refusal = format!("Needs more Niter: your other buildings take {take} a turn. ");
    let check = |s: &GameState, id: CityId, starts: bool, case: &str| {
        for said in [
            stockpile::start_blocker(s, &s.cities[&id], works_item),
            stockpile::buy_blocker(s, &s.cities[&id], works_item),
        ] {
            assert_eq!(said.is_none(), starts, "{case}: {said:?}");
            assert!(said.is_none_or(|said| said.starts_with(&refusal)), "{case}");
        }
    };
    for standing in [true, false] {
        let (mut s, a) = works(&[]);
        let b = s.cities_of(P0).find(|c| c.id != a).unwrap().id;
        let other = s.cities.get_mut(&b).unwrap();
        if standing {
            economy::install_building(other, BuildingKind::MunitionsWorks);
        } else {
            other.producing = Some(works_item);
        }
        s.player_mut(P0).reserve.insert(Niter, 30);
        for (niter, starts) in [(30 + take, false), (30 + take + 1, true)] {
            stock(&mut s, P0, &[(Niter, niter), (Coal, 50)]);
            check(
                &s,
                a,
                starts,
                &format!("standing {standing}, {niter} Niter"),
            );
        }
        // With the stock too low for any works to run, the income still belongs to the first.
        stock(&mut s, P0, &[(Niter, 0), (Coal, 50)]);
        deposit(&mut s, hex(5, 4), Resource::Niter);
        let gain = income(&s, P0, Niter);
        assert!(gain > 0);
        check(&s, a, gain > take, &format!("standing {standing}, +{gain}"));
    }
    // A city that switches its own build to works doesn't compete with itself.
    let (mut s, a) = works(&[]);
    s.cities.get_mut(&a).unwrap().producing = Some(works_item);
    stock(&mut s, P0, &[(Niter, KEPT + 1), (Coal, KEPT + 1)]);
    assert_eq!(
        stockpile::start_blocker(&s, &s.cities[&a], works_item),
        None
    );
    assert_eq!(stockpile::buy_blocker(&s, &s.cities[&a], works_item), None);
}

#[test]
fn a_whole_chain_runs_in_one_turn() {
    let (mut s, _) = works(&[BuildingKind::Factory, BuildingKind::ChipFab]);
    // One spare Iron becomes Steel, Machines and then Microchips the same turn.
    stock(
        &mut s,
        P0,
        &[
            (Iron, 11),
            (Steel, 10),
            (Machines, 10),
            (Oil, 12),
            (Silicon, 11),
        ],
    );
    let kinds = [Iron, Steel, Machines, Oil, Silicon, Microchips];
    let fab = industry::MICROCHIPS_PER_FAB;
    assert_eq!(after(&s, &kinds), [10, 10, 10, 10, 10, fab]);
    // With the last Oil kept back for the Factory, the Fab waits and the Machines stay.
    s.player_mut(P0).stock.insert(Oil, 11);
    assert_eq!(after(&s, &kinds), [10, 10, 11, 10, 11, 0]);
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
fn a_planned_income_is_the_one_the_turn_pays() {
    let (mut s, _) = works(&[BuildingKind::Factory, BuildingKind::ChipFab]);
    for (i, r) in Resource::STRATEGIC.into_iter().enumerate() {
        deposit(&mut s, hex(4, 4).neighbors()[i], r);
    }
    let kinds = [Iron, Steel, Oil, Silicon, Machines, Microchips];
    stock(&mut s, P0, &kinds.map(|k| (k, 40)));
    let techs = s.player(P0).techs.clone();
    let faction = s.player(P0).faction;
    let views = stockpile::views(&s, P0);
    let standing = [(Steel, 1), (Machines, 1), (Microchips, 1)].into();
    // Nothing changed, one material gone, then all of them: each time what the engine shows for that stock.
    for left in [[40; 6], [0, 40, 40, 40, 40, 40], [0; 6]] {
        let of = |kind| kinds.iter().position(|&k| k == kind).map_or(0, |i| left[i]);
        let rows = views.iter().map(|v| stockpile::PlannedRow {
            kind: v.kind,
            left: of(v.kind),
            keep: v.keep,
            income: v.income.clone(),
        });
        let planned = stockpile::planned_income(&techs, faction, rows.collect(), &standing);
        stock(&mut s, P0, &kinds.map(|k| (k, of(k))));
        for v in stockpile::views(&s, P0) {
            assert_eq!(planned[&v.kind], v.income, "{:?} with {left:?}", v.kind);
        }
    }
}
