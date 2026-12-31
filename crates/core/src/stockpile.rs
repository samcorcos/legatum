//! Stockpiles (maintainer, 2026-12-30, #4200; replaced per-turn supply): strategic resources and the
//! goods made from them pile up each turn, and are spent when something is built.
//!
//! - **Income.** Every deposit pays its number (`resources::deposit_supply_for`) each turn. No cap.
//! - **Cost.** Every material something needs costs [`COST`] once (`industry::item_supply_kinds`,
//!   `upgrade_supply_needs`, `siege_supply_kind`). Purchases and upgrades pay at once. A build in
//!   progress sets its materials aside and pays when it finishes, so switching away returns them.
//! - **No upkeep.** Nothing that stands uses anything.
//! - **Works.** Forges, Munitions Works, Factories and Chip Fabs turn materials into goods each
//!   turn, after deals are signed. They leave [`KEPT`] of each material alone, or what the player set ([`reserve`]), and what the empire's
//!   open offers promise, so there is always something to build with or sell.
//! - **Trade.** A deal moves a lump once, when it is signed (`diplomacy::add_deal_resources`).
//!   Anything can also be bought or sold for Gold at the world `market`.

use crate::economy::Reason;
use crate::experiments::RuleExperiments;
use crate::industry::{self, SupplyKind};
use crate::kind_set::KindSet;
use crate::resources::{self, Deposit, Resource};
use crate::state::{City, GameState, Player};
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What one use of a material costs.
pub const COST: i32 = 10;

/// What the works leave of each material unless the player says otherwise ([`reserve`]): enough
/// for one use.
pub const KEPT: i32 = COST;

pub type Stock = BTreeMap<SupplyKind, i32>;

pub fn held(player: &Player, kind: SupplyKind) -> i32 {
    player.stock.get(&kind).copied().unwrap_or(0)
}

/// What the works leave of `kind`, so a player can save up more than one use.
pub fn reserve(player: &Player, kind: SupplyKind) -> i32 {
    player.reserve.get(&kind).copied().unwrap_or(KEPT)
}

fn item_kinds(state: &GameState, p: PlayerId, item: ProductionItem) -> Vec<SupplyKind> {
    industry::item_supply_kinds(state.setup.rule_experiments, &state.player(p).techs, item)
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
        .filter(|&(_, item)| item_kinds(state, p, item).contains(&kind))
        .collect()
}

