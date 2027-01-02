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

#[test]
fn every_works_uses_a_combination() {
    for made in [Niter, Steel, Munitions, Machines, Microchips] {
        assert!(industry::recipe(made).uses.len() >= 2, "{made:?}");
    }
}

/// Every works turns its materials into goods each turn, and stops while either is short.
#[test]
fn works_turn_materials_into_goods_and_stop_when_short() {
    for (building, good) in [
        (BuildingKind::Forge, Steel),
        (BuildingKind::MunitionsWorks, Munitions),
        (BuildingKind::Factory, Machines),
        (BuildingKind::ChipFab, Microchips),
    ] {
        let recipe = industry::recipe(good);
        assert_eq!(recipe.uses.len(), 2, "{good:?} is a combination");
        let (s, _) = works(&[building]);
        // The Forge under a Factory stands idle: there is no Iron.
        for missing in 0..2 {
            // Enough of both for three turns, then one short.
            let kept: Vec<_> = (recipe.uses.iter().enumerate())
                .map(|(i, cost)| (cost.kind, cost.amount * 4 - i32::from(i == missing)))
                .collect();
            let mut now = s.clone();
            now.players[0].stock.clear();
            stock(&mut now, P0, &kept);
            for turn in 1..=5 {
                now = play(&now, &[]).0;
                let ran = turn.min(3);
                assert_eq!(held(now.player(P0), good), recipe.makes * ran, "{good:?}");
                for (cost, (kind, had)) in recipe.uses.iter().zip(&kept) {
                    assert_eq!(held(now.player(P0), *kind), had - cost.amount * ran);
                }
            }
        }
    }
}

/// A city can save up for something large while its works run.
#[test]
fn works_leave_alone_what_builds_and_queues_need() {
    let (mut s, a) = works(&[BuildingKind::Forge]);
    let factory = ProductionItem::Building {
        building: BuildingKind::Factory,
    };
    let coal = stockpile::amount_of(
        &industry::item_costs(
            s.setup.rule_experiments,
            s.player(P0).faction,
            &s.player(P0).techs,
            factory,
        ),
        Coal,
    );
    s.cities.get_mut(&a).unwrap().producing = Some(WALLS);
    s.cities.get_mut(&a).unwrap().production_queue = vec![factory];
    stock(&mut s, P0, &[(Iron, 100), (Coal, coal + 2)]);
    for turn in 1..=4 {
        s = play(&s, &[]).0;
        assert_eq!(held(s.player(P0), Coal), coal + 2 - turn.min(2));
    }
    assert_eq!(s.cities[&a].producing, Some(WALLS));
    s.cities.get_mut(&a).unwrap().production_queue.clear();
    s = play(&s, &[]).0;
    assert_eq!(held(s.player(P0), Coal), coal - 1);
}

/// Plays `s` for the whole outlook, and checks every turn against what the first view said.
fn check_outlook(s: GameState) -> GameState {
    check_turns(s, stockpile::OUTLOOK_TURNS)
}

fn check_turns(mut s: GameState, turns: usize) -> GameState {
    let start = player_view(&s, P0).stockpiles.clone();
    for turn in 0..turns {
        s = play(&s, &[]).0;
        for row in start.iter() {
            let now = held(s.player(P0), row.kind);
            assert_eq!(now - row.held, row.coming[turn], "{:?} {turn}", row.kind);
        }
    }
    s
}

/// A standing purchase feeds the works, and stops when the Gold does.
#[test]
fn the_outlook_counts_standing_purchases() {
    for (gold, turns) in [(40, 5), (20_000, stockpile::OUTLOOK_TURNS)] {
        let (mut s, _) = works(&[BuildingKind::Forge]);
        let p = s.player_mut(P0);
        p.gold = gold;
        p.buy_rules = [(Iron, 30, 6), (Coal, 20, 9)]
            .map(|(kind, keep, price)| (kind, crate::market::BuyRule { keep, price }))
            .into();
        p.sell_above = [(Steel, 20)].into();
        let end = check_turns(s, turns);
        assert_eq!(held(end.player(P0), Steel) > 0, gold > 40);
    }
}

