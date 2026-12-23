//! Campaigns from the player's side (core `campaigns`): land units handed to the Hard AI's tactical planner to take
//! one enemy city. Membership is a free order (`SetCampaign`); at End turn each campaign's members get the planner's
//! orders, planned only from this seat's view (`legatum_wasm::campaign_orders_json`, called by the native session).
//! A member given an order of the player's own leaves the campaign. Mirrors `app/src/campaigns.ts` (`campaignOf`,
//! `campaignsOf`, `campaignPhase`, `phaseLabel`, `setCampaign`, `leavers`, `headedFor`, `headedAt`,
//! `campaignOffer`, `campaignChoiceFor`) and the words of `app/src/campaignView.ts`.

use crate::pickers::unit_name;
use crate::plan::{pending_unit_order, unit_action};
use crate::rel::{at_war, team_of};
use legatum_core::campaigns::{GATHER_RADIUS, PREPARED_PERCENT, can_join};
use legatum_core::data::attacks_in_melee;
use legatum_core::view::{CityView, PlayerView, UnitView};
use legatum_core::{CityId, Hex, Order, UnitId};
use serde::Serialize;

/// Units headed for one enemy city before the game offers a campaign.
pub const OFFER_AT: usize = 3;
/// The offer waits for the mid game: from this turn or this era (Medieval).
pub const OFFER_TURN: u32 = 100;
pub const OFFER_ERA: u8 = 2;

/// The city `unit` campaigns against once the turn resolves, or None. `own` are this turn's orders the player gave
/// (a member with one of them leaves).
pub fn campaign_of(unit: &UnitView, orders: &[Order]) -> Option<CityId> {
    let set = orders.iter().rev().find_map(|o| match o {
        Order::SetCampaign { unit: u, city } if *u == unit.id => Some(*city),
        _ => None,
    });
    let city = set.unwrap_or(unit.campaign)?;
    pending_unit_order(orders, unit.id)
        .is_none()
        .then_some(city)
}

/// March, Gather or Assault (core `campaign_status`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Phase {
    March,
    Gather,
    Assault,
}

/// One campaign as it will stand at End turn: the core's record plus this turn's joins and leaves.
#[derive(Clone, Debug)]
pub struct Campaign<'v> {
    pub city: CityId,
    pub target: Option<&'v CityView>,
    pub members: Vec<&'v UnitView>,
    pub record: Option<&'v legatum_core::campaigns::CampaignView>,
}

impl Campaign<'_> {
    /// TS `campaignPhase`: gathered or fighting at the walls is Assault.
    pub fn phase(&self) -> (Phase, usize) {
        let Some(pos) = self.target.map(|c| c.pos) else {
            return (Phase::March, 0);
        };
        let in_place = self
            .members
            .iter()
            .filter(|u| u.pos.distance(pos) <= GATHER_RADIUS)
            .count();
        let engaged = self.members.iter().any(|u| u.pos.distance(pos) <= 1);
        let phase = if self.record.is_some_and(|r| r.gathered) || engaged {
            Phase::Assault
        } else if in_place > 0 {
            Phase::Gather
        } else {
            Phase::March
        };
        (phase, in_place)
    }

    /// TS `canTakeCity`: a melee or mounted member can enter the city.
    pub fn can_take(&self) -> bool {
        self.members.iter().any(|u| attacks_in_melee(u.kind))
    }

    /// TS `phaseLabel`.
    pub fn label(&self) -> String {
        if !self.can_take() {
            return "Needs a melee unit".into();
        }
        match self.phase() {
            (Phase::March, _) => "Marching".into(),
            (Phase::Gather, n) => format!("Gathering · {n} of {} in place", self.members.len()),
            (Phase::Assault, _) => "Assault".into(),
        }
    }

    /// TS `stageLine`: the stage in a sentence; nothing while it marches (the track says it).
    pub fn stage(&self) -> String {
        let name = self.target.map_or("the city", |c| c.name.as_str());
        let prepared = self.record.map_or(0, |r| r.prepared_left);
        match self.phase() {
            (Phase::March, _) => String::new(),
            (Phase::Gather, n) => format!(
                "{n} of {} within {GATHER_RADIUS} tiles of {name}. With all of them there, attacks get +{PREPARED_PERCENT}% strength.",
                self.members.len()
            ),
            (Phase::Assault, _) if prepared > 0 => format!(
                "Attacks get +{PREPARED_PERCENT}% strength for {prepared} more turn{}.",
                if prepared == 1 { "" } else { "s" }
            ),
            (Phase::Assault, _) => format!("Attacking {name}."),
        }
    }
}

