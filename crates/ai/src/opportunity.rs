//! Opportunistic strikes: declare war on a neighbour and take its city when the force nearby
//! can capture it within a few turns and the gain clearly beats the expected losses and the
//! risk of retaliation.
//!
//! The user's rush scenarios (2026-10-04) found the gap: four Sparta units next to an
//! unwalled one-city neighbour at Peace waited six turns for a second Archer, because
//! readiness was a fixed recipe (two ranged and two melee units). Here readiness is a
//! forecast: the same combat forecasts the engine shows a player, played out over a few
//! rounds of fire and assault from the assault tiles the force can reach. Value decides,
//! never a recipe, and the evidence is the PlayerView only (a fogged city is assumed to hold
//! one fortified Spearman).

use crate::analysis::{city_power, defense_power, threat_power};
use crate::production::city_keep_value;
use crate::scripted::Planner;
use legatum_core::data;
use legatum_core::diplomacy::RelationState;
use legatum_core::rules::movement::can_step;
use legatum_core::view::{CityView, PlayerView, UnitView};
use legatum_core::{
    AttackMode, CityId, Faction, Hex, Order, PlayerId, TeamId, UnitId, UnitKind,
    forecast_attack_mode_quiet, forecast_city_strike_quiet,
};
use std::collections::BTreeSet;

/// Gold the Celtic AI expects a capture to bring: 60 per population, the exact amount the
/// forecast shows (`economy::celts_sack_gold`). Other factions keep cities and take nothing here.
pub(crate) fn sack_gold_value(
    rules: legatum_core::experiments::RuleExperiments,
    city: &CityView,
    captor: Faction,
    me: legatum_core::PlayerId,
) -> i32 {
    use legatum_core::experiments::FactionRule;
    // A city we founded comes home intact (designer, 2026-11-14) and original capitals cannot be
    // razed (#2044, rules 160): neither is sacked.
    if captor != Faction::Celts
        || city.founder == Some(me)
        || city.original_capital
        || rules.rule_off(FactionRule::CeltsNoKeep)
        || rules.rule_off(FactionRule::CeltsSack)
    {
        return 0;
    }
    legatum_core::economy::celts_sack_gold(city.population)
}

/// Units below this health don't join a strike.
const STRIKE_MIN_HP: i32 = 50;
/// A stand-in for an unseen garrison.
const PHANTOM: UnitId = UnitId(u32::MAX);

#[derive(Clone, Debug)]
pub(crate) struct Strike {
    pub team: TeamId,
    pub city: CityId,
    pub pos: Hex,
    /// The units the forecast used, each with its assault tile.
    pub force: Vec<(UnitId, Hex)>,
    /// Forecast turns to capture, approach included.
    pub turns: i32,
    pub gain: i32,
    pub cost: i32,
}

pub(crate) struct Siege {
    pub turns: i32,
    /// Expected Production lost: whole units for the dead; health heals, so damage counts
    /// half its share of the unit's cost (the turns spent healing).
    pub losses: i32,
}

pub(crate) fn legal_declaration(v: &PlayerView, team: TeamId) -> bool {
    v.diplomacy.actions.iter().any(|a| {
        a.order
            == Order::DeclareWar {
                against: team,
                breach: false,
            }
            && a.blocked_reason.is_none()
    })
}

fn garrison_at(v: &PlayerView, at: Hex) -> Option<UnitId> {
    v.units
        .iter()
        .filter(|u| u.pos == at && u.military && v.at_war(v.me, u.owner))
        .min_by_key(|u| u.id)
        .map(|u| u.id)
}

/// Turns for `u` to walk `path` (excluding its start), with moves refreshed each turn.
fn walk_turns(v: &PlayerView, u: &UnitView, path: &[Hex]) -> Option<i32> {
    let mut turns = if path.is_empty() { 0 } else { 1 };
    let mut moves = u.max_moves;
    for &h in path {
        if v.tile(h)?.terrain == Some(legatum_core::Terrain::Coast) {
            return None;
        }
        let cost = v.tile_move_cost_for(u.owner, h)?;
        if !can_step(moves, u.max_moves, cost) {
            turns += 1;
            moves = u.max_moves;
        }
        moves = (moves - cost).max(0);
    }
    Some(turns)
}

