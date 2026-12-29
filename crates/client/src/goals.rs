//! A people's great deed as the screens offer them: which action the viewer's faction has, the
//! row that offers it, the confirm (a plate) that orders it, and a received broadcast's free technologies.
//! Mirrors `app/src/goalActionModel.ts` (`goalActionState`, `goalDialogFor`, `goalDialogAvailable`,
//! `goalDialogBlocker`, `goalDialogHeading`, `goalDialogButton`, `goalDialogOrder`, `goalRow`),
//! `app/src/mobile/sheets/goalPlateText.ts` and the free-technology helpers of `app/src/goalActions.ts`
//! (`freeTechTarget`, `pickState`, `togglePick`). Every rule and number comes from the core's view
//! (`rules::actions::ActionsView`); this is only what the screens say about it.

use crate::diplomacy::verb_for;
use crate::founding::{empire_if_met, empire_of_player};
use crate::pickers::{item_name, unit_name};
use crate::plan::effective_production;
use crate::report::{cap, with_the};
use legatum_core::diplomacy::RelationState;
use legatum_core::orders::Action;
use legatum_core::view::PlayerView;
use legatum_core::{Faction, Hex, Order, PlayerId, TechId, UnitId};
use serde::{Deserialize, Serialize};

/// What a goal plate weighs (TS `GoalDialog`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GoalDialog {
    Broadcast,
    CallTheWild,
    RetireVeteran,
    Tomb,
    TombPause,
}

/// The empire actions a great deed can have (TS `GoalKind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GoalKind {
    Broadcast,
    CallTheWild,
    Tomb,
}

impl GoalKind {
    /// The `Action` tag this kind's order carries.
    fn tag(self) -> &'static str {
        match self {
            GoalKind::Broadcast => "Broadcast",
            GoalKind::CallTheWild => "CallTheWild",
            GoalKind::Tomb => "Tomb",
        }
    }
}

/// The tag of an action (`"Broadcast"`, `"RetireVeteran"`...), as the order's JSON names it.
pub fn action_tag(action: &Action) -> &'static str {
    match action {
        Action::Tomb { .. } => "Tomb",
        Action::Broadcast => "Broadcast",
        Action::ChooseFreeTechs { .. } => "ChooseFreeTechs",
        Action::RetireVeteran { .. } => "RetireVeteran",
        Action::CallTheWild => "CallTheWild",
    }
}

/// TS `pendingAction`: this turn's order of action `tag`, if any.
pub fn pending_action<'o>(orders: &'o [Order], tag: &str) -> Option<&'o Action> {
    orders.iter().find_map(|o| match o {
        Order::Action { action } if action_tag(action) == tag => Some(action),
        _ => None,
    })
}

/// TS `pendingRetire`: whether `unit` is ordered to retire this turn.
pub fn pending_retire(orders: &[Order], unit: UnitId) -> bool {
    orders.iter().any(
        |o| matches!(o, Order::Action { action: Action::RetireVeteran { unit: u } } if *u == unit),
    )
}

/// TS `setAction`: order `action`, replacing any pending order of its kind (and, for a retirement, its unit).
pub fn set_action(orders: &mut Vec<Order>, action: Action) {
    let same = |a: &Action| match (a, &action) {
        (Action::RetireVeteran { unit: x }, Action::RetireVeteran { unit: y }) => x == y,
        _ => action_tag(a) == action_tag(&action),
    };
    orders.retain(|o| !matches!(o, Order::Action { action: a } if same(a)));
    orders.push(Order::Action { action });
}

/// TS `clearAction`: drop the pending order of action `tag`.
pub fn clear_action(orders: &mut Vec<Order>, tag: &str) {
    orders.retain(|o| !matches!(o, Order::Action { action } if action_tag(action) == tag));
}

/// TS `clearRetire`.
pub fn clear_retire(orders: &mut Vec<Order>, unit: UnitId) {
    orders.retain(
        |o| !matches!(o, Order::Action { action: Action::RetireVeteran { unit: u } } if *u == unit),
    );
}

