use super::*;
use crate::Hex;
use crate::rules::test_support::*;
use crate::rules::{resolve_turn, validate_orders};

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
/// The promotion level a retiring veteran needs.
const RETIRE_LEVEL: u8 = goals::SPARTA_RETIRE_LEVEL;

fn act(action: Action) -> Order {
    Order::Action { action }
}

fn signal_game() -> GameState {
    let mut s = game(&[0, 1, 2, 2]);
    s.player_mut(A).faction = Faction::Athens;
    city(&mut s, 0, hex(1, 1), 3);
    city(&mut s, 1, hex(10, 1), 3);
    city(&mut s, 2, hex(1, 8), 3);
    city(&mut s, 3, hex(10, 8), 3);
    crate::missions::fixture::begin_great_deed(&mut s, A);
    s
}

#[test]
fn broadcast_gives_every_living_rival_outside_the_team_three_picks() {
    let mut s = signal_game();
    // An eliminated rival receives nothing; a teammate of the broadcaster would not either.
    s.player_mut(PlayerId(3)).alive = false;
    let (next, events) = resolve_turn(&s, &orders(0, vec![act(Action::Broadcast)]));
    assert_eq!(next.player(B).free_techs_pending, 3);
    assert_eq!(next.player(PlayerId(2)).free_techs_pending, 3);
    assert_eq!(next.player(PlayerId(3)).free_techs_pending, 0);
    assert_eq!(next.player(A).free_techs_pending, 0);
    assert_eq!(next.player(B).free_techs_from, Some(A));
    assert!(next.player(A).faction_goal_done);
    let (receivers, techs_each) = events
        .iter()
        .find_map(|e| match e {
            Event::SignalBroadcast {
                from,
                receivers,
                techs_each,
            } if *from == A => Some((receivers.clone(), *techs_each)),
            _ => None,
        })
        .expect("broadcast event");
    assert_eq!(receivers, vec![B, PlayerId(2)]);
    assert_eq!(techs_each, 3);
    // Permanent, and a second broadcast is refused.
    assert!(
        validate_orders(&next, A, &[act(Action::Broadcast)])[0]
            .message
            .contains("already")
    );
}

#[test]
fn broadcast_needs_a_rival_and_the_athens() {
    let mut s = game(&[0, 0]);
    s.player_mut(A).faction = Faction::Athens;
    city(&mut s, 0, hex(1, 1), 3);
    crate::missions::fixture::begin_great_deed(&mut s, A);
    let errs = validate_orders(&s, A, &[act(Action::Broadcast)]);
    assert!(errs[0].message.contains("No rival"), "{}", errs[0].message);
    let mut s = signal_game();
    s.player_mut(A).faction = Faction::Switzerland;
    crate::missions::fixture::begin_great_deed(&mut s, A);
    assert!(
        validate_orders(&s, A, &[act(Action::Broadcast)])[0]
            .message
            .contains("Only Athens")
    );
}

#[test]
fn free_tech_choices_are_limited_to_the_current_era_and_persist_until_spent() {
    let mut s = signal_game();
    s.player_mut(B).free_techs_pending = 3;
    s.player_mut(B).free_techs_from = Some(A);
    s.player_mut(B).techs.insert(TechId::BronzeWorking);
    // No orders for several turns: nothing is auto-picked.
    let mut s2 = s.clone();
    for _ in 0..3 {
        s2 = resolve_turn(&s2, &no_orders()).0;
    }
    assert_eq!(s2.player(B).free_techs_pending, 3);
    let known = s.player(B).techs.clone();
    let open: Vec<TechId> = free_tech_choices(&s, B);
    assert_eq!(
        open,
        vec![
            TechId::Irrigation,
            TechId::Masonry,
            TechId::Currency,
            TechId::Writing,
            TechId::IronWorking,
        ],
        "Sailing still needs Irrigation, but Bronze Working opens Iron Working"
    );
    let (first, follow) = (open[0], open[1]);
    let choose =
        |techs: Vec<TechId>| validate_orders(&s, B, &[act(Action::ChooseFreeTechs { techs })]);
    // A technology with unmet prerequisites is refused; two researchable techs are fine, in any order.
    assert!(
        choose(vec![TechId::Mathematics])[0]
            .message
            .contains("requires Writing, Iron Working")
    );
    assert!(
        choose(vec![TechId::Irrigation, TechId::Sailing])[0]
            .message
            .contains("requires Irrigation")
    );
    assert!(choose(vec![first, follow]).is_empty());
    assert!(choose(vec![follow, first]).is_empty());
    assert!(choose(vec![]).len() == 1);
    assert!(
        choose(vec![first, first])[0]
            .message
            .contains("more than once")
    );
    // A technology the empire already knows.
    let known_tech = *known.iter().next().expect("a known technology");
    assert!(choose(vec![known_tech])[0].message.contains("already"));
    // More than the three pending.
    let four: Vec<TechId> = open.iter().copied().cycle().take(4).collect();
    assert!(!choose(four).is_empty());
    // Spending two keeps one pending.
    let (next, events) = resolve_turn(
        &s,
        &orders(
            1,
            vec![act(Action::ChooseFreeTechs {
                techs: vec![first, follow],
            })],
        ),
    );
    assert!(next.player(B).techs.contains(&first) && next.player(B).techs.contains(&follow));
    assert!(free_tech_choices(&next, B).contains(&TechId::Sailing));
    assert_eq!(next.player(B).free_techs_pending, 1);
    assert_eq!(next.player(B).free_techs_from, Some(A));
    assert!(events.iter().any(|e| matches!(e, Event::FreeTechsChosen { player, from: Some(f), techs } if *player == B && *f == A && techs == &vec![first, follow])));
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, Event::TechResearched { player, .. } if *player == B))
            .count(),
        2
    );
    // Without a pending grant the choice is refused.
    assert!(
        validate_orders(
            &next,
            A,
            &[act(Action::ChooseFreeTechs { techs: vec![first] })]
        )[0]
        .message
        .contains("no free technologies")
    );
}