impl Planner<'_> {
    /// Capture clock for an existing, visible wartime objective. The same combat rollout
    /// used for a new strike determines whether waiting past the treasury deadline works.
    pub(crate) fn campaign_siege_estimate(
        &self,
        city: &CityView,
        committed: &[UnitId],
    ) -> Option<(i32, i32)> {
        if !city.visible || !self.view().at_war(self.view().me, city.owner) {
            return None;
        }
        let force: Vec<_> = self
            .strike_force(self.view(), city)
            .into_iter()
            .filter(|(u, _, _)| committed.contains(&u.id))
            .collect();
        if let Some(siege) = self.forecast_siege(self.view(), city, &force) {
            return Some((siege.turns, siege.losses));
        }
        // The local assault can fail while a prized wall is still capturable with
        // committed reinforcements. Use the same full-force forecast for value,
        // funding and continuation as the one that justified the campaign.
        (self.sparta_walled_prize(city) || self.sparta_opening_byzantium(city))
            .then(|| self.campaign_forecast(city, Some(committed)))
            .flatten()
            .map(|f| (f.turns, f.losses))
    }

    /// The best strike open to us this turn, against a team we are at war with or may
    /// legally declare on. Computed once per planning pass.
    pub(crate) fn opportunity_strike(&self) -> Option<&Strike> {
        self.strike_plan
            .get_or_init(|| self.choose_strike())
            .as_ref()
            .filter(|strike| {
                self.campaigns
                    .active
                    .as_ref()
                    .is_none_or(|c| c.target == strike.city)
            })
    }

    /// A strike against `team` that is worth declaring for (or pressing, at war).
    pub(crate) fn strike_against(&self, team: TeamId) -> Option<&Strike> {
        self.opportunity_strike().filter(|s| s.team == team)
    }

    fn choose_strike(&self) -> Option<Strike> {
        // Fast rollout policy: no strike forecasts.
        if self.fast >= 1 {
            return None;
        }
        let v = self.view();
        // Gene `strike_eagerness`: how much a faction's story makes it want an early strike, as a
        // percent on the gain (Sparta and Mongols favour early strikes).
        let identity = self.decisions.strike_eagerness;
        if v.diplomacy.legacy || self.ctx.own_cities.is_empty() {
            return None;
        }
        let eagerness = 60 + self.knobs.aggression + identity;
        let mut teams = BTreeSet::new();
        for c in &v.cities {
            if !c.owner.is_barbarian()
                && !v.same_team(v.me, c.owner)
                && v.players.iter().any(|p| p.id == c.owner && p.alive)
            {
                teams.insert(v.team_of(c.owner));
            }
        }
        let mut best: Option<Strike> = None;
        for team in teams {
            let at_war = v.teams_at_war(v.team, team);
            if !at_war && !legal_declaration(v, team) {
                continue;
            }
            // No unit of ours could join a strike on any of its cities: nothing to evaluate
            // (every force would be empty), so skip building its prospective view.
            if !v.cities.iter().any(|c| {
                v.team_of(c.owner) == team
                    && self
                        .ctx
                        .own_units
                        .iter()
                        .any(|u| self.could_strike(u, c.pos, self.decisions.approach_turns))
            }) {
                continue;
            }
            let prospective_rc;
            let prospective: &PlayerView = if at_war {
                v
            } else {
                let Some(war_v) = self.war_view_with(team) else {
                    continue;
                };
                prospective_rc = war_v;
                &prospective_rc
            };
            for city in v.cities.iter().filter(|c| v.team_of(c.owner) == team) {
                let Some(strike) = self.evaluate_strike(prospective, team, city, eagerness) else {
                    continue;
                };
                let better = best.as_ref().is_none_or(|b| {
                    (
                        strike.gain - strike.cost,
                        -strike.turns,
                        std::cmp::Reverse(strike.city),
                    ) > (b.gain - b.cost, -b.turns, std::cmp::Reverse(b.city))
                });
                if better {
                    best = Some(strike);
                }
            }
        }
        best
    }

    fn evaluate_strike(
        &self,
        prospective: &PlayerView,
        team: TeamId,
        city: &CityView,
        eagerness: i32,
    ) -> Option<Strike> {
        let v = self.view();
        let force = self.strike_force(prospective, city);
        if !force
            .iter()
            .any(|(u, _, _)| crate::composition::charges(u.kind))
        {
            return None;
        }
        let siege = self.forecast_siege(prospective, city, &force)?;
        // Do not open a new war when the public treasury forecast runs out before
        // the capture. Post-capture resistance can be funded by changing city
        // production or trimming uncommitted forces as the campaign unfolds.
        // Existing wars still get the choice to assault now or withdraw.
        if !v.teams_at_war(v.team, team)
            && self.campaign_deadline().is_some_and(|deadline| {
                deadline <= v.turn.saturating_add(siege.turns.max(0) as u32)
            })
        {
            return None;
        }
        let base = city_keep_value(city);
        let last_city = v
            .players
            .iter()
            .find(|p| p.id == city.owner)
            .is_some_and(|p| p.cities <= 1);
        // A city taken from the public VP leader slows the race for everyone (pillar 11):
        // worth up to a second city as the leader goes from 30% to 55% of its target.
        let leader = v
            .standings
            .iter()
            .filter(|s| s.team != v.team && s.target > 0)
            .map(|s| (s.vp * 100 / s.target) as i32)
            .max()
            .unwrap_or(0);
        let progress = v
            .standings
            .iter()
            .find(|s| s.team == team && s.target > 0)
            .map_or(0, |s| (s.vp * 100 / s.target) as i32);
        let race = if progress == leader && progress > 30 {
            base * (progress - 30).min(25) / 25
        } else {
            0
        };
        // A team counting down to victory: more again for a capture that hurts its hold.
        let hold = base * crate::hold::denial_priority(v, city.owner, || 0) / 200;
        // A kept city is worth its keep value to its captor. A sacked one is gone: what the
        // capture is worth is the harm to its owner, a share of that value (gene
        // `sack_loss_percent`), beside the Gold taken (below).
        let kept = if self.sacks_city(city) {
            base * self.decisions.sack_loss_percent / 100
        } else {
            base
        };
        let gain = (kept
            + race
            + hold
            + if last_city { base } else { 0 }
            + city.capture_bounty.unwrap_or(0) / 4
            + sack_gold_value(
                self.view().rule_experiments,
                city,
                self.faction,
                self.ctx.me,
            ) / 4
            + 400 * self.sack_camp_vp(city)
            + self.hoard_denial_value(city)
            + self.greece_captive_tech_value(city)
            + 100 * (self.capital_capture_vp(city) + self.capital_race_vp(city))
                // The fall of Constantinople: the capital takes every Byzantine city.
                + self.byz_collapse_value(city)
            + self.swarm_weakness_value(city)
            + self.flower_wars_campaign_value(city)
            + self.roman_strike_promotion_value(&force, siege.turns)
            + 400 * self.conquest_victory_value(city))
            * eagerness
            / 100;
        let committed: BTreeSet<UnitId> = force.iter().map(|(u, _, _)| u.id).collect();
        let retaliation: i32 = self
            .ctx
            .own_cities
            .iter()
            .map(|home| {
                let their: i32 = prospective
                    .units
                    .iter()
                    .filter(|e| {
                        e.military
                            && e.kind != UnitKind::Scout
                            && v.team_of(e.owner) == team
                            && e.pos.distance(city.pos) > 1
                            && e.pos.distance(home.pos) <= self.decisions.retaliation_radius
                    })
                    .map(|e| threat_power(prospective, e))
                    .sum();
                if their == 0 {
                    return 0;
                }
                let ours = city_power(v, home) / 2
                    + self
                        .ctx
                        .own_units
                        .iter()
                        .filter(|u| {
                            u.military
                                && !committed.contains(&u.id)
                                && u.pos.distance(home.pos) <= 2
                        })
                        .map(|u| defense_power(v, u))
                        .sum::<i32>();
                (their - ours).max(0) * city_keep_value(home) / their
            })
            .sum();
        // Their army is split across their wars: only a share of it can answer us.
        let their_wars = v
            .standings
            .iter()
            .filter(|s| s.team != team && s.team != v.team && v.teams_at_war(team, s.team))
            .filter(|s| v.players.iter().any(|p| p.team == s.team && p.alive))
            .count() as i32;
        let theirs = crate::diplomacy::strength(v, team) / (1 + their_wars);
        let ours = crate::diplomacy::strength(v, v.team).max(1);
        let outmatched = ((theirs - ours).max(0) * 100 / ours).min(100);
        let other_wars = v
            .standings
            .iter()
            .filter(|s| s.team != team && v.teams_at_war(v.team, s.team))
            .filter(|s| v.players.iter().any(|p| p.team == s.team && p.alive))
            .count() as i32;
        // Retaliation near home and a stronger army overall are the same enemy army
        // answering now or later: count the larger, not both.
        let counterattack = retaliation.max(base * outmatched / 200);
        // A fresh peace has strategic value: armies have disengaged and border plans
        // have changed. Reopening the same front immediately spends that value. The
        // cost fades with time, so a genuinely decisive chance can still justify it.
        let peace_reversal = v
            .diplomacy
            .relations
            .iter()
            .find(|r| r.between(v.team, team))
            .filter(|r| r.state == RelationState::Peace && r.version >= 2)
            .map_or(0, |r| {
                let horizon = 30_u32;
                base * horizon.saturating_sub(v.turn.saturating_sub(r.effective_turn)) as i32
                    / horizon as i32
            });
        let cost = siege.losses + counterattack + base * other_wars / 4 + peace_reversal;
        // The margin covers what the forecast can't see: a fogged garrison, a force still
        // marching. A visible city with the force in place (one turn at most) needs less.
        let in_position = city.visible && force.iter().all(|(_, _, t)| *t <= 1);
        let margin = if in_position { 115 } else { 125 };
        (gain - cost > 0 && gain * 100 >= cost * margin).then(|| Strike {
            team,
            city: city.id,
            pos: city.pos,
            force: force.iter().map(|(u, to, _)| (u.id, *to)).collect(),
            turns: siege.turns,
            gain,
            cost,
        })
    }

    /// Gene `roman_promotion_value`: the cities Rome's veterans would found from the
    /// promotions this strike earns, at a new city's keep value.
    fn roman_strike_promotion_value(&self, force: &[(&UnitView, Hex, i32)], turns: i32) -> i32 {
        let ids: Vec<UnitId> = force.iter().map(|(u, _, _)| u.id).collect();
        let approach = force.iter().map(|(_, _, t)| *t).min().unwrap_or(0);
        self.roman_siege_promotions(&ids, turns - approach)
            * crate::production::new_city_keep_value(1)
            * self.decisions.roman_promotion_value
            / 100
    }

    /// Healthy units that can reach an assault tile within the approach window, each with
    /// its tile and approach turns. Garrisons stay home.
    pub(crate) fn strike_force<'u>(
        &'u self,
        prospective: &PlayerView,
        city: &CityView,
    ) -> Vec<(&'u UnitView, Hex, i32)> {
        self.strike_force_within(prospective, city, self.decisions.approach_turns)
    }

    /// A unit `strike_force_within` considers for a city at `target`.
    fn could_strike(&self, u: &UnitView, target: Hex, approach: i32) -> bool {
        let min_hp = if self.faction == Faction::Sparta {
            self.decisions.sparta_strike_min_hp
        } else {
            STRIKE_MIN_HP
        };
        u.military
            && u.kind != UnitKind::Scout
            && u.hp >= min_hp
            && !self.ctx.own_cities.iter().any(|c| c.pos == u.pos)
            && u.pos.distance(target) <= approach * u.max_moves.max(1) + 2
    }

    /// As `strike_force`, for units that reach an assault tile within `approach` turns.
    pub(crate) fn strike_force_within<'u>(
        &'u self,
        prospective: &PlayerView,
        city: &CityView,
        approach: i32,
    ) -> Vec<(&'u UnitView, Hex, i32)> {
        // Every caller passes this planner's view with the city's owner at war with us
        // (the view itself when already at war), so the force depends only on the city, the
        // window and that war state: computed once per pass.
        let key = (
            city.id,
            approach,
            prospective.at_war(prospective.me, city.owner),
        );
        let cached = self.strike_forces.borrow().get(&key).cloned();
        let ids = match cached {
            Some(ids) => ids,
            None => {
                let ids: std::rc::Rc<Vec<(UnitId, Hex, i32)>> = std::rc::Rc::new(
                    self.strike_force_uncached(prospective, city, approach)
                        .into_iter()
                        .map(|(u, h, t)| (u.id, h, t))
                        .collect(),
                );
                self.strike_forces.borrow_mut().insert(key, ids.clone());
                ids
            }
        };
        ids.iter()
            .filter_map(|(id, h, t)| {
                let u = *self.ctx.own_units.iter().find(|u| u.id == *id)?;
                Some((u, *h, *t))
            })
            .collect()
    }

    fn strike_force_uncached<'u>(
        &'u self,
        prospective: &PlayerView,
        city: &CityView,
        approach: i32,
    ) -> Vec<(&'u UnitView, Hex, i32)> {
        let units: Vec<&UnitView> = self
            .ctx
            .own_units
            .iter()
            .copied()
            .filter(|u| self.could_strike(u, city.pos, approach))
            .collect();
        self.assault_tiles(prospective, city, approach, units)
    }

    /// Each of `units`' assault tile on `city` and its turns to get there (within `approach`
    /// turns), nearest units first, one unit to a tile.
    pub(crate) fn assault_tiles<'u>(
        &self,
        prospective: &PlayerView,
        city: &CityView,
        approach: i32,
        mut units: Vec<&'u UnitView>,
    ) -> Vec<(&'u UnitView, Hex, i32)> {
        if units.is_empty() {
            return Vec::new();
        }
        let v = self.view();
        let blocked = self.assault_blocked.get_or_init(|| {
            let mut blocked = vec![false; v.tiles.len()];
            for o in &v.units {
                if let Some(i) = v.index(o.pos) {
                    blocked[i] = true;
                }
            }
            for c in &v.cities {
                if let Some(i) = v.index(c.pos) {
                    blocked[i] = true;
                }
            }
            blocked
        });
        let mut taken: Vec<usize> = Vec::with_capacity(units.len().min(18));
        units.sort_by_key(|u| (u.pos.distance(city.pos), u.id));
        // Own units (one owner) on one view: one entry rule for every route, initialized lazily
        // only when an own unit actually needs pathing to a non-self assault tile.
        let target_team = v.team_of(city.owner);
        let can_embark = prospective.can_embark_coast(v.me);
        let mut lazy_entry: Option<legatum_core::view::EntryTable> = None;
        let mut lazy_regions: Option<(usize, crate::scripted::MovementRegions)> = None;
        let walk_turns_memo = self.shared_walk_turns.unwrap_or(&self.assault_walk_turns);
        let mut force = Vec::new();
        let mut candidates: Vec<(i32, i32, Hex, usize)> = Vec::new();
        for u in units {
            let max_ring = if crate::composition::shooter_only(u.kind, u.ranged) {
                u.range.max(1)
            } else {
                1
            };
            let moves = u.max_moves.max(1);
            let min_dist = (u.pos.distance(city.pos) - max_ring).max(0);
            if min_dist > 0 && (min_dist + moves - 1) / moves > approach {
                continue;
            }
            let u_idx = v.index(u.pos);
            // Each turn walks at most max_moves steps (every step costs at least 1), so
            // ceil(distance / moves) bounds a tile's turns from below.
            let bound = |h: Hex| {
                if h == u.pos {
                    0
                } else {
                    (h.distance(u.pos) + moves - 1) / moves
                }
            };
            candidates.clear();
            let mut consider = |h: Hex| {
                let Some(i) = v.index(h) else {
                    return;
                };
                if taken.contains(&i)
                    || (h != u.pos && blocked[i])
                    || v.tile_move_cost_at_for(u.owner, i).is_none()
                    || v.tiles[i].terrain == Some(legatum_core::Terrain::Coast)
                {
                    return;
                }
                let b = bound(h);
                if b <= approach {
                    candidates.push((b, h.distance(u.pos), h, i));
                }
            };
            if max_ring == 1 {
                for h in city.pos.neighbors() {
                    consider(h);
                }
            } else {
                for h in city.pos.within_iter(max_ring) {
                    let dist_city = city.pos.distance(h);
                    if dist_city >= 1 && dist_city <= max_ring {
                        consider(h);
                    }
                }
            }
            // Best (turns, distance, tile): in bound order, a candidate whose bound tuple is
            // already worse than the best found can't win, nor can any after it.
            candidates.sort_unstable_by_key(|&(b, d, h, _)| (b, d, h));
            let mut tile: Option<(i32, i32, Hex, usize)> = None;
            let mut unit_region: Option<(usize, u32)> = None;
            for &(b, d, h, hi) in &candidates {
                if tile.is_some_and(|(bt, bd, bh, _)| (b, d, h) > (bt, bd, bh)) {
                    break;
                }
                let turns = if h == u.pos {
                    0
                } else if u.owner == v.me {
                    let Some(from_idx) = u_idx else { continue };
                    let entry = lazy_entry.get_or_insert_with(|| {
                        prospective.entry_table(v.me, legatum_core::UnitKind::Spearman)
                    });
                    let (region_slot, u_region) = *unit_region.get_or_insert_with(|| {
                        let (slot, map) = lazy_regions.get_or_insert_with(|| {
                            self.movement_regions_for(prospective, target_team, entry)
                        });
                        let reg = map.borrow_mut().region_of(prospective, from_idx);
                        (*slot, reg)
                    });
                    let map_ref = lazy_regions
                        .as_ref()
                        .expect("lazy_regions initialized with unit_region")
                        .1
                        .borrow();
                    let regions = map_ref.labels();
                    if u_region != 0 && regions[hi] != u_region {
                        continue;
                    }
                    let max_turns = tile.map_or(approach, |(bt, _, _, _)| bt.min(approach));
                    let cache_key =
                        crate::scripted::pack_walk_turn_key(region_slot, from_idx, hi, u.max_moves);
                    let cached = walk_turns_memo.borrow().get(&cache_key).copied();
                    let found = match cached {
                        Some(crate::scripted::WalkTurnEntry::Exact(res)) => res,
                        Some(crate::scripted::WalkTurnEntry::Beyond(limit))
                            if limit >= max_turns =>
                        {
                            None
                        }
                        _ => {
                            if u_region != 0 {
                                let max_cost = max_turns.saturating_mul((2 * moves).max(3));
                                let path = prospective.movement_path_with_region_within(
                                    regions, u_region, can_embark, u.pos, h, max_cost,
                                );
                                match path {
                                    Some(path) => {
                                        let res = walk_turns(v, u, &path);
                                        walk_turns_memo.borrow_mut().insert(
                                            cache_key,
                                            crate::scripted::WalkTurnEntry::Exact(res),
                                        );
                                        res
                                    }
                                    None => {
                                        walk_turns_memo.borrow_mut().insert(
                                            cache_key,
                                            crate::scripted::WalkTurnEntry::Beyond(max_turns),
                                        );
                                        None
                                    }
                                }
                            } else {
                                let path = prospective.movement_path_with(entry, u.pos, h);
                                let res = path.and_then(|path| walk_turns(v, u, &path));
                                walk_turns_memo
                                    .borrow_mut()
                                    .insert(cache_key, crate::scripted::WalkTurnEntry::Exact(res));
                                res
                            }
                        }
                    };
                    match found {
                        Some(t) => t,
                        None => continue,
                    }
                } else {
                    let path = prospective.movement_path(u.owner, u.kind, u.pos, h);
                    match path.and_then(|path| walk_turns(v, u, &path)) {
                        Some(t) => t,
                        None => continue,
                    }
                };
                if turns <= approach
                    && tile.is_none_or(|(bt, bd, bh, _)| (turns, d, h) < (bt, bd, bh))
                {
                    tile = Some((turns, d, h, hi));
                }
            }
            if let Some((turns, _, h, hi)) = tile {
                taken.push(hi);
                force.push((u, h, turns));
            }
        }
        force
    }

    /// Play the strike out on the prospective view: each round enemy fire, then the volley
    /// and melee of the units already in position, with the engine's own
    /// expected damage. Returns the capture turn and the expected losses, or None if the
    /// force cannot take the city within the window.
    pub(crate) fn forecast_siege(
        &self,
        prospective: &PlayerView,
        city: &CityView,
        force: &[(&UnitView, Hex, i32)],
    ) -> Option<Siege> {
        self.forecast_siege_air(prospective, city, force, &[])
    }

    /// `forecast_siege` with aircraft striking the city in the ranged volley: each plane with
    /// the turn it can first strike (a plane bought this turn strikes from the next), added to
    /// the view's hangars if it is not there (gene `decisive_buy`).
    pub(crate) fn forecast_siege_air(
        &self,
        prospective: &PlayerView,
        city: &CityView,
        force: &[(&UnitView, Hex, i32)],
        planes: &[(legatum_core::view::AircraftView, i32)],
    ) -> Option<Siege> {
        self.forecast_siege_rounds(prospective, city, force, planes, None)
    }

    /// `forecast_siege_air` playing `rounds` past the arrival instead of the siege window.
    pub(crate) fn forecast_siege_rounds(
        &self,
        prospective: &PlayerView,
        city: &CityView,
        force: &[(&UnitView, Hex, i32)],
        planes: &[(legatum_core::view::AircraftView, i32)],
        rounds: Option<i32>,
    ) -> Option<Siege> {
        if force.is_empty() {
            return None;
        }
        let mut ids: Vec<UnitId> = force.iter().map(|(u, _, _)| u.id).collect();
        let me = prospective.me;
        // Precompute the force's furthest assault tile so we avoid cloning enemy units that are
        // too far away to attack, flank, defend `city`, or join a joint siege.
        let base_force_max_dist = force
            .iter()
            .map(|(_, to, _)| to.distance(city.pos))
            .max()
            .unwrap_or(0);
        let force_keep_radius = base_force_max_dist.max(3);
        let max_enemy_reach = prospective
            .units
            .iter()
            .filter(|u| u.owner != me)
            .map(|u| {
                u.max_moves
                    .max(1)
                    .max(if u.ranged > 0 { u.range } else { 0 })
            })
            .max()
            .unwrap_or(1);
        let enemy_keep_radius = (force_keep_radius + max_enemy_reach + 1).max(4);
        let mut sim = prospective.clone_for_combat_sim_filtered(|u| {
            if u.owner == me {
                return ids.contains(&u.id);
            }
            u.pos.distance(city.pos) <= enemy_keep_radius
        });
        for (plane, _) in planes {
            if !sim.aircraft.iter().any(|a| a.id == plane.id) {
                sim.aircraft.push(plane.clone());
            }
        }
        // Other teams at War with the city's owner whose units already
        // stand within 3 tiles of the city fight it too. They join the forecast as part of
        // the force, in place from the first round; their losses are not ours.
        let mut joined: Vec<UnitId> = Vec::new();
        if self.hard_defense() {
            let (me, team, target) = (sim.me, sim.team, sim.team_of(city.owner));
            let theirs: Vec<UnitId> = sim
                .units
                .iter()
                .filter(|u| u.military && u.kind != UnitKind::Scout && !u.owner.is_barbarian())
                .filter(|u| {
                    let t = sim.team_of(u.owner);
                    t != team && t != target && sim.teams_at_war(t, target)
                })
                .filter(|u| u.pos != city.pos && u.pos.distance(city.pos) <= 3)
                .map(|u| u.id)
                .collect();
            for u in sim.units.iter_mut().filter(|u| theirs.contains(&u.id)) {
                u.owner = me;
            }
            joined = theirs;
            ids.extend(&joined);
        }
        for (u, to, _) in force {
            if let Some(s) = sim.units.iter_mut().find(|s| s.id == u.id) {
                if s.pos != *to {
                    s.fortify = 0;
                }
                s.pos = *to;
            }
        }
        // Walls halve every attack the force makes unless its unit bought Siege: count the units
        // that have it, and the ones we would buy it for, priced below.
        let cover = if self.hard_defense() {
            let ids: Vec<UnitId> = force.iter().map(|(u, _, _)| u.id).collect();
            self.add_siege_cover(&mut sim, city, &ids, true)
        } else {
            crate::siege_buy::CoverUse::default()
        };
        // The Siege we would still have to buy is Gold the capture costs, counted in Production at
        // the upgrade rate (2 Gold a Production); buying consumes the unit's action turn.
        let planned_cost = cover.gold / 2;
        let build_delay = i32::from(cover.planned > 0);
        if !city.visible && garrison_at(&sim, city.pos).is_none() {
            // Fog hides the garrison: assume one fortified Spearman holds the city.
            let mut phantom = force[0].0.clone();
            let stats = data::unit_stats_for(sim.faction_of(city.owner), UnitKind::Spearman);
            phantom.id = PHANTOM;
            phantom.owner = city.owner;
            phantom.kind = UnitKind::Spearman;
            phantom.pos = city.pos;
            phantom.hp = data::UNIT_HP;
            phantom.strength = stats.strength;
            phantom.ranged = 0;
            phantom.range = 0;
            phantom.fortify = data::FORTIFY_MAX;
            phantom.level = 0;
            phantom.goto = None;
            phantom.path.clear();
            sim.units.push(phantom);
        }
        let approach = force.iter().map(|(_, _, t)| *t).max().unwrap_or(0);
        // A unit that needs `t` turns to reach its tile acts from round t + 1; the enemy
        // shoots at every unit of the force from round 1, approach included (rush-offense
        // replays: an Archer two turns out was shot to 15 HP before it could fire).
        let mut arrives: Vec<(UnitId, i32)> = Vec::with_capacity(force.len() + joined.len());
        for &(u, _, t) in force {
            arrives.push((u.id, t));
        }
        for &id in &joined {
            if !arrives.iter().any(|&(uid, _)| uid == id) {
                arrives.push((id, 0));
            }
        }
        let ready = |id: &UnitId, round: i32| {
            arrives
                .iter()
                .find(|&&(uid, _)| uid == *id)
                .is_some_and(|&(_, t)| t < round)
        };
        let start_hp: Vec<(UnitId, i32)> = force.iter().map(|(u, _, _)| (u.id, u.hp)).collect();
        let me = sim.me;
        let my_team = sim.team;
        // Gene `siege_window`: how many rounds past the arrival the forecast plays (combat lab
        // 2026-10-17: at four rounds it called 33% of winnable cities hopeless; a melee storm on
        // a garrisoned city often takes five or six).
        let window = if let Some(rounds) = rounds {
            rounds
        } else if self.hard_defense() && self.decisions.siege_window > 0 {
            self.decisions.siege_window
        } else {
            self.decisions.siege_rounds
        } + if rounds.is_none() {
            // Breakable Walls (rules 62): a standing Walls bar never heals, so a longer siege is
            // still a sure one. Play a round more for every 50 of the bar (up to 6): without it a
            // late-era bar (up to 500) outlasts the window and every walled city looks hopeless
            // (a Hard duel where neither side ever attacked again, 2026-11-25).
            (city.walls_hp.max(0) / 50).min(6)
        } else {
            0
        };
        let force_max_dist = sim
            .units
            .iter()
            .filter(|u| ids.contains(&u.id))
            .map(|u| u.pos.distance(city.pos))
            .max()
            .unwrap_or(0);
        let mut force_indices: Vec<usize> = Vec::with_capacity(ids.len());
        let mut enemies: Vec<SiegeEnemy> = Vec::new();
        let mut incoming: Vec<(UnitId, i32)> = Vec::with_capacity(ids.len());
        let mut counters: Vec<(UnitId, i32)> = Vec::with_capacity(ids.len());
        let add_incoming = |buf: &mut Vec<(UnitId, i32)>, id: UnitId, dmg: i32| {
            if let Some((_, cur)) = buf.iter_mut().find(|(uid, _)| *uid == id) {
                *cur += dmg;
            } else {
                buf.push((id, dmg));
            }
        };
        #[derive(Clone, Copy)]
        struct SiegeEnemy {
            id: UnitId,
            owner: PlayerId,
            pos: Hex,
            kind: UnitKind,
            ranged: i32,
            range: i32,
            max_moves: i32,
        }
        for round in 1..=approach + window {
            force_indices.clear();
            for (idx, u) in sim.units.iter().enumerate() {
                if ids.contains(&u.id) {
                    force_indices.push(idx);
                }
            }
            // Enemy fire first: the city's strike (walls only) and any ranged defender.
            incoming.clear();
            if let Some(c) = sim
                .cities
                .iter()
                .find(|c| c.pos == city.pos && c.hp > 0 && sim.at_war(sim.me, c.owner))
            {
                let shot = force_indices
                    .iter()
                    .map(|&idx| &sim.units[idx])
                    .filter(|u| {
                        u.owner == sim.me
                            && u.military
                            && u.pos != c.pos
                            && u.pos.distance(c.pos) <= 2
                            && sim
                                .tile(u.pos)
                                .is_some_and(|t| sim.passage_allowed(u.owner, u.kind, t.owner))
                    })
                    .filter_map(|u| {
                        forecast_city_strike_quiet(&sim, c, u, u.pos)
                            .map(|s| (u.hp, u.id, s.expected_damage(u.hp)))
                    })
                    .min_by_key(|(hp, id, _)| (*hp, *id));
                if let Some((_, id, damage)) = shot {
                    add_incoming(&mut incoming, id, damage);
                }
            }
            // On a surprise declaration the defender chose this turn's orders at
            // Peace. Its standing city shot still resolves, but its units cannot
            // retroactively order attacks against a war they had not seen.
            enemies.clear();
            if !(round == 1 && !self.view().teams_at_war(my_team, sim.team_of(city.owner))) {
                for e in sim.units.iter() {
                    if !e.military
                        || e.id == PHANTOM
                        || e.kind == UnitKind::Scout
                        || !sim.at_war(me, e.owner)
                    {
                        continue;
                    }
                    let reach = e
                        .max_moves
                        .max(1)
                        .max(if e.ranged > 0 { e.range } else { 0 });
                    if e.pos.distance(city.pos) > force_max_dist + reach {
                        continue;
                    }
                    enemies.push(SiegeEnemy {
                        id: e.id,
                        owner: e.owner,
                        pos: e.pos,
                        kind: e.kind,
                        ranged: e.ranged,
                        range: e.range,
                        max_moves: e.max_moves,
                    });
                }
            }
            // Gene `forecast_garrison_holds`: the besieged city's garrison holds it and
            // only shoots (combat lab, 2026-11-08: Hard garrisons charged out 0 times in
            // 403 siege turns; the forecast had them hitting the weakest attacker every round).
            // 1: only in the siege stance's storm test; 2: in every siege forecast.
            let holds = match self.decisions.forecast_garrison_holds {
                1 => self.stance_forecast.get(),
                2 => true,
                _ => false,
            };
            for enemy in &enemies {
                sim.me = enemy.owner;
                sim.team = sim.team_of(enemy.owner);
                let mode = if enemy.ranged > 0 {
                    AttackMode::Ranged
                } else {
                    AttackMode::Melee
                };
                // A unit with both (the Keshig) takes whichever attack hurts more.
                let modes: &[AttackMode] = if crate::composition::dual(enemy.kind, enemy.ranged) {
                    &[AttackMode::Ranged, AttackMode::Melee]
                } else {
                    std::slice::from_ref(&mode)
                };
                let modes: &[AttackMode] = if holds && enemy.pos == city.pos {
                    if enemy.ranged > 0 {
                        &[AttackMode::Ranged]
                    } else {
                        &[]
                    }
                } else {
                    modes
                };
                if modes.is_empty() {
                    continue;
                }
                let melee_reach = enemy.max_moves.max(1);
                let mut hit: Option<(i32, std::cmp::Reverse<UnitId>)> = None;
                for &idx in &force_indices {
                    let u = &sim.units[idx];
                    let dist = u.pos.distance(enemy.pos);
                    for &m in modes {
                        let in_reach = match m {
                            AttackMode::Ranged => dist <= enemy.range,
                            AttackMode::Melee => dist <= melee_reach,
                        };
                        if !in_reach {
                            continue;
                        }
                        if let Some(f) = forecast_attack_mode_quiet(&sim, enemy.id, u.pos, m) {
                            let cand = (f.expected_damage_to_defender, std::cmp::Reverse(u.id));
                            if hit.is_none_or(|best| cand > best) {
                                hit = Some(cand);
                            }
                        }
                    }
                }
                if let Some((damage, std::cmp::Reverse(id))) = hit {
                    add_incoming(&mut incoming, id, damage);
                }
            }
            sim.me = me;
            sim.team = my_team;
            if !incoming.is_empty() {
                for u in &mut sim.units {
                    if let Some(&(_, dmg)) = incoming.iter().find(|&&(uid, _)| uid == u.id) {
                        u.hp -= dmg;
                    }
                }
                sim.units.retain(|u| u.hp > 0);
            }
            force_indices.clear();
            for (idx, u) in sim.units.iter().enumerate() {
                if ids.contains(&u.id) {
                    force_indices.push(idx);
                }
            }
            // Our volley shares one snapshot; apply per-hit against the Walls bar before
            // destroying broken Walls at the end of the ranged stage.
            let volley_hits: Vec<crate::analysis::ProjectedCityHit> = force_indices
                .iter()
                .map(|&idx| &sim.units[idx])
                .filter(|u| {
                    crate::composition::shooter_only(u.kind, u.ranged) && ready(&u.id, round)
                })
                .filter_map(|u| {
                    forecast_attack_mode_quiet(&sim, u.id, city.pos, AttackMode::Ranged)
                })
                .map(|f| crate::analysis::ProjectedCityHit::from_forecast(&f))
                .chain(
                    planes
                        .iter()
                        .filter(|(_, arrives)| *arrives < round)
                        .filter_map(|(plane, _)| {
                            forecast_attack_mode_quiet(&sim, plane.id, city.pos, AttackMode::Ranged)
                        })
                        .map(|f| crate::analysis::ProjectedCityHit::from_forecast(&f)),
                )
                .collect();
            // Melee, healthiest first; a 0-HP city with no garrison falls to the next one in.
            // Collect before `damage_tile_defender_hits` mutates `sim.units` (which only damages
            // enemies at `city.pos` and can remove a garrison, shifting unit indices).
            let mut melee: Vec<(i32, UnitId)> = force_indices
                .iter()
                .map(|&idx| &sim.units[idx])
                .filter(|u| crate::composition::charges(u.kind) && ready(&u.id, round))
                .map(|u| (-u.hp, u.id))
                .collect();
            melee.sort();
            crate::analysis::damage_tile_defender_hits(&mut sim, city.pos, &volley_hits, true);
            // Simultaneous melee attackers share one city counterattack: the resolver takes
            // the counter from the strongest attack, divides it evenly, and gives the
            // remainder to that attacker.
            let split = melee.len().max(1) as i32;
            counters.clear();
            let strongest = melee
                .iter()
                .filter_map(|(_, id)| {
                    forecast_attack_mode_quiet(&sim, *id, city.pos, AttackMode::Melee).map(|f| {
                        (
                            *id,
                            f.attacker_strength.total,
                            f.expected_damage_to_attacker,
                        )
                    })
                })
                .max_by_key(|(id, strength, _)| (*strength, std::cmp::Reverse(*id)));
            if let Some((strongest_id, _, total)) = strongest {
                for &(_, id) in &melee {
                    counters.push((
                        id,
                        total / split + i32::from(id == strongest_id) * (total % split),
                    ));
                }
            }
            let had_walls_before_melee = sim
                .cities
                .iter()
                .any(|c| c.pos == city.pos && c.walls_hp > 0);
            for (_, id) in melee {
                let open = garrison_at(&sim, city.pos).is_none()
                    && sim.cities.iter().any(|c| c.pos == city.pos && c.hp == 0);
                if open {
                    return Some(self.siege_result(
                        &sim,
                        &start_hp,
                        city.pos,
                        round,
                        planned_cost,
                        build_delay,
                    ));
                }
                let Some(f) = forecast_attack_mode_quiet(&sim, id, city.pos, AttackMode::Melee)
                else {
                    continue;
                };
                let hp = sim.units.iter().find(|u| u.id == id).map_or(0, |u| u.hp);
                let counter = counters
                    .iter()
                    .find(|&&(uid, _)| uid == id)
                    .map(|&(_, c)| c)
                    .unwrap_or(f.expected_damage_to_attacker / split);
                if counter >= hp {
                    continue;
                }
                crate::analysis::damage_tile_defender_hits(
                    &mut sim,
                    city.pos,
                    &[crate::analysis::ProjectedCityHit::from_forecast(&f)],
                    false,
                );
                if let Some(u) = sim.units.iter_mut().find(|u| u.id == id) {
                    u.hp -= counter;
                    u.fortify = 0;
                }
                if garrison_at(&sim, city.pos).is_none()
                    && sim.cities.iter().any(|c| c.pos == city.pos && c.hp == 0)
                {
                    return Some(self.siege_result(
                        &sim,
                        &start_hp,
                        city.pos,
                        round,
                        planned_cost,
                        build_delay,
                    ));
                }
            }
            if had_walls_before_melee
                && let Some(c) = sim
                    .cities
                    .iter_mut()
                    .find(|c| c.pos == city.pos && c.walls_hp == 0)
            {
                crate::analysis::clear_projected_walls(c);
            }
            if !sim
                .units
                .iter()
                .any(|u| ids.contains(&u.id) && crate::composition::charges(u.kind))
            {
                return None;
            }
        }
        None
    }

    fn siege_result(
        &self,
        sim: &PlayerView,
        start: &[(UnitId, i32)],
        captured_at: Hex,
        turns: i32,
        planned_cost: i32,
        build_delay: i32,
    ) -> Siege {
        let sparta_capture_heal = self.faction == Faction::Sparta
            && self.rule_on(legatum_core::experiments::FactionRule::SpartaCaptureHeal);
        let losses: i32 = self
            .ctx
            .own_units
            .iter()
            .filter_map(|u| {
                let before = start.iter().find(|&&(uid, _)| uid == u.id)?.1;
                let eligible_capture_heal = sparta_capture_heal
                    && data::unit_class(u.kind) == Some(legatum_core::UnitClass::Melee);
                let after = sim.units.iter().find(|s| s.id == u.id).map_or(0, |s| {
                    if eligible_capture_heal
                        && self.decisions.sparta_capture_heal_forecast > 0
                        && s.pos.distance(captured_at) <= 2
                    {
                        data::UNIT_HP
                    } else {
                        s.hp
                    }
                });
                let cost = crate::tuned(
                    self.view()
                        .rule_experiments
                        .unit_stats_for(self.faction, u.kind)
                        .cost,
                );
                Some(if after <= 0 {
                    cost
                } else if eligible_capture_heal
                    && self.decisions.sparta_capture_heal_forecast >= 2
                    && sim
                        .units
                        .iter()
                        .any(|s| s.id == u.id && s.pos.distance(captured_at) <= 2)
                {
                    cost * (before - after) / data::UNIT_HP / 2
                } else {
                    cost * (before - after).max(0) / data::UNIT_HP / 2
                })
            })
            .sum();
        Siege {
            turns: turns + build_delay,
            losses: losses + planned_cost,
        }
    }
}

