//! Your cities and your army as lists: one row per city or unit, what needs you first. Mirrors
//! `app/src/mobile/pages/empireLists.ts` (`doingOf`, `cityList` and `armyList` under "Needs you"), with
//! `mobile/trays/cityCards.ts::cityNow`'s status words, `cityProgress.ts::projectRate`,
//! `armyStatus.ts::unitStatus` and `empires.ts::placeName`. Aircraft are not listed yet.

use crate::city::{bearing, planned_yields, yield_lines};
use crate::pickers::{item_name, unit_name};
use crate::plan::{
    Decision, Plan, is_unannexed_outpost, pending_disposition, pending_unit_order,
    province_will_schedule_build,
};
use crate::purchase::city_automated;
use legatum_core::data::{FOOD_PER_POP, building_family, is_aircraft};
use legatum_core::economy::CityYields;
use legatum_core::orders::Action;
use legatum_core::view::{CityDetail, CityView, PlayerView, UnitView};
use legatum_core::{
    BuildingKind, CityId, Faction, Hex, IndustryProject, Order, ProductionItem, StandingOrder,
    UnitId, UnitKind,
};
use serde::Serialize;

/// A city of yours in the list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CityRow {
    pub id: CityId,
    pub name: String,
    pub capital: bool,
    /// What it is doing: "Granary", "Granary · No output", "Idle", "Automated".
    pub doing: String,
    /// The build it names, for its picture; None when it makes nothing.
    pub item: Option<ProductionItem>,
    /// Turns until the build is done, when it has a count.
    pub turns: Option<i32>,
    /// It needs you: idle, stalled, with no output, or waiting on something only you can fix.
    pub bad: bool,
    /// Production per turn, as the city's page counts it.
    pub production: i32,
    /// Its build is a decision left this turn (the turn button's "Choose production").
    pub waits: bool,
}

/// A land or sea unit of yours in the list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ArmyRow {
    pub id: UnitId,
    /// For its picture: a veteran's own name says nothing of its kind.
    pub kind: UnitKind,
    pub name: String,
    /// A veteran's own name.
    pub named: Option<String>,
    pub hp: i32,
    /// "Idle", "Fortified", "Order queued".
    pub status: &'static str,
    /// "In Bern", "2 tiles NE of Bern"; None far from any city.
    pub place: Option<String>,
    pub pos: Hex,
    /// It is a decision left this turn (the turn button's "2 units need orders").
    pub waits: bool,
}

fn turns_words(n: i32) -> String {
    format!("{n} turn{}", if n == 1 { "" } else { "s" })
}

/// TS `tombOnAfterOrders`: whether Egypt's Royal Tomb work stops every city at this turn's end.
pub fn tomb_on(view: &PlayerView, orders: &[Order]) -> bool {
    orders
        .iter()
        .rev()
        .find_map(|o| match o {
            Order::Action {
                action: Action::Tomb { build },
            } => Some(*build),
            _ => None,
        })
        .unwrap_or_else(|| tomb_working(view))
}

fn tomb_working(view: &PlayerView) -> bool {
    view.actions.tomb.as_ref().is_some_and(|t| t.working)
}

/// TS `projectRate` in `rateParts`'s words: "+3 Gold a turn", "Grows in 4 turns".
fn project_rate(
    project: IndustryProject,
    yields: &CityYields,
    population: i32,
    d: &CityDetail,
) -> String {
    let (kind, made): (&str, fn(&legatum_core::Yields) -> i32) = match project {
        IndustryProject::Grow => {
            let gain = yields.total.food - FOOD_PER_POP * population;
            if gain <= 0 {
                return "No surplus Food".into();
            }
            let left = d.growth_threshold - d.food_stored;
            return format!(
                "Grows in {}",
                turns_words(((left + gain - 1) / gain).max(1))
            );
        }
        IndustryProject::Gold => ("Gold", |y| y.gold),
        IndustryProject::Science => ("Science", |y| y.science),
        IndustryProject::Food => ("Food", |y| y.food),
    };
    // The core's own breakdown line; it leaves out a line that makes nothing.
    let label = format!("{kind} project (");
    let made = yields
        .sources
        .iter()
        .find(|s| s.label.starts_with(&label))
        .map_or(0, |s| made(&s.yields));
    format!("+{made} {kind} a turn")
}

