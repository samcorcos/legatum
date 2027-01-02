use super::guest::{hide_unmet_for_guest, hide_unmet_in_errors, hide_unmet_in_events};
use super::unmet::{UNMET_PEOPLE, hide_unmet};
use super::unmet_tests::{
    barbarian_handicap, coalition, feared, friend_fights_leaders, game, hidden_station,
    in_sight_of, one_barbarian, one_unit, quoted, set_state, taken_from, two_grey_cities,
};
use super::{PlayerPublic, PlayerView, player_view};
use crate::diplomacy::RelationState;
use crate::diplomacy::pact::PactView;
use crate::event_visibility::{VisibleEvent, visible_events};
use crate::limited_wars::Conquest;
use crate::missions::{HELD_FROM, fixture};
use crate::state::GameState;
use crate::{Event, Faction, Order, OrderError, PlayerId, TeamId, VpSource};

const ME: PlayerId = PlayerId(0);
const MET: PlayerId = PlayerId(1);
const UNMET: PlayerId = PlayerId(2);
const OTHER: PlayerId = PlayerId(3);

/// The view the host sends seat 0 while it has a War queued on `declared`.
fn sent(s: &GameState, declared: &[TeamId]) -> PlayerView {
    let mut v = player_view(s, ME);
    hide_unmet_for_guest(&mut v, declared);
    v
}

fn public(v: &PlayerView, p: PlayerId) -> &PlayerPublic {
    v.players.iter().find(|q| q.id == p).unwrap()
}

/// `game` with seat 2 changed in ways no screen of seat 0 shows. (A technology would show: it lowers our own cost.)
fn secrets(people: Faction) -> GameState {
    let mut s = game(people);
    let p = s.player_mut(UNMET);
    p.gold = 9_000;
    p.name = "Leonidas".into();
    let at = s.units.values().find(|u| u.owner == UNMET).unwrap().pos;
    crate::game::spawn_unit(&mut s, UNMET, crate::UnitKind::Spearman, at);
    set_state(&mut s, 2, 3, RelationState::War);
    s
}

/// Positions with an unmet empire's cities, units, marks, coalition and wars in the view.
fn positions() -> Vec<GameState> {
    let mut at_war = two_grey_cities(2, 3);
    set_state(&mut at_war, 1, 3, RelationState::War);
    let mut first = game(Faction::Sparta);
    first.era_firsts.insert(1, OTHER);
    vec![
        first,
        game(Faction::Sparta),
        secrets(Faction::Mongols),
        two_grey_cities(2, 3),
        two_grey_cities(3, 2),
        at_war,
        coalition(28, &[1, 3], None),
        coalition(28, &[1, 3], Some(1)),
        half_met_coalition(),
        in_sight_of(UNMET),
        taken_from(3),
        feared(3),
        quoted(true),
        hidden_station().1,
    ]
}

/// Seats 3 and 4 are in a coalition against seat 2. We have met seats 2 and 3, not seat 4.
fn half_met_coalition() -> GameState {
    let mut s = coalition(46, &[3, 4], None);
    let d = s.diplomacy.as_mut().unwrap();
    d.meet(TeamId(0), TeamId(2));
    d.meet(TeamId(0), TeamId(3));
    s
}

#[test]
fn a_guest_gets_nothing_private_to_an_empire_it_has_not_met() {
    let (a, b) = (game(Faction::Sparta), secrets(Faction::Mongols));
    assert_ne!(
        player_view(&a, ME),
        player_view(&b, ME),
        "the leak it guards"
    );
    let v = sent(&a, &[]);
    assert_eq!(v, sent(&b, &[]));
    let p = public(&v, UNMET);
    assert!(p.unmet && p.alive && p.name.is_empty());
    assert_eq!(p.faction, UNMET_PEOPLE);
    assert_eq!(
        (p.gold, p.army, p.era, p.cities, p.science),
        (0, 0, 0, 0, 0)
    );
    let met = PlayerPublic {
        wears: None,
        ..public(&v, MET).clone()
    };
    assert_eq!(&met, public(&player_view(&a, ME), MET));
}

#[test]
fn contact_or_a_war_sends_the_real_facts() {
    let mut met = secrets(Faction::Sparta);
    (met.diplomacy.as_mut().unwrap()).meet(TeamId(0), TeamId(2));
    let mut war = secrets(Faction::Sparta);
    set_state(&mut war, 0, 2, RelationState::War);
    for s in [met, war] {
        let real = player_view(&s, ME);
        let sent = PlayerPublic {
            wears: None,
            ..public(&sent(&s, &[]), UNMET).clone()
        };
        assert_eq!(&sent, public(&real, UNMET));
    }
}

/// A queued War can be cancelled. It shows the empire's own landmarks and missions, as the map does, and nothing else.
#[test]
fn a_queued_war_sends_only_the_empires_landmarks() {
    let on = [TeamId(2)];
    let (none, station, at) = hidden_station();
    let (before, v) = (sent(&station, &[]), sent(&station, &on));
    assert_eq!(before.tiles[at].landmark, None);
    let l = v.tiles[at].landmark.as_ref().unwrap();
    assert_eq!(l.of, UNMET);
    assert_eq!(public(&v, UNMET), public(&before, UNMET));
    assert_eq!(v.diplomacy, before.diplomacy);
    // A War queued on somebody else shows none of it.
    assert_eq!(sent(&station, &[TeamId(3)]).tiles[at].landmark, None);
    // Two empires of one people are the same until contact.
    let (a, b) = (secrets(Faction::Mongols), none);
    assert_ne!(
        player_view(&a, ME),
        player_view(&b, ME),
        "the leak it guards"
    );
    let rows = |s: &GameState| sent(s, &on).players;
    assert_eq!(rows(&a), rows(&b));
}

