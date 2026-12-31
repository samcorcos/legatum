//! Deals (rules 61, `GameSetup::deals`): Gold in Peace, Alliance and Open Borders offers, Gold
//! gifts to met empires not at War, and Open Borders as a third treaty.
use legatum_core::diplomacy::{Agreement, DEALS_OFF, ProposalId, RelationState, TreatyKind};
use legatum_core::game::{blank_game, spawn_unit};
use legatum_core::industry::SupplyKind;
use legatum_core::state::Map;
use legatum_core::stockpile::held;
use legatum_core::*;

fn h(c: i32, r: i32) -> Hex {
    Hex::from_offset(c, r)
}

/// One empire per team, all met, each with 500 Gold; `deals` sets the switch.
fn game(players: usize, deals: bool) -> GameState {
    let mut setup = GameSetup::all_ai(19);
    setup.width = 16;
    setup.height = 12;
    setup.players.truncate(players);
    setup.deals = deals;
    let mut s = blank_game(&setup, Map::new(16, 12, Terrain::Grassland));
    for i in 0..players {
        // A city in the bottom row keeps every empire alive (no cities = eliminated);
        // Switzerland has no passage or attrition rule.
        s.player_mut(PlayerId(i as u8)).faction = Faction::Switzerland;
        let settler = spawn_unit(
            &mut s,
            PlayerId(i as u8),
            UnitKind::Settler,
            h(i as i32 * 5, 11),
        );
        rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
    }
    // The deals below assume a known trade route along the cities' shared row.
    let cities: Vec<_> = s.cities.values().map(|city| city.pos).collect();
    roads::connect(&mut s.map, cities[0], &cities[1..]);
    for (i, tile) in s.map.tiles.iter().enumerate() {
        if tile.is_road() {
            for p in &mut s.players {
                p.explored.set(i);
            }
        }
    }
    let teams = s.teams();
    s.diplomacy.as_mut().unwrap().meet_all(&teams);
    for p in &mut s.players {
        p.gold = 500;
    }
    s
}

fn step(s: &GameState, orders: &[(u8, Vec<Order>)]) -> (GameState, Vec<Event>) {
    resolve_turn(
        s,
        &orders
            .iter()
            .map(|(p, os)| (PlayerId(*p), os.clone()))
            .collect(),
    )
}

fn propose(to: u8, kind: TreatyKind, gold: i32) -> Order {
    Order::ProposeTreaty {
        to: TeamId(to),
        kind,
        gold,
        gold_per_turn: 0,
        food_per_turn: 0,
        resources: Vec::new(),
    }
}

fn accept(id: ProposalId) -> Order {
    Order::RespondToProposal {
        proposal: id,
        accept: true,
        explanation: None,
    }
}

fn war(to: u8) -> Order {
    Order::DeclareWar {
        against: TeamId(to),
        breach: false,
    }
}

fn close_borders(with: u8) -> Order {
    Order::BreakTreaty {
        with: TeamId(with),
        agreement: Agreement::OpenBorders,
    }
}

fn errors(s: &GameState, player: u8, orders: &[Order]) -> Vec<String> {
    validate_orders(s, PlayerId(player), orders)
        .into_iter()
        .map(|e| e.message)
        .collect()
}

fn proposal_id(s: &GameState) -> ProposalId {
    s.diplomacy.as_ref().unwrap().proposals[0].id
}

fn borders_open(s: &GameState, a: u8, b: u8) -> bool {
    s.diplomacy
        .as_ref()
        .unwrap()
        .borders_open(TeamId(a), TeamId(b))
}

/// Make an offer from `from` to `to`, then accept it the next turn.
fn deal(s: &GameState, from: u8, to: u8, kind: TreatyKind, gold: i32) -> (GameState, Vec<Event>) {
    let (s, _) = step(s, &[(from, vec![propose(to, kind, gold)])]);
    let id = proposal_id(&s);
    step(&s, &[(to, vec![accept(id)])])
}

/// Each empire's Gold after `orders`, less its Gold after a turn with none (the same income).
fn gold_moved(s: &GameState, orders: &[(u8, Vec<Order>)]) -> (Vec<i32>, Vec<Event>) {
    let (after, events) = step(s, orders);
    let (control, _) = step(s, &[]);
    let moved = after
        .players
        .iter()
        .zip(&control.players)
        .map(|(a, c)| a.gold - c.gold)
        .collect();
    (moved, events)
}

#[test]
fn with_deals_off_every_deal_is_refused_and_nothing_serializes_differently() {
    let s = game(2, false);
    for order in [
        propose(1, TreatyKind::OpenBorders, 0),
        propose(1, TreatyKind::Alliance, 10),
        propose(1, TreatyKind::Alliance, -10),
        close_borders(1),
    ] {
        assert_eq!(errors(&s, 0, &[order]), vec![DEALS_OFF.to_string()]);
    }
    let gift = Order::GiveGold {
        to: PlayerId(1),
        amount: 10,
    };
    assert!(errors(&s, 0, &[gift])[0].contains("is not on your team"));
    // A plain Alliance offer is unchanged.
    assert!(errors(&s, 0, &[propose(1, TreatyKind::Alliance, 0)]).is_empty());

    // The setup, the state with an offer in it, the offer order and the view carry no new field.
    let setup = serde_json::to_string(&GameSetup::all_ai(19)).unwrap();
    assert!(!setup.contains("deals"));
    let (next, _) = step(&s, &[(0, vec![propose(1, TreatyKind::Alliance, 0)])]);
    let state = serde_json::to_string(&next).unwrap();
    assert!(!state.contains("deals") && !state.contains("open_borders"));
    assert!(!state.contains("\"gold\":0"));
    let order = serde_json::to_string(&propose(1, TreatyKind::Peace, 0)).unwrap();
    assert_eq!(order, r#"{"type":"ProposeTreaty","to":1,"kind":"Peace"}"#);
    let view = player_view(&next, PlayerId(0));
    assert!(!view.diplomacy.deals);
    assert!(!view.diplomacy.actions.iter().any(|a| matches!(
        a.order,
        Order::ProposeTreaty {
            kind: TreatyKind::OpenBorders,
            ..
        } | Order::BreakTreaty {
            agreement: Agreement::OpenBorders,
            ..
        }
    )));
    let json = serde_json::to_string(&view.diplomacy).unwrap();
    assert!(!json.contains("open_borders") && !json.contains("deals"));
}

#[test]
fn the_loser_pays_gold_for_peace_when_the_peace_is_made() {
    let s = game(2, true);
    let (s, _) = step(&s, &[(0, vec![war(1)])]);
    assert!(s.at_war(PlayerId(0), PlayerId(1)));
    assert!(errors(&s, 0, &[propose(1, TreatyKind::Peace, 1000)])[0].contains("at most 999"));
    assert!(errors(&s, 0, &[propose(1, TreatyKind::Peace, 600)])[0].contains("costs 600 Gold"));
    let (s, _) = step(&s, &[(0, vec![propose(1, TreatyKind::Peace, 80)])]);
    let p = &s.diplomacy.as_ref().unwrap().proposals[0];
    assert_eq!(p.gold, 80);
    let view = player_view(&s, PlayerId(1));
    assert_eq!(view.diplomacy.proposals[0].gold, 80);
    let id = p.id;
    let (moved, events) = gold_moved(&s, &[(1, vec![accept(id)])]);
    assert_eq!(moved, vec![-80, 80]);
    let accepted = events
        .iter()
        .position(|e| matches!(e, Event::ProposalAccepted { .. }))
        .unwrap();
    assert!(matches!(
        events[accepted + 1],
        Event::GoldGiven {
            from: PlayerId(0),
            to: PlayerId(1),
            amount: 80
        }
    ));
    let (after, _) = step(&s, &[(1, vec![accept(id)])]);
    assert!(!after.at_war(PlayerId(0), PlayerId(1)));
}

#[test]
fn an_alliance_offer_can_ask_for_gold_and_the_accepter_must_afford_it() {
    let s = game(2, true);
    let (mut s, _) = step(&s, &[(0, vec![propose(1, TreatyKind::Alliance, -40)])]);
    let id = proposal_id(&s);
    s.player_mut(PlayerId(1)).gold = 10;
    assert!(errors(&s, 1, &[accept(id)])[0].contains("costs 40 Gold"));
    let view = player_view(&s, PlayerId(1));
    let action = view
        .diplomacy
        .actions
        .iter()
        .find(|a| a.order == accept(id))
        .unwrap();
    assert_eq!(action.cost, 40);
    s.player_mut(PlayerId(1)).gold = 100;
    assert!(errors(&s, 1, &[accept(id)]).is_empty());
    let (moved, events) = gold_moved(&s, &[(1, vec![accept(id)])]);
    assert_eq!(moved, vec![40, -40]);
    assert!(events.iter().any(|e| matches!(
        e,
        Event::GoldGiven {
            from: PlayerId(1),
            to: PlayerId(0),
            amount: 40
        }
    )));
    let (after, _) = step(&s, &[(1, vec![accept(id)])]);
    assert!(after.allied(PlayerId(0), PlayerId(1)));
}

#[test]
fn a_payer_short_of_gold_at_resolution_ends_the_offer_and_signs_nothing() {
    let s = game(2, true);
    let (mut s, _) = step(&s, &[(0, vec![propose(1, TreatyKind::OpenBorders, 300)])]);
    let id = proposal_id(&s);
    // The offer was affordable when made; the treasury is empty when it would take effect.
    s.player_mut(PlayerId(0)).gold = 0;
    let (after, events) = step(&s, &[(1, vec![accept(id)])]);
    assert!(events.iter().any(|e| matches!(
        e,
        Event::ProposalInvalidated { reason, .. } if reason == "Switzerland could not pay 300 Gold"
    )));
    assert!(!events.iter().any(|e| matches!(
        e,
        Event::GoldGiven { .. } | Event::BordersOpened { .. } | Event::ProposalAccepted { .. }
    )));
    assert!(!borders_open(&after, 0, 1));
    assert!(after.diplomacy.as_ref().unwrap().proposals.is_empty());
}

#[test]
fn open_borders_let_units_in_at_peace_and_end_when_closed_at_war_or_in_an_alliance() {
    let mut s = game(3, true);
    let inside = h(6, 5);
    for tile in inside.within(2) {
        s.map.get_mut(tile).unwrap().owner = Some(PlayerId(1));
    }
    let edge = inside.neighbors()[0];
    let start = edge.neighbors()[0];
    assert_eq!(s.map.get(start).unwrap().owner, Some(PlayerId(1)));
    let outside = h(2, 5);
    let unit = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, outside);
    let into =
        |s: &GameState| s.passage_allowed(PlayerId(0), UnitKind::Spearman, Some(PlayerId(1)));
    assert!(!into(&s));

    // Offer and accept Open Borders.
    let view = player_view(&s, PlayerId(0));
    assert!(view.diplomacy.deals);
    let offer = view
        .diplomacy
        .actions
        .iter()
        .find(|a| a.order == propose(1, TreatyKind::OpenBorders, 0))
        .unwrap();
    assert_eq!(offer.blocked_reason, None);
    assert_eq!((offer.cost, offer.upkeep), (0, 0));
    let (s, events) = deal(&s, 0, 1, TreatyKind::OpenBorders, 0);
    assert!(events.iter().any(|e| matches!(
        e,
        Event::BordersOpened {
            a: TeamId(0),
            b: TeamId(1),
            ..
        }
    )));
    assert!(borders_open(&s, 0, 1) && into(&s));
    assert!(!s.shares_vision(PlayerId(0), PlayerId(1)));
    let view = player_view(&s, PlayerId(0));
    assert_eq!(view.diplomacy.open_borders, vec![(TeamId(0), TeamId(1))]);
    assert!(view.passage_allowed(PlayerId(0), UnitKind::Spearman, Some(PlayerId(1))));
    // A third team still may not enter.
    assert!(!s.passage_allowed(PlayerId(2), UnitKind::Spearman, Some(PlayerId(1))));
    assert!(
        errors(&s, 0, &[propose(1, TreatyKind::OpenBorders, 0)])[0].contains("already have Open")
    );

    // A unit walks in at Peace.
    let mut s = s;
    s.units.get_mut(&unit).unwrap().pos = start;
    let order = Order::MoveUnit { unit, to: inside };
    assert!(errors(&s, 0, std::slice::from_ref(&order)).is_empty());
    let (s, _) = step(&s, &[(0, vec![order])]);
    assert_ne!(s.units[&unit].pos, start, "the unit moved into their land");

    // Either side closes them, free, next turn; the unit is not expelled.
    let pos = s.units[&unit].pos;
    assert!(errors(&s, 0, &[close_borders(2)])[0].contains("No Open Borders to end"));
    let view = player_view(&s, PlayerId(1));
    let close = view
        .diplomacy
        .actions
        .iter()
        .find(|a| a.order == close_borders(0))
        .unwrap();
    assert_eq!(
        (close.blocked_reason.as_deref(), close.cost, close.betrayal),
        (None, 0, false)
    );
    let (closed, events) = step(&s, &[(1, vec![close_borders(0)])]);
    assert!(events.iter().any(|e| matches!(
        e,
        Event::BordersClosed { reason, .. } if reason.contains("closed the borders")
    )));
    // Named by faction, as in the rival list (every empire here is Swiss, so the player name
    // follows to tell them apart).
    let closer = legatum_core::data::faction_name(s.player(PlayerId(1)).faction);
    let named = events.iter().find_map(|e| match e {
        Event::BordersClosed { reason, .. } => Some(reason.clone()),
        _ => None,
    });
    let named = named.unwrap();
    assert!(
        named.starts_with(&format!("{closer} · {}", s.player(PlayerId(1)).name)),
        "{named}"
    );
    assert!(!borders_open(&closed, 0, 1) && !into(&closed));
    assert_eq!(closed.units[&unit].pos, pos);
    assert!(closed.diplomacy.as_ref().unwrap().betrayals.is_empty());

    // A surprise war ends them in the same turn.
    let (s, events) = step(&s, &[(1, vec![war(0)])]);
    assert!(events.iter().any(|e| matches!(
        e,
        Event::BordersClosed { reason, .. } if reason.contains("War")
    )));
    assert!(!borders_open(&s, 0, 1));
    assert_eq!(
        s.diplomacy
            .as_ref()
            .unwrap()
            .relation(TeamId(0), TeamId(1))
            .unwrap()
            .state,
        RelationState::War
    );
    assert!(errors(&s, 0, &[propose(1, TreatyKind::OpenBorders, 0)])[0].contains("make peace"));
}

