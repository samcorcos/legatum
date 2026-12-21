//! The unit orders beyond moving, founding, skipping and sleeping (`plans/native-client.md`, Phase 2b): veteran
//! promotions, upgrades and Siege, Heal (rest until healed), Pillage, Disband, auto-explore, auto-fire, ranged shots
//! on a tap, routes with stops, a captured city's raze toggle, and the Declare War prompt when a unit attacks an
//! empire you are at Peace with. Swift sends `{"m": "unit_order", "do": "upgrade"}`; the tray's buttons and their
//! refusals come back on the selected unit (`UnitOrders`), and the prompt on the snapshot (`war_prompt`).
//!
//! The legality is the core's: every button that may be refused asks `validate` with the order in the plan, and
//! says the core's reason, cut to a few words (`short_blocker`). The choices are the core's view fields
//! (`promotion_choices`, `upgrade_to`, `siege_offer`, `pillage`, `resting_heal`). The web's TypeScript for them is in
//! `legatum_client::unit_orders`.
//!
//! A child of `session`, so it works on the session's own state without widening it.

use super::*;
use legatum_client::doomed::{city_fire_is_lethal, upgrade_saves};
use legatum_client::unit_orders::{
    RazeOffer, RazeStep, exploring_units, heal_blocker, heal_forecast, is_exploring, join_route,
    may_shoot, pending_promotion, pillage_gain, promotion_note, raze_offered, raze_step, route_leg,
    set_promotion, set_raze, shoots_on_tap, short_blocker, turns_to_heal, waypoint_route,
};
use legatum_core::rules::promotion::{perk_name, perk_summary};
use legatum_core::{Automation, StandingOrder, TeamId, VeteranPerk};

/// The tray shows at most this many buttons; the rest go in its More pop-up (with More, two rows of three).
const TRAY_BUTTONS: usize = 5;

/// One request about the selected unit, a captured city or the war prompt (`{"m": "unit_order", "do": ...}`).
#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum UnitRequest {
    /// Choose one of the selected unit's two veteran perks (free: the unit still acts).
    Promote { perk: VeteranPerk },
    /// Put the promotion off for this turn: the tray shows the unit's orders, with Promote among them.
    PutOffPromotion,
    /// Bring the promotion back (the Promote button).
    ShowPromotion,
    /// Upgrade the unit when the turn ends, or take that back.
    Upgrade,
    /// Buy Siege for the unit, or take that back.
    Siege,
    /// Disband the unit when the turn ends, or take that back.
    Disband,
    /// Pillage the tile the unit stands on, or take that back.
    Pillage,
    /// Rest until healed (`SleepUnit { until_healed }`).
    Heal,
    /// Turn the unit's auto-fire from its city on or off.
    AutoFire,
    /// Turn auto-explore on or off.
    Explore,
    /// Taps add stops to the unit's route (`on`), or stop adding them.
    Stops { on: bool },
    /// The prompt's Declare War: queue the declaration, and the attack if the War starts this turn.
    DeclareWar,
    /// The prompt's Keep the peace: nothing is queued.
    KeepPeace,
    /// Raze one of your captured cities (`razing`), or stop razing it. Asking for what it already does takes this
    /// turn's order back.
    Raze { city: CityId, razing: bool },
}

/// What the unit orders keep between requests, for this turn only.
#[derive(Debug, Default)]
pub(crate) struct UnitOrderState {
    /// The Declare War prompt, while it is open.
    war: Option<WarAsk>,
    /// The unit whose route a tap adds a stop to.
    stops: Option<UnitId>,
    /// Units whose promotion the player put off this turn.
    put_off: Vec<UnitId>,
}

/// The attack that opened the war prompt.
#[derive(Clone, Copy, Debug)]
struct WarAsk {
    team: TeamId,
    unit: UnitId,
    target: Hex,
    /// The unit would fire at the target rather than walk in.
    ranged: bool,
}

/// One button of the unit tray (or a line of its More pop-up).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UnitAction {
    /// What the button sends: `{"m": "unit_order", "do": key}`, except `cancel`, `skip`, `sleep` (their own requests).
    pub key: &'static str,
    pub label: String,
    /// What it costs or pays, quietly under the label ("40 Gold", "+30 Gold").
    pub sub: Option<String>,
    /// Why it cannot be given now, in a few words (the button is greyed).
    pub why: Option<String>,
    /// The core's full reason, for VoiceOver and the More pop-up.
    pub why_full: Option<String>,
    /// This turn's order (or the unit's standing order) is this one.
    pub on: bool,
    /// Ask first, with this question (Disband).
    pub confirm: Option<String>,
}

