//! Gene `rome_found_now` (with `roman_founders`): Hard Rome turns spare veterans into safe cities
//! while keeping a defensible standing army, using only the fogged view.
//!
//! Rome has no Settlers: a full-health melee unit of level 1+ founds a city.
//! - **who**: full-health melee veterans without an order, up to the city cap, preserving a
//!   standing-army floor (`1–2` at peace below 5 cities, `1–3` at 5+, `2–4` at war). Skips
//!   alarmed garrisons (`GARRISON_ALARM`), units a live siege needs, the soldiers a mission needs
//!   (`rome_mission_soldier`), and the Colonia founder.
//! - **where**: known legal sites within `MAX_TRAVEL_TURNS`, excluding war fronts, low-score sites
//!   at `3+` cities, and sites with `>= MAX_FRESH_CITY_LOSS` immediate loss risk; sites are
//!   remembered in `CampaignMemory::rome_found_sites` until founded or invalid.
//! - **wounded & replacements**: wounded veterans rest or retreat (sieges keep above `SIEGE_MIN_HP`,
//!   fallen cities entered); melee replacements stay prioritized below 5 cities through T90.

use crate::analysis::UNREACHABLE;
use crate::scripted::Planner;
use legatum_core::view::UnitView;
use legatum_core::{Faction, Hex, Order, UnitClass, UnitId, data};

/// A site further than this many turns' walk is left to a later turn's view.
const MAX_TRAVEL_TURNS: i32 = 12;
/// A veteran standing in an own city stays while an at-war unit is within this many hexes.
const GARRISON_ALARM: i32 = 2;
/// A site whose fresh city the visible at-war army would take this often (percent) is left out.
const MAX_FRESH_CITY_LOSS: i32 = 50;
/// A wounded veteran below this many HP leaves even a siege that still needs it.
const SIEGE_MIN_HP: i32 = 50;
/// An open city at or below this HP falls within a turn or two.
const ABOUT_TO_FALL_HP: i32 = 60;
/// Why a veteran stays a soldier this turn (`Planner::rome_founder_kept`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kept {
    /// Locked in a captured city until Peace (`rules::occupation`).
    Lock,
    /// The unit inside one of our cities with an at-war unit in view beside it.
    Garrison,
    /// A siege whose capture still needs it.
    Siege,
}

