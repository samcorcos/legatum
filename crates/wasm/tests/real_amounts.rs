//! The amounts a player reads before a choice (#4879), against the turn that is then played, in saved games.
use legatum_client::founding::site_founding;
use legatum_core::experiments::FactionRule;
use legatum_core::settlement::{SiteFounding, settlement_scores, settlement_site};
use legatum_core::view::{PlayerView, player_view};
use legatum_core::wonders::Wonder;
use legatum_core::*;
use std::collections::BTreeMap;
use std::io::Read;

fn unzip(bytes: &[u8]) -> String {
    let mut text = String::new();
    flate2::read::GzDecoder::new(bytes)
        .read_to_string(&mut text)
        .unwrap();
    text
}

fn load(text: &str) -> GameState {
    let wrapper: serde_json::Value = serde_json::from_str(text).unwrap();
    let game = legatum_wasm::json::fixture_state(wrapper["game"].as_str().unwrap()).unwrap();
    let mut saved = legatum_wasm::json::parse_state(&game).unwrap();
    // Every new game has Industry; these saves are older.
    saved.setup.rule_experiments.industry = true;
    // The saves are older than provinces: one quiet turn puts every city in the player's hands or a province.
    resolve_turn(&saved, &BTreeMap::new()).0
}

macro_rules! e2e_save {
    ($name:literal) => {
        load(&unzip(include_bytes!(concat!(
            "../../../app/e2e/saves/",
            $name,
            ".current.legatum.gz"
        ))))
    };
}

/// Saved games with an Indian empire, early, middle and late.
fn indian_games() -> Vec<(&'static str, GameState)> {
    vec![
        ("t20", e2e_save!("p892-alliance-loop-t20")),
        (
            "t34",
            load(include_str!(
                "fixtures/saves/p893-zoom-scout-t34.current.legatum"
            )),
        ),
        ("t117", e2e_save!("sidebar-mid-t117")),
        ("t203", e2e_save!("p892-race-panel-t203")),
    ]
}

fn seat(s: &GameState, faction: Faction) -> PlayerId {
    (s.players.iter())
        .find(|p| p.alive && p.faction == faction && s.capital_of(p.id).is_some())
        .unwrap_or_else(|| panic!("no living {faction:?}"))
        .id
}

fn play(s: &GameState, p: PlayerId, orders: Vec<Order>) -> GameState {
    resolve_turn(s, &BTreeMap::from([(p, orders)])).0
}

/// A Settler in `p`'s capital, and up to `most` sites that show amounts, spread over the map.
fn sites(s: &mut GameState, p: PlayerId, most: usize) -> (UnitId, Vec<(Hex, SiteFounding)>) {
    let home = s.capital_of(p).unwrap().pos;
    let settler = game::spawn_unit(s, p, UnitKind::Settler, home);
    let view = player_view(s, p);
    let unit = view.units.iter().find(|u| u.id == settler).unwrap();
    let found: Vec<_> = settlement_scores(&view, unit, &[])
        .into_iter()
        .filter_map(|score| {
            let site = settlement_site(&view, unit, &[], score.pos)?;
            Some((site.pos, site_founding(&view, unit.kind, site.pos)?))
        })
        .collect();
    let step = found.len().div_ceil(most).max(1);
    (settler, found.into_iter().step_by(step).collect())
}

/// Found the city this turn, then measure each effect in the city that now stands there.
fn founded(s: &GameState, p: PlayerId, settler: UnitId, pos: Hex) -> Option<(GameState, CityId)> {
    let mut s = s.clone();
    s.units.get_mut(&settler).unwrap().pos = pos;
    let next = play(&s, p, vec![Order::FoundCity { unit: settler }]);
    let id = next.city_at(pos).filter(|c| c.owner == p)?.id;
    // A neighbour that grows this same turn can claim one of the free tiles first.
    let outrun = pos.within(1).into_iter().any(|h| {
        let after = next.map.get(h).and_then(|t| t.city);
        s.map.get(h).is_some_and(|t| t.owner.is_none()) && after != Some(id)
    });
    (!outrun && !raided(&next, id)).then_some((next, id))
}

fn totals(s: &GameState, id: CityId) -> Yields {
    economy::city_totals(s, &s.cities[&id])
}

