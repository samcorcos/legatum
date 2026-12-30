//! The Production page (`plans/native-client.md`, Phase 2b): the web phone's city tray, build detail and queue
//! (`app/src/mobile/trays/cityCards.ts`, `BuildDetail.tsx`, `useCityOrders.ts`). What the city makes now, the queue
//! after it, every build by kind, and one build's details, where Build and + Queue are. Opening a build changes nothing.
//!
//! Prices, turns, upkeep and what stops a build are the view's; the core checks every order. Swift draws the page
//! (`NativeProduction.swift`). A child module of the session, like `research_page.rs`.

use super::{ClientSession, Picker, head_turns};
use crate::art::{Price, RowArt, large, production_art};
use legatum_client::city::{bearing, nile_yields, planned_yields};
use legatum_client::diplomacy::player_name;
use legatum_client::empire_lists::tomb_on;
use legatum_client::pickers::{PickerRow, item_name, production_rows, site_of};
use legatum_client::plan::{Plan, effective_production, queue_after_build, wonder_elsewhere};
use legatum_client::purchase::city_automated;
use legatum_client::report::with_the;
use legatum_core::data::{
    MAX_WALL_UPGRADES, WALL_UPGRADE_BONUS_PERCENT, available_to_faction, building_family,
    building_name_for, has_unlimited_air_range, is_aircraft, is_great_work_item, unit_class,
    unit_stats, unit_stats_for,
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
    /// Put the build whose details are open at the end of the queue, after a building it needs first. The second tap of
    /// a double tap finds them closed and does nothing.
    QueueBuild { item: ProductionItem },
    /// Move the queued build at `index` up one place.
    RaiseBuild { index: usize, item: ProductionItem },
    /// Take the build at `index` out; 0 stops the one being made. `item` is what the player saw there: a queue that has
    /// moved on since is left alone.
    RemoveBuild { index: usize, item: ProductionItem },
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
    /// The build in hand, getting nothing now.
    Held,
}

/// What a row of the page draws beside its name, its cost and its reason (`PickerRow`).
#[derive(Clone, Debug, Serialize)]
pub struct BuildCard {
    #[serde(flatten)]
    pub art: RowArt,
    pub state: BuildState,
    /// "3 turns", "Grows in 4 turns".
    pub when: Option<String>,
    /// What a project makes a turn.
    pub makes: Option<Price>,
    /// Why it would never be finished: "This city makes no Production".
    pub stuck: Option<String>,
    /// The tile it goes on: "Hills (Iron), 2 tiles NE".
    pub place: Option<String>,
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
    /// "To +20% health": what a Walls upgrade brings the Walls to, when the queue holds more of them.
    pub level: Option<String>,
    /// "3 turns · done turn 12", "Needs Iron".
    pub line: String,
    /// Progress, in the yield `art.price` names.
    pub stored: i32,
    pub can_remove: bool,
}

/// What the page says while nothing is queued, or while the city can build nothing.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Idle {
    pub head: String,
    pub line: String,
}

#[derive(Debug, Serialize)]
pub struct QueuedBuild {
    /// Its place in the whole queue: the build in hand is 0.
    pub index: usize,
    pub item: ProductionItem,
    pub name: String,
    /// "Done turn 24", "Needs Iron".
    pub note: String,
    /// It can't be built any more, and blocks every other change until it is out.
    pub stale: bool,
    pub can_raise: bool,
    pub can_remove: bool,
}

/// One figure of a build's details: "20" "strength", "−1" "Gold a turn".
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
    /// The row's tile it goes on.
    pub site: Option<usize>,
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
    /// "+ Queue", "+ Queue after Granary"; None when it can't be queued.
    pub queue: Option<String>,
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

