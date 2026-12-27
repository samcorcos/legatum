//! The unit orders beyond moving, founding, skipping and sleeping (`plans/native-client.md`, Phase 2b): veteran
//! promotions, upgrades and Siege, Heal (rest until healed), Pillage, Disband, auto-explore, auto-fire, ranged shots
//! (on a tap, or aimed by the Ranged Attack orb), routes with stops, a captured city's raze toggle, and the Declare
//! War prompt when a unit attacks an empire you are at Peace with. The prompt queues War through the diplomacy
//! module's single path (`legatum_client::diplomacy::war_declaration`, `queue_diplomacy`), so the race and empire
//! pages show it as "Declaring War" with its cancel. Swift sends `{"m": "unit_order", "unit": 7, "do": "upgrade", "on":
//! true}`: an order names its unit and the state it wants, so one sent twice does nothing the second time; the tray's
//! buttons and their refusals come back on the selected unit (`UnitOrders`), and its page (`unit_page.rs`, opened by
//! More) and the prompt (`war_prompt`) on the snapshot.
//!
//! The legality is the core's: every button that may be refused asks `validate` with the order in the plan, and
//! says the core's reason, cut to a few words (`short_blocker`). The choices are the core's view fields
//! (`promotion_choices`, `upgrade_to`, `siege_offer`, `pillage`, `resting_heal`). The web's TypeScript for them is in
//! `legatum_client::unit_orders`.
//!
//! A child of `session`, so it works on the session's own state without widening it.

use super::*;
/// The unit page (`unit_page.rs`).
#[path = "unit_page.rs"]
pub mod unit_page;
use legatum_client::diplomacy::war_queued;
use legatum_client::doomed::{city_fire_is_lethal, upgrade_saves};
use legatum_client::report::with_the;
use legatum_client::unit_orders::{
    RazeOffer, RazeStep, exploring_units, heal_blocker, heal_forecast, is_exploring, join_route,
    may_shoot, pending_promotion, pillage_gain, plain_reason, promotion_note, raze_offered,
    raze_step, route_leg, sentence, set_promotion, set_raze, shoots_on_tap, short_blocker, shot_at,
    turns_to_heal, waypoint_route,
};
use legatum_core::rules::promotion::{perk_name, perk_summary};
use legatum_core::{Automation, StandingOrder, TeamId, UnitKind, VeteranPerk};

/// The tray is one row of orbs (`docs/design/phone-native/02-spec.md` §4): at most this many orders, then More.
const TRAY_BUTTONS: usize = 4;

/// A unit order and the unit it is for. One for a unit that is no longer selected does nothing.
#[derive(Debug, Deserialize)]
pub struct UnitCall {
    /// None only for a captured city's raze and Keep the Peace.
    unit: Option<UnitId>,
    #[serde(flatten)]
    request: UnitRequest,
}

/// One request about the selected unit, a captured city or the war prompt (`{"m": "unit_order", "do": ...}`). `on` is
/// the state wanted: given (true) or taken back.
#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum UnitRequest {
    /// Open the selected unit's page (the tray's More).
    Page,
    /// Choose one of the selected unit's two veteran perks (free: the unit still acts).
    Promote { perk: VeteranPerk },
    /// Put the promotion off for this turn: the tray shows the unit's orders, with Promote among them.
    PutOffPromotion,
    /// Bring the promotion back (the Promote button).
    ShowPromotion,
    /// Upgrade the unit when the turn ends, or take that back.
    Upgrade { on: bool },
    /// Buy Siege for the unit, or take that back.
    Siege { on: bool },
    /// Disband the unit when the turn ends, or take that back.
    Disband { on: bool },
    /// Pillage the tile the unit stands on, or take that back.
    Pillage { on: bool },
    /// Rest until healed (`SleepUnit { until_healed }`).
    Heal { on: bool },
    /// Turn the unit's auto-fire from its city on or off.
    AutoFire { on: bool },
    /// Turn auto-explore on or off.
    Explore { on: bool },
    /// Taps add stops to the unit's route (`on`), or stop adding them.
    Stops { on: bool },
    /// The Ranged Attack orb: aim at the nearest target in reach (the forecast strip fires), or take a queued shot
    /// back.
    Aim { on: bool },
    /// The prompt's Declare War: queue the declaration, and the attack if the War starts this turn. Only the
    /// prompt on screen: another unit, target or empire does nothing.
    DeclareWar { target: Hex, team: TeamId },
    /// The prompt's Keep the Peace: nothing is queued.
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

impl UnitOrderState {
    /// The Declare War prompt is open (the advisor waits while it is).
    pub(crate) fn war_prompt_open(&self) -> bool {
        self.war.is_some()
    }

    /// The unit's promotion is no longer put off this turn.
    pub(crate) fn show_promotion(&mut self, unit: UnitId) {
        self.put_off.retain(|u| *u != unit);
    }

    /// Whether the player put off choosing `unit`'s promotion this turn.
    pub(crate) fn is_put_off(&self, unit: UnitId) -> bool {
        self.put_off.contains(&unit)
    }

    /// The attack the open prompt asks about, for `Snapshot::place`.
    pub(crate) fn war_place(&self) -> Option<(Option<UnitId>, Hex)> {
        self.war.map(|w| (w.unit, w.target))
    }
}

/// The attack that opened the war prompt.
#[derive(Clone, Copy, Debug)]
struct WarAsk {
    team: TeamId,
    /// None: declared from a rival city's tray with no unit to attack with (`look.rs`).
    unit: Option<UnitId>,
    target: Hex,
    /// The unit would fire at the target rather than walk in.
    ranged: bool,
}

