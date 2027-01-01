//! Limited wars: a city an army only occupies hosts no mission and is not one of the empire's own
//! for any mission or great deed before a Peace gives it to the occupier. Taking and holding it
//! for a `Take` do count (`named.rs`).
use super::*;
use crate::goals;
use crate::limited_wars::owned_cities;

type Build = fn(&mut GameState, CityId);

const ORDER: [Hold; 4] = [Hold::Rival, Hold::Occupied, Hold::Rival, Hold::Kept];

/// Who has the city: P1, P0's army alone, or P0 by a Peace.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hold {
    Rival,
    Occupied,
    Kept,
}

fn hold(s: &mut GameState, city: CityId, how: Hold) {
    let c = s.cities.get_mut(&city).unwrap();
    let owner = if how == Hold::Rival { P1 } else { P0 };
    c.owner = owner;
    c.occupied_from = (how == Hold::Occupied).then_some(P1);
    for t in s.map.tiles.iter_mut().filter(|t| t.city == Some(city)) {
        t.owner = Some(owner);
    }
}

fn people(f: Faction) -> (GameState, CityId, CityId) {
    let (mut s, capital, town) = game();
    s.player_mut(P0).faction = f;
    (s, capital, town)
}

#[test]
fn an_occupied_city_never_offers_a_mission_start_even_if_another_mission_moves() {
    let (mut s, _, town) = game();
    hold(&mut s, town, Hold::Occupied);
    let view = crate::view::player_view(&s, P0);
    for m in view
        .missions
        .iter()
        .filter(|m| m.player == P0 && m.chapter == 1)
    {
        let city = m.cities.iter().find(|c| c.city == town).unwrap();
        assert!(city.blocker.is_some() && city.deeds.is_empty());
    }
}

#[test]
fn a_road_to_an_occupied_city_links_nothing() {
    let (mut s, capital, town) = people(Faction::Switzerland);
    crate::roads::connect(&mut s.map, at(4, 4), &[at(12, 4)]);
    let x = Slot::all()
        .find(|x| {
            let deeds = x.mission(Faction::Switzerland).deeds;
            deeds.iter().any(|d| matches!(d, Deed::Link(_)))
        })
        .unwrap();
    let m = x.mission(Faction::Switzerland);
    let r = fresh_record(&s, P0, &s.cities[&capital], m);
    for how in ORDER {
        hold(&mut s, town, how);
        let now = progress(&s, P0, &r, 0, Deed::Link(1), None).done;
        assert_eq!(now, how == Hold::Kept, "{how:?}");
    }
}

#[test]
fn a_lost_mission_scores_again_only_when_its_city_is_kept() {
    let (mut s, capital, town) = people(Faction::Russia);
    let x = slot(4, 1);
    finish(&mut s, x, town);
    let scoring = |s: &GameState| record(s, P0, x).unwrap().scoring;
    for how in ORDER {
        hold(&mut s, town, how);
        let mut events = Vec::new();
        update(&mut s, &mut events);
        assert_eq!(scoring(&s), how == Hold::Kept, "{how:?}");
        let again = |e: &Event| matches!(e, Event::MissionCompleted { again: true, .. });
        assert_eq!(events.iter().any(again), how == Hold::Kept, "{how:?}");
    }

    // The work begun again elsewhere goes on while the first city is only occupied.
    hold(&mut s, town, Hold::Rival);
    update(&mut s, &mut Vec::new());
    begin(&mut s, x, capital);
    let r = s.player_mut(P0).missions.get_mut(&x.key()).unwrap();
    r.done = Some(1);
    r.done_in = Some((town, "Town".into()));
    for (how, active) in [(Hold::Occupied, true), (Hold::Kept, false)] {
        hold(&mut s, town, how);
        update(&mut s, &mut Vec::new());
        assert_eq!(record(&s, P0, x).unwrap().active, active, "{how:?}");
    }
}

#[test]
fn a_great_deed_in_an_occupied_city_is_not_held() {
    let place: [(Faction, Build); 4] = [
        (Faction::Rome, |s, c| {
            s.player_mut(P0).colonia_city = Some(c)
        }),
        (Faction::Egypt, |s, c| s.player_mut(P0).tomb_city = Some(c)),
        (Faction::India, |s, c| {
            s.player_mut(P0).diwan_city = Some(c);
            let city = s.cities.get_mut(&c).unwrap();
            city.buildings.insert(BuildingKind::ImperialDiwan);
        }),
        (Faction::Mongols, |s, c| {
            s.player_mut(P0).hall_city = Some(c);
            let city = s.cities.get_mut(&c).unwrap();
            city.buildings.insert(BuildingKind::YamRelayStation);
        }),
    ];
    for (f, build) in place {
        let (mut s, _, town) = people(f);
        fixture::begin_great_deed(&mut s, P0);
        build(&mut s, town);
        assert!(goals::met(&s, P0), "{f:?}: built");
        for how in ORDER {
            hold(&mut s, town, how);
            let kept = how == Hold::Kept;
            assert_eq!(goals::met(&s, P0), kept, "{f:?} {how:?}");
            assert_eq!(goals::standing_city(&s, P0).is_some(), kept, "{f:?}");
            let v = goals::view(&s, P0).unwrap();
            assert_eq!(v.value >= v.target, kept, "{f:?} {how:?}: {}", v.label);
            let told = v.label.contains("is occupied");
            assert_eq!(told, how == Hold::Occupied, "{f:?} {how:?}: {}", v.label);
        }
    }
}

#[test]
fn occupied_cities_count_for_no_great_deed() {
    // Germany: neither a Foundry there nor the lack of one counts.
    let (mut s, _, town) = people(Faction::Germany);
    let city = s.cities.get_mut(&town).unwrap();
    city.buildings.insert(BuildingKind::Forge);
    for how in ORDER {
        hold(&mut s, town, how);
        assert_eq!(goals::factory_cities(&s, P0), i32::from(how == Hold::Kept));
    }

    // The Celts: the rite raises no camp there, and it needs none.
    let (mut s, capital, town) = people(Faction::Celts);
    for how in ORDER {
        hold(&mut s, town, how);
        let kept = how == Hold::Kept;
        assert_eq!(goals::wild_camp_cities(&s, P0), (0, 1 + i32::from(kept)));
        let plan = rules::barbarians::rite_plan(&s, P0);
        assert!(plan.iter().any(|(c, _)| *c == capital));
        assert_eq!(plan.iter().any(|(c, _)| *c == town), kept, "{how:?}");
    }

    // Egypt: the tomb rises in a city of its own, however large the occupied one is.
    let (mut s, capital, town) = people(Faction::Egypt);
    s.cities.get_mut(&capital).unwrap().is_capital = false;
    s.cities.get_mut(&town).unwrap().population = 20;
    for how in ORDER {
        hold(&mut s, town, how);
        let site = if how == Hold::Kept { town } else { capital };
        assert_eq!(goals::tomb_site(&s, P0), Some(site), "{how:?}");
    }
    hold(&mut s, town, Hold::Occupied);
    hold(&mut s, capital, Hold::Rival);
    assert_eq!(goals::tomb_site(&s, P0), None);
    assert_eq!(owned_cities(&s, P0).count(), 0);
}
