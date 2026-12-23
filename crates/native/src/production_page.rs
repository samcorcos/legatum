//! The Production page (`plans/native-client.md`, Phase 2b): the web phone's city tray, build detail and queue
//! (`app/src/mobile/trays/cityCards.ts`, `BuildDetail.tsx`, `useCityOrders.ts`). What the city makes now, the queue
//! after it, every build by kind, and one build's details, where Build and + Queue are. Opening a build changes nothing.
//!
//! Prices, turns, upkeep and what stops a build are the view's; the core checks every order. Swift draws the page
//! (`NativeProduction.swift`). A child module of the session, like `research_page.rs`.

use super::{ClientSession, Picker, head_turns};
use crate::art::{RowArt, large, production_art};
use legatum_client::city::{bearing, planned_yields};
use legatum_client::pickers::{PickerRow, item_name, production_rows, site_of};
use legatum_client::plan::{Plan, effective_production};
use legatum_client::purchase::city_automated;
use legatum_core::data::{
    MAX_WALL_UPGRADES, available_to_faction, building_family, has_unlimited_air_range,
    is_great_work_item, unit_class, unit_stats, unit_stats_for,
};
use legatum_core::economy::CityYields;
use legatum_core::forecast::ProductionStall;
use legatum_core::types::UnitClass;
use legatum_core::view::{CityDetail, CityView, PlayerView, ProductionOption};
use legatum_core::{
    BuildingKind, CityId, Faction, IndustryProject, ProductionItem, UnitKind, Yields,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::LazyLock;

/// The most a queue holds (`Order::SetProductionQueue`).
const QUEUE_MAX: usize = 50;

#[derive(Deserialize)]
#[serde(tag = "m", rename_all = "snake_case")]
// Each name is a request's `m`.
#[allow(clippy::enum_variant_names)]
enum ProductionRequest {
    /// Show one build's details, on the tile `item` names if it takes one.
    OpenBuild { item: ProductionItem },
    /// Back to every build.
    CloseBuild,
    /// Put it at the end of the queue, after a building it needs first.
    QueueBuild { item: ProductionItem },
    /// Move the queued build at `index` up one place.
    RaiseBuild { index: usize },
    /// Take the build at `index` out; 0 stops the one being made.
    RemoveBuild { index: usize },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BuildState {
    /// The city is making it.
    Active,
    Ready,
    /// Short of supply, or Walls under attack: it can wait in the queue, not start.
    Waiting,
    /// Something is missing first; the row says what.
    Later,
}

/// What a row of the page draws beside its name, its cost and its reason (`PickerRow`).
#[derive(Clone, Debug, Serialize)]
pub struct BuildCard {
    #[serde(flatten)]
    pub art: RowArt,
    pub state: BuildState,
    /// "3 turns", "+3 Gold a turn".
    pub when: Option<String>,
    /// How many copies the queue holds, the one being made included.
    pub queued: usize,
}

#[derive(Debug, Serialize)]
pub struct BuildGroup {
    pub title: &'static str,
    /// Places in `ProductionPage::rows`.
    pub rows: Vec<usize>,
}

/// The build in hand, or the first of the queue while it waits.
#[derive(Debug, Serialize)]
pub struct BuildNow {
    pub item: ProductionItem,
    pub name: String,
    pub art: RowArt,
    /// "Building now", "Waiting".
    pub head: &'static str,
    /// "3 turns · done turn 12", "Needs Iron".
    pub line: String,
    /// Progress, in the yield `art.price` names.
    pub stored: i32,
}

/// What the page says while nothing is queued.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Idle {
    pub head: &'static str,
    pub line: &'static str,
}

#[derive(Debug, Serialize)]
pub struct QueuedBuild {
    /// Its place in the whole queue: the build in hand is 0.
    pub index: usize,
    pub name: String,
    /// "Done turn 24", "Needs Iron".
    pub note: String,
}

/// One figure of a build's details: "20 strength", "−1 Gold a turn".
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Fact {
    /// An icon's file name.
    pub icon: &'static str,
    pub value: String,
    pub word: String,
    /// It takes something from you.
    pub bad: bool,
}

#[derive(Debug, Serialize)]
pub struct BuildDetail {
    pub item: ProductionItem,
    /// Its place in `ProductionPage::rows`, which has its cost, its reason and its tiles.
    pub row: usize,
    pub art: RowArt,
    /// "Melee line", "World wonder · one in the world".
    pub class_line: String,
    pub facts: Vec<Fact>,
    /// What it does, in one line.
    pub effect: Option<String>,
    /// Progress kept from before, upkeep in words, what goes ahead of it in the queue.
    pub notes: Vec<String>,
    /// The word on the button that makes it now: "Build", or "Build now" over a build in hand. None when it can't start.
    pub build: Option<&'static str>,
    pub can_queue: bool,
}

#[derive(Debug, Serialize)]
pub struct ProductionPage {
    pub city: CityId,
    pub name: String,
    /// "6 Production a turn".
    pub rate: String,
    pub rows: Vec<PickerRow<ProductionItem>>,
    /// One a row, in the rows' order.
    pub cards: Vec<BuildCard>,
    /// The row the city builds now (the plan's head), if it is listed.
    pub current: Option<usize>,
    pub groups: Vec<BuildGroup>,
    pub now: Option<BuildNow>,
    pub idle: Option<Idle>,
    /// What follows it, in order.
    pub queue: Vec<QueuedBuild>,
    /// The build whose details are open.
    pub open: Option<BuildDetail>,
}

/// What a build does, in the web's words, written by `app/src/nativeBuilds.test.ts`.
#[derive(Deserialize)]
struct Lines {
    every: HashMap<String, String>,
    /// The ones a people reads differently.
    own: HashMap<Faction, HashMap<String, String>>,
}

fn effect(item: &ProductionItem, faction: Faction) -> Option<String> {
    static LINES: LazyLock<Lines> = LazyLock::new(|| {
        serde_json::from_str(include_str!("build_lines.json")).expect("build_lines.json")
    });
    let key = match item {
        ProductionItem::Unit { unit } => format!("Unit:{unit:?}"),
        ProductionItem::Building { building } | ProductionItem::Wonder { building, .. } => {
            format!("Building:{building:?}")
        }
        ProductionItem::Improvement { improvement, .. } => format!("Improvement:{improvement:?}"),
        ProductionItem::Project { project } => format!("Project:{project:?}"),
    };
    let own = LINES.own.get(&faction).and_then(|own| own.get(&key));
    own.or_else(|| LINES.every.get(&key)).cloned()
}

fn turns_text(n: i32) -> String {
    match n {
        1 => "1 turn".into(),
        n => format!("{n} turns"),
    }
}

const UPGRADE_WALLS: ProductionItem = ProductionItem::Building {
    building: BuildingKind::UpgradeWalls,
};

fn is_walls(item: &ProductionItem) -> bool {
    match *item {
        UPGRADE_WALLS => true,
        ProductionItem::Building { building } | ProductionItem::Wonder { building, .. } => {
            building == BuildingKind::WallsOfConstantinople
                || building_family(building) == BuildingKind::Walls
        }
        _ => false,
    }
}

/// `projectRate`: what a project makes at today's yields; None for anything else.
fn project_rate(
    item: &ProductionItem,
    yields: &CityYields,
    city: &CityView,
    d: &CityDetail,
) -> Option<String> {
    let ProductionItem::Project { project } = *item else {
        return None;
    };
    let (name, pick): (_, fn(&Yields) -> i32) = match project {
        IndustryProject::Grow => {
            let gain = yields.total.food - legatum_core::data::FOOD_PER_POP * city.population;
            if gain <= 0 {
                return Some("No surplus Food".into());
            }
            let turns = (d.growth_threshold - d.food_stored + gain - 1) / gain;
            return Some(format!("Grows in {}", turns_text(turns.max(1))));
        }
        IndustryProject::Gold => ("Gold", |y| y.gold),
        IndustryProject::Science => ("Science", |y| y.science),
        IndustryProject::Food => ("Food", |y| y.food),
    };
    let label = format!("{name} project (");
    let made = yields
        .sources
        .iter()
        .find(|s| s.label.starts_with(&label))
        .map_or(0, |s| pick(&s.yields));
    Some(format!("+{made} {name} a turn"))
}

fn turn_of(view: &PlayerView, turns: i32) -> String {
    format!("done turn {}", view.turn + turns.max(0) as u32)
}

/// Whether a newer unit of the same line that can start now is at least as good at everything (`unitLines`).
fn outdated(rows: &[PickerRow<ProductionItem>], unit: UnitKind, faction: Faction) -> bool {
    let mine = unit_stats_for(faction, unit);
    let mut next = unit_stats(unit).upgrades_to;
    while let Some(kind) = next {
        let s = unit_stats_for(faction, kind);
        let listed = rows
            .iter()
            .any(|r| r.blocked.is_none() && r.item == ProductionItem::Unit { unit: kind });
        if listed
            && s.moves >= mine.moves
            && s.strength >= mine.strength
            && s.ranged >= mine.ranged
            && s.range >= mine.range
        {
            return true;
        }
        next = unit_stats(kind).upgrades_to;
    }
    false
}

fn groups(rows: &[PickerRow<ProductionItem>], faction: Faction) -> Vec<BuildGroup> {
    let kind = |r: &PickerRow<ProductionItem>| match r.item {
        ProductionItem::Unit { .. } => "Units",
        ProductionItem::Building { .. } => "Buildings",
        ProductionItem::Improvement { .. } => "Improvements",
        ProductionItem::Wonder { .. } => "Wonders",
        ProductionItem::Project { .. } => "Projects",
    };
    let mut out: Vec<BuildGroup> = ["Units", "Buildings", "Improvements", "Wonders", "Projects"]
        .into_iter()
        .filter_map(|title| {
            let mut at: Vec<usize> = (0..rows.len()).filter(|i| kind(&rows[*i]) == title).collect();
            // The ones that can start, then units a newer one replaces, then the rest.
            at.sort_by_key(|i| {
                let old = matches!(rows[*i].item, ProductionItem::Unit { unit } if outdated(rows, unit, faction));
                (rows[*i].blocked.is_some(), old)
            });
            (!at.is_empty()).then_some(BuildGroup { title, rows: at })
        })
        .collect();
    // A kind with nothing that can start comes after the rest.
    out.sort_by_key(|g| g.rows.iter().all(|i| rows[*i].blocked.is_some()));
    out
}

/// The city whose production is planned, read once.
struct Ctx<'a> {
    view: &'a PlayerView,
    city: &'a CityView,
    d: &'a CityDetail,
    faction: Faction,
    queue: Vec<ProductionItem>,
    /// What it is making; None while it is idle or its queue waits.
    producing: Option<ProductionItem>,
}

