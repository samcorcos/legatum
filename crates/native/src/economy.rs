//! The economy and empire orders of the native screens (`plans/native-client.md` Phase 2b): buying a city's build
//! with Gold, city automation, the faction goal's one-time actions and a broadcast's free technologies, the
//! research goal and the Science conversion after the last technology, and Byzantium's Buy a city.
//!
//! A child module of `session` (declared there with `#[path]`), so it reads the session's state without widening
//! it. Its requests are their own enum (`EconomyRequest`), tried before the session's; its part of the snapshot is
//! `Snapshot::economy`. Every rule, price and refusal is the core's: the words around them come from
//! `legatum_client::goals` and `legatum_client::purchase`, and every order is validated before it is kept
//! (`edit_plan`).

use super::{ClientSession, Named, Page, Selection};
use crate::art::{Picture, tech_art};
use legatum_client::goals::{
    FreeTechs, GoalDialog, GoalPlate, GoalRow, clear_action, clear_retire, free_techs,
    goal_action_state, goal_dialog_order, goal_plate, goal_row, ordered_free_techs, set_action,
    toggle_pick,
};
use legatum_client::pickers::unit_name;
use legatum_client::purchase::{
    BuyOffer, CityBuyOffer, ConversionOption, GoalTech, buy_offer, city_automated, city_buy_offer,
    conversion_options, goal_techs, my_city_buy, research_goal, set_buy_city, set_buy_item,
    set_city_automation, set_research_goal, set_science_conversion,
};
use legatum_core::orders::Action;
use legatum_core::{
    Automation, CityId, Hex, Order, ProductionItem, ScienceConversion, TechId, UnitId,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// A page this module opens over the map.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EconomyPage {
    /// The faction goal's plate.
    Goal {
        dialog: GoalDialog,
        unit: Option<UnitId>,
    },
    /// The free technologies, with those picked so far.
    FreeTechs { chosen: Vec<TechId> },
    /// The research goal's list.
    ResearchGoal,
    /// Byzantium's offer for a rival city.
    CityBuy(CityId),
    /// The orders queued for the turn's end, each with its cancel (`retiring`: only the veterans retiring).
    Queued { retiring: bool },
}

/// The session's economy state: only the open page (the orders are the session's plan).
#[derive(Default)]
pub struct Economy {
    pub page: Option<EconomyPage>,
}

impl Economy {
    /// The open page without what is picked on it, for `Snapshot::place`.
    pub(crate) fn place(&self) -> Option<EconomyPage> {
        self.page.clone().map(|page| match page {
            EconomyPage::Goal { dialog, .. } => EconomyPage::Goal { dialog, unit: None },
            EconomyPage::FreeTechs { .. } => EconomyPage::FreeTechs { chosen: Vec::new() },
            page => page,
        })
    }
}

/// The economy's requests (`{"m": "buy_item", "city": 3, "item": {...}, "on": true}`).
#[derive(Debug, Deserialize)]
#[serde(tag = "m", rename_all = "snake_case")]
pub enum EconomyRequest {
    /// Buy `item` in `city` at the end of this turn, or cancel it when it is the one bought.
    BuyItem {
        city: CityId,
        item: ProductionItem,
        on: bool,
    },
    /// The city chooses its own builds (or stops).
    Automate {
        city: CityId,
        on: bool,
    },
    /// Open the faction goal's plate: `dialog` (the goal row's when left out), `unit` for a veteran to retire.
    OpenGoal {
        #[serde(default)]
        dialog: Option<GoalDialog>,
        #[serde(default)]
        unit: Option<UnitId>,
    },
    /// Order what the open plate offers.
    ConfirmGoal,
    /// Cancel this turn's goal action (`unit`: a veteran's retirement).
    CancelGoal {
        #[serde(default)]
        unit: Option<UnitId>,
    },
    OpenFreeTechs,
    /// Pick a free technology, or unpick it.
    PickFreeTech {
        tech: TechId,
    },
    /// Order the free technologies picked.
    ConfirmFreeTechs,
    /// Drop the free technologies ordered this turn.
    CancelFreeTechs,
    /// Open the list of orders queued for the turn's end (`retiring`: only the veterans retiring).
    OpenQueued {
        #[serde(default)]
        retiring: bool,
    },
    /// What half the Science becomes once every technology is known.
    ScienceConversion {
        to: ScienceConversion,
    },
    OpenResearchGoal,
    /// Head the research for `tech` (None clears the goal).
    ResearchGoal {
        #[serde(default)]
        tech: Option<TechId>,
    },
    /// Byzantium: open a rival city's offer.
    OpenCityBuy {
        city: CityId,
    },
    /// Byzantium: buy `city` at the end of this turn (`on`), or cancel it.
    BuyCity {
        city: CityId,
        on: bool,
    },
    /// Put this module's open page away.
    CloseEconomy,
}

/// A technology's painting and what it is for ("Unlocks Granary").
#[derive(Debug, Serialize)]
pub struct TechArt {
    pub picture: Picture,
    pub line: Option<String>,
}

/// The economy's part of the snapshot.
#[derive(Debug, Default, Serialize)]
pub struct EconomySnapshot {
    /// The faction goal's row (the foot's goal button), when the faction has an action.
    pub goal: Option<GoalRow>,
    /// The open goal plate.
    pub goal_plate: Option<GoalPlate>,
    /// The open free-technology page.
    pub free_techs: Option<FreeTechs>,
    /// The research goal after this turn's edit, and its painting.
    pub research_goal: Option<Named<TechId>>,
    pub research_goal_art: Option<Picture>,
    /// The Science conversion's choices, once every technology is known.
    pub conversion: Option<Vec<ConversionOption>>,
    /// The research goal's list, while it is open.
    pub goal_techs: Option<Vec<GoalTech>>,
    /// The painting and headline of each technology those two pages list, by its id.
    pub tech_art: BTreeMap<String, TechArt>,
    /// The open city page's purchase and automation.
    pub city: Option<CityEconomy>,
    /// Byzantium's open offer for a rival city.
    pub city_buy: Option<CityBuyOffer>,
    /// The cities bought this turn.
    pub city_buying: Vec<CityBuying>,
    /// The free technologies ordered this turn, by name.
    pub free_techs_ordered: Option<Vec<String>>,
    /// The rows over the turn button: a one-time action to take and the orders queued for the turn's end, at
    /// most two (more fold into one row that opens their list).
    pub strip: Vec<StripRow>,
    /// The open list of queued orders.
    pub queued: Option<QueuedPage>,
    /// A standing switch of the faction goal (pause the Royal Tomb, reopen the country), offered from the game
    /// menu: its label.
    pub goal_menu: Option<String>,
}

/// A city bought this turn.
#[derive(Debug, Serialize)]
pub struct CityBuying {
    pub city: CityId,
    pub name: String,
    pub price: i32,
}

/// One row over the turn button, or of the queued list: what to take, or what happens at the turn's end.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StripRow {
    pub title: String,
    /// A second, muted line (the goal's progress, or what a unit's order does and when).
    pub line: Option<String>,
    /// What it scores, when it is an action to take.
    pub vp: Option<u32>,
    /// A queued order (its mark is the ordered seal).
    pub queued: bool,
    /// The request a tap on the row sends (opens its page), if any.
    pub open: Option<Value>,
    /// The request its × sends, and what VoiceOver calls it.
    pub cancel: Option<Value>,
    pub cancel_label: Option<String>,
    /// The orders it stands for (a folded row counts each), for the fold's count.
    #[serde(skip)]
    pub orders: usize,
}

/// The list of queued orders.
#[derive(Debug, Serialize)]
pub struct QueuedPage {
    pub title: String,
    pub rows: Vec<StripRow>,
}

/// "Kindling the New Fire" → "kindling the New Fire", for "Cancel kindling the New Fire".
fn lower_first(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map_or(String::new(), |c| c.to_lowercase().chain(chars).collect())
}

