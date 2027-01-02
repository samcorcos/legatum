//! What a beaten empire pays for its cities (issue 4506, `crate::concessions`).
use super::*;
use crate::concessions::{self, Concession, Record, TURNS, Term, points};
use crate::diplomacy::ResourceTerm;
use crate::industry::SupplyKind;
use crate::resources::Resource;
use crate::rules::test_support::stock;
use crate::stockpile::held;
use crate::validation::check_state;

const IRON: SupplyKind = SupplyKind::Iron;
/// B's deposits pay the ordinary number: two each, without a Mine.
const PLAIN: [Faction; 3] = [Faction::Switzerland, Faction::Athens, Faction::Rome];

/// A holds B's three towns; both know Iron, B has 400 Gold and 200 Iron.
fn beaten() -> World {
    beaten_in(world_with(PLAIN))
}

fn beaten_in(mut w: World) -> World {
    w.s.setup.deals = true;
    for p in [A, B, C] {
        w.s.player_mut(p).techs.insert(TechId::IronWorking);
        w.s.player_mut(p).gold = 0;
    }
    w.s.player_mut(B).gold = 400;
    stock(&mut w.s, B, &[(IRON, 200)]);
    for c in w.b[1..].iter().copied() {
        take(&mut w.s, c, A);
    }
    w
}

/// Iron Mines in `city`'s land that everyone has seen, for `per_turn` Iron a turn.
fn mines(s: &mut GameState, city: CityId, per_turn: usize) {
    let at = s.cities[&city].pos;
    let mut land = at.within(2);
    land.retain(|h| {
        let tile = s.map.get(*h);
        *h != at && tile.is_some_and(|t| t.city.is_none_or(|c| c == city))
    });
    land.sort_by_key(|h| (h.distance(at), *h));
    assert!(land.len() >= per_turn);
    let owner = s.cities[&city].owner;
    for h in land.into_iter().take(per_turn) {
        let tile = s.map.get_mut(h).unwrap();
        tile.resource = Some(Resource::Iron);
        tile.improved = true;
        (tile.owner, tile.city) = (Some(owner), Some(city));
        let i = s.map.index(h).unwrap();
        for p in [A, B, C] {
            s.player_mut(p).explored.set(i);
            remember_mine(s, p, i, false);
        }
    }
}

/// `p` has seen the Mine on tile `i`.
fn remember_mine(s: &mut GameState, p: PlayerId, i: usize, pillaged: bool) {
    let owner = s.map.tiles[i].owner;
    let len = s.map.tiles.len();
    let memory = &mut s.player_mut(p).tile_memory;
    memory.resize(len, None);
    memory[i] = Some(crate::state::TileMemory {
        owner,
        ruin: false,
        improved: true,
        terrain_improvement: None,
        pillaged,
        city: None,
    });
}

fn iron(amount: i32) -> Option<Term> {
    Some(Term {
        resource: Resource::Iron,
        amount,
    })
}

fn pays(gold: i32, resource: Option<Term>) -> Option<Concession> {
    Some(Concession {
        gold_per_turn: 0,
        payer: B,
        recipient: A,
        gold,
        resource,
        at_once: false,
    })
}

/// The same, with the resource at once.
fn lump(gold: i32, amount: i32) -> Option<Concession> {
    Some(Concession {
        at_once: true,
        ..pays(gold, iron(amount)).unwrap()
    })
}

fn offer(s: &GameState, to: PlayerId, cities: &[CityId], c: Option<Concession>) -> Order {
    Order::ProposeSettlement {
        to: s.team_of(to),
        cities: cities.to_vec(),
        impose: false,
        concession: c,
    }
}

fn impose(s: &GameState, cities: &[CityId], c: Option<Concession>) -> Order {
    Order::ProposeSettlement {
        to: s.team_of(B),
        cities: cities.to_vec(),
        impose: true,
        concession: c,
    }
}

/// A offers, B signs the turn after.
fn agree(s: &GameState, cities: &[CityId], c: Option<Concession>) -> (GameState, Vec<Event>) {
    let (s, _) = turn(s, &[(A, offer(s, B, cities, c))]);
    turn(&s, &[(B, answer(&s, true))])
}

fn records(s: &GameState) -> &[Record] {
    &s.diplomacy.as_ref().unwrap().concessions
}

fn iron_of(s: &GameState, p: PlayerId) -> i32 {
    held(s.player(p), IRON)
}

fn points_of(s: &GameState, p: PlayerId) -> i32 {
    usual(s, s.team_of(p))
}

fn reload(s: &GameState) -> GameState {
    let json = serde_json::to_string(s).unwrap();
    let back: GameState = serde_json::from_str(&json).unwrap();
    check_state(&back).unwrap();
    assert_eq!(back.hash(), s.hash());
    back
}

#[test]
fn three_cities_go_home_for_gold_and_a_delivery_every_turn() {
    let mut w = beaten();
    mines(&mut w.s, w.b[1], 6);
    let (before, _) = turn(&w.s, &[(A, offer(&w.s, B, &[], pays(250, iron(3))))]);
    let gold = [A, B].map(|p| before.player(p).gold);
    let (mut s, events) = turn(&before, &[(B, answer(&before, true))]);
    assert!(!at_war(&s, A, B));
    for c in &w.b {
        assert_eq!((s.cities[c].owner, s.cities[c].occupied_from), (B, None));
    }
    // One line tells the Gold and the first delivery.
    let last = before.turn + TURNS - 1;
    let news: Vec<_> = delivered(&events).collect();
    assert!(
        matches!(news[..], [Event::ConcessionDelivered {
            gold: 250, gold_due: 0, due: 3, paid: 3, first: true, at_once: false,
            through: Some(through), total: None, ..
        }] if *through == last),
        "{news:?}"
    );
    let r = &records(&s)[0];
    assert_eq!((r.gold_paid, r.received(), r.left()), (250, 3, TURNS - 1));
    assert_eq!(r.returned, w.b[1..].to_vec());
    assert_eq!((r.signed_turn, r.imposed), (before.turn, false));
    // The Gold is on top of each side's own income, which a Peace without it shows.
    let plain = {
        let (s, _) = turn(&w.s, &[(A, offer(&w.s, B, &[], None))]);
        turn(&s, &[(B, answer(&s, true))]).0
    };
    let extra = [A, B].map(|p| s.player(p).gold - plain.player(p).gold);
    assert_eq!(extra, [250, -250], "from {gold:?}");
    assert_eq!(points_of(&s, A), concessions::HARSH_POINTS);
    assert_eq!(points_of(&plain, A), 0, "a city given back costs nothing");
    for n in 1..TURNS + 3 {
        assert_eq!(iron_of(&s, A), 3 * n.min(TURNS) as i32);
        assert_eq!(iron_of(&s, B), 200 + (6 * n - 3 * n.min(TURNS)) as i32);
        s = reload(&turn(&s, &[]).0);
    }
    let r = &records(&s)[0];
    assert_eq!((r.received(), r.left()), (3 * TURNS as i32, 0));
    assert_eq!(r.ended, Some(before.turn + TURNS - 1));
    for _ in 0..concessions::REMEMBERED {
        s = turn(&s, &[]).0;
    }
    assert!(records(&s).is_empty(), "the ledger forgets it");
}

#[test]
fn a_payment_costs_far_fewer_points_than_a_city() {
    for ((gold, rate, lump), want) in [
        ((0, 0, 0), 0),
        ((1, 0, 0), 1),
        ((200, 0, 0), 1),
        ((201, 0, 0), 2),
        ((0, 1, 0), 1),
        ((0, 2, 0), 1),
        ((0, 3, 0), 2),
        ((0, 0, 1), 1),
        ((0, 0, 20), 1),
        ((0, 0, 21), 2),
        ((1, 1, 0), 2),
        ((1, 0, 1), 2),
        ((999, 40, 0), 2),
    ] {
        let got = points(gold, rate, lump);
        assert_eq!(got, want * limited_wars::POINT, "{gold}, {rate}, {lump}");
    }
    const { assert!(6 * concessions::POINTS < 2 * limited_wars::CITY_POINTS) };
    assert_eq!(6 * concessions::HARSH_POINTS, limited_wars::CONQUEST_TARGET);
}

#[test]
fn one_city_kept_and_one_returned_for_four_a_turn() {
    let mut w = world_with(PLAIN);
    w.s.setup.deals = true;
    w.s.player_mut(A).techs.insert(TechId::IronWorking);
    w.s.player_mut(B).techs.insert(TechId::IronWorking);
    stock(&mut w.s, B, &[(IRON, 200)]);
    take(&mut w.s, w.b[1], A);
    take(&mut w.s, w.b[2], A);
    let keep = [w.b[1]];
    let ask = |s: &GameState, n| validate_orders(s, A, &[offer(s, B, &keep, pays(0, iron(n)))]);
    // The Mines of the city kept give nothing: B no longer owns them.
    let mut only_kept = w.s.clone();
    mines(&mut only_kept, w.b[1], 4);
    assert_eq!(ask(&only_kept, 1).len(), 1);
    // The same two in a town never taken give four, whatever is in the one returned.
    let mut never_taken = w.s.clone();
    mines(&mut never_taken, w.b[3], 4);
    assert!(ask(&never_taken, 4).is_empty());
    assert_eq!(ask(&never_taken, 5).len(), 1);
    let (s, _) = agree(&never_taken, &keep, pays(0, iron(4)));
    assert_eq!(iron_of(&s, A), 4);
    assert_eq!(
        points_of(&s, A),
        limited_wars::CITY_POINTS + concessions::HARSH_POINTS
    );
    // More Mines don't lift the limit of four for each city returned.
    let mut rich = never_taken.clone();
    mines(&mut rich, w.b[2], 12);
    assert!(ask(&rich, 4).is_empty());
    assert_eq!(ask(&rich, 5).len(), 1);
}