/// The outlook is what the next turns bring: deposits run out, and works stop when they are short.
#[test]
fn the_outlook_is_what_the_next_turns_bring() {
    let (mut s, a) = works(&[BuildingKind::Factory, BuildingKind::MunitionsWorks]);
    for (i, r) in Resource::STRATEGIC.into_iter().enumerate() {
        let at = hex(4, 4).neighbors()[i];
        deposit(&mut s, at, r);
        let tile = s.map.get_mut(at).unwrap();
        tile.dug = tile.deposit_size.holds() - 20 - i as i32;
        tile.improved = true;
    }
    s.cities.get_mut(&a).unwrap().producing = Some(WALLS);
    stock(&mut s, P0, &[(Iron, 9), (Steel, 4), (Coal, 12)]);
    assert!(income(&s, P0, Oil) > 0);
    let end = check_outlook(s);
    assert_eq!(income(&end, P0, Oil), 0, "the deposits ran out");
}

/// A rule sells before the works run, this turn and every later one.
#[test]
fn the_outlook_counts_what_a_standing_sale_takes() {
    let (mut s, _) = works(&[BuildingKind::Forge]);
    stock(&mut s, P0, &[(Iron, 10), (Coal, 10)]);
    s.player_mut(P0).sell_above = [(Iron, 0)].into();
    assert_eq!(income(&s, P0, Steel), 0);
    let end = check_outlook(s.clone());
    assert_eq!(held(end.player(P0), Steel), 0);
    // Five a turn go while the Forge uses two.
    stock(&mut s, P0, &[(Iron, 200), (Coal, 200)]);
    s.player_mut(P0).sell_above = [(Iron, 60)].into();
    let end = check_outlook(s);
    assert!(held(end.player(P0), Steel) > 0);
}

/// A purchase raises the price the next turn's sales start from.
#[test]
fn the_outlook_counts_what_a_purchase_does_to_the_price() {
    let (mut s, _) = works(&[BuildingKind::Forge]);
    stock(&mut s, P0, &[(Coal, 1)]);
    s.player_mut(P0).sell_above = [(Iron, 0)].into();
    s.market.insert(Iron, -570);
    let mut plan = player_view(&s, P0).stock_plan.unwrap();
    plan.arriving = [(Iron, 10)].into();
    let coming = plan.forecast()[&Iron].coming.clone();
    let order = Order::MarketBuy {
        kind: Iron,
        amount: 10,
    };
    for (turn, orders) in [vec![order], vec![], vec![]].into_iter().enumerate() {
        s = play(&s, &orders).0;
        assert_eq!(iron(&s), coming[turn], "turn {turn}");
    }
    assert_eq!(
        coming[..2],
        [10, 0],
        "all ten sell at the price the purchase left"
    );
}

/// A works building completed this turn works this turn.
#[test]
fn the_outlook_counts_a_works_that_is_finished_this_turn() {
    for (building, standing, made) in [
        (BuildingKind::Forge, Some(BuildingKind::Workshop), Steel),
        (BuildingKind::MunitionsWorks, None, Munitions),
        (
            BuildingKind::HaberBoschPlant,
            Some(BuildingKind::Factory),
            Niter,
        ),
    ] {
        let (mut s, a) = works(standing.as_slice());
        s.cities.get_mut(&a).unwrap().population = 8;
        let item = ProductionItem::Building { building };
        let uses = industry::recipe(made).uses;
        let kept: Vec<_> = uses.iter().map(|c| (c.kind, c.amount * 30)).collect();
        let cost = economy::city_production_cost(&s, &s.cities[&a], item);
        for (left, makes) in [(1, industry::recipe(made).makes), (100, 0)] {
            s.players[0].stock.clear();
            stock(&mut s, P0, &kept);
            let c = s.cities.get_mut(&a).unwrap();
            c.producing = Some(item);
            c.production_queue = vec![WALLS];
            c.production_stored = cost - left;
            let rows = player_view(&s, P0).stockpiles;
            let row = rows.iter().find(|r| r.kind == made).unwrap();
            assert_eq!(row.coming[0], makes, "{building:?} with {left} to go");
            let after = play(&s, &[]).0;
            assert_eq!(held(after.player(P0), made), makes, "{building:?}");
            assert_eq!(after.cities[&a].buildings.contains(&building), makes > 0);
        }
    }
}

