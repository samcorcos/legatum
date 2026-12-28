//! This turn on the native screens (#2731), as the web phone's `sheets/ThisTurnSheet.tsx`: what still needs you with
//! its picture, what is worth a look (a city under attack, wounded units beside enemies, an Age card to pay), and
//! every order given, each with its ×. And Undo for a few seconds after an order the map draws no mark for. A child
//! module of the session, like `this_turn.rs`.

use super::economy::{StripRow, queued_row};
use super::{ClientSession, Page};
use crate::art::{Picture, unit_picture};
use crate::moments::teams_named;
use legatum_client::advisor::can_fortify;
use legatum_client::alarms::{AlarmKind, city_alarms};
use legatum_client::deals::thousands;
use legatum_client::diplomacy::{treaty_name, unmet_team};
use legatum_client::pickers::{item_name, unit_name};
use legatum_client::plan::{Decision, units_needing_orders};
use legatum_client::rel::relation_with;
use legatum_client::report::{cap, with_the};
use legatum_client::supply::place_name;
use legatum_core::diplomacy::{Agreement, RelationState, TreatyKind};
use legatum_core::view::UnitView;
use legatum_core::{CityId, Faction, Hex, Order, TeamId, UnitId};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The web's `WOUNDED_HP`: a unit below it beside an enemy is worth a look.
const WOUNDED_HP: i32 = 50;

/// The last order given or taken back, while it can be undone.
pub struct Undo {
    id: u64,
    turn: u32,
    text: String,
    before: Vec<Order>,
    after: Vec<Order>,
}

#[derive(Default)]
pub struct TurnListUi {
    undo: Option<Undo>,
    count: u64,
    listed: Option<Listed>,
}

/// What the open list shows. Its rows stay where they are until it closes, whatever a × does, so no row moves under a
/// thumb.
#[derive(Clone)]
struct Listed {
    turn: u32,
    /// The decisions left when it opened (`decision_id`), what the turn button goes to first.
    needs: Vec<String>,
    look: Vec<TurnRow>,
    orders: Vec<Slot>,
}

/// An order's place in the list.
#[derive(Clone)]
struct Slot {
    row: StripRow,
    /// Its place in the plan, for Put back.
    at: usize,
    cancelled: bool,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "m", rename_all = "snake_case")]
enum TurnListRequest {
    /// The turn number: this turn's list.
    OpenThisTurn,
    /// A row that needs you: what Next would open for it (`decision_id`).
    OpenDecision { decision: String },
    /// The × of a row: take back these orders (`economy::queued_row`). The orders themselves, so it never takes back
    /// another and a second tap does nothing.
    CancelGiven { orders: String },
    /// Give the orders of a cancelled row again.
    PutBack { orders: String },
    /// Take back the last order (its notice's id).
    Undo { id: u64 },
}

/// One row: its picture, a bold name with a few words after it, and a second line.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TurnRow {
    /// What it stands for, so the row stays itself while others come and go.
    pub id: String,
    pub picture: Picture,
    pub alarm: bool,
    pub subject: String,
    pub rest: Option<String>,
    pub sub: Option<String>,
    /// What a tap sends, and the place it takes the map to.
    pub go: Value,
    pub pos: Option<Hex>,
}

#[derive(Debug, Serialize)]
pub struct TurnListPage {
    pub title: String,
    /// "3 need you", "Nothing needs you", or online "You are Ready".
    pub kicker: String,
    /// The decisions left, what the turn button goes to first.
    pub needs: Vec<TurnRow>,
    pub look: Vec<TurnRow>,
    /// Decisions that came up while the list was open (a unit whose order was cancelled), under everything else.
    pub also: Vec<TurnRow>,
    /// "12 orders given" and each one.
    pub given: Option<String>,
    pub orders: Vec<StripRow>,
}

/// The notice after an order: what was done, with Undo.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UndoNotice {
    pub id: u64,
    pub text: String,
}

#[derive(Debug, Serialize)]
pub struct TurnListSnapshot {
    pub page: Option<TurnListPage>,
    pub undo: Option<UndoNotice>,
}

fn icon(name: &str) -> Picture {
    Picture {
        art: None,
        icon: name.into(),
    }
}

/// A decision's name in requests: itself, as JSON text.
fn decision_id(decision: &Decision) -> String {
    serde_json::to_string(decision).unwrap_or_default()
}

/// An order's words. `marked` when the map already draws it (a move's route, a shot's target).
struct Told {
    title: String,
    line: String,
    open: Option<Value>,
    marked: bool,
}

/// A row given this turn, and whether the map draws it.
struct Given {
    row: StripRow,
    marked: bool,
}

impl Slot {
    /// Its row in the list: once cancelled, it says so and offers to give the order again.
    fn shown(self) -> StripRow {
        if !self.cancelled {
            return self.row;
        }
        StripRow {
            line: Some("Cancelled".into()),
            open: None,
            cancel: None,
            cancel_label: None,
            put_back: Some(json!({ "m": "put_back", "orders": self.row.id })),
            ..self.row
        }
    }
}

