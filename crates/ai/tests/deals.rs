//! Deals (rules 61, `GameSetup::deals`): how the AI uses Gold in offers, coalition Gold and Open
//! Borders (`crates/ai/src/deals.rs`).
mod common;

use common::{
    at as h, propose_treaty, resolve_player, set_armies, set_relation, sparta_three_empire_game,
    with_legacy_sparta,
};
use legatum_ai::{Brain, ScriptedBrain};
use legatum_core::diplomacy::{Agreement, ProposalId, RelationState, TreatyKind};
use legatum_core::{game::spawn_unit, *};

/// Three empires, all met, 500 Gold each: Sparta (0) at h(4,6) with five Pikemen, an empire
/// at h(11,6) and one far away at h(24,15). `deals` sets the switch.
fn situation(deals: bool) -> GameState {
    situation_at(deals, h(24, 15))
}

/// `situation` with the third empire's city at `far`.
fn situation_at(deals: bool, far: Hex) -> GameState {
    let mut s = sparta_three_empire_game(deals, far);
    // Every city is known to Sparta (remembered, not in sight).
    visibility::reveal_all_to_team(&mut s, PlayerId(0));
    for p in &mut s.players {
        p.gold = 500;
    }
    s
}

/// The pre-8.8.1 plain-Normal Sparta war policy: Peace judged on strength and danger.
fn brain() -> ScriptedBrain {
    with_legacy_sparta(ScriptedBrain::new(Faction::Sparta, 99, PlayerId(0)))
}

fn choices(view: &PlayerView) -> Vec<Order> {
    brain()
        .orders(view)
        .into_iter()
        .filter(|o| diplomacy::is_diplomatic(o) || matches!(o, Order::GiveGold { .. }))
        .collect()
}

/// Team 2 offers Team 0 a Peace carrying `gold` (resolved, so the offer is on the table).
fn offered(s: &GameState, from: u8, kind: TreatyKind, gold: i32) -> GameState {
    let mut market = s.clone();
    if diplomacy::requires_route(kind, gold, 0, 0, &[]) {
        let seller = PlayerId(from);
        let source = market.cities_of(seller).next().unwrap().pos;
        let target = market.cities_of(PlayerId(0)).next().unwrap().pos;
        roads::connect(&mut market.map, source, &[target]);
        visibility::reveal_all_to_team(&mut market, seller);
    }
    let (mut s, _) = resolve_player(&market, PlayerId(from), vec![propose_treaty(0, kind, gold)]);
    assert_eq!(s.diplomacy.as_ref().unwrap().proposals.len(), 1);
    for p in &mut s.players {
        p.gold = 500;
    }
    s
}

fn at_war(turn: u32, deals: bool) -> GameState {
    let mut s = situation(deals);
    s.turn = turn;
    set_relation(&mut s, 0, 2, RelationState::War, 1);
    // Keep the war front active (a visible enemy vanguard near Sparta's border, easily
    // outweighed by Sparta's five Pikemen so `even` is not endangered).
    spawn_unit(&mut s, PlayerId(2), UnitKind::Spearman, h(6, 6));
    visibility::update_explored(&mut s);
    s
}

fn view_with(s: &GameState, armies: &[(PlayerId, i32)]) -> PlayerView {
    let mut v = player_view(s, PlayerId(0));
    set_armies(&mut v, armies);
    v
}

fn answer(v: &PlayerView) -> bool {
    choices(v)
        .into_iter()
        .find_map(|o| match o {
            Order::RespondToProposal {
                proposal: ProposalId(1),
                accept,
                ..
            } => Some(accept),
            _ => None,
        })
        .expect("an answer to the offer")
}

