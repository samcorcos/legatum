//! The finished game's report in the native session: opened by the end's filled button, back to the end, away to
//! the map.

use legatum_client::postgame::GameReport;
use legatum_native::session::{ClientSession, Snapshot};
use serde_json::json;

const SWISS_WIN: &str =
    include_str!("../../wasm/tests/fixtures/saves/postgame-swiss-win-t203.current.legatum");

/// Two teams of two; yours held 20 of 20 VP.
const TEAM_WIN: &str =
    include_str!("../../wasm/tests/fixtures/saves/postgame-team-win-t302.current.legatum");

fn call(s: &mut ClientSession, request: serde_json::Value) -> Snapshot {
    s.call(&request.to_string()).expect("the session answers")
}

fn open(save: &str) -> (ClientSession, GameReport) {
    let mut s = ClientSession::open_file(save).unwrap();
    let snap = call(&mut s, json!({ "m": "snapshot" }));
    let shown = snap.shown_turn;
    let end = snap.moment.expect("a finished game opens on its end");
    let kicker = end.kicker.clone();
    assert_eq!(
        (end.kind, end.primary.as_str(), end.later, end.later_action),
        ("victory", "Game report", Some("View the map"), None)
    );
    assert!(snap.game_report.is_none());
    let snap = call(&mut s, json!({ "m": "dismiss_moment", "act": true }));
    assert!(snap.moment.is_none());
    let report = snap.game_report.expect("the report is open");
    // The map, the plate, the charts and the win's own line name one last turn.
    let last = report.story.last().unwrap().turn;
    assert_eq!(kicker, format!("Turn {last}"));
    assert_eq!((report.measures[0].last_turn, shown), (last, last));
    (s, report)
}

#[test]
fn the_end_opens_the_report_and_back_returns_to_it() {
    let (mut s, _) = open(SWISS_WIN);
    let snap = call(&mut s, json!({ "m": "show_end" }));
    assert!(snap.game_report.is_none());
    assert_eq!(snap.moment.map(|m| m.kind), Some("victory"));
    let snap = call(&mut s, json!({ "m": "dismiss_moment", "act": true }));
    assert!(snap.game_report.is_some());
    let snap = call(&mut s, json!({ "m": "close_page" }));
    assert!(snap.game_report.is_none() && snap.moment.is_none());
}

#[test]
fn the_report_holds_the_standings_the_lines_and_the_battles() {
    let (_, report) = open(SWISS_WIN);
    let first = &report.standings[0];
    assert_eq!(
        (first.name.as_str(), first.fate.as_deref(), first.mine),
        ("You", Some("Won the game"), true)
    );
    // The end plate, the standings and the chart agree on the target it held.
    assert_eq!(first.value, "10 VP");
    assert!(report.team_total.is_none());
    // An empire still in the game says nothing more.
    assert!(report.standings.iter().any(|s| s.alive && s.fate.is_none()));
    assert_eq!(report.standings.len(), 8);
    assert_eq!(report.story.len(), 8);
    assert_eq!(
        report.story.last().unwrap().text,
        "You won by holding the 10 VP target for 10 turns"
    );
    assert!(!report.tallies.is_empty() && !report.battles.is_empty());

    // This game was recorded before Territory and Production were kept.
    let labels: Vec<_> = report.measures.iter().map(|m| m.label).collect();
    assert_eq!(
        labels,
        [
            "VP",
            "Cities",
            "Population",
            "Science",
            "Technologies",
            "Gold",
            "Army points"
        ]
    );
    for m in &report.measures {
        // Yours is the one unbroken line, and no two empires share a pattern or an ink.
        let mut styles: Vec<_> = m.lines.iter().map(|l| l.style).collect();
        styles.sort();
        assert_eq!(styles, (0..8).collect::<Vec<_>>(), "{}", m.label);
        assert_eq!(m.lines.iter().find(|l| l.style == 0).unwrap().name, "You");
        let inks: std::collections::BTreeSet<_> = m.lines.iter().map(|l| &l.ink).collect();
        assert_eq!(inks.len(), 8, "{}", m.label);
        assert!(m.lines.iter().all(|l| l.ink.len() == 7));
        // Every point is on the chart.
        let turns = (m.last_turn - m.first_turn + 1) as usize;
        for l in &m.lines {
            assert!(!l.values.is_empty() && l.values.len() <= turns);
            assert!(l.values.iter().all(|v| (m.low..=m.high).contains(v)));
        }
        assert!(m.spoken.contains(" You ended with "), "{}", m.spoken);
    }
    let vp = &report.measures[0];
    assert_eq!(vp.note, "VP at the end of each turn");
    assert_eq!(vp.target, Some(10));
    assert_eq!(
        vp.spoken,
        "VP, turns 1 to 202. You ended with 10. You had the most: 10, on turn 193. The target was 10 VP."
    );
    // Whole numbers aloud, however long.
    assert_eq!(
        report.measures[5].spoken,
        "Gold, turns 1 to 202. You ended with 1,607. You had the most: 1,884, on turn 185."
    );
}

#[test]
fn a_team_win_gives_the_teams_total_and_draws_no_target() {
    let (_, report) = open(TEAM_WIN);
    let total = report.team_total.unwrap();
    assert_eq!((&*total.name, &*total.value), ("Your team", "20 VP"));
    let won: Vec<_> = report
        .standings
        .iter()
        .filter(|s| s.fate.as_deref() == Some("Won the game"))
        .map(|s| (s.name.as_str(), s.value.as_str(), s.mine))
        .collect();
    assert_eq!(won, [("Mongols", "13 VP", true), ("You", "7 VP", true)]);
    let vp = &report.measures[0];
    assert_eq!((vp.target, vp.high), (None, 13));
    assert!(!vp.spoken.contains("target"), "{}", vp.spoken);
}
