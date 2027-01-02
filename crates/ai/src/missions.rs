//! Mission decisions use only the engine's public slots, progress and city quotes.
use crate::analysis::{attack_power, defense_power};
use crate::investment::{Commission, commissioned_plan};
use crate::scripted::Planner;
use legatum_core::experiments::FactionRule;
use legatum_core::missions::{
    self, Deed, DeedProgress, DemandView, HOME_RANGE, MissionView, Place, Site, Slot, Status,
    TargetView, Terms,
};
use legatum_core::roads;
use legatum_core::view::{CityDetail, CityView, PlayerView, UnitView};
use legatum_core::{
    BuildingKind as B, CityId, Faction, Hex, ImprovementKind, IndustryProject, Order, PlayerId,
    ProductionItem as Item, Terrain, UnitKind, data,
};
use std::collections::BTreeSet;

/// City quotes predate mission orders. Check them last so a refused build cannot
/// change another city's budget or which orders Very Easy forgets.
pub(crate) fn drop_closed_mission_builds(view: &PlayerView, orders: &mut Vec<Order>) {
    let mut projected = None;
    orders.retain(|order| {
        if let Order::PursueMission {
            chapter,
            route,
            city,
            ..
        } = *order
        {
            let state = projected.get_or_insert_with(|| {
                missions::ProjectedMissions::from_view(view, view.faction_of(view.me))
            });
            // choose_missions only selects eligible hosts from the city's quotes.
            state.apply_order(chapter, route, city, |_, _| true);
        }
        let Some(state) = &projected else { return true };
        let (Order::SetProduction { city, item } | Order::BuyItem { city, item }) = *order else {
            return true;
        };
        let (Item::Building { building } | Item::Wonder { building, .. }) = item else {
            return true;
        };
        match building {
            B::YamRelayStation | B::ImperialDiwan | B::WallsOfConstantinople => {
                state.great_deed_open()
            }
            b if data::is_great_work(b) => state.wonder_allowed(city, b),
            _ => true,
        }
    });
}

pub(crate) fn goal_on(v: &PlayerView, rule: legatum_core::goals::GoalRule) -> bool {
    missions::great_deed_allowed(v, v.faction_of(v.me))
        && !legatum_core::goals::goal_switch(rule).is_some_and(|r| v.rule_experiments.rule_off(r))
}

fn slot(m: &MissionView) -> Slot {
    Slot {
        chapter: m.chapter,
        route: m.route,
    }
}

fn active(v: &PlayerView) -> impl Iterator<Item = (&MissionView, Deed, DeedProgress)> {
    v.missions
        .iter()
        .filter(|m| m.player == v.me && m.status == Status::Active)
        .flat_map(move |m| {
            slot(m)
                .mission(v.faction_of(v.me))
                .deeds
                .iter()
                .zip(&m.deeds)
                .map(move |(&d, &p)| (m, d, p))
        })
}

/// Every city our missions name and have not finished with.
fn named(v: &PlayerView) -> impl Iterator<Item = (&MissionView, &TargetView, Terms)> {
    active(v)
        .filter(|(_, _, p)| !p.done)
        .filter_map(|(m, d, _)| match d {
            Deed::Take { terms, cities, .. } => Some((m, terms, usize::from(cities))),
            _ => None,
        })
        .flat_map(|(m, terms, cities)| {
            // It names more than it needs. With enough taken, the rest are left alone.
            let taken = |t: &TargetView| t.done || t.taken.is_some();
            let enough = m.targets.iter().filter(|t| taken(t)).count() >= cities;
            m.targets
                .iter()
                .filter(move |t| !t.done && (!enough || t.taken.is_some()))
                .map(move |t| (m, t, terms))
        })
}

/// Whether a deed asks for a fight or a raid, which takes a War.
fn needs_war(d: Deed, faction: Faction) -> bool {
    d.fights_for(faction)
        || matches!(
            d,
            Deed::Raid(_) | Deed::Ring(_) | Deed::Encamp { .. } | Deed::Tribute(_)
        )
}

// Only land improvements can generate TilePillaged. A bare resource can
// deny supply, but occupying it earns no credit.
pub(crate) fn raid_target(imp: &legatum_core::view::TileImprovement) -> bool {
    !imp.pillaged
        && !matches!(
            imp.kind,
            ImprovementKind::Aquaculture | ImprovementKind::FishingBoats
        )
}

// A chapter can pay well before the usual endgame window for sacrificing
// units or sharing technology. Keep the action's own safety checks.
pub(crate) fn great_deed_finishes(v: &PlayerView) -> bool {
    active(v).any(|(m, d, p)| {
        d == Deed::GreatDeed && !p.done && m.deeds.iter().filter(|x| !x.done).count() == 1
    })
}

/// The VP of the mission under way that asks for our great deed.
pub(crate) fn great_deed_points(v: &PlayerView) -> u32 {
    active(v)
        .find(|(_, d, _)| *d == Deed::GreatDeed)
        .map_or(0, |(m, _, _)| slot(m).vp())
}

/// Whether a mission under way still waits for our great deed.
pub(crate) fn wants_great_deed(v: &PlayerView) -> bool {
    active(v).any(|(_, d, p)| d == Deed::GreatDeed && !p.done)
}

/// Whether any living member of `team` currently has an active mission containing a `Deed::Gift`
/// or `Deed::Subsidy` deed (`PlayerView::missions` publishes every rival's active mission slot). Sending an ordinary
/// coalition gift to such a team subtracts from its net progress.
pub(crate) fn team_has_active_gift_mission(v: &PlayerView, team: legatum_core::TeamId) -> bool {
    v.missions.iter().any(|m| {
        m.status == Status::Active
            && v.team_of(m.player) == team
            && v.players
                .iter()
                .find(|p| p.id == m.player && p.alive)
                .and_then(|p| Slot::new(m.chapter, m.route).map(|s| (p.faction, s)))
                .is_some_and(|(faction, s)| {
                    s.mission(faction)
                        .deeds
                        .iter()
                        .any(|d| matches!(d, Deed::Gift(_) | Deed::Subsidy(_)))
                })
    })
}

/// The wonder an unfinished mission of the viewer's asks for.
pub(crate) fn commission(v: &PlayerView) -> Option<Commission> {
    active(v).find_map(|(m, d, p)| match d {
        Deed::Wonder(which) if !p.done => m.city.map(|city| Commission {
            which,
            city,
            begun: true,
        }),
        _ => None,
    })
}

/// VP the owner of `c` has from missions that score only while it holds the city.
pub(crate) fn held_points(v: &PlayerView, c: &CityView) -> i32 {
    v.missions
        .iter()
        .filter(|m| {
            m.player == c.owner
                && m.city == Some(c.id)
                && m.status == Status::Scored
                && slot(m).held()
        })
        .map(|m| slot(m).vp() as i32)
        .sum()
}

/// Whether `p` has a mission that rivals can still take away.
pub(crate) fn holds_any(v: &PlayerView, p: PlayerId) -> bool {
    v.missions
        .iter()
        .any(|m| m.player == p && m.status == Status::Scored && slot(m).held())
}

/// A mission that could begin in a city now.
#[derive(Clone, Copy)]
struct Offer<'v> {
    slot: Slot,
    city: CityId,
    cost: i32,
    /// The rival cities it would name.
    names: &'v [TargetView],
}

impl Offer<'_> {
    /// Two begun in one turn may not name the same city: the second would be refused.
    fn clashes(&self, other: &Offer) -> bool {
        let named = |c| other.names.iter().any(|t| t.city == c);
        self.names.iter().any(|t| named(t.city))
    }
}

/// The best offers for `hands` more missions, one in each city. `under_way` are the ones that
/// go on.
fn best_offers<'v>(
    offers: &[Offer<'v>],
    under_way: &[Slot],
    hands: usize,
    value: impl Fn(Slot, i32, &[Slot]) -> i32,
) -> Vec<Offer<'v>> {
    let mut best = (0, Vec::new());
    if hands == 0 {
        return best.1;
    }
    for (i, a) in offers.iter().enumerate() {
        let first = value(a.slot, a.cost, under_way);
        if first > best.0 {
            best = (first, vec![*a]);
        }
        if hands < 2 {
            continue;
        }
        for b in offers.iter().skip(i + 1) {
            if a.slot == b.slot || a.city == b.city || a.clashes(b) {
                continue;
            }
            // The cheaper of a pair opens the next Age; the other is worth only its own VP.
            let (near, far) = if a.cost <= b.cost { (a, b) } else { (b, a) };
            let mut begun = under_way.to_vec();
            begun.push(near.slot);
            let total = value(near.slot, near.cost, under_way) + value(far.slot, far.cost, &begun);
            if total > best.0 {
                best = (total, vec![*near, *far]);
            }
        }
    }
    best.1
}

/// Which of our cities (by position in `Ctx::own_cities`) roads join now, and which pairs are
/// close enough for a Roadworks in either to join them.
pub(crate) struct RoadLinks {
    joined: Vec<Vec<bool>>,
    near: Vec<Vec<bool>>,
}

/// Land a road of ours counts on: nobody's, our team's, or land we may enter in peace.
fn road_land(v: &PlayerView, h: Hex) -> bool {
    let Some(tile) = v.tile(h) else { return false };
    tile.owner.is_none_or(|o| {
        v.same_team(v.me, o)
            || (!v.at_war(v.me, o) && v.passage_allowed(v.me, UnitKind::Settler, Some(o)))
    })
}

/// The fewest steps from one tile to others, reused from city to city.
struct Steps<'a> {
    map: &'a legatum_core::state::Map,
    /// By map index; `None` where not reached.
    count: Vec<Option<i32>>,
    /// The tiles reached, nearest first.
    reached: Vec<(Hex, usize)>,
}

impl<'a> Steps<'a> {
    fn new(map: &'a legatum_core::state::Map) -> Self {
        Self {
            map,
            count: vec![None; map.len()],
            reached: Vec::new(),
        }
    }

    /// Count the steps to every tile within `limit` of `from`, by `step`.
    fn walk(&mut self, from: Hex, limit: i32, step: impl Fn(Hex, Hex) -> bool) {
        for (_, i) in self.reached.drain(..) {
            self.count[i] = None;
        }
        let Some(start) = self.map.index(from) else {
            return;
        };
        self.count[start] = Some(0);
        self.reached.push((from, start));
        let mut next = 0;
        while let Some(&(h, i)) = self.reached.get(next) {
            next += 1;
            let n = self.count[i].unwrap_or(0);
            if n >= limit {
                break;
            }
            for to in h.neighbors() {
                if let Some(j) = self.map.index(to)
                    && self.count[j].is_none()
                    && step(h, to)
                {
                    self.count[j] = Some(n + 1);
                    self.reached.push((to, j));
                }
            }
        }
    }

    fn to(&self, h: Hex) -> Option<i32> {
        self.count[self.map.index(h)?]
    }
}

fn building(b: B) -> Item {
    Item::Building { building: b }
}

fn required(d: Deed, c: &CityView) -> Option<Item> {
    Some(match d {
        Deed::Build(b) => building(b),
        Deed::Fortify(_) => building(if c.walls { B::UpgradeWalls } else { B::Walls }),
        Deed::Road | Deed::Link(_) => building(B::Roadworks),
        Deed::Work(project, _) => Item::Project { project },
        Deed::Found(_) => Item::Unit {
            unit: UnitKind::Settler,
        },
        _ => return None,
    })
}

