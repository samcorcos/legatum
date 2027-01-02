//! The rival cities a mission names: which, when they change, and what they count for.
use super::*;
use crate::diplomacy::{DiplomacyState, RelationState};
use crate::types::TeamId;

const NEAREST: Deed = take(Aim::Nearest, 1, Terms::Taken);

const fn take(aim: Aim, cities: u8, terms: Terms) -> Deed {
    Deed::Take { aim, cities, terms }
}

/// P0 (Russia) with a town at (12,4), against Rome with cities near and far. Everybody has met,
/// everything is explored, and they are at War.
pub(super) struct Field {
    pub(super) s: GameState,
    pub(super) town: CityId,
    pub(super) near: CityId,
    pub(super) far: CityId,
}

pub(super) fn field() -> Field {
    let mut s = test_game(&[
        (Faction::Russia, 0),
        (Faction::Rome, 1),
        (Faction::India, 2),
    ]);
    found(&mut s, P0, at(4, 4));
    let town = found(&mut s, P0, at(12, 4));
    let far = found(&mut s, P1, at(4, 14));
    let near = found(&mut s, P1, at(12, 10));
    open_age(&mut s, 2);
    for p in 0..s.players.len() {
        for i in 0..s.map.len() {
            s.players[p].explored.set(i);
        }
    }
    let teams: Vec<TeamId> = s.teams();
    let mut d = DiplomacyState::new(teams.iter().copied());
    for a in &teams {
        for b in teams.iter().filter(|b| *b > a) {
            d.meet(*a, *b);
        }
    }
    s.diplomacy = Some(d);
    set_war(&mut s, P1, Some(1));
    Field { s, town, near, far }
}

/// The tile was never seen by this seat.
fn forget(s: &mut GameState, seat: usize, tile: usize) {
    let mut left = BitSet::new(s.map.len());
    (0..s.map.len())
        .filter(|i| *i != tile)
        .for_each(|i| left.set(i));
    s.players[seat].explored = left;
}

/// War number `war` between P0 and `foe`, or Peace.
pub(super) fn set_war(s: &mut GameState, foe: PlayerId, war: Option<u32>) {
    let (a, b) = (s.team_of(P0), s.team_of(foe));
    let d = s.diplomacy.as_mut().unwrap();
    let r = d.relations.iter_mut().find(|r| r.between(a, b)).unwrap();
    r.state = if war.is_some() {
        RelationState::War
    } else {
        RelationState::Peace
    };
    r.war_id = war;
}

fn seize(s: &mut GameState, city: CityId) -> Event {
    let c = s.cities.get_mut(&city).unwrap();
    let from = std::mem::replace(&mut c.owner, P0);
    c.occupied_from = Some(from);
    Event::CityCaptured {
        city,
        from,
        to: P0,
        bounty: None,
        food: None,
    }
}

pub(super) fn names(r: &MissionRecord) -> Vec<CityId> {
    r.targets.iter().map(|t| t.city).collect()
}

/// The mission begun last turn, so a capture now counts.
fn began(f: &Field, deeds: &[Deed]) -> (MissionRecord, Mission) {
    let (mut r, m) = hand_made(&f.s, f.town, deeds);
    r.started = 0;
    (r, m)
}

fn tend(
    s: &GameState,
    r: &mut MissionRecord,
    m: &Mission,
    events: &[Event],
) -> Vec<(Target, Retarget)> {
    targets::tend(s, P0, r, m, events, &[])
}

#[test]
fn the_nearest_known_rival_city_is_named() {
    let mut f = field();
    let (r, _) = hand_made(&f.s, f.town, &[NEAREST]);
    assert_eq!(names(&r), [f.near, f.far]);
    let (r, _) = hand_made(&f.s, f.town, &[take(Aim::Nearest, 2, Terms::Taken)]);
    assert_eq!(names(&r), [f.near, f.far]);
    // A city never seen is never named, nor hinted at.
    let i = f.s.map.index(f.s.cities[&f.near].pos).unwrap();
    forget(&mut f.s, 0, i);
    let (r, _) = hand_made(&f.s, f.town, &[NEAREST]);
    assert_eq!(names(&r), [f.far]);
}

/// A mission's own cities are not another mission's, wherever its text is in memory (#4317).
#[test]
fn a_mission_is_told_from_the_others_by_name_not_by_address() {
    let Field { mut s, near, .. } = field();
    let faction = s.player(P0).faction;
    let mut takes = Slot::all().filter(|x| targets::take(x.mission(faction)).is_some());
    let (own, other) = (takes.next().unwrap(), takes.next().unwrap());
    let town = s.cities_of(P0).next().unwrap().clone();
    let mut r = fresh_record(&s, P0, &town, own.mission(faction));
    r.targets.retain(|t| t.city == near);
    assert_eq!(names(&r), [near]);
    s.player_mut(P0).missions.insert(own.key(), r);
    let copy = *own.mission(faction);
    assert_eq!(targets::elsewhere(&s, P0, &copy), []);
    let copy = *other.mission(faction);
    assert_eq!(targets::elsewhere(&s, P0, &copy), [near]);
}

#[test]
fn friends_and_empires_never_met_are_not_named() {
    let mut f = field();
    let close = found(&mut f.s, PlayerId(2), at(16, 4));
    let named = |s: &GameState| names(&hand_made(s, f.town, &[NEAREST]).0);
    assert_eq!(named(&f.s), [close, f.near, f.far]);
    let (a, b) = (f.s.team_of(P0), f.s.team_of(PlayerId(2)));
    let mut allied = f.s.clone();
    allied.diplomacy.as_mut().unwrap().start_alliance(a, b);
    assert_eq!(named(&allied), [f.near, f.far]);
    let mut unmet = f.s.clone();
    unmet
        .diplomacy
        .as_mut()
        .unwrap()
        .contacts
        .as_mut()
        .unwrap()
        .retain(|pair| *pair != (a, b) && *pair != (b, a));
    assert_eq!(named(&unmet), [f.near, f.far]);
}

/// Land the empire has not seen changes neither the name nor the ring's size.
#[test]
fn unseen_land_gives_nothing_away() {
    let mut f = field();
    let beside = at(12, 11);
    let i = f.s.map.index(beside).unwrap();
    forget(&mut f.s, 0, i);
    let read = |s: &GameState| {
        let heights = hand_made(s, f.town, &[take(Aim::Heights, 1, Terms::Taken)]).0;
        let port = hand_made(s, f.town, &[take(Aim::Port, 1, Terms::Taken)]).0;
        let sides = targets::open_sides(s, P0, &s.cities[&f.near]);
        let views = targets::views(s, P0, P0, Aim::Heights, &heights.targets, None);
        (names(&heights), names(&port), sides, views)
    };
    let plain = read(&f.s);
    for terrain in [Terrain::Hills, Terrain::Mountains, Terrain::Coast] {
        f.s.map.get_mut(beside).unwrap().terrain = terrain;
        assert_eq!(read(&f.s), plain, "{terrain:?}");
    }
}

