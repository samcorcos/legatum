//! World Ages: one public card per Age.
//!
//! When the first empire reaches a new era, a new Age begins for the whole world and one card,
//! drawn at random from the Age's pool (`age_pool`), is revealed to everyone. A card is a price:
//! an empire pays it with `Action::PayAgeCard` and takes the card's VP for good (1 VP for the
//! Classical to Industrial Ages, 2 VP from the Machine Age on; `card_vp`). The card never expires,
//! but it costs the price of the Age in which it is paid (`Objective::price`), so waiting makes
//! it dearer. Two cards are captures instead (Breach, Humble the mighty): they count deeds since
//! the Age began (`EraRecord::base`) and score at turn end. At most one Age scores per empire
//! per turn (R2). The cards are a pure function of the game seed and the era index, so they
//! need no stored state.

use crate::data;
use crate::events::Event;
use crate::experiments::RuleExperiments;
use crate::goals::thousands;
use crate::resources::Resource;
use crate::rng::{Rng, purpose};
use crate::scoring;
use crate::state::GameState;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Fights an empire has won so far. Fight cards count from when their Age began
/// (`EraRecord::base`), so a capture made long ago banks nothing for a later Age.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FightStats {
    /// Cities taken from an empire ahead on VP, not counting capitals and wonder cities.
    #[serde(default, skip_serializing_if = "is_zero_u16")]
    pub humbled: u16,
    /// Captured walled cities that were not capitals or wonder cities.
    #[serde(default, skip_serializing_if = "is_zero_u16")]
    pub walled: u16,
    /// Promotion levels gained through XP by this empire's units (levels a unit starts with never
    /// count).
    #[serde(default, skip_serializing_if = "is_zero_u16")]
    pub promotions: u16,
}

impl FightStats {
    pub const ZERO: FightStats = FightStats {
        humbled: 0,
        walled: 0,
        promotions: 0,
    };

    pub fn is_zero(&self) -> bool {
        *self == Self::ZERO
    }

    fn since(self, base: FightStats) -> FightStats {
        FightStats {
            humbled: self.humbled.saturating_sub(base.humbled),
            walled: self.walled.saturating_sub(base.walled),
            promotions: self.promotions.saturating_sub(base.promotions),
        }
    }
}

fn is_zero_u16(n: &u16) -> bool {
    *n == 0
}

/// An Age an empire has entered. Captures count from its entry.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EraRecord {
    pub entered: u32,
    #[serde(default, skip_serializing_if = "FightStats::is_zero")]
    pub base: FightStats,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scored: Option<EraScore>,
}

/// How and when an era was scored: the objective's slot (its family's index) and the turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EraScore {
    pub turn: u32,
    pub slot: u8,
}

/// How a card is scored: by paying its price with a Pay order, or by a capture. Shown on the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Family {
    Pay,
    Fight,
}

impl Family {
    pub fn name(self) -> &'static str {
        match self {
            Family::Pay => "Pay",
            Family::Fight => "Fight",
        }
    }
}

/// One World Age card. Five are prices an empire chooses to pay (`Action::PayAgeCard`); two are
/// captures. What a card asks for depends on the Age that revealed it (`card_vp`: 1 VP or 2 VP)
/// and on the Age in which it is paid (`Objective::price`), so the kinds carry no numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Objective {
    /// Tribute: pay Gold.
    Tribute,
    /// Treatise: spend Science. Research waits until it is paid (`Player::treatise`).
    Treatise,
    /// Triumph: retire units with `TRIUMPH_LEVEL` promotions.
    Triumph,
    /// Levy: give up all supply of the Age's strategic resource (every strategic resource for a
    /// 2 VP card) for `LEVY_TURNS` turns (`Player::levy`).
    Levy,
    /// Emigration: the largest cities lose half their people.
    Emigration,
    /// Humble the mighty: capture a city from an empire ahead of you on VP; if you lead, from
    /// the rival with the most VP (`humbles`). A capital or wonder city never counts.
    HumbleTheMighty,
    /// Breach: capture a walled city. A capital or wonder city never counts.
    Breach,
}

/// The first Age whose card is worth 2 VP (the Modern Era, rules 106, #1010).
pub const TWO_VP_FROM_ERA: u8 = 8;
/// Promotions a unit needs to retire for a Triumph.
pub const TRIUMPH_LEVEL: u8 = 3;
/// Turns a Levy lasts: the length of a typical war.
pub const LEVY_TURNS: u32 = 30;
/// Units that must use a levied resource before a Levy can be paid, so it is never free: 2 for
/// a 1 VP card, 3 for a 2 VP card.
pub const LEVY_MIN_USERS: [u32; 2] = [2, 3];
/// The smallest city Emigration can halve.
pub const EMIGRATION_MIN_POPULATION: i32 = 4;

/// Gold for a 1 VP Tribute, by the Age in which it is paid (eras 2..9).
const TRIBUTE_GOLD: [u32; 8] = [320, 450, 600, 760, 920, 1080, 1240, 1400];
/// Gold for a 2 VP Tribute, by the Age in which it is paid (eras 8..9).
const TRIBUTE_GOLD_TWO: [u32; 2] = [1900, 2100];

/// The VP an Age's card is worth: 1 for Classical to World War (Ages 2–7), 2 from Modern on (Ages 8–9).
pub fn card_vp(era: u8) -> u32 {
    if era >= TWO_VP_FROM_ERA { 2 } else { 1 }
}

/// What a card costs: one posted number for what flows every turn (Gold, Science), a share for
/// what an empire holds (veterans, supply, people), a count of captures for the Fight cards.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "price")]
pub enum Price {
    Gold {
        amount: u32,
    },
    /// The Inca's Tribute (no Gold, `data::no_gold_rules`): the Gold price paid in Food instead,
    /// one Food for one Gold (`price_in_kind`). Their cities' surplus Food goes to it until it is
    /// paid (`Player::food_tribute`), so they do not grow meanwhile.
    Food {
        amount: u32,
    },
    Science {
        amount: u32,
    },
    /// Retire `units` units, each with `level` promotions or more.
    Veterans {
        units: u16,
        level: u8,
    },
    /// Give up all supply of these resources for `turns` turns.
    Supply {
        resources: Vec<Resource>,
        turns: u32,
    },
    /// The `cities` largest cities lose half their people.
    People {
        cities: u16,
    },
    /// Capture `cities` qualifying cities after the Age began.
    Captures {
        cities: u16,
    },
}