fn is_walls_work(item: ProductionItem) -> bool {
    matches!(item, ProductionItem::Building { building }
        if building == BuildingKind::UpgradeWalls || building_family(building) == BuildingKind::Walls)
}

/// TS `shortWhy`: why a build cannot be chosen, in two to four words, from the core's sentence.
fn short_why(reason: &str) -> String {
    let lower = reason.to_lowercase();
    let plain = reason.strip_suffix('.').unwrap_or(reason);
    let words = |s: &str| s.split_whitespace().count();
    let population = reason.split("population ").skip(1).find_map(|rest| {
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        (!digits.is_empty()).then_some(digits)
    });
    if let Some(n) = population {
        return format!("Needs {n} population");
    }
    for (part, short) in [
        ("hangar is full", "Hangar full"),
        ("no room for the new unit", "No room nearby"),
        ("maximum fortification", "Walls at full strength"),
        ("already stands in", "Already built"),
        ("under attack", "Under attack"),
        ("resist", "City resisting"),
        ("already being built", "Already being built"),
        ("coast", "Needs a coast"),
    ] {
        if lower.contains(part) {
            return short.into();
        }
    }
    if lower.starts_with("already built") {
        return "Already built".into();
    }
    if let Some(need) = plain.strip_prefix("Requires ").filter(|n| words(n) <= 3) {
        return format!("Needs {need}");
    }
    let first = plain
        .strip_prefix("Build ")
        .and_then(|r| r.strip_suffix(" first"))
        .map(|r| r.strip_suffix(" here").unwrap_or(r));
    if let Some(first) = first.filter(|n| words(n) <= 2) {
        return format!("Needs {first}");
    }
    if words(plain) <= 4 {
        plain.into()
    } else {
        "Not available here".into()
    }
}

/// TS `waitReason`: why the head of the queue has not started. None when it starts as the turn ends.
fn wait_reason(d: &CityDetail, item: ProductionItem) -> Option<String> {
    let option = d.options.iter().find(|o| o.item == item);
    if let Some(o) = option.filter(|o| o.resource_blocker.is_some()) {
        return Some(o.supply_need.map_or_else(
            || "short of supply".into(),
            |r| format!("needs {}", legatum_core::resources::name(r)),
        ));
    }
    if d.walls_blocked && is_walls_work(item) {
        return Some("under attack".into());
    }
    if let Some(u) = d.unavailable.iter().find(|u| u.item == item) {
        let why = short_why(&u.reason);
        let mut chars = why.chars();
        return chars
            .next()
            .map(|c| c.to_lowercase().chain(chars).collect());
    }
    match (option, item) {
        (None, _) => Some("can't be built here".into()),
        (Some(o), ProductionItem::Unit { unit }) if o.no_room => Some(
            if is_aircraft(unit) {
                "hangar full"
            } else {
                "needs room nearby"
            }
            .into(),
        ),
        _ => None,
    }
}

struct Doing {
    item: Option<ProductionItem>,
    text: String,
    turns: Option<i32>,
    bad: bool,
}

