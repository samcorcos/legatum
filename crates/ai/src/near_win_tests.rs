//! What an empire does about Peace and War while a rival is one VP from winning or on a Hold:
//! weary Peace, open offers, side wars, coalition partners and the War on the holder (#3937).
use crate::Knobs;
use crate::fixture::planner as fixture_planner;
use crate::plan::{Plan, PlanKind, RIVAL_HOLD_SIDE_WAR_PENALTY};
use crate::scripted::Planner;
use legatum_core::diplomacy::pact::PactView;
use legatum_core::diplomacy::{PeaceProposal, RelationState, TreatyKind, pair};
use legatum_core::game::{blank_game, spawn_unit};
use legatum_core::limited_wars::{WarToll, draft_offer};
use legatum_core::rules::battle::capture_city;
use legatum_core::rules::cities::found_city;
use legatum_core::state::{GameSetup, GameState, Map};
use legatum_core::view::VictoryHold;
use legatum_core::*;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const C: PlayerId = PlayerId(2);
const US: TeamId = TeamId(0);
const ENEMY: TeamId = TeamId(1);
const THIRD: TeamId = TeamId(2);
const FOURTH: TeamId = TeamId(3);
const TARGET: u32 = 10;

fn at(x: i32, y: i32) -> Hex {
    Hex::from_offset(x, y)
}

fn city(s: &mut GameState, owner: PlayerId, x: i32, y: i32) -> CityId {
    let settler = spawn_unit(s, owner, UnitKind::Settler, at(x, y));
    let id = found_city(s, settler, &mut Vec::new()).unwrap();
    s.cities.get_mut(&id).unwrap().population = 5;
    id
}

/// Four empires that have met. We (A) are tired of a War with B, in which no city was taken and
/// none is in danger. C and D are at Peace with everyone.
fn weary_war() -> GameState {
    let mut setup = GameSetup::all_ai(11);
    (setup.width, setup.height, setup.barbarians) = (36, 24, false);
    setup.rule_experiments.start_met = true;
    setup.deals = true;
    setup.players.truncate(4);
    let factions = [
        Faction::Rome,
        Faction::Germany,
        Faction::Athens,
        Faction::Sparta,
    ];
    for (p, f) in setup.players.iter_mut().zip(factions) {
        p.faction = f;
    }
    let mut s = blank_game(&setup, Map::new(36, 24, Terrain::Grassland));
    s.turn = 60;
    for (owner, x, y) in [
        (A, 6, 6),
        (A, 6, 12),
        (B, 14, 6),
        (B, 14, 11),
        (B, 14, 16),
        (C, 27, 11),
        (PlayerId(3), 31, 18),
    ] {
        city(&mut s, owner, x, y);
    }
    for p in &mut s.players {
        for i in 0..s.map.tiles.len() {
            p.explored.set(i);
        }
        p.gold = 300;
    }
    for x in 2..7 {
        spawn_unit(&mut s, A, UnitKind::Horseman, at(x, 9));
        spawn_unit(&mut s, B, UnitKind::Horseman, at(x + 14, 9));
    }
    let d = s.diplomacy.as_mut().unwrap();
    let r = (d.relations.iter_mut())
        .find(|r| r.between(US, ENEMY))
        .unwrap();
    r.state = RelationState::War;
    r.effective_turn = 40;
    r.declarers = vec![ENEMY];
    let teams = pair(US, ENEMY);
    d.limited.tolls.push(WarToll {
        a: teams.0,
        b: teams.1,
        since: 30,
        units_lost: [5, 0],
        cities_destroyed: [0; 2],
    });
    s
}

fn standing(v: &mut PlayerView, team: TeamId, vp: u32, hold: bool) {
    v.standings = (v.standings.iter().cloned())
        .map(|mut s| {
            s.target = TARGET;
            if s.team == team {
                s.vp = vp;
                s.victory_hold = hold.then_some(VictoryHold {
                    turns_held: 2,
                    turns_needed: 10,
                });
            }
            s
        })
        .collect::<Vec<_>>()
        .into();
}

fn view_at(s: &GameState, team: TeamId, vp: u32) -> PlayerView {
    let mut v = player_view(s, A);
    standing(&mut v, team, vp, false);
    v
}

/// Normal, with the seeded refusal of a runaway leader off, so that it can't hide the rule tested.
fn planner(v: &PlayerView) -> Planner<'_> {
    let mut p = fixture_planner(v, 7);
    p.difficulty = AiDifficulty::Normal;
    p.plan_routing = true;
    p.decisions.runaway_coalition = 0;
    p
}

