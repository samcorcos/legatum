//! The map's lens and the Settle lens's sites. Mirrors `app/src/map/lenses.ts` (`LENSES`, `resolveLens`),
//! `app/src/map/useMapLens.ts` (which unit the sites are scored for), `app/src/settlement.ts`
//! (`reservedSettlements`) and `app/src/map/settleAdvice.ts` (`withProxySettler`). The scoring itself is the core's
//! (`settlement::settlement_scores`), as on the web. The Yields overlay's tiles mirror `app/src/map/overlays.ts`
//! (`buildOverlayTiles`).

use legatum_core::settlement::{SettlementScore, settlement_scores};
use legatum_core::types::Yields;
use legatum_core::view::{PlayerView, UnitView};
use legatum_core::{Faction, Hex, Order, UnitId, UnitKind};
use serde::{Deserialize, Serialize};

use crate::founding::is_ready_founder;
use crate::plan::pending_unit_order;

/// TS `MapLens`: one lens at a time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lens {
    #[default]
    Default,
    Settle,
    Air,
}

impl Lens {
    /// TS `LENS_NAMES`.
    pub fn name(self) -> &'static str {
        match self {
            Lens::Default => "Default",
            Lens::Settle => "Settle",
            Lens::Air => "Air",
        }
    }
}

/// The player's lens choices for one seat (TS `lensChoices[seat]` and `settlerLens`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LensChoice {
    /// The lens chosen with no founder selected.
    pub chosen: Lens,
    /// The lens chosen while this founder was selected: it overrides the automatic Settle for that founder only.
    pub for_founder: Option<(UnitId, Lens)>,
}

impl LensChoice {
    /// TS `resolveLens`: a selected ready founder brings Settle, unless the player chose another lens for it.
    pub fn resolve(&self, selected_founder: Option<UnitId>) -> Lens {
        match selected_founder {
            None => self.chosen,
            Some(unit) => match self.for_founder {
                Some((u, lens)) if u == unit => lens,
                _ => Lens::Settle,
            },
        }
    }

    /// TS `setLens`: the choice is the seat's, and also the selected founder's.
    pub fn set(&mut self, lens: Lens, selected_founder: Option<UnitId>) {
        self.chosen = lens;
        if let Some(unit) = selected_founder {
            self.for_founder = Some((unit, lens));
        }
    }

    /// TS `useEffect(() => setSettlerLens(null), [seat, selectedSettler?.id])`: a founder's own choice lasts while it
    /// stays selected.
    pub fn selection_changed(&mut self, selected_founder: Option<UnitId>) {
        if self.for_founder.map(|(u, _)| u) != selected_founder {
            self.for_founder = None;
        }
    }
}

/// TS `reservedSettlements`: where the viewer's other ready founders are going to found (their move's end, where
/// a founding order stands, or their standing route when they have no order this turn).
pub fn reserved_settlements(view: &PlayerView, unit: UnitId, orders: &[Order]) -> Vec<Hex> {
    view.units
        .iter()
        .filter(|u| u.owner == view.me && is_ready_founder(view, u) && u.id != unit)
        .filter_map(|u| match pending_unit_order(orders, u.id) {
            Some(Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. }) => Some(*to),
            Some(Order::FoundCity { .. }) => Some(u.pos),
            Some(_) => None,
            None => u.goto,
        })
        .collect()
}

/// TS `withProxySettler`: no founder on the map, so the lens scores the explored map for a stand-in Settler at the
/// capital (or the first city). None without a city.
pub fn with_proxy_settler(view: &PlayerView) -> Option<(PlayerView, UnitView)> {
    let own: Vec<_> = view.cities.iter().filter(|c| c.owner == view.me).collect();
    let home = own.iter().find(|c| c.is_capital).or(own.first())?;
    let faction = view
        .players
        .iter()
        .find(|p| p.id == view.me)
        .map(|p| p.faction)
        .unwrap_or(Faction::Athens);
    let stats = legatum_core::data::unit_stats_for(faction, UnitKind::Settler);
    let id = view.units.iter().map(|u| u.id.0).max().unwrap_or(0) + 1;
    let unit: UnitView = serde_json::from_value(serde_json::json!({
        "id": id, "owner": view.me, "kind": UnitKind::Settler, "pos": home.pos, "hp": 100,
        "moves_left": stats.moves, "max_moves": stats.moves, "goto": null, "fortify": 0,
        "strength": stats.strength, "ranged": stats.ranged, "range": stats.range, "military": stats.military,
        "upgrade_cost": null,
    }))
    .ok()?;
    let mut with = view.clone();
    let mut units: Vec<UnitView> = with.units.iter().cloned().collect();
    units.push(unit.clone());
    with.units = units.into();
    Some((with, unit))
}

