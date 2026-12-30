//! The unit page: what the unit tray's More opens (`docs/design/phone-native/02-spec.md` §7, the web's
//! `app/src/mobile/pages/UnitPage.tsx`): the unit's figures with what makes them up, its level and promotions, its
//! upgrade with the price of each step, its rules text, and the orders that did not fit the tray. `{"m": "unit_order",
//! "do": "page"}` opens it. An order given from it puts it away and does what the tray's button does: Upgrade, Siege,
//! Pillage and Disband show pressed in the tray; Heal, Explore and Auto-fire select the next unit waiting. Each keeps its
//! row in This turn (`economy.rs::unit_trace`). The words are `legatum_client::unit_facts`; the orders and their
//! refusals are the tray's own (`unit_orders_of`).
//!
//! A child of `unit_orders`, so it reads the session's state without widening it.

use super::*;
use legatum_client::city::YieldPart;
use legatum_client::unit_facts::{
    UnitFacts, unit_facts, upgrade_after, upgrade_gain, upgrade_steps,
};
use legatum_core::industry::{siege_supply_kind, upgrade_supply_needs};
use legatum_core::stockpile::COST;

/// A veteran promotion the unit holds, or takes this turn.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct HeldPerk {
    pub name: &'static str,
    pub summary: &'static str,
    /// Chosen this turn: it is the unit's when the turn ends.
    pub chosen_now: bool,
}

/// Naming a veteran of yours at level 3 (a unit or an aircraft): the field's first text and its button's words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RenameLine {
    /// The unit or aircraft: `{"m": "rename", "unit": unit, "name": ...}`.
    pub unit: UnitId,
    /// The name it has, or takes this turn; empty while it has none.
    pub name: String,
    /// "Rename" once it has a name, else "Name unit" (TS `UnitPage`), or "Name it" for an aircraft.
    pub label: &'static str,
    /// The longest name the core takes, in letters (`MAX_UNIT_NAME_CHARS`).
    pub max: usize,
}

