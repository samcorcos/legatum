//! `Game.client_call`: the shared client logic (`legatum-client`) asked about a view, so the web
//! can compare it with its TypeScript copies (`app/src/client.wasm.test.ts`) and, later, use it.
//! One view parse answers a whole batch of questions.

use std::cell::RefCell;

use legatum_client::intent::TapMode;
use legatum_core::diplomacy::{ResourceTerm, TreatyKind};
use legatum_core::event_visibility::VisibleEvent;
use legatum_core::view::PlayerView;
use legatum_core::{CityId, Hex, Order, TeamId, UnitId};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(tag = "m", rename_all = "snake_case")]
enum Request {
    /// Every own unit's reach: `{unit id: [tile index, ...]}`.
    ReachAll,
    /// Route previews for `[unit, to]` pairs, in order. `options[i]`, when given, plans move `i`
    /// with those options (`legatum_client::RouteOptions`: `from`, `avoid_enemy_reach`, `clears`,
    /// `exact`); without it, the plain planner.
    Routes {
        #[serde(default)]
        orders: Vec<Order>,
        moves: Vec<(UnitId, Hex)>,
        #[serde(default)]
        options: Vec<legatum_client::RouteOptions>,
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
    /// Your cities and your units as the native lists show them (`legatum_client::empire_lists`).
    EmpireLists {
        #[serde(default)]
        orders: Vec<Order>,
    },
    /// Air targets around each own city at each range (`legatum_client::air::spots_in`):
    /// `[{city, range, hostile, peaceful}]`.
    AirSpots {
        #[serde(default)]
        orders: Vec<Order>,
        ranges: Vec<i32>,
    },
    /// The seat's campaigns as they stand with `orders`: `[{city, members, label}]`.
    Campaigns {
        #[serde(default)]
        orders: Vec<Order>,
    },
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
    /// The turn report's lines, each with its phone row's sentence and the rest, for each turn's events in `turns`,
    /// with this view as the one after it (`legatum_client::report::format_events_watching`).
    ReportLines {
        before: Option<Box<PlayerView>>,
        turns: Vec<Vec<VisibleEvent>>,
        #[serde(default)]
        watching: bool,
    },
    /// What the unit page says about every unit in sight, with what its upgrade gains and costs step by step.
    UnitFacts,
    /// The deal table's figures for terms offered to `team` (`legatum_client::deals`).
    DealTerms {
        team: TeamId,
        #[serde(default)]
        orders: Vec<Order>,
        #[serde(default)]
        gold: i32,
        #[serde(default)]
        gpt: i32,
        #[serde(default)]
        resources: Vec<ResourceTerm>,
    },
    /// Their answer to the terms in words, for a given price (`legatum_client::deals::deal_verdict`).
    DealVerdict {
        team: TeamId,
        kind: TreatyKind,
        #[serde(default)]
        gold: i32,
        #[serde(default)]
        gpt: i32,
        #[serde(default)]
        has_resources: bool,
        /// None: a human empire.
        quote: Option<legatum_client::deals::DealQuote>,
    },
    /// The rival the race asks you to stop and the one move against it (`legatum_client::coalition`).
    Coalition {
        #[serde(default)]
        orders: Vec<Order>,
    },
    /// The Score ledger's pages (`legatum_client::ledger::ledger`).
    Ledger,
    /// What the music is for (`legatum_client::music::music_for_view`).
    Music,
    /// Each supply chip's tip: the chip, what uses it and where, the spare and the deposits
    /// (`legatum_client::supply::supply_tip_with_orders`), and every revealed supply's chip (`supply_chip_with_orders`).
    Supply {
        #[serde(default)]
        orders: Vec<Order>,
        #[serde(default)]
        errors: Vec<legatum_core::orders::OrderError>,
    },
    /// What the phone says of the places on the map (`legatum_client::look`): each resource's benefits, and every
    /// foreign city's lines with `attacker` in hand.
    Look {
        #[serde(default)]
        orders: Vec<Order>,
        attacker: Option<UnitId>,
        resources: Vec<legatum_core::resources::Resource>,
    },
    /// The finished game's report, without the empires' inks, or null (`legatum_client::postgame`).
    /// Accepts either a narrow `PostGameInput` JSON or a full `PlayerView` JSON.
    GameReport {
        #[serde(default)]
        neutral: bool,
        #[serde(default)]
        compact: bool,
    },
    /// Your teammates a gift can reach, each with the forecast of a gift of `amount` (`legatum_client::diplomacy`).
    TeamGifts {
        #[serde(default)]
        orders: Vec<Order>,
        amount: i32,
    },
    /// The forecast card of one attack and its "Why?" (`legatum_client::fight::fight_card`), from the core's forecasts.
    Fight {
        unit: UnitId,
        target: Hex,
        forecast: Box<legatum_core::forecast::BattleForecast>,
        assault: Option<Box<legatum_core::forecast::CityAssaultForecast>>,
        /// Your other attacks on the target that neither forecast counts.
        #[serde(default)]
        others: usize,
    },
    /// Your other attacks ordered on `target` that land this turn (`legatum_client::fight::alongside`).
    Alongside {
        #[serde(default)]
        orders: Vec<Order>,
        unit: UnitId,
        target: Hex,
    },
    /// Every Age card with its pay rows, risk line, payment words and first picks, and the recommended card's era
    /// (`legatum_client::age_cards`).
    AgeCards {
        #[serde(default)]
        orders: Vec<Order>,
    },
}

thread_local! {
    /// One-entry cache of the last parsed `PlayerView`, keyed by exact JSON bytes.
    /// Consecutive `client_call` invocations against the same turn's view skip re-parsing.
    static LAST_VIEW: RefCell<Option<(String, PlayerView)>> = const { RefCell::new(None) };
}

/// Answer one request about `view` as JSON.
pub fn client_call(view_json: &str, request_json: &str) -> Result<String, String> {
    let request: Request = serde_json::from_str(request_json).map_err(|e| e.to_string())?;
    if let Request::GameReport { neutral, compact } = request {
        let input: legatum_client::postgame::PostGameInput =
            serde_json::from_str(view_json).map_err(|e| e.to_string())?;
        let report = if compact {
            legatum_client::postgame::game_report_compact(&input, neutral, |_| String::new())
        } else {
            legatum_client::postgame::game_report_from_input(&input, neutral, |_| String::new())
        };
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
        Request::ReachAll => Value::Object(
            legatum_client::reach::own_reach(view)
                .into_iter()
                .map(|(id, tiles)| (id.0.to_string(), json!(tiles)))
                .collect(),
        ),
        Request::Routes {
            orders,
            moves,
            options,
        } => {
            let plain = legatum_client::RouteOptions::default();
            json!(
                moves
                    .into_iter()
                    .enumerate()
                    .map(|(i, (unit, to))| legatum_client::preview_route_with(
                        view,
                        &orders,
                        unit,
                        to,
                        options.get(i).unwrap_or(&plain)
                    ))
                    .collect::<Vec<_>>()
            )
        }
        Request::Intents {
            selected,
            mode,
            tiles,
        } => {
            let unit = selected.and_then(|id| view.units.iter().find(|u| u.id == id));
            json!(
                tiles
                    .into_iter()
                    .map(|h| legatum_client::pointer_intent(view, unit, h, mode))
                    .collect::<Vec<_>>()
            )
        }
        Request::UnitsNeedingOrders { orders } => json!(
            legatum_client::units_needing_orders(view, &orders)
                .iter()
                .map(|u| u.id)
                .collect::<Vec<_>>()
        ),
        Request::NextUnit { orders, current } => json!(
            legatum_client::plan::next_unit_needing_orders(view, &orders, current)
        ),
        Request::PendingDecisions { orders } => {
            json!(legatum_client::pending_decisions(view, &orders))
        }
        Request::FoundBlockers => Value::Object(
            view.units
                .iter()
                .filter(|u| u.owner == view.me)
                .map(|u| {
                    (
                        u.id.0.to_string(),
                        json!(legatum_client::found_city_blocker(view, u).map(|b| {
                            json!({
                                "blocker": b,
                                "text": legatum_client::founding::found_blocker_text(view, &b, false),
                            })
                        })),
                    )
                })
                .collect(),
        ),
        Request::ProductionRows { city } => {
            json!(legatum_client::pickers::production_rows(view, city))
        }
        Request::ResearchRows => json!(legatum_client::pickers::research_rows(view)),
        Request::EmpireLists { orders } => {
            let plan = legatum_client::Plan::new(orders);
            let decisions = legatum_client::pending_decisions(view, &plan.orders);
            json!({
                "cities": legatum_client::empire_lists::city_list(view, &plan, &decisions),
                "army": legatum_client::empire_lists::army_list(view, &plan.orders, &decisions),
            })
        }
        Request::AirSpots { orders, ranges } => json!(
            view.cities
                .iter()
                .filter(|c| c.owner == view.me)
                .flat_map(|c| ranges.iter().map(move |r| (c, *r)))
                .map(|(c, r)| {
                    let (hostile, peaceful) =
                        legatum_client::air::spots_in(view, c.pos, Some(r), &orders);
                    json!({ "city": c.id, "range": r, "hostile": hostile, "peaceful": peaceful })
                })
                .collect::<Vec<_>>()
        ),
        Request::Campaigns { orders } => json!(
            legatum_client::campaigns::campaigns_of(view, &orders)
                .iter()
                .map(|c| json!({
                    "city": c.city,
                    "members": c.members.iter().map(|u| u.id).collect::<Vec<_>>(),
                    "label": c.label(),
                }))
                .collect::<Vec<_>>()
        ),
        Request::Race => json!(legatum_client::diplomacy::race(view)),
        Request::CombatFx {
            events,
            before,
            queue,
            skip_at,
            times,
        } => combat_fx(
            view,
            &legatum_client::combat_fx::seen_events(&events),
            before.as_deref(),
            queue,
            skip_at,
            &times,
        ),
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
                    .iter()
                    .map(|l| json!({ "line": l, "short": l.short() }))
                    .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        ),
        Request::UnitFacts => Value::Object(
            view.units
                .iter()
                .map(|u| {
                    (
                        u.id.0.to_string(),
                        json!({
                            "facts": legatum_client::unit_facts::unit_facts(view, u),
                            "gain": u.upgrade_to.map(|to| legatum_client::unit_facts::upgrade_gain(view, u, to)),
                            "steps": legatum_client::unit_facts::upgrade_steps(view, u),
                        }),
                    )
                })
                .collect(),
        ),
        Request::DealTerms {
            team,
            orders,
            gold,
            gpt,
            resources,
        } => {
            use legatum_client::deals as d;
            let rest = d::without_orders_to(view, &orders, team);
            json!({
                "gold": d::offer_gold_forecast(view, gold, &rest),
                "gpt": d::offer_gpt_forecast(view, gpt, &rest),
                "resources": d::offer_resources_forecast(view, team, &resources, &rest),
                "free_gold": legatum_client::diplomacy::free_gold(view, &rest),
                "free_gpt": d::free_gpt(view, &rest),
                "revealed": d::mutually_revealed_resources(view, team, &resources),
                "kinds": d::deal_kinds(view, team),
                "first": d::first_deal_kind(view, team, None),
                "target": d::ai_deal_target_for_terms(view, team, &resources),
            })
        }
        Request::DealVerdict {
            team,
            kind,
            gold,
            gpt,
            has_resources,
            quote,
        } => {
            use legatum_client::deals as d;
            let state = match quote {
                None => d::QuoteState::Human,
                Some(q) if q.unavailable => d::QuoteState::Unsupported,
                Some(q) => d::QuoteState::Done(q),
            };
            json!(d::deal_verdict(view, team, kind, gold, gpt, has_resources, &state))
        }
        Request::Coalition { orders } => {
            use legatum_client::coalition as c;
            match c::coalition_target(view) {
                None => Value::Null,
                Some(r) => {
                    let allies = c::coalition_allies(view, &orders, &r);
                    json!({
                        "team": r.team,
                        "lead": r.lead,
                        "line": c::coalition_line(view, &r),
                        "allies": allies,
                        "move": c::coalition_move(view, &r, &allies, &orders),
                        "pact": c::pact_against(view, r.team).and_then(|p| c::pact_line(view, p)),
                    })
                }
            }
        }
        Request::Ledger => json!(legatum_client::ledger::ledger(view)),
        Request::Music => json!(legatum_client::music::music_for_view(view)),
        Request::Supply { orders, errors } => json!(
            legatum_client::supply::chip_supplies(view)
                .into_iter()
                .map(|s| legatum_client::supply::supply_tip_with_orders(view, s, &orders, &errors))
                .collect::<Vec<_>>()
        ),
        Request::Look {
            orders,
            attacker,
            resources,
        } => json!({
            "benefits": resources
                .into_iter()
                .map(|r| legatum_client::look::resource_benefit_lines(view, r))
                .collect::<Vec<_>>(),
            "cities": legatum_client::look::city_words(view, &orders, attacker),
        }),
        Request::GameReport { .. } => unreachable!("handled before parsing full PlayerView"),
        Request::TeamGifts { orders, amount } => json!(
            legatum_client::diplomacy::gift_teammates(view)
                .into_iter()
                .map(|to| json!({
                    "to": to,
                    "forecast": legatum_client::diplomacy::gift_forecast(view, to, amount, &orders),
                }))
                .collect::<Vec<_>>()
        ),
        Request::Fight {
            unit,
            target,
            forecast,
            assault,
            others,
        } => {
            let u = view
                .units
                .iter()
                .find(|u| u.id == unit)
                .ok_or("no such unit")?;
            json!(legatum_client::fight::fight_card(
                view,
                u,
                target,
                &forecast,
                assault.as_deref(),
                others
            ))
        }
        Request::Alongside {
            orders,
            unit,
            target,
        } => json!(legatum_client::fight::alongside(
            view, &orders, unit, target
        )),
        Request::AgeCards { orders } => {
            use legatum_client::age_cards as ac;
            let cards = ac::age_cards(view, &orders);
            json!({
                "cards": cards.iter().map(|c| json!({
                    "card": c,
                    "rows": ac::pay_rows(view, c),
                    "vp": ac::vp_after(view, c),
                    "risk": ac::risk_line(c),
                    "words": ac::payment_words(c),
                    "first": ac::first_veterans(c),
                    "blocker": ac::pay_blocker(c, &ac::first_veterans(c)),
                    "turns": ac::turns_to_score(view, c),
                })).collect::<Vec<_>>(),
                "recommended": ac::recommended_card(view, &cards).map(|c| c.era),
            })
        }
    };
    Ok(answer)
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
                "cues": fx::cues_at(&cues, t, false, Some(&delay), Some(&|h| plan.cue_leave(h))),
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
        let bern = found(&mut s, 0, 2, 2, "Bern");
        let tithe = found(&mut s, 1, 7, 2, "Tithe Station");
        let _rome = found(&mut s, 2, 12, 2, "Rome");
        legatum_core::visibility::update_explored(&mut s);