fn follow(p: &mut Planner<'_>, kind: PlanKind) {
    let turn = p.view().turn;
    p.campaigns.plan.active = Some(Plan {
        kind,
        start_turn: turn - 5,
        review_turn: turn + 5,
        reserve: 0,
        value: 100,
        terms: Vec::new(),
        breach: false,
        misses: 0,
    });
}

/// B offers us Peace that moves no city, or leaves us the `keeps` we hold.
fn their_offer(s: &GameState, keeps: &[CityId]) -> (GameState, PeaceProposal) {
    draft_offer(s, B, US, keeps, None).expect("a legal offer")
}

/// B's soldiers stand beside a town of ours that has lost most of its health.
fn about_to_fall(s: &mut GameState) {
    let town = (s.cities.values()).find(|c| c.pos == at(6, 12)).unwrap().id;
    s.cities.get_mut(&town).unwrap().hp = 40;
    for h in [at(7, 12), at(6, 13), at(7, 13)] {
        spawn_unit(s, B, UnitKind::Horseman, h);
    }
}

// Tests 1 and 2.
#[test]
fn weariness_alone_signs_no_peace_with_a_rival_one_vp_from_winning() {
    let (s, offer) = their_offer(&weary_war(), &[]);
    let answer = |vp| planner(&view_at(&s, ENEMY, vp)).settlement_answer(&offer, ENEMY);
    assert_eq!(answer(TARGET - 2), Some(true), "tired: it signs");
    assert_eq!(answer(TARGET - 1), None, "the ordinary judgement decides");
    // And that judgement refuses, so the War goes on.
    let v = view_at(&s, ENEMY, TARGET - 1);
    let mut p = planner(&v);
    assert!(!p.settlement_vetoed(ENEMY), "no other rule refuses it");
    let (_, replies, _) = p.prepare_and_answer_incoming(None, None);
    assert!(
        replies.iter().any(
            |o| matches!(o, Order::RespondToProposal { proposal, accept: false, .. } if *proposal == offer.id)
        ),
        "{replies:?}"
    );
}

// Test 3.
#[test]
fn a_falling_city_still_signs_weary_peace_with_a_rival_one_vp_from_winning() {
    let mut s = weary_war();
    about_to_fall(&mut s);
    let (s, offer) = their_offer(&s, &[]);
    let v = view_at(&s, ENEMY, TARGET - 1);
    let p = planner(&v);
    assert!(p.team_collapsing());
    assert_eq!(p.settlement_answer(&offer, ENEMY), Some(true));
}

// Test 4.
#[test]
fn a_peace_that_settles_cities_is_judged_by_its_cities_at_any_score() {
    let mut s = weary_war();
    let town = (s.cities.values()).find(|c| c.pos == at(14, 6)).unwrap().id;
    s.fought.extend([US, ENEMY]);
    capture_city(&mut s, town, A, &mut Vec::new());
    let (s, offer) = their_offer(&s, &[town]);
    for vp in [TARGET - 2, TARGET - 1] {
        let v = view_at(&s, ENEMY, vp);
        let answer = planner(&v).settlement_answer(&offer, ENEMY);
        assert_eq!(answer, Some(true), "{vp} VP: we keep the town we took");
    }
}

// Test 5.
#[test]
fn weariness_alone_offers_no_peace_to_a_rival_one_vp_from_winning() {
    let s = weary_war();
    let offer = |vp| planner(&view_at(&s, ENEMY, vp)).settlement_offer(ENEMY);
    assert!(matches!(
        offer(TARGET - 2),
        Some(Order::ProposeSettlement { to: ENEMY, cities, impose: false, .. }) if cities.is_empty()
    ));
    assert_eq!(offer(TARGET - 1), None);
    let mut falling = weary_war();
    about_to_fall(&mut falling);
    let v = view_at(&falling, ENEMY, TARGET - 1);
    assert!(planner(&v).settlement_offer(ENEMY).is_some(), "a way out");
}

/// Last turn we offered B Peace and C open borders.
fn after_our_offers(mut s: GameState) -> GameState {
    let offer = |to, kind| Order::ProposeTreaty {
        to,
        kind,
        gold: 0,
        gold_per_turn: 0,
        food_per_turn: 0,
        resources: Vec::new(),
    };
    let ours = vec![
        offer(ENEMY, TreatyKind::Peace),
        offer(THIRD, TreatyKind::OpenBorders),
    ];
    s = resolve_turn(&s, &[(A, ours)].into()).0;
    assert_eq!(s.diplomacy.as_ref().unwrap().proposals.len(), 2);
    s
}

