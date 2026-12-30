//! Private city objectives. Only the trusted session supplies the resolved plan.
use crate::{
    CityId, Hex, Order, OrderError, PlayerId, PlayerView, UnitId, UnitKind, view::UnitView,
};
use serde::{Deserialize, Serialize};

pub const MAX_MEMBERS: usize = 10;
pub const RADIUS: i32 = 3;
pub const DESTROYED: &str = "The city was destroyed.";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Campaign {
    pub city: CityId,
    pub at: Hex,
    pub name: String,
    pub owner: PlayerId,
    pub members: Vec<UnitId>,
    pub lost: usize,
    pub quiet: u8,
    pub stalled: u8,
    pub distance: i32,
    pub resistance: i32,
    pub sighted: bool,
    pub stopped: Option<String>,
    pub recovering: Vec<UnitId>,
}

/// Settlement parties know the outcome even if their units have lost sight of the city.
pub(crate) fn settled(
    state: &mut crate::GameState,
    cities: &[crate::limited_wars::SettledCity],
    reason: &str,
) {
    for row in cities {
        for player in &mut state.players {
            if [row.legal, row.holder, row.to].contains(&player.id)
                && let Some(group) = player
                    .campaigns
                    .iter_mut()
                    .find(|g| g.city == row.city && g.stopped.is_none())
            {
                group.stopped = Some(reason.into());
            }
        }
    }
}

/// Whoever destroyed, held or legally owned a city knows it is gone, even unseen.
pub(crate) fn destroyed(state: &mut crate::GameState, city: CityId, parties: &[Option<PlayerId>]) {
    for player in &mut state.players {
        if parties.contains(&Some(player.id))
            && let Some(group) = player
                .campaigns
                .iter_mut()
                .find(|g| g.city == city && g.stopped.is_none())
        {
            group.stopped = Some(DESTROYED.into());
        }
    }
}

pub fn eligible(me: PlayerId, u: &UnitView) -> bool {
    u.owner == me
        && u.military
        && u.kind != UnitKind::Scout
        && !crate::data::is_aircraft(u.kind)
        && u.occupation_lock.is_none()
}

pub fn threat(v: &PlayerView, at: Hex) -> bool {
    v.units.iter().any(|u| {
        u.military
            && !u.owner.is_barbarian()
            && v.at_war(v.me, u.owner)
            && u.pos.distance(at) <= RADIUS
    })
}

/// A roster replacement applies only to its named city. An empty list cancels it.
pub fn edited(v: &PlayerView, orders: &[Order]) -> (Vec<Campaign>, Vec<OrderError>) {
    let mut groups = v
        .campaigns
        .iter()
        .filter(|g| g.stopped.is_none())
        .cloned()
        .collect::<Vec<_>>();
    let mut errors = Vec::new();
    for (index, o) in orders.iter().enumerate() {
        let Order::SetCampaign { city, members } = o else {
            continue;
        };
        let mut reject = |message: &str| {
            errors.push(OrderError {
                index,
                message: message.into(),
            })
        };
        if !v.rule_experiments.campaigns {
            reject("Campaigns are off");
            continue;
        }
        if members.is_empty() {
            groups.retain(|g| g.city != *city);
            continue;
        }
        let Some(c) = v.cities.iter().find(|c| c.id == *city) else {
            reject("Choose an explored city");
            continue;
        };
        let old = groups
            .iter()
            .position(|g| g.city == *city && g.owner == c.owner);
        if if c.owner == v.me {
            old.is_none() && !threat(v, c.pos)
        } else {
            !v.at_war(v.me, c.owner)
        } {
            reject("Choose a city of an enemy you are fighting or a threatened city you hold");
            continue;
        }
        if members.len() > MAX_MEMBERS
            || members.iter().enumerate().any(|(i, id)| {
                members[..i].contains(id)
                    || groups
                        .iter()
                        .any(|g| g.city != *city && g.members.contains(id))
                    || !v.units.iter().any(|u| u.id == *id && eligible(v.me, u))
            })
        {
            reject("Choose up to ten available combat units, each in one campaign");
            continue;
        }
        if let Some(i) = old {
            groups[i].members.clone_from(members);
        } else {
            groups.retain(|g| g.city != *city);
            groups.push(Campaign {
                city: *city,
                at: c.pos,
                name: c.name.clone(),
                owner: c.owner,
                members: members.clone(),
                lost: 0,
                quiet: 0,
                stalled: 0,
                distance: i32::MAX,
                resistance: i32::MAX,
                sighted: false,
                stopped: None,
                recovering: Vec::new(),
            });
        }
    }
    (groups, errors)
}