/// Units to retire or cities to halve: 1, 1, 2, 2 for a 1 VP card paid in the Classical to
/// Industrial Ages (2 after that), 3, 3, 4, 4 for a 2 VP card.
fn share_count(card_era: u8, pay_era: u8) -> u16 {
    if card_vp(card_era) == 2 {
        if pay_era >= 8 { 4 } else { 3 }
    } else if pay_era >= 4 {
        2
    } else {
        1
    }
}

/// The Age's dearest technologies in this game's tree, at list price: two for a 1 VP card, three
/// for a 2 VP card.
fn treatise_science(rules: RuleExperiments, card_era: u8, pay_era: u8) -> u32 {
    let mut costs: Vec<i32> = TechId::ALL
        .into_iter()
        .filter(|t| crate::eras::in_tree(rules, *t))
        .map(|t| crate::eras::tech_def(rules, t))
        .filter(|t| t.era + 1 == pay_era)
        .map(|t| t.cost)
        .collect();
    costs.sort_unstable_by(|a, b| b.cmp(a));
    let n = if card_vp(card_era) == 2 { 3 } else { 2 };
    costs.iter().take(n).sum::<i32>().max(0) as u32
}

impl Objective {
    pub fn family(self) -> Family {
        match self {
            Objective::HumbleTheMighty | Objective::Breach => Family::Fight,
            _ => Family::Pay,
        }
    }

    /// The card's short name.
    pub fn name(self) -> &'static str {
        match self {
            Objective::Tribute => "Tribute",
            Objective::Treatise => "Treatise",
            Objective::Triumph => "Triumph",
            Objective::Levy => "Levy",
            Objective::Emigration => "Emigration",
            Objective::HumbleTheMighty => "Humble the mighty",
            Objective::Breach => "Breach",
        }
    }

    /// What the card of Age `card_era` costs when paid in Age `pay_era` (never earlier than its
    /// own Age). The `objective-scale` percent scales Gold and Science only.
    pub fn price(self, card_era: u8, pay_era: u8, rules: RuleExperiments) -> Price {
        let pay_era = pay_era.clamp(card_era.max(2), data::era_count().max(2));
        let two = card_vp(card_era) == 2;
        let scale = rules.objective_scale_percent();
        let scaled = |n: u32| (n * u32::from(scale) + 50) / 100;
        match self {
            Objective::Tribute => {
                let amount = if two {
                    TRIBUTE_GOLD_TWO[usize::from(pay_era.saturating_sub(TWO_VP_FROM_ERA)).min(1)]
                } else {
                    TRIBUTE_GOLD[usize::from(pay_era - 2).min(7)]
                };
                Price::Gold {
                    amount: scaled(amount),
                }
            }
            Objective::Treatise => Price::Science {
                amount: scaled(treatise_science(rules, card_era, pay_era)),
            },
            Objective::Triumph => Price::Veterans {
                units: share_count(card_era, pay_era),
                level: TRIUMPH_LEVEL,
            },
            Objective::Levy => Price::Supply {
                resources: if two {
                    Resource::STRATEGIC.to_vec()
                } else {
                    crate::resources::era_resource(pay_era - 1)
                        .into_iter()
                        .collect()
                },
                turns: LEVY_TURNS,
            },
            Objective::Emigration => Price::People {
                cities: share_count(card_era, pay_era),
            },
            Objective::HumbleTheMighty | Objective::Breach => Price::Captures {
                cities: if two { 2 } else { 1 },
            },
        }
    }

    /// The card's rule as printed for Age `card_era` when paid in Age `pay_era`.
    pub fn text(self, card_era: u8, pay_era: u8, rules: RuleExperiments) -> String {
        self.printed(&self.price(card_era, pay_era, rules))
    }

    /// The card's rule for this price, as players read it: "Tribute: pay 1,400 Gold".
    pub fn printed(self, price: &Price) -> String {
        let text = self.describe(price.clone());
        match price {
            Price::Gold { amount } | Price::Food { amount } | Price::Science { amount } => {
                text.replace(&amount.to_string(), &thousands(*amount as i32))
            }
            _ => text,
        }
    }

    /// The card's rule for this price as the game's history records it, with a plain number. The
    /// history is part of the state hash, so rewording this changes every tape that scores a card.
    pub fn describe(self, price: Price) -> String {
        let plural = |n: u16, one: &str, many: &str| {
            if n == 1 {
                one.to_string()
            } else {
                format!("{n} {many}")
            }
        };
        match (self, price) {
            (_, Price::Gold { amount }) => format!("Tribute: pay {amount} Gold"),
            (_, Price::Food { amount }) => {
                format!("Tribute: pay {amount} Food. Your cities don't grow until it is paid")
            }
            (_, Price::Science { amount }) => {
                format!("Treatise: spend {amount} Science. Research waits until it is paid")
            }
            (_, Price::Veterans { units, level }) => format!(
                "Triumph: retire {} with {level} promotions",
                plural(units, "a unit", "units")
            ),
            (_, Price::Supply { resources, turns }) => {
                let what = match resources.as_slice() {
                    [one] => format!("all your {}", crate::resources::name(*one)),
                    _ => "every strategic resource".to_string(),
                };
                format!("Levy: give up {what} for {turns} turns")
            }
            (_, Price::People { cities }) => format!(
                "Emigration: {} half its people",
                if cities == 1 {
                    "your largest city loses".to_string()
                } else {
                    format!("each of your {cities} largest cities loses")
                }
            ),
            (Objective::Breach, Price::Captures { cities }) => format!(
                "Breach: capture {} with Walls",
                plural(cities, "a city", "cities")
            ),
            (_, Price::Captures { cities }) => format!(
                "Humble the mighty: capture {} from a rival ahead of you on VP",
                plural(cities, "a city", "cities")
            ),
        }
    }
}

