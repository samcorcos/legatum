//! Supply on the native screens (#2556): a coin under the top bar for each revealed strategic resource (its spare,
//! marked when short or missing), and a page for each, as the web's supply tip says it (`legatum_client::supply`):
//! what is at work and spare, where the supply goes (each row showing its units or city on the map), what builds in
//! progress hold, what is short, what the spare can still pay for, and which deposits supply it. A child module of
//! the session, like `economy.rs`. Nothing here is an order: online it reads the seat's own view the same way.

use super::ClientSession;
use legatum_client::supply::{
    SupplyTarget, UsedEntry, chip_supplies, pending_supply, supplies_any, supply_chip_with_orders,
    supply_tip_with_orders,
};
use legatum_core::Hex;
use legatum_core::resources::{self, Resource, UNSUPPLIED_STRENGTH_PERCENT};
use serde::{Deserialize, Serialize};

/// The open supply page.
#[derive(Default)]
pub struct SupplyUi {
    pub page: Option<Resource>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "m", rename_all = "snake_case")]
enum SupplyRequest {
    /// A supply coin: its page.
    OpenSupply { resource: Resource },
}

/// One coin under the top bar.
#[derive(Clone, Debug, Serialize)]
pub struct SupplyCoin {
    pub resource: Resource,
    pub name: String,
    /// Spare supply, never below 0 (the idle count says the shortage).
    pub spare: i32,
    pub total: i32,
    /// Short or missing: the coin wears the alert mark.
    pub alert: bool,
    /// What VoiceOver says: the web's one line.
    pub spoken: String,
}

/// Where a row's Show on map goes: a unit to select, or a place to look at (a city, a plane's hangar).
#[derive(Clone, Copy, Debug, Serialize)]
pub struct ShowTarget {
    pub unit: Option<u32>,
    pub at: Hex,
}

/// One line of where the supply goes.
#[derive(Clone, Debug, Serialize)]
pub struct SupplyRow {
    pub label: String,
    pub count: i32,
    /// ", 2 idle" when some of these are short of supply.
    pub idle: Option<String>,
    /// Each one to show, in turn (idle ones first).
    pub targets: Vec<ShowTarget>,
}

/// A row of what supplies it: its words and its amount ("+2" on a row that changes the deposits' sum).
#[derive(Clone, Debug, Serialize)]
pub struct DepositRow {
    pub label: String,
    pub value: String,
}

/// A supply's page.
#[derive(Clone, Debug, Serialize)]
pub struct SupplyPage {
    pub resource: Resource,
    pub name: String,
    /// "3 of 6 Iron at work, 1 idle", "No Iron yet", or "Missing Iron".
    pub title: String,
    /// When missing: who needs it.
    pub missing: Option<String>,
    /// When missing: who holds the deposits you have seen (or that the Levy takes it).
    pub holders: Option<String>,
    /// The nearest deposit you could take, for the dock's Show on map.
    pub nearest: Option<Hex>,
    /// When short: what idle means (the title already says how many are idle).
    pub short_note: Option<String>,
    /// "Where your Iron goes", or "What needs Iron" when missing (not when missing with no rows, or with no supply and no user).
    pub goes: Option<String>,
    pub rows: Vec<SupplyRow>,
    /// "Nothing uses your Iron yet."
    pub nothing: Option<String>,
    /// When short: what needs it and what supplies it (7 and 6).
    pub totals: Option<(i32, i32)>,
    /// Left out when short, missing, or nothing supplies or uses it.
    pub spare: Option<i32>,
    /// What the spare can still pay for, or the fix (not when missing or idle).
    pub spare_text: Option<String>,
    /// "Iron supplied" and its rows, or why there are none.
    pub supplied: String,
    pub deposits: Vec<DepositRow>,
    pub supplied_total: i32,
    pub no_deposit: Option<String>,
    pub rule: String,
}

/// This part of the snapshot.
#[derive(Clone, Debug, Default, Serialize)]
pub struct SupplySnapshot {
    pub coins: Vec<SupplyCoin>,
    pub page: Option<SupplyPage>,
}

fn targets(e: &UsedEntry) -> Vec<ShowTarget> {
    e.targets
        .iter()
        .map(|t| match *t {
            SupplyTarget::Unit { id, hex } => ShowTarget {
                unit: Some(id),
                at: hex,
            },
            SupplyTarget::Air { hex, .. } | SupplyTarget::City { hex, .. } => ShowTarget {
                unit: None,
                at: hex,
            },
        })
        .collect()
}

