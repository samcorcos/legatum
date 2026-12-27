//! Player campaigns (#1431): membership as a free action, end and stall reports, Prepared assault.

use crate::campaigns::{self, PREPARED_LABEL};
use crate::events::{CampaignEnd, Event};
use crate::hex::Hex;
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

/// A test game with opt-in `RuleExperiments::mobilization` enabled.
fn mob_world(seats: &[u8]) -> crate::state::GameState {
    let mut s = world(seats);
    s.setup.rule_experiments.mobilization = true;
    s
}

/// Grant `player` Mass Mobilisation plus Oil reveal (`Combustion`) and optional improved Oil tiles
/// inside `home`'s territory so World War / Modern units have strategic supply.
fn grant_mobilisation(
    s: &mut crate::state::GameState,
    player: PlayerId,
    oil_tiles: &[(CityId, Hex)],
) {
    let p = s.player_mut(player);
    p.techs.insert(TechId::Combustion);
    p.techs.insert(TechId::ReplaceableParts);
    p.techs.insert(TechId::MassMobilisation);
    for &(cid, tile) in oil_tiles {
        let t = s.map.get_mut(tile).expect("tile on map");
        t.owner = Some(player);
        t.city = Some(cid);
        t.resource = Some(crate::resources::Resource::Oil);
        t.improved = true;
    }
}

fn maintain_order(city: CityId, maintain: bool, suppliers: Vec<CityId>) -> Order {
    Order::SetCampaignMaintain {
        city,
        maintain,
        suppliers,
    }
}

#[test]
fn maintain_refused_in_default_standard_and_blitz_games() {
    // 1. Default Standard game (mobilization == false): refused even with Mass Mobilisation.
    let mut s = world(&[0, 1]);
    assert!(!s.setup.rule_experiments.mobilization);
    let home = city(&mut s, 0, hex(2, 4), 3);
    let target = city(&mut s, 1, hex(10, 4), 3);
    grant_mobilisation(&mut s, PlayerId(0), &[(home, hex(2, 3))]);
    let u = unit(&mut s, 0, UnitKind::Infantry, hex(6, 4));
    let (s, _) = resolve_units(&s, &orders(0, vec![join(u, target)]));

    for maintain in [true, false] {
        let errs = validate_orders(&s, PlayerId(0), &[maintain_order(target, maintain, vec![])]);
        assert_eq!(errs.len(), 1, "maintain={maintain}: {errs:?}");
        assert_eq!(errs[0].message, campaigns::MOBILIZATION_DISABLED_REASON);
    }
    let v = crate::player_view(&s, PlayerId(0));
    assert_eq!(v.campaigns.len(), 1);
    assert!(!v.campaigns[0].maintain);
    assert!(!v.campaigns[0].can_maintain);
    assert_eq!(v.campaigns[0].maintain_blocker, None);
    let view_json = serde_json::to_string(&v.campaigns[0]).unwrap();
    assert!(!view_json.contains("maintain"), "{view_json}");
    assert!(!view_json.contains("explicit_suppliers"), "{view_json}");
    assert!(!view_json.contains("suppliers_paused"), "{view_json}");

    // 2. Blitz game: mobilization stays off and SetCampaignMaintain is refused.
    let mut setup = crate::GameSetup::all_ai(7);
    setup.blitz = true;
    let mut blitz_state = crate::try_new_game(&setup).unwrap();
    assert!(!blitz_state.setup.rule_experiments.mobilization);
    let p0_city = blitz_state.capital_of(PlayerId(0)).unwrap().id;
    let p1_city = blitz_state.capital_of(PlayerId(1)).unwrap().id;
    let p1_pos = blitz_state.cities[&p1_city].pos;
    let n = blitz_state.map.tiles.len();
    for i in 0..n {
        blitz_state.players[0].explored.set(i);
    }
    blitz_state
        .player_mut(PlayerId(0))
        .techs
        .insert(TechId::MassMobilisation);
    let _ = p0_city;
    let _ = p1_pos;
    let errs = validate_orders(
        &blitz_state,
        PlayerId(0),
        &[maintain_order(p1_city, true, vec![])],
    );
    assert_eq!(errs.len(), 1);
    assert_eq!(errs[0].message, campaigns::MOBILIZATION_DISABLED_REASON);

    // 3. CLI experiment flag parses cleanly.
    let mut exp = crate::experiments::RuleExperiments::default();
    exp.apply("mobilization").unwrap();
    assert!(exp.mobilization);
}

