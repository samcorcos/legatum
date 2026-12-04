//! Gene `contest_hold` on hand-built views: a rival Celts holds its target on Raise the
//! Warbands, and our units can reach one of its camps.

use super::*;
use crate::Knobs;
use crate::fixture::{ENEMY, ME, ViewBuilder, assert_valid, off};
use legatum_core::view::{BarbarianCampView, PlayerView, TeamStanding, VictoryHold};
use legatum_core::{AiDifficulty, Order, PlayerId, UnitId, UnitKind};

const CAMP: (i32, i32) = (12, 6);

fn standing(team: u8, vp: u32, target: u32, held: Option<u32>) -> TeamStanding {
    TeamStanding {
        team: TeamId(team),
        members: if team == 0 {
            vec![ME, PlayerId(1)]
        } else {
            vec![PlayerId(team)]
        },
        vp,
        target,
        victory_hold: held.map(|turns_held| VictoryHold {
            turns_held,
            turns_needed: 10,
        }),
    }
}

/// Our city at (3,6) and a Celtic city at (16,6) whose land holds a known camp at `CAMP`; the
/// Celts score Raise the Warbands (2 VP) and stand at `vp` of a 10 target, holding `held` turns.
fn holding_celts(vp: u32, held: Option<u32>) -> ViewBuilder {
    let mut b = ViewBuilder::new(30, 14)
        .faction(Faction::Switzerland)
        .city(1, ME, off(3, 6), 4)
        .city(2, ENEMY, off(16, 6), 5);
    for h in off(16, 6).within(4) {
        b = b.owner(h, ENEMY);
    }
    b.view.players[2].faction = Faction::Celts;
    b.view.players[2].cities = 1;
    b.view.players[0].cities = 1;
    b.view.players[2].vp = vp;
    b.view.players[2].vp_sources = vec![(VpSource::FactionGoal { of: ENEMY }, 2)];
    b.view.standings = vec![standing(0, 4, 10, None), standing(2, vp, 10, held)].into();
    b.view.barbarian_camps = vec![BarbarianCampView {
        pos: off(CAMP.0, CAMP.1),
        visible: true,
    }];
    b.view.turn = 150;
    b
}

fn planner(v: &PlayerView, gene: i32) -> Planner<'_> {
    let mut p = Planner::new(
        v,
        Knobs::for_faction(Faction::Switzerland),
        Faction::Switzerland,
        7,
    );
    p.difficulty = AiDifficulty::Hard;
    p.decisions.contest_hold = gene;
    p
}

fn run(v: &PlayerView, gene: i32) -> Vec<Order> {
    let mut p = planner(v, gene);
    let army: Vec<&UnitView> = p
        .ctx
        .own_units
        .iter()
        .copied()
        .filter(|u| u.military && u.kind != UnitKind::Scout)
        .collect();
    p.contest_vp_sources(&army);
    p.orders
}

fn ordered(orders: &[Order], id: u32) -> Option<&Order> {
    orders.iter().find(|o| match o {
        Order::MoveUnit { unit, .. }
        | Order::MoveUnitPath { unit, .. }
        | Order::RangedAttack { unit, .. }
        | Order::SkipUnit { unit } => *unit == UnitId(id),
        _ => false,
    })
}

fn heads_to_camp(orders: &[Order], id: u32) -> bool {
    let camp = off(CAMP.0, CAMP.1);
    matches!(ordered(orders, id), Some(Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. })
        if to.distance(camp) <= 2)
        || matches!(ordered(orders, id), Some(Order::RangedAttack { target, .. }) if *target == camp)
}

#[test]
fn a_free_unit_walks_into_an_empty_goal_camp_during_the_hold() {
    let v = holding_celts(10, Some(4))
        .unit(70, ME, UnitKind::Spearman, off(8, 6))
        .build();
    let orders = run(&v, 100);
    assert!(
        matches!(ordered(&orders, 70), Some(Order::MoveUnit { to, .. }) if *to == off(CAMP.0, CAMP.1)),
        "{orders:?}"
    );
    assert_valid(&v, &orders);
    assert!(run(&v, 0).is_empty(), "gene off: nothing");
}

#[test]
fn a_camp_that_would_not_break_the_hold_is_left_alone() {
    // Two VP of margin: losing the goal's 2 VP still leaves the Celts on target.
    let v = holding_celts(12, Some(4))
        .unit(70, ME, UnitKind::Spearman, off(8, 6))
        .build();
    assert!(run(&v, 100).is_empty());
    // Below the target and not holding: the Celts would call again before it matters.
    let v = holding_celts(8, None)
        .unit(70, ME, UnitKind::Spearman, off(8, 6))
        .build();
    assert!(run(&v, 100).is_empty());
}

