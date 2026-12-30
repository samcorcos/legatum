//! The in-game advisor's next step for the native screens: one decision from a Hard plan made for
//! this seat, why in one plain sentence, and the exact taps that make it, each naming the control
//! it rings. Mirrors the core of `app/src/ui/advisorModel.ts::advisorSuggestion` (the turn report
//! and how-to-win lessons, the turn's decisions in the order the turn asks for them, End turn) and
//! its `advisorWhy` reasons, worded for the native controls: taps on the map, the turn button in
//! the dock's bottom-right slot, the research button at the top, the city page and the pickers.
//!
//! Not ported yet (the web still teaches them): strategy tips (`advisorTips.ts`), optional
//! lessons (`advisorDiscovery.ts`) other than promotion, the new-era card, supporting a city,
//! occupation locks, barbarian guns, research queues, and orders the card has no steps for
//! (pillage, disband, auto-fire, automation): for those the advisor falls back to the plain
//! "Give your unit an order" step, as the web does for an order it cannot teach.
//!
//! The plan is the caller's (the native session asks the Hard brain for this seat, as the web's
//! `advisor_orders` does), so this stays a pure function of what is on screen.

use crate::pickers::{item_name, on_held_tile, unit_name};
use crate::plan::{Decision, pending_decisions, research_chosen, unit_action, wonder_elsewhere};
use crate::rel::team_of;
use legatum_core::data::{attacks_in_melee, building_stats_for};
use legatum_core::view::{CityView, PlayerView, UnitView};
use legatum_core::{
    BuildingKind, CityId, Faction, Hex, IndustryProject, Order, PlayerId, ProductionItem, TechId,
    UnitId, UnitKind,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Routine steps (moving a unit, Sleep, Skip, End turn) are taught until the player has done each
/// on this many different turns (TS `PRACTICE_TURNS`; user, 2026-11-25).
pub const PRACTICE_TURNS: u32 = 3;

/// A routine the advisor stops teaching once practised (TS `PracticeKind`, less what the native
/// screens cannot do yet).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PracticeKind {
    Move,
    Fortify,
    Skip,
    Explore,
    EndTurn,
}

/// What the advisor remembers between turns and games: on or off, the lessons acknowledged and
/// the routines practised (TS `AdvisorPreferences`). The native app keeps it on the phone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AdvisorMemory {
    pub enabled: bool,
    pub seen: Vec<String>,
    pub practice: BTreeMap<PracticeKind, u32>,
}

impl Default for AdvisorMemory {
    fn default() -> Self {
        AdvisorMemory {
            enabled: true,
            seen: Vec::new(),
            practice: BTreeMap::new(),
        }
    }
}

impl AdvisorMemory {
    pub fn learned(&self, kind: Option<PracticeKind>) -> bool {
        kind.is_some_and(|k| self.practice.get(&k).copied().unwrap_or(0) >= PRACTICE_TURNS)
    }

    pub fn mark_seen(&mut self, id: &str) {
        if !self.seen.iter().any(|s| s == id) {
            self.seen.push(id.to_owned());
        }
    }

    /// Count each routine in `kinds` once for a turn (TS `practise`).
    pub fn practise(&mut self, kinds: &[PracticeKind]) {
        let mut done: Vec<PracticeKind> = Vec::new();
        for &k in kinds {
            if done.contains(&k) {
                continue;
            }
            done.push(k);
            let n = self.practice.entry(k).or_insert(0);
            *n = (*n + 1).min(PRACTICE_TURNS);
        }
    }

    pub fn seen(&self, id: &str) -> bool {
        self.seen.iter().any(|s| s == id)
    }
}

/// A control the advisor rings on the native screens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Control {
    /// The turn button, bottom right ("Choose production", "End turn").
    Turn,
    /// The research button on the top bar.
    Research,
    /// The turn's number, bottom left: it opens This turn.
    ThisTurn,
    /// A technology on the Research page (`value`: the technology).
    Tech,
    /// The Research button of the technology whose details are open.
    StartResearch,
    /// Build, in a build's details on the Production page.
    StartBuild,
    /// A row of the Production page (`value`: the item).
    Build,
    /// The city page's Choose production / Change production, bottom right.
    ChangeProduction,
    /// The unit tray's Found city.
    Found,
    /// The unit tray's Fortify (a unit that fortifies, `can_fortify`) or Sleep.
    Sleep,
    /// The unit tray's Explore (or More, then Explore, when the tray has no room for it).
    Explore,
    /// The unit tray's Heal (or under More).
    Heal,
    /// The unit tray's Ranged Attack, which previews a shot at the nearest target.
    Aim,
    /// The unit tray's Upgrade (or under More).
    Upgrade,
    /// The forecast strip's Move or Attack.
    Confirm,
}

/// Where a step points: a tile on the map, or a control.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AdvisorTarget {
    Tile {
        hex: Hex,
    },
    Control {
        name: Control,
        /// The picker row's item, for `Tech` and `Build`.
        #[serde(skip_serializing_if = "Option::is_none")]
        value: Option<serde_json::Value>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AdvisorStep {
    pub instruction: String,
    pub target: Option<AdvisorTarget>,
}

/// One piece of advice (TS `Suggestion`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Suggestion {
    pub id: String,
    pub title: String,
    pub why: String,
    /// A quieter line on how a rule works, shown with the first step only.
    pub detail: Option<String>,
    pub steps: Vec<AdvisorStep>,
    /// The step the screen is on.
    pub current: usize,
    /// A lesson the player acknowledges (Got it) rather than a decision to make (Not now).
    pub acknowledge: bool,
}

/// What is in the player's hand on the native screens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Screen {
    pub selected_unit: Option<UnitId>,
    /// Your city's page is open.
    pub city_page: Option<CityId>,
    /// The Production page is open for this city.
    pub production_picker: Option<CityId>,
    pub research_picker: bool,
    /// The technology whose details the Research page shows.
    pub tech_open: Option<TechId>,
    /// The build whose details the Production page shows.
    pub build_open: Option<ProductionItem>,
    pub report_open: bool,
    /// The victory race or a rival's page is open: none of the advisor's steps can be done there.
    pub rivals_open: bool,
    /// The Declare War page is open: the player answers it first.
    pub war_prompt: bool,
    /// A previewed move or attack, waiting for a second tap or its button.
    pub preview: Option<(UnitId, Hex)>,
}

