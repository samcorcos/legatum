//! Stockpiles (maintainer, 2026-12-30, #4200; replaced per-turn supply): strategic resources and the
//! goods made from them pile up each turn, and are spent when something is built.
//!
//! - **Income.** Every deposit pays its number (`resources::deposit_supply_for`) each turn, until it
//!   runs out (`resources::dig`). Stock has no cap.
//! - **Cost.** What something costs depends on what it is (`industry::item_costs`,
//!   `upgrade_costs`, `siege_cost`), and it pays once. Purchases and upgrades pay at once. A build in
//!   progress sets its materials aside and pays when it finishes, so switching away returns them.
//! - **Works.** Forges, Munitions Works, Factories and Chip Fabs turn materials into goods every
//!   turn (`industry::recipe`), and stop while they are short (maintainer, 2026-12-31, #4768). They
//!   leave alone what the next build in a queue costs. Nothing else that stands uses anything.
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

pub(crate) fn item_costs(state: &GameState, p: PlayerId, item: ProductionItem) -> Vec<Cost> {
    let player = state.player(p);
    industry::item_costs(
        state.setup.rule_experiments,
        player.faction,
        &player.techs,
        item,
    )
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

/// Why `p` can't pay the materials of a soldier hired at a camp (`hire`).
pub(crate) fn hire_shortage(
    state: &GameState,
    p: PlayerId,
    item: ProductionItem,
) -> Option<String> {
    shortage(state, p, &item_costs(state, p, item), None, None)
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
        let forecast = StockPlan::of(state, p, &deposits, None, None).forecast();
        let row = &forecast[&kind];
        text(
            &row.coming,
            &source_hint(state, p, kind, &deposits, row.works),
        )
    }))
}

/// How many turns ahead [`StockpileView::coming`] looks.
pub const OUTLOOK_TURNS: usize = 60;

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
    let mut text = format!(
        "Needs {} {}: you have {have}. ",
        cost.amount,
        cost.kind.name()
    );
    let income = coming.first().copied().unwrap_or(0);
    // A purchase comes once: only what the next turn brings again is "a turn".
    let steady = income > 0 && coming.get(1).is_some_and(|&next| next == 2 * income);
    match turns_to(coming, cost.amount - held + set_aside) {
        Some(turns) => {
            let ready = format!("eady in {turns} turn{}.", if turns == 1 { "" } else { "s" });
            if steady {
                text += &format!("+{income}\u{a0}a\u{a0}turn, r{ready}");
            } else {
                text += &format!("R{ready}");
            }
        }
        None if coming.last().is_some_and(|&last| last > 0) => {
            text += &format!("You won't have enough within {OUTLOOK_TURNS} turns.");
        }
        None => text += hint,
    }
    text
}

/// How to start earning a material that brings in nothing now.
fn source_hint(
    state: &GameState,
    p: PlayerId,
    kind: SupplyKind,
    deposits: &[Deposit],
    works: Option<WorksView>,
) -> String {
    let player = state.player(p);
    let rules = state.setup.rule_experiments;
    if let Some(r) = kind.as_resource() {
        if !resources::known_to(rules, r, &player.techs) {
            let tech = resources::revealed_by(rules, r).map_or("", crate::data::tech_name);
            return format!("{tech} reveals {} on the map.", kind.name());
        }
        if crate::data::mali_no_extraction_rules(rules.faction_rules_off, player.faction) {
            return resources::mali_fix_clause(r);
        }
        if let Some(advice) = resources::inactive_advice(state, p, r, deposits) {
            return advice;
        }
        return resources::fix_clause(
            r,
            deposits.iter().any(|d| d.resource == r),
            resources::mine_supply_gain_for(rules, player.faction, &player.techs, r),
        );
    }
    works_hint(player.faction, kind, works)
}

/// How to start earning `good`, for an empire whose works stand as `works` says.
pub fn works_hint(faction: Faction, good: SupplyKind, works: Option<WorksView>) -> String {
    let name = crate::data::building_name_for(faction, works_that_make(good));
    let recipe = industry::recipe(good);
    let uses = uses_text(recipe.uses);
    match works {
        Some(w) if w.running > 0 => {
            format!("You use, sell or pay out all the {} you make.", good.name())
        }
        Some(_) => format!("Your {name} is waiting: it needs {uses} for each turn of work."),
        None => format!(
            "{} makes {} a turn from {uses}.",
            capitalised(&resources::with_article_name(name)),
            recipe.makes
        ),
    }
}