#[test]
fn at_peace_or_against_a_teammate_nothing_is_sent() {
    let mut v = holding_celts(10, Some(4))
        .unit(70, ME, UnitKind::Spearman, off(8, 6))
        .build();
    v.players[2].team = TeamId(0);
    assert!(run(&v, 100).is_empty());
}

#[test]
fn the_gain_grows_as_the_countdown_runs_and_is_zero_past_it() {
    let early = holding_celts(10, Some(1))
        .unit(70, ME, UnitKind::Spearman, off(8, 6))
        .build();
    let late = holding_celts(10, Some(8))
        .unit(70, ME, UnitKind::Spearman, off(8, 6))
        .build();
    let s = |v: &PlayerView| planner(v, 100).denial_sources()[0].clone();
    let g_early = planner(&early, 100).denial_gain(&s(&early), 1);
    let g_late = planner(&late, 100).denial_gain(&s(&late), 1);
    assert!(g_late > g_early && g_early > 0, "{g_early} {g_late}");
    // Two turns left: a force three turns out arrives after the win.
    assert_eq!(planner(&late, 100).denial_gain(&s(&late), 3), 0);
}

#[test]
fn a_guarded_camp_gets_a_force_that_can_kill_the_guard() {
    // A barbarian Spearman holds the camp. One Spearman alone is a coin flip it may lose; with a
    // Archer and a second Spearman the guard dies and a melee unit steps in.
    let v = holding_celts(10, Some(4))
        .unit(70, ME, UnitKind::Spearman, off(9, 6))
        .unit(71, ME, UnitKind::Spearman, off(9, 7))
        .unit(72, ME, UnitKind::Archer, off(9, 5))
        .unit(
            90,
            PlayerId::BARBARIAN,
            UnitKind::Spearman,
            off(CAMP.0, CAMP.1),
        )
        .build();
    let orders = run(&v, 100);
    let sent = [70, 71, 72]
        .iter()
        .filter(|id| heads_to_camp(&orders, **id))
        .count();
    assert!(sent >= 2, "the force is more than one unit: {orders:?}");
    assert_valid(&v, &orders);
}

#[test]
fn the_holder_of_a_city_about_to_fall_stays_home() {
    // Our only unit holds our broken city (0 HP) with a wounded Celtic Spearman beside it:
    // empty, the city falls to it; held, it does not.
    let mut v = holding_celts(10, Some(4))
        .unit(70, ME, UnitKind::Spearman, off(3, 6))
        .unit_hp(80, ENEMY, UnitKind::Spearman, off(4, 6), 40)
        .build();
    v.cities[0].hp = 0;
    v.barbarian_camps[0].pos = off(6, 6);
    for h in off(6, 6).within(1) {
        if let Some(i) = v.index(h) {
            v.tiles[i].owner = Some(ENEMY);
        }
    }
    let p = planner(&v, 100);
    let holder = p.ctx.own_units.iter().find(|u| u.id == UnitId(70)).unwrap();
    assert!(
        p.contest_cost(holder, TeamId(2)) > 0,
        "the holder's job has a price"
    );
    let orders = run(&v, 100);
    assert!(
        !matches!(ordered(&orders, 70), Some(Order::MoveUnit { to, .. }) if *to == off(6, 6)),
        "{orders:?}"
    );
}

#[test]
fn the_brain_orders_stay_valid_with_the_gene() {
    let v = holding_celts(10, Some(4))
        .unit(70, ME, UnitKind::Spearman, off(8, 6))
        .unit(71, ME, UnitKind::Archer, off(4, 6))
        .build();
    let mut params = crate::AiParams::default();
    params.decisions.contest_hold = 100;
    let mut brain =
        crate::ScriptedBrain::with_params(Faction::Switzerland, 7, ME, AiDifficulty::Hard, &params);
    let orders = crate::Brain::plan(&mut brain, &v);
    assert_valid(&v, &orders);
}

