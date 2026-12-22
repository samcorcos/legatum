//! The unit page: what the unit tray's More opens (`docs/design/phone-native/02-spec.md` §7, the web's
//! `app/src/mobile/pages/UnitPage.tsx`): the unit's figures with what makes them up, its level and promotions, its
//! upgrade with the price of each step, its rules text, and the orders that did not fit the tray. `{"m": "unit_order",
//! "do": "page"}` opens it. An order given from it puts it away and does what the tray's button does: Upgrade, Siege,
//! Pillage and Disband show pressed in the tray; Heal, Explore and Auto-fire select the next unit waiting. Each keeps its
//! row over the turn button (`economy.rs::unit_trace`), drawn once no unit is selected. The words are `legatum_client::unit_facts`; the orders and their
//! refusals are the tray's own (`unit_orders_of`).
//!
//! A child of `unit_orders`, so it reads the session's state without widening it.

use super::*;
use legatum_client::city::YieldPart;
use legatum_client::unit_facts::{
    UnitFacts, unit_facts, upgrade_after, upgrade_gain, upgrade_steps,
};

/// A veteran promotion the unit holds, or takes this turn.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct HeldPerk {
    pub name: &'static str,
    pub summary: &'static str,
    /// Chosen this turn: it is the unit's when the turn ends.
    pub chosen_now: bool,
}

/// The unit's next form.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UpgradeLine {
    /// "Pikeman", as its people call it.
    pub name: String,
    /// "+10 Strength".
    pub gain: String,
    /// "80 Gold"; None when it is free or can't be priced yet.
    pub price: Option<String>,
    /// The supply it uses while it exists ("Uses 1 Iron").
    pub uses: Option<String>,
    /// The price of each form on the way ("Spearman → Phalangite", 80).
    pub steps: Vec<YieldPart>,
    /// Upgrading is this turn's order.
    pub queued: bool,
    /// What it keeps, and when it acts again.
    pub after: String,
    /// Why it can't upgrade now, in the core's words.
    pub why: Option<String>,
    /// The newer form its supply holds back ("Musketman needs Niter, and you have none to spare.").
    pub held_back: Option<String>,
}

/// Your city the unit stands in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UnitPageCity {
    pub id: CityId,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UnitPage {
    /// Its earned name, else its kind.
    pub name: String,
    /// Its kind (under an earned name), class and era.
    pub kicker: String,
    #[serde(flatten)]
    pub facts: UnitFacts,
    pub perks: Vec<HeldPerk>,
    /// The promotions it can take now.
    pub choices: Vec<PerkChoice>,
    /// None for a unit at the end of its line, or one the city's fire destroys before it could upgrade.
    pub upgrade: Option<UpgradeLine>,
    pub city: Option<UnitPageCity>,
    /// The order the dock's filled button gives ("show_promotion", which brings back the tray's chooser, or
    /// "upgrade"); None: Back to the map.
    pub call: Option<UnitAction>,
    /// The orders that did not fit the tray, the call and a blocked upgrade (said above) left out.
    pub orders: Vec<UnitAction>,
}

impl ClientSession {
    /// The open unit page.
    pub(super) fn unit_page(&self) -> Option<UnitPage> {
        let Some(Page::Unit(id)) = self.page else {
            return None;
        };
        let unit = self.own_unit(id)?;
        let view = &self.view;
        let UnitOrders {
            actions,
            more,
            promotion,
            ..
        } = self.unit_orders_of(unit);
        let kind_name = unit_name(view, unit.owner, unit.kind);
        let facts = unit_facts(view, unit);
        let chosen = pending_promotion(&self.plan.orders, id);
        let perks = unit
            .promotions
            .iter()
            .map(|p| (*p, false))
            .chain(chosen.map(|p| (p, true)))
            .map(|(perk, chosen_now)| HeldPerk {
                name: perk_name(perk),
                summary: perk_summary(perk),
                chosen_now,
            })
            .collect();
        let choices = promotion.map(|p| p.choices).unwrap_or_default();
        let find = |key: &str| actions.iter().chain(&more).find(|a| a.key == key);
        let upgrade = self.upgrade_line(unit, find("upgrade"));
        // One call to action: a waiting promotion first (it is free), else an upgrade the unit has no other order over.
        let call = if view.finished {
            None
        } else if !choices.is_empty() {
            Some(UnitAction::new("show_promotion", "Promote"))
        } else {
            find("upgrade")
                .filter(|a| a.why.is_none() && self.plan.pending_unit_order(id).is_none())
                .cloned()
        };
        let orders = if view.finished {
            Vec::new()
        } else {
            more.iter()
                .filter(|a| call.as_ref().is_none_or(|c| c.key != a.key))
                .filter(|a| a.key != "upgrade" || a.why.is_none())
                .cloned()
                .collect()
        };
        Some(UnitPage {
            kicker: match unit.name {
                Some(_) => format!("{kind_name} · {}", facts.class_words),
                None => facts.class_words.clone(),
            },
            name: unit.name.clone().unwrap_or_else(|| kind_name.into()),
            facts,
            perks,
            choices,
            upgrade,
            city: view
                .cities
                .iter()
                .find(|c| c.pos == unit.pos && c.owner == view.me)
                .map(|c| UnitPageCity {
                    id: c.id,
                    name: c.name.clone(),
                }),
            call,
            orders,
        })
    }

    /// The upgrade as the tray offers it (`action`), or, before its technology is known, the next form and what it needs.
    fn upgrade_line(&self, unit: &UnitView, action: Option<&UnitAction>) -> Option<UpgradeLine> {
        let view = &self.view;
        let to = match unit.upgrade_to {
            // Left out by the tray: no order can save this unit.
            Some(_) if action.is_none() => return None,
            Some(to) => to,
            None => legatum_core::data::unit_stats(unit.kind).upgrades_to?,
        };
        let name = |kind| unit_name(view, unit.owner, kind);
        Some(UpgradeLine {
            name: name(to).into(),
            gain: upgrade_gain(view, unit, to),
            price: action.and_then(|a| a.sub.clone()),
            uses: unit
                .upgrade_need
                .map(|r| format!("Uses 1 {}", legatum_core::resources::name(r))),
            steps: upgrade_steps(view, unit),
            queued: action.is_some_and(|a| a.on),
            after: upgrade_after(view, unit),
            why: match action {
                Some(a) => a.why.as_ref().and(a.why_full.clone()),
                // Online only the host can refuse an order, so the missing technology is read from the view.
                None => self
                    .refusal(Order::UpgradeUnit { unit: unit.id })
                    .or_else(|| {
                        let tech = legatum_core::data::unit_stats(to).requires?;
                        (!view.research.known.contains(&tech)).then(|| {
                            let tech = legatum_core::data::tech_name(tech);
                            format!("Upgrading to {} needs {tech}.", name(to))
                        })
                    }),
            },
            held_back: unit.upgrade_held_back.as_ref().map(|h| {
                format!(
                    "{} needs {}, and you have none to spare.",
                    name(h.to),
                    legatum_core::resources::name(h.need)
                )
            }),
        })
    }
}
