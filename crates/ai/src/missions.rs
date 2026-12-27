//! Mission decisions use only the engine's public slots, progress and city quotes.
use crate::scripted::Planner;
use legatum_core::missions::{self, Deed, DeedProgress, MissionView, Site, Slot, Status};
use legatum_core::view::{CityView, PlayerView, UnitView};
use legatum_core::{
    AiDifficulty, BuildingKind as B, Hex, ImprovementKind, IndustryProject, Order,
    ProductionItem as Item, Terrain, UnitKind, data,
};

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

fn bid(s: Slot, cost: i32) -> i32 {
    10_000 * s.vp() as i32 / cost.max(1)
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
        Site::Desert => h
            .within_iter(1)
            .any(|p| terrain(p) == Some(Terrain::Desert)),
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
            .filter(|u| u.level == legatum_core::goals::COLONIA_LEVEL - 1)
            .map(|u| u.id)
    }

    // Before the order takes effect the engine deliberately reports no
    // qualified founder. Don't spend that veteran on an ordinary city.
    pub(crate) fn colonia_candidate(&self) -> Option<&UnitView> {
        self.ctx.own_units.iter().copied().find(|u| {
            data::unit_class(u.kind) == Some(legatum_core::UnitClass::Melee)
                && u.level >= legatum_core::goals::COLONIA_LEVEL
        })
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
        if !self.plays_missions() {
            return 0;
        }
        self.view()
            .missions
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
            .collect::<std::collections::BTreeSet<_>>()
            .len() as i32;
        let rate = detail.yields.total.production.max(1);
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
                            35
                        } else {
                            0
                        }
                }
                Deed::Gift(_) | Deed::Treasury(_) => n / v.economy.gold_per_turn.total.max(3),
                Deed::Grow(_) | Deed::Reach(_) => {
                    detail.turns_to_grow.unwrap_or(15).max(1) + 5 * (n - 1)
                }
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
                        .map(|o|(o.cost-o.production_stored).max(0)).collect();
                    prices.sort();
                    production += prices.get(..n as usize)?.iter().sum::<i32>();
                    0
                }
                Deed::Abroad { units, .. } => {
                    // A running streak already proves access. Never reset
                    // it just because the field army is busy this turn.
                    if p.have > 0 {
                        wait = wait.max(n);
                        continue;
                    }
                    let targets = self.partner_land();
                    let distance = |u: &UnitView| {
                        targets.iter().any(|&h| {
                            u.pos.distance(h) <= u.max_moves.max(1) * 4
                                && self.ctx.reachable(u.pos, h)
                        })
                    };
                    let available = self
                        .ctx
                        .own_units
                        .iter()
                        .filter(|u| u.military && self.mission_spare(u) && distance(u))
                        .count();
                    if targets.len() < units as usize || available < units as usize {
                        return None;
                    }
                    n + 4 * (units - p.now.map_or(0, |x| x.0)).max(0)
                }
                Deed::Garrison { units, .. } => n + 3 * (units - p.now.map_or(0, |x| x.0)).max(0),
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
                Deed::Peace(_) => n + 10 * self.active_war_teams().len() as i32,
                Deed::Friends(_) => n * 10,

                Deed::GreatDeed => {
                    // A Colonia needs both a level-three founder and an
                    // unclaimed border site. Neither comes from the queue.
                    if legatum_core::goals::default_rule(self.faction)
                        == legatum_core::goals::GoalRule::Colonia
                    {
                        let founder = self.colonia_candidate()?;
                        if !v.tiles.iter().enumerate().any(|(i, t)| {
                            let h = self.ctx.hex_at(i);
                            t.explored
                                && self.ctx.reachable(founder.pos, h)
                                && legatum_core::settlement::known_legal_site(v, h)
                                && legatum_core::goals::known_colonia_site(v, h)
                        }) {
                            return None;
                        }
                    }
                    20
                }
                Deed::Build(_) | Deed::Link(_) | Deed::Fortify(_) | Deed::Road | Deed::Found(_) => {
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
                        }
                        15
                    }
                }
            };
            // With no partner, the earliest treaty can still be refused.
            // Price another negotiation window against self-sufficient routes.
            let access = if matches!(d, Deed::Friends(_))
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

    // A view has a start turn, not a last-progress turn. Only give up a
    // long-running counter at zero, with no present way to advance it, if
    // another branch actually needs this city. Recheck legality next turn.
    fn release_stalled(&self, m: &MissionView) -> bool {
        let v = self.view();
        if m.since.is_none_or(|t| v.turn.saturating_sub(t) < 35) {
            return false;
        }
        let Some(c) = self.ctx.own_cities.iter().find(|c| Some(c.id) == m.city) else {
            return false;
        };
        let blocked = active(v).any(|(a, d, p)| {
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
        });
        blocked
            && v.missions.iter().any(|other| {
                let goal = slot(other).mission(self.faction);
                other.player == v.me
                    && other.route != m.route
                    && other.status == Status::Available
                    && !other.cities.iter().any(|h| h.blocker.is_none())
                    && !v.missions.iter().any(|a| {
                        a.player == v.me && a.route == other.route && a.status == Status::Active
                    })
                    && goal.site.iter().all(|&site| match site {
                        Site::Capital => c.is_capital,
                        Site::Provincial => !c.is_capital,
                        Site::Small(n) => c.population <= n,
                        Site::Conquered => c.founder.is_some_and(|p| !v.same_team(v.me, p)),
                        _ => fits(v, c.pos, site),
                    })
                    && goal.deeds.iter().all(|d| {
                        matches!(
                            d,
                            Deed::Grow(_)
                                | Deed::Reach(_)
                                | Deed::Build(_)
                                | Deed::Fortify(_)
                                | Deed::Work(..)
                                | Deed::Treasury(_)
                                | Deed::Garrison { .. }
                                | Deed::Road
                                | Deed::Peace(_)
                        )
                    })
            })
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

    pub(crate) fn choose_missions(&mut self) {
        let v = self.view();
        let mut bids = std::collections::BTreeMap::new();
        let mut stop = Vec::new();
        for m in v.missions.iter().filter(|m| {
            m.player == v.me
                && matches!(m.status, Status::Available | Status::Lost | Status::Active)
        }) {
            let s = slot(m);
            if m.status == Status::Active {
                if self.release_stalled(m) {
                    stop.push(s);
                    continue;
                }
                let current = self
                    .ctx
                    .own_cities
                    .iter()
                    .find(|c| Some(c.id) == m.city)
                    .and_then(|c| self.mission_cost(c, s, &m.deeds));
                // Briefly losing sight of a raider is not a reason to reset a kill
                // counter. Hold a quiet site through a normal chapter's fighting window.
                let defend = s
                    .mission(self.faction)
                    .deeds
                    .iter()
                    .zip(&m.deeds)
                    .any(|(d, p)| {
                        matches!(d, Deed::Repel(_))
                            && !p.done
                            && (p.have > 0
                                || m.since.is_some_and(|t| v.turn.saturating_sub(t) < 20))
                    })
                    && self
                        .ctx
                        .own_cities
                        .iter()
                        .any(|c| Some(c.id) == m.city && c.hp * 2 >= c.max_hp);
                if current.is_some() || defend {
                    continue;
                }
                stop.push(s);
            }
            for host in m.cities.iter().filter(|h| h.blocker.is_none()) {
                if let Some(c) = self.ctx.own_cities.iter().find(|c| c.id == host.city)
                    && let Some(cost) = self.mission_cost(c, s, &host.deeds)
                {
                    bids.entry(host.city)
                        .or_insert_with(Vec::new)
                        .push((s, bid(s, cost)));
                }
            }
        }
        // Eight subsets of three routes. Allocate each city once, retaining the best
        // complete assignment even when two routes would prefer the same host.
        let mut plans = [(0, [None; missions::BRANCHES as usize]); 1 << missions::BRANCHES];
        for (city, choices) in bids {
            for (mask, (value, plan)) in plans.into_iter().enumerate().rev() {
                if mask != 0 && value == 0 {
                    continue;
                }
                for &(s, benefit) in &choices {
                    let i = usize::from(s.route - 1);
                    let next = mask | (1 << i);
                    if next != mask && plans[next].0 < value + benefit {
                        plans[next] = (value + benefit, plan);
                        plans[next].1[i] = Some((s, city));
                    }
                }
            }
        }
        let (_, plan) = plans.into_iter().max_by_key(|x| x.0).unwrap();
        for (s, city) in plan.into_iter().flatten() {
            self.orders.push(Order::PursueMission {
                chapter: s.chapter,
                route: s.route,
                city: Some(city),
            });
        }
        for s in stop
            .into_iter()
            .filter(|s| plan[usize::from(s.route - 1)].is_none())
        {
            self.orders.push(Order::PursueMission {
                chapter: s.chapter,
                route: s.route,
                city: None,
            });
        }
        if self.mission_need(|d| matches!(d, Deed::Treasury(_))) > 0 {
            self.age_card_savings = v.economy.gold;
            // Keep later upgrades and air purchases from consuming the accumulated
            // treasury on quiet turns. Under siege the emergency passes may spend it.
            if self.ctx.threat.iter().all(|&threat| threat == 0)
                && self.active_defend_operation().is_none()
            {
                self.allocation.gold_floor = self.allocation.gold_floor.max(v.economy.gold);
            }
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

    pub(crate) fn mission_production(&mut self) {
        use crate::victory::goals::GoalNeed;
        let v = self.view();
        for (i, &c) in self.ctx.own_cities.iter().enumerate() {
            let Some(detail) = c.detail.as_ref() else {
                continue;
            };
            let busy = self
                .orders
                .iter()
                .any(|o| matches!(o, Order::SetProduction{city,..} if *city==c.id));
            if busy
                || self.ctx.threat[i] > 0
                || (detail
                    .producing
                    .is_some_and(crate::production::is_military_unit)
                    && matches!(
                        self.routed_plan().map(|plan| &plan.kind),
                        Some(crate::plan::PlanKind::Campaign { .. })
                    ))
                || detail.resistance > 0
                || self.defend_controls_production(c.id)
                || c.hp * 2 < c.max_hp
            {
                continue;
            }
            let mut wishes = Vec::new();
            for (m, d, p) in active(v).filter(|(_, _, p)| !p.done) {
                let home = m.city == Some(c.id);
                let mut want = |item, value| wishes.push((item, value));
                match d {
                    Deed::GreatDeed => {
                        // Price the existing goal adviser’s actual steps in every
                        // eligible city, even when the host is elsewhere.
                        for o in &detail.options {
                            if let Item::Building { building } = o.item {
                                let bonus =
                                    if building == B::Agoge && self.agoge_site() == Some(c.id) {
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
                    Deed::Road | Deed::Link(_) if !home => {
                        if self
                            .ctx
                            .own_cities
                            .iter()
                            .any(|city| Some(city.id) == m.city && city.pos.distance(c.pos) <= 10)
                        {
                            want(building(B::Roadworks), 45);
                        }
                    }
                    _ if !home => continue,
                    Deed::Grow(_) | Deed::Reach(_) => {
                        want(building(B::Granary), 65);
                        want(
                            Item::Project {
                                project: IndustryProject::Food,
                            },
                            32,
                        );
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
                            if matches!(o.item,Item::Improvement{improvement,..} if improvement==kind)
                            {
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
                    Deed::Garrison { units, .. }
                        if self.ctx.own_units.iter().filter(|u| u.military).count()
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
            let best = wishes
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
                .max_by_key(|x| x.0);
            if let Some((_, item)) = best
                && (detail.producing != Some(item) || matches!(item, Item::Project { .. }))
                && (detail.producing.is_none()
                    || matches!(detail.producing, Some(Item::Project { .. }))
                    || detail.turns_to_complete.is_none_or(|t| t > 3))
            {
                self.orders.push(Order::SetProduction { city: c.id, item });
            }
        }
    }

    pub(crate) fn starting_great_deed(&self) -> bool {
        self.orders.iter().any(|o| {
            let Order::PursueMission {
                chapter,
                route,
                city: Some(_),
            } = o
            else {
                return false;
            };
            Slot::new(*chapter, *route)
                .is_some_and(|s| s.mission(self.faction).deeds.contains(&Deed::GreatDeed))
        })
    }

    pub(crate) fn mission_spare(&self, u: &UnitView) -> bool {
        let v = self.view();
        u.hp >= 60
            && u.occupation_lock.is_none()
            && !self.unit_protected_by_allocation(u.id)
            && !self
                .campaigns
                .active
                .as_ref()
                .is_some_and(|a| a.committed.contains(&u.id))
            && !self
                .ctx
                .own_cities
                .iter()
                .enumerate()
                .any(|(i, c)| self.ctx.threat[i] > 0 && u.pos.distance(c.pos) <= u.max_moves + 1)
            && !self.ctx.enemy_cities.iter().any(|c| {
                !c.owner.is_barbarian()
                    && v.at_war(v.me, c.owner)
                    && u.pos.distance(c.pos) <= u.max_moves + 2
            })
    }

    fn partner_land(&self) -> Vec<Hex> {
        let v = self.view();
        v.tiles
            .iter()
            .enumerate()
            .filter_map(|(i, t)| {
                if !t.owner.is_some_and(|o| self.partner(o)) || !self.ctx.is_passable_land(i) {
                    return None;
                }
                let h = self.ctx.hex_at(i);
                (!v.cities.iter().any(|c| c.pos == h) && self.exposure_at(h) == 0).then_some(h)
            })
            .collect()
    }

    pub(crate) fn mission_troops(&mut self, army: &[&UnitView]) {
        self.assign_mission_troops(army, false);
    }

    pub(crate) fn assign_mission_troops(&mut self, army: &[&UnitView], scouts: bool) {
        let v = self.view();
        for (m, d, p) in active(v) {
            let Some(city) = v.cities.iter().find(|c| Some(c.id) == m.city) else {
                continue;
            };
            if p.done && matches!(d, Deed::Abroad { .. } | Deed::Garrison { .. }) {
                continue;
            }
            let mut targets = match d {
                Deed::Abroad { .. } => self.partner_land(),
                _ if scouts => continue,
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
                .filter(|u| {
                    qualifies(u, d, m.since)
                        && (!matches!(d, Deed::Abroad { .. }) || self.mission_spare(u))
                })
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
                    if targets.contains(&u.pos) && !self.orders.iter().any(|o|matches!(o,Order::MoveUnit{unit,..}|Order::MoveUnitPath{unit,..} if *unit==u.id)) {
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
        if n <= 0 || c.owner.is_barbarian() {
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
