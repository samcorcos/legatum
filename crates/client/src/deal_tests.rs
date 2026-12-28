//! Tests for the deal table, the coalition's call and the Score ledger (`deals`, `coalition`, `ledger`) on small
//! hand-built games.

use crate::coalition::{
    Move, coalition_allies, coalition_line, coalition_move, coalition_target, join_orders,
    pact_line, pledge_orders,
};
use crate::deals::{
    DealQuote, QuoteState, deal_kinds, deal_verdict, first_deal_kind, offer_gold_forecast,
    offer_gpt_forecast, with_deal_terms,
};
use legatum_core::diplomacy::pact::PactView;
use legatum_core::diplomacy::{RelationState, ResourceTerm, TreatyKind};
use legatum_core::state::{GameSetup, Map, PlayerSetup};
use legatum_core::view::{PlayerView, TeamStanding, VictoryHold, player_view};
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
            difficulty: Default::default(),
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
        blitz: false,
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
        "Add Gold, Food or a strategic resource to see their price."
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
        resource: legatum_core::resources::Resource::Iron,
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
fn a_runaway_leader_is_named_and_the_move_against_it_is_war() {
    let state = game();
    // Nobody near winning and no lead of 3 VP: no call.
    assert!(coalition_target(&with_swiss_at(view(&state), 2)).is_none());
    let v = with_swiss_at(view(&state), 4);
    let r = coalition_target(&v).expect("a lead of 4 VP is a runaway");
    assert_eq!(r.team, TeamId(1));
    assert_eq!(coalition_line(&v, &r), "The Swiss lead the race by 4 VP.");
    let v = with_swiss_at(view(&state), 8);
    let r = coalition_target(&v).unwrap();
    assert_eq!(coalition_line(&v, &r), "The Swiss are 2 VP from winning.");
    let allies = coalition_allies(&v, &[], &r);
    assert!(allies.is_empty());
    assert_eq!(
        coalition_move(&v, &r, &allies, &[]),
        Some(Move::Declare {
            label: "Declare War on the Swiss".into()
        })
    );
    let orders = join_orders(&v, &[], &r, &allies).unwrap();
    assert!(
        matches!(
            orders[..],
            [Order::DeclareWar {
                against: TeamId(1),
                ..
            }]
        ),
        "{orders:?}"
    );
    let Some(Move::Queued { lines }) = coalition_move(&v, &r, &allies, &orders) else {
        panic!("the War is queued");
    };
    assert_eq!(lines[0].name, "Declaring War on the Swiss");
}

#[test]
fn joining_offers_an_alliance_to_its_enemies_and_pledges_to_the_pact() {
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
        coalition_move(&v, &r, &allies, &[]),
        Some(Move::Declare {
            label: "Declare War and offer an Alliance".into()
        })
    );
    v.diplomacy.pact = Some(PactView {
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
        coalition_move(&v, &r, &allies, &[]),
        Some(Move::Declare {
            label: "Declare War and join".into()
        }),
        "a move that declares War names War"
    );
    assert_eq!(
        pact_line(&v, v.diplomacy.pact.as_ref().unwrap()).unwrap(),
        "Coalition: the Celts. Army points near them: 100\u{a0}of\u{a0}300. Army points only count with two members."
    );
    // Two members not met are counted once, after the viewer.
    let mut strangers = v.clone();
    strangers.diplomacy.met = vec![strangers.team];
    strangers.diplomacy.relations.clear();
    let pact = PactView {
        members: vec![TeamId(1), TeamId(2), strangers.team],
        ..strangers.diplomacy.pact.clone().unwrap()
    };
    assert!(
        pact_line(&strangers, &pact)
            .unwrap()
            .starts_with("Coalition: you, 2 unknown empires. ")
    );
    let orders = join_orders(&v, &[], &r, &allies).unwrap();
    assert_eq!(orders.len(), 3, "{orders:?}");
    assert!(orders.iter().any(|o| matches!(
        o,
        Order::ProposeTreaty {
            to: TeamId(2),
            kind: TreatyKind::Alliance,
            ..
        }
    )));
    assert!(orders.contains(&Order::Coalition {
        against: TeamId(1),
        join: true
    }));
    // An order already queued to the Celts is kept: no ally left to offer, so the move is the pledge alone.
    let gift = vec![Order::BreakTreaty {
        with: TeamId(2),
        agreement: legatum_core::diplomacy::Agreement::OpenBorders,
    }];
    let allies = coalition_allies(&v, &gift, &r);
    assert!(allies.is_empty());
    assert_eq!(
        coalition_move(&v, &r, &allies, &gift),
        Some(Move::Pledge {
            label: "Join the coalition".into()
        })
    );
    let pledged = pledge_orders(&gift, TeamId(1));
    let Some(Move::Queued { lines }) = coalition_move(&v, &r, &allies, &pledged) else {
        panic!("the pledge is queued");
    };
    assert_eq!(lines[0].name, "Joining the coalition");
    assert_eq!(lines[0].cancel, "pledge");
}

