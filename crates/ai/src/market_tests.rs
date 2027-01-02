//! The AI at the world market (`market.rs`) and the bounds the market puts on its direct deals.
use crate::fixture::peaceful_deals_game;
use crate::market::{MOST, Trades};
use crate::scripted::Planner;
use crate::search::{SearchBrain, SearchConfig};
use crate::{Brain, Knobs, ScriptedBrain};
use legatum_core::diplomacy::{PeaceProposal, ProposalId, RelationState, ResourceTerm, TreatyKind};
use legatum_core::industry::SMALL_COST;
use legatum_core::market::{DOUBLING, MOST_A_TURN, buy_total, sell_total};
use legatum_core::{
    AiDifficulty, BuildingKind, Event, Faction, GameState, Order, PlayerId, PlayerView,
    ProductionItem, Resource, SupplyKind, TeamId, TechId, Terrain, UnitKind, data, player_view,
    rules, validate_orders,
};

const ME: PlayerId = PlayerId(0);
const IRON: SupplyKind = SupplyKind::Iron;

fn planner<'a>(v: &'a PlayerView, trades: &Trades) -> Planner<'a> {
    let mut p = Planner::new(v, Knobs::new(55, 40, 45, 80, 35), Faction::Athens, 1);
    p.campaigns.trades = trades.clone();
    p
}

/// This turn's market orders for `s`, beside `orders`.
fn market(s: &GameState, trades: &Trades, orders: &[Order]) -> Vec<Order> {
    let v = player_view(s, ME);
    let p = planner(&v, trades);
    let out = crate::market::plan(&v, orders, trades, p.purse(), p.supply_demand.arms);
    let all: Vec<Order> = orders.iter().chain(&out).cloned().collect();
    assert!(validate_orders(s, ME, &all).is_empty(), "{all:?}");
    out
}

fn hold(s: &mut GameState, kind: SupplyKind, amount: i32) {
    s.player_mut(ME).stock.insert(kind, amount);
}

/// An empire at Peace with a city ready for a Forge and `iron` Iron.
fn wants_iron(iron: i32, gold: i32) -> GameState {
    let mut s = peaceful_deals_game(2);
    let city = s.cities.values_mut().find(|c| c.owner == ME).unwrap();
    city.population = 5;
    city.buildings.insert(BuildingKind::Workshop);
    s.players[0].gold = gold;
    hold(&mut s, IRON, iron);
    s
}

/// The brain a live game gives every AI level: the Normal AI inside its search.
fn live_brain(s: &GameState) -> SearchBrain {
    SearchBrain::new(
        ScriptedBrain::with_difficulty(s.players[0].faction, 1, ME, AiDifficulty::Normal),
        SearchConfig::default(),
    )
}

fn purchase(orders: &[Order]) -> Option<(SupplyKind, i32)> {
    orders.iter().find_map(|o| match *o {
        Order::MarketBuy { kind, amount } => Some((kind, amount)),
        _ => None,
    })
}

fn sale(orders: &[Order]) -> Option<(SupplyKind, i32)> {
    orders.iter().find_map(|o| match *o {
        Order::MarketSell { kind, amount } => Some((kind, amount)),
        _ => None,
    })
}

#[test]
fn it_buys_what_a_use_lacks_for_what_the_use_is_worth() {
    let s = wants_iron(3, 500);
    let (kind, amount) = purchase(&market(&s, &Trades::default(), &[])).unwrap();
    assert_eq!((kind, (3 + amount) % SMALL_COST), (IRON, 0), "whole uses");
    assert!(buy_total(IRON, 0, amount).unwrap() < 500);
    // Many times the price: not worth it.
    let mut dear = s.clone();
    dear.market.insert(IRON, 5 * DOUBLING);
    assert_eq!(purchase(&market(&dear, &Trades::default(), &[])), None);
    // A rich empire pays it.
    dear.players[0].gold = 20_000;
    assert!(purchase(&market(&dear, &Trades::default(), &[])).is_some());
}

