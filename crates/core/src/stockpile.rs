//! Stockpiles (maintainer, 2026-12-30, #4200; replaced per-turn supply): strategic resources and the
//! goods made from them pile up each turn, and are spent when something is built.
//!
//! - **Income.** Every deposit pays its number (`resources::deposit_supply_for`) each turn, until it
//!   runs out (`resources::dig`). Stock has no cap.
//! - **Cost.** What something costs depends on what it is (`industry::item_costs`,
//!   `upgrade_costs`, `siege_cost`), and it pays once. Purchases and upgrades pay at once. A build in
//!   progress sets its materials aside and pays when it finishes, so switching away returns them.
//! - **No upkeep.** Nothing that stands uses anything.
//! - **Works.** Forges, Munitions Works, Factories and Chip Fabs cost materials once, when they are
//!   built. After that they make goods every turn and use nothing (maintainer, 2026-12-31, #4641).
//! - **Trade.** A deal moves a lump once, when it is signed (`diplomacy::add_deal_resources`).
//!   Anything can also be bought or sold for Gold at the world `market`.

use crate::economy::Reason;
use crate::industry::{self, Cost, SupplyKind};
use crate::resources::{self, Deposit, Resource};
use crate::state::{City, GameState, Player};
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Stock = BTreeMap<SupplyKind, i32>;

pub fn held(player: &Player, kind: SupplyKind) -> i32 {
    player.stock.get(&kind).copied().unwrap_or(0)
}

fn item_costs(state: &GameState, p: PlayerId, item: ProductionItem) -> Vec<Cost> {
    industry::item_costs(state.setup.rule_experiments, &state.player(p).techs, item)
}

/// How much of `kind` is among `costs`.
pub fn amount_of(costs: &[Cost], kind: SupplyKind) -> i32 {
    let of_kind = costs.iter().filter(|c| c.kind == kind);
    of_kind.map(|c| c.amount).sum()
}

/// The builds in progress that hold `kind`, outside `except` (a city whose build is replaced).
pub fn builds_holding(
    state: &GameState,
    p: PlayerId,
    kind: SupplyKind,
    except: Option<CityId>,
) -> Vec<(CityId, ProductionItem)> {
    state
        .cities_of(p)
        .filter(|c| Some(c.id) != except)
        .filter_map(|c| c.producing.map(|item| (c.id, item)))
        .filter(|&(_, item)| amount_of(&item_costs(state, p, item), kind) > 0)
        .collect()
}

fn set_aside(state: &GameState, p: PlayerId, kind: SupplyKind, except: Option<CityId>) -> i32 {
    builds_holding(state, p, kind, except)
        .into_iter()
        .map(|(_, item)| amount_of(&item_costs(state, p, item), kind))
        .sum()
}

/// What is left of `kind` after the builds in progress take theirs. Never negative in play.
pub(crate) fn loose(
    state: &GameState,
    p: PlayerId,
    kind: SupplyKind,
    except: Option<CityId>,
) -> i32 {
    held(state.player(p), kind) - set_aside(state, p, kind, except)
}

/// What of `loose` a Peace has already promised for this turn (`concessions::reserve`).
fn promised_away(state: &GameState, p: PlayerId, kind: SupplyKind, except: Option<CityId>) -> i32 {
    match crate::concessions::reserve(state, p, kind) {
        0 => 0,
        due => taken_from(due, loose(state, p, kind, except)),
    }
}

/// What a Peace that needs `due` from stock takes of `loose`: it can't take what isn't there.
pub fn taken_from(due: i32, loose: i32) -> i32 {
    due.min(loose.max(0))
}

/// What `p` can spend of `kind` now: not what builds in progress set aside, nor what a Peace takes
/// this turn. Never negative in play.
pub fn free(state: &GameState, p: PlayerId, kind: SupplyKind, except: Option<CityId>) -> i32 {
    loose(state, p, kind, except) - promised_away(state, p, kind, except)
}

