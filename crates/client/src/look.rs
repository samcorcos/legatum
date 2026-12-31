//! What the player is told about a rival's or teammate's city (TS `foreignCity.ts`, `capitalMark.ts`,
//! `goalCities.ts`, `bombard.ts`) and what a resource gives (`resources.ts`). Everything is read from the
//! `PlayerView`, which already leaves out what the player may not know.

use crate::city::nile_yields;
use crate::diplomacy::{unmet_team, war_declaration};
use crate::founding::empire_if_met as empire;
use crate::pickers::{item_name, unit_name};
use crate::rel::{at_war, relation_with, team_of};
use crate::report::cap;
use crate::supply::{a_works, resource_users, supply_per_deposit, supply_per_mine};
use legatum_core::diplomacy::{RelationState, possessive_of};
use legatum_core::resources::{self, Resource};
use legatum_core::rules::bombard::POPULATION_FLOOR;
use legatum_core::view::{CityView, GoalCityView, PlayerView};
use legatum_core::{
    BuildingKind, CityId, Faction, Order, PlayerId, ProductionItem, TeamId, TechId, UnitId,
    UnitKind, Yields, data, improvements,
};
use serde::Serialize;

/// The view's faction, None when it lists no such player.
fn faction(view: &PlayerView, id: PlayerId) -> Option<Faction> {
    view.players.iter().find(|p| p.id == id).map(|p| p.faction)
}

fn my_faction(view: &PlayerView) -> Option<Faction> {
    faction(view, view.me)
}

/// The viewer knows whose this is: its own, the barbarians', or an empire it has met.
fn met(view: &PlayerView, id: PlayerId) -> bool {
    id.is_barbarian() || team_of(view, id).is_none_or(|t| !unmet_team(view, t))
}

/// The empire's people, None for one not met.
pub fn met_faction(view: &PlayerView, id: PlayerId) -> Option<Faction> {
    faction(view, id).filter(|_| met(view, id))
}

/// The unit's name as its people call it; the plain kind for an empire not met ("Legionary" would name Rome).
pub fn kind_name(view: &PlayerView, owner: PlayerId, kind: UnitKind) -> &'static str {
    if met(view, owner) {
        unit_name(view, owner, kind)
    } else {
        data::unit_name(kind)
    }
}

/// The owner's name for its Walls (TS `itemName` of Walls).
fn walls_name(view: &PlayerView, owner: PlayerId) -> String {
    item_name(
        &ProductionItem::Building {
            building: BuildingKind::Walls,
        },
        met_faction(view, owner),
    )
}

/// "+2 Food, +1 Gold", in the web's order; empty for nothing.
fn gains(y: Yields) -> String {
    [
        (y.food, "Food"),
        (y.production, "Production"),
        (y.gold, "Gold"),
        (y.science, "Science"),
    ]
    .iter()
    .filter(|(n, _)| *n != 0)
    .map(|(n, w)| format!("+{n} {w}"))
    .collect::<Vec<_>>()
    .join(", ")
}

/// TS `resourceBenefitLines`.
pub fn resource_benefit_lines(view: &PlayerView, r: Resource) -> Vec<String> {
    let me = my_faction(view);
    let strategic = resources::is_strategic(r);
    let revealed_by = resources::revealed_by(view.rule_experiments, r);
    let gain = improvements::resource_yields(view.rule_experiments, r, |t| {
        view.research.known.contains(&t) || Some(t) == revealed_by
    });
    let gain = me.map_or(gain, |f| nile_yields(view, f, gain));
    let bonus = gains(gain);
    let mut lines = Vec::new();
    if !bonus.is_empty() {
        lines.push(format!("{bonus} with {}", a_works(r)));
    } else if !strategic {
        // TS `emptyBonusLine`.
        lines.push(match me {
            Some(Faction::Inca) if r == Resource::Copper => format!(
                "Nothing to build here until {}: the Inca use no Gold",
                data::tech_name(TechId::SteamPower)
            ),
            Some(Faction::Inca) => "Nothing to build here: the Inca use no Gold".into(),
            _ => "Nothing to build here: you have no Production".into(),
        });
    }
    if strategic {
        let each = supply_per_deposit(me);
        lines.push(format!(
            "+{each} {} a turn inside your borders, +{} with {}",
            resources::name(r),
            each + supply_per_mine(me),
            a_works(r)
        ));
        if let Some(users) = resource_users(r, me) {
            lines.push(format!("Used by {users}"));
        }
    }
    lines
}

// ---- a goal's city ----

/// The public goals that stand in a city: Rome's Colonia Victrix and Egypt's Royal Tomb.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GoalCity {
    Colonia,
    Tomb,
}

