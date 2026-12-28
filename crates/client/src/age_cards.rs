//! World Age cards as the player reads them, and paying one: a port of `app/src/ageCards.ts` (`ageCards`,
//! `priceWords`, `riskLine`, `paymentWords`, `tributeFoodPerTurn`), `app/src/ui/ageCard/payDialog.ts` (`payRows`,
//! `vpAfter`, `firstVeterans`, `toggleVeteran`, `payBlocker`) and `app/src/pointsAvailable.ts` (`turnsToScore`,
//! `recommendedCard` without the advisor's plan). Everything echoes the core (`objectives::Price`, the viewer's
//! `objective_progress`); nothing here adds a rule.
//!
//! The parity test `app/src/client.wasm.test.ts` checks the cards, the pay rows and the blockers against the TS.

use crate::deals::thousands;
use legatum_core::objectives::{Family, Objective, Price};
use legatum_core::orders::Action;
use legatum_core::resources::UNSUPPLIED_STRENGTH_PERCENT;
use legatum_core::view::PlayerView;
use legatum_core::{Order, PlayerId, ProductionItem, UnitId};
use serde::Serialize;

/// "1 veteran", "2 veterans" (TS `counted`).
fn counted(n: i64, word: &str) -> String {
    if n == 1 {
        format!("1 {word}")
    } else {
        format!("{n} {word}s")
    }
}

/// An amount with its thousands grouped, as every Gold figure reads ("1,200").
fn grouped(n: i64) -> String {
    thousands(n as i32)
}

fn resource_name(r: legatum_core::Resource) -> &'static str {
    legatum_core::resources::name(r)
}

/// "Iron", or "strategic resource" for several (TS `resourceWords`).
fn resource_words(resources: &[legatum_core::Resource]) -> String {
    match resources {
        [one] => resource_name(*one).into(),
        _ => "strategic resource".into(),
    }
}

/// A price in a few words, for a button or a line: "450 Gold", "1 veteran", "all your Iron" (TS `priceWords`).
pub fn price_words(price: &Price) -> String {
    match price {
        Price::Gold { amount } => format!("{} Gold", grouped((*amount).into())),
        Price::Food { amount } => format!("{} Food", grouped((*amount).into())),
        Price::Science { amount } => format!("{} Science", grouped((*amount).into())),
        Price::Veterans { units, .. } => counted(i64::from(*units), "veteran"),
        Price::Supply { resources, .. } => match resources.as_slice() {
            [one] => format!("all your {}", resource_name(*one)),
            _ => "every strategic resource".into(),
        },
        Price::People { cities: 1 } => "half of your largest city".into(),
        Price::People { cities } => format!("half of your {cities} largest cities"),
        Price::Captures { cities } => counted(i64::from(*cities), "capture"),
    }
}

/// Where a card stands for the viewer (TS `AgeCardStatus`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// A price you can pay now.
    Ready,
    /// A capture card whose captures are made: it scores when the turn ends.
    Met,
    /// A Treatise or Food Tribute being paid.
    Paying,
    /// Ordered this turn.
    Queued,
    /// Not payable yet.
    Open,
    /// Its VP is yours.
    Scored,
}

/// A unit a Triumph may retire (TS `AgeCardVeteran`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Veteran {
    pub id: UnitId,
    pub name: String,
    pub level: u8,
    /// The city it stands in, or whose hangar holds it.
    pub place: Option<String>,
    /// "In Bern", "1 tile SE of Bern": what tells two of a kind apart.
    #[serde(rename = "where")]
    pub at: Option<String>,
    pub hp: i32,
}

/// A city Emigration halves (TS `AgeCardCity`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct EmigrantCity {
    pub id: legatum_core::CityId,
    pub name: String,
    pub population: i32,
    pub lost: i32,
}