#[test]
fn maintain_refused_before_mass_mobilisation_and_legal_once_researched() {
    let mut s = mob_world(&[0, 1]);
    let home = city(&mut s, 0, hex(2, 4), 3);
    let target = city(&mut s, 1, hex(10, 4), 3);
    let u = unit(&mut s, 0, UnitKind::Infantry, hex(6, 4));
    let (mut s, _) = resolve_units(&s, &orders(0, vec![join(u, target)]));

    // Before Mass Mobilisation: refused with exact message, and view shows blocker.
    let errs = validate_orders(&s, PlayerId(0), &[maintain_order(target, true, vec![])]);
    assert_eq!(errs.len(), 1);
    assert_eq!(errs[0].message, "Requires Mass Mobilisation");
    let v = crate::player_view(&s, PlayerId(0));
    assert_eq!(v.campaigns.len(), 1);
    assert!(!v.campaigns[0].maintain);
    assert!(!v.campaigns[0].can_maintain);
    assert_eq!(
        v.campaigns[0].maintain_blocker.as_deref(),
        Some("Requires Mass Mobilisation")
    );

    // Research Mass Mobilisation: now legal, and view reports can_maintain = true.
    grant_mobilisation(&mut s, PlayerId(0), &[(home, hex(2, 3))]);
    let v = crate::player_view(&s, PlayerId(0));
    assert!(v.campaigns[0].can_maintain);
    assert_eq!(v.campaigns[0].maintain_blocker, None);

    // Non-owned supplier is refused; non-existent campaign is refused.
    let bad_sup = validate_orders(
        &s,
        PlayerId(0),
        &[maintain_order(target, true, vec![target])],
    );
    assert_eq!(bad_sup.len(), 1);
    let bad_camp = validate_orders(&s, PlayerId(0), &[maintain_order(home, true, vec![])]);
    assert_eq!(bad_camp.len(), 1);

    // Free action: coexists with same-turn SetCampaign and MoveUnit without consuming unit's turn!
    let u2 = unit(&mut s, 0, UnitKind::Infantry, hex(6, 5));
    let same_turn = orders(
        0,
        vec![
            join(u2, target),
            maintain_order(target, true, vec![home]),
            Order::MoveUnit {
                unit: u2,
                to: hex(7, 5),
            },
        ],
    );
    assert!(validate_orders(&s, PlayerId(0), &same_turn[&PlayerId(0)]).is_empty());
    let (s, events) = resolve_units(&s, &same_turn);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::OrderFailed { .. })),
        "{events:?}"
    );
    assert_eq!(s.units[&u2].pos, hex(7, 5));
    let rec = &s.player(PlayerId(0)).campaigns[&target];
    assert!(rec.maintain);
    assert_eq!(rec.target_composition.get(&UnitKind::Infantry), Some(&2));
    assert!(rec.reinforcing_cities.contains(&home));

    // Disabling maintain is always legal on an active campaign.
    let off = orders(0, vec![maintain_order(target, false, vec![])]);
    assert!(validate_orders(&s, PlayerId(0), &off[&PlayerId(0)]).is_empty());
    let (s, _) = resolve_units(&s, &off);
    let rec = &s.player(PlayerId(0)).campaigns[&target];
    assert!(!rec.maintain);
    assert!(rec.target_composition.is_empty());
    assert!(rec.reinforcing_cities.is_empty());
}

#[test]
fn enabling_maintain_snapshots_force_upgrades_replacements_and_picks_nearest_eligible_city() {
    let mut s = mob_world(&[0, 1]);
    let far = city(&mut s, 0, hex(1, 4), 4);
    let near = city(&mut s, 0, hex(5, 4), 3);
    let target = city(&mut s, 1, hex(10, 4), 3);
    grant_mobilisation(&mut s, PlayerId(0), &[(far, hex(1, 3)), (near, hex(5, 3))]);
    s.player_mut(PlayerId(0)).techs.insert(TechId::Steel);

    let t1 = unit(&mut s, 0, UnitKind::TrenchInfantry, hex(8, 4));
    let t2 = unit(&mut s, 0, UnitKind::TrenchInfantry, hex(8, 5));
    let (mut s, _) = resolve_units(
        &s,
        &orders(
            0,
            vec![
                join(t1, target),
                join(t2, target),
                maintain_order(target, true, vec![]),
            ],
        ),
    );
    assert_eq!(
        s.player(PlayerId(0)).campaigns[&target].target_composition,
        std::collections::BTreeMap::from([(UnitKind::TrenchInfantry, 2)])
    );
    assert!(campaigns::deficit(&s, PlayerId(0), target).is_empty());

    // Explicitly adding a unit while maintain is on raises target_composition.
    let how = unit(&mut s, 0, UnitKind::Howitzer, hex(7, 4));
    let (mut s, _) = resolve_units(&s, &orders(0, vec![join(how, target)]));
    assert_eq!(
        s.player(PlayerId(0)).campaigns[&target]
            .target_composition
            .get(&UnitKind::Howitzer),
        Some(&1)
    );

    // Lose one TrenchInfantry -> deficit asks for upgraded Infantry, queued in `near` (closest).
    s.units.remove(&t2);
    assert_eq!(
        campaigns::deficit(&s, PlayerId(0), target),
        std::collections::BTreeMap::from([(UnitKind::Infantry, 1)])
    );
    let v_before = crate::player_view(&s, PlayerId(0));
    assert_eq!(
        v_before.campaigns[0].missing_units,
        vec![(UnitKind::Infantry, 1)]
    );

    let mut events = Vec::new();
    campaigns::end_of_turn(&mut s, &mut events);
    assert_eq!(
        s.cities[&near].producing,
        Some(ProductionItem::Unit {
            unit: UnitKind::Infantry
        })
    );
    assert_eq!(s.cities[&near].campaign_reinforcement, Some(target));
    assert_eq!(s.cities[&far].producing, None);
    assert_eq!(s.cities[&far].campaign_reinforcement, None);
    // Once in production, deficit is covered (0 missing).
    assert!(campaigns::deficit(&s, PlayerId(0), target).is_empty());

    // Explicit supplier list restricts replacement queuing to listed cities only.
    let (mut s, _) = resolve_units(
        &s,
        &orders(0, vec![maintain_order(target, true, vec![far])]),
    );
    assert_eq!(s.cities[&near].campaign_reinforcement, None);
    assert_eq!(s.cities[&near].producing, None);
    campaigns::end_of_turn(&mut s, &mut Vec::new());
    assert_eq!(s.cities[&near].producing, None);
    assert_eq!(
        s.cities[&far].producing,
        Some(ProductionItem::Unit {
            unit: UnitKind::Infantry
        })
    );
    assert_eq!(s.cities[&far].campaign_reinforcement, Some(target));
}