/// "Writing", "Writing and Pottery", "Writing, Pottery and Sailing".
fn and_list(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

fn queued_row(title: String, open: Option<Value>, cancel: Value, cancel_label: String) -> StripRow {
    StripRow {
        title,
        line: None,
        vp: None,
        queued: true,
        open,
        cancel: Some(cancel),
        cancel_label: Some(cancel_label),
        orders: 1,
    }
}

/// What the city page offers around its build.
#[derive(Debug, Serialize)]
pub struct CityEconomy {
    pub city: CityId,
    /// Buying the current build with Gold; None when it builds nothing or its people have no Gold.
    pub buy: Option<BuyOffer>,
    /// The city picks its own builds.
    pub automated: bool,
}

impl ClientSession {
    /// Answer an economy request; false when `request` is not one (the session's own requests handle it).
    pub(super) fn economy_call(&mut self, request: &str) -> Result<bool, String> {
        let Ok(request) = serde_json::from_str::<EconomyRequest>(request) else {
            return Ok(false);
        };
        self.notice = None;
        self.economy_request(request)?;
        Ok(true)
    }

    fn economy_request(&mut self, request: EconomyRequest) -> Result<(), String> {
        if self.view.finished {
            self.notice = Some("The game is over.".into());
            return Ok(());
        }
        match request {
            EconomyRequest::BuyItem { city, item, on } => {
                if self.own_city(city) {
                    self.edit_plan(|plan, _| set_buy_item(&mut plan.orders, city, item, on))?;
                } else {
                    self.notice = Some("That city is not yours.".into());
                }
            }
            EconomyRequest::Automate { city, on } => {
                if self.own_city(city) {
                    self.edit_plan(|plan, _| set_city_automation(&mut plan.orders, city, on))?;
                } else {
                    self.notice = Some("That city is not yours.".into());
                }
            }
            EconomyRequest::OpenGoal { dialog, unit } => {
                let row = goal_row(&self.view, &self.plan.orders);
                let (dialog, unit) = match (dialog, &row) {
                    (Some(d), _) => (Some(d), unit),
                    (None, Some(GoalRow::Action { dialog, .. })) => (Some(*dialog), None),
                    (None, Some(GoalRow::Retire { unit: u, .. })) => {
                        (Some(GoalDialog::RetireVeteran), unit.or(*u))
                    }
                    _ => (None, None),
                };
                match dialog
                    .filter(|d| legatum_client::goals::goal_dialog_available(&self.view, *d, unit))
                {
                    Some(dialog) => self.open_economy(EconomyPage::Goal { dialog, unit }),
                    None => {
                        self.notice = Some("There is nothing to order for your goal now.".into())
                    }
                }
            }
            EconomyRequest::ConfirmGoal => {
                let Some(EconomyPage::Goal { dialog, unit }) = self.economy.page.clone() else {
                    return Ok(());
                };
                let Some(action) = goal_dialog_order(dialog, unit) else {
                    return Ok(());
                };
                let retiring = match action {
                    Action::RetireVeteran { unit } => Some(unit),
                    _ => None,
                };
                self.edit_plan(|plan, _| {
                    // A retiring veteran gives up any other order this turn.
                    if let Some(u) = retiring {
                        plan.clear_unit_order(u);
                    }
                    set_action(&mut plan.orders, action);
                })?;
                // Ordered: the page closes and the goal row's queued line is the trace (notice is for refusals).
                if self.notice.is_none() {
                    self.economy.page = None;
                }
            }
            EconomyRequest::CancelGoal { unit } => match unit {
                Some(u) => clear_retire(&mut self.plan.orders, u),
                None => {
                    if let Some((kind, _, _)) = goal_action_state(&self.view, &self.plan.orders) {
                        let tag = serde_json::to_value(kind)
                            .ok()
                            .and_then(|v| v.as_str().map(str::to_string))
                            .unwrap_or_default();
                        clear_action(&mut self.plan.orders, &tag);
                    }
                }
            },
            EconomyRequest::OpenFreeTechs => {
                if self.view.actions.free_techs.is_some() {
                    let chosen = ordered_free_techs(&self.plan.orders).unwrap_or_default();
                    self.open_economy(EconomyPage::FreeTechs { chosen });
                } else {
                    self.notice = Some("You have no free technologies to choose.".into());
                }
            }
            EconomyRequest::PickFreeTech { tech } => {
                if let Some(EconomyPage::FreeTechs { chosen }) = &mut self.economy.page {
                    *chosen = toggle_pick(&self.view, chosen, tech);
                }
            }
            EconomyRequest::ConfirmFreeTechs => {
                let Some(EconomyPage::FreeTechs { chosen }) = self.economy.page.clone() else {
                    return Ok(());
                };
                if chosen.is_empty() {
                    self.notice = Some("Choose a technology first.".into());
                    return Ok(());
                }
                self.edit_plan(|plan, _| {
                    set_action(&mut plan.orders, Action::ChooseFreeTechs { techs: chosen })
                })?;
                if self.notice.is_none() {
                    self.economy.page = None;
                }
            }
            EconomyRequest::CancelFreeTechs => {
                clear_action(&mut self.plan.orders, "ChooseFreeTechs")
            }
            EconomyRequest::OpenQueued { retiring } => {
                if self.queued_rows(retiring).is_empty() {
                    self.notice = Some("Nothing is ordered for the turn's end.".into());
                } else {
                    self.open_economy(EconomyPage::Queued { retiring });
                }
            }
            EconomyRequest::ScienceConversion { to } => {
                self.edit_plan(|plan, _| set_science_conversion(&mut plan.orders, to))?;
            }
            EconomyRequest::OpenResearchGoal => {
                self.open_economy(EconomyPage::ResearchGoal);
            }
            EconomyRequest::ResearchGoal { tech } => {
                self.edit_plan(|plan, view| set_research_goal(&mut plan.orders, view, tech))?;
                if self.notice.is_none()
                    && matches!(self.economy.page, Some(EconomyPage::ResearchGoal))
                {
                    self.economy.page = None;
                }
            }
            EconomyRequest::OpenCityBuy { city } => {
                if my_city_buy(&self.view, city).is_some() {
                    self.open_economy(EconomyPage::CityBuy(city));
                } else {
                    self.notice = Some("You can't buy that city.".into());
                }
            }
            EconomyRequest::BuyCity { city, on } => {
                if my_city_buy(&self.view, city).is_some() {
                    self.edit_plan(|plan, _| set_buy_city(&mut plan.orders, city, on))?;
                } else {
                    self.notice = Some("You can't buy that city.".into());
                }
            }
            EconomyRequest::CloseEconomy => self.economy.page = None,
        }
        // The queued list closes once its last order is cancelled.
        self.close_empty_queue();
        Ok(())
    }

    /// Open one of this module's pages: it takes the place of a city page or the turn report and any picker.
    fn open_economy(&mut self, page: EconomyPage) {
        let keeps_research = matches!(page, EconomyPage::ResearchGoal);
        if !keeps_research {
            self.picker = None;
        }
        self.tap = None;
        if matches!(
            page,
            EconomyPage::Goal { .. } | EconomyPage::FreeTechs { .. } | EconomyPage::Queued { .. }
        ) && matches!(self.selected, Some(Selection::City(_)))
        {
            self.select(None);
        }
        if matches!(self.page, Some(Page::Report)) {
            self.page = None;
        }
        self.economy.page = Some(page);
    }

    /// The rival city on `hex` Byzantium may buy, if any: a tap on it opens its offer.
    pub(super) fn buyable_city_at(&self, hex: Hex) -> Option<CityId> {
        self.view
            .cities
            .iter()
            .find(|c| c.pos == hex && c.owner != self.view.me)
            .map(|c| c.id)
            .filter(|c| my_city_buy(&self.view, *c).is_some())
    }

    /// The orders End turn submits: this turn's plan with the builds automated cities choose (TS
    /// `addCityAutomatedOrders`, through the same chooser as the web, `city_automation_orders`).
    pub(super) fn orders_with_automation(&self) -> Vec<Order> {
        let orders = &self.plan.orders;
        let any = self
            .view
            .cities
            .iter()
            .any(|c| c.owner == self.view.me && city_automated(&self.view, orders, c.id));
        if !any {
            return orders.clone();
        }
        let planned = serde_json::to_string(&self.view)
            .ok()
            .zip(serde_json::to_string(orders).ok())
            .and_then(|(view, orders)| {
                legatum_wasm::city_automation_orders_json(&view, &orders).ok()
            })
            .and_then(|answer| serde_json::from_str::<serde_json::Value>(&answer).ok())
            .and_then(|v| serde_json::from_value::<Vec<Order>>(v["orders"].clone()).ok())
            .unwrap_or_default();
        if planned.is_empty() {
            return orders.clone();
        }
        let picked: Vec<CityId> = planned
            .iter()
            .filter_map(|o| match o {
                Order::SetCityAutomation { city, .. } => Some(*city),
                _ => None,
            })
            .collect();
        orders
            .iter()
            .filter(
                |o| !matches!(o, Order::SetCityAutomation { city, .. } if picked.contains(city)),
            )
            .cloned()
            .chain(planned)
            .collect()
    }

    /// The cities bought this turn.
    fn city_buying(&self) -> Vec<CityBuying> {
        let view = &self.view;
        self.plan
            .orders
            .iter()
            .filter_map(|o| match o {
                Order::BuyCity { city } => {
                    let c = view.cities.iter().find(|c| c.id == *city)?;
                    Some(CityBuying {
                        city: *city,
                        name: c.name.clone(),
                        price: my_city_buy(view, *city).map_or(0, |b| b.price),
                    })
                }
                _ => None,
            })
            .collect()
    }

    fn free_techs_ordered(&self) -> Option<Vec<String>> {
        ordered_free_techs(&self.plan.orders).map(|techs| {
            techs
                .iter()
                .map(|t| legatum_core::data::tech_name(*t).to_string())
                .collect()
        })
    }

    /// The orders queued for the turn's end, each its own row with its cancel; `retiring`: only the veterans.
    /// Several retiring veterans fold into one row unless `expand`.
    fn queued_traces(&self, retiring_only: bool, expand: bool) -> Vec<StripRow> {
        let mut rows = Vec::new();
        let goal = goal_row(&self.view, &self.plan.orders);
        if !retiring_only
            && let Some(GoalRow::Action {
                ordered: true,
                doing,
                ..
            }) = &goal
        {
            rows.push(queued_row(
                format!("{doing} at turn end"),
                None,
                json!({ "m": "cancel_goal" }),
                format!("Cancel {}", lower_first(doing)),
            ));
        }
        if let Some(GoalRow::Retire { retiring, .. }) = &goal {
            if retiring.len() > 1 && !expand {
                rows.push(StripRow {
                    title: format!("Retiring {} veterans at turn end", retiring.len()),
                    line: None,
                    vp: None,
                    queued: true,
                    open: Some(json!({ "m": "open_queued", "retiring": true })),
                    cancel: None,
                    cancel_label: None,
                    orders: retiring.len(),
                });
            } else {
                for r in retiring {
                    let place = r
                        .city
                        .as_ref()
                        .map_or(String::new(), |c| format!(" in {c}"));
                    rows.push(queued_row(
                        format!("Retiring {}{place} at turn end", r.name),
                        None,
                        json!({ "m": "cancel_goal", "unit": r.unit }),
                        format!("Cancel retiring {}", r.name),
                    ));
                }
            }
        }
        if retiring_only {
            return rows;
        }
        if let Some(names) = self.free_techs_ordered() {
            let names = and_list(&names);
            rows.push(queued_row(
                format!("Taking {names} at turn end"),
                Some(json!({ "m": "open_free_techs" })),
                json!({ "m": "cancel_free_techs" }),
                format!("Cancel taking {names}"),
            ));
        }
        let faction = Some(self.view.faction_of(self.view.me));
        let city_name = |id: CityId| {
            self.view
                .cities
                .iter()
                .find(|c| c.id == id)
                .map_or_else(|| "your city".to_string(), |c| c.name.clone())
        };
        let mut gifted = std::collections::HashSet::new();
        for o in &self.plan.orders {
            match o {
                Order::BuyItem { city, item } => {
                    let name = legatum_client::pickers::item_name(item, faction);
                    rows.push(queued_row(
                        format!("Buying {name} in {} at turn end", city_name(*city)),
                        Some(json!({ "m": "open_city", "city": city })),
                        json!({ "m": "buy_item", "city": city, "item": item, "on": false }),
                        format!("Cancel buying {name}"),
                    ));
                }
                Order::BuyTile { city, tile } => {
                    let place = city_name(*city);
                    rows.push(queued_row(
                        format!("Buying a tile in {place} at turn end"),
                        Some(json!({ "m": "open_city", "city": city })),
                        json!({ "m": "buy_tile", "city": city, "tile": tile, "on": false }),
                        format!("Cancel buying a tile in {place}"),
                    ));
                }
                // An Age card paid from its plate (`moments::pay_trace`): what it does until the turn ends.
                Order::Action {
                    action: Action::PayAgeCard { era, .. },
                } => {
                    let (title, line) = crate::moments::pay_trace(&self.view, *era);
                    let mut row = queued_row(
                        title,
                        None,
                        json!({ "m": "cancel_age_payment" }),
                        "Cancel the payment".into(),
                    );
                    row.line = line;
                    rows.push(row);
                }
                // A gift of Gold, to a teammate or a rival (`team.rs`): its own row, so it can be taken back here.
                // Gifts to one empire fold into one row, whose × takes them all back.
                Order::GiveGold { to, .. } => {
                    if !gifted.insert(*to) {
                        continue;
                    }
                    let mate = self
                        .view
                        .players
                        .iter()
                        .any(|p| p.id == *to && p.team == self.view.team);
                    let open = if mate {
                        json!({ "m": "open_teammate", "player": to })
                    } else {
                        let team = self
                            .view
                            .players
                            .iter()
                            .find(|p| p.id == *to)
                            .map(|p| p.team);
                        json!({ "m": "open_empire", "team": team })
                    };
                    let title = super::team::gift_title(&self.view, &self.plan.orders, *to);
                    let mut row = queued_row(
                        title.clone(),
                        Some(open),
                        json!({ "m": "cancel_gift_to", "to": to }),
                        format!(
                            "Cancel the gift to {}",
                            legatum_client::report::with_the(
                                &legatum_client::founding::empire_of_player(&self.view, *to)
                            )
                        ),
                    );
                    row.line = Some(super::team::gift_cost(&self.view, &self.plan.orders, *to));
                    rows.push(row);
                }
                // An aircraft's upgrade spends Gold and has no mark on the map (strikes, recon and rebases do).
                Order::UpgradeAircraft { plane, to } => {
                    let view = &self.view;
                    let Some(a) = view
                        .aircraft
                        .iter()
                        .find(|a| a.id == *plane && a.owner == view.me)
                    else {
                        continue;
                    };
                    let name = legatum_core::data::unit_name(a.kind);
                    let others: Vec<Order> = self
                        .plan
                        .orders
                        .iter()
                        .filter(
                            |o| !matches!(o, Order::UpgradeAircraft { plane: p, .. } if p == plane),
                        )
                        .cloned()
                        .collect();
                    let into = legatum_client::air::air_upgrades(view, a, &others)
                        .into_iter()
                        .find(|u| to.is_none_or(|t| u.via == t))
                        .map(|u| u.name);
                    let mut row = queued_row(
                        format!("{name} in {}", city_name(a.city)),
                        Some(json!({ "m": "open_air", "plane": plane })),
                        json!({ "m": "cancel_air_order", "plane": plane }),
                        format!("Cancel upgrading {name}"),
                    );
                    row.line = Some(into.map_or_else(
                        || "Upgrades at turn end".to_string(),
                        |n| format!("Upgrades to {n} at turn end"),
                    ));
                    rows.push(row);
                }
                _ => {}
            }
        }
        rows.extend(self.plan.orders.iter().filter_map(|o| self.unit_trace(o)));
        rows.extend(
            self.plan
                .orders
                .iter()
                .filter_map(|o| self.veteran_trace(o)),
        );
        for b in self.city_buying() {
            rows.push(queued_row(
                format!("Buying {} for {} Gold at turn end", b.name, b.price),
                Some(json!({ "m": "open_city_buy", "city": b.city })),
                json!({ "m": "buy_city", "city": b.city, "on": false }),
                format!("Cancel buying {}", b.name),
            ));
        }
        rows
    }

    /// The trace of a unit's order that the map does not draw (moves and shots have marks there): the unit is the
    /// title and the order its line, which can wrap at 320 pt.
    fn unit_trace(&self, order: &Order) -> Option<StripRow> {
        let id = legatum_client::plan::unit_action(order)?;
        let unit = self.own_unit(id)?;
        let kind = |k| unit_name(&self.view, unit.owner, k);
        let name = unit
            .name
            .clone()
            .unwrap_or_else(|| kind(unit.kind).to_string());
        let (line, cancel) = match order {
            Order::UpgradeUnit { .. } => (
                match unit.upgrade_to {
                    Some(to) => format!("Upgrades to {} at turn end", kind(to)),
                    None => "Upgrades at turn end".into(),
                },
                format!("upgrading {name}"),
            ),
            Order::UpgradeSiege { .. } => (
                "Gets Siege at turn end".into(),
                format!("adding Siege to {name}"),
            ),
            Order::DisbandUnit { .. } => {
                ("Disbands at turn end".into(), format!("disbanding {name}"))
            }
            Order::Pillage { .. } => (
                "Pillages at turn end".into(),
                format!("pillaging with {name}"),
            ),
            Order::SleepUnit {
                until_healed: true, ..
            } => ("Rests until healed".into(), format!("healing {name}")),
            Order::SetAutomation {
                automation: Some(Automation::Explore),
                ..
            } => (
                "Explores on its own".into(),
                format!("exploring with {name}"),
            ),
            Order::SetAutomation {
                automation: None, ..
            } => (
                "Stops exploring at turn end".into(),
                format!("\"stop exploring\" for {name}"),
            ),
            Order::SetAutoFire { enabled: true, .. } => (
                "Fires from its city each turn".into(),
                format!("auto-fire for {name}"),
            ),
            Order::SetAutoFire { enabled: false, .. } => (
                "Stops auto-fire at turn end".into(),
                format!("\"stop auto-fire\" for {name}"),
            ),
            _ => return None,
        };
        Some(StripRow {
            line: Some(line),
            ..queued_row(
                name,
                Some(json!({ "m": "select_unit", "unit": id })),
                json!({ "m": "cancel_order", "unit": id }),
                format!("Cancel {cancel}"),
            )
        })
    }

    /// The trace of a free order to a unit or an aircraft of yours, which neither the map nor its order shows: a
    /// promotion, a new name, and an aircraft's disband (a unit's is `unit_trace`'s).
    fn veteran_trace(&self, order: &Order) -> Option<StripRow> {
        let view = &self.view;
        let id = match order {
            Order::PromoteUnit { unit, .. } | Order::RenameUnit { unit, .. } => *unit,
            Order::DisbandUnit { unit } if view.aircraft.iter().any(|a| a.id == *unit) => *unit,
            _ => return None,
        };
        // Its name before this turn's (the row says the new one), and what a tap on the row opens.
        let (name, open) = match self.own_unit(id) {
            Some(u) => (
                u.name
                    .clone()
                    .unwrap_or_else(|| unit_name(view, u.owner, u.kind).to_string()),
                json!({ "m": "select_unit", "unit": id }),
            ),
            None => {
                let a = view
                    .aircraft
                    .iter()
                    .find(|a| a.id == id && a.owner == view.me)?;
                let kind = unit_name(view, a.owner, a.kind);
                let base = view.cities.iter().find(|c| c.id == a.city)?;
                (
                    a.name
                        .clone()
                        .unwrap_or_else(|| format!("{kind} in {}", base.name)),
                    json!({ "m": "open_air", "plane": id }),
                )
            }
        };
        let (line, cancel, label) = match order {
            Order::PromoteUnit { perk, .. } => (
                format!(
                    "Takes {} at turn end",
                    legatum_core::rules::promotion::perk_name(*perk)
                ),
                json!({ "m": "cancel_promotion", "unit": id }),
                format!("Cancel promoting {name}"),
            ),
            Order::RenameUnit { name: new, .. } => (
                format!("Named “{new}” at turn end"),
                json!({ "m": "cancel_rename", "unit": id }),
                format!("Cancel renaming {name}"),
            ),
            _ => (
                "Disbands at turn end".into(),
                json!({ "m": "cancel_air_order", "plane": id }),
                format!("Cancel disbanding {name}"),
            ),
        };
        Some(StripRow {
            line: Some(line),
            ..queued_row(name, Some(open), cancel, label)
        })
    }

    /// The queued list closes with its last row.
    pub(super) fn close_empty_queue(&mut self) {
        if let Some(EconomyPage::Queued { retiring }) = self.economy.page
            && self.queued_rows(retiring).is_empty()
        {
            self.economy.page = None;
        }
    }

    /// The queued list's rows (every veteran on its own line).
    fn queued_rows(&self, retiring_only: bool) -> Vec<StripRow> {
        self.queued_traces(retiring_only, true)
    }

    /// The rows over the turn button: the faction goal's one-time action when it can be taken now, then the
    /// queued orders; at most two, the rest folding into one row that opens their list.
    fn strip(&self) -> Vec<StripRow> {
        let view = &self.view;
        let mut rows = Vec::new();
        match goal_row(view, &self.plan.orders) {
            Some(GoalRow::Action {
                label,
                vp,
                scores: true,
                toggle: false,
                ordered: false,
                why: None,
                progress,
                ..
            }) => rows.push(StripRow {
                title: label,
                line: progress,
                vp: Some(vp),
                queued: false,
                open: Some(json!({ "m": "open_goal" })),
                cancel: None,
                cancel_label: None,
                orders: 0,
            }),
            Some(GoalRow::Retire {
                unit: Some(unit),
                again,
                retired,
                target,
                vp,
                ..
            }) => rows.push(StripRow {
                title: if again {
                    "Retire another veteran".into()
                } else {
                    "Retire a veteran".into()
                },
                line: Some(format!("{retired} of {target} veterans retired")),
                vp: Some(vp),
                queued: false,
                open: Some(json!({ "m": "open_goal", "unit": unit })),
                cancel: None,
                cancel_label: None,
                orders: 0,
            }),
            _ => {}
        }
        rows.extend(self.queued_traces(false, false));
        if rows.len() > 2 {
            let more: usize = rows.split_off(1).iter().map(|r| r.orders).sum();
            rows.push(StripRow {
                title: format!("{more} more orders at turn end"),
                line: None,
                vp: None,
                queued: true,
                open: Some(json!({ "m": "open_queued" })),
                cancel: None,
                cancel_label: None,
                orders: more,
            });
        }
        rows
    }

    /// The faction goal's standing switch, offered from the game menu when it can be ordered now.
    fn goal_menu(&self) -> Option<String> {
        match goal_row(&self.view, &self.plan.orders) {
            Some(GoalRow::Action {
                label,
                ordered: false,
                why: None,
                scores,
                toggle,
                ..
            }) if toggle || !scores => Some(label),
            _ => None,
        }
    }

    /// The economy's part of the snapshot.
    pub(super) fn economy_snapshot(&self) -> EconomySnapshot {
        let view = &self.view;
        let orders = &self.plan.orders;
        let page = self.economy.page.as_ref();
        let city = match self.page {
            Some(Page::City(id)) => Some(id),
            _ => None,
        };
        let no_gold = view.faction_of(view.me) == legatum_core::Faction::Inca;
        EconomySnapshot {
            goal: goal_row(view, orders),
            goal_plate: match page {
                Some(EconomyPage::Goal { dialog, unit }) => {
                    goal_plate(view, *dialog, *unit, orders)
                }
                _ => None,
            },
            free_techs: match page {
                Some(EconomyPage::FreeTechs { chosen }) => free_techs(view, chosen, orders),
                _ => None,
            },
            research_goal: research_goal(view, orders).map(|t| Named {
                item: t,
                name: legatum_core::data::tech_name(t).into(),
            }),
            research_goal_art: research_goal(view, orders).map(|t| tech_art(view, t).0),
            conversion: conversion_options(view, orders),
            goal_techs: matches!(page, Some(EconomyPage::ResearchGoal))
                .then(|| goal_techs(view, orders)),
            tech_art: match page {
                Some(EconomyPage::ResearchGoal | EconomyPage::FreeTechs { .. }) => view
                    .research
                    .catalog
                    .iter()
                    .map(|t| {
                        let (picture, line) = tech_art(view, t.tech);
                        (format!("{:?}", t.tech), TechArt { picture, line })
                    })
                    .collect(),
                _ => BTreeMap::new(),
            },
            city: city.map(|id| {
                let head = self.plan.production_queue(view, id).first().copied();
                CityEconomy {
                    city: id,
                    buy: head
                        .filter(|item| !no_gold && !matches!(item, ProductionItem::Project { .. }))
                        .and_then(|item| buy_offer(view, orders, id, item)),
                    automated: city_automated(view, orders, id),
                }
            }),
            city_buy: match page {
                Some(EconomyPage::CityBuy(c)) => city_buy_offer(view, orders, *c),
                _ => None,
            },
            city_buying: self.city_buying(),
            free_techs_ordered: self.free_techs_ordered(),
            strip: self.strip(),
            queued: match page {
                Some(EconomyPage::Queued { retiring }) => {
                    let rows = self.queued_rows(*retiring);
                    (!rows.is_empty()).then(|| QueuedPage {
                        title: if *retiring {
                            "Retiring veterans".into()
                        } else {
                            "At turn end".into()
                        },
                        rows,
                    })
                }
                _ => None,
            },
            goal_menu: self.goal_menu(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{ClientSession, Snapshot, solo_setup};
    use legatum_client::goals::GoalRow;
    use legatum_core::orders::Action;
    use legatum_core::{BuildingKind, Faction, GameState, Order, PlayerId, TechId};
    use serde_json::{Value, json};

    fn session(faction: Faction) -> ClientSession {
        let setup = solo_setup(7, faction);
        let mut s = ClientSession::new(&serde_json::to_string(&setup).unwrap()).unwrap();
        s.call(r#"{"m":"plan_ahead","on":false}"#).unwrap();
        s
    }

    /// The same game with its state edited (the test's setup: Gold, population, a veteran...).
    fn edited(s: &mut ClientSession, edit: impl FnOnce(&mut GameState)) -> ClientSession {
        let mut save: Value = serde_json::from_str(&s.game_save().unwrap()).unwrap();
        let fields = save.as_object_mut().unwrap();
        fields.remove("archive");
        fields.remove("ai_opponent_memory");
        let mut state = legatum_wasm::json::state_from_value(save, true).unwrap();
        edit(&mut state);
        let text = legatum_wasm::json::state_to_value(&state).to_string();
        let mut s = ClientSession::load(&text).unwrap();
        s.call(r#"{"m":"plan_ahead","on":false}"#).unwrap();
        s
    }

    fn call(s: &mut ClientSession, request: Value) -> Snapshot {
        s.call(&request.to_string()).unwrap()
    }

    fn me() -> PlayerId {
        PlayerId(0)
    }

    fn actions(snap: &Snapshot) -> Vec<&Action> {
        snap.orders
            .iter()
            .filter_map(|o| match o {
                Order::Action { action } => Some(action),
                _ => None,
            })
            .collect()
    }

    /// The goal row's plate opens, orders its action, and the row says it is ordered; Cancel takes it back.
    fn order_goal(s: &mut ClientSession, unit: Option<u32>) -> Snapshot {
        let snap = call(s, json!({ "m": "open_goal", "unit": unit }));
        let plate = snap
            .economy
            .goal_plate
            .as_ref()
            .expect("the goal plate opens");
        assert_eq!(plate.blocker, None, "{plate:?}");
        assert!(!plate.gains.is_empty() || !plate.notes.is_empty());
        let snap = call(s, json!({ "m": "confirm_goal" }));
        assert!(snap.economy.goal_plate.is_none(), "the plate closes");
        assert_eq!(snap.notice, None, "a success is not a refusal");
        assert_eq!(actions(&snap).len(), 1, "{:?}", snap.orders);
        snap
    }

    #[test]
    fn a_finished_game_takes_no_order() {
        let mut s = session(Faction::Rome);
        let research = json!({ "m": "research", "tech": "Masonry" });
        let ordered = call(&mut s, research.clone()).orders.len();
        assert!(ordered > 0, "a game that goes on takes it");
        let mut s = edited(&mut s, |st| st.finished = true);
        let snap = call(&mut s, research);
        assert_eq!(snap.notice.as_deref(), Some("The game is over."));
        assert!(snap.orders.is_empty(), "{:?}", snap.orders);
    }

    #[test]
    fn the_aztecs_kindle_the_new_fire_only_with_population_to_spare() {
        let mut s = session(Faction::Aztecs);
        let snap = call(&mut s, json!({ "m": "snapshot" }));
        let Some(GoalRow::Action { why, label, .. }) = &snap.economy.goal else {
            panic!("the Aztecs have the New Fire: {:?}", snap.economy.goal);
        };
        assert_eq!(label, "Kindle the New Fire");
        assert!(
            why.as_deref()
                .is_some_and(|w| w.contains("population to spare"))
        );
        // Refused while it can't be ordered: the plate says why and nothing is ordered.
        let snap = call(&mut s, json!({ "m": "open_goal" }));
        assert!(snap.economy.goal_plate.unwrap().blocker.is_some());
        let snap = call(&mut s, json!({ "m": "confirm_goal" }));
        assert!(snap.notice.is_some() && actions(&snap).is_empty());

        let mut s = edited(&mut s, |st| {
            let capital = st.cities.values_mut().find(|c| c.owner == me()).unwrap();
            capital.population = 40;
        });
        let snap = order_goal(&mut s, None);
        assert_eq!(actions(&snap), [&Action::Swarm]);
        let Some(GoalRow::Action {
            ordered: true,
            doing,
            ..
        }) = &snap.economy.goal
        else {
            panic!("{:?}", snap.economy.goal);
        };
        assert_eq!(doing, "Kindling the New Fire");
        // Cancel, then order again and end the turn: the goal is done and the row goes.
        let snap = call(&mut s, json!({ "m": "cancel_goal" }));
        assert!(actions(&snap).is_empty());
        order_goal(&mut s, None);
        let snap = call(&mut s, json!({ "m": "end_turn" }));
        assert!(snap.economy.goal.is_none(), "{:?}", snap.economy.goal);
    }

    #[test]
    fn egypt_builds_the_royal_tomb_then_can_pause_it() {
        let mut s = session(Faction::Egypt);
        let snap = order_goal(&mut s, None);
        assert_eq!(actions(&snap), [&Action::Tomb { build: true }]);
        let snap = call(&mut s, json!({ "m": "end_turn" }));
        let Some(GoalRow::Action { label, .. }) = &snap.economy.goal else {
            panic!("{:?}", snap.economy.goal);
        };
        assert_eq!(label, "Pause the Royal Tomb");
        let snap = order_goal(&mut s, None);
        assert_eq!(actions(&snap), [&Action::Tomb { build: false }]);
    }

    #[test]
    fn athens_shares_the_learning_once() {
        let mut s = session(Faction::Athens);
        let snap = call(&mut s, json!({ "m": "open_goal" }));
        let plate = snap.economy.goal_plate.unwrap();
        assert_eq!(plate.heading, "Share the Learning?");
        assert_eq!(
            plate.rows.len(),
            5,
            "every rival receives: {:?}",
            plate.rows
        );
        call(&mut s, json!({ "m": "close_economy" }));
        let snap = order_goal(&mut s, None);
        assert_eq!(actions(&snap), [&Action::Broadcast]);
        let snap = call(&mut s, json!({ "m": "end_turn" }));
        assert!(snap.economy.goal.is_none());
    }

    #[test]
    fn sparta_retires_a_veteran_in_an_agoge_city() {
        let mut s = session(Faction::Sparta);
        let snap = call(&mut s, json!({ "m": "snapshot" }));
        let Some(GoalRow::Retire {
            unit: None, why, ..
        }) = &snap.economy.goal
        else {
            panic!("{:?}", snap.economy.goal);
        };
        assert!(why.is_some());
        let mut s = edited(&mut s, |st| {
            let capital = st.cities.values_mut().find(|c| c.owner == me()).unwrap();
            capital.buildings.insert(BuildingKind::Agoge);
            let at = capital.pos;
            let soldier = st
                .units
                .values_mut()
                .find(|u| {
                    u.owner == me()
                        && legatum_core::data::unit_stats(u.kind).military
                        && u.kind != legatum_core::UnitKind::Scout
                })
                .unwrap();
            soldier.pos = at;
            soldier.xp = 10_000;
        });
        let snap = call(&mut s, json!({ "m": "snapshot" }));
        let Some(GoalRow::Retire {
            unit: Some(unit),
            retired: 0,
            ..
        }) = snap.economy.goal
        else {
            panic!("{:?}", snap.economy.goal);
        };
        let snap = order_goal(&mut s, Some(unit.0));
        assert_eq!(actions(&snap), [&Action::RetireVeteran { unit }]);
        // The retiring veteran is a line on the goal row with its own cancel.
        let Some(GoalRow::Retire { retiring, .. }) = &snap.economy.goal else {
            panic!("{:?}", snap.economy.goal);
        };
        assert_eq!(retiring.iter().map(|r| r.unit).collect::<Vec<_>>(), [unit]);
        assert!(!retiring[0].name.is_empty());
        let snap = call(&mut s, json!({ "m": "cancel_goal", "unit": unit.0 }));
        assert!(actions(&snap).is_empty());
        order_goal(&mut s, Some(unit.0));
        let snap = call(&mut s, json!({ "m": "end_turn" }));
        assert!(
            matches!(snap.economy.goal, Some(GoalRow::Retire { retired: 1, .. })),
            "{:?}",
            snap.economy.goal
        );
    }

    /// An Age card paid from its plate is a row in the one queued strip: it counts in the fold, and its × takes
    /// the payment back.
    #[test]
    fn a_queued_age_card_payment_is_a_strip_row() {
        let mut s = session(Faction::Rome);
        let pay = Order::Action {
            action: Action::PayAgeCard {
                era: 1,
                units: Vec::new(),
            },
        };
        s.plan.orders.push(pay.clone());
        let snap = call(&mut s, json!({ "m": "snapshot" }));
        let row = &snap.economy.strip[0];
        assert_eq!(snap.economy.strip.len(), 1, "{:?}", snap.economy.strip);
        assert!(
            row.queued && row.title.starts_with("Paying ") && row.title.ends_with(" at turn end"),
            "{row:?}"
        );
        assert_eq!(row.cancel, Some(json!({ "m": "cancel_age_payment" })));
        assert_eq!(row.cancel_label.as_deref(), Some("Cancel the payment"));
        // With two more queued orders the strip folds, the payment counted among them.
        let city = s.view.cities.iter().find(|c| c.owner == me()).unwrap();
        let (id, at) = (city.id, city.pos);
        for tile in at.neighbors().into_iter().take(2) {
            s.plan.orders.push(Order::BuyTile { city: id, tile });
        }
        let snap = call(&mut s, json!({ "m": "snapshot" }));
        let titles: Vec<&str> = snap
            .economy
            .strip
            .iter()
            .map(|r| r.title.as_str())
            .collect();
        assert_eq!(titles.len(), 2, "{titles:?}");
        assert_eq!(titles[1], "2 more orders at turn end");
        // Its × takes it back.
        let snap = call(&mut s, row.cancel.clone().unwrap());
        assert!(!snap.orders.contains(&pay));
        assert!(
            snap.economy
                .strip
                .iter()
                .all(|r| !r.title.starts_with("Paying ")),
            "{:?}",
            snap.economy.strip
        );
    }

    /// The strip over the turn button holds at most two rows: more fold into one that opens their list, and
    /// several retiring veterans fold into one row that opens theirs, each with its own cancel.
    #[test]
    fn the_strip_folds_past_two_rows() {
        let mut s = session(Faction::Sparta);
        let mut s = edited(&mut s, |st| {
            let capital = st.cities.values_mut().find(|c| c.owner == me()).unwrap();
            capital.buildings.insert(BuildingKind::Agoge);
            let at = capital.pos;
            let soldier = st
                .units
                .values()
                .find(|u| {
                    u.owner == me()
                        && legatum_core::data::unit_stats(u.kind).military
                        && u.kind != legatum_core::UnitKind::Scout
                })
                .unwrap()
                .clone();
            for _ in 0..3 {
                let id = st.alloc_unit_id();
                let mut veteran = soldier.clone();
                veteran.id = id;
                veteran.pos = at;
                veteran.xp = 10_000;
                st.units.insert(id, veteran);
            }
            st.players[0].free_techs_pending = 1;
            st.players[0].free_techs_from = Some(PlayerId(1));
        });
        let snap = call(&mut s, json!({ "m": "snapshot" }));
        let Some(GoalRow::Retire {
            unit: Some(first), ..
        }) = snap.economy.goal
        else {
            panic!("{:?}", snap.economy.goal);
        };
        order_goal(&mut s, Some(first.0));
        let snap = call(&mut s, json!({ "m": "open_free_techs" }));
        let tech = snap.economy.free_techs.unwrap().rows[0].tech;
        call(&mut s, json!({ "m": "pick_free_tech", "tech": tech }));
        let snap = call(&mut s, json!({ "m": "confirm_free_techs" }));
        // Another veteran to retire, one retiring, the free technology: three rows fold to two.
        let titles: Vec<&str> = snap
            .economy
            .strip
            .iter()
            .map(|r| r.title.as_str())
            .collect();
        assert_eq!(
            titles,
            ["Retire another veteran", "2 more orders at turn end"],
            "{:?}",
            snap.economy.strip
        );
        let snap = call(&mut s, snap.economy.strip[1].open.clone().unwrap());
        let queued = snap.economy.queued.expect("the queued list");
        assert_eq!(queued.rows.len(), 2);
        assert!(
            queued.rows[0].title.starts_with("Retiring ") && queued.rows[0].title.contains(" in ")
        );
        call(&mut s, json!({ "m": "close_economy" }));

        // Two veterans retiring: they fold into one row of two orders, and their own list has a × each.
        let snap = call(&mut s, json!({ "m": "snapshot" }));
        let Some(GoalRow::Retire {
            unit: Some(second), ..
        }) = snap.economy.goal
        else {
            panic!("{:?}", snap.economy.goal);
        };
        let snap = order_goal_kept(&mut s, second.0);
        let titles: Vec<&str> = snap
            .economy
            .strip
            .iter()
            .map(|r| r.title.as_str())
            .collect();
        // The fold counts orders, not rows: the two veterans and the free technology.
        assert_eq!(
            titles,
            ["Retire another veteran", "3 more orders at turn end"],
            "{titles:?}"
        );
        let snap = call(&mut s, snap.economy.strip[1].open.clone().unwrap());
        assert_eq!(snap.economy.queued.expect("the queued list").rows.len(), 3);
        call(&mut s, json!({ "m": "close_economy" }));
        let snap = call(&mut s, json!({ "m": "open_queued", "retiring": true }));
        let list = snap.economy.queued.expect("the veterans' list");
        assert_eq!(list.title, "Retiring veterans");
        assert_eq!(list.rows.len(), 2);
        // Cancelling both from the list closes it.
        let snap = call(&mut s, list.rows[0].cancel.clone().unwrap());
        let row = snap.economy.queued.expect("one left").rows[0].clone();
        let snap = call(&mut s, row.cancel.unwrap());
        assert!(snap.economy.queued.is_none());
        assert_eq!(actions(&snap).len(), 1, "only the free technology is left");
    }

    /// A build or a tile bought with Gold keeps a trace on the map once the city page closes: a tap opens the
    /// city, its × cancels the purchase.
    #[test]
    fn a_gold_purchase_leaves_a_trace_on_the_map() {
        let mut s = session(Faction::Switzerland);
        let mut s = edited(&mut s, |st| st.players[0].gold = 5_000);
        let (city, item) = build_a_unit(&mut s);
        let city_name = s
            .view
            .cities
            .iter()
            .find(|c| c.id == city)
            .unwrap()
            .name
            .clone();
        let name = legatum_client::pickers::item_name(&item, Some(Faction::Switzerland));
        call(
            &mut s,
            json!({ "m": "buy_item", "city": city, "item": item, "on": true }),
        );
        let snap = call(&mut s, json!({ "m": "close_page" }));
        assert!(snap.city_page.is_none());
        let trace = snap
            .economy
            .strip
            .iter()
            .find(|r| r.title.starts_with("Buying "))
            .expect("the purchase's trace")
            .clone();
        assert_eq!(
            trace.title,
            format!("Buying {name} in {city_name} at turn end")
        );
        assert_eq!(trace.cancel_label, Some(format!("Cancel buying {name}")));
        let snap = call(&mut s, trace.open.clone().unwrap());
        assert!(snap.city_page.is_some(), "a tap opens the city");
        call(&mut s, json!({ "m": "close_page" }));
        let snap = call(&mut s, trace.cancel.clone().unwrap());
        assert!(
            !snap
                .orders
                .iter()
                .any(|o| matches!(o, Order::BuyItem { .. }))
        );
        assert!(
            snap.economy
                .strip
                .iter()
                .all(|r| !r.title.starts_with("Buying "))
        );

        // A tile bought: the same.
        let tile = s
            .view
            .cities
            .iter()
            .find(|c| c.id == city)
            .and_then(|c| c.detail.as_ref())
            .and_then(|d| d.buyable_tiles.first())
            .expect("a tile to buy")
            .tile;
        let snap = call(
            &mut s,
            json!({ "m": "buy_tile", "city": city, "tile": tile, "on": true }),
        );
        assert_eq!(snap.notice, None);
        let trace = snap
            .economy
            .strip
            .iter()
            .find(|r| r.title.starts_with("Buying "))
            .expect("the tile's trace")
            .clone();
        assert_eq!(
            trace.title,
            format!("Buying a tile in {city_name} at turn end")
        );
        let snap = call(&mut s, trace.cancel.clone().unwrap());
        assert!(
            !snap
                .orders
                .iter()
                .any(|o| matches!(o, Order::BuyTile { .. }))
        );
    }

    /// Order the open retire plate's veteran when other goal orders are already queued.
    fn order_goal_kept(s: &mut ClientSession, unit: u32) -> Snapshot {
        call(s, json!({ "m": "open_goal", "unit": unit }));
        let snap = call(s, json!({ "m": "confirm_goal" }));
        assert_eq!(snap.notice, None);
        snap
    }

    #[test]
    fn the_celts_raise_the_warbands_then_wait() {
        let mut s = session(Faction::Celts);
        let snap = order_goal(&mut s, None);
        assert_eq!(actions(&snap), [&Action::CallTheWild]);
        let snap = call(&mut s, json!({ "m": "end_turn" }));
        let Some(GoalRow::Action { why, .. }) = &snap.economy.goal else {
            panic!("{:?}", snap.economy.goal);
        };
        assert!(
            why.as_deref()
                .is_some_and(|w| w.contains("raise the warbands again")
                    || w.contains("already has a wild camp")),
            "{why:?}"
        );
    }

    #[test]
    fn russia_enacts_scorched_earth_with_enough_improvements() {
        let mut s = session(Faction::Russia);
        let snap = call(&mut s, json!({ "m": "open_goal" }));
        assert!(snap.economy.goal_plate.unwrap().blocker.is_some());
        let mut s = edited(&mut s, |st| {
            let mut n = 0;
            for t in st.map.tiles.iter_mut() {
                if n < legatum_core::goals::RUSSIA_SCORCHED_EARTH_MIN_IMPROVEMENTS
                    && t.city.is_none()
                    && t.owner.is_none_or(|o| o == me())
                {
                    t.owner = Some(me());
                    t.improved = true;
                    n += 1;
                }
            }
        });
        let snap = order_goal(&mut s, None);
        assert_eq!(actions(&snap), [&Action::ScorchedEarth]);
        let snap = call(&mut s, json!({ "m": "end_turn" }));
        assert!(snap.economy.goal.is_none());
    }

    #[test]
    fn a_sakoku_empire_closes_the_country_then_can_reopen_it() {
        let mut s = session(Faction::India);
        let mut s = edited(&mut s, |st| {
            st.players[0].goal_rule = Some(legatum_core::goals::GoalRule::Sakoku);
        });
        let snap = order_goal(&mut s, None);
        assert_eq!(actions(&snap), [&Action::Sakoku { close: true }]);
        let snap = call(&mut s, json!({ "m": "end_turn" }));
        let Some(GoalRow::Action { label, .. }) = &snap.economy.goal else {
            panic!("{:?}", snap.economy.goal);
        };
        assert_eq!(label, "Reopen the country");
    }

    #[test]
    fn free_technologies_are_a_decision_until_chosen() {
        let mut s = session(Faction::Switzerland);
        let mut s = edited(&mut s, |st| {
            st.players[0].free_techs_pending = 2;
            st.players[0].free_techs_from = Some(PlayerId(1));
        });
        let snap = call(&mut s, json!({ "m": "snapshot" }));
        assert!(
            snap.decisions
                .iter()
                .any(|d| matches!(d, legatum_client::Decision::FreeTechs { .. }))
        );
        // Next opens the choice, wherever the decision sits in the list.
        let snap = call(&mut s, json!({ "m": "open_free_techs" }));
        let free = snap.economy.free_techs.expect("the free-technology page");
        assert_eq!(free.target, 2);
        let open: Vec<TechId> = free
            .rows
            .iter()
            .filter(|r| r.state == "open")
            .map(|r| r.tech)
            .take(3)
            .collect();
        assert!(open.len() >= 2);
        // Only two fit: the third pick is not taken.
        for tech in &open {
            call(&mut s, json!({ "m": "pick_free_tech", "tech": tech }));
        }
        let snap = call(&mut s, json!({ "m": "confirm_free_techs" }));
        assert!(snap.economy.free_techs.is_none());
        assert_eq!(
            actions(&snap),
            [&Action::ChooseFreeTechs {
                techs: open[..2].to_vec()
            }]
        );
        // The order leaves a trace over the turn button: its names, a tap reopens the choice pre-filled, its ×
        // cancels it.
        let names: Vec<String> = open[..2]
            .iter()
            .map(|t| legatum_core::data::tech_name(*t).to_string())
            .collect();
        assert_eq!(snap.economy.free_techs_ordered.as_deref(), Some(&names[..]));
        let trace = snap
            .economy
            .strip
            .iter()
            .find(|r| r.title.starts_with("Taking "))
            .expect("the free technologies' trace")
            .clone();
        assert_eq!(
            trace.title,
            format!("Taking {} and {} at turn end", names[0], names[1])
        );
        let snap = call(&mut s, trace.open.clone().unwrap());
        assert_eq!(snap.economy.free_techs.unwrap().chosen, open[..2].to_vec());
        call(&mut s, json!({ "m": "close_economy" }));
        let snap = call(&mut s, trace.cancel.clone().unwrap());
        assert!(actions(&snap).is_empty());
        assert!(snap.economy.free_techs_ordered.is_none());
        assert!(
            snap.decisions
                .iter()
                .any(|d| matches!(d, legatum_client::Decision::FreeTechs { .. })),
            "cancelled, the choice is a decision again"
        );
        call(&mut s, json!({ "m": "open_free_techs" }));
        for tech in &open[..2] {
            call(&mut s, json!({ "m": "pick_free_tech", "tech": tech }));
        }
        let snap = call(&mut s, json!({ "m": "confirm_free_techs" }));
        assert_eq!(actions(&snap).len(), 1);
        assert!(
            !snap
                .decisions
                .iter()
                .any(|d| matches!(d, legatum_client::Decision::FreeTechs { .. }))
        );
        call(&mut s, json!({ "m": "end_turn" }));
        let view = s.view.clone();
        assert!(open[..2].iter().all(|t| view.research.known.contains(t)));
    }

    /// A city's build, chosen in the picker: the first unit it can build now.
    fn build_a_unit(s: &mut ClientSession) -> (legatum_core::CityId, legatum_core::ProductionItem) {
        let snap = call(s, json!({ "m": "snapshot" }));
        let city = snap.cities[0].id;
        let snap = call(s, json!({ "m": "open_production", "city": city }));
        let Some(super::super::production_page::ProductionPage { rows, .. }) = snap.production_page
        else {
            panic!("the production picker");
        };
        let row = rows
            .iter()
            .find(|r| {
                r.blocked.is_none() && matches!(r.item, legatum_core::ProductionItem::Unit { .. })
            })
            .expect("a unit to build");
        let item = row.item;
        call(s, json!({ "m": "build", "city": city, "item": item }));
        call(s, json!({ "m": "open_city", "city": city }));
        (city, item)
    }

    #[test]
    fn buying_the_build_with_gold_is_refused_when_short_and_finishes_it_when_paid() {
        let mut s = session(Faction::Switzerland);
        let mut s = edited(&mut s, |st| st.players[0].gold = 0);
        let (city, item) = build_a_unit(&mut s);
        let snap = call(&mut s, json!({ "m": "snapshot" }));
        let buy = snap
            .economy
            .city
            .unwrap()
            .buy
            .expect("a Buy beside the build");
        assert!(buy.price.is_some_and(|p| p > 0));
        assert!(
            buy.reason
                .as_deref()
                .is_some_and(|r| r.starts_with("Costs ")),
            "{buy:?}"
        );
        let snap = call(
            &mut s,
            json!({ "m": "buy_item", "city": city, "item": item, "on": true }),
        );
        assert!(snap.notice.is_some(), "the core refuses it");
        assert!(
            !snap
                .orders
                .iter()
                .any(|o| matches!(o, Order::BuyItem { .. }))
        );

        let mut s = edited(&mut s, |st| st.players[0].gold = 5_000);
        let (city, item) = build_a_unit(&mut s);
        let snap = call(&mut s, json!({ "m": "snapshot" }));
        let buy = snap.economy.city.unwrap().buy.unwrap();
        assert_eq!(buy.reason, None);
        let price = buy.price.unwrap();
        let snap = call(
            &mut s,
            json!({ "m": "buy_item", "city": city, "item": item, "on": true }),
        );
        assert_eq!(snap.notice, None);
        assert!(snap.economy.city.unwrap().buy.unwrap().queued);
        assert!(snap.orders.contains(&Order::BuyItem { city, item }));
        let before = snap.gold;
        let snap = call(&mut s, json!({ "m": "end_turn" }));
        let events = snap.last_turn.unwrap()["events"].to_string();
        assert!(events.contains("ItemBought"), "{events}");
        assert!(snap.gold <= before - price + snap.gold_per_turn.max(0) + 100);
    }

    #[test]
    fn an_automated_city_chooses_its_own_build_at_end_turn() {
        let mut s = session(Faction::Switzerland);
        let snap = call(&mut s, json!({ "m": "snapshot" }));
        let city = snap.cities[0].id;
        assert!(
            snap.cities[0].producing.is_none(),
            "the capital starts idle"
        );
        assert!(
            snap.decisions
                .iter()
                .any(|d| matches!(d, legatum_client::Decision::City { .. }))
        );
        call(&mut s, json!({ "m": "open_city", "city": city }));
        let snap = call(&mut s, json!({ "m": "automate", "city": city, "on": true }));
        assert!(snap.economy.city.unwrap().automated);
        assert!(
            !snap
                .decisions
                .iter()
                .any(|d| matches!(d, legatum_client::Decision::City { .. })),
            "an automated city is no decision"
        );
        let snap = call(&mut s, json!({ "m": "end_turn" }));
        assert!(snap.cities[0].producing.is_some(), "it chose a build");
        let snap = call(&mut s, json!({ "m": "open_city", "city": city }));
        assert!(snap.economy.city.unwrap().automated, "and stays automated");
    }

    #[test]
    fn half_the_science_converts_once_every_technology_is_known() {
        let mut s = session(Faction::Switzerland);
        let snap = call(&mut s, json!({ "m": "snapshot" }));
        assert!(snap.economy.conversion.is_none());
        let mut s = edited(&mut s, |st| {
            st.players[0].techs = TechId::ALL.iter().copied().collect();
            st.players[0].researching = None;
            st.players[0].research_queue.clear();
        });
        let snap = call(&mut s, json!({ "m": "snapshot" }));
        let options = snap.economy.conversion.expect("the conversion's choices");
        assert_eq!(options.len(), 3);
        assert!(options[0].chosen, "Gold until changed");
        let snap = call(&mut s, json!({ "m": "science_conversion", "to": "Food" }));
        assert_eq!(snap.notice, None);
        assert!(snap.economy.conversion.unwrap()[1].chosen);
        call(&mut s, json!({ "m": "end_turn" }));
        assert_eq!(
            s.view.research.science_conversion,
            legatum_core::ScienceConversion::Food
        );
    }

    #[test]
    fn the_research_goal_heads_for_a_later_technology_and_persists() {
        let mut s = session(Faction::Switzerland);
        let snap = call(&mut s, json!({ "m": "open_research" }));
        assert!(snap.economy.research_goal.is_none());
        let snap = call(&mut s, json!({ "m": "open_research_goal" }));
        let techs = snap.economy.goal_techs.expect("the goal's list");
        let goal = techs.last().expect("a later technology").tech;
        let snap = call(&mut s, json!({ "m": "research_goal", "tech": goal }));
        assert_eq!(snap.notice, None);
        assert!(
            snap.economy.goal_techs.is_none(),
            "choosing closes the list"
        );
        assert!(snap.research_page.is_some(), "back on the Research page");
        assert_eq!(snap.economy.research_goal.as_ref().unwrap().item, goal);
        let snap = call(&mut s, json!({ "m": "end_turn" }));
        assert_eq!(snap.economy.research_goal.unwrap().item, goal);
        // Clearing it.
        let snap = call(&mut s, json!({ "m": "research_goal", "tech": null }));
        assert!(snap.economy.research_goal.is_none());
    }

    #[test]
    fn byzantium_buys_a_rival_city_that_touches_its_land() {
        let mut s = session(Faction::Byzantium);
        let mut s = edited(&mut s, |st| {
            st.players[0].gold = 20_000;
            let mine = st.cities.values().find(|c| c.owner == me()).unwrap().pos;
            let rival = st
                .cities
                .values()
                .find(|c| c.owner == PlayerId(1))
                .unwrap()
                .clone();
            // A rival town three tiles off, on land, with one of its neighbours ours.
            let at = mine
                .ring(3)
                .into_iter()
                .find(|h| {
                    st.map.get(*h).is_some_and(|t| {
                        t.terrain.is_land() && t.terrain.move_cost().is_some() && t.city.is_none()
                    }) && !st.units.values().any(|u| u.pos == *h)
                })
                .expect("a land tile");
            let id = legatum_core::CityId(st.next_city_id);
            st.next_city_id += 1;
            let mut town = rival;
            town.id = id;
            town.pos = at;
            town.name = "Testopolis".into();
            town.is_capital = false;
            town.original_capital = false;
            town.buildings.clear();
            town.population = 1;
            st.cities.insert(id, town);
            let tile = st.map.get_mut(at).unwrap();
            tile.city = Some(id);
            tile.owner = Some(PlayerId(1));
            let near = at
                .neighbors()
                .into_iter()
                .find(|n| n.distance(mine) == 2)
                .unwrap();
            st.map.get_mut(near).unwrap().owner = Some(me());
            let teams = (st.players[0].team, st.players[1].team);
            if let Some(d) = st.diplomacy.as_mut() {
                d.meet(teams.0, teams.1);
            }
        });
        let view = s.view.clone();
        let town = view
            .cities
            .iter()
            .find(|c| c.name == "Testopolis")
            .expect("in sight");
        let buy = legatum_client::purchase::my_city_buy(&view, town.id).expect("Byzantium's price");
        assert_eq!(buy.blocker, None, "{buy:?}");
        // A tap on the town opens its offer.
        let snap = call(&mut s, json!({ "m": "tap", "hex": town.pos }));
        let offer = snap.economy.city_buy.expect("the offer page");
        assert_eq!((offer.price, offer.reason.clone()), (buy.price, None));
        // A quick second tap buys it still.
        let buy_it = json!({ "m": "buy_city", "city": town.id, "on": true });
        call(&mut s, buy_it.clone());
        let snap = call(&mut s, buy_it.clone());
        assert_eq!(snap.notice, None);
        assert!(snap.economy.city_buy.unwrap().queued);
        // Off the page, the purchase stays on the map: a row over the turn button with its ×.
        let snap = call(&mut s, json!({ "m": "close_economy" }));
        assert_eq!(snap.economy.city_buying.len(), 1);
        let trace = snap
            .economy
            .strip
            .last()
            .expect("the purchase's trace")
            .clone();
        assert_eq!(
            trace.title,
            format!("Buying Testopolis for {} Gold at turn end", buy.price)
        );
        assert_eq!(
            trace.cancel_label.as_deref(),
            Some("Cancel buying Testopolis")
        );
        call(&mut s, trace.cancel.clone().unwrap());
        let snap = call(&mut s, trace.cancel.clone().unwrap());
        assert!(snap.economy.city_buying.is_empty() && snap.orders.is_empty());
        call(&mut s, buy_it);
        let snap = call(&mut s, json!({ "m": "end_turn" }));
        assert!(
            snap.cities.iter().any(|c| c.name == "Testopolis"),
            "the town is ours"
        );
    }

    #[test]
    fn byzantium_is_told_why_it_cannot_buy_and_others_cannot_at_all() {
        let mut s = session(Faction::Switzerland);
        let snap = call(&mut s, json!({ "m": "open_city_buy", "city": 1 }));
        assert!(snap.notice.is_some() && snap.economy.city_buy.is_none());
        let snap = call(&mut s, json!({ "m": "buy_city", "city": 1, "on": true }));
        assert!(snap.notice.is_some() && snap.orders.is_empty());
    }
}