/// "2 Iron and 1 Coal".
fn uses_text(uses: &[Cost]) -> String {
    let each: Vec<_> = (uses.iter())
        .map(|cost| format!("{} {}", cost.amount, cost.kind.name()))
        .collect();
    each.join(" and ")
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

/// What works make, in the order they run: each can use what an earlier one made the same turn.
const MADE: [SupplyKind; 5] = [
    SupplyKind::Niter,
    SupplyKind::Steel,
    SupplyKind::Munitions,
    SupplyKind::Machines,
    SupplyKind::Microchips,
];

/// The buildings that make them.
const WORKS: [BuildingKind; 5] = [
    BuildingKind::HaberBoschPlant,
    BuildingKind::Forge,
    BuildingKind::MunitionsWorks,
    BuildingKind::Factory,
    BuildingKind::ChipFab,
];

const GOODS: [SupplyKind; 4] = [
    SupplyKind::Steel,
    SupplyKind::Munitions,
    SupplyKind::Machines,
    SupplyKind::Microchips,
];

/// What the next build in each city's queue costs of `kind`. Works leave this much alone, so a
/// city can save up for something large while they run.
fn saved_for_queues(
    state: &GameState,
    p: PlayerId,
    kind: SupplyKind,
    counts: impl Fn(CityId) -> bool,
) -> i32 {
    (state.cities_of(p))
        .filter(|c| counts(c.id))
        .filter_map(|c| c.production_queue.first())
        .map(|&item| amount_of(&item_costs(state, p, item), kind))
        .sum()
}

/// One amount for each kind, in `SupplyKind::ALL` order.
type Amounts = [i32; SupplyKind::ALL.len()];

fn amounts(stock: &Stock) -> Amounts {
    SupplyKind::ALL.map(|kind| stock.get(&kind).copied().unwrap_or(0))
}

fn stock_of(kind_amount: impl Fn(SupplyKind) -> i32) -> Stock {
    let all = SupplyKind::ALL
        .into_iter()
        .map(|kind| (kind, kind_amount(kind)));
    all.filter(|(_, n)| *n != 0).collect()
}

/// A city whose works can run: it doesn't resist and isn't occupied.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorksCity {
    pub id: CityId,
    pub buildings: Vec<BuildingKind>,
    /// It is building a Haber–Bosch Plant, which stops its Steel from the start.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub converting: bool,
    /// It finishes its build this turn, or has none: the queue it then starts from.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub next: Vec<QueuedBuild>,
    /// What a build with no room gives back as it returns to the queue.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub returns: Vec<Cost>,
}

/// A queued build that may start this turn.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueuedBuild {
    pub costs: Vec<Cost>,
    pub start: QueuedStart,
    /// The works it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub makes: Option<BuildingKind>,
    /// The queue once it is done, if a city that starts it finishes it the same turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub then: Option<Vec<QueuedBuild>>,
}

/// Whether a queued build can start, its materials aside (`rules::cities::advance_queue_with_planning`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum QueuedStart {
    Ready,
    /// It stays in the queue: there is no room for it now.
    Waits,
    /// It leaves the queue.
    Never,
}

impl WorksCity {
    fn of(city: &City) -> Self {
        Self {
            id: city.id,
            buildings: city.buildings.iter().copied().collect(),
            converting: city.producing == Some(industry::PLANT),
            next: Vec::new(),
            returns: Vec::new(),
        }
    }

    /// Whether it can make `made`, with the materials.
    fn makes(&self, made: SupplyKind) -> bool {
        let has = |building| crate::data::has_building(&self.buildings, building);
        match made {
            SupplyKind::Niter => has(BuildingKind::HaberBoschPlant) && has(BuildingKind::Factory),
            SupplyKind::Steel => {
                let plant = has(BuildingKind::HaberBoschPlant);
                let producing = self.converting.then_some(industry::PLANT);
                has(BuildingKind::Forge) && !industry::steel_diverted_for(producing, plant)
            }
            good => has(works_that_make(good)),
        }
    }
}