#[test]
fn only_deposits_both_know_count_less_what_is_already_promised() {
    let mut w = beaten();
    mines(&mut w.s, w.b[0], 8);
    let ask = |s: &GameState, n| validate_orders(s, A, &[offer(s, B, &[], pays(0, iron(n)))]);
    assert!(ask(&w.s, 8).is_empty());
    assert_eq!(ask(&w.s, 9).len(), 1);
    // The table's own numbers give the same limit.
    let front = player_view(&w.s, A).diplomacy.limited.clone().unwrap().wars;
    let row = &front[0].payments[0];
    let cap = |cities: &[CityId]| {
        let cities = cities.iter().copied().collect();
        row.allowance(&front[0].cities, &cities, A, Resource::Iron)
            .rate_cap()
    };
    assert_eq!(cap(&[]), 8);
    assert_eq!(cap(&w.b[1..]), 0, "no city comes back");

    let mut hidden = w.s.clone();
    hidden.player_mut(A).techs.remove(&TechId::IronWorking);
    assert_eq!(
        ask(&hidden, 1)[0].message,
        "Both empires must have revealed Iron"
    );
    assert!(
        player_view(&hidden, A)
            .diplomacy
            .limited
            .clone()
            .unwrap()
            .wars[0]
            .payments[0]
            .elsewhere
            .is_empty()
    );
    let mut unseen = w.s.clone();
    unseen.player_mut(A).explored = crate::bitset::BitSet::new(unseen.map.tiles.len());
    for c in w.b.iter().chain(&w.a) {
        let i = unseen.map.index(unseen.cities[c].pos).unwrap();
        unseen.player_mut(A).explored.set(i);
    }
    assert_eq!(ask(&unseen, 1).len(), 1, "A never saw the deposits");

    // B already owes C three of the eight.
    let mut owing = w.s.clone();
    owing.diplomacy.as_mut().unwrap().concessions.push(Record {
        gold_each: Vec::new(),
        proposal: crate::diplomacy::ProposalId(900),
        war: None,
        signed_turn: owing.turn,
        terms: Concession {
            recipient: C,
            ..pays(0, iron(3)).unwrap()
        },
        returned: vec![w.b[1]],
        imposed: false,
        gold_paid: 0,
        paid: Vec::new(),
        ended: None,
    });
    assert!(ask(&owing, 5).is_empty());
    assert_eq!(ask(&owing, 6).len(), 1);
}

#[test]
fn it_takes_a_city_handed_back_between_the_two_that_deal() {
    let w = beaten();
    let c = |payer, recipient, gold| {
        Some(Concession {
            gold_per_turn: 0,
            payer,
            recipient,
            gold,
            resource: None,
            at_once: false,
        })
    };
    let refusal = |s: &GameState, cities: &[CityId], pay| refused(s, A, offer(s, B, cities, pay));
    assert_eq!(
        refusal(&w.s, &w.b[1..], c(B, A, 50)),
        concessions::NEEDS_A_RETURN
    );
    assert_eq!(refusal(&w.s, &[], c(A, B, 50)), concessions::NEEDS_A_RETURN);
    refusal(&w.s, &[], c(C, A, 50));
    refusal(&w.s, &[], c(B, A, 0));
    refusal(&w.s, &[], c(B, A, -5));
    refusal(&w.s, &[], c(B, A, 1000));
    assert!(refusal(&w.s, &[], c(B, A, 401)).contains("400"));
    let mut off = w.s.clone();
    off.setup.deals = false;
    refusal(&off, &[], c(B, A, 50));
    assert!(
        player_view(&off, A).diplomacy.limited.clone().unwrap().wars[0]
            .payments
            .is_empty()
    );
}

#[test]
fn the_loser_may_offer_it_and_only_the_empire_that_pays_can_agree() {
    let w = beaten();
    let (s, _) = turn(&w.s, &[(B, offer(&w.s, A, &[], pays(100, None)))]);
    let (s, _) = turn(&s, &[(A, answer(&s, true))]);
    assert_eq!(records(&s)[0].gold_paid, 100);

    // D plays on B's team: it can neither offer nor sign away B's Gold.
    let four = [
        Faction::Switzerland,
        Faction::Germany,
        Faction::Athens,
        Faction::Rome,
    ];
    let mut w = beaten_in(world_with(four));
    add_city(&mut w.s, D, Hex::from_offset(28, 4), 3);
    refused(&w.s, D, offer(&w.s, A, &[], pays(100, None)));
    let (s, _) = turn(&w.s, &[(A, offer(&w.s, B, &[], pays(100, None)))]);
    assert!(refused(&s, D, answer(&s, true)).contains("Only"));
    let d = s.player(D).gold;
    let (s, _) = turn(&s, &[(B, answer(&s, true))]);
    assert_eq!(records(&s)[0].terms.payer, B);
    assert!(s.player(D).gold >= d);
}

#[test]
fn the_inca_pay_and_take_resources_but_no_gold() {
    for factions in [
        [Faction::Inca, Faction::Germany, Faction::Athens],
        [Faction::Rome, Faction::Inca, Faction::Athens],
    ] {
        let mut w = beaten_in(world_with(factions));
        mines(&mut w.s, w.b[1], 4);
        let said = refused(&w.s, A, offer(&w.s, B, &[], pays(50, None)));
        assert_eq!(said, crate::data::INCA_NO_GOLD_REASON);
        let (s, _) = agree(&w.s, &[], pays(0, iron(2)));
        assert_eq!(iron_of(&s, A), 2, "{factions:?}");
    }
}

/// A holds all four of B's cities.
fn overrun() -> World {
    let mut w = beaten();
    take(&mut w.s, w.b[0], A);
    w
}

#[test]
fn an_imposed_peace_takes_at_most_half_the_gold_and_a_hundred_a_city() {
    let mut w = overrun();
    mines(&mut w.s, w.b[1], 12);
    let said = refused(&w.s, A, impose(&w.s, &[], pays(401, None)));
    assert!(said.contains("400"), "{said}");
    let keep = &w.b[1..];
    refused(&w.s, A, impose(&w.s, keep, pays(101, None)));
    // Half of 400, though four cities would allow 400.
    let (s, _) = turn(&w.s, &[(A, impose(&w.s, &[], pays(400, iron(6))))]);
    let r = &records(&s)[0];
    assert!(r.imposed);
    assert!((195..=205).contains(&r.gold_paid), "{}", r.gold_paid);
    assert_eq!((r.received(), points_of(&s, A)), (6, 200));
    // One city back: a hundred, however rich.
    w.s.player_mut(B).gold = 2_000;
    let (s, _) = turn(&w.s, &[(A, impose(&w.s, keep, pays(100, None)))]);
    assert_eq!(records(&s)[0].gold_paid, 100);
    // B's own terms are not A's to dictate the other way round.
    let own = Some(Concession {
        gold_per_turn: 0,
        payer: A,
        recipient: B,
        gold: 10,
        resource: None,
        at_once: false,
    });
    refused(&w.s, A, impose(&w.s, &[], own));
}

#[test]
fn an_empty_treasury_stops_no_imposed_peace_and_pays_nothing() {
    let mut w = overrun();
    w.s.player_mut(B).gold = 0;
    let (s, events) = turn(&w.s, &[(A, impose(&w.s, &[], pays(300, None)))]);
    assert!(!at_war(&s, A, B), "{events:?}");
    let r = &records(&s)[0];
    assert_eq!((r.gold_paid, r.terms.gold), (0, 300));
    assert_eq!(points_of(&s, A), 0, "Gold nobody paid is no demand met");
    for c in &w.b {
        assert_eq!(s.cities[c].owner, B);
    }
    // Nor does an empire that keeps no city: the city terms stand and nothing is owed.
    let refusal = refused(&w.s, A, impose(&w.s, &w.b, pays(0, iron(1))));
    assert_eq!(refusal, concessions::NEEDS_A_RETURN);
}

#[test]
fn an_imposed_payment_outranks_the_open_offer() {
    let w = overrun();
    let (mut s, _) = turn(&w.s, &[(B, offer(&w.s, A, &[], None))]);
    s.player_mut(B).gold = 100;
    let (s, _) = turn(&s, &[(A, impose(&s, &[], pays(400, None)))]);
    assert!(!at_war(&s, A, B));
    assert!((45..=55).contains(&records(&s)[0].gold_paid));
}

/// The deposits run dry.
fn exhaust(s: &mut GameState) {
    for t in &mut s.map.tiles {
        (t.resource, t.dug, t.low_warned) = (None, 0, None);
    }
}

fn delivered(events: &[Event]) -> impl Iterator<Item = &Event> {
    events
        .iter()
        .filter(|e| matches!(e, Event::ConcessionDelivered { .. }))
}

/// What the two were told of a payment each turn: due and paid.
fn told(events: &[Event]) -> Vec<(i32, i32)> {
    let row = |e: &Event| match e {
        Event::ConcessionDelivered {
            due,
            paid,
            at_once: false,
            ..
        } => Some((*due, *paid)),
        _ => None,
    };
    events.iter().filter_map(row).collect()
}

