//! What a beaten empire pays for its cities (issue 4506, `crate::concessions`).
use super::*;
use crate::concessions::{self, Concession, Record, TURNS, points};
use crate::diplomacy::ResourceTerm;
use crate::industry::SupplyKind;
use crate::resources::Resource;
use crate::rules::test_support::stock;
use crate::stockpile::held;
use crate::validation::check_state;

const IRON: SupplyKind = SupplyKind::Iron;

/// A holds B's three towns; both know Iron, B has 400 Gold and 200 Iron.
fn beaten() -> World {
    beaten_in(world())
}

fn beaten_in(mut w: World) -> World {
    for p in [A, B, C] {
        w.s.player_mut(p).techs.insert(TechId::IronWorking);
        w.s.player_mut(p).gold = 0;
    }
    w.s.player_mut(B).gold = 400;
    stock(&mut w.s, B, &[(IRON, 200)]);
    for c in w.b[1..].to_vec() {
        take(&mut w.s, c, A);
    }
    w
}

/// `n` Iron deposits in `city`'s land, unworked.
fn deposits(s: &mut GameState, city: CityId, n: usize) {
    let at = s.cities[&city].pos;
    let mut ring: Vec<Hex> = at.within(1).into_iter().filter(|h| *h != at).collect();
    ring.sort();
    for h in ring.into_iter().take(n) {
        s.map.get_mut(h).unwrap().resource = Some(Resource::Iron);
    }
}

fn iron(amount: i32) -> Option<ResourceTerm> {
    Some(ResourceTerm {
        resource: Resource::Iron,
        amount,
    })
}