use Objective as O;

const AGE_POOL_ITEMS: [Objective; 7] = [
    O::Tribute,
    O::Treatise,
    O::Triumph,
    O::Levy,
    O::Emigration,
    O::HumbleTheMighty,
    O::Breach,
];

/// The cards a World Age (era 2..9) can draw from: the same seven kinds in every Age. What each
/// asks for comes from the Age (`Objective::price`).
pub fn age_pool(era: u8) -> Vec<Objective> {
    if !(2..=data::era_count()).contains(&era) {
        return Vec::new();
    }
    AGE_POOL_ITEMS.to_vec()
}

/// The Age's whole pool, in `age_pool` order (kept for callers that list the pool; the lobby
/// size no longer changes a card).
pub fn scaled_pool(_setup: &crate::state::GameSetup, era: u8) -> Vec<Objective> {
    age_pool(era)
}

/// Compute the drawn `(pool_index, Objective)` for every era `2..=era_count()` for `seed`,
/// cached per thread so repeated view/objective queries avoid repeated SHA-256 RNG derivations
/// and heap allocations.
fn drawn_card_cached(seed: u64, era: u8) -> Option<(usize, Objective)> {
    let max_era = data::era_count();
    if era < 2 || era > max_era {
        return None;
    }
    type DrawnCardTable = [Option<(usize, Objective)>; 16];
    type DrawnCardCache = (u64, bool, DrawnCardTable);
    thread_local! {
        static CACHE: std::cell::Cell<DrawnCardCache> =
            const { std::cell::Cell::new((0, false, [None; 16])) };
    }
    let idx = usize::from(era);
    CACHE.with(|cell| {
        let (cached_seed, valid, mut table) = cell.get();
        if valid && cached_seed == seed {
            return table[idx];
        }
        table = [None; 16];
        let mut used_mask = 0u8;
        let mut last_idx: Option<usize> = None;
        for e in 2..=max_era {
            let mut open = [(0usize, O::Tribute); 7];
            let mut open_len = 0usize;
            for (i, &o) in AGE_POOL_ITEMS.iter().enumerate() {
                if (used_mask & (1u8 << i)) == 0 {
                    open[open_len] = (i, o);
                    open_len += 1;
                }
            }
            if open_len == 0 {
                // A new cycle: every kind is open again except the previous Age's.
                used_mask = 0;
                for (i, &o) in AGE_POOL_ITEMS.iter().enumerate() {
                    if Some(i) != last_idx {
                        open[open_len] = (i, o);
                        open_len += 1;
                    }
                }
            }
            let mut rng = Rng::derive(seed, &[u64::from(e), purpose::OBJECTIVES, 97]);
            let drawn = open[rng.range(0, open_len as i64 - 1) as usize];
            used_mask |= 1u8 << drawn.0;
            last_idx = Some(drawn.0);
            table[usize::from(e)] = Some(drawn);
        }
        cell.set((seed, true, table));
        table[idx]
    })
}

/// The single card drawn for an Age, identical for every empire in a game, with its index in
/// `age_pool`. No kind is drawn twice until every kind has been drawn: seven kinds over eight
/// Ages, so only the last Age repeats a kind, and never the kind of the Age before it. Empty
/// for era 1 and for eras beyond the tree.
pub fn drawn_from_pool(setup: &crate::state::GameSetup, era: u8) -> Vec<(usize, Objective)> {
    drawn_card_cached(setup.seed, era).into_iter().collect()
}

/// The card of an Age (one per Age), identical for every empire in a game. Empty for era 1 and
/// for eras beyond the tree.
pub fn era_objectives(setup: &crate::state::GameSetup, era: u8) -> Vec<Objective> {
    drawn_card_cached(setup.seed, era)
        .map(|(_, o)| o)
        .into_iter()
        .collect()
}

/// The one card of an Age.
pub fn card_of(setup: &crate::state::GameSetup, era: u8) -> Option<Objective> {
    drawn_card_cached(setup.seed, era).map(|(_, o)| o)
}

/// The slot a card takes in its Age's list: always 0 (one card per Age).
pub fn slot_in(setup: &crate::state::GameSetup, era: u8, objective: Objective) -> u8 {
    let _ = (setup, era, objective);
    0
}

/// A Treatise being paid: this turn's Science goes to it, not to research, until `paid`
/// reaches `price`. The price is fixed when the order is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Treatise {
    pub era: u8,
    pub price: u32,
    pub paid: u32,
}

/// A Levy in force: these resources supply nothing through turn `until` (`resources::supplied`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Levy {
    pub until: u32,
    pub resources: Vec<Resource>,
}

/// Units that must use a levied resource before Age `era`'s Levy can be paid.
pub fn levy_min_users(era: u8) -> u32 {
    LEVY_MIN_USERS[usize::from(card_vp(era) == 2)]
}

/// Pure count for `levy_users`: counts distinct units (and in `industry` mode, working
/// industrial buildings) using a resource among `resources` with positive pre-Levy supply.
/// `Some(unit_id)` deduplicates units drawing multiple resources (e.g. `Machines` + `Silicon`);
/// `None` counts each item once. Shared by `levy_users` and client forecasts.
pub fn levy_users_from(
    users: impl IntoIterator<Item = (Option<UnitId>, Resource)>,
    resources: &[Resource],
    supply_before_levy: impl Fn(Resource) -> i32,
) -> u32 {
    let held: Vec<Resource> = resources
        .iter()
        .copied()
        .filter(|r| supply_before_levy(*r) > 0)
        .collect();
    if held.is_empty() {
        return 0;
    }
    let mut counted_units: std::collections::BTreeSet<UnitId> = std::collections::BTreeSet::new();
    let mut count = 0u32;
    for (unit, r) in users {
        if !held.contains(&r) {
            continue;
        }
        if let Some(id) = unit {
            if counted_units.insert(id) {
                count += 1;
            }
        } else {
            count += 1;
        }
    }
    count
}

