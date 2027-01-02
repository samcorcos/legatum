use super::*;
use crate::fixture::{ENEMY, ME, ViewBuilder, assert_valid, off};
use crate::goal_actions::goal_actions;
use crate::{Brain, Knobs, ScriptedBrain};
use legatum_core::orders::Action;
use legatum_core::rules::actions::{RetireVeteranView, RetireView};
use legatum_core::view::{PlayerView, TeamStanding};
use legatum_core::{PlayerId, ProductionItem, TeamId, UnitId, UnitKind};

const RETIRE_LEVEL: u8 = legatum_core::goals::SPARTA_RETIRE_LEVEL;

fn planner(v: &PlayerView) -> Planner<'_> {
    Planner::new(v, Knobs::for_faction(v.faction_of(ME)), v.faction_of(ME), 7)
}

fn standing(v: &mut PlayerView, vp: u32, target: u32) {
    v.standings = vec![TeamStanding {
        team: TeamId(0),
        members: vec![ME, PlayerId(1)],
        vp,
        target,
        victory_hold: None,
        fought: true,
    }]
    .into();
}

fn orders_of(v: &PlayerView) -> Vec<Action> {
    goal_actions(v)
        .into_iter()
        .filter_map(|o| match o {
            Order::Action { action } => Some(action),
            _ => None,
        })
        .collect()
}

// ---------- Sparta ----------

/// An Sparta with an Agoge in city 1, a plain city 2, an enemy city, a garrison soldier in
/// each home city, and one soldier per entry of `levels` in city 1 (ids 10, 11, ...).
fn sparta(turn: u32, vp: u32, target: u32, retired: u8, levels: &[u8]) -> PlayerView {
    let mut b = ViewBuilder::new(30, 20)
        .faction(Faction::Sparta)
        .city(1, ME, off(3, 3), 6)
        .city(2, ME, off(3, 10), 6)
        .city(3, ENEMY, off(24, 10), 6)
        .unit(90, ME, UnitKind::Spearman, off(3, 3))
        .unit(91, ME, UnitKind::Spearman, off(3, 10));
    for (i, _) in levels.iter().enumerate() {
        b = b.unit(10 + i as u32, ME, UnitKind::Spearman, off(3, 3));
    }
    let mut v = b.build();
    crate::fixture::begin_great_deed(&mut v);
    v.turn = turn * 2;
    v.turn_limit = None;
    v.players[0].faction_goal_done = false;
    standing(&mut v, vp, target);
    v.cities[0]
        .detail
        .as_mut()
        .unwrap()
        .buildings
        .push(BuildingKind::Agoge);
    let mut veterans = Vec::new();
    for (i, level) in levels.iter().enumerate() {
        let u = v
            .units
            .iter_mut()
            .find(|u| u.id == UnitId(10 + i as u32))
            .unwrap();
        u.level = *level;
        veterans.push(RetireVeteranView {
            unit: u.id,
            level: *level,
            blocker: None,
        });
    }
    v.actions.retire = Some(RetireView {
        retired,
        target: 3,
        level: legatum_core::goals::SPARTA_RETIRE_LEVEL,
        shrines: vec![legatum_core::CityId(1)],
        veterans,
    });
    v
}

fn retired(v: &PlayerView) -> Vec<UnitId> {
    orders_of(v)
        .into_iter()
        .filter_map(|a| match a {
            Action::RetireVeteran { unit } => Some(unit),
            _ => None,
        })
        .collect()
}

#[test]
fn veterans_retire_for_the_mission_that_asks_for_them_and_never_without_it() {
    let levels = [RETIRE_LEVEL, RETIRE_LEVEL, RETIRE_LEVEL + 1];
    // They go at once, early or late: the mission scores as soon as the rest of it is done.
    for (turn, vp) in [(20, 5), (70, 15), (85, 5)] {
        let mut v = sparta(turn, vp, 17, 0, &levels);
        assert_eq!(retired(&v).len(), 3, "turn {turn}");
        // Without the mission the deed gives nothing.
        v.missions.clear();
        assert!(retired(&v).is_empty(), "turn {turn}");
    }
}

