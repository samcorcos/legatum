//! The Research page (`plans/native-client.md`, Phase 2b): the web phone's `ResearchPage.tsx`, `researchCards.ts` and
//! `eraResearch.ts`. Every era as a list of technologies, each known, open or locked, with its painting, its price and
//! when it arrives; the queue in order; and one technology's details, where Research and + Queue are. Opening a
//! technology changes nothing, and Research keeps what was queued behind it.
//!
//! Prices and what may be researched are the view's; the order of the queue follows `eras::researchable_with`, the
//! rule `SetResearchQueue` is checked against. Swift draws the page (`NativeResearch.swift`). A child module of the
//! session, like `economy.rs`, so it reads the session's state without widening it.

use super::{ClientSession, Named, Picker};
use crate::art::{Picture, benefits, tech_art};
use legatum_client::age_cards::{Status, age_cards};
use legatum_core::data::{DEFAULT_TURN_LIMIT, tech_name};
use legatum_core::eras::{era_name, research_path, researchable_with};
use legatum_core::kind_set::KindSet;
use legatum_core::objectives::Price;
use legatum_core::research::TechUnlock;
use legatum_core::view::{PlayerView, TechOption};
use legatum_core::{Faction, Order, TechId};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(tag = "m", rename_all = "snake_case")]
enum ResearchRequest {
    /// Show one technology's details.
    OpenTech { tech: TechId },
    /// Back to every technology.
    CloseTech,
    /// Research it now, after whatever it needs; the rest of the queue waits behind it.
    Research { tech: TechId },
    /// Put it at the end of the queue, after whatever it still needs.
    QueueTech { tech: TechId },
    /// Move a queued technology to the front.
    ResearchFirst { tech: TechId },
    /// Take it out of the queue, with any that need it.
    RemoveTech { tech: TechId },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TechState {
    Known,
    /// First in the queue.
    Researching,
    Queued,
    /// It can be researched now.
    Open,
    /// It needs others first.
    Locked,
}

#[derive(Clone, Debug, Serialize)]
pub struct TechCard {
    pub tech: TechId,
    pub name: String,
    pub picture: Picture,
    pub state: TechState,
    /// Its place in the queue, from 1.
    pub order: Option<usize>,
    pub cost: i32,
    /// "5 turns", or "done turn 24" for a queued one; None for a known or locked one.
    pub when: Option<String>,
    /// Its headline: "Unlocks Granary".
    pub gives: Option<String>,
    /// "Needs Masonry", "Needs 3 older technologies"; only on a locked one.
    pub needs: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct EraList {
    pub era: u8,
    /// "VI · Machine Age"
    pub title: String,
    pub known: usize,
    pub total: usize,
    /// Something in it is queued or can be researched now: the page shows its technologies from the start.
    pub open: bool,
    pub techs: Vec<TechCard>,
}

#[derive(Debug, Serialize)]
pub struct Now {
    pub tech: TechId,
    pub name: String,
    pub picture: Picture,
    /// "Researching now", or "Paused" while a Treatise takes all Science.
    pub head: &'static str,
    /// "3 turns · done turn 12"
    pub line: String,
    pub stored: i32,
    pub cost: i32,
}

/// One thing a technology gives.
#[derive(Debug, Serialize)]
pub struct Gift {
    pub line: String,
    /// "+2 Food", "Strength 30".
    pub note: Option<String>,
    pub art: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct TechDetail {
    pub tech: TechId,
    pub name: String,
    pub picture: Picture,
    pub era: &'static str,
    pub state: TechState,
    pub cost: i32,
    /// "5 turns · done turn 24 if started now"
    pub when: String,
    /// The technologies it needs that you do not know yet, each a way to its own details.
    pub needs: Vec<Named<TechId>>,
    /// "3 older technologies"
    pub older: Option<String>,
    pub gives: Vec<Gift>,
    /// Which buttons it offers.
    pub can_research: bool,
    pub can_queue: bool,
    pub can_go_first: bool,
    pub can_remove: bool,
    /// "Removing it also removes Mathematics." when another queued technology needs it.
    pub removes: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ResearchPage {
    /// Science a turn.
    pub science: i32,
    pub known: usize,
    pub total: usize,
    pub now: Option<Now>,
    /// Why research waits: a Treatise being paid, no Science.
    pub notes: Vec<String>,
    /// Every queued technology in order, the one researched now first.
    pub queue: Vec<TechCard>,
    /// "3 queued · done turn 24", "Nothing queued", "Every technology is known".
    pub summary: String,
    pub eras: Vec<EraList>,
    /// The technology the advisor's current step points at.
    pub advised: Option<TechId>,
    /// The technology whose details are open.
    pub open: Option<TechDetail>,
}

impl ResearchPage {
    /// Every technology that can be researched now and is not queued, in era order.
    pub fn choices(&self) -> impl Iterator<Item = &TechCard> {
        self.eras
            .iter()
            .flat_map(|e| &e.techs)
            .filter(|t| t.state == TechState::Open)
    }
}

/// A painting for a slot over 42 points: its 256 px file.
pub(super) fn large(picture: Picture) -> Picture {
    Picture {
        art: picture.art.map(|a| a.replace("-128.png", "-256.png")),
        ..picture
    }
}

fn known_set(view: &PlayerView) -> KindSet<TechId> {
    view.research.known.iter().copied().collect()
}

fn option(view: &PlayerView, tech: TechId) -> Option<&TechOption> {
    view.research.catalog.iter().find(|t| t.tech == tech)
}

/// `queueThrough`: the queue with `tech` at its end, after whatever it still needs (era by era, the cheapest first).
fn queue_through(view: &PlayerView, queue: &[TechId], tech: TechId) -> Vec<TechId> {
    let mut have = known_set(view);
    have.extend(queue.iter().copied());
    let mut out = queue.to_vec();
    let mut needed = research_path(&have, tech);
    while let Some(at) = needed
        .iter()
        .enumerate()
        .filter(|(_, t)| researchable_with(&have, **t))
        .min_by_key(|(_, t)| {
            let place = view.research.catalog.iter().position(|o| o.tech == **t);
            (option(view, **t).map(|o| (o.era, o.cost.total)), place)
        })
        .map(|(at, _)| at)
    {
        let next = needed.remove(at);
        have.insert(next);
        out.push(next);
    }
    out
}

/// `legalQueue`: the entries that may be researched in this order.
fn legal(view: &PlayerView, queue: impl IntoIterator<Item = TechId>) -> Vec<TechId> {
    let mut have = known_set(view);
    let mut kept = Vec::new();
    for tech in queue {
        if researchable_with(&have, tech) {
            have.insert(tech);
            kept.push(tech);
        }
    }
    kept
}

/// `researchNow`: `tech` and what it needs first, then the rest of the queue in its order.
fn research_now(view: &PlayerView, queue: &[TechId], tech: TechId) -> Vec<TechId> {
    let route = queue_through(view, &[], tech);
    let rest = queue.iter().copied().filter(|t| !route.contains(t));
    legal(view, route.iter().copied().chain(rest))
}

/// `removeFromQueue`: the queue without `tech`, nor any that needs it.
fn without(view: &PlayerView, queue: &[TechId], tech: TechId) -> Vec<TechId> {
    legal(view, queue.iter().copied().filter(|t| *t != tech))
}

/// Today's Science for the forecasts, with this turn's Treatise order applied (`withOrderedTreatise`).
struct Forecast<'a> {
    view: &'a PlayerView,
    science: i32,
    stored: i32,
    /// Science the running Treatise still needs, taken before research; None with none.
    owed: Option<i32>,
    last_turn: u32,
}

fn div_up(a: i32, b: i32) -> i32 {
    (a + b - 1) / b
}

impl<'a> Forecast<'a> {
    fn new(view: &'a PlayerView, orders: &[Order]) -> Self {
        let mut stored = view.research.progress;
        let mut owed = view
            .players
            .iter()
            .find(|p| p.id == view.me)
            .and_then(|p| p.treatise.as_ref())
            .map(|t| t.price as i32 - t.paid as i32);
        let ordered = age_cards(view, orders)
            .into_iter()
            .find(|c| c.status == Status::Queued)
            .and_then(|c| match c.price {
                Some(Price::Science { amount }) => Some(amount as i32),
                _ => None,
            });
        if let (None, Some(price)) = (owed, ordered) {
            let bank = stored.max(0);
            if bank >= price {
                stored = bank - price;
            } else {
                (stored, owed) = (0, Some(price - bank));
            }
        }
        Forecast {
            view,
            science: view.economy.science_per_turn.total,
            stored,
            owed,
            last_turn: view.turn_limit.unwrap_or(DEFAULT_TURN_LIMIT),
        }
    }