/// An enemy or a barbarian that walks onto a worked tile during the turn takes its yields: no promise covers that.
fn raided(s: &GameState, id: CityId) -> bool {
    (economy::city_yields(s, &s.cities[&id]).sources.iter())
        .any(|line| line.label.contains("the tile: it yields nothing"))
}

/// What `rule` changes in the city, in the engine that plays the game.
fn effect_of(s: &GameState, id: CityId, rule: FactionRule) -> Yields {
    let mut off = s.clone();
    off.setup.rule_experiments.faction_rules_off.insert(rule);
    totals(s, id) - totals(&off, id)
}

fn wonder_effect(s: &GameState, id: CityId, wonder: Wonder) -> Yields {
    let mut without = s.clone();
    for t in &mut without.map.tiles {
        if t.wonder == Some(wonder) {
            t.wonder = None;
        }
    }
    totals(s, id) - totals(&without, id)
}

#[test]
fn a_site_quotes_what_india_really_gains_and_loses_there() {
    let (mut networks, mut losses) = (0, 0);
    for (name, mut s) in indian_games() {
        let p = seat(&s, Faction::India);
        let (settler, sites) = sites(&mut s, p, 24);
        for (pos, promise) in sites {
            let Some((next, id)) = founded(&s, p, settler, pos) else {
                continue;
            };
            let at = format!("{name} {pos:?} {promise:?}");
            let gained = promise.network.map_or(Yields::ZERO, |n| n.yields);
            assert_eq!(
                effect_of(&next, id, FactionRule::IndiaNetwork),
                gained,
                "{at}"
            );
            let lost = promise.corruption.map_or(Yields::ZERO, |c| c.yields);
            let corrupt = effect_of(&next, id, FactionRule::IndiaCorruption);
            assert_eq!(Yields::ZERO - corrupt, lost, "{at}");
            networks += i32::from(gained != Yields::ZERO);
            losses += i32::from(lost != Yields::ZERO);
        }
    }
    assert!(networks >= 5 && losses >= 5, "{networks} {losses}");
}

/// The nearest explored, unowned land the empire can see beside a site or a city.
fn free_land(view: &PlayerView, tiles: impl IntoIterator<Item = Hex>) -> Option<Hex> {
    tiles.into_iter().find(|&h| {
        view.tile(h).is_some_and(|t| {
            t.explored && t.owner.is_none() && t.terrain.is_some_and(|t| t.is_land())
        })
    })
}

/// The save has few wonders in reach, so one is moved beside each site: every people, every yield.
#[test]
fn a_site_quotes_what_a_wonder_it_owns_really_adds() {
    let mut paid = 0;
    let s = e2e_save!("sidebar-mid-t117");
    for p in s.players.iter().filter(|p| p.alive).map(|p| p.id) {
        let mut s = s.clone();
        let Some(home) = s.capital_of(p).map(|c| c.pos) else {
            continue;
        };
        let settler = game::spawn_unit(&mut s, p, UnitKind::Settler, home);
        let view = player_view(&s, p);
        let unit = view.units.iter().find(|u| u.id == settler).unwrap();
        let scores = settlement_scores(&view, unit, &[]);
        for (score, wonder) in scores.iter().zip(Wonder::ALL.into_iter().cycle().take(24)) {
            let Some(tile) = free_land(&view, score.pos.neighbors()) else {
                continue;
            };
            let mut s = s.clone();
            for t in &mut s.map.tiles {
                t.wonder = t.wonder.filter(|w| *w != wonder);
            }
            s.map.get_mut(tile).unwrap().wonder = Some(wonder);
            let view = player_view(&s, p);
            let Some(promise) = site_founding(&view, UnitKind::Settler, score.pos) else {
                continue;
            };
            let Some((next, id)) = founded(&s, p, settler, score.pos) else {
                continue;
            };
            for (wonder, gain) in promise.wonders {
                let at = format!("{:?} {:?} {wonder:?}", s.player(p).faction, score.pos);
                assert_eq!(wonder_effect(&next, id, wonder), gain, "{at}");
                paid += i32::from(gain != Yields::ZERO);
            }
        }
    }
    assert!(paid >= 8, "{paid}");
}