impl<'a> Ctx<'a> {
    fn new(view: &'a PlayerView, plan: &Plan, city: CityId) -> Option<Self> {
        let city = view.cities.iter().find(|c| c.id == city)?;
        let d = city.detail.as_deref()?;
        Some(Ctx {
            view,
            city,
            d,
            faction: view.faction_of(city.owner),
            queue: plan.production_queue(view, city.id),
            producing: effective_production(&plan.orders, city.id, d.producing),
        })
    }

    fn option(&self, item: &ProductionItem) -> Option<&'a ProductionOption> {
        self.d.options.iter().find(|o| o.item == *item)
    }

    fn queued(&self, item: &ProductionItem) -> usize {
        // A wonder is one build on any of its tiles.
        let same = |q: &ProductionItem| match (q, item) {
            (
                ProductionItem::Wonder { building: a, .. },
                ProductionItem::Wonder { building: b, .. },
            ) => a == b,
            _ => q == item,
        };
        self.queue.iter().filter(|q| same(q)).count()
    }

    /// A build of a tile names its direction: "Farm NE".
    fn label(&self, item: &ProductionItem) -> String {
        let name = item_name(item, Some(self.faction));
        site_of(item).map_or_else(
            || name.clone(),
            |tile| format!("{name} {}", bearing(self.city.pos, tile)),
        )
    }

    fn art(&self, item: &ProductionItem, cost: i32) -> RowArt {
        production_art(item, cost, self.faction)
    }

    /// `cost` in the yield this people builds with.
    fn paid(&self, item: &ProductionItem, cost: i32) -> i32 {
        self.art(item, cost).price.map_or(0, |p| p.amount)
    }

    fn state(&self, row: &PickerRow<ProductionItem>) -> BuildState {
        let listed = self.option(&row.item);
        if self.producing == Some(row.item) {
            BuildState::Active
        } else if listed.is_none() {
            BuildState::Later
        } else if row.blocked.is_some() {
            BuildState::Waiting
        } else {
            BuildState::Ready
        }
    }

    /// `waitReason`: why the first of the queue has not started.
    fn wait_reason(&self, item: &ProductionItem) -> String {
        match self.option(item) {
            Some(o) if o.resource_blocker.is_some() => o.supply_need.map_or_else(
                || "Short of supply".into(),
                |r| format!("Needs {}", legatum_core::resources::name(r)),
            ),
            _ if self.d.walls_blocked && is_walls(item) => UNDER_ATTACK.into(),
            None => self
                .d
                .unavailable
                .iter()
                .find(|u| u.item == *item)
                .map_or_else(|| "It can’t be built here".into(), |u| u.reason.clone()),
            Some(_) => "Starts when the turn ends".into(),
        }
    }

    fn now(&self) -> Option<BuildNow> {
        let item = *self.queue.first()?;
        let o = self.option(&item);
        let unchanged = self.d.producing == Some(item);
        let turns = head_turns(self.city, item);
        let waiting = self.producing.is_none();
        let line = if waiting {
            self.wait_reason(&item)
        } else if self.d.walls_blocked && is_walls(&item) {
            UNDER_ATTACK.into()
        } else if matches!(item, ProductionItem::Project { .. }) {
            let yields = o
                .filter(|_| !unchanged)
                .map_or(&self.d.yields, |o| &o.yields);
            project_rate(&item, yields, self.city, self.d).unwrap_or_default()
        } else {
            match (&self.d.production_stall, turns) {
                (Some(ProductionStall::Population { required, .. }), _) if unchanged => {
                    format!("Needs {required} population")
                }
                (Some(ProductionStall::SpawnBlocked), _) if unchanged => "Needs room nearby".into(),
                (_, Some(n)) if n > 0 => format!("{} · {}", turns_text(n), turn_of(self.view, n)),
                _ => "Nothing goes into it yet".into(),
            }
        };
        let (stored, cost) = if unchanged {
            (self.d.production_stored, self.d.production_cost)
        } else {
            (o.map_or(0, |o| o.production_stored), None)
        };
        let cost = cost.or(o.map(|o| o.cost)).unwrap_or(0);
        Some(BuildNow {
            item,
            name: self.label(&item),
            art: large_art(self.art(&item, cost)),
            head: if waiting { "Waiting" } else { "Building now" },
            line,
            stored: self.paid(&item, stored).min(self.paid(&item, cost)),
        })
    }

    /// Each queued build is done after all before it, at today's yields.
    fn rows_after(&self) -> Vec<QueuedBuild> {
        let mut done = match self.queue.first() {
            Some(head) if self.producing.is_some() => {
                head_turns(self.city, *head).filter(|n| *n > 0)
            }
            _ => None,
        };
        if matches!(self.queue.first(), Some(ProductionItem::Project { .. })) {
            done = None;
        }
        let last = self.queue.len().saturating_sub(1);
        let mut out = Vec::new();
        for (index, item) in self.queue.iter().enumerate().skip(1) {
            let o = self.option(item);
            let turns = o.map(|o| o.turns).filter(|n| *n > 0);
            let project = matches!(item, ProductionItem::Project { .. });
            let short = o.and_then(|o| o.resource_blocker.as_ref()).is_some();
            done = done
                .zip(turns)
                .filter(|_| !project && !short)
                .map(|(a, b)| a + b);
            let grow = *item
                == ProductionItem::Project {
                    project: IndustryProject::Grow,
                };
            let note = if short {
                self.wait_reason(item)
            } else if grow && index < last {
                "Grows once".into()
            } else if project {
                "Runs until you change it".into()
            } else if let Some(n) = done {
                let mut when = turn_of(self.view, n);
                when.replace_range(..1, "D");
                when
            } else {
                turns.map_or_else(String::new, |n| format!("{} once started", turns_text(n)))
            };
            out.push(QueuedBuild {
                index,
                name: self.label(item),
                note,
            });
        }
        out
    }

    /// `duplicate`: a building or a tile's build is queued once, Upgrade Walls once for each upgrade left.
    fn full_of(&self, item: &ProductionItem) -> bool {
        let most = match *item {
            ProductionItem::Unit { .. } | ProductionItem::Project { .. } => return false,
            UPGRADE_WALLS => {
                usize::from(MAX_WALL_UPGRADES.saturating_sub(self.city.walls_upgrades)).max(1)
            }
            _ => 1,
        };
        self.queued(item) >= most
    }

    /// What + Queue adds: the build, after any building it needs that is neither here nor queued (`upgradeChain`).
    /// None when it can't be queued.
    fn chain(&self, item: ProductionItem) -> Option<Vec<ProductionItem>> {
        let mut out = vec![item];
        let mut at = item;
        while self.option(&at).is_none() {
            let u = self.d.unavailable.iter().find(|u| u.item == at)?;
            let before = ProductionItem::Building {
                building: u.prerequisite_building?,
            };
            if self.queued(&before) > 0 {
                break;
            }
            if out.contains(&before) || !available_to_faction(self.faction, before) {
                return None;
            }
            out.insert(0, before);
            at = before;
        }
        Some(out)
    }

    /// The queue with `item` at its end; None when it can't be queued.
    fn with(&self, item: ProductionItem) -> Option<Vec<ProductionItem>> {
        let add = self.chain(item).filter(|_| !self.full_of(&item))?;
        // A build short of supply waits behind other work, never at the head.
        let heads = self.queue.is_empty()
            && self
                .option(&add[0])
                .is_none_or(|o| o.resource_blocker.is_some());
        let next: Vec<_> = self.queue.iter().copied().chain(add).collect();
        (!heads && next.len() <= QUEUE_MAX).then_some(next)
    }

    /// The queue without the build at `index`. When the one in hand stops, the next that can start moves up
    /// (`queueAfterStop`).
    fn without(&self, index: usize) -> Vec<ProductionItem> {
        let mut rest = self.queue.clone();
        rest.remove(index);
        if index == 0 {
            let settler = ProductionItem::Unit {
                unit: UnitKind::Settler,
            };
            let first = rest.iter().position(|q| {
                self.option(q).is_some_and(|o| o.resource_blocker.is_none())
                    && !(*q == settler && self.city.population < 2)
            });
            if let Some(first) = first {
                rest[..=first].rotate_right(1);
            }
        }
        rest
    }

    fn detail(&self, row: usize, rows: &[PickerRow<ProductionItem>]) -> BuildDetail {
        let r = &rows[row];
        let o = self.option(&r.item);
        let state = self.state(r);
        let mut notes = Vec::new();
        let kept = match o {
            Some(o) if o.production_banked > 0 => o.production_stored,
            Some(_) => 0,
            None => self
                .d
                .unavailable
                .iter()
                .find(|u| u.item == r.item)
                .map_or(0, |u| u.production_banked),
        };
        if kept > 0 && state != BuildState::Active {
            let (kept, cost) = (self.paid(&r.item, kept), self.paid(&r.item, r.cost));
            notes.push(format!("{} of {cost} kept from before", kept.min(cost)));
        }
        if let Some(up) = o.and_then(|o| o.upkeep.as_ref()) {
            notes.push(if up.free {
                match up.free_slots_left {
                    1 => "1 more unit is free, then units cost Gold.".into(),
                    n => format!("{n} more units are free, then units cost Gold."),
                }
            } else {
                let after = up.gold_per_turn_after;
                let sign = if after > 0 {
                    "+"
                } else if after < 0 {
                    "−"
                } else {
                    ""
                };
                format!("Your income would be {sign}{} Gold a turn.", after.abs())
            });
        }
        let queue = self.with(r.item).filter(|_| !self.queue.is_empty());
        if let Some(first) = self
            .chain(r.item)
            .filter(|c| queue.is_some() && c.len() > 1)
        {
            let first: Vec<String> = first[..first.len() - 1]
                .iter()
                .map(|i| self.label(i))
                .collect();
            notes.push(format!("+ Queue adds {} first.", first.join(" and ")));
        }
        if self.full_of(&r.item) && state != BuildState::Active {
            notes.push("In the queue".into());
        }
        let ready = state == BuildState::Ready && !self.view.finished;
        BuildDetail {
            item: r.item,
            row,
            art: large_art(self.art(&r.item, r.cost)),
            class_line: class_line(&r.item),
            facts: self.facts(r, o),
            effect: effect(&r.item, self.faction),
            notes,
            build: ready.then_some(if self.producing.is_some() {
                "Build now"
            } else {
                "Build"
            }),
            can_queue: queue.is_some() && !self.view.finished,
        }
    }

    /// `detailFacts`, after the cost and the turns the page draws from the row.
    fn facts(&self, r: &PickerRow<ProductionItem>, o: Option<&ProductionOption>) -> Vec<Fact> {
        let mut out = Vec::new();
        let mut add = |icon, value: String, word: &str, bad| {
            out.push(Fact {
                icon,
                value,
                word: word.into(),
                bad,
            });
        };
        if let Some(up) = o.and_then(|o| o.upkeep.as_ref()) {
            if up.free {
                add("yield-gold", "Free".into(), "upkeep", false);
            } else {
                add("yield-gold", format!("−{}", up.rate), "a turn", true);
            }
        }
        match r.item {
            ProductionItem::Unit { unit } => {
                let s = unit_stats_for(self.faction, unit);
                let city = self.view.added_city_upkeep;
                if unit == UnitKind::Settler && city > 0 && self.faction != Faction::Inca {
                    add(
                        "yield-gold",
                        format!("−{city}"),
                        "a turn for the city",
                        true,
                    );
                }
                if s.military && s.strength > 0 {
                    add("fortify", s.strength.to_string(), "strength", false);
                }
                if s.ranged > 0 {
                    let reach = if has_unlimited_air_range(unit) {
                        "ranged, anywhere on the map".into()
                    } else {
                        format!(
                            "ranged, {} tile{} away",
                            s.range,
                            if s.range == 1 { "" } else { "s" }
                        )
                    };
                    add("unit-archer", s.ranged.to_string(), &reach, false);
                }
                if unit_class(unit) != Some(UnitClass::Air) {
                    add("mark-move", s.moves.to_string(), "moves", false);
                }
            }
            ProductionItem::Improvement { .. } => {
                let gain = o
                    .and_then(|o| o.improvement.as_ref())
                    .map(|i| i.gain)
                    .unwrap_or_default();
                for (n, icon, word) in [
                    (gain.food, "yield-food", "Food"),
                    (gain.production, "yield-production", "Production"),
                    (gain.gold, "yield-gold", "Gold"),
                    (gain.science, "yield-science", "Science"),
                ] {
                    let mine = !(word == "Production" && self.faction == Faction::Egypt
                        || word == "Gold" && self.faction == Faction::Inca);
                    if n > 0 && mine {
                        add(icon, format!("+{n}"), word, false);
                    }
                }
            }
            _ => {}
        }
        out
    }
}

