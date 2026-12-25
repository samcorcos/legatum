//! Your cities and your army, as the native screens list them (`plans/native-client.md` Phase 2b): the web phone's
//! Cities and Army list (`app/src/mobile/pages/EmpireListPage.tsx`), under its "Needs you" order with this turn's
//! decisions ahead of the rest (a unit can hold its place and still need orders), so the row the dock answers is
//! always the first. The rows are `legatum_client::empire_lists`; the session sends a list in the snapshot while its page is open, and Swift draws
//! it (`NativeLists.swift`).

use crate::art::{Picture, item_picture, unit_picture};
use legatum_client::empire_lists::{ArmyRow, CityRow, army_list, city_list};
use legatum_client::report::with_the;
use legatum_client::{Decision, Plan, pending_decisions};
use legatum_core::view::PlayerView;
use legatum_core::{CityId, Order, ProductionItem, UnitId};
use serde::Serialize;

/// A list's row with its picture.
#[derive(Debug, Serialize)]
pub struct Pictured<R> {
    #[serde(flatten)]
    row: R,
    /// The build or the unit, as your people make it; None for a city that makes nothing (Swift draws its emblem).
    pub picture: Option<Picture>,
}

impl<R> std::ops::Deref for Pictured<R> {
    type Target = R;
    fn deref(&self) -> &R {
        &self.row
    }
}

#[derive(Debug, Serialize)]
pub struct CitiesPage {
    /// "6 cities · 2 need you"; None with no cities.
    pub summary: Option<String>,
    pub rows: Vec<Pictured<CityRow>>,
    /// The first city, when its build is left to choose: the dock goes to it.
    pub next: Option<CityId>,
    /// The city whose page was just closed, so the list shows its row again; None when it was waiting when opened
    /// (the list then opens at its top).
    pub at: Option<CityId>,
}

#[derive(Debug, Serialize)]
pub struct ArmyPage {
    /// "23 units · 4 need orders", the turn button's count; None with no units.
    pub summary: Option<String>,
    pub rows: Vec<Pictured<ArmyRow>>,
    /// You have aircraft, which this list leaves out: the page says where they are.
    pub aircraft: bool,
    /// The first unit, when it needs orders: the dock goes to it.
    pub next: Option<UnitId>,
}

/// The city is one of this turn's decisions.
pub fn city_waits(view: &PlayerView, plan: &Plan, city: CityId) -> bool {
    pending_decisions(view, &plan.orders)
        .iter()
        .any(|d| matches!(d, Decision::City { id, .. } if *id == city))
}

pub fn cities_page(view: &PlayerView, plan: &Plan, at: Option<CityId>) -> CitiesPage {
    let mut rows = city_list(view, plan, &pending_decisions(view, &plan.orders));
    // A lost wonder race asks you to choose this turn, even with a queue waiting (it resumes at the city's next
    // production): say why the city asks.
    for row in rows.iter_mut().filter(|r| r.waits) {
        let city = view.cities.iter().find(|c| c.id == row.id);
        let lost = city.and_then(|c| c.detail.as_ref()?.wonder_lost.as_ref());
        if let Some(lost) = lost {
            let build = ProductionItem::Building {
                building: lost.building,
            };
            row.doing = format!(
                "{} lost to {}",
                legatum_client::pickers::item_name(&build, None),
                with_the(&legatum_client::founding::empire_if_met(view, lost.winner))
            );
            row.item = None;
            row.turns = None;
            row.bad = true;
        }
    }
    rows.sort_by_key(|r| !r.waits);
    let count = match rows.len() {
        1 => "1 city".to_string(),
        n => format!("{n} cities"),
    };
    let summary = match rows.iter().filter(|r| r.bad).count() {
        0 => count,
        1 => format!("{count} · 1 needs you"),
        n => format!("{count} · {n} need you"),
    };
    CitiesPage {
        summary: (!rows.is_empty()).then_some(summary),
        next: rows.first().filter(|r| r.waits).map(|r| r.id),
        at,
        rows: rows
            .into_iter()
            .map(|row| Pictured {
                picture: row
                    .item
                    .map(|item| item_picture(&item, view.faction_of(view.me))),
                row,
            })
            .collect(),
    }
}

