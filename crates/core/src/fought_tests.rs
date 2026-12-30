//! A team that never fought a rival cannot win (Victory principle 7, #4191).

use super::*;
use crate::rules::resolve_turn;
use crate::rules::test_support::{city, game, goto, hex, no_orders, unit, walled_city};

const A: TeamId = TeamId(0);
const B: TeamId = TeamId(1);
const C: TeamId = TeamId(2);

/// One empire per entry, each with its original capital, far enough apart that nobody meets.
fn seats(teams: &[u8]) -> (GameState, Vec<CityId>) {
    let mut s = game(teams);
    let at = [(1, 1), (10, 1), (1, 8), (10, 8)];
    let ids = (0..teams.len())
        .map(|i| city(&mut s, i as u8, hex(at[i].0, at[i].1), 3))
        .collect();
    (s, ids)
}

/// Judge the game as it stands: who won, once it is over.
fn judge(s: &mut GameState) -> (bool, Option<TeamId>, String) {
    let mut events = Vec::new();
    check_victory(s, &mut events);
    let reason = events
        .into_iter()
        .find_map(|e| match e {
            Event::GameWon { reason, .. } | Event::GameDrawn { reason } => Some(reason),
            _ => None,
        })
        .unwrap_or_default();
    (s.finished, s.winner, reason)
}

fn own(s: &mut GameState, city: CityId, by: u8) {
    s.cities.get_mut(&city).unwrap().owner = PlayerId(by);
}

/// Give `p` `n` missions kept for good, so its VP needs no war.
fn score(s: &mut GameState, p: u8, n: u32) {
    crate::missions::fixture::score(s, PlayerId(p), n);
}

#[test]
fn an_attack_counts_for_both_sides_and_a_defender_needs_no_kill() {
    let (mut s, _) = seats(&[0, 1, 2]);
    let a = unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    let b = unit(&mut s, 1, UnitKind::Spearman, hex(6, 5));
    assert!(s.fought.is_empty());
    goto(&mut s, a, hex(6, 5));
    let (next, _) = resolve_turn(&s, &no_orders());
    assert!(next.units.contains_key(&b), "nobody died");
    assert_eq!(next.fought, [A, B].into());
    assert!(!has_fought(&next, C));
}

#[test]
fn a_city_that_only_shoots_has_fought() {
    let (mut s, _) = seats(&[0, 1]);
    walled_city(&mut s, 1, hex(6, 5), 3);
    unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    let (next, events) = resolve_turn(&s, &no_orders());
    assert!(events.iter().any(|e| matches!(
        e,
        Event::Battle {
            attacker: crate::events::Attacker::City { .. },
            ..
        }
    )));
    assert_eq!(next.fought, [A, B].into());
}

#[test]
fn barbarians_do_not_count() {
    let (mut s, _) = seats(&[0, 1]);
    let a = unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    crate::game::spawn_unit(&mut s, PlayerId::BARBARIAN, UnitKind::Spearman, hex(6, 5));
    goto(&mut s, a, hex(6, 5));
    let (next, events) = resolve_turn(&s, &no_orders());
    assert!(events.iter().any(|e| matches!(e, Event::Battle { .. })));
    assert!(next.fought.is_empty());
}

#[test]
fn a_city_that_changes_hands_without_a_battle_does_not_count() {
    let (mut s, ids) = seats(&[0, 1, 2]);
    own(&mut s, ids[1], 0);
    let (next, _) = resolve_turn(&s, &no_orders());
    assert!(next.fought.is_empty());
}

#[test]
fn rivals_swapping_capitals_do_not_win_it_for_a_team_that_stayed_home() {
    let (mut s, ids) = seats(&[0, 1, 2]);
    s.fought = [A, B].into();
    own(&mut s, ids[0], 1);
    own(&mut s, ids[1], 0);
    assert!(!judge(&mut s).0, "the only holder never fought");
    // Its first fight, on a later turn, lets the same ending through.
    s.fought.insert(C);
    assert_eq!(judge(&mut s).1, Some(C));
}

#[test]
fn a_peaceful_rival_still_holding_its_capital_counts_as_a_holder() {
    let (mut s, ids) = seats(&[0, 1, 2]);
    s.fought = [A, B].into();
    own(&mut s, ids[1], 0);
    assert!(!judge(&mut s).0, "team 2 still holds its own capital");
}

#[test]
fn the_other_endings_are_still_checked_when_the_last_holder_never_fought() {
    let (mut s, ids) = seats(&[0, 1, 2]);
    s.fought = [A, B].into();
    own(&mut s, ids[0], 1);
    own(&mut s, ids[1], 0);
    score(&mut s, 0, 2);
    s.turn = s.setup.turn_limit.unwrap();
    let (over, winner, _) = judge(&mut s);
    assert!(over);
    assert_eq!(winner, Some(A));
}