#[test]
fn a_free_pick_that_finishes_the_era_enters_the_next_one_and_stops_there() {
    let mut s = signal_game();
    crate::rules::test_support::know_eras_before(&mut s, B, 1);
    s.player_mut(B).techs.extend([
        TechId::Mathematics,
        TechId::Engineering,
        TechId::IronWorking,
        TechId::Horsemanship,
        TechId::CodeOfLaws,
    ]);
    s.player_mut(B).free_techs_pending = 3;
    s.player_mut(B).free_techs_from = Some(A);
    assert_eq!(
        free_tech_choices(&s, B),
        vec![TechId::Philosophy, TechId::Feudalism, TechId::Machinery]
    );
    let choose = |s: &GameState, techs: Vec<TechId>| {
        validate_orders(s, B, &[act(Action::ChooseFreeTechs { techs })])
    };
    // A technology whose prerequisite (Philosophy) is not yet known at choosing time cannot ride along.
    assert!(
        choose(&s, vec![TechId::Philosophy, TechId::Education])[0]
            .message
            .contains("requires Philosophy")
    );
    let (next, events) = resolve_turn(
        &s,
        &orders(
            1,
            vec![act(Action::ChooseFreeTechs {
                techs: vec![TechId::Philosophy],
            })],
        ),
    );
    assert_eq!(next.era_of(B), 2);
    assert_eq!(next.era_firsts.get(&2), Some(&B));
    assert!(events.contains(&Event::EraEntered {
        player: B,
        era: 3,
        first: true
    }));
    assert_eq!(
        next.player(B).free_techs_pending,
        2,
        "the rest wait for the new era"
    );
    assert_eq!(
        free_tech_choices(&next, B),
        vec![TechId::Feudalism, TechId::Machinery, TechId::Education,]
    );
    assert!(choose(&next, vec![TechId::Feudalism, TechId::Machinery]).is_empty());
}

#[test]
fn a_broadcast_carries_three_picks_into_the_next_era() {
    let mut s = signal_game();
    crate::rules::test_support::know_eras_before(&mut s, B, 1);
    s.player_mut(B).techs.extend([
        TechId::Mathematics,
        TechId::Engineering,
        TechId::IronWorking,
        TechId::Horsemanship,
    ]);
    let (next, _) = resolve_turn(&s, &orders(0, vec![act(Action::Broadcast)]));
    assert_eq!(
        next.player(B).free_techs_pending,
        3,
        "the third pick remains available in the Medieval era"
    );
    assert_eq!(next.player(PlayerId(2)).free_techs_pending, 3);
    let (after_classical, _) = resolve_turn(
        &next,
        &orders(
            1,
            vec![act(Action::ChooseFreeTechs {
                techs: vec![TechId::CodeOfLaws, TechId::Philosophy],
            })],
        ),
    );
    assert_eq!(after_classical.player(B).free_techs_pending, 1);
    assert_eq!(after_classical.era_of(B), 2);
    assert!(free_tech_choices(&after_classical, B).contains(&TechId::Feudalism));
}

#[test]
fn the_view_shows_the_broadcast_and_the_prompt() {
    let s = signal_game();
    let v = view(&s, A);
    let b = v.broadcast.expect("broadcast view");
    assert!(b.blocker.is_none());
    assert_eq!(b.receivers, vec![B, PlayerId(2), PlayerId(3)]);
    assert!(v.free_techs.is_none());
    let (next, _) = resolve_turn(&s, &orders(0, vec![act(Action::Broadcast)]));
    assert!(view(&next, A).broadcast.is_none());
    let prompt = view(&next, B).free_techs.expect("prompt");
    assert_eq!((prompt.pending, prompt.from), (3, Some(A)));
    assert!(!prompt.choices.is_empty());
}