#[cfg(test)]
mod sparta_wound_tests {
    use super::*;
    use crate::Knobs;
    use crate::fixture::{ME, ViewBuilder, off};

    #[test]
    fn an_empty_force_cannot_siege_a_fogged_city() {
        let mut v = ViewBuilder::new(20, 12)
            .city(1, ME, off(3, 5), 3)
            .city(2, crate::fixture::ENEMY, off(10, 5), 3)
            .build();
        let city = v.cities.iter_mut().find(|c| c.owner != ME).unwrap();
        city.visible = false;
        let planner = crate::fixture::planner(&v, 7);
        let city = v.cities.iter().find(|c| c.owner != ME).unwrap();
        assert!(
            planner
                .forecast_siege_rounds(&v, city, &[], &[], None)
                .is_none()
        );
    }

    #[test]
    fn another_empire_at_the_city_joins_the_siege_forecast() {
        let v = ViewBuilder::new(20, 12)
            .faction(Faction::India)
            .city(1, ME, off(3, 5), 3)
            .city(2, crate::fixture::ENEMY, off(10, 5), 3)
            .unit(1, ME, UnitKind::Spearman, off(9, 5))
            .unit(2, legatum_core::PlayerId(3), UnitKind::Spearman, off(10, 4))
            .unit(3, legatum_core::PlayerId(3), UnitKind::Spearman, off(11, 5))
            .build();
        let city = v.cities.iter().find(|c| c.owner != ME).unwrap();
        let forecast = |v: &PlayerView| {
            let force: Vec<_> = v
                .units
                .iter()
                .filter(|u| u.owner == ME)
                .map(|u| (u, u.pos, 0))
                .collect();
            let mut p = crate::fixture::planner(v, 7);
            p.difficulty = legatum_core::AiDifficulty::Hard;
            p.forecast_siege(v, city, &force).map(|s| s.turns)
        };
        let mut without = v.clone();
        without.units = v.units.iter().filter(|u| u.owner == ME).cloned().collect();
        let (alone, joint) = (forecast(&without), forecast(&v));
        let joint = joint.expect("three Spearmen take the city");
        assert!(
            alone.is_none_or(|t| joint < t),
            "the other empire's two Spearmen must shorten the siege: {alone:?} vs {joint}"
        );
    }