#[test]
fn an_alliance_replaces_open_borders() {
    let s = game(2, true);
    let (s, _) = deal(&s, 0, 1, TreatyKind::OpenBorders, 0);
    assert!(borders_open(&s, 0, 1));
    let (s, events) = deal(&s, 1, 0, TreatyKind::Alliance, 0);
    assert!(s.allied(PlayerId(0), PlayerId(1)));
    assert!(events.iter().any(|e| matches!(
        e,
        Event::BordersClosed { reason, .. } if reason.contains("Alliance")
    )));
    assert!(!borders_open(&s, 0, 1));
    // Allies don't need Open Borders.
    assert!(errors(&s, 0, &[propose(1, TreatyKind::OpenBorders, 0)])[0].contains("allied"));
}

#[test]
fn gold_gifts_reach_a_met_empire_not_at_war() {
    let s = game(3, true);
    let gift = |to: u8| Order::GiveGold {
        to: PlayerId(to),
        amount: 25,
    };
    assert!(errors(&s, 0, &[gift(1)]).is_empty());
    let (moved, events) = gold_moved(&s, &[(0, vec![gift(1)])]);
    // The Swiss giver also earns a little less interest on the Gold it gave away.
    assert!((-26..=-25).contains(&moved[0]), "{moved:?}");
    assert_eq!(moved[1..], [25, 0]);
    assert!(events.iter().any(|e| matches!(
        e,
        Event::GoldGiven {
            from: PlayerId(0),
            to: PlayerId(1),
            amount: 25
        }
    )));
    // The receiver's team sees the gift; a third team does not.
    let (after, events) = step(&s, &[(0, vec![gift(1)])]);
    let seen = |p: u8| {
        use legatum_core::event_visibility::{VisibleEvent, event_visibility_view, visible_events};
        let (before_view, after_view) = (
            event_visibility_view(&s, PlayerId(p)),
            event_visibility_view(&after, PlayerId(p)),
        );
        visible_events(&events, &before_view, &after_view)
            .iter()
            .any(|e| matches!(e, VisibleEvent::Complete(Event::GoldGiven { .. })))
    };
    assert!(seen(0) && seen(1) && !seen(2));

    // At War: refused.
    let (s, _) = step(&s, &[(0, vec![war(2)])]);
    assert!(errors(&s, 0, &[gift(2)])[0].contains("you are at War with"));
    // Not met: refused.
    let mut s = s;
    s.diplomacy.as_mut().unwrap().contacts = Some(Default::default());
    assert!(errors(&s, 0, &[gift(1)])[0].contains("is not on your team"));
}

fn propose_gpt(to: u8, kind: TreatyKind, gold: i32, gold_per_turn: i32) -> Order {
    Order::ProposeTreaty {
        to: TeamId(to),
        kind,
        gold,
        gold_per_turn,
        food_per_turn: 0,
        resources: Vec::new(),
    }
}

#[test]
fn gpt_deal_transfers_for_ten_turns_updates_breakdown_and_expires() {
    // 3 Swiss empires with 1000 Gold each -> +10 GPT interest each.
    let mut s = game(3, true);
    for p in &mut s.players {
        p.gold = 1000;
    }
    let (s, _) = step(
        &s,
        &[(0, vec![propose_gpt(1, TreatyKind::OpenBorders, 0, 4)])],
    );
    let id = proposal_id(&s);
    let (mut s, _) = step(&s, &[(1, vec![accept(id)])]);

    // Active GPT deal starts with 10 turns_left and shows in view & economy breakdown.
    let d = s.diplomacy.as_ref().unwrap();
    assert_eq!(d.gpt_deals.len(), 1);
    assert_eq!(d.gpt_deals[0].turns_left, diplomacy::GPT_DEAL_TURNS);
    assert_eq!(d.gpt_deals[0].gold_per_turn, 4);

    let v0 = player_view(&s, PlayerId(0));
    let v1 = player_view(&s, PlayerId(1));
    let v2 = player_view(&s, PlayerId(2));
    assert_eq!(v0.diplomacy.gpt_deals.len(), 1);
    assert_eq!(v1.diplomacy.gpt_deals.len(), 1);
    // Third party does not see private GPT deal.
    assert!(v2.diplomacy.gpt_deals.is_empty());
    assert!(
        v0.economy
            .gold_per_turn
            .parts
            .iter()
            .any(|(label, amt)| label.contains("Deal to") && *amt == -4)
    );
    assert!(
        v1.economy
            .gold_per_turn
            .parts
            .iter()
            .any(|(label, amt)| label.contains("Deal from") && *amt == 4)
    );

    // Step 30 turns: each turn transfers 4 GPT and decrements turns_left until removed after turn 30.
    for remaining in (1..=diplomacy::GPT_DEAL_TURNS).rev() {
        assert_eq!(
            s.diplomacy.as_ref().unwrap().gpt_deals[0].turns_left,
            remaining
        );
        let inc0 = economy::player_income(&s, PlayerId(0)).gold.total;
        let inc1 = economy::player_income(&s, PlayerId(1)).gold.total;
        let g0 = s.player(PlayerId(0)).gold;
        let g1 = s.player(PlayerId(1)).gold;
        let (next, _) = step(&s, &[]);
        assert_eq!(next.player(PlayerId(0)).gold, g0 + inc0);
        assert_eq!(next.player(PlayerId(1)).gold, g1 + inc1);
        s = next;
    }
    assert!(s.diplomacy.as_ref().unwrap().gpt_deals.is_empty());
    assert!(
        !economy::player_income(&s, PlayerId(0))
            .gold
            .parts
            .iter()
            .any(|(label, _)| label.contains("Deal to"))
    );
}