/// TS `doingOf` over `cityNow`: what the city is doing, and whether it needs you.
fn doing(
    view: &PlayerView,
    city: &CityView,
    d: &CityDetail,
    plan: &Plan,
    faction: Faction,
) -> Doing {
    let simple = |text: &str, bad| Doing {
        item: None,
        text: text.into(),
        turns: None,
        bad,
    };
    let disp_choice = |c: legatum_core::CityDispositionChoice| match c {
        legatum_core::CityDispositionChoice::Annex => "Annex",
        legatum_core::CityDispositionChoice::Occupy => "Occupy",
        legatum_core::CityDispositionChoice::Raze => "Raze",
    };
    if d.disposition == legatum_core::CityDisposition::Pending {
        return match pending_disposition(&plan.orders, city.id) {
            Some(choice) => simple(disp_choice(choice), false),
            None => simple("Choose disposition", true),
        };
    }
    if d.disposition == legatum_core::CityDisposition::Occupied {
        return match pending_disposition(&plan.orders, city.id) {
            Some(choice) => simple(disp_choice(choice), false),
            None if city.occupied_from.is_some() => simple("Occupied", false),
            None => simple("Outpost", false),
        };
    }
    let queue = plan.production_queue(view, city.id);
    let Some(item) = queue.first().copied() else {
        return if tomb_on(view, &plan.orders) {
            simple("Royal Tomb", false)
        } else if province_will_schedule_build(view, city, &plan.orders) {
            simple(if d.colony { "Colony" } else { "Province" }, false)
        } else if city_automated(view, &plan.orders, city.id) {
            simple("Automated", false)
        } else {
            simple("Idle", true)
        };
    };
    let name = item_name(&item, Some(faction));
    let with = |status: &str, bad| Doing {
        item: Some(item),
        text: format!("{name} · {status}"),
        turns: None,
        bad,
    };
    let edited = plan.production_edited(city.id);
    let changed = edited && d.producing != Some(item);
    if tomb_working(view) {
        return with("Waits for the Royal Tomb", false);
    }
    let waiting = !edited && d.producing.is_none();
    if !waiting
        && d.walls_blocked
        && (is_walls_work(item)
            || item
                == (ProductionItem::Building {
                    building: BuildingKind::WallsOfConstantinople,
                }))
    {
        return with("Under attack", true);
    }
    if waiting {
        return match wait_reason(d, item) {
            Some(why) => with(&why, true),
            None => with("starts at turn end", false),
        };
    }
    if let ProductionItem::Project { project } = item {
        let yields = planned_yields(city, edited, Some(item)).unwrap_or(&d.yields);
        return with(&project_rate(project, yields, city.population, d), false);
    }
    if !changed && d.production_stall.is_some() {
        return with("Stalled", true);
    }
    let turns = if changed {
        d.options.iter().find(|o| o.item == item).map(|o| o.turns)
    } else {
        d.turns_to_complete
    };
    match turns.filter(|n| *n > 0) {
        Some(n) => Doing {
            item: Some(item),
            text: name,
            turns: Some(n),
            bad: false,
        },
        None => with("No output", true),
    }
}

/// A name as the web's `localeCompare` ranks it: no case, and an accented letter with its plain one ("Königsberg"
/// before "Kyoto"). The letters are the ones the game's names use, and their neighbours.
fn by_name(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .map(|c| match c {
            'à'..='å' | 'ā' => 'a',
            'ç' => 'c',
            'è'..='ë' | 'ē' => 'e',
            'ì'..='ï' | 'ī' => 'i',
            'ñ' => 'n',
            'ò'..='ö' | 'ō' => 'o',
            'ù'..='ü' | 'ū' => 'u',
            c => c,
        })
        .collect()
}

/// Every city of yours: those that need you first, then the soonest done, then by name.
pub fn city_list(view: &PlayerView, plan: &Plan, decisions: &[Decision]) -> Vec<CityRow> {
    let faction = view.faction_of(view.me);
    let mut rows: Vec<CityRow> = view
        .cities
        .iter()
        .filter(|c| c.owner == view.me)
        .filter_map(|c| {
            let d = c.detail.as_deref()?;
            let head = plan.production_queue(view, c.id).first().copied();
            let yields = planned_yields(c, plan.production_edited(c.id), head)?;
            let now = doing(view, c, d, plan, faction);
            Some(CityRow {
                id: c.id,
                name: c.name.clone(),
                capital: c.is_capital,
                doing: now.text,
                item: now.item,
                turns: now.turns,
                bad: now.bad,
                production: if is_unannexed_outpost(d) {
                    0
                } else {
                    yield_lines(view, c, yields, head)
                        .iter()
                        .find(|y| y.key == "production")
                        .map_or(0, |y| y.value)
                },
                // `pending_decisions` already excludes idle production during Royal Tomb while
                // keeping unanswered conquest dispositions (e.g. Pending Smyrna).
                waits: decisions
                    .iter()
                    .any(|x| matches!(x, Decision::City { id, .. } if *id == c.id)),
            })
        })
        .collect();
    rows.sort_by_cached_key(|r| (!r.bad, r.turns.unwrap_or(i32::MAX), by_name(&r.name)));
    rows
}

