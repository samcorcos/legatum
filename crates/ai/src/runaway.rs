//! The coalition's answer to a runaway leader (gene `runaway_coalition`, Hard only).
//!
//! The designer, 2026-11-07, after the Byzantium "Horde Looks East" scenario: "the mongols are
//! clearly running away with this game and none of the other civs are willing to ally with me
//! to counter them. And also, sparta, my one ally, has a big army just sitting off to the side
//! when the mongols leave to attack me and they don't counter attack." The 8.9.26 reviews found
//! the same: the Celts ran a Contain plan on him for 78 turns with no attack, and three AIs
//! offered Peace during his hold.
//!
//! Earlier coalition genes (`coalition_push`, `leader_commit`, `conquest_alarm`,
//! `see-the-leader`) priced the war on the leader and then handed it to the plan layer and the
//! campaign executors, which re-judged it every turn and mostly never marched. What is
//! different here:
//!
//! - **The read** (`runaway`) is one public score: VP lead, an army lead, cities captured
//!   recently, empires eliminated, a hold. Nothing fogged.
//! - **Bit 1, diplomacy**: Alliances with anyone at war with the runaway (the human included)
//!   are valued by how much of its army the pair can bring; calls to arms against it are
//!   answered; no Peace with it while it runs away.
//! - **Bit 2, second front**: when the runaway's main army is visibly committed far from its
//!   own cities, an empire at war with it (or allied with one that is) commits an operation on
//!   its nearest weakly held city. The operation executor (`operation.rs`) carries it out; the
//!   plan layer and the campaign reconciler cannot cancel it.

use crate::diplomacy::{nearest_known, strength};
use crate::operation::{Operation, OperationKind};
use crate::scripted::Planner;
use legatum_core::view::{CityView, UnitView};
use legatum_core::{AiDifficulty, CityId, Order, PlayerView, TeamId, UnitKind, data};

/// A runaway's army this far from every one of its known cities is committed elsewhere.
pub(crate) const AWAY_DISTANCE: i32 = 8;
/// The second front takes only own units this close to the target (the operation's radius).
pub(crate) const FRONT_RADIUS: i32 = 12;
/// The radius when the strike is all in (bits 8 and 16): armies fighting elsewhere join too.
pub(crate) const ALL_IN_RADIUS: i32 = 20;
/// Turn budget of a second-front strike.
pub(crate) const FRONT_TURNS: u32 = 15;
/// Turns after an operation ends before another second front starts.
const FRONT_COOLDOWN: u32 = 5;

/// The public read of a runaway leader.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Runaway {
    pub team: TeamId,
    pub members: Vec<TeamId>,
    pub score: i32,
    /// Its VP minus the best other living team's.
    pub vp_lead: i32,
    /// Its public army as a percent of the next strongest team's.
    pub army_percent: i32,
    pub recent_captures: u32,
    pub eliminations: u32,
    /// It is counting down to victory.
    pub hold: bool,
    /// Gene `runaway_economy`: read from public economy and cities with no VP lead; its
    /// economy as a percent of the next richest team's (0 for a VP read).
    pub economy_percent: i32,
}

/// A team's public army: the sum of its members' Strongest Army values.
fn army(v: &PlayerView, team: TeamId) -> i32 {
    strength(v, team)
}

fn alive(v: &PlayerView, team: TeamId) -> bool {
    v.players.iter().any(|p| p.team == team && p.alive)
}

/// A visible unit's army value (supply unknown, so counted as supplied).
pub(crate) fn unit_army_value(u: &UnitView) -> i32 {
    if !u.military || u.kind == UnitKind::Scout || data::is_aircraft(u.kind) {
        return 0;
    }
    legatum_core::army::combat_value(u.strength, u.ranged, u.hp, u.level, false)
}

/// The runaway score of `team` from public numbers, before the strict-leader test.
pub(crate) fn runaway_score(
    vp_lead: i32,
    army_percent: i32,
    recent_captures: u32,
    eliminations: u32,
    hold: bool,
) -> i32 {
    15 * vp_lead.clamp(0, 4)
        + (army_percent - 100).clamp(0, 100) / 4
        + 10 * recent_captures.min(4) as i32
        + 20 * eliminations.min(2) as i32
        + 60 * i32::from(hold)
}