/// A grey city's card has the missions and the Royal Tomb it holds once a War is queued on its owner.
#[test]
fn a_queued_war_sends_the_missions_and_tomb_of_the_cities_on_the_map() {
    // Seat 2 has five missions done, which no card shows. Give it one under way and one that scores while it holds the city.
    let mut s = two_grey_cities(2, 3);
    let done = s.player(UNMET).missions.values().next().unwrap().clone();
    let slot = |chapter| crate::missions::Slot { chapter, route: 2 }.key();
    let under_way = crate::missions::MissionRecord {
        fires: Default::default(),
        active: true,
        done: None,
        scoring: false,
        ..done.clone()
    };
    let missions = &mut s.player_mut(UNMET).missions;
    missions.insert(slot(HELD_FROM), done);
    missions.insert(slot(HELD_FROM + 1), under_way);
    s.player_mut(UNMET).tomb_turns = 6;
    let shown = |on: &[TeamId]| {
        let v = sent(&s, on);
        let theirs = || v.missions.iter().filter(|m| m.player == UNMET);
        assert!(theirs().all(|m| m.since.is_none() && !m.prize_given && m.chapter >= HELD_FROM));
        // The name of a mission is its people's own.
        let people = if theirs().count() > 0 {
            s.player(UNMET).faction
        } else {
            UNMET_PEOPLE
        };
        let p = public(&v, UNMET);
        assert!(p.unmet && p.name.is_empty());
        assert_eq!(p.faction, people);
        (theirs().count(), v.tomb_sites.len(), p.tomb_turns)
    };
    assert_eq!(shown(&[]), (0, 0, 0));
    assert_eq!(shown(&[TeamId(3)]), (0, 0, 0));
    assert_eq!(shown(&[TeamId(2)]), (2, 1, 6));
}

/// The map draws towns in their owner's era, so that is sent with a city. No screen gives its army points.
#[test]
fn a_city_on_the_map_sends_its_owners_era() {
    let s = two_grey_cities(2, 3);
    let (v, real) = (sent(&s, &[]), player_view(&s, ME));
    for p in [UNMET, OTHER] {
        let (sent, real) = (public(&v, p), public(&real, p));
        assert_eq!(sent.era, real.era);
        assert!(sent.unmet && real.army > 0);
        assert_eq!(
            (sent.army, sent.gold, sent.cities, sent.power),
            (0, 0, 0, 0)
        );
    }
    // Nothing of seat 4 is known.
    assert_eq!(public(&v, PlayerId(4)).era, 0);
    // The owners stay true: an order or a forecast must reach the right empire.
    let owners = |v: &PlayerView| v.cities.iter().map(|c| c.owner).collect::<Vec<_>>();
    assert_eq!(owners(&v), owners(&real));
}

/// The advisor plans in the guest's browser from the view it was sent. The plan must be the one it had before.
#[test]
fn a_brain_reads_the_same_from_what_a_guest_is_sent() {
    for (i, s) in positions().iter().enumerate() {
        for declared in [vec![], vec![TeamId(2)]] {
            let mut full = player_view(s, ME);
            let mut guest = sent(s, &declared);
            assert_ne!(full, guest, "position {i}");
            hide_unmet(&mut full);
            hide_unmet(&mut guest);
            // What only a guest is told about colours; no planner reads it.
            guest.players.iter_mut().for_each(|p| p.wears = None);
            // Only a member's planner reads the coalition's strength, and nobody joins against a leader it has not met
            // (`pact::check_pledge`). A guest is not sent it, since it tells how far away that leader is.
            for v in [&mut full, &mut guest] {
                let unmet = v.diplomacy.pact.as_ref().map(|p| v.unmet_team(p.target));
                if unmet == Some(true) {
                    let pact = v.diplomacy.pact.as_mut().unwrap();
                    assert!(!pact.members.contains(&v.team));
                    pact.strength = 0;
                }
            }
            assert_eq!(full, guest, "position {i}, declared {declared:?}");
        }
    }
}

#[test]
fn hiding_twice_changes_nothing() {
    for s in positions() {
        let once = sent(&s, &[]);
        let mut twice = once.clone();
        hide_unmet_for_guest(&mut twice, &[]);
        assert_eq!(once, twice);
    }
}

#[test]
fn an_observer_and_a_finished_game_hide_nobody() {
    let mut s = secrets(Faction::Sparta);
    let mut watching = super::observer_view_for(&s, ME);
    let before = watching.clone();
    hide_unmet_for_guest(&mut watching, &[]);
    assert_eq!(watching, before);
    s.finished = true;
    assert_eq!(sent(&s, &[]), player_view(&s, ME));
}

#[test]
fn the_score_table_counts_missions_without_saying_which() {
    let mut s = game(Faction::Sparta);
    fixture::score(&mut s, UNMET, 5);
    let v = sent(&s, &[]);
    let (hidden, real) = (public(&v, UNMET), player_view(&s, ME));
    let real = public(&real, UNMET);
    let held = |p: &PlayerPublic| {
        (p.vp_sources.iter())
            .filter(
                |(x, _)| matches!(x, VpSource::Mission { chapter, .. } if *chapter >= HELD_FROM),
            )
            .count()
    };
    assert_eq!(hidden.vp_sources.len(), real.vp_sources.len());
    assert_eq!((hidden.vp, held(hidden)), (real.vp, held(real)));
    let mut names: Vec<_> = hidden.vp_sources.iter().map(|(x, _)| *x).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(
        names.len(),
        hidden.vp_sources.len(),
        "each still has its own key"
    );
}

/// What seat 0's report says of `events`, as sent.
fn report(s: &GameState, events: &[Event]) -> Vec<VisibleEvent> {
    let v = player_view(s, ME);
    let mut told = visible_events(events, &v, &v);
    hide_unmet_in_events(&mut told, &v);
    told
}

fn text(events: &[VisibleEvent]) -> String {
    serde_json::to_string(events).unwrap()
}

/// "An unknown empire entered the Classical era": the event must not say which row of the score table that is.
#[test]
fn public_news_does_not_say_which_unmet_empire_it_is_about() {
    let s = game(Faction::Sparta);
    let news = |a: PlayerId, b: PlayerId| {
        let relation = |x: PlayerId, y: PlayerId| crate::diplomacy::Relation {
            state: RelationState::War,
            declarers: vec![s.team_of(x)],
            ..(s.diplomacy.as_ref().unwrap())
                .relation(s.team_of(x), s.team_of(y))
                .unwrap()
                .clone()
        };
        [
            Event::EraEntered {
                player: a,
                era: 2,
                first: true,
            },
            Event::AgeBegan { era: 2, first: a },
            Event::TombStarted {
                player: b,
                turns: 3,
            },
            Event::WarDeclared {
                relation: relation(a, MET),
            },
            Event::WarDeclared {
                relation: relation(b, a),
            },
        ]
    };
    let (one, two) = (news(UNMET, OTHER), news(OTHER, UNMET));
    assert_ne!(one, two);
    assert_eq!(text(&report(&s, &one)), text(&report(&s, &two)));
    // Two empires stay two.
    let told = report(&s, &one);
    let players: Vec<_> = (told.iter().filter_map(VisibleEvent::as_event))
        .filter_map(|e| match e {
            Event::EraEntered { player, .. } | Event::TombStarted { player, .. } => Some(*player),
            _ => None,
        })
        .collect();
    assert_eq!(players, [UNMET, OTHER]);
    // Of an empire we know, the report is as before.
    let known = [Event::EraEntered {
        player: MET,
        era: 2,
        first: true,
    }];
    assert_eq!(
        text(&report(&s, &known)),
        serde_json::to_string(&known).unwrap()
    );
}

