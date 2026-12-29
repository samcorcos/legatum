//! The paid World Age cards, each through a real `Action::PayAgeCard` order resolved by the turn
//! engine: what the payer gives up, when the card scores, and every refusal.
use super::*;
use crate::hex::Hex;
use crate::orders::{Action, Order, OrderError};
use crate::resources::Resource;
use crate::{resolve_turn, validate_orders};

fn pay(era: u8) -> Order {
    pay_with(era, &[])
}

fn pay_with(era: u8, units: &[UnitId]) -> Order {
    Order::Action {
        action: Action::PayAgeCard {
            era,
            units: units.to_vec(),
        },
    }
}

/// Resolve one turn with these orders from P0.
fn turn(s: &GameState, orders: Vec<Order>) -> (GameState, Vec<Event>) {
    resolve_turn(s, &BTreeMap::from([(P0, orders)]))
}

fn errors(s: &GameState, orders: &[Order]) -> Vec<OrderError> {
    validate_orders(s, P0, orders)
}

/// The one refusal of a single Pay order.
fn refusal(s: &GameState, order: Order) -> String {
    let errs = errors(s, &[order]);
    assert_eq!(errs.len(), 1, "{errs:?}");
    errs[0].message.clone()
}

/// The Ages `p` scored in these events, as (era, vp, how).
fn scores(events: &[Event], p: PlayerId) -> Vec<(u8, u8, String)> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::EraObjectiveScored {
                player,
                era,
                vp,
                how,
                ..
            } if *player == p => Some((*era, *vp, how.clone())),
            _ => None,
        })
        .collect()
}

fn failures(events: &[Event], p: PlayerId) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::OrderFailed { player, reason } if *player == p => Some(reason.clone()),
            _ => None,
        })
        .collect()
}

/// A two-empire game whose setup satisfies `want`, with a capital each, in which P0 has reached
/// Age `now` (so every Age up to `now` is open to both empires).
fn game_where(now: u8, want: impl Fn(&crate::state::GameSetup) -> bool) -> GameState {
    let mut s = age_game(setup_where(want));
    found(&mut s, P0, at(3, 3));
    found(&mut s, P1, at(15, 15));
    s.player_mut(P0).gold = 100_000;
    s.player_mut(P1).gold = 100_000;
    know_eras_before(&mut s, P0, now - 1);
    run(&mut s);
    assert_eq!(revealed_era(&s), now);
    s
}

/// `game_where` for one card: Age `era`'s card is `kind`.
fn card_game(kind: Objective, era: u8, now: u8) -> GameState {
    game_where(now, |s| card_of(s, era) == Some(kind))
}

fn capital(s: &GameState, p: PlayerId) -> CityId {
    s.capital_of(p).expect("capital").id
}

/// A soldier of P0's at `pos` with `level` promotions.
fn veteran(s: &mut GameState, owner: PlayerId, pos: Hex, level: u8) -> UnitId {
    let id = crate::game::spawn_unit(s, owner, UnitKind::Spearman, pos);
    if level > 0 {
        s.units.get_mut(&id).unwrap().xp = crate::rules::promotion::threshold(level).unwrap();
    }
    id
}

// Prices.

#[test]
fn a_card_is_worth_one_vp_until_the_modern_era_and_two_from_then_on() {
    for era in 2..=7 {
        assert_eq!(card_vp(era), 1);
    }
    for era in 8..=data::era_count() {
        assert_eq!(card_vp(era), 2);
    }
    assert_eq!(TWO_VP_FROM_ERA, 8);
}

#[test]
fn the_price_is_the_price_of_the_age_in_which_the_card_is_paid() {
    let gold = |card_era: u8, pay_era: u8| match Objective::Tribute.price(
        card_era,
        pay_era,
        Default::default(),
    ) {
        Price::Gold { amount } => amount,
        other => panic!("{other:?}"),
    };
    // The 1 VP track: a Classical card paid in each Age from its own to the last.
    let one: Vec<u32> = (2..=9).map(|pay| gold(2, pay)).collect();
    assert_eq!(one, [320, 450, 600, 760, 920, 1080, 1240, 1400]);
    // A later 1 VP card starts on the same track at its own Age.
    assert_eq!(gold(5, 5), 760);
    assert_eq!(gold(5, 9), 1400);
    // The 2 VP track (Modern and Future).
    let two: Vec<u32> = (8..=9).map(|pay| gold(8, pay)).collect();
    assert_eq!(two, [1900, 2100]);
    assert_eq!(gold(8, 8), 1900);
    // Never cheaper than in the card's own Age, whatever Age is asked for.
    assert_eq!(gold(4, 2), gold(4, 4));

    let count = |card: Objective, card_era: u8, pay_era: u8| match card.price(
        card_era,
        pay_era,
        Default::default(),
    ) {
        Price::Veterans { units, level } => {
            assert_eq!(level, TRIUMPH_LEVEL);
            units
        }
        Price::People { cities } => cities,
        other => panic!("{other:?}"),
    };
    for card in [Objective::Triumph, Objective::Emigration] {
        let one: Vec<u16> = (2..=9).map(|pay| count(card, 2, pay)).collect();
        assert_eq!(one, [1, 1, 2, 2, 2, 2, 2, 2], "{card:?}");
        let two: Vec<u16> = (8..=9).map(|pay| count(card, 8, pay)).collect();
        assert_eq!(two, [4, 4], "{card:?}");
    }

    // A Treatise costs the pay Age's two dearest technologies (three for a 2 VP card).
    let science = |card_era: u8, pay_era: u8| match Objective::Treatise.price(
        card_era,
        pay_era,
        Default::default(),
    ) {
        Price::Science { amount } => amount,
        other => panic!("{other:?}"),
    };
    for pay in 2..=9u8 {
        let mut costs: Vec<i32> = crate::eras::TECHS
            .iter()
            .filter(|t| t.era + 1 == pay && crate::eras::in_tree(Default::default(), t.id))
            .map(|t| t.cost)
            .collect();
        costs.sort_unstable();
        costs.reverse();
        assert_eq!(science(2, pay), (costs[0] + costs[1]) as u32, "Age {pay}");
        if pay >= 8 {
            assert_eq!(
                science(8, pay),
                (costs[0] + costs[1] + costs[2]) as u32,
                "Age {pay}"
            );
            assert!(science(8, pay) > science(2, pay));
        }
        if pay > 2 {
            assert!(science(2, pay) > science(2, pay - 1), "waiting costs more");
        }
    }

    // A Levy takes the pay Age's resource; a 2 VP Levy takes every strategic resource.
    assert_eq!(
        Objective::Levy.price(2, 2, Default::default()),
        Price::Supply {
            resources: vec![Resource::Iron],
            turns: LEVY_TURNS
        }
    );
    assert_eq!(
        Objective::Levy.price(2, 4, Default::default()),
        Price::Supply {
            resources: vec![Resource::Niter],
            turns: LEVY_TURNS
        }
    );
    assert_eq!(
        Objective::Levy.price(6, 6, Default::default()),
        Price::Supply {
            resources: vec![Resource::Oil],
            turns: LEVY_TURNS
        }
    );
    assert_eq!(
        Objective::Levy.price(8, 8, Default::default()),
        Price::Supply {
            resources: Resource::STRATEGIC.to_vec(),
            turns: LEVY_TURNS
        }
    );
    for card in [Objective::Breach, Objective::HumbleTheMighty] {
        assert_eq!(
            card.price(5, 9, Default::default()),
            Price::Captures { cities: 1 }
        );
        assert_eq!(
            card.price(7, 9, Default::default()),
            Price::Captures { cities: 1 }
        );
        assert_eq!(
            card.price(8, 8, Default::default()),
            Price::Captures { cities: 2 }
        );
    }
}

