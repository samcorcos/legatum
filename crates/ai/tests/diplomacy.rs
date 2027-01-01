mod common;

use common::{
    assert_valid, at as h, flat_game, found_cities, found_city_at, propose_treaty, relation_mut,
    resolve_player, set_armies, set_relation, sparta_three_empire_game, with_legacy_sparta,
};
use legatum_ai::{Brain, DecisionParams, Knobs, ScriptedBrain};
use legatum_core::diplomacy::{ProposalId, RelationState, TreatyKind};
use legatum_core::{game::spawn_unit, *};

const DECLARE_WAR_1: Order = Order::DeclareWar {
    against: TeamId(1),
    breach: false,
};

fn situation() -> GameState {
    // Authored before cities fired back; city strike has its own tests in core.
    // Treaty scoring is tested apart from first contact (core tests the contact rule).
    let mut s = sparta_three_empire_game(false, h(24, 15));
    spawn_unit(&mut s, PlayerId(0), UnitKind::Scout, h(9, 6));
    visibility::update_explored(&mut s);
    s
}
/// The situation's army stands two turns from the rival's empty last city, which an
/// opportunistic strike (`opportunity.rs`) rightly takes. Tests of the campaign score and of
/// treaty answers move it back out of strike reach (still within campaign range).
fn beyond_strike_reach(s: &mut GameState) {
    let spots = [h(1, 10), h(2, 10), h(1, 11), h(2, 11), h(3, 11)];
    let pikemen: Vec<UnitId> = s
        .units
        .values()
        .filter(|u| u.owner == PlayerId(0) && u.kind == UnitKind::Pikeman)
        .map(|u| u.id)
        .collect();
    for (id, pos) in pikemen.into_iter().zip(spots) {
        s.units.get_mut(&id).unwrap().pos = pos;
    }
    visibility::update_explored(s);
}
fn choices(view: &PlayerView) -> Vec<Order> {
    ScriptedBrain::new(Faction::Sparta, 99, PlayerId(0))
        .orders(view)
        .into_iter()
        .filter(diplomacy::is_diplomatic)
        .collect()
}

#[test]
fn campaign_ai_does_not_declare_during_a_saved_peace_truce() {
    let mut s = situation();
    s.turn = 204;
    let r = relation_mut(&mut s, 0, 1);
    r.state = RelationState::Peace;
    r.effective_turn = 202;
    r.guarantee_until = 202 + diplomacy::PEACE_TRUCE_TURNS;
    let view = player_view(&s, PlayerId(0));
    assert!(view.diplomacy.actions.iter().any(|a| {
        a.order == DECLARE_WAR_1
            && a.blocked_reason
                .as_deref()
                .is_some_and(|reason| reason.contains("through turn 211"))
    }));
    assert!(
        !choices(&view)
            .iter()
            .any(|o| matches!(o, Order::DeclareWar { against, .. } if *against == TeamId(1)))
    );
}

/// The pre-8.8.1 plain-Normal Sparta war policy: no forced
/// campaign or follow-up targets, so peace is judged on strength and danger alone.
fn legacy_choices(view: &PlayerView) -> Vec<Order> {
    with_legacy_sparta(ScriptedBrain::new(Faction::Sparta, 99, PlayerId(0)))
        .orders(view)
        .into_iter()
        .filter(diplomacy::is_diplomatic)
        .collect()
}

#[test]
fn identical_fogged_views_ignore_unseen_world_and_produce_identical_declarations() {
    let s = situation();
    let v = player_view(&s, PlayerId(0));
    assert!(!v.tile(h(24, 15)).unwrap().visible);
    let mut unseen = s.clone();
    unseen.player_mut(PlayerId(2)).science_stored = 777;
    let hidden_city = unseen.cities_of(PlayerId(2)).next().unwrap().id;
    unseen.cities.get_mut(&hidden_city).unwrap().hp = 1;
    unseen.map.get_mut(h(26, 18)).unwrap().terrain = Terrain::Mountains;
    let other = player_view(&unseen, PlayerId(0));
    assert_eq!(v, other);
    let expected = choices(&v);
    assert_eq!(expected, [DECLARE_WAR_1]);
    assert_eq!(expected, choices(&other));
    assert_eq!(expected, choices(&v.clone()));
    let all = ScriptedBrain::new(Faction::Sparta, 99, PlayerId(0)).orders(&v);
    assert_valid(&s, PlayerId(0), &all);
}

#[test]
fn surprise_war_archer_shoots_on_the_declaration_turn() {
    let mut s = situation();
    s.player_mut(PlayerId(0)).gold = 2_000;
    let archer = spawn_unit(&mut s, PlayerId(0), UnitKind::Archer, h(9, 7));
    visibility::update_explored(&mut s);
    let target = h(11, 6);
    let view = player_view(&s, PlayerId(0));
    let mut brain = ScriptedBrain::new(Faction::Sparta, 99, PlayerId(0));
    let orders = brain.orders(&view);
    assert!(orders.contains(&DECLARE_WAR_1), "{orders:?}");
    assert!(
        orders.contains(&Order::RangedAttack {
            unit: archer,
            target
        }),
        "{orders:?}"
    );
    assert_valid(&s, PlayerId(0), &orders);
    let hp = s.cities_of(PlayerId(1)).next().unwrap().hp;
    let (after, _) = resolve_player(&s, PlayerId(0), orders);
    assert!(after.cities_of(PlayerId(1)).next().unwrap().hp < hp);
}

#[test]
fn no_declaration_without_a_known_reachable_viable_campaign() {
    let mut s = situation();
    // Remove the forward scout and remembered foreign city; the public roster is insufficient.
    s.units
        .retain(|_, u| u.owner != PlayerId(0) || u.kind != UnitKind::Scout);
    s.player_mut(PlayerId(0)).explored = bitset::BitSet::new(s.map.len());
    s.player_mut(PlayerId(0)).tile_memory.fill(None);
    let v = player_view(&s, PlayerId(0));
    assert!(v.cities.iter().all(|c| c.owner == PlayerId(0)));
    assert!(choices(&v).is_empty());
}

#[test]
fn eliminated_opponent_does_not_block_a_new_offensive_war() {
    let mut s = situation();
    relation_mut(&mut s, 0, 2).state = RelationState::War;
    assert!(choices(&player_view(&s, PlayerId(0))).is_empty());

    s.player_mut(PlayerId(2)).alive = false;
    s.cities.retain(|_, c| c.owner != PlayerId(2));
    s.units.retain(|_, u| u.owner != PlayerId(2));
    assert_eq!(choices(&player_view(&s, PlayerId(0))), [DECLARE_WAR_1]);
}

#[test]
fn peace_acceptance_is_deterministic_from_public_strength_and_own_city_danger() {
    let s = situation();
    let (s, _) = resolve_player(
        &s,
        PlayerId(1),
        vec![Order::DeclareWar {
            against: TeamId(0),
            breach: false,
        }],
    );
    let (mut s, _) = resolve_player(
        &s,
        PlayerId(1),
        vec![propose_treaty(0, TreatyKind::Peace, 0)],
    );
    let own = s.cities_of(PlayerId(0)).next().unwrap().id;
    s.cities.get_mut(&own).unwrap().hp = 50;
    // A weak city is in danger when the force beside it outweighs what holds it: its low HP
    // alone, against one Pikeman and our three, is not.
    for at in [h(3, 6), h(3, 7), h(4, 6), h(4, 7)] {
        spawn_unit(&mut s, PlayerId(1), UnitKind::Pikeman, at);
    }
    s.turn += 1;
    let mut v = player_view(&s, PlayerId(0));
    set_armies(&mut v, &[(PlayerId(0), 100), (PlayerId(1), 100)]);
    let expected = vec![Order::RespondToProposal {
        proposal: ProposalId(1),
        accept: true,
        explanation: None,
    }];
    assert_eq!(legacy_choices(&v), expected);
    assert_eq!(legacy_choices(&v.clone()), expected);
    let (s, _) = resolve_player(&s, PlayerId(0), expected);
    assert!(!legacy_choices(&player_view(&s, PlayerId(0))).contains(&DECLARE_WAR_1));
}

fn war(s: &mut GameState, a: u8, b: u8, since: u32) {
    set_relation(s, a, b, RelationState::War, since);
}

fn set_economies(v: &mut PlayerView, values: &[(PlayerId, i32)]) {
    for p in v.players.iter_mut() {
        p.economy = values
            .iter()
            .find(|(id, _)| *id == p.id)
            .map_or(0, |(_, n)| *n);
    }
}

fn set_vp(v: &mut PlayerView, team: u8, vp: u32) {
    v.standings
        .iter_mut()
        .find(|s| s.team == TeamId(team))
        .unwrap()
        .vp = vp;
}

fn leader(v: &mut PlayerView, team: u8, vp: u32) {
    for standing in &mut v.standings {
        standing.vp = if standing.team == TeamId(team) { vp } else { 4 };
        standing.target = 10;
    }
}

fn declares(v: &PlayerView, team: u8) -> bool {
    choices(v).contains(&Order::DeclareWar {
        against: TeamId(team),
        breach: false,
    })
}

#[test]
fn nearby_land_or_coalition_value_can_justify_an_economic_war() {
    let mut s = situation();
    beyond_strike_reach(&mut s);
    s.player_mut(PlayerId(0)).faction = Faction::Switzerland;
    let mut v = player_view(&s, PlayerId(0));
    let test_brain = || {
        let mut brain = ScriptedBrain::with_knobs(
            Faction::Switzerland,
            99,
            PlayerId(0),
            Knobs::new(55, 40, 45, 80, 35),
        );
        brain.decisions = DecisionParams::default();
        brain
    };
    assert!(test_brain().orders(&v).contains(&DECLARE_WAR_1));
    leader(&mut v, 1, 8);
    let orders = test_brain().orders(&v);
    assert!(orders.contains(&DECLARE_WAR_1));
    assert_valid(&s, PlayerId(0), &orders);
    // Even with a declaration queued, this turn's movements use published Peace.
    assert!(orders.iter().all(|o| match o {
        Order::MoveUnit { to, .. } => v.passage_allowed(
            v.me,
            legatum_core::UnitKind::Spearman,
            v.tile(*to).and_then(|t| t.owner)
        ),
        Order::RangedAttack { .. } => false,
        _ => true,
    }));
    let (next, events) = resolve_player(&s, PlayerId(0), orders);
    assert!(next.at_war(PlayerId(0), PlayerId(1)));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::WarDeclared { .. }))
    );
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::Battle { .. } | Event::CityCaptured { .. }))
    );
}

#[test]
fn known_target_across_neutral_closed_borders_is_not_a_viable_war() {
    let mut v = player_view(&situation(), PlayerId(0));
    for row in 0..v.height {
        let i = v.index(h(8, row)).unwrap();
        v.tiles[i].owner = Some(PlayerId(2));
    }
    assert!(!declares(&v, 1));
}

#[test]
fn wounded_or_home_bound_armies_do_not_start_paper_campaigns() {
    let mut s = situation();
    beyond_strike_reach(&mut s);
    for u in s
        .units
        .values_mut()
        .filter(|u| u.owner == PlayerId(0) && u.kind != UnitKind::Scout)
    {
        // Sparta never rest-heal, so their march and recovery floor is 20 HP, not 60
        // (plain Normal plays the Sparta war policy since playtest 8.8.1).
        u.hp = 19;
    }
    assert!(!declares(&player_view(&s, PlayerId(0)), 1));
    let mut s = situation();
    beyond_strike_reach(&mut s);
    let keep = s
        .units
        .values()
        .find(|u| u.owner == PlayerId(0) && u.kind == UnitKind::Pikeman)
        .unwrap()
        .id;
    s.units
        .retain(|_, u| u.owner != PlayerId(0) || u.kind == UnitKind::Scout || u.id == keep);
    assert!(!declares(&player_view(&s, PlayerId(0)), 1));
}

#[test]
fn public_victory_threat_can_open_one_extra_front_but_unknown_leader_cannot() {
    let mut s = situation();
    s.turn = 50;
    war(&mut s, 0, 2, 1);
    let mut v = player_view(&s, PlayerId(0));
    assert!(!declares(&v, 1));
    leader(&mut v, 1, 8);
    assert!(declares(&v, 1));
    // The roster, army totals and VP cannot supply an unseen city's location.
    v.cities.retain(|c| c.owner != PlayerId(1));
    assert!(!declares(&v, 1));
}

#[test]
fn coalition_uses_team_progress_and_ignores_human_flag() {
    let mut s = situation();
    s.turn = 50;
    war(&mut s, 0, 2, 1);
    let mut v = player_view(&s, PlayerId(0));
    leader(&mut v, 1, 6);
    assert!(declares(&v, 1)); // 60%, a 20-point lead.
    set_vp(&mut v, 0, 5);
    assert!(!declares(&v, 1)); // Only a 10-point lead.
    leader(&mut v, 1, 8);
    v.standings
        .iter_mut()
        .find(|s| s.team == TeamId(1))
        .unwrap()
        .target = 17;
    assert!(!declares(&v, 1)); // 8/17 is not 80%.
    leader(&mut v, 1, 8);
    v.players
        .iter_mut()
        .find(|p| p.id == PlayerId(1))
        .unwrap()
        .is_human = true;
    assert!(declares(&v, 1));
}

#[test]
fn only_already_fighting_teams_supply_coalition_strength() {
    let mut s = situation();
    beyond_strike_reach(&mut s);
    s.turn = 50;
    war(&mut s, 0, 2, 1);
    let mut v = player_view(&s, PlayerId(0));
    leader(&mut v, 1, 8);
    set_armies(
        &mut v,
        &[(PlayerId(0), 100), (PlayerId(1), 250), (PlayerId(2), 200)],
    );
    assert!(!declares(&v, 1));
    v.diplomacy
        .relations
        .iter_mut()
        .find(|r| r.between(TeamId(1), TeamId(2)))
        .unwrap()
        .state = diplomacy::RelationState::War;
    assert!(declares(&v, 1));
}

#[test]
fn declarations_respect_guarantee_and_legal_actions_without_hidden_rebuilding_lock() {
    let mut s = situation();
    s.turn = 100;
    let r = relation_mut(&mut s, 0, 1);
    r.effective_turn = 100;
    r.guarantee_until = 103;
    assert!(!declares(&player_view(&s, PlayerId(0)), 1));
    s.turn = 103;
    assert!(declares(&player_view(&s, PlayerId(0)), 1));
    s.turn = 124;
    let mut v = player_view(&s, PlayerId(0));
    assert!(declares(&v, 1));
    v.diplomacy
        .actions
        .iter_mut()
        .filter(|a| matches!(a.order, Order::DeclareWar { .. }))
        .for_each(|a| a.blocked_reason = Some("protected".into()));
    assert!(!declares(&v, 1));
}

#[test]
fn peace_uses_eight_turn_age_ratio_gate_and_five_turn_kind_cooldown() {
    let mut s = situation();
    war(&mut s, 0, 2, 1);
    let view = |s: &GameState| {
        let mut v = player_view(s, PlayerId(0));
        set_armies(&mut v, &[(PlayerId(0), 100), (PlayerId(2), 100)]);
        v
    };
    let offer = propose_treaty(2, TreatyKind::Peace, 0);
    s.turn = 8;
    assert!(!choices(&view(&s)).contains(&offer));
    s.turn = 9;
    assert!(choices(&view(&s)).contains(&offer));
    s.diplomacy
        .as_mut()
        .unwrap()
        .peace_cooldowns
        .push(diplomacy::PeaceCooldown {
            from: TeamId(0),
            to: TeamId(2),
            retry_turn: 14,
            kind: TreatyKind::Peace,
        });
    assert!(!choices(&view(&s)).contains(&offer));
    s.turn = 14;
    assert!(choices(&view(&s)).contains(&offer));
}

#[test]
fn peace_ratio_is_assessed_separately_for_each_opponent() {
    let mut s = situation();
    s.turn = 50;
    war(&mut s, 0, 1, 1);
    war(&mut s, 0, 2, 1);
    let mut v = player_view(&s, PlayerId(0));
    set_armies(
        &mut v,
        &[(PlayerId(0), 100), (PlayerId(1), 50), (PlayerId(2), 100)],
    );
    assert_eq!(choices(&v), vec![propose_treaty(2, TreatyKind::Peace, 0)]);
}

#[test]
fn healthy_active_siege_does_not_sign_a_timed_truce() {
    let mut s = situation();
    s.turn = 100;
    war(&mut s, 0, 1, 1);
    let mut v = player_view(&s, PlayerId(0));
    let offer = propose_treaty(1, TreatyKind::Peace, 0);
    assert!(!choices(&v).contains(&offer)); // A dominant army does not qualify for the 130% peace gate.
    v.cities
        .iter_mut()
        .find(|c| c.owner == PlayerId(1))
        .unwrap()
        .hp = 150;
    assert!(!choices(&v).contains(&offer));
}

#[test]
fn viable_campaign_can_declare_without_a_guaranteed_title_flip() {
    let mut s = situation();
    found_cities(&mut s, &[(PlayerId(0), h(4, 12)), (PlayerId(0), h(13, 14))]);
    for pos in [h(5, 8), h(6, 8), h(7, 8), h(5, 9)] {
        spawn_unit(&mut s, PlayerId(0), UnitKind::Pikeman, pos);
    }
    let city = s.cities_of(PlayerId(1)).next().unwrap().id;
    s.cities.get_mut(&city).unwrap().population = 6;
    visibility::update_explored(&mut s);
    let mut v = player_view(&s, PlayerId(0));
    for standing in &mut v.standings {
        standing.vp = 0;
    }
    set_economies(
        &mut v,
        &[(PlayerId(0), 12), (PlayerId(1), 22), (PlayerId(2), 12)],
    );
    set_armies(
        &mut v,
        &[(PlayerId(0), 1000), (PlayerId(1), 100), (PlayerId(2), 100)],
    );
    let decisions = |v: &PlayerView| {
        ScriptedBrain::with_knobs(
            Faction::Sparta,
            99,
            PlayerId(0),
            Knobs::new(0, 80, 35, 40, 85),
        )
        .orders(v)
    };
    assert!(decisions(&v).contains(&DECLARE_WAR_1));
    set_economies(
        &mut v,
        &[(PlayerId(0), 12), (PlayerId(1), 22), (PlayerId(2), 18)],
    );
    assert!(
        decisions(&v)
            .iter()
            .any(|o| matches!(o, Order::DeclareWar { .. }))
    );
}

#[test]
fn one_declaration_per_turn_even_with_multiple_weak_neighbors() {
    let mut s = situation();
    let city = s.cities_of(PlayerId(2)).next().unwrap().id;
    s.cities.remove(&city);
    found_city_at(&mut s, PlayerId(2), h(8, 12));
    spawn_unit(&mut s, PlayerId(0), UnitKind::Scout, h(8, 10));
    visibility::update_explored(&mut s);
    let v = player_view(&s, PlayerId(0));
    assert_eq!(
        choices(&v)
            .iter()
            .filter(|o| matches!(o, Order::DeclareWar { .. }))
            .count(),
        1
    );
}

#[test]
fn coalition_extra_front_has_no_hidden_recent_declaration_cooldown() {
    let mut s = situation();
    s.turn = 50;
    war(&mut s, 0, 2, 49);
    relation_mut(&mut s, 0, 2).declarers = vec![TeamId(0)];
    let mut v = player_view(&s, PlayerId(0));
    leader(&mut v, 1, 8);
    assert!(declares(&v, 1));
    v.turn = 57;
    assert!(declares(&v, 1));
}

fn rich(s: &mut GameState) {
    for p in &mut s.players {
        p.gold = 500;
    }
}
/// The Sparta army's upkeep would otherwise trip the treasury gate, tested on its own.
fn solvent(v: &mut PlayerView) {
    v.economy.gold_per_turn.total = 5;
    v.economy.bankruptcy = None;
}
fn alliance_view() -> PlayerView {
    let mut s = situation();
    beyond_strike_reach(&mut s);
    s.turn = 30;
    rich(&mut s);
    let (s, _) = resolve_player(
        &s,
        PlayerId(1),
        vec![propose_treaty(0, TreatyKind::Alliance, 0)],
    );
    let mut v = player_view(&s, PlayerId(0));
    solvent(&mut v);
    // A distant proposer: no army to keep off us and no war to forego, so the score is the
    // shared interests against the Gold.
    v.cities
        .iter_mut()
        .find(|c| c.owner == PlayerId(1))
        .unwrap()
        .pos = h(27, 1);
    v
}
fn response(v: &PlayerView) -> Order {
    choices(v)
        .into_iter()
        .find(|o| matches!(o, Order::RespondToProposal { .. }))
        .unwrap()
}
fn accepts(v: &PlayerView) -> bool {
    matches!(response(v), Order::RespondToProposal { accept: true, .. })
}

fn alliance_reasons(v: &PlayerView) -> Vec<String> {
    let mut brain = ScriptedBrain::with_difficulty(Faction::Russia, 99, v.me, AiDifficulty::Normal);
    let order = brain
        .orders(v)
        .into_iter()
        .find(|o| matches!(o, Order::RespondToProposal { .. }))
        .unwrap();
    let Order::RespondToProposal {
        accept,
        explanation: Some(e),
        ..
    } = order
    else {
        panic!("missing alliance explanation")
    };
    let score = e.score.unwrap();
    let sum: i32 = e
        .reasons
        .iter()
        .filter_map(|r| r.rsplit_once(": "))
        .filter(|(_, value)| value.starts_with(['+', '-']))
        .map(|(_, value)| value.parse::<i32>().unwrap())
        .sum();
    assert_eq!(sum, score, "{e:?}");
    assert_eq!(accept, score >= 0);
    e.reasons
}

/// The number of cities every screen shows for the two sides of the offer: it sets the upkeep.
fn both_own(v: &mut PlayerView, cities: u32) {
    for p in v.players.iter_mut().take(2) {
        p.cities = cities;
    }
}

#[test]
fn two_city_alliance_explains_shared_vision() {
    let mut v = alliance_view();
    v.players[0].faction = Faction::Russia;
    let mut second = v.cities.iter().find(|c| c.owner == v.me).unwrap().clone();
    second.id = CityId(4);
    second.pos = h(4, 12);
    v.cities.push(second);
    both_own(&mut v, 2);
    let reasons = alliance_reasons(&v);
    assert!(reasons.iter().any(|r| r == "Shared vision: -10"));
    assert!(reasons.last().unwrap().starts_with("Final score -22;"));
}

#[test]
fn forced_alliance_refusal_is_not_a_deal_bonus() {
    let mut v = alliance_view();
    v.players[0].faction = Faction::Russia;
    v.diplomacy.deals = true;
    let city = v.cities.iter().find(|c| c.owner == v.me).unwrap().clone();
    // Both payment cases require a route. Keep the refusal about affordability.
    let proposer = v.diplomacy.proposals[0].proposer;
    v.diplomacy.commercial_partners.push(proposer);
    // Twenty cities each make the neutral offer worth -130, below the refusal score.
    for i in 1..20 {
        let mut extra = city.clone();
        extra.id = CityId(3 + i);
        extra.pos = h((i % 5) as i32 * 3, (i / 5) as i32 * 4);
        v.cities.push(extra);
    }
    both_own(&mut v, 20);
    let reasons = alliance_reasons(&v);
    assert!(
        reasons.last().unwrap().starts_with("Final score -130;"),
        "{reasons:?}"
    );
    v.diplomacy.proposals[0].gold = -10;
    let forced = alliance_reasons(&v);
    assert!(
        forced.iter().any(|r| r == "Deal terms force refusal: -100"),
        "{forced:?}"
    );
    // The same total can also be a genuine +30 payment.
    v.diplomacy.proposals[0].gold = 300;
    let paid = alliance_reasons(&v);
    assert!(paid.iter().any(|r| r == "Deal terms: +30"), "{paid:?}");
}

#[test]
fn nearby_alliance_explains_passage_and_discounted_security() {
    let mut v = alliance_view();
    v.players[0].faction = Faction::Russia;
    v.cities
        .iter_mut()
        .find(|c| c.owner == PlayerId(1))
        .unwrap()
        .pos = h(10, 6);
    v.players[1].army = v.players[0].army;
    let reasons = alliance_reasons(&v);
    assert!(
        reasons.iter().any(|r| r == "Military passage: -15"),
        "{reasons:?}"
    );
    assert!(
        reasons
            .iter()
            .any(|r| r == "Security after the exit discount: +10"),
        "{reasons:?}"
    );
}

#[test]
fn alliances_need_a_shared_enemy_or_coalition_and_price_upkeep() {
    let mut v = alliance_view();
    assert!(
        !accepts(&v),
        "no shared enemy, no coalition: the upkeep isn't worth it"
    );
    leader(&mut v, 2, 8);
    let expected = response(&v);
    assert!(
        matches!(&expected, Order::RespondToProposal { accept: true, explanation: Some(e), .. }
            if e.score.is_some_and(|s| s >= 0)
                && e.reasons.iter().any(|r| r.contains("same coalition target"))
                && e.reasons.iter().any(|r| r.contains("Gold/turn upkeep"))),
        "{expected:?}"
    );
    // Humans and AIs get the same score.
    v.players[1].is_human = true;
    assert_eq!(expected, response(&v));
    let mut ahead = v.clone();
    set_vp(&mut ahead, 1, 6);
    assert!(
        matches!(response(&ahead), Order::RespondToProposal { accept: false, explanation: Some(e), .. }
            if e.reasons.iter().any(|r| r.contains("60%")))
    );
    let mut betrayer = v.clone();
    betrayer.diplomacy.betrayals.push(diplomacy::Betrayal {
        by: TeamId(1),
        against: TeamId(0),
        turn: 25,
        until: 45,
    });
    assert!(!accepts(&betrayer));
    // The treasury must cover 20 turns of any deficit the upkeep leaves.
    let mut poor = v.clone();
    poor.economy.gold = 50;
    poor.economy.gold_per_turn.total = -1;
    assert!(accepts(&poor));
    poor.economy.gold_per_turn.total = -2;
    assert!(!accepts(&poor));
    poor.economy.gold_per_turn.total = 5;
    poor.economy.gold = 0;
    assert!(accepts(&poor));
}

fn allied(protected_until: u32, coalition_target: Option<TeamId>) -> GameState {
    let mut s = situation();
    s.turn = 30;
    rich(&mut s);
    let r = relation_mut(&mut s, 0, 1);
    r.state = RelationState::Alliance;
    r.security = Some(diplomacy::SecurityTreaty {
        id: 1,
        started_turn: 20,
        protected_until,
        coalition_target,
    });
    s
}
fn leaves(v: &PlayerView) -> bool {
    choices(v).iter().any(|o| {
        matches!(
            o,
            Order::BreakTreaty {
                with: TeamId(1),
                ..
            }
        )
    })
}

#[test]
fn emergency_betrayal_requires_ninety_percent_and_honest_exits_wait_for_the_window() {
    let emergency = Order::DeclareWar {
        against: TeamId(1),
        breach: true,
    };
    // Inside the protected window, leaving costs Gold: an ally near victory is not enough.
    let s = allied(40, None);
    let mut v = player_view(&s, PlayerId(0));
    leader(&mut v, 1, 8);
    assert!(!choices(&v).contains(&emergency));
    assert!(!leaves(&v));
    leader(&mut v, 1, 9);
    let os = choices(&v);
    assert!(os.contains(&emergency), "{os:?}");
    assert_valid(&s, PlayerId(0), &os);
    // After the window, leaving is free and honest.
    let s = allied(30, None);
    let mut v = player_view(&s, PlayerId(0));
    leader(&mut v, 1, 8);
    assert!(leaves(&v));
    assert!(!choices(&v).contains(&emergency));
}

#[test]
fn coalition_ai_offers_alliances_and_leaves_when_the_target_falls_or_the_ally_leads() {
    let mut v = alliance_view();
    leader(&mut v, 2, 8);
    v.diplomacy.proposals.clear();
    v.diplomacy.actions.retain(|a| {
        matches!(
            a.order,
            Order::ProposeTreaty {
                to: TeamId(1),
                kind: TreatyKind::Alliance,
                ..
            }
        )
    });
    for a in &mut v.diplomacy.actions {
        a.blocked_reason = None;
    }
    assert!(choices(&v).iter().any(|o| matches!(
        o,
        Order::ProposeTreaty {
            kind: TreatyKind::Alliance,
            to: TeamId(1),
            ..
        }
    )));
    let s = allied(25, Some(TeamId(2)));
    let v = player_view(&s, PlayerId(0));
    assert!(leaves(&v), "the coalition target is not ahead");
    let mut eliminated = v.clone();
    eliminated
        .players
        .iter_mut()
        .filter(|p| p.team == TeamId(2))
        .for_each(|p| p.alive = false);
    set_vp(&mut eliminated, 2, 9);
    assert!(
        leaves(&eliminated),
        "An eliminated leader's permanent VP must not preserve yesterday's coalition"
    );
    let mut ally_leads = v.clone();
    set_vp(&mut ally_leads, 1, 8);
    assert!(leaves(&ally_leads));
    assert!(
        !choices(&ally_leads)
            .iter()
            .any(|o| matches!(o, Order::DeclareWar { breach: true, .. }))
    );
}

