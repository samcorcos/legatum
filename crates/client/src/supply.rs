//! The stockpile chips and the tip behind each (TS `app/src/ui/SupplyChips.tsx`): what is free, what builds in progress
//! have set aside, what comes in each turn and from where, and how to start earning a material that brings in
//! nothing. The numbers, the source lines and the hint come from the core (`StockpileView`). Also the words the
//! client uses for deposits and who holds them.

use legatum_core::improvements;
use legatum_core::industry::SupplyKind;
use legatum_core::kind_set::KindSet;
use legatum_core::orders::{Order, OrderError};
use legatum_core::resources::{self, Resource};
use legatum_core::stockpile::{self, PlannedRow, StockpileView};
use legatum_core::types::{Breakdown, ProductionItem};
use legatum_core::view::PlayerView;
use legatum_core::{BuildingKind, Faction, Hex, TechId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::city::bearing;
use crate::pickers::item_name;
use crate::report::{with_article, with_the};
use crate::stock::PlannedStock;

/// TS `forgesName`: the viewer's word for Forges ("Forges", "Smithies").
pub fn forges_name(faction: Option<Faction>) -> String {
    let name = item_name(
        &ProductionItem::Building {
            building: BuildingKind::Forge,
        },
        faction,
    );
    match name.strip_suffix('y') {
        Some(stem) => format!("{stem}ies"),
        None => format!("{name}s"),
    }
}

/// TS `resourceUsers`: who needs a resource ("your gunpowder units and Banks"), in the viewer's building names.
pub fn resource_users(r: Resource, faction: Option<Faction>) -> Option<String> {
    let users = match r {
        Resource::Iron => "your Classical and Medieval units, Forges and Universities",
        Resource::Niter => "your gunpowder units and Banks",
        Resource::Coal => "your Industrial units and Factories",
        Resource::Oil => {
            "your Machine Age, World War and Modern units, aircraft, Stock Exchanges and Research Labs"
        }
        Resource::Silicon => "your Future units",
        _ => return None,
    };
    Some(users.replacen("Forges", &forges_name(faction), 1))
}

/// TS `aWorks`: "a Mine", "an Oil Well", "Fishing Boats".
pub fn a_works(r: Resource) -> String {
    let name = improvements::name(improvements::kind_for(r), false);
    if name.ends_with('s') {
        name.into()
    } else {
        with_article(name)
    }
}

fn germany(faction: Option<Faction>) -> i32 {
    if faction == Some(Faction::Germany) {
        2
    } else {
        1
    }
}

pub fn supply_per_deposit(faction: Option<Faction>) -> i32 {
    resources::SUPPLY_PER_DEPOSIT * germany(faction)
}

pub fn supply_per_mine(faction: Option<Faction>) -> i32 {
    resources::SUPPLY_PER_MINE * germany(faction)
}

/// TS `placeName`: "Bern", "1 tile NE of Bern", or None beyond 6 tiles of every city the viewer knows.
pub fn place_name(view: &PlayerView, hex: Hex) -> Option<String> {
    let mut best: Option<(&str, Hex, i32)> = None;
    for c in &view.cities {
        let tiles = c.pos.distance(hex);
        if tiles <= 6 && best.is_none_or(|b| tiles < b.2) {
            best = Some((&c.name, c.pos, tiles));
        }
    }
    let (name, pos, tiles) = best?;
    Some(if tiles == 0 {
        name.into()
    } else {
        format!(
            "{tiles} tile{} {} of {name}",
            if tiles == 1 { "" } else { "s" },
            bearing(pos, hex)
        )
    })
}

/// TS `listEmpires`.
fn list_empires(names: &[String]) -> String {
    let named: Vec<String> = names.iter().map(|n| with_the(n)).collect();
    match named.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

/// TS `empireHolds`: "Switzerland holds", "The Mongols hold".
pub fn empire_holds(names: &[String]) -> String {
    let list = list_empires(names);
    let plural = names.len() > 1 || names.first().is_some_and(|n| with_the(n) != *n);
    format!(
        "{} {}",
        crate::report::cap(&list),
        if plural { "hold" } else { "holds" }
    )
}

/// One stockpile as its chip shows it: what is free, with "+N" beside it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StockpileChip {
    pub kind: SupplyKind,
    pub name: &'static str,
    /// Held, less what builds in progress have set aside.
    pub free: i32,
    /// The change at the end of this turn.
    pub income: i32,
}

/// The tip behind a chip, titled with the chip's name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StockpileTip {
    pub chip: StockpileChip,
    /// "You have" 24. With builds in progress, "Set aside for builds" -10 and "Free to spend" 14 too: the last
    /// figure is always the chip's own.
    pub held: Vec<(&'static str, i32)>,
    /// "+3 a turn"
    pub income: Option<String>,
    /// What the income is made of, a line each.
    pub sources: Vec<(String, i32)>,
    /// When nothing comes in: how to start earning it.
    pub hint: Option<String>,
}

/// The stockpiles that get a chip, once you have a city: every revealed raw resource, and each good you hold, make
/// or have the works for.
fn chip_stockpiles(view: &PlayerView) -> Vec<&StockpileView> {
    if !view.cities.iter().any(|c| c.owner == view.me) {
        return Vec::new();
    }
    let works = |kind| {
        view.industry.as_ref().is_some_and(|iv| {
            let cities = match kind {
                SupplyKind::Steel => &iv.forge_cities,
                SupplyKind::Munitions => &iv.munitions_cities,
                SupplyKind::Machines => &iv.factory_cities,
                SupplyKind::Microchips => &iv.chip_fab_cities,
                _ => return false,
            };
            !cities.is_empty()
        })
    };
    view.stockpiles
        .iter()
        .filter(|s| {
            s.revealed
                && (s.kind.as_resource().is_some()
                    || s.held > 0
                    || !s.income.parts.is_empty()
                    || works(s.kind))
        })
        .collect()
}

/// What the web asks once queued orders change what the works can use (TS `app/src/reserves.ts::withWorksIncome`).
#[derive(Clone, Debug, Deserialize)]
pub struct StockIncomeAsk {
    known: KindSet<TechId>,
    faction: Faction,
    rows: Vec<PlannedRow>,
    /// How many runs of each good the standing works could make.
    standing: BTreeMap<SupplyKind, i32>,
}

/// Each material's income this turn, from the engine's own works.
pub fn stock_income(ask: StockIncomeAsk) -> BTreeMap<SupplyKind, Breakdown> {
    stockpile::planned_income(&ask.known, ask.faction, ask.rows, &ask.standing)
}

/// Every chip with its tip, after the orders queued this turn. `errors` are the engine's refusals, which spend nothing.
pub fn stockpile_tips(
    view: &PlayerView,
    orders: &[Order],
    errors: &[OrderError],
) -> Vec<StockpileTip> {
    let (stock, _) = PlannedStock::after(view, orders, errors);
    chip_stockpiles(view)
        .into_iter()
        .map(|s| {
            let aside = stock.set_aside(s.kind, None);
            let income = s.income.total;
            let free = stock.free(s.kind, None).max(0);
            let mut held = vec![("You have", stock.held(s.kind))];
            let owed = stock.peace_reserve(s.kind, None);
            if aside > 0 {
                held.push(("Set aside for builds", -aside));
            }
            if owed > 0 {
                held.push(("Kept for Peace terms", -owed));
            }
            if held.len() > 1 {
                held.push(("Free to spend", free));
            }
            StockpileTip {
                chip: StockpileChip {
                    kind: s.kind,
                    name: s.kind.name(),
                    free,
                    income,
                },
                held,
                income: (!s.income.parts.is_empty()).then(|| format!("{} a turn", signed(income))),
                sources: s.income.parts.clone(),
                hint: (income <= 0).then(|| s.hint.clone()),
            }
        })
        .collect()
}

/// "+3", "\u{2212}2", "+0".
pub fn signed(n: i32) -> String {
    if n < 0 {
        format!("\u{2212}{}", -n)
    } else {
        format!("+{n}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{city, game_with, hex, stock, view_of};
    use legatum_core::diplomacy::RelationState;
    use legatum_core::{GameState, PlayerId, TechId, UnitKind};

    fn iron(view: &PlayerView, orders: &[Order], errors: &[OrderError]) -> StockpileTip {
        let tips = stockpile_tips(view, orders, errors);
        tips.into_iter()
            .find(|t| t.chip.kind == SupplyKind::Iron)
            .expect("an Iron chip")
    }

    fn game() -> GameState {
        let mut s = game_with(
            &[0, 1],
            &[Faction::Switzerland, Faction::Rome],
            RelationState::Peace,
        );
        let techs = [TechId::Mathematics, TechId::IronWorking];
        s.player_mut(PlayerId(0)).techs.extend(techs);
        s
    }

    #[test]
    fn a_tip_says_what_is_held_set_aside_and_earned() {
        let mut s = game();
        assert!(
            stockpile_tips(&view_of(s.clone(), 0), &[], &[]).is_empty(),
            "no chips before the first city"
        );
        let home = city(&mut s, 0, hex(2, 2));
        let tip = iron(&view_of(s.clone(), 0), &[], &[]);
        assert_eq!((tip.chip.free, tip.chip.income), (0, 0));
        assert_eq!(tip.held, [("You have", 0)]);
        assert_eq!((&tip.income, tip.sources.len()), (&None, 0));
        let hint = "Bring an Iron deposit inside your borders.";
        assert_eq!(tip.hint.as_deref(), Some(hint));

        stock(&mut s, 0, &[(SupplyKind::Iron, 24)]);
        let mine = s.map.get_mut(hex(3, 2)).unwrap();
        mine.resource = Some(Resource::Iron);
        mine.improved = true;
        let view = view_of(s, 0);
        let tip = iron(&view, &[], &[]);
        assert_eq!((tip.chip.free, tip.chip.income), (24, 3));
        assert_eq!(tip.held, [("You have", 24)]);
        assert_eq!(tip.income.as_deref(), Some("+3 a turn"));
        assert_eq!(tip.sources.iter().map(|s| s.1).sum::<i32>(), 3);
        assert_eq!(tip.hint, None);

        // A build queued this turn sets its Iron aside at once, unless the engine refused the order.
        let build = [Order::SetProduction {
            city: home,
            item: ProductionItem::Unit {
                unit: UnitKind::Phalangite,
            },
        }];
        let tip = iron(&view, &build, &[]);
        assert_eq!(tip.chip.free, 14);
        assert_eq!(
            tip.held,
            [
                ("You have", 24),
                ("Set aside for builds", -10),
                ("Free to spend", 14)
            ]
        );
        let refused = OrderError {
            index: 0,
            message: String::new(),
        };
        assert_eq!(iron(&view, &build, &[refused]).chip.free, 24);

        // What a Peace takes from stock this turn can't be spent either.
        let mut owing = view.clone();
        let row = owing.stockpiles.iter_mut();
        let row = row.into_iter().find(|r| r.kind == SupplyKind::Iron);
        row.unwrap().peace_reserve = 5;
        assert_eq!(
            iron(&owing, &[], &[]).held,
            [
                ("You have", 24),
                ("Kept for Peace terms", -5),
                ("Free to spend", 19)
            ]
        );
        let tip = iron(&owing, &build, &[]);
        assert_eq!((tip.chip.free, tip.held.len()), (9, 4));
        let (stock, _) = PlannedStock::after(&owing, &build, &[]);
        assert_eq!(stock.affordable(SupplyKind::Iron), 0, "one build is all");
    }

    /// Only revealed materials get a chip, and goods only once you hold, make or can make them.
    #[test]
    fn chips_are_the_revealed_materials_and_the_goods_you_have() {
        let mut s = game();
        city(&mut s, 0, hex(2, 2));
        s.setup.industry = true;
        legatum_core::industry::rules(&mut s.setup.rule_experiments);
        // The fixture was dealt a Standard start, which knows Industry's own technologies.
        let techs = &mut s.player_mut(PlayerId(0)).techs;
        techs.remove(&TechId::Semiconductors);
        let kinds = |s: &GameState| -> Vec<SupplyKind> {
            let tips = stockpile_tips(&view_of(s.clone(), 0), &[], &[]);
            tips.iter().map(|t| t.chip.kind).collect()
        };
        assert_eq!(kinds(&s), [SupplyKind::Iron]);
        stock(&mut s, 0, &[(SupplyKind::Steel, 5)]);
        assert_eq!(kinds(&s), [SupplyKind::Iron, SupplyKind::Steel]);
    }
}