#[test]
fn an_open_card_shows_todays_price_and_the_next_and_rises_when_a_new_age_begins() {
    let mut s = card_game(Objective::Tribute, 2, 2);
    assert_eq!(
        price_now(&s, 2),
        Some((Objective::Tribute, Price::Gold { amount: 320 }))
    );
    let view = crate::player_view(&s, P1);
    assert_eq!(view.eras.len(), 1, "later Ages stay hidden");
    let card = &view.eras[0].objectives[0];
    assert_eq!(
        (card.name.as_str(), card.vp, card.family),
        ("Tribute", 1, Family::Pay)
    );
    assert_eq!(card.text, "Tribute: pay 320 Gold");
    assert_eq!(card.price, Some(Price::Gold { amount: 320 }));
    assert_eq!(card.next_price, Some(Price::Gold { amount: 450 }));
    assert_eq!(card.target, 320);
    // The Medieval Age begins: the Classical card now costs the Medieval price.
    know_eras_before(&mut s, P0, 2);
    run(&mut s);
    assert_eq!(
        price_now(&s, 2),
        Some((Objective::Tribute, Price::Gold { amount: 450 }))
    );
    assert_eq!(text_now(&s, 2).unwrap(), "Tribute: pay 450 Gold");
    s.player_mut(P0).gold = 449;
    assert!(refusal(&s, pay(2)).contains("450 Gold"));
    s.player_mut(P0).gold = 450;
    let (after, events) = turn(&s, vec![pay(2)]);
    assert_eq!(scores(&events, P0), [(2, 1, "Paid 450 Gold".to_string())]);
    assert!(after.player(P0).eras[&2].scored.is_some());
}

// Tribute.

#[test]
fn a_tribute_takes_the_gold_and_scores_at_once() {
    let s = card_game(Objective::Tribute, 2, 2);
    assert!(errors(&s, &[pay(2)]).is_empty());
    let mine = crate::player_view(&s, P0);
    let line = &mine.objective_progress[0];
    assert_eq!((line.current, line.target), (100_000, 320));
    assert_eq!(
        (line.ready, line.blocker.clone(), line.era_scored),
        (Some(true), None, false)
    );
    let (control, _) = turn(&s, Vec::new());
    let (after, events) = turn(&s, vec![pay(2)]);
    assert_eq!(scores(&events, P0), [(2, 1, "Paid 320 Gold".to_string())]);
    assert_eq!(after.player(P0).gold, control.player(P0).gold - 320);
    assert_eq!(after.player(P0).eras[&2].scored.unwrap().turn, s.turn);
    assert!(scoring::vp(&after, P0).contains(&(VpSource::EraObjective { era: 2 }, 1)));
    assert_eq!(
        scoring::team_vp(&after, after.team_of(P0)),
        scoring::team_vp(&control, control.team_of(P0)) + 1
    );
    // The rival paid nothing and scored nothing.
    assert!(after.player(P1).eras[&2].scored.is_none());
    assert_eq!(after.player(P1).gold, control.player(P1).gold);
    // For good: it is not paid twice.
    assert!(refusal(&after, pay(2)).contains("already scored"));
    let line = &crate::player_view(&after, P0).objective_progress[0];
    assert_eq!((line.ready, line.era_scored), (Some(false), true));
}

#[test]
fn a_tribute_the_treasury_cannot_cover_is_refused_and_changes_nothing() {
    let mut s = card_game(Objective::Tribute, 2, 2);
    s.player_mut(P0).gold = 319;
    let reason = refusal(&s, pay(2));
    assert_eq!(reason, "The Tribute costs 320 Gold; you have 319");
    let line = &crate::player_view(&s, P0).objective_progress[0];
    assert_eq!(
        (line.ready, line.blocker.clone()),
        (Some(false), Some(reason.clone()))
    );
    // Sent anyway, the order fails in resolution.
    let (control, _) = turn(&s, Vec::new());
    let (after, events) = turn(&s, vec![pay(2)]);
    assert!(scores(&events, P0).is_empty());
    assert_eq!(failures(&events, P0), [reason]);
    assert_eq!(after.player(P0).gold, control.player(P0).gold);
    assert!(after.player(P0).eras[&2].scored.is_none());
}

#[test]
fn a_two_vp_card_scores_two_vp() {
    let s = card_game(Objective::Tribute, 8, 8);
    assert_eq!(
        price_now(&s, 8),
        Some((Objective::Tribute, Price::Gold { amount: 1900 }))
    );
    let before = scoring::team_vp(&s, s.team_of(P0));
    let (control, _) = turn(&s, Vec::new());
    let (after, events) = turn(&s, vec![pay(8)]);
    assert_eq!(scores(&events, P0), [(8, 2, "Paid 1,900 Gold".to_string())]);
    // Players read the price with its comma. The history is hashed with the state, so it keeps the plain number.
    assert_eq!(text_now(&s, 8).unwrap(), "Tribute: pay 1,900 Gold");
    assert!(crate::player_view(&s, P0).eras.iter().any(|e| {
        e.objectives
            .iter()
            .any(|o| o.text == "Tribute: pay 1,900 Gold")
    }));
    assert!(
        serde_json::to_string(&after.history)
            .unwrap()
            .contains("Tribute: pay 1900 Gold")
    );
    assert_eq!(after.player(P0).gold, control.player(P0).gold - 1900);
    assert!(scoring::vp(&after, P0).contains(&(VpSource::EraObjective { era: 8 }, 2)));
    assert_eq!(scoring::team_vp(&after, after.team_of(P0)), before + 2);
    let view = crate::player_view(&after, P1);
    let card = &view.eras.iter().find(|e| e.era == 8).unwrap().objectives[0];
    assert_eq!(card.vp, 2);
}

// Treatise.

fn treatise_price(s: &GameState, era: u8) -> u32 {
    match price_now(s, era) {
        Some((Objective::Treatise, Price::Science { amount })) => amount,
        other => panic!("{other:?}"),
    }
}

/// The Science P0 made in the turn that produced `s`.
fn science_made(s: &GameState) -> u32 {
    s.player(P0).science_history.last().copied().unwrap().max(0) as u32
}

#[test]
fn a_treatise_takes_the_banked_science_and_stalls_research_until_it_is_paid() {
    let mut s = card_game(Objective::Treatise, 2, 2);
    let price = treatise_price(&s, 2);
    // Researching a technology one Science short of done: without the Treatise it lands now.
    let tech = TechId::ALL
        .into_iter()
        .find(|t| crate::economy::tech_available(&s, P0, *t))
        .expect("something to research");
    let cost = crate::economy::tech_cost(&s, P0, tech).total;
    assert!(
        (cost as u32) < price,
        "the bank alone does not pay the card"
    );
    s.player_mut(P0).researching = Some(tech);
    s.player_mut(P0).science_stored = cost - 1;
    let (control, _) = turn(&s, Vec::new());
    assert!(control.player(P0).techs.contains(&tech));

    assert!(errors(&s, &[pay(2)]).is_empty());
    let (mut after, events) = turn(&s, vec![pay(2)]);
    let banked = (cost - 1) as u32;
    assert!(events.contains(&Event::TreatiseBegun {
        player: P0,
        era: 2,
        price,
        paid: banked,
    }));
    assert!(
        scores(&events, P0).is_empty(),
        "not scored until it is paid"
    );
    assert!(!after.player(P0).techs.contains(&tech), "research waits");
    assert_eq!(after.player(P0).science_stored, 0);
    let made = science_made(&after);
    assert!(made > 0);
    assert_eq!(
        after.player(P0).treatise,
        Some(Treatise {
            era: 2,
            price,
            paid: banked + made
        })
    );
    // Public: a rival sees the Treatise and how far it is.
    let rival = crate::player_view(&after, P1);
    let seen = rival.players.iter().find(|p| p.id == P0).unwrap();
    assert_eq!(seen.treatise, after.player(P0).treatise);
    // The viewer's own progress line counts what is paid so far.
    let line = &crate::player_view(&after, P0).objective_progress[0];
    assert_eq!((line.current, line.target), (banked + made, price));
    assert!(refusal(&after, pay(2)).contains("already paying a Treatise"));

    // Every turn's Science goes to the card; nothing is researched and nothing is banked.
    let mut paid = banked + made;
    let mut turns = 0;
    let events = loop {
        let techs = after.player(P0).techs.clone();
        let (next, events) = turn(&after, Vec::new());
        after = next;
        turns += 1;
        assert!(turns < 500, "the Treatise is paid in the end");
        if !scores(&events, P0).is_empty() {
            break events;
        }
        paid += science_made(&after);
        assert_eq!(after.player(P0).treatise.unwrap().paid, paid);
        assert_eq!(after.player(P0).techs, techs);
        assert_eq!(after.player(P0).science_stored, 0);
    };
    // Paid: it scores, and what was paid beyond the price returns to research.
    assert_eq!(
        scores(&events, P0),
        [(2, 1, format!("Spent {price} Science"))]
    );
    assert_eq!(after.player(P0).treatise, None);
    let over = paid + science_made(&after) - price;
    assert_eq!(after.player(P0).science_stored, over as i32);
    assert!(after.player(P0).eras[&2].scored.is_some());
    // Research runs again.
    let (resumed, _) = turn(&after, Vec::new());
    assert!(
        resumed.player(P0).techs.contains(&tech)
            || resumed.player(P0).science_stored > after.player(P0).science_stored
    );
}