#[test]
fn an_alliance_that_joins_a_war_on_the_visible_leader_needs_a_reachable_target() {
    let mut s = situation();
    s.turn = 30;
    rich(&mut s);
    // Team 2 is at war with team 1 and offers team 0 an Alliance: signing joins that war.
    let war = relation_mut(&mut s, 2, 1);
    war.state = RelationState::War;
    war.war_id = Some(1);
    war.declarers = vec![TeamId(1)];
    let (s, _) = resolve_player(
        &s,
        PlayerId(2),
        vec![propose_treaty(0, TreatyKind::Alliance, 0)],
    );
    let mut v = player_view(&s, PlayerId(0));
    set_vp(&mut v, 1, 8);
    let action = v
        .diplomacy
        .actions
        .iter()
        .find(|a| matches!(a.order, Order::RespondToProposal { accept: true, .. }))
        .unwrap();
    assert_eq!(
        action.new_wars,
        [diplomacy::NewWar {
            team: TeamId(0),
            enemy: TeamId(1)
        }],
        "the offer says which war it joins"
    );
    assert!(accepts(&v));
    let mut hidden = v.clone();
    hidden.cities.retain(|c| c.owner != PlayerId(1));
    assert!(!accepts(&hidden));
    assert_eq!(response(&v), response(&v.clone()));
    let mut outmatched = v.clone();
    set_armies(&mut outmatched, &[(PlayerId(1), 10000)]);
    assert!(!accepts(&outmatched));
    let s = resolve_player(&s, PlayerId(0), vec![response(&v)]).0;
    assert!(s.teams_at_war(TeamId(0), TeamId(1)));
    assert!(s.allied(PlayerId(0), PlayerId(2)));
    assert!(
        !choices(&player_view(&s, PlayerId(0)))
            .iter()
            .any(|o| matches!(
                o,
                Order::ProposeTreaty {
                    to: TeamId(1),
                    kind: TreatyKind::Peace,
                    ..
                }
            ))
    );
}

#[test]
fn an_alliance_into_a_war_nobody_wants_is_refused() {
    let mut s = situation();
    s.turn = 30;
    rich(&mut s);
    // Team 2 fights team 1, which is no leader: joining is a cost with nothing to show for it.
    let war = relation_mut(&mut s, 2, 1);
    war.state = RelationState::War;
    war.war_id = Some(1);
    war.declarers = vec![TeamId(2)];
    let (s, _) = resolve_player(
        &s,
        PlayerId(2),
        vec![propose_treaty(0, TreatyKind::Alliance, 0)],
    );
    let mut v = player_view(&s, PlayerId(0));
    for standing in &mut v.standings {
        standing.vp = 2;
    }
    assert!(!accepts(&v));
}

#[test]
fn an_alliance_offer_to_a_peaceful_empire_says_it_would_join_our_war() {
    let mut s = situation();
    beyond_strike_reach(&mut s);
    s.turn = 30;
    rich(&mut s);
    // Team 0 fights team 1; team 2 is at peace with everyone and strong.
    let war = relation_mut(&mut s, 0, 1);
    war.state = RelationState::War;
    war.war_id = Some(1);
    war.declarers = vec![TeamId(1)];
    let v = player_view(&s, PlayerId(0));
    let offer = propose_treaty(2, TreatyKind::Alliance, 0);
    let action = v
        .diplomacy
        .actions
        .iter()
        .find(|a| a.order == offer)
        .unwrap();
    assert_eq!(
        action.new_wars,
        [diplomacy::NewWar {
            team: TeamId(2),
            enemy: TeamId(1)
        }],
        "the ally would join our war"
    );
}

#[test]
fn joined_coalition_wars_offer_peace_after_the_old_target_falls_behind() {
    let mut s = situation();
    beyond_strike_reach(&mut s);
    s.turn = 30;
    let r = relation_mut(&mut s, 0, 1);
    r.state = RelationState::War;
    r.war_id = Some(42);
    r.effective_turn = 20;
    // Team 2, our ally, fought team 1 first and brought us into the same war.
    r.declarers = vec![TeamId(2)];
    let rel = relation_mut(&mut s, 0, 2);
    rel.state = RelationState::Alliance;
    rel.security = Some(diplomacy::SecurityTreaty {
        id: 1,
        started_turn: 19,
        protected_until: 29,
        coalition_target: Some(TeamId(1)),
    });
    let rel = relation_mut(&mut s, 1, 2);
    rel.state = RelationState::War;
    rel.war_id = Some(42);
    rel.declarers = vec![TeamId(2)];
    rel.effective_turn = 18;
    let mut v = player_view(&s, PlayerId(0));
    for standing in &mut v.standings {
        standing.vp = if standing.team == TeamId(2) { 8 } else { 3 };
    }
    let peace = |v: &PlayerView| {
        choices(v).iter().any(|o| {
            matches!(
                o,
                Order::ProposeTreaty {
                    to: TeamId(1),
                    kind: TreatyKind::Peace,
                    ..
                }
            )
        })
    };
    assert!(
        peace(&v),
        "A coalition intervention must allow the old leader to recover"
    );
    let mut still_leading = v.clone();
    set_vp(&mut still_leading, 1, 9);
    assert!(!peace(&still_leading));
    // A war of its own, not the ally's, is not disengaged from on that ground.
    for r in &mut v.diplomacy.relations {
        if r.between(TeamId(0), TeamId(1)) {
            r.war_id = Some(41);
            r.declarers = vec![TeamId(0)];
        }
    }
    assert!(!peace(&v), "Only a war an ally brought us into is let go");
}

#[test]
fn normal_answers_both_calls_from_one_ally() {
    let mut s = flat_game(
        44,
        24,
        18,
        Terrain::Grassland,
        &[
            Faction::India,
            Faction::Switzerland,
            Faction::India,
            Faction::Byzantium,
        ],
    );
    found_cities(
        &mut s,
        &[
            (PlayerId(0), h(4, 6)),
            (PlayerId(1), h(10, 6)),
            (PlayerId(2), h(16, 6)),
            (PlayerId(3), h(16, 12)),
        ],
    );
    visibility::update_explored(&mut s);
    let teams = s.teams();
    s.diplomacy.as_mut().unwrap().meet_all(&teams);
    let (s, _) = resolve_player(
        &s,
        PlayerId(2),
        vec![propose_treaty(0, TreatyKind::Alliance, 0)],
    );
    let id = s.diplomacy.as_ref().unwrap().proposals[0].id;
    let accept = Order::RespondToProposal {
        proposal: id,
        accept: true,
        explanation: None,
    };
    let (s, _) = resolve_player(&s, PlayerId(0), vec![accept]);
    let wars = [1, 3].map(|target| Order::DeclareWar {
        against: TeamId(target),
        breach: false,
    });
    let (s, _) = resolve_player(&s, PlayerId(2), wars.to_vec());
    let view = player_view(&s, PlayerId(0));
    assert_eq!(view.diplomacy.calls.len(), 2);
    let mut normal =
        ScriptedBrain::with_difficulty(Faction::India, 44, PlayerId(0), AiDifficulty::Normal);
    let orders = normal.orders(&view);
    assert_valid(&s, PlayerId(0), &orders);
    for call in &view.diplomacy.calls {
        assert!(
            orders.iter().any(|o| matches!(
                o,
                Order::RespondToProposal { proposal, .. } if *proposal == call.id
            )),
            "Normal missed {call:?}: {orders:?}"
        );
    }
}

/// Fixture for `ally_deterrence` (#3937 1a): three empires on a flat map at turn 60.
/// Player 0 (Switzerland, Normal) holds a capital at (4, 8) and a second city at (4, 12), with an
/// assault force poised next to Player 1's (Athens) unwalled city at (10, 8) — a clean routed
/// `Campaign` win. Player 2 (Rome) sits either near Player 0's capital or far away (>16 hexes).
fn ally_deterrence_game(ally_near: bool, allied: bool) -> GameState {
    let mut s = flat_game(
        77,
        36,
        24,
        Terrain::Grassland,
        &[Faction::Switzerland, Faction::Athens, Faction::Rome],
    );
    s.turn = 60;
    let ally_city = if ally_near { h(8, 12) } else { h(28, 20) };
    found_cities(
        &mut s,
        &[
            (PlayerId(0), h(4, 8)),
            (PlayerId(0), h(4, 12)),
            (PlayerId(1), h(10, 8)),
            (PlayerId(1), h(14, 8)),
            (PlayerId(2), ally_city),
            (PlayerId(2), if ally_near { h(12, 15) } else { h(33, 20) }),
        ],
    );
    for p in &mut s.players {
        p.gold = 300;
    }
    // Give Player 0 a winning assault force poised on Player 1's city at (10, 8), leaving
    // Player 0's own capital (4, 8) and southern city (4, 12) lightly guarded.
    for at in [h(8, 7), h(8, 8), h(8, 9), h(7, 8)] {
        spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, at);
    }
    spawn_unit(&mut s, PlayerId(0), UnitKind::Archer, h(7, 7));
    // Give Player 2 a visible army either within 6 tiles of Player 0's cities or far away.
    let ally_spots = if ally_near {
        [h(6, 12), h(7, 12), h(6, 11), h(7, 11), h(6, 10)]
    } else {
        [h(30, 20), h(31, 20), h(30, 19), h(31, 19), h(30, 18)]
    };
    for at in ally_spots {
        spawn_unit(&mut s, PlayerId(2), UnitKind::Spearman, at);
    }
    // Reveal Player 1's city and Player 2's staging area to Player 0.
    spawn_unit(&mut s, PlayerId(0), UnitKind::Scout, h(9, 8));
    if ally_near {
        spawn_unit(&mut s, PlayerId(0), UnitKind::Scout, h(6, 13));
    }
    visibility::update_explored(&mut s);
    let teams = s.teams();
    s.diplomacy.as_mut().unwrap().meet_all(&teams);
    // Borders grew over the poised army, so it doesn't hold up the War (#4136).
    let army = (s
        .units
        .iter()
        .filter(|(_, u)| u.owner == PlayerId(0))
        .map(|(id, u)| (*id, u.pos)))
    .collect::<Vec<_>>();
    s.diplomacy.as_mut().unwrap().grown_over.extend(army);
    if allied {
        let rel = relation_mut(&mut s, 1, 2);
        rel.state = RelationState::Alliance;
        rel.effective_turn = 25;
        rel.security = Some(diplomacy::SecurityTreaty {
            id: 1,
            started_turn: 25,
            protected_until: 35,
            coalition_target: None,
        });
    }
    s
}

fn normal_orders_with_deterrence(v: &PlayerView, gene: i32) -> Vec<Order> {
    let mut brain =
        ScriptedBrain::with_difficulty(Faction::Switzerland, 77, PlayerId(0), AiDifficulty::Normal);
    brain.decisions.ally_deterrence = gene;
    brain.orders(v)
}

#[test]
fn ally_deterrence_near_defensive_ally_deters_campaign_declaration() {
    let s = ally_deterrence_game(true, true);
    let v = player_view(&s, PlayerId(0));
    // Verify core derives Team 2 as an automatic defender on DeclareWar(Team 1).
    let action = v
        .diplomacy
        .actions
        .iter()
        .find(|a| a.order == DECLARE_WAR_1 && a.blocked_reason.is_none())
        .expect("legal DeclareWar on team 1");
    assert!(
        action
            .new_wars
            .iter()
            .any(|w| w.team == TeamId(2) && w.enemy == TeamId(0)),
        "expected Team 2 defender in new_wars: {:?}",
        action.new_wars
    );
    // Without the gene, Normal ignores Team 2's army at its doorstep and declares war on Team 1.
    let off_orders = normal_orders_with_deterrence(&v, 0);
    assert_valid(&s, PlayerId(0), &off_orders);
    assert!(
        off_orders.contains(&DECLARE_WAR_1),
        "baseline (ally_deterrence=0) should declare on team 1: {off_orders:?}"
    );
    // With ally_deterrence=1, Team 2's nearby retaliation + defensive-ally front deters the war.
    let on_orders = normal_orders_with_deterrence(&v, 1);
    assert_valid(&s, PlayerId(0), &on_orders);
    assert!(
        !on_orders.contains(&DECLARE_WAR_1),
        "ally_deterrence=1 should be deterred by nearby ally Team 2: {on_orders:?}"
    );
    // Flipping ONLY the Alliance to Peace (same units, same vision) restores the declaration.
    let s_peace = ally_deterrence_game(true, false);
    let v_peace = player_view(&s_peace, PlayerId(0));
    let peace_orders = normal_orders_with_deterrence(&v_peace, 1);
    assert_valid(&s_peace, PlayerId(0), &peace_orders);
    assert!(
        peace_orders.contains(&DECLARE_WAR_1),
        "without the Alliance, ally_deterrence=1 should declare on team 1: {peace_orders:?}"
    );
}

#[test]
fn ally_deterrence_distant_defensive_ally_does_not_deter() {
    let s = ally_deterrence_game(false, true);
    let v = player_view(&s, PlayerId(0));
    let off_orders = normal_orders_with_deterrence(&v, 0);
    let on_orders = normal_orders_with_deterrence(&v, 1);
    assert_valid(&s, PlayerId(0), &on_orders);
    assert!(
        off_orders.contains(&DECLARE_WAR_1),
        "baseline should declare on team 1: {off_orders:?}"
    );
    assert!(
        on_orders.contains(&DECLARE_WAR_1),
        "distant ally (>16 hexes, no units near home) must not deter: {on_orders:?}"
    );
}

#[test]
fn ally_deterrence_does_not_shield_vp_holder_or_diplomatic_target() {
    let s = ally_deterrence_game(true, true);
    // Team 1 holds its victory target -> pillar 11 must never shield a leader.
    let mut v = player_view(&s, PlayerId(0));
    for standing in &mut v.standings {
        if standing.team == TeamId(1) {
            standing.vp = standing.target;
            standing.victory_hold = Some(legatum_core::view::VictoryHold {
                turns_held: 5,
                turns_needed: 10,
            });
        }
    }
    let on_orders = normal_orders_with_deterrence(&v, 1);
    assert!(
        on_orders.contains(&DECLARE_WAR_1),
        "victory holder must not be shielded by ally_deterrence: {on_orders:?}"
    );
    // Even without a hold, a runaway diplomatic_target (8/10 VP vs 2/10) must not be shielded.
    let mut v_lead = player_view(&s, PlayerId(0));
    for standing in &mut v_lead.standings {
        standing.target = 10;
        standing.vp = if standing.team == TeamId(1) { 8 } else { 2 };
    }
    let lead_orders = normal_orders_with_deterrence(&v_lead, 1);
    assert!(
        lead_orders.contains(&DECLARE_WAR_1),
        "coalition diplomatic_target must not be shielded by ally_deterrence: {lead_orders:?}"
    );
}

#[test]
fn ally_deterrence_without_defenders_produces_identical_orders() {
    let s = ally_deterrence_game(true, false);
    let v = player_view(&s, PlayerId(0));
    assert_eq!(
        normal_orders_with_deterrence(&v, 0),
        normal_orders_with_deterrence(&v, 1),
        "when target has no defensive allies in new_wars, orders must be bit-identical"
    );
}

fn four_team_coalition_game() -> GameState {
    let mut s = flat_game(
        88,
        36,
        24,
        Terrain::Grassland,
        &[
            Faction::Athens,
            Faction::Switzerland,
            Faction::India,
            Faction::Mongols,
        ],
    );
    s.turn = 40;
    found_cities(
        &mut s,
        &[
            (PlayerId(0), h(4, 6)),
            (PlayerId(1), h(14, 6)),
            (PlayerId(2), h(24, 6)),
            (PlayerId(3), h(14, 14)),
        ],
    );
    for city in s.cities.values_mut() {
        city.buildings.insert(BuildingKind::Walls);
    }
    for (pid, pos) in [
        (PlayerId(0), h(5, 6)),
        (PlayerId(0), h(4, 7)),
        (PlayerId(0), h(14, 12)),
        (PlayerId(1), h(15, 6)),
        (PlayerId(1), h(14, 7)),
        (PlayerId(2), h(23, 6)),
        (PlayerId(3), h(14, 13)),
    ] {
        spawn_unit(&mut s, pid, UnitKind::Spearman, pos);
    }
    for col in 4..=14 {
        s.map.get_mut(h(col, 6)).unwrap().road = 1;
    }
    for p in &mut s.players {
        p.gold = 400;
    }
    visibility::update_explored(&mut s);
    let teams = s.teams();
    s.diplomacy.as_mut().unwrap().meet_all(&teams);
    let rel = relation_mut(&mut s, 0, 1);
    rel.state = RelationState::Alliance;
    rel.effective_turn = 25;
    rel.security = Some(diplomacy::SecurityTreaty {
        id: 1,
        started_turn: 25,
        protected_until: 35,
        coalition_target: Some(TeamId(2)),
    });
    s
}

#[test]
fn coalition_alliance_rolls_over_to_new_third_party_threat_and_preserves_runaway_and_bankruptcy_exits()
 {
    let s = four_team_coalition_game();
    let leaves_ally = |v: &PlayerView| {
        ScriptedBrain::with_difficulty(Faction::Athens, 88, PlayerId(0), AiDifficulty::Normal)
            .orders(v)
            .iter()
            .any(|o| {
                matches!(
                    o,
                    Order::BreakTreaty {
                        with: TeamId(1),
                        agreement: diplomacy::Agreement::Security,
                    }
                )
            })
    };

    // 1. Old target (Team 2) fell below 60 pressure and Team 3 is NOT a threat -> dissolves.
    let mut v_quiet = player_view(&s, PlayerId(0));
    for st in &mut v_quiet.standings {
        st.target = 10;
        st.vp = 2;
    }
    assert!(
        leaves_ally(&v_quiet),
        "when old coalition target lapses and no third-party threat exists, alliance dissolves"
    );

    // 2. Old target (Team 2) fell below 60, was eliminated, or was overtaken, while Team 3 is a
    // living third-party threat (8/10 VP coalition target) -> alliance rolls over instead of breaking!
    let mut v_overtaken = v_quiet.clone();
    for st in &mut v_overtaken.standings {
        st.vp = match st.team {
            TeamId(2) => 5,
            TeamId(3) => 8,
            _ => 2,
        };
    }
    assert!(
        !leaves_ally(&v_overtaken),
        "alliance must roll over when new living third-party threat Team 3 overtakes Team 2"
    );

    // 3. Even when Team 2 is eliminated, alliance rolls over onto Team 3.
    let mut v_old_dead = v_overtaken.clone();
    v_old_dead
        .players
        .iter_mut()
        .find(|p| p.team == TeamId(2))
        .unwrap()
        .alive = false;
    assert!(
        !leaves_ally(&v_old_dead),
        "alliance must roll over onto Team 3 even after original target Team 2 is eliminated"
    );

    // 4. Both partners fighting Team 3 rolls over even if Team 3's VP is moderate.
    let mut s_war = s.clone();
    for &ally in &[0u8, 1u8] {
        let r = relation_mut(&mut s_war, ally, 3);
        r.state = RelationState::War;
        r.effective_turn = 36;
        r.war_id = Some(9);
        r.declarers = vec![TeamId(3)];
    }
    let mut v_war = player_view(&s_war, PlayerId(0));
    for st in &mut v_war.standings {
        st.target = 10;
        st.vp = if st.team == TeamId(3) { 8 } else { 2 };
    }
    assert!(
        !leaves_ally(&v_war),
        "alliance must roll over when both partners are fighting the new threat Team 3"
    );

    // 5. Bankruptcy STILL exits even when Team 3 is a threat.
    let mut v_bankrupt = v_overtaken.clone();
    v_bankrupt.economy.bankruptcy = Some(legatum_core::forecast::BankruptcyForecast {
        gold: legatum_core::Breakdown::default(),
        disband: None,
    });
    assert!(
        leaves_ally(&v_bankrupt),
        "bankruptcy exit must still fire even when a rollover threat exists"
    );

    // 6. Partner-is-runaway STILL exits!
    let mut v_partner_runaway = v_quiet.clone();
    for st in &mut v_partner_runaway.standings {
        st.vp = if st.team == TeamId(1) { 8 } else { 2 };
    }
    assert!(
        leaves_ally(&v_partner_runaway),
        "partner becoming the runaway must still dissolve the alliance"
    );

    // 7. Partner allied with the new threat Team 3 cannot credibly oppose Team 3 -> exits!
    let mut s_partner_allied_threat = s.clone();
    let r13 = relation_mut(&mut s_partner_allied_threat, 1, 3);
    r13.state = RelationState::Alliance;
    r13.effective_turn = 30;
    r13.security = Some(diplomacy::SecurityTreaty {
        id: 2,
        started_turn: 30,
        protected_until: 40,
        coalition_target: None,
    });
    let mut v_bad_partner = player_view(&s_partner_allied_threat, PlayerId(0));
    for st in &mut v_bad_partner.standings {
        st.target = 10;
        st.vp = if st.team == TeamId(3) { 8 } else { 2 };
    }
    assert!(
        leaves_ally(&v_bad_partner),
        "partner allied to the new threat Team 3 cannot roll over the coalition"
    );

    // 8. Negative control (Principles 4 & 7): contact + sufficient army strength + zero helper
    // reach (partner >16 hexes from Team 3, both at Peace with Team 3) must NOT roll over!
    let mut s_far_partner = s.clone();
    for c in s_far_partner
        .cities
        .values_mut()
        .filter(|c| c.owner == PlayerId(3))
    {
        c.pos = h(33, 22);
    }
    for u in s_far_partner
        .units
        .values_mut()
        .filter(|u| u.owner == PlayerId(3))
    {
        u.pos = h(33, 21);
    }
    // Give Team 0 a reachable military unit beside Team 3 while Team 1 stays >16 hexes away
    // with plenty of army strength and full contact (`met_all`).
    spawn_unit(
        &mut s_far_partner,
        PlayerId(0),
        UnitKind::Spearman,
        h(31, 22),
    );
    visibility::update_explored(&mut s_far_partner);
    let mut v_far_partner = player_view(&s_far_partner, PlayerId(0));
    assert!(v_far_partner.diplomacy.met.contains(&TeamId(3)));
    set_armies(
        &mut v_far_partner,
        &[(PlayerId(0), 200), (PlayerId(1), 200), (PlayerId(3), 200)],
    );
    for st in &mut v_far_partner.standings {
        st.target = 10;
        st.vp = if st.team == TeamId(3) { 8 } else { 2 };
    }
    assert!(
        leaves_ally(&v_far_partner),
        "contact + strength without partner helper reach must NOT preserve a lapsed coalition Alliance"
    );

    // 9. Negative control: blocked path (`!reachable_war_target`) for our side must NOT roll over
    // even with contact, sufficient strength, and a nearby partner.
    let mut s_blocked = s.clone();
    // Surround Team 3's city at (14, 14) with impassable Mountains so our units have zero path.
    for n in h(14, 14).neighbors() {
        if let Some(t) = s_blocked.map.get_mut(n) {
            t.terrain = Terrain::Mountains;
        }
        if let Some(idx) = s_blocked.map.index(n) {
            s_blocked.players[0].explored.set(idx);
        }
    }
    for u in s_blocked.units.values_mut().filter(|u| u.pos == h(14, 13)) {
        u.pos = h(14, 14);
    }
    visibility::update_explored(&mut s_blocked);
    let mut v_blocked = player_view(&s_blocked, PlayerId(0));
    assert!(v_blocked.diplomacy.met.contains(&TeamId(3)));
    for st in &mut v_blocked.standings {
        st.target = 10;
        st.vp = if st.team == TeamId(3) { 8 } else { 2 };
    }
    assert!(
        leaves_ally(&v_blocked),
        "contact alone must not override a failed path check on coalition rollover"
    );
}

#[test]
fn alliance_exit_hysteresis_blocks_5_turns_symmetrically_with_victory_hold_escape_hatch() {
    let mut s = four_team_coalition_game();
    s.setup.deals = true;
    // Execute a genuine core voluntary BreakTreaty(Security) on turn 40 so effective_turn = 41,
    // guarantee_until = 0.
    let (mut s_after_exit, _) = resolve_player(
        &s,
        PlayerId(0),
        vec![Order::BreakTreaty {
            with: TeamId(1),
            agreement: diplomacy::Agreement::Security,
        }],
    );
    let r01 = s_after_exit
        .diplomacy
        .as_ref()
        .unwrap()
        .relation(TeamId(0), TeamId(1))
        .unwrap();
    assert_eq!(r01.state, RelationState::Peace);
    assert_eq!(r01.effective_turn, 41);
    assert_eq!(r01.guarantee_until, 0);

    // Make Team 3 an 8/10 VP coalition target so normally Team 0 and Team 1 would eagerly re-ally.
    let make_view_at_turn = |base: &GameState, turn: u32, hold_on_t3: bool, t1_fights_t3: bool| {
        let mut st = base.clone();
        st.turn = turn;
        if t1_fights_t3 {
            let r = relation_mut(&mut st, 1, 3);
            r.state = RelationState::War;
            r.effective_turn = 38;
            r.war_id = Some(5);
            r.declarers = vec![TeamId(3)];
        }
        let mut v = player_view(&st, PlayerId(0));
        for standing in &mut v.standings {
            standing.target = 10;
            standing.vp = if standing.team == TeamId(3) {
                if hold_on_t3 { 10 } else { 8 }
            } else {
                2
            };
            standing.victory_hold = (hold_on_t3 && standing.team == TeamId(3)).then_some(
                legatum_core::view::VictoryHold {
                    turns_held: 2,
                    turns_needed: 10,
                },
            );
        }
        (st, v)
    };

    let brain =
        || ScriptedBrain::with_difficulty(Faction::Athens, 88, PlayerId(0), AiDifficulty::Normal);

    // Turns 41..=45 (`turn - 41 < 5`): outgoing offers, incoming responses, AND quotes are blocked.
    for t in 41..=45 {
        let (_, v_out) = make_view_at_turn(&s_after_exit, t, false, false);
        assert!(
            !brain().orders(&v_out).iter().any(|o| matches!(
                o,
                Order::ProposeTreaty {
                    to: TeamId(1),
                    kind: TreatyKind::Alliance,
                    ..
                }
            )),
            "turn {t}: outgoing Alliance offer must be blocked by 5-turn exit hysteresis"
        );
        assert_eq!(
            brain().suggest_deal_gold(&v_out, TeamId(1), TreatyKind::Alliance, 0, 999, 500),
            legatum_ai::DealSuggestion::Refused { reason: None },
            "turn {t}: Alliance quote must be refused during 5-turn exit hysteresis"
        );

        // Incoming Alliance proposal from Team 1 is also declined even with 999 Gold sweetener.
        let mut v_in = v_out.clone();
        let pid = ProposalId(500);
        v_in.diplomacy.proposals.push(diplomacy::PeaceProposal {
            settlement: None,
            explanation: None,
            id: pid,
            kind: TreatyKind::Alliance,
            from: TeamId(1),
            to: TeamId(0),
            proposer: PlayerId(1),
            created_turn: t,
            respond_by: t + 2,
            relation_version: r01.version,
            gold: 999,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
            consents: vec![TeamId(1)],
            needs: vec![TeamId(0)],
            required_teams: vec![TeamId(1), TeamId(0)],
        });
        v_in.diplomacy.actions.push(diplomacy::DiplomaticAction {
            order: Order::RespondToProposal {
                proposal: pid,
                accept: true,
                explanation: None,
            },
            cost: 0,
            upkeep: 0,
            betrayal: false,
            betrayed_teams: Vec::new(),
            effective_turn: t + 1,
            new_wars: Vec::new(),
            calls: Vec::new(),
            also_agree: Vec::new(),
            blocked_reason: None,
        });
        v_in.diplomacy.actions.push(diplomacy::DiplomaticAction {
            order: Order::RespondToProposal {
                proposal: pid,
                accept: false,
                explanation: None,
            },
            cost: 0,
            upkeep: 0,
            betrayal: false,
            betrayed_teams: Vec::new(),
            effective_turn: t + 1,
            new_wars: Vec::new(),
            calls: Vec::new(),
            also_agree: Vec::new(),
            blocked_reason: None,
        });
        assert!(
            brain().orders(&v_in).iter().any(|o| matches!(
                o,
                Order::RespondToProposal {
                    proposal,
                    accept: false,
                    ..
                } if *proposal == pid
            )),
            "turn {t}: incoming Alliance must be declined during 5-turn exit hysteresis"
        );
    }

    // Turn 46 (`46 - 41 == 5`): hysteresis expires and re-allying is permitted again.
    let (_, v_t46) = make_view_at_turn(&s_after_exit, 46, false, false);
    let q46 = brain().suggest_deal_gold(&v_t46, TeamId(1), TreatyKind::Alliance, 0, 999, 500);
    assert!(
        matches!(q46, legatum_ai::DealSuggestion::Accepted { .. }),
        "turn 46: Alliance quote must reopen once 5 turns have elapsed after exit, got {q46:?}"
    );

    // Narrow Victory Hold escape hatch during hysteresis (turn 42):
    // - If Team 3 holds a Victory Hold and Team 1 is NOT fighting/opposing Team 3 -> still blocked.
    let (_, v_hold_idle) = make_view_at_turn(&s_after_exit, 42, true, false);
    assert_eq!(
        brain().suggest_deal_gold(&v_hold_idle, TeamId(1), TreatyKind::Alliance, 0, 999, 500),
        legatum_ai::DealSuggestion::Refused { reason: None },
        "Victory Hold escape hatch requires partner to be fighting or opposing the holder"
    );
    // - If Team 3 holds a Victory Hold AND Team 1 is fighting Team 3 -> immediate re-allying allowed!
    let (_, v_hold_fighting) = make_view_at_turn(&s_after_exit, 42, true, true);
    assert!(
        matches!(
            brain().suggest_deal_gold(
                &v_hold_fighting,
                TeamId(1),
                TreatyKind::Alliance,
                0,
                999,
                500
            ),
            legatum_ai::DealSuggestion::Accepted { .. }
        ),
        "Victory Hold escape hatch must allow immediate re-allying when partner fights the holder"
    );

    // Post-war Peace (`guarantee_until == effective_turn + PEACE_TRUCE_TURNS`) is NEVER blocked
    // by Alliance exit hysteresis, nor is initial turn-1 Peace (`effective_turn == 1`).
    s_after_exit.turn = 42;
    let r = relation_mut(&mut s_after_exit, 0, 1);
    r.state = RelationState::Peace;
    r.effective_turn = 41;
    r.guarantee_until = 41 + diplomacy::PEACE_TRUCE_TURNS;
    let (_, v_post_war) = make_view_at_turn(&s_after_exit, 42, false, false);
    assert!(
        matches!(
            brain().suggest_deal_gold(&v_post_war, TeamId(1), TreatyKind::Alliance, 0, 999, 500),
            legatum_ai::DealSuggestion::Accepted { .. }
        ),
        "ordinary post-war Peace (guarantee_until == effective_turn + PEACE_TRUCE_TURNS) must not trigger Alliance exit hysteresis"
    );

    let r = relation_mut(&mut s_after_exit, 0, 1);
    r.effective_turn = 1;
    r.guarantee_until = 0;
    let (_, v_initial) = make_view_at_turn(&s_after_exit, 42, false, false);
    assert!(
        matches!(
            brain().suggest_deal_gold(&v_initial, TeamId(1), TreatyKind::Alliance, 0, 999, 500),
            legatum_ai::DealSuggestion::Accepted { .. }
        ),
        "initial turn-1 Peace must not trigger Alliance exit hysteresis"
    );

    // Forced dissolution via core `end_warring_alliances` (a chain whose members went to war
    // with each other) also sets `state = Peace, effective_turn = turn (> 1)` without a fresh
    // Peace truce, so it triggers the exact same 5-turn hysteresis until turn + 5.
    let mut s_forced = four_team_coalition_game();
    s_forced.setup.deals = true;
    // Alliance chain 0-1-2: Team 1 is allied with both Team 0 and Team 2; Team 0 and Team 2
    // simultaneously go to war at turn 40 -> `end_warring_alliances` dissolves 0-1 and 1-2.
    let r12 = relation_mut(&mut s_forced, 1, 2);
    r12.state = RelationState::Alliance;
    r12.effective_turn = 25;
    r12.security = Some(diplomacy::SecurityTreaty {
        id: 2,
        started_turn: 25,
        protected_until: 35,
        coalition_target: None,
    });
    let r02 = relation_mut(&mut s_forced, 0, 2);
    r02.state = RelationState::War;
    r02.effective_turn = 40;
    r02.war_id = Some(99);
    r02.declarers = vec![TeamId(0)];
    let (s_after_forced, events) = resolve_player(&s_forced, PlayerId(0), Vec::new());
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::TreatyEnded { a, b, reason, .. }
                if (*a == TeamId(0) && *b == TeamId(1) || *a == TeamId(1) && *b == TeamId(0))
                    && reason.contains("went to war with each other")
        )),
        "expected core end_warring_alliances to dissolve Team 0-1 Alliance: {events:?}"
    );
    let r01_forced = s_after_forced
        .diplomacy
        .as_ref()
        .unwrap()
        .relation(TeamId(0), TeamId(1))
        .unwrap();
    assert_eq!(r01_forced.state, RelationState::Peace);
    assert!(r01_forced.effective_turn > 1);
    assert!(r01_forced.guarantee_until < r01_forced.effective_turn + diplomacy::PEACE_TRUCE_TURNS);
    let (_, v_forced_blocked) =
        make_view_at_turn(&s_after_forced, r01_forced.effective_turn + 2, false, false);
    assert_eq!(
        brain().suggest_deal_gold(
            &v_forced_blocked,
            TeamId(1),
            TreatyKind::Alliance,
            0,
            999,
            500
        ),
        legatum_ai::DealSuggestion::Refused { reason: None },
        "forced dissolution via end_warring_alliances must trigger 5-turn Alliance hysteresis"
    );
    let (_, v_forced_clear) =
        make_view_at_turn(&s_after_forced, r01_forced.effective_turn + 5, false, false);
    assert!(
        matches!(
            brain().suggest_deal_gold(
                &v_forced_clear,
                TeamId(1),
                TreatyKind::Alliance,
                0,
                999,
                500
            ),
            legatum_ai::DealSuggestion::Accepted { .. }
        ),
        "forced dissolution hysteresis must clear after 5 turns"
    );
}

