//! Market quotes, stockpile forecasts and finished games for the web client.

use serde::Deserialize;

#[derive(Deserialize)]
#[serde(tag = "m", rename_all = "snake_case")]
enum Request {
    /// The finished game's report, or null (`legatum_client::postgame`).
    /// Accepts either a narrow `PostGameInput` JSON or a full `PlayerView` JSON.
    GameReport {
        #[serde(default)]
        neutral: bool,
    },
    /// What an order at the world market costs or pays if nobody else trades (`legatum_client::market`). Needs no view.
    Market(legatum_client::market::MarketAsk),
    /// Gold and Science by city id for builds changed by this turn's orders.
    Gold {
        plan: Box<legatum_core::economy::GoldForecast>,
        changes: Vec<(legatum_core::types::CityId, (i32, i32))>,
    },
    /// The forecast of every stockpile for a plan the app has changed by this turn's orders. Needs no view.
    Stock {
        plan: Box<legatum_core::stockpile::StockPlan>,
    },
}

/// Answer one request as JSON. `view_json` is read only by requests that need it.
pub fn client_call(view_json: &str, request_json: &str) -> Result<String, String> {
    let request: Request = serde_json::from_str(request_json).map_err(|e| e.to_string())?;
    let answer = match request {
        Request::Gold { plan, changes } => {
            serde_json::to_string(&plan.forecast(&changes.into_iter().collect()))
        }
        Request::Stock { plan } => serde_json::to_string(&plan.forecast()),
        Request::Market(ask) => serde_json::to_string(&legatum_client::market::answer(ask)),
        Request::GameReport { neutral } => {
            let input: legatum_client::postgame::PostGameInput =
                serde_json::from_str(view_json).map_err(|e| e.to_string())?;
            let report = legatum_client::postgame::game_report_from_input(&input, neutral);
            serde_json::to_string(&report)
        }
    };
    answer.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use crate::Game;
    use legatum_core::state::{GameSetup, Map};
    use legatum_core::{Faction, Hex, PlayerId, Terrain, UnitKind, game};
    use serde_json::Value;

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
}
