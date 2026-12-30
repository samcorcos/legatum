//! Colonies beta. Geography determines status even after conquest or purchase.
use crate::bitset::BitSet;
use crate::governor::can_start;
use crate::resources::{self, ViewSupply};
use crate::state::City;
use crate::{
    BuildingKind, CityId, Faction, GameState, Hex, IndustryProject, PlayerId, PlayerView,
    ProductionItem, TechId, data, economy, improvements,
};
use std::cmp::Reverse;

/// Added to the chosen home size. Includes the deep-water gap.
pub const WIDTH: i32 = 20;
pub const OCEAN_TECH: TechId = TechId::Banking;

pub fn map_width(home: i32, enabled: bool) -> i32 {
    if enabled {
        home.saturating_add(WIDTH)
    } else {
        home
    }
}

impl crate::experiments::RuleExperiments {
    /// Outside Colonies, Ocean is impassable and can stand for a blocked tactical tile.
    pub fn embarked_on(&self, terrain: crate::Terrain) -> bool {
        terrain == crate::Terrain::Coast || (self.colonies && terrain == crate::Terrain::Ocean)
    }
}

impl GameState {
    pub fn overseas(&self, pos: Hex) -> bool {
        self.setup.rule_experiments.colonies && pos.to_offset().0 >= self.map.width - WIDTH
    }

    pub fn can_cross_ocean(&self, owner: PlayerId) -> bool {
        self.setup.rule_experiments.colonies
            && self.can_embark_coast(owner)
            && self.player(owner).techs.contains(&OCEAN_TECH)
    }
}

impl PlayerView {
    pub fn overseas(&self, pos: Hex) -> bool {
        self.rule_experiments.colonies && pos.to_offset().0 >= self.width - WIDTH
    }

    pub fn can_cross_ocean(&self, owner: PlayerId) -> bool {
        self.rule_experiments.colonies
            && self.can_embark_coast(owner)
            && self.research.known.contains(&OCEAN_TECH)
    }
}

/// The best tile improvement by repair, then strategic, bonus and plain land, then yield. The
/// nearest tile wins a tie.
fn best_improvement(
    state: &GameState,
    city: &City,
    only: impl Fn(bool, bool) -> bool,
    supply: Option<&ViewSupply>,
) -> Option<ProductionItem> {
    let player = state.player(city.owner);
    let rules = state.setup.rule_experiments;
    let knows = |t: TechId| player.techs.contains(&t);
    improvements::candidates(state, city)
        .into_iter()
        .filter(|item| can_start(state, city, *item, supply))
        .filter_map(|item| {
            let ProductionItem::Improvement { improvement, tile } = item else {
                return None;
            };
            let known = state
                .map
                .get(tile)?
                .resource
                .filter(|r| resources::known(rules, *r, knows));
            let strategic = known.is_some_and(resources::is_strategic);
            let repair = improvements::is_repair_kind(state, tile, improvement);
            if !only(strategic, repair) {
                return None;
            }
            let mut gain = match known.filter(|r| improvements::kind_for(*r) == improvement) {
                Some(r) => improvements::resource_yields(rules, r, knows),
                None => improvements::terrain_yields(improvement, knows),
            };
            if player.faction == Faction::Egypt && rules.egypt_nile() {
                gain.production = 0;
            }
            if data::no_gold_rules(rules.faction_rules_off, player.faction) {
                gain.gold = 0;
            }
            let tier = if strategic {
                3
            } else {
                1 + i32::from(known.is_some())
            };
            let score = gain.food * 3 + gain.production * 3 + gain.gold * 2 + gain.science * 2;
            let near = Reverse((tile.distance(city.pos), tile));
            Some(((repair, tier, score, near), item))
        })
        .max_by_key(|(key, _)| *key)
        .map(|(_, item)| item)
}