/// One button of the unit tray (or a row of its page).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UnitAction {
    /// What the button sends: `{"m": "unit_order", "unit": id, "do": key, "on": !on}`, except `cancel`, `skip`, `sleep` and `found` (their
    /// own requests).
    pub key: &'static str,
    /// The web's icon for it ("mark-heal"; `trays/unitOrbs.ts`).
    pub icon: &'static str,
    pub label: String,
    /// What it costs or pays, quietly under the label ("40 Gold", "+30 Gold").
    pub sub: Option<String>,
    /// Why it cannot be given now, in a few words (the button is greyed).
    pub why: Option<String>,
    /// The core's full reason, for VoiceOver and the unit page.
    pub why_full: Option<String>,
    /// This turn's order (or the unit's standing order) is this one.
    pub on: bool,
    /// Ask first, with this question (Disband).
    pub confirm: Option<String>,
    /// The tray's one filled orb: the order this unit is most likely wanted for (Found city, Ranged Attack).
    pub primary: bool,
}

impl UnitAction {
    fn new(key: &'static str, label: impl Into<String>) -> Self {
        Self {
            key,
            icon: order_icon(key),
            label: label.into(),
            sub: None,
            why: None,
            why_full: None,
            on: false,
            confirm: None,
            primary: false,
        }
    }

    fn icon(mut self, icon: &'static str) -> Self {
        self.icon = icon;
        self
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
        self.why_full = why.as_deref().map(plain_reason);
        self.why = why.as_deref().map(|w| match short_blocker(w).as_str() {
            // The core names the unit first ("Upgrading to Pikeman needs Mathematics"): try without it.
            "Not now" => short_blocker(&plain_reason(w)),
            short => short.into(),
        });
        self
    }
}

/// The icon of the order `key`, as the web's tray draws it (`trays/unitOrbs.ts`). Two orders are the phone's alone or
/// change their icon with their label: Add a stop is a move, and Fortify is Sleep for a unit that can't fortify.
fn order_icon(key: &str) -> &'static str {
    match key {
        "found" => "mark-found",
        "aim" => "unit-archer",
        "upgrade" => "ui-trend-up",
        "siege" => "ui-siege",
        "heal" => "mark-heal",
        "pillage" => "ui-trend-down",
        "explore" => "unit-scout",
        "auto_fire" => "mark-autofire",
        "stops" => "mark-move",
        "sleep" => "mark-sleep",
        "skip" => "mark-skip",
        "show_promotion" | "promote" => "effect-insight",
        // Cancel order and Disband.
        _ => "ui-cross",
    }
}

/// The painting of a unit, under the app's `terrain/` folder (`GamePicture`): its people's own figure for a special
/// unit, never read from its name, which a veteran earns.
pub fn unit_art(view: &PlayerView, owner: PlayerId, kind: UnitKind) -> Option<String> {
    crate::art::unit_picture(kind, view.faction_of(owner)).art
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
    /// The quiet line under the choices ("Free: it still acts. Kept when it upgrades.").
    pub note: String,
    /// The choice is the tray now (false once put off this turn: Promote is then one of the buttons).
    pub open: bool,
}

/// The selected unit's orders beyond the map taps, for the tray.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct UnitOrders {
    /// The tray's buttons, in order.
    pub actions: Vec<UnitAction>,
    /// The orders More opens the unit page for (rare orders, and orders that cannot be given now with the reason).
    pub more: Vec<UnitAction>,
    pub promotion: Option<PromotionOffer>,
    /// What the unit was told this turn (or stands doing), in words; None when it waits for orders.
    pub status: Option<String>,
    /// Taps add stops to its route now.
    pub adding_stops: bool,
}

impl UnitOrders {
    /// The buttons at the foot, for `Snapshot::place`: the promotion chooser, or the tray's orbs in order.
    pub(crate) fn place(&self) -> (bool, Vec<&'static str>) {
        let choosing = self.promotion.as_ref().is_some_and(|p| p.open);
        (choosing, self.actions.iter().map(|a| a.key).collect())
    }
}

/// Declare War on an empire you are at Peace with, asked when a unit attacks it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WarPrompt {
    /// The attack the page asks about, which Declare War sends back; no unit when it only declares.
    pub unit: Option<UnitId>,
    pub target: Hex,
    pub team: TeamId,
    /// The empire, as a sentence names it ("Rome", "the Celts").
    pub empire: String,
    /// What happens to the attack ("War starts now. Your Archer fires on their Warrior this turn."). Only an attack
    /// that Declare War queues is promised.
    pub attack: Option<String>,
    /// The fight, when War starts now and the attack is queued with it (the forecast strip's health rows).
    pub forecast: Option<ForecastSummary>,
    /// What the declaration brings beyond the attack: its cost, the betrayal, the wars it starts (`rivals`).
    pub lines: Vec<String>,
    /// The diplomatic order to this empire it replaces this turn ("Replaces your Peace offer."), said quietly.
    pub replaces: Option<String>,
    /// Why War cannot be declared now (then only Keep the Peace is offered).
    pub blocked: Option<String>,
    /// The filled button's words: "Declare War and attack" (or "and fire") when the attack goes with it, "Declare War
    /// and move" when it arrives on a later turn, else "Declare War".
    pub confirm: String,
    /// The attack happens this turn, with the declaration: its haptic is an attack's.
    pub attacks: bool,
}

/// The raze toggle on the open city page, for a city you captured (never an original capital: it has none).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RazeControl {
    pub city: CityId,
    /// Where it stands after this turn's orders.
    pub step: RazeStep,
    /// You captured it in the turn just resolved: the page puts Raze above Defence.
    pub captured_this_turn: bool,
    /// While it is razed: "Being razed: 3 turns left".
    pub status: Option<String>,
    /// One line on what razing does, in the board game's words.
    pub rule: String,
}

/// What the unit orders add to the snapshot.
#[derive(Debug, Default, Serialize)]
pub struct UnitOrderSnapshot {
    pub war_prompt: Option<WarPrompt>,
    /// The open unit page.
    pub unit_page: Option<unit_page::UnitPage>,
    /// The open city page's raze toggle, when the city is one you captured.
    pub raze: Option<RazeControl>,
}

