//! Faction goals: each faction's one objective, worth `data::FACTION_GOAL_VP` (2) for every
//! faction (user rule, 2026-10-06). This module is the single source for what a goal is
//! (`spec`), whether it is met (`reached`) and how far along it is (`progress`); scoring, the
//! views and the UI export (`crates/ai/tests/ui_rules.rs`) all read it.
//!
//! A goal is one of three kinds:
//! - **Permanent**: earned once, kept for good.
//! - **Live**: scores only while its condition stands; it is lost the turn it stops holding and
//!   regained when it holds again (the Switzerland' hoard; Byzantium's Walls of Constantinople).
//! - **Held**: a capturable item; whoever holds it scores (the Yam Relay Station).

use crate::data;
use crate::experiments::{FactionRule, RuleExperiments};
use crate::state::{GameState, Unit};
use crate::types::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GoalKind {
    Permanent,
    Live,
    Held,
}

/// Which rule a faction's goal follows. A goal is a rule, not a faction: the Swarm was a
/// population goal and is now the Aztecs' New Fire; Sakoku waits for Japan. `default_rule` gives
/// each faction its rule; `Player::goal_rule` overrides it (scenarios and tests).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GoalRule {
    /// No faction goal (scenarios and tests).
    None,
    /// Switzerland: hold the hoard of Gold (Live).
    Hoard,
    /// Aztecs: offer population in the New Fire (Permanent, an action).
    Swarm,
    /// Reserved for Japan: close the country and hold it closed (Live).
    Sakoku,
    /// India: hold the Imperial Diwan's city (Held).
    Diwan,
    /// Byzantium: keep the Walls of Constantinople standing in its original capital (Live; rules
    /// 81 replaced the Heir, whose saved name still loads).
    #[serde(alias = "Heir")]
    Walls,
    /// Germany: Ruhr Foundry in every city, at least 4 cities (Live).
    Factories,
    /// Celts: a wild camp in every city (Live).
    Wild,
    /// Sparta: retire veterans (Permanent, an action).
    Retire,
    /// Mongols: hold the Yam Relay Station (Held).
    Hall,
    /// Athens: share the learning (Permanent, an action).
    Broadcast,
    /// Rome: hold the Colonia Victrix, the city a veteran of `colonia_level` founded beside a rival's
    /// border (Held).
    Colonia,
    /// Egypt: hold the royal tomb, which every city stops to build (Held).
    Tomb,
    /// Russia: destroy all owned tile improvements (requiring >= 20) for +2 permanent VP.
    ScorchedEarth,
    /// Inca: hold at least +100 net Food surplus per turn across all owned cities (Live).
    ImperialGranaries,
}

/// Switzerland: the treasury a hoard needs.
pub const SWISS_HOARD_GOLD: i32 = 5_000;
/// The Swarm (`GoalRule::Swarm`): population sacrificed (calibrated 2026-10-07: 30, about a
/// third of seats), now the Aztecs' New Fire.
pub const AZTEC_NEW_FIRE_POPULATION: i32 = 30;
/// Japan, Sakoku (`GoalRule::Sakoku`): turn ends the country stays closed before it holds its VP.
pub const SAKOKU_TURNS: i32 = 30;
/// Athens, Share the Signal: free technologies each rival chooses.
pub const SIGNAL_FREE_TECHS: u8 = 3;
/// Sparta, Honour the Fallen: veterans to retire in an Agoge city.
pub const SPARTA_RETIRE_COUNT: i32 = 3;
/// Turns the Celts wait after raising the warbands before they can raise them again.
pub const WILD_COOLDOWN_TURNS: u32 = 10;
/// Sparta, Honour the Fallen: the promotion level a retiring veteran needs.
pub const SPARTA_RETIRE_LEVEL: u8 = 3;

/// Rome, Colonia Victrix: the promotion level its founding veteran needs (`colonia_level`).
pub const COLONIA_LEVEL: u8 = 3;
/// The same in a missions game, where one mission asks for the Colonia.
pub const MISSION_COLONIA_LEVEL: u8 = 2;
/// Rome, Colonia Victrix: the site is beside a rival's border when a rival owns a tile within
/// this many tiles of it, so the new city's first ring touches that border.
pub const COLONIA_BORDER_REACH: i32 = 2;

/// Egypt, the Valley of the Kings: turn ends every city must work on the royal tomb before it
/// stands. The count is kept when the work is paused.
pub const TOMB_TURNS: u32 = 15;
/// Inca, The Imperial Granaries: net Food surplus per turn across all owned cities combined.
pub const INCA_GRANARIES_NET_FOOD: i32 = 100;

/// Russia, Scorched Earth (`GoalRule::ScorchedEarth`): minimum standing owned tile improvements
/// required to enact Scorched Earth.
pub const RUSSIA_SCORCHED_EARTH_MIN_IMPROVEMENTS: i32 = 20;

/// The rules facts of a faction's goal. Text (names, rule sentences) lives in the app's
/// `FACTION_GOAL`, which reads these numbers from the generated rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GoalSpec {
    pub rule: GoalRule,
    pub kind: GoalKind,
    pub vp: u32,
    /// The number the goal counts toward.
    pub target: i32,
    /// What `progress` counts, for a meter's label ("Gold in the treasury").
    pub label: &'static str,
}