#[test]
fn gpt_deal_cancels_immediately_on_war() {
    let mut s = game(2, true);
    for p in &mut s.players {
        p.gold = 1000;
    }
    let (s, _) = step(
        &s,
        &[(0, vec![propose_gpt(1, TreatyKind::OpenBorders, 0, 4)])],
    );
    let id = proposal_id(&s);
    let (s, _) = step(&s, &[(1, vec![accept(id)])]);
    assert_eq!(s.diplomacy.as_ref().unwrap().gpt_deals.len(), 1);

    // Declaring surprise war cancels the GPT deal immediately before economy resolves!
    let (after_war, _) = step(&s, &[(0, vec![war(1)])]);
    assert!(after_war.at_war(PlayerId(0), PlayerId(1)));
    assert!(after_war.diplomacy.as_ref().unwrap().gpt_deals.is_empty());
}

#[test]
fn gpt_deal_cancels_immediately_on_elimination() {
    let mut s = game(2, true);
    for p in &mut s.players {
        p.gold = 1000;
    }
    let (s, _) = step(
        &s,
        &[(0, vec![propose_gpt(1, TreatyKind::OpenBorders, 0, 4)])],
    );
    let id = proposal_id(&s);
    let (mut s, _) = step(&s, &[(1, vec![accept(id)])]);
    assert_eq!(s.diplomacy.as_ref().unwrap().gpt_deals.len(), 1);

    // Remove payer's only city so check_elimination eliminates them before process_cities.
    let city_ids: Vec<CityId> = s.cities_of(PlayerId(0)).map(|c| c.id).collect();
    for id in city_ids {
        let pos = s.cities.remove(&id).unwrap().pos;
        s.map.get_mut(pos).unwrap().city = None;
    }
    let (after, _) = step(&s, &[]);
    assert!(!after.player(PlayerId(0)).alive);
    assert!(after.diplomacy.as_ref().unwrap().gpt_deals.is_empty());
}

#[test]
fn gpt_solvency_cap_blocks_excess_offers_and_cumulative_overcommit() {
    let mut s = game(3, true);
    // 500 Gold Swiss -> +5 interest and +1 from the city center = +6 net GPT each.
    for p in &mut s.players {
        p.gold = 500;
    }
    assert_eq!(diplomacy::available_gpt(&s, PlayerId(0)), 6);

    // Exceeding net GPT (7 > 6) is rejected.
    let errs = errors(&s, 0, &[propose_gpt(1, TreatyKind::OpenBorders, 0, 7)]);
    assert!(
        !errs.is_empty() && errs[0].contains("Gold a turn"),
        "{errs:?}"
    );

    // Two same-turn offers (3 + 4 = 7 > 6) reject the second.
    let errs = errors(
        &s,
        0,
        &[
            propose_gpt(1, TreatyKind::OpenBorders, 0, 3),
            propose_gpt(2, TreatyKind::OpenBorders, 0, 4),
        ],
    );
    assert_eq!(errs.len(), 1, "{errs:?}");
    assert!(errs[0].contains("your income is"), "{errs:?}");

    // Accepting an incoming demand exceeding net GPT is also rejected.
    let (s, _) = step(
        &s,
        &[(0, vec![propose_gpt(1, TreatyKind::OpenBorders, 0, -7)])],
    );
    let id = proposal_id(&s);
    let errs = errors(&s, 1, &[accept(id)]);
    assert!(
        !errs.is_empty() && errs[0].contains("Gold a turn"),
        "{errs:?}"
    );
}

#[test]
fn gpt_insolvency_clamps_treasury_at_zero_without_crash() {
    let mut s = game(2, true);
    for p in &mut s.players {
        p.gold = 1000;
    }
    let (s, _) = step(
        &s,
        &[(0, vec![propose_gpt(1, TreatyKind::OpenBorders, 0, 5)])],
    );
    let id = proposal_id(&s);
    let (mut s, _) = step(&s, &[(1, vec![accept(id)])]);

    // Full insolvency: drain payer's treasury to 0 (Swiss interest drops to 0, leaving only the
    // city center's 1 Gold). Compare against an identical baseline with no GPT deal: only that
    // 1 Gold moves, the payer ends at 0 and zero Gold is minted.
    s.player_mut(PlayerId(0)).gold = 0;
    let mut baseline = s.clone();
    baseline.diplomacy.as_mut().unwrap().gpt_deals.clear();

    assert_eq!(economy::player_income(&baseline, PlayerId(0)).gold.total, 1);
    assert_eq!(economy::player_income(&s, PlayerId(0)).gold.total, 0);
    assert_eq!(
        economy::player_income(&s, PlayerId(1)).gold.total,
        economy::player_income(&baseline, PlayerId(1)).gold.total + 1
    );

    let (after, _) = step(&s, &[]);
    let (base_after, _) = step(&baseline, &[]);
    let payer_delta = after.player(PlayerId(0)).gold - base_after.player(PlayerId(0)).gold;
    let recip_delta = after.player(PlayerId(1)).gold - base_after.player(PlayerId(1)).gold;
    assert_eq!(after.player(PlayerId(0)).gold, 0);
    assert_eq!(payer_delta, -1);
    assert_eq!(recip_delta, 1);
    assert_eq!(payer_delta + recip_delta, 0);
    assert_eq!(
        after.diplomacy.as_ref().unwrap().gpt_deals[0].turns_left,
        diplomacy::GPT_DEAL_TURNS - 1
    );

    // Partial shortfall: payer has only 2 Gold left (+1 city center income) against a 5 GPT
    // deal. Exactly 3 Gold transfers: payer delta -3, recipient delta +3 (exact conservation).
    let mut partial = after;
    partial.player_mut(PlayerId(0)).gold = 2;
    let mut partial_base = partial.clone();
    partial_base.diplomacy.as_mut().unwrap().gpt_deals.clear();

    assert_eq!(economy::player_income(&partial, PlayerId(0)).gold.total, -2);
    assert_eq!(
        economy::player_income(&partial, PlayerId(1)).gold.total,
        economy::player_income(&partial_base, PlayerId(1))
            .gold
            .total
            + 3
    );

    let (partial_after, _) = step(&partial, &[]);
    let (partial_base_after, _) = step(&partial_base, &[]);
    let p_delta =
        partial_after.player(PlayerId(0)).gold - partial_base_after.player(PlayerId(0)).gold;
    let r_delta =
        partial_after.player(PlayerId(1)).gold - partial_base_after.player(PlayerId(1)).gold;
    assert_eq!(partial_after.player(PlayerId(0)).gold, 0);
    assert_eq!(p_delta, -3);
    assert_eq!(r_delta, 3);
    assert_eq!(p_delta + r_delta, 0);
}

#[test]
fn incoming_gpt_covers_recipient_upkeep_before_bankruptcy_check() {
    let mut s = game(2, true);
    // Solvent Swiss payer (3000 Gold -> +30 net GPT) offers 20 GPT to P1.
    s.player_mut(PlayerId(0)).gold = 3000;
    s.player_mut(PlayerId(1)).gold = 0;
    let (s, _) = step(
        &s,
        &[(0, vec![propose_gpt(1, TreatyKind::OpenBorders, 0, 20)])],
    );
    let id = proposal_id(&s);
    let (mut s, _) = step(&s, &[(1, vec![accept(id)])]);

    // Give recipient P1 0 Gold and 4 Spearmen costing 6 upkeep
    // (+1 city center - 6 upkeep + 20 GPT = +15).
    s.player_mut(PlayerId(1)).gold = 0;
    for k in 0..4 {
        spawn_unit(&mut s, PlayerId(1), UnitKind::Spearman, h(4 + k, 4));
    }
    assert_eq!(economy::upkeep(&s, PlayerId(1)), 6);
    legatum_core::validation::check_state(&s).expect("state with active GPT deal is valid");

    let view = player_view(&s, PlayerId(1));
    assert_eq!(view.economy.bankruptcy, None);
    assert_eq!(view.economy.gold_per_turn.total, 15);
    assert_eq!(economy::player_income(&s, PlayerId(1)).gold.total, 15);

    let spearmen_before = s
        .units_of(PlayerId(1))
        .filter(|u| u.kind == UnitKind::Spearman)
        .count();
    let (after, events) = step(&s, &[]);
    let spearmen_after = after
        .units_of(PlayerId(1))
        .filter(|u| u.kind == UnitKind::Spearman)
        .count();

    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::UnitDisbanded { owner, .. } if *owner == PlayerId(1))),
        "incoming GPT must prevent recipient bankruptcy disband: {events:?}"
    );
    assert_eq!(spearmen_after, spearmen_before);
    assert_eq!(after.player(PlayerId(1)).gold, 15);
}

fn propose_trade(
    to: u8,
    kind: TreatyKind,
    gold: i32,
    gold_per_turn: i32,
    resources: Vec<diplomacy::ResourceTerm>,
) -> Order {
    Order::ProposeTreaty {
        to: TeamId(to),
        kind,
        gold,
        gold_per_turn,
        food_per_turn: 0,
        resources,
    }
}

/// Put `n` of `kind` in `player`'s stockpile. No deposit is on the map, so nothing else comes in.
fn give(s: &mut GameState, player: u8, kind: SupplyKind, n: i32) {
    s.player_mut(PlayerId(player)).stock.insert(kind, n);
}

