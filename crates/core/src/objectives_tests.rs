use super::*;
use crate::experiments::RuleExperiments;
use crate::rules::cities::tests::{P0, P1, P2, at, found, test_game, two_players};
use crate::rules::test_support::know_eras_before;
use crate::{Event, TechId, economy};

fn setup(seed: u64) -> crate::state::GameSetup {
    let mut s = two_players().setup;
    s.seed = seed;
    s
}

fn run(state: &mut GameState) -> Vec<Event> {
    let mut ev = Vec::new();
    scoring::update(state, &mut ev);
    ev
}

/// A World Age setup whose era-`era` draw satisfies `want`.
fn age_setup(era: u8, want: impl Fn(&[Objective]) -> bool) -> crate::state::GameSetup {
    (1..400)
        .map(setup)
        .find(|s| want(&era_objectives(s, era)))
        .expect("some seed draws it")
}

/// A setup whose draws satisfy `want` (seeds 1..400).
fn setup_where(want: impl Fn(&crate::state::GameSetup) -> bool) -> crate::state::GameSetup {
    (1..400)
        .map(setup)
        .find(|s| want(s))
        .expect("some seed draws it")
}

fn age_game(setup: crate::state::GameSetup) -> GameState {
    let mut s = two_players();
    s.setup = setup;
    s
}

fn player_view_eras(s: &GameState, p: PlayerId) -> Vec<u8> {
    crate::player_view(s, p)
        .eras
        .iter()
        .map(|e| e.era)
        .collect()
}

#[test]
fn every_age_draws_one_card_from_the_same_seven_kinds() {
    let mut s = setup(71);
    for era in 2..=data::era_count() {
        let pool = age_pool(era);
        assert_eq!(pool.len(), 7);
        assert_eq!(pool.iter().filter(|o| o.family() == Family::Pay).count(), 5);
        assert_eq!(
            pool.iter().filter(|o| o.family() == Family::Fight).count(),
            2
        );
        for seed in 1..60 {
            s.seed = seed;
            let cards = era_objectives(&s, era);
            assert_eq!(cards.len(), 1);
            assert_eq!(cards, era_objectives(&s, era), "same seed, same draw");
            assert!(scaled_pool(&s, era).contains(&cards[0]));
        }
    }
    assert!(era_objectives(&s, 1).is_empty());
    assert!(age_pool(1).is_empty());
    assert!(age_pool(data::era_count() + 1).is_empty());
}

/// Seven kinds over eight Ages: the first seven Ages show seven different kinds, and the last
/// Age never repeats the kind of the Age before it.
#[test]
fn only_the_last_age_repeats_a_kind_and_never_the_previous_one() {
    assert_eq!(data::era_count(), 9);
    for seed in 0..500 {
        let s = setup(seed);
        let mut drawn: Vec<Objective> = Vec::new();
        for era in 2..=data::era_count() {
            let card = card_of(&s, era).expect("one card an Age");
            if era < data::era_count() {
                assert!(!drawn.contains(&card), "seed {seed}: {card:?} twice");
            } else {
                assert_ne!(
                    drawn.last(),
                    Some(&card),
                    "seed {seed}: {card:?} two Ages running"
                );
            }
            drawn.push(card);
        }
        assert_eq!(drawn.len(), 8);
        assert_eq!(age_pool(2).len(), 7);
    }
}

#[test]
fn the_first_empire_to_enter_an_era_opens_it_for_everyone_and_future_ages_stay_hidden() {
    let mut s = age_game(age_setup(2, |_| true));
    run(&mut s);
    assert!(player_view_eras(&s, P0).is_empty());
    assert!(player_view_eras(&s, P1).is_empty());
    know_eras_before(&mut s, P0, 1);
    run(&mut s);
    // P1 is still in the Ancient era but sees and holds the Classical Age.
    assert_eq!(crate::eras::era_of(&s, P1), 0);
    assert!(s.player(P1).eras.contains_key(&2));
    assert_eq!(s.player(P1).eras[&2].entered, s.turn);
    assert_eq!(player_view_eras(&s, P1), vec![2]);
    assert_eq!(player_view_eras(&s, P0), vec![2]);
    let laggard = crate::player_view(&s, P1);
    assert!(
        laggard
            .objective_progress
            .iter()
            .all(|p| p.era == 2 && p.entered)
    );
    assert_eq!(laggard.objective_progress.len(), 1);
    // Nothing of the Medieval Age, in either view or on the wire.
    let medieval: Vec<String> = era_objectives(&s.setup, 3)
        .iter()
        .map(|o| o.text(3, 3, Default::default()))
        .collect();
    for who in [P0, P1] {
        let json = serde_json::to_string(&crate::player_view(&s, who)).unwrap();
        for text in &medieval {
            assert!(!json.contains(text.as_str()), "{text} leaked to {who:?}");
        }
    }
    know_eras_before(&mut s, P0, 2);
    run(&mut s);
    assert_eq!(player_view_eras(&s, P1), vec![2, 3]);
}

#[test]
fn an_age_begins_once_when_the_first_empire_enters_its_era() {
    let last = TechId::Writing;
    let enter = |s: &mut GameState, p: PlayerId| {
        know_eras_before(s, p, 1);
        s.player_mut(p).techs.remove(&last);
        let mut ev = Vec::new();
        crate::eras::learn(s, p, last, &mut ev);
        scoring::update(s, &mut ev);
        ev
    };
    let began = |ev: &[Event]| -> Vec<Event> {
        ev.iter()
            .filter(|e| matches!(e, Event::AgeBegan { .. }))
            .cloned()
            .collect()
    };
    let mut s = age_game(age_setup(2, |_| true));
    assert!(began(&run(&mut s)).is_empty());
    let ev = enter(&mut s, P0);
    assert_eq!(began(&ev), [Event::AgeBegan { era: 2, first: P0 }]);
    // Once only: a later turn and a second empire entering the same era add nothing.
    assert!(began(&run(&mut s)).is_empty());
    assert!(began(&enter(&mut s, P1)).is_empty());
    // The next era is a new Age.
    know_eras_before(&mut s, P0, 2);
    s.player_mut(P0).techs.remove(&TechId::Mathematics);
    let mut ev = Vec::new();
    crate::eras::learn(&mut s, P0, TechId::Mathematics, &mut ev);
    scoring::update(&mut s, &mut ev);
    assert_eq!(began(&ev), [Event::AgeBegan { era: 3, first: P0 }]);
}

