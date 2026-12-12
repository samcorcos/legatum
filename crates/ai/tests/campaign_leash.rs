//! A recorded player campaign whose members were led away from their target; see
//! fixtures/campaign-leash-t131.md.
use legatum_ai::ScriptedBrain;
use legatum_core::*;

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
