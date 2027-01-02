//! Great deeds: the one act or work of its own that a people's mission may ask for
//! (`missions::Deed::GreatDeed`). This module is the single source for what a deed is (`spec`),
//! whether it stands (`met`) and how far along it is (`view`). It scores nothing by itself: the
//! mission does.
//!
//! A deed is one of three kinds:
//! - **Permanent**: done once, kept for good.
//! - **Live**: stands only while its condition holds (the Swiss hoard; the Walls of
//!   Constantinople).
//! - **Held**: stands in a city that a rival can take (the Yam Relay Station).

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

/// Which great deed a faction has (`default_rule`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GoalRule {
    /// None: no mission of the people asks for one.
    None,
    /// Switzerland: hold the hoard of Gold (Live).
    Hoard,
    /// India: hold the Imperial Diwan's city (Held).
    Diwan,
    /// Byzantium: keep the Walls of Constantinople standing in its original capital (Live).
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
    /// Rome: hold the Colonia Victrix, the city a veteran of `COLONIA_LEVEL` founded beside a rival's
    /// border (Held).
    Colonia,
    /// Egypt: hold the royal tomb, which every city stops to build (Held).
    Tomb,
    /// Inca: hold at least +100 net Food surplus per turn across all owned cities (Live).
    ImperialGranaries,
    /// Mali: The Great Hajj — for 10 consecutive turns while active in the mission's city, all
    /// Gold earned by Malian cities and deposits goes equally to met Gold-using rivals (Permanent).
    Hajj,
}

/// Switzerland: the treasury a hoard needs.
pub const SWISS_HOARD_GOLD: i32 = 5_000;
/// Athens, Share the Signal: free technologies each rival chooses.
pub const SIGNAL_FREE_TECHS: u8 = 3;
/// Sparta, Honour the Fallen: veterans to retire in an Agoge city.
pub const SPARTA_RETIRE_COUNT: i32 = 3;
/// Turns the Celts wait after raising the warbands before they can raise them again.
pub const WILD_COOLDOWN_TURNS: u32 = 10;
/// Sparta, Honour the Fallen: the promotion level a retiring veteran needs.
pub const SPARTA_RETIRE_LEVEL: u8 = 3;

/// Rome, Colonia Victrix: the promotion level its founding veteran needs.
pub const COLONIA_LEVEL: u8 = 2;
/// Rome, Colonia Victrix: the site is beside a rival's border when a rival owns a tile within
/// this many tiles of it, so the new city's first ring touches that border.
pub const COLONIA_BORDER_REACH: i32 = 2;

/// Egypt, the Valley of the Kings: turn ends every city must work on the royal tomb before it
/// stands. The count is kept when the work is paused.
pub const TOMB_TURNS: u32 = 15;
/// Inca, The Imperial Granaries: net Food surplus per turn across all owned cities combined.
pub const INCA_GRANARIES_NET_FOOD: i32 = 100;
/// Mali, The Great Hajj: consecutive turns of diverting all city and deposit Gold to met rivals.
pub const HAJJ_TURNS: u32 = 10;

/// The rules facts of a great deed. Text (names, rule sentences) lives in the app's
/// `FACTION_GOAL`, which reads these numbers from the generated rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GoalSpec {
    pub rule: GoalRule,
    pub kind: GoalKind,
    /// The number the deed counts toward.
    pub target: i32,
    /// What `progress` counts, for a meter's label ("Gold in the treasury").
    pub label: &'static str,
}

/// Each faction's great deed.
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
        Faction::Egypt => GoalRule::Tomb,
        Faction::Rome => GoalRule::Colonia,
        Faction::Inca => GoalRule::ImperialGranaries,
        Faction::Mali => GoalRule::Hajj,
        // No mission of the Aztecs or Russia asks for one.
        _ => GoalRule::None,
    }
}

/// The landmark a city builds for the deed, if it is one.
pub fn deed_building(rule: GoalRule) -> Option<BuildingKind> {
    match rule {
        GoalRule::Hall => Some(BuildingKind::YamRelayStation),
        GoalRule::Diwan => Some(BuildingKind::ImperialDiwan),
        GoalRule::Walls => Some(BuildingKind::WallsOfConstantinople),
        _ => None,
    }
}

/// Empire `p`'s great deed.
pub fn rule(state: &GameState, p: PlayerId) -> GoalRule {
    default_rule(state.player(p).faction)
}

/// The reason a great deed's action gives while no mission under way asks for it.
pub const SWITCHED_OFF: &str = "No mission under way asks for this";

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
        GoalRule::Colonia => Some(FactionRule::RomeGoal),
        GoalRule::Tomb => Some(FactionRule::EgyptGoal),
        GoalRule::ImperialGranaries => Some(FactionRule::IncaGoal),
        GoalRule::Hajj => Some(FactionRule::MaliGoal),
    }
}

/// Whether `--rule-off` switched the goal off.
fn ablated(rules: RuleExperiments, rule: GoalRule) -> bool {
    goal_switch(rule).is_some_and(|r| rules.rule_off(r))
}

