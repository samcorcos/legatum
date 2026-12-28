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
    /// The viewer's own Food sales, when any goes differently from what the known roads say: they
    /// share one harvest, so then every open one is recorded.
    food_sent: BTreeMap<PlayerId, i32>,
    /// What each of `gpt_deals` pays, when a payer's project may lose Production to another city:
    /// the other side can't work that out, nor the payer if a road of its own is cut out of sight.
    gold: Option<Vec<i32>>,
    /// What the viewer's team sees at the start. A plan (a bought tile, a promoted unit) can see
    /// farther, and must not find a hidden unit on a road before the turn is played.
    seen: BitSet,
}

impl DealStart {
    /// The record, and whether the roads the viewer knows already tell all of it. `None` when the
    /// viewer has no running deals.
    fn measure(state: &GameState, viewer: PlayerId) -> Option<(Self, bool)> {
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
            let (mut got, mut sent) = (BTreeMap::new(), BTreeMap::new());
            for (from, to, n) in transfers {
                if to == viewer {
                    *got.entry(from).or_insert(0) += n;
                } else if from == viewer {
                    *sent.entry(to).or_insert(0) += n;
                }
            }
            (got, sent)
        };
        let (arriving, sent) = food(crate::food::effective_food_transfers(state));
        let (known_arriving, known_sent) =
            food(crate::food::effective_food_transfers_visible(state, viewer));
        let n = |sums: &BTreeMap<PlayerId, i32>, p: &PlayerId| sums.get(p).copied().unwrap_or(0);
        // A route the viewer can't explain is recorded even when both say 0: without the record
        // the whole contract would seem to leave by it.
        let differs = |p: &PlayerId| {
            let sells = |f: &crate::diplomacy::ActiveFoodDeal| f.from == viewer && f.to == *p;
            n(&sent, p) != n(&known_sent, p)
                || routes[p].open && !routes[p].known && d.food_deals.iter().any(sells)
        };
        let any = routes.keys().any(differs);
        let food_sent = routes
            .iter()
            .filter(|(p, route)| differs(p) || any && route.open)
            .map(|(p, _)| (*p, n(&sent, p)))
            .collect();
        let gold = (d.gpt_deals.iter())
            .filter(|g| g.turns_left > 0 && (g.from == viewer || g.to == viewer))
            .any(|g| crate::economy::may_export_a_project(state, g.from))
            .then(|| crate::economy::settled_gpt_transfers(state));
        let actual = Self {
            viewer,
            gold,
            routes,
            goods: goods(crate::resources::effective_resource_transfers(state)),
            food: arriving,
            food_sent,
            seen: crate::visibility::visible_tiles(state, state.team_of(viewer)),
        };
        let told = actual.routes.values().all(|r| r.open == r.known)
            && actual.goods
                == goods(crate::resources::effective_resource_transfers_visible(
                    state, viewer,
                ))
            && actual.food == known_arriving
            && actual.food_sent.is_empty()
            && actual.gold.is_none();
        Some((actual, told))
    }

    /// `state`, the start of a turn, carrying what `viewer`'s deals deliver in it, for a view of it:
    /// left as it is when the known roads tell the same.
    pub(crate) fn carried(state: &GameState, viewer: PlayerId) -> Cow<'_, GameState> {
        Self::carry(state, viewer, false)
    }

    /// The same for trying orders out, where what is seen must stay as it was at the start too.
    pub(crate) fn planned(state: &GameState, viewer: PlayerId) -> Cow<'_, GameState> {
        Self::carry(state, viewer, true)
    }

    fn carry(state: &GameState, viewer: PlayerId, always: bool) -> Cow<'_, GameState> {
        let carries = |d: &crate::diplomacy::DiplomacyState| d.deal_start.is_some();
        if state.diplomacy.as_ref().is_none_or(carries) {
            return Cow::Borrowed(state);
        }
        match Self::measure(state, viewer) {
            Some((start, told)) if always || !told => {
                let mut state = state.clone();
                if let Some(d) = state.diplomacy.as_mut() {
                    d.deal_start = Some(std::sync::Arc::new(start));
                }
                Cow::Owned(state)
            }
            _ => Cow::Borrowed(state),
        }
    }

    /// The record `state` carries for `viewer`, if any.
    pub(crate) fn of(state: &GameState, viewer: Option<PlayerId>) -> Option<&Self> {
        let d = state.diplomacy.as_ref()?;
        d.deal_start.as_deref().filter(|s| Some(s.viewer) == viewer)
    }

    /// Whether the viewer's deals with `partner` pass on `state`, a plan that started from here.
    /// `known` says whether the roads the viewer knows connect them now.
    pub(crate) fn passes(&self, state: &GameState, partner: PlayerId, known: bool) -> bool {
        match self.routes.get(&partner) {
            // Cut by something out of sight, and nothing planned can be known to go round it.
            Some(Route {
                open: false,
                known: true,
            }) => false,
            // Open though the known roads say not: it lasts while the viewer keeps a road city.
            // What the viewer remembers of the partner's cities can be out of date.
            Some(Route {
                open: true,
                known: false,
            }) if !known => {
                let sight = CommercialSight::new(state, Some(self.viewer));
                !state.at_war(self.viewer, partner)
                    && state.player(partner).alive
                    && state.cities_of(self.viewer).any(|c| {
                        state.map.index(c.pos).is_some_and(|i| {
                            state.map.is_road(c.pos) && sight.endpoint(state, c, i)
                        })
                    })
            }
            _ => known,
        }
    }

    pub(crate) fn seen(&self) -> &BitSet {
        &self.seen
    }

    /// Food sent to `to` at the start, when that is not what the known roads say.
    pub(crate) fn food_sent(&self, to: PlayerId) -> Option<i32> {
        self.food_sent.get(&to).copied()
    }

    pub(crate) fn food_sent_fixed(&self) -> Vec<PlayerId> {
        self.food_sent.keys().copied().collect()
    }

    pub(crate) fn gold(&self) -> Option<&[i32]> {
        self.gold.as_deref()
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