/// The rule each faction's goal follows.
pub fn default_rule(faction: Faction) -> GoalRule {
    match faction {
        Faction::Switzerland => GoalRule::Hoard,
        Faction::India => GoalRule::Diwan,
        Faction::Byzantium => GoalRule::Walls,
        Faction::Germany => GoalRule::Factories,
        Faction::Celts => GoalRule::Wild,
        Faction::Sparta => GoalRule::Retire,
        Faction::Mongols => GoalRule::Hall,
        Faction::Athens => GoalRule::Broadcast,
        Faction::Aztecs => GoalRule::Swarm,
        Faction::Egypt => GoalRule::Tomb,
        Faction::Rome => GoalRule::Colonia,
        Faction::Russia => GoalRule::ScorchedEarth,
        Faction::Inca => GoalRule::ImperialGranaries,
    }
}

/// The rule empire `p`'s goal follows right now.
pub fn rule(state: &GameState, p: PlayerId) -> GoalRule {
    let player = state.player(p);
    if p.is_barbarian() {
        // The barbarian record borrows a faction for combat; it has no goal.
        return player.goal_rule.unwrap_or(GoalRule::Broadcast);
    }
    player
        .goal_rule
        .unwrap_or_else(|| default_rule(player.faction))
}

/// The reason a goal action gives while an ablation has switched its goal off.
pub const SWITCHED_OFF: &str = "This faction goal is switched off";

/// The faction rule that switches a goal off for ablation (`--rule-off`), if it has one.
pub fn goal_switch(rule: GoalRule) -> Option<FactionRule> {
    match rule {
        GoalRule::None => None,
        GoalRule::Hoard => Some(FactionRule::SwissGoal),
        GoalRule::Diwan => Some(FactionRule::IndiaGoal),
        GoalRule::Walls => Some(FactionRule::ByzantiumGoal),
        GoalRule::Factories => Some(FactionRule::GermanyGoal),
        GoalRule::Wild => Some(FactionRule::CeltsGoal),
        GoalRule::Hall => Some(FactionRule::MongolsGoal),
        GoalRule::Retire => Some(FactionRule::SpartaGoal),
        GoalRule::Broadcast => Some(FactionRule::AthensGoal),
        GoalRule::Swarm => Some(FactionRule::AztecsGoal),
        GoalRule::Sakoku => None,
        GoalRule::Colonia => Some(FactionRule::RomeGoal),
        GoalRule::Tomb => Some(FactionRule::EgyptGoal),
        GoalRule::ScorchedEarth => Some(FactionRule::RussiaGoal),
        GoalRule::ImperialGranaries => Some(FactionRule::IncaGoal),
    }
}

/// Whether `--rule-off` switched the goal off.
fn ablated(rules: RuleExperiments, rule: GoalRule) -> bool {
    goal_switch(rule).is_some_and(|r| rules.rule_off(r))
}

/// Whether `rule`'s goal is switched off in `rules`: it scores nothing and cannot be reached.
/// With mission trees on every standalone goal is: a mission may still ask for its deed, and
/// `switched_off` says whether one does now.
pub fn rule_switched_off(rules: RuleExperiments, rule: GoalRule) -> bool {
    rules.missions || ablated(rules, rule)
}

/// Whether empire `p`'s own goal is switched off.
pub fn switched_off(state: &GameState, p: PlayerId) -> bool {
    let rules = state.setup.rule_experiments;
    ablated(rules, rule(state, p))
        || (rules.missions && !crate::missions::great_deed_open(state, p))
}

/// The goal facts of a faction's own rule, as played under `rules`: a switched-off goal is worth
/// no VP, so valuations that read `.vp` never plan around it.
pub fn spec_in(rules: RuleExperiments, faction: Faction) -> GoalSpec {
    let mut spec = spec(faction);
    if rule_switched_off(rules, spec.rule) {
        spec.vp = 0;
    }
    spec
}