#[test]
fn a_short_turn_is_told_once_and_never_made_up() {
    let mut w = beaten();
    mines(&mut w.s, w.b[1], 4);
    stock(&mut w.s, B, &[(IRON, 5)]);
    let (mut s, first) = agree(&w.s, &[], pays(0, iron(4)));
    exhaust(&mut s);
    let mut news = vec![told(&first)];
    for n in 0..6 {
        if n == 4 {
            stock(&mut s, B, &[(IRON, 50)]);
        }
        let (next, events) = turn(&s, &[]);
        s = reload(&next);
        news.push(told(&events));
    }
    assert_eq!(records(&s)[0].paid, [4, 4, 1, 0, 0, 4, 4]);
    let quiet = vec![];
    assert_eq!(
        news,
        [
            vec![(4, 4)],
            quiet.clone(),
            vec![(4, 1)],
            quiet.clone(),
            quiet.clone(),
            vec![(4, 4)],
            quiet
        ]
    );
    assert_eq!(iron_of(&s, A), 17);
    assert_eq!(iron_of(&s, B), 42, "nothing is owed for the short turns");
    assert_eq!(records(&s)[0].left(), TURNS - 7);
}

#[test]
fn the_last_payment_says_what_came_in_all() {
    let mut w = beaten();
    mines(&mut w.s, w.b[1], 4);
    let (mut s, first) = agree(&w.s, &[], pays(0, iron(4)));
    let ends = s.turn + TURNS - 2;
    assert!(delivered(&first).all(|e| matches!(e,
        Event::ConcessionDelivered { through: Some(t), .. } if *t == ends)));
    // All but the last three are behind it, and one of those was two short.
    let r = &mut s.diplomacy.as_mut().unwrap().concessions[0];
    r.paid = vec![4; TURNS as usize - 3];
    r.paid[5] = 2;
    let mut news = Vec::new();
    for _ in 0..4 {
        let (next, events) = turn(&s, &[]);
        news.push(delivered(&events).cloned().collect::<Vec<_>>());
        s = reload(&next);
    }
    assert_eq!(news.iter().map(Vec::len).collect::<Vec<_>>(), [0, 0, 1, 0]);
    let all = 4 * TURNS as i32 - 2;
    assert!(matches!(&news[2][0],
        Event::ConcessionDelivered { total: Some(n), first: false, gold: 0, .. } if *n == all));
    assert_eq!(records(&s)[0].received(), all);
}

#[test]
fn gold_alone_is_told_with_what_was_asked() {
    let mut w = overrun();
    for (has, paid, due) in [(400, 200, 0), (100, 50, 200), (0, 0, 200)] {
        w.s.player_mut(B).gold = has;
        let (s, events) = turn(&w.s, &[(A, impose(&w.s, &[], pays(200, None)))]);
        let taken = records(&s)[0].gold_paid;
        assert!((paid..=paid + 5).contains(&taken), "{taken} of {has}");
        let news: Vec<_> = delivered(&events).collect();
        assert!(
            matches!(news[..], [Event::ConcessionDelivered { gold, gold_due, resource: None, at_once: true, .. }]
                if *gold == taken && *gold_due == due),
            "{news:?}"
        );
    }
}

#[test]
fn only_the_two_sides_are_told() {
    let mut w = beaten();
    mines(&mut w.s, w.b[1], 4);
    let (before, _) = turn(&w.s, &[(A, offer(&w.s, B, &[], pays(10, iron(4))))]);
    let (after, events) = turn(&before, &[(B, answer(&before, true))]);
    for (p, told) in [(A, 1), (B, 1), (C, 0)] {
        let see = |s: &GameState| crate::event_visibility::event_visibility_view(s, p);
        let seen = crate::event_visibility::visible_events(&events, &see(&before), &see(&after));
        let lines = seen
            .iter()
            .filter_map(|e| e.as_event())
            .filter(|e| matches!(e, Event::ConcessionDelivered { .. }));
        assert_eq!(lines.count(), told, "{p:?}");
    }
}

/// Something a city can build for 10 Iron.
fn iron_build(s: &GameState) -> ProductionItem {
    let uses = |item: &ProductionItem| {
        let b = s.player(B);
        {
            let costs =
                crate::industry::item_costs(s.setup.rule_experiments, b.faction, &b.techs, *item);
            crate::stockpile::amount_of(&costs, IRON) == crate::industry::SMALL_COST
        }
    };
    let units = UnitKind::ALL.into_iter();
    let units = units.map(|unit| ProductionItem::Unit { unit });
    let buildings = BuildingKind::ALL.into_iter();
    let buildings = buildings.map(|building| ProductionItem::Building { building });
    let capital = (s.cities_of(B)).find(|c| c.is_capital).expect("B's").id;
    let legal = |item: &ProductionItem| {
        let city = capital;
        let item = *item;
        crate::validate_orders(s, B, &[Order::SetProduction { city, item }]).is_empty()
    };
    let mut all = units.chain(buildings).filter(uses);
    all.find(legal).expect("Iron has a use")
}

#[test]
fn a_payment_comes_before_new_builds_and_after_those_under_way() {
    let cost = crate::industry::SMALL_COST;
    let mut w = beaten();
    mines(&mut w.s, w.b[1], 4);
    let (mut s, _) = agree(&w.s, &[], pays(0, iron(4)));
    stock(&mut s, B, &[(IRON, 2 * cost)]);
    // B knows every technology of the age that uses Iron.
    let old = |t: &TechId| crate::eras::era_of_tech(*t) <= 2;
    for t in crate::eras::standard_techs().filter(old) {
        s.player_mut(B).techs.insert(t);
    }
    let item = iron_build(&s);
    let capital = w.b[0];
    let free = |s: &GameState| crate::stockpile::free(s, B, IRON, None);
    let blocked = |s: &GameState| crate::stockpile::start_blocker(s, &s.cities[&capital], item);
    // Its own view says the same.
    let seen = |s: &GameState| {
        let rows = crate::stockpile::views(s, B);
        let row = rows.iter().find(|r| r.kind == IRON).unwrap();
        (row.free(), row.peace_reserve)
    };
    // The deposits pay it: the stock is B's to use.
    stock(&mut s, B, &[(IRON, cost)]);
    assert_eq!((free(&s), blocked(&s)), (cost, None));
    assert_eq!(seen(&s), (cost, 0));
    // Without them the stock pays, and the last of it can't go into something new first.
    exhaust(&mut s);
    assert_eq!(free(&s), cost - 4);
    assert_eq!(seen(&s), (cost - 4, 4));
    assert!(blocked(&s).unwrap().contains(&format!("{} free", cost - 4)));
    assert_eq!(
        crate::stockpile::for_sale(&s, B, IRON),
        cost - 4,
        "nor be sold"
    );
    stock(&mut s, B, &[(IRON, cost + 4)]);
    assert_eq!(blocked(&s), None);
    // What a build under way has set aside is never taken.
    s.cities.get_mut(&capital).unwrap().producing = Some(item);
    stock(&mut s, B, &[(IRON, cost + 3)]);
    assert_eq!(free(&s), 0);
    assert_eq!(seen(&s).0, 0, "never below nothing");
    let (next, events) = turn(&s, &[]);
    assert_eq!(told(&events), [(4, 3)]);
    assert!(iron_of(&next, B) == cost || next.cities[&capital].producing != Some(item));
}

/// The world market sells before payments are collected, but only what they leave.
#[test]
fn a_sale_at_the_market_leaves_what_a_payment_needs() {
    let mut w = beaten();
    stock(&mut w.s, B, &[(IRON, 50)]);
    let sell = |amount| Order::MarketSell { kind: IRON, amount };
    let sold = |events: &[Event]| -> i32 {
        let sales = events.iter().filter_map(|e| match e {
            Event::MarketSold { player, amount, .. } if *player == B => Some(*amount),
            _ => None,
        });
        sales.sum()
    };
    // Signed on the same turn: the thirty that go to A can't be sold too.
    let (s, _) = turn(&w.s, &[(A, offer(&w.s, B, &[], lump(0, 30)))]);
    let list = |amount| [answer(&s, true), sell(amount)];
    let errors = crate::rules::validate_orders(&s, B, &list(21));
    assert!(errors[0].message.contains("20"), "{errors:?}");
    assert_eq!(crate::rules::validate_orders(&s, B, &list(20)), []);
    let had = iron_of(&s, A);
    let all = [answer(&s, true), sell(20)].map(|o| (B, o));
    let (next, events) = turn(&s, &all);
    assert_eq!((sold(&events), iron_of(&next, B)), (20, 0));
    assert_eq!(iron_of(&next, A), had + 30);
    // Paid each turn from stock, while a standing sale would sell it all.
    mines(&mut w.s, w.b[1], 4);
    let (mut s, _) = agree(&w.s, &[], pays(0, iron(4)));
    exhaust(&mut s);
    stock(&mut s, B, &[(IRON, 10)]);
    s.player_mut(B).sell_above.insert(IRON, 0);
    let (next, events) = turn(&s, &[]);
    assert_eq!((sold(&events), iron_of(&next, B)), (6, 0));
    assert_eq!(records(&next)[0].paid.last(), Some(&4), "paid in full");
}

/// Peace asks for raw resources only.
#[test]
fn no_peace_asks_for_goods() {
    let json = r#"{"payer":1,"recipient":0,"resource":{"resource":"Steel","amount":4}}"#;
    assert!(serde_json::from_str::<Concession>(json).is_err());
    assert!(serde_json::from_str::<Concession>(&json.replace("Steel", "Coal")).is_ok());
}

