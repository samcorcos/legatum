//! A city's numbers as the phone's city page shows them: the yields with this turn's production
//! change counted, each with every source behind it (pillar 5), and tiles named from the city.
//! Mirrors `app/src/mobile/trays/cityCards.ts::cityStats` (the figures and their one-line rules),
//! `app/src/ui/bits.tsx::YieldSourceTable` (the sources) and `app/src/cityTileBuy.ts::tileWhere`
//! with `app/src/empires.ts::bearing` (a tile's name).

use legatum_core::data::FOOD_PER_POP;
use legatum_core::economy::CityYields;
use legatum_core::provinces::CityDisposition;
use legatum_core::view::{CityView, PlayerView};
use legatum_core::{Faction, Hex, IndustryProject, ProductionItem, Yields};
use serde::Serialize;

/// One source of a yield ("Grassland tiles +4") or a deduction ("Eaten by 2 population −4").
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct YieldPart {
    pub label: String,
    pub amount: i32,
}

/// One of the city's yields per turn: the figure shown, its one-line rule, and its sources. For
/// every yield but Egypt's Production the parts add up to `value`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct YieldLine {
    /// "food", "production", "gold" or "science".
    pub key: &'static str,
    pub name: &'static str,
    /// Food left over after eating; the other yields per turn.
    pub value: i32,
    /// The figure is a loss (a city that eats more than it makes).
    pub bad: bool,
    /// The rule in a line, in the web's words ("Makes 6 Food; its people eat 4: 2 left over.").
    pub tip: String,
    pub parts: Vec<YieldPart>,
    /// What the last line of the breakdown calls `value` ("Left over", "Per turn").
    pub total_label: &'static str,
}

/// The yields the city makes with this turn's production plan: its own while the build is unchanged,
/// else the new build's (its tiles follow the build), or its idle yields when the plan is emptied
/// (TS `cityStats`'s `y`).
pub fn planned_yields(
    city: &CityView,
    edited: bool,
    head: Option<ProductionItem>,
) -> Option<&CityYields> {
    let d = city.detail.as_deref()?;
    if !edited || head == d.producing {
        return Some(&d.yields);
    }
    Some(match head {
        Some(item) => d
            .options
            .iter()
            .find(|o| o.item == item)
            .map_or(&d.yields, |o| &o.yields),
        None => d.idle_yields.as_ref().unwrap_or(&d.yields),
    })
}

/// Turns until the city grows, and until it starves, with this turn's production plan (core `view.rs`'s
/// `turns_to_grow` and `turns_to_starve`). While the build is unchanged they are the view's own; after a change they
/// are counted the same way from the new build's yields (`planned_yields`): the Food left after eating fills the
/// store. For a building Egyptian city those yields already leave no surplus (`economy::nile`), so it grows only on
/// Food stored earlier. An empire paying an Inca Tribute in Food grows nothing (public on its summary).
pub fn growth_forecast(
    view: &PlayerView,
    city: &CityView,
    edited: bool,
    head: Option<ProductionItem>,
) -> Option<(Option<i32>, Option<i32>)> {
    let d = city.detail.as_deref()?;
    if !edited || head == d.producing {
        return Some((d.turns_to_grow, d.turns_to_starve));
    }
    let eat = FOOD_PER_POP * city.population;
    let held = view
        .players
        .iter()
        .any(|p| p.id == city.owner && p.food_tribute.is_some());
    let surplus = planned_yields(city, edited, head)?.total.food - eat;
    let stopped = d.resistance > 0 || city.razing || held;
    let grow = if stopped {
        None
    } else if d.food_stored + surplus >= d.growth_threshold {
        Some(1)
    } else if surplus > 0 {
        Some(((d.growth_threshold - d.food_stored + surplus - 1) / surplus).max(1))
    } else {
        None
    };
    let starve = (!city.razing && d.resistance == 0 && surplus < 0 && city.population > 1)
        .then(|| d.food_stored / -surplus + 1);
    Some((grow, starve))
}

