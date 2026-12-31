use super::*;
use crate::fixture::{ENEMY, ME, ViewBuilder, planner};
use legatum_core::diplomacy::DiplomaticAction;
use legatum_core::view::PlayerView;
use legatum_core::{CityId, Hex, UnitId, UnitKind};

const HOME: Hex = Hex::new(10, 8);
const RIVAL: Hex = Hex::new(18, 8);
const OTHER: PlayerId = PlayerId(3);
const FAR: Hex = Hex::new(10, 17);

fn normal(v: &PlayerView, gene: i32) -> Planner<'_> {
    let mut p = planner(v, 7);
    p.difficulty = AiDifficulty::Normal;
    p.decisions.rome_opening_finish = gene;
    p
}

/// Normal Rome at war beside an unwalled rival city: one Spearman per entry of `hp` on the
/// city's ring, and a rival Spearman inside when `garrison`.
fn siege(city_hp: i32, hp: &[i32], garrison: bool) -> PlayerView {
    let mut b = ViewBuilder::new(40, 24)
        .faction(Faction::Rome)
        .city(1, ME, HOME, 3)
        .city(5, ENEMY, RIVAL, 3);
    let ring = RIVAL.ring(1);
    for (i, hp) in hp.iter().enumerate() {
        b = b.unit_hp(i as u32 + 1, ME, UnitKind::Spearman, ring[i], *hp);
    }
    if garrison {
        b = b.unit(90, ENEMY, UnitKind::Spearman, RIVAL);
    }
    let mut v = b.build();
    v.turn = 22;
    let city = v.cities.iter_mut().find(|c| c.pos == RIVAL).unwrap();
    city.hp = city_hp;
    city.visible = true;
    assert!(v.at_war(ME, ENEMY));
    v
}

fn assault<'a>(v: &'a PlayerView, gene: i32) -> Planner<'a> {
    let mut p = normal(v, gene);
    p.choose_rome_opening();
    let army: Vec<_> = v.units.iter().filter(|u| u.owner == ME).collect();
    p.rome_finish_assault(&army);
    p
}

fn hits(p: &Planner<'_>, unit: u32) -> bool {
    p.orders.contains(&Order::MoveUnit {
        unit: UnitId(unit),
        to: RIVAL,
    })
}

/// Two rivals at peace that Rome may declare on: `ENEMY` (of `people`) six hexes from Rome,
/// `OTHER` nine hexes away.
fn two_rivals(people: Faction, turn: u32) -> PlayerView {
    let mut v = ViewBuilder::new(40, 24)
        .faction(Faction::Rome)
        .city(1, ME, HOME, 3)
        .city(5, ENEMY, Hex::new(16, 8), 3)
        .city(6, OTHER, FAR, 3)
        .unit(1, ME, UnitKind::Spearman, Hex::new(11, 8))
        .unit(2, ME, UnitKind::Spearman, Hex::new(11, 9))
        .unit(3, ME, UnitKind::Spearman, Hex::new(10, 9))
        .build();
    v.turn = turn;
    v.diplomacy.legacy = false;
    for team in [v.team_of(ENEMY), v.team_of(OTHER)] {
        v.diplomacy.actions.push(DiplomaticAction {
            new_wars: vec![],
            calls: vec![],
            also_agree: vec![],
            order: Order::DeclareWar {
                against: team,
                breach: false,
            },
            effective_turn: turn,
            cost: 0,
            blocked_reason: None,
            upkeep: 0,
            betrayal: false,
            betrayed_teams: Vec::new(),
        });
    }
    let mut players = (*v.players).clone();
    players.iter_mut().find(|p| p.id == ENEMY).unwrap().faction = people;
    players.iter_mut().find(|p| p.id == OTHER).unwrap().faction = Faction::Celts;
    v.players = players.into();
    assert!(!v.at_war(ME, ENEMY) && !v.at_war(ME, OTHER));
    v
}

fn chosen(v: &PlayerView, gene: i32) -> Option<CityId> {
    let mut p = normal(v, gene);
    p.choose_rome_opening();
    p.campaigns.rome_opening_target
}

