//! One deterministic expansion for the seat preview and trusted turn resolution.
use legatum_ai::search::joint_tactics::objective;
use legatum_core::{
    Order, PlayerView,
    campaigns::{self, Campaign},
    rules::units::order_unit,
};
use serde::Serialize;

#[derive(Serialize)]
pub(crate) struct Preview {
    group: Campaign,
    orders: Vec<Order>,
    reason: &'static str,
    turns: Option<u32>,
    losses: Option<(usize, usize)>,
}

pub(crate) fn preview(v: &PlayerView, explicit: &[Order]) -> Vec<Preview> {
    if !v.rule_experiments.campaigns {
        return Vec::new();
    }
    let (groups, _) = campaigns::edited(v, explicit);
    let mut fixed = explicit.to_vec();
    groups
        .into_iter()
        .map(|group| {
            let mut p = Preview {
                group,
                orders: Vec::new(),
                reason: "",
                turns: None,
                losses: None,
            };
            p.reason = plan(v, &fixed, &mut p);
            fixed.extend_from_slice(&p.orders);
            p
        })
        .collect()
}

fn plan(v: &PlayerView, explicit: &[Order], p: &mut Preview) -> &'static str {
    let g = &mut p.group;
    g.recovering.clear();
    let stop = |g: &mut Campaign, reason: &'static str| {
        g.stopped = Some(reason.to_owned());
        reason
    };
    let Some(c) = v.cities.iter().find(|c| c.id == g.city) else {
        return stop(
            g,
            if v.rule_experiments.limited_wars {
                campaigns::DESTROYED
            } else {
                "The city is no longer on the map."
            },
        );
    };
    let defend = g.owner == v.me;
    if c.owner != g.owner {
        return stop(
            g,
            if c.owner == v.me {
                "City taken."
            } else {
                "The city changed hands."
            },
        );
    }
    let ordered = explicit.iter().rev().find_map(|o| match o {
        Order::Raze { city, razing } if *city == g.city => Some(*razing),
        _ => None,
    });
    // An enemy's raze ends no attack: taking the city is what stops the fire.
    if defend && v.rule_experiments.limited_wars && ordered.unwrap_or(c.razing) {
        return stop(g, "You are razing this city.");
    }
    if !defend && !v.at_war(v.me, c.owner) {
        return stop(g, "The war ended.");
    }
    let old = v
        .campaigns
        .iter()
        .find(|o| o.city == g.city && o.owner == g.owner && o.stopped.is_none());
    if let Some(old) = old {
        g.lost += old
            .members
            .iter()
            .filter(|id| !v.units.iter().any(|u| u.id == **id))
            .count();
    }
    g.members.retain(|id| {
        v.units
            .iter()
            .any(|u| u.id == *id && campaigns::eligible(v.me, u))
    });
    if g.members.is_empty() {
        return stop(g, "No units can continue this campaign.");
    }
    if defend && !campaigns::threat(v, g.at) {
        g.quiet += 1;
        if g.quiet >= 2 {
            return stop(g, "No enemy within three tiles for two turns.");
        }
        return "Hold for one more turn. No enemy is visible within three tiles.";
    }
    g.quiet = 0;
    let active: Vec<_> = v
        .units
        .iter()
        .filter(|u| {
            g.members.contains(&u.id)
                && u.goto.is_none()
                && u.path.is_empty()
                && u.standing_order.is_none()
                && u.automation.is_none()
                && u.attack_target.is_none()
                && !explicit.iter().any(|o| order_unit(o) == Some(u.id))
        })
        .collect();
    if active.is_empty() {
        return "All members have other orders. They resume when those orders finish.";
    }
    let distance = v
        .units
        .iter()
        .filter(|u| g.members.contains(&u.id))
        .map(|u| u.pos.distance(g.at))
        .sum::<i32>();
    let resistance = c.hp
        + v.units
            .iter()
            .filter(|u| u.pos.distance(g.at) <= 6 && u.owner == g.owner && u.military)
            .map(|u| u.hp)
            .sum::<i32>();
    if !defend {
        let changed = old.is_some_and(|o| {
            o.members.len() != g.members.len() || o.members.iter().any(|id| !g.members.contains(id))
        });
        let progress = changed
            || distance < g.distance
            || (c.visible && (!g.sighted || resistance < g.resistance));
        g.stalled = if progress { 0 } else { g.stalled + 1 };
        if g.stalled >= 3 {
            return stop(g, "No progress towards the city for three turns.");
        }
        g.distance = distance;
        if c.visible {
            g.resistance = resistance;
        }
        g.sighted = c.visible;
    }
    let ids = active.iter().map(|u| u.id).collect::<Vec<_>>();
    let Some(plan) =
        objective::plan_with_orders(v, g.city, &ids, g.lost, g.members.len(), explicit)
    else {
        if ids.len() < g.members.len() {
            return "Waiting for members with other orders before committing the remaining force.";
        }
        return stop(
            g,
            "No safe plan for this force. Review the defences and approaches.",
        );
    };
    p.turns = plan.turns;
    p.losses = plan.losses;
    p.orders = plan.orders;
    for unit in plan.rests {
        let continuous = old.is_some_and(|o| o.members.contains(&unit))
            && !explicit.iter().any(|o| {
                matches!(o,
                Order::SetCampaign {city,members} if *city == g.city && !members.contains(&unit))
            });
        if continuous
            && active
                .iter()
                .any(|u| u.id == unit && u.pos.distance(g.at) <= campaigns::RADIUS)
        {
            g.recovering.push(unit);
        }
    }
    if !c.visible {
        return "Move into sight before committing to the assault.";
    }
    if p.orders
        .iter()
        .any(|o| matches!(o,Order::MoveUnit{to,..}|Order::MoveUnitPath{to,..} if *to==c.pos))
    {
        if defend {
            "Relieve the garrison. The replacement becomes locked during occupation."
        } else {
            "Enter the city while the defenders are weak."
        }
    } else if p
        .orders
        .iter()
        .any(|o| matches!(o,Order::RangedAttack{target,..} if *target==c.pos))
    {
        "Bombard the city to weaken its defences."
    } else if defend {
        "Hold the city against nearby enemies."
    } else if p
        .orders
        .iter()
        .any(|o| matches!(o, Order::RangedAttack { .. }))
    {
        "Clear enemy units blocking the approach."
    } else {
        "Move closer to bring more units into range."
    }
}