/// A name that can't be done any more drops off with its reason, and nothing takes its place.
#[test]
fn a_name_that_is_gone_is_never_replaced() {
    let mut f = field();
    let third = found(&mut f.s, P1, at(17, 13));
    let (start, m) = began(&f, &[NEAREST]);
    assert_eq!(names(&start), [f.near, f.far, third]);
    let run = |change: &dyn Fn(&mut GameState)| {
        let mut s = f.s.clone();
        change(&mut s);
        found(&mut s, P1, at(16, 4));
        let mut r = start.clone();
        let lost = tend(&s, &mut r, &m, &[]);
        let why: Vec<Retarget> = lost.iter().map(|l| l.1).collect();
        (names(&r), why, targets::short(&r, &m))
    };
    let gone = run(&|s| drop(s.cities.remove(&f.near)));
    assert_eq!(gone, (vec![f.far, third], vec![Retarget::Gone], false));
    // Sold to somebody else: no longer Rome's to lose.
    let sold = run(&|s| s.cities.get_mut(&f.near).unwrap().owner = PlayerId(2));
    assert_eq!(sold, (vec![f.far, third], vec![Retarget::Changed], false));
    // Bought by this empire.
    let bought = run(&|s| s.cities.get_mut(&f.near).unwrap().owner = P0);
    assert_eq!(bought, (vec![f.far, third], vec![Retarget::Yours], false));
    // Another army that only occupies it changes nothing, a friend's included.
    let occupied = run(&|s| {
        let c = s.cities.get_mut(&f.near).unwrap();
        (c.owner, c.occupied_from) = (PlayerId(2), Some(P1));
        let (a, b) = (s.team_of(P0), s.team_of(PlayerId(2)));
        s.diplomacy.as_mut().unwrap().start_alliance(a, b);
    });
    assert_eq!(occupied, (vec![f.near, f.far, third], vec![], false));
    // An Alliance with the owner takes every name.
    let allied = run(&|s| {
        let (a, b) = (s.team_of(P0), s.team_of(P1));
        s.diplomacy.as_mut().unwrap().start_alliance(a, b);
    });
    assert_eq!(allied, (vec![], vec![Retarget::Allied; 3], true));
}

/// The whole turn: the mission is cancelled when too few names are left, never begins again by
/// itself, and starts over with what the map offers then.
#[test]
fn a_mission_that_cannot_be_done_is_cancelled() {
    let mut f = field();
    let slot = take_slot(&mut f.s, f.town);
    let faction = f.s.player(P0).faction;
    let title = slot.mission(faction).name;
    f.s.player_mut(P0).is_human = true;
    begin(&mut f.s, slot, f.town);
    f.s.player_mut(P0)
        .missions
        .get_mut(&slot.key())
        .unwrap()
        .counts[0] = 0;
    for c in [f.near, f.far] {
        assert!(record(&f.s, P0, slot).is_some(), "{title}");
        f.s.cities.remove(&c);
        let mut events = Vec::new();
        update(&mut f.s, &mut events);
        let lost = events.iter().any(|e| {
            matches!(
                e,
                Event::MissionTarget {
                    city: None,
                    old: Some(_),
                    why: Retarget::Gone,
                    ..
                }
            )
        });
        let over = events
            .iter()
            .any(|e| matches!(e, Event::MissionCancelled { lost, .. } if lost.len() == 1));
        assert_eq!((lost, over), (c == f.near, c == f.far), "{events:?}");
    }
    assert!(record(&f.s, P0, slot).is_none());
    assert_eq!(status(&f.s, P0, slot), Status::Available);
    assert_eq!(f.s.player(P0).stopped_mission_chapter, slot.chapter);
    let why = city_blocker(&f.s, P0, slot, f.town).unwrap();
    assert!(why.contains("Explore"), "{why}");
    let later = found(&mut f.s, P1, at(16, 10));
    assert!(check_order(&f.s, &f.s, P0, slot.chapter, slot.route, Some(f.town), None).is_ok());
    begin(&mut f.s, slot, f.town);
    assert_eq!(names(record(&f.s, P0, slot).unwrap()), [later]);
}

/// A deed done the same turn its city is lost for good still counts.
#[test]
fn what_is_done_comes_before_what_is_gone() {
    let mut f = field();
    let (mut r, m) = began(&f, &[NEAREST]);
    let fell = seize(&mut f.s, f.far);
    f.s.cities.remove(&f.near);
    assert!(tend(&f.s, &mut r, &m, &[fell]).is_empty());
    assert_eq!(names(&r), [f.far]);
    assert!(r.targets[0].done && !targets::short(&r, &m));
}

/// A mission of Russia's that takes one city, open, can begin in `town` and names at least two.
pub(super) fn take_slot(s: &mut GameState, town: CityId) -> Slot {
    open_age(s, 9);
    let faction = s.player(P0).faction;
    Slot::all()
        .find(|x| {
            let m = x.mission(faction);
            targets::take(m).is_some_and(|(_, _, n, _)| n == 1)
                && city_blocker(s, P0, *x, town).is_none()
                && targets::preview(&Reach::new(s, P0), m).is_ok_and(|t| t.len() > 1)
        })
        .expect("a mission to take a city")
}

/// The names are those of the turn's start: whatever the orders before it in the same turn did.
#[test]
fn the_order_takes_the_names_the_player_saw() {
    let mut f = field();
    let faction = f.s.player(P0).faction;
    let first = take_slot(&mut f.s, f.town);
    let go = |s: &mut GameState, seen: &GameState, x: Slot, to| {
        check_order(s, seen, P0, x.chapter, x.route, to, None)?;
        apply_order(
            s,
            seen,
            P0,
            x.chapter,
            x.route,
            to,
            None,
            None,
            &mut Vec::new(),
        );
        Ok::<(), String>(())
    };
    let seen = f.s.clone();
    let shown = names(&fresh_record(
        &seen,
        P0,
        &seen.cities[&f.town],
        first.mission(faction),
    ));
    // Begun, cancelled and begun again in one turn, it names the same cities.
    for to in [Some(f.town), None, Some(f.town)] {
        go(&mut f.s, &seen, first, to).unwrap();
    }
    assert_eq!(names(record(&f.s, P0, first).unwrap()), shown);
    // A second mission that was shown the same cities has to wait a turn.
    let other = Slot::all()
        .find(|x| *x != first && targets::take(x.mission(faction)).is_some())
        .unwrap();
    let names_two = targets::preview(&Reach::new(&seen, P0), other.mission(faction)).unwrap();
    let why = targets::stale(&f.s, P0, other.mission(faction), &names_two).unwrap();
    assert!(why.contains("next turn"), "{why}");
}

/// Under way, the names never change, so it can't be moved to where they would.
#[test]
fn a_mission_moves_only_with_its_names() {
    let mut f = field();
    let second = found(&mut f.s, P0, at(17, 4));
    let slot = take_slot(&mut f.s, f.town);
    begin(&mut f.s, slot, f.town);
    assert_eq!(
        move_blocker(&f.s, &Reach::new(&f.s, P0), slot, &f.s.cities[&second]),
        None
    );
    found(&mut f.s, P1, at(17, 10));
    let why = move_blocker(&f.s, &Reach::new(&f.s, P0), slot, &f.s.cities[&second]);
    assert!(why.is_some_and(|w| w.contains("Stop the mission")));
}