/// What `p` could sell now: never what a build in progress has set aside.
pub fn for_sale(state: &GameState, p: PlayerId, kind: SupplyKind) -> i32 {
    free(state, p, kind, None).max(0)
}

/// The technology that reveals a raw resource, or that opens the building that makes a good.
pub fn needs(state: &GameState, p: PlayerId, kind: SupplyKind) -> Option<TechId> {
    let rules = state.setup.rule_experiments;
    match kind.as_resource() {
        Some(r) => resources::revealed_by(rules, r),
        None => {
            rules
                .building_stats_for(state.player(p).faction, works_that_make(kind))
                .requires
        }
    }
}

/// Whether `p` can trade `kind`: the game has it, and `p` has the technology it [`needs`].
pub fn knows(state: &GameState, p: PlayerId, kind: SupplyKind) -> bool {
    (kind.as_resource().is_some() || state.setup.rule_experiments.industry)
        && needs(state, p, kind).is_none_or(|tech| state.player(p).techs.contains(&tech))
}

/// What `target` could sell, as `viewer` sees it: only between living empires that have met, and
/// only what both know.
pub fn public_for_sale(
    state: &GameState,
    viewer: PlayerId,
    target: PlayerId,
) -> BTreeMap<SupplyKind, i32> {
    if !state.setup.deals || !state.player(target).alive {
        return BTreeMap::new();
    }
    let (a, b) = (state.team_of(viewer), state.team_of(target));
    if a != b && !state.diplomacy.as_ref().is_some_and(|d| d.met(a, b)) {
        return BTreeMap::new();
    }
    SupplyKind::ALL
        .into_iter()
        .filter(|&kind| knows(state, viewer, kind) && knows(state, target, kind))
        .map(|kind| (kind, for_sale(state, target, kind)))
        .collect()
}

pub fn pay(state: &mut GameState, p: PlayerId, costs: &[Cost]) {
    for cost in costs {
        add(state, p, cost.kind, -cost.amount);
    }
}

pub fn pay_item(state: &mut GameState, p: PlayerId, item: ProductionItem) {
    let costs = item_costs(state, p, item);
    pay(state, p, &costs);
}

pub fn pay_upgrade(state: &mut GameState, p: PlayerId, from: UnitKind, to: UnitKind) {
    let costs = industry::upgrade_costs(state.setup.rule_experiments, from, to);
    pay(state, p, &costs);
}

pub fn pay_siege(state: &mut GameState, p: PlayerId) {
    if let Some(cost) = industry::siege_cost(state.setup.rule_experiments) {
        pay(state, p, &[cost]);
    }
}

/// Removing Siege gives back what it cost.
pub fn return_siege(state: &mut GameState, p: PlayerId) {
    if let Some(cost) = industry::siege_cost(state.setup.rule_experiments) {
        add(state, p, cost.kind, cost.amount);
    }
}

pub(crate) fn add(state: &mut GameState, p: PlayerId, kind: SupplyKind, amount: i32) {
    let stock = &mut state.player_mut(p).stock;
    let now = stock.get(&kind).copied().unwrap_or(0);
    let next = now
        .saturating_add(amount)
        .clamp(0, crate::validation::MAX_STORED);
    if next == 0 {
        stock.remove(&kind);
    } else {
        stock.insert(kind, next);
    }
}

/// Turns of deposit income a position from before stockpiles opens with.
const OLDER_STATE_TURNS: i32 = 10;

/// Stockpiles for a position saved before there were any (tooling and test positions; the game
/// refuses old saves): what its builds in progress set aside, and [`OLDER_STATE_TURNS`] turns of
/// deposit income.
pub fn open_older_state(state: &mut GameState) {
    for p in state.players.iter().map(|p| p.id).collect::<Vec<_>>() {
        if !state.player(p).alive {
            continue;
        }
        let mut stock = Stock::new();
        for d in resources::deposits(state, p) {
            if let Some(kind) = SupplyKind::from_resource(d.resource) {
                *stock.entry(kind).or_default() +=
                    OLDER_STATE_TURNS * resources::deposit_row(state, p, &d).1;
            }
        }
        for item in state.cities_of(p).filter_map(|c| c.producing) {
            for cost in item_costs(state, p, item) {
                *stock.entry(cost.kind).or_default() += cost.amount;
            }
        }
        for (kind, amount) in stock {
            add(state, p, kind, amount);
        }
    }
}