/// The same build, on any tile: the player may move the advised one to another.
fn same_build(a: ProductionItem, b: ProductionItem) -> bool {
    use ProductionItem::{Improvement, Wonder};
    match (a, b) {
        (Wonder { building: a, .. }, Wonder { building: b, .. }) => a == b,
        (Improvement { improvement: a, .. }, Improvement { improvement: b, .. }) => a == b,
        _ => a == b,
    }
}

impl Screen {
    fn picker_open(&self) -> bool {
        self.research_picker || self.production_picker.is_some()
    }
}

/// Everything the advisor reads.
pub struct AdvisorInput<'a> {
    pub view: &'a PlayerView,
    /// This turn's pending orders the core accepts.
    pub orders: &'a [Order],
    /// The Hard plan for this seat this turn; None while it is being worked out.
    pub plan: Option<&'a [Order]>,
    pub screen: Screen,
    pub memory: &'a AdvisorMemory,
    /// Suggestions put off with Not now this turn.
    pub skipped: &'a [String],
    /// Decisions the screens add to the core's (the native turn button's "Aircraft ready"): never taught, but while
    /// one waits the turn is not over, so the advisor never says End turn.
    pub extra: &'a [Decision],
}

const RESEARCH_FALLBACK: &str = "Research gives your empire new choices.";
const PAN_HINT: &str = "Drag to move the map. Pinch to zoom.";
/// A target with no name of its own.
const RINGED_TILE: &str = "the tile the advisor rings";

/// "tap the Archer again": the second tap on a previewed target. By then the ring is on the strip's button.
fn tap_again(target: &str) -> String {
    let target = if target == RINGED_TILE {
        "that tile"
    } else {
        target
    };
    format!("tap {target} again")
}

fn tile(hex: Hex) -> Option<AdvisorTarget> {
    Some(AdvisorTarget::Tile { hex })
}

fn control(name: Control) -> Option<AdvisorTarget> {
    Some(AdvisorTarget::Control { name, value: None })
}

fn control_value(name: Control, value: impl Serialize) -> Option<AdvisorTarget> {
    Some(AdvisorTarget::Control {
        name,
        value: serde_json::to_value(value).ok(),
    })
}

fn step(instruction: impl Into<String>, target: Option<AdvisorTarget>) -> AdvisorStep {
    AdvisorStep {
        instruction: instruction.into(),
        target,
    }
}

fn faction(view: &PlayerView) -> Faction {
    view.players
        .iter()
        .find(|p| p.id == view.me)
        .map_or(Faction::Switzerland, |p| p.faction)
}

fn own_cities(view: &PlayerView) -> impl Iterator<Item = &CityView> {
    view.cities.iter().filter(move |c| c.owner == view.me)
}

fn own_units(view: &PlayerView) -> impl Iterator<Item = &UnitView> {
    view.units.iter().filter(move |u| u.owner == view.me)
}

/// TS `otherSide`: an owner outside the viewer's team (barbarians included).
fn other_side(view: &PlayerView, owner: PlayerId) -> bool {
    owner != view.me && team_of(view, owner) != Some(view.team)
}

fn threat(view: &PlayerView, owner: PlayerId) -> bool {
    view.is_threat(view.me, owner)
}

fn is_score_game(view: &PlayerView) -> bool {
    view.players.iter().any(|p| !p.score.is_empty())
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The unit's name as its owner fields it, with its city when two of yours share the name.
fn unit_label(view: &PlayerView, unit: &UnitView) -> String {
    let base = unit_name(view, unit.owner, unit.kind);
    let same = own_units(view)
        .filter(|u| unit_name(view, u.owner, u.kind) == base)
        .count();
    if same > 1
        && let Some(city) = view.cities.iter().find(|c| c.pos == unit.pos)
    {
        return format!("{base} in {}", city.name);
    }
    base.to_owned()
}

/// The routine an order practises, or None for advice worth showing every time (TS `practiceKind`).
pub fn practice_kind(order: Option<&Order>, view: &PlayerView) -> Option<PracticeKind> {
    let Some(order) = order else {
        return Some(PracticeKind::Move);
    };
    match order {
        Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. } => {
            let u = view.units.iter().find(|u| u.id == *unit)?;
            if u.kind == UnitKind::Settler {
                return None;
            }
            let attack = view
                .units
                .iter()
                .any(|e| e.pos == *to && other_side(view, e.owner))
                || view
                    .cities
                    .iter()
                    .any(|c| c.pos == *to && other_side(view, c.owner));
            (!attack && supported_city(view, u, *to).is_none()).then_some(PracticeKind::Move)
        }
        Order::SleepUnit { .. } => Some(PracticeKind::Fortify),
        Order::SkipUnit { .. } => Some(PracticeKind::Skip),
        Order::SetAutomation {
            automation: Some(legatum_core::Automation::Explore),
            ..
        } => Some(PracticeKind::Explore),
        _ => None,
    }
}

/// The routines a turn's orders practised, End turn included.
pub fn practised(view: &PlayerView, orders: &[Order]) -> Vec<PracticeKind> {
    let mut kinds: Vec<PracticeKind> = orders
        .iter()
        .filter_map(|o| practice_kind(Some(o), view))
        .collect();
    kinds.push(PracticeKind::EndTurn);
    kinds
}