#[cfg(test)]
thread_local! {
    /// Tests: every draw with a chance above zero comes up (set by the `planner` fixture).
    static FORCE_DRAWS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Smooth public tyranny and runaway threat score (0..=100) from public deeds and leads alone:
/// recent conquests (including Limited Wars conquest points), eliminations, declared wars,
/// VP lead or Victory Hold, army lead, economy lead, and city lead, weighted by reach.
/// Every deed or lead raises the score smoothly so no empire can park safely just under a line.
#[allow(clippy::too_many_arguments)]
pub(crate) fn tyrant_threat_score(
    conquests: u32,
    eliminations: u32,
    wars_declared: u32,
    vp_lead_observer: i32,
    vp_lead_next: i32,
    target_progress: i32,
    hold: bool,
    army_percent: i32,
    economy_percent: i32,
    city_lead: i32,
    near: i32,
) -> i32 {
    let conq = [0, 6, 18, 40, 54, 66][conquests.min(5) as usize];
    let deeds = conq
        + (eliminations.min(2) as i32 * 20)
        + (wars_declared.saturating_sub(1).min(3) as i32 * 8);
    let vp_term = if hold {
        65
    } else {
        let lead_urgency = if vp_lead_next > 0 {
            ((target_progress - 60).max(0) * 2 / 3).min(26)
        } else {
            0
        };
        (6 * vp_lead_next.max(0) + 3 * (vp_lead_observer - 1).max(0) + lead_urgency).clamp(0, 54)
    };
    let leads = vp_term
        + ((army_percent - 110) / 5).clamp(0, 28)
        + ((economy_percent - 140) / 8).clamp(0, 18)
        + (5 * (city_lead - 1).max(0)).clamp(0, 20);
    let raw = deeds + leads;
    if raw <= 0 {
        return 0;
    }
    let global_floor = if hold
        || vp_lead_next >= 3
        || (vp_lead_next > 0 && target_progress >= 70)
        || conquests >= 3
        || eliminations >= 1
    {
        45
    } else {
        20
    };
    let scale = global_floor + near.clamp(0, 100) * (100 - global_floor) / 100;
    (raw * scale / 100).clamp(0, 100)
}

/// The wariness arithmetic (see `Planner::wariness`): recent captures, eliminations, the
/// target's army as a percent of the observer's, its VP lead and its nearness (0 to 100).
pub(crate) fn wariness_score(
    captures: u32,
    eliminations: u32,
    army_percent: i32,
    vp_lead: i32,
    near: i32,
) -> i32 {
    let taken = [0, 3, 8, 30, 45, 55][captures.min(5) as usize];
    let base = taken
        + 20 * eliminations.min(2) as i32
        + ((army_percent - 100) / 5).clamp(0, 30)
        + (6 * vp_lead).clamp(0, 24);
    base * (25 + near * 75 / 100) / 100
}

impl Planner<'_> {
    /// A public leader fighting another empire has a visible army away from a reachable
    /// city, or a recent public capture on that front. This opens a second front before
    /// a funded siege exists, provided no enemy army is threatening our own cities.
    pub(crate) fn busy_leader_front(&self, target: TeamId) -> bool {
        let runaway_or_tyrant = self.runaway_read().is_some_and(|r| {
            r.members.contains(&target)
                && (r.recent_captures > 0
                    || r.eliminations > 0
                    || r.vp_lead >= 3
                    || r.economy_percent > 0)
        }) || self.tyrant_threat(self.view().team, target) >= 45;
        if self.difficulty != AiDifficulty::Hard
            || !runaway_or_tyrant
            || self
                .top_threat_team()
                .is_some_and(|threat| threat != target)
            || self.view().teams_at_war(self.view().team, target)
            || !self.reachable_war_target(target)
            || self.collapsing()
        {
            return false;
        }
        // Keep a defender near every own city while leaving a force that can threaten
        // a reachable leader city. Ordinary war costs still price a thin offensive.
        let field = self
            .ctx
            .own_units
            .iter()
            .filter(|u| u.military && u.kind != UnitKind::Scout)
            .count();
        if field < self.ctx.own_cities.len() {
            return false;
        }
        if self
            .ctx
            .own_cities
            .iter()
            .any(|c| self.local_defense(c) == 0)
        {
            return false;
        }
        let v = self.view();
        if !v.players.iter().any(|p| {
            p.alive && p.team != v.team && p.team != target && v.teams_at_war(target, p.team)
        }) {
            return false;
        }
        if v.units.iter().any(|u| {
            v.team_of(u.owner) == target
                && u.military
                && u.kind != UnitKind::Scout
                && self
                    .ctx
                    .own_cities
                    .iter()
                    .any(|c| u.pos.distance(c.pos) <= 6)
        }) {
            return false;
        }
        if self.ctx.own_cities.iter().any(|city| {
            self.ctx
                .enemy_units
                .iter()
                .filter(|u| {
                    u.military
                        && u.kind != UnitKind::Scout
                        && !u.owner.is_barbarian()
                        && u.pos.distance(city.pos) <= 4
                })
                .map(|u| crate::analysis::threat_power(v, u))
                .sum::<i32>()
                > self.local_defense(city)
        }) {
            return false;
        }
        let total = army(v, target);
        total > 0
            && v.cities
                .iter()
                .filter(|c| v.team_of(c.owner) == target)
                .filter(|c| {
                    self.ctx
                        .own_cities
                        .iter()
                        .any(|home| home.pos.distance(c.pos) <= 12)
                })
                .any(|city| {
                    let attackers: Vec<_> = self
                        .ctx
                        .own_units
                        .iter()
                        .filter(|u| {
                            u.military && u.kind != UnitKind::Scout && u.pos.distance(city.pos) <= 8
                        })
                        .collect();
                    if attackers.is_empty() {
                        return false;
                    }
                    let local: i32 = attackers.iter().map(|u| unit_army_value(u)).sum();
                    let guards: i32 = v
                        .units
                        .iter()
                        .filter(|u| {
                            v.team_of(u.owner) == target
                                && u.military
                                && u.pos.distance(city.pos) <= 4
                        })
                        .map(unit_army_value)
                        .sum();
                    if local <= guards {
                        return false;
                    }
                    let seen_away: i32 = v
                        .units
                        .iter()
                        .filter(|u| {
                            v.team_of(u.owner) == target
                                && u.pos.distance(city.pos) >= AWAY_DISTANCE
                        })
                        .map(unit_army_value)
                        .sum();
                    let captured_front = self.opponents.is_some_and(|model| {
                        model
                            .threats
                            .fallen_fronts
                            .iter()
                            .any(|(captor, at, turn)| {
                                v.team_of(*captor) == target
                                    && v.turn.saturating_sub(*turn) <= 8
                                    && at.distance(city.pos) >= 6
                            })
                    });
                    // Public city-count transfers during its other war show an active campaign
                    // even when that army has left our sight. The local-danger gates above still
                    // refuse a declaration if it has come to our door.
                    let recent_campaign = self.opponents.is_some_and(|model| {
                        model.threats.records.iter().any(|(id, record)| {
                            v.team_of(*id) == target
                                && record.captures.last().is_some_and(|turn| {
                                    *turn > model.threats.seeded_turn.unwrap_or(0)
                                        && v.turn.saturating_sub(*turn) <= 12
                                })
                        })
                    });
                    let allied_front = v.diplomacy.relations.iter().any(|r| {
                        r.state == legatum_core::diplomacy::RelationState::Alliance
                            && (r.a == v.team || r.b == v.team)
                            && {
                                let ally = if r.a == v.team { r.b } else { r.a };
                                ally != target && alive(v, ally) && v.teams_at_war(ally, target)
                            }
                    });
                    seen_away * 2 >= total || captured_front || recent_campaign || allied_front
                })
    }

    /// A reachable city left thinly held while the leader fights elsewhere is a
    /// concrete prize, even before a funded siege forecast exists. Price only our
    /// nearby field force and visible local defenders; the ordinary war costs still
    /// apply to the Contain candidate.
    pub(crate) fn busy_front_prize(&self, target: TeamId) -> i32 {
        if !self.busy_leader_front(target) {
            return 0;
        }
        let v = self.view();
        v.cities
            .iter()
            .filter(|city| v.team_of(city.owner) == target)
            .filter_map(|city| {
                let force: Vec<_> = self
                    .ctx
                    .own_units
                    .iter()
                    .filter(|u| {
                        u.military && u.kind != UnitKind::Scout && u.pos.distance(city.pos) <= 8
                    })
                    .collect();
                let ours: i32 = force.iter().map(|u| unit_army_value(u)).sum();
                let visible: i32 = v
                    .units
                    .iter()
                    .filter(|u| {
                        v.team_of(u.owner) == target && u.military && u.pos.distance(city.pos) <= 4
                    })
                    .map(unit_army_value)
                    .sum();
                (!force.is_empty() && ours > visible)
                    .then_some(crate::production::city_keep_value(city) * force.len().min(4) as i32)
            })
            .max()
            .unwrap_or(0)
    }
    /// A new war needs a local army, including the defence its public treasury can
    /// buy in one turn (one purchase per public city). No unseen unit or private tech is read.
    pub(crate) fn reachable_war_force(&self, target: TeamId) -> bool {
        self.reachable_war_force_by(target, 0)
    }

    /// For a race-ending war, count units that can march to the known city before
    /// the race closes. Zero keeps the ordinary, near-the-border declaration gate.
    pub(crate) fn reachable_war_force_by(&self, target: TeamId, turns: i32) -> bool {
        if self.decisions.reachable_wars == 0 || self.difficulty != AiDifficulty::Hard {
            return true;
        }
        let v = self.view();
        let cities: Vec<_> = v
            .cities
            .iter()
            .filter(|c| v.team_of(c.owner) == target)
            .collect();
        if cities.is_empty() {
            return false;
        }
        let defenders: Vec<_> = v
            .players
            .iter()
            .filter(|p| p.alive && p.team == target)
            .collect();
        let purchases: Vec<_> = defenders
            .iter()
            .map(|p| {
                let era = p.era.saturating_sub(1);
                let seen = v
                    .units
                    .iter()
                    .filter(|u| {
                        u.owner == p.id
                            && u.military
                            && !data::is_aircraft(u.kind)
                            && data::unit_era_tier(u.kind) == era
                    })
                    .map(|u| u.kind)
                    .max_by_key(|k| data::unit_stats_for(p.faction, *k).strength);
                let kind = seen.or_else(|| {
                    UnitKind::ALL
                        .into_iter()
                        .filter(|k| {
                            crate::composition::is_melee_line(*k) && data::unit_era_tier(*k) <= era
                        })
                        .max_by_key(|k| {
                            (
                                data::unit_era_tier(*k),
                                data::unit_stats_for(p.faction, *k).strength,
                            )
                        })
                });
                let Some(kind) = kind else {
                    return (p.id, 0, 0, 0, false, 1);
                };
                let stats = v.rule_experiments.unit_stats_for(p.faction, kind);
                let cost = (crate::tuned(stats.cost)
                    * if p.faction == legatum_core::Faction::Switzerland {
                        data::SWISS_BUY_PERCENT
                    } else {
                        data::BUY_COST_PERCENT
                    }
                    / 100)
                    .max(1);
                let count = (p.gold.max(0) / cost).min(p.cities as i32);
                let value =
                    legatum_core::army::combat_value(stats.strength, stats.ranged, 100, 0, false);
                let known = cities.iter().filter(|c| c.owner == p.id).count() as u32;
                (
                    p.id,
                    count,
                    value,
                    2 * stats.moves.max(1),
                    p.cities > known,
                    cost,
                )
            })
            .collect();
        let seen_army: i32 = v
            .units
            .iter()
            .filter(|u| v.team_of(u.owner) == target)
            .map(unit_army_value)
            .sum();
        let public_cities = defenders
            .iter()
            .map(|p| p.cities as i32)
            .sum::<i32>()
            .max(1);
        let unseen_share =
            ((strength(v, target) - seen_army).max(0) + public_cities - 1) / public_cities;
        // At Peace, the live context cannot route through the target's territory. Judge
        // the route under the proposed declaration, without revealing any new terrain.
        let war_view = if v.teams_at_war(v.team, target) {
            None
        } else {
            let Some(war) = self.war_view_with(target) else {
                return false;
            };
            Some(war)
        };
        let war_ctx = (turns <= 0)
            .then(|| {
                war_view
                    .as_deref()
                    .map(|war| crate::analysis::Ctx::prospective(war, &self.ctx))
            })
            .flatten();
        let route = war_ctx.as_ref().unwrap_or(&self.ctx);
        cities.iter().any(|city| {
            let ours: Vec<_> = if turns > 0 {
                self.strike_force_within(war_view.as_deref().unwrap_or(v), city, turns)
                    .into_iter()
                    .map(|(u, _, _)| u)
                    .collect()
            } else {
                self.ctx
                    .own_units
                    .iter()
                    .copied()
                    .filter(|u| {
                        u.military
                            && u.kind != UnitKind::Scout
                            && !data::is_aircraft(u.kind)
                            && u.pos.distance(city.pos) <= 8
                            && (route.reachable(u.pos, city.pos)
                                || (2..=4).any(|ring| {
                                    city.pos
                                        .ring(ring)
                                        .into_iter()
                                        .any(|h| route.reachable(u.pos, h))
                                }))
                    })
                    .collect()
            };
            let local: i32 = ours.iter().map(|u| unit_army_value(u)).sum();
            let visible: i32 = v
                .units
                .iter()
                .filter(|u| {
                    v.team_of(u.owner) == target
                        && u.pos.distance(city.pos) <= 2 * u.max_moves.max(1)
                })
                .map(unit_army_value)
                .sum();
            let prospective: i32 = purchases
                .iter()
                .map(|(owner, count, value, radius, unknown, cost)| {
                    if turns > 0 {
                        // Nearby cities can each buy one unit this turn and march it in.
                        // Swiss Gold saved toward the public Reserve is itself two VP:
                        // spending it to meet this war denies the imminent finish.
                        let spendable = defenders.iter().find(|p| p.id == *owner).map_or(0, |p| {
                            if p.faction == legatum_core::Faction::Switzerland
                                && p.gold >= legatum_core::goals::SWISS_HOARD_GOLD - *cost
                            {
                                (p.gold - legatum_core::goals::SWISS_HOARD_GOLD).max(0)
                            } else {
                                p.gold
                            }
                        });
                        let nearby = cities
                            .iter()
                            .filter(|c| c.owner == *owner && c.pos.distance(city.pos) <= *radius)
                            .count() as i32;
                        return (spendable / *cost).min(nearby + i32::from(*unknown)) * *value;
                    }
                    let nearby = cities
                        .iter()
                        .filter(|c| c.owner == *owner && c.pos.distance(city.pos) <= *radius)
                        .count() as i32;
                    (*count).min((nearby + i32::from(*unknown)).max(1)) * *value
                })
                .sum();
            ours.len() >= 2 && local > visible + unseen_share + prospective
        })
    }

    fn runaway_gene(&self, bit: i32) -> bool {
        self.difficulty == AiDifficulty::Hard && self.decisions.runaway_coalition & bit != 0
    }

    /// The runaway leader as the coalition acts on it: the public read below, passed through a
    /// seeded draw whose percent is its score (no cutoff: a leader at 30 is acted on a third of
    /// the time, at 60 three times in five, and can't sit just under a line).
    pub(crate) fn runaway(&self) -> Option<Runaway> {
        let read = self.runaway_read()?;
        self.wary_draw(3, u64::from(read.team.0), read.score)
            .then_some(read)
    }

    /// The public read of the leader, if any: the strict VP leader (by VP) or a team counting
    /// down to victory, with its score on public signs. Never our own team.
    pub(crate) fn runaway_read(&self) -> Option<Runaway> {
        let v = self.view();
        let living: Vec<_> = v
            .standings
            .iter()
            .filter(|s| alive(v, s.team) && s.target > 0)
            .collect();
        let lead = living
            .iter()
            .max_by_key(|s| (s.vp, std::cmp::Reverse(s.team)))?;
        let team = lead.team;
        let best_other = living
            .iter()
            .filter(|s| s.team != team)
            .map(|s| s.vp)
            .max()
            .unwrap_or(0);
        let hold = lead.victory_hold.is_some();
        if team == v.team || (lead.vp <= best_other && !hold) {
            return self.economic_read();
        }
        let vp_lead = lead.vp as i32 - best_other as i32;
        let next_army = living
            .iter()
            .filter(|s| s.team != team)
            .map(|s| army(v, s.team))
            .max()
            .unwrap_or(0);
        let army_percent = army(v, team) * 100 / next_army.max(1);
        let (recent_captures, eliminations) = self.opponents.map_or((0, 0), |m| {
            m.threats
                .scores
                .values()
                .filter(|t| v.team_of(t.rival) == team)
                .fold((0, 0), |(c, e), t| {
                    (c + t.recent_captures, e + t.eliminations)
                })
        });
        let score = runaway_score(vp_lead, army_percent, recent_captures, eliminations, hold);
        (score > 0).then_some(Runaway {
            team,
            members: vec![team],
            score,
            vp_lead,
            army_percent,
            recent_captures,
            eliminations,
            hold,
            economy_percent: 0,
        })
    }

    /// Gene `runaway_economy`: with no strict VP leader, the economic runaway
    /// (`economic_lead`) is the read. Its score is its economy lead in percent points, up to
    /// 60, plus the army, capture and elimination signs every read counts.
    fn economic_read(&self) -> Option<Runaway> {
        let v = self.view();
        let (team, economy_percent) = self.economic_lead()?;
        let next_army = v
            .standings
            .iter()
            .filter(|s| s.team != team && alive(v, s.team))
            .map(|s| army(v, s.team))
            .max()
            .unwrap_or(0);
        let army_percent = army(v, team) * 100 / next_army.max(1);
        let (recent_captures, eliminations) = self.opponents.map_or((0, 0), |m| {
            m.threats
                .scores
                .values()
                .filter(|t| v.team_of(t.rival) == team)
                .fold((0, 0), |(c, e), t| {
                    (c + t.recent_captures, e + t.eliminations)
                })
        });
        Some(Runaway {
            team,
            members: vec![team],
            score: (economy_percent - 100).clamp(0, 60)
                + runaway_score(0, army_percent, recent_captures, eliminations, false),
            vp_lead: 0,
            army_percent,
            recent_captures,
            eliminations,
            hold: false,
            economy_percent,
        })
    }

    fn runaway_has(&self, bit: i32, against: TeamId) -> bool {
        self.runaway_gene(bit) && self.runaway().is_some_and(|r| r.members.contains(&against))
    }

    /// Bit 1: no Peace with the runaway while it runs away, unless one of our cities is about
    /// to fall (`collapsing`). Stricter than the other Peace gates, which let any endangered
    /// home sue: in the Horde scenario that escape let India and the Celts sign Peace with the
    /// Mongols and freed the horde (Byzantine cities held 3.12 with this gate, 2.39 with it).
    pub(crate) fn runaway_refuses_peace(&self, against: TeamId) -> bool {
        self.runaway_leads(against) && !self.collapsing()
    }

    /// Bit 1: `against` is the runaway, before the escape above.
    pub(crate) fn runaway_leads(&self, against: TeamId) -> bool {
        self.runaway_has(1, against)
    }

    /// Public near-victory / public coalition-target guard on a prospective Alliance partner.
    /// Separates genuine near-winners (`>= 60%` progress, active Victory Hold, public coalition
    /// target, or coalition pact target) from a stale local `containment_target`.
    pub(crate) fn partner_is_near_victory(&self, other: TeamId) -> bool {
        let v = self.view();
        crate::hold::rival_hold_of(v, other).is_some()
            || crate::diplomacy::coalition_target(v) == Some(other)
            || v.diplomacy.pact.as_ref().is_some_and(|p| p.target == other)
            || v.standings
                .iter()
                .find(|s| s.team == other && s.target > 0)
                .is_some_and(|s| s.vp * 100 / s.target >= 60)
    }

    /// Reach of `partner` to `threat` in percent (0..=100). When `partner` is already at War
    /// with `threat` with a public army and none of its cities or units are revealed yet under
    /// fog, treat its war-front reach as 100%; known-distant partners (`> 16` hexes) remain 0.
    fn partner_reach_percent(&self, partner: TeamId, threat: TeamId) -> i32 {
        let v = self.view();
        let reach = self.helper_reach_percent(partner, threat);
        if reach > 0 {
            return reach;
        }
        if v.teams_at_war(partner, threat) && army(v, partner) > 0 {
            let partner_seen = v.cities.iter().any(|c| v.team_of(c.owner) == partner)
                || v.units
                    .iter()
                    .any(|u| u.military && v.team_of(u.owner) == partner);
            if !partner_seen {
                return 100;
            }
        }
        0
    }

    /// Credible reachable army contribution of `partner` against `threat`, scaled 0..=100
    /// (0 when `partner` has zero public army, known-distant presence with zero reach, or brings
    /// less than 5% of `threat`'s army — at both Peace and War — rising linearly to 100% once
    /// `partner` brings at least 12.5% of `threat`'s army within reach).
    pub(crate) fn partner_help_scale(&self, partner: TeamId, threat: TeamId) -> i32 {
        let v = self.view();
        let a = army(v, partner);
        let t_army = army(v, threat).max(1);
        let reach = self.partner_reach_percent(partner, threat);
        if reach <= 0 || a <= 0 {
            return 0;
        }
        let brought = a * reach / 100;
        if brought * 100 < t_army * 5 {
            return 0;
        }
        (brought * 800 / t_army).clamp(1, 100)
    }

    /// Bit 1: what an Alliance with `other` is worth against a runaway or tyrant that `other`
    /// is already fighting. Smooth and deterministic on public tyranny/runaway signals: 0 unless
    /// `other` is at war with the threat, neither side is allied to it, `other` is not near
    /// victory, we can reach the threat, and `other` brings credible reachable force.
    pub(crate) fn runaway_alliance_value(&self, other: TeamId) -> i32 {
        if !self.runaway_gene(1) {
            return 0;
        }
        let v = self.view();
        if self.partner_is_near_victory(other) {
            return 0;
        }
        let allied_with = |a: TeamId, b: TeamId| {
            v.diplomacy.relations.iter().any(|r| {
                r.between(a, b) && r.state == legatum_core::diplomacy::RelationState::Alliance
            })
        };
        let read_leader = self.runaway_read();
        let best = v
            .players
            .iter()
            .filter(|p| p.alive && p.team != v.team && p.team != other)
            .map(|p| p.team)
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .filter(|&leader| {
                v.teams_at_war(other, leader)
                    && !allied_with(v.team, leader)
                    && !allied_with(other, leader)
                    && self.helper_reach_percent(v.team, leader) > 0
                    && self.partner_help_scale(other, leader) > 0
            })
            .filter_map(|leader| {
                let mut t_score = self.tyrant_threat(v.team, leader);
                if let Some(ref r) = read_leader
                    && r.team == leader
                {
                    t_score = t_score.max(r.score.min(100));
                }
                (t_score > 0).then_some((t_score, leader))
            })
            .max_by_key(|&(t_score, leader)| (t_score, std::cmp::Reverse(leader)));
        let Some((t_score, leader)) = best else {
            return 0;
        };
        let reach_me = self.helper_reach_percent(v.team, leader);
        let reach_other = self.partner_reach_percent(other, leader);
        let partner_scale = self.partner_help_scale(other, leader);
        let brought = army(v, v.team) * reach_me / 100 + army(v, other) * reach_other / 100;
        let slow = (brought * 100 / army(v, leader).max(1)).clamp(0, 100);
        let raw = 15 + slow * 35 / 100;
        raw * (t_score * 2).min(100) / 100 * partner_scale / 100
    }

    /// Whether we are already at War with `target` or can legally declare War on it without
    /// breaching an Alliance (`pact::standing_members` / `pact::launch` use `breach: false`).
    pub(crate) fn can_fight_coalition_target(&self, target: TeamId) -> bool {
        let v = self.view();
        v.teams_at_war(v.team, target)
            || self.diplomatic_action_legal(&Order::DeclareWar {
                against: target,
                breach: false,
            })
    }

    /// Coalition pact (rules 97, gene `coalition_pact`): pledge to the pact against the race
    /// panel's coalition target by a seeded draw, drawn afresh each turn, whose percent is half
    /// our wariness of it. A rising lead raises the chance smoothly, so there is no line to sit
    /// under. Hard only. Never pledge while unable to declare War (e.g., under truce), whether or
    /// not the pact has launched, so we never join and immediately drop out on the next turn.
    pub(crate) fn coalition_pledge(&self) -> Option<Order> {
        let v = self.view();
        let pact = v.diplomacy.pact.as_ref()?;
        if pact.members.contains(&v.team)
            || pact.join_blocked.is_some()
            || !self.can_fight_coalition_target(pact.target)
            || (v.teams_at_war(v.team, pact.target) && self.wants_peace(pact.target))
        {
            return None;
        }
        // Limited wars: a neighbour of a conqueror knows who is next, at every difficulty.
        if pact.conquest.is_some() && pact.neighbour {
            return Some(Order::Coalition {
                against: pact.target,
                join: true,
            });
        }
        if self.difficulty != AiDifficulty::Hard {
            return None;
        }
        let chance = (self.wariness(v.team, pact.target) / 2).clamp(0, 100);
        let key = (u64::from(pact.target.0) << 32) | u64::from(v.turn);
        self.wary_draw(7, key, chance).then_some(Order::Coalition {
            against: pact.target,
            join: true,
        })
    }

    /// Smooth public tyranny & runaway threat of `target` as seen by `observer` (0..=100),
    /// using only public `PlayerView` facts (deeds + leads). Zero when `observer` is `target`,
    /// either is eliminated, or `observer` is allied to `target`.
    pub(crate) fn tyrant_threat(&self, observer: TeamId, target: TeamId) -> i32 {
        let v = self.view();
        if v.diplomacy.relations.iter().any(|r| {
            r.between(observer, target)
                && r.state == legatum_core::diplomacy::RelationState::Alliance
        }) {
            return 0;
        }
        self.tyrant_threat_raw(observer, target)
    }

    /// Public tyranny & runaway threat of `target` from `observer`'s perspective (0..=100),
    /// ignoring any existing Alliance between `observer` and `target` so an existing ally's
    /// threat can be compared against a third party's.
    pub(crate) fn tyrant_threat_raw(&self, observer: TeamId, target: TeamId) -> i32 {
        let v = self.view();
        if observer == target || !alive(v, observer) || !alive(v, target) {
            return 0;
        }
        // Per-seat captures and eliminations are summed across seats on `target`; `wars_declared`
        // in ThreatTracker is already a distinct team-level count, so take the max across seats.
        let (captures, eliminations, tracked_wars) = self.opponents.map_or((0, 0, 0), |m| {
            m.threats
                .scores
                .values()
                .filter(|t| v.team_of(t.rival) == target)
                .fold((0u32, 0u32, 0u32), |(c, e, w), t| {
                    (
                        c + t.recent_captures,
                        e + t.eliminations,
                        w.max(t.wars_declared),
                    )
                })
        });
        let limited_conq = v
            .diplomacy
            .limited
            .as_ref()
            .and_then(|l| l.conquests.iter().find(|c| c.team == target))
            .map_or(0, |c| c.points.max(0) as u32);
        // Count distinct war IDs initiated by `target` so defending allies joining one war do not
        // multiply `wars_declared`.
        let mut war_ids = std::collections::BTreeSet::new();
        let mut unkeyed_wars = 0u32;
        for r in &v.diplomacy.relations {
            if r.state == legatum_core::diplomacy::RelationState::War && r.declarers == [target] {
                match r.war_id {
                    Some(id) => {
                        war_ids.insert(id);
                    }
                    None => unkeyed_wars += 1,
                }
            }
        }
        let live_declared = war_ids.len() as u32 + unkeyed_wars;
        let conquests = captures.max(limited_conq);
        let wars_declared = tracked_wars.max(live_declared);

        // Normalize every team's VP progress to a 10-VP scale (in tenths, 0..=100) so multi-seat
        // teams with higher VP targets (e.g. 8/20 = 40) are compared fairly against solo teams
        // (e.g. 7/10 = 70).
        let prog_100 = |t: TeamId| -> i32 {
            v.standings
                .iter()
                .find(|s| s.team == t && s.target > 0)
                .map_or(0, |s| (100 * s.vp / s.target) as i32)
        };
        let target_progress = prog_100(target);
        let obs_progress = prog_100(observer);
        let best_other_progress = v
            .standings
            .iter()
            .filter(|s| s.team != target && alive(v, s.team) && s.target > 0)
            .map(|s| (100 * s.vp / s.target) as i32)
            .max()
            .unwrap_or(0);
        let vp_lead_observer = (target_progress - obs_progress) / 10;
        let vp_lead_next = (target_progress - best_other_progress) / 10;
        let hold = crate::hold::rival_hold_of(v, target).is_some();

        let team_econ = |t: TeamId| -> i32 {
            v.players
                .iter()
                .filter(|p| p.alive && p.team == t)
                .map(|p| p.economy.max(0))
                .sum()
        };
        let team_cities = |t: TeamId| -> i32 {
            v.players
                .iter()
                .filter(|p| p.alive && p.team == t)
                .map(|p| p.cities as i32)
                .sum()
        };
        let army_percent = army(v, target) * 100 / army(v, observer).max(1);
        let economy_percent = team_econ(target) * 100 / team_econ(observer).max(1);
        let city_lead = team_cities(target) - team_cities(observer);
        let near = self.helper_reach_percent(observer, target);
        tyrant_threat_score(
            conquests,
            eliminations,
            wars_declared,
            vp_lead_observer,
            vp_lead_next,
            target_progress,
            hold,
            army_percent,
            economy_percent,
            city_lead,
            near,
        )
    }

    /// Strongest shared living third-party tyrant/runaway threat between `v.team` and `other`,
    /// returning `(threat_team, shared_threat_0_to_100)`.
    /// Respects every anti-exploit guardrail: 0 when `other` is near victory, when either side
    /// is allied to `threat`, or when either side cannot credibly act against `threat` (zero
    /// reach for either side, or unarmed partner — at both Peace and War).
    pub(crate) fn shared_tyrant_threat(&self, other: TeamId) -> Option<(TeamId, i32)> {
        if self.difficulty != AiDifficulty::Hard {
            return None;
        }
        let v = self.view();
        if other == v.team || !alive(v, other) || self.partner_is_near_victory(other) {
            return None;
        }
        let allied_with = |a: TeamId, b: TeamId| {
            v.diplomacy.relations.iter().any(|r| {
                r.between(a, b) && r.state == legatum_core::diplomacy::RelationState::Alliance
            })
        };
        v.players
            .iter()
            .filter(|p| p.alive && p.team != v.team && p.team != other)
            .map(|p| p.team)
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .filter_map(|t| {
                if allied_with(v.team, t) || allied_with(other, t) {
                    return None;
                }
                if self.helper_reach_percent(v.team, t) <= 0
                    || self.partner_help_scale(other, t) <= 0
                {
                    return None;
                }
                let shared = self
                    .tyrant_threat(v.team, t)
                    .min(self.tyrant_threat(other, t));
                (shared > 0).then_some((t, shared))
            })
            .max_by_key(|&(t, shared)| (shared, std::cmp::Reverse(t)))
    }

    /// Wariness (gene `runaway_coalition` bit 4; the designer, 2026-11-08): how much `observer`
    /// should fear `target` as the next conqueror, from public information only and hidden from
    /// the player. Cities it captured recently (1 to 2 barely register, 3 to 5 are a roll-over),
    /// empires it eliminated, a visible army against the observer's, and its VP lead, all scaled
    /// by how near it is to the observer (the next target is the one in its path).
    pub(crate) fn wariness(&self, observer: TeamId, target: TeamId) -> i32 {
        let v = self.view();
        if observer == target || !alive(v, observer) || !alive(v, target) {
            return 0;
        }
        let (captures, eliminations) = self.opponents.map_or((0, 0), |m| {
            m.threats
                .scores
                .values()
                .filter(|t| v.team_of(t.rival) == target)
                .fold((0u32, 0u32), |(c, e), t| {
                    (c + t.recent_captures, e + t.eliminations)
                })
        });
        let vp = |t: TeamId| {
            v.standings
                .iter()
                .find(|s| s.team == t)
                .map_or(0, |s| s.vp as i32)
        };
        wariness_score(
            captures,
            eliminations,
            army(v, target) * 100 / army(v, observer).max(1),
            vp(target) - vp(observer),
            self.helper_reach_percent(observer, target),
        )
    }

    /// The empire we are most wary of, with how much (any wariness above 0).
    pub(crate) fn top_wariness(&self) -> Option<(TeamId, i32)> {
        *self.top_wariness_cache.get_or_init(|| {
            let v = self.view();
            let mut seen = [0u64; 4];
            let mut best: Option<(TeamId, i32)> = None;
            for p in &v.players {
                if !p.alive || p.team == v.team {
                    continue;
                }
                let word = (p.team.0 >> 6) as usize;
                let bit = 1u64 << (p.team.0 & 63);
                if (seen[word] & bit) != 0 {
                    continue;
                }
                seen[word] |= bit;
                let w = self.wariness(v.team, p.team);
                if w > 0
                    && best.is_none_or(|(bt, bw)| {
                        (w, std::cmp::Reverse(p.team)) > (bw, std::cmp::Reverse(bt))
                    })
                {
                    best = Some((p.team, w));
                }
            }
            best
        })
    }

    /// A yes/no choice for one purpose, drawn from a seeded stream that holds for `HOLD` turns
    /// (no flicker, and nothing to game by sitting one point under a line): true with
    /// probability `percent`.
    fn wary_draw(&self, purpose: u64, key: u64, percent: i32) -> bool {
        #[cfg(test)]
        if FORCE_DRAWS.with(std::cell::Cell::get) {
            return percent > 0;
        }
        let v = self.view();
        let mut r = legatum_core::rng::Rng::derive(
            self.seed,
            &[
                0x3A21_0B10,
                purpose,
                u64::from(v.team.0),
                key,
                u64::from(v.turn / 8),
            ],
        );
        (r.range(0, 99) as i32) < percent
    }

    /// Bit 4 (anti-tyrant / anti-runaway coalition): what an Alliance with `other` is worth
    /// against the shared threat we both face. Under `defensive_bloc >= 2` (default Hard),
    /// rises smoothly and deterministically with `shared_tyrant_threat` across both Peace and
    /// War — able to outweigh ordinary dislike against a serious tyrant or runaway while
    /// returning 0 for near-winners, allies of the tyrant, or distant/unarmed partners.
    pub(crate) fn runaway_bloc_value(&self, other: TeamId) -> i32 {
        if !self.runaway_gene(4) {
            return 0;
        }
        let v = self.view();
        if self.decisions.defensive_bloc >= 2 && crate::diplomacy::alliance_acquainted(v) {
            let Some((threat, shared_t)) = self.shared_tyrant_threat(other) else {
                return 0;
            };
            let excess = (shared_t - 15).max(0);
            if excess == 0 {
                return 0;
            }
            let reach_me = self.helper_reach_percent(v.team, threat);
            let reach_other = self.partner_reach_percent(other, threat);
            let partner_scale = self.partner_help_scale(other, threat);
            let brought = army(v, v.team) * reach_me / 100 + army(v, other) * reach_other / 100;
            let slow = (brought * 100 / army(v, threat).max(1)).clamp(0, 100);
            let near = nearest_known(v, other).is_some_and(|d| d <= 8);
            let raw = shared_t * 75 / 100 + slow * 30 / 100 + 10 * i32::from(near);
            let ramp = (excess * 100 / 30).min(100);
            return raw * ramp / 100 * partner_scale / 100;
        }
        let Some((threat, strength_w)) = self.bloc_threat(other) else {
            return 0;
        };
        let ready = self
            .ctx
            .own_units
            .iter()
            .filter(|u| u.military && u.kind != UnitKind::Scout)
            .count()
            > self.ctx.own_cities.len();
        let fall_warning =
            if ready && !v.teams_at_war(other, threat) && self.top_threat_team() == Some(threat) {
                self.ctx
                    .own_cities
                    .iter()
                    .map(|c| self.neighbour_fall_power(c))
                    .max()
                    .unwrap_or(0)
            } else {
                0
            };
        let normal_pass = v.teams_at_war(v.team, threat)
            || self.reachable_war_force(threat)
            || self.busy_leader_front(threat)
            || fall_warning > 0;
        let reach_me = self.helper_reach_percent(v.team, threat);
        let reach_other = self.helper_reach_percent(other, threat);
        let at_peace_with = |a: TeamId, b: TeamId| {
            v.diplomacy
                .relations
                .iter()
                .find(|r| r.between(a, b))
                .is_none_or(|r| r.state == legatum_core::diplomacy::RelationState::Peace)
        };
        let relaxed_peaceful = self.decisions.defensive_bloc > 0
            && at_peace_with(v.team, threat)
            && at_peace_with(other, threat)
            && crate::diplomacy::alliance_acquainted(v)
            && reach_me > 0
            && reach_other > 0
            && self.diplomatic_target() != Some(other)
            && crate::hold::rival_hold_of(v, other).is_none();
        if !normal_pass && !relaxed_peaceful {
            return 0;
        }
        let brought = army(v, v.team) * reach_me / 100 + army(v, other) * reach_other / 100;
        let slow = (brought * 100 / army(v, threat).max(1)).clamp(0, 100);
        let near = nearest_known(v, other).is_some_and(|d| d <= 8);
        let raw = strength_w * 40 / 100
            + slow * 30 / 100
            + 10 * i32::from(near)
            + fall_warning.min(50) / 2;
        if !self.wary_draw(1, u64::from(other.0) << 8 | u64::from(threat.0), strength_w) {
            return 0;
        }
        raw
    }

    /// The empire both we and `other` are wary of, and the weaker of the two scores.
    fn bloc_threat(&self, other: TeamId) -> Option<(TeamId, i32)> {
        let v = self.view();
        v.players
            .iter()
            .filter(|p| p.alive && p.team != v.team && p.team != other)
            .map(|p| p.team)
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .map(|t| (t, self.wariness(v.team, t).min(self.wariness(other, t))))
            .filter(|(_, w)| *w > 0)
            .max_by_key(|(t, w)| (*w, std::cmp::Reverse(*t)))
    }

    /// Bit 4: smooth deterministic discount (0..=100%) on `bloc_size_cost` for a coalition
    /// united against a shared tyrant or runaway. Prevents `-60`/`-120` bloc-size cliffs from
    /// killing 3+ empire anti-tyrant alliances while keeping ordinary peacetime megablocs costly.
    pub(crate) fn coalition_size_discount(&self, merged: &[TeamId], other: TeamId) -> i32 {
        if !self.runaway_gene(4) || merged.len() <= 2 {
            return 0;
        }
        let v = self.view();
        let Some((threat, shared_t)) = self.shared_tyrant_threat(other) else {
            return 0;
        };
        if merged.contains(&threat) || self.partner_help_scale(other, threat) < 40 {
            return 0;
        }
        let any_allied_to_threat = merged.iter().any(|&m| {
            v.diplomacy.relations.iter().any(|r| {
                r.between(m, threat) && r.state == legatum_core::diplomacy::RelationState::Alliance
            })
        });
        if any_allied_to_threat {
            return 0;
        }
        if merged.len() == 3 {
            ((shared_t - 25) * 100 / 25).clamp(0, 100)
        } else {
            ((shared_t - 35) * 100 / 25).clamp(0, 100)
        }
    }

    /// Bit 32: more home troops while wary, in proportion: one extra defender per city of ours
    /// within 10 tiles of the empire we fear most, drawn by wariness (seeded).
    pub(crate) fn wary_guard(&self) -> i32 {
        if !self.runaway_gene(32) {
            return 0;
        }
        let Some((threat, w)) = self.top_wariness() else {
            return 0;
        };
        if !self.wary_draw(2, u64::from(threat.0), w) {
            return 0;
        }
        let v = self.view();
        self.ctx
            .own_cities
            .iter()
            .filter(|c| {
                v.cities
                    .iter()
                    .any(|tc| v.team_of(tc.owner) == threat && tc.pos.distance(c.pos) <= 10)
            })
            .count() as i32
    }

    /// Bit 16 (coalition wars fight at once): the empire we are at war with, wary of, and that
    /// another empire not on its side is at war with too. Its war is a coalition's.
    fn coalition_enemy(&self) -> Option<TeamId> {
        if !self.runaway_gene(16) {
            return None;
        }
        let v = self.view();
        v.players
            .iter()
            .filter(|p| p.alive && p.team != v.team && v.teams_at_war(v.team, p.team))
            .map(|p| p.team)
            .filter(|t| {
                // All in at a chance that grows with the square of wariness: next to nothing
                // for a mild worry (the seat gate measured every war all-in at -3.6 pp).
                let w = self.wariness(v.team, *t);
                self.wary_draw(5, u64::from(t.0), w * w / 100)
            })
            .find(|t| {
                v.players.iter().any(|q| {
                    q.alive && q.team != *t && q.team != v.team && v.teams_at_war(q.team, *t)
                })
            })
    }

    /// Bit 1: joining a war on a runaway or tyrant (an ally's call to arms, or a defensive
    /// war an Alliance brings) scales smoothly with public threat when we are at war or can
    /// reach it, plus the exposed-flank bonus when the threat is visibly busy elsewhere.
    pub(crate) fn runaway_join_bonus(&self, enemy: TeamId) -> i32 {
        if !self.runaway_gene(1) {
            return 0;
        }
        let v = self.view();
        let busy = self.busy_leader_front(enemy);
        let mut threat = self.tyrant_threat(v.team, enemy);
        if self.runaway_read().is_some_and(|r| r.team == enemy) {
            threat = threat.max(50);
        }
        let can_help = v.teams_at_war(v.team, enemy)
            || self.reachable_war_target(enemy)
            || busy
            || (threat >= 45 && self.helper_reach_percent(v.team, enemy) > 0);
        if !can_help || threat <= 0 {
            return 0;
        }
        let base = if threat >= 30 {
            (threat * 9 / 10).min(80)
        } else {
            threat * 4 / 5
        };
        base + 80 * i32::from(busy)
    }

    /// Bit 2: start a second-front operation on the runaway when its main army is committed
    /// away from its cities. Called before the operation review, so the roster fills this turn.
    pub(crate) fn start_second_front(&mut self) {
        if !(self.runaway_gene(2) || self.runaway_gene(16)) {
            return;
        }
        let v = self.view();
        if let Some(op) = &self.campaigns.operation {
            if op.running() {
                return;
            }
            if matches!(op.kind, OperationKind::Strike { .. })
                && op
                    .log
                    .end_turn
                    .is_some_and(|t| v.turn < t.saturating_add(FRONT_COOLDOWN))
            {
                return;
            }
        }
        if self
            .campaigns
            .last_strike_end_turn
            .is_some_and(|t| v.turn < t.saturating_add(FRONT_COOLDOWN))
        {
            return;
        }
        let Some((against, target)) = self.second_front_target() else {
            return;
        };
        self.campaigns.operation = Some(Operation::new(
            OperationKind::Strike {
                against,
                target,
                buy: false,
            },
            v.turn,
            FRONT_TURNS,
            self.front_radius(),
        ));
    }

    /// How far from the target own units join the strike.
    pub(crate) fn front_radius(&self) -> i32 {
        if self.runaway_gene(16) {
            ALL_IN_RADIUS
        } else {
            FRONT_RADIUS
        }
    }

    /// The runaway's city a second front strikes now, if the moment is right: we are at war
    /// with the runaway (or allied with a team that is, and may declare), its main army is
    /// visibly committed `AWAY_DISTANCE`+ tiles from its known cities (at least half its public
    /// army), none of it stands near our cities, and one of its known cities within reach is
    /// weakly held against the force we have near it.
    pub(crate) fn second_front_target(&self) -> Option<(TeamId, CityId)> {
        self.second_front_why().ok()
    }

    /// `second_front_target` with the gate that refused it (diagnostics).
    pub(crate) fn second_front_why(&self) -> Result<(TeamId, CityId), &'static str> {
        let v = self.view();
        let runaway = self.runaway();
        let coalition = self.coalition_enemy();
        let mut leaders: Vec<TeamId> = runaway
            .as_ref()
            .map(|r| r.members.clone())
            .unwrap_or_default();
        if let Some(c) = coalition
            && !leaders.contains(&c)
        {
            leaders.push(c);
        }
        // Also strike a clear public tyrant or pact target when we or an ally already fight it.
        if self.runaway_gene(2) {
            let mut extra: Vec<(i32, TeamId)> = v
                .players
                .iter()
                .filter(|p| p.alive && p.team != v.team)
                .map(|p| p.team)
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .filter(|&t| !leaders.contains(&t))
                .filter_map(|t| {
                    let st = self.tyrant_threat(v.team, t);
                    let is_pact = v.diplomacy.pact.as_ref().is_some_and(|p| p.target == t);
                    (st >= 50 || is_pact).then_some((st, t))
                })
                .collect();
            extra.sort_by_key(|&(st, t)| (std::cmp::Reverse(st), t));
            for (_, t) in extra {
                leaders.push(t);
            }
        }
        if leaders.is_empty() {
            return Err("no runaway");
        }
        let mut last = "no weak city in reach";
        for leader in leaders {
            match self.second_front_against(leader, coalition) {
                Ok(target) => return Ok(target),
                Err(reason) => last = reason,
            }
        }
        Err(last)
    }

    fn second_front_against(
        &self,
        leader: TeamId,
        coalition: Option<TeamId>,
    ) -> Result<(TeamId, CityId), &'static str> {
        let v = self.view();
        let radius = self.front_radius();
        // Bit 16: any empire a coalition is at war with gets an all-in strike (no army-away test).
        let all_in = coalition == Some(leader);
        if !all_in && !self.runaway_gene(2) {
            return Err("bit 2 off");
        }
        let at_war = v.teams_at_war(v.team, leader);
        let allied_front = !at_war
            && v.diplomacy
                .side(v.team)
                .into_iter()
                .any(|t| t != v.team && alive(v, t) && v.teams_at_war(t, leader))
            && crate::opportunity::legal_declaration(v, leader);
        if !(at_war || allied_front) {
            return Err("not at war with it, no allied front");
        }
        if !at_war && !self.reachable_war_force(leader) {
            return Err("unready leader war");
        }
        if self.collapsing() {
            return Err("collapsing");
        }
        let cities: Vec<&CityView> = v
            .cities
            .iter()
            .filter(|c| v.team_of(c.owner) == leader)
            .collect();
        if cities.is_empty() {
            return Err("no known city");
        }
        let units: Vec<&UnitView> = v
            .units
            .iter()
            .filter(|u| v.team_of(u.owner) == leader && unit_army_value(u) > 0)
            .collect();
        let total = army(v, leader);
        if total <= 0 {
            return Err("no public army");
        }
        // Its main army, measured from each candidate city: at least half its public army is
        // visibly `AWAY_DISTANCE`+ tiles from that city (busy elsewhere, often at a third
        // empire's cities, which may be near cities it captured there).
        let away_from = |at: legatum_core::Hex| -> i32 {
            units
                .iter()
                .filter(|u| u.pos.distance(at) >= AWAY_DISTANCE)
                .map(|u| unit_army_value(u))
                .sum()
        };
        if !all_in && !cities.iter().any(|c| away_from(c.pos) * 2 >= total) {
            return Err("army not away");
        }
        // Its army at our door is no second front: it is the first.
        if units.iter().any(|u| {
            self.ctx
                .own_cities
                .iter()
                .any(|c| c.pos.distance(u.pos) <= 6)
        }) {
            return Err("army at our door");
        }
        let ours: Vec<&UnitView> = self
            .ctx
            .own_units
            .iter()
            .copied()
            .filter(|u| u.military && u.kind != UnitKind::Scout && !data::is_aircraft(u.kind))
            .collect();
        cities
            .iter()
            .filter_map(|c| {
                let away = away_from(c.pos);
                if !all_in && away * 2 < total {
                    return None;
                }
                // What the runaway can have here: its public army less what we see away from
                // this city, shared by its cities we cannot see into.
                let home = (total - away).max(0);
                // Reachable: the city itself, or (at Peace, its land closed to us until War)
                // a tile of the staging ring the strike assembles on.
                let reach = |o: &CityView| {
                    self.ctx.reachable(o.pos, c.pos)
                        || c.pos
                            .ring(3)
                            .into_iter()
                            .any(|h| self.ctx.reachable(o.pos, h))
                };
                if !self
                    .ctx
                    .own_cities
                    .iter()
                    .any(|o| o.pos.distance(c.pos) <= radius && reach(o))
                {
                    return None;
                }
                let force: Vec<&&UnitView> = ours
                    .iter()
                    .filter(|u| u.pos.distance(c.pos) <= radius)
                    .collect();
                if force.len() < 2 {
                    return None;
                }
                let power: i32 = force
                    .iter()
                    .map(|u| crate::analysis::threat_power(v, u))
                    .sum();
                let defenders: i32 = if c.visible {
                    units
                        .iter()
                        .filter(|u| u.pos.distance(c.pos) <= 2)
                        .map(|u| crate::analysis::threat_power(v, u))
                        .sum()
                } else {
                    // Unseen: its share of the army at home, in the same units as threat power
                    // (a Strongest Army point is a twentieth of a strength-20 unit squared).
                    let unseen = cities.iter().filter(|c| !c.visible).count().max(1) as i32;
                    let share = home / unseen;
                    // value = s^2 / 20, so strength = sqrt(20 * value); a cheap integer root.
                    isqrt(20 * share)
                };
                let city = crate::analysis::city_power(v, c);
                let need = city * if c.walls { 250 } else { 150 } / 100 + defenders * 3 / 2;
                if power < need
                    || (!at_war
                        && self.decisions.reachable_wars > 0
                        && self.campaign_outlook(c).is_none())
                {
                    return None;
                }
                Some({
                    let distance = self
                        .ctx
                        .own_cities
                        .iter()
                        .map(|o| o.pos.distance(c.pos))
                        .min()
                        .unwrap_or(99);
                    ((need * 100 / power.max(1), distance, c.id), c.id)
                })
            })
            .min_by_key(|(key, _)| *key)
            .map(|(_, id)| (leader, id))
            .ok_or("no weak city in reach")
    }
}