#[test]
fn it_never_spends_gold_that_other_orders_need() {
    let s = wants_iron(0, 500);
    let gift = Order::GiveGold {
        to: PlayerId(1),
        amount: 490,
    };
    assert!(purchase(&market(&s, &Trades::default(), &[])).is_some());
    assert_eq!(purchase(&market(&s, &Trades::default(), &[gift])), None);
}

#[test]
fn it_sells_stock_without_a_use_at_a_fair_price_and_keeps_the_rest() {
    let mut s = wants_iron(400, 500);
    assert_eq!(
        sale(&market(&s, &Trades::default(), &[])),
        Some((IRON, MOST))
    );
    // Others have dumped so much that waiting is better.
    s.market.insert(IRON, -2 * DOUBLING);
    assert_eq!(sale(&market(&s, &Trades::default(), &[])), None);
    // Stock it has a use for goes only at a high price.
    let mut s = wants_iron(30, 500);
    assert_eq!(sale(&market(&s, &Trades::default(), &[])), None);
    s.market.insert(IRON, 7 * DOUBLING);
    let (_, amount) = sale(&market(&s, &Trades::default(), &[])).unwrap();
    assert!(amount <= 30);
}

#[test]
fn it_does_not_sell_what_it_bought_until_it_has_used_it() {
    let mut s = wants_iron(200, 500);
    let v = player_view(&s, ME);
    let mut trades = Trades::default();
    let buy = Order::MarketBuy {
        kind: IRON,
        amount: 20,
    };
    trades.record(&v, &[buy]);
    hold(&mut s, IRON, 220);
    trades.observe(&player_view(&s, ME));
    assert_eq!(trades.imports(IRON), 20);
    let v = player_view(&s, ME);
    assert_eq!(
        planner(&v, &trades).available_resource(SupplyKind::Iron),
        200
    );
    // A turn without trades or uses changes nothing. A build uses 10.
    trades.record(&v, &[]);
    trades.observe(&v);
    assert_eq!(trades.imports(IRON), 20);
    hold(&mut s, IRON, 210);
    trades.observe(&player_view(&s, ME));
    assert_eq!(trades.imports(IRON), 10);
    // A sale of its own stock is no use.
    let v = player_view(&s, ME);
    let sell = Order::MarketSell {
        kind: IRON,
        amount: 30,
    };
    trades.record(&v, &[sell]);
    hold(&mut s, IRON, 180);
    trades.observe(&player_view(&s, ME));
    assert_eq!((trades.imports(IRON), trades.exports(IRON)), (10, 30));
    // Used up, nothing is left to remember of the purchase, and no sale is made of the rest.
    hold(&mut s, IRON, 15);
    trades.observe(&player_view(&s, ME));
    assert_eq!(trades.imports(IRON), 0);
}

/// An Iron deposit beside its city that pays every turn.
fn iron_deposit(s: &mut GameState) -> usize {
    let city = s.cities_of(ME).next().unwrap();
    let (id, at) = (city.id, city.pos.neighbors()[0]);
    let i = s.map.index(at).unwrap();
    let t = &mut s.map.tiles[i];
    t.terrain = Terrain::Hills;
    t.resource = Some(Resource::Iron);
    (t.owner, t.city, t.improved) = (Some(ME), Some(id), true);
    i
}

fn iron_income(s: &GameState) -> i32 {
    let v = player_view(s, ME);
    v.stockpiles
        .iter()
        .find(|r| r.kind == IRON)
        .unwrap()
        .income
        .total
}

/// Land lost before it pays leaves the stock as it was. That is no use of what it bought.
#[test]
fn production_that_stops_is_not_a_use_of_its_imports() {
    let mut s = wants_iron(0, 500);
    let deposit = iron_deposit(&mut s);
    let income = iron_income(&s);
    assert!(income > 0);
    let mut trades = Trades::default();
    let buy = Order::MarketBuy {
        kind: IRON,
        amount: 10,
    };
    trades.record(&player_view(&s, ME), std::slice::from_ref(&buy));
    s = rules::resolve_turn(&s, &[(ME, vec![buy])].into_iter().collect()).0;
    let v = player_view(&s, ME);
    trades.observe(&v);
    assert_eq!(s.player(ME).stock[&IRON], 10 + income);
    assert_eq!(trades.imports(IRON), 10);
    trades.record(&v, &[]);
    s.map.tiles[deposit].owner = None;
    s = rules::resolve_turn(&s, &Default::default()).0;
    trades.observe(&player_view(&s, ME));
    assert_eq!(s.player(ME).stock[&IRON], 10 + income, "nothing came in");
    assert_eq!(trades.imports(IRON), 10);
}