    #[test]
    fn three_non_spartan_attackers_share_one_city_counterattack() {
        let v = ViewBuilder::new(20, 12)
            .faction(Faction::India)
            .city(1, ME, off(3, 5), 3)
            .city(2, crate::fixture::ENEMY, off(10, 5), 3)
            .unit(1, ME, UnitKind::Spearman, off(9, 5))
            .unit(2, ME, UnitKind::Spearman, off(10, 4))
            .unit(3, ME, UnitKind::Spearman, off(11, 5))
            .build();
        let city = v.cities.iter().find(|c| c.owner != ME).unwrap();
        let force: Vec<_> = v.units.iter().map(|u| (u, u.pos, 0)).collect();
        let default = crate::fixture::planner(&v, 7)
            .forecast_siege(&v, city, &force)
            .unwrap();
        let single_counter = forecast_attack_mode_quiet(&v, UnitId(1), city.pos, AttackMode::Melee)
            .unwrap()
            .expected_damage_to_attacker;
        let cost = crate::tuned(
            v.rule_experiments
                .unit_stats_for(Faction::India, UnitKind::Spearman)
                .cost,
        );
        // Three unsplit attackers would pay 3x one city counterattack in round 1 alone.
        let unsplit_round_loss = 3 * single_counter * cost / legatum_core::data::UNIT_HP;
        assert!(
            default.losses < unsplit_round_loss,
            "the forecast must charge one split counter, not three: {} vs {}",
            default.losses,
            unsplit_round_loss
        );
    }