fn iron(s: &GameState, player: u8) -> i32 {
    held(s.player(PlayerId(player)), SupplyKind::Iron)
}

/// A Trade offer to `to` with one Iron term: what the proposer gives, or asks for (negative).
fn iron_trade(to: u8, gold: i32, amount: i32) -> Order {
    propose_trade(
        to,
        TreatyKind::Trade,
        gold,
        0,
        vec![diplomacy::ResourceTerm {
            resource: SupplyKind::Iron,
            amount,
        }],
    )
}

#[test]
fn the_same_teammate_must_have_both_the_road_and_the_requested_iron() {
    let mut s = game(3, true);
    s.players[2].team = TeamId(1);
    for p in &mut s.players {
        p.techs.insert(TechId::IronWorking);
    }
    give(&mut s, 2, SupplyKind::Iron, 2);
    let ask = propose_trade(
        1,
        TreatyKind::Trade,
        0,
        0,
        vec![diplomacy::ResourceTerm {
            resource: SupplyKind::Iron,
            amount: -1,
        }],
    );
    assert!(errors(&s, 0, std::slice::from_ref(&ask)).is_empty());
    // The road still reaches P1 but only P2 can provide Iron.
    s.map.get_mut(h(8, 11)).unwrap().road = 0;
    assert!(roads::commercial_connected(&s, PlayerId(0), PlayerId(1)));
    assert!(!roads::commercial_connected(&s, PlayerId(0), PlayerId(2)));
    assert!(
        errors(&s, 0, &[ask])
            .iter()
            .any(|e| e.contains("No single empire"))
    );
}

#[test]
fn a_signed_deal_moves_a_lump_once_and_leaves_nothing_running() {
    let mut s = game(3, true);
    for p in &mut s.players {
        p.techs.insert(TechId::IronWorking);
    }
    give(&mut s, 0, SupplyKind::Iron, 30);
    // P0 sells 20 Iron for 50 Gold.
    let offer = iron_trade(1, -50, 20);
    assert!(errors(&s, 0, std::slice::from_ref(&offer)).is_empty());
    let (s, _) = step(&s, &[(0, vec![offer])]);
    assert_eq!(
        (iron(&s, 0), iron(&s, 1)),
        (30, 0),
        "an offer moves nothing"
    );
    let answer = [(1, vec![accept(proposal_id(&s))])];
    let (moved, events) = gold_moved(&s, &answer);
    assert_eq!(moved[..2], [50, -50]);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::ProposalAccepted { .. }))
    );
    let (s, _) = step(&s, &answer);
    assert_eq!((iron(&s, 0), iron(&s, 1)), (10, 20));
    validation::check_state(&s).unwrap();

    // Nothing runs on: the next turns move neither Iron nor Gold.
    let (moved, _) = gold_moved(&s, &[]);
    assert_eq!(moved[..2], [0, 0]);
    let (s, _) = step(&s, &[]);
    assert_eq!((iron(&s, 0), iron(&s, 1)), (10, 20));

    // The Iron is the buyer's own: it can be sold on.
    let (s, _) = step(&s, &[(1, vec![iron_trade(2, 0, 15)])]);
    let id = proposal_id(&s);
    let (s, _) = step(&s, &[(2, vec![accept(id)])]);
    assert_eq!((iron(&s, 0), iron(&s, 1), iron(&s, 2)), (10, 5, 15));
}

#[test]
fn the_works_leave_what_an_open_offer_promises() {
    let mut s = game(3, true);
    s.setup.industry = true;
    s.setup = legatum_core::industry::apply(&s.setup.clone());
    for p in &mut s.players {
        p.techs.insert(TechId::IronWorking);
    }
    let city = s.cities_of(PlayerId(0)).next().unwrap().id;
    let forge = legatum_core::BuildingKind::Forge;
    economy::install_building(s.cities.get_mut(&city).unwrap(), forge);
    give(&mut s, 0, SupplyKind::Iron, 50);
    let steel = |s: &GameState| held(s.player(PlayerId(0)), SupplyKind::Steel);
    assert_eq!(steel(&step(&s, &[]).0), 1, "the Forge runs");

    // All 50 are offered: the Forge waits while the offer is open, and signs before it runs.
    let (s, _) = step(&s, &[(0, vec![iron_trade(1, -50, 50)])]);
    assert_eq!((iron(&s, 0), steel(&s)), (50, 0));
    let id = proposal_id(&s);
    let (s, _) = step(&s, &[(1, vec![accept(id)])]);
    assert_eq!((iron(&s, 0), iron(&s, 1), steel(&s)), (0, 50, 0));
}

#[test]
fn a_deal_swaps_one_resource_for_another() {
    let mut s = game(2, true);
    for p in &mut s.players {
        p.techs.extend([TechId::IronWorking, TechId::Gunpowder]);
    }
    give(&mut s, 0, SupplyKind::Iron, 12);
    give(&mut s, 1, SupplyKind::Niter, 9);
    let term = |resource, amount| diplomacy::ResourceTerm { resource, amount };
    let swap = propose_trade(
        1,
        TreatyKind::Trade,
        0,
        0,
        vec![term(SupplyKind::Iron, 12), term(SupplyKind::Niter, -9)],
    );
    let (s, _) = step(&s, &[(0, vec![swap])]);
    let id = proposal_id(&s);
    let (s, _) = step(&s, &[(1, vec![accept(id)])]);
    let stock = |p| s.player(PlayerId(p)).stock.clone();
    assert_eq!(stock(0), [(SupplyKind::Niter, 9)].into());
    assert_eq!(stock(1), [(SupplyKind::Iron, 12)].into());
}

/// Two empires with Industry and every technology, and nothing in stock.
fn industry_game() -> GameState {
    let mut s = game(2, true);
    s.setup.industry = true;
    s.setup = legatum_core::industry::apply(&s.setup.clone());
    for p in &mut s.players {
        p.techs.extend(TechId::ALL);
    }
    s
}

fn one_trade(to: u8, resource: SupplyKind, amount: i32) -> Order {
    let terms = vec![diplomacy::ResourceTerm { resource, amount }];
    propose_trade(to, TreatyKind::Trade, 0, 0, terms)
}

#[test]
fn a_deal_moves_every_material() {
    for kind in SupplyKind::ALL {
        // P0 gives 12, then asks for 12.
        for (amount, giver, taker) in [(12, 0, 1), (-12, 1, 0)] {
            let mut s = industry_game();
            give(&mut s, giver, kind, 15);
            let (s, _) = step(&s, &[(0, vec![one_trade(1, kind, amount)])]);
            let id = proposal_id(&s);
            let (s, _) = step(&s, &[(1, vec![accept(id)])]);
            let has = |p| held(s.player(PlayerId(p)), kind);
            assert_eq!((has(giver), has(taker)), (3, 12), "{kind:?}");
            validation::check_state(&s).unwrap();
        }
    }
}

#[test]
fn goods_in_a_deal_follow_the_rules_of_raw_resources() {
    use SupplyKind::{Machines, Oil, Steel};
    let mut s = industry_game();
    give(&mut s, 0, Machines, 12);
    give(&mut s, 1, Machines, 7);
    let first = |s: &GameState, order| errors(s, 0, &[order]).remove(0);
    let short = first(&s, one_trade(1, Machines, 13));
    assert_eq!(short, "This offer gives 13 Machines; you have 12 free");
    let short = first(&s, one_trade(1, Machines, -8));
    assert!(
        short.starts_with("This offer asks for 8 Machines"),
        "{short}"
    );

    // Both sides need the technology of the building that makes them, and see the other's free
    // stock only then.
    let seen = |s: &GameState| {
        let v = player_view(s, PlayerId(1));
        v.diplomacy.spare_supply[&PlayerId(0)]
            .get(&Machines)
            .copied()
    };
    assert_eq!(seen(&s), Some(12));
    let tech = market::needs(&s, PlayerId(0), Machines).unwrap();
    for (lacks, says) in [
        (0, "You can't make Machines yet"),
        (1, "Switzerland · AI 2 can't make Machines yet"),
    ] {
        let mut s = s.clone();
        s.player_mut(PlayerId(lacks)).techs.remove(&tech);
        assert_eq!(first(&s, one_trade(1, Machines, 5)), says);
        assert_eq!(seen(&s), None);
    }

    // The works and the market leave alone what an open offer promises.
    let city = s.cities_of(PlayerId(0)).next().unwrap().id;
    economy::install_building(s.cities.get_mut(&city).unwrap(), BuildingKind::Factory);
    give(&mut s, 0, Steel, 30);
    give(&mut s, 0, Oil, 30);
    let machines = |s: &GameState| held(s.player(PlayerId(0)), Machines);
    assert!(machines(&step(&s, &[]).0) > 12, "the Factory runs");
    let (s, _) = step(&s, &[(0, vec![one_trade(1, Steel, 30)])]);
    assert_eq!(machines(&s), 12);
    assert_eq!(market::can_sell(&s, PlayerId(0), Steel), 0);
}

#[test]
fn old_offers_of_raw_resources_still_load() {
    let load = |name: &str| {
        let json = format!(r#"{{"resource":"{name}","amount":3}}"#);
        serde_json::from_str::<diplomacy::ResourceTerm>(&json)
            .unwrap()
            .resource
    };
    for kind in SupplyKind::ALL {
        if let Some(raw) = kind.as_resource() {
            let name = serde_json::to_value(raw).unwrap();
            assert_eq!(load(name.as_str().unwrap()), kind);
        }
    }
    assert_eq!(load("Lithium"), SupplyKind::Silicon);
}

#[test]
fn a_seller_who_no_longer_has_the_goods_signs_nothing() {
    let mut s = game(2, true);
    for p in &mut s.players {
        p.techs.insert(TechId::IronWorking);
    }
    give(&mut s, 0, SupplyKind::Iron, 20);
    let (mut s, _) = step(&s, &[(0, vec![iron_trade(1, -50, 20)])]);
    let answer = [(1, vec![accept(proposal_id(&s))])];
    give(&mut s, 0, SupplyKind::Iron, 19);
    let (moved, events) = gold_moved(&s, &answer);
    assert_eq!(moved, [0, 0]);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::ProposalAccepted { .. }))
    );
    let (s, _) = step(&s, &answer);
    assert_eq!((iron(&s, 0), iron(&s, 1)), (19, 0));
}