fn fits(v: &PlayerView, h: Hex, s: Site) -> bool {
    let terrain = |p| v.tile(p).and_then(|t| t.terrain);
    match s {
        Site::Capital | Site::Conquered => false,
        Site::Provincial | Site::Small(_) => true,
        Site::Distant(n) => v
            .cities
            .iter()
            .find(|c| Some(c.id) == legatum_core::missions::home_in_view(v))
            .is_some_and(|home| home.pos.distance(h) >= n),
        Site::Frontier(n) => h.within_iter(n).any(|p| {
            v.tile(p)
                .and_then(|t| t.owner)
                .is_some_and(|o| !o.is_barbarian() && !v.same_team(v.me, o))
        }),
        Site::River => v.tile(h).is_some_and(|t| t.has_river()),
        Site::Coastal => h
            .within_iter(1)
            .any(|p| matches!(terrain(p), Some(Terrain::Coast | Terrain::Ocean))),
        Site::Highland => h
            .within_iter(1)
            .any(|p| matches!(terrain(p), Some(Terrain::Hills | Terrain::Mountains))),
    }
}

impl Planner<'_> {
    pub(crate) fn plays_missions(&self) -> bool {
        !self.view().missions.is_empty()
    }

    // Keep just one candidate for the existing founder and combat advisers.
    // Once a veteran qualifies, leave the rest of the army to its other jobs.
    pub(crate) fn colonia_student(&self) -> Option<legatum_core::UnitId> {
        let v = self.view();
        if !self.plays_missions()
            || !v
                .players
                .iter()
                .any(|q| q.id == v.me && q.rule() == legatum_core::goals::GoalRule::Colonia)
            || !v.missions.iter().any(|m| {
                m.player == v.me
                    && matches!(m.status, Status::Available | Status::Active | Status::Lost)
                    && slot(m)
                        .mission(self.faction)
                        .deeds
                        .contains(&Deed::GreatDeed)
            })
        {
            return None;
        }
        self.ctx
            .own_units
            .iter()
            .filter(|u| data::unit_class(u.kind) == Some(legatum_core::UnitClass::Melee))
            .max_by_key(|u| (u.level, u.xp, std::cmp::Reverse(u.id)))
            .filter(|u| u.level < legatum_core::goals::COLONIA_LEVEL)
            .map(|u| u.id)
    }

    pub(crate) fn mission_need(&self, test: impl Fn(Deed) -> bool) -> i32 {
        if !self.plays_missions() {
            return 0;
        }
        active(self.view())
            .filter(|(_, d, p)| !p.done && test(*d))
            .map(|(_, _, p)| (p.need - p.have).max(0))
            .max()
            .unwrap_or(0)
    }

    /// The unit of this class and of our era or later that `tech` unlocks, if we have or soon get what it costs.
    fn muster_unit(
        &self,
        tech: legatum_core::TechId,
        class: legatum_core::types::UnitClass,
    ) -> Option<UnitKind> {
        let v = self.view();
        let stock = self.stock_left();
        UnitKind::ALL.into_iter().find(|&u| {
            data::unit_stats(u).requires == Some(tech)
                && missions::qualifies_for_muster(u, class, v.era_of(v.me))
                && crate::supply::item_needs(v, Item::Unit { unit: u })
                    .into_iter()
                    .all(|cost| stock.free_soon(cost.kind) >= cost.amount)
        })
    }

    /// Whether a mission under way waits for troops that only `tech` lets us train.
    pub(crate) fn mission_wants_unit_tech(&self, tech: legatum_core::TechId) -> bool {
        self.plays_missions()
            && active(self.view()).any(|(m, d, p)| {
                let Deed::Muster { class, .. } = d else {
                    return false;
                };
                let host = self.ctx.own_cities.iter().find(|c| Some(c.id) == m.city);
                let trains = host.and_then(|c| c.detail.as_ref()).is_some_and(|detail| {
                    detail.options.iter().any(|o| {
                        matches!(o.item, Item::Unit { unit } if missions::qualifies_for_muster(unit, class, self.view().era_of(self.view().me)))
                            && o.resource_blocker.is_none()
                    })
                });
                !p.done && !trains && self.muster_unit(tech, class).is_some()
            })
    }

    /// `(slot_key, remaining_gold)` of our active unfinished `Deed::Gift` mission with the
    /// largest remaining gift need, or `None` when no `Deed::Gift` deed currently needs Gold.
    pub(crate) fn active_gift_mission(&self) -> Option<(u8, i32)> {
        if !self.plays_missions() {
            return None;
        }
        active(self.view())
            .filter(|(_, d, p)| !p.done && matches!(d, Deed::Gift(_)))
            .map(|(m, _, p)| (slot(m).key(), (p.need - p.have).max(0)))
            .filter(|(_, need)| *need > 0)
            .max_by_key(|&(key, need)| (need, std::cmp::Reverse(key)))
    }

    pub(crate) fn held_points(&self, c: &CityView) -> i32 {
        held_points(self.view(), c)
    }

    /// `(VP a capture of the city gives us, VP it takes from its owner)`, from missions alone.
    /// One of our own finished missions scores again when we retake its city.
    pub(crate) fn mission_capture_swing(&self, c: &CityView) -> (i32, i32) {
        let v = self.view();
        if v.same_team(v.me, c.owner) {
            return (0, 0);
        }
        let regained = v
            .missions
            .iter()
            .filter(|m| {
                m.player == v.me
                    && m.status == Status::Lost
                    && m.city == Some(c.id)
                    && slot(m).held()
                    && !self.sacks_city(c)
                    && !self.frees_city(c)
            })
            .map(|m| slot(m).vp() as i32)
            .sum();
        (regained, held_points(v, c))
    }

    /// The same as a campaign value: 50 for each VP taken away, 100 for each one regained.
    pub(crate) fn mission_denial_value(&self, c: &CityView) -> i32 {
        let (own, denied) = self.mission_capture_swing(c);
        100 * own + 50 * denied
    }

    /// The VP that finishing `b` in `c` scores at once: it is the last thing a mission there
    /// still needs.
    pub(crate) fn mission_finished_by(&self, c: &CityView, b: B) -> u32 {
        if !self.plays_missions() {
            return 0;
        }
        let v = self.view();
        v.missions
            .iter()
            .filter(|m| m.player == v.me && m.status == Status::Active && m.city == Some(c.id))
            .filter(|m| {
                let deeds = slot(m).mission(self.faction).deeds;
                let mut left = deeds
                    .iter()
                    .zip(&m.deeds)
                    .filter(|(_, p)| !p.done)
                    .peekable();
                left.peek().is_some()
                    && left.all(|(d, p)| match *d {
                        Deed::Build(want) => want == b,
                        Deed::Wonder(which) => {
                            data::is_great_work(b) && which.is_none_or(|w| w == b)
                        }
                        Deed::Fortify(_) => {
                            p.need - p.have == 1 && matches!(b, B::Walls | B::UpgradeWalls)
                        }
                        Deed::GreatDeed => self.building_completes_goal(c, b),
                        _ => false,
                    })
            })
            .map(|m| slot(m).vp())
            .sum()
    }

    pub(crate) fn mission_site(&self, h: Hex) -> i32 {
        if !self.plays_missions() {
            return 0;
        }
        let v = self.view();
        v.missions
            .iter()
            .filter(|m| {
                m.player == v.me
                    && matches!(m.status, Status::Available | Status::Lost)
                    && !m.cities.iter().any(|c| c.blocker.is_none())
            })
            .map(slot)
            .filter(|s| {
                s.mission(self.faction)
                    .site
                    .iter()
                    .all(|&site| fits(v, h, site))
            })
            .map(|s| 24 * s.vp() as i32)
            .max()
            .unwrap_or(0)
    }

    /// Turns until our army can have done what `terms` ask with the cities still to take.
    fn take_turns(&self, targets: &[TargetView], cities: u8, terms: Terms) -> Option<i32> {
        // Nothing is ever named in place of a name that drops off.
        if targets.len() < usize::from(cities) {
            return None;
        }
        let taken = targets
            .iter()
            .filter(|t| t.done || t.taken.is_some())
            .count();
        let mut each = Vec::new();
        let siege = self.campaigns.active.as_ref().map(|c| c.target);
        for t in targets.iter().filter(|t| !t.done && t.taken.is_none()) {
            // The army is on its way already, and a capture counts only once the mission runs.
            if siege == Some(t.city) && self.mission_way(t.way.is_some(), t.city) {
                each.push(SIEGE_TURNS);
                continue;
            }
            each.push(self.assault_turns(t.owner, t.way.as_ref()));
        }
        // The easiest of those it names.
        each.sort_unstable();
        let turns: i32 = each
            .iter()
            .take(usize::from(cities).saturating_sub(taken))
            .sum();
        Some(
            turns
                + match terms {
                    Terms::Taken => 0,
                    Terms::Hold(n) => n as i32,
                    Terms::Keep | Terms::Return | Terms::Triumph => PEACE_TURNS,
                },
        )
    }

    /// Turns until our army can have taken a city of `owner`'s that lies at the end of `way`.
    fn assault_turns(&self, owner: PlayerId, way: Option<&missions::Way>) -> i32 {
        let v = self.view();
        let moves = data::unit_stats_for(self.faction, UnitKind::Spearman)
            .moves
            .max(1);
        // With no way there now the mission waits for one: a treaty, or somebody else's War.
        let march = way.map_or(CUT_OFF_TURNS, |w| (w.cost as i32 + moves - 1) / moves);
        let team = v.team_of(owner);
        let start = if v.teams_at_war(v.team, team) { 5 } else { 25 };
        let ours = self.war_side_strength(v.team, team, true);
        let ratio = ours * 100 / self.war_side_strength(team, v.team, false).max(1);
        let odds = match ratio {
            150.. => 0,
            100.. => 10,
            60.. => 30,
            _ => 70,
        };
        8 + march + start + odds
    }

    /// Whether our army can get to `city` for a mission: there is a way, or it stands before it.
    fn mission_way(&self, way: bool, city: CityId) -> bool {
        let v = self.view();
        way || (v.cities.iter().find(|c| c.id == city)).is_some_and(|c| {
            let near = |u: &&&UnitView| u.military && u.pos.distance(c.pos) <= 2;
            self.ctx.own_units.iter().filter(near).count() > 1
        })
    }

    /// Whether our army can get to `city` and give it back for the payment `d`. Whoever takes
    /// Constantinople ends the empire that was to pay (`targets::returnable`).
    fn pays_back(&self, d: &DemandView, city: CityId) -> bool {
        let v = self.view();
        let ends_payer = v.faction_of(d.payer) == Faction::Byzantium
            && self.rule_on(FactionRule::ByzantiumCollapse)
            && v.cities.iter().any(|c| c.id == city && c.is_capital);
        !ends_payer && self.mission_way(d.reach.contains(&city), city)
    }

    /// The payments our missions under way still ask for.
    fn demands(&self) -> impl Iterator<Item = (&MissionView, &DemandView)> {
        let v = self.view();
        v.missions
            .iter()
            .filter(|m| m.player == v.me && m.status == Status::Active)
            .filter_map(|m| Some((m, m.demand.as_ref().filter(|d| !d.done)?)))
    }

    /// Turns until the payer has signed, or None if the army can take nothing from it.
    fn payment_turns(&self, demand: Option<&DemandView>) -> Option<i32> {
        let d = demand?;
        if d.done {
            return Some(0);
        }
        if self.wins_payment(d) {
            return Some(PEACE_TURNS);
        }
        let siege = self.campaigns.active.as_ref().map(|c| c.target);
        let owned = |id: CityId| {
            let v = self.view();
            v.cities.iter().any(|c| c.id == id && c.owner == d.payer)
        };
        let near = siege.is_some_and(|c| owned(c) && self.pays_back(d, c));
        let take = if near {
            SIEGE_TURNS
        } else {
            self.assault_turns(d.payer, d.way.as_ref())
        };
        Some(take + PEACE_TURNS)
    }

    /// Whether the army has done its part for this payment: it fought, and what it took is worth
    /// enough to the payer.
    pub(crate) fn wins_payment(&self, d: &DemandView) -> bool {
        let v = self.view();
        d.fought
            && !d.taken.is_empty()
            && (self.can_impose(v.team_of(d.payer)) || self.worth_the_payment(d))
    }

    /// Whether Peace with `enemy` could finish a mission that asks it for a payment.
    pub(crate) fn mission_collects(&self, enemy: legatum_core::TeamId) -> bool {
        let v = self.view();
        self.demands()
            .any(|(_, d)| v.team_of(d.payer) == enemy && self.wins_payment(d))
    }

    /// Whether a mission asks `payer` for `resource`.
    pub(crate) fn mission_wants(
        &self,
        payer: PlayerId,
        resource: legatum_core::resources::Resource,
    ) -> bool {
        self.demands().any(|(_, d)| {
            d.payer == payer && d.ask.resource.is_some_and(|t| t.resource == resource)
        })
    }

    /// Whether a Peace that keeps `cities` and brings `pay` counts for a mission that asks for a
    /// payment, by the rule that scores it (`demand::counts_for`).
    pub(crate) fn finishes_mission(
        &self,
        cities: &BTreeSet<CityId>,
        pay: &legatum_core::concessions::Concession,
    ) -> bool {
        let v = self.view();
        if pay.recipient != v.me || self.demands().next().is_none() {
            return false;
        }
        let returned: Vec<CityId> = (v.cities.iter())
            .filter(|c| c.owner == v.me && c.occupied_from == Some(pay.payer))
            .map(|c| c.id)
            .filter(|c| !cities.contains(c))
            .collect();
        let counts = missions::demand::counts_for(&missions::demand::waits(v, pay), &returned);
        self.demands().any(|(m, _)| counts == Some(slot(m)))
    }

    /// The teams a rival's mission asks for a payment from us, and those ours asks.
    pub(crate) fn mission_payers(&self) -> BTreeSet<legatum_core::TeamId> {
        let v = self.view();
        let open = |m: &&MissionView| m.status == Status::Active;
        v.missions
            .iter()
            .filter(open)
            .filter_map(|m| Some((m.player, m.demand.as_ref().filter(|d| !d.done)?.payer)))
            .filter_map(
                |(by, payer)| match (v.same_team(v.me, by), v.same_team(v.me, payer)) {
                    (true, false) => Some(v.team_of(payer)),
                    (false, true) => Some(v.team_of(by)),
                    _ => None,
                },
            )
            .collect()
    }

    /// Our cities that a rival's mission names, with that rival's team. Such a name is public, so
    /// a city gets a garrison and Walls before the army comes.
    pub(crate) fn named_by_rivals(&self) -> Vec<(CityId, legatum_core::TeamId)> {
        let v = self.view();
        v.missions
            .iter()
            .filter(|m| m.status == Status::Active && !v.same_team(v.me, m.player))
            .flat_map(|m| {
                m.targets
                    .iter()
                    .filter(|t| v.same_team(v.me, t.owner))
                    .map(|t| (t.city, v.team_of(m.player)))
            })
            .collect()
    }

    pub(crate) fn is_named_by_rival(&self, city: CityId) -> bool {
        self.named_by_rivals().iter().any(|(c, _)| *c == city)
    }

    /// Whether a mission waits only for Peace with `other`: a city it took is to be kept, given
    /// back, or left behind for the march home.
    pub(crate) fn mission_settles(&self, other: legatum_core::TeamId) -> bool {
        let v = self.view();
        let mut any = false;
        for (_, t, terms) in named(v).filter(|(_, t, _)| v.team_of(t.owner) == other) {
            if t.taken.is_none() || !matches!(terms, Terms::Keep | Terms::Return | Terms::Triumph) {
                return false;
            }
            any = true;
        }
        // A payment is worth waiting for, unless an older mission takes the credit for this Peace.
        let waits = |d: &DemandView| v.team_of(d.payer) == other && d.claimed.is_empty();
        any && !self.demands().any(|(_, d)| waits(d))
    }

    /// A named homecoming needs this city to survive. Its garrison is already
    /// held in place by the occupation lock.
    pub(crate) fn burn_for_mission(&self, city: &CityView) -> bool {
        city.raze_progress.is_some()
            && !named(self.view()).any(|(_, t, _)| t.city == city.id)
            && self.mission_need(|d| matches!(d, Deed::Raze(_))) > 0
    }

    /// A fire already under way would be extinguished by this Peace. Once the
    /// city is gone the army can sign, even if it still needs other fires.
    pub(crate) fn mission_fire(&self, other: legatum_core::TeamId) -> bool {
        let v = self.view();
        v.cities.iter().any(|c| {
            c.razing
                && c.occupied_from.is_some_and(|p| v.team_of(p) == other)
                && self.burn_for_mission(c)
        })
    }

    pub(crate) fn bringing_home(&self, city: CityId) -> bool {
        named(self.view())
            .any(|(_, t, terms)| t.city == city && terms == Terms::Triumph && t.taken.is_some())
    }

    /// Whether Peace with `other` now would cost a mission a city it is holding.
    pub(crate) fn mission_holds_out(&self, other: legatum_core::TeamId) -> bool {
        let v = self.view();
        self.mission_fire(other)
            || named(v).any(|(_, t, terms)| {
                v.team_of(t.owner) == other && t.taken.is_some() && matches!(terms, Terms::Hold(_))
            })
    }

    /// Whether a mission asks us to give `city` back. One that asks for a payment needs only one city
    /// back, so `finishes_mission` counts there.
    pub(crate) fn mission_returns(&self, city: CityId) -> bool {
        named(self.view())
            .any(|(_, t, terms)| t.city == city && t.taken.is_some() && terms == Terms::Return)
    }

    /// Whether a mission asks us to keep `city`.
    pub(crate) fn mission_keeps(&self, city: CityId) -> bool {
        named(self.view())
            .any(|(_, t, terms)| t.city == city && t.taken.is_some() && terms == Terms::Keep)
    }

    /// The Gold a mission under way wants from a Peace. The whole of it, as the card says: what
    /// is still missing is private, and an offer would give it away.
    pub(crate) fn mission_tribute(&self) -> i32 {
        if !self.plays_missions() {
            return 0;
        }
        active(self.view())
            .filter(|(_, d, p)| !p.done && matches!(d, Deed::Tribute(_)))
            .map(|(_, _, p)| p.need)
            .max()
            .unwrap_or(0)
    }

    /// Whether giving Gold to `team` counts for a `Subsidy`: it is at War, and we are at Peace
    /// with it and with its enemy.
    pub(crate) fn subsidized(&self, team: legatum_core::TeamId) -> bool {
        let v = self.view();
        !v.teams_at_war(v.team, team)
            && v.players.iter().any(|q| {
                q.alive
                    && !q.id.is_barbarian()
                    && q.team != v.team
                    && v.teams_at_war(team, q.team)
                    && !v.teams_at_war(v.team, q.team)
            })
    }

    // Serial production competes for the queue. Passive counters run concurrently.
    fn mission_cost(
        &self,
        c: &CityView,
        s: Slot,
        progress: &[DeedProgress],
        targets: &[TargetView],
        demand: Option<&DemandView>,
    ) -> Option<i32> {
        let v = self.view();
        let detail = c.detail.as_ref()?;
        let rivals = v
            .players
            .iter()
            .filter(|p| p.alive && p.team != v.team && !p.id.is_barbarian())
            .map(|p| p.team)
            .collect::<BTreeSet<_>>()
            .len() as i32;
        let rate = detail.yields.total.production.max(1);
        // An Egyptian city stores Food only on its Grow project, so while it builds it shows no
        // turns; what it grows for, it cannot build in the meantime.
        let egypt = self.faction == legatum_core::Faction::Egypt;
        let growth = |citizens: i32| {
            let next = detail
                .turns_to_grow
                .unwrap_or(if egypt { 10 } else { 20 })
                .max(1);
            next + next.max(8) * (citizens - 1)
        };
        let mut production = 0;
        let mut wait = 0;
        let mut work = 0;

        for (&d, p) in s
            .mission(self.faction)
            .deeds
            .iter()
            .zip(progress)
            .filter(|(_, p)| !p.done)
        {
            let n = (p.need - p.have).max(0);
            let quote = |item| detail.options.iter().find(|o| o.item == item);
            let delay = match d {
                Deed::Friends(_) if p.need > rivals => return None,
                Deed::Gift(_)
                | Deed::Subsidy(_)
                | Deed::Tribute(_)
                | Deed::Abroad { .. }
                | Deed::Raid(_)
                | Deed::Encamp { .. }
                | Deed::Rout { .. }
                    if rivals == 0 =>
                {
                    return None;
                }
                Deed::Gift(_) | Deed::Subsidy(_) | Deed::Tribute(_)
                    if !v.diplomacy.deals
                        || !v.players.iter().any(|p| {
                            p.alive
                                && p.team != v.team
                                && !data::no_gold_rules(
                                    v.rule_experiments.faction_rules_off,
                                    p.faction,
                                )
                        }) =>
                {
                    return None;
                }
                Deed::Gift(_) | Deed::Subsidy(_) | Deed::Tribute(_) | Deed::Treasury(_)
                    if self.no_gold() =>
                {
                    return None;
                }
                Deed::Found(_) if self.needs_settler() && self.count_good_sites(1) == 0 => {
                    return None;
                }
                Deed::GreatDeed
                    if legatum_core::goals::goal_switch(legatum_core::goals::default_rule(
                        self.faction,
                    ))
                    .is_some_and(|r| v.rule_experiments.rule_off(r)) =>
                {
                    return None;
                }
                // Research, supporting buildings and the wonder itself, by the plan that will
                // build it. Danger is priced below, for the whole mission.
                Deed::Wonder(which) => {
                    let quiet = vec![0; self.ctx.own_cities.len()];
                    let begun = commission(v).is_some_and(|w| w.city == c.id);
                    let plan = commissioned_plan(
                        &self.ctx,
                        &quiet,
                        Commission {
                            which,
                            city: c.id,
                            begun,
                        },
                    )?;
                    let stored = detail
                        .options
                        .iter()
                        .filter(|o| data::is_great_work_item(o.item))
                        .map(|o| o.production_stored)
                        .max()
                        .unwrap_or(0);
                    production += (data::building_stats(plan.building).cost - stored).max(0);
                    plan.turns
                }
                Deed::Raze(_) => {
                    // Start only with an occupation or an army already in striking distance.
                    // Estimate what survives capture from the last population we saw.
                    if v.diplomacy.legacy {
                        return None;
                    }
                    let mut held = 0;
                    let mut nearby = Vec::new();
                    for city in &v.cities {
                        if city.original_capital
                            || city
                                .founder
                                .is_some_and(|p| !p.is_barbarian() && v.same_team(p, v.me))
                            || named(v).any(|(_, t, _)| t.city == city.id)
                        {
                            continue;
                        }
                        let legal = city.occupied_from.unwrap_or(city.owner);
                        if legal.is_barbarian() || !v.teams_at_war(v.team, v.team_of(legal)) {
                            continue;
                        }
                        if city.owner == v.me {
                            held += city
                                .raze_progress
                                .map_or(city.population, |(_, total)| total as i32);
                        } else if city.owner == legal && self.mission_way(false, city.id) {
                            nearby.push((city.population / 2).max(1));
                        }
                    }
                    if held == 0 && nearby.is_empty() {
                        return None;
                    }
                    nearby.sort_unstable_by(|a, b| b.cmp(a));
                    let mut turns = n;
                    for size in nearby {
                        if held >= n {
                            break;
                        }
                        held += size;
                        turns += SIEGE_TURNS;
                    }
                    if held < n
                        && !v
                            .missions
                            .iter()
                            .any(|m| m.player == v.me && slot(m) == s && m.status == Status::Active)
                    {
                        return None;
                    }
                    turns
                }
                Deed::Take { cities, terms, .. } => self.take_turns(targets, cities, terms)?,
                Deed::Concession(_) => self.payment_turns(demand)?,
                // It closes round the city the army marches to anyway.
                Deed::Ring(_) => 4,
                Deed::Rout { place, .. } => {
                    let war = !self.active_war_teams().is_empty();
                    let near = |r: i32| {
                        self.ctx
                            .enemy_units
                            .iter()
                            .filter(|u| {
                                u.military && !u.owner.is_barbarian() && u.pos.distance(c.pos) <= r
                            })
                            .count() as i32
                    };
                    // Who fights at home waits for the enemy to come.
                    let come = match place {
                        Place::Home if near(HOME_RANGE + 2) > 0 => 0,
                        Place::Home if fits(v, c.pos, Site::Frontier(6)) => 15,
                        Place::Home => 45,
                        Place::Anywhere | Place::TheirLand => 0,
                    };
                    6 * n + come + if war { 5 } else { 30 }
                }
                Deed::Raid(_) | Deed::Encamp { .. } => {
                    if !v
                        .cities
                        .iter()
                        .any(|o| !o.owner.is_barbarian() && !v.same_team(o.owner, v.me))
                    {
                        return None;
                    }
                    let each = if matches!(d, Deed::Raid(_)) { 6 } else { 2 };
                    each * n
                        + if self.active_war_teams().is_empty() {
                            40
                        } else {
                            10
                        }
                }
                Deed::Tribute(_) => {
                    if self.active_war_teams().is_empty() {
                        55
                    } else {
                        25
                    }
                }
                Deed::Subsidy(_) => {
                    n / v.economy.gold_per_turn.total.max(3)
                        + if v.players.iter().any(|q| q.alive && self.subsidized(q.team)) {
                            0
                        } else {
                            20
                        }
                }
                Deed::Buy(_) => Some(self.purchase_turns(n)).filter(|t| *t < i32::MAX)?,
                Deed::Voyage(tiles) => 2 * tiles + 4,
                Deed::Tour(stops) => {
                    if self.ctx.own_cities.len() as i32 <= stops {
                        return None;
                    }
                    8 * n
                }
                Deed::Treasury(_) => {
                    // Gold spent since has to be earned again.
                    let saved = p.saved.unwrap_or(p.have);
                    (p.need - saved).max(0) / v.economy.gold_per_turn.total.max(3)
                }
                Deed::Gift(_) => n / v.economy.gold_per_turn.total.max(3),
                // Each citizen needs more Food than the last, and the first may be nearly fed.
                Deed::Grow(_) => growth(n),
                Deed::Work(..) => {
                    work += n;
                    0
                }
                Deed::Muster { class, .. } => {
                    let ready = detail
                        .options
                        .iter()
                        .filter(|o| {
                            matches!(o.item,Item::Unit{unit} if missions::qualifies_for_muster(unit, class, v.era_of(v.me)))
                                && o.resource_blocker.is_none()
                        })
                        .map(|o| o.cost)
                        .min();
                    let (cost, study) = match ready {
                        Some(cost) => (cost, 0),
                        // The technology for this era's unit comes first.
                        None => v
                            .research
                            .available
                            .iter()
                            .filter_map(|t| {
                                let unit = self.muster_unit(t.tech, class)?;
                                Some((data::unit_stats(unit).cost, t.turns.unwrap_or(20)))
                            })
                            .min_by_key(|&(_, turns)| turns)?,
                    };
                    // The army needs new troops anyway, so they are not all a cost.
                    production += cost * n / 2;
                    study
                }
                Deed::Improve(kind, _) => {
                    let mut prices:Vec<_>=detail.options.iter()
                        .filter(|o| matches!(o.item, Item::Improvement{improvement,..} if improvement==kind))
                        .map(|o|o.cost-o.production_stored).collect();
                    prices.sort();
                    let open = prices.len().min(n as usize);
                    if open == 0 && p.have == 0 {
                        return None;
                    }
                    production += prices[..open].iter().sum::<i32>();
                    // The rest wait for the borders to grow.
                    15 * (n - open as i32)
                }
                Deed::Garrison { units, .. } | Deed::Abroad { units, .. } => {
                    n + 3 * (units - p.now.map_or(0, |x| x.0)).max(0)
                }
                Deed::Veterans { level, units } => {
                    if self
                        .ctx
                        .own_units
                        .iter()
                        .filter(|u| u.military && u.level >= level)
                        .count()
                        < units as usize
                    {
                        25
                    } else {
                        5
                    }
                }
                Deed::Peace(_) => match self.active_war_teams().len() as i32 {
                    0 => n,
                    wars => n + 30 + 10 * wars,
                },
                Deed::Friends(_) => n * 10,

                // One hire at a camp (`legatum_core::hire`).
                Deed::GreatDeed if v.hire.is_some() => 2,
                Deed::GreatDeed => crate::goal_sparta_wild::retire_turns(v, |id| {
                    self.unit_protected_by_allocation(id)
                })
                .unwrap_or(20),
                Deed::Road | Deed::Link(_) => {
                    let hubs = self.road_hubs(c, d)?;
                    let cost = quote(building(B::Roadworks))
                        .map(|o| o.cost - o.production_stored)
                        .unwrap_or(data::ROADWORKS_COST);
                    // Each city builds its own, at the same time.
                    if hubs.contains(&c.id) {
                        production += cost.max(0);
                    }
                    let away = hubs
                        .iter()
                        .filter(|h| **h != c.id)
                        .filter_map(|h| {
                            let o = self.ctx.own_cities.iter().find(|o| o.id == *h)?;
                            let rate = o.detail.as_ref()?.yields.total.production.max(1);
                            Some(cost.max(0) / rate + 5)
                        })
                        .max();
                    away.unwrap_or(2)
                }
                Deed::Build(_) | Deed::Fortify(_) | Deed::Found(_) => {
                    let item = required(d, c)?;
                    if let Some(o) = quote(item) {
                        production += (o.cost - o.production_stored).max(0)
                            * if matches!(d, Deed::Fortify(_) | Deed::Found(_)) {
                                n
                            } else {
                                1
                            };
                        o.turns.max(0)
                    } else {
                        // A locked upgrade also costs every missing predecessor.
                        let mut delay = 15;
                        if let Item::Building { building: b } = item {
                            let mut step = Some(b);
                            while let Some(k) =
                                step.filter(|k| !data::has_building(&detail.buildings, *k))
                            {
                                production += v
                                    .rule_experiments
                                    .base_production_cost(self.faction, building(k));
                                step = data::building_predecessor(k);
                            }
                            let short =
                                v.rule_experiments.building_min_population(b) - c.population;
                            if short > 0 {
                                delay = delay.max(growth(short));
                            }
                        }
                        delay
                    }
                }
            };
            // With no partner, the earliest treaty can still be refused.
            // Price another negotiation window against self-sufficient routes.
            let access = if matches!(d, Deed::Friends(_) | Deed::Abroad { .. })
                && !v.players.iter().any(|q| q.alive && self.partner(q.id))
            {
                30
            } else {
                0
            };
            wait = wait.max(delay + access);
        }
        let danger = self
            .ctx
            .enemy_units
            .iter()
            .filter(|u| u.military && u.pos.distance(c.pos) <= 4)
            .count() as i32;
        if danger > 0 && c.hp * 2 < c.max_hp {
            return None;
        }
        let risk = danger * if s.held() { 10 } else { 3 };
        let displaced = if detail
            .producing
            .is_some_and(|i| !matches!(i, Item::Project { .. }))
        {
            detail.turns_to_complete.unwrap_or(0).clamp(0, 8)
        } else {
            0
        };
        Some(
            1 + risk
                + wait.max(displaced + work + (production + rate - 1) / rate)
                + (production + work * rate) / 40,
        )
    }

    fn road_links(&self) -> &RoadLinks {
        self.road_links.get_or_init(|| {
            let v = self.view();
            let map = v.tiles.terrain_map(v.width, v.height);
            let range = data::roadworks_range_rules(
                v.rule_experiments.faction_rules_off,
                self.faction,
                v.research.known.contains(&legatum_core::TechId::Railways),
            );
            let own = &self.ctx.own_cities;
            let land = |h: Hex| {
                map.get(h).is_some_and(|t| {
                    !matches!(t.terrain, Terrain::Coast | Terrain::Ocean)
                        && (t.terrain != Terrain::Mountains
                            || self.faction == legatum_core::Faction::Switzerland)
                })
            };
            let n = own.len();
            let mut links = RoadLinks {
                joined: vec![vec![false; n]; n],
                near: vec![vec![false; n]; n],
            };
            // Roadworks that stand and have not joined two cities never will.
            let unbuilt: Vec<bool> = (0..n).map(|i| !self.has_roadworks(i)).collect();
            let mut walked = Steps::new(map);
            for a in 0..n {
                let from = own[a].pos;
                walked.walk(from, i32::MAX, |x, y| {
                    roads::linked(map, x, y) && road_land(v, y)
                });
                links.joined[a] = own.iter().map(|c| walked.to(c.pos).is_some()).collect();
                let near = |b: usize| {
                    b != a && unbuilt[a] && unbuilt[b] && from.distance(own[b].pos) <= range
                };
                if !(0..n).any(near) {
                    continue;
                }
                // A road takes a short way, whoever's land that is, so ours has to be as short.
                walked.walk(from, 2 * range, |_, h| land(h));
                let short: Vec<_> = (0..n)
                    .filter(|&b| near(b))
                    .filter_map(|b| Some((b, walked.to(own[b].pos)?)))
                    .collect();
                let Some(farthest) = short.iter().map(|&(_, steps)| steps).max() else {
                    continue;
                };
                walked.walk(from, farthest, |_, h| land(h) && road_land(v, h));
                for (b, steps) in short {
                    links.near[a][b] = walked.to(own[b].pos) == Some(steps);
                }
            }
            links
        })
    }

    fn has_roadworks(&self, i: usize) -> bool {
        self.ctx.own_cities[i]
            .detail
            .as_ref()
            .is_some_and(|d| data::has_building(&d.buildings, B::Roadworks))
    }

    /// Turns until Byzantium can have bought `n` cities.
    fn purchase_turns(&self, n: i32) -> i32 {
        if !self.byzantium_buys() {
            return i32::MAX;
        }
        let v = self.view();
        let mut prices: Vec<i32> = self.city_buy_appraisals().iter().map(|a| a.price).collect();
        prices.sort();
        if prices.len() < n as usize {
            return i32::MAX;
        }
        let short = prices[..n as usize].iter().sum::<i32>() - v.economy.gold.max(0);
        5 + short.max(0) / v.economy.gold_per_turn.total.max(3)
    }

    /// The cities that have to build Roadworks before roads join `host` to the capital (`Road`)
    /// or to enough other cities (`Link`), fewest first; None when no chain of our cities is
    /// close enough. Roadworks join a city to every city in range over land.
    fn road_hubs(&self, host: &CityView, d: Deed) -> Option<Vec<CityId>> {
        let links = self.road_links();
        let own = &self.ctx.own_cities;
        let start = own.iter().position(|c| c.id == host.id)?;
        let home = legatum_core::missions::home_in_view(self.view());
        // Reached cities, each with the Roadworks still to build on the way there.
        let mut best: Vec<[Option<Vec<usize>>; 2]> = vec![[None, None]; own.len()];
        let mut open = vec![(start, false, Vec::new())];
        open.push((start, true, vec![start]));
        while !open.is_empty() {
            let next = (0..open.len()).min_by_key(|&i| (open[i].2.len(), i))?;
            let (at, built, hubs) = open.swap_remove(next);
            if best[at][usize::from(built)].is_some() {
                continue;
            }
            for to in 0..own.len() {
                if to == at {
                    continue;
                }
                if links.joined[at][to] || (links.near[at][to] && built) {
                    open.push((to, false, hubs.clone()));
                }
                if links.near[at][to] && !hubs.contains(&to) {
                    let mut more = hubs.clone();
                    more.push(to);
                    open.push((to, true, more));
                }
            }
            best[at][usize::from(built)] = Some(hubs);
        }
        // Every way found to each city that counts.
        let reach: Vec<(usize, &Vec<usize>)> = (0..own.len())
            .filter(|&i| i != start && own[i].occupied_from.is_none())
            .filter(|&i| d != Deed::Road || Some(own[i].id) == home)
            .flat_map(|i| best[i].iter().flatten().map(move |hubs| (i, hubs)))
            .collect();
        let need = match d {
            Deed::Link(n) => n as usize,
            _ => 1,
        };
        // One hub can serve several cities: from each first choice, add what costs least more.
        reach
            .iter()
            .filter_map(|&(first, hubs)| {
                let mut joined = vec![first];
                let mut plan = hubs.clone();
                while joined.len() < need {
                    let more = |hubs: &[usize]| hubs.iter().filter(|h| !plan.contains(h)).count();
                    let &(next, hubs) = reach
                        .iter()
                        .filter(|(i, _)| !joined.contains(i))
                        .min_by_key(|(i, hubs)| (more(hubs), *i))?;
                    let new: Vec<_> = hubs.iter().copied().filter(|h| !plan.contains(h)).collect();
                    joined.push(next);
                    plan.extend(new);
                }
                Some(plan)
            })
            .min_by_key(|plan| plan.len())
            .map(|plan| plan.into_iter().map(|i| own[i].id).collect())
    }

    /// Whether an old mission waits, at zero, on a deed there is no way to advance now.
    fn stalled(&self, m: &MissionView) -> bool {
        let v = self.view();
        m.since.is_some_and(|t| v.turn.saturating_sub(t) >= 35)
            && active(v).any(|(a, d, p)| {
                slot(a) == slot(m)
                    && !p.done
                    && p.have == 0
                    && match d {
                        // Byzantium can satisfy buyable Take targets at Peace, so only treat them
                        // as stalled at Peace when no untaken target is buyable or saveable.
                        Deed::Take { .. } if d.buyable_by(self.faction) => {
                            self.active_war_teams().is_empty()
                                && !a.targets.iter().any(|t| {
                                    !t.done
                                        && t.taken.is_none()
                                        && v.city_buys.iter().any(|b| {
                                            b.buyer == v.me
                                                && b.city == t.city
                                                && (b.blocker.is_none() || b.short_of_gold > 0)
                                        })
                                })
                        }
                        _ if needs_war(d, self.faction) => self.active_war_teams().is_empty(),
                        Deed::Abroad { .. } | Deed::Friends(_) => {
                            !v.players.iter().any(|q| q.alive && self.partner(q.id))
                        }
                        _ => false,
                    }
            })
    }

    /// Whether the Gold a Treasury mission counts from is far above what we have now, so that
    /// beginning it again is quicker, and nothing else it counted would be lost.
    fn hoard_spent(&self, m: &MissionView) -> bool {
        let deeds = slot(m).mission(self.faction).deeds;
        let far = deeds.iter().zip(&m.deeds).any(|(d, p)| {
            matches!(d, Deed::Treasury(_))
                && !p.done
                && p.saved.is_some_and(|now| now * 4 < -p.need)
        });
        far && deeds.iter().zip(&m.deeds).all(|(d, p)| {
            p.have == 0
                || matches!(
                    d,
                    Deed::Treasury(_)
                        | Deed::Build(_)
                        | Deed::Fortify(_)
                        | Deed::Road
                        | Deed::Link(_)
                        | Deed::Improve(..)
                        | Deed::Friends(_)
                )
        })
    }

    /// What a mission is worth for each turn of its cost. The first of a pair also opens the next
    /// Age's two: at once when that Age has begun, later otherwise. One that cannot be done
    /// before the game ends is worth nothing.
    fn mission_value(&self, s: Slot, cost: i32, under_way: &[Slot]) -> i32 {
        let v = self.view();
        if cost > self.turns_remaining() {
            return 0;
        }
        let opened = v.missions.iter().any(|m| {
            m.player == v.me
                && m.chapter == s.chapter
                && matches!(m.status, Status::Scored | Status::Lost)
        }) || under_way.iter().any(|u| u.chapter == s.chapter);
        let opens = if opened || s.chapter == missions::CHAPTERS {
            0
        } else if v.world_age > s.age() {
            100
        } else {
            40
        };
        100 * (100 + opens) / cost.max(1)
    }

    fn partner(&self, o: legatum_core::PlayerId) -> bool {
        let v = self.view();
        !o.is_barbarian()
            && !v.same_team(v.me, o)
            && (v.allied(v.me, o)
                || v.diplomacy
                    .open_borders
                    .contains(&legatum_core::diplomacy::pair(v.team, v.team_of(o))))
    }

    /// Begin, move and stop missions: at most `MAX_UNDER_WAY` at once, one in each city.
    pub(crate) fn choose_missions(&mut self) {
        let v = self.view();
        let mut offers: Vec<Offer> = Vec::new();
        // What each city could begin if it and our hands were free.
        let mut wishes: Vec<Offer> = Vec::new();
        // Under way, with what is left to do; None when it cannot be done where it is.
        let mut going: Vec<(&MissionView, Option<i32>)> = Vec::new();
        for m in v.missions.iter().filter(|m| {
            m.player == v.me
                && matches!(m.status, Status::Available | Status::Lost | Status::Active)
        }) {
            let s = slot(m);
            if m.status == Status::Active {
                let city = self.ctx.own_cities.iter().find(|c| Some(c.id) == m.city);
                let left = city
                    .and_then(|c| self.mission_cost(c, s, &m.deeds, &m.targets, m.demand.as_ref()));
                // Briefly losing sight of a raider is not a reason to reset a kill
                // counter. Hold a quiet site through a normal chapter's fighting window.
                let defend = city.is_some_and(|c| c.hp * 2 >= c.max_hp)
                    && s.mission(self.faction)
                        .deeds
                        .iter()
                        .zip(&m.deeds)
                        .any(|(d, p)| {
                            matches!(
                                d,
                                Deed::Rout {
                                    place: Place::Home,
                                    ..
                                }
                            ) && !p.done
                                && (p.have > 0
                                    || m.since.is_some_and(|t| v.turn.saturating_sub(t) < 20))
                        });
                // An old mission with a deed still at zero takes longer than its forecast says.
                let age = m.since.map_or(0, |t| v.turn.saturating_sub(t)) as i32;
                let idle = m.deeds.iter().any(|p| !p.done && p.have == 0);
                let late = if idle {
                    (age - 25).max(0)
                } else {
                    (age - 50).max(0) / 2
                };
                going.push((m, left.or(defend.then_some(15)).map(|t| t + late)));
                continue;
            }
            for host in m.cities.iter() {
                let open = host.blocker.is_none();
                let Some(c) = self.ctx.own_cities.iter().find(|c| c.id == host.city) else {
                    continue;
                };
                // The deeds are listed wherever the city itself fits, even with our hands full.
                if host.deeds.is_empty() {
                    continue;
                }
                let cost = self.mission_cost(c, s, &host.deeds, &host.targets, m.demand.as_ref());
                let Some(cost) = cost else { continue };
                let offer = Offer {
                    slot: s,
                    city: host.city,
                    cost,
                    names: &host.targets,
                };
                wishes.push(offer);
                if open {
                    offers.push(offer);
                }
            }
        }
        let worth = |s: Slot, cost: i32, begun: &[Slot]| self.mission_value(s, cost, begun);
        let mut stop: Option<Slot> = None;
        let mut moved: Option<(Slot, CityId)> = None;
        for &(m, left) in &going {
            let s = slot(m);
            let rest: Vec<Slot> = going
                .iter()
                .map(|(o, _)| slot(o))
                .filter(|o| *o != s)
                .collect();
            // Another mission this one keeps us from: hands are full, or it wants the city.
            let rival = wishes
                .iter()
                .filter(|o| {
                    let taken = |c| going.iter().any(|(g, _)| g.city == Some(c));
                    if m.city == Some(o.city) {
                        true
                    } else {
                        going.len() >= missions::MAX_UNDER_WAY && !taken(o.city)
                    }
                })
                .map(|o| worth(o.slot, o.cost, &rest))
                .max()
                .unwrap_or(0);
            let old = m.since.is_some_and(|t| v.turn.saturating_sub(t) >= 15);
            let drop = match left {
                None => true,
                // Give up work in hand only for something at least twice as good.
                Some(_) if self.hoard_spent(m) => true,
                Some(cost) => {
                    rival > 0 && (self.stalled(m) || (old && rival > 2 * worth(s, cost, &rest)))
                }
            };
            // One that cannot be done here may still move to another city.
            let host = left.is_none().then(|| {
                m.cities
                    .iter()
                    .filter(|h| h.blocker.is_none())
                    .filter_map(|h| {
                        let c = self.ctx.own_cities.iter().find(|c| c.id == h.city)?;
                        Some((
                            self.mission_cost(c, s, &h.deeds, &h.targets, m.demand.as_ref())?,
                            h.city,
                        ))
                    })
                    .min()
            });
            if let Some((_, city)) = host.flatten() {
                moved = Some((s, city));
                break;
            }
            // One stop a turn. Next turn the view shows what the free hand can begin.
            if drop {
                stop = Some(s);
                break;
            }
        }
        offers.retain(|o| moved.is_none_or(|(_, city)| city != o.city));
        // Two hosts are enough: a pair needs two cities.
        offers.sort_by_key(|o| (o.slot, o.cost, o.city));
        let mut kept = 0;
        let mut last = None;
        offers.retain(|o| {
            kept = if last == Some(o.slot) { kept + 1 } else { 1 };
            last = Some(o.slot);
            kept <= missions::MAX_UNDER_WAY
        });
        let begun: Vec<Slot> = going
            .iter()
            .map(|(m, _)| slot(m))
            .filter(|s| stop != Some(*s))
            .collect();
        let hands = missions::MAX_UNDER_WAY.saturating_sub(going.len());
        let plan = best_offers(&offers, &begun, hands, worth);
        let orders = stop.into_iter().map(|s| (s, None));
        let orders = orders.chain(moved.map(|(s, city)| (s, Some(city))));
        let orders = orders.chain(plan.into_iter().map(|o| (o.slot, Some(o.city))));
        for (s, city) in orders {
            let target = if city.is_some()
                && matches!(
                    missions::targets::take(s.mission(self.faction)),
                    Some((_, missions::Aim::Forge, ..))
                ) {
                let Some(t) = v
                    .missions
                    .iter()
                    .find(|m| m.player == v.me && slot(m) == s)
                    .and_then(|m| m.cities.iter().find(|host| Some(host.city) == city))
                    .and_then(|host| {
                        host.targets
                            .iter()
                            .min_by_key(|t| self.assault_turns(t.owner, t.way.as_ref()))
                    })
                else {
                    continue;
                };
                Some(t.city)
            } else {
                None
            };
            self.orders.push(Order::PursueMission {
                target,
                chapter: s.chapter,
                route: s.route,
                city,
            });
        }
        if self.mission_need(|d| matches!(d, Deed::Treasury(_))) > 0 {
            self.mission_savings = v.economy.gold;
            // Keep later upgrades and air purchases from consuming the accumulated treasury on
            // quiet turns. Under siege the emergency passes may spend what we earn, not the
            // hoard, unless the capital itself is in danger.
            let exposed = |capital: bool| {
                self.ctx.own_cities.iter().enumerate().any(|(i, c)| {
                    (!capital || c.is_capital) && self.ctx.threat[i] > self.local_defense(c)
                })
            };
            let floor = if exposed(true) {
                0
            } else if self.active_defend_operation().is_some() || exposed(false) {
                v.economy.gold - v.economy.gold_per_turn.total.max(0)
            } else {
                v.economy.gold
            };
            self.allocation.gold_floor = self.allocation.gold_floor.max(floor);
        }
    }

    pub(crate) fn mission_buildings(&self) -> Vec<Item> {
        if !self.plays_missions() {
            return Vec::new();
        }
        active(self.view())
            .filter(|(_, _, p)| !p.done)
            .filter_map(|(m, d, _)| {
                let c = self.ctx.own_cities.iter().find(|c| Some(c.id) == m.city)?;
                required(d, c)
            })
            .collect()
    }

    fn needs_settler(&self) -> bool {
        let settler = Item::Unit {
            unit: UnitKind::Settler,
        };
        !self.ctx.own_units.iter().any(|u|u.kind==UnitKind::Settler)
            && !self.ctx.own_cities.iter().any(|c|c.detail.as_ref().and_then(|d|d.producing)==Some(settler))
            && !self.orders.iter().any(|o|matches!(o,Order::SetProduction{item,..}|Order::BuyItem{item,..} if *item==settler))
    }

    /// What city `i` should make for the missions under way, best first choice only.
    fn mission_wish(&self, i: usize, c: &CityView) -> Option<Item> {
        self.mission_wish_for(i, c, true)
    }

    /// What city `i` should make for active missions. When `include_garrison` is false (used by
    /// `mission_buys`), units needed only for `Deed::Garrison` are omitted so spare Gold does not
    /// buy routine garrison units while still funding `Deed::Muster` and mission buildings.
    fn mission_wish_for(&self, i: usize, c: &CityView, include_garrison: bool) -> Option<Item> {
        use crate::victory::goals::GoalNeed;
        let v = self.view();
        let detail = c.detail.as_ref()?;
        let busy = self
            .orders
            .iter()
            .any(|o| matches!(o, Order::SetProduction{city,..} if *city==c.id));
        if busy
            || detail.resistance > 0
            || self.defend_controls_production(c.id)
            || self.ctx.threat[i] > self.local_defense(c)
            || c.hp * 2 < c.max_hp
        {
            return None;
        }
        let mut wishes = Vec::new();
        for (m, d, p) in active(v).filter(|(_, _, p)| !p.done) {
            let home = m.city == Some(c.id);
            let mut want = |item, value| wishes.push((item, value));
            // The city must grow before it may start this building.
            let too_small = |d| matches!(d, Deed::Build(b) if c.population < v.rule_experiments.building_min_population(b));
            match d {
                Deed::GreatDeed => {
                    // Price the existing goal adviser’s actual steps in every
                    // eligible city, even when the host is elsewhere.
                    for o in &detail.options {
                        if let Item::Building { building } = o.item {
                            let bonus = if building == B::Agoge && self.agoge_site() == Some(c.id) {
                                self.agoge_value(c)
                            } else {
                                self.goal_building_bonus(c, building, o.turns)
                            };
                            if bonus > 0 && building != B::Walls {
                                want(o.item, (bonus / 4).clamp(35, 120));
                            }
                        }
                    }
                }
                Deed::Found(_) if self.needs_settler() => want(
                    Item::Unit {
                        unit: UnitKind::Settler,
                    },
                    65,
                ),
                Deed::Found(_) => {}
                // The library or bank it stands on may be another city's work.
                Deed::Wonder(_) => {
                    let Some(plan) = self.work_plan() else {
                        continue;
                    };
                    for &(_, b) in plan.steps.iter().filter(|(city, _)| *city == c.id) {
                        want(building(b), if home { 160 } else { 80 });
                    }
                    if home
                        && let Some(o) = detail.options.iter().find(|o| {
                            matches!(o.item, Item::Wonder { building, .. }
                                        if building == plan.building)
                                && self.best_wonder_site(detail, o)
                        })
                    {
                        want(o.item, 160);
                    }
                }
                Deed::Road | Deed::Link(_) => {
                    let host = self.ctx.own_cities.iter().find(|o| Some(o.id) == m.city);
                    if host
                        .and_then(|h| self.road_hubs(h, d))
                        .is_some_and(|hubs| hubs.contains(&c.id))
                    {
                        want(building(B::Roadworks), 100);
                    }
                }
                _ if !home => continue,
                // Saving is the empire's work; an idle host lends its hands.
                Deed::Treasury(_) => want(
                    Item::Project {
                        project: IndustryProject::Gold,
                    },
                    25,
                ),
                _ if matches!(d, Deed::Grow(_)) || too_small(d) => {
                    if let Some(item) = required(d, c) {
                        want(item, 100);
                    }
                    want(building(B::Granary), 65);
                    // Egypt stores Food only on this project, so nothing slower comes first.
                    let (project, value) = if self.faction == legatum_core::Faction::Egypt {
                        (IndustryProject::Grow, 75)
                    } else {
                        (IndustryProject::Food, 32)
                    };
                    want(Item::Project { project }, value);
                    for o in &detail.options {
                        if matches!(
                            o.item,
                            Item::Improvement {
                                improvement: ImprovementKind::Farm,
                                ..
                            }
                        ) {
                            want(o.item, 45)
                        }
                    }
                }
                Deed::Improve(kind, _) => {
                    for o in &detail.options {
                        if matches!(o.item,Item::Improvement{improvement,..} if improvement==kind) {
                            want(o.item, 100)
                        }
                    }
                }
                Deed::Muster { class, .. } => {
                    let bought=self.orders.iter().filter(|o| matches!(o,Order::BuyItem{city,item:Item::Unit{unit}} if *city==c.id && missions::qualifies_for_muster(*unit, class, v.era_of(v.me)))).count();
                    if p.have as usize + bought < p.need as usize {
                        for o in &detail.options {
                            if matches!(o.item,Item::Unit{unit} if missions::qualifies_for_muster(unit, class, v.era_of(v.me)))
                            {
                                want(o.item, 100)
                            }
                        }
                    }
                }
                // Troops that stand here or near: the rest of the army has other work.
                Deed::Garrison { units, .. }
                    if include_garrison
                        && self
                            .ctx
                            .own_units
                            .iter()
                            .filter(|u| {
                                u.military
                                    && (u.pos.distance(c.pos) <= 1
                                        || (u.pos.distance(c.pos) <= 4
                                            && u.goto.is_some_and(|h| h.distance(c.pos) <= 1)
                                            && !Self::stuck(u)))
                            })
                            .count()
                            < units as usize =>
                {
                    let floor = self.city_combat_floor(c);
                    let candidates: Vec<_> = detail
                        .options
                        .iter()
                        .filter_map(|o| match o.item {
                            Item::Unit { unit }
                                if crate::production::is_military_unit(o.item)
                                    && o.resource_blocker.is_none()
                                    && !o.no_room
                                    && o.turns > 0
                                    && !self.troop_unfunded(i, c, unit) =>
                            {
                                Some((o, unit))
                            }
                            _ => None,
                        })
                        .collect();
                    let modern: Vec<_> = candidates
                        .iter()
                        .copied()
                        .filter(|&(_, unit)| data::unit_era_tier(unit) >= floor)
                        .collect();
                    if !modern.is_empty() {
                        for (o, _) in modern {
                            want(o.item, 70);
                        }
                    } else if let Some((best, _)) =
                        candidates.into_iter().max_by_key(|&(o, unit)| {
                            let stats = v.rule_experiments.unit_stats_for(self.faction, unit);
                            (
                                data::unit_era_tier(unit),
                                !self.obsolete(unit),
                                -o.turns,
                                stats.strength.max(stats.ranged),
                                std::cmp::Reverse(unit),
                            )
                        })
                    {
                        want(best.item, 70);
                    }
                }
                // The Grow project is Egypt's Food project, and counts as one.
                Deed::Work(IndustryProject::Food, _)
                    if self.faction == legatum_core::Faction::Egypt =>
                {
                    want(
                        Item::Project {
                            project: IndustryProject::Grow,
                        },
                        100,
                    )
                }
                _ => {
                    if let Some(item) = required(d, c) {
                        want(item, 100)
                    }
                }
            }
        }
        wishes
                .into_iter()
                .filter_map(|(item, value)| {
                    let GoalNeed::Build(first) = self.goal_need(c, item) else {
                        return None;
                    };
                    let o = detail.options.iter().find(|o| o.item == first)?;
                    if self.orders.iter().any(|order|matches!(order, Order::BuyItem{city,item} if *city==c.id && *item==first && !matches!(item, Item::Unit{..})))
                        || o.resource_blocker.is_some()
                        || o.no_room
                        || (o.turns < 0 && !matches!(first, Item::Project { .. }))
                        || (detail.walls_blocked
                            && matches!(
                                first,
                                Item::Building {
                                    building: B::Walls | B::UpgradeWalls
                                }
                            ))
                        || matches!(first,Item::Unit{unit} if self.troop_unfunded(i,c,unit))
                    {
                        return None;
                    }
                    Some((value * 100 / (10 + o.turns.max(1)), first))
                })
                .max_by_key(|x| x.0)
                .map(|(_, item)| item)
    }

    /// `item` is the wonder being built, on another tile that holds more Production.
    fn further_along_elsewhere(d: &CityDetail, item: Item) -> bool {
        matches!((d.producing, item),
            (Some(Item::Wonder { building: now, .. }), Item::Wonder { building, .. })
                if now == building)
            && (d.options.iter())
                .any(|o| o.item == item && Self::own_progress(d, o) > d.production_stored)
    }

    pub(crate) fn mission_production(&mut self) {
        for (i, &c) in self.ctx.own_cities.iter().enumerate() {
            if let Some(item) = self.mission_wish(i, c)
                && let Some(detail) = c.detail.as_ref()
                && (detail.producing != Some(item)
                    || matches!(item, Item::Project { .. })
                    || detail.governed)
                && (detail.producing.is_none()
                    || detail.producing == Some(item)
                    || matches!(detail.producing, Some(Item::Project { .. }))
                    || detail.turns_to_complete.is_none_or(|t| t > 3)
                    || Self::further_along_elsewhere(detail, item))
            {
                self.mission_work.insert((c.id, item));
                self.orders.push(Order::SetProduction { city: c.id, item });
            }
        }
    }

    /// Spare Gold finishes what a mission waits for: one purchase a turn, the slowest first.
    /// Excludes units wanted only for `Deed::Garrison` (which cities train with Production)
    /// while still funding `Deed::Muster` units and mission buildings.
    pub(crate) fn mission_buys(&mut self) {
        if self.no_gold()
            || self
                .mission_need(|d| matches!(d, Deed::Gift(_) | Deed::Subsidy(_) | Deed::Treasury(_)))
                > 0
        {
            return;
        }
        let reserve = self.gold_reserve();
        let best = self
            .ctx
            .own_cities
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                !self
                    .orders
                    .iter()
                    .any(|o| matches!(o, Order::BuyItem { city, .. } if *city == c.id))
            })
            .filter_map(|(i, &c)| {
                let item = self.mission_wish_for(i, c, false)?;
                let o = c.detail.as_ref()?.options.iter().find(|o| o.item == item)?;
                let cost = o.buy_cost.filter(|_| o.buy_block.is_none())?;
                // The last few turns are cheaper to wait for.
                (o.turns > 3 && self.gold_left - cost >= reserve)
                    .then_some((o.turns, c.id, item, cost))
            })
            .max_by_key(|(turns, city, ..)| (*turns, std::cmp::Reverse(*city)));
        if let Some((_, city, item, cost)) = best {
            self.gold_left -= cost;
            self.orders.push(Order::BuyItem { city, item });
            self.tag_buys("mission");
        }
    }

    /// The unit on a `Voyage` or a `Tour` and where it goes next: the one that is furthest along,
    /// or one that can start from the city.
    fn journey(&self, m: &MissionView, d: Deed, city: Hex, army: &[&UnitView]) -> Option<Step> {
        let v = self.view();
        let been = |u: &UnitView| {
            let on = m.travellers.iter().find(|(id, _)| *id == u.id);
            on.map(|(_, been)| been)
        };
        let home = city.within(1);
        let stops = match d {
            Deed::Tour(n) => n as usize,
            _ => 1,
        };
        let (_, u) = army
            .iter()
            .filter(|u| been(u).is_some())
            .map(|&u| {
                let out = u.pos.distance(city);
                let far = match d {
                    // A unit that went to war is no traveller.
                    Deed::Voyage(n) if out <= n + 2 => out,
                    _ => -out,
                };
                (
                    (been(u).map_or(0, |b| b.len()), far, std::cmp::Reverse(u.id)),
                    u,
                )
            })
            .max_by_key(|(key, _)| *key)
            .or_else(|| {
                army.iter()
                    .map(|&u| {
                        let far = u.pos.distance(city);
                        ((0, -far, std::cmp::Reverse(u.id)), u)
                    })
                    .max_by_key(|(key, _)| *key)
            })?;
        let seen = been(u);
        if seen.is_none() || seen.is_some_and(|b| b.len() >= stops) {
            return Some((u.id, home));
        }
        let to = match d {
            Deed::Voyage(n) => {
                let mut out: Vec<Hex> = city
                    .within_iter(n + 1)
                    .filter(|h| h.distance(city) >= n)
                    .filter(|h| v.tile(*h).is_some_and(|t| t.explored))
                    .filter(|h| !v.cities.iter().any(|c| c.pos == *h))
                    .collect();
                out.sort_by_key(|h| (h.distance(u.pos), *h));
                // Far enough apart to go round whatever closes the nearest way.
                let step = (out.len() / 12).max(1);
                out.into_iter().step_by(step).take(12).collect()
            }
            _ => self
                .ctx
                .own_cities
                .iter()
                .filter(|c| c.pos != city && !seen.is_some_and(|b| b.contains(&c.id)))
                .min_by_key(|c| (c.pos.distance(u.pos), c.id))
                .map(|c| c.pos.within(1))?,
        };
        Some((u.id, to))
    }

    /// Units that bring a captured city's victor home once the War is over.
    fn triumphs(&self) -> Vec<Step> {
        let v = self.view();
        let Some(home) = missions::home_in_view(v)
            .and_then(|id| v.cities.iter().find(|c| c.id == id))
            .map(|c| c.pos)
        else {
            return Vec::new();
        };
        named(v)
            .filter(|(_, t, terms)| *terms == Terms::Triumph && !v.at_war(v.me, t.owner))
            .filter_map(|(_, t, _)| Some((t.captor?, home.within(1))))
            .collect()
    }

    /// A rival's mission names one of our cities: a unit nearby stands in it before its army
    /// comes, unless the rival is a friend.
    pub(crate) fn guard_named(&mut self, army: &[&UnitView]) {
        for (id, _) in self.named_by_rivals() {
            let Some(c) = self.ctx.own_cities.iter().copied().find(|c| c.id == id) else {
                continue;
            };
            let border = self.assessed_border_threat(c.pos)
                || self
                    .ctx
                    .enemy_units
                    .iter()
                    .any(|u| u.military && u.pos.distance(c.pos) <= 5);
            let held = self
                .view()
                .index(c.pos)
                .is_some_and(|i| self.ctx.friendly_military_at[i]);
            if !border || self.mil_dest.contains(&c.pos) {
                continue;
            }
            if held {
                if let Some(u) = self.free(army).into_iter().find(|u| u.pos == c.pos) {
                    self.hold_or_upgrade(u);
                }
                continue;
            }
            let nearest = self
                .free(army)
                .into_iter()
                .filter(|u| !self.ctx.own_cities.iter().any(|o| o.pos == u.pos))
                .filter(|u| u.pos.distance(c.pos) <= 4 && self.can_defend_at(u, c.pos))
                .min_by_key(|u| (u.pos.distance(c.pos), u.id));
            if let Some(u) = nearest {
                self.go_to(u, c.pos);
            }
        }
    }

    /// Post the few units a mission wants on a partner's land. They leave before any other
    /// pass and keep the job until the count is done: the turns must run without a break, and
    /// the defence and campaign passes would otherwise claim them again. A Scout counts as a
    /// military unit and is seldom missed, so Scouts go first.
    pub(crate) fn send_abroad(&mut self) {
        if !self.plays_missions() {
            return;
        }
        let v = self.view();
        let Some(mut needed) = active(v)
            .filter(|(_, _, p)| !p.done)
            .filter_map(|(_, d, _)| match d {
                Deed::Abroad { units, .. } => Some(units),
                _ => None,
            })
            .max()
        else {
            return;
        };
        let mut land: Vec<Hex> = v
            .tiles
            .iter()
            .enumerate()
            .filter(|(_, t)| t.owner.is_some_and(|o| self.partner(o)))
            .map(|(i, _)| Hex::from_offset(i as i32 % v.width, i as i32 / v.width))
            .filter(|h| !v.cities.iter().any(|c| c.pos == *h))
            .collect();
        if land.is_empty() {
            return;
        }
        let away = |u: &UnitView| land.iter().map(|h| h.distance(u.pos)).min().unwrap_or(0);
        let mut troops: Vec<(i32, &UnitView)> = self
            .ctx
            .own_units
            .iter()
            .copied()
            .filter(|u| u.military && !data::is_aircraft(u.kind))
            .filter(|u| {
                u.occupation_lock.is_none()
                    && !self.has_acted(u.id)
                    && !self.unit_protected_by_allocation(u.id)
            })
            .map(|u| {
                let soldier = u.kind != UnitKind::Scout;
                let walk = away(u);
                // Whoever is there already stays.
                let key = walk
                    + if soldier && walk > 0 {
                        SOLDIER_ABROAD_WALK
                    } else {
                        0
                    };
                (key, u)
            })
            .filter(|(_, u)| u.hp >= 60 || away(u) == 0)
            .collect();
        troops.sort_by_key(|(key, u)| (*key, u.level, u.id));
        for (_, u) in troops {
            if needed == 0 {
                break;
            }
            // Asked again for each: the unit sent before may have left this one alone.
            if self.last_defender(u) {
                continue;
            }
            land.sort_by_key(|h| (h.distance(u.pos), *h));
            let to = land.iter().copied().find(|&h| {
                self.exposure_at(h) < u.hp
                    && (h == u.pos
                        || self.free_tile_for(u, h)
                            && v.movement_path(v.me, u.kind, u.pos, h).is_some())
            });
            if let Some(to) = to {
                self.go_to(u, to);
                // Later passes, the defence among them, leave it to its journey.
                self.allocation.protected_units.insert(u.id);
                needed -= 1;
            }
        }
    }

    /// Whether `u` alone guards a city of ours that an enemy threatens. A unit already ordered
    /// away guards nothing.
    fn last_defender(&self, u: &UnitView) -> bool {
        self.ctx.own_cities.iter().enumerate().any(|(i, c)| {
            c.pos.distance(u.pos) <= 1
                && self.ctx.threat[i] > 0
                && !self.ctx.own_units.iter().any(|o| {
                    let to = self.orders.iter().find_map(|x| match x {
                        Order::MoveUnit { unit, to, .. } | Order::MoveUnitPath { unit, to, .. }
                            if *unit == o.id =>
                        {
                            Some(*to)
                        }
                        _ => None,
                    });
                    o.id != u.id
                        && o.military
                        && o.kind != UnitKind::Scout
                        && o.pos.distance(c.pos) <= 1
                        && to.is_none_or(|to| to.distance(c.pos) <= 1)
                })
        }) && u.kind != UnitKind::Scout
    }

    /// The soldiers a mission may send away, and those a threatened city needs but that may still
    /// serve a mission where they stand. A soldier's own strength must not count for the city: it
    /// would leave because the city looks safe, then come back because it isn't (#5444). Each one
    /// that may leave weakens its city for the next, so two can't both leave on the other's account.
    pub(crate) fn mission_soldiers<'u>(
        &self,
        army: &[&'u UnitView],
    ) -> (Vec<&'u UnitView>, Vec<&'u UnitView>) {
        let (v, cities, threat) = (self.view(), &self.ctx.own_cities, &self.ctx.threat);
        let mut defense: Vec<i32> = cities.iter().map(|c| self.local_defense(c)).collect();
        let (mut spare, mut posted) = (Vec::new(), Vec::new());
        for &u in army {
            let own = defense_power(v, u).max(attack_power(v, u));
            // What `u` adds to each city's defence, as `local_defense` counts it.
            let share = |i: usize| {
                if u.pos.distance(cities[i].pos) <= 2 {
                    own
                } else {
                    0
                }
            };
            let helps = |i: &usize| u.pos.distance(cities[*i].pos) <= u.max_moves + 1;
            if (0..cities.len())
                .filter(helps)
                .all(|i| threat[i] <= defense[i] - share(i))
            {
                (0..cities.len()).for_each(|i| defense[i] -= share(i));
                spare.push(u);
            } else if (0..cities.len())
                .filter(helps)
                .all(|i| threat[i] <= defense[i])
            {
                posted.push(u);
            }
        }
        (spare, posted)
    }

    /// `posted` soldiers count where they stand and go nowhere.
    pub(crate) fn mission_troops(&mut self, army: &[&UnitView], posted: &[&UnitView]) {
        let v = self.view();
        let mut steps = self.triumphs();
        for (m, d, p) in active(v).filter(|(_, _, p)| !p.done) {
            if matches!(d, Deed::Voyage(_) | Deed::Tour(_))
                && p.have < p.need
                && let Some(city) = v.cities.iter().find(|c| Some(c.id) == m.city)
            {
                steps.extend(self.journey(m, d, city.pos, army));
            }
        }
        for (id, to) in steps {
            let Some(&u) = army.iter().find(|u| u.id == id) else {
                continue;
            };
            if self.has_acted(id) || self.last_garrison_under_attack(u) || to.contains(&u.pos) {
                continue;
            }
            let mut to = to;
            to.sort_by_key(|h| (h.distance(u.pos), *h));
            if let Some(&h) = to.iter().find(|&&h| {
                self.free_tile_for(u, h)
                    && self.exposure_at(h) < u.hp
                    && v.movement_path(v.me, u.kind, u.pos, h).is_some()
            }) {
                self.go_to(u, h);
            }
        }
        for (m, d, p) in active(v) {
            let Some(city) = v.cities.iter().find(|c| Some(c.id) == m.city) else {
                continue;
            };
            if p.done
                && matches!(
                    d,
                    Deed::Garrison { .. }
                        | Deed::Encamp { .. }
                        | Deed::Ring(_)
                        | Deed::Veterans { .. }
                )
            {
                continue;
            }
            // Every tile of an empire that passes `whose`, but its cities.
            let land = |whose: &dyn Fn(PlayerId) -> bool| {
                v.tiles
                    .iter()
                    .enumerate()
                    .filter_map(|(i, t)| {
                        if !t.owner.is_some_and(whose) {
                            return None;
                        }
                        let h = Hex::from_offset(i as i32 % v.width, i as i32 / v.width);
                        (!v.cities.iter().any(|c| c.pos == h)).then_some(h)
                    })
                    .collect::<Vec<_>>()
            };
            let mut targets = match d {
                Deed::Encamp { .. } => land(&|o| !o.is_barbarian() && v.at_war(v.me, o)),
                Deed::Ring(_) => named(v)
                    .filter(|(o, t, _)| slot(o) == slot(m) && t.taken.is_none())
                    .filter(|(_, t, _)| v.at_war(v.me, t.owner))
                    .filter_map(|(_, t, _)| v.cities.iter().find(|c| c.id == t.city))
                    // The army must be there already: a ring alone takes nothing.
                    .filter(|c| army.iter().filter(|u| u.pos.distance(c.pos) <= 3).count() >= 2)
                    .flat_map(|c| c.pos.neighbors())
                    .collect(),
                Deed::Veterans { .. }
                | Deed::Garrison { .. }
                | Deed::Rout {
                    place: Place::Home, ..
                } => city.pos.within(1),
                _ => continue,
            };
            let mut needed = match d {
                Deed::Garrison { units, .. }
                | Deed::Encamp { units, .. }
                | Deed::Ring(units)
                | Deed::Veterans { units, .. } => units,
                _ if !p.done => 2,
                _ => continue,
            };
            if targets.is_empty() {
                continue;
            }
            let on_post = (posted.iter())
                .filter(|u| targets.contains(&u.pos) && self.exposure_at(u.pos) < u.hp);
            let mut troops: Vec<_> = (army.iter().chain(on_post).copied())
                .filter(|u| qualifies(u, d))
                .collect();
            troops.sort_by_key(|u| {
                (
                    targets.iter().map(|h| h.distance(u.pos)).min(),
                    u.level,
                    u.id,
                )
            });
            for u in troops {
                if needed == 0 {
                    break;
                }
                if self.has_acted(u.id) {
                    if targets.contains(&u.pos) {
                        needed -= 1
                    }
                    continue;
                }
                if self.last_garrison_under_attack(u)
                    || self.allocation.protected_units.contains(&u.id)
                    || u.hp < 60
                {
                    continue;
                }
                // A unit already on station need not pathfind or enter a city.
                if targets.contains(&u.pos) && self.exposure_at(u.pos) < u.hp {
                    self.hold_or_upgrade(u);
                    needed -= 1;
                    continue;
                }
                targets.sort_by_key(|h| (h.distance(u.pos), *h));
                if let Some(&to) = targets.iter().find(|&&h| {
                    self.free_tile_for(u, h)
                        && self.exposure_at(h) < u.hp
                        && (h == u.pos || v.movement_path(v.me, u.kind, u.pos, h).is_some())
                }) {
                    self.go_to(u, to);
                    needed -= 1;
                }
            }
        }
    }
}