#[test]
fn captures_count_from_when_the_age_began() {
    let mut s = age_game(age_setup(2, |c| c.contains(&Objective::Breach)));
    // Banked before the reveal: two hard captures and two walled captures.
    found(&mut s, P1, at(3, 3));
    let f = &mut s.player_mut(P1).fight;
    f.humbled = 2;
    f.walled = 2;
    know_eras_before(&mut s, P0, 1);
    run(&mut s);
    for card in [Objective::HumbleTheMighty, Objective::Breach] {
        assert_eq!(captures(&s, P1, 2, card), 0, "{}", card.name());
    }
    assert_eq!(progress(&s, P1, 2), (0, 1));
    s.player_mut(P1).fight.walled += 1;
    assert_eq!(captures(&s, P1, 2, Objective::Breach), 1);
    assert_eq!(progress(&s, P1, 2), (1, 1));
    // An Age that has not begun counts nothing.
    assert_eq!(progress(&s, P1, 3), (0, 0));
}

/// A card never expires: a capture hundreds of turns after the reveal still scores it.
#[test]
fn cards_do_not_expire() {
    let mut s = age_game(age_setup(2, fight_card));
    know_eras_before(&mut s, P0, 1);
    run(&mut s);
    s.turn += 400;
    win_fights(&mut s, P0);
    run(&mut s);
    assert!(s.player(P0).eras[&2].scored.is_some());
}

/// The freeze names itself on a refused purchase (not "is resisting occupation").
#[test]
fn an_occupied_city_refuses_with_the_occupied_text() {
    let mut s = two_players();
    let city = found(&mut s, P0, at(3, 3));
    s.cities.get_mut(&city).unwrap().occupied_from = Some(P1);
    s.player_mut(P0).gold = 10_000;
    let item = ProductionItem::Unit {
        unit: crate::types::UnitKind::Spearman,
    };
    let reason = economy::buy_blocker(&s, &s.cities[&city], item).expect("refused");
    assert!(reason.starts_with("Occupied: "), "{reason}");
    assert!(
        reason.contains("builds and buys nothing until Peace"),
        "{reason}"
    );
}

#[test]
fn humble_the_mighty_and_breach_skip_capitals_and_wonder_cities() {
    let mut s = age_game(age_setup(2, |_| true));
    give_era_points(&mut s, P1, 4);
    let capital = found(&mut s, P1, at(10, 10));
    let walled = found(&mut s, P1, at(15, 10));
    let plain = found(&mut s, P1, at(10, 15));
    let wonder = found(&mut s, P1, at(15, 15));
    for city in [walled, capital, wonder] {
        s.cities
            .get_mut(&city)
            .unwrap()
            .buildings
            .insert(BuildingKind::Walls);
    }
    s.cities
        .get_mut(&wonder)
        .unwrap()
        .buildings
        .insert(BuildingKind::MaribDam);
    know_eras_before(&mut s, P0, 1);
    run(&mut s);
    let take = |s: &mut GameState, city: CityId| {
        let vp = CaptureVpSnapshot::new(s);
        let mut events = Vec::new();
        crate::rules::battle::capture_city(s, city, P0, &mut events);
        record_fights(s, &events, &vp);
    };
    take(&mut s, capital);
    take(&mut s, wonder);
    let f = s.player(P0).fight;
    assert_eq!(
        (f.humbled, f.walled),
        (0, 0),
        "capital and wonder city never count"
    );
    take(&mut s, walled);
    let f = s.player(P0).fight;
    assert_eq!((f.humbled, f.walled), (1, 1));
    take(&mut s, plain);
    let f = s.player(P0).fight;
    assert_eq!((f.humbled, f.walled), (2, 1));
}

fn standings(vp: &[(u8, u32)]) -> BTreeMap<TeamId, u32> {
    vp.iter().map(|(t, v)| (TeamId(*t), *v)).collect()
}

/// Rules 53: the sole VP leader scores Humble the mighty from the rival with
/// the most VP, and from nobody else.
#[test]
fn a_sole_leader_humbles_only_the_top_rival() {
    let vp = standings(&[(0, 5), (1, 3), (2, 2)]);
    let t = TeamId;
    assert!(
        humbles(&vp, t(1), t(0)),
        "the runner-up counts for the leader"
    );
    assert!(
        !humbles(&vp, t(2), t(0)),
        "a rival below the runner-up does not"
    );
    let tied = standings(&[(0, 6), (1, 4), (2, 4)]);
    assert!(
        humbles(&tied, t(1), t(0)) && humbles(&tied, t(2), t(0)),
        "tied runners-up both count"
    );
}

#[test]
fn teams_tied_for_the_lead_humble_each_other() {
    let vp = standings(&[(0, 5), (1, 5), (2, 2)]);
    let t = TeamId;
    assert!(humbles(&vp, t(1), t(0)));
    assert!(humbles(&vp, t(0), t(1)));
    assert!(
        !humbles(&vp, t(2), t(0)),
        "a trailing team is not the top rival"
    );
    assert!(!humbles(&vp, t(0), t(0)), "never your own team");
}

#[test]
fn a_trailing_team_still_needs_a_victim_strictly_ahead() {
    let vp = standings(&[(0, 5), (1, 3), (2, 3), (3, 1)]);
    let t = TeamId;
    assert!(
        humbles(&vp, t(0), t(1)),
        "the leader is ahead of the runner-up"
    );
    assert!(
        !humbles(&vp, t(2), t(1)),
        "a tie below the leader is not ahead"
    );
    assert!(!humbles(&vp, t(3), t(1)), "a team behind never counts");
    assert!(humbles(&vp, t(1), t(3)) && humbles(&vp, t(0), t(3)));
    assert!(
        !humbles(&vp, t(9), t(0)),
        "a team that was not alive at the turn start"
    );
}

/// Through the turn's capture accounting: the leader scores from the top rival's plain city only;
/// a capital or wonder city of the top rival still never counts.
#[test]
fn a_leader_humbles_the_top_rivals_plain_city_but_never_its_capital_or_wonder_city() {
    let mut s = test_game(&[
        (Faction::Athens, 0),
        (Faction::Athens, 1),
        (Faction::Athens, 2),
    ]);
    let capital = found(&mut s, P1, at(10, 10));
    let wonder = found(&mut s, P1, at(15, 10));
    let plain = found(&mut s, P1, at(10, 15));
    found(&mut s, P2, at(3, 3));
    let low = found(&mut s, P2, at(15, 15));
    s.cities
        .get_mut(&wonder)
        .unwrap()
        .buildings
        .insert(BuildingKind::MaribDam);
    give_era_points(&mut s, P0, 4);
    give_era_points(&mut s, P1, 3);
    give_era_points(&mut s, P2, 1);
    let vp = CaptureVpSnapshot::new(&s);
    let mut events = Vec::new();
    for city in [capital, wonder, low] {
        crate::rules::battle::capture_city(&mut s, city, P0, &mut events);
    }
    record_fights(&mut s, &events, &vp);
    assert_eq!(
        s.player(P0).fight.humbled,
        0,
        "capital, wonder city and a rival below the top rival never count"
    );
    let vp = CaptureVpSnapshot::new(&s);
    let mut events = Vec::new();
    crate::rules::battle::capture_city(&mut s, plain, P0, &mut events);
    record_fights(&mut s, &events, &vp);
    assert_eq!(
        s.player(P0).fight.humbled,
        1,
        "the top rival's plain city counts"
    );
}

