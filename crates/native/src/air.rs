//! Aircraft and campaigns on the native screens (`plans/native-client.md` Phase 2b): the air wing page for one
//! aircraft and its base, aiming a strike or a recon on the map, rebasing, upgrading, and campaigns (the AI plans
//! a member's orders at End turn; a member given an order of the player's own leaves). The web's are
//! `app/src/mobile/trays/AirTray.tsx`, `mobile/pages/AirWingPage.tsx` and `mobile/campaigns/Campaigns.tsx`; the
//! rules are `legatum_client::air` and `legatum_client::campaigns`, and the core validates every order.
//!
//! A child of `session` (it reads the session's state as `session.rs` does); Swift draws it in `NativeAir.swift`
//! and `NativeCampaign.swift`.

use super::*;
use crate::art::{Picture, unit_picture};
use legatum_client::air::{
    AirState, Spot, air_headline, air_rings, air_state, air_upgrades, aircraft_needing_orders,
    rebase_options, recon_blocker, recon_targets, set_air_order, spots_in, strike_outcome,
    strike_range,
};
use legatum_client::campaigns::{
    army_words, campaign_of, campaigns_of, choice_for, leavers, set_campaign,
};
use legatum_client::city::bearing;
use legatum_client::fight::walls_name;
use legatum_client::unit_orders::pending_promotion;
use legatum_core::UnitKind;
use legatum_core::data::{fighter_guard_radius, has_unlimited_air_range, is_fighter};
use legatum_core::rules::promotion::{perk_name, perk_summary};
use legatum_core::view::{AircraftView, CityView};
use legatum_render::overlay::{AirMarks, AirRingMark};

/// The aimed strike's result while an online game's host has not answered its forecast yet (the page says it once,
/// under its Strike heading).
const FORECAST_PENDING: &str = "Working out the damage…";

/// What the player is aiming an aircraft at on the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Aim {
    Strike,
    Recon,
}

/// The session's air and campaign state.
#[derive(Default)]
pub(super) struct AirUi {
    /// The aircraft the air page or the aim is about.
    plane: Option<UnitId>,
    aim: Option<Aim>,
    /// The strike target tapped while aiming: its forecast shows until Strike or a second tap.
    target: Option<Hex>,
    /// Fighters patrol until damaged. A Bomber waits for this turn only.
    held: Vec<UnitId>,
    /// Patrols that took damage and aircraft that finished repairs ask even without a target.
    woken: Vec<UnitId>,
    /// Campaign offers answered Not now: the city and the units it named.
    declined: Vec<(CityId, Vec<UnitId>)>,
}

/// The air wing page (`air_page` in the snapshot).
#[derive(Debug, Serialize)]
pub struct AirPage {
    pub plane: UnitId,
    pub name: String,
    pub picture: Picture,
    pub city: CityId,
    pub city_name: String,
    pub hp: i32,
    pub fighter: bool,
    /// Health restored by Heal, only for a damaged aircraft with no order.
    pub heal_amount: Option<i32>,
    pub healing: bool,
    /// What it is doing, in a line ("2 targets within 8 tiles").
    pub status: String,
    /// A ready Fighter's Air Superiority range; None otherwise (its status says it).
    pub reach: Option<String>,
    /// "Short of Oil. Strength reduced by 25%." (or Steel, or both).
    pub unsupplied: Option<String>,
    /// Its order this turn, as the status says it; Cancel order takes it back.
    pub ordered: bool,
    /// Held this turn (Air Superiority or Wait answered).
    pub held: bool,
    /// The aircraft in the same hangar, this one included.
    pub hangar: Vec<HangarRow>,
    /// Everything in reach, hostile first (best result first once every forecast is in), then those at Peace.
    pub targets: Vec<TargetRow>,
    /// Online, the host still owes a forecast for a hostile target: the rows keep the map's order.
    pub forecasts_pending: bool,
    /// The target the filled button strikes before the player picks a row. None: keeping the aircraft as it is leads
    /// (a Fighter, an order given, every strike stopped by an Air Defence, or online, where a forecast landing would
    /// change the button by itself).
    pub best: Option<Hex>,
    /// Why there is nothing to strike, when the list is empty or only at Peace.
    pub no_target: Option<String>,
    /// Why it cannot scout now; None: it can.
    pub recon_blocker: Option<String>,
    /// "Next turn you see 2 tiles around the tile you choose. This uses its order for the turn."
    pub scout_line: String,
    /// Known places it can scout, for a list path (VoiceOver) beside tapping the map.
    pub scouts: Vec<TargetRow>,
    pub rebases: Vec<legatum_client::air::RebaseOption>,
    pub upgrades: Vec<legatum_client::air::UpgradeRow>,
    /// "Air Superiority" for a Fighter, "Wait" for a Bomber; None when it has an order.
    pub hold_label: Option<String>,
    /// The air perks it holds, and the one chosen this turn.
    pub perks: Vec<crate::session::unit_orders::unit_page::HeldPerk>,
    /// Its promotion, while one waits: two air perks, chosen on the page (free: it still flies).
    pub promotion: Option<AirPromotion>,
    /// Naming it, once it reaches level 3.
    pub rename: Option<crate::session::unit_orders::unit_page::RenameLine>,
    /// Disband, asked first; None once the game is over.
    pub disband: Option<AirDisband>,
}

#[derive(Debug, Serialize)]
pub struct AirPromotion {
    pub choices: Vec<crate::session::unit_orders::PerkChoice>,
    /// "Free: it still flies. Kept when it upgrades."
    pub note: String,
}

#[derive(Debug, Serialize)]
pub struct AirDisband {
    /// "Disband this Fighter? It is gone for good."
    pub confirm: String,
    /// What it frees: "Frees a hangar slot and 1 Oil".
    pub frees: String,
    /// Disbanding is its order this turn (Cancel order takes it back).
    pub on: bool,
}

#[derive(Debug, Serialize)]
pub struct HangarRow {
    pub id: UnitId,
    pub name: String,
    pub picture: Picture,
    pub hp: i32,
    pub status: String,
    /// Its one order this turn is still free.
    pub free: bool,
}

#[derive(Debug, Serialize)]
pub struct TargetRow {
    pub at: Hex,
    /// "Surat (Rifleman) · Mughals".
    pub name: String,
    /// The target in a word or two, for the dock's "Strike Surat".
    pub short: String,
    /// "5 tiles NE".
    pub place: String,
    /// "−32 city health", "Destroys it", "Declare War first"; empty while the host still owes its forecast.
    pub result: String,
    pub peace: bool,
    /// The strike destroys the target (or drops a city to 0).
    pub kill: bool,
}

/// Aiming on the map (`air_aim` in the snapshot): the line the screens show, and the aimed strike's forecast.
#[derive(Debug, Serialize)]
pub struct AirAimSnapshot {
    pub plane: UnitId,
    pub picture: Picture,
    pub aim: Aim,
    pub title: String,
    pub sub: String,
    /// The tapped target, waiting for Strike.
    pub target: Option<AimedStrike>,
}

#[derive(Debug, Serialize)]
pub struct AimedStrike {
    pub at: Hex,
    pub name: String,
    pub result: String,
    /// 0: no damage to show (the forecast is not in, or the strike is stopped).
    pub defender_hp: i32,
    pub defender_hp_after: i32,
    /// An Air Defence meets it: what the duel does to the aircraft, once its forecast is in.
    pub intercept: Option<String>,
    /// Why it lands on a city with an Air Defence, once its forecast is in.
    pub note: Option<String>,
    /// The forecast is in and nothing hits back. False while it is not known.
    pub safe: bool,
}

/// A campaign for the selected unit (`campaign` in the snapshot): its card when it is a member, else the offer to
/// start or join one against the city it is sent at.
#[derive(Debug, Serialize)]
pub struct CampaignCard {
    pub city: CityId,
    pub city_name: String,
    /// A member: the card replaces the unit's orders. Otherwise "Campaign against X" / "Join the campaign against X".
    pub member: bool,
    /// A campaign against the city is already under way.
    pub joining: bool,
    /// March, Gather, Assault (the track), and the stage in words.
    pub phase: Option<String>,
    pub label: String,
    pub stage: String,
    /// "3 Riflemen, 1 Cannon".
    pub army: String,
    /// "Army: 3 Riflemen, 1 Cannon. The army moves this unit each turn."
    pub army_line: String,
    pub members: Vec<UnitId>,
    /// The city's health and Walls together.
    pub city_hp: i32,
    pub city_max_hp: i32,
    /// Its Walls stand: the meter is stone, else the health colour.
    pub walls: bool,
    /// "Surat: 280 of 300, health and Walls".
    pub defence: String,
    /// No member can enter the city.
    pub needs_melee: bool,
}

/// The offer to start or join a campaign (`campaign_offer`).
#[derive(Debug, Serialize)]
pub struct CampaignOfferSnapshot {
    pub city: CityId,
    pub city_name: String,
    pub units: Vec<UnitId>,
    pub joining: bool,
    /// "Start a campaign against Surat?" / "Join the campaign against Surat?".
    pub title: String,
    pub army: String,
    /// "Surat: 280 of 300, health and Walls".
    pub defence: String,
    /// "If they all gather within 3 tiles first, they attack with +25% strength for 2 turns."
    pub gather: String,
    /// No unit offered can enter the city: the card's warning.
    pub needs_melee: bool,
}

/// One campaign in a line (`campaigns`).
#[derive(Debug, Serialize)]
pub struct CampaignRow {
    pub city: CityId,
    pub city_name: String,
    pub label: String,
    pub units: usize,
    pub first: UnitId,
    pub needs_melee: bool,
}

/// One of your aircraft in a line (`aircraft`).
#[derive(Debug, Serialize)]
pub struct AircraftLine {
    pub id: UnitId,
    pub city: CityId,
    pub name: String,
    pub picture: Picture,
    pub hp: i32,
    pub status: String,
}

/// A city's Walls stand (not built, or broken, and the meter is its health alone).
fn walls_stand(c: &CityView) -> bool {
    c.walls && !c.walls_breached && c.walls_max_hp > 0
}

/// The one defence line of a campaign's city: "Surat: 280 of 300, health and Walls", "Surat: 180 of 200, health ·
/// Walls broken", "Surat: 180 of 200, health".
fn defence_line(view: &PlayerView, c: &CityView) -> String {
    let walls = walls_name(view, c);
    let (hp, max) = (c.hp + c.walls_hp, c.max_hp + c.walls_max_hp);
    // A breach destroys the Walls (`rules::battle` `destroy_walls`): `walls` is false and `walls_breached` true then.
    // Standing Walls whose bar was never seen (`walls_max_hp` 0) are left out of the numbers, never called broken.
    if walls_stand(c) {
        format!("{}: {hp} of {max}, health and {walls}", c.name)
    } else if c.walls_breached && !c.walls {
        format!("{}: {hp} of {max}, health · {walls} broken", c.name)
    } else {
        format!("{}: {hp} of {max}, health", c.name)
    }
}

fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