#[test]
fn completed_replacement_auto_enrolls_and_emits_team_visible_event() {
    let mut s = mob_world(&[0, 0, 1]);
    let home = city(&mut s, 0, hex(3, 4), 4);
    let _ally_city = city(&mut s, 1, hex(1, 8), 2);
    let target = city(&mut s, 2, hex(10, 4), 3);
    grant_mobilisation(
        &mut s,
        PlayerId(0),
        &[(home, hex(3, 3)), (home, hex(2, 4)), (home, hex(4, 4))],
    );
    // Put a rival scout right next to `home` so the rival has full vision of `home`.
    unit(&mut s, 2, UnitKind::Scout, hex(3, 5));

    let u1 = unit(&mut s, 0, UnitKind::Infantry, hex(9, 4));
    let u2 = unit(&mut s, 0, UnitKind::Infantry, hex(9, 5));
    let (mut s, _) = resolve_units(
        &s,
        &orders(
            0,
            vec![
                join(u1, target),
                join(u2, target),
                maintain_order(target, true, vec![]),
            ],
        ),
    );
    // Lose u2, run end_of_turn so `home` starts building a replacement Infantry.
    s.units.remove(&u2);
    campaigns::end_of_turn(&mut s, &mut Vec::new());
    assert_eq!(s.cities[&home].campaign_reinforcement, Some(target));

    // Almost complete the Infantry so it finishes on the next turn.
    let cost = crate::economy::city_production_cost(
        &s,
        &s.cities[&home],
        ProductionItem::Unit {
            unit: UnitKind::Infantry,
        },
    );
    s.cities.get_mut(&home).unwrap().production_stored = cost - 1;
    // Also give player 0 enough Gold to test that BuyItem does NOT hijack campaign_reinforcement.
    s.player_mut(PlayerId(0)).gold = 5000;
    crate::visibility::update_explored(&mut s);

    let before_owner = crate::event_visibility::event_visibility_view(&s, PlayerId(0));
    let before_ally = crate::event_visibility::event_visibility_view(&s, PlayerId(1));
    let before_rival = crate::event_visibility::event_visibility_view(&s, PlayerId(2));

    let (after, events) = crate::resolve_turn(
        &s,
        &orders(
            0,
            vec![Order::BuyItem {
                city: home,
                item: ProductionItem::Unit {
                    unit: UnitKind::Scout,
                },
            }],
        ),
    );
    let after_owner = crate::event_visibility::event_visibility_view(&after, PlayerId(0));
    let after_ally = crate::event_visibility::event_visibility_view(&after, PlayerId(1));
    let after_rival = crate::event_visibility::event_visibility_view(&after, PlayerId(2));

    let reinf: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            Event::CampaignReinforcement {
                player,
                target: t,
                unit,
                kind,
                from_city,
            } => Some((*player, *t, *unit, *kind, *from_city)),
            _ => None,
        })
        .collect();
    assert_eq!(reinf.len(), 1, "events: {events:?}");
    let (player, t, new_uid, kind, from_city) = reinf[0];
    assert_eq!(player, PlayerId(0));
    assert_eq!(t, target);
    assert_eq!(kind, UnitKind::Infantry);
    assert_eq!(from_city, home);

    // Auto-enrolled into the campaign without raising target_composition.
    assert_eq!(after.units[&new_uid].campaign, Some(target));
    let rec = &after.player(PlayerId(0)).campaigns[&target];
    assert!(rec.joined.contains(&new_uid));
    assert_eq!(rec.target_composition.get(&UnitKind::Infantry), Some(&2));
    assert_eq!(after.cities[&home].campaign_reinforcement, None);

    // Team-visible only: owner and teammate see it; rival does not even with sight of `home`.
    let has_reinf = |vis: &[crate::event_visibility::VisibleEvent]| {
        vis.iter().any(|e| {
            matches!(
                e,
                crate::event_visibility::VisibleEvent::Complete(
                    Event::CampaignReinforcement { .. }
                )
            )
        })
    };
    assert!(has_reinf(&crate::event_visibility::visible_events(
        &events,
        &before_owner,
        &after_owner
    )));
    assert!(has_reinf(&crate::event_visibility::visible_events(
        &events,
        &before_ally,
        &after_ally
    )));
    assert!(!has_reinf(&crate::event_visibility::visible_events(
        &events,
        &before_rival,
        &after_rival
    )));
}

#[test]
fn manual_production_immediately_overrides_campaign_reinforcement() {
    let mut s = mob_world(&[0, 1]);
    let home = city(&mut s, 0, hex(3, 4), 4);
    let target = city(&mut s, 1, hex(10, 4), 3);
    grant_mobilisation(&mut s, PlayerId(0), &[(home, hex(3, 3))]);

    let u1 = unit(&mut s, 0, UnitKind::Infantry, hex(8, 4));
    let u2 = unit(&mut s, 0, UnitKind::Infantry, hex(8, 5));
    let (mut s, _) = resolve_units(
        &s,
        &orders(
            0,
            vec![
                join(u1, target),
                join(u2, target),
                maintain_order(target, true, vec![]),
            ],
        ),
    );
    s.units.remove(&u2);
    campaigns::end_of_turn(&mut s, &mut Vec::new());
    assert_eq!(s.cities[&home].campaign_reinforcement, Some(target));

    // Manual SetProduction immediately clears campaign_reinforcement and takes over.
    let (mut s_prod, _) = crate::resolve_turn(
        &s,
        &orders(
            0,
            vec![Order::SetProduction {
                city: home,
                item: ProductionItem::Unit {
                    unit: UnitKind::Scout,
                },
            }],
        ),
    );
    assert_eq!(s_prod.cities[&home].campaign_reinforcement, None);
    assert_eq!(
        s_prod.cities[&home].producing,
        Some(ProductionItem::Unit {
            unit: UnitKind::Scout
        })
    );
    // Subsequent end_of_turn never overrides a manual build.
    campaigns::end_of_turn(&mut s_prod, &mut Vec::new());
    assert_eq!(s_prod.cities[&home].campaign_reinforcement, None);
    assert_eq!(
        s_prod.cities[&home].producing,
        Some(ProductionItem::Unit {
            unit: UnitKind::Scout
        })
    );

    // Manual SetProductionQueue also clears campaign_reinforcement immediately.
    let (s_queue, _) = crate::resolve_turn(
        &s,
        &orders(
            0,
            vec![Order::SetProductionQueue {
                city: home,
                queue: vec![ProductionItem::Unit {
                    unit: UnitKind::Scout,
                }],
            }],
        ),
    );
    assert_eq!(s_queue.cities[&home].campaign_reinforcement, None);
    assert_eq!(
        s_queue.cities[&home].producing,
        Some(ProductionItem::Unit {
            unit: UnitKind::Scout
        })
    );
}