/// Whether empire `p`'s great deed can't be worked on now: no mission under way asks for it, or
/// an ablation switched it off.
pub fn switched_off(state: &GameState, p: PlayerId) -> bool {
    ablated(state.setup.rule_experiments, rule(state, p))
        || crate::hire::on(state, p)
        || !crate::missions::great_deed_open(state, p)
}

/// The goal facts of a rule.
pub fn spec_for(rule: GoalRule) -> GoalSpec {
    let goal = |kind, target, label| GoalSpec {
        rule,
        kind,
        target,
        label,
    };
    match rule {
        GoalRule::None => GoalSpec {
            rule,
            kind: GoalKind::Permanent,
            target: 0,
            label: "no great deed",
        },
        GoalRule::Hoard => goal(GoalKind::Live, SWISS_HOARD_GOLD, "Gold in the treasury"),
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
        // The Imperial Granaries: live, +100 net Food surplus per turn across all owned cities.
        GoalRule::ImperialGranaries => goal(
            GoalKind::Live,
            INCA_GRANARIES_NET_FOOD,
            "net Food surplus per turn",
        ),
        // The Great Hajj: permanent, 10 consecutive turns sending all city and deposit Gold to met rivals.
        GoalRule::Hajj => goal(
            GoalKind::Permanent,
            HAJJ_TURNS as i32,
            "consecutive turns of the Great Hajj",
        ),
    }
}

/// The goal facts of a faction's own rule.
pub fn spec(faction: Faction) -> GoalSpec {
    spec_for(default_rule(faction))
}

/// The goal's target.
pub fn target(faction: Faction) -> i32 {
    rule_target(default_rule(faction))
}

/// `target` for a rule.
pub fn rule_target(rule: GoalRule) -> i32 {
    spec_for(rule).target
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
    .filter(|c| crate::limited_wars::owns(state, p, c))
}

/// The city `p` only occupies (Limited wars) that holds its Diwan, Station, Colonia or tomb: the
/// deed is not its own again before a Peace gives it the city.
fn occupied_site(state: &GameState, p: PlayerId) -> Option<&crate::state::City> {
    let hall = || {
        crate::landmarks::site(state, p, BuildingKind::YamRelayStation)
            .and_then(|(at, _)| state.map.get(at)?.city)
    };
    let id = match rule(state, p) {
        GoalRule::Hall => hall().or(state.player(p).hall_city),
        GoalRule::Diwan => state.player(p).diwan_city,
        GoalRule::Colonia => state.player(p).colonia_city,
        GoalRule::Tomb => state.player(p).tomb_city,
        _ => None,
    };
    (state.cities.get(&id?)).filter(|c| c.owner == p && crate::limited_wars::is_occupied(state, c))
}

/// Whether the goal's condition holds, also while the goal is switched off.
pub fn met(state: &GameState, p: PlayerId) -> bool {
    let player = state.player(p);
    match rule(state, p) {
        GoalRule::None => false,
        GoalRule::Hoard => player.gold >= rule_target(GoalRule::Hoard),
        // Actions & sequential deeds: completion sets `faction_goal_done`.
        GoalRule::Broadcast | GoalRule::Retire | GoalRule::Hajj => player.faction_goal_done,
        GoalRule::Diwan => diwan_holder(state, p) == Some(p) && occupied_site(state, p).is_none(),
        GoalRule::Walls => constantinople_walls_city(state, p).is_some(),
        GoalRule::Factories => {
            let cities = crate::limited_wars::owned_cities(state, p).count() as i32;
            cities >= data::GERMANY_GOAL_CITIES && factory_cities(state, p) == cities
        }
        GoalRule::Wild => {
            let (with_camp, owned) = wild_camp_cities(state, p);
            owned >= 1 && with_camp == owned
        }
        GoalRule::Hall => hall_holder(state, p) == Some(p) && occupied_site(state, p).is_none(),
        GoalRule::Colonia => {
            colonia_holder(state, p) == Some(p) && occupied_site(state, p).is_none()
        }
        GoalRule::Tomb => tomb_holder(state, p) == Some(p) && occupied_site(state, p).is_none(),
        GoalRule::ImperialGranaries => {
            inca_net_food(state, p) >= rule_target(GoalRule::ImperialGranaries)
        }
    }
}

