//! Market quotes, finished games and turn reports for the web client.

use std::cell::RefCell;

use legatum_core::event_visibility::VisibleEvent;
use legatum_core::view::PlayerView;
#[cfg(test)]
use legatum_core::{Hex, TeamId};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(tag = "m", rename_all = "snake_case")]
enum Request {
    /// The turn report's lines for each turn's events in `turns`, with this view as the one after it
    /// (`legatum_client::report::format_events_watching`).
    ReportLines {
        before: Option<Box<PlayerView>>,
        turns: Vec<Vec<VisibleEvent>>,
        #[serde(default)]
        watching: bool,
    },
    /// The finished game's report, or null (`legatum_client::postgame`).
    /// Accepts either a narrow `PostGameInput` JSON or a full `PlayerView` JSON.
    GameReport {
        #[serde(default)]
        neutral: bool,
    },
    /// What an order at the world market costs or pays if nobody else trades (`legatum_client::market`). Needs no view.
    Market(legatum_client::market::MarketAsk),
}

thread_local! {
    /// One-entry cache of the last parsed `PlayerView`, keyed by exact JSON bytes.
    /// Consecutive `client_call` invocations against the same turn's view skip re-parsing.
    static LAST_VIEW: RefCell<Option<(String, PlayerView)>> = const { RefCell::new(None) };
}

/// Answer one request about `view` as JSON.
pub fn client_call(view_json: &str, request_json: &str) -> Result<String, String> {
    let request: Request = serde_json::from_str(request_json).map_err(|e| e.to_string())?;
    if let Request::Market(ask) = request {
        return serde_json::to_string(&legatum_client::market::answer(ask))
            .map_err(|e| e.to_string());
    }
    if let Request::GameReport { neutral } = request {
        let input: legatum_client::postgame::PostGameInput =
            serde_json::from_str(view_json).map_err(|e| e.to_string())?;
        let report = legatum_client::postgame::game_report_from_input(&input, neutral);
        return serde_json::to_string(&report).map_err(|e| e.to_string());
    }
    LAST_VIEW.with(|slot| {
        let hit = slot
            .borrow()
            .as_ref()
            .is_some_and(|(json, _)| json == view_json);
        if !hit {
            let parsed: PlayerView = serde_json::from_str(view_json).map_err(|e| e.to_string())?;
            *slot.borrow_mut() = Some((view_json.to_owned(), parsed));
        }
        let guard = slot.borrow();
        let (_, view) = guard.as_ref().expect("LAST_VIEW just populated");
        dispatch_view(view, request).map(|answer| answer.to_string())
    })
}

