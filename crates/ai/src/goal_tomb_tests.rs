use super::*;
use crate::fixture::{ENEMY, ME, ViewBuilder, assert_valid, off};
use crate::{Brain, ScriptedBrain};
use legatum_core::orders::Order;
use legatum_core::view::TeamStanding;
use legatum_core::{AiDifficulty, Faction, PlayerId, TeamId, UnitKind, goals};

const CAPITAL: CityId = CityId(1);

fn tomb(working: bool, turns: u32) -> TombView {
    TombView {
        working,
        turns,
        target: goals::TOMB_TURNS,
        site: Some(CAPITAL),
        tomb: None,
        blocker: None,
    }
}

/// An Egypt at `turn` with `vp` of `target`: a walled capital garrisoned by two Spearmen (one on
/// the tile), two other cities, and a quiet rival far away at peace.
fn egypt(turn: u32, vp: u32, target: u32) -> PlayerView {
    let mut v = ViewBuilder::new(40, 24)
        .faction(Faction::Egypt)
        .city(1, ME, off(4, 4), 6)
        .city(2, ME, off(4, 12), 4)
        .city(4, ME, off(10, 4), 4)
        .city(3, ENEMY, off(34, 20), 5)
        .unit(10, ME, UnitKind::Spearman, off(4, 4))
        .unit(11, ME, UnitKind::Spearman, off(5, 4))
        .build();
    crate::fixture::begin_great_deed(&mut v);
    v.diplomacy.legacy = false;
    v.cities.iter_mut().find(|c| c.id == CAPITAL).unwrap().walls = true;
    v.turn = turn;
    v.turn_limit = None;
    v.standings = vec![TeamStanding {
        team: TeamId(0),
        members: vec![ME, PlayerId(1)],
        vp,
        target,
        victory_hold: None,
        fought: true,
    }]
    .into();
    v.actions.tomb = Some(tomb(false, 0));
    v
}

fn tomb_orders(v: &PlayerView) -> (bool, bool) {
    let o = crate::goal_actions::goal_actions_hard(v);
    (
        o.contains(&Order::Action {
            action: Action::Tomb { build: true },
        }),
        o.contains(&Order::Action {
            action: Action::Tomb { build: false },
        }),
    )
}

fn tomb_orders_normal(v: &PlayerView) -> (bool, bool) {
    let o = crate::goal_actions::goal_actions(v);
    (
        o.contains(&Order::Action {
            action: Action::Tomb { build: true },
        }),
        o.contains(&Order::Action {
            action: Action::Tomb { build: false },
        }),
    )
}

fn with_enemy(v: PlayerView, id: u32, pos: legatum_core::Hex) -> PlayerView {
    ViewBuilder { view: v }
        .unit(id, ENEMY, UnitKind::Spearman, pos)
        .build()
}

