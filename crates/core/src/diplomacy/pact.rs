//! The coalition pact (rules 97): empires pledge to fight the race leader together.
//!
//! A pact is single-purpose and scoped to one target: the team the race panel names (one close
//! to winning, or the race leader once it leads the next team by `PACT_LEAD` VP). Joining costs
//! nothing and is not an Alliance: members owe each other nothing else and pay no upkeep.
//!
//! The pact launches at the start of a turn's resolution, and every member at Peace with the
//! target declares War on it in that turn (`launch_orders`, through the ordinary declaration
//! rules), when any of these holds:
//! - the members' reach-weighted armies add up to at least `LAUNCH_PERCENT` of the target's
//!   (two members or more);
//! - the target is holding its victory target (counting down to winning);
//! - the target declared War on a member.
//!
//! After the launch a member that is not at War with the target at the end of a turn (it signed
//! a separate Peace, or a truce stopped its declaration) leaves the pact. A later joiner declares
//! at the start of the next turn. The pact dissolves when the target is no longer the race
//! panel's target (its lead is gone), when it is eliminated, or when no member is left.
use super::*;
use crate::state::City;

/// The lead, in VP on a 10-VP race, at which the race leader becomes a coalition target. The
/// same line as the race panel's "Join the coalition" strip (`app/src/rivalWin.ts`).
pub const PACT_LEAD: u32 = 3;
/// The members' reach-weighted army, as a percent of the target's, at which the pact launches.
pub const LAUNCH_PERCENT: i32 = 100;
/// A member's army counts in full when one of its cities is this close to one of the target's.
pub const FULL_REACH: i32 = 8;
/// ... and not at all from this distance on (linear in between).
pub const NO_REACH: i32 = 16;

/// A coalition pact against `target` (saved in `DiplomacyState::pact`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoalitionPact {
    pub target: TeamId,
    /// Member teams and the turn each joined (the boundary its pledge took effect).
    pub members: BTreeMap<TeamId, u32>,
    pub formed_turn: u32,
    /// The turn the pact launched, if it has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launched: Option<u32>,
}

/// Why a pact launched.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LaunchReason {
    /// The members' reach-weighted armies reached `LAUNCH_PERCENT` of the target's.
    Strength,
    /// The target is holding its victory target.
    Hold,
    /// The target declared War on a member.
    Attacked,
}

/// What changed in a pact (`Event::Coalition`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum PactChange {
    Joined,
    Left,
    Launched { reason: LaunchReason },
    Dissolved,
}

/// The public pact facts a view shows, plus whether the viewer's team may join or leave.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PactView {
    /// Last turn a coalition declaration would betray a former ally.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub betrayal_through: Option<u32>,
    pub target: TeamId,
    pub members: Vec<TeamId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launched: Option<u32>,
    /// The members' reach-weighted army (`strength`).
    pub strength: i32,
    /// The target's army.
    pub target_strength: i32,
    pub launch_percent: i32,
    /// The conquest points that made this team the target.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conquest: Option<i32>,
    /// The viewer's team has met that conqueror and has a city within reach of theirs: it may be next.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub neighbour: bool,
    /// Why the viewer's team can't join (`None` when it may, or is a member).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub join_blocked: Option<String>,
    /// One row per member: its army, how far its nearest city is from the target's, and the
    /// army points it adds to `strength` (the breakdown of the pact figure).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<PactPart>,
}

/// One member's share of the pact figure (`PactView::parts`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PactPart {
    pub team: TeamId,
    /// The member's army (`team_army`).
    pub army: i32,
    /// Tiles from its nearest city to one of the target's, only where `reach` already implies it
    /// (strictly between `FULL_REACH` and `NO_REACH`, for a counted member): an exact distance
    /// outside that band would tell the viewer where cities it has not seen are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distance: Option<i32>,
    /// The share of `army` that reaches the target (`reach_percent`; 0 when not `counted`).
    pub reach: i32,
    /// The side with no city to measure from (the member, else the target), for a counted member.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_city: Option<TeamId>,
    /// False when the member could not declare War on the target now (a truce, an Alliance):
    /// its army does not count.
    pub counted: bool,
    /// What it adds to `strength`: `army` times `reach`, or 0 when not `counted`.
    pub points: i32,
}

/// The race panel's coalition target: the team closest to winning among those within
/// `scoring::NEAR_VICTORY_VP` of their target (or holding it), else the race leader once it
/// leads the next living team by `PACT_LEAD` VP, counted on a 10-VP race. Ties have none.
pub fn pact_target(state: &GameState) -> Option<TeamId> {
    pact_target_with(state, state.diplomacy.as_ref().map(|d| &d.limited))
}

/// `pact_target` while the diplomacy record is out of the state (the turn boundary).
fn pact_target_with(
    state: &GameState,
    limited: Option<&crate::limited_wars::LimitedWars>,
) -> Option<TeamId> {
    let teams = race(state);
    if let Some(t) = nearest_to_victory(state, &teams) {
        return Some(t);
    }
    if let Some(t) = crate::limited_wars::conquest_target_in(state, limited) {
        return Some(t);
    }
    vp_leader(&teams)
}

/// The team that leads the next by [`PACT_LEAD`] VP on a 10-VP race, from each living team's VP and
/// target: the coalition's target when nobody is near victory and no conqueror has done enough.
pub fn vp_leader(teams: &[(TeamId, u32, u32)]) -> Option<TeamId> {
    // Scores in hundredths of a VP on a 10-VP race: targets are 10 per seat, so exact.
    let mut scored: Vec<(u32, TeamId)> = teams
        .iter()
        .map(|(t, vp, goal)| (1000 * vp / (*goal).max(1), *t))
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    match scored.as_slice() {
        [(lead, team), (next, _), ..] if (lead - next) / 100 >= PACT_LEAD => Some(*team),
        _ => None,
    }
}

/// Each living team's VP and its target.
fn race(state: &GameState) -> Vec<(TeamId, u32, u32)> {
    let living = state.teams().into_iter().filter(|t| state.team_alive(*t));
    living
        .map(|t| {
            (
                t,
                crate::scoring::team_vp(state, t),
                crate::scoring::team_target(state, t).max(1),
            )
        })
        .collect()
}

/// The team near victory that is the pact's target before any other.
pub(crate) fn near_victory(state: &GameState) -> Option<TeamId> {
    nearest_to_victory(state, &race(state))
}