/// The goal facts of a rule.
pub fn spec_for(rule: GoalRule) -> GoalSpec {
    let goal = |kind, target, label| GoalSpec {
        rule,
        kind,
        vp: data::FACTION_GOAL_VP,
        target,
        label,
    };
    match rule {
        GoalRule::None => GoalSpec {
            rule,
            kind: GoalKind::Permanent,
            vp: 0,
            target: 0,
            label: "no faction goal yet",
        },
        GoalRule::Hoard => goal(GoalKind::Live, SWISS_HOARD_GOLD, "Gold in the treasury"),
        GoalRule::Swarm => goal(
            GoalKind::Permanent,
            AZTEC_NEW_FIRE_POPULATION,
            "population to spare",
        ),
        // Sakoku: live, held once the country stays closed for the required turns.
        GoalRule::Sakoku => goal(GoalKind::Live, SAKOKU_TURNS, "turns closed"),
        GoalRule::Diwan => goal(GoalKind::Held, 1, "Imperial Diwan held"),
        // The Walls of Constantinople: live, while they stand in the original capital.
        GoalRule::Walls => goal(GoalKind::Live, 1, "Walls of Constantinople standing"),
        // Five owned cities with a Ruhr Foundry; other cities do not affect the goal.
        GoalRule::Factories => goal(GoalKind::Live, data::GERMANY_GOAL_CITIES, "Ruhr Foundries"),
        // Call the warbands: live, a wild camp in the territory of every city owned (no minimum).
        GoalRule::Wild => goal(GoalKind::Live, 1, "cities with a wild camp"),
        // Honour the Fallen: three veterans retired in an Agoge city.
        GoalRule::Retire => goal(GoalKind::Permanent, SPARTA_RETIRE_COUNT, "veterans retired"),
        // The Yam Relay Station: held, not counted.
        GoalRule::Hall => goal(GoalKind::Held, 1, "Yam Relay Station held"),
        GoalRule::Broadcast => goal(GoalKind::Permanent, 1, "learning shared"),
        // The Colonia Victrix: held, not counted.
        GoalRule::Colonia => goal(GoalKind::Held, 1, "Colonia Victrix held"),
        // The royal tomb: held, not counted.
        GoalRule::Tomb => goal(GoalKind::Held, 1, "Royal Tomb held"),
        // Scorched Earth: permanent, destroy all owned improvements (min 20).
        GoalRule::ScorchedEarth => goal(
            GoalKind::Permanent,
            RUSSIA_SCORCHED_EARTH_MIN_IMPROVEMENTS,
            "tile improvements",
        ),
        // The Imperial Granaries: live, +100 net Food surplus per turn across all owned cities.
        GoalRule::ImperialGranaries => goal(
            GoalKind::Live,
            INCA_GRANARIES_NET_FOOD,
            "net Food surplus per turn",
        ),
    }
}

/// The goal facts of a faction's own rule.
pub fn spec(faction: Faction) -> GoalSpec {
    spec_for(default_rule(faction))
}

/// The goal facts of empire `p` (its `rule`).
pub fn spec_of(state: &GameState, p: PlayerId) -> GoalSpec {
    spec_for(rule(state, p))
}

/// The goal's target.
pub fn target(faction: Faction) -> i32 {
    rule_target(default_rule(faction))
}

/// `target` for a rule.
pub fn rule_target(rule: GoalRule) -> i32 {
    spec_for(rule).target
}

/// Whether the empire's own goal condition stands this turn (Permanent and Live goals).
pub fn reached(state: &GameState, p: PlayerId) -> bool {
    !switched_off(state, p) && met(state, p)
}

/// The city a held goal of `p`'s stands in, while `p` holds it: the Colonia, or the city with the
/// Diwan, the Station or the tomb.
pub fn standing_city(state: &GameState, p: PlayerId) -> Option<&crate::state::City> {
    match rule(state, p) {
        GoalRule::Hall => hall_city(state, p),
        GoalRule::Diwan => state
            .player(p)
            .diwan_city
            .and_then(|id| state.cities.get(&id)),
        GoalRule::Colonia => colonia_city(state, p),
        GoalRule::Tomb => tomb_city(state, p),
        _ => None,
    }
    .filter(|c| c.owner == p)
}

/// Whether the goal's condition holds, also while the goal is switched off.
pub fn met(state: &GameState, p: PlayerId) -> bool {
    let player = state.player(p);
    match rule(state, p) {
        GoalRule::None => false,
        GoalRule::Hoard => player.gold >= rule_target(GoalRule::Hoard),
        // the New Fire, the broadcast, the retirement and Scorched Earth are actions: the action
        // itself sets `faction_goal_done`.
        GoalRule::Swarm | GoalRule::Broadcast | GoalRule::Retire | GoalRule::ScorchedEarth => {
            player.faction_goal_done
        }
        GoalRule::Sakoku => sakoku_holding(state, p),
        GoalRule::Diwan => diwan_holder(state, p) == Some(p),
        GoalRule::Walls => constantinople_walls_city(state, p).is_some(),
        GoalRule::Factories => {
            let cities = state.cities_of(p).count() as i32;
            cities >= data::GERMANY_GOAL_CITIES && factory_cities(state, p) == cities
        }
        GoalRule::Wild => {
            let (with_camp, owned) = wild_camp_cities(state, p);
            owned >= 1 && with_camp == owned
        }
        GoalRule::Hall => hall_holder(state, p) == Some(p),
        GoalRule::Colonia => colonia_holder(state, p) == Some(p),
        GoalRule::Tomb => tomb_holder(state, p) == Some(p),
        GoalRule::ImperialGranaries => {
            inca_net_food(state, p) >= rule_target(GoalRule::ImperialGranaries)
        }
    }
}

/// Inca, The Imperial Granaries: total net Food surplus per turn across all owned cities
/// (after population upkeep and Mit'a army Food upkeep).
pub fn inca_net_food(state: &GameState, p: PlayerId) -> i32 {
    state
        .cities_of(p)
        .filter(|c| c.resistance == 0 && !crate::provinces::is_unannexed_outpost(state, c))
        .map(|c| crate::economy::city_totals(state, c).food - data::FOOD_PER_POP * c.population)
        .sum()
}

/// Turn ends the country must stay closed before Sakoku holds.
pub fn sakoku_target() -> u32 {
    rule_target(GoalRule::Sakoku) as u32
}

