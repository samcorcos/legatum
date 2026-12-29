//! The strips: whose news they tell, in what words, how many, and that no line is told twice.

use super::strips::{Strip, Strips, strips};
use super::tests::views;
use super::*;
use legatum_core::diplomacy::{PeaceProposal, Relation, RelationState, TreatyKind};
use legatum_core::event_visibility::VisibleEvent;
use legatum_core::events::{FoodReward, RuinReward, TileContestRule};

fn told(before: &PlayerView, view: &PlayerView, events: &[Event], plates: &[Moment]) -> Strips {
    let events: Vec<_> = events.iter().cloned().map(VisibleEvent::Complete).collect();
    strips(before, view, &events, plates)
}

/// Egypt (you) and Rome, a turn apart.
fn setup() -> (PlayerView, PlayerView, PlayerId) {
    let (mut view, _, rival) = views();
    view.turn = 12;
    let mut before = view.clone();
    before.turn = 11;
    (before, view, rival)
}

fn words(s: &Strip) -> (&str, &str) {
    (&s.title, &s.line)
}

fn founded(view: &PlayerView, owner: PlayerId, name: &str) -> Event {
    Event::CityFounded {
        city: view.cities[0].id,
        owner,
        name: name.into(),
        at: view.cities[0].pos,
        veteran: false,
    }
}

#[test]
fn cities_camps_ruins_and_growth_are_strips() {
    let (before, mut view, rival) = setup();
    let me = view.me;
    let home = view.cities.iter_mut().find(|c| c.owner == me).unwrap();
    let (id, name, pos) = (home.id, home.name.clone(), home.pos);
    let unlocks = &mut home.detail.as_mut().unwrap().population_unlocks;
    unlocks.clear();
    unlocks.push(legatum_core::view::PopulationUnlock {
        population: 2,
        item: ProductionItem::Unit {
            unit: legatum_core::UnitKind::Settler,
        },
    });
    let one = |e: Event| {
        let mut s = told(&before, &view, &[e], &[]).shown;
        assert!(s.len() <= 1);
        s.pop()
    };
    let s = one(founded(&view, me, "Giza")).unwrap();
    assert_eq!(words(&s), ("Giza", "A new city is founded"));
    assert_eq!(
        (s.art.as_deref(), s.at, s.ms),
        (Some("celebrations/moment-founded-104.png"), Some(pos), 3500)
    );
    // A rival's city is not your moment.
    assert!(one(founded(&view, rival, "Ostia")).is_none());
    let mut bare = before.clone();
    bare.cities.retain(|c| c.owner != me);
    let s = told(&bare, &view, &[founded(&view, me, &name)], &[]);
    assert_eq!(s.shown[0].line, "Your first city is founded");
    assert_eq!(s.shown[0].ms, 5000);

    let camp = |unit, gold, food| Event::BarbarianCampCleared {
        camp: 1,
        at: pos,
        by: me,
        unit,
        gold,
        bombed: false,
        food,
    };
    let unit = Some(view.units[0].id);
    let s = one(camp(unit, 50, None)).unwrap();
    assert_eq!(words(&s), ("The raiders’ camp falls", "+50 Gold"));
    let food = FoodReward {
        city: Some(id),
        food: 30,
    };
    let s = one(camp(unit, 0, Some(food))).unwrap();
    assert_eq!(s.line, format!("+30 Food in {name}"));
    assert!(one(camp(None, 0, None)).is_none(), "borders grew over it");

    let grew = |population| Event::CityGrew {
        city: id,
        owner: me,
        population,
    };
    let s = one(grew(2)).unwrap();
    assert_eq!(s.title, format!("{name} grew to 2"));
    assert_eq!(s.line, "Unlocks Settler");
    assert!(one(grew(3)).is_none(), "growth that unlocks nothing");

    let s = one(Event::RuinExplored {
        unit: view.units[0].id,
        owner: me,
        at: pos,
        reward: RuinReward::Gold {
            amount: 40,
            balance: 40,
            affordable: None,
        },
    });
    assert_eq!(words(&s.unwrap()), ("The buried hoard", "+40 Gold"));
    let s = one(Event::TileBuyLost {
        city: id,
        owner: me,
        tile: pos,
        winner: rival,
        winner_city: id,
        rule: TileContestRule::Closer,
    });
    assert_eq!(
        s.unwrap().line,
        "Rome bought it the same turn, and its city is closer. You keep your Gold."
    );
}