impl ClientSession {
    /// A This turn request, answered here; false for any other.
    pub(super) fn turn_list_call(&mut self, request: &str) -> Result<bool, String> {
        let Ok(request) = serde_json::from_str::<TurnListRequest>(request) else {
            return Ok(false);
        };
        self.notice = None;
        match request {
            TurnListRequest::OpenThisTurn => self.open_list(Page::ThisTurn),
            TurnListRequest::OpenDecision { decision: id } => {
                self.close_page();
                match self.decisions().into_iter().find(|d| decision_id(d) == id) {
                    Some(decision) => self.open_decision(&decision),
                    None => self.notice = Some("That no longer needs you.".into()),
                }
            }
            TurnListRequest::CancelGiven { orders } => {
                let given: Vec<Order> = serde_json::from_str(&orders).map_err(|e| e.to_string())?;
                self.edit_plan(|plan, _| {
                    for order in &given {
                        if let Some(i) = plan.orders.iter().position(|o| o == order) {
                            plan.orders.remove(i);
                        }
                    }
                })?;
            }
            TurnListRequest::PutBack { orders } => {
                let given: Vec<Order> = serde_json::from_str(&orders).map_err(|e| e.to_string())?;
                let slot = self.turn_list.listed.as_ref().and_then(|l| {
                    l.orders
                        .iter()
                        .find(|s| s.cancelled && s.row.given == given)
                });
                if let Some(at) = slot.map(|s| s.at) {
                    self.edit_plan(|plan, _| {
                        let at = at.min(plan.orders.len());
                        plan.orders.splice(at..at, given);
                    })?;
                }
            }
            TurnListRequest::Undo { id } => {
                if let Some(undo) = self.turn_list.undo.take_if(|u| u.id == id)
                    && undo.turn == self.view.turn
                    && undo.after == self.plan.orders
                {
                    self.edit_plan(|plan, _| plan.orders = undo.before)?;
                    self.tap = None;
                }
            }
        }
        Ok(true)
    }

    /// After a request: when it gave, changed or took back an order the map draws no mark for, that can be undone
    /// (the web's `answerDecision` notice, here for every such order).
    pub(super) fn note_orders(&mut self, turn: u32, before: Vec<Order>, request: &str) {
        if self.view.turn != turn || self.view.finished {
            self.turn_list.undo = None;
            return;
        }
        if before == self.plan.orders {
            return;
        }
        self.turn_list.undo = None;
        if matches!(
            serde_json::from_str(request),
            Ok(TurnListRequest::Undo { .. })
        ) {
            return;
        }
        let after = self.given();
        let now = std::mem::replace(&mut self.plan.orders, before);
        let was = self.given();
        let before = std::mem::replace(&mut self.plan.orders, now);
        // The orders themselves are compared, one for one: two units can be told the same thing in the same words.
        let mut fresh: Vec<&Given> = after.iter().collect();
        let mut gone: Vec<&Given> = Vec::new();
        for g in &was {
            match fresh.iter().position(|f| f.row.given == g.row.given) {
                Some(i) => drop(fresh.remove(i)),
                None => gone.push(g),
            }
        }
        let words = |g: &&Given| match &g.row.line {
            Some(line) => format!("{}: {line}", g.row.title),
            None => g.row.title.clone(),
        };
        // What is new says it; with nothing new, what is gone.
        let text = if fresh.is_empty() {
            let gone = gone.iter().find(|g| !g.marked);
            gone.map(|g| format!("Cancelled. {}", words(g)))
        } else {
            fresh.iter().find(|g| !g.marked).map(words)
        };
        if let Some(text) = text {
            self.turn_list.count += 1;
            self.turn_list.undo = Some(Undo {
                id: self.turn_list.count,
                turn,
                text,
                before,
                after: self.plan.orders.clone(),
            });
        }
    }

    pub(super) fn turn_list_snapshot(&self, decisions: &[Decision]) -> TurnListSnapshot {
        TurnListSnapshot {
            page: (self.page == Some(Page::ThisTurn)).then(|| self.turn_list_page(decisions)),
            undo: self
                .turn_list
                .undo
                .as_ref()
                .filter(|u| u.turn == self.view.turn && u.after == self.plan.orders)
                .map(|u| UndoNotice {
                    id: u.id,
                    text: u.text.clone(),
                }),
        }
    }

    /// The list as it opens.
    fn list_now(&self) -> Listed {
        let decisions = self.decisions();
        let next = self.next_of(&decisions).map(decision_id);
        let mut needs: Vec<String> = decisions.iter().map(decision_id).collect();
        // Stable, so the others keep Next's order.
        needs.sort_by_key(|id| Some(id) != next.as_ref());
        let given = self.given();
        Listed {
            turn: self.view.turn,
            needs,
            look: self.look_rows(),
            orders: given.into_iter().map(|g| self.slot(g.row)).collect(),
        }
    }

    fn slot(&self, row: StripRow) -> Slot {
        let first = |o: &Order| row.given.first() == Some(o);
        Slot {
            at: self.plan.orders.iter().position(first).unwrap_or(0),
            cancelled: false,
            row,
        }
    }

    /// After a request: the open list keeps its rows. A cancelled order's row stays, and says so.
    pub(super) fn keep_list(&mut self) {
        if self.page != Some(Page::ThisTurn) {
            self.turn_list.listed = None;
            return;
        }
        let Some(mut list) = self
            .turn_list
            .listed
            .take()
            .filter(|l| l.turn == self.view.turn)
        else {
            self.turn_list.listed = Some(self.list_now());
            return;
        };
        let mut given = self.given();
        for slot in &mut list.orders {
            match given.iter().position(|g| g.row.given == slot.row.given) {
                Some(i) => *slot = self.slot(given.remove(i).row),
                None => slot.cancelled = true,
            }
        }
        list.orders
            .extend(given.into_iter().map(|g| self.slot(g.row)));
        self.turn_list.listed = Some(list);
    }