impl ClientSession {
    /// A supply request, answered here; false for any other.
    pub(super) fn supply_call(&mut self, request: &str) -> bool {
        let Ok(SupplyRequest::OpenSupply { resource }) =
            serde_json::from_str::<SupplyRequest>(request)
        else {
            return false;
        };
        self.notice = None;
        if chip_supplies(&self.view)
            .iter()
            .any(|s| s.resource == resource)
        {
            self.supply.page = Some(resource);
        } else {
            self.notice = Some(format!(
                "{} is not revealed yet.",
                resources::name(resource)
            ));
        }
        true
    }

    pub(super) fn supply_snapshot(&self) -> SupplySnapshot {
        let view = &self.view;
        let orders = &self.plan.orders;
        let chips = chip_supplies(view);
        let pending = (!orders.is_empty()).then(|| pending_supply(view, orders, &[]));
        let coins = chips
            .iter()
            .map(|s| {
                let chip = supply_chip_with_orders(view, s, orders, &[]);
                let spare = pending
                    .as_ref()
                    .map_or(s.spare, |p| p.effective_view(s).spare)
                    .max(0);
                SupplyCoin {
                    resource: s.resource,
                    name: chip.name.clone(),
                    spare,
                    total: s.supplied.total,
                    alert: chip.short || chip.missing,
                    spoken: chip.summary,
                }
            })
            .collect();
        let page = self
            .supply
            .page
            .and_then(|r| chips.iter().find(|s| s.resource == r).copied())
            .map(|s| {
                let tip = supply_tip_with_orders(view, s, orders, &[]);
                let name = tip.chip.name.clone();
                let idle = s.idle.len();
                let missing = tip.missing.is_some();
                // Nothing supplies it and nothing uses it: the title and the no-deposit line say it all.
                let none = tip.no_deposit.is_some()
                    && !missing
                    && idle == 0
                    && tip.users.is_empty()
                    && tip.held.is_empty()
                    && tip.queued.is_empty();
                let mut rows: Vec<SupplyRow> = tip
                    .users
                    .iter()
                    .map(|e| SupplyRow {
                        label: e.label.clone(),
                        count: e.count,
                        idle: e
                            .idle
                            .filter(|n| *n > 0)
                            .map(|n| format!(", {n} idle")),
                        targets: targets(e),
                    })
                    .collect();
                rows.extend(tip.held.iter().map(|e| SupplyRow {
                    label: format!("Saved for the {}", e.label),
                    count: e.count,
                    idle: None,
                    targets: targets(e),
                }));
                rows.extend(tip.queued.iter().map(|e| SupplyRow {
                    label: e.label.clone(),
                    count: e.count,
                    idle: None,
                    targets: targets(e),
                }));
                SupplyPage {
                    resource: s.resource,
                    title: if missing {
                        format!("Missing {name}")
                    } else if idle == 0 && !supplies_any(s) {
                        format!("No {name} yet")
                    } else if idle > 0 {
                        format!("{} of {} {name} at work, {idle} idle", tip.at_work, s.supplied.total)
                    } else {
                        format!("{} of {} {name} at work", tip.at_work, s.supplied.total)
                    },
                    missing: tip.missing.as_ref().map(|m| m.users.clone()),
                    holders: tip.missing.as_ref().map(|m| m.holders.clone()),
                    nearest: tip.missing.as_ref().and_then(|m| m.target),
                    short_note: (idle > 0).then(|| {
                        format!(
                            "Idle buildings yield nothing, and idle units fight {UNSUPPLIED_STRENGTH_PERCENT}% weaker until supply returns."
                        )
                    }),
                    goes: (!none && !(missing && rows.is_empty())).then(|| if missing { format!("What needs {name}") } else { format!("Where your {name} goes") }),
                    nothing: (!none && !missing && rows.is_empty())
                        .then(|| format!("Nothing uses your {name} yet.")),
                    rows,
                    totals: (idle > 0).then_some((s.used.total, s.supplied.total)),
                    spare: (!none && !missing && idle == 0).then_some(tip.spare),
                    // With no deposit, the no-deposit line already says the fix.
                    spare_text: (!missing && idle == 0 && tip.no_deposit.is_none())
                        .then(|| tip.spare_text.clone()),
                    supplied: format!("{name} supplied"),
                    deposits: tip
                        .deposits
                        .parts
                        .iter()
                        .map(|(label, v)| DepositRow {
                            label: label.clone(),
                            value: if tip.signed.contains(label) && *v > 0 {
                                format!("+{v}")
                            } else if *v < 0 {
                                format!("\u{2212}{}", -v)
                            } else {
                                v.to_string()
                            },
                        })
                        .collect(),
                    supplied_total: tip.deposits.total,
                    no_deposit: tip.no_deposit.clone(),
                    rule: tip.rule.clone(),
                    name,
                }
            });
        SupplySnapshot { coins, page }
    }
}