#[test]
fn the_ledger_lists_your_page_first_with_your_goals_progress() {
    let state = game();
    let v = view(&state);
    let l = crate::ledger::ledger(&v);
    assert_eq!(l.pages.len(), 3);
    assert!(l.pages[0].you);
    assert_eq!(l.pages[0].name, "You");
    let kinds: Vec<&str> = l.pages[0].lines.iter().map(|l| l.kind).collect();
    assert_eq!(kinds, ["work", "capital", "goal"]);
    let goal = l.pages[1].lines.iter().find(|l| l.kind == "goal").unwrap();
    assert!(goal.value.ends_with(" · not yet"), "{goal:?}");
    // Yours has a progress line, which says it instead.
    let mine = l.pages[0].lines.iter().find(|l| l.kind == "goal").unwrap();
    assert!(
        mine.progress.is_some() && !mine.value.contains("not yet"),
        "{mine:?}"
    );
    assert_eq!(l.unmet, 0);
}

/// TS `holdWords` and the ledger's "held by": a people takes "the", and an empire you haven't met stays unnamed.
#[test]
fn the_ledger_names_who_holds_a_goal_and_who_is_about_to_win() {
    let mut v = view(&game());
    let (rome, celts) = (PlayerId(1), PlayerId(2));
    v.players[1].faction = Faction::Rome;
    let held = |by: PlayerId, v: &PlayerView| {
        let mut v = v.clone();
        v.players[by.0 as usize]
            .vp_sources
            .push((VpSource::FactionGoal { of: rome }, 2));
        let l = crate::ledger::ledger(&v);
        let page = l.pages.iter().find(|p| p.player == rome).unwrap();
        page.lines
            .iter()
            .find(|l| l.value.contains("held by"))
            .unwrap()
            .value
            .clone()
    };
    assert!(held(celts, &v).ends_with("held by the Celts"));
    assert!(held(v.me, &v).ends_with("held by you"));

    let team = v.players[2].team;
    v.standings
        .iter_mut()
        .find(|s| s.team == team)
        .unwrap()
        .victory_hold = Some(VictoryHold {
        turns_held: 2,
        turns_needed: 6,
    });
    let l = crate::ledger::ledger(&v);
    let page = l.pages.iter().find(|p| p.player == celts).unwrap();
    assert_eq!(page.hold.as_deref(), Some("The Celts win in 4 turns"));
    // A fallen team-mate has no page, but the team's name still lists it.
    let mut fallen = v.clone();
    let mate = fallen.players.iter().position(|p| p.id == rome).unwrap();
    fallen.players[mate].team = team;
    fallen.players[mate].alive = false;
    for s in &mut fallen.standings {
        s.members.retain(|m| *m != rome);
        if s.team == team {
            s.members.push(rome);
        }
    }
    let l = crate::ledger::ledger(&fallen);
    let page = l.pages.iter().find(|p| p.player == celts).unwrap();
    assert_eq!(
        page.hold.as_deref(),
        Some("Rome and the Celts win in 4 turns")
    );

    v.diplomacy.met.retain(|t| *t != team);
    assert!(held(celts, &v).ends_with("held by an unknown empire"));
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

#[test]
fn tribute_uses_local_surplus_before_imports_and_exports() {
    use crate::tests::{city, hex};
    let mut state = game();
    city(&mut state, 0, hex(3, 3));
    city(&mut state, 0, hex(8, 3));
    let mut v = view(&state);
    // Both cities eat six. One sends four of its five spare Food and the
    // other imports five to cover a three-Food shortfall and grow.
    for (city, (local, shared)) in v.cities.iter_mut().zip([(11, -4), (3, 5)]) {
        let detail = city.detail.as_mut().unwrap();
        detail.yields.total.food = local + shared;
        detail.shared_food = shared;
    }
    assert_eq!(crate::age_cards::tribute_food_per_turn(&v), 5);
}