#[test]
fn a_losing_ai_pays_a_fifth_of_its_gold_for_a_truce_and_only_with_deals_on() {
    let losing = [(PlayerId(0), 40), (PlayerId(2), 100)];
    let even = [(PlayerId(0), 100), (PlayerId(2), 100)];
    let peace = |gold| propose_treaty(2, TreatyKind::Peace, gold);
    // Without deals the offer is plain, as before.
    assert_eq!(choices(&view_with(&at_war(50, false), &losing)), [peace(0)]);
    // Losing (our army 40% of theirs): 20% of 500 Gold.
    assert_eq!(
        choices(&view_with(&at_war(50, true), &losing)),
        [peace(100)]
    );
    // An even war: plain Peace.
    assert_eq!(choices(&view_with(&at_war(50, true), &even)), [peace(0)]);
    // A poor treasury pays nothing rather than a pittance: 20% of 60 is under 20.
    let mut s = at_war(50, true);
    s.players[0].gold = 60;
    assert_eq!(choices(&view_with(&s, &losing)), [peace(0)]);
    // Rich: capped at 200.
    s.players[0].gold = 5000;
    assert_eq!(choices(&view_with(&s, &losing)), [peace(200)]);
}

#[test]
fn a_losing_ai_pays_a_reasonable_price_for_peace_and_an_even_one_pays_nothing() {
    let losing = [(PlayerId(0), 40), (PlayerId(2), 100)];
    let even = [(PlayerId(0), 100), (PlayerId(2), 100)];
    let asked = |gold| offered(&at_war(50, true), 2, TreatyKind::Peace, gold);
    // Losing, 100 of its 500 Gold (the cap is a third, 165): it pays.
    assert!(answer(&view_with(&asked(-100), &losing)));
    // 200 is more than a third of its Gold: refused.
    assert!(!answer(&view_with(&asked(-200), &losing)));
    // Not losing: it would take a free Peace, but pays nothing for one.
    assert!(answer(&view_with(&asked(0), &even)));
    assert!(!answer(&view_with(&asked(-100), &even)));
}

#[test]
fn an_offer_that_asks_for_an_alliance_fee_is_refused() {
    let mut s = situation(true);
    s.turn = 30;
    let s = offered(&s, 1, TreatyKind::Alliance, -50);
    assert!(!answer(&view_with(&s, &[(PlayerId(0), 100)])));
}

/// Sparta at h(4,6), its neighbour (Team 1) at h(11,6) and Team 2 at h(18,6), beyond it.
fn borders(war_beyond: bool) -> GameState {
    let mut s = situation_at(true, h(18, 6));
    s.turn = 50;
    if war_beyond {
        set_relation(&mut s, 0, 2, RelationState::War, 1);
    }
    s
}

const CALM: [(PlayerId, i32); 3] = [(PlayerId(0), 100), (PlayerId(1), 50), (PlayerId(2), 50)];

fn open_borders_offer(to: u8) -> Order {
    propose_treaty(to, TreatyKind::OpenBorders, 0)
}

#[test]
fn open_borders_go_to_a_harmless_neighbour_whose_land_lies_on_the_road_to_war() {
    // Equal armies and Sparta's garrison pulled back (> 5 hexes from Team 1's city at (11,6))
    // so neither side triggers `borders_threat(Threat::Open)`.
    let equal = [(PlayerId(0), 100), (PlayerId(1), 100), (PlayerId(2), 50)];
    let pull_back = |mut s: GameState| {
        for (u, pos) in s
            .units
            .values_mut()
            .zip([h(3, 6), h(4, 6), h(3, 7), h(4, 7), h(2, 6)])
        {
            u.pos = pos;
        }
        visibility::update_explored(&mut s);
        s
    };
    // At War with Team 2 beyond Team 1: offered immediately, and accepted when Team 1 asks.
    let s_clear = pull_back(borders(true));
    assert!(choices(&view_with(&s_clear, &equal)).contains(&open_borders_offer(1)));
    assert!(answer(&view_with(
        &offered(&s_clear, 1, TreatyKind::OpenBorders, 0),
        &equal
    )));
    // When we are strictly stronger next door (`CALM`: 100 vs 50 at distance 7 <= 10) or have
    // Pikemen within 5 hexes of Team 1's city (`borders(true)`), outgoing offers are throttled
    // on non-retry turns (turn 50: 50 % 29 != 1) and retry slowly on turn 59 (59 % 29 == 1),
    // while incoming offers from the harmless neighbour remain accepted.
    assert!(!choices(&view_with(&s_clear, &CALM)).contains(&open_borders_offer(1)));
    assert!(!choices(&view_with(&borders(true), &equal)).contains(&open_borders_offer(1)));
    assert!(answer(&view_with(
        &offered(&s_clear, 1, TreatyKind::OpenBorders, 0),
        &CALM
    )));
    let mut s_retry = borders(true);
    s_retry.turn = 59;
    assert!(choices(&view_with(&s_retry, &CALM)).contains(&open_borders_offer(1)));
    // No war beyond: the road leads nowhere, so neither offered nor accepted...
    let s = pull_back(borders(false));
    assert!(!choices(&view_with(&s, &equal)).contains(&open_borders_offer(1)));
    assert!(!answer(&view_with(
        &offered(&s, 1, TreatyKind::OpenBorders, 0),
        &CALM
    )));
    // ...unless the neighbour pays for passage.
    assert!(answer(&view_with(
        &offered(&s, 1, TreatyKind::OpenBorders, 50),
        &CALM
    )));
    // Never paid for by us.
    assert!(!answer(&view_with(
        &offered(&borders(true), 1, TreatyKind::OpenBorders, -50),
        &CALM
    )));
    // Without deals the AI never offers them (and the view lists no such order).
    let mut s = pull_back(borders(true));
    s.setup.deals = false;
    assert!(!choices(&view_with(&s, &equal)).iter().any(|o| matches!(
        o,
        Order::ProposeTreaty {
            kind: TreatyKind::OpenBorders,
            ..
        }
    )));
}

