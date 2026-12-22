//! `Game.client_call`: the shared client logic (`legatum-client`) asked about a view, so the web
//! can compare it with its TypeScript copies (`app/src/client.wasm.test.ts`) and, later, use it.
//! One view parse answers a whole batch of questions.

use legatum_client::intent::TapMode;
use legatum_core::event_visibility::VisibleEvent;
use legatum_core::view::PlayerView;
use legatum_core::{CityId, Hex, Order, UnitId};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(tag = "m", rename_all = "snake_case")]
enum Request {
    /// Every own unit's reach: `{unit id: [tile index, ...]}`.
    ReachAll,
    /// Route previews for `[unit, to]` pairs, in order.
    Routes {
        #[serde(default)]
        orders: Vec<Order>,
        moves: Vec<(UnitId, Hex)>,
    },
    /// The pointer intent of every tile in `tiles` with `selected` (or nothing) selected.
    Intents {
        selected: Option<UnitId>,
        #[serde(default)]
        mode: TapMode,
        tiles: Vec<Hex>,
    },
    /// Unit ids waiting for orders, in TS order.
    UnitsNeedingOrders {
        #[serde(default)]
        orders: Vec<Order>,
    },
    /// The unit after `current` in the sweep.
    NextUnit {
        #[serde(default)]
        orders: Vec<Order>,
        current: Option<UnitId>,
    },
    /// What still needs a decision (the 2a subset).
    PendingDecisions {
        #[serde(default)]
        orders: Vec<Order>,
    },
    /// Why each own unit can't found a city where it stands: `{unit id: blocker or null}`.
    FoundBlockers,
    ProductionRows {
        city: CityId,
    },
    ResearchRows,
    /// The race, best first: `[{team, rank, unmet, ...}]` (`legatum_client::diplomacy::race`).
    Race,
    /// The turn report's lines for each turn's events in `turns`, with this view as the one after it
    /// (`legatum_client::report::format_events`).
    ReportLines {
        before: Option<Box<PlayerView>>,
        turns: Vec<Vec<VisibleEvent>>,
    },
    /// What the music is for (`legatum_client::music::music_for_view`).
    Music,
}

/// Answer one request about `view` as JSON.
pub fn client_call(view_json: &str, request_json: &str) -> Result<String, String> {
    let view: PlayerView = serde_json::from_str(view_json).map_err(|e| e.to_string())?;
    let request: Request = serde_json::from_str(request_json).map_err(|e| e.to_string())?;
    let answer: Value = match request {
        Request::ReachAll => Value::Object(
            legatum_client::reach::own_reach(&view)
                .into_iter()
                .map(|(id, tiles)| (id.0.to_string(), json!(tiles)))
                .collect(),
        ),
        Request::Routes { orders, moves } => json!(
            moves
                .into_iter()
                .map(|(unit, to)| legatum_client::preview_route(&view, &orders, unit, to))
                .collect::<Vec<_>>()
        ),
        Request::Intents {
            selected,
            mode,
            tiles,
        } => {
            let unit = selected.and_then(|id| view.units.iter().find(|u| u.id == id));
            json!(
                tiles
                    .into_iter()
                    .map(|h| legatum_client::pointer_intent(&view, unit, h, mode))
                    .collect::<Vec<_>>()
            )
        }
        Request::UnitsNeedingOrders { orders } => json!(
            legatum_client::units_needing_orders(&view, &orders)
                .iter()
                .map(|u| u.id)
                .collect::<Vec<_>>()
        ),
        Request::NextUnit { orders, current } => json!(
            legatum_client::plan::next_unit_needing_orders(&view, &orders, current)
        ),
        Request::PendingDecisions { orders } => {
            json!(legatum_client::pending_decisions(&view, &orders))
        }
        Request::FoundBlockers => Value::Object(
            view.units
                .iter()
                .filter(|u| u.owner == view.me)
                .map(|u| {
                    (
                        u.id.0.to_string(),
                        json!(legatum_client::found_city_blocker(&view, u).map(|b| {
                            json!({
                                "blocker": b,
                                "text": legatum_client::founding::found_blocker_text(&view, &b, false),
                            })
                        })),
                    )
                })
                .collect(),
        ),
        Request::ProductionRows { city } => {
            json!(legatum_client::pickers::production_rows(&view, city))
        }
        Request::ResearchRows => json!(legatum_client::pickers::research_rows(&view)),
        Request::Race => json!(legatum_client::diplomacy::race(&view)),
        Request::ReportLines { before, turns } => json!(
            turns
                .iter()
                .map(|events| legatum_client::report::format_events(
                    before.as_deref(),
                    &view,
                    events
                ))
                .collect::<Vec<_>>()
        ),
        Request::Music => json!(legatum_client::music::music_for_view(&view)),
    };
    Ok(answer.to_string())
}