#[test]
fn the_first_victim_is_the_softest_rival_not_the_nearest() {
    // Egypt next door, the Celts farther off: the gene marches past Egypt.
    let v = two_rivals(Faction::Egypt, 19);
    assert_eq!(chosen(&v, 0), Some(CityId(5)));
    assert_eq!(chosen(&v, 1), Some(CityId(6)));
    // An ordinary neighbour that close is the victim.
    let v = two_rivals(Faction::Athens, 19);
    assert_eq!(chosen(&v, 1), Some(CityId(5)));
    // Walls under way and a second known city each cost the near rival its place.
    let mut building = two_rivals(Faction::Athens, 19);
    building
        .cities
        .iter_mut()
        .find(|c| c.id == CityId(5))
        .unwrap()
        .walls_building = true;
    assert_eq!(chosen(&building, 1), Some(CityId(6)));
}

#[test]
fn a_stubborn_people_alone_is_no_victim_before_turn_25() {
    let mut v = two_rivals(Faction::Sparta, 19);
    v.cities.retain(|c| c.id != CityId(6));
    assert_eq!(chosen(&v, 0), Some(CityId(5)));
    assert_eq!(chosen(&v, 1), None);
    v.turn = 25;
    assert_eq!(chosen(&v, 1), Some(CityId(5)));
}

#[test]
fn every_fit_unit_beside_the_open_city_hits_it_and_the_weak_one_holds() {
    let v = siege(200, &[100, 70, 15], true);
    let p = assault(&v, 1);
    assert!(hits(&p, 1) && hits(&p, 2), "{:?}", p.orders);
    assert!(!hits(&p, 3) && p.has_acted(UnitId(3)), "{:?}", p.orders);
    let off = assault(&v, 0);
    assert!(
        off.orders
            .iter()
            .all(|o| !matches!(o, Order::MoveUnit { .. })),
        "{:?}",
        off.orders
    );
}

#[test]
fn a_lone_hit_on_a_fallen_citys_garrison_waits_and_two_go_in() {
    let lone = siege(0, &[100], true);
    let p = assault(&lone, 1);
    assert!(!hits(&p, 1) && p.has_acted(UnitId(1)), "{:?}", p.orders);
    let pair = siege(0, &[100, 100], true);
    let p = assault(&pair, 1);
    assert!(hits(&p, 1) && hits(&p, 2), "{:?}", p.orders);
    // The rival's ally standing guard is the same garrison.
    let mut ally = lone.clone();
    ally.units
        .iter_mut()
        .find(|u| u.pos == RIVAL)
        .unwrap()
        .owner = OTHER;
    let p = assault(&ally, 1);
    assert!(!hits(&p, 1), "{:?}", p.orders);
    // An empty fallen city is entered at once.
    let empty = siege(0, &[100], false);
    let p = assault(&empty, 1);
    assert!(hits(&p, 1), "{:?}", p.orders);
}

#[test]
fn the_war_names_the_victim_and_the_opening_runs_until_it_is_gone() {
    let mut v = siege(200, &[100, 100, 100], true);
    let mut p = normal(&v, 1);
    p.choose_rome_opening();
    assert_eq!(p.campaigns.rome_victim, None, "named on the next review");
    let memory = p.campaigns.clone();
    v.turn = 45;
    let mut p = normal(&v, 1);
    p.campaigns = memory.clone();
    p.choose_rome_opening();
    assert_eq!(p.campaigns.rome_victim, Some(ENEMY));
    assert!(
        p.rome_opening_active(),
        "past turn 40 while the victim lives"
    );
    assert!(p.rome_finish_refuses_peace(v.team_of(ENEMY)));
    assert!(p.rome_finish_keeps(Some(ENEMY)) && !p.rome_finish_keeps(Some(OTHER)));
    assert_eq!(p.rome_opening_melee_goal(), 5);
    let memory = p.campaigns.clone();
    // The gene off keeps the turn-40 end and makes no such promises.
    let mut off = normal(&v, 0);
    off.campaigns = memory.clone();
    assert!(!off.rome_opening_active() && !off.rome_finish_refuses_peace(v.team_of(ENEMY)));
    // The victim eliminated: the opening is over and Peace logic is the ordinary one.
    let mut players = (*v.players).clone();
    players.iter_mut().find(|p| p.id == ENEMY).unwrap().alive = false;
    v.players = players.into();
    v.turn = 38;
    let mut p = normal(&v, 1);
    p.campaigns = memory;
    p.choose_rome_opening();
    assert_eq!(p.campaigns.rome_opening_target, None);
    assert!(!p.rome_opening_active() && !p.rome_finish_refuses_peace(v.team_of(ENEMY)));
}