fn air_unsupplied_line(
    unsupplied: Option<legatum_core::resources::Resource>,
    unsupplied_steel: bool,
) -> Option<String> {
    let pct = legatum_core::resources::UNSUPPLIED_STRENGTH_PERCENT;
    match (unsupplied, unsupplied_steel) {
        (Some(r), true) => Some(format!(
            "Short of {} and Steel. Strength reduced by {pct}%.",
            legatum_core::resources::name(r)
        )),
        (Some(r), false) => Some(format!(
            "Short of {}. Strength reduced by {pct}%.",
            legatum_core::resources::name(r)
        )),
        (None, true) => Some(format!("Short of Steel. Strength reduced by {pct}%.")),
        (None, false) => None,
    }
}

impl ClientSession {
    fn own_aircraft(&self, plane: UnitId) -> Option<(&AircraftView, &CityView)> {
        let view = &self.view;
        let a = view
            .aircraft
            .iter()
            .find(|a| a.id == plane && a.owner == view.me)?;
        let city = view
            .cities
            .iter()
            .find(|c| c.id == a.city && c.owner == view.me)?;
        Some((a, city))
    }

    /// Reissue one-turn repairs from the actual plan, so cancellation, undo and replacement
    /// take effect without keeping a second list of healing aircraft.
    pub(super) fn next_air_plan(&mut self, before: &PlayerView) -> Plan {
        let view = &self.view;
        let mut orders = Vec::new();
        self.air.woken.clear();
        self.air.held.retain(|id| {
            let Some(a) = view
                .aircraft
                .iter()
                .find(|a| a.id == *id && a.owner == view.me && is_fighter(a.kind))
            else {
                return false;
            };
            let damaged = before
                .aircraft
                .iter()
                .any(|old| old.id == *id && old.hp > a.hp);
            if damaged {
                self.air.woken.push(*id);
            }
            !damaged
        });
        if !view.finished {
            for a in view.aircraft.iter().filter(|a| {
                a.owner == view.me && legatum_client::air::healing(&self.plan.orders, a.id)
            }) {
                if a.hp < legatum_core::data::UNIT_HP {
                    orders.push(Order::AirHeal { plane: a.id });
                } else {
                    self.air.woken.push(a.id);
                }
            }
        }
        Plan::new(orders)
    }

    pub(super) fn air_aiming(&self) -> bool {
        self.air.aim.is_some()
    }

    /// Aircraft with a target in reach and no answer yet, then those with a promotion waiting (TS
    /// `readyPromotions`): they are decisions, after the units.
    pub(super) fn air_decisions(&self) -> Vec<Decision> {
        let view = &self.view;
        let orders = &self.plan.orders;
        let mut ready: Vec<(&AircraftView, &CityView)> =
            aircraft_needing_orders(view, orders, &self.air.held);
        let mut promoting: Vec<(&AircraftView, &CityView)> = view
            .aircraft
            .iter()
            .filter(|a| {
                !view.finished
                    && ((a.promotion_choices.is_some()
                        && pending_promotion(orders, a.id).is_none())
                        || (self.air.woken.contains(&a.id)
                            && !self.air.held.contains(&a.id)
                            && legatum_client::air::pending_air_order(view, orders, a.id)
                                .is_none()))
            })
            .filter(|a| !ready.iter().any(|(r, _)| r.id == a.id))
            .filter_map(|a| self.own_aircraft(a.id))
            .collect();
        promoting.sort_by_key(|(a, _)| a.id);
        ready.extend(promoting);
        ready
            .into_iter()
            .map(|(a, c)| Decision::Air {
                id: a.id,
                label: format!("{} in {}", unit_name(view, a.owner, a.kind), c.name),
            })
            .collect()
    }

    /// Open the air wing page for `plane`.
    pub(super) fn open_air(&mut self, plane: UnitId) {
        if self.own_aircraft(plane).is_none() {
            self.notice = Some("That aircraft is not yours.".into());
            return;
        }
        self.select(None);
        self.picker = None;
        self.tap = None;
        self.air.plane = Some(plane);
        self.air.aim = None;
        self.air.target = None;
        self.page = Some(Page::Air);
    }

    /// The page or aim is put away.
    pub(super) fn close_air(&mut self) {
        self.air.plane = None;
        self.air.aim = None;
        self.air.target = None;
    }

    /// A map tap while aiming: a strike target shows its forecast (a second tap orders it), a recon tile is scouted.
    pub(super) fn air_tap(&mut self, hex: Hex) -> Result<(), String> {
        let (Some(plane), Some(aim)) = (self.air.plane, self.air.aim) else {
            return Ok(());
        };
        let Some((a, city)) = self.own_aircraft(plane) else {
            self.close_air();
            return Ok(());
        };
        match aim {
            Aim::Recon => {
                if recon_targets(&self.view, city.pos, a.kind).contains(&hex) {
                    self.give_air(plane, Order::AirRecon { plane, target: hex })?;
                } else {
                    self.notice = Some(format!(
                        "Out of reach: it scouts up to {} tiles from {}.",
                        strike_range(a.kind),
                        city.name
                    ));
                }
            }
            Aim::Strike => {
                let range = legatum_client::air::reach(a.kind);
                let (hostile, peaceful) = spots_in(&self.view, city.pos, range, &self.plan.orders);
                if hostile.iter().any(|s| s.at == hex) {
                    if self.air.target == Some(hex) {
                        self.give_air(plane, Order::AirStrike { plane, target: hex })?;
                    } else {
                        self.air.target = Some(hex);
                    }
                } else if let Some(s) = peaceful.iter().find(|s| s.at == hex) {
                    self.air.target = None;
                    self.notice = Some(format!(
                        "You are {} with them. {}.",
                        legatum_client::air::peace_word(&self.view, std::slice::from_ref(s)),
                        legatum_client::air::peace_strike_text(
                            &self.view,
                            s.owner,
                            &self.plan.orders
                        )
                    ));
                } else {
                    self.air.target = None;
                    self.notice = Some("Tap a marked target.".into());
                }
            }
        }
        Ok(())
    }

    /// The aircraft page or aim on screen, for `Snapshot::place`.
    pub(super) fn air_place(&self) -> (Option<UnitId>, Option<Aim>, Option<Hex>) {
        (self.air.plane, self.air.aim, self.air.target)
    }

    /// Give an aircraft its one order this turn; on success the air page shows it again.
    fn give_air(&mut self, plane: UnitId, order: Order) -> Result<(), String> {
        if self.settling {
            return Ok(());
        }
        if self.own_aircraft(plane).is_none() {
            self.notice = Some("That aircraft is not yours.".into());
            return Ok(());
        }
        let from_aim = self.air.aim.is_some();
        self.edit_plan(|plan, view| set_air_order(view, &mut plan.orders, plane, Some(order)))?;
        if self.notice.is_none() {
            self.air.held.retain(|p| *p != plane);
            if from_aim {
                // Ordered on the map: back to the map, where its line now shows.
                self.close_air();
                self.page = None;
            } else {
                self.air.aim = None;
                self.air.target = None;
                self.air.plane = Some(plane);
                self.page = Some(Page::Air);
            }
        }
        Ok(())
    }