/// Works stop when an input runs out, and their owner can't see that they did. Uses still count.
#[test]
fn goods_it_bought_are_kept_until_the_stock_falls() {
    let steel = |held: i32, made: i32| {
        let mut v = player_view(&wants_iron(0, 500), ME);
        let row = crate::fixture::stockpile(SupplyKind::Steel, held, made);
        v.stockpiles = vec![row].into();
        v
    };
    let mut trades = Trades::default();
    let buy = Order::MarketBuy {
        kind: SupplyKind::Steel,
        amount: 20,
    };
    trades.record(&steel(0, 3), &[buy]);
    trades.observe(&steel(20, 3));
    assert_eq!(trades.imports(SupplyKind::Steel), 20);
    // The Forge made nothing.
    trades.record(&steel(20, 3), &[]);
    trades.observe(&steel(20, 3));
    assert_eq!(trades.imports(SupplyKind::Steel), 20);
    // It makes 3 a turn, and a build takes 10 every third turn.
    let mut held = 20;
    for turn in 1..=12 {
        trades.record(&steel(held, 3), &[]);
        held += 3 - if turn % 3 == 0 { 10 } else { 0 };
        trades.observe(&steel(held, 3));
    }
    assert_eq!(trades.imports(SupplyKind::Steel), 0);
}

/// Several turns through the real settlement, where the land pays a different amount each turn.
#[test]
fn it_remembers_what_it_really_traded() {
    let mut s = wants_iron(0, 5_000);
    let deposit = iron_deposit(&mut s);
    s.players[1].gold = 5_000;
    let forge = ProductionItem::Building {
        building: BuildingKind::Forge,
    };
    let city = s.cities_of(ME).next().unwrap().id;
    let mut trades = Trades::default();
    let (mut imports, mut exports) = (0, 0);
    let mut incomes = std::collections::BTreeSet::new();
    let buy = |amount| Order::MarketBuy { kind: IRON, amount };
    for turn in 0..6 {
        let orders = match turn {
            0 => vec![buy(20)],
            1 => vec![buy(10)],
            3 => vec![Order::BuyItem { city, item: forge }],
            5 => vec![Order::MarketSell {
                kind: IRON,
                amount: 5,
            }],
            _ => vec![],
        };
        assert!(validate_orders(&s, ME, &orders).is_empty(), "{orders:?}");
        trades.record(&player_view(&s, ME), &orders);
        // The land changes hands during the turn, or its Mine does.
        let tile = &mut s.map.tiles[deposit];
        tile.owner = (turn != 1 && turn != 4).then_some(ME);
        tile.pillaged = turn == 2;
        let before = s.player(ME).stock.get(&IRON).copied().unwrap_or(0);
        let all = [(ME, orders), (PlayerId(1), vec![buy(20)])];
        let (next, events) = rules::resolve_turn(&s, &all.into_iter().collect());
        s = next;
        let (mut bought, mut sold) = (0, 0);
        for e in &events {
            match *e {
                Event::MarketBought {
                    player: ME, amount, ..
                } => bought += amount,
                Event::MarketSold {
                    player: ME, amount, ..
                } => sold += amount,
                _ => {}
            }
        }
        let income = iron_income(&s);
        incomes.insert(income);
        let held = s.player(ME).stock[&IRON];
        let used = before + income + bought - sold - held;
        assert_eq!(used, if turn == 3 { SMALL_COST } else { 0 }, "turn {turn}");
        imports = (imports + bought - used).clamp(0, held);
        exports = (exports + sold - income).max(0);
        trades.observe(&player_view(&s, ME));
        assert_eq!(
            (trades.imports(IRON), trades.exports(IRON)),
            (imports, exports),
            "turn {turn}"
        );
    }
    assert!(imports > 0 && incomes.len() == 2, "{imports} {incomes:?}");
}