/// One Age's card with everything the viewer needs to weigh it (TS `AgeCard`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgeCard {
    pub era: u8,
    pub slot: u8,
    /// "Medieval Age".
    pub age: String,
    /// "Tribute".
    pub name: String,
    /// The card's kind by name ("Triumph"), as the web's `AgeCard.kind`.
    #[serde(serialize_with = "kind_name")]
    pub kind: Objective,
    pub vp: u32,
    /// Paid with an order; false for the two capture cards.
    pub paid: bool,
    pub status: Status,
    /// The rule as a sentence at today's price: "Pay 450 Gold."
    pub rule: String,
    pub price: Option<Price>,
    pub next_price: Option<Price>,
    pub current: u32,
    pub target: u32,
    /// Why you cannot pay now, when the card's own count does not already say it.
    pub blocker: Option<String>,
    /// Your own numbers behind the price.
    pub facts: Vec<String>,
    /// Triumph: the units that may retire, most promoted first, and how many the price takes.
    pub veterans: Vec<Veteran>,
    pub need: u32,
    pub cities: Vec<EmigrantCity>,
    pub units_hit: u32,
    pub scored_turn: Option<u32>,
    pub scored_by: Vec<PlayerId>,
}

fn kind_name<S: serde::Serializer>(kind: &Objective, s: S) -> Result<S::Ok, S::Error> {
    let value = serde_json::to_value(kind).map_err(serde::ser::Error::custom)?;
    s.serialize_str(value["kind"].as_str().unwrap_or_default())
}

/// The Age a Pay order names, if `order` is one.
pub fn pay_era(order: &Order) -> Option<u8> {
    match order {
        Order::Action {
            action: Action::PayAgeCard { era, .. },
        } => Some(*era),
        _ => None,
    }
}

/// Order the payment of `era`'s card: one a turn, so it replaces any other payment ordered this turn (TS
/// `payAgeCard`). `units` are the veterans a Triumph retires.
pub fn pay_age_card(orders: &[Order], era: u8, units: Vec<UnitId>) -> Vec<Order> {
    let mut out = cancel_age_payment(orders);
    out.push(Order::Action {
        action: Action::PayAgeCard { era, units },
    });
    out
}

/// This turn's orders without the payment (TS `cancelAgePayment`).
pub fn cancel_age_payment(orders: &[Order]) -> Vec<Order> {
    orders
        .iter()
        .filter(|o| pay_era(o).is_none())
        .cloned()
        .collect()
}

/// The Food a turn an Inca Tribute takes: each city's local surplus before road transfers (TS `tributeFoodPerTurn`).
pub fn tribute_food_per_turn(view: &PlayerView) -> i32 {
    view.cities
        .iter()
        .filter(|c| c.owner == view.me)
        .filter_map(|c| c.detail.as_ref().map(|d| (c, d)))
        .filter(|(_, d)| d.resistance == 0)
        .map(|(c, d)| {
            (d.yields.total.food - d.shared_food - legatum_core::data::FOOD_PER_POP * c.population)
                .max(0)
        })
        .sum()
}

/// "In Bern", "2 tiles NE of Bern" (TS `placeName` at its default range).
fn place_name(view: &PlayerView, at: legatum_core::Hex) -> Option<String> {
    let city = view
        .cities
        .iter()
        .filter(|c| c.pos.distance(at) <= 6)
        .min_by_key(|c| c.pos.distance(at))?;
    Some(match city.pos.distance(at) {
        0 => city.name.clone(),
        n => format!(
            "{n} tile{} {} of {}",
            if n == 1 { "" } else { "s" },
            crate::city::bearing(city.pos, at),
            city.name
        ),
    })
}

fn veteran_of(view: &PlayerView, id: UnitId, faction: Option<legatum_core::Faction>) -> Veteran {
    let ground = view.units.iter().find(|u| u.id == id);
    let aircraft = if ground.is_some() {
        None
    } else {
        view.aircraft.iter().find(|a| a.id == id)
    };
    let kind = ground.map(|u| u.kind).or(aircraft.map(|a| a.kind));
    let city = match (aircraft, ground) {
        (Some(a), _) => view.cities.iter().find(|c| c.id == a.city),
        (None, Some(g)) => view.cities.iter().find(|c| c.pos == g.pos),
        _ => None,
    };
    Veteran {
        id,
        name: kind.map_or_else(
            || "Unit".into(),
            |k| crate::pickers::item_name(&ProductionItem::Unit { unit: k }, faction),
        ),
        level: ground
            .map(|u| u.level)
            .or(aircraft.map(|a| a.level))
            .unwrap_or(0),
        place: city.map(|c| c.name.clone()),
        at: match (city, ground) {
            (Some(c), _) => Some(format!("In {}", c.name)),
            (None, Some(g)) => place_name(view, g.pos),
            _ => None,
        },
        hp: ground
            .map(|u| u.hp)
            .or(aircraft.map(|a| a.hp))
            .unwrap_or(100),
    }
}

