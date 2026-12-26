//! Public territory and fogged city identity prevent founding too close to a rival city.
mod common;

use common::{
    assert_valid, explore_all, flat_game, found_cities, move_destination, resolve_player,
    roundtrip, unit_orders,
};
use legatum_ai::{Brain, ScriptedBrain};
use legatum_core::game::spawn_unit;
use legatum_core::settlement::settlement_scores;
use legatum_core::visibility::update_explored;
use legatum_core::*;

const ME: PlayerId = PlayerId(0);
const ENEMY: PlayerId = PlayerId(1);

fn scenario() -> (GameState, UnitId, Hex) {
    let mut state = flat_game(
        11,
        24,
        16,
        Terrain::Grassland,
        &[Faction::Switzerland, Faction::Byzantium],
    );
    found_cities(
        &mut state,
        &[(ME, Hex::new(2, 6)), (ENEMY, Hex::new(11, 6))],
    );
    let site = Hex::new(8, 6);
    let settler = spawn_unit(&mut state, ME, UnitKind::Settler, site);
    state.units.get_mut(&settler).unwrap().goto = Some(site);
    explore_all(&mut state, ME);
    state.turn = 20;
    update_explored(&mut state);
    let view = player_view(&state, ME);
    assert!(view.cities.iter().any(|c| c.owner == ENEMY && !c.visible));
    assert!(
        view.tiles
            .iter()
            .any(|t| t.visible && t.owner == Some(ENEMY))
    );
    (state, settler, site)
}

fn relocation(state: &GameState, settler: UnitId, rejected: Hex) -> Vec<Order> {
    let view = player_view(state, ME);
    let unit = view.units.iter().find(|u| u.id == settler).unwrap();
    assert!(
        settlement_scores(&view, unit, &[])
            .iter()
            .all(|s| s.pos != rejected)
    );
    let orders = unit_orders(
        ScriptedBrain::new(view.faction_of(ME), state.setup.seed, ME).orders(&view),
        settler,
    );
    assert!(
        orders.len() == 1 && move_destination(&orders[0]).is_some_and(|to| to != rejected),
        "{orders:?}"
    );
    assert_valid(state, ME, &orders);
    orders
}

#[test]
fn arriving_settler_and_player_advice_reject_border_of_fogged_city() {
    let (state, settler, rejected) = scenario();
    let orders = relocation(&state, settler, rejected);
    let (next, events) = resolve_player(&state, ME, orders);
    assert_ne!(next.units[&settler].pos, rejected);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::OrderFailed { player: ME, .. }))
    );
}

#[test]
fn failed_founding_relocates_next_turn_even_after_save_load() {
    let (state, settler, rejected) = scenario();
    let (next, events) = resolve_player(&state, ME, vec![Order::FoundCity { unit: settler }]);
    assert!(events.iter().any(
        |e| matches!(e, Event::OrderFailed { player: ME, reason } if reason.contains("Too close"))
    ));
    assert!(next.players[0].failed_city_sites.contains(&rejected));
    let reloaded = roundtrip(&next);
    // The failed site remains excluded even if border and city evidence later vanish
    // from a synthetic view (for example, after its owner razes the rival city).
    let mut without_borders = player_view(&reloaded, ME);
    for tile in &mut without_borders.tiles {
        tile.owner = None;
    }
    without_borders.cities.retain(|c| c.owner == ME);
    assert!(
        !legatum_core::settlement::border_city_risks(&without_borders)
            [without_borders.index(rejected).unwrap()]
    );
    assert!(!legatum_core::settlement::known_legal_site(
        &without_borders,
        rejected
    ));
    let orders = relocation(&reloaded, settler, rejected);
    let (moved, events) = resolve_player(&reloaded, ME, orders);
    assert_ne!(moved.units[&settler].pos, rejected);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::OrderFailed { player: ME, .. }))
    );
}
