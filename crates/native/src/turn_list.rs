//! This turn on the native screens (#2731), as the web phone's `sheets/ThisTurnSheet.tsx`: what still needs you with
//! its picture, what is worth a look (a city under attack, wounded units beside enemies, an Age card to pay), and
//! every order given, each with its ×. And Undo for a few seconds after an order the map draws no mark for. A child
//! module of the session, like `this_turn.rs`.

use super::economy::StripRow;
use super::{ClientSession, Page};
use crate::art::{Picture, unit_picture};
use legatum_client::alarms::{AlarmKind, city_alarms};
use legatum_client::diplomacy::{empire_name, treaty_name};
use legatum_client::pickers::{item_name, unit_name};
use legatum_client::plan::Decision;
use legatum_client::supply::place_name;
use legatum_core::diplomacy::Agreement;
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
}

#[derive(Debug, Deserialize)]
#[serde(tag = "m", rename_all = "snake_case")]
enum TurnListRequest {
    /// The turn number: this turn's list.
    OpenThisTurn,
    /// A row that needs you: what Next would open for it.
    OpenDecision { index: usize },
    /// The × of an order given. The order itself, so a list that moved under the finger never cancels another; as JSON
    /// text, because the app rewrites the keys of an object it sends back (`stop_on_block`).
    CancelGiven { order: String },
    /// Take back the last order (its notice's id).
    Undo { id: u64 },
}

/// One row: its picture, a bold name with a few words after it, and a second line.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TurnRow {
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
    /// "3 need you", or "Nothing needs you this turn".
    pub kicker: String,
    /// What Next goes to, in the order it visits them.
    pub needs: Vec<TurnRow>,
    pub look: Vec<TurnRow>,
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