#[test]
fn a_celtic_sack_of_a_walled_city_counts_as_a_breach() {
    let mut s = age_game(age_setup(2, |_| true));
    s.player_mut(P0).faction = Faction::Celts;
    found(&mut s, P1, at(10, 15));
    let target = found(&mut s, P1, at(10, 10));
    s.cities
        .get_mut(&target)
        .unwrap()
        .buildings
        .insert(BuildingKind::Walls);
    know_eras_before(&mut s, P0, 1);
    run(&mut s);
    let vp = CaptureVpSnapshot::new(&s);
    let mut events = Vec::new();
    crate::rules::battle::capture_city(&mut s, target, P0, &mut events);
    assert!(events.iter().any(|e| matches!(
        e,
        Event::CityRazed {
            walled: true,
            ordered: false,
            ..
        }
    )));
    record_fights(&mut s, &events, &vp);
    assert_eq!(s.player(P0).fight.walled, 1);
}

#[test]
fn deck_vp_hold_needs_no_city_capture() {
    let mut s = two_players();
    s.setup.rule_experiments.vp_target = Some(1);
    s.player_mut(P0).faction_goal_done = true;
    assert!(scoring::team_vp(&s, s.team_of(P0)) >= 1);
    run(&mut s);
    assert_eq!(s.vp_holds.get(&s.team_of(P0)), Some(&1));
}

#[test]
fn every_age_card_is_seed_deterministic_and_varies_by_seed() {
    assert!(era_objectives(&setup(7), 1).is_empty());
    assert!(era_objectives(&setup(7), data::era_count() + 1).is_empty());
    for era in 2..=data::era_count() {
        assert_eq!(
            era_objectives(&setup(7), era),
            era_objectives(&setup(7), era)
        );
    }
    // Different seeds must be able to draw different cards somewhere.
    let varied = (0..40u64).any(|seed| {
        (2..=data::era_count())
            .any(|era| era_objectives(&setup(seed), era) != era_objectives(&setup(7), era))
    });
    assert!(varied);
}

#[test]
fn rule_flags_parse_and_default_serialization_is_unchanged() {
    let mut r = RuleExperiments::default();
    assert!(r.is_default());
    r.apply("vp-target=8").unwrap();
    r.apply("decadence-slope=25").unwrap();
    assert_eq!(r.solo_vp_target(), 8);
    let back: RuleExperiments = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
    assert_eq!(back, r);
    assert_eq!(
        serde_json::to_string(&RuleExperiments::default()).unwrap(),
        r#"{"frontier_cities":false,"market_plunder":false,"wall_masonry":false}"#
    );
}

#[test]
fn great_works_score_directly() {
    let mut s = two_players();
    for i in 0..5 {
        found(&mut s, P0, at(1 + 4 * (i % 4), 1 + 5 * (i / 4)));
    }
    for c in s.cities.values_mut() {
        c.population = 8;
    }
    run(&mut s);
    // A built Great Work pays its holder directly.
    let city = s.cities_of(P0).next().unwrap().id;
    let ProductionItem::Wonder { tile, .. } =
        crate::landmarks::candidates(&s, &s.cities[&city], BuildingKind::GreatLibrary)[0]
    else {
        unreachable!()
    };
    crate::landmarks::complete(&mut s, city, BuildingKind::GreatLibrary, tile);
    s.cities
        .get_mut(&city)
        .unwrap()
        .buildings
        .insert(BuildingKind::GreatLibrary);
    s.player_mut(P0).great_work_completed = Some(BuildingKind::GreatLibrary);
    run(&mut s);
    assert_eq!(s.player(P0).great_work_holder, Some(P0));
    assert!(crate::scoring::vp(&s, P0).contains(&(
        VpSource::GreatWork { of: P0 },
        crate::scoring::GREAT_WORK_VP
    )));
}

#[test]
fn an_age_is_scored_once_by_its_capture_and_stays_open_otherwise() {
    let mut s = age_game(age_setup(2, fight_card));
    // Not entered yet: nothing is recorded.
    run(&mut s);
    assert_eq!(s.player(P0).eras.len(), 0);
    let last = TechId::Writing;
    s.player_mut(P0)
        .techs
        .extend(crate::eras::era_techs(0).filter(|t| *t != last));
    run(&mut s);
    assert_eq!(
        s.player(P0).eras.len(),
        0,
        "four of five Ancient techs is still era 1"
    );
    let mut ev = Vec::new();
    crate::eras::learn(&mut s, P0, last, &mut ev);
    scoring::update(&mut s, &mut ev);
    assert!(ev.contains(&Event::EraEntered {
        player: P0,
        era: 2,
        first: true
    }));
    assert!(
        !ev.iter()
            .any(|e| matches!(e, Event::EraObjectiveScored { .. })),
        "nothing scores by entering an Age"
    );
    win_fights(&mut s, P0);
    let ev = run(&mut s);
    assert!(ev.iter().any(|e| matches!(
        e,
        Event::EraObjectiveScored { player, era: 2, slot: 0, vp: 1, how, .. }
            if *player == P0 && how.starts_with("Captured a city")
    )));
    assert!(scoring::vp(&s, P0).contains(&(VpSource::EraObjective { era: 2 }, 1)),);
    // Only once.
    let ev = run(&mut s);
    assert!(
        !ev.iter()
            .any(|e| matches!(e, Event::EraObjectiveScored { .. }))
    );
    // The other empire captured nothing: the Age stays open for it.
    assert!(s.player(P1).eras[&2].scored.is_none());
}

/// Pile up enough fights to meet any fight card.
fn win_fights(s: &mut GameState, p: PlayerId) {
    let f = &mut s.player_mut(p).fight;
    f.humbled += 100;
    f.walled += 100;
    f.promotions += 100;
}

fn fight_card(cards: &[Objective]) -> bool {
    cards[0].family() == Family::Fight
}

#[test]
fn one_event_scores_one_age_and_fight_progress_survives_another_score() {
    let mut s = age_game(setup_where(|s| {
        fight_card(&era_objectives(s, 2)) && fight_card(&era_objectives(s, 3))
    }));
    // Entering eras 2 and 3 on the same turn.
    know_eras_before(&mut s, P0, 2);
    run(&mut s);
    assert_eq!(s.player(P0).eras.len(), 2);
    win_fights(&mut s, P0);
    let ev = run(&mut s);
    let scored: Vec<u8> = ev
        .iter()
        .filter_map(|e| match e {
            Event::EraObjectiveScored { player, era, .. } if *player == P0 => Some(*era),
            _ => None,
        })
        .collect();
    assert_eq!(scored, vec![2], "R2: one era a turn, the oldest first");
    assert!(s.player(P0).eras[&3].scored.is_none());
    // The same deeds still count for era 3; R2 awards it on the next turn.
    let (current, target) = progress(&s, P0, 3);
    assert!(current >= target && target > 0);
    let ev = run(&mut s);
    assert!(
        ev.iter().any(
            |e| matches!(e, Event::EraObjectiveScored { player, era: 3, .. } if *player == P0)
        )
    );
}

