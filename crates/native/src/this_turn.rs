//! The top bar and the turn button on the native screens (#2730), as the web phone's `shell/Hud.tsx` and
//! `shell/CommandCluster.tsx` draw them: Gold as a coin with where it comes from behind a tap, the victory race with
//! its seals, research as a medallion, and what the turn button is about with its picture. The figures and words are
//! made here, so a headless test can read them. A child module of the session, like `supply.rs`.

use super::{ClientSession, Page, Selection};
use crate::art::{Picture, tech_art, unit_picture};
use legatum_client::deals::thousands;
use legatum_client::diplomacy::{is_score_game, race, verb_for};
use legatum_client::pickers::unit_name;
use legatum_client::plan::{Decision, next_unit_needing_orders};
use legatum_client::purchase::spent_elsewhere;
use legatum_client::report::{UNKNOWN_EMPIRE, cap, with_the};
use legatum_core::types::Breakdown;
use legatum_core::view::PlayerView;
use legatum_core::{Faction, TeamId, UnitId, UnitKind};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
#[serde(tag = "m", rename_all = "snake_case")]
enum ThisTurnRequest {
    /// The Gold on the top bar: where it comes from.
    OpenGold,
}

/// The treasury's plaque. The Inca keep no Gold: theirs shows Science.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Treasury {
    /// "gold" or "science", the icon beside the figure.
    pub unit: &'static str,
    /// What is left to spend after this turn's orders: "1,234", "12k" from 10,000.
    pub figure: String,
    /// The change a turn, "+14"; None when the figure is itself a turn's.
    pub income: Option<String>,
    pub income_bad: bool,
    /// The treasury runs out next turn.
    pub warn: bool,
    /// Switzerland's Reserve.
    pub reserve: Option<ReserveMark>,
    pub spoken: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ReserveMark {
    pub percent: i32,
    pub held: bool,
}

/// The victory race's plaque.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RaceMark {
    /// Your figure and its target: "3" and "/10", or in a score game "1,240" and " · 2nd".
    pub you: String,
    pub of: String,
    /// The rival to watch: whoever is winning, else the leader when it isn't you.
    pub rival: Option<RivalMark>,
    /// Someone holds the target: it takes the figures' place.
    pub hold: Option<HoldMark>,
    /// An Age card can be paid now.
    pub card: bool,
    pub spoken: String,
}

/// The countdown, on two lines so it is never cut on a narrow phone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct HoldMark {
    /// "wins" beside the holder's seal, which stands for its name; "You win".
    pub who: &'static str,
    /// "in 4 turns", "this turn".
    pub when: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RivalMark {
    /// Its people's glyph ("faction-rome"); None for an empire not met yet.
    pub seal: Option<String>,
    pub vp: u32,
}

/// The research medallion.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ResearchMark {
    pub picture: Option<Picture>,
    /// How much of its Science is in, 0 to 100.
    pub percent: i32,
    /// "4", the turns left; "!" with nothing chosen; "Free" with free technologies to choose.
    pub badge: Option<String>,
    /// "turns", "paused" (a Treatise takes all Science; the badge counts until research resumes), "choose", "goal" (nothing
    /// queued, but a research goal fills the queue) or "free".
    pub state: &'static str,
    pub spoken: String,
}

/// What the turn button is about: a few words over its name, and its picture.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct NextCard {
    pub kicker: String,
    pub what: String,
    pub picture: Picture,
}