#[test]
fn a_treatise_the_bank_covers_scores_the_turn_it_is_ordered() {
    let mut s = card_game(Objective::Treatise, 2, 2);
    let price = treatise_price(&s, 2);
    s.player_mut(P0).researching = None;
    s.player_mut(P0).science_stored = price as i32 + 7;
    let (after, events) = turn(&s, vec![pay(2)]);
    assert!(events.contains(&Event::TreatiseBegun {
        player: P0,
        era: 2,
        price,
        paid: price,
    }));
    assert_eq!(
        scores(&events, P0),
        [(2, 1, format!("Spent {price} Science"))]
    );
    assert_eq!(after.player(P0).treatise, None);
    // Only the price was taken; the rest stays banked and this turn's Science joins it.
    assert_eq!(
        after.player(P0).science_stored,
        7 + science_made(&after) as i32
    );
}

#[test]
fn a_late_treatise_says_its_price_with_a_comma() {
    let mut s = card_game(Objective::Treatise, 8, 8);
    let price = treatise_price(&s, 8);
    assert!((1_000..10_000).contains(&price));
    s.player_mut(P0).researching = None;
    s.player_mut(P0).science_stored = price as i32;
    let (_, events) = turn(&s, vec![pay(8)]);
    let words = format!("Spent {},{:03} Science", price / 1000, price % 1000);
    assert_eq!(scores(&events, P0), [(8, 2, words)]);
}

#[test]
fn science_that_reaches_the_bank_during_a_treatise_goes_to_the_card() {
    let s = card_game(Objective::Treatise, 2, 2);
    let price = treatise_price(&s, 2);
    let (mut s, _) = turn(&s, vec![pay(2)]);
    let paid = s.player(P0).treatise.unwrap().paid;
    // A ruin's Science, say.
    s.player_mut(P0).science_stored = 25;
    let (after, _) = turn(&s, Vec::new());
    assert_eq!(after.player(P0).science_stored, 0);
    assert_eq!(
        after.player(P0).treatise,
        Some(Treatise {
            era: 2,
            price,
            paid: paid + 25 + science_made(&after)
        })
    );
}

#[test]
fn a_treatise_is_finished_by_an_empire_with_nothing_left_to_research() {
    let s = card_game(Objective::Treatise, 2, 2);
    let (mut s, _) = turn(&s, vec![pay(2)]);
    s.player_mut(P0).techs.extend(TechId::ALL);
    s.player_mut(P0).researching = None;
    let t = s.player(P0).treatise.unwrap();
    s.player_mut(P0).treatise = Some(Treatise {
        paid: t.price - 1,
        ..t
    });
    let (after, events) = turn(&s, Vec::new());
    assert_eq!(scores(&events, P0).len(), 1);
    assert_eq!(after.player(P0).treatise, None);
}

/// One Age per empire per turn: a Treatise filled on the turn another card is paid waits a turn.
#[test]
fn a_treatise_filled_on_a_turn_another_age_scored_waits_for_the_next_turn() {
    let s = game_where(3, |s| {
        card_of(s, 2) == Some(Objective::Treatise) && card_of(s, 3) == Some(Objective::Tribute)
    });
    let (mut s, events) = turn(&s, vec![pay(2)]);
    assert!(scores(&events, P0).is_empty());
    let t = s.player(P0).treatise.unwrap();
    // Enough reaches the bank to fill the Treatise on the turn the Tribute is paid.
    s.player_mut(P0).science_stored = (t.price - t.paid) as i32;
    let (s, events) = turn(&s, vec![pay(3)]);
    assert_eq!(scores(&events, P0).len(), 1);
    assert_eq!(scores(&events, P0)[0].0, 3);
    let waiting = s.player(P0).treatise.expect("still open");
    assert!(waiting.paid >= waiting.price);
    let (s, events) = turn(&s, Vec::new());
    assert_eq!(scores(&events, P0).len(), 1);
    assert_eq!(scores(&events, P0)[0].0, 2);
    assert_eq!(s.player(P0).treatise, None);
    // Nothing paid was lost: all of it beyond the price is banked.
    assert_eq!(
        s.player(P0).science_stored,
        (waiting.paid - waiting.price + science_made(&s)) as i32
    );
}

// Triumph.

#[test]
fn a_triumph_retires_exactly_the_named_units() {
    // Paid in the Renaissance Age, a Classical Triumph retires two units.
    let mut s = card_game(Objective::Triumph, 2, 4);
    assert_eq!(
        price_now(&s, 2).unwrap().1,
        Price::Veterans { units: 2, level: 3 }
    );
    let a = veteran(&mut s, P0, at(4, 3), 3);
    let b = veteran(&mut s, P0, at(4, 4), 4);
    let c = veteran(&mut s, P0, at(3, 4), 3);
    let green = veteran(&mut s, P0, at(2, 3), 2);
    // The view offers the veterans, most promoted first.
    let line = crate::player_view(&s, P0)
        .objective_progress
        .into_iter()
        .find(|p| p.era == 2)
        .unwrap();
    assert_eq!(line.veterans, [b, a, c]);
    assert_eq!((line.current, line.target, line.ready), (3, 2, Some(true)));
    assert!(errors(&s, &[pay_with(2, &[a, c])]).is_empty());
    let (after, events) = turn(&s, vec![pay_with(2, &[a, c])]);
    assert_eq!(
        scores(&events, P0),
        [(2, 1, "Retired 2 units with 3 promotions".to_string())]
    );
    assert!(!after.units.contains_key(&a) && !after.units.contains_key(&c));
    assert!(after.units.contains_key(&b) && after.units.contains_key(&green));
    assert_eq!(after.units_of(P0).count(), s.units_of(P0).count() - 2);
    // Their supply and upkeep go with them: no record names a retired unit.
    assert!(after.player(P0).supply.iter().all(|r| !matches!(
        r.user,
        crate::resources::SupplyUser::Unit { unit } | crate::resources::SupplyUser::Siege { unit }
            if unit == a || unit == c
    )));
    crate::validation::check_state(&after).expect("a consistent state");
}

#[test]
fn a_triumph_counts_and_retires_veteran_bombers() {
    let mut s = card_game(Objective::Triumph, 2, 7);
    let ground = veteran(&mut s, P0, at(4, 3), 3);
    let home = capital(&s, P0);
    let rival = capital(&s, P1);
    let second_base = found(&mut s, P0, at(7, 3));
    let bomber = |s: &mut GameState, city, level| {
        crate::rules::air::base_new(s, city, UnitKind::Bomber);
        let plane = s.aircraft.last_mut().unwrap();
        plane.xp = crate::rules::promotion::threshold(level).unwrap();
        plane.id
    };
    let first = bomber(&mut s, home, 4);
    let second = bomber(&mut s, home, 3);
    let green = bomber(&mut s, second_base, 2);
    let foreign = bomber(&mut s, rival, 4);
    crate::resources::update_supply(&mut s, &mut Vec::new());
    assert_eq!(crate::resources::in_use(&s, P0, Resource::Oil), 3);

    let view = crate::player_view(&s, P0);
    let progress = view.objective_progress.iter().find(|p| p.era == 2).unwrap();
    assert_eq!(progress.veterans, [first, ground, second]);
    assert_eq!(
        (progress.current, progress.target, progress.ready),
        (3, 2, Some(true))
    );
    assert_eq!(
        refusal(&s, pay_with(2, &[first, first])),
        "A unit can retire only once"
    );
    for wrong in [green, foreign] {
        assert!(refusal(&s, pay_with(2, &[first, wrong])).contains("Only your own units"));
    }

    for retirees in [[first, second], [ground, second]] {
        let payment = pay_with(2, &retirees);
        assert!(errors(&s, std::slice::from_ref(&payment)).is_empty());
        let (after, events) = turn(&s, vec![payment]);
        assert!(failures(&events, P0).is_empty());
        assert_eq!(
            scores(&events, P0),
            [(2, 1, "Retired 2 units with 3 promotions".to_string())]
        );
        assert_eq!(
            after.units.contains_key(&ground),
            !retirees.contains(&ground)
        );
        let remaining: Vec<_> = after.aircraft.iter().map(|a| a.id).collect();
        assert_eq!(remaining.contains(&first), !retirees.contains(&first));
        assert!(!remaining.contains(&second));
        assert!(remaining.contains(&green) && remaining.contains(&foreign));
        assert_eq!(
            crate::resources::in_use(&after, P0, Resource::Oil),
            if retirees.contains(&first) { 1 } else { 2 }
        );
        assert!(after.player(P0).supply.iter().all(|r| !matches!(
            r.user, crate::resources::SupplyUser::Unit { unit } if retirees.contains(&unit)
        )));
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::UnitDestroyed { unit, .. } if retirees.contains(unit)))
        );
        crate::validation::check_state(&after).expect("a consistent state");
    }
}