const UNDER_ATTACK: &str = "The city is under attack";

fn large_art(art: RowArt) -> RowArt {
    RowArt {
        picture: large(art.picture),
        ..art
    }
}

fn class_line(item: &ProductionItem) -> String {
    match *item {
        ProductionItem::Unit { unit } => match unit_class(unit) {
            Some(UnitClass::Melee) => "Melee line",
            Some(UnitClass::Ranged) => "Ranged",
            Some(UnitClass::Mounted) => "Mounted",
            Some(UnitClass::Air) => "Air",
            None if unit_stats(unit).military => "Military unit",
            None => "Civilian",
        },
        ProductionItem::Building { .. } => "Building",
        ProductionItem::Improvement { .. } => "Tile improvement",
        ProductionItem::Wonder { .. } if is_great_work_item(*item) => {
            "World wonder · one in the world"
        }
        ProductionItem::Wonder { .. } => "Built on a tile",
        ProductionItem::Project { .. } => "Project · runs until you change it",
    }
    .into()
}

/// The page of `city`. `advised` is the build the advisor points at: its row stands for the tile the advisor planned.
fn production_page(
    view: &PlayerView,
    plan: &Plan,
    city: CityId,
    open: Option<ProductionItem>,
    advised: Option<ProductionItem>,
) -> Option<ProductionPage> {
    let c = Ctx::new(view, plan, city)?;
    // Of the rows it cannot build, none that already stands somewhere ("The Yam Relay Station already stands in …")
    // and none this people can never build. A row it can build is always listed.
    let mut rows: Vec<_> = production_rows(view, city)
        .into_iter()
        .filter(|r| match r.blocked.as_deref() {
            None => true,
            Some(reason) => {
                !reason.contains(" already stands in ") && available_to_faction(c.faction, r.item)
            }
        })
        .collect();
    // The build in hand shows the tile it stands on, not the row's own suggestion; so do the build that is open and
    // the advisor's.
    let place = |rows: &mut Vec<PickerRow<ProductionItem>>, item: ProductionItem| {
        let at = rows.iter().position(|r| r.covers(item))?;
        rows[at].show(item);
        Some(at)
    };
    let current = c.queue.first().and_then(|head| place(&mut rows, *head));
    if let Some(item) = advised
        && rows.iter().position(|r| r.covers(item)) != current
    {
        place(&mut rows, item);
    }
    let open = open.and_then(|item| place(&mut rows, item));
    for r in &mut rows {
        r.merge_alike();
        if c.d.walls_blocked && r.blocked.is_none() && is_walls(&r.item) {
            r.blocked = Some(UNDER_ATTACK.into());
        }
    }
    let cards = rows
        .iter()
        .map(|r| BuildCard {
            art: c.art(&r.item, r.cost),
            state: c.state(r),
            when: c
                .option(&r.item)
                .and_then(|o| project_rate(&r.item, &o.yields, c.city, c.d))
                .or_else(|| r.turns.map(turns_text)),
            queued: c.queue.iter().filter(|q| r.covers(**q)).count(),
        })
        .collect();
    let made = planned_yields(
        c.city,
        plan.production_edited(city),
        c.queue.first().copied(),
    )
    .map_or(0, |y| y.total.production);
    Some(ProductionPage {
        city,
        name: c.city.name.clone(),
        rate: if c.faction == Faction::Egypt {
            "Builds with surplus Food".into()
        } else {
            format!("{made} Production a turn")
        },
        groups: groups(&rows, c.faction),
        cards,
        current,
        now: c.now(),
        idle: c
            .queue
            .is_empty()
            .then(|| match city_automated(view, &plan.orders, city) {
                true => Idle {
                    head: "Automate is on",
                    line: "It picks a build when the turn ends.",
                },
                false => Idle {
                    head: "Nothing is being built",
                    line: "Tap a build to choose",
                },
            }),
        queue: c.rows_after(),
        open: open.map(|at| c.detail(at, &rows)),
        rows,
    })
}