impl UnitAction {
    fn new(key: &'static str, label: impl Into<String>) -> Self {
        Self {
            key,
            label: label.into(),
            sub: None,
            why: None,
            why_full: None,
            on: false,
            confirm: None,
        }
    }

    fn sub(mut self, sub: Option<String>) -> Self {
        self.sub = sub;
        self
    }

    fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    fn refused(mut self, why: Option<String>) -> Self {
        self.why = why.as_deref().map(short_blocker);
        self.why_full = why;
        self
    }
}

/// A veteran perk the unit can choose.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PerkChoice {
    pub perk: VeteranPerk,
    pub name: &'static str,
    /// What it does, in one line ("+15% defence").
    pub summary: &'static str,
}

/// The selected unit's promotion, while one waits to be chosen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PromotionOffer {
    pub choices: Vec<PerkChoice>,
    /// The quiet line under the choices ("Free. The unit still acts and keeps it when it upgrades.").
    pub note: String,
    /// The choice is the tray now (false once put off this turn: Promote is then one of the buttons).
    pub open: bool,
}

/// The selected unit's orders beyond the map taps, for the tray.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct UnitOrders {
    /// The tray's buttons, in order.
    pub actions: Vec<UnitAction>,
    /// The More pop-up's lines (rare orders, and orders that cannot be given now with the reason).
    pub more: Vec<UnitAction>,
    pub promotion: Option<PromotionOffer>,
    /// What the unit was told this turn (or stands doing), in words; None when it waits for orders.
    pub status: Option<String>,
    /// Taps add stops to its route now.
    pub adding_stops: bool,
}

/// Declare War on an empire you are at Peace with, asked when a unit attacks it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WarPrompt {
    /// The empire, as the race names it ("Rome").
    pub empire: String,
    /// What happens to the attack ("War starts now. Your Archer fires on their Warrior this turn.").
    pub attack: Option<String>,
    /// Why War cannot be declared now (then only Keep the peace is offered).
    pub blocked: Option<String>,
    /// The filled button's words ("Declare War and attack").
    pub confirm: String,
}

/// The raze toggle on the open city page, for a city you captured.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RazeControl {
    pub city: CityId,
    /// Where it stands after this turn's orders.
    pub step: RazeStep,
    /// False for an original capital: it can never be razed (`why` says so).
    pub allowed: bool,
    pub why: Option<String>,
    /// One line on what razing does, in the board game's words.
    pub rule: String,
}

/// What the unit orders add to the snapshot.
#[derive(Debug, Default, Serialize)]
pub struct UnitOrderSnapshot {
    pub war_prompt: Option<WarPrompt>,
    /// The open city page's raze toggle, when the city is one you captured.
    pub raze: Option<RazeControl>,
}

/// TS `warDeclaration`: the declaration to queue on `team`, or why there is none.
fn war_declaration(
    view: &PlayerView,
    team: TeamId,
) -> Result<&legatum_core::diplomacy::DiplomaticAction, String> {
    let all: Vec<_> = view
        .diplomacy
        .actions
        .iter()
        .filter(|a| matches!(a.order, Order::DeclareWar { against, .. } if against == team))
        .collect();
    let plain = all
        .iter()
        .find(|a| matches!(a.order, Order::DeclareWar { breach: false, .. }));
    let breach = all
        .iter()
        .find(|a| matches!(a.order, Order::DeclareWar { breach: true, .. }));
    if let Some(a) = plain.filter(|a| a.blocked_reason.is_none()) {
        return Ok(a);
    }
    if let Some(a) = breach.filter(|a| a.blocked_reason.is_none()) {
        return Ok(a);
    }
    let why = plain
        .and_then(|a| a.blocked_reason.clone())
        .or_else(|| breach.and_then(|a| a.blocked_reason.clone()))
        .unwrap_or_else(|| "War cannot be declared on this empire now".into());
    Err(one_sentence(&why))
}

/// The team at Peace whose unit or city is on `h` (TS `peacefulAt`, military units first).
fn peaceful_team_at(view: &PlayerView, h: Hex) -> Option<(TeamId, legatum_core::PlayerId)> {
    let peaceful = |owner| {
        legatum_client::rel::team_of(view, owner)
            .filter(|t| *t != view.team && !legatum_client::rel::at_war(view, owner))
    };
    let mut units: Vec<&UnitView> = view.units.iter().filter(|u| u.pos == h).collect();
    units.sort_by_key(|u| !u.military);
    units
        .iter()
        .find_map(|u| peaceful(u.owner).map(|t| (t, u.owner)))
        .or_else(|| {
            view.cities
                .iter()
                .find(|c| c.pos == h)
                .and_then(|c| peaceful(c.owner).map(|t| (t, c.owner)))
        })
}