/// What a colony makes with its own Production.
fn build(state: &GameState, city: &City, supply: Option<&ViewSupply>) -> Option<ProductionItem> {
    use BuildingKind::*;
    let rules = state.setup.rule_experiments;
    let project = match state.player(city.owner).faction {
        Faction::Egypt if rules.egypt_nile() => IndustryProject::Grow,
        Faction::Inca if rules.inca_mita() => IndustryProject::Food,
        _ => IndustryProject::Gold,
    };
    let fallback = || {
        let item = ProductionItem::Project { project };
        can_start(state, city, item, supply).then_some(item)
    };
    if project == IndustryProject::Grow
        && economy::city_yield_totals(state, city, None, None).food
            <= data::FOOD_PER_POP * city.population
    {
        return fallback();
    }
    best_improvement(state, city, |strategic, _| strategic, supply)
        .or_else(|| best_improvement(state, city, |_, repair| repair, supply))
        .or_else(|| {
            [Granary, Workshop, Market, Library]
                .into_iter()
                .enumerate()
                .map(|(i, building)| (i, ProductionItem::Building { building }))
                .filter(|(_, item)| can_start(state, city, *item, supply))
                .min_by_key(|(i, item)| (economy::city_production_cost(state, city, *item), *i))
                .map(|(_, item)| item)
        })
        .or_else(|| best_improvement(state, city, |_, _| true, supply))
        .or_else(fallback)
}