fn amount(y: Yields, key: &str) -> i32 {
    match key {
        "food" => y.food,
        "production" => y.production,
        "gold" => y.gold,
        _ => y.science,
    }
}

fn parts(yields: &CityYields, key: &str) -> Vec<YieldPart> {
    yields
        .sources
        .iter()
        .filter(|s| amount(s.yields, key) != 0)
        .map(|s| YieldPart {
            label: s.label.clone(),
            amount: amount(s.yields, key),
        })
        .collect()
}

/// TS `cityStats` without its growth figure: Food (left over after eating), Production (Egypt:
/// the surplus Food its build takes), Gold (not for the Inca, who have none) and Science.
pub fn yield_lines(
    view: &PlayerView,
    city: &CityView,
    yields: &CityYields,
    head: Option<ProductionItem>,
) -> Vec<YieldLine> {
    let faction = view.faction_of(city.owner);
    let y = yields.total;
    // An outpost not yet annexed and a city in resistance neither eat nor grow (core `rules::cities`).
    let resists = city.detail.as_ref().is_some_and(|d| d.resistance > 0);
    let outpost = city
        .detail
        .as_ref()
        .is_some_and(|d| d.disposition != CityDisposition::Annexed);
    let eaten = if resists || outpost {
        0
    } else {
        FOOD_PER_POP * city.population
    };
    let surplus = y.food - eaten;
    let mut food = parts(yields, "food");
    if eaten > 0 {
        food.push(YieldPart {
            label: format!("Eaten by {} population", city.population),
            amount: -eaten,
        });
    }
    let mut lines = vec![YieldLine {
        key: "food",
        name: "Food",
        value: surplus,
        bad: surplus < 0,
        tip: if resists {
            format!("{} makes no Food while it resists.", city.name)
        } else if outpost {
            format!("{} yields nothing until Annexed.", city.name)
        } else if surplus < 0 {
            format!(
                "Makes {} Food; its people eat {eaten}: {} short.",
                y.food, -surplus
            )
        } else {
            format!(
                "Makes {} Food; its people eat {eaten}: {surplus} left over.",
                y.food
            )
        },
        parts: food,
        total_label: "Left over",
    }];
    let grows = matches!(
        head,
        Some(ProductionItem::Project {
            project: IndustryProject::Grow
        })
    );
    if faction == Faction::Egypt {
        lines.push(YieldLine {
            key: "production",
            name: "Production",
            value: if head.is_some() && !grows {
                y.production.max(0)
            } else {
                0
            },
            bad: false,
            tip: format!(
                "You have no Production. Surplus Food builds what {} is working on.",
                city.name
            ),
            parts: Vec::new(),
            total_label: "Per turn",
        });
    } else {
        lines.push(per_turn(yields, "production", "Production"));
    }
    if faction != Faction::Inca {
        lines.push(per_turn(yields, "gold", "Gold"));
    }
    lines.push(per_turn(yields, "science", "Science"));
    lines
}

fn per_turn(yields: &CityYields, key: &'static str, name: &'static str) -> YieldLine {
    let value = amount(yields.total, key);
    YieldLine {
        key,
        name,
        value,
        bad: value < 0,
        tip: format!("{name} {value} a turn."),
        parts: parts(yields, key),
        total_label: "Per turn",
    }
}

const COMPASS: [&str; 8] = ["E", "NE", "N", "NW", "W", "SW", "S", "SE"];

/// TS `bearing`: the 8-point compass direction from `from` to `to` on the pointy-top map.
pub fn bearing(from: Hex, to: Hex) -> &'static str {
    let x = |h: Hex| 3f64.sqrt() * (f64::from(h.q) + f64::from(h.r) / 2.0);
    let y = |h: Hex| 1.5 * f64::from(h.r);
    let angle = (y(from) - y(to)).atan2(x(to) - x(from));
    let sector = (angle / std::f64::consts::FRAC_PI_4).round() as i32;
    COMPASS[sector.rem_euclid(8) as usize]
}