/// The words of a great deed (TS `FACTION_GOAL`, the parts the actions use).
struct GoalWords {
    name: &'static str,
    action: Option<&'static str>,
}

fn goal_words(faction: Faction) -> GoalWords {
    match faction {
        Faction::Egypt => GoalWords {
            name: "The Royal Tomb",
            action: Some("Build the Royal Tomb"),
        },
        Faction::Celts => GoalWords {
            name: "Raise the Warbands",
            action: Some("Raise the Warbands"),
        },
        Faction::Sparta => GoalWords {
            name: "Honour the Veterans",
            action: None,
        },
        Faction::Athens => GoalWords {
            name: "Share the Learning",
            action: Some("Share the Learning"),
        },
        _ => GoalWords {
            name: "Great deed",
            action: None,
        },
    }
}

fn plural(n: i64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The mission under way that asks for the people's great deed (TS `deedMission`).
fn deed_mission(view: &PlayerView) -> Option<&'static legatum_core::missions::Mission> {
    let faction = view.faction_of(view.me);
    view.missions
        .iter()
        .filter(|m| m.player == view.me && m.status == legatum_core::missions::Status::Active)
        .filter_map(|m| legatum_core::missions::Slot::new(m.chapter, m.route))
        .find(|s| s.has_great_deed(faction))
        .map(|s| s.mission(faction))
}

/// TS `greatDeedOpen`: whether the great deed can be ordered at all: only while a mission under
/// way asks for it.
fn great_deed_open(view: &PlayerView) -> bool {
    deed_mission(view).is_some()
}

/// TS `forMission`: what the great deed is for, by its mission's name.
fn for_mission(view: &PlayerView) -> String {
    match deed_mission(view) {
        Some(m) => format!("Counts toward your mission: {}", m.name),
        None => "Counts toward your mission".into(),
    }
}

/// TS `goalActionState`: the viewer's empire action (the faction's), why it can't be ordered, and whether it is.
pub fn goal_action_state(
    view: &PlayerView,
    orders: &[Order],
) -> Option<(GoalKind, Option<String>, bool)> {
    if !great_deed_open(view) {
        return None;
    }
    let a = &view.actions;
    let (kind, blocker) = if let Some(b) = &a.broadcast {
        (GoalKind::Broadcast, b.blocker.clone())
    } else if let Some(w) = &a.wild {
        (GoalKind::CallTheWild, w.blocker.clone())
    } else if let Some(t) = &a.tomb {
        (GoalKind::Tomb, t.blocker.clone())
    } else {
        return None;
    };
    let ordered = pending_action(orders, kind.tag()).is_some();
    Some((kind, blocker, ordered))
}

/// TS `goalDialogFor`.
pub fn goal_dialog_for(view: &PlayerView, kind: GoalKind) -> GoalDialog {
    match kind {
        GoalKind::Broadcast => GoalDialog::Broadcast,
        GoalKind::CallTheWild => GoalDialog::CallTheWild,
        GoalKind::Tomb if view.actions.tomb.as_ref().is_some_and(|t| t.working) => {
            GoalDialog::TombPause
        }
        GoalKind::Tomb => GoalDialog::Tomb,
    }
}

fn retire_entry(
    view: &PlayerView,
    unit: UnitId,
) -> Option<&legatum_core::rules::actions::RetireVeteranView> {
    view.actions
        .retire
        .as_ref()?
        .veterans
        .iter()
        .find(|v| v.unit == unit)
}

/// TS `goalDialogAvailable`: the plate still has something to order.
pub fn goal_dialog_available(view: &PlayerView, dialog: GoalDialog, unit: Option<UnitId>) -> bool {
    if view.finished {
        return false;
    }
    let a = &view.actions;
    match dialog {
        GoalDialog::Broadcast => a.broadcast.is_some(),
        GoalDialog::CallTheWild => a.wild.is_some(),
        GoalDialog::RetireVeteran => unit.is_some_and(|u| retire_entry(view, u).is_some()),
        GoalDialog::Tomb => a.tomb.as_ref().is_some_and(|t| !t.working),
        GoalDialog::TombPause => a.tomb.as_ref().is_some_and(|t| t.working),
    }
}

