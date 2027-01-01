//! The world market (#4202): its price, what orders cost and bring, and who may trade.

use crate::diplomacy::{PeaceProposal, ProposalId, ResourceTerm, TreatyKind};
use crate::events::Event;
use crate::industry::SupplyKind::{self, *};
use crate::market::{
    self, DOUBLING, MAX_Q, MOST_A_TURN, buy_price, buy_total, sell_price, sell_total,
};
use crate::orders::Order;
use crate::rng::Rng;
use crate::rules::test_support::{city, hex, stock, war_game};
use crate::state::GameState;
use crate::stockpile::held;
use crate::types::*;
use crate::validation::{MAX_GOLD, MAX_STORED, check_state};
use crate::{player_view, resolve_turn, validate_orders};
use std::collections::BTreeMap;

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);

/// Empires at Peace, each with a city, every technology, 5,000 Gold and nothing in stock.
fn game(factions: &[Faction]) -> GameState {
    let seats: Vec<_> = factions.iter().zip(0..).map(|(f, t)| (*f, t)).collect();
    let mut s = war_game(7, 30, 24, &seats);
    s.setup.industry = true;
    s.setup = crate::industry::apply(&s.setup);
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        r.state = crate::diplomacy::RelationState::Peace;
    }
    for i in 0..factions.len() as u8 {
        let at = hex(4 + 8 * i32::from(i % 3), 4 + 10 * i32::from(i / 3));
        city(&mut s, i, at, 3);
        let p = s.player_mut(PlayerId(i));
        p.techs.extend(TechId::ALL);
        p.gold = 5_000;
    }
    s
}

fn two() -> GameState {
    game(&[Faction::Athens, Faction::Russia])
}

fn buy(kind: SupplyKind, amount: i32) -> Order {
    Order::MarketBuy { kind, amount }
}

fn sell(kind: SupplyKind, amount: i32) -> Order {
    Order::MarketSell { kind, amount }
}

fn above(kind: SupplyKind, above: i32) -> Order {
    Order::SetSellAbove {
        kind,
        above: Some(above),
    }
}

fn play(s: &GameState, orders: &[(PlayerId, Vec<Order>)]) -> (GameState, Vec<Event>) {
    resolve_turn(s, &orders.iter().cloned().collect())
}

fn refusals(s: &GameState, orders: &[Order]) -> Vec<(usize, String)> {
    let errors = validate_orders(s, P0, orders);
    errors.into_iter().map(|e| (e.index, e.message)).collect()
}

/// `from`'s open Trade offer to the other of the first two empires: it gives `amount` Iron, or asks
/// for it when negative.
fn iron_offer(s: &GameState, from: PlayerId, amount: i32) -> PeaceProposal {
    let to = TeamId(1 - from.0);
    let d = s.diplomacy.as_ref().unwrap();
    PeaceProposal {
        id: ProposalId(1),
        kind: TreatyKind::Trade,
        settlement: None,
        explanation: None,
        from: TeamId(from.0),
        to,
        proposer: from,
        created_turn: s.turn,
        respond_by: s.turn + 5,
        relation_version: d.relation(TeamId(from.0), to).unwrap().version,
        gold: 0,
        gold_per_turn: 0,
        food_per_turn: 0,
        resources: vec![ResourceTerm {
            resource: Iron,
            amount,
        }],
        consents: vec![TeamId(from.0)],
        needs: Vec::new(),
        required_teams: Vec::new(),
    }
}

/// (amount, Gold) of `p`'s purchase.
fn bought(events: &[Event], p: PlayerId) -> Option<(i32, i32)> {
    events.iter().find_map(|e| match *e {
        Event::MarketBought {
            player,
            amount,
            gold,
            ..
        } if player == p => Some((amount, gold)),
        _ => None,
    })
}

/// (amount, sold by the rule, Gold) of `p`'s sale.
fn sold(events: &[Event], p: PlayerId) -> Option<(i32, i32, i32)> {
    events.iter().find_map(|e| match *e {
        Event::MarketSold {
            player,
            amount,
            standing,
            gold,
            ..
        } if player == p => Some((amount, standing, gold)),
        _ => None,
    })
}