#[test]
fn a_mission_of_an_unmet_empire_names_no_mission_or_city() {
    let s = two_grey_cities(2, 3);
    let city = s.cities.values().find(|c| c.owner == UNMET).unwrap();
    let done = |player, chapter, route| Event::MissionCompleted {
        player,
        chapter,
        route,
        city: city.id,
        name: city.name.clone(),
        vp: 1,
        again: false,
        prize: None,
    };
    let told = |e| text(&report(&s, &[e]));
    assert_eq!(told(done(UNMET, 1, 0)), told(done(UNMET, 3, 2)));
    assert_ne!(told(done(UNMET, 3, 2)), told(done(UNMET, HELD_FROM, 2)));
    assert!(!told(done(UNMET, 1, 0)).contains(&city.name));
    assert!(told(done(MET, 3, 2)).contains(&city.name));
}

#[test]
fn the_engines_sentences_do_not_name_an_unmet_empire() {
    let mut s = game(Faction::Sparta);
    s.player_mut(UNMET).name = "AI 3".into();
    s.player_mut(OTHER).name = "AI 30".into();
    let closed = |reason: &str| Event::BordersClosed {
        a: TeamId(1),
        b: TeamId(2),
        effective_turn: 1,
        reason: reason.into(),
    };
    for (said, sent) in [
        (
            "Sparta closed the borders",
            "an unknown empire closed the borders",
        ),
        (
            "Sparta · AI 3 closed the borders",
            "an unknown empire closed the borders",
        ),
        ("Rome closed the borders", "Rome closed the borders"),
    ] {
        let told = text(&report(&s, &[closed(said)]));
        assert!(told.contains(&format!("\"{sent}\"")), "{told}");
    }
    let mut errors = [
        "This tile belongs to AI 3",
        "AI 30's Scout is stronger",
        "AI 33 and XAI 3 are nobody",
    ]
    .map(|message| OrderError {
        index: 0,
        message: message.into(),
    });
    hide_unmet_in_errors(&mut errors, &player_view(&s, ME));
    assert_eq!(
        errors.map(|e| e.message),
        [
            "This tile belongs to an unknown empire",
            "an unknown empire's Scout is stronger",
            "AI 33 and XAI 3 are nobody",
        ]
    );
}

/// The screens list the coalition target's enemies and offer War on it; another unmet empire's wars stay hidden.
#[test]
fn only_the_race_leaders_wars_are_sent() {
    let mut s = coalition(28, &[], None);
    s.diplomacy.as_mut().unwrap().pact = None;
    set_state(&mut s, 2, 3, RelationState::War);
    set_state(&mut s, 1, 4, RelationState::War);
    let v = sent(&s, &[]);
    let wars: Vec<_> = (v.diplomacy.relations.iter())
        .filter(|r| r.state == RelationState::War)
        .map(|r| (r.a, r.b))
        .collect();
    assert_eq!(wars, [(TeamId(2), TeamId(3))]);
    let declare = |t: u8| {
        (v.diplomacy.actions.iter())
            .find(|a| matches!(a.order, Order::DeclareWar { against, .. } if against == TeamId(t)))
            .unwrap()
    };
    assert_eq!(declare(2).blocked_reason, None);
    assert!(declare(4).blocked_reason.is_some());
}

/// The coalition strip adds up only the members we have met, and its tooltip counts the others (#4644, #4682).
#[test]
fn a_forming_coalition_sends_only_the_armies_of_empires_we_have_met() {
    let s = half_met_coalition();
    let full = player_view(&s, ME).diplomacy.pact.clone().unwrap();
    let pact = sent(&s, &[]).diplomacy.pact.clone().unwrap();
    let part = |p: &PactView, t: u8| {
        p.parts
            .iter()
            .find(|q| q.team == TeamId(t))
            .unwrap()
            .clone()
    };
    assert!(part(&full, 3).points > 0 && part(&full, 4).points > 0);
    assert_eq!(part(&pact, 3), part(&full, 3));
    assert_eq!(pact.strength, part(&full, 3).points);
    assert_eq!(pact.target_strength, full.target_strength);
    assert_eq!(pact.members, full.members);
    let unknown = part(&pact, 4);
    assert_eq!((unknown.army, unknown.points, unknown.reach), (0, 0, 0));
    assert!(unknown.distance.is_none() && unknown.no_city.is_none() && !unknown.counted);

    // A bigger hidden army changes nothing we are sent.
    let mut grown = s.clone();
    let home = grown
        .units
        .values()
        .find(|u| u.owner == PlayerId(4))
        .unwrap()
        .pos;
    crate::game::spawn_unit(&mut grown, PlayerId(4), crate::UnitKind::Spearman, home);
    let real = player_view(&grown, ME).diplomacy.pact.clone().unwrap();
    assert_ne!(real.strength, full.strength, "the leak it guards");
    assert_eq!(sent(&grown, &[]).diplomacy.pact, Some(pact));
}

#[test]
fn a_forming_coalition_does_not_say_how_strong_or_far_away_an_unmet_leader_is() {
    let (near, mut far) = (coalition(28, &[1], None), coalition(33, &[1], None));
    let home = far.units.values().find(|u| u.owner == UNMET).unwrap().pos;
    crate::game::spawn_unit(&mut far, UNMET, crate::UnitKind::Spearman, home);
    let full = |s: &GameState| player_view(s, ME).diplomacy.pact.clone().unwrap();
    assert_ne!(
        full(&near).strength,
        full(&far).strength,
        "the leak it guards"
    );
    assert_ne!(full(&near).target_strength, full(&far).target_strength);
    let pact = sent(&near, &[]).diplomacy.pact.clone().unwrap();
    assert_eq!(sent(&far, &[]).diplomacy.pact, Some(pact.clone()));
    assert_eq!((pact.strength, pact.target_strength), (0, 0));
    // The tooltip gives the whole army of a member we have met.
    assert_eq!(pact.parts[0].army, full(&near).parts[0].army);
    assert_eq!((pact.parts[0].reach, pact.parts[0].points), (0, 0));
}