/// Inca, The Imperial Granaries: total net Food surplus per turn across all owned cities
/// (after population upkeep and Mit'a army Food upkeep).
pub fn inca_net_food(state: &GameState, p: PlayerId) -> i32 {
    crate::limited_wars::owned_cities(state, p)
        .filter(|c| c.resistance == 0 && !crate::limited_wars::is_occupied(state, c))
        .map(|c| crate::economy::city_totals(state, c).food - data::FOOD_PER_POP * c.population)
        .sum()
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
    for c in crate::limited_wars::owned_cities(state, p) {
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

/// Cities of `p` with a Ruhr Foundry standing, including cities in resistance.
pub fn factory_cities(state: &GameState, p: PlayerId) -> i32 {
    crate::limited_wars::owned_cities(state, p)
        .filter(|c| data::has_building(&c.buildings, BuildingKind::Forge))
        .count() as i32
}

/// Byzantium empire `p`'s original capital while it owns it with the Walls of Constantinople
/// standing: the goal's condition. A capture destroys them (`rules::battle::capture_one`), so no
/// other empire ever holds them.
pub fn constantinople_walls_city(state: &GameState, p: PlayerId) -> Option<&crate::state::City> {
    crate::limited_wars::owned_cities(state, p)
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
/// veteran of `COLONIA_LEVEL` or higher on a site beside a rival's border, while none stands.
pub fn founds_colonia(state: &GameState, unit: &Unit) -> bool {
    crate::data::unit_class(unit.kind) == Some(UnitClass::Melee)
        && crate::rules::promotion::level_for(state.player(unit.owner).faction, unit.xp)
            >= COLONIA_LEVEL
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
/// veteran of `COLONIA_LEVEL` or higher while the goal is open.
pub fn known_colonia_founder(view: &crate::view::PlayerView, unit: &crate::view::UnitView) -> bool {
    unit.owner == view.me
        && crate::data::unit_class(unit.kind) == Some(UnitClass::Melee)
        && unit.level >= COLONIA_LEVEL
        && known_colonia_open(view)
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
    let own = || crate::limited_wars::owned_cities(state, p);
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

/// Met rivals of `p` who can receive Gold from Mali's Great Hajj: living empires on another team
/// that `p` has met and that can hold Gold (excluding teammates and no-Gold empires like Inca).
pub fn hajj_recipients(state: &GameState, p: PlayerId) -> Vec<PlayerId> {
    let off = state.setup.rule_experiments.faction_rules_off;
    let team = state.team_of(p);
    state
        .players
        .iter()
        .filter(|q| {
            q.alive
                && q.team != team
                && !data::no_gold_rules(off, q.faction)
                && state.diplomacy.as_ref().is_none_or(|d| d.met(team, q.team))
        })
        .map(|q| q.id)
        .collect()
}

/// Whether empire `p`'s Great Hajj is actively running this turn: its Great Deed mission is active
/// in a city `p` still owns (not occupied), the deed is not done or ablated, and at least one
/// eligible met rival exists to receive the Gold.
pub fn hajj_active(state: &GameState, p: PlayerId) -> bool {
    !p.is_barbarian()
        && rule(state, p) == GoalRule::Hajj
        && !state.player(p).faction_goal_done
        && !switched_off(state, p)
        && crate::missions::great_deed_city(state, p)
            .and_then(|id| state.cities.get(&id))
            .is_some_and(|c| crate::limited_wars::owns(state, p, c))
        && !hajj_recipients(state, p).is_empty()
}

/// End of turn for Mali's Great Hajj: increments consecutive turns while active; resets to 0 if
/// interrupted or no eligible rival exists. Returns `Some(true)` on completing `HAJJ_TURNS`,
/// `Some(false)` when an active Hajj ends before finishing, or `None` otherwise.
pub fn hajj_turn_end(state: &mut GameState, p: PlayerId, started_this_turn: bool) -> Option<bool> {
    if rule(state, p) != GoalRule::Hajj || state.player(p).faction_goal_done {
        return None;
    }
    if !state.player(p).alive || !hajj_active(state, p) {
        let was_running = state.player(p).hajj_turns > 0 || started_this_turn;
        let player = state.player_mut(p);
        player.hajj_turns = 0;
        player.hajj_last_paid.clear();
        return was_running.then_some(false);
    }
    let player = state.player_mut(p);
    player.hajj_turns += 1;
    if player.hajj_turns >= HAJJ_TURNS {
        player.faction_goal_done = true;
        player.hajj_last_paid.clear();
        return Some(true);
    }
    None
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
    let occupied = occupied_site(state, p);
    let (value, target, label) = match rule {
        GoalRule::None => unreachable!("no goal has no view"),
        _ if let Some(c) = occupied => {
            let turns = if rule == GoalRule::Tomb {
                TOMB_TURNS as i32
            } else {
                1
            };
            (0, turns, crate::limited_wars::occupied_refusal(&c.name))
        }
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
            let cities = crate::limited_wars::owned_cities(state, p).count() as i32;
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
        GoalRule::Broadcast => (0, 1, "The Learning is not shared yet".to_string()),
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
                    let needed = COLONIA_LEVEL;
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
        GoalRule::Hajj => {
            let target = HAJJ_TURNS as i32;
            let n = if player.faction_goal_done {
                target
            } else {
                player.hajj_turns.min(HAJJ_TURNS) as i32
            };
            (n, target, format!("The Great Hajj · {n} of {target} turns"))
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
#[path = "tomb_tests.rs"]
mod tomb_tests;