impl ClientSession {
    /// Answer a request of this page; false for any other.
    pub(super) fn production_call(&mut self, request: &str) -> Result<bool, String> {
        let Some(Picker::Production(city)) = self.picker else {
            // A page put away opens again at its list.
            self.build_open = None;
            return Ok(false);
        };
        let Ok(request) = serde_json::from_str::<ProductionRequest>(request) else {
            return Ok(false);
        };
        self.notice = None;
        let Some(c) = Ctx::new(&self.view, &self.plan, city) else {
            return Ok(true);
        };
        let next = match request {
            ProductionRequest::OpenBuild { item } => {
                self.build_open = Some(item);
                return Ok(true);
            }
            ProductionRequest::CloseBuild => {
                self.build_open = None;
                return Ok(true);
            }
            ProductionRequest::QueueBuild { item } => c.with(item),
            ProductionRequest::RaiseBuild { index } => {
                (index > 0 && index < c.queue.len()).then(|| {
                    let mut queue = c.queue.clone();
                    queue.swap(index - 1, index);
                    queue
                })
            }
            ProductionRequest::RemoveBuild { index } => {
                (index < c.queue.len()).then(|| c.without(index))
            }
        };
        if let Some(next) = next {
            self.edit_plan(|plan, _| plan.set_production_queue(city, next))?;
            // The choice is made: back to the list, where the queue shows it.
            if self.notice.is_none() {
                self.build_open = None;
            }
        }
        Ok(true)
    }

