//! Gold each turn for a city handed back (issue 4758, `crate::concessions`).
use super::*;
use crate::concessions::{Concession, GOLD_RATE_PER_CITY, HARSH_POINTS, POINTS, Record, TURNS};
use crate::diplomacy::{ActiveGptDeal, ProposalId};
use crate::economy::player_income;
use crate::validation::check_state;

const PLAIN: [Faction; 3] = [Faction::Germany, Faction::Athens, Faction::Rome];

/// A holds B's three towns, and nobody has any Gold.
fn beaten() -> World {
    let mut w = world_with(PLAIN);
    w.s.setup.deals = true;
    for c in w.b[1..].iter().copied() {
        take(&mut w.s, c, A);
    }
    for p in [A, B, C] {
        w.s.player_mut(p).gold = 0;
    }
    w
}

/// A holds every city of B's.
fn overrun() -> World {
    let mut w = beaten();
    take(&mut w.s, w.b[0], A);
    w
}

fn each(gold_per_turn: i32) -> Concession {
    Concession {
        payer: B,
        recipient: A,
        gold: 0,
        gold_per_turn,
        resource: None,
        at_once: false,
    }
}

fn peace(s: &GameState, to: PlayerId, cities: &[CityId], impose: bool, c: Concession) -> Order {
    Order::ProposeSettlement {
        to: s.team_of(to),
        cities: cities.to_vec(),
        impose,
        concession: Some(c),
    }
}

/// A asks, and B signs the turn after.
fn agree(s: &GameState, c: Concession) -> GameState {
    let (s, _) = turn(s, &[(A, peace(s, B, &[], false, c))]);
    turn(&s, &[(B, answer(&s, true))]).0
}

fn records(s: &GameState) -> &[Record] {
    &s.diplomacy.as_ref().unwrap().concessions
}

fn reload(s: &GameState) -> GameState {
    let json = serde_json::to_string(s).unwrap();
    let back: GameState = serde_json::from_str(&json).unwrap();
    check_state(&back).unwrap();
    assert_eq!(back.hash(), s.hash());
    back
}

/// What the two are told of a payment: due, paid, and what came in all.
fn told(events: &[Event]) -> Vec<(i32, i32, Option<i32>)> {
    let row = |e: &Event| match e {
        Event::ConcessionDelivered {
            resource: None,
            at_once: false,
            due,
            paid,
            total,
            ..
        } => Some((*due, *paid, *total)),
        _ => None,
    };
    events.iter().filter_map(row).collect()
}

/// `p`'s Gold a turn without what signed terms bring or take.
fn own_income(s: &GameState, p: PlayerId) -> i32 {
    let mut s = s.clone();
    let d = s.diplomacy.as_mut().unwrap();
    d.concessions.clear();
    d.gpt_deals.clear();
    player_income(&s, p).gold.total
}

/// Leaves `p` with exactly `n` Gold to pay with this turn, after its upkeep.
fn leave(s: &mut GameState, p: PlayerId, n: i32) {
    s.player_mut(p).gold = n - own_income(s, p);
}

/// Everyone is at Peace, and these agreements run.
fn owing(list: &[Concession]) -> World {
    let mut w = world_with(PLAIN);
    w.s.setup.deals = true;
    let d = w.s.diplomacy.as_mut().unwrap();
    for r in &mut d.relations {
        r.state = RelationState::Peace;
    }
    d.limited.tolls.clear();
    let record = |(n, terms): (usize, &Concession)| Record {
        proposal: ProposalId(n as u32 + 1),
        war: None,
        signed_turn: 0,
        terms: *terms,
        returned: vec![w.b[1]],
        imposed: false,
        gold_paid: 0,
        paid: Vec::new(),
        gold_each: Vec::new(),
        ended: None,
    };
    d.concessions = list.iter().enumerate().map(record).collect();
    w
}

fn last(s: &GameState, n: usize) -> i32 {
    *records(s)[n].gold_each.last().unwrap()
}

