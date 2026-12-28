//! The Score ledger: each empire's ways to score, one line each (its Ages, a world wonder held or under way, the
//! rival capitals it holds and its faction goal), with what each is worth. Public facts only: an empire not met
//! has no page. Mirrors `app/src/raceView.ts::ledgerLines` over the parts of `app/src/vpModel.ts::buildVpModel` it
//! reads, and `app/src/mobile/pages/race/raceRows.ts` (`ledgerEmpires`, `ledgerRows`). The goals' names are
//! `app/src/data.ts::FACTION_GOAL`'s.
//!
//! The parity test `app/src/client.wasm.test.ts` checks every line of every page against the TS.

use crate::diplomacy::{empire_name, race, unmet_team, verb_for};
use crate::report::{UNKNOWN_EMPIRE, cap, with_the};
use legatum_core::goals::GoalKind;
use legatum_core::view::{PlayerPublic, PlayerView};
use legatum_core::{Faction, PlayerId, VpSource};
use serde::Serialize;

/// When a hold wins, in words (TS `holdWhen`): "in 7 turns", "in 1 turn", "this turn".
pub fn hold_when(left: u32) -> String {
    match left {
        0 => "this turn".into(),
        1 => "in 1 turn".into(),
        n => format!("in {n} turns"),
    }
}

/// A faction goal's name (TS `FACTION_GOAL[f].name`).
pub fn goal_name(faction: Faction) -> &'static str {
    match faction {
        Faction::Egypt => "The Royal Tomb",
        Faction::Aztecs => "The New Fire",
        Faction::Switzerland => "The Reserve",
        Faction::India => "The Imperial Diwan",
        Faction::Byzantium => "The Walls of Constantinople",
        Faction::Germany => "Ruhr Foundries",
        Faction::Celts => "Raise the Warbands",
        Faction::Mongols => "The Yam Network",
        Faction::Sparta => "Honour the Veterans",
        Faction::Athens => "Share the Learning",
        Faction::Rome => "Colonia Victrix",
        Faction::Russia => "Scorched Earth",
        Faction::Inca => "The Imperial Granaries",
    }
}

/// How a held goal is lost (TS `lostHow`).
fn lost_how(faction: Faction) -> String {
    if faction == Faction::Switzerland {
        format!(
            "lost below {} Gold",
            crate::deals::thousands(legatum_core::goals::spec(faction).target)
        )
    } else {
        "can be lost".into()
    }
}

/// How every score screen names an empire not met (TS `UNMET_NAME`).
pub const UNMET_NAME: &str = "Unknown empire";

/// One way an empire scores (TS `LedgerLine`, less its icon).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LedgerLine {
    /// "age", "work", "capital" or "goal".
    pub kind: &'static str,
    pub label: String,
    pub value: String,
    pub vp: u32,
    /// Your own goal under way: the meter only you can see.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<Progress>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Progress {
    pub value: i32,
    pub target: i32,
    pub label: String,
}

/// One empire's page of the ledger.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LedgerPage {
    pub player: PlayerId,
    /// "You", or the empire's name.
    pub name: String,
    pub faction: Faction,
    pub you: bool,
    /// Its team's VP and target.
    pub vp: u32,
    pub target: u32,
    /// "You win in 3 turns" while its team holds the target.
    pub hold: Option<String>,
    /// Its Gold, public; none for an empire that uses no Gold.
    pub gold: Option<i32>,
    pub lines: Vec<LedgerLine>,
}

/// The ledger: yours first, then the race in rank order, empires not met left out; and how many are not met.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Ledger {
    /// "Score ledger", or "VP ledger" in a score game.
    pub title: &'static str,
    pub pages: Vec<LedgerPage>,
    pub unmet: u32,
}

/// A source of VP as the ledger reads it: who scores it, whether it can be lost, and the public facts per empire.
struct Source {
    id: String,
    name: String,
    vp: u32,
    live: bool,
    owners: Vec<PlayerId>,
    /// Faction goals: the empire it belongs to.
    only: Option<PlayerId>,
    faction: Option<Faction>,
    /// Works: the label per empire ("" when nothing public).
    facts: Vec<(PlayerId, String)>,
}

fn has_source(p: &PlayerPublic, f: impl Fn(&VpSource) -> bool) -> bool {
    p.vp_sources.iter().any(|(s, _)| f(s))
}

