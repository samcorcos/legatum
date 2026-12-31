//! Observer-only record of options as they pass through Normal's decision pipeline.
use crate::campaign::CampaignRefusal;
use crate::operation::OperationKind;
use crate::plan::PlanKind;
use legatum_core::diplomacy::TreatyKind;
use legatum_core::{CityId, Hex, Order, PlayerView, TeamId, UnitId};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct DecisionOption {
    pub domain: &'static str,
    pub option: String,
    pub outcome: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gate: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub winner_score: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub runner_up_score: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub displaced_by: Option<String>,
    /// Lifecycle status for strategic `plan` selections: distinguishes selection ->
    /// commitment -> emitted orders -> refusal/progress.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commitment: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refusal: Option<CampaignRefusal>,
    #[serde(skip)]
    pub selected_order: Option<Order>,
    #[serde(skip)]
    pub(crate) selected_op: Option<crate::operation::OperationKind>,
}

/// Snapshot of how the turn's selected strategic plan resolved into commitments or refusals.
#[derive(Clone, Debug, Default)]
pub(crate) struct PlanResolution {
    pub selected: Option<PlanKind>,
    pub active_campaign: Option<(CityId, Vec<UnitId>)>,
    pub active_operation: Option<(OperationKind, Vec<UnitId>)>,
    pub refusal: Option<CampaignRefusal>,
}

impl DecisionOption {
    pub(crate) fn new(
        domain: &'static str,
        option: impl Into<String>,
        outcome: &'static str,
    ) -> Self {
        Self {
            domain,
            option: option.into(),
            outcome,
            gate: None,
            score: None,
            winner_score: None,
            runner_up_score: None,
            displaced_by: None,
            commitment: None,
            refusal: None,
            selected_order: None,
            selected_op: None,
        }
    }
}