#[test]
fn a_named_city_stays_until_it_is_taken() {
    let mut f = field();
    let third = found(&mut f.s, P1, at(17, 13));
    let (mut r, m) = began(&f, &[NEAREST]);
    let three = [f.near, f.far, third];
    assert_eq!(names(&r), three);
    // A nearer one founded later changes nothing.
    let later = found(&mut f.s, P1, at(16, 4));
    assert!(tend(&f.s, &mut r, &m, &[]).is_empty());
    assert_eq!(names(&r), three);
    // Another city taken does not count.
    let other = seize(&mut f.s.clone(), later);
    assert!(tend(&f.s, &mut r, &m, &[other]).is_empty());
    assert!(!r.targets.iter().any(|t| t.done));
    // Any one of them is enough, and then the others are no longer named.
    let fell = seize(&mut f.s, f.far);
    assert!(tend(&f.s, &mut r, &m, &[fell]).is_empty());
    assert_eq!(names(&r), [f.far]);
    assert!(r.targets[0].done);
}

/// A spare is of the kind the card asks for. Only when no such city is known are others named.
#[test]
fn a_spare_city_fits_the_card() {
    let mut f = field();
    f.s.cities.get_mut(&f.far).unwrap().is_capital = true;
    f.s.cities.get_mut(&f.near).unwrap().is_capital = false;
    let named =
        |s: &GameState| names(&hand_made(s, f.town, &[take(Aim::Capital, 1, Terms::Taken)]).0);
    assert_eq!(named(&f.s), [f.far]);
    f.s.cities.get_mut(&f.far).unwrap().is_capital = false;
    assert_eq!(named(&f.s), [f.near, f.far]);
}

/// The owner gets one turn to answer: a capture on the turn the mission begins does not count.
#[test]
fn a_city_that_falls_as_it_is_named_does_not_count() {
    let mut f = field();
    let (mut r, m) = began(&f, &[NEAREST]);
    r.started = f.s.turn;
    let fell = seize(&mut f.s, f.near);
    tend(&f.s, &mut r, &m, &[fell]);
    assert_eq!(names(&r), [f.far]);
}

/// Nor does a city the Celts sack that turn. One turn later it does.
#[test]
fn a_city_sacked_as_it_is_named_does_not_count() {
    for (later, done) in [(0, false), (1, true)] {
        let mut f = field();
        f.s.player_mut(P0).faction = Faction::Celts;
        let (mut r, m) = began(&f, &[NEAREST]);
        r.started = f.s.turn - later;
        let city = f.s.cities.remove(&f.near).unwrap();
        let sacked = Event::CityRazed {
            food: None,
            city: f.near,
            from: P1,
            by: P0,
            at: city.pos,
            original_capital: false,
            sack_gold: None,
            camp: None,
            ordered: false,
            occupied: false,
            legal: None,
        };
        tend(&f.s, &mut r, &m, &[sacked]);
        assert_eq!(r.targets.iter().any(|t| t.done), done);
        assert_eq!(names(&r).contains(&f.near), done);
    }
}

fn buy_event(s: &mut GameState, city: CityId) -> Event {
    let c = s.cities.get_mut(&city).unwrap();
    let seller = std::mem::replace(&mut c.owner, P0);
    c.occupied_from = None;
    Event::CityBought {
        city,
        buyer: P0,
        seller,
        paid: 100,
    }
}

#[test]
fn a_teammates_capture_does_not_count() {
    let mut f = field();
    let (mut r, m) = began(&f, &[NEAREST]);
    f.s.players[2].team = f.s.team_of(P0);
    let c = f.s.cities.get_mut(&f.near).unwrap();
    let from = std::mem::replace(&mut c.owner, PlayerId(2));
    c.occupied_from = Some(from);
    let cap = Event::CityCaptured {
        city: f.near,
        from,
        to: PlayerId(2),
        bounty: None,
        food: None,
    };
    tend(&f.s, &mut r, &m, &[cap]);
    assert_eq!(names(&r), [f.near, f.far]);
    assert!(!r.targets[0].done);
}

