//! The alarms, first contact and a technology discovered: when each shows, in what order, and what it says.

use super::tests::{moments, views};
use super::*;
use legatum_core::diplomacy::{Relation, RelationState};
use legatum_core::{Faction, TechId};

/// The turn before `view`: nobody met yet when `met` is false.
fn turn_before(view: &PlayerView, met: bool) -> PlayerView {
    let mut before = view.clone();
    before.turn = view.turn - 1;
    if !met {
        before.diplomacy.met.clear();
        before.diplomacy.relations.clear();
    }
    before
}

/// Egypt (you) and Rome alone on its team, one turn in, at Peace.
fn setup() -> (PlayerView, PlayerId, TeamId) {
    let (mut view, _, rival) = views();
    let team = view.players.iter().find(|p| p.id == rival).unwrap().team;
    for p in &mut view.players {
        if p.team == team && p.id != rival {
            p.team = TeamId(99);
        }
    }
    view.turn = 12;
    view.diplomacy.relations.clear();
    (view, rival, team)
}

fn relation(a: TeamId, b: TeamId, state: RelationState, declarer: TeamId, turn: u32) -> Relation {
    Relation {
        a: a.min(b),
        b: a.max(b),
        state,
        effective_turn: turn,
        guarantee_until: 0,
        version: 1,
        security: None,
        war_id: Some(1),
        declarers: vec![declarer],
    }
}

fn texts(m: &Moment) -> Vec<&str> {
    m.facts.iter().map(|f| f.text.as_str()).collect()
}

/// A war on you: who, when it starts, the way to their page and to the map; not the war you declared yourself, nor
/// one between others.
#[test]
fn a_war_on_you_is_an_alarm() {
    let (view, _, rome) = setup();
    let before = turn_before(&view, true);
    let me = view.team;
    let war = |declarer, turn| Event::WarDeclared {
        relation: relation(me, rome, RelationState::War, declarer, turn),
    };
    let out = moments(&before, &view, &[war(rome, 11)]);
    assert_eq!(out.len(), 1, "{out:?}");
    let m = &out[0];
    assert_eq!((m.kind, m.tone), ("war", "bad"));
    assert_eq!(m.kicker, "Declaration of war");
    assert_eq!(m.title, "Rome declares War on you");
    assert_eq!(texts(m)[0], "War is in effect now.");
    assert_eq!(m.people.as_deref(), Some("Rome"));
    assert_eq!(
        (m.later, m.later_action),
        (Some("Diplomacy"), Some("diplomacy"))
    );
    assert_eq!(m.team, Some(rome));
    assert_eq!(m.army.len(), 2);
    assert!(m.army[0].mine && m.army[0].name == "You");

    let out = moments(&before, &view, &[war(rome, 12)]);
    assert_eq!(
        texts(&out[0])[0],
        "War is in effect from turn 12, the turn you are planning."
    );
    assert!(moments(&before, &view, &[war(me, 11)]).is_empty());
    let others = Event::WarDeclared {
        relation: relation(rome, TeamId(99), RelationState::War, rome, 11),
    };
    assert!(moments(&before, &view, &[others]).is_empty());
    // Out of the game, or with it over, nothing alarms.
    let mut over = view.clone();
    over.players
        .iter_mut()
        .find(|p| p.id == view.me)
        .unwrap()
        .alive = false;
    assert!(moments(&before, &over, &[war(rome, 11)]).is_empty());
}

/// A people's name takes its verb, and the button shows the map only when no other moment would cover it.
#[test]
fn a_war_leads_and_shows_the_map_only_when_it_is_last() {
    let (mut view, rival, rome) = setup();
    view.players
        .iter_mut()
        .find(|p| p.id == rival)
        .unwrap()
        .faction = Faction::Inca;
    let mut unit = view.units.iter().find(|u| u.military).unwrap().clone();
    unit.owner = rival;
    unit.kind = legatum_core::UnitKind::Spearman;
    let home = view.cities.iter().find(|c| c.owner == view.me).unwrap();
    unit.pos = Hex {
        q: home.pos.q + 3,
        r: home.pos.r,
    };
    let (pos, city) = (unit.pos, home.name.clone());
    view.units.push(unit);
    let before = turn_before(&view, true);
    let war = Event::WarDeclared {
        relation: relation(view.team, rome, RelationState::War, rome, 11),
    };
    let tech = Event::TechResearched {
        player: view.me,
        tech: TechId::BronzeWorking,
    };
    let one = moments(&before, &view, std::slice::from_ref(&war));
    assert_eq!(one[0].title, "The Inca declare War on you");
    assert_eq!(
        (one[0].primary.as_str(), one[0].action, one[0].at),
        ("Show on map", Some("show"), Some(pos))
    );
    let force = texts(&one[0])[1].to_string();
    assert!(
        force.contains("Nearest: ") && force.ends_with(&format!("3 tiles E of {city}")),
        "{force}"
    );
    let two = moments(&before, &view, &[tech, war]);
    assert_eq!(
        two.iter().map(|m| m.kind).collect::<Vec<_>>(),
        ["war", "tech"]
    );
    // With another plate behind it the button reads Continue, and still leaves the map on the danger.
    let war = two[0].clone().with_more_behind();
    assert_eq!(
        (war.primary.as_str(), war.action),
        ("Continue", Some("show"))
    );
    assert_eq!((war.at, war.later), (Some(pos), None));
}