#[test]
fn resource_terms_need_the_reveal_the_stock_and_no_double_promise() {
    let mut s = game(3, true);
    give(&mut s, 0, SupplyKind::Iron, 2);

    // Empty Trade offer is refused.
    let empty = propose_trade(1, TreatyKind::Trade, 0, 0, Vec::new());
    assert!(
        errors(&s, 0, &[empty])[0]
            .contains("needs Gold, Gold a turn, Food or a strategic resource")
    );

    // Unrevealed by proposer is refused.
    let offer = propose_trade(
        1,
        TreatyKind::Trade,
        0,
        0,
        vec![diplomacy::ResourceTerm {
            resource: SupplyKind::Iron,
            amount: 1,
        }],
    );
    assert!(errors(&s, 0, std::slice::from_ref(&offer))[0].contains("not revealed Iron"));

    // Revealed by proposer only (not recipient) is refused.
    s.player_mut(PlayerId(0)).techs.insert(TechId::IronWorking);
    for (faction, says) in [
        (legatum_core::Faction::Rome, "Rome has not revealed Iron"),
        (legatum_core::Faction::Celts, "Celts have not revealed Iron"),
    ] {
        s.player_mut(PlayerId(1)).faction = faction;
        let refused = errors(&s, 0, std::slice::from_ref(&offer)).remove(0);
        assert!(refused.contains(says), "{refused}");
    }

    // Goods exist only with Industry.
    s.player_mut(PlayerId(1)).techs.insert(TechId::IronWorking);
    s.player_mut(PlayerId(2)).techs.insert(TechId::IronWorking);
    let goods = propose_trade(
        1,
        TreatyKind::Trade,
        0,
        0,
        vec![diplomacy::ResourceTerm {
            resource: SupplyKind::Steel,
            amount: 1,
        }],
    );
    assert!(errors(&s, 0, &[goods])[0].contains("This game has no Steel"));

    // Exceeding spare (3 > 2) is refused.
    let too_much = propose_trade(
        1,
        TreatyKind::Trade,
        0,
        0,
        vec![diplomacy::ResourceTerm {
            resource: SupplyKind::Iron,
            amount: 3,
        }],
    );
    assert!(errors(&s, 0, &[too_much])[0].contains("you have 2 free"));

    // Cumulative same-turn overcommit (2 to P1 + 1 to P2 = 3 > 2) rejects the second order.
    let errs = errors(
        &s,
        0,
        &[
            propose_trade(
                1,
                TreatyKind::Trade,
                0,
                0,
                vec![diplomacy::ResourceTerm {
                    resource: SupplyKind::Iron,
                    amount: 2,
                }],
            ),
            propose_trade(
                2,
                TreatyKind::Trade,
                0,
                0,
                vec![diplomacy::ResourceTerm {
                    resource: SupplyKind::Iron,
                    amount: 1,
                }],
            ),
        ],
    );
    assert_eq!(errs.len(), 1, "{errs:?}");
    assert!(errs[0].contains("add up to 3"), "{errs:?}");

    // Deals off refuses Trade and resource terms.
    let off = game(2, false);
    assert_eq!(errors(&off, 0, &[offer]), vec![DEALS_OFF.to_string()]);
}

#[test]
fn public_spare_supply_exposes_met_mutually_revealed_resources_only() {
    let mut s = game(3, true);
    give(&mut s, 0, SupplyKind::Iron, 2);
    s.player_mut(PlayerId(0)).techs.insert(TechId::IronWorking);

    // P1 hasn't revealed Iron yet -> empty.
    let v1 = player_view(&s, PlayerId(1));
    assert!(v1.diplomacy.spare_supply.is_empty());

    // P1 reveals Iron -> sees P0's 2 spare Iron and own 0 spare Iron.
    s.player_mut(PlayerId(1)).techs.insert(TechId::IronWorking);
    let v1 = player_view(&s, PlayerId(1));
    assert_eq!(
        v1.diplomacy
            .spare_supply
            .get(&PlayerId(0))
            .and_then(|m| m.get(&SupplyKind::Iron)),
        Some(&2)
    );

    // Unmet empire is hidden.
    s.diplomacy.as_mut().unwrap().contacts = Some(Default::default());
    let v1_unmet = player_view(&s, PlayerId(1));
    assert!(!v1_unmet.diplomacy.spare_supply.contains_key(&PlayerId(0)));
}

#[test]
fn declaring_war_while_owing_gpt_records_visible_betrayal() {
    let mut s = game(2, true);
    for p in &mut s.players {
        p.gold = 1000;
    }
    let (s, _) = step(
        &s,
        &[(
            0,
            vec![propose_trade(1, TreatyKind::Trade, -100, 4, Vec::new())],
        )],
    );
    let id = proposal_id(&s);
    let (s, _) = step(&s, &[(1, vec![accept(id)])]);

    // P0 owes 4 GPT to P1 -> DeclareWar shows betrayal: true for P0, false for creditor P1.
    let v0 = player_view(&s, PlayerId(0));
    let v1 = player_view(&s, PlayerId(1));
    assert!(
        v0.diplomacy
            .actions
            .iter()
            .find(|a| a.order == war(1))
            .unwrap()
            .betrayal
    );
    assert!(
        !v1.diplomacy
            .actions
            .iter()
            .find(|a| a.order == war(0))
            .unwrap()
            .betrayal
    );

    // Creditor P1 declaring War does NOT record a GPT-default betrayal.
    let (creditor_war, creditor_events) = step(&s, &[(1, vec![war(0)])]);
    assert!(
        creditor_war
            .diplomacy
            .as_ref()
            .unwrap()
            .betrayals
            .is_empty()
    );
    assert!(
        !creditor_events
            .iter()
            .any(|e| matches!(e, Event::AllianceBetrayed { .. }))
    );

    // Debtor P0 declaring War cancels GPT AND records a 20-turn visible betrayal.
    let (debtor_war, debtor_events) = step(&s, &[(0, vec![war(1)])]);
    assert!(debtor_war.diplomacy.as_ref().unwrap().gpt_deals.is_empty());
    let betrayals = &debtor_war.diplomacy.as_ref().unwrap().betrayals;
    assert_eq!(betrayals.len(), 1);
    assert_eq!(betrayals[0].by, TeamId(0));
    assert_eq!(betrayals[0].against, TeamId(1));
    assert_eq!(
        betrayals[0].until,
        betrayals[0].turn + diplomacy::BETRAYAL_TURNS
    );
    assert!(
        debtor_events
            .iter()
            .any(|e| matches!(e, Event::AllianceBetrayed { .. }))
    );
}

#[test]
fn a_war_declared_the_turn_a_deal_is_signed_stops_it() {
    let mut s = game(2, true);
    for p in &mut s.players {
        p.techs.insert(TechId::IronWorking);
    }
    give(&mut s, 0, SupplyKind::Iron, 20);
    let (s, _) = step(&s, &[(0, vec![iron_trade(1, 0, 20)])]);
    let id = proposal_id(&s);
    let (signed, _) = step(&s, &[(1, vec![accept(id)])]);
    assert_eq!((iron(&signed, 0), iron(&signed, 1)), (0, 20));
    let (after, _) = step(&s, &[(0, vec![war(1)]), (1, vec![accept(id)])]);
    assert!(after.at_war(PlayerId(0), PlayerId(1)));
    assert_eq!((iron(&after, 0), iron(&after, 1)), (20, 0));
    // War after the handover doesn't take the Iron back.
    let (later, _) = step(&signed, &[(0, vec![war(1)])]);
    assert_eq!((iron(&later, 0), iron(&later, 1)), (0, 20));
}

