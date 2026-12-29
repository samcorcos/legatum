//! The city page of the native screens (`plans/native-client.md` Phase 2b): one of your cities with every number
//! it shows broken down (pillar 5), as the web phone's city page counts them (`app/src/mobile/pages/CityPage.tsx`,
//! `mobile/trays/cityCards.ts::cityStats`, `cityProgress.ts::growthProgress`, `cityTileBuy.ts`). The session sends
//! it in the snapshot while the page is open; Swift draws it (`NativeCity.swift`).

use crate::art::{Picture, build_price, item_picture};
use legatum_client::Plan;
use legatum_client::city::{
    YieldLine, growth_forecast, planned_yields, tile_where, unworked_tile_yields, yield_lines,
    yields_words,
};
use legatum_client::pickers::{item_name, site_of};
use legatum_core::view::{CityView, PlayerView};
use legatum_core::{CityId, Hex, ProductionItem};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct CityPage {
    pub id: CityId,
    /// Opened from the list of cities: closing the page goes back to it.
    pub from_list: bool,
    pub name: String,
    pub capital: bool,
    pub population: i32,
    /// Food, Production, Gold (not for the Inca) and Science, with this turn's build counted.
    pub yields: Vec<YieldLine>,
    pub growth: Growth,
    /// What it makes first after this turn's edits; None when it makes nothing.
    pub making: Option<Making>,
    /// The rest of its plan, by name.
    pub then: Vec<String>,
    /// Each of those builds' paintings.
    pub then_art: Vec<Picture>,
    pub defence: Defence,
    pub buildings: Vec<Built>,
    /// Tiles it can buy this turn; None for an empire that has no Gold.
    pub tiles: Option<TileBuy>,
}

#[derive(Debug, Serialize)]
pub struct Growth {
    /// "Grows to 4 in 3 turns", "Starving", "Not growing".
    pub line: String,
    /// The rule behind it in a line.
    pub tip: String,
    pub stored: i32,
    pub needed: i32,
    pub bad: bool,
}

#[derive(Debug, Serialize)]
pub struct Making {
    pub name: String,
    pub picture: Picture,
    /// The tile it goes on, for a wonder or an improvement: "Hills (Iron), 2 tiles NE".
    pub place: Option<String>,
    /// The yield its people build with: Food for Egypt, as the picker prices it.
    pub unit: &'static str,
    /// Progress and cost in that yield; no cost for a project, which runs until changed.
    pub stored: i32,
    pub cost: Option<i32>,
    pub turns: Option<i32>,
}

#[derive(Debug, Serialize)]
pub struct Defence {
    pub hp: i32,
    pub max_hp: i32,
    pub strength: i32,
    /// The Walls bar under the owner's name for its Walls ("Alpine Redoubt"), while it has one.
    pub walls: Option<String>,
    pub walls_hp: i32,
    pub walls_max_hp: i32,
}