/// Whether the materials a build in progress set aside are gone. No rule spends them, so this
/// only happens in a state that was put together by hand (a scenario or an edited save): the city
/// then drops the build instead of finishing it unpaid.
pub(crate) fn build_unpaid(state: &GameState, city: &City, item: ProductionItem) -> bool {
    let player = state.player(city.owner);
    item_costs(state, city.owner, item)
        .iter()
        .any(|cost| held(player, cost.kind) < cost.amount)
}

/// Why `city` can't start `item` for want of materials. The build it replaces gives its own back.
pub fn start_blocker(state: &GameState, city: &City, item: ProductionItem) -> Option<String> {
    start_check(state, city, item)
}

/// `start_blocker`, worded or not (`economy::Reason`).
pub fn start_check<R: Reason>(state: &GameState, city: &City, item: ProductionItem) -> Option<R> {
    start_check_with(state, city, item, None)
}

/// [`start_check`] for a view, which has worked out its `rows` ([`views`]) already.
pub(crate) fn start_check_with<R: Reason>(
    state: &GameState,
    city: &City,
    item: ProductionItem,
    rows: Option<&[StockpileView]>,
) -> Option<R> {
    item_check(state, city, item, Some(city.id), rows)
}

/// Why `city` can't buy `item` for want of materials. Buying a building in progress uses what it
/// set aside; a bought unit leaves the build in progress alone.
pub fn buy_blocker(state: &GameState, city: &City, item: ProductionItem) -> Option<String> {
    buy_check(state, city, item)
}

/// `buy_blocker`, worded or not (`economy::Reason`).
pub fn buy_check<R: Reason>(state: &GameState, city: &City, item: ProductionItem) -> Option<R> {
    buy_check_with(state, city, item, None)
}

/// [`buy_check`] for a view, which has worked out its `rows` ([`views`]) already.
pub(crate) fn buy_check_with<R: Reason>(
    state: &GameState,
    city: &City,
    item: ProductionItem,
    rows: Option<&[StockpileView]>,
) -> Option<R> {
    let except = bought_build(city.id, city.producing, item);
    item_check(state, city, item, except, rows)
}

/// The city whose build in progress a purchase of `item` finishes, if it does.
pub fn bought_build(
    city: CityId,
    producing: Option<ProductionItem>,
    item: ProductionItem,
) -> Option<CityId> {
    (producing == Some(item) && !matches!(item, ProductionItem::Unit { .. })).then_some(city)
}

fn item_check<R: Reason>(
    state: &GameState,
    city: &City,
    item: ProductionItem,
    except: Option<CityId>,
    rows: Option<&[StockpileView]>,
) -> Option<R> {
    if state.setup.rule_experiments.industry
        && item == industry::PLANT
        && !industry::city_has_working_factory(state, city)
    {
        return Some(R::word(|| industry::NEEDS_WORKING_FACTORY.into()));
    }
    let p = city.owner;
    let costs = item_costs(state, p, item);
    shortage(state, p, &costs, except, rows)
}

/// Why the empire can't pay for the upgrade, worded like production. `rows`: see
/// [`start_check_with`].
pub(crate) fn upgrade_shortage<R: Reason>(
    state: &GameState,
    p: PlayerId,
    from: UnitKind,
    to: UnitKind,
    rows: Option<&[StockpileView]>,
) -> Option<R> {
    let costs = industry::upgrade_costs(state.setup.rule_experiments, from, to);
    shortage(state, p, &costs, None, rows)
}

/// Why the empire can't pay for another step of Recursive AI (`recursive_ai`).
pub(crate) fn recursive_ai_shortage(state: &GameState, p: PlayerId) -> Option<String> {
    shortage(state, p, &[crate::recursive_ai::COST], None, None)
}