        let lost = |city: CityId, owner: u8, winner: u8| {
            json!([[{
                "type": "WonderRaceLost",
                "city": city.0,
                "owner": owner,
                "winner": winner,
                "building": "GreatLibrary",
                "production": 30,
                "gold": 15,
                "active": true
            }]])
        };

        let run = |view: &PlayerView, req: Value| -> String {
            let raw = client_call(&serde_json::to_string(view).unwrap(), &req.to_string()).unwrap();
            let parsed: Value = serde_json::from_str(&raw).unwrap();
            parsed[0][0]["line"]["text"].as_str().unwrap().to_string()
        };

        // Seated player_view preserves "You got ...".
        let seated = player_view(&s, PlayerId(0));
        let seated_text = run(
            &seated,
            json!({ "m": "report_lines", "before": null, "turns": lost(bern, 0, 2) }),
        );
        assert!(
            seated_text
                .contains(". You got 15 Gold back, half the 30 Production Bern had put into it."),
            "{seated_text}"
        );

        // Seated player_view with explicit `watching: true` switches to third-person naming.
        let explicit_text = run(
            &seated,
            json!({ "m": "report_lines", "before": null, "turns": lost(bern, 0, 2), "watching": true }),
        );
        assert!(
            explicit_text.contains(
                ". Switzerland got 15 Gold back, half the 30 Production Bern had put into it."
            ),
            "{explicit_text}"
        );