#[test]
fn a_wonder_tile_quotes_what_it_adds_once_bought() {
    let mut paid = 0;
    let s = e2e_save!("sidebar-mid-t117");
    let view = |s: &GameState, p| player_view(s, p);
    for p in s.players.iter().filter(|p| p.alive).map(|p| p.id) {
        let before = view(&s, p);
        let offers = (before.cities.iter()).filter_map(|c| {
            let tile = c.detail.as_ref()?.buyable_tiles.first()?;
            assert_eq!(tile.wonder_gain, None, "no wonder here");
            Some((c.id, tile.tile, tile.price))
        });
        for ((city, tile, price), wonder) in offers.zip(Wonder::ALL) {
            let mut s = s.clone();
            s.player_mut(p).gold += price;
            for t in &mut s.map.tiles {
                t.wonder = t.wonder.filter(|w| *w != wonder);
            }
            s.map.get_mut(tile).unwrap().wonder = Some(wonder);
            let shown = view(&s, p);
            let shown = shown.cities.iter().find(|c| c.id == city).unwrap();
            let offer = (shown.detail.as_ref().unwrap().buyable_tiles.iter())
                .find(|b| b.tile == tile)
                .unwrap();
            let next = play(&s, p, vec![Order::BuyTile { city, tile }]);
            // The amount is for the city as it is today.
            if next.map.get(tile).unwrap().city != Some(city)
                || raided(&next, city)
                || next.cities[&city].population != s.cities[&city].population
                || next.cities[&city].buildings != s.cities[&city].buildings
                || next.cities[&city].producing != s.cities[&city].producing
            {
                continue;
            }
            let gain = offer.wonder_gain.unwrap();
            let at = format!("{:?} {wonder:?}", s.player(p).faction);
            assert_eq!(wonder_effect(&next, city, wonder), gain, "{at}");
            paid += i32::from(gain != Yields::ZERO);
        }
    }
    assert!(paid >= 8, "{paid}");
}

#[test]
fn a_technology_quotes_what_it_really_adds() {
    for tech in [TechId::ScientificMethod, TechId::RecursiveAi] {
        let mut paid = 0;
        for mut s in [
            e2e_save!("p892-race-panel-t203"),
            e2e_save!("sim-9233-race-t276"),
        ] {
            for p in s
                .players
                .iter()
                .filter(|p| p.alive)
                .map(|p| p.id)
                .collect::<Vec<_>>()
            {
                // One technology left, with all of its Science already stored.
                let player = s.player_mut(p);
                player.techs = eras::TECHS
                    .iter()
                    .map(|t| t.id)
                    .filter(|t| *t != tech)
                    .collect();
                player.science_stored = 1_000_000;
                player.research_queue = vec![tech];
                player.researching = Some(tech);
                let view = player_view(&s, p);
                let option = view
                    .research
                    .catalog
                    .iter()
                    .find(|o| o.tech == tech)
                    .unwrap();
                let mut next = play(&s, p, Vec::new());
                assert!(
                    next.player(p).techs.contains(&tech),
                    "{tech:?} was not finished"
                );
                // Knowing every technology also turns Science into another yield, which is another rule.
                next.player_mut(p).techs.remove(&TechId::Penicillin);
                let mut without = next.clone();
                without.player_mut(p).techs.remove(&tech);
                for city in s.cities_of(p) {
                    let Some(after) = next.cities.get(&city.id).filter(|c| c.owner == p) else {
                        continue;
                    };
                    if raided(&s, city.id) != raided(&next, city.id) {
                        continue;
                    }
                    // The amount is for the cities as they are today.
                    if (
                        after.population,
                        &after.buildings,
                        after.producing,
                        after.resistance,
                    ) != (
                        city.population,
                        &city.buildings,
                        city.producing,
                        city.resistance,
                    ) {
                        continue;
                    }
                    let gain = option.income_change.iter().find(|g| g.label == city.name);
                    let gain = gain.map_or(Yields::ZERO, |g| g.yields);
                    let at = format!("{tech:?} {:?} {}", s.player(p).faction, city.name);
                    assert_eq!(
                        totals(&next, city.id) - totals(&without, city.id),
                        gain,
                        "{at}"
                    );
                    paid += i32::from(gain != Yields::ZERO);
                }
            }
        }
        assert!(paid >= 5, "{tech:?} {paid}");
    }
}