    fn turn_list_page(&self, decisions: &[Decision]) -> TurnListPage {
        let list = self.turn_list.listed.clone();
        let list = list.unwrap_or_else(|| self.list_now());
        let mut left: Vec<(String, &Decision)> =
            decisions.iter().map(|d| (decision_id(d), d)).collect();
        let mut needs = Vec::new();
        for id in &list.needs {
            if let Some(i) = left.iter().position(|(d, _)| d == id) {
                needs.push(self.need_row(left.remove(i).1));
            }
        }
        let given = list.orders.iter().filter(|s| !s.cancelled).count();
        TurnListPage {
            title: "This turn".into(),
            kicker: match decisions.len() {
                _ if self.online.as_ref().is_some_and(|r| r.ready) => "You are Ready".into(),
                0 => "Nothing needs you".into(),
                1 => "1 needs you".into(),
                n => format!("{n} need you"),
            },
            needs,
            look: list.look,
            also: left.iter().map(|(_, d)| self.need_row(d)).collect(),
            given: (!list.orders.is_empty()).then(|| match given {
                1 => "1 order given".into(),
                n => format!("{n} orders given"),
            }),
            orders: list.orders.into_iter().map(Slot::shown).collect(),
        }
    }

    /// "In Bern", "2 tiles NE of Bern" (TS `where`).
    fn place(&self, at: Hex) -> Option<String> {
        let name = place_name(&self.view, at)?;
        Some(if self.view.cities.iter().any(|c| c.pos == at) {
            format!("In {name}")
        } else {
            name
        })
    }

    fn city_called(&self, id: CityId) -> String {
        self.view
            .cities
            .iter()
            .find(|c| c.id == id)
            .map_or_else(|| "Your city".into(), |c| c.name.clone())
    }

    /// A unit's own name, or its kind's.
    fn unit_called(&self, u: &UnitView) -> String {
        u.name
            .clone()
            .unwrap_or_else(|| unit_name(&self.view, u.owner, u.kind).into())
    }

    /// One decision left (TS `decisionRow`). Every decision has a row, so the list and the count agree.
    fn need_row(&self, decision: &Decision) -> TurnRow {
        let view = &self.view;
        let faction = view.faction_of(view.me);
        let row = |picture: Picture, subject: String, rest: &str, sub: Option<String>| TurnRow {
            id: decision_id(decision),
            picture,
            alarm: false,
            subject,
            rest: (!rest.is_empty()).then(|| rest.into()),
            sub,
            go: json!({ "m": "open_decision", "decision": decision_id(decision) }),
            pos: None,
        };
        let words = |label: &str| row(icon("milestone-six-techs"), label.into(), "", None);
        match decision {
            Decision::Diplomacy {
                id,
                team,
                empire,
                what,
                ..
            } => {
                let offer = view.diplomacy.proposals.iter().find(|p| p.id == *id);
                let call = view.diplomacy.calls.iter().find(|c| c.id == *id);
                let sub = match (offer, call) {
                    (_, Some(c)) => format!(
                        "Against {} · answer by turn {}",
                        with_the(&teams_named(view, &[c.target])),
                        c.respond_by
                    ),
                    (Some(p), None) => format!("{what} · answer by turn {}", p.respond_by),
                    (None, None) => what.clone(),
                };
                row(
                    super::this_turn::seal(view, *team),
                    empire.clone(),
                    "",
                    Some(sub),
                )
            }
            Decision::Unit { id, label } => {
                let Some(u) = view.units.iter().find(|u| u.id == *id) else {
                    return words(label);
                };
                TurnRow {
                    pos: Some(u.pos),
                    ..row(
                        unit_picture(u.kind, faction),
                        self.unit_called(u),
                        "needs orders",
                        self.place(u.pos),
                    )
                }
            }
            Decision::Promotion { id, label } => {
                let Some(u) = view.units.iter().find(|u| u.id == *id) else {
                    return words(label);
                };
                // One row for a unit that needs orders too, as on the web.
                let waits = units_needing_orders(view, &self.plan.orders)
                    .iter()
                    .any(|w| w.id == *id);
                let parts = [waits.then(|| "Needs orders".to_string()), self.place(u.pos)];
                let sub = parts.into_iter().flatten().collect::<Vec<_>>().join(" · ");
                TurnRow {
                    pos: Some(u.pos),
                    ..row(
                        unit_picture(u.kind, faction),
                        self.unit_called(u),
                        "can be promoted",
                        (!sub.is_empty()).then_some(sub),
                    )
                }
            }
            Decision::Air { id, label } => {
                let Some(a) = view.aircraft.iter().find(|a| a.id == *id) else {
                    return words(label);
                };
                row(
                    unit_picture(a.kind, faction),
                    self.plane_called(*id),
                    "needs orders",
                    Some(format!("Based in {}", self.city_called(a.city))),
                )
            }
            Decision::City { id, label } => {
                let Some(c) = view.cities.iter().find(|c| c.id == *id) else {
                    return words(label);
                };
                let waste = c.detail.as_ref().map_or(0, |d| d.idle_production_waste);
                TurnRow {
                    pos: Some(c.pos),
                    ..row(
                        icon("building-foundry"),
                        c.name.clone(),
                        "has nothing to build",
                        Some(if waste > 0 {
                            format!("{waste} Production wasted next turn")
                        } else {
                            "Choose what it builds".into()
                        }),
                    )
                }
            }
            Decision::Research { .. } => row(
                icon("milestone-six-techs"),
                "Research".into(),
                "needs a choice",
                Some("Choose what to research".into()),
            ),
            Decision::FreeTechs { label } => words(label),
        }
    }

