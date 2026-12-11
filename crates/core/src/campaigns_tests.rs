//! Player campaigns (#1431): membership as a free action, end and stall reports, Prepared assault.

use crate::campaigns::{self, PREPARED_LABEL};
use crate::events::{CampaignEnd, Event};
use crate::orders::Order;
use crate::rules::test_support::*;
use crate::rules::validate_orders;
use crate::types::*;

/// A test game where every player has explored the whole map (campaigns need a known city).
fn world(seats: &[u8]) -> crate::state::GameState {
    let mut s = game(seats);
    let n = s.map.tiles.len();
    for p in &mut s.players {
        p.explored = crate::bitset::BitSet::new(n);
        for i in 0..n {
            p.explored.set(i);
        }
    }
    s
}

fn join(unit: UnitId, city: CityId) -> Order {
    Order::SetCampaign {
        unit,
        city: Some(city),
    }
}

#[test]
fn joining_is_a_free_action_beside_the_units_own_order() {
    let mut s = world(&[0, 1]);
    let target = city(&mut s, 1, hex(9, 4), 3);
    let u = unit(&mut s, 0, UnitKind::Spearman, hex(3, 4));
    let os = orders(
        0,
        vec![
            join(u, target),
            Order::MoveUnit {
                unit: u,
                to: hex(4, 4),
            },
        ],
    );
    assert!(validate_orders(&s, PlayerId(0), &os[&PlayerId(0)]).is_empty());
    let (s, events) = resolve_units(&s, &os);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::OrderFailed { .. })),
        "{events:?}"
    );
    assert_eq!(s.units[&u].campaign, Some(target));
    assert_eq!(s.units[&u].pos, hex(4, 4));
    assert!(s.player(PlayerId(0)).campaigns[&target].joined.contains(&u));
    // Any later order keeps the membership: only `SetCampaign { city: None }` takes it away.
    let (s, _) = resolve_units(
        &s,
        &orders(
            0,
            vec![Order::MoveUnit {
                unit: u,
                to: hex(5, 4),
            }],
        ),
    );
    assert_eq!(s.units[&u].campaign, Some(target));
    let (s, _) = resolve_units(
        &s,
        &orders(
            0,
            vec![Order::SetCampaign {
                unit: u,
                city: None,
            }],
        ),
    );
    assert_eq!(s.units[&u].campaign, None);
}

#[test]
fn only_land_military_units_join_and_only_against_an_enemy_city() {
    let mut s = world(&[0, 1, 0]);
    let enemy = city(&mut s, 1, hex(9, 4), 3);
    let friend = city(&mut s, 2, hex(9, 8), 3);
    let settler = unit(&mut s, 0, UnitKind::Settler, hex(3, 4));
    let scout = unit(&mut s, 0, UnitKind::Scout, hex(3, 5));
    let spear = unit(&mut s, 0, UnitKind::Spearman, hex(3, 6));
    for (u, c, ok) in [
        (settler, enemy, false),
        (scout, enemy, false),
        (spear, friend, false),
        (spear, enemy, true),
    ] {
        let errs = validate_orders(&s, PlayerId(0), &[join(u, c)]);
        assert_eq!(errs.is_empty(), ok, "{u:?} -> {c:?}: {errs:?}");
    }
}

#[test]
fn a_campaign_ends_when_its_city_is_taken_and_reports_turns_and_losses() {
    let mut s = world(&[0, 1]);
    let target = city(&mut s, 1, hex(9, 4), 3);
    let a = unit(&mut s, 0, UnitKind::Spearman, hex(3, 4));
    let b = unit(&mut s, 0, UnitKind::Spearman, hex(3, 5));
    let (mut s, _) = resolve_units(&s, &orders(0, vec![join(a, target), join(b, target)]));
    s.units.remove(&b);
    s.cities.get_mut(&target).unwrap().owner = PlayerId(0);
    let mut events = Vec::new();
    campaigns::end_of_turn(&mut s, &mut events);
    assert!(matches!(
        events.as_slice(),
        [Event::CampaignEnded {
            reason: CampaignEnd::Taken,
            lost: 1,
            army,
            ..
        }] if army == &vec![a]
    ));
    assert_eq!(s.units[&a].campaign, None);
    assert!(s.player(PlayerId(0)).campaigns.is_empty());
}

#[test]
fn a_campaign_whose_army_died_ends_defeated_and_one_called_off_ends_quietly() {
    let mut s = world(&[0, 1]);
    let target = city(&mut s, 1, hex(9, 4), 3);
    let a = unit(&mut s, 0, UnitKind::Spearman, hex(3, 4));
    let (base, _) = resolve_units(&s, &orders(0, vec![join(a, target)]));
    let mut s = base.clone();
    s.units.remove(&a);
    let mut events = Vec::new();
    campaigns::end_of_turn(&mut s, &mut events);
    assert!(matches!(
        events.as_slice(),
        [Event::CampaignEnded {
            reason: CampaignEnd::Defeated,
            ..
        }]
    ));
    let (mut s, _) = resolve_units(
        &base,
        &orders(
            0,
            vec![Order::SetCampaign {
                unit: a,
                city: None,
            }],
        ),
    );
    let mut events = Vec::new();
    campaigns::end_of_turn(&mut s, &mut events);
    assert!(events.is_empty(), "{events:?}");
    assert!(s.player(PlayerId(0)).campaigns.is_empty());
}

