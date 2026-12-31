//! A barbarian raid beside a city without Walls (#4548), on the real rules: raiders who can break
//! into such a city burn it (`rules/barbarians.rs::city_prize`, `burn_city`).
mod common;

use common::{at, brain, explore_all, found_city_at, set_relation, standard_flat_game};
use legatum_ai::Brain;
use legatum_core::diplomacy::RelationState;
use legatum_core::game::spawn_unit;
use legatum_core::rules::barbarians::{BarbarianState, Camp, Raid};
use legatum_core::*;
use std::collections::BTreeMap;

const ME: PlayerId = PlayerId(0);

struct Raided {
    state: GameState,
    town: CityId,
}

/// My capital with a Spearman, a town without Walls eight tiles away, and `raiders` with their
/// camp beyond it.
fn raided(faction: Faction, raiders: &[(UnitKind, Hex)], gold: i32, pop: i32) -> Raided {
    let mut s = standard_flat_game(
        4548,
        28,
        16,
        Terrain::Grassland,
        [faction, Faction::India],
        |_| {},
    );
    s.turn = 40;
    set_relation(&mut s, 0, 1, RelationState::Peace, 1);
    found_city_at(&mut s, ME, at(4, 8));
    let town = found_city_at(&mut s, ME, at(12, 8));
    found_city_at(&mut s, PlayerId(1), at(26, 1));
    s.cities.get_mut(&town).unwrap().population = pop;
    spawn_unit(&mut s, ME, UnitKind::Spearman, at(4, 8));
    s.player_mut(ME).gold = gold;
    let camp = at(18, 8);
    let guard = spawn_unit(&mut s, PlayerId::BARBARIAN, UnitKind::Spearman, camp);
    let raiders = raiders
        .iter()
        .map(|&(kind, pos)| spawn_unit(&mut s, PlayerId::BARBARIAN, kind, pos))
        .collect();
    s.setup.barbarians = true;
    s.barbarians = Some(BarbarianState {
        camps: vec![Camp {
            id: 0,
            pos: camp,
            founded_turn: 30,
            guard: Some(guard),
            scout: None,
            raiders,
            scout_report: None,
            raid: Some(Raid {
                city: town,
                to_spawn: 0,
                next_spawn_turn: 0,
                until_turn: 52,
                foe: None,
                paused: 0,
            }),
            next_raid_turn: 0,
            next_spawn_turn: 200,
            rite: None,
            plunder: 0,
        }],
        next_camp_id: 1,
        last_camp_turn: 200,
        ..Default::default()
    });
    explore_all(&mut s, ME);
    Raided { state: s, town }
}

/// Two Spearmen two tiles from the town, and an Archer between them when `n` is 3.
fn band(n: usize) -> Vec<(UnitKind, Hex)> {
    let band = [
        (UnitKind::Spearman, at(14, 7)),
        (UnitKind::Spearman, at(14, 9)),
        (UnitKind::Archer, at(14, 8)),
    ];
    band[..n].to_vec()
}

/// Whether the town still stands after 14 turns of `play`.
fn town_stands(raid: &Raided, mut play: impl FnMut(&GameState) -> Vec<Order>) -> bool {
    let mut state = raid.state.clone();
    for _ in 0..14 {
        let orders = play(&state);
        state = resolve_turn(&state, &BTreeMap::from([(ME, orders)])).0;
    }
    state.cities.contains_key(&raid.town)
}

#[test]
fn a_raid_burns_a_town_without_walls_and_the_ai_answers_the_turn_it_sees_it() {
    let mut raid = raided(Faction::Rome, &band(3), 0, 3);
    assert!(!town_stands(&raid, |_| Vec::new()), "nobody defends it");
    for level in [
        AiDifficulty::VeryEasy,
        AiDifficulty::Easy,
        AiDifficulty::Normal,
    ] {
        // Every level plays the Normal AI; the seat's level sets its handicap.
        let seat = &mut raid.state.setup.players[0];
        (seat.is_human, seat.difficulty) = (false, level);
        raid.state.player_mut(ME).is_human = false;
        let mut normal = brain(&raid.state, ME, AiDifficulty::Normal);
        let orders = normal.orders(&player_view(&raid.state, ME));
        assert!(
            orders.iter().any(|o| matches!(o,
                Order::SetProduction { city, item: ProductionItem::Unit { unit } }
                    if *city == raid.town && data::unit_stats(*unit).military)),
            "{level:?}: {orders:?}"
        );
    }
}

/// One Spearman in the town cannot hold two raiders. The AI buys a second defender while the Gold
/// still helps.
#[test]
fn the_ai_buys_a_second_defender_before_a_raid_breaks_in() {
    let mut raid = raided(Faction::Switzerland, &band(2), 160, 2);
    spawn_unit(&mut raid.state, ME, UnitKind::Spearman, at(12, 8));
    let mut normal = brain(&raid.state, ME, AiDifficulty::Normal);
    let mut bought = false;
    let stands = town_stands(&raid, |s| {
        let orders = normal.orders(&player_view(s, ME));
        bought |= orders.iter().any(|o| {
            matches!(o,
                Order::BuyItem { city, item: ProductionItem::Unit { unit } }
                    if *city == raid.town && data::unit_stats(*unit).military)
        });
        orders
    });
    assert!(bought, "no defender bought");
    assert!(stands, "the town burned");
}
