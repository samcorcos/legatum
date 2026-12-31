//! The world market (#4202): its price, how orders are cleared, and who may trade.

use crate::diplomacy::{PeaceProposal, ProposalId, ResourceTerm, TreatyKind};
use crate::events::{BuyShort, Event, SellShort};
use crate::industry::SupplyKind::{self, *};
use crate::market::{self, DOUBLING, MAX_Q, buy_price, buy_total, sell_price, sell_total};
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

fn buy(kind: SupplyKind, amount: i32, max_gold: i32) -> Order {
    Order::MarketBuy {
        kind,
        amount,
        max_gold,
    }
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

/// (filled, Gold, why it was short) of `p`'s purchase.
fn bought(events: &[Event], p: PlayerId) -> (i32, i32, Option<BuyShort>) {
    let found = events.iter().find_map(|e| match *e {
        Event::MarketBought {
            player,
            filled,
            gold,
            short,
            ..
        } if player == p => Some((filled, gold, short)),
        _ => None,
    });
    found.expect("a purchase")
}

/// (filled, sold by the rule, Gold, why it was short) of `p`'s sale.
fn sold(events: &[Event], p: PlayerId) -> Option<(i32, i32, i32, Option<SellShort>)> {
    events.iter().find_map(|e| match *e {
        Event::MarketSold {
            player,
            filled,
            standing,
            gold,
            short,
            ..
        } if player == p => Some((filled, standing, gold, short)),
        _ => None,
    })
}

fn gold(s: &GameState, p: PlayerId) -> i32 {
    s.player(p).gold
}

#[test]
fn the_price_doubles_every_60_units_and_starts_at_its_base() {
    // The example in the approved design.
    assert_eq!(buy_total(Machines, 0, 100), Some(3_615));
    for kind in SupplyKind::ALL {
        let base = i64::from(market::base_price(kind));
        assert_eq!(buy_price(kind, 0), base * 120);
        assert_eq!(sell_price(kind, 0), base * 80);
        assert_eq!(buy_price(kind, DOUBLING), base * 240);
        assert_eq!(sell_price(kind, -DOUBLING), base * 40);
        for q in -300..300 {
            assert!(buy_price(kind, q) <= buy_price(kind, q + 1));
            assert!(sell_price(kind, q) < buy_price(kind, q));
        }
    }
    // The stored curve really is 2^(r / 60): steps of r add up. Checked to 1 part in 10^12.
    let at = |r: i64| i128::from(sell_price(Iron, 20 * DOUBLING + r));
    for r in 0..DOUBLING {
        let whole = at(0) * at(DOUBLING);
        let halves = at(r) * at(DOUBLING - r);
        assert!((whole - halves).abs() * 100_000_000 < whole, "{r}");
    }
}

#[test]
fn no_split_of_purchases_and_sales_makes_gold() {
    let mut rng = Rng::new(4_202);
    for _ in 0..3_000 {
        let kind = SupplyKind::ALL[rng.range(0, 8) as usize];
        let start = rng.range(-2_000, 500);
        let (mut q, mut stock, mut balance) = (start, 0, 0_i64);
        for _ in 0..rng.range(1, 30) {
            let n = rng.range(1, 150) as i32;
            if rng.chance(50)
                && let Some(cost) = buy_total(kind, q, n)
            {
                balance -= i64::from(cost);
                (q, stock) = (q + i64::from(n), stock + n);
            } else if stock > 0 {
                let n = rng.range(1, i64::from(stock)) as i32;
                balance += i64::from(sell_total(kind, q, n));
                (q, stock) = (q - i64::from(n), stock - n);
            }
        }
        balance += i64::from(sell_total(kind, q, stock));
        assert!(balance <= 0, "{kind:?} from {start} made {balance}");
    }
}

/// The same through real turns: empires that trade only with each other never gain together.
#[test]
fn trading_empires_together_never_gain_gold() {
    let seats = [Faction::Athens, Faction::Russia, Faction::Germany];
    let mut rng = Rng::new(77);
    for _ in 0..12 {
        let mut s = game(&seats);
        let mut spent = 0_i64;
        let mut trade = |s: &GameState, orders: &[(PlayerId, Vec<Order>)]| {
            let (next, events) = play(s, orders);
            for e in &events {
                match e {
                    Event::MarketBought { gold, .. } => spent += i64::from(*gold),
                    Event::MarketSold { gold, .. } => spent -= i64::from(*gold),
                    _ => {}
                }
            }
            next
        };
        for _ in 0..8 {
            let mut orders = Vec::new();
            for p in s.players.iter().map(|p| p.id) {
                let have = market::can_sell(&s, p, Oil);
                let order = if rng.chance(50) || have == 0 {
                    buy(Oil, rng.range(1, 90) as i32, rng.range(1, 3_000) as i32)
                } else {
                    sell(Oil, rng.range(1, i64::from(have)) as i32)
                };
                orders.push((p, vec![order]));
            }
            s = trade(&s, &orders);
        }
        let all = |s: &GameState| -> Vec<(PlayerId, Vec<Order>)> {
            let have = |p| market::can_sell(s, p, Oil);
            let holders = s.players.iter().filter(|p| have(p.id) > 0);
            holders
                .map(|p| (p.id, vec![sell(Oil, have(p.id))]))
                .collect()
        };
        s = trade(&s, &all(&s));
        assert_eq!(market::traded(&s, Oil), 0, "everything was sold back");
        assert!(spent >= 0, "made {}", -spent);
    }
}

#[test]
fn goods_arrive_next_turn_and_sales_pay_at_once() {
    let mut s = two();
    stock(&mut s, P1, &[(Iron, 50)]);
    let (idle, _) = play(&s, &[]);
    let (next, events) = play(&s, &[(P0, vec![buy(Machines, 100, 4_500)])]);
    assert_eq!(bought(&events, P0), (100, 3_615, None));
    assert_eq!(held(next.player(P0), Machines), 100);
    assert_eq!(gold(&next, P0), gold(&idle, P0) - 3_615);
    assert_eq!(market::traded(&next, Machines), 100);

    let (next, events) = play(&s, &[(P1, vec![sell(Iron, 50)])]);
    let paid = sell_total(Iron, 0, 50);
    assert_eq!(sold(&events, P1), Some((50, 0, paid, None)));
    assert_eq!(gold(&next, P1), gold(&idle, P1) + paid);
    assert_eq!(held(next.player(P1), Iron), 0);
    assert_eq!(market::traded(&next, Iron), -50);
}

#[test]
fn orders_settle_on_their_net_amount_in_any_order() {
    let mut s = game(&[Faction::Athens, Faction::Russia, Faction::Germany]);
    stock(&mut s, P1, &[(Iron, 40), (Coal, 30)]);
    let mine = vec![buy(Iron, 40, 1_000), buy(Coal, 30, 1_000), buy(Oil, 5, 90)];
    let mut turned = mine.clone();
    turned.reverse();
    let theirs = vec![sell(Iron, 40), sell(Coal, 30)];
    let (a, events) = play(&s, &[(P0, mine), (P1, theirs.clone())]);
    let (b, _) = play(&s, &[(P1, theirs), (P0, turned)]);
    assert_eq!(a.hash(), b.hash());
    assert_eq!(market::traded(&a, Iron), 0);
    assert!(
        !a.market.contains_key(&Iron),
        "a price at rest is not saved"
    );
    // 40 × 4 at 120%, and at 80%.
    assert_eq!(bought(&events, P0), (40, 192, None));
    assert_eq!(sold(&events, P1), Some((40, 0, 128, None)));
}

#[test]
fn a_purchase_stops_at_the_largest_amount_its_limit_pays_for() {
    let mut s = two();
    for limit in [1, 4, 5, 57, 300, 1_999] {
        let (_, events) = play(&s, &[(P0, vec![buy(Iron, 400, limit)])]);
        let (filled, paid, short) = bought(&events, P0);
        assert!(paid <= limit);
        assert!(buy_total(Iron, 0, filled + 1).unwrap() > limit, "{limit}");
        assert_eq!(short, Some(BuyShort::Limit));
    }
    // Any purchase costs at least 1 Gold, however cheap the material.
    s.market = [(Iron, -3_000)].into();
    let (_, events) = play(&s, &[(P0, vec![buy(Iron, 100, 1)])]);
    assert_eq!(bought(&events, P0), (100, 1, None));
}

#[test]
fn a_short_supply_is_shared_and_names_only_rivals_the_reader_has_met() {
    let mut s = game(&[Faction::Athens, Faction::Russia, Faction::Germany]);
    let p2 = PlayerId(2);
    let d = s.diplomacy.as_mut().unwrap();
    d.contacts = Some([(TeamId(0), TeamId(1))].into());
    let orders: Vec<_> = [P0, P1, p2]
        .map(|p| (p, vec![buy(Machines, 100, 2_000)]))
        .into();
    let (next, events) = play(&s, &orders);
    let filled = [P0, P1, p2].map(|p| bought(&events, p).0);
    let (least, most) = (filled.iter().min().unwrap(), filled.iter().max().unwrap());
    assert!(most - least <= 1, "{filled:?}");
    assert_eq!(
        market::traded(&next, Machines),
        i64::from(filled.iter().sum::<i32>())
    );
    let alone = bought(&play(&s, &orders[..1]).1, P0).0;
    assert!(alone > *most, "others' buying cut it");
    let (before, after) = (player_view(&s, P0), player_view(&next, P0));
    let seen = crate::event_visibility::visible_events(&events, &before, &after);
    let mine: Vec<_> = seen
        .iter()
        .filter_map(|e| match e.as_event() {
            Some(Event::MarketBought {
                player,
                rivals,
                unmet_rivals,
                ..
            }) => Some((*player, rivals.clone(), *unmet_rivals)),
            _ => None,
        })
        .collect();
    assert_eq!(mine, [(P0, vec![P1], true)]);
}

#[test]
fn leftover_units_are_drawn_by_seed_not_by_seat() {
    let mut winners = std::collections::BTreeSet::new();
    for seed in 0..40 {
        let mut s = two();
        s.dice_seed = Some(seed);
        for p in [P0, P1] {
            stock(&mut s, p, &[(Iron, 30)]);
        }
        // 39 units fit at 1 Gold each: one empire sells 20 and the other 19.
        s.market = [(Iron, -61)].into();
        let orders = [P0, P1].map(|p| (p, vec![above(Iron, 0)]));
        let (_, events) = play(&s, &orders);
        let [a, b] = [P0, P1].map(|p| sold(&events, p).unwrap().0);
        assert_eq!((a + b, (a - b).abs()), (39, 1));
        winners.insert(a.cmp(&b));
        assert_eq!(events, play(&s, &orders).1);
    }
    assert_eq!(winners.len(), 2, "each empire wins the draw for some seeds");
}

#[test]
fn a_standing_sale_keeps_its_amount_and_never_sells_under_a_gold() {
    let mut s = two();
    stock(&mut s, P0, &[(Iron, 60)]);
    let (next, events) = play(&s, &[(P0, vec![above(Iron, 45)])]);
    assert_eq!(
        sold(&events, P0),
        Some((15, 15, sell_total(Iron, 0, 15), None))
    );
    assert_eq!(next.player(P0).sell_above, [(Iron, 45)].into());
    let view = player_view(&s, P0);
    assert!(view.market.iter().all(|m| m.standing.is_none()));

    // It stops where the next unit would pay under 1 Gold; by hand there is no such limit.
    stock(&mut s, P0, &[(Iron, 5_000)]);
    let (next, events) = play(&s, &[(P0, vec![above(Iron, 0)])]);
    let (filled, standing, paid, short) = sold(&events, P0).unwrap();
    assert_eq!((filled, short), (standing, Some(SellShort::Price)));
    assert!(paid >= filled);
    let q = market::traded(&next, Iron);
    assert!(sell_price(Iron, q) >= 100 && sell_price(Iron, q - 1) < 100);
    // The view forecasts it, and says when nothing more would sell.
    let mut ruled = s.clone();
    ruled.player_mut(P0).sell_above = [(Iron, 0)].into();
    let row = |s: &GameState| player_view(s, P0).market[0].standing.unwrap();
    assert_eq!((row(&ruled).sold, row(&ruled).gold), (filled, paid));
    let (after, events) = play(&next, &[]);
    assert_eq!(sold(&events, P0), None);
    assert_eq!(after.market, next.market);
    assert_eq!(row(&next).sold, 0);
    assert!(row(&next).offered > 0);

    let (_, events) = play(&s, &[(P0, vec![sell(Iron, 5_000)])]);
    assert_eq!(sold(&events, P0).unwrap().0, 5_000);
}

#[test]
fn a_purchase_pauses_only_that_materials_standing_sale() {
    let mut s = two();
    stock(&mut s, P0, &[(Iron, 60), (Coal, 60)]);
    s.player_mut(P0).sell_above = [(Iron, 10), (Coal, 10)].into();
    let (next, _) = play(&s, &[(P0, vec![buy(Iron, 5, 100)])]);
    assert_eq!(held(next.player(P0), Iron), 65);
    assert_eq!(held(next.player(P0), Coal), 10);
    let (after, _) = play(&next, &[]);
    assert_eq!(held(after.player(P0), Iron), 10, "it resumes");
    let clear = Order::SetSellAbove {
        kind: Iron,
        above: None,
    };
    let (next, _) = play(&s, &[(P0, vec![clear])]);
    assert_eq!(held(next.player(P0), Iron), 60);
}

#[test]
fn what_the_works_leave_and_what_the_market_leaves_are_separate() {
    let mut s = two();
    stock(&mut s, P0, &[(Iron, 60)]);
    let keep = Order::SetReserve {
        kind: Iron,
        keep: 30,
    };
    let (next, _) = play(&s, &[(P0, vec![keep, above(Iron, 50)])]);
    assert_eq!(next.player(P0).reserve, [(Iron, 30)].into());
    assert_eq!(next.player(P0).sell_above, [(Iron, 50)].into());
    assert_eq!(held(next.player(P0), Iron), 50);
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
    // An order that asks for more anyway (stock lost since) sells what is free and says why.
    let (_, events) = play(&s, &[(P0, vec![sell(Iron, 25), above(Iron, 0)])]);
    let (filled, _, _, short) = sold(&events, P0).unwrap();
    assert_eq!((filled, short), (18, Some(SellShort::Stock)));
    // A Forge in progress sets 10 Iron aside.
    let p = s.cities_of(P0).next().unwrap().id;
    s.diplomacy.as_mut().unwrap().proposals.clear();
    s.cities.get_mut(&p).unwrap().producing = Some(ProductionItem::Building {
        building: BuildingKind::Forge,
    });
    assert_eq!(market::can_sell(&s, P0, Iron), 20);
}

#[test]
fn spending_elsewhere_cuts_a_purchase_short_instead_of_cancelling_it() {
    let mut s = two();
    s.player_mut(P0).gold = 100;
    let gift = Order::GiveGold { to: P1, amount: 40 };
    s.setup.deals = true;
    s.diplomacy.as_mut().unwrap().meet(TeamId(0), TeamId(1));
    // The limit was all 100 Gold. The gift, ordered before or after, leaves it less.
    let purchase = buy(Iron, 15, 100);
    let (_, events) = play(&s, &[(P0, vec![purchase.clone()])]);
    assert_eq!(bought(&events, P0).2, None, "alone, it is filled");
    for orders in [[purchase.clone(), gift.clone()], [gift, purchase]] {
        assert_eq!(refusals(&s, &orders), []);
        let (next, events) = play(&s, &[(P0, orders.into())]);
        let (filled, paid, short) = bought(&events, P0);
        assert!(filled > 0 && filled < 15, "{filled}");
        assert!(paid < 100 && gold(&next, P0) >= 0);
        assert_eq!(short, Some(BuyShort::Treasury));
    }
}

/// Two purchases that together cost more than the treasury holds: the first material in
/// `SupplyKind` order is paid for first.
#[test]
fn purchases_are_paid_for_in_material_order() {
    let mut s = two();
    s.player_mut(P0).gold = 100;
    let orders = vec![buy(Coal, 30, 5_000), buy(Iron, 10, 5_000)];
    assert_eq!(refusals(&s, &orders), []);
    let (next, _) = play(&s, &[(P0, orders)]);
    assert_eq!(held(next.player(P0), Iron), 10);
    assert!((1..30).contains(&held(next.player(P0), Coal)));
    assert!(gold(&next, P0) >= 0);
}

#[test]
fn only_empires_with_the_technology_and_gold_may_trade() {
    let mut s = game(&[Faction::Athens, Faction::Inca]);
    let trades = |kind| [buy(kind, 1, 50), sell(kind, 1), above(kind, 5)];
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
    let order = buy(Oil, 5, 1_000);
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
        buy(Iron, 0, 10),
        buy(Iron, -5, 10),
        buy(Iron, 5, 0),
        buy(Iron, MAX_STORED, 10),
        buy(Iron, i32::MAX, 10),
        sell(Iron, 0),
        sell(Iron, i32::MIN),
        sell(Iron, 21),
        above(Iron, -1),
        above(Iron, i32::MAX),
    ] {
        assert_eq!(refused(std::slice::from_ref(&bad)), [0], "{bad:?}");
        let (next, _) = play(&s, &[(P0, vec![bad])]);
        check_state(&next).unwrap();
    }
    assert_eq!(
        refused(&[sell(Iron, 5), sell(Coal, 5), buy(Iron, 5, 50)]),
        [2]
    );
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
        // The giver also orders all 30 sold: the deal still gets its 12.
        let mut orders = BTreeMap::from([(P0, vec![]), (P1, vec![accept.clone()])]);
        orders.get_mut(&giver).unwrap().push(sell(Iron, 30));
        let (next, events) = resolve_turn(&s, &orders);
        assert_eq!(held(next.player(taker), Iron), 12);
        assert_eq!(held(next.player(giver), Iron), 0);
        let (filled, _, _, short) = sold(&events, giver).unwrap();
        assert_eq!((filled, short), (18, Some(SellShort::Stock)));
    }
}