fn works_cities(state: &GameState, p: PlayerId) -> Vec<WorksCity> {
    if !state.setup.rule_experiments.industry {
        return Vec::new();
    }
    (state.cities_of(p))
        .filter(|c| c.resistance == 0 && !crate::limited_wars::is_occupied(state, c))
        .map(WorksCity::of)
        .filter(|c| MADE.into_iter().any(|made| c.makes(made)))
        .collect()
}

/// The cities that matter to a forecast: those whose works run, a building completed this turn
/// included, and those that start the next build in their queue.
fn plan_cities(
    state: &GameState,
    p: PlayerId,
    roads: Option<&crate::rules::cities::RoadFlows>,
) -> Vec<WorksCity> {
    use crate::economy::placement_blocker;
    use crate::rules::cities;
    let industry = state.setup.rule_experiments.industry;
    let costs = |item| item_costs(state, p, item);
    let makes_goods = |item| {
        let ProductionItem::Building { building } = item else {
            return None;
        };
        (industry && WORKS.contains(&building)).then_some(building)
    };
    // Otherwise no build that ends this turn moves a material. One that does can depend on any city
    // before it: on the room a new unit takes, or on what one more Settler costs.
    let matters = state.cities_of(p).any(|c| {
        let item = c.producing;
        item.and_then(makes_goods).is_some()
            || (c.production_queue.iter().chain(&item))
                .any(|&q| !costs(q).is_empty() || makes_goods(q).is_some())
                && !c.production_queue.is_empty()
    });
    let mut builds = None;
    // The game once the builds that finish this turn have: a new unit takes up room.
    let mut after: Option<GameState> = None;
    let mut planned = Vec::new();
    for c in state.cities_of(p) {
        if c.resistance > 0 || crate::limited_wars::is_occupied(state, c) {
            continue;
        }
        let mut city = WorksCity::of(c);
        let mut queue = c.production_queue.clone();
        if matters && crate::rules::occupation::city_freeze(state, c).is_none() {
            let builds = builds.get_or_insert_with(|| cities::BuildForecast::new(state, p, roads));
            let now = after.as_ref().unwrap_or(state);
            // No room for it: it goes back to the head of the queue, and a later build may start.
            let blocked = (c.producing)
                .filter(|&item| !queue.is_empty() && placement_blocker(now, c, item).is_some());
            let done = blocked.is_none()
                && builds.has_production(now, c)
                && cities::complete_build(after.get_or_insert_with(|| state.clone()), c.id);
            let idle = c.producing.is_none() || blocked.is_some();
            if let Some(item) = blocked {
                city.returns = costs(item);
                queue.insert(0, item);
            }
            if done || idle {
                let game = after.get_or_insert_with(|| state.clone());
                game.cities.get_mut(&c.id).unwrap().producing = None;
                (city.buildings, city.converting) =
                    (WorksCity::of(&game.cities[&c.id]).buildings, false);
                let queued = |q: ProductionItem, start, then| QueuedBuild {
                    costs: costs(q),
                    start,
                    makes: makes_goods(q),
                    then,
                };
                // Nothing behind a build that is sure to start can start.
                let mut settled = false;
                for (i, &q) in queue.iter().enumerate() {
                    let start = queued_start(game, c.id, q);
                    let at_once = idle
                        && !settled
                        && start == QueuedStart::Ready
                        && builds.finishes_at_once(game, c, q);
                    let then = at_once.then(|| done_at_once(game, c.id, q)).flatten();
                    let then = then.map(|then| {
                        (left_queued(&queue, &city.next, i).into_iter())
                            .map(|q| queued(q, queued_start(&then, c.id, q), None))
                            .collect()
                    });
                    settled |= start == QueuedStart::Ready && costs(q).is_empty();
                    city.next.push(queued(q, start, then));
                }
                // A new unit takes up room, and a Settler makes the next city's dearer.
                let mut next = city.next.clone();
                while let Some(i) = first_to_start(&next, |kind| free(game, p, kind, None)) {
                    let item = queue[i];
                    let Some(then) = next[i].then.take() else {
                        game.cities.get_mut(&c.id).unwrap().producing = Some(item);
                        break;
                    };
                    *game = done_at_once(game, c.id, item).expect("it was done above");
                    queue = left_queued(&queue, &next, i);
                    next = then;
                }
            }
        }
        if !industry {
            city.buildings.clear();
        }
        if !city.next.is_empty() || MADE.into_iter().any(|made| city.makes(made)) {
            planned.push(city);
        }
    }
    planned
}