/// TS `goalDialogBlocker`: why the plate's button is off, from the core.
pub fn goal_dialog_blocker(
    view: &PlayerView,
    dialog: GoalDialog,
    unit: Option<UnitId>,
) -> Option<String> {
    let a = &view.actions;
    match dialog {
        GoalDialog::Broadcast => a.broadcast.as_ref()?.blocker.clone(),
        GoalDialog::CallTheWild => a.wild.as_ref()?.blocker.clone(),
        GoalDialog::Tomb | GoalDialog::TombPause => a.tomb.as_ref()?.blocker.clone(),
        GoalDialog::RetireVeteran => retire_entry(view, unit?)?.blocker.clone(),
    }
}

/// TS `goalDialogHeading`: the plate's question.
pub fn goal_dialog_heading(view: &PlayerView, dialog: GoalDialog) -> &'static str {
    let resume = view.actions.tomb.as_ref().is_some_and(|t| t.turns > 0);
    match dialog {
        GoalDialog::Tomb if resume => "Resume the Royal Tomb?",
        GoalDialog::Tomb => "Build the Royal Tomb?",
        GoalDialog::TombPause => "Pause the Royal Tomb?",
        GoalDialog::Broadcast => "Share the Learning?",
        GoalDialog::CallTheWild => "Raise the Warbands?",
        GoalDialog::RetireVeteran => "Retire this veteran?",
    }
}

/// TS `goalDialogButton`: what the plate's button orders.
pub fn goal_dialog_button(view: &PlayerView, faction: Faction, dialog: GoalDialog) -> String {
    let resume = view.actions.tomb.as_ref().is_some_and(|t| t.turns > 0);
    match dialog {
        GoalDialog::Tomb if resume => "Resume the Royal Tomb".into(),
        GoalDialog::Tomb => "Build the Royal Tomb".into(),
        GoalDialog::TombPause => "Pause the Royal Tomb".into(),
        GoalDialog::RetireVeteran => "Retire this veteran".into(),
        _ => goal_words(faction).action.unwrap_or_default().into(),
    }
}

/// TS `goalDialogOrder`: the action the plate orders (the goal row's queued line is its trace, so no line is said).
pub fn goal_dialog_order(dialog: GoalDialog, unit: Option<UnitId>) -> Option<Action> {
    Some(match dialog {
        GoalDialog::RetireVeteran => Action::RetireVeteran { unit: unit? },
        GoalDialog::Tomb => Action::Tomb { build: true },
        GoalDialog::TombPause => Action::Tomb { build: false },
        GoalDialog::Broadcast => Action::Broadcast,
        GoalDialog::CallTheWild => Action::CallTheWild,
    })
}

/// TS `tombBlockerPhrase`.
fn tomb_blocker_phrase(blocker: &str) -> String {
    if let Some(rest) = blocker.strip_prefix("The Royal Tomb already stands in") {
        return format!("It stands in{rest}");
    }
    if blocker == "The Royal Tomb needs a city" {
        return "You need a city first.".into();
    }
    blocker.into()
}

