//! Genes `hollow_read` (`threat.rs::runaway_signs`, `plan.rs::hollow_leader`) and
//! `persist_hollow` (`plan.rs::persists_against`): a rich empire with empty cities is read as a
//! runaway at a VP tie, from public numbers only (8.9.15 Swiss review rec 2).
use crate::fixture::{ENEMY, ME, ViewBuilder, off};
use crate::opponents::OpponentAssessments;
use crate::threat::{HOLLOW_ENTER, TOP_THREAT, hollow_bonus, hollowness, runaway_signs};
use legatum_core::diplomacy::{Relation, RelationState};
use legatum_core::view::TeamStanding;
use legatum_core::{AiDifficulty, PlayerId, PlayerView, TeamId};

const THIRD: PlayerId = PlayerId(3);

fn peace(a: u8, b: u8) -> Relation {
    Relation {
        a: TeamId(a),
        b: TeamId(b),
        state: RelationState::Peace,
        effective_turn: 0,
        guarantee_until: 0,
        version: 1,
        security: None,
        war_id: None,
        declarers: Vec::new(),
    }
}

/// Every team at 3 of 10 VP. The enemy holds eight cities and a Power lead with an army worth 30
/// (one unit); we and the third empire hold three cities each with armies worth 300.
fn hollow_view(enemy_army: i32) -> PlayerView {
    let mut b = ViewBuilder::new(40, 20)
        .city(1, ME, off(4, 8), 3)
        .city(2, ME, off(4, 12), 3)
        .city(3, ME, off(6, 4), 3)
        .city(20, THIRD, off(34, 4), 3)
        .city(21, THIRD, off(34, 10), 3)
        .city(22, THIRD, off(34, 16), 3);
    for i in 0..8u32 {
        b = b.city(
            10 + i,
            ENEMY,
            off(14 + 2 * (i as i32 % 4), 4 + 4 * (i as i32 / 4)),
            4,
        );
    }
    let mut v = b.build();
    v.turn = 137;
    v.diplomacy.legacy = false;
    v.diplomacy.relations = vec![peace(0, 2), peace(0, 3), peace(2, 3)];
    for p in &mut v.players {
        p.cities = v.cities.iter().filter(|c| c.owner == p.id).count() as u32;
    }
    v.players[ENEMY.0 as usize].lead_percent = 64;
    crate::fixture::set_armies(
        &mut v,
        &[
            (ME, 300),
            (PlayerId(1), 0),
            (ENEMY, enemy_army),
            (THIRD, 300),
        ],
    );
    v.standings = [(0u8, ME), (2, ENEMY), (3, THIRD)]
        .map(|(team, member)| TeamStanding {
            team: TeamId(team),
            members: vec![member],
            vp: 3,
            target: 10,
            victory_hold: None,
            fought: true,
        })
        .to_vec()
        .into();
    v
}

#[test]
fn a_rich_empty_empire_reads_hollow_at_a_vp_tie() {
    let v = hollow_view(30);
    let enemy = v.team_of(ENEMY);
    assert!(hollowness(&v, enemy) >= 90, "{}", hollowness(&v, enemy));
    assert!(hollow_bonus(&v, enemy) >= 20, "{}", hollow_bonus(&v, enemy));
    // Without the gene a VP tie reads nothing; with it the Power lead and the hollowness count.
    assert_eq!(runaway_signs(&v, enemy, 0), 0);
    assert!(runaway_signs(&v, enemy, HOLLOW_ENTER) >= 40);
    // An army in line with everyone else's is not hollow, whatever its riches.
    let armed = hollow_view(800);
    assert_eq!(hollowness(&armed, enemy), 0);
    assert_eq!(runaway_signs(&armed, enemy, HOLLOW_ENTER), 0);
    // Empty but poor (no goal, no lead, no era ahead, no bounty in sight): no read.
    let mut poor = hollow_view(30);
    poor.players[ENEMY.0 as usize].lead_percent = 0;
    assert_eq!(hollow_bonus(&poor, enemy), 0);
    // Two VP behind the race leader is not "near the top".
    let mut behind = hollow_view(30);
    behind.standings[0].vp = 5;
    assert_eq!(runaway_signs(&behind, enemy, HOLLOW_ENTER), 0);
}

#[test]
fn the_hollow_leader_becomes_the_top_threat() {
    let v = hollow_view(30);
    let mut model = OpponentAssessments::default();
    model.update(&v);
    let score = model.threats.get(ENEMY).unwrap().score;
    assert!(score >= TOP_THREAT, "hollow leader: {score}");
    assert_eq!(model.threats.top().map(|t| t.rival), Some(ENEMY));

    let armed = hollow_view(900);
    let mut armed_model = OpponentAssessments::default();
    armed_model.update(&armed);
    let armed_score = armed_model.threats.get(ENEMY).unwrap().score;
    assert!(armed_score < TOP_THREAT, "armed rival: {armed_score}");
    assert_eq!(armed_model.threats.top().map(|t| t.rival), None);
}

#[test]
fn the_hollow_leader_is_containable_and_wars_on_it_persist() {
    let v = hollow_view(30);
    let enemy = v.team_of(ENEMY);
    let mut p = crate::fixture::planner(&v, 7);
    p.difficulty = AiDifficulty::Normal;
    assert_eq!(p.contain_leader(), Some(enemy));
    // Persistence follows the read only with `persist_hollow`.
    let third = v.team_of(THIRD);
    p.decisions.persist_hollow = 0;
    assert!(p.persists_against(enemy) && p.persists_against(third));
    p.decisions.persist_hollow = 1;
    assert!(p.persists_against(enemy));
    assert!(!p.persists_against(third));
}

#[test]
fn one_bought_defender_does_not_end_the_hollow_read() {
    let mut model = OpponentAssessments::default();
    let mut v = hollow_view(30);
    let enemy = v.team_of(ENEMY);
    model.update(&v);
    assert!(model.threats.hollow_teams.contains_key(&enemy));
    // A few bought defenders: 35 hollow, under the entry floor but above the keep floor.
    v = hollow_view(520);
    v.turn += 1;
    assert_eq!(hollow_bonus(&v, enemy), 0, "a fresh read would not see it");
    model.update(&v);
    assert!(model.threats.hollow_teams.contains_key(&enemy));
    assert!(model.threats.get(ENEMY).unwrap().race > 0);
    // A real garrison ends it.
    v = hollow_view(720);
    v.turn += 2;
    model.update(&v);
    assert!(!model.threats.hollow_teams.contains_key(&enemy));
}