/// A war declared on a turn this phone missed is in no event, only in the new view: it alarms all the same, once.
#[test]
fn a_missed_war_still_alarms() {
    let (mut view, _, rome) = setup();
    let mut before = turn_before(&view, true);
    before.turn = 9;
    let me = view.team;
    let war = relation(me, rome, RelationState::War, rome, 10);
    view.diplomacy.relations.push(war.clone());
    let out = moments(&before, &view, &[]);
    assert_eq!((out.len(), out[0].kind), (1, "war"));
    assert_eq!(out[0].title, "Rome declares War on you");
    assert_eq!(texts(&out[0])[0], "War is in effect now.");
    let told = Event::WarDeclared { relation: war };
    assert_eq!(moments(&before, &view, &[told]).len(), 1);
    before.diplomacy.relations = view.diplomacy.relations.clone();
    assert!(moments(&before, &view, &[]).is_empty(), "an old war");
    // A war you declared yourself on that turn is no alarm.
    view.diplomacy.relations = vec![relation(me, rome, RelationState::War, me, 10)];
    before.diplomacy.relations.clear();
    assert!(moments(&before, &view, &[]).is_empty());
}

/// An ally that joins the declarer the same turn shares its plate.
#[test]
fn an_ally_that_joins_shares_the_war_plate() {
    let (mut view, rival, rome) = setup();
    let mut inca = view.players.iter().find(|p| p.id == rival).unwrap().clone();
    let third = TeamId(98);
    (inca.id, inca.team, inca.faction) = (PlayerId(7), third, Faction::Inca);
    view.players.push(inca);
    view.diplomacy.met.push(third);
    let before = turn_before(&view, true);
    let me = view.team;
    let joined = Event::WarJoined {
        relation: relation(me, third, RelationState::War, third, 11),
        team: third,
        ally: rome,
    };
    let war = Event::WarDeclared {
        relation: relation(me, rome, RelationState::War, rome, 11),
    };
    let out = moments(&before, &view, &[war, joined]);
    assert_eq!(out.len(), 1, "{out:?}");
    assert_eq!(
        out[0].title,
        "Rome declares War on you, and the Inca join them"
    );
    assert_eq!(out[0].army.len(), 3);
}

/// An ally that breaks its Alliance is told once, on the Alliance's plate, with what it paid; a betrayal with no
/// Alliance is its own.
#[test]
fn a_broken_alliance_is_one_alarm() {
    let (view, rival, rome) = setup();
    let mut before = turn_before(&view, true);
    let me = view.team;
    before
        .diplomacy
        .relations
        .push(relation(me, rome, RelationState::Alliance, me, 3));
    let broken = Event::TreatyBreached {
        treaty_id: 4,
        by: rome,
        with: me,
        player: rival,
        cost: 120,
        effective_turn: 11,
    };
    let betrayed = Event::AllianceBetrayed {
        betrayal: legatum_core::diplomacy::Betrayal {
            by: rome,
            against: me,
            turn: 11,
            until: 31,
        },
    };
    let ended = Event::TreatyEnded {
        treaty_id: 4,
        a: me.min(rome),
        b: me.max(rome),
        effective_turn: 12,
        reason: "Alliance broken".into(),
    };
    let out = moments(&before, &view, &[broken, betrayed.clone(), ended.clone()]);
    assert_eq!(out.len(), 1, "{out:?}");
    assert_eq!((out[0].kind, out[0].tone), ("alliance_ended", "bad"));
    assert_eq!(out[0].title, "Alliance ended with Rome");
    assert!(texts(&out[0])[0].contains("120 Gold"), "{out:?}");
    assert!(
        texts(&out[0])
            .contains(&"Both teams return to Peace from turn 12, unless a separate War began.")
    );
    // Ended without a breach: no loss.
    assert_eq!(moments(&before, &view, &[ended])[0].tone, "neutral");
    // The betrayal alone.
    let out = moments(&before, &view, std::slice::from_ref(&betrayed));
    assert_eq!(
        (out[0].kind, out[0].title.as_str()),
        ("breach", "Rome breaks its Alliance with you")
    );
    let out = moments(&turn_before(&view, true), &view, &[betrayed]);
    assert_eq!(out[0].title, "Rome betrayed you");
}