/// TS `supportedCity`: the own city a melee move into supports while an enemy is within 2 tiles.
fn supported_city<'v>(view: &'v PlayerView, unit: &UnitView, to: Hex) -> Option<&'v CityView> {
    if !unit.military || !attacks_in_melee(unit.kind) || unit.pos == to {
        return None;
    }
    let city = view
        .cities
        .iter()
        .find(|c| c.owner == view.me && c.pos == to)?;
    let held = view
        .units
        .iter()
        .any(|u| u.owner == view.me && u.military && u.id != unit.id && u.pos == to);
    let enemy = view.units.iter().any(|u| {
        u.military && threat(view, u.owner) && other_side(view, u.owner) && u.pos.distance(to) <= 2
    });
    (held && enemy).then_some(city)
}

/// TS `canUnitFortify`: Sleep fortifies a military unit, except a Scout or one on Coast. The native tray
/// names the order by it: Fortify when it fortifies, Sleep otherwise.
pub fn can_fortify(view: &PlayerView, unit: &UnitView) -> bool {
    unit.military
        && unit.kind != UnitKind::Scout
        && view
            .tile(unit.pos)
            .is_none_or(|t| t.terrain.is_none_or(|t| t.is_land()))
}

/// TS `opensWar`: a planned move into the land of a team the same plan declares War on this turn.
fn opens_war(view: &PlayerView, plan: &[Order], order: &Order) -> bool {
    let to = match order {
        Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. } => *to,
        _ => return false,
    };
    let Some(owner) = view.tile(to).and_then(|t| t.owner) else {
        return false;
    };
    let Some(team) = team_of(view, owner) else {
        return false;
    };
    !crate::intent::peaceful_at(view, to)
        && plan
            .iter()
            .any(|o| matches!(o, Order::DeclareWar { against, .. } if *against == team))
}

/// The technologies the Hard planner favours under threat (`crates/ai/src/research.rs::is_military_tech`).
fn defence_tech(tech: TechId) -> bool {
    use TechId::*;
    matches!(
        tech,
        Masonry
            | Mathematics
            | Feudalism
            | Machinery
            | Chivalry
            | Gunpowder
            | PikeAndShot
            | Metallurgy
            | MilitaryEngineering
            | Rifling
            | MilitaryScience
            | Cannonry
            | ReplaceableParts
            | Combustion
            | Automobile
            | Steel
            | Flight
            | Robotics
            | StealthTechnology
    )
}

fn yield_gain(y: &legatum_core::Yields) -> Option<(i32, &'static str)> {
    [
        (y.food, "Food"),
        (y.production, "Production"),
        (y.gold, "Gold"),
        (y.science, "Science"),
    ]
    .into_iter()
    .find(|(n, _)| *n > 0)
}

/// What a building with no yield does for `city`, in one short sentence.
fn building_effect(building: BuildingKind, name: &str, city: &str) -> String {
    match building {
        // Only walled cities fire (rules: air.md, Walls).
        BuildingKind::Walls => format!("With {name}, {city} fires on nearby enemies."),
        BuildingKind::AirDefence => format!("{name} stops air strikes on {city}."),
        b if legatum_core::data::building_stats(b).city_strength > 0 => {
            format!("{name} makes {city} harder to take.")
        }
        _ => format!("{name} helps {city}."),
    }
}

/// What a tile improvement adds, from the city's preview of the tile it would build on.
fn improvement_effect(city: &CityView, item: &ProductionItem, name: &str) -> String {
    let gain = city.detail.as_ref().and_then(|d| {
        d.options
            .iter()
            .find(|o| o.item == *item)
            .and_then(|o| o.improvement.as_ref())
            .and_then(|i| yield_gain(&i.gain))
    });
    match gain {
        Some((n, y)) => format!("{name} adds +{n} {y} on a tile near {}.", city.name),
        None => format!("{name} improves a tile near {}.", city.name),
    }
}

/// TS `researchWhy`: why the Hard plan researches `tech`, from what the view shows.
pub fn research_why(view: &PlayerView, tech: TechId) -> String {
    let name = legatum_core::data::tech_name_in(view.rule_experiments, tech);
    let unlocks: Vec<&legatum_core::research::TechUnlock> = view
        .research
        .unlocks
        .iter()
        .filter(|u| u.tech == tech)
        .collect();
    let military = defence_tech(tech)
        .then(|| {
            unlocks.iter().find(|u| {
                matches!(u.item, ProductionItem::Unit { .. })
                    || matches!(
                        u.item,
                        ProductionItem::Building {
                            building: BuildingKind::Walls
                        }
                    )
            })
        })
        .flatten();
    if let Some(unlock) = military {
        let army = |p: PlayerId| {
            view.players
                .iter()
                .find(|x| x.id == p)
                .map_or(0, |x| x.army)
        };
        let near_army = view.units.iter().any(|u| {
            u.military
                && other_side(view, u.owner)
                && own_cities(view).any(|c| c.pos.distance(u.pos) <= 6)
                && (threat(view, u.owner) || army(u.owner) > army(view.me))
        });
        let ahead = view.players.iter().any(|p| {
            p.alive
                && other_side(view, p.id)
                && p.era > view.research.era + 1
                && view.cities.iter().any(|c| {
                    c.owner == p.id && own_cities(view).any(|own| c.pos.distance(own.pos) <= 12)
                })
        });
        if near_army || ahead {
            let lead = if near_army {
                "A foreign military unit is near one of your cities"
            } else {
                "A rival is ahead in research"
            };
            return format!("{lead}: {name} unlocks {}.", unlock.name);
        }
    }
    if view.rule_experiments.industry {
        match tech {
            TechId::Semiconductors => return "Semiconductors reveals Silicon and unlocks Chip Fabs for your advanced units.".into(),
            TechId::NuclearFission => return "Nuclear Fission saves 1 Oil per Chip Fab batch. Machines still need Oil.".into(),
            _ => {}
        }
    }
    if let Some(resource) = legatum_core::resources::Resource::STRATEGIC
        .iter()
        .find(|r| legatum_core::resources::revealed_by(view.rule_experiments, **r) == Some(tech))
    {
        return format!(
            "{name} shows {} on the map.",
            legatum_core::resources::name(*resource)
        );
    }
    if tech == legatum_core::data::EMBARK_TECH {
        return format!("{name} lets your land units cross Coast tiles.");
    }
    // Explain technologies whose benefits are passive.
    match tech {
        TechId::ScientificMethod => {
            return format!("{name} adds 10% Science in cities with a University.");
        }
        TechId::Penicillin => return format!("{name} helps your resting land units heal faster."),
        _ => {}
    }
    let Some(unlock) = unlocks.first() else {
        return RESEARCH_FALLBACK.into();
    };
    match yield_gain(&unlock.yields) {
        Some((n, y)) => format!("{name} unlocks the {}: +{n} {y} in a city.", unlock.name),
        None => format!("{name} unlocks the {}.", unlock.name),
    }
}

