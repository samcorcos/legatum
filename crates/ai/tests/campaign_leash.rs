//! A recorded player campaign whose members were led away from their target; see
//! fixtures/campaign-leash-t131.md.
use legatum_ai::{Brain, ScriptedBrain};
use legatum_core::*;
use std::collections::BTreeMap;

const ME: PlayerId = PlayerId(0);
const TARGET: CityId = CityId(31);
const MEMBERS: [UnitId; 3] = [UnitId(198), UnitId(209), UnitId(236)];

fn state() -> GameState {
    let state: GameState = serde_json::from_reader(flate2::read::GzDecoder::new(
        &include_bytes!("fixtures/campaign-leash-t131.json.gz")[..],
    ))
    .unwrap();
    assert_eq!(state.turn, 131);
    state
}

#[test]
fn campaign_members_never_back_away_from_their_target() {
    let state = state();
    let view = player_view(&state, ME);
    let city = view.cities.iter().find(|c| c.id == TARGET).unwrap().pos;
    let brain = ScriptedBrain::with_difficulty(view.faction_of(ME), 0, ME, AiDifficulty::Hard);
    let orders = brain.campaign_orders(&view, TARGET, &MEMBERS);
    for m in MEMBERS {
        let at = state.units[&m].pos;
        let to = orders.iter().find_map(|o| match o {
            Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. } if *unit == m => {
                Some(*to)
            }
            _ => None,
        });
        let to = to.unwrap_or_else(|| panic!("{m:?} gets no move: {orders:?}"));
        assert!(
            to.distance(city) <= at.distance(city),
            "{m:?} backs away from the target: {at:?} -> {to:?}"
        );
        assert_eq!(to, city, "{m:?} goes at the city: {orders:?}");
    }
}

/// The look-ahead the game plays (`campaign_search_plan`) still sends every member at the city
/// here: three healthy Riflemen beside a city with its Walls at full.
#[test]
fn campaign_look_ahead_attacks_with_every_member() {
    let state = state();
    let view = player_view(&state, ME);
    let city = view.cities.iter().find(|c| c.id == TARGET).unwrap().pos;
    let brain = ScriptedBrain::with_difficulty(view.faction_of(ME), 0, ME, AiDifficulty::Hard);
    let start = std::time::Instant::now();
    let plan = brain.campaign_search_plan(&view, TARGET, &MEMBERS, &|| 0);
    eprintln!("look-ahead: {:?} in {:?}", plan.orders, start.elapsed());
    for m in MEMBERS {
        let at = state.units[&m].pos;
        let to = plan.orders.iter().find_map(|o| match o {
            Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. } if *unit == m => {
                Some(*to)
            }
            _ => None,
        });
        assert!(
            to.is_some_and(|to| to.distance(city) <= at.distance(city)),
            "{m:?} at {at:?}: {:?}",
            plan.orders
        );
    }
}

/// Played forward against Hard's empires, the look-ahead takes the city on the second assault
/// turn, as the planner alone does, with every member attacking each turn.
#[test]
fn campaign_look_ahead_takes_the_city_in_two_assaults() {
    let mut state = state();
    let me = ScriptedBrain::with_difficulty(state.players[0].faction, 0, ME, AiDifficulty::Hard);
    let mut rivals: BTreeMap<PlayerId, ScriptedBrain> = state
        .players
        .iter()
        .filter(|p| p.id != ME)
        .map(|p| {
            let brain = ScriptedBrain::with_difficulty(p.faction, 7, p.id, AiDifficulty::Hard);
            (p.id, brain)
        })
        .collect();
    while state.turn < 134 {
        let view = player_view(&state, ME);
        let plan = me.campaign_search_plan(&view, TARGET, &MEMBERS, &|| 0);
        for m in MEMBERS {
            assert!(
                plan.orders.contains(&Order::MoveUnit {
                    unit: m,
                    to: view.cities.iter().find(|c| c.id == TARGET).unwrap().pos
                }),
                "turn {}: {m:?} does not attack: {:?}",
                state.turn,
                plan.orders
            );
        }
        let mut orders = BTreeMap::from([(ME, plan.orders)]);
        for (p, brain) in &mut rivals {
            orders.insert(
                *p,
                brain.orders_with_decision_trace(&player_view(&state, *p)).0,
            );
        }
        state = resolve_turn(&state, &orders).0;
        if state.cities[&TARGET].owner == ME {
            break;
        }
    }
    assert_eq!(state.cities[&TARGET].owner, ME);
    assert_eq!(state.turn, 134, "taken at the end of turn 133");
    assert!(
        MEMBERS.iter().all(|m| state.units.contains_key(m)),
        "no member lost"
    );
}

/// The look-ahead changes the planner's orders where the battle says so: with one Rifleman at
/// 30 health, the planner pulls it back to heal, while the search, on the game's own config and
/// a fixed clock, finds the city falls sooner when all three attack.
#[test]
fn campaign_look_ahead_overrides_the_planner_when_storming_pays() {
    let mut state = state();
    state.units.get_mut(&UnitId(198)).unwrap().hp = 30;
    let view = player_view(&state, ME);
    let city = view.cities.iter().find(|c| c.id == TARGET).unwrap().pos;
    let brain = ScriptedBrain::with_difficulty(view.faction_of(ME), 0, ME, AiDifficulty::Hard);
    let planner = brain.campaign_orders(&view, TARGET, &MEMBERS);
    let attack = Order::MoveUnit {
        unit: UnitId(198),
        to: city,
    };
    assert!(!planner.contains(&attack), "planner: {planner:?}");
    let searched = brain
        .campaign_search_plan(&view, TARGET, &MEMBERS, &|| 0)
        .orders;
    assert!(searched.contains(&attack), "look-ahead: {searched:?}");
}
