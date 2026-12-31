//! Gene `dead_war_peace` (`diplomacy.rs::dead_war`): a war nobody fights is worth ending,
//! the more so while a rival leader is the war that matters (8.9.17 Mongols review rec 2: the
//! Celts refused 11 Peace offers from Athens over 85 turns of a war their own plan wanted over).
use crate::fixture::{ENEMY, ME, ViewBuilder, off};
use crate::plan::{Plan, PlanKind};
use crate::scripted::Planner;
use legatum_core::diplomacy::{Relation, RelationState};
use legatum_core::view::TeamStanding;
use legatum_core::{AiDifficulty, PlayerId, PlayerView, TeamId, UnitKind};

const THIRD: PlayerId = PlayerId(3);

fn relation(a: TeamId, b: TeamId, state: RelationState, since: u32) -> Relation {
    Relation {
        a,
        b,
        state,
        effective_turn: since,
        guarantee_until: 0,
        version: 1,
        security: None,
        war_id: (state == RelationState::War).then_some(1),
        declarers: if state == RelationState::War {
            vec![b]
        } else {
            Vec::new()
        },
    }
}

/// Turn 80, at War with the enemy since turn 20 (it declared), twice its public army, at
/// Peace with a third empire that leads the VP race (6 of 10) and stands within 12 hexes.
fn dead_view() -> PlayerView {
    let mut v = ViewBuilder::new(40, 20)
        .city(1, ME, off(4, 8), 3)
        .city(2, ME, off(4, 12), 3)
        .city(10, ENEMY, off(32, 6), 3)
        .city(11, ENEMY, off(32, 10), 3)
        .city(12, ENEMY, off(32, 14), 3)
        .city(20, THIRD, off(14, 4), 3)
        .city(21, THIRD, off(14, 16), 3)
        .unit(1, ME, UnitKind::Spearman, off(5, 8))
        .unit(2, ME, UnitKind::Spearman, off(5, 12))
        .build();
    v.turn = 80;
    v.diplomacy.legacy = false;
    let (me, enemy, third) = (v.team, v.team_of(ENEMY), v.team_of(THIRD));
    v.diplomacy.relations = vec![
        relation(me, enemy, RelationState::War, 20),
        relation(me, third, RelationState::Peace, 0),
        relation(enemy, third, RelationState::Peace, 0),
    ];
    for p in &mut v.players {
        p.cities = v.cities.iter().filter(|c| c.owner == p.id).count() as u32;
    }
    crate::fixture::set_armies(&mut v, &[(ME, 300), (ENEMY, 150), (THIRD, 300)]);
    v.standings = [(me, ME, 3), (enemy, ENEMY, 2), (third, THIRD, 6)]
        .map(|(team, member, vp)| TeamStanding {
            team,
            members: vec![member],
            vp,
            target: 10,
            victory_hold: None,
            fought: true,
        })
        .to_vec()
        .into();
    v
}

fn planner(v: &PlayerView, gene: i32, plan: PlanKind) -> Planner<'_> {
    let mut p = crate::fixture::planner(v, 7);
    p.difficulty = AiDifficulty::Normal;
    p.plan_routing = true;
    p.decisions.dead_war_peace = gene;
    // These tests read `dead_war_peace` alone; the settle tests below set their own gene.
    p.decisions.settle_for_runaway = 0;
    p.campaigns.plan.active = Some(Plan {
        kind: plan,
        start_turn: v.turn - 5,
        review_turn: v.turn + 5,
        reserve: 0,
        value: 0,
        terms: Vec::new(),
        breach: false,
        misses: 0,
    });
    p
}

fn peace_plan(v: &PlayerView) -> PlanKind {
    PlanKind::Peace {
        with: v.team_of(ENEMY),
    }
}

#[test]
fn a_war_the_plan_does_not_fight_scores_peace() {
    let v = dead_view();
    let enemy = v.team_of(ENEMY);
    let off = planner(&v, 0, peace_plan(&v)).peace_diagnosis(enemy);
    assert!(off.wants, "the plan wants this war over: {off:?}");
    assert!(
        off.score.is_some_and(|s| s < 0),
        "gene off: twice the enemy's army refuses its Peace: {off:?}"
    );
    // Gene `peace_follows_plan` 2: plain Normal's own Peace plan floors the score at zero.
    let mut follows = planner(&v, 0, peace_plan(&v));
    follows.decisions.peace_follows_plan = 2;
    assert_eq!(follows.peace_diagnosis(enemy).score, Some(0));
    let on = planner(&v, 12, peace_plan(&v)).peace_diagnosis(enemy);
    assert!(on.wants);
    assert!(
        on.score.is_some_and(|s| s >= 0),
        "gene on: a dead war's Peace is accepted: {on:?}"
    );
    assert!(on.terms.contains(&("dead war", 30)), "{on:?}");
    assert!(
        on.terms.contains(&("rival leader", 20)),
        "the VP leader within reach is the war that matters: {on:?}"
    );
    assert!(
        !on.terms.iter().any(|(t, _)| *t == "truce forgoes pressing"),
        "a dead war presses nothing: {on:?}"
    );
}