fn open_peace(s: &GameState) -> PeaceProposal {
    let open = &s.diplomacy.as_ref().unwrap().proposals;
    (open.iter())
        .find(|p| p.kind == TreatyKind::Peace)
        .unwrap()
        .clone()
}

fn withdrawals(p: &mut Planner<'_>) -> Vec<Order> {
    p.plan_diplomacy();
    let peace = |o: &Order| {
        matches!(
            o,
            Order::ProposeTreaty {
                to: ENEMY,
                kind: TreatyKind::Peace,
                ..
            }
        ) || matches!(o, Order::ProposeSettlement { to: ENEMY, .. })
    };
    let withdrawn: Vec<_> = (p.orders.iter())
        .filter(|o| matches!(o, Order::WithdrawProposal { .. }))
        .cloned()
        .collect();
    assert!(
        withdrawn.is_empty() || !p.orders.iter().any(peace),
        "no new offer on the turn the old one is taken back: {:?}",
        p.orders
    );
    withdrawn
}

// Test 6, and the cases where the offer stands.
#[test]
fn an_open_peace_offer_is_taken_back_when_its_recipient_starts_a_hold() {
    let s = after_our_offers(weary_war());
    let peace = open_peace(&s);
    let ours = Order::WithdrawProposal { proposal: peace.id };
    let mut v = player_view(&s, A);
    standing(&mut v, ENEMY, TARGET, true);
    // Exactly the Peace: the open borders offer to C stands.
    assert_eq!(withdrawals(&mut planner(&v)), vec![ours.clone()]);

    // An offer of another kind stands whoever is on a Hold.
    let mut v = player_view(&s, A);
    standing(&mut v, THIRD, TARGET, true);
    let trade = v.diplomacy.proposals.iter().find(|p| p.to == THIRD);
    assert!(!planner(&v).regrets_peace_offer(trade.unwrap()));

    // One VP from winning and no Hold: the ordinary judgement decides.
    let v = view_at(&s, ENEMY, TARGET - 1);
    assert!(!planner(&v).wants_peace(ENEMY));
    assert_eq!(withdrawals(&mut planner(&v)), vec![ours]);
    // Two VP short, it is none of this rule's business, whatever the judgement says.
    let v = view_at(&s, ENEMY, TARGET - 2);
    let mut p = planner(&v);
    follow(&mut p, PlanKind::Contain { against: ENEMY });
    p.decisions.peace_own_danger = 0;
    assert!(!p.wants_peace(ENEMY));
    assert_eq!(withdrawals(&mut p), vec![]);

    // On a teammate's offer, and on the terms of a Peace that settles cities below a Hold, we
    // take nothing back.
    let v = view_at(&s, ENEMY, TARGET - 1);
    let mut mates = peace.clone();
    mates.proposer = PlayerId(3);
    let mut settles = peace.clone();
    settles.settlement = {
        let mut s = weary_war();
        let town = (s.cities.values()).find(|c| c.pos == at(14, 6)).unwrap().id;
        capture_city(&mut s, town, A, &mut Vec::new());
        their_offer(&s, &[town]).1.settlement
    };
    let p = planner(&v);
    assert!(p.regrets_peace_offer(&peace));
    assert!(!p.regrets_peace_offer(&mates));
    assert!(!p.regrets_peace_offer(&settles));
    let mut v = v.clone();
    standing(&mut v, ENEMY, TARGET, true);
    assert!(planner(&v).regrets_peace_offer(&settles));
    assert!(!planner(&v).regrets_peace_offer(&mates));
}

#[test]
fn an_endangered_or_falling_empire_keeps_its_peace_offer_open() {
    // Endangered: B's army is at our door. It wants the Peace, and B's signature ends the War.
    let mut s = weary_war();
    for (x, y) in [
        (8, 5),
        (8, 6),
        (8, 7),
        (7, 8),
        (8, 8),
        (6, 8),
        (5, 8),
        (4, 7),
    ] {
        spawn_unit(&mut s, B, UnitKind::Horseman, at(x, y));
    }
    let s = after_our_offers(s);
    let v = view_at(&s, ENEMY, TARGET - 1);
    let mut p = planner(&v);
    assert!(!p.team_collapsing() && p.wants_peace(ENEMY));
    assert_eq!(withdrawals(&mut p), vec![]);

    // A city about to fall: even a Hold leaves the way out open.
    let mut s = after_our_offers(weary_war());
    about_to_fall(&mut s);
    let mut v = player_view(&s, A);
    standing(&mut v, ENEMY, TARGET, true);
    let mut p = planner(&v);
    assert!(p.team_collapsing());
    assert_eq!(withdrawals(&mut p), vec![]);
}