#[test]
fn resolver_enforces_evolving_capacity_and_validation_rolls_back_rejected_orders() {
    let mut s = game(4, true);
    for p in &mut s.players {
        p.techs.insert(TechId::IronWorking);
        p.techs.insert(TechId::Gunpowder);
    }
    give(&mut s, 0, SupplyKind::Iron, 2);
    give(&mut s, 0, SupplyKind::Niter, 2);

    // Order 0 (valid): reserves all 2 Niter.
    // Order 1 (individually valid: 2 Iron + 2 Niter, fails cumulatively on Niter after
    // tentatively reserving 2 Iron): must roll back its tentative Iron reservation.
    // Order 2 (valid): offers the 2 Iron — must succeed because Order 1 rolled back.
    let errs = validate_orders(
        &s,
        PlayerId(0),
        &[
            propose_trade(
                1,
                TreatyKind::Trade,
                0,
                0,
                vec![diplomacy::ResourceTerm {
                    resource: SupplyKind::Niter,
                    amount: 2,
                }],
            ),
            propose_trade(
                2,
                TreatyKind::Trade,
                0,
                0,
                vec![
                    diplomacy::ResourceTerm {
                        resource: SupplyKind::Iron,
                        amount: 2,
                    },
                    diplomacy::ResourceTerm {
                        resource: SupplyKind::Niter,
                        amount: 2,
                    },
                ],
            ),
            propose_trade(
                3,
                TreatyKind::Trade,
                0,
                0,
                vec![diplomacy::ResourceTerm {
                    resource: SupplyKind::Iron,
                    amount: 2,
                }],
            ),
        ],
    );
    assert_eq!(
        errs.len(),
        1,
        "only index 1 should fail cumulatively: {errs:?}"
    );
    assert_eq!(errs[0].index, 1);

    // A request is checked against what the target could sell (does not leak target's private outgoing
    // reservations) and requires a single living recipient on the target team to cover all
    // requested resources.
    let mut team_s = game(4, true);
    team_s.players[2].team = TeamId(1); // P1 and P2 share TeamId(1)
    for p in &mut team_s.players {
        p.techs.insert(TechId::IronWorking);
        p.techs.insert(TechId::Gunpowder);
    }
    give(&mut team_s, 1, SupplyKind::Iron, 2);
    give(&mut team_s, 2, SupplyKind::Niter, 2);
    // Split across teammates: neither P1 nor P2 alone can supply both Iron and Niter.
    let split_errs = errors(
        &team_s,
        0,
        &[propose_trade(
            1,
            TreatyKind::Trade,
            0,
            0,
            vec![
                diplomacy::ResourceTerm {
                    resource: SupplyKind::Iron,
                    amount: -1,
                },
                diplomacy::ResourceTerm {
                    resource: SupplyKind::Niter,
                    amount: -1,
                },
            ],
        )],
    );
    assert!(
        split_errs.iter().any(|e| e.contains("No single empire")),
        "split team supply must be rejected: {split_errs:?}"
    );
    // Mixed-direction split: P1 has & knows Iron (not Niter), P2 knows Niter (not Iron).
    // Offering Niter + requesting Iron must fail because neither teammate alone can accept.
    let mut mixed_s = game(4, true);
    mixed_s.players[2].team = TeamId(1);
    mixed_s.players[0].techs.insert(TechId::IronWorking);
    mixed_s.players[0].techs.insert(TechId::Gunpowder);
    mixed_s.players[1].techs.insert(TechId::IronWorking);
    mixed_s.players[2].techs.insert(TechId::Gunpowder);
    give(&mut mixed_s, 1, SupplyKind::Iron, 2);
    give(&mut mixed_s, 0, SupplyKind::Niter, 2);
    let mixed_errs = errors(
        &mixed_s,
        0,
        &[propose_trade(
            1,
            TreatyKind::Trade,
            0,
            0,
            vec![
                diplomacy::ResourceTerm {
                    resource: SupplyKind::Niter,
                    amount: 1,
                },
                diplomacy::ResourceTerm {
                    resource: SupplyKind::Iron,
                    amount: -1,
                },
            ],
        )],
    );
    assert!(
        mixed_errs.iter().any(|e| e.contains("No single empire")),
        "mixed-direction split across teammates must be rejected: {mixed_errs:?}"
    );
    // Private outgoing reservation on P1 does not block P0 from proposing a request against P1's
    // public spare Iron, while P1 accepting still enforces P1's private reservation.
    let (with_pending, _) = step(
        &team_s,
        &[(
            1,
            vec![propose_trade(
                3,
                TreatyKind::Trade,
                0,
                0,
                vec![diplomacy::ResourceTerm {
                    resource: SupplyKind::Iron,
                    amount: 2,
                }],
            )],
        )],
    );
    assert!(
        errors(
            &with_pending,
            0,
            &[propose_trade(
                1,
                TreatyKind::Trade,
                0,
                0,
                vec![diplomacy::ResourceTerm {
                    resource: SupplyKind::Iron,
                    amount: -2,
                }],
            )],
        )
        .is_empty(),
        "proposing must check public spare, not target's private outgoing proposals"
    );
    let (with_req, _) = step(
        &with_pending,
        &[(
            0,
            vec![propose_trade(
                1,
                TreatyKind::Trade,
                0,
                0,
                vec![diplomacy::ResourceTerm {
                    resource: SupplyKind::Iron,
                    amount: -2,
                }],
            )],
        )],
    );
    let req_id = with_req
        .diplomacy
        .as_ref()
        .unwrap()
        .proposals
        .iter()
        .find(|p| p.proposer == PlayerId(0))
        .expect("proposal created")
        .id;
    let accept_errs = errors(&with_req, 1, &[accept(req_id)]);
    assert!(
        accept_errs.iter().any(|e| e.contains("you have 0 free")),
        "target's own accept path must still enforce private reservations: {accept_errs:?}"
    );

    // Signed range check must handle i32::MIN without overflow.
    let min_errs = errors(
        &s,
        0,
        &[propose_trade(
            1,
            TreatyKind::Trade,
            i32::MIN,
            i32::MIN,
            vec![diplomacy::ResourceTerm {
                resource: SupplyKind::Iron,
                amount: i32::MIN,
            }],
        )],
    );
    assert!(!min_errs.is_empty());

    // Resolver enforces evolving capacity: submitting two 2-Iron proposals in the same turn
    // creates only the first and fails the second.
    let (after, events) = step(
        &s,
        &[(
            0,
            vec![
                propose_trade(
                    1,
                    TreatyKind::Trade,
                    0,
                    0,
                    vec![diplomacy::ResourceTerm {
                        resource: SupplyKind::Iron,
                        amount: 2,
                    }],
                ),
                propose_trade(
                    2,
                    TreatyKind::Trade,
                    0,
                    0,
                    vec![diplomacy::ResourceTerm {
                        resource: SupplyKind::Iron,
                        amount: 2,
                    }],
                ),
            ],
        )],
    );
    assert_eq!(
        after.diplomacy.as_ref().unwrap().proposals.len(),
        1,
        "resolver must create only one proposal within spare Iron"
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::OrderFailed { player, reason } if *player == PlayerId(0) && reason.contains("Iron") && reason.contains("free"))),
        "second over-capacity proposal must emit OrderFailed: {events:?}"
    );
}

#[test]
fn requested_and_bundled_resources_move_with_peace_alliance_and_open_borders() {
    let mut s = game(4, true);
    for p in &mut s.players {
        p.techs.insert(TechId::IronWorking);
    }
    give(&mut s, 0, SupplyKind::Iron, 2);
    give(&mut s, 1, SupplyKind::Iron, 2);

    // 1. Requested (negative amount): P2 asks P1 for 1 Iron via OpenBorders.
    let req = propose_trade(
        1,
        TreatyKind::OpenBorders,
        0,
        0,
        vec![diplomacy::ResourceTerm {
            resource: SupplyKind::Iron,
            amount: -1,
        }],
    );
    assert!(errors(&s, 2, std::slice::from_ref(&req)).is_empty());
    let (s, _) = step(&s, &[(2, vec![req])]);
    let id = proposal_id(&s);
    let (s, _) = step(&s, &[(1, vec![accept(id)])]);
    assert!(borders_open(&s, 1, 2));
    assert_eq!(iron(&s, 1), 1);
    assert_eq!(iron(&s, 2), 1);

    // Requesting more than target's spare (2 > 1 remaining) is refused at proposal time.
    let too_much_req = propose_trade(
        1,
        TreatyKind::Trade,
        0,
        0,
        vec![diplomacy::ResourceTerm {
            resource: SupplyKind::Iron,
            amount: -2,
        }],
    );
    assert!(errors(&s, 3, &[too_much_req])[0].contains("has 1 free"));

    // 2. Bundled into Alliance: P0 offers Alliance + 1 Iron to P3.
    let ally = propose_trade(
        3,
        TreatyKind::Alliance,
        0,
        0,
        vec![diplomacy::ResourceTerm {
            resource: SupplyKind::Iron,
            amount: 1,
        }],
    );
    let (s, _) = step(&s, &[(0, vec![ally])]);
    let id = proposal_id(&s);
    let (s, _) = step(&s, &[(3, vec![accept(id)])]);
    assert_eq!(
        s.diplomacy
            .as_ref()
            .unwrap()
            .relation(TeamId(0), TeamId(3))
            .unwrap()
            .state,
        RelationState::Alliance
    );
    assert_eq!(iron(&s, 3), 1);

    // 3. Bundled into Peace: P0 and P2 go to War, then P0 offers Peace + 1 Iron to P2.
    let (s, _) = step(&s, &[(0, vec![war(2)])]);
    assert!(s.at_war(PlayerId(0), PlayerId(2)));
    let peace = propose_trade(
        2,
        TreatyKind::Peace,
        0,
        0,
        vec![diplomacy::ResourceTerm {
            resource: SupplyKind::Iron,
            amount: 1,
        }],
    );
    let (s, _) = step(&s, &[(0, vec![peace])]);
    let id = proposal_id(&s);
    let (s, _) = step(&s, &[(2, vec![accept(id)])]);
    assert!(!s.at_war(PlayerId(0), PlayerId(2)));
    assert_eq!(iron(&s, 0), 0);
    assert_eq!(iron(&s, 2), 2);
}

fn grain(to: u8, food_per_turn: i32) -> Order {
    Order::ProposeTreaty {
        to: TeamId(to),
        kind: TreatyKind::Trade,
        gold: 0,
        gold_per_turn: 0,
        food_per_turn,
        resources: Vec::new(),
    }
}

#[test]
fn grain_offers_reserve_homegrown_food_and_refuse_overcommitment() {
    let s = game(3, true);
    let p = PlayerId(0);
    let view = diplomacy::view(&s, p);
    let cap = view
        .exportable_food
        .iter()
        .find(|x| x.0 == PlayerId(1))
        .unwrap()
        .1;
    assert!(cap > 0);
    assert!(errors(&s, 0, &[grain(1, cap)]).is_empty());
    assert!(!errors(&s, 0, &[grain(1, cap + 1)]).is_empty());
    assert!(!errors(&s, 0, &[grain(1, cap), grain(2, 1)]).is_empty());
    assert!(!errors(&s, 0, &[grain(1, i32::MIN)]).is_empty());
    let (s, _) = step(&s, &[(0, vec![grain(1, cap)])]);
    assert!(!errors(&s, 0, &[grain(2, 1)]).is_empty());
    let (s, _) = step(&s, &[(1, vec![accept(proposal_id(&s))])]);
    assert_eq!(s.diplomacy.as_ref().unwrap().food_deals.len(), 1);
    assert_eq!(
        diplomacy::view(&s, p).effective_food_transfers,
        vec![(PlayerId(1), -cap)]
    );
    assert_eq!(
        diplomacy::view(&s, PlayerId(1)).effective_food_transfers,
        vec![(p, cap)]
    );
}