#[test]
fn sparta_expedition_target_cannot_buy_past_alliance_exit_hysteresis() {
    use legatum_ai::{DealRefusalReason, DealSuggestion};

    let build_sparta_state = |with_war_02: bool| {
        let mut s = sparta_three_empire_game(true, h(24, 15));
        s.players[1].faction = Faction::Rome;
        for p in &mut s.players {
            p.gold = 1200;
        }
        roads::connect(&mut s.map, h(4, 6), &[h(11, 6)]);
        for col in 4..=11 {
            let pos = h(col, 6);
            if let Some(idx) = s.map.index(pos) {
                s.players[0].explored.set(idx);
                s.players[1].explored.set(idx);
            }
        }
        spawn_unit(&mut s, PlayerId(0), UnitKind::Scout, h(9, 6));
        visibility::update_explored(&mut s);
        s.turn = 159;
        let r01 = relation_mut(&mut s, 0, 1);
        r01.state = RelationState::Alliance;
        r01.effective_turn = 143;
        r01.security = Some(diplomacy::SecurityTreaty {
            id: 1,
            started_turn: 143,
            protected_until: 153,
            coalition_target: None,
        });
        if with_war_02 {
            let r02 = relation_mut(&mut s, 0, 2);
            r02.state = RelationState::War;
            r02.effective_turn = 132;
            r02.war_id = Some(1);
            r02.declarers = vec![TeamId(0)];
        }
        s
    };

    let sparta_brain =
        || ScriptedBrain::with_difficulty(Faction::Sparta, 99, PlayerId(0), AiDifficulty::Normal);

    // 1. Real core turn resolution: T159 Sparta breaks Security with Rome as Team 2 offers Peace
    // for 300 Gold; T160 Rome proposes a legal paid Alliance (976 Gold + 1 GPT); T161 Normal Sparta
    // must decline and Team 0-1 must remain at Peace (no paid bypass of 5-turn hysteresis).
    let s159 = build_sparta_state(true);
    let mut orders159 = common::skip_all_units(&s159);
    orders159
        .entry(PlayerId(0))
        .or_default()
        .push(Order::BreakTreaty {
            with: TeamId(1),
            agreement: diplomacy::Agreement::Security,
        });
    orders159
        .entry(PlayerId(2))
        .or_default()
        .push(Order::ProposeTreaty {
            to: TeamId(0),
            kind: TreatyKind::Peace,
            gold: 300,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        });
    assert_valid(&s159, PlayerId(0), orders159.get(&PlayerId(0)).unwrap());
    assert_valid(&s159, PlayerId(2), orders159.get(&PlayerId(2)).unwrap());
    let (s160, _) = resolve_turn(&s159, &orders159);
    let r01_160 = s160
        .diplomacy
        .as_ref()
        .unwrap()
        .relation(TeamId(0), TeamId(1))
        .unwrap();
    assert_eq!(r01_160.state, RelationState::Peace);
    assert_eq!(r01_160.effective_turn, 160);
    assert_eq!(r01_160.guarantee_until, 0);

    let mut brain = sparta_brain();
    let v160 = player_view(&s160, PlayerId(0));
    let sparta_orders_160 = brain.orders(&v160);
    let mut orders160 = common::skip_all_units(&s160);
    orders160.insert(PlayerId(0), sparta_orders_160.clone());
    orders160
        .entry(PlayerId(1))
        .or_default()
        .push(Order::ProposeTreaty {
            to: TeamId(0),
            kind: TreatyKind::Alliance,
            gold: 976,
            gold_per_turn: 1,
            food_per_turn: 0,
            resources: Vec::new(),
        });
    assert_valid(&s160, PlayerId(0), orders160.get(&PlayerId(0)).unwrap());
    assert_valid(&s160, PlayerId(1), orders160.get(&PlayerId(1)).unwrap());
    let (s161, events160) = resolve_turn(&s160, &orders160);
    let v161 = player_view(&s161, PlayerId(0));
    let rome_prop = v161
        .diplomacy
        .proposals
        .iter()
        .find(|p| p.kind == TreatyKind::Alliance && p.from == TeamId(1))
        .unwrap_or_else(|| {
            panic!(
                "Rome's 976g + 1 GPT Alliance proposal must be pending on T161\nsparta_orders_160={sparta_orders_160:?}\nr01_161={:?}\nproposals={:?}\nevents160={events160:?}",
                s161.diplomacy.as_ref().unwrap().relation(TeamId(0), TeamId(1)),
                v161.diplomacy.proposals,
            )
        });
    let sparta_orders_161 = brain.orders(&v161);
    assert!(
        sparta_orders_161.iter().any(|o| matches!(
            o,
            Order::RespondToProposal { proposal, accept: false, .. } if *proposal == rome_prop.id
        )),
        "Sparta must decline expedition target's paid Alliance inside 5-turn hysteresis: {sparta_orders_161:?}"
    );
    let mut orders161 = common::skip_all_units(&s161);
    orders161.insert(PlayerId(0), sparta_orders_161);
    let (s162, _) = resolve_turn(&s161, &orders161);
    assert_eq!(
        s162.diplomacy
            .as_ref()
            .unwrap()
            .relation(TeamId(0), TeamId(1))
            .unwrap()
            .state,
        RelationState::Peace,
        "Alliance must NOT reform at T162 inside the 5-turn window"
    );

    // 2. Quote path on the simpler control (no 0-2 war) immediately after T159 break:
    //    - Inside the 5-turn window (T160): private refusal even with 1 GPT + 999 Gold.
    //    - Public refusal precedence (`BrokenPact` and `NearVictory`) still wins ahead of private.
    //    - After the 5-turn window expires (T165) when Rome left (no former-ally betrayal window
    //      on Sparta): legitimate priced -100 expedition score accepts at 976 Gold + 1 GPT.
    //    - When Sparta itself left (former-ally betrayal window through T169 under #4272), T165
    //      deters the betrayal expedition until T170, when the 976g + 1 GPT quote returns.
    //    - Victory Hold exception inside the 5-turn window (T161, Team 2 holding victory and
    //      Team 1 at war with Team 2): allows the priced -100 expedition quote (976 Gold + 1 GPT).
    let s_ctrl_159 = build_sparta_state(false);
    let (s_ctrl_160, _) = resolve_player(
        &s_ctrl_159,
        PlayerId(1),
        vec![Order::BreakTreaty {
            with: TeamId(0),
            agreement: diplomacy::Agreement::Security,
        }],
    );
    let (s_sparta_left_160, _) = resolve_player(
        &s_ctrl_159,
        PlayerId(0),
        vec![Order::BreakTreaty {
            with: TeamId(1),
            agreement: diplomacy::Agreement::Security,
        }],
    );
    let v_ctrl_160 = player_view(&s_ctrl_160, PlayerId(0));
    assert_eq!(
        sparta_brain().suggest_deal_gold(&v_ctrl_160, TeamId(1), TreatyKind::Alliance, 1, 999, 999),
        DealSuggestion::Refused { reason: None },
        "expedition target must get private refusal for 1 GPT + up to 999g inside 5-turn window"
    );

    // Public refusal precedence: BrokenPact beats private hysteresis.
    let mut v_betray = v_ctrl_160.clone();
    v_betray.diplomacy.betrayals.push(diplomacy::Betrayal {
        by: TeamId(1),
        against: TeamId(0),
        turn: 158,
        until: 180,
    });
    assert_eq!(
        sparta_brain().suggest_deal_gold(&v_betray, TeamId(1), TreatyKind::Alliance, 1, 999, 999),
        DealSuggestion::Refused {
            reason: Some(DealRefusalReason::BrokenPact),
        },
        "BrokenPact public refusal must retain precedence over private hysteresis on expedition target"
    );

    // Public refusal precedence: NearVictory beats private hysteresis.
    let mut v_near = v_ctrl_160.clone();
    for st in &mut v_near.standings {
        st.target = 10;
        st.vp = if st.team == TeamId(1) { 8 } else { 2 };
    }
    assert_eq!(
        sparta_brain().suggest_deal_gold(&v_near, TeamId(1), TreatyKind::Alliance, 1, 999, 999),
        DealSuggestion::Refused {
            reason: Some(DealRefusalReason::NearVictory),
        },
        "NearVictory public refusal must retain precedence over private hysteresis on expedition target"
    );

    // Expiry (T165 = effective_turn 160 + 5): when Rome left, legitimate -100 expedition score
    // accepts at 976g + 1 GPT.
    let mut s_expired = s_ctrl_160.clone();
    s_expired.turn = 165;
    let v_expired = player_view(&s_expired, PlayerId(0));
    assert_eq!(
        sparta_brain().suggest_deal_gold(&v_expired, TeamId(1), TreatyKind::Alliance, 1, 999, 999),
        DealSuggestion::Accepted {
            gold: 976,
            affordable: true,
        },
        "after 5-turn hysteresis expires, Sparta expedition target must restore legitimate 976g + 1 GPT quote"
    );

    // When Sparta itself left, attacking Rome at T165 is still inside #4272's 10-turn betrayal
    // window (through T169): betrayal-reputation pricing deters the expedition at T165 and
    // restores it once the window expires at T170.
    let mut s_sparta_left_165 = s_sparta_left_160.clone();
    s_sparta_left_165.turn = 165;
    let v_sparta_left_165 = player_view(&s_sparta_left_165, PlayerId(0));
    assert_eq!(
        sparta_brain().suggest_deal_gold(
            &v_sparta_left_165,
            TeamId(1),
            TreatyKind::Alliance,
            1,
            999,
            999
        ),
        DealSuggestion::Refused { reason: None },
        "while Sparta's 10-turn former-ally betrayal window is open, betrayal pricing deters the expedition"
    );
    let mut s_sparta_left_170 = s_sparta_left_160.clone();
    s_sparta_left_170.turn = 170;
    let v_sparta_left_170 = player_view(&s_sparta_left_170, PlayerId(0));
    assert_eq!(
        sparta_brain().suggest_deal_gold(
            &v_sparta_left_170,
            TeamId(1),
            TreatyKind::Alliance,
            1,
            999,
            999
        ),
        DealSuggestion::Accepted {
            gold: 976,
            affordable: true,
        },
        "once the 10-turn former-ally betrayal window expires at T170, Sparta expedition quote returns"
    );

    // Victory Hold escape hatch inside the 5-turn window (T161): Team 2 holds victory and Rome is
    // fighting Team 2 -> hysteresis escapes and restores the legitimate priced 976g + 1 GPT quote.
    let mut s_hold = s_ctrl_160.clone();
    s_hold.turn = 161;
    let r12 = relation_mut(&mut s_hold, 1, 2);
    r12.state = RelationState::War;
    r12.effective_turn = 155;
    let mut v_hold = player_view(&s_hold, PlayerId(0));
    for st in &mut v_hold.standings {
        st.target = 10;
        if st.team == TeamId(2) {
            st.vp = 10;
            st.victory_hold = Some(legatum_core::view::VictoryHold {
                turns_held: 3,
                turns_needed: 10,
            });
        } else {
            st.vp = 2;
        }
    }
    assert_eq!(
        sparta_brain().suggest_deal_gold(&v_hold, TeamId(1), TreatyKind::Alliance, 1, 999, 999),
        DealSuggestion::Accepted {
            gold: 976,
            affordable: true,
        },
        "Victory Hold escape hatch must still lift hysteresis on Sparta's expedition target"
    );
}

/// Normal plays through its search wrapper. It clears its units
/// out of the enemy's land and then declares, the one behind mountains included, so none of them
/// holds the War up for good (#4136).
#[test]
fn normal_leaves_the_enemys_land_and_then_declares() {
    let mut s = ally_deterrence_game(false, false);
    s.diplomacy.as_mut().unwrap().grown_over.clear();
    let shut_in = h(11, 8);
    let unit = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, shut_in);
    for at in shut_in.neighbors() {
        if s.city_at(at).is_none() {
            s.map.get_mut(at).unwrap().terrain = Terrain::Mountains;
        }
    }
    let mut brain = legatum_ai::search::SearchBrain::new(
        ScriptedBrain::with_difficulty(Faction::Switzerland, 77, PlayerId(0), AiDifficulty::Normal),
        legatum_ai::search::SearchConfig::default(),
    );
    for turn in 0..8 {
        let view = player_view(&s, PlayerId(0));
        let orders = brain.orders(&view);
        assert_valid(&s, PlayerId(0), &orders);
        if turn == 0 {
            let inside = &view.diplomacy.units_inside;
            let held = inside.iter().find(|u| u.order == DECLARE_WAR_1).unwrap();
            assert!(held.units.contains(&unit) && held.units.len() > 1);
            assert!(!orders.contains(&DECLARE_WAR_1));
        }
        if orders.contains(&DECLARE_WAR_1) {
            // The War opens before the turn's moves, so what counts is where they stand now.
            let theirs = |at: Hex| s.map.get(at).unwrap().owner == Some(PlayerId(1));
            let mut ours = s.units.values().filter(|u| u.owner == PlayerId(0));
            assert!(ours.all(|u| !theirs(u.pos)), "the War starts from inside");
            s = resolve_player(&s, PlayerId(0), orders).0;
            assert!(s.at_war(PlayerId(0), PlayerId(1)));
            return;
        }
        s = resolve_player(&s, PlayerId(0), orders).0;
    }
    panic!("no War in 8 turns");
}

#[test]
fn anti_blink_war_quote_monotonicity_next_turn_consistency_and_pact_hold_refusal() {
    use legatum_ai::DealSuggestion;
    use legatum_ai::search::SearchConfig;
    use legatum_core::diplomacy::pact::CoalitionPact;
    use legatum_core::game::blank_game;
    use legatum_core::state::Map;

    // Build a 3-empire Deals game where Team 0 (Byzantium) declared war on Team 1 (Germany) 2 turns
    // ago (age = 2), and Team 2 (Athens) is a second enemy. Verify:
    // 1. Sampled monotonicity across -999..=999 Gold (boundaries, multiples of 50, and ±5 around
    //    the quote) for fresh chosen war, launched pact (< 8t), and active rival Victory Hold.
    // 2. The live quote stays exact. The reply gets five points of grace (#4125).
    //    The full age-2 quote is accepted on Turn T+1 (age = 3),
    //    while 0-Gold free Peace is declined on a parallel copy where fresh-war penalty still binds.
    // 3. Launched coalition pact (< 8t) and active rival Victory Hold return Refused { reason: None }
    //    across all Gold and GPT terms (no bribery bypass, zero hidden info leak).
    let mut setup = GameSetup::all_ai(77);
    setup.width = 32;
    setup.height = 20;
    setup.players.truncate(3);
    setup.players[0].faction = Faction::Byzantium;
    setup.players[1].faction = Faction::Germany;
    setup.players[2].faction = Faction::Athens;
    setup.deals = true;
    let mut s = blank_game(&setup, Map::new(32, 20, Terrain::Grassland));
    for (p, pos) in [(0, h(4, 6)), (0, h(4, 12)), (1, h(11, 6)), (2, h(10, 14))] {
        let settler = spawn_unit(&mut s, PlayerId(p), UnitKind::Settler, pos);
        rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
    }
    spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(5, 6));
    spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(5, 7));
    spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(5, 12));
    spawn_unit(&mut s, PlayerId(1), UnitKind::Spearman, h(10, 6));
    spawn_unit(&mut s, PlayerId(1), UnitKind::Spearman, h(11, 7));
    spawn_unit(&mut s, PlayerId(1), UnitKind::Spearman, h(12, 6));
    if let Some(c1) = s.cities.values_mut().find(|c| c.owner == PlayerId(1)) {
        c1.buildings.insert(BuildingKind::Walls);
    }
    spawn_unit(&mut s, PlayerId(2), UnitKind::Scout, h(11, 14));
    for p in &mut s.players {
        p.gold = 999;
        for i in 0..s.map.tiles.len() {
            p.explored.set(i);
        }
    }
    visibility::update_explored(&mut s);
    let teams = s.teams();
    s.diplomacy.as_mut().unwrap().meet_all(&teams);
    s.turn = 60;
    {
        let r01 = relation_mut(&mut s, 0, 1);
        r01.state = RelationState::War;
        r01.effective_turn = 58; // age = 2 (fresh chosen war; age = 3 on Turn 61)
        r01.war_id = Some(1);
        r01.declarers = vec![TeamId(0)];
    }
    {
        // Second war against closer Team 2 (declared by Team 2 long ago): gives Team 0 a genuine
        // two-front Peace preference against distant Team 1 so `wants_peace(TeamId(1))` is true
        // while `fresh_war_peace_penalty` (-25 at age 2, -15 at age 3) still binds and requires
        // positive extortion tribute (and `dogpile_peace` must not override 0-Gold Peace).
        let r02 = relation_mut(&mut s, 0, 2);
        r02.state = RelationState::War;
        r02.effective_turn = 40;
        r02.war_id = Some(2);
        r02.declarers = vec![TeamId(2)];
    }

    let make_normal = || {
        ScriptedBrain::with_difficulty(Faction::Byzantium, 19, PlayerId(0), AiDifficulty::Normal)
            .with_search(SearchConfig::fast_normal())
    };

    // Helper: sweep Gold in -999..=999 on a real synthetic proposal through the live brain
    // (or `suggest_deal_gold`) to verify 0 accept-to-refuse reversals.
    let assert_monotone = |state: &GameState, label: &str| {
        let v = player_view(state, PlayerId(0));
        let quote = make_normal().suggest_deal_gold(&v, TeamId(1), TreatyKind::Peace, 0, 999, 999);
        let mut prev_accepted = false;
        let mut first_accept: Option<i32> = None;
        for gold in -999..=999 {
            let mut s_probe = state.clone();
            let pid = diplomacy::ProposalId(500);
            let ver = s_probe
                .diplomacy
                .as_ref()
                .unwrap()
                .relation(TeamId(0), TeamId(1))
                .unwrap()
                .version;
            s_probe
                .diplomacy
                .as_mut()
                .unwrap()
                .proposals
                .push(diplomacy::PeaceProposal {
                    settlement: None,
                    explanation: None,
                    id: pid,
                    kind: TreatyKind::Peace,
                    from: TeamId(1),
                    to: TeamId(0),
                    proposer: PlayerId(1),
                    created_turn: state.turn,
                    respond_by: state.turn + 5,
                    relation_version: ver,
                    gold,
                    gold_per_turn: 0,
                    food_per_turn: 0,
                    resources: Vec::new(),
                    consents: vec![TeamId(1)],
                    needs: vec![TeamId(0)],
                    required_teams: vec![TeamId(1), TeamId(0)],
                });
            // Keep test fast by checking boundaries + sparse interior + neighborhood of quote.
            let check = gold == -999
                || gold == 0
                || gold == 999
                || gold % 50 == 0
                || gold == 149 // One Gold short of the fresh reply threshold.
                || matches!(quote, DealSuggestion::Accepted { gold: q, .. } if (gold - q).abs() <= 5);
            if !check {
                continue;
            }
            let vp = player_view(&s_probe, PlayerId(0));
            let orders = make_normal().orders(&vp);
            let accepted = orders.iter().any(|o| {
                matches!(
                    o,
                    Order::RespondToProposal { proposal, accept: true, .. } if *proposal == pid
                )
            });
            assert!(
                !prev_accepted || accepted,
                "{label}: monotonicity violation at gold={gold} after earlier accept (quote={quote:?})"
            );
            if accepted && first_accept.is_none() {
                first_accept = Some(gold);
            }
            prev_accepted = accepted;
        }
        (quote, first_accept)
    };

    // 1. Fresh chosen war (age = 2): monotone in Gold, guaranteed affordable positive quote
    //    accepted on Turn 61 (age = 3) when paid,
    //    and explicitly declined on a parallel copy when 0 Gold is offered while fresh-war binds.
    let (quote_fresh, first_fresh) = assert_monotone(&s, "fresh chosen war age 2");
    let DealSuggestion::Accepted {
        gold: quoted,
        affordable: true,
    } = quote_fresh
    else {
        let v_dbg = player_view(&s, PlayerId(0));
        let diag = make_normal().peace_diagnosis(&v_dbg, TeamId(1));
        panic!(
            "expected affordable positive Peace quote on fresh chosen war, got {quote_fresh:?}, first_fresh={first_fresh:?}, diag={diag:?}"
        );
    };
    assert_eq!(quoted, 200, "the age-2 live quote gets no reply allowance");
    assert_eq!(
        first_fresh,
        Some(150),
        "a fresh reply gets five points at ten Gold per point"
    );

    // 1a. Submit the exact quoted Gold on Turn 60 -> accepted on Turn 61 (age = 3).
    let mut orders60_paid = common::skip_all_units(&s);
    orders60_paid
        .entry(PlayerId(1))
        .or_default()
        .push(Order::ProposeTreaty {
            to: TeamId(0),
            kind: TreatyKind::Peace,
            gold: quoted,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        });
    let (s61_paid, _) = resolve_turn(&s, &orders60_paid);
    let v61_paid = player_view(&s61_paid, PlayerId(0));
    let pid_paid = v61_paid
        .diplomacy
        .proposals
        .iter()
        .find(|p| p.kind == TreatyKind::Peace && p.from == TeamId(1))
        .expect("paid peace proposal pending on T61")
        .id;
    let orders61_paid = make_normal().orders(&v61_paid);
    assert!(
        orders61_paid.iter().any(|o| matches!(
            o,
            Order::RespondToProposal { proposal, accept: true, .. } if *proposal == pid_paid
        )),
        "next-turn live answer at age 3 must accept the Turn-60 quoted Gold ({quoted}g): {orders61_paid:?}"
    );

    // 1b. Parallel copy submitting 0 Gold on Turn 60 -> declined on Turn 61 (age = 3, fresh-war
    //     penalty -15 still binds).
    let mut orders60_zero = common::skip_all_units(&s);
    orders60_zero
        .entry(PlayerId(1))
        .or_default()
        .push(Order::ProposeTreaty {
            to: TeamId(0),
            kind: TreatyKind::Peace,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        });
    let (s61_zero, _) = resolve_turn(&s, &orders60_zero);
    let v61_zero = player_view(&s61_zero, PlayerId(0));
    let pid_zero = v61_zero
        .diplomacy
        .proposals
        .iter()
        .find(|p| p.kind == TreatyKind::Peace && p.from == TeamId(1))
        .expect("zero-gold peace proposal pending on T61")
        .id;
    let orders61_zero = make_normal().orders(&v61_zero);
    assert!(
        orders61_zero.iter().any(|o| matches!(
            o,
            Order::RespondToProposal { proposal, accept: false, .. } if *proposal == pid_zero
        )),
        "next-turn live answer at age 3 must decline 0-Gold Peace while fresh-war penalty binds: {orders61_zero:?}"
    );

    // 2. Launched coalition pact against Team 1 (age = 2 < 8): Refused across all Gold & GPT.
    let mut s_pact = s.clone();
    s_pact.diplomacy.as_mut().unwrap().pact = Some(CoalitionPact {
        target: TeamId(1),
        members: [(TeamId(0), 57), (TeamId(2), 57)].into_iter().collect(),
        formed_turn: 57,
        launched: Some(58),
    });
    let (quote_pact, first_pact) = assert_monotone(&s_pact, "launched pact age 2");
    assert_eq!(
        quote_pact,
        DealSuggestion::Refused { reason: None },
        "launched pact (< 8t) must refuse Peace across all Gold"
    );
    assert_eq!(
        first_pact, None,
        "launched pact (< 8t) must never accept Peace"
    );
    let v_pact = player_view(&s_pact, PlayerId(0));
    assert_eq!(
        make_normal().suggest_deal_gold(&v_pact, TeamId(1), TreatyKind::Peace, 20, 999, 999),
        DealSuggestion::Refused { reason: None },
        "launched pact (< 8t) must refuse Peace even with 20 GPT"
    );

    // 3. Active rival Victory Hold (Team 1 holding victory, even at war age = 20): Refused across
    //    all Gold & GPT.
    let mut s_hold = s.clone();
    relation_mut(&mut s_hold, 0, 1).effective_turn = 40; // age = 20
    s_hold.vp_holds.insert(TeamId(1), 2);
    s_hold.fought.insert(TeamId(1));
    let (quote_hold, first_hold) = assert_monotone(&s_hold, "active rival VictoryHold age 20");
    assert_eq!(
        quote_hold,
        DealSuggestion::Refused { reason: None },
        "active rival VictoryHold must refuse Peace across all Gold"
    );
    assert_eq!(
        first_hold, None,
        "active rival VictoryHold must never accept Peace"
    );
    let v_hold = player_view(&s_hold, PlayerId(0));
    assert_eq!(
        make_normal().suggest_deal_gold(&v_hold, TeamId(1), TreatyKind::Peace, 20, 999, 999),
        DealSuggestion::Refused { reason: None },
        "active rival VictoryHold must refuse Peace even with 20 GPT"
    );
}