#[test]
fn the_tomb_starts_when_its_points_reach_the_target_or_the_game_is_late() {
    // 8 of 10: the 2 VP (and one more earned meanwhile) reach the target with time to hold.
    assert_eq!(tomb_orders(&egypt(100, 8, 10)), (true, false));
    // 7 of 10 with the lead: still the target.
    assert_eq!(tomb_orders(&egypt(100, 7, 10)), (true, false));
    // Far from the target in mid-game: 15 turns of no builds are not worth 2 VP yet.
    assert_eq!(tomb_orders(&egypt(60, 3, 10)), (false, false));
    assert_eq!(tomb_orders(&egypt(150, 5, 10)), (false, false));
    assert_eq!(tomb_orders(&egypt(180, 5, 10)), (false, false));
    // Easy/Normal preserves the original 60% (T180), 2-city, unwalled behavior.
    let mut normal_unwalled = egypt(180, 2, 10);
    normal_unwalled.cities.retain(|c| c.id != CityId(4));
    normal_unwalled
        .cities
        .iter_mut()
        .find(|c| c.id == CAPITAL)
        .unwrap()
        .walls = false;
    assert_eq!(tomb_orders_normal(&normal_unwalled), (true, false));
    // Late in an open-ended game (75%, T225) on Hard, trailing badly: do not paint a 2-VP target.
    assert_eq!(tomb_orders(&egypt(225, 2, 10)), (false, false));
    // 75% of the game gone and in genuine VP contention: the points are banked.
    assert_eq!(tomb_orders(&egypt(225, 5, 10)), (true, false));
    // Non-decisive Tomb waits when an enemy is within 8 hexes, when Egypt has <3 cities, or
    // when the capital lacks Walls.
    let mut war_near = egypt(225, 5, 10);
    war_near.diplomacy.legacy = true;
    let war_near = with_enemy(war_near, 55, off(11, 12));
    assert_eq!(tomb_orders(&war_near), (false, false));
    let mut small = egypt(225, 5, 10);
    small.cities.retain(|c| c.id != CityId(4));
    assert_eq!(tomb_orders(&small), (false, false));
    let mut unwalled = egypt(225, 5, 10);
    unwalled
        .cities
        .iter_mut()
        .find(|c| c.id == CAPITAL)
        .unwrap()
        .walls = false;
    assert_eq!(tomb_orders(&unwalled), (false, false));
    // Too late to finish before a turn limit: never. (With no limit the game ends when
    // someone wins, so there is no "too late".)
    let mut limited = egypt(290, 8, 10);
    limited.turn_limit = Some(300);
    assert_eq!(tomb_orders(&limited), (false, false));
}

#[test]
fn the_tomb_waits_for_its_city_to_be_garrisoned() {
    let mut v = egypt(240, 5, 10);
    v.units.retain(|u| u.id.0 != 11);
    assert_eq!(tomb_orders(&v), (false, false), "one guard of two");
    v.units.retain(|u| u.id.0 != 10);
    assert_eq!(tomb_orders(&v), (false, false), "no guard");
    // Wanted, so the site is the city to guard first.
    assert_eq!(tomb_guard_site(&v, true), Some(CAPITAL));
    // When the 2 VP decide the game one guard on the tile is enough.
    let mut decisive = egypt(100, 8, 10);
    decisive.units.retain(|u| u.id.0 != 11);
    assert_eq!(tomb_orders(&decisive), (true, false));
    // Guards beside the city but none on it: not held.
    let mut beside = egypt(240, 5, 10);
    beside.units.retain(|u| u.id.0 != 10);
    beside = ViewBuilder { view: beside }
        .unit(12, ME, UnitKind::Spearman, off(4, 5))
        .build();
    assert_eq!(tomb_orders(&beside), (false, false));
}

#[test]
fn an_enemy_army_on_the_approaches_holds_the_start_and_pauses_the_work() {
    let war_egypt = || {
        let mut v = egypt(240, 8, 10);
        v.diplomacy.legacy = true;
        v
    };
    // An at-war army four hexes from the second city: the work would leave it without builds.
    let v = with_enemy(war_egypt(), 50, off(8, 12));
    assert_eq!(tomb_orders(&v), (false, false));
    // Working with that army five hexes out: not yet at the gates, the work goes on.
    let mut far = with_enemy(war_egypt(), 50, off(9, 12));
    far.actions.tomb = Some(tomb(true, 4));
    assert_eq!(tomb_orders(&far), (false, false));
    // At the gates: pause so the cities build defenders again.
    let mut near = with_enemy(war_egypt(), 50, off(6, 12));
    near.actions.tomb = Some(tomb(true, 4));
    assert_eq!(tomb_orders(&near), (false, true));
    // Two turn ends from standing: finish it.
    near.actions.tomb = Some(tomb(true, goals::TOMB_TURNS - 2));
    assert_eq!(tomb_orders(&near), (false, false));
    // Ten turns in, one unit at the gates does not stop it; three do.
    near.actions.tomb = Some(tomb(true, 10));
    assert_eq!(tomb_orders(&near), (false, false));
    let mut army = with_enemy(with_enemy(near, 51, off(6, 13)), 52, off(5, 14));
    assert_eq!(tomb_orders(&army), (false, true));
    army.actions.tomb = Some(tomb(true, 5));
    assert_eq!(
        tomb_orders(&army),
        (false, true),
        "one tolerated at five turns"
    );
}