/// Byzantium buying a named rival city counts for Taken, Keep, and Hold from the turn after the
/// mission begins, but never on the start turn, never for Return or Triumph, and never without an
/// unclosed Ring (#5379).
#[test]
fn buying_a_named_city_counts_for_take_terms() {
    // Taken and Keep complete on the turn bought (when begun earlier), and not on the start turn.
    for terms in [Terms::Taken, Terms::Keep] {
        for (later, done) in [(0, false), (1, true)] {
            let mut f = field();
            f.s.player_mut(P0).faction = Faction::Byzantium;
            set_war(&mut f.s, P1, None);
            let (mut r, m) = began(&f, &[take(Aim::Nearest, 1, terms)]);
            r.started = f.s.turn - later;
            let bought = buy_event(&mut f.s, f.near);
            tend(&f.s, &mut r, &m, &[bought]);
            assert_eq!(
                r.targets.iter().any(|t| t.done),
                done,
                "{terms:?} later={later}"
            );
            assert_eq!(names(&r).contains(&f.near), done, "{terms:?} later={later}");
        }
    }

    // Hold(3): buying starts the hold; holding 3 turns running finishes it, even if allied with
    // the seller meanwhile.
    {
        let mut f = field();
        f.s.player_mut(P0).faction = Faction::Byzantium;
        set_war(&mut f.s, P1, None);
        let (mut r, m) = began(&f, &[take(Aim::Nearest, 1, Terms::Hold(3))]);
        let bought = buy_event(&mut f.s, f.near);
        assert!(tend(&f.s, &mut r, &m, &[bought]).is_empty());
        assert_eq!(r.targets[0].taken, Some(f.s.turn));
        assert!(r.targets[0].own);
        assert!(!r.targets[0].done);

        // Allying with the seller drops the unbought spare, while keeping the bought city being held.
        let (a, b) = (f.s.team_of(P0), f.s.team_of(P1));
        f.s.diplomacy.as_mut().unwrap().start_alliance(a, b);
        f.s.turn += 1;
        let lost = tend(&f.s, &mut r, &m, &[]);
        assert_eq!(lost.len(), 1);
        assert_eq!((lost[0].0.city, lost[0].1), (f.far, Retarget::Allied));
        assert_eq!(names(&r), [f.near]);
        assert!(!r.targets[0].done);

        f.s.turn += 1;
        assert!(tend(&f.s, &mut r, &m, &[]).is_empty());
        assert_eq!(names(&r), [f.near]);
        assert!(r.targets[0].done);
    }

    // Hold(3) interrupted by an enemy occupying the bought city: resets `taken` and switches
    // `owner` to the occupier (never falsely drops with Retarget::Yours), so retaking restarts.
    {
        let mut f = field();
        f.s.player_mut(P0).faction = Faction::Byzantium;
        set_war(&mut f.s, P1, None);
        let (mut r, m) = began(&f, &[take(Aim::Nearest, 1, Terms::Hold(3))]);
        let bought = buy_event(&mut f.s, f.near);
        assert!(tend(&f.s, &mut r, &m, &[bought]).is_empty());

        // Third empire P2 occupies the bought city on the next turn.
        f.s.turn += 1;
        set_war(&mut f.s, PlayerId(2), Some(2));
        let c = f.s.cities.get_mut(&f.near).unwrap();
        c.owner = PlayerId(2);
        c.occupied_from = Some(P0);
        let lost = tend(&f.s, &mut r, &m, &[]);
        assert!(lost.is_empty(), "lost={lost:?}");
        let near_t = r.targets.iter().find(|t| t.city == f.near).unwrap();
        assert_eq!(near_t.taken, None);
        assert_eq!(near_t.owner, PlayerId(2));
        assert!(near_t.own);

        // Retaking from P2 restarts the 3-turn hold.
        f.s.turn += 1;
        let c = f.s.cities.get_mut(&f.near).unwrap();
        c.owner = P0;
        c.occupied_from = None;
        let retaken = Event::CityCaptured {
            city: f.near,
            from: PlayerId(2),
            to: P0,
            bounty: None,
            food: None,
        };
        assert!(tend(&f.s, &mut r, &m, &[retaken]).is_empty());
        assert_eq!(
            r.targets.iter().find(|t| t.city == f.near).unwrap().taken,
            Some(f.s.turn)
        );
        for _ in 0..2 {
            f.s.turn += 1;
            assert!(tend(&f.s, &mut r, &m, &[]).is_empty());
        }
        assert_eq!(names(&r), [f.near]);
        assert!(r.targets[0].done);
    }

    // Hold(3): if the seller retakes the bought city and keeps it in Peace, `t.own` clears so
    // the city stays named as a rival target on subsequent turns instead of dropping as Changed.
    {
        let mut f = field();
        f.s.player_mut(P0).faction = Faction::Byzantium;
        set_war(&mut f.s, P1, None);
        let (mut r, m) = began(&f, &[take(Aim::Nearest, 1, Terms::Hold(3))]);
        let bought = buy_event(&mut f.s, f.near);
        assert!(tend(&f.s, &mut r, &m, &[bought]).is_empty());

        // Seller P1 retakes f.near and legally keeps it in Peace.
        f.s.turn += 1;
        let c = f.s.cities.get_mut(&f.near).unwrap();
        c.owner = P1;
        c.occupied_from = None;
        assert!(tend(&f.s, &mut r, &m, &[]).is_empty());
        let near_t = r.targets.iter().find(|t| t.city == f.near).unwrap();
        assert_eq!(near_t.taken, None);
        assert_eq!(near_t.owner, P1);
        assert!(!near_t.own);

        // Next turn: f.near stays named as a rival city of P1 (never drops as Retarget::Changed).
        f.s.turn += 1;
        assert!(tend(&f.s, &mut r, &m, &[]).is_empty());
        assert!(names(&r).contains(&f.near));
    }

    // Return and Triumph do not accept a purchase: the city drops with Retarget::Yours.
    for terms in [Terms::Return, Terms::Triumph] {
        let mut f = field();
        f.s.player_mut(P0).faction = Faction::Byzantium;
        set_war(&mut f.s, P1, None);
        let (mut r, m) = began(&f, &[take(Aim::Nearest, 1, terms)]);
        let bought = buy_event(&mut f.s, f.near);
        let lost = tend(&f.s, &mut r, &m, &[bought]);
        assert_eq!(lost.len(), 1, "{terms:?}");
        assert_eq!(lost[0].1, Retarget::Yours, "{terms:?}");
        assert_eq!(names(&r), [f.far], "{terms:?}");
    }

    // A required Ring is still checked on purchase.
    {
        let mut f = field();
        f.s.player_mut(P0).faction = Faction::Byzantium;
        set_war(&mut f.s, P1, None);
        let (mut r, m) = began(&f, &[NEAREST, Deed::Ring(2)]);
        let bought = buy_event(&mut f.s, f.near);
        let lost = tend(&f.s, &mut r, &m, &[bought]);
        assert_eq!(lost.len(), 1);
        assert_eq!(lost[0].1, Retarget::Missed);
        assert_eq!(names(&r), [f.far]);
    }
}

/// End-to-end: Byzantium begins "Drive out your hireling" and buys the named German river city
/// via Order::BuyCity instead of going to War; the mission stays active (not cancelled) and
/// finishes the Take deed after 3 turns held (#5379).
#[test]
fn byzantium_buy_city_order_completes_drive_out_your_hireling() {
    let mut s = test_game(&[
        (Faction::Byzantium, 0),
        (Faction::Germany, 1),
        (Faction::Rome, 2),
    ]);
    let cap = found(&mut s, P0, at(4, 4));
    let host = found(&mut s, P0, at(8, 4));
    let _ger_cap = found(&mut s, P1, at(16, 10));
    let river_city = found(&mut s, P1, at(12, 4));
    let _rom_cap = found(&mut s, PlayerId(2), at(4, 14));
    // Put a river on the German provincial city and make its border touch Byzantium's.
    s.map.get_mut(at(12, 4)).unwrap().river = 1;
    let b_pos = at(10, 4);
    let g_pos = at(11, 4);
    {
        let t = s.map.get_mut(b_pos).unwrap();
        t.owner = Some(P0);
        t.city = Some(host);
    }
    {
        let t = s.map.get_mut(g_pos).unwrap();
        t.owner = Some(P1);
        t.city = Some(river_city);
    }
    let _ = cap;
    open_age(&mut s, 3);
    for p in 0..s.players.len() {
        for i in 0..s.map.len() {
            s.players[p].explored.set(i);
        }
    }
    let teams: Vec<TeamId> = s.teams();
    let mut d = DiplomacyState::new(teams.iter().copied());
    for a in &teams {
        for b in teams.iter().filter(|b| *b > a) {
            d.meet(*a, *b);
        }
    }
    s.diplomacy = Some(d);
    s.player_mut(P0).gold = 5000;
    s.player_mut(P0).is_human = true;
    // Mark Ch1-1 completed so Ch2-2 ("Drive out your hireling") is unlocked.
    let slot = Slot::new(2, 2).unwrap();
    assert_eq!(
        slot.mission(Faction::Byzantium).name,
        "Drive out your hireling"
    );
    let ch1 = Slot::new(1, 1).unwrap();
    let mut done_ch1 = fresh_record(&s, P0, &s.cities[&cap], ch1.mission(Faction::Byzantium));
    done_ch1.active = false;
    done_ch1.done = Some(1);
    done_ch1.scoring = true;
    s.player_mut(P0).missions.insert(ch1.key(), done_ch1);

    // Turn 1: begin "Drive out your hireling" in the provincial host city.
    let mut orders = BTreeMap::new();
    orders.insert(
        P0,
        vec![Order::PursueMission {
            chapter: slot.chapter,
            route: slot.route,
            city: Some(host),
            target: None,
        }],
    );
    let (s1, _) = crate::rules::resolve_turn(&s, &orders);
    let rec = record(&s1, P0, slot).expect("mission active");
    assert!(rec.active);
    assert!(
        rec.targets.iter().any(|t| t.city == river_city),
        "river city named: {:?}",
        rec.targets
    );
    // Satisfy the Subsidy deed separately so we can watch the Take deed complete cleanly.
    let mut s1 = s1;
    let p2_team = s1.team_of(PlayerId(2));
    s1.player_mut(P0)
        .missions
        .get_mut(&slot.key())
        .unwrap()
        .gifts
        .insert(p2_team, 150);

    // Turn 2: buy the named German river city instead of going to War.
    assert_eq!(crate::buy_city::blocker(&s1, P0, river_city), None);
    let mut buy_orders = BTreeMap::new();
    buy_orders.insert(P0, vec![Order::BuyCity { city: river_city }]);
    let (s2, ev2) = crate::rules::resolve_turn(&s1, &buy_orders);
    assert!(
        ev2.iter()
            .any(|e| matches!(e, Event::CityBought { city, buyer, .. } if *city == river_city && *buyer == P0)),
        "expected CityBought: {ev2:?}"
    );
    assert!(
        !ev2.iter()
            .any(|e| matches!(e, Event::MissionCancelled { .. })),
        "buying the named city must not cancel the mission: {ev2:?}"
    );
    let rec2 = record(&s2, P0, slot).expect("mission stays active during 3-turn hold");
    assert!(rec2.active);
    assert_eq!(
        rec2.targets
            .iter()
            .find(|t| t.city == river_city)
            .and_then(|t| t.taken),
        Some(s1.turn)
    );

    // Hold for 2 more turns (3 turns total including purchase turn) -> mission completes!
    let empty = BTreeMap::new();
    let (s3, _) = crate::rules::resolve_turn(&s2, &empty);
    assert!(record(&s3, P0, slot).unwrap().active);
    let (s4, ev4) = crate::rules::resolve_turn(&s3, &empty);
    assert!(
        ev4.iter().any(|e| matches!(
            e,
            Event::MissionCompleted { player, chapter, route, .. }
                if *player == P0 && *chapter == slot.chapter && *route == slot.route
        )),
        "expected MissionCompleted after 3 turns held: {ev4:?}"
    );
    assert!(record(&s4, P0, slot).unwrap().done.is_some());
}

