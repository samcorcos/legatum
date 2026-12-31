use super::*;
use crate::fixture::{ENEMY, ME, ViewBuilder, off, planner};
use legatum_core::view::{GoalCityView, PlayerView};
use legatum_core::{AiDifficulty, CityId, Hex, PlayerId, TeamId, UnitKind};

const ROME: PlayerId = PlayerId(3);

/// Us (Switzerland), a rival holding city 5, a third empire `ROME` (a Rome) with city 7.
fn world() -> PlayerView {
    let mut v = ViewBuilder::new(40, 24)
        .city(1, ME, off(4, 4), 5)
        .city(5, ENEMY, off(20, 10), 5)
        .city(6, ENEMY, off(26, 16), 3)
        .city(7, ROME, off(34, 4), 4)
        .build();
    v.players[3].faction = Faction::Rome;
    v
}

fn goal_city(of: PlayerId, holder: PlayerId, city: u32, at: Hex) -> GoalCityView {
    GoalCityView {
        of,
        holder,
        city: CityId(city),
        at,
        name: "City".into(),
    }
}

fn city(v: &PlayerView, id: u32) -> &CityView {
    v.cities.iter().find(|c| c.id == CityId(id)).unwrap()
}

fn normal(v: &PlayerView) -> Planner<'_> {
    let mut p = planner(v, 7);
    p.difficulty = AiDifficulty::Normal;
    p
}

#[test]
fn we_garrison_and_defend_a_goal_city_we_hold_first() {
    let mut v = world();
    v.players[0].faction = Faction::Egypt;
    v.royal_tombs = vec![goal_city(ME, ME, 1, off(4, 4))];
    let p = normal(&v);
    assert!(p.holds_goal_city(city(&v, 1)));
    assert!(p.goal_city_unguarded(city(&v, 1)));
    assert_eq!(p.hall_defense_percent(city(&v, 1)), 150);
    let v = ViewBuilder { view: v }
        .unit(10, ME, UnitKind::Spearman, off(4, 4))
        .unit(11, ME, UnitKind::Spearman, off(5, 4))
        .build();
    let guarded = normal(&v);
    assert!(!guarded.goal_city_unguarded(city(&v, 1)));
    // A captured one is ours to hold too.
    let mut captured = world();
    captured.royal_tombs = vec![goal_city(ENEMY, ME, 1, off(4, 4))];
    assert!(normal(&captured).holds_goal_city(city(&captured, 1)));
    // The Colonia scores for good, so it needs no guard of its own.
    let mut rome = world();
    rome.players[0].faction = Faction::Rome;
    rome.colonias = vec![goal_city(ME, ME, 1, off(4, 4))];
    assert!(!normal(&rome).holds_goal_city(city(&rome, 1)));
}

#[test]
fn a_working_egypt_is_weak() {
    let mut v = world();
    v.players[2].faction = Faction::Egypt;
    let p = normal(&v);
    assert_eq!(p.tomb_weakness_value(city(&v, 5)), 0, "not working");
    v.players[2].tomb_work = true;
    v.players[2].tomb_turns = 5;
    let p = normal(&v);
    // Ten turns without builds left in every city.
    assert_eq!(p.tomb_weakness_value(city(&v, 5)), 40);
    assert_eq!(p.tomb_weakness_value(city(&v, 6)), 40);
    assert_eq!(p.weakness_value(city(&v, 6)), 40);
    // Our own cities are never targets.
    assert_eq!(p.tomb_weakness_value(city(&v, 1)), 0);
}

#[test]
fn egypt_guards_the_city_its_tomb_will_stand_in_while_the_work_is_wanted() {
    let mut v = ViewBuilder::new(40, 24)
        .faction(Faction::Egypt)
        .city(1, ME, off(4, 4), 6)
        .city(2, ME, off(4, 12), 4)
        .build();
    v.turn = 230;
    v.turn_limit = None;
    v.standings = vec![legatum_core::view::TeamStanding {
        team: TeamId(0),
        members: vec![ME],
        vp: 5,
        target: 10,
        victory_hold: None,
        fought: true,
    }]
    .into();
    v.actions.tomb = Some(legatum_core::rules::actions::TombView {
        working: false,
        turns: 0,
        target: goals::TOMB_TURNS,
        site: Some(CityId(1)),
        tomb: None,
        blocker: None,
    });
    let p = normal(&v);
    assert!(p.goal_city_guard(city(&v, 1)));
    assert!(p.goal_city_unguarded(city(&v, 1)));
    assert!(!p.goal_city_guard(city(&v, 2)));
    // Early and far from the target the tomb is not wanted: no city is singled out.
    v.turn = 60;
    assert!(!normal(&v).goal_city_guard(city(&v, 1)));
}