/// TS `advisorWhy` for a production choice.
pub fn production_why(view: &PlayerView, city: &CityView, item: Option<&ProductionItem>) -> String {
    let Some(item) = item else {
        return format!("{} needs something to build.", city.name);
    };
    let f = faction(view);
    match *item {
        ProductionItem::Project {
            project: IndustryProject::Grow,
        } => format!("{} uses its surplus Food to grow.", city.name),
        ProductionItem::Unit {
            unit: UnitKind::Settler,
        } => "A Settler founds a new city, and more cities grow your empire.".into(),
        ProductionItem::Unit {
            unit: UnitKind::Scout,
        } => "A Scout can find city sites, ruins and rivals.".into(),
        ProductionItem::Unit { .. } => {
            let near = view
                .units
                .iter()
                .any(|u| u.military && threat(view, u.owner) && u.pos.distance(city.pos) <= 6);
            if near {
                return format!(
                    "Enemy units are near {}. A military unit can defend it.",
                    city.name
                );
            }
            let units = own_units(view).filter(|u| u.military).count();
            let cities = own_cities(view).count();
            if units == 0 {
                return format!("You have no military units guarding {}.", city.name);
            }
            format!(
                "You have {} for {}.",
                plural(units, "military unit", "military units"),
                plural(cities, "city", "cities")
            )
        }
        ProductionItem::Building { building } => {
            let walls = item_name(
                &ProductionItem::Building {
                    building: BuildingKind::Walls,
                },
                Some(f),
            );
            let blocked = city.detail.as_ref().is_some_and(|d| d.walls_blocked);
            let work = match building {
                BuildingKind::Walls | BuildingKind::UpgradeWalls => Some(walls.clone()),
                BuildingKind::WallsOfConstantinople => Some(item_name(item, Some(f))),
                _ => None,
            };
            if let Some(work) = work.filter(|_| blocked) {
                return format!(
                    "No {work} work can finish while {} is under attack. The build waits.",
                    city.name
                );
            }
            if building == BuildingKind::UpgradeWalls {
                return if city.walls_hp < city.walls_max_hp {
                    format!(
                        "This build repairs {}'s damaged {walls} right away.",
                        city.name
                    )
                } else {
                    format!(
                        "Upgrade {walls} adds +10% health to {}'s {walls}.",
                        city.name
                    )
                };
            }
            let name = item_name(item, Some(f));
            match yield_gain(&building_stats_for(f, building).yields) {
                Some((n, y)) => format!("{name} adds {n} {y} in {}.", city.name),
                None => building_effect(building, &name, &city.name),
            }
        }
        ProductionItem::Improvement { .. } => {
            let name = item_name(item, Some(f));
            let repair = city.detail.as_ref().is_some_and(|d| {
                d.options
                    .iter()
                    .any(|o| o.item == *item && o.improvement.as_ref().is_some_and(|i| i.repair))
            });
            if repair {
                format!("Repair the pillaged {name} at half cost to restore its tile bonus.")
            } else {
                improvement_effect(city, item, &name)
            }
        }
        _ => format!(
            "{} can put its {} to work.",
            city.name,
            crate::city::cost_yield(Some(f))
        ),
    }
}

/// TS `advisorWhy` for a unit's move (an attack without the forecast's odds, which the native
/// forecast strip shows itself).
fn move_why(view: &PlayerView, unit: &UnitView, at: Hex) -> String {
    let enemy_city = view
        .cities
        .iter()
        .find(|c| c.pos == at && other_side(view, c.owner));
    let enemy = view
        .units
        .iter()
        .any(|u| u.pos == at && other_side(view, u.owner));
    // An empty city at 0 health is taken by walking in (rules 141).
    if let Some(c) = enemy_city.filter(|c| c.hp <= 0 && !enemy) {
        return format!("Walking in takes {}.", c.name);
    }
    if enemy_city.is_some() || enemy {
        return format!(
            "This attacks {}.",
            enemy_city.map_or("an enemy unit", |c| c.name.as_str())
        );
    }
    if let Some(city) = supported_city(view, unit, at) {
        return format!(
            "Support {}: your {} stays beside it, shares its damage and fights back.",
            city.name,
            unit_name(view, unit.owner, unit.kind)
        );
    }
    match unit.kind {
        UnitKind::Settler => return "This is a good place for a city.".into(),
        UnitKind::Scout => return "Exploring finds city sites, ruins and rivals.".into(),
        _ => {}
    }
    // In sight and empty: a camp only remembered may have its guard.
    if unit.military && crate::unit_orders::empty_camp_at(view, at) {
        return "Walking in clears the barbarian camp.".into();
    }
    let home = own_cities(view).min_by_key(|c| c.pos.distance(at));
    if let Some(home) = home {
        let danger = view
            .units
            .iter()
            .any(|u| u.military && threat(view, u.owner) && u.pos.distance(home.pos) <= 6);
        if home.pos.distance(at) <= 2 && danger {
            return format!("Guard {}: enemy units are near.", home.name);
        }
        return format!("Keeps it near {}.", home.name);
    }
    "Move to explore or protect your empire.".into()
}

/// The turn's first decision is this one: the turn button reads it and goes to it.
fn first_decision(decisions: &[Decision], d: &Decision) -> bool {
    decisions.first() == Some(d)
}