/// Whether empire `p` has closed the country (Sakoku): it can't declare war or join an
/// Alliance, learns nothing from abroad (no tech diffusion), and no foreign unit stands in its
/// land at Peace (`GameState::passage_allowed`). Barbarians are never closed.
pub fn is_closed(state: &GameState, p: PlayerId) -> bool {
    !p.is_barbarian() && state.player(p).sakoku_turns.is_some()
}

/// Whether a team has a member that has closed the country. Alliances are between teams, so one
/// closed member keeps the whole team out of them.
pub fn team_closed(state: &GameState, team: TeamId) -> bool {
    state
        .players
        .iter()
        .any(|q| q.team == team && q.alive && q.sakoku_turns.is_some())
}

/// Sakoku scores after the country has stayed closed for the full countdown.
pub fn sakoku_holding(state: &GameState, p: PlayerId) -> bool {
    state
        .player(p)
        .sakoku_turns
        .is_some_and(|n| n >= sakoku_target())
        && !p.is_barbarian()
}

/// Celts, Call the warbands: `(cities of `p` with a barbarian camp in their territory, cities owned)`.
/// Natural camps never stand inside borders, so a camp in a city's territory is a rite camp.
pub fn wild_camp_cities(state: &GameState, p: PlayerId) -> (i32, i32) {
    let camps: Vec<_> = state
        .barbarians
        .iter()
        .flat_map(|b| b.camps.iter().map(|c| c.pos))
        .collect();
    let mut with_camp = 0;
    let mut owned = 0;
    for c in state.cities_of(p) {
        owned += 1;
        if camps
            .iter()
            .any(|h| state.map.get(*h).is_some_and(|t| t.city == Some(c.id)))
        {
            with_camp += 1;
        }
    }
    (with_camp, owned)
}

/// Population an empire with these city populations can offer: every city keeps at least 1.
pub fn spare_population_from(populations: impl IntoIterator<Item = i32>) -> i32 {
    populations.into_iter().map(|pop| (pop - 1).max(0)).sum()
}

/// Population the empire can offer: every city keeps at least 1.
pub fn spare_population(state: &GameState, p: PlayerId) -> i32 {
    spare_population_from(state.cities_of(p).map(|c| c.population))
}

/// Russia, Scorched Earth: `(standing owned improvements, total owned improvements including
/// pillaged, active strategic deposit improvement bonuses lost)`.
/// Only intact (`improved && !pillaged`) improvements count toward the >= 20 eligibility gate;
/// executing Scorched Earth clears every owned tile's improvement state (`total`), and only an
/// intact resource improvement working a revealed strategic deposit loses its supply bonus.
pub fn scorched_earth_counts(state: &GameState, p: PlayerId) -> (i32, i32, i32) {
    let techs = &state.player(p).techs;
    let mut standing = 0;
    let mut total = 0;
    let mut strategic = 0;
    for t in &state.map.tiles {
        if t.owner == Some(p) && t.improved {
            total += 1;
            if !t.pillaged {
                standing += 1;
                if t.resource.is_some_and(|r| {
                    crate::resources::is_strategic(r)
                        && crate::resources::known_to(state.setup.rule_experiments, r, techs)
                        && crate::improvements::has_resource_improvement(t, r)
                }) {
                    strategic += 1;
                }
            }
        }
    }
    (standing, total, strategic)
}

/// Pure New Fire allocation over `(city, population)` pairs: one population at a time from the
/// currently biggest city (ties: the lower city id), every city keeping at least 1. Shared by
/// `swarm_plan` and client forecasts.
pub fn swarm_plan_from(cities: impl IntoIterator<Item = (CityId, i32)>) -> Vec<(CityId, i32)> {
    let mut left: Vec<(CityId, i32)> = cities.into_iter().collect();
    left.sort_by_key(|&(id, _)| id);
    let mut loss: std::collections::BTreeMap<CityId, i32> = Default::default();
    for _ in 0..AZTEC_NEW_FIRE_POPULATION {
        // `max_by_key` keeps the last maximum, so iterate ids in reverse to prefer the lower id.
        let Some(biggest) = left
            .iter_mut()
            .rev()
            .filter(|(_, pop)| *pop > 1)
            .max_by_key(|(_, pop)| *pop)
        else {
            break;
        };
        biggest.1 -= 1;
        *loss.entry(biggest.0).or_default() += 1;
    }
    loss.into_iter().collect()
}

/// What the New Fire takes from each city, as `(city, population lost)` in city-id order: one
/// population at a time from the currently biggest city (ties: the lower city id), every city
/// keeping at least 1. Short of `AZTEC_NEW_FIRE_POPULATION` in total when the empire can't spare
/// that much (the action is then invalid). Validation, the view's preview and resolution all
/// read this.
pub fn swarm_plan(state: &GameState, p: PlayerId) -> Vec<(CityId, i32)> {
    swarm_plan_from(state.cities_of(p).map(|c| (c.id, c.population)))
}

/// Cities of `p` with a Ruhr Foundry standing, including cities in resistance.
pub fn factory_cities(state: &GameState, p: PlayerId) -> i32 {
    state
        .cities_of(p)
        .filter(|c| data::has_building(&c.buildings, BuildingKind::Forge))
        .count() as i32
}