#[test]
fn a_triumph_refuses_a_wrong_count_a_repeat_and_units_that_may_not_retire() {
    let mut s = card_game(Objective::Triumph, 2, 4);
    let a = veteran(&mut s, P0, at(4, 3), 3);
    let b = veteran(&mut s, P0, at(4, 4), 5);
    let green = veteran(&mut s, P0, at(2, 3), 2);
    let foreign = veteran(&mut s, P1, at(15, 14), 4);
    let scout = crate::game::spawn_unit(&mut s, P0, UnitKind::Scout, at(2, 4));
    s.units.get_mut(&scout).unwrap().xp = crate::rules::promotion::threshold(3).unwrap();
    let settler = crate::game::spawn_unit(&mut s, P0, UnitKind::Settler, at(3, 2));
    for units in [vec![], vec![a], vec![a, b, green]] {
        assert!(
            refusal(&s, pay_with(2, &units)).contains("choose exactly 2"),
            "{units:?}"
        );
    }
    assert_eq!(
        refusal(&s, pay_with(2, &[a, a])),
        "A unit can retire only once"
    );
    for wrong in [green, foreign, scout, settler, UnitId(9_999)] {
        assert!(
            refusal(&s, pay_with(2, &[a, wrong])).contains("Only your own units with 3 promotions"),
            "{wrong:?}"
        );
    }
    // A refused order retires nobody.
    let (after, events) = turn(&s, vec![pay_with(2, &[a, green])]);
    assert!(scores(&events, P0).is_empty());
    assert_eq!(failures(&events, P0).len(), 1);
    assert!(after.units.contains_key(&a) && after.units.contains_key(&green));
    assert!(errors(&s, &[pay_with(2, &[b, a])]).is_empty());
    // Too few veterans: the view says the card is not ready.
    s.units.remove(&b);
    let line = crate::player_view(&s, P0)
        .objective_progress
        .into_iter()
        .find(|p| p.era == 2)
        .unwrap();
    assert_eq!((line.current, line.target, line.ready), (1, 2, Some(false)));
    assert!(line.blocker.is_some());
}

#[test]
fn only_a_triumph_takes_units() {
    let mut s = card_game(Objective::Tribute, 2, 2);
    let a = veteran(&mut s, P0, at(4, 3), 3);
    assert_eq!(
        refusal(&s, pay_with(2, &[a])),
        "Only a Triumph retires units"
    );
}

// Levy.

/// A Classical Levy game: P0 knows Iron, has an Iron deposit in its capital's land and
/// `pikemen` units that use Iron, already counted by one turn's supply.
fn levy_game(era: u8, pikemen: usize) -> (GameState, Vec<UnitId>) {
    let mut s = card_game(Objective::Levy, era, era);
    let home = capital(&s, P0);
    let iron = at(4, 3);
    let tile = s.map.get_mut(iron).unwrap();
    tile.resource = Some(Resource::Iron);
    tile.owner = Some(P0);
    tile.city = Some(home);
    s.player_mut(P0).techs.extend([
        TechId::BronzeWorking,
        TechId::IronWorking,
        TechId::Feudalism,
    ]);
    let units = (0..pikemen)
        .map(|i| crate::game::spawn_unit(&mut s, P0, UnitKind::Pikeman, at(2 + i as i32, 4)))
        .collect();
    let (s, _) = turn(&s, Vec::new());
    assert_eq!(revealed_era(&s), era);
    (s, units)
}

fn unsupplied(s: &GameState, unit: UnitId) -> bool {
    crate::resources::unit_unsupplied(s, &s.units[&unit]).is_some()
}

#[test]
fn a_levy_gives_up_all_supply_for_thirty_turns_and_then_ends() {
    let (s, units) = levy_game(2, 2);
    assert!(crate::resources::supplied(&s, P0, Resource::Iron) >= 2);
    assert!(units.iter().all(|u| !unsupplied(&s, *u)));
    let line = &crate::player_view(&s, P0).objective_progress[0];
    assert_eq!(
        (line.current, line.target, line.units_hit, line.ready),
        (2, 2, 2, Some(true))
    );
    assert!(errors(&s, &[pay(2)]).is_empty());
    let paid_on = s.turn;
    let (mut s, events) = turn(&s, vec![pay(2)]);
    assert_eq!(
        scores(&events, P0),
        [(2, 1, "Gave up all its Iron for 30 turns".to_string())]
    );
    let levy = Levy {
        until: paid_on + LEVY_TURNS,
        resources: vec![Resource::Iron],
    };
    assert_eq!(s.player(P0).levy, Some(levy.clone()));
    assert!(events.iter().any(|e| matches!(
        e,
        Event::SupplyShortage {
            player,
            resource: Resource::Iron,
            idle: 2,
            supplied: 0,
            ..
        } if *player == P0
    )));
    // Public: a rival sees the Levy.
    let rival = crate::player_view(&s, P1);
    let seen = rival.players.iter().find(|p| p.id == P0).unwrap();
    assert_eq!(seen.levy, Some(levy));
    // The payer's own supply panel says so: the deposit's line, then the Levy taking it all.
    let mine = crate::player_view(&s, P0);
    let iron = mine
        .supply
        .iter()
        .find(|x| x.resource == Resource::Iron)
        .unwrap();
    assert_eq!(iron.supplied.total, 0);
    assert!(iron.spare < 0, "two units use Iron and none is supplied");
    let last = iron.supplied.parts.last().unwrap();
    assert_eq!(
        last.0,
        format!(
            "Given up for the Levy until turn {}",
            paid_on + LEVY_TURNS + 1
        )
    );
    assert!(last.1 < 0);
    assert!(mine.units.iter().filter(|u| u.unsupplied.is_some()).count() >= 2);
    // The deposit is still there; it supplies nothing.
    assert!(crate::resources::supplied_ignoring_levy(&s, P0, Resource::Iron) >= 2);
    // A shortage blames the Levy, not a missing deposit or Mine.
    assert_eq!(
        crate::resources::levy_text(&s, P0, Resource::Iron),
        Some(format!(
            "the Levy takes all your Iron until turn {}.",
            paid_on + LEVY_TURNS + 1
        ))
    );
    let mut turns = 0;
    let mut ended = None;
    while units.iter().all(|u| unsupplied(&s, *u)) {
        assert_eq!(crate::resources::supplied(&s, P0, Resource::Iron), 0);
        assert!(ended.is_none(), "unsupplied until the Levy ends");
        turns += 1;
        assert!(turns <= 100);
        let resolved = s.turn;
        let (next, events) = turn(&s, Vec::new());
        if events.contains(&Event::LevyEnded { player: P0 }) {
            ended = Some(resolved);
        }
        s = next;
    }
    assert_eq!(turns, LEVY_TURNS, "the units fight unsupplied for 30 turns");
    assert_eq!(ended, Some(paid_on + LEVY_TURNS));
    // The first turn with supply again is the one the Pay plate names (app `payRows`: turn paid + turns + 1).
    assert_eq!(s.turn, paid_on + LEVY_TURNS + 1);
    assert_eq!(s.player(P0).levy, None);
    assert!(units.iter().all(|u| !unsupplied(&s, *u)));
    assert!(crate::resources::supplied(&s, P0, Resource::Iron) >= 2);
    assert_eq!(crate::resources::levy_text(&s, P0, Resource::Iron), None);
}

