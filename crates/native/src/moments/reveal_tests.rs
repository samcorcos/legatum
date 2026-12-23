//! What is shown once (a unit, a natural wonder, a raid), and every point your team scores.

use super::tests::{moments, views};
use super::*;
use legatum_core::wonders::Wonder;
use legatum_core::{UnitId, UnitKind};

/// Egypt (you) and Rome, a turn apart.
fn setup() -> (PlayerView, PlayerView, PlayerId) {
    let (mut view, _, rival) = views();
    view.turn = 12;
    let mut before = view.clone();
    before.turn = 11;
    (before, view, rival)
}

fn has(path: &str) {
    let app = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app");
    let name = path
        .strip_prefix("../wonders/")
        .expect("a wonder's painting");
    assert!(app.join("public/wonders").join(name).is_file(), "{path}");
}

fn texts(m: &Moment) -> Vec<&str> {
    m.lines.iter().map(String::as_str).collect()
}

#[test]
fn a_first_unit_of_a_kind_is_introduced_once() {
    let (before, mut view, rival) = setup();
    let me = view.me;
    let mut unit = view.units.iter().find(|u| u.owner == me).unwrap().clone();
    (unit.id, unit.kind) = (UnitId(9001), UnitKind::Archer);
    let at = unit.pos;
    view.units.push(unit);
    let built = |owner| Event::ProductionCompleted {
        city: view.cities[0].id,
        owner,
        item: ProductionItem::Unit {
            unit: UnitKind::Archer,
        },
    };
    let mut seen = Seen::opened(&before, &[], false);
    let out = super::moments(&before, &view, &[built(rival)], &mut seen);
    assert!(out.is_empty(), "a rival's unit");
    let out = super::moments(&before, &view, &[built(me), built(me)], &mut seen);
    assert_eq!(out.len(), 1);
    let m = &out[0];
    assert_eq!(
        (m.kind, m.kicker.as_str(), m.title.as_str()),
        ("unit", "New unit", "Chariot Archer")
    );
    assert_eq!(m.facts[1].text, "3 moves");
    assert!(m.film.is_some() && m.figure.as_ref().is_some_and(|f| f.unit));
    assert_eq!((m.at, m.later_action), (Some(at), Some("guide")));
    assert!(super::moments(&before, &view, &[built(me)], &mut seen).is_empty());
    // The save keeps it, under the web's own key; the units a game opens with are never introduced.
    assert!(seen.units.contains("0:chariot-archer"));
    let kept: Vec<String> = seen.units.iter().cloned().collect();
    assert_eq!(Seen::opened(&before, &kept, false), seen);
    assert!(
        Seen::opened(&view, &["0:nonsense".into()], false)
            .units
            .contains("0:chariot-archer")
    );
    assert!(
        !Seen::opened(&view, &["0:nonsense".into()], false)
            .units
            .contains("0:nonsense")
    );
}

#[test]
fn a_natural_wonder_is_revealed_with_its_reward_or_who_came_first() {
    let (mut before, mut view, rival) = setup();
    let i = view.tiles.iter().position(|t| t.explored).unwrap();
    let at = Hex::from_offset(i as i32 % view.width, i as i32 / view.width);
    before.tiles[i].explored = false;
    view.tiles[i].wonder = Some(Wonder::MountFuji);
    assert!(
        moments(&before, &view, &[]).is_empty(),
        "unclaimed: a strip"
    );
    view.tiles[i].wonder_found = true;
    let found = |owner| Event::WonderDiscovered {
        owner,
        at,
        wonder: Wonder::MountFuji,
        gold: 0,
        science: 50,
    };
    let bonus = "The city that owns this tile gets +25% Science. It scores no VP.";
    let out = moments(&before, &view, &[found(view.me)]);
    assert_eq!(out.len(), 1);
    assert_eq!(
        (out[0].kind, out[0].title.as_str()),
        ("natural", "Mount Fuji")
    );
    assert_eq!(texts(&out[0]), ["+50 stored Science", bonus]);
    let late = moments(&before, &view, &[found(rival)]);
    assert_eq!(texts(&late[0])[0], "Another empire found it first.");
    assert!(moments(&view, &view, &[]).is_empty(), "a game just opened");
    for w in Wonder::ALL {
        has(&reveals::painting(w));
        view.tiles[i].wonder = Some(w);
        assert!(moments(&before, &view, &[])[0].film.is_some(), "{w:?}");
    }
}

