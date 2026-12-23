//! What the phone says about a place that is not yours to order: the tile card (TS `app/src/ui/TileCard.tsx`, the
//! phone's long press), a rival's or teammate's city (`app/src/mobile/trays/CityLookTray.tsx`, `foreignCity.ts`,
//! `capitalMark.ts`, `goalCities.ts`, `bombard.ts`) and their unit (the other half of
//! `app/src/mobile/trays/UnitTray.tsx`). Everything is read from the `PlayerView`, which already leaves out what
//! the player may not know; what it remembers of a place out of sight is said to be old.

use crate::city::{nile_yields, tile_yields, yields_words};
use crate::diplomacy::{living_rival, unmet_team, verb_for, war_declaration};
use crate::founding::empire_of_player;
use crate::pickers::{item_name, unit_name};
use crate::purchase::{CityBuyOffer, city_buy_offer};
use crate::rel::{at_war, relation_with, team_of};
use crate::report::cap;
use crate::supply::{
    a_works, empire_holds, place_name, resource_users, supply_per_deposit, supply_per_mine,
};
use crate::unit_facts::{ClassRule, StatTile, unit_facts};
use legatum_core::diplomacy::{RelationState, possessive_of};
use legatum_core::experiments::FactionRule;
use legatum_core::landmarks::Landmark;
use legatum_core::resources::{self, Resource, ResourceClass};
use legatum_core::view::{CityView, GoalCityView, PlayerView, TileView, UnitView};
use legatum_core::wonders::Wonder;
use legatum_core::{
    BuildingKind, CityId, Faction, Hex, Order, PlayerId, ProductionItem, TeamId, TechId, Terrain,
    UnitId, UnitKind, Yields, data, improvements,
};
use serde::Serialize;

/// How a line reads: plainly, quietly, as good news or as a loss or danger.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    Plain,
    Muted,
    Good,
    Bad,
}

/// One line of a card. `icon` names an icon of the game's set.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LookLine {
    pub text: String,
    pub tone: Tone,
    pub icon: Option<&'static str>,
}

fn line(tone: Tone, text: impl Into<String>) -> LookLine {
    LookLine {
        text: text.into(),
        tone,
        icon: None,
    }
}

fn with_icon(icon: &'static str, tone: Tone, text: impl Into<String>) -> LookLine {
    LookLine {
        icon: Some(icon),
        ..line(tone, text)
    }
}

/// Where the player stands with another empire: "war", "peace" or "alliance", and its word.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RelationTag {
    pub kind: &'static str,
    pub text: &'static str,
}

/// Whose something is: the empire's words, its people (for a portrait) and where the player stands with it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Whose {
    /// "Your territory", "Rome", "Barbarians", "City of Anna".
    pub text: String,
    pub faction: Option<Faction>,
    pub relation: Option<RelationTag>,
}

/// The tile card's lead picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TilePicture {
    Resource(Resource),
    Wonder(Wonder),
    Landmark(BuildingKind),
}

/// Something standing on the tile, as a row that opens it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Occupant {
    pub city: Option<CityId>,
    pub unit: Option<UnitId>,
    /// Yours to select; anything else opens its look.
    pub own: bool,
    /// "Your Spearman", "Roman Legionary", "Barbarian Archer"; a city's name.
    pub name: String,
    /// "100 health · strength 20"; "3 population · strength 28"; "Out of sight".
    pub detail: String,
}

/// The tile card.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TileLook {
    pub hex: Hex,
    /// What leads the card: the landmark, the natural wonder, the resource or the terrain.
    pub name: String,
    /// "Strategic resource", "Natural wonder · last seen", "Wonder tile · Rome".
    pub kind: Option<String>,
    /// "2 tiles NE of Bern"; None on a city's own tile.
    pub place: Option<String>,
    #[serde(skip)]
    pub picture: Option<TilePicture>,
    /// What the resource, the wonder or the improvement does.
    pub about: Vec<LookLine>,
    /// The terrain, when something else leads the card.
    pub terrain: Option<String>,
    /// "2 Food · 1 Production"; None when the tile gives nothing ("No yield") or its land is unknown.
    pub yields: Option<String>,
    /// The land is known, so the card can say what it yields.
    pub explored: bool,
    pub owner: Option<Whose>,
    /// The movement cost, the river, and what holds the tile.
    pub lines: Vec<LookLine>,
    /// The city and the units on it.
    pub here: Vec<Occupant>,
}

/// A bar with its figures.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Bar {
    pub now: i32,
    pub max: i32,
}

/// A rival's or a teammate's city.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CityLook {
    pub city: CityId,
    pub name: String,
    pub owner: Whose,
    /// In sight now: its figures are current. Out of sight they are left out.
    pub visible: bool,
    pub population: Option<i32>,
    pub strength: Option<i32>,
    pub health: Option<Bar>,
    /// Its Walls' bar, when they stand and it is in sight.
    pub walls: Option<Bar>,
    /// The owner's name for them ("Alpine Redoubt").
    pub walls_name: String,
    /// The Walls of Constantinople are breached.
    pub walls_breached: bool,
    /// Whether it fires at units ("Walls: fires at units within 2 tiles").
    pub fire: Option<LookLine>,
    /// The one line that matters most now.
    pub line: Option<LookLine>,
    /// More on that line, in a sentence.
    pub why: Option<String>,
    /// The armed units inside that the player sees.
    pub garrison: Vec<Occupant>,
    /// "+120 Gold if taken".
    pub bounty: Option<String>,
    /// The attack with the unit that was in hand: "Attack", "Charge…".
    pub attack: Option<String>,
    /// Its shot, for a unit that can do both.
    pub shoot: Option<String>,
    /// Byzantium's price.
    pub buy: Option<CityBuyOffer>,
    /// War can be declared on its empire this turn, with no attack at hand.
    pub declare_war: bool,
    /// The empire whose diplomacy page opens; None for a teammate.
    pub diplomacy: Option<TeamId>,
}

