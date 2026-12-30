//! Compact rows for the production and research pickers, from what the view already holds
//! (`CityDetail::options` / `unavailable`, `ResearchView::available`), named with the core's
//! data tables. Mirrors `app/src/data.ts::itemName` for the names; the rows are the lists the
//! web's city and research panels draw (`app/src/ui/CityPanel.tsx`, `ResearchPanel.tsx`).

use crate::city::{nile_yields, tile_where, yields_words};
use legatum_core::view::{CityView, PlayerView, ProductionOption};
use legatum_core::{
    BuildingKind, CityId, Faction, Hex, IndustryProject, PlayerId, ProductionItem, TechId,
    UnitKind, Yields,
};
use serde::Serialize;

/// A unit's name as its owner fields it ("Spartan Hoplite").
pub fn unit_name(view: &PlayerView, owner: PlayerId, kind: UnitKind) -> &'static str {
    if owner.is_barbarian() || !view.players.iter().any(|p| p.id == owner) {
        return legatum_core::data::unit_name(kind);
    }
    legatum_core::data::unit_name_for(view.faction_of(owner), kind)
}

/// TS `itemName`: a production item as `faction` calls it.
pub fn item_name(item: &ProductionItem, faction: Option<Faction>) -> String {
    use legatum_core::data::{building_name, building_name_for, unit_name, unit_name_for};
    match *item {
        ProductionItem::Project { project } => match project {
            IndustryProject::Grow => "Grow".into(),
            IndustryProject::Gold => "Gold project".into(),
            IndustryProject::Science => "Science project".into(),
            IndustryProject::Food => "Food project".into(),
        },
        ProductionItem::Improvement { improvement, .. } => {
            legatum_core::improvements::name(improvement, false).into()
        }
        ProductionItem::Unit { unit } => faction
            .map_or_else(|| unit_name(unit), |f| unit_name_for(f, unit))
            .into(),
        ProductionItem::Building { building } | ProductionItem::Wonder { building, .. } => {
            // A faction that renames its Walls upgrades them under that name (#2152).
            if building == BuildingKind::UpgradeWalls
                && let Some(f) = faction
                && building_name_for(f, BuildingKind::Walls) != building_name(BuildingKind::Walls)
            {
                return format!("Upgrade {}", building_name_for(f, BuildingKind::Walls));
            }
            faction
                .map_or_else(
                    || building_name(building),
                    |f| building_name_for(f, building),
                )
                .into()
        }
    }
}

/// One picker row: what it is, what it is called, and how long it takes or why it can't.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PickerRow<T> {
    pub item: T,
    pub name: String,
    /// Turns to finish at the current rate; None when it can't finish (no income).
    pub turns: Option<i32>,
    pub cost: i32,
    /// Why it can't be chosen now; None for a row that can.
    pub blocked: Option<String>,
    /// Where it can stand, for a build that takes a tile (a world wonder, a terrain improvement): the
    /// tiles from best to worst, the one `item` names among them. Empty for everything else.
    pub sites: Vec<Site<T>>,
}

/// One tile a build can stand on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Site<T> {
    /// The build on this tile.
    pub item: T,
    /// "Hills (Iron), 2 tiles NE".
    pub place: String,
    /// What the tile changes: "Gives up 2 Food", "Adds 1 Production".
    pub note: String,
    pub turns: Option<i32>,
    pub cost: i32,
}

impl PickerRow<ProductionItem> {
    /// Whether this row stands for `item`, on any of its tiles.
    pub fn covers(&self, item: ProductionItem) -> bool {
        self.item == item || self.sites.iter().any(|s| s.item == item)
    }

    /// Stand for `item`'s tile, the one the city already builds on or the advisor's plan chose. The tiles keep their order.
    pub fn show(&mut self, item: ProductionItem) {
        if let Some(site) = self.sites.iter().find(|s| s.item == item) {
            (self.item, self.turns, self.cost) = (site.item, site.turns, site.cost);
        }
    }

    /// Keep one of any tiles that read the same ("Hills, 2 tiles SE" twice), the row's own or else the first: in a
    /// list of words a player can't tell them apart.
    pub fn merge_alike(&mut self) {
        let mut kept: Vec<Site<ProductionItem>> = Vec::new();
        for s in std::mem::take(&mut self.sites) {
            let alike = |k: &&mut Site<ProductionItem>| {
                (&k.place, &k.note, k.turns) == (&s.place, &s.note, s.turns)
            };
            match kept.iter_mut().find(alike) {
                Some(k) if s.item == self.item => *k = s,
                Some(_) => {}
                None => kept.push(s),
            }
        }
        self.sites = kept;
    }
}

/// The tile a build stands on, for one that takes a tile.
pub fn site_of(item: &ProductionItem) -> Option<Hex> {
    match *item {
        ProductionItem::Wonder { tile, .. } | ProductionItem::Improvement { tile, .. } => {
            Some(tile)
        }
        _ => None,
    }
}

/// The progress a build holds. The core counts the build in hand apart from what is banked on the others.
fn kept(city: &CityView, o: &ProductionOption) -> i32 {
    let in_hand = city.detail.as_deref().and_then(|d| d.producing) == Some(o.item);
    let kept = if in_hand {
        o.production_stored
    } else {
        o.production_banked
    };
    kept.max(0)
}