/// The current selection, as the tile cycle sees it.
fn selection(input: &AdvisorInput) -> Option<crate::cycle::CycleEntry> {
    use crate::cycle::CycleEntry;
    let screen = input.screen;
    screen
        .selected_unit
        .map(CycleEntry::Unit)
        .or(screen.city_page.map(CycleEntry::City))
}

/// "Tap {what}", counting the taps the tile cycle needs (`crate::cycle`; TS `openCityStep`): on a
/// shared tile a unit standing first is selected first.
fn tap_step(
    input: &AdvisorInput,
    what: &str,
    at: Hex,
    entry: crate::cycle::CycleEntry,
) -> AdvisorStep {
    use crate::cycle::{taps_to, tile_cycle};
    let current = selection(input);
    let n = taps_to(input.view, at, current, entry);
    let on_tile = current.is_some_and(|c| tile_cycle(input.view, at).contains(&c));
    let instruction = match (on_tile, n) {
        // Already selected (0): the step is done, and its plain wording stands.
        (true, 0) | (false, 0 | 1) => format!("Tap {what}."),
        (true, 1) => format!("Tap {what} again."),
        (true, 2) => format!("Tap {what} twice more."),
        (true, n) => format!("Tap {what} {n} more times."),
        (false, 2) => format!("Tap {what} twice."),
        (false, n) => format!("Tap {what} {n} times."),
    };
    step(instruction, tile(at))
}

/// The step that opens a city from the map: a unit standing in the city is selected first.
fn open_city_step(input: &AdvisorInput, city: &CityView) -> AdvisorStep {
    tap_step(
        input,
        &city.name,
        city.pos,
        crate::cycle::CycleEntry::City(city.id),
    )
}

fn city_suggestion(
    input: &AdvisorInput,
    decisions: &[Decision],
    decision: &Decision,
    city: &CityView,
    item: Option<&ProductionItem>,
) -> Suggestion {
    let view = input.view;
    let f = faction(view);
    let name = item.map(|i| item_name(i, Some(f)));
    let grow = matches!(
        item,
        Some(ProductionItem::Project {
            project: IndustryProject::Grow
        })
    );
    let repair = item.is_some_and(|i| {
        matches!(i, ProductionItem::Improvement { .. })
            && city.detail.as_ref().is_some_and(|d| {
                d.options
                    .iter()
                    .any(|o| o.item == *i && o.improvement.as_ref().is_some_and(|x| x.repair))
            })
    });
    let verb = if repair { "Repair" } else { "Build" };
    let idle = city.detail.as_ref().is_none_or(|d| d.producing.is_none());
    let page_button = if idle {
        "Choose production"
    } else {
        "Change production"
    };
    let pick = match &name {
        Some(n) => step(format!("Tap {n}."), control_value(Control::Build, item)),
        None => step("Choose a unit or building to build.", None),
    };
    let screen = input.screen;
    // From the map: the turn button goes straight to the city's picker when it is the first
    // decision; otherwise the city's own page leads there.
    let (steps, current) = if screen.production_picker == Some(city.id) {
        let open = if screen.city_page == Some(city.id) {
            open_city_step(input, city)
        } else {
            step("Tap Choose production.", control(Control::Turn))
        };
        (vec![open, pick], 1)
    } else if screen.city_page == Some(city.id) {
        (
            vec![
                open_city_step(input, city),
                step(
                    format!("Tap {page_button}."),
                    control(Control::ChangeProduction),
                ),
                pick,
            ],
            1,
        )
    } else if first_decision(decisions, decision) {
        (
            vec![step("Tap Choose production.", control(Control::Turn)), pick],
            0,
        )
    } else {
        (
            vec![
                open_city_step(input, city),
                step(
                    format!("Tap {page_button}."),
                    control(Control::ChangeProduction),
                ),
                pick,
            ],
            0,
        )
    };
    let (mut steps, mut current) = (steps, current);
    if item.is_some() {
        steps.push(step("Tap Build.", control(Control::StartBuild)));
        if screen.production_picker == Some(city.id) && screen.build_open.is_some() {
            current = steps.len() - 1;
        }
    }
    let title = match (&name, grow) {
        (_, true) => format!("Grow {}", city.name),
        (Some(n), _) => format!("{verb} {n} in {}", city.name),
        (None, _) => format!("Choose a build in {}", city.name),
    };
    Suggestion {
        id: format!("city:{}", city.id.0),
        title,
        why: production_why(view, city, item),
        detail: None,
        steps,
        current,
        acknowledge: false,
    }
}

fn research_suggestion(
    input: &AdvisorInput,
    decisions: &[Decision],
    decision: &Decision,
    planned: Option<TechId>,
) -> Suggestion {
    let view = input.view;
    let tech = planned.filter(|t| view.research.available.iter().any(|o| o.tech == *t));
    let open = if first_decision(decisions, decision) {
        step("Tap Choose research.", control(Control::Turn))
    } else {
        step(
            "Tap the round research button at the top.",
            control(Control::Research),
        )
    };
    let pick = match tech {
        Some(t) => step(
            format!(
                "Tap {}.",
                legatum_core::data::tech_name_in(view.rule_experiments, t)
            ),
            control_value(Control::Tech, t),
        ),
        None => step("Choose a technology.", None),
    };
    let mut steps = vec![open, pick];
    if tech.is_some() {
        steps.push(step("Tap Research.", control(Control::StartResearch)));
    }
    Suggestion {
        id: "research".into(),
        title: tech.map_or_else(
            || "Choose research".into(),
            |t| {
                format!(
                    "Research {}",
                    legatum_core::data::tech_name_in(view.rule_experiments, t)
                )
            },
        ),
        why: tech.map_or_else(|| RESEARCH_FALLBACK.into(), |t| research_why(view, t)),
        detail: None,
        steps,
        current: match input.screen {
            Screen {
                research_picker: false,
                ..
            } => 0,
            Screen {
                tech_open: None, ..
            } => 1,
            _ => 2,
        },
        acknowledge: false,
    }
}