pub(crate) fn turns_text(n: i32) -> String {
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

/// `projectRate`: what a project makes at today's yields, "+3 Gold a turn" or when Grow is done, and the yield it
/// makes; None for anything else.
fn project_rate(
    item: &ProductionItem,
    yields: &CityYields,
    city: &CityView,
    d: &CityDetail,
) -> Option<(String, Option<Price>)> {
    let ProductionItem::Project { project } = *item else {
        return None;
    };
    let (name, unit, pick): (_, _, fn(&Yields) -> i32) = match project {
        IndustryProject::Grow => {
            let gain = yields.total.food - legatum_core::data::FOOD_PER_POP * city.population;
            if gain <= 0 {
                return Some((NO_FOOD.into(), None));
            }
            let turns = (d.growth_threshold - d.food_stored + gain - 1) / gain;
            return Some((format!("Grows in {}", turns_text(turns.max(1))), None));
        }
        IndustryProject::Gold => ("Gold", "gold", |y| y.gold),
        IndustryProject::Science => ("Science", "science", |y| y.science),
        IndustryProject::Food => ("Food", "food", |y| y.food),
    };
    let label = format!("{name} project (");
    let amount = yields
        .sources
        .iter()
        .find(|s| s.label.starts_with(&label))
        .map_or(0, |s| pick(&s.yields));
    Some((
        format!("+{amount} {name} a turn"),
        Some(Price { amount, unit }),
    ))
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
    // A kind with nothing that can start comes after the rest, and projects last of all.
    out.sort_by_key(|g| {
        let none = g.rows.iter().all(|i| rows[*i].blocked.is_some());
        (g.title == "Projects", none)
    });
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
    /// Egypt's cities work on the Royal Tomb: none of them builds.
    tomb: bool,
    /// Another of your cities makes or queues a world wonder.
    wonder_elsewhere: bool,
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
            tomb: tomb_on(view, &plan.orders),
            wonder_elsewhere: wonder_elsewhere(view, &plan.orders, city.id),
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

    /// Upgrade Walls repairs instead, once every upgrade stands and the Walls are damaged (`wallsRepairing`).
    fn repairs_walls(&self, item: &ProductionItem) -> bool {
        *item == UPGRADE_WALLS
            && self.city.walls_upgrades >= MAX_WALL_UPGRADES
            && self.city.walls_hp < self.city.walls_max_hp
    }

    fn walls_name(&self) -> &'static str {
        building_name_for(self.faction, BuildingKind::Walls)
    }

    fn name(&self, item: &ProductionItem) -> String {
        if self.repairs_walls(item) {
            return format!("Repair {}", self.walls_name());
        }
        item_name(item, Some(self.faction))
    }

    fn effect(&self, item: &ProductionItem) -> Option<String> {
        let walls = self.walls_name();
        if self.repairs_walls(item) {
            return Some(format!("Repairs the {walls} to {}", self.city.walls_max_hp));
        }
        if *item == UPGRADE_WALLS {
            let (one, all) = (WALL_UPGRADE_BONUS_PERCENT, i32::from(MAX_WALL_UPGRADES));
            return Some(format!("+{one}% {walls} health, up to +{}%", one * all));
        }
        effect(item, self.faction)
    }

    /// A build of a tile names its direction: "Farm NE".
    fn label(&self, item: &ProductionItem) -> String {
        let name = self.name(item);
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
            if self.held().is_some() {
                BuildState::Held
            } else {
                BuildState::Active
            }
        } else if listed.is_none() {
            BuildState::Later
        } else if row.blocked.is_some() {
            BuildState::Waiting
        } else {
            BuildState::Ready
        }
    }

    /// Why the first of the queue gets nothing now, started or not; None while it is being built.
    fn held(&self) -> Option<String> {
        let item = *self.queue.first()?;
        let unchanged = self.d.producing == Some(item);
        let turns = head_turns(self.city, item);
        if self.tomb {
            Some(TOMB.into())
        } else if self.producing.is_none() {
            Some(self.wait_reason(0))
        } else if self.d.walls_blocked && is_walls(&item) {
            Some("Under attack".into())
        } else if matches!(item, ProductionItem::Project { .. }) {
            None
        } else {
            match (&self.d.production_stall, turns) {
                (Some(ProductionStall::Population { required, .. }), _) if unchanged => {
                    Some(format!("Needs {required} population"))
                }
                _ if self.stale(0) => Some(self.wait_reason(0)),
                (Some(ProductionStall::SpawnBlocked), _) if unchanged => {
                    Some(no_room(&item).unwrap_or_default().into())
                }
                (_, Some(n)) if n > 0 => None,
                _ => Some(self.never().into()),
            }
        }
    }

    /// `waitReason`: why the queued build at `at` can't start yet.
    fn wait_reason(&self, at: usize) -> String {
        let item = &self.queue[at];
        match self.option(item) {
            Some(o) if o.resource_blocker.is_some() => o.supply_need.map_or_else(
                || "Short of supply".into(),
                |r| format!("Needs {}", legatum_core::resources::name(r)),
            ),
            None => {
                let listed = self.d.unavailable.iter().find(|u| u.item == *item);
                let why = listed.map_or("It can’t be built here", |u| &u.reason);
                if self.stale(at) {
                    remove(why)
                } else {
                    why.into()
                }
            }
            _ if self.d.walls_blocked && is_walls(item) => WALLS_WAIT.into(),
            Some(_) => match *item {
                ProductionItem::Unit { unit } if is_aircraft(unit) => {
                    "Starts when the turn ends, if the hangar has room."
                }
                ProductionItem::Unit { .. } => "Starts when the turn ends, if there is room.",
                _ => "Starts when the turn ends",
            }
            .into(),
        }
    }

    /// Why a build that could start would never be finished.
    fn never(&self) -> &'static str {
        if self.tomb {
            TOMB
        } else if self.d.resistance > 0 {
            RESISTING
        } else if self.faction == Faction::Egypt {
            NO_FOOD
        } else {
            "This city makes no Production"
        }
    }

    /// Whether the core takes `queue` for this city (`Order::SetProductionQueue`).
    fn fits(&self, queue: &[ProductionItem]) -> bool {
        let works = queue.iter().filter(|q| is_great_work_item(**q)).count();
        let tile = |q: &ProductionItem| match *q {
            ProductionItem::Wonder { tile, .. } => Some(tile),
            _ => None,
        };
        queue.len() <= QUEUE_MAX
            && works <= usize::from(!self.wonder_elsewhere)
            && queue.iter().enumerate().all(|(i, item)| {
                let taken =
                    tile(item).is_some_and(|t| queue[..i].iter().any(|q| tile(q) == Some(t)));
                let making = i == 0 && self.d.producing == Some(*item);
                !taken
                    && match self.option(item) {
                        // Only the first starts now; the others pay when they start.
                        Some(o) => i > 0 || making || o.resource_blocker.is_none(),
                        None => making && self.goes_on(item) || self.follows(item, &queue[..i]),
                    }
            })
    }

    /// Whether the build in hand, which this city could not start again, can still go on. A unit it could not start is
    /// short of people, and the core refuses that one in hand too.
    fn goes_on(&self, item: &ProductionItem) -> bool {
        !matches!(item, ProductionItem::Unit { .. }) && available_to_faction(self.faction, *item)
    }

    /// The building `item` needs that this city has not built.
    fn needs(&self, item: &ProductionItem) -> Option<ProductionItem> {
        let u = self.d.unavailable.iter().find(|u| u.item == *item)?;
        let building = u.prerequisite_building?;
        Some(ProductionItem::Building { building })
    }

    /// Whether all `item` lacks is a building among `before`.
    fn follows(&self, item: &ProductionItem, before: &[ProductionItem]) -> bool {
        let people = match *item {
            ProductionItem::Building { building } => {
                self.view.rule_experiments.building_min_population(building)
            }
            _ => 1,
        };
        self.city.population >= people && self.needs(item).is_some_and(|n| before.contains(&n))
    }

    /// Whether the queued build at `at` can't be built any more, whatever goes first: the core refuses every change
    /// to a queue that holds one.
    fn stale(&self, at: usize) -> bool {
        let item = &self.queue[at];
        self.option(item).is_none()
            && !(at == 0 && self.d.producing == Some(*item) && self.goes_on(item))
            && !self.follows(item, &self.queue[..at])
    }

    fn now(&self) -> Option<BuildNow> {
        let item = *self.queue.first()?;
        let o = self.option(&item);
        let unchanged = self.d.producing == Some(item);
        let turns = head_turns(self.city, item);
        let project = matches!(item, ProductionItem::Project { .. });
        let held = self.held();
        let head = if held.is_some() {
            "Waiting"
        } else {
            "Building now"
        };
        let line = held.unwrap_or_else(|| {
            if project {
                let yields = o
                    .filter(|_| !unchanged)
                    .map_or(&self.d.yields, |o| &o.yields);
                project_rate(&item, yields, self.city, self.d)
                    .map(|(words, _)| words)
                    .unwrap_or_default()
            } else {
                let n = turns.unwrap_or_default();
                format!("{} · {}", turns_text(n), turn_of(self.view, n))
            }
        });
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
            head,
            level: (item == UPGRADE_WALLS)
                .then(|| self.walls_level(1))
                .flatten(),
            line,
            stored: self.paid(&item, stored).min(self.paid(&item, cost)),
            can_remove: !matches!(self.without(0), Err(None)),
        })
    }

    /// What the queue's `nth` Walls upgrade brings the Walls to. Several share a name, so each says its own; one alone
    /// has nothing to be told apart from (`cityNow`).
    fn walls_level(&self, nth: u8) -> Option<String> {
        let upgrades = MAX_WALL_UPGRADES.min(self.city.walls_upgrades + nth);
        let percent = i32::from(upgrades) * WALL_UPGRADE_BONUS_PERCENT;
        (self.queued(&UPGRADE_WALLS) > 1).then(|| format!("To +{percent}% health"))
    }

    /// Each queued build is done after all before it, at today's yields.
    fn rows_after(&self) -> Vec<QueuedBuild> {
        let mut done = match self.queue.first() {
            Some(head) if self.held().is_none() => head_turns(self.city, *head).filter(|n| *n > 0),
            _ => None,
        };
        if matches!(self.queue.first(), Some(ProductionItem::Project { .. })) {
            done = None;
        }
        let last = self.queue.len().saturating_sub(1);
        // With several Walls upgrades queued, "Under attack" is said once: on the build in progress, else on the first
        // Walls work queued (`cityNow`).
        let many_walls = self.queued(&UPGRADE_WALLS) > 1;
        let mut upgrades = u8::from(self.queue.first() == Some(&UPGRADE_WALLS));
        let mut attack_said =
            !self.tomb && self.d.walls_blocked && self.producing.as_ref().is_some_and(is_walls);
        let mut out = Vec::new();
        for (index, item) in self.queue.iter().enumerate().skip(1) {
            let o = self.option(item);
            let turns = o.map(|o| o.turns).filter(|n| *n > 0);
            let project = matches!(item, ProductionItem::Project { .. });
            let short = o.and_then(|o| o.resource_blocker.as_ref()).is_some();
            // Walls can't finish under attack, so nothing from them on has a turn to give.
            let attacked = self.d.walls_blocked && is_walls(item);
            done = done
                .zip(turns)
                .filter(|_| !project && !short && !attacked)
                .map(|(a, b)| a + b);
            let grow = *item
                == ProductionItem::Project {
                    project: IndustryProject::Grow,
                };
            let stale = self.stale(index);
            let note = if short || stale {
                self.wait_reason(index)
            } else if attacked {
                let repeats = attack_said && many_walls && *item == UPGRADE_WALLS;
                attack_said = true;
                if repeats { "" } else { "Under attack" }.into()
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
            let level = if *item == UPGRADE_WALLS {
                upgrades += 1;
                self.walls_level(upgrades)
            } else {
                None
            };
            let note = match level {
                Some(level) if note.is_empty() => level,
                Some(level) => format!("{level} · {note}"),
                None => note,
            };
            out.push(QueuedBuild {
                index,
                item: *item,
                name: self.label(item),
                note,
                stale,
                can_raise: !matches!(self.raised(index), Err(None)),
                can_remove: !matches!(self.without(index), Err(None)),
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

    /// The queue with `item` at its end; None when it can't be queued. In an idle city Build starts a build, so only one
    /// that needs another first is queued there.
    fn with(&self, item: ProductionItem) -> Option<Vec<ProductionItem>> {
        let add = self.chain(item).filter(|_| !self.full_of(&item))?;
        if self.queue.is_empty() && add.len() == 1 {
            return None;
        }
        let next: Vec<_> = self.queue.iter().copied().chain(add).collect();
        self.fits(&next).then_some(next)
    }

    /// The queue with the build at `index` one place up; the reason when it needs the one before it, or None when it
    /// can't move for another.
    fn raised(&self, index: usize) -> Result<Vec<ProductionItem>, Option<String>> {
        if index == 0 || index >= self.queue.len() {
            return Err(None);
        }
        let mut next = self.queue.clone();
        next.swap(index - 1, index);
        if self.fits(&next) {
            return Ok(next);
        }
        let (item, before) = (self.queue[index], self.queue[index - 1]);
        Err((self.needs(&item) == Some(before))
            .then(|| format!("{} needs {} first.", self.name(&item), self.name(&before))))
    }

    /// The queue without the build at `index`. When what is then first can't start, the next that can moves up
    /// (`queueAfterStop`). The reason when a later build needs it, or None when the core would take no such queue.
    fn without(&self, index: usize) -> Result<Vec<ProductionItem>, Option<String>> {
        if index >= self.queue.len() {
            return Err(None);
        }
        let removed = self.queue[index];
        if let Some(later) = self.queue[index + 1..]
            .iter()
            .find(|q| self.needs(q) == Some(removed))
        {
            let (later, name) = (self.name(later), self.name(&removed));
            return Err(Some(format!("{later} needs {name}. Remove {later} first.")));
        }
        // Builds that can't be built any more leave together: with one of them left, the core refuses the change.
        let all = self.stale(index);
        let rest: Vec<_> = (0..self.queue.len())
            .filter(|i| *i != index && !(all && self.stale(*i)))
            .map(|i| self.queue[i])
            .collect();
        if self.fits(&rest) {
            return Ok(rest);
        }
        (1..rest.len())
            .find_map(|first| {
                let mut next = rest.clone();
                next[..=first].rotate_right(1);
                self.fits(&next).then_some(next)
            })
            .ok_or(None)
    }

    /// What the page says instead of a build in hand: nothing is queued, or a captured city is locked.
    fn idle(&self, automated: bool) -> Option<Idle> {
        let say = |head: &str, line: String| {
            Some(Idle {
                head: head.into(),
                line,
            })
        };
        if let Some(from) = self.city.occupation_lock {
            // Only the empire the city was taken from, not its whole team, as the web says.
            let owner = self.view.players.iter().find(|p| p.id == from)?;
            let with = with_the(&player_name(self.view, owner));
            return say(
                "Occupied",
                format!("It builds and buys nothing until Peace with {with}."),
            );
        }
        if !self.queue.is_empty() {
            return None;
        }
        if self.tomb {
            say(
                TOMB,
                "Your cities build nothing while you work on it.".into(),
            )
        } else if self.d.resistance > 0 {
            let left = turns_text(self.d.resistance);
            say("The city resists", format!("It builds nothing for {left}."))
        } else if automated {
            say(
                "Automate is on",
                "It picks a build when the turn ends.".into(),
            )
        } else {
            // What stops every build is said here once.
            let mut builds = self
                .d
                .options
                .iter()
                .filter(|o| !matches!(o.item, ProductionItem::Project { .. }))
                .peekable();
            let stuck = builds.peek().is_some() && builds.all(|o| o.turns <= 0);
            let why = if stuck {
                format!("{}. ", self.never())
            } else {
                String::new()
            };
            say(
                "Nothing is being built",
                format!("{why}Tap a build to choose."),
            )
        }
    }

    fn detail(&self, row: usize, rows: &[PickerRow<ProductionItem>]) -> BuildDetail {
        let r = &rows[row];
        let o = self.option(&r.item);
        let state = self.state(r);
        // The build in hand, whether or not it goes on.
        let current = matches!(state, BuildState::Active | BuildState::Held);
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
        if kept > 0 && !current {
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
        let queue = self.with(r.item).filter(|_| !self.view.finished);
        let chain = self.chain(r.item).filter(|_| queue.is_some());
        let first: Vec<String> = chain
            .iter()
            .flat_map(|c| &c[..c.len() - 1])
            .map(|i| self.label(i))
            .collect();
        if !first.is_empty() {
            notes.push(format!("+ Queue adds {} first.", first.join(" and ")));
        }
        if self.full_of(&r.item) && state != BuildState::Active {
            notes.push("In the queue".into());
        }
        let ready = state == BuildState::Ready && !self.view.finished;
        let starts = ready && self.starts(r.item);
        if ready && queue.is_none() && self.one_wonder(&r.item) {
            // Build now replaces the one in hand.
            notes.push("Your empire can queue only one world wonder.".into());
        } else if ready
            && !starts
            && let Some(at) = (0..self.queue.len()).find(|i| self.stale(*i))
        {
            let name = self.label(&self.queue[at]);
            notes.push(format!("Remove {name} from the queue first."));
        }
        BuildDetail {
            item: r.item,
            row,
            site: r.sites.iter().position(|x| x.item == r.item),
            art: large_art(self.art(&r.item, r.cost)),
            class_line: class_line(&r.item),
            facts: self.facts(r, o),
            effect: self.effect(&r.item),
            notes,
            build: starts.then_some(if self.producing.is_some() {
                "Build now"
            } else {
                "Build"
            }),
            queue: queue.map(|_| match first.last() {
                Some(parent) => format!("+ Queue after {parent}"),
                None => "+ Queue".into(),
            }),
        }
    }

    /// Whether the core lets `item` be built now.
    fn starts(&self, item: ProductionItem) -> bool {
        self.fits(&queue_after_build(&self.queue, self.producing, item))
    }

    /// Whether another world wonder, here or in another of your cities, keeps this one out of the queue.
    fn one_wonder(&self, item: &ProductionItem) -> bool {
        is_great_work_item(*item)
            && self.queued(item) == 0
            && (self.wonder_elsewhere || self.queue.iter().any(|q| is_great_work_item(*q)))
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
                add("yield-gold", format!("−{}", up.rate), "Gold a turn", true);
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
                        "Gold a turn for the new city",
                        true,
                    );
                }
                if s.military && s.strength > 0 {
                    add("fortify", s.strength.to_string(), "strength", false);
                }
                if s.ranged > 0 {
                    let reach = if has_unlimited_air_range(unit) {
                        "ranged strength, anywhere on the map".into()
                    } else {
                        format!(
                            "ranged strength, up to {} tile{} away",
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
                // As its tile's note counts it: Egypt's and the Inca's land pays differently.
                let gain = o
                    .and_then(|o| o.improvement.as_ref())
                    .map(|i| nile_yields(self.view, self.faction, i.gain))
                    .unwrap_or_default();
                for (n, icon, word) in [
                    (gain.food, "yield-food", "Food"),
                    (gain.production, "yield-production", "Production"),
                    (gain.gold, "yield-gold", "Gold"),
                    (gain.science, "yield-science", "Science"),
                ] {
                    if n > 0 {
                        add(icon, format!("+{n}"), word, false);
                    }
                }
            }
            _ => {}
        }
        out
    }
}

const WALLS_WAIT: &str = "Walls can’t start while the city is under attack.";
const NO_FOOD: &str = "No surplus Food";
const TOMB: &str = "Waits for the Royal Tomb";
const RESISTING: &str = "Waits until resistance ends";
const ONE_WONDER: &str = "Your empire can queue only one world wonder. Remove the other one first.";

/// What is wrong with a queued build that can't be built any more, and what to do.
fn remove(why: &str) -> String {
    format!("{}. Remove it from the queue.", why.trim_end_matches('.'))
}

/// Why a unit that can be paid for does not start or appear; None for anything else.
fn no_room(item: &ProductionItem) -> Option<&'static str> {
    match *item {
        ProductionItem::Unit { unit } if is_aircraft(unit) => Some("The hangar is full."),
        ProductionItem::Unit { .. } => {
            Some("No room for the new unit: move a unit away from the city.")
        }
        _ => None,
    }
}

fn large_art(art: RowArt) -> RowArt {
    RowArt {
        picture: large(art.picture),
        ..art
    }
}

pub(super) fn class_line(item: &ProductionItem) -> String {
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

/// The page of `city`. `advised` is the build the advisor points at: its row stands for the tile the advisor names.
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
    let place = |rows: &mut Vec<PickerRow<ProductionItem>>, item: ProductionItem| {
        let at = rows.iter().position(|r| r.covers(item))?;
        rows[at].show(item);
        Some(at)
    };
    // The build in hand shows the tile it stands on. An improvement can be built again: its row goes on to the best
    // tile not queued yet. The advisor's build and the one that is open show their own tile.
    let current = c.queue.first().and_then(|head| place(&mut rows, *head));
    for r in &mut rows {
        let next = r.sites.iter().find(|x| !c.queue.contains(&x.item));
        if matches!(r.item, ProductionItem::Improvement { .. })
            && c.queue.contains(&r.item)
            && let Some(next) = next.map(|x| x.item)
        {
            r.show(next);
        }
    }
    if let Some(item) = advised
        && rows.iter().position(|r| r.covers(item)) != current
    {
        place(&mut rows, item);
    }
    let open = open.and_then(|item| place(&mut rows, item));
    for r in &mut rows {
        r.merge_alike();
        r.name = c.name(&r.item);
        if r.blocked.is_some() {
            continue;
        }
        if c.d.walls_blocked && is_walls(&r.item) {
            r.blocked = Some(WALLS_WAIT.into());
        } else if c.one_wonder(&r.item) && !c.starts(r.item) {
            r.blocked = Some(ONE_WONDER.into());
        }
    }
    let cards = rows
        .iter()
        .map(|r| {
            let rate = c
                .option(&r.item)
                .and_then(|o| project_rate(&r.item, &o.yields, c.city, c.d));
            let project = rate.is_some();
            let (words, makes) = rate.unzip();
            let makes = makes.flatten();
            let hungry = words.as_deref() == Some(NO_FOOD);
            let stuck =
                (hungry || !project && r.turns.is_none() && r.blocked.is_none()).then(|| c.never());
            BuildCard {
                art: c.art(&r.item, r.cost),
                state: c.state(r),
                when: words
                    .filter(|_| makes.is_none() && !hungry)
                    .or_else(|| r.turns.map(turns_text)),
                makes,
                stuck: stuck.map(Into::into),
                place: r
                    .sites
                    .iter()
                    .find(|x| x.item == r.item)
                    .map(|x| x.place.clone()),
                queued: c.queue.iter().filter(|q| r.covers(**q)).count(),
            }
        })
        .collect();
    // A captured city that is locked has nothing to choose.
    let locked = c.city.occupation_lock.is_some();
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
        groups: if locked {
            Vec::new()
        } else {
            groups(&rows, c.faction)
        },
        cards,
        current,
        now: c.now().filter(|_| !locked),
        idle: c.idle(city_automated(view, &plan.orders, city)),
        queue: if locked { Vec::new() } else { c.rows_after() },
        open: open.filter(|_| !locked).map(|at| c.detail(at, &rows)),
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
        // What the player tapped is still there: a second tap in a row finds the queue changed.
        let there = |index: usize, item| c.queue.get(index) == Some(&item);
        let next = match request {
            ProductionRequest::OpenBuild { item } => {
                self.build_open = Some(item);
                return Ok(true);
            }
            ProductionRequest::CloseBuild => {
                self.build_open = None;
                return Ok(true);
            }
            ProductionRequest::QueueBuild { item } => c
                .with(item)
                .filter(|_| self.build_open == Some(item))
                .ok_or(None),
            ProductionRequest::RaiseBuild { index, item } if there(index, item) => c.raised(index),
            ProductionRequest::RemoveBuild { index, item } if there(index, item) => {
                c.without(index)
            }
            _ => Err(None),
        };
        let next = match next {
            Ok(next) => Some(next),
            Err(why) => {
                self.notice = why;
                None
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
        assert_eq!((open.build, open.queue), (Some("Build"), None));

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
        // + Queue belongs to the details: with none open, or another build's, it does nothing.
        page(&mut s, json!({ "m": "queue_build", "item": SCOUT }));
        assert_eq!(queue(&s, city), [SPEARMAN]);
        let open = page(&mut s, json!({ "m": "open_build", "item": SCOUT }))
            .open
            .unwrap();
        assert_eq!(
            (open.build, open.queue.as_deref()),
            (Some("Build now"), Some("+ Queue"))
        );

        // Two taps in a row are one: the first closes the details.
        let add = json!({ "m": "queue_build", "item": SCOUT });
        assert!(page(&mut s, add.clone()).open.is_none());
        page(&mut s, add);
        assert_eq!(queue(&s, city), [SPEARMAN, SCOUT]);
        page(&mut s, json!({ "m": "open_build", "item": SPEARMAN }));
        page(&mut s, json!({ "m": "queue_build", "item": SPEARMAN }));
        assert_eq!(queue(&s, city), [SPEARMAN, SCOUT, SPEARMAN]);
        let up = json!({ "m": "raise_build", "index": 2, "item": SPEARMAN });
        let p = page(&mut s, up.clone());
        page(&mut s, up);
        assert_eq!(queue(&s, city), [SPEARMAN, SPEARMAN, SCOUT]);
        let turns = |note: &str| note.rsplit(' ').next().unwrap().parse::<i32>().unwrap();
        assert!(
            turns(&p.queue[1].note) > turns(&p.queue[0].note),
            "the turns add up"
        );
        let out = |index: usize, item| json!({ "m": "remove_build", "index": index, "item": item });
        page(&mut s, out(1, SPEARMAN));
        // The queue moved up: the second tap finds another build there.
        page(&mut s, out(1, SPEARMAN));
        assert_eq!(queue(&s, city), [SPEARMAN, SCOUT]);
        page(&mut s, out(0, SPEARMAN));
        assert_eq!(queue(&s, city), [SCOUT]);
        let p = page(&mut s, out(0, SCOUT));
        assert!(p.now.is_none() && queue(&s, city).is_empty());
        // Out of range: nothing happens.
        page(&mut s, out(0, SCOUT));
    }

    /// The checked-in saves: late games with waiting first builds, idle cities, captured ones and long queues.
    fn saves() -> Vec<(String, ClientSession)> {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../wasm/tests/fixtures/saves");
        let mut files: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|f| f.unwrap().path())
            .collect();
        files.sort();
        files
            .into_iter()
            .filter(|f| f.extension().is_some_and(|e| e == "legatum"))
            .map(|f| {
                let name = f.file_name().unwrap().to_string_lossy().into_owned();
                let s = ClientSession::load(&std::fs::read_to_string(&f).unwrap()).unwrap();
                (name, s)
            })
            .collect()
    }

    fn own_cities(s: &ClientSession) -> Vec<CityId> {
        let mine = s.view.cities.iter().filter(|c| c.owner == s.view.me);
        mine.map(|c| c.id).collect()
    }

    /// Build, + Queue, ↑ and × in every city of every save, idle, busy or with a first build that waits: the page offers
    /// what the core takes, and what it leaves out of a build that could start, the core refuses.
    #[test]
    fn a_waiting_queue_offers_only_what_the_engine_takes() {
        let (mut idle, mut busy, mut waiting) = (0, 0, 0);
        for (name, s) in saves() {
            if s.view.finished {
                continue;
            }
            for city in own_cities(&s) {
                let c = Ctx::new(&s.view, &s.plan, city).unwrap();
                match (c.queue.is_empty(), c.producing.is_some()) {
                    (true, _) => idle += 1,
                    (_, true) => busy += 1,
                    _ => waiting += 1,
                }
                let refused = |queue: Vec<ProductionItem>| {
                    let mut plan = s.plan.clone();
                    plan.set_production_queue(city, queue);
                    let errors = s.validate(&plan.orders).unwrap();
                    errors.first().map(|e| e.message.clone())
                };
                for r in production_rows(&s.view, city) {
                    let at = format!("{name}, {}, {}", c.city.name, r.name);
                    let items: Vec<_> = r.sites.iter().take(3).map(|x| x.item).collect();
                    for item in if items.is_empty() {
                        vec![r.item]
                    } else {
                        items
                    } {
                        if r.blocked.is_none() {
                            let next = queue_after_build(&c.queue, c.producing, item);
                            assert_eq!(c.starts(item), refused(next).is_none(), "{at}");
                        }
                        if let Some(next) = c.with(item) {
                            assert_eq!(refused(next), None, "+ Queue: {at}");
                        }
                    }
                }
                for i in 0..c.queue.len() {
                    let at = format!("{name}, {}, queued {i}", c.city.name);
                    for next in [c.raised(i), c.without(i)].into_iter().flatten() {
                        assert_eq!(refused(next), None, "{at}");
                    }
                }
            }
        }
        assert!(
            idle > 3 && busy > 10 && waiting > 3,
            "{idle} {busy} {waiting}"
        );
    }

    /// A tile's gain reads the same in the details as on the tile, for every people (Egypt's and the Inca's land pays
    /// differently).
    #[test]
    fn an_improvement_gains_what_its_tile_says() {
        let mut checked = 0;
        for faction in Faction::ALL {
            let (s, city) = session(faction);
            let mut view = s.view.clone();
            let me = view.me;
            let farm = legatum_core::types::ImprovementKind::Farm;
            let tile = view.cities.iter().find(|c| c.id == city).unwrap().pos;
            let item = ProductionItem::Improvement {
                improvement: farm,
                tile,
            };
            assert_eq!(view.faction_of(me), faction);
            // The core's preview on a tile of its own: two of each yield.
            let d = view.cities.iter_mut().find(|c| c.id == city).unwrap();
            let d = d.detail.as_deref_mut().unwrap();
            let mut o = d.options[0].clone();
            o.item = item;
            o.upkeep = None;
            o.improvement = Some(legatum_core::view::ImprovementPreview {
                gain: Yields::new(4, 4, 4, 4),
                tile,
                resource: None,
                repair: false,
                upgrade: None,
            });
            d.options.push(o);
            let row = production_rows(&view, city)
                .into_iter()
                .find(|r| r.item == item)
                .unwrap();
            let c = Ctx::new(&view, &s.plan, city).unwrap();
            let mut said: Vec<String> = c
                .facts(&row, c.option(&item))
                .into_iter()
                .map(|f| format!("{} {}", f.value.trim_start_matches('+'), f.word))
                .collect();
            let mut note: Vec<String> = row.sites[0]
                .note
                .trim_start_matches("Adds ")
                .split(" · ")
                .map(String::from)
                .collect();
            said.sort();
            note.sort();
            assert_eq!(said, note, "{faction:?}");
            checked += said.len();
        }
        assert!(checked > 3 * Faction::ALL.len());
    }

    /// Only one world wonder is queued in an empire: another, in this city or the next, says so and has no button but
    /// Build now over the wonder in hand, which it replaces.
    #[test]
    fn one_world_wonder_at_a_time() {
        let mut seen = 0;
        for (name, mut s) in saves() {
            if s.view.finished {
                continue;
            }
            let mine = own_cities(&s);
            let mut s = crate::session::edited(&mut s, |st| {
                for city in mine.iter().take(2) {
                    for building in legatum_core::data::GREAT_WORKS {
                        if legatum_core::missions::fixture::begin_wonder(st, *city, building) {
                            break;
                        }
                    }
                }
            });
            let wonders = |s: &ClientSession, city| {
                let rows = production_rows(&s.view, city);
                let great = |r: &PickerRow<ProductionItem>| {
                    is_great_work_item(r.item) && r.blocked.is_none()
                };
                rows.into_iter().filter(great).collect::<Vec<_>>()
            };
            let cities = own_cities(&s);
            let start = s.plan.clone();
            for city in &cities {
                let here = wonders(&s, *city);
                let Some(first) = here.first() else { continue };
                s.plan = start.clone();
                s.plan.set_production_queue(*city, vec![first.item]);
                if !s.validate(&s.plan.orders).unwrap().is_empty() {
                    continue;
                }
                for other in &cities {
                    for r in wonders(&s, *other)
                        .iter()
                        .filter(|r| r.name != first.name || other != city)
                    {
                        call(&mut s, json!({ "m": "open_production", "city": other }));
                        let p = page(&mut s, json!({ "m": "open_build", "item": r.item }));
                        let open = p.open.unwrap();
                        let said = p.rows[open.row].blocked.as_deref() == Some(ONE_WONDER);
                        assert_eq!(open.queue, None, "{name}");
                        assert_eq!(
                            (open.build, said),
                            if other == city {
                                (Some("Build now"), false)
                            } else {
                                (None, true)
                            },
                            "{name}"
                        );
                        assert!(
                            said || open
                                .notes
                                .iter()
                                .any(|n| ONE_WONDER.starts_with(n.as_str())),
                            "{name}"
                        );
                        seen += 1;
                    }
                }
            }
        }
        assert!(seen > 0);
    }

    /// The Royal Tomb stops the queue and Automate; a captured city that is locked says so and offers nothing.
    #[test]
    fn a_city_that_cannot_build_says_why() {
        let (mut s, city) = session(Faction::Egypt);
        let made = |s: &ClientSession| production_page(&s.view, &s.plan, city, None, None).unwrap();
        call(
            &mut s,
            json!({ "m": "set_production_queue", "city": city, "queue": [SPEARMAN, SCOUT] }),
        );
        s.plan.orders.push(legatum_core::Order::Action {
            action: legatum_core::orders::Action::Tomb { build: true },
        });
        let p = made(&s);
        let now = p.now.unwrap();
        assert_eq!(
            (now.head, now.line.as_str()),
            ("Waiting", "Waits for the Royal Tomb")
        );
        assert!(!p.queue[0].note.contains("Done"));
        assert!(p.cards.iter().all(|c| c.state != BuildState::Active));
        assert!(
            p.cards
                .iter()
                .all(|c| c.stuck.as_deref().is_none_or(|w| w == TOMB))
        );
        s.plan.set_production_queue(city, Vec::new());
        assert_eq!(made(&s).idle.unwrap().head, TOMB);

        let rival = s
            .view
            .players
            .iter()
            .find(|p| p.id != s.view.me)
            .unwrap()
            .id;
        let public = s.view.players.iter_mut().find(|p| p.id == rival).unwrap();
        public.faction = legatum_core::types::Faction::Mongols;
        // A teammate of theirs, whom the Peace line leaves out.
        let mut ally = public.clone();
        ally.id = legatum_core::PlayerId(99);
        ally.faction = legatum_core::types::Faction::Rome;
        s.view.players.push(ally);
        let own = s.view.cities.iter_mut().find(|c| c.id == city).unwrap();
        own.occupation_lock = Some(rival);
        let p = made(&s);
        let idle = p.idle.unwrap();
        assert_eq!(idle.head, "Occupied");
        assert_eq!(
            idle.line,
            "It builds and buys nothing until Peace with the Mongols."
        );
        assert!(p.groups.is_empty() && p.now.is_none() && p.queue.is_empty());
    }

    /// Queued Walls say the city is under attack, and nothing from them on counts turns (`cityCards.ts`, #2868).
    #[test]
    fn queued_walls_under_attack_count_no_turns() {
        let (mut s, city) = session(Faction::Switzerland);
        let walls = ProductionItem::Building {
            building: BuildingKind::Walls,
        };
        let own = s.view.cities.iter_mut().find(|c| c.id == city).unwrap();
        let d = own.detail.as_deref_mut().unwrap();
        d.producing = Some(SPEARMAN);
        d.turns_to_complete = Some(3);
        d.production_queue = vec![walls, SPEARMAN];
        let mut offered = d.options.iter().find(|o| o.item == SCOUT).unwrap().clone();
        offered.item = walls;
        d.options.push(offered);
        let notes = |s: &ClientSession| {
            let rows = Ctx::new(&s.view, &s.plan, city).unwrap().rows_after();
            rows.into_iter().map(|r| r.note).collect::<Vec<_>>()
        };
        let before = notes(&s);
        assert!(before.iter().all(|n| n.starts_with("Done")), "{before:?}");
        let own = s.view.cities.iter_mut().find(|c| c.id == city).unwrap();
        own.detail.as_deref_mut().unwrap().walls_blocked = true;
        let after = notes(&s);
        assert_eq!(after[0], "Under attack");
        assert!(after[1].ends_with("once started"), "{after:?}");
    }

    /// Several queued Walls upgrades each say their level, and "Under attack" once (`cityCards.ts`).
    #[test]
    fn queued_walls_upgrades_say_their_level_and_the_attack_once() {
        let (mut s, city) = session(Faction::Switzerland);
        let own = s.view.cities.iter_mut().find(|c| c.id == city).unwrap();
        own.walls_upgrades = 1;
        let d = own.detail.as_deref_mut().unwrap();
        let mut offered = d.options.iter().find(|o| o.item == SCOUT).unwrap().clone();
        offered.item = UPGRADE_WALLS;
        d.options.push(offered);
        let mut notes = |producing, queue: &[ProductionItem], attacked| {
            let own = s.view.cities.iter_mut().find(|c| c.id == city).unwrap();
            let d = own.detail.as_deref_mut().unwrap();
            d.producing = Some(producing);
            d.turns_to_complete = Some(3);
            d.production_queue = queue.to_vec();
            d.walls_blocked = attacked;
            let rows = Ctx::new(&s.view, &s.plan, city).unwrap().rows_after();
            rows.into_iter().map(|r| r.note).collect::<Vec<_>>()
        };
        let two = [UPGRADE_WALLS, UPGRADE_WALLS];
        let calm = notes(SPEARMAN, &two, false);
        assert!(calm[0].starts_with("To +20% health · Done"), "{calm:?}");
        assert!(calm[1].starts_with("To +30% health · Done"), "{calm:?}");
        assert_eq!(
            notes(SPEARMAN, &two, true),
            ["To +20% health · Under attack", "To +30% health"]
        );
        // The build in progress says it, so no queued upgrade does.
        assert_eq!(
            notes(UPGRADE_WALLS, &two, true),
            ["To +30% health", "To +40% health"]
        );
        // One upgrade has nothing to be told apart from.
        assert_eq!(notes(SPEARMAN, &two[..1], true), ["Under attack"]);
    }

    /// The Walls upgrade being built says its level too, apart from `line`, which its details page shows alone.
    #[test]
    fn the_walls_upgrade_being_built_says_its_level_when_more_are_queued() {
        let (mut s, city) = session(Faction::Switzerland);
        let own = s.view.cities.iter_mut().find(|c| c.id == city).unwrap();
        own.walls_upgrades = 1;
        let mut now = |producing, queue: &[ProductionItem], attacked| {
            let own = s.view.cities.iter_mut().find(|c| c.id == city).unwrap();
            let d = own.detail.as_deref_mut().unwrap();
            d.producing = Some(producing);
            d.turns_to_complete = Some(3);
            d.production_queue = queue.to_vec();
            d.walls_blocked = attacked;
            Ctx::new(&s.view, &s.plan, city).unwrap().now().unwrap()
        };
        let level = Some("To +20% health");
        let calm = now(UPGRADE_WALLS, &[UPGRADE_WALLS], false);
        assert_eq!(calm.level.as_deref(), level);
        assert!(calm.line.starts_with("3 turns · "), "{}", calm.line);
        let attacked = now(UPGRADE_WALLS, &[UPGRADE_WALLS], true);
        assert_eq!(attacked.level.as_deref(), level);
        assert_eq!(attacked.line, "Under attack");
        // One upgrade, or another build before several, has no level to say.
        assert_eq!(now(UPGRADE_WALLS, &[SPEARMAN], false).level, None);
        let two = [UPGRADE_WALLS, UPGRADE_WALLS];
        assert_eq!(now(SPEARMAN, &two, false).level, None);
    }

    /// A waiting unit starts if there is room, and one with nowhere to stand says so; damaged Walls are repaired.
    #[test]
    fn a_waiting_unit_needs_room_and_damaged_walls_are_repaired() {
        let (mut s, city) = session(Faction::Switzerland);
        let own = s.view.cities.iter_mut().find(|c| c.id == city).unwrap();
        own.detail.as_deref_mut().unwrap().production_queue = vec![SPEARMAN];
        let c = Ctx::new(&s.view, &s.plan, city).unwrap();
        let now = c.now().unwrap();
        assert_eq!(
            (now.head, now.line.as_str()),
            ("Waiting", "Starts when the turn ends, if there is room.")
        );
        // Started, with nowhere to stand: it waits, and no row says it is being built.
        let own = s.view.cities.iter_mut().find(|c| c.id == city).unwrap();
        let d = own.detail.as_deref_mut().unwrap();
        d.producing = Some(SPEARMAN);
        d.production_stall = Some(ProductionStall::SpawnBlocked);
        let p = production_page(&s.view, &s.plan, city, None, None).unwrap();
        let now = p.now.unwrap();
        assert_eq!(
            (now.head, now.line.as_str()),
            ("Waiting", no_room(&SPEARMAN).unwrap())
        );
        assert_eq!(p.cards[p.current.unwrap()].state, BuildState::Held);

        let own = s.view.cities.iter_mut().find(|c| c.id == city).unwrap();
        (own.walls_upgrades, own.walls_hp, own.walls_max_hp) = (MAX_WALL_UPGRADES, 40, 150);
        let c = Ctx::new(&s.view, &s.plan, city).unwrap();
        assert!(c.name(&UPGRADE_WALLS).starts_with("Repair "));
        assert!(c.effect(&UPGRADE_WALLS).unwrap().ends_with(" to 150"));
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
                        if open.queue.is_some() {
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
        let mut setup = solo_setup(7, Faction::Switzerland);
        for p in setup.players.iter_mut().filter(|p| !p.is_human) {
            p.difficulty = legatum_core::AiDifficulty::Easy;
        }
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
        assert!(open.build.is_none(), "{open:?}");
        assert_eq!(open.queue.as_deref(), Some("+ Queue after Granary"));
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
        assert_eq!(open.queue, None);
        // The Mill can't pass its Granary, nor stay without it.
        for (m, index, item) in [("raise_build", 2, mill), ("remove_build", 1, granary)] {
            let snap = call(&mut s, json!({ "m": m, "index": index, "item": item }));
            assert!(snap.notice.unwrap().starts_with("Mill needs Granary"));
            assert_eq!(queue(&s, city), [SPEARMAN, granary, mill]);
        }
        // An idle city queues the pair too.
        call(
            &mut s,
            json!({ "m": "set_production_queue", "city": city, "queue": [] }),
        );
        let open = page(&mut s, json!({ "m": "open_build", "item": mill }));
        assert!(open.open.unwrap().queue.is_some());
        page(&mut s, json!({ "m": "queue_build", "item": mill }));
        assert_eq!(queue(&s, city), [granary, mill]);
    }

    /// Under a moment the page can't open; once its plates are put away, one tap each, it does.
    #[test]
    fn the_page_opens_once_the_moments_are_put_away() {
        let (mut s, city) = session(Faction::Switzerland);
        let open = json!({ "m": "open_production", "city": city });
        let mut met = Vec::new();
        let mut opened = 0;
        for _ in 0..60 {
            let snap = call(&mut s, json!({ "m": "end_turn" }));
            let Some(moment) = snap.moment else { continue };
            met.push(moment.kind);
            assert!(call(&mut s, open.clone()).production_page.is_none());
            for left in (0..=snap.moments_waiting).rev() {
                let snap = call(&mut s, json!({ "m": "dismiss_moment" }));
                assert_eq!(snap.moment.is_some(), left > 0);
            }
            // An empire that only ends its turns can lose the city, and its page with it.
            if !s
                .view
                .cities
                .iter()
                .any(|c| c.id == city && c.owner == s.view.me)
            {
                break;
            }
            assert!(call(&mut s, open.clone()).production_page.is_some());
            opened += 1;
        }
        assert!(opened > 0);
        assert!(!met.is_empty());
    }

    fn mill_tech() -> legatum_core::TechId {
        legatum_core::data::building_stats(BuildingKind::Mill)
            .requires
            .unwrap()
    }
}