/// One purchase counts for one mission only: when both "Climb in by night" (3-1, Take) and
/// "Buy back the hill town" (3-2, Buy) are active, buying a city named by 3-1 credits 3-1 and
/// leaves 3-2's Buy count at 0 (#5379).
#[test]
fn one_purchase_does_not_pay_both_take_and_buy_missions() {
    let mut s = test_game(&[
        (Faction::Byzantium, 0),
        (Faction::Germany, 1),
        (Faction::Rome, 2),
    ]);
    let cap = found(&mut s, P0, at(4, 4));
    let host_a = found(&mut s, P0, at(8, 4));
    let host_b = found(&mut s, P0, at(8, 8));
    let _ger_cap = found(&mut s, P1, at(16, 10));
    let target_city = found(&mut s, P1, at(12, 4));
    let _rom_cap = found(&mut s, PlayerId(2), at(4, 14));
    let b_pos = at(10, 4);
    let g_pos = at(11, 4);
    {
        let t = s.map.get_mut(b_pos).unwrap();
        t.owner = Some(P0);
        t.city = Some(host_a);
    }
    {
        let t = s.map.get_mut(g_pos).unwrap();
        t.owner = Some(P1);
        t.city = Some(target_city);
    }
    open_age(&mut s, 4);
    for p in 0..s.players.len() {
        for i in 0..s.map.len() {
            s.players[p].explored.set(i);
        }
    }
    let teams: Vec<TeamId> = s.teams();
    let mut d = DiplomacyState::new(teams.iter().copied());
    for a in &teams {
        for b in teams.iter().filter(|b| *b > a) {
            d.meet(*a, *b);
        }
    }
    s.diplomacy = Some(d);
    s.player_mut(P0).gold = 5000;
    s.player_mut(P0).is_human = true;
    // Unlock chapter 3 by marking chapter 2 done.
    let ch2 = Slot::new(2, 1).unwrap();
    let mut done_ch2 = fresh_record(&s, P0, &s.cities[&cap], ch2.mission(Faction::Byzantium));
    done_ch2.active = false;
    done_ch2.done = Some(1);
    done_ch2.scoring = true;
    s.player_mut(P0).missions.insert(ch2.key(), done_ch2);

    let take_slot = Slot::new(3, 1).unwrap();
    let buy_slot = Slot::new(3, 2).unwrap();
    assert_eq!(
        take_slot.mission(Faction::Byzantium).name,
        "Climb in by night"
    );
    assert_eq!(
        buy_slot.mission(Faction::Byzantium).name,
        "Buy back the hill town"
    );

    // Turn 1: begin both 3-1 (in host_a, within 5 of rival land) and 3-2 (in host_b, provincial).
    let mut start_orders = BTreeMap::new();
    start_orders.insert(
        P0,
        vec![
            Order::PursueMission {
                chapter: take_slot.chapter,
                route: take_slot.route,
                city: Some(host_a),
                target: None,
            },
            Order::PursueMission {
                chapter: buy_slot.chapter,
                route: buy_slot.route,
                city: Some(host_b),
                target: None,
            },
        ],
    );
    let (s1, _) = crate::rules::resolve_turn(&s, &start_orders);
    let take_rec = record(&s1, P0, take_slot).expect("3-1 active");
    let buy_rec = record(&s1, P0, buy_slot).expect("3-2 active");
    assert!(take_rec.active && buy_rec.active);
    assert!(
        take_rec.targets.iter().any(|t| t.city == target_city),
        "target city named by 3-1: {:?}",
        take_rec.targets
    );

    // Turn 2: buy target_city. Only 3-1 should credit it; 3-2's Buy count stays 0.
    let mut buy_orders = BTreeMap::new();
    buy_orders.insert(P0, vec![Order::BuyCity { city: target_city }]);
    let (s2, _) = crate::rules::resolve_turn(&s1, &buy_orders);
    let take_after = record(&s2, P0, take_slot).expect("3-1 still active (needs veterans)");
    let buy_after = record(&s2, P0, buy_slot).expect("3-2 still active");
    assert!(
        take_after
            .targets
            .iter()
            .any(|t| t.city == target_city && t.done),
        "3-1 Take target should be done: {:?}",
        take_after.targets
    );
    assert_eq!(
        buy_after.counts[0], 0,
        "3-2 Buy count must not double-count a city credited to 3-1"
    );
}

#[test]
fn byzantium_tree_text_reports_four_combat_missions_and_buy_wording() {
    let tree = text::tree(Faction::Byzantium);
    let combat: Vec<&str> = tree
        .missions
        .iter()
        .filter(|m| m.fights)
        .map(|m| m.name)
        .collect();
    assert_eq!(
        combat,
        vec![
            "Break the great siege",
            "Hold the Danube fort",
            "Settle for a share",
            "Throw them off the pass",
        ]
    );
    let carthage = tree
        .missions
        .iter()
        .find(|m| m.name == "Win back Carthage")
        .unwrap();
    assert!(
        carthage.deeds[0].starts_with("Take or buy ")
            && carthage.deeds[0].ends_with("and still own it at Peace"),
        "{}",
        carthage.deeds[0]
    );
}