#[test]
fn accepting_a_grain_request_binds_the_accepter_until_war_or_expiry() {
    let s = game(2, true);
    let (s, _) = step(&s, &[(0, vec![grain(1, -2)])]);
    let (s, _) = step(&s, &[(1, vec![accept(proposal_id(&s))])]);
    let contract = &s.diplomacy.as_ref().unwrap().food_deals[0];
    assert_eq!(
        (
            contract.from,
            contract.to,
            contract.food_per_turn,
            contract.turns_left
        ),
        (PlayerId(1), PlayerId(0), 2, diplomacy::FOOD_DEAL_TURNS)
    );
    let (war_state, _) = step(&s, &[(1, vec![war(0)])]);
    assert!(war_state.diplomacy.as_ref().unwrap().food_deals.is_empty());
    let mut s = s;
    for _ in 0..diplomacy::FOOD_DEAL_TURNS {
        s = step(&s, &[]).0;
    }
    assert!(s.diplomacy.as_ref().unwrap().food_deals.is_empty());
}

#[test]
fn blocked_roads_stop_new_commerce_but_allow_talks_and_responses() {
    let s = game(2, true);
    let (mut s, _) = step(&s, &[(0, vec![grain(1, 1)])]);
    let id = proposal_id(&s);
    for tile in &mut s.map.tiles {
        tile.road = 0;
    }
    assert!(!errors(&s, 1, &[accept(id)]).is_empty());
    let decline = Order::RespondToProposal {
        proposal: id,
        accept: false,
        explanation: None,
    };
    assert!(errors(&s, 1, std::slice::from_ref(&decline)).is_empty());
    let (s, _) = step(&s, &[(1, vec![decline])]);
    assert!(
        diplomacy::view(&s, PlayerId(0))
            .commercial_partners
            .is_empty()
    );
    assert!(!errors(&s, 1, &[grain(0, 1)]).is_empty());
    assert!(errors(&s, 1, &[propose(0, TreatyKind::OpenBorders, 0)]).is_empty());
    assert!(!errors(&s, 1, &[propose(0, TreatyKind::OpenBorders, 10)]).is_empty());
}

#[test]
fn war_with_a_transit_country_suspends_grain_until_the_route_reopens() {
    let game = game(3, true);
    // Empire 1 owns the road between 0 and 2. No trade or Open Borders with 1.
    let (s, _) = step(&game, &[(0, vec![grain(2, 1)])]);
    let (s, _) = step(&s, &[(2, vec![accept(proposal_id(&s))])]);
    let transfer = (PlayerId(0), PlayerId(2), 1);
    assert_eq!(food::effective_food_transfers(&s), vec![transfer]);
    let (mut blocked, _) = step(&s, &[(0, vec![war(1)])]);
    assert!(blocked.at_war(PlayerId(0), PlayerId(1)));
    assert!(food::effective_food_transfers(&blocked).is_empty());
    assert_eq!(
        blocked.diplomacy.as_ref().unwrap().food_deals[0].turns_left,
        diplomacy::FOOD_DEAL_TURNS - 1
    );
    // Neutralize just the intervening territory. Neither partner changed sides.
    for tile in &mut blocked.map.tiles {
        if tile.owner == Some(PlayerId(1)) {
            tile.owner = None;
        }
    }
    assert_eq!(food::effective_food_transfers(&blocked), vec![transfer]);
}

#[test]
fn separate_food_networks_can_promise_their_own_surplus() {
    let mut s = game(3, true);
    let seller = PlayerId(0);
    let settler = spawn_unit(&mut s, seller, UnitKind::Settler, h(15, 11));
    rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
    for tile in &mut s.map.tiles {
        tile.road = 0;
    }
    roads::connect(&mut s.map, h(0, 11), &[h(5, 11)]);
    roads::connect(&mut s.map, h(15, 11), &[h(10, 11)]);
    for (i, t) in s.map.tiles.iter().enumerate() {
        if t.is_road() {
            s.players[0].explored.set(i);
        }
    }
    let a = food::exportable(&s, seller, PlayerId(1));
    let b = food::exportable(&s, seller, PlayerId(2));
    assert!(a > 0 && b > 0);
    assert!(errors(&s, 0, &[grain(1, a), grain(2, b)]).is_empty());
    let (pending, _) = step(&s, &[(0, vec![grain(1, a)])]);
    assert!(errors(&pending, 0, &[grain(2, b)]).is_empty());
}

#[test]
fn transit_ally_joins_before_the_buyer_pays_for_trade() {
    // 0 trades with 2 via 1. Declaring war on 3 brings its ally 1 into the war.
    let (s, _) = deal(&game(4, true), 1, 3, TreatyKind::Alliance, 0);
    let (before, _) = step(&s, &[(0, vec![propose(2, TreatyKind::Trade, 40)])]);
    let accept_order = [accept(proposal_id(&before))];
    let declaration = [war(3)];
    let mut after = before.clone();
    let mut events = Vec::new();
    diplomacy::resolve_boundary(
        &before,
        &mut after,
        &[
            (PlayerId(0), declaration.as_slice()),
            (PlayerId(2), accept_order.as_slice()),
        ]
        .into_iter()
        .collect(),
        None,
        &mut events,
    );
    assert!(after.at_war(PlayerId(0), PlayerId(1)));
    assert_eq!(
        after.player(PlayerId(2)).gold,
        before.player(PlayerId(2)).gold
    );
    assert!(events.iter().any(
        |e| matches!(e,Event::ProposalInvalidated{reason,..} if reason==diplomacy::NO_TRADE_ROUTE)
    ));
}

#[test]
fn a_sale_cannot_supply_food_for_an_offer_accepted_on_that_boundary() {
    let (before, _) = step(&game(2, true), &[(0, vec![grain(1, 1)])]);
    let orders = [accept(proposal_id(&before))];
    let mut after = before.clone();
    let mut pre_sale = before.clone();
    for city in pre_sale
        .cities
        .values_mut()
        .filter(|c| c.owner == PlayerId(0))
    {
        city.population = 25;
    }
    assert_eq!(food::exportable(&pre_sale, PlayerId(0), PlayerId(1)), 0);
    let mut events = Vec::new();
    diplomacy::resolve_boundary(
        &before,
        &mut after,
        &[(PlayerId(1), orders.as_slice())].into_iter().collect(),
        Some(&pre_sale),
        &mut events,
    );
    assert!(after.diplomacy.unwrap().food_deals.is_empty());
    assert!(
        events
            .iter()
            .any(|e| matches!(e,Event::ProposalInvalidated{reason,..} if reason.contains("Food")))
    );
}

#[test]
fn accepting_an_alliance_can_close_an_earlier_trade_offer_before_payment() {
    // 1 attacks 3. A defensive Alliance with 3 puts 0 at war with its transit country 1.
    let (s, _) = step(&game(4, true), &[(1, vec![war(3)])]);
    let (before, _) = step(
        &s,
        &[
            (2, vec![propose(0, TreatyKind::Trade, 40)]),
            (3, vec![propose(0, TreatyKind::Alliance, 0)]),
        ],
    );
    let proposals = &before.diplomacy.as_ref().unwrap().proposals;
    assert_eq!(proposals[0].kind, TreatyKind::Trade);
    assert_eq!(proposals[1].kind, TreatyKind::Alliance);
    let answers = [accept(proposals[0].id), accept(proposals[1].id)];
    let mut after = before.clone();
    let mut events = Vec::new();
    diplomacy::resolve_boundary(
        &before,
        &mut after,
        &[(PlayerId(0), answers.as_slice())].into_iter().collect(),
        None,
        &mut events,
    );
    assert!(after.at_war(PlayerId(0), PlayerId(1)));
    assert_eq!(
        after.player(PlayerId(2)).gold,
        before.player(PlayerId(2)).gold
    );
    assert!(events.iter().any(
        |e| matches!(e,Event::ProposalInvalidated{reason,..} if reason==diplomacy::NO_TRADE_ROUTE)
    ));
}

#[test]
fn a_withdrawn_trade_cannot_move_an_earlier_acceptance_ahead_of_defensive_joins() {
    let (s, _) = deal(&game(4, true), 1, 3, TreatyKind::Alliance, 0);
    let (before, _) = step(
        &s,
        &[
            (
                2,
                vec![
                    propose(0, TreatyKind::Trade, 40),
                    propose(1, TreatyKind::Trade, 15),
                ],
            ),
            (3, vec![propose(2, TreatyKind::Trade, 10)]),
        ],
    );
    let offers = &before.diplomacy.as_ref().unwrap().proposals;
    assert_eq!(offers.len(), 3);
    let orders = [
        (PlayerId(0), vec![war(3), accept(offers[0].id)]),
        (PlayerId(1), vec![accept(offers[1].id)]),
        (
            PlayerId(2),
            vec![
                Order::WithdrawProposal {
                    proposal: offers[1].id,
                },
                accept(offers[2].id),
            ],
        ),
    ];
    let mut after = before.clone();
    let mut events = Vec::new();
    diplomacy::resolve_boundary(
        &before,
        &mut after,
        &orders.iter().map(|(p, o)| (*p, o.as_slice())).collect(),
        None,
        &mut events,
    );
    assert!(after.at_war(PlayerId(0), PlayerId(1)));
    assert_eq!(
        after.player(PlayerId(0)).gold,
        before.player(PlayerId(0)).gold
    );
    assert_eq!(
        after.player(PlayerId(2)).gold,
        before.player(PlayerId(2)).gold + 10
    );
    assert!(
        events.iter().any(
            |e| matches!(e,Event::ProposalInvalidated{proposal,..} if proposal.id==offers[0].id)
        )
    );
}