fn gold(s: &GameState, p: PlayerId) -> i32 {
    s.player(p).gold
}

#[test]
fn the_price_doubles_every_doubling_and_starts_at_its_base() {
    for kind in SupplyKind::ALL {
        let base = i64::from(market::base_price(kind));
        assert_eq!(buy_price(kind, 0), base * 150);
        assert_eq!(sell_price(kind, 0), base * 75);
        assert_eq!(buy_price(kind, DOUBLING), base * 300);
        assert_eq!(sell_price(kind, -2 * DOUBLING), base * 75 / 4);
        for q in -1_000..1_000 {
            assert!(buy_price(kind, q) <= buy_price(kind, q + 1));
            assert!(sell_price(kind, q) < buy_price(kind, q));
        }
    }
    // The stored curve really is 2^(r / 360): steps of r add up. Checked to 1 part in 10^8.
    let at = |r: i64| i128::from(sell_price(Iron, 20 * DOUBLING + r));
    for r in 0..DOUBLING {
        let whole = at(0) * at(DOUBLING);
        let halves = at(r) * at(DOUBLING - r);
        assert!((whole - halves).abs() * 100_000_000 < whole, "{r}");
    }
}

/// The largest single cost can be bought in one turn, and for 50 of it the price hardly moves.
#[test]
fn a_turns_limit_covers_the_largest_cost() {
    let s = two();
    let rules = s.setup.rule_experiments;
    let techs = &s.player(P0).techs;
    let units = UnitKind::ALL.map(|unit| ProductionItem::Unit { unit });
    let buildings = BuildingKind::ALL.map(|building| ProductionItem::Building { building });
    let costs = (units.into_iter().chain(buildings))
        .flat_map(|item| crate::industry::item_costs(rules, techs, item));
    assert_eq!(costs.map(|c| c.amount).max(), Some(MOST_A_TURN));
    assert_eq!(buy_total(Iron, 0, MOST_A_TURN), Some(315));
    assert_eq!(sell_total(Iron, 0, MOST_A_TURN), 143);
}

/// Up to eight empires, the most a game holds, share what they earn and trade as they like. They
/// can move Gold around, but together they never end with more than they began with.
#[test]
fn empires_that_trade_together_never_gain_gold() {
    let mut rng = Rng::new(4_641);
    let most = i64::from(MOST_A_TURN);
    for game in 0..6_000 {
        let kind = SupplyKind::ALL[rng.range(0, 8) as usize];
        let start = rng.range(-2_000, 500);
        let empires = rng.range(1, 8);
        // Some buy everything first and sell it all at the top; others mix.
        let plan = rng.range(0, 2);
        let turns = rng.range(1, 24);
        let (mut q, mut stock, mut balance) = (start, 0_i64, 0_i64);
        let mut turn = 0;
        while turn < turns || stock > 0 {
            let (mut arriving, mut left) = (0, 0);
            for _ in 0..empires {
                let n = if plan == 2 { rng.range(1, most) } else { most };
                let buys = match plan {
                    0 => turn < turns / 2,
                    _ => turn < turns && rng.chance(50),
                };
                if buys && let Some(cost) = buy_total(kind, q, n as i32) {
                    balance -= i64::from(cost);
                    arriving += n;
                } else {
                    // What was bought this turn is not there to sell yet.
                    let n = n.min(stock);
                    balance += i64::from(sell_total(kind, q, n as i32));
                    stock -= n;
                    left += n;
                }
            }
            q += arriving - left;
            stock += arriving;
            turn += 1;
        }
        assert!(
            balance <= 0,
            "game {game}: {kind:?} from {start} made {balance}"
        );
    }
}