/// Byzantium empire `p`'s original capital while it owns it with the Walls of Constantinople
/// standing: the goal's condition. A capture destroys them (`rules::battle::capture_one`), so no
/// other empire ever holds them.
pub fn constantinople_walls_city(state: &GameState, p: PlayerId) -> Option<&crate::state::City> {
    state
        .cities_of(p)
        .find(|c| c.has_constantinople_walls() && crate::economy::is_own_original_capital(c))
}

/// The city holding Mongols empire `of`'s Yam Relay Station: the city it was built in, if it still
/// stands with the Station in it (a Celts capture razes the city and its wonder tile). A captured
/// Station normally stays in its city; a released tile can be claimed by another city.
pub fn hall_city(state: &GameState, of: PlayerId) -> Option<&crate::state::City> {
    state
        .player(of)
        .hall_city
        .and_then(|id| state.cities.get(&id))
        .filter(|c| data::has_building(&c.buildings, BuildingKind::YamRelayStation))
}

/// Who holds `of`'s Yam Relay Station and so scores the Mongols goal: the owner of its tile.
pub fn hall_holder(state: &GameState, of: PlayerId) -> Option<PlayerId> {
    if let Some((_, holder)) = crate::landmarks::site(state, of, BuildingKind::YamRelayStation) {
        return holder.filter(|o| !o.is_barbarian());
    }
    hall_city(state, of)
        .map(|c| c.owner)
        .filter(|o| !o.is_barbarian())
}

pub fn diwan_holder(state: &GameState, of: PlayerId) -> Option<PlayerId> {
    state
        .player(of)
        .diwan_city
        .and_then(|id| state.cities.get(&id))
        .filter(|c| data::has_building(&c.buildings, BuildingKind::ImperialDiwan))
        .map(|c| c.owner)
        .filter(|p| !p.is_barbarian())
}

/// Rome empire `of`'s Colonia Victrix, while the city stands (a raze or a Celtic sack ends it,
/// and Rome may then found another).
pub fn colonia_city(state: &GameState, of: PlayerId) -> Option<&crate::state::City> {
    state
        .player(of)
        .colonia_city
        .and_then(|id| state.cities.get(&id))
}

/// Who holds `of`'s Colonia Victrix and so scores the Rome goal: the city's owner.
pub fn colonia_holder(state: &GameState, of: PlayerId) -> Option<PlayerId> {
    colonia_city(state, of)
        .map(|c| c.owner)
        .filter(|p| !p.is_barbarian())
}

/// Whether a rival of `founder` owns a tile within `COLONIA_BORDER_REACH` of `pos`. `owner_at`
/// gives a tile's owner and `rival` says whether an owner is on another team; the engine and the
/// player view both judge a site with this.
pub fn beside_rival_border(
    pos: crate::hex::Hex,
    owner_at: impl Fn(crate::hex::Hex) -> Option<PlayerId>,
    rival: impl Fn(PlayerId) -> bool,
) -> bool {
    pos.within(COLONIA_BORDER_REACH)
        .into_iter()
        .any(|h| owner_at(h).is_some_and(|o| !o.is_barbarian() && rival(o)))
}

/// Whether a city `p` founds at `pos` now would stand beside a rival's border.
pub fn colonia_site(state: &GameState, p: PlayerId, pos: crate::hex::Hex) -> bool {
    beside_rival_border(
        pos,
        |h| state.map.get(h).and_then(|t| t.owner),
        |o| !state.same_team(p, o),
    )
}

/// `colonia_site` from what viewer `view.me` knows: tile owners are public on explored tiles.
pub fn known_colonia_site(view: &crate::view::PlayerView, pos: crate::hex::Hex) -> bool {
    beside_rival_border(
        pos,
        |h| view.tile(h).filter(|t| t.explored).and_then(|t| t.owner),
        |o| !view.same_team(view.me, o),
    )
}

/// Whether empire `p` can found a Colonia Victrix now: Rome's goal is its rule, it is not
/// switched off, and no Colonia of its own stands (in anyone's hands).
pub fn colonia_open(state: &GameState, p: PlayerId) -> bool {
    !p.is_barbarian()
        && rule(state, p) == GoalRule::Colonia
        && !switched_off(state, p)
        && colonia_city(state, p).is_none()
}

/// Whether this founder, founding where it stands, founds its owner's Colonia Victrix: a melee
/// veteran of `colonia_level` or higher on a site beside a rival's border, while none stands.
pub fn founds_colonia(state: &GameState, unit: &Unit) -> bool {
    crate::data::unit_class(unit.kind) == Some(UnitClass::Melee)
        && crate::rules::promotion::level_for(state.player(unit.owner).faction, unit.xp)
            >= colonia_level(state.setup.rule_experiments)
        && colonia_open(state, unit.owner)
        && colonia_site(state, unit.owner, unit.pos)
}

/// `colonia_open` from viewer `view.me`'s own view.
pub fn known_colonia_open(view: &crate::view::PlayerView) -> bool {
    view.players.iter().any(|p| {
        p.id == view.me
            && p.rule() == GoalRule::Colonia
            && !ablated(view.rule_experiments, GoalRule::Colonia)
            && crate::missions::great_deed_allowed(view, p.faction)
    }) && !view.colonias.iter().any(|c| c.of == view.me)
}

