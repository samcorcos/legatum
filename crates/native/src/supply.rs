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
                let eff = pending
                    .as_ref()
                    .map_or_else(|| (*s).clone(), |p| p.effective_view(s));
                SupplyCoin {
                    resource: s.resource,
                    name: chip.name.clone(),
                    spare: eff.spare.max(0),
                    total: eff.supplied.total,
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
                let eff = pending
                    .as_ref()
                    .map_or_else(|| (*s).clone(), |p| p.effective_view(s));
                let name = tip.chip.name.clone();
                let idle = eff.idle.len();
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
                    } else if idle == 0 && !supplies_any(&eff) {
                        format!("No {name} yet")
                    } else if idle > 0 {
                        format!(
                            "{} of {} {name} at work, {idle} idle",
                            tip.at_work, eff.supplied.total
                        )
                    } else {
                        format!("{} of {} {name} at work", tip.at_work, eff.supplied.total)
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
                    totals: (idle > 0).then_some((eff.used.total, eff.supplied.total)),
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

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_core::types::{BuildingKind, Faction, ProductionItem, TechId};
    use legatum_core::{GameSetup, Order, PlayerId, UnitKind};
    use std::collections::BTreeMap;

    #[test]
    fn buy_plant_updates_native_supply_coin_total_and_page_title() {
        let mut setup = GameSetup::standard(700_007, [Faction::India, Faction::Rome]);
        setup.industry = true;
        setup.rule_experiments.industry = true;
        let mut s = legatum_core::game::new_game(&setup);
        let p0 = PlayerId(0);
        if s.cities_of(p0).next().is_none() {
            let settler = s
                .units_of(p0)
                .find(|u| u.kind == UnitKind::Settler)
                .unwrap()
                .id;
            let mut orders = BTreeMap::new();
            orders.insert(p0, vec![Order::FoundCity { unit: settler }]);
            s = legatum_core::rules::resolve_turn(&s, &orders).0;
        }
        let c1 = s.cities_of(p0).next().unwrap().id;
        let c1_pos = s.cities[&c1].pos;
        let hexes: Vec<Hex> = s.map.hexes().collect();
        for h in hexes {
            if let Some(t) = s.map.get_mut(h)
                && t.owner == Some(p0)
            {
                t.resource = None;
                t.improved = false;
            }
        }
        let mut ring = c1_pos.neighbors().into_iter().filter(|&h| {
            h != c1_pos
                && s.map
                    .get(h)
                    .is_some_and(|t| t.terrain.is_land() && t.terrain.move_cost().is_some())
        });
        let iron_hex = ring.next().unwrap();
        let oil_hex = ring.next().unwrap();
        for (h, res) in [(iron_hex, Resource::Iron), (oil_hex, Resource::Oil)] {
            let t = s.map.get_mut(h).unwrap();
            t.owner = Some(p0);
            t.resource = Some(res);
            t.improved = true;
        }
        let city = s.cities.get_mut(&c1).unwrap();
        city.population = 10;
        city.producing = None;
        city.buildings.insert(BuildingKind::Workshop);
        city.buildings.insert(BuildingKind::Forge);
        city.buildings.insert(BuildingKind::Factory);
        let player = s.player_mut(p0);
        player.gold = 20_000;
        for tech in TechId::ALL {
            player.techs.insert(tech);
        }
        legatum_core::resources::update_supply(&mut s, &mut Vec::new());

        let save = legatum_wasm::json::state_to_json(&s);
        let mut session = ClientSession::load(&save).unwrap();
        session.supply.page = Some(Resource::Niter);

        // Before buying the Plant: 0/0 Niter and "No Niter yet".
        let before = session.supply_snapshot();
        let before_coin = before
            .coins
            .iter()
            .find(|c| c.resource == Resource::Niter)
            .unwrap();
        assert_eq!((before_coin.spare, before_coin.total), (0, 0));
        assert_eq!(before.page.as_ref().unwrap().title, "No Niter yet");

        // After queueing BuyItem(HaberBoschPlant): 2/2 Niter and "0 of 2 Niter at work".
        session.plan.orders.push(Order::BuyItem {
            city: c1,
            item: ProductionItem::Building {
                building: BuildingKind::HaberBoschPlant,
            },
        });
        let bought = session.supply_snapshot();
        let bought_coin = bought
            .coins
            .iter()
            .find(|c| c.resource == Resource::Niter)
            .unwrap();
        assert_eq!((bought_coin.spare, bought_coin.total), (2, 2));
        let bought_page = bought.page.as_ref().unwrap();
        assert_eq!(bought_page.title, "0 of 2 Niter at work");
        assert_eq!(bought_page.spare, Some(2));
        assert_eq!(bought_page.supplied_total, 2);

        // Cancelling BuyItem(HaberBoschPlant) reverts coin and page cleanly.
        session.plan.orders.clear();
        let cancelled = session.supply_snapshot();
        let cancelled_coin = cancelled
            .coins
            .iter()
            .find(|c| c.resource == Resource::Niter)
            .unwrap();
        assert_eq!((cancelled_coin.spare, cancelled_coin.total), (0, 0));
        assert_eq!(cancelled.page.as_ref().unwrap().title, "No Niter yet");
    }

    #[test]
    fn buy_tile_restores_short_iron_on_native_coin_and_page() {
        let setup = GameSetup::standard(700_016, [Faction::Athens, Faction::India]);
        let mut s = legatum_core::game::new_game(&setup);
        let p0 = PlayerId(0);
        if s.cities_of(p0).next().is_none() {
            let settler = s
                .units_of(p0)
                .find(|u| u.kind == UnitKind::Settler)
                .unwrap()
                .id;
            let mut orders = BTreeMap::new();
            orders.insert(p0, vec![Order::FoundCity { unit: settler }]);
            s = legatum_core::rules::resolve_turn(&s, &orders).0;
        }
        let c1 = s.cities_of(p0).next().unwrap().id;
        let c1_pos = s.cities[&c1].pos;
        let hexes: Vec<Hex> = s.map.hexes().collect();
        for h in hexes {
            if let Some(t) = s.map.get_mut(h) {
                t.resource = None;
                t.improved = false;
            }
        }
        let own_iron = c1_pos
            .neighbors()
            .into_iter()
            .find(|&h| {
                s.map
                    .get(h)
                    .is_some_and(|t| t.owner == Some(p0) && t.terrain.is_land())
            })
            .unwrap();
        s.map.get_mut(own_iron).unwrap().resource = Some(Resource::Iron);
        // Find an unowned ring-2 land tile adjacent to c1's owned territory for BuyTile.
        let buy_tile_hex = own_iron
            .neighbors()
            .into_iter()
            .find(|&h| {
                h != c1_pos
                    && s.map
                        .get(h)
                        .is_some_and(|t| t.owner.is_none() && t.terrain.is_land())
            })
            .unwrap();
        s.map.get_mut(buy_tile_hex).unwrap().resource = Some(Resource::Iron);
        let player = s.player_mut(p0);
        player.gold = 20_000;
        for tech in TechId::ALL {
            player.techs.insert(tech);
        }
        // Remove starting units and spawn 3 Pikemen on 2 Iron so 1 is idle.
        s.units.clear();
        let spawn_hexes: Vec<Hex> = c1_pos
            .neighbors()
            .into_iter()
            .filter(|&h| {
                s.map
                    .get(h)
                    .is_some_and(|t| t.terrain.move_cost().is_some())
            })
            .take(3)
            .collect();
        for h in spawn_hexes {
            legatum_core::game::spawn_unit(&mut s, p0, UnitKind::Pikeman, h);
        }
        legatum_core::resources::update_supply(&mut s, &mut Vec::new());

        let save = legatum_wasm::json::state_to_json(&s);
        let mut session = ClientSession::load(&save).unwrap();
        session.supply.page = Some(Resource::Iron);

        let before = session.supply_snapshot();
        let before_coin = before
            .coins
            .iter()
            .find(|c| c.resource == Resource::Iron)
            .unwrap();
        assert_eq!(
            (before_coin.spare, before_coin.total, before_coin.alert),
            (0, 2, true)
        );
        let before_page = before.page.as_ref().unwrap();
        assert!(before_page.title.contains("1 idle"));
        assert_eq!(before_page.totals, Some((3, 2)));

        session.plan.orders.push(Order::BuyTile {
            city: c1,
            tile: buy_tile_hex,
        });
        let after = session.supply_snapshot();
        let after_coin = after
            .coins
            .iter()
            .find(|c| c.resource == Resource::Iron)
            .unwrap();
        assert_eq!(
            (after_coin.spare, after_coin.total, after_coin.alert),
            (1, 4, false)
        );
        let after_page = after.page.as_ref().unwrap();
        assert_eq!(after_page.title, "3 of 4 Iron at work");
        assert_eq!(after_page.totals, None);
        assert_eq!(after_page.spare, Some(1));
        assert_eq!(after_page.short_note, None);
        assert!(after_page.rows.iter().all(|r| r.idle.is_none()));

        session.plan.orders.clear();
        let reverted = session.supply_snapshot();
        let reverted_coin = reverted
            .coins
            .iter()
            .find(|c| c.resource == Resource::Iron)
            .unwrap();
        assert_eq!(
            (
                reverted_coin.spare,
                reverted_coin.total,
                reverted_coin.alert
            ),
            (0, 2, true)
        );
    }
}