fn nearest_to_victory(state: &GameState, teams: &[(TeamId, u32, u32)]) -> Option<TeamId> {
    // A team holding its target outranks every team that isn't (the longest hold first); then
    // the fewest VP left to win, so a two-seat team's raw VP never outranks a solo holder.
    teams
        .iter()
        .filter(|(t, vp, goal)| {
            state.vp_holds.contains_key(t)
                || vp.saturating_add(crate::scoring::NEAR_VICTORY_VP) >= *goal
        })
        .min_by_key(|(t, vp, goal)| {
            (
                std::cmp::Reverse(state.vp_holds.get(t).copied().unwrap_or(0)),
                goal.saturating_sub(*vp),
                *t,
            )
        })
        .map(|(t, _, _)| *t)
}

/// How much of `helper`'s army can reach `enemy`: 100 when one of its cities is within
/// `FULL_REACH` tiles of one of `enemy`'s, falling to 0 at `NO_REACH`.
pub fn reach_percent(state: &GameState, helper: TeamId, enemy: TeamId) -> i32 {
    reach_with(state, helper, enemy, holder(state))
}

/// `reach_percent` if `holder` named the team that holds each city (`None`: the city is gone).
pub(crate) fn reach_with(
    state: &GameState,
    helper: TeamId,
    enemy: TeamId,
    holder: impl Fn(&City) -> Option<TeamId>,
) -> i32 {
    reach_at(city_distance(state, helper, enemy, holder))
}

/// The team that holds each city now.
fn holder(state: &GameState) -> impl Fn(&City) -> Option<TeamId> {
    |c| Some(state.team_of(c.owner))
}

/// `reach_percent` when the two nearest cities are this far apart.
pub fn reach_at(distance: Option<i32>) -> i32 {
    match distance {
        Some(d) if d <= FULL_REACH => 100,
        Some(d) if d < NO_REACH => 100 * (NO_REACH - d) / (NO_REACH - FULL_REACH),
        _ => 0,
    }
}

/// Tiles from `helper`'s nearest city to one of `enemy`'s (`None` when either has none).
fn city_distance(
    state: &GameState,
    helper: TeamId,
    enemy: TeamId,
    holder: impl Fn(&City) -> Option<TeamId>,
) -> Option<i32> {
    let of = |team: TeamId| -> Vec<crate::hex::Hex> {
        let held = |c: &&City| holder(c) == Some(team);
        state.cities.values().filter(held).map(|c| c.pos).collect()
    };
    let theirs = of(enemy);
    of(helper)
        .iter()
        .flat_map(|a| theirs.iter().map(move |b| a.distance(*b)))
        .min()
}

/// A team's public army (`scoring::army_strength` over its members).
pub fn team_army(state: &GameState, team: TeamId) -> i32 {
    state
        .team_members(team)
        .into_iter()
        .filter(|p| state.player(*p).alive)
        .map(|p| crate::scoring::army_strength(state, p))
        .fold(0, i32::saturating_add)
}

/// The members' reach-weighted army against the pact's target.
pub fn strength(state: &GameState, pact: &CoalitionPact) -> i32 {
    strength_of(state, pact.target, pact.members.keys().copied())
}

fn strength_of(state: &GameState, target: TeamId, members: impl Iterator<Item = TeamId>) -> i32 {
    members
        .map(|m| team_army(state, m) * reach_percent(state, m, target) / 100)
        .fold(0, i32::saturating_add)
}

/// The first living player of `team`, who carries its pact orders.
fn lead_player(state: &GameState, team: TeamId) -> Option<PlayerId> {
    state
        .team_members(team)
        .into_iter()
        .find(|p| state.player(*p).alive)
}

/// Whether any of `team`'s players queued `wanted` this turn.
fn team_orders(
    state: &GameState,
    orders: &BTreeMap<PlayerId, &[Order]>,
    team: TeamId,
    wanted: impl Fn(PlayerId, &Order) -> bool,
) -> bool {
    state.team_members(team).iter().any(|p| {
        orders
            .get(p)
            .is_some_and(|os| os.iter().any(|o| wanted(*p, o)))
    })
}

/// The members who really stand in the pact this turn: not leaving it with a valid order, and
/// either already at War with the target or able to declare War on it now (a truce, a Peace
/// guarantee or an Alliance with the target keeps a member out of the count and the launch, and
/// so do its units inside the target's land). `sees` says whose units the reader may know of:
/// a view must not tell the others that a member's units are inside.
fn standing_members(
    state: &GameState,
    d: &DiplomacyState,
    pact: &CoalitionPact,
    orders: &BTreeMap<PlayerId, &[Order]>,
    sees: impl Fn(TeamId) -> bool,
) -> Vec<TeamId> {
    let declare = Order::DeclareWar {
        against: pact.target,
        breach: false,
    };
    pact.members
        .keys()
        .copied()
        .filter(|m| {
            !team_orders(state, orders, *m, |p, o| {
                matches!(o, Order::Coalition { against, join: false } if *against == pact.target)
                    && check_pledge(state, p, pact.target, false).is_ok()
            })
        })
        .filter(|m| {
            d.at_war(*m, pact.target)
                || lead_player(state, *m).is_some_and(|p| {
                    if sees(*m) {
                        check_order(state, p, &declare).is_ok()
                    } else {
                        check_terms(state, p, &declare).is_ok()
                    }
                })
        })
        .collect()
}

/// The members the target declares War on this turn with a valid order: the defensive trigger
/// fires in the same resolution as the target's surprise declaration.
fn attacked_now(
    state: &GameState,
    pact: &CoalitionPact,
    orders: &BTreeMap<PlayerId, &[Order]>,
) -> Vec<TeamId> {
    pact.members
        .keys()
        .copied()
        .filter(|m| {
            chosen_order_to(state, orders, pact.target, *m).is_some_and(|(p, o)| {
                matches!(o, Order::DeclareWar { .. }) && check_order(state, p, o).is_ok()
            })
        })
        .collect()
}

/// Whether `pact` launches now, and why, counting only `standing` members (`standing_members`)
/// and `attacked` (members the target declares War on this turn).
fn launch_reason(
    state: &GameState,
    d: &DiplomacyState,
    pact: &CoalitionPact,
    standing: &[TeamId],
    attacked: &[TeamId],
) -> Option<LaunchReason> {
    if pact.launched.is_some() || pact.members.is_empty() {
        return None;
    }
    let at_war_defending = pact.members.keys().any(|m| {
        d.relation(*m, pact.target)
            .is_some_and(|r| r.state == RelationState::War && defender_in(r, *m))
    });
    if at_war_defending || !attacked.is_empty() {
        Some(LaunchReason::Attacked)
    } else if standing.is_empty() {
        None
    } else if state.vp_holds.contains_key(&pact.target) {
        Some(LaunchReason::Hold)
    } else if standing.len() >= 2
        && i64::from(strength_of(state, pact.target, standing.iter().copied())) * 100
            >= i64::from(team_army(state, pact.target)) * i64::from(LAUNCH_PERCENT)
    {
        Some(LaunchReason::Strength)
    } else {
        None
    }
}