/// Whether the viewer's own `unit` would found the Colonia Victrix on a qualifying site: a melee
/// veteran of `colonia_level` or higher while the goal is open.
pub fn known_colonia_founder(view: &crate::view::PlayerView, unit: &crate::view::UnitView) -> bool {
    unit.owner == view.me
        && crate::data::unit_class(unit.kind) == Some(UnitClass::Melee)
        && unit.level >= colonia_level(view.rule_experiments)
        && known_colonia_open(view)
}

/// The promotion level a founder of the Colonia Victrix needs under `rules`.
pub fn colonia_level(rules: RuleExperiments) -> u8 {
    if rules.missions {
        MISSION_COLONIA_LEVEL
    } else {
        COLONIA_LEVEL
    }
}

/// Every standing Colonia Victrix, for the public view.
pub fn colonias(state: &GameState) -> Vec<crate::view::GoalCityView> {
    state
        .players
        .iter()
        .filter_map(|p| {
            let city = colonia_city(state, p.id)?;
            Some(crate::view::GoalCityView {
                of: p.id,
                holder: colonia_holder(state, p.id)?,
                city: city.id,
                at: city.pos,
                name: city.name.clone(),
            })
        })
        .collect()
}

/// Egypt empire `of`'s royal tomb city, while it stands (a raze or a Celtic sack ends the tomb,
/// and Egypt may then build another).
pub fn tomb_city(state: &GameState, of: PlayerId) -> Option<&crate::state::City> {
    state
        .player(of)
        .tomb_city
        .and_then(|id| state.cities.get(&id))
}

/// Who holds `of`'s royal tomb and so scores the Egypt goal: its city's owner.
pub fn tomb_holder(state: &GameState, of: PlayerId) -> Option<PlayerId> {
    tomb_city(state, of)
        .map(|c| c.owner)
        .filter(|p| !p.is_barbarian())
}

/// Whether empire `p` is building its royal tomb: none of its cities builds or grows this turn
/// (`economy`), and the turn end counts toward the tomb.
pub fn tomb_working(state: &GameState, p: PlayerId) -> bool {
    !p.is_barbarian() && state.player(p).tomb_work
}

/// Where `p`'s tomb would stand if the work finished now: its capital, else its largest city
/// (lowest id on a tie).
pub fn tomb_site(state: &GameState, p: PlayerId) -> Option<CityId> {
    let own = || state.cities.values().filter(|c| c.owner == p);
    own()
        .find(|c| c.is_capital)
        .or_else(|| own().max_by_key(|c| (c.population, std::cmp::Reverse(c.id))))
        .map(|c| c.id)
}

/// One more turn end of work on the tomb; at `TOMB_TURNS` it stands and the work ends.
/// Returns the tomb's city when this turn end raised it.
pub fn tomb_turn_end(state: &mut GameState, p: PlayerId) -> Option<CityId> {
    if !tomb_working(state, p) {
        return None;
    }
    if rule(state, p) != GoalRule::Tomb || switched_off(state, p) || tomb_city(state, p).is_some() {
        state.player_mut(p).tomb_work = false;
        return None;
    }
    let Some(site) = tomb_site(state, p) else {
        state.player_mut(p).tomb_work = false;
        return None;
    };
    let player = state.player_mut(p);
    player.tomb_turns += 1;
    if player.tomb_turns < TOMB_TURNS {
        return None;
    }
    player.tomb_work = false;
    player.tomb_turns = 0;
    player.tomb_city = Some(site);
    Some(site)
}

/// Every standing royal tomb, for the public view.
pub fn royal_tombs(state: &GameState) -> Vec<crate::view::GoalCityView> {
    state
        .players
        .iter()
        .filter_map(|p| {
            let city = tomb_city(state, p.id)?;
            Some(crate::view::GoalCityView {
                of: p.id,
                holder: tomb_holder(state, p.id)?,
                city: city.id,
                at: city.pos,
                name: city.name.clone(),
            })
        })
        .collect()
}

/// Where each royal tomb under construction will stand if the work finished now, for the public
/// view: one entry per empire whose work is on (`tomb_working`) and that has a city.
pub fn tomb_sites(state: &GameState) -> Vec<crate::view::GoalCityView> {
    state
        .players
        .iter()
        // At work, or paused with turns counted, and no tomb standing yet: a paused count keeps its site.
        .filter(|p| {
            (tomb_working(state, p.id) || (!p.id.is_barbarian() && p.tomb_turns > 0))
                && tomb_city(state, p.id).is_none()
        })
        .filter_map(|p| {
            let city = state.cities.get(&tomb_site(state, p.id)?)?;
            Some(crate::view::GoalCityView {
                of: p.id,
                holder: city.owner,
                city: city.id,
                at: city.pos,
                name: city.name.clone(),
            })
        })
        .collect()
}

pub fn imperial_diwans(state: &GameState) -> Vec<crate::view::ImperialDiwanView> {
    state
        .players
        .iter()
        .filter_map(|p| {
            let city = p.diwan_city?;
            Some(crate::view::ImperialDiwanView {
                of: p.id,
                holder: diwan_holder(state, p.id)?,
                city,
            })
        })
        .collect()
}