/// War on `team` is queued this turn.
fn war_queued(orders: &[Order], team: TeamId) -> bool {
    orders
        .iter()
        .any(|o| matches!(o, Order::DeclareWar { against, .. } if *against == team))
}

impl ClientSession {
    pub(crate) fn unit_order(&mut self, request: UnitRequest) -> Result<(), String> {
        match request {
            UnitRequest::DeclareWar => return self.declare_war(),
            UnitRequest::KeepPeace => {
                self.unit_orders.war = None;
                return Ok(());
            }
            UnitRequest::Raze { city, razing } => {
                let Some(c) = self
                    .view
                    .cities
                    .iter()
                    .find(|c| c.id == city && c.owner == self.view.me)
                    .cloned()
                else {
                    self.notice = Some("That city is not yours.".into());
                    return Ok(());
                };
                match raze_offered(&c) {
                    RazeOffer::Yes => {
                        self.edit_plan(|plan, _| set_raze(&mut plan.orders, &c, razing))?
                    }
                    RazeOffer::Capital => {
                        self.notice = Some("An original capital can't be razed.".into())
                    }
                    RazeOffer::No => {
                        self.notice = Some("Only a city you captured can be razed.".into())
                    }
                }
                return Ok(());
            }
            _ => {}
        }
        let Some(unit) = self.selected_unit().cloned() else {
            self.notice = Some("Select a unit first.".into());
            return Ok(());
        };
        let pending = self.plan.pending_unit_order(unit.id).cloned();
        let id = unit.id;
        match request {
            UnitRequest::Promote { perk } => {
                if !unit.promotion_choices.is_some_and(|c| c.contains(&perk)) {
                    self.notice = Some("That promotion is not on offer.".into());
                    return Ok(());
                }
                self.edit_plan(|plan, _| set_promotion(&mut plan.orders, id, perk))?;
                self.unit_orders.put_off.retain(|u| *u != id);
            }
            UnitRequest::PutOffPromotion => {
                if !self.unit_orders.put_off.contains(&id) {
                    self.unit_orders.put_off.push(id);
                }
            }
            UnitRequest::ShowPromotion => self.unit_orders.put_off.retain(|u| *u != id),
            UnitRequest::Upgrade => {
                self.toggle(id, &pending, Order::UpgradeUnit { unit: id }, false)?
            }
            UnitRequest::Siege => {
                self.toggle(id, &pending, Order::UpgradeSiege { unit: id }, false)?
            }
            UnitRequest::Disband => {
                self.toggle(id, &pending, Order::DisbandUnit { unit: id }, false)?
            }
            UnitRequest::Pillage => {
                self.toggle(id, &pending, Order::Pillage { unit: id }, false)?
            }
            UnitRequest::Heal => {
                if let Some(why) = heal_blocker(&unit) {
                    self.notice = Some(why.into());
                } else {
                    self.toggle(
                        id,
                        &pending,
                        Order::SleepUnit {
                            unit: id,
                            until_healed: true,
                        },
                        true,
                    )?
                }
            }
            UnitRequest::AutoFire => {
                let enabled = match &pending {
                    Some(Order::SetAutoFire { enabled, .. }) => !enabled,
                    _ => unit.standing_order != Some(StandingOrder::AutoFire),
                };
                self.queue(
                    id,
                    Order::SetAutoFire {
                        unit: id,
                        enabled,
                        target: None,
                    },
                    enabled,
                )?;
            }
            UnitRequest::Explore => {
                let automation =
                    (!is_exploring(&unit, &self.plan.orders)).then_some(Automation::Explore);
                self.queue(
                    id,
                    Order::SetAutomation {
                        unit: id,
                        automation,
                        path: Vec::new(),
                        stop_reason: None,
                    },
                    automation.is_some(),
                )?;
            }
            UnitRequest::Stops { on } => {
                if !on {
                    self.unit_orders.stops = None;
                } else if waypoint_route(&self.plan.orders, id).is_some()
                    || matches!(pending, Some(Order::MoveUnit { .. }))
                {
                    self.unit_orders.stops = Some(id);
                    self.tap = None;
                } else {
                    self.notice = Some("Give it a route first: tap where it should go.".into());
                }
            }
            UnitRequest::DeclareWar | UnitRequest::KeepPeace | UnitRequest::Raze { .. } => {}
        }
        Ok(())
    }

    /// Give `order` to the unit, or take it back when it is already its order this turn.
    fn toggle(
        &mut self,
        unit: UnitId,
        pending: &Option<Order>,
        order: Order,
        advance: bool,
    ) -> Result<(), String> {
        if pending.as_ref() == Some(&order) {
            self.plan.clear_unit_order(unit);
            return Ok(());
        }
        self.queue(unit, order, advance)
    }