#[test]
fn retirement_retires_the_ready_veterans_as_they_arrive_and_takes_the_weakest() {
    let lv = RETIRE_LEVEL;
    // Fewer veterans than owed and nobody in training: nothing is retired yet.
    assert!(retired(&sparta(70, 15, 17, 0, &[lv, lv + 1])).is_empty());
    // With a third soldier one level short, the two who qualify go now.
    let mut v = sparta(70, 15, 17, 0, &[lv, lv + 1, lv - 1]);
    v.actions
        .retire
        .as_mut()
        .unwrap()
        .veterans
        .retain(|x| x.level >= lv);
    let mut gone = retired(&v);
    gone.sort();
    assert_eq!(gone, vec![UnitId(10), UnitId(11)]);
    // Without the mission under way nothing is kept, so nobody goes.
    v.missions.clear();
    assert!(retired(&v).is_empty());
    // Three veterans in total, three owed, only one standing in the shrine city: that one goes
    // now, the rest follow as they arrive.
    let mut v = sparta(70, 15, 17, 0, &[lv, lv, lv]);
    for veteran in &mut v.actions.retire.as_mut().unwrap().veterans[1..] {
        veteran.blocker = Some("elsewhere".into());
    }
    assert_eq!(retired(&v), vec![UnitId(10)]);
    // Two of the three in place: both go.
    let mut v = sparta(70, 15, 17, 0, &[lv, lv, lv]);
    v.actions.retire.as_mut().unwrap().veterans[2].blocker = Some("elsewhere".into());
    let mut gone = retired(&v);
    gone.sort();
    assert_eq!(gone, vec![UnitId(10), UnitId(11)]);
    // None in place: nothing to retire yet.
    let mut v = sparta(70, 15, 17, 0, &[lv, lv, lv]);
    for veteran in &mut v.actions.retire.as_mut().unwrap().veterans {
        veteran.blocker = Some("elsewhere".into());
    }
    assert!(retired(&v).is_empty());
    // Four ready, three owed: the three weakest go, the strongest stays.
    let v = sparta(70, 15, 17, 0, &[lv + 2, lv, lv + 1, lv]);
    let mut gone = retired(&v);
    gone.sort();
    assert_eq!(gone, vec![UnitId(11), UnitId(12), UnitId(13)]);
    // Two already retired: one more completes it, even with fewer veterans than the target.
    let v = sparta(70, 15, 17, 2, &[lv + 1, lv]);
    assert_eq!(retired(&v), vec![UnitId(11)]);
}

#[test]
fn retirement_waits_while_an_enemy_army_stands_at_a_city_it_would_empty() {
    let mut v = sparta(70, 15, 17, 0, &[RETIRE_LEVEL; 3]);
    // The garrison soldier (90) stays in city 1, so it is not emptied.
    v = ViewBuilder { view: v }
        .unit(50, ENEMY, UnitKind::Spearman, off(5, 3))
        .build();
    assert_eq!(retired(&v).len(), 3);
    // Take the garrison away: the veterans are the city's only defenders.
    v.units.retain(|u| u.id != UnitId(90));
    assert!(retired(&v).is_empty());
    v.turn = 290;
    v.turn_limit = Some(300);
    assert_eq!(
        retired(&v).len(),
        3,
        "in the last turns nothing after it matters"
    );
}

#[test]
fn the_sparta_ai_orders_are_valid_with_retirement() {
    let v = sparta(70, 15, 17, 0, &[4, 4, 4]);
    let out = ScriptedBrain::new(Faction::Sparta, 7, ME).orders(&v);
    assert_valid(&v, &out);
    assert_eq!(
        out.iter()
            .filter(|o| matches!(
                o,
                Order::Action {
                    action: Action::RetireVeteran { .. }
                }
            ))
            .count(),
        3
    );
}

fn gather_orders(v: &PlayerView, diff: legatum_core::AiDifficulty) -> Vec<Order> {
    let mut p = planner(v);
    p.difficulty = diff;
    p.gather_veterans();
    p.orders
}