/// The Settle lens's sites and whom they are scored for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SettleSites {
    /// Every scored site (core `SettlementScore`), ranked: the top three carry `rank`.
    pub sites: Vec<SettlementScore>,
    /// The founder they are scored for, or None for the stand-in Settler at the capital.
    pub founder: Option<UnitId>,
}

/// TS `useMapLens`: the founder the Settle lens scores for (the selected ready founder, else the first ready one),
/// or a stand-in at the capital, and its sites. Empty when the lens is not Settle.
pub fn settle_sites(
    view: &PlayerView,
    lens: Lens,
    selected_founder: Option<UnitId>,
    orders: &[Order],
) -> SettleSites {
    if lens != Lens::Settle {
        return SettleSites::default();
    }
    let unit = selected_founder
        .and_then(|id| view.units.iter().find(|u| u.id == id))
        .or_else(|| {
            view.units
                .iter()
                .find(|u| u.owner == view.me && is_ready_founder(view, u))
        });
    if let Some(u) = unit {
        let reserved = reserved_settlements(view, u.id, orders);
        return SettleSites {
            sites: settlement_scores(view, u, &reserved),
            founder: Some(u.id),
        };
    }
    let Some((proxy, u)) = with_proxy_settler(view) else {
        return SettleSites::default();
    };
    let reserved = reserved_settlements(view, u.id, orders);
    SettleSites {
        sites: settlement_scores(&proxy, &u, &reserved),
        founder: None,
    }
}

/// The selected unit, when it is the viewer's own ready founder (TS `selectedSettler`).
pub fn selected_founder(view: &PlayerView, selected: Option<UnitId>) -> Option<UnitId> {
    let id = selected?;
    let u = view
        .units
        .iter()
        .find(|u| u.id == id && u.owner == view.me)?;
    is_ready_founder(view, u).then_some(id)
}

/// One tile of the Yields overlay: what it gives the viewer, icons for each point (TS `LensTile` with `yields`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct YieldTile {
    pub hex: Hex,
    /// Food, Production, Gold and Science, as `resources.ts::tileYields` gives them (the improvement counted).
    pub yields: Yields,
    /// Out of sight now: drawn fainter.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub faded: bool,
}

/// TS `buildOverlayTiles`: every explored tile that is not a town's, with what it yields the viewer's faction, in
/// tile order. A tile that yields nothing is left out. (The web also lists a natural wonder's tile for its bonus pill
/// to fold into the icons; the Rust map always draws that pill, so it needs no entry here.)
pub fn yield_tiles(view: &PlayerView) -> Vec<YieldTile> {
    let faction = view
        .players
        .iter()
        .find(|p| p.id == view.me)
        .map_or(Faction::Switzerland, |p| p.faction);
    let towns: std::collections::HashSet<Hex> = view.cities.iter().map(|c| c.pos).collect();
    let mut out = Vec::new();
    for row in 0..view.height {
        for col in 0..view.width {
            let hex = Hex::from_offset(col, row);
            let Some(tile) = view.tile(hex) else { continue };
            if !tile.explored || tile.terrain.is_none() || towns.contains(&hex) {
                continue;
            }
            let yields = crate::city::tile_yields(view, faction, hex);
            if yields.food > 0 || yields.production > 0 || yields.gold > 0 || yields.science > 0 {
                out.push(YieldTile {
                    hex,
                    yields,
                    faded: !tile.visible,
                });
            }
        }
    }
    out
}