fn unit_suggestion(
    input: &AdvisorInput,
    unit: &UnitView,
    order: Option<&Order>,
) -> Option<Suggestion> {
    let view = input.view;
    // Walled-city fire destroys this unit before anyone moves (#1632 item 22).
    if crate::doomed::city_fire_is_lethal(view, unit) {
        return None;
    }
    let name = unit_label(view, unit);
    let first = tap_step(
        input,
        &format!("your {name}"),
        unit.pos,
        crate::cycle::CycleEntry::Unit(unit.id),
    );
    let in_hand = input.screen.selected_unit == Some(unit.id);
    let base = |title: String, why: String, rest: Vec<AdvisorStep>, current: usize| Suggestion {
        id: format!("unit:{}", unit.id.0),
        title,
        why,
        detail: None,
        steps: std::iter::once(first.clone()).chain(rest).collect(),
        current,
        acknowledge: false,
    };
    let current = usize::from(in_hand);
    // `at`: where the Hard plan sends it, when the taps can't (a tile your own unit holds).
    let idle = |why: String, at: Option<Hex>| {
        if unit.kind == UnitKind::Settler {
            let why = if is_score_game(view) {
                format!(
                    "Each city scores {}, and each building in it {}. Found yours early.",
                    legatum_core::scoring::SCORE_PER_CITY,
                    legatum_core::scoring::SCORE_PER_BUILDING
                )
            } else {
                "A Settler founds a new city, and more cities grow your empire.".into()
            };
            return base(
                format!("Move your {name} to a city site"),
                why,
                vec![match at {
                    Some(at) => step(
                        "Move it to the tile the advisor rings, then found.",
                        tile(at),
                    ),
                    None => step("Move it to a city site, then found.", None),
                }],
                current,
            );
        }
        base(
            format!("Give your {name} an order"),
            why,
            vec![step(
                if can_fortify(view, unit) {
                    "Tap Fortify or Skip turn, or move it."
                } else {
                    "Tap Sleep or Skip turn, or move it."
                },
                control(Control::Sleep),
            )],
            current,
        )
    };
    let Some(order) = order else {
        return Some(idle("Each unit needs an order this turn.".into(), None));
    };
    match order {
        // A tap there would select your own unit or city instead (the native screens have no Move
        // mode yet): the plain step.
        Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. }
            if !matches!(
                crate::intent::pointer_intent(
                    view,
                    Some(unit),
                    *to,
                    crate::intent::TapMode::Normal
                ),
                crate::intent::PointerIntent::Move | crate::intent::PointerIntent::Attack
            ) =>
        {
            Some(idle(
                "Each unit needs an order this turn.".into(),
                Some(*to),
            ))
        }
        Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. } => {
            let at = *to;
            let enemy = view
                .units
                .iter()
                .find(|u| u.pos == at && other_side(view, u.owner));
            let city = view
                .cities
                .iter()
                .find(|c| c.pos == at && other_side(view, c.owner));
            let attack = enemy.is_some() || city.is_some();
            let target = match (city, enemy) {
                (Some(c), _) => c.name.clone(),
                (None, Some(e)) => format!("the {}", unit_name(view, e.owner, e.kind)),
                _ => RINGED_TILE.into(),
            };
            let why = move_why(view, unit, at);
            let supported = (!attack).then(|| supported_city(view, unit, at)).flatten();
            let title = match supported {
                Some(c) => format!("Support {} with your {name}", c.name),
                None if attack => format!("Attack with your {name}"),
                None => format!("Move your {name}"),
            };
            // The forecast strip is open on this very move: its button (or a second tap) gives it.
            if input.screen.preview == Some((unit.id, at)) {
                let button = if attack { "Attack" } else { "Move" };
                return Some(base(
                    title,
                    why,
                    vec![
                        step(format!("Tap {target}."), tile(at)),
                        step(
                            format!("Tap {button}, or {}.", tap_again(&target)),
                            control(Control::Confirm),
                        ),
                    ],
                    2,
                ));
            }
            Some(base(
                title,
                why,
                vec![step(
                    if attack {
                        format!("Tap {target} twice.")
                    } else {
                        format!("Tap twice on {target}.")
                    },
                    tile(at),
                )],
                current,
            ))
        }
        // The tray's Heal: it sleeps until healed.
        Order::SleepUnit {
            until_healed: true, ..
        } => Some(base(
            format!("Heal your {name}"),
            "Healing keeps it in place until it is back to full health.".into(),
            vec![step("Tap Heal.", control(Control::Heal))],
            current,
        )),
        // The tray names it Fortify when it fortifies (`can_fortify`), Sleep for any other.
        Order::SleepUnit { .. } if can_fortify(view, unit) => Some(base(
            format!("Fortify your {name}"),
            "Fortifying keeps it in place: it defends better and heals.".into(),
            vec![step("Tap Fortify.", control(Control::Sleep))],
            current,
        )),
        Order::SleepUnit { .. } => Some(base(
            format!("Put your {name} to sleep"),
            "Sleeping keeps this unit in place. A nearby enemy can wake it.".into(),
            vec![step("Tap Sleep.", control(Control::Sleep))],
            current,
        )),
        Order::UpgradeUnit { .. } => Some(base(
            format!("Upgrade your {name}"),
            "An upgrade turns it into the newer unit of its line, for Gold.".into(),
            vec![step("Tap Upgrade.", control(Control::Upgrade))],
            current,
        )),
        // A shot: tap the target, then the forecast strip's Ranged Attack (or the target again).
        Order::RangedAttack { target: at, .. } => {
            let at = *at;
            let target = match (
                view.cities
                    .iter()
                    .find(|c| c.pos == at && other_side(view, c.owner)),
                view.units
                    .iter()
                    .find(|u| u.pos == at && other_side(view, u.owner)),
            ) {
                (Some(c), _) => c.name.clone(),
                (None, Some(e)) => format!("the {}", unit_name(view, e.owner, e.kind)),
                _ => RINGED_TILE.into(),
            };
            let title = format!("Fire with your {name}");
            let why = "A ranged attack hits without moving and takes no damage back.".to_string();
            // The orb previews the nearest target; another one is aimed at with a tap on it.
            let aimed = input.screen.preview.filter(|(u, _)| *u == unit.id);
            if aimed.is_some_and(|(_, t)| t != at) {
                return Some(base(
                    title,
                    why,
                    vec![step(format!("Tap {target}."), tile(at))],
                    current,
                ));
            }
            if aimed.is_some() {
                return Some(base(
                    title,
                    why,
                    vec![
                        step(format!("Tap {target}."), tile(at)),
                        step(
                            format!("Tap Ranged Attack, or {}.", tap_again(&target)),
                            control(Control::Confirm),
                        ),
                    ],
                    2,
                ));
            }
            Some(base(
                title,
                why,
                vec![step("Tap Ranged Attack.", control(Control::Aim))],
                current,
            ))
        }
        Order::FoundCity { .. } => Some(base(
            "Found a new city".into(),
            "A new city gives your empire more room to grow.".into(),
            vec![step("Tap Found city.", control(Control::Found))],
            current,
        )),
        Order::SetAutomation {
            automation: Some(legatum_core::Automation::Explore),
            ..
        } => Some(base(
            format!("Explore with your {name}"),
            "Exploring finds city sites, ruins and rivals.".into(),
            vec![step("Tap Explore.", control(Control::Explore))],
            current,
        )),
        // Orders the advisor does not teach (Pillage, Disband, Auto-fire, Siege, a stop on a route):
        // the plain step.
        _ => Some(idle("Each unit needs an order this turn.".into(), None)),
    }
}

