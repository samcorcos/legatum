//! Tests for the deal table and the coalition's call (`deals`, `coalition`) on small hand-built games.

use crate::coalition::{
    coalition_allies, coalition_line, coalition_target, join_button_label, pact_line,
};
use crate::deals::{
    DealQuote, QuoteState, deal_kinds, deal_verdict, first_deal_kind, offer_gold_forecast,
    offer_gpt_forecast, with_deal_terms,
};
use legatum_core::diplomacy::pact::{PactPart, PactView};
use legatum_core::diplomacy::{RelationState, ResourceTerm, TreatyKind};
use legatum_core::state::{GameSetup, Map, PlayerSetup};
use legatum_core::view::{PlayerView, TeamStanding, player_view};
use legatum_core::*;

/// Sparta (you), Switzerland and the Celts, each its own team, every pair at Peace and met, deals on.
fn game() -> GameState {
    let factions = [Faction::Sparta, Faction::Switzerland, Faction::Celts];
    let players = factions
        .iter()
        .enumerate()
        .map(|(i, f)| PlayerSetup {
            name: format!("P{i}"),
            faction: *f,
            team: TeamId(i as u8),
            is_human: i == 0,
            difficulty: legatum_core::AiDifficulty::Normal,
            search: false,
            experimental: false,
        })
        .collect();
    let setup = GameSetup {
        seed: 7,
        width: 12,
        height: 10,
        players,
        turn_limit: Some(150),
        legacy_all_war: false,
        ai_alliances: false,
        barbarians: false,
        rule_experiments: Default::default(),
        deals: true,
        industry: false,
    };
    let mut state = legatum_core::game::blank_game(&setup, Map::new(12, 10, Terrain::Grassland));
    for r in &mut state.diplomacy.as_mut().unwrap().relations {
        r.state = RelationState::Peace;
        r.guarantee_until = 0;
    }
    let all = [(0, 1), (0, 2), (1, 2)].map(|(a, b)| (TeamId(a), TeamId(b)));
    state.diplomacy.as_mut().unwrap().contacts = Some(all.into_iter().collect());
    state.turn = 30;
    state
}

fn view(state: &GameState) -> PlayerView {
    player_view(state, PlayerId(0))
}

/// The view with the Swiss at `vp` of 10 and everyone else at 0.
fn with_swiss_at(mut v: PlayerView, vp: u32) -> PlayerView {
    let standings: Vec<TeamStanding> = v
        .standings
        .iter()
        .map(|s| TeamStanding {
            vp: if s.team == TeamId(1) { vp } else { 0 },
            target: 10,
            ..s.clone()
        })
        .collect();
    v.standings = standings.into();
    v
}

#[test]
fn gold_and_gold_a_turn_forecasts_say_who_pays_and_what_is_left() {
    let state = game();
    let mut v = view(&state);
    v.economy.gold = 120;
    v.economy.gold_per_turn.total = 4;
    let f = offer_gold_forecast(&v, 40, &[]).unwrap();
    assert_eq!(f.text, "You pay 40 Gold when they accept.");
    assert!(f.error.is_none());
    let f = offer_gold_forecast(&v, 200, &[]).unwrap();
    assert_eq!(
        f.error.as_deref(),
        Some("You have 120 Gold, so offer at most 120.")
    );
    assert_eq!(
        offer_gold_forecast(&v, -30, &[]).unwrap().text,
        "They pay you 30 Gold when they accept."
    );
    assert_eq!(
        offer_gpt_forecast(&v, 4, &[]).unwrap().text,
        "You pay 4 Gold a turn for 30 turns (120 total). You have 4 Gold a turn to spare."
    );
    // Over it, only the error says what is spare.
    let f = offer_gpt_forecast(&v, 5, &[]).unwrap();
    assert_eq!(f.text, "You pay 5 Gold a turn for 30 turns (150 total).");
    assert_eq!(
        f.error.as_deref(),
        Some("You have 4 Gold a turn to spare, so offer at most 4.")
    );
    assert!(offer_gold_forecast(&v, 0, &[]).is_none());
}