#[test]
fn caller_same_boundary_non_abandonment_and_survival_escape() {
    use legatum_ai::search::SearchConfig;
    use legatum_core::game::blank_game;
    use legatum_core::state::Map;

    // Replicate 2200303 T150-151 with mutation-killing baseline controls:
    // Team 0 (Russia, caller) is at War with Team 1 (Germany, non-leader enemy, old war from
    // T140, declarer=Russia) AND at War with Team 3 (Egypt, 5/6 VP leader). Team 2 (Sparta)
    // is also at War with leader Egypt, so Russia BOTH wants Peace with Germany (via settle_pull
    // to focus on Egypt) AND strongly wants to accept Sparta's Alliance.
    // Verify:
    // 0. Baseline control on T150 (no Sparta Alliance proposal): Russia DOES propose Peace to
    //    Germany.
    // 1. T150 with Sparta's Alliance proposal: Russia accepts Sparta's Alliance and does NOT
    //    propose Peace to Germany on the same turn boundary (`accepted_alliance_call_enemies`).
    // 2. Baseline control on T151 (Germany proposes free Peace, no Sparta Alliance/call): Russia
    //    DOES accept Germany's Peace.
    // 3. T151 with Sparta's Alliance active and CallToArms open (`pending_outgoing_call_in`):
    //    Russia declines Germany's Peace while Sparta accepts the Call on the same `resolve_turn`
    //    boundary -> BOTH Russia and Sparta are at War with Germany on T152.
    // 4. Survival-collapse escape control: when Russia's capital is collapsing on T151, Russia
    //    escapes and accepts Germany's Peace even with the pending call.
    let build_state = || {
        let mut setup = GameSetup::all_ai(77);
        setup.width = 34;
        setup.height = 20;
        setup.players.truncate(4);
        setup.players[0].faction = Faction::Russia;
        setup.players[1].faction = Faction::Germany;
        setup.players[2].faction = Faction::Sparta;
        setup.players[3].faction = Faction::Egypt;
        setup.deals = true;
        setup.rule_experiments.vp_target = Some(6);
        let mut s = blank_game(&setup, Map::new(34, 20, Terrain::Grassland));
        for (p, pos) in [(0, h(4, 8)), (1, h(26, 8)), (2, h(10, 14)), (3, h(15, 4))] {
            let settler = spawn_unit(&mut s, PlayerId(p), UnitKind::Settler, pos);
            rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
        }
        spawn_unit(&mut s, PlayerId(0), UnitKind::Pikeman, h(5, 8));
        spawn_unit(&mut s, PlayerId(0), UnitKind::Pikeman, h(4, 9));
        spawn_unit(&mut s, PlayerId(1), UnitKind::Pikeman, h(26, 8));
        spawn_unit(&mut s, PlayerId(1), UnitKind::Pikeman, h(25, 8));
        spawn_unit(&mut s, PlayerId(2), UnitKind::Pikeman, h(11, 13));
        spawn_unit(&mut s, PlayerId(2), UnitKind::Pikeman, h(12, 12));
        spawn_unit(&mut s, PlayerId(2), UnitKind::Pikeman, h(10, 13));
        spawn_unit(&mut s, PlayerId(3), UnitKind::Pikeman, h(15, 4));
        spawn_unit(&mut s, PlayerId(3), UnitKind::Pikeman, h(16, 4));
        spawn_unit(&mut s, PlayerId(3), UnitKind::Pikeman, h(14, 4));
        for p in &mut s.players {
            p.gold = 900;
            for i in 0..s.map.tiles.len() {
                p.explored.set(i);
            }
        }
        // Egypt (Team 3) is the 5/6 VP public leader; Germany (Team 1) is a distant non-leader.
        legatum_core::missions::fixture::score(&mut s, PlayerId(3), 5);
        legatum_core::missions::fixture::score(&mut s, PlayerId(0), 1);
        legatum_core::missions::fixture::score(&mut s, PlayerId(1), 1);
        legatum_core::missions::fixture::score(&mut s, PlayerId(2), 1);
        visibility::update_explored(&mut s);
        let teams = s.teams();
        s.diplomacy.as_mut().unwrap().meet_all(&teams);
        s.turn = 150;
        {
            let r01 = relation_mut(&mut s, 0, 1);
            r01.state = RelationState::War;
            r01.effective_turn = 140; // age 10 (own fresh-war penalty already expired!)
            r01.war_id = Some(12);
            r01.declarers = vec![TeamId(0)];
        }
        {
            let r03 = relation_mut(&mut s, 0, 3);
            r03.state = RelationState::War;
            r03.effective_turn = 135;
            r03.war_id = Some(13);
            r03.declarers = vec![TeamId(3)];
        }
        {
            let r23 = relation_mut(&mut s, 2, 3);
            r23.state = RelationState::War;
            r23.effective_turn = 135;
            r23.war_id = Some(14);
            r23.declarers = vec![TeamId(3)];
        }
        s
    };

    let make_russia = || {
        ScriptedBrain::with_difficulty(Faction::Russia, 7, PlayerId(0), AiDifficulty::Normal)
            .with_search(SearchConfig::fast_normal())
    };

    // 0. Baseline control on T150 (no Sparta Alliance proposal): Russia DOES propose Peace to
    //    Germany so ignoring `accepted_alliance_call_enemies` below would fail.
    let s150_base = build_state();
    let v150_base = player_view(&s150_base, PlayerId(0));
    let orders150_base = make_russia().orders(&v150_base);
    assert!(
        orders150_base.iter().any(|o| matches!(
            o,
            Order::ProposeTreaty {
                to: TeamId(1),
                kind: TreatyKind::Peace,
                ..
            }
        )),
        "baseline control: Russia must propose Peace to non-leader Germany without Sparta's Alliance: {orders150_base:?}"
    );

    // 1. Setup Turn 150: Sparta proposed Alliance (proposal 132) to Russia.
    let mut s150 = s150_base.clone();
    let ver02 = s150
        .diplomacy
        .as_ref()
        .unwrap()
        .relation(TeamId(0), TeamId(2))
        .unwrap()
        .version;
    let alliance_pid = diplomacy::ProposalId(132);
    s150.diplomacy
        .as_mut()
        .unwrap()
        .proposals
        .push(diplomacy::PeaceProposal {
            settlement: None,
            explanation: None,
            id: alliance_pid,
            kind: TreatyKind::Alliance,
            from: TeamId(2),
            to: TeamId(0),
            proposer: PlayerId(2),
            created_turn: 150,
            respond_by: 152,
            relation_version: ver02,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
            consents: vec![TeamId(2)],
            needs: vec![TeamId(0)],
            required_teams: vec![TeamId(2), TeamId(0)],
        });

    // Turn 150: Russia accepts Sparta's Alliance and MUST NOT propose Peace to Germany on T150.
    let v150_r = player_view(&s150, PlayerId(0));
    let orders150_r = make_russia().orders(&v150_r);
    assert!(
        orders150_r.iter().any(|o| matches!(
            o,
            Order::RespondToProposal { proposal, accept: true, .. } if *proposal == alliance_pid
        )),
        "Russia should accept Sparta's Alliance on T150: {orders150_r:?}"
    );
    assert!(
        !orders150_r.iter().any(|o| matches!(
            o,
            Order::ProposeTreaty {
                to: TeamId(1),
                kind: TreatyKind::Peace,
                ..
            }
        )),
        "Russia must not propose Peace to Germany on the same turn it accepts Sparta's Alliance: {orders150_r:?}"
    );

    // 2. Baseline control on T151: Germany proposes Peace with NO Sparta Alliance/call -> Russia
    //    DOES accept Germany's Peace (so returning false from `pending_outgoing_call_in` fails!).
    let mut turn150_no_ally = common::skip_all_units(&s150_base);
    turn150_no_ally
        .entry(PlayerId(1))
        .or_default()
        .push(Order::ProposeTreaty {
            to: TeamId(0),
            kind: TreatyKind::Peace,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        });
    let (s151_no_ally, _) = resolve_turn(&s150_base, &turn150_no_ally);
    let peace_id_no_ally = s151_no_ally
        .diplomacy
        .as_ref()
        .unwrap()
        .proposals
        .iter()
        .find(|p| p.kind == TreatyKind::Peace && p.from == TeamId(1) && p.to == TeamId(0))
        .expect("Germany peace proposal on T151 control")
        .id;
    let v151_no_ally = player_view(&s151_no_ally, PlayerId(0));
    let orders151_no_ally = make_russia().orders(&v151_no_ally);
    assert!(
        orders151_no_ally.iter().any(|o| matches!(
            o,
            Order::RespondToProposal { proposal, accept: true, .. } if *proposal == peace_id_no_ally
        )),
        "baseline control: Russia must accept Germany's Peace on T151 when no ally call is open: {orders151_no_ally:?}"
    );

    // 3. Resolve T150 -> T151 with Russia accepting Sparta's Alliance AND Germany proposing Peace!
    let mut turn150 = common::skip_all_units(&s150);
    turn150
        .entry(PlayerId(0))
        .or_default()
        .push(Order::RespondToProposal {
            proposal: alliance_pid,
            accept: true,
            explanation: None,
        });
    turn150
        .entry(PlayerId(1))
        .or_default()
        .push(Order::ProposeTreaty {
            to: TeamId(0),
            kind: TreatyKind::Peace,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        });
    let (s151, events151) = resolve_turn(&s150, &turn150);
    assert!(
        events151
            .iter()
            .any(|e| matches!(e, legatum_core::Event::CallToArms { .. })),
        "Alliance signing must raise CallToArms for Sparta: {events151:?}"
    );
    let call_id = s151
        .diplomacy
        .as_ref()
        .unwrap()
        .calls
        .iter()
        .find(|c| c.team == TeamId(2) && c.ally == TeamId(0) && c.target == TeamId(1))
        .expect("pending call to Sparta on T151")
        .id;
    let peace_id = s151
        .diplomacy
        .as_ref()
        .unwrap()
        .proposals
        .iter()
        .find(|p| p.kind == TreatyKind::Peace && p.from == TeamId(1) && p.to == TeamId(0))
        .expect("Germany peace proposal on T151")
        .id;

    // Turn 151: Russia sees pending outgoing Call to Sparta, so Russia declines Germany's Peace!
    // Simultaneously Sparta accepts the CallToArms -> after resolve_turn, BOTH are at War with Germany!
    let v151_r = player_view(&s151, PlayerId(0));
    let orders151_r = make_russia().orders(&v151_r);
    assert!(
        orders151_r.iter().any(|o| matches!(
            o,
            Order::RespondToProposal { proposal, accept: false, .. } if *proposal == peace_id
        )),
        "Russia must decline Germany's Peace while CallToArms to Sparta is open on T151: {orders151_r:?}"
    );
    let mut turn151 = common::skip_all_units(&s151);
    turn151.insert(PlayerId(0), orders151_r);
    turn151
        .entry(PlayerId(2))
        .or_default()
        .push(Order::RespondToProposal {
            proposal: call_id,
            accept: true,
            explanation: None,
        });
    let (s152, _) = resolve_turn(&s151, &turn151);
    let d152 = s152.diplomacy.as_ref().unwrap();
    assert!(
        d152.at_war(TeamId(0), TeamId(1)) && d152.at_war(TeamId(2), TeamId(1)),
        "both Russia (caller) and Sparta (ally) must be at War with Germany on T152"
    );

    // 4. Survival-collapse escape control: if Russia's capital is collapsing on T151 under heavy
    //    German siege with no defenders, Russia escapes and accepts Peace.
    let mut s151_collapse = s151.clone();
    s151_collapse.units.retain(|_, u| u.owner != PlayerId(0));
    for c in s151_collapse.cities.values_mut() {
        if c.owner == PlayerId(0) {
            c.hp = 40;
        }
    }
    spawn_unit(&mut s151_collapse, PlayerId(1), UnitKind::Knight, h(5, 8));
    spawn_unit(&mut s151_collapse, PlayerId(1), UnitKind::Knight, h(4, 9));
    spawn_unit(&mut s151_collapse, PlayerId(1), UnitKind::Knight, h(3, 8));
    let v151_col = player_view(&s151_collapse, PlayerId(0));
    let orders151_col = make_russia().orders(&v151_col);
    assert!(
        orders151_col.iter().any(|o| matches!(
            o,
            Order::RespondToProposal { proposal, accept: true, .. } if *proposal == peace_id
        )),
        "collapsing caller must keep survival escape and accept Peace: {orders151_col:?}"
    );
}

#[test]
fn outgoing_trap_alliance_guard_covers_new_wars_and_calls_while_pillar5_keeps_incoming_quotes_untouched()
 {
    use legatum_ai::DealSuggestion;
    use legatum_ai::search::SearchConfig;
    use legatum_core::game::blank_game;
    use legatum_core::state::Map;

    // 4-team setup with mutation-killing baseline control:
    // Team 0 (India, us) and Team 2 (Celts) are BOTH at War with Team 3 (Egypt, 5/6 VP leader),
    // so India strongly wants to propose an Alliance to Celts (`shared_leader_war` +
    // `leader_war_value`). When India is also in an old distant war with Team 1 (Germany) that
    // India wants Peace on, `trap_alliance_offer` must suppress the outgoing Alliance to Celts
    // whether Germany appears in `action.new_wars` (defensive war) or `action.calls` (offensive
    // war), while exempting Victory Holders and `pact.target` even when an open outgoing Peace
    // proposal to Germany already exists!
    #[derive(Clone, Copy)]
    enum GermanyMode {
        AtPeace,
        DefensiveWar,
        OffensiveWar,
        OffensiveWarHoldWithOpenPeace,
        OffensiveWarPactTargetWithOpenPeace,
    }

    let make_state = |mode: GermanyMode, extra_open_peace: bool| {
        let mut setup = GameSetup::all_ai(77);
        setup.width = 34;
        setup.height = 20;
        setup.players.truncate(4);
        setup.players[0].faction = Faction::India;
        setup.players[1].faction = Faction::Germany;
        setup.players[2].faction = Faction::Celts;
        setup.players[3].faction = Faction::Egypt;
        setup.deals = true;
        setup.rule_experiments.vp_target = Some(6);
        let mut s = blank_game(&setup, Map::new(34, 20, Terrain::Grassland));
        let germany_pos = if matches!(
            mode,
            GermanyMode::OffensiveWarHoldWithOpenPeace
                | GermanyMode::OffensiveWarPactTargetWithOpenPeace
        ) {
            // Within NO_REACH (16) of both India (4,8) and Celts (8,12) so Celts is a strong
            // coalition-bloc partner against leader/holder Germany.
            h(16, 8)
        } else {
            h(26, 8)
        };
        for (p, pos) in [(0, h(4, 8)), (1, germany_pos), (2, h(8, 12)), (3, h(16, 4))] {
            let settler = spawn_unit(&mut s, PlayerId(p), UnitKind::Settler, pos);
            rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
        }
        spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(4, 8));
        spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(5, 8));
        spawn_unit(&mut s, PlayerId(1), UnitKind::Spearman, germany_pos);
        spawn_unit(&mut s, PlayerId(2), UnitKind::Spearman, h(8, 12));
        spawn_unit(&mut s, PlayerId(2), UnitKind::Spearman, h(9, 12));
        spawn_unit(&mut s, PlayerId(3), UnitKind::Spearman, h(16, 4));
        spawn_unit(&mut s, PlayerId(3), UnitKind::Spearman, h(17, 4));
        for p in &mut s.players {
            p.gold = 900;
            for i in 0..s.map.tiles.len() {
                p.explored.set(i);
            }
        }
        match mode {
            GermanyMode::OffensiveWarHoldWithOpenPeace => {
                // Germany holds VictoryHold (turns_held=2) while Egypt holds a LONGER VictoryHold
                // (turns_held=5), so `pact.target == Some(TeamId(3))` (NOT Germany!) while
                // `rival_hold_of(v, TeamId(1)).is_some()` is true! That tests the `rival_hold_of`
                // exemption independently of `pact.target`.
                legatum_core::missions::fixture::score(&mut s, PlayerId(1), 6);
                s.vp_holds.insert(TeamId(1), 2);
                legatum_core::missions::fixture::score(&mut s, PlayerId(3), 6);
                s.vp_holds.insert(TeamId(3), 5);
                spawn_unit(&mut s, PlayerId(1), UnitKind::Knight, h(17, 8));
                spawn_unit(&mut s, PlayerId(1), UnitKind::Knight, h(16, 9));
            }
            GermanyMode::OffensiveWarPactTargetWithOpenPeace => {
                // Germany has 5/6 VP (nearest to victory -> pact_target == TeamId(1), no Hold!)
                // with a strong army so India wants Celts as a coalition Alliance partner.
                legatum_core::missions::fixture::score(&mut s, PlayerId(1), 5);
                spawn_unit(&mut s, PlayerId(1), UnitKind::Knight, h(17, 8));
                spawn_unit(&mut s, PlayerId(1), UnitKind::Knight, h(16, 9));
            }
            _ => {
                legatum_core::missions::fixture::score(&mut s, PlayerId(3), 5);
            }
        }
        visibility::update_explored(&mut s);
        let teams = s.teams();
        s.diplomacy.as_mut().unwrap().meet_all(&teams);
        s.turn = 80;
        // In non-Germany-leader modes, both India (0) and Celts (2) are at War with Egypt (3)
        // so Celts Alliance is always strongly valued on baseline (and Egypt is not a Peace-exit
        // trap). In Germany-Hold/pact-target modes, India & Celts are at Peace with Egypt so
        // Germany is the only war in `action.calls`.
        if !matches!(
            mode,
            GermanyMode::OffensiveWarHoldWithOpenPeace
                | GermanyMode::OffensiveWarPactTargetWithOpenPeace
        ) {
            let r03 = relation_mut(&mut s, 0, 3);
            r03.state = RelationState::War;
            r03.effective_turn = 60;
            r03.war_id = Some(6);
            r03.declarers = vec![TeamId(3)];
            let r23 = relation_mut(&mut s, 2, 3);
            r23.state = RelationState::War;
            r23.effective_turn = 60;
            r23.war_id = Some(7);
            r23.declarers = vec![TeamId(3)];
        }
        if !matches!(mode, GermanyMode::AtPeace) {
            let r01 = relation_mut(&mut s, 0, 1);
            r01.state = RelationState::War;
            r01.effective_turn = 50; // old distant war
            r01.war_id = Some(5);
            r01.declarers = vec![if matches!(mode, GermanyMode::DefensiveWar) {
                TeamId(1)
            } else {
                TeamId(0)
            }];
        }
        let open_peace = extra_open_peace
            || matches!(
                mode,
                GermanyMode::OffensiveWarHoldWithOpenPeace
                    | GermanyMode::OffensiveWarPactTargetWithOpenPeace
            );
        if open_peace {
            let ver = s
                .diplomacy
                .as_ref()
                .unwrap()
                .relation(TeamId(0), TeamId(1))
                .unwrap()
                .version;
            s.diplomacy
                .as_mut()
                .unwrap()
                .proposals
                .push(diplomacy::PeaceProposal {
                    settlement: None,
                    explanation: None,
                    id: diplomacy::ProposalId(91),
                    kind: TreatyKind::Peace,
                    from: TeamId(0),
                    to: TeamId(1),
                    proposer: PlayerId(0),
                    created_turn: 79,
                    respond_by: 82,
                    relation_version: ver,
                    gold: 0,
                    gold_per_turn: 0,
                    food_per_turn: 0,
                    resources: Vec::new(),
                    consents: vec![TeamId(0)],
                    needs: vec![TeamId(1)],
                    required_teams: vec![TeamId(0), TeamId(1)],
                });
        }
        s
    };

    let make_india = || {
        ScriptedBrain::with_difficulty(Faction::India, 11, PlayerId(0), AiDifficulty::Normal)
            .with_search(SearchConfig::fast_normal())
    };
    let offers_celts_alliance = |orders: &[Order]| {
        orders.iter().any(|o| {
            matches!(
                o,
                Order::ProposeTreaty {
                    to: TeamId(2),
                    kind: TreatyKind::Alliance,
                    ..
                }
            )
        })
    };

    // 0. Baseline positive control: with no Germany trap war, India DOES emit an outgoing
    //    Alliance offer to Celts! (Proves skipping below is caused strictly by `trap_alliance_offer`.)
    let s_base = make_state(GermanyMode::AtPeace, false);
    let v_base = player_view(&s_base, PlayerId(0));
    let orders_base = make_india().orders(&v_base);
    assert!(
        offers_celts_alliance(&orders_base),
        "baseline control: India must propose Alliance to Celts when no trap war exists: {orders_base:?}"
    );

    // 1. Outgoing trap Alliance via `action.new_wars` (defensive war India wants Peace on) -> skipped!
    let s_def = make_state(GermanyMode::DefensiveWar, false);
    let v_def = player_view(&s_def, PlayerId(0));
    let act_def = v_def
        .diplomacy
        .actions
        .iter()
        .find(|a| {
            matches!(
                a.order,
                Order::ProposeTreaty {
                    to: TeamId(2),
                    kind: TreatyKind::Alliance,
                    ..
                }
            )
        })
        .expect("alliance action");
    assert!(
        act_def
            .new_wars
            .iter()
            .any(|w| w.team == TeamId(2) && w.enemy == TeamId(1))
            && !act_def
                .calls
                .iter()
                .any(|w| w.team == TeamId(2) && w.enemy == TeamId(1)),
        "defensive war must appear in action.new_wars only"
    );
    let orders_def = make_india().orders(&v_def);
    assert!(
        !offers_celts_alliance(&orders_def),
        "outgoing trap Alliance via new_wars must be skipped: {orders_def:?}"
    );

    // 2. Outgoing trap Alliance via `action.calls` (offensive war India wants Peace on) -> skipped!
    let s_off = make_state(GermanyMode::OffensiveWar, false);
    let v_off = player_view(&s_off, PlayerId(0));
    let act_off = v_off
        .diplomacy
        .actions
        .iter()
        .find(|a| {
            matches!(
                a.order,
                Order::ProposeTreaty {
                    to: TeamId(2),
                    kind: TreatyKind::Alliance,
                    ..
                }
            )
        })
        .expect("alliance action");
    assert!(
        act_off
            .calls
            .iter()
            .any(|w| w.team == TeamId(2) && w.enemy == TeamId(1))
            && !act_off
                .new_wars
                .iter()
                .any(|w| w.team == TeamId(2) && w.enemy == TeamId(1)),
        "offensive war must appear in action.calls only"
    );
    let orders_off = make_india().orders(&v_off);
    assert!(
        !offers_celts_alliance(&orders_off),
        "outgoing trap Alliance via calls must be skipped: {orders_off:?}"
    );

    // 3. Pillar 5 invariant: incoming Alliance quote (`suggest_deal_gold`) from Celts (human) is
    //    100% UNTOUCHED even while India privately wants Peace with Germany and has an open
    //    outgoing Peace proposal to Germany!
    let s_open_peace = make_state(GermanyMode::OffensiveWar, true);
    let v_open_peace = player_view(&s_open_peace, PlayerId(0));
    let quote_with_peace =
        make_india().suggest_deal_gold(&v_open_peace, TeamId(2), TreatyKind::Alliance, 0, 500, 500);
    let quote_without_peace =
        make_india().suggest_deal_gold(&v_off, TeamId(2), TreatyKind::Alliance, 0, 500, 500);
    assert_eq!(
        quote_with_peace, quote_without_peace,
        "incoming human Alliance quote must not depend on private wants_peace or outgoing Peace"
    );
    assert!(
        matches!(quote_with_peace, DealSuggestion::Accepted { .. }),
        "incoming Alliance from Celts against leader Egypt must remain accepted: {quote_with_peace:?}"
    );

    // 4. VictoryHold exemption WITH an open outgoing Peace proposal to Germany: removing
    //    `rival_hold_of` from `trap_alliance_offer` would see the open Peace proposal and block
    //    every partner whose `action.calls` includes Germany (both Celts and Egypt); with the
    //    exemption intact, India STILL proposes an Alliance!
    let offers_anti_germany_alliance = |orders: &[Order]| {
        orders.iter().any(|o| {
            matches!(
                o,
                Order::ProposeTreaty {
                    to: TeamId(2) | TeamId(3),
                    kind: TreatyKind::Alliance,
                    ..
                }
            )
        })
    };
    let s_hold = make_state(GermanyMode::OffensiveWarHoldWithOpenPeace, false);
    let v_hold = player_view(&s_hold, PlayerId(0));
    assert!(
        v_hold
            .standings
            .iter()
            .any(|st| st.team == TeamId(1) && st.victory_hold.is_some()),
        "Germany must have an active VictoryHold"
    );
    assert_ne!(
        v_hold.diplomacy.pact.as_ref().map(|p| p.target),
        Some(TeamId(1)),
        "pact.target must be Egypt (longer hold), testing rival_hold_of independently of pact.target"
    );
    let orders_hold = make_india().orders(&v_hold);
    assert!(
        offers_celts_alliance(&orders_hold),
        "Alliance against a Victory Hold holder must not be blocked even with an open Peace offer: {orders_hold:?}"
    );

    // 5. `pact.target` exemption WITH an open outgoing Peace proposal to Germany (and NO Hold):
    //    removing `pact_target == Some(enemy)` from `trap_alliance_offer` would see the open
    //    Peace proposal and block both Celts and Egypt; with the exemption intact, India STILL
    //    proposes an Alliance!
    let s_pact = make_state(GermanyMode::OffensiveWarPactTargetWithOpenPeace, false);
    let v_pact = player_view(&s_pact, PlayerId(0));
    assert_eq!(
        v_pact.diplomacy.pact.as_ref().map(|p| p.target),
        Some(TeamId(1)),
        "Germany must be pact.target (without VictoryHold)"
    );
    assert!(
        v_pact
            .standings
            .iter()
            .all(|st| st.team != TeamId(1) || st.victory_hold.is_none()),
        "Germany must not hold victory in the pact.target-only exemption test"
    );
    let orders_pact = make_india().orders(&v_pact);
    assert!(
        offers_anti_germany_alliance(&orders_pact),
        "Alliance against pact.target must not be blocked even with an open Peace offer: {orders_pact:?}"
    );
}