/// Whether `owner` holds a Yam Relay Station: every empire may then cross all of its land at Peace
/// (`GameState::passage_allowed`).
pub fn holds_open_road(state: &GameState, owner: PlayerId) -> bool {
    state
        .players
        .iter()
        .any(|p| p.hall_city.is_some() && hall_holder(state, p.id) == Some(owner))
}

/// Every standing Yam Relay Station, for the public view.
pub fn courier_halls(state: &GameState) -> Vec<crate::view::CourierHallView> {
    state
        .players
        .iter()
        .filter_map(|p| {
            let city = hall_city(state, p.id)?;
            Some(crate::view::CourierHallView {
                of: p.id,
                holder: hall_holder(state, p.id)?,
                city: city.id,
                tile: crate::landmarks::find(state, p.id, BuildingKind::YamRelayStation)
                    .map(|(h, _)| h),
            })
        })
        .filter(|h| !h.holder.is_barbarian())
        .collect()
}

/// The empire that scores a Held goal of `of` right now, if any.
pub fn held_by(state: &GameState, of: PlayerId) -> Option<PlayerId> {
    if switched_off(state, of) {
        return None;
    }
    match rule(state, of) {
        GoalRule::Hall => hall_holder(state, of),
        GoalRule::Diwan => diwan_holder(state, of),
        GoalRule::Colonia => colonia_holder(state, of),
        GoalRule::Tomb => tomb_holder(state, of),
        _ => None,
    }
}

/// Who scores each goal right now: `(of, holder)` for every empire whose goal scores. A
/// Permanent or Live goal scores for its own empire (`Player::faction_goal_done`); a Held goal
/// scores for whoever holds the item.
pub fn holders(state: &GameState) -> Vec<(PlayerId, PlayerId)> {
    state
        .players
        .iter()
        .filter_map(|p| match spec_of(state, p.id).kind {
            GoalKind::Held => held_by(state, p.id).map(|h| (p.id, h)),
            _ => p.faction_goal_done.then_some((p.id, p.id)),
        })
        .collect()
}

/// How far a faction goal is: a value out of a target and a plain-words label, for its owner's
/// view only (rivals see done or not done). A Permanent goal has none once it is done; a Live goal
/// always has one, so its owner sees how far above or below it the empire stands. `value` and
/// `target` measure the same conditions as [`reached`], one number per condition met.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactionGoalView {
    pub value: i32,
    pub target: i32,
    pub label: String,
    /// A Live goal scores only while it holds, and can be lost.
    #[serde(default)]
    pub live: bool,
    /// It scores now.
    #[serde(default)]
    pub done: bool,
}

/// Thousands grouped, as every price reads ("1,200").
pub(crate) fn thousands(n: i32) -> String {
    let digits = n.abs().to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    if n < 0 { format!("-{out}") } else { out }
}