pub(crate) fn siege_shortage<R: Reason>(
    state: &GameState,
    p: PlayerId,
    rows: Option<&[StockpileView]>,
) -> Option<R> {
    let cost = industry::siege_cost(state.setup.rule_experiments)?;
    shortage(state, p, &[cost], None, rows)
}

fn shortage<R: Reason>(
    state: &GameState,
    p: PlayerId,
    costs: &[Cost],
    except: Option<CityId>,
    rows: Option<&[StockpileView]>,
) -> Option<R> {
    let cost = *costs
        .iter()
        .find(|cost| free(state, p, cost.kind, except) < cost.amount)?;
    let kind = cost.kind;
    Some(R::word(|| {
        let text = |coming: &[i32], hint: &str| {
            shortage_text(
                cost,
                held(state.player(p), kind),
                set_aside(state, p, kind, except) + promised_away(state, p, kind, except),
                coming,
                hint,
            )
        };
        if let Some(row) = rows.and_then(|rows| rows.iter().find(|row| row.kind == kind)) {
            return text(&row.coming, &row.hint);
        }
        let deposits = resources::deposits(state, p);
        let income = income_from(state, p, &deposits, None);
        let total = income.get(&kind).map_or(0, |b| b.total);
        text(
            &outlook(state, p, kind, &deposits, total),
            &source_hint(state, p, kind, &deposits),
        )
    }))
}

/// How many turns ahead [`StockpileView::coming`] looks.
pub const OUTLOOK_TURNS: usize = 60;

/// How much more of `kind` than now `p` can spend after each of the next [`OUTLOOK_TURNS`] turns, as
/// things stand. `income` is this turn's total. Deposits run out. A Peace payment ends with its
/// agreement, takes no more than there is, and is set aside the turn before it falls due, as [`free`]
/// has it. One coming in counts at this turn's amount: what its payer has is private.
fn outlook(
    state: &GameState,
    p: PlayerId,
    kind: SupplyKind,
    deposits: &[Deposit],
    income: i32,
) -> Vec<i32> {
    let mines: Vec<_> = kind
        .as_resource()
        .map_or_else(Vec::new, |r| {
            resources::deposit_views(state, p, deposits, r)
        })
        .into_iter()
        .filter(|d| d.supply > 0)
        .collect();
    let payments: Vec<_> = concession_rows(state, p, None)
        .into_iter()
        .filter(|row| row.kind == kind)
        .collect();
    let steady = income
        - mines.iter().map(|d| d.supply).sum::<i32>()
        - payments.iter().map(|row| row.amount).sum::<i32>();
    let fresh = |turn: i32| {
        let mined = mines
            .iter()
            .map(|d| d.supply.min(d.to_come - d.supply * (turn - 1)).max(0));
        steady + mined.sum::<i32>()
    };
    let owed = |turn: i32| {
        let running = payments.iter().filter(|row| turn <= row.left);
        running.map(|row| row.owes).sum::<i32>()
    };
    let free = |stock: i32, turn: i32| stock - taken_from((owed(turn) - fresh(turn)).max(0), stock);
    let mut stock = loose(state, p, kind, None).max(0);
    let now = free(stock, 1);
    (1..=OUTLOOK_TURNS as i32)
        .map(|turn| {
            stock += fresh(turn);
            stock -= taken_from(owed(turn), stock);
            let running = payments.iter().filter(|row| turn <= row.left);
            stock += running.map(|row| row.amount.max(0)).sum::<i32>();
            free(stock, turn + 1) - now
        })
        .collect()
}

/// The turns until `amount` has come in, by a material's outlook. None when it takes longer than
/// that, or never happens.
pub fn turns_to(coming: &[i32], amount: i32) -> Option<i32> {
    if amount <= 0 {
        return Some(0);
    }
    let at = coming.iter().position(|&n| n >= amount)?;
    Some(at as i32 + 1)
}