/// A city that finishes a build starts the next one: that sets its materials aside, and the works
/// leave alone what the build after it costs.
#[test]
fn the_outlook_counts_the_builds_that_start_this_turn() {
    let (s, a) = works(&[BuildingKind::Forge]);
    let knight = ProductionItem::Unit {
        unit: UnitKind::Knight,
    };
    let munitions = ProductionItem::Building {
        building: BuildingKind::MunitionsWorks,
    };
    let free = |s: &GameState| [Iron, Coal, Steel, Niter].map(|k| stockpile::free(s, P0, k, None));
    for (left, queue, steel, want) in [
        (1, vec![knight, munitions], 10, [2, 1, 0, 0]),
        // Nothing to pay the Knight with: it waits, and what is behind it can't start either.
        (1, vec![knight, munitions], 9, [0, 0, 12, 0]),
        (1, vec![knight], 20, [0, 0, 13, 0]),
        // The Walls take longer: the Knight is still what the city saves for.
        (1000, vec![knight, munitions], 10, [0, 0, 13, 0]),
    ] {
        let mut s = s.clone();
        s.players[0].stock.clear();
        stock(&mut s, P0, &[(Iron, 2), (Coal, 1), (Steel, steel)]);
        let cost = economy::city_production_cost(&s, &s.cities[&a], WALLS);
        let c = s.cities.get_mut(&a).unwrap();
        c.population = 8;
        c.producing = Some(WALLS);
        c.production_queue = queue;
        c.production_stored = cost - left;
        let (before, rows) = (free(&s), player_view(&s, P0).stockpiles);
        let coming = [Iron, Coal, Steel, Niter]
            .map(|k| rows.iter().find(|r| r.kind == k).unwrap().coming[0]);
        let after = free(&play(&s, &[]).0);
        assert_eq!(after, want, "{left} {steel}");
        assert_eq!(std::array::from_fn(|i| before[i] + coming[i]), after);
    }
}