#[test]
fn offensive_call_to_arms_declined_when_unreachable_and_accepted_with_ground_or_air_reach() {
    use legatum_ai::search::SearchConfig;
    use legatum_core::game::blank_game;
    use legatum_core::state::{Aircraft, Map};

    // Team 0 (India, us) is allied with Team 1 (Sparta, caller). Sparta declared war on Team 2
    // (Germany, leader with 8 VP so call_value is strongly positive!) and sent a CallToArms to
    // India. A mountain wall blocks all ground paths between India and Germany unless opened.
    let make_call_state = |open_pass: bool, give_bomber: bool| {
        let mut setup = GameSetup::all_ai(77);
        setup.width = 24;
        setup.height = 14;
        setup.players.truncate(3);
        setup.players[0].faction = Faction::India;
        setup.players[1].faction = Faction::Sparta;
        setup.players[2].faction = Faction::Germany;
        setup.deals = true;
        setup.rule_experiments.vp_target = Some(6);
        let mut map = Map::new(24, 14, Terrain::Grassland);
        if !open_pass {
            for r in 0..14 {
                if let Some(i) = map.index(h(9, r)) {
                    map.tiles[i].terrain = Terrain::Mountains;
                }
            }
        }
        let mut s = blank_game(&setup, map);
        for (p, pos) in [(0, h(5, 7)), (1, h(16, 11)), (2, h(12, 7))] {
            let settler = spawn_unit(&mut s, PlayerId(p), UnitKind::Settler, pos);
            rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
        }
        // Give India combat units and Sparta a strong army so odds are favorable (>80%).
        spawn_unit(&mut s, PlayerId(0), UnitKind::Pikeman, h(6, 7));
        spawn_unit(&mut s, PlayerId(0), UnitKind::Pikeman, h(6, 6));
        spawn_unit(&mut s, PlayerId(1), UnitKind::Pikeman, h(15, 10));
        // Place a Spartan spotter within sight radius (2) of Germany's city h(12, 7) so shared
        // Alliance vision gives India legal air-strike visibility on the target city.
        spawn_unit(&mut s, PlayerId(1), UnitKind::Pikeman, h(13, 8));
        spawn_unit(&mut s, PlayerId(2), UnitKind::Pikeman, h(12, 7));
        if give_bomber {
            let base_city = s
                .cities
                .values()
                .find(|c| c.owner == PlayerId(0))
                .unwrap()
                .id;
            // Dist from (5,7) to (12,7) is 7 <= Bomber range 8.
            let aid = legatum_core::UnitId(900);
            s.aircraft.push(Aircraft {
                id: aid,
                kind: UnitKind::Bomber,
                city: base_city,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
        }
        for p in &mut s.players {
            p.gold = 500;
            for i in 0..s.map.tiles.len() {
                p.explored.set(i);
            }
        }
        // Put Germany on a Victory Hold so `call_value` is strongly positive EVEN without ground
        // reach (testing that D4c specifically gates unreachable calls on `can_strike_war_target`!).
        legatum_core::missions::fixture::score(&mut s, PlayerId(2), 6);
        s.vp_holds.insert(TeamId(2), 2);
        visibility::update_explored(&mut s);
        let teams = s.teams();
        s.diplomacy.as_mut().unwrap().meet_all(&teams);
        s.turn = 90;
        {
            let r01 = relation_mut(&mut s, 0, 1);
            r01.state = RelationState::Alliance;
            r01.effective_turn = 50;
            r01.version = 2;
        }
        {
            let r12 = relation_mut(&mut s, 1, 2);
            r12.state = RelationState::War;
            r12.effective_turn = 89;
            r12.war_id = Some(4);
            r12.declarers = vec![TeamId(1)];
            r12.version = 2;
        }
        let call_id = diplomacy::ProposalId(300);
        s.diplomacy
            .as_mut()
            .unwrap()
            .calls
            .push(diplomacy::WarCall {
                id: call_id,
                team: TeamId(0),
                ally: TeamId(1),
                target: TeamId(2),
                created_turn: 90,
                respond_by: 91,
                alliance_version: 2,
                war_version: 2,
            });
        (s, call_id)
    };

    let answer_of = |s: &GameState, call_id: diplomacy::ProposalId| {
        let v = player_view(s, PlayerId(0));
        let mut brain =
            ScriptedBrain::with_difficulty(Faction::India, 13, PlayerId(0), AiDifficulty::Normal)
                .with_search(SearchConfig::fast_normal());
        let orders = brain.orders(&v);
        orders
            .into_iter()
            .find_map(|o| match o {
                Order::RespondToProposal {
                    proposal, accept, ..
                } if proposal == call_id => Some(accept),
                _ => None,
            })
            .expect("must answer call to arms")
    };

    // 1. Blocked by Mountains, no air -> DECLINED!
    let (s_blocked, cid1) = make_call_state(false, false);
    assert!(
        !answer_of(&s_blocked, cid1),
        "unreachable offensive CallToArms must be declined on Normal"
    );

    // 2. Open ground path -> ACCEPTED!
    let (s_ground, cid2) = make_call_state(true, false);
    assert!(
        answer_of(&s_ground, cid2),
        "ground-reachable offensive CallToArms must be accepted on Normal"
    );

    // 3. Blocked by Mountains, Bomber in range of visible enemy city (shared alliance sight!) -> ACCEPTED!
    let (s_air, cid3) = make_call_state(false, true);
    assert!(
        answer_of(&s_air, cid3),
        "air-reachable offensive CallToArms (Bomber in range) must be accepted on Normal"
    );
}

#[test]
fn quick_alliance_exit_save_reload_replan_quote_parity_and_monotonicity() {
    use legatum_ai::DealSuggestion;
    use legatum_core::diplomacy::{Agreement, SecurityTreaty};
    use legatum_core::game::blank_game;
    use legatum_core::state::Map;

    let build_game = || {
        let mut setup = GameSetup::all_ai(88);
        setup.width = 32;
        setup.height = 20;
        setup.players.truncate(3);
        setup.players[0].faction = Faction::Germany;
        setup.players[1].faction = Faction::Rome;
        setup.players[2].faction = Faction::Sparta;
        setup.deals = true;
        let mut s = blank_game(&setup, Map::new(32, 20, Terrain::Grassland));
        for (p, pos) in [(0, h(4, 10)), (1, h(12, 10)), (2, h(22, 10))] {
            let settler = spawn_unit(&mut s, PlayerId(p), UnitKind::Settler, pos);
            rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
        }
        // Connect P0 and P1 by road so Deals quotes can transfer Gold.
        roads::connect(&mut s.map, h(4, 10), &[h(12, 10)]);
        for p in &mut s.players {
            p.gold = 999;
            for i in 0..s.map.tiles.len() {
                p.explored.set(i);
            }
        }
        let teams = s.teams();
        s.diplomacy.as_mut().unwrap().meet_all(&teams);
        // Active Alliance between Team 0 and Team 1 started on Turn 30 (`protected_until = 40`);
        // both are at War with Team 2 so a normal re-Alliance is strongly desired.
        s.turn = 40;
        {
            let r01 = relation_mut(&mut s, 0, 1);
            r01.state = RelationState::Alliance;
            r01.effective_turn = 30;
            r01.version = 2;
            r01.security = Some(SecurityTreaty {
                id: 1,
                started_turn: 30,
                protected_until: 40,
                coalition_target: None,
            });
        }
        for (a, b) in [(0, 2), (1, 2)] {
            let r = relation_mut(&mut s, a, b);
            r.state = RelationState::War;
            r.effective_turn = 32;
            r.war_id = Some(1);
            r.declarers = vec![TeamId(2)];
        }
        visibility::update_explored(&mut s);
        s
    };

    let mut s40 = build_game();
    // Make started_turn = 31 (protected_until = 41) so breaking on T40 resolves at T41
    // with duration = 10t => exact 100% weight => -30 penalty (+300g).
    {
        let r01 = relation_mut(&mut s40, 0, 1);
        r01.effective_turn = 31;
        r01.security.as_mut().unwrap().started_turn = 31;
        r01.security.as_mut().unwrap().protected_until = 41;
    }
    let mut brain =
        ScriptedBrain::with_difficulty(Faction::Germany, 42, PlayerId(0), AiDifficulty::Normal);
    let _ = brain.orders(&player_view(&s40, PlayerId(0)));

    let mut ord40 = common::skip_all_units(&s40);
    ord40
        .entry(PlayerId(1))
        .or_default()
        .push(Order::BreakTreaty {
            with: TeamId(0),
            agreement: Agreement::Security,
        });
    let (s41, events41) = resolve_turn(&s40, &ord40);
    assert!(
        !events41
            .iter()
            .any(|e| matches!(e, Event::AllianceBetrayed { .. })),
        "leaving at effective_turn == protected_until must be a free clean exit"
    );

    // Turn 41 (immediately after drop):
    // 1. Quote BEFORE calling `orders` AND live `orders` both reconcile 40 -> 41 identically.
    //    Check on a view where hysteresis does not mask the score term (e.g., an active prior
    //    Peace truce guarantee_until >= effective_turn + PEACE_TRUCE_TURNS) so quote == live
    //    immediately on the turn after the drop!
    let mut s41_no_hyst = s41.clone();
    relation_mut(&mut s41_no_hyst, 0, 1).guarantee_until = 41 + diplomacy::PEACE_TRUCE_TURNS;
    let v41_nh = player_view(&s41_no_hyst, PlayerId(0));
    let clean_ctrl =
        ScriptedBrain::with_difficulty(Faction::Germany, 42, PlayerId(0), AiDifficulty::Normal);
    let quote_clean_t41 =
        clean_ctrl.suggest_deal_gold(&v41_nh, TeamId(1), TreatyKind::Alliance, 0, 999, 999);
    let quote_before_orders =
        brain.suggest_deal_gold(&v41_nh, TeamId(1), TreatyKind::Alliance, 0, 999, 999);
    let (
        DealSuggestion::Accepted { gold: q_clean, .. },
        DealSuggestion::Accepted { gold: q_pen, .. },
    ) = (&quote_clean_t41, &quote_before_orders)
    else {
        panic!(
            "expected accepted Alliance quotes on T41 (no hyst): clean={quote_clean_t41:?}, pen={quote_before_orders:?}"
        );
    };
    let (q_clean, q_pen) = (*q_clean, *q_pen);
    assert_eq!(
        q_pen,
        q_clean + 300,
        "Turn-41 quote BEFORE orders() must already include the exact -30 (+300g) quick-exit penalty"
    );

    // Verify live acceptance parity on Turn 41 immediately after drop (before orders()):
    // accept at `q_pen`, decline at `q_pen - 1` with visible quick-exit reason.
    let mut s41_prop_ok = s41_no_hyst.clone();
    let pid_ok = ProposalId(701);
    let ver = s41_prop_ok
        .diplomacy
        .as_ref()
        .unwrap()
        .relation(TeamId(0), TeamId(1))
        .unwrap()
        .version;
    s41_prop_ok
        .diplomacy
        .as_mut()
        .unwrap()
        .proposals
        .push(diplomacy::PeaceProposal {
            settlement: None,
            explanation: None,
            id: pid_ok,
            kind: TreatyKind::Alliance,
            from: TeamId(1),
            to: TeamId(0),
            proposer: PlayerId(1),
            created_turn: 41,
            respond_by: 43,
            relation_version: ver,
            gold: q_pen,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
            consents: vec![TeamId(1)],
            needs: vec![TeamId(0)],
            required_teams: vec![TeamId(1), TeamId(0)],
        });
    let mut brain_ok = brain.rollout_copy();
    let orders_ok = brain_ok.orders(&player_view(&s41_prop_ok, PlayerId(0)));
    assert!(orders_ok.iter().any(|o| matches!(
        o,
        Order::RespondToProposal { proposal, accept: true, .. } if *proposal == pid_ok
    )));

    let mut s41_prop_short = s41_prop_ok.clone();
    s41_prop_short.diplomacy.as_mut().unwrap().proposals[0].gold = q_pen - 1;
    let mut brain_short = brain.rollout_copy();
    let orders_short = brain_short.orders(&player_view(&s41_prop_short, PlayerId(0)));
    let declined_explanation = orders_short
        .iter()
        .find_map(|o| match o {
            Order::RespondToProposal {
                proposal,
                accept: false,
                explanation,
            } if *proposal == pid_ok => explanation.as_ref(),
            _ => None,
        })
        .expect("q_pen - 1 must be declined on T41");
    assert!(
        declined_explanation
            .reasons
            .iter()
            .any(|r| r == "Left a recent Alliance early: -30"),
        "declined explanation must expose the quick-exit score term: {declined_explanation:?}"
    );

    // 2. Normal Turn 41 (with 5-turn cooldown active): double same-turn replan must NOT double-count!
    let v41 = player_view(&s41, PlayerId(0));
    assert_eq!(
        brain.suggest_deal_gold(&v41, TeamId(1), TreatyKind::Alliance, 0, 999, 999),
        DealSuggestion::Refused { reason: None },
        "5-turn Alliance exit hysteresis stays unchanged on T41"
    );
    let _ = brain.orders(&v41);
    let _ = brain.orders(&v41); // Second same-turn replan via planning_campaigns!
    let quote_after_double_replan =
        brain.suggest_deal_gold(&v41_nh, TeamId(1), TreatyKind::Alliance, 0, 999, 999);
    assert_eq!(
        quote_after_double_replan,
        DealSuggestion::Accepted {
            gold: q_pen,
            affordable: true,
        },
        "double same-turn replan must never double-count quick-exit penalty"
    );

    // 3. Mid-cooldown save/reload round-trip at Turn 42 + legacy old-save load compatibility.
    let (s42, _) = resolve_turn(&s41, &common::skip_all_units(&s41));
    let _ = brain.orders(&player_view(&s42, PlayerId(0)));
    let saved_json = serde_json::to_value(brain.opponent_memory().unwrap()).unwrap();

    // Legacy save (strip all new PlanMemory fields) must load cleanly without false incidents.
    let mut legacy_json = saved_json.clone();
    let plan_obj = legacy_json["campaigns"]["plan"].as_object_mut().unwrap();
    for key in [
        "prev_allies",
        "prev_side",
        "self_broke_allies",
        "prev_city_counts",
        "prev_was_leader",
        "last_seen_turn",
        "quick_alliance_exits",
    ] {
        plan_obj.remove(key);
    }
    let mut legacy_loaded =
        ScriptedBrain::with_difficulty(Faction::Germany, 42, PlayerId(0), AiDifficulty::Normal);
    legacy_loaded.restore_opponent_memory(serde_json::from_value(legacy_json).unwrap());

    let mut reloaded =
        ScriptedBrain::with_difficulty(Faction::Germany, 42, PlayerId(0), AiDifficulty::Normal);
    reloaded.restore_opponent_memory(serde_json::from_value(saved_json).unwrap());

    // Advance turn-by-turn through cooldown to Turn 46 (effective_turn 41 + 5).
    let mut cur = s42;
    for _ in 0..4 {
        let (next, _) = resolve_turn(&cur, &common::skip_all_units(&cur));
        cur = next;
        let v = player_view(&cur, PlayerId(0));
        let _ = reloaded.orders(&v);
        let _ = legacy_loaded.orders(&v);
    }
    assert_eq!(cur.turn, 46);
    let v46 = player_view(&cur, PlayerId(0));
    let quote_reloaded_46 =
        reloaded.suggest_deal_gold(&v46, TeamId(1), TreatyKind::Alliance, 0, 999, 999);
    let quote_legacy_46 =
        legacy_loaded.suggest_deal_gold(&v46, TeamId(1), TreatyKind::Alliance, 0, 999, 999);
    let (
        DealSuggestion::Accepted {
            gold: q_reloaded, ..
        },
        DealSuggestion::Accepted { gold: q_legacy, .. },
    ) = (&quote_reloaded_46, &quote_legacy_46)
    else {
        panic!(
            "expected accepted post-cooldown Alliance quotes on T46: reloaded={quote_reloaded_46:?}, legacy={quote_legacy_46:?}"
        );
    };
    let (q_reloaded, q_legacy) = (*q_reloaded, *q_legacy);
    assert_eq!(
        q_reloaded,
        q_legacy + 300,
        "mid-cooldown save/reload must preserve the -30 (+300g) penalty after cooldown expires"
    );

    // 4. Full -999..=999 Gold monotonicity on live Turn-46 proposals with quick-exit penalty.
    let mut prev_accepted = false;
    let mut first_accept = None;
    for gold in -999..=999 {
        let check = gold == -999
            || gold == 0
            || gold == 999
            || gold % 50 == 0
            || (gold - q_reloaded).abs() <= 5;
        if !check {
            continue;
        }
        let mut s_probe = cur.clone();
        let pid = ProposalId(800);
        let ver46 = s_probe
            .diplomacy
            .as_ref()
            .unwrap()
            .relation(TeamId(0), TeamId(1))
            .unwrap()
            .version;
        s_probe
            .diplomacy
            .as_mut()
            .unwrap()
            .proposals
            .push(diplomacy::PeaceProposal {
                settlement: None,
                explanation: None,
                id: pid,
                kind: TreatyKind::Alliance,
                from: TeamId(1),
                to: TeamId(0),
                proposer: PlayerId(1),
                created_turn: 46,
                respond_by: 48,
                relation_version: ver46,
                gold,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: Vec::new(),
                consents: vec![TeamId(1)],
                needs: vec![TeamId(0)],
                required_teams: vec![TeamId(1), TeamId(0)],
            });
        let mut probe_brain = reloaded.rollout_copy();
        let orders = probe_brain.orders(&player_view(&s_probe, PlayerId(0)));
        let accepted = orders.iter().any(|o| {
            matches!(
                o,
                Order::RespondToProposal { proposal, accept: true, .. } if *proposal == pid
            )
        });
        assert!(
            !prev_accepted || accepted,
            "monotonicity violation at gold={gold} after earlier accept (quote={q_reloaded})"
        );
        if accepted && first_accept.is_none() {
            first_accept = Some(gold);
        }
        prev_accepted = accepted;
    }
    assert_eq!(
        first_accept,
        Some(q_reloaded),
        "live Turn-46 acceptance threshold must match suggest_deal_gold exactly"
    );

    // 5. Live resolve_turn confirmation: partner submits `q_reloaded` on T46 -> accepted on T47!
    let mut ord46 = common::skip_all_units(&cur);
    ord46
        .entry(PlayerId(1))
        .or_default()
        .push(Order::ProposeTreaty {
            to: TeamId(0),
            kind: TreatyKind::Alliance,
            gold: q_reloaded,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        });
    let (s47, _) = resolve_turn(&cur, &ord46);
    let v47 = player_view(&s47, PlayerId(0));
    let pid47 = v47
        .diplomacy
        .proposals
        .iter()
        .find(|p| p.kind == TreatyKind::Alliance && p.from == TeamId(1))
        .expect("pending T47 Alliance offer")
        .id;
    let orders47 = reloaded.orders(&v47);
    assert!(
        orders47.iter().any(|o| matches!(
            o,
            Order::RespondToProposal { proposal, accept: true, .. } if *proposal == pid47
        )),
        "live T47 answer must accept the T46 quoted Gold ({q_reloaded}g): {orders47:?}"
    );
}

#[test]
fn quick_alliance_exit_self_break_in_live_orders_carries_no_penalty() {
    use legatum_ai::DealSuggestion;
    use legatum_core::diplomacy::{Agreement, SecurityTreaty};
    use legatum_core::game::blank_game;
    use legatum_core::state::Map;

    // Live end-to-end test for `ScriptedBrain::finish_logged` -> `note_self_broke_allies(&orders)`:
    // Team 0 (Germany) itself emits `BreakTreaty(Security)` against Team 1 (Rome) on Turn 40
    // because their Alliance's coalition target (Team 2) has lapsed (`coalition_pressure == 0`).
    // Neither side is leader, neither loses a city, and the Alliance duration at T41 is 10 turns
    // (100% penalty weight if misattributed). After `resolve_turn`, Team 0's Turn-41 quote MUST
    // match a clean control brain with zero penalty (fails with +300g penalty if
    // `note_self_broke_allies` is removed from `finish_logged`).
    let mut setup = GameSetup::all_ai(43);
    setup.width = 32;
    setup.height = 20;
    setup.players.truncate(3);
    setup.players[0].faction = Faction::Germany;
    setup.players[1].faction = Faction::Rome;
    setup.players[2].faction = Faction::Sparta;
    setup.deals = true;
    let mut s40 = blank_game(&setup, Map::new(32, 20, Terrain::Grassland));
    for (p, pos) in [(0, h(4, 10)), (1, h(12, 10)), (2, h(22, 10))] {
        let settler = spawn_unit(&mut s40, PlayerId(p), UnitKind::Settler, pos);
        rules::cities::found_city(&mut s40, settler, &mut vec![]).unwrap();
    }
    roads::connect(&mut s40.map, h(4, 10), &[h(12, 10)]);
    for p in &mut s40.players {
        p.gold = 999;
        for i in 0..s40.map.tiles.len() {
            p.explored.set(i);
        }
    }
    let teams = s40.teams();
    s40.diplomacy.as_mut().unwrap().meet_all(&teams);
    s40.turn = 40;
    {
        let r01 = relation_mut(&mut s40, 0, 1);
        r01.state = RelationState::Alliance;
        r01.effective_turn = 31;
        r01.version = 2;
        r01.security = Some(SecurityTreaty {
            id: 1,
            started_turn: 31,
            // Free BreakTreaty on Turn 40 (`turn >= protected_until`), duration 10t at T41.
            protected_until: 40,
            coalition_target: Some(TeamId(2)),
        });
    }
    visibility::update_explored(&mut s40);

    let mut brain =
        ScriptedBrain::with_difficulty(Faction::Germany, 43, PlayerId(0), AiDifficulty::Normal);
    let orders40 = brain.orders(&player_view(&s40, PlayerId(0)));
    assert!(
        orders40.iter().any(|o| matches!(
            o,
            Order::BreakTreaty {
                with: TeamId(1),
                agreement: Agreement::Security,
            }
        )),
        "expected Germany's live orders() to emit BreakTreaty(Security) on lapsed coalition target: {orders40:?}"
    );

    let mut turn40 = common::skip_all_units(&s40);
    turn40.insert(PlayerId(0), orders40);
    let (mut s41, _) = resolve_turn(&s40, &turn40);
    assert_eq!(
        s41.diplomacy
            .as_ref()
            .unwrap()
            .relation(TeamId(0), TeamId(1))
            .unwrap()
            .state,
        RelationState::Peace,
        "self-issued BreakTreaty(Security) must transition Team 0 and Team 1 to Peace on T41"
    );

    // Clear the 5-turn exit hysteresis on a Turn-41 quote view (same pattern as the parity test)
    // and ensure a shared war gives an affordable positive/small Alliance quote on both brains.
    relation_mut(&mut s41, 0, 1).guarantee_until = 41 + diplomacy::PEACE_TRUCE_TURNS;
    for (a, b) in [(0, 2), (1, 2)] {
        let r = relation_mut(&mut s41, a, b);
        r.state = RelationState::War;
        r.effective_turn = 35;
        r.war_id = Some(9);
        r.declarers = vec![TeamId(2)];
    }
    let v41 = player_view(&s41, PlayerId(0));
    let clean_ctrl =
        ScriptedBrain::with_difficulty(Faction::Germany, 43, PlayerId(0), AiDifficulty::Normal);
    let quote_clean =
        clean_ctrl.suggest_deal_gold(&v41, TeamId(1), TreatyKind::Alliance, 0, 999, 999);
    let quote_self = brain.suggest_deal_gold(&v41, TeamId(1), TreatyKind::Alliance, 0, 999, 999);
    assert!(
        matches!(quote_clean, DealSuggestion::Accepted { .. }),
        "expected accepted baseline Alliance quote on T41, got {quote_clean:?}"
    );
    assert_eq!(
        quote_self, quote_clean,
        "AI's own BreakTreaty(Security) recorded in finish_logged must carry zero quick-exit penalty on T41"
    );
}

/// An ally's betrayal that its own units held up (#4136) leaves the Alliance standing, so the AI
/// remembers no early exit (#3937). The same ally leaving for good is remembered.
#[test]
fn a_betrayal_held_up_by_units_inside_is_not_remembered_as_an_early_exit() {
    use legatum_core::diplomacy::{Agreement, SecurityTreaty};
    let mut setup = GameSetup::all_ai(88);
    setup.width = 32;
    setup.height = 20;
    setup.players.truncate(3);
    let map = legatum_core::state::Map::new(32, 20, Terrain::Grassland);
    let mut s = legatum_core::game::blank_game(&setup, map);
    for (p, at) in [(0, h(4, 10)), (1, h(12, 10)), (2, h(22, 10))] {
        let settler = spawn_unit(&mut s, PlayerId(p), UnitKind::Settler, at);
        rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
        s.player_mut(PlayerId(p)).gold = 999;
    }
    let teams = s.teams();
    s.diplomacy.as_mut().unwrap().meet_all(&teams);
    s.turn = 40;
    let r = relation_mut(&mut s, 0, 1);
    r.state = RelationState::Alliance;
    r.security = Some(SecurityTreaty {
        id: 1,
        started_turn: 38,
        protected_until: 48,
        coalition_target: None,
    });
    // Beside the first ring of player 0's city, one step from its land.
    let unit = spawn_unit(&mut s, PlayerId(1), UnitKind::Spearman, h(6, 10));
    let march = Order::MoveUnit { unit, to: h(5, 10) };
    let betray = Order::DeclareWar {
        against: TeamId(0),
        breach: true,
    };
    let leave = Order::BreakTreaty {
        with: TeamId(0),
        agreement: Agreement::Security,
    };
    for (orders, remembered) in [(vec![betray, march], false), (vec![leave], true)] {
        assert_valid(&s, PlayerId(1), &orders);
        let normal = AiDifficulty::Normal;
        let mut brain = ScriptedBrain::with_difficulty(Faction::Germany, 42, PlayerId(0), normal);
        // The AI's turn only fills its memory: its own orders are left out of the game.
        brain.orders(&player_view(&s, PlayerId(0)));
        let mut turn = common::skip_all_units(&s);
        turn.insert(PlayerId(1), orders);
        let (next, _) = resolve_turn(&s, &turn);
        brain.orders(&player_view(&next, PlayerId(0)));
        let memory = serde_json::to_value(brain.opponent_memory().unwrap()).unwrap();
        let plan = &memory["campaigns"]["plan"];
        let d = next.diplomacy.as_ref().unwrap();
        let allied = d.relation(TeamId(0), TeamId(1)).unwrap().state == RelationState::Alliance;
        assert_eq!(allied, !remembered);
        assert_eq!(d.betrayals.is_empty(), !remembered);
        assert_eq!(
            plan.get("quick_alliance_exits").is_some(),
            remembered,
            "{plan}"
        );
    }
}

#[test]
fn d2_pre_hold_9vp_leader_peace_premium_blocks_free_peace_and_clears_monotonically_with_tribute() {
    use legatum_ai::DealSuggestion;
    use legatum_ai::search::SearchConfig;
    use legatum_core::game::blank_game;
    use legatum_core::missions::{HELD_FROM, Slot};
    use legatum_core::state::Map;

    // 3-empire Deals game where Team 0 (Byzantium) is actively fighting Team 2 (Athens, 9/10 VP,
    // pre-Hold) in a 20-turn-old war (past fresh-war window) while Team 1 (Germany, also 9/10 VP,
    // lower TeamId so the routed plan focuses on Team 1) presses Team 0's southern city
    // (`endangered() == true`, healthy HP so `!collapsing()` and `!endangered_by(Team 2)`).
    // Without D2, `peace_terms(Team 2)` is +21 (free Peace accepted); with D2 (-30), free Peace
    // is refused while substantial tribute clears monotonically across -999..=999 Gold.
    // Build the 3-empire fixture with a configurable position for Team 0's forward Spearman so we
    // can test BOTH hidden-position Pillar 5 quote invariance (`h(13,8)` vs `h(14,8)`, both absent
    // from Team 2's view) AND the proposer-visible positive control (`h(18,8)`, present in Team
    // 2's view, within unobstructed CITY_SIGHT=3 of Team 2's city at `h(20,8)`).
    let build_state = |forward_spearman_pos: Hex| {
        let mut setup = GameSetup::all_ai(88);
        setup.width = 34;
        setup.height = 20;
        setup.players.truncate(3);
        setup.players[0].faction = Faction::Byzantium;
        setup.players[1].faction = Faction::Germany;
        setup.players[2].faction = Faction::Athens;
        setup.deals = true;
        let mut s = blank_game(&setup, Map::new(34, 20, Terrain::Grassland));
        for (p, pos) in [
            (0, h(4, 8)),
            (0, h(4, 15)),
            (1, h(16, 15)),
            (1, h(22, 15)),
            (2, h(20, 8)),
            (2, h(26, 8)),
        ] {
            let settler = spawn_unit(&mut s, PlayerId(p), UnitKind::Settler, pos);
            rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
        }
        spawn_unit(
            &mut s,
            PlayerId(0),
            UnitKind::Spearman,
            forward_spearman_pos,
        );
        spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h(4, 8));
        spawn_unit(&mut s, PlayerId(1), UnitKind::Knight, h(7, 15));
        spawn_unit(&mut s, PlayerId(1), UnitKind::Knight, h(8, 15));
        spawn_unit(&mut s, PlayerId(2), UnitKind::Spearman, h(20, 8));
        spawn_unit(&mut s, PlayerId(2), UnitKind::Spearman, h(26, 8));
        for c in s.cities.values_mut().filter(|c| c.owner == PlayerId(2)) {
            c.buildings.insert(BuildingKind::Walls);
        }
        for p in &mut s.players {
            p.gold = 999;
            for i in 0..s.map.tiles.len() {
                p.explored.set(i);
            }
        }
        let give_vp = |state: &mut GameState, player: PlayerId, vp: u32| {
            let early = Slot::all().filter(|sl| sl.chapter < HELD_FROM).count() as u32;
            legatum_core::missions::fixture::score(state, player, vp.min(early));
            let rec = state
                .player(player)
                .missions
                .values()
                .next()
                .expect("mission record")
                .clone();
            for sl in Slot::all()
                .filter(|sl| sl.held())
                .take(vp.saturating_sub(early) as usize)
            {
                state
                    .player_mut(player)
                    .missions
                    .insert(sl.key(), rec.clone());
            }
        };
        give_vp(&mut s, PlayerId(1), 9);
        give_vp(&mut s, PlayerId(2), 9);
        s.fought.extend([TeamId(0), TeamId(1), TeamId(2)]);
        visibility::update_explored(&mut s);
        let teams = s.teams();
        s.diplomacy.as_mut().unwrap().meet_all(&teams);
        s.turn = 140;
        {
            let r01 = relation_mut(&mut s, 0, 1);
            r01.state = RelationState::War;
            r01.effective_turn = 120;
            r01.war_id = Some(1);
            r01.declarers = vec![TeamId(1)];
        }
        {
            let r02 = relation_mut(&mut s, 0, 2);
            r02.state = RelationState::War;
            r02.effective_turn = 120; // age 20 (fresh-war penalty expired)
            r02.war_id = Some(2);
            r02.declarers = vec![TeamId(2)];
        }
        s
    };

    let make_normal = || {
        ScriptedBrain::with_difficulty(Faction::Byzantium, 19, PlayerId(0), AiDifficulty::Normal)
            .with_search(SearchConfig::fast_normal())
    };

    // 0. Pillar 5 hidden-troop regression: moving Team 0's forward Spearman from h(13,8) to
    //    h(14,8) (absent from Team 2's PlayerView in BOTH positions) MUST keep Team 2's Peace
    //    quote identical (0g -> 0g, zero fog leak!).
    let s_hidden_a = build_state(h(13, 8));
    let s_hidden_b = build_state(h(14, 8));
    assert!(
        !player_view(&s_hidden_a, PlayerId(2))
            .units
            .iter()
            .any(|u| u.owner == PlayerId(0)),
        "precondition: Team 0 Spearman at h(13,8) must be hidden from Team 2"
    );
    assert!(
        !player_view(&s_hidden_b, PlayerId(2))
            .units
            .iter()
            .any(|u| u.owner == PlayerId(0)),
        "precondition: Team 0 Spearman at h(14,8) must be hidden from Team 2"
    );
    let q_hidden_a = make_normal().suggest_deal_gold(
        &player_view(&s_hidden_a, PlayerId(0)),
        TeamId(2),
        TreatyKind::Peace,
        0,
        999,
        999,
    );
    let q_hidden_b = make_normal().suggest_deal_gold(
        &player_view(&s_hidden_b, PlayerId(0)),
        TeamId(2),
        TreatyKind::Peace,
        0,
        999,
        999,
    );
    assert_eq!(
        q_hidden_a, q_hidden_b,
        "moving a hidden own troop must not change Peace quote (Pillar 5): {q_hidden_a:?} vs {q_hidden_b:?}"
    );
    assert_eq!(
        q_hidden_a,
        DealSuggestion::Accepted {
            gold: 0,
            affordable: true
        },
        "hidden troop outside Team 2 sight must not trigger D2 continuation premium"
    );

    // 0b. Pillar 5 hidden-route regression: Spearman at h(18,8) on Team 2 territory with column 19
    //     entirely Mountains and h(19,19) cleared from Team 2's exploration/memory. Changing ONLY
    //     Team 0's knowledge of distant h(19,19) MUST NOT change Team 2's Peace quote (0g -> 0g).
    let mut s_route_known = build_state(h(18, 8));
    if let Some(i) = s_route_known.map.index(h(18, 8)) {
        s_route_known.map.tiles[i].owner = Some(PlayerId(2));
    }
    for row in 0..20 {
        let pos = h(19, row);
        if let Some(i) = s_route_known.map.index(pos) {
            s_route_known.map.tiles[i].terrain = Terrain::Mountains;
        }
    }
    let idx_19_19 = s_route_known.map.index(h(19, 19)).expect("h(19,19)");
    let clear_tile_knowledge = |state: &mut GameState, player: PlayerId, idx: usize| {
        let n = state.map.tiles.len();
        let p = state.player_mut(player);
        let mut fresh = legatum_core::bitset::BitSet::new(n);
        for i in p.explored.iter_ones() {
            if i != idx {
                fresh.set(i);
            }
        }
        p.explored = fresh;
        if let Some(slot) = p.tile_memory.get_mut(idx) {
            *slot = None;
        }
    };
    clear_tile_knowledge(&mut s_route_known, PlayerId(2), idx_19_19);
    let mut s_route_fog = s_route_known.clone();
    clear_tile_knowledge(&mut s_route_fog, PlayerId(0), idx_19_19);
    assert!(
        !player_view(&s_route_known, PlayerId(2)).tiles[idx_19_19].explored,
        "precondition: h(19,19) must be unexplored for Team 2"
    );
    let q_route_known = make_normal().suggest_deal_gold(
        &player_view(&s_route_known, PlayerId(0)),
        TeamId(2),
        TreatyKind::Peace,
        0,
        999,
        999,
    );
    let q_route_fog = make_normal().suggest_deal_gold(
        &player_view(&s_route_fog, PlayerId(0)),
        TeamId(2),
        TreatyKind::Peace,
        0,
        999,
        999,
    );
    assert_eq!(
        q_route_known, q_route_fog,
        "changing only Team 0's fog knowledge of distant h(19,19) must not change Peace quote: {q_route_known:?} vs {q_route_fog:?}"
    );
    assert_eq!(
        q_route_known,
        DealSuggestion::Accepted {
            gold: 0,
            affordable: true
        },
        "mountain column 19 must block D2 continuation premium regardless of distant fog"
    );

    // 0c. Pillar 5 hidden-city-damage regression: move Team 2's Spearman to h(12,8), change Team 0's
    //     forward unit at h(13,8) to a Scout, and damage Team 0's unseen city at h(4,8) by 1 HP.
    //     Team 2 cannot see h(4,8), so D2's `has_active_war_front` MUST NOT fire (`peace_diagnosis`
    //     stays identical with no `pre-hold leader continuation`, and Team 2's required Peace
    //     payment `suggest_deal_gold(..., 0, 999, 0)` stays `0g -> 0g`, never jumping to `+60g`).
    let mut s_city_full = build_state(h(13, 8));
    for u in s_city_full.units.values_mut() {
        if u.owner == PlayerId(0) && u.pos == h(13, 8) {
            u.kind = UnitKind::Scout;
        } else if u.owner == PlayerId(2) && u.pos == h(20, 8) {
            u.pos = h(12, 8);
        }
    }
    let mut s_city_dmg = s_city_full.clone();
    let home_city = s_city_dmg
        .cities
        .values_mut()
        .find(|c| c.owner == PlayerId(0) && c.pos == h(4, 8))
        .expect("Team 0 home city at h(4,8)");
    home_city.hp -= 1;
    assert!(
        !player_view(&s_city_dmg, PlayerId(2))
            .cities
            .iter()
            .any(|c| c.pos == h(4, 8) && c.visible),
        "precondition: Team 0 city at h(4,8) must be unseen by Team 2"
    );
    let v_city_full = player_view(&s_city_full, PlayerId(0));
    let v_city_dmg = player_view(&s_city_dmg, PlayerId(0));
    let diag_city_full = make_normal().peace_diagnosis(&v_city_full, TeamId(2));
    let diag_city_dmg = make_normal().peace_diagnosis(&v_city_dmg, TeamId(2));
    assert_eq!(
        diag_city_full, diag_city_dmg,
        "1-HP damage on an unseen own city must not change Peace terms (Pillar 5): {diag_city_full:?} vs {diag_city_dmg:?}"
    );
    assert!(
        !diag_city_dmg
            .terms
            .iter()
            .any(|&(k, _)| k == "pre-hold leader continuation"),
        "Scout contact + unseen 1-HP city damage must not trigger D2 continuation premium: {diag_city_dmg:?}"
    );
    let q_city_full =
        make_normal().suggest_deal_gold(&v_city_full, TeamId(2), TreatyKind::Peace, 0, 999, 0);
    let q_city_dmg =
        make_normal().suggest_deal_gold(&v_city_dmg, TeamId(2), TreatyKind::Peace, 0, 999, 0);
    assert_eq!(
        q_city_full, q_city_dmg,
        "1-HP damage on an unseen own city must not raise Team 2's Peace quote (Pillar 5): {q_city_full:?} vs {q_city_dmg:?}"
    );
    assert_eq!(
        q_city_full,
        DealSuggestion::Accepted {
            gold: 0,
            affordable: true
        },
        "Scout contact + unseen 1-HP city damage must keep Team 2's required Peace payment at 0g"
    );

    // 0d. Pillar 5 fogged-city-memory regression: place Team 0's Spearman at h(17,8) (dist 3 from
    //     Team 2's city at h(20,8), so Team 0 cannot currently see h(20,8)) and move Team 2's
    //     Spearman from h(20,8) to h(24,8). Clearing ONLY Team 0's exploration and tile memory of
    //     h(20,8) MUST NOT change Team 2's Peace quote (0g -> 0g).
    let mut s_fog_city_mem = build_state(h(17, 8));
    for u in s_fog_city_mem.units.values_mut() {
        if u.owner == PlayerId(2) && u.pos == h(20, 8) {
            u.pos = h(24, 8);
        }
    }
    let idx_20_8 = s_fog_city_mem.map.index(h(20, 8)).expect("h(20,8)");
    let mut s_fog_city_unexp = s_fog_city_mem.clone();
    clear_tile_knowledge(&mut s_fog_city_unexp, PlayerId(0), idx_20_8);
    let v_fog_mem = player_view(&s_fog_city_mem, PlayerId(0));
    let v_fog_unexp = player_view(&s_fog_city_unexp, PlayerId(0));
    assert!(
        !v_fog_mem.tiles[idx_20_8].visible,
        "precondition: h(20,8) must be fogged (not currently visible) to Team 0 from h(17,8)"
    );
    let q_fog_mem =
        make_normal().suggest_deal_gold(&v_fog_mem, TeamId(2), TreatyKind::Peace, 0, 999, 999);
    let q_fog_unexp =
        make_normal().suggest_deal_gold(&v_fog_unexp, TeamId(2), TreatyKind::Peace, 0, 999, 999);
    assert_eq!(
        q_fog_mem, q_fog_unexp,
        "toggling Team 0's fogged memory of h(20,8) must not change Team 2's Peace quote (Pillar 5): {q_fog_mem:?} vs {q_fog_unexp:?}"
    );
    assert_eq!(
        q_fog_mem,
        DealSuggestion::Accepted {
            gold: 0,
            affordable: true
        },
        "fogged city memory at dist 3 must not trigger D2 continuation premium"
    );

    // 1. Visible positive control: Team 0 Spearman at h(18,8) IS visible in Team 2's view
    //    (dist 2 <= CITY_SIGHT=3 of Team 2 city at h(20,8)) with an open path -> D2 (-50) fires!
    let s = build_state(h(18, 8));
    assert!(
        player_view(&s, PlayerId(2))
            .units
            .iter()
            .any(|u| u.owner == PlayerId(0) && u.pos == h(18, 8)),
        "precondition: Team 0 Spearman at h(18,8) must be visible in Team 2's PlayerView"
    );
    let v0 = player_view(&s, PlayerId(0));
    let diag = make_normal().peace_diagnosis(&v0, TeamId(2));
    assert!(
        diag.terms
            .iter()
            .any(|&(k, val)| k == "pre-hold leader continuation" && val == -50),
        "peace_diagnosis must show -50 pre-hold leader continuation term: {diag:?}"
    );
    let out_orders = make_normal().orders(&v0);
    assert!(
        !out_orders.iter().any(|o| matches!(
            o,
            Order::ProposeTreaty { to, kind: TreatyKind::Peace, .. } if *to == TeamId(2)
        )),
        "actively fighting Normal empire must NOT offer free Peace to 9-VP leader: {out_orders:?}"
    );

    // 2. Quote is strictly positive (blocks 0-Gold free Peace) AND substantial tribute clears
    //    monotonically across -999..=999 Gold!
    let quote = make_normal().suggest_deal_gold(&v0, TeamId(2), TreatyKind::Peace, 0, 999, 999);
    let DealSuggestion::Accepted {
        gold: quoted_gold,
        affordable: true,
    } = quote
    else {
        panic!(
            "expected substantial tribute to clear pre-Hold Peace premium, got {quote:?} (diag={diag:?})"
        );
    };
    assert!(
        quoted_gold > 0,
        "free Peace (0g) must be refused against 9-VP leader; quoted {quoted_gold}g (diag={diag:?})"
    );

    let mut prev_accepted = false;
    let mut first_accept: Option<i32> = None;
    for gold in -999..=999 {
        let check = gold == -999
            || gold == 0
            || gold == 999
            || gold % 50 == 0
            || (gold - quoted_gold).abs() <= 5
            || (gold - (quoted_gold - 50)).abs() <= 5;
        if !check {
            continue;
        }
        let mut s_probe = s.clone();
        let pid = diplomacy::ProposalId(600);
        let ver = s_probe
            .diplomacy
            .as_ref()
            .unwrap()
            .relation(TeamId(0), TeamId(2))
            .unwrap()
            .version;
        s_probe
            .diplomacy
            .as_mut()
            .unwrap()
            .proposals
            .push(diplomacy::PeaceProposal {
                settlement: None,
                explanation: None,
                id: pid,
                kind: TreatyKind::Peace,
                from: TeamId(2),
                to: TeamId(0),
                proposer: PlayerId(2),
                created_turn: s.turn - 2, // non-fresh reply -> exact 0-grace parity with quote!
                respond_by: s.turn + 5,
                relation_version: ver,
                gold,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: Vec::new(),
                consents: vec![TeamId(2)],
                needs: vec![TeamId(0)],
                required_teams: vec![TeamId(2), TeamId(0)],
            });
        let vp = player_view(&s_probe, PlayerId(0));
        let accepted = make_normal().orders(&vp).iter().any(|o| {
            matches!(
                o,
                Order::RespondToProposal { proposal, accept: true, .. } if *proposal == pid
            )
        });
        assert!(
            !prev_accepted || accepted,
            "D2 Peace monotonicity violation at gold={gold} after earlier accept (quote={quoted_gold}g)"
        );
        if accepted && first_accept.is_none() {
            first_accept = Some(gold);
        }
        prev_accepted = accepted;
    }
    assert_eq!(
        first_accept,
        Some(quoted_gold),
        "live non-fresh deal_response threshold must match suggest_deal_gold identically"
    );
}

#[test]
fn r4_1b_recruiter_peace_cap_pillar5_fog_invariance_and_gold_monotonicity() {
    use legatum_ai::DealSuggestion;

    // 4-player flat game with deals enabled:
    // Team 0 (AI Normal, Rome) at War with Team 2 (Proposer, Egypt) since T50 (war_id=10).
    // Team 1 (Sparta) allied with Team 0 since T40, joined war_id=10 on T54 (join_age=0 at T54).
    let build_state = |hidden_own_unit_col: i32, hidden_city_hp: i32| {
        let mut s = common::flat_game_with(
            17,
            36,
            20,
            legatum_core::state::Map::new(36, 20, Terrain::Plains),
            &[
                Faction::Rome,
                Faction::Sparta,
                Faction::Egypt,
                Faction::Athens,
            ],
            |setup| {
                setup.deals = true;
            },
        );
        s.turn = 54;
        let teams = s.teams();
        if let Some(d) = s.diplomacy.as_mut() {
            d.meet_all(&teams);
        }
        for p in &mut s.players {
            p.gold = 1200;
        }
        found_city_at(&mut s, PlayerId(0), h(4, 10));
        let capua_id = found_city_at(&mut s, PlayerId(0), h(10, 10));
        found_city_at(&mut s, PlayerId(1), h(8, 4));
        found_city_at(&mut s, PlayerId(2), h(24, 10));
        found_city_at(&mut s, PlayerId(3), h(30, 4));

        // Hidden own defender far from Egypt's vision: must not affect Egypt's quote.
        spawn_unit(
            &mut s,
            PlayerId(0),
            UnitKind::Pikeman,
            h(hidden_own_unit_col, 10),
        );
        // Egypt units at distance 4 from Capua (inside 5-hex endangered_by, NOT adjacent -> no mutual sight of Capua's HP).
        spawn_unit(&mut s, PlayerId(2), UnitKind::Pikeman, h(14, 10));
        spawn_unit(&mut s, PlayerId(2), UnitKind::Pikeman, h(14, 11));
        spawn_unit(&mut s, PlayerId(2), UnitKind::Pikeman, h(14, 9));

        // Set Capua's HP (unseen by Egypt at dist 4 > UNIT_SIGHT=2).
        s.cities.get_mut(&capua_id).unwrap().hp = hidden_city_hp;

        // Set relations: Team 0 & Team 1 allied since T30; Team 0 vs Team 2 war_id=10 since T40;
        // Team 1 joined war_id=10 on T54 (strictly later, age 0).
        set_relation(&mut s, 0, 1, RelationState::Alliance, 35);
        relation_mut(&mut s, 0, 1).security = Some(diplomacy::SecurityTreaty {
            id: 1,
            started_turn: 35,
            protected_until: 45,
            coalition_target: None,
        });
        set_relation(&mut s, 0, 2, RelationState::War, 40);
        {
            let r = relation_mut(&mut s, 0, 2);
            r.war_id = Some(10);
            r.declarers = vec![TeamId(0)];
        }
        set_relation(&mut s, 1, 2, RelationState::War, 54);
        {
            let r = relation_mut(&mut s, 1, 2);
            r.war_id = Some(10);
            r.declarers = vec![TeamId(1)];
        }
        visibility::update_explored(&mut s);
        s
    };

    let make_normal =
        || ScriptedBrain::with_difficulty(Faction::Rome, 17, PlayerId(0), AiDifficulty::Normal);
    let fixed_armies = [
        (PlayerId(0), 100),
        (PlayerId(1), 100),
        (PlayerId(2), 120),
        (PlayerId(3), 100),
    ];

    // 1. Pillar 5 fog invariance: changing hidden own unit position AND unseen Capua HP (200 vs 80)
    //    must yield the EXACT SAME Peace quote for Egypt (Team 2) because Egypt has no adjacent unit.
    let s_a = build_state(3, 200);
    let s_b = build_state(5, 80);
    let mut v_a = player_view(&s_a, PlayerId(0));
    let mut v_b = player_view(&s_b, PlayerId(0));
    set_armies(&mut v_a, &fixed_armies);
    set_armies(&mut v_b, &fixed_armies);
    let q_a = make_normal().suggest_deal_gold(&v_a, TeamId(2), TreatyKind::Peace, 0, 999, 999);
    let q_b = make_normal().suggest_deal_gold(&v_b, TeamId(2), TreatyKind::Peace, 0, 999, 999);
    assert_eq!(
        q_a, q_b,
        "hidden own defenders and unseen city HP must not alter recruiter Peace quote (Pillar 5): {q_a:?} vs {q_b:?}"
    );
    let DealSuggestion::Accepted {
        gold: quoted_gold,
        affordable: true,
    } = q_a
    else {
        panic!("expected substantial tribute (>=150g) to clear -15 recruiter cap, got {q_a:?}");
    };
    assert!(
        quoted_gold >= 150,
        "recruiter cap (-15) without fresh grace must require >= 150g, got {quoted_gold}g"
    );

    // 1b. Explored private-route obstruction (full-height Mountain wall at col 17 explored by Rome
    //     so `reachable_war_target` flips true -> false while public armies & mutually visible
    //     tiles stay identical; kills `1B_private_route_waiver_in_cap` mutation) plus competing
    //     offers, GPT, and strategic goods must preserve exact Pillar 5 quote invariance.
    let mut s_a_expl = s_a.clone();
    let mut s_route = s_a.clone();
    for row in 0..20 {
        if let Some(tile) = s_route.map.get_mut(h(17, row)) {
            tile.terrain = Terrain::Mountains;
        }
    }
    for st in [&mut s_a_expl, &mut s_route] {
        for idx in 0..st.map.len() {
            st.players[0].explored.set(idx);
        }
        visibility::update_explored(st);
    }
    let mut v_a_expl = player_view(&s_a_expl, PlayerId(0));
    let mut v_route = player_view(&s_route, PlayerId(0));
    set_armies(&mut v_a_expl, &fixed_armies);
    set_armies(&mut v_route, &fixed_armies);
    let mountain_count = v_route
        .tiles
        .iter()
        .filter(|t| t.explored && t.terrain == Some(Terrain::Mountains))
        .count();
    assert_eq!(
        mountain_count, 20,
        "precondition: Rome must see all 20 full-height Mountain wall tiles"
    );
    assert_ne!(
        v_a_expl.tiles, v_route.tiles,
        "precondition: open vs Mountain-walled views must actually differ"
    );
    assert!(
        v_a_expl
            .movement_path(PlayerId(0), UnitKind::Pikeman, h(3, 10), h(24, 10))
            .is_some(),
        "precondition: open map must have a legal path from Rome to Egypt's city"
    );
    assert!(
        v_route
            .movement_path(PlayerId(0), UnitKind::Pikeman, h(3, 10), h(24, 10))
            .is_none(),
        "precondition: full-height Mountain wall must block Rome's private path to Egypt's city"
    );
    let q_a_expl =
        make_normal().suggest_deal_gold(&v_a_expl, TeamId(2), TreatyKind::Peace, 0, 999, 999);
    let q_route =
        make_normal().suggest_deal_gold(&v_route, TeamId(2), TreatyKind::Peace, 0, 999, 999);
    assert!(
        matches!(q_a_expl, DealSuggestion::Accepted { gold, affordable: true } if gold >= 150),
        "expected genuine Accepted quote on open explored map, got {q_a_expl:?}"
    );
    assert_eq!(
        q_a_expl, q_route,
        "explored private-route Mountain wall must not alter recruiter Peace quote (Pillar 5)"
    );

    // Competing incoming offer (from Team 3), active GPT, and strategic goods: lay roads between
    // cities clear of war units so `commercial_partners` is populated (`requires_route` passes
    // for GPT deals), verify genuine `DealSuggestion::Accepted` (NOT `Refused`), and verify exact
    // Pillar 5 invariance.
    let mut s_deals_a = s_a.clone();
    let mut s_deals_b = s_b.clone();
    for st in [&mut s_deals_a, &mut s_deals_b] {
        // Connect Rome (4,10) -> (4,14) -> (24,14) -> Egypt (24,10) and (24,14) -> (30,14) ->
        // Athens (30,4) by road well clear of Egypt's Pikemen at (14, 9..=11).
        for row in 10..=14 {
            if let Some(t) = st.map.get_mut(h(4, row)) {
                t.road = 0x3f;
            }
            if let Some(t) = st.map.get_mut(h(24, row)) {
                t.road = 0x3f;
            }
        }
        for col in 4..=30 {
            if let Some(t) = st.map.get_mut(h(col, 14)) {
                t.road = 0x3f;
            }
        }
        for row in 4..=14 {
            if let Some(t) = st.map.get_mut(h(30, row)) {
                t.road = 0x3f;
            }
        }
        st.map.roaded = true;
        for p in &mut st.players {
            for idx in 0..st.map.len() {
                p.explored.set(idx);
            }
        }
        visibility::update_explored(st);
        let ver3 = relation_mut(st, 0, 3).version;
        st.diplomacy
            .as_mut()
            .unwrap()
            .proposals
            .push(diplomacy::PeaceProposal {
                settlement: None,
                explanation: None,
                id: ProposalId(701),
                kind: TreatyKind::OpenBorders,
                from: TeamId(3),
                to: TeamId(0),
                proposer: PlayerId(3),
                created_turn: st.turn - 1,
                respond_by: st.turn + 5,
                relation_version: ver3,
                gold: 40,
                gold_per_turn: 2,
                food_per_turn: 0,
                resources: Vec::new(),
                consents: vec![TeamId(3)],
                needs: vec![TeamId(0)],
                required_teams: vec![TeamId(3), TeamId(0)],
            });
    }
    let mut v_da = player_view(&s_deals_a, PlayerId(0));
    let mut v_db = player_view(&s_deals_b, PlayerId(0));
    set_armies(&mut v_da, &fixed_armies);
    set_armies(&mut v_db, &fixed_armies);
    assert!(
        v_da.diplomacy.commercial_partners.contains(&PlayerId(2)),
        "precondition: road must connect Rome and Egypt for GPT deal quote: {:?}",
        v_da.diplomacy.commercial_partners
    );
    let q_da = make_normal().suggest_deal_gold(&v_da, TeamId(2), TreatyKind::Peace, 2, 999, 999);
    let q_db = make_normal().suggest_deal_gold(&v_db, TeamId(2), TreatyKind::Peace, 2, 999, 999);
    assert!(
        matches!(q_da, DealSuggestion::Accepted { .. }),
        "expected genuine Accepted quote with competing offer + GPT, got {q_da:?}"
    );
    assert_eq!(
        q_da, q_db,
        "recruiter Peace quote with competing offer + GPT must remain Pillar 5 invariant"
    );

    // 2. Exact monotonicity across -999..=999 Gold and exact frontier match with live non-fresh reply.
    let mut prev_accepted = false;
    let mut first_accept = None;
    for gold in -999..=999 {
        let probe = gold == -999
            || gold == 0
            || gold == 999
            || gold % 50 == 0
            || (gold - quoted_gold).abs() <= 5
            || (gold - (quoted_gold - 50)).abs() <= 5;
        if !probe {
            continue;
        }
        let mut s_probe = s_a.clone();
        let pid = ProposalId(700);
        let ver = relation_mut(&mut s_probe, 0, 2).version;
        s_probe
            .diplomacy
            .as_mut()
            .unwrap()
            .proposals
            .push(diplomacy::PeaceProposal {
                settlement: None,
                explanation: None,
                id: pid,
                kind: TreatyKind::Peace,
                from: TeamId(2),
                to: TeamId(0),
                proposer: PlayerId(2),
                created_turn: s_a.turn - 2, // non-fresh -> exact 0-grace parity with quote
                respond_by: s_a.turn + 5,
                relation_version: ver,
                gold,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: Vec::new(),
                consents: vec![TeamId(2)],
                needs: vec![TeamId(0)],
                required_teams: vec![TeamId(2), TeamId(0)],
            });
        let mut vp = player_view(&s_probe, PlayerId(0));
        set_armies(&mut vp, &fixed_armies);
        let accepted = make_normal().orders(&vp).iter().any(|o| {
            matches!(
                o,
                Order::RespondToProposal { proposal, accept: true, .. } if *proposal == pid
            )
        });
        assert!(
            !prev_accepted || accepted,
            "recruiter Peace cap violated Gold monotonicity at gold={gold} (quote={quoted_gold}g)"
        );
        if accepted && first_accept.is_none() {
            first_accept = Some(gold);
        }
        prev_accepted = accepted;
    }
    assert_eq!(
        first_accept,
        Some(quoted_gold),
        "live non-fresh reply threshold must match suggest_deal_gold identically"
    );

    // 3. Outgoing discretionary Peace is suppressed during the 2-decision recruit window.
    let out = make_normal().orders(&v_a);
    assert!(
        !out.iter().any(|o| matches!(
            o,
            Order::ProposeTreaty { to, kind: TreatyKind::Peace, .. } if *to == TeamId(2)
        )),
        "recruiter must not send outgoing ordinary Peace while recruit join_age <= 1: {out:?}"
    );
}

#[test]
fn r4_1a_resolve_turn_lapses_superseded_call_without_contradiction() {
    let mut s = flat_game(
        19,
        24,
        16,
        Terrain::Plains,
        &[Faction::Rome, Faction::Athens, Faction::Sparta],
    );
    s.turn = 40;
    let teams = s.teams();
    if let Some(d) = s.diplomacy.as_mut() {
        d.meet_all(&teams);
    }
    found_city_at(&mut s, PlayerId(0), h(4, 8));
    found_city_at(&mut s, PlayerId(1), h(10, 13));
    found_city_at(&mut s, PlayerId(2), h(9, 8));
    // Stage overwhelming Roman army at Sparta's door so REAL ScriptedBrain::orders() emits
    // DeclareWar(TeamId(2)) naturally (NOT a manually-supplied DeclareWar!).
    for pos in [h(7, 8), h(7, 7), h(7, 9), h(6, 8), h(6, 7), h(6, 9)] {
        spawn_unit(&mut s, PlayerId(0), UnitKind::Pikeman, pos);
    }
    set_relation(&mut s, 0, 1, RelationState::Alliance, 35);
    relation_mut(&mut s, 0, 1).security = Some(diplomacy::SecurityTreaty {
        id: 1,
        started_turn: 35,
        protected_until: 45,
        coalition_target: None,
    });
    set_relation(&mut s, 1, 2, RelationState::War, 39);
    relation_mut(&mut s, 1, 2).war_id = Some(5);
    relation_mut(&mut s, 1, 2).declarers = vec![TeamId(1)];
    let ally_ver = relation_mut(&mut s, 0, 1).version;
    let war_ver = relation_mut(&mut s, 1, 2).version;
    s.diplomacy
        .as_mut()
        .unwrap()
        .calls
        .push(diplomacy::WarCall {
            id: ProposalId(99),
            team: TeamId(0),
            ally: TeamId(1),
            target: TeamId(2),
            created_turn: 40,
            respond_by: 41,
            alliance_version: ally_ver,
            war_version: war_ver,
        });
    visibility::update_explored(&mut s);

    let view = player_view(&s, PlayerId(0));
    let mut brain =
        ScriptedBrain::with_difficulty(Faction::Rome, 17, PlayerId(0), AiDifficulty::Normal);
    let orders = brain.orders(&view);
    assert!(
        orders.iter().any(|o| matches!(
            o,
            Order::DeclareWar {
                against: TeamId(2),
                breach: false
            }
        )),
        "precondition: real Normal ScriptedBrain must emit DeclareWar(TeamId(2)), got: {orders:?}"
    );
    assert!(
        !orders.iter().any(|o| matches!(
            o,
            Order::RespondToProposal { proposal, .. } if *proposal == ProposalId(99)
        )),
        "reconcile_call_orders must suppress call #99 alongside real DeclareWar: {orders:?}"
    );

    // Feed real AI orders through resolve_turn: resolves cleanly as WarDeclared + CallLapsed.
    let (after, events) = resolve_player(&s, PlayerId(0), orders);
    assert!(after.teams_at_war(TeamId(0), TeamId(2)));
    assert!(events.iter().any(
        |e| matches!(e, Event::WarDeclared { relation } if relation.between(TeamId(0), TeamId(2)))
    ));
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::CallLapsed { call, reason, .. }
                if call.id == ProposalId(99) && reason.starts_with("Already at War")
        )),
        "expected CallLapsed Already at War, got: {events:?}"
    );
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::CallAnswered { call, .. } if call.id == ProposalId(99))),
        "must not emit contradictory CallAnswered alongside DeclareWar"
    );
}