/// Import only: with no working deposit of its own, the Levy takes a lease's supply. The panel
/// shows the import, then the Levy taking it, and the advice blames the Levy until it ends.
#[test]
fn a_levy_on_imported_supply_blames_the_levy_and_ends_cleanly() {
    let (mut s, _) = levy_game(2, 2);
    s.map.get_mut(at(4, 3)).unwrap().resource = None;
    let theirs = s.cities[&capital(&s, P1)].pos;
    let ours = s.cities[&capital(&s, P0)].pos;
    crate::roads::connect(&mut s.map, ours, &[theirs]);
    // The supply breakdown only forecasts imports over explored routes.
    for i in 0..s.map.len() {
        s.player_mut(P0).explored.set(i);
    }
    s.map.get_mut(theirs).unwrap().resource = Some(Resource::Iron);
    s.player_mut(P1)
        .techs
        .extend([TechId::BronzeWorking, TechId::IronWorking]);
    let d = s.diplomacy.as_mut().expect("diplomacy is on");
    for r in &mut d.relations {
        r.state = crate::diplomacy::RelationState::Peace;
    }
    d.resource_deals.push(crate::diplomacy::ActiveResourceDeal {
        from: P1,
        to: P0,
        resource: Resource::Iron,
        amount: 1,
        turns_left: 20,
    });
    assert_eq!(
        crate::resources::supplied_ignoring_levy(&s, P0, Resource::Iron),
        0
    );
    assert_eq!(crate::resources::supplied(&s, P0, Resource::Iron), 1);
    assert_eq!(crate::resources::levy_text(&s, P0, Resource::Iron), None);
    s.player_mut(P0).levy = Some(Levy {
        until: s.turn + 10,
        resources: vec![Resource::Iron],
    });
    assert_eq!(crate::resources::supplied(&s, P0, Resource::Iron), 0);
    assert_eq!(
        crate::resources::levy_text(&s, P0, Resource::Iron),
        Some(format!(
            "the Levy takes all your Iron until turn {}.",
            s.turn + 11
        ))
    );
    let iron = crate::player_view(&s, P0)
        .supply
        .into_iter()
        .find(|x| x.resource == Resource::Iron)
        .unwrap();
    let rows: Vec<i32> = iron.supplied.parts.iter().map(|(_, v)| *v).collect();
    assert_eq!(rows, [1, -1]);
    assert!(iron.supplied.parts[0].0.starts_with("Imported from "));
    assert!(
        iron.supplied.parts[1]
            .0
            .starts_with("Given up for the Levy until turn ")
    );
    assert_eq!(iron.supplied.total, 0);
    // Once the Levy ends the import supplies again and the ordinary advice returns.
    s.player_mut(P0).levy = None;
    assert_eq!(crate::resources::levy_text(&s, P0, Resource::Iron), None);
    assert_eq!(crate::resources::supplied(&s, P0, Resource::Iron), 1);
}

/// No source at all: a Levy on a resource the empire has none of keeps the ordinary advice.
#[test]
fn a_levy_with_nothing_to_take_keeps_the_ordinary_advice() {
    let (mut s, _) = levy_game(2, 0);
    s.map.get_mut(at(4, 3)).unwrap().resource = None;
    s.player_mut(P0).levy = Some(Levy {
        until: s.turn + 10,
        resources: vec![Resource::Iron],
    });
    assert_eq!(crate::resources::levy_text(&s, P0, Resource::Iron), None);
}

#[test]
fn a_levy_needs_a_deposit_and_units_that_use_it() {
    // One unit short.
    let (s, _) = levy_game(2, 1);
    assert_eq!(
        refusal(&s, pay(2)),
        "The Levy needs 2 units that use Iron; you have 1"
    );
    let line = &crate::player_view(&s, P0).objective_progress[0];
    assert_eq!((line.current, line.target, line.ready), (1, 2, Some(false)));
    // No deposit.
    let (mut s, _) = levy_game(2, 2);
    s.map.get_mut(at(4, 3)).unwrap().resource = None;
    assert_eq!(
        refusal(&s, pay(2)),
        "The Levy needs a deposit of Iron in your land"
    );
    // A deposit the empire cannot use yet is no deposit.
    let (mut s, _) = levy_game(2, 2);
    s.player_mut(P0).techs.remove(&TechId::IronWorking);
    if crate::resources::supplied_ignoring_levy(&s, P0, Resource::Iron) == 0 {
        assert!(refusal(&s, pay(2)).contains("needs a deposit"));
    }
}

#[test]
fn hangared_aircraft_count_toward_a_levy() {
    // Two Pikemen on the map and one craft in a hangar that uses a held strategic resource:
    // the 2-VP Levy sees all three units and can be paid.
    let (mut s, _) = levy_game(8, 2);
    let city = capital(&s, P0);
    s.aircraft.push(crate::state::Aircraft {
        id: UnitId(9_000),
        kind: UnitKind::Biplane,
        city,
        hp: 100,
        xp: 0,
        promotions: Vec::new(),
        name: None,
        record: Default::default(),
    });
    // Add an improved Oil deposit so the Biplane's Oil is supplied before the Levy.
    s.player_mut(P0).techs.insert(TechId::Combustion);
    let oil_tile = s.map.get_mut(at(4, 4)).unwrap();
    oil_tile.resource = Some(Resource::Oil);
    oil_tile.owner = Some(P0);
    oil_tile.city = Some(city);
    oil_tile.improved = true;
    crate::resources::update_supply(&mut s, &mut Vec::new());

    let view = crate::player_view(&s, P0);
    let line = view.objective_progress.iter().find(|l| l.era == 8).unwrap();
    assert_eq!(
        (line.current, line.units_hit, line.ready),
        (3, 3, Some(true))
    );

    let (after, events) = turn(&s, vec![pay(8)]);
    assert_eq!(scores(&events, P0).len(), 1);
    let after_view = crate::player_view(&after, P0);
    assert_eq!(after_view.aircraft[0].unsupplied, Some(Resource::Oil));
}

#[test]
fn a_tribute_is_checked_against_the_gold_the_turns_purchases_leave() {
    let mut s = card_game(Objective::Tribute, 2, 2);
    let city = capital(&s, P0);
    for i in 0..s.map.len() {
        s.player_mut(P0).explored.set(i);
    }
    let tile = s
        .map
        .hexes()
        .find(|h| crate::rules::cities::buy_tile_blocker(&s, &s.cities[&city], *h).is_none())
        .expect("a tile the capital can buy");
    let price = crate::rules::cities::tile_price(&s.cities[&city], tile);
    assert!(price > 0);
    let buy = Order::BuyTile { city, tile };
    // Enough for either, not for both: the purchase comes first, so the Tribute is refused.
    s.player_mut(P0).gold = 320;
    let errs = errors(&s, &[buy.clone(), pay(2)]);
    assert_eq!(errs.len(), 1, "{errs:?}");
    assert_eq!(errs[0].index, 1);
    assert!(errs[0].message.starts_with("The Tribute costs 320 Gold"));
    // Enough for both: both stand, and the turn resolves them.
    s.player_mut(P0).gold = 320 + price;
    assert!(errors(&s, &[buy.clone(), pay(2)]).is_empty());
    let (_, events) = turn(&s, vec![buy, pay(2)]);
    assert_eq!(scores(&events, P0).len(), 1);
    assert!(failures(&events, P0).is_empty());
}

#[test]
fn a_levy_counts_a_unit_bought_the_same_turn() {
    let (mut s, _) = levy_game(2, 1);
    assert!(refusal(&s, pay(2)).contains("you have 1"));
    let buy = Order::BuyItem {
        city: capital(&s, P0),
        item: crate::ProductionItem::Unit {
            unit: UnitKind::Pikeman,
        },
    };
    s.player_mut(P0).gold = 5_000;
    assert!(errors(&s, std::slice::from_ref(&buy)).is_empty());
    // The purchase comes first, so the Levy sees two units: the orders stand and the turn
    // resolves them.
    assert!(errors(&s, &[buy.clone(), pay(2)]).is_empty());
    assert!(errors(&s, &[pay(2), buy.clone()]).is_empty());
    let (_, events) = turn(&s, vec![buy, pay(2)]);
    assert_eq!(scores(&events, P0).len(), 1);
    assert!(failures(&events, P0).is_empty());
}