/// Two cities in any state the rules allow: the forecast of the coming turn is what the turn does.
#[test]
fn the_outlook_is_right_for_any_queue() {
    use BuildingKind::*;
    let building = |building| ProductionItem::Building { building };
    let unit = |unit| ProductionItem::Unit { unit };
    let items = [
        building(Walls),
        building(Workshop),
        building(Forge),
        building(Factory),
        building(MunitionsWorks),
        building(ChipFab),
        building(HaberBoschPlant),
        unit(UnitKind::Knight),
        unit(UnitKind::Musketman),
        unit(UnitKind::Spearman),
        unit(UnitKind::Settler),
    ];
    let kinds = [Iron, Coal, Niter, Silicon, Steel, Munitions, Machines];
    let base = works(&[]).0;
    let ids: Vec<CityId> = base.cities_of(P0).map(|c| c.id).collect();
    let (mut started, mut finished) = (0, 0);
    // 1715 and 24166: a Settler one city starts or finishes raises what the next pays for its own.
    for seed in (0..1500).chain([1715, 24166]) {
        let mut rng = crate::rng::Rng::derive(seed, &[41]);
        let mut pick = |n: usize| rng.range(0, n as i64 - 1) as usize;
        let mut s = base.clone();
        s.turn = 100;
        s.players[0].stock.clear();
        for &id in &ids {
            let at = s.cities[&id].pos;
            let c = s.cities.get_mut(&id).unwrap();
            c.population = 1 + pick(10) as i32;
            for &b in &[Workshop, Forge, Factory, HaberBoschPlant][..pick(5)] {
                economy::install_building(c, b);
            }
            if pick(3) == 0 {
                economy::install_building(c, MunitionsWorks);
            }
            if pick(5) == 0 {
                c.last_attacked_turn = Some(99);
            }
            if pick(4) == 0 {
                for spot in at.neighbors().into_iter().chain([at]).take(6 + pick(2)) {
                    crate::game::spawn_unit(&mut s, P0, UnitKind::Spearman, spot);
                }
            }
        }
        let amounts = kinds.map(|kind| (kind, [0, 1, 2, 4, 10, 20, 45, 90][pick(8)]));
        stock(&mut s, P0, &amounts);
        if pick(3) == 0 {
            let above = [0, 10, 40][pick(3)];
            s.players[0].sell_above = [(kinds[pick(kinds.len())], above)].into();
        }
        // Each city gets a plan the rules accept, then any progress on it.
        for &id in &ids {
            let mut queue = Vec::new();
            for _ in 0..pick(9) {
                let mut longer = queue.clone();
                longer.push(items[pick(items.len())]);
                let order = Order::SetProductionQueue {
                    city: id,
                    queue: longer.clone(),
                };
                if refused(&s, &[order]).is_empty() {
                    queue = longer;
                }
            }
            if !queue.is_empty() {
                let order = Order::SetProductionQueue { city: id, queue };
                s = crate::rules::cities::validate_city_orders_projected(&s, P0, &[order]).1;
            }
            let idle = pick(4) == 0;
            let left = [0, 1, 5, 60, 250][pick(5)];
            let c = &s.cities[&id];
            let cost = (c.producing).map(|item| economy::city_production_cost(&s, c, item));
            let c = s.cities.get_mut(&id).unwrap();
            c.production_stored = cost.map_or(left, |cost| (cost - left).max(0));
            if idle && let Some(item) = c.producing.take() {
                c.production_queue.insert(0, item);
                c.production_stored = left;
            }
        }
        let free = |s: &GameState| kinds.map(|k| stockpile::free(s, P0, k, None));
        let rows = player_view(&s, P0).stockpiles;
        let row = |k| rows.iter().find(|r| r.kind == k).unwrap();
        let before = free(&s);
        let after = play(&s, &[]).0;
        let plans = |s: &GameState| -> Vec<_> {
            let plan = |id| (&s.cities[id].producing, &s.cities[id].production_queue);
            ids.iter().map(|id| format!("{:?}", plan(id))).collect()
        };
        started += i32::from(plans(&s) != plans(&after));
        finished += i32::from(
            ids.iter()
                .any(|i| s.cities[i].buildings != after.cities[i].buildings),
        );
        let forecast: Vec<_> = (0..kinds.len())
            .map(|i| before[i] + row(kinds[i]).coming[0])
            .collect();
        assert_eq!(
            forecast,
            free(&after),
            "seed {seed}: {kinds:?} {before:?}\n{:#?}\n{:#?}",
            plans(&s),
            plans(&after)
        );
    }
    assert!(started > 300 && finished > 100, "{started} {finished}");
}

