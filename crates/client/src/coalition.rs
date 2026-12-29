//! Standing against a runaway leader (rules 97, the coalition pact): which rival the race asks you to stop, the one
//! line that says why, and the one move it offers (join the coalition, declare War with Alliance offers to its
//! enemies, or why you can't now), with the orders that move queues. Pure functions over a `PlayerView` and the
//! seat's pending orders. Mirrors `app/src/rivalWin.ts` (`rivalWin`, `nearestRival`, `coalitionTarget`,
//! `coalitionLine`, `rivalLine`, `pactAgainst`, `pactLine`, `joinButtonLabel`, `allyWarLabel`, `pledgesWithWar`),
//! `app/src/warPrompt.ts` (`useCoalitionAllies`, `coalitionMove`), `app/src/empires.ts` (`PEOPLE_NAME`,
//! `empireHeadName`, `headNameIfMet`) and the orders `app/src/commands.ts::declareWarAndAttack` queues for it.
//!
//! The parity test `app/src/client.wasm.test.ts` checks the target, the line and the move against the TS.

use crate::diplomacy::{
    Slot, diplomacy_slot, queue_diplomacy, relation_with, twin_seat, unmet_team, war_declaration,
};
use legatum_core::diplomacy::pact::PactView;
use legatum_core::diplomacy::{DiplomaticAction, RelationState, TreatyKind};
use legatum_core::view::PlayerView;
use legatum_core::{Faction, Order, TeamId};
use serde::Serialize;

/// A team this many VP short of its target is "close" (TS `NEAR_VP`).
pub const NEAR_VP: u32 = 2;
/// A rival this many VP ahead of the next team gets the coalition's call (TS `COALITION_LEAD`).
pub const COALITION_LEAD: i64 = 3;

/// How headlines name an empire not met yet (TS `UNKNOWN_EMPIRE`).
pub const UNKNOWN_EMPIRE: &str = "an unknown empire";

/// A people's plural name (TS `PEOPLE_NAME`).
pub fn people_name(faction: Faction) -> &'static str {
    match faction {
        Faction::Switzerland => "Swiss",
        Faction::Mongols => "Mongols",
        Faction::Sparta => "Spartans",
        Faction::Germany => "Germans",
        Faction::Aztecs => "Aztecs",
        Faction::India => "Indians",
        Faction::Byzantium => "Byzantines",
        Faction::Celts => "Celts",
        Faction::Athens => "Athenians",
        Faction::Egypt => "Egyptians",
        Faction::Rome => "Romans",
        Faction::Russia => "Russians",
        Faction::Inca => "Inca",
    }
}

/// "the Swiss and the Indians"; "the Swiss · AI 2" when another team plays them too (TS `empireHeadName`).
pub fn head_name(view: &PlayerView, team: TeamId) -> String {
    let names: Vec<String> = view
        .players
        .iter()
        .filter(|p| p.team == team)
        .map(|p| match twin_seat(view, p) {
            Some(seat) => format!("the {} · {seat}", people_name(p.faction)),
            None => format!("the {}", people_name(p.faction)),
        })
        .collect();
    if names.is_empty() {
        format!("Team {}", team.0)
    } else {
        names.join(" and ")
    }
}

/// The head name, or "an unknown empire" for a team not met (TS `headNameIfMet`).
pub fn head_name_if_met(view: &PlayerView, team: TeamId) -> String {
    if unmet_team(view, team) {
        UNKNOWN_EMPIRE.into()
    } else {
        head_name(view, team)
    }
}

/// `head_name_if_met` for a list: the teams not met go last and are counted once, "the Swiss, 2 unknown empires".
/// The viewer's own team is "you" (TS `headNamesIfMet`).
pub fn head_names_if_met(view: &PlayerView, teams: &[TeamId]) -> Vec<String> {
    let (unmet, met): (Vec<TeamId>, Vec<TeamId>) =
        teams.iter().copied().partition(|t| unmet_team(view, *t));
    let mut names: Vec<String> = met
        .iter()
        .map(|t| {
            if *t == view.team {
                "you".into()
            } else {
                head_name(view, *t)
            }
        })
        .collect();
    match unmet.len() {
        0 => {}
        1 => names.push(UNKNOWN_EMPIRE.into()),
        n => names.push(format!("{n} unknown empires")),
    }
    names
}