fn walled_victim_after_capture() -> PlayerView {
    let mut v = siege(200, &[100, 100, 100, 100], false);
    v.turn = 40;
    let mut captured = v
        .cities
        .iter()
        .find(|city| city.owner == ME)
        .unwrap()
        .clone();
    captured.id = CityId(9);
    captured.pos = Hex::new(14, 8);
    captured.occupation_lock = Some(ENEMY);
    v.cities.push(captured);
    v.cities
        .iter_mut()
        .find(|city| city.owner == ENEMY)
        .unwrap()
        .walls = true;
    v
}

#[test]
fn walled_peace_requires_a_capture_and_observed_walls() {
    let mut v = walled_victim_after_capture();
    let mut p = normal(&v, 1);
    p.campaigns.rome_victim = Some(ENEMY);
    let enemy_team = v.team_of(ENEMY);
    assert!(p.rome_walled_peace(enemy_team));
    assert!(!p.rome_finish_refuses_peace(enemy_team));
    assert_eq!(p.wants_peace_why(enemy_team), (true, "Roman victim walled"));
    assert_eq!(p.peace_diagnosis(enemy_team).score, Some(0));
    assert_eq!(p.peace_diagnosis(enemy_team).veto, None);

    v.cities
        .iter_mut()
        .find(|city| city.owner == ENEMY)
        .unwrap()
        .walls = false;
    let mut open = normal(&v, 1);
    open.campaigns.rome_victim = Some(ENEMY);
    assert!(!open.rome_walled_peace(enemy_team));
    v.cities
        .iter_mut()
        .find(|city| city.id == CityId(9))
        .unwrap()
        .occupation_lock = None;
    v.cities
        .iter_mut()
        .find(|city| city.owner == ENEMY)
        .unwrap()
        .walls = true;
    let mut no_capture = normal(&v, 1);
    no_capture.campaigns.rome_victim = Some(ENEMY);
    assert!(!no_capture.rome_walled_peace(enemy_team));
}

#[test]
fn only_walled_peace_opens_the_second_war_early() {
    let v = walled_victim_after_capture();
    let mut p = normal(&v, 1);
    p.campaigns.rome_victim = Some(ENEMY);
    assert!(!p.rome_second_on());
    p.choose_rome_second_war();
    assert!(p.campaigns.rome_walled_peace_window);
    assert!(p.rome_second_on());
}

#[test]
fn normal_rome_walled_no_siege_peace_escapes_zero_capture_walled_war() {
    let mut v = walled_victim_after_capture();
    v.cities
        .iter_mut()
        .find(|city| city.id == CityId(9))
        .unwrap()
        .occupation_lock = None;
    let enemy_team = v.team_of(ENEMY);
    let mut p = normal(&v, 1);
    p.campaigns.rome_victim = Some(ENEMY);
    assert!(p.rome_walled_no_siege_peace(enemy_team));
    assert!(!p.rome_finish_refuses_peace(enemy_team));
    // A walled city about to fall (hp <= 60) keeps the war going.
    v.cities
        .iter_mut()
        .find(|city| city.owner == ENEMY)
        .unwrap()
        .hp = 50;
    let mut near_fall = normal(&v, 1);
    near_fall.campaigns.rome_victim = Some(ENEMY);
    assert!(!near_fall.rome_walled_no_siege_peace(enemy_team));
}

