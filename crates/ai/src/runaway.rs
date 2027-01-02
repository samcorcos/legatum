//! The coalition's answer to a runaway leader (gene `runaway_coalition`, Normal only).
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
/// Score weight of the share of the runaway's army an Alliance can bring against it.
const ALLY_SLOW_WEIGHT: i32 = 50;
/// Minimum turns of war against a launched coalition `pact.target` before Peace is considered.
pub(crate) const LAUNCHED_PACT_MIN_WAR_TURNS: u32 = 8;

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
    legatum_core::army::combat_value(u.strength, u.ranged, u.hp, u.level, u.handicap)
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
        if self.difficulty != AiDifficulty::Normal
            || self.runaway_read().is_none_or(|r| {
                !r.members.contains(&target)
                    || (r.recent_captures == 0
                        && r.eliminations == 0
                        && r.vp_lead < 3
                        && r.economy_percent == 0)
            })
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
                    seen_away * 2 >= total || captured_front || recent_campaign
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
        if self.decisions.reachable_wars == 0 || self.difficulty != AiDifficulty::Normal {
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
                let value = legatum_core::army::combat_value(
                    stats.strength,
                    stats.ranged,
                    100,
                    0,
                    legatum_core::handicap::in_view(v, p.id).strength,
                );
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
        self.difficulty == AiDifficulty::Normal && self.decisions.runaway_coalition & bit != 0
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

    fn runaway_team(&self, bit: i32) -> Option<TeamId> {
        if !self.runaway_gene(bit) {
            return None;
        }
        self.runaway().map(|r| r.team)
    }

    /// Whether `against` is a deterministic public coalition-pact (`< 8t` war) or active rival
    /// Victory-Hold Peace refusal target (`runaway_coalition` bit 1, Normal only; never calls seeded
    /// `wary_draw` which re-rolls every 8 turns), before checking collapse escape hatches.
    pub(crate) fn coalition_pact_or_hold_active(&self, against: TeamId) -> bool {
        if !self.runaway_gene(1) {
            return false;
        }
        let v = self.view();
        if !v.teams_at_war(v.team, against) {
            return false;
        }
        let rival_holds = crate::hold::rival_hold_of(v, against).is_some();
        let launched_pact_fresh = v.diplomacy.pact.as_ref().is_some_and(|p| {
            p.target == against
                && p.launched.is_some()
                && v.diplomacy
                    .relations
                    .iter()
                    .find(|r| {
                        r.between(v.team, against)
                            && r.state == legatum_core::diplomacy::RelationState::War
                    })
                    .is_some_and(|r| {
                        v.turn.saturating_sub(r.effective_turn) < LAUNCHED_PACT_MIN_WAR_TURNS
                    })
        });
        rival_holds || launched_pact_fresh
    }

    /// Deterministic public Coalition Pact / Victory-Hold Peace guard (`runaway_coalition` bit 1,
    /// Normal only; never relies on seeded `wary_draw` which re-rolls every 8 turns).
    ///
    /// Built strictly on public `PlayerView` facts (`pact.target`, `pact.launched`, `victory_hold`,
    /// `war_age`): refuses Peace against a launched coalition `pact.target` for the first
    /// `LAUNCHED_PACT_MIN_WAR_TURNS` (8) turns of war and throughout any active rival
    /// `VictoryHold`. Escapes only on `team_collapsing()`, so ordinary Peace fallbacks (offers,
    /// quotes, and empty-claims replies) count teammates' cities and defenders consistently with
    /// `settlement_vetoed`.
    pub(crate) fn coalition_pact_or_hold_refuses_peace(&self, against: TeamId) -> bool {
        if !self.coalition_pact_or_hold_active(against) {
            return false;
        }
        !self.team_collapsing()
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

    /// Bit 1: what an Alliance with `other` is worth against the runaway: nothing unless
    /// `other` is at war with it; then 15 plus up to `ALLY_SLOW_WEIGHT` for the share of the
    /// runaway's public army the pair can bring (each side's army by its reach to the runaway's
    /// cities, `helper_reach_percent`).
    pub(crate) fn runaway_alliance_value(&self, other: TeamId) -> i32 {
        let Some(leader) = self.runaway_team(1) else {
            return 0;
        };
        let v = self.view();
        if other == leader
            || !v.teams_at_war(other, leader)
            || (!v.teams_at_war(v.team, leader)
                && !self.reachable_war_force(leader)
                && !self.busy_leader_front(leader))
        {
            return 0;
        }
        let brought = army(v, v.team) * self.helper_reach_percent(v.team, leader) / 100
            + army(v, other) * self.helper_reach_percent(other, leader) / 100;
        let slow = (brought * 100 / army(v, leader).max(1)).clamp(0, 100);
        15 + slow * ALLY_SLOW_WEIGHT / 100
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
    /// under. Normal only. Never pledge while unable to declare War (e.g., under truce), whether or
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
        if self.difficulty != AiDifficulty::Normal {
            return None;
        }
        // Suppress unreachable late joiners ONLY when the pact has already launched, OR the
        // target is on a Victory Hold and at least 1 standing member is already in the pact
        // (Hold launches with 1 standing member, so an unreachable joiner adds zero launch
        // capacity). Pre-launch pledges and already-warring members are preserved.
        let has_standing_member = if pact.parts.is_empty() {
            !pact.members.is_empty()
        } else {
            pact.parts.iter().any(|part| part.counted)
        };
        let late_join_without_launch_value = pact.launched.is_some()
            || (crate::hold::rival_hold_of(v, pact.target).is_some() && has_standing_member);
        if late_join_without_launch_value
            && !v.teams_at_war(v.team, pact.target)
            && !self.can_strike_war_target(pact.target)
        {
            return None;
        }
        let chance = (self.wariness(v.team, pact.target) / 2).clamp(0, 100);
        let key = (u64::from(pact.target.0) << 32) | u64::from(v.turn);
        self.wary_draw(7, key, chance).then_some(Order::Coalition {
            against: pact.target,
            join: true,
        })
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

    /// Bit 4 (a standing bloc before any war): what an Alliance with `other` is worth against
    /// the empire we are both wary of: the weaker of the two wariness scores, the share of that
    /// empire's army the pair can bring, and 10 for a partner next door. On the legacy path the
    /// choice to seek or accept it is a seeded draw at the weaker wariness as a percent; on the
    /// relaxed peaceful defensive-bloc path (`defensive_bloc >= 2`, both acquainted teams at
    /// `RelationState::Peace` with the threat), the draw is replaced by a smooth deterministic
    /// ramp `(4 * strength_w).min(100) / 100`. The Alliance is the pact: the threat attacks one
    /// member and the Alliance brings the rest in at once.
    pub(crate) fn runaway_bloc_value(&self, other: TeamId) -> i32 {
        if !self.runaway_gene(4) {
            return 0;
        }
        let v = self.view();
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
        if relaxed_peaceful && self.decisions.defensive_bloc >= 2 {
            return raw * (4 * strength_w).min(100) / 100;
        }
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

    /// Bit 4: the bloc-size cost is waived for a bloc whose every member is wary of the same
    /// empire (no guard against many members: the designer, 2026-11-08, "dogpiles are fine").
    pub(crate) fn runaway_bloc_waives_size(&self, merged: &[TeamId]) -> bool {
        if !self.runaway_gene(4) {
            return false;
        }
        let v = self.view();
        v.players
            .iter()
            .filter(|p| p.alive && !merged.contains(&p.team))
            .map(|p| p.team)
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .map(|t| {
                (
                    t,
                    merged
                        .iter()
                        .map(|m| self.wariness(*m, t))
                        .min()
                        .unwrap_or(0),
                )
            })
            .filter(|(_, w)| *w > 0)
            .max_by_key(|(t, w)| (*w, std::cmp::Reverse(*t)))
            .is_some_and(|(t, w)| self.wary_draw(4, u64::from(t.0), w))
    }

    /// Bit 4: waive the bloc-size cost when the whole merged bloc is wary of the same empire
    /// (`runaway_bloc_waives_size`), or when both we and the proposing partner `other` face the
    /// same runaway/coalition leader (outside `merged`) that `other` is actively fighting or
    /// within reach of. Prevents an unrelated existing ally or an RNG `wary_draw` miss from
    /// deadlocking an anti-leader coalition.
    pub(crate) fn runaway_bloc_waives_size_for(&self, other: TeamId, merged: &[TeamId]) -> bool {
        if !self.runaway_gene(4) {
            return false;
        }
        if self.runaway_bloc_waives_size(merged) {
            return true;
        }
        let v = self.view();
        let runaway_team = self
            .runaway_read()
            .filter(|r| r.score >= 45)
            .map(|r| r.team);
        let holders = v
            .standings
            .iter()
            .filter(|s| s.team != v.team && crate::hold::rival_hold_of(v, s.team).is_some())
            .map(|s| s.team);
        [self.diplomatic_target(), runaway_team]
            .into_iter()
            .flatten()
            .chain(holders)
            .any(|leader| {
                alive(v, leader)
                    && !merged.contains(&leader)
                    && (v.teams_at_war(other, leader)
                        || self.helper_reach_percent(other, leader) > 0)
                    && (v.teams_at_war(v.team, leader)
                        || self.helper_reach_percent(v.team, leader) > 0
                        || self.wariness(v.team, leader) > 0)
            })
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

    /// Bit 1: joining a war on the runaway (an ally's call to arms, or the war an Alliance
    /// brings) is worth this much more.
    pub(crate) fn runaway_join_bonus(&self, enemy: TeamId) -> i32 {
        if self.runaway_has(1, enemy)
            && (self.view().teams_at_war(self.view().team, enemy)
                || self.reachable_war_force(enemy)
                || self.busy_leader_front(enemy))
        {
            40 + 80 * i32::from(self.busy_leader_front(enemy))
        } else {
            0
        }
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
        let runaway = self.runaway();
        let coalition = self.coalition_enemy();
        let leaders = runaway
            .as_ref()
            .map(|r| r.members.clone())
            .or_else(|| coalition.map(|t| vec![t]))
            .ok_or("no runaway")?;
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
                fought: true,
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
                betrayed_teams: Vec::new(),
            });
        }
        v
    }

    fn planner(v: &PlayerView, gene: i32) -> Planner<'_> {
        let mut p = Planner::new(v, Knobs::for_faction(Faction::Sparta), Faction::Sparta, 1);
        p.difficulty = AiDifficulty::Normal;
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
        assert_eq!(planner(&v, 1).runaway_join_bonus(leader), 120);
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
        assert_eq!(off.runaway_join_bonus(leader), 120);
        v.players[ENEMY.0 as usize].gold = 0;
        assert_eq!(planner(&v, 1).runaway_join_bonus(leader), 120);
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
        assert_eq!(p.runaway_join_bonus(target), 120);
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
    fn a_standing_bloc_is_a_seeded_draw_scaled_by_wariness() {
        let v = with_third_near(runaway_view(false));
        let third = v.team_of(THIRD);
        assert_eq!(planner(&v, 3).runaway_bloc_value(third), 0);
        let hits = (0..60)
            .filter(|seed| planner_seeded(&v, 4, *seed).runaway_bloc_value(third) > 0)
            .count();
        assert!(
            hits > 5 && hits < 55,
            "a smooth chance, not a switch: {hits}"
        );
        // No partner wary of the same empire: nothing to bloc against.
        let leader = v.team_of(ENEMY);
        assert_eq!(planner(&v, 4).runaway_bloc_value(leader), 0);
    }

    #[test]
    fn the_bloc_size_cost_is_waived_for_a_bloc_wary_of_the_same_empire() {
        let v = with_third_near(runaway_view(false));
        let (me, third, leader) = (v.team, v.team_of(THIRD), v.team_of(ENEMY));
        assert!(planner(&v, 4).runaway_bloc_waives_size(&[me, third]));
        assert!(!planner(&v, 3).runaway_bloc_waives_size(&[me, third]));
        // The leader itself is wary of nobody in the bloc.
        assert!(!planner(&v, 4).runaway_bloc_waives_size(&[me, third, leader]));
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
    fn defensive_bloc_keeps_force_gate_when_partner_already_at_war_with_threat() {
        let mut v = peaceful_pincer_view(20, 2000);
        let (threat, third) = (v.team_of(ENEMY), v.team_of(THIRD));
        for r in &mut v.diplomacy.relations {
            if r.between(third, threat) {
                r.state = RelationState::War;
            }
        }
        let mut p1 = planner(&v, 4);
        p1.decisions.defensive_bloc = 1;
        assert_eq!(p1.runaway_bloc_value(third), 0);
        let mut p2 = planner_seeded(&v, 4, 42);
        p2.decisions.defensive_bloc = 2;
        assert_eq!(p2.runaway_bloc_value(third), 0);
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
                    betrayed_teams: Vec::new(),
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
        // Matches design-review table (#3978): two equal neighbours (1000 each, near, reach 100%,
        // level VP, 0 captures) against threat army 1.00x..2.50x.
        let expected = [
            (1000, 0),
            (1050, 1),
            (1200, 6),
            (1500, 17),
            (2000, 38),
            (2500, 46),
        ];
        for (threat_army, want) in expected {
            let v = peaceful_pincer_view(20, threat_army);
            let third = v.team_of(THIRD);
            let mut p = planner_seeded(&v, 4, 7);
            p.decisions.defensive_bloc = 2;
            assert_eq!(
                p.runaway_bloc_value(third),
                want,
                "threat_army={threat_army}"
            );
        }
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
                betrayed_teams: Vec::new(),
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
            betrayal_through: None,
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
            betrayed_teams: Vec::new(),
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

        // 3. Limited Wars branch (even on Easy difficulty): blocked under truce, allowed once clear.
        {
            let pact = v.diplomacy.pact.as_mut().unwrap();
            pact.conquest = Some(8);
            pact.neighbour = true;
            pact.launched = None;
        }
        let mut easy_blocked = planner(&v, 4);
        easy_blocked.difficulty = AiDifficulty::Easy;
        assert_eq!(
            easy_blocked.coalition_pledge(),
            None,
            "Limited Wars branch must also obey truce guard"
        );

        // Next turn (truce expired): DeclareWar is unblocked -> Limited Wars pledges immediately.
        v.turn = 21;
        v.diplomacy.actions = vec![declare_action(None)];
        let mut easy_clear = planner(&v, 4);
        easy_clear.difficulty = AiDifficulty::Easy;
        assert_eq!(
            easy_clear.coalition_pledge(),
            Some(Order::Coalition {
                against: target,
                join: true,
            }),
            "Limited Wars branch pledges once truce expires"
        );

        // 4. Normal AI regular branch: allowed once truce expires on turn 21.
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
            "Normal AI pledges once truce expires"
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
}