pub fn view(state: &GameState, p: PlayerId) -> Option<FactionGoalView> {
    if rule(state, p) == GoalRule::None {
        return None;
    }
    if switched_off(state, p) {
        return None;
    }
    let player = state.player(p);
    let rule = rule(state, p);
    let kind = spec_for(rule).kind;
    let live = kind == GoalKind::Live;
    // A held goal can be lost (its city captured), so its line stays like a live goal's.
    if player.faction_goal_done && !live && kind != GoalKind::Held {
        return None;
    }
    let (value, target, label) = match rule {
        GoalRule::None => unreachable!("no goal has no view"),
        GoalRule::Hoard => {
            let target = rule_target(GoalRule::Hoard);
            (
                player.gold.clamp(0, target),
                target,
                format!("{} of {} Gold", thousands(player.gold), thousands(target)),
            )
        }
        GoalRule::ImperialGranaries => {
            let target = rule_target(GoalRule::ImperialGranaries);
            let net = inca_net_food(state, p);
            (
                net.clamp(0, target),
                target,
                format!(
                    "{}{} of +{} surplus Food a turn",
                    if net >= 0 { "+" } else { "" },
                    net,
                    target
                ),
            )
        }
        GoalRule::Swarm => {
            let spare = spare_population(state, p);
            (
                spare.min(AZTEC_NEW_FIRE_POPULATION),
                AZTEC_NEW_FIRE_POPULATION,
                format!("{spare} of {AZTEC_NEW_FIRE_POPULATION} population to spare"),
            )
        }
        GoalRule::Walls => {
            let city = constantinople_walls_city(state, p);
            let label = match city {
                Some(c) => format!("The Walls of Constantinople stand in {}", c.name),
                // The goal's name, shown beside it, is the wonder's own.
                None => "Not built".to_string(),
            };
            (i32::from(city.is_some()), 1, label)
        }
        GoalRule::Factories => {
            let factories = factory_cities(state, p);
            let cities = state.cities_of(p).count() as i32;
            let target = cities.max(data::GERMANY_GOAL_CITIES);
            (
                factories,
                target,
                format!("{factories} of {target} Ruhr Foundries"),
            )
        }
        GoalRule::Wild => {
            let (with_camp, owned) = wild_camp_cities(state, p);
            let target = owned.max(1);
            (
                with_camp,
                target,
                format!("{with_camp} of {target} cities with a wild camp in their territory"),
            )
        }
        GoalRule::Hall => {
            // Held: whoever owns the Station's city scores; the owner's own meter says only whether it does.
            let holds = hall_holder(state, p) == Some(p);
            let site = crate::landmarks::site(state, p, BuildingKind::YamRelayStation);
            let label = match hall_city(state, p).map(|c| (c.owner, c.name.as_str())) {
                // No city holds it, but its tile still stands and nobody owns it.
                _ if matches!(site, Some((_, None))) => {
                    "The Yam Relay Station stands on unclaimed land: grow a city's borders over it"
                        .to_string()
                }
                None => "The Yam Relay Station is not built".to_string(),
                Some((o, name)) if o == p => format!("The Yam Relay Station stands in {name}"),
                Some((_, name)) => format!("A rival holds the Yam Relay Station in {name}"),
            };
            (i32::from(holds), 1, label)
        }
        GoalRule::Diwan => {
            let holds = diwan_holder(state, p) == Some(p);
            let label = state
                .player(p)
                .diwan_city
                .and_then(|id| state.cities.get(&id))
                .filter(|c| data::has_building(&c.buildings, BuildingKind::ImperialDiwan))
                .map_or("Not built".to_string(), |c| {
                    if c.owner == p {
                        format!("The Imperial Diwan stands in {}", c.name)
                    } else {
                        format!("A rival holds the Imperial Diwan in {}", c.name)
                    }
                });
            (i32::from(holds), 1, label)
        }
        GoalRule::Retire => {
            let retired = i32::from(player.veterans_retired).min(SPARTA_RETIRE_COUNT);
            (
                retired,
                SPARTA_RETIRE_COUNT,
                format!("{retired} of {SPARTA_RETIRE_COUNT} veterans retired"),
            )
        }
        GoalRule::Sakoku => {
            let target = sakoku_target() as i32;
            match player.sakoku_turns {
                None => (0, target, format!("Not closed yet · 0 of {target} turns")),
                Some(n) if (n as i32) < target => {
                    (n as i32, target, format!("{n} of {target} turns closed"))
                }
                Some(_) => (
                    target,
                    target,
                    "The country has stayed closed: holding".to_string(),
                ),
            }
        }
        GoalRule::Broadcast => (0, 1, "The Learning is not shared yet".to_string()),
        GoalRule::ScorchedEarth => {
            let (standing, _, _) = scorched_earth_counts(state, p);
            let target = RUSSIA_SCORCHED_EARTH_MIN_IMPROVEMENTS;
            (
                standing.min(target),
                target,
                format!("{standing} of {target} tile improvements"),
            )
        }
        GoalRule::Colonia => {
            let holds = colonia_holder(state, p) == Some(p);
            match colonia_city(state, p).map(|c| (c.owner, c.name.as_str())) {
                Some((o, name)) if o == p => (1, 1, format!("{name} is your Colonia Victrix")),
                Some((_, name)) => (
                    i32::from(holds),
                    1,
                    format!("A rival holds your Colonia Victrix, {name}"),
                ),
                // Not founded: the meter counts the best melee veteran's level toward the one
                // the founder needs.
                None => {
                    let needed = colonia_level(state.setup.rule_experiments);
                    // Between veterans of the same level, one at full health comes first: only it can found.
                    let (best, healthy) = state
                        .units
                        .values()
                        .filter(|u| {
                            u.owner == p
                                && crate::data::unit_class(u.kind) == Some(UnitClass::Melee)
                        })
                        .map(|u| {
                            let level = crate::rules::promotion::level_for(player.faction, u.xp);
                            (level.min(needed), u.hp >= crate::data::UNIT_HP)
                        })
                        .max()
                        .unwrap_or((0, false));
                    let target = i32::from(needed);
                    (
                        i32::from(best),
                        target,
                        if best >= needed && healthy {
                            format!("A level {target} melee veteran is ready to found it")
                        } else if best >= needed {
                            format!(
                                "Your level {target} melee veteran must heal to full health first"
                            )
                        } else {
                            format!("Your best melee veteran is level {best} of {target}")
                        },
                    )
                }
            }
        }
        GoalRule::Tomb => {
            let target = TOMB_TURNS as i32;
            match tomb_city(state, p).map(|c| (c.owner, c.name.as_str())) {
                Some((o, name)) if o == p => {
                    (target, target, format!("The Royal Tomb stands in {name}"))
                }
                Some((_, name)) => (0, target, format!("A rival holds the Royal Tomb in {name}")),
                None => {
                    let n = player.tomb_turns.min(TOMB_TURNS) as i32;
                    (
                        n,
                        target,
                        if player.tomb_work {
                            format!("Building the Royal Tomb · {n} of {target} turns")
                        } else {
                            format!("{n} of {target} turns of work on the Royal Tomb")
                        },
                    )
                }
            }
        }
    };
    Some(FactionGoalView {
        value,
        target,
        label,
        live,
        done: player.faction_goal_done,
    })
}

#[cfg(test)]
#[path = "goals_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "sakoku_tests.rs"]
mod sakoku_tests;

#[cfg(test)]
#[path = "tomb_tests.rs"]
mod tomb_tests;