#[test]
fn the_table_offers_trade_at_peace_and_the_verdict_reads_the_price() {
    let state = game();
    let mut v = view(&state);
    let disconnected = deal_kinds(&v, TeamId(1));
    assert_eq!(
        disconnected
            .iter()
            .find(|k| k.kind == TreatyKind::Trade)
            .unwrap()
            .why
            .as_deref(),
        Some(crate::deals::TRADE_ROAD_REQUIRED)
    );
    v.diplomacy.commercial_partners.push(PlayerId(1));
    let kinds = deal_kinds(&v, TeamId(1));
    let trade = kinds.iter().find(|k| k.kind == TreatyKind::Trade).unwrap();
    assert!(trade.why.is_none(), "{kinds:?}");
    let peace = kinds.iter().find(|k| k.kind == TreatyKind::Peace).unwrap();
    assert_eq!(peace.why.as_deref(), Some("Already at Peace."));
    assert!(first_deal_kind(&v, TeamId(1), Some(TreatyKind::Trade)) == Some(TreatyKind::Trade));
    let q = |gold| {
        QuoteState::Done(DealQuote {
            acceptable: true,
            gold,
            affordable: true,
            ..Default::default()
        })
    };
    let empty = deal_verdict(&v, TeamId(1), TreatyKind::Trade, 0, 0, false, &q(0)).unwrap();
    assert_eq!(
        empty.text,
        "Add Gold, Food or a material to see their price."
    );
    let more = deal_verdict(&v, TeamId(1), TreatyKind::OpenBorders, 0, 0, false, &q(20)).unwrap();
    assert_eq!(
        (more.tone, more.strong.as_deref()),
        ("no", Some("The Swiss want more."))
    );
    assert_eq!(more.text, "They accept if you pay 20 Gold.");
    let yes = deal_verdict(&v, TeamId(1), TreatyKind::OpenBorders, 20, 0, false, &q(20)).unwrap();
    assert_eq!(yes.tone, "yes");
    assert_eq!(yes.text, "Their price: you pay 20 Gold.");
    let human = deal_verdict(
        &v,
        TeamId(1),
        TreatyKind::OpenBorders,
        0,
        0,
        false,
        &QuoteState::Human,
    )
    .unwrap();
    assert_eq!(
        human.text,
        "The Swiss answer for themselves: a player leads them."
    );
    // A refusal leads with what they won't do, and gives the engine's reason when it has one.
    let refused = QuoteState::Done(DealQuote {
        acceptable: false,
        reason: Some("You lead the victory race.".into()),
        ..Default::default()
    });
    let no = deal_verdict(
        &v,
        TeamId(1),
        TreatyKind::OpenBorders,
        0,
        0,
        false,
        &refused,
    )
    .unwrap();
    assert_eq!(
        no.strong.as_deref(),
        Some("The Swiss won\u{2019}t agree to Open Borders at any price right now.")
    );
    assert_eq!(no.text, "You lead the victory race.");
    let order = Order::ProposeTreaty {
        to: TeamId(1),
        kind: TreatyKind::Trade,
        gold: 0,
        gold_per_turn: 0,
        food_per_turn: 0,
        resources: Vec::new(),
    };
    let terms = [ResourceTerm {
        resource: legatum_core::SupplyKind::Iron,
        amount: 0,
    }];
    assert_eq!(
        with_deal_terms(&order, 2000, 5, -2, &terms),
        Order::ProposeTreaty {
            to: TeamId(1),
            kind: TreatyKind::Trade,
            gold: 999,
            gold_per_turn: 5,
            food_per_turn: -2,
            resources: Vec::new()
        }
    );
}

#[test]
fn a_runaway_leader_is_named_and_the_button_against_it_declares_war() {
    let state = game();
    // Nobody near winning and no lead of 3 VP: no call.
    assert!(coalition_target(&with_swiss_at(view(&state), 2)).is_none());
    let v = with_swiss_at(view(&state), 4);
    let r = coalition_target(&v).expect("a lead of 4 VP is a runaway");
    assert_eq!(r.team, TeamId(1));
    assert_eq!(coalition_line(&v, &r), "The Swiss lead the race by 4 VP.");
    let mut v = with_swiss_at(view(&state), 8);
    let r = coalition_target(&v).unwrap();
    assert_eq!(
        coalition_line(&v, &r),
        "The Swiss have 8 VP. They can’t win yet: they have not fought a rival."
    );
    let fought = v
        .standings
        .iter()
        .cloned()
        .map(|s| TeamStanding { fought: true, ..s });
    v.standings = fought.collect::<Vec<_>>().into();
    assert_eq!(coalition_line(&v, &r), "The Swiss are 2 VP from winning.");
    let allies = coalition_allies(&v, &[], &r);
    assert!(allies.is_empty());
    assert_eq!(
        join_button_label(&v, r.team, &allies, &[]),
        "Declare War on the Swiss"
    );
}