/// "Pay 320 Gold.", with Humble the mighty's note on who counts (TS `cardAsk`).
fn card_ask(text: &str, kind: Objective) -> String {
    let ask = text.split_once(':').map_or(text, |(_, rest)| rest.trim());
    let mut chars = ask.chars();
    let sentence = chars
        .next()
        .map(|c| c.to_uppercase().collect::<String>() + chars.as_str())
        .unwrap_or_default();
    let rule = if sentence.ends_with(['.', '!', '?']) {
        sentence
    } else {
        format!("{sentence}.")
    };
    if kind == Objective::HumbleTheMighty {
        format!("{rule} If first or tied for first, target your top rival.")
    } else {
        rule
    }
}

/// One plain line on what a capture card counts (TS `cardHint`).
fn card_hint(kind: Objective) -> Option<&'static str> {
    matches!(kind, Objective::HumbleTheMighty | Objective::Breach)
        .then_some("Captures count after the Age begins. Capitals and wonder cities do not count.")
}

fn div_ceil(a: i64, b: i64) -> i64 {
    (a + b - 1) / b
}

fn facts_of(view: &PlayerView, card: &AgeCard) -> Vec<String> {
    let Some(price) = &card.price else {
        return Vec::new();
    };
    if card.status == Status::Scored {
        return Vec::new();
    }
    let science = i64::from(view.economy.science_per_turn.total);
    match price {
        Price::Gold { .. } => {
            if card.status == Status::Open {
                Vec::new()
            } else {
                vec![format!("You have {} Gold.", grouped(card.current.into()))]
            }
        }
        Price::Food { .. } => {
            let per_turn = i64::from(tribute_food_per_turn(view));
            let left = (i64::from(card.target) - i64::from(card.current)).max(0);
            let turns = (per_turn > 0).then(|| div_ceil(left, per_turn));
            if card.status == Status::Paying {
                return turns
                    .map(|t| vec![format!("About {} to pay it.", counted(t, "more turn"))])
                    .unwrap_or_default();
            }
            vec![format!(
                "Your cities make {per_turn} surplus Food a turn{}.",
                turns.map_or(String::new(), |t| format!(
                    ": about {} to pay it",
                    counted(t, "turn")
                ))
            )]
        }
        Price::Science { amount } => {
            if card.status == Status::Paying {
                let left = (i64::from(card.target) - i64::from(card.current)).max(0);
                let turns = (science > 0).then(|| div_ceil(left, science));
                return vec![format!(
                    "Your research waits until it is paid{}.",
                    turns.map_or(String::new(), |t| format!(
                        ", about {}",
                        counted(t, "more turn")
                    ))
                )];
            }
            let left = (i64::from(*amount) - i64::from(card.current)).max(0);
            let turns = (science > 0).then(|| div_ceil(left, science));
            vec![format!(
                "You have {} Science stored{}.",
                grouped(card.current.into()),
                match turns {
                    Some(t) if left > 0 => format!(". The rest takes about {}", counted(t, "turn")),
                    _ => String::new(),
                }
            )]
        }
        Price::Veterans { level, .. } => {
            if card.veterans.len() < card.need as usize {
                return vec![format!(
                    "You have {} of {} with {level} promotions.",
                    card.veterans.len(),
                    counted(i64::from(card.need), "unit")
                )];
            }
            let names: Vec<String> = card
                .veterans
                .iter()
                .take(card.need as usize)
                .map(|v| match &v.place {
                    Some(p) => format!("{} in {p}", v.name),
                    None => v.name.clone(),
                })
                .collect();
            vec![format!("Retires: {}.", names.join(", "))]
        }
        Price::Supply { resources, turns } => {
            let what = resource_words(resources);
            let one = card.units_hit == 1;
            vec![format!(
                "{} of yours {} {}. {} {UNSUPPLIED_STRENGTH_PERCENT}% weaker for {turns} turns.",
                counted(i64::from(card.units_hit), "unit"),
                if one { "uses" } else { "use" },
                if resources.len() == 1 {
                    what
                } else {
                    format!("a {what}")
                },
                if one { "It fights" } else { "They fight" }
            )]
        }
        Price::People { .. } => card
            .cities
            .iter()
            .map(|c| format!("{}: {} people, loses {}.", c.name, c.population, c.lost))
            .collect(),
        Price::Captures { .. } => card_hint(card.kind)
            .map(|h| vec![h.to_string()])
            .unwrap_or_default(),
    }
}