    /// Queue a unit's order, kept only if the core accepts it; with `advance`, the next unit waiting is selected.
    fn queue(&mut self, unit: UnitId, order: Order, advance: bool) -> Result<(), String> {
        if advance {
            return self.give(unit, order);
        }
        self.edit_plan(|plan, _| {
            plan.set_unit_order(order).expect("a unit action");
        })?;
        if self.notice.is_none() {
            self.tap = None;
        }
        Ok(())
    }

    /// Why the core would refuse `order` for its unit now (with this turn's other orders), in its words.
    fn refusal(&self, order: Order) -> Option<String> {
        let mut next = self.plan.clone();
        next.set_unit_order(order).ok()?;
        let at = next.orders.len() - 1;
        let errors = self.validate(&next.orders).ok()?;
        errors
            .into_iter()
            .find(|e| e.index == at)
            .map(|e| sentence(&e.message))
    }

    /// A tap the unit orders take before the usual move and attack: a stop added to a route, a ranged shot, or the
    /// war prompt (a tap while it is open puts it away). Returns true when the tap was used here.
    pub(crate) fn unit_order_tap(&mut self, hex: Hex) -> Result<bool, String> {
        if self.unit_orders.war.take().is_some() {
            return Ok(true);
        }
        let Some(unit) = self.selected_unit().cloned() else {
            return Ok(false);
        };
        if self.unit_orders.stops == Some(unit.id) {
            self.add_stop(&unit, hex)?;
            return Ok(true);
        }
        self.unit_orders.stops = None;
        if shoots_on_tap(&self.view, &unit, hex) {
            if !may_shoot(&self.view, &unit) {
                let name = unit_name(&self.view, unit.owner, unit.kind);
                self.tap = None;
                self.notice = Some(if unit.moves_left <= 0 {
                    format!("{name} has no moves left to shoot this turn.")
                } else {
                    format!("{name} can't shoot from here.")
                });
                return Ok(true);
            }
            let context = TapOrder {
                unit: unit.id,
                seat: self.me,
                turn: self.view.turn,
                mode: TapMode::Ranged,
                target: hex,
            };
            match tap_order(self.tap.as_ref(), Some(context), Some(unit.pos), hex) {
                TapAction::Select => self.select_at(hex),
                TapAction::Preview { order } => self.tap = Some(order),
                TapAction::Confirm { .. } => self.confirm()?,
            }
            return Ok(true);
        }
        if unit.military
            && matches!(
                pointer_intent(&self.view, Some(&unit), hex, TapMode::Normal),
                PointerIntent::Peaceful
            )
            && let Some((team, _)) = peaceful_team_at(&self.view, hex)
        {
            self.tap = None;
            let ranged = !legatum_core::data::attacks_in_melee(unit.kind)
                && unit.ranged > 0
                && (1..=unit.range).contains(&unit.pos.distance(hex));
            let now =
                war_declaration(&self.view, team).is_ok_and(|a| a.effective_turn == self.view.turn);
            if war_queued(&self.plan.orders, team) {
                if now {
                    let order = if ranged {
                        Order::RangedAttack {
                            unit: unit.id,
                            target: hex,
                        }
                    } else {
                        Order::MoveUnit {
                            unit: unit.id,
                            to: hex,
                        }
                    };
                    self.give(unit.id, order)?;
                } else {
                    self.notice = Some(format!(
                        "War with {} starts next turn. You can attack then.",
                        empire_of_team(&self.view, team)
                    ));
                }
                return Ok(true);
            }
            self.unit_orders.war = Some(WarAsk {
                team,
                unit: unit.id,
                target: hex,
                ranged,
            });
            return Ok(true);
        }
        Ok(false)
    }

    /// TS `addWaypointSelected`: the next leg from the end of the unit's route to `hex`, joined on; the order keeps
    /// exactly this route (`stop_on_block`). A tap on the unit's own tile, or on the route's end, stops adding.
    fn add_stop(&mut self, unit: &UnitView, hex: Hex) -> Result<(), String> {
        let base: Vec<Hex> = match self.plan.pending_unit_order(unit.id) {
            Some(Order::MoveUnitPath { path, .. }) => path.clone(),
            Some(Order::MoveUnit { to, .. }) => self.route(unit.id, *to).path.unwrap_or_default(),
            _ => Vec::new(),
        };
        let end = base.last().copied().unwrap_or(unit.pos);
        if hex == unit.pos || hex == end {
            self.unit_orders.stops = None;
            return Ok(());
        }
        if legatum_client::intent::enemy_at(&self.view, end) {
            self.notice = Some("This route already ends in an attack.".into());
            return Ok(());
        }
        if peaceful_team_at(&self.view, hex).is_some() {
            self.notice = Some("You are at Peace with them, so the route can't stop there.".into());
            return Ok(());
        }
        let Some(leg) = route_leg(&self.view, unit, end, hex) else {
            self.notice = Some(format!(
                "{} can't get there.",
                unit_name(&self.view, unit.owner, unit.kind)
            ));
            return Ok(());
        };
        let path = join_route(unit.pos, &base, &leg);
        let Some(&to) = path.last() else {
            self.plan.clear_unit_order(unit.id);
            self.unit_orders.stops = None;
            return Ok(());
        };
        self.queue(
            unit.id,
            Order::MoveUnitPath {
                unit: unit.id,
                to,
                path,
                stop_on_block: true,
            },
            false,
        )
    }

