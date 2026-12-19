//! Oil for Bombers (issue 2237): four behaviours read off the recorded human bomber games,
//! each behind its own gene and off by default.
//!
//! In the same seat and position the human claimed the free Oil beside his borders, kept his
//! Gold through the Air Power research and bought his Bombers the turn it landed, and kept Oil
//! out of his ground army. Hard spent the Gold at once on Oil ground units.
use crate::scripted::Planner;
use legatum_core::{AiDifficulty, Order, ProductionItem, Resource, TechId, UnitKind, data};

/// Gold a Bomber costs to buy before any city offers one (400 Production at the 200% rate).
const BOMBER_GOLD: i32 = 800;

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

    /// Bombers based, under way and bought this turn.
    fn bombers_in_hand(&self) -> i32 {
        let v = self.view();
        let is_bomber = |i: &ProductionItem| matches!(i, ProductionItem::Unit { unit } if data::is_bomber(*unit));
        let based = v
            .aircraft
            .iter()
            .filter(|a| a.owner == v.me && data::is_bomber(a.kind))
            .count();
        let building = self
            .ctx
            .own_cities
            .iter()
            .filter(|c| {
                c.detail
                    .as_ref()
                    .and_then(|d| d.producing)
                    .is_some_and(|i| is_bomber(&i))
            })
            .count();
        let bought = self
            .orders
            .iter()
            .filter(|o| matches!(o, Order::BuyItem { item, .. } if is_bomber(item)))
            .count();
        (based + building + bought) as i32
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
            for ring in 1..=data::CITY_WORK_RADIUS {
                for tile in c.pos.ring(ring) {
                    let free_oil = v.tile(tile).is_some_and(|t| {
                        t.explored && t.owner.is_none() && t.resource == Some(Resource::Oil)
                    });
                    if !free_oil {
                        continue;
                    }
                    if let Some(b) = d.buyable_tiles.iter().find(|b| b.tile == tile) {
                        candidates.push((false, b.price, c.id, tile));
                    } else if let Some(step) = d
                        .buyable_tiles
                        .iter()
                        .filter(|b| b.tile.distance(tile) == 1 && b.tile.distance(c.pos) < ring)
                        .min_by_key(|b| (b.price, b.tile))
                    {
                        candidates.push((true, step.price, c.id, step.tile));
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

    /// Gene `oil_wells`: an owned Oil deposit gets its Oil Well now (+1 Oil). The city buys it
    /// when the Gold is there and otherwise builds it next, unless it is under threat or within
    /// two turns of finishing its work.
    pub(crate) fn plan_oil_wells(&mut self) {
        if self.decisions.oil_wells == 0 || !self.oil_genes_apply() {
            return;
        }
        let floor = 100.max(self.ordinary_gold_reserve());
        let cities: Vec<_> = self.ctx.own_cities.iter().copied().enumerate().collect();
        for (ci, c) in cities {
            let Some(d) = c.detail.as_ref() else { continue };
            if d.resistance > 0 || self.ctx.threat[ci] > 0 {
                continue;
            }
            let Some(well) = d.options.iter().find(|o| {
                matches!(o.item, ProductionItem::Improvement { .. })
                    && o.improvement.as_ref().and_then(|i| i.resource) == Some(Resource::Oil)
            }) else {
                continue;
            };
            if let Some(cost) = well.buy_cost
                && well.buy_block.is_none()
                && !self.no_gold()
                && !self.city_buys_this_turn(c.id)
                && self.gold_left - cost >= floor
            {
                self.gold_left -= cost;
                self.orders.push(Order::BuyItem {
                    city: c.id,
                    item: well.item,
                });
                continue;
            }
            let ordered = self.orders.iter().any(|o| {
                matches!(o, Order::SetProduction { city, .. } | Order::SetProductionQueue { city, .. }
                    if *city == c.id)
            });
            let keeps = d.producing == Some(well.item)
                || d.turns_to_complete.is_some_and(|t| t > 0 && t <= 2)
                || d.producing.is_some_and(data::is_great_work_item)
                || matches!(d.producing, Some(ProductionItem::Unit { unit }) if data::is_aircraft(unit));
            if !ordered && !keeps {
                self.orders.push(Order::SetProduction {
                    city: c.id,
                    item: well.item,
                });
            }
        }
    }

    /// Gene `bomber_fund`: Gold held for Bombers we have the Oil for but not yet the aircraft,
    /// from the turn Air Power is being researched. Routine purchases and upgrades leave it
    /// alone; a Bomber purchase and an emergency defender do not.
    pub(crate) fn bomber_fund_gold(&self) -> i32 {
        let want = self.decisions.bomber_fund;
        if want == 0 || !self.oil_genes_apply() || self.no_gold() {
            return 0;
        }
        let v = self.view();
        if !v.research.known.contains(&TechId::AirPower)
            && v.research.current != Some(TechId::AirPower)
        {
            return 0;
        }
        let spare = v
            .supply
            .iter()
            .find(|s| s.resource == Resource::Oil)
            .map_or(0, |s| s.spare);
        let missing = (want - self.bombers_in_hand()).min(spare).max(0);
        let price = self
            .ctx
            .own_cities
            .iter()
            .filter_map(|c| c.detail.as_ref())
            .flat_map(|d| d.options.iter())
            .filter(|o| matches!(o.item, ProductionItem::Unit { unit } if data::is_bomber(unit)))
            .filter_map(|o| o.buy_cost)
            .min()
            .unwrap_or(BOMBER_GOLD);
        missing * price
    }

    /// How many Bombers `plan_air_offense_buys` may buy this turn: one, or with `bomber_fund`
    /// as many as the fund was held for.
    pub(crate) fn bomber_buys_per_turn(&self) -> i32 {
        if self.difficulty == AiDifficulty::Hard {
            self.decisions.bomber_fund.max(1)
        } else {
            1
        }
    }

    /// Gene `bomber_retire`: at war with Air Power, fewer Bombers than the gene, no spare Oil
    /// and no ground unit under way that holds some, the least experienced ground unit that
    /// uses Oil and stands clear of the enemy is disbanded, one a turn, keeping at least two.
    /// The reserve of `air_offense` keeps the freed Oil for aircraft.
    pub(crate) fn plan_bomber_retire(&mut self) {
        let want = self.decisions.bomber_retire;
        if want == 0 || !self.oil_genes_apply() || self.no_gold() {
            return;
        }
        let v = self.view();
        let at_war = v.players.iter().any(|p| {
            p.alive && !p.id.is_barbarian() && !v.same_team(v.me, p.id) && v.at_war(v.me, p.id)
        });
        if !at_war
            || !v.research.known.contains(&TechId::AirPower)
            || self.bombers_in_hand() >= want
        {
            return;
        }
        let spare = v
            .supply
            .iter()
            .find(|s| s.resource == Resource::Oil)
            .map_or(0, |s| s.spare);
        if spare > 0 {
            return;
        }
        // A ground unit under way that uses Oil is replaced by the aircraft first (`air_oil`).
        let ground_under_way = self.ctx.own_cities.iter().any(|c| {
            matches!(c.detail.as_ref().and_then(|d| d.producing),
                Some(ProductionItem::Unit { unit })
                    if !data::is_aircraft(unit)
                        && legatum_core::resources::unit_need(unit) == Some(Resource::Oil))
        });
        if ground_under_way {
            return;
        }
        let uses_oil = |k: UnitKind| legatum_core::resources::unit_need(k) == Some(Resource::Oil);
        let clear = |pos: legatum_core::Hex| {
            !v.units.iter().any(|e| {
                e.military
                    && e.owner != v.me
                    && !v.same_team(v.me, e.owner)
                    && (e.owner.is_barbarian() || v.at_war(v.me, e.owner))
                    && e.pos.distance(pos) <= 4
            })
        };
        let ground = self
            .ctx
            .own_units
            .iter()
            .filter(|u| uses_oil(u.kind))
            .count();
        // Keep a ground army: the human kept two Oil units beside his Bombers.
        if ground <= 2 {
            return;
        }
        let victim = self
            .ctx
            .own_units
            .iter()
            .filter(|u| uses_oil(u.kind) && !self.has_acted(u.id) && clear(u.pos))
            .min_by_key(|u| (u.level, data::unit_stats(u.kind).cost, u.hp, u.id))
            .map(|u| u.id);
        if let Some(id) = victim
            && self.unit_order(id, Order::DisbandUnit { unit: id })
        {
            self.ctx.own_units.retain(|u| u.id != id);
        }
    }
}