#[test]
fn a_guard_that_cannot_die_before_the_hold_completes_is_not_attacked() {
    // One turn left and a lone Spearman against a strong guard: the fight outlasts the hold.
    let v = holding_celts(10, Some(9))
        .unit(70, ME, UnitKind::Spearman, off(11, 6))
        .unit(
            90,
            PlayerId::BARBARIAN,
            UnitKind::Musketman,
            off(CAMP.0, CAMP.1),
        )
        .build();
    assert!(run(&v, 100).is_empty(), "{:?}", run(&v, 100));
    // Early in the countdown an Archer alone still goes: the guard never heals or replies to a
    // shot, so it wears down over several turns and the Archer walks in.
    let v = holding_celts(10, Some(1))
        .unit(71, ME, UnitKind::Archer, off(10, 6))
        .unit(
            90,
            PlayerId::BARBARIAN,
            UnitKind::Musketman,
            off(CAMP.0, CAMP.1),
        )
        .build();
    let p = planner(&v, 100);
    let army: Vec<&UnitView> = p
        .ctx
        .own_units
        .iter()
        .copied()
        .filter(|u| u.military)
        .collect();
    let s = p.denial_sources()[0].clone();
    let (force, turns) = p.denial_force(&army, &s).expect("a force");
    assert_eq!(force.len(), 1);
    assert!(
        turns > 2,
        "several turns of shots and one to walk in: {turns}"
    );
}

fn declaration(against: TeamId) -> legatum_core::diplomacy::DiplomaticAction {
    legatum_core::diplomacy::DiplomaticAction {
        order: Order::DeclareWar {
            against,
            breach: false,
        },
        effective_turn: 150,
        cost: 0,
        upkeep: 0,
        betrayal: false,
        new_wars: Vec::new(),
        calls: Vec::new(),
        also_agree: Vec::new(),
        blocked_reason: None,
    }
}

#[test]
fn at_peace_a_legal_surprise_war_opens_the_way_to_the_goal_camp() {
    let mut v = holding_celts(10, Some(4))
        .unit(70, ME, UnitKind::Spearman, off(8, 6))
        .build();
    v.diplomacy.legacy = false;
    // No legal declaration (a treaty forbids it): nothing is sent.
    assert!(run(&v, 100).is_empty());
    v.diplomacy.actions = vec![declaration(TeamId(2))];
    let orders = run(&v, 100);
    assert!(
        orders.iter().any(|o| matches!(
            o,
            Order::DeclareWar { against, breach: false } if *against == TeamId(2)
        )),
        "{orders:?}"
    );
    assert!(heads_to_camp(&orders, 70), "{orders:?}");
    assert_valid(&v, &orders);
    // Not holding its target: no war for the camp.
    let mut calm = holding_celts(8, None)
        .unit(70, ME, UnitKind::Spearman, off(8, 6))
        .build();
    calm.diplomacy.legacy = false;
    calm.diplomacy.actions = vec![declaration(TeamId(2))];
    assert!(run(&calm, 100).is_empty());
}

fn watch(v: &PlayerView, gene: i32) -> Vec<Order> {
    let mut p = planner(v, gene);
    let army: Vec<&UnitView> = p
        .ctx
        .own_units
        .iter()
        .copied()
        .filter(|u| u.military && u.kind != UnitKind::Scout)
        .collect();
    p.watch_wild_camps(&army);
    p.orders
}

#[test]
fn before_the_hold_free_units_take_post_near_the_nearest_celtic_camp() {
    // Two VP short of the target: one more goal call would start the hold.
    let v = holding_celts(8, None)
        .unit(70, ME, UnitKind::Spearman, off(5, 6))
        .unit(71, ME, UnitKind::Spearman, off(3, 6))
        .build();
    let orders = watch(&v, 100);
    let camp = off(CAMP.0, CAMP.1);
    assert!(
        matches!(ordered(&orders, 70), Some(Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. })
            if (WATCH_POST_MIN..=WATCH_POST_MAX).contains(&to.distance(camp))),
        "{orders:?}"
    );
    assert!(
        ordered(&orders, 71).is_none(),
        "the city's garrison stays: {orders:?}"
    );
    assert_valid(&v, &orders);
    assert!(watch(&v, 0).is_empty(), "gene off: nothing");
    // Far from the target: no watch.
    let far = holding_celts(4, None)
        .unit(70, ME, UnitKind::Spearman, off(5, 6))
        .build();
    assert!(watch(&far, 100).is_empty());
}