/// Whether `pact` launches now with no orders queued, and why (the view's forecast).
pub fn launch_due(
    state: &GameState,
    d: &DiplomacyState,
    pact: &CoalitionPact,
) -> Option<LaunchReason> {
    let none = BTreeMap::new();
    let standing = standing_members(state, d, pact, &none, |_| true);
    launch_reason(state, d, pact, &standing, &[])
}

/// Start of resolution: launch a pact that is due, and declare War for every member at Peace
/// with the target (a launched pact's later joiners too). Each declaration is one of the
/// member's first living player's orders, added after its own, and must pass the ordinary
/// checks (a truce or an Alliance stops it). A team that declares on the target itself, or accepts
/// its offer, keeps that order instead. Any other order to the target (declining its offer, an
/// offer of the member's own) gives way: a team has one diplomatic order per rival a turn, so
/// a junk offer from the target would otherwise keep a member out of the War. `orders` holds living players only.
/// Returns the turn's orders with the declarations in them, or None when there are none.
pub fn launch(
    state: &mut GameState,
    orders: &BTreeMap<PlayerId, &[Order]>,
    events: &mut Vec<Event>,
) -> Option<BTreeMap<PlayerId, Vec<Order>>> {
    if state.finished {
        return None;
    }
    let d = state.diplomacy.as_ref()?;
    let pact = d.pact.clone()?;
    let standing = standing_members(state, d, &pact, orders, |_| true);
    let attacked = attacked_now(state, &pact, orders);
    let reason = launch_reason(state, d, &pact, &standing, &attacked);
    if pact.launched.is_none() && reason.is_none() {
        return None;
    }
    let mut out = None;
    let mut declared = false;
    let declare = Order::DeclareWar {
        against: pact.target,
        breach: false,
    };
    for &member in &standing {
        // Already at War, or attacked this turn (the target's own declaration starts that War).
        if d.at_war(member, pact.target) || attacked.contains(&member) {
            continue;
        }
        // Declaring on the target or accepting its offer: the order that counts for the team stands.
        match chosen_order_to(state, orders, member, pact.target) {
            Some((p, o @ Order::DeclareWar { .. })) if check_order(state, p, o).is_ok() => {
                declared = true;
                continue;
            }
            Some((p, o @ Order::RespondToProposal { accept: true, .. }))
                if check_order(state, p, o).is_ok() =>
            {
                continue;
            }
            _ => {}
        }
        let Some(player) = lead_player(state, member) else {
            continue;
        };
        if check_order(state, player, &declare).is_ok() {
            let all = out.get_or_insert_with(|| {
                orders
                    .iter()
                    .map(|(p, os)| (*p, os.to_vec()))
                    .collect::<BTreeMap<_, _>>()
            });
            for p in state.team_members(member) {
                if let Some(own) = all.get_mut(&p) {
                    own.retain(|o| !ordinary_order_to(state, member, pact.target, o));
                }
            }
            all.entry(player).or_default().push(declare.clone());
        }
    }
    if let Some(reason) = reason {
        // Report a launch only when a War really follows: a declaration added or a member's own,
        // the target declaring on a member, or a member already at War with it.
        let war = out.is_some()
            || declared
            || !attacked.is_empty()
            || pact.members.keys().any(|m| d.at_war(*m, pact.target));
        if !war {
            return out;
        }
        let turn = state.turn;
        if let Some(p) = state.diplomacy.as_mut().and_then(|d| d.pact.as_mut()) {
            p.launched = Some(turn);
        }
        events.push(Event::Coalition {
            target: pact.target,
            team: None,
            change: PactChange::Launched { reason },
        });
    }
    out
}

/// Why `player`'s team can't pledge to (`join`) or leave the pact against `against`.
pub fn check_pledge(
    state: &GameState,
    player: PlayerId,
    against: TeamId,
    join: bool,
) -> Result<(), String> {
    let d = state
        .diplomacy
        .as_ref()
        .ok_or("Legacy game: permanent war")?;
    let team = state.team_of(player);
    let member = d
        .pact
        .as_ref()
        .is_some_and(|p| p.target == against && p.members.contains_key(&team));
    if !join {
        return if member {
            Ok(())
        } else {
            Err("You are not in a coalition against this empire".into())
        };
    }
    if member {
        return Err("You are already in this coalition".into());
    }
    if against == team || !state.team_alive(against) {
        return Err("No such rival".into());
    }
    if pact_target(state) != Some(against) {
        return Err(format!(
            "A coalition forms only against a conqueror, a leader {PACT_LEAD} VP ahead or near victory"
        ));
    }
    if !d.met(team, against) {
        return Err(NOT_MET.into());
    }
    if d.relation(team, against)
        .is_some_and(|r| r.state == RelationState::Alliance)
    {
        return Err(format!(
            "You are allied with {}",
            crate::diplomacy::empire_label(state, d, &[team], against)
        ));
    }
    Ok(())
}

/// The turn boundary, after every other diplomatic order: drop members of a launched pact that
/// are not at War with the target, apply this turn's pledges (leaving first), then dissolve a
/// pact whose target is no longer the race panel's target, is gone, or has no members.
pub(crate) fn resolve(
    before: &GameState,
    d: &mut DiplomacyState,
    after: &GameState,
    orders: &BTreeMap<PlayerId, &[Order]>,
    events: &mut Vec<Event>,
) {
    let effective_turn = before.turn + 1;
    drop_lapsed(d, before.turn, events);
    let mut pledges: Vec<(PlayerId, TeamId, bool)> = Vec::new();
    for (&player, os) in orders {
        for o in os.iter() {
            if let Order::Coalition { against, join } = o
                && !pledges
                    .iter()
                    .any(|(p, _, _)| before.team_of(*p) == before.team_of(player))
            {
                pledges.push((player, *against, *join));
            }
        }
    }
    // Leaving first, so a pledge against a new target replaces the old pact cleanly.
    pledges.sort_by_key(|(p, _, join)| (*join, *p));
    for (player, against, join) in pledges {
        let team = before.team_of(player);
        let result = check_pledge(before, player, against, join).and_then(|()| {
            if !after.team_alive(team) || !after.team_alive(against) {
                Err("A team was eliminated before the coalition changed".into())
            } else if join
                && d.relation(team, against)
                    .is_some_and(|r| r.state == RelationState::Alliance)
            {
                Err(format!(
                    "You are allied with {}",
                    crate::diplomacy::empire_label(after, d, &[team], against)
                ))
            } else {
                Ok(())
            }
        });
        if let Err(reason) = result {
            events.push(Event::OrderFailed { player, reason });
            continue;
        }
        if join {
            let pact = d.pact.get_or_insert_with(|| CoalitionPact {
                target: against,
                members: BTreeMap::new(),
                formed_turn: effective_turn,
                launched: None,
            });
            if pact.target != against {
                // The old pact's target is no longer the race panel's (`check_pledge`).
                events.push(Event::Coalition {
                    target: pact.target,
                    team: None,
                    change: PactChange::Dissolved,
                });
                *pact = CoalitionPact {
                    target: against,
                    members: BTreeMap::new(),
                    formed_turn: effective_turn,
                    launched: None,
                };
            }
            pact.members.insert(team, effective_turn);
        } else if let Some(pact) = d.pact.as_mut() {
            pact.members.remove(&team);
        }
        events.push(Event::Coalition {
            target: against,
            team: Some(team),
            change: if join {
                PactChange::Joined
            } else {
                PactChange::Left
            },
        });
    }
    // Treaties and scoring still to come may change the target, so obsolete pacts end in `finalize`.
}

