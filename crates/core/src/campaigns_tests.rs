//! Player campaigns (#1431): membership as a free action, end and stall reports, Prepared assault.

use crate::campaigns::{self, PREPARED_LABEL};
use crate::events::{CampaignEnd, Event};
use crate::orders::Order;
use crate::rules::test_support::*;
use crate::rules::validate_orders;
use crate::types::*;

fn join(unit: UnitId, city: CityId) -> Order {
    Order::SetCampaign {
        unit,
        city: Some(city),
    }
}

#[test]
fn joining_is_a_free_action_beside_the_units_own_order() {
    let mut s = game(&[0, 1]);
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
    let mut s = game(&[0, 1, 0]);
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
    let mut s = game(&[0, 1]);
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
    let mut s = game(&[0, 1]);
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
    let mut s = game(&[0, 1]);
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
    let mut s = game(&[0, 1]);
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

#[test]
fn an_army_near_the_city_that_does_no_damage_reports_a_stall() {
    let mut s = game(&[0, 1]);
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