#[test]
fn r4_1a_own_hold_bomber_win_plan_veto_restores_final_turn_call_reply() {
    // Reproduces Astra's Finding 1: Rome on own Victory Hold with an in-range Bomber that does NOT
    // emit an air strike against Sparta (acted = true) and a final-turn incoming Call #180.
    // `plan_diplomacy` emits DeclareWar (displacing #180), `win_plan::refine_turn` vetoes DeclareWar
    // because my_hold == true and there is no same-turn attack, and `reconcile_final_call_replies`
    // restores #180 so the final-turn call is answered instead of lapsing TimedOut.
    let mut s = flat_game(
        23,
        24,
        16,
        Terrain::Plains,
        &[Faction::Rome, Faction::Athens, Faction::Sparta],
    );
    s.turn = 41;
    s.players[0].gold = 500;
    let teams = s.teams();
    if let Some(d) = s.diplomacy.as_mut() {
        d.meet_all(&teams);
    }
    let rome_city = found_city_at(&mut s, PlayerId(0), h(4, 8));
    found_city_at(&mut s, PlayerId(1), h(10, 13));
    found_city_at(&mut s, PlayerId(2), h(9, 8));
    // Stage Roman units at distance 2 on Plains (Pikemen have 1 move, so dist 2 has NO same-turn
    // ground attack) while `plan_diplomacy` emits `DeclareWar` and a wounded Bomber at Rome (in
    // range) rests instead of striking. Under Byzantium's threatened capital (Walls at 50% < 80%)
    // or own Victory Hold, `win_plan::refine_turn` vetoes `DeclareWar` and
    // `reconcile_final_call_replies` restores final-turn call reply #180.
    for pos in [h(7, 8), h(7, 7), h(7, 9), h(6, 8), h(6, 7), h(6, 9)] {
        spawn_unit(&mut s, PlayerId(0), UnitKind::Pikeman, pos);
    }
    let bomber_id = legatum_core::UnitId(500);
    s.aircraft.push(legatum_core::state::Aircraft {
        id: bomber_id,
        kind: UnitKind::Bomber,
        city: rome_city,
        hp: 25, // wounded bomber rests to heal -> no ordered air strike!
        xp: 0,
        promotions: Vec::new(),
        name: None,
        record: Default::default(),
    });
    // Put Rome on its own Victory Hold so `win_plan::refine_turn` vetoes non-attack DeclareWar.
    s.vp_holds.insert(TeamId(0), 2);
    set_relation(&mut s, 0, 1, RelationState::Alliance, 35);
    relation_mut(&mut s, 0, 1).security = Some(diplomacy::SecurityTreaty {
        id: 1,
        started_turn: 35,
        protected_until: 45,
        coalition_target: None,
    });
    set_relation(&mut s, 1, 2, RelationState::War, 39);
    relation_mut(&mut s, 1, 2).war_id = Some(5);
    relation_mut(&mut s, 1, 2).declarers = vec![TeamId(1)];
    let ally_ver = relation_mut(&mut s, 0, 1).version;
    let war_ver = relation_mut(&mut s, 1, 2).version;
    s.diplomacy
        .as_mut()
        .unwrap()
        .calls
        .push(diplomacy::WarCall {
            id: ProposalId(180),
            team: TeamId(0),
            ally: TeamId(1),
            target: TeamId(2),
            created_turn: 40,
            respond_by: 41, // final turn of call window!
            alliance_version: ally_ver,
            war_version: war_ver,
        });
    visibility::update_explored(&mut s);

    let view = player_view(&s, PlayerId(0));

    // Precondition: without `win_plan` search, `plan_diplomacy` MUST emit `DeclareWar(TeamId(2))`
    // and `reconcile_call_orders` MUST displace call reply #180.
    let mut plain_brain =
        ScriptedBrain::with_difficulty(Faction::Rome, 17, PlayerId(0), AiDifficulty::Normal);
    let plain_orders = plain_brain.orders(&view);
    let plain_decl = plain_orders.iter().any(|o| {
        matches!(
            o,
            Order::DeclareWar {
                against: TeamId(2),
                ..
            }
        )
    });
    let plain_reply = plain_orders.iter().any(|o| {
        matches!(
            o,
            Order::RespondToProposal { proposal, .. } if *proposal == ProposalId(180)
        )
    });
    assert!(
        plain_decl && !plain_reply,
        "precondition: plain ScriptedBrain (no win_plan) must emit DeclareWar and displace #180: {plain_orders:?}"
    );

    // With `fast_normal()` (`win_plan::refine_turn` enabled): `win_plan` ACTUALLY vetoes `DeclareWar`
    // (own Victory Hold, wounded Bomber emits no strike, Pikemen not adjacent), and
    // `reconcile_final_call_replies` MUST restore #180 so the final-turn call is answered.
    let mut brain =
        ScriptedBrain::with_difficulty(Faction::Rome, 17, PlayerId(0), AiDifficulty::Normal)
            .with_search(legatum_ai::search::SearchConfig::fast_normal());
    let orders = brain.orders(&view);
    let has_decl = orders.iter().any(|o| {
        matches!(
            o,
            Order::DeclareWar {
                against: TeamId(2),
                ..
            }
        )
    });
    let has_reply = orders.iter().any(|o| {
        matches!(
            o,
            Order::RespondToProposal { proposal, .. } if *proposal == ProposalId(180)
        )
    });
    assert!(
        !has_decl,
        "win_plan::refine_turn must veto DeclareWar on own Victory Hold without same-turn attack: {orders:?}"
    );
    assert!(
        has_reply,
        "reconcile_final_call_replies must restore displaced final-turn call reply #180 after win_plan veto: {orders:?}"
    );
    let (_, events) = resolve_player(&s, PlayerId(0), orders);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::CallAnswered { call, .. } if call.id == ProposalId(180))),
        "restored final-turn call #180 must resolve as CallAnswered (not Timeout): {events:?}"
    );
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::CallLapsed { call, .. } if call.id == ProposalId(180))),
        "final-turn call #180 must never lapse after win_plan veto: {events:?}"
    );
}