#[test]
fn a_purchase_is_paid_at_once_and_arrives_at_the_end_of_the_turn() {
    let mut s = two();
    let (idle, _) = play(&s, &[]);
    let (next, events) = play(&s, &[(P0, vec![buy(Machines, 50)])]);
    let cost = buy_total(Machines, 0, 50).unwrap();
    assert_eq!(bought(&events, P0), Some((50, cost)));
    assert_eq!(held(next.player(P0), Machines), 50);
    assert!(next.player(P0).arriving.is_empty());
    assert_eq!(gold(&next, P0), gold(&idle, P0) - cost);
    assert_eq!(market::traded(&next, Machines), 50);
    // It is not there for this turn's builds.
    let id = s.cities_of(P0).next().unwrap().id;
    let c = s.cities.get_mut(&id).unwrap();
    crate::economy::install_building(c, BuildingKind::Workshop);
    let forge = Order::SetProduction {
        city: id,
        item: ProductionItem::Building {
            building: BuildingKind::Forge,
        },
    };
    let orders = [buy(Iron, 50), forge.clone()];
    assert_eq!(refusals(&s, &orders).first().map(|e| e.0), Some(1));
    stock(&mut s, P0, &[(Coal, 20)]);
    let (next, _) = play(&s, &[(P0, vec![buy(Iron, 50)])]);
    assert_eq!(refusals(&next, &[forge]), []);
}

#[test]
fn a_sale_brings_exactly_what_was_shown_whatever_others_trade() {
    let mut s = game(&[Faction::Athens, Faction::Russia, Faction::Germany]);
    let p2 = PlayerId(2);
    stock(&mut s, P1, &[(Iron, 50)]);
    stock(&mut s, p2, &[(Iron, 50)]);
    let paid = sell_total(Iron, 0, 50);
    let (idle, _) = play(&s, &[]);
    let others = [
        vec![],
        vec![(p2, vec![sell(Iron, 50)])],
        vec![(P0, vec![buy(Iron, 50)]), (p2, vec![buy(Iron, 20)])],
    ];
    for others in others {
        let mut orders = others.clone();
        orders.push((P1, vec![sell(Iron, 50)]));
        let (next, events) = play(&s, &orders);
        assert_eq!(sold(&events, P1), Some((50, 0, paid)));
        assert_eq!(gold(&next, P1), gold(&idle, P1) + paid);
        assert_eq!(held(next.player(P1), Iron), 0);
        let net: i64 = (orders.iter())
            .map(|(_, list)| match list[0] {
                Order::MarketBuy { amount, .. } => i64::from(amount),
                Order::MarketSell { amount, .. } => -i64::from(amount),
                _ => 0,
            })
            .sum();
        assert_eq!(market::traded(&next, Iron), net);
        assert_eq!(next.market.contains_key(&Iron), net != 0, "0 is not saved");
        // The order of the empires changes nothing.
        orders.reverse();
        assert_eq!(play(&s, &orders).0.hash(), next.hash());
    }
}

#[test]
fn a_standing_sale_keeps_its_amount_and_shares_the_turns_limit() {
    let mut s = two();
    stock(&mut s, P0, &[(Iron, 60)]);
    let (next, events) = play(&s, &[(P0, vec![above(Iron, 45)])]);
    let paid = sell_total(Iron, 0, 15);
    assert_eq!(sold(&events, P0), Some((15, 15, paid)));
    assert_eq!(next.player(P0).sell_above, [(Iron, 45)].into());
    let view = player_view(&s, P0);
    assert!(view.market.iter().all(|m| m.standing.is_none()));

    // Fifty a turn, with what is sold by hand.
    stock(&mut s, P0, &[(Iron, 500)]);
    let whole = sell_total(Iron, 0, 50);
    for (orders, standing) in [
        (vec![above(Iron, 0)], 50),
        (vec![above(Iron, 0), sell(Iron, 20)], 30),
        (vec![above(Iron, 0), sell(Iron, 50)], 0),
    ] {
        let (_, events) = play(&s, &[(P0, orders)]);
        assert_eq!(sold(&events, P0), Some((50, standing, whole)));
    }
}

