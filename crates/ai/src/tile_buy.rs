//! Hard buys tiles with Gold (gene `buy_tiles`; `Order::BuyTile`).
//!
//! A buyable tile with a known strategic deposit is worth the Production per turn its supply
//! puts to work (`supply_value::own_gain`), or, when the empire has none of its era's resource
//! to spare, the users that resource would start. The tile is bought when that worth over
//! `buy_tiles` turns, at the buying rate of 2 Gold per Production, covers its price, and the
//! price fits in the Gold left above the reserve after every other purchase this turn.

use crate::scripted::Planner;
use legatum_core::resources::{self, Resource};
use legatum_core::{AiDifficulty, CityId, Hex, Order};

/// Gold per Production when buying (`BuyItem` costs 200% of the Production cost).
const GOLD_PER_PRODUCTION: i32 = 2;

impl Planner<'_> {
    /// Gene `buy_tiles`: buy the best-paying strategic tile of each city that has its one
    /// purchase free, best first, after every other purchase of the turn.
    ///
    /// `first`: the pass before routine city purchases (gene `buy_tiles_first`), skipped while
    /// a rival's army stands near an own city; otherwise the pass after every other purchase.
    pub(crate) fn plan_tile_buys(&mut self, first: bool) {
        let horizon = self.decisions.buy_tiles;
        if horizon == 0
            || self.difficulty != AiDifficulty::Hard
            || first != (self.decisions.buy_tiles_first > 0)
        {
            return;
        }
        if first
            && self
                .ctx
                .threat
                .iter()
                .zip(&self.ctx.barbarian_threat)
                .any(|(all, barbarian)| all > barbarian)
        {
            return;
        }
        let v = self.view();
        let faction = v.faction_of(v.me);
        let off = v.rule_experiments.faction_rules_off;
        let used: Vec<CityId> = self
            .orders
            .iter()
            .filter_map(|o| match o {
                Order::BuyItem { city, .. } | Order::BuyTile { city, .. } => Some(*city),
                _ => None,
            })
            .collect();
        // (worth in Gold, price, city, tile, resource)
        let mut offers: Vec<(i32, i32, CityId, Hex, Resource)> = Vec::new();
        for c in &self.ctx.own_cities {
            let Some(d) = c.detail.as_ref() else { continue };
            if d.buy_tile_blocker.is_some() || used.contains(&c.id) {
                continue;
            }
            for b in &d.buyable_tiles {
                let Some(r) = v
                    .tile(b.tile)
                    .and_then(|t| t.resource)
                    .filter(|r| resources::is_strategic(*r))
                else {
                    continue;
                };
                let supply = resources::deposit_supply(faction, off, false);
                let worth = self.supply_worth(r, supply) * GOLD_PER_PRODUCTION * horizon;
                if worth >= b.price {
                    offers.push((worth, b.price, c.id, b.tile, r));
                }
            }
        }
        // Best worth per Gold first; ties by tile and city for determinism.
        offers.sort_by(|a, b| {
            (i64::from(b.0) * i64::from(a.1))
                .cmp(&(i64::from(a.0) * i64::from(b.1)))
                .then(a.3.cmp(&b.3))
                .then(a.2.cmp(&b.2))
        });
        // Gene `buy_tiles_reserve` 1: a deposit is income for good, so it may spend the Gold
        // the ordinary reserve keeps for a defender; the turn's deficit stays covered. 2: only
        // while at War with nobody.
        let v = self.view();
        let at_war = v
            .players
            .iter()
            .any(|p| p.alive && p.id != v.me && !p.id.is_barbarian() && v.at_war(v.me, p.id));
        let light = match self.decisions.buy_tiles_reserve {
            0 => false,
            1 => true,
            _ => !at_war,
        };
        let reserve = if light {
            self.deficit_reserve()
        } else {
            self.gold_reserve() + self.held_gold()
        };
        let mut cities: Vec<CityId> = Vec::new();
        let mut tiles: Vec<Hex> = Vec::new();
        let mut taken: Vec<Resource> = Vec::new();
        for (_, price, city, tile, r) in offers {
            // One deposit of a resource a turn: the next one is priced on next turn's view.
            if cities.contains(&city) || tiles.contains(&tile) || taken.contains(&r) {
                continue;
            }
            if self.gold_left - price < reserve {
                continue;
            }
            self.gold_left -= price;
            self.orders.push(Order::BuyTile { city, tile });
            cities.push(city);
            tiles.push(tile);
            taken.push(r);
        }
    }

    /// A city's one purchase a turn: a later item purchase in a city that bought a tile first
    /// (an emergency defender) wins, and the tile's Gold returns.
    pub(crate) fn yield_tile_buys(&mut self) {
        let items: Vec<CityId> = self
            .orders
            .iter()
            .filter_map(|o| match o {
                Order::BuyItem { city, .. } => Some(*city),
                _ => None,
            })
            .collect();
        let v = self.view();
        let mut refund = 0;
        self.orders.retain(|o| match o {
            Order::BuyTile { city, tile } if items.contains(city) => {
                refund += v
                    .cities
                    .iter()
                    .find(|c| c.id == *city)
                    .and_then(|c| c.detail.as_ref())
                    .and_then(|d| d.buyable_tiles.iter().find(|b| b.tile == *tile))
                    .map_or(0, |b| b.price);
                false
            }
            _ => true,
        });
        self.gold_left += refund;
    }

    /// Production per turn `supply` more of `resource` is worth to this empire: what it puts to
    /// work, and at least two users of the empire's own era's resource when none is spare
    /// (its new units and key building cannot start without it).
    fn supply_worth(&self, resource: Resource, supply: i32) -> i32 {
        let v = self.view();
        let gain = crate::supply_value::own_gain(v, resource, supply);
        let lacking = resources::era_resource(v.era_of(v.me)) == Some(resource)
            && v.supply
                .iter()
                .find(|s| s.resource == resource)
                .is_some_and(|s| s.revealed && s.spare <= 0);
        if lacking {
            let user = crate::supply_value::per_user_production(
                v.rule_experiments,
                v.faction_of(v.me),
                resource,
            )
            .max(1);
            gain.max(2 * user)
        } else {
            gain
        }
    }
}