/// "Needs 10 Steel: you have 4. +1 a turn, ready in 6 turns." `hint` says how to earn a material
/// when nothing comes in ([`StockpileView::hint`]). Shared with the client's plan forecasts.
pub fn shortage_text(cost: Cost, held: i32, set_aside: i32, coming: &[i32], hint: &str) -> String {
    let have = if set_aside > 0 {
        format!("{} free", (held - set_aside).max(0))
    } else {
        held.to_string()
    };
    let kind = cost.kind.name();
    let mut text = format!("Needs {} {kind}: you have {have}. ", cost.amount);
    let income = coming.first().copied().unwrap_or(0);
    match turns_to(coming, cost.amount - held + set_aside) {
        Some(turns) => {
            let ready = format!("eady in {turns} turn{}.", if turns == 1 { "" } else { "s" });
            if income > 0 {
                text += &format!("+{income}\u{a0}a\u{a0}turn, r{ready}");
            } else {
                text += &format!("R{ready}");
            }
        }
        None if income > 0 => {
            text += &format!("You won't have enough within {OUTLOOK_TURNS} turns.");
        }
        None => text += hint,
    }
    text
}

/// How to start earning a material that brings in nothing now.
fn source_hint(state: &GameState, p: PlayerId, kind: SupplyKind, deposits: &[Deposit]) -> String {
    let player = state.player(p);
    let rules = state.setup.rule_experiments;
    if let Some(r) = kind.as_resource() {
        if !resources::known_to(rules, r, &player.techs) {
            let tech = resources::revealed_by(rules, r).map_or("", crate::data::tech_name);
            return format!("{tech} reveals {} on the map.", kind.name());
        }
        if let Some(advice) = resources::inactive_advice(state, r, deposits) {
            return advice;
        }
        return resources::fix_clause(
            r,
            deposits.iter().any(|d| d.resource == r),
            resources::mine_supply_gain_for(rules, player.faction, &player.techs, r),
        );
    }
    let works = works_that_make(kind);
    let made = made_by_one(kind);
    let works = crate::data::building_name_for(player.faction, works);
    format!(
        "{} makes {made} a turn.",
        capitalised(&resources::with_article_name(works))
    )
}

fn capitalised(s: &str) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// The building that makes `good`.
pub fn works_that_make(good: SupplyKind) -> BuildingKind {
    match good {
        SupplyKind::Steel => BuildingKind::Forge,
        SupplyKind::Munitions => BuildingKind::MunitionsWorks,
        SupplyKind::Machines => BuildingKind::Factory,
        _ => BuildingKind::ChipFab,
    }
}

/// What one working building makes of `good` a turn.
pub fn made_by_one(good: SupplyKind) -> i32 {
    match good {
        SupplyKind::Steel => industry::STEEL_PER_FORGE,
        SupplyKind::Munitions => industry::MUNITIONS_PER_WORKS,
        SupplyKind::Machines => industry::MACHINES_PER_FACTORY,
        _ => industry::MICROCHIPS_PER_FAB,
    }
}

/// What the works that stand make of `good` this turn.
fn made(state: &GameState, p: PlayerId, good: SupplyKind) -> i32 {
    let works = state.cities_of(p).filter(|c| match good {
        SupplyKind::Steel => {
            industry::city_has_working_forge(state, c) && !industry::steel_diverted(c)
        }
        SupplyKind::Munitions => industry::city_has_working_munitions_works(state, c),
        SupplyKind::Machines => industry::city_has_working_factory(state, c),
        _ => industry::city_has_working_chip_fab(state, c),
    });
    works.count() as i32 * made_by_one(good)
}

const GOODS: [SupplyKind; 4] = [
    SupplyKind::Steel,
    SupplyKind::Munitions,
    SupplyKind::Machines,
    SupplyKind::Microchips,
];

/// What each stockpile gains or loses at the end of this turn as things stand, with the reasons.
pub fn income(state: &GameState, p: PlayerId) -> BTreeMap<SupplyKind, Breakdown> {
    income_from(state, p, &resources::deposits(state, p), None)
}