/// After settlements and scoring: close the pact against the coming turn's
/// target, so nobody plans or launches a War against a team that is no longer it.
pub(crate) fn finalize(state: &mut GameState, events: &mut Vec<Event>) {
    let Some(mut d) = state.diplomacy.take() else {
        return;
    };
    drop_lapsed(&mut d, state.turn, events);
    // Conquest points expire by the turn that is about to be planned.
    state.turn += 1;
    dissolve_obsolete(&mut d, state, events);
    state.turn -= 1;
    state.diplomacy = Some(d);
}

/// Drop members of a launched pact, joined by `turn`, that are not at War with its target.
fn drop_lapsed(d: &mut DiplomacyState, turn: u32, events: &mut Vec<Event>) {
    let Some(pact) = d.pact.as_mut().filter(|p| p.launched.is_some()) else {
        return;
    };
    let target = pact.target;
    let gone: Vec<TeamId> = pact
        .members
        .iter()
        .filter(|(m, joined)| **joined <= turn && !d_at_war(&d.relations, **m, target))
        .map(|(m, _)| *m)
        .collect();
    for m in gone {
        pact.members.remove(&m);
        events.push(Event::Coalition {
            target,
            team: Some(m),
            change: PactChange::Left,
        });
    }
}

/// Dissolve a pact that has no living member, or whose target is gone or no longer
/// `pact_target`.
fn dissolve_obsolete(d: &mut DiplomacyState, after: &GameState, events: &mut Vec<Event>) {
    if let Some(pact) = d.pact.as_mut() {
        pact.members.retain(|m, _| after.team_alive(*m));
    }
    let dissolve = d.pact.as_ref().is_some_and(|p| {
        p.members.is_empty()
            || !after.team_alive(p.target)
            || pact_target_with(after, Some(&d.limited)) != Some(p.target)
    });
    if dissolve {
        let pact = d.pact.take().expect("checked above");
        events.push(Event::Coalition {
            target: pact.target,
            team: None,
            change: PactChange::Dissolved,
        });
    }
}

fn d_at_war(relations: &[Relation], a: TeamId, b: TeamId) -> bool {
    relations
        .iter()
        .any(|r| r.between(a, b) && r.state == RelationState::War)
}

/// The pact a view shows: the standing pact, or an empty one against the race panel's target
/// that the viewer may start. `None` when there is neither.
pub fn view(state: &GameState, d: &DiplomacyState, me: PlayerId) -> Option<PactView> {
    view_with_target(state, d, me, None)
}

