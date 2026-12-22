//! The faction goal's one-time actions as the screens offer them: which action the viewer's faction has, the
//! row that offers it, the confirm (a plate) that orders it, and a received broadcast's free technologies.
//! Mirrors `app/src/goalActionModel.ts` (`goalActionState`, `goalDialogFor`, `goalDialogAvailable`,
//! `goalDialogBlocker`, `goalDialogHeading`, `goalDialogButton`, `goalDialogOrder`, `goalRow`),
//! `app/src/mobile/sheets/goalPlateText.ts` and the free-technology helpers of `app/src/goalActions.ts`
//! (`freeTechTarget`, `pickState`, `togglePick`). Every rule and number comes from the core's view
//! (`rules::actions::ActionsView`, `goals::spec`); this is only what the screens say about it.

use crate::founding::empire_of_player;
use crate::pickers::{item_name, unit_name};
use crate::plan::effective_production;
use legatum_core::diplomacy::RelationState;
use legatum_core::orders::Action;
use legatum_core::view::PlayerView;
use legatum_core::{Faction, Hex, Order, PlayerId, TechId, UnitId};
use serde::{Deserialize, Serialize};

/// What a goal plate weighs (TS `GoalDialog`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GoalDialog {
    Swarm,
    Sakoku,
    SakokuReopen,
    Broadcast,
    CallTheWild,
    RetireVeteran,
    Tomb,
    TombPause,
    ScorchedEarth,
}

/// The empire actions a faction goal can have (TS `GoalKind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GoalKind {
    Swarm,
    Sakoku,
    Broadcast,
    CallTheWild,
    Tomb,
    ScorchedEarth,
}

impl GoalKind {
    /// The `Action` tag this kind's order carries.
    fn tag(self) -> &'static str {
        match self {
            GoalKind::Swarm => "Swarm",
            GoalKind::Sakoku => "Sakoku",
            GoalKind::Broadcast => "Broadcast",
            GoalKind::CallTheWild => "CallTheWild",
            GoalKind::Tomb => "Tomb",
            GoalKind::ScorchedEarth => "ScorchedEarth",
        }
    }
}