/// Whether city `id` can start `item`, its materials aside.
fn queued_start(state: &GameState, id: CityId, item: ProductionItem) -> QueuedStart {
    let city = &state.cities[&id];
    if crate::economy::production_blocker(state, city, item, true).is_some() {
        QueuedStart::Never
    } else if crate::economy::placement_blocker(state, city, item).is_some() {
        QueuedStart::Waits
    } else {
        QueuedStart::Ready
    }
}

/// The game once city `id` has started and finished `item`, unless something stops it.
fn done_at_once(state: &GameState, id: CityId, item: ProductionItem) -> Option<GameState> {
    let mut then = state.clone();
    then.cities.get_mut(&id).unwrap().producing = Some(item);
    crate::rules::cities::complete_build(&mut then, id).then_some(then)
}

/// What is left of `queue` once its entry `i` has started: all but those before it that never can.
fn left_queued(queue: &[ProductionItem], next: &[QueuedBuild], i: usize) -> Vec<ProductionItem> {
    (queue.iter().enumerate())
        .filter(|&(j, _)| j > i || j < i && next[j].start != QueuedStart::Never)
        .map(|(_, &q)| q)
        .collect()
}

/// The place in `queue` of the build that starts, with what is `free` of each material.
fn first_to_start(queue: &[QueuedBuild], free: impl Fn(SupplyKind) -> i32) -> Option<usize> {
    queue.iter().position(|q| {
        q.start == QueuedStart::Ready && q.costs.iter().all(|c| free(c.kind) >= c.amount)
    })
}

/// How many turns of work an empire's works can do, and what they must leave alone.
struct Works {
    /// By [`MADE`].
    standing: [i32; MADE.len()],
    saved: Amounts,
    faction: Faction,
}

impl Works {
    fn new(cities: &[WorksCity], saved: Amounts, faction: Faction) -> Self {
        Self {
            standing: MADE.map(|made| cities.iter().filter(|c| c.makes(made)).count() as i32),
            saved,
            faction,
        }
    }

    /// One turn's work on what is `free` of each kind: whole turns of a works or nothing. Takes
    /// what they use, adds what they make, and says how many ran of each, by [`MADE`].
    fn run(&self, free: &mut Amounts) -> [WorksView; MADE.len()] {
        let mut views = self.standing.map(|standing| WorksView {
            standing,
            running: standing,
            waits_for: None,
        });
        for (made, view) in MADE.into_iter().zip(&mut views) {
            let recipe = industry::recipe(made);
            for cost in recipe.uses {
                let kind = cost.kind as usize;
                let enough = (free[kind] - self.saved[kind]).max(0) / cost.amount;
                if enough < view.running {
                    (view.running, view.waits_for) = (enough, Some(cost.kind));
                }
            }
            for cost in recipe.uses {
                free[cost.kind as usize] -= cost.amount * view.running;
            }
            free[made as usize] += recipe.makes * view.running;
        }
        views
    }

    /// [`Self::run`] on this turn, with a line in `rows` for what each of them uses and makes.
    fn run_now(
        &self,
        free: &mut Amounts,
        rows: &mut BTreeMap<SupplyKind, Breakdown>,
    ) -> [WorksView; MADE.len()] {
        let works = self.run(free);
        let ran = MADE.into_iter().zip(works.map(|w| w.running));
        for (made, runs) in ran.filter(|(_, runs)| *runs > 0) {
            let works = match made {
                SupplyKind::Niter => BuildingKind::HaberBoschPlant,
                good => works_that_make(good),
            };
            let works = crate::data::building_name_for(self.faction, works);
            let recipe = industry::recipe(made);
            for cost in recipe.uses {
                rows.entry(cost.kind)
                    .or_default()
                    .add(format!("Used at your {works}"), -cost.amount * runs);
            }
            rows.entry(made)
                .or_default()
                .add(format!("Made at your {works}"), recipe.makes * runs);
        }
        works
    }
}