#[test]
fn a_resource_at_once_comes_from_stock_whatever_becomes_of_the_deposits() {
    let mut w = beaten();
    // The only deposits are in the city A keeps.
    mines(&mut w.s, w.b[1], 8);
    stock(&mut w.s, B, &[(IRON, 50)]);
    let keep = [w.b[1]];
    refused(&w.s, A, offer(&w.s, B, &keep, pays(0, iron(1))));
    let said = refused(&w.s, A, offer(&w.s, B, &keep, lump(0, 51)));
    assert!(said.contains("50"), "{said}");
    let (s, events) = agree(&w.s, &keep, lump(0, 50));
    assert_eq!((iron_of(&s, A) - 8, iron_of(&s, B)), (50, 0));
    assert!(told(&events).is_empty());
    assert_eq!(delivered(&events).count(), 1);
    let r = &records(&s)[0];
    assert_eq!((r.received(), r.left(), r.ended.is_some()), (50, 0, true));
    assert_eq!(points_of(&s, A), 400 + 200, "more than 20 is harsh");
    let had = iron_of(&s, A);
    let (s, _) = turn(&s, &[]);
    assert_eq!(iron_of(&s, A), had + 8, "nothing more follows");
    let (s, _) = agree(&w.s, &keep, lump(0, 20));
    assert_eq!(points_of(&s, A), 400 + 100);
    // An empty term is no term.
    let nothing = Some(Concession {
        resource: None,
        ..lump(5, 1).unwrap()
    });
    refused(&w.s, A, offer(&w.s, B, &keep, nothing));
}

#[test]
fn a_signed_lump_is_exact_or_nothing_happens() {
    let mut w = beaten();
    stock(&mut w.s, B, &[(IRON, 50)]);
    let (mut s, _) = turn(&w.s, &[(A, offer(&w.s, B, &[], lump(100, 40)))]);
    let sign = answer(&s, true);
    stock(&mut s, B, &[(IRON, 39)]);
    assert!(refused(&s, B, sign.clone()).contains("39 free"));
    let (s, _) = resolve_turn(&s, &[(B, vec![sign])].into());
    assert!(at_war(&s, A, B) && records(&s).is_empty());
    assert_eq!((iron_of(&s, B), iron_of(&s, A)), (39, 0));
    // B's own open offer of the same Iron counts against what it can sign.
    let own = offer(&w.s, A, &[], lump(0, 30));
    let (s, _) = turn(&w.s, &[(B, own)]);
    let left = crate::diplomacy::available_resource_for_new_deal(&s, B, IRON);
    assert_eq!(left, 20);
}

#[test]
fn an_imposed_lump_takes_forty_a_city_or_what_there_is() {
    let mut w = overrun();
    stock(&mut w.s, B, &[(IRON, 200)]);
    let keep = &w.b[1..];
    let said = refused(&w.s, A, impose(&w.s, keep, lump(0, 41)));
    assert!(said.contains("40"), "{said}");
    let (s, _) = turn(&w.s, &[(A, impose(&w.s, keep, lump(0, 40)))]);
    assert_eq!((iron_of(&s, A), iron_of(&s, B)), (40, 160));
    for (has, taken, points) in [(200, 160, 200), (15, 15, 100), (0, 0, 0)] {
        stock(&mut w.s, B, &[(IRON, has)]);
        let (s, events) = turn(&w.s, &[(A, impose(&w.s, &[], lump(0, 160)))]);
        assert!(!at_war(&s, A, B));
        assert_eq!((iron_of(&s, A), points_of(&s, A)), (taken, points));
        assert!(events.iter().any(|e| matches!(e,
            Event::ConcessionDelivered { due: 160, paid, at_once: true, .. } if *paid == taken)));
        reload(&s);
    }
}

#[test]
fn a_mine_both_have_seen_raises_the_limit_and_steam_power_does_not() {
    let mut w = beaten();
    let near = w.s.cities[&w.b[0]].pos.neighbors();
    let near = near.into_iter().find(|h| w.s.map.get(*h).is_some());
    w.s.map.get_mut(near.unwrap()).unwrap().resource = Some(Resource::Iron);
    let cap = |s: &GameState| {
        let front = player_view(s, A).diplomacy.limited.clone().unwrap().wars[0].clone();
        let row = &front.payments[0];
        let limit = row.allowance(&front.cities, &Default::default(), A, Resource::Iron);
        let most = limit.rate_cap();
        let ask = |n| validate_orders(s, A, &[offer(s, B, &[], pays(0, iron(n)))]).len();
        assert_eq!(ask(most + 1), 1, "the order agrees");
        assert!(most == 0 || ask(most) == 0, "the order agrees");
        most
    };
    assert_eq!(cap(&w.s), 0, "nothing before it has its Mine");
    let i = (w.s.map.tiles.iter())
        .position(|t| t.resource == Some(Resource::Iron))
        .unwrap();
    w.s.map.tiles[i].improved = true;
    remember_mine(&mut w.s, B, i, false);
    assert_eq!(cap(&w.s), 0, "A has not seen it");
    remember_mine(&mut w.s, A, i, false);
    assert_eq!(cap(&w.s), 1);
    w.s.player_mut(B).techs.insert(TechId::SteamPower);
    assert_eq!(cap(&w.s), 1, "A can't tell what B has learned");
    remember_mine(&mut w.s, A, i, true);
    assert_eq!(cap(&w.s), 0);
}

#[test]
fn the_payer_may_break_it_once_the_truce_is_over() {
    let mut w = beaten();
    mines(&mut w.s, w.b[1], 4);
    let (mut s, _) = agree(&w.s, &[], pays(0, iron(4)));
    let declare = |s: &GameState| Order::DeclareWar {
        against: s.team_of(A),
        breach: false,
    };
    let mut waited = 0;
    while !validate_orders(&s, B, &[declare(&s)]).is_empty() {
        s = turn(&s, &[]).0;
        waited += 1;
        assert!(waited < 20);
    }
    // The first legal turn is the one after the truce: no payment under it can be cut short.
    let truce = crate::diplomacy::PEACE_TRUCE_TURNS;
    assert_eq!(s.turn, records(&s)[0].signed_turn + 1 + truce);
    assert_eq!(records(&s)[0].paid.len() as u32, truce + 1);
    let had = records(&s)[0].received();
    let (s, events) = turn(&s, &[(B, declare(&s))]);
    assert!(at_war(&s, A, B));
    assert_eq!(records(&s)[0].received(), had);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::ConcessionCancelled { .. }))
    );
}

/// Two agreements running: B pays A, and A pays C.
fn chain(first: i32) -> GameState {
    let mut w = world_with(PLAIN);
    w.s.setup.deals = true;
    for p in [A, B, C] {
        w.s.player_mut(p).techs.insert(TechId::IronWorking);
    }
    w.s.diplomacy
        .as_mut()
        .unwrap()
        .relations
        .iter_mut()
        .for_each(|r| {
            r.state = RelationState::Peace;
        });
    w.s.diplomacy.as_mut().unwrap().limited.tolls.clear();
    let record = |id, payer, recipient, amount| Record {
        gold_each: Vec::new(),
        proposal: crate::diplomacy::ProposalId(id),
        war: None,
        signed_turn: 0,
        terms: Concession {
            gold_per_turn: 0,
            payer,
            recipient,
            gold: 0,
            resource: iron(amount),
            at_once: false,
        },
        returned: vec![w.b[1]],
        imposed: false,
        gold_paid: 0,
        paid: Vec::new(),
        ended: None,
    };
    let list = vec![record(1, B, A, first), record(2, A, C, 3)];
    w.s.diplomacy.as_mut().unwrap().concessions = list;
    w.s
}

#[test]
fn what_arrives_this_turn_pays_nobody_and_nothing_is_minted() {
    let mut s = chain(4);
    stock(&mut s, B, &[(IRON, 20)]);
    let (s, _) = turn(&s, &[]);
    let have = [A, B, C].map(|p| iron_of(&s, p));
    assert_eq!(have, [4, 16, 0], "A had nothing of its own to pass on");
    let (s, _) = turn(&s, &[]);
    let have = [A, B, C].map(|p| iron_of(&s, p));
    assert_eq!(have, [5, 12, 3]);
    assert_eq!(have.iter().sum::<i32>(), 20);
    // The older agreement is paid first.
    let mut s = chain(4);
    s.diplomacy.as_mut().unwrap().concessions[1].terms.payer = B;
    stock(&mut s, B, &[(IRON, 5)]);
    let (s, _) = turn(&s, &[]);
    assert_eq!([A, B, C].map(|p| iron_of(&s, p)), [4, 0, 1]);
    // A full store takes no more than it holds, and the rest stays with the payer.
    let mut s = chain(4);
    stock(&mut s, B, &[(IRON, 20)]);
    stock(&mut s, A, &[(IRON, crate::validation::MAX_STORED - 1)]);
    s.diplomacy.as_mut().unwrap().concessions.truncate(1);
    let (s, _) = turn(&s, &[]);
    assert_eq!(iron_of(&s, B), 19);
}

