//! The native screens' game moments (`crates/native/src/moments.rs`), found by playing real sessions until each
//! fires: a new Age's score check and your own new era from research, a city lost and your empire's fall to a
//! neighbour you never answer, and the end of a game at its turn limit. Each moment queues behind the last, shows
//! one at a time, and goes away with its own button.

use legatum_core::{Faction, Order, TeamId};
use legatum_native::moments::Moment;
use legatum_native::session::{ClientSession, PickerSnapshot, Snapshot, solo_setup};
use serde_json::json;

fn call(s: &mut ClientSession, request: serde_json::Value) -> Snapshot {
    s.call(&request.to_string()).expect("the session answers")
}

/// Research the first technology on offer when nothing is queued, so the empire moves through the eras.
fn keep_researching(s: &mut ClientSession) {
    let snap = call(s, json!({ "m": "snapshot" }));
    if !snap.research.queue.is_empty() {
        return;
    }
    let snap = call(s, json!({ "m": "open_research" }));
    if let Some(PickerSnapshot::Research { rows, .. }) = snap.picker
        && let Some(row) = rows.iter().find(|r| r.blocked.is_none())
    {
        call(s, json!({ "m": "research", "tech": row.item }));
    }
    call(s, json!({ "m": "close_picker" }));
}

/// End turns (researching when `research`) until `want` has seen a moment it likes, or `turns` run out. Every
/// moment seen is put away: Pay the price and Choose research with their filled button (checked to do what they
/// say), the rest with the quiet one. All are returned in order.
fn play_until(
    s: &mut ClientSession,
    research: bool,
    turns: u32,
    want: impl Fn(&Moment) -> bool,
) -> Vec<Moment> {
    let mut seen = Vec::new();
    for _ in 0..turns {
        if research {
            keep_researching(s);
        }
        let mut snap = call(s, json!({ "m": "end_turn" }));
        while let Some(m) = snap.moment.clone() {
            assert!(
                m.lines.len() <= 3,
                "a plate says at most three lines: {m:?}"
            );
            // Several technologies on one plate need no kicker over "3 technologies"; the raid film has only its title.
            assert!(!m.title.is_empty(), "{m:?}");
            assert!(
                !m.kicker.is_empty() || matches!(m.kind, "tech" | "raid"),
                "{m:?}"
            );
            seen.push(m.clone());
            snap = match m.action {
                // Pay the price queues the card's payment as this turn's order.
                Some("pay") => {
                    let next = call(s, json!({ "m": "dismiss_moment", "act": true }));
                    let pay = Order::Action {
                        action: legatum_core::orders::Action::PayAgeCard {
                            era: m.era.expect("the Age to pay"),
                            units: Vec::new(),
                        },
                    };
                    assert_ne!(m.primary, "Pay the price", "the button names the price");
                    if next.orders.contains(&pay) {
                        // Its row in This turn says what it does, and its × takes it back.
                        let paying =
                            format!("Paying {} at turn end", m.card.as_ref().unwrap().name);
                        let list = call(s, json!({ "m": "open_this_turn" }));
                        let page = list.turn_list.page;
                        if let Some(page) = page {
                            let row = page.orders.iter().find(|r| r.title == paying);
                            let row = row.unwrap_or_else(|| panic!("{:?}", page.orders)).clone();
                            let cancelled = call(s, row.cancel.unwrap());
                            assert!(!cancelled.orders.contains(&pay));
                            call(s, json!({ "m": "close_page" }));
                        } else {
                            // The next moment is up: nothing opens under it.
                            assert!(list.moment.is_some());
                            let cancelled = call(s, json!({ "m": "cancel_age_payment" }));
                            assert!(!cancelled.orders.contains(&pay));
                        }
                    } else {
                        assert!(next.notice.is_some(), "told why not: {next:?}");
                    }
                    next
                }
                // Choose research opens the research picker.
                Some("research") => {
                    let next = call(s, json!({ "m": "dismiss_moment", "act": true }));
                    assert!(matches!(next.picker, Some(PickerSnapshot::Research { .. })));
                    keep_researching(s);
                    call(s, json!({ "m": "snapshot" }))
                }
                _ => call(s, json!({ "m": "dismiss_moment" })),
            };
            assert!(snap.picker.is_some() || snap.moment.as_ref().is_none_or(|n| n.id > m.id));
        }
        if seen.iter().any(&want) || snap.finished {
            break;
        }
    }
    seen
}