/// Give `player` exactly `points` VP of scored Age cards (1 VP Ages first, then 2 VP Ages).
fn give_era_points(state: &mut GameState, player: PlayerId, points: u8) {
    let twos = points.saturating_sub(4).div_ceil(2);
    let ones = points - 2 * twos;
    let eras = (2..2 + ones).chain(TWO_VP_FROM_ERA..TWO_VP_FROM_ERA + twos);
    for era in eras {
        state.player_mut(player).eras.insert(
            era,
            EraRecord {
                scored: Some(EraScore { turn: 1, slot: 0 }),
                ..Default::default()
            },
        );
    }
}

/// A capital capture that levels the score in the same turn still leaves the victim ahead for the
/// turn's other captures: every capture is judged on the turn-start VP.
#[test]
fn a_five_four_capital_capture_keeps_its_pre_resolution_credit() {
    let mut s = two_players();
    let capital = found(&mut s, P1, at(10, 10));
    let plain = found(&mut s, P1, at(15, 10));
    give_era_points(&mut s, P0, 4);
    give_era_points(&mut s, P1, 5);
    let vp = CaptureVpSnapshot::new(&s);
    let mut events = Vec::new();
    crate::rules::battle::capture_city(&mut s, capital, P0, &mut events);
    assert_eq!(
        (
            scoring::team_vp(&s, s.team_of(P0)),
            scoring::team_vp(&s, s.team_of(P1))
        ),
        (5, 5)
    );
    crate::rules::battle::capture_city(&mut s, plain, P0, &mut events);
    record_fights(&mut s, &events, &vp);
    assert_eq!(
        s.player(P0).fight.humbled,
        1,
        "the capital never counts; the plain city does, against the turn-start lead"
    );
}

#[test]
fn a_wonder_transfer_keeps_the_victims_pre_resolution_lead() {
    let mut s = two_players();
    found(&mut s, P1, at(5, 15));
    let city = found(&mut s, P1, at(10, 10));
    let plain = found(&mut s, P1, at(15, 10));
    give_era_points(&mut s, P0, 4);
    give_era_points(&mut s, P1, 4);
    s.player_mut(P1).great_work_completed = Some(BuildingKind::GreatLibrary);
    let site = s
        .map
        .tiles
        .iter_mut()
        .find(|t| t.city == Some(city))
        .unwrap();
    site.landmark = Some(crate::landmarks::Landmark {
        building: BuildingKind::GreatLibrary,
        city,
        of: P1,
    });
    s.cities
        .get_mut(&city)
        .unwrap()
        .buildings
        .insert(BuildingKind::GreatLibrary);
    assert_eq!(scoring::team_vp(&s, s.team_of(P1)), 5);
    let vp = CaptureVpSnapshot::new(&s);
    let mut events = Vec::new();
    crate::rules::battle::capture_city(&mut s, city, P0, &mut events);
    assert!(scoring::team_vp(&s, s.team_of(P0)) >= scoring::team_vp(&s, s.team_of(P1)));
    crate::rules::battle::capture_city(&mut s, plain, P0, &mut events);
    record_fights(&mut s, &events, &vp);
    assert_eq!(
        s.player(P0).fight.humbled,
        1,
        "the wonder city never counts"
    );
}

#[test]
fn team_target_is_ten_per_member() {
    let mut s = test_game(&[
        (Faction::Byzantium, 0),
        (Faction::Byzantium, 0),
        (Faction::Byzantium, 1),
    ]);
    let solo = (u32::from(data::era_count()) + 4).min(10);
    assert_eq!(scoring::team_target(&s, TeamId(0)), 2 * solo);
    assert_eq!(scoring::team_target(&s, TeamId(1)), solo);
    s.setup.rule_experiments.vp_target = Some(10);
    assert_eq!(scoring::team_target(&s, TeamId(0)), 20);
    s.setup.rule_experiments.vp_target = Some(8);
    assert_eq!(scoring::team_target(&s, TeamId(0)), 16);
}

#[test]
fn decadence_slope_defaults_to_zero_and_can_be_opted_in() {
    let mut r = RuleExperiments::default();
    assert_eq!(r.decadence_slope(), 0);
    r.apply("decadence-slope=45").unwrap();
    assert_eq!(r.decadence_slope(), 45);
    assert!(r.apply("unknown").is_err());
}

/// Three empires, one city each, with the given Power histories.
fn three_with_power(powers: [i32; 3]) -> GameState {
    let mut s = test_game(&[
        (Faction::Byzantium, 0),
        (Faction::Byzantium, 1),
        (Faction::Byzantium, 2),
    ]);
    let window = usize::from(crate::experiments::POWER_WINDOW_TURNS);
    for (i, power) in powers.iter().enumerate() {
        found(&mut s, PlayerId(i as u8), at(3 + 8 * i as i32, 3));
        s.players[i].power_history = vec![*power; window];
    }
    // Markets and size give each city real Gold, so a share of it rounds to something.
    for c in s.cities.values_mut() {
        c.population = 6;
        c.buildings.insert(BuildingKind::Market);
        c.buildings.insert(BuildingKind::Bank);
    }
    s
}

#[test]
fn power_is_a_trailing_average_and_dead_empires_have_no_lead() {
    let mut s = three_with_power([100, 100, 100]);
    s.players[2].power_history = vec![1; 4]; // being conquered
    let w = usize::from(crate::experiments::POWER_WINDOW_TURNS);
    s.players[0].power_history = [vec![100; w], vec![220; 3]].concat();
    assert_eq!(
        scoring::power(&s, P0),
        (100 * (w as i32 - 3) + 220 * 3) / w as i32
    );
    // Dead empires pay nothing.
    s.players[2].alive = false;
    assert_eq!(scoring::lead_percent(&s, PlayerId(2)), 0);
}

#[test]
fn power_is_recorded_each_turn_and_the_window_is_bounded() {
    let mut s = three_with_power([0, 0, 0]);
    for p in &mut s.players {
        p.power_history.clear();
    }
    let w = usize::from(crate::experiments::POWER_WINDOW_TURNS);
    for _ in 0..w + 3 {
        s = crate::resolve_turn(&s, &Default::default()).0;
    }
    for p in &s.players {
        assert_eq!(p.power_history.len(), w);
        assert!(p.power_history.iter().all(|v| *v > 0));
    }
}