/// The early lesson on winning (TS `howToWin`), with no Victory race on the native screens yet.
pub fn how_to_win(view: &PlayerView) -> Suggestion {
    let mine = view.standings.iter().find(|s| s.team == view.team);
    let target = mine.map_or(10, |s| s.target);
    let hold = legatum_core::data::VP_HOLD_TURNS;
    let team = if mine.is_some_and(|s| s.members.len() > 1) {
        " with your team"
    } else {
        ""
    };
    if is_score_game(view) {
        return Suggestion {
            id: "howToWin".into(),
            title: "How to win".into(),
            why: "Cities, buildings, technologies and population all score.".into(),
            detail: None,
            steps: vec![step(
                format!(
                    "Highest score after turn {} wins.",
                    view.turn_limit.unwrap_or(legatum_core::blitz::TURN_LIMIT)
                ),
                None,
            )],
            current: 0,
            acknowledge: true,
        };
    }
    Suggestion {
        id: "howToWin".into(),
        title: "How to win".into(),
        why: format!(
            "Get {target} victory points (VP){team} and keep them for {hold} turns. If nobody does by turn {}, the most VP then wins. Score VP by completing missions and taking rival capitals.",
            view.turn_limit
                .unwrap_or(legatum_core::data::DEFAULT_TURN_LIMIT)
        ),
        detail: None,
        steps: vec![step(
            format!("Get {target} VP and hold them {hold} turns."),
            None,
        )],
        current: 0,
        acknowledge: true,
    }
}