#[test]
fn a_two_vp_levy_takes_every_strategic_resource_and_needs_three_users() {
    let (mut s, units) = levy_game(8, 2);
    assert_eq!(
        refusal(&s, pay(8)),
        "The Levy needs 3 units that use a strategic resource; you have 2"
    );
    // A unit whose resource the empire has no deposit of gives nothing up: it does not count.
    let other = UnitKind::ALL
        .into_iter()
        .find(|k| crate::resources::unit_need(*k).is_some_and(|r| r != Resource::Iron))
        .expect("a unit that uses another resource");
    let idle = crate::game::spawn_unit(&mut s, P0, other, at(3, 5));
    assert!(refusal(&s, pay(8)).contains("you have 2"));
    s.units.remove(&idle);
    let third = crate::game::spawn_unit(&mut s, P0, UnitKind::Pikeman, at(2, 5));
    assert!(errors(&s, &[pay(8)]).is_empty());
    let (after, events) = turn(&s, vec![pay(8)]);
    assert_eq!(
        scores(&events, P0),
        [(
            8,
            2,
            "Gave up every strategic resource for 30 turns".to_string()
        )]
    );
    assert_eq!(
        after.player(P0).levy.as_ref().unwrap().resources,
        Resource::STRATEGIC
    );
    for resource in Resource::STRATEGIC {
        assert_eq!(crate::resources::supplied(&after, P0, resource), 0);
    }
    assert!(units.iter().chain([&third]).all(|u| unsupplied(&after, *u)));
}

// Emigration.

/// P0 with cities of these populations (the first is its capital).
fn emigration_game(era: u8, now: u8, pops: &[i32]) -> (GameState, Vec<CityId>) {
    let mut s = card_game(Objective::Emigration, era, now);
    let mut ids = vec![capital(&s, P0)];
    for site in [at(9, 3), at(3, 9), at(9, 9), at(15, 3)]
        .into_iter()
        .take(pops.len() - 1)
    {
        ids.push(found(&mut s, P0, site));
    }
    for (id, pop) in ids.iter().zip(pops) {
        let c = s.cities.get_mut(id).unwrap();
        c.population = *pop;
        c.food_stored = 3;
    }
    (s, ids)
}

#[test]
fn emigration_halves_the_largest_cities() {
    let (s, ids) = emigration_game(2, 4, &[7, 9, 3, 6]);
    assert_eq!(price_now(&s, 2).unwrap().1, Price::People { cities: 2 });
    assert_eq!(emigration_plan(&s, P0, 2), [(ids[1], 4), (ids[0], 3)]);
    let line = crate::player_view(&s, P0)
        .objective_progress
        .into_iter()
        .find(|p| p.era == 2)
        .unwrap();
    assert_eq!(line.cities, [(ids[1], 4), (ids[0], 3)]);
    assert_eq!((line.current, line.target, line.ready), (2, 2, Some(true)));
    assert!(errors(&s, &[pay(2)]).is_empty());
    let mut events = Vec::new();
    let mut paid = s.clone();
    super::pay(&mut paid, P0, 2, &[], &mut events);
    assert_eq!(
        scores(&events, P0),
        [(2, 1, "7 people left its 2 largest cities".to_string())]
    );
    let pops: Vec<i32> = ids.iter().map(|c| paid.cities[c].population).collect();
    assert_eq!(pops, [4, 5, 3, 6], "odd sizes keep the larger half");
    for id in [ids[0], ids[1]] {
        let c = &paid.cities[&id];
        assert_eq!(c.food_stored, 0);
        assert!(c.grown_tiles.len() < c.population.max(1) as usize);
    }
    assert_eq!(paid.cities[&ids[3]].food_stored, 3);
    crate::validation::check_state(&paid).expect("a consistent state");

    // The same through the turn engine: the two largest are about half, the others are not hit.
    let (control, _) = turn(&s, Vec::new());
    let (after, events) = turn(&s, vec![pay(2)]);
    assert_eq!(
        scores(&events, P0),
        [(2, 1, "7 people left its 2 largest cities".to_string())]
    );
    assert!(after.cities[&ids[0]].population <= 4);
    assert!(after.cities[&ids[1]].population <= 5);
    for id in [ids[2], ids[3]] {
        assert_eq!(after.cities[&id].population, control.cities[&id].population);
    }
    crate::validation::check_state(&after).expect("a consistent state");
}

#[test]
fn emigration_releases_the_territory_the_smaller_city_cannot_hold() {
    let (mut s, ids) = emigration_game(2, 2, &[8]);
    let home = ids[0];
    // Grow the borders to what 8 people hold.
    let mut ring: Vec<Hex> = s.cities[&home]
        .pos
        .within(2)
        .into_iter()
        .filter(|h| s.map.get(*h).is_some_and(|t| t.city.is_none()))
        .collect();
    ring.truncate(7);
    for h in &ring {
        let t = s.map.get_mut(*h).unwrap();
        t.owner = Some(P0);
        t.city = Some(home);
    }
    s.cities.get_mut(&home).unwrap().grown_tiles = ring.clone();
    let mut events = Vec::new();
    super::pay(&mut s, P0, 2, &[], &mut events);
    let c = &s.cities[&home];
    assert_eq!(c.population, 4);
    assert_eq!(c.grown_tiles.len(), 3, "a city of 4 holds 3 grown tiles");
    let released = ring
        .iter()
        .filter(|h| s.map.get(**h).unwrap().city != Some(home))
        .count();
    assert_eq!(released, 4);
}

#[test]
fn emigration_needs_enough_cities_of_four_or_more_people() {
    assert_eq!(EMIGRATION_MIN_POPULATION, 4);
    let (s, _) = emigration_game(2, 4, &[9, 3, 3]);
    assert_eq!(
        refusal(&s, pay(2)),
        "Emigration needs 2 cities of 4 or more people; you have 1"
    );
    let (s, _) = emigration_game(2, 2, &[3]);
    assert_eq!(
        refusal(&s, pay(2)),
        "Emigration needs 1 city of 4 or more people; you have 0"
    );
    // A city of exactly 4 can pay: it keeps 2.
    let (s, ids) = emigration_game(2, 2, &[4]);
    assert_eq!(emigration_plan(&s, P0, 1), [(ids[0], 2)]);
    assert!(errors(&s, &[pay(2)]).is_empty());
    // Ties go to the lower city id.
    let (s, ids) = emigration_game(2, 2, &[6, 6]);
    assert_eq!(emigration_plan(&s, P0, 1), [(ids[0].min(ids[1]), 3)]);
}

// One card a turn, and what cannot be paid.

#[test]
fn only_one_age_card_is_paid_in_a_turn() {
    let s = game_where(3, |s| {
        card_of(s, 2) == Some(Objective::Tribute) && card_of(s, 3) == Some(Objective::Emigration)
    });
    let mut s = s;
    let home = capital(&s, P0);
    s.cities.get_mut(&home).unwrap().population = 8;
    assert!(errors(&s, &[pay(2)]).is_empty());
    assert!(errors(&s, &[pay(3)]).is_empty());
    let both = [pay(2), pay(3)];
    let errs = errors(&s, &both);
    assert_eq!(errs.len(), 1);
    assert_eq!(
        (errs[0].index, errs[0].message.as_str()),
        (1, "Only one Age card can be paid in a turn")
    );
    // Sent anyway: the first is paid, the second fails.
    let (after, events) = turn(&s, both.to_vec());
    assert_eq!(scores(&events, P0).len(), 1);
    assert_eq!(scores(&events, P0)[0].0, 2);
    assert_eq!(
        failures(&events, P0),
        ["Only one Age card can be paid in a turn"]
    );
    assert!(after.player(P0).eras[&3].scored.is_none());
    assert_eq!(after.cities[&home].population.min(8), 8, "nobody left");
    // The other card is paid on a later turn.
    let (after, events) = turn(&after, vec![pay(3)]);
    assert_eq!(scores(&events, P0).len(), 1);
    assert_eq!(scores(&events, P0)[0].0, 3);
    assert_eq!(scoring::team_vp(&after, after.team_of(P0)), 2);
}