    pub(super) fn air_request(&mut self, request: Request) -> Result<(), String> {
        match request {
            Request::OpenAir { plane } => self.open_air(plane),
            Request::AimAir { plane, aim } => {
                if self.own_aircraft(plane).is_none() {
                    self.notice = Some("That aircraft is not yours.".into());
                } else {
                    self.air.plane = Some(plane);
                    self.air.aim = Some(aim);
                    self.air.target = None;
                    self.page = None;
                }
            }
            Request::StopAim => {
                // Back to the page it was aimed from.
                if self.air.plane.is_some() {
                    self.air.aim = None;
                    self.air.target = None;
                    self.page = Some(Page::Air);
                }
            }
            Request::AirStrike { plane, target } => {
                self.give_air(plane, Order::AirStrike { plane, target })?
            }
            Request::AirHeal { plane } => self.give_air(plane, Order::AirHeal { plane })?,
            Request::AirRecon { plane, target } => {
                self.give_air(plane, Order::AirRecon { plane, target })?
            }
            Request::Rebase { plane, to } => self.give_air(plane, Order::Rebase { plane, to })?,
            Request::UpgradeAircraft { plane, to } => {
                self.give_air(plane, Order::UpgradeAircraft { plane, to })?
            }
            Request::HoldAir { plane, on } => {
                if self.own_aircraft(plane).is_some() {
                    let held = &mut self.air.held;
                    held.retain(|p| *p != plane);
                    if on {
                        held.push(plane);
                    }
                }
            }
            Request::CancelAirOrder { plane } => {
                let resume = legatum_client::air::healing(&self.plan.orders, plane)
                    && self
                        .own_aircraft(plane)
                        .is_some_and(|(a, _)| is_fighter(a.kind));
                self.edit_plan(|plan, view| set_air_order(view, &mut plan.orders, plane, None))?;
                if resume && self.notice.is_none() && !self.air.held.contains(&plane) {
                    self.air.held.push(plane);
                }
            }
            Request::PromoteAircraft { plane, perk } => match self.own_aircraft(plane) {
                None => self.notice = Some("That aircraft is not yours.".into()),
                Some((a, _)) if !a.promotion_choices.is_some_and(|c| c.contains(&perk)) => {
                    self.notice = Some("That promotion is not on offer.".into())
                }
                Some(_) => self.edit_plan(|plan, _| {
                    legatum_client::unit_orders::set_promotion(&mut plan.orders, plane, perk)
                })?,
            },
            Request::DisbandAircraft { plane, on } => {
                let pending =
                    legatum_client::air::pending_air_order(&self.view, &self.plan.orders, plane);
                let disbanding = pending.is_some_and(|o| matches!(o, Order::DisbandUnit { .. }));
                if on == disbanding {
                    // Sent again: it is so already.
                } else if pending.is_some() && !disbanding {
                    // Its one order this turn is given: Disband would replace it without a word.
                    self.notice = Some("Cancel its order first.".into());
                } else if disbanding {
                    self.edit_plan(|plan, view| {
                        set_air_order(view, &mut plan.orders, plane, None)
                    })?;
                } else {
                    self.give_air(plane, Order::DisbandUnit { unit: plane })?;
                }
            }
            Request::SetCampaign { units, city } => {
                let mine = units.iter().all(|u| self.own_unit(*u).is_some());
                if !mine || units.is_empty() {
                    self.notice = Some("Those units are not yours.".into());
                } else {
                    self.edit_plan(|plan, view| {
                        set_campaign(&mut plan.orders, view, &units, city)
                    })?;
                }
            }
            Request::LaunchCampaign => {
                let offer = legatum_client::campaigns::offer(
                    &self.view,
                    &self.plan.orders,
                    &self.air.declined,
                )
                .map(|o| (o.city.id, o.units.iter().map(|u| u.id).collect::<Vec<_>>()));
                match offer {
                    Some((city, units)) => self.edit_plan(|plan, view| {
                        set_campaign(&mut plan.orders, view, &units, Some(city))
                    })?,
                    None => self.notice = Some("There is no campaign to launch.".into()),
                }
            }
            Request::DeclineCampaign => {
                if let Some(o) = legatum_client::campaigns::offer(
                    &self.view,
                    &self.plan.orders,
                    &self.air.declined,
                ) {
                    let entry = (o.city.id, o.units.iter().map(|u| u.id).collect());
                    self.air.declined.push(entry);
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// The orders End turn and an online Ready submit: the player's, members given an order of their own leaving
    /// their campaign, and each campaign's orders for its members, planned from this seat's view
    /// (`app/src/campaigns.ts` `addCampaignOrders`).
    pub(super) fn orders_with_campaigns(&self) -> Vec<Order> {
        let view = &self.view;
        let mut out = self.plan.orders.clone();
        out.extend(leavers(view, &self.plan.orders));
        let campaigns = campaigns_of(view, &self.plan.orders);
        if campaigns.iter().all(|c| c.target.is_none()) {
            return out;
        }
        let Ok(view_json) = serde_json::to_string(view) else {
            return out;
        };
        for c in campaigns.iter().filter(|c| c.target.is_some()) {
            let members: Vec<UnitId> = c.members.iter().map(|u| u.id).collect();
            let Ok(members_json) = serde_json::to_string(&members) else {
                continue;
            };
            let Ok(answer) =
                legatum_wasm::campaign_orders_json(&view_json, c.city.0, &members_json)
            else {
                continue;
            };
            let Ok(plan) = serde_json::from_str::<Value>(&answer) else {
                continue;
            };
            let orders: Vec<Order> =
                serde_json::from_value(plan["orders"].clone()).unwrap_or_default();
            for o in orders {
                let Some(u) = unit_action(&o) else { continue };
                if members.contains(&u) && !out.iter().any(|p| unit_action(p) == Some(u)) {
                    out.push(o);
                }
            }
        }
        out
    }

    /// The air wing page for the open aircraft.
    pub(super) fn air_page(&self) -> Option<AirPage> {
        if self.page != Some(Page::Air) {
            return None;
        }
        let view = &self.view;
        let orders = &self.plan.orders;
        let (plane, city) = self.own_aircraft(self.air.plane?)?;
        let held = &self.air.held;
        let state = air_state(view, city, plane, orders, held.contains(&plane.id));
        let range = legatum_client::air::reach(plane.kind);
        let (hostile, peaceful) = spots_in(view, city.pos, range, orders);
        let walls = |at: Hex| {
            let city = view.cities.iter().find(|c| c.pos == at);
            city.map_or("Walls", |c| walls_name(view, c))
        };
        // Each row with whether its strike can land, and its damage: a stopped strike sorts last.
        let mut targets: Vec<((bool, i32), TargetRow)> = hostile
            .iter()
            .map(|s| {
                let f = self.strike_forecast(plane.id, s.at);
                let result = match &f {
                    Some(f) if f.air_defence.is_none() => strike_outcome(f, s.city, walls(s.at)),
                    Some(_) => self.air_defence_stops(plane.id, s.at).into(),
                    None if self.known_air_defence(plane, s.at) => {
                        self.air_defence_stops(plane.id, s.at).into()
                    }
                    None if self.strike_pending(plane.id, s.at) => String::new(),
                    None if s.surprise => "When the War starts".into(),
                    None => "No strike possible".into(),
                };
                let lands = f.as_ref().map_or_else(
                    || !self.known_air_defence(plane, s.at),
                    |f| f.air_defence.is_none(),
                );
                let damage = f.as_ref().map_or(-1, |f| f.expected_damage_to_defender);
                (
                    (lands, damage),
                    self.target_row(
                        city,
                        s,
                        result,
                        false,
                        lands && f.is_some_and(|f| f.win_chance >= 100),
                    ),
                )
            })
            .collect();
        let forecasts_pending = hostile.iter().any(|s| self.strike_pending(plane.id, s.at));
        if !forecasts_pending {
            targets.sort_by_key(|t| std::cmp::Reverse(t.0));
        }
        let fighter = is_fighter(plane.kind);
        let ordered = matches!(state, AirState::Ordered { .. });
        let best = (!fighter && !ordered && !held.contains(&plane.id) && self.online.is_none())
            .then(|| targets.iter().find(|((lands, _), _)| *lands))
            .flatten()
            .map(|(_, t)| t.at);
        let mut targets: Vec<TargetRow> = targets.into_iter().map(|(_, t)| t).collect();
        targets.extend(peaceful.iter().map(|s| {
            let result = legatum_client::air::peace_strike_text(view, s.owner, orders);
            self.target_row(city, s, result, true, false)
        }));
        let no_target = hostile.is_empty().then(|| {
            match (peaceful.is_empty(), range) {
                // The web's `noTargetReason`, word for word.
                (false, _) => legatum_client::air::peaceful_reason(view, &peaceful, orders),
                (true, None) => "No enemy unit or city is visible on the map.".into(),
                (true, Some(r)) => format!(
                    "No enemy unit or city is visible within {r} tiles of {}.",
                    city.name
                ),
            }
        });
        let scoutable = recon_targets(view, city.pos, plane.kind);
        let scouts = hostile
            .iter()
            .chain(&peaceful)
            .filter(|s| has_unlimited_air_range(plane.kind) || scoutable.contains(&s.at))
            .map(|s| self.target_row(city, s, String::new(), false, false))
            .collect();
        // Only beside "2 targets within 5 tiles": otherwise the status gives the range.
        let reach = (fighter && matches!(state, AirState::Ready { .. })).then(|| {
            format!(
                "Air Superiority within {} tiles of {}",
                fighter_guard_radius(plane.kind),
                city.name
            )
        });
        let hangar = view
            .aircraft
            .iter()
            .filter(|a| a.city == city.id && a.owner == view.me)
            .map(|a| {
                let s = air_state(view, city, a, orders, held.contains(&a.id));
                HangarRow {
                    id: a.id,
                    name: self.plane_name(a),
                    picture: self.plane_picture(a),
                    hp: a.hp,
                    free: !matches!(s, AirState::Ordered { .. }),
                    status: air_headline(view, a, city, &s, orders),
                }
            })
            .collect();
        Some(AirPage {
            plane: plane.id,
            name: self.plane_name(plane),
            picture: self.plane_picture(plane),
            city: city.id,
            city_name: city.name.clone(),
            hp: plane.hp,
            fighter,
            heal_amount: (!ordered && plane.hp < legatum_core::data::UNIT_HP && !view.finished)
                .then(|| legatum_client::air::heal_amount(plane, orders)),
            healing: matches!(
                state,
                AirState::Ordered {
                    order: Order::AirHeal { .. }
                }
            ),
            status: air_headline(view, plane, city, &state, orders),
            reach,
            unsupplied: air_unsupplied_line(plane.unsupplied, plane.unsupplied_steel),
            ordered,
            held: held.contains(&plane.id),
            hangar,
            targets,
            forecasts_pending,
            best,
            no_target,
            recon_blocker: recon_blocker(view, city, plane, orders),
            scout_line: format!(
                "Next turn you see {} tiles around the tile you choose. This uses its order for the turn.",
                legatum_core::data::RECON_RADIUS
            ),
            scouts,
            rebases: if ordered {
                Vec::new()
            } else {
                rebase_options(view, city.id, orders)
            },
            upgrades: air_upgrades(view, plane, orders),
            hold_label: (!ordered)
                .then(|| if fighter { "Air Superiority" } else { "Wait" }.to_string()),
            perks: self.air_perks(plane),
            promotion: plane
                .promotion_choices
                .filter(|_| !view.finished && pending_promotion(orders, plane.id).is_none())
                .map(|choices| AirPromotion {
                    choices: choices
                        .iter()
                        .map(|&perk| crate::session::unit_orders::PerkChoice {
                            perk,
                            name: perk_name(perk),
                            summary: perk_summary(perk),
                        })
                        .collect(),
                    note: legatum_client::unit_orders::air_promotion_note(plane),
                }),
            rename: crate::session::unit_orders::unit_page::RenameLine::of(
                view,
                orders,
                (plane.id, plane.owner, plane.level, true),
                plane.name.as_deref(),
                true,
            ),
            disband: (!view.finished).then(|| {
                let need = legatum_core::resources::unit_need(plane.kind)
                    .map(legatum_core::resources::name);
                AirDisband {
                    confirm: format!(
                        "Disband this {}? It is gone for good.",
                        unit_name(view, plane.owner, plane.kind)
                    ),
                    frees: match need {
                        Some(r) => format!("Frees a hangar slot and 1 {r}"),
                        None => "Frees a hangar slot".into(),
                    },
                    on: matches!(
                        state,
                        AirState::Ordered {
                            order: Order::DisbandUnit { .. }
                        }
                    ),
                }
            }),
        })
    }

    /// The air perks the aircraft holds, then the one chosen this turn.
    fn air_perks(
        &self,
        plane: &AircraftView,
    ) -> Vec<crate::session::unit_orders::unit_page::HeldPerk> {
        let chosen = pending_promotion(&self.plan.orders, plane.id);
        plane
            .promotions
            .iter()
            .map(|p| (*p, false))
            .chain(chosen.map(|p| (p, true)))
            .map(
                |(perk, chosen_now)| crate::session::unit_orders::unit_page::HeldPerk {
                    name: perk_name(perk),
                    summary: perk_summary(perk),
                    chosen_now,
                },
            )
            .collect()
    }

    fn plane_name(&self, a: &AircraftView) -> String {
        a.name
            .clone()
            .unwrap_or_else(|| unit_name(&self.view, a.owner, a.kind).to_string())
    }

    fn plane_picture(&self, a: &AircraftView) -> Picture {
        unit_picture(a.kind, self.view.faction_of(a.owner))
    }

    fn target_row(
        &self,
        city: &CityView,
        s: &Spot,
        result: String,
        peace: bool,
        kill: bool,
    ) -> TargetRow {
        let n = city.pos.distance(s.at);
        TargetRow {
            at: s.at,
            name: legatum_client::air::spot_title(&s.name),
            short: legatum_client::air::target_words(&self.view, s.at),
            place: format!("{} {}", plural(n as usize, "tile"), bearing(city.pos, s.at)),
            result,
            peace,
            kill,
        }
    }

    /// The view shows an Air Defence in the city at `at`, which meets this aircraft whatever the forecast still has to
    /// say (core `air_defence_forecast`: any strike but a Stealth Bomber's), unless another of your strikes meets it
    /// first. `at` is a hostile target.
    fn known_air_defence(&self, plane: &AircraftView, at: Hex) -> bool {
        plane.kind != UnitKind::StealthBomber
            && !legatum_client::air::air_defence_spent(&self.view, &self.plan.orders, plane.id, at)
            && self
                .view
                .cities
                .iter()
                .any(|c| c.pos == at && c.has_air_defence)
    }

    /// A teammate's strike could meet the Air Defence at `at` before this aircraft's.
    fn teammate_first(&self, plane: UnitId, at: Hex) -> bool {
        legatum_client::air::teammate_may_meet_defence(&self.view, plane, at)
    }

    /// What an Air Defence that meets this strike does, in a few words (TS `AirTray`).
    fn air_defence_stops(&self, plane: UnitId, at: Hex) -> &'static str {
        if self.teammate_first(plane, at) {
            "Air Defence may stop it"
        } else {
            "Air Defence stops it"
        }
    }

    fn strike_ask(plane: UnitId, at: Hex) -> crate::online::ForecastAsk {
        crate::online::ForecastAsk {
            unit: plane,
            target: at,
            ranged: true,
            wars: Vec::new(),
        }
    }

    /// Online, the host has not answered this strike's forecast yet.
    fn strike_pending(&self, plane: UnitId, at: Hex) -> bool {
        self.online
            .as_ref()
            .is_some_and(|r| r.forecast_pending(&Self::strike_ask(plane, at)))
    }

    /// The strike's forecast with this turn's other strikes counted: one Air Defence stops only one of them.
    fn strike_forecast(&self, plane: UnitId, at: Hex) -> Option<BattleForecast> {
        let mut f = self.lone_strike_forecast(plane, at)?;
        if legatum_client::air::air_defence_spent(&self.view, &self.plan.orders, plane, at) {
            f.air_defence = None;
        }
        Some(f)
    }

    fn lone_strike_forecast(&self, plane: UnitId, at: Hex) -> Option<BattleForecast> {
        if let Some(remote) = &self.online {
            // Online, the host forecasts it (an online seat holds no game).
            let ask = Self::strike_ask(plane, at);
            let forecast = remote.forecast(ask.clone());
            if self.air.target == Some(at) {
                remote.ask_first(&ask);
            }
            return forecast;
        }
        let answer = self
            .with_game(|g| g.forecast_json(self.me, plane.0, at.q, at.r, "Ranged"))
            .ok()?;
        serde_json::from_str::<Option<BattleForecast>>(&answer)
            .ok()
            .flatten()
    }

    /// Aiming on the map.
    pub(super) fn air_aim(&self) -> Option<AirAimSnapshot> {
        let aim = self.air.aim?;
        let (plane, city) = self.own_aircraft(self.air.plane?)?;
        let name = self.plane_name(plane);
        let (title, sub) = match aim {
            Aim::Strike => {
                let range = legatum_client::air::reach(plane.kind);
                let (hostile, peaceful) = spots_in(&self.view, city.pos, range, &self.plan.orders);
                let within = range.map_or_else(String::new, |r| format!(" within {r} tiles"));
                let reach = if peaceful.is_empty() {
                    format!("{} in reach{within}", hostile.len())
                } else {
                    format!(
                        "{} in reach{within}, {} {}",
                        hostile.len(),
                        peaceful.len(),
                        legatum_client::air::peace_word(&self.view, &peaceful)
                    )
                };
                let title = self.air.target.map_or_else(
                    || {
                        if legatum_client::air::can_strike(
                            &self.view,
                            &hostile,
                            &peaceful,
                            &self.plan.orders,
                        ) {
                            "Tap a target to strike".to_string()
                        } else {
                            "No target to strike this turn".to_string()
                        }
                    },
                    |at| {
                        let words = legatum_client::air::target_words(&self.view, at);
                        let mut c = words.chars();
                        c.next().map_or(words.clone(), |f| {
                            f.to_uppercase().chain(c).collect::<String>()
                        })
                    },
                );
                (title, format!("{reach} · {name} from {}", city.name))
            }
            Aim::Recon => (
                "Tap a tile to scout".to_string(),
                format!(
                    "Next turn you see {} tiles around it · {name} from {}",
                    legatum_core::data::RECON_RADIUS,
                    city.name
                ),
            ),
        };
        let target = self.air.target.map(|at| {
            let f = self.strike_forecast(plane.id, at);
            let target_city = self.view.cities.iter().find(|c| c.pos == at);
            let spot_name = spots_in(&self.view, city.pos, None, &self.plan.orders)
                .0
                .into_iter()
                .find(|s| s.at == at)
                .map_or_else(|| "Target".to_string(), |s| s.name);
            let walls = target_city.map_or("Walls", |c| walls_name(&self.view, c));
            let landed = f.as_ref().filter(|f| f.air_defence.is_none());
            AimedStrike {
                at,
                name: spot_name,
                result: f.as_ref().map_or_else(
                    || {
                        if self.known_air_defence(plane, at) {
                            self.air_defence_stops(plane.id, at).to_string()
                        } else if self.strike_pending(plane.id, at) {
                            FORECAST_PENDING.to_string()
                        } else {
                            "Strikes when the War starts".to_string()
                        }
                    },
                    |f| match f.air_defence {
                        Some(_) => self.air_defence_stops(plane.id, at).to_string(),
                        None => strike_outcome(f, target_city.is_some(), walls),
                    },
                ),
                // A stopped strike does no damage: no health bar.
                defender_hp: landed.map_or(0, |f| f.defender_hp),
                defender_hp_after: landed.map_or(0, |f| {
                    (f.defender_hp - f.expected_damage_to_defender).max(0)
                }),
                note: (landed.is_some()
                    && plane.kind != UnitKind::StealthBomber
                    && target_city.is_some_and(|c| c.has_air_defence)
                    && legatum_client::air::air_defence_spent(
                        &self.view,
                        &self.plan.orders,
                        plane.id,
                        at,
                    ))
                .then(|| {
                    let whose = if self.teammate_first(plane.id, at) {
                        "another"
                    } else {
                        "your other"
                    };
                    format!("Air Defence stops {whose} strike")
                }),
                safe: landed.is_some(),
                intercept: f.as_ref().and_then(|f| Some((f, f.air_defence.as_ref()?))).map(|(f, d)| {
                    let lost = d.loss_chance >= 100;
                    let health = d.expected_damage_to_attacker;
                    // A strike that may get through says both outcomes (#2539), as the web's target list does.
                    let lands = strike_outcome(f, target_city.is_some(), walls);
                    match (self.teammate_first(plane.id, at), lost) {
                        (true, true) => format!("An Air Defence may shoot it down. If not: {lands}"),
                        (true, false) => format!(
                            "An Air Defence may stop it: your {name} loses {health} health. If not: {lands}"
                        ),
                        (false, true) => "An Air Defence meets it and shoots it down".to_string(),
                        (false, false) => format!(
                            "An Air Defence meets it: −{health} health, the strike does not land"
                        ),
                    }
                }),
            }
        });
        Some(AirAimSnapshot {
            plane: plane.id,
            picture: self.plane_picture(plane),
            aim,
            title,
            sub,
            target,
        })
    }

    /// The map's air marks: while an aircraft's page is open or it aims, its base's range rings and the tiles it can
    /// pick (`airOverlayFor`). The wing badge on each base's banner is a piece (`legatum_render::pieces`).
    pub(super) fn air_marks(&self) -> Option<AirMarks> {
        let view = &self.view;
        let (plane, city) = self.air.plane.and_then(|p| self.own_aircraft(p))?;
        let kinds: Vec<UnitKind> = view
            .aircraft
            .iter()
            .filter(|a| a.city == city.id && a.owner == view.me)
            .filter(|a| !legatum_client::air::healing(&self.plan.orders, a.id))
            .map(|a| a.kind)
            .collect();
        // While aiming, only the aiming aircraft's ring (a Fighter covers its strike range); on its page, the
        // whole hangar's rings.
        let kinds = if self.air.aim.is_some() {
            vec![plane.kind]
        } else {
            kinds
        };
        let rings = air_rings(&kinds)
            .into_iter()
            .map(|r| AirRingMark {
                radius: r.radius,
                guard: r.guard,
            })
            .collect();
        let candidates = match self.air.aim {
            Some(Aim::Strike) => {
                // Targets at Peace are left out: only what a tap can strike is marked.
                let (h, _) = spots_in(
                    view,
                    city.pos,
                    legatum_client::air::reach(plane.kind),
                    &self.plan.orders,
                );
                h.into_iter().map(|s| s.at).collect()
            }
            // A recon aim draws only the ring; the tapped tile shows as the order's line.
            Some(Aim::Recon) | None => Vec::new(),
        };
        let seat = view.players.iter().map(|p| p.faction).collect::<Vec<_>>();
        let colour = legatum_render::scene::seat_colors(&seat)
            .get(view.me.0 as usize)
            .copied()
            .unwrap_or([154, 51, 34, 255]);
        Some(AirMarks {
            center: city.pos,
            size: (view.width, view.height),
            rings,
            candidates,
            hot: self.air.target,
            attack: self.air.aim == Some(Aim::Strike),
            colour,
            labels: Vec::new(),
            raised: false,
        })
    }

    /// The selected unit's campaign: its card for a member, else the offer to start or join one at the city it is
    /// sent at.
    pub(super) fn campaign_card(&self) -> Option<CampaignCard> {
        let view = &self.view;
        let unit = self.selected_unit()?;
        let orders = &self.plan.orders;
        let campaigns = campaigns_of(view, orders);
        if let Some(city) = campaign_of(unit, orders) {
            let c = campaigns.iter().find(|c| c.city == city)?;
            let target = c.target?;
            let army = army_words(view, &c.members);
            return Some(CampaignCard {
                city,
                city_name: target.name.clone(),
                member: true,
                joining: true,
                phase: Some(format!("{:?}", c.phase().0)),
                label: c.label(),
                stage: c.stage(),
                army_line: format!("Army: {army}. The army moves this unit each turn."),
                army,
                members: c.members.iter().map(|u| u.id).collect(),
                city_hp: target.hp + target.walls_hp,
                city_max_hp: target.max_hp + target.walls_max_hp,
                walls: walls_stand(target),
                defence: defence_line(view, target),
                needs_melee: !c.can_take(),
            });
        }
        let target = choice_for(view, orders, unit)?;
        let joining = campaigns.iter().find(|c| c.city == target.id);
        let army = joining.map_or_else(String::new, |c| army_words(view, &c.members));
        Some(CampaignCard {
            city: target.id,
            city_name: target.name.clone(),
            member: false,
            joining: joining.is_some(),
            phase: None,
            label: if joining.is_some() {
                "Join campaign".to_string()
            } else {
                format!("Campaign against {}", target.name)
            },
            stage: "The army plans its own orders each turn to take the city.".into(),
            army_line: if army.is_empty() {
                String::new()
            } else {
                format!("Army: {army}.")
            },
            army,
            members: joining.map_or_else(Vec::new, |c| c.members.iter().map(|u| u.id).collect()),
            city_hp: target.hp + target.walls_hp,
            city_max_hp: target.max_hp + target.walls_max_hp,
            walls: walls_stand(target),
            defence: defence_line(view, target),
            needs_melee: false,
        })
    }

    pub(super) fn campaign_offer(&self) -> Option<CampaignOfferSnapshot> {
        let view = &self.view;
        // Aiming an aircraft is its own question: the offer waits until it is answered.
        if self.air.aim.is_some() {
            return None;
        }
        let o = legatum_client::campaigns::offer(view, &self.plan.orders, &self.air.declined)?;
        // Joining: the campaign already under way may hold the unit that enters the city.
        let running = o.joining
            && campaigns_of(view, &self.plan.orders)
                .iter()
                .any(|c| c.city == o.city.id && c.can_take());
        let needs_melee = !running
            && !o
                .units
                .iter()
                .any(|u| legatum_core::data::attacks_in_melee(u.kind));
        Some(CampaignOfferSnapshot {
            city: o.city.id,
            city_name: o.city.name.clone(),
            units: o.units.iter().map(|u| u.id).collect(),
            joining: o.joining,
            title: if o.joining {
                format!("Join the campaign against {}?", o.city.name)
            } else {
                format!("Start a campaign against {}?", o.city.name)
            },
            army: army_words(view, &o.units),
            defence: defence_line(view, o.city),
            gather: format!(
                "If they all gather within {} tiles first, they attack with +{}% strength for {} turns.",
                legatum_core::campaigns::GATHER_RADIUS,
                legatum_core::campaigns::PREPARED_PERCENT,
                legatum_core::campaigns::PREPARED_TURNS
            ),
            needs_melee,
        })
    }

    pub(super) fn aircraft_lines(&self) -> Vec<AircraftLine> {
        let view = &self.view;
        let held = &self.air.held;
        let mut out: Vec<AircraftLine> = view
            .aircraft
            .iter()
            .filter_map(|a| {
                let (_, city) = self.own_aircraft(a.id)?;
                let state = air_state(view, city, a, &self.plan.orders, held.contains(&a.id));
                Some(AircraftLine {
                    id: a.id,
                    city: city.id,
                    name: self.plane_name(a),
                    picture: self.plane_picture(a),
                    hp: a.hp,
                    status: air_headline(view, a, city, &state, &self.plan.orders),
                })
            })
            .collect();
        out.sort_by_key(|a| a.id);
        out
    }

    /// The first unit of the campaign against the city at `hex`.
    pub(super) fn campaign_first_unit_at(&self, hex: Hex) -> Option<UnitId> {
        campaigns_of(&self.view, &self.plan.orders)
            .into_iter()
            .find(|c| c.target.is_some_and(|t| t.pos == hex))
            .and_then(|c| c.members.first().map(|u| u.id))
    }

    pub(super) fn campaign_rows(&self) -> Vec<CampaignRow> {
        campaigns_of(&self.view, &self.plan.orders)
            .into_iter()
            .filter_map(|c| {
                Some(CampaignRow {
                    city: c.city,
                    city_name: c.target?.name.clone(),
                    label: c.label(),
                    units: c.members.len(),
                    first: c.members.first()?.id,
                    needs_melee: !c.can_take(),
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_core::game::{blank_game, spawn_unit};
    use legatum_core::state::{Aircraft, Map};
    use legatum_core::{GameState, Terrain, UnitKind};

    const ME: PlayerId = PlayerId(0);
    const FOE: PlayerId = PlayerId(2);

    fn at(c: i32, r: i32) -> Hex {
        Hex::from_offset(c, r)
    }

    fn city(state: &mut GameState, owner: PlayerId, pos: Hex) -> CityId {
        let settler = spawn_unit(state, owner, UnitKind::Settler, pos);
        legatum_core::rules::cities::found_city(state, settler, &mut Vec::new())
            .expect("the city is founded")
    }

    fn plane(state: &mut GameState, kind: UnitKind, city: CityId) -> UnitId {
        let id = state.alloc_unit_id();
        state.aircraft.push(Aircraft {
            id,
            kind,
            city,
            hp: 100,
            xp: 0,
            promotions: Vec::new(),
            name: None,
            record: Default::default(),
        });
        id
    }

    struct World {
        session: ClientSession,
        bomber: UnitId,
        biplane: UnitId,
        home: CityId,
        second: CityId,
        target: CityId,
        foe_unit: Hex,
        soldiers: Vec<UnitId>,
    }

    /// A small map at War: your two cities (a Bomber and a Biplane in the first), an enemy city 6 tiles east with a
    /// Rifleman beside it, and three of your Riflemen near it. `turn` sets the turn (offers wait for turn 100).
    fn world(turn: u32) -> World {
        world_at(turn, legatum_core::diplomacy::RelationState::War)
    }

    /// The same map with every empire in `relation` (Peace for a surprise war).
    fn world_at(turn: u32, relation: legatum_core::diplomacy::RelationState) -> World {
        world_with(turn, relation, |_, _| {})
    }

    /// The same map, changed by `build` (given the enemy city) before it is saved.
    fn world_with(
        turn: u32,
        relation: legatum_core::diplomacy::RelationState,
        build: impl FnOnce(&mut GameState, CityId),
    ) -> World {
        let mut setup = GameSetup::standard(3, [Faction::Switzerland, Faction::Byzantium]);
        // The Standard map's size: a campaign's look-ahead builds a whole map from the setup.
        setup.players[1].is_human = false;
        let (w, h) = (setup.width, setup.height);
        let mut state = blank_game(&setup, Map::new(w, h, Terrain::Grassland));
        state.turn = turn;
        for r in &mut state.diplomacy.as_mut().unwrap().relations {
            r.state = relation;
        }
        let home = city(&mut state, ME, at(3, 5));
        let second = city(&mut state, ME, at(3, 12));
        let target = city(&mut state, FOE, at(9, 5));
        let foe_unit = at(8, 8);
        spawn_unit(&mut state, FOE, UnitKind::Rifleman, foe_unit);
        spawn_unit(&mut state, ME, UnitKind::FieldCannon, at(5, 5));
        let soldiers = (0..3)
            .map(|i| spawn_unit(&mut state, ME, UnitKind::Rifleman, at(7, 4 + i)))
            .collect();
        let p = state.player_mut(ME);
        p.gold = 2000;
        p.techs
            .extend([legatum_core::TechId::Flight, legatum_core::TechId::AirPower]);
        let bomber = plane(&mut state, UnitKind::Bomber, home);
        let biplane = plane(&mut state, UnitKind::Biplane, home);
        build(&mut state, target);
        legatum_core::visibility::update_explored(&mut state);
        let save = legatum_wasm::json::state_to_json(&state);
        let mut session = ClientSession::load(&save).expect("the game loads");
        session.call(r#"{"m":"plan_ahead","on":false}"#).unwrap();
        World {
            session,
            bomber,
            biplane,
            home,
            second,
            target,
            foe_unit,
            soldiers,
        }
    }

    fn call(s: &mut ClientSession, request: Value) -> Snapshot {
        s.call(&request.to_string()).expect("a snapshot")
    }

    fn air_orders(s: &ClientSession, plane: UnitId) -> Vec<Order> {
        s.plan
            .orders
            .iter()
            .filter(|o| legatum_client::air::air_order_plane(&s.view, o) == Some(plane))
            .cloned()
            .collect()
    }

    #[test]
    fn every_aircraft_shows_its_painting() {
        let mut w = world(5);
        let art = |p: &Picture| p.art.clone().expect("a painting");
        let (bomber, biplane) = ("units/bomber-256.png", "units/biplane-256.png");
        let open = json!({"m": "open_air", "plane": w.bomber.0});
        let snap = call(&mut w.session, open);
        let page = snap.air_page.expect("the air wing page");
        assert_eq!(art(&page.picture), bomber);
        let row = page.hangar.iter().find(|r| r.id == w.biplane).unwrap();
        assert_eq!(art(&row.picture), biplane);
        let line = snap.aircraft.iter().find(|a| a.id == w.biplane).unwrap();
        assert_eq!(art(&line.picture), biplane);
        let aim = json!({"m": "aim_air", "plane": w.bomber.0, "aim": "strike"});
        let aim = call(&mut w.session, aim).air_aim.expect("the aim bar");
        assert_eq!(art(&aim.picture), bomber);
    }

    #[test]
    fn an_aircraft_with_a_target_is_a_decision_and_its_page_lists_what_it_can_do() {
        let mut w = world(5);
        let snap = call(&mut w.session, json!({"m": "snapshot"}));
        assert!(
            snap.decisions.iter().any(
                |d| matches!(d, Decision::Air { id, label } if *id == w.bomber && !label.contains(':'))
            ),
            "{:?}",
            snap.decisions
        );
        let snap = call(
            &mut w.session,
            json!({"m": "open_air", "plane": w.bomber.0}),
        );
        let page = snap.air_page.expect("the air wing page");
        assert_eq!(page.city, w.home);
        assert_eq!(page.hangar.len(), 2);
        assert!(
            page.status.starts_with("2 targets within 8 tiles"),
            "{}",
            page.status
        );
        let city_row = page
            .targets
            .iter()
            .find(|t| t.at == at(9, 5))
            .expect("the enemy city is a target");
        assert!(city_row.result.contains("health"), "{}", city_row.result);
        assert_eq!(city_row.place, "6 tiles E");
        assert!(page.recon_blocker.is_none());
        let rebase = page.rebases.iter().find(|r| r.city == w.second).unwrap();
        assert!(rebase.available);
        assert_eq!(page.hold_label.as_deref(), Some("Wait"));
        // The map shows the base and its rings while the page is open.
        let marks = w.session.marks();
        let air = marks.air.expect("the base's rings");
        assert_eq!(air.rings[0].radius, 8);
        assert!(air.candidates.is_empty());
        // A tap on the map puts the page away.
        let snap = call(&mut w.session, json!({"m": "tap", "hex": at(0, 0)}));
        assert!(snap.air_page.is_none());
        assert!(w.session.marks().air.is_none());
    }

    #[test]
    fn the_settle_lens_steps_aside_while_an_aircraft_aims() {
        let mut w = world(5);
        call(&mut w.session, json!({"m": "set_lens", "lens": "settle"}));
        assert!(!w.session.marks().settle.is_empty());
        for aim in ["strike", "recon"] {
            call(
                &mut w.session,
                json!({"m": "aim_air", "plane": w.bomber.0, "aim": aim}),
            );
            assert!(w.session.marks().settle.is_empty(), "{aim}");
            // The lens itself stays on: its sites come back with the aim put away.
            call(&mut w.session, json!({"m": "stop_aim"}));
            assert!(!w.session.marks().settle.is_empty(), "after {aim}");
        }
    }

    #[test]
    fn a_strike_is_aimed_on_the_map_forecast_then_ordered_and_cancelled() {
        let mut w = world(5);
        call(
            &mut w.session,
            json!({"m": "aim_air", "plane": w.bomber.0, "aim": "strike"}),
        );
        let air = w.session.marks().air.expect("aiming marks");
        assert!(air.attack);
        assert!(air.candidates.contains(&w.foe_unit));
        // A tile with nothing to strike is refused in words.
        let snap = call(&mut w.session, json!({"m": "tap", "hex": at(12, 12)}));
        assert_eq!(snap.notice.as_deref(), Some("Tap a marked target."));
        let snap = call(&mut w.session, json!({"m": "tap", "hex": w.foe_unit}));
        let aimed = snap.air_aim.unwrap().target.expect("the aimed strike");
        assert!(aimed.name.starts_with("Rifleman"), "{}", aimed.name);
        assert!(aimed.defender_hp_after < aimed.defender_hp);
        assert!(
            air_orders(&w.session, w.bomber).is_empty(),
            "one tap only aims"
        );
        let snap = call(&mut w.session, json!({"m": "tap", "hex": w.foe_unit}));
        assert_eq!(
            air_orders(&w.session, w.bomber),
            vec![Order::AirStrike {
                plane: w.bomber,
                target: w.foe_unit
            }]
        );
        // Ordered from the aim: back to the map, where its line shows.
        assert!(snap.air_page.is_none() && snap.air_aim.is_none());
        let snap = call(
            &mut w.session,
            json!({"m": "open_air", "plane": w.bomber.0}),
        );
        let page = snap.air_page.expect("its page");
        assert!(page.ordered);
        assert_eq!(page.status, "Striking the Rifleman this turn");
        // The queued strike shows on the map, from the base, in attack ink.
        let marks = w.session.marks();
        assert!(
            marks
                .pending
                .iter()
                .any(|l| l.from == at(3, 5) && l.to == w.foe_unit && l.attack),
            "{:?}",
            marks.pending
        );
        assert!(
            !snap
                .decisions
                .iter()
                .any(|d| matches!(d, Decision::Air { id, .. } if *id == w.bomber))
        );
        call(
            &mut w.session,
            json!({"m": "cancel_air_order", "plane": w.bomber.0}),
        );
        assert!(air_orders(&w.session, w.bomber).is_empty());
        // Strike ordered from the page's list, then the turn resolves with it.
        call(
            &mut w.session,
            json!({"m": "air_strike", "plane": w.bomber.0, "target": w.foe_unit}),
        );
        let hp_before = w
            .session
            .view
            .units
            .iter()
            .find(|u| u.pos == w.foe_unit)
            .unwrap()
            .hp;
        call(&mut w.session, json!({"m": "end_turn"}));
        let hp_after = w
            .session
            .view
            .units
            .iter()
            .find(|u| u.pos == w.foe_unit)
            .map_or(0, |u| u.hp);
        assert!(
            hp_after < hp_before,
            "the strike landed: {hp_before} -> {hp_after}"
        );
    }

    /// #2805: an ally's sight can show an empire you haven't met. The web's words (`airWing.test.ts`).
    #[test]
    fn a_target_of_an_empire_not_met_stays_unnamed() {
        let mut w = world_at(5, legatum_core::diplomacy::RelationState::Peace);
        call(
            &mut w.session,
            json!({"m": "open_air", "plane": w.bomber.0}),
        );
        w.session.view.diplomacy.met = w.session.view.players.iter().map(|p| p.team).collect();
        let met = w.session.air_page().unwrap();
        assert!(met.no_target.unwrap().starts_with("The Mongols are within"));
        w.session.view.diplomacy.met.clear();
        let page = w.session.air_page().unwrap();
        assert_eq!(
            page.no_target.as_deref(),
            Some(
                "An unknown empire is within reach: declare War to strike. You can strike the same turn."
            )
        );
        assert_eq!(page.targets.len(), 2);
        for t in &page.targets {
            assert!(
                t.name.ends_with(" ·\u{a0}Unknown\u{a0}empire"),
                "{}",
                t.name
            );
        }
    }

    /// #2805: three or more empires at Peace in reach are counted, as on the web (`airWing.test.ts`).
    #[test]
    fn three_empires_at_peace_are_counted_not_listed() {
        let w = world_at(5, legatum_core::diplomacy::RelationState::Peace);
        let spot = |owner: u8| legatum_client::air::Spot {
            at: at(9, 5),
            name: String::new(),
            owner: PlayerId(owner),
            city: false,
            camp: false,
            surprise: false,
        };
        let names =
            legatum_client::air::peace_with(&w.session.view, &[spot(1), spot(2), spot(3), spot(3)]);
        assert_eq!(names, vec!["3 empires".to_string()]);
        assert_eq!(legatum_client::air::is_are(&names), "3 empires are");

        // Two rival teams are a choice; two allies in one team are not, since a War is with both.
        let mut view = w.session.view.clone();
        let foe = view.players.iter().position(|p| p.id == FOE).unwrap();
        let (one, own) = (view.players[foe].clone(), view.team);
        let two = view
            .players
            .iter()
            .position(|p| p.team != one.team && p.team != own)
            .expect("a second rival team");
        let spots = [spot(one.id.0), spot(view.players[two].id.0)];
        let words = |v: &PlayerView| legatum_client::air::war_to_strike(v, &spots, &[]);
        assert_eq!(
            words(&view),
            ": declare War on one to strike it. You can strike the same turn"
        );
        let two_team = view.players[two].team;
        view.players[two].team = one.team;
        assert_eq!(
            words(&view),
            ": declare War to strike. You can strike the same turn"
        );

        // One ally and one empire at Peace: the hint is short enough to read, as on the web.
        let mut mixed = view.clone();
        let mine = mixed.team;
        for r in &mut mixed.diplomacy.relations {
            if r.between(mine, one.team) {
                r.state = legatum_core::diplomacy::RelationState::Alliance;
            }
        }
        mixed.players[two].team = two_team;
        assert!(
            legatum_client::air::peaceful_reason(&mixed, &spots, &[])
                .contains(" are within reach: declare War on one to strike it.")
        );

        // War already queued on one (an ally, so still at Peace): the hint asks only about the other, by name.
        view.players[two].team = two_team;
        let queued = [Order::DeclareWar {
            against: one.team,
            breach: false,
        }];
        let other = legatum_client::air::peace_with(&view, &spots[1..]).join(" and ");
        assert_eq!(
            legatum_client::air::war_to_strike(&view, &spots, &queued),
            format!(": declare War on {other} to strike. You can strike the same turn")
        );
    }

    /// #2805: War on an ally starts next turn, so neither the hint nor the target list offers a strike this turn; and a
    /// Peace guarantee says no War can be declared. The web's words (`airWing.test.ts`).
    #[test]
    fn war_on_an_ally_offers_no_strike_this_turn() {
        let mut w = world_at(5, legatum_core::diplomacy::RelationState::Peace);
        let team = w
            .session
            .view
            .players
            .iter()
            .find(|p| p.id == FOE)
            .unwrap()
            .team;
        let turn = w.session.view.turn;
        for a in &mut w.session.view.diplomacy.actions {
            if matches!(a.order, Order::DeclareWar { .. }) {
                a.effective_turn = turn + 1;
            }
        }
        call(
            &mut w.session,
            json!({"m": "open_air", "plane": w.bomber.0}),
        );
        let hint = |w: &World| w.session.air_page().unwrap().no_target.unwrap();
        assert!(hint(&w).ends_with(" are within reach: declare War to strike next turn."));
        w.session.plan.orders.push(Order::DeclareWar {
            against: team,
            breach: false,
        });
        assert!(hint(&w).ends_with(" but at Peace: War starts next turn."));
        let page = w.session.air_page().unwrap();
        assert!(
            page.targets
                .iter()
                .all(|t| t.result == "War starts next turn")
        );
        w.session.plan.orders.clear();
        for a in &mut w.session.view.diplomacy.actions {
            a.blocked_reason = Some("Peace is guaranteed".into());
        }
        assert!(hint(&w).ends_with(" within reach, but at Peace: you can't declare War now."));
        let results = |w: &World| -> Vec<String> {
            let page = w.session.air_page().unwrap();
            page.targets.into_iter().map(|t| t.result).collect()
        };
        assert!(results(&w).iter().all(|r| r == "Can't declare War now"));
        // Nothing here can be struck, so the aim bar doesn't ask for a tap.
        let aim_title = |w: &mut World| {
            call(
                &mut w.session,
                json!({"m": "aim_air", "plane": w.bomber.0, "aim": "strike"}),
            )
            .air_aim
            .unwrap()
            .title
        };
        assert_eq!(aim_title(&mut w), "No target to strike this turn");
        // A Peace guarantee says when it ends: `guarantee_until` is the first turn War can be declared.
        for r in &mut w.session.view.diplomacy.relations {
            r.guarantee_until = turn + 6;
        }
        call(
            &mut w.session,
            json!({"m": "open_air", "plane": w.bomber.0}),
        );
        assert!(hint(&w).ends_with(&format!(
            " within reach, but at Peace: you can't declare War before turn {}.",
            turn + 6
        )));
        let ends = format!("No War before turn {}", turn + 6);
        assert!(results(&w).iter().all(|r| *r == ends));
        for r in &mut w.session.view.diplomacy.relations {
            r.guarantee_until = 0;
        }

        // An ally is allied, not at Peace, and its rows say the strike waits a turn.
        for a in &mut w.session.view.diplomacy.actions {
            a.blocked_reason = None;
        }
        for r in &mut w.session.view.diplomacy.relations {
            r.state = legatum_core::diplomacy::RelationState::Alliance;
        }
        assert!(
            hint(&w)
                .ends_with(" within reach, but allied with you: declare War to strike next turn.")
        );
        assert!(
            results(&w)
                .iter()
                .all(|r| r == "Declare War, strike next turn")
        );
        let target = w.session.air_page().unwrap().targets[0].at;
        assert_eq!(aim_title(&mut w), "Tap a target to strike");
        w.session.air_tap(target).unwrap();
        assert_eq!(
            w.session.notice.as_deref(),
            Some("You are allied with them. Declare War, strike next turn.")
        );
    }

    #[test]
    fn a_strike_an_air_defence_stops_is_never_the_suggested_one() {
        let war = legatum_core::diplomacy::RelationState::War;
        let defend = |state: &mut GameState, target: CityId| {
            let city = state.cities.get_mut(&target).unwrap();
            city.buildings
                .insert(legatum_core::BuildingKind::AirDefence);
        };
        let page = |w: &mut World| {
            let open = json!({"m": "open_air", "plane": w.bomber.0});
            call(&mut w.session, open).air_page.expect("its page")
        };
        // Without one, the city is the better strike.
        let mut open = world(5);
        assert_eq!(page(&mut open).best, Some(at(9, 5)));

        // With one, its forecast still says what a landed strike would do, but the Rifleman leads.
        let mut w = world_with(5, war, defend);
        let p = page(&mut w);
        assert_eq!(p.best, Some(w.foe_unit));
        let last = p.targets.last().unwrap();
        assert_eq!(last.at, at(9, 5));
        assert_eq!(last.result, "Air Defence stops it");
        assert!(!last.kill);
        // Aimed by hand, it shows no damage to the city.
        let aim = json!({"m": "aim_air", "plane": w.bomber.0, "aim": "strike"});
        call(&mut w.session, aim);
        let snap = call(&mut w.session, json!({"m": "tap", "hex": at(9, 5)}));
        let aimed = snap.air_aim.unwrap().target.unwrap();
        assert_eq!((aimed.defender_hp, aimed.defender_hp_after), (0, 0));
        assert!(aimed.intercept.is_some());

        // Every strike stopped: Wait leads.
        let mut w = world_with(5, war, |state, target| {
            defend(state, target);
            state.units.retain(|_, u| u.owner != FOE);
        });
        let p = page(&mut w);
        assert_eq!((p.targets.len(), p.best), (1, None));
        assert_eq!(p.hold_label.as_deref(), Some("Wait"));
    }

    /// #2509: one Air Defence stops one strike a turn, the lowest aircraft id's, whichever was ordered first. Each
    /// Bomber's row says what its own strike will do beside the other's.
    #[test]
    fn a_second_strike_on_an_air_defence_city_is_forecast_to_land() {
        let war = legatum_core::diplomacy::RelationState::War;
        let mut second = None;
        let mut w = world_with(5, war, |state, target| {
            let city = state.cities.get_mut(&target).unwrap();
            city.buildings
                .insert(legatum_core::BuildingKind::AirDefence);
            let home = state.aircraft[0].city;
            second = Some(plane(state, UnitKind::Bomber, home));
        });
        let (first, second) = (w.bomber, second.unwrap());
        assert!(first < second);
        let city = at(9, 5);
        let row = |w: &mut World, plane: UnitId| {
            let open = json!({"m": "open_air", "plane": plane.0});
            let page = call(&mut w.session, open).air_page.expect("its page");
            let row = page.targets.into_iter().find(|t| t.at == city).unwrap();
            row.result
        };
        const STOPPED: &str = "Air Defence stops it";
        assert_eq!(row(&mut w, first), STOPPED);
        assert_eq!(row(&mut w, second), STOPPED, "alone, it meets it too");

        let strike = |plane: UnitId| json!({"m": "air_strike", "plane": plane.0, "target": city});
        let status = |w: &mut World, plane: UnitId| {
            let open = json!({"m": "open_air", "plane": plane.0});
            call(&mut w.session, open).air_page.unwrap().status
        };
        let aim = |w: &mut World, plane: UnitId| {
            call(
                &mut w.session,
                json!({"m": "aim_air", "plane": plane.0, "aim": "strike"}),
            );
            let snap = call(&mut w.session, json!({"m": "tap", "hex": city}));
            let target = snap.air_aim.unwrap().target.expect("the aimed strike");
            (target.intercept.is_some(), target.note)
        };
        const MEETS_OTHER: &str = "Air Defence stops your other strike";
        call(&mut w.session, strike(second));
        assert_eq!(row(&mut w, first), STOPPED, "the lower id still meets it");
        assert!(status(&mut w, second).ends_with(" · Air Defence stops the strike"));
        assert_eq!(aim(&mut w, first), (true, None));
        call(&mut w.session, strike(first));
        assert_eq!(row(&mut w, first), STOPPED);
        assert_ne!(row(&mut w, second), STOPPED, "the other one passes");
        // The order already given says so too, so it isn't taken back for nothing.
        assert!(status(&mut w, first).ends_with(" · Air Defence stops the strike"));
        assert!(status(&mut w, second).ends_with(MEETS_OTHER));
        call(
            &mut w.session,
            json!({"m": "cancel_air_order", "plane": second.0}),
        );
        assert_eq!(aim(&mut w, second), (false, Some(MEETS_OTHER.to_string())));
    }

    /// #2539: a teammate's older Bomber in reach may strike first, so nothing says for certain that ours is stopped.
    #[test]
    fn a_teammates_older_aircraft_makes_the_air_defence_a_maybe() {
        let mut ours = None;
        let mut w = world_with(
            5,
            legatum_core::diplomacy::RelationState::War,
            |state, target| {
                let city = state.cities.get_mut(&target).unwrap();
                city.buildings
                    .insert(legatum_core::BuildingKind::AirDefence);
                let home = state.aircraft[0].city;
                ours = Some(plane(state, UnitKind::Bomber, home));
            },
        );
        let (mate, ours, city) = (w.bomber, ours.unwrap(), at(9, 5));
        let view = &mut w.session.view;
        view.aircraft
            .iter_mut()
            .find(|a| a.id == mate)
            .unwrap()
            .owner = PlayerId(9);
        w.session.air.plane = Some(ours);
        w.session.air.aim = Some(Aim::Strike);
        w.session.air.target = Some(city);
        let target = w.session.air_aim().unwrap().target.unwrap();
        assert_eq!(target.result, "Air Defence may stop it");
        let intercept = target.intercept.unwrap();
        assert!(intercept.starts_with("An Air Defence may "));
        // Both outcomes: what the strike does if it gets through follows what the Air Defence does.
        let f = w.session.strike_forecast(ours, city).unwrap();
        assert!(
            intercept.ends_with(&format!(". If not: {}", strike_outcome(&f, true, "Walls"))),
            "{intercept}"
        );
    }

    /// Research opened over an aim hides the aim's forecast: a tap on the map only puts it away.
    #[test]
    fn a_tap_that_closes_research_gives_no_air_order() {
        let mut w = world(5);
        for (aim, target) in [("recon", at(10, 2)), ("strike", w.foe_unit)] {
            call(
                &mut w.session,
                json!({"m": "aim_air", "plane": w.bomber.0, "aim": aim}),
            );
            call(&mut w.session, json!({"m": "open_research"}));
            assert!(w.session.picker.is_some());
            let snap = call(&mut w.session, json!({"m": "tap", "hex": target}));
            assert!(w.session.picker.is_none(), "{aim}: the picker is away");
            assert!(air_orders(&w.session, w.bomber).is_empty(), "{aim}");
            let aimed = snap.air_aim.expect("the aim is still on");
            assert!(aimed.target.is_none(), "{aim}: the tap picked no target");
        }
    }

    /// War declared this turn makes a Peace target strikable in the same turn: the page and the aim say the strike
    /// waits for the War to start (the web's words, "starts", never "begins").
    #[test]
    fn a_surprise_war_target_strikes_when_the_war_starts() {
        let mut w = world_at(5, legatum_core::diplomacy::RelationState::Peace);
        let foe_team = w
            .session
            .view
            .players
            .iter()
            .find(|p| p.id == FOE)
            .unwrap()
            .team;
        w.session.plan.orders.push(Order::DeclareWar {
            against: foe_team,
            breach: false,
        });
        let snap = call(
            &mut w.session,
            json!({"m": "open_air", "plane": w.bomber.0}),
        );
        let page = snap.air_page.expect("the air wing page");
        let row = page
            .targets
            .iter()
            .find(|t| t.at == w.foe_unit)
            .expect("the surprise-war target is listed");
        assert_eq!(row.result, "When the War starts");
        call(
            &mut w.session,
            json!({"m": "aim_air", "plane": w.bomber.0, "aim": "strike"}),
        );
        let snap = call(&mut w.session, json!({"m": "tap", "hex": w.foe_unit}));
        let aimed = snap.air_aim.unwrap().target.expect("the aimed strike");
        assert_eq!(aimed.result, "Strikes when the War starts");
    }

    #[test]
    fn heal_stands_down_damaged_aircraft_until_full_and_can_be_cancelled() {
        let mut w = world_with(5, legatum_core::diplomacy::RelationState::War, |s, _| {
            for plane in &mut s.aircraft {
                plane.hp = 71;
            }
        });
        assert!(
            call(&mut w.session, json!({"m":"set_lens", "lens":"air"}))
                .lens
                .has_air_coverage
        );
        for id in [w.biplane, w.bomber] {
            let s = &mut w.session;
            let open = call(s, json!({"m": "open_air", "plane": id}))
                .air_page
                .unwrap();
            assert_eq!(open.heal_amount, Some(20));
            let snap = call(s, json!({"m": "air_heal", "plane": id}));
            assert!(!snap.lens.has_air_coverage);
            let page = snap.air_page.unwrap();
            assert!(page.ordered && page.healing);
            assert_eq!(page.heal_amount, None);
            assert!(page.status.contains("Healing 20 health"));
            assert_eq!(page.status.contains("no Air Superiority"), id == w.biplane);
            assert_eq!(air_orders(s, id), [Order::AirHeal { plane: id }]);
            let resumed = call(s, json!({"m": "cancel_air_order", "plane": id}))
                .air_page
                .unwrap();
            assert!(!resumed.ordered && !resumed.healing);
            assert!(air_orders(s, id).is_empty());
            if id == w.biplane {
                assert!(resumed.held);
                assert_eq!(resumed.hold_label.as_deref(), Some("Air Superiority"));
            }
            call(s, json!({"m": "air_heal", "plane": id}));
        }
        let s = &mut w.session;
        call(s, json!({"m":"end_turn"}));
        for id in [w.biplane, w.bomber] {
            let page = call(s, json!({"m": "open_air", "plane": id}))
                .air_page
                .unwrap();
            assert!(page.healing && page.status.contains("Healing 9 health"));
        }
        call(s, json!({"m":"end_turn"}));
        for id in [w.biplane, w.bomber] {
            let page = call(s, json!({"m": "open_air", "plane": id}))
                .air_page
                .unwrap();
            assert_eq!(page.hp, 100);
            assert!(page.heal_amount.is_none() && !page.healing);
            assert!(
                s.air_decisions()
                    .iter()
                    .any(|d| matches!(d, Decision::Air { id: p, .. } if *p == id))
            );
        }
    }

    #[test]
    fn rebase_recon_upgrade_and_hold() {
        let mut w = world(5);
        let snap = call(
            &mut w.session,
            json!({"m": "rebase", "plane": w.bomber.0, "to": w.second.0}),
        );
        let page = snap.air_page.expect("back on the page");
        assert!(page.status.starts_with("Moving to "), "{}", page.status);
        let second = w
            .session
            .view
            .cities
            .iter()
            .find(|c| c.id == w.second)
            .unwrap()
            .pos;
        assert!(
            w.session
                .marks()
                .pending
                .iter()
                .any(|l| l.from == at(3, 5) && l.to == second && !l.attack)
        );
        assert_eq!(
            air_orders(&w.session, w.bomber),
            vec![Order::Rebase {
                plane: w.bomber,
                to: w.second
            }]
        );
        // A second order replaces the first: one per aircraft.
        call(
            &mut w.session,
            json!({"m": "aim_air", "plane": w.bomber.0, "aim": "recon"}),
        );
        let snap = call(&mut w.session, json!({"m": "tap", "hex": at(20, 5)}));
        assert!(snap.notice.unwrap().starts_with("Out of reach"));
        call(&mut w.session, json!({"m": "tap", "hex": at(10, 2)}));
        assert_eq!(
            air_orders(&w.session, w.bomber),
            vec![Order::AirRecon {
                plane: w.bomber,
                target: at(10, 2)
            }]
        );
        // The Biplane upgrades to a Fighter or a Bomber, the player's choice.
        let snap = call(
            &mut w.session,
            json!({"m": "open_air", "plane": w.biplane.0}),
        );
        let upgrades = snap.air_page.unwrap().upgrades;
        let kinds: Vec<UnitKind> = upgrades.iter().map(|u| u.via).collect();
        assert_eq!(kinds, vec![UnitKind::Fighter, UnitKind::Bomber]);
        assert!(upgrades.iter().all(|u| u.blocker.is_none()), "{upgrades:?}");
        let snap = call(
            &mut w.session,
            json!({"m": "upgrade_aircraft", "plane": w.biplane.0, "to": "Bomber"}),
        );
        assert_eq!(snap.notice, None);
        assert_eq!(
            air_orders(&w.session, w.biplane),
            vec![Order::UpgradeAircraft {
                plane: w.biplane,
                to: Some(UnitKind::Bomber)
            }]
        );
        // The upgrade has no mark on the map: it is a row in This turn, with its cancel.
        let rows = w.session.queued_traces();
        let row = rows
            .iter()
            .find(|r| r.title.starts_with("Biplane in "))
            .expect("the upgrade's row in This turn");
        assert_eq!(row.line.as_deref(), Some("Upgrades to Bomber at turn end"));
        assert_eq!(
            row.cancel_label.as_deref(),
            Some("Cancel upgrading Biplane")
        );
        call(
            &mut w.session,
            json!({"m": "cancel_air_order", "plane": w.biplane.0}),
        );
        // Air Superiority persists until the Fighter takes damage.
        let snap = call(
            &mut w.session,
            json!({"m": "hold_air", "plane": w.biplane.0, "on": true}),
        );
        assert!(snap.air_page.unwrap().held);
        assert!(
            !snap
                .decisions
                .iter()
                .any(|d| matches!(d, Decision::Air { id, .. } if *id == w.biplane))
        );
        // The turn resolves with the recon; the Bomber is ready again next turn.
        let snap = call(&mut w.session, json!({"m": "end_turn"}));
        assert!(snap.air_page.is_none());
        assert!(w.session.air.held.contains(&w.biplane));
        let before = w.session.view.clone();
        w.session
            .view
            .aircraft
            .iter_mut()
            .find(|a| a.id == w.biplane)
            .unwrap()
            .hp -= 50;
        w.session.plan = w.session.next_air_plan(&before);
        assert!(!w.session.air.held.contains(&w.biplane));
        assert!(
            w.session
                .air_decisions()
                .iter()
                .any(|d| matches!(d, Decision::Air { id, .. } if *id == w.biplane))
        );
    }

    #[test]
    fn a_campaign_is_set_planned_at_end_turn_and_called_off() {
        let mut w = world(5);
        let first = w.soldiers[0];
        // A unit sent at the enemy city is offered a campaign against it.
        call(&mut w.session, json!({"m": "select_unit", "unit": first.0}));
        let snap = call(&mut w.session, json!({"m": "tap", "hex": at(9, 5)}));
        assert!(snap.preview.is_some(), "{:?}", snap.notice);
        let snap = call(
            &mut w.session,
            json!({"m": "confirm", "unit": first.0, "target": at(9, 5), "ranged": false}),
        );
        assert!(snap.notice.is_none(), "{:?}", snap.notice);
        call(&mut w.session, json!({"m": "select_unit", "unit": first.0}));
        let card = w.session.campaign_card().expect("the campaign choice");
        assert!(!card.member);
        assert_eq!(card.label, format!("Campaign against {}", card.city_name));
        // Join all three: they leave the units waiting for orders, and their own orders go.
        let ids: Vec<u32> = w.soldiers.iter().map(|u| u.0).collect();
        let snap = call(
            &mut w.session,
            json!({"m": "set_campaign", "units": ids, "city": w.target.0}),
        );
        assert!(snap.notice.is_none(), "{:?}", snap.notice);
        assert!(
            snap.units_needing_orders
                .iter()
                .all(|u| !w.soldiers.contains(u))
        );
        assert_eq!(snap.campaigns.len(), 1);
        assert_eq!(snap.campaigns[0].units, 3);
        let card = snap.campaign.expect("the member's card");
        assert!(card.member);
        assert_eq!(card.army, "3 Riflemen");
        assert!(
            card.army_line.starts_with("Army: 3 Riflemen. "),
            "{}",
            card.army_line
        );
        // The campaign's ring on the target city selects its first unit.
        assert_eq!(w.session.marks().campaigns, vec![at(9, 5)]);
        // A tap on the ring, with nothing in hand, selects one of its units (the map glides to it).
        call(&mut w.session, json!({"m": "deselect"}));
        let snap = call(&mut w.session, json!({"m": "tap", "hex": at(9, 5)}));
        let picked = snap.selected.as_ref().map(|s| match s {
            Selected::Unit { id, .. } => *id,
            _ => UnitId(u32::MAX),
        });
        assert!(
            picked.is_some_and(|u| w.soldiers.contains(&u)),
            "{picked:?}"
        );
        call(&mut w.session, json!({"m": "select_unit", "unit": first.0}));
        // End turn plans the members' orders from this seat's view.
        let orders = w.session.orders_with_campaigns();
        let planned = orders
            .iter()
            .filter(|o| unit_action(o).is_some_and(|u| w.soldiers.contains(&u)))
            .count();
        assert!(planned > 0, "{orders:?}");
        call(&mut w.session, json!({"m": "end_turn"}));
        let members = w
            .session
            .view
            .units
            .iter()
            .filter(|u| u.campaign == Some(w.target))
            .count();
        assert_eq!(members, 3);
        // A member given an order of the player's own leaves at End turn.
        let snap = call(&mut w.session, json!({"m": "select_unit", "unit": first.0}));
        assert!(snap.campaign.unwrap().member);
        call(
            &mut w.session,
            json!({"m": "skip", "unit": first.0, "on": true}),
        );
        assert!(
            w.session
                .orders_with_campaigns()
                .contains(&Order::SetCampaign {
                    unit: first,
                    city: None
                })
        );
        // Call off: every member leaves.
        let snap = call(
            &mut w.session,
            json!({"m": "set_campaign", "units": ids, "city": null}),
        );
        assert!(snap.campaigns.is_empty());
        call(&mut w.session, json!({"m": "end_turn"}));
        assert!(w.session.view.units.iter().all(|u| u.campaign.is_none()));
    }

    #[test]
    fn three_units_sent_at_one_city_are_offered_a_campaign_from_turn_100() {
        for (turn, offered) in [(5, false), (120, true)] {
            let mut w = world(turn);
            for u in w.soldiers.clone() {
                call(&mut w.session, json!({"m": "select_unit", "unit": u.0}));
                call(&mut w.session, json!({"m": "tap", "hex": at(9, 5)}));
                call(
                    &mut w.session,
                    json!({"m": "confirm", "unit": u.0, "target": at(9, 5), "ranged": false}),
                );
            }
            let snap = call(&mut w.session, json!({"m": "snapshot"}));
            assert_eq!(snap.campaign_offer.is_some(), offered, "turn {turn}");
            if !offered {
                continue;
            }
            let offer = snap.campaign_offer.unwrap();
            assert_eq!(offer.units.len(), 3);
            assert!(
                offer.title.starts_with("Start a campaign against "),
                "{}",
                offer.title
            );
            assert!(!offer.needs_melee);
            assert!(offer.gather.contains("within 3 tiles"), "{}", offer.gather);
            // Aiming an aircraft is the one bottom surface: the offer waits for it.
            let snap = call(
                &mut w.session,
                json!({"m": "aim_air", "plane": w.bomber.0, "aim": "strike"}),
            );
            assert!(snap.air_aim.is_some());
            assert!(snap.campaign_offer.is_none(), "the offer hides the aim");
            let snap = call(&mut w.session, json!({"m": "stop_aim"}));
            assert!(snap.campaign_offer.is_some());
            call(&mut w.session, json!({"m": "close_page"}));
            let snap = call(&mut w.session, json!({"m": "decline_campaign"}));
            assert!(snap.campaign_offer.is_none(), "Not now");
            // Launch from a fresh offer.
            let mut w = world(turn);
            for u in w.soldiers.clone() {
                call(&mut w.session, json!({"m": "select_unit", "unit": u.0}));
                call(&mut w.session, json!({"m": "tap", "hex": at(9, 5)}));
                call(
                    &mut w.session,
                    json!({"m": "confirm", "unit": u.0, "target": at(9, 5), "ranged": false}),
                );
            }
            let snap = call(&mut w.session, json!({"m": "launch_campaign"}));
            assert_eq!(snap.campaigns.len(), 1);
            assert!(snap.campaign_offer.is_none());
        }
    }

    #[test]
    fn a_gun_joining_a_campaign_that_can_take_the_city_is_not_warned() {
        let mut w = world(120);
        let ids: Vec<u32> = w.soldiers.iter().map(|u| u.0).collect();
        call(
            &mut w.session,
            json!({"m": "set_campaign", "units": ids, "city": w.target.0}),
        );
        // A Field Cannon (it can't enter a city) sent at the same city is offered to join.
        let gun = w
            .session
            .view
            .units
            .iter()
            .find(|u| u.kind == UnitKind::FieldCannon)
            .expect("the gun")
            .id;
        w.session.plan.orders.push(Order::MoveUnit {
            unit: gun,
            to: at(9, 5),
        });
        let offer = w.session.campaign_offer().expect("the join offer");
        assert!(offer.joining);
        assert_eq!(offer.units, vec![gun]);
        assert!(!offer.needs_melee, "the Riflemen already in it can enter");
        assert!(
            offer.defence.starts_with(&format!("{}: ", offer.city_name)),
            "{}",
            offer.defence
        );
    }

    #[test]
    fn a_breached_city_says_its_walls_are_broken() {
        let w = world(5);
        let view = &w.session.view;
        let mut c = view
            .cities
            .iter()
            .find(|c| c.id == w.target)
            .unwrap()
            .clone();
        // A breach destroys the Walls: no Walls, breached.
        c.walls = false;
        c.walls_breached = true;
        c.walls_hp = 0;
        c.walls_max_hp = 0;
        assert!(
            defence_line(view, &c).ends_with("health · Walls broken"),
            "{}",
            defence_line(view, &c)
        );
        // Standing Walls whose bar was never seen are not broken.
        c.walls = true;
        c.walls_breached = false;
        assert!(!defence_line(view, &c).contains("broken"));
        c.walls_max_hp = 100;
        c.walls_hp = 80;
        assert!(
            defence_line(view, &c).contains("health and Walls"),
            "{}",
            defence_line(view, &c)
        );
        // Never built.
        c.walls = false;
        assert!(defence_line(view, &c).ends_with(", health"));
    }

    #[test]
    fn air_page_unsupplied_reports_single_25_percent_penalty_for_raw_steel_and_combined_shortages()
    {
        use legatum_core::resources::{Resource, UNSUPPLIED_STRENGTH_PERCENT};

        let mut w = world(5);
        call(
            &mut w.session,
            json!({"m": "open_air", "plane": w.bomber.0}),
        );
        let expected_pct = format!("Strength reduced by {UNSUPPLIED_STRENGTH_PERCENT}%.");
        let check = |w: &mut World, raw: Option<Resource>, steel: bool, expected: Option<&str>| {
            let plane = w
                .session
                .view
                .aircraft
                .iter_mut()
                .find(|a| a.id == w.bomber)
                .unwrap();
            plane.unsupplied = raw;
            plane.unsupplied_steel = steel;
            let got = w.session.air_page().unwrap().unsupplied;
            assert_eq!(got.as_deref(), expected);
            if let Some(line) = got.as_deref() {
                assert!(!line.contains("half strength"), "stale copy: {line}");
                assert!(line.contains(&expected_pct), "missing 25% copy: {line}");
            }
        };

        check(&mut w, None, false, None);
        check(
            &mut w,
            Some(Resource::Oil),
            false,
            Some(&format!("Short of Oil. {expected_pct}")),
        );
        check(
            &mut w,
            Some(Resource::Silicon),
            false,
            Some(&format!("Short of Silicon. {expected_pct}")),
        );
        check(
            &mut w,
            None,
            true,
            Some(&format!("Short of Steel. {expected_pct}")),
        );
        check(
            &mut w,
            Some(Resource::Oil),
            true,
            Some(&format!("Short of Oil and Steel. {expected_pct}")),
        );
        check(
            &mut w,
            Some(Resource::Silicon),
            true,
            Some(&format!("Short of Silicon and Steel. {expected_pct}")),
        );
    }
}
