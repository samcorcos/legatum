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

fn wall(s: &mut GameState, city: CityId) {
    let c = s.cities.get_mut(&city).unwrap();
    c.buildings.insert(BuildingKind::Walls);
    c.walls_level = 1;
}

const WALLS: ProductionItem = ProductionItem::Building {
    building: BuildingKind::Walls,
};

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
fn a_card_is_worth_one_vp_until_the_machine_age_and_two_from_then_on() {
    for era in 2..=5 {
        assert_eq!(card_vp(era), 1);
    }
    for era in 6..=data::era_count() {
        assert_eq!(card_vp(era), 2);
    }
    assert_eq!(TWO_VP_FROM_ERA, 6);
}

#[test]
fn the_price_is_the_price_of_the_age_in_which_the_card_is_paid() {
    let gold = |card_era: u8, pay_era: u8| match Objective::Tribute.price(card_era, pay_era, 100) {
        Price::Gold { amount } => amount,
        other => panic!("{other:?}"),
    };
    // The 1 VP track: a Classical card paid in each Age from its own to the last.
    let one: Vec<u32> = (2..=9).map(|pay| gold(2, pay)).collect();
    assert_eq!(one, [320, 450, 600, 760, 920, 1080, 1240, 1400]);
    // A later 1 VP card starts on the same track at its own Age.
    assert_eq!(gold(5, 5), 760);
    assert_eq!(gold(5, 9), 1400);
    // The 2 VP track.
    let two: Vec<u32> = (6..=9).map(|pay| gold(6, pay)).collect();
    assert_eq!(two, [1400, 1600, 1900, 2100]);
    assert_eq!(gold(8, 8), 1900);
    // Never cheaper than in the card's own Age, whatever Age is asked for.
    assert_eq!(gold(4, 2), gold(4, 4));

    let count =
        |card: Objective, card_era: u8, pay_era: u8| match card.price(card_era, pay_era, 100) {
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
        let two: Vec<u16> = (6..=9).map(|pay| count(card, 6, pay)).collect();
        assert_eq!(two, [3, 3, 4, 4], "{card:?}");
    }

    // A Treatise costs the pay Age's two dearest technologies (three for a 2 VP card).
    let science =
        |card_era: u8, pay_era: u8| match Objective::Treatise.price(card_era, pay_era, 100) {
            Price::Science { amount } => amount,
            other => panic!("{other:?}"),
        };
    for pay in 2..=9u8 {
        let mut costs: Vec<i32> = crate::eras::TECHS
            .iter()
            .filter(|t| t.era + 1 == pay)
            .map(|t| t.cost)
            .collect();
        costs.sort_unstable();
        costs.reverse();
        assert_eq!(science(2, pay), (costs[0] + costs[1]) as u32, "Age {pay}");
        if pay >= 6 {
            assert_eq!(
                science(6, pay),
                (costs[0] + costs[1] + costs[2]) as u32,
                "Age {pay}"
            );
            assert!(science(6, pay) > science(2, pay));
        }
        if pay > 2 {
            assert!(science(2, pay) > science(2, pay - 1), "waiting costs more");
        }
    }

    // A Levy takes the pay Age's resource; a 2 VP Levy takes every strategic resource.
    assert_eq!(
        Objective::Levy.price(2, 2, 100),
        Price::Supply {
            resources: vec![Resource::Iron],
            turns: LEVY_TURNS
        }
    );
    assert_eq!(
        Objective::Levy.price(2, 4, 100),
        Price::Supply {
            resources: vec![Resource::Niter],
            turns: LEVY_TURNS
        }
    );
    assert_eq!(
        Objective::Levy.price(6, 6, 100),
        Price::Supply {
            resources: Resource::STRATEGIC.to_vec(),
            turns: LEVY_TURNS
        }
    );
    assert_eq!(
        Objective::OpenGates.price(5, 9, 100),
        Price::Walls {
            all: false,
            turns: GATES_TURNS
        }
    );
    assert_eq!(
        Objective::OpenGates.price(6, 6, 100),
        Price::Walls {
            all: true,
            turns: GATES_TURNS
        }
    );
    for card in [Objective::Breach, Objective::HumbleTheMighty] {
        assert_eq!(card.price(5, 9, 100), Price::Captures { cities: 1 });
        assert_eq!(card.price(6, 6, 100), Price::Captures { cities: 2 });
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
    let s = card_game(Objective::Tribute, 6, 6);
    assert_eq!(
        price_now(&s, 6),
        Some((Objective::Tribute, Price::Gold { amount: 1400 }))
    );
    let before = scoring::team_vp(&s, s.team_of(P0));
    let (control, _) = turn(&s, Vec::new());
    let (after, events) = turn(&s, vec![pay(6)]);
    assert_eq!(scores(&events, P0), [(6, 2, "Paid 1400 Gold".to_string())]);
    assert_eq!(after.player(P0).gold, control.player(P0).gold - 1400);
    assert!(scoring::vp(&after, P0).contains(&(VpSource::EraObjective { era: 6 }, 2)));
    assert_eq!(scoring::team_vp(&after, after.team_of(P0)), before + 2);
    let view = crate::player_view(&after, P1);
    let card = &view.eras.iter().find(|e| e.era == 6).unwrap().objectives[0];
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
            refusal(&s, pay_with(2, &[a, wrong]))
                .contains("Only your own soldiers with 3 promotions"),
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
    assert_eq!(s.player(P0).levy, None);
    assert!(units.iter().all(|u| !unsupplied(&s, *u)));
    assert!(crate::resources::supplied(&s, P0, Resource::Iron) >= 2);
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
fn a_two_vp_levy_takes_every_strategic_resource_and_needs_three_users() {
    let (mut s, units) = levy_game(6, 2);
    assert_eq!(
        refusal(&s, pay(6)),
        "The Levy needs 3 units that use a strategic resource; you have 2"
    );
    // A unit whose resource the empire has no deposit of gives nothing up: it does not count.
    let other = UnitKind::ALL
        .into_iter()
        .find(|k| crate::resources::unit_need(*k).is_some_and(|r| r != Resource::Iron))
        .expect("a unit that uses another resource");
    let idle = crate::game::spawn_unit(&mut s, P0, other, at(3, 5));
    assert!(refusal(&s, pay(6)).contains("you have 2"));
    s.units.remove(&idle);
    let third = crate::game::spawn_unit(&mut s, P0, UnitKind::Pikeman, at(2, 5));
    assert!(errors(&s, &[pay(6)]).is_empty());
    let (after, events) = turn(&s, vec![pay(6)]);
    assert_eq!(
        scores(&events, P0),
        [(
            6,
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

// Open Gates.

#[test]
fn open_gates_takes_down_the_capitals_walls_and_none_rise_for_thirty_turns() {
    let mut s = card_game(Objective::OpenGates, 2, 2);
    s.player_mut(P0).techs.insert(TechId::Masonry);
    let home = capital(&s, P0);
    let other = found(&mut s, P0, at(9, 3));
    let bare = found(&mut s, P0, at(3, 9));
    wall(&mut s, home);
    wall(&mut s, other);
    assert_eq!(gates_plan(&s, P0, false), [home]);
    let line = &crate::player_view(&s, P0).objective_progress[0];
    assert_eq!(line.cities, [(home, 0)]);
    assert_eq!((line.current, line.target, line.ready), (1, 1, Some(true)));
    assert!(errors(&s, &[pay(2)]).is_empty());
    let paid_on = s.turn;
    let (mut s, events) = turn(&s, vec![pay(2)]);
    assert_eq!(
        scores(&events, P0),
        [(
            2,
            1,
            "Took down its capital's Walls for 30 turns".to_string()
        )]
    );
    let gates = Gates {
        until: paid_on + GATES_TURNS,
        all: false,
    };
    assert_eq!(s.player(P0).gates, Some(gates));
    assert_eq!(s.cities[&home].wall_tier(), 0);
    assert_eq!(s.cities[&home].walls_hp(), 0);
    assert_eq!(s.cities[&other].wall_tier(), 1, "only the capital");
    let rival = crate::player_view(&s, P1);
    let seen = rival.players.iter().find(|p| p.id == P0).unwrap();
    assert_eq!(seen.gates, Some(gates));

    // The capital builds and buys no Walls while the gates stand open; other cities may.
    let build = |city: CityId| Order::SetProduction { city, item: WALLS };
    let reason = refusal(&s, build(home));
    assert!(reason.ends_with(&gates_reason(gates)), "{reason}");
    assert!(errors(&s, &[build(bare)]).is_empty());
    assert!(crate::economy::buy_blocker(&s, &s.cities[&home], WALLS).is_some());
    // Walls already under way in the capital do not finish either.
    let mut turns = 0;
    let mut closed = None;
    while crate::economy::production_blocker(&s, &s.cities[&home], WALLS, true).is_some() {
        assert!(closed.is_none());
        turns += 1;
        assert!(turns <= 100);
        let c = s.cities.get_mut(&home).unwrap();
        c.producing = Some(WALLS);
        c.production_stored = 10_000;
        let resolved = s.turn;
        let (next, events) = turn(&s, Vec::new());
        assert_eq!(next.cities[&home].wall_tier(), 0, "turn {resolved}");
        if events.contains(&Event::GatesClosed { player: P0 }) {
            closed = Some(resolved);
        }
        s = next;
    }
    assert_eq!(turns, GATES_TURNS, "no Walls can be ordered for 30 turns");
    assert_eq!(closed, Some(paid_on + GATES_TURNS));
    assert_eq!(s.player(P0).gates, None);
    // The gates are closed: Walls can be built again.
    assert!(errors(&s, &[build(home)]).is_empty());
    let c = s.cities.get_mut(&home).unwrap();
    c.producing = Some(WALLS);
    c.production_stored = 10_000;
    let (s, _) = turn(&s, Vec::new());
    assert_eq!(s.cities[&home].wall_tier(), 1);
}

#[test]
fn open_gates_needs_walls_in_the_capital() {
    let mut s = card_game(Objective::OpenGates, 2, 2);
    let other = found(&mut s, P0, at(9, 3));
    wall(&mut s, other);
    assert_eq!(
        refusal(&s, pay(2)),
        "Open Gates needs Walls in your capital"
    );
    let line = &crate::player_view(&s, P0).objective_progress[0];
    assert_eq!((line.current, line.target, line.ready), (0, 1, Some(false)));
}

#[test]
fn a_two_vp_open_gates_takes_down_every_citys_walls() {
    let mut s = card_game(Objective::OpenGates, 6, 6);
    let home = capital(&s, P0);
    let other = found(&mut s, P0, at(9, 3));
    let bare = found(&mut s, P0, at(3, 9));
    wall(&mut s, home);
    wall(&mut s, other);
    let mut plan = gates_plan(&s, P0, true);
    plan.sort();
    assert_eq!(plan, [home.min(other), home.max(other)]);
    let (s, events) = turn(&s, vec![pay(6)]);
    assert_eq!(
        scores(&events, P0),
        [(
            6,
            2,
            "Took down the Walls of every city for 30 turns".to_string()
        )]
    );
    assert!(s.player(P0).gates.unwrap().all);
    for city in [home, other, bare] {
        assert_eq!(s.cities[&city].wall_tier(), 0);
        assert!(crate::economy::production_blocker(&s, &s.cities[&city], WALLS, true).is_some());
    }
    // The rival's cities are not held open.
    let theirs = capital(&s, P1);
    assert!(gates_open(&s, &s.cities[&theirs]).is_none());
}

/// The Walls of Constantinople raise themselves again after a breach; not while the gates
/// stand open.
#[test]
fn the_walls_of_constantinople_do_not_rise_while_the_gates_stand_open() {
    use crate::rules::test_support::{city, game, hex};
    let mut s = game(&[0, 1]);
    s.setup.seed = age_setup(2, |c| c[0] == Objective::OpenGates).seed;
    s.players[0].faction = Faction::Byzantium;
    s.setup.players[0].faction = Faction::Byzantium;
    know_eras_before(&mut s, P0, 1);
    let home = city(&mut s, 0, hex(3, 3), 8);
    city(&mut s, 1, hex(9, 7), 3);
    s.player_mut(P0).gold = 100_000;
    s.player_mut(P0).techs.insert(TechId::Engineering);
    s.cities.get_mut(&home).unwrap().producing = Some(ProductionItem::Building {
        building: BuildingKind::WallsOfConstantinople,
    });
    crate::rules::cities::produce(&mut s, home, 10_000, &mut Vec::new());
    assert!(s.cities[&home].has_constantinople_walls());
    assert!(s.cities[&home].wall_tier() > 0);
    run(&mut s);
    // Without the card, fallen Walls of Constantinople rise again within a few quiet turns.
    let mut control = s.clone();
    crate::rules::battle::destroy_walls(control.cities.get_mut(&home).unwrap());
    for _ in 0..=crate::combat::CONSTANTINOPLE_WALLS_QUIET_TURNS + 1 {
        control = turn(&control, Vec::new()).0;
    }
    assert!(control.cities[&home].wall_tier() > 0);

    assert!(errors(&s, &[pay(2)]).is_empty());
    let (mut s, events) = turn(&s, vec![pay(2)]);
    assert_eq!(scores(&events, P0).len(), 1);
    assert!(s.cities[&home].has_constantinople_walls());
    let mut closed = false;
    let mut turns = 0;
    while !closed {
        assert_eq!(s.cities[&home].wall_tier(), 0, "turn {}", s.turn);
        let (next, events) = turn(&s, Vec::new());
        closed = events.contains(&Event::GatesClosed { player: P0 });
        s = next;
        turns += 1;
        assert!(turns <= 100);
    }
    assert_eq!(turns, GATES_TURNS);
    // The gates are closed: the Walls rise again by themselves.
    for _ in 0..=crate::combat::CONSTANTINOPLE_WALLS_QUIET_TURNS + 1 {
        s = turn(&s, Vec::new()).0;
    }
    assert!(s.cities[&home].wall_tier() > 0);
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
        let mut s = card_game(card, 6, 6);
        assert_eq!(price_now(&s, 6).unwrap().1, Price::Captures { cities: 2 });
        // An earlier Age may hold the other capture card; only the Machine Age's is counted.
        let sixth = |events: &[Event]| -> Vec<(u8, u8, String)> {
            scores(events, P0)
                .into_iter()
                .filter(|(era, ..)| *era == 6)
                .collect()
        };
        let capture = |s: &mut GameState| {
            let f = &mut s.player_mut(P0).fight;
            f.walled += 1;
            f.humbled += 1;
        };
        capture(&mut s);
        assert_eq!(progress(&s, P0, 6), (1, 2));
        assert!(sixth(&run(&mut s)).is_empty(), "one is not enough");
        assert!(s.player(P0).eras[&6].scored.is_none());
        capture(&mut s);
        let scored = sixth(&run(&mut s));
        assert_eq!(scored.len(), 1);
        assert_eq!(scored[0].1, 2);
        assert!(
            scored[0].2.starts_with("Captured 2 cities"),
            "{}",
            scored[0].2
        );
        assert!(scoring::vp(&s, P0).contains(&(VpSource::EraObjective { era: 6 }, 2)));
    }
}

// Records.

#[test]
fn records_from_before_the_pay_order_still_load() {
    // A player record with no Treatise, Levy or Gates is what an older record holds.
    let s = card_game(Objective::Tribute, 2, 2);
    let json = serde_json::to_value(&s).unwrap();
    for player in json["players"].as_array().unwrap() {
        for key in ["treatise", "levy", "gates"] {
            assert!(player.get(key).is_none(), "{key} is written only when set");
        }
    }
    let back: GameState = serde_json::from_value(json).unwrap();
    assert_eq!(back.player(P0).treatise, None);
    assert_eq!(back.player(P0).levy, None);
    assert_eq!(back.player(P0).gates, None);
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
    p.gates = Some(Gates {
        until: 51,
        all: true,
    });
    let back: GameState = serde_json::from_str(&serde_json::to_string(&held).unwrap()).unwrap();
    assert_eq!(back.player(P0).treatise, held.player(P0).treatise);
    assert_eq!(back.player(P0).levy, held.player(P0).levy);
    assert_eq!(back.player(P0).gates, held.player(P0).gates);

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
        serde_json::to_string(&Objective::OpenGates).unwrap(),
        r#"{"kind":"OpenGates"}"#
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
        Event::GatesClosed { player: P0 },
    ] {
        assert_eq!(shown(std::slice::from_ref(&event)), [event]);
    }
}
