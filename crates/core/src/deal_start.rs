//! What a player's own running deals deliver at the start of the turn.
//!
//! A party to a deal is told whether its goods, Food and Gold arrive (user, 2026-12-28), but never
//! what blocks the road, whose it is or where. So the true map is read once, on the state the turn
//! starts from, and the result is carried on the copy that the view or order validation works on.
//! A plan is then judged by that result and by the roads the player knows, never by the true map
//! again: otherwise trying orders out (razing one city, then another) would find the blocked road.
//!
//! Turn resolution and proposal checks never carry one, so they are unaffected.

use crate::bitset::BitSet;
use crate::resources::Resource;
use crate::roads::{self, CommercialSight};
use crate::state::GameState;
use crate::types::PlayerId;
use std::borrow::Cow;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Route {
    /// A road really carries the deals.
    open: bool,
    /// The roads the viewer knows seem to.
    known: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DealStart {
    viewer: PlayerId,
    routes: BTreeMap<PlayerId, Route>,
    goods: BTreeMap<(PlayerId, Resource), i32>,
    food: BTreeMap<PlayerId, i32>,
}

impl DealStart {
    /// `None` when the viewer has no running deals, or the roads they know already tell all of it.
    fn measure(state: &GameState, viewer: PlayerId) -> Option<Self> {
        let d = state.diplomacy.as_ref()?;
        let partners = crate::diplomacy::running_deal_partners(state, d, viewer);
        if partners.is_empty() {
            return None;
        }
        let (truth, known) = (
            CommercialSight::new(state, None),
            CommercialSight::new(state, Some(viewer)),
        );
        let link = |p, sight| roads::commercial_connected_with_sight(state, viewer, p, sight);
        let routes: BTreeMap<_, _> = partners
            .into_iter()
            .map(|p| {
                let (open, known) = (link(p, &truth), link(p, &known));
                (p, Route { open, known })
            })
            .collect();
        let goods = |transfers: Vec<(PlayerId, PlayerId, Resource, i32, u32)>| {
            let mut sum = BTreeMap::new();
            for (from, to, r, n, _) in transfers {
                if to == viewer {
                    *sum.entry((from, r)).or_insert(0) += n;
                }
            }
            sum
        };
        let food = |transfers: Vec<(PlayerId, PlayerId, i32)>| {
            let mut sum = BTreeMap::new();
            for (from, to, n) in transfers {
                if to == viewer {
                    *sum.entry(from).or_insert(0) += n;
                }
            }
            sum
        };
        let actual = Self {
            viewer,
            routes,
            goods: goods(crate::resources::effective_resource_transfers(state)),
            food: food(crate::food::effective_food_transfers(state)),
        };
        let told = actual.routes.values().all(|r| r.open == r.known)
            && actual.goods
                == goods(crate::resources::effective_resource_transfers_visible(
                    state, viewer,
                ))
            && actual.food == food(crate::food::effective_food_transfers_visible(state, viewer));
        (!told).then_some(actual)
    }

    /// `state`, the start of a turn, carrying what `viewer`'s deals deliver in it.
    pub(crate) fn carried(state: &GameState, viewer: PlayerId) -> Cow<'_, GameState> {
        let carries = |d: &crate::diplomacy::DiplomacyState| d.deal_start.is_some();
        if state.diplomacy.as_ref().is_none_or(carries) {
            return Cow::Borrowed(state);
        }
        match Self::measure(state, viewer) {
            Some(start) => {
                let mut state = state.clone();
                if let Some(d) = state.diplomacy.as_mut() {
                    d.deal_start = Some(std::sync::Arc::new(start));
                }
                Cow::Owned(state)
            }
            None => Cow::Borrowed(state),
        }
    }

    /// The record `state` carries for `viewer`, if any.
    pub(crate) fn of(state: &GameState, viewer: Option<PlayerId>) -> Option<&Self> {
        let d = state.diplomacy.as_ref()?;
        d.deal_start.as_deref().filter(|s| Some(s.viewer) == viewer)
    }

    /// Whether the viewer's deals with `partner` pass on `state`, a plan that started from here.
    /// `known` says whether the roads the viewer knows connect them now.
    pub(crate) fn passes(
        &self,
        state: &GameState,
        visible: Option<&BitSet>,
        partner: PlayerId,
        known: bool,
    ) -> bool {
        match self.routes.get(&partner) {
            // Cut by something out of sight, and nothing planned can be known to go round it.
            Some(Route {
                open: false,
                known: true,
            }) => false,
            // Open by a road the viewer has not seen: it lasts while both ends have a road city.
            Some(Route {
                open: true,
                known: false,
            }) if !known => {
                let sight = match visible {
                    Some(v) => CommercialSight::with_visible(state, self.viewer, v.clone()),
                    None => CommercialSight::new(state, Some(self.viewer)),
                };
                !state.at_war(self.viewer, partner)
                    && [self.viewer, partner].into_iter().all(|p| {
                        state.player(p).alive
                            && state.cities_of(p).any(|c| {
                                state.map.index(c.pos).is_some_and(|i| {
                                    state.map.is_road(c.pos) && sight.endpoint(state, c, i)
                                })
                            })
                    })
            }
            _ => known,
        }
    }

    /// Goods arriving from `from` at the start; `None` if its road was not open then.
    pub(crate) fn goods(&self, from: PlayerId, resource: Resource) -> Option<i32> {
        self.routes.get(&from).filter(|r| r.open)?;
        Some(self.goods.get(&(from, resource)).copied().unwrap_or(0))
    }

    /// Food arriving from `from` at the start; `None` if its road was not open then.
    pub(crate) fn food(&self, from: PlayerId) -> Option<i32> {
        self.routes.get(&from).filter(|r| r.open)?;
        Some(self.food.get(&from).copied().unwrap_or(0))
    }
}