/// A treaty: with whom, what its deal paid, and its other events counted as told.
#[test]
fn a_treaty_signed_is_one_strip() {
    let (before, view, rival) = setup();
    let team = view.team_of(rival);
    let me = view.team;
    let accepted = |kind| Event::ProposalAccepted {
        proposal: serde_json::from_value::<PeaceProposal>(serde_json::json!({
            "id": 1, "kind": kind, "from": team, "to": me, "proposer": rival,
            "created_turn": 10, "respond_by": 12, "relation_version": 1
        }))
        .unwrap(),
        effective_turn: 12,
    };
    let peace = Event::PeaceEstablished {
        relation: Relation {
            a: me.min(team),
            b: me.max(team),
            state: RelationState::Peace,
            effective_turn: 12,
            guarantee_until: 22,
            version: 2,
            security: None,
            war_id: None,
            declarers: Vec::new(),
        },
    };
    let s = told(
        &before,
        &view,
        &[accepted(TreatyKind::Peace), peace.clone()],
        &[],
    );
    assert_eq!(s.shown[0].line, "No War between you through turn 21.");
    assert!(s.shown[0].title.starts_with("Peace with "));

    // Theirs to impose: the strip says why it could not be refused.
    let mut imposed = accepted(TreatyKind::Peace);
    let Event::ProposalAccepted { proposal, .. } = &mut imposed else {
        unreachable!()
    };
    proposal.settlement = Some(legatum_core::limited_wars::Settlement {
        cities: Vec::new(),
        claims: Vec::new(),
        imposed: true,
    });
    let s = told(&before, &view, &[imposed, peace.clone()], &[]);
    assert!(s.shown[0].title.starts_with("Peace imposed by "));
    assert_eq!(
        s.shown[0].line,
        "All your cities were occupied, so you couldn’t refuse."
    );
    assert_eq!(s.told(), [0, 1]);
    let gold = Event::GoldGiven {
        from: rival,
        to: view.me,
        amount: 40,
    };
    let s = told(
        &before,
        &view,
        &[accepted(TreatyKind::Peace), gold, peace],
        &[],
    );
    assert!(s.shown[0].line.starts_with("+40 Gold from "), "{s:?}");
    assert_eq!(s.told(), [0, 1, 2]);
    let mut celts = view.clone();
    for p in &mut celts.players {
        if p.id == rival {
            p.faction = legatum_core::Faction::Celts;
        } else {
            // Nobody else plays them, so the name needs no player's name after it.
            p.faction = legatum_core::Faction::Rome;
            if p.team == team {
                p.team = legatum_core::TeamId(99);
            }
        }
    }
    let s = told(&before, &celts, &[accepted(TreatyKind::Alliance)], &[]);
    assert_eq!(s.shown[0].title, "Alliance with the Celts");
    let s = told(&before, &view, &[accepted(TreatyKind::Alliance)], &[]);
    assert_eq!(s.shown[0].ms, 5000);
}

/// The plates and the strips tell three things together, two beside a new Age, and nothing once the game is over.
#[test]
fn strips_take_the_places_the_plates_leave() {
    let (before, mut view, _) = setup();
    let events: Vec<Event> = ["A", "B", "C", "D"]
        .iter()
        .map(|n| founded(&view, view.me, n))
        .collect();
    let plate = |kind| Moment::new(kind, String::new(), String::new(), "good");
    let count = |plates: &[Moment]| {
        let s = told(&before, &view, &events, plates);
        (s.shown.len(), s.more)
    };
    assert_eq!(count(&[]), (3, 1));
    assert_eq!(count(&[plate("tech")]), (2, 2));
    assert_eq!(count(&[plate("war"), plate("meeting")]), (3, 1));
    assert_eq!(count(&[plate("era"), plate("age")]), (1, 3));
    assert_eq!(
        count(&[plate("tech"), plate("tech"), plate("tech")]),
        (0, 4)
    );
    view.finished = true;
    assert_eq!(told(&before, &view, &events, &[]), Strips::default());
}