// ---------- Sparta: Honour the Fallen ----------

/// An Sparta empire with an Agoge city and a second city without one, plus a rival.
fn sparta_game() -> (GameState, CityId, CityId) {
    let mut s = game(&[0, 1]);
    s.player_mut(A).faction = Faction::Sparta;
    let agoge = city(&mut s, 0, hex(2, 2), 3);
    s.cities
        .get_mut(&agoge)
        .unwrap()
        .buildings
        .insert(BuildingKind::Agoge);
    let plain = city(&mut s, 0, hex(8, 2), 3);
    city(&mut s, 1, hex(10, 8), 3);
    crate::missions::fixture::begin_great_deed(&mut s, A);
    (s, agoge, plain)
}

/// A soldier of the given promotion level (Sparta ladder) standing at `at`.
fn veteran(s: &mut GameState, at: Hex, level: u8) -> UnitId {
    let id = unit(s, 0, UnitKind::Spearman, at);
    let xp = if level == 0 {
        0
    } else {
        crate::rules::promotion::threshold_for(Faction::Sparta, level).unwrap()
    };
    s.units.get_mut(&id).unwrap().xp = xp;
    id
}

fn retire(unit: UnitId) -> Order {
    act(Action::RetireVeteran { unit })
}

/// Retiring takes a unit off the map before combat, which a disbanded unit stays for.
#[test]
fn a_veteran_ordered_to_disband_cannot_also_retire() {
    let (mut s, agoge, _) = sparta_game();
    let at = s.cities[&agoge].pos;
    let vet = veteran(&mut s, at, RETIRE_LEVEL);
    assert!(validate_orders(&s, A, &[retire(vet)]).is_empty());
    let disband = Order::DisbandUnit { unit: vet };
    for list in [
        vec![retire(vet), disband.clone()],
        vec![disband, retire(vet)],
    ] {
        let refused = list.iter().position(|o| *o == retire(vet)).unwrap();
        let errs = validate_orders(&s, A, &list);
        assert_eq!(errs.iter().map(|e| e.index).collect::<Vec<_>>(), [refused]);
        let (next, events) = resolve_turn(&s, &orders(0, list));
        assert_eq!(next.player(A).veterans_retired, 0);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::UnitDisbanded { unit, .. } if *unit == vet))
        );
    }
}

#[test]
fn retiring_needs_a_veteran_of_the_retire_level_standing_in_an_agoge_city() {
    let (mut s, agoge, plain) = sparta_game();
    let (agoge_pos, plain_pos) = (s.cities[&agoge].pos, s.cities[&plain].pos);
    let ok = veteran(&mut s, agoge_pos, RETIRE_LEVEL);
    let top = veteran(&mut s, agoge_pos, RETIRE_LEVEL + 2);
    let green = veteran(&mut s, agoge_pos, RETIRE_LEVEL - 1);
    let wrong_city = veteran(&mut s, plain_pos, RETIRE_LEVEL);
    let in_field = veteran(&mut s, hex(5, 5), RETIRE_LEVEL + 1);
    let scout = unit(&mut s, 0, UnitKind::Scout, agoge_pos);
    assert!(retire_blocker(&s, A, ok).is_none());
    assert!(retire_blocker(&s, A, top).is_none());
    assert!(
        retire_blocker(&s, A, green)
            .unwrap()
            .contains(&format!("promotion level {RETIRE_LEVEL}"))
    );
    assert!(
        retire_blocker(&s, A, wrong_city)
            .unwrap()
            .contains("no Agoge")
    );
    assert!(
        retire_blocker(&s, A, in_field)
            .unwrap()
            .contains("your cities with an Agoge")
    );
    assert!(retire_blocker(&s, A, scout).is_some());
    // An Agoge city the army only occupies honours nobody.
    let mut occupied = s.clone();
    occupied.cities.get_mut(&agoge).unwrap().occupied_from = Some(PlayerId(1));
    assert!(retire_blocker(&occupied, A, ok).is_some());
    assert!(view(&occupied, A).retire.unwrap().shrines.is_empty());
    // Another empire's unit, another faction.
    let rival = unit(&mut s, 1, UnitKind::Spearman, hex(10, 8));
    assert!(retire_blocker(&s, A, rival).unwrap().contains("not yours"));
    let mut other = s.clone();
    other.player_mut(A).faction = Faction::Celts;
    crate::missions::fixture::begin_great_deed(&mut other, A);
    assert!(
        retire_blocker(&other, A, ok)
            .unwrap()
            .contains("Only Sparta")
    );
    // The same unit twice in one turn is flagged; two units are two orders.
    let errs = validate_orders(&s, A, &[retire(ok), retire(ok), retire(top)]);
    assert_eq!(errs.len(), 1);
    assert_eq!(errs[0].index, 1);
}