/// The row that offers the faction's action (TS `GoalRow`), tagged by `type`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum GoalRow {
    /// An empire action: its plate is `dialog`.
    Action {
        kind: GoalKind,
        dialog: GoalDialog,
        goal_name: String,
        label: String,
        /// The ordered action in the present tense ("Raising the Warbands"): the row's title once ordered.
        doing: String,
        /// A standing switch, not a one-time action (pause or resume the Royal Tomb): it is
        /// offered from the game menu, not over the turn button.
        toggle: bool,
        /// Ordered this turn: a tap on its × cancels it.
        ordered: bool,
        /// Why it can't be ordered now (the row is then not tappable).
        why: Option<String>,
        progress: Option<String>,
    },
    /// The deed's work stands somewhere (the Royal Tomb, built), in a city that can change hands.
    Standing {
        goal_name: String,
        held: bool,
        line: String,
        at: Hex,
    },
    /// Sparta: a veteran to retire (`unit`), or why none can be.
    Retire {
        goal_name: String,
        unit: Option<UnitId>,
        again: bool,
        retired: u8,
        target: u8,
        why: Option<String>,
        /// The veterans ordered to retire this turn: each is a line with its own cancel.
        retiring: Vec<Retiring>,
    },
}

/// A veteran ordered to retire this turn.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Retiring {
    pub unit: UnitId,
    pub name: String,
    /// The city it retires in.
    pub city: Option<String>,
}

/// TS `goalRow`.
pub fn goal_row(view: &PlayerView, orders: &[Order]) -> Option<GoalRow> {
    let me = view.players.iter().find(|p| p.id == view.me)?;
    if view.finished || !me.alive || !great_deed_open(view) {
        return None;
    }
    let Some((kind, blocker, ordered)) = goal_action_state(view, orders) else {
        let r = view.actions.retire.as_ref()?;
        let free: Vec<_> = r
            .veterans
            .iter()
            .filter(|v| v.blocker.is_none() && !pending_retire(orders, v.unit))
            .collect();
        let retiring: Vec<Retiring> = r
            .veterans
            .iter()
            .filter(|v| pending_retire(orders, v.unit))
            .map(|v| {
                let unit = view.units.iter().find(|u| u.id == v.unit);
                Retiring {
                    unit: v.unit,
                    name: unit
                        .map_or("Veteran", |u| unit_name(view, u.owner, u.kind))
                        .into(),
                    city: unit.and_then(|u| {
                        view.cities
                            .iter()
                            .find(|c| c.pos == u.pos)
                            .map(|c| c.name.clone())
                    }),
                }
            })
            .collect();
        let why = if !free.is_empty() {
            None
        } else if r.veterans.iter().any(|v| v.blocker.is_none()) {
            Some("Every ready veteran is already retiring with honour this turn.".into())
        } else if let Some(b) = r.veterans.first().and_then(|v| v.blocker.clone()) {
            Some(b)
        } else if !r.shrines.is_empty() {
            Some(format!(
                "Promote a veteran to level {} and move it to an Agoge city.",
                r.level
            ))
        } else {
            Some("Build an Agoge and promote a veteran.".into())
        };
        return Some(GoalRow::Retire {
            goal_name: goal_words(me.faction).name.into(),
            unit: free.first().map(|v| v.unit),
            again: !retiring.is_empty(),
            retired: r.retired,
            target: r.target,
            why,
            retiring,
        });
    };
    let words = goal_words(me.faction);
    let tomb = view.actions.tomb.as_ref();
    if kind == GoalKind::Tomb
        && tomb.is_some_and(|t| t.tomb.is_some())
        && let Some(standing) = view.royal_tombs.iter().find(|g| g.of == view.me)
    {
        let mine = standing.holder == view.me;
        // A tomb in a city the army only occupies (Limited wars) waits for a Peace.
        let occupied = mine
            && (view.cities.iter()).any(|c| c.id == standing.city && c.occupied_from.is_some());
        let held = mine && !occupied;
        return Some(GoalRow::Standing {
            goal_name: words.name.into(),
            held,
            at: standing.at,
            line: if held {
                format!("It stands in {}", standing.name)
            } else if occupied {
                format!("{} is occupied: keep it in a Peace first.", standing.name)
            } else {
                let holder = empire_if_met(view, standing.holder);
                format!(
                    "{} {} it in {}. Retake the city.",
                    cap(&with_the(&holder)),
                    verb_for(&holder, "hold"),
                    standing.name
                )
            },
        });
    }
    let why = blocker.filter(|_| !ordered).map(|b| {
        if kind == GoalKind::Tomb {
            tomb_blocker_phrase(&b)
        } else {
            b
        }
    });
    let label = match kind {
        GoalKind::Tomb if tomb.is_some_and(|t| t.working) => "Pause the Royal Tomb".into(),
        GoalKind::Tomb if tomb.is_some_and(|t| t.turns > 0) => "Resume the Royal Tomb".into(),
        _ => words.action.unwrap_or_default().into(),
    };
    let doing = match kind {
        GoalKind::Broadcast => "Sharing the Learning",
        GoalKind::CallTheWild => "Raising the Warbands",
        GoalKind::Tomb if tomb.is_some_and(|t| t.working) => "Pausing the Royal Tomb",
        GoalKind::Tomb if tomb.is_some_and(|t| t.turns > 0) => "Resuming the Royal Tomb",
        GoalKind::Tomb => "Building the Royal Tomb",
    }
    .to_string();
    let dialog = goal_dialog_for(view, kind);
    let progress = match kind {
        // The Royal Tomb's row says how far its work is (the phone's This turn row).
        GoalKind::Tomb => tomb.map(|t| {
            if t.turns > 0 {
                format!("{} of {} turns done", t.turns, t.target)
            } else {
                format!("{} turns of work, not started", t.target)
            }
        }),
        GoalKind::CallTheWild => view.actions.wild.as_ref().map(|w| {
            format!(
                "{} of {} {} a wild camp in {} territory.",
                w.with_camp,
                w.cities,
                if w.cities == 1 {
                    "city has"
                } else {
                    "cities have"
                },
                if w.cities == 1 { "its" } else { "their" }
            )
        }),
        _ => None,
    };
    Some(GoalRow::Action {
        kind,
        dialog,
        goal_name: words.name.into(),
        label,
        doing,
        toggle: dialog == GoalDialog::TombPause
            || (dialog == GoalDialog::Tomb && tomb.is_some_and(|t| t.turns > 0)),
        ordered,
        why,
        progress,
    })
}