#[derive(Debug, Serialize)]
pub struct Built {
    pub name: String,
    pub picture: Picture,
    /// Why it yields nothing now ("Idle, no Iron").
    pub idle: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct TileBuy {
    pub gold: i32,
    /// Why no tile can be bought this turn (its purchase is used, an occupation, resistance), or None.
    pub blocker: Option<String>,
    pub rows: Vec<TileRow>,
}

#[derive(Debug, Serialize)]
pub struct TileRow {
    pub tile: Hex,
    /// "Hills (Iron), 2 tiles NE".
    pub what: String,
    /// What it yields once worked, "2 Production · 1 Food".
    pub yields: String,
    pub price: i32,
    /// Bought at the end of this turn (a second tap cancels).
    pub queued: bool,
    /// "Need 12 more Gold" when the treasury is short.
    pub short: Option<String>,
}

fn turns(n: i32) -> String {
    format!("{n} turn{}", if n == 1 { "" } else { "s" })
}

/// The page for your city `id`, or None if it is not one of yours.
pub fn city_page(view: &PlayerView, plan: &Plan, id: CityId) -> Option<CityPage> {
    let city = view
        .cities
        .iter()
        .find(|c| c.id == id && c.owner == view.me)?;
    let d = city.detail.as_deref()?;
    let faction = view.faction_of(view.me);
    let queue = plan.production_queue(view, id);
    let head = queue.first().copied();
    let yields = planned_yields(city, plan.production_edited(id), head)?;
    let making = head.map(|item| making(view, city, item, faction));
    let walls = (city.walls_max_hp > 0).then(|| {
        legatum_core::data::building_name_for(faction, legatum_core::BuildingKind::Walls)
            .to_string()
    });
    let gold = view.economy.gold;
    let queued = plan.buy_tile(id);
    let tiles = (faction != legatum_core::Faction::Inca).then(|| TileBuy {
        gold,
        blocker: d.buy_tile_blocker.clone(),
        rows: d
            .buyable_tiles
            .iter()
            .map(|t| TileRow {
                tile: t.tile,
                what: tile_where(view, city.pos, t.tile),
                yields: yields_words(unworked_tile_yields(view, faction, t.tile)),
                price: t.price,
                queued: queued == Some(t.tile),
                short: (t.price > gold).then(|| format!("Need {} more Gold", t.price - gold)),
            })
            .collect(),
    });
    Some(CityPage {
        id,
        from_list: false,
        name: city.name.clone(),
        capital: city.is_capital,
        population: city.population,
        yields: yield_lines(view, city, yields, head),
        growth: growth(
            city,
            growth_forecast(city, plan.production_edited(id), head)?,
        ),
        making,
        then: queue
            .iter()
            .skip(1)
            .map(|item| item_name(item, Some(faction)))
            .collect(),
        then_art: queue
            .iter()
            .skip(1)
            .map(|item| item_picture(item, faction))
            .collect(),
        defence: Defence {
            hp: city.hp,
            max_hp: city.max_hp,
            strength: city.strength,
            walls,
            walls_hp: city.walls_hp,
            walls_max_hp: city.walls_max_hp,
        },
        buildings: d
            .buildings
            .iter()
            .map(|b| Built {
                name: item_name(&ProductionItem::Building { building: *b }, Some(faction)),
                picture: item_picture(&ProductionItem::Building { building: *b }, faction),
                idle: d
                    .idle_buildings
                    .iter()
                    .find(|i| i.building == *b)
                    .map(|i| format!("Idle, no {}", legatum_core::resources::name(i.resource))),
            })
            .collect(),
        tiles,
    })
}

/// The build in hand: its progress, cost and turns, from the city while it is what the city already makes, else
/// from the build's option (as the picker counts it).
fn making(
    view: &PlayerView,
    city: &CityView,
    item: ProductionItem,
    faction: legatum_core::Faction,
) -> Making {
    let name = item_name(&item, Some(faction));
    let project = matches!(item, ProductionItem::Project { .. });
    let d = city.detail.as_deref();
    let (stored, cost) = match d {
        Some(d) if d.producing == Some(item) => (d.production_stored, d.production_cost),
        Some(d) => d
            .options
            .iter()
            .find(|o| o.item == item)
            .map_or((0, None), |o| (o.production_stored, Some(o.cost))),
        None => (0, None),
    };
    Making {
        name,
        picture: item_picture(&item, faction),
        place: site_of(&item).map(|tile| tile_where(view, city.pos, tile)),
        unit: build_price(0, faction).unit,
        stored: build_price(stored, faction).amount,
        cost: cost
            .filter(|_| !project)
            .map(|c| build_price(c, faction).amount),
        turns: if project {
            None
        } else {
            crate::session::head_turns(city, item)
        },
    }
}

/// TS `growthProgress` and its row on the city page.
/// `forecast` is the turns to grow and to starve with this turn's plan (`growth_forecast`).
fn growth(city: &CityView, forecast: (Option<i32>, Option<i32>)) -> Growth {
    let d = city.detail.as_deref().expect("an own city's detail");
    let (turns_to_grow, turns_to_starve) = forecast;
    let next = city.population + 1;
    let (line, bad) = if d.resistance > 0 {
        ("Not growing while it resists".to_string(), true)
    } else if city.razing {
        ("Not growing while it is razed".to_string(), true)
    } else if let Some(n) = turns_to_grow {
        (format!("Grows to {next} in {}", turns(n)), false)
    } else if let Some(n) = turns_to_starve {
        (
            format!("Starving: loses 1 population in {}", turns(n)),
            true,
        )
    } else {
        ("Not growing".to_string(), false)
    };
    let tip = if turns_to_grow.is_some() {
        "Each growth claims one more tile.".to_string()
    } else {
        "A city grows when it has Food left after its people eat.".to_string()
    };
    Growth {
        line,
        tip,
        stored: d.food_stored,
        needed: d.growth_threshold,
        bad,
    }
}

#[cfg(test)]
mod tests {
    use crate::session::{ClientSession, Snapshot, solo_setup};
    use legatum_core::Faction;
    use serde_json::json;