#[test]
fn ending_campaign_clears_reinforcement_tags_and_keeps_banked_production() {
    let mut s = mob_world(&[0, 1]);
    let home = city(&mut s, 0, hex(3, 4), 4);
    let target = city(&mut s, 1, hex(10, 4), 3);
    grant_mobilisation(&mut s, PlayerId(0), &[(home, hex(3, 3))]);

    let u1 = unit(&mut s, 0, UnitKind::Infantry, hex(8, 4));
    let u2 = unit(&mut s, 0, UnitKind::Infantry, hex(8, 5));
    let (mut base, _) = resolve_units(
        &s,
        &orders(
            0,
            vec![
                join(u1, target),
                join(u2, target),
                maintain_order(target, true, vec![]),
            ],
        ),
    );
    base.units.remove(&u2);
    campaigns::end_of_turn(&mut base, &mut Vec::new());
    base.cities.get_mut(&home).unwrap().production_stored = 75;
    let inf = ProductionItem::Unit {
        unit: UnitKind::Infantry,
    };

    // 1. Capture (Taken)
    let mut s_taken = base.clone();
    s_taken.cities.get_mut(&target).unwrap().owner = PlayerId(0);
    campaigns::end_of_turn(&mut s_taken, &mut Vec::new());
    assert_eq!(s_taken.cities[&home].campaign_reinforcement, None);
    assert_eq!(s_taken.cities[&home].producing, None);
    assert_eq!(s_taken.cities[&home].banked(inf), 75);

    // 2. Defeated (all members lost)
    let mut s_defeated = base.clone();
    s_defeated.units.remove(&u1);
    campaigns::end_of_turn(&mut s_defeated, &mut Vec::new());
    assert_eq!(s_defeated.cities[&home].campaign_reinforcement, None);
    assert_eq!(s_defeated.cities[&home].producing, None);
    assert_eq!(s_defeated.cities[&home].banked(inf), 75);

    // 3. CalledOff (all members leave)
    let (mut s_cancel, _) = resolve_units(
        &base,
        &orders(
            0,
            vec![Order::SetCampaign {
                unit: u1,
                city: None,
            }],
        ),
    );
    campaigns::end_of_turn(&mut s_cancel, &mut Vec::new());
    assert_eq!(s_cancel.cities[&home].campaign_reinforcement, None);
    assert_eq!(s_cancel.cities[&home].producing, None);
    assert_eq!(s_cancel.cities[&home].banked(inf), 75);

    // 4. Peace
    let mut s_peace = base.clone();
    s_peace.diplomacy = Some(crate::diplomacy::DiplomacyState::new(
        s_peace.players.iter().map(|p| p.team),
    ));
    campaigns::end_of_turn(&mut s_peace, &mut Vec::new());
    assert_eq!(s_peace.cities[&home].campaign_reinforcement, None);
    assert_eq!(s_peace.cities[&home].producing, None);
    assert_eq!(s_peace.cities[&home].banked(inf), 75);

    // 5. Disabling maintain manually
    let (s_off, _) = resolve_units(
        &base,
        &orders(0, vec![maintain_order(target, false, vec![])]),
    );
    assert_eq!(s_off.cities[&home].campaign_reinforcement, None);
    assert_eq!(s_off.cities[&home].producing, None);
    assert_eq!(s_off.cities[&home].banked(inf), 75);
}