/// A Treatise or Food Tribute being paid for `era`: its locked price, what is paid, and its rule (TS
/// `activeAgePayment`).
fn active_payment(view: &PlayerView, era: u8) -> Option<(Price, u32, String)> {
    let me = view.players.iter().find(|p| p.id == view.me)?;
    if let Some(t) = me.treatise.as_ref().filter(|t| t.era == era) {
        return Some((
            Price::Science { amount: t.price },
            t.paid,
            format!(
                "Spend {} Science. Research waits until it is paid.",
                grouped(t.price.into())
            ),
        ));
    }
    if let Some(t) = me.food_tribute.as_ref().filter(|t| t.era == era) {
        return Some((
            Price::Food { amount: t.price },
            t.paid,
            format!(
                "Pay {} Food. Your cities don't grow until it is paid.",
                grouped(t.price.into())
            ),
        ));
    }
    None
}

/// Every Age begun so far as a card for the viewer, oldest first; a payment in `orders` marks its card queued
/// (TS `ageCards`, with every order valid).
pub fn age_cards(view: &PlayerView, orders: &[Order]) -> Vec<AgeCard> {
    let faction = view
        .players
        .iter()
        .find(|p| p.id == view.me)
        .map(|p| p.faction);
    let queued = orders.iter().find_map(pay_era);
    let mut eras: Vec<_> = view.eras.iter().collect();
    eras.sort_by_key(|e| e.era);
    eras.into_iter()
        .filter_map(|ev| {
            let o = ev.objectives.first()?;
            let p = view
                .objective_progress
                .iter()
                .find(|x| x.era == ev.era && x.slot == o.slot);
            let scored = ev.scored_by.iter().find(|s| s.player == view.me);
            let paid = o.family == Family::Pay;
            let paying = active_payment(view, ev.era);
            let status = if scored.is_some() {
                Status::Scored
            } else if paying.is_some() {
                Status::Paying
            } else if queued == Some(ev.era) {
                Status::Queued
            } else if p.and_then(|p| p.ready) == Some(true) {
                if paid { Status::Ready } else { Status::Met }
            } else {
                Status::Open
            };
            let price = paying
                .as_ref()
                .map(|(price, ..)| price.clone())
                .or_else(|| o.price.clone());
            let kind = o.objective;
            let rule = paying
                .as_ref()
                .map_or_else(|| card_ask(&o.text, kind), |(.., rule)| rule.clone());
            let veterans: Vec<Veteran> = p
                .map(|p| p.veterans.as_slice())
                .unwrap_or_default()
                .iter()
                .map(|id| veteran_of(view, *id, faction))
                .collect();
            let cities = p
                .map(|p| p.cities.as_slice())
                .unwrap_or_default()
                .iter()
                .map(|(id, lost)| {
                    let c = view.cities.iter().find(|c| c.id == *id);
                    EmigrantCity {
                        id: *id,
                        name: c.map_or_else(|| "City".into(), |c| c.name.clone()),
                        population: c.map_or(0, |c| c.population),
                        lost: *lost,
                    }
                })
                .collect();
            let need = match &price {
                Some(Price::Veterans { units, .. }) => u32::from(*units),
                _ => 0,
            };
            let short_of_veterans = matches!(&price, Some(Price::Veterans { units, .. }) if veterans.len() < usize::from(*units));
            let blocker = (status == Status::Open
                && paid
                && !matches!(price, Some(Price::Gold { .. }))
                && !short_of_veterans)
                .then(|| p.and_then(|p| p.blocker.clone()))
                .flatten();
            let mut card = AgeCard {
                era: ev.era,
                slot: o.slot,
                age: crate::report::age_name(&ev.name),
                name: if o.name.is_empty() {
                    o.text.split(':').next().unwrap_or_default().to_string()
                } else {
                    o.name.clone()
                },
                kind,
                vp: o.vp,
                paid,
                status,
                rule,
                next_price: o.next_price.clone(),
                current: paying
                    .as_ref()
                    .map(|(_, paid, _)| *paid)
                    .or(p.map(|p| p.current))
                    .unwrap_or(0),
                target: match &paying {
                    Some((Price::Science { amount } | Price::Food { amount }, ..)) => *amount,
                    _ => p.map_or(o.target, |p| p.target),
                },
                price,
                blocker,
                facts: Vec::new(),
                veterans,
                need,
                cities,
                units_hit: p.map_or(0, |p| p.units_hit),
                scored_turn: scored.map(|s| s.turn),
                scored_by: ev.scored_by.iter().map(|s| s.player).collect(),
            };
            card.facts = facts_of(view, &card);
            Some(card)
        })
        .collect()
}