/// TS `unitStatus`.
fn unit_status(u: &UnitView, orders: &[Order]) -> &'static str {
    match pending_unit_order(orders, u.id) {
        Some(Order::UpgradeUnit { .. }) => return "Upgrade queued",
        Some(_) => return "Order queued",
        None => {}
    }
    match u.standing_order {
        _ if u.occupation_lock.is_some() => "Locked",
        Some(StandingOrder::Heal) => "Healing",
        Some(StandingOrder::AutoFire) => "Auto-fire",
        Some(StandingOrder::Sleep) => "Fortified",
        _ if u.fortify > 0 => "Fortified",
        _ if u.automation.is_some() => "Automated",
        _ if u.goto.is_some() => "Moving",
        _ => "Idle",
    }
}

/// TS `placeName` as the army list says it: "In Bern", "2 tiles NE of Bern", or None beyond 6 tiles of any city.
fn place(view: &PlayerView, at: Hex) -> Option<String> {
    let city = view
        .cities
        .iter()
        .filter(|c| c.pos.distance(at) <= 6)
        .min_by_key(|c| c.pos.distance(at))?;
    Some(match city.pos.distance(at) {
        0 => format!("In {}", city.name),
        n => format!(
            "{n} tile{} {} of {}",
            if n == 1 { "" } else { "s" },
            bearing(city.pos, at),
            city.name
        ),
    })
}

/// Every land and sea unit of yours: the idle ones first, then by name.
pub fn army_list(view: &PlayerView, orders: &[Order], decisions: &[Decision]) -> Vec<ArmyRow> {
    let mut rows: Vec<ArmyRow> = view
        .units
        .iter()
        .filter(|u| u.owner == view.me)
        .map(|u| ArmyRow {
            id: u.id,
            kind: u.kind,
            name: unit_name(view, u.owner, u.kind).into(),
            named: u.name.clone(),
            hp: u.hp,
            status: unit_status(u, orders),
            place: place(view, u.pos),
            pos: u.pos,
            waits: decisions
                .iter()
                .any(|d| matches!(d, Decision::Unit { id, .. } if *id == u.id)),
        })
        .collect();
    rows.sort_by_cached_key(|r| (r.status != "Idle", by_name(&r.name), r.id));
    rows
}

#[cfg(test)]
mod tests {
    use super::{by_name, short_why};

    #[test]
    fn an_accented_name_sorts_with_its_plain_letters() {
        assert!(by_name("Königsberg") < by_name("Kyoto"));
        assert!(by_name("Zürich") < by_name("Zutphen"));
    }

    #[test]
    fn a_long_reason_becomes_a_few_words() {
        for (reason, short) in [
            ("Needs population 2 (now 1).", "Needs 2 population"),
            ("Requires Granary.", "Needs Granary"),
            ("Build Walls first.", "Needs Walls"),
            ("Build Library here first", "Needs Library"),
            (
                "The Yam Relay Station already stands in Sarai",
                "Already built",
            ),
            ("Only a city on the coast can build this.", "Needs a coast"),
            ("City under attack.", "Under attack"),
            ("Some very long reason nobody mapped.", "Not available here"),
        ] {
            assert_eq!(short_why(reason), short);
        }
    }
}
