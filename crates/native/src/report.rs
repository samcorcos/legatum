//! The turn report of the native screens (`plans/native-client.md` Phase 2b): what the last turn did, from the
//! events the player saw. The lines are the web's, word for word (`legatum_client::report`, the port of
//! `app/src/format.ts`); this puts them in the phone report's three sections, after a Victory race section of
//! its own, most important first (`app/src/mobile/sheets/turnRows.ts::reportSections`). The end-of-turn summary is
//! a city of yours or a teammate's about to fall (yours first), then a victory hold or the game's end, then the
//! major news, then the routine news.
//!
//! It lists the lines that concern the player, the ones that concern everyone, and a few public ones about a rival
//! (`public`). Moves are left out, as on the web's phone screens.

use legatum_client::founding::empire_of_player;
use legatum_client::report::{Category, ReportLine, Tone, cap, format_events, with_the};
use legatum_core::diplomacy::{TreatyKind, possessive_of};
use legatum_core::event_visibility::VisibleEvent;
use legatum_core::events::{Attacker, Defender};
use legatum_core::view::PlayerView;
use legatum_core::{Event, Hex, PlayerId};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Report {
    /// The turn that was resolved.
    pub turn: u32,
    pub sections: Vec<Section>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Section {
    /// "Victory race", "War", "Your empire" or "The world".
    pub title: &'static str,
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Row {
    /// The line's first sentence, when it is long; whole when it shows a health change or opens with a unit's own name.
    pub text: String,
    /// The rest of a long line, which opens under the row.
    pub more: Option<String>,
    /// "good", "bad" or "neutral".
    pub tone: Tone,
    /// Its emblem, by the web's name (`legatum_client::report`'s `icon`).
    pub icon: String,
    /// Where it happened, for Show on map.
    pub at: Option<Hex>,
    #[serde(skip)]
    weight: u8,
    /// A city of the player's or a teammate's under attack and at 0 health: it falls to the next unit that enters it.
    #[serde(skip)]
    falling: Option<Falling>,
    /// A victory hold, its end or the game's end.
    #[serde(skip)]
    race: bool,
    /// The event it tells, by its place in the turn's events.
    #[serde(skip)]
    event: Option<usize>,
}

/// A city of our team under attack and at 0 health: your own sort ahead of a teammate's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Falling {
    Own,
    Teammate,
}

/// A line of the end-of-turn summary: a row's text and its mark.
#[derive(Clone, Debug, Serialize)]
pub struct SummaryLine {
    pub text: String,
    pub tone: Tone,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Victory,
    War,
    Empire,
    World,
}

/// Victory race holds a victory hold, the game's end and every victory line that names the player, goal and Age
/// actions included. It comes before everything else, so a long turn never buries them.
const PARTS: [(Part, &str); 4] = [
    (Part::Victory, "Victory race"),
    (Part::War, "War"),
    (Part::Empire, "Your empire"),
    (Part::World, "The world"),
];

/// The report for turn `turn` from the events the player saw (`events_by_player[me]`). `before` is the player's
/// view as the turn was planned.
pub fn report(
    before: Option<&PlayerView>,
    view: &PlayerView,
    turn: u32,
    events: &[VisibleEvent],
) -> Report {
    let event = |l: &ReportLine| {
        l.event.and_then(|i| match &events[i] {
            VisibleEvent::Complete(e) => Some(e),
            VisibleEvent::Spatial(_) => None,
        })
    };
    let mut lines = format_events(before, view, events);
    lines.retain(|l| {
        let ours = l.players.is_empty() || l.players.contains(&view.me);
        ours || event(l).is_some_and(|e| public(e, l))
    });
    // A siege is told once: by the city's "was attacked" line, not its battles, and by its capture if it fell.
    let captured: Vec<Hex> = lines
        .iter()
        .filter(|l| matches!(event(l), Some(Event::CityCaptured { .. })))
        .filter_map(|l| l.at)
        .collect();
    let sieges: Vec<Hex> = lines
        .iter()
        .filter(|l| siege(l))
        .filter_map(|l| l.at)
        .collect();
    let mut rows: Vec<(Part, Row)> = lines
        .iter()
        .filter(|l| match event(l) {
            Some(Event::Battle {
                defender: Defender::City { .. },
                at,
                ..
            }) => !sieges.contains(at),
            _ => !(siege(l) && l.at.is_some_and(|at| captured.contains(&at))),
        })
        .filter_map(|l| {
            let index = l.event;
            let event = event(l);
            let part = part(view, l, event)?;
            let (text, more) = l.short();
            let teammate_siege = siege(l)
                .then(|| siege_owner(before, view, l, events))
                .flatten()
                .filter(|&owner| owner != view.me);
            let text = match teammate_siege {
                Some(owner) => {
                    let whose = cap(&possessive_of(&with_the(&empire_of_player(view, owner))));
                    format!("{whose} city {text}")
                }
                None => text.into(),
            };
            let falling = siege(l)
                .then(|| {
                    view.cities
                        .iter()
                        .find(|c| {
                            Some(c.pos) == l.at
                                && c.visible
                                && c.hp <= 0
                                && on_our_team(view, c.owner)
                        })
                        .map(|c| {
                            if c.owner == view.me {
                                Falling::Own
                            } else {
                                Falling::Teammate
                            }
                        })
                })
                .flatten();
            let routine = event.is_some_and(|e| routine(view, e, events));
            let row = Row {
                weight: match routine {
                    true => l.weight.min(1),
                    false => {
                        l.weight
                            + u8::from(
                                falling.is_some()
                                    || event.is_some_and(|e| {
                                        leads(view, e) || offered(view, e).is_some()
                                    }),
                            )
                    }
                },
                falling,
                race: part == Part::Victory && event.is_some_and(|e| leads(view, e)),
                text,
                more: more.map(Into::into),
                tone: l.tone,
                icon: l.icon.clone(),
                at: l.at,
                event: index,
            };
            Some((part, row))
        })
        .collect();
    // Most important first in each section; own falling cities ahead of teammates', and a loss before a gain.
    rows.sort_by_key(|(_, r)| {
        (
            std::cmp::Reverse(r.weight),
            r.falling.is_none(),
            r.falling,
            r.tone != Tone::Bad,
        )
    });
    let sections = PARTS
        .iter()
        .map(|(part, title)| Section {
            title,
            rows: rows
                .iter()
                .filter(|(p, _)| p == part)
                .map(|(_, r)| r.clone())
                .collect(),
        })
        .filter(|s| !s.rows.is_empty())
        .collect();
    Report { turn, sections }
}

/// The summary's height over the map: text rows on the narrowest phone (320 pt, about 34 characters a row).
const SUMMARY_ROWS: usize = 5;
const ROW_CHARS: usize = 34;

/// The lines the end-of-turn summary shows: your and your teammates' cities about to fall (yours first), then a
/// victory hold or the game's end, then the report's other major news in its sections' order, then its routine news.
/// Each is its row's text, never cut, so the ones that would cover too much of the map are left to the report; the
/// first, a second city about to fall, and a hold or the game's end always show (pillar 4: the race is always visible).
#[cfg(test)]
pub fn summary(report: &Report, most: usize) -> Vec<SummaryLine> {
    summary_beside(report, most, &[])
}

/// `summary`, without the events a strip beside it already shows (`moments/strips.rs`).
pub fn summary_beside(report: &Report, most: usize, told: &[usize]) -> Vec<SummaryLine> {
    let mut news: Vec<&Row> = report.sections.iter().flat_map(|s| &s.rows).collect();
    news.retain(|r| r.falling.is_some() || r.race || !r.event.is_some_and(|e| told.contains(&e)));
    news.sort_by_key(|r| (r.falling.is_none(), r.falling, !r.race, r.weight < 2));
    let mut rows = 0;
    news.into_iter()
        .enumerate()
        .filter(|(i, r)| {
            rows += r.text.chars().count().div_ceil(ROW_CHARS);
            *i == 0
                || (r.falling.is_some() && *i < 2)
                || r.race
                || (*i < most && rows <= SUMMARY_ROWS)
        })
        .map(|(_, r)| SummaryLine {
            text: r.text.clone(),
            tone: r.tone,
        })
        .collect()
}

/// Whether `player` is on the player's own team (the player or a teammate).
fn on_our_team(view: &PlayerView, player: PlayerId) -> bool {
    player == view.me
        || view
            .players
            .iter()
            .any(|p| p.id == player && p.team == view.team)
}

/// The owner of the besieged city on our team for a siege line (`siege(l)`), if known.
fn siege_owner(
    before: Option<&PlayerView>,
    view: &PlayerView,
    l: &ReportLine,
    events: &[VisibleEvent],
) -> Option<PlayerId> {
    let at = l.at?;
    if let Some(c) = view
        .cities
        .iter()
        .find(|c| c.pos == at && on_our_team(view, c.owner))
    {
        return Some(c.owner);
    }
    if let Some(c) = before
        .into_iter()
        .flat_map(|v| &v.cities)
        .find(|c| c.pos == at && on_our_team(view, c.owner))
    {
        return Some(c.owner);
    }
    events.iter().find_map(|e| match e {
        VisibleEvent::Complete(Event::Battle {
            defender: Defender::City { owner, .. },
            at: pos,
            ..
        }) if *pos == at && on_our_team(view, *owner) => Some(*owner),
        _ => None,
    })
}

/// A city's "was attacked" line, the one that tells no single event.
fn siege(l: &ReportLine) -> bool {
    l.event.is_none() && l.category == Category::Attack
}

/// News that is never major here, whatever the port's weight: the shots the player's cities fire by themselves, and
/// a goal's step that wins or loses the player no VP ("You began ...").
fn routine(view: &PlayerView, e: &Event, events: &[VisibleEvent]) -> bool {
    let me = view.me;
    match e {
        Event::Battle {
            attacker: Attacker::City { .. },
            attacker_owner,
            ..
        } => *attacker_owner == me,
        Event::MegaprojectStarted { owner, .. } | Event::RoadsLaid { owner, .. } => *owner == me,
        Event::TombStarted { player, .. }
        | Event::TombPaused { player, .. }
        | Event::TombRaised { player, .. }
        | Event::SakokuClosed { player }
        | Event::WildCalled { player, .. } => *player == me,
        // Its line also tells the VP it lost, when it held any.
        Event::SakokuReopened { player, .. } => {
            *player == me
                && !events.iter().any(|x| {
                    matches!(x, VisibleEvent::Complete(Event::FactionGoalLost { player: p, .. }) if p == player)
                })
        }
        // The sender scores; the player only learns.
        Event::SignalBroadcast {
            from, receivers, ..
        } => *from != me && receivers.contains(&me),
        _ => false,
    }
}

/// A rival's news the report still lists: a city founded, the first into an era, a natural wonder found, an
/// original capital taken, and the unit the player's side destroyed.
fn public(e: &Event, l: &ReportLine) -> bool {
    match e {
        Event::CityFounded { .. } | Event::WonderDiscovered { .. } | Event::CapitalTaken { .. } => {
            true
        }
        Event::EraEntered { first, .. } => *first,
        Event::UnitDestroyed { .. } => l.tone == Tone::Good,
        _ => false,
    }
}

/// Whether the player's team is a side of the War or Peace this event is about.
fn our_war(view: &PlayerView, e: &Event) -> bool {
    match e {
        Event::WarDeclared { relation }
        | Event::WarJoined { relation, .. }
        | Event::PeaceEstablished { relation } => [relation.a, relation.b].contains(&view.team),
        _ => false,
    }
}

/// What an offer just made to the player's team is for: news that waits on an answer.
fn offered(view: &PlayerView, e: &Event) -> Option<TreatyKind> {
    match e {
        Event::ProposalCreated { proposal } if proposal.to == view.team => Some(proposal.kind),
        _ => None,
    }
}

/// News that leads its section: a victory hold, the game's end, a city that changed hands, a War the player is now in.
fn leads(view: &PlayerView, e: &Event) -> bool {
    match e {
        Event::VictoryHoldStarted { .. }
        | Event::VictoryHoldBroken { .. }
        | Event::GameWon { .. }
        | Event::GameDrawn { .. }
        | Event::CityCaptured { .. } => true,
        Event::WarDeclared { .. } | Event::WarJoined { .. } => our_war(view, e),
        _ => false,
    }
}

/// The section a line goes in; none for a move.
fn part(view: &PlayerView, l: &ReportLine, event: Option<&Event>) -> Option<Part> {
    // The player's own finds and eras are its empire's news, and its own wars and peaces are War.
    if let Some(e) = event {
        match e {
            Event::VictoryHoldStarted { .. }
            | Event::VictoryHoldBroken { .. }
            | Event::GameWon { .. }
            | Event::GameDrawn { .. } => return Some(Part::Victory),
            Event::WonderDiscovered { owner, .. } | Event::RuinExplored { owner, .. }
                if *owner == view.me =>
            {
                return Some(Part::Empire);
            }
            Event::EraEntered { player, .. }
            | Event::AgeBegan { first: player, .. }
            | Event::ResourcesRevealed { player, .. }
                if *player == view.me =>
            {
                return Some(Part::Empire);
            }
            Event::CityFounded { owner, .. } if *owner != view.me => return Some(Part::World),
            e if our_war(view, e) || offered(view, e) == Some(TreatyKind::Peace) => {
                return Some(Part::War);
            }
            _ => {}
        }
    }
    Some(match l.category {
        Category::Losses | Category::Attack | Category::Combat => Part::War,
        Category::Cities | Category::Economy | Category::Science | Category::Orders => Part::Empire,
        Category::Victory if l.players.contains(&view.me) => Part::Victory,
        Category::Diplomacy | Category::Victory | Category::Discoveries => Part::World,
        Category::Movement => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::{Falling, Report, Row, Section, Tone, report, summary};
    use crate::session::{ClientSession, solo_setup};
    use legatum_core::event_visibility::VisibleEvent;
    use legatum_core::view::{PlayerView, player_view};
    use legatum_core::{Faction, PlayerId, game::new_game};
    use serde_json::json;

    fn titles(r: &Report) -> Vec<(&str, Vec<String>)> {
        r.sections
            .iter()
            .map(|s| (s.title, s.rows.iter().map(|r| r.text.clone()).collect()))
            .collect()
    }

    /// A fresh game's view for player 0, with every rival met, and the report of `events`.
    fn told(change: impl Fn(&mut PlayerView), events: serde_json::Value) -> Report {
        let mut view = player_view(&new_game(&solo_setup(7, Faction::Switzerland)), PlayerId(0));
        view.diplomacy.met = view.players.iter().map(|p| p.team).collect();
        change(&mut view);
        let events: Vec<VisibleEvent> = serde_json::from_value(events).unwrap();
        assert!(
            events
                .iter()
                .all(|e| matches!(e, VisibleEvent::Complete(_))),
            "whole events"
        );
        report(Some(&view), &view, 9, &events)
    }

    /// Lines go in the web phone's sections, the heaviest first and a loss before a gain; a rival's own business
    /// and every move stay out, but its public news stays in.
    #[test]
    fn lines_are_filed_by_section_and_a_rivals_business_is_left_out() {
        let relation = |a: u8, b: u8| {
            json!({ "a": a, "b": b, "state": "War", "effective_turn": 9, "guarantee_until": 0, "version": 1,
                "war_id": 1, "declarers": [b] })
        };
        let r = told(
            |_| {},
            json!([
                { "type": "TechResearched", "player": 0, "tech": "Masonry" },
                { "type": "TechResearched", "player": 1, "tech": "Masonry" },
                { "type": "UnitMoved", "unit": 1, "owner": 0, "from": { "q": 1, "r": 1 }, "to": { "q": 2, "r": 1 } },
                { "type": "SupplyShortage", "player": 0, "resource": "Iron", "idle": 2, "supplied": 0, "used": 2 },
                { "type": "SupplyShortage", "player": 1, "resource": "Iron", "idle": 2, "supplied": 0, "used": 2 },
                { "type": "CityFounded", "city": 900, "owner": 1, "name": "Turin", "at": { "q": 1, "r": 1 } },
                { "type": "EraEntered", "player": 1, "era": 2, "first": false },
                { "type": "UnitSpecialized", "unit": 7, "owner": 0, "unit_kind": "Spearman", "perk": "Shock", "at": { "q": 1, "r": 1 } },
                { "type": "WarDeclared", "relation": relation(2, 3) },
                { "type": "WarDeclared", "relation": relation(0, 1) },
            ]),
        );
        let got = titles(&r);
        let counts: Vec<(&str, usize)> = got.iter().map(|(t, rows)| (*t, rows.len())).collect();
        assert_eq!(
            counts,
            [("War", 1), ("Your empire", 3), ("The world", 1)],
            "{got:?}"
        );
        assert!(
            got[1].1.iter().any(|l| l.contains("specialized in Shock")),
            "{got:?}"
        );
        assert!(got[1].1[0].contains("Iron"), "the shortage leads: {got:?}");
        assert!(
            got[1]
                .1
                .iter()
                .any(|l| l.starts_with("You researched Masonry")),
            "{got:?}"
        );
        assert!(got[2].1.iter().any(|l| l.contains("Turin")), "{got:?}");
    }

    /// Long lines leave room for fewer of them, whole ones; one line always shows.
    #[test]
    fn the_summary_stops_before_it_covers_the_map() {
        let lines = |lengths: &[usize]| {
            let rows = lengths.iter().map(|n| Row {
                icon: "city".into(),
                text: "a".repeat(*n),
                more: None,
                tone: Tone::Neutral,
                event: None,
                at: None,
                weight: 0,
                falling: None,
                race: false,
            });
            let report = Report {
                turn: 1,
                sections: vec![Section {
                    title: "War",
                    rows: rows.collect(),
                }],
            };
            let shown = summary(&report, 4);
            shown.iter().map(|l| l.text.len()).collect::<Vec<_>>()
        };
        assert_eq!(lines(&[30; 6]), [30; 4]);
        assert_eq!(lines(&[110, 30, 30]), [110, 30]);
        assert_eq!(lines(&[100, 100, 30]), [100]);
        assert_eq!(lines(&[400, 30]), [400]);
    }

    /// A victory hold, its end and the game's end lead the report, so a turn full of long war lines still shows
    /// them in the summary.
    #[test]
    fn the_victory_race_leads_a_long_turn() {
        let relation = json!({ "a": 0, "b": 1, "state": "War", "effective_turn": 9, "guarantee_until": 0,
            "version": 1, "war_id": 1, "declarers": [1] });
        let news = [
            (
                json!({ "type": "VictoryHoldStarted", "team": 1, "vp": 10, "target": 10, "turns_needed": 10 }),
                "must hold it",
            ),
            (
                json!({ "type": "VictoryHoldBroken", "team": 1, "turns_held": 3, "vp": 9, "target": 10 }),
                "was broken",
            ),
            (
                json!({ "type": "GameWon", "team": 1, "reason": "another way" }),
                "Aztecs win",
            ),
            (
                json!({ "type": "GameDrawn", "reason": "the top teams are tied" }),
                "draw",
            ),
        ];
        for (event, words) in news {
            let mut events = vec![json!({ "type": "WarDeclared", "relation": relation }); 6];
            events.extend(vec![
                json!({ "type": "SupplyShortage", "player": 0, "resource": "Iron", "idle": 2, "supplied": 0, "used": 2 });
                6
            ]);
            events.push(event);
            let r = told(|_| {}, json!(events));
            assert_eq!(r.sections[0].title, "Victory race");
            assert_eq!(r.sections[0].rows.len(), 1);
            let shown = summary(&r, 4);
            assert!(shown[0].text.contains(words), "{shown:?}");
        }
    }

    /// Two of the player's cities under attack, the second at 0 health, and one more taken.
    #[test]
    fn a_siege_is_told_once_and_the_city_about_to_fall_leads() {
        let mut view = player_view(&new_game(&solo_setup(7, Faction::Switzerland)), PlayerId(0));
        view.diplomacy.met = view.players.iter().map(|p| p.team).collect();
        let home = view.cities.iter().find(|c| c.owner == view.me).unwrap();
        let home = home.clone();
        view.cities.clear();
        for (i, (name, hp)) in [("Bern", 150), ("Basel", 0), ("Biel", 100)]
            .into_iter()
            .enumerate()
        {
            let mut c = home.clone();
            c.id = legatum_core::CityId(900 + i as u32);
            c.pos = legatum_core::Hex::new(home.pos.q + 4 * i as i32, home.pos.r);
            (c.name, c.hp) = (name.into(), hp);
            view.cities.push(c);
        }
        let before = view.clone();
        view.cities[2].owner = PlayerId(1);
        let strength = json!({ "total": 10, "parts": [] });
        let battle = |city: usize, hp: i32| {
            json!({ "type": "Battle", "attacker": 990 + city, "attacker_owner": 1,
                "defender": { "kind": "City", "city": 900 + city, "owner": 0 }, "at": view.cities[city].pos,
                "attacker_strength": strength, "defender_strength": strength, "damage_to_attacker": 0,
                "damage_to_defender": 50, "attacker_roll": 100, "defender_roll": 100, "attacker_hp_after": 100,
                "defender_hp_after": hp, "ranged": true, "meeting": false })
        };
        let events: Vec<VisibleEvent> = serde_json::from_value(json!([
            battle(0, 150),
            battle(1, 0),
            battle(2, 0),
            { "type": "CityBombarded", "city": 901, "owner": 0, "by": 1, "at": view.cities[1].pos,
                "population_lost": 1, "population_left": 4 },
            { "type": "CityCaptured", "city": 902, "from": 0, "to": 1 },
        ]))
        .unwrap();
        let r = report(Some(&before), &view, 9, &events);
        let got = titles(&r);
        assert_eq!(got.len(), 1, "{got:?}");
        let war = &got[0].1;
        assert_eq!(war.len(), 4, "{war:?}");
        assert!(war[0].starts_with("Basel was attacked: "), "{war:?}");
        assert!(war[1].contains("captured Biel from you"), "{war:?}");
        assert!(war[2].starts_with("Bern was attacked: "), "{war:?}");
        assert!(war[3].contains("Basel lost 1 population"), "{war:?}");
        // VP won the same turn leads the report, but not the summary.
        let mut events = events;
        events.push(
            serde_json::from_value(
                json!({ "type": "FactionGoalCompleted", "player": 0, "faction": "Switzerland", "vp": 2 }),
            )
            .unwrap(),
        );
        let r = report(Some(&before), &view, 9, &events);
        assert_eq!(r.sections[0].title, "Victory race");
        let shown = summary(&r, 4);
        assert!(
            shown[0].text.starts_with("Basel was attacked: "),
            "{shown:?}"
        );
        assert!(shown[1].text.contains("+2 VP"), "{shown:?}");
    }

    /// A city about to fall is the summary's first line, before the Victory race's, and shows whatever its
    /// length; of three, the first two do (yours ahead of a teammate's). A victory hold shows after them, whatever
    /// the space; other Victory race news does not.
    #[test]
    fn the_first_two_cities_about_to_fall_lead_the_summary() {
        let row = |text: &str, falling: Option<Falling>| Row {
            icon: "city".into(),
            text: text.repeat(110),
            more: None,
            tone: Tone::Bad,
            event: None,
            at: None,
            weight: if falling.is_some() { 3 } else { 2 },
            falling,
            race: text == "h",
        };
        let section = |title, rows| Section { title, rows };
        let r = Report {
            turn: 1,
            sections: vec![
                section("Victory race", vec![row("v", None), row("h", None)]),
                section(
                    "War",
                    vec![
                        row("a", Some(Falling::Own)),
                        row("b", Some(Falling::Own)),
                        row("c", Some(Falling::Own)),
                        row("d", None),
                    ],
                ),
            ],
        };
        let shown = summary(&r, 4);
        let first: Vec<&str> = shown.iter().map(|l| &l.text[..1]).collect();
        assert_eq!(first, ["a", "b", "h"]);

        // Two teammate falling cities never crowd out your own falling city or a victory hold.
        let r = Report {
            turn: 1,
            sections: vec![
                section("Victory race", vec![row("h", None)]),
                section(
                    "War",
                    vec![
                        row("t", Some(Falling::Teammate)),
                        row("u", Some(Falling::Teammate)),
                        row("o", Some(Falling::Own)),
                    ],
                ),
            ],
        };
        let shown = summary(&r, 4);
        let first: Vec<&str> = shown.iter().map(|l| &l.text[..1]).collect();
        assert_eq!(first, ["o", "t", "h"]);
    }

    /// A teammate's city at 0 health names its owner, leads War and the summary (behind your own falling cities),
    /// keeps a rival's victory hold visible, and never mistakes a rival's falling city for ours.
    #[test]
    fn a_teammates_city_about_to_fall_leads_war_and_keeps_own_and_hold() {
        let mut view = player_view(&new_game(&solo_setup(7, Faction::Switzerland)), PlayerId(0));
        // Put player 1 on our team as Rome; player 2 is a rival (Sparta) and player 3 holds VP.
        view.players[1].team = view.team;
        view.players[1].faction = Faction::Rome;
        view.players[1].name = "Rome".into();
        view.players[2].faction = Faction::Sparta;
        view.players[2].name = "Sparta".into();
        view.diplomacy.met = view.players.iter().map(|p| p.team).collect();

        let home = view
            .cities
            .iter()
            .find(|c| c.owner == view.me)
            .unwrap()
            .clone();
        view.cities.clear();
        for (i, (name, owner, hp, visible)) in [
            ("Bern", PlayerId(0), 150, true), // 0: own city, hurt but not falling
            ("Antium", PlayerId(1), 0, true), // 1: teammate's city, falling
            ("Basel", PlayerId(0), 0, true),  // 2: own city, falling
            ("Argos", PlayerId(2), 0, true),  // 3: non-teammate rival's city, at 0 health
            ("Hidden", PlayerId(1), 0, false), // 4: fogged (defensive Pillar 6 check)
        ]
        .into_iter()
        .enumerate()
        {
            let mut c = home.clone();
            c.id = legatum_core::CityId(910 + i as u32);
            c.owner = owner;
            c.pos = legatum_core::Hex::new(home.pos.q + 4 * i as i32, home.pos.r);
            c.name = name.into();
            c.hp = hp;
            c.visible = visible;
            view.cities.push(c);
        }
        let mut before = view.clone();
        for c in &mut before.cities {
            c.hp = 200;
        }
        let strength = json!({ "total": 10, "parts": [] });
        let battle = |city: usize, attacker_owner: u8, defender_owner: u8, hp: i32| {
            json!({
                "type": "Battle",
                "attacker": 980 + city,
                "attacker_owner": attacker_owner,
                "defender": { "kind": "City", "city": 910 + city, "owner": defender_owner },
                "at": view.cities[city].pos,
                "attacker_strength": strength,
                "defender_strength": strength,
                "damage_to_attacker": 0,
                "damage_to_defender": 200,
                "attacker_roll": 100,
                "defender_roll": 100,
                "attacker_hp_after": 100,
                "defender_hp_after": hp,
                "ranged": false,
                "meeting": false,
            })
        };

        // Case 1: Only teammate's city is falling, alongside our own non-falling siege and a VP goal.
        let events: Vec<VisibleEvent> = serde_json::from_value(json!([
            battle(0, 2, 0, 150),
            battle(1, 2, 1, 0),
            battle(3, 0, 2, 0),
            { "type": "FactionGoalCompleted", "player": 0, "faction": "Switzerland", "vp": 2 },
        ]))
        .unwrap();
        let r = report(Some(&before), &view, 9, &events);
        let got = titles(&r);
        let war = &got.iter().find(|(t, _)| *t == "War").unwrap().1;
        assert!(
            war[0].starts_with("Rome's city Antium was attacked: "),
            "teammate's falling city leads War: {war:?}"
        );
        assert!(
            war[0].contains("at 0 health"),
            "teammate's falling city names its 0-health state: {war:?}"
        );
        assert!(
            !war.iter().any(|l| l.starts_with("Argos was attacked:")),
            "non-teammate rival's falling city never appears as our siege: {war:?}"
        );
        let shown = summary(&r, 4);
        assert!(
            shown[0]
                .text
                .starts_with("Rome's city Antium was attacked: "),
            "teammate's falling city leads summary: {shown:?}"
        );

        // Case 2: Teammate's falling city battle arrives BEFORE our own falling city, plus a rival's victory hold.
        // Own falling city sorts first, teammate's second, and the rival's victory hold is never dropped.
        let rival_team = view.players[2].team.0;
        let events: Vec<VisibleEvent> = serde_json::from_value(json!([
            battle(1, 2, 1, 0),
            battle(2, 2, 0, 0),
            battle(0, 2, 0, 150),
            battle(3, 3, 2, 0),
            battle(4, 2, 1, 0),
            { "type": "VictoryHoldStarted", "team": rival_team, "vp": 10, "target": 10, "turns_needed": 10 },
        ]))
        .unwrap();
        let r = report(Some(&before), &view, 9, &events);
        let got = titles(&r);
        let war = &got.iter().find(|(t, _)| *t == "War").unwrap().1;
        assert!(
            war[0].starts_with("Basel was attacked: "),
            "own falling city sorts ahead of teammate's in War: {war:?}"
        );
        assert!(
            war[1].starts_with("Rome's city Antium was attacked: "),
            "teammate's falling city is second in War: {war:?}"
        );
        assert!(
            !war.iter().any(|l| l.starts_with("Argos was attacked:")),
            "rival's falling city is never treated as ours: {war:?}"
        );
        // Fogged city is not promoted to falling (Pillar 6).
        let hidden_row = r
            .sections
            .iter()
            .flat_map(|s| &s.rows)
            .find(|row| row.text.contains("Hidden"))
            .unwrap();
        assert_eq!(hidden_row.falling, None);

        let shown = summary(&r, 4);
        assert!(
            shown[0].text.starts_with("Basel was attacked: "),
            "own falling city leads summary: {shown:?}"
        );
        assert!(
            shown[1]
                .text
                .starts_with("Rome's city Antium was attacked: "),
            "teammate's falling city is second in summary: {shown:?}"
        );
        assert!(
            shown.iter().any(|l| l.text.contains("must hold it")),
            "rival's victory hold always shows beside falling cities: {shown:?}"
        );

        // Case 3: Plural-people teammate uses "The <People>' city ..." wording.
        view.players[1].faction = Faction::Mongols;
        view.players[1].name = "Mongols".into();
        before.players[1].faction = Faction::Mongols;
        before.players[1].name = "Mongols".into();
        let events: Vec<VisibleEvent> =
            serde_json::from_value(json!([battle(1, 2, 1, 0)])).unwrap();
        let r = report(Some(&before), &view, 9, &events);
        let shown = summary(&r, 4);
        assert!(
            shown[0]
                .text
                .starts_with("The Mongols' city Antium was attacked: "),
            "plural teammate keeps article and possessive: {shown:?}"
        );
    }

    /// An offer of Peace to the player is War news, and any offer to it comes before routine news in the summary.
    #[test]
    fn an_offer_to_the_player_is_not_buried() {
        for (kind, to, section) in [
            ("Peace", 0, "War"),
            ("Trade", 0, "The world"),
            ("Peace", 1, "The world"),
        ] {
            let r = told(
                |_| {},
                json!([
                    { "type": "TechResearched", "player": 0, "tech": "Masonry" },
                    { "type": "ProposalCreated", "proposal": { "id": 1, "kind": kind, "from": 1 - to, "to": to,
                        "proposer": 1 - to, "created_turn": 9, "respond_by": 12, "relation_version": 1 } },
                ]),
            );
            let got = titles(&r);
            let at = got.iter().find(|(t, _)| *t == section);
            let offer = &at.unwrap_or_else(|| panic!("{got:?}")).1[0];
            assert!(offer.contains("answer by turn 12"), "{got:?}");
            let first = &summary(&r, 4)[0].text;
            assert_eq!(first == offer, to == 0, "{kind} to {to}: {first}");
        }
    }

    /// A goal's step that wins no VP is in the Victory race section, but below a unit lost in the summary.
    #[test]
    fn a_goals_step_never_comes_before_a_loss() {
        let steps = [
            json!({ "type": "TombStarted", "player": 0, "turns": 0 }),
            json!({ "type": "TombPaused", "player": 0, "turns": 2 }),
            json!({ "type": "SakokuClosed", "player": 0 }),
            json!({ "type": "SakokuReopened", "player": 0, "turns": 2 }),
            json!({ "type": "WildCalled", "player": 0, "camps": 2 }),
            json!({ "type": "SignalBroadcast", "from": 1, "receivers": [0], "techs_each": 1 }),
            json!({ "type": "RoadsLaid", "owner": 0, "city": 900, "at": { "q": 1, "r": 1 }, "linked": 2 }),
            json!({ "type": "MegaprojectStarted", "city": 900, "owner": 0, "building": "YamRelayStation" }),
            json!({ "type": "TreatiseBegun", "player": 0, "era": 2, "price": 90, "paid": 30 }),
            json!({ "type": "TributeBegun", "player": 0, "era": 2, "price": 90 }),
            json!({ "type": "LevyEnded", "player": 0 }),
        ];
        let lost = json!({ "type": "UnitDestroyed", "unit": 990, "owner": 0, "unit_kind": "Archer",
            "at": { "q": 1, "r": 1 }, "unit_name": null });
        for step in steps {
            let r = told(|_| {}, json!([step, lost]));
            let got = titles(&r);
            assert_eq!((got[0].0, got[1].0), ("Victory race", "War"), "{got:?}");
            let shown = summary(&r, 4);
            assert_eq!(shown[0].text, got[1].1[0], "{step}");
        }
        let scored = json!([
            { "type": "SakokuReopened", "player": 0, "turns": 20 },
            { "type": "FactionGoalLost", "player": 0, "faction": "Japan", "vp": 2 },
            lost,
        ]);
        let r = told(|_| {}, scored);
        assert!(summary(&r, 4)[0].text.contains("reopened"));
    }

    /// The player's own VP changes are the race's news; a rival's stay in The world.
    #[test]
    fn the_players_own_goals_go_in_the_victory_race() {
        let r = told(
            |_| {},
            json!([
                { "type": "FactionGoalCompleted", "player": 0, "faction": "Switzerland", "vp": 2 },
                { "type": "FactionGoalLost", "player": 0, "faction": "Switzerland", "vp": 2 },
            ]),
        );
        let got = titles(&r);
        assert_eq!(got.len(), 1, "{got:?}");
        assert_eq!((got[0].0, got[0].1.len()), ("Victory race", 2), "{got:?}");
        assert!(got[0].1[0].contains("lost"), "the loss leads: {got:?}");
    }

    /// A long line's row is its first sentence; the rest is kept for under it, and never in the summary.
    #[test]
    fn a_row_is_one_sentence_and_a_shortage_beats_a_citys_own_shot() {
        let strength = json!({ "total": 10, "parts": [] });
        let r = told(
            |view| {
                let me = view.me;
                let c = view.cities.iter_mut().find(|c| c.owner == me).unwrap();
                c.id = legatum_core::CityId(900);
            },
            json!([
                { "type": "Battle", "attacker": { "city": 900 }, "attacker_owner": 0,
                    "defender": { "kind": "Unit", "unit": 991, "owner": 1, "unit_kind": "Archer" },
                    "at": { "q": 1, "r": 1 }, "attacker_strength": strength, "defender_strength": strength,
                    "damage_to_attacker": 0, "damage_to_defender": 50, "attacker_roll": 100, "defender_roll": 100,
                    "attacker_hp_after": 200, "defender_hp_after": 50, "ranged": true, "meeting": false },
                { "type": "SupplyShortage", "player": 0, "resource": "Iron", "idle": 2, "supplied": 0, "used": 2 },
            ]),
        );
        let row = r
            .sections
            .iter()
            .flat_map(|s| &s.rows)
            .find(|r| r.text.contains("Iron"));
        let row = row.unwrap();
        assert!(
            row.text.ends_with('.') && !row.text.contains(". "),
            "{row:?}"
        );
        assert!(
            row.more.as_ref().is_some_and(|m| m.contains("Iron")),
            "{row:?}"
        );
        let shown = summary(&r, 4);
        assert_eq!(shown[0].text, row.text);
        assert!(shown[1].text.contains("fired on"), "{shown:?}");
    }

    /// An empire the player has not met is never named (`app/src/empires.ts::unmetTeam`).
    #[test]
    fn an_unmet_empire_is_not_named() {
        let name = std::cell::RefCell::new(String::new());
        let r = told(
            |view| {
                view.diplomacy.met.clear();
                *name.borrow_mut() = view.players[1].name.clone();
            },
            json!([
                { "type": "EraEntered", "player": 1, "era": 3, "first": true },
                { "type": "AgeBegan", "era": 3, "first": 1 },
                { "type": "PlayerEliminated", "player": 1 },
                { "type": "CityFounded", "city": 900, "owner": 1, "name": "Turin", "at": { "q": 1, "r": 1 } },
            ]),
        );
        let got = titles(&r);
        assert!(!got.is_empty());
        for line in got.iter().flat_map(|(_, rows)| rows) {
            assert!(!line.contains(name.borrow().as_str()), "{line}");
        }
    }

    /// The report opens once a turn has ended, it holds every line of the summary, and closing it puts it away.
    #[test]
    fn the_report_holds_the_summary_and_more() {
        let setup = solo_setup(7, Faction::Switzerland);
        let mut s = ClientSession::new(&serde_json::to_string(&setup).unwrap()).unwrap();
        s.call(r#"{"m":"plan_ahead","on":false}"#).unwrap();
        let snap = s.call(r#"{"m":"open_report"}"#).unwrap();
        assert!(snap.report.is_none() && snap.notice.is_some());
        let mut longest = 0;
        for _ in 0..15 {
            let snap = s.call(r#"{"m":"end_turn"}"#).unwrap();
            let lines = snap.last_turn.unwrap()["lines"].clone();
            let snap = s.call(r#"{"m":"open_report"}"#).unwrap();
            let report = snap.report.expect("the report is open");
            assert_eq!(report.turn + 1, snap.turn);
            let all: Vec<_> = report
                .sections
                .iter()
                .flat_map(|x| x.rows.iter().map(|r| (json!(r.text), json!(r.tone))))
                .collect();
            for line in lines.as_array().unwrap() {
                let line = (line["text"].clone(), line["tone"].clone());
                assert!(all.contains(&line), "{line:?} is not in {all:?}");
            }
            longest = longest.max(all.len());
            let snap = s.call(r#"{"m":"close_page"}"#).unwrap();
            assert!(snap.report.is_none());
        }
        assert!(longest > 0, "fifteen turns had something to report");
    }
}