/// Another player's unit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UnitLook {
    pub unit: UnitId,
    pub kind: UnitKind,
    /// Its veteran name, else what it is.
    pub name: String,
    /// What it is, when it has a name of its own.
    pub what: Option<String>,
    pub owner: Whose,
    pub hp: i32,
    /// Strength, ranged strength, moves and health.
    pub tiles: Vec<StatTile>,
    /// "Melee line · Classical era".
    pub class_words: String,
    /// What its class does in a fight; None for a teammate's unit, which you never fight.
    pub class_rule: Option<ClassRule>,
    /// "Level 2 · +20% strength".
    pub rank: Option<String>,
    /// What it is known to do: its kind's rules, its rest, a city it holds down.
    pub lines: Vec<LookLine>,
}

const BARBARIANS: &str = "Barbarians";

/// The view's faction, None when it lists no such player.
fn faction(view: &PlayerView, id: PlayerId) -> Option<Faction> {
    view.players.iter().find(|p| p.id == id).map(|p| p.faction)
}

fn my_faction(view: &PlayerView) -> Option<Faction> {
    faction(view, view.me)
}

/// An empire that never uses Gold is paid otherwise (TS `isNoGoldPlayer`).
fn no_gold(view: &PlayerView) -> bool {
    !crate::diplomacy::uses_gold(view)
}

/// TS `relationKindOf`: None for the viewer's own team and for barbarians.
fn relation_of(view: &PlayerView, owner: PlayerId) -> Option<RelationTag> {
    let team = team_of(view, owner).filter(|t| *t != view.team)?;
    let (kind, text) = if at_war(view, owner) {
        ("war", "War")
    } else if relation_with(view, team) == Some(RelationState::Alliance) {
        ("alliance", "Alliance")
    } else {
        ("peace", "Peace")
    };
    Some(RelationTag { kind, text })
}

/// The owner's name for its Walls (TS `itemName` of Walls).
fn walls_name(view: &PlayerView, owner: PlayerId) -> String {
    item_name(
        &ProductionItem::Building {
            building: BuildingKind::Walls,
        },
        faction(view, owner),
    )
}

fn walls_level(city: &CityView) -> &'static str {
    data::wall_level_label(city.walls_level.max(1))
}