impl GoalCity {
    fn title(self) -> &'static str {
        match self {
            GoalCity::Colonia => "Colonia Victrix",
            GoalCity::Tomb => "Royal Tomb",
        }
    }
}

fn goal_cities(view: &PlayerView) -> impl Iterator<Item = (GoalCity, &GoalCityView)> {
    let colonias = view.colonias.iter().map(|g| (GoalCity::Colonia, g));
    colonias.chain(view.royal_tombs.iter().map(|g| (GoalCity::Tomb, g)))
}

/// TS `goalCityLine`: whose great deed stands here. It scores only through its mission.
fn goal_city_line(view: &PlayerView, kind: GoalCity, g: &GoalCityView) -> String {
    let whose = if g.of == view.me {
        "Your".to_string()
    } else {
        possessive_of(&empire(view, g.of))
    };
    format!("{}.", cap(&format!("{whose} {}", kind.title())))
}

// ---- a city that is not yours ----

/// An original capital's sentence (TS `capitalLine`).
fn capital_line(view: &PlayerView, city: &CityView) -> Option<String> {
    if !city.original_capital {
        return None;
    }
    let founder = city.original_capital_of.unwrap_or(city.owner);
    let took = |p: &legatum_core::view::PlayerPublic| {
        p.capitals_taken.iter().any(|(id, _)| *id == city.id)
    };
    // Limited wars: nobody scores an occupied city until Peace gives it an owner.
    if city.occupied_from.is_some() {
        let whose = if founder == view.me {
            "Your".to_string()
        } else {
            cap(&possessive_of(&self::empire(view, founder)))
        };
        return Some(format!(
            "{whose} original capital. A captor that keeps it at Peace scores 1 VP."
        ));
    }
    if founder == view.me {
        return Some("Your original capital. A rival that keeps it at Peace scores 1 VP.".into());
    }
    let empire = self::empire(view, founder);
    let whose = cap(&possessive_of(&empire));
    if team_of(view, founder) == Some(view.team) {
        return Some(format!(
            "Your teammate's original capital ({empire}). A rival that keeps it at Peace scores 1 VP."
        ));
    }
    if view
        .players
        .iter()
        .any(|p| p.id != view.me && p.team == view.team && took(p))
    {
        return Some(format!(
            "{whose} original capital. Your teammate scores 1 VP while holding it."
        ));
    }
    // True of Byzantium's capital too, which is yours without a Peace (#4553).
    if crate::diplomacy::unmet_player(view, founder) {
        return Some(format!(
            "{whose} original capital. It scores 1 VP once it is yours."
        ));
    }
    Some(format!(
        "{whose} original capital. Keep it at Peace to score 1 VP."
    ))
}

/// TS `replacementKickerLine`.
fn replacement_line(view: &PlayerView, city: &CityView) -> Option<String> {
    if !city.visible || !city.is_capital || city.original_capital {
        return None;
    }
    let lost = view
        .cities
        .iter()
        .find(|c| {
            c.original_capital && c.original_capital_of == Some(city.owner) && met(view, city.owner)
        })
        .map_or("the original capital was lost".to_string(), |c| {
            format!("{} fell", c.name)
        });
    Some(format!("Capital since {lost}. Capturing it scores no VP."))
}

/// TS `cityExposed`: seen at 0 health with no military unit of its side inside.
fn city_exposed(view: &PlayerView, city: &CityView) -> bool {
    let side = team_of(view, city.owner);
    city.visible
        && city.hp <= 0
        && !view
            .units
            .iter()
            .any(|u| u.military && u.pos == city.pos && team_of(view, u.owner) == side)
}

/// TS `cityAtFloor`: exposed with its last population, which ranged attacks can't kill (#4380).
pub(crate) fn city_at_floor(view: &PlayerView, city: &CityView) -> bool {
    city.population <= POPULATION_FLOOR && city_exposed(view, city)
}

/// TS `cityExposedLine`: at 0 health with nobody inside, another empire's unit included: it may defend the city.
fn exposed_line(view: &PlayerView, city: &CityView) -> Option<&'static str> {
    let guarded = view.units.iter().any(|u| u.military && u.pos == city.pos);
    if guarded || !city_exposed(view, city) {
        return None;
    }
    let side = team_of(view, city.owner);
    Some(if side == Some(view.team) {
        if city.population <= POPULATION_FLOOR {
            "Undefended: an enemy melee unit can capture it. Move a unit in."
        } else {
            "Undefended: each hit kills 1 population, down to 1. Move a unit in: it takes the hits first."
        }
    } else if city.population <= POPULATION_FLOOR {
        "Undefended: ranged attacks can't kill its last population. Move a melee unit in to take it."
    } else {
        "Undefended: each hit kills 1 population, down to 1. A melee unit can capture it."
    })
}