/// Units of empire `p` (land/sea units and hangared aircraft) that a Levy on `resources` would
/// leave unsupplied: those that use one of the resources the empire has supply of now. A unit
/// whose resource the empire has no deposit of is unsupplied already and gives nothing up.
/// In `industry` mode, also counts working industrial buildings using the levied resource
/// (and `Machines`-using units when Oil is levied) so Coal and Oil Levies genuinely shut down
/// industry when paid.
pub fn levy_users(state: &GameState, p: PlayerId, resources: &[Resource]) -> u32 {
    if resources
        .iter()
        .all(|r| supply_before_levy(state, p, *r) <= 0)
    {
        return 0;
    }
    let rules = state.setup.rule_experiments;
    let industry = rules.industry;
    let mut entries: Vec<(Option<UnitId>, Resource)> = crate::resources::current_users(state, p)
        .into_iter()
        .filter_map(|(user, r)| match user {
            crate::resources::SupplyUser::Unit { unit }
            | crate::resources::SupplyUser::Machines { unit } => Some((Some(unit), r)),
            crate::resources::SupplyUser::Building { city, building }
                if industry
                    && matches!(
                        building,
                        BuildingKind::Forge | BuildingKind::Factory | BuildingKind::FertilizerWorks
                    )
                    && state.cities.get(&city).is_some_and(|c| {
                        crate::resources::building_is_working(state, c, building)
                    }) =>
            {
                Some((None, r))
            }
            _ => None,
        })
        .collect();
    if industry {
        for u in state.units_of(p) {
            for &r in resources {
                if crate::resources::unit_uses_resource_in(rules, u.kind, r)
                    && crate::resources::unit_need_in(rules, u.kind) != Some(r)
                {
                    entries.push((Some(u.id), r));
                }
            }
        }
        for a in &state.aircraft {
            if state.cities.get(&a.city).is_some_and(|c| c.owner == p) {
                for &r in resources {
                    if crate::resources::unit_uses_resource_in(rules, a.kind, r)
                        && crate::resources::unit_need_in(rules, a.kind) != Some(r)
                    {
                        entries.push((Some(a.id), r));
                    }
                }
            }
        }
    }
    levy_users_from(entries, resources, |r| supply_before_levy(state, p, r))
}

/// The number a card's progress counts up to (`progress`), for the card of Age `card_era`.
pub fn price_target(price: &Price, card_era: u8) -> u32 {
    match price {
        Price::Gold { amount } | Price::Food { amount } | Price::Science { amount } => *amount,
        Price::Veterans { units, .. } => u32::from(*units),
        Price::Supply { .. } => levy_min_users(card_era),
        Price::People { cities } | Price::Captures { cities } => u32::from(*cities),
    }
}

/// The price of Age `era`'s card for the game in `state`, at today's Age.
pub fn price_now(state: &GameState, era: u8) -> Option<(Objective, Price)> {
    if crate::missions::enabled(state) {
        return None;
    }
    let card = card_of(&state.setup, era)?;
    let rules = state.setup.rule_experiments;
    Some((card, card.price(era, revealed_era(state), rules)))
}

/// The card's printed rule at today's price.
pub fn text_now(state: &GameState, era: u8) -> Option<String> {
    let card = card_of(&state.setup, era)?;
    let rules = state.setup.rule_experiments;
    Some(card.text(era, revealed_era(state), rules))
}

/// `price` as an empire of `faction` under `faction_rules_off` pays it: the Inca, who have no
/// Gold, pay a Gold price in Food, one for one (the Gold and Food projects both turn a quarter of
/// a city's Production into their yield). Shared with client forecasts.
pub fn price_in_kind_for(
    faction_rules_off: crate::experiments::FactionRuleSet,
    faction: Faction,
    price: Price,
) -> Price {
    match price {
        Price::Gold { amount } if data::no_gold_rules(faction_rules_off, faction) => {
            Price::Food { amount }
        }
        price => price,
    }
}

/// `price` as empire `p` pays it (`price_in_kind_for`).
pub fn price_in_kind(state: &GameState, p: PlayerId, price: Price) -> Price {
    price_in_kind_for(
        state.setup.rule_experiments.faction_rules_off,
        state.player(p).faction,
        price,
    )
}

/// `price_now` as empire `p` pays it (`price_in_kind`).
pub fn price_for(state: &GameState, p: PlayerId, era: u8) -> Option<(Objective, Price)> {
    let (card, price) = price_now(state, era)?;
    // A Food Tribute being paid keeps the price fixed when it was ordered, as the Treatise does.
    if let Some(t) = state.player(p).food_tribute
        && t.era == era
        && matches!(price, Price::Gold { .. })
    {
        return Some((card, Price::Food { amount: t.price }));
    }
    Some((card, price_in_kind(state, p, price)))
}

/// The card's rule at the price empire `p` pays (`price_in_kind`), as recorded (`Objective::describe`).
pub fn text_for(state: &GameState, p: PlayerId, era: u8) -> Option<String> {
    let (card, price) = price_for(state, p, era)?;
    Some(card.describe(price))
}

/// The empire's ground units and aircraft that may retire for a Triumph, most promoted first.
pub fn triumph_candidates(state: &GameState, p: PlayerId) -> Vec<UnitId> {
    let faction = state.player(p).faction;
    let off = state.setup.rule_experiments.faction_rules_off;
    let aircraft = state
        .aircraft
        .iter()
        .filter(|a| crate::rules::air::owner_of(state, a) == Some(p))
        .map(|a| (a.id, a.xp));
    let mut units: Vec<(u8, UnitId)> = state
        .units_of(p)
        .filter(|u| data::unit_stats(u.kind).military && u.kind != UnitKind::Scout)
        .map(|u| (u.id, u.xp))
        .chain(aircraft)
        .map(|(id, xp)| {
            (
                crate::rules::promotion::level_for_rules(off, faction, xp),
                id,
            )
        })
        .filter(|(level, _)| *level >= TRIUMPH_LEVEL)
        .collect();
    units.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    units.into_iter().map(|(_, id)| id).collect()
}