#[test]
fn extreme_prices_and_amounts_never_overflow() {
    for kind in SupplyKind::ALL {
        for q in [market::MIN_Q, -1 << 40, -7_801, -7_800, -1, 0, 1_799, MAX_Q] {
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
        let buys = vec![buy(Oil, MAX_STORED, MAX_GOLD)];
        for theirs in [vec![], vec![sell(Oil, MAX_STORED)], vec![above(Oil, 0)]] {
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
    let orders = [(P0, vec![sell(Iron, 20), above(Iron, 50), buy(Oil, 7, 200)])];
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

/// Seven units for two buyers of four: whoever loses the draw could have paid for the last one.
#[test]
fn a_buyer_who_loses_the_draw_is_not_told_that_its_limit_was_too_low() {
    let mut losers = std::collections::BTreeSet::new();
    for turn in 1..=40 {
        let mut s = two();
        s.turn = turn;
        let orders = [(P0, vec![buy(Iron, 4, 100)]), (P1, vec![buy(Iron, 4, 20)])];
        let (_, events) = play(&s, &orders);
        let (mine, theirs) = (bought(&events, P0), bought(&events, P1));
        assert_eq!(mine.0 + theirs.0, 7);
        let (loser, short) = if mine.0 < theirs.0 {
            (P0, mine.2)
        } else {
            (P1, theirs.2)
        };
        assert_eq!(short, Some(BuyShort::Shared), "turn {turn}");
        losers.insert(loser);
    }
    assert_eq!(losers.len(), 2, "both ways of the draw");
}

/// The average price of what a lone buyer got may pay for one unit more, which would then raise it.
#[test]
fn a_lone_buyer_is_never_told_that_others_took_the_last_ones() {
    let s = two();
    for limit in 1..=200 {
        let (_, events) = play(&s, &[(P0, vec![buy(Iron, 40, limit)])]);
        let (filled, _, short) = bought(&events, P0);
        assert_eq!(short, (filled < 40).then_some(BuyShort::Limit), "{limit}");
    }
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
    let kinds = crate::industry::upgrade_supply_needs(rules, JetFighter, StealthFighter);
    let &kind = kinds.first().expect("a material");
    stock(&mut s, P0, &[(kind, crate::stockpile::COST + 4)]);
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