#[test]
fn gold_arrives_each_turn_for_thirty_turns() {
    let w = beaten();
    let mut s = agree(&w.s, each(15));
    assert!(!at_war(&s, A, B));
    assert_eq!(usual(&s, s.team_of(A)), HARSH_POINTS, "450 Gold in all");
    assert_eq!((records(&s)[0].left(), records(&s)[0].ended), (TURNS, None));
    // A plain Peace shows what each earns by itself.
    let mut plain = s.clone();
    plain.diplomacy.as_mut().unwrap().concessions.clear();
    for p in [A, B] {
        s.player_mut(p).gold = 1_000;
        plain.player_mut(p).gold = 1_000;
    }
    let ends = s.turn + TURNS - 1;
    let mut news = Vec::new();
    for n in 1..=TURNS + 2 {
        let (next, events) = turn(&s, &[]);
        news.extend(told(&events));
        s = reload(&next);
        plain = turn(&plain, &[]).0;
        let extra = [A, B].map(|p| s.player(p).gold - plain.player(p).gold);
        let sum = 15 * n.min(TURNS) as i32;
        assert_eq!(extra, [sum, -sum], "after {n} turns");
    }
    assert_eq!(news, [(15, 15, None), (15, 15, Some(450))]);
    let r = &records(&s)[0];
    assert_eq!((r.gold_each.len() as u32, r.ended), (TURNS, Some(ends)));
}

#[test]
fn the_whole_promise_counts_as_much_as_the_same_gold_at_once() {
    let once = |gold| Concession { gold, ..each(0) };
    for (rate, points) in [(1, POINTS), (5, POINTS), (6, POINTS), (7, HARSH_POINTS)] {
        assert_eq!(each(rate).points(), points, "{rate} a turn");
        assert_eq!(once(rate * TURNS as i32).points(), points);
        let s = agree(&beaten().s, each(rate));
        assert_eq!(usual(&s, s.team_of(A)), points, "as counted");
    }
}

#[test]
fn at_most_five_for_each_city_and_never_beside_gold_at_once() {
    let w = beaten();
    let ask = |cities: &[CityId], c| validate_orders(&w.s, A, &[peace(&w.s, B, cities, false, c)]);
    for (kept, cities) in [(0, 3), (1, 2), (2, 1)] {
        let kept = &w.b[1..=kept];
        let most = GOLD_RATE_PER_CITY * cities;
        assert_eq!(ask(kept, each(most)), []);
        let said = &ask(kept, each(most + 1))[0].message;
        assert_eq!(
            *said,
            format!("At most {most} Gold a turn: 5 for each city handed back")
        );
    }
    assert_eq!(ask(&w.b[1..], each(1)).len(), 1, "no city comes back");
    assert_eq!(ask(&[], each(-1)).len(), 1);
    let both = Concession { gold: 1, ..each(1) };
    assert!(ask(&[], both)[0].message.contains("not both"));
    let bad = overrun();
    refused(&bad.s, A, peace(&bad.s, B, &bad.b[1..], true, each(6)));
}

#[test]
fn a_short_turn_is_told_once_and_never_made_up() {
    let mut s = agree(&beaten().s, each(5));
    let mut news = Vec::new();
    for has in [5, 3, 0, -40, 90, 90] {
        leave(&mut s, B, has);
        let (next, events) = turn(&s, &[]);
        news.push(told(&events));
        // It never goes below nothing for this, and nothing is owed for it.
        assert_eq!(next.player(B).gold, (has - has.clamp(0, 5)).max(0));
        s = reload(&next);
    }
    assert_eq!(records(&s)[0].gold_each, [5, 3, 0, 0, 5, 5]);
    let quiet = vec![];
    assert_eq!(
        news,
        [
            vec![(5, 5, None)],
            vec![(5, 3, None)],
            quiet.clone(),
            quiet.clone(),
            vec![(5, 5, None)],
            quiet
        ]
    );
}

#[test]
fn war_ends_it_after_the_truce_and_so_does_a_fall() {
    let ended = |events: &[Event]| -> Vec<(Option<PlayerId>, u32)> {
        let row = |e: &Event| match e {
            Event::ConcessionCancelled {
                resource: None,
                left,
                fallen,
                ..
            } => Some((*fallen, *left)),
            _ => None,
        };
        events.iter().filter_map(row).collect()
    };
    let mut s = agree(&beaten().s, each(5));
    s.player_mut(B).gold = 1_000;
    let mut fall = s.clone();
    let declare = Order::DeclareWar {
        against: s.team_of(A),
        breach: false,
    };
    while !validate_orders(&s, B, std::slice::from_ref(&declare)).is_empty() {
        s = turn(&s, &[]).0;
    }
    let paid = records(&s)[0].gold_each.len() as u32;
    assert_eq!(paid, crate::diplomacy::PEACE_TRUCE_TURNS, "all under it");
    let (s, events) = turn(&s, &[(B, declare)]);
    let paid = records(&s)[0].gold_each.len() as u32;
    assert!(at_war(&s, A, B) && records(&s)[0].ended.is_some());
    assert_eq!(ended(&events), [(None, TURNS - paid)]);
    let (next, events) = turn(&s, &[]);
    assert_eq!((told(&events), ended(&events)), (vec![], vec![]));
    assert_eq!(records(&next)[0].gold_each.len() as u32, paid);

    fall.cities.retain(|_, c| c.owner != B);
    let (next, events) = turn(&fall, &[]);
    assert!(!next.player(B).alive);
    assert_eq!(
        ended(&events),
        [(Some(B), TURNS - records(&next)[0].gold_each.len() as u32)]
    );
}