fn income_from(
    state: &GameState,
    p: PlayerId,
    deposits: &[Deposit],
    collected: Option<&[i32]>,
) -> BTreeMap<SupplyKind, Breakdown> {
    let mut out: BTreeMap<SupplyKind, Breakdown> = BTreeMap::new();
    let player = state.player(p);
    let paid = concession_rows(state, p, collected);
    for r in Resource::STRATEGIC {
        let Some(kind) = SupplyKind::from_resource(r) else {
            continue;
        };
        let mut row = Breakdown::default();
        for d in deposits.iter().filter(|d| d.resource == r) {
            let (label, amount) = resources::deposit_row(state, p, d);
            // A deposit that pays nothing keeps its row: the label says why.
            row.parts.push((label, amount));
            row.total += amount;
        }
        let synthetic = resources::plant_supply(state, p, r);
        if synthetic > 0 {
            row.add("Synthetic ammonia (Haber–Bosch)", synthetic);
        }
        for payment in paid.iter().filter(|row| row.kind == kind) {
            row.add(payment.label.clone(), payment.amount);
        }
        if !row.parts.is_empty() {
            out.insert(kind, row);
        }
    }
    if !state.setup.rule_experiments.industry {
        return out;
    }
    for good in GOODS {
        let made = made(state, p, good);
        if made > 0 {
            let works = crate::data::building_name_for(player.faction, works_that_make(good));
            out.entry(good)
                .or_default()
                .add(format!("Made at your {works}"), made);
        }
    }
    out
}

/// What one Peace agreement moves this turn: `amount` is negative for the payer.
struct Payment {
    kind: SupplyKind,
    label: String,
    amount: i32,
    /// What the agreement asks of `p` each turn, 0 for the recipient.
    owes: i32,
    /// The turns it still runs, this one included.
    left: i32,
}

/// What `p` pays and gets this turn under its Peace agreements: what was `collected`, or else what
/// `concessions::transfers` expects as things stand.
fn concession_rows(state: &GameState, p: PlayerId, collected: Option<&[i32]>) -> Vec<Payment> {
    let Some(d) = &state.diplomacy else {
        return Vec::new();
    };
    let ours = |r: &crate::concessions::Record| {
        r.left() > 0 && (r.terms.payer == p || r.terms.recipient == p)
    };
    if !d.concessions.iter().any(ours) {
        return Vec::new();
    }
    let paid = collected.map_or_else(
        || crate::concessions::transfers(state, None),
        <[i32]>::to_vec,
    );
    let rows = d.concessions.iter().zip(paid).filter(|(r, _)| ours(r));
    rows.filter_map(|(r, paid)| {
        let term = r.terms.resource?;
        let (other, sign) = if r.terms.payer == p {
            (r.terms.recipient, -1)
        } else {
            (r.terms.payer, 1)
        };
        let people = crate::data::faction_name(state.player(other).faction);
        let mut label = format!("Peace terms with {people}");
        if paid < term.amount {
            label += &format!(" ({} agreed)", term.amount);
        }
        Some(Payment {
            kind: SupplyKind::from_resource(term.resource)?,
            label,
            amount: sign * paid,
            owes: if sign < 0 { term.amount } else { 0 },
            left: r.goods_left() as i32,
        })
    })
    .collect()
}

/// What `p`'s deposits and plants bring in of `resource` this turn, before anything is taken.
/// `d` are the treaties, which a turn takes out of the state while it resolves them: they say whose
/// units on a deposit are an enemy's.
pub(crate) fn raw_income(
    state: &GameState,
    d: Option<&crate::diplomacy::DiplomacyState>,
    p: PlayerId,
    resource: Resource,
) -> i32 {
    let deposits = resources::deposits_under(state, d, p);
    let from = deposits.iter().filter(|d| d.resource == resource);
    from.map(|d| resources::deposit_row(state, p, d).1)
        .sum::<i32>()
        + resources::plant_supply(state, p, resource)
}