/// TS `tileWhere`: a tile as a player names it from the city, "Hills (Iron), 2 tiles NE".
pub fn tile_where(view: &PlayerView, from: Hex, at: Hex) -> String {
    let tile = view.tile(at);
    let terrain = tile
        .and_then(|t| t.terrain)
        .map_or_else(|| "Tile".to_string(), |t| format!("{t:?}"));
    let resource = tile
        .and_then(|t| t.resource)
        .map(|r| format!(" ({})", legatum_core::resources::name(r)))
        .unwrap_or_default();
    let n = from.distance(at);
    format!(
        "{terrain}{resource}, {n} tile{} {}",
        if n == 1 { "" } else { "s" },
        bearing(from, at)
    )
}

/// TS `resources.ts::tileYields` for a tile nobody works yet: its terrain for `faction`, a river's Food, then
/// the Nile (Egypt: more Food, no Production) or the Mit'a (Inca: more Production, no Gold). An improvement left on
/// it is not counted.
pub fn unworked_tile_yields(view: &PlayerView, faction: Faction, at: Hex) -> Yields {
    land_yields(view, faction, at, false)
}

/// The same with its improvement, built and not pillaged (TS `resources.ts::tileYields`).
pub fn tile_yields(view: &PlayerView, faction: Faction, at: Hex) -> Yields {
    land_yields(view, faction, at, true)
}

fn land_yields(view: &PlayerView, faction: Faction, at: Hex, improved: bool) -> Yields {
    use legatum_core::{improvements, resources};
    let Some(tile) = view.tile(at) else {
        return Yields::ZERO;
    };
    let Some(terrain) = tile.terrain.filter(|_| tile.landmark.is_none()) else {
        return Yields::ZERO;
    };
    let mut y = legatum_core::data::terrain_yields(faction, terrain);
    if tile.has_river() && terrain.is_land() && terrain.move_cost().is_some() {
        y.food += legatum_core::rivers::RIVER_TILE_FOOD;
    }
    if let Some(built) = tile.improvement.filter(|i| improved && !i.pillaged) {
        match tile
            .resource
            .filter(|r| improvements::kind_for(*r) == built.kind)
        {
            Some(r) => {
                y += resources::stats(r).bonus;
                if built.upgraded {
                    y += improvements::upgrade_yields(r);
                }
                if built.railways && improvements::production_bonus_tech(r).is_some() {
                    y.production += 1;
                }
            }
            None => y += improvements::terrain_base_yields(built.kind),
        }
    }
    nile_yields(view, faction, y)
}

/// TS `data.ts::costYield`: what a faction pays for its builds with. Egypt has no Production, so its surplus Food builds.
pub fn cost_yield(faction: Option<Faction>) -> &'static str {
    if faction == Some(Faction::Egypt) {
        "Food"
    } else {
        "Production"
    }
}

/// TS `resources.ts::nileYields`: a tile's yields under the Nile (Egypt) or the Mit'a (Inca).
pub fn nile_yields(view: &PlayerView, faction: Faction, mut y: Yields) -> Yields {
    let rules = view.rule_experiments;
    if faction == Faction::Egypt && rules.egypt_nile() {
        y.food = y.food * rules.egypt_nile_food_percent() / 100;
        y.production = 0;
    } else if faction == Faction::Inca && rules.inca_mita() {
        y.production += y.production * legatum_core::data::INCA_MITA_PRODUCTION_PERCENT / 100;
        y.gold = 0;
    }
    y
}