#[test]
fn the_first_raid_plays_its_film_once() {
    let (before, view, _) = setup();
    let home = view.cities.iter().find(|c| c.owner == view.me).unwrap();
    let looted = [Event::CityLooted {
        city: home.id,
        owner: view.me,
        at: home.pos,
        gold: 40,
        population_lost: 1,
    }];
    let mut seen = Seen::default();
    let out = super::moments(&before, &view, &looted, &mut seen);
    assert_eq!((out.len(), out[0].kind), (1, "raid"));
    assert!(out[0].film.is_some());
    assert!(super::moments(&before, &view, &looted, &mut seen).is_empty());
}

#[test]
fn every_point_is_told_and_counts_up() {
    let (mut before, mut view, rival) = setup();
    let (me, team) = (view.me, view.team);
    let set = |v: &mut PlayerView, vp| {
        v.standings.iter_mut().find(|s| s.team == team).unwrap().vp = vp;
    };
    set(&mut before, 1);
    set(&mut view, 5);
    let paid = |player| Event::EraObjectiveScored {
        player,
        era: 2,
        slot: 0,
        objective: "Tribute: pay 320 Gold".into(),
        vp: 1,
        how: "Gave up all its Iron for 30 turns".into(),
    };
    let capital = Event::CapitalTaken {
        captor: me,
        capital: view.cities[0].id,
        name: "Rome".into(),
    };
    let out = moments(&before, &view, &[paid(rival), paid(me), capital]);
    let told: Vec<_> = out
        .iter()
        .map(|m| {
            let vp = m.vp.as_ref().unwrap();
            (m.kind, m.title.as_str(), vp.gained, vp.have)
        })
        .collect();
    // Two of the five no event explains.
    let want = [
        ("vp", "Tribute", 1, 2),
        ("vp", "Rome", 1, 3),
        ("vp", "VP scored", 2, 5),
    ];
    assert_eq!(told, want);
    assert!(texts(&out[0])[0].ends_with("card. You gave up all your Iron for 30 turns."));
    assert_eq!(texts(&out[0])[1], "Kept for good. Nobody can take it.");
    assert!(texts(&out[1])[0].starts_with("You took Rome, "));
    assert!(out.iter().all(|m| m.next.is_some()));
    // At the target it says how the game ends from here.
    let target = view
        .standings
        .iter()
        .find(|s| s.team == team)
        .unwrap()
        .target;
    set(&mut before, target);
    set(&mut view, target + 1);
    let out = moments(&before, &view, &[paid(me)]);
    let hold = format!("You hold {target} VP. Keep it to win.");
    assert_eq!(texts(&out[0]).last(), Some(&hold.as_str()));
    // A view compared with itself says nothing.
    assert!(moments(&view, &view, &[]).is_empty());
}

/// Every faction's goal has its own words, and none is empty.
#[test]
fn every_goal_says_how_it_was_met() {
    let (before, view, _) = setup();
    for faction in Faction::ALL {
        for again in [false, true] {
            let done = Event::FactionGoalCompleted {
                player: view.me,
                faction,
                vp: 2,
                again,
            };
            let out = moments(&before, &view, &[done]);
            assert_eq!(out.len(), 1, "{faction:?}");
            assert!(
                out[0].lines.len() == 2 && texts(&out[0])[0].starts_with("You "),
                "{faction:?}"
            );
        }
    }
}

/// A rival's win has its leader's portrait; your own does not.
#[test]
fn a_defeat_shows_who_won() {
    let (_, mut view, rival) = setup();
    view.finished = true;
    let rome = view.players.iter().find(|p| p.id == rival).unwrap().team;
    view.winner = Some(rome);
    let m = end_moment(&view, None);
    assert_eq!((m.kind, m.people.as_deref()), ("defeat", Some("Rome")));
    assert_eq!(m.standings[0].people.as_deref(), Some("Rome"));
    view.winner = Some(view.team);
    assert_eq!(end_moment(&view, None).people, None);
}
