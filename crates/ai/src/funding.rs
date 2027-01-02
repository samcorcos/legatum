//! The reserve ledger: one Gold runway forecast from the seat's own `PlayerView` economy,
//! read before any strategic commitment and again after this turn's own orders.
//!
//! When the runway is short the AI funds before it cuts: it stops discretionary Gold
//! spending, moves non-front cities off new troops (or onto Gold), carries a campaign only
//! if its capture comes first, and otherwise cuts its least useful units far from the front
//! on its own terms. The engine's bankruptcy disband (the costliest unit, wherever it
//! stands) should then almost never fire.

use crate::scripted::Planner;
use legatum_core::view::CityView;
use legatum_core::{Order, ProductionItem, UnitId};

/// The shortest runway the AI plans to keep, in Standard turns.
pub(crate) const RUNWAY_FLOOR: u32 = 4;

/// Turns this treasury still pays at `net` Gold per turn: `None` while income covers upkeep,
/// `Some(0)` when this turn already ends negative.
pub(crate) fn runway_of(gold: i32, net: i32) -> Option<u32> {
    if gold + net < 0 {
        return Some(0);
    }
    (net < 0).then(|| (gold / -net) as u32)
}

/// The empire's faction from `view.players`, falling back to a neutral-rate faction in
/// synthetic views that omit `players`.
fn view_faction(view: &legatum_core::PlayerView) -> legatum_core::Faction {
    view.players
        .iter()
        .find(|p| p.id == view.me)
        .map_or(legatum_core::Faction::Germany, |p| p.faction)
}

/// Net Gold/turn change from `SetProduction` orders in `orders`, using the last switch per city.
pub(crate) fn production_income_delta(view: &legatum_core::PlayerView, orders: &[Order]) -> i32 {
    view.cities
        .iter()
        .filter(|c| c.owner == view.me)
        .filter_map(|c| {
            let item = orders.iter().rev().find_map(|order| match order {
                Order::SetProduction { city, item } if *city == c.id => Some(*item),
                _ => None,
            })?;
            let d = c.detail.as_ref()?;
            let new_gold = d.options.iter().find(|o| o.item == item)?.yields.total.gold;
            Some(new_gold - d.yields.total.gold)
        })
        .sum()
}

/// The engine's upkeep for this many military units: the free allowance, the faction
/// rate and Strategic Logistics (`economy::upkeep_breakdown`). What a disband saves.
pub(crate) fn engine_military_upkeep_for(
    view: &legatum_core::PlayerView,
    faction: legatum_core::Faction,
    units: i32,
) -> i32 {
    let base = legatum_core::data::paid_military_upkeep_rules(
        view.rule_experiments.faction_rules_off,
        faction,
        (units - legatum_core::data::FREE_MILITARY_UNITS).max(0),
    );
    if view
        .research
        .known
        .contains(&legatum_core::data::upgrade_discount_tech(
            view.rule_experiments,
        ))
    {
        (3 * base + 3) / 4
    } else {
        base
    }
}

/// Troops completing this turn that `orders` leave in production.
fn completing_troops_for(view: &legatum_core::PlayerView, orders: &[Order]) -> i32 {
    view.cities
        .iter()
        .filter(|c| c.owner == view.me)
        .filter(|c| {
            !orders
                .iter()
                .any(|o| matches!(o, Order::SetProduction { city, .. } if *city == c.id))
        })
        .filter_map(|c| c.detail.as_ref())
        .filter(|d| {
            d.resistance <= 0
                && d.turns_to_complete == Some(1)
                && matches!(d.producing, Some(ProductionItem::Unit { unit })
                    if legatum_core::data::pays_upkeep(unit))
        })
        .count() as i32
}

/// Extra Gold/turn upkeep from non-waived Alliances accepted in `orders`.
pub(crate) fn alliance_upkeep_delta(view: &legatum_core::PlayerView, orders: &[Order]) -> i32 {
    let mut upkeep = 0;
    for order in orders {
        let Order::RespondToProposal {
            proposal,
            accept: true,
            ..
        } = order
        else {
            continue;
        };
        let Some(p) = view.diplomacy.proposals.iter().find(|p| p.id == *proposal) else {
            continue;
        };
        let partner = if p.from == view.team { p.to } else { p.from };
        upkeep += crate::diplomacy::treaty_upkeep(view, p.kind, partner);
    }
    upkeep
}