/// Pure Emigration target selection over `(city, population)` pairs: largest first (ties: lowest
/// id), each losing `population / 2`, ignoring cities below `EMIGRATION_MIN_POPULATION`. Shared
/// by `emigration_plan` and client forecasts.
pub fn emigration_plan_from(
    cities: impl IntoIterator<Item = (CityId, i32)>,
    count: u16,
) -> Vec<(CityId, i32)> {
    let mut all: Vec<(i32, CityId)> = cities
        .into_iter()
        .filter(|&(_, population)| population >= EMIGRATION_MIN_POPULATION)
        .map(|(id, population)| (population, id))
        .collect();
    all.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    all.into_iter()
        .take(usize::from(count))
        .map(|(population, id)| (id, population / 2))
        .collect()
}

/// The cities Emigration would halve, largest first (ties: lowest id), with the people each
/// loses. Shorter than `cities` when the empire has too few cities of
/// `EMIGRATION_MIN_POPULATION` or more.
pub fn emigration_plan(state: &GameState, p: PlayerId, cities: u16) -> Vec<(CityId, i32)> {
    emigration_plan_from(state.cities_of(p).map(|c| (c.id, c.population)), cities)
}

/// Supply of `resource` the empire's deposits would give with no Levy in force.
fn supply_before_levy(state: &GameState, p: PlayerId, resource: Resource) -> i32 {
    crate::resources::supplied_ignoring_levy(state, p, resource)
}

/// Captures that count for a Fight card of Age `era` so far.
fn captures(state: &GameState, p: PlayerId, era: u8, card: Objective) -> u32 {
    let player = state.player(p);
    let Some(record) = player.eras.get(&era) else {
        return 0;
    };
    let since = player.fight.since(record.base);
    u32::from(match card {
        Objective::Breach => since.walled,
        _ => since.humbled,
    })
}

/// How far empire `p` is towards Age `era`'s card, as (current, target): Gold held against the
/// price, Science paid into the Treatise (or banked, before it starts), veterans that could
/// retire, units that use the levied resources, cities that could be halved, a walled capital
/// (1 of 1), captures made. An unopened Age counts nothing.
pub fn progress(state: &GameState, p: PlayerId, era: u8) -> (u32, u32) {
    let Some((card, price)) = price_for(state, p, era) else {
        return (0, 0);
    };
    let player = state.player(p);
    if !player.eras.contains_key(&era) {
        return (0, 0);
    }
    match price {
        Price::Gold { amount } => (player.gold.max(0) as u32, amount),
        Price::Food { amount } => match player.food_tribute {
            Some(t) if t.era == era => (t.paid, t.price),
            _ => (0, amount),
        },
        Price::Science { amount } => match player.treatise {
            Some(t) if t.era == era => (t.paid, t.price),
            _ => (player.science_stored.max(0) as u32, amount),
        },
        Price::Veterans { units, .. } => {
            (triumph_candidates(state, p).len() as u32, u32::from(units))
        }
        Price::Supply { resources, .. } => (
            levy_users(state, p, &resources),
            LEVY_MIN_USERS[usize::from(card_vp(era) == 2)],
        ),
        Price::People { cities } => (
            emigration_plan(state, p, cities).len() as u32,
            u32::from(cities),
        ),
        Price::Captures { cities } => (captures(state, p, era, card), u32::from(cities)),
    }
}

/// Snapshot of an empire's state relevant to validating and resolving `Action::PayAgeCard`.
#[derive(Clone, Debug)]
pub struct PayState {
    pub era: u8,
    pub entered: bool,
    pub era_scored: bool,
    pub card: Objective,
    pub price: Price,
    pub gold: i32,
    pub has_food_tribute: bool,
    pub has_treatise: bool,
    pub has_levy: bool,
    pub industry: bool,
}

/// Validated state effects of paying a World Age card (`Action::PayAgeCard`), shared between
/// `pay_blocker` / `pay` and client forecasts (`legatum-client`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PayEffect {
    Gold {
        amount: u32,
    },
    FoodTribute {
        era: u8,
        amount: u32,
    },
    Treatise {
        era: u8,
        amount: u32,
    },
    RetireUnits {
        units: Vec<UnitId>,
        need: u16,
        level: u8,
    },
    Levy {
        resources: Vec<Resource>,
        turns: u32,
    },
    Emigration {
        plan: Vec<(CityId, i32)>,
    },
}