#[test]
fn decadence_is_proportional_to_the_lead() {
    let r = RuleExperiments {
        decadence_slope: Some(45),
        ..Default::default()
    };
    // L * c / 100 with c 45, rounded to the nearest percent: nothing at or below the mean.
    assert_eq!([-50, 0].map(|l| r.decadence_percent(l)), [0, 0]);
    assert_eq!(
        [1, 2, 10, 30, 45, 60, 100, 200, 250].map(|l| r.decadence_percent(l)),
        [0, 1, 5, 14, 20, 27, 45, 90, 113]
    );
    // Twice as far ahead pays twice the rate (to the nearest percent), with no maximum.
    for l in (2..=2_000).step_by(2) {
        let (one, two) = (r.decadence_percent(l), r.decadence_percent(2 * l));
        assert!((two - 2 * one).abs() <= 1, "{l}: {one} {two}");
    }
    assert_eq!(r.decadence_percent(10_000), 4_500);
    // A leader twice as far ahead pays twice the rate.
    assert!((2 * r.decadence_percent(30) - r.decadence_percent(60)).abs() <= 1);
    // The slope is a knob; 0 turns decadence off.
    let steep = RuleExperiments {
        decadence_slope: Some(100),
        ..r
    };
    assert_eq!(steep.decadence_percent(37), 37);
    let none = RuleExperiments {
        decadence_slope: Some(0),
        ..r
    };
    assert_eq!(none.decadence_percent(500), 0);
}

/// The decadence of the three empires after `refresh_decadence` from the given Power histories.
fn decadent(powers: [i32; 3]) -> GameState {
    let mut s = three_with_power(powers);
    s.setup.rule_experiments.decadence_slope = Some(45);
    scoring::refresh_decadence(&mut s);
    s
}

#[test]
fn one_rate_cuts_every_yield_of_every_empire_above_the_mean() {
    let plain = three_with_power([160, 100, 100]);
    let s = decadent([160, 100, 100]);
    // Powers 160, 100, 100: the mean is 120, so P0 leads it by 33% (the median, 100, by 60%).
    assert_eq!(scoring::mean_power(&s), 120);
    assert_eq!(scoring::lead_percent(&s, P0), 33);
    let rate = s.setup.rule_experiments.decadence_percent(33);
    assert!(rate > 0);
    assert_eq!(scoring::decadence_percent(&s, P0), rate);
    assert_eq!(scoring::decadence_percent(&s, P1), 0);
    assert_eq!(scoring::decadence_percent(&s, PlayerId(2)), 0);
    let city = |s: &GameState, p: PlayerId| s.cities_of(p).next().unwrap().clone();
    let (before, after) = (
        economy::city_totals(&plain, &city(&plain, P0)),
        economy::city_totals(&s, &city(&s, P0)),
    );
    let cut = |v: i32| (v * rate + 50) / 100;
    assert!(before.production > 0 && before.gold > 0 && before.science > 0);
    assert_eq!(before.production - after.production, cut(before.production));
    assert_eq!(before.gold - after.gold, cut(before.gold));
    assert_eq!(before.science - after.science, cut(before.science));
    assert_eq!(
        before.food, after.food,
        "Food is slowed through the growth cost"
    );
    // The growth cost rises so that the same surplus grows the city `rate`% slower.
    let (g0, g1) = (
        economy::growth_threshold(&plain, &city(&plain, P0)),
        economy::growth_threshold(&s, &city(&s, P0)),
    );
    assert_eq!(g1.total, economy::decadence_growth(g0.total, rate));
    assert!(g1.total > g0.total);
    assert!(
        g1.parts.iter().any(
            |(l, v)| l.contains(&format!("Decadence \u{2212}{rate}% growth"))
                && *v == g1.total - g0.total
        ),
        "{:?}",
        g1
    );
    assert_eq!(economy::growth_threshold_total(&s, &city(&s, P0)), g1.total);
    // An empire at or below the average keeps its yields and growth exactly.
    assert_eq!(
        economy::city_totals(&plain, &city(&plain, P1)),
        economy::city_totals(&s, &city(&s, P1))
    );
    assert_eq!(
        economy::growth_threshold(&plain, &city(&plain, P1)),
        economy::growth_threshold(&s, &city(&s, P1))
    );
}

/// Four empires, one city each, with the given Power histories (a full window each).
fn four_with_power(powers: [i32; 4]) -> GameState {
    let mut s = test_game(&[
        (Faction::Byzantium, 0),
        (Faction::Byzantium, 1),
        (Faction::Byzantium, 2),
        (Faction::Byzantium, 3),
    ]);
    let window = usize::from(crate::experiments::POWER_WINDOW_TURNS);
    for (i, power) in powers.iter().enumerate() {
        let site = [at(3, 3), at(11, 3), at(19, 3), at(7, 9)][i];
        found(&mut s, PlayerId(i as u8), site);
        s.players[i].power_history = vec![*power; window];
    }
    s.setup.rule_experiments.decadence_slope = Some(45);
    scoring::refresh_decadence(&mut s);
    s
}

#[test]
fn decadence_measures_the_lead_against_the_mean_so_a_runaways_lead_stays_bounded() {
    // A conqueror at 1,000 against three empires at 100: the mean is 325 (a lead of 207%)
    // because the leader is included.
    let s = four_with_power([1_000, 100, 100, 100]);
    assert_eq!(scoring::mean_power(&s), 325);
    assert_eq!(scoring::lead_percent(&s, P0), 207);
    let r = s.setup.rule_experiments;
    assert_eq!(scoring::decadence_percent(&s, P0), r.decadence_percent(207));
    // Nobody at or below the mean pays: three equal empires and a leader leave the others at 0.
    for p in [P1, PlayerId(2), PlayerId(3)] {
        assert_eq!(scoring::decadence_percent(&s, p), 0);
        assert!(scoring::lead_percent(&s, p) < 0);
    }
    // Equal empires: no lead, no cut.
    let even = four_with_power([100, 100, 100, 100]);
    assert!(even.players.iter().all(|p| p.decadence_percent == 0));
}

#[test]
fn decadence_uses_the_mean_power_lead() {
    // Powers 100, 110, 120, 500: the mean is 207. P2 (120) is below it.
    let s = four_with_power([100, 110, 120, 500]);
    let p2 = PlayerId(2);
    assert!(scoring::lead_percent(&s, p2) < 0);
    assert!(scoring::lead_percent(&s, PlayerId(3)) > 0);
    assert_eq!(scoring::decadence_percent(&s, p2), 0);
}