#[test]
fn veterans_gather_at_an_agoge_city_in_the_window() {
    use legatum_core::AiDifficulty::Easy;
    let moved = |turn, vp, levels: &[u8]| {
        let mut v = sparta(turn, vp, 17, 0, levels);
        for u in v.units.iter_mut().filter(|u| u.level >= 4) {
            u.pos = off(3, 10);
        }
        gather_orders(&v, Easy)
    };
    let without_mission = |turn, vp| {
        let mut v = sparta(turn, vp, 17, 0, &[4, 4, 4]);
        v.missions.clear();
        for u in v.units.iter_mut().filter(|u| u.level >= 4) {
            u.pos = off(3, 10);
        }
        gather_orders(&v, Easy)
    };
    let orders = moved(70, 15, &[4, 4, 4]);
    let agoge = off(3, 3);
    for id in [10, 11, 12] {
        assert!(orders.iter().any(|o| matches!(o,
            Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. }
                if *unit == UnitId(id) && to.distance(agoge) <= 1)));
    }
    // The mission that asks for them opens the window early.
    assert!(!moved(20, 5, &[4, 4, 4]).is_empty());
    assert!(without_mission(20, 5).is_empty());
    assert!(moved(70, 15, &[4, 4]).is_empty());
    let home = gather_orders(&sparta(70, 15, 17, 0, &[4, 4, 4]), Easy);
    assert!(
        home.iter()
            .any(|o| matches!(o, Order::SkipUnit { unit } if *unit == UnitId(10)))
    );
}

#[test]
fn gather_veterans_sort_and_limit_are_normal_only() {
    use legatum_core::AiDifficulty::{Easy, Normal, VeryEasy};
    let mut v = sparta(70, 15, 17, 0, &[4, 4, 4, 4]);
    for (i, u) in v.units.iter_mut().filter(|u| u.level >= 4).enumerate() {
        u.pos = off(3, 10 - i as i32);
    }
    let ids = |os: &[Order]| -> Vec<_> {
        os.iter()
            .filter_map(legatum_core::rules::units::order_unit)
            .collect()
    };
    let easy = gather_orders(&v, Easy);
    assert_eq!(ids(&easy), [10, 11, 12, 13].map(UnitId));
    let very_easy = crate::difficulty::lapse(easy, VeryEasy, 1, &v, &[]);
    assert_eq!(ids(&very_easy), [10, 11, 13].map(UnitId));
    assert_eq!(ids(&gather_orders(&v, Normal)), [13, 12, 11].map(UnitId));
}

#[test]
fn the_agoge_goes_in_one_city_once_a_third_of_the_game_is_gone_or_a_veteran_exists() {
    let agoge = ProductionItem::Building {
        building: BuildingKind::Agoge,
    };
    // No shrine anywhere yet: strip the fixture's.
    let bare = |turn, levels: &[u8]| {
        let mut v = sparta(turn, 5, 17, 0, levels);
        v.cities[0].detail.as_mut().unwrap().buildings.clear();
        v.cities[1].detail.as_mut().unwrap().yields.total.production = 9;
        v
    };
    // Early and no veteran: not yet.
    let v = bare(10, &[]);
    assert!(planner(&v).agoge_cities().is_empty());
    assert_eq!(planner(&v).agoge_value(&v.cities[1]), 0);
    // A veteran exists: the highest-Production city is the site, and only it.
    let v = bare(10, &[4]);
    let p = planner(&v);
    assert_eq!(p.agoge_site(), Some(legatum_core::CityId(2)));
    assert!(p.agoge_value(&v.cities[1]) >= 300);
    assert_eq!(p.agoge_value(&v.cities[0]), 0);
    // Later in the game it is wanted regardless.
    let v = bare(60, &[]);
    assert!(planner(&v).agoge_value(&v.cities[1]) >= 300);
    // Being built, or standing, anywhere ends the demand.
    let mut building = bare(60, &[]);
    building.cities[0].detail.as_mut().unwrap().producing = Some(agoge);
    assert_eq!(planner(&building).agoge_site(), None);
    let standing_one = sparta(60, 5, 17, 0, &[]);
    assert_eq!(planner(&standing_one).agoge_site(), None);
    // A done goal needs none.
    let mut done = bare(60, &[]);
    done.actions.retire = None;
    assert_eq!(planner(&done).agoge_site(), None);
}