/// One row of a plate: a city or an empire, and what happens to it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PlateRow {
    pub name: String,
    pub what: String,
    /// "cost", "gain" or "muted".
    pub tone: &'static str,
}

/// The goal's confirm on a phone (TS `GoalPlate` with `goalPlateText`): the question, what it gains and costs,
/// a row per city it touches, and the one button that orders it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GoalPlate {
    pub dialog: GoalDialog,
    pub unit: Option<UnitId>,
    /// The goal's name, over the question.
    pub kicker: String,
    pub heading: String,
    pub button: String,
    pub gains: Vec<String>,
    pub costs: Vec<String>,
    pub notes: Vec<String>,
    pub rows: Vec<PlateRow>,
    pub when: String,
    /// Why it can't be ordered now (the button is off).
    pub blocker: Option<String>,
}

fn unmet(view: &PlayerView, id: PlayerId) -> bool {
    let Some(p) = view.players.iter().find(|p| p.id == id) else {
        return false;
    };
    let team = p.team;
    if team == view.team || view.diplomacy.met.is_empty() || view.diplomacy.met.contains(&team) {
        return false;
    }
    !view.diplomacy.relations.iter().any(|r| {
        (r.state == RelationState::War
            || r.state == RelationState::Alliance
            || r.guarantee_until > 0)
            && (r.a == team || r.b == team)
            && (r.a == view.team || r.b == view.team)
    })
}