#[test]
fn a_gathered_army_is_prepared_until_two_turns_of_attacks() {
    let mut s = world(&[0, 1]);
    let target = city(&mut s, 1, hex(9, 4), 3);
    let a = unit(&mut s, 0, UnitKind::Spearman, hex(7, 4));
    let far = unit(&mut s, 0, UnitKind::Spearman, hex(1, 4));
    let (mut s, _) = resolve_units(&s, &orders(0, vec![join(a, target), join(far, target)]));
    let mut events = Vec::new();
    campaigns::end_of_turn(&mut s, &mut events);
    assert!(!s.units[&a].prepared, "one member is still far away");
    s.units.get_mut(&far).unwrap().pos = hex(7, 5);
    campaigns::end_of_turn(&mut s, &mut events);
    assert!(s.units[&a].prepared && s.units[&far].prepared);
    let record = &s.player(PlayerId(0)).campaigns[&target];
    assert!(record.gathered);
    assert_eq!(record.prepared_left(), 2);
    let mut spent = record.clone();
    spent.assault_turns = 2;
    assert_eq!(spent.prepared_left(), 0);
}

#[test]
fn prepared_assault_shows_in_the_attack_breakdown() {
    let mut s = world(&[0, 1]);
    let a = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
    let d = unit(&mut s, 1, UnitKind::Spearman, hex(5, 4));
    let base = s.clone();
    s.units.get_mut(&a).unwrap().prepared = true;
    let attack = |s: &crate::state::GameState| {
        let (_, events) = resolve_units(
            s,
            &orders(
                0,
                vec![Order::MoveUnit {
                    unit: a,
                    to: s.units[&d].pos,
                }],
            ),
        );
        events
            .into_iter()
            .find_map(|e| match e {
                Event::Battle {
                    attacker_strength, ..
                } => Some(attacker_strength),
                _ => None,
            })
            .expect("a battle")
    };
    let plain = attack(&base);
    let prepared = attack(&s);
    let bonus =
        crate::data::unit_stats(UnitKind::Spearman).strength * campaigns::PREPARED_PERCENT / 100;
    assert!(
        prepared
            .parts
            .iter()
            .any(|(l, v)| l == PREPARED_LABEL && *v == bonus)
    );
    assert!(!plain.parts.iter().any(|(l, _)| l == PREPARED_LABEL));
    assert_eq!(prepared.total, plain.total + bonus);
}

/// #1476: once the city's HP and Walls are gone, the army fights the garrison; the defence total
/// no longer moves, but killing or wounding the defenders is not a stall.
#[test]
fn an_army_hitting_the_garrison_of_a_broken_city_is_not_stalled() {
    let mut s = world(&[0, 1]);
    let pos = hex(9, 4);
    let target = city(&mut s, 1, pos, 3);
    s.cities.get_mut(&target).unwrap().hp = 0;
    let a = unit(&mut s, 0, UnitKind::Spearman, hex(8, 4));
    let guard = unit(&mut s, 1, UnitKind::Spearman, pos);
    let (mut s, _) = resolve_units(&s, &orders(0, vec![join(a, target)]));
    let hit = |damage: i32| Event::Battle {
        attacker: crate::events::Attacker::Unit(a),
        attacker_owner: PlayerId(0),
        defender: crate::events::Defender::Unit {
            unit: guard,
            owner: PlayerId(1),
            unit_kind: UnitKind::Spearman,
        },
        at: pos,
        attacker_at: Some(hex(8, 4)),
        attacker_strength: Default::default(),
        defender_strength: Default::default(),
        damage_to_attacker: 10,
        damage_to_defender: damage,
        attacker_roll: 100,
        defender_roll: 100,
        attacker_hp_after: 90,
        defender_hp_after: 50,
        ranged: false,
        air_strike: false,
        meeting: false,
        defender_leaving: false,
    };
    let stalls = |events: &[Event]| {
        events
            .iter()
            .filter(|e| matches!(e, Event::CampaignStalled { .. }))
            .count()
    };
    let mut fighting = s.clone();
    for _ in 0..4 {
        let mut events = vec![hit(30)];
        campaigns::end_of_turn(&mut fighting, &mut events);
        assert_eq!(stalls(&events), 0, "{events:?}");
    }
    // A blow that does no harm still counts toward a stall.
    let mut events = Vec::new();
    for _ in 0..3 {
        events.push(hit(0));
        campaigns::end_of_turn(&mut s, &mut events);
    }
    assert_eq!(stalls(&events), 1, "{events:?}");
}