/// By hand there is no such limit.
#[test]
fn a_standing_sale_never_sells_under_a_gold() {
    let mut s = two();
    stock(&mut s, P0, &[(Iron, 5_000)]);
    s.player_mut(P0).sell_above = [(Iron, 0)].into();
    let row = |s: &GameState| player_view(s, P0).market[0].standing.unwrap();
    let mut last = 50;
    for turn in 0.. {
        assert!(turn < 40, "it never stops");
        let shown = row(&s);
        let (next, events) = play(&s, &[]);
        let Some((amount, standing, paid)) = sold(&events, P0) else {
            assert_eq!((shown.sold, next.market == s.market), (0, true));
            assert!(shown.offered > 0);
            break;
        };
        assert_eq!((amount, paid), (shown.sold, shown.gold));
        assert_eq!(amount, standing);
        assert!(paid >= amount && amount <= last);
        last = amount;
        s = next;
    }
    let q = market::traded(&s, Iron);
    assert!(sell_price(Iron, q) >= 100 && sell_price(Iron, q - 1) < 100);
    let (_, events) = play(&s, &[(P0, vec![sell(Iron, 50)])]);
    assert_eq!(sold(&events, P0).unwrap().0, 50);
}

#[test]
fn a_purchase_pauses_only_that_materials_standing_sale() {
    let mut s = two();
    stock(&mut s, P0, &[(Iron, 40), (Coal, 40)]);
    s.player_mut(P0).sell_above = [(Iron, 10), (Coal, 10)].into();
    let (next, _) = play(&s, &[(P0, vec![buy(Iron, 5)])]);
    assert_eq!(held(next.player(P0), Iron), 45);
    assert_eq!(held(next.player(P0), Coal), 10);
    let (after, _) = play(&next, &[]);
    assert_eq!(held(after.player(P0), Iron), 10, "it resumes");
    let clear = Order::SetSellAbove {
        kind: Iron,
        above: None,
    };
    let (next, _) = play(&s, &[(P0, vec![clear])]);
    assert_eq!(held(next.player(P0), Iron), 40);
}

#[test]
fn a_sale_leaves_what_builds_and_open_offers_need() {
    let mut s = two();
    stock(&mut s, P0, &[(Iron, 30)]);
    let offer = iron_offer(&s, P0, 12);
    s.diplomacy.as_mut().unwrap().proposals.push(offer);
    assert_eq!(market::can_sell(&s, P0, Iron), 18);
    assert!(refusals(&s, &[sell(Iron, 18)]).is_empty());
    assert_eq!(
        refusals(&s, &[sell(Iron, 19)]),
        [(0, "You have 18 Iron free to sell.".into())]
    );
    // Too much is refused whole, never sold in part.
    let (_, events) = play(&s, &[(P0, vec![sell(Iron, 25)])]);
    assert_eq!(sold(&events, P0), None);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::OrderFailed { player: P0, .. }))
    );
    // A Forge in progress sets 40 Iron aside.
    stock(&mut s, P0, &[(Iron, 70)]);
    let p = s.cities_of(P0).next().unwrap().id;
    s.diplomacy.as_mut().unwrap().proposals.clear();
    s.cities.get_mut(&p).unwrap().producing = Some(ProductionItem::Building {
        building: BuildingKind::Forge,
    });
    assert_eq!(market::can_sell(&s, P0, Iron), 30);
}

