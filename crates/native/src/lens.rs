//! The map's lens on the native screens: the player's choice (Default or Settle; a selected founder brings Settle by
//! itself), the Settle lens's marks for the map's overlay, and what the lens sheet says (the web's `LensSwitcher` on a
//! phone: `app/src/map/LensSwitcher.tsx`). The rules are `legatum_client::lens`; the sites are the core's.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use legatum_client::lens::{
    Lens, LensChoice, SettleSites, reserved_settlements, selected_founder, settle_sites,
};
use legatum_core::view::PlayerView;
use legatum_core::{Faction, Hex, Order, UnitId};
use legatum_render::overlay::SettleMark;
use serde::Serialize;

/// What the lens sheet shows.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LensSnapshot {
    /// The lens on the map now.
    pub lens: Lens,
    /// Settle: the top three sites, best first.
    pub best: Vec<BestSite>,
    /// Settle: the sites are scored for a stand-in Settler at the capital (no founder on the map).
    pub from_capital: bool,
    /// Settle: the founder's name ("Settler", or Rome's veteran), when scored for one.
    pub founder: Option<String>,
    /// Rome: the founder founds the Colonia Victrix. Then the key names the gilt ring, or says why none shows.
    pub colonia_key: Option<String>,
    /// Rome: a site that founds it is known, so only such sites are ever ranked.
    pub colonia_known: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct BestSite {
    pub rank: u8,
    pub pos: Hex,
    pub colonia: bool,
}

/// Which sites were last scored, for what.
type Key = (usize, u32, Option<UnitId>, Lens, Vec<Hex>);

#[derive(Default)]
pub struct LensState {
    choice: Cell<LensChoice>,
    scored: RefCell<Option<(Key, Rc<SettleSites>)>>,
}

impl LensState {
    /// The lens on screen with `selected` in hand; a founder's own choice ends when another unit is taken up. Once the
    /// game is over it is Default: the map tools are gone, so a Settle lens left on could not be turned off.
    pub fn resolve(&self, view: &PlayerView, selected: Option<UnitId>) -> Lens {
        if view.finished {
            return Lens::Default;
        }
        let founder = selected_founder(view, selected);
        let mut c = self.choice.get();
        c.selection_changed(founder);
        self.choice.set(c);
        c.resolve(founder)
    }

    /// The player chose `lens` (the lens sheet's row).
    pub fn set(&self, view: &PlayerView, selected: Option<UnitId>, lens: Lens) {
        let founder = selected_founder(view, selected);
        let mut c = self.choice.get();
        c.selection_changed(founder);
        c.set(lens, founder);
        self.choice.set(c);
    }

    /// The Settle lens's sites for this moment, scored once per view, founder and plan of the other founders.
    fn sites(
        &self,
        view: &PlayerView,
        selected: Option<UnitId>,
        orders: &[Order],
    ) -> Rc<SettleSites> {
        let lens = self.resolve(view, selected);
        let founder = selected_founder(view, selected);
        // The units list is shared and replaced with every new view, so its address names the view.
        let reserved = founder
            .map(|u| reserved_settlements(view, u, orders))
            .unwrap_or_else(|| reserved_settlements(view, UnitId(u32::MAX), orders));
        let key: Key = (
            view.units.as_ptr() as usize,
            view.turn,
            founder,
            lens,
            reserved,
        );
        if let Some((k, sites)) = &*self.scored.borrow()
            && *k == key
        {
            return sites.clone();
        }
        let sites = Rc::new(settle_sites(view, lens, founder, orders));
        *self.scored.borrow_mut() = Some((key, sites.clone()));
        sites
    }

    /// The overlay's Settle marks (`buildLensTiles`): every scored site on explored land, in tile order.
    pub fn marks(
        &self,
        view: &PlayerView,
        selected: Option<UnitId>,
        orders: &[Order],
    ) -> Vec<SettleMark> {
        let sites = self.sites(view, selected, orders);
        let mut out: Vec<(usize, SettleMark)> = sites
            .sites
            .iter()
            .filter_map(|s| {
                let i = view.index(s.pos)?;
                let tile = view.tiles.get(i)?;
                (tile.explored && tile.terrain.is_some()).then_some((
                    i,
                    SettleMark {
                        hex: s.pos,
                        band: s.band,
                        rank: s.rank,
                        colonia: s.colonia,
                        faded: !tile.visible,
                    },
                ))
            })
            .collect();
        out.sort_by_key(|(i, _)| *i);
        out.into_iter().map(|(_, m)| m).collect()
    }

    /// What the lens sheet says now.
    pub fn snapshot(
        &self,
        view: &PlayerView,
        selected: Option<UnitId>,
        orders: &[Order],
    ) -> LensSnapshot {
        let lens = self.resolve(view, selected);
        let sites = self.sites(view, selected, orders);
        let mut best: Vec<BestSite> = sites
            .sites
            .iter()
            .filter_map(|s| {
                Some(BestSite {
                    rank: s.rank?,
                    pos: s.pos,
                    colonia: s.colonia,
                })
            })
            .collect();
        best.sort_by_key(|b| b.rank);
        let founder = sites
            .founder
            .and_then(|id| view.units.iter().find(|u| u.id == id));
        let colonia_founder = founder.is_some_and(|u| {
            view.actions
                .colonia
                .as_ref()
                .is_some_and(|c| c.founders.contains(&u.id))
        });
        let colonia_known = colonia_founder && sites.sites.iter().any(|s| s.colonia);
        let colonia_key = (lens == Lens::Settle && colonia_founder).then(|| {
            if colonia_known {
                colonia_ring_key()
            } else {
                format!(
                    "No site you know founds your Colonia Victrix. {}",
                    colonia_site_rule()
                )
            }
        });
        LensSnapshot {
            lens,
            best,
            from_capital: lens == Lens::Settle && sites.founder.is_none(),
            founder: founder
                .map(|u| legatum_client::pickers::unit_name(view, u.owner, u.kind).to_string()),
            colonia_key,
            colonia_known,
        }
    }
}

/// TS `COLONIA_RING_KEY`, saying "Gold" where the web says "Gilt": on the phone one mark has one colour word.
fn colonia_ring_key() -> String {
    format!(
        "Gold ring: founds your Colonia Victrix (+{} VP)",
        legatum_core::goals::spec(Faction::Rome).vp
    )
}

/// TS `COLONIA_SITE_RULE`.
fn colonia_site_rule() -> String {
    let n = legatum_core::goals::COLONIA_BORDER_REACH;
    format!(
        "A site counts if it is within {n} {} of a rival's land.",
        if n == 1 { "tile" } else { "tiles" }
    )
}