/// The world wonders: the one every holder scores with, and any further ones a holder took (TS `buildVpModel`).
fn works(view: &PlayerView, alive: &[&PlayerPublic]) -> Vec<Source> {
    let mine_team: Vec<PlayerId> = view
        .players
        .iter()
        .filter(|p| p.team == view.team)
        .map(|p| p.id)
        .collect();
    let works_of = |p: &PlayerPublic| -> Vec<PlayerId> {
        let mut w: Vec<PlayerId> = p
            .vp_sources
            .iter()
            .filter_map(|(s, _)| match s {
                VpSource::GreatWork { of } => Some(*of),
                _ => None,
            })
            .collect();
        w.sort();
        w
    };
    let owners: Vec<PlayerId> = alive
        .iter()
        .filter(|p| has_source(p, |s| matches!(s, VpSource::GreatWork { .. })))
        .map(|p| p.id)
        .collect();
    let name = |b| legatum_core::data::building_name(b).to_string();
    let facts = alive
        .iter()
        .map(|p| {
            let primary = works_of(p).first().copied();
            let site = view.tiles.iter().find_map(|t| {
                t.landmark
                    .filter(|l| Some(l.of) == primary && t.owner == Some(p.id))
                    .map(|l| l.building)
            });
            if let Some(b) = site {
                return (p.id, name(b));
            }
            if let Some(b) = view
                .great_works
                .iter()
                .find(|g| Some(g.player) == primary)
                .and_then(|g| g.completed)
            {
                return (p.id, name(b));
            }
            let w = view.great_works.iter().find(|g| g.player == p.id);
            if let Some(b) = w.and_then(|w| w.completed)
                && owners.contains(&p.id)
            {
                return (p.id, name(b));
            }
            if let Some(b) = w.and_then(|w| w.building)
                && (mine_team.contains(&p.id) || view.diplomacy.met.contains(&p.team))
            {
                return (p.id, name(b));
            }
            (p.id, String::new())
        })
        .collect();
    let mut out = vec![Source {
        id: "GreatWork".into(),
        name: "World wonder".into(),
        vp: 1,
        live: true,
        owners,
        only: None,
        faction: None,
        facts,
    }];
    for p in alive {
        for of in works_of(p).into_iter().skip(1) {
            let building = view
                .great_works
                .iter()
                .find(|w| w.player == of)
                .and_then(|w| w.completed)
                .or_else(|| {
                    view.tiles.iter().find_map(|t| {
                        t.landmark
                            .filter(|l| l.of == of && legatum_core::data::is_great_work(l.building))
                            .map(|l| l.building)
                    })
                });
            out.push(Source {
                id: format!("GreatWork-{}", of.0),
                name: building.map_or_else(|| "Captured world wonder".into(), name),
                vp: 1,
                live: true,
                owners: vec![p.id],
                only: None,
                faction: None,
                facts: vec![(p.id, building.map_or_else(|| "World wonder".into(), name))],
            });
        }
    }
    out
}

/// Each empire's faction goal, and a held goal whose faction has fallen while someone still holds it.
fn goals(view: &PlayerView, alive: &[&PlayerPublic]) -> Vec<Source> {
    let holders = |of: PlayerId| -> Vec<PlayerId> {
        alive
            .iter()
            .filter(|h| has_source(h, |s| *s == VpSource::FactionGoal { of }))
            .map(|h| h.id)
            .collect()
    };
    let held_kind = |f: Faction| legatum_core::goals::spec(f).kind == GoalKind::Held;
    let fallen = view
        .players
        .iter()
        .filter(|p| !p.alive && held_kind(p.faction) && !holders(p.id).is_empty());
    alive
        .iter()
        .copied()
        .chain(fallen)
        .map(|p| {
            let spec = legatum_core::goals::spec(p.faction);
            let held = spec.kind == GoalKind::Held;
            Source {
                id: format!("goal-{}", p.id.0),
                name: goal_name(p.faction).into(),
                vp: spec.vp,
                live: spec.kind == GoalKind::Live || held,
                owners: if held {
                    holders(p.id)
                } else if p.faction_goal_done {
                    vec![p.id]
                } else {
                    Vec::new()
                },
                only: Some(p.id),
                faction: Some(p.faction),
                facts: Vec::new(),
            }
        })
        .collect()
}

