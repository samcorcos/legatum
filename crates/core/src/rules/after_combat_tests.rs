//! What a player gives up (a disbanded unit, a Gold gift) leaves only after combat.
use super::*;
use crate::rules::test_support::*;
use crate::state::GameState;
use crate::types::{Faction, ProductionItem};

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);

/// Player 0's Spearman beside player 1's unit of `kind`, at War; both empires have a city.
fn beside(kind: UnitKind, hp: i32) -> (GameState, UnitId, UnitId) {
    let mut s = game(&[0, 1]);
    city(&mut s, 0, hex(1, 1), 3);
    city(&mut s, 1, hex(10, 8), 3);
    let attacker = unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    let target = unit(&mut s, 1, kind, hex(6, 5));
    s.units.get_mut(&target).unwrap().hp = hp;
    crate::visibility::update_explored(&mut s);
    (s, attacker, target)
}

fn both(a: Vec<Order>, b: Vec<Order>) -> BTreeMap<PlayerId, Vec<Order>> {
    BTreeMap::from([(P0, a), (P1, b)])
}

fn attack(unit: UnitId) -> Vec<Order> {
    vec![Order::MoveUnit {
        unit,
        to: hex(6, 5),
    }]
}

/// Player 0, as the Celts, walks into player 1's last city and burns it. Any other capture only occupies it, and
/// the empire lives.
fn destroys_last_city(s: &mut GameState) -> Order {
    let last = s.cities_of(P1).next().unwrap().id;
    let c = s.cities.get_mut(&last).unwrap();
    c.hp = 0;
    // The Celts burn any city except an original capital.
    c.original_capital = false;
    let to = c.pos;
    s.player_mut(P0).faction = Faction::Celts;
    let unit = unit(s, 0, UnitKind::Spearman, to.neighbor(3));
    crate::visibility::update_explored(s);
    Order::MoveUnit { unit, to }
}

fn disbanded(events: &[Event], id: UnitId) -> bool {
    events
        .iter()
        .any(|e| matches!(e, Event::UnitDisbanded { unit, .. } if *unit == id))
}

#[test]
fn disbanding_a_doomed_unit_does_not_deny_the_kill() {
    let (s, attacker, target) = beside(UnitKind::Spearman, 5);
    let give_up = vec![Order::DisbandUnit { unit: target }];
    let (stood, _) = resolve_turn(&s, &both(attack(attacker), vec![]));
    let (left, events) = resolve_turn(&s, &both(attack(attacker), give_up));
    assert!(!left.units.contains_key(&target));
    assert!(!disbanded(&events, target), "it was destroyed");
    assert!(left.units[&attacker].xp > 0);
    assert_eq!(left.units[&attacker], stood.units[&attacker]);
}

#[test]
fn a_disbanded_unit_that_survives_the_fighting_leaves() {
    let (s, attacker, target) = beside(UnitKind::Spearman, 100);
    let give_up = vec![Order::DisbandUnit { unit: target }];
    for attack in [vec![], attack(attacker)] {
        let fought = !attack.is_empty();
        let (next, events) = resolve_turn(&s, &both(attack, give_up.clone()));
        assert!(!next.units.contains_key(&target));
        assert!(disbanded(&events, target));
        assert_eq!(next.units[&attacker].hp < 100, fought);
    }
}

#[test]
fn disbanding_a_settler_does_not_deny_its_capture() {
    let (s, attacker, settler) = beside(UnitKind::Settler, 100);
    let give_up = vec![Order::DisbandUnit { unit: settler }];
    let (stood, _) = resolve_turn(&s, &both(attack(attacker), vec![]));
    let (left, events) = resolve_turn(&s, &both(attack(attacker), give_up));
    assert_eq!(stood.units[&settler].owner, P0);
    assert_eq!(left.units[&settler], stood.units[&settler]);
    assert!(!disbanded(&events, settler));
}