#[test]
fn maintain_respects_strategic_supply_russia_pop_gate_and_occupation_freeze() {
    // 1. Strategic supply (Oil): with 0 Oil, no Infantry replacement starts; with 1 spare Oil
    //    and 2 missing Infantry across 2 idle cities, only the nearest city starts building.
    let mut s = mob_world(&[0, 1]);
    let near = city(&mut s, 0, hex(5, 4), 4);
    let far = city(&mut s, 0, hex(1, 4), 4);
    let target = city(&mut s, 1, hex(10, 4), 3);
    grant_mobilisation(&mut s, PlayerId(0), &[]); // 0 Oil!
    let u1 = unit(&mut s, 0, UnitKind::Infantry, hex(8, 4));
    let u2 = unit(&mut s, 0, UnitKind::Infantry, hex(8, 5));
    let u3 = unit(&mut s, 0, UnitKind::Infantry, hex(8, 6));
    let (mut s, _) = resolve_units(
        &s,
        &orders(
            0,
            vec![
                join(u1, target),
                join(u2, target),
                join(u3, target),
                maintain_order(target, true, vec![]),
            ],
        ),
    );
    s.units.remove(&u2);
    s.units.remove(&u3);
    campaigns::end_of_turn(&mut s, &mut Vec::new());
    assert_eq!(
        s.cities[&near].producing, None,
        "0 Oil must block Infantry replacement"
    );
    assert_eq!(s.cities[&far].producing, None);

    // Grant 1 unimproved Oil deposit (gives 2 Oil supply: 1 used by living u1, 1 spare!).
    let oil_tile = s.map.get_mut(hex(5, 3)).unwrap();
    oil_tile.owner = Some(PlayerId(0));
    oil_tile.city = Some(near);
    oil_tile.resource = Some(crate::resources::Resource::Oil);
    oil_tile.improved = false;
    crate::resources::update_supply(&mut s, &mut Vec::new());

    campaigns::end_of_turn(&mut s, &mut Vec::new());
    assert_eq!(
        s.cities[&near].producing,
        Some(ProductionItem::Unit {
            unit: UnitKind::Infantry
        })
    );
    assert_eq!(s.cities[&near].campaign_reinforcement, Some(target));
    assert_eq!(
        s.cities[&far].producing, None,
        "second city must not exceed remaining Oil supply"
    );

    // 2. Russia Mass Conscription pop >= 2 gate: pop-1 near city skipped; pop-3 far city builds.
    let mut sr = mob_world(&[0, 1]);
    sr.players[0].faction = Faction::Russia;
    let r_near = city(&mut sr, 0, hex(5, 4), 1);
    let r_far = city(&mut sr, 0, hex(1, 4), 3);
    let r_target = city(&mut sr, 1, hex(10, 4), 3);
    grant_mobilisation(&mut sr, PlayerId(0), &[(r_far, hex(1, 3))]);
    let ru1 = unit(&mut sr, 0, UnitKind::Infantry, hex(8, 4));
    let ru2 = unit(&mut sr, 0, UnitKind::Infantry, hex(8, 5));
    let (mut sr, _) = resolve_units(
        &sr,
        &orders(
            0,
            vec![
                join(ru1, r_target),
                join(ru2, r_target),
                maintain_order(r_target, true, vec![]),
            ],
        ),
    );
    sr.units.remove(&ru2);
    campaigns::end_of_turn(&mut sr, &mut Vec::new());
    assert_eq!(
        sr.cities[&r_near].producing, None,
        "Russian pop-1 city cannot conscript land military"
    );
    assert_eq!(
        sr.cities[&r_far].producing,
        Some(ProductionItem::Unit {
            unit: UnitKind::Infantry
        })
    );
    assert_eq!(sr.cities[&r_far].campaign_reinforcement, Some(r_target));

    // 3. Occupation freeze: frozen near city skipped; unfrozen far city builds.
    let mut so = mob_world(&[0, 1]);
    let o_near = city(&mut so, 0, hex(5, 4), 4);
    let o_far = city(&mut so, 0, hex(1, 4), 4);
    let o_target = city(&mut so, 1, hex(10, 4), 3);
    so.cities.get_mut(&o_near).unwrap().occupied_from = Some(PlayerId(1));
    grant_mobilisation(&mut so, PlayerId(0), &[(o_far, hex(1, 3))]);
    let ou1 = unit(&mut so, 0, UnitKind::Infantry, hex(8, 4));
    let ou2 = unit(&mut so, 0, UnitKind::Infantry, hex(8, 5));
    let (mut so, _) = resolve_units(
        &so,
        &orders(
            0,
            vec![
                join(ou1, o_target),
                join(ou2, o_target),
                maintain_order(o_target, true, vec![]),
            ],
        ),
    );
    so.units.remove(&ou2);
    campaigns::end_of_turn(&mut so, &mut Vec::new());
    assert_eq!(
        so.cities[&o_near].producing, None,
        "occupation-frozen city must not queue campaign replacements"
    );
    assert_eq!(
        so.cities[&o_far].producing,
        Some(ProductionItem::Unit {
            unit: UnitKind::Infantry
        })
    );
    assert_eq!(so.cities[&o_far].campaign_reinforcement, Some(o_target));
}

#[test]
fn standard_campaigns_with_maintain_false_are_unchanged_and_private() {
    let mut s = mob_world(&[0, 1]);
    let home = city(&mut s, 0, hex(3, 4), 4);
    let target = city(&mut s, 1, hex(10, 4), 3);
    grant_mobilisation(&mut s, PlayerId(0), &[(home, hex(3, 3))]);
    let u1 = unit(&mut s, 0, UnitKind::Infantry, hex(8, 4));
    let u2 = unit(&mut s, 0, UnitKind::Infantry, hex(8, 5));
    let (mut s, _) = resolve_units(&s, &orders(0, vec![join(u1, target), join(u2, target)]));
    s.units.remove(&u2);
    campaigns::end_of_turn(&mut s, &mut Vec::new());

    assert_eq!(s.cities[&home].producing, None);
    assert_eq!(s.cities[&home].campaign_reinforcement, None);
    assert!(campaigns::deficit(&s, PlayerId(0), target).is_empty());

    // Serde backward compatibility: default fields omitted when off.
    let camp_json = serde_json::to_string(&s.player(PlayerId(0)).campaigns[&target]).unwrap();
    assert!(!camp_json.contains("maintain"), "{camp_json}");
    assert!(!camp_json.contains("target_composition"), "{camp_json}");
    assert!(!camp_json.contains("reinforcing_cities"), "{camp_json}");
    let city_json = serde_json::to_string(&s.cities[&home]).unwrap();
    assert!(!city_json.contains("campaign_reinforcement"), "{city_json}");

    // Rival view never sees player 0's campaigns.
    let rival_view = crate::player_view(&s, PlayerId(1));
    assert!(rival_view.campaigns.is_empty());
}

