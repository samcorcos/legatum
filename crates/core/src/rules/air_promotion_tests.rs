//! Air promotions and nose-art names (rules 146): aircraft climb their own A/B ladder, the perks
//! fight in strikes and air duels, and the third promotion earns a name of their people.

use super::air::{base_new, find};
use super::battle_record::{self, NameDeed};
use super::promotion;
use super::test_support::*;
use crate::data;
use crate::events::Event;
use crate::orders::Order;
use crate::state::GameState;
use crate::types::*;

const P0: PlayerId = PlayerId(0);

/// Two empires at war, P0's city at (3,4) with a Scout for sight, P1's city at (7,4).
fn arena() -> (GameState, CityId, CityId) {
    let mut s = game(&[0, 1]);
    let a = city(&mut s, 0, hex(3, 4), 3);
    let b = city(&mut s, 1, hex(7, 4), 3);
    unit(&mut s, 0, UnitKind::Scout, hex(5, 4));
    (s, a, b)
}

fn plane_in(s: &mut GameState, home: CityId, kind: UnitKind, xp: u32) -> UnitId {
    base_new(s, home, kind);
    let a = s.aircraft.last_mut().unwrap();
    a.xp = xp;
    a.id
}

fn view_plane(s: &GameState, id: UnitId) -> crate::view::AircraftView {
    crate::view::player_view(s, P0)
        .aircraft
        .iter()
        .find(|a| a.id == id)
        .cloned()
        .expect("own aircraft in view")
}

#[test]
fn aircraft_climb_their_own_ladder() {
    use VeteranPerk::*;
    let (mut s, home, _) = arena();
    let green = plane_in(&mut s, home, UnitKind::Biplane, 0);
    let veteran = plane_in(
        &mut s,
        home,
        UnitKind::Fighter,
        promotion::threshold(1).unwrap(),
    );
    assert_eq!(view_plane(&s, green).promotion_choices, None);
    assert_eq!(
        view_plane(&s, veteran).promotion_choices,
        Some([Dogfighter, DiveBomber])
    );
    // A ground perk is refused for a plane, and a plane perk for a soldier.
    assert!(promotion::check_promote(&s, P0, veteran, Shock).is_err());
    assert!(promotion::check_promote(&s, P0, veteran, Dogfighter).is_ok());
    let soldier = unit(&mut s, 0, UnitKind::Spearman, hex(2, 4));
    s.units.get_mut(&soldier).unwrap().xp = promotion::threshold(1).unwrap();
    assert!(promotion::check_promote(&s, P0, soldier, Dogfighter).is_err());
    assert_eq!(
        promotion::tier_choices(UnitClass::Air, 2),
        Some([PrecisionBombing, GroundCrew])
    );
    assert_eq!(
        promotion::tier_choices(UnitClass::Air, 3),
        Some([Ace, Pathfinder])
    );
}

#[test]
fn an_air_promotion_is_free_and_its_perk_fights_in_the_same_turn_strike() {
    let (mut s, home, _) = arena();
    let victim = unit(&mut s, 1, UnitKind::Rifleman, hex(6, 4));
    let plane = plane_in(
        &mut s,
        home,
        UnitKind::Bomber,
        promotion::threshold(1).unwrap(),
    );
    let view = crate::view::player_view(&s, P0);
    let plain = crate::forecast::forecast_air_strike(&view, plane, hex(6, 4)).unwrap();
    let mut promoted_view = view.clone();
    crate::forecast::project_promotions_on_view(
        &mut promoted_view,
        &[crate::forecast::PendingPromotion {
            unit: plane,
            perk: VeteranPerk::DiveBomber,
        }],
    );
    let promoted = crate::forecast::forecast_air_strike(&promoted_view, plane, hex(6, 4)).unwrap();
    let bonus = data::unit_stats(UnitKind::Bomber).ranged * 15 / 100;
    assert_eq!(
        promoted.attacker_strength.total,
        plain.attacker_strength.total + bonus
    );
    assert!(
        promoted
            .attacker_strength
            .parts
            .iter()
            .any(|l| l.0 == "Dive Bomber (+15%)")
    );

    let os = orders(
        0,
        vec![
            Order::PromoteUnit {
                unit: plane,
                perk: VeteranPerk::DiveBomber,
            },
            Order::AirStrike {
                plane,
                target: hex(6, 4),
            },
        ],
    );
    assert!(crate::rules::validate_orders(&s, P0, &os[&P0]).is_empty());
    let (next, events) = crate::rules::resolve_turn(&s, &os);
    assert_eq!(
        find(&next, plane).unwrap().promotions,
        vec![VeteranPerk::DiveBomber]
    );
    let battle = events
        .iter()
        .find_map(|e| match e {
            Event::Battle {
                attacker_strength, ..
            } => Some(attacker_strength.clone()),
            _ => None,
        })
        .expect("the strike landed");
    assert!(
        battle.parts.iter().any(|l| l.0 == "Dive Bomber (+15%)"),
        "{battle:?}"
    );
    assert!(events.iter().any(|e| matches!(e,
        Event::UnitSpecialized { unit, perk: VeteranPerk::DiveBomber, .. } if *unit == plane)));
    // The strike went on the plane's record in its hangar.
    let record = &find(&next, plane).unwrap().record;
    assert_eq!(record.battles, 1);
    assert_eq!(record.site, Some(hex(6, 4)));
    let _ = victim;
}