    fn session(faction: Faction) -> ClientSession {
        let setup = solo_setup(7, faction);
        let mut s = ClientSession::new(&serde_json::to_string(&setup).unwrap()).unwrap();
        s.call(r#"{"m":"plan_ahead","on":false}"#).unwrap();
        s
    }

    fn open_capital(s: &mut ClientSession) -> Snapshot {
        let snap = s.call(r#"{"m":"snapshot"}"#).unwrap();
        let city = snap.cities.first().expect("a capital").id;
        s.call(&json!({ "m": "open_city", "city": city }).to_string())
            .unwrap()
    }

    /// Every figure on the page has its sources: they add up to the figure (Food after what the people eat).
    #[test]
    fn every_yield_on_the_city_page_adds_up() {
        for faction in [Faction::Switzerland, Faction::Egypt] {
            let mut s = session(faction);
            for _ in 0..6 {
                s.call(r#"{"m":"end_turn"}"#).unwrap();
            }
            let snap = open_capital(&mut s);
            let page = snap.city_page.expect("the city page is open");
            assert!(matches!(
                snap.selected,
                Some(crate::session::Selected::City { .. })
            ));
            let keys: Vec<_> = page.yields.iter().map(|y| y.key).collect();
            assert_eq!(keys, ["food", "production", "gold", "science"]);
            for y in &page.yields {
                if faction == Faction::Egypt && y.key == "production" {
                    assert!(y.parts.is_empty(), "Egypt's Production is its surplus Food");
                    continue;
                }
                let sum: i32 = y.parts.iter().map(|p| p.amount).sum();
                assert_eq!(sum, y.value, "{faction:?} {}: {:?}", y.key, y.parts);
            }
            let food = &page.yields[0];
            assert_eq!(
                food.parts.last().unwrap().label,
                format!("Eaten by {} population", page.population)
            );
            assert!(page.growth.needed > 0);
        }
    }

    /// Change production from the page: the picker opens over it, a choice puts the picker away and the page
    /// shows the new build, with the yields its tiles make. A tap on the map puts the page and its city down.
    #[test]
    fn the_page_changes_production_and_a_map_tap_closes_it() {
        let mut s = session(Faction::Switzerland);
        let snap = open_capital(&mut s);
        let page = snap.city_page.unwrap();
        let snap = s
            .call(&json!({ "m": "open_production", "city": page.id }).to_string())
            .unwrap();
        let Some(crate::session::production_page::ProductionPage { rows, current, .. }) =
            snap.production_page
        else {
            panic!("the production picker is open");
        };
        assert!(snap.city_page.is_some(), "the page stays under the picker");
        let pick = rows
            .iter()
            .enumerate()
            .find(|(i, r)| Some(*i) != current && r.blocked.is_none() && r.turns.is_some())
            .map(|(_, r)| r)
            .expect("another build");
        let snap = s
            .call(&json!({ "m": "build", "city": page.id, "item": pick.item }).to_string())
            .unwrap();
        assert!(snap.production_page.is_none());
        let after = snap.city_page.expect("the page is still open");
        let making = after.making.expect("a build");
        assert_eq!(making.name, pick.name);
        assert_eq!(making.turns, pick.turns);

        let snap = s.call(r#"{"m":"tap","hex":{"q":0,"r":0}}"#).unwrap();
        assert!(snap.city_page.is_none() && snap.selected.is_none());
    }

    /// The growth line follows the plan before the turn ends: Egypt on Grow grows; switched to a unit, the Nile turns
    /// its surplus into the unit, so it no longer grows; switched back, the first countdown returns. Elsewhere a
    /// switch keeps a countdown while the city has Food left over.
    #[test]
    fn growth_follows_the_planned_build() {
        use legatum_core::{IndustryProject, ProductionItem};
        let grow = ProductionItem::Project {
            project: IndustryProject::Grow,
        };
        for faction in [Faction::Egypt, Faction::Switzerland] {
            let mut s = session(faction);
            for _ in 0..3 {
                s.call(r#"{"m":"end_turn"}"#).unwrap();
            }
            let page = open_capital(&mut s).city_page.unwrap();
            let snap = s
                .call(&json!({ "m": "open_production", "city": page.id }).to_string())
                .unwrap();
            let Some(crate::session::production_page::ProductionPage { rows, .. }) =
                snap.production_page
            else {
                panic!("the production picker is open");
            };
            let unit = rows
                .iter()
                .find(|r| matches!(r.item, ProductionItem::Unit { .. }) && r.blocked.is_none())
                .expect("a unit to build")
                .item;
            let set = |s: &mut ClientSession, item: ProductionItem| {
                let snap = s
                    .call(
                        &json!({ "m": "set_production_queue", "city": page.id, "queue": [item] })
                            .to_string(),
                    )
                    .unwrap();
                assert!(snap.notice.is_none(), "{:?}", snap.notice);
                snap.city_page.unwrap()
            };
            // Grow is Egypt's; elsewhere the first building stands in for it.
            let base = if faction == Faction::Egypt {
                grow
            } else {
                rows.iter()
                    .find(|r| {
                        matches!(r.item, ProductionItem::Building { .. }) && r.blocked.is_none()
                    })
                    .expect("a building to build")
                    .item
            };
            let on_grow = set(&mut s, base);
            let food = on_grow.yields[0].value;
            assert!(food > 0, "{faction:?}: the capital has Food left over");
            assert!(
                on_grow.growth.line.starts_with("Grows to "),
                "{}",
                on_grow.growth.line
            );
            let on_unit = set(&mut s, unit);
            if faction == Faction::Egypt {
                assert!(
                    !on_unit.growth.line.starts_with("Grows to "),
                    "{}",
                    on_unit.growth.line
                );
            } else if on_unit.yields[0].value > 0 {
                assert!(
                    on_unit.growth.line.starts_with("Grows to "),
                    "{}",
                    on_unit.growth.line
                );
            }
            assert_eq!(
                on_unit.growth.stored, on_grow.growth.stored,
                "the store is kept"
            );
            let back = set(&mut s, base);
            assert_eq!(back.growth.line, on_grow.growth.line);
            if faction == Faction::Egypt {
                // A city that starts the turn on a unit grows again once it is switched to Grow.
                set(&mut s, unit);
                s.call(r#"{"m":"end_turn"}"#).unwrap();
                let page = open_capital(&mut s).city_page.unwrap();
                assert!(
                    !page.growth.line.starts_with("Grows to "),
                    "{}",
                    page.growth.line
                );
                let snap = s
                    .call(
                        &json!({ "m": "set_production_queue", "city": page.id, "queue": [grow] })
                            .to_string(),
                    )
                    .unwrap();
                let regrown = snap.city_page.unwrap();
                assert!(
                    regrown.yields[0].value <= 0 || regrown.growth.line.starts_with("Grows to "),
                    "{}",
                    regrown.growth.line
                );
            }
        }
    }

    /// Buy a tile from the page: Buy queues it (or says why not), Cancel takes it back; each sent twice does it once.
    #[test]
    fn a_tile_is_bought_and_cancelled_from_the_page() {
        let mut s = session(Faction::Switzerland);
        for _ in 0..8 {
            s.call(r#"{"m":"end_turn"}"#).unwrap();
        }
        let page = open_capital(&mut s).city_page.unwrap();
        let tiles = page.tiles.expect("Switzerland has Gold");
        let row = tiles.rows.first().expect("a tile next to the borders");
        assert!(row.what.contains(" tile"), "{}", row.what);
        let buy = |on| {
            json!({ "m": "buy_tile", "city": page.id, "tile": row.tile, "on": on }).to_string()
        };
        s.call(&buy(true)).unwrap();
        // A quick second tap buys it still.
        let snap = s.call(&buy(true)).unwrap();
        let queued = snap.city_page.unwrap().tiles.unwrap().rows[0].queued;
        if row.price <= tiles.gold && tiles.blocker.is_none() {
            assert!(queued && snap.notice.is_none(), "{:?}", snap.notice);
            s.call(&buy(false)).unwrap();
            let snap = s.call(&buy(false)).unwrap();
            assert!(!snap.city_page.unwrap().tiles.unwrap().rows[0].queued);
            assert!(
                snap.orders.is_empty()
                    || !snap
                        .orders
                        .iter()
                        .any(|o| matches!(o, legatum_core::Order::BuyTile { .. }))
            );
        } else {
            assert!(!queued && snap.notice.is_some());
        }
    }

    /// A wonder is one row that names its tile; another of its tiles can be chosen, and the row and the city
    /// page then show that one.
    #[test]
    fn a_wonder_is_one_row_and_its_tile_can_be_changed() {
        use crate::session::production_page::ProductionPage;
        use legatum_client::pickers::PickerRow;
        use legatum_core::{BuildingKind, ProductionItem};
        fn picker(
            s: &mut ClientSession,
            city: legatum_core::CityId,
        ) -> (Vec<PickerRow<ProductionItem>>, Option<usize>) {
            let open = json!({ "m": "open_production", "city": city }).to_string();
            match s.call(&open).unwrap().production_page {
                Some(ProductionPage { rows, current, .. }) => (rows, current),
                _ => panic!("the city's picker opens"),
            }
        }
        let is_dam = |r: &PickerRow<ProductionItem>| {
            matches!(
                r.item,
                ProductionItem::Wonder {
                    building: BuildingKind::MaribDam,
                    ..
                }
            )
        };
        let mut s = session(Faction::Switzerland);
        let city = open_capital(&mut s).cities[0].id;
        let mut s = crate::session::edited(&mut s, |st| {
            assert!(legatum_core::missions::fixture::begin_wonder(
                st,
                city,
                BuildingKind::MaribDam
            ));
        });
        let mut found = None;
        for _ in 0..60 {
            s.call(r#"{"m":"research","tech":"Masonry"}"#).unwrap();
            s.call(r#"{"m":"end_turn"}"#).unwrap();
            while s
                .call(r#"{"m":"dismiss_moment"}"#)
                .unwrap()
                .moment
                .is_some()
            {}
            let (rows, _) = picker(&mut s, city);
            let mut open: Vec<_> = rows
                .iter()
                .filter(|r| r.blocked.is_none())
                .map(|r| &r.name)
                .collect();
            let listed = open.len();
            open.sort();
            open.dedup();
            assert_eq!(open.len(), listed, "two rows share a name: {open:?}");
            if let Some(dam) = rows.iter().find(|r| is_dam(r)) {
                found = Some(dam.clone());
                break;
            }
        }
        let dam = found.expect("Masonry opens the Marib Dam");
        assert!(dam.sites.len() > 1);
        // The advisor can select a site without reordering the list.
        assert!(dam.sites.iter().any(|site| site.item == dam.item));
        let other = dam
            .sites
            .into_iter()
            .find(|site| site.item != dam.item)
            .unwrap();
        let build = json!({ "m": "build", "city": city, "item": other.item }).to_string();
        assert_eq!(s.call(&build).unwrap().notice, None);
        let (rows, current) = picker(&mut s, city);
        assert_eq!(rows[current.unwrap()].item, other.item);
        assert_eq!(rows.iter().filter(|r| is_dam(r)).count(), 1);
        let making = open_capital(&mut s).city_page.unwrap().making.unwrap();
        assert_eq!(making.place, Some(other.place));
    }
}