/// Goods paid in arrive after the turn's sales, and what the empire owes of its own is not for sale.
#[test]
fn a_payment_received_is_neither_sold_nor_passed_on_that_turn() {
    let mut s = chain(4);
    let d = s.diplomacy.as_mut().unwrap();
    d.concessions.remove(0);
    d.concessions[0].terms.resource = iron(4);
    let town = s.cities.values().find(|c| c.owner == B && !c.is_capital);
    let town = town.unwrap().id;
    war(&mut s, A, B);
    take(&mut s, town, A);
    stock(&mut s, B, &[(IRON, 10)]);
    let (mut s, _) = turn(&s, &[(A, offer(&s, B, &[], lump(0, 10)))]);
    let before = iron_of(&s, C);
    s.player_mut(A).sell_above.insert(IRON, 0);
    // A has four and gets ten from B: the four go to C, and a sale of everything sells none of them.
    stock(&mut s, A, &[(IRON, 4)]);
    let (next, events) = turn(&s, &[(B, answer(&s, true))]);
    let sold = |e: &Event| matches!(e, Event::MarketSold { player: A, .. });
    assert!(!events.iter().any(sold), "{events:?}");
    assert_eq!((iron_of(&next, A), iron_of(&next, C)), (10, before + 4));
    // With none of its own, what came in is not C's, whether a Peace or a Trade brought it.
    stock(&mut s, A, &[]);
    let dealt = concessions::Dealt::before(&s);
    stock(&mut s, A, &[(IRON, 10)]);
    crate::stockpile::collect(&mut s, &dealt, &mut Vec::new());
    assert_eq!((iron_of(&s, A), iron_of(&s, C)), (10, before));
    assert_eq!(records(&s)[0].paid.last(), Some(&0));
}

/// A purchase that fills the store has been paid for: it keeps its room, and the payer its goods.
#[test]
fn a_purchase_is_stored_before_a_payment_takes_the_last_room() {
    let full = crate::validation::MAX_STORED;
    let mut s = chain(1);
    s.diplomacy.as_mut().unwrap().concessions.truncate(1);
    stock(&mut s, A, &[(IRON, full - 1)]);
    stock(&mut s, B, &[(IRON, 20)]);
    s.player_mut(A).gold = 1_000;
    let buy = Order::MarketBuy {
        kind: IRON,
        amount: 1,
    };
    let (gold, bought) = (s.player(A).gold, turn(&s, &[(A, buy.clone())]));
    let filled = |e: &Event| {
        matches!(
            e,
            Event::MarketBought {
                player: A,
                amount: 1,
                ..
            }
        )
    };
    assert!(bought.1.iter().any(filled), "{:?}", bought.1);
    let stocks = |s: &GameState| (iron_of(s, A), iron_of(s, B), records(s)[0].paid.clone());
    assert_eq!(stocks(&bought.0), (full, 20, vec![0]));
    let idle = turn(&s, &[]).0;
    assert_eq!(stocks(&idle), (full, 19, vec![1]));
    assert!(bought.0.player(A).gold < idle.player(A).gold && gold > 0);
    // With room for both, both arrive.
    stock(&mut s, A, &[(IRON, full - 2)]);
    let both = turn(&s, &[(A, buy)]).0;
    assert_eq!(stocks(&both), (full, 19, vec![1]));
}