fn count(n: i32, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

// ---- the tile card ----

/// TS `isDormant` and `offersImprovement`: your resource still waiting for its works.
fn dormant(view: &PlayerView, tile: &TileView, r: Resource) -> bool {
    let me = my_faction(view);
    let offered = !(me == Some(Faction::Egypt) && r == Resource::Stone)
        && !(me == Some(Faction::Inca)
            && r == Resource::Copper
            && !view.research.known.contains(&TechId::SteamPower));
    tile.owner == Some(view.me)
        && tile
            .improvement
            .is_none_or(|i| i.kind != improvements::kind_for(r))
        && offered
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
    let revealed_by = resources::stats(r).revealed_by;
    let gain = improvements::resource_yields(r, |t| {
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
            "Supplies {each} {} inside your borders, {} with {}",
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

/// Your city that builds on the tile: the one whose territory holds it, else the nearest.
fn builder(view: &PlayerView, hex: Hex) -> Option<&CityView> {
    let holds = |c: &CityView| {
        c.detail
            .as_ref()
            .is_some_and(|d| d.territory.contains(&hex))
    };
    view.cities
        .iter()
        .filter(|c| c.owner == view.me)
        .min_by_key(|c| (!holds(c), c.pos.distance(hex)))
}

/// What the tile's resource waits for, or who has it (TS `resourceStatus`).
fn resource_status(view: &PlayerView, hex: Hex, tile: &TileView, r: Resource) -> Option<LookLine> {
    let kind = improvements::kind_for(r);
    let strategic = resources::is_strategic(r);
    let mine = tile.owner == Some(view.me);
    if let Some(built) = tile.improvement.filter(|i| i.kind == kind) {
        let name = improvements::name(built.kind, built.upgraded);
        return Some(if built.pillaged {
            let supply = if strategic { " or improved supply" } else { "" };
            line(
                Tone::Bad,
                format!(
                    "{name} (pillaged): no resource bonus{supply} until repaired{}",
                    repair_from(view, hex, mine)
                ),
            )
        } else {
            line(
                Tone::Plain,
                format!("{name}: the resource is yielding its bonus"),
            )
        });
    }
    let Some(owner) = tile.owner else {
        return Some(line(
            Tone::Plain,
            if strategic {
                "Unclaimed: bring it inside your borders"
            } else {
                "Unclaimed: bring it inside your borders to improve it"
            },
        ));
    };
    if !mine {
        let empire = empire_of_player(view, owner);
        if !strategic {
            return Some(line(Tone::Plain, format!("In {empire} territory")));
        }
        let people = empire.split(" · ").next().unwrap_or(&empire).to_string();
        let lacked = view.supply.iter().any(|s| {
            s.resource == r && s.revealed && (s.supplied.total == 0 || !s.idle.is_empty())
        });
        let need = if lacked {
            format!(
                " You have no {} yet: take it or find another.",
                resources::name(r)
            )
        } else {
            String::new()
        };
        return Some(line(
            Tone::Plain,
            format!("{} this deposit.{need}", empire_holds(&[people])),
        ));
    }
    dormant(view, tile, r).then(|| {
        let from = builder(view, hex).map_or("a city".to_string(), |c| c.name.clone());
        let build = format!(
            "build the {} from {}'s production list",
            improvements::name(kind, false),
            from
        );
        if strategic {
            let bonus = resources::stats(r).bonus;
            let word = [
                (bonus.food, "Food"),
                (bonus.production, "Production"),
                (bonus.gold, "Gold"),
                (bonus.science, "Science"),
            ]
            .iter()
            .find(|(n, _)| *n > 0)
            .map_or("yield", |(_, w)| *w);
            line(Tone::Plain, format!("Its {word} bonus is dormant: {build}"))
        } else {
            line(Tone::Bad, format!("Dormant: {build}"))
        }
    })
}

fn repair_from(view: &PlayerView, hex: Hex, mine: bool) -> String {
    builder(view, hex)
        .filter(|_| mine)
        .map(|c| format!(" from {}'s production list", c.name))
        .unwrap_or_default()
}

/// A Farm, Mine or Lumber Mill on land with no resource of its own (TS `terrainImprovementStatus`).
fn improvement_status(view: &PlayerView, hex: Hex, tile: &TileView) -> Option<LookLine> {
    let built = tile.improvement?;
    if tile.wonder.is_some()
        || tile.landmark.is_some()
        || tile
            .resource
            .is_some_and(|r| improvements::kind_for(r) == built.kind)
    {
        return None;
    }
    let name = improvements::name(built.kind, built.upgraded);
    if built.pillaged {
        let mine = tile.owner == Some(view.me);
        return Some(line(
            Tone::Bad,
            format!(
                "{name} (pillaged): no bonus until repaired{}",
                repair_from(view, hex, mine)
            ),
        ));
    }
    let mut y = improvements::terrain_base_yields(built.kind);
    if built.upgraded {
        y += improvements::terrain_upgrade_yields(built.kind);
    }
    if let Some(f) = my_faction(view) {
        y = nile_yields(view, f, y);
    }
    let gives = gains(y);
    Some(line(
        Tone::Plain,
        if gives.is_empty() {
            format!("{name}: improved")
        } else {
            format!("{name}: {gives}")
        },
    ))
}

fn wonder_yield(wonder: Wonder) -> &'static str {
    let y = wonder.bonus(Yields::new(4, 4, 4, 4));
    match (y.food, y.production, y.gold) {
        (n, ..) if n > 0 => "Food",
        (_, n, _) if n > 0 => "Production",
        (.., n) if n > 0 => "Gold",
        _ => "Science",
    }
}

/// The natural wonder's bonus, who has it, and the discovery reward (TS `WonderLead`).
fn wonder_lines(view: &PlayerView, hex: Hex, tile: &TileView, wonder: Wonder) -> Vec<LookLine> {
    let word = wonder_yield(wonder);
    let holder = view.cities.iter().find_map(|c| {
        let d = c.detail.as_ref()?;
        d.territory.contains(&hex).then_some((c, d))
    });
    let held = match (tile.owner, holder) {
        (None, _) => line(
            Tone::Plain,
            "Unclaimed: grow a city's borders over it to own it.",
        ),
        (Some(_), Some((city, detail))) => {
            // What it adds, from the city's own breakdown.
            let label = format!("{} (+25%)", wonder.name());
            let amount = detail
                .yields
                .sources
                .iter()
                .find(|s| s.label == label)
                .map_or(0, |s| {
                    s.yields.food + s.yields.production + s.yields.gold + s.yields.science
                });
            let adds = if amount > 0 {
                format!(": +{amount} {word} each turn")
            } else {
                String::new()
            };
            line(
                Tone::Good,
                format!("Held by your city {}{adds}.", city.name),
            )
        }
        (Some(owner), None) => line(
            Tone::Plain,
            format!("Held by {}.", empire_of_player(view, owner)),
        ),
    };
    let (gold, science) = wonder.discovery();
    let found = if tile.wonder_found {
        "Discovery reward already paid.".to_string()
    } else if gold > 0 && !no_gold(view) {
        format!("Earn {gold} Gold if your unit or city sees it first.")
    } else {
        format!(
            "Earn {} Science if your unit or city sees it first.",
            science.max(legatum_core::wonders::DISCOVERY_SCIENCE)
        )
    };
    vec![
        line(
            Tone::Plain,
            format!("The city that owns this tile gets +25% {word}."),
        ),
        held,
        line(Tone::Muted, found),
    ]
}

fn landmark_line(owner: Option<Faction>, landmark: &Landmark) -> String {
    let building = landmark.building;
    let first = if data::is_great_work(building) {
        let stats = owner.map_or_else(
            || data::building_stats(building),
            |f| data::building_stats_for(f, building),
        );
        let gives = gains(stats.yields);
        format!(
            "Its builder scores +{} VP while holding this tile.{}",
            legatum_core::scoring::GREAT_WORK_VP,
            if gives.is_empty() {
                String::new()
            } else {
                format!(" Its city gets {gives}.")
            }
        )
    } else {
        "This landmark follows its tile owner.".into()
    };
    format!(
        "{first} The tile gives no Food, Production, Gold or Science while the landmark stands."
    )
}

/// "Costs 2 moves · +3 defence" (TS `tilecard-row`).
fn moves_line(view: &PlayerView, hex: Hex, tile: &TileView, terrain: Terrain) -> String {
    let rough = my_faction(view) == Some(Faction::Inca)
        && !view
            .rule_experiments
            .faction_rules_off
            .contains(FactionRule::IncaTerrainMobility)
        && matches!(terrain, Terrain::Hills | Terrain::Forest);
    let cost = view.tile_move_cost_for(view.me, hex);
    let off_road = if rough { Some(1) } else { terrain.move_cost() };
    let moves = match (cost, off_road) {
        (None, _) => "Land units can't enter".into(),
        (Some(_), Some(off)) if tile.road != 0 => format!("Road · costs 1 move ({off} off road)"),
        (Some(n), _) => format!("Costs {}", count(if rough { 1 } else { n }, "move")),
    };
    let defence = terrain.defense_bonus();
    if defence > 0 {
        format!("{moves} · +{defence} defence")
    } else {
        moves
    }
}

/// "Your Spearman", "Barbarian Archer", "Roman Legionary" (TS `ownedName`).
fn owned_unit_name(view: &PlayerView, u: &UnitView) -> String {
    let unit = unit_name(view, u.owner, u.kind);
    if u.owner.is_barbarian() {
        return format!("Barbarian {unit}");
    }
    if u.owner == view.me {
        return format!("Your {unit}");
    }
    let adjective = faction(view, u.owner).map_or("Rival", data::faction_adjective);
    if unit.starts_with(&format!("{adjective} ")) {
        unit.into()
    } else {
        format!("{adjective} {unit}")
    }
}

fn unit_row(view: &PlayerView, u: &UnitView) -> Occupant {
    let what = owned_unit_name(view, u);
    let mut detail = format!("{} health", u.hp);
    if u.military {
        detail += &format!(" · strength {}", u.strength);
    }
    if u.fortify > 0 {
        detail += &format!(" · resting defence +{}", u.fortify);
    }
    Occupant {
        city: None,
        unit: Some(u.id),
        own: u.owner == view.me,
        name: match &u.name {
            Some(name) => format!("{name} · {what}"),
            None => what,
        },
        detail,
    }
}

fn city_row(view: &PlayerView, c: &CityView) -> Occupant {
    Occupant {
        city: Some(c.id),
        unit: None,
        own: c.owner == view.me,
        name: c.name.clone(),
        detail: if c.visible {
            format!("{} population · strength {}", c.population, c.strength)
        } else if c.walls {
            format!(
                "{} {} · out of sight",
                walls_name(view, c.owner),
                walls_level(c)
            )
        } else {
            "Out of sight".into()
        },
    }
}

/// The tile card for `hex`; None where nothing is known of it (TS `TileCard` returns null).
pub fn tile_look(view: &PlayerView, hex: Hex) -> Option<TileLook> {
    let tile = view.tile(hex)?;
    let goals: Vec<LookLine> = goal_cities(view)
        .filter(|g| g.1.at == hex)
        .map(|(kind, g)| with_icon(kind.icon(), Tone::Plain, goal_city_line(view, kind, g)))
        .collect();
    let blank = TileLook {
        hex,
        name: String::new(),
        kind: None,
        place: place_name(view, hex),
        picture: None,
        about: Vec::new(),
        terrain: None,
        yields: None,
        explored: false,
        owner: None,
        lines: Vec::new(),
        here: Vec::new(),
    };
    let Some(terrain) = tile.terrain else {
        // Unexplored: only what is public to everyone.
        if let Some(l) = &tile.landmark {
            return Some(TileLook {
                name: data::building_name(l.building).into(),
                picture: Some(TilePicture::Landmark(l.building)),
                about: vec![line(
                    Tone::Plain,
                    if data::is_great_work(l.building) {
                        format!(
                            "This wonder occupies its tile. Its builder scores +{} VP while holding it.",
                            legatum_core::scoring::GREAT_WORK_VP
                        )
                    } else {
                        "This building occupies its tile. Its points belong to whoever holds the tile."
                            .into()
                    },
                )],
                ..blank
            });
        }
        let name = goal_cities(view).find(|g| g.1.at == hex)?.1.name.clone();
        return Some(TileLook {
            name,
            about: goals,
            lines: vec![line(
                Tone::Muted,
                "Unexplored: its place is public, the land around it is not.",
            )],
            ..blank
        });
    };
    let me = view.faction_of(view.me);
    let city = view.cities.iter().find(|c| c.pos == hex);
    let units: Vec<&UnitView> = view.units.iter().filter(|u| u.pos == hex).collect();
    let camp = view.barbarian_camps.iter().find(|c| c.pos == hex);
    let owner_faction = tile.owner.and_then(|o| faction(view, o));

    let mut about = Vec::new();
    let (name, kind, picture) = if let Some(l) = &tile.landmark {
        about.push(line(Tone::Plain, landmark_line(owner_faction, l)));
        let owner = tile
            .owner
            .map_or("unclaimed".to_string(), |o| empire_of_player(view, o));
        (
            data::building_name(l.building).to_string(),
            Some(format!("Wonder tile · {owner}")),
            Some(TilePicture::Landmark(l.building)),
        )
    } else if let Some(w) = tile.wonder {
        about.extend(wonder_lines(view, hex, tile, w));
        let seen = if tile.visible { "" } else { " · last seen" };
        (
            w.name().to_string(),
            Some(format!("Natural wonder{seen}")),
            Some(TilePicture::Wonder(w)),
        )
    } else if let Some(r) = tile.resource {
        about.extend(
            resource_benefit_lines(view, r)
                .into_iter()
                .map(|t| line(Tone::Plain, t)),
        );
        about.extend(resource_status(view, hex, tile, r));
        let class = match resources::stats(r).class {
            ResourceClass::Strategic => "Strategic resource",
            ResourceClass::Bonus => "Bonus resource",
        };
        (
            resources::name(r).to_string(),
            Some(class.into()),
            Some(TilePicture::Resource(r)),
        )
    } else {
        (format!("{terrain:?}"), None, None)
    };
    about.extend(improvement_status(view, hex, tile));

    let mut lines = vec![line(Tone::Plain, moves_line(view, hex, tile, terrain))];
    // The viewer's people read the land differently: the plain terrain beside it (TS `tile-base-yields`).
    let base = terrain.yields();
    if tile.landmark.is_none() && nile_yields(view, me, base) != base {
        let words = match yields_words(base) {
            w if w == "Nothing" => "none".to_string(),
            w => w.replace(" · ", ", "),
        };
        let rule = if me == Faction::Egypt {
            format!(
                "The Nile: +{}% Food, no Production",
                view.rule_experiments.egypt_nile_food_percent() - 100
            )
        } else {
            format!("{} terrain rule applied", data::faction_name(me))
        };
        lines.insert(
            0,
            line(Tone::Muted, format!("Base {terrain:?}: {words} · {rule}")),
        );
    }
    if tile.has_river() {
        let walkable = tile.landmark.is_none() && terrain.move_cost().is_some();
        lines.push(line(
            Tone::Plain,
            if city.is_some() {
                "River · +2 Food (fresh water) · −20% melee across"
            } else if walkable {
                "River · +1 Food (+2 for a city) · −20% melee across · +1 move across (roads on both sides remove the extra move)"
            } else {
                "River · −20% melee across · +1 move across (roads on both sides remove the extra move)"
            },
        ));
    }
    let supply = tile
        .resource
        .filter(|r| resources::is_strategic(*r))
        .map(|r| format!(" and gives no {} supply", resources::name(r)))
        .unwrap_or_default();
    let barbarian = units.iter().any(|u| u.owner.is_barbarian());
    if tile.owner.is_some() && city.is_none() && (camp.is_some() || barbarian) {
        lines.push(line(
            Tone::Bad,
            format!("Barbarians hold the tile: it yields nothing{supply}."),
        ));
    } else if tile.blocked
        || (tile.owner == Some(view.me)
            && city.is_none()
            && units
                .iter()
                .any(|u| u.military && u.owner != view.me && at_war(view, u.owner)))
    {
        lines.push(line(
            Tone::Bad,
            format!("Enemy unit holds the tile: it yields nothing{supply}."),
        ));
    }
    if (camp.is_some() || barbarian) && me == Faction::Celts {
        lines.push(line(Tone::Good, "Barbarians don't attack you."));
    }
    if tile.ruin {
        lines.push(with_icon("ruin", Tone::Plain, "Ancient ruin: unexplored"));
    }
    if let Some(camp) = camp {
        let seen = if camp.visible { "" } else { " · last seen" };
        let gold = legatum_core::rules::barbarians::CAMP_CLEAR_GOLD;
        let pays = if no_gold(view) {
            format!("{gold} Food in your nearest city")
        } else {
            format!("{gold} Gold")
        };
        lines.push(with_icon(
            "ui-camp",
            Tone::Plain,
            format!(
                "Barbarian camp{seen}. Clear it with a military unit for {pays} once its guard is gone."
            ),
        ));
    }
    lines.extend(goals);
    if !tile.visible {
        lines.push(line(
            Tone::Muted,
            "Out of sight: owner and Walls are current; other details may be old.",
        ));
    }

    let y = tile_yields(view, me, hex);
    Some(TileLook {
        name,
        kind,
        place: blank.place.clone().filter(|_| city.is_none()),
        terrain: picture.map(|_| format!("{terrain:?}")),
        picture,
        about,
        yields: (y != Yields::ZERO).then(|| yields_words(y)),
        explored: true,
        owner: tile.owner.map(|o| Whose {
            text: if o == view.me {
                "Your territory".into()
            } else if o.is_barbarian() {
                BARBARIANS.into()
            } else {
                empire_of_player(view, o)
            },
            faction: owner_faction,
            relation: relation_of(view, o),
        }),
        lines,
        here: city
            .map(|c| city_row(view, c))
            .into_iter()
            .chain(units.iter().map(|u| unit_row(view, u)))
            .collect(),
        ..blank
    })
}

// ---- a goal's city ----

/// The public goals that stand in a city: Rome's Colonia Victrix and Egypt's Royal Tomb.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GoalCity {
    Colonia,
    Tomb,
}

impl GoalCity {
    fn icon(self) -> &'static str {
        match self {
            GoalCity::Colonia => "goal-colonia",
            GoalCity::Tomb => "goal-royal-tomb",
        }
    }

    fn title(self) -> &'static str {
        match self {
            GoalCity::Colonia => "Colonia Victrix",
            GoalCity::Tomb => "Royal Tomb",
        }
    }

    fn vp(self) -> u32 {
        crate::goals::goal_vp(match self {
            GoalCity::Colonia => Faction::Rome,
            GoalCity::Tomb => Faction::Egypt,
        })
    }
}