/// A deposit that pays: `supply` a turn until `to_come` is dug.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanMine {
    pub kind: SupplyKind,
    pub supply: i32,
    pub to_come: i32,
}

/// A Peace payment that runs `left` more turns, this one included: `gets` a turn, or `owes`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanPayment {
    pub kind: SupplyKind,
    pub gets: i32,
    pub owes: i32,
    pub left: i32,
}

/// What the world market takes of a material: `by_hand` this turn, and every turn what is free
/// `above` an amount.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanTrade {
    pub kind: SupplyKind,
    /// The market's `q` now (`market::traded`). Only this empire's trades move it here.
    pub q: i64,
    /// Sold by hand this turn.
    #[serde(default)]
    pub by_hand: i32,
    /// `Player::sell_above`.
    #[serde(default)]
    pub above: Option<i32>,
    /// `Player::buy_rules`.
    #[serde(default)]
    pub buy: Option<crate::market::BuyRule>,
    /// What open offers promise: never sold.
    #[serde(default)]
    pub promised: i32,
}

/// What the stockpiles hold now and everything that will move them, as things stand
/// (`PlayerView::stock_plan`). [`StockPlan::forecast`] plays it forward. The client changes it for this
/// turn's orders and asks again, so there is one forecast.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StockPlan {
    pub faction: Faction,
    /// What builds in progress leave of each kind.
    pub loose: Stock,
    /// What the next build in each city's queue costs: works leave it alone. Not a city with `next`:
    /// its queue moves up this turn.
    pub saved: Stock,
    /// Bought by hand at the world market this turn: it arrives after the works have run.
    #[serde(default)]
    pub arriving: Stock,
    /// What deposits and Peace payments bring this turn.
    pub rows: BTreeMap<SupplyKind, Breakdown>,
    pub mines: Vec<PlanMine>,
    pub payments: Vec<PlanPayment>,
    pub cities: Vec<WorksCity>,
    pub trades: Vec<PlanTrade>,
    /// What standing purchases can spend. None when the empire has none.
    #[serde(default)]
    pub gold: Option<crate::market::GoldPlan>,
}

/// One material in a [`StockPlan::forecast`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StockForecast {
    /// `StockpileView::income`.
    pub income: Breakdown,
    /// `StockpileView::coming`.
    pub coming: Vec<i32>,
    /// `StockpileView::used`.
    pub used: Vec<i32>,
    /// `StockpileView::saved`.
    #[serde(default)]
    pub saved: i32,
    /// `StockpileView::works`.
    pub works: Option<WorksView>,
    /// `StockpileView::hint` for a good whose works stand.
    pub hint: Option<String>,
}