/// Empires of one people wear different colours, also when one of them is not met.
#[test]
fn a_met_empire_keeps_its_colour_when_its_twin_is_not_met() {
    let mut s = game(Faction::Sparta);
    let people = s.player(MET).faction;
    s.player_mut(UNMET).faction = people;
    let v = sent(&s, &[]);
    assert_eq!(public(&v, MET).wears, Some(people));
    // Met the other way round, the later of the two wears another colour.
    (s.diplomacy.as_mut().unwrap()).meet(TeamId(0), TeamId(2));
    let d = s.diplomacy.as_mut().unwrap();
    d.contacts = Some([(TeamId(0), TeamId(2))].into());
    let v = sent(&s, &[]);
    assert!(public(&v, MET).unmet && public(&v, MET).wears.is_none());
    assert!(public(&v, UNMET).wears.is_some_and(|f| f != people));
}

/// The orders that wait for our units to leave would show that the empire we met is the unmet one's ally.
#[test]
fn units_inside_do_not_show_whose_ally_an_unmet_empire_is() {
    let mut s = two_grey_cities(2, 3);
    set_state(&mut s, 0, 1, RelationState::Peace);
    set_state(&mut s, 1, 4, RelationState::Alliance);
    let at = crate::Hex::from_offset(21, 5);
    crate::game::spawn_unit(&mut s, ME, crate::UnitKind::Spearman, at);
    let waits = |v: &PlayerView| {
        (v.diplomacy.units_inside.iter())
            .any(|u| matches!(u.order, Order::DeclareWar { against, .. } if against == TeamId(4)))
    };
    assert!(waits(&player_view(&s, ME)), "the leak it guards");
    assert!(!waits(&sent(&s, &[])));
}

/// Diplomacy says that a met empire betrayed "an unknown empire", so the guest is told when, but not whom.
#[test]
fn a_met_empires_betrayal_does_not_say_which_unmet_empire_it_was() {
    let told = |by: u8, against: u8, declared: &[TeamId]| {
        let mut s = game(Faction::Sparta);
        (s.diplomacy.as_mut().unwrap().betrayals).push(crate::diplomacy::Betrayal {
            by: TeamId(by),
            against: TeamId(against),
            turn: 1,
            until: 999,
        });
        sent(&s, declared).diplomacy.betrayals.clone()
    };
    assert_eq!(told(1, 3, &[]), told(1, 2, &[]));
    assert_eq!(told(1, 3, &[]).len(), 1);
    // An unmet empire has no row, and a War queued on it changes neither.
    for on in [vec![], vec![TeamId(3)]] {
        assert!(told(3, 1, &on).is_empty());
        assert_eq!(told(1, 3, &on), told(1, 2, &[]));
    }
}

/// Only a leader far enough ahead gets the coalition strip, which shows its wars and offers War on it.
#[test]
fn a_leader_by_a_little_keeps_its_wars_hidden() {
    let shown = |vp: [u32; 3]| {
        let mut s = coalition(28, &[], None);
        s.diplomacy.as_mut().unwrap().pact = None;
        set_state(&mut s, 2, 3, RelationState::War);
        let mut v = player_view(&s, ME);
        // The engine names a target for the VP of `coalition`, which this replaces.
        v.diplomacy.pact = None;
        for t in &mut v.standings {
            t.target = 20;
            t.vp = match t.team.0 {
                2..=4 => vp[usize::from(t.team.0) - 2],
                _ => 0,
            };
        }
        hide_unmet_for_guest(&mut v, &[]);
        (v.diplomacy.relations.iter()).any(|r| r.state == RelationState::War)
    };
    // The race counts on 10 VP, so of 20 it takes 6.
    assert!(shown([6, 0, 0]));
    for vp in [[2, 0, 0], [5, 0, 0], [6, 0, 1], [9, 0, 9]] {
        assert!(!shown(vp), "{vp:?}");
    }
}

#[test]
fn a_tile_alone_sends_its_owners_era() {
    let mut s = game(Faction::Sparta);
    let at = (s.map.tiles.iter())
        .position(|t| t.owner == Some(ME))
        .unwrap();
    s.map.tiles[at].owner = Some(UNMET);
    let mut v = player_view(&s, ME);
    assert!(v.unmet_team(TeamId(2)));
    v.players.iter_mut().for_each(|p| p.era = 2);
    hide_unmet_for_guest(&mut v, &[]);
    assert_eq!(public(&v, UNMET).era, 2);
    assert_eq!(public(&v, OTHER).era, 0);
}

/// A battle preview makes the units of every empire a War brings in hostile, so those on the map must be the right ones.
#[test]
fn a_declaration_keeps_the_seats_of_empires_on_the_map() {
    for ally in [2, 3, 4] {
        let mut s = two_grey_cities(2, 3);
        // Seat 1 is met. Seats 2 and 3 have a city on the map, seat 4 nothing.
        set_state(&mut s, 0, 1, RelationState::Peace);
        set_state(&mut s, 1, ally, RelationState::Alliance);
        let joins = |v: &PlayerView| {
            let war =
                |o: &Order| matches!(o, Order::DeclareWar { against, .. } if *against == TeamId(1));
            let a = v.diplomacy.actions.iter().find(|a| war(&a.order)).unwrap();
            (a.new_wars.iter().filter(|w| w.enemy == TeamId(0)))
                .map(|w| w.team)
                .collect::<Vec<_>>()
        };
        let full = joins(&player_view(&s, ME));
        assert!(full.contains(&TeamId(ally)), "{full:?}");
        assert_eq!(joins(&sent(&s, &[])), full);
    }
}