/// Whether the city fires (TS `cityFireStatus`); None for one with no Walls, which never does.
fn fire_line(view: &PlayerView, city: &CityView) -> Option<String> {
    if !city.walls {
        return None;
    }
    if !legatum_core::combat::city_can_fire(city.walls, city.hp) {
        return Some("0 health: can't fire".into());
    }
    Some(format!(
        "{}: fires at one enemy within 2 tiles each turn",
        walls_name(view, city.owner)
    ))
}

/// The lines a city can wear, each as its web helper says it (parity: `app/src/client.wasm.test.ts`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CityWords {
    pub city: CityId,
    pub capital: Option<String>,
    pub replaced: Option<String>,
    pub exposed: Option<&'static str>,
    pub fire: Option<String>,
    pub goal: Option<String>,
    pub choice: Option<CityChoice>,
}

/// Every city that is not the viewer's, with `attacker` in hand.
pub fn city_words(view: &PlayerView, orders: &[Order], attacker: Option<UnitId>) -> Vec<CityWords> {
    let foreign = view.cities.iter().filter(|c| c.owner != view.me);
    foreign
        .map(|c| CityWords {
            city: c.id,
            capital: capital_line(view, c),
            replaced: replacement_line(view, c),
            exposed: exposed_line(view, c),
            fire: fire_line(view, c).filter(|_| c.visible),
            goal: goal_cities(view)
                .find(|g| g.1.city == c.id)
                .map(|(kind, g)| goal_city_line(view, kind, g)),
            choice: city_choice(view, orders, c, attacker),
        })
        .collect()
}

/// What the unit that was in hand can do to a rival's city (TS `foreignCityChoice`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CityChoice {
    pub team: TeamId,
    pub relation: RelationState,
    /// War on it is queued this turn.
    pub declared: bool,
    /// Why War can't be declared; None when it can, or is on.
    pub no_war: Option<String>,
    pub unit: Option<UnitId>,
    /// It fires at the city rather than walking in.
    pub ranged: bool,
    /// It can do both (the Keshig).
    pub bow: bool,
    pub tiles: i32,
    pub in_range: bool,
    pub can_attack: bool,
    pub can_shoot: bool,
}

impl CityChoice {
    pub fn at_war(&self) -> bool {
        self.relation == RelationState::War
    }

    /// The attack would ask to declare War first.
    pub fn asks(&self) -> bool {
        !self.at_war() && !self.declared
    }

    /// War with it is on, queued, or can be declared.
    pub fn war_open(&self) -> bool {
        !self.asks() || self.no_war.is_none()
    }
}

/// Where the player stands with the city's empire and what `attacker` can do; None for the player's own team's
/// cities and once the game is over.
pub fn city_choice(
    view: &PlayerView,
    orders: &[Order],
    city: &CityView,
    attacker: Option<UnitId>,
) -> Option<CityChoice> {
    let team = team_of(view, city.owner).filter(|t| *t != view.team && !view.finished)?;
    let relation = if at_war(view, city.owner) {
        RelationState::War
    } else {
        relation_with(view, team).unwrap_or(RelationState::Peace)
    };
    let war = war_declaration(view, team);
    let declared = relation != RelationState::War
        && war.is_ok()
        && orders
            .iter()
            .any(|o| matches!(o, Order::DeclareWar { against, .. } if *against == team));
    let mut choice = CityChoice {
        team,
        relation,
        declared,
        no_war: war.err().filter(|_| relation != RelationState::War),
        unit: None,
        ranged: false,
        bow: false,
        tiles: 0,
        in_range: false,
        can_attack: false,
        can_shoot: false,
    };
    if let Some(u) = attacker.and_then(|id| {
        view.units
            .iter()
            .find(|u| u.id == id && u.owner == view.me && u.military && u.occupation_lock.is_none())
    }) {
        choice.unit = Some(u.id);
        choice.bow = u.ranged > 0 && data::attacks_in_melee(u.kind);
        choice.ranged = u.ranged > 0 && !choice.bow;
        choice.tiles = u.pos.distance(city.pos);
        let reach = if choice.ranged {
            u.range
        } else {
            u.max_moves.max(1)
        };
        choice.in_range = choice.tiles <= reach;
        choice.can_attack = choice.in_range && choice.war_open();
        choice.can_shoot = choice.bow && choice.tiles <= u.range && choice.war_open();
    }
    Some(choice)
}