#[test]
fn economic_treaties_are_atomic_when_a_defender_closes_the_road() {
    for kind in [TreatyKind::Peace, TreatyKind::Alliance] {
        let (mut s, _) = deal(&game(4, true), 1, 3, TreatyKind::Alliance, 0);
        if kind == TreatyKind::Peace {
            s = step(&s, &[(0, vec![war(2)])]).0;
        }
        let (before, _) = step(&s, &[(2, vec![propose_gpt(0, kind, 35, 1)])]);
        let id = proposal_id(&before);
        let orders = [war(3), accept(id)];
        let mut after = before.clone();
        let mut events = Vec::new();
        diplomacy::resolve_boundary(
            &before,
            &mut after,
            &[(PlayerId(0), orders.as_slice())].into_iter().collect(),
            None,
            &mut events,
        );
        assert!(after.at_war(PlayerId(0), PlayerId(1)));
        assert_eq!(
            after.player(PlayerId(2)).gold,
            before.player(PlayerId(2)).gold
        );
        let d = after.diplomacy.as_ref().unwrap();
        assert_eq!(
            d.relation(TeamId(0), TeamId(2)),
            before
                .diplomacy
                .as_ref()
                .unwrap()
                .relation(TeamId(0), TeamId(2))
        );
        assert!(d.gpt_deals.is_empty());
        assert!(
            !events
                .iter()
                .any(|e| matches!(e,Event::ProposalAccepted{proposal,..} if proposal.id==id))
        );
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e,Event::ProposalInvalidated{proposal,..} if proposal.id==id))
                .count(),
            1
        );
    }
}

#[test]
fn a_later_alliance_cannot_leave_an_unfunded_peace_trade_or_its_truce() {
    // Two unrelated wars. 0 must defend 3 against 1 if their Alliance is signed,
    // but 1 is also the only transit country for 2's offer of Peace with Food.
    let (s, _) = step(&game(4, true), &[(1, vec![war(3)]), (0, vec![war(2)])]);
    let mut peace = grain(0, 1);
    if let Order::ProposeTreaty { kind, .. } = &mut peace {
        *kind = TreatyKind::Peace;
    }
    let (before, _) = step(
        &s,
        &[
            (2, vec![peace]),
            (3, vec![propose(0, TreatyKind::Alliance, 0)]),
        ],
    );
    let offers = &before.diplomacy.as_ref().unwrap().proposals;
    assert_eq!(offers.len(), 2);
    let answers = [accept(offers[0].id), accept(offers[1].id)];
    let mut after = before.clone();
    let mut events = Vec::new();
    diplomacy::resolve_boundary(
        &before,
        &mut after,
        &[(PlayerId(0), answers.as_slice())].into_iter().collect(),
        None,
        &mut events,
    );
    assert!(after.at_war(PlayerId(0), PlayerId(1)));
    assert!(after.at_war(PlayerId(0), PlayerId(2)));
    let d = after.diplomacy.unwrap();
    assert!(d.food_deals.is_empty());
    assert_eq!(
        d.relation(TeamId(0), TeamId(3)).unwrap().state,
        RelationState::Alliance
    );
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, Event::ProposalAccepted { .. }))
            .count(),
        1
    );
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::PeaceEstablished { .. }))
    );
}

#[test]
fn cancelling_a_contract_releases_its_food_and_gold_before_signing() {
    use diplomacy::{ActiveFoodDeal, ActiveGptDeal};
    let seller = PlayerId(0);
    let buyer = PlayerId(1);
    let previous = PlayerId(2);
    for kind in [TreatyKind::Alliance, TreatyKind::Trade] {
        let mut s = game(3, true);
        for p in &mut s.players {
            p.gold = 1000;
            p.techs.insert(TechId::IronWorking);
        }
        give(&mut s, seller.0, SupplyKind::Iron, 2);
        let offer = Order::ProposeTreaty {
            to: TeamId(1),
            kind,
            gold: 0,
            gold_per_turn: 1,
            food_per_turn: 1,
            resources: vec![diplomacy::ResourceTerm {
                resource: SupplyKind::Iron,
                amount: 1,
            }],
        };
        let (mut before, _) = step(&s, &[(0, vec![offer])]);
        // While this proposal was open a previous buyer took the remaining Food and Gold.
        let food = food::exportable(&before, seller, previous);
        let gold = diplomacy::available_gpt(&before, seller);
        assert!(food > 0 && gold > 0);
        let d = before.diplomacy.as_mut().unwrap();
        d.food_deals.push(ActiveFoodDeal {
            from: seller,
            to: previous,
            food_per_turn: food,
            turns_left: 20,
        });
        d.gpt_deals.push(ActiveGptDeal {
            from: seller,
            to: previous,
            gold_per_turn: gold,
            turns_left: 20,
        });
        let id = proposal_id(&before);
        let answers = [accept(id)];
        for cancelled in [false, true] {
            let mut after = before.clone();
            let declaration = [war(0)];
            let mut orders = std::collections::BTreeMap::from([(buyer, answers.as_slice())]);
            if cancelled {
                orders.insert(previous, declaration.as_slice());
            }
            let mut events = Vec::new();
            diplomacy::resolve_boundary(&before, &mut after, &orders, None, &mut events);
            let d = after.diplomacy.as_ref().unwrap();
            let recipient = if cancelled { buyer } else { previous };
            assert_eq!(
                d.food_deals.iter().map(|x| x.to).collect::<Vec<_>>(),
                [recipient]
            );
            // The Iron moves with the whole contract or not at all.
            assert_eq!(iron(&after, buyer.0), i32::from(cancelled));
            assert_eq!(iron(&after, seller.0), 2 - i32::from(cancelled));
            assert_eq!(
                d.gpt_deals.iter().map(|x| x.to).collect::<Vec<_>>(),
                [recipient]
            );
            assert_eq!(
                events
                    .iter()
                    .any(|e| matches!(e,Event::ProposalAccepted{proposal,..} if proposal.id==id)),
                cancelled
            );
        }
    }
}

#[test]
fn a_counter_offer_replaces_theirs_without_a_cooldown() {
    let (s, _) = step(
        &game(2, true),
        &[(1, vec![propose(0, TreatyKind::OpenBorders, 0)])],
    );
    let theirs = proposal_id(&s);
    // The maker of the open offer still can't make a second one; the receiver can counter it.
    let counter = propose(1, TreatyKind::OpenBorders, -40);
    assert_eq!(
        errors(&s, 1, &[propose(0, TreatyKind::Alliance, 0)]),
        ["You already have an open offer with them"]
    );
    assert!(errors(&s, 0, std::slice::from_ref(&counter)).is_empty());
    // A counter is this turn's one answer: it can't ride with an acceptance.
    assert_eq!(errors(&s, 0, &[accept(theirs), counter.clone()]).len(), 1);

    let (s, events) = step(&s, &[(0, vec![counter])]);
    let d = s.diplomacy.as_ref().unwrap();
    assert_eq!(d.proposals.len(), 1);
    assert_eq!((d.proposals[0].from, d.proposals[0].gold), (TeamId(0), -40));
    assert!(d.peace_cooldowns.is_empty());
    assert!(events.iter().any(|e| matches!(e,
        Event::ProposalInvalidated { proposal, reason, .. }
            if proposal.id == theirs && reason == legatum_core::diplomacy::COUNTERED)));
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::ProposalRejected { .. }))
    );
    // It is an ordinary offer from here: they accept it, and pay.
    let id = proposal_id(&s);
    let (moved, _) = gold_moved(&s, &[(1, vec![accept(id)])]);
    assert_eq!(moved, [40, -40]);
    let (s, _) = step(&s, &[(1, vec![accept(id)])]);
    assert!(borders_open(&s, 0, 1));
}

#[test]
fn a_counter_offer_that_fails_leaves_theirs_open() {
    let (s, _) = step(
        &game(2, true),
        &[(1, vec![propose(0, TreatyKind::OpenBorders, 0)])],
    );
    let theirs = proposal_id(&s);
    let (s, events) = step(&s, &[(0, vec![propose(1, TreatyKind::OpenBorders, 900)])]);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::OrderFailed { .. }))
    );
    assert_eq!(proposal_id(&s), theirs);
}

#[test]
fn a_counter_offer_to_a_withdrawn_offer_stands_and_war_ends_both() {
    let (s, _) = step(
        &game(2, true),
        &[(1, vec![propose(0, TreatyKind::OpenBorders, 0)])],
    );
    let theirs = proposal_id(&s);
    let counter = propose(1, TreatyKind::OpenBorders, -40);
    let withdraw = Order::WithdrawProposal { proposal: theirs };
    let (after, _) = step(&s, &[(0, vec![counter.clone()]), (1, vec![withdraw])]);
    let d = after.diplomacy.as_ref().unwrap();
    assert_eq!(d.proposals.len(), 1);
    assert_eq!(d.proposals[0].from, TeamId(0));
    let (after, _) = step(&s, &[(0, vec![counter]), (1, vec![war(0)])]);
    assert!(after.diplomacy.as_ref().unwrap().proposals.is_empty());
}

#[test]
fn a_counter_offer_is_weighed_without_the_offer_it_replaces() {
    use legatum_core::diplomacy::as_countered;
    let (s, _) = step(
        &game(2, true),
        &[(1, vec![propose(0, TreatyKind::OpenBorders, 0)])],
    );
    let open = |s: &GameState| s.diplomacy.as_ref().unwrap().proposals.len();
    assert_eq!(open(&as_countered(&s, TeamId(0), TeamId(1))), 0);
    assert_eq!(open(&as_countered(&s, TeamId(1), TeamId(0))), 1);
}
