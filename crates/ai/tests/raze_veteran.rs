//! Resolved-turn integration test for `raze_save_veteran` (#1706):
//! proves that when Hard razes a frozen occupied city on turn T (while occupation lock
//! forbids a same-turn leaving move via `drop_leaving_orders_of_locked_units`), the veteran
//! survives turn-T resolution on the bare hex and executes a legal planned escape on turn T+1.
use legatum_ai::{Brain, DecisionParams, Knobs, ScriptedBrain};
use legatum_core::game::{blank_game, spawn_unit};
use legatum_core::rules::battle::capture_city;
use legatum_core::rules::cities::found_city;
use legatum_core::state::Map;
use legatum_core::visibility::update_explored;
use legatum_core::*;
use std::collections::BTreeMap;

const ME: PlayerId = PlayerId(0);
const ENEMY: PlayerId = PlayerId(1);

fn at(col: i32, row: i32) -> Hex {
    Hex::from_offset(col, row)
}

#[test]
fn hard_raze_save_veteran_survives_raze_turn_and_executes_legal_escape_next_turn() {
    let mut setup = GameSetup::all_ai(1706);
    setup.players.truncate(2);
    setup.players[0].faction = Faction::Switzerland;
    setup.players[1].faction = Faction::Mongols;
    setup.width = 24;
    setup.height = 16;
    let mut s = blank_game(&setup, Map::new(24, 16, Terrain::Plains));

    // Settled home city far west (empty treasury, so no affordable reinforcements), plus a
    // captured enemy city at (10, 8) still in resistance and occupation-locked.
    let home_settler = spawn_unit(&mut s, ME, UnitKind::Settler, at(3, 8));
    let home = found_city(&mut s, home_settler, &mut Vec::new()).unwrap();
    s.cities.get_mut(&home).unwrap().population = 4;

    let enemy_settler = spawn_unit(&mut s, ENEMY, UnitKind::Settler, at(20, 8));
    found_city(&mut s, enemy_settler, &mut Vec::new()).unwrap();

    let cap_settler = spawn_unit(&mut s, ENEMY, UnitKind::Settler, at(10, 8));
    let captured = found_city(&mut s, cap_settler, &mut Vec::new()).unwrap();
    s.cities.get_mut(&captured).unwrap().population = 3;
    s.cities.get_mut(&captured).unwrap().is_capital = false;
    s.cities.get_mut(&captured).unwrap().original_capital = false;

    // At war with ENEMY (recent war + Peace cooldown so Peace is not available on turn T).
    let dip = s.diplomacy.as_mut().unwrap();
    for rel in &mut dip.relations {
        rel.state = legatum_core::diplomacy::RelationState::War;
        rel.effective_turn = 107;
    }
    dip.peace_cooldowns
        .push(legatum_core::diplomacy::PeaceCooldown {
            from: TeamId(0),
            to: TeamId(1),
            retry_turn: 115,
            kind: legatum_core::diplomacy::TreatyKind::Peace,
        });
    capture_city(&mut s, captured, ME, &mut Vec::new());
    s.cities.get_mut(&captured).unwrap().resistance = 2;
    s.player_mut(ME).gold = 0;
    s.turn = 108;

    // Promoted Musketman pinned inside the captured city (west side open for escape).
    let vet_id = spawn_unit(&mut s, ME, UnitKind::Musketman, at(10, 8));
    {
        let u = s.units.get_mut(&vet_id).unwrap();
        u.xp = 60;
        u.hp = 90;
    }

    // Enemy counterattack force to the east: two Musketmen at distance 2 (threaten this turn
    // without killing the 90-HP veteran on the bare hex) plus two follow-up Spearmen at
    // distance 3 (spotted by a forward Scout so they are visible in PlayerView, pushing
    // `fall >= 50%`), while leaving the west open for turn-(T+1) escape.
    let e1 = spawn_unit(&mut s, ENEMY, UnitKind::Musketman, at(12, 8));
    let e2 = spawn_unit(&mut s, ENEMY, UnitKind::Musketman, at(12, 7));
    let e3 = spawn_unit(&mut s, ENEMY, UnitKind::Spearman, at(13, 8));
    let e4 = spawn_unit(&mut s, ENEMY, UnitKind::Spearman, at(13, 7));
    spawn_unit(&mut s, ME, UnitKind::Scout, at(13, 6));
    update_explored(&mut s);

    let view_t = player_view(&s, ME);
    let vet_view_t = view_t.units.iter().find(|u| u.id == vet_id).unwrap();
    assert_eq!(
        vet_view_t.occupation_lock,
        Some(ENEMY),
        "veteran must start occupation-locked in the captured city"
    );
    assert!(
        vet_view_t.level >= 2,
        "veteran must have promotion level >= 2 (got {})",
        vet_view_t.level
    );

    // Baseline check: with `raze_save_veteran = 0`, the exact same position keeps the city.
    let mut base_brain = ScriptedBrain::with_knobs(
        Faction::Switzerland,
        1706,
        ME,
        Knobs::new(55, 40, 45, 80, 35),
    );
    base_brain.difficulty = AiDifficulty::Hard;
    base_brain.decisions = DecisionParams {
        raze_value: 1,
        raze_save_veteran: 0,
        ..DecisionParams::default()
    };
    assert!(
        !base_brain
            .orders(&view_t)
            .iter()
            .any(|o| matches!(o, Order::Raze { city, razing: true } if *city == captured)),
        "default-off raze_save_veteran=0 must keep the city on turn T"
    );

    let mut brain = ScriptedBrain::with_knobs(
        Faction::Switzerland,
        1706,
        ME,
        Knobs::new(55, 40, 45, 80, 35),
    );
    brain.difficulty = AiDifficulty::Hard;
    brain.decisions = DecisionParams {
        raze_value: 1,
        raze_save_veteran: 100,
        ..DecisionParams::default()
    };

    // Turn T: planner emits Order::Raze { city: captured } and zero illegal leaving orders.
    let orders_t = brain.orders(&view_t);
    let errors_t = validate_orders(&s, ME, &orders_t);
    assert!(
        errors_t.is_empty(),
        "turn-T orders must validate cleanly (errors={errors_t:?})"
    );
    assert!(
        orders_t
            .iter()
            .any(|o| matches!(o, Order::Raze { city, razing: true } if *city == captured)),
        "Hard with raze_save_veteran=100 must raze the doomed frozen city on turn T (orders={orders_t:?})"
    );
    assert!(
        !orders_t.iter().any(|o| matches!(
            o,
            Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. }
                if *unit == vet_id && *to != at(10, 8)
        )),
        "occupation lock must prevent any same-turn leaving move for the locked veteran"
    );

    // Resolve turn T with the enemy pressing the former city hex.
    let enemy_orders_t = vec![
        Order::MoveUnit {
            unit: e1,
            to: at(10, 8),
        },
        Order::MoveUnit {
            unit: e2,
            to: at(10, 8),
        },
        Order::MoveUnit {
            unit: e3,
            to: at(10, 8),
        },
        Order::MoveUnit {
            unit: e4,
            to: at(10, 8),
        },
    ];
    let (s_next, _) = resolve_turn(
        &s,
        &BTreeMap::from([(ME, orders_t), (ENEMY, enemy_orders_t)]),
    );

    // After turn T resolution: city is gone, veteran survived on the bare hex and is unlocked.
    assert!(
        !s_next.cities.contains_key(&captured),
        "captured city must be razed after turn T"
    );
    let vet_after_t = s_next
        .units
        .get(&vet_id)
        .expect("veteran must survive turn-T resolution on the bare hex");
    assert!(vet_after_t.hp > 0);
    let view_t1 = player_view(&s_next, ME);
    let vet_view_t1 = view_t1.units.iter().find(|u| u.id == vet_id).unwrap();
    assert_eq!(
        vet_view_t1.occupation_lock, None,
        "veteran must be unlocked on turn T+1 after the city is razed"
    );

    // Turn T+1: planner issues a legal retreat move off the exposed hex.
    let orders_t1 = brain.orders(&view_t1);
    let errors_t1 = validate_orders(&s_next, ME, &orders_t1);
    assert!(
        errors_t1.is_empty(),
        "turn-(T+1) orders must validate cleanly (errors={errors_t1:?})"
    );
    assert!(
        orders_t1.iter().any(|o| matches!(
            o,
            Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. }
                if *unit == vet_id && *to != vet_after_t.pos
        )),
        "unlocked wounded veteran must plan a legal escape move on turn T+1 (orders={orders_t1:?})"
    );

    // Resolve turn T+1: unlocked veteran legally executes its planned move/action and survives.
    let (s_final, events_t1) = resolve_turn(&s_next, &BTreeMap::from([(ME, orders_t1)]));
    let vet_final = s_final
        .units
        .get(&vet_id)
        .expect("veteran must survive turn T+1");
    assert!(
        vet_final.pos != at(10, 8)
            || events_t1.iter().any(|e| matches!(
                e,
                Event::Battle { attacker, .. } if *attacker == vet_id
            )),
        "unlocked veteran must have moved off the razed hex or fought on turn T+1"
    );
}
