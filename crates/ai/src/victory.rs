//! Endgame investments, compared by public VP gained per estimated turn. These are plans,
//! not promised points: opponents can move or grow before an item completes.
//! Reaching the VP target doesn't end the game: it starts a public hold that rivals get
//! `data::VP_HOLD_TURNS` turns to break: VP above the target (margin) keeps its value
//! while holding (`missing` is at least 1), and the plan layer prices what risks it.
//! Only our fogged view, public standings and the same faction rules available to players
//! enter the estimates. The opening and tactical defense keep their existing priorities.

use crate::goal_actions::GREAT_DEED_WEIGHT;
use crate::scripted::Planner;
use legatum_core::data;
use legatum_core::missions::MISSION_VP;
use legatum_core::view::{CityView, ProductionOption};
use legatum_core::{BuildingKind, CityId, Faction, Order, ProductionItem, UnitKind};
use std::collections::BTreeSet;

pub(crate) mod goals;

impl Planner<'_> {
    /// The 1 VP this seat would hold by capturing a rival's original capital (rules 50: held while
    /// it owns the city, lost if retaken or razed). Public score sources and original ownership
    /// make this exact even if it changed hands.
    pub(crate) fn capital_capture_vp(&self, city: &CityView) -> i32 {
        let my_team = self
            .view()
            .players
            .iter()
            .find(|p| p.id == self.ctx.me)
            .map(|p| p.team);
        let founder_team = city.original_capital_of.and_then(|f| {
            self.view()
                .players
                .iter()
                .find(|p| p.id == f)
                .map(|p| p.team)
        });
        if !city.original_capital
            || self.frees_city(city)
            || city.original_capital_of == Some(self.ctx.me)
            || (my_team.is_some() && founder_team == my_team)
            || city.owner == self.ctx.me
            || self.view().players.iter().any(|p| {
                p.id == self.ctx.me
                    && p.vp_sources.iter().any(|(source, _)| {
                        matches!(source,
                    legatum_core::VpSource::CapitalTaken { capital } if *capital == city.id)
                    })
            })
        {
            0
        } else {
            1
        }
    }

    pub(crate) fn own_original_capital(&self, city: &CityView) -> bool {
        city.original_capital_of == Some(self.ctx.me)
    }

    pub(crate) fn goal_pending(&self) -> bool {
        self.view().players.iter().any(|p| {
            p.id == self.ctx.me
                && !p.faction_goal_done
                && crate::missions::goal_on(self.view(), p.rule())
        })
    }

    /// Switzerland: the live hoard scores right now. Spending below it loses the VP, so while it
    /// is held the ordinary Gold reserve is the hoard itself.
    pub(crate) fn hoard_held(&self) -> bool {
        self.faction == Faction::Switzerland
            && self.view().faction_goal.as_ref().is_some_and(|g| g.done)
            && legatum_core::missions::great_deed_allowed(self.view(), self.faction)
    }

    /// The same technology choice and research value used when the AI spends a free pick.
    pub(crate) fn greece_captive_tech_value(&self, city: &legatum_core::view::CityView) -> i32 {
        if self.decisions.greece_captive_attack == 0 || !city.greece_captive_tech {
            return 0;
        }
        crate::goal_actions::pick_free_techs(self.view(), 1, |t| self.tech_value(t))
            .first()
            .map_or(0, |t| {
                self.tech_value(*t) * self.decisions.greece_captive_attack / 100
            })
    }

    pub(crate) fn diwan_guard_city(&self, city: &legatum_core::view::CityView) -> bool {
        self.view()
            .imperial_diwans
            .iter()
            .any(|d| d.holder == self.ctx.me && d.city == city.id)
    }

    /// Live points a city capture actually transfers or removes. Permanent points stay
    /// scored. This is kept separate from the tactical capture bounty: the win model needs
    /// the two teams' VP changed, not a single blended city value.
    pub(crate) fn capture_goal_swing(&self, city: &CityView) -> (i32, i32) {
        if self.decisions.vp_denial == 0
            || city.owner.is_barbarian()
            || self.view().same_team(self.view().me, city.owner)
        {
            return (0, 0);
        }
        let v = self.view();
        // Taking back our own capital can end a rival's hold even though we earn
        // nothing. The captor's gain is already counted by capital_capture_vp.
        let denied = v.players.iter().find(|p| p.id == city.owner)
            .and_then(|p| p.vp_sources.iter().find_map(|(source, vp)| {
                matches!(source, legatum_core::VpSource::CapitalTaken { capital } if *capital == city.id)
                    .then_some(*vp as i32)
            })).unwrap_or(0);
        // Captured capitals and held missions are the only VP that change hands.
        let (own, held) = self.mission_capture_swing(city);
        (own, denied + held)
    }

    /// A mission a rival has under way in this city: taking the city ends it. That it is under
    /// way is public; its progress is not.
    pub(crate) fn rival_mission_denial(&self, city: &CityView) -> i32 {
        let v = self.view();
        let under_way = !city.owner.is_barbarian()
            && !v.same_team(v.me, city.owner)
            && v.missions.iter().any(|m| {
                m.player == city.owner
                    && m.city == Some(city.id)
                    && m.status == legatum_core::missions::Status::Active
            });
        if under_way {
            self.decisions.vp_denial
        } else {
            0
        }
    }

    /// Whether capturing `city` sacks it: the Celtic sack never touches a city we founded
    /// (designer, 2026-11-14) or an original capital (#2044, rules 160), both of which are kept.
    pub(crate) fn sacks_city(&self, city: &CityView) -> bool {
        self.sacks()
            && city.founder != Some(self.ctx.me)
            && !city.original_capital
            && !legatum_core::forecast::returns_home(self.view(), city)
    }

    /// Limited wars: whether taking `city` only frees it for its legal owner, so we keep nothing.
    pub(crate) fn frees_city(&self, city: &CityView) -> bool {
        city.freed_for.is_some()
    }

    /// Gold the Celtic AI expects a capture to bring: 60 per population, the exact amount the
    /// forecast shows (`economy::celts_sack_gold`). A kept city brings nothing here.
    pub(crate) fn sack_gold_value(&self, city: &CityView) -> i32 {
        if self.sacks_city(city) && self.rule_on(legatum_core::experiments::FactionRule::CeltsSack)
        {
            legatum_core::economy::celts_sack_gold(city.population)
        } else {
            0
        }
    }

    pub(crate) fn sacks(&self) -> bool {
        self.faction == Faction::Celts
            && self.rule_on(legatum_core::experiments::FactionRule::CeltsNoKeep)
    }

    /// VP a sack of `city` brings through the warband camp it raises: the camp stands on a free
    /// tile within `SACK_CAMP_RADIUS` of the ruins, and it completes Raise the Warbands when it
    /// lands in the territory of the one city of ours that has no camp yet while the goal is not
    /// held. Zero otherwise; the camp's raids and denied tiles are not priced.
    pub(crate) fn sack_camp_vp(&self, city: &CityView) -> i32 {
        use legatum_core::rules::barbarians::{RITE_MIN_CAMP_DISTANCE, SACK_CAMP_RADIUS};
        let v = self.view();
        if !self.sacks_city(city)
            || !self.rule_on(legatum_core::experiments::FactionRule::CeltsSack)
            || v.faction_goal.as_ref().is_none_or(|g| g.done)
        {
            return 0;
        }
        let camps: Vec<legatum_core::Hex> = v.barbarian_camps.iter().map(|c| c.pos).collect();
        let campless: Vec<&CityView> = self
            .ctx
            .own_cities
            .iter()
            .copied()
            .filter(|c| {
                c.detail
                    .as_ref()
                    .is_some_and(|d| !d.territory.iter().any(|h| camps.contains(h)))
            })
            .collect();
        let [last] = campless.as_slice() else {
            return 0;
        };
        let reaches = last.detail.as_ref().is_some_and(|d| {
            d.territory.iter().any(|h| {
                h.distance(city.pos) <= SACK_CAMP_RADIUS
                    && *h != city.pos
                    && camps
                        .iter()
                        .all(|c| c.distance(*h) >= RITE_MIN_CAMP_DISTANCE)
            })
        });
        if reaches { GREAT_DEED_WEIGHT as i32 } else { 0 }
    }

    /// Gene `sack_commit`: a Celtic Contain war is declared only with a funded siege route to a
    /// named city, as Sparta's is (`contain_commit`): a war the Celts cannot pay for in
    /// sacks costs them their Raise the Warbands camps and their cities for nothing.
    pub(crate) fn sack_commits(&self) -> bool {
        self.sacks() && self.decisions.sack_commit > 0
    }

    /// VP the owner of `city` loses when we sack it: the missions and captured capital it scores
    /// only while it holds the city.
    pub(crate) fn sack_vp_denied(&self, city: &legatum_core::view::CityView) -> i32 {
        let v = self.view();
        if city.owner.is_barbarian() || v.team_of(city.owner) == v.team {
            return 0;
        }
        if self.decisions.vp_denial > 0 {
            return self.capture_goal_swing(city).1;
        }
        self.held_points(city)
    }

    /// How much softer `city` is for what its owner has given up: veterans retired, a tomb being
    /// built, or no citizens left to conscript.
    pub(crate) fn weakness_value(&self, city: &legatum_core::view::CityView) -> i32 {
        let v = self.view();
        // A working Egypt's cities build nothing until its tomb stands (`goal_cities.rs`).
        let mut weakness = self.retired_army_weakness_value(city) + self.tomb_weakness_value(city);
        if v.team_of(city.owner) == v.team {
            return weakness;
        }
        // A pop-1 Russian city cannot conscript defenders.
        if v.faction_of(city.owner) == Faction::Russia
            && city.population <= 1
            && !v
                .rule_experiments
                .rule_off(legatum_core::experiments::FactionRule::RussiaConscription)
        {
            weakness += 60;
        }
        weakness
    }

    pub(crate) fn saving_wins(&self) -> bool {
        self.faction == Faction::Switzerland
            && self.goal_pending()
            && self
                .view()
                .standings
                .iter()
                .any(|s| s.team == self.view().team && s.vp + MISSION_VP >= s.target)
    }

    pub(crate) fn saving_for_goal(&self) -> bool {
        if self.faction != Faction::Switzerland {
            return false;
        }
        if self.hoard_held() {
            return true;
        }
        if !self.goal_pending() {
            return false;
        }
        let income = self.view().economy.gold_per_turn.total;
        let goal = legatum_core::goals::SWISS_HOARD_GOLD;
        let horizon =
            (legatum_core::data::EXPECTED_GAME_TURNS.saturating_sub(self.view().turn) as i32).min(
                if self.difficulty == legatum_core::AiDifficulty::Normal
                    && self.decisions.swiss_hoard_any_war > 0
                {
                    40
                } else {
                    300
                },
            );
        self.saving_wins()
            || (income > 0
                && (self.gold_left + income >= goal
                    || (self.ctx.own_cities.len() >= 2
                        && self.gold_left + income * horizon >= goal)))
    }

    pub(crate) fn pursuing_victory(&self) -> bool {
        let v = self.view();
        self.campaigns.plan.posture == Some(crate::plan::Posture::Victory)
            || (self.difficulty == legatum_core::AiDifficulty::Normal
                && v.turn >= self.decisions.victory_close_turn as u32
                && v.standings
                    .iter()
                    .any(|s| s.team == v.team && s.target.saturating_sub(s.vp) <= 4))
            || self.endgame_victory_planning()
    }

    fn endgame_victory_planning(&self) -> bool {
        let v = self.view();
        v.turn >= self.decisions.endgame_victory_turn as u32
            && v.standings.iter().any(|s| {
                s.team == v.team
                    && (s.target.saturating_sub(s.vp) <= 2
                        || v.turn >= legatum_core::data::EXPECTED_GAME_TURNS)
            })
    }

    /// Make one investment at a time, in the city that can deliver it soonest. Threatened
    /// cities use the defense forecast.
    pub(crate) fn plan_victory(&mut self) {
        let v = self.view();
        if !self.pursuing_victory() {
            return;
        }
        let Some(standing) = v.standings.iter().find(|s| s.team == v.team) else {
            return;
        };
        let missing = standing.target.saturating_sub(standing.vp).max(1);
        let combat = |item| matches!(item, ProductionItem::Unit { unit } if !matches!(unit, UnitKind::Scout | UnitKind::Settler));
        let committed_army = self
            .ctx
            .own_units
            .iter()
            .filter(|u| u.military && u.kind != UnitKind::Scout)
            .count()
            + self
                .ctx
                .own_cities
                .iter()
                .filter(|c| {
                    c.detail
                        .as_ref()
                        .and_then(|d| d.producing)
                        .is_some_and(combat)
                })
                .count();
        let minimum = self.ctx.own_cities.len()
            + usize::from(
                self.difficulty == legatum_core::AiDifficulty::Normal
                    && self.ctx.own_cities.len() >= 3,
            );
        let score = |points: u32, turns: i32| {
            if turns < 1 || turns > self.turns_remaining() {
                0
            } else {
                points.min(missing) as i32 * 10_000 / (turns + 8)
            }
        };
        // Avoid spending Gold to race a Swiss hoard point due next turn.
        let mut best_score = 0;
        if self.faction == Faction::Switzerland
            && self.goal_pending()
            && v.economy.gold_per_turn.total > 0
        {
            let remaining = (legatum_core::goals::SWISS_HOARD_GOLD - self.gold_left).max(0);
            let income = v.economy.gold_per_turn.total;
            best_score = best_score.max(score(
                MISSION_VP,
                ((remaining + income - 1) / income).max(1),
            ));
        }
        let mut best = None;
        let mut best_cost = 0;
        for (ci, c) in self.ctx.own_cities.iter().enumerate() {
            let d = c.detail.as_ref().expect("own city");
            if d.resistance > 0
                || self.defend_controls_production(c.id)
                || self.orders.iter().any(|o| {
                    matches!(o,
                    Order::SetProduction { city, .. } | Order::BuyItem { city, .. } if *city == c.id)
                })
            {
                continue;
            }
            for opt in &d.options {
                // An investment must not become a second defensive buying path that bypasses
                // the emergency forecast.
                if self.ctx.threat[ci] > self.local_defense(c) {
                    continue;
                }
                // Every option's turn forecast counts its own banked and unassigned Production.
                if opt.turns < 1 {
                    continue;
                }
                let (points, delay) = self.production_points(c, opt);
                if points == 0 {
                    continue;
                }
                // Optional investments must not bypass the city planner's defense
                // floor or make an undeveloped colony spend decades on another settler.
                // A concrete investment that reaches the target may: it starts the hold.
                if points < missing
                    && (committed_army < minimum
                        || (opt.item
                            == (ProductionItem::Unit {
                                unit: UnitKind::Settler,
                            })
                            && self.ctx.own_cities.len() >= 2
                            && !data::has_building(&d.buildings, BuildingKind::Workshop)))
                {
                    continue;
                }
                let upkeep = match opt.item {
                    ProductionItem::Unit { unit } if data::pays_upkeep(unit) => {
                        self.marginal_military_upkeep()
                    }
                    _ => 0,
                };
                let buffer = (-v.economy.gold_per_turn.total + upkeep).max(0) * 40;
                let mut reserve = if points >= missing && self.faction != Faction::Switzerland {
                    buffer
                } else {
                    self.gold_reserve().max(buffer)
                };
                if self.faction == Faction::Switzerland
                    && (self.goal_pending() || self.hoard_held())
                {
                    // Purchases resolve before the treasury goal check. Preserve
                    // its threshold (held or still to bank) even when this turn's income
                    // is negative.
                    reserve = reserve.max(
                        legatum_core::goals::SWISS_HOARD_GOLD
                            .saturating_sub(v.economy.gold_per_turn.total.min(0)),
                    );
                }
                if upkeep > 0 && self.gold_left < buffer {
                    continue;
                }
                let buy = opt
                    .buy_cost
                    .filter(|_| opt.buy_block.is_none())
                    .filter(|cost| *cost > 0 && self.gold_left - cost >= reserve && opt.turns > 1);
                // An optional estimate must not continually interrupt a Workshop,
                // garrison or growing colony. Independent purchases preserve the queue;
                // only an investment that can actually win may redirect construction.
                if points < missing
                    && buy.is_none()
                    && !d.governed
                    && d.producing.is_some_and(|item| item != opt.item)
                {
                    continue;
                }
                let turns = if buy.is_some() { 1 } else { opt.turns } + delay;
                let value = score(points, turns);
                let cost = buy.unwrap_or(0);
                if value > best_score || (value == best_score && cost < best_cost) {
                    best_score = value;
                    best_cost = cost;
                    best = Some((c.id, opt.item, d.producing != Some(opt.item), buy));
                }
            }
        }
        if let Some((city, item, start, buy)) = best {
            if start && buy.is_none() {
                self.orders.push(Order::SetProduction { city, item });
            }
            if let Some(cost) = buy {
                self.gold_left -= cost;
                self.orders.push(Order::BuyItem { city, item });
            }
        }
    }

    /// Public, local progress toward our own victory, rather than only punishing the VP
    /// leader. Population and the city's immediate ring are known; unseen buildings and
    /// distant territory are not. Occupation/resistance and any missing granary still cost
    /// time, so this ranks campaigns without relaxing their combat safety threshold.
    pub(crate) fn conquest_victory_value(&self, city: &CityView) -> i32 {
        if self.plays_missions() && !self.frees_city(city) {
            self.mission_conquest(city)
        } else {
            0
        }
    }

    fn production_points(&self, city: &CityView, opt: &ProductionOption) -> (u32, i32) {
        let d = city.detail.as_ref().expect("own city");
        let mut delay = 0;
        match opt.item {
            ProductionItem::Project { .. } | ProductionItem::Improvement { .. } => {}
            ProductionItem::Unit {
                unit: UnitKind::Settler,
            } => {
                let pending = self
                    .ctx
                    .own_units
                    .iter()
                    .any(|u| u.kind == UnitKind::Settler)
                    || self.ctx.own_cities.iter().any(|c| {
                        c.id != city.id
                            && c.detail
                                .as_ref()
                                .is_some_and(|d| d.producing == Some(opt.item))
                    });
                if pending || (city.population < 2 && d.turns_to_grow.is_none_or(|g| g > opt.turns))
                {
                    return (0, 0);
                }
                let mut best: Option<(i32, legatum_core::Hex)> = None;
                if let Some(ci) = self.ctx.view.index(city.pos)
                    && self.ctx.move_region[ci] != 0
                {
                    let c_region = self.ctx.move_region[ci];
                    let w = self.ctx.view.width;
                    let h_dim = self.ctx.view.height;
                    let max_dist = self.decisions.settler_max_site_distance;
                    let min_score = self.decisions.settler_min_site_score;
                    legatum_core::settlement::for_each_within(w, h_dim, ci, max_dist, |i| {
                        if self.ctx.danger[i] || self.ctx.move_region[i] != c_region {
                            return;
                        }
                        if let Some(s) = self.ctx.site_score.get(i)
                            && s >= min_score
                        {
                            let h = self.ctx.hex_at(i);
                            let cand = (city.pos.distance(h), h);
                            if best.is_none_or(|b| cand < b) {
                                best = Some(cand);
                            }
                        }
                    });
                }
                let Some((dist, _)) = best else {
                    return (0, 0);
                };
                delay = dist + 2;
            }
            ProductionItem::Unit { .. } => return (0, 0),
            ProductionItem::Building { building } | ProductionItem::Wonder { building, .. } => {
                if legatum_core::data::has_building(&d.buildings, building)
                    || !self.building_slot_available(city.id, building, &[])
                {
                    return (0, 0);
                }
                return (self.mission_finished_by(city, building), delay);
            }
        }
        (0, delay)
    }

    /// Reserve core's shared slots across existing buildings, effective queues and every
    /// selected step. Continuing an existing queue consumes its slot only once.
    fn building_slot_available(
        &self,
        city: CityId,
        building: BuildingKind,
        planned: &[(CityId, BuildingKind)],
    ) -> bool {
        let Some(limit) = data::building_empire_limit(building) else {
            return true;
        };
        let mut committed = BTreeSet::new();
        for c in (self.ctx.own_cities.iter()).filter(|c| c.occupied_from.is_none()) {
            let d = c.detail.as_ref().expect("own city");
            if limit.includes_built {
                for &built in &d.buildings {
                    if limit.buildings.contains(&built) {
                        committed.insert((c.id, built));
                    }
                }
            }
            // A pending SetProduction replaces the whole plan; otherwise the saved queue
            // (e.g. inherited from a human seat) also holds core's shared slots.
            let pending = self.orders.iter().rev().find_map(|o| match o {
                Order::SetProduction { city, item } if *city == c.id => Some(*item),
                _ => None,
            });
            let plan: Vec<ProductionItem> = match pending {
                Some(item) => vec![item],
                None => d
                    .producing
                    .into_iter()
                    .chain(d.production_queue.iter().copied())
                    .collect(),
            };
            for item in plan {
                if let ProductionItem::Building { building } = item
                    && limit.buildings.contains(&building)
                {
                    committed.insert((c.id, building));
                }
            }
        }
        for &(city, building) in planned {
            if limit.buildings.contains(&building) {
                committed.insert((city, building));
            }
        }
        committed.insert((city, building));
        committed.len() <= limit.max
    }

    pub(crate) fn building_completes_goal(&self, city: &CityView, building: BuildingKind) -> bool {
        match self.faction {
            Faction::Germany => self.factory_completes_goal(city, building),
            Faction::India => building == BuildingKind::ImperialDiwan,
            // The existing reserve, research, scout and formation planners pursue the other
            // goals; a building alone cannot finish those movement/exploration conditions.
            _ => false,
        }
    }
}

#[cfg(test)]
mod celts_capital_tests {
    use crate::fixture::{ENEMY, ME, ViewBuilder, off};
    use crate::knobs::Knobs;
    use crate::scripted::Planner;
    use legatum_core::{AiDifficulty, Faction};

    #[test]
    fn celts_ai_keeps_original_capital_and_sacks_non_capital() {
        let mut v = ViewBuilder::new(16, 12)
            .faction(Faction::Celts)
            .city_with_detail(1, ME, off(3, 5), 3)
            .city(2, ENEMY, off(8, 5), 4)
            .city(3, ENEMY, off(11, 5), 4)
            .build();
        v.cities[1].original_capital = true;
        v.cities[2].original_capital = false;

        let p = Planner::new(
            &v,
            Knobs::for_faction_difficulty(Faction::Celts, AiDifficulty::Normal),
            Faction::Celts,
            1,
        );
        let cap = &v.cities[1];
        let non_cap = &v.cities[2];

        assert!(!p.sacks_city(cap), "original capitals are kept, not sacked");
        assert!(p.sacks_city(non_cap), "non-capitals are still sacked");
        assert_eq!(p.sack_gold_value(cap), 0);
        assert_eq!(p.sack_gold_value(non_cap), 240);
    }
}