/// One line of a sum: "Upkeep", "−12".
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SumRow {
    pub label: String,
    pub value: String,
    pub bad: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Sum {
    pub title: String,
    pub rows: Vec<SumRow>,
    pub total: SumRow,
}

/// Where the Gold comes from and goes (the web's treasury tip).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GoldPage {
    pub title: String,
    pub kicker: String,
    /// The treasury runs out next turn, and which unit is lost for it.
    pub warning: Option<String>,
    /// Switzerland's Reserve: its rule and how full it is.
    pub reserve: Option<ReservePage>,
    pub sums: Vec<Sum>,
    pub notes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ReservePage {
    pub vp: u32,
    pub rule: String,
    pub status: String,
    pub value: i32,
    pub target: i32,
}

/// This part of the snapshot.
#[derive(Clone, Debug, Serialize)]
pub struct TopSnapshot {
    /// A score game's last turn, beside the turn number.
    pub turn_limit: Option<u32>,
    pub treasury: Treasury,
    pub race: RaceMark,
    pub research: ResearchMark,
    /// The first thing left to decide; None when nothing is.
    pub next: Option<NextCard>,
    pub gold_page: Option<GoldPage>,
}

/// "+14", "−3", "0" (TS `signed`).
fn signed(n: i32) -> String {
    match n {
        1.. => format!("+{}", thousands(n)),
        0 => "0".into(),
        _ => format!("−{}", thousands(n.saturating_abs())),
    }
}

/// An amount with its sign only when it is below 0.
fn amount(n: i32) -> String {
    if n < 0 { signed(n) } else { thousands(n) }
}

/// A figure for the narrow plaque: "1,234", then "12k" from 10,000 (TS `compactNumber`, whose rounding this keeps).
fn compact(n: i32) -> String {
    if n.saturating_abs() >= 10_000 {
        let k = (f64::from(n) / 1000.0 + 0.5).floor() as i32;
        format!("{}k", amount(k))
    } else {
        amount(n)
    }
}

fn turns(n: i32) -> String {
    format!("{n} {}", if n == 1 { "turn" } else { "turns" })
}

/// A sum as the web's `BreakdownTable`: the first line as it is, the others with their sign.
pub(super) fn sum(title: &str, b: &Breakdown) -> Sum {
    Sum {
        title: title.into(),
        rows: b
            .parts
            .iter()
            .enumerate()
            .map(|(i, (label, n))| SumRow {
                label: label.clone(),
                value: if i == 0 { amount(*n) } else { signed(*n) },
                bad: *n < 0,
            })
            .collect(),
        total: SumRow {
            label: "Total".into(),
            value: amount(b.total),
            bad: b.total < 0,
        },
    }
}

/// The unit a bankrupt treasury loses, and where (TS `disbandUnitLabel`).
fn disband_label(view: &PlayerView) -> Option<String> {
    let lost = view.economy.bankruptcy.as_ref()?.disband.as_ref()?;
    let name = unit_name(view, view.me, lost.kind);
    if let Some(id) = lost.city {
        return Some(match view.cities.iter().find(|c| c.id == id) {
            Some(c) => format!("{name} (completing in {})", c.name),
            None => format!("{name} (completing in a city)"),
        });
    }
    let pos = lost
        .unit
        .and_then(|id| view.units.iter().find(|u| u.id == id))
        .map_or(lost.pos, |u| u.pos);
    let near = view
        .cities
        .iter()
        .filter(|c| c.owner == view.me)
        .map(|c| (c.pos.distance(pos), c))
        .min_by_key(|(at, c)| (*at, c.id));
    Some(match near {
        None => name.into(),
        Some((0, c)) => format!("{name} in {}", c.name),
        Some((1..=3, c)) => format!("{name} near {}", c.name),
        Some((at, c)) => format!("{name} ({at} tiles from {})", c.name),
    })
}

/// TS `bankruptcyWarning`, in the page's own words.
fn bankruptcy_warning(view: &PlayerView) -> Option<String> {
    let total = view.economy.bankruptcy.as_ref()?.gold.total;
    (total < 0).then(|| {
        let gold = signed(total);
        match disband_label(view) {
            Some(unit) => format!("Next turn {gold} Gold: {unit} disbands"),
            None => format!(
                "Next turn {gold} Gold. Your Gold goes back to 0. You have no military unit to lose."
            ),
        }
    })
}

/// How full Switzerland's Reserve is with `gold` left (TS `hoardReadout`): (value, target).
fn reserve(view: &PlayerView, gold: i32) -> Option<(i32, i32)> {
    let goal = view.faction_goal.as_ref()?;
    (view.faction_of(view.me) == Faction::Switzerland).then_some((gold, goal.target))
}

/// The treasury left after this turn's orders.
fn left(view: &PlayerView, orders: &[legatum_core::Order]) -> i32 {
    view.economy.gold - spent_elsewhere(view, orders, None)
}

fn treasury(view: &PlayerView, orders: &[legatum_core::Order]) -> Treasury {
    let e = &view.economy;
    if view.faction_of(view.me) == Faction::Inca {
        let science = signed(e.science_per_turn.total);
        return Treasury {
            unit: "science",
            spoken: format!("Science: {science} a turn"),
            figure: science,
            income: None,
            income_bad: false,
            warn: false,
            reserve: None,
        };
    }
    let gold = left(view, orders);
    let income = signed(e.gold_per_turn.total);
    let reserve = reserve(view, gold);
    let warn = bankruptcy_warning(view).is_some();
    let mut spoken = format!("{} Gold, {income} a turn", amount(gold));
    if let Some((value, target)) = reserve {
        spoken.push_str(&format!(
            ". Reserve {} of {}{}",
            amount(value),
            thousands(target),
            if value >= target { ", held" } else { "" }
        ));
    }
    if warn {
        spoken.push_str(". Your treasury runs out next turn");
    }
    Treasury {
        unit: "gold",
        figure: compact(gold),
        income_bad: e.gold_per_turn.total < 0,
        income: Some(income),
        warn,
        reserve: reserve.map(|(value, target)| ReserveMark {
            percent: percent(value.into(), target.into()),
            held: value >= target,
        }),
        spoken,
    }
}

/// `value` of `whole` as 0 to 100.
fn percent(value: i64, whole: i64) -> i32 {
    if whole <= 0 {
        return 0;
    }
    (100 * value / whole).clamp(0, 100) as i32
}

/// "in 7 turns", "this turn" (TS `holdWhen`).
fn hold_when(left: u32) -> String {
    match left {
        0 => "this turn".into(),
        n => format!("in {}", turns(n as i32)),
    }
}

fn race_mark(view: &PlayerView, orders: &[legatum_core::Order]) -> RaceMark {
    let rows = race(view);
    let scoring = is_score_game(view);
    let mine = rows.iter().find(|r| r.you);
    let held = |r: &legatum_client::diplomacy::RaceTeam| {
        r.hold.map(|(held, needed)| needed.saturating_sub(held))
    };
    let holder = rows
        .iter()
        .filter(|r| !view.finished && !view.continued_after_victory && r.hold.is_some())
        .min_by_key(|r| (held(r), !r.you));
    let rival = holder
        .or_else(|| rows.first().filter(|_| mine.is_none_or(|r| r.rank != 1)))
        .filter(|r| !r.you);
    let name = |r: &legatum_client::diplomacy::RaceTeam| {
        if r.unmet {
            "Unknown empire".to_string()
        } else {
            legatum_client::diplomacy::empire_name(view, r.team)
        }
    };
    let card = crate::session::team::race_card(view, orders).is_some_and(|c| !c.queued);
    let (you, of) = match mine {
        Some(r) if scoring => (
            thousands(r.score.unwrap_or(0) as i32),
            format!(" · {}", crate::rivals::rank_word(r.rank)),
        ),
        Some(r) => (r.vp.to_string(), format!("/{}", r.target)),
        None => (String::new(), String::new()),
    };
    let hold = holder.map(|r| HoldMark {
        who: if r.you { "You win" } else { "wins" },
        when: hold_when(held(r).unwrap_or(0)),
    });
    let mut spoken = match mine {
        Some(r) if scoring => format!(
            "Score: you {you}, {} of {}",
            crate::rivals::rank_word(r.rank),
            rows.len()
        ),
        Some(r) => format!("Victory race: you {} of {} VP", r.vp, r.target),
        None => "Victory race".into(),
    };
    if let (Some(h), Some(r)) = (&hold, holder) {
        let who = if !r.you {
            let name = name(r);
            let wins = verb_for(&name, "win");
            let holder = if r.unmet {
                UNKNOWN_EMPIRE.into()
            } else {
                with_the(&name)
            };
            format!("{} {wins}", cap(&holder))
        } else if view.players.iter().filter(|p| p.team == view.team).count() > 1 {
            "Your team wins".into()
        } else {
            "You win".into()
        };
        spoken.push_str(&format!("; {who} {}", h.when));
    } else if let Some(r) = rival {
        spoken.push_str(&format!(
            "; the leader, {}, has {}",
            name(r),
            match r.score {
                Some(score) => thousands(score as i32),
                None => format!("{} VP", r.vp),
            }
        ));
    } else if rows.iter().filter(|r| r.rank == 1).count() == 1 {
        spoken.push_str("; you lead");
    }
    if card {
        spoken.push_str("; an Age card is ready to pay");
    }
    RaceMark {
        you,
        of,
        // A score game's plaque has the score and rank alone.
        rival: rival
            .filter(|_| !scoring || holder.is_some())
            .map(|r| RivalMark {
                seal: r.face.map(seal_name),
                vp: r.vp,
            }),
        hold,
        card,
        spoken,
    }
}

/// The icon of a people's seal, "faction-rome".
fn seal_name(faction: Faction) -> String {
    format!("faction-{}", format!("{faction:?}").to_lowercase())
}

/// The seal of an empire that asks you something: it says who, and there is no icon for an offer.
pub(super) fn seal(view: &PlayerView, team: TeamId) -> Picture {
    let faction = view
        .players
        .iter()
        .find(|p| p.team == team)
        .map_or(view.faction_of(view.me), |p| p.faction);
    Picture {
        art: None,
        icon: seal_name(faction),
    }
}

impl ClientSession {
    /// A top bar request, answered here; false for any other.
    pub(super) fn this_turn_call(&mut self, request: &str) -> bool {
        let Ok(ThisTurnRequest::OpenGold) = serde_json::from_str(request) else {
            return false;
        };
        self.notice = None;
        self.open_list(Page::Gold);
        true
    }

    fn research_mark(&self) -> ResearchMark {
        let view = &self.view;
        let queue = self.plan.research_queue(&view.research);
        let tech = queue.first().copied();
        let free = view.actions.free_techs.is_some() && self.pending_free_techs() && !view.finished;
        let picture = tech.map(|t| tech_art(view, t).0);
        // With nothing queued, a research goal fills the queue when the turn ends: nothing to choose.
        let goal = legatum_client::purchase::research_goal(view, &self.plan.orders);
        if let (None, Some(goal), false) = (tech, goal, free) {
            return ResearchMark {
                picture: Some(tech_art(view, goal).0),
                percent: 0,
                badge: None,
                state: "goal",
                spoken: format!(
                    "Research: heading for {}",
                    legatum_core::data::tech_name_in(view.rule_experiments, goal)
                ),
            };
        }
        let Some(tech) = tech else {
            return ResearchMark {
                picture,
                percent: 0,
                badge: Some(if free { "Free" } else { "!" }.into()),
                state: if free { "free" } else { "choose" },
                spoken: if free {
                    "Research: free technologies to choose".into()
                } else {
                    "Research: choose a technology".into()
                },
            };
        };
        let name = legatum_core::data::tech_name_in(view.rule_experiments, tech);
        // A Treatise being paid takes the stored Science first, then all of each turn's.
        let owed = view
            .players
            .iter()
            .find(|p| p.id == view.me)
            .and_then(|p| p.treatise.as_ref())
            .map(|t| i64::from(t.price) - i64::from(t.paid));
        let stored = i64::from(view.research.progress);
        let percent = match view.research.cost {
            Some(cost) if view.research.current == Some(tech) => {
                percent((stored - owed.unwrap_or(0)).max(0), cost.into())
            }
            _ => 0,
        };
        if free {
            return ResearchMark {
                picture,
                percent,
                badge: Some("Free".into()),
                state: "free",
                spoken: "Research: free technologies to choose".into(),
            };
        }
        if let Some(owed) = owed {
            let science = i64::from(view.economy.science_per_turn.total);
            let wait = if stored >= owed {
                Some(1)
            } else {
                (science > 0).then(|| ((owed - stored + science - 1) / science) as i32)
            };
            return ResearchMark {
                picture,
                percent,
                badge: wait.map(|n| n.to_string()),
                state: "paused",
                spoken: format!(
                    "Research paused for your Treatise{}: {name}",
                    wait.map_or(String::new(), |n| format!(
                        ", resumes turn {}",
                        view.turn + n as u32
                    ))
                ),
            };
        }
        let left = self.research_turns_left();
        ResearchMark {
            picture,
            percent,
            badge: left.map(|n| n.to_string()),
            state: "turns",
            spoken: format!(
                "Research: {name}{}",
                left.map_or(String::new(), |n| format!(", {}", turns(n)))
            ),
        }
    }

    fn pending_free_techs(&self) -> bool {
        legatum_client::goals::ordered_free_techs(&self.plan.orders).is_none()
    }

    /// The unit the turn button goes to: the waiting one after the one in hand, or the first (`next_decision`).
    fn next_waiting(&self, first: UnitId, decisions: &[Decision]) -> UnitId {
        let in_hand = match self.selected {
            Some(Selection::Unit(u))
                if decisions
                    .iter()
                    .any(|d| matches!(d, Decision::Unit { id, .. } if *id == u)) =>
            {
                Some(u)
            }
            _ => None,
        };
        in_hand
            .and_then(|u| next_unit_needing_orders(&self.view, &self.plan.orders, Some(u)))
            .unwrap_or(first)
    }

    /// What the turn button goes to (`next_decision`).
    pub(super) fn next_of<'a>(&self, decisions: &'a [Decision]) -> Option<&'a Decision> {
        let first = decisions.first()?;
        let Decision::Unit { id, .. } = first else {
            return Some(first);
        };
        let next = self.next_waiting(*id, decisions);
        let is_next = |d: &&Decision| matches!(d, Decision::Unit { id, .. } if *id == next);
        Some(decisions.iter().find(is_next).unwrap_or(first))
    }

    fn next_card(&self, decisions: &[Decision]) -> Option<NextCard> {
        let view = &self.view;
        let faction = view.faction_of(view.me);
        let card = |kicker: &str, what: String, icon: &str| NextCard {
            kicker: kicker.into(),
            what,
            picture: Picture {
                art: None,
                icon: icon.into(),
            },
        };
        let unit = |kind: UnitKind| NextCard {
            kicker: "Next".into(),
            what: unit_name(view, view.me, kind).into(),
            picture: unit_picture(kind, faction),
        };
        Some(match self.next_of(decisions)? {
            Decision::Diplomacy {
                team, empire, what, ..
            } => NextCard {
                kicker: what.clone(),
                what: format!("Answer {}", with_the(empire)),
                picture: seal(view, *team),
            },
            Decision::Unit { id, .. } => unit(view.units.iter().find(|u| u.id == *id)?.kind),
            Decision::Promotion { id, .. } => NextCard {
                kicker: "Promote".into(),
                ..unit(view.units.iter().find(|u| u.id == *id)?.kind)
            },
            Decision::Air { id, .. } => unit(view.aircraft.iter().find(|a| a.id == *id)?.kind),
            Decision::City { id, .. } => card(
                "Choose production",
                view.cities
                    .iter()
                    .find(|c| c.id == *id)
                    .map_or("City".into(), |c| c.name.clone()),
                "building-foundry",
            ),
            Decision::Research { .. } => {
                card("Next", "Choose research".into(), "milestone-six-techs")
            }
            Decision::FreeTechs { .. } => {
                card("Next", "Free technology".into(), "milestone-six-techs")
            }
        })
    }

    fn gold_page(&self) -> GoldPage {
        let view = &self.view;
        let e = &view.economy;
        if view.faction_of(view.me) == Faction::Inca {
            return GoldPage {
                title: "Science".into(),
                kicker: format!("{} a turn", signed(e.science_per_turn.total)),
                warning: None,
                reserve: None,
                sums: vec![sum("Science per turn", &e.science_per_turn)],
                notes: Vec::new(),
            };
        }
        let gold = left(view, &self.plan.orders);
        let queued = e.gold - gold;
        let warning = bankruptcy_warning(view);
        let mut sums = Vec::new();
        if let (Some(_), Some(b)) = (&warning, &e.bankruptcy) {
            sums.push(sum("Next turn’s Gold before bankruptcy", &b.gold));
        }
        sums.push(sum("Gold per turn", &e.gold_per_turn));
        // One line of upkeep is already the sum above.
        if e.upkeep_breakdown.parts.len() > 1 {
            let mut upkeep = sum("Upkeep per turn", &e.upkeep_breakdown);
            // A cost: less of it is not a loss.
            for row in &mut upkeep.rows {
                row.bad = false;
            }
            sums.push(upkeep);
        }
        let mut notes = Vec::new();
        if queued > 0 {
            notes.push(format!(
                "Treasury {} · queued this turn {} · left to spend {}",
                amount(e.gold),
                signed(-queued),
                amount(gold)
            ));
        }
        notes.push(if warning.is_some() {
            "Based on current builds and positions. Orders and battles can change it.".into()
        } else {
            "If your treasury cannot pay your upkeep, a unit disbands.".into()
        });
        GoldPage {
            title: format!("{} Gold", amount(gold)),
            kicker: format!("{} a turn", signed(e.gold_per_turn.total)),
            warning,
            reserve: reserve(view, gold).map(|(value, target)| ReservePage {
                vp: legatum_client::goals::goal_vp(Faction::Switzerland),
                rule: format!("Keep {} Gold in your treasury.", thousands(target)),
                status: format!(
                    "{}: {} of {}",
                    if value >= target {
                        "Held"
                    } else {
                        "In your treasury"
                    },
                    amount(value),
                    thousands(target)
                ),
                value,
                target,
            }),
            sums,
            notes,
        }
    }

    pub(super) fn top_snapshot(&self, decisions: &[Decision]) -> TopSnapshot {
        let view = &self.view;
        TopSnapshot {
            turn_limit: is_score_game(view)
                .then(|| view.turn_limit.unwrap_or(legatum_core::blitz::TURN_LIMIT)),
            treasury: treasury(view, &self.plan.orders),
            race: race_mark(view, &self.plan.orders),
            research: self.research_mark(),
            next: self.next_card(decisions),
            gold_page: (self.page == Some(Page::Gold)).then(|| self.gold_page()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_core::forecast::{BankruptcyForecast, DisbandForecast};
    use serde_json::json;

    fn load(name: &str) -> ClientSession {
        let path = format!("../wasm/tests/fixtures/saves/{name}.current.legatum");
        ClientSession::load(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    fn top(s: &ClientSession) -> TopSnapshot {
        s.top_snapshot(&s.decisions())
    }

    #[test]
    fn figures_are_short_and_signed() {
        assert_eq!(compact(1_234), "1,234");
        assert_eq!(compact(9_999), "9,999");
        assert_eq!(compact(12_499), "12k");
        assert_eq!(compact(12_500), "13k");
        assert_eq!(signed(5), "+5");
        assert_eq!(signed(0), "0");
        assert_eq!(signed(-3), "−3");
        assert_eq!(percent(5, 0), 0);
        assert_eq!(percent(-5, 10), 0);
        assert_eq!(percent(20, 10), 100);
    }

    #[test]
    fn the_turn_button_pictures_what_it_goes_to() {
        let mut s = load("p892-blue-rects-t117");
        let next = top(&s).next.unwrap();
        assert_eq!(next.what, "Crossbowman");
        assert_eq!(
            next.picture.art.as_deref(),
            Some("units/crossbowman-256.png")
        );
        // The unit named is the one Next selects, as it steps through a long list.
        let mut s2 = load("lists-long");
        let mut named = 0;
        for _ in 0..5 {
            let next = top(&s2).next.unwrap();
            let snap = s2
                .call(&json!({ "m": "next_decision" }).to_string())
                .unwrap();
            let snap = serde_json::to_value(snap).unwrap();
            if snap["selected"]["kind"] == "unit" {
                named += 1;
                let id = snap["selected"]["id"].as_u64().unwrap() as u32;
                let unit = s2.view.units.iter().find(|u| u.id == UnitId(id)).unwrap();
                assert_eq!(next.what, unit_name(&s2.view, s2.view.me, unit.kind));
            }
        }
        assert!(named > 1, "{named}");
        // A city that builds nothing.
        let city = s.view.cities.iter().find(|c| c.owner == s.view.me).unwrap();
        let decision = Decision::City {
            id: city.id,
            label: String::new(),
        };
        let name = city.name.clone();
        let card = s.next_card(&[decision]).unwrap();
        assert_eq!(card.kicker, "Choose production");
        assert_eq!(card.what, name);
        s.view.finished = true;
        assert!(top(&s).next.is_none());
    }

    /// The app draws nothing for a name with no file.
    fn drawn(name: &str) -> bool {
        let assets = std::path::Path::new("../../app/src/assets");
        assets.join(format!("icons/{name}.svg")).exists()
            || name
                .strip_prefix("faction-")
                .is_some_and(|f| assets.join(format!("heraldry/glyph-{f}.svg")).exists())
    }

    #[test]
    fn every_picture_of_the_turn_button_and_bar_can_be_drawn() {
        for faction in Faction::ALL {
            assert!(drawn(&seal_name(faction)), "{faction:?}");
        }
        let s = load("lists-long");
        let rival = s
            .view
            .players
            .iter()
            .find(|p| p.team != s.view.team)
            .unwrap();
        let city = s.view.cities.iter().find(|c| c.owner == s.view.me).unwrap();
        let label = String::new();
        for d in [
            Decision::Diplomacy {
                id: legatum_core::diplomacy::ProposalId(1),
                team: rival.team,
                call: false,
                empire: "Sparta".into(),
                what: "Peace offered".into(),
                label: label.clone(),
            },
            Decision::City {
                id: city.id,
                label: label.clone(),
            },
            Decision::Research {
                label: label.clone(),
            },
            Decision::FreeTechs { label },
        ] {
            let card = s.next_card(std::slice::from_ref(&d)).unwrap();
            assert!(drawn(&card.picture.icon), "{d:?}: {}", card.picture.icon);
        }
        for icon in ["ui-alert", "vp", "yield-gold", "yield-science"] {
            assert!(drawn(icon), "{icon}");
        }
    }

    #[test]
    fn a_treasury_that_runs_out_says_which_unit_goes() {
        let mut s = load("p893-zoom-scout-t34");
        assert!(!top(&s).treasury.warn);
        let home = s
            .view
            .cities
            .iter()
            .find(|c| c.owner == s.view.me)
            .unwrap()
            .clone();
        s.view.economy.bankruptcy = Some(BankruptcyForecast {
            gold: Breakdown {
                total: -12,
                parts: vec![("Treasury".into(), 3), ("Upkeep".into(), -15)],
            },
            disband: Some(DisbandForecast {
                kind: UnitKind::Pikeman,
                unit: None,
                city: None,
                pos: home.pos,
            }),
        });
        let pikeman = unit_name(&s.view, s.view.me, UnitKind::Pikeman);
        s.page = Some(Page::Gold);
        let t = top(&s);
        assert!(t.treasury.warn);
        let page = t.gold_page.unwrap();
        assert_eq!(
            page.warning.unwrap(),
            format!("Next turn −12 Gold: {pikeman} in {} disbands", home.name)
        );
        assert_eq!(page.sums[0].total.value, "−12");
        assert!(page.sums[0].total.bad);
        s.view.economy.bankruptcy.as_mut().unwrap().disband = None;
        assert_eq!(
            bankruptcy_warning(&s.view).unwrap(),
            "Next turn −12 Gold. Your Gold goes back to 0. You have no military unit to lose."
        );
        s.view.economy.bankruptcy.as_mut().unwrap().gold.total = 0;
        assert_eq!(bankruptcy_warning(&s.view), None);
    }

    /// The countdown names its holder by the rules of grammar: "The Mongols win", "Sparta wins", "Your team wins".
    #[test]
    fn a_countdown_says_who_wins() {
        use legatum_core::view::{PlayerPublic, VictoryHold};
        let mut s = load("lists-long");
        let mine = s.view.team;
        let rival = race(&s.view)
            .iter()
            .find(|r| !r.you && !r.unmet)
            .unwrap()
            .team;
        let say = |s: &mut ClientSession, team: TeamId, edit: &dyn Fn(&mut PlayerPublic)| {
            for t in &mut s.view.standings {
                t.victory_hold = (t.team == team).then_some(VictoryHold {
                    turns_held: 2,
                    turns_needed: 6,
                });
            }
            s.view.players.iter_mut().for_each(edit);
            let race = top(s).race;
            (race.hold.unwrap(), race.spoken)
        };
        for (faction, words) in [
            (Faction::Mongols, "; The Mongols win in 4 turns"),
            (Faction::Sparta, "; Sparta wins in 4 turns"),
        ] {
            let (hold, spoken) = say(&mut s, rival, &|p| {
                p.faction = if p.team == rival {
                    faction
                } else {
                    Faction::Rome
                };
            });
            assert_eq!((hold.who, hold.when.as_str()), ("wins", "in 4 turns"));
            assert!(spoken.contains(words), "{spoken}");
        }
        let (hold, spoken) = say(&mut s, mine, &|_| {});
        assert_eq!(hold.who, "You win");
        assert!(spoken.contains("; You win in 4 turns"), "{spoken}");
        let ally = s.view.players.iter().find(|p| p.team == rival).unwrap().id;
        let (_, spoken) = say(&mut s, mine, &|p| {
            if p.id == ally {
                p.team = mine;
            }
        });
        assert!(spoken.contains("; Your team wins in 4 turns"), "{spoken}");
    }

    #[test]
    fn a_treatise_pauses_research_and_nothing_chosen_asks() {
        let mut s = load("p892-blue-rects-t117");
        s.view.research.progress = 10;
        s.view.economy.science_per_turn.total = 20;
        let me = s.view.me;
        let p = s.view.players.iter_mut().find(|p| p.id == me).unwrap();
        p.treatise = Some(legatum_core::objectives::Treatise {
            era: 2,
            price: 100,
            paid: 40,
        });
        let r = top(&s).research;
        assert_eq!(r.state, "paused");
        // 60 owed, 10 stored, 20 a turn: three turns.
        assert_eq!(r.badge.as_deref(), Some("3"));
        assert_eq!(r.percent, 0);
        s.view.economy.science_per_turn.total = 0;
        assert_eq!(top(&s).research.badge, None);
        s.view.research.current = None;
        s.view.research.queue.clear();
        let r = top(&s).research;
        assert_eq!((r.state, r.badge.as_deref()), ("choose", Some("!")));
        assert!(r.picture.is_none());
        // A research goal answers the empty queue, as on the web.
        let tech = legatum_core::TechId::Gunpowder;
        s.view.research.goal = Some(tech);
        let r = top(&s).research;
        assert_eq!((r.state, r.badge), ("goal", None));
        assert_eq!(r.spoken, "Research: heading for Gunpowder");
        assert!(r.picture.is_some());
    }
}