// Test 7: the core's order of resolution, with the orders the AI really sends.
#[test]
fn a_withdrawal_beats_the_signature_sent_on_the_same_turn() {
    let s = after_our_offers(weary_war());
    let proposal = open_peace(&s).id;
    let signs = vec![Order::RespondToProposal {
        proposal,
        accept: true,
        explanation: None,
    }];
    let war_after = |ours: Vec<Order>| {
        let orders = [(A, ours), (B, signs.clone())].into();
        let after = resolve_turn(&s, &orders).0;
        after.diplomacy.as_ref().unwrap().at_war(US, ENEMY)
    };
    assert!(!war_after(Vec::new()), "B's signature alone makes Peace");
    let mut v = player_view(&s, A);
    standing(&mut v, ENEMY, TARGET, true);
    let mut p = planner(&v);
    p.plan_diplomacy();
    assert!(war_after(p.orders.clone()));
}

/// Our army stands at a town of B's that it can take at once.
fn winning_strike() -> GameState {
    let mut s = weary_war();
    let town = (s.cities.values())
        .find(|c| c.pos == at(14, 11))
        .unwrap()
        .id;
    s.cities.get_mut(&town).unwrap().hp = 60;
    for h in at(14, 11).neighbors() {
        spawn_unit(&mut s, A, UnitKind::Horseman, h);
    }
    legatum_core::visibility::update_explored(&mut s);
    s
}

fn score(v: &PlayerView, kind: TreatyKind) -> Result<i32, crate::deals::TreatyVeto> {
    let mut p = planner(v);
    p.decisions.settle_for_runaway = 30;
    follow(&mut p, PlanKind::Contain { against: THIRD });
    assert!(p.strike_against(ENEMY).is_some());
    assert!(!p.endangered());
    let order = Order::ProposeTreaty {
        to: ENEMY,
        kind,
        gold: 0,
        gold_per_turn: 0,
        food_per_turn: 0,
        resources: Vec::new(),
    };
    let budget = crate::diplomacy::TreatyBudget::of(v);
    p.treaty_score_with_veto(ENEMY, kind, &order, &budget, None)
}

// Tests 8 and 9.
#[test]
fn a_winning_strike_makes_way_for_peace_only_while_a_third_empire_is_about_to_win() {
    let s = winning_strike();
    // C leads by far, but it is not about to win.
    let mut v = view_at(&s, THIRD, TARGET - 2);
    assert!(score(&v, TreatyKind::Peace).is_err());
    standing(&mut v, THIRD, TARGET - 1, false);
    assert!(score(&v, TreatyKind::Peace).is_ok(), "one VP from winning");
    standing(&mut v, THIRD, TARGET, true);
    assert!(score(&v, TreatyKind::Peace).is_ok(), "on a Hold");
    assert!(score(&v, TreatyKind::Alliance).is_err(), "Peace only");
    // The holder's ally gets no ceasefire: it frees nothing against the holder.
    for r in &mut v.diplomacy.relations {
        if r.between(ENEMY, THIRD) {
            r.state = RelationState::Alliance;
        }
    }
    assert!(score(&v, TreatyKind::Peace).is_err());
}

fn pact(members: &[TeamId]) -> PactView {
    PactView {
        betrayal_through: None,
        target: FOURTH,
        members: members.to_vec(),
        launched: None,
        strength: 100,
        target_strength: 100,
        launch_percent: 100,
        conquest: None,
        join_blocked: None,
        neighbour: false,
        parts: Vec::new(),
    }
}