/// Silicon that an aircraft upgrade ordered this turn needs is not for sale.
#[test]
fn it_does_not_sell_what_an_aircraft_upgrade_needs() {
    let mut s = raided(600);
    s.players[0].techs = TechId::ALL.into_iter().collect();
    let city = s.cities_of(ME).next().unwrap().id;
    s.aircraft.push(legatum_core::state::Aircraft {
        id: legatum_core::UnitId(9_000),
        kind: UnitKind::Fighter,
        city,
        hp: 100,
        xp: 0,
        promotions: Vec::new(),
        name: None,
        record: Default::default(),
    });
    hold(&mut s, SupplyKind::Silicon, 30);
    s.market.insert(SupplyKind::Silicon, 8 * DOUBLING);
    let v = player_view(&s, ME);
    let plane = v.aircraft.iter().find(|a| a.owner == ME).unwrap();
    let upgrade = Order::UpgradeAircraft {
        plane: plane.id,
        to: Some(plane.upgrade_options[0].via),
    };
    let sells = |orders: &[Order]| {
        let sold = market(&s, &Trades::default(), orders).into_iter();
        sold.filter_map(|o| match o {
            Order::MarketSell {
                kind: SupplyKind::Silicon,
                amount,
            } => Some(amount),
            _ => None,
        })
        .sum::<i32>()
    };
    assert_eq!((sells(&[]), sells(&[upgrade])), (30, 20));
}

#[test]
fn a_direct_deal_is_never_worse_for_it_than_the_market() {
    for q in [-1_200, -360, -60, 0, 150, 360, 1_200] {
        for iron in [0, 15, 400] {
            for gold in [100, 1_000, 50_000] {
                let mut s = wants_iron(iron, gold);
                s.market.insert(IRON, q);
                let v = player_view(&s, ME);
                let p = planner(&v, &Trades::default());
                for n in 1..=60 {
                    let bid = p.resource_buy_gold(SupplyKind::Iron, n);
                    let ask = p.resource_ask_gold(TeamId(1), SupplyKind::Iron, n);
                    assert!(bid <= buy_total(IRON, q, n).unwrap(), "{q} {iron} {n}");
                    assert!(ask >= sell_total(IRON, q, n), "{q} {iron} {n}");
                }
                // What it paid for some, it wants at least that to give them back.
                for n in [1, 3, 7, 10, 17, 30] {
                    let bid = p.resource_buy_gold(SupplyKind::Iron, n);
                    let mut after = s.clone();
                    hold(&mut after, IRON, iron + n);
                    let v = player_view(&after, ME);
                    let ask = planner(&v, &Trades::default()).resource_ask_gold(
                        TeamId(1),
                        SupplyKind::Iron,
                        n,
                    );
                    assert!(bid <= ask, "{q} {iron} {n}: {bid} {ask}");
                }
            }
        }
    }
}

#[test]
fn without_the_technology_or_as_the_inca_it_gives_no_market_orders() {
    let traded = |s: &GameState| {
        let orders = live_brain(s).orders(&player_view(s, ME));
        purchase(&orders).is_some() || sale(&orders).is_some()
    };
    let mut s = wants_iron(400, 500);
    assert!(traded(&s));
    s.players[0].techs.remove(&TechId::IronWorking);
    assert!(!traded(&s));
    s.players[0].techs.insert(TechId::IronWorking);
    s.players[0].faction = Faction::Inca;
    assert!(!traded(&s));
}