pub(crate) fn view_with_target(
    state: &GameState,
    d: &DiplomacyState,
    me: PlayerId,
    cached_target: Option<Option<TeamId>>,
) -> Option<PactView> {
    let team = state.team_of(me);
    let pact = d.pact.clone().or_else(|| {
        cached_target
            .unwrap_or_else(|| pact_target(state))
            .map(|target| CoalitionPact {
                target,
                members: BTreeMap::new(),
                formed_turn: state.turn,
                launched: None,
            })
    })?;
    let join_blocked = if pact.members.contains_key(&team) {
        None
    } else {
        check_pledge(state, me, pact.target, true).err()
    };
    // Only members who could join a launch count (`standing_members`).
    let standing = standing_members(state, d, &pact, &BTreeMap::new(), |m| m == team);
    let parts = if pact.launched.is_some() {
        Vec::new()
    } else {
        pact.members
            .keys()
            .map(|&m| {
                let army = team_army(state, m);
                let counted = standing.contains(&m);
                // Only what the public figure already implies: an uncounted member shows no
                // reach, and a distance only inside the partial-reach band.
                let reach = if counted {
                    reach_percent(state, m, pact.target)
                } else {
                    0
                };
                let distance = city_distance(state, m, pact.target, holder(state));
                let has_city =
                    |t: TeamId| state.cities.values().any(|c| state.team_of(c.owner) == t);
                let no_city = if !counted || distance.is_some() {
                    None
                } else if !has_city(m) {
                    Some(m)
                } else {
                    Some(pact.target)
                };
                PactPart {
                    team: m,
                    army,
                    distance: distance.filter(|d| counted && *d > FULL_REACH && *d < NO_REACH),
                    reach,
                    no_city,
                    counted,
                    points: if counted { army * reach / 100 } else { 0 },
                }
            })
            .collect()
    };
    let conquest = crate::limited_wars::conquest_target(state) == Some(pact.target);
    // Launch precedes new pledges, so a new member can first join a war next turn.
    let earliest = if pact.members.contains_key(&team) {
        state.turn
    } else {
        state.turn + 1
    };
    Some(PactView {
        betrayal_through: d
            .recent_exits
            .iter()
            .find(|e| {
                e.leaver == team
                    && e.former == pact.target
                    && earliest < e.until
                    && !d.at_war(team, pact.target)
            })
            .map(|e| e.until - 1),
        target: pact.target,
        members: pact.members.keys().copied().collect(),
        launched: pact.launched,
        strength: strength_of(state, pact.target, standing.into_iter()),
        target_strength: team_army(state, pact.target),
        launch_percent: LAUNCH_PERCENT,
        conquest: conquest.then(|| crate::limited_wars::conquest_points(state, pact.target)),
        neighbour: conquest && crate::limited_wars::within_reach(state, team, pact.target),
        join_blocked,
        parts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Faction, Hex, Terrain, UnitKind,
        game::{blank_game, spawn_unit},
        rules::cities::found_city,
        state::{GameSetup, Map},
    };

    const LEADER: PlayerId = PlayerId(0);
    const A: PlayerId = PlayerId(1);
    const B: PlayerId = PlayerId(2);
    const MATE: PlayerId = PlayerId(3);

    /// Three empires in a row, eight tiles apart; the leader's faction goal puts it 3 VP ahead
    /// on a 10-VP race (2 of a 6-VP target).
    fn race() -> GameState {
        race_of(3)
    }

    /// `race` with `n` players: a fourth is on B's team.
    fn race_of(n: usize) -> GameState {
        let mut setup = GameSetup::all_ai(7);
        setup.rule_experiments.vp_target = Some(6);
        setup.players.truncate(n);
        if let Some(mate) = setup.players.get_mut(3) {
            mate.team = team(B);
        }
        for p in &mut setup.players {
            p.faction = Faction::Byzantium;
        }
        let mut state = blank_game(&setup, Map::new(40, 12, Terrain::Grassland));
        for (owner, x) in [(LEADER, 12), (A, 4), (B, 20), (MATE, 28)]
            .into_iter()
            .take(n)
        {
            let unit = spawn_unit(&mut state, owner, UnitKind::Settler, Hex::from_offset(x, 5));
            found_city(&mut state, unit, &mut Vec::new()).unwrap();
        }
        crate::missions::fixture::score(&mut state, LEADER, 2);
        let teams = state.teams();
        state.diplomacy.as_mut().unwrap().meet_all(&teams);
        state
    }

    fn team(p: PlayerId) -> TeamId {
        TeamId(p.0)
    }

    fn turn(state: &GameState, orders: &[(PlayerId, Order)]) -> (GameState, Vec<Event>) {
        let mut map: BTreeMap<PlayerId, Vec<Order>> = BTreeMap::new();
        for (p, o) in orders {
            map.entry(*p).or_default().push(o.clone());
        }
        crate::resolve_turn(state, &map)
    }

    fn join(p: PlayerId) -> (PlayerId, Order) {
        (
            p,
            Order::Coalition {
                against: team(LEADER),
                join: true,
            },
        )
    }

    fn army(state: &mut GameState, owner: PlayerId, x: i32, n: usize) {
        for i in 0..n {
            spawn_unit(
                state,
                owner,
                UnitKind::Spearman,
                Hex::from_offset(x, i as i32),
            );
        }
    }

    #[test]
    fn the_leader_three_vp_ahead_is_the_target_and_a_tie_has_none() {
        let mut state = race();
        assert_eq!(crate::scoring::team_vp(&state, team(LEADER)), 2);
        assert_eq!(pact_target(&state), Some(team(LEADER)));
        crate::missions::fixture::score(&mut state, A, 2);
        assert_eq!(pact_target(&state), None, "a tie is a race, not a lead");
        // Close to winning is a target whatever the others hold; a tie there goes to the first
        // team, as on the race panel.
        state.setup.rule_experiments.vp_target = Some(4);
        assert_eq!(pact_target(&state), Some(team(LEADER)));
        crate::missions::fixture::score(&mut state, B, 3);
        assert_eq!(pact_target(&state), Some(team(B)));
    }

    #[test]
    fn pledges_form_a_pact_and_the_view_shows_it() {
        let state = race();
        let v = crate::view::player_view(&state, A);
        let p = v
            .diplomacy
            .pact
            .clone()
            .expect("an open pact against the leader");
        assert_eq!(
            (p.target, p.members.len(), p.join_blocked),
            (team(LEADER), 0, None)
        );
        let mine = crate::view::player_view(&state, LEADER)
            .diplomacy
            .pact
            .clone()
            .unwrap();
        assert!(
            mine.join_blocked.is_some(),
            "the target can't join against itself"
        );
        assert!(!crate::validate_orders(&state, LEADER, &[join(LEADER).1]).is_empty());
        let (next, events) = turn(&state, &[join(A)]);
        let pact = next.diplomacy.as_ref().unwrap().pact.clone().unwrap();
        assert_eq!(
            pact.members.keys().copied().collect::<Vec<_>>(),
            vec![team(A)]
        );
        assert!(events.iter().any(|e| matches!(
            e,
            Event::Coalition { team: Some(t), change: PactChange::Joined, .. } if *t == team(A)
        )));
        // The pact figure has a breakdown: one row per member, adding up to it.
        let shown = crate::view::player_view(&next, A)
            .diplomacy
            .pact
            .clone()
            .unwrap();
        assert_eq!(shown.parts.len(), 1);
        assert_eq!(shown.parts[0].team, team(A));
        // 8 tiles: full reach, so no exact distance (it would add nothing the figure shows).
        assert!(shown.parts[0].counted && shown.parts[0].reach == 100);
        assert_eq!(
            (shown.parts[0].distance, shown.parts[0].no_city),
            (None, None)
        );
        assert_eq!(
            shown.parts.iter().map(|p| p.points).sum::<i32>(),
            shown.strength
        );
        // One member never launches on strength alone, and nobody is at war.
        let (next, _) = turn(&next, &[]);
        assert!(
            !next
                .diplomacy
                .as_ref()
                .unwrap()
                .at_war(team(A), team(LEADER))
        );
        // Leaving the last seat dissolves it.
        let leave = Order::Coalition {
            against: team(LEADER),
            join: false,
        };
        let (next, events) = turn(&next, &[(A, leave)]);
        assert!(next.diplomacy.as_ref().unwrap().pact.is_none());
        assert!(events.iter().any(|e| matches!(
            e,
            Event::Coalition {
                change: PactChange::Dissolved,
                ..
            }
        )));
    }

    #[test]
    fn coalition_warns_before_and_after_pledging_and_marks_only_the_leaver() {
        let mut state = race();
        let until = state.turn + 10;
        state
            .diplomacy
            .as_mut()
            .unwrap()
            .recent_exits
            .push(super::super::AllianceExit {
                leaver: team(A),
                former: team(LEADER),
                until,
            });
        let warning = |s: &GameState, p| {
            crate::view::player_view(s, p)
                .diplomacy
                .pact
                .as_ref()
                .unwrap()
                .betrayal_through
        };
        assert_eq!(warning(&state, A), Some(until - 1));
        assert_eq!(warning(&state, B), None);
        let (mut next, _) = turn(&state, &[join(A), join(B)]);
        assert_eq!(warning(&next, A), Some(until - 1));
        state.turn = until - 1;
        assert_eq!(warning(&state, A), None);
        next.turn = until - 1;
        assert_eq!(warning(&next, A), Some(until - 1));
        army(&mut next, LEADER, 13, 4);
        army(&mut next, A, 4, 2);
        army(&mut next, B, 21, 3);
        let (after, _) = turn(&next, &[]);
        let d = after.diplomacy.as_ref().unwrap();
        assert!(d.at_war(team(A), team(LEADER)));
        assert_eq!(d.betrayals.len(), 1);
        assert_eq!(
            (d.betrayals[0].by, d.betrayals[0].against),
            (team(A), team(LEADER))
        );
    }

    #[test]
    fn members_strong_enough_together_declare_war_in_the_same_turn() {
        let state = race();
        let (mut next, _) = turn(&state, &[join(A), join(B)]);
        // Armies as they stand when the next turn resolves (a turn can disband or move units).
        army(&mut next, LEADER, 13, 4);
        army(&mut next, A, 4, 2);
        army(&mut next, B, 20, 1);
        let d = next.diplomacy.as_ref().unwrap();
        let pact = d.pact.as_ref().unwrap();
        assert_eq!(pact.members.len(), 2);
        assert!(strength(&next, pact) < team_army(&next, team(LEADER)));
        assert!(
            launch_due(&next, d, pact).is_none(),
            "short of the leader's army"
        );
        let mut stronger = next.clone();
        army(&mut stronger, B, 21, 3);
        let d = stronger.diplomacy.as_ref().unwrap();
        assert_eq!(
            launch_due(&stronger, d, d.pact.as_ref().unwrap()),
            Some(LaunchReason::Strength)
        );
        let (after, events) = turn(&stronger, &[]);
        let d = after.diplomacy.as_ref().unwrap();
        assert!(d.at_war(team(A), team(LEADER)) && d.at_war(team(B), team(LEADER)));
        assert!(d.pact.as_ref().unwrap().launched.is_some());
        assert!(events.iter().any(|e| matches!(
            e,
            Event::Coalition {
                change: PactChange::Launched {
                    reason: LaunchReason::Strength
                },
                ..
            }
        )));
        // The war goes on, and the pact holds while the lead does.
        let (later, _) = turn(&after, &[]);
        assert_eq!(
            later
                .diplomacy
                .as_ref()
                .unwrap()
                .pact
                .as_ref()
                .unwrap()
                .members
                .len(),
            2
        );
    }

    #[test]
    fn a_far_army_does_not_count_and_a_hold_launches_anyway() {
        let mut state = race();
        army(&mut state, LEADER, 12, 1);
        army(&mut state, A, 4, 3);
        assert_eq!(reach_percent(&state, team(A), team(LEADER)), 100);
        assert_eq!(
            reach_percent(&state, team(A), team(B)),
            0,
            "16 tiles away: none"
        );
        assert_eq!(reach_percent(&state, team(B), team(LEADER)), 100);
        let (next, _) = turn(&state, &[join(A)]);
        let mut holding = next.clone();
        holding.vp_holds.insert(team(LEADER), 1);
        let d = holding.diplomacy.as_ref().unwrap();
        assert_eq!(
            launch_due(&holding, d, d.pact.as_ref().unwrap()),
            Some(LaunchReason::Hold)
        );
    }

    #[test]
    fn the_breakdown_shows_a_distance_only_where_the_reach_already_implies_it() {
        let (state, _) = turn(&race(), &[join(A)]);
        let parts = |s: &GameState| {
            crate::view::player_view(s, A)
                .diplomacy
                .pact
                .clone()
                .unwrap()
                .parts
        };
        let moved = |x: i32| {
            let mut s = state.clone();
            for c in s.cities.values_mut().filter(|c| c.owner == LEADER) {
                c.pos = Hex::from_offset(x, 5);
            }
            s
        };
        // Moving the target's city within the full-reach band, or within the no-reach band,
        // changes nothing the viewer sees.
        assert_eq!(parts(&moved(10)), parts(&state));
        assert_eq!(parts(&moved(24)), parts(&moved(30)));
        assert_eq!(
            (parts(&moved(24))[0].reach, parts(&moved(24))[0].distance),
            (0, None)
        );
        // Between the bands the reach percent already gives the distance away.
        let mid = parts(&moved(14));
        assert_eq!((mid[0].reach, mid[0].distance), (75, Some(10)));
        // With no city on one side, the row says which side.
        let mut empty = state.clone();
        empty.cities.retain(|_, c| c.owner != LEADER);
        assert_eq!(parts(&empty)[0].no_city, Some(team(LEADER)));
    }

    #[test]
    fn the_pact_dissolves_when_the_lead_is_gone_and_old_saves_are_unchanged() {
        let state = race();
        let (mut next, _) = turn(&state, &[join(A)]);
        crate::missions::fixture::score(&mut next, B, 2);
        let (after, events) = turn(&next, &[]);
        assert!(after.diplomacy.as_ref().unwrap().pact.is_none());
        assert!(events.iter().any(|e| matches!(
            e,
            Event::Coalition {
                change: PactChange::Dissolved,
                ..
            }
        )));
        let json = serde_json::to_string(after.diplomacy.as_ref().unwrap()).unwrap();
        assert!(
            !json.contains("\"pact\""),
            "no pact, no field: older saves hash the same"
        );
    }

    fn relation_mut(
        state: &mut GameState,
        a: TeamId,
        b: TeamId,
    ) -> &mut crate::diplomacy::Relation {
        state
            .diplomacy
            .as_mut()
            .unwrap()
            .relations
            .iter_mut()
            .find(|r| r.between(a, b))
            .unwrap()
    }

    /// Two members below the strength line: the leader's surprise War on one of them brings
    /// the other in during the same resolution, not a turn later.
    #[test]
    fn a_surprise_war_on_a_member_launches_the_pact_in_the_same_turn() {
        let state = race();
        let (mut next, _) = turn(&state, &[join(A), join(B)]);
        army(&mut next, LEADER, 13, 4);
        army(&mut next, A, 4, 1);
        let d = next.diplomacy.as_ref().unwrap();
        assert!(launch_due(&next, d, d.pact.as_ref().unwrap()).is_none());
        let war = Order::DeclareWar {
            against: team(A),
            breach: false,
        };
        assert!(crate::validate_orders(&next, LEADER, std::slice::from_ref(&war)).is_empty());
        let (after, events) = turn(&next, &[(LEADER, war)]);
        let d = after.diplomacy.as_ref().unwrap();
        assert!(d.at_war(team(A), team(LEADER)));
        assert!(
            d.at_war(team(B), team(LEADER)),
            "the other member joins in the same resolution"
        );
        assert!(events.iter().any(|e| matches!(
            e,
            Event::Coalition {
                change: PactChange::Launched {
                    reason: LaunchReason::Attacked
                },
                ..
            }
        )));
    }

    /// The target can't keep a member out of the War by sending it an offer to decline (#4088).
    #[test]
    fn declining_the_targets_offer_does_not_block_the_declaration() {
        let (mut next, _) = turn(&race(), &[join(A)]);
        let treaty = |to| Order::ProposeTreaty {
            to: team(to),
            kind: TreatyKind::OpenBorders,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        };
        next.setup.deals = true;
        let (offered, _) = turn(&next, &[(LEADER, treaty(A))]);
        let d = offered.diplomacy.as_ref().unwrap();
        let proposal = d.proposals[0].id;
        let mut held = offered.clone();
        held.vp_holds.insert(team(LEADER), 1);
        let reply = |accept| Order::RespondToProposal {
            proposal,
            accept,
            explanation: None,
        };
        let at_war = |s: &GameState| s.diplomacy.as_ref().unwrap().at_war(team(A), team(LEADER));
        for own in [reply(false), treaty(LEADER)] {
            let (after, events) = turn(&held, &[(A, own.clone())]);
            assert!(at_war(&after), "{own:?}");
            let pact = after.diplomacy.as_ref().unwrap().pact.as_ref().unwrap();
            assert!(pact.launched.is_some() && pact.members.contains_key(&team(A)));
            assert!(
                !events.iter().any(|e| matches!(
                    e,
                    Event::OrderFailed { .. } | Event::OrderSuperseded { .. }
                ))
            );
        }
        // Agreeing to the offer is the member's own choice, and stands.
        assert!(!at_war(&turn(&held, &[(A, reply(true))]).0));
    }

    /// Two humans on a team have one order per rival between them, the first player's. Whichever
    /// of them declares, the other's refusal can't keep the team out of the War, and the launch
    /// is reported once.
    #[test]
    fn a_teammates_refusal_does_not_block_the_declaration() {
        let (mut next, _) = turn(&race_of(4), &[join(B)]);
        next.setup.deals = true;
        let offer = Order::ProposeTreaty {
            to: team(B),
            kind: TreatyKind::OpenBorders,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        };
        let (mut held, _) = turn(&next, &[(LEADER, offer)]);
        let proposal = held.diplomacy.as_ref().unwrap().proposals[0].id;
        held.vp_holds.insert(team(LEADER), 1);
        let reply = |accept| Order::RespondToProposal {
            proposal,
            accept,
            explanation: None,
        };
        let declare = Order::DeclareWar {
            against: team(LEADER),
            breach: false,
        };
        let play = |held: &GameState, orders: &[(PlayerId, Order)]| {
            let (after, events) = turn(held, orders);
            let d = after.diplomacy.as_ref().unwrap();
            let launches = (events.iter())
                .filter(|e| {
                    matches!(
                        e,
                        Event::Coalition {
                            change: PactChange::Launched { .. },
                            ..
                        }
                    )
                })
                .count();
            let launched = d.pact.as_ref().is_some_and(|p| p.launched.is_some());
            (d.at_war(team(B), team(LEADER)), launches, launched)
        };
        for orders in [
            vec![(B, reply(false)), (MATE, declare.clone())],
            vec![(B, declare.clone()), (MATE, reply(false))],
            vec![(B, reply(false)), (MATE, reply(true))],
            vec![(B, declare.clone())],
        ] {
            assert_eq!(play(&held, &orders), (true, 1, true), "{orders:?}");
        }
        // The first player's acceptance is the team's answer.
        assert!(!play(&held, &[(B, reply(true)), (MATE, reply(false))]).0);

        // An eliminated teammate's orders count for nothing, nor do an unknown player's.
        held.players[B.0 as usize].alive = false;
        for ghost in [B, PlayerId(99)] {
            let orders = [(ghost, declare.clone()), (MATE, reply(false))];
            assert_eq!(play(&held, &orders), (true, 1, true), "{ghost:?}");
        }
    }

    /// A valid Leave counts before the launch: the leaver gets no declaration, and the one
    /// member left is short of the two a strength launch needs.
    #[test]
    fn leaving_before_a_launch_is_honoured_first() {
        let state = race();
        let (mut next, _) = turn(&state, &[join(A), join(B)]);
        army(&mut next, LEADER, 13, 1);
        army(&mut next, A, 4, 3);
        army(&mut next, B, 20, 3);
        let d = next.diplomacy.as_ref().unwrap();
        assert_eq!(
            launch_due(&next, d, d.pact.as_ref().unwrap()),
            Some(LaunchReason::Strength)
        );
        let leave = Order::Coalition {
            against: team(LEADER),
            join: false,
        };
        let (after, events) = turn(&next, &[(B, leave)]);
        let d = after.diplomacy.as_ref().unwrap();
        assert!(
            !d.at_war(team(B), team(LEADER)),
            "the leaver declares nothing"
        );
        assert!(
            !d.at_war(team(A), team(LEADER)),
            "one member is short of two"
        );
        assert!(!events.iter().any(|e| matches!(
            e,
            Event::Coalition {
                change: PactChange::Launched { .. },
                ..
            }
        )));
        assert_eq!(
            d.pact
                .as_ref()
                .unwrap()
                .members
                .keys()
                .copied()
                .collect::<Vec<_>>(),
            vec![team(A)]
        );
    }

    /// A member that cannot declare War (a Peace guarantee, or an Alliance signed with the
    /// target after pledging) does not count, and a launch with no War is not reported.
    #[test]
    fn a_member_that_cannot_declare_neither_counts_nor_reports_a_launch() {
        let state = race();
        let (mut next, _) = turn(&state, &[join(A)]);
        let until = next.turn + 5;
        relation_mut(&mut next, team(A), team(LEADER)).guarantee_until = until;
        next.vp_holds.insert(team(LEADER), 1);
        let d = next.diplomacy.as_ref().unwrap();
        assert_eq!(launch_due(&next, d, d.pact.as_ref().unwrap()), None);
        let (after, events) = turn(&next, &[]);
        let d = after.diplomacy.as_ref().unwrap();
        assert!(!d.at_war(team(A), team(LEADER)), "the guarantee holds");
        assert!(d.pact.as_ref().is_none_or(|p| p.launched.is_none()));
        assert!(!events.iter().any(|e| matches!(
            e,
            Event::Coalition {
                change: PactChange::Launched { .. },
                ..
            }
        )));
        // An Alliance with the target keeps a member out of the strength count.
        let (mut two, _) = turn(&state, &[join(A), join(B)]);
        army(&mut two, LEADER, 13, 1);
        army(&mut two, A, 4, 3);
        army(&mut two, B, 20, 3);
        relation_mut(&mut two, team(B), team(LEADER)).state = RelationState::Alliance;
        let d = two.diplomacy.as_ref().unwrap();
        assert_eq!(launch_due(&two, d, d.pact.as_ref().unwrap()), None);
    }

    /// A team holding its target outranks one with more raw VP that is merely close.
    #[test]
    fn a_holder_is_the_target_before_a_team_with_more_raw_vp() {
        let mut state = race();
        state.setup.rule_experiments.vp_target = Some(4);
        crate::missions::fixture::score(&mut state, B, 3);
        assert_eq!(pact_target(&state), Some(team(B)), "closest to winning");
        state.vp_holds.insert(team(LEADER), 1);
        assert_eq!(pact_target(&state), Some(team(LEADER)), "a live hold first");
    }

    /// A member with units inside the target's land can't declare, so the launch goes on without
    /// it: it adds no strength and no War, other members' views don't change, and it can pledge
    /// again once it is clear.
    #[test]
    fn a_member_with_units_inside_is_left_out_of_the_launch() {
        let state = race();
        let (mut next, _) = turn(&state, &[join(A), join(B)]);
        army(&mut next, LEADER, 25, 1);
        army(&mut next, A, 4, 3);
        army(&mut next, B, 20, 3);
        let seen_by_a = |s: &GameState| {
            crate::view::player_view(s, A)
                .diplomacy
                .pact
                .clone()
                .unwrap()
        };
        let clear = next.clone();
        // B still has passage so the unit can stay inside across both launches.
        next.diplomacy
            .as_mut()
            .unwrap()
            .open_borders
            .insert(super::super::pair(team(B), team(LEADER)));
        // One of B's units stands in the leader's first ring.
        let id = *next.units.iter().find(|(_, u)| u.owner == B).unwrap().0;
        next.units.get_mut(&id).unwrap().pos = Hex::from_offset(13, 5);
        assert_eq!(
            next.map.get(Hex::from_offset(13, 5)).unwrap().owner,
            Some(LEADER)
        );
        assert_eq!(
            seen_by_a(&next).parts,
            seen_by_a(&clear).parts,
            "the others aren't told"
        );
        let mine = crate::view::player_view(&next, B)
            .diplomacy
            .pact
            .clone()
            .unwrap();
        assert!(
            mine.parts.iter().any(|p| p.team == team(B) && !p.counted),
            "B sees why it doesn't count"
        );
        let d = next.diplomacy.as_ref().unwrap();
        assert!(
            launch_due(&next, d, d.pact.as_ref().unwrap()).is_none(),
            "A alone can't launch on strength"
        );
        // A victory hold launches it without B, which so betrays nobody, though it left an Alliance
        // with the leader this turn (#4172).
        next.vp_holds.insert(team(LEADER), 1);
        let until = next.turn + super::super::FORMER_ALLY_TURNS;
        let exits = &mut next.diplomacy.as_mut().unwrap().recent_exits;
        exits.push(super::super::AllianceExit {
            leaver: team(B),
            former: team(LEADER),
            until,
        });
        let (after, _) = turn(&next, &[]);
        let d = after.diplomacy.as_ref().unwrap();
        assert!(d.at_war(team(A), team(LEADER)) && !d.at_war(team(B), team(LEADER)));
        assert!(d.betrayals.is_empty());
        // Joining after the launch, B declares nothing while units are inside, and drops out.
        let member = |s: &GameState| {
            let pact = s.diplomacy.as_ref().unwrap().pact.as_ref();
            pact.is_some_and(|p| p.members.contains_key(&team(B)))
        };
        let (joined, _) = turn(&after, &[join(B)]);
        assert!(!member(&after) && member(&joined));
        let (late, _) = turn(&joined, &[]);
        let d = late.diplomacy.as_ref().unwrap();
        assert!(!d.at_war(team(B), team(LEADER)) && !member(&late));
        // Clear of the land, B goes to War like anyone, and that betrays the leader it left.
        let mut out = after.clone();
        out.units.get_mut(&id).unwrap().pos = Hex::from_offset(20, 9);
        let (out, _) = turn(&out, &[join(B)]);
        let (out, _) = turn(&out, &[]);
        let d = out.diplomacy.as_ref().unwrap();
        assert!(d.at_war(team(B), team(LEADER)));
        let by: Vec<_> = d.betrayals.iter().map(|b| (b.by, b.against)).collect();
        assert_eq!(by, [(team(B), team(LEADER))]);
    }

    /// Joining after the launch on turn 34, with a betrayal window through turn 35, starts War as
    /// turn 35 resolves, with no orders: "this turn", never the next.
    #[test]
    fn a_late_joiner_declares_on_the_turn_after_it_joins_and_can_betray_on_the_windows_last() {
        let mut state = race();
        state.turn = 33;
        let (mut state, _) = turn(&state, &[join(B)]);
        state.vp_holds.insert(team(LEADER), 1);
        // B launches the pact on the hold; A joins that same turn.
        let exits = &mut state.diplomacy.as_mut().unwrap().recent_exits;
        exits.push(super::super::AllianceExit {
            leaver: team(A),
            former: team(LEADER),
            until: 36,
        });
        assert_eq!(state.turn, 34);
        let (joined, _) = turn(&state, &[join(A)]);
        let d = joined.diplomacy.as_ref().unwrap();
        assert!(joined.turn == 35 && d.at_war(team(B), team(LEADER)));
        assert!(!d.at_war(team(A), team(LEADER)) && d.betrayals.is_empty());
        let pact = crate::view::player_view(&joined, A)
            .diplomacy
            .pact
            .clone()
            .unwrap();
        assert!(pact.launched.is_some() && pact.members.contains(&team(A)));
        assert_eq!(pact.betrayal_through, Some(35));
        let (after, _) = turn(&joined, &[]);
        let d = after.diplomacy.as_ref().unwrap();
        assert!(d.at_war(team(A), team(LEADER)));
        let by: Vec<_> = d.betrayals.iter().map(|b| (b.by, b.against)).collect();
        assert_eq!(by, [(team(A), team(LEADER))]);
        assert_eq!(d.betrayals[0].until, 55);
    }

    /// The forecast can't say which pledged members will be held back by their own units, as
    /// that would give them away: the same public coalition can launch with or without B.
    #[test]
    fn the_same_public_coalition_launches_with_or_without_a_hidden_blocker() {
        let state = race();
        let (mut clear, _) = turn(&state, &[join(A), join(B)]);
        army(&mut clear, A, 4, 3);
        army(&mut clear, B, 20, 3);
        let mut held = clear.clone();
        let id = *held.units.iter().find(|(_, u)| u.owner == B).unwrap().0;
        held.units.get_mut(&id).unwrap().pos = Hex::from_offset(13, 5);
        for seat in [LEADER, A] {
            let pact = |s: &GameState| crate::view::player_view(s, seat).diplomacy.pact.clone();
            assert!(pact(&clear).is_some());
            assert_eq!(pact(&clear), pact(&held), "{seat:?} isn't told");
        }
        let attack = Order::DeclareWar {
            against: team(A),
            breach: false,
        };
        for (state, joins) in [(clear, true), (held, false)] {
            let (after, _) = turn(&state, &[(LEADER, attack.clone())]);
            let d = after.diplomacy.as_ref().unwrap();
            assert!(d.at_war(team(A), team(LEADER)));
            assert_eq!(d.at_war(team(B), team(LEADER)), joins);
        }
    }
}