/// Turns until paying this card scores: 1 when it scores as the turn resolves, None when it would never fill (TS
/// `turnsToScore`, with `eraResearch.ts::treatiseTurns`).
pub fn turns_to_score(view: &PlayerView, card: &AgeCard) -> Option<i64> {
    match &card.price {
        Some(Price::Science { amount }) => {
            let (progress, owed) = (i64::from(card.current), i64::from(*amount));
            let science = i64::from(view.economy.science_per_turn.total);
            if progress >= owed {
                Some(1)
            } else {
                (science > 0).then(|| div_ceil(owed - progress, science))
            }
        }
        Some(Price::Food { amount }) => {
            let per_turn = i64::from(tribute_food_per_turn(view));
            (per_turn > 0).then(|| div_ceil(i64::from(*amount), per_turn).max(1))
        }
        _ => Some(1),
    }
}

/// The one ready card to offer: the oldest that scores as this turn resolves, else the oldest (TS
/// `recommendedCard` without the advisor's plan, which the phone does not run).
pub fn recommended_card<'a>(view: &PlayerView, cards: &'a [AgeCard]) -> Option<&'a AgeCard> {
    let mut ready: Vec<&AgeCard> = cards
        .iter()
        .filter(|c| c.paid && c.status == Status::Ready)
        .collect();
    ready.sort_by_key(|c| c.era);
    ready
        .iter()
        .find(|c| turns_to_score(view, c) == Some(1))
        .or(ready.first())
        .copied()
}

/// One line of what leaves your empire (TS `PayRow`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PayRow {
    pub label: String,
    pub value: String,
    /// "neg" for a loss, "pos" for a gain.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tone: Option<&'static str>,
}

fn row(label: impl Into<String>, value: impl Into<String>, tone: Option<&'static str>) -> PayRow {
    PayRow {
        label: label.into(),
        value: value.into(),
        tone,
    }
}