/// First contact: once, only across a real turn, with the people's painting, film, greeting, strength and price.
#[test]
fn a_new_empire_is_met_once() {
    let (view, rival, rome) = setup();
    let before = turn_before(&view, false);
    let out = moments(&before, &view, &[]);
    assert_eq!(out.len(), 1, "{out:?}");
    let m = &out[0];
    assert_eq!((m.kind, m.title.as_str()), ("meeting", "Rome"));
    assert_eq!(m.kicker, "First contact · at Peace");
    assert_eq!(m.people.as_deref(), Some("Rome"));
    assert!(m.film.as_deref().is_some_and(|f| f.contains("rome")));
    assert_eq!(m.greeting.as_ref().unwrap().native, "Salvete.");
    assert_eq!(
        texts(m)[..2],
        [
            "A melee veteran at full health can become a city.",
            "Rome cannot train or buy Settlers."
        ]
    );
    assert_eq!((m.later, m.team), (Some("Diplomacy"), Some(rome)));
    assert!(moments(&view, &view, &[]).is_empty(), "a game just opened");
    assert!(moments(&turn_before(&view, true), &view, &[]).is_empty());
    // A people met and gone the same turn is only a line in the report.
    let mut gone = view.clone();
    gone.players
        .iter_mut()
        .find(|p| p.id == rival)
        .unwrap()
        .alive = false;
    assert!(moments(&before, &gone, &[]).is_empty());
}

/// Every people has its words, painting and film.
#[test]
fn every_people_greets_you() {
    let (mut view, rival, _) = setup();
    for faction in Faction::ALL {
        view.players
            .iter_mut()
            .find(|p| p.id == rival)
            .unwrap()
            .faction = faction;
        let m = moments(&turn_before(&view, false), &view, &[]).remove(0);
        assert!(m.film.is_some(), "{faction:?} has no film");
        assert!(m.greeting.is_some() || !m.lines.is_empty(), "{faction:?}");
        assert!(m.facts.len() >= 2, "{faction:?}: {m:?}");
        assert!(
            m.facts
                .iter()
                .all(|f| !f.text.to_lowercase().contains("your ")),
            "{faction:?} speaks to its own player: {m:?}"
        );
    }
}

/// A technology you finished: its era, what it unlocks with the price where it is built soonest, and the way there.
#[test]
fn a_technology_shows_what_it_unlocks() {
    let (mut view, _, _) = setup();
    let before = turn_before(&view, true);
    let found = |player| Event::TechResearched {
        player,
        tech: TechId::Writing,
    };
    let m = moments(&before, &view, &[found(view.me)]).remove(0);
    assert_eq!((m.kind, m.title.as_str()), ("tech", "Writing"));
    assert_eq!(m.kicker, "Technology discovered · Era I · Ancient");
    assert!(!m.unlocks.is_empty() && m.unlocks.len() <= 3);
    assert_eq!(
        m.figure.as_ref().unwrap().art,
        "unlocks/building-library-256.png"
    );
    // No city can build it yet, and research is idle.
    assert_eq!(
        (m.primary.as_str(), m.action),
        ("Choose research", Some("research"))
    );
    assert_eq!(m.lines.last().unwrap(), "No research is set.");
    // A goal fills the empty queue by itself: nothing to choose.
    view.research.goal = Some(TechId::Gunpowder);
    let headed = moments(&before, &view, &[found(view.me)]).remove(0);
    assert_ne!(headed.action, Some("research"));
    assert_eq!(headed.lines.last().unwrap(), "Heading for Gunpowder.");
    view.research.goal = None;
    // A rival's technology is not your moment.
    let rival = view.players.iter().find(|p| p.id != view.me).unwrap().id;
    assert!(moments(&before, &view, &[found(rival)]).is_empty());

    let unlock = view
        .research
        .unlocks
        .iter()
        .find(|u| u.tech == TechId::Writing)
        .unwrap()
        .clone();
    let me = view.me;
    let city = view.cities.iter_mut().find(|c| c.owner == me).unwrap();
    let (id, name) = (city.id, city.name.clone());
    let detail = city.detail.as_mut().unwrap();
    let option = &mut detail.options[0];
    option.item = unlock.item;
    option.turns = 4;
    option.cost = 80;
    option.resource_blocker = None;
    let m = moments(&before, &view, &[found(me)]).remove(0);
    assert_eq!(m.primary, format!("Show {}", unlock.name));
    assert_eq!(
        (m.action, m.city, m.later),
        (Some("production"), Some(id), Some("Later"))
    );
    let row = m.unlocks.iter().find(|u| u.name == unlock.name).unwrap();
    assert_eq!(
        row.text.as_deref(),
        Some(format!("80 Food · 4 turns in {name}").as_str()),
        "Egypt builds with Food"
    );
}