    #[test]
    fn a_wounded_sparta_spearman_can_join_a_city_strike_forecast() {
        let v = ViewBuilder::new(20, 12)
            .faction(Faction::Sparta)
            .city(1, ME, off(3, 5), 3)
            .unit(1, ME, UnitKind::Spearman, off(6, 5))
            .build();
        let mut wounded = v.units[0].clone();
        wounded.hp = 35;
        let target = off(9, 5);
        let mut sparta = Planner::new(&v, Knobs::for_faction(Faction::Sparta), Faction::Sparta, 1);
        assert!(!sparta.could_strike(&wounded, target, 3));
        sparta.decisions.sparta_strike_min_hp = 30;
        assert!(sparta.could_strike(&wounded, target, 3));
        let mut other = Planner::new(&v, Knobs::for_faction(Faction::India), Faction::India, 1);
        other.decisions.sparta_strike_min_hp = 30;
        assert!(!other.could_strike(&wounded, target, 3));
    }

    #[test]
    fn sparta_capture_removes_surviving_nearby_wounds_from_siege_loss_price() {
        let v = ViewBuilder::new(20, 12)
            .faction(Faction::Sparta)
            .city(1, ME, off(3, 5), 3)
            .unit(1, ME, UnitKind::Spearman, off(8, 5))
            .build();
        let mut after = v.clone();
        after.units.iter_mut().next().unwrap().hp = 60;
        let start = vec![(after.units[0].id, 100)];
        let mut p = Planner::new(&v, Knobs::for_faction(Faction::Sparta), Faction::Sparta, 1);
        p.decisions.sparta_capture_heal_forecast = 0;
        let old = p.siege_result(&after, &start, off(9, 5), 2, 0, 0).losses;
        assert!(old > 0);
        p.decisions.sparta_capture_heal_forecast = 1;
        assert_eq!(p.siege_result(&after, &start, off(9, 5), 2, 0, 0).losses, 0);
        assert_eq!(
            p.siege_result(&after, &start, off(15, 5), 2, 0, 0).losses,
            old
        );
        let already_wounded = vec![(after.units[0].id, 60)];
        p.decisions.sparta_capture_heal_forecast = 2;
        assert!(
            p.siege_result(&after, &already_wounded, off(9, 5), 2, 0, 0)
                .losses
                < 0
        );
    }

