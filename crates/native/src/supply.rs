//! Stockpiles on the native screens (#2556): a coin under the top bar for each revealed material (what is free), and
//! a page for each, as the web's stockpile tip says it (`legatum_client::supply`): what you hold, which builds in
//! progress have set some aside (each shown on the map), and what comes in each turn. A child module of the session,
//! like `economy.rs`. Nothing here is an order: online it reads the seat's own view the same way.

use super::ClientSession;
use legatum_client::pickers::item_name;
use legatum_client::stock::PlannedStock;
use legatum_client::supply::{signed, stockpile_tips};
use legatum_core::Hex;
use legatum_core::industry::SupplyKind;
use legatum_core::stockpile::COST;
use serde::{Deserialize, Serialize};

/// The open stockpile page.
#[derive(Default)]
pub struct SupplyUi {
    pub page: Option<SupplyKind>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "m", rename_all = "snake_case")]
enum SupplyRequest {
    /// A stockpile coin: its page.
    OpenSupply { resource: SupplyKind },
}

/// One coin under the top bar.
#[derive(Clone, Debug, Serialize)]
pub struct SupplyCoin {
    pub resource: SupplyKind,
    pub name: String,
    /// What no build in progress has set aside.
    pub spare: i32,
    pub total: i32,
    /// None is free and none comes in: the coin wears the alert mark.
    pub alert: bool,
    /// What VoiceOver says: "Iron: 24, +3 a turn".
    pub spoken: String,
}

/// Where a row's Show on map goes.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct ShowTarget {
    pub at: Hex,
}

/// A build in progress that has set some aside.
#[derive(Clone, Debug, Serialize)]
pub struct SupplyRow {
    pub label: String,
    pub count: i32,
    pub targets: Vec<ShowTarget>,
}

/// A row of what comes in each turn: its words and its amount.
#[derive(Clone, Debug, Serialize)]
pub struct DepositRow {
    pub label: String,
    pub value: String,
}

/// A stockpile's page.
#[derive(Clone, Debug, Serialize)]
pub struct SupplyPage {
    pub resource: SupplyKind,
    pub name: String,
    /// "You have 24".
    pub title: String,
    /// "10 set aside for builds in progress", over the builds in `rows`.
    pub goes: Option<String>,
    pub rows: Vec<SupplyRow>,
    pub spare: i32,
    /// "+3 a turn", over its sources in `deposits`.
    pub supplied: String,
    pub deposits: Vec<DepositRow>,
    pub supplied_total: i32,
    /// When nothing comes in: how to start earning it.
    pub no_deposit: Option<String>,
    pub rule: String,
}

/// This part of the snapshot.
#[derive(Clone, Debug, Default, Serialize)]
pub struct SupplySnapshot {
    pub coins: Vec<SupplyCoin>,
    pub page: Option<SupplyPage>,
}

impl ClientSession {
    /// A stockpile request, answered here; false for any other.
    pub(super) fn supply_call(&mut self, request: &str) -> bool {
        let Ok(SupplyRequest::OpenSupply { resource }) =
            serde_json::from_str::<SupplyRequest>(request)
        else {
            return false;
        };
        self.notice = None;
        let row = self.view.stockpiles.iter().find(|s| s.kind == resource);
        if row.is_some_and(|s| s.revealed) {
            self.supply.page = Some(resource);
        } else {
            self.notice = Some(format!("{} is not revealed yet.", resource.name()));
        }
        true
    }

    pub(super) fn supply_snapshot(&self) -> SupplySnapshot {
        let view = &self.view;
        let tips = stockpile_tips(view, &self.plan.orders, &[]);
        let (stock, _) = PlannedStock::after(view, &self.plan.orders, &[]);
        let coins = tips
            .iter()
            .map(|tip| {
                let chip = &tip.chip;
                SupplyCoin {
                    resource: chip.kind,
                    name: chip.name.into(),
                    spare: chip.free,
                    total: stock.held(chip.kind),
                    alert: chip.free == 0 && chip.income <= 0,
                    spoken: format!(
                        "{}: {}, {} a turn",
                        chip.name,
                        chip.free,
                        signed(chip.income)
                    ),
                }
            })
            .collect();
        let open = tips.iter().find(|t| Some(t.chip.kind) == self.supply.page);
        let page = open.map(|tip| {
            let chip = &tip.chip;
            let faction = Some(view.faction_of(view.me));
            let rows = stock.builds_holding(chip.kind).into_iter();
            SupplyPage {
                resource: chip.kind,
                name: chip.name.into(),
                title: tip.have.clone(),
                goes: tip.set_aside.clone(),
                rows: rows
                    .filter_map(|(id, item)| {
                        let city = view.cities.iter().find(|c| c.id == id)?;
                        Some(SupplyRow {
                            label: format!("{} in {}", item_name(&item, faction), city.name),
                            count: COST,
                            targets: vec![ShowTarget { at: city.pos }],
                        })
                    })
                    .collect(),
                spare: chip.free,
                supplied: format!("{} a turn", signed(chip.income)),
                deposits: tip
                    .sources
                    .iter()
                    .map(|(label, n)| DepositRow {
                        label: label.clone(),
                        value: signed(*n),
                    })
                    .collect(),
                supplied_total: chip.income,
                no_deposit: tip.hint.clone(),
                rule: format!("Each thing that needs {} costs {COST}.", chip.name),
            }
        });
        SupplySnapshot { coins, page }
    }
}