fn is_active_unit_order(order: &Order, unit: UnitId) -> bool {
    legatum_core::rules::units::order_unit(order) == Some(unit)
        && !matches!(order, Order::SkipUnit { .. } | Order::SleepUnit { .. })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RosterAction {
    /// No roster unit emitted an active order (idle, skipped, or sleeping).
    None,
    /// Roster units acted, but only by retreating/drifting away from the objective or refitting.
    RetreatingOrDrifting,
    /// At least one roster unit attacked, pillaged, or advanced toward the objective.
    EngagingOrAdvancing,
}

fn is_engaging_or_advancing(
    view: &PlayerView,
    order: &Order,
    unit: UnitId,
    target_pos: Option<Hex>,
) -> bool {
    match order {
        Order::RangedAttack { unit: u, .. } | Order::Pillage { unit: u } if *u == unit => true,
        Order::MoveUnit { unit: u, to } | Order::MoveUnitPath { unit: u, to, .. } if *u == unit => {
            let attacks_hostile = view
                .units
                .iter()
                .any(|e| e.pos == *to && !view.same_team(view.me, e.owner))
                || view
                    .cities
                    .iter()
                    .any(|c| c.pos == *to && !view.same_team(view.me, c.owner));
            if attacks_hostile {
                return true;
            }
            let Some(city_pos) = target_pos else {
                return true;
            };
            let Some(u_pos) = view.units.iter().find(|v| v.id == unit).map(|v| v.pos) else {
                return false;
            };
            let step_dest = match order {
                Order::MoveUnitPath { path, .. } => path.first().copied().unwrap_or(*to),
                _ => *to,
            };
            let before = u_pos.distance(city_pos);
            let after_dest = to.distance(city_pos);
            let after_step = step_dest.distance(city_pos);
            after_dest < before || after_step < before || (before <= 2 && after_dest <= before)
        }
        _ => false,
    }
}

fn classify_roster_action(
    view: &PlayerView,
    orders: &[Order],
    units: &[UnitId],
    target_pos: Option<Hex>,
) -> RosterAction {
    let mut saw_active = false;
    for &u in units {
        for o in orders {
            if !is_active_unit_order(o, u) {
                continue;
            }
            if is_engaging_or_advancing(view, o, u, target_pos) {
                return RosterAction::EngagingOrAdvancing;
            }
            saw_active = true;
        }
    }
    if saw_active {
        RosterAction::RetreatingOrDrifting
    } else {
        RosterAction::None
    }
}

fn is_defensive_production_item(item: legatum_core::types::ProductionItem) -> bool {
    match item {
        legatum_core::types::ProductionItem::Unit { unit } => {
            legatum_core::data::unit_stats(unit).military && unit != legatum_core::UnitKind::Scout
        }
        legatum_core::types::ProductionItem::Building { building } => matches!(
            building,
            legatum_core::types::BuildingKind::Walls
                | legatum_core::types::BuildingKind::UpgradeWalls
                | legatum_core::types::BuildingKind::Castle
                | legatum_core::types::BuildingKind::StarFort
                | legatum_core::types::BuildingKind::AirDefence
                | legatum_core::types::BuildingKind::WallsOfConstantinople
        ),
        legatum_core::types::ProductionItem::Wonder { .. }
        | legatum_core::types::ProductionItem::Project { .. }
        | legatum_core::types::ProductionItem::Improvement { .. } => false,
    }
}

fn is_snipe_engaging_or_advancing(
    view: &PlayerView,
    order: &Order,
    unit: UnitId,
    settler_pos: Option<Hex>,
) -> bool {
    match order {
        Order::RangedAttack { unit: u, .. } if *u == unit => true,
        Order::MoveUnit { unit: u, to } | Order::MoveUnitPath { unit: u, to, .. } if *u == unit => {
            let attacks_hostile = view
                .units
                .iter()
                .any(|e| e.pos == *to && !view.same_team(view.me, e.owner))
                || view
                    .cities
                    .iter()
                    .any(|c| c.pos == *to && !view.same_team(view.me, c.owner));
            if attacks_hostile {
                return true;
            }
            let Some(target_pos) = settler_pos else {
                return true;
            };
            let Some(u_pos) = view.units.iter().find(|v| v.id == unit).map(|v| v.pos) else {
                return false;
            };
            let step_dest = match order {
                Order::MoveUnitPath { path, .. } => path.first().copied().unwrap_or(*to),
                _ => *to,
            };
            let before = u_pos.distance(target_pos);
            to.distance(target_pos) < before || step_dest.distance(target_pos) < before
        }
        _ => false,
    }
}

#[allow(clippy::too_many_arguments)]
fn reconcile_war_plan(
    option: &mut DecisionOption,
    view: &PlayerView,
    orders: &[Order],
    against: TeamId,
    target_pos: Option<Hex>,
    committed: bool,
    committed_units: &[UnitId],
    refusal: Option<CampaignRefusal>,
    label: &str,
) {
    let declared_war = orders
        .iter()
        .any(|o| matches!(o, Order::DeclareWar { against: team, .. } if *team == against));
    let roster_action = if committed {
        classify_roster_action(view, orders, committed_units, target_pos)
    } else {
        RosterAction::None
    };

    if let Some(refusal) = refusal.filter(|_| !committed && !declared_war) {
        option.outcome = "refused";
        option.refusal = Some(refusal);
        option.gate = Some(refusal.reason().into());
        option.commitment = Some("refused".into());
        option.displaced_by = Some(format!("{label} refused: {}", refusal.reason()));
    } else if committed && roster_action == RosterAction::EngagingOrAdvancing {
        option.outcome = "executed";
        option.commitment = Some("committed_with_orders".into());
    } else if declared_war {
        option.outcome = "executed";
        option.commitment = Some("war_declared".into());
    } else if committed && roster_action == RosterAction::RetreatingOrDrifting {
        option.outcome = "committed_retreating";
        option.commitment = Some("retreated".into());
        option.displaced_by = Some(format!(
            "{label} committed roster retreated or drifted away from target"
        ));
    } else if committed {
        option.outcome = "committed_no_orders";
        option.commitment = Some("committed".into());
        option.displaced_by = Some(format!(
            "{label} committed but emitted no active orders this turn"
        ));
    } else {
        option.outcome = "selected_not_executed";
        option.commitment = Some("uncommitted".into());
        option.displaced_by = Some(format!(
            "selected {label} neither committed nor declared war"
        ));
    }
}

fn reconcile_plan(
    option: &mut DecisionOption,
    view: &PlayerView,
    orders: &[Order],
    plan: &PlanResolution,
) {
    let Some(selected) = plan.selected.as_ref() else {
        option.outcome = "selected_not_executed";
        option.commitment = Some("uncommitted".into());
        option.displaced_by = Some("selected plan did not take effect".into());
        return;
    };
    if format!("{selected:?}") != option.option {
        option.outcome = "selected_not_executed";
        option.commitment = Some("superseded".into());
        option.displaced_by = Some(format!("superseded by {selected:?}"));
        return;
    }

    match selected {
        PlanKind::Economy => {
            option.outcome = "executed";
            option.commitment = Some("active_plan".into());
        }
        PlanKind::Campaign { against, target } => {
            let committed_campaign = plan
                .active_campaign
                .as_ref()
                .filter(|(id, _)| *id == *target);
            let committed_operation = plan.active_operation.as_ref().filter(|(kind, _)| {
                matches!(kind, OperationKind::Strike { target: op_target, .. } if op_target == target)
            });
            let mut committed_units = Vec::new();
            if let Some((_, units)) = committed_campaign {
                committed_units.extend(units.iter().copied());
            }
            if let Some((_, roster)) = committed_operation {
                committed_units.extend(roster.iter().copied());
            }
            let target_pos = view.cities.iter().find(|c| c.id == *target).map(|c| c.pos);
            reconcile_war_plan(
                option,
                view,
                orders,
                *against,
                target_pos,
                committed_campaign.is_some() || committed_operation.is_some(),
                &committed_units,
                plan.refusal,
                "campaign",
            );
        }
        PlanKind::Contain { against } => {
            let committed_campaign = plan.active_campaign.as_ref().filter(|(id, _)| {
                view.cities
                    .iter()
                    .any(|c| c.id == *id && view.team_of(c.owner) == *against)
            });
            let committed_operation = plan.active_operation.as_ref().filter(|(kind, _)| {
                matches!(kind, OperationKind::Strike { against: op_against, .. } if op_against == against)
            });
            let mut committed_units = Vec::new();
            if let Some((_, units)) = committed_campaign {
                committed_units.extend(units.iter().copied());
            }
            if let Some((_, roster)) = committed_operation {
                committed_units.extend(roster.iter().copied());
            }
            let target_city = committed_campaign.map(|(id, _)| *id).or_else(|| {
                committed_operation.and_then(|(kind, _)| match kind {
                    OperationKind::Strike { target, .. } => Some(*target),
                    OperationKind::Defend { .. } | OperationKind::Pin { .. } => None,
                })
            });
            let target_pos = target_city
                .and_then(|cid| view.cities.iter().find(|c| c.id == cid))
                .map(|c| c.pos);
            reconcile_war_plan(
                option,
                view,
                orders,
                *against,
                target_pos,
                committed_campaign.is_some() || committed_operation.is_some(),
                &committed_units,
                plan.refusal,
                "containment campaign",
            );
        }
        PlanKind::Snipe {
            against,
            settler,
            by,
        } => {
            let declared_war = orders
                .iter()
                .any(|o| matches!(o, Order::DeclareWar { against: team, .. } if *team == *against));
            let settler_pos = view.units.iter().find(|u| u.id == *settler).map(|u| u.pos);
            let mut raider_engaged = false;
            let mut raider_acted = false;
            for o in orders {
                if !is_active_unit_order(o, *by) {
                    continue;
                }
                raider_acted = true;
                if is_snipe_engaging_or_advancing(view, o, *by, settler_pos) {
                    raider_engaged = true;
                    break;
                }
            }
            if raider_engaged {
                option.outcome = "executed";
                option.commitment = Some("orders_emitted".into());
            } else if declared_war {
                option.outcome = "executed";
                option.commitment = Some("war_declared".into());
            } else if raider_acted {
                option.outcome = "selected_not_executed";
                option.commitment = Some("retreated".into());
                option.displaced_by =
                    Some("selected snipe raider retreated or moved away from snipe target".into());
            } else {
                option.outcome = "selected_not_executed";
                option.commitment = Some("no_orders".into());
                option.displaced_by =
                    Some("selected snipe emitted no war declaration or raider order".into());
            }
        }
        PlanKind::Peace { with } => {
            let peace_order =
                orders.iter().any(|o| match o {
                    Order::ProposeTreaty {
                        to,
                        kind: TreatyKind::Peace,
                        ..
                    } => *to == *with,
                    Order::RespondToProposal {
                        proposal,
                        accept: true,
                        ..
                    } => view.diplomacy.proposals.iter().any(|p| {
                        p.id == *proposal && p.kind == TreatyKind::Peace && p.from == *with
                    }),
                    _ => false,
                });
            if peace_order || !view.teams_at_war(view.team, *with) {
                option.outcome = "executed";
                option.commitment = Some(
                    if peace_order {
                        "orders_emitted"
                    } else {
                        "already_at_peace"
                    }
                    .into(),
                );
            } else {
                option.outcome = "selected_not_executed";
                option.commitment = Some("no_orders".into());
                option.displaced_by =
                    Some("selected peace plan emitted no treaty offer or acceptance".into());
            }
        }
        PlanKind::Hold { city } => {
            let own_city = view
                .cities
                .iter()
                .find(|c| c.id == *city && c.owner == view.me);
            let emitted_hold_action = own_city.is_some_and(|c| {
                orders.iter().any(|o| match o {
                    Order::BuyItem { city: cid, item }
                    | Order::SetProduction { city: cid, item } => {
                        *cid == *city && is_defensive_production_item(*item)
                    }
                    Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. } => *to == c.pos,
                    _ => false,
                }) || view
                    .units
                    .iter()
                    .any(|u| u.owner == view.me && u.military && u.pos == c.pos)
            });
            if emitted_hold_action {
                option.outcome = "executed";
                option.commitment = Some("holding".into());
            } else {
                option.outcome = "selected_not_executed";
                option.commitment = Some("no_orders".into());
                option.displaced_by =
                    Some("selected hold emitted no defensive order and has no garrison".into());
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn reconcile(
    options: &mut [DecisionOption],
    view: &PlayerView,
    orders: &[Order],
    stages: &[crate::OrderStage],
    passes: &std::collections::BTreeMap<u32, Vec<&'static str>>,
    city_passes: &std::collections::BTreeMap<u32, Vec<&'static str>>,
    plan: &PlanResolution,
    operation: Option<&crate::operation::Operation>,
) {
    for option in options {
        if option.outcome != "selected" {
            continue;
        }
        if option.domain == "op_ranker" {
            match &option.selected_op {
                None => {
                    // `Continue` keeps the incumbent behavior with no new operation to review.
                    option.outcome = "executed";
                }
                Some(expected_kind) => match operation {
                    Some(op) if op.kind == *expected_kind && op.running() => {
                        option.outcome = "executed";
                    }
                    Some(op) if op.kind == *expected_kind => {
                        option.outcome = "aborted";
                        option.displaced_by =
                            Some(format!("operation ended during turn: {:?}", op.outcome));
                    }
                    Some(other) => {
                        option.outcome = "aborted";
                        option.displaced_by = Some(format!(
                            "operation replaced by {:?} ({:?})",
                            other.kind, other.outcome
                        ));
                    }
                    None => {
                        option.outcome = "aborted";
                        option.displaced_by =
                            Some("committed operation did not survive turn review".into());
                    }
                },
            }
            continue;
        }
        let Some(order) = &option.selected_order else {
            if option.domain == "plan" {
                reconcile_plan(option, view, orders, plan);
            } else {
                option.outcome = "selected_not_executed";
                option.displaced_by = Some("selection produced no final order".into());
            }
            continue;
        };
        if orders.contains(order) {
            option.outcome = "executed";
        } else {
            option.outcome = "selected_not_executed";
            option.displaced_by = stages
                .iter()
                .find_map(|stage| {
                    stage.rejected.iter().any(|r| &r.order == order).then(|| {
                        format!(
                            "{}: {}",
                            stage.name,
                            stage
                                .rejected
                                .iter()
                                .find(|r| &r.order == order)
                                .map_or("", |r| r.reason)
                        )
                    })
                })
                .or_else(|| {
                    match order {
                        Order::SetProduction { city, .. } | Order::BuyItem { city, .. } => {
                            if let Some(replacement) = orders.iter().find(|other| matches!(other,
                                Order::SetProduction { city: id, .. } | Order::BuyItem { city: id, .. } if id == city)) {
                                Some(format!("city order replaced by {replacement:?}; pass {}",
                                    city_passes.get(&city.0).and_then(|p| p.last()).copied().unwrap_or("unrecorded")))
                            } else {
                                Some("production selection emitted no final city order".to_owned())
                            }
                        }
                        other => {
                            let pass = legatum_core::rules::units::order_unit(other)
                                .and_then(|u| passes.get(&u.0))
                                .and_then(|p| p.last());
                            Some(pass.map_or_else(
                                || "unit selection emitted no final order".to_owned(),
                                |p| format!("later pass: {p}"),
                            ))
                        }
                    }
                });
        }
    }
}

/// Earlier city passes can assign production before routine scoring is reached. Include those
/// cities in the census as well, using the actual pass ownership and available item list.
pub(crate) fn complete_production(
    trace: &mut crate::OrderTrace,
    view: &legatum_core::PlayerView,
    orders: &[Order],
) {
    for (order, pass) in &trace.city_choices {
        if trace
            .decisions
            .iter()
            .any(|r| r.selected_order.as_ref() == Some(order))
        {
            continue;
        }
        let (domain, option) = match order {
            Order::SetProduction { city, item } => {
                ("production", format!("city={city:?} item={item:?}"))
            }
            Order::BuyItem { city, item } => (
                "purchase",
                format!("pass={pass} city={city:?} item={item:?}"),
            ),
            _ => continue,
        };
        let mut row = DecisionOption::new(domain, option, "selected");
        row.selected_order = Some(order.clone());
        trace.decisions.push(row);
    }
    let affordable = crate::supply::affordable(view);
    for city in view.cities.iter().filter(|c| c.owner == view.me) {
        let Some(detail) = &city.detail else {
            continue;
        };
        let available = affordable
            .cities
            .iter()
            .find(|c| c.id == city.id)
            .and_then(|c| c.detail.as_ref());
        for opt in &detail.options {
            if available.is_some_and(|d| d.options.iter().any(|a| a.item == opt.item)) {
                continue;
            }
            let mut row = DecisionOption::new(
                "production",
                format!("city={:?} item={:?}", city.id, opt.item),
                "gated_out",
            );
            row.gate = Some("strategic supply affordability".into());
            trace.decisions.push(row);
        }
    }
    for city in affordable
        .cities
        .iter()
        .filter(|c| c.owner == affordable.me)
    {
        let Some(detail) = &city.detail else {
            continue;
        };
        // Choosing the item already under construction needs no SetProduction order.
        // It is being executed by the city, not displaced by a later pass.
        for row in &mut trace.decisions {
            if row.outcome == "selected"
                && matches!(row.selected_order.as_ref(), Some(Order::SetProduction { city: id, item }) if *id == city.id && Some(*item) == detail.producing)
                && !orders.contains(row.selected_order.as_ref().expect("matched above"))
            {
                row.outcome = "executed";
            }
        }
        let prefix = format!("city={:?} item=", city.id);
        let ordered = orders.iter().find_map(|o| match o {
            Order::SetProduction { city: id, item } if *id == city.id => Some(*item),
            _ => None,
        });
        let current = detail.producing;
        let pass = trace
            .city_passes
            .get(&city.id.0)
            .and_then(|p| p.last())
            .copied();
        for opt in &detail.options {
            if trace
                .decisions
                .iter()
                .any(|r| r.domain == "production" && r.option == format!("{prefix}{:?}", opt.item))
            {
                continue;
            }
            let selected =
                ordered == Some(opt.item) || (ordered.is_none() && current == Some(opt.item));
            let mut row = DecisionOption::new(
                "production",
                format!("{prefix}{:?}", opt.item),
                if selected {
                    if ordered.is_some() {
                        "selected"
                    } else {
                        "executed"
                    }
                } else {
                    "gated_out"
                },
            );
            if row.outcome == "gated_out" {
                row.gate = Some(pass.map_or_else(
                    || "current production continues; no item comparison".to_owned(),
                    |p| format!("earlier planning pass: {p}"),
                ));
            }
            if selected && ordered.is_some() {
                row.selected_order = Some(Order::SetProduction {
                    city: city.id,
                    item: opt.item,
                });
            }
            trace.decisions.push(row);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Knobs;
    use crate::campaign::{CampaignRefusal, PausedCampaign};
    use crate::fixture::{ENEMY, ME, ViewBuilder, off};
    use crate::scripted::Planner;
    use legatum_core::diplomacy::TreatyKind;
    use legatum_core::{AiDifficulty, Faction, TeamId, UnitKind};
    use std::collections::BTreeMap;

    #[test]
    fn reconcile_distinguishes_refused_committed_and_uncommitted_campaign_plans() {
        let view = ViewBuilder::new(20, 14)
            .city(1, ME, off(4, 5), 4)
            .city(2, ENEMY, off(10, 5), 4)
            .unit(10, ME, UnitKind::Spearman, off(8, 5))
            .build();
        let kind = PlanKind::Campaign {
            against: TeamId(1),
            target: CityId(2),
        };
        let label = format!("{kind:?}");
        let empty_passes = BTreeMap::new();

        // 1. Gate refusal -> "refused" with typed refusal reason, NEVER "executed".
        let mut opts = vec![DecisionOption::new("plan", label.clone(), "selected")];
        let refused = PlanResolution {
            selected: Some(kind.clone()),
            active_campaign: None,
            active_operation: None,
            refusal: Some(CampaignRefusal::CannotTake),
        };
        reconcile(
            &mut opts,
            &view,
            &[],
            &[],
            &empty_passes,
            &empty_passes,
            &refused,
            None,
        );
        assert_eq!(opts[0].outcome, "refused");
        assert_eq!(opts[0].refusal, Some(CampaignRefusal::CannotTake));
        assert_eq!(opts[0].commitment.as_deref(), Some("refused"));
        assert_eq!(
            opts[0].gate.as_deref(),
            Some(CampaignRefusal::CannotTake.reason())
        );

        // 2. Committed campaign with active unit order -> "executed" + "committed_with_orders".
        let mut opts = vec![DecisionOption::new("plan", label.clone(), "selected")];
        let committed = PlanResolution {
            selected: Some(kind.clone()),
            active_campaign: Some((CityId(2), vec![UnitId(10)])),
            active_operation: None,
            refusal: None,
        };
        let attack_orders = vec![Order::MoveUnit {
            unit: UnitId(10),
            to: off(9, 5),
        }];
        reconcile(
            &mut opts,
            &view,
            &attack_orders,
            &[],
            &empty_passes,
            &empty_passes,
            &committed,
            None,
        );
        assert_eq!(opts[0].outcome, "executed");
        assert_eq!(opts[0].commitment.as_deref(), Some("committed_with_orders"));
        assert_eq!(opts[0].refusal, None);

        // 3. Committed campaign with only SkipUnit -> "committed_no_orders", NEVER "executed".
        let mut opts = vec![DecisionOption::new("plan", label.clone(), "selected")];
        let skip_orders = vec![Order::SkipUnit { unit: UnitId(10) }];
        reconcile(
            &mut opts,
            &view,
            &skip_orders,
            &[],
            &empty_passes,
            &empty_passes,
            &committed,
            None,
        );
        assert_eq!(opts[0].outcome, "committed_no_orders");
        assert_eq!(opts[0].commitment.as_deref(), Some("committed"));

        // 4. Neither committed nor declared war nor explicitly refused -> "selected_not_executed".
        let mut opts = vec![DecisionOption::new("plan", label, "selected")];
        let uncommitted = PlanResolution {
            selected: Some(kind),
            active_campaign: None,
            active_operation: None,
            refusal: None,
        };
        reconcile(
            &mut opts,
            &view,
            &[],
            &[],
            &empty_passes,
            &empty_passes,
            &uncommitted,
            None,
        );
        assert_eq!(opts[0].outcome, "selected_not_executed");
        assert_eq!(opts[0].commitment.as_deref(), Some("uncommitted"));
    }

    #[test]
    fn reconcile_checks_snipe_and_peace_emitted_orders() {
        let mut view = ViewBuilder::new(20, 14)
            .city(1, ME, off(4, 5), 4)
            .city(2, ENEMY, off(10, 5), 4)
            .unit(10, ME, UnitKind::Horseman, off(7, 5))
            .unit(20, ENEMY, UnitKind::Settler, off(8, 5))
            .build();
        view.diplomacy.legacy = true;
        let empty_passes = BTreeMap::new();

        // Snipe with no emitted orders -> selected_not_executed.
        let snipe = PlanKind::Snipe {
            against: TeamId(1),
            settler: UnitId(20),
            by: UnitId(10),
        };
        let res = PlanResolution {
            selected: Some(snipe.clone()),
            ..Default::default()
        };
        let mut opts = vec![DecisionOption::new(
            "plan",
            format!("{snipe:?}"),
            "selected",
        )];
        reconcile(
            &mut opts,
            &view,
            &[],
            &[],
            &empty_passes,
            &empty_passes,
            &res,
            None,
        );
        assert_eq!(opts[0].outcome, "selected_not_executed");

        // Snipe with raider retreating away from settler -> NOT executed.
        let mut opts = vec![DecisionOption::new(
            "plan",
            format!("{snipe:?}"),
            "selected",
        )];
        reconcile(
            &mut opts,
            &view,
            &[Order::MoveUnit {
                unit: UnitId(10),
                to: off(5, 5),
            }],
            &[],
            &empty_passes,
            &empty_passes,
            &res,
            None,
        );
        assert_eq!(opts[0].outcome, "selected_not_executed");
        assert_eq!(opts[0].commitment.as_deref(), Some("retreated"));

        // Snipe with raider move attacking/advancing onto settler -> executed.
        let mut opts = vec![DecisionOption::new(
            "plan",
            format!("{snipe:?}"),
            "selected",
        )];
        reconcile(
            &mut opts,
            &view,
            &[Order::MoveUnit {
                unit: UnitId(10),
                to: off(8, 5),
            }],
            &[],
            &empty_passes,
            &empty_passes,
            &res,
            None,
        );
        assert_eq!(opts[0].outcome, "executed");

        // Hold with economic SetProduction (Granary) and no garrison -> NOT executed.
        let hold = PlanKind::Hold { city: CityId(1) };
        let res_hold = PlanResolution {
            selected: Some(hold.clone()),
            ..Default::default()
        };
        let mut opts = vec![DecisionOption::new("plan", format!("{hold:?}"), "selected")];
        reconcile(
            &mut opts,
            &view,
            &[Order::SetProduction {
                city: CityId(1),
                item: legatum_core::types::ProductionItem::Building {
                    building: legatum_core::types::BuildingKind::Granary,
                },
            }],
            &[],
            &empty_passes,
            &empty_passes,
            &res_hold,
            None,
        );
        assert_eq!(opts[0].outcome, "selected_not_executed");

        // Hold with defensive SetProduction (Walls or military unit) -> executed.
        for item in [
            legatum_core::types::ProductionItem::Building {
                building: legatum_core::types::BuildingKind::Walls,
            },
            legatum_core::types::ProductionItem::Unit {
                unit: UnitKind::Spearman,
            },
        ] {
            let mut opts = vec![DecisionOption::new("plan", format!("{hold:?}"), "selected")];
            reconcile(
                &mut opts,
                &view,
                &[Order::SetProduction {
                    city: CityId(1),
                    item,
                }],
                &[],
                &empty_passes,
                &empty_passes,
                &res_hold,
                None,
            );
            assert_eq!(
                opts[0].outcome, "executed",
                "Hold with defensive item {item:?} should be executed"
            );
        }

        // Peace at war with no treaty offer -> selected_not_executed; with offer -> executed.
        let peace = PlanKind::Peace { with: TeamId(1) };
        let res_peace = PlanResolution {
            selected: Some(peace.clone()),
            ..Default::default()
        };
        let mut opts = vec![DecisionOption::new(
            "plan",
            format!("{peace:?}"),
            "selected",
        )];
        reconcile(
            &mut opts,
            &view,
            &[],
            &[],
            &empty_passes,
            &empty_passes,
            &res_peace,
            None,
        );
        assert_eq!(opts[0].outcome, "selected_not_executed");

        let mut opts = vec![DecisionOption::new(
            "plan",
            format!("{peace:?}"),
            "selected",
        )];
        reconcile(
            &mut opts,
            &view,
            &[Order::ProposeTreaty {
                to: TeamId(1),
                kind: TreatyKind::Peace,
                gold: 0,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: Vec::new(),
            }],
            &[],
            &empty_passes,
            &empty_passes,
            &res_peace,
            None,
        );
        assert_eq!(opts[0].outcome, "executed");
    }

    #[test]
    fn begin_campaign_returns_typed_refusal_reasons() {
        let mut view = ViewBuilder::new(20, 14)
            .city(1, ME, off(4, 5), 4)
            .city(2, ENEMY, off(10, 5), 4)
            .walled(2)
            .unit(10, ME, UnitKind::Spearman, off(8, 5))
            .build();
        view.diplomacy.legacy = true;
        view.turn = 40;
        let enemy_city = view.cities[1].clone();

        // 1. PausedUnchanged when paused snapshot has equal/better force & same HP/walls.
        let mut p = Planner::new(&view, Knobs::for_faction(Faction::India), Faction::India, 1);
        p.difficulty = AiDifficulty::Normal;
        p.campaigns.paused = Some(PausedCampaign {
            target: enemy_city.id,
            force_power: 10_000,
            city_hp: enemy_city.hp,
            walls: enemy_city.walls,
            deadline: None,
        });
        assert_eq!(
            p.begin_campaign(&enemy_city),
            Err(CampaignRefusal::PausedUnchanged)
        );
        assert_eq!(p.plan_refusal, Some(CampaignRefusal::PausedUnchanged));

        // 2. CannotTake when a lone Spearman faces a full-HP walled city.
        let mut p2 = Planner::new(&view, Knobs::for_faction(Faction::India), Faction::India, 1);
        p2.difficulty = AiDifficulty::Normal;
        assert_eq!(
            p2.begin_campaign(&enemy_city),
            Err(CampaignRefusal::CannotTake)
        );
        assert_eq!(p2.plan_refusal, Some(CampaignRefusal::CannotTake));

        // 3. Unfunded when treasury runway is below floor for a viable unwalled siege.
        let mut unfunded_view = ViewBuilder::new(20, 14)
            .gold(5)
            .city(1, ME, off(4, 5), 4)
            .city(2, ENEMY, off(9, 5), 3)
            .unit(10, ME, UnitKind::Pikeman, off(7, 5))
            .unit(11, ME, UnitKind::Pikeman, off(8, 5))
            .unit(12, ME, UnitKind::Archer, off(7, 6))
            .unit(13, ME, UnitKind::Archer, off(8, 6))
            .build();
        unfunded_view.diplomacy.legacy = true;
        unfunded_view.turn = 40;
        unfunded_view.economy.gold_per_turn.total = -50;
        let target = unfunded_view.cities[1].clone();
        let mut p3 = Planner::new(
            &unfunded_view,
            Knobs::for_faction(Faction::India),
            Faction::India,
            1,
        );
        p3.difficulty = AiDifficulty::Normal;
        assert_eq!(p3.begin_campaign(&target), Err(CampaignRefusal::Unfunded));
        assert_eq!(p3.plan_refusal, Some(CampaignRefusal::Unfunded));
    }

    #[test]
    fn order_diagnosis_labels_refused_campaign_plan_as_refused_not_executed() {
        use crate::ScriptedBrain;
        use crate::plan::Plan;
        use legatum_core::view::TeamStanding;

        // Real viable Campaign plan (4 units staging within campaign range of enemy city,
        // not yet adjacent so `adopt_started_siege` does not override the refusal):
        // when `begin_campaign` is rejected by `PausedUnchanged`, `order_diagnosis` must label
        // the selected plan as `"refused"` with `CampaignRefusal::PausedUnchanged`, never `"executed"`.
        let mut view = ViewBuilder::new(20, 14)
            .faction(Faction::India)
            .gold(200)
            .city(1, ME, off(4, 5), 4)
            .city(2, ENEMY, off(10, 5), 4)
            .unit(10, ME, UnitKind::Pikeman, off(6, 5))
            .unit(11, ME, UnitKind::Pikeman, off(7, 5))
            .unit(12, ME, UnitKind::Archer, off(6, 6))
            .unit(13, ME, UnitKind::Archer, off(7, 6))
            .build();
        view.diplomacy.legacy = true;
        view.turn = 40;
        view.economy.gold_per_turn.total = 20;
        let enemy_team = view.team_of(ENEMY);
        *view.standings = vec![
            TeamStanding {
                team: view.team,
                members: vec![ME],
                vp: 2,
                target: 10,
                victory_hold: None,
                fought: true,
            },
            TeamStanding {
                team: enemy_team,
                members: vec![ENEMY],
                vp: 2,
                target: 10,
                victory_hold: None,
                fought: true,
            },
        ];
        let enemy_city = view.cities[1].clone();

        let mut brain = ScriptedBrain::with_difficulty(Faction::India, 7, ME, AiDifficulty::Normal);
        brain.campaigns.plan.active = Some(Plan {
            kind: PlanKind::Campaign {
                against: enemy_team,
                target: enemy_city.id,
            },
            start_turn: 38,
            review_turn: 50,
            reserve: 0,
            value: 500,
            terms: vec![("active campaign".into(), 500)],
            breach: false,
            misses: 0,
        });
        brain.campaigns.paused = Some(PausedCampaign {
            target: enemy_city.id,
            force_power: 10_000,
            city_hp: enemy_city.hp,
            walls: enemy_city.walls,
            deadline: None,
        });

        let (_orders, trace) = brain.order_diagnosis(&view);
        let plan_row = trace
            .decisions
            .iter()
            .find(|d| {
                d.domain == "plan"
                    && d.option.contains("Campaign")
                    && d.outcome != "gated_out"
                    && d.outcome != "considered_rejected"
            })
            .unwrap_or_else(|| {
                panic!(
                    "expected selected/refused Campaign plan row in decisions: {:?}",
                    trace.decisions
                )
            });
        assert_ne!(
            plan_row.outcome, "executed",
            "refused Campaign plan must NEVER be mislabeled as executed: {plan_row:?}"
        );
        assert_eq!(plan_row.outcome, "refused", "{plan_row:?}");
        assert_eq!(
            plan_row.refusal,
            Some(CampaignRefusal::PausedUnchanged),
            "{plan_row:?}"
        );
        assert_eq!(plan_row.commitment.as_deref(), Some("refused"));
    }

    #[test]
    fn reconcile_ignores_unrelated_unit_and_distinguishes_retreat_from_executed() {
        let view = ViewBuilder::new(20, 14)
            .city(1, ME, off(4, 5), 4)
            .city(2, ENEMY, off(14, 5), 4)
            .unit(10, ME, UnitKind::Pikeman, off(8, 5))
            .unit(99, ME, UnitKind::Scout, off(2, 2))
            .build();
        let against = view.team_of(ENEMY);
        let kind = PlanKind::Campaign {
            against,
            target: CityId(2),
        };
        let label = format!("{kind:?}");
        let empty = BTreeMap::new();
        let op_res = PlanResolution {
            selected: Some(kind),
            active_campaign: None,
            active_operation: Some((
                OperationKind::Strike {
                    against,
                    target: CityId(2),
                    buy: false,
                },
                vec![UnitId(10)],
            )),
            refusal: None,
        };

        // 1. Unrelated Scout(99) moving while Strike roster UnitId(10) has no order:
        //    must NEVER read as "executed".
        let mut opts = vec![DecisionOption::new("plan", label.clone(), "selected")];
        reconcile(
            &mut opts,
            &view,
            &[Order::MoveUnit {
                unit: UnitId(99),
                to: off(1, 2),
            }],
            &[],
            &empty,
            &empty,
            &op_res,
            None,
        );
        assert_eq!(opts[0].outcome, "committed_no_orders");
        assert_eq!(opts[0].commitment.as_deref(), Some("committed"));

        // 2. Roster unit UnitId(10) retreating/drifting away from target CityId(2):
        //    must be labeled "committed_retreating" / "retreated", NEVER "executed".
        let mut opts = vec![DecisionOption::new("plan", label.clone(), "selected")];
        reconcile(
            &mut opts,
            &view,
            &[Order::MoveUnit {
                unit: UnitId(10),
                to: off(6, 5),
            }],
            &[],
            &empty,
            &empty,
            &op_res,
            None,
        );
        assert_eq!(opts[0].outcome, "committed_retreating");
        assert_eq!(opts[0].commitment.as_deref(), Some("retreated"));

        // 3. Roster unit UnitId(10) advancing toward target CityId(2):
        //    labeled "executed" / "committed_with_orders".
        let mut opts = vec![DecisionOption::new("plan", label, "selected")];
        reconcile(
            &mut opts,
            &view,
            &[Order::MoveUnit {
                unit: UnitId(10),
                to: off(9, 5),
            }],
            &[],
            &empty,
            &empty,
            &op_res,
            None,
        );
        assert_eq!(opts[0].outcome, "executed");
        assert_eq!(opts[0].commitment.as_deref(), Some("committed_with_orders"));
    }
}