/// The campaign value of a mission's field battles: as much as a mission's whole raid.
const FIELD_BATTLE_VALUE: i32 = 120;

/// How many steps further a mission abroad fetches a Scout before it takes a soldier.
const SOLDIER_ABROAD_WALK: i32 = 12;

/// Turns a mission is priced at when our campaign already besieges a city it names.
const SIEGE_TURNS: i32 = 6;
/// What waiting for a way to a city its army can't get to now is worth.
const CUT_OFF_TURNS: i32 = 40;
/// Turns to agree on a Peace once the army has what it needs.
const PEACE_TURNS: i32 = 12;

/// What taking a city that one of our missions names is worth to a campaign, before the odds.
/// The forecast of the race gives one VP almost no weight before the last Ages.
const NAMED_CITY_VALUE: i32 = 250;

/// A unit and the tiles any of which will do for its next stop.
type Step = (legatum_core::UnitId, Vec<Hex>);

fn qualifies(u: &UnitView, d: Deed) -> bool {
    u.military
        && match d {
            Deed::Veterans { level, .. } => u.level >= level,
            _ => true,
        }
}

impl Planner<'_> {
    // A Great Deed reopens the existing advisers, but it pays its chapter's VP.
    pub(crate) fn great_deed_points(&self) -> i32 {
        great_deed_points(self.view()) as i32
    }

    pub(crate) fn wants_friends(&self) -> bool {
        self.mission_need(|d| matches!(d, Deed::Friends(_) | Deed::Abroad { .. })) > 0
    }

    /// Whether a mission under way is short of a partner. One partner's land is enough for
    /// troops abroad.
    pub(crate) fn lacks_friends(&self) -> bool {
        self.mission_need(|d| matches!(d, Deed::Friends(_))) > 0
            || (self.mission_need(|d| matches!(d, Deed::Abroad { .. })) > 0
                && !self
                    .view()
                    .players
                    .iter()
                    .any(|q| q.alive && self.partner(q.id)))
    }

    pub(crate) fn mission_peace(&self) -> bool {
        self.mission_need(|d| matches!(d, Deed::Peace(_))) > 0
    }

    /// Whether our side of a war with `owner` is the stronger.
    fn outmatches(&self, owner: legatum_core::PlayerId) -> bool {
        let v = self.view();
        let other = v.team_of(owner);
        self.war_side_strength(v.team, other, true) > self.war_side_strength(other, v.team, false)
    }

    /// What a campaign against `c` is worth to a mission that asks for rival units defeated, or
    /// an army standing on enemy land, away from home. Like a raid, only against a weaker side.
    pub(crate) fn field_battle_value(&self, c: &CityView) -> i32 {
        let wanted = self.mission_need(|d| {
            matches!(
                d,
                Deed::Rout {
                    place: Place::Anywhere | Place::TheirLand,
                    ..
                } | Deed::Encamp { .. }
            )
        }) > 0;
        if wanted && !c.owner.is_barbarian() && self.outmatches(c.owner) {
            FIELD_BATTLE_VALUE
        } else {
            0
        }
    }

    // Price a raid only inside a viable nearby campaign. The normal
    // forecast still pays for losses, retaliation and breaking treaties.
    pub(crate) fn raid_value(&self, c: &CityView) -> i32 {
        let n = self.mission_need(|d| matches!(d, Deed::Raid(_)));
        if n == 0 || c.owner.is_barbarian() {
            return 0;
        }
        if !self.outmatches(c.owner) {
            return 0;
        }
        let v = self.view();
        let count = c
            .pos
            .within_iter(3)
            .filter(|&h| {
                v.tile(h).is_some_and(|t| {
                    t.owner == Some(c.owner) && t.improvement.as_ref().is_some_and(raid_target)
                })
            })
            .count() as i32;
        count.min(n) * 120 / n
    }

    /// The VP that taking `c` works towards: a mission under way names it.
    pub(crate) fn named_city_value(&self, c: &CityView) -> i32 {
        self.mission_conquest(c) * NAMED_CITY_VALUE
    }

    pub(crate) fn mission_conquest(&self, c: &CityView) -> i32 {
        // Any city of the payer's will do, until those taken are worth the payment to it.
        let pays: i32 = self
            .demands()
            .filter(|(_, d)| d.payer == c.owner && !self.wins_payment(d))
            .filter(|(_, d)| self.pays_back(d, c.id))
            .map(|(m, _)| slot(m).vp() as i32)
            .sum();
        let names: i32 = named(self.view())
            .filter(|(_, t, _)| t.city == c.id && t.taken.is_none())
            // An army that can't get there wins nothing by a War for it.
            .filter(|(_, t, _)| self.mission_way(t.way.is_some(), c.id))
            // Once a ring closed around one city, only that one counts.
            .filter(|(m, t, _)| t.ringed || !m.targets.iter().any(|o| o.ringed))
            .map(|(m, _, _)| slot(m).vp() as i32)
            .sum();
        let burn = !c.original_capital
            && c.occupied_from.is_none()
            && !c.owner.is_barbarian()
            && self
                .view()
                .teams_at_war(self.view().team, self.view().team_of(c.owner))
            && self.mission_need(|d| matches!(d, Deed::Raze(_))) > 0;
        pays + names + i32::from(burn)
    }

    /// Whether a mission asks for a city bought from a rival.
    pub(crate) fn mission_buys_city(&self) -> bool {
        self.mission_need(|d| matches!(d, Deed::Buy(_))) > 0
    }

    /// Whether an active `Take` mission names `city` and buying it counts toward the mission.
    pub(crate) fn mission_buys_target(&self, city: CityId) -> bool {
        self.plays_missions()
            && named(self.view())
                .any(|(_, t, terms)| t.city == city && t.taken.is_none() && terms.buyable())
    }
}

#[cfg(test)]
#[path = "missions_tests.rs"]
mod tests;