/// TS `campaignsOf`: this seat's campaigns, by city id.
pub fn campaigns_of<'v>(view: &'v PlayerView, orders: &[Order]) -> Vec<Campaign<'v>> {
    let mut out: Vec<Campaign<'v>> = Vec::new();
    for u in view.units.iter().filter(|u| u.owner == view.me) {
        let Some(city) = campaign_of(u, orders) else {
            continue;
        };
        match out.iter_mut().find(|c| c.city == city) {
            Some(c) => c.members.push(u),
            None => out.push(Campaign {
                city,
                target: view.cities.iter().find(|c| c.id == city),
                members: vec![u],
                record: view.campaigns.iter().find(|r| r.city == city),
            }),
        }
    }
    out.sort_by_key(|c| c.city);
    for c in &mut out {
        c.members.sort_by_key(|u| u.id);
    }
    out
}

/// Each running campaign's target city, by city id: the iPhone's map rings each (the web's Rust map draws
/// [`campaign_arrows`]). A campaign every member has left draws none.
pub fn campaign_targets(view: &PlayerView, orders: &[Order]) -> Vec<Hex> {
    campaigns_of(view, orders)
        .into_iter()
        .filter(|c| !c.members.is_empty())
        .filter_map(|c| c.target.map(|t| t.pos))
        .collect()
}

/// A campaign as the web's map draws it (TS `CampaignArrow`): its army's tiles, its city, its name and its stage.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct CampaignArrow {
    pub from: Vec<Hex>,
    pub to: Hex,
    /// "Campaign against Surat".
    pub label: String,
    /// TS `phaseLabel`: "Marching", "Gathering · 2 of 3 in place", "Assault", "Needs a melee unit".
    pub tag: String,
}

/// TS `campaignArrowsFor`: each campaign with a known target city, as an arrow.
pub fn campaign_arrows(view: &PlayerView, orders: &[Order]) -> Vec<CampaignArrow> {
    campaigns_of(view, orders)
        .into_iter()
        .filter_map(|c| {
            let target = c.target?;
            Some(CampaignArrow {
                from: c.members.iter().map(|u| u.pos).collect(),
                to: target.pos,
                label: format!("Campaign against {}", target.name),
                tag: c.label(),
            })
        })
        .collect()
}

/// TS `setCampaign`: join `units` to the campaign against `city`, or take them out (None). Joining drops their own
/// orders: the planner gives them one at End turn.
pub fn set_campaign(
    orders: &mut Vec<Order>,
    view: &PlayerView,
    units: &[UnitId],
    city: Option<CityId>,
) {
    orders.retain(|o| match o {
        Order::SetCampaign { unit, .. } => !units.contains(unit),
        _ => city.is_none() || unit_action(o).is_none_or(|u| !units.contains(&u)),
    });
    for id in units {
        let Some(unit) = view.units.iter().find(|u| u.id == *id) else {
            continue;
        };
        if unit.campaign == city {
            continue;
        }
        orders.push(Order::SetCampaign { unit: *id, city });
    }
}

/// TS `leavers`: members the player gave an order of their own leave at End turn.
pub fn leavers(view: &PlayerView, orders: &[Order]) -> Vec<Order> {
    view.units
        .iter()
        .filter(|u| {
            u.owner == view.me
                && u.campaign.is_some()
                && campaign_of(u, orders).is_none()
                && !orders
                    .iter()
                    .any(|o| matches!(o, Order::SetCampaign { unit, .. } if *unit == u.id))
        })
        .map(|u| Order::SetCampaign {
            unit: u.id,
            city: None,
        })
        .collect()
}

/// TS `headedFor`: this turn's move, or with no order this turn, the march it is on.
pub fn headed_for(unit: &UnitView, orders: &[Order]) -> Option<Hex> {
    match pending_unit_order(orders, unit.id) {
        Some(Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. }) => Some(*to),
        Some(_) => None,
        None => unit.goto,
    }
}

/// TS `hostileCity`: at War with its owner, or War declared on it this turn.
pub fn hostile_city(view: &PlayerView, orders: &[Order], city: &CityView) -> bool {
    if city.owner == view.me {
        return false;
    }
    if at_war(view, city.owner) {
        return true;
    }
    team_of(view, city.owner).is_some_and(|t| {
        t != view.team
            && orders
                .iter()
                .any(|o| matches!(o, Order::DeclareWar { against, .. } if *against == t))
    })
}