#[test]
fn the_power_window_is_fifty_turns_so_a_conquest_raises_the_rate_gradually() {
    let mut s = four_with_power([100, 100, 100, 100]);
    assert_eq!(usize::from(crate::experiments::POWER_WINDOW_TURNS), 50);
    // Decadence needs a full window of history: 49 turns say nothing.
    for p in &mut s.players {
        p.power_history.truncate(49);
    }
    s.players[0].power_history = vec![400; 49];
    assert_eq!(scoring::decadence_percent_now(&s, P0), 0);
    // A conquest: one empire's yields jump from 100 to 400 after a long peace. Power is the
    // trailing 50-turn average, so one turn at 400 moves it by 6 (300 / 50) and the rate follows
    // slowly.
    let mut s = four_with_power([100, 100, 100, 100]);
    s.players[0].power_history.push(400);
    s.players[0].power_history.remove(0);
    assert_eq!(scoring::power(&s, P0), 106);
    let one_turn = scoring::decadence_percent_now(&s, P0);
    for _ in 0..24 {
        s.players[0].power_history.push(400);
        s.players[0].power_history.remove(0);
    }
    assert_eq!(scoring::power(&s, P0), 250);
    let half = scoring::decadence_percent_now(&s, P0);
    assert!(one_turn < half, "{one_turn} then {half}");
}

#[test]
fn decadence_growth_scales_the_cost_so_growth_is_slower_by_the_rate() {
    assert_eq!(economy::decadence_growth(100, 0), 100);
    assert_eq!(economy::decadence_growth(90, 10), 100);
    assert_eq!(economy::decadence_growth(100, 20), 125);
    assert_eq!(economy::decadence_growth(40, 11), 45);
    // Never a division by zero or a cheaper city, whatever the rate.
    assert!(economy::decadence_growth(100, 100) >= 100);
    assert_eq!(economy::decadence_growth(100, -5), 100);
}

#[test]
fn every_decadence_cut_is_a_labelled_line_with_its_plain_reason() {
    // Larger yields so each cut rounds to at least one point.
    let mut s = three_with_power([160, 100, 100]);
    for c in s.cities.values_mut() {
        c.population = 12;
        c.buildings.insert(BuildingKind::Library);
        c.buildings.insert(BuildingKind::Workshop);
    }
    s.setup.rule_experiments.decadence_slope = Some(100);
    let plain = s.clone();
    scoring::refresh_decadence(&mut s);
    let c = s.cities_of(P0).next().unwrap().clone();
    let y = economy::city_yields(&s, &c);
    assert_eq!(y.total, economy::city_totals(&s, &c), "sources add up");
    let lines: Vec<(&str, Yields)> = y
        .sources
        .iter()
        .filter(|l| l.label.starts_with("Decadence"))
        .map(|l| (l.label.as_str(), l.yields))
        .collect();
    for reason in ["sloth", "luxury", "complacency"] {
        let (label, yields) = lines
            .iter()
            .find(|(l, _)| l.contains(reason))
            .unwrap_or_else(|| panic!("no {reason} line in {lines:?}"));
        assert!(
            label.contains(&format!("\u{2212}{}%", scoring::decadence_percent(&s, P0))),
            "{label}"
        );
        assert!(yields.production + yields.gold + yields.science < 0);
    }
    // The breakdown sums to the totals: the lines carry exactly the cut.
    let cut: Yields = lines.iter().fold(Yields::ZERO, |a, (_, y)| a + *y);
    let before = economy::city_totals(&plain, &plain.cities_of(P0).next().unwrap().clone());
    assert_eq!(before + cut, y.total);
    // The empire at the median has no such line.
    let other = s.cities_of(P1).next().unwrap().clone();
    assert!(
        economy::city_yields(&s, &other)
            .sources
            .iter()
            .all(|l| !l.label.starts_with("Decadence"))
    );
}

#[test]
fn decadence_is_recorded_after_power_each_turn_and_follows_the_lead() {
    let mut s = three_with_power([100, 100, 100]);
    s.setup.rule_experiments.decadence_slope = Some(45);
    for p in &mut s.players {
        p.power_history.clear();
    }
    // P0 starts a lot richer: its Power history is far above the others'. The window is one turn
    // short of full, so the turn that fills it is the first with a verdict.
    let w = usize::from(crate::experiments::POWER_WINDOW_TURNS);
    s.players[0].power_history = vec![400; w - 1];
    s.players[1].power_history = vec![100; w - 1];
    s.players[2].power_history = vec![100; w - 1];
    assert_eq!(scoring::decadence_percent(&s, P0), 0, "not yet refreshed");
    let next = crate::resolve_turn(&s, &Default::default()).0;
    assert!(
        scoring::decadence_percent(&next, P0) > 0,
        "the turn's end refreshes the rate from the lead"
    );
    assert_eq!(scoring::decadence_percent(&next, P1), 0);
    assert_eq!(
        scoring::decadence_percent(&next, P0),
        scoring::decadence_percent_now(&next, P0)
    );
    // A lead measured over fewer turns than the window is an opening, not a verdict.
    let mut early = s.clone();
    for p in &mut early.players {
        p.power_history.truncate(w - 2);
    }
    let early = crate::resolve_turn(&early, &Default::default()).0;
    assert!(early.players.iter().all(|p| p.decadence_percent == 0));
    assert!(
        scoring::lead_percent(&early, P0) > 0,
        "the lead is already public"
    );
}

#[test]
fn a_treasury_that_decadence_cannot_pay_makes_a_unit_desert_through_the_normal_path() {
    let mut s = decadent([400, 100, 100]);
    s.setup.rule_experiments.decadence_slope = Some(300);
    scoring::refresh_decadence(&mut s);
    assert!(scoring::decadence_percent(&s, P0) >= 90);
    for x in 4..9 {
        crate::game::spawn_unit(&mut s, P0, UnitKind::Spearman, at(x, 3));
    }
    s.player_mut(P0).gold = 0;
    let income = economy::player_income(&s, P0);
    assert!(income.gold.total < 0, "{:?}", income.gold);
    let v = crate::player_view(&s, P0);
    assert!(
        v.economy.bankruptcy.is_some(),
        "next turn's disband is forecast"
    );
    let (next, events) = crate::resolve_turn(&s, &Default::default());
    assert_eq!(next.player(P0).gold, 0);
    let reason = events
        .iter()
        .find_map(|e| match e {
            Event::UnitDisbanded { owner, reason, .. } if *owner == P0 => Some(reason.clone()),
            _ => None,
        })
        .expect("a unit disbanded");
    assert!(reason.contains("Treasury ran dry"), "{reason}");
    // Only the unit count changed: nothing else disbands units.
    assert_eq!(next.units_of(P0).count(), s.units_of(P0).count() - 1);
}

#[test]
fn the_view_publishes_opted_in_decadence() {
    let mut s = decadent([300, 100, 100]);
    for x in 4..9 {
        crate::game::spawn_unit(&mut s, P0, UnitKind::Spearman, at(x, 3));
    }
    s.player_mut(P0).gold = 3;
    let v = crate::player_view(&s, P0);
    let me = v.players.iter().find(|p| p.id == P0).unwrap();
    assert_eq!(me.decadence_percent, scoring::decadence_percent(&s, P0));
    assert!(me.decadence_percent > 0);
    let other = v.players.iter().find(|p| p.id == P1).unwrap();
    assert_eq!(other.decadence_percent, 0);
}