pub(crate) fn expand(v: &PlayerView, orders: &mut Vec<Order>) {
    let mut groups = Vec::new();
    for p in preview(v, orders) {
        orders.extend(p.orders);
        groups.push(p.group);
    }
    orders.push(Order::CampaignReport { groups });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{BrainKind, OrderMap, Session};
    use legatum_core::{
        CityId, GameState, PlayerId, UnitId, player_view, resolve_turn, validate_orders,
    };
    const ME: PlayerId = PlayerId(0);

    fn recorded() -> (GameState, Vec<Vec<Order>>) {
        let mut file: serde_json::Value = serde_json::from_str(include_str!(
            "../../../tools/sim/fixtures/human-games/air-germany-surge.json"
        ))
        .unwrap();
        let state = crate::scenario::decode_state_unchecked(
            &serde_json::from_value(file["state"].take()).unwrap(),
        )
        .unwrap();
        let orders = file["turns"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .map(|t| {
                t["orders"]
                    .as_array_mut()
                    .unwrap()
                    .retain(|o| !crate::tape::removed_action(o));
                serde_json::from_value(t["orders"].take()).unwrap()
            })
            .collect();
        (state, orders)
    }

    fn take() -> Order {
        Order::SetCampaign {
            city: CityId(31),
            members: [153, 197, 200, 210, 212].map(UnitId).to_vec(),
        }
    }

    #[test]
    fn campaign_recovery_begins_on_the_second_planned_rest() {
        use legatum_core::{Faction, GameSetup, UnitKind, game::spawn_unit, new_game, visibility};
        let mut state = new_game(&GameSetup::standard(
            7,
            [Faction::India, Faction::Byzantium],
        ));
        state.setup.rule_experiments.campaigns = true;
        state.diplomacy = None;
        let city = state
            .cities
            .values()
            .find(|c| c.owner == ME)
            .unwrap()
            .clone();
        state.units.clear();
        let guard = spawn_unit(&mut state, ME, UnitKind::Spearman, city.pos);
        state.units.get_mut(&guard).unwrap().hp = 40;
        let at = city
            .pos
            .neighbors()
            .into_iter()
            .flat_map(|h| h.neighbors())
            .find(|&h| {
                h.distance(city.pos) == 2 && state.map.get(h).is_some_and(|t| t.terrain.is_land())
            })
            .unwrap();
        spawn_unit(&mut state, PlayerId(2), UnitKind::Spearman, at);
        visibility::update_explored(&mut state);
        let mut session = Session::from_state(state.clone(), |_| BrainKind::Scripted);
        let assign = Order::SetCampaign {
            city: city.id,
            members: vec![guard],
        };
        let rest = OrderMap::from([(ME, vec![Order::SkipUnit { unit: guard }])]);
        session.step(&OrderMap::from([(ME, vec![assign])]));
        assert_eq!(
            session.state.units[&guard].hp,
            resolve_turn(&state, &rest).0.units[&guard].hp
        );
        let mut manual = Session::from_state(session.state.clone(), |_| BrainKind::Scripted);
        manual.step(&rest);
        session.step(&OrderMap::new());
        assert_eq!(
            session.state.units[&guard].hp,
            manual.state.units[&guard].hp + 5
        );
        assert!(session.state.player(ME).campaigns[0].recovering.is_empty());
    }

    /// The fall of Constantinople: the capital is taken and the towns that scatter are gone.
    #[test]
    fn campaigns_say_a_city_was_taken_or_is_gone() {
        use legatum_core::{Faction, GameSetup, UnitKind, game::spawn_unit, new_game};
        let mut state = new_game(&GameSetup::standard(
            7,
            [Faction::India, Faction::Byzantium],
        ));
        state.setup.rule_experiments.campaigns = true;
        state.diplomacy = None;
        let rival = |c: &&legatum_core::state::City| !state.same_team(c.owner, ME);
        let base = state.cities.values().find(rival).unwrap();
        let (city, at) = (base.id, base.pos);
        let member = spawn_unit(&mut state, ME, UnitKind::Spearman, at.neighbors()[0]);
        legatum_core::visibility::update_explored(&mut state);
        let assign = Order::SetCampaign {
            city,
            members: vec![member],
        };
        let mut view = player_view(&state, ME);
        (view.campaigns, _) = campaigns::edited(&view, &[assign]);
        assert_eq!(view.campaigns.len(), 1);
        view.cities.iter_mut().find(|c| c.id == city).unwrap().owner = ME;
        assert_eq!(preview(&view, &[])[0].reason, "City taken.");
        view.cities.retain(|c| c.id != city);
        let gone = "The city is no longer on the map.";
        assert_eq!(preview(&view, &[])[0].reason, gone);
    }

    #[test]
    fn a_raze_ends_the_holders_campaign_but_not_the_attack() {
        let (mut s, _) = recorded();
        s.setup.rule_experiments.campaigns = true;
        s.setup.rule_experiments.limited_wars = true;
        let mut view = player_view(&s, ME);
        let reason = |v: &PlayerView, orders: &[Order]| {
            let p = preview(v, orders).remove(0);
            (p.group.stopped.is_some(), p.reason)
        };
        // The enemy burns the city we attack: taking it is what stops the fire.
        view.cities
            .iter_mut()
            .find(|c| c.id == CityId(31))
            .unwrap()
            .razing = true;
        assert!(!reason(&view, &[take()]).0);
        view.cities.retain(|c| c.id != CityId(31));
        view.campaigns = campaigns::edited(&player_view(&s, ME), &[take()]).0;
        assert_eq!(reason(&view, &[]), (true, "The city was destroyed."));

        // We burn the city we defend.
        let city = view.cities.iter_mut().find(|c| c.owner == ME).unwrap();
        (view.campaigns[0].city, view.campaigns[0].owner) = (city.id, ME);
        view.campaigns[0].at = city.pos;
        let city = view.campaigns[0].city;
        let raze = |razing| Order::Raze { city, razing };
        let burning = (true, "You are razing this city.");
        assert_eq!(reason(&view, &[raze(true)]), burning);
        assert_ne!(reason(&view, &[raze(true), raze(false)]), burning);
        let mut standing = view.clone();
        standing
            .cities
            .iter_mut()
            .find(|c| c.id == city)
            .unwrap()
            .razing = true;
        assert_eq!(reason(&standing, &[]), burning);
        assert_ne!(reason(&standing, &[raze(false)]), burning);

        // Off the beta a raze changes no campaign.
        for v in [&mut view, &mut standing] {
            v.rule_experiments.limited_wars = false;
        }
        assert_eq!(reason(&view, &[raze(true)]), reason(&view, &[]));
        assert_eq!(reason(&standing, &[]), reason(&view, &[]));
        view.cities.retain(|c| c.id != city);
        let gone = (true, "The city is no longer on the map.");
        assert_eq!(reason(&view, &[]), gone);
    }

    #[test]
    fn campaign_replay_reload_and_override() {
        let (mut s, _) = recorded();
        let disabled = serde_json::to_string(&s).unwrap();
        assert!(!disabled.contains("campaigns"));
        assert!(!validate_orders(&s, ME, &[take()]).is_empty());
        s.setup.rule_experiments.campaigns = true;
        let mut session = Session::from_state(s.clone(), |_| BrainKind::Scripted);
        let explicit = vec![take(), Order::SkipUnit { unit: UnitId(153) }];
        let plans = preview(&player_view(&s, ME), &explicit);
        assert_eq!(plans.len(), 1);
        assert!(plans[0].group.stopped.is_none(), "{}", plans[0].reason);
        assert!(
            plans[0]
                .orders
                .iter()
                .all(|o| order_unit(o) != Some(UnitId(153)))
        );
        assert!(plans[0].group.recovering.is_empty());
        session.step(&OrderMap::from([(ME, explicit.clone())]));
        let effective = &session.last_orders()[&ME];
        assert_eq!(
            &effective[explicit.len()..effective.len() - 1],
            plans[0].orders
        );
        assert_eq!(
            resolve_turn(&s, session.last_orders()).0.hash(),
            session.state.hash()
        );
        assert!(
            player_view(&session.state, PlayerId(1))
                .campaigns
                .is_empty()
        );
        let mut loaded =
            Session::from_save_json(&session.save_json(), |_| BrainKind::Scripted).unwrap();
        assert_eq!(
            loaded.state.player(ME).campaigns,
            session.state.player(ME).campaigns
        );
        let mut absent = Session::from_state(session.state.clone(), |_| BrainKind::Scripted);
        let roster = &session.state.player(ME).campaigns[0].members;
        assert!(
            absent
                .stand_in_orders(ME)
                .iter()
                .filter_map(order_unit)
                .all(|id| !roster.contains(&id))
        );
        let mut invalid = session.state.clone();
        invalid.player_mut(ME).campaigns[0].members.push(roster[0]);
        let bad = Session::from_state(invalid, |_| BrainKind::Scripted);
        assert!(Session::from_save_json(&bad.save_json(), |_| BrainKind::Scripted).is_err());
        let forged = Order::CampaignReport { groups: Vec::new() };
        assert!(!validate_orders(&s, ME, std::slice::from_ref(&forged)).is_empty());
        loaded.step(&OrderMap::from([(ME, vec![forged])]));
        session.step(&OrderMap::new());
        assert_eq!(loaded.state.hash(), session.state.hash());
        assert_eq!(loaded.last_orders(), session.last_orders());
    }

    #[test]
    #[ignore = "Recorded German war comparison. Run with --ignored --nocapture."]
    fn campaign_order_count() {
        let (mut s, turns) = recorded();
        s.setup.rule_experiments.campaigns = true;
        let mut session = Session::from_state(s, |_| BrainKind::Scripted);
        for (i, original) in turns.iter().take(12).enumerate() {
            let v = player_view(&session.state, ME);
            let mut explicit = Vec::new();
            if i == 0 {
                explicit.push(take());
                explicit.push(Order::SetCampaign {
                    city: CityId(37),
                    members: [167, 216, 221, 235].map(UnitId).to_vec(),
                });
            }
            let plans = preview(&v, &explicit);
            let delegated: Vec<_> = plans
                .iter()
                .flat_map(|p| p.orders.iter().filter_map(order_unit))
                .collect();
            explicit.extend(
                original
                    .iter()
                    .filter(|o| {
                        !matches!(
                            o,
                            Order::MoveUnit { .. }
                                | Order::MoveUnitPath { .. }
                                | Order::RangedAttack { .. }
                                | Order::SkipUnit { .. }
                        ) || !order_unit(o).is_some_and(|id| delegated.contains(&id))
                    })
                    .cloned(),
            );
            let mut orders = session.ai_orders();
            let count = explicit.len();
            orders.insert(ME, explicit);
            session.step(&orders);
            eprintln!(
                "T{} recorded={} manual={} generated={} {:?}",
                v.turn,
                original.len(),
                count,
                session.last_orders()[&ME]
                    .iter()
                    .skip(count)
                    .filter(|o| order_unit(o).is_some())
                    .count(),
                plans.iter().map(|p| p.reason).collect::<Vec<_>>()
            );
        }
    }
}