// Test 10.
#[test]
fn a_new_war_on_a_fellow_coalition_member_has_a_price() {
    let s = weary_war();
    let price = Some(("fellow coalition member", -RIVAL_HOLD_SIDE_WAR_PENALTY));
    let penalty = |v: &PlayerView, team| planner(v).imminent_victory_side_war_penalty(team);
    let mut v = view_at(&s, FOURTH, 6);
    assert_eq!(penalty(&v, THIRD), None, "no pact");
    v.diplomacy.pact = Some(pact(&[US]));
    assert_eq!(penalty(&v, THIRD), None, "C has not pledged");
    v.diplomacy.pact = Some(pact(&[ENEMY, THIRD]));
    assert_eq!(penalty(&v, THIRD), None, "we have not pledged");
    v.diplomacy.pact = Some(pact(&[US, ENEMY, THIRD]));
    assert_eq!(penalty(&v, THIRD), price);
    assert_eq!(penalty(&v, ENEMY), None, "a War under way");
    // A price among the others, no ban.
    let mut terms = Vec::new();
    planner(&v).new_war_terms(THIRD, 900, &mut terms);
    let ours = (terms.iter()).filter(|(label, _)| label == "fellow coalition member");
    assert_eq!(
        ours.map(|(_, x)| *x).collect::<Vec<_>>(),
        [-RIVAL_HOLD_SIDE_WAR_PENALTY]
    );
    // One that is itself on a Hold is everyone's target.
    let mut holds = v.clone();
    standing(&mut holds, THIRD, TARGET, true);
    assert_eq!(penalty(&holds, THIRD), None);
    // One that masses at our city may be fought.
    let mut s = s;
    for h in [at(7, 6), at(7, 7), at(6, 7)] {
        spawn_unit(&mut s, C, UnitKind::Horseman, h);
    }
    let mut near = view_at(&s, FOURTH, 6);
    near.diplomacy.pact = Some(pact(&[US, ENEMY, THIRD]));
    assert!(planner(&near).defensive_war_necessity(THIRD));
    assert_eq!(penalty(&near, THIRD), None);
}

/// We (A) are at Peace with a holder B whose capital is six hexes from our army, and with C, whose
/// lone town stands on our other side. D fights the holder at its gates.
fn holder_in_reach(blocked: bool) -> PlayerView {
    let mut setup = GameSetup::all_ai(715);
    (setup.width, setup.height, setup.barbarians) = (30, 16, false);
    setup.rule_experiments.start_met = true;
    setup.players.truncate(4);
    let factions = [
        Faction::Mongols,
        Faction::Athens,
        Faction::Celts,
        Faction::Rome,
    ];
    for (p, f) in setup.players.iter_mut().zip(factions) {
        p.faction = f;
    }
    let mut s = blank_game(&setup, Map::new(30, 16, Terrain::Grassland));
    s.turn = 80;
    let d = PlayerId(3);
    for (owner, x, y) in [(A, 8, 7), (A, 8, 3), (B, 16, 7), (C, 3, 12), (d, 26, 7)] {
        city(&mut s, owner, x, y);
    }
    for (x, y) in [(9, 6), (9, 7), (9, 8), (8, 9), (8, 8), (7, 9)] {
        spawn_unit(&mut s, A, UnitKind::Pikeman, at(x, y));
    }
    for (x, y) in [(18, 6), (18, 7), (18, 8), (19, 6), (19, 7), (19, 8)] {
        spawn_unit(&mut s, d, UnitKind::Pikeman, at(x, y));
    }
    // More defenders than our whole army, and Gold for more.
    for (x, y) in [
        (16, 6),
        (16, 8),
        (15, 6),
        (15, 7),
        (15, 8),
        (17, 6),
        (17, 7),
        (17, 8),
        (14, 7),
    ] {
        spawn_unit(&mut s, B, UnitKind::Pikeman, at(x, y));
    }
    if blocked {
        for y in 0..16 {
            s.map.get_mut(at(12, y)).unwrap().terrain = Terrain::Mountains;
        }
    }
    for (p, gold) in s.players.iter_mut().zip([600, 2000, 50, 300]) {
        p.gold = gold;
        for i in 0..s.map.tiles.len() {
            p.explored.set(i);
        }
    }
    s.fought.extend([US, ENEMY, FOURTH]);
    let relations = &mut s.diplomacy.as_mut().unwrap().relations;
    let r = relations.iter_mut().find(|r| r.between(ENEMY, FOURTH));
    r.unwrap().state = RelationState::War;
    legatum_core::visibility::update_explored(&mut s);
    let mut v = player_view(&s, A);
    standing(&mut v, ENEMY, TARGET, true);
    v
}

fn mongols(v: &PlayerView, contain_share: i32) -> Planner<'_> {
    let faction = Faction::Mongols;
    let mut p = Planner::new(v, Knobs::for_faction(faction), faction, 7);
    p.difficulty = AiDifficulty::Normal;
    p.plan_routing = true;
    p.decisions.contain_share = contain_share;
    p
}