/// What leaves your empire, line by line, with your own numbers (TS `payRows`).
pub fn pay_rows(view: &PlayerView, card: &AgeCard) -> Vec<PayRow> {
    let Some(price) = &card.price else {
        return Vec::new();
    };
    match price {
        Price::Gold { amount } => {
            let income = view.economy.gold_per_turn.total;
            let after = i64::from(card.current) - i64::from(*amount);
            let mut rows = vec![
                row("Gold now", grouped(card.current.into()), None),
                row("Gold after", grouped(after), Some("neg")),
                row(
                    "Your income",
                    format!(
                        "{}{} a turn",
                        if income >= 0 { "+" } else { "\u{2212}" },
                        grouped(i64::from(income).abs())
                    ),
                    None,
                ),
            ];
            if income > 0 {
                rows.push(row(
                    "Turns to earn it back",
                    grouped(div_ceil(i64::from(*amount), i64::from(income))),
                    None,
                ));
            }
            rows
        }
        Price::Food { amount } => {
            let per_turn = tribute_food_per_turn(view);
            let mut rows = vec![row(
                "Your surplus Food",
                format!("+{} a turn", grouped(per_turn.into())),
                None,
            )];
            if per_turn > 0 {
                rows.push(row(
                    "Cities stop growing",
                    format!(
                        "about {}",
                        counted(div_ceil(i64::from(*amount), i64::from(per_turn)), "turn")
                    ),
                    Some("neg"),
                ));
            }
            rows
        }
        Price::Science { amount } => {
            let per_turn = view.economy.science_per_turn.total;
            let now = card.current.min(*amount);
            let left = amount - now;
            let mut rows = vec![
                row("Science stored, paid at once", grouped(now.into()), None),
                row(
                    "Still to pay",
                    grouped(left.into()),
                    (left > 0).then_some("neg"),
                ),
                row(
                    "Your Science",
                    format!("+{} a turn", grouped(per_turn.into())),
                    None,
                ),
            ];
            if left > 0 && per_turn > 0 {
                rows.push(row(
                    "Research waits",
                    format!(
                        "about {}",
                        counted(div_ceil(i64::from(left), i64::from(per_turn)), "turn")
                    ),
                    Some("neg"),
                ));
            }
            rows
        }
        Price::Veterans { .. } | Price::Captures { .. } => Vec::new(),
        Price::Supply { resources, turns } => {
            let one = resources.len() == 1;
            vec![
                row(
                    if one {
                        "Resource given up"
                    } else {
                        "Resources given up"
                    },
                    resources
                        .iter()
                        .map(|r| resource_name(*r))
                        .collect::<Vec<_>>()
                        .join(", "),
                    None,
                ),
                row(
                    if one {
                        "Your units that use it"
                    } else {
                        "Your units that use them"
                    },
                    card.units_hit.to_string(),
                    None,
                ),
                row(
                    "Their strength",
                    format!("\u{2212}{UNSUPPLIED_STRENGTH_PERCENT}%"),
                    Some("neg"),
                ),
                // Core lifts the Levy as turn `paid + turns` ends, so supply is back the turn after.
                row(
                    "Supply returns",
                    format!("turn {}", view.turn + turns + 1),
                    None,
                ),
            ]
        }
        Price::People { .. } => card
            .cities
            .iter()
            .map(|c| {
                row(
                    c.name.clone(),
                    format!("{} \u{2192} {} people", c.population, c.population - c.lost),
                    Some("neg"),
                )
            })
            .collect(),
    }
}

/// Your team's VP now and after the card, against the target (TS `vpAfter`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct VpAfter {
    pub now: u32,
    pub after: u32,
    pub target: u32,
}

pub fn vp_after(view: &PlayerView, card: &AgeCard) -> VpAfter {
    let mine = view.standings.iter().find(|s| s.team == view.team);
    let now = mine.map_or(0, |s| s.vp);
    VpAfter {
        now,
        after: now + card.vp,
        target: mine.map_or(0, |s| s.target),
    }
}

/// A Triumph's first picks: exactly the price's count, the most promoted first (TS `firstVeterans`).
pub fn first_veterans(card: &AgeCard) -> Vec<UnitId> {
    card.veterans
        .iter()
        .take(card.need as usize)
        .map(|v| v.id)
        .collect()
}

/// Tap a veteran: pick it while there is room (a one-unit price swaps), or unpick it (TS `toggleVeteran`).
pub fn toggle_veteran(card: &AgeCard, picked: &[UnitId], id: UnitId) -> Vec<UnitId> {
    if picked.contains(&id) {
        return picked.iter().copied().filter(|x| *x != id).collect();
    }
    if picked.len() < card.need as usize {
        let mut next = picked.to_vec();
        next.push(id);
        return next;
    }
    if card.need == 1 {
        vec![id]
    } else {
        picked.to_vec()
    }
}

/// Why Pay is not offered yet (no period), or None when it can be paid with these picks (TS `payBlocker`).
pub fn pay_blocker(card: &AgeCard, picked: &[UnitId]) -> Option<String> {
    if card.status != Status::Ready {
        return Some(
            card.blocker
                .clone()
                .unwrap_or_else(|| "This card cannot be paid now".into()),
        );
    }
    if matches!(card.price, Some(Price::Veterans { .. })) && picked.len() != card.need as usize {
        return Some(format!(
            "Choose {} to retire",
            counted(i64::from(card.need), "unit")
        ));
    }
    None
}