/// TS `campaignChoiceFor`: the enemy city a unit could start or join a campaign against, only the one it is sent at.
pub fn choice_for<'v>(
    view: &'v PlayerView,
    orders: &[Order],
    unit: &UnitView,
) -> Option<&'v CityView> {
    if !can_join(unit.kind) || unit.owner != view.me || campaign_of(unit, orders).is_some() {
        return None;
    }
    let to = headed_for(unit, orders)?;
    view.cities
        .iter()
        .find(|c| c.pos == to && hostile_city(view, orders, c))
}

/// TS `headedAt`: own land units outside every campaign, headed for this city.
pub fn headed_at<'v>(view: &'v PlayerView, orders: &[Order], city: &CityView) -> Vec<&'v UnitView> {
    view.units
        .iter()
        .filter(|u| {
            u.owner == view.me
                && can_join(u.kind)
                && u.campaign.is_none()
                && campaign_of(u, orders).is_none()
                && headed_for(u, orders) == Some(city.pos)
        })
        .collect()
}

/// The offer to start or join a campaign (TS `CampaignOffer`).
#[derive(Clone, Debug)]
pub struct Offer<'v> {
    pub city: &'v CityView,
    pub units: Vec<&'v UnitView>,
    /// A campaign against this city is already under way: they would join it.
    pub joining: bool,
}

/// TS `campaignOffer`: three or more land units headed for one hostile city (one is enough when a campaign already
/// attacks it), from turn 100 or the Medieval era. `declined`: (city, units) the player answered Not now; a unit
/// sent there later asks again.
pub fn offer<'v>(
    view: &'v PlayerView,
    orders: &[Order],
    declined: &[(CityId, Vec<UnitId>)],
) -> Option<Offer<'v>> {
    if view.finished || (view.turn < OFFER_TURN && view.research.era < OFFER_ERA) {
        return None;
    }
    let open = campaigns_of(view, orders);
    for city in view.cities.iter() {
        if !hostile_city(view, orders, city) {
            continue;
        }
        let units = headed_at(view, orders, city);
        let joining = open.iter().any(|c| c.city == city.id);
        if units.len() < if joining { 1 } else { OFFER_AT } {
            continue;
        }
        let asked: Vec<UnitId> = declined
            .iter()
            .filter(|(c, _)| *c == city.id)
            .flat_map(|(_, u)| u.iter().copied())
            .collect();
        if units.iter().all(|u| asked.contains(&u.id)) {
            continue;
        }
        return Some(Offer {
            city,
            units,
            joining,
        });
    }
    None
}

/// TS `pluralUnit`.
pub fn plural_unit(name: &str) -> String {
    if ["Infantry", "Cavalry", "Artillery", "Armour"]
        .iter()
        .any(|s| name.ends_with(s))
    {
        return name.into();
    }
    if let Some(stem) = name.strip_suffix("man") {
        return format!("{stem}men");
    }
    let b = name.as_bytes();
    if b.len() >= 2 && b[b.len() - 1] == b'y' && !b"aeiou".contains(&b[b.len() - 2]) {
        return format!("{}ies", &name[..name.len() - 1]);
    }
    if name.ends_with('s') {
        name.into()
    } else {
        format!("{name}s")
    }
}

/// TS `armyWords`: "3 Horse Archers, 1 Horseman", most numerous first.
pub fn army_words(view: &PlayerView, units: &[&UnitView]) -> String {
    let mut counts: Vec<(&'static str, usize)> = Vec::new();
    for u in units {
        let n = unit_name(view, u.owner, u.kind);
        match counts.iter_mut().find(|(name, _)| *name == n) {
            Some((_, k)) => *k += 1,
            None => counts.push((n, 1)),
        }
    }
    counts.sort_by_key(|c| std::cmp::Reverse(c.1));
    counts
        .into_iter()
        .map(|(n, k)| {
            if k > 1 {
                format!("{k} {}", plural_unit(n))
            } else {
                format!("{k} {n}")
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::plural_unit;

    #[test]
    fn unit_names_pluralise_as_the_web() {
        assert_eq!(plural_unit("Rifleman"), "Riflemen");
        assert_eq!(plural_unit("Cavalry"), "Cavalry");
        assert_eq!(plural_unit("Mechanised Infantry"), "Mechanised Infantry");
        assert_eq!(plural_unit("Spearman"), "Spearmen");
        assert_eq!(plural_unit("Cannon"), "Cannons");
        assert_eq!(plural_unit("Horse Archers"), "Horse Archers");
    }
}