// Tests 11 and 12.
#[test]
fn a_reachable_holder_is_worth_fighting_beside_others_and_an_unreachable_one_is_not() {
    for blocked in [false, true] {
        let v = holder_in_reach(blocked);
        let probe = mongols(&v, 250);
        assert!(
            !probe.reachable_war_force_by(ENEMY, 8),
            "alone we don't beat its defence"
        );
        assert_eq!(probe.reachable_war_target(ENEMY), !blocked);
        let candidates = probe.plan_candidates();
        let best = |f: &dyn Fn(&PlanKind) -> bool| {
            (candidates.iter().filter(|c| f(&c.kind)).map(|c| c.value)).max()
        };
        let contain = best(&|k| *k == PlanKind::Contain { against: ENEMY });
        let campaign =
            best(&|k| matches!(k, PlanKind::Campaign { against, .. } if *against == THIRD));
        assert!(contain.is_some_and(|x| x > 0), "{candidates:#?}");
        assert!(campaign.is_some(), "{candidates:#?}");
        let mut p = mongols(&v, 250);
        p.choose_plan();
        let target = p.campaigns.plan.active.unwrap().kind.war_target();
        assert_eq!(target, Some(if blocked { THIRD } else { ENEMY }));
    }
}

// Test 11: the holder comes first even when a side war scores higher.
#[test]
fn a_reachable_holder_comes_before_a_side_war_that_scores_higher() {
    let mut v = holder_in_reach(false);
    for c in &mut v.cities {
        if c.owner == C {
            (c.population, c.hp) = (25, 40);
        } else if c.owner == B {
            c.population = 1;
        }
    }
    v.standings = (v.standings.iter().cloned())
        .map(|mut s| {
            if let Some(hold) = &mut s.victory_hold {
                hold.turns_held = 0;
            }
            s
        })
        .collect::<Vec<_>>()
        .into();
    let candidates = mongols(&v, 0).plan_candidates();
    let value = |f: &dyn Fn(&PlanKind) -> bool| {
        (candidates.iter().filter(|c| f(&c.kind)).map(|c| c.value)).max()
    };
    let side = value(&|k| matches!(k, PlanKind::Campaign { against: THIRD, .. }));
    let holder = value(&|k| *k == PlanKind::Contain { against: ENEMY });
    assert!(side > holder && holder > Some(0), "{candidates:#?}");
    let mut p = mongols(&v, 0);
    p.choose_plan();
    let chosen = p.campaigns.plan.active.unwrap().kind;
    assert_eq!(chosen, PlanKind::Contain { against: ENEMY });
}

// Test 13.
#[test]
fn a_war_on_a_holder_needs_no_funded_siege_of_our_own() {
    let v = holder_in_reach(false);
    let mut before = v.clone();
    standing(&mut before, ENEMY, TARGET - 1, false);
    for (faction, commit) in [(Faction::India, 2), (Faction::Sparta, 0)] {
        let contains = |v: &PlayerView| {
            let mut p = Planner::new(v, Knobs::for_faction(faction), faction, 7);
            p.difficulty = AiDifficulty::Normal;
            p.plan_routing = true;
            p.decisions.leader_commit = commit;
            let min = p.decisions.contain_min_odds;
            assert!(!p.campaign_against(ENEMY).is_ok_and(|o| o.odds >= min));
            (p.plan_candidates().iter()).any(|c| c.kind == PlanKind::Contain { against: ENEMY })
        };
        assert!(contains(&v), "{faction:?}: a holder");
        assert!(
            !contains(&before),
            "{faction:?}: no Hold, so prove the siege"
        );
    }
}