#[test]
fn a_watcher_too_close_to_the_camp_steps_back_to_a_post() {
    let camp = off(CAMP.0, CAMP.1);
    let v = holding_celts(8, None)
        .unit(70, ME, UnitKind::Spearman, off(CAMP.0 - 1, CAMP.1))
        .unit(71, ME, UnitKind::Spearman, off(CAMP.0 - 3, CAMP.1))
        .build();
    assert_eq!(
        v.units
            .iter()
            .find(|u| u.id == UnitId(70))
            .unwrap()
            .pos
            .distance(camp),
        1
    );
    let orders = watch(&v, 100);
    assert!(
        matches!(ordered(&orders, 70), Some(Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. })
            if (WATCH_POST_MIN..=WATCH_POST_MAX).contains(&to.distance(camp))),
        "{orders:?}"
    );
    // Already at a post: it holds (no move away).
    assert!(
        !matches!(
            ordered(&orders, 71),
            Some(Order::MoveUnit { .. } | Order::MoveUnitPath { .. })
        ),
        "{orders:?}"
    );
    assert_valid(&v, &orders);
}

#[test]
fn a_surprise_war_counts_the_march_across_closed_celtic_land_to_an_interior_camp() {
    // One tile farther into Celtic land than `CAMP`: the march must cross a tile that is closed
    // until the declaration opens it.
    let camp = off(CAMP.0 + 1, CAMP.1);
    let mut v = holding_celts(10, Some(4))
        .unit(70, ME, UnitKind::Spearman, off(8, 6))
        .build();
    v.barbarian_camps[0].pos = camp;
    v.diplomacy.legacy = false;
    v.diplomacy.actions = vec![declaration(TeamId(2))];
    let orders = run(&v, 100);
    assert!(
        orders.iter().any(|o| matches!(
            o,
            Order::DeclareWar { against, breach: false } if *against == TeamId(2)
        )),
        "{orders:?}"
    );
    assert!(
        matches!(ordered(&orders, 70), Some(Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. })
            if to.distance(camp) < off(8, 6).distance(camp)),
        "{orders:?}"
    );
    assert_valid(&v, &orders);
}

fn holding_city() -> PlayerView {
    let mut v = ViewBuilder::new(30, 14)
        .faction(Faction::Switzerland)
        .city(1, ME, off(3, 6), 4)
        .city(2, ENEMY, off(12, 6), 5)
        .unit(70, ME, UnitKind::Infantry, off(8, 6))
        .unit(71, ME, UnitKind::Artillery, off(8, 5))
        .build();
    v.players[2].faction = Faction::Rome;
    v.players[2].cities = 1;
    v.players[0].cities = 1;
    v.players[2].vp = 10;
    v.players[2].vp_sources = vec![(
        VpSource::CapitalTaken {
            capital: legatum_core::CityId(2),
        },
        1,
    )];
    v.cities[1].original_capital_of = Some(PlayerId(3));
    v.diplomacy.legacy = false;
    v.diplomacy
        .relations
        .push(legatum_core::diplomacy::Relation {
            a: TeamId(0),
            b: TeamId(2),
            state: legatum_core::diplomacy::RelationState::War,
            effective_turn: 1,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: Some(1),
            declarers: vec![TeamId(2)],
        });
    v.standings = vec![standing(0, 4, 10, None), standing(2, 10, 10, Some(3))].into();
    v.turn = 150;
    v
}

#[test]
fn a_non_celtic_held_capital_gets_a_forecast_city_force() {
    let v = holding_city();
    let p = planner(&v, 100);
    let sources = p.denial_sources();
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].vp, 1);
    assert!(!sources[0].restorable);
    let orders = run(&v, 100);
    assert!(!orders.is_empty(), "the modern force contests the city");
    assert_valid(&v, &orders);
    assert!(run(&v, 0).is_empty());
}

#[test]
fn cities_need_a_live_enemy_hold_and_enough_removable_points() {
    let base = holding_city();
    let mut v = base.clone();
    v.standings[1].vp = 11;
    assert!(
        planner(&v, 100).denial_sources().is_empty(),
        "one VP does not break a one-VP margin"
    );
    v = base.clone();
    v.standings[1].victory_hold = None;
    assert!(planner(&v, 100).denial_sources().is_empty());
    v = base.clone();
    v.players[2].team = TeamId(0);
    assert!(planner(&v, 100).denial_sources().is_empty());
    v = base.clone();
    v.players[2].alive = false;
    assert!(planner(&v, 100).denial_sources().is_empty());
    v = base;
    v.players[2].vp_sources = vec![
        (
            VpSource::CapitalSacked {
                capital: legatum_core::CityId(2),
            },
            1,
        ),
        (VpSource::EraObjective { era: 2 }, 1),
    ];
    assert!(
        planner(&v, 100).denial_sources().is_empty(),
        "permanent points are not city loot"
    );
}