/// Outgoing Gold per turn committed by accepted incoming demands or outgoing proposals in `orders`.
fn gpt_deal_outflow(view: &legatum_core::PlayerView, orders: &[Order]) -> i32 {
    let mut outflow = 0;
    for order in orders {
        match order {
            Order::RespondToProposal {
                proposal,
                accept: true,
                ..
            } => {
                if let Some(p) = view.diplomacy.proposals.iter().find(|p| p.id == *proposal) {
                    let other = view.diplomacy.counterparty(p, view.team);
                    let gpt_pays_us = if p.from == other {
                        p.gold_per_turn
                    } else {
                        -p.gold_per_turn
                    };
                    outflow += (-gpt_pays_us).max(0);
                }
            }
            Order::ProposeTreaty { gold_per_turn, .. } if *gold_per_turn > 0 => {
                outflow += *gold_per_turn;
            }
            _ => {}
        }
    }
    outflow
}

/// Net Gold per turn after `orders`: purchases' new upkeep, disbands, troops still completing,
/// production switches that change city Gold, newly accepted non-waived Alliances, committed GPT
/// deals, and `extra_units` more troops.
pub(crate) fn projected_net_gold_for(
    view: &legatum_core::PlayerView,
    faction: legatum_core::Faction,
    orders: &[Order],
    extra_units: i32,
) -> i32 {
    let original = view
        .units
        .iter()
        .filter(|u| u.owner == view.me && legatum_core::data::pays_upkeep(u.kind))
        .count() as i32;
    let mut purchased = 0i32;
    let mut has_disband = false;
    let mut has_set_production = false;
    let mut has_diplomacy = false;
    for order in orders {
        match order {
            Order::BuyItem {
                item: ProductionItem::Unit { unit },
                ..
            }
            | Order::HireUnit { kind: unit, .. }
                if legatum_core::data::pays_upkeep(*unit) =>
            {
                purchased += 1
            }
            Order::DisbandUnit { .. } => has_disband = true,
            Order::SetProduction { .. } => has_set_production = true,
            Order::RespondToProposal { accept: true, .. } | Order::ProposeTreaty { .. } => {
                has_diplomacy = true
            }
            _ => {}
        }
    }
    let disbanded = if has_disband {
        view.units
            .iter()
            .filter(|u| {
                u.owner == view.me
                    && legatum_core::data::pays_upkeep(u.kind)
                    && orders
                        .iter()
                        .any(|o| matches!(o, Order::DisbandUnit { unit } if *unit == u.id))
            })
            .count() as i32
    } else {
        0
    };
    let completing = if has_set_production {
        completing_troops_for(view, orders)
    } else {
        view.cities
            .iter()
            .filter(|c| c.owner == view.me)
            .filter_map(|c| c.detail.as_ref())
            .filter(|d| {
                d.resistance <= 0
                    && d.turns_to_complete == Some(1)
                    && matches!(d.producing, Some(ProductionItem::Unit { unit })
                        if legatum_core::data::pays_upkeep(unit))
            })
            .count() as i32
    };
    let current = (original - disbanded) + purchased + completing + extra_units;
    let prod_delta = if has_set_production {
        production_income_delta(view, orders)
    } else {
        0
    };
    let (alliance_delta, gpt_outflow) = if has_diplomacy {
        (
            alliance_upkeep_delta(view, orders),
            gpt_deal_outflow(view, orders),
        )
    } else {
        (0, 0)
    };
    view.economy.gold_per_turn.total + prod_delta
        - (engine_military_upkeep_for(view, faction, current)
            - engine_military_upkeep_for(view, faction, original))
        - alliance_delta
        - gpt_outflow
}