/// The exposure a payment leaves you with, in one plain sentence (TS `riskLine`).
pub fn risk_line(card: &AgeCard) -> String {
    const SEEN: &str = "Rivals will see this.";
    let Some(price) = &card.price else {
        return SEEN.into();
    };
    match price {
        Price::Gold { amount } => format!(
            "You will have {} Gold left. {SEEN}",
            grouped((i64::from(card.current) - i64::from(*amount)).max(0))
        ),
        Price::Food { .. } | Price::Captures { .. } => SEEN.into(),
        Price::Science { .. } => format!("Your research stops until the Science is paid. {SEEN}"),
        Price::Veterans { units, .. } => format!(
            "{} your army for good. {SEEN}",
            if *units == 1 {
                "The unit leaves"
            } else {
                "The units leave"
            }
        ),
        Price::Supply { resources, turns } => format!(
            "Your {} fight at {UNSUPPLIED_STRENGTH_PERCENT}% less for {turns} turns. {SEEN}",
            match resources.as_slice() {
                [one] => format!("{} units", resource_name(*one)),
                _ => "units that use a strategic resource".into(),
            }
        ),
        Price::People { .. } => format!(
            "The people do not come back, and {} fewer tiles. {SEEN}",
            if card.cities.len() == 1 {
                "the city works"
            } else {
                "the cities work"
            }
        ),
    }
}

/// What a queued payment says (TS `paymentWords`): "Classical Age: pay the Tribute (320 Gold) for 1 VP".
pub fn payment_words(card: &AgeCard) -> String {
    format!(
        "{}: pay the {} ({}) for {} VP",
        card.age,
        card.name,
        card.price
            .as_ref()
            .map_or_else(|| "its price".into(), price_words),
        card.vp
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(price: Price, need: u32, ids: &[u32]) -> AgeCard {
        AgeCard {
            era: 3,
            slot: 0,
            age: "Medieval Age".into(),
            name: "Triumph".into(),
            kind: Objective::Triumph,
            vp: 1,
            paid: true,
            status: Status::Ready,
            rule: "Retire 2 units.".into(),
            price: Some(price),
            next_price: None,
            current: 0,
            target: need,
            blocker: None,
            facts: Vec::new(),
            veterans: ids
                .iter()
                .map(|id| Veteran {
                    id: UnitId(*id),
                    name: "Knight".into(),
                    level: 3,
                    place: None,
                    at: None,
                    hp: 100,
                })
                .collect(),
            need,
            cities: Vec::new(),
            units_hit: 0,
            scored_turn: None,
            scored_by: Vec::new(),
        }
    }

    #[test]
    fn a_triumph_picks_exactly_its_count_and_a_one_unit_price_swaps() {
        let two = card(Price::Veterans { units: 2, level: 3 }, 2, &[1, 2, 3]);
        let picked = first_veterans(&two);
        assert_eq!(picked, vec![UnitId(1), UnitId(2)]);
        assert_eq!(pay_blocker(&two, &picked), None);
        // Full: a third tap changes nothing; unpicking leaves room and says why Pay waits.
        assert_eq!(toggle_veteran(&two, &picked, UnitId(3)), picked);
        let one_left = toggle_veteran(&two, &picked, UnitId(1));
        assert_eq!(one_left, vec![UnitId(2)]);
        assert_eq!(
            pay_blocker(&two, &one_left).as_deref(),
            Some("Choose 2 units to retire")
        );
        let one = card(Price::Veterans { units: 1, level: 3 }, 1, &[1, 2]);
        assert_eq!(
            toggle_veteran(&one, &[UnitId(1)], UnitId(2)),
            vec![UnitId(2)]
        );
    }

    #[test]
    fn prices_read_as_the_web_says_them() {
        assert_eq!(price_words(&Price::Gold { amount: 450 }), "450 Gold");
        assert_eq!(
            price_words(&Price::Veterans { units: 1, level: 3 }),
            "1 veteran"
        );
        assert_eq!(
            price_words(&Price::People { cities: 2 }),
            "half of your 2 largest cities"
        );
        let c = card(Price::Gold { amount: 450 }, 0, &[]);
        assert_eq!(
            payment_words(&c),
            "Medieval Age: pay the Triumph (450 Gold) for 1 VP"
        );
    }
}
