//! The amounts a player reads before a choice (#4879), against the turn that is then played, in saved games.
//! Every amount means the same: the city's own yields with the effect less its yields without it, with
//! nothing being built, before roads share or carry anything (`own`).
#![cfg(feature = "browser")]
use legatum_client::founding::site_founding;
use legatum_core::experiments::FactionRule;
use legatum_core::settlement::{FoundingChange, SiteFounding, settlement_scores, settlement_site};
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
            Some((site.pos, site_founding(&view, unit.kind, site.pos, &[])?))
        })
        .collect();
    let step = found.len().div_ceil(most).max(1);
    (settler, found.into_iter().step_by(step).collect())
}

/// Played cases that were not compared, by reason, each read from the played turn. Sites that `sites` passes over, and
/// those `unsure` accepts because something near could change the amount, are not proven one by one.
#[derive(Default)]
struct Tally {
    compared: usize,
    skipped: BTreeMap<&'static str, usize>,
}

impl Tally {
    /// Whether to compare this case.
    fn keep(&mut self, why_not: Option<&'static str>) -> bool {
        match why_not {
            Some(why) => *self.skipped.entry(why).or_default() += 1,
            None => self.compared += 1,
        }
        why_not.is_none()
    }

    fn expect(&self, compared: usize, skipped: &[(&'static str, usize)]) {
        assert_eq!(
            (self.compared, self.skipped.clone()),
            (compared, skipped.iter().copied().collect())
        );
    }
}

const RAIDED: &str = "an enemy walked onto one of its tiles";
const CHANGED: &str = "the city grew, shrank or finished a building that turn";

/// Found the city this turn: the state after it, the city, and why it can't be compared.
fn founded(
    s: &GameState,
    p: PlayerId,
    settler: UnitId,
    pos: Hex,
) -> (GameState, CityId, Option<&'static str>) {
    let mut s = s.clone();
    s.units.get_mut(&settler).unwrap().pos = pos;
    let next = play(&s, p, vec![Order::FoundCity { unit: settler }]);
    let city = next.city_at(pos).expect("the site was legal");
    assert_eq!(city.owner, p);
    for h in pos.within(1) {
        if s.map.get(h).is_some_and(|t| t.owner.is_none()) {
            assert_eq!(
                next.map.get(h).unwrap().city,
                Some(city.id),
                "{h:?} went elsewhere"
            );
        }
    }
    let id = city.id;
    let why_not = raided(&next, id).then_some(RAIDED);
    (next, id, why_not)
}

/// The city's own yields, as every amount counts them.
fn own(s: &GameState, id: CityId) -> Yields {
    let mut s = s.clone();
    let city = s.cities.get_mut(&id).unwrap();
    (city.producing, city.governor_pick) = (None, None);
    let owner = city.owner;
    s.player_mut(owner).science_conversion = ScienceConversion::Gold;
    economy::city_totals(&s, &s.cities[&id])
}

/// An enemy or a barbarian that walks onto a worked tile during the turn takes its yields: no promise covers that.
fn raided(s: &GameState, id: CityId) -> bool {
    (economy::city_yields(s, &s.cities[&id]).sources.iter())
        .any(|line| line.label.contains("the tile: it yields nothing"))
}

/// Whether the city is no longer the one the amount was for.
fn changed(before: &state::City, after: &state::City) -> bool {
    (before.population, &before.buildings, before.resistance)
        != (after.population, &after.buildings, after.resistance)
}

/// What `rule` changes in the city, in the engine that plays the game.
fn effect_of(s: &GameState, id: CityId, rule: FactionRule) -> Yields {
    let mut off = s.clone();
    off.setup.rule_experiments.faction_rules_off.insert(rule);
    own(s, id) - own(&off, id)
}

fn wonder_effect(s: &GameState, id: CityId, wonder: Wonder) -> Yields {
    let mut without = s.clone();
    for t in &mut without.map.tiles {
        if t.wonder == Some(wonder) {
            t.wonder = None;
        }
    }
    own(s, id) - own(&without, id)
}

#[test]
fn a_site_quotes_what_india_really_gains_and_loses_there() {
    let (mut networks, mut losses, mut unknown) = (0, 0, 0);
    let mut tally = Tally::default();
    for (name, mut s) in indian_games() {
        let p = seat(&s, Faction::India);
        let (settler, sites) = sites(&mut s, p, 24);
        for (pos, promise) in sites {
            let at = format!("{name} {pos:?} {promise:?}");
            let known = |change: Option<FoundingChange>| match change {
                Some(change) => change.yields,
                None => Some(Yields::ZERO),
            };
            let (Some(gained), Some(lost)) = (known(promise.network), known(promise.corruption))
            else {
                assert!(unsure(&player_view(&s, p), pos), "{at}");
                unknown += 1;
                continue;
            };
            let (next, id, why_not) = founded(&s, p, settler, pos);
            if !tally.keep(why_not) {
                continue;
            }
            assert_eq!(
                effect_of(&next, id, FactionRule::IndiaNetwork),
                gained,
                "{at}"
            );
            let corrupt = effect_of(&next, id, FactionRule::IndiaCorruption);
            assert_eq!(Yields::ZERO - corrupt, lost, "{at}");
            networks += i32::from(gained != Yields::ZERO);
            losses += i32::from(lost != Yields::ZERO);
        }
    }
    tally.expect(43, &[(RAIDED, 3)]);
    assert_eq!((networks, losses, unknown), (7, 41, 38));
}

/// Whether the player can't judge what a city at `pos` would own: a tile is unexplored or an enemy or a camp stands near.
fn unsure(view: &PlayerView, pos: Hex) -> bool {
    pos.within(3).into_iter().any(|h| {
        view.tile(h).is_some_and(|t| !t.explored)
            || view.units.iter().any(|u| u.pos == h && u.owner != view.me)
            || view.barbarian_camps.iter().any(|c| c.pos == h)
    })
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
    let (mut paid, mut no_amount, mut no_land) = (0, 0, 0);
    let mut tally = Tally::default();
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
                no_land += 1;
                continue;
            };
            let mut s = s.clone();
            for t in &mut s.map.tiles {
                t.wonder = t.wonder.filter(|w| *w != wonder);
            }
            s.map.get_mut(tile).unwrap().wonder = Some(wonder);
            let view = player_view(&s, p);
            let promise =
                site_founding(&view, UnitKind::Settler, score.pos, &[]).unwrap_or_default();
            if promise.wonders.is_empty() {
                let mongols = s.player(p).faction == Faction::Mongols;
                assert!(mongols || unsure(&view, score.pos), "{p:?} {:?}", score.pos);
                no_amount += 1;
                continue;
            }
            let (next, id, why_not) = founded(&s, p, settler, score.pos);
            if !tally.keep(why_not) {
                continue;
            }
            for (wonder, gain) in promise.wonders {
                let at = format!("{:?} {:?} {wonder:?}", s.player(p).faction, score.pos);
                assert_eq!(wonder_effect(&next, id, wonder), gain, "{at}");
                paid += i32::from(gain != Yields::ZERO);
            }
        }
    }
    tally.expect(24, &[]);
    assert_eq!((paid, no_amount, no_land), (16, 121, 0));
}