fn isqrt(n: i32) -> i32 {
    if n <= 0 {
        return 0;
    }
    let mut x = n;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Knobs;
    use crate::fixture::{ENEMY, ME, ViewBuilder, off};
    use crate::operation::OperationOutcome;
    use legatum_core::diplomacy::{DiplomaticAction, Relation, RelationState, TreatyKind};
    use legatum_core::view::TeamStanding;
    use legatum_core::{Faction, Order, PlayerId};

    /// Fixture teams: we are team 0 (players 0 and 1), ENEMY is team 2, player 3 is team 3.
    const THIRD: PlayerId = PlayerId(3);

    fn relation(a: TeamId, b: TeamId, state: RelationState) -> Relation {
        // Relations are stored with the lower team first.
        Relation {
            a: a.min(b),
            b: a.max(b),
            state,
            effective_turn: 10,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: (state == RelationState::War).then_some(7),
            declarers: vec![],
        }
    }

    fn standings(v: &mut PlayerView, vps: [(u8, u32); 3]) {
        v.standings = vps
            .map(|(team, vp)| TeamStanding {
                team: TeamId(team),
                members: vec![PlayerId(team)],
                vp,
                target: 12,
                victory_hold: None,
            })
            .to_vec()
            .into();
    }

    fn armies(v: &mut PlayerView, values: [(PlayerId, i32); 3]) {
        crate::fixture::set_armies(v, &values);
    }

    /// ENEMY (team 2) leads 6 VP to 2 with the strongest army and twice our army. Its city is 8
    /// tiles east of ours; its army of four Spearmen is 10+ tiles from it, far to the south.
    fn runaway_view(at_war: bool) -> PlayerView {
        let mut v = ViewBuilder::new(40, 30)
            .faction(Faction::Sparta)
            .gold(1000)
            .city(1, ME, off(4, 5), 3)
            .city(2, ENEMY, off(12, 5), 3)
            .unit(1, ME, UnitKind::Spearman, off(5, 5))
            .unit(2, ME, UnitKind::Spearman, off(5, 6))
            .unit(3, ME, UnitKind::Spearman, off(4, 6))
            .unit(10, ENEMY, UnitKind::Spearman, off(12, 20))
            .unit(11, ENEMY, UnitKind::Spearman, off(13, 20))
            .unit(12, ENEMY, UnitKind::Spearman, off(12, 21))
            .unit(13, ENEMY, UnitKind::Spearman, off(13, 21))
            .build();
        v.diplomacy.legacy = false;
        standings(&mut v, [(0, 2), (2, 6), (3, 1)]);
        let spearman = unit_army_value(&v.units.iter().find(|u| u.id.0 == 10).unwrap().clone());
        armies(
            &mut v,
            [(ME, 3 * spearman), (ENEMY, 4 * spearman), (THIRD, spearman)],
        );
        let me = v.team;
        let leader = v.team_of(ENEMY);
        let third = v.team_of(THIRD);
        v.diplomacy.relations = vec![
            relation(
                me,
                leader,
                if at_war {
                    RelationState::War
                } else {
                    RelationState::Peace
                },
            ),
            relation(third, leader, RelationState::War),
            relation(me, third, RelationState::Peace),
        ];
        if !at_war {
            v.diplomacy.actions.push(DiplomaticAction {
                new_wars: Vec::new(),
                calls: Vec::new(),
                also_agree: Vec::new(),
                order: Order::DeclareWar {
                    against: leader,
                    breach: false,
                },
                effective_turn: v.turn,
                cost: 0,
                blocked_reason: None,
                upkeep: 0,
                betrayal: false,
            });
        }
        v
    }

    fn planner(v: &PlayerView, gene: i32) -> Planner<'_> {
        let mut p = Planner::new(v, Knobs::for_faction(Faction::Sparta), Faction::Sparta, 1);
        p.difficulty = AiDifficulty::Hard;
        p.plan_routing = true;
        p.decisions.runaway_coalition = gene;
        FORCE_DRAWS.with(|f| f.set(true));
        p
    }

    #[test]
    fn public_gold_and_local_force_gate_a_new_leader_war() {
        let mut v = runaway_view(false);
        let leader = v.team_of(ENEMY);
        let enemy_city = v.cities.iter().find(|c| c.owner == ENEMY).unwrap().clone();
        for id in [90, 91] {
            let mut city = enemy_city.clone();
            city.id = CityId(id);
            v.cities.push(city);
        }
        v.players[ENEMY.0 as usize].cities = 3;
        v.players[ENEMY.0 as usize].gold = 0;
        assert!(
            planner(&v, 1).reachable_war_force(leader),
            "own={:?} enemy={:?} era={:?}",
            v.units
                .iter()
                .filter(|u| u.owner == ME)
                .map(|u| (u.pos, u.military, u.strength))
                .collect::<Vec<_>>(),
            v.cities
                .iter()
                .filter(|c| c.owner == ENEMY)
                .map(|c| c.pos)
                .collect::<Vec<_>>(),
            v.players[ENEMY.0 as usize].era
        );
        v.players[ENEMY.0 as usize].gold = 2_097;
        assert!(!planner(&v, 1).reachable_war_force(leader));
        assert!(planner(&v, 1).runaway_join_bonus(leader) >= 120);
        let me = v.team;
        let third = v.team_of(THIRD);
        for relation in &mut v.diplomacy.relations {
            if relation.between(me, third) {
                relation.state = RelationState::Alliance;
            }
        }
        assert_eq!(planner(&v, 3).second_front_why(), Err("unready leader war"));
        let mut off = planner(&v, 1);
        off.decisions.reachable_wars = 0;
        assert!(off.reachable_war_force(leader));
        assert!(off.runaway_join_bonus(leader) >= 120);
        v.players[ENEMY.0 as usize].gold = 0;
        assert!(planner(&v, 1).runaway_join_bonus(leader) >= 120);
        let mut fog = v.clone();
        fog.cities
            .retain(|c| c.owner != ENEMY || c.id == enemy_city.id);
        fog.players[ENEMY.0 as usize].cities = 1;
        fog.units.retain(|u| u.owner != ENEMY);
        assert!(!planner(&fog, 1).reachable_war_force(leader));
        for unit in v.units.iter_mut().filter(|u| u.owner == ME) {
            unit.pos = legatum_core::Hex::new(0, 20);
        }
        assert!(!planner(&v, 1).reachable_war_force(leader));
    }

    #[test]
    fn marching_force_can_reach_a_race_city_without_opening_ordinary_wars() {
        let mut v = runaway_view(false);
        let leader = v.team_of(ENEMY);
        v.players[ENEMY.0 as usize].gold = 0;
        for unit in v.units.iter_mut().filter(|u| u.owner == ME) {
            unit.pos = legatum_core::Hex::new(0, 20);
        }
        let mut on = planner(&v, 1);
        on.decisions.reachable_wars = 1;
        assert!(!on.reachable_war_force(leader));
        assert!(on.reachable_war_force_by(leader, 10));
    }

    #[test]
    fn the_score_reads_public_signs() {
        assert_eq!(runaway_score(4, 100, 0, 0, false), 60);
        assert_eq!(runaway_score(2, 160, 0, 0, false), 45);
        assert_eq!(runaway_score(1, 100, 1, 0, false), 25);
        assert_eq!(runaway_score(1, 100, 0, 0, true), 75);
        assert_eq!(runaway_score(9, 900, 9, 9, false), 60 + 25 + 40 + 40);
    }

    #[test]
    fn allied_teams_are_read_one_team_at_a_time() {
        let mut v = runaway_view(false);
        let me = v.team;
        let first = v.team_of(ENEMY);
        let second = v.team_of(THIRD);
        let mut city = v.cities.iter().find(|c| c.owner == ENEMY).unwrap().clone();
        city.id = CityId(90);
        city.owner = THIRD;
        city.pos = off(16, 5);
        v.cities.push(city);
        standings(&mut v, [(me.0, 3), (first.0, 2), (second.0, 2)]);
        v.diplomacy.relations.retain(|r| !r.between(first, second));
        v.diplomacy
            .relations
            .push(relation(first, second, RelationState::Alliance));
        assert_eq!(planner(&v, 1).runaway_read(), None);
    }

    #[test]
    fn a_vp_and_army_leader_is_a_runaway_and_a_close_race_is_not() {
        let v = runaway_view(true);
        let r = planner(&v, 3).runaway().expect("runaway");
        assert_eq!(r.team, v.team_of(ENEMY));
        assert_eq!(r.vp_lead, 4);
        assert!(r.army_percent > 100);
        let mut close = v.clone();
        standings(&mut close, [(0, 5), (2, 6), (3, 1)]);
        // No cutoff: a close race is the same read with a lower score (a lower chance).
        let lesser = planner(&close, 3).runaway_read().expect("read");
        assert!(lesser.score < r.score, "{} {}", lesser.score, r.score);
        // We are never our own runaway.
        let mut ours = v.clone();
        standings(&mut ours, [(0, 9), (2, 6), (3, 1)]);
        assert_eq!(planner(&ours, 3).runaway(), None);
    }

    #[test]
    fn no_peace_with_the_runaway_under_bit_one() {
        let v = runaway_view(true);
        let leader = v.team_of(ENEMY);
        assert!(planner(&v, 1).runaway_refuses_peace(leader));
        assert!(!planner(&v, 0).runaway_refuses_peace(leader));
        assert_eq!(
            planner(&v, 1).wants_peace_why(leader),
            (false, "runaway leader")
        );
    }

    #[test]
    fn an_alliance_with_the_runaways_enemy_is_worth_its_army() {
        let mut v = runaway_view(true);
        let third = v.team_of(THIRD);
        let order = Order::ProposeTreaty {
            to: third,
            kind: TreatyKind::Alliance,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        };
        let budget = crate::diplomacy::TreatyBudget::of(&v);
        let value = planner(&v, 1).runaway_alliance_value(third);
        assert!(value >= 15, "value {value}");
        assert_eq!(planner(&v, 0).runaway_alliance_value(third), 0);
        let on = planner(&v, 1).treaty_score(third, TreatyKind::Alliance, &order, &budget);
        let off = planner(&v, 0).treaty_score(third, TreatyKind::Alliance, &order, &budget);
        assert_eq!(on.unwrap() - off.unwrap(), value);
        // Not at war with the runaway: no coalition value.
        let leader = v.team_of(ENEMY);
        for r in &mut v.diplomacy.relations {
            if r.between(third, leader) {
                r.state = RelationState::Peace;
            }
        }
        assert_eq!(planner(&v, 1).runaway_alliance_value(third), 0);
    }

    #[test]
    fn a_busy_leader_opens_a_reachable_front_without_a_funded_siege() {
        let mut v = ViewBuilder {
            view: runaway_view(false),
        }
        .unit(4, ME, UnitKind::Spearman, off(5, 7))
        .build();
        let target = v.team_of(ENEMY);
        let p = planner(&v, 1);
        assert!(p.busy_leader_front(target));
        assert!(p.busy_front_prize(target) > 0);
        assert!(p.runaway_join_bonus(target) >= 120);
        let mut thin = runaway_view(false);
        thin.units.retain(|u| u.owner != ME || u.id.0 == 1);
        thin.units.iter_mut().find(|u| u.id.0 == 1).unwrap().pos = off(9, 5);
        assert!(!planner(&thin, 1).busy_leader_front(target));
        let mut marginal = v.clone();
        standings(&mut marginal, [(0, 2), (2, 3), (3, 1)]);
        assert!(!planner(&marginal, 1).busy_leader_front(target));
        let third = v.team_of(THIRD);
        for relation in &mut v.diplomacy.relations {
            if relation.between(target, third) {
                relation.state = RelationState::Peace;
            }
        }
        assert!(!planner(&v, 1).busy_leader_front(target));
    }

    #[test]
    fn the_second_front_strikes_the_empty_city_behind_the_runaways_army() {
        let v = runaway_view(true);
        let mut p = planner(&v, 2);
        assert_eq!(p.second_front_target(), Some((v.team_of(ENEMY), CityId(2))));
        p.start_second_front();
        p.review_operation();
        p.update_roster();
        p.reconcile_campaign();
        p.choose_plan();
        p.note_operation_took();
        let op = p.campaigns.operation.clone().expect("operation");
        assert!(op.log.took, "{op:?}");
        assert_eq!(op.roster.len(), 3);
        p.plan_military();
        let target = off(12, 5);
        let marched = p
            .orders
            .iter()
            .filter(|o| match o {
                Order::MoveUnit { unit, to } => v
                    .units
                    .iter()
                    .find(|u| u.id == *unit)
                    .is_some_and(|u| to.distance(target) < u.pos.distance(target)),
                _ => false,
            })
            .count();
        assert_eq!(marched, 3);
        // Without bit 2 nothing starts.
        let mut off_p = planner(&v, 1);
        off_p.start_second_front();
        assert!(off_p.campaigns.operation.is_none());
    }

    #[test]
    fn an_ally_of_the_runaways_enemy_opens_the_front_by_declaring() {
        let mut v = runaway_view(false);
        let me = v.team;
        let third = v.team_of(THIRD);
        for r in &mut v.diplomacy.relations {
            if r.between(me, third) {
                r.state = RelationState::Alliance;
            }
        }
        let mut old = planner(&v, 2);
        old.decisions.reachable_wars = 0;
        assert_eq!(old.second_front_target().map(|(_, c)| c), Some(CityId(2)));
        assert_eq!(planner(&v, 2).second_front_target(), None);
        // At Peace with the runaway and allied with nobody at war with it: no front.
        let lone = runaway_view(false);
        assert_eq!(planner(&lone, 2).second_front_target(), None);
    }

    #[test]
    fn no_second_front_while_the_runaways_army_is_at_home_or_at_our_door() {
        let mut home = runaway_view(true);
        for u in home.units.iter_mut().filter(|u| u.owner == ENEMY) {
            u.pos = off(13 + (u.id.0 as i32 % 2), 6 + (u.id.0 as i32 / 12));
        }
        assert_eq!(planner(&home, 2).second_front_why(), Err("army not away"));
        let mut door = runaway_view(true);
        for u in door.units.iter_mut().filter(|u| u.owner == ENEMY) {
            u.pos = off(4, 10 + (u.id.0 as i32 % 3));
        }
        assert_eq!(
            planner(&door, 2).second_front_why(),
            Err("army at our door")
        );
    }

    #[test]
    fn a_second_front_ends_by_its_own_conditions_and_waits_before_the_next() {
        let v = runaway_view(true);
        let mut p = planner(&v, 2);
        let mut ended = Operation::new(
            OperationKind::Strike {
                against: v.team_of(ENEMY),
                target: CityId(2),
                buy: false,
            },
            v.turn - 6,
            15,
            FRONT_RADIUS,
        );
        ended.outcome = OperationOutcome::RosterLost;
        ended.log.end_turn = Some(v.turn - 2);
        p.campaigns.operation = Some(ended.clone());
        p.start_second_front();
        assert_eq!(p.campaigns.operation.as_ref(), Some(&ended));
        ended.log.end_turn = Some(v.turn - FRONT_COOLDOWN);
        p.campaigns.operation = Some(ended);
        p.start_second_front();
        assert!(p.campaigns.operation.as_ref().unwrap().running());
    }

    /// A third empire's soldier beside the runaway's city: it is "within reach".
    fn with_third_near(mut v: PlayerView) -> PlayerView {
        let mut u = v.units.iter().find(|u| u.id.0 == 10).unwrap().clone();
        u.id = legatum_core::UnitId(20);
        u.owner = THIRD;
        u.pos = off(14, 5);
        v.units.push(u);
        v
    }

    fn planner_seeded(v: &PlayerView, gene: i32, seed: u64) -> Planner<'_> {
        let mut p = planner(v, gene);
        FORCE_DRAWS.with(|f| f.set(false));
        p.seed = seed;
        p
    }

    #[test]
    fn wariness_reads_public_signs_scaled_by_nearness() {
        let v = with_third_near(runaway_view(false));
        let (me, third, leader) = (v.team, v.team_of(THIRD), v.team_of(ENEMY));
        let p = planner(&v, 4);
        assert!(p.wariness(me, leader) >= 20, "{}", p.wariness(me, leader));
        assert!(p.wariness(third, leader) >= 20);
        // Nobody fears the weakest, and nobody fears themselves.
        assert_eq!(p.wariness(leader, third), 0);
        assert_eq!(p.wariness(me, me), 0);
        // Far from the threat, the same signs count for less.
        let mut far = runaway_view(false);
        for c in far.cities.iter_mut().filter(|c| c.owner == ENEMY) {
            c.pos = off(12, 29);
        }
        assert!(planner(&far, 4).wariness(me, leader) < p.wariness(me, leader));
    }

    #[test]
    fn one_or_two_captures_barely_register_but_a_roll_over_does() {
        // Next door (near 100), equal armies, level on VP: the captures alone, as the percent
        // chance of any response (no cutoff).
        assert_eq!(wariness_score(0, 0, 100, 0, 100), 0);
        assert!(wariness_score(1, 0, 100, 0, 100) <= 3);
        assert!(wariness_score(2, 0, 100, 0, 100) <= 8);
        assert!(wariness_score(3, 0, 100, 0, 100) >= 30);
        assert!(
            wariness_score(3, 0, 100, 0, 0) <= 8,
            "far away it is not our worry"
        );
        // All-in chance is the square: two captures and an army twice ours, next door, is a
        // few percent; a roll-over with eliminations is most of the time.
        let chance = |w: i32| w * w / 100;
        assert!(chance(wariness_score(2, 0, 200, 0, 100)) < 10);
        assert!(chance(wariness_score(4, 1, 150, 2, 100)) > 50);
    }

    #[test]
    fn a_standing_bloc_is_a_seeded_draw_in_mode_1_and_deterministic_in_mode_2() {
        let v = with_third_near(runaway_view(false));
        let third = v.team_of(THIRD);
        assert_eq!(planner(&v, 3).runaway_bloc_value(third), 0);
        // Mode 1 (legacy): seeded draw scaled by wariness.
        let hits = (0..60)
            .filter(|seed| {
                let mut p = planner_seeded(&v, 4, *seed);
                p.decisions.defensive_bloc = 1;
                p.runaway_bloc_value(third) > 0
            })
            .count();
        assert!(
            hits > 5 && hits < 55,
            "mode 1 uses a smooth seeded chance: {hits}"
        );
        // Mode 2 (default Hard): deterministic positive score across all seeds.
        let first = planner_seeded(&v, 4, 0).runaway_bloc_value(third);
        assert!(
            first > 0,
            "mode 2 must respond deterministically to a clear runaway"
        );
        for seed in 1..20 {
            assert_eq!(planner_seeded(&v, 4, seed).runaway_bloc_value(third), first);
        }
        // No partner wary of the same empire: nothing to bloc against.
        let leader = v.team_of(ENEMY);
        assert_eq!(planner(&v, 4).runaway_bloc_value(leader), 0);
    }

    #[test]
    fn the_bloc_size_cost_is_discounted_for_a_coalition_against_a_shared_tyrant() {
        let v = with_third_near(runaway_view(false));
        let (me, third, leader) = (v.team, v.team_of(THIRD), v.team_of(ENEMY));
        let fourth = TeamId(9);
        assert!(planner(&v, 4).coalition_size_discount(&[me, third, fourth], third) > 0);
        assert_eq!(
            planner(&v, 3).coalition_size_discount(&[me, third, fourth], third),
            0
        );
        // Never discount a merged bloc that includes the threat itself.
        assert_eq!(
            planner(&v, 4).coalition_size_discount(&[me, third, leader], third),
            0
        );
    }

    #[test]
    fn a_coalition_war_strikes_at_once_with_the_army_at_home() {
        let mut v = runaway_view(true);
        // Wary enough (a VP lead and an army four times ours) for the all-in line.
        let spearman = unit_army_value(&v.units.iter().find(|u| u.id.0 == 10).unwrap().clone());
        armies(
            &mut v,
            [
                (ME, 3 * spearman),
                (ENEMY, 12 * spearman),
                (THIRD, spearman),
            ],
        );
        for u in v.units.iter_mut().filter(|u| u.owner == ENEMY) {
            u.pos = off(13 + (u.id.0 as i32 % 2), 6 + (u.id.0 as i32 / 12));
        }
        assert_eq!(planner(&v, 2).second_front_why(), Err("army not away"));
        let why = planner(&v, 16).second_front_why();
        assert_ne!(why, Err("army not away"));
        assert_ne!(why, Err("bit 2 off"));
        assert_ne!(why, Err("no runaway"));
    }

    /// Two weaker neighbours (`ME` and `THIRD`) both within reach of a stronger peaceful threat
    /// (`ENEMY`), with `ME` having no units near `ENEMY` (`!reachable_war_force`).
    fn peaceful_pincer_view(turn: u32, threat_army: i32) -> PlayerView {
        let mut v = ViewBuilder::new(40, 30)
            .faction(Faction::Athens)
            .gold(500)
            .city(1, ME, off(4, 5), 3)
            .city(2, ENEMY, off(10, 5), 3)
            .city(3, THIRD, off(8, 9), 3)
            .unit(1, ME, UnitKind::Spearman, off(1, 25))
            .build();
        v.turn = turn;
        v.diplomacy.legacy = false;
        standings(&mut v, [(0, 2), (2, 2), (3, 2)]);
        armies(&mut v, [(ME, 1000), (ENEMY, threat_army), (THIRD, 1000)]);
        let (me, threat, third) = (v.team, v.team_of(ENEMY), v.team_of(THIRD));
        v.diplomacy.relations = vec![
            relation(me, threat, RelationState::Peace),
            relation(third, threat, RelationState::Peace),
            relation(me, third, RelationState::Peace),
        ];
        v.diplomacy.met = vec![threat, third];
        v
    }

    #[test]
    fn defensive_bloc_qualifies_two_weaker_neighbours_without_war_force() {
        let v = peaceful_pincer_view(20, 2000);
        let (threat, third) = (v.team_of(ENEMY), v.team_of(THIRD));
        assert!(!planner(&v, 4).reachable_war_force(threat));

        // Mode 0 (legacy): blocked by the offensive force gate.
        let mut p0 = planner(&v, 4);
        p0.decisions.defensive_bloc = 0;
        assert_eq!(p0.runaway_bloc_value(third), 0);

        // Mode 1: relaxed gate + draw (forced true in unit test helper).
        let mut p1 = planner(&v, 4);
        p1.decisions.defensive_bloc = 1;
        assert!(p1.runaway_bloc_value(third) > 0);

        // Mode 2: relaxed gate + smooth ramp, deterministic (no draw).
        let mut p2 = planner_seeded(&v, 4, 42);
        p2.decisions.defensive_bloc = 2;
        assert!(p2.runaway_bloc_value(third) > 0);
    }

    #[test]
    fn defensive_bloc_rejects_distant_partner() {
        let mut v = peaceful_pincer_view(20, 2000);
        let third = v.team_of(THIRD);
        for c in v.cities.iter_mut().filter(|c| c.owner == THIRD) {
            c.pos = off(35, 28);
        }
        let mut p1 = planner(&v, 4);
        p1.decisions.defensive_bloc = 1;
        assert_eq!(p1.runaway_bloc_value(third), 0);
        let mut p2 = planner_seeded(&v, 4, 42);
        p2.decisions.defensive_bloc = 2;
        assert_eq!(p2.runaway_bloc_value(third), 0);
    }

    #[test]
    fn defensive_bloc_mode_2_persists_when_partner_is_already_at_war_with_threat() {
        let mut v = peaceful_pincer_view(20, 2000);
        let (threat, third) = (v.team_of(ENEMY), v.team_of(THIRD));
        for r in &mut v.diplomacy.relations {
            if r.between(third, threat) {
                r.state = RelationState::War;
            }
        }
        // Mode 1 keeps the old peaceful-only gate.
        let mut p1 = planner(&v, 4);
        p1.decisions.defensive_bloc = 1;
        assert_eq!(p1.runaway_bloc_value(third), 0);
        // Mode 2 (default Hard) keeps the anti-tyrant coalition bonus active across War too,
        // so entering war against a tyrant does not collapse the alliance incentive.
        let mut p2 = planner_seeded(&v, 4, 42);
        p2.decisions.defensive_bloc = 2;
        assert!(
            p2.runaway_bloc_value(third) > 0,
            "mode 2 should keep coalition value when partner fights the threat"
        );
    }

    #[test]
    fn defensive_bloc_gives_no_relaxed_bonus_to_leader_or_vp_holder() {
        // Partner holds victory countdown: never gets relaxed defensive bloc bonus.
        let mut v = peaceful_pincer_view(20, 2000);
        let third = v.team_of(THIRD);
        v.standings
            .iter_mut()
            .find(|s| s.team == third)
            .unwrap()
            .victory_hold = Some(legatum_core::view::VictoryHold {
            turns_held: 2,
            turns_needed: 10,
        });
        let mut p2 = planner_seeded(&v, 4, 42);
        p2.decisions.defensive_bloc = 2;
        assert_eq!(p2.runaway_bloc_value(third), 0);

        // Partner is diplomatic_target() (clear VP leader >= 70% of target): no relaxed bonus.
        let mut v2 = peaceful_pincer_view(20, 2000);
        standings(&mut v2, [(0, 2), (2, 4), (3, 9)]);
        let mut p_lead = planner_seeded(&v2, 4, 42);
        p_lead.decisions.defensive_bloc = 2;
        assert_eq!(p_lead.diplomatic_target(), Some(third));
        assert_eq!(p_lead.runaway_bloc_value(third), 0);
    }

    #[test]
    fn defensive_bloc_turns_1_to_15_give_identical_orders_including_human_offer() {
        for turn in [3u32, 15] {
            let mut v = peaceful_pincer_view(turn, 2000);
            let (me, third) = (v.team, v.team_of(THIRD));
            v.players[THIRD.0 as usize].is_human = true;
            v.diplomacy
                .proposals
                .push(legatum_core::diplomacy::PeaceProposal {
                    explanation: None,
                    id: legatum_core::diplomacy::ProposalId(99),
                    from: third,
                    to: me,
                    proposer: THIRD,
                    kind: TreatyKind::Alliance,
                    created_turn: turn,
                    respond_by: turn + 3,
                    relation_version: 1,
                    gold: 0,
                    gold_per_turn: 0,
                    food_per_turn: 0,
                    resources: Vec::new(),
                    consents: Vec::new(),
                    needs: vec![me],
                    required_teams: vec![third, me],
                    settlement: None,
                });
            for accept in [true, false] {
                v.diplomacy.actions.push(DiplomaticAction {
                    new_wars: Vec::new(),
                    calls: Vec::new(),
                    also_agree: Vec::new(),
                    order: Order::RespondToProposal {
                        proposal: legatum_core::diplomacy::ProposalId(99),
                        accept,
                        explanation: None,
                    },
                    effective_turn: turn,
                    cost: 0,
                    blocked_reason: None,
                    upkeep: 0,
                    betrayal: false,
                });
            }
            let run_mode = |mode: i32| {
                let mut p = planner_seeded(&v, 4, 42);
                p.decisions.defensive_bloc = mode;
                assert_eq!(p.runaway_bloc_value(third), 0);
                p.plan_diplomacy();
                p.orders
            };
            let o0 = run_mode(0);
            assert_eq!(run_mode(1), o0, "turn {turn} mode 1 changed orders");
            assert_eq!(run_mode(2), o0, "turn {turn} mode 2 changed orders");
        }
    }

    #[test]
    fn defensive_bloc_mode_2_ramps_smoothly_without_cliff() {
        // Two equal neighbours (1000 each, near, reach 100%, level VP, 0 captures) against a
        // threat whose army grows smoothly from 1.00x to 2.50x: zero at parity, monotonically
        // non-decreasing with no cliff.
        let armies_tested = [1000, 1150, 1300, 1500, 1800, 2000, 2500];
        let mut prev = 0;
        for threat_army in armies_tested {
            let v = peaceful_pincer_view(20, threat_army);
            let third = v.team_of(THIRD);
            let mut p = planner_seeded(&v, 4, 7);
            p.decisions.defensive_bloc = 2;
            let got = p.runaway_bloc_value(third);
            if threat_army == 1000 {
                assert_eq!(got, 0);
            } else {
                assert!(
                    got >= prev,
                    "non-monotonic at threat_army={threat_army}: {got} < {prev}"
                );
            }
            prev = got;
        }
        assert!(
            prev >= 15,
            "expected meaningful bonus at 2.5x army, got {prev}"
        );
    }

    #[test]
    fn tyrant_threat_rises_smoothly_with_public_deeds_and_leads() {
        // No cliff when parking at 1 or 2 conquests: each conquest, elimination, declared war,
        // and VP/army/economy/city lead raises the score smoothly.
        let c0 = tyrant_threat_score(0, 0, 0, 0, 0, 20, false, 100, 100, 0, 100);
        let c1 = tyrant_threat_score(1, 0, 0, 0, 0, 20, false, 100, 100, 0, 100);
        let c2 = tyrant_threat_score(2, 0, 0, 0, 0, 20, false, 100, 100, 0, 100);
        let c3 = tyrant_threat_score(3, 0, 0, 0, 0, 20, false, 100, 100, 0, 100);
        let c4 = tyrant_threat_score(4, 1, 2, 2, 2, 60, false, 150, 160, 2, 100);
        assert_eq!(c0, 0);
        assert!(c0 < c1 && c1 < c2 && c2 < c3 && c3 < c4);
        assert!(
            c3 >= 40,
            "3-conquest neighbour should register strongly: {c3}"
        );

        // Economy, cities, declared wars, and Victory Hold each raise the score cleanly.
        let base = tyrant_threat_score(0, 0, 1, 1, 1, 50, false, 120, 120, 1, 100);
        let more_wars = tyrant_threat_score(0, 0, 3, 1, 1, 50, false, 120, 120, 1, 100);
        let more_econ = tyrant_threat_score(0, 0, 1, 1, 1, 50, false, 120, 220, 1, 100);
        let more_cities = tyrant_threat_score(0, 0, 1, 1, 1, 50, false, 120, 120, 4, 100);
        let holding = tyrant_threat_score(0, 0, 1, 1, 1, 90, true, 120, 120, 1, 100);
        assert!(more_wars > base);
        assert!(more_econ > base);
        assert!(more_cities > base);
        assert!(holding > base + 40);
    }

    #[test]
    fn tyrant_alliance_guards_unarmed_partner_and_bankruptcy_and_surfaces_explanation() {
        let mut v = peaceful_pincer_view(25, 2400);
        let (me, threat, third) = (v.team, v.team_of(ENEMY), v.team_of(THIRD));
        // Give the tyrant 3 Limited Wars conquest points and put THIRD at war with it.
        v.diplomacy.limited = Some(legatum_core::limited_wars::LimitedWarsView {
            conquests: vec![legatum_core::limited_wars::ConquestView {
                team: threat,
                points: 3,
                at_signing: 3,
                at_answer: 3,
            }],
            target: 3,
            memory: 20,
            wars: Vec::new(),
            gold_percent: 0,
        });
        for r in &mut v.diplomacy.relations {
            if r.between(third, threat) {
                r.state = RelationState::War;
            }
        }
        let order = Order::ProposeTreaty {
            to: third,
            kind: TreatyKind::Alliance,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        };
        let budget = crate::diplomacy::TreatyBudget { held: 0 };

        // 1. Both public terms surface cleanly in AllianceExplanation without hidden wariness.
        let p = planner_seeded(&v, 5, 7);
        let mut exp = crate::diplomacy::AllianceExplanation::default();
        let score = p
            .treaty_score_with_veto(third, TreatyKind::Alliance, &order, &budget, Some(&mut exp))
            .expect("alliance against tyrant should score");
        assert!(score > 0, "anti-tyrant alliance should pass: {score}");
        let finished = exp.finish(Some(score));
        assert!(
            finished
                .reasons
                .iter()
                .any(|r| r.starts_with("Coalition against a runaway leader: +")),
            "missing bloc reason: {:?}",
            finished.reasons
        );
        assert!(
            finished
                .reasons
                .iter()
                .any(|r| r.starts_with("Ally against a runaway leader: +")),
            "missing wartime ally reason: {:?}",
            finished.reasons
        );

        // 2. Partner that can do nothing (not at war and zero army) gets zero shared threat.
        let mut unarmed = peaceful_pincer_view(25, 2400);
        unarmed.diplomacy.limited = v.diplomacy.limited.clone();
        armies(&mut unarmed, [(ME, 1000), (ENEMY, 2400), (THIRD, 0)]);
        assert_eq!(
            planner_seeded(&unarmed, 5, 7).shared_tyrant_threat(third),
            None
        );
        assert_eq!(planner_seeded(&unarmed, 5, 7).runaway_bloc_value(third), 0);

        // 3. Own bankruptcy still vetoes a paid Alliance even against a tyrant.
        let mut bankrupt = v.clone();
        bankrupt.economy.bankruptcy = Some(legatum_core::forecast::BankruptcyForecast {
            gold: legatum_core::Breakdown::default(),
            disband: None,
        });
        bankrupt.economy.gold_per_turn.total = -10;
        bankrupt.players[ME.0 as usize].gold = 0;
        bankrupt.diplomacy.actions.push(DiplomaticAction {
            new_wars: Vec::new(),
            calls: Vec::new(),
            also_agree: Vec::new(),
            order: order.clone(),
            effective_turn: 25,
            cost: 0,
            blocked_reason: None,
            upkeep: 4,
            betrayal: false,
        });
        assert!(
            planner_seeded(&bankrupt, 5, 7)
                .treaty_score_with_veto(third, TreatyKind::Alliance, &order, &budget, None)
                .is_err(),
            "bankrupt empire must refuse paid alliance even against a tyrant"
        );

        // 4. Coalition size discount smoothly waives bloc-size cost for 3-member anti-tyrant
        //    coalition, and is 0 when the tyrant is inside the merged bloc.
        let fourth = TeamId(9);
        assert!(
            p.coalition_size_discount(&[me, third, fourth], third) > 50,
            "3-member anti-tyrant bloc should get strong size discount"
        );
        assert_eq!(
            p.coalition_size_discount(&[me, third, threat], third),
            0,
            "never discount a bloc containing the tyrant"
        );

        // 5. Two identical PlayerViews produce identical scores and explanations (no hidden leak).
        let v_copy = v.clone();
        let mut exp_a = crate::diplomacy::AllianceExplanation::default();
        let mut exp_b = crate::diplomacy::AllianceExplanation::default();
        let sa = planner_seeded(&v, 5, 11).treaty_score_with_veto(
            third,
            TreatyKind::Alliance,
            &order,
            &budget,
            Some(&mut exp_a),
        );
        let sb = planner_seeded(&v_copy, 5, 999).treaty_score_with_veto(
            third,
            TreatyKind::Alliance,
            &order,
            &budget,
            Some(&mut exp_b),
        );
        assert_eq!(
            sa, sb,
            "identical PlayerViews must produce identical Alliance score"
        );
        assert_eq!(
            exp_a.finish(sa.ok()),
            exp_b.finish(sb.ok()),
            "identical PlayerViews must produce identical Alliance explanation"
        );
    }

    #[test]
    fn limited_wars_conquest_target_registers_as_containment_and_top_threat() {
        let mut v = peaceful_pincer_view(25, 1500);
        let threat = v.team_of(ENEMY);
        v.diplomacy.pact = Some(legatum_core::diplomacy::pact::PactView {
            target: threat,
            members: Vec::new(),
            launched: None,
            strength: 0,
            target_strength: 1500,
            launch_percent: 100,
            conquest: Some(3),
            neighbour: true,
            join_blocked: None,
            parts: Vec::new(),
        });
        assert_eq!(planner(&v, 5).containment_target(), Some(threat));
    }

    #[test]
    fn defensive_bloc_rejects_partner_or_self_allied_with_threat() {
        // Either leg allied with the threat must NOT qualify for the relaxed peaceful path,
        // and must not flip a paid incoming human Alliance proposal from decline to accept.
        for allied_leg in ["other_allied_with_threat", "self_allied_with_threat"] {
            let mut v = peaceful_pincer_view(20, 2000);
            let (me, threat, third) = (v.team, v.team_of(ENEMY), v.team_of(THIRD));
            for r in &mut v.diplomacy.relations {
                if (allied_leg == "other_allied_with_threat" && r.between(third, threat))
                    || (allied_leg == "self_allied_with_threat" && r.between(me, threat))
                {
                    r.state = RelationState::Alliance;
                }
            }
            for mode in [0, 1, 2] {
                let mut p = planner_seeded(&v, 4, 42);
                p.decisions.defensive_bloc = mode;
                assert_eq!(
                    p.runaway_bloc_value(third),
                    0,
                    "{allied_leg} mode={mode} must not award relaxed defensive bloc bonus"
                );
            }
        }

        // Paid incoming Alliance response when THIRD is allied with ENEMY (turn 20, seed 42,
        // Deals enabled, THIRD a commercial partner offering 900 Gold): mode 2 must match mode 0.
        let mut v = peaceful_pincer_view(20, 2000);
        let (me, threat, third) = (v.team, v.team_of(ENEMY), v.team_of(THIRD));
        for r in &mut v.diplomacy.relations {
            if r.between(third, threat) {
                r.state = RelationState::Alliance;
            }
        }
        v.diplomacy.deals = true;
        v.diplomacy.commercial_partners = vec![THIRD];
        v.players[THIRD.0 as usize].is_human = true;
        v.diplomacy
            .proposals
            .push(legatum_core::diplomacy::PeaceProposal {
                explanation: None,
                id: legatum_core::diplomacy::ProposalId(101),
                from: third,
                to: me,
                proposer: THIRD,
                kind: TreatyKind::Alliance,
                created_turn: 20,
                respond_by: 23,
                relation_version: 1,
                gold: 900,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: Vec::new(),
                consents: Vec::new(),
                needs: vec![me],
                required_teams: vec![third, me],
                settlement: None,
            });
        for accept in [true, false] {
            v.diplomacy.actions.push(DiplomaticAction {
                new_wars: Vec::new(),
                calls: Vec::new(),
                also_agree: Vec::new(),
                order: Order::RespondToProposal {
                    proposal: legatum_core::diplomacy::ProposalId(101),
                    accept,
                    explanation: None,
                },
                effective_turn: 20,
                cost: 0,
                blocked_reason: None,
                upkeep: 0,
                betrayal: false,
            });
        }
        let run_reply = |mode: i32| {
            let mut p = planner_seeded(&v, 4, 42);
            p.decisions.defensive_bloc = mode;
            p.plan_diplomacy();
            p.orders
        };
        let o0 = run_reply(0);
        assert!(
            o0.iter().any(|o| matches!(
                o,
                Order::RespondToProposal {
                    proposal,
                    accept: false,
                    ..
                } if *proposal == legatum_core::diplomacy::ProposalId(101)
            )),
            "expected mode 0 baseline to decline paid offer from threat's ally: {o0:?}"
        );
        assert_eq!(
            run_reply(2),
            o0,
            "mode 2 must decline identically to mode 0 when partner is allied with threat"
        );
    }

    #[test]
    fn defensive_bloc_explanation_surfaces_bloc_term_above_other_factors() {
        let v = peaceful_pincer_view(20, 2000);
        let third = v.team_of(THIRD);
        let mut p = planner_seeded(&v, 4, 7);
        p.decisions.defensive_bloc = 2;
        let order = Order::ProposeTreaty {
            to: third,
            kind: TreatyKind::Alliance,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        };
        let budget = crate::diplomacy::TreatyBudget { held: 1 };
        let mut exp = crate::diplomacy::AllianceExplanation::default();
        let score = p
            .treaty_score_with_veto(third, TreatyKind::Alliance, &order, &budget, Some(&mut exp))
            .expect("alliance score");
        let finished = exp.finish(Some(score));
        assert!(
            finished
                .reasons
                .iter()
                .any(|r| r.starts_with("Coalition against a runaway leader: +")),
            "bloc reason missing or folded: {:?}",
            finished.reasons
        );
    }

    #[test]
    fn coalition_pledge_blocked_under_truce_and_guarded_in_limited_wars() {
        let mut v = peaceful_pincer_view(20, 2000);
        let target = v.team_of(ENEMY);
        standings(&mut v, [(0, 2), (2, 7), (3, 2)]);
        v.diplomacy.pact = Some(legatum_core::diplomacy::pact::PactView {
            target,
            members: Vec::new(),
            launched: None,
            strength: 0,
            target_strength: 2000,
            launch_percent: 100,
            conquest: None,
            neighbour: false,
            join_blocked: None,
            parts: Vec::new(),
        });
        let declare_action = |blocked: Option<&str>| DiplomaticAction {
            new_wars: Vec::new(),
            calls: Vec::new(),
            also_agree: Vec::new(),
            order: Order::DeclareWar {
                against: target,
                breach: false,
            },
            effective_turn: 20,
            cost: 0,
            blocked_reason: blocked.map(str::to_string),
            upkeep: 0,
            betrayal: false,
        };

        // 1. Under truce BEFORE pact.launched: pledge is blocked.
        v.diplomacy.actions = vec![declare_action(Some("Peace holds through turn 20"))];
        assert_eq!(
            planner(&v, 4).coalition_pledge(),
            None,
            "must not pledge before launch while under truce"
        );

        // 2. Under truce AFTER pact.launched: pledge is still blocked.
        v.diplomacy.pact.as_mut().unwrap().launched = Some(19);
        assert_eq!(
            planner(&v, 4).coalition_pledge(),
            None,
            "must not pledge after launch while under truce"
        );

        // 3. Limited Wars branch (even on Normal difficulty): blocked under truce, allowed once clear.
        {
            let pact = v.diplomacy.pact.as_mut().unwrap();
            pact.conquest = Some(8);
            pact.neighbour = true;
            pact.launched = None;
        }
        let mut normal_blocked = planner(&v, 4);
        normal_blocked.difficulty = AiDifficulty::Normal;
        assert_eq!(
            normal_blocked.coalition_pledge(),
            None,
            "Limited Wars branch must also obey truce guard"
        );

        // Next turn (truce expired): DeclareWar is unblocked -> Limited Wars pledges immediately.
        v.turn = 21;
        v.diplomacy.actions = vec![declare_action(None)];
        let mut normal_clear = planner(&v, 4);
        normal_clear.difficulty = AiDifficulty::Normal;
        assert_eq!(
            normal_clear.coalition_pledge(),
            Some(Order::Coalition {
                against: target,
                join: true,
            }),
            "Limited Wars branch pledges once truce expires"
        );

        // 4. Hard AI regular branch: allowed once truce expires on turn 21.
        {
            let pact = v.diplomacy.pact.as_mut().unwrap();
            pact.conquest = None;
            pact.neighbour = false;
            pact.launched = Some(19);
        }
        assert_eq!(
            planner(&v, 4).coalition_pledge(),
            Some(Order::Coalition {
                against: target,
                join: true,
            }),
            "Hard AI pledges once truce expires"
        );

        // 5. Already at War with pact.target: DeclareWar is blocked ("Already at War"),
        //    but `teams_at_war` half preserves coalition pledge!
        for r in &mut v.diplomacy.relations {
            if r.between(v.team, target) {
                r.state = RelationState::War;
            }
        }
        v.diplomacy.actions = vec![declare_action(Some("Already at War"))];
        assert_eq!(
            planner(&v, 4).coalition_pledge(),
            Some(Order::Coalition {
                against: target,
                join: true,
            }),
            "existing belligerent must still be able to join the coalition pact"
        );
    }

    #[test]
    fn unarmed_and_distant_partners_at_war_get_zero_tyrant_bonuses_while_reachable_armed_partner_scores()
     {
        let mut v = peaceful_pincer_view(25, 2400);
        let (me, threat, third) = (v.team, v.team_of(ENEMY), v.team_of(THIRD));
        v.diplomacy.limited = Some(legatum_core::limited_wars::LimitedWarsView {
            conquests: vec![legatum_core::limited_wars::ConquestView {
                team: threat,
                points: 3,
                at_signing: 3,
                at_answer: 3,
            }],
            target: 3,
            memory: 20,
            wars: Vec::new(),
            gold_percent: 0,
        });
        // Put BOTH me and third at War with the 3-conquest tyrant.
        for r in &mut v.diplomacy.relations {
            if r.between(me, threat) || r.between(third, threat) {
                r.state = RelationState::War;
            }
        }
        let fourth = TeamId(9);

        // 1. Unarmed partner already at War with the tyrant: zero bonuses everywhere.
        let mut unarmed = v.clone();
        armies(&mut unarmed, [(ME, 1000), (ENEMY, 2400), (THIRD, 0)]);
        let pu = planner_seeded(&unarmed, 5, 7);
        assert_eq!(pu.shared_tyrant_threat(third), None);
        assert_eq!(pu.runaway_bloc_value(third), 0);
        assert_eq!(pu.runaway_alliance_value(third), 0);
        assert_eq!(pu.coalition_size_discount(&[me, third, fourth], third), 0);

        // 2. Distant armed partner already at War with the tyrant (zero reach): zero bonuses.
        let mut distant = v.clone();
        for c in distant.cities.iter_mut().filter(|c| c.owner == THIRD) {
            c.pos = off(35, 28);
        }
        let pd = planner_seeded(&distant, 5, 7);
        assert_eq!(pd.helper_reach_percent(third, threat), 0);
        assert_eq!(pd.shared_tyrant_threat(third), None);
        assert_eq!(pd.runaway_bloc_value(third), 0);
        assert_eq!(pd.runaway_alliance_value(third), 0);
        assert_eq!(pd.coalition_size_discount(&[me, third, fourth], third), 0);

        // 3. Positive control: reachable armed partner already at War scores strongly.
        let pr = planner_seeded(&v, 5, 7);
        assert!(pr.shared_tyrant_threat(third).is_some());
        assert!(pr.runaway_bloc_value(third) > 0);
        assert!(pr.runaway_alliance_value(third) > 0);
        assert!(pr.coalition_size_discount(&[me, third, fourth], third) > 0);
    }

    #[test]
    fn multi_seat_team_conquests_are_not_double_counted_and_vp_progress_uses_equal_scale() {
        let mut v = peaceful_pincer_view(25, 1000);
        // Add a second player on ENEMY's team (TeamId(2)), making it a 2-seat team with target 20.
        let mut ally_seat = v.players[ENEMY.0 as usize].clone();
        ally_seat.id = PlayerId(4);
        ally_seat.team = v.team_of(ENEMY);
        ally_seat.army = 0;
        ally_seat.economy = 0;
        ally_seat.cities = 0;
        v.players.push(ally_seat);
        let enemy_team = v.team_of(ENEMY);
        for st in &mut v.standings {
            if st.team == enemy_team {
                st.members.push(PlayerId(4));
                st.vp = 8;
                st.target = 20; // 40% progress: strictly BEHIND ME's 7/10 (70%)!
            } else if st.team == v.team {
                st.vp = 7;
                st.target = 10; // 70% progress
            } else {
                st.vp = 5;
                st.target = 10; // 50% progress
            }
        }
        v.diplomacy.limited = Some(legatum_core::limited_wars::LimitedWarsView {
            conquests: vec![legatum_core::limited_wars::ConquestView {
                team: enemy_team,
                points: 2,
                at_signing: 2,
                at_answer: 2,
            }],
            target: 3,
            memory: 20,
            wars: Vec::new(),
            gold_percent: 0,
        });
        // Refresh ThreatTracker through OpponentModel just as live play does.
        let mut model = crate::opponents::OpponentAssessments::default();
        model.update(&v);
        let mut p = planner_seeded(&v, 5, 7);
        p.opponents = Some(&model);

        // With 2 team conquests, equal army (100%), equal economy, no VP lead (40% < 70% and < 50%),
        // score must equal a single-seat 2-conquest team (18), NOT double-counted 4 conquests (54)
        // or bogus +1 raw VP lead.
        let got = p.tyrant_threat(v.team, enemy_team);
        let expected_two = tyrant_threat_score(2, 0, 0, 0, 0, 40, false, 100, 100, 0, 100);
        let wrong_four = tyrant_threat_score(4, 0, 0, 0, 0, 40, false, 100, 100, 0, 100);
        assert_eq!(
            got, expected_two,
            "multi-seat 2-conquest team at 8/20 VP must score {expected_two}, not {got} (4-conquest={wrong_four})"
        );
    }

    #[test]
    fn single_war_with_defending_allies_counts_as_one_declared_war_in_tyrant_threat() {
        let mut v_one = peaceful_pincer_view(25, 1000);
        let enemy_team = v_one.team_of(ENEMY);
        let third_team = v_one.team_of(THIRD);
        for r in &mut v_one.diplomacy.relations {
            if r.between(enemy_team, third_team) {
                r.state = RelationState::War;
                r.war_id = Some(7);
                r.declarers = vec![enemy_team];
            }
        }
        let mut v_joined = v_one.clone();
        // Two defending allies join the EXACT SAME war_id = 7 (3 relation rows, 1 declared war).
        let template = v_joined.players[THIRD.0 as usize].clone();
        for id in [4u8, 5] {
            let mut p = template.clone();
            p.id = PlayerId(id);
            p.team = TeamId(id);
            p.army = 1000;
            v_joined.players.push(p);
            v_joined.diplomacy.relations.push(Relation {
                a: enemy_team,
                b: TeamId(id),
                state: RelationState::War,
                effective_turn: 20,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: Some(7),
                declarers: vec![enemy_team],
            });
        }
        let mut m_one = crate::opponents::OpponentAssessments::default();
        m_one.update(&v_one);
        let mut m_joined = crate::opponents::OpponentAssessments::default();
        m_joined.update(&v_joined);
        let mut p_one = planner_seeded(&v_one, 5, 7);
        p_one.opponents = Some(&m_one);
        let mut p_joined = planner_seeded(&v_joined, 5, 7);
        p_joined.opponents = Some(&m_joined);
        assert_eq!(
            p_joined.tyrant_threat(v_joined.team, enemy_team),
            p_one.tyrant_threat(v_one.team, enemy_team),
            "one declared war pulling in defending allies must not inflate tyrant_threat"
        );
    }

    #[test]
    fn stale_local_containment_target_overridden_by_bigger_tyrant_without_80pct_leader() {
        // THIRD is a local containment_target() (2+ more cities than ME, active declared war,
        // within 12 tiles, NOT near victory, NO 80% public coalition leader anywhere), while
        // ENEMY is a much bigger 3-conquest tyrant with 2.4x army.
        let mut v = peaceful_pincer_view(30, 2400);
        let (_me, threat, third) = (v.team, v.team_of(ENEMY), v.team_of(THIRD));
        // Give THIRD 5 cities vs ME's 1 city and an active declared war so containment_target() == Some(third).
        v.players[ME.0 as usize].cities = 1;
        v.players[THIRD.0 as usize].cities = 5;
        v.players[ENEMY.0 as usize].cities = 2;
        standings(&mut v, [(0, 2), (2, 4), (3, 3)]); // Nobody >= 60% or 80%!
        for r in &mut v.diplomacy.relations {
            if r.between(third, threat) {
                r.state = RelationState::War;
                r.effective_turn = 25;
                r.declarers = vec![third];
            }
        }
        v.diplomacy.limited = Some(legatum_core::limited_wars::LimitedWarsView {
            conquests: vec![legatum_core::limited_wars::ConquestView {
                team: threat,
                points: 3,
                at_signing: 3,
                at_answer: 3,
            }],
            target: 3,
            memory: 20,
            wars: Vec::new(),
            gold_percent: 0,
        });
        let p = planner_seeded(&v, 5, 7);
        assert_eq!(p.containment_target(), Some(third));
        assert!(
            p.shared_tyrant_threat(third)
                .is_some_and(|(t, st)| t == threat && st >= 45),
            "stale local containment_target must not zero out shared_tyrant_threat against bigger tyrant"
        );
        let order = Order::ProposeTreaty {
            to: third,
            kind: TreatyKind::Alliance,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        };
        let budget = crate::diplomacy::TreatyBudget { held: 0 };
        let res = p.treaty_score_with_veto(third, TreatyKind::Alliance, &order, &budget, None);
        assert!(
            res.is_ok(),
            "bigger third-party tyrant should override stale local containment_target veto without needing an 80% public leader: {res:?}"
        );
    }
}