#[test]
fn a_recent_skirmish_does_not_veto_a_dead_wars_peace() {
    let v = dead_view();
    let enemy = v.team_of(ENEMY);
    let mut off = planner(&v, 0, peace_plan(&v));
    off.campaigns.plan.war_fights.insert(enemy, v.turn - 2);
    assert_eq!(
        off.wants_peace_why(enemy),
        (false, "peace would be broken"),
        "gene off: one recent skirmish vetoes the Peace the plan wants"
    );
    let mut on = planner(&v, 12, peace_plan(&v));
    on.campaigns.plan.war_fights.insert(enemy, v.turn - 2);
    assert!(on.dead_war(enemy).is_some());
    assert!(on.wants_peace(enemy), "{:?}", on.wants_peace_why(enemy));
}

#[test]
fn a_war_still_fought_or_worth_keeping_is_not_dead() {
    let v = dead_view();
    let enemy = v.team_of(ENEMY);
    // The plan fights this enemy.
    let p = planner(&v, 12, PlanKind::Contain { against: enemy });
    assert_eq!(p.dead_war(enemy), None);
    // Too young.
    let p = planner(&v, 61, peace_plan(&v));
    assert_eq!(p.dead_war(enemy), None);
    // Our army stands at one of its cities.
    let mut at_city = dead_view();
    at_city.units[0].pos = off(30, 10);
    let p = planner(&at_city, 12, peace_plan(&at_city));
    assert_eq!(p.dead_war(enemy), None);
    // W2.3 stands: a rich, hollow enemy (a Power lead, an army per city at most half the
    // median's) is a war worth keeping.
    let mut hollow = dead_view();
    hollow.players[ENEMY.0 as usize].lead_percent = 64;
    crate::fixture::set_armies(&mut hollow, &[(ME, 300), (ENEMY, 30), (THIRD, 300)]);
    let p = planner(&hollow, 12, peace_plan(&hollow));
    assert!(crate::threat::hollow_bonus(&hollow, enemy) > 0);
    assert_eq!(p.dead_war(enemy), None);
    // A co-belligerent: the enemy is itself at war with the VP leader, so its army is already
    // on the front that matters (Chur T137: an early offer to Japan turned Japan's Peace offer
    // to the Swiss).
    let mut busy = dead_view();
    let third = busy.team_of(THIRD);
    busy.diplomacy.relations[2].state = RelationState::War;
    let p = planner(&busy, 12, peace_plan(&busy));
    assert!(busy.teams_at_war(enemy, third));
    assert_eq!(p.dead_war(enemy), None);
    // The VP leader: even an idle war costs it (`leader_war`).
    let mut leader = dead_view();
    let third = leader.team_of(THIRD);
    leader.standings = [(leader.team, ME, 3), (enemy, ENEMY, 8), (third, THIRD, 4)]
        .map(|(team, member, vp)| TeamStanding {
            team,
            members: vec![member],
            vp,
            target: 10,
            victory_hold: None,
            fought: true,
        })
        .to_vec()
        .into();
    let p = planner(&leader, 12, peace_plan(&leader));
    assert!(p.leader_war(enemy));
    assert_eq!(p.dead_war(enemy), None);
}

/// Gene `settle_for_runaway`: a live war the plan fights, with the VP leader elsewhere.
#[test]
fn a_live_war_is_worth_settling_while_a_rival_leads() {
    let v = dead_view();
    let (enemy, third) = (v.team_of(ENEMY), v.team_of(THIRD));
    let campaign = PlanKind::Contain { against: enemy };
    let term = |p: &Planner<'_>| {
        p.peace_terms(enemy, 20, 0, false)
            .into_iter()
            .find(|(name, _)| *name == "settle to face the leader")
            .map(|(_, x)| x)
    };
    let off = planner(&v, 0, campaign.clone());
    assert_eq!(off.settle_pull(enemy), None);
    assert_eq!(term(&off), None);
    let mut on = planner(&v, 0, campaign.clone());
    on.decisions.settle_for_runaway = 30;
    // The leader's cities are within 12 hexes of ours: the full gene.
    assert_eq!(on.settle_pull(enemy), Some(30));
    assert_eq!(term(&on), Some(30));
    // Never toward the leader itself.
    assert_eq!(on.settle_pull(third), None);
    // The enemy is the leader's ally: a Peace with it frees nothing against the leader.
    let mut allied = dead_view();
    allied.diplomacy.relations[2].state = RelationState::Alliance;
    let mut p = planner(&allied, 0, campaign);
    p.decisions.settle_for_runaway = 30;
    assert_eq!(p.settle_pull(enemy), None);
}