/// "none for now: one of you is at War with the Romans": why an Alliance with `team` would cost no upkeep this turn, or none
/// (TS `upkeepWaiver`).
pub fn upkeep_waiver(view: &PlayerView, team: TeamId) -> Option<String> {
    let (_, winner) = view
        .diplomacy
        .upkeep_waivers
        .iter()
        .find(|(partner, _)| *partner == team)?;
    Some(format!(
        "none for now: one of you is at War with {}",
        head_name_if_met(view, *winner)
    ))
}

/// "the Swiss" to start a sentence: "The Swiss". "an unknown empire": "An unknown empire".
pub fn capitalised(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

fn alive(view: &PlayerView, team: TeamId) -> bool {
    view.players.iter().any(|p| p.team == team && p.alive)
}

/// Declaring War on the rival: the legal declaration, or why it is blocked.
#[derive(Clone, Debug)]
pub enum Declare {
    Action(DiplomaticAction),
    Blocked(String),
}

/// A rival's standing against its target (TS `RivalWin`, with `lead` from `CoalitionTarget`).
#[derive(Clone, Debug)]
pub struct RivalWin {
    pub team: TeamId,
    pub vp: u32,
    pub target: u32,
    /// VP left to the target; 0 while it holds it.
    pub left: u32,
    /// Teams at War with it, you first when you are.
    pub at_war: Vec<TeamId>,
    /// None when you are already at War with it (or allied).
    pub declare: Option<Declare>,
    /// Its enemies you may offer an Alliance now.
    pub offers: Vec<TeamId>,
    /// Its lead over the next team on a 10-VP race (0 when it doesn't lead by a whole VP).
    pub lead: i64,
}

/// The standing of `team` against its target, or none for your team or one out of the game (TS `rivalWin`).
pub fn rival_win(view: &PlayerView, team: TeamId) -> Option<RivalWin> {
    let standing = view.standings.iter().find(|s| s.team == team)?;
    if team == view.team || !alive(view, team) {
        return None;
    }
    let enemies: Vec<TeamId> = view
        .diplomacy
        .relations
        .iter()
        .filter(|r| r.state == RelationState::War && (r.a == team || r.b == team))
        .map(|r| if r.a == team { r.b } else { r.a })
        .filter(|t| alive(view, *t))
        .collect();
    let at_war: Vec<TeamId> = enemies
        .iter()
        .filter(|t| **t == view.team)
        .chain(enemies.iter().filter(|t| **t != view.team))
        .copied()
        .collect();
    let state = relation_with(view, team).map(|r| r.state);
    let declare = match state {
        Some(RelationState::War) | Some(RelationState::Alliance) => None,
        _ => Some(match war_declaration(view, team) {
            Ok(a) => Declare::Action(a.clone()),
            Err(why) => Declare::Blocked(why),
        }),
    };
    // An empire whose own offer to you waits is left out: another offer would end theirs.
    let offering = crate::diplomacy::incoming_offers(view);
    let offers = enemies
        .iter()
        .filter(|t| **t != view.team && !offering.iter().any(|p| p.from == **t))
        .filter(|t| {
            view.diplomacy.actions.iter().any(|a| {
                a.blocked_reason.is_none()
                    && matches!(a.order, Order::ProposeTreaty { to, kind: TreatyKind::Alliance, .. } if to == **t)
            })
        })
        .copied()
        .collect();
    Some(RivalWin {
        team,
        vp: standing.vp,
        target: standing.target,
        left: standing.target.saturating_sub(standing.vp),
        at_war,
        declare,
        offers,
        lead: 0,
    })
}

/// The leading rival close to winning or holding its target (TS `nearestRival`, as core `pact::pact_target`).
pub fn nearest_rival(view: &PlayerView) -> Option<RivalWin> {
    let held = |s: &legatum_core::view::TeamStanding| s.victory_hold.map_or(0, |h| h.turns_held);
    let mut close: Vec<&legatum_core::view::TeamStanding> = view
        .standings
        .iter()
        .filter(|s| {
            s.team != view.team && (held(s) > 0 || s.vp as i64 >= s.target as i64 - NEAR_VP as i64)
        })
        .collect();
    close.sort_by(|a, b| {
        held(b)
            .cmp(&held(a))
            .then((a.target as i64 - a.vp as i64).cmp(&(b.target as i64 - b.vp as i64)))
            .then(a.team.cmp(&b.team))
    });
    close.into_iter().find_map(|s| rival_win(view, s.team))
}

/// The race leader and its lead in whole VP over the next living team, on a 10-VP race (TS `raceLead`). Compared
/// as exact fractions: floor(10·(a/ta − b/tb)).
fn race_lead(view: &PlayerView) -> Option<(TeamId, i64)> {
    let mut scaled: Vec<(TeamId, i64, i64)> = view
        .standings
        .iter()
        .filter(|s| alive(view, s.team) && s.target > 0)
        .map(|s| (s.team, s.vp as i64, s.target as i64))
        .collect();
    // Best first by vp/target; ties keep the standings' order (a stable sort, as the TS).
    scaled.sort_by(|a, b| (b.1 * a.2).cmp(&(a.1 * b.2)));
    if scaled.len() < 2 {
        return None;
    }
    let (team, a, ta) = scaled[0];
    let (_, b, tb) = scaled[1];
    let lead = (10 * (a * tb - b * ta)).div_euclid(ta * tb);
    (lead > 0).then_some((team, lead))
}

/// The rival the race asks you to stand against: one close to winning or holding, else the leader once it leads by
/// `COALITION_LEAD` VP. Never you, your team or an ally (TS `coalitionTarget`).
pub fn coalition_target(view: &PlayerView) -> Option<RivalWin> {
    let leader = race_lead(view);
    // Limited wars: a conqueror unites its neighbors before a mere leader does, as in the core's `pact_target`.
    let conqueror = view
        .diplomacy
        .pact
        .as_ref()
        .filter(|p| p.conquest.is_some())
        .map(|p| p.target);
    let mut rival = nearest_rival(view).or_else(|| {
        if let Some(team) = conqueror {
            return rival_win(view, team);
        }
        leader
            .filter(|(_, lead)| *lead >= COALITION_LEAD)
            .and_then(|(team, _)| rival_win(view, team))
    })?;
    if relation_with(view, rival.team).is_some_and(|r| r.state == RelationState::Alliance) {
        return None;
    }
    rival.lead = leader
        .filter(|(team, _)| *team == rival.team)
        .map_or(0, |(_, lead)| lead);
    Some(rival)
}

/// "The Swiss are 2 VP from winning." (TS `rivalLine`).
pub fn rival_line(view: &PlayerView, r: &RivalWin) -> String {
    if unmet_team(view, r.team) {
        return if r.left > 0 {
            format!("An unknown empire is {} VP from winning.", r.left)
        } else {
            format!("An unknown empire has {} VP and is holding it.", r.vp)
        };
    }
    let name = capitalised(&head_name(view, r.team));
    if r.left > 0 {
        format!("{name} are {} VP from winning.", r.left)
    } else {
        format!("{name} have {} VP and are holding it.", r.vp)
    }
}

/// "The Swiss lead the race by 3 VP." / "The Swiss are 2 VP from winning." (TS `coalitionLine`).
pub fn coalition_line(view: &PlayerView, r: &RivalWin) -> String {
    if r.left > NEAR_VP {
        let unmet = unmet_team(view, r.team);
        let name = if unmet {
            "An unknown empire".to_string()
        } else {
            capitalised(&head_name_if_met(view, r.team))
        };
        if let Some(conquest) = pact_against(view, r.team).and_then(|p| p.conquest) {
            let memory = view.diplomacy.limited.as_ref().map_or(0, |l| l.memory);
            return format!(
                "{name} {} {conquest} conquests in {memory} turns.",
                if unmet { "has" } else { "have" }
            );
        }
        return format!(
            "{name} {} the race by {} VP.",
            if unmet { "leads" } else { "lead" },
            r.lead
        );
    }
    rival_line(view, r)
}

/// The coalition against `team`, if there is one (TS `pactAgainst`).
pub fn pact_against(view: &PlayerView, team: TeamId) -> Option<&PactView> {
    view.diplomacy.pact.as_ref().filter(|p| p.target == team)
}

/// The rival's enemies that joining offers an Alliance to: those you have no order toward yet, only when you can
/// declare War on it (TS `useCoalitionAllies`).
pub fn coalition_allies(view: &PlayerView, orders: &[Order], rival: &RivalWin) -> Vec<TeamId> {
    if !matches!(rival.declare, Some(Declare::Action(_))) {
        return Vec::new();
    }
    rival
        .offers
        .iter()
        .filter(|t| {
            !orders
                .iter()
                .any(|o| diplomacy_slot(view, o) == Some(Slot::Team(**t)))
        })
        .copied()
        .collect()
}

/// Joining on the ally path pledges too: the pact against `team` is open to you and no pledge is queued
/// (TS `pledgesWithWar`).
pub fn pledges_with_war(
    view: &PlayerView,
    team: TeamId,
    allies: &[TeamId],
    orders: &[Order],
) -> bool {
    !allies.is_empty()
        && pact_against(view, team)
            .is_some_and(|p| !p.members.contains(&view.team) && p.join_blocked.is_none())
        && !orders.iter().any(|o| matches!(o, Order::Coalition { .. }))
}

/// The pact's members still to declare War on its target.
fn joining(view: &PlayerView, pact: &PactView) -> Vec<TeamId> {
    pact.members
        .iter()
        .filter(|t| {
            !view
                .diplomacy
                .relations
                .iter()
                .any(|r| r.state == RelationState::War && r.between(**t, pact.target))
        })
        .copied()
        .collect()
}

/// "Declare War and offer an Alliance", "now" for a launched member still to declare (TS `allyWarLabel`).
pub fn ally_war_label(view: &PlayerView, team: TeamId, allies: usize) -> &'static str {
    let now = pact_against(view, team)
        .is_some_and(|p| p.launched.is_some() && joining(view, p).contains(&view.team));
    match (now, allies > 1) {
        (true, true) => "Declare War now and offer Alliances",
        (true, false) => "Declare War now and offer an Alliance",
        (false, true) => "Declare War and offer Alliances",
        (false, false) => "Declare War and offer an Alliance",
    }
}