/// Validate and compute the typed payment effect for `Action::PayAgeCard` against `ctx`.
/// Shared by `pay_blocker`, `pay`, and client forecasts so payment rules and post-purchase
/// Emigration selection live in one place.
pub fn evaluate_pay(
    ctx: &PayState,
    units: &[UnitId],
    triumph_candidates: impl FnOnce() -> Vec<UnitId>,
    supply_before_levy: impl Fn(Resource) -> i32,
    levy_users: impl Fn(&[Resource]) -> u32,
    cities: impl FnOnce() -> Vec<(CityId, i32)>,
) -> Result<PayEffect, String> {
    if !ctx.entered {
        return Err("That Age has not begun".into());
    }
    if ctx.era_scored {
        return Err("You have already scored that Age".into());
    }
    if !matches!(ctx.card, Objective::Triumph) && !units.is_empty() {
        return Err("Only a Triumph retires units".into());
    }
    match &ctx.price {
        Price::Captures { .. } => Err(format!(
            "{} is scored by the capture itself, not paid",
            ctx.card.name()
        )),
        Price::Gold { amount } => {
            if i64::from(ctx.gold) < i64::from(*amount) {
                return Err(format!(
                    "The Tribute costs {} Gold; you have {}",
                    thousands(*amount as i32),
                    thousands(ctx.gold.max(0))
                ));
            }
            Ok(PayEffect::Gold { amount: *amount })
        }
        Price::Food { amount } => {
            if ctx.has_food_tribute {
                return Err("You are already paying a Tribute".into());
            }
            Ok(PayEffect::FoodTribute {
                era: ctx.era,
                amount: *amount,
            })
        }
        Price::Science { amount } => {
            if ctx.has_treatise {
                return Err("You are already paying a Treatise".into());
            }
            Ok(PayEffect::Treatise {
                era: ctx.era,
                amount: *amount,
            })
        }
        Price::Veterans { units: need, level } => {
            if units.len() != usize::from(*need) {
                return Err(format!(
                    "The Triumph retires {need} {} with {level} promotions; choose exactly {need}",
                    if *need == 1 { "unit" } else { "units" }
                ));
            }
            let candidates = triumph_candidates();
            let mut seen = std::collections::BTreeSet::new();
            for id in units {
                if !seen.insert(*id) {
                    return Err("A unit can retire only once".into());
                }
                if !candidates.contains(id) {
                    return Err(format!(
                        "Only your own units with {level} promotions or more can retire for a Triumph"
                    ));
                }
            }
            Ok(PayEffect::RetireUnits {
                units: units.to_vec(),
                need: *need,
                level: *level,
            })
        }
        Price::Supply { resources, turns } => {
            if ctx.has_levy {
                return Err("You are already under a Levy".into());
            }
            if !resources.iter().any(|r| supply_before_levy(*r) > 0) {
                return Err(match resources.as_slice() {
                    [one] => format!(
                        "The Levy needs a deposit of {} in your land",
                        crate::resources::name(*one)
                    ),
                    _ => "The Levy needs a strategic resource deposit in your land".to_string(),
                });
            }
            let need = levy_min_users(ctx.era);
            let users = levy_users(resources);
            if users < need {
                return Err(match resources.as_slice() {
                    [one] => {
                        let noun = if !ctx.industry {
                            "units"
                        } else {
                            match one {
                                Resource::Iron => "units or working Forges",
                                Resource::Coal => "units or working Factories",
                                Resource::Niter => "units or working Fertilizer Works",
                                _ => "units",
                            }
                        };
                        format!(
                            "The Levy needs {need} {noun} that use {}; you have {users}",
                            crate::resources::name(*one)
                        )
                    }
                    _ => {
                        let noun = if ctx.industry {
                            "units or working Forges/Factories"
                        } else {
                            "units"
                        };
                        format!(
                            "The Levy needs {need} {noun} that use a strategic resource; you have {users}"
                        )
                    }
                });
            }
            Ok(PayEffect::Levy {
                resources: resources.clone(),
                turns: *turns,
            })
        }
        Price::People { cities: need } => {
            let plan = emigration_plan_from(cities(), *need);
            let ready = plan.len();
            if ready < usize::from(*need) {
                return Err(format!(
                    "Emigration needs {need} {} of {EMIGRATION_MIN_POPULATION} or more people; you have {ready}",
                    if *need == 1 { "city" } else { "cities" }
                ));
            }
            Ok(PayEffect::Emigration { plan })
        }
    }
}

fn evaluate_pay_in_state(
    state: &GameState,
    p: PlayerId,
    era: u8,
    units: &[UnitId],
) -> Option<Result<PayEffect, String>> {
    let player = state.player(p);
    let Some(record) = player.eras.get(&era) else {
        return Some(Err("That Age has not begun".into()));
    };
    if record.scored.is_some() {
        return Some(Err("You have already scored that Age".into()));
    }
    if crate::missions::enabled(state) {
        return Some(Err("Missions score in this game, not Age cards".into()));
    }
    let (card, price) = price_for(state, p, era)?;
    let ctx = PayState {
        era,
        entered: true,
        era_scored: false,
        card,
        price,
        gold: player.gold,
        has_food_tribute: player.food_tribute.is_some(),
        has_treatise: player.treatise.is_some(),
        has_levy: player.levy.is_some(),
        industry: state.setup.rule_experiments.industry,
    };
    Some(evaluate_pay(
        &ctx,
        units,
        || triumph_candidates(state, p),
        |r| supply_before_levy(state, p, r),
        |rs| levy_users(state, p, rs),
        || state.cities_of(p).map(|c| (c.id, c.population)).collect(),
    ))
}

/// Why empire `p` cannot pay Age `era`'s card now with these `units` (the veterans to retire;
/// empty for every other card), or None when the Pay order is legal.
pub fn pay_blocker(state: &GameState, p: PlayerId, era: u8, units: &[UnitId]) -> Option<String> {
    evaluate_pay_in_state(state, p, era, units)?.err()
}

/// Record the score of Age `era` for `p` and announce it. `how` says how it was earned.
fn score(state: &mut GameState, p: PlayerId, era: u8, how: String, events: &mut Vec<Event>) {
    let Some(card) = card_of(&state.setup, era) else {
        return;
    };
    let turn = state.turn;
    let slot = slot_in(&state.setup, era, card);
    let objective = text_for(state, p, era).unwrap_or_default();
    if let Some(r) = state.player_mut(p).eras.get_mut(&era) {
        r.scored = Some(EraScore { turn, slot });
    }
    events.push(Event::EraObjectiveScored {
        player: p,
        era,
        slot,
        objective,
        vp: card_vp(era) as u8,
        how,
    });
}

