//! Your cities and your army, as the native screens list them (`plans/native-client.md` Phase 2b): the web phone's
//! Cities and Army list (`app/src/mobile/pages/EmpireListPage.tsx`), under its "Needs you" order. The rows are
//! `legatum_client::empire_lists`; the session sends a list in the snapshot while its page is open, and Swift draws
//! it (`NativeLists.swift`).

use legatum_client::empire_lists::{ArmyRow, CityRow, army_list, city_list};
use legatum_client::{Plan, pending_decisions};
use legatum_core::view::PlayerView;
use legatum_core::{CityId, Order, UnitId};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct CitiesPage {
    /// "6 cities · 2 need you"; None with no cities.
    pub summary: Option<String>,
    pub rows: Vec<CityRow>,
    /// The first city listed whose build is left to choose: the dock goes to it.
    pub next: Option<CityId>,
}

#[derive(Debug, Serialize)]
pub struct ArmyPage {
    /// "23 units · 4 idle"; None with no units.
    pub summary: Option<String>,
    pub rows: Vec<ArmyRow>,
    /// The first unit listed that needs orders: the dock goes to it.
    pub next: Option<UnitId>,
}

pub fn cities_page(view: &PlayerView, plan: &Plan) -> CitiesPage {
    let rows = city_list(view, plan, &pending_decisions(view, &plan.orders));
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
        next: rows.iter().find(|r| r.waits).map(|r| r.id),
        rows,
    }
}

pub fn army_page(view: &PlayerView, orders: &[Order]) -> ArmyPage {
    let rows = army_list(view, orders, &pending_decisions(view, orders));
    let count = match rows.len() {
        1 => "1 unit".to_string(),
        n => format!("{n} units"),
    };
    let summary = match rows.iter().filter(|r| r.status == "Idle").count() {
        0 => count,
        n => format!("{count} · {n} idle"),
    };
    ArmyPage {
        summary: (!rows.is_empty()).then_some(summary),
        next: rows.iter().find(|r| r.waits).map(|r| r.id),
        rows,
    }
}

#[cfg(test)]
mod tests {
    use crate::session::{ClientSession, PickerSnapshot, Selected, Snapshot, solo_setup};
    use legatum_core::{Faction, GameState, PlayerId, UnitKind};
    use serde_json::{Value, json};

    fn session() -> ClientSession {
        let setup = solo_setup(7, Faction::Switzerland);
        let mut s = ClientSession::new(&serde_json::to_string(&setup).unwrap()).unwrap();
        call(&mut s, json!({ "m": "plan_ahead", "on": false }));
        s
    }

    fn edited(s: &mut ClientSession, edit: impl FnOnce(&mut GameState)) -> ClientSession {
        let mut save: Value = serde_json::from_str(&s.game_save().unwrap()).unwrap();
        let fields = save.as_object_mut().unwrap();
        fields.remove("archive");
        fields.remove("ai_opponent_memory");
        let mut state = legatum_wasm::json::state_from_value(save, true).unwrap();
        edit(&mut state);
        let text = legatum_wasm::json::state_to_value(&state).to_string();
        let mut s = ClientSession::load(&text).unwrap();
        call(&mut s, json!({ "m": "plan_ahead", "on": false }));
        s
    }

    fn call(s: &mut ClientSession, request: Value) -> Snapshot {
        s.call(&request.to_string()).unwrap()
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
        assert_eq!(page.summary.as_deref(), Some("1 city · 1 needs you"));
        let id = page.next.expect("the idle city");
        assert_eq!(id, row.id);

        let snap = call(&mut s, json!({ "m": "open_production", "city": id }));
        assert!(snap.cities_page.is_none() && snap.city_page.is_some());
        let Some(PickerSnapshot::Production { rows, .. }) = snap.picker else {
            panic!("the production picker is open");
        };
        let pick = rows
            .iter()
            .find(|r| r.blocked.is_none() && r.turns.is_some())
            .unwrap();
        call(
            &mut s,
            json!({ "m": "build", "city": id, "item": pick.item }),
        );

        let snap = call(&mut s, json!({ "m": "open_cities" }));
        assert!(snap.city_page.is_none(), "one page at a time");
        let page = snap.cities_page.unwrap();
        let row = &page.rows[0];
        assert_eq!(
            (&row.doing, row.turns, row.bad),
            (&pick.name, pick.turns, false)
        );
        assert_eq!((page.next, page.summary.as_deref()), (None, Some("1 city")));

        // A row opens the city's page, whose Production is the row's.
        let production = row.production;
        let snap = call(&mut s, json!({ "m": "open_city", "city": id }));
        assert!(snap.cities_page.is_none());
        let city = snap.city_page.unwrap();
        let line = city.yields.iter().find(|y| y.key == "production").unwrap();
        assert_eq!(line.value, production);
    }

    /// 45 units: the idle ones first, then by name; the dock answers the first that needs orders, and a row closes
    /// the list and selects its unit.
    #[test]
    fn a_long_army_lists_the_idle_first_and_a_row_selects_its_unit() {
        let mut s = session();
        let mut s = edited(&mut s, |state| {
            let at = state
                .cities
                .values()
                .find(|c| c.owner == PlayerId(0))
                .unwrap()
                .pos;
            for i in 0..40 {
                let kind = if i % 2 == 0 {
                    UnitKind::Spearman
                } else {
                    UnitKind::Archer
                };
                legatum_core::game::spawn_unit(state, PlayerId(0), kind, at);
            }
        });
        let page = call(&mut s, json!({ "m": "open_army" })).army_page.unwrap();
        let n = page.rows.len();
        assert!(n >= 40, "{n}");
        assert_eq!(page.summary, Some(format!("{n} units · {n} idle")));
        assert!(
            page.rows
                .windows(2)
                .all(|w| (&w[0].name, w[0].id) < (&w[1].name, w[1].id))
        );
        assert!(
            page.rows
                .iter()
                .any(|r| r.place.as_deref().is_some_and(|p| p.starts_with("In ")))
        );

        let first = page.next.expect("a unit that needs orders");
        let snap = call(&mut s, json!({ "m": "select_unit", "unit": first }));
        assert!(snap.army_page.is_none());
        assert!(matches!(snap.selected, Some(Selected::Unit { id, .. }) if id == first));

        call(&mut s, json!({ "m": "sleep" }));
        let page = call(&mut s, json!({ "m": "open_army" })).army_page.unwrap();
        let last = page.rows.last().unwrap();
        assert_eq!(
            (last.id, last.status, last.waits),
            (first, "Order queued", false)
        );
        assert_ne!(page.next, Some(first));
        assert_eq!(page.summary, Some(format!("{n} units · {} idle", n - 1)));

        // The unit already in hand can be chosen again: the list still closes.
        call(&mut s, json!({ "m": "select_unit", "unit": first }));
        call(&mut s, json!({ "m": "open_army" }));
        let snap = call(&mut s, json!({ "m": "select_unit", "unit": first }));
        assert!(snap.army_page.is_none() && snap.selected.is_some());
    }

    #[test]
    fn an_empire_with_nothing_has_empty_lists() {
        let mut s = session();
        edited(&mut s, |state| {
            let mut view = legatum_core::view::player_view(state, PlayerId(0));
            view.units.clear();
            view.cities.clear();
            let army = super::army_page(&view, &[]);
            assert!(army.rows.is_empty() && army.next.is_none() && army.summary.is_none());
            let cities = super::cities_page(&view, &Default::default());
            assert!(cities.rows.is_empty() && cities.next.is_none() && cities.summary.is_none());
        });
    }
}