fn set_aside(state: &GameState, p: PlayerId, kind: SupplyKind, except: Option<CityId>) -> i32 {
    builds_holding(state, p, kind, except).len() as i32 * COST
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

/// How many more things that need `kind` the empire can start now.
pub fn affordable(state: &GameState, p: PlayerId, kind: SupplyKind, except: Option<CityId>) -> i32 {
    (free(state, p, kind, except) / COST).max(0)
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

/// Pay for one use of each of `kinds`.
pub fn pay(state: &mut GameState, p: PlayerId, kinds: &[SupplyKind]) {
    for &kind in kinds {
        add(state, p, kind, -COST);
    }
}

pub fn pay_item(state: &mut GameState, p: PlayerId, item: ProductionItem) {
    let kinds = item_kinds(state, p, item);
    pay(state, p, &kinds);
}

pub fn pay_upgrade(state: &mut GameState, p: PlayerId, from: UnitKind, to: UnitKind) {
    let kinds = industry::upgrade_supply_needs(state.setup.rule_experiments, from, to);
    pay(state, p, &kinds);
}

pub fn pay_siege(state: &mut GameState, p: PlayerId) {
    if let Some(kind) = industry::siege_supply_kind(state.setup.rule_experiments) {
        pay(state, p, &[kind]);
    }
}

/// Removing Siege gives back what it cost.
pub fn return_siege(state: &mut GameState, p: PlayerId) {
    if let Some(kind) = industry::siege_supply_kind(state.setup.rule_experiments) {
        add(state, p, kind, COST);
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

/// Stockpiles for a position saved before there were any (tooling and test positions; the game
/// refuses old saves): what its builds in progress set aside, and ten turns of deposit income,
/// which is one use of each supply the empire had.
pub fn open_older_state(state: &mut GameState) {
    for p in state.players.iter().map(|p| p.id).collect::<Vec<_>>() {
        if !state.player(p).alive {
            continue;
        }
        let mut stock = Stock::new();
        for d in resources::deposits(state, p) {
            if let Some(kind) = SupplyKind::from_resource(d.resource) {
                *stock.entry(kind).or_default() += COST * resources::deposit_row(state, p, &d).1;
            }
        }
        for item in state.cities_of(p).filter_map(|c| c.producing) {
            for kind in item_kinds(state, p, item) {
                *stock.entry(kind).or_default() += COST;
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
    item_kinds(state, city.owner, item)
        .iter()
        .any(|&kind| held(player, kind) < COST)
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
    let kinds = item_kinds(state, p, item);
    shortage(state, p, &kinds, except, rows)
        .or_else(|| input_shortage(state, p, item, except, rows))
}

/// What a Factory, Munitions Works or Chip Fab uses in a turn when nothing runs short. A
/// Haber–Bosch Plant being built takes the Steel its Factory made (`industry::steel_diverted`).
pub fn works_take(
    rules: RuleExperiments,
    techs: &KindSet<TechId>,
    item: ProductionItem,
) -> Vec<(SupplyKind, i32)> {
    if !rules.industry {
        return Vec::new();
    }
    let (good, runs) = match item {
        ProductionItem::Building {
            building: BuildingKind::Factory,
        } => (SupplyKind::Machines, industry::MACHINES_PER_FACTORY),
        ProductionItem::Building {
            building: BuildingKind::MunitionsWorks,
        } => (SupplyKind::Munitions, industry::MUNITIONS_PER_WORKS),
        ProductionItem::Building {
            building: BuildingKind::ChipFab,
        } => (SupplyKind::Microchips, 1),
        industry::PLANT => return vec![(SupplyKind::Steel, industry::STEEL_PER_FORGE)],
        _ => return Vec::new(),
    };
    let (_, inputs, _) = recipe_parts(techs, good);
    inputs.into_iter().map(|(k, n)| (k, n * runs)).collect()
}

/// What a new Factory, Munitions Works or Chip Fab works with. None of them costs materials, and
/// none may be started or bought before it has every input (#3967, #4158). A Factory waits only for
/// Steel: it adds Production before Combustion gives its Oil a use. A Forge costs Iron already.
pub fn works_inputs(
    rules: RuleExperiments,
    techs: &KindSet<TechId>,
    item: ProductionItem,
) -> Vec<SupplyKind> {
    if item == industry::PLANT {
        return Vec::new();
    }
    let factory = ProductionItem::Building {
        building: BuildingKind::Factory,
    };
    let take = works_take(rules, techs, item).into_iter();
    take.map(|(kind, _)| kind)
        .filter(|&kind| item != factory || kind == SupplyKind::Steel)
        .collect()
}

/// Whether new works have an input: what comes in each turn ([`comes_in`]), or what is free above the
/// [`reserve`] that works leave alone, is more than the works that stand or are being built take in
/// a turn (`claimed`).
pub fn has_input(free: i32, keep: i32, comes_in: i32, claimed: i32) -> bool {
    (free - keep).max(comes_in) > claimed
}

/// What comes in of `kind` (`comes_in`, from its row) beside `plants` Haber–Bosch Plants being built
/// or just bought. Each stops 1 of the `steel` that comes in, and Machines are made of Steel.
pub fn comes_in_beside(kind: SupplyKind, comes_in: i32, steel: i32, plants: i32) -> i32 {
    if kind == SupplyKind::Machines && plants > 0 {
        comes_in
            .min(steel - plants * industry::STEEL_PER_FORGE)
            .max(0)
    } else {
        comes_in
    }
}

/// The Factories that make no Steel only because a Haber–Bosch Plant is being built there.
fn converting(state: &GameState, p: PlayerId) -> i32 {
    let plant = |c: &&City| {
        c.producing == Some(industry::PLANT)
            && !c.buildings.has_building(BuildingKind::HaberBoschPlant)
            && industry::city_has_working_forge(state, c)
    };
    state.cities_of(p).filter(plant).count() as i32
}

/// What comes in of each material every turn after what a Peace promised away, before any works take from it. A good counts only as
/// far as its inputs come in too. Goods made from what is in stock stop when that runs out, and
/// they would make this change with every order that spends or keeps a material. Nor does it
/// change when a city starts a Haber–Bosch Plant: that counts among what works take ([`works_take`],
/// [`comes_in_beside`]).
fn comes_in(state: &GameState, p: PlayerId, deposits: &[Deposit]) -> BTreeMap<SupplyKind, i32> {
    let mut out: BTreeMap<SupplyKind, i32> = Resource::STRATEGIC
        .into_iter()
        .filter_map(|r| Some((r, SupplyKind::from_resource(r)?)))
        .map(|(r, kind)| {
            let paid: i32 = deposits
                .iter()
                .filter(|d| d.resource == r)
                .map(|d| resources::deposit_row(state, p, d).1)
                .sum();
            let promised = crate::concessions::owed(state, p, r);
            let all = paid + resources::plant_supply(state, p, r);
            (kind, (all - promised).max(0))
        })
        .collect();
    if state.setup.rule_experiments.industry {
        for good in GOODS {
            let recipe = recipe(state.player(p), good);
            let inputs = recipe.inputs.iter().map(|(kind, n)| out[kind] / n);
            let mut works = runs(state, p, good);
            if good == SupplyKind::Steel {
                works += converting(state, p) * industry::STEEL_PER_FORGE;
            }
            let runs = inputs.fold(works, i32::min);
            out.insert(good, recipe.output * runs);
        }
    }
    out
}

/// What the works that stand take of `kind` in a turn when nothing runs short.
fn standing_take(state: &GameState, p: PlayerId, kind: SupplyKind) -> i32 {
    if !state.setup.rule_experiments.industry {
        return 0;
    }
    let player = state.player(p);
    GOODS
        .into_iter()
        .filter(|&good| good != SupplyKind::Steel)
        .flat_map(|good| {
            let recipe = recipe(player, good);
            let uses = recipe.inputs.into_iter().find(|&(k, _)| k == kind);
            uses.map(|(_, n)| n * runs(state, p, good))
        })
        .sum()
}

/// What works take of `kind` in a turn: those that stand, and those being built outside `except`.
fn claimed(state: &GameState, p: PlayerId, kind: SupplyKind, except: Option<CityId>) -> i32 {
    let rules = state.setup.rule_experiments;
    let techs = &state.player(p).techs;
    let building: i32 = state
        .cities_of(p)
        .filter(|c| Some(c.id) != except)
        .filter_map(|c| c.producing)
        .flat_map(|item| works_take(rules, techs, item))
        .filter(|&(k, _)| k == kind)
        .map(|(_, n)| n)
        .sum();
    standing_take(state, p, kind) + building
}

fn input_shortage<R: Reason>(
    state: &GameState,
    p: PlayerId,
    item: ProductionItem,
    except: Option<CityId>,
    rows: Option<&[StockpileView]>,
) -> Option<R> {
    // (material, free, claimed) for the inputs that the stock alone doesn't cover.
    let low: Vec<_> = works_inputs(state.setup.rule_experiments, &state.player(p).techs, item)
        .into_iter()
        .map(|kind| {
            (
                kind,
                free(state, p, kind, except),
                claimed(state, p, kind, except),
            )
        })
        .filter(|&(kind, free, claimed)| {
            !has_input(free, reserve(state.player(p), kind), 0, claimed)
        })
        .collect();
    if low.is_empty() {
        return None;
    }
    let own;
    let rows = match rows {
        Some(rows) => rows,
        None => {
            own = views(state, p);
            &own
        }
    };
    let steel = rows.iter().find(|row| row.kind == SupplyKind::Steel);
    let steel = steel.map_or(0, |row| row.comes_in);
    let plants = state
        .cities_of(p)
        .filter(|c| Some(c.id) != except && c.producing == Some(industry::PLANT))
        .count() as i32;
    let (row, free, claimed) = rows.iter().find_map(|row| {
        let &(_, free, claimed) = low.iter().find(|(kind, ..)| *kind == row.kind)?;
        let comes_in = comes_in_beside(row.kind, row.comes_in, steel, plants);
        (!has_input(free, row.keep, comes_in, claimed)).then_some((row, free, claimed))
    })?;
    Some(R::word(|| {
        input_text(row.kind, free, row.keep, claimed, &row.hint)
    }))
}

/// Explain the amount kept and any earlier claim on this input. Shared with the client.
pub fn input_text(kind: SupplyKind, free: i32, keep: i32, claimed: i32, hint: &str) -> String {
    let kind = kind.name();
    let why = if claimed > 0 {
        format!("Needs more {kind}: your other buildings take {claimed} a turn.")
    } else {
        let free = free.max(0);
        format!("Needs more than {keep} {kind}: you have {free} free.")
    };
    if keep == 0 {
        format!("{why} {hint}")
    } else {
        format!("{why} Your buildings only use {kind} above {keep}. {hint}")
    }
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
    let kinds = industry::upgrade_supply_needs(state.setup.rule_experiments, from, to);
    shortage(state, p, &kinds, None, rows)
}

/// Why the empire can't pay for one use of Microchips (`recursive_ai`).
pub(crate) fn microchips_shortage(state: &GameState, p: PlayerId) -> Option<String> {
    shortage(state, p, &[SupplyKind::Microchips], None, None)
}

pub(crate) fn siege_shortage<R: Reason>(
    state: &GameState,
    p: PlayerId,
    rows: Option<&[StockpileView]>,
) -> Option<R> {
    let kind = industry::siege_supply_kind(state.setup.rule_experiments)?;
    shortage(state, p, &[kind], None, rows)
}

fn shortage<R: Reason>(
    state: &GameState,
    p: PlayerId,
    kinds: &[SupplyKind],
    except: Option<CityId>,
    rows: Option<&[StockpileView]>,
) -> Option<R> {
    let kind = *kinds
        .iter()
        .find(|&&kind| free(state, p, kind, except) < COST)?;
    Some(R::word(|| {
        let text = |income: i32, hint: &str| {
            shortage_text(
                kind,
                held(state.player(p), kind),
                set_aside(state, p, kind, except) + promised_away(state, p, kind, except),
                income,
                hint,
            )
        };
        if let Some(row) = rows.and_then(|rows| rows.iter().find(|row| row.kind == kind)) {
            return text(row.income.total, &row.hint);
        }
        let deposits = resources::deposits(state, p);
        let income = income_from(state, p, &deposits, None);
        text(
            income.get(&kind).map_or(0, |b| b.total),
            &source_hint(state, p, kind, &deposits),
        )
    }))
}

/// "Needs 10 Steel: you have 4. +1 a turn, ready in 6 turns." `hint` says how to earn the material
/// when nothing comes in ([`StockpileView::hint`]). Shared with the client's plan forecasts.
pub fn shortage_text(
    kind: SupplyKind,
    held: i32,
    set_aside: i32,
    income: i32,
    hint: &str,
) -> String {
    let have = if set_aside > 0 {
        format!("{} free", (held - set_aside).max(0))
    } else {
        held.to_string()
    };
    let mut text = format!("Needs {COST} {}: you have {have}. ", kind.name());
    if income > 0 {
        let turns = (COST - held + set_aside + income - 1) / income;
        text += &format!(
            "+{income}\u{a0}a\u{a0}turn, ready in {turns} turn{}.",
            if turns == 1 { "" } else { "s" }
        );
    } else {
        text += hint;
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
    let recipe = recipe(player, kind);
    let works = crate::data::building_name_for(player.faction, recipe.works);
    let inputs: Vec<&str> = recipe.inputs.iter().map(|(k, _)| k.name()).collect();
    let (last, rest) = inputs.split_last().expect("works have inputs");
    let inputs = if rest.is_empty() {
        (*last).to_string()
    } else {
        format!("{} and {last}", rest.join(", "))
    };
    format!(
        "{} makes it from {inputs}.",
        capitalised(&resources::with_article_name(works))
    )
}

fn capitalised(s: &str) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

struct Recipe {
    works: BuildingKind,
    inputs: Vec<(SupplyKind, i32)>,
    output: i32,
}

fn recipe(player: &Player, good: SupplyKind) -> Recipe {
    let (works, inputs, output) = recipe_parts(&player.techs, good);
    Recipe {
        works,
        inputs,
        output,
    }
}

/// The building that makes `good`.
pub(crate) fn works_that_make(good: SupplyKind) -> BuildingKind {
    recipe_parts(&KindSet::default(), good).0
}

fn recipe_parts(
    techs: &KindSet<TechId>,
    good: SupplyKind,
) -> (BuildingKind, Vec<(SupplyKind, i32)>, i32) {
    use SupplyKind as S;
    match good {
        S::Steel => (BuildingKind::Forge, vec![(S::Iron, 1)], 1),
        S::Munitions => (
            BuildingKind::MunitionsWorks,
            vec![(S::Niter, 1), (S::Coal, 1)],
            1,
        ),
        S::Machines => (BuildingKind::Factory, vec![(S::Steel, 1), (S::Oil, 1)], 1),
        _ => {
            let mut inputs = vec![(S::Machines, 1), (S::Silicon, 1)];
            if !techs.contains(&TechId::NuclearFission) {
                inputs.push((S::Oil, 1));
            }
            (BuildingKind::ChipFab, inputs, industry::MICROCHIPS_PER_FAB)
        }
    }
}

/// What one run of the works that make `kind` uses; nothing for a raw material.
pub(crate) fn made_from(player: &Player, kind: SupplyKind) -> Vec<SupplyKind> {
    if kind.as_manufactured().is_none() {
        return Vec::new();
    }
    let inputs = recipe(player, kind).inputs.into_iter();
    inputs.map(|(input, _)| input).collect()
}

/// Runs `good` can be made this turn by the works that stand.
fn runs(state: &GameState, p: PlayerId, good: SupplyKind) -> i32 {
    let count = |works: &dyn Fn(&City) -> bool| state.cities_of(p).filter(|c| works(c)).count();
    (match good {
        SupplyKind::Steel => {
            count(&|c| industry::city_has_working_forge(state, c) && !industry::steel_diverted(c))
                * industry::STEEL_PER_FORGE as usize
        }
        SupplyKind::Munitions => {
            count(&|c| industry::city_has_working_munitions_works(state, c))
                * industry::MUNITIONS_PER_WORKS as usize
        }
        SupplyKind::Machines => {
            count(&|c| industry::city_has_working_factory(state, c))
                * industry::MACHINES_PER_FACTORY as usize
        }
        _ => count(&|c| industry::city_has_working_chip_fab(state, c)),
    }) as i32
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
        for (label, amount) in paid
            .iter()
            .filter(|(k, ..)| *k == kind)
            .map(|(_, l, n)| (l, n))
        {
            row.add(label.clone(), *amount);
        }
        if !row.parts.is_empty() {
            out.insert(kind, row);
        }
    }
    if !state.setup.rule_experiments.industry {
        return out;
    }
    let received = |kind| -> i32 {
        let rows = paid.iter().filter(|(k, _, n)| *k == kind && *n > 0);
        rows.map(|(.., n)| n).sum()
    };
    let mut free: BTreeMap<SupplyKind, i32> = Resource::STRATEGIC
        .into_iter()
        .filter_map(SupplyKind::from_resource)
        .chain(GOODS)
        .map(|kind| {
            // Works run on what is left after a payment, and not yet on one that comes in.
            let gain = out.get(&kind).map_or(0, |b| b.total) - received(kind);
            let promised = crate::diplomacy::promised(state, p, kind);
            (kind, loose(state, p, kind, None) - promised + gain)
        })
        .collect();
    let standing = |good| runs(state, p, good);
    let keep = |kind| reserve(player, kind);
    for (kind, label, n) in work(&player.techs, player.faction, &mut free, keep, standing) {
        out.entry(kind).or_default().add(label, n);
    }
    out
}

const MADE_INTO: &str = "Made into ";
const MADE_AT: &str = "Made at your ";
const PEACE_TERMS: &str = "Peace terms with ";

/// Runs the works on `free` and returns the income rows. `standing` is how many runs of a good the
/// works could make, and `keep` what they leave of a material.
fn work(
    techs: &KindSet<TechId>,
    faction: Faction,
    free: &mut BTreeMap<SupplyKind, i32>,
    keep: impl Fn(SupplyKind) -> i32,
    standing: impl Fn(SupplyKind) -> i32,
) -> Vec<(SupplyKind, String, i32)> {
    let mut rows = Vec::new();
    for good in GOODS {
        let (works, inputs, output) = recipe_parts(techs, good);
        let runs = inputs
            .iter()
            .map(|(kind, n)| (free.get(kind).copied().unwrap_or(0) - keep(*kind)) / n)
            .fold(standing(good), i32::min);
        if runs <= 0 {
            continue;
        }
        for (kind, n) in inputs {
            *free.entry(kind).or_default() -= n * runs;
            rows.push((kind, format!("{MADE_INTO}{}", good.name()), -n * runs));
        }
        let made = output * runs;
        *free.entry(good).or_default() += made;
        let works = crate::data::building_name_for(faction, works);
        rows.push((good, format!("{MADE_AT}{works}"), made));
    }
    rows
}

/// One material when the works start, as the orders queued this turn leave it.
#[derive(Clone, Debug, Deserialize)]
pub struct PlannedRow {
    pub kind: SupplyKind,
    /// Held, less what builds have set aside, offers promise and the market sells this turn.
    pub left: i32,
    pub keep: i32,
    /// [`StockpileView::income`], from before those orders.
    pub income: Breakdown,
}

/// The income of each of `rows` when the works run on what the queued orders leave. `standing` is
/// how many runs of each good the works could make.
pub fn planned_income(
    techs: &KindSet<TechId>,
    faction: Faction,
    rows: Vec<PlannedRow>,
    standing: &BTreeMap<SupplyKind, i32>,
) -> BTreeMap<SupplyKind, Breakdown> {
    let keeps: BTreeMap<_, _> = rows.iter().map(|r| (r.kind, r.keep)).collect();
    let mut free = BTreeMap::new();
    let mut out = BTreeMap::new();
    for row in rows {
        let mut income = Breakdown::default();
        let mut left = row.left;
        for (label, n) in row.income.parts {
            if label.starts_with(MADE_INTO) || label.starts_with(MADE_AT) {
                continue;
            }
            // Works don't run yet on a payment that comes in.
            if n < 0 || !label.starts_with(PEACE_TERMS) {
                left += n;
            }
            // Pushed, not added: a deposit that pays nothing keeps its row.
            income.total += n;
            income.parts.push((label, n));
        }
        free.insert(row.kind, left);
        out.insert(row.kind, income);
    }
    let keep = |kind| keeps.get(&kind).copied().unwrap_or(KEPT);
    let standing = |good| standing.get(&good).copied().unwrap_or(0);
    for (kind, label, n) in work(techs, faction, &mut free, keep, standing) {
        out.entry(kind).or_default().add(label, n);
    }
    out
}

/// What `p` pays and gets this turn under its Peace agreements: what was `collected`, or else what
/// `concessions::transfers` expects as things stand.
fn concession_rows(
    state: &GameState,
    p: PlayerId,
    collected: Option<&[i32]>,
) -> Vec<(SupplyKind, String, i32)> {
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
        let mut label = format!("{PEACE_TERMS}{people}");
        if paid < term.amount {
            label += &format!(" ({} agreed)", term.amount);
        }
        Some((
            SupplyKind::from_resource(term.resource)?,
            label,
            sign * paid,
        ))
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
/// from free stock, and the works run on the rest. Goods bought at the market are stored last: they
/// are there next turn, untouched by the works.
pub(crate) fn collect(
    state: &mut GameState,
    dealt: &crate::concessions::Dealt,
    events: &mut Vec<crate::events::Event>,
) {
    crate::concessions::cancel_lapsed(state, events);
    let paid = crate::concessions::transfers(state, Some(dealt));
    let gains: Vec<_> = state
        .players
        .iter()
        .filter(|p| p.alive)
        .map(|p| {
            let deposits = resources::deposits(state, p.id);
            (p.id, income_from(state, p.id, &deposits, Some(&paid)))
        })
        .collect();
    for (p, rows) in gains {
        for (kind, row) in rows {
            add(state, p, kind, row.total);
        }
    }
    for &(p, kind, amount) in &dealt.arriving {
        add(state, p, kind, amount);
    }
    crate::concessions::record(state, &paid, events);
}

/// A build in progress that holds [`COST`] of a material.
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
    /// What the works leave alone ([`reserve`]).
    pub keep: i32,
    /// What the works that stand take in a turn when nothing runs short.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub works_take: i32,
    /// What comes in every turn before works take from it ([`comes_in`]), for [`has_input`].
    #[serde(default, skip_serializing_if = "is_zero")]
    pub comes_in: i32,
    /// The change at the end of this turn as things stand.
    pub income: Breakdown,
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

    /// How many more things that need it can start now.
    pub fn affordable(&self) -> i32 {
        (self.free() / COST).max(0)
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
    let comes_in = comes_in(state, p, &deposits);
    Resource::STRATEGIC
        .into_iter()
        .filter_map(SupplyKind::from_resource)
        .chain(GOODS.into_iter().filter(|_| rules.industry))
        .map(|kind| {
            let resource = kind.as_resource();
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
                keep: reserve(player, kind),
                works_take: standing_take(state, p, kind),
                comes_in: comes_in.get(&kind).copied().unwrap_or(0),
                income: income.remove(&kind).unwrap_or_default(),
                hint: source_hint(state, p, kind, &deposits),
                deposits: resource.map_or_else(Vec::new, |r| {
                    resources::deposit_views(state, p, &deposits, r)
                }),
            }
        })
        .collect()
}