#[test]
fn an_army_near_the_city_that_does_no_damage_reports_a_stall() {
    let mut s = world(&[0, 1]);
    let target = city(&mut s, 1, hex(9, 4), 3);
    let a = unit(&mut s, 0, UnitKind::Spearman, hex(8, 4));
    let (mut s, _) = resolve_units(&s, &orders(0, vec![join(a, target)]));
    let mut events = Vec::new();
    for _ in 0..3 {
        campaigns::end_of_turn(&mut s, &mut events);
    }
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, Event::CampaignStalled { .. }))
            .count(),
        1,
        "{events:?}"
    );
}

#[test]
fn joining_another_campaign_drops_the_prepared_assault() {
    let mut s = world(&[0, 1]);
    let first = city(&mut s, 1, hex(9, 4), 3);
    let second = city(&mut s, 1, hex(9, 9), 3);
    let a = unit(&mut s, 0, UnitKind::Spearman, hex(7, 4));
    let (mut s, _) = resolve_units(&s, &orders(0, vec![join(a, first)]));
    campaigns::end_of_turn(&mut s, &mut Vec::new());
    assert!(s.units[&a].prepared);
    let (s, _) = resolve_units(&s, &orders(0, vec![join(a, second)]));
    assert!(
        !s.units[&a].prepared,
        "the bonus does not follow a unit to a new target"
    );
    assert_eq!(s.units[&a].campaign, Some(second));
}

#[test]
fn a_campaign_needs_a_city_on_explored_land_and_refusals_name_nothing() {
    let mut s = world(&[0, 1]);
    let target = city(&mut s, 1, hex(9, 4), 3);
    let spear = unit(&mut s, 0, UnitKind::Spearman, hex(3, 6));
    let i = s.map.index(hex(9, 4)).unwrap();
    s.players[0].explored = crate::bitset::BitSet::new(s.map.tiles.len());
    let errs = validate_orders(&s, PlayerId(0), &[join(spear, target)]);
    assert_eq!(errs.len(), 1, "{errs:?}");
    let name = s.cities[&target].name.clone();
    assert!(!format!("{errs:?}").contains(&name));
    s.players[0].explored.set(i);
    assert!(validate_orders(&s, PlayerId(0), &[join(spear, target)]).is_empty());
}

#[test]
fn a_member_that_dies_attacking_still_spends_an_assault_turn() {
    let mut s = world(&[0, 1]);
    let target = city(&mut s, 1, hex(9, 4), 3);
    let a = unit(&mut s, 0, UnitKind::Spearman, hex(7, 4));
    let b = unit(&mut s, 0, UnitKind::Spearman, hex(7, 5));
    let (mut s, _) = resolve_units(&s, &orders(0, vec![join(a, target), join(b, target)]));
    campaigns::end_of_turn(&mut s, &mut Vec::new());
    assert_eq!(s.player(PlayerId(0)).campaigns[&target].prepared_left(), 2);
    let battle = fatal_attack(a, target);
    s.units.remove(&a);
    let mut events = vec![battle];
    campaigns::end_of_turn(&mut s, &mut events);
    assert_eq!(s.player(PlayerId(0)).campaigns[&target].assault_turns, 1);
}

/// A battle in which `unit` attacked `city` and died.
fn fatal_attack(unit: UnitId, city: CityId) -> Event {
    Event::Battle {
        attacker: crate::events::Attacker::Unit(unit),
        attacker_owner: PlayerId(0),
        defender: crate::events::Defender::City {
            city,
            owner: PlayerId(1),
        },
        at: hex(9, 4),
        attacker_at: None,
        attacker_strength: Breakdown::default(),
        defender_strength: Breakdown::default(),
        damage_to_attacker: 100,
        damage_to_defender: 0,
        attacker_roll: 100,
        defender_roll: 100,
        attacker_hp_after: 0,
        defender_hp_after: 200,
        ranged: false,
        air_strike: false,
        meeting: false,
        defender_leaving: false,
    }
}

#[test]
fn a_member_that_switched_campaigns_and_died_counts_only_for_its_new_one() {
    let mut s = world(&[0, 1]);
    let first = city(&mut s, 1, hex(9, 4), 3);
    let second = city(&mut s, 1, hex(9, 9), 3);
    let a = unit(&mut s, 0, UnitKind::Spearman, hex(7, 4));
    let mover = unit(&mut s, 0, UnitKind::Spearman, hex(7, 5));
    let b = unit(&mut s, 0, UnitKind::Spearman, hex(7, 9));
    let (mut s, _) = resolve_units(
        &s,
        &orders(0, vec![join(a, first), join(mover, first), join(b, second)]),
    );
    campaigns::end_of_turn(&mut s, &mut Vec::new());
    let (mut s, _) = resolve_units(&s, &orders(0, vec![join(mover, second)]));
    s.units.remove(&mover);
    let mut events = vec![fatal_attack(mover, second)];
    campaigns::end_of_turn(&mut s, &mut events);
    let records = &s.player(PlayerId(0)).campaigns;
    assert_eq!(
        records[&first].assault_turns, 0,
        "the old campaign did not fight"
    );
    assert!(!records[&first].joined.contains(&mover));
    assert_eq!(records[&second].assault_turns, 1);
    assert!(
        records[&second].joined.contains(&mover),
        "the loss is the new campaign's"
    );
}