#[test]
fn rivals_see_a_retired_sparta_army_as_a_thin_target() {
    let mut v = ViewBuilder::new(30, 20)
        .faction(Faction::Switzerland)
        .city(1, ME, off(3, 3), 6)
        .city(2, ENEMY, off(20, 10), 6)
        .unit(50, ENEMY, UnitKind::Spearman, off(20, 10))
        .build();
    v.players[2].faction = Faction::Sparta;
    v.players[2].faction_goal_done = false;
    assert_eq!(planner(&v).retired_army_weakness_value(&v.cities[1]), 0);
    // Its veterans retired (the goal is public): two defenders short of a full garrison.
    v.players[2].faction_goal_done = true;
    let thin = planner(&v).retired_army_weakness_value(&v.cities[1]);
    assert_eq!(thin, 2 * RETIRED_VALUE_PER_MISSING_UNIT);
    // A full garrison is no weakness; a teammate's city is never a target.
    let full = ViewBuilder { view: v.clone() }
        .unit(51, ENEMY, UnitKind::Spearman, off(20, 10))
        .unit(52, ENEMY, UnitKind::Spearman, off(20, 10))
        .build();
    assert_eq!(
        planner(&full).retired_army_weakness_value(&full.cities[1]),
        0
    );
    let mut ally = v.clone();
    ally.players[2].team = TeamId(0);
    assert_eq!(
        planner(&ally).retired_army_weakness_value(&ally.cities[1]),
        0
    );
}

// ---------- Celts ----------

#[test]
fn sparta_units_train_in_the_agoge_city_while_the_goal_is_open() {
    let v = sparta(60, 5, 17, 0, &[]);
    let p = planner(&v);
    assert_eq!(
        p.agoge_training_bonus(&v.cities[0], UnitKind::Spearman),
        AGOGE_TRAINING_BONUS
    );
    assert_eq!(
        p.agoge_training_bonus(&v.cities[1], UnitKind::Spearman),
        0,
        "no shrine there"
    );
    assert_eq!(p.agoge_training_bonus(&v.cities[0], UnitKind::Settler), 0);
    let mut done = v.clone();
    done.actions.retire = None;
    assert_eq!(
        planner(&done).agoge_training_bonus(&done.cities[0], UnitKind::Spearman),
        0
    );
}

#[test]
fn a_rival_goes_farther_for_a_camp_that_arms_the_celts() {
    // A camp 10 hexes from our only city (beyond the ordinary range of 8) in a Celts's land.
    let mut v = ViewBuilder::new(40, 20)
        .faction(Faction::Switzerland)
        .city(1, ME, off(3, 3), 6)
        .city(2, ENEMY, off(12, 3), 6)
        .unit(70, ME, UnitKind::Spearman, off(7, 3))
        .build();
    v.players[2].faction = Faction::Celts;
    for h in off(12, 3).within(3) {
        if let Some(i) = v.index(h) {
            v.tiles[i].owner = Some(ENEMY);
        }
    }
    v.barbarian_camps = vec![legatum_core::view::BarbarianCampView {
        pos: off(12, 6),
        visible: true,
    }];
    assert!(planner(&v).wild_camp_denial(off(12, 6)));
    let mut p = planner(&v);
    let army: Vec<_> = p
        .ctx
        .own_units
        .iter()
        .copied()
        .filter(|u| u.military)
        .collect();
    p.clear_barbarian_camps(&army);
    assert!(!p.orders.is_empty(), "denial widens the range");
    // A teammate's camp is never denied.
    let mut ally = v.clone();
    ally.players[2].team = TeamId(0);
    assert!(!planner(&ally).wild_camp_denial(off(12, 6)));
}

