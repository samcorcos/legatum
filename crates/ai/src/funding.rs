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

/// The production option shows gross city Gold. India's provincial court sends none
/// until its Revenue Office is complete, then all of it (or half with the Office rule off).
pub(crate) fn remitted_city_gold_for(
    view: &legatum_core::PlayerView,
    faction: legatum_core::Faction,
    city: &CityView,
    gross: i32,
) -> i32 {
    if faction == legatum_core::Faction::India
        && !city.is_capital
        && !view
            .rule_experiments
            .rule_off(legatum_core::experiments::FactionRule::IndiaRemittance)
    {
        if city.detail.as_ref().is_some_and(|d| {
            legatum_core::data::has_building(&d.buildings, legatum_core::BuildingKind::Market)
        }) {
            if !view
                .rule_experiments
                .rule_off(legatum_core::experiments::FactionRule::IndiaOfficeFull)
            {
                gross
            } else {
                gross / 2
            }
        } else {
            0
        }
    } else {
        gross
    }
}

/// Net Gold/turn change from `SetProduction` orders in `orders`, using the last switch per city.
pub(crate) fn production_income_delta(
    view: &legatum_core::PlayerView,
    faction: legatum_core::Faction,
    orders: &[Order],
) -> i32 {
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
            Some(
                remitted_city_gold_for(view, faction, c, new_gold)
                    - remitted_city_gold_for(view, faction, c, d.yields.total.gold),
            )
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
        .contains(&legatum_core::TechId::MilitaryEngineering)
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
    let cities = view.cities.iter().filter(|c| c.owner == view.me).count();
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
        if p.kind != legatum_core::diplomacy::TreatyKind::Alliance {
            continue;
        }
        let partner = if p.from == view.team { p.to } else { p.from };
        if view.alliance_upkeep_waived_by(view.team, partner).is_none() {
            upkeep += p.kind.upkeep_for_cities(cities);
        }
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
    let disbanded = view
        .units
        .iter()
        .filter(|u| {
            u.owner == view.me
                && legatum_core::data::pays_upkeep(u.kind)
                && orders
                    .iter()
                    .any(|o| matches!(o, Order::DisbandUnit { unit } if *unit == u.id))
        })
        .count() as i32;
    let purchased = orders
        .iter()
        .filter(|order| {
            matches!(order,
                Order::BuyItem { item: ProductionItem::Unit { unit }, .. }
                if legatum_core::data::pays_upkeep(*unit))
        })
        .count() as i32;
    let current =
        (original - disbanded) + purchased + completing_troops_for(view, orders) + extra_units;
    view.economy.gold_per_turn.total + production_income_delta(view, faction, orders)
        - (engine_military_upkeep_for(view, faction, current)
            - engine_military_upkeep_for(view, faction, original))
        - alliance_upkeep_delta(view, orders)
        - gpt_deal_outflow(view, orders)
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
                && self.difficulty == legatum_core::AiDifficulty::Hard
                && self.decisions.india_prewar_guard > 0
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
        self.hard_defense()
            && self.decisions.protect_defenders > 0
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
            let front_insolvent = self.difficulty == legatum_core::AiDifficulty::Hard
                && self.decisions.treasury_build_guard > 0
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
            let current_gold = self.remitted_city_gold(c, current_gold);
            let best = d
                .options
                .iter()
                .filter(|o| !matches!(o.item, ProductionItem::Unit { .. }))
                .filter(|o| self.gold_swap_allows(o.item))
                .filter(|o| pause || self.remitted_city_gold(c, o.yields.total.gold) > current_gold)
                .max_by_key(|o| {
                    (
                        self.remitted_city_gold(c, o.yields.total.gold)
                            - self.remitted_city_gold(c, d.yields.total.gold),
                        -o.turns,
                        std::cmp::Reverse(o.item),
                    )
                })
                .map(|o| o.item);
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
            self.ctx.own_units.retain(|u| u.id != id);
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
    fn insolvent_front_pauses_completing_troop_when_enabled() {
        let view = insolvent_front();
        let front = &view.cities[0];
        let mut planner =
            Planner::new(&view, Knobs::for_faction(Faction::India), Faction::India, 7);
        planner.difficulty = AiDifficulty::Hard;
        planner.decisions.treasury_build_guard = 0;
        assert!(planner.funding_front(0, front));
        assert_eq!(planner.planned_runway(0), Some(0));
        planner.fund_production_runway();
        assert!(planner.orders.is_empty());

        planner.decisions.treasury_build_guard = 1;
        planner.fund_production_runway();
        assert!(planner.orders.iter().any(|order| matches!(order,
            Order::SetProduction { city, item } if *city == front.id && !matches!(item, ProductionItem::Unit { .. })
        )));
        assert_eq!(planner.planned_runway(0), None);
    }

    #[test]
    fn insolvent_front_rejects_new_upkeep_when_enabled() {
        let mut view = insolvent_front();
        let detail = view.cities[0].detail.as_mut().unwrap();
        detail.producing = None;
        detail.turns_to_complete = None;
        let front = &view.cities[0];
        let mut planner =
            Planner::new(&view, Knobs::for_faction(Faction::India), Faction::India, 7);
        planner.difficulty = AiDifficulty::Hard;
        planner.decisions.treasury_build_guard = 0;
        assert!(!planner.troop_unfunded(0, front, UnitKind::Spearman));
        planner.decisions.treasury_build_guard = 1;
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
        planner.difficulty = AiDifficulty::Hard;
        planner.decisions.treasury_build_guard = 1;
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
    fn named_fund_upgrade_wave_respects_treasury_runway_under_deficit() {
        let phalangite_tech = legatum_core::data::unit_stats(UnitKind::Phalangite)
            .requires
            .expect("Phalangite requires a tech");
        let build_view = |gold: i32| {
            let mut view = ViewBuilder::new(20, 16)
                .faction(Faction::Athens)
                .city_with_detail(1, ME, off(5, 5), 3)
                .city(2, ENEMY, off(14, 5), 3)
                .unit(1, ME, UnitKind::Spearman, off(5, 5))
                .gold(gold)
                .build();
            view.economy.gold_per_turn.total = -5;
            view.research.known.push(phalangite_tech);
            view.units[0].upgrade_to = Some(UnitKind::Phalangite);
            view.units[0].upgrade_cost = Some(100);
            view.units[0].upgrade_breakdown = Some(legatum_core::Breakdown {
                total: 100,
                parts: Vec::new(),
            });
            view
        };

        // Thin treasury (119 Gold at -5 GPT): spending 100 leaves 19 Gold, breaching
        // both the 4-turn runway floor (20) and Athens's 6-turn deficit reserve (30).
        let thin = build_view(119);
        let mut p = Planner::new(
            &thin,
            Knobs::for_faction(Faction::Athens),
            Faction::Athens,
            7,
        );
        p.difficulty = AiDifficulty::Hard;
        p.decisions = p.decisions.for_faction(Faction::Athens);
        p.decisions.named_fund = 1;
        let fund = p.named_fund().expect("known upgrade wave");
        assert!(matches!(
            fund.kind,
            crate::gold_hold::FundKind::Upgrade(t) if t == phalangite_tech
        ));
        assert!(fund.ready);
        p.plan_modernization();
        assert!(
            !p.orders
                .iter()
                .any(|o| matches!(o, Order::UpgradeUnit { .. })),
            "upgrade wave must not drain a negative-GPT treasury to 19 Gold"
        );
        assert_eq!(p.gold_left, 119);

        // Comfortable treasury (140 Gold at -5 GPT): spending 100 leaves 40 Gold (>= 30
        // deficit reserve and 8-turn runway >= 4), so the upgrade proceeds.
        let funded = build_view(140);
        let mut p = Planner::new(
            &funded,
            Knobs::for_faction(Faction::Athens),
            Faction::Athens,
            7,
        );
        p.difficulty = AiDifficulty::Hard;
        p.decisions = p.decisions.for_faction(Faction::Athens);
        p.decisions.named_fund = 1;
        p.plan_modernization();
        assert!(
            p.orders
                .iter()
                .any(|o| matches!(o, Order::UpgradeUnit { .. })),
            "upgrade wave should proceed when treasury stays above the deficit runway"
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
        let partner = TeamId(1);
        let proposal_id = ProposalId(42);
        view.diplomacy.proposals.push(PeaceProposal {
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
        p.difficulty = AiDifficulty::Hard;
        p.decisions = p.decisions.for_faction(Faction::Athens);
        assert_eq!(p.planned_net_gold(0), 1);

        // Accept the non-waived Alliance in diplomacy: upkeep for 2 cities turns net Gold negative.
        p.orders.push(Order::RespondToProposal {
            proposal: proposal_id,
            accept: true,
            explanation: None,
        });
        let alliance_upkeep = TreatyKind::Alliance.upkeep_for_cities(2);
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
}