    /// `treatiseTurns`: how long the Treatise still takes all Science; 0 with none, None if it never fills.
    fn treatise_turns(&self) -> Option<i32> {
        match self.owed {
            None => Some(0),
            Some(owed) if self.stored >= owed => Some(1),
            Some(owed) => (self.science > 0).then(|| div_up(owed - self.stored, self.science)),
        }
    }

    /// `queueSchedule`: the turns from now until each is known, at most one a turn; None with no Science.
    fn schedule(&self, queue: &[TechId]) -> Vec<Option<i32>> {
        let floor = self.treatise_turns().map(|t| t + 1);
        // One a turn at the earliest: the last turn given, None once one never arrives.
        let mut last = Some(0);
        let mut sum = self.owed.unwrap_or(0) - self.stored;
        queue
            .iter()
            .map(|t| {
                sum += option(self.view, *t).map_or(0, |o| o.cost.total);
                let needed = match floor {
                    Some(floor) if sum <= 0 => Some(floor),
                    Some(floor) if self.science > 0 => Some(floor.max(div_up(sum, self.science))),
                    _ => None,
                };
                last = needed.zip(last).map(|(needed, last)| needed.max(last + 1));
                last
            })
            .collect()
    }

    fn ends_first(&self, turns: i32) -> bool {
        self.view.turn + turns.max(0) as u32 > self.last_turn
    }