/// The declare button's words when it also adds you to the pact: it declares War, so it says so first
/// (TS `DECLARE_AND_JOIN`).
pub const DECLARE_AND_JOIN: &str = "Declare War and join";

/// The declare button's words (TS `joinButtonLabel`): a move that declares War starts "Declare War".
pub fn join_button_label(
    view: &PlayerView,
    team: TeamId,
    allies: &[TeamId],
    orders: &[Order],
) -> String {
    if allies.is_empty() {
        return format!("Declare War on {}", head_name_if_met(view, team));
    }
    if pledges_with_war(view, team, allies, orders) {
        return DECLARE_AND_JOIN.into();
    }
    ally_war_label(view, team, allies.len()).into()
}

/// A queued order of the move, with the request that cancels it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct QueuedPart {
    /// In the present tense until the turn ends (legatum-ui): "Declaring War on Sparta", "Offering an Alliance to
    /// the Celts", "Joining the coalition". The web's desktop words are past ("Alliance offered to the Celts").
    pub name: String,
    /// "starts this turn", "they answer next turn".
    pub when: String,
    /// What cancelling drops: "war", "alliance" (with `team`), or "pledge".
    pub cancel: &'static str,
    pub team: TeamId,
}

/// The one move against the rival (TS `CoalitionMove`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Move {
    Queued { lines: Vec<QueuedPart> },
    Pledge { label: String },
    Declare { label: String },
    Blocked { why: String },
}

