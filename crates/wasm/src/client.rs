//! `Game.client_call`: the shared client logic (`legatum-client`) asked about a view, so the web
//! can compare it with its TypeScript copies (`app/src/client.wasm.test.ts`) and, later, use it.
//! One view parse answers a whole batch of questions.

use legatum_client::intent::TapMode;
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
    /// The fights of `events` as a timeline (`legatum_client::combat_fx`), the view being the one after them, and what
    /// it shows at each of `times`; null when nothing was fought. `skip_at`: skipped at that moment.
    CombatFx {
        events: Value,
        before: Option<Box<PlayerView>>,
        #[serde(default)]
        queue: bool,
        skip_at: Option<f64>,
        times: Vec<f64>,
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
        Request::CombatFx {
            events,
            before,
            queue,
            skip_at,
            times,
        } => combat_fx(
            &view,
            &legatum_client::combat_fx::seen_events(&events),
            before.as_deref(),
            queue,
            skip_at,
            &times,
        ),
        Request::Music => json!(legatum_client::music::music_for_view(&view)),
    };
    Ok(answer.to_string())
}

/// The playback of a turn's fights as plain data, for the parity test.
fn combat_fx(
    after: &PlayerView,
    events: &[legatum_core::Event],
    before: Option<&PlayerView>,
    queue: bool,
    skip_at: Option<f64>,
    times: &[f64],
) -> Value {
    use legatum_client::combat_fx::{self as fx, HpKey};
    let cues = fx::battle_cues(events, after);
    let Some(mut plan) = fx::build_combat_plan(events, before, after, queue) else {
        return json!({ "plan": null, "cues": cues });
    };
    if let Some(skipped) = skip_at.and_then(|t| plan.skipped_at(t)) {
        plan = skipped;
    }
    let hex = |h: Hex| format!("{},{}", h.q, h.r);
    let hp_name = |k: &HpKey| match k {
        HpKey::Unit(u) => format!("u{}", u.0),
        HpKey::City(c) => format!("c{}", c.0),
        HpKey::Walls(c) => format!("w{}", c.0),
    };
    let frames: Vec<Value> = times
        .iter()
        .map(|&t| {
            let units = fx::fx_units(&plan, t);
            let by_id = |m: &std::collections::HashMap<UnitId, fx::Pt>| -> Value {
                m.iter()
                    .map(|(id, p)| (id.0.to_string(), json!(p)))
                    .collect::<serde_json::Map<_, _>>()
                    .into()
            };
            let delay = |h: Hex| plan.cue_delay.get(&h).copied().unwrap_or(0.0);
            json!({
                "pos": by_id(&units.pos),
                "shift": by_id(&units.shift),
                "ghosts": units.ghosts,
                "hp": plan.hp.keys().map(|&k| (hp_name(&k), json!(fx::hp_at(&plan, k, t)))).collect::<serde_json::Map<_, _>>(),
                "poses": plan.intercepts.iter().map(|x| fx::intercept_poses(x, t)).collect::<Vec<_>>(),
                "cues": fx::cues_at(&cues, t, false, Some(&delay)),
                "beat": plan.beat(t).map(|b| b.0),
            })
        })
        .collect();
    json!({
        "cues": cues,
        "plan": {
            "volley": plan.volley,
            "stepMs": plan.step_ms,
            "total": plan.total,
            "shots": plan.shots,
            "clashes": plan.clashes,
            "deaths": plan.deaths,
            "captures": plan.captures,
            "loots": plan.loots,
            "intercepts": plan.intercepts,
            "impacts": plan.intercepts.iter().map(fx::intercept_impacts).collect::<Vec<_>>(),
            "breaches": plan.breaches,
            "wallMax": plan.wall_max.iter().map(|(c, m)| (c.0.to_string(), json!(m))).collect::<serde_json::Map<_, _>>(),
            "cueDelay": plan.cue_delay.iter().map(|(&h, t)| (hex(h), json!(t))).collect::<serde_json::Map<_, _>>(),
            "queue": plan.queue.as_deref().map(|q| json!({
                "start": q.start,
                "end": q.end,
                "beats": q.beats.iter().map(|b| json!({ "start": b.start, "gap": b.gap, "at": b.at, "loss": b.loss })).collect::<Vec<_>>(),
            })),
        },
        "frames": frames,
    })
}