impl ClientSession {
    /// A This turn request, answered here; false for any other.
    pub(super) fn turn_list_call(&mut self, request: &str) -> Result<bool, String> {
        let Ok(request) = serde_json::from_str::<TurnListRequest>(request) else {
            return Ok(false);
        };
        self.notice = None;
        match request {
            TurnListRequest::OpenThisTurn => self.open_list(Page::ThisTurn),
            TurnListRequest::OpenDecision { index } => {
                if let Some(decision) = self.decisions().get(index).cloned() {
                    self.close_page();
                    self.open_decision(&decision);
                }
            }
            TurnListRequest::CancelGiven { order } => {
                let order: Order = serde_json::from_str(&order).map_err(|e| e.to_string())?;
                self.edit_plan(|plan, _| plan.orders.retain(|o| *o != order))?;
            }
            TurnListRequest::Undo { id } => {
                if let Some(undo) = self.turn_list.undo.take()
                    && undo.id == id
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
        let words = |g: &Given| match &g.row.line {
            Some(line) => format!("{}: {}", g.row.title, line),
            None => g.row.title.clone(),
        };
        let (was, after): (Vec<_>, Vec<_>) = (
            was.iter().map(|g| (words(g), g.marked)).collect(),
            after.iter().map(|g| (words(g), g.marked)).collect(),
        );
        // What is new says it; with nothing new, what is gone.
        let text = match after.iter().find(|g| !was.contains(g)) {
            Some((text, marked)) => (!marked).then(|| text.clone()),
            None => was
                .iter()
                .find(|g| !after.contains(g))
                .filter(|(_, marked)| !marked)
                .map(|(text, _)| format!("Cancelled. {text}")),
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

    fn turn_list_page(&self, decisions: &[Decision]) -> TurnListPage {
        let orders: Vec<StripRow> = self.given().into_iter().map(|g| g.row).collect();
        let n = decisions.len();
        TurnListPage {
            title: "This turn".into(),
            kicker: match n {
                0 => "Nothing needs you".into(),
                1 => "1 needs you".into(),
                n => format!("{n} need you"),
            },
            needs: decisions
                .iter()
                .enumerate()
                .filter_map(|(i, d)| self.need_row(i, d))
                .collect(),
            look: self.look_rows(),
            given: match orders.len() {
                0 => None,
                1 => Some("1 order given".into()),
                n => Some(format!("{n} orders given")),
            },
            orders,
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

    /// One decision left (TS `decisionRow`).
    fn need_row(&self, index: usize, decision: &Decision) -> Option<TurnRow> {
        let view = &self.view;
        let faction = view.faction_of(view.me);
        let row = |picture: Picture, subject: String, rest: &str, sub: Option<String>| TurnRow {
            picture,
            alarm: false,
            subject,
            rest: (!rest.is_empty()).then(|| rest.into()),
            sub,
            go: json!({ "m": "open_decision", "index": index }),
            pos: None,
        };
        Some(match decision {
            Decision::Diplomacy {
                id,
                team,
                empire,
                what,
                ..
            } => {
                let by = view
                    .diplomacy
                    .proposals
                    .iter()
                    .find(|p| p.id == *id)
                    .map(|p| p.respond_by)
                    .or_else(|| {
                        view.diplomacy
                            .calls
                            .iter()
                            .find(|c| c.id == *id)
                            .map(|c| c.respond_by)
                    });
                let sub = match by {
                    Some(turn) => format!("{what} · answer by turn {turn}"),
                    None => what.clone(),
                };
                row(
                    super::this_turn::seal(view, *team),
                    empire.clone(),
                    "",
                    Some(sub),
                )
            }
            Decision::Unit { id, .. } => {
                let u = view.units.iter().find(|u| u.id == *id)?;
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
            Decision::Air { id, .. } => {
                let a = view.aircraft.iter().find(|a| a.id == *id)?;
                row(
                    unit_picture(a.kind, faction),
                    self.plane_called(*id),
                    "needs orders",
                    Some(format!("Based in {}", self.city_called(a.city))),
                )
            }
            Decision::City { id, .. } => {
                let c = view.cities.iter().find(|c| c.id == *id)?;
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
            Decision::FreeTechs { label } => {
                row(icon("milestone-six-techs"), label.clone(), "", None)
            }
        })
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

    /// Every order given this turn: the traces the map already shows over the turn button (`economy.rs`), then the
    /// rest (moves, shots, builds, research, diplomacy).
    fn given(&self) -> Vec<Given> {
        let mut rows: Vec<Given> = self
            .queued_traces(false, true)
            .into_iter()
            .map(|row| Given { row, marked: false })
            .collect();
        for order in &self.plan.orders {
            let Some(told) = self.tell(order) else {
                continue;
            };
            rows.push(Given {
                marked: told.marked,
                row: StripRow {
                    cancel_label: Some(format!("Cancel: {}, {}", told.title, told.line)),
                    title: told.title,
                    line: Some(told.line),
                    vp: None,
                    queued: true,
                    open: told.open,
                    cancel: Some(
                        json!({ "m": "cancel_given", "order": serde_json::to_string(order).unwrap_or_default() }),
                    ),
                    orders: 1,
                },
            });
        }
        rows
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
                marked: true,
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
            Some(Told {
                title: empire_name(view, team),
                line,
                open: Some(json!({ "m": "open_empire", "team": team })),
                marked: false,
            })
        };
        let names = |items: Vec<String>| items.join(", then ");
        match order {
            Order::MoveUnit { unit: id, to } | Order::MoveUnitPath { unit: id, to, .. } => {
                let foe = view
                    .units
                    .iter()
                    .any(|u| u.pos == *to && view.team_of(u.owner) != view.team)
                    || view
                        .cities
                        .iter()
                        .any(|c| c.pos == *to && view.team_of(c.owner) != view.team);
                let verb = if foe { "Attacks" } else { "Moves to" };
                unit(*id, format!("{verb} {}", self.target(*to)), true)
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
                let military = self.own_unit(*id).is_some_and(|u| u.military);
                let line = if military {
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
            Order::Raze { city: id, razing } => city(
                *id,
                if *razing {
                    "Starts razing at turn end"
                } else {
                    "Stops razing at turn end"
                }
                .into(),
            ),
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
            Order::DeclareWar { against, .. } => empire(*against, "Declaring War".into()),
            Order::ProposeTreaty { to, kind, .. } => {
                empire(*to, format!("Offering {}", treaty_name(*kind)))
            }
            Order::BreakTreaty { with, agreement } => empire(
                *with,
                if *agreement == Agreement::Security {
                    "Leaving the Alliance"
                } else {
                    "Closing borders"
                }
                .into(),
            ),
            Order::RespondToProposal {
                proposal, accept, ..
            } => {
                let verb = if *accept { "Accepting" } else { "Declining" };
                if let Some(c) = view.diplomacy.calls.iter().find(|c| c.id == *proposal) {
                    return empire(c.ally, format!("{verb} their call to war"));
                }
                let from = view
                    .diplomacy
                    .proposals
                    .iter()
                    .find(|p| p.id == *proposal)?
                    .from;
                empire(from, format!("{verb} their offer"))
            }
            Order::WithdrawProposal { proposal } => {
                let to = view
                    .diplomacy
                    .proposals
                    .iter()
                    .find(|p| p.id == *proposal)?
                    .to;
                empire(to, "Taking back your offer".into())
            }
            Order::Coalition { against, join } => empire(
                *against,
                if *join {
                    "Joining the coalition against them"
                } else {
                    "Leaving the coalition against them"
                }
                .into(),
            ),
            Order::AirStrike { plane: id, target } => {
                plane(*id, format!("Strikes {}", self.target(*target)))
            }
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