#[test]
fn the_turn_limit_ranks_only_teams_that_fought() {
    let (mut s, _) = seats(&[0, 1, 2]);
    score(&mut s, 2, 5);
    score(&mut s, 0, 2);
    s.turn = s.setup.turn_limit.unwrap();
    s.fought = [A, B].into();
    let mut nobody = s.clone();
    let mut all = s.clone();
    let mut tied = s.clone();
    let (_, winner, reason) = judge(&mut s);
    assert_eq!(winner, Some(A));
    assert!(
        reason.ends_with("has the most VP (2) at the turn limit among teams that fought a rival"),
        "{reason}"
    );
    all.fought.insert(C);
    let (_, winner, reason) = judge(&mut all);
    assert_eq!(winner, Some(C));
    assert!(reason.ends_with("at the turn limit"), "{reason}");
    nobody.fought.clear();
    let (over, winner, reason) = judge(&mut nobody);
    assert_eq!((over, winner), (true, None));
    assert_eq!(
        reason,
        "no surviving team had fought a rival by the turn limit"
    );
    // A tie between teams that fought is still a draw, whatever the third has.
    score(&mut tied, 1, 2);
    let (_, winner, reason) = judge(&mut tied);
    assert_eq!(winner, None);
    assert_eq!(
        reason,
        "Draw at the turn limit: tied on 2 VP among teams that fought a rival"
    );
}

#[test]
fn the_last_team_left_draws_if_it_never_fought() {
    let (mut s, _) = seats(&[0, 1, 2]);
    // Teams 1 and 2 destroyed each other.
    s.fought = [B, C].into();
    s.player_mut(PlayerId(1)).alive = false;
    s.player_mut(PlayerId(2)).alive = false;
    let mut fought = s.clone();
    let (over, winner, reason) = judge(&mut s);
    assert_eq!((over, winner), (true, None));
    assert_eq!(reason, "the last team standing never fought a rival");
    fought.fought.insert(A);
    assert_eq!(judge(&mut fought).1, Some(A));
}

#[test]
fn one_members_fight_counts_for_the_team_and_outlives_the_member() {
    let (mut s, _) = seats(&[0, 0, 1]);
    let mate = unit(&mut s, 1, UnitKind::Spearman, hex(5, 5));
    unit(&mut s, 2, UnitKind::Spearman, hex(6, 5));
    goto(&mut s, mate, hex(6, 5));
    let (mut next, _) = resolve_turn(&s, &no_orders());
    assert!(has_fought(&next, A));
    next.player_mut(PlayerId(1)).alive = false;
    next.player_mut(PlayerId(2)).alive = false;
    assert_eq!(judge(&mut next).1, Some(A));
}

#[test]
fn the_vp_countdown_starts_only_after_the_first_fight() {
    let (mut s, ids) = seats(&[0, 1, 2]);
    // Peaceful missions, and a walk into a capital another empire has shot down to 0 HP.
    s.setup.rule_experiments.vp_target = Some(7);
    score(&mut s, 0, 6);
    s.cities.get_mut(&ids[1]).unwrap().hp = 0;
    let taker = unit(&mut s, 0, UnitKind::Spearman, hex(9, 1));
    goto(&mut s, taker, hex(10, 1));
    let (next, _) = resolve_turn(&s, &no_orders());
    assert_eq!(next.cities[&ids[1]].owner, PlayerId(0));
    assert_eq!(vp_total(&next, PlayerId(0)), 6, "only occupied");
    assert!(next.fought.is_empty());
    assert!(next.vp_holds.is_empty());
    // A Peace makes the capital its own.
    let mut s = next;
    s.cities.get_mut(&ids[1]).unwrap().occupied_from = None;
    let (next, events) = resolve_turn(&s, &no_orders());
    assert_eq!(vp_total(&next, PlayerId(0)), 7);
    assert!(next.fought.is_empty());
    assert!(next.vp_holds.is_empty());
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::VictoryHoldStarted { .. }))
    );
    // The turn it first fights is the first turn held.
    let mut s = next;
    let a = unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    unit(&mut s, 2, UnitKind::Spearman, hex(6, 5));
    goto(&mut s, a, hex(6, 5));
    let (next, _) = resolve_turn(&s, &no_orders());
    assert_eq!(next.vp_holds.get(&A), Some(&1));
}

#[test]
fn a_game_with_one_team_ends_in_a_draw() {
    let (mut s, _) = seats(&[0, 0]);
    assert!(!judge(&mut s).0);
    let mut dead = s.clone();
    dead.players.iter_mut().for_each(|p| p.alive = false);
    assert_eq!(
        judge(&mut dead),
        (true, None, "No empire survived".to_string())
    );
    s.turn = s.setup.turn_limit.unwrap();
    let (over, winner, _) = judge(&mut s);
    assert_eq!((over, winner), (true, None));
}

#[test]
fn every_seat_sees_who_has_fought_and_nothing_of_a_hidden_battle() {
    let (mut s, _) = seats(&[0, 1, 2]);
    let a = unit(&mut s, 0, UnitKind::Spearman, hex(5, 1));
    unit(&mut s, 1, UnitKind::Spearman, hex(6, 1));
    goto(&mut s, a, hex(6, 1));
    let (next, events) = resolve_turn(&s, &no_orders());
    let see = |s: &GameState, p: u8| crate::view::player_view(s, PlayerId(p));
    let marks = |p: u8| -> Vec<bool> { see(&next, p).standings.iter().map(|t| t.fought).collect() };
    assert_eq!(marks(2), [true, true, false]);
    assert_eq!(marks(0), marks(2));
    let seen = crate::event_visibility::visible_events(&events, &see(&s, 2), &see(&next, 2));
    let seen = format!("{seen:?}");
    assert!(!seen.contains("Battle"), "{seen}");
}