/// Goods the human ends with are bought or sold back to what it began with, so only its Gold
/// counts. The AI uses and makes nothing here: a price that its real uses raise is not a trick.
#[test]
fn no_trading_plan_leaves_a_human_richer() {
    let human = PlayerId(1);
    let mut best = i32::MIN;
    let mut deals = 0;
    for seed in 0..400u64 {
        let mut dice = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
        let mut roll = |n: i32| {
            dice ^= dice << 13;
            dice ^= dice >> 7;
            dice ^= dice << 17;
            (dice % n as u64) as i32
        };
        let start = [0, 7, 20, 45, 90][roll(5) as usize];
        let mut s = wants_iron(start, [80, 500, 4_000][roll(3) as usize]);
        let stock = 1_000;
        s.player_mut(human).stock.insert(IRON, stock);
        let mut q = [-240, 0, 0, 540][roll(4) as usize];
        let (mut held, mut gold) = (stock, 0);
        let mut trades = Trades::default();
        for _ in 0..12 {
            // Both trade at the price the turn began with, which moves at its end.
            let n = 1 + roll(MOST_A_TURN);
            let mut net = 0;
            match roll(3) {
                0 => {
                    gold -= buy_total(IRON, q, n).unwrap();
                    net += n;
                }
                1 => {
                    gold += sell_total(IRON, q, n);
                    net -= n;
                }
                _ => {}
            }
            if q == 0 {
                s.market.remove(&IRON);
            } else {
                s.market.insert(IRON, q);
            }
            s.player_mut(human).stock.insert(IRON, held);
            held += net;
            let mut v = player_view(&s, ME);
            trades.observe(&v);
            // The best price the AI takes, for a lot of either kind.
            let n = 1 + roll(40);
            let (amount, pays) = {
                let p = planner(&v, &trades);
                if roll(2) == 0 {
                    (n, -p.resource_buy_gold(SupplyKind::Iron, n))
                } else {
                    (-n, p.resource_ask_gold(TeamId(1), SupplyKind::Iron, n))
                }
            };
            v.diplomacy.proposals.push(PeaceProposal {
                settlement: None,
                id: ProposalId(9),
                kind: TreatyKind::Trade,
                from: TeamId(1),
                to: TeamId(0),
                proposer: human,
                created_turn: v.turn,
                respond_by: v.turn + 1,
                relation_version: 0,
                gold: pays,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: vec![ResourceTerm {
                    resource: SupplyKind::Iron,
                    amount,
                }],
                consents: vec![TeamId(1)],
                needs: vec![TeamId(0)],
                required_teams: vec![TeamId(1), TeamId(0)],
                explanation: None,
            });
            let offer = v.diplomacy.proposals.last().unwrap();
            let mut orders = Vec::new();
            let score = planner(&v, &trades).deal_response_score(offer, TeamId(1), Some(0));
            if pays != 0 && score.is_some_and(|score| score >= 0) {
                deals += 1;
                orders.push(Order::RespondToProposal {
                    proposal: ProposalId(9),
                    accept: true,
                    explanation: None,
                });
                gold -= pays;
                held -= amount;
                s.players[0].gold += pays;
                *s.player_mut(ME).stock.entry(IRON).or_default() += amount;
            }
            let p = planner(&v, &trades);
            let traded = crate::market::plan(&v, &orders, &trades, p.purse(), p.supply_demand.arms);
            orders.extend(traded);
            trades.record(&v, &orders);
            let stock = s.player_mut(ME).stock.entry(IRON).or_default();
            if let Some((_, n)) = purchase(&orders) {
                *stock += n;
                s.players[0].gold -= buy_total(IRON, q, n).unwrap();
                net += n;
            } else if let Some((_, n)) = sale(&orders) {
                *stock -= n;
                s.players[0].gold += sell_total(IRON, q, n);
                net -= n;
            }
            q += i64::from(net);
        }
        if held > stock {
            gold += sell_total(IRON, q, held - stock);
        } else if held < stock {
            gold -= buy_total(IRON, q, stock - held).unwrap();
        }
        assert!(gold <= 0, "seed {seed}: the human gained {gold} Gold");
        best = best.max(gold);
    }
    assert!(deals > 400, "only {deals} deals were signed");
}