/// The `objective-scale` knob moves the posted Gold and Science prices and nothing else.
#[test]
fn the_scale_knob_moves_gold_and_science_prices_only() {
    for seed in 1..40 {
        let mut big = setup(seed);
        big.rule_experiments.apply("objective-scale=150").unwrap();
        assert_eq!(setup(seed).rule_experiments.objective_scale_percent(), 100);
        for era in 2..=data::era_count() {
            assert_eq!(
                era_objectives(&setup(seed), era),
                era_objectives(&big, era),
                "the draw does not move"
            );
        }
    }
    let mut big = setup(1);
    big.rule_experiments.apply("objective-scale=150").unwrap();
    for card in age_pool(2) {
        for era in 2..=data::era_count() {
            let (base, scaled) = (
                card.price(era, era, Default::default()),
                card.price(era, era, big.rule_experiments),
            );
            match (&base, &scaled) {
                (Price::Gold { amount: b }, Price::Gold { amount: n })
                | (Price::Science { amount: b }, Price::Science { amount: n }) => {
                    assert_eq!(*n, (b * 150 + 50) / 100, "{card:?} in Age {era}")
                }
                _ => assert_eq!(base, scaled, "{card:?} is not scaled"),
            }
        }
    }
}

fn breach_walls_bar(s: &mut GameState, attacker_owner: PlayerId, city: CityId) -> Vec<Event> {
    let pos = s.cities[&city].pos;
    let adj = pos
        .neighbors()
        .into_iter()
        .find(|h| s.map.contains(*h))
        .unwrap();
    let unit = crate::game::spawn_unit(s, attacker_owner, UnitKind::Spearman, adj);
    let tier = s.cities[&city].wall_tier();
    s.cities.get_mut(&city).unwrap().walls_damage = crate::combat::walls_max_hp(tier) - 5;
    let mut fight = crate::rules::battle::plan_fight(
        s,
        unit,
        crate::rules::battle::Target::City(city),
        crate::rules::battle::FightKind::Melee,
    );
    fight.damage_to_defender = 40;
    fight.damage_to_attacker = 0;
    let mut events = Vec::new();
    crate::rules::battle::apply_fights(s, &[fight], &mut events);
    s.units.remove(&unit);
    events
}

#[test]
fn mongols_capturing_a_walled_city_scores_breach_despite_stripping_walls() {
    let mut s = age_game(age_setup(2, |c| c.contains(&Objective::Breach)));
    s.player_mut(P0).faction = Faction::Mongols;
    let capital = found(&mut s, P1, at(10, 10));
    let walled = found(&mut s, P1, at(15, 10));
    let wonder = found(&mut s, P1, at(15, 15));
    for city in [capital, walled, wonder] {
        let c = s.cities.get_mut(&city).unwrap();
        c.buildings.insert(BuildingKind::Walls);
        c.walls_level = 2;
    }
    s.cities
        .get_mut(&wonder)
        .unwrap()
        .buildings
        .insert(BuildingKind::MaribDam);
    know_eras_before(&mut s, P0, 1);
    run(&mut s);

    // Capturing walled capital or wonder city strips Walls and does NOT score Breach.
    let vp = CaptureVpSnapshot::new(&s);
    let mut events = Vec::new();
    crate::rules::battle::capture_city(&mut s, capital, P0, &mut events);
    crate::rules::battle::capture_city(&mut s, wonder, P0, &mut events);
    assert_eq!(s.cities[&capital].wall_tier(), 0);
    assert_eq!(s.cities[&wonder].wall_tier(), 0);
    record_fights(&mut s, &events, &vp);
    assert_eq!(s.player(P0).fight.walled, 0);

    // Capturing a walled non-capital, non-wonder city strips Walls AND scores Breach.
    let vp = CaptureVpSnapshot::new(&s);
    let mut events = Vec::new();
    crate::rules::battle::capture_city(&mut s, walled, P0, &mut events);
    assert_eq!(
        s.cities[&walled].wall_tier(),
        0,
        "Mongols still strip Walls"
    );
    assert!(events.iter().any(|e| matches!(
        e,
        Event::CityCaptured {
            city,
            to,
            walled: true,
            ..
        } if *city == walled && *to == P0
    )));
    update(&mut s, &mut events, &vp);
    assert_eq!(s.player(P0).fight.walled, 1);
    assert!(
        s.player(P0).eras[&2].scored.is_some(),
        "Mongols score Breach"
    );
}

#[test]
fn breaking_walls_and_capturing_same_turn_scores_breach() {
    let mut s = age_game(age_setup(2, |c| c.contains(&Objective::Breach)));
    found(&mut s, P1, at(10, 10)); // capital
    let target = found(&mut s, P1, at(15, 10));
    {
        let c = s.cities.get_mut(&target).unwrap();
        c.buildings.insert(BuildingKind::Walls);
        c.walls_level = 1;
    }
    know_eras_before(&mut s, P0, 1);
    run(&mut s);

    let vp = CaptureVpSnapshot::new(&s);
    let mut events = breach_walls_bar(&mut s, P0, target);
    assert_eq!(s.cities[&target].wall_tier(), 0);
    assert_eq!(s.cities[&target].walls_breached_by, Some(P0));
    assert!(events.iter().any(|e| matches!(
        e,
        Event::WallsBreached {
            city,
            by: Some(by),
            ..
        } if *city == target && *by == P0
    )));

    crate::rules::battle::capture_city(&mut s, target, P0, &mut events);
    assert_eq!(
        s.cities[&target].walls_breached_by, None,
        "capture clears breach marker"
    );
    assert!(events.iter().any(|e| matches!(
        e,
        Event::CityCaptured {
            city,
            to,
            walled: true,
            ..
        } if *city == target && *to == P0
    )));
    record_fights(&mut s, &events, &vp);
    assert_eq!(s.player(P0).fight.walled, 1);

    // Recapturing the now-unwalled city does not score Breach.
    let vp2 = CaptureVpSnapshot::new(&s);
    let mut events2 = Vec::new();
    crate::rules::battle::capture_city(&mut s, target, P1, &mut events2);
    assert!(events2.iter().any(|e| matches!(
        e,
        Event::CityCaptured {
            city,
            to,
            walled: false,
            ..
        } if *city == target && *to == P1
    )));
    record_fights(&mut s, &events2, &vp2);
    assert_eq!(s.player(P1).fight.walled, 0);
}

