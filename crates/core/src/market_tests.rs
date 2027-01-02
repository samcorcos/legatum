//! The world market (#4202): its price, what orders cost and bring, and who may trade.

use crate::diplomacy::{PeaceProposal, ProposalId, ResourceTerm, TreatyKind};
use crate::events::Event;
use crate::industry::SupplyKind::{self, *};
use crate::market::{
    self, BuyRule, DOUBLING, MAX_Q, MOST_A_TURN, buy_price, buy_total, sell_price, sell_total,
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

fn keep(kind: SupplyKind, keep: i32, price: i32) -> Order {
    Order::SetStandingBuy {
        kind,
        rule: Some(BuyRule { keep, price }),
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
        assert_eq!(buy_price(kind, 0), base * 115);
        assert_eq!(sell_price(kind, 0), base * 85);
        assert_eq!(buy_price(kind, DOUBLING), base * 230);
        assert_eq!(sell_price(kind, -2 * DOUBLING), base * 85 / 4);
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
    let player = s.player(P0);
    let units = UnitKind::ALL.map(|unit| ProductionItem::Unit { unit });
    let buildings = BuildingKind::ALL.map(|building| ProductionItem::Building { building });
    let costs = (units.into_iter().chain(buildings))
        .flat_map(|item| crate::industry::item_costs(rules, player.faction, &player.techs, item));
    assert_eq!(costs.map(|c| c.amount).max(), Some(MOST_A_TURN));
    assert_eq!(buy_total(Iron, 0, MOST_A_TURN), Some(242));
    assert_eq!(sell_total(Iron, 0, MOST_A_TURN), 162);
}

/// Up to four empires share what they earn and trade as they like. They can move Gold around, but
/// together they never end with more than they began with.
#[test]
fn empires_that_trade_together_never_gain_gold() {
    let mut rng = Rng::new(4_641);
    let most = i64::from(MOST_A_TURN);
    for game in 0..6_000 {
        let kind = SupplyKind::ALL[rng.range(0, 8) as usize];
        let start = rng.range(-2_000, 500);
        let empires = rng.range(1, 4);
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
            assert_eq!((forecast.sold, forecast.gold), (50, 162));
        }
        let (next, events) = play(&s, &[(P0, vec![order.clone()])]);
        let (amount, _, gold) = sold(&events, P0).unwrap();
        assert_eq!((amount, gold), (50, 162), "{iron} {order:?}");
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

/// It buys what is missing, and the view showed how much and for what.
#[test]
fn a_standing_purchase_keeps_its_amount() {
    let mut s = two();
    stock(&mut s, P0, &[(Coal, 30)]);
    let (next, events) = play(&s, &[(P0, vec![keep(Coal, 100, 10)])]);
    let paid = buy_total(Coal, 0, MOST_A_TURN).unwrap();
    assert_eq!(bought(&events, P0), Some((50, paid)));
    assert!(matches!(
        events
            .iter()
            .find(|e| matches!(e, Event::MarketBought { .. })),
        Some(Event::MarketBought { standing: true, .. })
    ));
    assert_eq!(held(next.player(P0), Coal), 80);
    assert_eq!(market::traded(&next, Coal), 50);
    let view = player_view(&next, P0);
    let row = view.market.iter().find(|m| m.kind == Coal).unwrap();
    assert_eq!(
        row.standing_buy,
        Some(BuyRule {
            keep: 100,
            price: 10
        })
    );
    let (after, events) = play(&next, &[]);
    let paid = buy_total(Coal, 50, 20).unwrap();
    assert_eq!(bought(&events, P0), Some((20, paid)));
    assert_eq!(held(after.player(P0), Coal), 100);
    let (_, events) = play(&after, &[]);
    assert_eq!(bought(&events, P0), None, "there is enough");
    let clear = Order::SetStandingBuy {
        kind: Coal,
        rule: None,
    };
    let (next, events) = play(&next, &[(P0, vec![clear])]);
    assert_eq!(bought(&events, P0), None);
    assert!(next.player(P0).buy_rules.is_empty());
}

/// The price limit is the average of what it buys, and a smaller purchase costs less each.
#[test]
fn a_standing_purchase_never_pays_more_than_its_price() {
    for q in -300..600 {
        for price in 1..12 {
            let (n, cost) = market::standing_purchase(Iron, q, 50, price, MAX_GOLD);
            assert!(cost <= price * n);
            let more = buy_total(Iron, q, n + 1).unwrap();
            assert!(n == 50 || more > price * (n + 1), "{q} {price} {n}");
        }
    }
    let s = two();
    let (next, events) = play(&s, &[(P0, vec![keep(Iron, 100, 4)])]);
    assert_eq!(bought(&events, P0), None, "Iron costs 4.6");
    // It waits for the price to fall.
    let mut cheap = next;
    cheap.market.insert(Iron, -200);
    let (_, events) = play(&cheap, &[]);
    assert_eq!(bought(&events, P0).unwrap().0, 50);
}

/// Orders come first, and it never spends the Gold this turn's losses need.
#[test]
fn a_standing_purchase_spends_only_spare_gold() {
    let mut s = two();
    let rule = || keep(Coal, 50, 20);
    s.player_mut(P0).gold = buy_total(Machines, 0, 10).unwrap() + 40;
    let (next, events) = play(&s, &[(P0, vec![buy(Machines, 10), rule()])]);
    assert_eq!(held(next.player(P0), Machines), 10);
    let coal = held(next.player(P0), Coal);
    assert!((1..50).contains(&coal), "{coal}");
    let spent: i32 = (events.iter())
        .filter_map(|e| match *e {
            Event::MarketBought {
                player: P0, gold, ..
            } => Some(gold),
            _ => None,
        })
        .sum();
    assert!(spent <= s.player(P0).gold);

    // An army it can only just pay for.
    for _ in 0..30 {
        crate::rules::test_support::unit(&mut s, 0, UnitKind::Spearman, hex(20, 18));
    }
    let loss = player_view(&s, P0).economy.gold_per_turn.total;
    assert!(loss < 0);
    s.player_mut(P0).gold = -loss;
    let (_, events) = play(&s, &[(P0, vec![rule()])]);
    assert_eq!(bought(&events, P0), None);
}

#[test]
fn a_trade_by_hand_pauses_the_standing_purchase() {
    let mut s = two();
    stock(&mut s, P0, &[(Iron, 20)]);
    s.player_mut(P0).buy_rules = [(Iron, BuyRule { keep: 60, price: 9 })].into();
    for (order, left) in [(buy(Iron, 5), 25), (sell(Iron, 5), 15)] {
        let (next, _) = play(&s, &[(P0, vec![order])]);
        assert_eq!(held(next.player(P0), Iron), left);
        let (next, _) = play(&next, &[]);
        assert_eq!(held(next.player(P0), Iron), 60.min(left + 50), "it resumes");
    }
}

/// Both rules on one material: it never sells what it would buy back.
#[test]
fn the_two_rules_never_trade_in_a_circle() {
    let mut s = two();
    stock(&mut s, P0, &[(Iron, 90)]);
    let (mut now, _) = play(&s, &[(P0, vec![above(Iron, 10), keep(Iron, 60, 9)])]);
    assert_eq!(held(now.player(P0), Iron), 60);
    for _ in 0..5 {
        let (next, events) = play(&now, &[]);
        assert_eq!((bought(&events, P0), sold(&events, P0)), (None, None));
        now = next;
    }
}

#[test]
fn bad_standing_purchases_are_refused() {
    let s = two();
    for (keep_, price) in [
        (0, 5),
        (-1, 5),
        (MAX_STORED + 1, 5),
        (50, 0),
        (50, MAX_GOLD + 1),
    ] {
        assert_eq!(refusals(&s, &[keep(Iron, keep_, price)]).len(), 1);
    }
    let mut early = s.clone();
    early.player_mut(P0).techs.clear();
    assert_eq!(refusals(&early, &[keep(Iron, 50, 5)]).len(), 1);
    // Clearing one is always allowed.
    let clear = Order::SetStandingBuy {
        kind: Iron,
        rule: None,
    };
    assert_eq!(refusals(&early, &[clear]), []);
}

/// Russia sold 20 Iron and Germany bought 50 last turn. Athens has met Russia only.
fn traded_between_strangers() -> GameState {
    let mut s = game(&[Faction::Athens, Faction::Russia, Faction::Germany]);
    // Keep Printing Press off so close test capitals do not auto-meet via passive map reach.
    for p in &mut s.players {
        p.techs.remove(&TechId::PrintingPress);
    }
    stock(&mut s, P1, &[(Iron, 50)]);
    s.diplomacy.as_mut().unwrap().contacts = Some([(TeamId(0), TeamId(1))].into());
    let (next, _) = play(
        &s,
        &[
            (P1, vec![sell(Iron, 20)]),
            (PlayerId(2), vec![buy(Iron, 50)]),
        ],
    );
    next
}

/// Someone who watches the whole game reads every name, and nothing in the game changes.
#[test]
fn a_watcher_of_the_whole_game_reads_every_traders_name() {
    let s = traded_between_strangers();
    let (hash, trades) = (s.hash(), s.market_trades.clone());
    for p in [P0, P1, PlayerId(2)] {
        let view = crate::view::observer_view_for(&s, p);
        assert!(view.observer);
        let told = &view.market[0].news[0];
        assert_eq!(told.trades, [(Some(P1), -20), (Some(PlayerId(2)), 50)]);
        // The prices are those the players read.
        let own = &player_view(&s, p).market[0].news[0];
        assert_eq!((own.from, own.to), (told.from, told.to));
    }
    assert_eq!((s.hash(), s.market_trades.clone()), (hash, trades));
}

/// A player's own view, also seen through by somebody else, still hides the empires that player has not met.
#[test]
fn a_players_own_news_still_hides_empires_it_has_not_met() {
    let s = traded_between_strangers();
    let own = |p| player_view(&s, p).market[0].news[0].trades.clone();
    assert_eq!(own(P0).len(), 2);
    assert!(own(P0).contains(&(Some(P1), -20)) && own(P0).contains(&(None, 50)));
    assert!(own(PlayerId(2)).contains(&(None, -20)));
    let eyes = crate::view::watched_view(&s, P0);
    assert_eq!(eyes.market[0].news[0].trades, own(P0));
}

/// Everyone reads who traded what, except the name of an empire they have not met.
#[test]
fn the_news_names_only_empires_you_have_met() {
    let mut s = game(&[Faction::Athens, Faction::Russia, Faction::Germany]);
    let p2 = PlayerId(2);
    stock(&mut s, P1, &[(Iron, 50)]);
    s.diplomacy.as_mut().unwrap().contacts = Some([(TeamId(0), TeamId(1))].into());
    let news = |s: &GameState, p| player_view(s, p).market[0].news.clone();
    assert!(news(&s, P0).is_empty());
    let first = s.turn;
    let (next, _) = play(&s, &[(P1, vec![sell(Iron, 20)]), (p2, vec![buy(Iron, 50)])]);
    let (next, _) = play(&next, &[(P0, vec![buy(Iron, 10)])]);
    let told = news(&next, P0);
    assert_eq!(told.len(), 2, "newest first");
    assert_eq!((told[0].turn, told[1].turn), (first + 1, first));
    assert_eq!(told[0].trades, [(Some(P0), 10)]);
    assert_eq!((told[0].from, told[1].to), (told[1].to, told[0].from));
    assert_eq!(
        (told[1].from, told[1].to),
        (buy_price(Iron, 0), buy_price(Iron, 30))
    );
    let mut trades = told[1].trades.clone();
    trades.sort();
    assert_eq!(trades, [(None, 50), (Some(P1), -20)]);
    assert!(news(&next, p2)[1].trades.contains(&(Some(p2), 50)));

    // Twenty turns later it is old news.
    let mut now = next;
    for _ in 0..market::NEWS_TURNS {
        now = play(&now, &[]).0;
    }
    assert!(news(&now, P0).is_empty() && !now.market.is_empty());
}

/// Gifts come first, and the reserve covers what the next turns cost: the rule never costs a soldier.
#[test]
fn a_standing_purchase_never_takes_gold_that_something_else_needs() {
    // 90 of 100 Gold go to a teammate.
    let mut s = two();
    s.player_mut(P1).team = TeamId(0);
    s.player_mut(P0).gold = 100;
    let gift = Order::GiveGold { to: P1, amount: 90 };
    let (_, events) = play(&s, &[(P0, vec![gift, keep(Iron, 50, 9)])]);
    let given = |e: &Event| matches!(e, Event::GoldGiven { amount: 90, .. });
    assert!(events.iter().any(given), "{events:?}");
    assert!(bought(&events, P0).is_none_or(|(_, paid)| paid <= 10));

    // Armies at the edge of what their empire can pay, with a soldier under way, or queued behind a
    // building or behind nothing. Switzerland also loses interest with the Gold it spends.
    use ProductionItem::Building;
    let soldier = ProductionItem::Unit {
        unit: UnitKind::Spearman,
    };
    let granary = Building {
        building: crate::types::BuildingKind::Granary,
    };
    let mut trades = 0;
    for faction in [Faction::Athens, Faction::Switzerland] {
        for (now, queue) in [
            (Some(soldier), vec![soldier]),
            (Some(granary), vec![soldier, soldier]),
            (None, vec![soldier, soldier]),
        ] {
            for army in 0..14 {
                for start in (0..150).step_by(7).chain([190, 205, 290, 305]) {
                    let mut s = game(&[faction, Faction::Russia]);
                    for x in 0..army {
                        crate::rules::test_support::unit(&mut s, 0, UnitKind::Spearman, hex(x, 18));
                    }
                    s.player_mut(P0).gold = start;
                    let c = s.cities.values_mut().find(|c| c.owner == P0).unwrap();
                    (c.producing, c.production_queue) = (now, queue.clone());
                    c.production_stored = 10_000;
                    let lost = |s: &GameState| {
                        let (next, events) = play(s, &[]);
                        let later = play(&next, &[]).1;
                        let lost = (events.iter().chain(&later))
                            .filter(|e| matches!(e, Event::UnitDisbanded { owner: P0, .. }))
                            .count();
                        (lost, bought(&events, P0).is_some())
                    };
                    let (control, _) = lost(&s);
                    let rule = BuyRule { keep: 50, price: 9 };
                    s.player_mut(P0).buy_rules = [(Iron, rule)].into();
                    let (with, traded) = lost(&s);
                    // The second turn's purchase is for the turn after it.
                    assert_eq!(with, control, "{faction:?} {army} soldiers, {start} Gold");
                    trades += i32::from(traded);
                }
            }
        }
    }
    assert!(trades > 500, "{trades}");
}

/// What the reserve holds: two turns of upkeep with two new units from each city, and of payments.
#[test]
fn the_reserve_is_two_turns_of_upkeep_and_payments() {
    let mut s = two();
    let cities = s.cities_of(P0).count() as i32;
    let units = crate::economy::upkeep_unit_count(&s, P0) as i32;
    let off = s.setup.rule_experiments.faction_rules_off;
    let bill = |units| crate::economy::army_upkeep(off, s.player(P0).faction, units);
    assert_eq!(market::upkeep_reserve(&s, P0), 2 * bill(units + 2 * cities));
    for x in 0..10 {
        crate::rules::test_support::unit(&mut s, 0, UnitKind::Spearman, hex(x, 18));
    }
    let army = market::upkeep_reserve(&s, P0);
    assert!(army > 0);
    let mut deal = |from, to| {
        let d = s.diplomacy.as_mut().unwrap();
        d.gpt_deals.push(crate::diplomacy::ActiveGptDeal {
            from,
            to,
            gold_per_turn: 7,
            turns_left: 5,
        });
        market::upkeep_reserve(&s, P0)
    };
    assert_eq!(deal(P0, P1), army + 14);
    assert_eq!(deal(P1, P0), army + 14, "income is not counted");

    // It spends down to the reserve, and not below.
    let reserve = army + 14;
    for spare in [-3, 0, 4, 5, 60] {
        s.player_mut(P0).gold = reserve + spare;
        let (_, events) = play(&s, &[(P0, vec![keep(Iron, 50, 9)])]);
        let paid = bought(&events, P0).map_or(0, |(_, paid)| paid);
        assert!(
            paid <= spare.max(0) && (paid > 0) == (spare >= 5),
            "{spare}: {paid}"
        );
    }
}

/// Gold promised in an open offer stays, as material does.
#[test]
fn a_standing_purchase_leaves_what_an_open_offer_promises() {
    let mut s = two();
    s.player_mut(P0).gold = 100;
    let mut offer = iron_offer(&s, P0, 0);
    offer.resources.clear();
    offer.gold = 95;
    s.diplomacy.as_mut().unwrap().proposals.push(offer);
    let (next, _) = play(&s, &[(P0, vec![keep(Iron, 50, 9)])]);
    assert!(gold(&next, P0) >= 95);
}

/// So does the price of leaving an Alliance early, and two turns of an offer's Gold a turn.
#[test]
fn a_standing_purchase_leaves_what_the_turns_diplomacy_costs() {
    use crate::diplomacy::{Agreement, RelationState, SecurityTreaty, TreatyKind};
    let price = TreatyKind::Alliance.breach_cost();
    let mut s = two();
    let (a, b) = (TeamId(0), TeamId(1));
    let turn = s.turn;
    s.diplomacy.as_mut().unwrap().meet(a, b);
    let d = s.diplomacy.as_mut().unwrap();
    let r = (d.relations.iter_mut()).find(|r| r.between(a, b)).unwrap();
    r.state = RelationState::Alliance;
    r.security = Some(SecurityTreaty {
        id: 1,
        started_turn: turn,
        protected_until: turn + 10,
        coalition_target: None,
    });
    let reserve = market::upkeep_reserve(&s, P0);
    s.player_mut(P0).gold = reserve + price + 20;
    let leave = Order::BreakTreaty {
        with: b,
        agreement: Agreement::Security,
    };
    assert_eq!(refusals(&s, std::slice::from_ref(&leave)), []);
    let (_, events) = play(&s, &[(P0, vec![leave, keep(Iron, 50, 9)])]);
    let left =
        |e: &Event| matches!(e, Event::TreatyPayment { player: P0, gold, .. } if *gold == price);
    assert!(events.iter().any(left), "{events:?}");
    let (_, paid) = bought(&events, P0).expect("20 Gold is spare");
    assert!(paid <= 20, "{paid}");

    let mut s = two();
    s.player_mut(P0).gold = market::upkeep_reserve(&s, P0) + 20;
    let mut offer = iron_offer(&s, P0, 0);
    offer.resources.clear();
    offer.gold_per_turn = 8;
    s.diplomacy.as_mut().unwrap().proposals.push(offer);
    let (_, events) = play(&s, &[(P0, vec![keep(Iron, 50, 9)])]);
    assert_eq!(
        bought(&events, P0),
        None,
        "4 Gold is less than one Iron costs"
    );
}

/// Switzerland's interest may be what pays for a deal it signs this turn, so the rule waits.
#[test]
fn a_standing_purchase_never_costs_switzerland_a_deal() {
    // With 99 Gold it earns its first interest this very turn.
    for (proposer, treasury) in [(P0, 199), (P1, 199), (P0, 99), (P1, 99)] {
        let mut signed = Vec::new();
        for rule in [false, true] {
            let mut s = game(&[Faction::Switzerland, Faction::Russia]);
            stock(&mut s, P1, &[(Coal, 30)]);
            s.player_mut(P0).gold = treasury;
            let mut offer = iron_offer(&s, proposer, if proposer == P0 { -20 } else { 20 });
            offer.resources[0].resource = Coal;
            s.diplomacy.as_mut().unwrap().meet(TeamId(0), TeamId(1));
            let cities: Vec<_> = s.cities.values().map(|c| c.pos).collect();
            crate::roads::connect(&mut s.map, cities[0], &cities[1..]);
            for i in 0..s.map.tiles.len() {
                for p in &mut s.players {
                    p.explored.set(i);
                }
            }
            // Armies leave just enough income for the deal.
            for x in 0..25 {
                if player_view(&s, P0).economy.gold_per_turn.total <= 5 {
                    break;
                }
                crate::rules::test_support::unit(&mut s, 0, UnitKind::Spearman, hex(x, 18));
            }
            let income = player_view(&s, P0).economy.gold_per_turn.total;
            assert!((1..=5).contains(&income), "{income}");
            offer.gold_per_turn = if proposer == P0 { income } else { -income };
            s.diplomacy.as_mut().unwrap().proposals.push(offer);
            if rule {
                s.player_mut(P0).buy_rules = [(Iron, BuyRule { keep: 50, price: 9 })].into();
            }
            let accept = Order::RespondToProposal {
                proposal: ProposalId(1),
                accept: true,
                explanation: None,
            };
            let mut free = s.clone();
            free.diplomacy.as_mut().unwrap().proposals.clear();
            assert_eq!(bought(&play(&free, &[]).1, P0).is_some(), rule);
            let accepter = if proposer == P0 { P1 } else { P0 };
            let (next, events) = play(&s, &[(accepter, vec![accept])]);
            assert_eq!(bought(&events, P0), None);
            signed.push(next.diplomacy.as_ref().unwrap().gpt_deals.len());
        }
        assert_eq!(signed, [1, 1], "{proposer:?} proposed");
    }
}

/// Stock promised away still takes up room, in the outlook too.
#[test]
fn a_standing_purchase_buys_no_more_than_fits() {
    let mut s = two();
    stock(&mut s, P0, &[(Iron, MAX_STORED)]);
    let offer = iron_offer(&s, P0, 10);
    s.diplomacy.as_mut().unwrap().proposals.push(offer);
    let rule = BuyRule {
        keep: MAX_STORED,
        price: 9,
    };
    s.player_mut(P0).buy_rules = [(Iron, rule)].into();
    let coming = player_view(&s, P0).stock_plan.unwrap().forecast()[&Iron]
        .coming
        .clone();
    assert_eq!(coming[0], 0);
    assert_eq!(bought(&play(&s, &[]).1, P0), None);
}

/// Trades are listed by what the reader knows, so their order never hints at who is unnamed.
#[test]
fn the_news_lists_unnamed_empires_in_no_telling_order() {
    let mut s = game(&[Faction::Athens, Faction::Russia, Faction::Germany]);
    // Keep Printing Press off so close test capitals do not auto-meet via passive map reach.
    for p in &mut s.players {
        p.techs.remove(&TechId::PrintingPress);
    }
    s.diplomacy.as_mut().unwrap().contacts = Some(Default::default());
    let news = |a, b| {
        let orders = [(P1, vec![buy(Iron, a)]), (PlayerId(2), vec![buy(Iron, b)])];
        player_view(&play(&s, &orders).0, P0).market[0].news.clone()
    };
    assert_eq!(news(10, 40), news(40, 10));
}

#[test]
fn a_save_with_impossible_trades_is_refused() {
    let (next, _) = play(&two(), &[(P0, vec![buy(Iron, 10)])]);
    let check = |change: fn(&mut Vec<market::Trade>)| {
        let mut s = next.clone();
        change(&mut s.market_trades);
        crate::validation::check_state(&s)
    };
    assert_eq!(check(|_| ()), Ok(()));
    let bad: [fn(&mut Vec<market::Trade>); 7] = [
        |t| t[0].player = PlayerId(33),
        |t| t[0].amount = 0,
        |t| t[0].amount = MOST_A_TURN + 1,
        |t| t[0].amount = i32::MIN,
        |t| t[0].turn += 1,
        |t| t.push(t[0]),
        |t| {
            let mut old = t[0];
            old.turn -= 1;
            t.push(old);
        },
    ];
    for (i, change) in bad.into_iter().enumerate() {
        assert!(check(change).is_err(), "{i}");
    }
    let mut old = next.clone();
    old.turn += market::NEWS_TURNS;
    assert!(crate::validation::check_state(&old).is_err());
}