/// A Forge that is next in the queue would set 40 Iron aside the moment the Granary is done. What
/// was sold is gone by then, by hand or by the rule: the sale brings what was shown, and the Forge
/// waits when too little is left.
#[test]
fn a_sale_comes_before_a_build_that_starts_later_in_the_turn() {
    let forge = ProductionItem::Building {
        building: BuildingKind::Forge,
    };
    for (iron, order, starts) in [
        (50, sell(Iron, 50), false),
        (70, sell(Iron, 50), false),
        (100, sell(Iron, 50), true),
        (50, above(Iron, 0), false),
        (100, above(Iron, 50), true),
    ] {
        let mut s = two();
        stock(&mut s, P0, &[(Iron, iron), (Coal, 20)]);
        let id = s.cities_of(P0).next().unwrap().id;
        let c = s.cities.get_mut(&id).unwrap();
        crate::economy::install_building(c, BuildingKind::Workshop);
        c.producing = Some(ProductionItem::Building {
            building: BuildingKind::Granary,
        });
        c.production_stored = 1_000;
        c.production_queue = vec![forge];
        assert_eq!(refusals(&s, std::slice::from_ref(&order)), []);
        let mut shown = s.clone();
        if let Order::SetSellAbove { above, .. } = order {
            shown.player_mut(P0).sell_above = [(Iron, above.unwrap())].into();
            let forecast = player_view(&shown, P0).market[0].standing.unwrap();
            assert_eq!((forecast.sold, forecast.gold), (50, 143));
        }
        let (next, events) = play(&s, &[(P0, vec![order.clone()])]);
        let (amount, _, gold) = sold(&events, P0).unwrap();
        assert_eq!((amount, gold), (50, 143), "{iron} {order:?}");
        assert_eq!(held(next.player(P0), Iron), iron - 50);
        let c = &next.cities[&id];
        assert!(c.buildings.contains(&BuildingKind::Granary));
        assert_eq!(c.producing == Some(forge), starts, "{iron} {order:?}");
        if !starts {
            assert_eq!(c.production_queue, vec![forge], "it waits in the queue");
        }
    }
}

/// Purchases take the Gold the orders before them leave, and no order is filled in part.
#[test]
fn a_purchase_the_treasury_cannot_cover_is_refused() {
    let mut s = two();
    let (iron, coal) = (
        buy_total(Iron, 0, 10).unwrap(),
        buy_total(Coal, 0, 10).unwrap(),
    );
    s.player_mut(P0).gold = iron + coal - 1;
    let pair = [buy(Coal, 10), buy(Iron, 10)];
    for order in &pair {
        assert_eq!(refusals(&s, std::slice::from_ref(order)), []);
    }
    let have = iron - 1;
    let told = format!("10 Iron costs {iron} Gold: you have {have}.");
    assert_eq!(refusals(&s, &pair), [(1, told)]);
    let (next, events) = play(&s, &[(P0, pair.into())]);
    assert_eq!(bought(&events, P0), Some((10, coal)));
    assert_eq!(held(next.player(P0), Iron), 0);
    s.player_mut(P0).gold += 1;
    assert_eq!(refusals(&s, &[buy(Coal, 10), buy(Iron, 10)]), []);
}

#[test]
fn only_empires_with_the_technology_and_gold_may_trade() {
    let mut s = game(&[Faction::Athens, Faction::Inca]);
    let trades = |kind| [buy(kind, 1), sell(kind, 1), above(kind, 5)];
    s.player_mut(P0).techs = Default::default();
    stock(&mut s, P0, &[(Oil, 5), (Machines, 5)]);
    for (kind, what) in [
        (Oil, "You need Combustion to trade Oil."),
        (Machines, "to trade Machines."),
        (Munitions, "You need Gunpowder to trade Munitions."),
    ] {
        for order in trades(kind) {
            let errors = refusals(&s, std::slice::from_ref(&order));
            assert!(errors[0].1.ends_with(what), "{errors:?}");
            let (next, events) = play(&s, &[(P0, vec![order])]);
            assert_eq!(next.market, BTreeMap::new());
            assert!(next.player(P0).sell_above.is_empty());
            assert!(
                events
                    .iter()
                    .any(|e| matches!(e, Event::OrderFailed { .. }))
            );
        }
    }
    for order in trades(Iron) {
        let errors = validate_orders(&s, P1, &[order]);
        assert_eq!(errors[0].message, crate::data::INCA_NO_GOLD_REASON);
    }
    let rows = player_view(&s, P1).market.clone();
    assert!(rows.iter().all(|m| m.blocked.is_some()));
    // Goods don't exist without Industry.
    s.setup.industry = false;
    s.setup.rule_experiments.industry = false;
    s.player_mut(P0).techs.extend(TechId::ALL);
    assert_eq!(refusals(&s, &trades(Steel)).len(), 3);
    assert_eq!(player_view(&s, P0).market.len(), 5);
}