impl RenameLine {
    /// The rename row for a veteran of `owner`, or None when it can't take a name.
    pub fn of(
        view: &PlayerView,
        orders: &[Order],
        (id, owner, level, military): (UnitId, PlayerId, u8, bool),
        name: Option<&str>,
        air: bool,
    ) -> Option<Self> {
        if !legatum_client::unit_orders::may_rename(view, owner, level, military) {
            return None;
        }
        let name = legatum_client::unit_orders::pending_rename(orders, id).or(name);
        Some(Self {
            unit: id,
            name: name.unwrap_or_default().to_string(),
            label: match (name.is_some(), air) {
                (true, _) => "Rename",
                (false, true) => "Name it",
                (false, false) => "Name unit",
            },
            max: legatum_core::rules::promotion::MAX_UNIT_NAME_CHARS,
        })
    }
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
    /// What it takes from your stockpiles ("Costs 10 Iron").
    pub uses: Option<String>,
    /// The price of each form on the way ("Spearman → Phalangite", 80).
    pub steps: Vec<YieldPart>,
    /// Upgrading is this turn's order.
    pub queued: bool,
    /// What it keeps, and when it acts again.
    pub after: String,
    /// Why it can't upgrade now, in the core's words.
    pub why: Option<String>,
    /// The newer form your stockpiles hold back ("Musketman needs Niter, ...").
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
    /// The unit its orders name.
    pub id: UnitId,
    /// Its earned name, else its kind.
    pub name: String,
    /// Its painting ("units/spearman-256.png"), under the app's `terrain/` folder.
    pub art: Option<String>,
    /// Its kind (under an earned name), class and era.
    pub kicker: String,
    /// What it was told this turn, or stands doing; None while it waits for orders.
    pub status: Option<String>,
    #[serde(flatten)]
    pub facts: UnitFacts,
    pub perks: Vec<HeldPerk>,
    /// The promotions it can take now: the page chooses one (`{"do": "promote", "perk": ...}`).
    pub choices: Vec<PerkChoice>,
    /// The quiet line under the choices ("Free: it still acts. Kept when it upgrades.").
    pub promotion_note: Option<String>,
    /// Naming it, for a veteran of yours at level 3.
    pub rename: Option<RenameLine>,
    /// None for a unit at the end of its line, or one the city's fire destroys before it could upgrade.
    pub upgrade: Option<UpgradeLine>,
    pub city: Option<UnitPageCity>,
    /// The order the dock's filled button gives ("promote", with the perk picked on the page, or "upgrade"); None:
    /// Back to the map.
    pub call: Option<UnitAction>,
    /// The orders that did not fit the tray, an upgrade that is not the call, and a Found city it can't give yet with
    /// the reason. The call and a blocked upgrade (said above) are left out.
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
        let (choices, promotion_note) = promotion
            .map(|p| (p.choices, Some(p.note)))
            .unwrap_or_default();
        let find = |key: &str| actions.iter().chain(&more).find(|a| a.key == key);
        let upgrade = self.upgrade_line(unit, find("upgrade"));
        let blocked = upgrade.as_ref().and_then(|u| u.why.clone());
        // One call to action: a waiting promotion first (it is free), else an upgrade the unit has no other order over.
        let call = if view.finished {
            None
        } else if !choices.is_empty() {
            Some(UnitAction::new("promote", "Choose"))
        } else {
            find("upgrade")
                .filter(|a| a.why.is_none() && self.plan.pending_unit_order(id).is_none())
                .cloned()
        };
        let orders = if view.finished {
            Vec::new()
        } else {
            // The upgrade's card shows its price, so its order is on the page too when the dock answers something else.
            let upgrade = find("upgrade").filter(|a| a.why.is_none() && !a.on);
            let found = actions.iter().find(|a| a.key == "found" && a.why.is_some());
            upgrade
                .into_iter()
                .chain(found)
                .chain(more.iter().filter(|a| a.key != "upgrade"))
                .filter(|a| call.as_ref().is_none_or(|c| c.key != a.key))
                .map(|a| self.order_row(unit, a, blocked.as_deref()))
                .collect()
        };
        // A name given this turn shows at once, as the web's card does.
        let named = legatum_client::unit_orders::pending_rename(&self.plan.orders, id)
            .or(unit.name.as_deref());
        Some(UnitPage {
            id,
            kicker: match named {
                Some(_) => format!("{kind_name} · {}", facts.class_words),
                None => facts.class_words.clone(),
            },
            name: named.unwrap_or(kind_name).to_string(),
            art: unit_art(view, unit.owner, unit.kind),
            status: status_line(
                view,
                unit,
                self.plan.pending_unit_order(id),
                &self.plan.orders,
            ),
            facts,
            perks,
            choices,
            promotion_note,
            rename: RenameLine::of(
                view,
                &self.plan.orders,
                (unit.id, unit.owner, unit.level, unit.military),
                unit.name.as_deref(),
                false,
            ),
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

    /// `action` as a row of the page. Siege says what it does and costs, and gives its reason in short when the
    /// upgrade's card just said the same in full (`upgrade_why`).
    fn order_row(
        &self,
        unit: &UnitView,
        action: &UnitAction,
        upgrade_why: Option<&str>,
    ) -> UnitAction {
        let mut row = action.clone();
        if row.key == "siege" {
            let note = legatum_client::unit_facts::siege_note(&self.view, unit);
            let does = sentence(note.strip_prefix("Siege: ").unwrap_or(&note));
            let does = does.trim_end_matches('.').to_string();
            // It costs materials, unless its reason names that already, and Gold when the rules price it.
            let uses = siege_supply_kind(self.view.rule_experiments)
                .map(|kind| kind.name())
                .filter(|r| row.why_full.as_ref().is_none_or(|w| !w.contains(r)))
                .map(|r| format!("Costs {COST} {r}"));
            row.sub = Some(
                [Some(does), uses, row.sub.take()]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" · "),
            );
            if row.why_full.is_some() && row.why_full.as_deref() == upgrade_why {
                row.why_full = row.why.as_deref().map(sentence);
            }
        } else if row.why.is_some() {
            row.sub = None;
        }
        row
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
        let why = match action {
            Some(a) => a.why.as_ref().and(a.why_full.clone()),
            // Online only the host can refuse an order, so the missing technology is read from the view.
            None => self
                .refusal(Order::UpgradeUnit { unit: unit.id })
                .map(|why| plain_reason(&why))
                .or_else(|| {
                    let tech = legatum_core::data::unit_requires(view.rule_experiments, to)?;
                    (!view.research.known.contains(&tech)).then(|| {
                        format!(
                            "Needs {}.",
                            legatum_core::data::tech_name_in(view.rule_experiments, tech)
                        )
                    })
                }),
        };
        Some(UpgradeLine {
            name: name(to).into(),
            gain: upgrade_gain(view, unit, to),
            price: action.and_then(|a| a.sub.clone()),
            uses: {
                let costs: Vec<String> = upgrade_supply_needs(view.rule_experiments, unit.kind, to)
                    .into_iter()
                    .map(|kind| kind.name())
                    // Its reason names the material already.
                    .filter(|r| why.as_ref().is_none_or(|w| !w.contains(r)))
                    .map(|r| format!("{COST} {r}"))
                    .collect();
                (!costs.is_empty()).then(|| format!("Costs {}", costs.join(" · ")))
            },
            steps: upgrade_steps(view, unit),
            queued: action.is_some_and(|a| a.on),
            after: upgrade_after(view, unit),
            why,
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