#[test]
fn a_wonder_tile_quotes_what_it_adds_once_bought() {
    let mut paid = 0;
    let mut tally = Tally::default();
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
            let after = &next.cities[&city];
            assert_eq!(next.map.get(tile).unwrap().city, Some(city));
            if !tally.keep(if changed(&s.cities[&city], after) {
                Some(CHANGED)
            } else {
                raided(&next, city).then_some(RAIDED)
            }) {
                continue;
            }
            let gain = offer.wonder_gain.unwrap();
            let at = format!("{:?} {wonder:?}", s.player(p).faction);
            assert_eq!(wonder_effect(&next, city, wonder), gain, "{at}");
            paid += i32::from(gain != Yields::ZERO);
        }
    }
    tally.expect(24, &[(CHANGED, 2), (RAIDED, 3)]);
    assert_eq!(paid, 24);
}

#[test]
fn a_technology_quotes_what_it_really_adds() {
    for (tech, expected, compared, skipped) in [
        (
            TechId::ScientificMethod,
            37,
            67,
            [(CHANGED, 13), (RAIDED, 1)],
        ),
        (TechId::RecursiveAi, 63, 66, [(CHANGED, 12), (RAIDED, 3)]),
    ] {
        let mut paid = 0;
        let mut tally = Tally::default();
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
                let next = play(&s, p, Vec::new());
                assert!(
                    next.player(p).techs.contains(&tech),
                    "{tech:?} was not finished"
                );
                let mut without = next.clone();
                without.player_mut(p).techs.remove(&tech);
                for city in s.cities_of(p) {
                    let after = &next.cities[&city.id];
                    assert_eq!(after.owner, p);
                    if !tally.keep(if changed(city, after) {
                        Some(CHANGED)
                    } else {
                        (raided(&s, city.id) != raided(&next, city.id)).then_some(RAIDED)
                    }) {
                        continue;
                    }
                    let gain = option.income_change.iter().find(|g| g.label == city.name);
                    let gain = gain.map_or(Yields::ZERO, |g| g.yields);
                    let at = format!("{tech:?} {:?} {}", s.player(p).faction, city.name);
                    assert_eq!(own(&next, city.id) - own(&without, city.id), gain, "{at}");
                    paid += i32::from(gain != Yields::ZERO);
                }
            }
        }
        tally.expect(compared, &skipped);
        assert_eq!(paid, expected, "{tech:?}");
    }
}