impl StockPlan {
    fn of(
        state: &GameState,
        p: PlayerId,
        deposits: &[Deposit],
        roads: Option<&crate::rules::cities::RoadFlows>,
        gold: Option<crate::market::GoldPlan>,
    ) -> Self {
        let cities = plan_cities(state, p, roads);
        let starts = |id| cities.iter().any(|c| c.id == id && !c.next.is_empty());
        let mines = Resource::STRATEGIC
            .into_iter()
            .filter_map(|r| Some((SupplyKind::from_resource(r)?, r)))
            .flat_map(|(kind, r)| {
                let views = resources::deposit_views(state, p, deposits, r);
                views.into_iter().map(move |d| PlanMine {
                    kind,
                    supply: d.supply,
                    to_come: d.to_come,
                })
            })
            .filter(|mine| mine.supply > 0)
            .collect();
        let player = state.player(p);
        Self {
            faction: player.faction,
            loose: stock_of(|kind| loose(state, p, kind, None)),
            saved: stock_of(|kind| saved_for_queues(state, p, kind, |id| !starts(id))),
            arriving: Stock::new(),
            rows: base_rows(state, p, deposits, None),
            mines,
            payments: concession_rows(state, p, None)
                .into_iter()
                .map(|row| PlanPayment {
                    kind: row.kind,
                    gets: row.amount.max(0),
                    owes: row.owes,
                    left: row.left,
                })
                .collect(),
            cities,
            trades: (SupplyKind::ALL.into_iter())
                .map(|kind| PlanTrade {
                    kind,
                    q: crate::market::traded(state, kind),
                    by_hand: 0,
                    above: player.sell_above.get(&kind).copied(),
                    buy: player.buy_rules.get(&kind).copied(),
                    promised: crate::diplomacy::promised(state, p, kind),
                })
                .filter(|trade| trade.above.is_some() || trade.buy.is_some())
                .collect(),
            gold: gold.or_else(|| {
                (!player.buy_rules.is_empty()).then(|| {
                    let income = crate::economy::player_income(state, p).gold.total;
                    crate::market::GoldPlan::of(state, p, income)
                })
            }),
        }
    }

    /// What deposits bring on `turn`, counted from 1.
    fn mined(&self, turn: i32) -> Amounts {
        let mut out = Amounts::default();
        for mine in &self.mines {
            let left = mine.to_come - mine.supply * (turn - 1);
            out[mine.kind as usize] += mine.supply.min(left).max(0);
        }
        out
    }

    fn owed(&self, turn: i32) -> Amounts {
        let mut out = Amounts::default();
        for row in self.payments.iter().filter(|row| turn <= row.left) {
            out[row.kind as usize] += row.owes;
        }
        out
    }

    /// What of `stock` can be spent on `turn`, as [`free`] has it.
    fn free(&self, stock: &Amounts, turn: i32) -> Amounts {
        let (mined, owed) = (self.mined(turn), self.owed(turn));
        std::array::from_fn(|i| stock[i] - taken_from((owed[i] - mined[i]).max(0), stock[i]))
    }

    /// The market on `turn`, as `market::trade` has it: what is sold leaves `stock`, and what is
    /// bought is returned, because it arrives after the works have run.
    fn trade(&self, stock: &mut Amounts, prices: &mut [i64], gold: &mut i32, turn: i32) -> Amounts {
        use crate::market;
        let free = self.free(stock, turn);
        let mut spare = 0;
        if let Some(plan) = &self.gold {
            spare = plan.spare(*gold);
            *gold = gold.saturating_add(plan.income);
        }
        let mut bought = Amounts::default();
        if turn == 1 {
            bought = amounts(&self.arriving);
        }
        for (trade, q) in self.trades.iter().zip(prices) {
            let (kind, i) = (trade.kind, trade.kind as usize);
            let by_hand = if turn == 1 { trade.by_hand } else { 0 };
            let buying = bought[i] > 0;
            let left = (free[i] - trade.promised).max(0) - by_hand;
            let offered = (trade.above.filter(|_| !buying))
                .map_or(0, |above| left - market::kept(above, trade.buy));
            let sold = by_hand + market::standing_sale(kind, *q, by_hand, offered);
            stock[i] -= sold;
            *gold = gold.saturating_add(market::sell_total(kind, *q, sold));
            if let Some(rule) = trade.buy.filter(|_| !buying && by_hand == 0) {
                let missing = (rule.keep - left).min(crate::validation::MAX_STORED - stock[i]);
                let (amount, cost) =
                    market::standing_purchase(kind, *q, missing, rule.price, spare);
                bought[i] = amount;
                spare -= cost;
                *gold -= cost;
            }
            *q += i64::from(bought[i] - sold);
        }
        bought
    }