/// A capture card met on the turn another card is paid scores the turn after.
#[test]
fn a_capture_card_waits_a_turn_when_another_card_was_paid() {
    let mut s = game_where(3, |s| {
        card_of(s, 2) == Some(Objective::Tribute) && fight_card(&era_objectives(s, 3))
    });
    win_fights(&mut s, P0);
    let (s, events) = turn(&s, vec![pay(2)]);
    assert_eq!(scores(&events, P0).len(), 1);
    assert_eq!(scores(&events, P0)[0].0, 2);
    let (_, events) = turn(&s, Vec::new());
    assert_eq!(scores(&events, P0).len(), 1);
    assert_eq!(scores(&events, P0)[0].0, 3);
}

#[test]
fn an_age_that_has_not_begun_or_is_already_scored_cannot_be_paid() {
    let s = card_game(Objective::Tribute, 2, 2);
    for era in [0, 1, 3, 9, 10, 200] {
        assert_eq!(refusal(&s, pay(era)), "That Age has not begun", "{era}");
    }
    let (after, events) = turn(&s, vec![pay(3)]);
    assert!(scores(&events, P0).is_empty());
    assert_eq!(failures(&events, P0), ["That Age has not begun"]);
    assert!(!after.player(P0).eras.contains_key(&3));
    let (after, _) = turn(&s, vec![pay(2)]);
    assert_eq!(refusal(&after, pay(2)), "You have already scored that Age");
    let gold = after.player(P0).gold;
    let (control, _) = turn(&after, Vec::new());
    let (again, events) = turn(&after, vec![pay(2)]);
    assert!(scores(&events, P0).is_empty());
    assert_eq!(again.player(P0).gold, control.player(P0).gold);
    assert!(gold > 0);
    assert_eq!(scoring::team_vp(&again, again.team_of(P0)), 1);
    // An eliminated or unknown empire pays nothing.
    assert!(!validate_orders(&s, PlayerId(7), &[pay(2)]).is_empty());
}

#[test]
fn a_capture_card_cannot_be_paid() {
    for (card, name) in [
        (Objective::Breach, "Breach"),
        (Objective::HumbleTheMighty, "Humble the mighty"),
    ] {
        let mut s = card_game(card, 2, 2);
        assert_eq!(
            refusal(&s, pay(2)),
            format!("{name} is scored by the capture itself, not paid")
        );
        let (after, events) = turn(&s, vec![pay(2)]);
        assert!(scores(&events, P0).is_empty());
        assert!(after.player(P0).eras[&2].scored.is_none());
        // The view never calls a capture card payable; it is ready once the capture is made.
        let line = &crate::player_view(&s, P0).objective_progress[0];
        assert_eq!((line.ready, line.blocker.clone()), (Some(false), None));
        win_fights(&mut s, P0);
        let line = &crate::player_view(&s, P0).objective_progress[0];
        assert_eq!(line.ready, Some(true));
    }
}

#[test]
fn a_two_vp_capture_card_needs_two_captures() {
    for card in [Objective::Breach, Objective::HumbleTheMighty] {
        let mut s = card_game(card, 8, 8);
        assert_eq!(price_now(&s, 8).unwrap().1, Price::Captures { cities: 2 });
        // An earlier Age may hold the other capture card; only the Modern Age's is counted.
        let eighth = |events: &[Event]| -> Vec<(u8, u8, String)> {
            scores(events, P0)
                .into_iter()
                .filter(|(era, ..)| *era == 8)
                .collect()
        };
        let capture = |s: &mut GameState| {
            let f = &mut s.player_mut(P0).fight;
            f.walled += 1;
            f.humbled += 1;
        };
        capture(&mut s);
        assert_eq!(progress(&s, P0, 8), (1, 2));
        assert!(eighth(&run(&mut s)).is_empty(), "one is not enough");
        assert!(s.player(P0).eras[&8].scored.is_none());
        capture(&mut s);
        let scored = eighth(&run(&mut s));
        assert_eq!(scored.len(), 1);
        assert_eq!(scored[0].1, 2);
        assert!(
            scored[0].2.starts_with("Captured 2 cities"),
            "{}",
            scored[0].2
        );
        assert!(scoring::vp(&s, P0).contains(&(VpSource::EraObjective { era: 8 }, 2)));
    }
}

// Records.

#[test]
fn records_from_before_the_pay_order_still_load() {
    // A player record with no Treatise or Levy is what an older record holds.
    let s = card_game(Objective::Tribute, 2, 2);
    let json = serde_json::to_value(&s).unwrap();
    for player in json["players"].as_array().unwrap() {
        for key in ["treatise", "levy"] {
            assert!(player.get(key).is_none(), "{key} is written only when set");
        }
    }
    let back: GameState = serde_json::from_value(json).unwrap();
    assert_eq!(back.player(P0).treatise, None);
    assert_eq!(back.player(P0).levy, None);
    // And a record that holds them round-trips.
    let mut held = s.clone();
    let p = held.player_mut(P0);
    p.treatise = Some(Treatise {
        era: 2,
        price: 300,
        paid: 20,
    });
    p.levy = Some(Levy {
        until: 44,
        resources: vec![Resource::Iron],
    });
    let back: GameState = serde_json::from_str(&serde_json::to_string(&held).unwrap()).unwrap();
    assert_eq!(back.player(P0).treatise, held.player(P0).treatise);
    assert_eq!(back.player(P0).levy, held.player(P0).levy);

    // A score event from before cards had a VP value or a "how".
    let old = r#"{"type":"EraObjectiveScored","player":0,"era":2,"slot":0,"objective":"Frontier: hold 30 tiles"}"#;
    let event: Event = serde_json::from_str(old).unwrap();
    assert_eq!(
        event,
        Event::EraObjectiveScored {
            player: P0,
            era: 2,
            slot: 0,
            objective: "Frontier: hold 30 tiles".into(),
            vp: 1,
            how: String::new(),
        }
    );
    // A Pay order with no units is written without the list and reads back.
    let order = pay(4);
    let text = serde_json::to_string(&order).unwrap();
    assert_eq!(
        text,
        r#"{"type":"Action","action":{"action":"PayAgeCard","era":4}}"#
    );
    assert_eq!(serde_json::from_str::<Order>(&text).unwrap(), order);
    let order = pay_with(4, &[UnitId(3), UnitId(9)]);
    let text = serde_json::to_string(&order).unwrap();
    assert_eq!(serde_json::from_str::<Order>(&text).unwrap(), order);
    // Card kinds and prices on the wire.
    assert_eq!(
        serde_json::to_string(&Objective::HumbleTheMighty).unwrap(),
        r#"{"kind":"HumbleTheMighty"}"#
    );
    assert_eq!(
        serde_json::to_string(&Price::Gold { amount: 320 }).unwrap(),
        r#"{"price":"Gold","amount":320}"#
    );
}

/// Every payment is public: each rival is shown the score, the Treatise and the endings.
#[test]
fn payments_are_public() {
    let s = card_game(Objective::Tribute, 2, 2);
    let (after, events) = turn(&s, vec![pay(2)]);
    let (before, now) = (crate::player_view(&s, P1), crate::player_view(&after, P1));
    let shown = |events: &[Event]| -> Vec<Event> {
        crate::event_visibility::visible_events(events, &before, &now)
            .into_iter()
            .filter_map(|v| match v {
                crate::event_visibility::VisibleEvent::Decisive(d) => Some(d.event),
                crate::event_visibility::VisibleEvent::Complete(e) => Some(e),
                crate::event_visibility::VisibleEvent::Spatial(_) => None,
            })
            .collect()
    };
    assert_eq!(scores(&shown(&events), P0).len(), 1);
    for event in [
        Event::TreatiseBegun {
            player: P0,
            era: 2,
            price: 10,
            paid: 1,
        },
        Event::LevyEnded { player: P0 },
    ] {
        assert_eq!(shown(std::slice::from_ref(&event)), [event]);
    }
}

// The Inca's Tribute in Food.

/// Food made beyond what its people eat this turn by each of `p`'s cities, summed (what a Food
/// Tribute takes).
fn spare_food(s: &GameState, p: PlayerId) -> u32 {
    s.cities_of(p)
        .filter(|c| c.resistance == 0)
        .map(|c| {
            (crate::economy::city_totals(s, c).food - data::FOOD_PER_POP * c.population).max(0)
                as u32
        })
        .sum()
}