/// The War plate says that "an unknown empire" joins the War, not which.
#[test]
fn a_declaration_does_not_say_which_unmet_empire_would_join() {
    let with = |x: u8| {
        let mut s = coalition(28, &[], None);
        s.diplomacy.as_mut().unwrap().pact = None;
        for t in [1, 2] {
            set_state(&mut s, 0, t, RelationState::Peace);
            set_state(&mut s, t, x, RelationState::Alliance);
        }
        s
    };
    let wars = |v: &PlayerView, on: u8| {
        (v.diplomacy.actions.iter())
            .find(|a| matches!(a.order, Order::DeclareWar { against, .. } if against == TeamId(on)))
            .map(|a| (a.blocked_reason.clone(), a.new_wars.clone()))
            .unwrap()
    };
    let (a, b) = (with(3), with(4));
    let mut shown = 0;
    for on in [1, 2] {
        let full = [&a, &b].map(|s| wars(&player_view(s, ME), on));
        assert_ne!(full[0], full[1], "the leak it guards");
        let told = [&a, &b].map(|s| wars(&sent(s, &[]), on));
        assert_eq!(told[0], told[1]);
        if told[0].0.is_none() {
            assert_eq!(told[0].1.len(), full[0].1.len());
            let target =
                |w: &&crate::diplomacy::NewWar| w.team == TeamId(on) || w.enemy == TeamId(on);
            let count = |w: &[crate::diplomacy::NewWar]| w.iter().filter(target).count();
            assert_eq!(
                count(&told[0].1),
                count(&full[0].1),
                "the target keeps its seat"
            );
            shown += 1;
        }
    }
    assert!(shown > 0);
}

/// "An unknown empire shared its learning": the prompt and the report name the same seat, whoever it was.
#[test]
fn a_broadcast_does_not_say_which_seat_athens_is() {
    let told = |from: PlayerId, pair: bool| {
        let mut s = coalition(28, &[], None);
        s.diplomacy.as_mut().unwrap().pact = None;
        // Seats 3 and 4 as one team, and seat 2, alone, ahead of them.
        if pair {
            s.player_mut(PlayerId(4)).team = TeamId(3);
        }
        let p = s.player_mut(ME);
        p.free_techs_pending = 1;
        p.free_techs_from = Some(from);
        let v = sent(&s, &[]);
        let prompt = v.actions.free_techs.as_ref().unwrap().from;
        let events = [
            Event::EraEntered {
                player: if from == UNMET { OTHER } else { UNMET },
                era: 2,
                first: true,
            },
            Event::SignalBroadcast {
                from,
                receivers: vec![ME],
                techs_each: 1,
            },
            Event::FreeTechsChosen {
                player: ME,
                from: Some(from),
                techs: Vec::new(),
            },
        ];
        (prompt, text(&report(&s, &events)))
    };
    let named = |(prompt, news): &(Option<PlayerId>, String)| {
        let seat = prompt.unwrap().0;
        let from = format!("\"from\":{seat}");
        assert_eq!(news.matches(&from).count(), 2, "{news}");
    };
    let one = told(UNMET, false);
    assert_eq!(told(OTHER, false), one);
    named(&one);
    // The two members of a team are one unknown empire. A single empire stands for a single one.
    let pair = told(OTHER, true);
    assert_eq!(told(PlayerId(4), true), pair);
    named(&pair);
    named(&told(UNMET, true));
}

/// The report calls every member of an unmet team "an unknown empire", so it must not say which member it is.
#[test]
fn news_of_a_team_does_not_say_which_member_it_is() {
    let mut s = game(Faction::Sparta);
    s.player_mut(OTHER).team = s.team_of(UNMET);
    let tomb = |player| [Event::TombStarted { player, turns: 3 }];
    assert_eq!(
        text(&report(&s, &tomb(UNMET))),
        text(&report(&s, &tomb(OTHER)))
    );
}

/// A town in sight ties its owner to the map, but public news still says "an unknown empire".
#[test]
fn news_does_not_say_which_town_on_the_map_it_is_about() {
    let s = two_grey_cities(2, 3);
    let tomb = |player| [Event::TombStarted { player, turns: 3 }];
    assert_eq!(
        text(&report(&s, &tomb(UNMET))),
        text(&report(&s, &tomb(OTHER)))
    );
}

/// A person can choose any name, also one the engine's sentences use for something else.
#[test]
fn a_player_called_gold_does_not_change_other_sentences() {
    let mut s = game(Faction::Sparta);
    s.player_mut(UNMET).name = "Gold".into();
    let mut errors = [
        "Needs 100 Gold: you have 40",
        "Gold's Scout is there",
        "This tile belongs to Gold",
        "You have not met Gold",
    ]
    .map(|message| OrderError {
        index: 0,
        message: message.into(),
    });
    hide_unmet_in_errors(&mut errors, &player_view(&s, ME));
    assert_eq!(
        errors.map(|e| e.message),
        [
            "Needs 100 Gold: you have 40",
            "an unknown empire's Scout is there",
            "This tile belongs to an unknown empire",
            "You have not met an unknown empire",
        ]
    );
}

/// The offer and the answer to one say how many unknown empires they bring a war with. The row of offers must not
/// say which.
#[test]
fn an_alliance_offer_does_not_say_which_unmet_empire_our_friend_fights() {
    use crate::diplomacy::{PeaceProposal, ProposalId, TreatyKind};
    let with = |x: u8, in_sight: bool| {
        let mut s = if in_sight {
            two_grey_cities(2, 3)
        } else {
            game(Faction::Sparta)
        };
        set_state(&mut s, 0, 1, RelationState::Peace);
        s.setup.rule_experiments.vp_target = Some(9);
        fixture::score(&mut s, OTHER, 2);
        set_state(&mut s, 1, x, RelationState::War);
        let version = |r: &crate::diplomacy::Relation| r.version;
        let d = s.diplomacy.as_mut().unwrap();
        let relation = (d.relations.iter()).find(|r| r.between(TeamId(0), TeamId(1)));
        let relation_version = relation.map_or(0, version);
        d.proposals.push(PeaceProposal {
            settlement: None,
            explanation: None,
            id: ProposalId(700),
            kind: TreatyKind::Alliance,
            from: TeamId(1),
            to: TeamId(0),
            proposer: MET,
            created_turn: s.turn,
            respond_by: s.turn + 2,
            relation_version,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: vec![],
            consents: vec![TeamId(1)],
            needs: vec![],
            required_teams: vec![],
        });
        s
    };
    let brings = |v: &PlayerView| {
        let offer = |o: &Order| match o {
            Order::ProposeTreaty { to, .. } => *to == TeamId(1),
            Order::RespondToProposal { proposal, .. } => *proposal == ProposalId(700),
            _ => false,
        };
        (v.diplomacy.actions.iter())
            .filter(|a| offer(&a.order))
            .map(|a| (a.order.clone(), a.new_wars.clone(), a.calls.clone()))
            .collect::<Vec<_>>()
    };
    for in_sight in [false, true] {
        let (a, b) = (with(2, in_sight), with(3, in_sight));
        let full = brings(&player_view(&a, ME));
        assert_ne!(full, brings(&player_view(&b, ME)), "the leak it guards");
        let answers = |o: &Order| matches!(o, Order::RespondToProposal { .. });
        assert!(
            (full.iter()).any(|(o, w, c)| answers(o) && w.len() + c.len() > 0),
            "{full:?}"
        );
        let queued = [&a, &b].map(|s| brings(&sent(s, &[TeamId(2)])));
        assert_eq!(queued[0], queued[1], "a queued War does not say it either");
        let (guest_a, guest_b) = (sent(&a, &[]), sent(&b, &[]));
        assert_eq!(brings(&guest_a), brings(&guest_b));
        let count = |x: &[(Order, Vec<_>, Vec<_>)]| -> Vec<_> {
            x.iter().map(|(_, w, c)| (w.len(), c.len())).collect()
        };
        assert_eq!(count(&brings(&guest_a)), count(&full));
        assert_eq!(guest_a.diplomacy, guest_b.diplomacy);
    }
}