fn goal_cities(view: &PlayerView) -> impl Iterator<Item = (GoalCity, &GoalCityView)> {
    let colonias = view.colonias.iter().map(|g| (GoalCity::Colonia, g));
    colonias.chain(view.royal_tombs.iter().map(|g| (GoalCity::Tomb, g)))
}

/// TS `goalCityLine`.
fn goal_city_line(view: &PlayerView, kind: GoalCity, g: &GoalCityView) -> String {
    let vp = kind.vp();
    let whose = if g.of == view.me {
        "Your".to_string()
    } else {
        possessive_of(&empire_of_player(view, g.of))
    };
    let what = format!("{whose} {}", kind.title());
    if g.holder == view.me {
        return format!("{what}: you score {vp} VP while you hold it.");
    }
    if team_of(view, g.holder) == Some(view.team) {
        return format!("{what}: your teammate scores {vp} VP while holding it.");
    }
    let holder = empire_of_player(view, g.holder);
    let take = if g.of == view.me {
        "Retake the city to score them."
    } else {
        "Take the city to take the points."
    };
    format!(
        "{what}: {holder} {} {vp} VP while holding it. {take}",
        verb_for(&holder, "score")
    )
}

// ---- a city that is not yours ----

/// An original capital's short line and its sentence (TS `capitalShort`, `capitalLine`).
fn capital_lines(view: &PlayerView, city: &CityView) -> Option<(String, String)> {
    if !city.original_capital {
        return None;
    }
    let founder = city.original_capital_of.unwrap_or(city.owner);
    let took = |p: &legatum_core::view::PlayerPublic| {
        p.capitals_taken.iter().any(|(id, _)| *id == city.id)
    };
    let pair = |a: &str, b: String| Some((a.to_string(), b));
    if founder == view.me {
        return pair(
            "Your original capital: a rival scores 1 VP holding it",
            "Your original capital. A rival scores 1 VP while it holds it.".into(),
        );
    }
    let empire = empire_of_player(view, founder);
    let whose = possessive_of(&empire);
    if team_of(view, founder) == Some(view.team) {
        return pair(
            "Your teammate's original capital",
            format!(
                "Your teammate's original capital ({empire}). A rival scores 1 VP while it holds it."
            ),
        );
    }
    if view
        .players
        .iter()
        .any(|p| p.id != view.me && p.team == view.team && took(p))
    {
        return pair(
            "Original capital: your teammate scores 1 VP",
            format!("{whose} original capital. Your teammate scores 1 VP while holding it."),
        );
    }
    pair(
        "Original capital: hold it for 1 VP",
        format!("{whose} original capital. Hold it to score 1 VP."),
    )
}