    /// The prompt's Declare War: the declaration, the attack with it when the War starts this turn (a plain
    /// `MoveUnit`: the core finds the way once War opens the border), or only the declaration.
    fn declare_war(&mut self) -> Result<(), String> {
        let Some(ask) = self.unit_orders.war.take() else {
            return Ok(());
        };
        let action = match war_declaration(&self.view, ask.team) {
            Ok(a) => a.clone(),
            Err(why) => {
                self.notice = Some(why);
                return Ok(());
            }
        };
        let now = action.effective_turn == self.view.turn;
        let attack = match (now, ask.ranged) {
            (true, true) => Some(Order::RangedAttack {
                unit: ask.unit,
                target: ask.target,
            }),
            (true, false) | (false, false) => Some(Order::MoveUnit {
                unit: ask.unit,
                to: ask.target,
            }),
            (false, true) => None,
        };
        let team = ask.team;
        self.edit_plan(|plan, _| {
            plan.orders
                .retain(|o| !matches!(o, Order::DeclareWar { against, .. } if *against == team));
            plan.orders.push(action.order.clone());
        })?;
        if self.notice.is_some() {
            return Ok(());
        }
        match attack {
            Some(order) if now => self.give(ask.unit, order),
            _ => Ok(()),
        }
    }

    /// The exploring units' orders for the turn (TS `addAutomatedOrders`): each takes its next step toward the
    /// unexplored, planned from this player's view, or stops exploring when nothing is left to reach.
    pub(crate) fn explore_orders(&self) -> Vec<Order> {
        let units = exploring_units(&self.view, &self.plan.orders);
        let mut orders: Vec<Order> = self
            .plan
            .orders
            .iter()
            .filter(|o| !legatum_client::plan::unit_action(o).is_some_and(|u| units.contains(&u)))
            .cloned()
            .collect();
        for unit in units {
            orders.push(legatum_ai::explore_step(&self.view, unit).unwrap_or(
                Order::SetAutomation {
                    unit,
                    automation: None,
                    path: Vec::new(),
                    stop_reason: Some(legatum_core::ExploreStopReason::Complete),
                },
            ));
        }
        orders
    }