/// Every technology of every people has something to show, and no row is longer than a phone can read.
#[test]
fn every_technology_has_its_unlocks() {
    // What stands on the web's plate (`app/src/nativeMomentFigures.test.ts` writes it).
    let web: serde_json::Value = serde_json::from_str(include_str!("figures.json")).unwrap();
    let assets = std::path::Path::new("../../app/src/assets");
    let mut empty = Vec::new();
    let mut wrong = Vec::new();
    for faction in Faction::ALL {
        let mut setup = legatum_core::GameSetup::standard(11, [faction, Faction::Rome]);
        setup.players[1].team = TeamId(1);
        let game =
            legatum_wasm::Game::from_setup_json(&serde_json::to_string(&setup).unwrap()).unwrap();
        let view = game.player_view(0).unwrap();
        // The figure's file is one the app carries (`tools/release/app-dist.sh`, from `app/src/assets`).
        for tech in TechId::ALL {
            if view.research.skipped.contains(&tech) {
                continue;
            }
            let m = super::unlocks::tech_moment(&view, tech);
            let figure = m.figure.as_ref().map(|f| f.art.as_str());
            let same = web[format!("{faction:?}")][format!("{tech:?}")].as_str();
            if figure.map(|f| f.trim_end_matches("-256.png")) != same {
                wrong.push(format!(
                    "{faction:?} {tech:?}: {figure:?}, the web's {same:?}"
                ));
            }
            // Every painting the plate names, its rows' and the one that stands on it, is one the app carries.
            let rows = m.unlocks.iter().filter_map(|u| u.picture.art.as_deref());
            for art in rows.chain(figure) {
                if !assets.join(art).is_file() {
                    wrong.push(format!("{faction:?} {tech:?}: no file {art}"));
                }
            }
            if m.unlocks.is_empty() {
                empty.push((faction, tech));
            }
        }
    }
    assert!(empty.is_empty(), "{empty:?}");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A wonder this people can no longer build stands on no plate of several technologies: the next thing its first
/// technology gives does.
#[test]
fn a_locked_wonder_does_not_stand_on_the_plate() {
    let (mut view, _, _) = setup();
    let before = turn_before(&view, true);
    let events = [TechId::Masonry, TechId::Writing].map(|tech| Event::TechResearched {
        player: view.me,
        tech,
    });
    let figure = |view: &PlayerView| {
        let m = moments(&before, view, &events).remove(0);
        (m.figure.map(|f| f.art), m.unlocks[0].text.clone().unwrap())
    };
    let (open, row) = figure(&view);
    assert_eq!(open.as_deref(), Some("unlocks/building-maribdam-256.png"));
    assert!(row.starts_with("Unlocks Marib Dam"), "{row}");
    for u in &mut view.research.unlocks {
        if u.name == "Marib Dam" {
            u.locked_note = Some("Built by Rome.".into());
        }
    }
    let (locked, row) = figure(&view);
    assert!(locked.is_some_and(|f| !f.contains("maribdam")));
    assert!(!row.contains("Marib Dam"), "{row}");
}

/// The screenshot tour's sample plates (`mobile/ios/screens/MomentPages.swift`) say what the game says.
fn sample(m: &Moment) {
    let pages = include_str!("../../../../mobile/ios/screens/MomentPages.swift");
    let rows = m
        .unlocks
        .iter()
        .flat_map(|u| [Some(&u.name), u.text.as_ref()]);
    let facts = m.facts.iter().map(|f| Some(&f.text));
    let own = [Some(&m.title), Some(&m.kicker)].into_iter();
    for text in own.chain(rows).chain(facts).chain(m.lines.iter().map(Some)) {
        let Some(text) = text.filter(|t| !t.is_empty()) else {
            continue;
        };
        assert!(
            pages.contains(&format!("\"{text}\"")),
            "no sample says {text:?}"
        );
    }
}

/// A coalition's wars share one plate that names them all.
#[test]
fn a_coalition_is_one_war_plate() {
    use legatum_core::diplomacy::pact::PactChange;
    let (mut view, rival, rome) = setup();
    let template = view.players.iter().find(|p| p.id == rival).unwrap().clone();
    // Only you and Rome are left of the game's own six, so no people plays twice.
    let me = view.team;
    view.players.retain(|p| [me, rome].contains(&p.team));
    let mut wars = vec![rome];
    for (i, faction) in [Faction::Mongols, Faction::Switzerland, Faction::Byzantium]
        .into_iter()
        .enumerate()
    {
        let mut p = template.clone();
        let team = TeamId(90 + i as u8);
        (p.id, p.team, p.faction) = (PlayerId(8 + i as u8), team, faction);
        view.players.push(p);
        view.diplomacy.met.push(team);
        wars.push(team);
    }
    let before = turn_before(&view, true);
    let mut events = vec![Event::Coalition {
        target: me,
        team: None,
        change: PactChange::Launched {
            reason: legatum_core::diplomacy::pact::LaunchReason::Strength,
        },
    }];
    events.extend(wars.iter().map(|t| Event::WarDeclared {
        relation: relation(me, *t, RelationState::War, *t, 11),
    }));
    let out = moments(&before, &view, &events);
    assert_eq!((out.len(), out[0].kind), (1, "war"), "{out:?}");
    let named: Vec<_> = out[0].army.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(
        named,
        ["You", "Rome", "Mongols", "Switzerland", "Byzantium"]
    );
    let mut m = out[0].clone();
    m.facts.clear();
    sample(&m);
}

/// First contact with Switzerland, the longest words of any people, is a page of the tour.
#[test]
fn the_tour_meets_switzerland() {
    let (mut view, rival, _) = setup();
    let p = view.players.iter_mut().find(|p| p.id == rival).unwrap();
    p.faction = Faction::Switzerland;
    let out = moments(&turn_before(&view, false), &view, &[]);
    let mut m = out
        .into_iter()
        .find(|m| m.people.as_deref() == Some("Switzerland"))
        .unwrap();
    // Where they were seen depends on the map.
    m.facts.retain(|f| f.label.is_some());
    sample(&m);
}

/// The turn's technologies share one plate, a row each, and give way when wonders fill the turn.
#[test]
fn a_full_turn_leaves_the_technology_to_the_report() {
    let (view, rival, _) = setup();
    let before = turn_before(&view, true);
    let found = |tech| Event::TechResearched {
        player: view.me,
        tech,
    };
    // Egypt starts with Irrigation, and never discovers a technology its rules skip.
    let mut can = TechId::ALL
        .into_iter()
        .filter(|t| *t != TechId::Irrigation && !view.research.skipped.contains(t));
    let techs: [TechId; 4] = std::array::from_fn(|_| can.next().unwrap());
    let kinds = |events: &[Event]| -> Vec<&'static str> {
        moments(&before, &view, events)
            .iter()
            .map(|m| m.kind)
            .collect()
    };
    let all = moments(&before, &view, &techs.map(found));
    assert_eq!(
        (all.len(), all[0].kind, all[0].unlocks.len()),
        (1, "tech", 3)
    );
    assert_eq!(
        (all[0].kicker.as_str(), all[0].title.as_str()),
        ("", "4 technologies")
    );
    // A row says its first benefit as the Research page does, then how many more this people can have.
    for (row, tech) in all[0].unlocks.iter().zip(techs) {
        let gives = crate::art::benefits(
            view.rule_experiments,
            &view.research.unlocks,
            tech,
            Faction::Egypt,
        );
        let can: Vec<_> = gives
            .iter()
            .filter(|b| b.unlock.is_none_or(|u| u.locked_note.is_none()))
            .collect();
        let more = match can.len() - 1 {
            0 => String::new(),
            n => format!(" · {n} more"),
        };
        assert_eq!(row.text, Some(format!("{}{more}", can[0].line)));
    }
    sample(&all[0]);
    assert_eq!(
        all[0].lines.last().unwrap(),
        "1 more technology in the turn report."
    );
    assert_eq!(all[0].action, Some("research"));
    let lost = |building| Event::WonderRaceLost {
        city: view.cities[0].id,
        owner: view.me,
        winner: rival,
        building,
        production: 0,
        gold: 0,
        active: false,
    };
    let full = [
        found(TechId::Masonry),
        lost(BuildingKind::GreatLibrary),
        lost(BuildingKind::MaribDam),
        lost(BuildingKind::GrandCanal),
    ];
    assert_eq!(kinds(&full), ["wonder_lost"; 3]);
}