#[test]
fn a_technology_researched_this_turn_opens_its_material_next_turn() {
    let mut s = two();
    let combustion = crate::stockpile::needs(&s, P0, Oil).unwrap();
    s.player_mut(P0).techs.remove(&combustion);
    let cost = crate::economy::tech_cost(&s, P0, combustion).total;
    let p = s.player_mut(P0);
    p.researching = Some(combustion);
    p.research_queue = vec![combustion];
    p.science_stored = cost;
    let order = buy(Oil, 5);
    assert_eq!(refusals(&s, std::slice::from_ref(&order)).len(), 1);
    let (next, events) = play(&s, &[(P0, vec![order.clone()])]);
    assert!(next.player(P0).techs.contains(&combustion));
    assert_eq!(held(next.player(P0), Oil), 0);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::OrderFailed { player: P0, .. }))
    );
    assert!(refusals(&next, &[order]).is_empty());
}

#[test]
fn bad_amounts_and_a_second_order_for_a_material_are_refused() {
    let mut s = two();
    stock(&mut s, P0, &[(Iron, 20), (Coal, 20)]);
    let refused = |orders: &[Order]| -> Vec<usize> {
        refusals(&s, orders).into_iter().map(|(i, _)| i).collect()
    };
    for bad in [
        buy(Iron, 0),
        buy(Iron, -5),
        buy(Iron, MOST_A_TURN + 1),
        buy(Iron, i32::MAX),
        sell(Iron, 0),
        sell(Iron, i32::MIN),
        sell(Iron, 21),
        sell(Iron, MOST_A_TURN + 1),
        above(Iron, -1),
        above(Iron, i32::MAX),
    ] {
        assert_eq!(refused(std::slice::from_ref(&bad)), [0], "{bad:?}");
        let (next, _) = play(&s, &[(P0, vec![bad])]);
        check_state(&next).unwrap();
    }
    // The purchase is made first, wherever it is listed.
    assert_eq!(refused(&[sell(Iron, 5), sell(Coal, 5), buy(Iron, 5)]), [0]);
    assert_eq!(refused(&[buy(Iron, 5), buy(Iron, 5)]), [1]);
    assert_eq!(refused(&[sell(Iron, 5), sell(Iron, 5)]), [1]);
}

#[test]
fn a_signed_deal_is_honoured_first_and_does_not_move_the_price() {
    // P1 accepts: P0 gives 12 Iron it offered, or P1 gives 12 that P0 asked for.
    for (amount, giver, taker) in [(12, P0, P1), (-12, P1, P0)] {
        let mut s = two();
        s.setup.deals = true;
        stock(&mut s, giver, &[(Iron, 30)]);
        let offer = iron_offer(&s, P0, amount);
        s.diplomacy.as_mut().unwrap().proposals.push(offer);
        s.diplomacy.as_mut().unwrap().meet(TeamId(0), TeamId(1));
        // A deal needs a trade road, and one both empires know.
        let cities: Vec<_> = s.cities.values().map(|c| c.pos).collect();
        crate::roads::connect(&mut s.map, cities[0], &cities[1..]);
        for i in 0..s.map.tiles.len() {
            for p in &mut s.players {
                p.explored.set(i);
            }
        }
        let accept = Order::RespondToProposal {
            proposal: ProposalId(1),
            accept: true,
            explanation: None,
        };
        let refused = |n| validate_orders(&s, P1, &[accept.clone(), sell(Iron, n)]).len();
        if giver == P1 {
            assert_eq!((refused(18), refused(19)), (0, 1));
        }
        let (next, _) = play(&s, &[(P1, vec![accept.clone()])]);
        assert_eq!(held(next.player(taker), Iron), 12);
        assert!(next.market.is_empty(), "a deal does not move the price");
        // The giver sells the other 18 as well: the deal still gets its 12.
        let mut orders = BTreeMap::from([(P0, vec![]), (P1, vec![accept.clone()])]);
        orders.get_mut(&giver).unwrap().push(sell(Iron, 18));
        let (next, events) = resolve_turn(&s, &orders);
        assert_eq!(held(next.player(taker), Iron), 12);
        assert_eq!(held(next.player(giver), Iron), 0);
        assert_eq!(sold(&events, giver).unwrap().0, 18);
    }
}