/// The tag of an action (`"Swarm"`, `"RetireVeteran"`...), as the order's JSON names it.
pub fn action_tag(action: &Action) -> &'static str {
    match action {
        Action::Swarm => "Swarm",
        Action::Sakoku { .. } => "Sakoku",
        Action::Tomb { .. } => "Tomb",
        Action::Broadcast => "Broadcast",
        Action::ChooseFreeTechs { .. } => "ChooseFreeTechs",
        Action::RetireVeteran { .. } => "RetireVeteran",
        Action::PayAgeCard { .. } => "PayAgeCard",
        Action::CallTheWild => "CallTheWild",
        Action::ScorchedEarth => "ScorchedEarth",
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

/// The words of a goal (TS `FACTION_GOAL` and `SWARM_GOAL`, the parts the actions use).
struct GoalWords {
    name: &'static str,
    action: Option<&'static str>,
}

fn goal_words(faction: Faction, kind: Option<GoalKind>) -> GoalWords {
    if kind == Some(GoalKind::Swarm) {
        return GoalWords {
            name: "The New Fire",
            action: Some("Kindle the New Fire"),
        };
    }
    match faction {
        Faction::Egypt => GoalWords {
            name: "The Royal Tomb",
            action: Some("Build the Royal Tomb"),
        },
        Faction::Aztecs => GoalWords {
            name: "The New Fire",
            action: Some("Kindle the New Fire"),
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
        Faction::Russia => GoalWords {
            name: "Scorched Earth",
            action: Some("Enact Scorched Earth"),
        },
        Faction::Switzerland => GoalWords {
            name: "The Reserve",
            action: None,
        },
        Faction::India => GoalWords {
            name: "The Imperial Diwan",
            action: None,
        },
        Faction::Byzantium => GoalWords {
            name: "The Walls of Constantinople",
            action: None,
        },
        Faction::Germany => GoalWords {
            name: "Ruhr Foundries",
            action: None,
        },
        Faction::Mongols => GoalWords {
            name: "The Yam Network",
            action: None,
        },
        Faction::Rome => GoalWords {
            name: "Colonia Victrix",
            action: None,
        },
        Faction::Inca => GoalWords {
            name: "The Imperial Granaries",
            action: None,
        },
    }
}

/// The name of a faction's goal (TS `FACTION_GOAL[faction].name`).
pub fn goal_name(faction: Faction) -> &'static str {
    goal_words(faction, None).name
}

/// TS `factionGoalVp`.
pub fn goal_vp(faction: Faction) -> u32 {
    legatum_core::goals::spec(faction).vp
}

fn plural(n: i64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// TS `goalActionState`: the viewer's empire action (the faction's), why it can't be ordered, and whether it is.
pub fn goal_action_state(
    view: &PlayerView,
    orders: &[Order],
) -> Option<(GoalKind, Option<String>, bool)> {
    let a = &view.actions;
    let (kind, blocker) = if let Some(s) = &a.swarm {
        (GoalKind::Swarm, s.blocker.clone())
    } else if let Some(s) = &a.sakoku {
        (GoalKind::Sakoku, s.blocker.clone())
    } else if let Some(b) = &a.broadcast {
        (GoalKind::Broadcast, b.blocker.clone())
    } else if let Some(w) = &a.wild {
        (GoalKind::CallTheWild, w.blocker.clone())
    } else if let Some(t) = &a.tomb {
        (GoalKind::Tomb, t.blocker.clone())
    } else if let Some(s) = &a.scorched_earth {
        (GoalKind::ScorchedEarth, s.blocker.clone())
    } else {
        return None;
    };
    let ordered = pending_action(orders, kind.tag()).is_some();
    Some((kind, blocker, ordered))
}

/// TS `goalDialogFor`.
pub fn goal_dialog_for(view: &PlayerView, kind: GoalKind) -> GoalDialog {
    match kind {
        GoalKind::Swarm => GoalDialog::Swarm,
        GoalKind::Sakoku if view.actions.sakoku.as_ref().is_some_and(|s| s.closed) => {
            GoalDialog::SakokuReopen
        }
        GoalKind::Sakoku => GoalDialog::Sakoku,
        GoalKind::Broadcast => GoalDialog::Broadcast,
        GoalKind::CallTheWild => GoalDialog::CallTheWild,
        GoalKind::Tomb if view.actions.tomb.as_ref().is_some_and(|t| t.working) => {
            GoalDialog::TombPause
        }
        GoalKind::Tomb => GoalDialog::Tomb,
        GoalKind::ScorchedEarth => GoalDialog::ScorchedEarth,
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
        GoalDialog::Swarm => a.swarm.is_some(),
        GoalDialog::Sakoku => a.sakoku.as_ref().is_some_and(|s| !s.closed),
        GoalDialog::SakokuReopen => a.sakoku.as_ref().is_some_and(|s| s.closed),
        GoalDialog::Broadcast => a.broadcast.is_some(),
        GoalDialog::CallTheWild => a.wild.is_some(),
        GoalDialog::RetireVeteran => unit.is_some_and(|u| retire_entry(view, u).is_some()),
        GoalDialog::Tomb => a.tomb.as_ref().is_some_and(|t| !t.working),
        GoalDialog::TombPause => a.tomb.as_ref().is_some_and(|t| t.working),
        GoalDialog::ScorchedEarth => a.scorched_earth.is_some(),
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
        GoalDialog::Swarm => a.swarm.as_ref()?.blocker.clone(),
        GoalDialog::Sakoku => a.sakoku.as_ref()?.blocker.clone(),
        GoalDialog::SakokuReopen => None,
        GoalDialog::Broadcast => a.broadcast.as_ref()?.blocker.clone(),
        GoalDialog::CallTheWild => a.wild.as_ref()?.blocker.clone(),
        GoalDialog::Tomb | GoalDialog::TombPause => a.tomb.as_ref()?.blocker.clone(),
        GoalDialog::ScorchedEarth => a.scorched_earth.as_ref()?.blocker.clone(),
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
        GoalDialog::Swarm => "Kindle the New Fire?",
        GoalDialog::ScorchedEarth => "Enact Scorched Earth?",
        GoalDialog::Sakoku => "Close the country?",
        GoalDialog::SakokuReopen => "Reopen the country?",
        GoalDialog::Broadcast => "Share the Learning?",
        GoalDialog::CallTheWild => "Raise the Warbands?",
        GoalDialog::RetireVeteran => "Retire this veteran?",
    }
}

fn dialog_kind(dialog: GoalDialog) -> Option<GoalKind> {
    match dialog {
        GoalDialog::Swarm => Some(GoalKind::Swarm),
        GoalDialog::Sakoku | GoalDialog::SakokuReopen => Some(GoalKind::Sakoku),
        GoalDialog::Broadcast => Some(GoalKind::Broadcast),
        GoalDialog::CallTheWild => Some(GoalKind::CallTheWild),
        GoalDialog::Tomb | GoalDialog::TombPause => Some(GoalKind::Tomb),
        GoalDialog::ScorchedEarth => Some(GoalKind::ScorchedEarth),
        GoalDialog::RetireVeteran => None,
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
        GoalDialog::Sakoku => "Close the country".into(),
        GoalDialog::SakokuReopen => "Reopen the country".into(),
        _ => goal_words(faction, dialog_kind(dialog))
            .action
            .unwrap_or_default()
            .into(),
    }
}

/// TS `goalDialogScores`: pausing the tomb or reopening the country scores nothing.
pub fn goal_dialog_scores(dialog: GoalDialog) -> bool {
    !matches!(dialog, GoalDialog::TombPause | GoalDialog::SakokuReopen)
}

/// TS `goalDialogOrder`: the action the plate orders (the goal row's queued line is its trace, so no line is said).
pub fn goal_dialog_order(dialog: GoalDialog, unit: Option<UnitId>) -> Option<Action> {
    Some(match dialog {
        GoalDialog::RetireVeteran => Action::RetireVeteran { unit: unit? },
        GoalDialog::Tomb => Action::Tomb { build: true },
        GoalDialog::TombPause => Action::Tomb { build: false },
        GoalDialog::Sakoku => Action::Sakoku { close: true },
        GoalDialog::SakokuReopen => Action::Sakoku { close: false },
        GoalDialog::Swarm => Action::Swarm,
        GoalDialog::ScorchedEarth => Action::ScorchedEarth,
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
        /// The ordered action in the present tense ("Kindling the New Fire"): the row's title once ordered.
        doing: String,
        vp: u32,
        scores: bool,
        /// A standing switch, not a one-time action (pause or resume the Royal Tomb, reopen the country): it is
        /// offered from the game menu, not over the turn button.
        toggle: bool,
        /// Ordered this turn: a tap on its × cancels it.
        ordered: bool,
        /// Why it can't be ordered now (the row is then not tappable).
        why: Option<String>,
        progress: Option<String>,
    },
    /// The goal's work stands somewhere (the Royal Tomb, built): whoever holds it scores.
    Standing {
        goal_name: String,
        vp: u32,
        held: bool,
        line: String,
        at: Hex,
    },
    /// Sparta: a veteran to retire (`unit`), or why none can be.
    Retire {
        goal_name: String,
        vp: u32,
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
    if view.finished || !me.alive {
        return None;
    }
    let vp = goal_vp(me.faction);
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
            goal_name: goal_words(me.faction, None).name.into(),
            vp,
            unit: free.first().map(|v| v.unit),
            again: !retiring.is_empty(),
            retired: r.retired,
            target: r.target,
            why,
            retiring,
        });
    };
    let words = goal_words(me.faction, Some(kind));
    let tomb = view.actions.tomb.as_ref();
    if kind == GoalKind::Tomb
        && tomb.is_some_and(|t| t.tomb.is_some())
        && let Some(standing) = view.royal_tombs.iter().find(|g| g.of == view.me)
    {
        let held = standing.holder == view.me;
        return Some(GoalRow::Standing {
            goal_name: words.name.into(),
            vp,
            held,
            at: standing.at,
            line: if held {
                format!("It stands in {}", standing.name)
            } else {
                format!(
                    "{} holds it in {}. Retake the city.",
                    empire_of_player(view, standing.holder),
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
    let sakoku_closed = view.actions.sakoku.as_ref().is_some_and(|s| s.closed);
    let label = match kind {
        GoalKind::Sakoku if sakoku_closed => "Reopen the country".to_string(),
        GoalKind::Sakoku => "Close the country".to_string(),
        GoalKind::Tomb if tomb.is_some_and(|t| t.working) => "Pause the Royal Tomb".into(),
        GoalKind::Tomb if tomb.is_some_and(|t| t.turns > 0) => "Resume the Royal Tomb".into(),
        _ => words.action.unwrap_or_default().into(),
    };
    let doing = match kind {
        GoalKind::Swarm => "Kindling the New Fire",
        GoalKind::Sakoku if sakoku_closed => "Reopening the country",
        GoalKind::Sakoku => "Closing the country",
        GoalKind::Broadcast => "Sharing the Learning",
        GoalKind::CallTheWild => "Raising the Warbands",
        GoalKind::Tomb if tomb.is_some_and(|t| t.working) => "Pausing the Royal Tomb",
        GoalKind::Tomb if tomb.is_some_and(|t| t.turns > 0) => "Resuming the Royal Tomb",
        GoalKind::Tomb => "Building the Royal Tomb",
        GoalKind::ScorchedEarth => "Enacting Scorched Earth",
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
        GoalKind::Sakoku => view.faction_goal.as_ref().map(|g| g.label.clone()),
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
        GoalKind::ScorchedEarth => view.actions.scorched_earth.as_ref().map(|s| {
            format!(
                "{} of {} standing tile improvements.",
                s.standing, s.required
            )
        }),
        _ => None,
    };
    let why = match (&why, kind, view.actions.swarm.as_ref()) {
        (Some(_), GoalKind::Swarm, Some(s)) => Some(format!(
            "{} of {} population to spare: every city keeps 1.",
            s.spare, s.population
        )),
        _ => why,
    };
    Some(GoalRow::Action {
        kind,
        dialog,
        goal_name: if kind == GoalKind::Sakoku {
            "Sakoku".into()
        } else {
            words.name.into()
        },
        label,
        doing,
        vp,
        scores: goal_dialog_scores(dialog),
        toggle: matches!(dialog, GoalDialog::TombPause | GoalDialog::SakokuReopen)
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

/// TS `sakokuDiffusion`: the technologies researchable now that others already know, and the Science the
/// diffusion discount saves on them.
fn sakoku_diffusion(view: &PlayerView) -> (i64, i64) {
    let (mut techs, mut science) = (0, 0);
    for t in &view.research.available {
        let saved: i64 = -t
            .cost
            .parts
            .iter()
            .filter(|(label, _)| label.starts_with("Tech diffusion"))
            .map(|(_, n)| *n as i64)
            .sum::<i64>();
        if saved > 0 {
            techs += 1;
            science += saved;
        }
    }
    (techs, science)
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
    let vp = goal_vp(faction);
    let a = &view.actions;
    let when = "It happens when the turn ends. You can cancel it until then.".to_string();
    let kept = format!("+{vp} VP, kept for good");
    let own_cities = || {
        let mut c: Vec<_> = view.cities.iter().filter(|c| c.owner == view.me).collect();
        c.sort_by_key(|c| c.id);
        c
    };
    let city_name = |id| {
        view.cities
            .iter()
            .find(|c| c.id == id)
            .map(|c| c.name.clone())
    };
    let (gains, costs, notes, rows): (Vec<String>, Vec<String>, Vec<String>, Vec<PlateRow>) =
        match dialog {
            GoalDialog::Swarm => {
                let s = a.swarm.as_ref()?;
                let rows: Vec<PlateRow> = s
                    .cities
                    .iter()
                    .filter_map(|c| {
                        let city = view.cities.iter().find(|x| x.id == c.city)?;
                        Some(PlateRow {
                            name: city.name.clone(),
                            what: format!(
                                "−{} population · {} → {}",
                                c.lost, city.population, c.population
                            ),
                            tone: "cost",
                        })
                    })
                    .collect();
                let tiles: usize = s.cities.iter().map(|c| c.tiles.len()).sum();
                let shrink = plural(rows.len() as i64, "city shrinks", "cities shrink");
                let tiles = if tiles > 0 {
                    format!(
                        ", and {} to the map",
                        plural(tiles as i64, "tile returns", "tiles return")
                    )
                } else {
                    String::new()
                };
                (
                    vec![kept],
                    vec![
                        format!(
                            "Offer {} population, biggest cities first; every city keeps 1",
                            s.population
                        ),
                        format!("{shrink}{tiles}"),
                    ],
                    vec![],
                    rows,
                )
            }
            GoalDialog::Sakoku => {
                let (techs, science) = sakoku_diffusion(view);
                let target = a.sakoku.as_ref().map_or(0, |s| s.target);
                (
                    vec![format!("+{vp} VP after {target} turns closed")],
                    vec![
                        "You can't declare war or join an Alliance".into(),
                        if techs > 0 {
                            format!(
                                "Technologies others know stop getting cheaper: {} {science} more Science",
                                plural(techs, "technology costs", "technologies cost")
                            )
                        } else {
                            "Technologies others know stop getting cheaper for you".into()
                        },
                        "No foreign unit may enter your land at Peace".into(),
                    ],
                    vec![],
                    vec![],
                )
            }
            GoalDialog::SakokuReopen => {
                let s = a.sakoku.as_ref()?;
                let turns = plural(s.turns as i64, "closed turn", "closed turns");
                (
                    vec!["War, Alliances and tech diffusion again".into()],
                    vec![if s.holding {
                        format!("−{vp} VP now, and your {turns} are lost")
                    } else {
                        format!("Your {turns} are lost")
                    }],
                    vec![],
                    vec![],
                )
            }
            GoalDialog::Broadcast => {
                let b = a.broadcast.as_ref()?;
                let receivers: Vec<PlayerId> = b
                    .receivers
                    .iter()
                    .copied()
                    .filter(|id| view.players.iter().any(|p| p.id == *id))
                    .collect();
                (
                    vec![kept],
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
                        format!("+{vp} VP while every city has a camp"),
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
                let site = t.site.and_then(city_name);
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
                    vec![format!(
                        "Once built: +{vp} VP while you hold {}",
                        site.unwrap_or_else(|| "its city".into())
                    )],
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
            GoalDialog::ScorchedEarth => {
                let s = a.scorched_earth.as_ref()?;
                let mut costs = vec![format!(
                    "{} destroyed",
                    plural(
                        s.improvements as i64,
                        "tile improvement",
                        "tile improvements"
                    )
                )];
                if s.strategic_deposits > 0 {
                    costs.push(format!(
                        "{} {} supply bonus until rebuilt",
                        plural(
                            s.strategic_deposits as i64,
                            "strategic deposit loses",
                            "strategic deposits lose"
                        ),
                        if s.strategic_deposits == 1 {
                            "its"
                        } else {
                            "their"
                        }
                    ));
                }
                (vec![kept], costs, vec![], vec![])
            }
            GoalDialog::RetireVeteran => {
                let r = a.retire.as_ref()?;
                let unit_id = unit?;
                let after = r.target.min(r.retired + 1);
                let retiree = view.units.iter().find(|u| u.id == unit_id);
                let entry = retire_entry(view, unit_id);
                let name = retiree.map_or("veteran", |u| unit_name(view, u.owner, u.kind));
                let city = retiree.and_then(|u| view.cities.iter().find(|c| c.pos == u.pos));
                let goal = goal_words(faction, None).name;
                let detail = entry.map_or(String::new(), |e| match city {
                    Some(c) => format!(" (level {}, in {})", e.level, c.name),
                    None => format!(" (level {})", e.level),
                });
                (
                    vec![if after >= r.target {
                        format!("{kept}: the last veteran owed")
                    } else {
                        format!("{after} of {} retired toward {goal}", r.target)
                    }],
                    vec![format!("Your {name}{detail} leaves the army for good")],
                    vec![],
                    vec![],
                )
            }
        };
    let kicker = match dialog {
        GoalDialog::Sakoku | GoalDialog::SakokuReopen => "Sakoku".to_string(),
        _ => goal_words(faction, dialog_kind(dialog)).name.to_string(),
    };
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
            name: legatum_core::data::tech_name(o.tech).into(),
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