/// #4278: 29 empires hit by decisive air raids had no Oil, and most could have bought some.
fn raided(gold: i32) -> GameState {
    let mut s = peaceful_deals_game(2);
    for p in &mut s.players {
        for tech in TechId::ALL {
            if legatum_core::eras::era_of_tech(tech)
                <= legatum_core::eras::era_of_tech(TechId::AirPower)
            {
                p.techs.insert(tech);
            }
        }
    }
    s.players[0].gold = gold;
    let city = s.cities.values_mut().find(|c| c.owner == ME).unwrap();
    city.population = 8;
    s
}

fn builds_fighter(s: &GameState) -> bool {
    let guard = |item: ProductionItem| matches!(item, ProductionItem::Unit { unit } if data::is_fighter(unit));
    s.cities_of(ME).any(|c| c.producing.is_some_and(guard))
        || s.units
            .values()
            .any(|u| u.owner == ME && data::is_fighter(u.kind))
}

#[test]
fn an_empire_in_reach_of_aircraft_buys_oil_and_builds_fighters() {
    let mut s = raided(600);
    let mut brain = live_brain(&s);
    let orders = brain.orders(&player_view(&s, ME));
    assert_eq!(
        purchase(&orders).map(|(kind, _)| kind),
        Some(SupplyKind::Oil),
        "{orders:?}"
    );
    for _ in 0..3 {
        let orders = brain.orders(&player_view(&s, ME));
        s = rules::resolve_turn(&s, &[(ME, orders)].into_iter().collect()).0;
    }
    assert!(builds_fighter(&s));
}

/// It buys from an empire that threatens it, but not from one it is at War with, and only for
/// clearly less than the market takes.
#[test]
fn a_threat_may_sell_to_it() {
    let mut s = raided(2_000);
    s.player_mut(PlayerId(1)).stock.insert(SupplyKind::Oil, 200);
    for i in 0..6 {
        let at = legatum_core::Hex::from_offset(7, 7 + i);
        legatum_core::game::spawn_unit(&mut s, PlayerId(1), UnitKind::Rifleman, at);
    }
    legatum_core::visibility::update_explored(&mut s);
    let asks = |s: &GameState| {
        let v = player_view(s, ME);
        let p = planner(&v, &Trades::default());
        assert!(p.borders_threat(TeamId(1), crate::deals::Threat::Open));
        assert!(p.resource_sell_refused(TeamId(1)), "it sells it nothing");
        let offers = p.plan_trade_offers(&Default::default());
        offers.into_iter().find_map(|(_, _, _, order)| match order {
            Order::ProposeTreaty {
                gold, resources, ..
            } if resources[0].resource == SupplyKind::Oil => Some((gold, -resources[0].amount)),
            _ => None,
        })
    };
    let (gold, amount) = asks(&s).expect("an offer for the threat's Oil");
    assert!(gold * 100 <= buy_total(SupplyKind::Oil, 0, amount).unwrap() * 80);
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        r.state = RelationState::War;
    }
    assert_eq!(asks(&s), None);
}