/// End of turn: every living empire's deposits pay in, what a Peace promised is paid from that and
/// from free stock, its works run, and what it bought arrives.
pub(crate) fn collect(
    state: &mut GameState,
    dealt: &crate::concessions::Dealt,
    events: &mut Vec<crate::events::Event>,
) {
    crate::concessions::cancel_lapsed(state, events);
    let paid = crate::concessions::transfers(state, Some(dealt));
    let dug: Vec<_> = state
        .players
        .iter()
        .filter(|p| p.alive)
        .map(|p| (p.id, resources::deposits(state, p.id)))
        .collect();
    let gains: Vec<_> = dug
        .iter()
        .map(|(p, deposits)| (*p, income_from(state, *p, deposits, Some(&paid))))
        .collect();
    for (p, rows) in gains {
        for (kind, row) in rows {
            add(state, p, kind, row.total);
        }
    }
    resources::dig(state, &dug, events);
    for p in state.players.iter().map(|p| p.id).collect::<Vec<_>>() {
        let arriving = std::mem::take(&mut state.player_mut(p).arriving);
        // An empire that fell this turn has nowhere to put it.
        if state.player(p).alive {
            for (kind, amount) in arriving {
                add(state, p, kind, amount);
            }
        }
    }
    crate::concessions::record(state, &paid, events);
}

/// A build in progress that holds some of a material.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetAside {
    pub city: CityId,
    pub item: ProductionItem,
}

/// One stockpile as its owner sees it (`PlayerView::stockpiles`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StockpileView {
    pub kind: SupplyKind,
    /// The technology that reveals a raw resource; none for goods.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revealed_by: Option<TechId>,
    /// Known to the viewer. Goods always are.
    pub revealed: bool,
    pub held: i32,
    /// Held for builds in progress.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub set_aside: i32,
    /// The builds that hold it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub set_aside_by: Vec<SetAside>,
    /// What a Peace needs from stock this turn (`concessions::reserve`): not free to spend. It can be
    /// more than there is ([`taken_from`]).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub peace_reserve: i32,
    /// The change at the end of this turn as things stand.
    pub income: Breakdown,
    /// How much more than now can be spent after each of the next [`OUTLOOK_TURNS`] turns as things
    /// stand ([`turns_to`]). Add it to [`Self::free`], never to `held`.
    pub coming: Vec<i32>,
    /// How to earn it, or more of it.
    pub hint: String,
    /// The deposits of a raw resource inside the empire's borders, in map order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deposits: Vec<resources::DepositView>,
}

impl StockpileView {
    /// What can be spent now, as [`free`] has it.
    pub fn free(&self) -> i32 {
        let loose = self.held - self.set_aside;
        loose - taken_from(self.peace_reserve, loose)
    }
}

fn is_zero(n: &i32) -> bool {
    *n == 0
}

/// Every raw resource, then (with Industry) every good, in `SupplyKind` order.
pub fn views(state: &GameState, p: PlayerId) -> Vec<StockpileView> {
    let rules = state.setup.rule_experiments;
    let player = state.player(p);
    let deposits = resources::deposits(state, p);
    let mut income = income_from(state, p, &deposits, None);
    Resource::STRATEGIC
        .into_iter()
        .filter_map(SupplyKind::from_resource)
        .chain(GOODS.into_iter().filter(|_| rules.industry))
        .map(|kind| {
            let resource = kind.as_resource();
            let income = income.remove(&kind).unwrap_or_default();
            StockpileView {
                kind,
                revealed_by: resource.and_then(|r| resources::revealed_by(rules, r)),
                revealed: resource.is_none_or(|r| resources::known_to(rules, r, &player.techs)),
                held: held(player, kind),
                set_aside: set_aside(state, p, kind, None),
                set_aside_by: builds_holding(state, p, kind, None)
                    .into_iter()
                    .map(|(city, item)| SetAside { city, item })
                    .collect(),
                peace_reserve: crate::concessions::reserve(state, p, kind),
                coming: outlook(state, p, kind, &deposits, income.total),
                income,
                hint: source_hint(state, p, kind, &deposits),
                deposits: resource.map_or_else(Vec::new, |r| {
                    resources::deposit_views(state, p, &deposits, r)
                }),
            }
        })
        .collect()
}