#[test]
fn call_off_and_last_member_death_cancel_finishing_replacement_before_production() {
    let mut s = mob_world(&[0, 1]);
    let home = city(&mut s, 0, hex(3, 4), 4);
    let target = city(&mut s, 1, hex(10, 4), 3);
    grant_mobilisation(&mut s, PlayerId(0), &[(home, hex(3, 3))]);
    let u1 = unit(&mut s, 0, UnitKind::Infantry, hex(9, 4));
    let u2 = unit(&mut s, 0, UnitKind::Infantry, hex(8, 5));
    let (mut base, _) = resolve_units(
        &s,
        &orders(
            0,
            vec![
                join(u1, target),
                join(u2, target),
                maintain_order(target, true, vec![]),
            ],
        ),
    );
    base.units.remove(&u2);
    campaigns::end_of_turn(&mut base, &mut Vec::new());
    let inf = ProductionItem::Unit {
        unit: UnitKind::Infantry,
    };
    assert_eq!(base.cities[&home].campaign_reinforcement, Some(target));
    let cost = crate::economy::city_production_cost(&base, &base.cities[&home], inf);
    base.cities.get_mut(&home).unwrap().production_stored = cost - 1;

    // 1. Call off (`SetCampaign { city: None }` on the last living member) on the completion turn:
    //    tagged replacement is cancelled and banked before production, never resurrects campaign.
    let (after_call_off, events_call_off) = crate::resolve_turn(
        &base,
        &orders(
            0,
            vec![Order::SetCampaign {
                unit: u1,
                city: None,
            }],
        ),
    );
    assert!(
        !events_call_off
            .iter()
            .any(|e| matches!(e, Event::CampaignReinforcement { .. })),
        "called-off campaign must not enroll replacement: {events_call_off:?}"
    );
    assert!(
        !events_call_off.iter().any(|e| matches!(
            e,
            Event::ProductionCompleted { item, .. } if *item == inf
        )),
        "cancelled replacement must not complete: {events_call_off:?}"
    );
    assert!(after_call_off.player(PlayerId(0)).campaigns.is_empty());
    assert_eq!(after_call_off.cities[&home].campaign_reinforcement, None);
    assert_eq!(after_call_off.cities[&home].producing, None);
    assert_eq!(after_call_off.cities[&home].banked(inf), cost - 1);

    // 2. Last-member combat death on the completion turn: tagged replacement is cancelled and
    //    banked before production, campaign ends Defeated instead of being resurrected.
    let mut combat_base = base.clone();
    // Place a healthy full-strength defender on `target` and drop `u1` to 1 HP so attacking dies.
    unit(&mut combat_base, 1, UnitKind::HunterKiller, hex(10, 4));
    combat_base.units.get_mut(&u1).unwrap().hp = 1;
    let (after_death, events_death) = crate::resolve_turn(
        &combat_base,
        &orders(
            0,
            vec![Order::MoveUnit {
                unit: u1,
                to: hex(10, 4),
            }],
        ),
    );
    assert!(!after_death.units.contains_key(&u1), "u1 should have died");
    assert!(
        !events_death
            .iter()
            .any(|e| matches!(e, Event::CampaignReinforcement { .. })),
        "wiped-out campaign must not enroll replacement: {events_death:?}"
    );
    assert!(
        !events_death.iter().any(|e| matches!(
            e,
            Event::ProductionCompleted { item, .. } if *item == inf
        )),
        "wiped-out campaign replacement must not complete: {events_death:?}"
    );
    assert!(events_death.iter().any(|e| matches!(
        e,
        Event::CampaignEnded {
            reason: CampaignEnd::Defeated,
            ..
        }
    )));
    assert!(after_death.player(PlayerId(0)).campaigns.is_empty());
    assert_eq!(after_death.cities[&home].campaign_reinforcement, None);
    assert_eq!(after_death.cities[&home].producing, None);
    assert_eq!(after_death.cities[&home].banked(inf), cost - 1);
}

#[test]
fn validation_projects_maintain_disable_and_supplier_change_for_same_turn_supply() {
    let mut s = mob_world(&[0, 1]);
    let near = city(&mut s, 0, hex(5, 4), 4);
    let far = city(&mut s, 0, hex(1, 4), 4);
    let target = city(&mut s, 1, hex(10, 4), 3);
    grant_mobilisation(&mut s, PlayerId(0), &[]);
    // 1 unimproved Oil deposit = 2 Oil total: 1 used by living u1, 1 reserved by `near`'s
    // replacement Infantry (0 spare Oil until `near`'s tagged build is cancelled!).
    let oil_tile = s.map.get_mut(hex(5, 3)).unwrap();
    oil_tile.owner = Some(PlayerId(0));
    oil_tile.city = Some(near);
    oil_tile.resource = Some(crate::resources::Resource::Oil);
    oil_tile.improved = false;
    crate::resources::update_supply(&mut s, &mut Vec::new());

    let u1 = unit(&mut s, 0, UnitKind::Infantry, hex(8, 4));
    let u2 = unit(&mut s, 0, UnitKind::Infantry, hex(8, 5));
    let (mut base, _) = resolve_units(
        &s,
        &orders(
            0,
            vec![
                join(u1, target),
                join(u2, target),
                maintain_order(target, true, vec![]),
            ],
        ),
    );
    base.units.remove(&u2);
    campaigns::end_of_turn(&mut base, &mut Vec::new());
    let inf = ProductionItem::Unit {
        unit: UnitKind::Infantry,
    };
    assert_eq!(base.cities[&near].producing, Some(inf));
    assert_eq!(base.cities[&near].campaign_reinforcement, Some(target));
    // Sanity check: without releasing `near`'s reservation, starting Infantry in `far` is blocked.
    assert!(
        !validate_orders(
            &base,
            PlayerId(0),
            &[Order::SetProduction {
                city: far,
                item: inf,
            }]
        )
        .is_empty()
    );

    // 1. Disabling Maintain releases `near`'s Oil: validation and resolve_turn both accept.
    let disable_orders = vec![
        maintain_order(target, false, vec![]),
        Order::SetProduction {
            city: far,
            item: inf,
        },
    ];
    assert!(
        validate_orders(&base, PlayerId(0), &disable_orders).is_empty(),
        "validation must project Maintain disable supply release"
    );
    let (after_disable, events_disable) = crate::resolve_turn(&base, &orders(0, disable_orders));
    assert!(
        !events_disable
            .iter()
            .any(|e| matches!(e, Event::OrderFailed { .. })),
        "{events_disable:?}"
    );
    assert_eq!(after_disable.cities[&near].producing, None);
    assert_eq!(after_disable.cities[&near].campaign_reinforcement, None);
    assert_eq!(after_disable.cities[&far].producing, Some(inf));
    assert_eq!(after_disable.cities[&far].campaign_reinforcement, None);

    // 2. Changing suppliers to `[far]` cancels `near`'s tagged build and releases its Oil:
    //    validation and resolve_turn both accept `far` starting manual Infantry.
    let swap_orders = vec![
        maintain_order(target, true, vec![far]),
        Order::SetProduction {
            city: far,
            item: inf,
        },
    ];
    assert!(
        validate_orders(&base, PlayerId(0), &swap_orders).is_empty(),
        "validation must project supplier-change supply release"
    );
    let (after_swap, events_swap) = crate::resolve_turn(&base, &orders(0, swap_orders));
    assert!(
        !events_swap
            .iter()
            .any(|e| matches!(e, Event::OrderFailed { .. })),
        "{events_swap:?}"
    );
    assert_eq!(after_swap.cities[&near].producing, None);
    assert_eq!(after_swap.cities[&near].campaign_reinforcement, None);
    assert_eq!(after_swap.cities[&far].producing, Some(inf));
    assert_eq!(after_swap.cities[&far].campaign_reinforcement, None);
}