/// The declaration an attack on `team` needs, or why there is none, in one sentence.
fn war_declaration(
    view: &PlayerView,
    team: TeamId,
) -> Result<&legatum_core::diplomacy::DiplomaticAction, String> {
    legatum_client::diplomacy::war_declaration(view, team).map_err(|why| one_sentence(&why))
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

impl ClientSession {
    pub(crate) fn unit_order(&mut self, call: UnitCall) -> Result<(), String> {
        let UnitCall { unit, request } = call;
        match request {
            UnitRequest::DeclareWar { target, team } => {
                let shown = (unit, target, team);
                let asked = |w: &WarAsk| (w.unit, w.target, w.team) == shown;
                return if self.unit_orders.war.as_ref().is_some_and(asked) {
                    self.declare_war()
                } else {
                    Ok(())
                };
            }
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
        let id = unit.ok_or("a unit order names its unit")?;
        let Some(unit) = self.selected_unit().filter(|u| u.id == id).cloned() else {
            return Ok(());
        };
        let pending = self.plan.pending_unit_order(id).cloned();
        match request {
            UnitRequest::Page => {
                self.page = Some(Page::Unit(id));
                self.picker = None;
                self.tap = None;
                return Ok(());
            }
            UnitRequest::Promote { perk } => {
                if !unit.promotion_choices.is_some_and(|c| c.contains(&perk)) {
                    self.notice = Some("That promotion is not on offer.".into());
                    return Ok(());
                }
                self.edit_plan(|plan, _| set_promotion(&mut plan.orders, id, perk))?;
                self.unit_orders.show_promotion(id);
            }
            UnitRequest::PutOffPromotion => {
                if !self.unit_orders.put_off.contains(&id) {
                    self.unit_orders.put_off.push(id);
                }
            }
            UnitRequest::ShowPromotion => self.unit_orders.show_promotion(id),
            UnitRequest::Upgrade { on } => self.want(Order::UpgradeUnit { unit: id }, on, false)?,
            UnitRequest::Siege { on } => self.want(Order::UpgradeSiege { unit: id }, on, false)?,
            // Its confirmation says which queued order it replaces.
            UnitRequest::Disband { on } => self.want(Order::DisbandUnit { unit: id }, on, false)?,
            UnitRequest::Pillage { on } => self.want(Order::Pillage { unit: id }, on, false)?,
            UnitRequest::Heal { on } => {
                if let Some(why) = heal_blocker(&unit).filter(|_| on) {
                    self.notice = Some(why.into());
                } else {
                    let order = Order::SleepUnit {
                        unit: id,
                        until_healed: true,
                    };
                    self.want(order, on, true)?
                }
            }
            UnitRequest::AutoFire { on } => {
                let firing = match &pending {
                    Some(Order::SetAutoFire { enabled, .. }) => *enabled,
                    _ => unit.standing_order == Some(StandingOrder::AutoFire),
                };
                if on != firing {
                    self.queue(
                        id,
                        Order::SetAutoFire {
                            unit: id,
                            enabled: on,
                            target: None,
                        },
                        on,
                    )?;
                }
            }
            UnitRequest::Explore { on } => {
                if on != is_exploring(&unit, &self.plan.orders) {
                    self.queue(
                        id,
                        Order::SetAutomation {
                            unit: id,
                            automation: on.then_some(Automation::Explore),
                            path: Vec::new(),
                            stop_reason: None,
                        },
                        on,
                    )?;
                }
            }
            UnitRequest::Stops { on } => {
                if !on {
                    self.unit_orders.stops = None;
                } else if waypoint_route(&self.plan.orders, &unit).is_some()
                    || matches!(pending, Some(Order::MoveUnit { .. }))
                {
                    self.unit_orders.stops = Some(id);
                    self.tap = None;
                } else {
                    self.notice = Some("Give it a route first: tap where it should go.".into());
                }
            }
            UnitRequest::Aim { on } => self.aim(&unit, &pending, on)?,
            UnitRequest::DeclareWar { .. } | UnitRequest::KeepPeace | UnitRequest::Raze { .. } => {}
        }
        // Given from the unit page: put it away, back to the tray (its pressed order or the promotion chooser; Heal,
        // Explore and Auto-fire have already selected the next unit waiting). A refusal stays on the page.
        if self.notice.is_none() && matches!(self.page, Some(Page::Unit(_))) {
            self.page = None;
        }
        Ok(())
    }

    /// Name a veteran of yours at level 3, a unit or an aircraft: a free action, so its order this turn is kept. The
    /// name it already has, or an unchanged one, takes this turn's rename back.
    pub(crate) fn rename(&mut self, unit: UnitId, raw: &str) -> Result<(), String> {
        let view = &self.view;
        let veteran = view
            .units
            .iter()
            .find(|u| u.id == unit)
            .map(|u| (u.owner, u.level, u.military, u.name.clone()))
            .or_else(|| {
                view.aircraft
                    .iter()
                    .find(|a| a.id == unit)
                    .map(|a| (a.owner, a.level, true, a.name.clone()))
            });
        let Some((owner, level, military, current)) = veteran else {
            self.notice = Some("That unit is not yours.".into());
            return Ok(());
        };
        if !legatum_client::unit_orders::may_rename(view, owner, level, military) {
            self.notice = Some(if owner != view.me {
                "That unit is not yours.".into()
            } else {
                "Only a veteran at level 3 can be named.".into()
            });
            return Ok(());
        }
        let name = match legatum_client::unit_orders::clean_unit_name(raw) {
            Ok(name) => name,
            Err(why) => {
                self.notice = Some(why);
                return Ok(());
            }
        };
        if current.as_deref() == Some(name.as_str()) {
            legatum_client::unit_orders::clear_rename(&mut self.plan.orders, unit);
            return Ok(());
        }
        self.edit_plan(|plan, _| {
            legatum_client::unit_orders::set_rename(&mut plan.orders, unit, name)
        })
    }

    /// Give the selected unit `order`, or take it back (`on` false). Nothing when it already is so, or when another
    /// unit is selected now.
    pub(super) fn want(&mut self, order: Order, on: bool, advance: bool) -> Result<(), String> {
        let Some(unit) = legatum_client::plan::unit_action(&order)
            .filter(|u| self.selected_unit().is_some_and(|s| s.id == *u))
        else {
            return Ok(());
        };
        match (on, self.plan.pending_unit_order(unit) == Some(&order)) {
            (true, false) => self.queue(unit, order, advance),
            (false, true) => {
                self.plan.clear_unit_order(unit);
                Ok(())
            }
            _ => Ok(()),
        }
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
        // A Keshig charges on a tap; once its Ranged Attack aims, a tap on another target in reach moves the aim there.
        let aiming = self
            .tap
            .is_some_and(|t| t.unit == unit.id && t.mode == TapMode::Ranged);
        // A War declared this turn makes them enemies already: the first tap previews, as on any enemy.
        let view = self.planning_view();
        let shoots = shoots_on_tap(&view, &unit, hex) || (aiming && shot_at(&view, &unit, hex));
        let peaceful = unit.military
            && matches!(
                pointer_intent(&view, Some(&unit), hex, TapMode::Normal),
                PointerIntent::Peaceful
            );
        drop(view);
        if shoots {
            if !may_shoot(&self.planning_view(), &unit) {
                self.tap = None;
                self.notice = Some(self.no_shot(&unit));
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
        if peaceful && let Some((team, _)) = peaceful_team_at(&self.view, hex) {
            self.tap = None;
            let ranged = !legatum_core::data::attacks_in_melee(unit.kind)
                && unit.ranged > 0
                && (1..=unit.range).contains(&unit.pos.distance(hex));
            let ask = WarAsk {
                team,
                unit: Some(unit.id),
                target: hex,
                ranged,
            };
            if war_queued(&self.plan.orders, team) {
                self.notice = Some(format!(
                    "War with {} starts next turn. You can attack then.",
                    with_the(&empire_of_team(&self.view, team))
                ));
                return Ok(true);
            }
            self.unit_orders.war = Some(ask);
            return Ok(true);
        }
        Ok(false)
    }

    /// Ask before declaring War on `team` over the city on `target` (a rival city's tray, `look.rs`): with `unit`, its
    /// shot goes with the declaration.
    pub(super) fn ask_war(&mut self, team: TeamId, target: Hex, shot_by: Option<UnitId>) {
        self.tap = None;
        self.unit_orders.war = Some(WarAsk {
            team,
            unit: shot_by,
            target,
            ranged: shot_by.is_some(),
        });
    }

    /// Taps are adding stops to a route now.
    pub(super) fn adding_stops(&self) -> bool {
        self.unit_orders.stops.is_some()
            && self.unit_orders.stops == self.selected_unit().map(|u| u.id)
    }

    /// TS `addWaypointSelected`: the next leg from the end of the unit's route to `hex`, joined on; the order keeps
    /// exactly this route (`stop_on_block`). A tap on the unit's own tile, or on the route's end, stops adding.
    fn add_stop(&mut self, unit: &UnitView, hex: Hex) -> Result<(), String> {
        if self.settling {
            return Ok(());
        }
        // The route a stop is added to: a confirmed route, or a one-tile move (`waypoint_route`); else a new one.
        let base: Vec<Hex> = waypoint_route(&self.plan.orders, unit).unwrap_or_default();
        let end = base.last().copied().unwrap_or(unit.pos);
        if hex == unit.pos || hex == end {
            self.unit_orders.stops = None;
            return Ok(());
        }
        // A queued attack takes no stop (`queued_attack`): a route, or a move further off, which a War declared this turn
        // queues as a plain `MoveUnit` that `waypoint_route` does not see.
        if legatum_client::unit_orders::queued_attack(&self.view, &self.plan.orders, unit.id)
            .is_some()
        {
            // A civilian never attacks: its route only ends on an enemy, where it is blocked.
            self.notice = Some(if unit.military {
                "This route ends in an attack. Tap Done, then give a new move.".into()
            } else {
                "This route ends on an enemy. Tap Done, then give a new move.".into()
            });
            return Ok(());
        }
        if peaceful_team_at(&self.planning_view(), hex).is_some() {
            self.notice = Some("You are at Peace with them, so the route can't stop there.".into());
            return Ok(());
        }
        // The first stop is planned as a move is, later legs as `addWaypointSelected` plans them (`route_leg`).
        let Some(leg) = route_leg(&self.planning_view(), &self.plan.orders, unit, &base, hex)
        else {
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

    /// The prompt's Declare War: the declaration, queued through the diplomacy path (one diplomatic order per empire
    /// a turn), and the attack with it only when the War starts this turn (a plain `MoveUnit`: the core finds the way
    /// once War opens the border). When it starts next turn, nothing else is queued: the prompt said to attack then.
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
        // The page said the unit can't get there: War alone is declared.
        let arrives = ask.ranged
            || ask
                .unit
                .is_some_and(|u| self.turns_to_charge(u, ask.target, ask.team).is_some());
        self.diplomacy(action.order.clone())?;
        let Some(unit) = ask.unit else {
            return Ok(());
        };
        if self.notice.is_some() || action.effective_turn != self.view.turn || !arrives {
            return Ok(());
        }
        self.give(unit, attack_order(&ask, unit))
    }

    /// The Ranged Attack orb: a queued shot is taken back; otherwise the shot at the nearest target in reach is
    /// previewed, and the forecast strip's Ranged Attack fires it.
    fn aim(&mut self, unit: &UnitView, pending: &Option<Order>, on: bool) -> Result<(), String> {
        let fires = matches!(pending, Some(Order::RangedAttack { .. }));
        if !on {
            if fires {
                self.plan.clear_unit_order(unit.id);
                self.tap = None;
            }
            return Ok(());
        }
        // Sent again: the shot is ordered, or the aim is already on screen (perhaps moved to another target).
        if fires || self.tap.is_some_and(|t| t.mode == TapMode::Ranged) {
            return Ok(());
        }
        let target = shot_targets(&self.planning_view(), unit).first().copied();
        let Some(target) = target else {
            self.notice = Some("No enemy in range with a clear shot.".into());
            return Ok(());
        };
        if !may_shoot(&self.planning_view(), unit) {
            self.notice = Some(self.no_shot(unit));
            return Ok(());
        }
        self.tap = Some(TapOrder {
            unit: unit.id,
            seat: self.me,
            turn: self.view.turn,
            mode: TapMode::Ranged,
            target,
        });
        Ok(())
    }

    /// Why the unit cannot fire this turn, in a sentence.
    fn no_shot(&self, unit: &UnitView) -> String {
        let name = unit_name(&self.view, unit.owner, unit.kind);
        if unit.moves_left <= 0 {
            format!("{name} has no moves left to fire this turn.")
        } else {
            format!("{name} can't fire from here.")
        }
    }

    /// `base` with the exploring units' orders for the turn (TS `addAutomatedOrders`): each takes its next step toward
    /// the unexplored, planned from this player's view, or stops exploring when nothing is left to reach.
    pub(crate) fn explore_orders(&self, base: Vec<Order>) -> Vec<Order> {
        let units = exploring_units(&self.view, &self.plan.orders);
        let mut orders: Vec<Order> = base
            .into_iter()
            .filter(|o| !legatum_client::plan::unit_action(o).is_some_and(|u| units.contains(&u)))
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
        // The one filled orb comes first: Found city for a founder, Ranged Attack for an archer with a target.
        let mut found_last = None;
        if is_founder_candidate(view, unit) {
            let founding = matches!(pending, Some(Order::FoundCity { .. }));
            let blocker = (!founding)
                .then(|| legatum_client::founding::found_city_blocker(view, unit))
                .flatten();
            let mut found = UnitAction::new("found", "Found city").on(founding);
            found.why = blocker
                .as_ref()
                .map(|b| legatum_client::unit_orders::found_short(b).to_string());
            found.why_full = blocker.as_ref().map(|b| found_blocker_text(view, b, false));
            found.primary = blocker.is_none() && !founding;
            // Rome's Colonia Victrix: founding here scores its goal, as the web's Found button says.
            if blocker.is_none()
                && legatum_core::goals::known_colonia_founder(view, unit)
                && legatum_core::goals::known_colonia_site(view, unit.pos)
            {
                found.sub = Some(format!(
                    "+{}\u{a0}VP",
                    legatum_core::goals::spec_in(view.rule_experiments, Faction::Rome).vp
                ));
            }
            // A soldier that cannot found here shows it last, so it never takes the place of an order it can do now.
            if unit.military && found.why.is_some() {
                found_last = Some(found);
            } else {
                all.push(found);
            }
        }
        // A Keshig, which charges on a tap, has the orb too (TS `unitOrbs`: `canShoot`), never filled and only while it
        // can fire: its charge is the order it is most often wanted for.
        let bow = legatum_core::data::attacks_in_melee(unit.kind);
        if unit.ranged > 0 && !locked {
            let shooting = matches!(pending, Some(Order::RangedAttack { .. }));
            let war_view = self.planning_view();
            let targets = shot_targets(&war_view, unit);
            let mut shot = UnitAction::new("aim", "Ranged Attack").on(shooting);
            if !shooting {
                if targets.is_empty() {
                    shot.why = Some("No target".into());
                    shot.why_full = Some("No enemy in range with a clear shot.".into());
                } else if !may_shoot(&war_view, unit) {
                    shot.why = Some("Can't fire now".into());
                    shot.why_full = Some(self.no_shot(unit));
                } else {
                    shot.primary = !bow;
                }
            }
            if shot.why.is_none() {
                all.push(shot);
            } else if !bow {
                more.push(shot);
            }
        }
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
                    UnitAction::new("stops", if adding { "Done" } else { "Add a stop" })
                        .icon(if adding { "ui-check" } else { "mark-move" })
                        .on(adding),
                );
            }
            // A Settler founds and never rests; a Roman melee unit can found a city and is still a soldier.
            if !is_founder_candidate(view, unit) || unit.military {
                let resting = matches!(
                    pending,
                    Some(Order::SleepUnit {
                        until_healed: false,
                        ..
                    })
                );
                // The web's `canUnitFortify`: a Scout or a unit at sea sleeps.
                let rest = if legatum_client::advisor::can_fortify(view, unit) {
                    UnitAction::new("sleep", "Fortify").icon("fortify")
                } else {
                    UnitAction::new("sleep", "Sleep")
                };
                all.push(rest.on(resting));
            }
            all.push(
                UnitAction::new("skip", "Skip turn")
                    .on(matches!(pending, Some(Order::SkipUnit { .. }))),
            );
        }
        all.extend(found_last);
        if !locked {
            // Once ordered it stays in the tray, pressed: a second tap takes it back.
            let disbanding = matches!(pending, Some(Order::DisbandUnit { .. }));
            let mut disband = UnitAction::new("disband", "Disband").on(disbanding);
            if !disbanding {
                disband.sub = unit
                    .disband_saves
                    .filter(|g| *g > 0)
                    .map(|g| format!("Saves {g} Gold a turn"));
                // Another order queued is replaced, and the question says so in that order's words.
                let replaces = pending
                    .map(|o| {
                        format!(
                            " {}",
                            replaced_order(o, legatum_client::advisor::can_fortify(view, unit))
                        )
                    })
                    .unwrap_or_default();
                disband.confirm = Some(format!(
                    "Disband this {name}? It is gone for good.{replaces}"
                ));
            }
            if disbanding {
                all.push(disband);
            } else {
                more.push(disband);
            }
        }
        // A queued order whose own orb shows it pressed is taken back there: no Cancel beside it (a move keeps
        // Cancel, as nothing else shows it).
        let pinned = pending
            .and_then(order_key)
            .filter(|key| all.iter().any(|a| a.key == *key && a.on && a.why.is_none()));
        if pending.is_some() && pinned.is_none() {
            all.push(UnitAction::new("cancel", "Cancel order"));
        }
        let (actions, rest) = split_actions(all, pinned);
        more.splice(0..0, rest);
        // A founder that cannot found here says why in full on the status line.
        let found_why = actions
            .iter()
            .chain(&more)
            .find(|a| a.key == "found")
            .and_then(|a| a.why_full.clone());
        UnitOrders {
            actions,
            more,
            promotion,
            status: status_line(view, unit, pending, orders).or(found_why),
            adding_stops: self.unit_orders.stops == Some(id),
        }
    }

    /// What the unit orders add to the snapshot.
    pub(crate) fn unit_order_snapshot(&self) -> UnitOrderSnapshot {
        let view = &self.view;
        let war_prompt = self.unit_orders.war.map(|ask| {
            let empire = with_the(&empire_of_team(view, ask.team));
            let unit = ask
                .unit
                .and_then(|u| self.own_unit(u))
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
                .map(|u| legatum_client::look::kind_name(view, u.owner, u.kind).to_string())
                .or_else(|| city.map(|c| c.name.clone()))
                .unwrap_or_else(|| "target".into());
            match war_declaration(view, ask.team) {
                Ok(action) => {
                    // With no attack in hand the prompt only declares.
                    let attacker = ask.unit.filter(|_| action.effective_turn == view.turn);
                    let now = attacker.is_some();
                    let verb = if ask.ranged { "fires on" } else { "attacks" };
                    // An attack that arrives on a later turn shows no fight: the prompt says when it comes.
                    let turns = match attacker.filter(|_| !ask.ranged) {
                        Some(u) => self.turns_to_charge(u, ask.target, ask.team),
                        None => Some(1),
                    };
                    let fights = now && turns.is_some_and(|t| t <= 1);
                    let forecast = attacker
                        .filter(|_| fights)
                        .and_then(|u| self.fight(u, ask.target, ask.ranged, Some(ask.team)));
                    let attack = if turns.is_none() {
                        format!("Your {unit} can't get there.")
                    } else if let (false, true, Some(turns), Some(u)) =
                        (fights, now, turns, attacker.and_then(|u| self.own_unit(u)))
                    {
                        let later = legatum_client::fight::later_line(view, u, ask.target, turns);
                        format!("War starts now. {later}")
                    } else if forecast.is_some() {
                        "War starts now.".into()
                    } else if fights
                        && attacker.is_some_and(|u| {
                            self.working_out(u, ask.target, ask.ranged, Some(ask.team))
                        })
                    {
                        "War starts now. Working out the fight…".into()
                    } else if now {
                        format!("War starts now. Your {unit} {verb} their {target} this turn.")
                    } else if ask.ranged {
                        format!("War starts next turn. Order your {unit} to fire then.")
                    } else {
                        format!("War starts next turn. Order your {unit} to attack then.")
                    };
                    WarPrompt {
                        unit: ask.unit,
                        target: ask.target,
                        team: ask.team,
                        empire,
                        attack: ask.unit.map(|_| attack),
                        forecast,
                        lines: crate::rivals::action_lines(view, ask.team, action),
                        replaces: crate::rivals::replaces(
                            view,
                            &self.plan.orders,
                            ask.team,
                            &action.order,
                        ),
                        blocked: None,
                        confirm: match (now, ask.ranged) {
                            _ if turns.is_none() => "Declare War",
                            (true, true) => "Declare War and fire",
                            (true, false) if fights => "Declare War and attack",
                            (true, false) => "Declare War and move",
                            (false, _) => "Declare War",
                        }
                        .into(),
                        attacks: fights,
                    }
                }
                Err(why) => WarPrompt {
                    unit: ask.unit,
                    target: ask.target,
                    team: ask.team,
                    empire,
                    attack: None,
                    forecast: None,
                    lines: Vec::new(),
                    replaces: None,
                    blocked: Some(why),
                    confirm: "Declare War".into(),
                    attacks: false,
                },
            }
        });
        let raze = match self.page {
            Some(Page::City(id)) => view
                .cities
                .iter()
                .find(|c| c.id == id && c.owner == view.me)
                .filter(|c| raze_offered(c) == RazeOffer::Yes)
                .map(|c| RazeControl {
                    city: c.id,
                    step: raze_step(c, &self.plan.orders),
                    captured_this_turn: self.captured_this_turn(c.id),
                    status: c.razing.then(|| {
                        let n = c.population.max(1);
                        format!(
                            "Being razed: {n} {} left",
                            if n == 1 { "turn" } else { "turns" }
                        )
                    }),
                    rule: raze_rule(view),
                }),
            _ => None,
        };
        UnitOrderSnapshot {
            war_prompt,
            unit_page: self.unit_page(),
            raze,
        }
    }

    /// You took `city` in the turn just resolved (its `CityCaptured` event is in this turn's report).
    fn captured_this_turn(&self, city: CityId) -> bool {
        let (Ok(city), Ok(me)) = (
            serde_json::to_value(city),
            serde_json::to_value(self.view.me),
        ) else {
            return false;
        };
        self.last_turn
            .as_ref()
            .and_then(|t| t["events"].as_array())
            .is_some_and(|events| {
                events
                    .iter()
                    .any(|e| e["type"] == "CityCaptured" && e["city"] == city && e["to"] == me)
            })
    }

    /// A new turn: the prompt, stops and put-off promotions are this turn's only.
    pub(crate) fn reset_unit_orders(&mut self) {
        self.unit_orders = UnitOrderState::default();
    }
}

/// TS `splitOrbs` with room for `TRAY_BUTTONS`: Cancel (or the `pinned` orb of the queued order, in its place),
/// Disband (once ordered), Done while adding stops, Fortify or Sleep and Skip turn never leave the tray; the rest fill what room is left in order (the filled orb first), and
/// what does not fit goes to More.
fn split_actions(all: Vec<UnitAction>, pinned: Option<&str>) -> (Vec<UnitAction>, Vec<UnitAction>) {
    let keep = |a: &UnitAction| match a.key {
        "cancel" => Some(0),
        key if Some(key) == pinned => Some(0),
        "disband" => Some(1),
        "stops" if a.on => Some(1),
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

/// The line a Disband question adds when the unit already has `order` this turn, in the words of that order's orb:
/// "Replaces its Fortify order.", "Replaces its move." `fortifies` is the Fortify/Sleep orb's own test (`can_fortify`).
fn replaced_order(order: &Order, fortifies: bool) -> String {
    let what = match order {
        Order::MoveUnit { .. } | Order::MoveUnitPath { .. } => return "Replaces its move.".into(),
        Order::RangedAttack { .. } => return "Replaces its Ranged Attack.".into(),
        Order::UpgradeUnit { .. } => "Upgrade",
        Order::UpgradeSiege { .. } => "Siege",
        Order::Pillage { .. } => "Pillage",
        Order::SleepUnit {
            until_healed: true, ..
        } => "Heal",
        Order::SleepUnit { .. } if fortifies => "Fortify",
        Order::SleepUnit { .. } => "Sleep",
        Order::SkipUnit { .. } => return "Replaces its Skip turn.".into(),
        Order::SetAutomation {
            automation: Some(_),
            ..
        } => "Explore",
        Order::SetAutomation { .. } => return "Replaces its order to stop exploring.".into(),
        Order::SetAutoFire { enabled: true, .. } => "Auto-fire",
        Order::SetAutoFire { .. } => return "Replaces its order to stop auto-fire.".into(),
        Order::FoundCity { .. } => "Found city",
        _ => return "Replaces its order.".into(),
    };
    format!("Replaces its {what} order.")
}

/// The orb that shows `order` pressed, for orders that are not moves.
fn order_key(order: &Order) -> Option<&'static str> {
    Some(match order {
        Order::UpgradeUnit { .. } => "upgrade",
        Order::UpgradeSiege { .. } => "siege",
        Order::DisbandUnit { .. } => "disband",
        Order::Pillage { .. } => "pillage",
        Order::SleepUnit {
            until_healed: true, ..
        } => "heal",
        Order::SleepUnit { .. } => "sleep",
        Order::SkipUnit { .. } => "skip",
        Order::SetAutomation { .. } => "explore",
        Order::SetAutoFire { .. } => "auto_fire",
        Order::RangedAttack { .. } => "aim",
        Order::FoundCity { .. } => "found",
        _ => return None,
    })
}

/// The order the war prompt's attack is: a shot, or a plain move into the target.
fn attack_order(ask: &WarAsk, unit: UnitId) -> Order {
    if ask.ranged {
        Order::RangedAttack {
            unit,
            target: ask.target,
        }
    } else {
        Order::MoveUnit {
            unit,
            to: ask.target,
        }
    }
}

/// The tiles the unit could shoot at now (`shot_at`), nearest first, then the weakest.
fn shot_targets(view: &PlayerView, unit: &UnitView) -> Vec<Hex> {
    let mut targets: Vec<(i32, i32, Hex)> = Vec::new();
    let spots = view
        .units
        .iter()
        .map(|u| (u.pos, u.hp))
        .chain(view.cities.iter().map(|c| (c.pos, i32::MAX)));
    for (h, hp) in spots {
        if targets.iter().all(|t| t.2 != h) && shot_at(view, unit, h) {
            targets.push((unit.pos.distance(h), hp, h));
        }
    }
    targets.sort_by_key(|t| (t.0, t.1, t.2.q, t.2.r));
    targets.into_iter().map(|t| t.2).collect()
}

/// The empire of `team` as the race names it (its first player's), "an unknown empire" until you have met it: War needs no
/// contact.
fn empire_of_team(view: &PlayerView, team: TeamId) -> String {
    view.players
        .iter()
        .find(|p| p.team == team)
        .map(|p| legatum_client::founding::empire_if_met(view, p.id))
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

/// What the unit was told this turn, or stands doing, in words (None: it waits for orders).
fn status_line(
    view: &PlayerView,
    unit: &UnitView,
    pending: Option<&Order>,
    orders: &[Order],
) -> Option<String> {
    let to = |kind| unit_name(view, unit.owner, kind);
    let line = match pending {
        Some(Order::MoveUnit { to: at, .. } | Order::MoveUnitPath { to: at, .. })
            if let Some((team, owner)) = peaceful_team_at(view, *at)
                && war_queued(orders, team) =>
        {
            let prey = view
                .units
                .iter()
                .filter(|u| u.pos == *at && u.owner == owner)
                .max_by_key(|u| u.military)
                .map(|u| unit_name(view, u.owner, u.kind).to_string())
                .or_else(|| {
                    view.cities
                        .iter()
                        .find(|c| c.pos == *at)
                        .map(|c| c.name.clone())
                })
                .unwrap_or_else(|| "army".into());
            format!(
                "Attacks {} {prey} when you end the turn · Declaring War",
                legatum_client::deals::possessive(&legatum_client::founding::empire_of_player(
                    view, owner
                ))
            )
        }
        Some(Order::MoveUnit { to: at, .. } | Order::MoveUnitPath { to: at, .. })
            if legatum_client::intent::enemy_at(view, *at) =>
        {
            "Attacks when you end the turn".into()
        }
        Some(Order::MoveUnitPath {
            stop_on_block: true,
            ..
        }) => "Follows its route with stops".into(),
        Some(Order::MoveUnit { .. } | Order::MoveUnitPath { .. }) => {
            "Ordered to move: its route is on the map".into()
        }
        Some(Order::RangedAttack { .. }) => "Fires when you end the turn".into(),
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
        Some(Order::DisbandUnit { .. }) => "Disbands when you end the turn".into(),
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

    /// The pictures the pages name are files the app carries: each order's icon, and every people's figure of every
    /// unit.
    #[test]
    fn every_order_and_unit_has_its_picture() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src/assets");
        for key in [
            "found",
            "aim",
            "upgrade",
            "siege",
            "heal",
            "pillage",
            "explore",
            "auto_fire",
            "stops",
            "sleep",
            "skip",
            "show_promotion",
            "promote",
            "cancel",
            "disband",
        ] {
            let file = assets.join(format!("icons/{}.svg", action(key).icon));
            assert!(file.is_file(), "{key}: {}", file.display());
        }
        let setup = crate::session::solo_setup(7, Faction::Rome);
        let session = ClientSession::new(&serde_json::to_string(&setup).unwrap()).unwrap();
        let mut view = session.view.clone();
        for faction in Faction::ALL {
            let me = view.me;
            view.players
                .iter_mut()
                .find(|p| p.id == me)
                .unwrap()
                .faction = faction;
            for kind in UnitKind::ALL {
                if kind == UnitKind::HeirToTheThrone {
                    continue;
                }
                let art = unit_art(&view, me, kind).unwrap_or_else(|| panic!("{kind:?}"));
                assert!(assets.join(&art).is_file(), "{faction:?} {kind:?}: {art}");
            }
        }
    }

    #[test]
    fn the_tray_keeps_cancel_rest_and_skip_and_overflows_the_rest() {
        let all = [
            "upgrade", "heal", "pillage", "explore", "stops", "sleep", "skip", "cancel",
        ]
        .map(action)
        .to_vec();
        let (shown, rest) = split_actions(all, None);
        let keys: Vec<_> = shown.iter().map(|a| a.key).collect();
        assert_eq!(keys, ["upgrade", "sleep", "skip", "cancel"]);
        let keys: Vec<_> = rest.iter().map(|a| a.key).collect();
        assert_eq!(keys, ["heal", "pillage", "explore", "stops"]);
    }

    #[test]
    fn adding_stops_keeps_done_in_the_tray() {
        let mut all = ["upgrade", "stops", "sleep", "skip", "cancel"]
            .map(action)
            .to_vec();
        all[1].on = true;
        let (shown, rest) = split_actions(all, None);
        let keys: Vec<_> = shown.iter().map(|a| a.key).collect();
        assert_eq!(keys, ["stops", "sleep", "skip", "cancel"]);
        assert_eq!(rest[0].key, "upgrade");
    }

    /// A unit two tiles off with an attack queued on a War declared this turn (a plain `MoveUnit`, which
    /// `waypoint_route` does not see) keeps it: a stop is refused, as on the web (#2779). A Settler's move there only
    /// ends on an enemy (a civilian never attacks), and says so.
    #[test]
    fn a_longer_attack_on_a_war_declared_this_turn_takes_no_stop() {
        for (kind, said) in [
            (
                legatum_core::UnitKind::Spearman,
                "This route ends in an attack. Tap Done, then give a new move.",
            ),
            (
                legatum_core::UnitKind::Settler,
                "This route ends on an enemy. Tap Done, then give a new move.",
            ),
        ] {
            longer_attack_takes_no_stop(kind, said);
        }
    }

    fn longer_attack_takes_no_stop(kind: legatum_core::UnitKind, said: &str) {
        use legatum_core::diplomacy::RelationState;
        use legatum_core::game::{blank_game, spawn_unit};
        use legatum_core::state::Map;
        use legatum_core::{Faction, GameSetup, PlayerId, Terrain, UnitKind};
        let (me, foe) = (PlayerId(0), PlayerId(2));
        let at = |c, r| Hex::from_offset(c, r);
        let mut setup = GameSetup::standard(3, [Faction::Switzerland, Faction::Byzantium]);
        setup.players[1].is_human = false;
        let mut state = blank_game(
            &setup,
            Map::new(setup.width, setup.height, Terrain::Grassland),
        );
        state.turn = 5;
        for r in &mut state.diplomacy.as_mut().unwrap().relations {
            r.state = RelationState::Peace;
        }
        for (owner, pos) in [(me, at(3, 5)), (foe, at(12, 12))] {
            let settler = spawn_unit(&mut state, owner, UnitKind::Settler, pos);
            legatum_core::rules::cities::found_city(&mut state, settler, &mut Vec::new()).unwrap();
        }
        let mine = spawn_unit(&mut state, me, kind, at(6, 5));
        let target = at(8, 5);
        spawn_unit(&mut state, foe, UnitKind::Spearman, target);
        legatum_core::visibility::update_explored(&mut state);
        let mut s = ClientSession::load(&legatum_wasm::json::state_to_json(&state)).unwrap();
        s.call(r#"{"m":"plan_ahead","on":false}"#).unwrap();
        let team = s.view.players.iter().find(|p| p.id == foe).unwrap().team;
        let attack = vec![
            Order::DeclareWar {
                against: team,
                breach: false,
            },
            Order::MoveUnit {
                unit: mine,
                to: target,
            },
        ];
        s.plan.orders = attack.clone();
        let unit = s.view.units.iter().find(|u| u.id == mine).unwrap().clone();
        s.add_stop(&unit, at(6, 7)).unwrap();
        assert_eq!(s.plan.orders, attack, "the attack is kept");
        assert_eq!(s.notice.as_deref(), Some(said));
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