fn session(setup: legatum_core::GameSetup) -> ClientSession {
    let mut s = ClientSession::new(&serde_json::to_string(&setup).unwrap()).unwrap();
    s.call(r#"{"m":"plan_ahead","on":false}"#).unwrap();
    s
}

/// A new Age's score check reaches every player, and your own new era comes from your own research: the era's
/// painting and film, what it brings, and the score check's VP boxes, standing and Age card.
#[test]
fn an_age_and_your_own_era_fire_as_the_eras_turn() {
    let mut s = session(solo_setup(5, Faction::Switzerland));
    let seen = play_until(&mut s, true, 220, |m| m.kind == "era");
    let age = seen
        .iter()
        .find(|m| m.kind == "age")
        .expect("a score check as the first Age begins");
    assert!(
        age.title.starts_with("The ") && age.title.ends_with(" Age"),
        "{age:?}"
    );
    assert!(age.kicker.starts_with("Age II · turn "), "{age:?}");
    let vp = age.vp.as_ref().expect("the score check shows your VP");
    assert!(vp.target >= vp.have && vp.target > 0, "{vp:?}");
    assert!(age.card.is_some(), "and the Age's card: {age:?}");
    assert!(
        age.lines.iter().any(|l| l.starts_with("You: ")),
        "where you stand: {age:?}"
    );
    assert_eq!(age.art.as_deref(), Some("terrain/eras/classical-1920.jpg"));
    let era = seen
        .iter()
        .find(|m| m.kind == "era")
        .expect("your own entry into the Classical era");
    assert_eq!(era.title, "The Classical Era");
    assert!(era.kicker.starts_with("Era II"), "{era:?}");
    assert!(
        era.lines
            .iter()
            .any(|l| l == "Your cities are rebuilt in the new style."),
        "{era:?}"
    );
    assert!(
        era.film
            .as_deref()
            .is_some_and(|f| f.starts_with("cinematics/classical/") && f.ends_with(".mp4")),
        "the Classical film, as the app carries it: {era:?}"
    );
}

/// A game of you and one neighbour you never answer: it takes your capital, told as a city lost, and with your
/// last city the game ends with its win.
#[test]
fn a_city_lost_and_the_end_fire_when_a_neighbour_takes_everything() {
    let mut setup = legatum_core::GameSetup::standard(3, [Faction::Egypt, Faction::Mongols]);
    setup.players.truncate(2);
    setup.width = 20;
    setup.height = 14;
    setup.players[0].is_human = true;
    setup.players[1].is_human = false;
    setup.players[1].difficulty = legatum_core::AiDifficulty::Hard;
    setup.players[1].team = TeamId(1);
    setup.barbarians = false;
    let mut s = session(setup);
    let seen = play_until(&mut s, false, 260, |m| {
        matches!(m.kind, "fallen" | "defeat")
    });
    let lost = seen
        .iter()
        .find(|m| m.kind == "city_lost")
        .unwrap_or_else(|| panic!("a city lost: {seen:?}"));
    assert_eq!(lost.tone, "bad");
    assert!(lost.lines[0].starts_with("Taken by "), "{lost:?}");
    // The end waits behind it: Continue goes on, and leaves the map where the city stood.
    assert_eq!(
        (lost.primary.as_str(), lost.action),
        ("Continue", Some("show"))
    );
    assert!(lost.at.is_some());
    let end = seen
        .iter()
        .find(|m| matches!(m.kind, "fallen" | "defeat"))
        .unwrap_or_else(|| panic!("your fall: {seen:?}"));
    assert_eq!((end.kind, end.title.as_str()), ("defeat", "Mongols win"));
    assert_eq!(end.lines[0], "Mongols are the last empire standing.");
    assert_eq!(
        (end.primary.as_str(), end.later, end.later_action),
        ("Game report", Some("View the map"), None)
    );
    // Its place numbers come from the ranking.
    assert_eq!(end.standings[0].rank, 1);
    assert!(
        end.film
            .as_deref()
            .is_some_and(|f| f.starts_with("cinematics/defeat/"))
    );
}

/// With a third empire still in the game, losing your last city is your empire's fall: Defeat, the elimination's
/// turn, and the game goes on without you.
#[test]
fn your_fall_fires_when_the_game_goes_on_without_you() {
    let mut setup = legatum_core::GameSetup::standard(3, [Faction::Egypt, Faction::Mongols]);
    setup.players.truncate(3);
    setup.width = 24;
    setup.height = 16;
    for (i, p) in setup.players.iter_mut().enumerate() {
        p.is_human = i == 0;
        p.team = TeamId(i as u8);
        p.difficulty = legatum_core::AiDifficulty::Hard;
    }
    setup.barbarians = false;
    let mut s = session(setup);
    let seen = play_until(&mut s, false, 300, |m| {
        matches!(m.kind, "fallen" | "defeat")
    });
    let fallen = seen
        .iter()
        .find(|m| m.kind == "fallen")
        .unwrap_or_else(|| panic!("your fall: {seen:?}"));
    assert_eq!(fallen.title, "Defeat");
    assert!(
        fallen.kicker.starts_with("Eliminated on turn "),
        "{fallen:?}"
    );
    assert_eq!(
        (fallen.primary.as_str(), fallen.later, fallen.later_action),
        ("View the map", Some("Back to title"), Some("title"))
    );
    assert!(
        fallen
            .lines
            .iter()
            .any(|l| l.starts_with("You were ") && l.ends_with(" when you fell.")),
        "{fallen:?}"
    );
    assert!(!s.snapshot().unwrap().finished, "the game goes on");
}

/// A game at its turn limit ends on the turn it reaches it: Victory, a winner, or a draw, with the reason, the
/// first three, Game report and View the map; Final standings shows it again; loading the finished game opens on its end again.
#[test]
fn the_end_of_the_game_fires_at_the_turn_limit_and_on_loading_it() {
    let mut setup = solo_setup(9, Faction::Rome);
    setup.turn_limit = Some(4);
    let mut s = session(setup);
    let seen = play_until(&mut s, false, 10, |m| {
        matches!(m.kind, "victory" | "defeat" | "draw")
    });
    let end = seen.last().expect("the end of the game");
    assert!(
        matches!(end.kind, "victory" | "defeat" | "draw"),
        "{seen:?}"
    );
    assert_eq!(end.kicker, "Turn 4");
    assert!(!end.lines.is_empty(), "the reason: {end:?}");
    assert!(
        !end.standings.is_empty() && end.standings.len() <= 3,
        "{end:?}"
    );
    assert!(
        end.standings.iter().any(|r| r.mine && r.name == "You"),
        "{end:?}"
    );
    assert_eq!(
        (end.primary.as_str(), end.action, end.later),
        ("Game report", Some("game_report"), Some("View the map"))
    );
    assert!(
        end.standings.iter().all(|r| r.rank >= 1 && r.rank <= 6),
        "{end:?}"
    );
    // Final standings in the game menu shows the end again, once.
    let snap = call(&mut s, json!({ "m": "show_end" }));
    assert_eq!(snap.moment.as_ref().map(|m| m.kind), Some(end.kind));
    let again_shown = snap.moment.unwrap();
    assert!(
        again_shown.replay && again_shown.film.is_none(),
        "shown again: no film, no arrival haptic"
    );
    assert!(!end.replay);
    let snap = call(&mut s, json!({ "m": "show_end" }));
    assert_eq!(snap.moments_waiting, 0);
    call(&mut s, json!({ "m": "dismiss_moment" }));

    let save = s.save(1_000).unwrap();
    let mut again = ClientSession::load(&save).unwrap();
    let snap = again.call(r#"{"m":"snapshot"}"#).unwrap();
    let reopened = snap.moment.expect("a finished game opens on its end");
    assert_eq!((reopened.kind, &reopened.title), (end.kind, &end.title));
    assert_eq!(snap.moments_waiting, 0);
}