#[test]
fn duel_perks_fight_on_both_sides_of_an_interception() {
    let off = crate::experiments::FactionRuleSet::EMPTY;
    let base = data::unit_stats(UnitKind::Fighter).strength;
    let attack = promotion::attack_perk_bonuses(
        base,
        &[VeteranPerk::Dogfighter, VeteranPerk::Ace],
        false,
        false,
        false,
    );
    assert_eq!(
        attack.iter().map(|(_, b)| b).sum::<i32>(),
        2 * (base * 15 / 100)
    );
    // A strike is a shot: the duel perks stay out of it, the strike perks come in.
    let strike = promotion::attack_perk_bonuses(
        base,
        &[VeteranPerk::Dogfighter, VeteranPerk::Pathfinder],
        true,
        true,
        false,
    );
    assert_eq!(strike.len(), 1);
    assert_eq!(strike[0].0, "Pathfinder (+15%)");
    let defend = promotion::defense_perk_bonuses(base, &[VeteranPerk::Ace], Terrain::Plains, true);
    assert_eq!(defend, vec![("Ace (+15%)".to_string(), base * 15 / 100)]);
    let _ = off;
}

#[test]
fn ground_crew_speeds_hangar_repairs() {
    let (mut s, home, _) = arena();
    let plane = plane_in(&mut s, home, UnitKind::Fighter, 0);
    let before = super::air::resting_heal(&s, find(&s, plane).unwrap()).total;
    s.aircraft[0].promotions = vec![VeteranPerk::Dogfighter, VeteranPerk::GroundCrew];
    let after = super::air::resting_heal(&s, find(&s, plane).unwrap()).total;
    assert_eq!(after, before + promotion::GROUND_CREW_HEAL);
}

#[test]
fn the_third_air_promotion_earns_a_nose_art_name_and_the_owner_can_rename_it() {
    let (mut s, home, _) = arena();
    s.player_mut(P0).faction = Faction::Rome;
    let plane = plane_in(
        &mut s,
        home,
        UnitKind::Bomber,
        promotion::threshold(3).unwrap(),
    );
    s.aircraft[0].promotions = vec![VeteranPerk::DiveBomber, VeteranPerk::PrecisionBombing];
    // Not named before level 3's choice; a rename waits for level 3 (it has it).
    let os = orders(
        0,
        vec![Order::PromoteUnit {
            unit: plane,
            perk: VeteranPerk::Pathfinder,
        }],
    );
    let (next, events) = crate::rules::resolve_turn(&s, &os);
    let name = find(&next, plane).unwrap().name.clone().expect("named");
    assert!(battle_record::nose_art(Some(Faction::Rome), false).contains(&name.as_str()));
    assert!(events.iter().any(|e| matches!(e,
        Event::UnitNamed { unit, name: n, deed: NameDeed::HeldGround, .. } if *unit == plane && *n == name)));
    assert_eq!(
        view_plane(&next, plane).name.as_deref(),
        Some(name.as_str())
    );

    let mut s2 = next.clone();
    s2.turn += 1;
    let rename = orders(
        0,
        vec![Order::RenameUnit {
            unit: plane,
            name: "  Memphis   Lady ".into(),
        }],
    );
    let (after, _) = crate::rules::resolve_turn(&s2, &rename);
    assert_eq!(
        find(&after, plane).unwrap().name.as_deref(),
        Some("Memphis Lady")
    );
}

#[test]
fn a_second_plane_takes_the_next_free_name_of_its_era() {
    let (mut s, home, _) = arena();
    s.player_mut(P0).faction = Faction::Russia;
    let first = plane_in(&mut s, home, UnitKind::JetFighter, 0);
    let second = plane_in(&mut s, home, UnitKind::JetFighter, 0);
    let (name, _, _) = battle_record::earned_air_name(&s, first).unwrap();
    assert!(battle_record::nose_art(Some(Faction::Russia), true).contains(&name.as_str()));
    s.aircraft[0].name = Some(name.clone());
    let (other, _, _) = battle_record::earned_air_name(&s, second).unwrap();
    assert_ne!(other, name);
}

#[test]
fn every_nose_art_name_passes_the_name_rules() {
    for faction in Faction::ALL.map(Some).into_iter().chain([None]) {
        for jet in [false, true] {
            let names = battle_record::nose_art(faction, jet);
            for name in names {
                let numbered = format!("{name} X");
                assert_eq!(
                    promotion::sanitize_unit_name(&numbered).as_deref(),
                    Ok(numbered.as_str())
                );
            }
            let mut sorted = names.to_vec();
            sorted.sort_unstable();
            sorted.dedup();
            assert_eq!(sorted.len(), names.len(), "{faction:?} {jet}");
        }
    }
}

#[test]
fn a_plane_shot_down_with_its_city_is_reported_by_name() {
    let (mut s, home, _) = arena();
    let plane = plane_in(&mut s, home, UnitKind::Bomber, 0);
    s.aircraft[0].name = Some("Lupa".into());
    let mut events = Vec::new();
    super::air::lose_city_aircraft(&mut s, home, &mut events);
    assert!(events.iter().any(|e| matches!(e,
        Event::UnitDestroyed { unit, unit_name: Some(n), .. } if *unit == plane && n == "Lupa")));
}