#[test]
fn three_retirements_complete_the_goal_for_good() {
    let (mut s, agoge, _) = sparta_game();
    let at = s.cities[&agoge].pos;
    let vets: Vec<_> = (0..4).map(|i| veteran(&mut s, at, 4 + (i % 2))).collect();
    let healthy = veteran(&mut s, at, 0);
    s.units.get_mut(&vets[0]).unwrap().hp = 40;
    // Two retire: progress, the units are gone, nothing heals the survivors.
    let (s2, events) = resolve_turn(&s, &orders(0, vec![retire(vets[0]), retire(vets[1])]));
    assert!(!s2.units.contains_key(&vets[0]) && !s2.units.contains_key(&vets[1]));
    assert!(s2.units.contains_key(&vets[2]) && s2.units.contains_key(&healthy));
    assert_eq!(s2.player(A).veterans_retired, 2);
    assert!(!s2.player(A).faction_goal_done);
    let retired: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            Event::VeteranRetired {
                player,
                unit,
                city,
                retired,
                of,
                ..
            } if *player == A => Some((*unit, *city, *retired, *of)),
            _ => None,
        })
        .collect();
    assert_eq!(
        retired,
        vec![(vets[0], agoge, 1, 3), (vets[1], agoge, 2, 3)]
    );
    let g = goals::view(&s2, A).expect("progress");
    assert_eq!((g.value, g.target, g.done), (2, 3, false));
    assert_eq!(g.label, "2 of 3 veterans retired");
    // The third completes it, permanently.
    let (s3, _) = resolve_turn(&s2, &orders(0, vec![retire(vets[2])]));
    assert_eq!(s3.player(A).veterans_retired, 3);
    assert!(s3.player(A).faction_goal_done);
    assert!(
        goals::view(&s3, A).is_none(),
        "a permanent goal has no meter once done"
    );
    // Nothing more to retire, and it stays done as the turns pass.
    assert!(
        retire_blocker(&s3, A, vets[3])
            .unwrap()
            .contains("already complete")
    );
    let (s4, _) = resolve_turn(&s3, &no_orders());
    assert!(s4.player(A).faction_goal_done);
}

#[test]
fn retirements_past_what_completes_the_goal_are_refused() {
    let (mut s, agoge, _) = sparta_game();
    let at = s.cities[&agoge].pos;
    let vets: Vec<_> = (0..4).map(|_| veteran(&mut s, at, 4)).collect();
    let orders_list: Vec<_> = vets.iter().map(|u| retire(*u)).collect();
    let errs = validate_orders(&s, A, &orders_list);
    assert_eq!(errs.len(), 1);
    assert_eq!(errs[0].index, 3);
    // Earlier retirements count toward the limit.
    s.player_mut(A).veterans_retired = 2;
    let errs = validate_orders(&s, A, &orders_list);
    assert_eq!(
        errs.iter().map(|e| e.index).collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
}

#[test]
fn a_retiring_veteran_with_other_orders_leaves_cleanly() {
    let (mut s, agoge, _) = sparta_game();
    let at = s.cities[&agoge].pos;
    let a = veteran(&mut s, at, 4);
    let b = veteran(&mut s, at, 4);
    let os = vec![
        Order::MoveUnit {
            unit: a,
            to: hex(5, 5),
        },
        retire(a),
        Order::SkipUnit { unit: b },
        retire(b),
    ];
    let (s2, _) = resolve_turn(&s, &orders(0, os));
    assert!(!s2.units.contains_key(&a) && !s2.units.contains_key(&b));
    assert_eq!(s2.player(A).veterans_retired, 2);
}

#[test]
fn the_view_lists_agoges_and_veterans_with_why_not() {
    let (mut s, agoge, plain) = sparta_game();
    let (agoge_pos, plain_pos) = (s.cities[&agoge].pos, s.cities[&plain].pos);
    let ready = veteran(&mut s, agoge_pos, RETIRE_LEVEL);
    let away = veteran(&mut s, plain_pos, RETIRE_LEVEL + 1);
    let _green = veteran(&mut s, agoge_pos, RETIRE_LEVEL - 1);
    let r = view(&s, A).retire.expect("retire view");
    assert_eq!((r.retired, r.target, r.level), (0, 3, RETIRE_LEVEL));
    assert_eq!(r.shrines, vec![agoge]);
    assert_eq!(
        r.veterans
            .iter()
            .map(|v| (v.unit, v.blocker.is_none()))
            .collect::<Vec<_>>(),
        vec![(ready, true), (away, false)]
    );
    assert!(view(&s, B).retire.is_none());
    let mut done = s.clone();
    done.player_mut(A).faction_goal_done = true;
    assert!(view(&done, A).retire.is_none());
}