#[test]
fn a_paused_count_resumes_when_the_approaches_clear() {
    // Mid-game and far from the target, a fresh tomb waits; a count already started is
    // finished once it is safe, since its turns are sunk.
    let mut v = egypt(120, 4, 10);
    assert_eq!(tomb_orders(&v), (false, false));
    v.actions.tomb = Some(tomb(false, 6));
    assert_eq!(tomb_orders(&v), (true, false));
    // Still an army near: it stays paused.
    let mut near = v.clone();
    near.diplomacy.legacy = true;
    let near = with_enemy(near, 50, off(7, 4));
    assert_eq!(tomb_orders(&near), (false, false));
}

#[test]
fn the_work_pauses_when_the_game_ends_before_it_can_finish() {
    let mut v = egypt(250, 5, 10);
    v.turn_limit = Some(260);
    v.actions.tomb = Some(tomb(true, 2));
    assert_eq!(tomb_orders(&v), (false, true));
    v.actions.tomb = Some(tomb(true, 10));
    assert_eq!(
        tomb_orders(&v),
        (false, false),
        "five turn ends left, ten turns"
    );
}

#[test]
fn barbarians_that_spare_no_one_count_only_at_two_hexes() {
    let v = ViewBuilder {
        view: egypt(240, 5, 10),
    }
    .unit(
        60,
        legatum_core::PlayerId::BARBARIAN,
        UnitKind::Spearman,
        off(4, 8),
    )
    .build();
    // Four hexes from both cities: a raider that far is no threat to the work.
    assert_eq!(tomb_orders(&v), (true, false));
    let v = ViewBuilder {
        view: egypt(240, 5, 10),
    }
    .unit(
        60,
        legatum_core::PlayerId::BARBARIAN,
        UnitKind::Spearman,
        off(4, 10),
    )
    .build();
    assert_eq!(tomb_orders(&v), (false, false));
}

#[test]
fn nothing_is_ordered_when_the_tomb_stands_or_is_blocked() {
    let mut v = egypt(240, 5, 10);
    v.actions.tomb.as_mut().unwrap().tomb = Some(CAPITAL);
    assert_eq!(tomb_orders(&v), (false, false));
    let mut v = egypt(240, 5, 10);
    v.actions.tomb.as_mut().unwrap().blocker = Some("no".into());
    assert_eq!(tomb_orders(&v), (false, false));
    let v = egypt(240, 5, 10);
    assert_eq!(tomb_action(&v, true), Some(Action::Tomb { build: true }));
}

#[test]
fn the_brain_orders_a_valid_start() {
    let v = egypt(240, 5, 10);
    for difficulty in [AiDifficulty::Normal, AiDifficulty::Hard] {
        let orders = ScriptedBrain::with_difficulty(Faction::Egypt, 7, ME, difficulty).orders(&v);
        assert_valid(&v, &orders);
        assert!(
            orders.contains(&Order::Action {
                action: Action::Tomb { build: true }
            }),
            "{difficulty:?}: {orders:?}"
        );
    }
}

#[test]
fn searched_egypt_waits_for_the_tomb_with_or_without_a_trace() {
    use crate::search::{SearchBrain, SearchConfig};
    let view = egypt(180, 5, 10);
    let brain = || {
        SearchBrain::new(
            ScriptedBrain::with_difficulty(Faction::Egypt, 7, ME, AiDifficulty::Hard),
            SearchConfig::fast_hard(),
        )
    };
    let live = brain().orders(&view);
    let (traced, _) = brain().orders_with_decision_trace(&view);
    assert!(!traced.contains(&Order::Action {
        action: Action::Tomb { build: true }
    }));
    assert_eq!(live, traced);
}