impl Planner<'_> {
    /// Gene `rome_found_now` is on for this Roman planner. Rome has no Settlers, so every
    /// difficulty founds with its veterans.
    pub(crate) fn rome_found_now(&self) -> bool {
        self.faction == Faction::Rome && self.decisions.rome_found_now > 0
    }

    /// A melee unit the rules let found a city this turn.
    fn rome_veteran(u: &UnitView) -> bool {
        u.level >= 1 && u.hp == data::UNIT_HP && data::unit_class(u.kind) == Some(UnitClass::Melee)
    }

    /// The veteran is the unit inside one of our cities and an at-war unit is in view within
    /// `GARRISON_ALARM` hexes of it: the city keeps its defender.
    fn rome_garrison_alarm(&self, u: &UnitView) -> bool {
        let v = self.view();
        self.ctx.own_cities.iter().any(|c| c.pos == u.pos)
            && self.ctx.threat_units.iter().any(|e| {
                e.military
                    && !e.owner.is_barbarian()
                    && v.at_war(v.me, e.owner)
                    && e.pos.distance(u.pos) <= GARRISON_ALARM
            })
    }

    /// Why `u` keeps its place in the army this turn, or None when it may found.
    pub(crate) fn rome_founder_kept(&self, u: &UnitView) -> Option<Kept> {
        if u.occupation_lock.is_some() {
            return Some(Kept::Lock);
        }
        if self.rome_garrison_alarm(u) {
            return Some(Kept::Garrison);
        }
        // Gene `rome_opening_march`: while Rome still has fewer than 6 cities and a 5+ melee
        // army (or 2+ wing recruits), rotate newly promoted veterans out to found cities #2–#6
        // instead of holding them hostage at the opening siege (unless the city is about to
        // fall immediately).
        if let Some(city) = self.rome_opening_city()
            && self.view().at_war(self.view().me, city.owner)
            && !(self.rome_drill() && self.rome_wing_recruits(city.pos) >= 2)
        {
            let own_cities = self.ctx.own_cities.len();
            let free_melee = self
                .ctx
                .own_units
                .iter()
                .filter(|m| {
                    data::unit_class(m.kind) == Some(UnitClass::Melee)
                        && m.occupation_lock.is_none()
                })
                .count();
            let about_to_fall =
                !city.walls && city.hp <= ABOUT_TO_FALL_HP && u.pos.distance(city.pos) <= 2;
            if (own_cities >= 3 && (own_cities >= 6 || free_melee < 5))
                && (u.pos.distance(city.pos) <= 3 || (self.rome_finish() && !city.walls))
                || about_to_fall
            {
                return Some(Kept::Siege);
            }
        }
        // A capture that forecasts only with this unit keeps it. Those founding or
        // retreating this turn are gone.
        if let Some((city, ids)) = self.roman_live_siege()
            && ids.contains(&u.id)
        {
            let rest: Vec<UnitId> = ids
                .iter()
                .copied()
                .filter(|id| {
                    *id != u.id
                        && !self.rome_founders_now.contains(id)
                        && !self.retreats.contains(id)
                })
                .collect();
            if !self.roman_capture_holds(&city, &rest) {
                return Some(Kept::Siege);
            }
        }
        None
    }

    /// Whether a mission under way needs `u` as a soldier: it took the named city and must walk
    /// home, or it stands beside an open named city that is about to fall.
    fn rome_mission_soldier(&self, u: &UnitView) -> bool {
        let v = self.view();
        self.mission_victor(u.id)
            || self.ctx.enemy_cities.iter().any(|c| {
                c.visible
                    && !c.walls
                    && c.hp <= ABOUT_TO_FALL_HP
                    && u.pos.distance(c.pos) <= 2
                    && v.at_war(v.me, c.owner)
                    && self.mission_conquest(c) > 0
            })
    }

    /// A wounded veteran is a city waiting on its health: whether `u` (wounded, level 1 or
    /// higher) fights on this turn instead of resting or stepping out of reach. A siege keeps
    /// it only above `SIEGE_MIN_HP`; a fallen enemy city within its move is still entered.
    pub(crate) fn rome_wounded_fights_on(&self, u: &UnitView) -> bool {
        let v = self.view();
        if self.ctx.enemy_cities.iter().any(|c| {
            c.visible
                && c.hp <= 0
                && v.at_war(v.me, c.owner)
                && c.pos.distance(u.pos) <= u.max_moves.max(1)
        }) {
            return true;
        }
        if self.decisions.rome_colonia_holdback > 0
            && u.level >= 2
            && legatum_core::goals::known_colonia_open(v)
            && data::unit_class(u.kind) == Some(UnitClass::Melee)
            && u.hp < 70
        {
            return false;
        }
        match self.rome_founder_kept(u) {
            // Gene `rome_opening_finish`: the opening's siege rests its wounded on the spot.
            Some(Kept::Siege) => u.hp >= SIEGE_MIN_HP || self.rome_finish_holds(u),
            Some(_) => true,
            None => false,
        }
    }

    /// Whether Rome still wants to spend veterans founding ordinary cities.
    pub(crate) fn rome_wants_more_cities(&self) -> bool {
        let own_cities = self.ctx.own_cities.len();
        self.turns_remaining() > 8
            && own_cities < 10
            && !(self.view().turn > 160 && own_cities >= 8)
    }

    /// Wounded Roman melee veteran standing in an own Castrum (`Walls`) that can upgrade right
    /// now: upgrading in a Castrum restores +50 HP (capped at 100), turning a 50..99 HP veteran
    /// into a full-health (Pop-2 if Legionary) founder on the very next turn instead of resting.
    pub(crate) fn rome_castrum_upgrade_heals(&mut self) {
        let v = self.view();
        if v.rule_experiments
            .rule_off(legatum_core::experiments::FactionRule::RomeCastrum)
        {
            return;
        }
        let mut wounded_in_castrum: Vec<&UnitView> = self
            .ctx
            .own_units
            .iter()
            .copied()
            .filter(|u| {
                u.level >= 1
                    && u.hp >= 50
                    && u.hp < data::UNIT_HP
                    && data::unit_class(u.kind) == Some(UnitClass::Melee)
                    && !self.has_acted(u.id)
                    && !self.unit_protected_by_allocation(u.id)
                    && u.upgrade_supply_blocker.is_none()
                    && u.upgrade_cost.is_some()
                    && self
                        .ctx
                        .own_cities
                        .iter()
                        .any(|c| c.pos == u.pos && c.walls)
            })
            .collect();
        wounded_in_castrum.sort_by_key(|u| (u.hp, u.id));
        for u in wounded_in_castrum {
            let Some(cost) = u.upgrade_cost else { continue };
            if self.gold_left < cost || !self.affordable_beyond_runway(cost) {
                continue;
            }
            let upgrade = Order::UpgradeUnit { unit: u.id };
            let mut orders = self.orders.clone();
            orders.push(upgrade.clone());
            if !crate::supply::within_budget(self.view(), orders).contains(&upgrade) {
                continue;
            }
            self.gold_left -= cost;
            self.mil_dest.insert(u.pos);
            self.unit_order(u.id, upgrade);
        }
    }

    /// Send every free veteran to found: on its tile when that is its site, else one march
    /// closer to the site it is committed to.
    pub(crate) fn plan_rome_found_now(&mut self) {
        if !self.rome_found_now() {
            return;
        }
        self.rome_castrum_upgrade_heals();
        let wants_ordinary = self.rome_wants_more_cities();
        let has_colonia_founder = self
            .ctx
            .own_units
            .iter()
            .any(|u| legatum_core::goals::known_colonia_founder(self.view(), u));
        if !wants_ordinary && !has_colonia_founder {
            self.campaigns.rome_found_sites.clear();
            return;
        }
        let v = self.view();
        let own_cities = self.ctx.own_cities.len();
        let alive: Vec<UnitId> = self.ctx.own_units.iter().map(|u| u.id).collect();
        self.campaigns
            .rome_found_sites
            .retain(|id, _| alive.contains(id));
        let mut veterans: Vec<&UnitView> = self
            .ctx
            .own_units
            .iter()
            .copied()
            .filter(|u| {
                Self::rome_veteran(u)
                    && !self.has_acted(u.id)
                    && !self.unit_protected_by_allocation(u.id)
            })
            .collect();
        if veterans.is_empty() {
            return;
        }
        let at_war_any = v
            .players
            .iter()
            .any(|p| p.id != v.me && p.alive && !p.id.is_barbarian() && v.at_war(v.me, p.id));
        let mut military_left = self
            .ctx
            .own_units
            .iter()
            .filter(|u| u.military && u.kind != legatum_core::UnitKind::Scout)
            .count();
        if self.decisions.rome_colonia_holdback > 0 {
            veterans.sort_by_key(|u| (u.level, u.id));
        } else {
            veterans.sort_by_key(|u| u.id);
        }
        let gap = v.rule_experiments.min_city_gap(v.faction_of(v.me));
        let min_score = if own_cities >= 3 { 15 } else { 0 };
        // Every tile the rules, as far as we know them, let us found on, away from active
        // enemy war fronts and strong enough to be worth city upkeep.
        let open: Vec<bool> = (0..v.tiles.len())
            .map(|i| {
                let h = self.ctx.hex_at(i);
                let near_war_city = self.ctx.enemy_cities.iter().any(|c| {
                    !c.owner.is_barbarian() && v.at_war(v.me, c.owner) && c.pos.distance(h) <= 3
                });
                let near_war_unit = self.ctx.threat_units.iter().any(|e| {
                    e.military
                        && !e.owner.is_barbarian()
                        && v.at_war(v.me, e.owner)
                        && e.pos.distance(h) <= 2
                });
                legatum_core::settlement::known_legal_site(v, h)
                    && !self.enemy_war_tile(h)
                    && !near_war_city
                    && !near_war_unit
                    && self.ctx.site_score.get(i).unwrap_or(0) >= min_score
                    && self.rome_fresh_city_loss(h) < MAX_FRESH_CITY_LOSS
            })
            .collect();
        let mut colonia_claimed = false;
        let colonia_open = legatum_core::goals::known_colonia_open(v);
        let colonia_hopeful: Option<UnitId> = if self.plays_missions() {
            self.colonia_student()
        } else if self.decisions.rome_colonia_holdback > 0 && colonia_open && own_cities >= 3 {
            self.ctx
                .own_units
                .iter()
                .filter(|u| {
                    data::unit_class(u.kind) == Some(UnitClass::Melee)
                        && u.level >= 2
                        && !legatum_core::goals::known_colonia_founder(v, u)
                })
                .max_by_key(|u| (u.level, u.xp, std::cmp::Reverse(u.id)))
                .map(|u| u.id)
        } else {
            None
        };
        let colonia_sites: Vec<bool> = if colonia_open && has_colonia_founder {
            (0..v.tiles.len())
                .map(|i| {
                    let h = self.ctx.hex_at(i);
                    let near_war_unit = self.ctx.threat_units.iter().any(|e| {
                        e.military
                            && !e.owner.is_barbarian()
                            && v.at_war(v.me, e.owner)
                            && e.pos.distance(h) <= 2
                    });
                    legatum_core::settlement::known_legal_site(v, h)
                        && legatum_core::goals::known_colonia_site(v, h)
                        && !self.enemy_war_tile(h)
                        && !near_war_unit
                        && self.rome_fresh_city_loss(h) < MAX_FRESH_CITY_LOSS
                })
                .collect()
        } else {
            Vec::new()
        };
        let any_city_threatened = self.ctx.threat.iter().any(|&t| t > 0);
        let mut planned_cities = own_cities;
        for u in veterans {
            let is_colonia = !colonia_claimed && legatum_core::goals::known_colonia_founder(v, u);
            let ordinary_ok = wants_ordinary
                && planned_cities < 10
                && !(v.turn > 160 && planned_cities >= 8)
                && colonia_hopeful != Some(u.id);
            if !ordinary_ok && !is_colonia {
                continue;
            }
            // Never dissolve our standing army into undefended cities (keep at least 1 soldier
            // when founding city 2 at peace, 2-3 soldiers at 2+ cities, and up to 4 when a city
            // is actively threatened during war).
            let min_army = if at_war_any {
                planned_cities.clamp(2, 3)
            } else if !any_city_threatened && planned_cities < 6 {
                1
            } else {
                planned_cities.clamp(1, 2)
            };
            if military_left <= min_army {
                break;
            }
            if self.rome_mission_soldier(u) || self.rome_founder_kept(u).is_some() {
                continue;
            }
            let field = self.ctx.distance_field(u.pos, true);
            let moves = u.max_moves.max(1);
            let free = |h: Hex| !self.settle_targets.iter().any(|t| t.distance(h) <= gap);
            let colonia_usable = |h: Hex| {
                !colonia_sites.is_empty()
                    && v.index(h)
                        .is_some_and(|i| colonia_sites[i] && field[i] != UNREACHABLE && free(h))
            };
            let usable = |h: Hex| {
                v.index(h)
                    .is_some_and(|i| open[i] && field[i] != UNREACHABLE && free(h))
            };
            // Opportunistic Colonia Victrix: if a level-3 veteran can reach a safe
            // border site within MAX_TRAVEL_TURNS, prefer it over an ordinary interior site.
            let colonia_pick = if is_colonia && !colonia_sites.is_empty() {
                Some(u.pos)
                    .filter(|h| colonia_usable(*h))
                    .or_else(|| {
                        self.campaigns
                            .rome_found_sites
                            .get(&u.id)
                            .copied()
                            .filter(|h| colonia_usable(*h))
                    })
                    .or_else(|| {
                        (0..v.tiles.len())
                            .filter(|&i| colonia_sites[i] && field[i] != UNREACHABLE)
                            .map(|i| (i, (field[i] + moves - 1) / moves))
                            .filter(|&(i, turns)| {
                                turns
                                    <= MAX_TRAVEL_TURNS * if self.plays_missions() { 2 } else { 1 }
                                    && free(self.ctx.hex_at(i))
                            })
                            .min_by_key(|&(i, turns)| {
                                let score = self.ctx.site_score.get(i).unwrap_or(0);
                                (turns, std::cmp::Reverse(score), i)
                            })
                            .map(|(i, _)| self.ctx.hex_at(i))
                    })
            } else {
                None
            };
            if colonia_pick.is_some() {
                colonia_claimed = true;
            }
            // Its own tile ends the walk at once; else the remembered site while it stands.
            let site = colonia_pick.or_else(|| {
                if !ordinary_ok || (is_colonia && self.plays_missions()) {
                    return None;
                }
                let held = Some(u.pos).filter(|h| usable(*h)).or_else(|| {
                    self.campaigns
                        .rome_found_sites
                        .get(&u.id)
                        .copied()
                        .filter(|h| usable(*h))
                });
                held.or_else(|| {
                    (0..v.tiles.len())
                        .filter(|&i| open[i] && field[i] != UNREACHABLE)
                        .map(|i| (i, (field[i] + moves - 1) / moves))
                        .filter(|&(i, turns)| turns <= MAX_TRAVEL_TURNS && free(self.ctx.hex_at(i)))
                        .min_by_key(|&(i, turns)| {
                            let score = self.ctx.site_score.get(i).unwrap_or(0);
                            (std::cmp::Reverse(score - turns * 20), turns, i)
                        })
                        .map(|(i, _)| self.ctx.hex_at(i))
                })
            });
            let Some(site) = site else {
                self.campaigns.rome_found_sites.remove(&u.id);
                continue;
            };
            planned_cities += 1;
            military_left = military_left.saturating_sub(1);
            self.campaigns.rome_found_sites.insert(u.id, site);
            self.settle_targets.push(site);
            self.rome_founders_now.insert(u.id);
            // A Legionary founds at population 2: if a Spearman veteran stands in own land
            // (whether already on its site or about to walk out of own borders to found) and
            // can afford an immediate Legionary upgrade within remaining strategic supply,
            // upgrade first so the new city starts at population 2.
            let upgrade = Order::UpgradeUnit { unit: u.id };
            if u.kind == legatum_core::UnitKind::Spearman
                && u.upgrade_to == Some(legatum_core::UnitKind::Phalangite)
                && u.upgrade_supply_blocker.is_none()
                && let Some(cost) = u.upgrade_cost
                && self.gold_left >= cost
                && self.affordable_beyond_runway(cost)
                && {
                    let mut orders = self.orders.clone();
                    orders.push(upgrade.clone());
                    crate::supply::within_budget(self.view(), orders).contains(&upgrade)
                }
            {
                self.gold_left -= cost;
                self.mil_dest.insert(u.pos);
                self.unit_order(u.id, upgrade);
            } else if site == u.pos {
                self.unit_order(u.id, Order::FoundCity { unit: u.id });
            } else {
                self.mil_dest.insert(site);
                self.unit_order(
                    u.id,
                    Order::MoveUnit {
                        unit: u.id,
                        to: site,
                    },
                );
            }
        }
    }

    /// Percent chance a city founded at `h` this turn falls to the at-war units in view.
    fn rome_fresh_city_loss(&self, h: Hex) -> i32 {
        self.fresh_city_loss(h)
    }
}

#[cfg(test)]
#[path = "rome_found_now_tests.rs"]
mod tests;