/// One capture pays one mission, and one city pays once in each War.
#[test]
fn a_city_is_credited_once_in_each_war() {
    let mut f = field();
    f.s.player_mut(P0).mission_cities.insert(f.near, 1);
    let named = |s: &GameState| names(&hand_made(s, f.town, &[NEAREST]).0);
    assert_eq!(named(&f.s), [f.far]);
    // In a later War it may be named again, but only when nothing else is known.
    set_war(&mut f.s, P1, Some(2));
    assert_eq!(named(&f.s), [f.far]);
    f.s.cities.remove(&f.far);
    assert_eq!(named(&f.s), [f.near]);
    set_war(&mut f.s, P1, Some(1));
    assert!(named(&f.s).is_empty());
}

#[test]
fn holding_giving_back_and_keeping_follow_the_war() {
    let f = field();
    let run = |deeds: &[Deed]| {
        let (mut r, m) = began(&f, deeds);
        let mut s = f.s.clone();
        let fell = seize(&mut s, f.near);
        tend(&s, &mut r, &m, &[fell]);
        assert!(!r.targets[0].done, "{deeds:?}: nothing yet");
        (s, r, m)
    };
    // Three turns running, the turn it falls included.
    let (mut s, mut r, m) = run(&[take(Aim::Nearest, 1, Terms::Hold(3))]);
    for done in [false, true] {
        s.turn += 1;
        tend(&s, &mut r, &m, &[]);
        assert_eq!(r.targets[0].done, done);
    }
    // Yours at Peace.
    let (mut s, mut r, m) = run(&[take(Aim::Nearest, 1, Terms::Keep)]);
    set_war(&mut s, P1, None);
    s.cities.get_mut(&f.near).unwrap().occupied_from = None;
    tend(&s, &mut r, &m, &[]);
    assert!(r.targets[0].done, "kept");
    // Its owner's again at Peace.
    let (mut s, mut r, m) = run(&[take(Aim::Nearest, 1, Terms::Return)]);
    set_war(&mut s, P1, None);
    let c = s.cities.get_mut(&f.near).unwrap();
    (c.owner, c.occupied_from) = (P1, None);
    tend(&s, &mut r, &m, &[]);
    assert!(r.targets[0].done, "given back");
}

#[test]
fn hold_deed_progress_reports_turns_held_until_done() {
    let f = field();
    let deed = take(Aim::Nearest, 1, Terms::Hold(3));
    let (mut r, m) = began(&f, &[deed]);
    let mut s = f.s.clone();

    // Before taking any named city: 0 of 3 hold turns.
    let d = progress(&s, P0, &r, 0, deed, None);
    assert_eq!(
        (d.have, d.need, d.done, d.total),
        (0, 1, false, Some((0, 3)))
    );

    // Capture on turn T; next turn shows 1/3, the turn after shows 2/3.
    let fell = seize(&mut s, f.near);
    tend(&s, &mut r, &m, &[fell]);
    s.turn += 1;
    let d = progress(&s, P0, &r, 0, deed, None);
    assert_eq!(
        (d.have, d.need, d.done, d.total),
        (0, 1, false, Some((1, 3)))
    );

    // A second target captured later does not pull the hold count down; max wins.
    let second = seize(&mut s, f.far);
    tend(&s, &mut r, &m, &[second]);
    s.turn += 1;
    let d = progress(&s, P0, &r, 0, deed, None);
    assert_eq!(
        (d.have, d.need, d.done, d.total),
        (0, 1, false, Some((2, 3)))
    );

    // Losing both held cities resets the hold bar back to 0/3.
    let mut lost_s = s.clone();
    let mut lost_r = r.clone();
    for cid in [f.near, f.far] {
        let c = lost_s.cities.get_mut(&cid).unwrap();
        (c.owner, c.occupied_from) = (P1, None);
    }
    tend(&lost_s, &mut lost_r, &m, &[]);
    lost_s.turn += 1;
    let d = progress(&lost_s, P0, &lost_r, 0, deed, None);
    assert_eq!(
        (d.have, d.need, d.done, d.total),
        (0, 1, false, Some((0, 3)))
    );

    // Finishing the 3rd turn marks the deed done and clears `total`.
    tend(&s, &mut r, &m, &[]);
    s.turn += 1;
    let d = progress(&s, P0, &r, 0, deed, None);
    assert_eq!((d.have, d.need, d.done, d.total), (1, 1, true, None));

    // Plain `Terms::Taken` is a one-step deed with `total: None`.
    let plain = take(Aim::Nearest, 1, Terms::Taken);
    let (r_plain, _) = began(&f, &[plain]);
    assert_eq!(progress(&f.s, P0, &r_plain, 0, plain, None).total, None);

    // `Terms::Keep` and `Terms::Return` advance from 0/2 to 1/2 once a named city is taken.
    for terms in [Terms::Keep, Terms::Return] {
        let d_take = take(Aim::Nearest, 1, terms);
        let (mut r_t, m_t) = began(&f, &[d_take]);
        let mut s_t = f.s.clone();
        assert_eq!(
            progress(&s_t, P0, &r_t, 0, d_take, None).total,
            Some((0, 2)),
            "{terms:?} before capture"
        );
        let fell = seize(&mut s_t, f.near);
        tend(&s_t, &mut r_t, &m_t, &[fell]);
        s_t.turn += 1;
        assert_eq!(
            progress(&s_t, P0, &r_t, 0, d_take, None).total,
            Some((1, 2)),
            "{terms:?} after capture"
        );
    }

    // `Terms::Triumph` advances 0/3 -> 1/3 (taken in War) -> 2/3 (at Peace, marching home) -> done.
    let triumph = take(Aim::Nearest, 1, Terms::Triumph);
    let (mut r_tr, m_tr) = began(&f, &[triumph]);
    let mut s_tr = f.s.clone();
    assert_eq!(
        progress(&s_tr, P0, &r_tr, 0, triumph, None).total,
        Some((0, 3))
    );
    let fell = seize(&mut s_tr, f.near);
    let near_pos = s_tr.cities[&f.near].pos;
    let victor = crate::game::spawn_unit(&mut s_tr, P0, UnitKind::Spearman, near_pos);
    tend(&s_tr, &mut r_tr, &m_tr, &[fell]);
    s_tr.turn += 1;
    assert_eq!(
        progress(&s_tr, P0, &r_tr, 0, triumph, None).total,
        Some((1, 3))
    );
    set_war(&mut s_tr, P1, None);
    tend(&s_tr, &mut r_tr, &m_tr, &[]);
    s_tr.turn += 1;
    assert_eq!(
        progress(&s_tr, P0, &r_tr, 0, triumph, None).total,
        Some((2, 3))
    );
    s_tr.units.get_mut(&victor).unwrap().pos = home(&s_tr, P0).unwrap().pos;
    tend(&s_tr, &mut r_tr, &m_tr, &[]);
    let d = progress(&s_tr, P0, &r_tr, 0, triumph, None);
    assert_eq!((d.done, d.total), (true, None));
}