    /// `arrivalText`: "done turn 24"; a turn after the last is never named.
    fn arrival(&self, turns: i32) -> String {
        if self.ends_first(turns) {
            "after the game ends".into()
        } else {
            format!("done turn {}", self.view.turn + turns.max(0) as u32)
        }
    }

    /// "5 turns · done turn 24", or only that the game ends first.
    fn both(&self, turns: i32) -> String {
        if self.ends_first(turns) {
            self.arrival(turns)
        } else {
            format!("{} · {}", turns_text(turns), self.arrival(turns))
        }
    }
}

const NO_SCIENCE: &str = "No Science yet";

fn turns_text(n: i32) -> String {
    match n {
        1 => "1 turn".into(),
        n => format!("{n} turns"),
    }
}

fn older_text(n: usize) -> Option<String> {
    match n {
        0 => None,
        1 => Some("1 older technology".into()),
        n => Some(format!("{n} older technologies")),
    }
}

fn names(techs: &[TechId]) -> String {
    let names: Vec<&str> = techs.iter().map(|t| tech_name(*t)).collect();
    names.join(", ")
}

/// `queuedWords`, for the second place and later.
fn queued_words(order: usize) -> String {
    const WORDS: [&str; 10] = [
        "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth",
        "tenth",
    ];
    match WORDS.get(order - 1) {
        Some(word) => format!("Queued {word}"),
        None => format!("Number {order} in the queue"),
    }
}

fn state_of(view: &PlayerView, queue: &[TechId], o: &TechOption) -> (TechState, Option<usize>) {
    if view.research.known.contains(&o.tech) {
        return (TechState::Known, None);
    }
    match queue.iter().position(|t| *t == o.tech) {
        Some(0) => (TechState::Researching, Some(1)),
        Some(n) => (TechState::Queued, Some(n + 1)),
        None if o.researchable => (TechState::Open, None),
        None => (TechState::Locked, None),
    }
}

fn card(f: &Forecast, queue: &[TechId], schedule: &[Option<i32>], o: &TechOption) -> TechCard {
    let (state, order) = state_of(f.view, queue, o);
    let (picture, gives) = tech_art(f.view, o.tech);
    let turns = match (state, order) {
        (TechState::Known | TechState::Locked, _) => None,
        (_, Some(n)) => Some(schedule[n - 1]),
        _ => Some(f.schedule(&[o.tech])[0]),
    };
    let needs = match o.missing_prerequisites.as_slice() {
        [] => older_text(o.missing_foundations.len()),
        missing => Some(names(missing)),
    };
    TechCard {
        tech: o.tech,
        name: tech_name(o.tech).into(),
        picture,
        state,
        order,
        cost: o.cost.total,
        when: turns.map(|turns| match turns {
            None => NO_SCIENCE.into(),
            Some(t) if order.is_some() || f.ends_first(t) => f.arrival(t),
            Some(t) => turns_text(t),
        }),
        gives,
        needs: needs
            .filter(|_| state == TechState::Locked)
            .map(|what| format!("Needs {what}")),
    }
}

/// What a unit, building or improvement adds, beside its name: "+2 Food", "Strength 30". Egypt has no Production and
/// the Inca no Gold, so neither is told of those.
fn unlock_note(u: &TechUnlock, faction: Faction) -> Option<String> {
    if u.unit_ranged > 0 {
        return Some(format!("Ranged strength {}", u.unit_ranged));
    }
    if u.unit_strength > 0 {
        return Some(format!("Strength {}", u.unit_strength));
    }
    let y = u.yields;
    let mut parts: Vec<String> = [
        (y.food, "Food", None),
        (y.production, "Production", Some(Faction::Egypt)),
        (y.gold, "Gold", Some(Faction::Inca)),
        (y.science, "Science", None),
    ]
    .into_iter()
    .filter(|(n, _, without)| *n > 0 && *without != Some(faction))
    .map(|(n, unit, _)| format!("+{n} {unit}"))
    .collect();
    if u.city_strength > 0 {
        parts.push(format!("+{} city strength", u.city_strength));
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

fn detail(
    f: &Forecast,
    queue: &[TechId],
    schedule: &[Option<i32>],
    tech: TechId,
) -> Option<TechDetail> {
    let view = f.view;
    let o = option(view, tech)?;
    let (state, order) = state_of(view, queue, o);
    let faction = view.faction_of(view.me);
    let or_none = |turns: Option<i32>, words: &dyn Fn(i32) -> String| {
        turns.map_or_else(|| NO_SCIENCE.to_string(), words)
    };
    let when = match (state, order) {
        (TechState::Known, _) => "You know this technology.".into(),
        (_, Some(1)) => format!("Researching now · {}", or_none(schedule[0], &|t| f.both(t))),
        (_, Some(n)) => format!(
            "{} · {}",
            queued_words(n),
            or_none(schedule[n - 1], &|t| f.arrival(t))
        ),
        _ => {
            // The date and the count beside it describe one route: this technology and all it needs.
            let route = queue_through(view, &[], tech);
            or_none(f.schedule(&route).last().copied().flatten(), &|t| {
                if f.ends_first(t) {
                    f.arrival(t)
                } else if route.len() == 1 {
                    format!("{} if started now", f.both(t))
                } else {
                    let others = route.len() - 1;
                    format!("{}, counting the {others} it needs", f.arrival(t))
                }
            })
        }
    };
    let play = !view.finished && state != TechState::Known;
    let queued = play && order.is_some();
    let left = without(view, queue, tech);
    let also: Vec<TechId> = queue
        .iter()
        .copied()
        .filter(|t| *t != tech && !left.contains(t))
        .collect();
    Some(TechDetail {
        tech,
        name: tech_name(tech).into(),
        picture: large(tech_art(view, tech).0),
        era: era_name(o.era),
        state,
        cost: o.cost.total,
        when,
        needs: o
            .missing_prerequisites
            .iter()
            .map(|t| Named {
                item: *t,
                name: tech_name(*t).into(),
            })
            .collect(),
        older: older_text(o.missing_foundations.len()),
        gives: benefits(&view.research.unlocks, tech, faction)
            .into_iter()
            .map(|b| Gift {
                note: b.unlock.and_then(|u| unlock_note(u, faction)),
                line: b.line,
                art: b.art,
            })
            .collect(),
        can_research: play && order.is_none(),
        can_queue: play && order.is_none() && !queue.is_empty(),
        can_go_first: queued && order != Some(1) && o.researchable,
        can_remove: queued,
        removes: (queued && !also.is_empty())
            .then(|| format!("Removing it also removes {}.", names(&also))),
    })
}

fn notes(f: &Forecast) -> Vec<String> {
    let mut out = Vec::new();
    if f.owed.is_some() {
        out.push(match f.treatise_turns() {
            None => "Your Treatise takes all Science. Research waits until it is paid.".into(),
            Some(n) => {
                let long = if n == 1 {
                    "this turn".into()
                } else {
                    format!("for {n} more turns")
                };
                let resumes = f.view.turn + n as u32;
                format!(
                    "Your Treatise takes all Science {long}. Research resumes on turn {resumes}."
                )
            }
        });
    }
    if f.science <= 0 {
        out.push("You make no Science. Your capital makes 2 a turn, and every city adds 1 for every 2 population.".into());
    }
    out
}

/// The page, from the view and the queue as planned this turn.
fn research_page(
    view: &PlayerView,
    orders: &[Order],
    queue: &[TechId],
    open: Option<TechId>,
    advised: Option<TechId>,
) -> ResearchPage {
    const NUMERALS: [&str; 9] = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX"];
    let f = Forecast::new(view, orders);
    let schedule = f.schedule(queue);
    let mut eras: Vec<EraList> = Vec::new();
    for (era, numeral) in (0..).zip(NUMERALS) {
        let techs: Vec<TechCard> = view
            .research
            .catalog
            .iter()
            .filter(|o| o.era == era && !view.research.skipped.contains(&o.tech))
            .map(|o| card(&f, queue, &schedule, o))
            .collect();
        eras.push(EraList {
            era,
            title: format!("{numeral} · {}", era_name(era)),
            known: techs.iter().filter(|t| t.state == TechState::Known).count(),
            total: techs.len(),
            open: techs
                .iter()
                .any(|t| !matches!(t.state, TechState::Known | TechState::Locked)),
            techs,
        });
    }
    let known = eras.iter().map(|e| e.known).sum();
    let total = eras.iter().map(|e| e.total).sum();
    let queued: Vec<TechCard> = queue
        .iter()
        .filter_map(|t| Some(card(&f, queue, &schedule, option(view, *t)?)))
        .collect();
    let now = queued.first().map(|c| Now {
        tech: c.tech,
        name: c.name.clone(),
        picture: large(c.picture.clone()),
        head: if f.owed.is_some() {
            "Paused"
        } else {
            "Researching now"
        },
        line: schedule[0].map_or_else(|| NO_SCIENCE.into(), |t| f.both(t)),
        stored: (f.stored - f.owed.unwrap_or(0)).clamp(0, c.cost),
        cost: c.cost,
    });
    let summary = match schedule.last() {
        None if known == total => "Every technology is known".into(),
        None => "Nothing queued".into(),
        Some(None) => format!("{} queued", queue.len()),
        Some(Some(t)) => format!("{} queued · {}", queue.len(), f.arrival(*t)),
    };
    ResearchPage {
        science: f.science,
        known,
        total,
        now,
        notes: notes(&f),
        queue: queued,
        summary,
        eras,
        advised,
        open: open.and_then(|t| detail(&f, queue, &schedule, t)),
    }
}

impl ClientSession {
    /// Answer a request of this page; false for any other.
    pub(super) fn research_call(&mut self, request: &str) -> Result<bool, String> {
        // A page put away opens again at its list.
        if self.picker != Some(Picker::Research) {
            self.tech_open = None;
        }
        let Ok(request) = serde_json::from_str::<ResearchRequest>(request) else {
            return Ok(false);
        };
        self.notice = None;
        let queue = self.plan.research_queue(&self.view.research);
        let next = match request {
            ResearchRequest::OpenTech { tech } => {
                self.picker = Some(Picker::Research);
                self.tap = None;
                self.tech_open = Some(tech);
                return Ok(true);
            }
            ResearchRequest::CloseTech => {
                self.tech_open = None;
                return Ok(true);
            }
            ResearchRequest::Research { tech } => research_now(&self.view, &queue, tech),
            ResearchRequest::QueueTech { tech } if queue.contains(&tech) => return Ok(true),
            ResearchRequest::QueueTech { tech } => queue_through(&self.view, &queue, tech),
            ResearchRequest::ResearchFirst { tech } => {
                let rest = queue.iter().copied().filter(|t| *t != tech);
                legal(&self.view, std::iter::once(tech).chain(rest))
            }
            ResearchRequest::RemoveTech { tech } => without(&self.view, &queue, tech),
        };
        self.edit_plan(|plan, view| plan.set_research_queue(next, &view.research))?;
        // The choice is made: back to the list, where the queue shows it.
        if self.notice.is_none() {
            self.tech_open = None;
        }
        Ok(true)
    }

    pub(super) fn research_snapshot(&self, advised: Option<TechId>) -> Option<ResearchPage> {
        (self.picker == Some(Picker::Research)).then(|| {
            research_page(
                &self.view,
                &self.plan.orders,
                &self.plan.research_queue(&self.view.research),
                self.tech_open,
                advised,
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{Snapshot, solo_setup};
    use serde_json::{Value, json};
    use std::path::Path;

    fn session(faction: Faction) -> ClientSession {
        let setup = solo_setup(7, faction);
        let mut s = ClientSession::new(&serde_json::to_string(&setup).unwrap()).unwrap();
        call(&mut s, json!({ "m": "plan_ahead", "on": false }));
        call(&mut s, json!({ "m": "open_research" }));
        s
    }

    fn call(s: &mut ClientSession, request: Value) -> Snapshot {
        s.call(&request.to_string()).unwrap()
    }

    fn page(s: &mut ClientSession, m: &str, tech: TechId) -> ResearchPage {
        let snap = call(s, json!({ "m": m, "tech": tech }));
        assert_eq!(snap.notice, None, "{m} {tech:?}");
        snap.research_page.expect("the page stays open")
    }

    fn queue(page: &ResearchPage) -> Vec<TechId> {
        page.queue.iter().map(|c| c.tech).collect()
    }

    /// Research puts a technology first and keeps the queue behind it; + Queue adds at the end.
    #[test]
    fn research_never_drops_the_queue() {
        let mut s = session(Faction::Switzerland);
        let first: Vec<TechId> = {
            let snap = call(&mut s, json!({ "m": "snapshot" }));
            let page = snap.research_page.unwrap();
            assert_eq!(
                (page.summary.as_str(), page.now.is_none()),
                ("Nothing queued", true)
            );
            page.choices().map(|c| c.tech).take(3).collect()
        };
        let [a, b, c] = first[..] else {
            panic!("three technologies are open: {first:?}")
        };
        assert!(!page(&mut s, "open_tech", a).open.unwrap().can_queue);
        let p = page(&mut s, "research", a);
        assert!(p.open.is_none(), "back to the list");
        assert!(page(&mut s, "open_tech", b).open.unwrap().can_queue);
        assert_eq!(queue(&page(&mut s, "queue_tech", b)), [a, b]);
        assert_eq!(queue(&page(&mut s, "research", c)), [c, a, b]);
        let open = page(&mut s, "open_tech", b).open.unwrap();
        assert!(open.can_go_first && open.can_remove && !open.can_research);
        assert!(
            open.when.starts_with("Queued third · done turn "),
            "{}",
            open.when
        );
        assert_eq!(queue(&page(&mut s, "research_first", b)), [b, c, a]);
        assert_eq!(queue(&page(&mut s, "remove_tech", c)), [b, a]);
        // The page closed and opened again is at its list, with the queue as it was left.
        page(&mut s, "open_tech", a);
        call(&mut s, json!({ "m": "close_picker" }));
        let p = call(&mut s, json!({ "m": "open_research" }))
            .research_page
            .unwrap();
        assert!(p.open.is_none());
        assert_eq!(queue(&p), [b, a]);
    }

    /// Every technology can be queued from the first turn: what it needs goes ahead of it, the engine takes the order,
    /// and removing one that others need takes those out too and says so.
    #[test]
    fn a_locked_technology_brings_what_it_needs() {
        let mut s = session(Faction::Switzerland);
        let snap = call(&mut s, json!({ "m": "snapshot" }));
        let all: Vec<TechCard> = snap
            .research_page
            .unwrap()
            .eras
            .into_iter()
            .flat_map(|e| e.techs)
            .collect();
        for t in all.iter().filter(|t| t.state == TechState::Locked) {
            assert!(t.needs.is_some(), "{}", t.name);
            let p = page(&mut s, "research", t.tech);
            assert!(p.queue.len() > 1);
            assert_eq!(p.queue.last().map(|c| c.tech), Some(t.tech));
            let first = p.queue[0].tech;
            let detail = page(&mut s, "open_tech", first).open.unwrap();
            let left = page(&mut s, "remove_tech", first);
            assert_eq!(
                detail.removes.is_some(),
                left.queue.len() + 1 < p.queue.len()
            );
            for c in left.queue {
                page(&mut s, "remove_tech", c.tech);
            }
        }
        let locked = all
            .iter()
            .rev()
            .find(|t| t.state == TechState::Locked)
            .unwrap();
        let open = page(&mut s, "open_tech", locked.tech).open.unwrap();
        assert!(open.when.contains("it needs") || open.when == "after the game ends");
        assert!(open.can_research);
    }

    /// The dates are the engine's own forecast of the queue it holds, and the first one comes true.
    #[test]
    fn the_dates_are_the_engines() {
        let mut s = session(Faction::Switzerland);
        let snap = call(&mut s, json!({ "m": "snapshot" }));
        let picks: Vec<TechId> = snap
            .research_page
            .unwrap()
            .choices()
            .map(|c| c.tech)
            .take(3)
            .collect();
        for t in &picks {
            page(&mut s, "queue_tech", *t);
        }
        call(&mut s, json!({ "m": "end_turn" }));
        let f = Forecast::new(&s.view, &[]);
        let engine: Vec<Option<i32>> = s.view.research.schedule.iter().map(|x| x.turns).collect();
        assert_eq!(engine.len(), 3);
        assert_eq!(f.schedule(&s.view.research.queue), engine);
    }

    /// A Treatise takes Science first, and no date is given without Science or after the last turn.
    #[test]
    fn what_holds_research_up_is_said() {
        let s = session(Faction::Switzerland);
        let mut view = s.view.clone();
        let tech = view.research.available[0].tech;
        let cost = view.research.available[0].cost.total;
        (view.economy.science_per_turn.total, view.research.progress) = (10, 0);
        let plain = Forecast::new(&view, &[]).schedule(&[tech])[0].unwrap();
        assert_eq!(plain, div_up(cost, 10));
        let me = view.me;
        let mut paying = view.clone();
        let p = paying.players.iter_mut().find(|p| p.id == me).unwrap();
        p.treatise = Some(legatum_core::objectives::Treatise {
            era: 1,
            price: 50,
            paid: 20,
        });
        let page = research_page(&paying, &[], &[tech], None, None);
        assert_eq!(page.now.unwrap().head, "Paused");
        assert_eq!(
            page.notes,
            [format!(
                "Your Treatise takes all Science for 3 more turns. Research resumes on turn {}.",
                view.turn + 3
            )]
        );
        assert_eq!(
            Forecast::new(&paying, &[]).schedule(&[tech]),
            [Some((plain + 3).max(4))]
        );
        view.turn_limit = Some(view.turn);
        let page = research_page(&view, &[], &[tech], None, None);
        assert_eq!(page.summary, "1 queued · after the game ends");
        view.economy.science_per_turn.total = 0;
        let page = research_page(&view, &[], &[tech], Some(tech), None);
        assert_eq!(page.now.unwrap().line, "No Science yet");
        assert_eq!(page.notes.len(), 1);
    }

    /// Every benefit is pictured by a file the app carries, and the large slots' files are there too.
    #[test]
    fn every_painting_is_in_the_app() {
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src/assets");
        let mut missing = std::collections::BTreeSet::new();
        let mut has = |art: &str| {
            if !assets.join(art).is_file() {
                missing.insert(art.to_string());
            }
        };
        for faction in Faction::ALL {
            let s = session(faction);
            for tech in TechId::ALL {
                let page = research_page(&s.view, &[], &[], Some(tech), None);
                let open = page.open.unwrap();
                open.picture.art.iter().for_each(|a| has(a));
                open.gives
                    .iter()
                    .filter_map(|g| g.art.as_ref())
                    .for_each(|a| has(a));
            }
        }
        assert!(missing.is_empty(), "not painted: {missing:?}");
        let script = include_str!("../../../tools/release/app-dist.sh");
        for kind in ["improvement", "project", "effect"] {
            assert!(script.contains(&format!("unlocks/{kind}-*-256.png")));
        }
    }
}