        // Real observer_view() (anchored on seat 0) and observer_view_for(1) work with no extra flag.
        for obs in [observer_view(&s), observer_view_for(&s, PlayerId(1))] {
            let mongols_text = run(
                &obs,
                json!({ "m": "report_lines", "before": null, "turns": lost(tithe, 1, 2) }),
            );
            assert!(
                mongols_text.contains(". The Mongols got 15 Gold back, half the 30 Production Tithe Station had put into it."),
                "anchor={:?}: {mongols_text}",
                obs.me
            );
            let swiss_text = run(
                &obs,
                json!({ "m": "report_lines", "before": null, "turns": lost(bern, 0, 2) }),
            );
            assert!(
                swiss_text.contains(
                    ". Switzerland got 15 Gold back, half the 30 Production Bern had put into it."
                ),
                "anchor={:?}: {swiss_text}",
                obs.me
            );
        }
    }

    #[test]
    fn last_view_cache_hits_invalidates_and_rejects_invalid_json() {
        LAST_VIEW.with(|slot| *slot.borrow_mut() = None);

        let setup = Game::standard_setup("42", "Rome", "Egypt", "P0", "P1").unwrap();
        let game = Game::new(&setup).unwrap();
        let view0 = game.view_json(0).unwrap();
        let view1 = game.view_json(1).unwrap();
        assert_ne!(view0, view1);

        let req = r#"{"m":"reach_all"}"#;
        let first = client_call(&view0, req).unwrap();
        // Second call with identical JSON hits LAST_VIEW and returns the same answer.
        let second = client_call(&view0, req).unwrap();
        assert_eq!(first, second);
        LAST_VIEW.with(|slot| {
            let guard = slot.borrow();
            assert_eq!(
                guard.as_ref().map(|(j, _)| j.as_str()),
                Some(view0.as_str())
            );
        });

        // Invalid JSON must return Err and must not silently serve the cached view.
        assert!(client_call("{not valid json", req).is_err());

        // Switching to a different view invalidates and replaces the cached entry.
        let other = client_call(&view1, req).unwrap();
        assert_ne!(first, other);
        LAST_VIEW.with(|slot| {
            let guard = slot.borrow();
            assert_eq!(
                guard.as_ref().map(|(j, _)| j.as_str()),
                Some(view1.as_str())
            );
        });
    }
}