/// In every people's tree: an occupied city counts at once where the mission only takes it, after
/// its turns where it holds it, and never before Peace where it asks for more.
#[test]
fn an_occupied_city_counts_only_for_taking_and_holding_in_every_tree() {
    let mut seen = [0; 3];
    for faction in Faction::ALL {
        for slot in Slot::all() {
            let deeds = slot.mission(faction).deeds;
            let Some(&deed) = deeds.iter().find(|d| matches!(d, Deed::Take { .. })) else {
                continue;
            };
            let Deed::Take { aim, cities, terms } = deed else {
                unreachable!()
            };
            let mut f = field();
            if aim == Aim::Lost {
                for c in [f.near, f.far] {
                    f.s.cities.get_mut(&c).unwrap().founder = P0;
                }
            }
            let (mut r, m) = began(&f, &[deed]);
            let mut s = f.s.clone();
            let falls: Vec<Event> = [f.near, f.far][..cities as usize]
                .iter()
                .map(|c| seize(&mut s, *c))
                .collect();
            tend(&s, &mut r, &m, &falls);
            for turn in 1..=6 {
                let done = r.targets.iter().filter(|t| t.done).count() == cities as usize;
                let counts = match terms {
                    Terms::Taken => true,
                    Terms::Hold(n) => turn >= n,
                    Terms::Keep | Terms::Return | Terms::Triumph => false,
                };
                assert_eq!(done, counts, "{faction:?} {deed:?}, turn {turn}");
                s.turn += 1;
                tend(&s, &mut r, &m, &[]);
            }
            seen[match terms {
                Terms::Taken => 0,
                Terms::Hold(_) => 1,
                _ => 2,
            }] += 1;
        }
    }
    assert!(seen.iter().all(|n| *n > 0), "{seen:?}");
}

/// Military units on every land side of `city`.
fn surround(s: &mut GameState, city: CityId) -> Vec<UnitId> {
    let sides = s.cities[&city].pos.neighbors();
    let mut out = Vec::new();
    for h in sides {
        if s.map.get(h).is_some() {
            out.push(crate::game::spawn_unit(s, P0, UnitKind::Spearman, h));
        }
    }
    out
}

/// A ring belongs to the city it closed around: it never pays for another named city, and it
/// outlives a change to one.
#[test]
fn a_ring_belongs_to_one_city() {
    let deeds = [Deed::Ring(3), NEAREST];
    let ringed = |r: &MissionRecord| -> Vec<CityId> {
        r.targets
            .iter()
            .filter(|t| t.ringed)
            .map(|t| t.city)
            .collect()
    };
    let mut f = field();
    let (mut r, m) = began(&f, &deeds);
    let army = surround(&mut f.s, f.near);
    tend(&f.s, &mut r, &m, &[]);
    assert_eq!(ringed(&r), [f.near]);
    assert!(progress(&f.s, P0, &r, 0, deeds[0], None).done);
    // The army marches away: the ring has been closed.
    for u in army {
        f.s.units.remove(&u);
    }
    // The other named city falls with no ring round it: that earns nothing.
    let (mut s, mut other) = (f.s.clone(), r.clone());
    let taken = seize(&mut s, f.far);
    tend(&s, &mut other, &m, &[taken]);
    assert!(other.targets.iter().all(|t| t.taken.is_none() && !t.done));
    assert!(!progress(&s, P0, &other, 1, deeds[1], None).done);
    // The other named city is destroyed: the first ring stands, and its city still counts.
    f.s.cities.remove(&f.far);
    tend(&f.s, &mut r, &m, &[]);
    assert_eq!(ringed(&r), [f.near]);
    let taken = seize(&mut f.s, f.near);
    tend(&f.s, &mut r, &m, &[taken]);
    for (i, d) in deeds.iter().enumerate() {
        assert!(progress(&f.s, P0, &r, i, *d, None).done);
    }
}

#[test]
fn a_triumph_brings_the_victor_home() {
    let mut f = field();
    let (mut r, m) = began(&f, &[take(Aim::Nearest, 1, Terms::Triumph)]);
    let pos = f.s.cities[&f.near].pos;
    let victor = crate::game::spawn_unit(&mut f.s, P0, UnitKind::Spearman, pos);
    let fell = seize(&mut f.s, f.near);
    // Peace hands the city back the very turn it falls.
    set_war(&mut f.s, P1, None);
    let c = f.s.cities.get_mut(&f.near).unwrap();
    (c.owner, c.occupied_from) = (P1, None);
    tend(&f.s, &mut r, &m, &[fell]);
    assert_eq!(r.targets[0].captor, Some(victor));
    assert!(!r.targets[0].done);
    f.s.units.get_mut(&victor).unwrap().pos = at(4, 5);
    tend(&f.s, &mut r, &m, &[]);
    assert!(r.targets[0].done);
}

/// Somebody else's army that drives a garrison out of your city earns you nothing.
#[test]
fn a_lost_city_freed_by_others_does_not_count() {
    let mut f = field();
    let home = found(&mut f.s, P0, at(16, 4));
    let c = f.s.cities.get_mut(&home).unwrap();
    (c.owner, c.occupied_from) = (P1, Some(P0));
    let (start, m) = began(&f, &[take(Aim::Lost, 1, Terms::Hold(2))]);
    assert_eq!(names(&start), [home]);
    assert!(start.targets[0].own);
    let c = f.s.cities.get_mut(&home).unwrap();
    (c.owner, c.occupied_from) = (P0, None);
    let pos = c.pos;
    let freed_by = |by| Event::CityLiberated {
        city: home,
        from: P1,
        to: P0,
        at: pos,
        by,
    };
    let freed = freed_by(None);
    let mut r = start.clone();
    tend(&f.s, &mut r, &m, std::slice::from_ref(&freed));
    assert!(!names(&r).contains(&home), "freed by others");
    // Fought for by this empire, it still has to be held.
    let assault = |who| Event::Battle {
        attacker: UnitId(900).into(),
        attacker_owner: who,
        defender: Defender::City {
            city: home,
            owner: P1,
        },
        at: pos,
        attacker_at: None,
        attacker_strength: Default::default(),
        defender_strength: Default::default(),
        damage_to_attacker: 0,
        damage_to_defender: 0,
        attacker_roll: 0,
        defender_roll: 0,
        attacker_hp_after: 0,
        defender_hp_after: 0,
        ranged: false,
        air_strike: false,
        meeting: false,
        defender_leaving: false,
        support_shared: 0,
        support_reply: 0,
        garrison_loss: 0,
    };
    let mut r = start.clone();
    tend(&f.s, &mut r, &m, &[assault(PlayerId(2)), freed.clone()]);
    assert!(!names(&r).contains(&home));
    // An ally that marches in frees it, whoever wore the garrison down (#4135).
    let mut r = start.clone();
    let ally = freed_by(Some(PlayerId(2)));
    tend(&f.s, &mut r, &m, &[assault(P0), ally]);
    assert!(!names(&r).contains(&home));
    let mut r = start;
    tend(&f.s, &mut r, &m, &[assault(P0), freed]);
    assert_eq!(names(&r), [home]);
    assert!(!r.targets[0].done, "the hold is still to come");
    f.s.turn += 1;
    tend(&f.s, &mut r, &m, &[]);
    assert!(r.targets[0].done);
}

