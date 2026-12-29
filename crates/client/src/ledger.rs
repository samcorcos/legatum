//! The Score ledger: each empire's ways to score, one line each (every mission that scores now, then the rival
//! capitals it holds), with what each is worth. Public facts only: an empire not met has no page. Mirrors
//! `app/src/raceView.ts::ledgerLines` over the parts of `app/src/vpModel.ts::buildVpModel` it reads, and
//! `app/src/mobile/pages/race/raceRows.ts` (`ledgerEmpires`).
//!
//! The parity test `app/src/client.wasm.test.ts` checks every line of every page against the TS.

use crate::diplomacy::{empire_name, race, unmet_team, verb_for};
use crate::report::{UNKNOWN_EMPIRE, cap, with_the};
use legatum_core::missions::Slot;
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

/// How every score screen names an empire not met (TS `UNMET_NAME`).
pub const UNMET_NAME: &str = "Unknown empire";

/// One way an empire scores (TS `LedgerLine`, less its icon).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LedgerLine {
    /// "mission" or "capital".
    pub kind: &'static str,
    pub label: String,
    pub value: String,
    pub vp: u32,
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

/// An empire's missions that score now, one line each (TS `ledgerLines`).
fn mission_lines(view: &PlayerView, e: &PlayerPublic) -> Vec<LedgerLine> {
    e.vp_sources
        .iter()
        .filter_map(|(source, vp)| {
            let VpSource::Mission { chapter, route } = *source else {
                return None;
            };
            let slot = Slot::new(chapter, route)?;
            let city = view
                .missions
                .iter()
                .find(|m| m.player == e.id && m.chapter == chapter && m.route == route)
                .and_then(|m| {
                    m.city
                        .and_then(|id| view.cities.iter().find(|c| c.id == id))
                        .map(|c| c.name.clone())
                        .or_else(|| m.city_name.clone())
                });
            let terms = if slot.held() {
                "Held · lost with its city"
            } else {
                "Kept for good"
            };
            Some(LedgerLine {
                kind: "mission",
                label: slot.mission(e.faction).name.into(),
                value: city.map_or_else(|| terms.into(), |c| format!("{c} · {terms}")),
                vp: *vp,
            })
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
    let lines_of = |e: &PlayerPublic| -> Vec<LedgerLine> {
        let mut lines = mission_lines(view, e);
        if lines.is_empty() {
            lines.push(LedgerLine {
                kind: "mission",
                label: "Missions".into(),
                value: "None scored yet".into(),
                vp: 0,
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
        });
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