#[test]
fn joining_offers_an_alliance_to_its_enemies_and_joins_the_pact() {
    let mut state = game();
    for r in &mut state.diplomacy.as_mut().unwrap().relations {
        if r.between(TeamId(1), TeamId(2)) {
            r.state = RelationState::War;
        }
    }
    let mut v = with_swiss_at(view(&state), 8);
    let r = coalition_target(&v).unwrap();
    assert_eq!(r.offers, vec![TeamId(2)], "the Celts fight them");
    let allies = coalition_allies(&v, &[], &r);
    assert_eq!(allies, vec![TeamId(2)]);
    assert_eq!(
        join_button_label(&v, r.team, &allies, &[]),
        "Declare War and offer an Alliance"
    );
    v.diplomacy.pact = Some(PactView {
        betrayal_through: None,
        conquest: None,
        neighbour: false,
        target: TeamId(1),
        members: vec![TeamId(2)],
        launched: None,
        strength: 100,
        target_strength: 300,
        launch_percent: 100,
        join_blocked: None,
        parts: Vec::new(),
    });
    assert_eq!(
        join_button_label(&v, r.team, &allies, &[]),
        "Declare War and join",
        "a move that declares War names War"
    );
    assert_eq!(
        pact_line(&v, v.diplomacy.pact.as_ref().unwrap()).unwrap(),
        "Coalition: the Celts. Pledged army points near them: 100\u{a0}of\u{a0}300. Army points only count with two members."
    );
    // Launched: your own next turn follows what holds you back, and nobody else's is promised.
    let launched = PactView {
        members: vec![TeamId(2), v.team],
        launched: Some(v.turn),
        ..v.diplomacy.pact.clone().unwrap()
    };
    assert_eq!(
        pact_line(&v, &launched).unwrap(),
        "The coalition is at War with them: the Celts. You declare War this turn."
    );
    let mut held = v.clone();
    for a in &mut held.diplomacy.actions {
        if matches!(a.order, Order::DeclareWar { against, .. } if against == TeamId(1)) {
            a.blocked_reason = Some("You have units in their territory".into());
        }
    }
    assert_eq!(
        pact_line(&held, &launched).unwrap(),
        "The coalition is at War with them: the Celts. You can't declare War on them yet."
    );
    // Two members not met are counted once, after the viewer.
    let mut strangers = v.clone();
    strangers.diplomacy.met = vec![strangers.team];
    strangers.diplomacy.relations.clear();
    let pact = PactView {
        betrayal_through: None,
        conquest: None,
        neighbour: false,
        members: vec![TeamId(1), TeamId(2), strangers.team],
        ..strangers.diplomacy.pact.clone().unwrap()
    };
    assert!(
        pact_line(&strangers, &pact)
            .unwrap()
            .starts_with("Coalition: you, 2 unknown empires. ")
    );
    // An unmet member's army stays out of the figure, and an unmet leader leaves none (#4644).
    let part = |team: TeamId, points: i32| PactPart {
        team,
        army: points,
        distance: None,
        reach: 100,
        no_city: None,
        counted: true,
        points,
    };
    let me = strangers.team;
    let pact = PactView {
        members: vec![TeamId(2), me],
        strength: 5_020,
        parts: vec![part(TeamId(2), 5_000), part(me, 20)],
        ..pact
    };
    strangers.diplomacy.met = vec![me, TeamId(1)];
    assert_eq!(
        pact_line(&strangers, &pact).unwrap(),
        "Coalition: you, an unknown empire. Pledged army points near them: at least 20\u{a0}of\u{a0}300. You haven't met every member."
    );
    strangers.diplomacy.met = vec![me, TeamId(2)];
    assert_eq!(
        pact_line(&strangers, &pact).unwrap(),
        "Coalition: the Celts, you. You haven't met the leader. Its army strength is unknown."
    );
    // An order already queued to the Celts is kept: no ally left to offer.
    let gift = vec![Order::BreakTreaty {
        with: TeamId(2),
        agreement: legatum_core::diplomacy::Agreement::OpenBorders,
    }];
    let allies = coalition_allies(&v, &gift, &r);
    assert!(allies.is_empty());
}

#[test]
fn suspended_gold_stays_promised_and_food_quotes_use_a_connected_teammate() {
    use crate::deals::{ai_deal_target_for_terms, free_gpt};
    use legatum_core::diplomacy::ActiveGptDeal;
    let mut v = view(&game());
    v.players[2].team = TeamId(1);
    v.diplomacy.commercial_partners = vec![PlayerId(2)];
    assert_eq!(
        ai_deal_target_for_terms(&v, TeamId(1), &[]),
        Some(PlayerId(2))
    );
    v.economy.gold_per_turn.total = 12;
    let outgoing = ActiveGptDeal {
        from: v.me,
        to: PlayerId(1),
        gold_per_turn: 5,
        turns_left: 2,
    };
    v.diplomacy.gpt_deals = vec![
        ActiveGptDeal {
            to: PlayerId(2),
            ..outgoing.clone()
        },
        ActiveGptDeal {
            from: PlayerId(1),
            to: v.me,
            ..outgoing.clone()
        },
        ActiveGptDeal {
            turns_left: 0,
            ..outgoing.clone()
        },
        outgoing,
    ];
    // The view says which deals are cut; how open the known roads look does not matter (#3695).
    v.diplomacy.blocked_partners = vec![PlayerId(1)];
    assert_eq!(free_gpt(&v, &[]), 7);
    v.diplomacy.commercial_partners.push(PlayerId(1));
    assert_eq!(free_gpt(&v, &[]), 7);
    v.diplomacy.blocked_partners.clear();
    v.diplomacy.commercial_partners.clear();
    v.economy.gold_per_turn.total -= 5;
    assert_eq!(free_gpt(&v, &[]), 7);
    // An offer is checked by the known roads.
    v.diplomacy.offer_gpt_cap = Some(3);
    assert_eq!(free_gpt(&v, &[]), 3);
    v.diplomacy.offer_gpt_cap = Some(90);
    assert_eq!(free_gpt(&v, &[]), 7);
}