/// The move against `rival` (TS `coalitionMove`).
pub fn coalition_move(
    view: &PlayerView,
    rival: &RivalWin,
    allies: &[TeamId],
    orders: &[Order],
) -> Option<Move> {
    let people = head_name_if_met(view, rival.team);
    let declared = orders
        .iter()
        .any(|o| matches!(o, Order::DeclareWar { against, .. } if *against == rival.team));
    let pledge = orders.iter().find_map(|o| match o {
        Order::Coalition { against, join } if *against == rival.team => Some(*join),
        _ => None,
    });
    if declared || pledge.is_some() {
        let mut lines = Vec::new();
        if declared {
            let war_turn = match &rival.declare {
                Some(Declare::Action(a)) => Some(a.effective_turn),
                _ => None,
            };
            lines.push(QueuedPart {
                name: format!("Declaring War on {people}"),
                when: match war_turn {
                    Some(t) if t != view.turn => format!("starts turn {t}"),
                    _ => "starts when you end the turn".into(),
                },
                cancel: "war",
                team: rival.team,
            });
        }
        for o in orders {
            if let Order::ProposeTreaty {
                to,
                kind: TreatyKind::Alliance,
                ..
            } = o
                && rival.offers.contains(to)
            {
                lines.push(QueuedPart {
                    name: format!("Offering an Alliance to {}", head_name_if_met(view, *to)),
                    when: "they answer next turn".into(),
                    cancel: "alliance",
                    team: *to,
                });
            }
        }
        if let Some(join) = pledge {
            lines.push(QueuedPart {
                name: if join {
                    "Joining the coalition".into()
                } else {
                    "Leaving the coalition".into()
                },
                when: "starts next turn".into(),
                cancel: "pledge",
                team: rival.team,
            });
        }
        return Some(Move::Queued { lines });
    }
    let pact = pact_against(view, rival.team);
    let member = pact.is_some_and(|p| p.members.contains(&view.team));
    if let Some(p) = pact
        && !member
        && p.join_blocked.is_none()
        && allies.is_empty()
    {
        return Some(Move::Pledge {
            label: "Join the coalition".into(),
        });
    }
    match &rival.declare {
        Some(Declare::Action(_)) => Some(Move::Declare {
            label: join_button_label(view, rival.team, allies, orders),
        }),
        Some(Declare::Blocked(why)) => Some(Move::Blocked {
            why: format!("You cannot declare War on {people} now: {why}"),
        }),
        None => None,
    }
}