/// Resolve a validated Pay order (`rules::actions`): take the price and score the Age, or for
/// a Treatise start paying it.
pub fn pay(state: &mut GameState, p: PlayerId, era: u8, units: &[UnitId], events: &mut Vec<Event>) {
    let Some(Ok(effect)) = evaluate_pay_in_state(state, p, era, units) else {
        return;
    };
    match effect {
        PayEffect::Gold { amount } => {
            state.player_mut(p).gold -= amount as i32;
            score(
                state,
                p,
                era,
                format!("Paid {} Gold", thousands(amount as i32)),
                events,
            );
        }
        PayEffect::FoodTribute { era, amount } => {
            state.player_mut(p).food_tribute = Some(Treatise {
                era,
                price: amount,
                paid: 0,
            });
            events.push(Event::TributeBegun {
                player: p,
                era,
                price: amount,
            });
        }
        PayEffect::Treatise { era, amount } => {
            let player = state.player_mut(p);
            let banked = player.science_stored.max(0) as u32;
            let paid = banked.min(amount);
            player.science_stored -= paid as i32;
            player.treatise = Some(Treatise {
                era,
                price: amount,
                paid,
            });
            events.push(Event::TreatiseBegun {
                player: p,
                era,
                price: amount,
                paid,
            });
            finish_treatise(state, p, events);
        }
        PayEffect::RetireUnits { units, need, level } => {
            for id in &units {
                state.units.remove(id);
            }
            state.aircraft.retain(|a| !units.contains(&a.id));
            score(
                state,
                p,
                era,
                format!(
                    "Retired {need} {} with {level} promotions",
                    if need == 1 { "unit" } else { "units" }
                ),
                events,
            );
        }
        PayEffect::Levy { resources, turns } => {
            let until = state.turn + turns;
            let what = match resources.as_slice() {
                [one] => format!("all its {}", crate::resources::name(*one)),
                _ => "every strategic resource".to_string(),
            };
            state.player_mut(p).levy = Some(Levy { until, resources });
            score(
                state,
                p,
                era,
                format!("Gave up {what} for {turns} turns"),
                events,
            );
        }
        PayEffect::Emigration { plan } => {
            let mut people = 0;
            for (id, lost) in &plan {
                if let Some(c) = state.cities.get_mut(id) {
                    c.population -= lost;
                    c.food_stored = 0;
                    people += lost;
                }
                crate::rules::cities::settle_territory(state, *id, events);
            }
            score(
                state,
                p,
                era,
                format!(
                    "{people} people left {}",
                    if plan.len() == 1 {
                        "its largest city".to_string()
                    } else {
                        format!("its {} largest cities", plan.len())
                    }
                ),
                events,
            );
        }
    }
}

/// Score a Treatise whose price is paid; what was paid beyond the price returns to research.
pub fn finish_treatise(state: &mut GameState, p: PlayerId, events: &mut Vec<Event>) {
    let Some(t) = state.player(p).treatise else {
        return;
    };
    if t.paid < t.price {
        return;
    }
    // One Age per empire per turn: a Treatise filled on a turn the empire already scored an
    // Age waits for the next turn's research (nothing paid is lost).
    if events
        .iter()
        .any(|e| matches!(e, Event::EraObjectiveScored { player, .. } if *player == p))
    {
        return;
    }
    let player = state.player_mut(p);
    player.treatise = None;
    player.science_stored =
        crate::validation::add_stored(player.science_stored, (t.paid - t.price) as i32);
    if state
        .player(p)
        .eras
        .get(&t.era)
        .is_some_and(|r| r.scored.is_none())
    {
        score(
            state,
            p,
            t.era,
            format!("Spent {} Science", thousands(t.price as i32)),
            events,
        );
    }
}

/// Score a Food Tribute whose price is paid (`Player::food_tribute`); Food paid beyond the price
/// is not returned. Like a Treatise, it waits a turn when the empire already scored an Age.
pub fn finish_food_tribute(state: &mut GameState, p: PlayerId, events: &mut Vec<Event>) {
    let Some(t) = state.player(p).food_tribute else {
        return;
    };
    if t.paid < t.price
        || events
            .iter()
            .any(|e| matches!(e, Event::EraObjectiveScored { player, .. } if *player == p))
    {
        return;
    }
    // Score while the Tribute is still set, so the card text keeps the price it was ordered at.
    if state
        .player(p)
        .eras
        .get(&t.era)
        .is_some_and(|r| r.scored.is_none())
    {
        score(
            state,
            p,
            t.era,
            format!("Paid {} Food", thousands(t.price as i32)),
            events,
        );
    }
    state.player_mut(p).food_tribute = None;
}

/// The era an empire is in, 1-based (1 Ancient .. 9 Future): `eras::current_era` + 1. It rises
/// the turn the previous era's last technology lands (`Event::EraEntered`). Only ever rises.
pub fn era_of(state: &GameState, p: PlayerId) -> u8 {
    crate::eras::current_era(&state.player(p).techs) + 1
}

/// Each living team's VP at the start of the turn, so every capture this turn is judged against
/// the same standings.
#[derive(Clone, Debug)]
pub struct CaptureVpSnapshot {
    vp: BTreeMap<TeamId, u32>,
    /// Who held each scoring rival original capital at the start of the turn
    /// (`scoring::capital_holders`), so end-of-turn scoring reports its change of hands.
    pub(crate) capitals: BTreeMap<CityId, (PlayerId, String)>,
}

impl CaptureVpSnapshot {
    pub fn new(state: &GameState) -> Self {
        let vp: BTreeMap<TeamId, u32> = state
            .teams()
            .into_iter()
            .filter(|t| {
                state
                    .team_members(*t)
                    .iter()
                    .any(|p| state.player(*p).alive)
            })
            .map(|t| (t, scoring::team_vp(state, t)))
            .collect();
        Self {
            vp,
            capitals: scoring::capital_holders(state),
        }
    }

    /// Whether a capture by `taker`'s team from `victim`'s team counts for Humble the mighty,
    /// on the turn-start standings (`humbles`).
    fn humbles(&self, victim: TeamId, taker: TeamId) -> bool {
        humbles(&self.vp, victim, taker)
    }
}

/// The Humble the mighty test on each living team's VP (rules 53). A capture from `victim`'s team counts when that team is strictly
/// ahead of `taker`'s team, or when no rival team is ahead of `taker`'s team and `victim`'s team
/// has the highest VP among its rivals (every team tied for that highest counts). So the leader,
/// or teams tied for the lead, can still score the card. The AI values the card with this too.
pub fn humbles(vp: &BTreeMap<TeamId, u32>, victim: TeamId, taker: TeamId) -> bool {
    if victim == taker {
        return false;
    }
    let of = |t: TeamId| vp.get(&t).copied().unwrap_or(0);
    let (theirs, mine) = (of(victim), of(taker));
    if theirs > mine {
        return true;
    }
    let top_rival = vp
        .iter()
        .filter(|(t, _)| **t != taker)
        .map(|(_, v)| *v)
        .max();
    vp.contains_key(&victim) && top_rival.is_some_and(|top| top <= mine && theirs == top)
}