/// Whether `asker`'s offer of each Gold amount is signed when it is on the table, and whether the
/// quote for it said so. `hide` changes what the asker can't see. A Peace offer gets a few points
/// of grace on its first turns, so that a quoted price still holds when it arrives: the rows compare
/// an older offer, and the new one must be signed at every price quoted the turn before.
fn replies_and_quotes(
    s: &GameState,
    asker: PlayerId,
    kind: TreatyKind,
    golds: &[i32],
    scores: &dyn Fn(&mut PlayerView),
    hide: &dyn Fn(&mut PlayerView),
    plan: &PlanKind,
) -> Vec<(i32, bool, bool)> {
    use crate::deals::DealSuggestion;
    use legatum_core::diplomacy::ResourceTerm;
    use legatum_core::industry::SupplyKind;
    let from = s.team_of(asker);
    let iron = ResourceTerm {
        resource: SupplyKind::Iron,
        amount: 10,
    };
    let resources = if kind == TreatyKind::Trade {
        vec![iron]
    } else {
        Vec::new()
    };
    let see = |s: &GameState| {
        let mut v = player_view(s, A);
        scores(&mut v);
        hide(&mut v);
        // Gold for a treaty needs a road we can see.
        v.diplomacy.commercial_partners = vec![C];
        v
    };
    let mind = |p: &mut Planner<'_>| {
        p.decisions.settle_for_runaway = 30;
        follow(p, plan.clone());
    };
    let quote = |v: &PlayerView| {
        let mut p = planner(v);
        mind(&mut p);
        match p.suggest_deal_gold_with_resources(from, kind, 0, &resources, 999, 999) {
            DealSuggestion::Accepted { gold, .. } => Some(gold),
            _ => None,
        }
    };
    let early = quote(&see(s));
    // The goods of a Trade are put on the offer in the view: C can't see our city, so it could not
    // send them itself.
    let trade = kind == TreatyKind::Trade;
    let sent = Order::ProposeTreaty {
        to: US,
        kind: if trade { TreatyKind::OpenBorders } else { kind },
        gold: 0,
        gold_per_turn: 0,
        food_per_turn: 0,
        resources: Vec::new(),
    };
    assert_eq!(validate_orders(s, asker, std::slice::from_ref(&sent)), []);
    let mut table = see(&resolve_turn(s, &[(asker, vec![sent])].into()).0);
    let open = &mut table.diplomacy.proposals[0];
    (open.kind, open.resources) = (kind, resources.clone());
    let quoted = {
        let mut v = table.clone();
        v.diplomacy.proposals.clear();
        quote(&v)
    };
    let id = table.diplomacy.proposals[0].id;
    let mut signs = |gold: i32, age: u32| {
        let open = &mut table.diplomacy.proposals[0];
        open.gold = gold;
        open.created_turn = s.turn + 1 - age;
        let mut p = planner(&table);
        mind(&mut p);
        let (_, replies, _) = p.prepare_and_answer_incoming(None, None);
        replies.iter().any(
            |o| matches!(o, Order::RespondToProposal { proposal, accept: true, .. } if *proposal == id),
        )
    };
    let mut rows = Vec::new();
    for &gold in golds {
        if early.is_some_and(|least| gold >= least) {
            assert!(
                signs(gold, 1),
                "{kind:?}: quoted {early:?}, {gold} Gold refused"
            );
        }
        rows.push((
            gold,
            signs(gold, 2),
            quoted.is_some_and(|least| gold >= least),
        ));
    }
    rows
}