#[test]
fn explicit_empty_production_queue_keeps_city_idle_for_the_turn() {
    let mut s = mob_world(&[0, 1]);
    let home = city(&mut s, 0, hex(3, 4), 4);
    let target = city(&mut s, 1, hex(10, 4), 3);
    grant_mobilisation(&mut s, PlayerId(0), &[(home, hex(3, 3))]);
    let u1 = unit(&mut s, 0, UnitKind::Infantry, hex(8, 4));
    let u2 = unit(&mut s, 0, UnitKind::Infantry, hex(8, 5));
    let (mut base, _) = resolve_units(
        &s,
        &orders(
            0,
            vec![
                join(u1, target),
                join(u2, target),
                maintain_order(target, true, vec![]),
            ],
        ),
    );
    base.units.remove(&u2);
    campaigns::end_of_turn(&mut base, &mut Vec::new());
    assert_eq!(base.cities[&home].campaign_reinforcement, Some(target));

    let (after, events) = crate::resolve_turn(
        &base,
        &orders(
            0,
            vec![Order::SetProductionQueue {
                city: home,
                queue: vec![],
            }],
        ),
    );
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::OrderFailed { .. })),
        "{events:?}"
    );
    assert_eq!(
        after.cities[&home].campaign_reinforcement, None,
        "explicit empty queue must not be immediately reassigned on the same turn"
    );
    assert_eq!(after.cities[&home].producing, None);
}

#[test]
fn losing_sole_explicit_supplier_pauses_supply_and_never_silently_expands() {
    let mut s = mob_world(&[0, 1]);
    let supplier = city(&mut s, 0, hex(5, 4), 4);
    let backup = city(&mut s, 0, hex(1, 4), 4);
    let target = city(&mut s, 1, hex(10, 4), 3);
    grant_mobilisation(&mut s, PlayerId(0), &[(backup, hex(1, 3))]);
    let u1 = unit(&mut s, 0, UnitKind::Infantry, hex(8, 4));
    let u2 = unit(&mut s, 0, UnitKind::Infantry, hex(8, 5));
    let (mut s, _) = resolve_units(
        &s,
        &orders(
            0,
            vec![
                join(u1, target),
                join(u2, target),
                maintain_order(target, true, vec![supplier]),
            ],
        ),
    );
    let v_ok = crate::player_view(&s, PlayerId(0));
    assert!(v_ok.campaigns[0].explicit_suppliers);
    assert!(!v_ok.campaigns[0].suppliers_paused);
    assert_eq!(v_ok.campaigns[0].reinforcing_cities, vec![supplier]);

    // Sole explicit supplier is captured, and a campaign unit dies while `backup` is idle.
    s.cities.get_mut(&supplier).unwrap().owner = PlayerId(1);
    s.units.remove(&u2);
    campaigns::end_of_turn(&mut s, &mut Vec::new());

    // Must NOT silently expand replacement queuing to `backup`.
    assert_eq!(s.cities[&backup].producing, None);
    assert_eq!(s.cities[&backup].campaign_reinforcement, None);

    // Owner view unambiguously distinguishes paused explicit suppliers from automatic mode.
    let v_paused = crate::player_view(&s, PlayerId(0));
    assert_eq!(v_paused.campaigns.len(), 1);
    assert!(v_paused.campaigns[0].maintain);
    assert!(v_paused.campaigns[0].explicit_suppliers);
    assert!(v_paused.campaigns[0].suppliers_paused);
    assert!(v_paused.campaigns[0].reinforcing_cities.is_empty());
    assert_eq!(
        v_paused.campaigns[0].missing_units,
        vec![(UnitKind::Infantry, 1)]
    );
}