/// The advisor's suggestion for this moment, or None (TS `advisorSuggestion`, the native subset).
pub fn advisor_suggestion(input: &AdvisorInput) -> Option<Suggestion> {
    let view = input.view;
    let memory = input.memory;
    let screen = input.screen;
    if !memory.enabled
        || view.finished
        || view
            .players
            .iter()
            .find(|p| p.id == view.me)
            .is_some_and(|p| !p.alive)
    {
        return None;
    }
    let skipped = |id: &str| input.skipped.iter().any(|s| s == id);
    // The report teaches itself once open; the race and rival pages name none of its controls.
    if screen.report_open || screen.rivals_open || screen.war_prompt {
        return None;
    }
    if view.turn > 1
        && !memory.seen("report")
        && !screen.picker_open()
        && screen.city_page.is_none()
    {
        return Some(Suggestion {
            id: "report".into(),
            title: "Read the Turn report".into(),
            why: "The Turn report lists battles, discoveries and failed orders.".into(),
            detail: None,
            steps: vec![step(
                "Tap the turn number, then Turn report.",
                control(Control::ThisTurn),
            )],
            current: 0,
            acknowledge: true,
        });
    }
    if view.turn >= 3
        && !view.continued_after_victory
        && memory.seen("report")
        && !memory.seen("howToWin")
        && !screen.picker_open()
        && screen.city_page.is_none()
    {
        return Some(how_to_win(view));
    }
    let plan = input.plan;
    let orders = input.orders;
    let mut decisions = pending_decisions(view, orders);
    decisions.extend(input.extra.iter().cloned());
    let pan_hint = |mut s: Suggestion| {
        let moved = orders
            .iter()
            .any(|o| matches!(o, Order::MoveUnit { .. } | Order::MoveUnitPath { .. }));
        if view.turn == 1
            && !moved
            && screen.selected_unit.is_none()
            && screen.city_page.is_none()
            && !screen.picker_open()
            && s.current == 0
            && s.detail.is_none()
        {
            s.detail = Some(PAN_HINT.into());
        }
        s
    };
    // Follow the screen: the open picker, page or selected unit is the decision in hand. An open picker or a city's
    // page covers the map and the turn button, so nothing else is in hand, or taught, until it closes.
    let picker_open = screen.picker_open();
    let covered = picker_open || screen.city_page.is_some();
    let in_hand = |d: &Decision| match d {
        Decision::Research { .. } => screen.research_picker,
        Decision::City { id, .. } => {
            screen.production_picker == Some(*id) || (!picker_open && screen.city_page == Some(*id))
        }
        Decision::Unit { id, .. } | Decision::Promotion { id, .. } => {
            !covered && screen.selected_unit == Some(*id)
        }
        Decision::Diplomacy { .. }
        | Decision::FreeTechs { .. }
        | Decision::Air { .. }
        | Decision::RunByHand { .. }
        | Decision::Forges { .. } => false,
    };
    let ordered = decisions
        .iter()
        .filter(|d| in_hand(d))
        .chain(decisions.iter().filter(|d| !covered && !in_hand(d)));
    for d in ordered {
        match d {
            Decision::City { id, .. } => {
                let Some(city) = own_cities(view).find(|c| c.id == *id) else {
                    continue;
                };
                if skipped(&format!("city:{}", id.0)) {
                    continue;
                }
                let item = plan.and_then(|p| {
                    p.iter().find_map(|o| match o {
                        Order::SetProduction { city: c, item } if c == id => Some(*item),
                        Order::SetProductionQueue { city: c, queue } if c == id => {
                            queue.first().copied()
                        }
                        _ => None,
                    })
                });
                let item = item.map(|i| on_held_tile(city, i));
                // One world wonder at a time: with another city's queued, the planned one can't be built.
                let item = item.filter(|i| {
                    !legatum_core::data::is_great_work_item(*i)
                        || !wonder_elsewhere(view, orders, *id)
                });
                // Reading about another build: nothing on that page is the step to take.
                if screen.production_picker == Some(*id)
                    && screen
                        .build_open
                        .is_some_and(|b| !item.is_some_and(|i| same_build(b, i)))
                {
                    continue;
                }
                return Some(pan_hint(city_suggestion(
                    input,
                    &decisions,
                    d,
                    city,
                    item.as_ref(),
                )));
            }
            Decision::Research { .. } => {
                // The free technologies come first: one of them may be the technology this would name.
                let free_first = decisions
                    .iter()
                    .any(|d| matches!(d, Decision::FreeTechs { .. }));
                if skipped("research") || research_chosen(view, orders) || free_first {
                    continue;
                }
                let tech = plan.and_then(|p| {
                    p.iter().find_map(|o| match o {
                        Order::SetResearch { tech } => Some(*tech),
                        Order::SetResearchQueue { techs } => techs.first().copied(),
                        _ => None,
                    })
                });
                // The plan does not know which free technologies were just chosen: one of those is not to be researched.
                let chosen = crate::goals::ordered_free_techs(orders).unwrap_or_default();
                let tech = tech.filter(|t| !chosen.contains(t));
                // Reading about another technology: nothing on that page is the step to take.
                if screen.research_picker && screen.tech_open.is_some_and(|t| Some(t) != tech) {
                    continue;
                }
                return Some(pan_hint(research_suggestion(input, &decisions, d, tech)));
            }
            Decision::Unit { id, .. } => {
                if skipped(&format!("unit:{}", id.0)) {
                    continue;
                }
                let Some(unit) = own_units(view).find(|u| u.id == *id) else {
                    continue;
                };
                let planned = plan.and_then(|p| p.iter().find(|o| unit_action(o) == Some(*id)));
                // The planner skips for reasons the card cannot show (an escort, a held-back unit).
                let choice = planned.filter(|o| {
                    !matches!(o, Order::SkipUnit { .. })
                        && !plan.is_some_and(|p| opens_war(view, p, o))
                });
                let kind = match choice {
                    Some(o) => practice_kind(Some(o), view),
                    None if unit.kind == UnitKind::Settler => None,
                    None => Some(PracticeKind::Move),
                };
                if memory.learned(kind) {
                    continue;
                }
                if let Some(s) = unit_suggestion(input, unit, choice) {
                    return Some(pan_hint(s));
                }
            }
            // Taught once, while the turn button asks for it: a tap on the map skips a unit held in a captured city. With
            // the unit in hand its tray is the choice, and says so.
            Decision::Promotion { id, .. } => {
                if memory.seen("promotion")
                    || orders
                        .iter()
                        .any(|o| matches!(o, Order::PromoteUnit { .. }))
                    || screen.selected_unit == Some(*id)
                    || !first_decision(&decisions, d)
                {
                    continue;
                }
                let Some(unit) = own_units(view).find(|u| u.id == *id) else {
                    continue;
                };
                let name = unit_name(view, unit.owner, unit.kind);
                return Some(Suggestion {
                    id: "promotion".into(),
                    title: format!("Promote your {name}"),
                    why: "Choose one of two promotions. It is free.".into(),
                    detail: None,
                    steps: vec![step(format!("Tap Promote {name}."), control(Control::Turn))],
                    current: 0,
                    acknowledge: true,
                });
            }
            // Answering an offer is not taught on the native screens yet: the race page asks.
            Decision::Diplomacy { .. } => continue,
            // Free technologies are their own decision on the turn button, with their own page.
            Decision::FreeTechs { .. } => continue,
            // Aircraft are not taught yet: their air wing page says what each order does.
            Decision::Air { .. } => continue,
            // The provinces' own questions explain themselves where they are asked.
            Decision::RunByHand { .. } | Decision::Forges { .. } => continue,
        }
    }
    if covered || !decisions.is_empty() || memory.learned(Some(PracticeKind::EndTurn)) {
        return None;
    }
    Some(Suggestion {
        id: "endTurn".into(),
        title: "End the turn".into(),
        why: "Your orders are set. Every empire’s orders happen together.".into(),
        detail: None,
        steps: vec![step("Tap End turn.", control(Control::Turn))],
        current: 0,
        acknowledge: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn industry_research_explains_passive_benefits_and_chip_production() {
        let mut setup = legatum_core::GameSetup::all_ai(3);
        setup.rule_experiments.industry = true;
        let view = legatum_core::view::player_view(&legatum_core::new_game(&setup), PlayerId(0));
        for (tech, why) in [
            (
                TechId::ScientificMethod,
                "Scientific Method adds 10% Science in cities with a University.",
            ),
            (
                TechId::Penicillin,
                "Penicillin helps your resting land units heal faster.",
            ),
            (
                TechId::Semiconductors,
                "Semiconductors reveals Silicon and unlocks Chip Fabs for your advanced units.",
            ),
            (
                TechId::NuclearFission,
                "Nuclear Fission saves 1 Oil per Chip Fab batch. Machines still need Oil.",
            ),
        ] {
            assert_eq!(research_why(&view, tech), why);
        }
    }
}
