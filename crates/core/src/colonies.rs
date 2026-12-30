//! Colonies beta. Geography determines status even after conquest or purchase.
use crate::{GameState, Hex, PlayerId, PlayerView, TechId};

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
    pub fn can_cross_ocean(&self, owner: PlayerId) -> bool {
        self.rule_experiments.colonies
            && self.can_embark_coast(owner)
            && self.research.known.contains(&OCEAN_TECH)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Faction, GameSetup, Order, Terrain, UnitKind, game, mapgen, new_game, player_view,
        provinces,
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
        s.map.get_mut(to).unwrap().resource = Some(crate::resources::Resource::Iron);
        s.player_mut(p).techs.insert(TechId::IronWorking);
        let before = crate::rules::test_support::income(&s, p, crate::industry::SupplyKind::Iron);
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
        assert!(
            crate::rules::test_support::income(&s, p, crate::industry::SupplyKind::Iron) > before
        );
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
                provinces::schedule_member_builds(&mut s);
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