/// Every colony develops itself. A standing project gives way to new work.
pub(crate) fn schedule(state: &mut GameState, planning: Option<(PlayerId, &BitSet)>) {
    let ids: Vec<CityId> = state
        .cities
        .values()
        .filter(|c| state.overseas(c.pos) && planning.is_none_or(|(p, _)| p == c.owner))
        .map(|c| c.id)
        .collect();
    for id in ids {
        let c = &state.cities[&id];
        if c.resistance > 0
            || crate::rules::occupation::city_freeze(state, c).is_some()
            || state.player(c.owner).tomb_work
            || c.producing
                .is_some_and(|item| !matches!(item, ProductionItem::Project { .. }))
        {
            continue;
        }
        let supply =
            planning.and_then(|(p, sight)| ViewSupply::planning_with_visible(state, p, sight));
        if let Some(item) = build(state, c, supply.as_ref())
            && c.producing != Some(item)
        {
            let egypt = crate::rules::cities::egypt_building(state, c, item);
            let c = state.cities.get_mut(&id).expect("listed");
            c.switch_production_for(Some(item), egypt);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Faction, GameSetup, Order, Terrain, UnitKind, game, mapgen, new_game, player_view,
        rules::{battle, cities},
    };

    fn setup(seed: u64) -> GameSetup {
        let mut s = GameSetup::standard(seed, [Faction::Germany, Faction::India]);
        s.width = map_width(s.width, true);
        s.rule_experiments.colonies = true;
        s
    }

    #[test]
    fn colonies_preserve_home_and_a_deep_barrier() {
        for (w, h, n) in [(40, 26, 4), (48, 32, 6), (60, 40, 8)] {
            let mut s = setup(4035);
            s.players.truncate(n);
            s.width = w + WIDTH;
            s.height = h;
            let (map, starts) = mapgen::generate(&s);
            s.width = w;
            s.rule_experiments.colonies = false;
            let (home, original) = mapgen::generate(&s);
            assert_eq!(starts.len(), n);
            assert_eq!(starts, original);
            for row in 0..h {
                let i = (row * map.width) as usize;
                let j = (row * w) as usize;
                assert_eq!(map.tiles[i..i + w as usize], home.tiles[j..j + w as usize]);
                assert!(
                    (w - 1..w + 2).all(|x| map.tiles[i + x as usize].terrain == Terrain::Ocean)
                );
            }
            assert!(
                map.hexes()
                    .filter(|p| p.to_offset().0 >= w && map.get(*p).unwrap().resource.is_some())
                    .count()
                    >= 16
            );
        }
    }

    #[test]
    fn colonies_ocean_is_personal_and_routes_match() {
        let mut s = new_game(&setup(9));
        let p = PlayerId(0);
        let a = Hex::from_offset(s.map.width - WIDTH, 10);
        let b = Hex::from_offset(s.map.width - WIDTH + 1, 10);
        for who in [p, PlayerId(1)] {
            s.player_mut(who).techs.insert(TechId::Sailing);
            for h in [a, b] {
                let i = s.map.index(h).unwrap();
                s.player_mut(who).explored.set(i);
            }
        }
        assert_eq!(s.tile_move_cost_for(p, b), None);
        assert!(
            player_view(&s, p)
                .movement_path(p, UnitKind::Scout, a, b)
                .is_none()
        );
        s.player_mut(p).techs.insert(OCEAN_TECH);
        assert_eq!(s.tile_move_cost_for(p, b), Some(1));
        assert_eq!(s.tile_move_cost_for(PlayerId(1), b), None);
        assert!(
            player_view(&s, p)
                .movement_path(p, UnitKind::Scout, a, b)
                .is_some()
        );
    }

    #[test]
    fn colonies_cross_found_and_keep_building_without_orders() {
        let mut setup = setup(42);
        setup.barbarians = false;
        let mut s = new_game(&setup);
        let p = PlayerId(0);
        let w = s.map.width - WIDTH;
        let from = Hex::from_offset(w - 1, 12);
        let to = Hex::from_offset(w + 10, 12);
        let iron = crate::resources::Resource::Iron;
        s.map.get_mut(to).unwrap().resource = Some(iron);
        s.player_mut(p).techs.insert(TechId::IronWorking);
        let before = crate::resources::remaining_deposit_supply(&s, p, iron);
        for x in w - 1..=w + 10 {
            let i = s.map.index(Hex::from_offset(x, 12)).unwrap();
            s.player_mut(p).explored.set(i);
        }
        let unit = game::spawn_unit(&mut s, p, UnitKind::Settler, from);
        s.player_mut(p).techs.insert(TechId::Sailing);
        s.player_mut(p).techs.insert(OCEAN_TECH);
        for _ in 0..10 {
            let orders =
                std::collections::BTreeMap::from([(p, vec![Order::MoveUnit { unit, to }])]);
            (s, _) = crate::resolve_turn(&s, &orders);
            if s.units[&unit].pos == to {
                break;
            }
        }
        assert_eq!(s.units[&unit].pos, to);
        let orders = std::collections::BTreeMap::from([(p, vec![Order::FoundCity { unit }])]);
        (s, _) = crate::resolve_turn(&s, &orders);
        let id = s.cities.values().find(|c| c.pos == to).unwrap().id;
        assert_eq!(s.cities[&id].population, 2);
        assert!(crate::resources::remaining_deposit_supply(&s, p, iron) > before);
        let first = s.cities[&id].producing.unwrap();
        for _ in 0..30 {
            (s, _) = crate::resolve_turn(&s, &Default::default());
            assert!(s.cities[&id].producing.is_some());
            if s.cities[&id].producing != Some(first) {
                return;
            }
        }
        panic!("colony never finished its first paid build");
    }

    #[test]
    fn colonies_do_not_displace_home_camps() {
        for enabled in [true, false] {
            let mut setup = setup(9);
            setup.barbarians = enabled;
            let mut s = new_game(&setup);
            s.turn = crate::rules::barbarians::FIRST_CAMP_TURN;
            let (s, _) = crate::resolve_turn(&s, &Default::default());
            let camps: Vec<_> = s.barbarians.iter().flat_map(|b| &b.camps).collect();
            let overseas = camps.iter().filter(|c| s.overseas(c.pos)).count();
            if enabled {
                assert!(overseas >= 3);
                assert!(camps.len() > overseas);
            } else {
                assert!(camps.is_empty());
            }
        }
    }

    #[test]
    fn colonies_are_managed_even_after_capture() {
        for provinces in [false, true] {
            let mut setup = setup(5);
            setup.rule_experiments.provinces = provinces;
            let mut s = new_game(&setup);
            let p = PlayerId(0);
            let pos = Hex::from_offset(s.map.width - 10, 12);
            let u = game::spawn_unit(&mut s, p, UnitKind::Settler, pos);
            let id = cities::found_city(&mut s, u, &mut vec![]).unwrap();
            for who in [p, PlayerId(2)] {
                if who != p {
                    battle::capture_city(&mut s, id, who, &mut vec![]);
                    s.cities.get_mut(&id).unwrap().resistance = 0;
                }
                assert_eq!(s.cities[&id].owner, who);
                assert!(
                    cities::validate_city_order(
                        &s,
                        who,
                        &Order::SetProductionQueue {
                            city: id,
                            queue: vec![]
                        }
                    )
                    .is_err()
                );
                schedule(&mut s, None);
                assert!(s.cities[&id].producing.is_some());
                assert!(
                    player_view(&s, who)
                        .cities
                        .iter()
                        .find(|c| c.id == id)
                        .unwrap()
                        .detail
                        .as_ref()
                        .unwrap()
                        .colony
                );
            }
        }
    }
}