/// The price both clients quote counts every Settler on the map, so a disbanding one counts too.
#[test]
fn a_disbanding_settler_still_counts_towards_the_next_ones_price() {
    let (mut s, _, _) = beside(UnitKind::Spearman, 100);
    let settler = unit(&mut s, 0, UnitKind::Settler, hex(3, 3));
    let home = s.cities_of(P0).next().unwrap().id;
    s.player_mut(P0).gold = 1000;
    let item = ProductionItem::Unit {
        unit: UnitKind::Settler,
    };
    let buy = Order::BuyItem { city: home, item };
    let paid = |orders: Vec<Order>| {
        assert!(validate_orders(&s, P0, &orders).is_empty());
        let (_, events) = resolve_turn(&s, &both(orders, vec![]));
        events.iter().find_map(|e| match e {
            Event::ItemBought { gold, .. } => Some(*gold),
            _ => None,
        })
    };
    let alone = paid(vec![buy.clone()]);
    assert!(alone.is_some());
    let give_up = Order::DisbandUnit { unit: settler };
    assert_eq!(paid(vec![give_up, buy]), alone);
}

#[test]
fn a_disbanded_army_still_turns_rebel_when_its_empire_falls() {
    let (mut s, _, soldier) = beside(UnitKind::Spearman, 100);
    s.barbarians.get_or_insert_with(Default::default);
    let sack = destroys_last_city(&mut s);
    let (next, events) = resolve_turn(
        &s,
        &both(vec![sack], vec![Order::DisbandUnit { unit: soldier }]),
    );
    assert!(!next.player(P1).alive, "{events:#?}");
    assert!(!disbanded(&events, soldier));
    assert!(next.units[&soldier].owner.is_barbarian());
}

/// Player 0, as `captor`, walks into a fallen Swiss city while Switzerland (player 1) orders `gift`.
fn swiss_city_falls_to(captor: Faction, gift: i32) -> (GameState, Vec<Event>) {
    let mut s = game(&[0, 1, 1]);
    s.player_mut(P0).faction = captor;
    s.player_mut(P1).faction = Faction::Switzerland;
    s.player_mut(P1).gold = 400;
    city(&mut s, 0, hex(1, 1), 3);
    let falls = city(&mut s, 1, hex(6, 5), 3);
    city(&mut s, 1, hex(10, 8), 9);
    city(&mut s, 2, hex(1, 8), 3);
    s.cities.get_mut(&falls).unwrap().hp = 0;
    let captor = unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    crate::visibility::update_explored(&mut s);
    let give = vec![Order::GiveGold {
        to: PlayerId(2),
        amount: gift,
    }];
    resolve_turn(
        &s,
        &both(attack(captor), if gift > 0 { give } else { vec![] }),
    )
}

fn swiss_city_falls(gift: i32) -> (GameState, Vec<Event>) {
    swiss_city_falls_to(Faction::Rome, gift)
}

fn bounty(events: &[Event]) -> i32 {
    events
        .iter()
        .find_map(|e| match e {
            Event::CityCaptured { bounty, .. } => *bounty,
            _ => None,
        })
        .expect("a bounty")
}

#[test]
fn a_gift_does_not_hide_the_swiss_treasury_from_a_captor() {
    let (_, kept) = swiss_city_falls(0);
    let (_, gave) = swiss_city_falls(400);
    assert_eq!(bounty(&gave), bounty(&kept));
    // The ally gets what the capture left.
    let left = 400 - bounty(&gave);
    assert!(left > 0);
    assert!(gave.iter().any(
        |e| matches!(e, Event::GoldGiven { from: P1, to: PlayerId(2), amount } if *amount == left)
    ));
}

#[test]
fn a_gift_does_not_shrink_the_food_the_inca_take_instead() {
    let food = |gift| {
        let (_, events) = swiss_city_falls_to(Faction::Inca, gift);
        events.iter().find_map(|e| match e {
            Event::CityCaptured { food, .. } => *food,
            _ => None,
        })
    };
    assert!(food(0).is_some());
    assert_eq!(food(400), food(0));
}

#[test]
fn an_empire_that_falls_in_the_fighting_gives_nothing() {
    let mut s = game(&[0, 1, 1]);
    s.player_mut(P1).gold = 400;
    for (owner, at) in [(0, hex(1, 1)), (1, hex(6, 5)), (2, hex(1, 8))] {
        city(&mut s, owner, at, 3);
    }
    let sack = destroys_last_city(&mut s);
    let give = Order::GiveGold {
        to: PlayerId(2),
        amount: 400,
    };
    let (next, events) = resolve_turn(&s, &both(vec![sack], vec![give]));
    assert!(!next.player(P1).alive, "{events:#?}");
    assert!(!events.iter().any(|e| matches!(e, Event::GoldGiven { .. })));
}