/// Every picture a strip can name is one `tools/release/app-dist.sh` copies.
#[test]
fn the_strips_pictures_are_in_the_app() {
    let source = include_str!("strips.rs");
    let script = include_str!("../../../../tools/release/app-dist.sh");
    assert!(script.contains("cp app/src/assets/art/celebrations/moment-*-104.png "));
    let names: Vec<&str> = source
        .split("vignette(\"")
        .skip(1)
        .map(|r| r.split('"').next().unwrap())
        .collect();
    assert!(names.len() >= 7);
    for name in names {
        let file = format!("../../app/src/assets/art/celebrations/moment-{name}-104.png");
        assert!(std::path::Path::new(&file).exists(), "{file}");
    }
}

/// A real turn: the city that can now build a Settler is a strip, and the turn's lines beside it do not say it again.
#[test]
fn a_played_turn_tells_its_strip_once() {
    let save =
        include_str!("../../../wasm/tests/fixtures/saves/p893-zoom-scout-t34.current.legatum");
    let mut game = crate::session::ClientSession::load(save).unwrap();
    for _ in 0..9 {
        let snap = game.call(r#"{"m":"end_turn"}"#).unwrap();
        while game
            .call(r#"{"m":"dismiss_moment"}"#)
            .unwrap()
            .moment
            .is_some()
        {}
        let turn = snap.last_turn.unwrap();
        let Some(strip) = turn["strips"].as_array().unwrap().first() else {
            continue;
        };
        let title = strip["title"].as_str().unwrap();
        for line in turn["lines"].as_array().unwrap() {
            let line = line["text"].as_str().unwrap();
            assert!(!line.starts_with(title), "{title}: {line}");
        }
        return;
    }
    panic!("nine turns bring no strip");
}

/// What a raid took is told with the raid film, however full the turn; an unclaimed wonder never waits either.
#[test]
fn a_raid_and_an_open_wonder_always_show() {
    let (mut before, mut view, _) = setup();
    let me = view.me;
    let home = view.cities.iter().find(|c| c.owner == me).unwrap();
    let looted = Event::CityLooted {
        city: home.id,
        owner: me,
        at: home.pos,
        gold: 40,
        population_lost: 1,
    };
    let (name, spot) = (home.name.clone(), home.pos);
    let full = vec![Moment::new("tech", String::new(), String::new(), "good"); STORY];
    assert!(
        told(&before, &view, std::slice::from_ref(&looted), &full)
            .shown
            .is_empty()
    );
    let raid = Moment::new("raid", String::new(), String::new(), "bad");
    let full: Vec<Moment> = full.into_iter().chain([raid]).collect();
    let s = told(&before, &view, &[looted], &full).shown;
    let line = "Looted by Barbarians. Lost 40 Gold and 1 population.";
    assert_eq!(words(&s[0]), (name.as_str(), line));
    assert_eq!((s[0].tone, s[0].at), ("bad", Some(spot)));

    let i = view.tiles.iter().position(|t| t.explored).unwrap();
    before.tiles[i].explored = false;
    view.tiles[i].wonder = Some(legatum_core::wonders::Wonder::Uluru);
    let s = told(&before, &view, &[], &full).shown;
    let line = "Unclaimed. Move a unit within sight first to earn 80 Gold.";
    assert_eq!(words(&s[0]), ("Uluru", line));
    view.tiles[i].wonder_found = true;
    assert!(
        told(&before, &view, &[], &full).shown.is_empty(),
        "a plate instead"
    );
}