/// An idle city with the Production to finish a build at once: only if it can pay, and only if
/// nothing stops the build.
#[test]
fn the_outlook_finishes_a_build_at_once_only_if_the_turn_does() {
    let building = |building| ProductionItem::Building { building };
    let unit = |unit| ProductionItem::Unit { unit };
    let munitions = building(BuildingKind::MunitionsWorks);
    let knight = unit(UnitKind::Knight);
    let musketman = unit(UnitKind::Musketman);
    let kinds = [Iron, Niter, Steel, Munitions];
    // What it has, its queue, whether units leave one space or none, and what is free afterwards.
    for (amounts, queue, spaces, attacked, want) in [
        // Not enough Steel for the Cuirassier: the Munitions Works is built and runs.
        (
            [21, 42, 0, 0],
            vec![unit(UnitKind::Cuirassier), munitions],
            7,
            false,
            [0, 0, 0, 3],
        ),
        // Nor for the Knight: the last space is the Musketman's.
        ([0, 0, 0, 10], vec![knight, musketman], 1, false, [0; 4]),
        // The Spearman is trained at once and takes the last space: the Musketman waits.
        (
            [0, 0, 0, 10],
            vec![unit(UnitKind::Spearman), musketman],
            1,
            false,
            [0, 0, 0, 10],
        ),
        // Even under attack the Walls finish, so the Munitions Works takes its materials.
        (
            [20, 40, 10, 0],
            vec![knight, WALLS, munitions],
            0,
            true,
            [0, 0, 10, 0],
        ),
    ] {
        let (mut s, a) = works(&[]);
        s.players[0].stock.clear();
        let amounts: Vec<_> = kinds.into_iter().zip(amounts).collect();
        stock(&mut s, P0, &amounts);
        let at = s.cities[&a].pos;
        for spot in at.neighbors().into_iter().chain([at]).skip(spaces) {
            crate::game::spawn_unit(&mut s, P0, UnitKind::Spearman, spot);
        }
        let c = s.cities.get_mut(&a).unwrap();
        c.population = 8;
        c.producing = None;
        c.production_queue = queue.clone();
        c.production_stored = 250;
        c.last_attacked_turn = attacked.then_some(s.turn - 1);
        let free = |s: &GameState| kinds.map(|k| stockpile::free(s, P0, k, None));
        let (before, rows) = (free(&s), player_view(&s, P0).stockpiles);
        let coming = kinds.map(|k| rows.iter().find(|r| r.kind == k).unwrap().coming[0]);
        let after = free(&play(&s, &[]).0);
        let forecast: [i32; 4] = std::array::from_fn(|i| before[i] + coming[i]);
        assert_eq!((forecast, after), (want, want), "{queue:?}");
    }
}

/// What works make can all be used by others: they still run.
#[test]
fn a_works_whose_goods_are_all_used_is_not_waiting() {
    let (mut s, _) = works(&[BuildingKind::Forge]);
    stock(&mut s, P0, &[(Iron, 10), (Coal, 10)]);
    let hint = |s: &GameState| {
        let rows = stockpile::views(s, P0);
        rows.iter().find(|r| r.kind == Steel).unwrap().hint.clone()
    };
    assert_eq!(hint(&s), "You use, sell or pay out all the Steel you make.");
    s.player_mut(P0).stock.clear();
    assert_eq!(
        hint(&s),
        "Your Forge is waiting: it needs 2 Iron and 1 Coal for each turn of work."
    );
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
    // A purchase pays at once, and the works get what is left: 1 turn of the Forge below takes no
    // Iron it doesn't have, and the Factory uses 2 Steel and 1 Coal.
    stock(&mut s, P0, &[(Steel, 60), (Coal, 55)]);
    let (next, _) = play(&s, &[buy(a, factory)]);
    let left = [Steel, Coal, Machines].map(|k| held(next.player(P0), k));
    assert_eq!(left, [8, 4, industry::recipe(Machines).makes]);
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
    use crate::industry::Cost;
    use crate::stockpile::{shortage_text, turns_to};
    let needs = Cost {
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
    assert_eq!(
        text(&[3, 3, 3]),
        "Needs 10 Iron: you have 4. You won't have enough within 60 turns.",
        "one turn's work, all of it kept"
    );
    assert_eq!(text(&[0, -2]), "Needs 10 Iron: you have 4. Find more.");
    let turns = [1, 3, 6, 8, 9].map(|n| turns_to(&[3, 6, 8, 8], n));
    assert_eq!(turns, [Some(1), Some(1), Some(2), Some(3), None]);
}
