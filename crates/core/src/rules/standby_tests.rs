//! A unit bought this turn backs up its city (rules 95). It appears beside the city when the
//! garrison holds the tile; in any movement round in which an enemy attacks the city it is
//! relief, exactly as a unit ordered to step in ("Supported defence"): it shares the damage
//! past the city, takes over if the garrison dies, and steps into an emptied city first.
//! Otherwise it stays where it appeared, with no blocked-move report.
use super::*;
use crate::rules::test_support::*;
use crate::types::ProductionItem;
use crate::{Order, resolve_turn};

/// P1's city at (5,4), at 0 HP, with a Spearman garrison; each side has a city far away.
struct Setup {
    s: GameState,
    city: CityId,
    garrison: UnitId,
}

fn setup(garrison_hp: i32) -> Setup {
    let mut s = game(&[0, 1]);
    city(&mut s, 0, hex(10, 8), 3);
    city(&mut s, 1, hex(1, 8), 3);
    let c = city(&mut s, 1, hex(5, 4), 3);
    s.cities.get_mut(&c).unwrap().hp = 0;
    s.player_mut(PlayerId(1)).gold = 1_000;
    let garrison = unit(&mut s, 1, UnitKind::Spearman, hex(5, 4));
    s.units.get_mut(&garrison).unwrap().hp = garrison_hp;
    Setup {
        s,
        city: c,
        garrison,
    }
}

fn buy(city: CityId, kind: UnitKind) -> Order {
    Order::BuyItem {
        city,
        item: ProductionItem::Unit { unit: kind },
    }
}

fn bought(before: &GameState, after: &GameState) -> UnitId {
    *after
        .units
        .keys()
        .find(|id| !before.units.contains_key(id) && after.units[id].owner == PlayerId(1))
        .expect("the bought unit exists")
}

#[test]
fn a_bought_unit_takes_over_when_ranged_fire_kills_the_garrison() {
    let Setup {
        mut s,
        city,
        garrison,
    } = setup(1);
    let archer = unit(&mut s, 0, UnitKind::Archer, hex(3, 4));
    let spear = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
    let mut o = orders(
        0,
        vec![
            Order::RangedAttack {
                unit: archer,
                target: hex(5, 4),
            },
            Order::MoveUnit {
                unit: spear,
                to: hex(5, 4),
            },
        ],
    );
    o.insert(PlayerId(1), vec![buy(city, UnitKind::Spearman)]);
    let (next, events) = resolve_turn(&s, &o);
    assert!(
        !next.units.contains_key(&garrison),
        "the shot killed the garrison"
    );
    let new = bought(&s, &next);
    assert_eq!(next.cities[&city].owner, PlayerId(1), "the city holds");
    assert_eq!(
        next.units[&new].pos,
        hex(5, 4),
        "the bought unit is the garrison"
    );
    assert!(events.iter().any(
        |e| matches!(e, Event::CityReinforced { unit, city: c, .. } if *unit == new && *c == city)
    ));
    assert_ne!(next.units[&spear].pos, hex(5, 4));
}

#[test]
fn a_bought_unit_shares_the_damage_and_stays_beside_a_living_garrison() {
    let Setup {
        mut s,
        city,
        garrison,
    } = setup(100);
    let spear = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
    let mut o = orders(
        0,
        vec![Order::MoveUnit {
            unit: spear,
            to: hex(5, 4),
        }],
    );
    o.insert(PlayerId(1), vec![buy(city, UnitKind::Spearman)]);
    let (next, events) = resolve_turn(&s, &o);
    let new = bought(&s, &next);
    assert_eq!(next.cities[&city].owner, PlayerId(1));
    assert_eq!(next.units[&garrison].pos, hex(5, 4));
    assert_ne!(next.units[&new].pos, hex(5, 4));
    assert!(next.units[&new].hp < 100, "it took a share of the hit");
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::MoveBlocked { unit, .. } if *unit == new)),
        "no blocked-move report for a unit that had no move: {events:#?}"
    );
}

#[test]
fn only_a_melee_purchase_shares_both_waves_and_replies_once() {
    for kind in [UnitKind::Archer, UnitKind::Spearman] {
        let Setup {
            mut s,
            city,
            garrison,
        } = setup(100);
        let to = s.cities[&city].pos;
        let first = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
        let second = unit(&mut s, 0, UnitKind::Spearman, to.neighbor(2).neighbor(2));
        goto(&mut s, first, to);
        goto(&mut s, second, to);
        let (next, events) = resolve_turn(&s, &orders(1, vec![buy(city, kind)]));
        let relief = bought(&s, &next);
        assert!(next.units[&garrison].hp < 85);
        let replies: Vec<_> = events
            .iter()
            .filter_map(|e| match e {
                Event::Battle {
                    damage_to_attacker, ..
                } => Some(*damage_to_attacker),
                _ => None,
            })
            .collect();
        if kind == UnitKind::Archer {
            assert_eq!(next.units[&relief].hp, 100);
            assert_eq!(replies, [30, 0]);
        } else {
            assert!(
                next.units[&relief].hp < 85,
                "both attacks reached the supporter"
            );
            assert_eq!(replies, [60, 0]);
        }
    }
}

#[test]
fn with_no_attack_a_bought_unit_just_stays_where_it_appeared() {
    let Setup { s, city, garrison } = setup(100);
    let o = orders(1, vec![buy(city, UnitKind::Spearman)]);
    let (next, events) = resolve_turn(&s, &o);
    let new = bought(&s, &next);
    assert_eq!(next.units[&garrison].pos, hex(5, 4));
    assert_eq!(next.units[&new].hp, 100);
    assert_eq!(next.units[&new].pos.distance(hex(5, 4)), 1);
    assert!(!events.iter().any(|e| matches!(
        e,
        Event::CityReinforced { .. } | Event::MoveBlocked { .. } | Event::UnitMoved { .. }
    )));
}

#[test]
fn a_unit_bought_last_turn_is_no_longer_standby() {
    let Setup {
        mut s,
        city,
        garrison,
    } = setup(1);
    // Bought last turn: it stands beside the city but has no order this turn.
    let old = unit(&mut s, 1, UnitKind::Spearman, hex(6, 4));
    let archer = unit(&mut s, 0, UnitKind::Archer, hex(3, 4));
    let spear = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
    let o = orders(
        0,
        vec![
            Order::RangedAttack {
                unit: archer,
                target: hex(5, 4),
            },
            Order::MoveUnit {
                unit: spear,
                to: hex(5, 4),
            },
        ],
    );
    let (next, _) = resolve_turn(&s, &o);
    assert!(!next.units.contains_key(&garrison));
    assert_eq!(
        next.cities[&city].owner,
        PlayerId(0),
        "an ordinary neighbour must be ordered in"
    );
    assert_eq!(next.units[&old].pos, hex(6, 4));
}