    pub(super) fn production_snapshot(
        &self,
        advised: Option<ProductionItem>,
    ) -> Option<ProductionPage> {
        match self.picker {
            Some(Picker::Production(city)) => {
                production_page(&self.view, &self.plan, city, self.build_open, advised)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{Snapshot, solo_setup};
    use serde_json::{Value, json};
    use std::path::Path;

    fn call(s: &mut ClientSession, request: Value) -> Snapshot {
        s.call(&request.to_string()).unwrap()
    }

    fn page(s: &mut ClientSession, request: Value) -> ProductionPage {
        let snap = call(s, request.clone());
        assert_eq!(snap.notice, None, "{request}");
        let closed = format!(
            "{:?} turn {}: {request} closes the page",
            s.view.faction_of(s.view.me),
            snap.turn
        );
        snap.production_page.expect(&closed)
    }

    /// The first city's page on turn 1.
    fn session(faction: Faction) -> (ClientSession, CityId) {
        let setup = solo_setup(7, faction);
        let mut s = ClientSession::new(&serde_json::to_string(&setup).unwrap()).unwrap();
        call(&mut s, json!({ "m": "plan_ahead", "on": false }));
        let city = s
            .view
            .cities
            .iter()
            .find(|c| c.owner == s.view.me)
            .unwrap()
            .id;
        call(&mut s, json!({ "m": "open_production", "city": city }));
        (s, city)
    }

    fn past_moments(s: &mut ClientSession) -> Snapshot {
        loop {
            let snap = call(s, json!({ "m": "snapshot" }));
            if snap.moment.is_none() {
                return snap;
            }
            call(s, json!({ "m": "dismiss_moment" }));
        }
    }

    fn queue(s: &ClientSession, city: CityId) -> Vec<ProductionItem> {
        s.plan.production_queue(&s.view, city)
    }

    const SCOUT: ProductionItem = ProductionItem::Unit {
        unit: UnitKind::Scout,
    };
    const SPEARMAN: ProductionItem = ProductionItem::Unit {
        unit: UnitKind::Spearman,
    };

    /// Opening a build changes nothing; + Queue adds at the end; builds move up and come out; × on the one in hand
    /// starts the next.
    #[test]
    fn a_city_queues_moves_and_removes_builds() {
        let (mut s, city) = session(Faction::Switzerland);
        let before = queue(&s, city);
        let open = page(&mut s, json!({ "m": "open_build", "item": SPEARMAN }))
            .open
            .unwrap();
        assert_eq!(queue(&s, city), before);
        assert_eq!(open.class_line, "Melee line");
        assert!(open.facts.iter().any(|f| f.word == "strength"));
        assert!(open.effect.is_some());
        assert_eq!((open.build, open.can_queue), (Some("Build"), false));

        // Build answers the city's decision and puts the page away, as it did.
        assert!(
            call(
                &mut s,
                json!({ "m": "build", "city": city, "item": SPEARMAN })
            )
            .production_page
            .is_none()
        );
        let p = page(&mut s, json!({ "m": "open_production", "city": city }));
        assert!(p.open.is_none(), "it opens at its list");
        let now = p.now.unwrap();
        assert_eq!((now.item, now.head), (SPEARMAN, "Building now"));
        let open = page(&mut s, json!({ "m": "open_build", "item": SCOUT }))
            .open
            .unwrap();
        assert_eq!((open.build, open.can_queue), (Some("Build now"), true));

        let p = page(&mut s, json!({ "m": "queue_build", "item": SCOUT }));
        assert!(p.open.is_none());
        page(&mut s, json!({ "m": "queue_build", "item": SPEARMAN }));
        assert_eq!(queue(&s, city), [SPEARMAN, SCOUT, SPEARMAN]);
        let p = page(&mut s, json!({ "m": "raise_build", "index": 2 }));
        assert_eq!(queue(&s, city), [SPEARMAN, SPEARMAN, SCOUT]);
        let turns = |note: &str| note.rsplit(' ').next().unwrap().parse::<i32>().unwrap();
        assert!(
            turns(&p.queue[1].note) > turns(&p.queue[0].note),
            "the turns add up"
        );
        page(&mut s, json!({ "m": "remove_build", "index": 1 }));
        page(&mut s, json!({ "m": "remove_build", "index": 0 }));
        assert_eq!(queue(&s, city), [SCOUT]);
        let p = page(&mut s, json!({ "m": "remove_build", "index": 0 }));
        assert!(p.now.is_none() && queue(&s, city).is_empty());
        // Out of range: nothing happens.
        page(&mut s, json!({ "m": "remove_build", "index": 0 }));
    }

    /// Every build the page says can start or be queued is one the engine takes, for every people and each few turns.
    #[test]
    fn the_page_offers_only_what_the_engine_takes() {
        let mut rounds = 0;
        for faction in Faction::ALL {
            let (mut s, city) = session(faction);
            for _ in 0..4 {
                // A rival can take the city: nothing defends it here.
                if !s
                    .view
                    .cities
                    .iter()
                    .any(|c| c.id == city && c.owner == s.view.me)
                {
                    break;
                }
                rounds += 1;
                let rows = page(&mut s, json!({ "m": "open_production", "city": city })).rows;
                let kept = s.plan.clone();
                for busy in [false, true] {
                    for r in &rows {
                        s.plan = kept.clone();
                        let start = if busy { vec![SPEARMAN] } else { Vec::new() };
                        call(
                            &mut s,
                            json!({ "m": "set_production_queue", "city": city, "queue": start }),
                        );
                        let open = page(&mut s, json!({ "m": "open_build", "item": r.item }))
                            .open
                            .unwrap();
                        assert_eq!(
                            open.build.is_some_and(|b| b == "Build now"),
                            busy && open.build.is_some()
                        );
                        if open.can_queue {
                            page(&mut s, json!({ "m": "queue_build", "item": r.item }));
                            assert_eq!(queue(&s, city).last(), Some(&r.item));
                            page(&mut s, json!({ "m": "open_build", "item": r.item }));
                        }
                        if open.build.is_some() {
                            let snap = call(
                                &mut s,
                                json!({ "m": "build", "city": city, "item": r.item }),
                            );
                            assert_eq!(snap.notice, None, "{faction:?} {}", r.name);
                            call(&mut s, json!({ "m": "open_production", "city": city }));
                        }
                    }
                }
                s.plan = kept;
                for _ in 0..12 {
                    call(&mut s, json!({ "m": "end_turn" }));
                    // A moment covers the screen, and nothing opens under it.
                    let snap = past_moments(&mut s);
                    if let Some(t) = snap
                        .research
                        .queue
                        .is_empty()
                        .then(|| s.view.research.available.iter().find(|t| t.researchable))
                        .flatten()
                    {
                        let tech = t.tech;
                        call(&mut s, json!({ "m": "research", "tech": tech }));
                    }
                }
            }
        }
        assert!(
            rounds > 3 * Faction::ALL.len(),
            "only {rounds} rounds were checked"
        );
    }

    /// With nothing queued the page says who will choose; Automate picks a build when the turn ends.
    #[test]
    fn an_automated_city_says_it_will_choose() {
        let (mut s, city) = session(Faction::Switzerland);
        let open = json!({ "m": "open_production", "city": city });
        let idle = |snap: Snapshot| snap.production_page.unwrap().idle.unwrap();
        assert_eq!(
            idle(call(&mut s, open.clone())).head,
            "Nothing is being built"
        );
        call(&mut s, json!({ "m": "automate", "city": city, "on": true }));
        assert_eq!(idle(call(&mut s, open.clone())).head, "Automate is on");
        call(&mut s, json!({ "m": "end_turn" }));
        past_moments(&mut s);
        let page = call(&mut s, open).production_page.unwrap();
        assert!(page.now.is_some() && page.idle.is_none());
    }

    /// Every row is in one group, and every build has a line on what it does and a painting the app carries, large too.
    #[test]
    fn every_build_is_grouped_described_and_painted() {
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src/assets");
        for faction in Faction::ALL {
            let (mut s, city) = session(faction);
            let p = page(&mut s, json!({ "m": "open_production", "city": city }));
            let mut listed: Vec<usize> = p.groups.iter().flat_map(|g| g.rows.clone()).collect();
            listed.sort();
            assert_eq!(listed, (0..p.rows.len()).collect::<Vec<_>>());
            for item in
                legatum_core::data::production_items().filter(|i| available_to_faction(faction, *i))
            {
                assert!(effect(&item, faction).is_some(), "{item:?}");
                let art = large_art(production_art(&item, 1, faction)).picture.art;
                let art = art.unwrap_or_else(|| panic!("{item:?} is not painted"));
                assert!(assets.join(&art).is_file(), "{art}");
            }
            for r in p.rows {
                assert!(effect(&r.item, faction).is_some(), "{}", r.name);
            }
        }
    }

    /// A building whose first stage is missing is queued behind it.
    #[test]
    fn an_upgrade_brings_the_building_it_needs() {
        let (mut s, city) = session(Faction::Switzerland);
        let mill = ProductionItem::Building {
            building: BuildingKind::Mill,
        };
        let granary = ProductionItem::Building {
            building: BuildingKind::Granary,
        };
        for _ in 0..150 {
            let p = page(&mut s, json!({ "m": "open_production", "city": city }));
            if p.rows.iter().any(|r| r.item == mill) {
                break;
            }
            call(&mut s, json!({ "m": "research", "tech": mill_tech() }));
            call(&mut s, json!({ "m": "end_turn" }));
            past_moments(&mut s);
        }
        call(
            &mut s,
            json!({ "m": "set_production_queue", "city": city, "queue": [SPEARMAN] }),
        );
        let open = page(&mut s, json!({ "m": "open_build", "item": mill }))
            .open
            .unwrap();
        assert!(open.build.is_none() && open.can_queue, "{open:?}");
        assert!(
            open.notes.iter().any(|n| n.starts_with("+ Queue adds ")),
            "{:?}",
            open.notes
        );
        page(&mut s, json!({ "m": "queue_build", "item": mill }));
        assert_eq!(queue(&s, city), [SPEARMAN, granary, mill]);
        let open = page(&mut s, json!({ "m": "open_build", "item": mill }))
            .open
            .unwrap();
        assert!(!open.can_queue);
    }

    /// Under a moment the page can't open; once its plates are put away, one tap each, it does.
    #[test]
    fn the_page_opens_once_the_moments_are_put_away() {
        let (mut s, city) = session(Faction::Switzerland);
        let open = json!({ "m": "open_production", "city": city });
        let mut met = Vec::new();
        for _ in 0..60 {
            let snap = call(&mut s, json!({ "m": "end_turn" }));
            let Some(moment) = snap.moment else { continue };
            met.push(moment.kind);
            assert!(call(&mut s, open.clone()).production_page.is_none());
            for left in (0..=snap.moments_waiting).rev() {
                let snap = call(&mut s, json!({ "m": "dismiss_moment" }));
                assert_eq!(snap.moment.is_some(), left > 0);
            }
            assert!(call(&mut s, open.clone()).production_page.is_some());
        }
        assert!(!met.is_empty());
    }

    fn mill_tech() -> legatum_core::TechId {
        legatum_core::data::building_stats(BuildingKind::Mill)
            .requires
            .unwrap()
    }
}