/// Gene `runaway_economy`: the richest team with the most cities, before VP shows it.
#[test]
fn an_economic_runaway_is_read_from_public_economy_and_cities() {
    let mut v = dead_view();
    let third = v.team_of(THIRD);
    v.standings = v
        .standings
        .iter()
        .cloned()
        .map(|mut s| {
            s.vp = 2;
            s
        })
        .collect::<Vec<_>>()
        .into();
    let set = |v: &mut PlayerView, id: PlayerId, economy: i32, cities: u32| {
        let p = v.players.iter_mut().find(|p| p.id == id).unwrap();
        p.economy = economy;
        p.cities = cities;
    };
    set(&mut v, ME, 100, 4);
    set(&mut v, ENEMY, 110, 5);
    set(&mut v, THIRD, 150, 6);
    let read = |v: &PlayerView, gene: i32| {
        let mut p = planner(v, 0, PlanKind::Economy);
        p.decisions.runaway_economy = gene;
        p.economic_lead().map(|(team, _)| team)
    };
    assert_eq!(read(&v, 0), None, "gene off");
    assert_eq!(read(&v, 130), Some(third));
    assert_eq!(
        read(&v, 140),
        None,
        "136% of the next richest is under 140%"
    );
    // Fewer cities than another team: rich, not a runaway.
    let mut small = v.clone();
    set(&mut small, ENEMY, 110, 7);
    assert_eq!(read(&small, 130), None);
    // Under 5 cities: too early to call.
    let mut early = v.clone();
    set(&mut early, THIRD, 150, 4);
    set(&mut early, ENEMY, 110, 3);
    assert_eq!(read(&early, 130), None);
    // Our ally is never our target.
    let mut ally = v.clone();
    ally.diplomacy.relations[1].state = RelationState::Alliance;
    assert_eq!(read(&ally, 130), None);
}

/// Gene `enemy_of_enemy`: the enemy fights a bigger enemy of ours.
#[test]
fn an_enemy_that_fights_our_bigger_enemy_is_worth_a_peace() {
    let mut v = dead_view();
    let (enemy, third) = (v.team_of(ENEMY), v.team_of(THIRD));
    // We and the enemy (army 150) are both at War with the third (army 300).
    v.diplomacy.relations[1].state = RelationState::War;
    v.diplomacy.relations[2].state = RelationState::War;
    let mut p = planner(&v, 0, PlanKind::Contain { against: third });
    p.decisions.enemy_of_enemy = 0;
    assert_eq!(p.enemy_of_enemy(enemy), 0, "gene off");
    p.decisions.enemy_of_enemy = 20;
    assert_eq!(p.enemy_of_enemy(enemy), 20);
    assert!(
        p.peace_terms(enemy, 20, 0, false)
            .contains(&("enemy of our enemy", 20))
    );
    // The bigger of the two is not bought off by the smaller one's war.
    assert_eq!(p.enemy_of_enemy(third), 0);
    // No shared enemy, no favour.
    let peaceful = dead_view();
    let mut p = planner(&peaceful, 0, PlanKind::Economy);
    p.decisions.enemy_of_enemy = 20;
    assert_eq!(p.enemy_of_enemy(enemy), 0);
}

/// Gene `runaway_economy`: the economic runaway is the runaway read without a VP lead.
#[test]
fn an_economic_runaway_is_the_runaway_read_when_vp_is_level() {
    let mut v = dead_view();
    let third = v.team_of(THIRD);
    v.standings = v
        .standings
        .iter()
        .cloned()
        .map(|mut s| {
            s.vp = 2;
            s
        })
        .collect::<Vec<_>>()
        .into();
    for (id, economy, cities) in [(ME, 100, 4), (ENEMY, 110, 5), (THIRD, 150, 6)] {
        let p = v.players.iter_mut().find(|p| p.id == id).unwrap();
        p.economy = economy;
        p.cities = cities;
    }
    let mut p = planner(&v, 0, PlanKind::Economy);
    p.decisions.runaway_economy = 0;
    assert_eq!(p.runaway_read(), None, "gene off");
    p.decisions.runaway_economy = 115;
    let read = p.runaway_read().expect("economic read");
    assert_eq!(
        (read.team, read.economy_percent, read.vp_lead),
        (third, 136, 0)
    );
    assert!(read.score >= 36, "{read:?}");
}