/// The plate for `dialog` (and, retiring, `unit`), or None when it has nothing left to order.
pub fn goal_plate(
    view: &PlayerView,
    dialog: GoalDialog,
    unit: Option<UnitId>,
    orders: &[Order],
) -> Option<GoalPlate> {
    let me = view.players.iter().find(|p| p.id == view.me)?;
    if !goal_dialog_available(view, dialog, unit) {
        return None;
    }
    let faction = me.faction;
    let a = &view.actions;
    let when = "It happens when the turn ends. You can cancel it until then.".to_string();
    let own_cities = || {
        let mut c: Vec<_> = view
            .cities
            .iter()
            .filter(|c| c.owner == view.me && c.occupied_from.is_none())
            .collect();
        c.sort_by_key(|c| c.id);
        c
    };
    let (gains, costs, notes, rows): (Vec<String>, Vec<String>, Vec<String>, Vec<PlateRow>) =
        match dialog {
            GoalDialog::Broadcast => {
                let b = a.broadcast.as_ref()?;
                let receivers: Vec<PlayerId> = b
                    .receivers
                    .iter()
                    .copied()
                    .filter(|id| view.players.iter().any(|p| p.id == *id))
                    .collect();
                (
                    vec![for_mission(view)],
                    vec![format!(
                        "{} {} free",
                        plural(receivers.len() as i64, "rival learns", "rivals each learn"),
                        plural(b.techs_each as i64, "technology", "technologies")
                    )],
                    vec![],
                    receivers
                        .iter()
                        .map(|id| PlateRow {
                            name: if unmet(view, *id) {
                                "Unknown empire".into()
                            } else {
                                empire_of_player(view, *id)
                            },
                            what: format!("+{} technologies", b.techs_each),
                            tone: "cost",
                        })
                        .collect(),
                )
            }
            GoalDialog::CallTheWild => {
                let w = a.wild.as_ref()?;
                let mut costs = Vec::new();
                if !w.sites.is_empty() {
                    costs.push(format!(
                        "−{} Gold a turn to feed the warbands",
                        w.sites.len() as i32 * legatum_core::data::CELTS_WARBAND_FEED_GOLD
                    ));
                }
                costs.push("Camp tiles give no yield".into());
                costs.push(format!(
                    "Then wait {} turns to call again",
                    legatum_core::goals::WILD_COOLDOWN_TURNS
                ));
                let mut rows: Vec<PlateRow> = w
                    .sites
                    .iter()
                    .filter_map(|s| {
                        let city = view.cities.iter().find(|c| c.id == s.city)?;
                        let hexes = city.pos.distance(s.at) as i64;
                        Some(PlateRow {
                            name: city.name.clone(),
                            what: format!("+1 camp · {} out", plural(hexes, "tile", "tiles")),
                            tone: "gain",
                        })
                    })
                    .collect();
                rows.extend(
                    own_cities()
                        .into_iter()
                        .filter(|c| !w.sites.iter().any(|s| s.city == c.id))
                        .map(|c| PlateRow {
                            name: c.name.clone(),
                            what: "No free tile for a camp".into(),
                            tone: "muted",
                        }),
                );
                (
                    vec![
                        for_mission(view),
                        "Barbarians don't attack the Celts".into(),
                    ],
                    costs,
                    vec![],
                    rows,
                )
            }
            GoalDialog::Tomb => {
                let t = a.tomb.as_ref()?;
                let left = t.target.saturating_sub(t.turns) as i64;
                let cities = own_cities();
                let mut notes = Vec::new();
                if t.turns > 0 {
                    notes.push(format!(
                        "{} of {} turns are done; {left} to go",
                        t.turns, t.target
                    ));
                }
                notes.push("Gold and Science still come in; pause at any time".into());
                let rows = cities
                    .iter()
                    .map(|c| {
                        let waits = effective_production(
                            orders,
                            c.id,
                            c.detail.as_ref().and_then(|d| d.producing),
                        );
                        PlateRow {
                            name: c.name.clone(),
                            what: match waits {
                                Some(item) => {
                                    format!("{} waits · no growth", item_name(&item, Some(faction)))
                                }
                                None => "No growth".into(),
                            },
                            tone: "cost",
                        }
                    })
                    .collect();
                (
                    vec![for_mission(view)],
                    vec![format!(
                        "{} building and growing for {}",
                        if cities.len() == 1 {
                            "Your city stops".to_string()
                        } else {
                            format!("All {} cities stop", cities.len())
                        },
                        plural(left, "turn", "turns")
                    )],
                    notes,
                    rows,
                )
            }
            GoalDialog::TombPause => {
                let t = a.tomb.as_ref()?;
                let left = t.target.saturating_sub(t.turns);
                (
                    vec!["Your cities build and grow again".into()],
                    vec![],
                    vec![format!(
                        "{} of {} turns are done; {left} to go",
                        t.turns, t.target
                    )],
                    vec![],
                )
            }
            GoalDialog::RetireVeteran => {
                let r = a.retire.as_ref()?;
                let unit_id = unit?;
                let after = r.target.min(r.retired + 1);
                let retiree = view.units.iter().find(|u| u.id == unit_id);
                let entry = retire_entry(view, unit_id);
                let name = retiree.map_or("veteran", |u| unit_name(view, u.owner, u.kind));
                let city = retiree.and_then(|u| view.cities.iter().find(|c| c.pos == u.pos));
                let goal = goal_words(faction).name;
                let detail = entry.map_or(String::new(), |e| match city {
                    Some(c) => format!(" (level {}, in {})", e.level, c.name),
                    None => format!(" (level {})", e.level),
                });
                (
                    vec![if after >= r.target {
                        format!("{}: the last veteran owed", for_mission(view))
                    } else {
                        format!("{after} of {} retired toward {goal}", r.target)
                    }],
                    vec![format!("Your {name}{detail} leaves the army for good")],
                    vec![],
                    vec![],
                )
            }
        };
    let kicker = goal_words(faction).name.to_string();
    Some(GoalPlate {
        dialog,
        unit,
        kicker,
        heading: goal_dialog_heading(view, dialog).into(),
        button: goal_dialog_button(view, faction, dialog),
        gains,
        costs,
        notes,
        rows,
        when,
        blocker: goal_dialog_blocker(view, dialog, unit),
    })
}