#[test]
fn the_forecast_for_retiring_counts_the_experience_still_missing() {
    let lv = RETIRE_LEVEL;
    let turns = |levels: &[u8], xp: Option<u32>, agoge: bool| {
        let mut v = sparta(70, 15, 17, 0, levels);
        for u in v.units.iter_mut().filter(|u| u.level + 1 >= lv) {
            u.xp = xp;
        }
        if !agoge {
            v.actions.retire.as_mut().unwrap().shrines.clear();
        }
        retire_turns(&v, |_| false).unwrap()
    };
    let ready = turns(&[lv, lv, lv], Some(90), true);
    let near = turns(&[lv - 1, lv - 1, lv - 1], Some(80), true);
    let far = turns(&[lv - 1, lv - 1, lv - 1], Some(46), true);
    assert!(ready < near && near < far, "{ready} {near} {far}");
    // A qualified veteran needs no more training, whatever we know of his experience.
    assert_eq!(turns(&[lv, lv, lv], None, true), ready);
    // Two veterans and nobody behind them: the third starts from the Agoge.
    assert_eq!(turns(&[lv, lv], Some(90), true), far);
    // Soldiers can train while the Agoge is built; a recruit has to wait for it.
    assert_eq!(turns(&[lv - 1, lv - 1, lv - 1], Some(46), false), far);
    assert_eq!(turns(&[lv, lv], Some(90), false), far + AGOGE_BUILD_TURNS);
}

/// One qualified veteran in city 1 and two soldiers one level short with `xp` each.
fn one_ready(xp: u32) -> PlayerView {
    let lv = RETIRE_LEVEL;
    let mut v = sparta(70, 15, 17, 0, &[lv, lv - 1, lv - 1]);
    for u in v.units.iter_mut().filter(|u| u.level + 1 == lv) {
        u.xp = Some(xp);
    }
    let r = v.actions.retire.as_mut().unwrap();
    r.veterans.retain(|x| x.level >= lv);
    v
}

#[test]
fn a_veteran_retires_first_only_while_the_others_can_still_follow() {
    let mut v = one_ready(80);
    v.turn_limit = Some(v.turn + 20);
    assert_eq!(retired(&v), [UnitId(10)]);
    // Too far from level 3 for the turns left: he would be spent for nothing.
    let mut v = one_ready(46);
    v.turn_limit = Some(v.turn + 20);
    assert!(retired(&v).is_empty());
    // Soldiers learn far more slowly at Peace, so the same class needs more turns.
    let at_peace = |turns: u32| {
        let mut v = one_ready(80);
        v.diplomacy.legacy = false;
        v.turn_limit = Some(v.turn + turns);
        retired(&v)
    };
    assert!(at_peace(20).is_empty());
    assert_eq!(at_peace(60), [UnitId(10)]);
}

#[test]
fn normal_sparta_keeps_a_last_defender_until_retiring_him_wins() {
    let normal = |v: &PlayerView| {
        crate::goal_actions::goal_actions_normal(v)
            .into_iter()
            .filter(|o| {
                matches!(
                    o,
                    Order::Action {
                        action: Action::RetireVeteran { .. }
                    }
                )
            })
            .count()
    };
    let threatened = |mut v: PlayerView| {
        v.units.retain(|u| u.id != UnitId(90));
        for u in v.units.iter_mut().filter(|u| u.id.0 == 11 || u.id.0 == 12) {
            u.pos = off(3, 10);
        }
        ViewBuilder { view: v }
            .unit(50, ENEMY, UnitKind::Spearman, off(5, 3))
            .build()
    };
    let v = threatened(one_ready(80));
    assert_eq!(normal(&v), 0);
    // Two retired already, and this one takes us to the target.
    let mut v = threatened(one_ready(80));
    v.actions.retire.as_mut().unwrap().retired = 2;
    standing(&mut v, 16, 17);
    for d in v.missions.iter_mut().flat_map(|m| &mut m.deeds).skip(1) {
        d.done = true;
    }
    assert_eq!(normal(&v), 1);
    // The same mission, but its points do not reach the target: he stays.
    standing(&mut v, 16, 30);
    assert_eq!(normal(&v), 0);
}