#[test]
fn the_inca_pay_the_tribute_in_food_and_their_cities_do_not_grow_until_it_is_paid() {
    let mut s = card_game(Objective::Tribute, 2, 2);
    s.player_mut(P0).faction = Faction::Inca;
    s.player_mut(P0).gold = 0;
    // Everyone else still reads the Gold price; the Inca read it in Food, one for one.
    assert_eq!(price_now(&s, 2).unwrap().1, Price::Gold { amount: 320 });
    assert_eq!(price_for(&s, P0, 2).unwrap().1, Price::Food { amount: 320 });
    assert_eq!(price_for(&s, P1, 2).unwrap().1, Price::Gold { amount: 320 });
    let view = crate::player_view(&s, P0);
    let card = &view.eras[0].objectives[0];
    assert_eq!(card.price, Some(Price::Food { amount: 320 }));
    assert_eq!(card.next_price, Some(Price::Food { amount: 450 }));
    assert_eq!(
        card.text,
        "Tribute: pay 320 Food. Your cities don't grow until it is paid"
    );
    assert_eq!(
        crate::player_view(&s, P1).eras[0].objectives[0].price,
        Some(Price::Gold { amount: 320 })
    );
    assert!(
        view.objective_progress[0].blocker.is_none(),
        "{:?}",
        view.objective_progress[0].blocker
    );
    assert!(errors(&s, &[pay(2)]).is_empty());

    let city = capital(&s, P0);
    let (mut after, events) = turn(&s, vec![pay(2)]);
    assert!(events.contains(&Event::TributeBegun {
        player: P0,
        era: 2,
        price: 320,
    }));
    assert!(scores(&events, P0).is_empty(), "paid by later surplus");
    assert!(refusal(&after, pay(2)).contains("already paying a Tribute"));
    let seen = crate::player_view(&after, P1);
    assert_eq!(
        seen.players
            .iter()
            .find(|p| p.id == P0)
            .unwrap()
            .food_tribute,
        after.player(P0).food_tribute,
        "public"
    );
    let detail = crate::player_view(&after, P0)
        .cities
        .into_iter()
        .find(|c| c.id == city)
        .unwrap()
        .detail
        .unwrap();
    assert_eq!(
        detail.turns_to_grow, None,
        "no growth forecast while paying"
    );

    let mut turns = 0;
    let events = loop {
        let before = after.player(P0).food_tribute.unwrap().paid;
        let spare = spare_food(&after, P0);
        let (stored, pop) = {
            let c = &after.cities[&city];
            (c.food_stored, c.population)
        };
        let (next, events) = turn(&after, Vec::new());
        after = next;
        turns += 1;
        assert!(turns < 400, "the Tribute is paid in the end");
        let c = &after.cities[&city];
        assert_eq!(
            (c.food_stored, c.population),
            (stored, pop),
            "the capital neither grows nor stores Food"
        );
        if !scores(&events, P0).is_empty() {
            break events;
        }
        assert_eq!(after.player(P0).food_tribute.unwrap().paid, before + spare);
    };
    assert_eq!(scores(&events, P0), [(2, 1, "Paid 320 Food".to_string())]);
    assert_eq!(after.player(P0).food_tribute, None);
    assert!(after.player(P0).eras[&2].scored.is_some());
    assert_eq!(after.player(P0).gold, 0);
    // Growth resumes.
    let stored = after.cities[&city].food_stored;
    let (resumed, _) = turn(&after, Vec::new());
    let c = &resumed.cities[&city];
    assert!(c.food_stored > stored || c.population > after.cities[&city].population);
}

#[test]
fn a_city_with_banked_food_above_its_threshold_does_not_grow_while_the_food_tribute_runs() {
    let mut s = card_game(Objective::Tribute, 2, 2);
    s.player_mut(P0).faction = Faction::Inca;
    s.player_mut(P0).gold = 0;
    let city = capital(&s, P0);
    let (mut after, _) = turn(&s, vec![pay(2)]);
    assert!(after.player(P0).food_tribute.is_some());
    // Bank more Food than the next growth needs.
    let threshold = crate::economy::growth_threshold(&after, &after.cities[&city]).total;
    after.cities.get_mut(&city).unwrap().food_stored = threshold + 5;
    let pop = after.cities[&city].population;
    let (next, events) = turn(&after, Vec::new());
    assert!(spare_food(&after, P0) > 0, "the capital has a surplus");
    let c = &next.cities[&city];
    assert_eq!(
        (c.population, c.food_stored),
        (pop, threshold + 5),
        "{events:?}"
    );
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::CityGrew { city: id, .. } if *id == city))
    );
}

#[test]
fn a_food_tribute_being_paid_keeps_the_price_it_was_ordered_at_when_a_new_age_begins() {
    let mut s = card_game(Objective::Tribute, 2, 2);
    s.player_mut(P0).faction = Faction::Inca;
    s.player_mut(P0).gold = 0;
    let (mut after, _) = turn(&s, vec![pay(2)]);
    assert_eq!(after.player(P0).food_tribute.unwrap().price, 320);
    // A rival reveals the next Age: the open card's price rises for everyone else.
    let now = after.turn;
    after.player_mut(P1).eras.insert(
        3,
        EraRecord {
            entered: now,
            base: Default::default(),
            scored: None,
        },
    );
    assert_eq!(price_now(&after, 2).unwrap().1, Price::Gold { amount: 450 });
    assert_eq!(
        price_for(&after, P0, 2).unwrap().1,
        Price::Food { amount: 320 }
    );
    let view = crate::player_view(&after, P0);
    let card = view.eras.iter().find(|e| e.era == 2).unwrap();
    assert_eq!(
        card.objectives[0].text,
        "Tribute: pay 320 Food. Your cities don't grow until it is paid"
    );
    // When it completes, the scored card names the price it was ordered at.
    after.player_mut(P0).food_tribute.as_mut().unwrap().paid = 319;
    let mut events = Vec::new();
    for _ in 0..20 {
        let (next, ev) = turn(&after, Vec::new());
        after = next;
        if !scores(&ev, P0).is_empty() {
            events = ev;
            break;
        }
    }
    let scored = events
        .iter()
        .find_map(|e| match e {
            Event::EraObjectiveScored {
                player,
                objective,
                how,
                ..
            } if *player == P0 => Some((objective.clone(), how.clone())),
            _ => None,
        })
        .expect("the Tribute scores");
    assert_eq!(
        scored,
        (
            "Tribute: pay 320 Food. Your cities don't grow until it is paid".to_string(),
            "Paid 320 Food".to_string()
        )
    );
}

#[test]
fn a_city_at_zero_surplus_or_a_small_deficit_with_banked_food_does_not_grow_while_the_food_tribute_runs()
 {
    let mut s = card_game(Objective::Tribute, 2, 2);
    s.player_mut(P0).faction = Faction::Inca;
    s.player_mut(P0).gold = 0;
    let city = capital(&s, P0);
    let (base, _) = turn(&s, vec![pay(2)]);
    assert!(base.player(P0).food_tribute.is_some());
    let food = crate::economy::city_totals(&base, &base.cities[&city]).food;
    // Raise the population until the city's Food is at or just under what its people eat.
    let mut checked = 0;
    for extra in 0..12 {
        let mut st = base.clone();
        let pop = st.cities[&city].population + extra;
        st.cities.get_mut(&city).unwrap().population = pop;
        let net =
            crate::economy::city_totals(&st, &st.cities[&city]).food - data::FOOD_PER_POP * pop;
        if !(-3..=0).contains(&net) {
            continue;
        }
        let threshold = crate::economy::growth_threshold(&st, &st.cities[&city]).total;
        st.cities.get_mut(&city).unwrap().food_stored = threshold + 10;
        let detail = crate::player_view(&st, P0)
            .cities
            .into_iter()
            .find(|c| c.id == city)
            .unwrap()
            .detail
            .unwrap();
        assert_eq!(
            detail.turns_to_grow, None,
            "no growth forecast at net {net}"
        );
        let (next, events) = turn(&st, Vec::new());
        let c = &next.cities[&city];
        assert_eq!(c.population, pop, "net {net}, food {food}: {events:?}");
        assert_eq!(
            c.food_stored,
            threshold + 10 + net,
            "a deficit eats the store"
        );
        checked += 1;
    }
    assert!(checked > 0, "found a zero or small-deficit population");
}