#[test]
fn extreme_prices_and_amounts_never_overflow() {
    for kind in SupplyKind::ALL {
        for q in [
            market::MIN_Q,
            -1 << 40,
            -40 * DOUBLING - 1,
            -40 * DOUBLING,
            -1,
            0,
            MAX_Q - 1,
            MAX_Q,
        ] {
            assert!(buy_price(kind, q) >= sell_price(kind, q));
            for amount in [0, 1, MAX_STORED, i32::MAX] {
                let paid = sell_total(kind, q, amount);
                assert!((0..=MAX_GOLD).contains(&paid));
                if let Some(cost) = buy_total(kind, q, amount) {
                    assert!((0..=MAX_GOLD).contains(&cost));
                    assert!(cost >= i32::from(amount > 0));
                }
            }
        }
        assert_eq!(buy_total(kind, MAX_Q, 1), None);
    }
    for q in [-1_000_000_000, MAX_Q] {
        let mut s = two();
        s.market = [(Oil, q)].into();
        for p in [P0, P1] {
            s.player_mut(p).gold = MAX_GOLD;
        }
        stock(&mut s, P1, &[(Oil, MAX_STORED)]);
        check_state(&s).unwrap();
        let buys = vec![buy(Oil, MOST_A_TURN)];
        for theirs in [vec![], vec![sell(Oil, MOST_A_TURN)], vec![above(Oil, 0)]] {
            let (next, _) = play(&s, &[(P0, buys.clone()), (P1, theirs)]);
            check_state(&next).unwrap();
        }
    }
    let mut s = two();
    for bad in [0, MAX_Q + 1, market::MIN_Q - 1] {
        s.market = [(Oil, bad)].into();
        assert!(check_state(&s).is_err(), "{bad}");
    }
}

#[test]
fn the_market_survives_a_save_and_is_absent_until_used() {
    let mut s = two();
    let json = serde_json::to_string(&s).unwrap();
    assert!(!json.contains("\"market\"") && !json.contains("sell_above"));
    stock(&mut s, P0, &[(Iron, 80)]);
    let orders = [(P0, vec![sell(Iron, 20), above(Iron, 50), buy(Oil, 7)])];
    let (next, _) = play(&s, &orders);
    assert_eq!(next.market.len(), 2);
    let json = serde_json::to_string(&next).unwrap();
    let loaded: GameState = serde_json::from_str(&json).unwrap();
    assert_eq!(loaded, next);
    assert_eq!(
        play(&loaded, &orders).0.hash(),
        play(&next, &orders).0.hash()
    );
}

/// An aircraft upgrade spends its materials before the market sells any.
#[test]
fn an_aircraft_upgrade_and_a_sale_never_share_material() {
    use UnitKind::{JetFighter, StealthFighter};
    let mut s = two();
    s.setup.rule_experiments.industry = false;
    s.player_mut(P0).gold = 100_000;
    let city = *s.cities.iter().find(|(_, c)| c.owner == P0).unwrap().0;
    let plane = UnitId(9_001);
    s.aircraft.push(crate::state::Aircraft {
        id: plane,
        kind: JetFighter,
        city,
        hp: 100,
        xp: 0,
        promotions: Vec::new(),
        name: None,
        record: Default::default(),
    });
    let rules = s.setup.rule_experiments;
    let costs = crate::industry::upgrade_costs(rules, JetFighter, StealthFighter);
    let &crate::industry::Cost { kind, amount } = costs.first().expect("a material");
    stock(&mut s, P0, &[(kind, amount + 4)]);
    let upgrade = Order::UpgradeAircraft {
        plane,
        to: Some(StealthFighter),
    };
    assert_eq!(refusals(&s, &[upgrade.clone(), sell(kind, 4)]), []);
    for (orders, at) in [
        ([upgrade.clone(), sell(kind, 5)], 1),
        ([sell(kind, 5), upgrade.clone()], 0),
    ] {
        let told = refusals(&s, &orders);
        assert_eq!(
            told.iter().map(|e| e.0).collect::<Vec<_>>(),
            [at],
            "{told:?}"
        );
    }
}