#[test]
fn normal_rome_releases_wounded_veteran_from_opening_hold() {
    use crate::fixture::off;
    use legatum_core::diplomacy::{Relation, RelationState};
    let mut v = ViewBuilder::new(20, 14)
        .faction(Faction::Rome)
        .city(1, ME, off(3, 6), 3)
        .city(5, ENEMY, off(9, 6), 3)
        .unit(1, ME, UnitKind::Spearman, off(8, 6))
        .unit(2, ME, UnitKind::Spearman, off(8, 7))
        .build();
    v.turn = 25;
    v.diplomacy.legacy = false;
    let enemy_team = v.team_of(ENEMY);
    v.diplomacy.relations.push(Relation {
        a: TeamId(0),
        b: enemy_team,
        state: RelationState::War,
        effective_turn: 20,
        guarantee_until: 0,
        version: 1,
        security: None,
        war_id: None,
        declarers: Vec::new(),
    });
    v.units
        .iter_mut()
        .find(|u| u.id == UnitId(1))
        .unwrap()
        .level = 1;
    v.units.iter_mut().find(|u| u.id == UnitId(1)).unwrap().hp = 45;
    v.units.iter_mut().find(|u| u.id == UnitId(2)).unwrap().hp = 45;
    let mut p = normal(&v, 1);
    p.campaigns.rome_opening_target = Some(CityId(5));
    p.campaigns.rome_victim = Some(ENEMY);
    let vet = v.units.iter().find(|u| u.id == UnitId(1)).unwrap();
    let recruit = v.units.iter().find(|u| u.id == UnitId(2)).unwrap();
    assert!(
        !p.rome_finish_holds(vet),
        "wounded level-1+ Roman veteran (<60 HP) retreats to heal and found"
    );
    assert!(
        p.rome_finish_holds(recruit),
        "wounded level-0 recruit at 45 HP still holds beside the open city"
    );
}

#[test]
fn normal_rome_chains_opening_after_eliminating_first_victim() {
    use crate::fixture::off;
    use legatum_core::diplomacy::{DiplomaticAction, Relation, RelationState};
    let mut v = ViewBuilder::new(20, 14)
        .faction(Faction::Rome)
        .city(1, ME, off(3, 6), 3)
        .city(5, ENEMY, off(9, 6), 3)
        .unit(1, ME, UnitKind::Spearman, off(5, 6))
        .unit(2, ME, UnitKind::Spearman, off(6, 6))
        .unit(3, ME, UnitKind::Spearman, off(7, 6))
        .build();
    v.turn = 45;
    v.diplomacy.legacy = false;
    v.cities
        .iter_mut()
        .find(|c| c.id == CityId(5))
        .unwrap()
        .is_capital = true;
    let enemy_team = v.team_of(ENEMY);
    v.diplomacy.relations.push(Relation {
        a: TeamId(0),
        b: enemy_team,
        state: RelationState::Peace,
        effective_turn: 1,
        guarantee_until: 0,
        version: 1,
        security: None,
        war_id: None,
        declarers: Vec::new(),
    });
    v.diplomacy.actions.push(DiplomaticAction {
        order: Order::DeclareWar {
            against: enemy_team,
            breach: false,
        },
        effective_turn: 45,
        cost: 0,
        upkeep: 0,
        betrayal: false,
        betrayed_teams: Vec::new(),
        also_agree: Vec::new(),
        new_wars: Vec::new(),
        calls: Vec::new(),
        blocked_reason: None,
    });
    let mut p = normal(&v, 1);
    p.decisions.rome_opening_finish = 1;
    p.campaigns.rome_victim = Some(PlayerId(99));
    assert_eq!(p.rome_opening_last_turn(), 50);
    p.choose_rome_opening();
    assert_eq!(
        p.campaigns.rome_opening_target,
        Some(CityId(5)),
        "Normal Rome must select a reachable unwalled second capital after eliminating its first victim"
    );
}

#[test]
fn a_ranged_guard_hardens_a_city_whoever_owns_it() {
    let score = |guard: Option<PlayerId>| {
        let mut v = siege(200, &[100], guard.is_some());
        if let Some(owner) = guard {
            let u = v.units.iter_mut().find(|u| u.pos == RIVAL).unwrap();
            (u.owner, u.kind, u.ranged) = (owner, UnitKind::Archer, 16);
        }
        let city = v.cities.iter().find(|c| c.pos == RIVAL).unwrap();
        normal(&v, 1).rome_finish_score(city, 5)
    };
    assert_eq!(score(Some(ENEMY)), score(None) + 8);
    assert_eq!(score(Some(OTHER)), score(Some(ENEMY)));
}