fn pays(gold: i32, resource: Option<ResourceTerm>) -> Option<Concession> {
    Some(Concession {
        payer: B,
        recipient: A,
        gold,
        resource,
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
    limited_wars::conquest_points(s, s.team_of(p))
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
    deposits(&mut w.s, w.b[1], 3);
    let (before, _) = turn(&w.s, &[(A, offer(&w.s, B, &[], pays(250, iron(3))))]);
    let gold = [A, B].map(|p| before.player(p).gold);
    let (mut s, events) = turn(&before, &[(B, answer(&before, true))]);
    assert!(!at_war(&s, A, B));
    for c in &w.b {
        assert_eq!((s.cities[c].owner, s.cities[c].occupied_from), (B, None));
    }
    let moved = events.iter().any(|e| {
        matches!(e, Event::ConcessionDelivered { paid: 3, due: 3, left, from, to, .. }
            if (*from, *to, *left) == (B, A, TURNS - 1))
    });
    assert!(moved, "the first delivery comes with the Peace: {events:?}");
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
        assert_eq!(iron_of(&s, B), 200 - 3 * n.min(TURNS) as i32);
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
    for ((gold, rate), want) in [
        ((0, 0), 0),
        ((1, 0), 1),
        ((200, 0), 1),
        ((201, 0), 2),
        ((0, 1), 1),
        ((0, 2), 1),
        ((0, 3), 2),
        ((1, 1), 2),
        ((999, 40), 2),
    ] {
        assert_eq!(points(gold, rate), want, "{gold} Gold and {rate} a turn");
    }
    let six = |gold, rate| 6 * points(gold, rate);
    assert!(six(200, 0) < 2 * limited_wars::CITY_POINTS);
    assert_eq!(six(999, 4), limited_wars::CONQUEST_TARGET);
}

#[test]
fn one_city_kept_and_one_returned_for_four_a_turn() {
    let mut w = world();
    w.s.player_mut(A).techs.insert(TechId::IronWorking);
    w.s.player_mut(B).techs.insert(TechId::IronWorking);
    stock(&mut w.s, B, &[(IRON, 200)]);
    take(&mut w.s, w.b[1], A);
    take(&mut w.s, w.b[2], A);
    let keep = [w.b[1]];
    let ask = |s: &GameState, n| validate_orders(s, A, &[offer(s, B, &keep, pays(0, iron(n)))]);
    // Four deposits in the city kept give nothing: B no longer owns them.
    let mut only_kept = w.s.clone();
    deposits(&mut only_kept, w.b[1], 4);
    assert_eq!(ask(&only_kept, 1).len(), 1);
    // The same four in a town never taken give four, whatever is in the one returned.
    let mut never_taken = w.s.clone();
    deposits(&mut never_taken, w.b[3], 4);
    assert!(ask(&never_taken, 4).is_empty());
    assert_eq!(ask(&never_taken, 5).len(), 1);
    let (s, _) = agree(&never_taken, &keep, pays(0, iron(4)));
    assert_eq!(iron_of(&s, A), 4);
    assert_eq!(points_of(&s, A), limited_wars::CITY_POINTS + 2);
    // More deposits don't lift the limit of four for each city returned.
    let mut rich = never_taken.clone();
    deposits(&mut rich, w.b[2], 6);
    assert!(ask(&rich, 4).is_empty());
    assert_eq!(ask(&rich, 5).len(), 1);
}

#[test]
fn only_deposits_both_know_count_less_what_is_already_promised() {
    let mut w = beaten();
    deposits(&mut w.s, w.b[0], 4);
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
    unseen.player_mut(A).explored = Default::default();
    for c in w.b.iter().chain(&w.a) {
        let i = unseen.map.index(unseen.cities[c].pos).unwrap();
        unseen.player_mut(A).explored.set(i);
    }
    assert_eq!(ask(&unseen, 1).len(), 1, "A never saw the deposits");

    // B already owes C three of the eight.
    let mut owing = w.s.clone();
    owing.diplomacy.as_mut().unwrap().concessions.push(Record {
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
            payer,
            recipient,
            gold,
            resource: None,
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
        deposits(&mut w.s, w.b[1], 2);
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
    deposits(&mut w.s, w.b[1], 6);
    let said = refused(&w.s, A, impose(&w.s, &[], pays(401, None)));
    assert!(said.contains("400"), "{said}");
    let keep = &w.b[1..];
    refused(&w.s, A, impose(&w.s, keep, pays(101, None)));
    // Half of 400, though four cities would allow 400.
    let (s, _) = turn(&w.s, &[(A, impose(&w.s, &[], pays(400, iron(6))))]);
    let r = &records(&s)[0];
    assert!(r.imposed);
    assert!((195..=205).contains(&r.gold_paid), "{}", r.gold_paid);
    assert_eq!((r.received(), points_of(&s, A)), (6, 2));
    // One city back: a hundred, however rich.
    w.s.player_mut(B).gold = 2_000;
    let (s, _) = turn(&w.s, &[(A, impose(&w.s, keep, pays(100, None)))]);
    assert_eq!(records(&s)[0].gold_paid, 100);
    // B's own terms are not A's to dictate the other way round.
    let own = Some(Concession {
        payer: A,
        recipient: B,
        gold: 10,
        resource: None,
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

/// The War's Peace is due at the end of this turn.
fn on_its_last_turn(s: &mut GameState) {
    let claims = limited_wars::occupations(s, s.team_of(A), s.team_of(B));
    let (ends_turn, tired) = (s.turn, s.team_of(B));
    toll(s, A, B).countdown = Some(Countdown {
        ends_turn,
        tired,
        held: claims,
    });
}

#[test]
fn an_unsigned_offer_for_payment_gives_nothing_back() {
    for (pay, kept) in [(pays(50, None), true), (None, false)] {
        let w = beaten();
        let (mut s, _) = turn(&w.s, &[(A, offer(&w.s, B, &[], pay))]);
        s.turn += 1;
        on_its_last_turn(&mut s);
        let front = player_view(&s, A).diplomacy.limited.clone().unwrap().wars[0].clone();
        let told: Vec<bool> = front.cities.iter().map(|c| c.kept).collect();
        assert_eq!(told, [kept; 3], "the forecast");
        let (s, _) = turn(&s, &[]);
        assert!(!at_war(&s, A, B));
        for c in &w.b[1..] {
            assert_eq!(s.cities[c].owner, if kept { A } else { B }, "{pay:?}");
        }
        assert!(records(&s).is_empty(), "expiry creates no payment");
    }
}

#[test]
fn an_imposed_payment_outranks_the_open_offer_on_the_last_turn() {
    let w = overrun();
    let (mut s, _) = turn(&w.s, &[(B, offer(&w.s, A, &[], None))]);
    on_its_last_turn(&mut s);
    s.player_mut(B).gold = 100;
    let (s, _) = turn(&s, &[(A, impose(&s, &[], pays(400, None)))]);
    assert!(!at_war(&s, A, B));
    assert!((45..=55).contains(&records(&s)[0].gold_paid));
}

#[test]
fn a_short_turn_is_never_made_up_and_a_better_one_pays_again() {
    let mut w = beaten();
    deposits(&mut w.s, w.b[1], 4);
    stock(&mut w.s, B, &[(IRON, 5)]);
    let (mut s, _) = agree(&w.s, &[], pays(0, iron(4)));
    let mut paid = vec![records(&s)[0].paid.clone()];
    for n in 0..3 {
        if n == 2 {
            stock(&mut s, B, &[(IRON, 50)]);
        }
        s = reload(&turn(&s, &[]).0);
        paid.push(records(&s)[0].paid.clone());
    }
    assert_eq!(paid[3], [4, 1, 0, 4]);
    assert_eq!(iron_of(&s, A), 9);
    assert_eq!(
        iron_of(&s, B),
        46,
        "nothing is owed for the turns it was short"
    );
    assert_eq!(records(&s)[0].left(), TURNS - 4);
}

#[test]
fn iron_set_aside_for_a_build_is_not_paid_away() {
    let mut w = beaten();
    deposits(&mut w.s, w.b[1], 4);
    let capital = w.b[0];
    let c = w.s.cities.get_mut(&capital).unwrap();
    c.producing = Some(ProductionItem::Unit {
        unit: UnitKind::Swordsman,
    });
    stock(&mut w.s, B, &[(IRON, crate::stockpile::COST + 3)]);
    let free = crate::stockpile::free(&w.s, B, IRON, None);
    let (s, _) = agree(&w.s, &[], pays(0, iron(4)));
    assert!(iron_of(&s, B) >= crate::stockpile::COST + 3 - free);
    assert_eq!(records(&s)[0].paid[0], free.min(4));
}

/// Two agreements running: B pays A, and A pays C.
fn chain(first: i32) -> GameState {
    let mut w = world();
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
        proposal: crate::diplomacy::ProposalId(id),
        war: None,
        signed_turn: 0,
        terms: Concession {
            payer,
            recipient,
            gold: 0,
            resource: iron(amount),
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

#[test]
fn war_between_the_two_ends_it_and_a_war_elsewhere_does_not() {
    let mut w = beaten();
    deposits(&mut w.s, w.b[1], 2);
    let (mut s, _) = agree(&w.s, &[], pays(0, iron(2)));
    war(&mut s, B, C);
    let (mut s, _) = turn(&s, &[]);
    assert_eq!(records(&s)[0].received(), 4);
    war(&mut s, A, B);
    let had = iron_of(&s, A);
    let (s, events) = turn(&s, &[]);
    assert_eq!(iron_of(&s, A), had);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::ConcessionCancelled { left, .. } if *left == TURNS - 2))
    );
    assert_eq!((records(&s)[0].left(), records(&s)[0].received()), (0, 4));
}

#[test]
fn it_ends_with_the_empire_and_no_teammate_pays_for_it() {
    let mut s = chain(4);
    stock(&mut s, B, &[(IRON, 40)]);
    s.player_mut(B).alive = false;
    let (s, events) = turn(&s, &[]);
    assert_eq!(iron_of(&s, A), 0);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::ConcessionCancelled { from, .. } if *from == B))
    );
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
    deposits(&mut w.s, w.b[0], 3);
    let to = |s: &GameState, who: PlayerId, gold, rate| {
        let c = Concession {
            payer: B,
            recipient: who,
            gold,
            resource: (rate > 0).then(|| iron(rate).unwrap()),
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
    deposits(&mut w.s, w.b[1], 1);
    let partners = &player_view(&w.s, A).diplomacy.commercial_partners;
    assert!(!partners.contains(&B), "no road joins them");
    let (s, _) = agree(&w.s, &[], pays(20, iron(1)));
    assert_eq!(iron_of(&s, A), 1);
}

#[test]
fn the_same_orders_give_the_same_turns() {
    let mut w = beaten();
    deposits(&mut w.s, w.b[1], 3);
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
    deposits(&mut w.s, w.b[1], 1);
    let (s, _) = agree(&w.s, &[], pays(20, iron(1)));
    for (p, seen) in [(A, 1), (B, 1), (C, 0)] {
        assert_eq!(
            player_view(&s, p).diplomacy.concessions.len(),
            seen,
            "{p:?}"
        );
    }
}