/// The ledger's pages (TS `ledgerEmpires` and `ledgerRows`).
pub fn ledger(view: &PlayerView) -> Ledger {
    let alive: Vec<&PlayerPublic> = view.players.iter().filter(|p| p.alive).collect();
    let team_of = |id: PlayerId| view.players.iter().find(|p| p.id == id).map(|p| p.team);
    let hidden = |id: PlayerId| team_of(id).is_some_and(|t| unmet_team(view, t));
    let name_of = |id: PlayerId| -> String {
        if id == view.me {
            "You".into()
        } else if hidden(id) {
            UNMET_NAME.into()
        } else {
            view.players
                .iter()
                .find(|p| p.id == id)
                .map(|p| crate::diplomacy::player_name(view, p))
                .unwrap_or_else(|| format!("Empire {}", id.0 + 1))
        }
    };
    // Who holds a goal, after "held by": "you", "Rome", "the Mongols".
    let holder_words = |id: PlayerId| -> String {
        if id == view.me {
            "you".into()
        } else if hidden(id) {
            UNKNOWN_EMPIRE.into()
        } else {
            with_the(&name_of(id))
        }
    };
    let works = works(view, &alive);
    let goals = goals(view, &alive);
    let eras: Vec<(String, u32, Vec<PlayerId>)> = view
        .eras
        .iter()
        .map(|ev| {
            let worth = ev
                .objectives
                .first()
                .map_or(if ev.era >= 8 { 2 } else { 1 }, |o| o.vp);
            let scored: Vec<PlayerId> = ev
                .scored_by
                .iter()
                .map(|s| s.player)
                .filter(|p| alive.iter().any(|a| a.id == *p))
                .collect();
            (ev.name.clone(), worth, scored)
        })
        .collect();

    let lines_of = |e: &PlayerPublic| -> Vec<LedgerLine> {
        let mut lines: Vec<LedgerLine> = Vec::new();
        // The goals it scores: kept ones first, then those it can lose.
        let scored = |live: bool| {
            goals
                .iter()
                .filter(move |s| s.owners.contains(&e.id) && s.live == live)
        };
        for s in scored(false).chain(scored(true)) {
            lines.push(LedgerLine {
                kind: "goal",
                label: if s.only != Some(e.id) {
                    "Held goal".into()
                } else {
                    "Faction goal".into()
                },
                value: if s.live {
                    format!(
                        "{} · held, {}",
                        s.name,
                        lost_how(s.faction.unwrap_or(e.faction))
                    )
                } else {
                    format!("{} · done", s.name)
                },
                vp: s.vp,
                progress: None,
            });
        }
        let own = goals.iter().find(|s| s.id == format!("goal-{}", e.id.0));
        if let Some(g) = own
            && !g.owners.contains(&e.id)
        {
            let done = !g.owners.is_empty();
            let progress = (e.id == view.me && !done)
                .then_some(view.faction_goal.as_ref())
                .flatten()
                .map(|f| Progress {
                    value: f.value,
                    target: f.target,
                    label: capped_goal_label(&f.label),
                });
            let status = if done {
                format!(
                    " · held by {}",
                    alive
                        .iter()
                        .find(|x| x.id == g.owners[0])
                        .map_or_else(|| "another empire".into(), |x| holder_words(x.id))
                )
            } else if progress.is_some() {
                // The progress line already says it isn't done.
                String::new()
            } else {
                " · not yet".into()
            };
            lines.push(LedgerLine {
                kind: "goal",
                label: "Faction goal".into(),
                value: format!("{}{status}", g.name),
                vp: 0,
                progress,
            });
        }
        let mut any_work = false;
        for s in &works {
            let fact = s.facts.iter().find(|(id, _)| *id == e.id).map(|(_, l)| l);
            if s.owners.contains(&e.id) {
                any_work = true;
                lines.push(LedgerLine {
                    kind: "work",
                    label: "World wonder".into(),
                    value: fact.cloned().unwrap_or_else(|| s.name.clone()),
                    vp: s.vp,
                    progress: None,
                });
            } else if let Some(label) = fact.filter(|l| !l.is_empty()) {
                any_work = true;
                lines.push(LedgerLine {
                    kind: "work",
                    label: "World wonder".into(),
                    value: format!("Building {label}"),
                    vp: 0,
                    progress: None,
                });
            }
        }
        if !any_work {
            lines.push(LedgerLine {
                kind: "work",
                label: "World wonder".into(),
                value: "None".into(),
                vp: 0,
                progress: None,
            });
        }
        let caps: Vec<&str> = e.capitals_taken.iter().map(|(_, n)| n.as_str()).collect();
        lines.push(LedgerLine {
            kind: "capital",
            label: "Rival capitals".into(),
            value: if caps.is_empty() {
                "None held".into()
            } else {
                caps.join(", ")
            },
            vp: caps.len() as u32,
            progress: None,
        });
        if !eras.is_empty() {
            let ages: Vec<&(String, u32, Vec<PlayerId>)> =
                eras.iter().filter(|(_, _, s)| s.contains(&e.id)).collect();
            lines.push(LedgerLine {
                kind: "age",
                label: "Ages".into(),
                value: if ages.is_empty() {
                    "None scored yet".into()
                } else {
                    ages.iter()
                        .map(|(n, _, _)| n.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                },
                vp: ages.iter().map(|(_, vp, _)| vp).sum(),
                progress: None,
            });
        }
        // The spec's order: Ages, world wonder, rival capitals, then the goals.
        let order = |k: &str| match k {
            "age" => 0,
            "work" => 1,
            "capital" => 2,
            _ => 3,
        };
        lines.sort_by_key(|l| order(l.kind));
        lines
    };

    let rows = race(view);
    let mut pages: Vec<LedgerPage> = Vec::new();
    let mut unmet = 0;
    for row in &rows {
        let standing = view.standings.iter().find(|s| s.team == row.team);
        let members: Vec<&PlayerPublic> = standing
            .map(|s| {
                s.members
                    .iter()
                    .filter_map(|m| alive.iter().find(|p| p.id == *m).copied())
                    .collect()
            })
            .unwrap_or_default();
        let hold = standing
            .and_then(|s| s.victory_hold)
            .filter(|h| h.turns_held >= 1 && h.turns_needed >= 1)
            .map(|h| {
                let left = h.turns_needed.saturating_sub(h.turns_held);
                let when = hold_when(left);
                let who = if row.you {
                    if members.len() > 1 {
                        "Your team wins".to_string()
                    } else {
                        "You win".to_string()
                    }
                } else if row.unmet {
                    format!("{} wins", cap(UNKNOWN_EMPIRE))
                } else {
                    let name = empire_name(view, row.team);
                    // From the name, which still lists a fallen team-mate; `members` doesn't.
                    format!("{} {}", cap(&with_the(&name)), verb_for(&name, "win"))
                };
                format!("{who} {when}")
            });
        for e in members {
            if hidden(e.id) {
                unmet += 1;
                continue;
            }
            let no_gold = legatum_core::data::no_gold_rules(
                view.rule_experiments.faction_rules_off,
                e.faction,
            );
            pages.push(LedgerPage {
                player: e.id,
                name: name_of(e.id),
                faction: e.faction,
                you: e.id == view.me,
                vp: row.vp,
                target: row.target,
                hold: hold.clone(),
                gold: (!no_gold).then_some(e.gold),
                lines: lines_of(e),
            });
        }
    }
    // Yours first, then the race in rank order.
    pages.sort_by_key(|p| !p.you);
    Ledger {
        title: if crate::diplomacy::is_score_game(view) {
            "VP ledger"
        } else {
            "Score ledger"
        },
        pages,
        unmet,
    }
}

/// "5 of 4 cities" reads "4 of 4" (TS `cappedGoalLabel`).
fn capped_goal_label(label: &str) -> String {
    let num = |s: &str| s.replace(',', "").parse::<i64>().ok();
    let mut parts = label.splitn(2, " of ");
    let (Some(held), Some(rest)) = (parts.next(), parts.next()) else {
        return label.to_string();
    };
    let target: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == ',')
        .collect();
    let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit() || c == ',');
    let boundary = rest[target.len()..]
        .chars()
        .next()
        .is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
    if !digits(held) || !digits(&target) || !boundary {
        return label.to_string();
    }
    match (num(held), num(&target)) {
        (Some(h), Some(t)) if h > t => format!("{target} of {target}{}", &rest[target.len()..]),
        _ => label.to_string(),
    }
}