    /// Each city that finishes a build, or has none, starts the next one it can pay for, as
    /// `rules::cities::advance_queue_with_planning` has it. Gives the works that then run.
    fn start_queued(&self, stock: &mut Amounts) -> Works {
        let mut saved = amounts(&self.saved);
        let mut cities = self.cities.clone();
        for city in &mut cities {
            for cost in &city.returns {
                stock[cost.kind as usize] += cost.amount;
            }
            let mut queue = std::mem::take(&mut city.next);
            loop {
                let free = self.free(stock, 1);
                let first = first_to_start(&queue, |kind| free[kind as usize]);
                // Only what comes before the one that starts is looked at.
                let mut rest = queue.split_off(first.unwrap_or(queue.len())).into_iter();
                let started = rest.next();
                queue.retain(|q| q.start != QueuedStart::Never);
                queue.extend(rest);
                let Some(started) = started else {
                    break;
                };
                for cost in &started.costs {
                    stock[cost.kind as usize] -= cost.amount;
                }
                let Some(then) = started.then else {
                    city.converting = started.makes == Some(BuildingKind::HaberBoschPlant);
                    break;
                };
                city.buildings.extend(started.makes);
                queue = then;
            }
            for cost in queue.first().into_iter().flat_map(|q| &q.costs) {
                saved[cost.kind as usize] += cost.amount;
            }
        }
        Works::new(&cities, saved, self.faction)
    }

    /// This turn's income, the works, and the next [`OUTLOOK_TURNS`] turns: deposits run out, the market
    /// takes what a rule sells and brings what one buys, and works stop when they run short. A Peace payment ends with its
    /// agreement, takes no more than there is, and is set aside the turn before it falls due, as [`free`]
    /// has it. One coming in counts at this turn's amount: what its payer has is private.
    pub fn forecast(&self) -> BTreeMap<SupplyKind, StockForecast> {
        let mut prices: Vec<i64> = self.trades.iter().map(|trade| trade.q).collect();
        let mut gold = self.gold.as_ref().map_or(0, |plan| plan.start);
        let mut stock = amounts(&self.loose);
        let now = self.free(&stock, 1);
        let mut rows = self.rows.clone();
        let mut coming: [Vec<i32>; SupplyKind::ALL.len()] = Default::default();
        let mut used = coming.clone();
        let mut total = Amounts::default();
        let mut views = Default::default();
        let mut works = Works::new(&[], Amounts::default(), self.faction);
        for turn in 1..=OUTLOOK_TURNS as i32 {
            let bought = self.trade(&mut stock, &mut prices, &mut gold, turn);
            if turn == 1 {
                works = self.start_queued(&mut stock);
            }
            let ran = if turn == 1 {
                for (kind, row) in &rows {
                    stock[*kind as usize] += row.total;
                }
                views = works.run_now(&mut stock, &mut rows);
                views
            } else {
                let (mined, owed) = (self.mined(turn), self.owed(turn));
                for i in 0..stock.len() {
                    stock[i] += mined[i];
                    stock[i] -= taken_from(owed[i], stock[i]);
                }
                for row in self.payments.iter().filter(|row| turn <= row.left) {
                    stock[row.kind as usize] += row.gets;
                }
                works.run(&mut stock)
            };
            for (held, bought) in stock.iter_mut().zip(bought) {
                *held += bought;
            }
            for (made, view) in MADE.into_iter().zip(ran) {
                for cost in industry::recipe(made).uses {
                    total[cost.kind as usize] += cost.amount * view.running;
                }
            }
            let then = self.free(&stock, turn + 1);
            for i in 0..stock.len() {
                coming[i].push(then[i] - now[i]);
                used[i].push(total[i]);
            }
        }
        SupplyKind::ALL
            .into_iter()
            .map(|kind| {
                let made = MADE.iter().position(|&made| made == kind);
                let mut used = std::mem::take(&mut used[kind as usize]);
                if used.last() == Some(&0) {
                    used.clear();
                }
                let ran = made
                    .map(|i| views[i])
                    .filter(|w: &WorksView| w.standing > 0);
                let row = StockForecast {
                    income: rows.remove(&kind).unwrap_or_default(),
                    coming: std::mem::take(&mut coming[kind as usize]),
                    used,
                    saved: works.saved[kind as usize],
                    works: ran,
                    hint: ran
                        .filter(|_| kind.as_resource().is_none())
                        .map(|w| works_hint(self.faction, kind, Some(w))),
                };
                (kind, row)
            })
            .collect()
    }
}