pub fn army_page(view: &PlayerView, orders: &[Order]) -> ArmyPage {
    let mut rows = army_list(view, orders, &pending_decisions(view, orders));
    rows.sort_by_key(|r| !r.waits);
    let count = match rows.len() {
        1 => "1 unit".to_string(),
        n => format!("{n} units"),
    };
    let summary = match rows.iter().filter(|r| r.waits).count() {
        0 => count,
        1 => format!("{count} · 1 needs orders"),
        n => format!("{count} · {n} need orders"),
    };
    ArmyPage {
        summary: (!rows.is_empty()).then_some(summary),
        next: rows.first().filter(|r| r.waits).map(|r| r.id),
        aircraft: view.aircraft.iter().any(|a| a.owner == view.me),
        rows: rows
            .into_iter()
            .map(|row| Pictured {
                picture: Some(unit_picture(row.kind, view.faction_of(view.me))),
                row,
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use crate::session::production_page::ProductionPage;
    use crate::session::{ClientSession, Selected, Snapshot, solo_setup};
    use legatum_client::Decision;
    use legatum_client::pickers::PickerRow;
    use legatum_core::{CityId, Faction, PlayerId, ProductionItem};
    use serde_json::{Value, json};

    /// A later game with long lists: 45 units (hurt, named, sleeping, moving, with nothing to do), a Biplane, and eight
    /// cities, two of them idle and one that lost a wonder race. The screenshot tour draws it too.
    const LONG: &str = include_str!("../../wasm/tests/fixtures/saves/lists-long.current.legatum");

    fn session() -> ClientSession {
        let setup = solo_setup(7, Faction::Switzerland);
        let mut s = ClientSession::new(&serde_json::to_string(&setup).unwrap()).unwrap();
        call(&mut s, json!({ "m": "plan_ahead", "on": false }));
        s
    }

    fn call(s: &mut ClientSession, request: Value) -> Snapshot {
        s.call(&request.to_string()).unwrap()
    }

    /// Choose the first build on offer that takes a known number of turns.
    fn build_first(s: &mut ClientSession, city: CityId) -> PickerRow<ProductionItem> {
        let snap = call(s, json!({ "m": "open_production", "city": city }));
        let Some(ProductionPage { rows, .. }) = snap.production_page else {
            panic!("the production picker is open");
        };
        let pick = rows
            .into_iter()
            .find(|r| r.blocked.is_none() && r.turns.is_some_and(|n| n > 0))
            .unwrap();
        call(s, json!({ "m": "build", "city": city, "item": pick.item }));
        pick
    }

    /// An idle city is red, counted and what the dock answers; the choice opens over its city's page, and once made
    /// the row says what it builds and the dock has nothing left.
    #[test]
    fn an_idle_city_leads_the_list_until_it_has_a_build() {
        let mut s = session();
        let page = call(&mut s, json!({ "m": "open_cities" }))
            .cities_page
            .unwrap();
        let row = &page.rows[0];
        assert_eq!(
            (row.doing.as_str(), row.bad, row.waits),
            ("Idle", true, true)
        );
        assert_eq!(row.picture, None);
        assert_eq!(page.summary.as_deref(), Some("1 city · 1 needs you"));
        let id = page.next.expect("the idle city");
        assert_eq!(id, row.id);

        let snap = call(&mut s, json!({ "m": "open_production", "city": id }));
        assert!(snap.cities_page.is_none() && snap.city_page.is_some());
        let pick = build_first(&mut s, id);

        let snap = call(&mut s, json!({ "m": "open_cities" }));
        assert!(snap.city_page.is_none(), "one page at a time");
        let page = snap.cities_page.unwrap();
        let row = &page.rows[0];
        assert_eq!(
            (&row.doing, row.turns, row.bad),
            (&pick.name, pick.turns, false)
        );
        let art = row.picture.as_ref().unwrap().art.as_deref().unwrap();
        assert!(art.starts_with("unlocks/") || art.starts_with("units/"));
        assert_eq!((page.next, page.summary.as_deref()), (None, Some("1 city")));

        // A row opens the city's page, whose Production is the row's.
        let production = row.production;
        let snap = call(&mut s, json!({ "m": "open_city", "city": id }));
        assert!(snap.cities_page.is_none());
        let city = snap.city_page.unwrap();
        let line = city.yields.iter().find(|y| y.key == "production").unwrap();
        assert_eq!(line.value, production);
    }

    /// A city opened from the list closes back to it: at its own row, or at the top when it was waiting, where the next one
    /// waits. Opened from the map, it closes to the map.
    #[test]
    fn a_city_opened_from_the_list_closes_back_to_it() {
        let mut s = ClientSession::open_file(LONG).unwrap();
        call(&mut s, json!({ "m": "plan_ahead", "on": false }));
        let page = call(&mut s, json!({ "m": "open_cities" }))
            .cities_page
            .unwrap();
        assert_eq!(page.at, None, "from the menu, the list opens at its top");
        let calm = page.rows.last().unwrap();
        assert!(!calm.waits);

        let snap = call(&mut s, json!({ "m": "open_city", "city": calm.id }));
        assert!(snap.city_page.unwrap().from_list);
        let back = json!({ "m": "close_page", "city": calm.id });
        let snap = call(&mut s, back.clone());
        assert!(snap.city_page.is_none() && snap.selected.is_none());
        assert_eq!(snap.cities_page.unwrap().at, Some(calm.id));
        let snap = call(&mut s, back);
        assert!(snap.cities_page.is_some(), "a double tap ends on the list");

        let waiting = page.next.unwrap();
        build_first(&mut s, waiting);
        let list = call(&mut s, json!({ "m": "close_page" }))
            .cities_page
            .unwrap();
        assert_eq!(list.at, None);
        assert_ne!(list.next, Some(waiting));
        assert!(list.next.is_some(), "the next city waits at the top");

        // The list closes to the map, and a city opened from there does too.
        assert!(
            call(&mut s, json!({ "m": "close_page" }))
                .cities_page
                .is_none()
        );
        let snap = call(&mut s, json!({ "m": "open_city", "city": calm.id }));
        assert!(!snap.city_page.unwrap().from_list);
        let snap = call(&mut s, json!({ "m": "close_page" }));
        assert!(snap.cities_page.is_none() && snap.city_page.is_none());
    }

    /// A city whose wonder a rival completed asks for a build though its queue is not empty: it is red, says why, and is
    /// counted, so the header, the outline and the dock agree. A new build ends it.
    #[test]
    fn a_lost_wonder_says_why_the_city_asks() {
        let mut s = ClientSession::open_file(LONG).unwrap();
        call(&mut s, json!({ "m": "plan_ahead", "on": false }));
        // The two idle cities are listed before it: give them a build.
        for _ in 0..2 {
            let page = call(&mut s, json!({ "m": "open_cities" }))
                .cities_page
                .unwrap();
            assert_eq!(page.rows[0].doing, "Idle");
            build_first(&mut s, page.next.unwrap());
        }
        let page = call(&mut s, json!({ "m": "open_cities" }))
            .cities_page
            .unwrap();
        let row = &page.rows[0];
        assert_eq!(
            (row.name.as_str(), row.doing.as_str(), row.turns),
            ("Kyoto", "Library of Alexandria lost to Germany", None)
        );
        assert!(row.bad && row.waits && row.picture.is_none());
        assert_eq!(page.next, Some(row.id));
        assert_eq!(page.summary.as_deref(), Some("8 cities · 3 need you"));

        build_first(&mut s, page.next.unwrap());
        let page = call(&mut s, json!({ "m": "open_cities" }))
            .cities_page
            .unwrap();
        assert!(page.rows.iter().all(|r| !r.doing.contains("lost to")));
        assert_eq!(page.next, None);
        assert_eq!(page.summary.as_deref(), Some("8 cities · 2 need you"));
    }

    /// Every unit that needs orders comes first, idle or not, as many as the turn button counts; the dock answers the
    /// first, and a row closes the list and selects its unit.
    #[test]
    fn a_long_army_lists_the_waiting_first_and_a_row_selects_its_unit() {
        let mut s = ClientSession::open_file(LONG).unwrap();
        call(&mut s, json!({ "m": "plan_ahead", "on": false }));
        let snap = call(&mut s, json!({ "m": "open_army" }));
        let asked = snap
            .decisions
            .iter()
            .filter(|d| matches!(d, Decision::Unit { .. }))
            .count();
        let page = snap.army_page.unwrap();
        assert_eq!(page.rows.len(), 45);
        assert_eq!(
            page.summary,
            Some(format!("45 units · {asked} need orders"))
        );
        assert!(page.rows[..asked].iter().all(|r| r.waits));
        assert!(page.rows.iter().all(|r| {
            r.picture.as_ref().is_some_and(|p| {
                p.art
                    .as_deref()
                    .is_some_and(|art| art.starts_with("units/"))
            })
        }));
        assert!(page.rows[asked..].iter().all(|r| !r.waits));

        let first = page.next.expect("a unit that needs orders");
        assert_eq!(first, page.rows[0].id);
        let snap = call(&mut s, json!({ "m": "select_unit", "unit": first }));
        assert!(snap.army_page.is_none());
        assert!(matches!(snap.selected, Some(Selected::Unit { id, .. }) if id == first));

        call(&mut s, json!({ "m": "sleep", "unit": first, "on": true }));
        let page = call(&mut s, json!({ "m": "open_army" })).army_page.unwrap();
        let row = page.rows.iter().find(|r| r.id == first).unwrap();
        assert_eq!((row.status, row.waits), ("Order queued", false));
        assert_ne!(page.next, Some(first));
        assert_eq!(
            page.summary,
            Some(format!("45 units · {} need orders", asked - 1))
        );

        // The unit already in hand can be chosen again: the list still closes.
        call(&mut s, json!({ "m": "select_unit", "unit": first }));
        call(&mut s, json!({ "m": "open_army" }));
        let snap = call(&mut s, json!({ "m": "select_unit", "unit": first }));
        assert!(snap.army_page.is_none() && snap.selected.is_some());
    }

    /// Your own aircraft are said to be elsewhere, even with no unit on the ground; an ally's are not yours.
    #[test]
    fn an_army_with_aircraft_says_so() {
        let save: Value = serde_json::from_str(&session().game_save().unwrap()).unwrap();
        let state = legatum_wasm::json::state_from_value(save, true).unwrap();
        let mut view = legatum_core::view::player_view(&state, PlayerId(0));
        view.units.clear();
        assert!(!super::army_page(&view, &[]).aircraft);
        let mut plane: legatum_core::view::AircraftView = serde_json::from_value(json!({
            "id": 900, "owner": 0, "kind": "Fighter", "city": 1, "hp": 100
        }))
        .unwrap();
        view.aircraft = vec![plane.clone()];
        assert!(super::army_page(&view, &[]).aircraft);
        plane.owner = PlayerId(1);
        view.aircraft = vec![plane];
        assert!(!super::army_page(&view, &[]).aircraft);
    }

    #[test]
    fn an_empire_with_nothing_has_empty_lists() {
        let save: Value = serde_json::from_str(&session().game_save().unwrap()).unwrap();
        let state = legatum_wasm::json::state_from_value(save, true).unwrap();
        let mut view = legatum_core::view::player_view(&state, PlayerId(0));
        view.units.clear();
        view.cities.clear();
        let army = super::army_page(&view, &[]);
        assert!(army.rows.is_empty() && army.next.is_none() && army.summary.is_none());
        let cities = super::cities_page(&view, &Default::default(), None);
        assert!(cities.rows.is_empty() && cities.next.is_none() && cities.summary.is_none());
    }
}