#[test]
fn r4_1a_contingent_strength_pact_does_not_strand_final_turn_call() {
    // Reproduces Astra's Blocker 1 (both probes): an unlaunched 2-member Strength pact must NOT
    // strip a final-turn call reply because (a) another member may be truce-excluded
    // (`parts.counted == [true, false]`) or (b) the other member may legally withdraw
    // (`Order::Coalition { join: false }`) on the same turn. In both cases, `ScriptedBrain::orders`
    // must keep the call reply and `resolve_turn` must emit `CallAnswered` (zero `No answer` lapse).
    let build_base = |member2_truce_until: u32| {
        let mut s = flat_game(
            29,
            24,
            16,
            Terrain::Plains,
            &[
                Faction::Rome,
                Faction::Athens,
                Faction::Sparta,
                Faction::Germany,
            ],
        );
        s.turn = 41;
        let teams = s.teams();
        if let Some(d) = s.diplomacy.as_mut() {
            d.meet_all(&teams);
        }
        found_city_at(&mut s, PlayerId(0), h(4, 8));
        found_city_at(&mut s, PlayerId(1), h(4, 13));
        found_city_at(&mut s, PlayerId(2), h(10, 8));
        found_city_at(&mut s, PlayerId(3), h(16, 8));
        // Give Team 0 and Team 3 strong armies near Sparta so reach-weighted pact strength >= 100%,
        // while keeping Team 0 units outside immediate attack range so Team 0 doesn't emit its own
        // direct DeclareWar on Sparta.
        for pos in [h(2, 8), h(2, 7), h(2, 9)] {
            spawn_unit(&mut s, PlayerId(0), UnitKind::Pikeman, pos);
        }
        for pos in [h(14, 8), h(14, 7), h(14, 9)] {
            spawn_unit(&mut s, PlayerId(3), UnitKind::Pikeman, pos);
        }
        // Make Sparta (Team 2) the coalition pact target via a 3-VP lead (no VictoryHold!).
        s.cities.values_mut().for_each(|c| {
            if c.owner == PlayerId(2) {
                c.population = 8;
            }
        });
        set_relation(&mut s, 0, 1, RelationState::Alliance, 35);
        relation_mut(&mut s, 0, 1).security = Some(diplomacy::SecurityTreaty {
            id: 1,
            started_turn: 35,
            protected_until: 45,
            coalition_target: None,
        });
        set_relation(&mut s, 1, 2, RelationState::War, 39);
        relation_mut(&mut s, 1, 2).war_id = Some(5);
        relation_mut(&mut s, 1, 2).declarers = vec![TeamId(1)];
        if member2_truce_until > 0 {
            relation_mut(&mut s, 3, 2).guarantee_until = member2_truce_until;
        }
        s.diplomacy.as_mut().unwrap().pact = Some(diplomacy::pact::CoalitionPact {
            target: TeamId(2),
            members: [(TeamId(0), 39), (TeamId(3), 39)].into_iter().collect(),
            formed_turn: 39,
            launched: None,
        });
        let ally_ver = relation_mut(&mut s, 0, 1).version;
        let war_ver = relation_mut(&mut s, 1, 2).version;
        s.diplomacy
            .as_mut()
            .unwrap()
            .calls
            .push(diplomacy::WarCall {
                id: ProposalId(181),
                team: TeamId(0),
                ally: TeamId(1),
                target: TeamId(2),
                created_turn: 40,
                respond_by: 41, // final turn of call window!
                alliance_version: ally_ver,
                war_version: war_ver,
            });
        visibility::update_explored(&mut s);
        s
    };

    // Probe A: Member 2 (Team 3) is under truce (`parts.counted == [true, false]`).
    let s_truce = build_base(48);
    let v_truce = player_view(&s_truce, PlayerId(0));
    if let Some(pact) = v_truce.diplomacy.pact.as_ref() {
        assert!(pact.launched.is_none());
        assert!(pact.parts.iter().any(|p| p.team == TeamId(0) && p.counted));
        assert!(pact.parts.iter().any(|p| p.team == TeamId(3) && !p.counted));
    }
    let mut brain_a =
        ScriptedBrain::with_difficulty(Faction::Rome, 17, PlayerId(0), AiDifficulty::Normal)
            .with_search(legatum_ai::search::SearchConfig::fast_normal());
    let orders_a = brain_a.orders(&v_truce);
    assert!(
        orders_a.iter().any(|o| matches!(
            o,
            Order::RespondToProposal { proposal, .. } if *proposal == ProposalId(181)
        )) || orders_a.iter().any(|o| matches!(
            o,
            Order::DeclareWar {
                against: TeamId(2),
                ..
            }
        )),
        "truce-excluded 2nd pact member must not strand call #181: {orders_a:?}"
    );
    let (_, events_a) = resolve_player(&s_truce, PlayerId(0), orders_a);
    assert!(
        !events_a.iter().any(|e| matches!(
            e,
            Event::CallLapsed { call, reason, .. }
                if call.id == ProposalId(181) && !reason.starts_with("Already at War")
        )),
        "Probe A (truce-excluded pact member) must not emit No answer / Timeout lapse: {events_a:?}"
    );

    // Probe B: Both members qualify (`parts.counted == [true, true]`, Strength >= 100%), and
    // Member 2 (Player 3 / Team 3) submits a legal simultaneous withdrawal (`join: false`).
    let s_withdraw = build_base(0);
    let v_withdraw = player_view(&s_withdraw, PlayerId(0));
    if let Some(pact) = v_withdraw.diplomacy.pact.as_ref() {
        assert!(pact.launched.is_none());
        assert!(pact.parts.iter().any(|p| p.team == TeamId(0) && p.counted));
        assert!(pact.parts.iter().any(|p| p.team == TeamId(3) && p.counted));
        assert!(
            i64::from(pact.strength) * 100
                >= i64::from(pact.target_strength) * i64::from(pact.launch_percent),
            "precondition: pact must meet Strength launch threshold before withdrawal"
        );
    }
    let mut brain_b =
        ScriptedBrain::with_difficulty(Faction::Rome, 17, PlayerId(0), AiDifficulty::Normal)
            .with_search(legatum_ai::search::SearchConfig::fast_normal());
    let orders_b = brain_b.orders(&v_withdraw);
    assert!(
        orders_b.iter().any(|o| matches!(
            o,
            Order::RespondToProposal { proposal, .. } if *proposal == ProposalId(181)
        )) || orders_b.iter().any(|o| matches!(
            o,
            Order::DeclareWar {
                against: TeamId(2),
                ..
            }
        )),
        "contingent Strength pact must not strip call #181 before resolution: {orders_b:?}"
    );
    let mut all_orders = std::collections::BTreeMap::new();
    all_orders.insert(PlayerId(0), orders_b);
    all_orders.insert(
        PlayerId(3),
        vec![Order::Coalition {
            against: TeamId(2),
            join: false,
        }],
    );
    let (_, events_b) = resolve_turn(&s_withdraw, &all_orders);
    assert!(
        !events_b.iter().any(|e| matches!(
            e,
            Event::CallLapsed { call, reason, .. }
                if call.id == ProposalId(181) && !reason.starts_with("Already at War")
        )),
        "Probe B (simultaneous 2nd-member withdrawal) must not emit No answer / Timeout lapse: {events_b:?}"
    );
}

#[test]
fn r4_1b_collapsing_recruiter_accepts_free_peace_and_preserves_pillar5() {
    // Reproduces Astra's Finding 2: collapsing recruiter (20-HP city, 3 enemy Pikemen at dist 2
    // on Plains, no local defenders, 1 war, newly recruited ally join_age = 0) MUST accept an
    // incoming free Peace offer while preserving Pillar 5 fog invariance.
    let build_state = |extra_hidden_enemy: bool| {
        let mut s = common::flat_game_with(
            31,
            24,
            16,
            legatum_core::state::Map::new(24, 16, Terrain::Plains),
            &[Faction::Rome, Faction::Athens, Faction::Egypt],
            |setup| {
                setup.deals = true;
            },
        );
        s.turn = 55;
        let teams = s.teams();
        if let Some(d) = s.diplomacy.as_mut() {
            d.meet_all(&teams);
        }
        let rome_c = found_city_at(&mut s, PlayerId(0), h(4, 8));
        found_city_at(&mut s, PlayerId(1), h(4, 13));
        found_city_at(&mut s, PlayerId(2), h(18, 8));
        // Damaged Roman city (20 HP <= 50%) with 3 Egyptian Pikemen at distance 2 on clear Plains.
        s.cities.get_mut(&rome_c).unwrap().hp = 20;
        spawn_unit(&mut s, PlayerId(2), UnitKind::Pikeman, h(6, 8));
        spawn_unit(&mut s, PlayerId(2), UnitKind::Pikeman, h(6, 7));
        spawn_unit(&mut s, PlayerId(2), UnitKind::Pikeman, h(6, 9));
        if extra_hidden_enemy {
            // Hidden unit behind fog (dist 12 from Rome, unseen) must not alter quote/reply.
            spawn_unit(&mut s, PlayerId(2), UnitKind::Pikeman, h(16, 2));
        }
        set_relation(&mut s, 0, 1, RelationState::Alliance, 35);
        relation_mut(&mut s, 0, 1).security = Some(diplomacy::SecurityTreaty {
            id: 1,
            started_turn: 35,
            protected_until: 45,
            coalition_target: None,
        });
        set_relation(&mut s, 0, 2, RelationState::War, 40);
        {
            let r = relation_mut(&mut s, 0, 2);
            r.war_id = Some(11);
            r.declarers = vec![TeamId(0)];
        }
        set_relation(&mut s, 1, 2, RelationState::War, 55); // newly recruited ally, join_age = 0
        {
            let r = relation_mut(&mut s, 1, 2);
            r.war_id = Some(11);
            r.declarers = vec![TeamId(1)];
        }
        let ver = relation_mut(&mut s, 0, 2).version;
        s.diplomacy
            .as_mut()
            .unwrap()
            .proposals
            .push(diplomacy::PeaceProposal {
                settlement: None,
                explanation: None,
                id: ProposalId(777),
                kind: TreatyKind::Peace,
                from: TeamId(2),
                to: TeamId(0),
                proposer: PlayerId(2),
                created_turn: 53,
                respond_by: 59,
                relation_version: ver,
                gold: 0,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: Vec::new(),
                consents: vec![TeamId(2)],
                needs: vec![TeamId(0)],
                required_teams: vec![TeamId(2), TeamId(0)],
            });
        visibility::update_explored(&mut s);
        s
    };

    let fixed_armies = [(PlayerId(0), 100), (PlayerId(1), 100), (PlayerId(2), 120)];
    let mut v1 = player_view(&build_state(false), PlayerId(0));
    let mut v2 = player_view(&build_state(true), PlayerId(0));
    set_armies(&mut v1, &fixed_armies);
    set_armies(&mut v2, &fixed_armies);
    let make_normal =
        || ScriptedBrain::with_difficulty(Faction::Rome, 17, PlayerId(0), AiDifficulty::Normal);
    let orders1 = make_normal().orders(&v1);
    assert!(
        orders1.iter().any(|o| matches!(
            o,
            Order::RespondToProposal {
                proposal: ProposalId(777),
                accept: true,
                ..
            }
        )),
        "collapsing recruiter with 20-HP city and 3 Pikemen at dist 2 must accept free Peace: {orders1:?}"
    );
    let q1 = make_normal().suggest_deal_gold(&v1, TeamId(2), TreatyKind::Peace, 0, 999, 999);
    let q2 = make_normal().suggest_deal_gold(&v2, TeamId(2), TreatyKind::Peace, 0, 999, 999);
    assert_eq!(
        q1, q2,
        "hidden fogged enemy units must not alter collapsing-recruiter Peace quote (Pillar 5)"
    );
}

#[test]
fn r4_1b_asymmetric_sight_collapsing_recruiter_counteroffers_peace_and_preserves_pillar5() {
    // Reproduces Astra's Blocker 2: Rome on Hills surrounded by 6 Forests (20 HP, no defenders,
    // newly recruited ally join_age = 0) with 3 Egyptian Pikemen at distance 2 on Plains.
    // Rome sees the Pikemen from Hills (`team_collapsing() == true`), while Egypt cannot see Rome
    // through the Forest ring (`los::sees(pikeman, rome) == false`).
    // 1. `suggest_deal_gold` must stay 100% Pillar-5-invariant (cap applies; hidden changes don't leak).
    // 2. Live `ScriptedBrain::orders()` must emit a legal `Order::ProposeTreaty(Peace)` counter-offer
    //    with zero duplicate diplomatic orders targeting Egypt.
    // 3. `resolve_turn` must legally replace Egypt's `#777` with Rome's survival Peace counter-offer.
    let build_state = |extra_hidden_enemy: bool, hidden_hp: i32| {
        let mut s = common::flat_game_with(
            31,
            24,
            16,
            legatum_core::state::Map::new(24, 16, Terrain::Plains),
            &[Faction::Rome, Faction::Athens, Faction::Egypt],
            |setup| {
                setup.deals = true;
            },
        );
        s.turn = 55;
        let teams = s.teams();
        if let Some(d) = s.diplomacy.as_mut() {
            d.meet_all(&teams);
        }
        let rome_pos = h(4, 8);
        s.map.get_mut(rome_pos).unwrap().terrain = Terrain::Hills;
        for nb in rome_pos.neighbors() {
            if let Some(t) = s.map.get_mut(nb) {
                t.terrain = Terrain::Forest;
            }
        }
        let rome_c = found_city_at(&mut s, PlayerId(0), rome_pos);
        found_city_at(&mut s, PlayerId(1), h(4, 13));
        found_city_at(&mut s, PlayerId(2), h(18, 8));
        s.cities.get_mut(&rome_c).unwrap().hp = hidden_hp;
        spawn_unit(&mut s, PlayerId(2), UnitKind::Pikeman, h(6, 8));
        spawn_unit(&mut s, PlayerId(2), UnitKind::Pikeman, h(6, 7));
        spawn_unit(&mut s, PlayerId(2), UnitKind::Pikeman, h(6, 9));
        if extra_hidden_enemy {
            spawn_unit(&mut s, PlayerId(2), UnitKind::Pikeman, h(16, 2));
        }
        set_relation(&mut s, 0, 1, RelationState::Alliance, 35);
        relation_mut(&mut s, 0, 1).security = Some(diplomacy::SecurityTreaty {
            id: 1,
            started_turn: 35,
            protected_until: 45,
            coalition_target: None,
        });
        set_relation(&mut s, 0, 2, RelationState::War, 40);
        {
            let r = relation_mut(&mut s, 0, 2);
            r.war_id = Some(11);
            r.declarers = vec![TeamId(0)];
        }
        set_relation(&mut s, 1, 2, RelationState::War, 55);
        {
            let r = relation_mut(&mut s, 1, 2);
            r.war_id = Some(11);
            r.declarers = vec![TeamId(1)];
        }
        let ver = relation_mut(&mut s, 0, 2).version;
        s.diplomacy
            .as_mut()
            .unwrap()
            .proposals
            .push(diplomacy::PeaceProposal {
                settlement: None,
                explanation: None,
                id: ProposalId(777),
                kind: TreatyKind::Peace,
                from: TeamId(2),
                to: TeamId(0),
                proposer: PlayerId(2),
                created_turn: 53,
                respond_by: 59,
                relation_version: ver,
                gold: 0,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: Vec::new(),
                consents: vec![TeamId(2)],
                needs: vec![TeamId(0)],
                required_teams: vec![TeamId(2), TeamId(0)],
            });
        visibility::update_explored(&mut s);
        s
    };

    let s1 = build_state(false, 20);
    let s2 = build_state(true, 180);
    let fixed_armies = [(PlayerId(0), 100), (PlayerId(1), 100), (PlayerId(2), 120)];
    let mut v1 = player_view(&s1, PlayerId(0));
    let mut v2 = player_view(&s2, PlayerId(0));
    set_armies(&mut v1, &fixed_armies);
    set_armies(&mut v2, &fixed_armies);

    // Precondition: asymmetric sight (Rome sees Egypt's Pikemen; Egypt cannot see Rome).
    assert!(
        v1.units
            .iter()
            .any(|u| u.owner == PlayerId(2) && u.pos == h(6, 8)),
        "precondition: Rome on Hills must see Egyptian Pikeman at (6, 8)"
    );
    assert!(
        !legatum_core::los::sees(h(6, 8), h(4, 8), |p| v1.tile(p).and_then(|t| t.terrain)),
        "precondition: Egyptian Pikeman on Plains must NOT see Rome through the Forest ring"
    );

    let make_normal =
        || ScriptedBrain::with_difficulty(Faction::Rome, 17, PlayerId(0), AiDifficulty::Normal);

    // 1. Pillar 5 quote invariance: hidden HP (20 vs 180) and hidden enemy units must not leak.
    let q1 = make_normal().suggest_deal_gold(&v1, TeamId(2), TreatyKind::Peace, 0, 999, 999);
    let q2 = make_normal().suggest_deal_gold(&v2, TeamId(2), TreatyKind::Peace, 0, 999, 999);
    assert!(
        matches!(q1, legatum_ai::DealSuggestion::Accepted { gold, affordable: true } if gold >= 150),
        "asymmetric-sight quote must keep -15 recruiter cap (>=150g), got {q1:?}"
    );
    assert_eq!(
        q1, q2,
        "hidden city HP and fogged enemy units must not alter asymmetric-sight Peace quote (Pillar 5)"
    );

    // 2. Live turn emits a legal Peace counter-offer and ZERO duplicate orders to Egypt.
    let orders = make_normal().orders(&v1);
    let egypt_diplo: Vec<&Order> = orders
        .iter()
        .filter(|o| match o {
            Order::ProposeTreaty { to, .. } | Order::ProposeSettlement { to, .. } => {
                *to == TeamId(2)
            }
            Order::RespondToProposal { proposal, .. } => *proposal == ProposalId(777),
            _ => false,
        })
        .collect();
    assert_eq!(
        egypt_diplo.len(),
        1,
        "must emit exactly one diplomatic order to Egypt (no duplicate decline + counter-offer): {orders:?}"
    );
    assert!(
        matches!(
            egypt_diplo[0],
            Order::ProposeTreaty {
                to: TeamId(2),
                kind: TreatyKind::Peace,
                ..
            }
        ),
        "asymmetric-sight collapsing recruiter must counter-offer Peace to Egypt: {orders:?}"
    );

    // 3. `resolve_turn` legally replaces #777 with Rome's survival Peace counter-offer.
    let (after, events) = resolve_player(&s1, PlayerId(0), orders);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::OrderFailed { player, .. } if *player == PlayerId(0))),
        "Rome's Peace counter-offer must resolve without OrderFailed: {events:?}"
    );
    let after_props = &after.diplomacy.as_ref().unwrap().proposals;
    assert!(
        !after_props.iter().any(|p| p.id == ProposalId(777)),
        "Egypt's #777 must be replaced by Rome's counter-offer: {after_props:?}"
    );
    assert!(
        after_props
            .iter()
            .any(|p| { p.from == TeamId(0) && p.to == TeamId(2) && p.kind == TreatyKind::Peace }),
        "Rome's survival Peace counter-offer must stand open to Egypt: {after_props:?}"
    );
}

#[test]
fn r4_1b_asymmetric_sight_emergency_counteroffer_bypasses_peace_cooldown() {
    // Astra's paired regression: same Hills + 6-Forests asymmetric-sight collapsing recruiter
    // fixture, with `settlement: Some(Default::default())` (as `core` attaches to ordinary Peace)
    // and an active `PeaceCooldown` (`retry_turn: 61`) on Rome -> Egypt.
    // 1. Incoming ordinary Peace `#777` + active `PeaceCooldown`: Normal MUST counter-offer Peace,
    //    `resolve_turn` must have zero `OrderFailed` and replace `#777` cleanly, and deal quotes
    //    must stay Pillar-5-invariant.
    // 2. Paired control without `#777`: the active `PeaceCooldown` MUST still block unsolicited
    //    outgoing Peace.
    let build_state = |extra_hidden_enemy: bool, hidden_hp: i32, with_incoming: bool| {
        let mut s = common::flat_game_with(
            31,
            24,
            16,
            legatum_core::state::Map::new(24, 16, Terrain::Plains),
            &[Faction::Rome, Faction::Athens, Faction::Egypt],
            |setup| {
                setup.deals = true;
            },
        );
        s.turn = 55;
        let teams = s.teams();
        if let Some(d) = s.diplomacy.as_mut() {
            d.meet_all(&teams);
        }
        let rome_pos = h(4, 8);
        s.map.get_mut(rome_pos).unwrap().terrain = Terrain::Hills;
        for nb in rome_pos.neighbors() {
            if let Some(t) = s.map.get_mut(nb) {
                t.terrain = Terrain::Forest;
            }
        }
        let rome_c = found_city_at(&mut s, PlayerId(0), rome_pos);
        found_city_at(&mut s, PlayerId(1), h(4, 13));
        found_city_at(&mut s, PlayerId(2), h(18, 8));
        s.cities.get_mut(&rome_c).unwrap().hp = hidden_hp;
        spawn_unit(&mut s, PlayerId(2), UnitKind::Pikeman, h(6, 8));
        spawn_unit(&mut s, PlayerId(2), UnitKind::Pikeman, h(6, 7));
        spawn_unit(&mut s, PlayerId(2), UnitKind::Pikeman, h(6, 9));
        if extra_hidden_enemy {
            spawn_unit(&mut s, PlayerId(2), UnitKind::Pikeman, h(16, 2));
        }
        set_relation(&mut s, 0, 1, RelationState::Alliance, 35);
        relation_mut(&mut s, 0, 1).security = Some(diplomacy::SecurityTreaty {
            id: 1,
            started_turn: 35,
            protected_until: 45,
            coalition_target: None,
        });
        set_relation(&mut s, 0, 2, RelationState::War, 40);
        {
            let r = relation_mut(&mut s, 0, 2);
            r.war_id = Some(11);
            r.declarers = vec![TeamId(0)];
        }
        set_relation(&mut s, 1, 2, RelationState::War, 55);
        {
            let r = relation_mut(&mut s, 1, 2);
            r.war_id = Some(11);
            r.declarers = vec![TeamId(1)];
        }
        let ver = relation_mut(&mut s, 0, 2).version;
        let d = s.diplomacy.as_mut().unwrap();
        d.peace_cooldowns.push(diplomacy::PeaceCooldown {
            from: TeamId(0),
            to: TeamId(2),
            kind: TreatyKind::Peace,
            retry_turn: 61,
        });
        if with_incoming {
            d.proposals.push(diplomacy::PeaceProposal {
                settlement: Some(Default::default()),
                explanation: None,
                id: ProposalId(777),
                kind: TreatyKind::Peace,
                from: TeamId(2),
                to: TeamId(0),
                proposer: PlayerId(2),
                created_turn: 53,
                respond_by: 59,
                relation_version: ver,
                gold: 0,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: Vec::new(),
                consents: vec![TeamId(2)],
                needs: vec![TeamId(0)],
                required_teams: vec![TeamId(2), TeamId(0)],
            });
        }
        visibility::update_explored(&mut s);
        s
    };

    let fixed_armies = [(PlayerId(0), 100), (PlayerId(1), 100), (PlayerId(2), 120)];
    let s1 = build_state(false, 20, true);
    let s2 = build_state(true, 180, true);
    let mut v1 = player_view(&s1, PlayerId(0));
    let mut v2 = player_view(&s2, PlayerId(0));
    set_armies(&mut v1, &fixed_armies);
    set_armies(&mut v2, &fixed_armies);

    let make_normal =
        || ScriptedBrain::with_difficulty(Faction::Rome, 17, PlayerId(0), AiDifficulty::Normal);

    // 1. Quotes stay Pillar-5-invariant even with PeaceCooldown + settlement: Some(Default).
    let q1 = make_normal().suggest_deal_gold(&v1, TeamId(2), TreatyKind::Peace, 0, 999, 999);
    let q2 = make_normal().suggest_deal_gold(&v2, TeamId(2), TreatyKind::Peace, 0, 999, 999);
    assert!(
        matches!(q1, legatum_ai::DealSuggestion::Accepted { gold, affordable: true } if gold >= 150),
        "asymmetric-sight quote with PeaceCooldown must keep -15 cap (>=150g), got {q1:?}"
    );
    assert_eq!(
        q1, q2,
        "hidden HP and fogged enemy must not alter quote under PeaceCooldown (Pillar 5)"
    );

    // 2. Emergency counter-offer bypasses unsolicited PeaceCooldown and replaces #777 cleanly.
    let orders = make_normal().orders(&v1);
    let egypt_diplo: Vec<&Order> = orders
        .iter()
        .filter(|o| match o {
            Order::ProposeTreaty { to, .. } | Order::ProposeSettlement { to, .. } => {
                *to == TeamId(2)
            }
            Order::RespondToProposal { proposal, .. } => *proposal == ProposalId(777),
            _ => false,
        })
        .collect();
    assert_eq!(
        egypt_diplo.len(),
        1,
        "must emit exactly one diplomatic order to Egypt under PeaceCooldown: {orders:?}"
    );
    assert!(
        matches!(
            egypt_diplo[0],
            Order::ProposeTreaty {
                to: TeamId(2),
                kind: TreatyKind::Peace,
                ..
            }
        ),
        "collapsing recruiter must counter-offer free Peace despite PeaceCooldown: {orders:?}"
    );

    let (after, events) = resolve_player(&s1, PlayerId(0), orders);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::OrderFailed { player, .. } if *player == PlayerId(0))),
        "emergency Peace counter-offer under PeaceCooldown must have zero OrderFailed: {events:?}"
    );
    let after_props = &after.diplomacy.as_ref().unwrap().proposals;
    assert!(
        !after_props.iter().any(|p| p.id == ProposalId(777)),
        "Egypt's #777 must be replaced by Rome's counter-offer: {after_props:?}"
    );
    assert!(
        after_props
            .iter()
            .any(|p| p.from == TeamId(0) && p.to == TeamId(2) && p.kind == TreatyKind::Peace),
        "Rome's Peace counter-offer must stand open to Egypt: {after_props:?}"
    );

    // 3. Control: without an incoming Peace proposal, the active PeaceCooldown still blocks
    //    unsolicited outgoing Peace even when collapsing.
    let s_ctrl = build_state(false, 20, false);
    let mut v_ctrl = player_view(&s_ctrl, PlayerId(0));
    set_armies(&mut v_ctrl, &fixed_armies);
    let ctrl_orders = make_normal().orders(&v_ctrl);
    assert!(
        !ctrl_orders.iter().any(|o| matches!(
            o,
            Order::ProposeTreaty {
                to: TeamId(2),
                kind: TreatyKind::Peace,
                ..
            }
        )),
        "ordinary PeaceCooldown must still block unsolicited Peace without an incoming offer: {ctrl_orders:?}"
    );
}