#[test]
fn open_borders_are_refused_to_a_stronger_neighbour_the_leader_or_an_army_at_the_border() {
    let offer = |s: &GameState| offered(s, 1, TreatyKind::OpenBorders, 0);
    // A stronger army next door.
    let stronger = [(PlayerId(0), 100), (PlayerId(1), 120), (PlayerId(2), 50)];
    assert!(!answer(&view_with(&offer(&borders(true)), &stronger)));
    assert!(!choices(&view_with(&borders(true), &stronger)).contains(&open_borders_offer(1)));
    // The public leader.
    let mut v = view_with(&offer(&borders(true)), &CALM);
    let mut standings = v.standings.to_vec();
    for st in &mut standings {
        st.vp = if st.team == TeamId(1) { 3 } else { 1 };
        st.target = 10;
    }
    v.standings = standings.into();
    assert!(!answer(&v));
    // An army within five hexes of our city.
    let mut s = borders(true);
    spawn_unit(&mut s, PlayerId(1), UnitKind::Pikeman, h(8, 6));
    visibility::update_explored(&mut s);
    assert!(!answer(&view_with(&offer(&s), &CALM)));
}

fn with_open_borders(s: &mut GameState) {
    s.diplomacy
        .as_mut()
        .unwrap()
        .open_borders
        .insert((TeamId(0), TeamId(1)));
}

#[test]
fn open_borders_end_when_the_partner_becomes_a_threat_with_a_margin() {
    let close = Order::BreakTreaty {
        with: TeamId(1),
        agreement: Agreement::OpenBorders,
    };
    let mut s = borders(true);
    with_open_borders(&mut s);
    assert!(
        view_with(&s, &CALM)
            .diplomacy
            .open_borders
            .contains(&(TeamId(0), TeamId(1)))
    );
    assert!(!choices(&view_with(&s, &CALM)).contains(&close));
    // A little stronger than us: no longer offered, but not worth ending (hysteresis).
    let edge = [(PlayerId(0), 100), (PlayerId(1), 120), (PlayerId(2), 50)];
    assert!(!choices(&view_with(&s, &edge)).contains(&close));
    // Well stronger: ended.
    let strong = [(PlayerId(0), 100), (PlayerId(1), 130), (PlayerId(2), 50)];
    assert!(choices(&view_with(&s, &strong)).contains(&close));
    // Three of its units within three hexes of our city: ended.
    for at in [h(5, 5), h(6, 5), h(7, 6)] {
        spawn_unit(&mut s, PlayerId(1), UnitKind::Pikeman, at);
    }
    visibility::update_explored(&mut s);
    assert!(choices(&view_with(&s, &CALM)).contains(&close));
}