#[test]
fn an_imposed_peace_keeps_its_terms_whatever_the_loser_has() {
    let w = overrun();
    for upkeep in [0, 40] {
        let mut s = w.s.clone();
        burden(&mut s, upkeep);
        s.player_mut(B).gold = 0;
        let (s, events) = turn(&s, &[(A, peace(&s, B, &[], true, each(20)))]);
        assert!(!at_war(&s, A, B), "{events:?}");
        let r = &records(&s)[0];
        assert_eq!((r.imposed, r.terms, r.ended), (true, each(20), None));
        assert_eq!(usual(&s, s.team_of(A)), HARSH_POINTS);
        let mut s = reload(&s);
        leave(&mut s, B, 0);
        let (next, events) = turn(&s, &[]);
        assert_eq!((told(&events), last(&next, 0)), (vec![(20, 0, None)], 0));
    }
}

/// `n` units of B's to pay for, far from A.
fn burden(s: &mut GameState, n: usize) {
    let at = Hex::from_offset(28, 14);
    for _ in 0..n {
        crate::game::spawn_unit(s, B, UnitKind::Spearman, at);
    }
}

/// Two games that differ only in what B earns look the same to A, up to the turn a payment falls
/// short.
#[test]
fn nothing_tells_the_winner_what_the_loser_earns() {
    let w = beaten();
    let mut poor = w.s.clone();
    burden(&mut poor, 40);
    assert!(own_income(&poor, B) < own_income(&w.s, B) - 20);
    let games = [w.s.clone(), poor];
    let seen = |s: &GameState| {
        let v = player_view(s, A);
        let front = v.diplomacy.limited.clone().unwrap().wars;
        let asks = [15, 16].map(|n| validate_orders(s, A, &[peace(s, B, &[], false, each(n))]));
        let rows = front.first().map(|f| f.payments.clone());
        (
            rows,
            asks,
            v.diplomacy.concessions.clone(),
            v.economy.gold_per_turn.clone(),
        )
    };
    let [rich, poor] = games.map(|s| {
        assert!(seen(&s).0.unwrap().iter().all(|r| r.gold_free.is_none()));
        let (offered, _) = turn(&s, &[(A, peace(&s, B, &[], false, each(15)))]);
        // B may sign either way: only an offer of its own must be within its income.
        assert_eq!(validate_orders(&offered, B, &[answer(&offered, true)]), []);
        let (signed, _) = turn(&offered, &[(B, answer(&offered, true))]);
        assert_eq!(records(&signed)[0].terms, each(15));
        let row = player_view(&signed, A).economy.gold_per_turn.clone();
        assert!(row.parts.contains(&("Peace terms with Athens".into(), 15)));
        [seen(&s), seen(&offered), seen(&signed)]
    });
    assert_eq!(rich, poor);
}

#[test]
fn an_offer_of_its_own_must_be_within_the_payers_income() {
    let mut w = beaten();
    let free = |s: &GameState| {
        let front = player_view(s, B).diplomacy.limited.clone().unwrap().wars;
        front[0].payments[0].gold_free.unwrap()
    };
    let offer = |s: &GameState, n| validate_orders(s, B, &[peace(s, A, &[], false, each(n))]);
    // What it could spare, with the weariness of this War gone.
    let mut calm = w.s.clone();
    calm.diplomacy.as_mut().unwrap().limited.tolls.clear();
    assert!((0..=1).contains(&(own_income(&calm, B).max(0) - free(&w.s))));
    for n in 0..60 {
        if free(&w.s) < 15 {
            break;
        }
        assert!(n < 59);
        burden(&mut w.s, 1);
    }
    let most = free(&w.s);
    assert!(most > 0, "{most}");
    assert_eq!(offer(&w.s, most), []);
    let said = &offer(&w.s, most + 1)[0].message;
    assert_eq!(
        *said,
        format!(
            "This Peace costs you {} Gold a turn; you have {most} to spare",
            most + 1
        )
    );
    // The same income can't be promised in two Peace offers on one turn.
    war(&mut w.s, B, C);
    take(&mut w.s, w.b[1], C);
    let most = free(&w.s).min(5);
    let to_c = Concession {
        recipient: C,
        ..each(most)
    };
    let both = |n| {
        [
            peace(&w.s, A, &[], false, each(n)),
            peace(&w.s, C, &[], false, to_c),
        ]
    };
    assert_eq!(validate_orders(&w.s, B, &both(most)[..1]), []);
    let errors = validate_orders(&w.s, B, &both(most));
    assert!(
        errors[0].message.contains("Your offers promise"),
        "{errors:?}"
    );
}

