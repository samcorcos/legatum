//! Mission decisions use only the engine's public slots, progress and city quotes.
use crate::investment::{Commission, commissioned_plan};
use crate::scripted::Planner;
use legatum_core::missions::{self, Deed, DeedProgress, MissionView, Site, Slot, Status};
use legatum_core::roads;
use legatum_core::view::{CityView, PlayerView, UnitView};
use legatum_core::{
    AiDifficulty, BuildingKind as B, CityId, Hex, ImprovementKind, IndustryProject, Order,
    PlayerId, ProductionItem as Item, Terrain, UnitKind, data,
};
use std::collections::{BTreeMap, BTreeSet};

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
    v.rule_experiments.missions
        && active(v).any(|(m, d, p)| {
            d == Deed::GreatDeed && !p.done && m.deeds.iter().filter(|x| !x.done).count() == 1
        })
}

/// The wonder an unfinished mission of the viewer's asks for.
pub(crate) fn commission(v: &PlayerView) -> Option<Commission> {
    if !v.rule_experiments.missions {
        return None;
    }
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

/// What scores for its owner in this city: held missions, or world wonders in a game without them.
pub(crate) fn prized(v: &PlayerView, c: &CityView) -> i32 {
    if v.rule_experiments.missions {
        held_points(v, c)
    } else {
        c.great_works.len() as i32
    }
}

/// Whether `p` has a mission that rivals can still take away.
pub(crate) fn holds_any(v: &PlayerView, p: PlayerId) -> bool {
    v.missions
        .iter()
        .any(|m| m.player == p && m.status == Status::Scored && slot(m).held())
}

/// A mission that could begin in a city now.
#[derive(Clone, Copy)]
struct Offer {
    slot: Slot,
    city: CityId,
    cost: i32,
}

/// The best offers for `hands` more missions, one in each city. `under_way` are the ones that
/// go on.
fn best_offers(
    offers: &[Offer],
    under_way: &[Slot],
    hands: usize,
    value: impl Fn(Slot, i32, &[Slot]) -> i32,
) -> Vec<Offer> {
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
            if a.slot == b.slot || a.city == b.city {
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

/// The fewest steps from `from` to every tile within `limit` of it, by `step`.
fn steps(from: Hex, limit: i32, step: impl Fn(Hex, Hex) -> bool) -> BTreeMap<Hex, i32> {
    let mut seen = BTreeMap::from([(from, 0)]);
    let mut edge = std::collections::VecDeque::from([(from, 0)]);
    while let Some((h, n)) = edge.pop_front() {
        if n >= limit {
            continue;
        }
        for to in h.neighbors() {
            if !seen.contains_key(&to) && step(h, to) {
                seen.insert(to, n + 1);
                edge.push_back((to, n + 1));
            }
        }
    }
    seen
}

/// Where each deed would stand on the first turn, as far as the city's own list tells.
fn first_progress(v: &PlayerView, c: &CityView, deeds: &[Deed]) -> Vec<DeedProgress> {
    let map = v.tiles.terrain_map(v.width, v.height);
    let net = steps(c.pos, i32::MAX, |a, b| {
        roads::linked(map, a, b) && road_land(v, b)
    });
    let joined = |test: &dyn Fn(&CityView) -> bool| {
        v.cities
            .iter()
            .filter(|o| o.owner == v.me && test(o) && net.contains_key(&o.pos))
            .count() as i32
    };
    deeds
        .iter()
        .map(|d| {
            let (have, need) = match *d {
                Deed::Build(b) => {
                    let built = c
                        .detail
                        .as_ref()
                        .is_some_and(|d| data::has_building(&d.buildings, b));
                    (i32::from(built), 1)
                }
                Deed::Fortify(n) => (
                    if c.walls_level > 0 {
                        1 + i32::from(c.walls_upgrades)
                    } else {
                        0
                    },
                    1 + i32::from(n),
                ),
                Deed::Road => (joined(&|o| o.is_capital).min(1), 1),
                Deed::Link(n) => (joined(&|o| o.id != c.id), n),
                Deed::GreatDeed | Deed::Wonder(_) => (0, 1),
                Deed::Garrison { turns, .. } | Deed::Abroad { turns, .. } => (0, turns as i32),
                Deed::Muster { units, .. } | Deed::Veterans { units, .. } => (0, units),
                Deed::Peace(n)
                | Deed::Conquer(n)
                | Deed::Camps(n)
                | Deed::Found(n)
                | Deed::Work(_, n)
                | Deed::Repel(n)
                | Deed::Raid(n) => (0, n as i32),
                Deed::Grow(n)
                | Deed::Friends(n)
                | Deed::Treasury(n)
                | Deed::Improve(_, n)
                | Deed::Gift(n) => (0, n),
            };
            DeedProgress {
                have,
                need,
                done: have >= need,
                now: None,
                saved: None,
            }
        })
        .collect()
}

fn building(b: B) -> Item {
    Item::Building { building: b }
}

fn required(d: Deed, c: &CityView) -> Option<Item> {
    Some(match d {
        Deed::Build(b) => building(b),
        Deed::Fortify(_) => building(if c.walls_level > 0 {
            B::UpgradeWalls
        } else {
            B::Walls
        }),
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
            .any(|c| c.owner == v.me && c.is_capital && c.pos.distance(h) >= n),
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
        self.view().rule_experiments.missions
            && self.difficulty == AiDifficulty::Hard
            && !self.view().missions.is_empty()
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

    /// VP that completing the people's great deed or faction goal brings.
    pub(crate) fn pending_goal_vp(&self) -> u32 {
        if self.view().rule_experiments.missions {
            missions::MISSION_VP
        } else {
            legatum_core::goals::spec(self.faction).vp
        }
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

    // A camp has to be known, but scouting can reveal the next one en route.
    fn camp_turns(&self, n: i32) -> Option<i32> {
        let nearest = self
            .view()
            .barbarian_camps
            .iter()
            .filter_map(|camp| {
                self.ctx
                    .nearest_own_city(camp.pos)
                    .map(|c| c.pos.distance(camp.pos))
            })
            .min()?;
        Some(nearest + 3 + 8 * (n - 1))
    }

    // Serial production competes for the queue. Passive counters run concurrently.
    fn mission_cost(&self, c: &CityView, s: Slot, progress: &[DeedProgress]) -> Option<i32> {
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
        let growth = |citizens: i32| {
            let next = detail.turns_to_grow.unwrap_or(20).max(1);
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
                Deed::Gift(_) | Deed::Abroad { .. } | Deed::Raid(_) | Deed::Conquer(_)
                    if rivals == 0 =>
                {
                    return None;
                }
                Deed::Gift(_)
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
                Deed::Gift(_) | Deed::Treasury(_) if self.no_gold() => return None,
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
                        Some(Commission {
                            which,
                            city: c.id,
                            begun,
                        }),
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
                Deed::Camps(_) => self.camp_turns(n)?,
                Deed::Repel(_) => {
                    let close = self
                        .ctx
                        .enemy_units
                        .iter()
                        .filter(|u| u.pos.distance(c.pos) <= missions::REPEL_RANGE + 2)
                        .count() as i32;
                    if close == 0 && !v.barbarian_camps.iter().any(|b| b.pos.distance(c.pos) <= 6) {
                        return None;
                    }
                    6 * n + 8 * (n - close).max(0)
                }
                Deed::Conquer(_) | Deed::Raid(_) => {
                    if !v
                        .cities
                        .iter()
                        .any(|o| !o.owner.is_barbarian() && !v.same_team(o.owner, v.me))
                    {
                        return None;
                    }
                    14 * n
                        + if self.active_war_teams().is_empty() {
                            60
                        } else {
                            10
                        }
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
                    let cost = detail
                        .options
                        .iter()
                        .filter(|o| {
                            matches!(o.item,Item::Unit{unit} if data::unit_class(unit)==Some(class))
                                && o.resource_blocker.is_none()
                        })
                        .map(|o| o.cost)
                        .min()?;
                    production += cost * n;
                    0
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

                Deed::GreatDeed => 20,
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
                            let short = data::building_min_population(b) - c.population;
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
            for a in 0..n {
                let net = steps(own[a].pos, i32::MAX, |x, y| {
                    roads::linked(map, x, y) && road_land(v, y)
                });
                // A road takes a short way, whoever's land that is, so ours has to be as short.
                let around = own[a].pos;
                let limit = 2 * range;
                let any = steps(around, limit, |_, h| land(h));
                let ours = steps(around, limit, |_, h| land(h) && road_land(v, h));
                for b in 0..n {
                    let to = own[b].pos;
                    links.joined[a][b] = net.contains_key(&to);
                    links.near[a][b] = own[a].pos.distance(to) <= range
                        && ours.get(&to).is_some_and(|n| any.get(&to) == Some(n))
                        // One that stands and has not joined them never will.
                        && !self.has_roadworks(a)
                        && !self.has_roadworks(b);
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

    /// The cities that have to build Roadworks before roads join `host` to the capital (`Road`)
    /// or to enough other cities (`Link`), fewest first; None when no chain of our cities is
    /// close enough. Roadworks join a city to every city in range over land.
    fn road_hubs(&self, host: &CityView, d: Deed) -> Option<Vec<CityId>> {
        let links = self.road_links();
        let own = &self.ctx.own_cities;
        let start = own.iter().position(|c| c.id == host.id)?;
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
            .filter(|&i| i != start && (d != Deed::Road || own[i].is_capital))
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

    /// Whether the city could host the mission if nothing else were under way.
    fn site_fits(&self, c: &CityView, s: Slot) -> bool {
        let v = self.view();
        c.detail.as_ref().is_some_and(|d| d.resistance <= 0)
            && s.mission(self.faction).site.iter().all(|&site| match site {
                Site::Capital => c.is_capital,
                Site::Provincial => !c.is_capital,
                Site::Small(n) => c.population <= n,
                Site::Conquered => c.founder.is_some_and(|p| !v.same_team(v.me, p)),
                _ => fits(v, c.pos, site),
            })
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
                        Deed::Raid(_) | Deed::Conquer(_) => self.active_war_teams().is_empty(),
                        Deed::Abroad { .. } | Deed::Friends(_) => {
                            !v.players.iter().any(|q| q.alive && self.partner(q.id))
                        }
                        Deed::Camps(_) => v.barbarian_camps.is_empty(),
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
                        | Deed::Veterans { .. }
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
        } else if v.objective_progress.iter().any(|o| o.era > s.age()) {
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
                let left = city.and_then(|c| self.mission_cost(c, s, &m.deeds));
                // Briefly losing sight of a raider is not a reason to reset a kill
                // counter. Hold a quiet site through a normal chapter's fighting window.
                let defend = city.is_some_and(|c| c.hp * 2 >= c.max_hp)
                    && s.mission(self.faction)
                        .deeds
                        .iter()
                        .zip(&m.deeds)
                        .any(|(d, p)| {
                            matches!(d, Deed::Repel(_))
                                && !p.done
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
                let cost = if open {
                    self.mission_cost(c, s, &host.deeds)
                } else if self.site_fits(c, s) {
                    self.mission_cost(c, s, &first_progress(v, c, s.mission(self.faction).deeds))
                } else {
                    None
                };
                let Some(cost) = cost else { continue };
                let offer = Offer {
                    slot: s,
                    city: host.city,
                    cost,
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
                        Some((self.mission_cost(c, s, &h.deeds)?, h.city))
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
            self.orders.push(Order::PursueMission {
                chapter: s.chapter,
                route: s.route,
                city,
            });
        }
        if self.mission_need(|d| matches!(d, Deed::Treasury(_))) > 0 {
            self.age_card_savings = v.economy.gold;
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
            let too_small =
                |d| matches!(d, Deed::Build(b) if c.population < data::building_min_population(b));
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
                        && let Some(o) = detail
                            .options
                            .iter()
                            .filter(|o| {
                                matches!(o.item, Item::Wonder { building, .. }
                                        if building == plan.building)
                            })
                            .min_by_key(|o| self.wonder_tile_penalty(o))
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
                    let project = if self.faction == legatum_core::Faction::Egypt {
                        IndustryProject::Grow
                    } else {
                        IndustryProject::Food
                    };
                    want(Item::Project { project }, 32);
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
                    let raised = self
                        .ctx
                        .own_units
                        .iter()
                        .filter(|u| {
                            qualifies(u, d, m.since)
                                && (u.pos.distance(c.pos) <= 1
                                    || (u.pos.distance(c.pos) <= 4
                                        && u.goto.is_some_and(|h| h.distance(c.pos) <= 1)
                                        && !Self::stuck(u)))
                        })
                        .count();
                    let bought=self.orders.iter().filter(|o| matches!(o,Order::BuyItem{city,item:Item::Unit{unit}} if *city==c.id && data::unit_class(*unit)==Some(class))).count();
                    if raised + bought < p.need as usize {
                        for o in &detail.options {
                            if matches!(o.item,Item::Unit{unit} if data::unit_class(unit)==Some(class))
                            {
                                want(o.item, 100)
                            }
                        }
                    }
                }
                // Troops that stand here or near: the rest of the army has other work.
                Deed::Garrison { units, .. }
                    if self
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
                    for o in &detail.options {
                        if crate::production::is_military_unit(o.item) {
                            want(o.item, 70)
                        }
                    }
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

    pub(crate) fn mission_production(&mut self) {
        for (i, &c) in self.ctx.own_cities.iter().enumerate() {
            if let Some(item) = self.mission_wish(i, c)
                && let Some(detail) = c.detail.as_ref()
                && (detail.producing != Some(item) || matches!(item, Item::Project { .. }))
                && (detail.producing.is_none()
                    || matches!(detail.producing, Some(Item::Project { .. }))
                    || detail.turns_to_complete.is_none_or(|t| t > 3))
            {
                self.orders.push(Order::SetProduction { city: c.id, item });
            }
        }
    }

    /// Spare Gold finishes what a mission waits for: one purchase a turn, the slowest first.
    pub(crate) fn mission_buys(&mut self) {
        if self.no_gold()
            || self.mission_need(|d| matches!(d, Deed::Gift(_) | Deed::Treasury(_))) > 0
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
                let item = self.mission_wish(i, c)?;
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

    pub(crate) fn mission_troops(&mut self, army: &[&UnitView]) {
        let v = self.view();
        for (m, d, p) in active(v) {
            let Some(city) = v.cities.iter().find(|c| Some(c.id) == m.city) else {
                continue;
            };
            if p.done && matches!(d, Deed::Abroad { .. } | Deed::Garrison { .. }) {
                continue;
            }
            let mut targets = match d {
                Deed::Abroad { .. } => v
                    .tiles
                    .iter()
                    .enumerate()
                    .filter_map(|(i, t)| {
                        let o = t.owner?;
                        if !self.partner(o) {
                            return None;
                        }
                        let h = Hex::from_offset(i as i32 % v.width, i as i32 / v.width);
                        (!v.cities.iter().any(|c| c.pos == h)).then_some(h)
                    })
                    .collect::<Vec<_>>(),
                Deed::Muster { .. }
                | Deed::Veterans { .. }
                | Deed::Garrison { .. }
                | Deed::Repel(_) => city.pos.within(1),
                _ => continue,
            };
            let mut needed = match d {
                Deed::Garrison { units, .. }
                | Deed::Abroad { units, .. }
                | Deed::Muster { units, .. }
                | Deed::Veterans { units, .. } => units,
                _ if !p.done => 2,
                _ => continue,
            };
            if targets.is_empty() {
                continue;
            }
            let mut troops: Vec<_> = army
                .iter()
                .copied()
                .filter(|u| qualifies(u, d, m.since))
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

fn qualifies(u: &UnitView, d: Deed, since: Option<u32>) -> bool {
    u.military
        && match d {
            Deed::Muster { class, .. } => {
                u.created_turn
                    .is_some_and(|t| t >= since.unwrap_or_default())
                    && data::unit_class(u.kind) == Some(class)
            }
            Deed::Veterans { level, .. } => u.level >= level,
            _ => true,
        }
}

impl Planner<'_> {
    // A Great Deed reopens the existing advisers, but it pays its chapter's VP.
    pub(crate) fn great_deed_points(&self) -> i32 {
        if self.view().rule_experiments.missions {
            return active(self.view())
                .find(|(_, d, _)| *d == Deed::GreatDeed)
                .map_or(0, |(m, _, _)| slot(m).vp() as i32);
        }
        legatum_core::goals::spec_in(self.view().rule_experiments, self.faction).vp as i32
    }

    pub(crate) fn wants_friends(&self) -> bool {
        self.mission_need(|d| matches!(d, Deed::Friends(_) | Deed::Abroad { .. })) > 0
    }

    pub(crate) fn mission_peace(&self) -> bool {
        self.mission_need(|d| matches!(d, Deed::Peace(_))) > 0
    }

    // Price a raid only inside a viable nearby campaign. The normal
    // forecast still pays for losses, retaliation and breaking treaties.
    pub(crate) fn raid_value(&self, c: &CityView) -> i32 {
        let n = self.mission_need(|d| matches!(d, Deed::Raid(_)));
        if n == 0 || c.owner.is_barbarian() {
            return 0;
        }
        let v = self.view();
        let other = v.team_of(c.owner);
        if self.war_side_strength(v.team, other, true)
            <= self.war_side_strength(other, v.team, false)
        {
            return 0;
        }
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

    pub(crate) fn mission_conquest(&self, c: &CityView) -> i32 {
        if c.owner.is_barbarian()
            || c.founder
                .is_some_and(|p| !p.is_barbarian() && self.view().same_team(p, self.view().me))
        {
            return 0;
        }
        active(self.view())
            .filter(|(_, d, p)| !p.done && p.need > p.have && matches!(d, Deed::Conquer(_)))
            .map(|(m, _, p)| (slot(m).vp() as i32 / (p.need - p.have)).max(1))
            .sum()
    }
}

#[cfg(test)]
#[path = "missions_tests.rs"]
mod tests;