/// The peace table never names a resource its reader has not revealed, not even in a debt.
#[test]
fn a_debt_in_a_hidden_resource_is_not_shown() {
    let mut w = beaten();
    let reveals = crate::resources::revealed_by(w.s.setup.rule_experiments, Resource::Oil).unwrap();
    for p in [B, C] {
        w.s.player_mut(p).techs.insert(reveals);
    }
    let seen = |s: &GameState| {
        let view = player_view(s, A).diplomacy.limited.clone().unwrap();
        serde_json::to_string(&view).unwrap()
    };
    let plain = seen(&w.s);
    let mut owes = chain(1).diplomacy.unwrap().concessions.remove(0);
    owes.terms.recipient = C;
    owes.terms.resource = Some(Term {
        resource: Resource::Oil,
        amount: 3,
    });
    w.s.diplomacy.as_mut().unwrap().concessions.push(owes);
    assert_eq!(seen(&w.s), plain);
    w.s.player_mut(A).techs.insert(reveals);
    assert_ne!(seen(&w.s), plain);
    assert!(seen(&w.s).contains(r#""owed":{"Oil":3}"#));
}

/// Nor does a teammate's table tell which occupied city has a deposit that only the others know.
#[test]
fn a_deposit_a_teammate_has_not_revealed_is_not_shown() {
    let mut w = beaten();
    let reveals = crate::resources::revealed_by(w.s.setup.rule_experiments, Resource::Oil).unwrap();
    for p in [A, B] {
        w.s.player_mut(p).techs.insert(reveals);
    }
    let team = w.s.team_of(B);
    w.s.player_mut(C).team = team;
    w.s.setup.players[usize::from(C.0)].team = team;
    let with = |s: &GameState, found: bool| {
        let mut s = s.clone();
        let pos = s.cities[&w.b[1]].pos;
        let at = *pos.within(1).iter().find(|h| **h != pos).unwrap();
        for p in [A, B, C] {
            let i = s.map.index(at).unwrap();
            s.player_mut(p).explored.set(i);
        }
        s.map.get_mut(at).unwrap().resource = found.then_some(Resource::Oil);
        let front = |p| player_view(&s, p).diplomacy.limited.clone().unwrap().wars;
        [B, C].map(|p| {
            let payments = &front(p)[0].payments;
            assert!(!payments.is_empty(), "{p:?} sees the table");
            serde_json::to_string(payments).unwrap()
        })
    };
    let (found, none) = (with(&w.s, true), with(&w.s, false));
    assert!(found[0].contains("Oil"), "B knows it: {}", found[0]);
    assert_eq!(found[1], none[1], "C does not");
    w.s.player_mut(C).techs.insert(reveals);
    assert!(with(&w.s, true)[1].contains("Oil"));
}

#[test]
fn war_between_the_two_ends_it_and_a_war_elsewhere_does_not() {
    let mut w = beaten();
    mines(&mut w.s, w.b[1], 4);
    let (mut s, _) = agree(&w.s, &[], pays(0, iron(2)));
    war(&mut s, B, C);
    let (mut s, _) = turn(&s, &[]);
    assert_eq!(records(&s)[0].received(), 4);
    war(&mut s, A, B);
    let had = iron_of(&s, A);
    let (s, events) = turn(&s, &[]);
    assert_eq!(iron_of(&s, A), had);
    assert!(events.iter().any(
        |e| matches!(e, Event::ConcessionCancelled { left, fallen: None, .. } if *left == TURNS - 2)
    ));
    assert_eq!((records(&s)[0].left(), records(&s)[0].received()), (0, 4));
}

#[test]
fn it_ends_with_the_empire_and_no_teammate_pays_for_it() {
    let mut s = chain(4);
    stock(&mut s, B, &[(IRON, 40)]);
    s.player_mut(B).alive = false;
    let (s, events) = turn(&s, &[]);
    assert_eq!(iron_of(&s, A), 0);
    assert!(events.iter().any(|e| matches!(
        e,
        Event::ConcessionCancelled {
            from: B,
            fallen: Some(B),
            ..
        }
    )));
}

#[test]
fn a_changed_map_or_an_empty_treasury_undoes_the_whole_exchange() {
    let w = beaten();
    let (open, _) = turn(&w.s, &[(A, offer(&w.s, B, &[], pays(300, None)))]);
    let accept = [(B, answer(&open, true))];
    // B retook one of the cities first.
    let mut moved = open.clone();
    let accept_now = [(B, answer(&moved, true))];
    assert!(validate_orders(&moved, B, &[accept_now[0].1.clone()]).is_empty());
    moved.units.clear();
    take(&mut moved, w.b[1], B);
    assert!(!validate_orders(&moved, B, &[accept_now[0].1.clone()]).is_empty());
    // B can't pay any more.
    let mut poor = open.clone();
    poor.player_mut(B).gold = 299;
    assert!(!validate_orders(&poor, B, &[accept[0].1.clone()]).is_empty());
    let by = accept.iter().map(|(p, o)| (*p, vec![o.clone()])).collect();
    let (s, _) = resolve_turn(&poor, &by);
    assert!(at_war(&s, A, B) && records(&s).is_empty());
    assert_eq!(s.cities[&w.b[1]].occupied_from, Some(B), "no half of it");
    let (s, _) = turn(&open, &accept);
    assert!(!at_war(&s, A, B));
}

#[test]
fn the_same_gold_or_deposits_cannot_be_promised_twice() {
    // C holds one of B's towns, A the other two.
    let mut w = beaten();
    war(&mut w.s, B, C);
    w.s.units.clear();
    let c = w.s.cities.get_mut(&w.b[3]).unwrap();
    c.owner = C;
    mines(&mut w.s, w.b[0], 6);
    let to = |s: &GameState, who: PlayerId, gold, rate| {
        let c = Concession {
            gold_per_turn: 0,
            payer: B,
            recipient: who,
            gold,
            resource: (rate > 0).then(|| iron(rate).unwrap()),
            at_once: false,
        };
        offer(s, who, &[], Some(c))
    };
    let both = |s: &GameState, gold, rate| {
        validate_orders(s, B, &[to(s, A, gold, rate), to(s, C, gold, rate)]).len()
    };
    assert_eq!(both(&w.s, 200, 0), 0);
    assert_eq!(both(&w.s, 201, 0), 1);
    assert_eq!(both(&w.s, 0, 3), 0);
    assert_eq!(both(&w.s, 0, 4), 1);
    // Signed in the same turn, each is paid once and in full.
    let orders = [(B, to(&w.s, A, 150, 2)), (B, to(&w.s, C, 150, 2))];
    let (s, _) = turn(&w.s, &orders);
    let sign = |s: &GameState, who: PlayerId| {
        let open = &s.diplomacy.as_ref().unwrap().proposals;
        let p = open.iter().find(|p| p.to == s.team_of(who)).unwrap();
        Order::RespondToProposal {
            proposal: p.id,
            accept: true,
            explanation: None,
        }
    };
    let (s, _) = turn(&s, &[(A, sign(&s, A)), (C, sign(&s, C))]);
    let paid: Vec<_> = records(&s)
        .iter()
        .map(|r| (r.gold_paid, r.received()))
        .collect();
    assert_eq!(paid, [(150, 2), (150, 2)]);
}

#[test]
fn no_road_is_needed_though_an_ordinary_trade_needs_one() {
    let mut w = beaten();
    mines(&mut w.s, w.b[1], 2);
    let partners = &player_view(&w.s, A).diplomacy.commercial_partners;
    assert!(!partners.contains(&B), "no road joins them");
    let (s, _) = agree(&w.s, &[], pays(20, iron(1)));
    assert_eq!(iron_of(&s, A), 1);
}

#[test]
fn the_same_orders_give_the_same_turns() {
    let mut w = beaten();
    mines(&mut w.s, w.b[1], 6);
    let run = || {
        let (mut s, _) = agree(&w.s, &[], pays(100, iron(3)));
        for _ in 0..4 {
            s = turn(&s, &[]).0;
        }
        s.hash()
    };
    assert_eq!(run(), run());
}

#[test]
fn a_strangers_payment_is_not_shown() {
    let mut w = beaten();
    mines(&mut w.s, w.b[1], 2);
    let (s, _) = agree(&w.s, &[], pays(20, iron(1)));
    for (p, seen) in [(A, 1), (B, 1), (C, 0)] {
        assert_eq!(
            player_view(&s, p).diplomacy.concessions.len(),
            seen,
            "{p:?}"
        );
    }
}

fn armies(s: &mut GameState, each: &[(PlayerId, i32)]) {
    for (i, (p, n)) in each.iter().enumerate() {
        // C's stay out of sight of the others.
        let (x0, y0) = if *p == C { (23, 21) } else { (8, 18) };
        for x in 0..*n {
            let at = Hex::from_offset(x0 + x, y0 + (i % 3) as i32);
            spawn_unit(s, *p, UnitKind::Tank, at);
        }
    }
}

fn earned(s: &GameState, p: PlayerId) -> Vec<Conquest> {
    let all = s.diplomacy.as_ref().unwrap().limited.conquests.iter();
    all.filter(|c| c.team == s.team_of(p)).cloned().collect()
}

#[test]
fn the_forecast_is_the_result() {
    let mut w = beaten();
    armies(&mut w.s, &[(A, 5), (B, 2), (C, 4)]);
    for (p, power) in [(A, 60), (B, 30), (C, 45)] {
        w.s.player_mut(p).power_history = vec![power; 3];
    }
    let each = |gold_per_turn| pays(0, None).map(|c| Concession { gold_per_turn, ..c });
    let pay = [(pays(100, None), 100), (each(5), 100), (each(7), 200)];
    let keep = [vec![], vec![w.b[1]], w.b[1..3].to_vec()];
    for (keep, (pay, usual_points)) in keep.iter().flat_map(|k| pay.map(|p| (k, p))) {
        // One city handed back carries 5 Gold a turn at most.
        if keep.len() == 2 && usual_points == 200 {
            continue;
        }
        let (s, _) = turn(&w.s, &[(A, offer(&w.s, B, keep, pay))]);
        let limited = player_view(&s, A).diplomacy.limited.clone().unwrap();
        let named = keep.iter().copied().collect();
        let usual = pay.unwrap().points();
        let (ta, tb) = (s.team_of(A), s.team_of(B));
        let f = limited.forecast(tb, ta, A, &named, usual, false).unwrap();
        assert!(!f.estimate);
        let (s, events) = turn(&s, &[(B, answer(&s, true))]);
        let got = &earned(&s, A)[0];
        assert_eq!((got.points, got.weight), (f.points, f.position.weight));
        assert_eq!(
            (got.cities, got.payments),
            (400 * keep.len() as i32, usual_points)
        );
        assert_eq!(limited_wars::conquest_points(&s, ta), f.after);
        let told = events.iter().any(|e| {
            matches!(e, Event::ConquestsCounted { team, position, total, .. }
                if (*team, *position, *total) == (ta, f.position, f.after))
        });
        assert!(told);
    }
}

#[test]
fn what_was_earned_never_changes_with_the_army() {
    let mut w = beaten();
    armies(&mut w.s, &[(A, 3), (B, 3), (C, 3)]);
    let (mut s, _) = agree(&w.s, &[w.b[1]], None);
    let first = earned(&s, A);
    armies(&mut s, &[(A, 9)]);
    s.player_mut(A).power_history = vec![900; 5];
    let (s, _) = turn(&s, &[]);
    assert_eq!(earned(&s, A), first);
    let mut poor = s.clone();
    poor.units.clear();
    let (poor, _) = turn(&poor, &[]);
    assert_eq!(earned(&poor, A), first);
}

#[test]
fn an_empire_the_winner_has_not_met_changes_neither_forecast_nor_result() {
    let mut w = beaten();
    armies(&mut w.s, &[(A, 3), (B, 3), (C, 3)]);
    let (ta, tb) = (w.s.team_of(A), w.s.team_of(B));
    w.s.diplomacy.as_mut().unwrap().contacts = Some([pair(ta, tb)].into());
    let mut strong = w.s.clone();
    armies(&mut strong, &[(C, 12)]);
    strong.player_mut(C).power_history = vec![700; 4];
    let run = |s: &GameState| {
        let l = player_view(s, A).diplomacy.limited.clone().unwrap();
        assert!(l.standings.iter().all(|r| r.player != C));
        let named = [w.b[1]].into();
        let f = l.forecast(tb, ta, A, &named, 0, true).unwrap();
        (f, earned(&agree(s, &[w.b[1]], None).0, A))
    };
    assert_eq!(run(&w.s), run(&strong));
    // One it has met does.
    w.s.diplomacy.as_mut().unwrap().contacts = None;
    strong.diplomacy.as_mut().unwrap().contacts = None;
    let weight = |s: &GameState| earned(&agree(s, &[w.b[1]], None).0, A)[0].weight;
    assert!(weight(&strong) < weight(&w.s));
}

#[test]
fn two_peaces_on_one_turn_are_weighed_together_and_only_the_winner_is_told() {
    let mut w = beaten();
    war(&mut w.s, A, C);
    let far = add_city(&mut w.s, C, Hex::from_offset(26, 10), 4);
    take(&mut w.s, far, A);
    armies(&mut w.s, &[(A, 4), (B, 4), (C, 4)]);
    let offers = [
        (A, offer(&w.s, B, &w.b[1..2], pays(50, None))),
        (A, offer(&w.s, C, &[far], None)),
    ];
    let (s, _) = turn(&w.s, &offers);
    let sign = |p: PlayerId| {
        let open = &s.diplomacy.as_ref().unwrap().proposals;
        let to = open.iter().find(|o| o.to == s.team_of(p)).unwrap();
        Order::RespondToProposal {
            proposal: to.id,
            accept: true,
            explanation: None,
        }
    };
    let views = [A, B, C].map(|p| player_view(&s, p));
    let (next, events) = turn(&s, &[(B, sign(B)), (C, sign(C))]);
    let got = earned(&next, A);
    assert_eq!(got.len(), 1, "one weight for the turn");
    assert_eq!((got[0].cities, got[0].payments), (800, 100));
    // Of the turn just played, with the cities as both Peaces leave them.
    let mut rows = crate::position::known(&s, s.team_of(A));
    for r in &mut rows {
        r.cities = crate::position::legal_cities(&next, r.player);
    }
    let weight = crate::position::position(&rows, s.team_of(A)).weight;
    assert_eq!(got[0].weight, weight);
    assert_eq!(got[0].points, 900 * weight / 100);
    // A: two of its own and two more, of eight.
    let rows = crate::position::known(&next, next.team_of(A));
    let cities: Vec<i32> = rows.iter().map(|r| r.cities).collect();
    assert_eq!(cities, [4, 3, 1]);
    for (p, before) in [A, B, C].into_iter().zip(&views) {
        let after = player_view(&next, p);
        let seen = crate::event_visibility::visible_events(&events, before, &after);
        let counted = seen
            .iter()
            .any(|e| format!("{e:?}").contains("ConquestsCounted"));
        assert_eq!(counted, p == A);
    }
}

#[test]
fn a_leader_is_feared_more_and_a_small_empire_less_for_the_same_city() {
    let weight = |strong: PlayerId| {
        let mut w = beaten();
        armies(&mut w.s, &[(A, 2), (B, 2), (C, 2), (strong, 6)]);
        for p in [A, B, C] {
            let power = if p == strong { 120 } else { 30 };
            w.s.player_mut(p).power_history = vec![power; 3];
        }
        earned(&agree(&w.s, &[w.b[1]], None).0, A)[0].weight
    };
    assert!(weight(A) > 100, "{}", weight(A));
    assert!(weight(C) < 100, "{}", weight(C));
}

/// Cities razed on one turn are one act: the weight counts them all gone, whoever owned them.
#[test]
fn cities_razed_on_one_turn_are_weighed_together() {
    let mut w = beaten();
    war(&mut w.s, A, C);
    let far = add_city(&mut w.s, C, Hex::from_offset(26, 10), 1);
    take(&mut w.s, far, A);
    armies(&mut w.s, &[(A, 4), (B, 4), (C, 4)]);
    let mut burn = vec![w.b[1], w.b[2], far];
    let razed = |cities: &[CityId]| {
        let mut s = w.s.clone();
        for c in cities {
            let c = s.cities.get_mut(c).unwrap();
            (c.population, c.razing) = (1, true);
        }
        let (next, _) = turn(&s, &[]);
        assert!(cities.iter().all(|c| !next.cities.contains_key(c)));
        let mut rows = crate::position::known(&s, s.team_of(A));
        for r in &mut rows {
            r.cities = crate::position::legal_cities(&next, r.player);
        }
        let got = earned(&next, A);
        assert_eq!(got.len(), 1, "one entry for the turn");
        let weight = crate::position::position(&rows, s.team_of(A)).weight;
        assert_eq!(
            (got[0].cities, got[0].weight),
            (400 * cities.len() as i32, weight)
        );
        assert_eq!(got[0].points, got[0].cities * weight / 100);
        weight
    };
    let all = razed(&burn);
    burn.truncate(1);
    assert!(all > razed(&burn), "fewer cities are left to the others");
}

/// A holds two of B's towns and C one of A's, all three at War two by two. B pays A, and A pays C.
fn two_debts(b_pays: Concession, a_pays: Concession) -> World {
    let mut w = beaten();
    war(&mut w.s, A, C);
    let lost = w.a[1];
    w.s.units.clear();
    take(&mut w.s, lost, C);
    let gold = w.s.player(A).gold;
    w.s.player_mut(A).gold = 200;
    stock(&mut w.s, A, &[(IRON, 100)]);
    let orders = [
        (A, offer(&w.s, B, &[], Some(b_pays))),
        (A, offer(&w.s, C, &[], Some(a_pays))),
    ];
    w.s = turn(&w.s, &orders).0;
    w.s.player_mut(A).gold = gold;
    stock(&mut w.s, A, &[]);
    w
}

/// B and C sign what A offered them, on the same turn.
fn both_sign(s: &GameState) -> GameState {
    let open = &s.diplomacy.as_ref().unwrap().proposals;
    assert!(
        open[0].id < open[1].id && open[0].to == s.team_of(B),
        "B's first"
    );
    let sign = |p: PlayerId| {
        let of = open.iter().find(|o| o.to == s.team_of(p)).unwrap();
        let proposal = of.id;
        (
            p,
            Order::RespondToProposal {
                proposal,
                accept: true,
                explanation: None,
            },
        )
    };
    reload(&turn(s, &[sign(B), sign(C)]).0)
}

#[test]
fn what_one_peace_pays_never_funds_another_on_the_same_turn() {
    let owes = |c: Option<Concession>| Concession {
        payer: A,
        recipient: C,
        ..c.unwrap()
    };
    // Iron at once for Iron at once, and Gold for Gold: A has nothing of its own.
    for (first, second) in [
        (lump(0, 40), owes(lump(0, 30))),
        (pays(100, None), owes(pays(90, None))),
    ] {
        let w = two_debts(first.unwrap(), second);
        let s = both_sign(&w.s);
        assert!(!at_war(&s, A, B));
        assert!(at_war(&s, A, C), "{second:?} was not A's to pay");
        assert_eq!(records(&s).len(), 1);
        // With its own means it pays, whatever arrives.
        let mut own = w.s.clone();
        own.player_mut(A).gold = 90;
        stock(&mut own, A, &[(IRON, 30)]);
        let s = both_sign(&own);
        assert!(!at_war(&s, A, C));
        assert_eq!(records(&s).len(), 2);
    }
    // Iron at once does not pay what A owes C that turn. The next turn it is A's own.
    let mut s = chain(4);
    s.diplomacy.as_mut().unwrap().concessions.remove(0);
    let town = s.cities.values().find(|c| c.owner == B && !c.is_capital);
    let town = town.unwrap().id;
    war(&mut s, A, B);
    take(&mut s, town, A);
    stock(&mut s, B, &[(IRON, 40)]);
    let (mut s, _) = turn(&s, &[(A, offer(&s, B, &[], lump(0, 40)))]);
    stock(&mut s, A, &[]);
    let got = |s: &GameState| iron_of(s, C);
    let before = got(&s);
    let (s, _) = turn(&s, &[(B, answer(&s, true))]);
    assert_eq!((iron_of(&s, A), got(&s)), (40, before));
    let (s, _) = turn(&s, &[]);
    assert_eq!((iron_of(&s, A), got(&s)), (37, before + 3));
}

#[test]
fn a_payment_that_does_not_fit_is_refused_or_cut_to_the_room_there_is() {
    let full = crate::validation::MAX_STORED;
    let rich = crate::validation::MAX_GOLD;
    // Signed: all of it or nothing.
    let w = beaten();
    let (open, _) = turn(&w.s, &[(A, offer(&w.s, B, &[], lump(0, 40)))]);
    let sign = answer(&open, true);
    for (room, fits) in [(39, false), (40, true)] {
        let mut s = open.clone();
        stock(&mut s, A, &[(IRON, full - room)]);
        assert_eq!(
            validate_orders(&s, B, std::slice::from_ref(&sign)).is_empty(),
            fits
        );
        let (s, _) = resolve_turn(&s, &[(B, vec![sign.clone()])].into());
        assert_eq!(!at_war(&s, A, B), fits);
        assert_eq!(iron_of(&s, B), if fits { 160 } else { 200 });
        reload(&s);
    }
    let mut s = w.s.clone();
    s.player_mut(A).gold = rich - 10;
    assert!(refused(&s, A, offer(&s, B, &[], pays(50, None))).contains("room for only 10"));
    // Imposed: what fits, and the record and the points say so.
    let mut w = overrun();
    stock(&mut w.s, A, &[(IRON, full - 1)]);
    let (s, _) = turn(&w.s, &[(A, impose(&w.s, &[], lump(0, 40)))]);
    assert_eq!((iron_of(&s, A), iron_of(&s, B)), (full, 199));
    assert_eq!(records(&s)[0].paid, [1]);
    assert_eq!(points_of(&s, A), concessions::POINTS);
    reload(&s);
    w.s.player_mut(A).gold = rich;
    let (s, _) = turn(&w.s, &[(A, impose(&w.s, &[], pays(100, None)))]);
    let paid = records(&s)[0].gold_paid;
    assert!((0..100).contains(&paid) && !at_war(&s, A, B));
    assert!(s.player(A).gold <= rich);
    reload(&s);
}

/// While a turn settles its treaties they are out of the state. A friend's army on a deposit is
/// still no enemy's, so what the deposit pays keeps the stock free.
#[test]
fn a_friends_army_on_a_deposit_keeps_nothing_back() {
    let mut w = beaten();
    mines(&mut w.s, w.b[0], 2);
    let at = w.s.map.tiles.iter().position(|t| t.resource.is_some());
    let at = w.s.map.hex_at(at.unwrap());
    let owed = Record {
        gold_each: Vec::new(),
        proposal: crate::diplomacy::ProposalId(900),
        war: None,
        signed_turn: 0,
        terms: Concession {
            recipient: C,
            ..pays(0, iron(2)).unwrap()
        },
        returned: vec![w.b[1]],
        imposed: false,
        gold_paid: 0,
        paid: vec![2],
        ended: None,
    };
    w.s.diplomacy.as_mut().unwrap().concessions.push(owed);
    let signed = |s: &GameState| {
        let mut s = s.clone();
        stock(&mut s, B, &[(IRON, 100)]);
        let (mut s, _) = turn(&s, &[(A, offer(&s, B, &[], lump(0, 40)))]);
        stock(&mut s, B, &[(IRON, 40)]);
        let sign = vec![answer(&s, true)];
        !at_war(&resolve_turn(&s, &[(B, sign)].into()).0, A, B)
    };
    assert!(signed(&w.s));
    let unit = spawn_unit(&mut w.s, C, UnitKind::Spearman, at);
    assert!(signed(&w.s), "C is at Peace with B");
    w.s.units.remove(&unit);
    spawn_unit(&mut w.s, A, UnitKind::Spearman, at);
    assert!(
        !signed(&w.s),
        "A's army stops the deposit, so the stock must pay C"
    );
}

/// The outlook of both sides matches what then happens: payments end, and so do deposits.
#[test]
fn the_outlook_ends_payments_when_the_agreement_does() {
    let mut w = beaten();
    mines(&mut w.s, w.b[0], 2);
    for tile in &mut w.s.map.tiles {
        if let Some(ground) = crate::resources::ground(tile) {
            tile.dug = ground.left - 6;
        }
    }
    let owed = Record {
        proposal: crate::diplomacy::ProposalId(900),
        war: None,
        signed_turn: 0,
        terms: Concession {
            recipient: C,
            ..pays(0, iron(1)).unwrap()
        },
        returned: vec![w.b[1]],
        imposed: false,
        gold_paid: 0,
        gold_each: Vec::new(),
        paid: vec![1; TURNS as usize - 2],
        ended: None,
    };
    w.s.diplomacy.as_mut().unwrap().concessions.push(owed);
    let coming = |p| {
        let rows = crate::stockpile::views(&w.s, p);
        let row = rows.into_iter().find(|row| row.kind == IRON);
        row.unwrap().coming
    };
    let (payer, recipient) = (coming(B), coming(C));
    assert_eq!((payer[0], payer[59]), (1, 10), "twelve dug, two paid");
    assert_eq!((recipient[0], recipient[59]), (1, 2));
    let start = [held(w.s.player(B), IRON), held(w.s.player(C), IRON)];
    let mut s = w.s.clone();
    for t in 0..10 {
        s = turn(&s, &[]).0;
        let now = [held(s.player(B), IRON), held(s.player(C), IRON)];
        let expected = [start[0] + payer[t], start[1] + recipient[t]];
        assert_eq!(now, expected, "after {} turns", t + 1);
    }
}

/// What a payer can spend after each turn matches its outlook: a payment takes no more than there is,
/// and what is set aside for it counts once.
#[test]
fn the_outlook_of_a_payer_matches_what_it_can_spend() {
    // The Iron held, what the mine has left, the Iron owed a turn and the turns still to pay.
    for (stock, ground, rate, left, ready) in [
        (2, 3, 2, 20, None),
        (9, 3, 2, 1, Some(3)),
        (9, 5, 2, 1, Some(3)),
        (12, 40, 2, 3, Some(0)),
        (0, 4, 1, 2, None),
    ] {
        let mut w = beaten();
        mines(&mut w.s, w.b[0], 1);
        for tile in &mut w.s.map.tiles {
            if let Some(there) = crate::resources::ground(tile) {
                tile.dug = there.left - ground;
            }
        }
        w.s.player_mut(B).stock = [(IRON, stock)].into_iter().collect();
        let owed = Record {
            proposal: crate::diplomacy::ProposalId(900),
            war: None,
            signed_turn: 0,
            terms: Concession {
                recipient: C,
                ..pays(0, iron(rate)).unwrap()
            },
            returned: vec![w.b[1]],
            imposed: false,
            gold_paid: 0,
            gold_each: Vec::new(),
            paid: vec![rate; TURNS as usize - left],
            ended: None,
        };
        w.s.diplomacy.as_mut().unwrap().concessions.push(owed);
        let free = |s: &GameState| crate::stockpile::free(s, B, IRON, None);
        let rows = crate::stockpile::views(&w.s, B);
        let coming = &rows.iter().find(|row| row.kind == IRON).unwrap().coming;
        let case = format!("{stock} held, {ground} left, {rate} a turn for {left} turns");
        if ready.is_some() {
            let turns = crate::stockpile::turns_to(coming, 10 - free(&w.s));
            assert_eq!(turns, ready, "{case}");
        }
        let mut s = w.s.clone();
        for (t, coming) in coming.iter().enumerate().take(8) {
            s = turn(&s, &[]).0;
            assert_eq!(free(&s), free(&w.s) + coming, "{case}: turn {}", t + 1);
        }
    }
}

/// The same Iron can't be bought with, sold and paid on one turn.
#[test]
fn spending_on_the_same_turn_never_pays_twice() {
    let cost = crate::industry::SMALL_COST;
    let mut w = beaten();
    mines(&mut w.s, w.b[1], 4);
    let old = |t: &TechId| crate::eras::era_of_tech(*t) <= 2;
    for t in crate::eras::standard_techs().filter(old) {
        w.s.player_mut(B).techs.insert(t);
    }
    let (mut s, _) = agree(&w.s, &[], pays(0, iron(4)));
    exhaust(&mut s);
    s.units.clear();
    s.player_mut(B).gold = 5_000;
    let item = iron_build(&s);
    let buys = |cities: &[usize]| -> Vec<Order> {
        let buy = |i: &usize| Order::BuyItem {
            city: w.b[*i],
            item,
        };
        cities.iter().map(buy).collect()
    };
    let at = s.cities[&w.b[0]].pos;
    let siege = spawn_unit(&mut s, B, UnitKind::Spearman, at);
    let siege = Order::UpgradeSiege { unit: siege };
    let sale = Order::ProposeTreaty {
        to: s.team_of(C),
        kind: TreatyKind::Trade,
        gold: 0,
        gold_per_turn: 0,
        food_per_turn: 0,
        resources: vec![ResourceTerm {
            resource: SupplyKind::Iron,
            amount: cost,
        }],
    };
    // Two uses and the payment: two uses pass, a third doesn't, and A still gets its four.
    stock(&mut s, B, &[(IRON, 2 * cost + 4)]);
    let mut list = buys(&[0]);
    list.push(siege);
    let had = iron_of(&s, A);
    let (next, _) = turn(&s, &[(B, list[0].clone()), (B, list[1].clone())]);
    assert_eq!((iron_of(&next, B), iron_of(&next, A)), (0, had + 4));
    // One short: one use fails or is refused, and the payment is whole.
    stock(&mut s, B, &[(IRON, 2 * cost + 3)]);
    let (next, _) = resolve_turn(&s, &[(B, list)].into());
    assert_eq!((iron_of(&next, B), iron_of(&next, A)), (cost - 1, had + 4));
    // Nor can what is due be sold.
    stock(&mut s, B, &[(IRON, cost + 3)]);
    let sold = refused(&s, B, sale);
    assert!(!sold.is_empty());
    // A signed payment at once, and a purchase that uses up what it needs: the Peace is off whole.
    w.s.player_mut(B).gold = 5_000;
    stock(&mut w.s, B, &[(IRON, 40)]);
    let (s, _) = turn(&w.s, &[(A, offer(&w.s, B, &[], lump(0, 40)))]);
    let item = iron_build(&s);
    let buy = Order::BuyItem { city: w.b[0], item };
    let (s, _) = resolve_turn(&s, &[(B, vec![answer(&s, true), buy])].into());
    let left = iron_of(&s, B);
    assert!((at_war(&s, A, B) && left >= 30) || (!at_war(&s, A, B) && left < cost));
    assert_eq!(
        left + iron_of(&s, A) + if at_war(&s, A, B) { cost } else { 0 },
        40
    );
}

/// Nobody pays Byzantium once Constantinople falls, or is paid by it, and the other side is told.
#[test]
fn the_fall_of_constantinople_ends_its_payments() {
    for (payer, recipient) in [(B, C), (C, B)] {
        let mut w = falling_byzantium();
        w.s.setup.deals = true;
        let peace = pair(w.s.team_of(B), w.s.team_of(C));
        let d = w.s.diplomacy.as_mut().unwrap();
        let r = d.relations.iter_mut().find(|r| (r.a, r.b) == peace);
        r.unwrap().state = RelationState::Peace;
        d.limited.tolls.retain(|t| (t.a, t.b) != peace);
        for p in [A, B, C] {
            w.s.player_mut(p).techs.insert(TechId::IronWorking);
            stock(&mut w.s, p, &[(IRON, 40)]);
        }
        let mut running = chain(3).diplomacy.unwrap().concessions.remove(0);
        (running.terms.payer, running.terms.recipient) = (payer, recipient);
        running.paid = vec![3; 5];
        w.s.diplomacy.as_mut().unwrap().concessions = vec![running];
        assert_eq!(concessions::reserve(&w.s, payer, IRON), 3);
        let (s, events) = turn(&w.s, &[]);
        assert!(!s.player(B).alive);
        let told = |e: &Event| {
            matches!(e, Event::ConcessionCancelled { from, to, left, fallen: Some(B), .. }
                if (*from, *to, *left) == (payer, recipient, TURNS - 5))
        };
        assert_eq!(events.iter().filter(|e| told(e)).count(), 1);
        let see = |s: &GameState| crate::event_visibility::event_visibility_view(s, C);
        let news = crate::event_visibility::visible_events(&events, &see(&w.s), &see(&s));
        let c_told = news.iter().filter_map(|e| e.as_event()).any(told);
        assert!(c_told, "C is told");
        assert_eq!(delivered(&events).count(), 0);
        assert_eq!((records(&s)[0].left(), records(&s)[0].received()), (0, 15));
        // Nothing moved, and nothing stays set aside.
        assert_eq!(iron_of(&s, C), 40);
        assert_eq!(concessions::reserve(&s, C, IRON), 0);
        reload(&s);
    }
}

/// A Peace nobody has signed when Constantinople falls takes nothing, and frees what it promised.
#[test]
fn an_offer_to_pay_byzantium_dies_with_it() {
    for signs in [false, true] {
        let mut w = beaten_in(falling_byzantium());
        for c in w.b[1..].iter() {
            let c = w.s.cities.get_mut(c).unwrap();
            (c.owner, c.occupied_from) = (B, None);
        }
        // Byzantium holds a town of C's, who offers Gold and Iron for it.
        let town = add_city(&mut w.s, C, Hex::from_offset(26, 12), 3);
        take(&mut w.s, town, B);
        w.s.player_mut(C).gold = 300;
        stock(&mut w.s, C, &[(IRON, 40)]);
        // The army waits a turn before it takes Constantinople.
        let goto = |s: &mut GameState, to: Option<Hex>| {
            let at = s.cities[&w.b[0]].pos;
            let army = |u: &&mut crate::state::Unit| u.owner == A && u.pos.distance(at) == 1;
            s.units.values_mut().find(army).unwrap().goto = to;
        };
        goto(&mut w.s, None);
        let terms = Concession {
            payer: C,
            recipient: B,
            ..lump(100, 20).unwrap()
        };
        let (mut s, _) = turn(&w.s, &[(C, offer(&w.s, B, &[], Some(terms)))]);
        let gold = s.player(C).gold;
        assert_eq!(concessions::uncommitted_gold(&s, C), gold - 100);
        let at = s.cities[&w.b[0]].pos;
        goto(&mut s, Some(at));
        s.cities.get_mut(&w.b[0]).unwrap().hp = 0;
        let orders: Vec<_> = signs.then(|| (B, answer(&s, true))).into_iter().collect();
        let (s, events) = turn(&s, &orders);
        assert!(!s.player(B).alive);
        assert!(s.diplomacy.as_ref().unwrap().proposals.is_empty());
        assert!(records(&s).is_empty() && delivered(&events).count() == 0);
        assert!(s.player(C).gold >= gold, "no Gold left C");
        assert_eq!(concessions::uncommitted_gold(&s, C), s.player(C).gold);
        assert_eq!(iron_of(&s, C), 40);
        let town = &s.cities[&town];
        assert_eq!((town.owner, town.occupied_from), (C, None), "it goes home");
        assert_eq!(usual(&s, s.team_of(B)), 0);
        reload(&s);
    }
}