#[test]
fn industry_holds_niter_and_munitions_for_era_lag_upgrades_and_buys_finished_munitions() {
    let mut s = peaceful_deals_game(2);
    s.setup.rule_experiments.industry = true;
    s.players[0].gold = 1_500;
    for tech in TechId::ALL {
        if legatum_core::eras::era_of_tech(tech)
            <= legatum_core::eras::era_of_tech(TechId::Combustion)
        {
            s.players[0].techs.insert(tech);
        }
    }
    let city_pos = s.cities_of(ME).next().unwrap().pos;
    // Era 2 Pikeman while empire is Era 5 (era_lag = 3 >= 2) needing 20 Munitions to modernize.
    legatum_core::game::spawn_unit(&mut s, ME, UnitKind::Pikeman, city_pos);
    // Reserve for 1 Pikeman (short 15 Munitions -> 10 Niter) + first MunitionsWorks (40 Niter)
    // is 50 Niter: holding 50 Niter must sell nothing even at high price, while buying finished
    // Munitions directly because Iron is scarce.
    hold(&mut s, SupplyKind::Iron, 0);
    hold(&mut s, SupplyKind::Niter, 50);
    hold(&mut s, SupplyKind::Munitions, 5);
    s.market.insert(SupplyKind::Niter, 6 * DOUBLING);
    let orders = market(&s, &Trades::default(), &[]);
    assert!(
        !orders.iter().any(|o| matches!(
            o,
            Order::MarketSell {
                kind: SupplyKind::Niter | SupplyKind::Munitions,
                ..
            }
        )),
        "must not sell Niter or Munitions within upgrade/works reserve: {orders:?}"
    );
    assert!(
        orders.iter().any(|o| matches!(
            o,
            Order::MarketBuy {
                kind: SupplyKind::Munitions,
                amount
            } if *amount > 0
        )),
        "should buy finished Munitions directly when Munitions < 20 and Iron is scarce: {orders:?}"
    );
    // Genuine surplus above the 50 Niter reserve (holding 120 Niter) may sell only the surplus,
    // never dipping below the 50 Niter reserve.
    hold(&mut s, SupplyKind::Niter, 120);
    let surplus_orders = market(&s, &Trades::default(), &[]);
    let sold_niter: i32 = surplus_orders
        .iter()
        .filter_map(|o| match *o {
            Order::MarketSell {
                kind: SupplyKind::Niter,
                amount,
            } => Some(amount),
            _ => None,
        })
        .sum();
    assert!(
        sold_niter > 0 && 120 - sold_niter >= 50,
        "should sell genuine Niter surplus while keeping >= 50 Niter reserve (sold={sold_niter}, orders={surplus_orders:?})"
    );
}

#[test]
fn munitions_topup_does_not_panic_when_imports_plus_deals_exceed_most() {
    let mut s = peaceful_deals_game(2);
    s.setup.rule_experiments.industry = true;
    s.players[0].gold = 1_500;
    for tech in TechId::ALL {
        if legatum_core::eras::era_of_tech(tech)
            <= legatum_core::eras::era_of_tech(TechId::Combustion)
        {
            s.players[0].techs.insert(tech);
        }
    }
    let city_pos = s.cities_of(ME).next().unwrap().pos;
    legatum_core::game::spawn_unit(&mut s, ME, UnitKind::Pikeman, city_pos);
    hold(&mut s, SupplyKind::Iron, 0);
    hold(&mut s, SupplyKind::Munitions, 0);

    // Record 40 imported Munitions, then open a deal receiving 20 more so
    // `room = MOST - imports - deals.bought = 50 - 40 - 20 = -10 < 0`.
    let mut trades = Trades::default();
    let v0 = player_view(&s, ME);
    trades.record(
        &v0,
        &[Order::MarketBuy {
            kind: SupplyKind::Munitions,
            amount: 40,
        }],
    );
    hold(&mut s, SupplyKind::Munitions, 40);
    trades.observe(&player_view(&s, ME));
    assert_eq!(trades.imports(SupplyKind::Munitions), 40);

    // Spend down Munitions in stock while keeping an open deal for 20 more -> room < 0.
    let mut v = player_view(&s, ME);
    v.stockpiles
        .iter_mut()
        .find(|r| r.kind == SupplyKind::Munitions)
        .unwrap()
        .held = 5;
    let proposal = Order::ProposeTreaty {
        to: TeamId(1),
        kind: TreatyKind::Trade,
        gold: 0,
        gold_per_turn: 0,
        food_per_turn: 0,
        resources: vec![ResourceTerm {
            resource: SupplyKind::Munitions,
            amount: -20,
        }],
    };
    let p = planner(&v, &trades);
    let out = crate::market::plan(
        &v,
        std::slice::from_ref(&proposal),
        &trades,
        p.purse(),
        p.supply_demand.arms,
    );
    assert!(
        !out.iter().any(|o| matches!(
            o,
            Order::MarketBuy {
                kind: SupplyKind::Munitions,
                ..
            }
        )),
        "must not panic or buy Munitions when room < 0: {out:?}"
    );
}