/// Projected net Gold per turn after `orders`, deriving the empire's faction from `view`.
pub(crate) fn projected_net_gold(
    view: &legatum_core::PlayerView,
    orders: &[Order],
    extra_units: i32,
) -> i32 {
    projected_net_gold_for(view, view_faction(view), orders, extra_units)
}

impl Planner<'_> {
    /// The shortest runway the AI plans to keep, in Standard turns.
    pub(crate) fn runway_floor(&self) -> u32 {
        RUNWAY_FLOOR
    }

    /// The runway at the start of the turn from the seat's own economy forecast (current
    /// income minus upkeep), before any of this turn's orders. Troops about to complete are
    /// left out: funding pauses them before it commits anything else, so a campaign is judged
    /// on the runway it can actually keep.
    pub(crate) fn gold_runway(&self) -> Option<u32> {
        let e = &self.view().economy;
        runway_of(e.gold, e.gold_per_turn.total)
    }

    /// Net Gold per turn after this turn's orders so far: purchases' new upkeep, disbands,
    /// troops still completing, production switches that change city Gold, newly accepted
    /// non-waived Alliances, committed GPT deals, and `extra_units` more troops.
    pub(crate) fn planned_net_gold(&self, extra_units: i32) -> i32 {
        projected_net_gold_for(self.view(), self.faction, &self.orders, extra_units)
    }

    /// The army's upkeep over the shortest runway the AI plans to keep.
    pub(crate) fn upkeep_runway(&self) -> i32 {
        let v = self.view();
        let paid = |u: &&legatum_core::view::UnitView| {
            u.owner == v.me && legatum_core::data::pays_upkeep(u.kind)
        };
        let army = v.units.iter().filter(paid).count() as i32;
        RUNWAY_FLOOR as i32 * engine_military_upkeep_for(v, self.faction, army)
    }

    /// Gold kept to cover a projected per-turn deficit across `reserve_deficit_turns`.
    pub(crate) fn deficit_reserve(&self) -> i32 {
        self.decisions.reserve_deficit_turns * (-self.planned_net_gold(0)).max(0)
    }

    /// The runway after this turn's orders so far, from the Gold not yet spent.
    pub(crate) fn planned_runway(&self, extra_units: i32) -> Option<u32> {
        runway_of(self.gold_left, self.planned_net_gold(extra_units))
    }

    /// Whether spending `cost` more Gold this turn keeps the runway at the floor and
    /// preserves the deficit reserve.
    pub(crate) fn affordable_beyond_runway(&self, cost: i32) -> bool {
        let left = self.gold_left - cost;
        left >= self.deficit_reserve()
            && runway_of(left, self.planned_net_gold(0)).is_none_or(|r| r >= self.runway_floor())
    }

    /// A city that is defending itself keeps its own builds: threatened, in resistance, or
    /// with a hostile army or city close by.
    pub(crate) fn funding_front(&self, ci: usize, c: &CityView) -> bool {
        let v = self.view();
        self.ctx.threat[ci] > 0
            || (self.faction == legatum_core::Faction::India
                && self.difficulty == legatum_core::AiDifficulty::Normal
                && self.assessed_border_threat(c.pos))
            || c.detail.as_ref().is_some_and(|d| d.resistance > 0)
            || self.ctx.enemy_units.iter().any(|e| {
                e.military
                    && !e.owner.is_barbarian()
                    && v.at_war(v.me, e.owner)
                    && e.pos.distance(c.pos) <= 5
            })
            || self
                .ctx
                .enemy_cities
                .iter()
                .any(|e| v.at_war(v.me, e.owner) && e.pos.distance(c.pos) <= 5)
    }

    /// A unit within 4 hexes of a city we are at war with is at the front.
    pub(crate) fn at_front(&self, pos: legatum_core::Hex) -> bool {
        let v = self.view();
        self.ctx
            .enemy_cities
            .iter()
            .any(|c| v.at_war(v.me, c.owner) && pos.distance(c.pos) <= 4)
    }

    /// Within reach of one of our cities that an enemy at war stands near: a defender, the
    /// last unit to disband for upkeep (playtest 8.2: AIs disbanded healthy units beside the
    /// city the human was besieging, two turns before losing it).
    pub(crate) fn defending(&self, pos: legatum_core::Hex) -> bool {
        self.normal_defense()
            && self.ctx.own_cities.iter().any(|c| {
                c.pos.distance(pos) <= crate::military::DEFEND_RADIUS
                    && self.ctx.enemy_units.iter().any(|e| {
                        e.military
                            && !e.owner.is_barbarian()
                            && e.kind != legatum_core::UnitKind::Scout
                            && e.pos.distance(c.pos) <= crate::analysis::THREAT_RADIUS
                    })
            })
    }

    /// The active campaign's forecast capture lands inside this runway.
    pub(crate) fn campaign_capture_within(&self, runway: u32) -> bool {
        let Some(active) = &self.campaigns.active else {
            return false;
        };
        self.view()
            .cities
            .iter()
            .find(|c| c.id == active.target)
            .and_then(|city| self.campaign_siege_estimate(city, &active.committed))
            .is_some_and(|(turns, _)| turns.max(0) as u32 <= runway)
    }

    /// Funding before cutting, step (b) and the build rule: a non-front city doesn't start or
    /// continue a troop whose upkeep leaves less than the runway floor, unless the campaign's
    /// capture comes first. It switches to the non-unit option paying the most Gold instead;
    /// while the runway is short it also takes any option that raises Gold (a Germany
    /// Gold project, a Market) in place of a building that doesn't.
    pub(crate) fn fund_production_runway(&mut self) {
        let floor = self.runway_floor();
        let cities: Vec<(usize, &CityView)> =
            self.ctx.own_cities.iter().copied().enumerate().collect();
        for (ci, c) in cities {
            let Some(d) = &c.detail else { continue };
            if d.resistance > 0 {
                continue;
            }
            let ordered = self.orders.iter().rev().find_map(|o| match o {
                Order::SetProduction { city, item } if *city == c.id => Some(*item),
                _ => None,
            });
            let item = ordered.or(d.producing);
            let troop = matches!(item, Some(ProductionItem::Unit { unit })
                if self.view().rule_experiments.unit_stats_for(self.faction, unit).military);
            let civilian = matches!(item, Some(ProductionItem::Unit { .. })) && !troop;
            // A troop completing this turn is already in the planned upkeep.
            let counted = ordered.is_none() && d.turns_to_complete == Some(1);
            let front_insolvent = self.difficulty == legatum_core::AiDifficulty::Normal
                && matches!(item, Some(ProductionItem::Unit { unit })
                    if legatum_core::data::pays_upkeep(unit))
                && self.planned_runway(i32::from(!counted)) == Some(0);
            if self.funding_front(ci, c) && !front_insolvent {
                continue;
            }
            let pause = troop
                && self
                    .planned_runway(i32::from(!counted))
                    .is_some_and(|r| r < floor && !self.campaign_capture_within(r));
            // Gene `troop_runway`: a troop not yet under way must also leave the longer runway
            // (`Planner::troop_unfunded`).
            let pause = pause
                || !counted
                    && d.production_stored == 0
                    && matches!(item, Some(ProductionItem::Unit { unit })
                        if self.troop_unfunded(ci, c, unit) && !self.campaign_capture_within(0));
            let short = self.planned_runway(0).is_some_and(|r| r < floor);
            if !pause && (!short || civilian) {
                continue;
            }
            let current_gold = d
                .options
                .iter()
                .find(|o| Some(o.item) == item)
                .map_or(d.yields.total.gold, |o| o.yields.total.gold);
            let best = d
                .options
                .iter()
                .filter(|o| !matches!(o.item, ProductionItem::Unit { .. }))
                .filter(|o| self.gold_swap_allows(c, d, o) && self.best_wonder_site(d, o))
                .filter(|o| pause || o.yields.total.gold > current_gold)
                .max_by_key(|o| {
                    (
                        o.yields.total.gold - d.yields.total.gold,
                        -o.turns,
                        std::cmp::Reverse(o.item),
                    )
                })
                .map(|o| o.item)
                .or_else(|| pause.then(|| self.idle_project(d, None)).flatten());
            let Some(best) = best.filter(|b| Some(*b) != item) else {
                continue;
            };
            // An item bought this turn is done; it can't also be set as the city's production
            // (a tile improvement is refused once built).
            if self.orders.iter().any(
                |o| matches!(o, Order::BuyItem { city, item: bought } if *city == c.id && *bought == best),
            ) {
                continue;
            }
            self.orders
                .retain(|o| !matches!(o, Order::SetProduction { city, .. } if *city == c.id));
            if d.producing != Some(best) {
                self.orders.push(Order::SetProduction {
                    city: c.id,
                    item: best,
                });
            }
        }
    }

    /// Step (a): this turn's discretionary purchases may not leave the runway under the
    /// floor. `protected` purchases (emergency and threat defense) stand; the others are
    /// withdrawn, newest first, until the runway is restored.
    pub(crate) fn veto_unfunded_purchases(&mut self, protected: &[Order]) {
        let floor = self.runway_floor();
        while self.planned_runway(0).is_some_and(|r| r < floor)
            || self.gold_left < self.deficit_reserve()
        {
            let Some(i) = self
                .orders
                .iter()
                .rposition(|o| matches!(o, Order::BuyItem { .. }) && !protected.contains(o))
            else {
                return;
            };
            let Order::BuyItem { city, item } = self.orders.remove(i) else {
                unreachable!("found a purchase")
            };
            let refund = self.purchase_cost(city, item);
            self.gold_left += refund;
            self.record_blocked_expense(city, item, refund, crate::plan::BlockReason::RunwayFloor);
        }
    }

    /// Step (d): when funding still leaves the runway under the floor, cut the least useful
    /// field units far from the front now, on our terms, rather than let the treasury run
    /// dry and the engine take the costliest unit wherever it stands. Garrisons, committed
    /// campaign units and units at the front are never cut here.
    pub(crate) fn trim_unfunded_army(&mut self) {
        let floor = self.runway_floor();
        while self.planned_runway(0).is_some_and(|r| r < floor) {
            let units = self.upkeep_unit_count() + self.planned_military_purchases();
            if self.engine_military_upkeep(units) <= self.engine_military_upkeep(units - 1) {
                return;
            }
            let victim: Option<UnitId> = self
                .ctx
                .own_units
                .iter()
                .filter(|u| {
                    legatum_core::data::pays_upkeep(u.kind)
                        && !self.has_acted(u.id)
                        && !self.campaign_protects(u.id)
                        && !self.at_front(u.pos)
                        && !self.defending(u.pos)
                        && !self.ctx.own_cities.iter().any(|c| c.pos == u.pos)
                })
                .min_by_key(|u| (self.unit_keep_value(u), u.strength.max(u.ranged), u.id))
                .map(|u| u.id);
            let Some(id) = victim else { return };
            if !self.unit_order(id, Order::DisbandUnit { unit: id }) {
                return;
            }
            self.remove_own_unit(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::runway_of;
    use crate::Knobs;
    use crate::fixture::{ENEMY, ME, ViewBuilder, off};
    use crate::scripted::Planner;
    use legatum_core::{AiDifficulty, Faction, Order, ProductionItem, UnitKind};

    #[test]
    fn runway_counts_the_turns_the_treasury_still_pays() {
        // 9 Gold at -2: 7, 5, 3, 1 are paid; the fifth turn ends at -1.
        assert_eq!(runway_of(9, -2), Some(4));
        assert_eq!(runway_of(1, -2), Some(0));
        assert_eq!(runway_of(0, 0), None);
        assert_eq!(runway_of(5, 3), None);
        assert_eq!(runway_of(2, -2), Some(1));
    }

    fn insolvent_front() -> legatum_core::PlayerView {
        let troop = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let mut view = ViewBuilder::new(20, 16)
            .faction(Faction::India)
            .city(1, ME, off(5, 5), 3)
            .city(2, ENEMY, off(10, 5), 3)
            .unit(1, ME, UnitKind::Spearman, off(5, 5))
            .unit(2, ME, UnitKind::Spearman, off(6, 5))
            .gold(0)
            .build();
        view.economy.gold_per_turn.total = 0;
        let detail = view.cities[0].detail.as_mut().unwrap();
        detail.producing = Some(troop);
        detail.turns_to_complete = Some(1);
        view
    }

    #[test]
    fn insolvent_front_pauses_completing_troop_on_normal() {
        let view = insolvent_front();
        let front = &view.cities[0];
        let mut planner =
            Planner::new(&view, Knobs::for_faction(Faction::India), Faction::India, 7);
        planner.difficulty = AiDifficulty::Easy;
        assert!(planner.funding_front(0, front));
        assert_eq!(planner.planned_runway(0), Some(0));
        planner.fund_production_runway();
        assert!(planner.orders.is_empty());

        planner.difficulty = AiDifficulty::Normal;
        planner.fund_production_runway();
        assert!(planner.orders.iter().any(|order| matches!(order,
            Order::SetProduction { city, item } if *city == front.id && !matches!(item, ProductionItem::Unit { .. })
        )));
        assert_eq!(planner.planned_runway(0), None);
    }

    #[test]
    fn insolvent_front_rejects_new_upkeep_on_normal() {
        let mut view = insolvent_front();
        let detail = view.cities[0].detail.as_mut().unwrap();
        detail.producing = None;
        detail.turns_to_complete = None;
        let front = &view.cities[0];
        let mut planner =
            Planner::new(&view, Knobs::for_faction(Faction::India), Faction::India, 7);
        planner.difficulty = AiDifficulty::Normal;
        assert!(planner.troop_unfunded(0, front, UnitKind::Spearman));
        planner.difficulty = AiDifficulty::Easy;
        assert!(planner.funding_front(0, front));
        // On Easy, India's 10-turn runway still refuses a troop with 0 runway.
        assert!(planner.troop_unfunded(0, front, UnitKind::Spearman));
    }

    #[test]
    fn final_budget_counts_a_troop_that_cannot_be_paused() {
        let mut view = insolvent_front();
        view.cities[0].detail.as_mut().unwrap().options.clear();
        let extra = view.units[1].clone();
        view.units.push(extra);
        view.units.last_mut().unwrap().id = legatum_core::UnitId(3);
        view.economy.gold_per_turn.total = 0;
        let mut planner =
            Planner::new(&view, Knobs::for_faction(Faction::India), Faction::India, 7);
        planner.difficulty = AiDifficulty::Normal;
        assert_eq!(planner.planned_runway(0), Some(0));
        planner.disband_if_this_turn_overspent();
        assert!(
            planner
                .orders
                .iter()
                .any(|order| matches!(order, Order::DisbandUnit { .. }))
        );
    }

    #[test]
    fn accepted_alliance_upkeep_reduces_planned_net_gold_and_vetoes_non_emergency_buys() {
        use legatum_core::diplomacy::{PeaceProposal, ProposalId, TreatyKind};
        use legatum_core::{BuildingKind, CityId, TeamId};

        let mut view = ViewBuilder::new(20, 16)
            .faction(Faction::Athens)
            .city_with_detail(1, ME, off(5, 5), 3)
            .city_with_detail(2, ME, off(9, 5), 3)
            .city(3, ENEMY, off(15, 5), 3)
            .gold(100)
            .build();
        view.economy.gold_per_turn.total = 1;
        for p in view.players.iter_mut() {
            p.cities = 2;
        }
        let partner = TeamId(1);
        let proposal_id = ProposalId(42);
        view.diplomacy.proposals.push(PeaceProposal {
            settlement: None,
            explanation: None,
            id: proposal_id,
            kind: TreatyKind::Alliance,
            from: partner,
            to: view.team,
            proposer: ENEMY,
            created_turn: 10,
            respond_by: 12,
            relation_version: 0,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
            consents: Vec::new(),
            needs: Vec::new(),
            required_teams: Vec::new(),
        });

        let mut p = Planner::new(
            &view,
            Knobs::for_faction(Faction::Athens),
            Faction::Athens,
            7,
        );
        p.difficulty = AiDifficulty::Normal;
        p.decisions = p.decisions.for_faction(Faction::Athens);
        assert_eq!(p.planned_net_gold(0), 1);

        // Accept the non-waived Alliance in diplomacy: upkeep for 2 cities each turns net Gold negative.
        p.orders.push(Order::RespondToProposal {
            proposal: proposal_id,
            accept: true,
            explanation: None,
        });
        let alliance_upkeep = view.treaty_upkeep(TreatyKind::Alliance, partner);
        assert!(alliance_upkeep > 1);
        assert_eq!(p.planned_net_gold(0), 1 - alliance_upkeep);
        let expected_reserve = p.decisions.reserve_deficit_turns * (alliance_upkeep - 1);
        assert_eq!(p.deficit_reserve(), expected_reserve);
        assert!(!p.affordable_beyond_runway(100 - (expected_reserve - 1)));

        // An emergency (protected) buy stands, while a discretionary Granary buy that breaches
        // the deficit reserve is withdrawn by `veto_unfunded_purchases`.
        let emergency_buy = Order::BuyItem {
            city: CityId(1),
            item: ProductionItem::Unit {
                unit: UnitKind::Spearman,
            },
        };
        let optional_buy = Order::BuyItem {
            city: CityId(2),
            item: ProductionItem::Building {
                building: BuildingKind::Granary,
            },
        };
        let optional_cost = p.purchase_cost(
            CityId(2),
            ProductionItem::Building {
                building: BuildingKind::Granary,
            },
        );
        p.orders.push(emergency_buy.clone());
        p.orders.push(optional_buy.clone());
        p.gold_left = expected_reserve - 5;

        p.veto_unfunded_purchases(std::slice::from_ref(&emergency_buy));
        assert!(
            p.orders.contains(&emergency_buy),
            "protected emergency buy must remain"
        );
        assert!(
            !p.orders.contains(&optional_buy),
            "discretionary buy breaching deficit reserve must be vetoed"
        );
        assert_eq!(p.gold_left, expected_reserve - 5 + optional_cost);
    }

    #[test]
    fn opening_reserve_still_protects_deficit_runway() {
        let mut view = ViewBuilder::new(20, 16)
            .faction(Faction::Athens)
            .city_with_detail(1, ME, off(5, 5), 3)
            .gold(100)
            .build();
        view.economy.gold_per_turn.total = -4;
        let mut p = Planner::new(
            &view,
            Knobs::for_faction(Faction::Athens),
            Faction::Athens,
            7,
        );
        p.decisions = p.decisions.for_faction(Faction::Athens);
        let expected = p.deficit_reserve();
        assert!(expected > 0);
        assert!(p.ordinary_gold_reserve() >= expected);
    }

    #[test]
    fn gold_pause_skips_intact_walls_and_zero_turn_noops() {
        use legatum_core::{BuildingKind, IndustryProject};

        let troop = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let walls = ProductionItem::Building {
            building: BuildingKind::Walls,
        };
        let granary = ProductionItem::Building {
            building: BuildingKind::Granary,
        };
        let gold_project = ProductionItem::Project {
            project: IndustryProject::Gold,
        };

        let mut view = ViewBuilder::new(20, 16)
            .faction(Faction::India)
            .known_techs(&[legatum_core::TechId::Masonry])
            .city_with_detail(1, ME, off(5, 5), 4)
            .unit(1, ME, UnitKind::Spearman, off(5, 5))
            .unit(2, ME, UnitKind::Spearman, off(6, 5))
            .gold(0)
            .build();
        view.economy.gold_per_turn.total = 0;

        // City has intact Walls (`walls == true`, `walls_hp == walls_max_hp`), yet core still
        // offers `BuildingKind::Walls` for 1-prod/1-turn reinforcement (or 0-turn no-op).
        view.cities[0].walls = true;
        view.cities[0].walls_hp = 200;
        view.cities[0].walls_max_hp = 200;
        {
            let d = view.cities[0].detail.as_mut().unwrap();
            d.producing = Some(troop);
            d.turns_to_complete = Some(1);
            d.options.retain(|o| {
                matches!(
                    o.item,
                    ProductionItem::Unit {
                        unit: UnitKind::Spearman
                    } | ProductionItem::Building {
                        building: BuildingKind::Walls | BuildingKind::Granary
                    } | ProductionItem::Project {
                        project: IndustryProject::Gold
                    }
                )
            });
            assert!(
                d.options.iter().any(|o| o.item == walls)
                    && d.options.iter().any(|o| o.item == granary)
                    && d.options.iter().any(|o| o.item == gold_project),
                "fixture must include Walls, Granary, and Gold project: {:?}",
                d.options.iter().map(|o| o.item).collect::<Vec<_>>()
            );
            for o in &mut d.options {
                if o.item == walls {
                    o.cost = 1;
                    o.turns = 1;
                } else if o.item == granary {
                    o.turns = 6;
                }
            }
        }

        // 1. Intact Walls (turns == 1) must be excluded; swap picks Granary instead.
        let mut p = Planner::new(&view, Knobs::for_faction(Faction::India), Faction::India, 7);
        p.difficulty = AiDifficulty::Normal;
        p.fund_production_runway();
        assert!(
            p.orders.contains(&Order::SetProduction {
                city: view.cities[0].id,
                item: granary,
            }),
            "gold-pause swap must pick Granary over intact Walls reinforcement: {:?}",
            p.orders
        );

        // 2. An unfinishable non-project option (`turns == -1` from core `turns_needed`) must
        //    also be excluded even when walls are not intact.
        let mut unfinishable = view.clone();
        unfinishable.cities[0].walls = false;
        unfinishable.cities[0].walls_hp = 0;
        unfinishable.cities[0].walls_max_hp = 0;
        for o in &mut unfinishable.cities[0].detail.as_mut().unwrap().options {
            if o.item == walls {
                o.turns = -1;
            }
        }
        let mut p_unfin = Planner::new(
            &unfinishable,
            Knobs::for_faction(Faction::India),
            Faction::India,
            7,
        );
        p_unfin.difficulty = AiDifficulty::Normal;
        p_unfin.fund_production_runway();
        assert!(
            p_unfin.orders.contains(&Order::SetProduction {
                city: unfinishable.cities[0].id,
                item: granary,
            }),
            "gold-pause swap must skip unfinishable (-1 turn) non-project options: {:?}",
            p_unfin.orders
        );

        // 3. Damaged Walls (`walls_hp < walls_max_hp`, turns > 0) remain eligible for repair.
        let mut damaged = view.clone();
        damaged.cities[0].walls_hp = 100;
        for o in &mut damaged.cities[0].detail.as_mut().unwrap().options {
            if o.item == walls {
                o.turns = 2;
            }
        }
        let mut p_dmg = Planner::new(
            &damaged,
            Knobs::for_faction(Faction::India),
            Faction::India,
            7,
        );
        p_dmg.difficulty = AiDifficulty::Normal;
        p_dmg.fund_production_runway();
        assert!(
            p_dmg.orders.contains(&Order::SetProduction {
                city: damaged.cities[0].id,
                item: walls,
            }),
            "damaged Walls repair should stay eligible: {:?}",
            p_dmg.orders
        );

        // 4. When only intact Walls + Units + Projects remain under pause, fall back to Gold
        //    project rather than intact Walls or keeping the insolvent troop.
        let mut only_intact_walls = view.clone();
        only_intact_walls.cities[0]
            .detail
            .as_mut()
            .unwrap()
            .options
            .retain(|o| o.item != granary);
        let mut p_proj = Planner::new(
            &only_intact_walls,
            Knobs::for_faction(Faction::India),
            Faction::India,
            7,
        );
        p_proj.difficulty = AiDifficulty::Normal;
        p_proj.fund_production_runway();
        assert!(
            p_proj.orders.contains(&Order::SetProduction {
                city: only_intact_walls.cities[0].id,
                item: gold_project,
            }),
            "mature walled city with no other buildings should fall back to Gold project: {:?}",
            p_proj.orders
        );
    }
}