    /// What asks for no order but should be seen: cities in danger, a treasury running out, wounded units beside
    /// enemies, and an Age card that can be paid.
    fn look_rows(&self) -> Vec<TurnRow> {
        let view = &self.view;
        if view.finished {
            return Vec::new();
        }
        let faction = view.faction_of(view.me);
        let mut rows = Vec::new();
        let mut alarms = city_alarms(view);
        alarms.sort_by_key(|a| a.kind != AlarmKind::Attack);
        for a in alarms {
            rows.push(TurnRow {
                id: format!("alarm {}", a.city.0),
                picture: icon("ui-alert"),
                alarm: true,
                subject: self.city_called(a.city),
                rest: Some(
                    if a.kind == AlarmKind::Attack {
                        "is under attack"
                    } else {
                        "has an army closing in"
                    }
                    .into(),
                ),
                sub: None,
                go: json!({ "m": "close_page" }),
                pos: Some(a.at),
            });
        }
        if let Some(b) = &view.economy.bankruptcy
            && b.gold.total < 0
        {
            rows.push(TurnRow {
                id: "gold".into(),
                picture: icon("ui-alert"),
                alarm: true,
                subject: "Out of Gold".into(),
                rest: Some("next turn".into()),
                sub: b
                    .disband
                    .as_ref()
                    .map(|d| format!("You lose one {}", unit_name(view, view.me, d.kind))),
                go: json!({ "m": "open_gold" }),
                pos: None,
            });
        }
        let threat = |owner| {
            legatum_client::rel::at_war(view, owner)
                && !(owner == legatum_core::PlayerId::BARBARIAN && faction == Faction::Celts)
        };
        let mut wounded: Vec<&UnitView> = view
            .units
            .iter()
            .filter(|u| {
                u.owner == view.me
                    && u.military
                    && u.hp < WOUNDED_HP
                    && view
                        .units
                        .iter()
                        .any(|e| e.military && e.pos.distance(u.pos) == 1 && threat(e.owner))
            })
            .collect();
        wounded.sort_by_key(|u| (u.hp, u.id));
        for u in wounded {
            rows.push(TurnRow {
                id: format!("hurt {}", u.id.0),
                picture: unit_picture(u.kind, faction),
                alarm: false,
                subject: self.unit_called(u),
                rest: Some("is hurt next to enemies".into()),
                sub: Some(match self.place(u.pos) {
                    Some(place) => format!("{} health · {place}", u.hp),
                    None => format!("{} health", u.hp),
                }),
                go: json!({ "m": "select_unit", "unit": u.id }),
                pos: Some(u.pos),
            });
        }
        if let Some(card) = super::team::race_card(view, &self.plan.orders).filter(|c| !c.queued) {
            rows.push(TurnRow {
                id: "age card".into(),
                picture: icon("vp"),
                alarm: false,
                subject: format!("+{} VP available", card.vp),
                rest: None,
                sub: Some(card.line),
                go: json!({ "m": "open_age_pay", "era": card.era }),
                pos: None,
            });
        }
        rows
    }

    /// Every order given this turn: what is bought, promoted and set for the turn's end (`economy::queued_traces`),
    /// then the rest (moves, shots, builds, research, diplomacy).
    fn given(&self) -> Vec<Given> {
        let mut rows: Vec<Given> = self
            .queued_traces()
            .into_iter()
            .map(|row| Given { row, marked: false })
            .collect();
        for order in &self.plan.orders {
            let Some(told) = self.tell(order) else {
                continue;
            };
            let label = format!("Cancel: {}, {}", told.title, told.line);
            rows.push(Given {
                marked: told.marked,
                row: StripRow {
                    line: Some(told.line),
                    ..queued_row(told.title, told.open, vec![order.clone()], label)
                },
            });
        }
        for g in &mut rows {
            g.row.pos = g.row.open.as_ref().and_then(|open| self.place_of(open));
        }
        rows
    }

    /// Where the unit, aircraft or city is that a row opens.
    fn place_of(&self, open: &Value) -> Option<Hex> {
        let id = |key: &str| open[key].as_u64().map(|n| n as u32);
        let city = |id: CityId| self.view.cities.iter().find(|c| c.id == id).map(|c| c.pos);
        if let Some(unit) = id("unit") {
            return self.own_unit(UnitId(unit)).map(|u| u.pos);
        }
        if let Some(plane) = id("plane") {
            let a = self.view.aircraft.iter().find(|a| a.id == UnitId(plane))?;
            return city(a.city);
        }
        city(CityId(id("city")?))
    }

    fn plane_called(&self, id: UnitId) -> String {
        self.view.aircraft.iter().find(|a| a.id == id).map_or_else(
            || "Aircraft".into(),
            |a| {
                a.name
                    .clone()
                    .unwrap_or_else(|| unit_name(&self.view, a.owner, a.kind).into())
            },
        )
    }

    /// What stands on a target: its city, whose unit, else where it is (TS `describeOrder`'s `target`).
    fn target(&self, at: Hex) -> String {
        let view = &self.view;
        if let Some(c) = view.cities.iter().find(|c| c.pos == at) {
            return c.name.clone();
        }
        if let Some(u) = view
            .units
            .iter()
            .find(|u| u.pos == at && u.owner != view.me)
        {
            let kind = unit_name(view, u.owner, u.kind);
            if u.owner == legatum_core::PlayerId::BARBARIAN {
                return format!("a Barbarian {kind}");
            }
            return format!(
                "{} {kind}",
                legatum_client::founding::empire_of_player(view, u.owner)
            );
        }
        place_name(view, at).unwrap_or_else(|| "a far tile".into())
    }

    /// Whom a move to `at` attacks (TS `attackTargetName`): a soldier's, onto a city or unit in sight whose owner it is
    /// at War with, one of a War declared this turn too. Any other move only goes there.
    fn attacked(&self, mover: UnitId, at: Hex) -> Option<String> {
        let view = &*self.planning_view();
        self.own_unit(mover).filter(|u| u.military)?;
        let foe = |owner| legatum_client::rel::at_war(view, owner);
        let city = view
            .cities
            .iter()
            .any(|c| c.pos == at && c.visible && foe(c.owner));
        let unit = view.units.iter().any(|u| u.pos == at && foe(u.owner));
        (city || unit).then(|| self.target(at))
    }