#[test]
fn r4_1b_tired_zero_city_settlement_preserved_during_recruiter_window() {
    // Reproduces Astra's Blocker 1: war since T40 with 15 lost units -> weariness 72 (>= TIRED_AT 60),
    // zero occupied cities, no imposition, and a newly recruited ally in the same war_id.
    // Normal MUST emit `Order::ProposeSettlement { to: enemy, cities: [], impose: false, .. }`
    // at recruit join ages 0, 1, AND 2 (never suppressed by the recruiter ordinary-Peace window).
    for join_age in 0..=2u32 {
        let mut s = common::flat_game_with(
            11,
            36,
            24,
            legatum_core::state::Map::new(36, 24, Terrain::Grassland),
            &[Faction::Rome, Faction::Germany, Faction::Athens],
            |setup| {
                setup.deals = true;
            },
        );
        s.turn = 44;
        let teams = s.teams();
        if let Some(d) = s.diplomacy.as_mut() {
            d.meet_all(&teams);
        }
        for &(x, y) in &[(6, 6), (6, 12)] {
            let id = found_city_at(&mut s, PlayerId(0), h(x, y));
            s.cities.get_mut(&id).unwrap().population = 5;
        }
        for &(x, y) in &[(14, 6), (14, 11), (14, 16), (20, 11)] {
            let id = found_city_at(&mut s, PlayerId(1), h(x, y));
            s.cities.get_mut(&id).unwrap().population = 5;
        }
        let c_ally = found_city_at(&mut s, PlayerId(2), h(27, 11));
        s.cities.get_mut(&c_ally).unwrap().population = 5;
        for p in &mut s.players {
            for i in 0..s.map.tiles.len() {
                p.explored.set(i);
            }
        }
        // Balanced forces far from cities (no city falling, no collapsing, no occupied cities).
        for y in 7..12 {
            spawn_unit(&mut s, PlayerId(0), UnitKind::Horseman, h(9, y));
            spawn_unit(&mut s, PlayerId(1), UnitKind::Horseman, h(17, y));
        }
        for y in 9..13 {
            spawn_unit(&mut s, PlayerId(2), UnitKind::Horseman, h(25, y));
        }
        // Rome (Team 0) allied with Athens (Team 2) since T20; war with Germany (Team 1) since T40,
        // war_id = 7. Athens joined war_id = 7 at `44 - join_age` (strictly after T40).
        set_relation(&mut s, 0, 2, RelationState::Alliance, 20);
        relation_mut(&mut s, 0, 2).security = Some(diplomacy::SecurityTreaty {
            id: 1,
            started_turn: 20,
            protected_until: 30,
            coalition_target: None,
        });
        set_relation(&mut s, 0, 1, RelationState::War, 40);
        {
            let r = relation_mut(&mut s, 0, 1);
            r.war_id = Some(7);
            r.declarers = vec![TeamId(0)];
        }
        let ally_join_turn = s.turn - join_age;
        set_relation(&mut s, 2, 1, RelationState::War, ally_join_turn);
        {
            let r = relation_mut(&mut s, 2, 1);
            r.war_id = Some(7);
            r.declarers = vec![TeamId(2)];
        }
        // WarToll: since T40, Rome lost 15 units -> weariness = 4*3 + 15*4 = 72 (>= TIRED_AT 60).
        s.diplomacy
            .as_mut()
            .unwrap()
            .limited
            .tolls
            .push(legatum_core::limited_wars::WarToll {
                a: TeamId(0),
                b: TeamId(1),
                since: 40,
                units_lost: [15, 0],
                cities_destroyed: [0; 2],
            });
        visibility::update_explored(&mut s);

        let v = player_view(&s, PlayerId(0));
        let front = v
            .diplomacy
            .limited
            .as_ref()
            .expect("limited wars view")
            .wars
            .iter()
            .find(|f| f.enemy == TeamId(1))
            .expect("precondition: active war front with Germany");
        assert_eq!(
            front.mine.total, 72,
            "precondition: Rome weariness must be 72 (>= TIRED_AT 60) at join_age={join_age}"
        );
        assert!(
            !front.imposed_on,
            "precondition: war must not be imposed at join_age={join_age}"
        );
        assert!(
            !v.cities.iter().any(|c| c.occupied_from.is_some()),
            "precondition: zero occupied cities at join_age={join_age}"
        );

        let mut brain =
            ScriptedBrain::with_difficulty(Faction::Rome, 17, PlayerId(0), AiDifficulty::Normal);
        let orders = brain.orders(&v);
        assert!(
            orders.iter().any(|o| matches!(
                o,
                Order::ProposeSettlement {
                    to: TeamId(1),
                    cities,
                    impose: false,
                    ..
                } if cities.is_empty()
            )),
            "genuinely tired (weariness 72) 0-city ProposeSettlement must be preserved at join_age={join_age}: {orders:?}"
        );
    }
}

/// R5 Mutation Family 5 + 6 + 7 integration test:
/// - Pillar 5: matched states varying ONLY private unseen own unit positions (no terrain edits,
///   byte-for-byte identical asker `PlayerView`, and verified `Credible` vs `Unreachable` voluntary
///   call readiness on the two states) produce identical quotes (with at least one `Accepted` quote
///   for each of `Alliance`, `Trade`, `OpenBorders`, and `Peace`), identical live incoming replies,
///   live-reply == quote parity, and monotone `-999..=999` Gold frontiers.
/// - Cost: ordinary turn with no eligible call, qualifying outgoing Alliance offer, or shared war
///   executes ZERO allied route queries (`last_allied_route_queries == 0`).
/// - Mutation Family 7: `#91`-style captured-city settlement is accepted via `settlement_answer`
///   during the recruiter window while the matched zero-terms ordinary Peace offer is capped/declined.
#[test]
fn r5_mut6_mut7_pillar5_full_frontier_ordinary_turn_zero_queries_and_city_settlement_control() {
    use legatum_ai::DealSuggestion;
    use legatum_core::diplomacy::{
        PeaceProposal, ProposalId, RelationState, ResourceTerm, TreatyKind, WarCall,
    };
    use legatum_core::industry::SupplyKind;
    use legatum_core::limited_wars::{Claim, Settlement};

    let mut setup = GameSetup::all_ai(77_105);
    setup.players.truncate(4);
    setup.players[0].faction = Faction::Rome;
    setup.players[1].faction = Faction::Egypt;
    setup.players[2].faction = Faction::Germany;
    setup.players[3].faction = Faction::India;
    setup.deals = true;
    setup.industry = true;
    let mut s = new_game(&setup);
    s.turn = 60;
    s.players[0].gold = 600;
    s.players[1].gold = 600;
    {
        let d = s.diplomacy.as_mut().unwrap();
        for a in 0..4u8 {
            for b in (a + 1)..4u8 {
                d.meet(TeamId(a), TeamId(b));
            }
        }
    }
    visibility::update_explored(&mut s);

    // 1. Ordinary turn (no shared war, no incoming call, no qualifying offensive Alliance offer):
    //    `last_allied_route_queries` MUST be 0!
    let v_ord = player_view(&s, PlayerId(0));
    let mut brain_ord =
        ScriptedBrain::with_difficulty(Faction::Rome, 11, PlayerId(0), AiDifficulty::Normal);
    let _ = brain_ord.orders(&v_ord);
    assert_eq!(
        brain_ord.last_allied_route_queries, 0,
        "ordinary turn with no eligible call/shared war must execute 0 allied route queries"
    );

    // 2. Pillar 5 invariance with real `Credible` vs `Unreachable` call readiness:
    //    Flat 36x18 Plains world with road linking Egypt (h(4, 9)) and Rome (h(10, 9)), Germany
    //    at h(32, 9) (explored by Rome, at War with Egypt). Only Rome's two unseen Spearmen move
    //    between h(28, 9..=10) (Ready/Credible, 1 turn to Germany's ring-2) and h(12, 9..=10)
    //    (Unreachable, 9 turns > 4-decision budget). Both positions are outside Egypt's vision,
    //    so Egypt's `PlayerView` is byte-for-byte identical across `s_a` and `s_b`.
    let mut base_p5 = common::flat_game_with(
        77_105,
        36,
        18,
        legatum_core::state::Map::new(36, 18, Terrain::Plains),
        &[Faction::Athens, Faction::Egypt, Faction::Germany],
        |st| {
            st.deals = true;
            st.industry = true;
        },
    );
    base_p5.turn = 1;
    base_p5.map.roaded = true;
    for p in &mut base_p5.players {
        p.gold = 1200;
    }
    {
        let teams = base_p5.teams();
        if let Some(d) = base_p5.diplomacy.as_mut() {
            d.meet_all(&teams);
        }
    }
    base_p5.turn = 60;
    let rome_p5_cap = found_city_at(&mut base_p5, PlayerId(0), h(10, 9));
    let egypt_p5_cap = found_city_at(&mut base_p5, PlayerId(1), h(4, 9));
    found_city_at(&mut base_p5, PlayerId(2), h(32, 9));
    for cid in [rome_p5_cap, egypt_p5_cap] {
        if let Some(c) = base_p5.cities.get_mut(&cid) {
            c.population = 8;
            c.buildings.insert(BuildingKind::Market);
            c.buildings.insert(BuildingKind::Bank);
            c.buildings.insert(BuildingKind::StockExchange);
        }
    }
    for x in 4..=10 {
        if let Some(t) = base_p5.map.get_mut(h(x, 9)) {
            t.road = 0x3f;
        }
        if let Some(idx) = base_p5.map.index(h(x, 9)) {
            base_p5.players[1].explored.set(idx);
        }
    }
    // Egypt units stay within Egypt's western sector x <= 4; weak Germany far east.
    spawn_unit(&mut base_p5, PlayerId(1), UnitKind::Spearman, h(3, 8));
    spawn_unit(&mut base_p5, PlayerId(1), UnitKind::Spearman, h(3, 10));
    spawn_unit(&mut base_p5, PlayerId(2), UnitKind::Spearman, h(32, 8));
    set_relation(&mut base_p5, 1, 2, RelationState::War, 50);
    {
        let r12 = relation_mut(&mut base_p5, 1, 2);
        r12.war_id = Some(9);
        r12.declarers = vec![TeamId(1)];
    }
    // Rome has explored the full map (so Germany's city at h(32, 9) and the Plains corridor are
    // explored, never Inconclusive); Egypt's exploration is untouched.
    let n_tiles = base_p5.map.tiles.len();
    for i in 0..n_tiles {
        base_p5.players[0].explored.set(i);
    }

    let mut s_a = base_p5.clone();
    spawn_unit(&mut s_a, PlayerId(0), UnitKind::Spearman, h(28, 9));
    spawn_unit(&mut s_a, PlayerId(0), UnitKind::Spearman, h(28, 10));
    let mut s_b = base_p5.clone();
    spawn_unit(&mut s_b, PlayerId(0), UnitKind::Spearman, h(12, 9));
    spawn_unit(&mut s_b, PlayerId(0), UnitKind::Spearman, h(12, 10));
    visibility::update_explored(&mut s_a);
    visibility::update_explored(&mut s_b);

    let apply_standings = |v: &mut PlayerView| {
        for st in &mut v.standings {
            st.target = 10;
            st.vp = if st.team == TeamId(2) { 8 } else { 2 };
            st.victory_hold = None;
        }
    };

    // 2a. Asker's (Egypt's) PlayerView MUST be identical across `s_a` and `s_b`.
    assert_eq!(
        player_view(&s_a, PlayerId(1)),
        player_view(&s_b, PlayerId(1)),
        "precondition: asker's PlayerView must be identical when only hidden units move"
    );

    // 2b. Prove call readiness genuinely differs (`Credible` on `s_a` vs `Unreachable` on `s_b`)
    //     by dispatching a live voluntary WarCall from Egypt against Germany.
    let call_accepts = |base: &legatum_core::state::GameState| -> bool {
        let mut sc = base.clone();
        set_relation(&mut sc, 0, 1, RelationState::Alliance, 20);
        let ally_ver = relation_mut(&mut sc, 0, 1).version;
        let war_ver = relation_mut(&mut sc, 1, 2).version;
        sc.diplomacy.as_mut().unwrap().calls.push(WarCall {
            id: ProposalId(777),
            team: TeamId(0),
            ally: TeamId(1),
            target: TeamId(2),
            created_turn: 60,
            respond_by: 61,
            alliance_version: ally_ver,
            war_version: war_ver,
        });
        visibility::update_explored(&mut sc);
        let mut vc = player_view(&sc, PlayerId(0));
        apply_standings(&mut vc);
        let mut bc =
            ScriptedBrain::with_difficulty(Faction::Athens, 17, PlayerId(0), AiDifficulty::Normal);
        let oc = bc.orders(&vc);
        oc.iter().any(|o| {
            matches!(
                o,
                Order::RespondToProposal {
                    proposal: ProposalId(777),
                    accept: true,
                    ..
                }
            )
        })
    };
    assert!(
        call_accepts(&s_a),
        "precondition: s_a must be Credible and accept voluntary call against Germany"
    );
    assert!(
        !call_accepts(&s_b),
        "precondition: s_b must be Unreachable and decline voluntary call against Germany"
    );

    let mut va = player_view(&s_a, PlayerId(0));
    let mut vb = player_view(&s_b, PlayerId(0));
    apply_standings(&mut va);
    apply_standings(&mut vb);
    assert_eq!(va.players[0].army, vb.players[0].army);

    // 2c. Quote invariance across Alliance, Trade, OpenBorders (gpt = 0, 5) with at least one
    //     `DealSuggestion::Accepted` per kind, plus live-reply == quote parity & `-999..=999` sweep.
    let rel_ver_a = relation_mut(&mut s_a, 0, 1).version;
    for &kind in &[
        TreatyKind::Alliance,
        TreatyKind::Trade,
        TreatyKind::OpenBorders,
    ] {
        let mut saw_accepted = false;
        let mut last_qa = None;
        let mut threshold_gold = None;
        for gpt in [0, 5] {
            let ba = ScriptedBrain::with_difficulty(
                Faction::Athens,
                17,
                PlayerId(0),
                AiDifficulty::Normal,
            );
            let bb = ScriptedBrain::with_difficulty(
                Faction::Athens,
                17,
                PlayerId(0),
                AiDifficulty::Normal,
            );
            let qa = ba.suggest_deal_gold(&va, TeamId(1), kind, gpt, 999, 999);
            let qb = bb.suggest_deal_gold(&vb, TeamId(1), kind, gpt, 999, 999);
            assert_eq!(qa, qb, "Pillar 5 quote mismatch for {kind:?} gpt={gpt}");
            if let DealSuggestion::Accepted { gold, .. } = qa {
                saw_accepted = true;
                if gpt == 0 {
                    threshold_gold = Some(gold);
                }
            }
            last_qa = Some(qa);
        }
        assert!(
            saw_accepted,
            "precondition: {kind:?} must produce at least one DealSuggestion::Accepted quote (last={last_qa:?}, gpt={}, gold={}, comm={:?}, act={:?})",
            va.economy.gold_per_turn.total,
            va.economy.gold,
            va.diplomacy.commercial_partners,
            va.diplomacy
                .actions
                .iter()
                .find(|a| matches!(a.order, Order::ProposeTreaty { to: TeamId(1), kind: k, .. } if k == kind))
        );
        let mut sweep = vec![-999, -400, -100, 0, 100, 400, 999];
        if let Some(q) = threshold_gold {
            if q > -999 {
                sweep.push(q - 1);
            }
            sweep.push(q);
        }
        sweep.sort_unstable();
        sweep.dedup();
        let mut prev_accepted = false;
        for gold in sweep {
            let mut sa_i = s_a.clone();
            let mut sb_i = s_b.clone();
            for st in [&mut sa_i, &mut sb_i] {
                st.diplomacy
                    .as_mut()
                    .unwrap()
                    .proposals
                    .push(PeaceProposal {
                        id: ProposalId(500),
                        kind,
                        from: TeamId(1),
                        to: TeamId(0),
                        proposer: PlayerId(1),
                        created_turn: 59,
                        respond_by: 60,
                        relation_version: rel_ver_a,
                        gold,
                        gold_per_turn: 0,
                        food_per_turn: 0,
                        resources: Vec::new(),
                        consents: vec![TeamId(1)],
                        needs: vec![TeamId(0)],
                        required_teams: vec![TeamId(1), TeamId(0)],
                        settlement: None,
                        explanation: None,
                    });
                visibility::update_explored(st);
            }
            let mut via = player_view(&sa_i, PlayerId(0));
            let mut vib = player_view(&sb_i, PlayerId(0));
            apply_standings(&mut via);
            apply_standings(&mut vib);
            let mut ba = ScriptedBrain::with_difficulty(
                Faction::Athens,
                17,
                PlayerId(0),
                AiDifficulty::Normal,
            );
            let mut bb = ScriptedBrain::with_difficulty(
                Faction::Athens,
                17,
                PlayerId(0),
                AiDifficulty::Normal,
            );
            let ra = ba.orders(&via).into_iter().find(|o| {
                matches!(o, Order::RespondToProposal { proposal, .. } if *proposal == ProposalId(500))
            });
            let rb = bb.orders(&vib).into_iter().find(|o| {
                matches!(o, Order::RespondToProposal { proposal, .. } if *proposal == ProposalId(500))
            });
            assert_eq!(
                ra, rb,
                "Pillar 5 incoming {kind:?} reply mismatch at gold={gold}"
            );
            let acc = matches!(ra, Some(Order::RespondToProposal { accept: true, .. }));
            assert!(
                !prev_accepted || acc,
                "{kind:?} reply must be monotone in Gold at gold={gold}"
            );
            if let Some(q) = threshold_gold {
                if gold == q {
                    assert!(
                        acc,
                        "live-reply == quote parity: {kind:?} must accept at quoted gold={q}"
                    );
                } else if gold == q - 1 {
                    assert!(
                        !acc,
                        "live-reply == quote parity: {kind:?} must decline at q-1={}",
                        q - 1
                    );
                }
            }
            prev_accepted = acc;
        }
    }

    // 2d. Peace quote invariance across `s_a` vs `s_b`, with `Accepted` quote, GPT/goods/food
    //     incoming check, and `-999..=999` monotonicity + live-reply == quote parity.
    let mut s_pa = s_a.clone();
    let mut s_pb = s_b.clone();
    for st in [&mut s_pa, &mut s_pb] {
        set_relation(st, 0, 1, RelationState::War, 45);
        let r = relation_mut(st, 0, 1);
        r.war_id = Some(12);
        r.declarers = vec![TeamId(1)];
        visibility::update_explored(st);
    }
    assert_eq!(
        player_view(&s_pa, PlayerId(1)),
        player_view(&s_pb, PlayerId(1)),
        "precondition: Peace asker PlayerView must be identical"
    );
    let mut vpa = player_view(&s_pa, PlayerId(0));
    let mut vpb = player_view(&s_pb, PlayerId(0));
    apply_standings(&mut vpa);
    apply_standings(&mut vpb);
    let mut peace_accepted_gold = None;
    for gpt in [0, 5] {
        let ba =
            ScriptedBrain::with_difficulty(Faction::Athens, 17, PlayerId(0), AiDifficulty::Normal);
        let bb =
            ScriptedBrain::with_difficulty(Faction::Athens, 17, PlayerId(0), AiDifficulty::Normal);
        let qa = ba.suggest_deal_gold(&vpa, TeamId(1), TreatyKind::Peace, gpt, 999, 999);
        let qb = bb.suggest_deal_gold(&vpb, TeamId(1), TreatyKind::Peace, gpt, 999, 999);
        assert_eq!(qa, qb, "Pillar 5 Peace quote mismatch at gpt={gpt}");
        if gpt == 0
            && let DealSuggestion::Accepted { gold, .. } = qa
        {
            peace_accepted_gold = Some(gold);
        }
    }
    let pq = peace_accepted_gold
        .expect("precondition: Peace must produce DealSuggestion::Accepted at gpt=0");
    let peace_ver = relation_mut(&mut s_pa, 0, 1).version;
    let mut p_sweep = vec![-999, -400, 0, 400, 999, pq];
    if pq > -999 {
        p_sweep.push(pq - 1);
    }
    p_sweep.sort_unstable();
    p_sweep.dedup();
    let mut prev_p = false;
    for gold in p_sweep {
        let mut spa_i = s_pa.clone();
        let mut spb_i = s_pb.clone();
        for st in [&mut spa_i, &mut spb_i] {
            st.diplomacy
                .as_mut()
                .unwrap()
                .proposals
                .push(PeaceProposal {
                    id: ProposalId(501),
                    kind: TreatyKind::Peace,
                    from: TeamId(1),
                    to: TeamId(0),
                    proposer: PlayerId(1),
                    created_turn: 59,
                    respond_by: 60,
                    relation_version: peace_ver,
                    gold,
                    gold_per_turn: 0,
                    food_per_turn: 0,
                    resources: Vec::new(),
                    consents: vec![TeamId(1)],
                    needs: vec![TeamId(0)],
                    required_teams: vec![TeamId(1), TeamId(0)],
                    settlement: None,
                    explanation: None,
                });
            visibility::update_explored(st);
        }
        let mut via = player_view(&spa_i, PlayerId(0));
        let mut vib = player_view(&spb_i, PlayerId(0));
        apply_standings(&mut via);
        apply_standings(&mut vib);
        let mut ba =
            ScriptedBrain::with_difficulty(Faction::Athens, 17, PlayerId(0), AiDifficulty::Normal);
        let mut bb =
            ScriptedBrain::with_difficulty(Faction::Athens, 17, PlayerId(0), AiDifficulty::Normal);
        let ra = ba.orders(&via).into_iter().find(|o| {
            matches!(o, Order::RespondToProposal { proposal, .. } if *proposal == ProposalId(501))
        });
        let rb = bb.orders(&vib).into_iter().find(|o| {
            matches!(o, Order::RespondToProposal { proposal, .. } if *proposal == ProposalId(501))
        });
        assert_eq!(
            ra, rb,
            "Pillar 5 incoming Peace reply mismatch at gold={gold}"
        );
        let acc = matches!(ra, Some(Order::RespondToProposal { accept: true, .. }));
        assert!(
            !prev_p || acc,
            "Peace reply must be monotone at gold={gold}"
        );
        if gold == pq {
            assert!(acc, "Peace live-reply must accept at quoted gold={pq}");
        } else if gold == pq - 1 {
            assert!(!acc, "Peace live-reply must decline at pq-1={}", pq - 1);
        }
        prev_p = acc;
    }
    // Also verify incoming Alliance with GPT, food, and strategic goods stays invariant.
    for gold in [-999, 0, 999] {
        let mut sa_i = s_a.clone();
        let mut sb_i = s_b.clone();
        for st in [&mut sa_i, &mut sb_i] {
            st.diplomacy
                .as_mut()
                .unwrap()
                .proposals
                .push(PeaceProposal {
                    id: ProposalId(502),
                    kind: TreatyKind::Alliance,
                    from: TeamId(1),
                    to: TeamId(0),
                    proposer: PlayerId(1),
                    created_turn: 60,
                    respond_by: 61,
                    relation_version: rel_ver_a,
                    gold,
                    gold_per_turn: 2,
                    food_per_turn: 2,
                    resources: vec![ResourceTerm {
                        resource: SupplyKind::Iron,
                        amount: 5,
                    }],
                    consents: vec![TeamId(1)],
                    needs: vec![TeamId(0)],
                    required_teams: vec![TeamId(1), TeamId(0)],
                    settlement: None,
                    explanation: None,
                });
            visibility::update_explored(st);
        }
        let mut via = player_view(&sa_i, PlayerId(0));
        let mut vib = player_view(&sb_i, PlayerId(0));
        apply_standings(&mut via);
        apply_standings(&mut vib);
        let mut ba =
            ScriptedBrain::with_difficulty(Faction::Athens, 17, PlayerId(0), AiDifficulty::Normal);
        let mut bb =
            ScriptedBrain::with_difficulty(Faction::Athens, 17, PlayerId(0), AiDifficulty::Normal);
        let ra = ba.orders(&via).into_iter().find(|o| {
            matches!(o, Order::RespondToProposal { proposal, .. } if *proposal == ProposalId(502))
        });
        let rb = bb.orders(&vib).into_iter().find(|o| {
            matches!(o, Order::RespondToProposal { proposal, .. } if *proposal == ProposalId(502))
        });
        assert_eq!(
            ra, rb,
            "Pillar 5 incoming Alliance reply with GPT/goods/food mismatch at gold={gold}"
        );
    }

    // 3. Mutation Family 7: captured-city settlement (`#91` style) is accepted via
    //    `settlement_answer` during recruiter window (`join_age = 1`), while a matched ordinary
    //    zero-terms Peace with no city claims (which accepts without the recruiter cap) is
    //    declined by `cap_recruiter_peace`.
    let mut s_set = common::flat_game_with(
        47,
        24,
        16,
        legatum_core::state::Map::new(24, 16, Terrain::Plains),
        &[Faction::Rome, Faction::Egypt, Faction::Germany],
        |setup| {
            setup.deals = true;
        },
    );
    s_set.turn = 60;
    {
        let teams = s_set.teams();
        if let Some(d) = s_set.diplomacy.as_mut() {
            d.meet_all(&teams);
        }
    }
    found_city_at(&mut s_set, PlayerId(0), h(4, 4));
    let _egypt_cap = found_city_at(&mut s_set, PlayerId(1), h(18, 4));
    let egypt_second = found_city_at(&mut s_set, PlayerId(1), h(12, 8));
    found_city_at(&mut s_set, PlayerId(2), h(4, 12));
    for x in [3, 5] {
        spawn_unit(&mut s_set, PlayerId(0), UnitKind::Spearman, h(x, 5));
        spawn_unit(&mut s_set, PlayerId(2), UnitKind::Spearman, h(x, 11));
    }
    for x in [17, 19, 20] {
        spawn_unit(&mut s_set, PlayerId(1), UnitKind::Spearman, h(x, 5));
    }
    set_relation(&mut s_set, 0, 2, RelationState::Alliance, 10);
    set_relation(&mut s_set, 0, 1, RelationState::War, 45);
    {
        let r01 = relation_mut(&mut s_set, 0, 1);
        r01.war_id = Some(42);
        r01.declarers = vec![TeamId(0)];
    }
    set_relation(&mut s_set, 2, 1, RelationState::War, 59); // strictly later recruit, join_age = 1
    {
        let r21 = relation_mut(&mut s_set, 2, 1);
        r21.war_id = Some(42);
        r21.declarers = vec![TeamId(2)];
    }
    s_set
        .diplomacy
        .as_mut()
        .unwrap()
        .limited
        .tolls
        .push(legatum_core::limited_wars::WarToll {
            a: TeamId(0),
            b: TeamId(1),
            since: 45,
            units_lost: [3, 0], // weariness = 15*3 + 12 = 57 (< TIRED_AT 60)
            cities_destroyed: [0; 2],
        });
    let ver_set = relation_mut(&mut s_set, 0, 1).version;

    // 3a. `#91`-style captured-city settlement: Rome occupies Egypt's second city (Egypt still
    //     holds its capital so Rome cannot `can_impose`), and Egypt concedes `egypt_second`.
    let mut s_city = s_set.clone();
    if let Some(c) = s_city.cities.get_mut(&egypt_second) {
        c.occupied_from = Some(PlayerId(1));
        c.owner = PlayerId(0);
    }
    s_city
        .diplomacy
        .as_mut()
        .unwrap()
        .proposals
        .push(PeaceProposal {
            id: ProposalId(91),
            kind: TreatyKind::Peace,
            from: TeamId(1),
            to: TeamId(0),
            proposer: PlayerId(1),
            created_turn: 60,
            respond_by: 61,
            relation_version: ver_set,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
            consents: vec![TeamId(1)],
            needs: vec![TeamId(0)],
            required_teams: vec![TeamId(1), TeamId(0)],
            settlement: Some(Settlement {
                cities: vec![egypt_second],
                claims: vec![Claim {
                    city: egypt_second,
                    legal: PlayerId(1),
                    holder: PlayerId(0),
                }],
                concession: None,
                imposed: false,
            }),
            explanation: None,
        });
    visibility::update_explored(&mut s_city);
    let vc = player_view(&s_city, PlayerId(0));
    let mut bc =
        ScriptedBrain::with_difficulty(Faction::Rome, 17, PlayerId(0), AiDifficulty::Normal);
    let oc = bc.orders(&vc);
    assert!(
        oc.iter().any(|o| matches!(
            o,
            Order::RespondToProposal { proposal, accept: true, .. } if *proposal == ProposalId(91)
        )),
        "captured-city settlement #91 must be accepted via settlement_answer even during recruiter window: {oc:?}"
    );

    // 3b. Matched ordinary zero-terms Peace with NO occupied cities / NO claims:
    //     - Without the recent recruit (`join_age` outside window), Rome accepts `#92`.
    //     - During the recruiter window (`join_age = 1`), `cap_recruiter_peace` MUST decline `#92`.
    let make_ord_peace = |ally_join_turn: u32| {
        let mut st = s_set.clone();
        set_relation(&mut st, 2, 1, RelationState::War, ally_join_turn);
        {
            let r21 = relation_mut(&mut st, 2, 1);
            r21.war_id = Some(42);
            r21.declarers = vec![TeamId(2)];
        }
        st.diplomacy
            .as_mut()
            .unwrap()
            .proposals
            .push(PeaceProposal {
                id: ProposalId(92),
                kind: TreatyKind::Peace,
                from: TeamId(1),
                to: TeamId(0),
                proposer: PlayerId(1),
                created_turn: 60,
                respond_by: 61,
                relation_version: ver_set,
                gold: 0,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: Vec::new(),
                consents: vec![TeamId(1)],
                needs: vec![TeamId(0)],
                required_teams: vec![TeamId(1), TeamId(0)],
                settlement: Some(Settlement::default()),
                explanation: None,
            });
        visibility::update_explored(&mut st);
        st
    };
    let s_ord_ctrl = make_ord_peace(45); // same turn as Rome -> NOT a strictly later recruit
    let vo_ctrl = player_view(&s_ord_ctrl, PlayerId(0));
    let mut bo_ctrl =
        ScriptedBrain::with_difficulty(Faction::Rome, 17, PlayerId(0), AiDifficulty::Normal);
    let oo_ctrl = bo_ctrl.orders(&vo_ctrl);
    assert!(
        oo_ctrl.iter().any(|o| matches!(
            o,
            Order::RespondToProposal { proposal, accept: true, .. } if *proposal == ProposalId(92)
        )),
        "precondition: matched ordinary zero-terms Peace outside recruiter window must accept: {oo_ctrl:?}"
    );
    let s_ord_p = make_ord_peace(59); // strictly later recruit, join_age = 1
    let vo = player_view(&s_ord_p, PlayerId(0));
    let mut bo =
        ScriptedBrain::with_difficulty(Faction::Rome, 17, PlayerId(0), AiDifficulty::Normal);
    let oo = bo.orders(&vo);
    assert!(
        oo.iter().any(|o| matches!(
            o,
            Order::RespondToProposal { proposal, accept: false, .. } if *proposal == ProposalId(92)
        )),
        "ordinary zero-terms Peace without city claims must be declined during recruiter window: {oo:?}"
    );
}