/// TS `freeTechTarget`: how many technologies the free choice asks for.
pub fn free_tech_target(view: &PlayerView) -> usize {
    let Some(free) = &view.actions.free_techs else {
        return 0;
    };
    let open = if !free.choices.is_empty() {
        free.choices.len()
    } else {
        view.research
            .catalog
            .iter()
            .filter(|o| o.researchable)
            .count()
    };
    (free.pending as usize).min(open)
}

/// TS `freeTechAllowed`: the technologies a captured city's spoils restrict the choice to.
fn free_tech_allowed(view: &PlayerView) -> Option<&[TechId]> {
    let free = view.actions.free_techs.as_ref()?;
    (free.captured.is_some() && !free.choices.is_empty()).then_some(free.choices.as_slice())
}

/// TS `pickState`: a technology in the free choice: known, chosen, open (pickable) or blocked.
pub fn pick_state(view: &PlayerView, chosen: &[TechId], tech: TechId) -> &'static str {
    let r = &view.research;
    if r.known.contains(&tech) {
        return "known";
    }
    if chosen.contains(&tech) {
        return "chosen";
    }
    if free_tech_allowed(view).is_some_and(|allowed| !allowed.contains(&tech)) {
        return "blocked";
    }
    match r.catalog.iter().find(|o| o.tech == tech) {
        Some(o) if o.researchable => "open",
        Some(_) => "blocked",
        None => "blocked",
    }
}

/// TS `togglePick`: choose a technology when it is pickable and there is room, or unchoose it.
pub fn toggle_pick(view: &PlayerView, chosen: &[TechId], tech: TechId) -> Vec<TechId> {
    let limit = free_tech_target(view);
    match pick_state(view, chosen, tech) {
        "chosen" => chosen.iter().copied().filter(|t| *t != tech).collect(),
        "open" if chosen.len() < limit => chosen.iter().copied().chain([tech]).collect(),
        _ => chosen.to_vec(),
    }
}