/// Rivals read a name only of a city they know, of an empire they have met, wanted by one they
/// have met. Nobody else reads how far it is.
#[test]
fn a_rival_sees_the_name_and_nothing_more() {
    let mut f = field();
    let (mut r, _) = began(&f, &[NEAREST]);
    r.targets.truncate(1);
    r.targets[0].taken = Some(1);
    let see = |s: &GameState, p| targets::views(s, p, P0, Aim::Nearest, &r.targets, None);
    assert_eq!(see(&f.s, P0)[0].taken, Some(1));
    for p in [P1, PlayerId(2)] {
        let v = see(&f.s, p);
        assert_eq!((v[0].city, v[0].taken, v[0].done), (f.near, None, false));
    }
    // The owner is always warned; a third empire only when it has met both and knows the city.
    let (a, b) = (f.s.team_of(P0), f.s.team_of(PlayerId(2)));
    let mut unmet = f.s.clone();
    unmet
        .diplomacy
        .as_mut()
        .unwrap()
        .contacts
        .as_mut()
        .unwrap()
        .retain(|pair| *pair != (a, b) && *pair != (b, a));
    assert!(see(&unmet, PlayerId(2)).is_empty());
    let i = f.s.map.index(f.s.cities[&f.near].pos).unwrap();
    forget(&mut f.s, 2, i);
    assert!(see(&f.s, PlayerId(2)).is_empty());
    assert_eq!(see(&f.s, P1).len(), 1);
}

/// Taking Constantinople meets a mission that asks to keep it, the same turn.
/// A named town that turns barbarian is gone.
#[test]
fn the_fall_of_constantinople_settles_the_cities_a_mission_names() {
    let mut f = field();
    f.s.players[1].faction = Faction::Byzantium;
    for (id, capital) in [(f.far, true), (f.near, false)] {
        let c = f.s.cities.get_mut(&id).unwrap();
        // A later capital: to keep, a first one is named only when asked for.
        (c.is_capital, c.original_capital) = (capital, false);
    }
    // Nobody is left to take it back at Peace, so no mission asks for that.
    let (r, _) = hand_made(&f.s, f.town, &[take(Aim::Nearest, 1, Terms::Return)]);
    assert!(!names(&r).contains(&f.far));

    let (mut r, m) = began(&f, &[take(Aim::Nearest, 1, Terms::Keep)]);
    let (mut both, two) = began(&f, &[take(Aim::Nearest, 2, Terms::Keep)]);
    assert_eq!(names(&r), [f.near, f.far]);
    assert_eq!(names(&both), [f.near, f.far]);
    f.s.cities.get_mut(&f.far).unwrap().hp = 0;
    let gate = f.s.cities[&f.far].pos;
    let unit = crate::game::spawn_unit(&mut f.s, P0, UnitKind::Spearman, gate.neighbor(3));
    f.s.units.get_mut(&unit).unwrap().goto = Some(gate);
    let (mut next, events) = crate::resolve_turn(&f.s, &BTreeMap::new());
    // Missions are judged before the turn number moves on.
    next.turn = f.s.turn;
    assert!(!next.player(P1).alive);
    let news = tend(&next, &mut r, &m, &events);
    assert_eq!(names(&r), [f.far]);
    assert!(r.targets[0].done);
    assert!(
        news.is_empty(),
        "it is done, so the spare no longer matters"
    );
    // One that needs both has lost the town.
    let news = tend(&next, &mut both, &two, &events);
    assert_eq!(names(&both), [f.far]);
    assert_eq!(news.len(), 1);
    assert_eq!((news[0].0.city, news[0].1), (f.near, Retarget::Gone));
}

#[test]
fn craftsmen_need_one_chosen_observed_forge_and_never_switch() {
    let Field {
        mut s, near, far, ..
    } = field();
    s.player_mut(P0).faction = Faction::Mongols;
    open_age(&mut s, 5);
    let home = home(&s, P0).unwrap().id;
    let x = slot(3, 2);
    let check = |s: &GameState, target| check_order(s, s, P0, 3, 2, Some(home), target);
    for (city, building) in [(near, BuildingKind::Forge), (far, BuildingKind::Factory)] {
        s.cities.get_mut(&city).unwrap().buildings.insert(building);
    }
    assert!(check(&s, Some(near)).unwrap_err().contains("Forge"));
    crate::visibility::reveal_all_to_team(&mut s, P0);
    assert!(check(&s, None).is_err());
    assert!(check(&s, Some(home)).is_err());
    assert!(check(&s, Some(near)).is_ok());
    assert!(check(&s, Some(far)).is_ok());
    let seen = s.clone();
    apply_order(
        &mut s,
        &seen,
        P0,
        3,
        2,
        Some(home),
        Some(far),
        None,
        &mut Vec::new(),
    );
    s.cities
        .get_mut(&far)
        .unwrap()
        .buildings
        .remove(&BuildingKind::Factory);
    crate::visibility::reveal_all_to_team(&mut s, P0);
    s.turn += 1;
    let capture = seize(&mut s, near);
    update(&mut s, &mut vec![capture]);
    let record = record(&s, P0, x).unwrap();
    assert_eq!(names(record), vec![far]);
    assert!(record.targets[0].taken.is_none());
}

#[test]
fn only_our_completed_occupation_fires_count() {
    let Field {
        mut s, near, far, ..
    } = field();
    s.player_mut(P0).faction = Faction::Mongols;
    s.setup.legacy_all_war = false;
    let x = slot(2, 2);
    let capital = home(&s, P0).unwrap().id;
    begin(&mut s, x, capital);
    let _ = seize(&mut s, near);
    let _ = seize(&mut s, far);
    assert!(!can_burn(&s, &s.cities[&far]));
    let city = s.cities.get_mut(&near).unwrap();
    city.population = 2;
    city.razing = true;
    let pos = city.pos;
    crate::game::spawn_unit(&mut s, P0, UnitKind::Spearman, pos);
    let tick = |s: &mut GameState| {
        let mut events = Vec::new();
        crate::rules::cities::process_razing(s, &mut events);
        update(s, &mut events);
    };
    tick(&mut s);
    let r = record(&s, P0, x).unwrap();
    assert_eq!((r.counts[0], r.fires[&near]), (0, 1));
    let saved = serde_json::to_string(r).unwrap();
    assert_eq!(serde_json::from_str::<MissionRecord>(&saved).unwrap(), *r);
    s.cities.get_mut(&near).unwrap().razing = false;
    tick(&mut s);
    assert_eq!(record(&s, P0, x).unwrap().fires[&near], 1);
    for owner in [P1, P0] {
        let mut lost = s.clone();
        let city = lost.cities.get_mut(&near).unwrap();
        city.owner = owner;
        city.occupied_from = None;
        update(&mut lost, &mut Vec::new());
        assert!(record(&lost, P0, x).unwrap().fires.is_empty());
        assert_eq!(record(&lost, P0, x).unwrap().counts[0], 0);
    }
    let mut teammate = s.clone();
    teammate.players[1].team = teammate.team_of(P0);
    assert!(!can_burn(&teammate, &teammate.cities[&near]));
    set_war(&mut s, P1, None);
    assert!(!can_burn(&s, &s.cities[&near]));
    set_war(&mut s, P1, Some(1));
    s.cities.get_mut(&near).unwrap().razing = true;
    tick(&mut s);
    assert!(!s.cities.contains_key(&near));
    let r = record(&s, P0, x).unwrap();
    assert!(r.fires.is_empty());
    assert_eq!(r.counts[0], 2);
}