/// A guest's offer card says that the Alliance is free, and the list behind it does not say whose War makes it so.
#[test]
fn a_waived_upkeep_does_not_say_which_unmet_empire_our_friend_fights() {
    let [a, b] = [2, 3].map(|enemy| {
        let v = sent(&friend_fights_leaders(&[enemy]), &[]);
        serde_json::to_value(&v.diplomacy).unwrap()["upkeep_waivers"].clone()
    });
    assert_eq!(a, serde_json::json!([[1, null]]));
    assert_eq!(a, b);
}

/// Who founded a city, who lost it, whom its garrison is locked against and whom our neighbours feared are all "an
/// unknown empire" or on no screen.
#[test]
fn the_past_does_not_say_which_unmet_empire_it_was() {
    // Their cities are in sight. That does not say which of them founded another's city.
    let founded = |x: u8| {
        let mut s = two_grey_cities(2, 3);
        let c = s.cities.values_mut().find(|c| c.owner == MET).unwrap();
        c.founder = PlayerId(x);
        s
    };
    let games = [
        (taken_from(3), taken_from(4)),
        (feared(2), feared(3)),
        (founded(2), founded(3)),
    ];
    for (a, b) in games {
        assert_ne!(
            player_view(&a, ME),
            player_view(&b, ME),
            "the leak it guards"
        );
        assert_eq!(sent(&a, &[]).cities, sent(&b, &[]).cities);
        let founders = |s| {
            let v = sent(s, &[TeamId(2)]);
            v.cities.iter().map(|c| c.founder).collect::<Vec<_>>()
        };
        assert_eq!(founders(&a), founders(&b), "with a War queued");
        assert_eq!(sent(&a, &[]).units, sent(&b, &[]).units);
        assert_eq!(sent(&a, &[]).diplomacy, sent(&b, &[]).diplomacy);
    }
}

/// A station the guest can't see gives its land an owner, whose era must not follow.
#[test]
fn a_hidden_station_sends_no_era() {
    let (a, b, at) = hidden_station();
    assert_eq!(player_view(&b, ME).tiles[at].owner, Some(OTHER));
    assert_eq!(sent(&a, &[]), sent(&b, &[]));
    let mapped = |s: &GameState| {
        let events = [Event::TombStarted {
            player: OTHER,
            turns: 3,
        }];
        text(&report(s, &events))
    };
    assert_eq!(mapped(&a), mapped(&b));
}

/// The tile card shows another empire's price for a grey city, not the guards and buildings it is made of.
#[test]
fn a_price_for_an_unmet_empires_city_does_not_count_its_guards() {
    let (a, b) = (quoted(false), quoted(true));
    let raw = |s: &GameState| player_view(s, ME).city_buys;
    assert_ne!(raw(&a), raw(&b), "the leak it guards");
    let grey = |v: &PlayerView, city| {
        (v.cities.iter()).any(|c| c.id == city && [UNMET, OTHER].contains(&c.owner))
    };
    for s in [&a, &b] {
        let v = sent(s, &[]);
        let mut open = raw(s);
        open.retain(|q| !grey(&v, q.city) || q.buyer != ME && q.blocker.is_none());
        let price = |q: &[crate::buy_city::CityBuyView]| -> Vec<_> {
            q.iter().map(|q| (q.city, q.buyer, q.price)).collect()
        };
        assert_eq!(price(&v.city_buys), price(&open));
        for q in v.city_buys.iter().filter(|q| grey(&v, q.city)) {
            assert_eq!((q.guards, q.base_price, q.buildings_gold), (0, 0, 0));
            assert_eq!(q.breakdown, Default::default());
        }
    }
}

/// Only the Celts are warned that a sack would take an empire's last city.
#[test]
fn only_the_celts_are_sent_an_unmet_empires_last_city() {
    let mut s = two_grey_cities(2, 3);
    let marked = |v: &PlayerView| {
        let grey = |p| p == UNMET || p == OTHER;
        (v.cities.iter())
            .filter(|c| grey(c.owner) && c.last_city)
            .count()
    };
    assert_eq!(marked(&player_view(&s, ME)), 2, "the leak it guards");
    assert_eq!(marked(&sent(&s, &[])), 0);
    s.player_mut(ME).faction = Faction::Celts;
    assert_eq!(marked(&sent(&s, &[])), 0, "an original capital cannot burn");
    let grey = |c: &&mut crate::state::City| c.owner == UNMET;
    s.cities.values_mut().find(grey).unwrap().original_capital = false;
    assert_eq!(marked(&sent(&s, &[])), 1);
    s.cities.values_mut().find(grey).unwrap().founder = ME;
    assert_eq!(marked(&sent(&s, &[])), 0, "it would come home");
    s.cities.values_mut().find(grey).unwrap().founder = UNMET;
    s.setup.rule_experiments.faction_rules_off = [crate::experiments::FactionRule::CeltsNoKeep]
        .into_iter()
        .collect();
    assert_eq!(marked(&sent(&s, &[])), 0, "they would keep it");
}

/// An easier AI's units are weaker, which their cards show. A unit that loses nothing must not tell the level.
#[test]
fn a_unit_tells_an_unmet_empires_level_only_where_its_strength_does() {
    use crate::AiDifficulty::{Easy, Normal, VeryEasy};
    use crate::UnitKind::{Scout, Settler, Spearman};
    let told = |level, kind| sent(&one_unit(level, kind), &[]);
    let real = |level| player_view(&one_unit(level, Settler), ME);
    assert_ne!(
        real(VeryEasy).units,
        real(Normal).units,
        "the leak it guards"
    );
    assert_eq!(told(VeryEasy, Settler), told(Normal, Settler));
    assert_eq!(told(Easy, Scout), told(Normal, Scout));
    assert_ne!(told(VeryEasy, Spearman).units, told(Normal, Spearman).units);
}