/// The orders joining the coalition by War queues (TS `declareWarAndAttack` with allies, no attack): the
/// declaration, an Alliance offer to each ally you have no order toward, and the pledge when it is open to you.
pub fn join_orders(
    view: &PlayerView,
    orders: &[Order],
    rival: &RivalWin,
    allies: &[TeamId],
) -> Option<Vec<Order>> {
    let Some(Declare::Action(war)) = &rival.declare else {
        return None;
    };
    let mut out = queue_diplomacy(view, orders, war.order.clone());
    for t in allies {
        let fresh = !out
            .iter()
            .any(|o| diplomacy_slot(view, o) == Some(Slot::Team(*t)));
        let offer = view.diplomacy.actions.iter().find(|a| {
            a.blocked_reason.is_none()
                && matches!(a.order, Order::ProposeTreaty { to, kind: TreatyKind::Alliance, .. } if to == *t)
        });
        if fresh && let Some(a) = offer {
            out = queue_diplomacy(view, &out, a.order.clone());
        }
    }
    if pledges_with_war(view, rival.team, allies, &out) {
        out.push(Order::Coalition {
            against: rival.team,
            join: true,
        });
    }
    Some(out)
}

/// The pledge alone: one Coalition order a turn (TS `coalitionMove`'s `pledge`).
pub fn pledge_orders(orders: &[Order], team: TeamId) -> Vec<Order> {
    let mut out: Vec<Order> = orders
        .iter()
        .filter(|o| !matches!(o, Order::Coalition { .. }))
        .cloned()
        .collect();
    out.push(Order::Coalition {
        against: team,
        join: true,
    });
    out
}

/// "410 of 1,160": the pact's army points near the target against the launch line (TS `pactFigure`).
pub fn pact_figure(pact: &PactView) -> String {
    let need = (pact.target_strength as i64 * pact.launch_percent as i64 + 99) / 100;
    // Kept on one line, as the web's (no-break spaces).
    format!(
        "{}\u{a0}of\u{a0}{}",
        crate::deals::thousands(pact.strength),
        crate::deals::thousands(need as i32)
    )
}

/// Why a figure can be enough and still wait (TS `pactTwoNote`).
fn pact_two_note(pact: &PactView) -> &'static str {
    if pact.members.len() < 2 {
        return " Army points only count with two members.";
    }
    let able = if pact.parts.is_empty() {
        pact.members.len()
    } else {
        pact.parts.iter().filter(|p| p.counted).count()
    };
    if able < 2 {
        " Army points only count with two members who can declare War."
    } else {
        ""
    }
}

/// The coalition's facts in one line, or none before anyone joins (TS `pactLine`).
pub fn pact_line(view: &PlayerView, pact: &PactView) -> Option<String> {
    if pact.members.is_empty() {
        return None;
    }
    let list = |teams: &[TeamId]| head_names_if_met(view, teams).join(", ");
    if pact.launched.is_some() {
        let still = joining(view, pact);
        let fighting: Vec<TeamId> = pact
            .members
            .iter()
            .filter(|t| !still.contains(t))
            .copied()
            .collect();
        let mut parts = Vec::new();
        if !fighting.is_empty() {
            parts.push(format!(
                "The coalition is at War with them: {}.",
                list(&fighting)
            ));
        }
        if still.len() == 1 && still[0] == view.team {
            parts.push("You declare War next turn.".into());
        } else if !still.is_empty() {
            parts.push(format!("Declaring War next turn: {}.", list(&still)));
        }
        return Some(parts.join(" "));
    }
    Some(format!(
        "Coalition: {}. Army points near them: {}.{}",
        list(&pact.members),
        pact_figure(pact),
        pact_two_note(pact)
    ))
}