fn dispatch_view(view: &PlayerView, request: Request) -> Result<Value, String> {
    let answer: Value = match request {
        Request::ReportLines {
            before,
            turns,
            watching,
        } => json!(
            turns
                .iter()
                .map(|events| {
                    legatum_client::report::format_events_watching(
                        before.as_deref(),
                        view,
                        events,
                        watching,
                    )
                })
                .collect::<Vec<_>>()
        ),
        Request::GameReport { .. } | Request::Market(_) => {
            unreachable!("handled before parsing full PlayerView")
        }
    };
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Game;
    use legatum_core::state::{GameSetup, Map};
    use legatum_core::view::{observer_view, observer_view_for, player_view};
    use legatum_core::{Faction, PlayerId, Terrain, UnitKind, game};

    /// WASM `report_lines` formats real `observer_view()` and `observer_view_for(anchor)` JSON in
    /// third-person watcher mode (naming the losing empire, including the anchor seat itself),
    /// while seated `player_view()` preserves `"You got ..."` unless `watching: true` is passed.
    #[test]
    fn report_lines_handles_real_observer_views_and_explicit_watching() {
        let mut setup = GameSetup::standard(7, [Faction::Switzerland, Faction::Mongols]);
        let mut rome = setup.players[1].clone();
        rome.name = "Rome".into();
        rome.faction = Faction::Rome;
        rome.team = TeamId(2);
        setup.players.push(rome);
        let map = Map::new(setup.width, setup.height, Terrain::Grassland);
        let mut s = game::blank_game(&setup, map);
        let found = |s: &mut legatum_core::GameState, p: u8, q: i32, r: i32, name: &str| {
            let u = game::spawn_unit(s, PlayerId(p), UnitKind::Settler, Hex::from_offset(q, r));
            let cid = legatum_core::rules::cities::found_city(s, u, &mut Vec::new()).unwrap();
            s.cities.get_mut(&cid).unwrap().name = name.into();
            cid
        };
        let _bern = found(&mut s, 0, 2, 2, "Bern");
        let _tithe = found(&mut s, 1, 7, 2, "Tithe Station");
        let _rome = found(&mut s, 2, 12, 2, "Rome");
        legatum_core::visibility::update_explored(&mut s);

        let tomb = |player: u8| json!([[{ "type": "TombStarted", "player": player, "turns": 0 }]]);

        let run = |view: &PlayerView, req: Value| -> String {
            let raw = client_call(&serde_json::to_string(view).unwrap(), &req.to_string()).unwrap();
            let parsed: Value = serde_json::from_str(&raw).unwrap();
            parsed[0][0]["text"].as_str().unwrap().to_string()
        };

        let report = |view: &PlayerView, player: u8, watching: Option<bool>| {
            let mut req = json!({ "m": "report_lines", "before": null, "turns": tomb(player) });
            if let Some(watching) = watching {
                req["watching"] = watching.into();
            }
            run(view, req)
        };
        const YOURS: &str = "You started the Royal Tomb";

        // A seated player_view says "You started ...".
        let seated = player_view(&s, PlayerId(0));
        let seated_text = report(&seated, 0, None);
        assert!(seated_text.starts_with(YOURS), "{seated_text}");

        // With explicit `watching: true` it names the empire.
        let explicit_text = report(&seated, 0, Some(true));
        assert!(
            explicit_text.starts_with("Switzerland is building its Royal Tomb"),
            "{explicit_text}"
        );

        // Real observer_view() (anchored on seat 0) and observer_view_for(1) work with no extra flag.
        for obs in [observer_view(&s), observer_view_for(&s, PlayerId(1))] {
            for (player, starts) in [
                (0, "Switzerland is building its Royal Tomb"),
                (1, "The Mongols "),
            ] {
                let text = report(&obs, player, None);
                assert!(text.starts_with(starts), "anchor={:?}: {text}", obs.me);
            }
        }
    }

    #[test]
    fn stockpiles_reach_the_app_in_the_view() {
        use legatum_core::{TechId, industry::SupplyKind};
        let setup = GameSetup::standard(7, [Faction::Switzerland, Faction::Mongols]);
        let map = Map::new(setup.width, setup.height, Terrain::Grassland);
        let mut s = game::blank_game(&setup, map);
        let me = PlayerId(0);
        let settler = game::spawn_unit(&mut s, me, UnitKind::Settler, Hex::from_offset(2, 2));
        legatum_core::rules::cities::found_city(&mut s, settler, &mut Vec::new()).unwrap();
        let p = s.player_mut(me);
        p.techs.extend([TechId::Mathematics, TechId::IronWorking]);
        p.stock.insert(SupplyKind::Iron, 24);
        legatum_core::visibility::update_explored(&mut s);
        let game = Game::from_save_json(&crate::json::state_to_json(&s)).unwrap();
        let view = game.view_json(0).unwrap();
        let parsed: Value = serde_json::from_str(&view).unwrap();
        assert!(
            parsed["stockpiles"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["kind"] == "Iron" && r["held"] == 24)
        );
    }

    #[test]
    fn last_view_cache_hits_invalidates_and_rejects_invalid_json() {
        LAST_VIEW.with(|slot| *slot.borrow_mut() = None);

        let setup = Game::standard_setup("42", "Rome", "Egypt", "P0", "P1").unwrap();
        let game = Game::new(&setup).unwrap();
        let view0 = game.view_json(0).unwrap();
        let view1 = game.view_json(1).unwrap();
        assert_ne!(view0, view1);

        let req = r#"{"m":"report_lines","turns":[]}"#;
        let first = client_call(&view0, req).unwrap();
        // Second call with identical JSON hits LAST_VIEW and returns the same answer.
        let second = client_call(&view0, req).unwrap();
        assert_eq!(first, "[]");
        assert_eq!(first, second);
        LAST_VIEW.with(|slot| {
            let guard = slot.borrow();
            assert_eq!(
                guard.as_ref().map(|(j, _)| j.as_str()),
                Some(view0.as_str())
            );
            assert_eq!(guard.as_ref().unwrap().1.me.0, 0);
        });

        // Invalid JSON must return Err and must not silently serve the cached view.
        assert!(client_call("{not valid json", req).is_err());

        // Switching to a different view invalidates and replaces the cached entry.
        let other = client_call(&view1, req).unwrap();
        assert_eq!(other, "[]");
        LAST_VIEW.with(|slot| {
            let guard = slot.borrow();
            assert_eq!(
                guard.as_ref().map(|(j, _)| j.as_str()),
                Some(view1.as_str())
            );
            assert_eq!(guard.as_ref().unwrap().1.me.0, 1);
        });
    }
}