    /// The Gold a diplomatic order costs, " · 40 Gold" (TS `diplomaticCost`); nothing when it is free.
    fn price(&self, order: &Order) -> String {
        use Order::{DeclareWar, ProposeTreaty, RespondToProposal};
        let same = |a: &Order| match (a, order) {
            (ProposeTreaty { to, kind, .. }, ProposeTreaty { to: t, kind: k, .. }) => {
                to == t && kind == k
            }
            (DeclareWar { against, .. }, DeclareWar { against: b, .. }) => against == b,
            (
                RespondToProposal {
                    proposal, accept, ..
                },
                RespondToProposal {
                    proposal: p,
                    accept: a,
                    ..
                },
            ) => proposal == p && accept == a,
            _ => a == order,
        };
        let actions = &self.view.diplomacy.actions;
        match actions
            .iter()
            .find(|a| same(&a.order))
            .map_or(0, |a| a.cost)
        {
            0 => String::new(),
            cost => format!(" · {} Gold", thousands(cost)),
        }
    }

    /// An order that `queued_traces` has no row for, in words (TS `describeOrder`). Every kind is named here, so a new
    /// one asks which list it is in.
    fn tell(&self, order: &Order) -> Option<Told> {
        let view = &self.view;
        let faction = Some(view.faction_of(view.me));
        let unit = |id: UnitId, line: String, marked: bool| {
            let u = self.own_unit(id)?;
            Some(Told {
                title: self.unit_called(u),
                line,
                open: Some(json!({ "m": "select_unit", "unit": id })),
                marked,
            })
        };
        let plane = |id: UnitId, line: String| {
            Some(Told {
                title: self.plane_called(id),
                line,
                open: Some(json!({ "m": "open_air", "plane": id })),
                marked: !matches!(order, Order::AirHeal { .. }),
            })
        };
        let city = |id: CityId, line: String| {
            Some(Told {
                title: self.city_called(id),
                line,
                open: Some(json!({ "m": "select_city", "city": id })),
                marked: false,
            })
        };
        let plain = |title: &str, line: String| {
            Some(Told {
                title: title.into(),
                line,
                open: None,
                marked: false,
            })
        };
        let empire = |team: TeamId, line: String| {
            // An empire not met yet has no page (a coalition can be against one).
            let met = !unmet_team(view, team);
            Some(Told {
                title: cap(&teams_named(view, &[team])),
                line,
                open: met.then(|| json!({ "m": "open_empire", "team": team })),
                marked: false,
            })
        };
        let names = |items: Vec<String>| items.join(", then ");
        let next = view.turn + 1;
        match order {
            Order::MoveUnit { unit: id, to } | Order::MoveUnitPath { unit: id, to, .. } => {
                let line = match self.attacked(*id, *to) {
                    Some(target) => format!("Attacks {target}"),
                    None => {
                        let city = view.cities.iter().find(|c| c.pos == *to);
                        let place = city
                            .map(|c| c.name.clone())
                            .or_else(|| place_name(view, *to));
                        format!("Moves to {}", place.unwrap_or_else(|| "a far tile".into()))
                    }
                };
                unit(*id, line, true)
            }
            Order::RangedAttack { unit: id, target } => {
                unit(*id, format!("Fires on {}", self.target(*target)), true)
            }
            Order::FoundCity { unit: id } => unit(*id, "Founds a city at turn end".into(), false),
            Order::SkipUnit { unit: id } => unit(*id, "Skips this turn".into(), false),
            Order::SleepUnit {
                unit: id,
                until_healed: false,
            } => {
                let line = if self.own_unit(*id).is_some_and(|u| can_fortify(view, u)) {
                    "Fortified until you wake it"
                } else {
                    "Sleeping until you wake it"
                };
                unit(*id, line.into(), false)
            }
            Order::SetCampaign { unit: id, city: at } => unit(
                *id,
                match at {
                    Some(c) => format!("Joins the campaign on {}", self.city_called(*c)),
                    None => "Leaves its campaign".into(),
                },
                false,
            ),
            Order::SetCampaignMaintain {
                city: target,
                maintain,
                ..
            } => city(
                *target,
                if *maintain {
                    "Maintains campaign force"
                } else {
                    "Stops maintaining campaign force"
                }
                .into(),
            ),
            Order::Raze { city: id, razing } => city(
                *id,
                if *razing {
                    "Starts razing at turn end"
                } else {
                    "Stops razing at turn end"
                }
                .into(),
            ),
            Order::PursueMission {
                city: Some(id),
                chapter,
                route,
            } => {
                let faction = self.view.players.iter().find(|p| p.id == self.view.me);
                let name = faction
                    .zip(legatum_core::missions::Slot::new(*chapter, *route))
                    .map_or("a mission".into(), |(p, slot)| {
                        format!("the mission “{}”", slot.mission(p.faction).name)
                    });
                city(*id, format!("Begins {name}"))
            }
            Order::PursueMission { city: None, .. } => None,
            Order::SetProvinceSeat { city: id, active } => city(
                *id,
                if *active {
                    "Designates provincial Seat"
                } else {
                    "Retires provincial Seat"
                }
                .into(),
            ),
            Order::SetProvinceProgramme { seat, programme } => {
                city(*seat, format!("Sets province programme to {programme:?}"))
            }
            Order::SetCityProvinceOverride { city: id, manual } => city(
                *id,
                if *manual {
                    "Enables manual city production override"
                } else {
                    "Returns city to provincial coordination"
                }
                .into(),
            ),
            Order::SetCityDisposition {
                city: id,
                disposition,
            } => city(*id, format!("Sets conquest disposition to {disposition:?}")),
            Order::SetProduction { city: id, item } => {
                city(*id, format!("Builds {}", item_name(item, faction)))
            }
            Order::SetProductionQueue { city: id, queue } => city(
                *id,
                if queue.is_empty() {
                    "Builds nothing after this".into()
                } else {
                    format!(
                        "Next builds {}",
                        names(
                            queue
                                .iter()
                                .map(|i| item_name(i, faction).to_string())
                                .collect()
                        )
                    )
                },
            ),
            Order::SetCityAutomation {
                city: id, focus, ..
            } => city(
                *id,
                if focus.is_some() {
                    "Chooses its own builds"
                } else {
                    "Waits for you to choose its builds"
                }
                .into(),
            ),
            Order::SetResearch { tech } => {
                plain("Research", legatum_core::data::tech_name(*tech).into())
            }
            Order::SetResearchQueue { techs } if techs.is_empty() => {
                plain("Research", "Nothing chosen".into())
            }
            Order::SetResearchQueue { techs } => plain(
                "Research",
                names(
                    techs
                        .iter()
                        .map(|t| legatum_core::data::tech_name(*t).to_string())
                        .collect(),
                ),
            ),
            Order::SetResearchGoal { tech } => plain(
                "Research goal",
                tech.map_or("None".into(), |t| legatum_core::data::tech_name(t).into()),
            ),
            Order::SetScienceConversion { to } => {
                plain("Science", format!("Turns into {to:?} from now on"))
            }
            // Diplomacy as the web says it (TS `describeOrder`), after the empire's name.
            Order::DeclareWar { against, .. } => empire(
                *against,
                if relation_with(view, *against) == Some(RelationState::Alliance) {
                    format!(
                        "Declare War on your ally{} · betrayal · begins turn {next}",
                        self.price(order)
                    )
                } else {
                    "Declare War · begins this turn".into()
                },
            ),
            Order::ProposeTreaty { to, kind, .. } => {
                let offer = match kind {
                    TreatyKind::Alliance => "an Alliance",
                    kind => treaty_name(*kind),
                };
                let terms = crate::rivals::deal_terms(order);
                empire(
                    *to,
                    format!(
                        "Offer {offer}{terms}{} · arrives turn {next}",
                        self.price(order)
                    ),
                )
            }
            Order::BreakTreaty { with, agreement } => empire(
                *with,
                if *agreement == Agreement::Security {
                    format!("Leave the Alliance{} · ends turn {next}", self.price(order))
                } else {
                    format!("Close borders · ends turn {next}")
                },
            ),
            Order::RespondToProposal {
                proposal, accept, ..
            } => {
                if let Some(c) = view.diplomacy.calls.iter().find(|c| c.id == *proposal) {
                    let target = with_the(&teams_named(view, &[c.target]));
                    let lapse = crate::rivals::join_lapse(view, &self.plan.orders, c);
                    return empire(
                        c.ally,
                        if let (true, Some((why, _))) = (*accept, lapse) {
                            format!("Join their war on {target} · won't happen, {why}")
                        } else if *accept {
                            format!("Join their war on {target} · at War from turn {next}")
                        } else {
                            format!("Decline their call to arms against {target}")
                        },
                    );
                }
                let mut offers = view.diplomacy.proposals.iter();
                let p = offers.find(|p| p.id == *proposal)?;
                let verb = if *accept { "Accept" } else { "Decline" };
                empire(
                    p.from,
                    format!("{verb} {} offer{}", treaty_name(p.kind), self.price(order)),
                )
            }
            Order::WithdrawProposal { proposal } => {
                let mut offers = view.diplomacy.proposals.iter();
                let p = offers.find(|p| p.id == *proposal)?;
                empire(p.to, format!("Withdraw {} offer", treaty_name(p.kind)))
            }
            Order::Coalition { against, join } => empire(
                *against,
                if *join {
                    "Join the coalition against them"
                } else {
                    "Leave the coalition against them"
                }
                .into(),
            ),
            Order::AirStrike { plane: id, target } => {
                plane(*id, format!("Strikes {}", self.target(*target)))
            }
            Order::AirHeal { plane: id } => plane(*id, "Healing this turn".into()),
            Order::AirRecon { plane: id, target } => {
                plane(*id, format!("Scouts {}", self.target(*target)))
            }
            Order::Rebase { plane: id, to } => {
                plane(*id, format!("Moves to {}", self.city_called(*to)))
            }
            // `queued_traces` has these.
            Order::SleepUnit {
                until_healed: true, ..
            }
            | Order::SetAutomation { .. }
            | Order::SetAutoFire { .. }
            | Order::DisbandUnit { .. }
            | Order::UpgradeUnit { .. }
            | Order::UpgradeSiege { .. }
            | Order::RemoveSiege { .. }
            | Order::PromoteUnit { .. }
            | Order::RenameUnit { .. }
            | Order::Pillage { .. }
            | Order::UpgradeAircraft { .. }
            | Order::BuyItem { .. }
            | Order::BuyTile { .. }
            | Order::BuyCity { .. }
            | Order::GiveGold { .. }
            | Order::Action { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_core::diplomacy::{DiplomaticAction, PeaceProposal, ProposalId, WarCall};
    use legatum_core::{Faction, UnitKind};

    fn load(name: &str) -> ClientSession {
        let path = format!("../wasm/tests/fixtures/saves/{name}.current.legatum");
        ClientSession::load(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    fn line(s: &ClientSession, order: Order) -> String {
        s.tell(&order).unwrap().line
    }

    fn order(value: Value) -> Order {
        serde_json::from_value(value).unwrap()
    }

    /// Two empires met, renamed so their names' grammar is known, at `state` with you.
    fn rivals(s: &mut ClientSession, state: RelationState) -> (TeamId, TeamId) {
        let me = s.view.team;
        let mut teams = s.view.players.iter().map(|p| p.team).filter(|t| *t != me);
        let one = teams.next().unwrap();
        let two = teams.find(|t| *t != one).unwrap();
        for p in &mut s.view.players {
            p.faction = match p.team {
                t if t == one => Faction::Sparta,
                t if t == two => Faction::Mongols,
                t if t == me => p.faction,
                _ => Faction::Rome,
            };
        }
        for r in &mut s.view.diplomacy.relations {
            if [r.a, r.b].contains(&me) {
                r.state = state;
            }
        }
        (one, two)
    }

    /// A coalition can be against an empire you have not met: its order has no name and no page.
    #[test]
    fn a_coalition_against_an_empire_not_met_names_nobody() {
        let mut s = load("lists-long");
        let (one, _) = rivals(&mut s, RelationState::Peace);
        let me = s.view.team;
        let join = order(json!({ "type": "Coalition", "against": one, "join": true }));
        s.view.diplomacy.met = vec![me, one];
        let told = s.tell(&join).unwrap();
        assert_eq!((told.title.as_str(), told.open.is_some()), ("Sparta", true));
        s.view.diplomacy.met = vec![me];
        for r in &mut s.view.diplomacy.relations {
            r.guarantee_until = 0;
        }
        let told = s.tell(&join).unwrap();
        assert_eq!(
            (told.title.as_str(), told.open),
            ("An unknown empire", None)
        );
    }

    /// Skip turn is for the unit on screen: sent for the one before it (Next still on its way), it does nothing. The
    /// screenshot tour's `skipUnits` (TopBarPages.swift) sent it so on this save.
    #[test]
    fn skip_takes_the_unit_on_screen_off_the_list() {
        let ask = |s: &mut ClientSession, v: Value| s.call(&v.to_string()).unwrap();
        let unit_in_hand = |snap: &super::super::Snapshot| {
            serde_json::to_value(&snap.selected).unwrap()["id"]
                .as_u64()
                .unwrap()
        };
        let mut s = load("p894-rects-t36");
        // A waiting promotion comes first, and is chosen first (the tour's `choosePromotions`).
        while let Some(Decision::Promotion { id, .. }) = s.decisions().first() {
            let id = *id;
            let unit = s.view.units.iter().find(|u| u.id == id).unwrap();
            let perk = unit.promotion_choices.unwrap()[0];
            legatum_client::unit_orders::set_promotion(&mut s.plan.orders, id, perk);
        }
        let promoted = s.plan.orders.len();
        // As the app opens a game: with the first waiting unit in hand.
        let mut snap = ask(&mut s, json!({ "m": "next_unit" }));
        for left in (7..10).rev() {
            let unit = unit_in_hand(&snap);
            let after = ask(&mut s, json!({ "m": "next_decision" }));
            assert_ne!(unit_in_hand(&after), unit);
            let stale = ask(&mut s, json!({ "m": "skip", "unit": unit, "on": true }));
            assert_eq!(stale.decisions.len(), left + 1);
            let shown = unit_in_hand(&stale);
            snap = ask(&mut s, json!({ "m": "skip", "unit": shown, "on": true }));
            assert_eq!(snap.decisions.len(), left);
            assert!(
                !snap
                    .decisions
                    .iter()
                    .any(|d| matches!(d, Decision::Unit { id, .. } if u64::from(id.0) == shown))
            );
        }
        let page = ask(&mut s, json!({ "m": "open_this_turn" }))
            .turn_list
            .page
            .unwrap();
        assert_eq!(page.orders.len(), promoted + 3);
    }

    #[test]
    fn diplomacy_is_said_as_on_the_web() {
        let mut s = load("lists-long");
        let (one, two) = rivals(&mut s, RelationState::Peace);
        let next = s.view.turn + 1;
        let war = order(json!({ "type": "DeclareWar", "against": one }));
        assert_eq!(line(&s, war.clone()), "Declare War · begins this turn");
        s.view.diplomacy.actions = vec![DiplomaticAction {
            order: war.clone(),
            effective_turn: next,
            cost: 40,
            upkeep: 0,
            betrayal: true,
            new_wars: Vec::new(),
            calls: Vec::new(),
            also_agree: Vec::new(),
            blocked_reason: None,
        }];
        rivals(&mut s, RelationState::Alliance);
        assert_eq!(
            line(&s, war),
            format!("Declare War on your ally · 40 Gold · betrayal · begins turn {next}")
        );
        let offer = |kind: &str, gold: i32| {
            order(json!({ "type": "ProposeTreaty", "to": one, "kind": kind, "gold": gold }))
        };
        for (kind, gold, words) in [
            ("Peace", 0, "Offer Peace"),
            ("Alliance", 0, "Offer an Alliance"),
            (
                "OpenBorders",
                25,
                "Offer Open Borders · you pay 25 Gold if accepted",
            ),
            ("Peace", -30, "Offer Peace · asks 30 Gold"),
        ] {
            let said = line(&s, offer(kind, gold));
            assert_eq!(said, format!("{words} · arrives turn {next}"));
        }
        for (agreement, words) in [
            ("Security", "Leave the Alliance"),
            ("OpenBorders", "Close borders"),
        ] {
            let o = json!({ "type": "BreakTreaty", "with": one, "agreement": agreement });
            assert_eq!(line(&s, order(o)), format!("{words} · ends turn {next}"));
        }
        let proposal: PeaceProposal = serde_json::from_value(json!({
            "id": 900, "kind": "Alliance", "from": one, "to": s.view.team, "proposer": 1,
            "created_turn": 1, "respond_by": 9, "relation_version": 0,
        }))
        .unwrap();
        s.view.diplomacy.proposals = vec![proposal];
        s.view.diplomacy.calls = vec![WarCall {
            id: ProposalId(901),
            team: s.view.team,
            ally: one,
            target: two,
            created_turn: 1,
            respond_by: 9,
            alliance_version: 0,
            war_version: 0,
        }];
        let answer = |id: u32, accept: bool| {
            order(json!({ "type": "RespondToProposal", "proposal": id, "accept": accept }))
        };
        assert_eq!(line(&s, answer(900, true)), "Accept Alliance offer");
        assert_eq!(line(&s, answer(900, false)), "Decline Alliance offer");
        assert_eq!(
            line(&s, answer(901, true)),
            format!("Join their war on the Mongols · at War from turn {next}")
        );
        assert_eq!(
            line(&s, answer(901, false)),
            "Decline their call to arms against the Mongols"
        );
        // A Join that your own War on the target settles first says so.
        let join = answer(901, true);
        s.plan.orders = vec![
            order(json!({ "type": "DeclareWar", "against": two })),
            join.clone(),
        ];
        assert_eq!(
            s.tell(&join).unwrap().line,
            "Join their war on the Mongols · won't happen, you declare War first"
        );
        // A teammate's War is theirs, in the row and in the page's sentence.
        let taken = [s.view.team, one, two];
        let mut players = s.view.players.iter_mut();
        let third = players.find(|p| !taken.contains(&p.team)).unwrap();
        third.team = s.view.team;
        let mate = third.id;
        s.view.diplomacy.queued = vec![legatum_core::diplomacy::QueuedDiplomaticOrder {
            player: mate,
            order: s.plan.orders.remove(0),
        }];
        let p = s.view.players.iter().find(|p| p.id == mate).unwrap();
        let who = with_the(&legatum_client::diplomacy::player_name(&s.view, p));
        let said = s.tell(&join).unwrap().line;
        assert!(
            said.contains(&format!("won't happen, {who} declare")),
            "{said}"
        );
        let call = &s.view.diplomacy.calls[0];
        let (_, why) = crate::rivals::join_lapse(&s.view, &s.plan.orders, call).unwrap();
        let whose = cap(&legatum_core::diplomacy::possessive_of(&who));
        assert!(why.starts_with(&format!("{whose} declaration")), "{why}");
        s.view.diplomacy.queued.clear();
        s.plan.orders.clear();
        let withdraw = json!({ "type": "WithdrawProposal", "proposal": 900 });
        assert_eq!(line(&s, order(withdraw)), "Withdraw Alliance offer");
        let row = s.need_row(&Decision::Diplomacy {
            id: ProposalId(901),
            team: one,
            call: true,
            empire: "Sparta".into(),
            what: "Calls you to war".into(),
            label: String::new(),
        });
        let sub = row.sub.as_deref();
        assert_eq!(sub, Some("Against the Mongols · answer by turn 9"));
    }

    /// A soldier's move onto an empire you fight attacks; at Peace, or a civilian's, it goes to the place.
    #[test]
    fn a_move_attacks_only_an_enemy_in_sight() {
        let mut s = load("lists-long");
        let me = s.view.me;
        let soldier = s.view.units.iter().find(|u| u.owner == me && u.military);
        let soldier = soldier.unwrap().id;
        let foe = s.view.players.iter().find(|p| p.team != s.view.team);
        let foe = foe.unwrap().id;
        let at = s.view.cities.iter().find(|c| c.owner == me).unwrap().pos;
        let at = at.neighbors()[0];
        s.view.units.retain(|u| u.pos != at);
        s.view.cities.retain(|c| c.pos != at);
        let mut enemy = s.view.units[0].clone();
        (enemy.id, enemy.owner, enemy.pos) = (UnitId(99_999), foe, at);
        s.view.units.push(enemy);
        let go = |id| Order::MoveUnit { unit: id, to: at };
        rivals(&mut s, RelationState::War);
        assert!(line(&s, go(soldier)).starts_with("Attacks "));
        rivals(&mut s, RelationState::Peace);
        let peace = line(&s, go(soldier));
        let place = place_name(&s.view, at).unwrap();
        assert_eq!(peace, format!("Moves to {place}"));
        rivals(&mut s, RelationState::War);
        let mover = s.view.units.iter_mut().find(|u| u.id == soldier).unwrap();
        mover.military = false;
        assert_eq!(line(&s, go(soldier)), format!("Moves to {place}"));
    }

    #[test]
    fn a_scout_sleeps_and_a_soldier_fortifies() {
        let mut s = load("lists-long");
        let me = s.view.me;
        let home = s.view.cities.iter().find(|c| c.owner == me).unwrap().pos;
        let u = s
            .view
            .units
            .iter_mut()
            .find(|u| u.owner == me && u.military);
        let u = u.unwrap();
        (u.kind, u.pos) = (UnitKind::Pikeman, home);
        let id = u.id;
        let sleep = Order::SleepUnit {
            unit: id,
            until_healed: false,
        };
        assert_eq!(line(&s, sleep.clone()), "Fortified until you wake it");
        s.view.units.iter_mut().find(|u| u.id == id).unwrap().kind = UnitKind::Scout;
        assert_eq!(line(&s, sleep), "Sleeping until you wake it");
    }
}