#[test]
fn public_goal_markers_do_not_invent_unknown_city_targets() {
    use legatum_core::view::GoalCityView;
    let mut v = holding_city();
    v.players[2].vp_sources = vec![(VpSource::FactionGoal { of: ENEMY }, 2)];
    v.royal_tombs = vec![GoalCityView {
        of: ENEMY,
        holder: ENEMY,
        city: legatum_core::CityId(2),
        at: off(12, 6),
        name: "Tomb".into(),
    }];
    v.cities[1].visible = false;
    assert_eq!(
        planner(&v, 100).denial_sources().len(),
        1,
        "a remembered city is allowed"
    );
    v.cities.retain(|c| c.owner != ENEMY);
    assert!(
        planner(&v, 100).denial_sources().is_empty(),
        "public marker alone is not a known city or route"
    );
    assert!(run(&v, 100).is_empty());
}

#[test]
fn held_city_sources_sum_once_and_only_when_the_current_holder_scores_them() {
    use legatum_core::view::{CourierHallView, GoalCityView, ImperialDiwanView};
    use legatum_core::{BuildingKind, CityId};
    let base = holding_city();
    for kind in 0..4 {
        let mut v = base.clone();
        let goal = GoalCityView {
            of: PlayerId(3),
            holder: ENEMY,
            city: CityId(2),
            at: off(12, 6),
            name: "Goal".into(),
        };
        match kind {
            0 => v.royal_tombs.push(goal),
            1 => v.colonias.push(goal),
            2 => v.courier_halls.push(CourierHallView {
                of: PlayerId(3),
                holder: ENEMY,
                city: CityId(2),
                tile: Some(off(12, 7)),
            }),
            _ => v.imperial_diwans.push(ImperialDiwanView {
                of: PlayerId(3),
                holder: ENEMY,
                city: CityId(2),
            }),
        }
        v.players[2]
            .vp_sources
            .push((VpSource::FactionGoal { of: PlayerId(3) }, 2));
        let tile = v.index(off(12, 5)).unwrap();
        v.tiles[tile].owner = Some(ENEMY);
        v.tiles[tile].landmark = Some(legatum_core::landmarks::Landmark {
            building: BuildingKind::GreatLibrary,
            city: CityId(2),
            of: ENEMY,
        });
        v.players[2]
            .vp_sources
            .push((VpSource::GreatWork { of: ENEMY }, 2));
        v.standings[1].vp = 14;
        let sources = planner(&v, 100).denial_sources();
        assert_eq!(sources.len(), 1, "kind {kind}");
        assert_eq!(sources[0].vp, 5);
        v.players[2]
            .vp_sources
            .retain(|(s, _)| !matches!(s, VpSource::FactionGoal { .. }));
        assert!(
            planner(&v, 100).denial_sources().is_empty(),
            "unscored goal cannot break this margin"
        );
    }
}

#[test]
fn a_city_force_needs_a_capturer_and_a_siege_that_finishes_before_victory() {
    let mut v = holding_city();
    v.units.retain(|u| u.id != UnitId(70));
    assert!(run(&v, 100).is_empty(), "shooters cannot capture a city");
    let mut v = holding_city();
    v.standings[1].victory_hold.as_mut().unwrap().turns_held = 9;
    assert!(
        run(&v, 100).is_empty(),
        "distant force misses the last turn"
    );
    let mut v = holding_city();
    v.cities[1].walls = true;
    v.cities[1].walls_hp = 500;
    v.cities[1].walls_max_hp = 500;
    v = ViewBuilder { view: v }
        .unit(90, ENEMY, UnitKind::CombatDrone, off(12, 6))
        .build();
    assert!(
        run(&v, 100).is_empty(),
        "city forecast must price the wall and modern garrison"
    );
}

#[test]
fn city_contestation_never_declares_war_or_overrides_an_earlier_order() {
    use legatum_core::diplomacy::RelationState;
    for state in [RelationState::Peace, RelationState::Alliance] {
        let mut v = holding_city();
        v.diplomacy.relations[0].state = state;
        assert!(planner(&v, 100).denial_sources().is_empty());
        assert!(run(&v, 100).is_empty());
    }
    let v = holding_city();
    let mut p = planner(&v, 100);
    p.unit_order(UnitId(70), Order::SkipUnit { unit: UnitId(70) });
    let army: Vec<_> = v.units.iter().filter(|u| u.owner == ME).collect();
    p.contest_vp_sources(&army);
    assert_eq!(p.orders, vec![Order::SkipUnit { unit: UnitId(70) }]);
    let mut normal = planner(&v, 100);
    normal.difficulty = AiDifficulty::Normal;
    normal.contest_vp_sources(&army);
    assert!(normal.orders.is_empty());
}