#[test]
fn open_borders_close_when_two_units_stage_inside_territory_near_same_city() {
    let close = Order::BreakTreaty {
        with: TeamId(1),
        agreement: Agreement::OpenBorders,
    };
    let mut s = borders(true);
    with_open_borders(&mut s);
    // Mark tiles within 2 hexes of Sparta's city h(4, 6) as Sparta-owned territory.
    for tile_pos in h(4, 6).within_iter(2) {
        if let Some(t) = s.map.get_mut(tile_pos) {
            t.owner = Some(PlayerId(0));
        }
    }
    let p1 = h(6, 6);
    let p2 = h(5, 5);
    spawn_unit(&mut s, PlayerId(1), UnitKind::Spearman, p1);
    spawn_unit(&mut s, PlayerId(1), UnitKind::Spearman, p2);
    visibility::update_explored(&mut s);
    let v_in = view_with(&s, &CALM);
    assert_eq!(v_in.tile(p1).and_then(|t| t.owner), Some(PlayerId(0)));
    assert_eq!(v_in.tile(p2).and_then(|t| t.owner), Some(PlayerId(0)));
    assert!(
        choices(&v_in).contains(&close),
        "2 combat units inside own territory within 2 hexes of same city must emit CloseBorders"
    );

    // Same positions outside own territory: stays open.
    s.map.get_mut(p1).unwrap().owner = None;
    s.map.get_mut(p2).unwrap().owner = None;
    visibility::update_explored(&mut s);
    assert!(
        !choices(&view_with(&s, &CALM)).contains(&close),
        "2 combat units outside own territory must not close Open Borders"
    );
}

#[test]
fn normal_gives_a_little_gold_to_a_partner_fighting_the_leader_it_fights() {
    let gifts = |deals: bool, turn: u32, partner_gold: i32, on_frontline: bool| {
        let mut s = situation(deals);
        s.turn = turn;
        s.players[1].gold = partner_gold;
        set_relation(&mut s, 0, 2, RelationState::War, 1);
        set_relation(&mut s, 1, 2, RelationState::War, 1);
        if on_frontline {
            // Visible non-Scout combat unit of Team 1 pressing leader Team 2's city h(24, 15),
            // observed by a Sparta Scout.
            spawn_unit(&mut s, PlayerId(0), UnitKind::Scout, h(21, 15));
            spawn_unit(&mut s, PlayerId(1), UnitKind::Spearman, h(22, 15));
            visibility::update_explored(&mut s);
            visibility::reveal_all_to_team(&mut s, PlayerId(0));
        }
        let mut v = view_with(
            &s,
            &[(PlayerId(0), 100), (PlayerId(1), 80), (PlayerId(2), 100)],
        );
        v.economy.gold_per_turn.total = 10;
        v.economy.bankruptcy = None;
        let mut standings = v.standings.to_vec();
        for st in &mut standings {
            st.vp = if st.team == TeamId(2) { 7 } else { 2 };
            st.target = 10;
        }
        v.standings = standings.into();
        let mut brain = with_legacy_sparta(ScriptedBrain::with_difficulty(
            Faction::Sparta,
            99,
            PlayerId(0),
            AiDifficulty::Normal,
        ));
        brain
            .orders(&v)
            .into_iter()
            .filter(|o| matches!(o, Order::GiveGold { .. }))
            .collect::<Vec<_>>()
    };
    // Active frontline partner with needy treasury (200 <= 500 / 2): funded.
    assert_eq!(
        gifts(true, 50, 200, true),
        [Order::GiveGold {
            to: PlayerId(1),
            amount: 50
        }]
    );
    // Shirker with no frontline pressure on an old war (age 49): skipped.
    assert!(gifts(true, 50, 200, false).is_empty());
    // Partner above half our treasury (300 > 500 / 2) or equal (500 vs 500): skipped.
    assert!(gifts(true, 50, 300, true).is_empty());
    assert!(gifts(true, 50, 500, true).is_empty());
    // Only every fifth turn, and never without deals.
    assert!(gifts(true, 51, 200, true).is_empty());
    assert!(gifts(false, 50, 200, true).is_empty());
}