/// TS `replacementKickerLine`.
fn replacement_line(view: &PlayerView, city: &CityView) -> Option<String> {
    if !city.visible || !city.is_capital || city.original_capital {
        return None;
    }
    let lost = view
        .cities
        .iter()
        .find(|c| c.original_capital && c.original_capital_of == Some(city.owner))
        .map_or("the original capital was lost".to_string(), |c| {
            format!("{} fell", c.name)
        });
    Some(format!("Capital since {lost}. Capturing it scores no VP."))
}

/// TS `cityExposedLine`: at 0 health with nobody inside.
fn exposed_line(view: &PlayerView, city: &CityView) -> Option<&'static str> {
    let side = team_of(view, city.owner);
    let guarded = view
        .units
        .iter()
        .any(|u| u.military && u.pos == city.pos && team_of(view, u.owner) == side);
    if !city.visible || city.hp > 0 || guarded {
        return None;
    }
    Some(if side == Some(view.team) {
        "Undefended: each hit kills 1 population. Move a unit in: it takes the hits first."
    } else if city.population <= 1 {
        "Undefended: the next hit destroys it."
    } else {
        "Undefended: each hit kills 1 population. The last hit destroys it."
    })
}

/// TS `cityFireStatus`.
fn fire_line(view: &PlayerView, city: &CityView) -> LookLine {
    let wall = walls_name(view, city.owner);
    if !city.walls {
        return line(
            Tone::Muted,
            if faction(view, city.owner) == Some(Faction::Mongols) {
                "Can't fire: Mongols never build Walls".into()
            } else {
                format!("No {wall}: can't fire")
            },
        );
    }
    if !legatum_core::combat::city_can_fire(city.walls, city.hp) {
        return line(Tone::Muted, "0 health: can't fire");
    }
    let rival = team_of(view, city.owner) != Some(view.team);
    line(
        if rival { Tone::Bad } else { Tone::Plain },
        format!("{wall}: fires at units within 2 tiles"),
    )
}

