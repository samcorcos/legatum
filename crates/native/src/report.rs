//! The turn report of the native screens (`plans/native-client.md` Phase 2b): what the last turn did, from the
//! events the player saw. The lines are the web's, word for word (`legatum_client::report`, the port of
//! `app/src/format.ts`); this puts them in the phone report's three sections, after a Victory race section of
//! its own, most important first (`app/src/mobile/sheets/turnRows.ts::reportSections`). The end-of-turn summary is
//! its first few lines.
//!
//! It lists the lines that concern the player, the ones that concern everyone, and a few public ones about a rival
//! (`public`). Moves are left out, as on the web's phone screens.

use legatum_client::report::{Category, ReportLine, Tone, format_events};
use legatum_core::event_visibility::VisibleEvent;
use legatum_core::view::PlayerView;
use legatum_core::{Event, Hex};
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
    pub text: String,
    /// "good", "bad" or "neutral".
    pub tone: Tone,
    /// Where it happened, for Show on the map.
    pub at: Option<Hex>,
    #[serde(skip)]
    weight: u8,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Victory,
    War,
    Empire,
    World,
}

/// A victory hold and the game's end come before everything else, so a long turn never buries them.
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
    let mut rows: Vec<(Part, Row)> = format_events(before, view, events)
        .into_iter()
        .filter_map(|l| {
            let event = l.event.and_then(|i| match &events[i] {
                VisibleEvent::Complete(e) => Some(e),
                VisibleEvent::Spatial(_) => None,
            });
            let ours = l.players.is_empty() || l.players.contains(&view.me);
            if !ours && !event.is_some_and(|e| public(e, &l)) {
                return None;
            }
            let part = part(view, &l, event)?;
            let row = Row {
                weight: l.weight + u8::from(event.is_some_and(|e| leads(view, e))),
                text: l.text,
                tone: l.tone,
                at: l.at,
            };
            Some((part, row))
        })
        .collect();
    // Most important first in each section; a loss before a gain of the same weight (the web's order).
    rows.sort_by_key(|(_, r)| (std::cmp::Reverse(r.weight), r.tone != Tone::Bad));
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
const SUMMARY_ROWS: usize = 8;
const ROW_CHARS: usize = 34;

/// The lines the end-of-turn summary shows: the report's first, in its sections' order. A line is
/// never cut, so the ones that would cover too much of the map are left to the report; the first always shows.
pub fn summary(report: &Report, most: usize) -> Vec<String> {
    let mut rows = 0;
    report
        .sections
        .iter()
        .flat_map(|s| s.rows.iter().map(|r| r.text.clone()))
        .take(most)
        .enumerate()
        .take_while(|(i, text)| {
            rows += text.chars().count().div_ceil(ROW_CHARS);
            *i == 0 || rows <= SUMMARY_ROWS
        })
        .map(|(_, text)| text)
        .collect()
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

/// News that leads its section: a city that changed hands, a War the player is now in.
fn leads(view: &PlayerView, e: &Event) -> bool {
    match e {
        Event::CityCaptured { .. } => true,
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
            e if our_war(view, e) => return Some(Part::War),
            _ => {}
        }
    }
    Some(match l.category {
        Category::Losses | Category::Attack | Category::Combat => Part::War,
        Category::Cities | Category::Economy | Category::Science | Category::Orders => Part::Empire,
        Category::Diplomacy | Category::Victory | Category::Discoveries => Part::World,
        Category::Movement => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::{Report, Row, Section, Tone, report, summary};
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
                { "type": "WarDeclared", "relation": relation(2, 3) },
                { "type": "WarDeclared", "relation": relation(0, 1) },
            ]),
        );
        let got = titles(&r);
        let counts: Vec<(&str, usize)> = got.iter().map(|(t, rows)| (*t, rows.len())).collect();
        assert_eq!(
            counts,
            [("War", 1), ("Your empire", 2), ("The world", 1)],
            "{got:?}"
        );
        assert!(got[1].1[0].contains("Iron"), "the shortage leads: {got:?}");
        assert!(got[1].1[1].starts_with("You researched Masonry"), "{got:?}");
        assert!(got[2].1.iter().any(|l| l.contains("Turin")), "{got:?}");
    }

    /// Long lines leave room for fewer of them, whole ones; one line always shows.
    #[test]
    fn the_summary_stops_before_it_covers_the_map() {
        let lines = |lengths: &[usize]| {
            let rows = lengths.iter().map(|n| Row {
                text: "a".repeat(*n),
                tone: Tone::Neutral,
                at: None,
                weight: 0,
            });
            let report = Report {
                turn: 1,
                sections: vec![Section {
                    title: "War",
                    rows: rows.collect(),
                }],
            };
            let shown = summary(&report, 4);
            shown.iter().map(String::len).collect::<Vec<_>>()
        };
        assert_eq!(lines(&[30; 6]), [30; 4]);
        assert_eq!(lines(&[210, 30, 30]), [210, 30]);
        assert_eq!(lines(&[150, 150, 30]), [150]);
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
                "wins",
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
            assert!(shown[0].contains(words), "{shown:?}");
        }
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

    /// The report opens once a turn has ended, its lines lead with the summary's, and closing it puts it away.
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
            let lines: Vec<String> =
                serde_json::from_value(snap.last_turn.unwrap()["lines"].clone()).unwrap();
            let snap = s.call(r#"{"m":"open_report"}"#).unwrap();
            let report = snap.report.expect("the report is open");
            assert_eq!(report.turn + 1, snap.turn);
            let all: Vec<&str> = report
                .sections
                .iter()
                .flat_map(|x| x.rows.iter().map(|r| r.text.as_str()))
                .collect();
            assert_eq!(
                all[..lines.len()],
                lines.iter().map(String::as_str).collect::<Vec<_>>()[..]
            );
            longest = longest.max(all.len());
            let snap = s.call(r#"{"m":"close_page"}"#).unwrap();
            assert!(snap.report.is_none());
        }
        assert!(longest > 0, "fifteen turns had something to report");
    }
}