    /// The selected unit's buttons, More lines, promotion and status (TS `unitOrbs`, `splitOrbs`).
    pub(crate) fn unit_orders_of(&self, unit: &UnitView) -> UnitOrders {
        let view = &self.view;
        let orders = &self.plan.orders;
        let pending = self.plan.pending_unit_order(unit.id);
        let locked = unit.occupation_lock.is_some();
        let id = unit.id;
        let name = unit_name(view, unit.owner, unit.kind);
        let mut all: Vec<UnitAction> = Vec::new();
        let mut more: Vec<UnitAction> = Vec::new();

        let promotion = unit
            .promotion_choices
            .filter(|_| pending_promotion(orders, id).is_none())
            .map(|choices| PromotionOffer {
                choices: choices
                    .iter()
                    .map(|&perk| PerkChoice {
                        perk,
                        name: perk_name(perk),
                        summary: perk_summary(perk),
                    })
                    .collect(),
                note: promotion_note(unit),
                open: !self.unit_orders.put_off.contains(&id),
            });
        if promotion.as_ref().is_some_and(|p| !p.open) {
            all.push(UnitAction::new("show_promotion", "Promote"));
        }

        let doomed = city_fire_is_lethal(view, unit);
        let upgrade_queued = matches!(pending, Some(Order::UpgradeUnit { .. }));
        if let Some(to) = unit
            .upgrade_to
            .filter(|_| !doomed || upgrade_saves(view, unit))
        {
            let cost = unit
                .upgrade_breakdown
                .as_ref()
                .map(|b| b.total)
                .or(unit.upgrade_cost)
                .filter(|c| *c > 0);
            let why = (!upgrade_queued)
                .then(|| self.refusal(Order::UpgradeUnit { unit: id }))
                .flatten();
            let action = UnitAction::new("upgrade", "Upgrade")
                .sub(cost.map(|c| format!("{c} Gold")))
                .on(upgrade_queued)
                .refused(why);
            let action = UnitAction {
                why_full: action
                    .why_full
                    .clone()
                    .or_else(|| Some(format!("Upgrade to {}.", unit_name(view, unit.owner, to)))),
                ..action
            };
            if action.why.is_some() {
                more.push(action);
            } else {
                all.push(action);
            }
        }
        if let Some(offer) = unit.siege_offer.as_ref().filter(|_| !doomed) {
            let queued = matches!(pending, Some(Order::UpgradeSiege { .. }));
            let why = (!queued)
                .then(|| {
                    offer
                        .blocker
                        .clone()
                        .or_else(|| self.refusal(Order::UpgradeSiege { unit: id }))
                })
                .flatten();
            let action = UnitAction::new("siege", "Siege")
                .sub((offer.price.total > 0).then(|| format!("{} Gold", offer.price.total)))
                .on(queued)
                .refused(why);
            if action.why.is_some() {
                more.push(action);
            } else {
                all.push(action);
            }
        }
        if !doomed {
            if unit.hp < 100 {
                let healing = matches!(
                    pending,
                    Some(Order::SleepUnit {
                        until_healed: true,
                        ..
                    })
                );
                let why = (!healing)
                    .then(|| heal_blocker(unit).map(str::to_string))
                    .flatten();
                let mut action =
                    UnitAction::new("heal", "Heal")
                        .sub(turns_to_heal(unit).map(|t| {
                            format!("Full in {t} {}", if t == 1 { "turn" } else { "turns" })
                        }))
                        .on(healing)
                        .refused(why.clone());
                if why.is_some() {
                    action.why = Some("Can't heal here".into());
                } else {
                    action.why_full = heal_forecast(unit);
                }
                all.push(action);
            }
            if unit.pillage.is_some() && !locked {
                let queued = matches!(pending, Some(Order::Pillage { .. }));
                let why = (!queued)
                    .then(|| self.refusal(Order::Pillage { unit: id }))
                    .flatten();
                all.push(
                    UnitAction::new("pillage", "Pillage")
                        .sub(pillage_gain(unit))
                        .on(queued)
                        .refused(why),
                );
            }
            if legatum_core::data::can_auto_explore(unit.kind) && !locked {
                let exploring = is_exploring(unit, orders);
                all.push(
                    UnitAction::new(
                        "explore",
                        if exploring {
                            "Stop exploring"
                        } else {
                            "Explore"
                        },
                    )
                    .on(exploring),
                );
            }
            let in_own_city = view
                .cities
                .iter()
                .any(|c| c.owner == view.me && c.pos == unit.pos);
            if !locked && unit.ranged > 0 && in_own_city {
                let firing = match pending {
                    Some(Order::SetAutoFire { enabled, .. }) => *enabled,
                    _ => unit.standing_order == Some(StandingOrder::AutoFire),
                };
                all.push(
                    UnitAction::new(
                        "auto_fire",
                        if firing {
                            "Stop auto-fire"
                        } else {
                            "Auto-fire"
                        },
                    )
                    .on(firing),
                );
            }
            let routed = matches!(
                pending,
                Some(Order::MoveUnit { .. } | Order::MoveUnitPath { .. })
            );
            if routed && unit.max_moves > 0 && !locked {
                let adding = self.unit_orders.stops == Some(id);
                all.push(
                    UnitAction::new("stops", if adding { "Done" } else { "Add a stop" }).on(adding),
                );
            }
            if !is_founder_candidate(view, unit) {
                let resting = matches!(
                    pending,
                    Some(Order::SleepUnit {
                        until_healed: false,
                        ..
                    })
                );
                all.push(
                    UnitAction::new("sleep", if unit.military { "Fortify" } else { "Sleep" })
                        .on(resting),
                );
            }
            all.push(
                UnitAction::new("skip", "Skip turn")
                    .on(matches!(pending, Some(Order::SkipUnit { .. }))),
            );
        }
        if !locked {
            let disbanding = matches!(pending, Some(Order::DisbandUnit { .. }));
            let mut disband =
                UnitAction::new("disband", if disbanding { "Keep it" } else { "Disband" }).sub(
                    unit.disband_saves
                        .filter(|g| *g > 0)
                        .map(|g| format!("Saves {g} Gold a turn")),
                );
            disband.on = disbanding;
            if !disbanding {
                disband.confirm = Some(format!("Disband this {name}? It is gone for good."));
            }
            if disbanding {
                all.push(disband);
            } else {
                more.push(disband);
            }
        }
        if pending.is_some() {
            all.push(UnitAction::new("cancel", "Cancel order"));
        }
        let (actions, rest) = split_actions(all);
        more.splice(0..0, rest);
        UnitOrders {
            actions,
            more,
            promotion,
            status: status_line(view, unit, pending),
            adding_stops: self.unit_orders.stops == Some(id),
        }
    }