#[test]
fn the_oldest_peace_is_paid_first_and_then_ordinary_deals() {
    let to_c = Concession {
        recipient: C,
        ..each(5)
    };
    let mut w = owing(&[each(5), to_c]);
    let d = w.s.diplomacy.as_mut().unwrap();
    d.gpt_deals = vec![ActiveGptDeal {
        from: B,
        to: C,
        gold_per_turn: 5,
        turns_left: 20,
    }];
    // The order they are kept in says nothing: the later signature comes second.
    (d.concessions[0].signed_turn, d.concessions[1].signed_turn) = (2, 1);
    w.s.turn = 10;
    for (has, paid) in [(20, [5, 5]), (8, [3, 5]), (4, [0, 4]), (-9, [0, 0])] {
        let mut s = w.s.clone();
        leave(&mut s, B, has);
        let row = player_income(&s, B).gold.total - own_income(&s, B);
        let (next, _) = turn(&s, &[]);
        assert_eq!([last(&next, 0), last(&next, 1)], paid, "with {has}");
        // No road joins them here, so the deal is only counted when one does.
        let spent = has.max(0) - next.player(B).gold;
        assert!(spent >= paid[0] + paid[1] && next.player(B).gold >= 0);
        assert_eq!(-row, spent, "its own forecast says so");
    }
}

#[test]
fn gold_that_arrives_this_turn_pays_nobody() {
    let from_a = Concession {
        payer: A,
        recipient: C,
        ..each(5)
    };
    let mut s = owing(&[each(5), from_a]).s;
    leave(&mut s, B, 50);
    leave(&mut s, A, 0);
    let (next, _) = turn(&s, &[]);
    assert_eq!((last(&next, 0), last(&next, 1)), (5, 0));
    assert_eq!(next.player(A).gold, 5);
}

/// What a short payment leaves is what both forecasts show from then on: the recipient's says what
/// came last, never what the payer could pay.
#[test]
fn a_forecast_shows_the_recipient_what_came_last() {
    let mut s = owing(&[each(5)]).s;
    leave(&mut s, B, 2);
    let row = |s: &GameState, p| {
        let parts = player_view(s, p).economy.gold_per_turn.parts.clone();
        parts
            .into_iter()
            .find(|(l, _)| l.starts_with("Peace terms"))
    };
    assert_eq!(row(&s, A), Some(("Peace terms with Athens".into(), 5)));
    let mut s = turn(&s, &[]).0;
    let short = "Peace terms with Athens (5 agreed)";
    for has in [0, 50] {
        leave(&mut s, B, has);
        assert_eq!(row(&s, A), Some((short.into(), 2)), "B has {has}");
    }
    assert_eq!(row(&s, B), Some(("Peace terms with Germany".into(), -5)));
    // Nothing at all is a row too, on both sides.
    let mut s = owing(&[each(5)]).s;
    leave(&mut s, B, 0);
    let ours = "Peace terms with Germany (5 agreed)";
    assert_eq!(row(&s, B), Some((ours.into(), 0)));
    let s = turn(&s, &[]).0;
    assert_eq!(row(&s, A), Some((short.into(), 0)));
}

#[test]
fn the_inca_neither_pay_nor_take_it() {
    for factions in [
        [Faction::Inca, Faction::Germany, Faction::Athens],
        [Faction::Rome, Faction::Inca, Faction::Athens],
    ] {
        let mut w = world_with(factions);
        w.s.setup.deals = true;
        take(&mut w.s, w.b[1], A);
        let said = refused(&w.s, A, peace(&w.s, B, &[], false, each(5)));
        assert_eq!(said, crate::data::INCA_NO_GOLD_REASON);
    }
}