/// `item` on the tile that holds its progress, for a world wonder (TS `onHeldTile`). The Hard plan can pick another
/// tile, where the wonder would start over; the advisor names this one, as the build list does.
pub fn on_held_tile(city: &CityView, item: ProductionItem) -> ProductionItem {
    let ProductionItem::Wonder { building, .. } = item else {
        return item;
    };
    let options = city.detail.iter().flat_map(|d| &d.options);
    options
        .filter(|o| matches!(o.item, ProductionItem::Wonder { building: b, .. } if b == building))
        .filter(|o| kept(city, o) > 0)
        .max_by_key(|o| kept(city, o))
        .map_or(item, |o| o.item)
}

/// A tile option as a site, with its place in the order: kept progress first, then a wonder where it
/// costs least (off a resource, the smallest yield given up) and an improvement where it gives most
/// (on a resource, the largest gain), then the cheaper one (a repair), then the nearer.
fn site(
    view: &PlayerView,
    city: &CityView,
    o: &ProductionOption,
    tile: Hex,
) -> ((i32, bool, i32, i32, i32), Site<ProductionItem>) {
    let resource = view.tile(tile).is_some_and(|t| t.resource.is_some());
    let faction = view.faction_of(city.owner);
    let (off, value, note) = if let Some(i) = &o.improvement {
        let gain = nile_yields(view, faction, i.gain);
        let verb = if i.repair { "Repair: adds" } else { "Adds" };
        // A strategic resource's improvement also brings in more of it, even where it yields nothing (Egypt).
        let supply = i
            .resource
            .filter(|r| legatum_core::resources::is_strategic(*r))
            .map(|r| {
                let techs: legatum_core::kind_set::KindSet<_> =
                    view.research.known.iter().copied().collect();
                let n = legatum_core::resources::mine_supply_gain_for(
                    view.rule_experiments,
                    faction,
                    &techs,
                    r,
                );
                format!("+{n} {} a turn", legatum_core::resources::name(r))
            });
        let adds = match supply {
            Some(supply) if total(gain) == 0 => supply,
            Some(supply) => format!("{} · {supply}", words(gain)),
            None => words(gain),
        };
        (!resource, -total(gain), format!("{verb} {adds}"))
    } else {
        let lost = o.wonder.as_ref().map(|w| w.lost).unwrap_or_default();
        (resource, total(lost), format!("Gives up {}", words(lost)))
    };
    let kept = kept(city, o);
    (
        (-kept, off, value, o.cost, tile.distance(city.pos)),
        Site {
            item: o.item,
            place: tile_where(view, city.pos, tile),
            note,
            turns: (o.turns > 0).then_some(o.turns),
            cost: o.cost,
        },
    )
}

fn total(y: Yields) -> i32 {
    y.food + y.production + y.gold + y.science
}

fn words(y: Yields) -> String {
    match yields_words(y).as_str() {
        "Nothing" => "nothing".into(),
        some => some.into(),
    }
}

/// The city's production choices: the buildable options first (as the core orders them), then
/// the ones it cannot build yet with the reason. The core offers a build that takes a tile once per
/// tile; here it is one row, with its tiles in `sites`. Empty for a city the viewer can't see into.
pub fn production_rows(view: &PlayerView, city: CityId) -> Vec<PickerRow<ProductionItem>> {
    let Some(c) = view.cities.iter().find(|c| c.id == city) else {
        return Vec::new();
    };
    let Some(detail) = c.detail.as_ref() else {
        return Vec::new();
    };
    let faction = Some(view.faction_of(c.owner));
    let mut rows: Vec<PickerRow<ProductionItem>> = Vec::new();
    for o in &detail.options {
        let name = item_name(&o.item, faction);
        let mut row = PickerRow {
            item: o.item,
            turns: (o.turns > 0).then_some(o.turns),
            cost: o.cost,
            blocked: o.resource_blocker.clone(),
            sites: Vec::new(),
            name,
        };
        if site_of(&o.item).is_some() {
            if rows
                .iter()
                .any(|r| !r.sites.is_empty() && r.name == row.name)
            {
                continue;
            }
            let mut sites: Vec<_> = detail
                .options
                .iter()
                .filter(|x| item_name(&x.item, faction) == row.name)
                .filter_map(|x| Some(site(view, c, x, site_of(&x.item)?)))
                .collect();
            sites.sort_by_key(|(order, _)| *order);
            row.sites = sites.into_iter().map(|(_, s)| s).collect();
            row.show(row.sites[0].item);
        }
        rows.push(row);
    }
    let unavailable = detail.unavailable.iter().map(|u| PickerRow {
        item: u.item,
        name: item_name(&u.item, faction),
        turns: None,
        cost: u.cost,
        blocked: Some(u.reason.clone()),
        sites: Vec::new(),
    });
    rows.extend(unavailable);
    rows
}

/// The research choices: every technology the viewer can research next, with its turns, and a
/// reason on one it can't start yet ("Needs Bronze Working").
pub fn research_rows(view: &PlayerView) -> Vec<PickerRow<TechId>> {
    view.research
        .available
        .iter()
        .map(|t| {
            let rules = view.rule_experiments;
            let missing: Vec<&str> = t
                .missing_prerequisites
                .iter()
                .chain(t.missing_foundations.iter())
                .map(|m| legatum_core::data::tech_name_in(rules, *m))
                .collect();
            PickerRow {
                item: t.tech,
                name: legatum_core::data::tech_name_in(rules, t.tech).into(),
                turns: t.turns,
                cost: t.cost.total,
                sites: Vec::new(),
                blocked: (!t.researchable).then(|| {
                    if missing.is_empty() {
                        "Not available yet".into()
                    } else {
                        format!("Needs {}", missing.join(", "))
                    }
                }),
            }
        })
        .collect()
}
