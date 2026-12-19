//! Oil for Bombers (issue 2237, gene `oil_claim`, off by default): claim the free Oil beside our borders, as the recorded human
//! bomber players did (`docs/learnings/2026-12/19-bomber-oil-diagnosis.md`).
use crate::scripted::Planner;
use legatum_core::{AiDifficulty, Order, Resource, TechId, data};

impl Planner<'_> {
    fn oil_genes_apply(&self) -> bool {
        self.difficulty == AiDifficulty::Hard
            && self.view().research.known.contains(&TechId::Combustion)
    }

    fn city_buys_this_turn(&self, id: legatum_core::CityId) -> bool {
        self.orders.iter().any(|o| {
            matches!(o, Order::BuyItem { city, .. } | Order::BuyTile { city, .. } if *city == id)
        })
    }

    /// Gene `oil_claim`: buy the explored, unowned Oil tiles inside a city's work radius. A
    /// deposit supplies 2 Oil as soon as it is ours. One the border does not touch yet is
    /// reached by first buying the cheapest free tile between it and the border.
    pub(crate) fn plan_oil_claim(&mut self) {
        if self.decisions.oil_claim == 0 || !self.oil_genes_apply() || self.no_gold() {
            return;
        }
        let floor = 100.max(self.ordinary_gold_reserve());
        let v = self.view();
        // (a stepping tile comes after a direct claim, price, city, tile)
        let mut candidates: Vec<(bool, i32, legatum_core::CityId, legatum_core::Hex)> = Vec::new();
        for c in &self.ctx.own_cities {
            let Some(d) = c.detail.as_ref() else { continue };
            if c.occupation_lock.is_some() || d.resistance > 0 || self.city_buys_this_turn(c.id) {
                continue;
            }
            // The decision view carries no list of buyable tiles: a tile can be bought when
            // it is free, explored land inside the work radius that touches the city's land.
            let free = |h: legatum_core::Hex| {
                v.tile(h).filter(|t| {
                    t.explored
                        && t.owner.is_none()
                        && t.terrain.is_some_and(|x| {
                            !matches!(
                                x,
                                legatum_core::Terrain::Coast
                                    | legatum_core::Terrain::Ocean
                                    | legatum_core::Terrain::Mountains
                            )
                        })
                })
            };
            let touches =
                |h: legatum_core::Hex| h.neighbors().into_iter().any(|n| d.territory.contains(&n));
            for ring in 1..=data::CITY_WORK_RADIUS {
                for tile in c.pos.ring(ring) {
                    if free(tile).is_none_or(|t| t.resource != Some(Resource::Oil)) {
                        continue;
                    }
                    if touches(tile) {
                        if let Some(price) = crate::production::tile_buy_quote(c, tile) {
                            candidates.push((false, price, c.id, tile));
                        }
                    } else if let Some((price, step)) = tile
                        .neighbors()
                        .into_iter()
                        .filter(|s| s.distance(c.pos) < ring && free(*s).is_some() && touches(*s))
                        .filter_map(|s| Some((crate::production::tile_buy_quote(c, s)?, s)))
                        .min()
                    {
                        candidates.push((true, price, c.id, step));
                    }
                }
            }
        }
        candidates.sort();
        let mut cities = std::collections::BTreeSet::new();
        let mut tiles = std::collections::BTreeSet::new();
        for (_, price, city, tile) in candidates {
            if price <= 0
                || cities.contains(&city)
                || tiles.contains(&tile)
                || self.gold_left - price < floor
            {
                continue;
            }
            self.gold_left -= price;
            self.orders.push(Order::BuyTile { city, tile });
            cities.insert(city);
            tiles.insert(tile);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Brain;
    use legatum_core::resources::Resource;
    use legatum_core::{
        AiDifficulty, Faction, GameSetup, Hex, Order, TechId, Terrain, new_game, player_view,
    };

    /// Hard Egypt with Combustion, 900 Gold and a free Oil tile on ring 2 of its capital (the
    /// ring-1 tile between them ours when `touching`, free otherwise), as the planner sees it.
    fn orders(touching: bool, claim: i32) -> (Vec<Order>, Hex, Hex) {
        let mut setup = GameSetup::all_ai(2237);
        setup.players.truncate(2);
        setup.players[0].faction = Faction::Egypt;
        setup.players[0].difficulty = AiDifficulty::Hard;
        let mut state = new_game(&setup);
        let me = state.players[0].id;
        state.player_mut(me).techs.insert(TechId::Combustion);
        state.player_mut(me).gold = 900;
        let (city_id, pos) = state
            .cities
            .values()
            .find(|c| c.owner == me)
            .map(|c| (c.id, c.pos))
            .expect("capital");
        let land = |state: &legatum_core::GameState, h: Hex| {
            state
                .map
                .get(h)
                .is_some_and(|t| t.terrain.is_land() && t.terrain != Terrain::Mountains)
        };
        let (oil, step) = pos
            .ring(2)
            .into_iter()
            .filter(|&h| land(&state, h))
            .find_map(|h| {
                let step = h
                    .neighbors()
                    .into_iter()
                    .find(|&s| s.distance(pos) == 1 && land(&state, s))?;
                Some((h, step))
            })
            .expect("a ring-2 land tile behind a ring-1 land tile");
        // Everything around the capital is free and explored, but for the tile between when
        // the deposit is to touch the border.
        for ring in 1..=3 {
            for h in pos.ring(ring) {
                if let Some(t) = state.map.get_mut(h) {
                    t.owner = None;
                    t.city = None;
                    t.resource = None;
                }
                if let Some(i) = state.map.index(h) {
                    state.player_mut(me).explored.set(i);
                }
            }
        }
        state.map.get_mut(oil).unwrap().resource = Some(Resource::Oil);
        if touching {
            let t = state.map.get_mut(step).unwrap();
            t.owner = Some(me);
            t.city = Some(city_id);
        }
        let mut view = player_view(&state, me);
        for c in &mut view.cities {
            if let Some(d) = c.detail.as_mut() {
                d.buyable_tiles.clear();
            }
        }
        let mut params = crate::AiParams::default();
        assert!(params.set_decision_override("oil_claim", claim));
        let mut brain = crate::ScriptedBrain::with_params(
            Faction::Egypt,
            2237,
            me,
            AiDifficulty::Hard,
            &params,
        );
        (brain.plan(&view), oil, step)
    }

    fn bought(orders: &[Order], tile: Hex) -> bool {
        orders
            .iter()
            .any(|o| matches!(o, Order::BuyTile { tile: t, .. } if *t == tile))
    }

    #[test]
    fn hard_buys_a_free_oil_tile_that_touches_its_border() {
        let (on, oil, _) = orders(true, 1);
        assert!(bought(&on, oil), "orders: {on:?}");
        let (off, oil, _) = orders(true, 0);
        assert!(!bought(&off, oil), "gene off buys no tile: {off:?}");
    }

    #[test]
    fn hard_buys_the_tile_between_when_the_oil_does_not_touch() {
        let (on, oil, step) = orders(false, 1);
        assert!(bought(&on, step) && !bought(&on, oil), "orders: {on:?}");
    }
}