/// A tile's yields in words, largest first: "2 Production · 1 Food" ("Nothing" for none).
pub fn yields_words(y: Yields) -> String {
    let mut parts = [
        (y.food, "Food"),
        (y.production, "Production"),
        (y.gold, "Gold"),
        (y.science, "Science"),
    ];
    parts.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
    let words: Vec<String> = parts
        .iter()
        .filter(|(n, _)| *n != 0)
        .map(|(n, name)| format!("{n} {name}"))
        .collect();
    if words.is_empty() {
        "Nothing".into()
    } else {
        words.join(" · ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An Egyptian city switched to a build grows only on Food it stored earlier, as the engine grows it.
    #[test]
    fn a_building_egyptian_city_grows_only_on_stored_food() {
        use legatum_core::state::Map;
        use legatum_core::{BuildingKind, GameSetup, PlayerId, Terrain, UnitKind, game};
        let me = PlayerId(0);
        let setup = GameSetup::standard(1, [Faction::Egypt, Faction::Byzantium]);
        let mut state = game::blank_game(&setup, Map::new(12, 10, Terrain::Grassland));
        let settler = game::spawn_unit(&mut state, me, UnitKind::Settler, Hex::from_offset(4, 4));
        let id = legatum_core::rules::cities::found_city(&mut state, settler, &mut Vec::new())
            .expect("a city");
        let granary = ProductionItem::Building {
            building: BuildingKind::Granary,
        };
        let needed = legatum_core::data::growth_threshold(1);
        for (stored, grows) in [(needed, true), (needed - 1, false)] {
            state.cities.get_mut(&id).unwrap().food_stored = stored;
            let view = legatum_core::view::player_view(&state, me);
            let city = view.cities.iter().find(|c| c.id == id).unwrap();
            let (grow, _) = growth_forecast(&view, city, true, Some(granary)).unwrap();
            assert_eq!(grow, grows.then_some(1), "{stored} stored");
            let mut next = state.clone();
            next.cities.get_mut(&id).unwrap().producing = Some(granary);
            legatum_core::rules::cities::process_cities(&mut next, &mut Vec::new());
            assert_eq!(next.cities[&id].population, 1 + i32::from(grows));
        }
    }

    /// A city in resistance neither eats nor makes Food, so its page shows no meal and no shortage.
    #[test]
    fn a_resisting_city_shows_no_meal() {
        use legatum_core::state::Map;
        use legatum_core::{GameSetup, PlayerId, Terrain, UnitKind, game};
        let me = PlayerId(0);
        let setup = GameSetup::standard(1, [Faction::Switzerland, Faction::Byzantium]);
        let mut state = game::blank_game(&setup, Map::new(12, 10, Terrain::Grassland));
        let settler = game::spawn_unit(&mut state, me, UnitKind::Settler, Hex::from_offset(4, 4));
        let id = legatum_core::rules::cities::found_city(&mut state, settler, &mut Vec::new())
            .expect("a city");
        for resistance in [2, 0] {
            let city = state.cities.get_mut(&id).unwrap();
            (city.population, city.resistance) = (3, resistance);
            let view = legatum_core::view::player_view(&state, me);
            let city = view.cities.iter().find(|c| c.id == id).unwrap();
            let yields = &city.detail.as_ref().unwrap().yields;
            let food = &yield_lines(&view, city, yields, None)[0];
            let sum: i32 = food.parts.iter().map(|p| p.amount).sum();
            assert_eq!(food.value, sum);
            let eats = food.parts.iter().any(|p| p.label.starts_with("Eaten"));
            assert_eq!(eats, resistance == 0);
            assert!(resistance == 0 || (food.value == 0 && !food.bad));
        }
    }

    #[test]
    fn yields_read_largest_first() {
        assert_eq!(
            yields_words(Yields::new(1, 2, 0, 0)),
            "2 Production · 1 Food"
        );
        assert_eq!(yields_words(Yields::ZERO), "Nothing");
    }

    #[test]
    fn bearings_follow_the_compass() {
        let o = Hex { q: 0, r: 0 };
        assert_eq!(bearing(o, Hex { q: 1, r: 0 }), "E");
        assert_eq!(bearing(o, Hex { q: -1, r: 0 }), "W");
        // Up the screen is north: r grows southward.
        assert_eq!(bearing(o, Hex { q: 1, r: -1 }), "NE");
        assert_eq!(bearing(o, Hex { q: 0, r: -1 }), "NW");
        assert_eq!(bearing(o, Hex { q: -1, r: 1 }), "SW");
        assert_eq!(bearing(o, Hex { q: 0, r: 1 }), "SE");
        assert_eq!(bearing(o, Hex { q: 1, r: -2 }), "N");
        assert_eq!(bearing(o, Hex { q: -1, r: 2 }), "S");
    }
}
