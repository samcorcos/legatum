//! Value of information from a fogged PlayerView: public army strength, sighting freshness and
//! likely routes. None of these estimates reveals an unseen current unit position.

use crate::scripted::Planner;
use legatum_core::{UnitKind, data};

impl Planner<'_> {
    /// Give a reachable, high-value stale conquest nominee a current sighting. This uses only
    /// the remembered city position and explored, legal ground in this player's view.
    pub(crate) fn refresh_stale_nominee(&mut self) {
        if !self.hard_defense() || self.decisions.stale_nominee == 0 {
            return;
        }
        let Some(id) = self.choose_conquest_city(false) else {
            return;
        };
        let Some(city) = self.view().cities.iter().find(|c| c.id == id) else {
            return;
        };
        if !self.stale_city(city) {
            return;
        }
        let pos = city.pos;
        let mut units: Vec<_> = self
            .ctx
            .own_units
            .iter()
            .copied()
            .filter(|u| {
                u.military
                    && !self.has_acted(u.id)
                    && !self.unit_protected_by_allocation(u.id)
                    && (u.kind == UnitKind::Scout
                        || u.pos.distance(pos) <= self.decisions.conquest_home_distance)
                    && (u.kind == UnitKind::Scout || u.max_moves >= 2)
                    && (u.kind == UnitKind::Scout
                        || !self.ctx.own_cities.iter().any(|c| c.pos == u.pos))
            })
            .collect();
        units.sort_by_key(|u| {
            (
                u.kind != UnitKind::Scout,
                -u.max_moves,
                data::unit_stats_for(self.faction, u.kind).cost,
                u.id,
            )
        });
        for unit in units {
            let mut best = None;
            for h in pos.within(data::UNIT_SIGHT) {
                if h == unit.pos {
                    continue;
                }
                let Some(tile) = self.view().tile(h) else {
                    continue;
                };
                if !tile.explored
                    || tile.move_cost().is_none()
                    || !self
                        .view()
                        .passage_allowed(self.view().me, unit.kind, tile.owner)
                    || !self.free_tile_for(unit, h)
                    || !(if unit.kind == UnitKind::Scout {
                        self.safe_scout_tile(unit, h)
                    } else {
                        self.safe_campaign_tile(h)
                    })
                {
                    continue;
                }
                let Some(step) = self.campaign_approach(unit, h) else {
                    continue;
                };
                let candidate = (unit.pos.distance(h), h.distance(pos), h, step);
                if best.is_none_or(|old| candidate < old) {
                    best = Some(candidate);
                }
            }
            if let Some((_, _, _, step)) = best {
                self.move_or_hold(unit, step);
                return;
            }
        }
    }
}

#[cfg(test)]
mod athens_8947_tests {
    use crate::{Brain, ScriptedBrain};
    use flate2::read::GzDecoder;
    use legatum_core::{AiDifficulty, Faction, Order, PlayerView, UnitId};

    #[test]
    fn celtic_t61_sends_an_idle_unit_to_refresh_eleusis() {
        let mut view: PlayerView = serde_json::from_reader(GzDecoder::new(
            include_bytes!("fixtures/athens-8947/T61-p4.view.json.gz").as_slice(),
        ))
        .unwrap();
        crate::fixture::grant_split_techs(&mut view);
        let memory: crate::OpponentMemory = serde_json::from_reader(GzDecoder::new(
            include_bytes!("fixtures/athens-8947/T61-p4.memory.json.gz").as_slice(),
        ))
        .unwrap();
        let mut old =
            ScriptedBrain::with_difficulty(Faction::Celts, 7, view.me, AiDifficulty::Hard);
        old.decisions.stale_nominee = 0;
        // Supported defence also moves these idle units; off in both arms so the re-scout is what is tested.
        old.decisions.supported_defence = 0;
        old.restore_opponent_memory(memory.clone());
        let old_orders = old.orders(&view);
        assert!(
            old_orders
                .iter()
                .any(|o| matches!(o, Order::SkipUnit { unit } if *unit == UnitId(14)))
        );
        assert!(
            old_orders
                .iter()
                .any(|o| matches!(o, Order::SkipUnit { unit } if *unit == UnitId(77)))
        );

        let mut new =
            ScriptedBrain::with_difficulty(Faction::Celts, 7, view.me, AiDifficulty::Hard);
        new.decisions.supported_defence = 0;
        // Rules 140: Metallurgy now needs Gunpowder, so the best technology Eleusis's captive
        // offer can teach is worth less and Trebizond outranks it on the default weight. Raise
        // the weight so Eleusis stays the nominee and the stale re-scout is what is tested.
        new.decisions.greece_captive_attack *= 2;
        new.restore_opponent_memory(memory);
        let orders = new.orders(&view);
        assert!(orders.iter().any(|o| matches!(o, Order::MoveUnit { unit, .. } if *unit == UnitId(14) || *unit == UnitId(77))), "orders: {orders:?}");
    }
}