/// The lines a city can wear, each as its web helper says it, for the parity test (`app/src/client.wasm.test.ts`):
/// `city_look` shows the most pressing of them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CityWords {
    pub city: CityId,
    pub capital: Option<String>,
    pub replaced: Option<String>,
    pub exposed: Option<&'static str>,
    pub fire: Option<String>,
    pub goal: Option<String>,
    pub celts: Option<String>,
    pub choice: Option<CityChoice>,
}

/// Every city that is not the viewer's, with `attacker` in hand.
pub fn city_words(view: &PlayerView, orders: &[Order], attacker: Option<UnitId>) -> Vec<CityWords> {
    let foreign = view.cities.iter().filter(|c| c.owner != view.me);
    foreign
        .map(|c| CityWords {
            city: c.id,
            capital: capital_lines(view, c).map(|(_, full)| full),
            replaced: replacement_line(view, c),
            exposed: exposed_line(view, c),
            fire: c.visible.then(|| fire_line(view, c).text),
            goal: goal_cities(view)
                .find(|g| g.1.city == c.id)
                .map(|(kind, g)| goal_city_line(view, kind, g)),
            celts: celtic_capture(view, c).map(|(_, text)| text),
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

/// What a Celtic capture does to the city: whether it burns, and the line (TS `celticCapture`).
fn celtic_capture(view: &PlayerView, city: &CityView) -> Option<(bool, String)> {
    if my_faction(view) != Some(Faction::Celts) || city.founder == Some(view.me) {
        return None;
    }
    Some(if city.original_capital {
        (
            false,
            "Taking it keeps it: an original capital is never burnt".into(),
        )
    } else {
        let gold = legatum_core::economy::SACK_GOLD_PER_POPULATION * city.population;
        (true, format!("Taking it burns it: +{gold} Gold"))
    })
}

/// The look at `city`; None for a city of the player's own, or one the view does not know. `attacker` is the unit
/// that was in hand when it was opened.
pub fn city_look(
    view: &PlayerView,
    orders: &[Order],
    city: CityId,
    attacker: Option<UnitId>,
) -> Option<CityLook> {
    let city = view
        .cities
        .iter()
        .find(|c| c.id == city && c.owner != view.me)?;
    let owner = view.players.iter().find(|p| p.id == city.owner);
    let teammate = owner.is_some_and(|p| p.team == view.team);
    let choice = city_choice(view, orders, city, attacker);
    let buy = city_buy_offer(view, orders, city.id).filter(|_| !view.finished);
    let celts = celtic_capture(view, city);
    let walls = walls_name(view, city.owner);
    let garrison: Vec<Occupant> = view
        .units
        .iter()
        .filter(|u| u.pos == city.pos && u.military)
        .map(|u| unit_row(view, u))
        .collect();
    let relation = choice.as_ref().and_then(|c| {
        if c.declared {
            Some(RelationTag {
                kind: "war",
                text: "War declared",
            })
        } else {
            relation_of(view, city.owner)
        }
    });
    let whose = match owner {
        Some(p) if teammate => format!(
            "{} of {}",
            if city.is_capital { "Capital" } else { "City" },
            p.name
        ),
        _ => empire_of_player(view, city.owner),
    };
    let war_open = choice.as_ref().is_some_and(CityChoice::war_open);
    let asks = choice.as_ref().is_some_and(CityChoice::asks);
    let (line, why) = pressing_line(
        view,
        city,
        choice.as_ref(),
        buy.as_ref(),
        celts.as_ref(),
        &walls,
    );
    let bounty = city
        .capture_bounty
        .filter(|_| {
            war_open
                && city.visible
                && !no_gold(view)
                && !celts.as_ref().is_some_and(|(burns, _)| *burns)
        })
        .map(|n| format!("+{} Gold if taken", crate::report::thousands(n)));
    let dots = if asks { "…" } else { "" };
    let attacks = choice.as_ref().filter(|c| c.can_attack);
    let seen = |n: i32| city.visible.then_some(n);
    Some(CityLook {
        city: city.id,
        name: city.name.clone(),
        owner: Whose {
            text: whose,
            faction: owner.map(|p| p.faction),
            relation,
        },
        visible: city.visible,
        population: seen(city.population),
        strength: seen(city.strength),
        health: city.visible.then_some(Bar {
            now: city.hp,
            max: city.max_hp,
        }),
        walls: (city.visible && city.walls_max_hp > 0).then_some(Bar {
            now: city.walls_hp,
            max: city.walls_max_hp,
        }),
        walls_breached: city.visible && city.walls_max_hp <= 0 && city.constantinople_walls,
        walls_name: walls,
        fire: city.visible.then(|| fire_line(view, city)),
        line,
        why,
        garrison,
        bounty,
        attack: attacks.map(|c| format!("{}{dots}", if c.bow { "Charge" } else { "Attack" })),
        shoot: choice
            .as_ref()
            .filter(|c| c.can_shoot)
            .map(|_| format!("Ranged Attack{dots}")),
        declare_war: asks && war_open && attacks.is_none(),
        diplomacy: choice
            .as_ref()
            .map(|c| c.team)
            .filter(|t| living_rival(view, *t) && !unmet_team(view, *t)),
        buy,
    })
}

/// The city's one line, the most pressing first (the order of `CityLookTray.tsx`), and what a tap on it explains.
fn pressing_line(
    view: &PlayerView,
    city: &CityView,
    choice: Option<&CityChoice>,
    buy: Option<&CityBuyOffer>,
    celts: Option<&(bool, String)>,
    walls: &str,
) -> (Option<LookLine>, Option<String>) {
    let say = |l: LookLine| (Some(l), None);
    if buy.is_some_and(|b| b.queued) {
        return say(line(
            Tone::Plain,
            format!("Buying {} at turn end", city.name),
        ));
    }
    if city.visible && city.razing {
        return say(line(
            Tone::Bad,
            format!(
                "Being razed: {} left",
                count(city.population.max(1), "turn")
            ),
        ));
    }
    if !city.visible {
        let known = if city.walls {
            format!("{walls} {} · ", walls_level(city))
        } else {
            String::new()
        };
        return say(line(
            Tone::Muted,
            format!("{known}Out of sight: details may be old"),
        ));
    }
    let no_war = choice.filter(|c| c.asks()).and_then(|c| {
        let text = if c.relation == RelationState::Alliance {
            "You can't declare War on an ally."
        } else {
            "You can't declare War yet."
        };
        Some((line(Tone::Muted, text), c.no_war.clone()?))
    });
    if let Some((l, why)) = no_war.clone().filter(|_| buy.is_none()) {
        return (Some(l), Some(why));
    }
    if let Some(text) = exposed_line(view, city) {
        return say(line(Tone::Bad, text));
    }
    if view
        .byzantine_capitals
        .iter()
        .any(|f| f.capital == Some(city.id))
    {
        return say(with_icon(
            "capital",
            Tone::Plain,
            "Take it and you take every Byzantine city.",
        ));
    }
    if let Some((kind, g)) = goal_cities(view).find(|g| g.1.city == city.id) {
        return say(with_icon(
            kind.icon(),
            Tone::Plain,
            goal_city_line(view, kind, g),
        ));
    }
    if let Some((short, full)) = capital_lines(view, city) {
        return (Some(with_icon("capital", Tone::Plain, short)), Some(full));
    }
    if let Some(why) = replacement_line(view, city) {
        return (
            Some(line(
                Tone::Plain,
                "Not the original capital: no VP for taking it",
            )),
            Some(why),
        );
    }
    let owner = view.players.iter().find(|p| p.id == city.owner);
    if let Some(p) = owner.filter(|p| p.team == view.team) {
        return say(line(Tone::Plain, format!("Managed by {}", p.name)));
    }
    if city.greece_captive_tech {
        return say(line(Tone::Good, "Take it: +1 free technology"));
    }
    if let Some((_, text)) = celts {
        return say(line(Tone::Plain, text.clone()));
    }
    if let Some(b) = buy {
        if b.never {
            return say(line(
                Tone::Muted,
                format!("Not for sale: {} is a capital", city.name),
            ));
        }
        if let Some(reason) = &b.reason {
            return say(line(Tone::Muted, reason.clone()));
        }
    }
    if let Some((l, why)) = no_war {
        return (Some(l), Some(why));
    }
    if let Some(c) = choice.filter(|c| c.war_open() && c.unit.is_some() && !c.in_range) {
        let unit = view.units.iter().find(|u| Some(u.id) == c.unit);
        let name = unit.map_or("Your unit", |u| unit_name(view, u.owner, u.kind));
        return say(line(
            Tone::Muted,
            format!(
                "{name} is {} away: move it closer to {}",
                count(c.tiles, "tile"),
                if c.ranged { "fire" } else { "attack" }
            ),
        ));
    }
    let hangar: Vec<&str> = view
        .air_sightings
        .iter()
        .filter(|a| a.city == city.id)
        .map(|a| unit_name(view, a.owner, a.kind))
        .collect();
    if !hangar.is_empty() {
        return say(line(Tone::Plain, format!("Hangar: {}", hangar.join(", "))));
    }
    (None, None)
}

// ---- a unit that is not yours ----

/// The look at another player's unit; None for the player's own, or one out of sight.
pub fn unit_look(view: &PlayerView, unit: UnitId) -> Option<UnitLook> {
    let u = view
        .units
        .iter()
        .find(|u| u.id == unit && u.owner != view.me)?;
    let owner = view.players.iter().find(|p| p.id == u.owner);
    let teammate = owner.is_some_and(|p| p.team == view.team);
    let facts = unit_facts(view, u);
    let what = unit_name(view, u.owner, u.kind).to_string();
    let mut lines: Vec<LookLine> = Vec::new();
    match (u.kind, teammate) {
        (_, true) => {}
        (UnitKind::Scout, _) => {
            lines.push(line(Tone::Plain, "Fast explorer. Finds ruins and rivals."))
        }
        (UnitKind::Settler, _) => lines.push(line(Tone::Plain, "Founds a new city.")),
        _ => {}
    }
    lines.extend(facts.notes.iter().map(|n| line(Tone::Plain, n.clone())));
    if u.military && u.fortify > 0 {
        lines.push(line(
            Tone::Plain,
            format!("Resting defence +{}.", u.fortify),
        ));
    }
    if let Some(against) = u.occupation_lock {
        let city = view
            .cities
            .iter()
            .find(|c| c.pos == u.pos)
            .map_or("this city", |c| c.name.as_str());
        lines.push(with_icon(
            "mark-lock",
            Tone::Plain,
            format!(
                "Holds {city} down until Peace with {}.",
                empire_of_player(view, against)
            ),
        ));
    }
    Some(UnitLook {
        unit: u.id,
        kind: u.kind,
        what: u.name.as_ref().map(|_| what.clone()),
        name: u.name.clone().unwrap_or(what),
        owner: Whose {
            text: match owner {
                Some(p) if teammate => format!("Commanded by {}", p.name),
                Some(p) => cap(&empire_of_player(view, p.id)),
                None => BARBARIANS.into(),
            },
            faction: owner.map(|p| p.faction),
            relation: relation_of(view, u.owner),
        },
        hp: u.hp,
        tiles: facts.tiles,
        class_words: facts.class_words,
        class_rule: facts.class_rule.filter(|_| !teammate),
        rank: facts.rank,
        lines,
    })
}
