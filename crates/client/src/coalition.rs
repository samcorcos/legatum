//! Standing against a runaway leader (rules 97, the coalition pact): which rival the race asks you to stop, the one
//! line that says why, and the words of the button that joins against it. Pure functions over a `PlayerView` and the
//! seat's pending orders. Mirrors `app/src/rivalWin.ts` (`rivalWin`, `nearestRival`, `coalitionTarget`,
//! `coalitionLine`, `rivalLine`, `pactAgainst`, `pactLine`, `joinButtonLabel`, `allyWarLabel`, `pledgesWithWar`),
//! `app/src/warPrompt.ts` (`useCoalitionAllies`) and `app/src/empires.ts` (`PEOPLE_NAME`, `empireHeadName`,
//! `headNameIfMet`).
//!
//! The parity test `app/src/client.wasm.test.ts` checks the target, the line and the button against the TS.

use crate::diplomacy::{
    Slot, diplomacy_slot, relation_with, twin_seat, unmet_team, war_declaration,
};
use legatum_core::diplomacy::pact::PactView;
use legatum_core::diplomacy::{DiplomaticAction, RelationState, TreatyKind};
use legatum_core::position::points_text;
use legatum_core::view::PlayerView;
use legatum_core::{Faction, Order, TeamId};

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
            _ if p.unmet => UNKNOWN_EMPIRE.into(),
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

/// "The Swiss are 2 VP from winning." (TS `rivalLine`). A team that has not fought a rival can neither win nor hold.
pub fn rival_line(view: &PlayerView, r: &RivalWin) -> String {
    let unmet = unmet_team(view, r.team);
    let name = if unmet {
        "An unknown empire".to_string()
    } else {
        capitalised(&head_name(view, r.team))
    };
    let (have, are) = if unmet {
        ("has", "is")
    } else {
        ("have", "are")
    };
    let fought = view
        .standings
        .iter()
        .find(|s| s.team == r.team)
        .is_none_or(|s| s.fought);
    if !fought {
        let why = if unmet {
            "It can’t win yet: it has"
        } else {
            "They can’t win yet: they have"
        };
        format!("{name} {have} {} VP. {why} not fought a rival.", r.vp)
    } else if r.left > 0 {
        format!("{name} {are} {} VP from winning.", r.left)
    } else {
        format!("{name} {have} {} VP and {are} holding it.", r.vp)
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
                "{name} {} {} conquest points from the last {memory} turns.",
                if unmet { "has" } else { "have" },
                points_text(conquest)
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

/// "Declare War and offer an Alliance" (TS `allyWarLabel`).
pub fn ally_war_label(allies: usize) -> &'static str {
    if allies > 1 {
        "Declare War and offer Alliances"
    } else {
        "Declare War and offer an Alliance"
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
    ally_war_label(allies.len()).into()
}

/// "410 of 1,160": the pact's army points near the target against the launch line (TS `pactFigure`).
pub fn pact_figure(pact: &PactView) -> String {
    figure_of(pact.strength, pact)
}

fn figure_of(strength: i32, pact: &PactView) -> String {
    let need = (pact.target_strength as i64 * pact.launch_percent as i64 + 99) / 100;
    // Kept on one line, as the web's (no-break spaces).
    format!(
        "{}\u{a0}of\u{a0}{}",
        crate::deals::thousands(strength),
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
        " Army points only count with two members who are fighting or can declare War."
    } else {
        ""
    }
}

/// What the pact's army points say when an empire in it is unmet, or none when you know them all (TS
/// `pactUnknownArmies`, #4644). `strength` includes hidden armies, so only the members you have met are added up.
fn pact_unknown_armies(view: &PlayerView, pact: &PactView) -> Option<String> {
    if unmet_team(view, pact.target) {
        return Some("You haven't met the leader. Its army strength is unknown.".into());
    }
    let met = |t: TeamId| !unmet_team(view, t);
    if pact.members.iter().all(|t| met(*t)) {
        return None;
    }
    let known: Vec<i32> = (pact.parts.iter())
        .filter(|p| pact.members.contains(&p.team) && met(p.team))
        .map(|p| p.points)
        .collect();
    let figure = if known.is_empty() {
        "unknown".into()
    } else {
        let strength = known.iter().sum();
        format!("at least {}", figure_of(strength, pact))
    };
    Some(format!(
        "Pledged army points near {}: {figure}. You haven't met {} member.{}",
        if pact.target == view.team {
            "you"
        } else {
            "them"
        },
        if pact.members.iter().any(|t| met(*t)) {
            "every"
        } else {
            "any"
        },
        if pact.members.len() < 2 {
            pact_two_note(pact)
        } else {
            ""
        }
    ))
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
        let others: Vec<TeamId> = still.iter().copied().filter(|t| *t != view.team).collect();
        if !others.is_empty() {
            parts.push(format!("Still to declare War: {}.", list(&others)));
        }
        if !view.finished && others.len() < still.len() {
            let blocked = view.diplomacy.actions.iter().any(|a| {
                matches!(a.order, Order::DeclareWar { against, breach: false } if against == pact.target)
                    && a.blocked_reason.is_some()
            });
            parts.push(if blocked {
                "You can't declare War on them yet.".into()
            } else {
                "You declare War this turn.".into()
            });
        }
        return Some(parts.join(" "));
    }
    let armies = pact_unknown_armies(view, pact).unwrap_or_else(|| {
        format!(
            "Pledged army points near them: {}.{}",
            pact_figure(pact),
            pact_two_note(pact)
        )
    });
    Some(format!("Coalition: {}. {armies}", list(&pact.members)))
}