    /// What the unit orders add to the snapshot.
    pub(crate) fn unit_order_snapshot(&self) -> UnitOrderSnapshot {
        let view = &self.view;
        let war_prompt = self.unit_orders.war.map(|ask| {
            let empire = empire_of_team(view, ask.team);
            let unit = self
                .own_unit(ask.unit)
                .map(|u| unit_name(view, u.owner, u.kind))
                .unwrap_or("unit");
            let city = view.cities.iter().find(|c| c.pos == ask.target);
            let target = view
                .units
                .iter()
                .filter(|u| {
                    u.pos == ask.target && u.owner != view.me && (!ask.ranged || u.military)
                })
                .max_by_key(|u| u.military)
                .filter(|_| city.is_none())
                .map(|u| unit_name(view, u.owner, u.kind).to_string())
                .or_else(|| city.map(|c| c.name.clone()))
                .unwrap_or_else(|| "target".into());
            match war_declaration(view, ask.team) {
                Ok(action) => {
                    let now = action.effective_turn == view.turn;
                    let verb = if ask.ranged { "fires on" } else { "attacks" };
                    let attack = if now {
                        format!("War starts now. Your {unit} {verb} their {target} this turn.")
                    } else if ask.ranged {
                        format!("War starts next turn. Order your {unit} to fire then.")
                    } else {
                        format!("War starts next turn; your {unit} attacks then.")
                    };
                    WarPrompt {
                        empire,
                        attack: Some(attack),
                        blocked: None,
                        confirm: if !ask.ranged || now {
                            "Declare War and attack".into()
                        } else {
                            "Declare War".into()
                        },
                    }
                }
                Err(why) => WarPrompt {
                    empire,
                    attack: None,
                    blocked: Some(why),
                    confirm: "Declare War".into(),
                },
            }
        });
        let raze = match self.page {
            Some(Page::City(id)) => view
                .cities
                .iter()
                .find(|c| c.id == id && c.owner == view.me)
                .and_then(|c| {
                    let offer = raze_offered(c);
                    (offer != RazeOffer::No).then(|| RazeControl {
                        city: c.id,
                        step: raze_step(c, &self.plan.orders),
                        allowed: offer == RazeOffer::Yes,
                        why: (offer == RazeOffer::Capital)
                            .then(|| "An original capital can't be razed.".into()),
                        rule: raze_rule(view),
                    })
                }),
            _ => None,
        };
        UnitOrderSnapshot { war_prompt, raze }
    }

    /// A new turn: the prompt, stops and put-off promotions are this turn's only.
    pub(crate) fn reset_unit_orders(&mut self) {
        self.unit_orders = UnitOrderState::default();
    }

    /// The forecast of a ranged shot at `to`.
    pub(crate) fn shot_forecast(&self, unit: UnitId, to: Hex) -> Option<ForecastSummary> {
        let answer = self
            .with_game(|g| g.forecast_json(self.me, unit.0, to.q, to.r, "Ranged"))
            .ok()?;
        let f = serde_json::from_str::<Option<BattleForecast>>(&answer)
            .ok()
            .flatten()?;
        let u = self.own_unit(unit)?;
        Some(forecast_summary(&self.view, u, to, &f))
    }
}

/// TS `splitOrbs` with room for `TRAY_BUTTONS`: Cancel, Disband (once ordered), Fortify or Sleep and Skip turn never
/// leave the tray; the rest fill what room is left in order, and what does not fit goes to More.
fn split_actions(all: Vec<UnitAction>) -> (Vec<UnitAction>, Vec<UnitAction>) {
    let keep = |a: &UnitAction| match a.key {
        "cancel" => Some(0),
        "disband" => Some(1),
        "sleep" => Some(2),
        "skip" => Some(3),
        _ => None,
    };
    let mut kept: Vec<&UnitAction> = all.iter().filter(|a| keep(a).is_some()).collect();
    kept.sort_by_key(|a| keep(a));
    kept.truncate(TRAY_BUTTONS);
    let room = TRAY_BUTTONS - kept.len();
    let shown: Vec<&UnitAction> = all
        .iter()
        .filter(|a| keep(a).is_none())
        .take(room)
        .collect();
    let keys: Vec<&str> = kept.iter().chain(&shown).map(|a| a.key).collect();
    all.into_iter().partition(|a| keys.contains(&a.key))
}

/// The empire of `team` as the race names it (its first player's).
fn empire_of_team(view: &PlayerView, team: TeamId) -> String {
    view.players
        .iter()
        .find(|p| p.team == team)
        .map(|p| legatum_client::founding::empire_of_player(view, p.id))
        .unwrap_or_else(|| "them".into())
}