    #[test]
    fn sparta_capture_heal_skips_non_melee_and_respects_rule_ablation() {
        let v = ViewBuilder::new(20, 12)
            .faction(Faction::Sparta)
            .city(1, ME, off(3, 5), 3)
            .unit(1, ME, UnitKind::Spearman, off(8, 5))
            .unit(2, ME, UnitKind::Horseman, off(8, 6))
            .unit(3, ME, UnitKind::Archer, off(7, 5))
            .build();
        let mut after = v.clone();
        for u in &mut after.units {
            u.hp = 60;
        }
        let start: Vec<_> = after.units.iter().map(|u| (u.id, 100)).collect();
        let already_wounded: Vec<_> = after.units.iter().map(|u| (u.id, 60)).collect();

        // Mixed army: only the Spearman (Melee) gets capture-heal (mode 1) and repaired-wounds credit (mode 2).
        let mut p = Planner::new(&v, Knobs::for_faction(Faction::Sparta), Faction::Sparta, 1);
        p.decisions.sparta_capture_heal_forecast = 0;
        let baseline = p.siege_result(&after, &start, off(9, 5), 2, 0, 0).losses;
        let spear_cost = crate::tuned(
            v.rule_experiments
                .unit_stats_for(Faction::Sparta, UnitKind::Spearman)
                .cost,
        );
        let spear_wound = spear_cost * 40 / data::UNIT_HP / 2;

        p.decisions.sparta_capture_heal_forecast = 1;
        let mode1 = p.siege_result(&after, &start, off(9, 5), 2, 0, 0).losses;
        assert_eq!(
            mode1,
            baseline - spear_wound,
            "mode 1 must heal only the Spearman, keeping Horseman and Archer wound losses"
        );
        assert!(mode1 > 0, "Horseman and Archer wounds must still be priced");

        p.decisions.sparta_capture_heal_forecast = 2;
        let mode2 = p
            .siege_result(&after, &already_wounded, off(9, 5), 2, 0, 0)
            .losses;
        assert_eq!(
            mode2, -spear_wound,
            "mode 2 repaired-wounds credit must apply only to the Melee Spearman"
        );

        // Rule ablation: SpartaCaptureHeal off disables capture-heal and mode-2 credit for Melee too.
        let mut ablated = v.clone();
        ablated
            .rule_experiments
            .faction_rules_off
            .insert(legatum_core::experiments::FactionRule::SpartaCaptureHeal);
        let mut pa = Planner::new(
            &ablated,
            Knobs::for_faction(Faction::Sparta),
            Faction::Sparta,
            1,
        );
        pa.decisions.sparta_capture_heal_forecast = 1;
        assert_eq!(
            pa.siege_result(&after, &start, off(9, 5), 2, 0, 0).losses,
            baseline
        );
        pa.decisions.sparta_capture_heal_forecast = 2;
        assert_eq!(
            pa.siege_result(&after, &already_wounded, off(9, 5), 2, 0, 0)
                .losses,
            0
        );
    }