/// Two screens tie a city's past to an empire on the map: the War plate lists our cities it founded, and a replacement
/// capital's panel names the original one it lost.
#[test]
fn a_past_that_a_screen_ties_to_an_empire_keeps_its_seat() {
    let founder = |x: PlayerId| {
        let mut s = two_grey_cities(2, 3);
        s.cities
            .values_mut()
            .find(|c| c.owner == ME)
            .unwrap()
            .founder = x;
        let v = sent(&s, &[]);
        v.cities.iter().find(|c| c.owner == ME).unwrap().founder
    };
    assert_eq!(founder(UNMET), Some(UNMET));
    assert_eq!(founder(OTHER), Some(OTHER));
    // Nothing of seat 4 is on the map, so its plate can't open.
    assert_eq!(founder(PlayerId(4)), Some(PlayerId(4)));

    let mut v = player_view(&two_grey_cities(2, 3), ME);
    let c = v.cities.iter_mut().find(|c| c.owner == OTHER).unwrap();
    (c.visible, c.is_capital, c.original_capital) = (true, true, false);
    let lost = v.cities.iter_mut().find(|c| c.owner == MET).unwrap();
    (lost.original_capital, lost.original_capital_of) = (true, Some(OTHER));
    hide_unmet_for_guest(&mut v, &[]);
    let lost = v.cities.iter().find(|c| c.owner == MET).unwrap();
    assert_eq!(lost.original_capital_of, Some(OTHER));
}

/// Three unknown empires stay three in an offer, also when a team's members have VP on both sides of another's.
#[test]
fn an_offer_keeps_apart_teams_whose_members_scores_interleave() {
    let mut setup = crate::GameSetup::all_ai(7);
    setup.players.truncate(6);
    let mut s = crate::new_game(&setup);
    s.player_mut(PlayerId(5)).team = TeamId(2);
    let d = s.diplomacy.as_mut().unwrap();
    d.contacts = Some(Default::default());
    d.meet(TeamId(0), TeamId(1));
    let mut v = player_view(&s, ME);
    for (id, vp) in [(2, 0), (3, 1), (5, 2), (4, 3)] {
        v.players.iter_mut().find(|p| p.id.0 == id).unwrap().vp = vp;
    }
    let offer = |a: &crate::diplomacy::DiplomaticAction| {
        matches!(a.order, Order::ProposeTreaty { to: TeamId(1), .. })
    };
    let a = v.diplomacy.actions.iter_mut().find(|a| offer(a)).unwrap();
    a.new_wars = [2, 3, 4]
        .map(|t| crate::diplomacy::NewWar {
            team: TeamId(0),
            enemy: TeamId(t),
        })
        .into();
    hide_unmet_for_guest(&mut v, &[]);
    let a = v.diplomacy.actions.iter().find(|a| offer(a)).unwrap();
    let enemies: std::collections::BTreeSet<_> = a.new_wars.iter().map(|w| w.enemy).collect();
    assert_eq!(enemies.len(), 3);
}

/// Only Byzantium's capital falls the way it does, so a word of it would name an unmet Byzantium.
#[test]
fn nothing_is_said_of_an_unmet_byzantiums_capital() {
    let mut s = two_grey_cities(2, 3);
    s.player_mut(UNMET).faction = Faction::Byzantium;
    let count = |v: PlayerView| (v.byzantine_capitals.iter().filter(|f| f.player == UNMET)).count();
    let told = |s: &GameState, on: &[TeamId]| count(sent(s, on));
    assert_eq!(count(player_view(&s, ME)), 1, "the leak it guards");
    assert_eq!((told(&s, &[]), told(&s, &[TeamId(2)])), (0, 0));
    s.diplomacy.as_mut().unwrap().meet(TeamId(0), TeamId(2));
    assert_eq!(told(&s, &[]), 1);
}

/// "An unknown empire took a city and an unknown empire fell." When two fall in one turn, it does not say which was
/// Byzantium, nor who took its capital.
#[test]
fn the_fall_of_constantinople_does_not_say_which_unmet_empires_it_was() {
    use crate::limited_wars::SettledCity;
    let news = |fallen: PlayerId, captor: PlayerId| {
        let mut s = coalition(28, &[], None);
        s.diplomacy.as_mut().unwrap().pact = None;
        for p in [UNMET, OTHER] {
            s.player_mut(p).alive = false;
        }
        let known = s.cities.values().find(|c| c.owner == ME).unwrap().id;
        let row = SettledCity {
            city: known,
            name: "Nicaea".into(),
            legal: fallen,
            holder: captor,
            to: captor,
        };
        let events = [
            Event::CapitalFell {
                player: fallen,
                captor,
                capital: crate::CityId(77),
                cities: vec![crate::CityId(78)],
                camps: true,
            },
            Event::WarSettled {
                ceded: vec![row],
                returned: Vec::new(),
                fallen: Some(fallen),
            },
        ];
        let told = report(&s, &events);
        assert_eq!(told.len(), 2);
        text(&told)
    };
    let far = PlayerId(4);
    let one = news(UNMET, far);
    assert_eq!(one, news(OTHER, far));
    assert_ne!(one, news(UNMET, MET), "an empire we know is named");
}

/// Barbarians take the handicap of the hardest AI empire, met or not.
#[test]
fn a_barbarian_tells_a_guest_the_ai_level_only_where_its_strength_does() {
    use crate::AiDifficulty::{Easy, VeryEasy};
    use crate::UnitKind;
    let handicap = |level, kind| barbarian_handicap(&sent(&one_barbarian(level, kind), &[]));
    assert_eq!(handicap(VeryEasy, UnitKind::Settler), 0);
    assert_eq!(handicap(Easy, UnitKind::Scout), 0, "5% off 5 rounds to 0");
    assert_eq!(handicap(VeryEasy, UnitKind::Spearman), 20, "on its card");
}