/// A capital or a wonder city: capturing it already pays VP, so a World Age Fight card never
/// counts it.
pub fn prize_city(city: &crate::state::City) -> bool {
    city.original_capital
        || city
            .buildings
            .iter()
            .any(|b| data::is_great_work(*b) || crate::landmarks::is_landmark(*b))
}

/// Whether a city has Walls of any tier.
pub fn walled_city(city: &crate::state::City) -> bool {
    city.wall_tier() > 0
}

/// Whether a city counts as walled when `captor` takes it: it currently has Walls, or `captor`'s
/// team breached its Walls during the ongoing war.
pub fn walled_for_capture(state: &GameState, city: &crate::state::City, captor: PlayerId) -> bool {
    walled_city(city)
        || city
            .walls_breached_by
            .is_some_and(|by| state.team_of(by) == state.team_of(captor))
}

/// The highest era any empire has reached: the newest World Age. Era 1 until one begins. Only
/// reads the records, so an eliminated leader does not hide an Age that has begun.
pub fn revealed_era(state: &GameState) -> u8 {
    state
        .players
        .iter()
        .flat_map(|p| p.eras.keys().copied())
        .max()
        .unwrap_or(1)
}

/// A capture this turn: who took it, from whom, and whether it was a capital or wonder city, and
/// whether it had Walls.
struct Taken {
    taker: PlayerId,
    victim: PlayerId,
    prize: bool,
    walled: bool,
}

/// Credit this turn's fights to the empires that won them.
fn record_fights(state: &mut GameState, events: &[Event], vp: &CaptureVpSnapshot) {
    let mut taken: Vec<Taken> = Vec::new();
    for e in events {
        match e {
            Event::CityCaptured {
                from,
                to,
                city,
                walled,
                ..
            } => {
                let c = state.cities.get(city);
                taken.push(Taken {
                    taker: *to,
                    victim: *from,
                    prize: c.is_some_and(prize_city),
                    walled: *walled,
                });
            }
            Event::CityRazed {
                from,
                by,
                prize,
                walled,
                ordered: false,
                bombed: false,
                ..
            } => taken.push(Taken {
                taker: *by,
                victim: *from,
                prize: *prize,
                walled: *walled,
            }),
            _ => {}
        }
    }
    for t in taken {
        let (taker, victim) = (t.taker, t.victim);
        if taker.is_barbarian() || victim.is_barbarian() || taker == victim {
            continue;
        }
        let humbled = vp.humbles(state.team_of(victim), state.team_of(taker));
        let f = &mut state.player_mut(taker).fight;
        if humbled && !t.prize {
            f.humbled = f.humbled.saturating_add(1);
        }
        if t.walled && !t.prize {
            f.walled = f.walled.saturating_add(1);
        }
    }
}

/// End-of-turn: credit fights, open each Age the turn the first empire enters its era (for every
/// living empire at once), and score any Age whose card is met.
pub fn update(state: &mut GameState, events: &mut Vec<Event>, vp: &CaptureVpSnapshot) {
    let this_turn = events.clone();
    record_fights(state, &this_turn, vp);
    let turn = state.turn;
    let ids: Vec<PlayerId> = state
        .players
        .iter()
        .filter(|p| p.alive)
        .map(|p| p.id)
        .collect();
    let newest = ids.iter().map(|p| era_of(state, *p)).max().unwrap_or(1);
    let opened_before = revealed_era(state);
    for era in opened_before + 1..=newest {
        if let Some(first) = state.era_firsts.get(&(era - 1)) {
            events.push(Event::AgeBegan { era, first: *first });
        }
    }
    for p in ids {
        let reached = newest.max(revealed_era(state));
        for era in 2..=reached {
            if !state.player(p).eras.contains_key(&era) {
                let base = state.player(p).fight;
                state.player_mut(p).eras.insert(
                    era,
                    EraRecord {
                        entered: turn,
                        base,
                        scored: None,
                    },
                );
            }
        }
        // R2: at most one era scores per empire per turn, including an earlier claim action.
        if events
            .iter()
            .any(|e| matches!(e, Event::EraObjectiveScored { player, .. } if *player == p))
        {
            continue;
        }
        for era in 2..=reached {
            if state.player(p).eras[&era].scored.is_some() {
                continue;
            }
            // Only the Fight cards score on their own: the capture is the deliberate act. Every
            // other card is paid by `Action::PayAgeCard`.
            let Some((card, Price::Captures { cities })) = price_now(state, era) else {
                continue;
            };
            if captures(state, p, era, card) >= u32::from(cities) {
                let how = match (card, cities) {
                    (Objective::Breach, 1) => "Captured a city through the Walls".to_string(),
                    (Objective::Breach, n) => format!("Captured {n} cities through the Walls"),
                    (_, 1) => "Captured a city from a leading rival".to_string(),
                    (_, n) => format!("Captured {n} cities from leading rivals"),
                };
                score(state, p, era, how, events);
                break;
            }
        }
    }
}

/// Lift every Levy whose last turn this is. Runs before the turn's supply count
/// (`resources::update_supply`), so supply and the units' records return together and the
/// units fight unsupplied for exactly `LEVY_TURNS` turns.
pub fn lift_levies(state: &mut GameState, events: &mut Vec<Event>) {
    let turn = state.turn;
    let ended: Vec<PlayerId> = state
        .players
        .iter()
        .filter(|p| p.levy.as_ref().is_some_and(|l| turn >= l.until))
        .map(|p| p.id)
        .collect();
    for p in ended {
        state.player_mut(p).levy = None;
        events.push(Event::LevyEnded { player: p });
    }
}

#[cfg(test)]
#[path = "objectives_tests.rs"]
mod tests;