/// What each stockpile gains or loses at the end of this turn as things stand, with the reasons.
pub fn income(state: &GameState, p: PlayerId) -> BTreeMap<SupplyKind, Breakdown> {
    let forecast = StockPlan::of(state, p, &resources::deposits(state, p), None, None).forecast();
    (forecast.into_iter())
        .map(|(kind, row)| (kind, row.income))
        .filter(|(_, income)| !income.parts.is_empty())
        .collect()
}

/// What the end of the turn brings `p`, once the market has taken its sales.
fn collected_income(
    state: &GameState,
    p: PlayerId,
    deposits: &[Deposit],
    collected: &[i32],
) -> BTreeMap<SupplyKind, Breakdown> {
    let mut rows = base_rows(state, p, deposits, Some(collected));
    let cities = works_cities(state, p);
    if !cities.is_empty() {
        let mut free = SupplyKind::ALL.map(|kind| loose(state, p, kind, None));
        for (kind, row) in &rows {
            free[*kind as usize] += row.total;
        }
        let saved = SupplyKind::ALL.map(|kind| saved_for_queues(state, p, kind, |_| true));
        Works::new(&cities, saved, state.player(p).faction).run_now(&mut free, &mut rows);
    }
    rows
}

/// What deposits and Peace payments bring this turn, before any works run.
fn base_rows(
    state: &GameState,
    p: PlayerId,
    deposits: &[Deposit],
    collected: Option<&[i32]>,
) -> BTreeMap<SupplyKind, Breakdown> {
    let mut out: BTreeMap<SupplyKind, Breakdown> = BTreeMap::new();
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
        for payment in paid.iter().filter(|row| row.kind == kind) {
            row.add(payment.label.clone(), payment.amount);
        }
        if !row.parts.is_empty() {
            out.insert(kind, row);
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

/// What `p`'s deposits bring in of `resource` this turn, before anything is taken.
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
    from.map(|d| resources::deposit_row(state, p, d).1).sum()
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
        .map(|(p, deposits)| (*p, collected_income(state, *p, deposits, &paid)))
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

/// The works that make a material, this turn as things stand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorksView {
    pub standing: i32,
    /// How many have the materials for this turn's work.
    pub running: i32,
    /// What the others wait for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waits_for: Option<SupplyKind>,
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
    /// stand, once the works have used theirs ([`turns_to`]). Add it to [`Self::free`], never to `held`.
    pub coming: Vec<i32>,
    /// How much works will have used of it by the end of each of those turns. Empty when they use none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub used: Vec<i32>,
    /// What the next build in each city's queue costs of it: works leave it alone.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub saved: i32,
    /// The works that make it. None without any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub works: Option<WorksView>,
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

/// [`plan_and_views`], without the plan.
pub fn views(state: &GameState, p: PlayerId) -> Vec<StockpileView> {
    plan_and_views(state, p, None, None).1
}

/// Every raw resource, then (with Industry) every good, in `SupplyKind` order, and the plan their
/// forecasts come from. `gold` is its Gold, if the caller has it.
pub(crate) fn plan_and_views(
    state: &GameState,
    p: PlayerId,
    roads: Option<&crate::rules::cities::RoadFlows>,
    gold: Option<crate::market::GoldPlan>,
) -> (StockPlan, Vec<StockpileView>) {
    let rules = state.setup.rule_experiments;
    let player = state.player(p);
    let deposits = resources::deposits(state, p);
    let plan = StockPlan::of(state, p, &deposits, roads, gold);
    let mut forecast = plan.forecast();
    let views = Resource::STRATEGIC
        .into_iter()
        .filter_map(SupplyKind::from_resource)
        .chain(GOODS.into_iter().filter(|_| rules.industry))
        .map(|kind| {
            let resource = kind.as_resource();
            let row = forecast.remove(&kind).unwrap_or_default();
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
                income: row.income,
                coming: row.coming,
                used: row.used,
                saved: row.saved,
                works: row.works,
                hint: source_hint(state, p, kind, &deposits, row.works),
                deposits: resource.map_or_else(Vec::new, |r| {
                    resources::deposit_views(state, p, &deposits, r)
                }),
            }
        })
        .collect();
    (plan, views)
}