#[test]
fn breaking_walls_and_capturing_on_a_subsequent_turn_scores_breach() {
    let mut s = age_game(age_setup(2, |c| c.contains(&Objective::Breach)));
    found(&mut s, P1, at(10, 10)); // capital
    let target = found(&mut s, P1, at(15, 10));
    let sack_target = found(&mut s, P1, at(15, 15));
    for city in [target, sack_target] {
        let c = s.cities.get_mut(&city).unwrap();
        c.buildings.insert(BuildingKind::Walls);
        c.walls_level = 2;
    }
    know_eras_before(&mut s, P0, 1);
    run(&mut s);

    // Turn t: break the Walls bar.
    breach_walls_bar(&mut s, P0, target);
    assert_eq!(s.cities[&target].wall_tier(), 0);
    assert_eq!(s.cities[&target].walls_breached_by, Some(P0));

    // Turn t + 2: capture the city during the same siege.
    s.turn += 2;
    let vp = CaptureVpSnapshot::new(&s);
    let mut events = Vec::new();
    crate::rules::battle::capture_city(&mut s, target, P0, &mut events);
    assert!(events.iter().any(|e| matches!(
        e,
        Event::CityCaptured {
            city,
            to,
            walled: true,
            ..
        } if *city == target && *to == P0
    )));
    record_fights(&mut s, &events, &vp);
    assert_eq!(s.player(P0).fight.walled, 1);

    // Celtic sack of a city whose Walls were breached on a prior turn also counts.
    s.player_mut(P0).faction = Faction::Celts;
    breach_walls_bar(&mut s, P0, sack_target);
    s.turn += 1;
    let vp = CaptureVpSnapshot::new(&s);
    let mut events = Vec::new();
    crate::rules::battle::capture_city(&mut s, sack_target, P0, &mut events);
    assert!(events.iter().any(|e| matches!(
        e,
        Event::CityRazed {
            city,
            by,
            walled: true,
            ordered: false,
            ..
        } if *city == sack_target && *by == P0
    )));
    record_fights(&mut s, &events, &vp);
    assert_eq!(s.player(P0).fight.walled, 2);
}

#[test]
fn peace_rebuild_and_third_party_capture_do_not_falsely_score_breach() {
    let mut s = test_game(&[
        (Faction::Athens, 0),
        (Faction::Athens, 1),
        (Faction::Athens, 2),
    ]);
    found(&mut s, P0, at(3, 3)); // P0 capital
    found(&mut s, P2, at(3, 15)); // P2 capital
    found(&mut s, P1, at(10, 10)); // P1 capital
    let c_peace = found(&mut s, P1, at(15, 10));
    let c_rebuild = found(&mut s, P1, at(10, 15));
    let c_third = found(&mut s, P1, at(15, 15));
    for city in [c_peace, c_rebuild, c_third] {
        let c = s.cities.get_mut(&city).unwrap();
        c.buildings.insert(BuildingKind::Walls);
        c.walls_level = 1;
    }

    // Breach all three as P0.
    breach_walls_bar(&mut s, P0, c_peace);
    breach_walls_bar(&mut s, P0, c_rebuild);
    breach_walls_bar(&mut s, P0, c_third);
    assert_eq!(s.cities[&c_peace].walls_breached_by, Some(P0));
    assert_eq!(s.cities[&c_rebuild].walls_breached_by, Some(P0));
    assert_eq!(s.cities[&c_third].walls_breached_by, Some(P0));

    // Third party (P2) capturing a city whose Walls P0 breached does not score Breach for P2.
    let vp = CaptureVpSnapshot::new(&s);
    let mut events = Vec::new();
    crate::rules::battle::capture_city(&mut s, c_third, P2, &mut events);
    assert!(events.iter().any(|e| matches!(
        e,
        Event::CityCaptured {
            city,
            to,
            walled: false,
            ..
        } if *city == c_third && *to == P2
    )));
    record_fights(&mut s, &events, &vp);
    assert_eq!(s.player(P2).fight.walled, 0);

    // Rebuilding Walls clears walls_breached_by.
    s.player_mut(P1).techs.insert(TechId::Masonry);
    s.cities.get_mut(&c_rebuild).unwrap().last_attacked_turn = None;
    let walls_item = ProductionItem::Building {
        building: BuildingKind::Walls,
    };
    let cost = economy::city_production_cost(&s, &s.cities[&c_rebuild], walls_item);
    s.cities.get_mut(&c_rebuild).unwrap().producing = Some(walls_item);
    crate::rules::cities::produce(&mut s, c_rebuild, cost, &mut Vec::new());
    assert_eq!(s.cities[&c_rebuild].wall_tier(), 1);
    assert_eq!(s.cities[&c_rebuild].walls_breached_by, None);

    // Making Peace between P0 and P1 clears walls_breached_by on c_peace.
    let teams = s.teams();
    s.diplomacy.as_mut().unwrap().meet_all(&teams);
    let mut war_orders = BTreeMap::new();
    war_orders.insert(
        P0,
        vec![crate::Order::DeclareWar {
            against: TeamId(1),
            breach: false,
        }],
    );
    let (s, _) = crate::resolve_turn(&s, &war_orders);
    let mut offer_orders = BTreeMap::new();
    offer_orders.insert(
        P0,
        vec![crate::Order::ProposeTreaty {
            to: TeamId(1),
            kind: crate::diplomacy::TreatyKind::Peace,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        }],
    );
    let (s, _) = crate::resolve_turn(&s, &offer_orders);
    let proposal = s
        .diplomacy
        .as_ref()
        .unwrap()
        .proposals
        .iter()
        .find(|p| p.kind == crate::diplomacy::TreatyKind::Peace)
        .expect("peace proposal")
        .id;
    let mut accept_orders = BTreeMap::new();
    accept_orders.insert(
        P1,
        vec![crate::Order::RespondToProposal {
            proposal,
            accept: true,
            explanation: None,
        }],
    );
    let (mut s, peace_events) = crate::resolve_turn(&s, &accept_orders);
    assert!(
        peace_events
            .iter()
            .any(|e| matches!(e, Event::PeaceEstablished { .. })),
        "peace established: {peace_events:?}"
    );
    assert_eq!(
        s.cities[&c_peace].walls_breached_by, None,
        "peace clears siege breach marker"
    );

    // Capturing the unwalled city after Peace does not score Breach.
    let vp = CaptureVpSnapshot::new(&s);
    let mut events = Vec::new();
    crate::rules::battle::capture_city(&mut s, c_peace, P0, &mut events);
    record_fights(&mut s, &events, &vp);
    assert_eq!(s.player(P0).fight.walled, 0);
}

#[test]
fn breach_text_is_the_short_rule() {
    // The card says the short rule; the Guide holds the detail about Walls broken earlier in
    // the same war.
    assert_eq!(
        Objective::Breach.text(2, 2, Default::default()),
        "Breach: capture a city with Walls"
    );
}

#[path = "objectives_pay_tests.rs"]
mod pay;