    #[test]
    fn movement_regions_for_matches_movement_path_with_reachability() {
        let mut view = ViewBuilder::new(14, 10)
            .faction(Faction::Rome)
            .city(1, ME, off(2, 4), 3)
            .city(2, crate::fixture::ENEMY, off(10, 4), 3)
            .build();
        // Vertical mountain wall at x = 6 splits the map into two disconnected halves.
        for y in 0..10 {
            let i = view.index(off(6, y)).unwrap();
            view.tiles[i].terrain = Some(legatum_core::Terrain::Mountains);
        }
        // Closed foreign border pocket on the left side at Peace.
        view.diplomacy.legacy = false;
        let enemy_team = view.team_of(crate::fixture::ENEMY);
        if let Some(rel) = view
            .diplomacy
            .relations
            .iter_mut()
            .find(|r| r.between(view.team, enemy_team))
        {
            rel.state = RelationState::Peace;
        } else {
            view.diplomacy
                .relations
                .push(legatum_core::diplomacy::Relation {
                    a: view.team,
                    b: enemy_team,
                    state: RelationState::Peace,
                    effective_turn: 1,
                    guarantee_until: 0,
                    version: 1,
                    security: None,
                    war_id: None,
                    declarers: Vec::new(),
                });
        }
        let closed_tile = off(4, 4);
        let ci = view.index(closed_tile).unwrap();
        view.tiles[ci].owner = Some(crate::fixture::ENEMY);

        let p = Planner::new(&view, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        let entry = view.entry_table(ME, UnitKind::Spearman);
        let (_, regions) = p.movement_regions_for(&view, enemy_team, &entry);

        let left_a = off(2, 2);
        let left_b = off(4, 7);
        let right = off(9, 4);
        let mountain = off(6, 4);

        let ui = view.index(left_a).unwrap();
        let u_reg = regions.borrow_mut().region_of(&view, ui);
        for target in [left_a, left_b, right, mountain, closed_tile] {
            let ti = view.index(target).unwrap();
            let same_region = u_reg != 0 && regions.borrow().labels()[ti] == u_reg;
            let has_path = view.movement_path_with(&entry, left_a, target).is_some();
            assert_eq!(
                same_region, has_path,
                "movement_regions_for disagreed with movement_path_with for target {target:?}"
            );
        }
        let right_open = off(8, 1);
        let right_reg = regions
            .borrow_mut()
            .region_of(&view, view.index(right_open).unwrap());
        assert_ne!(right_reg, 0);
        assert_ne!(right_reg, u_reg);
        assert_eq!(
            regions
                .borrow_mut()
                .region_of(&view, view.index(mountain).unwrap()),
            0
        );
        assert_eq!(regions.borrow_mut().region_of(&view, ci), 0);

        // Under prospective war, the enemy-owned tile opens up and joins left_a's region.
        let war_view = p.war_view_with(enemy_team).unwrap();
        let war_entry = war_view.entry_table(ME, UnitKind::Spearman);
        let (_, war_regions) = p.movement_regions_for(&war_view, enemy_team, &war_entry);
        let war_u_reg = war_regions.borrow_mut().region_of(&war_view, ui);
        assert_eq!(
            war_u_reg,
            war_regions.borrow().labels()[ci],
            "enemy-owned tile should join our region under prospective war"
        );
        assert!(
            war_view
                .movement_path_with(&war_entry, left_a, closed_tile)
                .is_some()
        );
    }

    #[test]
    fn assault_tiles_ring_cases_melee_shooter_blocked_and_disconnected() {
        let mut view = ViewBuilder::new(16, 10)
            .city(1, ME, off(2, 5), 3)
            .city(2, crate::fixture::ENEMY, off(8, 5), 3)
            // Melee unit 1 adjacent on ring 1 (west of city).
            .unit(1, ME, UnitKind::Spearman, off(7, 5))
            // Melee unit 2 nearby, must pick a different ring-1 tile (not taken by unit 1).
            .unit(2, ME, UnitKind::Spearman, off(6, 5))
            // Ranged shooter (Archer, range 2) at ring 2 should hold a ring-2 tile without stepping to ring 1.
            .unit(3, ME, UnitKind::Archer, off(6, 4))
            // Disconnected melee unit on the far side of a mountain wall.
            .unit(4, ME, UnitKind::Spearman, off(13, 5))
            // Enemy unit blocking one ring-1 tile east of the city.
            .unit(10, crate::fixture::ENEMY, UnitKind::Spearman, off(9, 5))
            .build();
        for y in 0..10 {
            let i = view.index(off(11, y)).unwrap();
            view.tiles[i].terrain = Some(legatum_core::Terrain::Mountains);
        }

        let p = Planner::new(&view, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        let city = view.cities.iter().find(|c| c.id.0 == 2).unwrap();
        let units: Vec<_> = view.units.iter().filter(|u| u.owner == ME).collect();
        let force = p.assault_tiles(&view, city, 3, units);

        // Unit 4 is behind the mountain wall and must be excluded.
        assert!(
            !force.iter().any(|(u, _, _)| u.id.0 == 4),
            "disconnected unit behind mountain wall must not be assigned an assault tile"
        );
        // Units 1, 2, 3 all get distinct, unblocked tiles at valid rings.
        assert_eq!(force.len(), 3);
        let tiles: BTreeSet<Hex> = force.iter().map(|(_, h, _)| *h).collect();
        assert_eq!(tiles.len(), 3, "assault tiles must not overlap");
        assert!(
            !tiles.contains(&off(9, 5)),
            "occupied ring tile must not be assigned"
        );
        for (u, h, _) in &force {
            let d = h.distance(city.pos);
            if u.kind == UnitKind::Archer {
                assert!(
                    (1..=u.range).contains(&d),
                    "shooter tile distance {d} out of range 1..={}",
                    u.range
                );
            } else {
                assert_eq!(d, 1, "melee unit must be assigned a ring-1 tile");
            }
        }
    }

    #[test]
    fn assault_tiles_excludes_unexplored_tiles() {
        let mut view = ViewBuilder::new(14, 10)
            .faction(Faction::Rome)
            .city(1, ME, off(3, 5), 3)
            .city(2, crate::fixture::ENEMY, off(8, 5), 3)
            .unit(1, ME, UnitKind::Spearman, off(6, 5))
            .build();
        let city_pos = off(8, 5);
        // Mark every ring-1 tile around the target city unexplored (`terrain: None`).
        for nb in city_pos.neighbors() {
            let i = view.index(nb).unwrap();
            view.tiles[i].explored = false;
            view.tiles[i].visible = false;
            view.tiles[i].terrain = None;
        }
        let p = Planner::new(&view, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        let city = view.cities.iter().find(|c| c.id.0 == 2).unwrap();
        let units: Vec<_> = view.units.iter().filter(|u| u.owner == ME).collect();
        let force = p.assault_tiles(&view, city, 3, units);
        assert!(
            force.is_empty(),
            "unexplored ring-1 tiles (`terrain: None`) must not be assigned as assault tiles: {force:?}"
        );
    }
}