#[test]
fn mixed_tier_army_matches_highest_covered_slots_first_and_respects_slot_floors() {
    let mut s = mob_world(&[0, 1]);
    let home = city(&mut s, 0, hex(3, 4), 4);
    let target = city(&mut s, 1, hex(10, 4), 3);
    grant_mobilisation(&mut s, PlayerId(0), &[]);
    s.player_mut(PlayerId(0))
        .techs
        .insert(TechId::Industrialization);
    s.player_mut(PlayerId(0)).techs.insert(TechId::Rifling);

    // 1 unimproved Oil deposit (2 Oil total, both used by the 2 living Infantry -> 0 spare Oil)
    // + 1 unimproved Coal deposit (2 Coal total -> 2 spare Coal for Rifleman).
    let oil_tile = s.map.get_mut(hex(3, 3)).unwrap();
    oil_tile.owner = Some(PlayerId(0));
    oil_tile.city = Some(home);
    oil_tile.resource = Some(crate::resources::Resource::Oil);
    oil_tile.improved = false;
    let coal_tile = s.map.get_mut(hex(2, 4)).unwrap();
    coal_tile.owner = Some(PlayerId(0));
    coal_tile.city = Some(home);
    coal_tile.resource = Some(crate::resources::Resource::Coal);
    coal_tile.improved = false;
    crate::resources::update_supply(&mut s, &mut Vec::new());

    let inf1 = unit(&mut s, 0, UnitKind::Infantry, hex(8, 4));
    let inf2 = unit(&mut s, 0, UnitKind::Infantry, hex(8, 5));
    let rifle = unit(&mut s, 0, UnitKind::Rifleman, hex(8, 6));
    let (base, _) = resolve_units(
        &s,
        &orders(
            0,
            vec![
                join(inf1, target),
                join(inf2, target),
                join(rifle, target),
                maintain_order(target, true, vec![]),
            ],
        ),
    );

    // Case 1: Both Infantry survive (using both Oil), Rifleman dies -> the 2 living Infantry cover
    // both Infantry slots, leaving the Rifleman slot uncovered; Coal is available so `home` falls
    // back to Rifleman (at-or-above Rifleman's own floor) instead of stalling on 0 spare Oil!
    let mut s_rifle_lost = base.clone();
    s_rifle_lost.units.remove(&rifle);
    campaigns::end_of_turn(&mut s_rifle_lost, &mut Vec::new());
    assert_eq!(
        s_rifle_lost.cities[&home].producing,
        Some(ProductionItem::Unit {
            unit: UnitKind::Rifleman
        }),
        "mixed army with 2 surviving Infantry and lost Rifleman must build Rifleman using Coal"
    );
    assert_eq!(
        s_rifle_lost.cities[&home].campaign_reinforcement,
        Some(target)
    );

    // Case 2: 1 Infantry dies while 1 Infantry + 1 Rifleman survive, and 0 spare Oil remains
    // (remove the Oil deposit so Oil == 0 while Coal == 2): the surviving Rifleman covers only
    // the Rifleman slot, leaving an Infantry slot uncovered; missing Infantry must NOT downgrade
    // below its own Infantry floor to Rifleman!
    let mut s_inf_lost = base.clone();
    s_inf_lost.units.remove(&inf2);
    s_inf_lost.map.get_mut(hex(3, 3)).unwrap().resource = None;
    crate::resources::update_supply(&mut s_inf_lost, &mut Vec::new());
    campaigns::end_of_turn(&mut s_inf_lost, &mut Vec::new());
    assert_eq!(
        s_inf_lost.cities[&home].producing, None,
        "missing Infantry slot must not be replaced below its own tier"
    );
    assert_eq!(s_inf_lost.cities[&home].campaign_reinforcement, None);
}

#[test]
fn invalid_maintain_followed_by_valid_disable_has_validation_and_resolution_parity() {
    let mut s = mob_world(&[0, 1]);
    let near = city(&mut s, 0, hex(5, 4), 4);
    let far = city(&mut s, 0, hex(1, 4), 4);
    let target = city(&mut s, 1, hex(10, 4), 3);
    grant_mobilisation(&mut s, PlayerId(0), &[]);
    // 1 unimproved Oil deposit = 2 Oil: 1 used by living u1, 1 reserved by `near`'s replacement.
    let oil_tile = s.map.get_mut(hex(5, 3)).unwrap();
    oil_tile.owner = Some(PlayerId(0));
    oil_tile.city = Some(near);
    oil_tile.resource = Some(crate::resources::Resource::Oil);
    oil_tile.improved = false;
    crate::resources::update_supply(&mut s, &mut Vec::new());

    let u1 = unit(&mut s, 0, UnitKind::Infantry, hex(8, 4));
    let u2 = unit(&mut s, 0, UnitKind::Infantry, hex(8, 5));
    let (mut base, _) = resolve_units(
        &s,
        &orders(
            0,
            vec![
                join(u1, target),
                join(u2, target),
                maintain_order(target, true, vec![]),
            ],
        ),
    );
    base.units.remove(&u2);
    campaigns::end_of_turn(&mut base, &mut Vec::new());
    let inf = ProductionItem::Unit {
        unit: UnitKind::Infantry,
    };
    assert_eq!(base.cities[&near].producing, Some(inf));

    // Order 0: invalid supplier (enemy `target`);
    // Order 1: valid disable Maintain (releases `near`'s Oil);
    // Order 2: start Infantry in `far` (uses released Oil).
    // Both `validate_orders` and `resolve_turn` must fail ONLY Order 0 and accept Orders 1 & 2.
    let list = vec![
        maintain_order(target, true, vec![target]),
        maintain_order(target, false, vec![]),
        Order::SetProduction {
            city: far,
            item: inf,
        },
    ];
    let errs = validate_orders(&base, PlayerId(0), &list);
    assert_eq!(
        errs.len(),
        1,
        "expected exactly 1 validation error: {errs:?}"
    );
    assert_eq!(errs[0].index, 0);

    let (after, events) = crate::resolve_turn(&base, &orders(0, list));
    let failed: Vec<_> = events
        .iter()
        .filter(|e| matches!(e, Event::OrderFailed { .. }))
        .collect();
    assert_eq!(
        failed.len(),
        1,
        "resolution must emit exactly 1 OrderFailed matching validation: {failed:?}"
    );
    assert!(!after.player(PlayerId(0)).campaigns[&target].maintain);
    assert_eq!(after.cities[&near].producing, None);
    assert_eq!(after.cities[&near].campaign_reinforcement, None);
    assert_eq!(after.cities[&far].producing, Some(inf));
    assert_eq!(after.cities[&far].campaign_reinforcement, None);
}