/// One line on what razing does, true for this player: an empire with no Gold (the Inca) gets none.
fn raze_rule(view: &PlayerView) -> String {
    let no_gold = legatum_core::data::no_gold_rules(
        view.rule_experiments.faction_rules_off,
        view.faction_of(view.me),
    );
    if no_gold {
        "A razed city loses 1 population a turn. At 0 population it is gone.".into()
    } else {
        format!(
            "A razed city loses 1 population a turn and you gain {} Gold for each. At 0 population it is gone.",
            legatum_core::data::RAZE_GOLD_PER_POP
        )
    }
}

/// A refusal as one plain sentence: its first sentence, capital first, a full stop last.
fn one_sentence(text: &str) -> String {
    let first = text
        .split(". ")
        .next()
        .unwrap_or(text)
        .trim_end_matches('.');
    sentence(first)
}

/// A core refusal as a sentence: capital first, a full stop last.
fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    let mut out: String = match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => return String::new(),
    };
    if !out.ends_with(['.', '!', '?']) {
        out.push('.');
    }
    out
}

/// What the unit was told this turn, or stands doing, in words (None: it waits for orders).
fn status_line(view: &PlayerView, unit: &UnitView, pending: Option<&Order>) -> Option<String> {
    let to = |kind| unit_name(view, unit.owner, kind);
    let line = match pending {
        Some(Order::MoveUnitPath {
            stop_on_block: true,
            ..
        }) => "Follows its route with stops".into(),
        Some(Order::MoveUnit { .. } | Order::MoveUnitPath { .. }) => {
            "Ordered to move: its route is on the map".into()
        }
        Some(Order::RangedAttack { .. }) => "Shoots when you end the turn".into(),
        Some(Order::FoundCity { .. }) => "Founds a city when you end the turn".into(),
        Some(Order::SkipUnit { .. }) => "Skips this turn".into(),
        Some(Order::SleepUnit {
            until_healed: true, ..
        }) => match turns_to_heal(unit) {
            Some(t) => format!(
                "Rests until healed: full in {t} {}",
                if t == 1 { "turn" } else { "turns" }
            ),
            None => "Rests until healed".into(),
        },
        Some(Order::SleepUnit { .. }) if unit.military => "Fortified until you wake it".into(),
        Some(Order::SleepUnit { .. }) => "Sleeping until you wake it".into(),
        Some(Order::UpgradeUnit { .. }) => match unit.upgrade_to {
            Some(kind) => format!("Upgrades to {} when you end the turn", to(kind)),
            None => "Upgrades when you end the turn".into(),
        },
        Some(Order::UpgradeSiege { .. }) => "Gets Siege when you end the turn".into(),
        Some(Order::DisbandUnit { .. }) => "Disbanded when you end the turn".into(),
        Some(Order::Pillage { .. }) => "Pillages this tile when you end the turn".into(),
        Some(Order::SetAutomation {
            automation: Some(Automation::Explore),
            ..
        }) => "Explores on its own".into(),
        Some(Order::SetAutoFire { enabled: true, .. }) => {
            "Fires from its city at enemies in range".into()
        }
        Some(Order::SetAutoFire { enabled: false, .. }) => "Stops firing from its city".into(),
        Some(_) => "Has an order this turn".into(),
        None if unit.automation == Some(Automation::Explore) => "Explores on its own".into(),
        None if unit.standing_order == Some(StandingOrder::AutoFire) => {
            "Fires from its city at enemies in range".into()
        }
        None => return None,
    };
    Some(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn action(key: &'static str) -> UnitAction {
        UnitAction::new(key, key)
    }

    #[test]
    fn the_tray_keeps_cancel_rest_and_skip_and_overflows_the_rest() {
        let all = [
            "upgrade", "heal", "pillage", "explore", "stops", "sleep", "skip", "cancel",
        ]
        .map(action)
        .to_vec();
        let (shown, rest) = split_actions(all);
        let keys: Vec<_> = shown.iter().map(|a| a.key).collect();
        assert_eq!(keys, ["upgrade", "heal", "sleep", "skip", "cancel"]);
        let keys: Vec<_> = rest.iter().map(|a| a.key).collect();
        assert_eq!(keys, ["pillage", "explore", "stops"]);
    }

    #[test]
    fn a_refusal_reads_as_a_sentence() {
        assert_eq!(sentence("not enough gold"), "Not enough gold.");
        assert_eq!(sentence("Done."), "Done.");
        assert_eq!(
            one_sentence("you have a treaty with them. Break it first."),
            "You have a treaty with them."
        );
    }
}