/// Its city is in sight, so War can be declared on it, but no screen gives its conquest points.
#[test]
fn a_guest_is_not_told_the_conquest_points_of_an_unmet_empire() {
    let with = |points| {
        let mut s = two_grey_cities(2, 3);
        s.turn = 40;
        let conquests = &mut s.diplomacy.as_mut().unwrap().limited.conquests;
        conquests.push(Conquest::plain(TeamId(2), 39, points));
        s
    };
    let (few, more) = (with(400), with(800));
    assert_ne!(player_view(&few, ME), player_view(&more, ME));
    for declared in [&[][..], &[TeamId(2)]] {
        let v = sent(&few, declared);
        assert_eq!(v, sent(&more, declared));
        assert!(v.diplomacy.limited.as_ref().unwrap().conquests.is_empty());
    }
}

/// Our conquests are weighed against the empires we know, so only those are compared (#4506).
#[test]
fn a_guest_is_sent_the_strength_only_of_empires_it_knows() {
    for s in positions() {
        let v = sent(&s, &[]);
        let rows = &v.diplomacy.limited.as_ref().unwrap().standings;
        assert!(rows.iter().any(|r| r.player == ME));
        assert!(rows.iter().all(|r| !v.unmet_team(r.team)));
        for b in &v.byzantine_capitals {
            assert!(b.standings.iter().all(|r| !v.unmet_team(r.team)));
        }
    }
}

/// Payments for peace and conquest points are told to the teams they concern.
#[test]
fn a_guest_gets_no_news_of_payments_between_others() {
    let s = game(Faction::Sparta);
    let paid = |from, to| Event::ConcessionDelivered {
        proposal: crate::diplomacy::ProposalId(1),
        from,
        to,
        gold: 0,
        gold_due: 0,
        resource: Some(crate::Resource::Iron),
        due: 4,
        paid: 2,
        at_once: false,
        first: false,
        through: Some(60),
        total: None,
    };
    let ended = |from, to| Event::ConcessionCancelled {
        proposal: crate::diplomacy::ProposalId(1),
        from,
        to,
        resource: Some(crate::Resource::Iron),
        left: 9,
        fallen: Some(from),
    };
    let counted = |team| {
        let conquest = Conquest::plain(team, 40, 400);
        let position = crate::position::position(&[], team);
        Event::ConquestsCounted {
            team,
            conquest,
            position,
            total: 400,
        }
    };
    let others = [
        paid(MET, UNMET),
        paid(UNMET, OTHER),
        ended(UNMET, MET),
        ended(OTHER, UNMET),
        counted(TeamId(1)),
        counted(TeamId(2)),
    ];
    assert!(report(&s, &others).is_empty());
    let ours = [paid(MET, ME), ended(ME, MET), counted(TeamId(0))];
    assert_eq!(report(&s, &ours).len(), 3);
}

/// A mission can ask one empire for a payment and name the cities of others. A guest is sent whom, what and which only when
/// it has met both sides, and never how far a rival has come.
#[test]
fn a_guest_is_sent_what_a_mission_asks_only_between_empires_it_knows() {
    use crate::concessions::Term;
    use crate::missions::{Ask, Demand, Retarget, Slot, Status, Target};
    use crate::resources::Resource;

    let slot = Slot {
        chapter: HELD_FROM,
        route: 2,
    };
    let term = Term {
        resource: Resource::Iron,
        amount: 2,
    };
    let ask = Ask {
        resource: Some(term),
        ..Ask::default()
    };
    // `of` asks `payer` for Iron, and has fought it, taken its city and named it.
    let position = |of: PlayerId, payer: PlayerId| {
        let mut s = two_grey_cities(2, 3);
        let done = s.player(UNMET).missions.values().next().unwrap().clone();
        let city = s.cities_of(of).next().unwrap();
        let (home, home_name) = (city.id, city.name.clone());
        let theirs = s.cities_of(payer).next().unwrap();
        let target = Target {
            city: theirs.id,
            name: theirs.name.clone(),
            owner: payer,
            own: false,
            taken: Some(1),
            captor: None,
            ringed: true,
            done: true,
        };
        let r = crate::missions::MissionRecord {
            fires: Default::default(),
            city: home,
            city_name: home_name,
            active: true,
            done: None,
            scoring: false,
            demand: Some(Demand {
                payer,
                ask,
                war: Some(1),
                fought: true,
                taken: [theirs.id].into(),
                done: true,
            }),
            targets: vec![target],
            ..done
        };
        s.player_mut(of).missions.insert(slot.key(), r);
        s
    };
    let asks = |s: &GameState, of: PlayerId, declared: &[TeamId]| {
        let v = sent(s, declared);
        (v.missions.iter())
            .find(|m| m.player == of && m.chapter == slot.chapter && m.route == slot.route)
            .map(|m| (m.status, m.demand.clone(), m.targets.len(), m.deeds.len()))
    };
    // Of an empire not met nothing is sent, and with a War queued on it only that the mission is under way.
    let s = position(UNMET, MET);
    assert_eq!(asks(&s, UNMET, &[]), None);
    let card = Some((Status::Active, None, 0, 0));
    assert_eq!(asks(&s, UNMET, &[TeamId(2)]), card);
    // Nor whom an empire we know asks, while that one is not met.
    let s = position(MET, UNMET);
    for declared in [&[][..], &[TeamId(2)]] {
        assert_eq!(asks(&s, MET, declared), card);
    }
    // Between two we know: whom and what, not how far it has come.
    let mut s = position(MET, UNMET);
    s.diplomacy.as_mut().unwrap().meet(TeamId(0), TeamId(2));
    let (_, demand, ..) = asks(&s, MET, &[]).unwrap();
    let demand = demand.unwrap();
    assert_eq!((demand.payer, demand.ask), (UNMET, ask));
    assert!(!demand.fought && !demand.done && demand.taken.is_empty() && demand.reach.is_empty());

    // The turn report says none of it.
    let s = two_grey_cities(2, 3);
    let city = s.cities_of(UNMET).next().unwrap().id;
    for (player, payer) in [(UNMET, MET), (UNMET, OTHER), (OTHER, UNMET)] {
        let (chapter, route) = (slot.chapter, slot.route);
        let events = [
            Event::MissionBegun {
                player,
                chapter,
                route,
                city,
                name: "Secret".into(),
                asks: Some((payer, ask)),
            },
            Event::MissionCancelled {
                player,
                chapter,
                route,
                lost: vec![("Secret".into(), Retarget::Fallen)],
                payer: Some((payer, Retarget::Fallen)),
            },
            Event::MissionCutOff {
                player,
                chapter,
                route,
            },
        ];
        assert!(report(&s, &events).is_empty(), "{player:?} asks {payer:?}");
    }
}