// Test 15: the live reply is the quoted one at every price, and what the asker can't see decides
// neither of the new conditions.
#[test]
fn replies_match_quotes_and_hidden_facts_switch_no_new_rule() {
    let every: Vec<i32> = (-999..=999).collect();
    let some = [-999, -300, -100, -20, -1, 0, 1, 20, 100, 300, 999];
    let mut s = weary_war();
    let mut strike = winning_strike();
    for s in [&mut s, &mut strike] {
        for p in &mut s.players {
            p.gold = 1500;
            p.techs.insert(TechId::IronWorking);
            p.stock = [(legatum_core::industry::SupplyKind::Iron, 60)].into();
        }
    }
    let near = |v: &mut PlayerView| standing(v, ENEMY, TARGET - 1, false);
    let third_holds = |v: &mut PlayerView| standing(v, THIRD, TARGET, true);
    let nothing = |_: &mut PlayerView| {};
    let moved = |v: &mut PlayerView| {
        for u in v.units.iter_mut().filter(|u| u.owner == A) {
            u.pos = at(u.pos.to_offset().0.min(3), 20);
        }
    };
    let wearier = |v: &mut PlayerView| {
        for w in &mut v.diplomacy.limited.as_mut().unwrap().wars {
            w.mine.total += 60;
        }
    };
    let unexplored = |v: &mut PlayerView| {
        for t in v.tiles.iter_mut().rev().take(36 * 3) {
            t.explored = false;
        }
    };
    let war_plan = PlanKind::Contain { against: ENEMY };
    let other_plan = PlanKind::Contain { against: THIRD };
    type Change<'a> = &'a dyn Fn(&mut PlayerView);
    let hidden: [(Change<'_>, &PlanKind); 6] = [
        (&nothing, &war_plan),
        (&nothing, &other_plan),
        (&nothing, &PlanKind::Economy),
        (&moved, &war_plan),
        (&wearier, &war_plan),
        (&unexplored, &war_plan),
    ];
    let cases: [(&GameState, PlayerId, TreatyKind, Change<'_>); 6] = [
        (&s, B, TreatyKind::Peace, &near),
        (&strike, B, TreatyKind::Peace, &third_holds),
        (&s, C, TreatyKind::Alliance, &near),
        (&s, C, TreatyKind::Trade, &near),
        (&s, C, TreatyKind::OpenBorders, &near),
        (&s, C, TreatyKind::OpenBorders, &third_holds),
    ];
    let mut signed = 0;
    for (i, (s, asker, kind, scores)) in cases.iter().enumerate() {
        for (j, (hide, plan)) in hidden.iter().enumerate() {
            let golds: &[i32] = if j == 0 { &every } else { &some };
            for (gold, live, quoted) in
                replies_and_quotes(s, *asker, *kind, golds, *scores, *hide, plan)
            {
                assert_eq!(live, quoted, "case {i}, {kind:?}, hidden {j}, {gold} Gold");
                signed += u32::from(live);
            }
        }
    }
    assert!(signed > 0, "some offers are signed");

    // The rules themselves: only the public score and Hold switch them.
    let (sent, offer) = their_offer(&s, &[]);
    for (hide, plan) in hidden {
        for vp in [TARGET - 2, TARGET - 1] {
            let mut v = view_at(&sent, ENEMY, vp);
            hide(&mut v);
            let mut p = planner(&v);
            follow(&mut p, plan.clone());
            let shortcut = p.settlement_answer(&offer, ENEMY);
            assert_eq!(shortcut, (vp < TARGET - 1).then_some(true));
        }
        for (vp, hold) in [(TARGET - 2, false), (TARGET - 1, false), (TARGET, true)] {
            let mut v = player_view(&s, A);
            standing(&mut v, THIRD, vp, hold);
            hide(&mut v);
            let mut p = planner(&v);
            p.decisions.settle_for_runaway = 30;
            follow(&mut p, plan.clone());
            assert_eq!(p.side_war_can_end(ENEMY), vp >= TARGET - 1);
        }
    }
}

/// B's soldiers beside our failing town (6, 12), and three Knights of ours `hexes` from it, where
/// B can't see them.
fn hidden_garrison(mut s: GameState, hexes: i32) -> GameState {
    about_to_fall(&mut s);
    let town = at(6, 12);
    let seen = player_view(&s, B);
    let spots: Vec<Hex> = (town.within_iter(hexes))
        .filter(|h| h.distance(town) == hexes)
        .filter(|h| seen.tile(*h).is_some_and(|t| !t.visible))
        .filter(|h| s.units.values().all(|u| u.pos != *h))
        .take(3)
        .collect();
    assert_eq!(spots.len(), 3, "{hexes} hexes away, out of B's sight");
    for h in spots {
        spawn_unit(&mut s, A, UnitKind::Knight, h);
    }
    s
}

// B sees the same board whether our defenders stand beside the failing town or not. So it gets the
// same answer and the same price at every amount of Gold.
#[test]
fn an_answer_about_peace_does_not_tell_where_our_defenders_stand() {
    let every: Vec<i32> = (-999..=999).collect();
    let some = [-999, -300, -100, -20, -1, 0, 1, 20, 100, 300, 999];
    let mut rich = weary_war();
    for p in &mut rich.players {
        p.gold = 1500;
    }
    let (near, far) = (hidden_garrison(rich.clone(), 2), hidden_garrison(rich, 3));
    let next = |s: &GameState| resolve_turn(s, &[].into()).0;
    assert_eq!(player_view(&near, B), player_view(&far, B));
    assert_eq!(player_view(&next(&near), B), player_view(&next(&far), B));
    // Our own judgement does turn on them: they save the town only from close by.
    let falls = |s: &GameState| planner(&player_view(s, A)).team_collapsing();
    assert!(!falls(&near) && !falls(&next(&near)));
    assert!(falls(&far) && falls(&next(&far)));

    let nothing = |_: &mut PlayerView| {};
    for vp in [TARGET - 2, TARGET - 1] {
        let scores = |v: &mut PlayerView| standing(v, ENEMY, vp, false);
        for (plan, golds) in [
            (PlanKind::Contain { against: ENEMY }, &every[..]),
            (PlanKind::Contain { against: THIRD }, &some[..]),
            (PlanKind::Economy, &some[..]),
        ] {
            let ask =
                |s| replies_and_quotes(s, B, TreatyKind::Peace, golds, &scores, &nothing, &plan);
            let (guarded, open) = (ask(&near), ask(&far));
            for (a, b) in guarded.iter().zip(&open) {
                assert_eq!(a, b, "{vp} VP, {plan:?}: (Gold, reply, quote)");
            }
            assert!(guarded.iter().any(|(gold, live, _)| *gold == 0 && *live));
        }
        let shortcut = |s: &GameState| {
            let (s, offer) = their_offer(s, &[]);
            planner(&view_at(&s, ENEMY, vp)).settlement_answer(&offer, ENEMY)
        };
        assert_eq!((shortcut(&near), shortcut(&far)), (Some(true), Some(true)));
    }
}