/// The free technologies ordered this turn, if any.
pub fn ordered_free_techs(orders: &[Order]) -> Option<Vec<TechId>> {
    match pending_action(orders, "ChooseFreeTechs") {
        Some(Action::ChooseFreeTechs { techs }) => Some(techs.clone()),
        _ => None,
    }
}

/// One technology of the free choice.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FreeTechRow {
    pub tech: TechId,
    pub name: String,
    pub era: u8,
    /// Its era's name, the heading it is listed under.
    pub era_name: &'static str,
    /// "chosen" or "open" (known technologies are left out, and those not open yet are only counted).
    pub state: &'static str,
}

/// The free-technology page: who granted them, how many to choose, and every technology not yet known.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FreeTechs {
    /// "Sparta shared its learning", "For taking Thebes".
    pub from: String,
    pub target: usize,
    pub chosen: Vec<TechId>,
    /// The choice is already ordered this turn.
    pub ordered: bool,
    pub rows: Vec<FreeTechRow>,
    /// The technologies not open yet (a pick can open them): one "Later technologies" line.
    pub later: usize,
}

/// The free choice as the page shows it, with `chosen` picked so far.
pub fn free_techs(view: &PlayerView, chosen: &[TechId], orders: &[Order]) -> Option<FreeTechs> {
    let free = view.actions.free_techs.as_ref()?;
    let from = match (free.captured, free.from) {
        (Some(city), _) => format!(
            "For taking {}",
            view.cities
                .iter()
                .find(|c| c.id == city)
                .map_or("a city".to_string(), |c| c.name.clone())
        ),
        (None, Some(p)) if !unmet(view, p) => {
            format!("{} shared its learning", empire_of_player(view, p))
        }
        _ => "An empire shared its learning".into(),
    };
    let mut rows: Vec<FreeTechRow> = view
        .research
        .catalog
        .iter()
        .filter(|o| {
            !view.research.known.contains(&o.tech) && !view.research.skipped.contains(&o.tech)
        })
        .map(|o| FreeTechRow {
            tech: o.tech,
            name: legatum_core::data::tech_name_in(view.rule_experiments, o.tech).into(),
            era: o.era,
            era_name: legatum_core::data::tech_era(o.tech),
            state: pick_state(view, chosen, o.tech),
        })
        .collect();
    let later = rows.iter().filter(|r| r.state == "blocked").count();
    rows.retain(|r| r.state != "blocked");
    rows.sort_by_key(|r| r.era);
    let ordered = ordered_free_techs(orders);
    Some(FreeTechs {
        from,
        target: free_tech_target(view),
        chosen: chosen.to_vec(),
        ordered: ordered.is_some(),
        rows,
        later,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_action_replaces_its_kind_and_keeps_other_veterans() {
        let mut orders = vec![];
        set_action(&mut orders, Action::RetireVeteran { unit: UnitId(1) });
        set_action(&mut orders, Action::RetireVeteran { unit: UnitId(2) });
        set_action(&mut orders, Action::Tomb { build: true });
        set_action(&mut orders, Action::Tomb { build: false });
        assert_eq!(orders.len(), 3);
        assert!(pending_retire(&orders, UnitId(1)) && pending_retire(&orders, UnitId(2)));
        assert_eq!(
            pending_action(&orders, "Tomb"),
            Some(&Action::Tomb { build: false })
        );
        clear_retire(&mut orders, UnitId(1));
        clear_action(&mut orders, "Tomb");
        assert_eq!(
            orders,
            vec![Order::Action {
                action: Action::RetireVeteran { unit: UnitId(2) }
            }]
        );
    }

    #[test]
    fn the_tomb_blocker_is_said_from_the_players_side() {
        assert_eq!(
            tomb_blocker_phrase("The Royal Tomb already stands in Thebes"),
            "It stands in Thebes"
        );
        assert_eq!(
            tomb_blocker_phrase("The Royal Tomb needs a city"),
            "You need a city first."
        );
    }
}
